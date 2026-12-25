"""Field-specific searches with synthetic metadata only."""
import json
import os
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import Mock, patch


class AdvancedSearchTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        with patch.dict(os.environ, LOCALAPPDATA=tmp.name):
            module = runpy.run_path(str(Path(__file__).resolve().parents[1] / "bridge.py"))
        self.addCleanup(module["db"].close)
        self.yt = Mock()
        self.search = lambda **kw: module["advanced_search"](self.yt, json.dumps(kw))

    def test_artist_is_not_title(self):
        self.yt.search.return_value = [
            dict(videoId="track1", title="Берег 17", artists=[dict(name="Інші")]),
            dict(videoId="track2", title="Лінія", artists=[dict(name="Дует"), dict(name="Берег 17")],
                 album=dict(name="Пам’ять")),
        ]
        self.assertEqual([r["id"] for r in self.search(kind=0, artist="берег")], ["track2"])
        self.assertEqual(len(self.search(kind=0, name="лінія", artist="17 берег", album="ПАМ'ЯТЬ")), 1)
        self.assertFalse(self.search(kind=0, artist="берег", album="зима"))

    def test_categories_ignore_hidden_fields(self):
        for kind, key, raw in [
            (1, "artists", dict(artist="Orbit", browseId="UC001")),
            (2, "albums", dict(title="Orbit", browseId="MP001", artists=[dict(name="North")])),
            (3, "playlists", dict(title="Orbit", playlistId="PL001")),
        ]:
            self.yt.search.return_value = [None, raw]
            results = self.search(kind=kind, name="orbit", artist="North", album="hidden")
            self.yt.search.assert_called_with("orbit North" if kind == 2 else "orbit", filter=key, limit=60)
            self.assertEqual([r["kind"] for r in results], [key[:-1]])

    def test_playlist_browse_id(self):
        self.yt.search.return_value = [dict(resultType="playlist", browseId="VLPL001", title="Orbit")]
        results = self.search(kind=3, name="orbit")
        self.assertEqual([(r["kind"], r["id"]) for r in results], [("playlist", "PL001")])

    def test_empty(self):
        self.assertFalse(self.search(kind=0, artist="  "))
        self.assertFalse(self.search(kind=1, artist="hidden"))
        self.assertFalse(self.search(kind=-1, name="bad"))
        self.yt.search.assert_not_called()
