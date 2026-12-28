"""Offline contract tests for the service sign-in flow."""
import base64
import importlib.util
import json
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("services", Path(__file__).resolve().parents[1] / "services.py")
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)


def sample(exp):
    def part(data):
        return base64.urlsafe_b64encode(json.dumps(data).encode()).decode().rstrip("=")
    return part({"alg":"ES256"})+"."+part({"exp":exp})+".test"


@patch.dict(s.os.environ, NKSHAWA_APPLE_TOKEN_URL="https://issuer.example/apple-token",
            NKSHAWA_APPLE_MUSIC_TOKEN="")
class SignIn(unittest.TestCase):
    def setUp(self):
        s._issuer_cache = None

    @patch.object(s.requests, "get")
    def test_rotation_and_separation(self, get):
        response = get.return_value.__enter__.return_value
        response.status_code = 200
        response.raw.read.side_effect = [json.dumps({"token": sample(exp)}).encode() for exp in (4600, 8000)]
        with patch.object(s.time, "time", return_value=1000):
            self.assertEqual(s.developer_token(), sample(4600))
            self.assertEqual(s.developer_token(), sample(4600))
        get.assert_called_once_with("https://issuer.example/apple-token", timeout=(5,8), allow_redirects=False, stream=True)
        with patch.object(s.time, "time", return_value=4500), patch.object(s,"request") as call:
            s.page(s.AM, "/me/library/playlists", {}, {"user":"test-user","developer":"old"})
            self.assertEqual(call.call_args.kwargs["headers"], {"Authorization":"Bearer "+sample(8000), "Music-User-Token":"test-user"})
        self.assertEqual(get.call_count, 2)
        self.assertNotIn("test-user", str(get.call_args_list))

    @patch.object(s.requests, "get")
    def test_invalid_issuer(self, get):
        for url in ("http://issuer.example/","https://user@issuer.example/","https://issuer.example/?token=value"):
            with patch.dict(s.os.environ, NKSHAWA_APPLE_TOKEN_URL=url), self.assertRaises(s.Problem):
                s.developer_token()
        get.assert_not_called()

    @patch.object(s.requests, "get")
    def test_rejects_redirect_expired_or_malformed(self, get):
        response = get.return_value.__enter__.return_value
        for code,raw in ((302,b""),(200,b"{}"),(200,b"x"*16385),(200,json.dumps({"token":sample(100)}).encode())):
            response.status_code=code
            response.raw.read.return_value=raw
            with self.assertRaises(s.Problem):
                s.developer_token()

    def test_login_completion_even_when_busy(self):
        with patch.object(s,"accounts"), patch.object(s,"show"), patch.object(s,"emit") as emit, patch.object(s.threading,"Thread") as thread:
            s.BUSY.add(s.AM)
            try:
                s.handle(dict(service=s.AM,cmd="hub-login",key="",id=1))
                thread.call_args.kwargs["target"]()
                emit.assert_called_with(login_finished=s.AM)
            finally:
                s.BUSY.discard(s.AM)


class YouTubeMusicSignIn(unittest.TestCase):
    def setUp(self):
        import os
        import runpy
        import tempfile
        from unittest.mock import Mock

        self.tmpdir = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmpdir.cleanup)
        root = Path(__file__).resolve().parents[1]
        with patch.dict(os.environ, LOCALAPPDATA=self.tmpdir.name):
            self.g = g = runpy.run_path(str(root / "bridge.py"))["api"].__globals__
        self.addCleanup(g["db"].close)
        self.events = []
        g["emit"] = lambda **kw: self.events.append(kw)
        self.client_cls = g["YTMusic"]
        g["YTMusic"] = Mock()
        self.yt = g["YTMusic"].return_value
        self.yt.get_account_info.return_value = {"accountName": "Test User"}
        self.yt.get_liked_songs.return_value = {"tracks": []}
        self.yt.get_library_playlists.return_value = []
        self.yt.get_library_albums.return_value = []
        self.yt.get_library_artists.return_value = []
        self.browser_pack = dict(
            mode="browser",
            cookie="SAPISID=test_sapisid; SID=test_sid",
            authuser="0",
            account="Test User",
        )
        g["store"](self.browser_pack)
        delay = patch("time.sleep")
        delay.start()
        self.addCleanup(delay.stop)

    def test_late_login_and_network_errors_keep_current_profile(self):
        g = self.g
        before = g["store"]()
        self.yt.get_account_info.return_value = {"accountName": "Cancelled"}
        self.yt.get_liked_songs.return_value = {"tracks": []}
        token = g["login_token"]
        g["cancel_browser_login"]()
        self.assertFalse(g["verify_and_save_cookie"]("SAPISID=fake; SID=fake", expected_token=token))
        self.assertFalse(g["change_account"](None, "old response", expected=g["revision"] + 1))
        for exc in (g["requests"].ConnectionError, g["requests"].Timeout):
            self.assertFalse(g["needs_login"](exc("HTTP 401 in unreachable proxy")))
        self.assertEqual(g["store"](), before)
        self.assertEqual(self.events, [])

    def test_ready_states_and_invalid_profile_structure(self):
        g = self.g
        g["ready"]()
        self.assertEqual(
            self.events[-1],
            dict(op="ready", revision=0, auth=True, account="Test User"),
        )
        # Incomplete decrypted profile is not ProfileBusy; it explicitly asks for reauth.
        with patch.dict(g, store=lambda *a, **kw: {"mode": "browser"}):
            g["ready"]()
            self.assertTrue(self.events[-1]["auth"])
            self.assertTrue(self.events[-1]["reauth"])
            with self.assertRaises(g["SessionUnavailable"]):
                g["session_config"]()

    def test_logged_out_and_two_column_signin_raise_session_unavailable(self):
        g = self.g
        logged_out_body = {
            "responseContext": {"mainAppWebResponseContext": {"loggedOut": True}}
        }
        two_col_signin = {
            "contents": {
                "twoColumnBrowseResultsRenderer": {
                    "tabs": [
                        {
                            "tabRenderer": {
                                "content": {
                                    "sectionListRenderer": {
                                        "contents": [
                                            {
                                                "messageRenderer": {
                                                    "button": {
                                                        "buttonRenderer": {
                                                            "navigationEndpoint": {
                                                                "signInEndpoint": {}
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        ]
                                    }
                                }
                            }
                        }
                    ]
                }
            }
        }
        self.assertTrue(g["is_logged_out"](logged_out_body))
        self.assertTrue(g["requires_signin"](two_col_signin))
        with patch.object(g["BaseYTMusic"], "_send_request", side_effect=[logged_out_body, two_col_signin]):
            yt = self.client_cls(location="UA", requests_session=g["Http"]())
            with self.assertRaises(g["SessionUnavailable"]):
                yt._send_request("browse", {"browseId": "FEmusic_liked_playlists"})
            with self.assertRaises(g["SessionUnavailable"]):
                yt._send_request("browse", {"browseId": "FEmusic_liked_videos"})

    def test_library_reauth_never_masked_and_offline_preserves_session(self):
        g = self.g
        # Expired session on library emits reauth=True with revision.
        self.yt.get_library_playlists.side_effect = g["SessionUnavailable"]()
        g["perform"]({"op": "library", "seq": 2, "revision": 0})
        ev = self.events[-1]
        self.assertEqual(ev["op"], "error")
        self.assertEqual(ev["task"], "library")
        self.assertEqual(ev["seq"], 2)
        self.assertEqual(ev["revision"], 0)
        self.assertTrue(ev["reauth"])
        self.assertEqual(g["store"](), self.browser_pack)

        # Timeout / offline preserves session and does not trigger reauth.
        self.yt.get_library_playlists.side_effect = g["requests"].Timeout("offline")
        g["perform"]({"op": "library", "seq": 7, "revision": 0})
        self.assertFalse(self.events[-1]["reauth"])
        self.assertEqual(self.events[-1]["revision"], 0)
        self.yt.get_library_playlists.side_effect = g["requests"].ConnectionError("down")
        g["perform"]({"op": "library", "seq": 8, "revision": 0})
        self.assertFalse(self.events[-1]["reauth"])

    def test_private_cache_not_served_after_session_unavailable(self):
        g = self.g
        with g["db_lock"]:
            g["db"].execute(
                "insert or replace into pages values(?,?,?)",
                ("user:playlist:PLprivate", 0, json.dumps([{"kind": "song", "id": "abc12345678"}])),
            )
            g["db"].commit()
        with patch.dict(g, query=lambda *a: (_ for _ in ()).throw(g["SessionUnavailable"]())):
            g["perform"]({"op": "playlist", "id": "PLprivate", "seq": 10, "revision": 0})
        self.assertEqual(self.events[-1]["op"], "error")
        self.assertEqual(self.events[-1]["reason"], "SessionUnavailable")

    def test_missing_profile_on_private_queries_raises_session_unavailable(self):
        g = self.g
        g["change_account"](None, "logout")
        for kind in ("library", "songs", "uploads", "history"):
            with self.subTest(kind=kind), self.assertRaises(g["SessionUnavailable"]):
                g["query"](kind, "", "uk")

    def test_stale_revision_is_ignored(self):
        g = self.g
        g["change_account"](self.browser_pack, "relogin")
        before = len(self.events)
        g["perform"]({"op": "library", "seq": 2, "revision": 0})
        self.assertEqual(len(self.events), before)

    def test_sapisid_renewal_without_3papisid_and_relogin_restores_library(self):
        g = self.g
        reply = g["requests"].Response()
        reply.status_code = 200
        reply.url = "https://music.youtube.com/youtubei/v1/browse"
        reply._content = b'{"responseContext":{}}'
        reply.cookies.set("SID", "new_sid", domain=".youtube.com", secure=True)
        http = g["BrowserHttp"]()
        with patch.object(g["Http"], "request", return_value=reply):
            http.post(reply.url, headers={"Cookie": self.browser_pack["cookie"], "Authorization": "SAPISIDHASH test"})
        client = object.__new__(self.client_cls)
        client._session = http
        client.saved_profile = dict(self.browser_pack)
        client.profile_revision = 0
        client.base_headers = {"cookie": self.browser_pack["cookie"], "authorization": "old"}
        client.save_session()
        self.assertEqual(client.sapisid, "test_sapisid")
        self.assertIn("SID=new_sid", client.base_headers["cookie"])
        self.assertNotEqual(client.base_headers["authorization"], "old")

        # Verify re-login via cookie updates revision and restores library.
        self.yt.get_account_info.return_value = {"accountName": "Renewed User"}
        self.yt.get_liked_songs.return_value = {"tracks": [{"videoId": "abcdefghijk"}]}
        g["login_cookie"]({"cookie": "Cookie: SAPISID=fresh_sapi; SID=fresh_sid"})
        self.assertEqual(self.events[-1]["op"], "account")
        self.assertTrue(self.events[-1]["auth"])
        new_rev = self.events[-1]["revision"]
        self.yt.get_library_playlists.side_effect = None
        self.yt.get_library_playlists.return_value = [
            {"playlistId": "PLrestored01", "title": "Restored"}
        ]
        g["perform"]({"op": "library", "seq": 9, "revision": new_rev})
        self.assertEqual(self.events[-1]["op"], "library")
        self.assertEqual(self.events[-1]["revision"], new_rev)
        self.assertEqual(self.events[-1]["rows"][0]["id"], "PLrestored01")

    def test_verify_cookie_requires_private_endpoint_and_filters_unsafe_cookies(self):
        g = self.g
        # Even if get_account_info returns a name, a rejected liked_songs probe must fail.
        self.yt.get_account_info.return_value = {"accountName": "Stale"}
        self.yt.get_liked_songs.side_effect = g["SessionUnavailable"]()
        before = g["store"]()
        g["login_cookie"]({"cookie": "SAPISID=bad; SID=bad"})
        self.assertEqual(self.events[-1], dict(op="login", msg="Перевір вхід у Google."))
        self.assertEqual(g["store"](), before)

        # Offline timeout during login_cookie does not leak cookie text.
        self.yt.get_account_info.side_effect = g["requests"].Timeout("SAPISID=secret_value")
        g["login_cookie"]({"cookie": "SAPISID=secret_value; SID=sid"})
        self.assertNotIn("secret_value", str(self.events[-1]))
        self.assertEqual(self.events[-1]["op"], "login")

        # Expired or foreign-domain cookies are filtered out.
        filtered = g["filter_browser_cookies"]([
            {"domain": ".youtube.com", "name": "SAPISID", "value": "ok", "expires": 9999999999},
            {"domain": ".youtube.com", "name": "SID", "value": "expired", "expires": 1},
            {"domain": "notyoutube.com", "name": "SID", "value": "bad", "expires": 9999999999},
            {"domain": ".google.com", "name": "SID", "value": "google_sid", "expires": 9999999999},
        ])
        self.assertEqual(filtered, {"SAPISID": "ok", "SID": "google_sid"})

    def test_temporary_outage_recovery_resets_client_and_retries_private_library(self):
        g = self.g
        # Single transient ConnectionError recovers automatically on read-only library retry.
        self.yt.get_library_playlists.side_effect = [
            g["requests"].ConnectionError("brief drop"),
            [{"playlistId": "PLrecovered01", "title": "Recovered"}],
        ]
        g["perform"]({"op": "library", "seq": 15, "revision": 0})
        self.assertEqual(self.events[-1]["op"], "library")
        self.assertEqual(self.events[-1]["rows"][0]["id"], "PLrecovered01")
        self.assertEqual(g["YTMusic"].call_count, 2)

        # Persistent outage resets cached local client without marking reauth,
        # so the next request after network returns opens a fresh session.
        self.yt.get_library_playlists.side_effect = g["requests"].Timeout("still offline")
        g["perform"]({"op": "library", "seq": 16, "revision": 0})
        self.assertEqual(self.events[-1]["op"], "error")
        self.assertFalse(self.events[-1]["reauth"])
        self.assertEqual(g["local"].revision, -1)

        calls_before = g["YTMusic"].call_count
        self.yt.get_library_playlists.side_effect = None
        self.yt.get_library_playlists.return_value = [{"playlistId": "PLbackonline", "title": "Online"}]
        g["perform"]({"op": "library", "seq": 17, "revision": 0})
        self.assertEqual(self.events[-1]["op"], "library")
        self.assertEqual(self.events[-1]["rows"][0]["id"], "PLbackonline")
        self.assertEqual(g["YTMusic"].call_count, calls_before + 1)

    def test_stale_ratings_request_and_late_perform_do_not_leak_old_session(self):
        g = self.g
        g["change_account"](self.browser_pack, "relogin")
        before_events = len(self.events)
        before_calls = self.yt.get_liked_songs.call_count
        # Stale revision payload on read-only ratings/likes must be ignored.
        g["handle_ratings"]({"op": "ratings", "revision": 0, "refresh": True}, g["revision"])
        g["handle_ratings"]({"op": "likes", "seq": 5, "revision": 0}, g["revision"])
        self.assertEqual(len(self.events), before_events)
        self.assertEqual(self.yt.get_liked_songs.call_count, before_calls)

        # Late query finishing after account switch must neither emit nor write to pages cache.
        def slow_home(*args):
            g["change_account"](None, "logout")
            return [{"kind": "song", "id": "late1234567", "title": "Old", "artist": "A", "art": "", "url": ""}]

        with patch.dict(g, query=slow_home):
            g["perform"]({"op": "home", "seq": 20, "revision": g["revision"]})
        self.assertEqual(self.events[-1]["op"], "account")
        with g["db_lock"]:
            cached = g["db"].execute("select count(*) from pages").fetchone()[0]
        self.assertEqual(cached, 0)

    def test_music_page_url_and_relogin_browser_cancel_and_oauth_outage(self):
        from unittest.mock import Mock

        g = self.g
        self.assertFalse(g["is_music_page_url"]("https://accounts.google.com/ServiceLogin?continue=https://music.youtube.com/"))
        self.assertFalse(g["is_music_page_url"]("http://music.youtube.com/"))
        self.assertTrue(g["is_music_page_url"]("https://music.youtube.com/library"))

        # Cookie re-login cancels any running browser sign-in token.
        token_before = g["login_token"]
        self.yt.get_account_info.return_value = {"accountName": "Cookie User"}
        self.yt.get_liked_songs.return_value = {"tracks": []}
        g["login_cookie"]({"cookie": "SAPISID=fresh_sapi; SID=fresh_sid"})
        self.assertEqual(self.events[-1]["op"], "account")
        self.assertGreater(g["login_token"], token_before)

        # OAuth polling survives a temporary Timeout and completes cleanly.
        cred = Mock()
        cred.get_code.return_value = {"user_code": "ABCD-EFGH", "device_code": "dev", "expires_in": 60, "interval": 5}
        cred.token_from_code.side_effect = [
            g["requests"].Timeout("blip"),
            {"access_token": "tok_new", "refresh_token": "ref_new", "expires_in": 3600, "token_type": "Bearer"},
        ]
        with patch.dict(g, OAuthCredentials=Mock(return_value=cred)):
            g["login_oauth"]({"client": "cid", "secret": "csec"})
        self.assertEqual(self.events[-1]["op"], "account")
        self.assertTrue(self.events[-1]["auth"])

        # Stale OAuth polling after concurrent account change must not emit an old cancel error.
        cred2 = Mock()
        cred2.get_code.return_value = {"user_code": "WXYZ-1234", "device_code": "dev2", "expires_in": 60, "interval": 5}
        def switch_during_poll(_code):
            g["change_account"](self.browser_pack, "switched")
            return {"error": "authorization_pending"}
        cred2.token_from_code.side_effect = switch_during_poll
        with patch.dict(g, OAuthCredentials=Mock(return_value=cred2)):
            g["login_oauth"]({"client": "cid", "secret": "csec"})
        self.assertEqual(self.events[-1]["op"], "account")

    def test_missing_sapisid_ukrainian_error_triggers_needs_login(self):
        g = self.g
        with self.assertRaises(ValueError) as ctx:
            g["build_browser_headers"]("SID=only_sid")
        self.assertTrue(g["needs_login"](ctx.exception))
