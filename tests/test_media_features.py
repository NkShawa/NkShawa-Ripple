import os
import runpy
import tempfile
import threading
from pathlib import Path
import unittest
from unittest.mock import Mock, patch


class MediaFeatures(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.temp = Path(tmp.name)
        root = Path(__file__).resolve().parents[1]
        with patch.dict(os.environ, LOCALAPPDATA=tmp.name):
            self.bridge = runpy.run_path(str(root / 'bridge.py'))
            self.jobs = runpy.run_path(str(root / 'services.py'))
        self.addCleanup(self.bridge['db'].close)

    def ranges(self, segments):
        response = Mock(status_code=200)
        response.json.return_value = [dict(videoID='example0002',segments=[dict(category='intro',segment=[0,50])]),
                                      dict(videoID='example0001',segments=segments)]
        with patch('requests.get',return_value=response) as fetch:
            result = self.bridge['skip_ranges']('example0001',100)
        self.assertNotIn('example0001',str(fetch.call_args))
        self.assertRegex(fetch.call_args.args[0],r'/[a-f0-9]{4}$')
        return result

    def test_overlap(self):
        self.assertEqual(self.ranges([dict(category='outro',segment=[91,100]),
                                      dict(category='intro',segment=[0,7]),
                                      dict(category='music_offtopic',segment=[4,15])]),[[0,15],[91,100]])

    def test_reject_wrong_version(self):
        self.assertEqual(self.ranges([dict(category='intro',segment=[0,15],videoDuration=270),
                                      dict(category='intro',segment=[-1,4]),
                                      dict(category='sponsor',segment=[45,25]),
                                      dict(category='outro',segment=[91,250]),
                                      dict(category='intro',segment=[1,20],actionType='mute'),
                                      dict(category='preview',segment=[4,15])]),[])

    def test_reject_whole_track(self):
        self.assertEqual(self.ranges([dict(category='intro',segment=[0,55]),
                                      dict(category='outro',segment=[55,100])]),[])

    def test_offline(self):
        event=threading.Event()
        source=self.temp/'silence.opus'
        source.write_bytes(bytes(512))
        job=dict(files=[str(source)],service='',cancel=event)
        dest=self.jobs['DOWNLOADS']/'Offline'/source.name
        with patch.dict(self.jobs['run'].__globals__,emit=Mock()):
            self.jobs['run'](job)
            self.assertEqual(source.read_bytes(),dest.read_bytes())
            dest.write_bytes(b'unchanged')
            self.jobs['run'](job)
            self.assertEqual(dest.read_bytes(),b'unchanged')
            event.set()
            with self.assertRaises(self.jobs['Problem']):
                self.jobs['run'](job)

    def test_gain(self):
        gain=self.bridge['file_gain']
        self.assertEqual(gain({'replaygain_track_gain':['-7.03 dB']}),-7.03)
        self.assertEqual(gain({'replaygain_track_gain':['+99 dB']}),12)
        self.assertEqual(gain({'replaygain_track_gain':['NaN']}),0)
