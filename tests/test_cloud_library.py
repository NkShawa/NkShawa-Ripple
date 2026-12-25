"""Offline unittest suite for services.collections(service, token, kind)."""
from pathlib import Path
import importlib.util
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("services", Path(__file__).resolve().parents[1] / "services.py")
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)


class CloudLibraryCollections(unittest.TestCase):
    def setUp(self):
        self.sp_token = {"access": "sp-fake", "expires": 9_999_999_999}
        self.am_token = {"developer": "am-dev-fake", "user": "am-user-fake"}

    def test_spotify_albums_names_and_pagination(self):
        pages = [
            {
                "items": [
                    {"album": {"id": "alb-1", "name": "First Album"}},
                    {"album": {"id": "alb-2", "name": "Second Album"}},
                    {"album": {"id": "", "name": "Missing Id"}},
                    {"album": None},
                ],
                "next": "https://api.spotify.com/v1/me/albums?offset=4&limit=50",
            },
            {
                "items": [
                    {"album": {"id": "alb-3", "name": "Third Album"}},
                    {"album": {"id": "alb-4", "name": ""}},
                ],
                "next": None,
            },
        ]
        calls = []

        def fake_page(service, path, params, token):
            calls.append((service, path, dict(params or {}), token))
            return pages[len(calls) - 1]

        with patch.object(s, "page", side_effect=fake_page):
            rows = s.collections(s.SP, self.sp_token, "albums")

        self.assertEqual(
            rows,
            [
                {"name": "First Album", "key": "alb-1"},
                {"name": "Second Album", "key": "alb-2"},
                {"name": "Third Album", "key": "alb-3"},
            ],
        )
        self.assertEqual(len(calls), 2)
        self.assertEqual(calls[0][0], s.SP)
        self.assertEqual(calls[0][1], "/me/albums")
        self.assertEqual(calls[0][2].get("offset"), 0)
        self.assertEqual(calls[0][3], self.sp_token)
        self.assertEqual(calls[1][1], "/me/albums")
        self.assertEqual(calls[1][2].get("offset"), 4)

    def test_spotify_artists_names_and_after_pagination(self):
        pages = [
            {
                "artists": {
                    "items": [
                        {"id": "art-1", "name": "Artist One"},
                        {"id": "art-2", "name": "Artist Two"},
                        {"id": "art-empty", "name": ""},
                    ],
                    "cursors": {"after": "art-2"},
                    "next": "https://api.spotify.com/v1/me/following?type=artist&after=art-2",
                }
            },
            {
                "artists": {
                    "items": [
                        {"id": "art-3", "name": "Artist Three"},
                    ],
                    "cursors": {"after": None},
                    "next": None,
                }
            },
        ]
        calls = []

        def fake_page(service, path, params, token):
            calls.append((service, path, dict(params or {}), token))
            return pages[len(calls) - 1]

        with patch.object(s, "page", side_effect=fake_page):
            rows = s.collections(s.SP, self.sp_token, "artists")

        self.assertEqual(
            rows,
            [
                {"name": "Artist One", "key": "art-1"},
                {"name": "Artist Two", "key": "art-2"},
                {"name": "Artist Three", "key": "art-3"},
            ],
        )
        self.assertEqual(len(calls), 2)
        self.assertEqual(calls[0][0], s.SP)
        self.assertEqual(calls[0][1], "/me/following")
        self.assertEqual(calls[0][2].get("type"), "artist")
        self.assertNotIn("after", calls[0][2])
        self.assertEqual(calls[0][3], self.sp_token)
        self.assertEqual(calls[1][1], "/me/following")
        self.assertEqual(calls[1][2].get("type"), "artist")
        self.assertEqual(calls[1][2].get("after"), "art-2")

    def test_apple_albums_names_and_pagination(self):
        pages = [
            {
                "data": [
                    {"id": "l.alb1", "attributes": {"name": "Apple Album One"}},
                    {"id": "l.alb2", "attributes": {"name": "Apple Album Two"}},
                    {"id": "l.noname", "attributes": {}},
                ],
                "next": "/v1/me/library/albums?offset=3",
            },
            {
                "data": [
                    {"id": "l.alb3", "attributes": {"name": "Apple Album Three"}},
                ],
            },
        ]
        calls = []

        def fake_page(service, path, params, token):
            calls.append((service, path, dict(params or {}), token))
            return pages[len(calls) - 1]

        with patch.object(s, "page", side_effect=fake_page):
            rows = s.collections(s.AM, self.am_token, "albums")

        self.assertEqual(
            rows,
            [
                {"name": "Apple Album One", "key": "l.alb1"},
                {"name": "Apple Album Two", "key": "l.alb2"},
                {"name": "Apple Album Three", "key": "l.alb3"},
            ],
        )
        self.assertEqual(len(calls), 2)
        self.assertEqual(calls[0][0], s.AM)
        self.assertEqual(calls[0][1], "/me/library/albums")
        self.assertEqual(calls[0][2].get("offset"), 0)
        self.assertEqual(calls[0][3], self.am_token)
        self.assertEqual(calls[1][1], "/me/library/albums")
        self.assertEqual(calls[1][2].get("offset"), 3)

    def test_apple_artists_names_and_pagination(self):
        pages = [
            {
                "data": [
                    {"id": "r.art1", "attributes": {"name": "Apple Artist One"}},
                ],
                "next": "/v1/me/library/artists?offset=1",
            },
            {
                "data": [
                    {"id": "r.art2", "attributes": {"name": "Apple Artist Two"}},
                    {"id": "", "attributes": {"name": "No Key"}},
                ],
            },
        ]
        calls = []

        def fake_page(service, path, params, token):
            calls.append((service, path, dict(params or {}), token))
            return pages[len(calls) - 1]

        with patch.object(s, "page", side_effect=fake_page):
            rows = s.collections(s.AM, self.am_token, "artists")

        self.assertEqual(
            rows,
            [
                {"name": "Apple Artist One", "key": "r.art1"},
                {"name": "Apple Artist Two", "key": "r.art2"},
            ],
        )
        self.assertEqual(len(calls), 2)
        self.assertEqual(calls[0][0], s.AM)
        self.assertEqual(calls[0][1], "/me/library/artists")
        self.assertEqual(calls[0][2].get("offset"), 0)
        self.assertEqual(calls[1][1], "/me/library/artists")
        self.assertEqual(calls[1][2].get("offset"), 1)

    def test_empty_and_repeated_cursor_stops_cleanly(self):
        with patch.object(s, "page", return_value={"items": [], "next": None}) as mock_page:
            self.assertEqual(s.collections(s.SP, self.sp_token, "albums"), [])
            self.assertEqual(mock_page.call_count, 1)

        with patch.object(
            s,
            "page",
            return_value={
                "artists": {
                    "items": [{"id": "art-1", "name": "Same"}],
                    "cursors": {"after": "art-1"},
                    "next": "https://api.spotify.com/v1/me/following?type=artist&after=art-1",
                }
            },
        ) as mock_page:
            rows = s.collections(s.SP, self.sp_token, "artists")
            self.assertGreaterEqual(len(rows), 1)
            self.assertLessEqual(mock_page.call_count, 12)


if __name__ == "__main__":
    unittest.main()
