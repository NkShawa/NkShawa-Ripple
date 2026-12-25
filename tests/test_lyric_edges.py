"""Offline edge-case & regression tests for src/lyric_sync.py. No network access."""
import runpy
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

sync = runpy.run_path(str(Path(__file__).resolve().parents[1] / "src/lyric_sync.py"))


class TimedAndStampEdges(unittest.TestCase):
    def test_bom_and_header_tags_and_multi_timestamp(self):
        self.assertTrue(sync["timed"]("\ufeff[ar:Artist]\n[ti:Title]\n[00:05.12]Line"))
        self.assertTrue(sync["timed"]("[00:10.00][01:20.00]Repeated chorus"))
        self.assertTrue(sync["timed"]("<00:01.250>Word synced"))
        self.assertFalse(sync["timed"]("[00:65.00]Invalid seconds"))
        self.assertFalse(sync["timed"]("[00:05.00]   \n"))
        self.assertFalse(sync["timed"]("[00:05.00]x" * 30000))  # > 240_000 chars
        self.assertFalse(sync["timed"](None))
        self.assertFalse(sync["timed"](123))

    def test_stamp_boundaries(self):
        self.assertEqual(sync["stamp"](0), "[00:00.000]")
        self.assertEqual(sync["stamp"](59999), "[00:59.999]")
        self.assertEqual(sync["stamp"](60000), "[01:00.000]")
        self.assertEqual(sync["stamp"](3661005), "[61:01.005]")


class SimpleAndFetchEdges(unittest.TestCase):
    def test_simpmusic_field_priority(self):
        row = dict(
            videoId="example0001",
            lyrics="[00:01]Plain",
            syncedLyrics="[00:01]Line",
            richSyncLyrics="[00:01]<00:01>Rich",
            wordSyncedLyrics="[00:01]<00:01>Word",
        )
        self.assertEqual(sync["simple"]("example0001", lambda u: {"data": [row]}), "[00:01]<00:01>Word")
        row["wordSyncedLyrics"] = "not timed"
        self.assertEqual(sync["simple"]("example0001", lambda u: {"data": [row]}), "[00:01]<00:01>Rich")
        row["richSyncLyrics"] = ""
        self.assertEqual(sync["simple"]("example0001", lambda u: {"data": [row]}), "[00:01]Line")

    def test_simpmusic_success_false_and_null_data(self):
        self.assertEqual(sync["simple"]("example0001", lambda u: {"success": False, "data": "[00:01]Nope"}), "")
        self.assertEqual(sync["simple"]("example0001", lambda u: {"success": True, "data": None}), "")

    def test_fetch_status_size_and_encoding_guards(self):
        with patch.object(sync["requests"], "get") as mock_get:
            mock_get.return_value = SimpleNamespace(status_code=429, content=b"", headers={})
            with self.assertRaises(InterruptedError):
                sync["fetch"]("https://example.invalid/a")

            mock_get.return_value = SimpleNamespace(status_code=503, content=b"", headers={})
            with self.assertRaises(InterruptedError):
                sync["fetch"]("https://example.invalid/a")

            mock_get.return_value = SimpleNamespace(status_code=200, content=b"x" * 2_000_001, headers={})
            self.assertIsNone(sync["fetch"]("https://example.invalid/a"))

            mock_get.return_value = SimpleNamespace(
                status_code=200, content=b"\xff\xfeinvalid", headers={"Content-Type": "text/plain"}
            )
            self.assertIsNone(sync["fetch"]("https://example.invalid/a"))

            mock_get.return_value = SimpleNamespace(
                status_code=200, content="\ufeff[00:02.00]Hello".encode("utf-8"), headers={"Content-Type": "text/plain"}
            )
            self.assertEqual(sync["fetch"]("https://example.invalid/a"), "[00:02.00]Hello")


class LrclibAndResolveEdges(unittest.TestCase):
    def test_lrclib_album_tie_breaker_and_invalid_duration(self):
        req = dict(title="Song", artist="Band", album="Target Album", duration=200)
        rows = [
            dict(trackName="Song", artistName="Band", albumName="Other", duration=200, syncedLyrics="[00:01]Other"),
            dict(trackName="Song", artistName="Band", albumName="Target Album", duration=200, syncedLyrics="[00:01]Exact"),
        ]
        self.assertEqual(sync["lrclib"](req, lambda u, p=None: rows), "[00:01]Exact")
        self.assertEqual(sync["lrclib"](dict(req, duration=float("nan")), lambda u, p=None: rows), "")
        self.assertEqual(sync["lrclib"](dict(req, duration=float("inf")), lambda u, p=None: rows), "")
        self.assertEqual(sync["lrclib"](dict(req, duration=0), lambda u, p=None: rows), "")

    def test_resolve_with_none_yt_falls_through_to_lrclib(self):
        req = dict(kind="lyrics", id="example0001", title="Song", artist="Band", album="", duration=180)
        row = dict(trackName="Song", artistName="Band", duration=180, syncedLyrics="[00:05]Hi")
        get = Mock(side_effect=[None, row])
        self.assertEqual(sync["resolve"](req, None, get), dict(text="[00:05]Hi", credit="LRCLIB"))

    def test_resolve_non_video_id_skips_youtube_and_simpmusic(self):
        req = dict(kind="lyrics", id="local-file-path", title="Song", artist="Band", album="", duration=180)
        row = dict(trackName="Song", artistName="Band", duration=180, syncedLyrics="[00:05]Local")
        yt = Mock()
        get = Mock(return_value=row)
        self.assertEqual(sync["resolve"](req, yt, get), dict(text="[00:05]Local", credit="LRCLIB"))
        yt.get_watch_playlist.assert_not_called()
        self.assertTrue(get.call_args.args[0].startswith("https://lrclib.net/api/"))


class DiscoveredRegressions(unittest.TestCase):
    """Regression cases from the offline audit of src/lyric_sync.py."""

    def test_youtube_nan_or_whitespace_cue_should_not_crash_or_emit_blank_stamp(self):
        # Regression: youtube() checks isinstance(start, (int, float)) and start < 0,
        # which lets float('nan')/inf/bool through -> stamp(nan) raises ValueError;
        # whitespace-only text also passes `not text` and emits an empty cue "[00:05.000]".
        yt = Mock()
        yt.get_watch_playlist.return_value = {"lyrics": "lid"}
        yt.get_lyrics.return_value = dict(
            hasTimestamps=True,
            lyrics=[
                dict(start_time=float("nan"), end_time=2000, text="Bad start"),
                dict(start_time=5000, end_time=6000, text="   "),
                dict(start_time=7000, end_time=9000, text="Good line"),
            ],
        )
        out = sync["youtube"](yt, "example0001")
        self.assertEqual(out, "[00:07.000]Good line\n[00:09.000]♪")

    def test_resolve_null_album_or_missing_keys_should_not_crash(self):
        # Regression: req.get("album", "").strip() raises AttributeError when album is None,
        # which is not caught by resolve()'s `except (InterruptedError, ValueError, TypeError)`.
        req = dict(kind="lyrics", id="", title="Song", artist="Band", album=None, duration=180)
        result = sync["resolve"](req, None, lambda u, p=None: None)
        self.assertEqual(result, dict(text="", credit=""))

    def test_lrclib_should_match_collab_artist_format_differences(self):
        # Regression: lrclib() compares norm(row["artistName"]) == norm(by) without applying
        # first_artist() to row["artistName"]. If req has "A & B" and LRCLIB has
        # "A feat. B", neither full artist nor first_artist(artist) matches row["artistName"].
        req = dict(title="Song", artist="Band A & Guest B", album="", duration=200)
        row = dict(trackName="Song", artistName="Band A feat. Guest B", duration=200, syncedLyrics="[00:05]Hit")
        self.assertEqual(sync["lrclib"](req, lambda u, p=None: [row]), "[00:05]Hit")

    def test_lrclib_missing_row_duration_should_not_match_short_track(self):
        # Regression: float(row.get("duration") or 0) turns missing duration into 0.0,
        # so a 4s track matches a row with duration=None because abs(0 - 4) <= 5.
        req = dict(title="Intro", artist="Band", album="", duration=4)
        row = dict(trackName="Intro", artistName="Band", duration=None, syncedLyrics="[00:01]Wrong")
        self.assertEqual(sync["lrclib"](req, lambda u, p=None: [row]), "")

    def test_clean_should_not_truncate_ft_unit_in_title(self):
        # Regression: clean() regex `\s+(?:feat(?:uring)?|ft)\.?\s+.+$` matches " ft " without dot,
        # truncating legitimate titles like "6 ft Under" to "6".
        self.assertEqual(sync["clean"]("6 ft Under"), "6 ft Under")

    def test_clean_dash_official_music_video(self):
        # Regression: dash suffix regex only strips `official (?:audio|video)`, missing
        # " - Official Music Video" and " - Lyric Video".
        self.assertEqual(sync["clean"]("Song - Official Music Video"), "Song")

    def test_search_match_should_compare_cleaned_titles(self):
        # Regression: search(kind="match") queries YTM with clean(title), but then filters
        # strictly with `norm(title) != norm(name)` (uncleaned), rejecting exact matches
        # when source title has "(2023 Remastered)" or "(feat. X)".
        yt = Mock()
        yt.search.return_value = [
            dict(videoId="example0001", title="Song", artists=[dict(name="Band")], duration_seconds=200)
        ]
        req = dict(kind="match", index=0, title="Song (2023 Remastered)", artist="Band", duration=200)
        self.assertIsNotNone(sync["search"](req, yt)["match"])

    def test_search_clips_empty_cleaned_title_should_not_match_everything(self):
        # Regression: if clean(title) becomes "", `"" in norm(name)` is True for every video.
        yt = Mock()
        yt.search.return_value = [
            dict(videoId="example0001", title="Completely Unrelated", artists=[dict(name="Other")])
        ]
        req = dict(kind="clips", title="(Official Video)", artist="Band")
        self.assertEqual(sync["search"](req, yt)["clips"], [])


if __name__ == "__main__":
    unittest.main()
