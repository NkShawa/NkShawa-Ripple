"""Catalog metadata only. No sign-in, network or playback."""
import os
from pathlib import Path
import runpy
import tempfile
import unittest
from unittest.mock import Mock, patch


class CatalogTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        root = Path(__file__).resolve().parents[1]
        with patch.dict(os.environ, LOCALAPPDATA=folder.name):
            module = runpy.run_path(str(root / 'bridge.py'))
            self.catalog = runpy.run_path(str(root / 'services.py'))['catalog_search']
        self.addCleanup(module['db'].close)
        self.creators = module['search_creators']

    def test_group_person_and_channel(self):
        yt = Mock()
        yt.search.side_effect = [
            [dict(artist='Жадан і Собаки',browseId='UC1')],
            [dict(title='Жадан і Собаки',browseId='UC1'),dict(title='Сторонній',browseId='UC3'),
             dict(title='Жадан · канал',browseId='UC4')],
            [dict(artist='Сергій Жадан',browseId='UC2'),dict(artist='Інший Жадан',browseId='UC5')]]
        rows = self.creators(yt,'Жадан і Собаки',[],'uk')
        self.assertEqual([a['id'] for a in rows],['UC1','UC2','UC4'])
        self.assertEqual(yt.search.call_args.args[0],'Жадан')

    def test_partial_failure(self):
        yt = Mock()
        yt.search.side_effect = TimeoutError()
        rows = self.creators(yt,'Artist',[dict(artists=[dict(name='Artist',id='UC34')])],'en')
        self.assertEqual(rows[0]['id'],'UC34')

    def test_apple(self):
        req = Mock(return_value={'results':[dict(wrapperType='artist',artistName='Band',artistId=1),
            dict(kind='song',artistName='Band',trackName='Title',trackTimeMillis=222000,
                 trackId=2,artworkUrl100='https://bad.invalid/one',previewUrl='unused')]})
        with patch.dict(self.catalog.__globals__,request=req):
            a, t = self.catalog('am-search','Band')
        self.assertEqual(a['kind'],'catalog-artist')
        self.assertEqual(t['duration'],222)
        self.assertEqual(t['url'],'')
        self.assertNotIn('previewUrl',t)

    def test_missing_credentials(self):
        with patch.dict(os.environ,NKSHAWA_SOUNDCLOUD_TOKEN=''), patch('yt_dlp.YoutubeDL') as api:
            client = api.return_value.__enter__.return_value
            client.extract_info.return_value = {'entries': []}
            self.assertEqual(self.catalog('sc-search','Band'), [])
            self.assertFalse(client.extract_info.call_args.kwargs['download'])
        with self.assertRaisesRegex(Exception,'Connect Spotify'):
            self.catalog('sp-search','Band')

    def test_spotify(self):
        page=Mock(return_value=dict(artists=dict(items=[dict(id='a',name='Band')]),
                                    tracks=dict(items=[dict(id='t',name='Test',artists=[dict(name='Band')])])))
        with patch.dict(self.catalog.__globals__,page=page,read=Mock(),vault=Mock()):
            self.assertEqual([r['source'] for r in self.catalog('sp-search','Band')],['Spotify']*2)
        self.assertEqual(page.call_args.args[1],'/search')

    def test_soundcloud(self):
        req=Mock(side_effect=[[dict(username='Band',urn='urn:sc:users:1')],
                              dict(collection=[dict(title='Test',id=2,urn='urn:sc:tracks:2',user=dict(username='Band'))])])
        with patch.dict(os.environ,NKSHAWA_SOUNDCLOUD_TOKEN='example'),patch.dict(self.catalog.__globals__,request=req):
            rows = self.catalog('sc-search','Band')
            self.assertEqual([r['kind'] for r in rows],['catalog-artist','song'])
            self.assertEqual(rows[1]['source'], 'SoundCloud')
            self.assertEqual(rows[1]['title'], 'Test')
