"""Offline metadata tests. Never connect to the station."""
import runpy
import unittest
from pathlib import Path
from unittest.mock import patch

metadata = runpy.run_path(str(Path(__file__).parents[1] / "src" / "ether.py"))["metadata"]


class EtherTests(unittest.TestCase):
    def test_schedule(self):
        rows = [{"time": "21:04", "singer": "A", "song": "B"},
                {"time": "21:00", "song": "C"}, {"time": "20:55", "song": ""}]
        with patch.dict(metadata.__globals__, read=lambda *_: rows):
            self.assertEqual(metadata("bayraktar"), [
                {"time": "21:04", "title": "A — B"}, {"time": "21:00", "title": "C"}])

    def test_shared_server_matches_mount(self):
        sources = [{"listenurl": "https://example.org/other", "title": "Wrong"},
                   {"listenurl": "https://example.org/live", "title": "Right"}]
        for value in (sources, sources[1]):
            with patch.dict(metadata.__globals__, read=lambda *_: {"icestats": {"source": value}}):
                self.assertEqual(metadata("example.org|/live"), [{"title": "Right"}])
                self.assertEqual(metadata("example.org|/missing"), [])


if __name__ == "__main__":
    unittest.main()
