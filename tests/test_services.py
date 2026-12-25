from pathlib import Path
import importlib.util
import tempfile
import threading
import unittest
from unittest.mock import patch, Mock
from urllib.parse import urlsplit, parse_qs, urlencode
import requests

spec = importlib.util.spec_from_file_location("services", Path(__file__).resolve().parents[1] / "services.py")
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)


class Services(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        self.emit = Mock()
        p = patch.multiple(s, BASE=Path(d.name), DOWNLOADS=Path(d.name), emit=self.emit,
                           LIBRARIES={}, JOBS={}, PENDING=s.queue.Queue())
        p.start()
        self.addCleanup(p.stop)

    def test_vault_and_disconnect(self):
        s.save(s.SP, {"access": "private-test-value"})
        self.assertNotIn(b"private-test-value", s.vault(s.SP).read_bytes())
        self.assertEqual(s.read(s.SP)["access"], "private-test-value")
        s.refresh(s.SP, unlink=True)
        self.assertFalse(s.vault(s.SP).exists())

    def test_oauth_loopback(self):
        received = {}
        def open_url(url):
            params = parse_qs(urlsplit(url).query)
            received.update(params)
            def complete():
                session = requests.Session()
                session.trust_env = False
                received["bad"] = session.get(s.CALLBACK + "?state=wrong", timeout=3).status_code
                session.get(s.CALLBACK + "?" + urlencode(dict(state=params["state"][0], code="example")), timeout=3)
            threading.Thread(target=complete).start()
            return True
        with patch.object(s.webbrowser, "open", open_url), patch.object(s, "exchange", side_effect=lambda obj: obj):
            fields = s.authorize(s.SP, "A"*32)
        self.assertEqual(fields["code"], "example")
        self.assertEqual(received["bad"], 403)
        self.assertEqual(received["code_challenge"], [s.b64(s.hashlib.sha256(fields["code_verifier"].encode()).digest())])

    def test_musickit_callback(self):
        result = []
        def open_url(url):
            def complete():
                session = requests.Session()
                session.trust_env = False
                result.append(session.get(url, timeout=3).text)
                result.append(session.post(url, headers={"Origin":"https://example.com"}, data="bad", timeout=3).status_code)
                session.post(url, headers={"Origin":"http://127.0.0.1:43830"}, data="mock-user", timeout=3)
            threading.Thread(target=complete).start()
            return True
        with patch.object(s.webbrowser, "open", open_url):
            token = s.authorize(s.AM, "test.dev.token")
        self.assertIn("MusicKit.configure", result[0])
        self.assertEqual(result[1], 403)
        self.assertEqual(token["user"], "mock-user")

    @patch.dict(s.os.environ, NKSHAWA_SPOTIFY_CLIENT_ID="", NKSHAWA_APPLE_MUSIC_TOKEN="")
    def test_no_credentials(self):
        for service in [s.SP, s.AM]:
            with self.assertRaises(s.Problem):
                s.authorize(service, "")

    def test_preconfigured_signin_needs_no_user_key(self):
        configured = {"NKSHAWA_SPOTIFY_CLIENT_ID":"C"*32, "NKSHAWA_APPLE_MUSIC_TOKEN":"test.dev.token"}
        with patch.dict(s.os.environ, configured), patch.object(s.webbrowser, "open", return_value=False) as browser:
            for service in (s.SP, s.AM):
                with self.assertRaisesRegex(s.Problem, "Connection failed"):
                    s.authorize(service, "")
            self.assertEqual(browser.call_count, 2)
            self.assertNotIn(configured["NKSHAWA_APPLE_MUSIC_TOKEN"], browser.call_args.args[0])
            params = parse_qs(urlsplit(browser.call_args_list[0].args[0]).query)
            self.assertEqual(params["client_id"], ["C"*32])

    def test_refresh_rotation(self):
        data = dict(access="old", refresh="RT", expires=0, client="app")
        s.save(s.SP, data)
        with patch.object(s, "request", side_effect=[dict(access_token="fresh", expires_in=3600), {"items":[]}]):
            self.assertEqual(s.list_library(s.SP, data), [])
        self.assertEqual(s.read(s.SP)["refresh"], "RT")
        self.assertEqual(data["access"], "fresh")

    def test_spotify_item_and_track(self):
        t = {"name":"Test", "artists":[{"name":"Artist"}]}
        with patch.object(s, "read", return_value={}), patch.object(s, "page", side_effect=[
                {"items":[{"item":t}], "next":"ignored"}, {"items":[{"track":t}]}]):
            self.assertEqual(list(s.tracks(s.SP, "x")), [("Test","Artist")]*2)

    def test_apple_music(self):
        with patch.object(s, "read", return_value={}), patch.object(s, "page", return_value={
                "data":[{"id":"p.1", "attributes":{"name":"Test", "artistName":"Artist"}}]}):
            self.assertEqual(s.list_library(s.AM, {}), [{"name":"Test", "key":"p.1"}])
            self.assertEqual(list(s.tracks(s.AM, "p.1")), [("Test", "Artist")])

    def test_queue(self):
        s.handle(dict(service=s.SP,cmd="hub-art",items=[{"url":"https://i.ytimg.com/sample.jpg"}]))
        job = s.PENDING.get_nowait()
        s.handle(dict(service=s.SP,cmd="hub-toggle",id=job["id"]))
        with self.assertRaises(s.Problem):
            s.run(job)
        job['state'] = 'Cancelled'
        s.handle(dict(service=s.SP,cmd="hub-toggle",id=job["id"]))
        with patch.object(s, "artwork") as download:
            s.run(s.PENDING.get_nowait())
            download.assert_called_once()
        self.assertEqual(s.JOBS[job["id"]]["progress"], 1)

    def test_reject_offsite_and_non_image(self):
        with self.assertRaises(s.Problem):
            s.artwork({}, "https://example.org/test")
        with patch.object(s.requests, "get") as call:
            r = call.return_value.__enter__.return_value
            r.headers = {"Content-Type":"audio/mp4"}
            r.status_code = 200
            with self.assertRaises(s.Problem):
                s.artwork({}, "https://i.ytimg.com/test")
            r.iter_content.assert_not_called()

    def test_import_manager(self):
        import ytmusicapi
        fake = Mock()
        fake.search.return_value = [dict(videoId="example0001", title="Track", artists=[dict(name="Artist")])]
        job = dict(cancel=threading.Event(), service=s.AM, title="Example", key="p1")
        with patch.object(s, "tracks", return_value=[("Track","Artist")]*2), patch.object(ytmusicapi, "YTMusic", return_value=fake):
            s.run(job)
        fake.search.assert_called_once()
        self.assertEqual(self.emit.call_args.kwargs["service"], s.AM)
        self.assertEqual(len(self.emit.call_args.kwargs["rows"]), 2)
        path = next(s.DOWNLOADS.glob("*.json"))
        self.assertEqual(len(s.json.loads(path.read_text())["items"]), 2)

    def test_cover_write(self):
        with patch.object(s.requests, "get") as call:
            r = call.return_value.__enter__.return_value
            r.headers = {"Content-Type":"image/png"}
            r.status_code = 200
            r.iter_content.return_value = [b"fake-cover"]
            s.artwork(dict(cancel=threading.Event()), "https://i.ytimg.com/example.png")
        self.assertEqual(next(s.DOWNLOADS.glob("*.png")).read_bytes(), b"fake-cover")

    def test_spotify_access_denied_guidance(self):
        with patch.object(s.requests, "request", return_value=Mock(status_code=403)):
            with self.assertRaisesRegex(s.Problem, "Spotify denied access"):
                s.request("https://api.spotify.com/v1/me/playlists")
            with self.assertRaisesRegex(s.Problem, "Access denied"):
                s.request("https://api.music.apple.com/v1/me/library/playlists")

    def test_invalid_app(self):
        r = Mock(status_code=400)
        r.json.return_value = {"error":"invalid_client"}
        with patch.object(s.requests, "request", return_value=r):
            with self.assertRaisesRegex(s.Problem, "Invalid developer credential"):
                s.exchange({"client_id":"bad"})
            r.json.return_value = {"error":"invalid_grant"}
            with self.assertRaisesRegex(s.Problem, "Sign in again"):
                s.exchange({"client_id":"old"})

    def test_login_persists_during_playlist_outage(self):
        obj = {"access":"test-access","refresh":"test-refresh","expires":9999999999,"client":"test"}
        with patch.object(s, "authorize", return_value=obj), patch.object(s, "list_library", side_effect=s.Problem("Try again later")):
            s.refresh(s.SP, "test")
        self.assertEqual(s.read(s.SP), obj)
        self.emit.assert_any_call(message="Try again later")

    def test_disconnected_apple_unchanged(self):
        s.save(s.AM, {"user":"demo"})
        with patch.object(s, "authorize", side_effect=s.Problem("Access denied")):
            s.refresh(s.SP, "test")
        self.assertEqual(s.read(s.AM), {"user":"demo"})
        self.assertFalse(s.vault(s.SP).exists())
