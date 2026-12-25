import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("studio_tools", Path(__file__).resolve().parents[1] / "studio_tools.py")
tools = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tools)


class Metadata:
    def __init__(self):
        self.calls = 0

    def search(self, query, filter, limit):
        self.calls += 1
        assert filter == "songs"
        return [{"videoId": "example0001", "title": "Example",
                 "artists": [{"name": "Example Artist"}], "duration_seconds": 120}]


class StudioTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_csv_order_duplicates_and_artist_check(self):
        f = self.root / "tracklist.csv"
        f.write_text("Track Name,Artist Name(s)\nExample,Example Artist\nExample,Wrong artist\nExample,Example Artist\n", encoding="utf-8-sig")
        yt = Metadata()
        data = tools.transfer(f, yt)
        self.assertEqual(data["total"], 3)
        self.assertEqual([r["id"] for r in data["rows"]], ["example0001"] * 2)
        self.assertEqual(yt.calls, 2)

    def test_json_export(self):
        f = self.root / "list.json"
        f.write_text(json.dumps({"playlists": [{"items": [{"track": {
            "trackName": "Example", "artistName": "Example Artist"}}, {"track": None}]}]}))
        self.assertEqual(tools.transfer(f, Metadata())["rows"][0]["duration"], 120)

    def test_invalid_format(self):
        f = self.root / "list.csv"
        f.write_text("hello\n")
        self.assertIn("error", tools.transfer(f, Metadata()))

    def test_cancel(self):
        with patch.object(tools, "pick", return_value=None):
            self.assertEqual(tools.main(dict(op="import-list", folder=str(self.root))), {"error": ""})


if __name__ == "__main__":
    unittest.main()
