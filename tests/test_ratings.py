"""Run with the bundled Python. Uses an isolated profile and no network."""
import os
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch

VID = 'example0123'
ROOT = Path(__file__).resolve().parents[1]


class AccountTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        with patch.dict(os.environ, LOCALAPPDATA=directory.name):
            self.g = g = runpy.run_path(str(ROOT / 'bridge.py'))['api'].__globals__
        self.addCleanup(g['db'].close)
        self.events = []
        g['emit'] = lambda **kw: self.events.append(kw)
        self.client = g['YTMusic']
        g['YTMusic'] = Mock()
        self.yt = g['YTMusic'].return_value
        self.yt.rate_song.return_value = {}
        self.yt.get_liked_songs.return_value = {'tracks': []}
        self.profile = g['BASE'] / 'google.bin'
        self.pack = dict(mode='oauth', id='dummy', secret='dummy', token={'dummy': True})
        g['OAuthCredentials'] = Mock()
        g['store'](self.pack)
        delay = patch('time.sleep')
        delay.start()
        self.addCleanup(delay.stop)

    def call(self, op='rating', **kw):
        req = dict(op=op, seq=1, revision=0, id=VID, liked=True)
        req.update(kw)
        self.g['handle_ratings'](req, self.g['revision'])
        return self.events[-1]

    def test_library_reauth_only_for_current_expired_session(self):
        for reason, expected in (("SessionUnavailable", True), ("ProfileBusy", False)):
            with patch.dict(self.g, query=Mock(side_effect=self.g[reason]())):
                self.g["perform"]({"op": "library", "seq": 31})
                self.assertEqual(self.events[-1]["seq"], 31)
                self.assertIs(self.events[-1]["reauth"], expected)
        def stale(*args):
            self.g["revision"] += 1
            raise self.g["SessionUnavailable"]()
        with patch.dict(self.g, query=stale):
            self.g["perform"]({"op": "songs", "seq": 32})
            self.assertFalse(self.events[-1]["reauth"])
        with patch.dict(self.g, query=Mock(return_value=[])):
            self.g["perform"]({"op": "library", "seq": 33})
            self.assertEqual(self.events[-1], dict(op="library", seq=33, rows=[]))

    def test_sign_in_message_is_not_a_network_failure(self):
        message = {"button": {"buttonRenderer": {"navigationEndpoint": {"signInEndpoint": {}}}}}
        section = {"itemSectionRenderer": {"contents": [{"messageRenderer": message}]}}
        content = {"sectionListRenderer": {"contents": [section]}}
        tabs = [{"tabRenderer": {"content": content}}]
        body = {"contents": {"singleColumnBrowseResultsRenderer": {"tabs": tabs}}}
        # Use the bundled playlist parser and a synthetic HTTP 200 response.
        with patch.object(self.g["BaseYTMusic"], "_send_request", return_value=body):
            yt = self.client(location="UA", requests_session=self.g["Http"]())
            with self.assertRaises(self.g["SessionUnavailable"]):
                yt.get_playlist("LM", limit=None)
            for key in ("FEmusic_liked_playlists", "FEmusic_library_corpus_artists",
                        "FEmusic_liked_albums", "FEmusic_liked_videos", "FEmusic_history"):
                with self.subTest(key=key), self.assertRaises(self.g["SessionUnavailable"]):
                    yt._send_request("browse", {"browseId": key})
            self.assertIs(yt._send_request("browse", {"browseId": "FEmusic_home"}), body)
        self.yt.get_liked_songs.side_effect = self.g["SessionUnavailable"]()
        event = self.call("likes")
        self.assertTrue(event["reauth"])
        self.assertEqual(self.events[-2]["task"], "ratings")
        self.assertEqual(self.g["store"](), self.pack)
        message.clear()
        self.assertFalse(self.g["requires_signin"](body))

    def test_anonymous_library_does_not_replace_saved_account(self):
        self.yt.get_account_info.side_effect = KeyError("account")
        self.yt.get_library_playlists.return_value = []
        self.yt.get_liked_songs.side_effect = self.g["SessionUnavailable"]()
        with patch.dict(self.g, build_browser_headers=Mock(return_value={})):
            with self.assertRaises(self.g["SessionUnavailable"]):
                self.g["verify_and_save_cookie"]("dummy")
        self.assertEqual(self.g["store"](), self.pack)
        self.yt.get_library_playlists.assert_not_called()

    def test_unexpected_layout_is_not_signout(self):
        self.yt.get_liked_songs.side_effect = KeyError("unknown layout")
        event = self.call("likes")
        self.assertFalse(event["reauth"])
        self.assertNotIn("мережу", event["msg"])

    def test_guest_bootstrap_cannot_overwrite_profile(self):
        g = self.g
        http = g['BrowserHttp']()
        reply = g['requests'].Response()
        reply.status_code = 200
        reply.url = 'https://music.youtube.com/'
        reply.cookies.set('sid','guest',domain='.youtube.com',secure=True)
        with patch.object(g['Http'], 'request', return_value=reply):
            http.get(reply.url,headers={'User-Agent':'test'})
            self.assertFalse(http.updates)
            self.assertEqual(http.renewed('sid=original'),'sid=original')
            reply.url += 'youtubei/v1/browse'
            reply._content = b'{"responseContext":{"mainAppWebResponseContext":{"loggedOut":true}}}'
            http.post(reply.url,headers={'Authorization':'test','cookie':'sid=original'})
            self.assertFalse(http.updates)
            reply._content = b'{"error":"invalid"}'
            http.post(reply.url,headers={'Authorization':'test','cookie':'sid=original'})
            self.assertFalse(http.updates)

    def test_authentication_rejects_redirected_cookies(self):
        g=self.g
        http=g['BrowserHttp']()
        reply=g['requests'].Response()
        reply.url='https://music.youtube.com/youtubei/v1/browse'
        reply.status_code=200
        reply.history=[Mock()]
        reply._content=b'{}'
        reply.cookies.set('sid','guest',domain='.youtube.com',secure=True)
        with patch.object(g['Http'],'request',return_value=reply):
            http.post(reply.url,headers={'Cookie':'sid=original','Authorization':'test'})
        self.assertFalse(http.updates)

    def test_session_renewal_is_persistent_and_scoped(self):
        g = self.g
        profile = dict(mode='browser', cookie='sid=first; keep=abc', authuser='0')
        g['store'](profile)
        http = g['BrowserHttp']()
        reply = g['requests'].Response()
        reply.status_code = 200
        reply.url = 'https://music.youtube.com/youtubei/v1/browse'
        reply.cookies.set('sid', 'second', domain='.youtube.com', secure=True)
        reply.cookies.set('untrusted', 'no', domain='notyoutube.com', secure=True)
        reply.cookies.set('plain', 'no', domain='.youtube.com')
        reply.cookies.set('expired', 'no', domain='.youtube.com', secure=True, expires=1)
        with patch.object(g['Http'], 'request', return_value=reply):
            reply._content = b'{"responseContext":{}}'
            http.post(reply.url,headers={'Cookie':'sid=first','Authorization':'test'})
        updated = dict(profile, cookie=http.renewed(profile['cookie']))
        self.assertEqual(updated['cookie'], 'sid=second; keep=abc')
        self.assertTrue(g['save_renewal'](profile, updated, 0))
        self.assertEqual(g['session_config'](), updated)
        self.assertNotIn(b'sid=second', self.profile.read_bytes())
        # A response from an older window cannot overwrite the latest profile.
        g['save_renewal'](profile, dict(profile, cookie='sid=late'), 0)
        self.assertEqual(g['store'](), updated)
        g['change_account'](None, 'logout')
        g['save_renewal'](updated, profile, 0)
        self.assertFalse(self.profile.exists())

    def test_profile_changed_by_another_worker(self):
        g = self.g
        g['api']()
        g['api']()
        self.assertEqual(g['YTMusic'].call_count, 1)
        g['store'](dict(self.pack, token={'dummy': 'new'}))
        g['api']()
        self.assertEqual(g['YTMusic'].call_count, 2)
        self.assertEqual(g['YTMusic'].call_args.kwargs['auth'], {'dummy': 'new'})

    def test_rejected_read_reopens_profile_without_reposting(self):
        self.yt.get_liked_songs.side_effect = [
            self.g['SessionUnavailable'](), {'tracks': [{'videoId': VID}]}]
        self.assertTrue(self.call()['verified'])
        self.yt.rate_song.assert_called_once()
        self.assertEqual(self.g['YTMusic'].call_count, 2)

    def test_renewed_oauth_session_survives_restart(self):
        g = self.g
        from types import SimpleNamespace
        original = dict(self.pack, token=dict(access_token='old', refresh_token='keep', expires_at=5))
        g['store'](original)
        client = object.__new__(self.client)
        client.saved_profile, client.profile_revision = original, 0
        client._token = SimpleNamespace(access_token='new', expires_at=500)
        client.save_session()
        self.assertEqual(g['session_config']()['token'],
                         dict(access_token='new', refresh_token='keep', expires_at=500))

    def test_artist_groups_and_missing_sections(self):
        g = self.g
        record = dict(browseId="MPRE_album", title="North", year="2024")
        data = dict(name="Artist", monthlyListeners="2 млн слухачів на місяць",
                    songs=dict(results=[None, dict(videoId=VID, title="Wave", views="14K")]),
                    albums=dict(results=[record]), singles=dict(results=[record]))
        header, song, album = g["artist_rows"](data, "UC_test")
        self.assertEqual(header["listeners"], "2 млн")
        self.assertEqual(header["counts"], ["14K"])
        self.assertEqual((header["hits"], header["albums"], header["singles"], header["related"]), (1, 1, 0, 0))
        self.assertEqual(song["artist_id"], "UC_test")
        self.assertEqual(album["artist"], "2024")

    def test_artist_language_fallback(self):
        self.yt.context = {"context": {"client": {"hl": "en"}}}
        self.yt.get_artist.side_effect = [dict(name="Artist", description="bio"), KeyError("layout")]
        header, = self.g["get_artist_page"](self.yt, "UC_test", "uk")
        self.assertEqual(header["bio"], "bio")
        self.assertEqual(self.yt.context["context"]["client"]["hl"], "en")

    def test_subscription_requires_explicit_choice(self):
        channel = "UC" + "a" * 22
        req = dict(id=channel, seq=33)
        with self.assertRaises(ValueError):
            self.g["follow_artist"](req, 0)
        self.yt.subscribe_artist.assert_not_called()
        self.yt.subscribe_artist.return_value = {}
        self.yt.unsubscribe_artists.return_value = {}
        self.g["follow_artist"](dict(req, follow=True), 0)
        self.yt.subscribe_artist.assert_called_once_with(channel)
        self.assertTrue(self.events[-1]["following"])
        self.g["follow_artist"](dict(req, follow=False), 0)
        self.yt.unsubscribe_artists.assert_called_once_with([channel])
        self.assertFalse(self.events[-1]["following"])

    def test_like_and_unlike(self):
        self.yt.get_liked_songs.return_value = {'tracks': [{'videoId': VID}]}
        self.assertTrue(self.call()['verified'])
        self.yt.rate_song.assert_called_once_with(VID, self.g['LikeStatus'].LIKE)
        self.yt.get_liked_songs.return_value = {'tracks': []}
        self.assertTrue(self.call(seq=2, liked=False)['verified'])
        self.yt.rate_song.assert_called_with(VID, self.g['LikeStatus'].INDIFFERENT)

    def test_delayed_readback_never_reposts(self):
        self.yt.get_liked_songs.side_effect = [{'tracks': []}, {'tracks': [{'videoId': VID}]}]
        self.assertTrue(self.call()['verified'])
        self.yt.rate_song.assert_called_once()

    def test_unconfirmed(self):
        self.assertFalse(self.call()['verified'])
        self.yt.rate_song.assert_called_once()

    def test_invalid_id_and_session(self):
        for kw in [dict(id='xx'), dict(liked='true'), dict(seq=0), dict(revision=1)]:
            self.assertEqual(self.call(**kw)['op'], 'error')
        self.g['change_account'](None, 'logout')
        self.assertFalse(self.events[-1]['auth'])
        self.assertTrue(self.call(revision=1)['reauth'])
        self.yt.rate_song.assert_not_called()

    def test_timeout_and_expiry_preserve_account(self):
        self.yt.rate_song.side_effect = self.g['requests'].Timeout('private')
        event = self.call()
        self.assertFalse(event['reauth'])
        self.assertEqual(event['op'], 'error')
        self.assertNotIn('private', str(event))
        self.yt.rate_song.assert_called_once()
        self.yt.get_liked_songs.side_effect = RuntimeError('Server returned HTTP 401: Unauthorized')
        self.assertTrue(self.call('ratings')['reauth'])
        self.assertEqual(self.g['store'](), self.pack)

    def test_read_retries_and_full_playlist(self):
        tracks = [{'videoId': str(i).zfill(11), 'title': 'Test'} for i in range(530)]
        self.yt.get_liked_songs.side_effect = [self.g['requests'].Timeout(), {'tracks': tracks}]
        self.assertEqual(len(self.call('likes')['rows']), 530)
        self.assertEqual(len(self.events[-2]['ids']), 530)
        self.yt.get_liked_songs.assert_called_with(limit=None)
        self.yt.rate_song.assert_not_called()

    def test_session_survives_restart_and_temporary_lock(self):
        g = self.g
        g['ready']()
        self.assertTrue(self.events[-1]['auth'])
        with patch.dict(g, store=Mock(side_effect=[PermissionError(), self.pack])):
            g['ready']()
            self.assertTrue(self.events[-1]['auth'])
            self.assertFalse(self.events[-1].get('reauth'))
        with patch.dict(g, store=Mock(side_effect=PermissionError())):
            g['ready']()
            self.assertFalse(self.events[-1].get('reauth'))
            self.assertTrue(self.events[-1]['retry_profile'])
            self.assertFalse(g['needs_login'](g['ProfileBusy']()))
            with self.assertRaises(g['ProfileBusy']):
                g['api']()
        self.g['YTMusic'].assert_not_called()
        self.assertTrue(self.call('ratings', refresh=True)['refresh'])
        self.assertIn('auth', g['YTMusic'].call_args.kwargs)
        self.assertEqual(g['store'](), self.pack)

    def test_pending_request_does_not_cross_logins(self):
        self.g['change_account'](self.pack, 'new session')
        self.g['handle_ratings'](dict(op='rating', seq=2, id=VID, liked=True, revision=0), 0)
        self.yt.rate_song.assert_not_called()
        self.assertEqual(len(self.events), 1)


if __name__ == '__main__':
    unittest.main()
