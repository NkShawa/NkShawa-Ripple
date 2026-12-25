"""Read-only metadata helpers. Each request runs in its own cancellable worker."""
import json
import math
import re
import sys
import unicodedata

import requests

LRC = re.compile(r"(?m)^\s*(?:\[\d{1,4}:[0-5]?\d(?:\.\d{1,3})?\]|<\d{1,4}:[0-5]?\d(?:\.\d{1,3})?>)\s*(?=\S)")
ANNOTATION = re.compile(
    r"(?i)[(\[]\s*(?:(?:feat(?:uring)?|ft)\.?\s+[^)\]]+|"
    r"(?:official\s+)?(?:music\s+|lyric(?:s)?\s+)?(?:video|audio|visuali[sz]er|clip|lyrics?)|"
    r"(?:\d{4}\s+)?remaster(?:ed)?(?:\s+\d{4})?|live(?:\s+(?:at|in|from)\s+[^)\]]+)?)\s*[)\]]"
)
AGENT = {"User-Agent":"NkShawa/9.0.0 (desktop lyrics)"}


def clean(title):
    title = ANNOTATION.sub(" ", title)
    title = re.sub(r"(?i)\s+(?:feat(?:uring)?\.?|ft\.|(?<!\d\s)ft)\s+.+$", "", title)
    title = re.sub(r"(?i)\s+[-–—]\s+(?:(?:\d{4}\s+)?remaster(?:ed)?(?:\s+\d{4})?|live|official (?:audio|(?:music )?video)|(?:official )?lyrics? video)$", "", title)
    return " ".join(title.split())


def first_artist(by):
    return re.split(r"(?i),\s+|;\s*|\s+(?:&|x|feat(?:uring)?\.?|ft\.?)\s+", by, maxsplit=1)[0].strip()


def norm(s):
    return "".join(c for c in unicodedata.normalize("NFKC",s or "").casefold() if c.isalnum())


def timed(text):
    return isinstance(text,str) and len(text)<=240000 and LRC.search(text.lstrip("\ufeff")) is not None


def stamp(ms):
    minutes,rest=divmod(int(ms),60000)
    return f"[{minutes:02d}:{rest//1000:02d}.{rest%1000:03d}]"


def youtube(yt,video):
    lid=(yt.get_watch_playlist(videoId=video,limit=2) or {}).get("lyrics")
    if not lid:
        return ""
    try:
        result=yt.get_lyrics(lid,timestamps=True) or {}
    except Exception:
        result={}
    rows=result.get("lyrics")
    if isinstance(rows,str) and rows.strip():
        return rows
    lines=[]
    if isinstance(rows,list) and result.get("hasTimestamps") is not False:
        end=None
        for row in rows:
            get=row.get if isinstance(row,dict) else lambda k:getattr(row,k,None)
            start,stop,text=get("start_time"),get("end_time"),get("text")
            if type(start) not in (int,float) or not 0<=start<360000000 or not isinstance(text,str) or not text.strip():
                continue
            if end and start-end>=1500:
                lines.append(stamp(end)+"♪")
            lines.append(stamp(start)+text.strip())
            end=stop if type(stop) in (int,float) and start<stop<360000000 else None
        if end:
            lines.append(stamp(end)+"♪")
        if lines:
            return "\n".join(lines)
    plain=(yt.get_lyrics(lid) or {}).get("lyrics")
    return plain if isinstance(plain,str) else ""


def fetch(url,params=None):
    try:
        r=requests.get(url,params=params,headers=AGENT,timeout=(2,3),allow_redirects=False)
        if r.status_code in (429,503):
            raise InterruptedError
        if r.status_code!=200 or len(r.content)>2_000_000:
            return None
        if "json" not in r.headers.get("Content-Type","").lower():
            body=r.content.decode("utf-8-sig")
            if timed(body):
                return body
        return r.json()
    except (requests.RequestException,ValueError):
        return None


def simple(video,get):
    value=get("https://api-lyrics.simpmusic.org/v1/"+video)
    if isinstance(value,dict):
        if value.get("success") is False:
            return ""
        value=value.get("data",value)
    for row in value if isinstance(value,list) else [value]:
        if timed(row):
            return row
        if not isinstance(row,dict) or row.get("videoId",video)!=video:
            continue
        for field in ("wordSyncedLyrics","richSyncLyrics","syncedLyrics","syncedLyric","lrc","lyrics"):
            if timed(row.get(field)):
                return row[field]
    return ""


def credits(name):
    # Compare all contributors in order, even if a service changes the separator.
    return [norm(part) for part in re.split(r"(?i),\s+|;\s*|\s+(?:&|x|feat(?:uring)?\.?|ft\.?)\s+",name)]


def lrclib(req,get):
    title=clean(req.get("title") or "")
    artist=(req.get("artist") or "").strip()
    length=float(req.get("duration") or 0)
    album=(req.get("album") or "").strip()
    if not title or not artist or not math.isfinite(length) or length<=0:
        return ""
    for by in dict.fromkeys([artist,first_artist(artist)]):
        if not by:
            continue
        fields={"track_name":title,"artist_name":by}
        for endpoint in ("get","search"):
            params=dict(fields)
            if endpoint=="get":
                params.update(duration=round(length),album_name=album or title)
            data=get("https://lrclib.net/api/"+endpoint,params)
            candidates=[]
            for row in data if isinstance(data,list) else [data]:
                if not isinstance(row,dict) or not timed(row.get("syncedLyrics")):
                    continue
                try:
                    duration=float(row.get("duration"))
                    if duration<=0:
                        continue
                    delta=abs(duration-length)
                    name=norm(clean(row.get("trackName") or ""))
                    who=row.get("artistName") or ""
                    same_album=bool(album) and norm(album)==norm(row.get("albumName"))
                except (TypeError,ValueError):
                    continue
                if name!=norm(title) or (norm(who)!=norm(by) and credits(who)!=credits(by)) or not delta<=5:
                    continue
                candidates.append((delta,not same_album,row["syncedLyrics"]))
            if candidates:
                return min(candidates)[2]
    return ""


def resolve(req,yt,get=fetch):
    video=req.get("id") or ""
    plain=""
    if re.fullmatch(r"[\w-]{11}",video,re.ASCII):
        try:
            plain=youtube(yt,video)
        except Exception:
            pass
        if timed(plain):
            return dict(text=plain,credit="YouTube Music")
        try:
            text=simple(video,get)
            if text:
                return dict(text=text,credit="SimpMusic")
        except (InterruptedError,ValueError,TypeError):
            pass
    try:
        text=lrclib(req,get)
        if text:
            return dict(text=text,credit="LRCLIB")
    except (InterruptedError,ValueError,TypeError):
        pass
    return dict(text=plain,credit="YouTube Music" if plain else "")


def search(req,yt):
    title,artist=req["title"],req["artist"]
    video=req["kind"]=="clips"
    needle=norm(clean(title))
    if not needle or yt is None:
        return dict(clips=[]) if video else dict(index=req["index"],match=None)
    q=f"{clean(title)} {artist}" + (" official video" if video else "")
    hits=yt.search(q,filter="videos" if video else "songs",limit=12)
    results=[]
    for hit in hits or []:
        key=hit.get("videoId") or ""
        if not re.fullmatch(r"[\w-]{11}",key,re.ASCII):
            continue
        name=hit.get("title") or ""
        artists=hit.get("artists") or []
        by=", ".join(a["name"] for a in artists if a.get("name"))
        if video:
            if needle not in norm(name):
                continue
            rank=(norm(first_artist(artist)) not in norm(by+name),
                  hit.get("videoType")!="MUSIC_VIDEO_TYPE_OMV",
                  "official" not in name.lower())
            results.append((rank,dict(id=key,title=name+("  ·  "+by if by else ""))))
        else:
            if needle!=norm(clean(name)) or norm(artist)!=norm(by):
                continue
            dur=hit.get("duration_seconds") or 0
            diff=abs(dur-req["duration"]) if dur and req["duration"] else 5
            if diff>5:
                continue
            results.append((diff,dict(id=key,title=name,artist=by,kind="song",duration=dur,
                album=(hit.get("album") or {}).get("name",""),artist_id=(artists[0].get("id") or "") if artists else "")))
    rows=[r for _,r in sorted(results,key=lambda x:x[0])]
    if video:
        return dict(clips=rows[:5])
    return dict(index=req["index"],match=rows[0] if rows else None)


if __name__=="__main__":
    req=json.load(sys.stdin)
    yt=None
    if req["kind"]!="lyrics" or req.get("id"):
        try:
            from ytmusicapi import YTMusic

            class Client(requests.Session):
                def request(self,*args,**kwargs):
                    kwargs["timeout"]=(2,4)
                    return super().request(*args,**kwargs)

            yt=YTMusic(location="UA",requests_session=Client())
        except Exception:
            pass
    print(json.dumps(resolve(req,yt) if req["kind"]=="lyrics" else search(req,yt)))
