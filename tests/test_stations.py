"""Radio directory tests with synthetic, non-routable examples. No live feeds."""
import os
import runpy
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]


def row(name, key, tags="news,talk", url="https://station.example/talk"):
    return dict(name=name, stationuuid=f"40000000-1111-2222-3333-{key:012d}",
                tags=tags, url_resolved=url, countrycode="UA", country="Ukraine",
                codec="MP3", bitrate=128, lastcheckok=1)


class DirectoryTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        with patch.dict(os.environ, LOCALAPPDATA=tmp.name):
            module = runpy.run_path(str(ROOT / "bridge.py"))
        self.g = module["stations_command"].__globals__
        self.addCleanup(self.g["db"].close)
        self.events = []
        self.g["emit"] = lambda **event: self.events.append(event)

    def test_search_matches_are_separate_and_only_return_metadata(self):
        g = self.g
        g["match_query"] = 5
        sentinel = {"kept": "existing"}
        g["station_cache"] = sentinel
        calls = []
        def directory(q):
            calls.append(q)
            return g["parse_stations"]([row("An FM example", 3), row("FM", 2), row("FM One", 1)])
        with patch.dict(g, search_stations=directory):
            g["station_matches"](dict(seq=5, query=" FM "))
            g["station_matches"](dict(seq=5, query="fm"))
            g["station_matches"](dict(seq=5, query="fm", refresh=True))
        self.assertEqual(calls, ["FM", "fm"])
        self.assertIs(g["station_cache"], sentinel)
        result = self.events[-1]["rows"]
        self.assertEqual([item["name"] for item in result], ["FM", "FM One", "An FM example"])
        self.assertEqual(set(result[0]), {"name", "country", "description"})

    def test_main_search_handles_name_and_prefix(self):
        g = self.g
        g["match_query"] = 2
        calls = []
        def directory(q):
            calls.append(q)
            if q == "Байрактар":
                return g["parse_stations"]([row("Радіо Байрактар", 3, "various")])
            return [], {}
        with patch.dict(g, search_stations=directory):
            g["station_matches"](dict(seq=2, query=" radio    Байрактар ", radio_hint=True))
        self.assertEqual(calls, ["radio Байрактар", "Байрактар"])
        self.assertEqual(self.events[0]["rows"][0]["name"], "Радіо Байрактар")

    def test_match_errors_and_late_replies_are_isolated(self):
        g = self.g
        g["match_query"] = 6
        def late(q):
            g["match_query"] = 7
            return [], {}
        with patch.dict(g, search_stations=late):
            g["station_matches"](dict(seq=6, query="late"))
            g["station_matches"](dict(seq=4, query="stale"))
        self.assertFalse(self.events)
        g["match_query"] = 7
        with patch.dict(g, search_stations=lambda q: self.fail("unexpected request")):
            g["station_matches"](dict(seq=7, query=" "))
        self.assertEqual(self.events[-1], dict(op="station_matches", seq=7, rows=[]))
        def offline(q):
            raise RuntimeError("offline")
        with patch.dict(g, search_stations=offline):
            g["station_matches"](dict(seq=7, query="test"))
        self.assertEqual(self.events[-1], dict(op="error", task="station_matches", seq=7))

    def test_directory_entries_and_labels(self):
        rows, links = self.g["parse_stations"]([
            row("News", 1, url="http://station.example/first"),
            row("News", 2), row("Pop music", 3, "news,music"),
            row("Radio One", 4, "jazz,news,talk"), row("No category", 5, ""),
            row("Dead", 6) | {"lastcheckok": 0}, None, {}])
        self.assertEqual(len(rows), 4)
        self.assertEqual(len(links), 1)
        self.assertEqual(rows[0]["name"], "News")
        self.assertTrue(rows[0]["playable"])
        self.assertIn("128 kbps", rows[0]["description"])
        self.assertEqual(links[rows[0]["id"]], "https://station.example/talk")
        self.assertTrue(all("url" not in r for r in rows))

    def test_directory_tags_are_never_displayed(self):
        station = row("Радіо Байрактар", 8, "propaganda,various") | {
            "language": "ukrainian", "bitrate": 320, "homepage": "https://www.radiobayraktar.ua/"}
        rows, links = self.g["parse_stations"]([station])
        self.assertEqual(rows[0]["description"], "Ukraine  ·  Ukrainian  ·  MP3  ·  320 kbps")
        self.assertEqual(rows[0]["homepage"], station["homepage"])
        self.assertNotIn("tags", rows[0])
        self.assertFalse(links)

    def test_private_addresses_and_schemes(self):
        for uri in ["file:///C:/test", "https://127.0.0.1/", "http://localhost/",
                    "https://10.1.2.3/", "http://[::1]/", "https://name@host.example/",
                    "http://station.local/", "https://bad.example:99999/"]:
            self.assertFalse(self.g["broadcast_url"](uri))
        with patch("socket.getaddrinfo", return_value=[(2, 1, 6, "", ("192.168.0.2", 443))]):
            self.assertFalse(self.g["broadcast_url"]("https://station.example", resolve=True))

    def test_stale_response_and_unknown_id(self):
        g = self.g
        g["station_query"] = 3
        with patch.dict(g, search_stations=lambda q: self.fail("stale network request")):
            g["stations_command"](dict(op="stations", seq=2, query="old"))
        self.assertEqual([], self.events)
        g["stations_command"](dict(op="tune", seq=7, id="https://unknown.example"))
        self.assertEqual(self.events[-1], dict(op="error", task="tune", seq=7))

    def test_mirror_fallback_without_account_data(self):
        req = self.g["requests"]
        with patch.object(req, "get") as get:
            response = unittest.mock.MagicMock()
            response.__enter__.return_value = response
            response.status_code = 200
            response.json.return_value = [row("Local news", 1)]
            get.side_effect = [req.Timeout(), response]
            rows, _ = self.g["search_stations"]("діалог")
            self.assertTrue(rows[0]["playable"])
            self.assertEqual(get.call_count, 2)
            self.assertEqual(get.call_args.kwargs["params"]["name"], "діалог")
            self.assertEqual(set(get.call_args.kwargs["headers"]), {"User-Agent", "Accept"})

    def test_rate_limit_does_not_retry(self):
        with patch.object(self.g["requests"], "get") as get:
            get.return_value.__enter__.return_value.status_code = 429
            with self.assertRaises(RuntimeError):
                self.g["search_stations"]("")
            get.assert_called_once()


if __name__ == "__main__":
    unittest.main()
