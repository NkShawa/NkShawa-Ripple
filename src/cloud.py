"""YouTube Music library operations. One explicit command per worker, no mutation retries."""
import json
import re
import runpy
import sys


class LibraryError(Exception):
    pass


def checked(result):
    status = result.get("status") if isinstance(result, dict) else result
    if status != "STATUS_SUCCEEDED":
        raise LibraryError("Change not confirmed")


def execute(yt, req, ratings):
    action = req["action"]
    vid = req.get("video", "")
    pid = req.get("playlist", "")
    name = req.get("title", "").strip()
    if vid or action in ("append", "remove", "first", "save", "unsave", "dislike", "neutral"):
        if not re.fullmatch(r"[A-Za-z0-9_-]{11}", vid):
            raise LibraryError("Song unavailable")
    if action in ("create", "rename") and not 0 < len(name) <= 150:
        raise LibraryError("Use 1 to 150 characters")
    if action == "create":
        result = yt.create_playlist(name, "", privacy_status="PRIVATE", video_ids=[vid] if vid else None)
        if not isinstance(result, str) or not re.fullmatch(r"PL[A-Za-z0-9_-]+", result):
            raise LibraryError("Change not confirmed")
        return "Playlist created on YouTube Music"
    if action in ("append", "remove", "first", "rename"):
        if not re.fullmatch(r"PL[A-Za-z0-9_-]{1,160}", pid):
            raise LibraryError("Choose a playlist you own")
        page = yt.get_playlist(pid, limit=None)
        if not page.get("owned"):
            raise LibraryError("Choose a playlist you own")
        if action == "rename":
            checked(yt.edit_playlist(pid, title=name))
            return "Playlist renamed"
        tracks = page["tracks"]
        matches = [t for t in tracks if t.get("videoId") == vid]
        if action == "append":
            if matches:
                raise LibraryError("Already in playlist")
            checked(yt.add_playlist_items(pid, videoIds=[vid], duplicates=False))
            return "Added to playlist"
        if len(matches) != 1 or not matches[0].get("setVideoId"):
            raise LibraryError("Cannot identify a unique playlist entry")
        if action == "first":
            if tracks[0] != matches[0]:
                checked(yt.edit_playlist(pid, moveItem=(matches[0]["setVideoId"], tracks[0]["setVideoId"])))
            return "Moved to the top"
        checked(yt.remove_playlist_items(pid, matches))
        return "Removed from playlist"
    if action in ("save", "unsave"):
        metadata = yt.get_watch_playlist(videoId=vid, limit=1)
        row = next((t for t in metadata["tracks"] if t.get("videoId") == vid), {})
        want = action == "save"
        if not row or not row.get("feedbackTokens"):
            raise LibraryError("Library action unavailable for this song")
        if row.get("inLibrary") is want:
            return "Already in library" if want else "Not in library"
        token = (row.get("feedbackTokens") or {}).get("add" if want else "remove")
        if not token:
            raise LibraryError("Library action unavailable for this song")
        response = yt.edit_song_library_status([token])
        if not isinstance(response, dict) or "error" in response or not response.get("feedbackResponses"):
            raise LibraryError("Change not confirmed")
        if not all(part.get("isProcessed") is True for part in response["feedbackResponses"]):
            raise LibraryError("Change not confirmed")
        return "Saved to YouTube Music" if want else "Removed from library"
    if action in ("dislike", "neutral"):
        result = yt.rate_song(vid, ratings.DISLIKE if action == "dislike" else ratings.INDIFFERENT)
        if not isinstance(result, dict) or "error" in result:
            raise LibraryError("Change not confirmed")
        return "Disliked on YouTube Music" if action == "dislike" else "Rating removed"
    raise LibraryError("Action unavailable")


def main():
    req = json.loads(sys.stdin.readline())
    g = runpy.run_path("bridge.py")
    if not g["session_config"]():
        raise LibraryError("Sign in again")
    yt = g["api"]()
    # An explicit account switch while a dialog is open must not redirect a write.
    if req.get("account") and yt.get_account_info().get("accountName") != req["account"]:
        raise LibraryError("Check your Google account")
    message = execute(yt, req, g["LikeStatus"])
    if req["action"] in ("create", "append", "remove", "rename", "first"):
        db = g["db"]
        with db:
            db.execute("delete from pages where name = ?", ("user:playlist:" + req.get("playlist", ""),))
    return message


if __name__ == "__main__":
    try:
        print(json.dumps(dict(ok=True, message=main())))
    except LibraryError as exc:
        print(json.dumps(dict(ok=False, message=str(exc))))
    except Exception:
        print(json.dumps(dict(ok=False, message="Change not confirmed")))
