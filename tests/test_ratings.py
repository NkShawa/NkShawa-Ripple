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
            self.assertTrue(self.events[-1]['reauth'])
            with self.assertRaises(g['SessionUnavailable']):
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
