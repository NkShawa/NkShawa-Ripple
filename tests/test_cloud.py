"""All account writes are mocked. Never contact a real account."""
import runpy
import unittest
from pathlib import Path
from unittest.mock import Mock, patch
from io import StringIO

cloud = runpy.run_path(str(Path(__file__).resolve().parents[1] / "src" / "cloud.py"))
Error = cloud["LibraryError"]
VID = "example0123"


class CloudTest(unittest.TestCase):
    def setUp(self):
        self.yt = Mock()
        self.ratings = Mock()
        self.track = {"videoId": VID, "setVideoId": "second"}
        self.yt.get_playlist.return_value = {"owned": True, "tracks": [
            {"videoId": "first012345", "setVideoId": "first"}, self.track]}
        self.yt.edit_playlist.return_value = "STATUS_SUCCEEDED"
        self.yt.remove_playlist_items.return_value = "STATUS_SUCCEEDED"

    def call(self, action, **kw):
        req = dict(action=action, video=VID, playlist="PLabc", title="List")
        req.update(kw)
        return cloud["execute"](self.yt, req, self.ratings)

    def test_private_creation(self):
        self.yt.create_playlist.return_value = "PLnew"
        self.call("create")
        self.yt.create_playlist.assert_called_once_with("List", "", privacy_status="PRIVATE", video_ids=[VID])
        self.call("create", video="")
        self.assertIsNone(self.yt.create_playlist.call_args.kwargs["video_ids"])
        with self.assertRaises(Error):
            self.call("create", title=" ")

    def test_playlist_operations(self):
        self.call("rename", video="")
        self.yt.edit_playlist.assert_called_once_with("PLabc", title="List")
        self.call("first")
        self.yt.edit_playlist.assert_called_with("PLabc", moveItem=("second", "first"))
        self.call("remove")
        self.yt.remove_playlist_items.assert_called_once_with("PLabc", [self.track])

    def test_duplicate_and_ownership(self):
        with self.assertRaises(Error):
            self.call("append")
        self.yt.add_playlist_items.assert_not_called()
        self.yt.get_playlist.return_value["tracks"].append(self.track)
        with self.assertRaises(Error):
            self.call("remove")
        self.yt.remove_playlist_items.assert_not_called()
        self.yt.get_playlist.return_value["owned"] = False
        for action in ("append", "first", "rename", "remove"):
            with self.assertRaises(Error):
                self.call(action)
        self.yt.edit_playlist.assert_not_called()

    def test_append_and_failure(self):
        self.yt.get_playlist.return_value["tracks"] = []
        self.yt.add_playlist_items.return_value = {"status": "STATUS_SUCCEEDED"}
        self.call("append")
        self.yt.add_playlist_items.assert_called_once_with("PLabc", videoIds=[VID], duplicates=False)
        self.yt.add_playlist_items.return_value = {"error": {}}
        with self.assertRaises(Error):
            self.call("append")

    def test_feedback_requires_exact_song(self):
        other = dict(videoId="unrelated01", feedbackTokens={"add": "wrong"})
        self.yt.get_watch_playlist.return_value = {"tracks": [other]}
        with self.assertRaises(Error):
            self.call("save")
        self.yt.edit_song_library_status.assert_not_called()
        row = dict(videoId=VID, feedbackTokens={"add": "a", "remove": "b"})
        self.yt.get_watch_playlist.return_value["tracks"].append(row)
        self.yt.edit_song_library_status.return_value = {"feedbackResponses": [{"isProcessed": True}]}
        self.call("save")
        self.yt.edit_song_library_status.assert_called_once_with(["a"])
        self.call("unsave")
        self.yt.edit_song_library_status.assert_called_with(["b"])
        self.yt.rate_song.assert_not_called()

    def test_dislike_and_neutral(self):
        self.yt.rate_song.return_value = {}
        self.call("dislike")
        self.yt.rate_song.assert_called_once_with(VID, self.ratings.DISLIKE)
        self.call("neutral")
        self.yt.rate_song.assert_called_with(VID, self.ratings.INDIFFERENT)
        self.yt.rate_song.side_effect = TimeoutError()
        with self.assertRaises(TimeoutError):
            self.call("dislike")
        self.assertEqual(self.yt.rate_song.call_count, 3)

    def test_service_rejection_is_not_success(self):
        self.yt.get_watch_playlist.return_value = {"tracks": [
            dict(videoId=VID, inLibrary=False, feedbackTokens={"add": "exact"})]}
        self.yt.edit_song_library_status.return_value = {"feedbackResponses": [{"isProcessed": False}]}
        with self.assertRaises(Error):
            self.call("save")
        self.yt.edit_song_library_status.assert_called_once_with(["exact"])

    def test_account_change_before_submit(self):
        self.yt.get_account_info.return_value = {"accountName": "different"}
        fake = dict(session_config=lambda: True, api=lambda: self.yt)
        request = '{"action":"create","account":"expected","title":"Example"}'
        with patch("sys.stdin", StringIO(request)), patch("runpy.run_path", return_value=fake):
            with self.assertRaises(Error):
                cloud["main"]()
        self.yt.create_playlist.assert_not_called()

    def test_offline_and_bad_ids(self):
        for action in ("append", "save", "remove", "first", "dislike", "neutral"):
            with self.assertRaises(Error):
                self.call(action, video="")
        with self.assertRaises(Error):
            self.call("rename", playlist="LM")
        self.assertFalse(self.yt.mock_calls)
