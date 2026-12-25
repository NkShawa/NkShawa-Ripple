"""No network. Validate timed lyric and plain text responses."""
from pathlib import Path
import os
import runpy
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch, Mock


class LyricResponses(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        with patch.dict(os.environ, LOCALAPPDATA=folder.name):
            bridge = runpy.run_path(str(Path(__file__).resolve().parents[1] / 'bridge.py'))
        self.addCleanup(bridge['db'].close)
        self.perform = bridge['perform']
        self.api = Mock()
        self.api.get_watch_playlist.return_value = {'lyrics':'fixture'}
        self.emit = Mock()

    def result(self):
        with patch.dict(self.perform.__globals__, api=lambda:self.api, emit=self.emit):
            self.perform(dict(op='lyrics', id='example0001', seq=62))
        self.assertEqual(self.emit.call_args.kwargs['seq'], 62)
        return self.emit.call_args.kwargs

    def test_timestamps(self):
        self.api.get_lyrics.return_value = {'lyrics':[
            SimpleNamespace(text='One', start_time=2005),
            SimpleNamespace(text='Two', start_time=61099)], 'source':'Example'}
        data = self.result()
        self.assertEqual(data['msg'], '[00:02.005]One\n[01:01.099]Two')
        self.assertEqual(data['credit'],'Example')

    def test_plain(self):
        self.api.get_lyrics.return_value = {'lyrics':'One\nTwo'}
        self.assertEqual(self.result()['msg'],'One\nTwo')

    def test_fallback(self):
        self.api.get_lyrics.side_effect = [ValueError(),{'lyrics':'Plain'}]
        self.assertEqual(self.result()['msg'],'Plain')

    def test_missing(self):
        self.api.get_watch_playlist.return_value = {}
        self.assertEqual(self.result()['msg'],'Для цієї пісні немає тексту.')
        self.api.get_lyrics.assert_not_called()

    def test_gaps(self):
        self.api.get_lyrics.return_value = {'lyrics':[
            SimpleNamespace(text='One', start_time=2005, end_time=3000),
            SimpleNamespace(text='Two', start_time=61099, end_time=64000)]}
        self.assertEqual(self.result()['msg'], '[00:02.005]One\n[00:03.000]♪\n[01:01.099]Two\n[01:04.000]♪')

    def lookup(self, results):
        response = Mock(headers={'Content-Type':'application/json; charset=utf-8'})
        response.json.return_value = results
        with patch('requests.get',return_value=response) as fetch, patch.dict(
                self.perform.__globals__, api=lambda:self.api, emit=self.emit):
            self.perform(dict(op='lyrics', lookup=True, seq=62, title='A', artist='B', duration=180))
        self.api.get_watch_playlist.assert_not_called()
        self.assertEqual(fetch.call_args.kwargs['params'],dict(track_name='A',artist_name='B'))
        return self.emit.call_args.kwargs['msg']

    def test_nearest_recording(self):
        x = dict(trackName='a',artistName='b',duration=179,syncedLyrics='[00:03.00]Test')
        self.assertEqual(self.lookup([x,dict(x,duration=182,syncedLyrics='[00:06]Other')]),x['syncedLyrics'])

    def test_other_versions(self):
        x = dict(trackName='A',artistName='B',duration=180,syncedLyrics='[00:03.00]Test')
        self.assertEqual(self.lookup([dict(x,duration=183),dict(x,artistName='X'),dict(x,trackName='A Live'),
                                      dict(x,syncedLyrics='plain')]),'')
