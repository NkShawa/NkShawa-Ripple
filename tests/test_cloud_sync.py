from test_services import s
import unittest
from unittest.mock import patch
import tempfile
from pathlib import Path


class Sync(unittest.TestCase):
    def setUp(self):
        d = tempfile.TemporaryDirectory()
        self.addCleanup(d.cleanup)
        mocks = patch.multiple(s, BASE=Path(d.name), LIBRARIES={}, QUERIES={}, WORKERS=set())
        mocks.start()
        self.addCleanup(mocks.stop)
        for service in [s.SP, s.AM]:
            s.save(service, {'access': 'fixture'})

    def test_liked_and_album_tracks(self):
        song = dict(name='Title', id='1', artists=[{'name':'A'}])
        with patch.object(s, 'page', return_value={'items':[{'track':song}, {'track':None}]}), patch.object(s, 'emit') as sent:
            s.sync_section(s.SP, 1)
            row = sent.call_args.kwargs['libraries'][0]
            self.assertIn('A', row['name'])
            self.assertEqual(list(s.tracks(s.SP, row['key'])), [('Title','A')])
        with patch.object(s, 'page', return_value={'items':[song]}) as req:
            self.assertEqual(list(s.tracks(s.SP, 'album:a/b')), [('Title','A')])
            self.assertEqual(req.call_args.args[1], '/albums/a%2Fb/tracks')

    def test_apple_import(self):
        song = {'id':'1','attributes':{'name':'Title','artistName':'A'}}
        with patch.object(s, 'page', return_value={'data':[song]}) as req, patch.object(s, 'emit') as sent:
            s.sync_section(s.AM, 2)
            row = sent.call_args.kwargs['libraries'][0]
            self.assertEqual(row['key'],'album:1')
            self.assertEqual(list(s.tracks(s.AM, row['key'])), [('Title','A')])
            self.assertEqual(req.call_args.args[1], '/me/library/albums/1/tracks')
            s.sync_section(s.AM, 1)
            self.assertEqual(list(s.tracks(s.AM,'saved:songs')), [('Title','A')])
            self.assertEqual(req.call_args.args[1], '/me/library/songs')

    def test_disconnect_during_load(self):
        def cancel(*args):
            s.refresh(s.SP, unlink=True)
            return [dict(name='Test',key='A')]
        with patch.object(s,'collections',side_effect=cancel), patch.object(s,'emit'):
            s.sync_section(s.SP,2)
            self.assertNotIn(s.SP, s.LIBRARIES)

    def test_latest_request_wins(self):
        with patch.object(s.threading,'Thread') as worker, patch.object(s,'sync_section') as sync, patch.object(s,'emit'):
            for section in [1,2,0,3]:
                s.schedule_sync(s.SP, section)
            worker.assert_called_once()
            worker.call_args.kwargs['target']()
            sync.assert_called_once_with(s.SP,3)
            self.assertFalse(s.WORKERS)

    def test_skip_superseded_page(self):
        def first(*args):
            s.QUERIES[s.SP] = 3
            return {'items':[{'album':{'name':'Album','id':'1'}}], 'next':'page2'}
        with patch.object(s,'page',side_effect=first) as req:
            s.sync_context.section = 2
            try:
                with self.assertRaises(s.Superseded):
                    s.collections(s.SP, {}, 'albums')
                req.assert_called_once()
            finally:
                s.sync_context.section = None

    def test_more_than_500_playlists(self):
        def page(service,path,params,token):
            offset=params['offset']
            return {'items':[dict(id=str(i),name=str(i)) for i in range(offset,offset+50)],
                    'next':str(offset+50) if offset<500 else None}
        with patch.object(s,'page',side_effect=page):
            self.assertEqual(len(s.list_library(s.SP,{})),550)

    def test_auto_skips_unchanged_and_partial_matches(self):
        import ytmusicapi
        from unittest.mock import Mock
        job = dict(key="test",service=s.SP,title="First",cancel=s.threading.Event())
        client=Mock()
        client.search.return_value=[dict(videoId="example0001",title="Track",artists=[dict(name="Artist")])]
        with patch.object(s,"DOWNLOADS",s.BASE), patch.object(s,"emit") as out, patch.object(ytmusicapi,"YTMusic",return_value=client), patch.object(s,"tracks",return_value=[("Track","Artist")]) as tracks:
            s.run(job)
            job["previous"] = out.call_args.kwargs["fingerprint"]
            out.reset_mock()
            client.search.reset_mock()
            s.run(job)
            client.search.assert_not_called()
            out.assert_not_called()
            job["title"]="Renamed"
            s.run(job)
            self.assertTrue(out.call_args.kwargs["automatic"])
            self.assertEqual(out.call_args.kwargs["previous"],job["previous"])
            self.assertEqual(len(list(s.BASE.glob("*.json"))),1)
            tracks.return_value=[("Track","Artist"),("Missing","Artist")]
            with self.assertRaises(s.Problem):
                s.run(job)
            self.assertFalse(any("rows" in c.kwargs and len(c.kwargs["rows"]) != c.kwargs["total"] for c in out.call_args_list))

    def test_auto_queue_fenced_per_service(self):
        links={"p":{"label":"Original","fingerprint":"known"}}
        s.LIBRARIES[s.SP]={"p":"Same"}
        with patch.multiple(s,JOBS={},PENDING=s.queue.Queue()):
            s.queue_updates(s.AM,links)
            self.assertFalse(s.JOBS)
            s.queue_updates(s.SP,links)
            s.queue_updates(s.SP,links)
            self.assertEqual(len(s.JOBS),1)
            self.assertEqual(s.PENDING.get_nowait()["previous"],"known")
