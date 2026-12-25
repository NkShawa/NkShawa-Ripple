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

    def test_icon_survives_duplicate_station_and_search_exposes_only_its_key(self):
        g = self.g
        g["match_query"] = 1
        icon = "https://icons.example/logos/a.png"
        first = row("Example FM", 11)
        second = row("Example FM", 12) | {"favicon": icon}
        for stations in ([first, second], [second, first]):
            rows, _ = g["parse_stations"](stations)
            self.assertEqual(len(rows), 1)
            self.assertRegex(rows[0]["logo"], "^[0-9a-f]{36}$")
            self.assertEqual(g["logo_sources"][rows[0]["logo"]], icon)
        with patch.dict(g, search_stations=lambda q: (rows, {})):
            g["station_matches"](dict(seq=1, query="Example"))
        entry = self.events[-1]["rows"][0]
        self.assertEqual(entry["logo"], rows[0]["logo"])
        self.assertEqual(set(entry), {"name", "country", "description", "logo"})
        self.assertNotIn(icon, str(self.events))

    def test_missing_or_invalid_icons_fall_back_without_network_access(self):
        g = self.g
        for value in (None, "", 52, "file:///a.png", "https://user@host.example/a.ico",
                      "https://127.0.0.1/a.jpg", "https://host.example:9443/a.svg",
                      "https://host.example/index.html", "https://host.example/live.mp3"):
            rows, _ = g["parse_stations"]([row("One", 22) | {"favicon": value}])
            self.assertNotIn("logo", rows[0])
        self.assertEqual(g["logo_url"]("//icons.example/a.ICO#v"), "https://icons.example/a.ICO")
        with patch.object(g["socket"], "getaddrinfo",
                          return_value=[(2, 1, 6, "", ("10.0.0.1", 443))]):
            self.assertIsNone(g["fetch_logo"]("https://icons.example/a.png"))
        for invalid in (b"", b"<html>error</html>", b"<!ENTITY x><svg/>",
                        b"\x89PNG\r\n\x1a\n" + bytes(g["LOGO_MAX"])):
            self.assertFalse(g["logo_data_ok"](invalid))

    def test_touch_icon_falls_back_to_same_station(self):
        g = self.g
        for original, alternate in g["TOUCH_ICONS"].items():
            self.assertEqual(g["urlsplit"](original).netloc, g["urlsplit"](alternate).netloc)
            with patch.dict(g, fetch_logo=unittest.mock.Mock(side_effect=[TimeoutError(), b"ico"])):
                self.assertEqual(g["preferred_logo"](original), b"ico")
                self.assertEqual(g["fetch_logo"].call_args_list,
                                 [unittest.mock.call(alternate), unittest.mock.call(original)])

    def test_icon_host_is_pinned_and_response_is_bounded(self):
        g = self.g
        with patch.object(g["socket"], "getaddrinfo", return_value=[(2, 1, 6, "", ("1.1.1.1", 443))]), \
                patch("urllib3.HTTPSConnectionPool") as pool:
            http = pool.return_value.__enter__.return_value
            response = http.urlopen.return_value
            response.status = 200
            response.headers = {"Content-Type": "text/html"}
            url = "https://images.example/logo.png?v=3"
            self.assertIsNone(g["fetch_logo"](url))
            response.headers = {"Content-Type": "image/png", "Content-Length": str(g["LOGO_MAX"] + 1)}
            self.assertIsNone(g["fetch_logo"](url))
            response.read.assert_not_called()
            response.headers = {"Content-Type": "image/png"}
            response.read.return_value = b"\x89PNG\r\n\x1a\nfixture"
            self.assertEqual(g["fetch_logo"](url), response.read.return_value)
            response.read.assert_called_once_with(g["LOGO_MAX"] + 1, decode_content=False)
            self.assertEqual(pool.call_args.args, ("1.1.1.1", 443))
            self.assertEqual(pool.call_args.kwargs["assert_hostname"], "images.example")
            self.assertEqual(http.urlopen.call_args.args, ("GET", "/logo.png?v=3"))
            self.assertFalse(http.urlopen.call_args.kwargs["redirect"])
            self.assertEqual(set(http.urlopen.call_args.kwargs["headers"]),
                             {"Host", "User-Agent", "Accept", "Accept-Encoding"})

    def test_icon_cache_retry_and_stale_fallback(self):
        g = self.g
        key = g["register_logo"]("http://icons.example/station.png")
        path = g["COV"] / key
        stub = b"\x89PNG\r\n\x1a\nfixture"
        with patch.dict(g, fetch_logo=unittest.mock.Mock(return_value=stub)):
            g["station_logo"](key)
            g["station_logo"](key)
            g["fetch_logo"].assert_called_once_with("https://icons.example/station.png")
        self.assertEqual(path.read_bytes(), stub)
        os.utime(path, (1, 1))
        with patch.dict(g, fetch_logo=unittest.mock.Mock(side_effect=TimeoutError)):
            g["station_logo"](key)
            g["station_logo"](key)
            g["fetch_logo"].assert_called_once()
        self.assertTrue(all(event["ok"] for event in self.events))
        self.assertEqual(path.read_bytes(), stub)
        g["station_logo"]("f" * 36)
        self.assertFalse(self.events[-1]["ok"])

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
        self.assertEqual(set(links), {r["id"] for r in rows})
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
        self.assertEqual(links, {rows[0]["id"]: "https://station.example/talk"})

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
