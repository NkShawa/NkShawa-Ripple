"""User-initiated playlist metadata imports for NkShawa Studio."""
import csv
import ctypes
import hashlib
import json
from pathlib import Path
import sys
import unicodedata


def pick(folder):
    if sys.platform.startswith('linux'):
        import subprocess
        result = subprocess.run(['zenity', '--file-selection', '--title=NkShawa',
                                 '--file-filter=*.csv *.json', '--filename=' + str(folder) + '/'],
                                capture_output=True, text=True)
        if not result.returncode and result.stdout.strip():
            return Path(result.stdout.rstrip('\n'))
        return None
    from ctypes import wintypes as win

    class OpenFile(ctypes.Structure):
        _fields_ = [
            ("size", win.DWORD), ("owner", win.HWND), ("instance", win.HINSTANCE),
            ("filter", win.LPCWSTR), ("custom", win.LPWSTR), ("maxcustom", win.DWORD),
            ("index", win.DWORD), ("file", win.LPWSTR), ("maxfile", win.DWORD),
            ("filetitle", win.LPWSTR), ("maxtitle", win.DWORD),
            ("initial", win.LPCWSTR), ("title", win.LPCWSTR), ("flags", win.DWORD),
            ("off", win.WORD), ("ext", win.WORD), ("defext", win.LPCWSTR),
            ("data", win.LPARAM), ("hook", ctypes.c_void_p), ("template", win.LPCWSTR),
            ("reserved", ctypes.c_void_p), ("dwreserved", win.DWORD), ("flags_ex", win.DWORD),
        ]

    f = OpenFile()
    f.size = ctypes.sizeof(f)
    f.filter = "Spotify · CSV / JSON\0*.csv;*.json\0\0"
    f.initial = str(folder)
    f.title = "NkShawa · Spotify"
    buf = ctypes.create_unicode_buffer(32768)
    f.file = ctypes.cast(buf, win.LPWSTR)
    f.maxfile = len(buf)
    f.flags = 0x80000 | 0x1000 | 0x800 | 0x8 | 0x4
    if ctypes.windll.comdlg32.GetOpenFileNameW(ctypes.byref(f)):
        return Path(buf.value)


def norm(name):
    return " ".join("".join(c if c.isalnum() else " " for c in
                        unicodedata.normalize("NFKC", name).casefold()).split())


def entries(path):
    with path.open(encoding="utf-8-sig", newline="") as f:
        if path.suffix.lower() == ".csv":
            header = f.readline()
            f.seek(0)
            data = csv.DictReader(f, delimiter=max(",;\t", key=header.count))
        else:
            data = json.load(f)
            if isinstance(data, dict):
                data = data.get("playlists") or [data]
            if not isinstance(data, list):
                return
        for obj in data:
            if not isinstance(obj, dict):
                continue
            items = obj.get("items")
            if not isinstance(items, list):
                items = [obj]
            for row in items:
                if not isinstance(row, dict):
                    continue
                row = row.get("track", row.get("item", row))
                if not isinstance(row, dict):
                    continue
                row = {norm(k): v for k, v in row.items() if k}
                title = next((row.get(k) for k in ("track name", "trackname", "title", "name")
                              if row.get(k)), "")
                artist = next((row.get(k) for k in ("artist name s", "artist name", "artistname",
                               "artists", "artist", "artist names") if row.get(k)), "")
                if isinstance(artist, list) and artist:
                    artist = artist[0].get("name", "") if isinstance(artist[0], dict) else artist[0]
                if isinstance(title, str) and isinstance(artist, str) and norm(title) and norm(artist):
                    yield title.strip()[:256], artist.split(";")[0].strip()[:256]


def match(yt, title, artist):
    for result in yt.search(f"{title} {artist}", filter="songs", limit=6):
        if norm(result.get("title") or "") != norm(title):
            continue
        people = [p for p in (result.get("artists") or []) if isinstance(p, dict)]
        names = [p.get("name") or "" for p in people]
        if not norm(artist) or norm(artist) not in [norm(x) for x in names + [", ".join(names)]]:
            continue
        vid = result.get("videoId")
        if not vid or len(vid) != 11:
            continue
        thumbs = result.get("thumbnails") or [{}]
        url = (thumbs[-1] if isinstance(thumbs[-1], dict) else {}).get("url") or ""
        return dict(id=vid, title=result["title"], artist=", ".join(names), kind="song",
                    artist_id=(people[0].get("id") or "") if people else "", album=(result.get("album") or {}).get("name") or "",
                    duration=int(result.get("duration_seconds") or 0), url=url,
                    art=hashlib.sha256(url.encode()).hexdigest()[:36] if url else "")


def transfer(path, yt=None):
    if path.stat().st_size > 16 * 1024 * 1024:
        return {"error": "Playlist file is too large"}
    tracks = list(entries(path))
    if not tracks:
        return {"error": "No playlist entries"}
    if len(tracks) > 500:
        return {"error": "Too many entries"}
    if yt is None:
        from ytmusicapi import YTMusic
        yt = YTMusic()
    found, cache = [], {}
    failures = 0
    for pair in tracks:
        if pair not in cache:
            try:
                cache[pair] = match(yt, *pair)
                failures = 0
            except Exception:
                failures += 1
                if failures >= 3:
                    return {"error": "Check your connection"}
                continue
        if cache[pair]:
            found.append(cache[pair])
    if failures and not found:
        return {"error": "Check your connection"}
    source = "Spotify"
    name = path.stem
    if path.suffix.lower() == ".json":
        info = json.loads(path.read_text(encoding="utf-8-sig"))
        if isinstance(info, dict) and info.get("service") in ("Apple Music", "Spotify"):
            source = info["service"]
            name = str(info.get("name") or name)
    return dict(name=name[:96], service=source, rows=found, total=len(tracks))


def main(req):
    path = pick(Path(req["folder"]) / "Playlists")
    return transfer(path) if path else {"error": ""}


if __name__ == "__main__":
    try:
        print(json.dumps(main(json.load(sys.stdin))))
    except Exception:
        print(json.dumps({"error": "Studio tool failed"}))
