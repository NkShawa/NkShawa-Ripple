"""Read catalogue metadata in a separate process. History removal needs an exact match."""
import hashlib
import json
import re
import runpy
import sys


def history_key(track):
    token = track.get("feedbackToken")
    if not token or not track.get("videoId"):
        return ""
    data = [track["videoId"], track.get("played"), token]
    return hashlib.sha256(json.dumps(data).encode()).hexdigest()


def discover(yt, g, req):
    k, key = req["kind"], req["id"]
    rows, seen = [], set()
    result = {"rows": rows}

    def add(raw, kind="song", fallback="", label=""):
        if not isinstance(raw, dict):
            return
        raw = dict(raw)
        if "artist" in raw and not raw.get("title") and raw.get("browseId"):
            raw["title"] = raw["artist"]
        row = g["item"](raw, kind, fallback)
        if not row:
            return
        identity = (row["kind"], row["id"])
        if identity in seen and k not in ("history", "album"):
            return
        seen.add(identity)
        if label:
            row["artist"] = f'{label}   ·   {row["artist"]}'
        rows.append(row)
        return row

    if k in ("history", "forget"):
        if k == "forget":
            if not req.get("account") or yt.get_account_info().get("accountName") != req["account"]:
                return {"failed": True}
        tracks = yt.get_history()
        if k == "forget":
            match = [t for t in tracks if key and history_key(t) == key]
            if len(match) != 1:
                return {"failed": True}
            reply = yt.remove_history_items([match[0]["feedbackToken"]])
            if not isinstance(reply, dict) or reply.get("error") or reply.get("status") == "STATUS_FAILED":
                return {"failed": True}
            return {"removed": True}
        result["keys"] = []
        result["dates"] = []
        for t in tracks:
            if add(t):
                result["dates"].append(t.get("played") or "—")
                result["keys"].append(history_key(t))
    elif k in ("smart","forgotten"):
        for raw in yt.get_liked_songs(limit=500).get("tracks", []):
            add(raw)
        if k == "smart":
            for raw in yt.get_library_songs(limit=500):
                add(raw)
        else:
            result["recent"] = [r["videoId"] for r in yt.get_history()[:60] if r.get("videoId")]
    elif k == "dated":
        for raw in yt.get_library_songs(limit=250, order="recently_added"):
            add(raw)
    elif k == "genre":
        categories = yt.get_mood_categories()
        category = next((t for group in categories.values() for t in group
                         if key.strip() and key.casefold() in t["title"].casefold()), None)
        if category:
            groups = yt.get_moods_genres(category["params"])
            picks = [t for group in groups for t in group.get("contents", [])]
            artists = {a.get("id") for t in picks for a in t.get("artists") or []}
            artists.update(t.get("browseId") for t in picks if str(t.get("browseId")).startswith("UC"))
            artists.discard(None)
            tracks = {t.get("videoId") for t in picks} - {None}
            for raw in yt.get_library_songs(limit=250):
                if raw.get("videoId") in tracks or any(a.get("id") in artists for a in raw.get("artists") or []):
                    add(raw)
    elif k == "chart":
        if not re.fullmatch("[A-Z]{2}", key):
            raise ValueError("country")
        charts = yt.get_charts(key)
        for name, group in charts.items():
            if isinstance(group, dict):
                group = group.get("items")
            if isinstance(group, list):
                for raw in group:
                    add(raw, "artist" if name == "artists" else "playlist", label=key)
    elif k == "moods":
        for name, group in yt.get_mood_categories().items():
            for t in group:
                rows.append(dict(kind="mood", id=t["params"], title=t["title"], artist=name))
    elif k in ("mood", "mixes"):
        groups = yt.get_moods_genres(key) if k == "mood" else yt.get_home(limit=16)
        for group in groups:
            for raw in group.get("contents", []):
                if k == "mood" or raw.get("playlistId"):
                    add(raw, label=group.get("title"))
    elif k in ("releases", "following"):
        data = yt.get_explore().get("new_releases", [])
        if k == "following":
            subs = yt.get_library_subscriptions(limit=250)
            ids = {t.get("browseId") or t.get("channelId") for t in subs} - {None}
            names = {str(t.get("artist") or t.get("title") or "").casefold() for t in subs} - {""}
            home = yt.get_home(limit=16)
            data.extend(t for group in home for t in group.get("contents", [])
                        if str(t.get("browseId") or "").startswith("MPRE"))
            data = [t for t in data if any(a.get("id") in ids or str(a.get("name")).casefold() in names
                                            for a in t.get("artists") or [])]
        for raw in data:
            add(raw, "album")
    elif k in ("album", "editions"):
        album = yt.get_album(key)
        result["title"] = album.get("title")
        result["info"] = "   ·   ".join(filter(None, (str(album.get(s) or "") for s in ("year", "label", "copyright"))))
        for raw in album.get("tracks" if k == "album" else "other_versions") or []:
            add(raw, "song" if k == "album" else "album", g["image_for"](album))
    elif k in ("discography", "clips"):
        artist = yt.get_artist(key)
        for name in (["videos"] if k == "clips" else ["albums", "singles"]):
            section = artist.get(name) or {}
            items = section.get("results") or []
            if section.get("params") and name != "videos":
                try:
                    items = yt.get_artist_albums(section.get("browseId") or key, section["params"], limit=None) or items
                except Exception:
                    pass
            for raw in items:
                add(raw, "song" if name == "videos" else "album", label=raw.get("year"))
    elif k in ("guest", "concerts"):
        is_live = k == "concerts"
        for raw in yt.search(key + (" live concert" if is_live else ""), filter="videos" if is_live else "songs", limit=60):
            artists = [str(a.get("name")).casefold() for a in raw.get("artists") or []]
            if is_live or key.casefold() in artists[1:]:
                add(raw)
    elif k == "taste":
        tracks = yt.get_playlist(key, limit=250)["tracks"]
        liked = yt.get_liked_songs(limit=500)["tracks"]
        ids = {t.get("videoId") for t in liked} - {None}
        other = {t.get("videoId") for t in tracks} - {None}
        for raw in tracks:
            if raw.get("videoId") in ids:
                add(raw)
        artists = lambda items: {a.get("id") for item in items for a in item.get("artists") or [] if a.get("id")}
        common = artists(tracks) & artists(liked)
        result["info"] = f"{len(ids & other)} / {len(other)}   ·   {len(ids & other) / max(1,len(other)):.0%}    ·    ♫ {len(common)}"
    else:
        raise ValueError("Unknown selection")
    return result



def calendar(artist, get=None, today=None):
    import datetime
    import time
    import requests
    today = today or datetime.date.today().isoformat()
    name = " ".join(artist.split())[:180]
    if not name:
        return {"events": []}
    quoted = name.replace("\\", "\\\\").replace('"', '\\"')
    query = f'artist:"{quoted}" AND begin:[{today} TO *]'
    for attempt in range(3):
        r = (get or requests.get)("https://musicbrainz.org/ws/2/event/",
            params=dict(query=query, fmt="json", limit=100),
            headers={"User-Agent": "NkShawa/8.4 (https://github.com/NkShawa/NkShawa-Ripple)"},
            timeout=9)
        if r.status_code not in (429, 503) or attempt==2:
            break
        time.sleep(3)
    r.raise_for_status()
    events = {}
    for event in r.json().get("events", []):
        date = (event.get("life-span") or {}).get("begin", "")
        if not date or len(date) != 10 or date < today or event.get("cancelled"):
            continue
        links = event.get("relations", [])
        if not any((rel.get("artist") or {}).get("name", "").casefold() == name.casefold() for rel in links):
            continue
        venue = next((rel["place"].get("name", "") for rel in links if rel.get("place")), "")
        detail = "   ·   ".join(filter(None, [date, (event.get("time") or "")[:5], venue]))
        events[event["id"]] = (detail, event.get("name") or name)
    return {"events": sorted(events.values())}


def translate(lines, language, generate=None):
    import requests
    if not lines or len(lines) > 600 or not language:
        raise ValueError("invalid input")
    session = requests.Session()
    session.trust_env = False
    unique = list(dict.fromkeys(line for line in lines if line.strip()))
    output = {}
    def batch(part):
        prompt = (f"Translate the following text to {language}. Preserve line breaks. "
                  f"Produce only the {language} translation without explanations.\n\n" + "\n".join(part))
        response = (generate or session.post)("http://127.0.0.1:11434/api/generate",
            json={"model":"translategemma:4b","stream":False,"prompt":prompt,
                  "options":{"temperature":0,"num_predict":1024}},
            timeout=90,allow_redirects=False)
        response.raise_for_status()
        result = [s.strip() for s in response.json()["response"].splitlines() if s.strip()]
        if len(result) != len(part):
            if len(part)==1:
                raise ValueError("misaligned translation")
            for line in part:
                batch([line])
        else:
            output.update(zip(part,result))
    for i in range(0,len(unique),6):
        batch(unique[i:i+6])
    return {"translated":[output.get(line,"") for line in lines]}


def execute(req):
    if req["kind"] == "translate":
        return translate(req["lines"], req["language"])
    if req["kind"] == "calendar":
        return calendar(req["id"])
    g = runpy.run_path("bridge.py")
    yt = g["api"]()
    if req["kind"] in ("history","dated","following","taste","forgotten","genre","smart"):
        if not g["session_config"]():
            return {"signin":True}
        try:
            yt.get_account_info()
        except Exception as exc:
            if g["needs_login"](exc) or isinstance(exc, KeyError):
                try:
                    yt.get_liked_songs(limit=1)
                except Exception as probe:
                    if g["needs_login"](probe):
                        return {"signin":True}
                    raise
            else:
                raise
    try:
        return discover(yt,g,req)
    except Exception as exc:
        if g["needs_login"](exc):
            return {"signin":True}
        raise


if __name__ == "__main__":
    print(json.dumps(execute(json.loads(sys.stdin.readline()))))
