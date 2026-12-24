"""JSON-lines worker with SimpMusic-style YouTube Music streaming & Google browser/cookie auth."""
import sys, os, threading, time, json, re, sqlite3, hashlib, csv, ctypes, base64, socket, struct, subprocess, shutil
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from urllib.parse import urlsplit
import requests, mutagen
from ytmusicapi import YTMusic, OAuthCredentials, LikeStatus
from ytmusicapi.helpers import get_authorization

try:
    import yt_dlp
except ImportError:
    yt_dlp = None

BASE = Path(os.environ.get("LOCALAPPDATA", Path.home())) / "NkShawa" / "Native8"
COV = BASE / "Covers"
COV.mkdir(exist_ok=True, parents=True)
IMPORT = BASE / "Import"
IMPORT.mkdir(exist_ok=True)
CACHE = BASE / "AudioCache"
CACHE.mkdir(exist_ok=True, parents=True)
AUTH_PROFILE = BASE / "AuthBrowser"
MUSIC = Path.home() / "Music"

db = sqlite3.connect(BASE / "catalog.sqlite3", check_same_thread=False, timeout=5)
db.execute("create table if not exists pages (name text primary key, at integer, data text)")
db.execute("delete from pages where at < ?", (time.time() - 86400 * 7,))
db.commit()
db_lock = threading.Lock()
print_lock = threading.Lock()
local = threading.local()

stream_locks_guard = threading.Lock()
stream_locks = {}
login_proc_lock = threading.Lock()
login_proc = None
login_token = 0

UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"


def prune():
    files = sorted(
        (p.stat().st_mtime, p.stat().st_size, p)
        for p in COV.iterdir()
        if p.is_file() and re.fullmatch('[0-9a-f]{36}', p.name)
    )
    size = 0
    for _, n, p in reversed(files):
        size += n
        if size > 192 * 1024 * 1024:
            p.unlink(missing_ok=True)
    prune_audio()


def prune_audio():
    try:
        files = sorted(
            (p.stat().st_mtime, p.stat().st_size, p)
            for p in CACHE.iterdir()
            if p.is_file() and not p.name.endswith('.tmp')
        )
        size = 0
        for _, n, p in reversed(files):
            size += n
            if size > 512 * 1024 * 1024:
                p.unlink(missing_ok=True)
        for p in CACHE.iterdir():
            if p.is_file() and p.name.endswith('.tmp') and time.time() - p.stat().st_mtime > 600:
                p.unlink(missing_ok=True)
    except OSError:
        pass


images = ThreadPoolExecutor(5)
pool = ThreadPoolExecutor(4)
# Keep account snapshots, playlist views and mutations in the same order.
votes = ThreadPoolExecutor(1)
streams = ThreadPoolExecutor(3)
prefetches = ThreadPoolExecutor(1)


def emit(**data):
    with print_lock:
        print(json.dumps(data, ensure_ascii=False, separators=(',', ':')), flush=True)


class Http(requests.Session):
    def request(self, *a, **kw):
        kw['timeout'] = (5, 14)
        return super().request(*a, **kw)


def store(pack=None, *, scrobble=False):
    # OS user-bound DPAPI protection for credentials. Nothing secret is echoed by IPC.
    class Blob(ctypes.Structure):
        _fields_ = [('size', ctypes.c_uint32), ('ptr', ctypes.c_void_p)]

    p = BASE / ('listening.bin' if scrobble else 'google.bin')
    if pack is None and not p.exists():
        return None
    b = json.dumps(pack).encode() if pack else p.read_bytes()
    buf = ctypes.create_string_buffer(b)
    inp = Blob(len(b), ctypes.addressof(buf))
    out = Blob()
    api_crypt = ctypes.windll.crypt32
    fn = api_crypt.CryptProtectData if pack else api_crypt.CryptUnprotectData
    if not fn(ctypes.byref(inp), None, None, None, None, 1, ctypes.byref(out)):
        raise ValueError('profile')
    try:
        raw = ctypes.string_at(out.ptr, out.size)
    finally:
        ctypes.windll.kernel32.LocalFree(ctypes.c_void_p(out.ptr))
    if pack:
        q = p.with_suffix(f'.{os.getpid()}.tmp')
        try:
            q.write_bytes(raw)
            q.replace(p)
        finally:
            q.unlink(missing_ok=True)
    else:
        return json.loads(raw)


def cookie_dict(cookie_str):
    out = {}
    for part in cookie_str.split(';'):
        if '=' in part:
            k, v = part.split('=', 1)
            k = k.strip()
            v = v.strip()
            if k:
                out[k] = v
    return out


def build_browser_headers(cookie_str, authuser='0'):
    cookies = cookie_dict(cookie_str)
    sapisid = cookies.get('SAPISID') or cookies.get('__Secure-3PAPISID') or cookies.get('__Secure-1PAPISID')
    if not sapisid:
        raise ValueError('У cookies відсутній SAPISID — переконайся, що ти увійшов в акаунт Google.')
    origin = 'https://music.youtube.com'
    return {
        'user-agent': UA,
        'accept': '*/*',
        'accept-language': 'uk-UA,uk;q=0.9,en-US;q=0.8,en;q=0.7',
        'content-type': 'application/json',
        'origin': origin,
        'x-origin': origin,
        'x-goog-authuser': str(authuser or '0'),
        'cookie': cookie_str,
        'authorization': get_authorization(f'{sapisid} {origin}'),
    }


revision = 0
session_lock = threading.RLock()


class SessionUnavailable(Exception):
    pass


def session_config():
    # A locked file or temporarily unavailable Windows profile is not a sign-out.
    for delay in (0, 0.12, 0.35, 0.7):
        if delay:
            time.sleep(delay)
        try:
            cfg = store()
            if cfg is None and not (BASE / 'google.bin').is_file():
                return None
            if cfg and ((cfg.get('mode') == 'browser' and cfg.get('cookie'))
                        or (cfg.get('token') and cfg.get('id') and cfg.get('secret'))):
                return cfg
        except (OSError, ValueError, TypeError, AttributeError):
            pass
    raise SessionUnavailable()


def change_account(pack, label, expected=None):
    global revision
    with session_lock:
        if expected is not None and expected != revision:
            return
        if pack is None:
            (BASE / 'google.bin').unlink(missing_ok=True)
        else:
            store(pack)
        revision += 1
        with db_lock:
            db.execute('delete from pages')
            db.commit()
        emit(op='account', revision=revision, auth=bool(pack), msg=label, account=(pack or {}).get('account', ''))


def ready():
    with session_lock:
        try:
            cfg = session_config()
            emit(op='ready', revision=revision, auth=bool(cfg), account=(cfg or {}).get('account', ''))
        except SessionUnavailable:
            # Let the next account request retry without replacing the protected file.
            emit(op='ready', revision=revision, auth=True, account='', reauth=True)


def api():
    with session_lock:
        rev = revision
        if getattr(local, 'revision', -1) == rev:
            return local.yt
        cfg = session_config()
    options = {}
    if cfg:
        if cfg.get('mode') == 'browser':
            options = dict(auth=build_browser_headers(cfg['cookie'], cfg.get('authuser', '0')))
        else:
            options = dict(
                auth=cfg['token'],
                oauth_credentials=OAuthCredentials(cfg['id'], cfg['secret'], session=Http()),
            )
    yt = YTMusic(location='UA', requests_session=Http(), **options)
    with session_lock:
        if rev != revision:
            raise SessionUnavailable()
        local.yt, local.revision = yt, rev
    return yt


def get_auth_cookie():
    try:
        cfg = store()
        if cfg and cfg.get('mode') == 'browser' and cfg.get('cookie'):
            return cfg['cookie']
    except Exception:
        pass
    return ''


def key_for(url):
    return hashlib.sha256(url.encode()).hexdigest()[:36]


def image_for(t):
    th = t.get('thumbnails') or t.get('thumbnail') or []
    if isinstance(th, dict):
        th = th.get('thumbnails', [])
    if not th:
        return ''
    u = th[-1].get('url', '')
    if u.startswith('//'):
        u = 'https:' + u
    if not u.startswith('https://') or not (urlsplit(u).hostname or '').endswith(
        ('.ytimg.com', '.googleusercontent.com', '.ggpht.com', '.gstatic.com')
    ):
        return ''
    return re.sub(r'=w\d+-h\d+', '=w512-h512', u) if 'googleusercontent.com' in u else u


def cover(u):
    key = key_for(u)
    p = COV / key
    if not p.is_file():
        with requests.get(u, stream=True, timeout=(4, 9), allow_redirects=False) as r:
            if r.status_code != 200 or not r.headers.get('content-type', '').startswith('image/'):
                return
            data = r.raw.read(3500000)
            if len(data) >= 3500000:
                return
        tmp = p.with_suffix('.' + str(threading.get_ident()) + '.tmp')
        tmp.write_bytes(data)
        tmp.replace(p)
    emit(op='cover', id=key)


def seconds(t):
    try:
        v = 0
        for a in str(t).split(':'):
            v = v * 60 + int(float(a))
        return v
    except Exception:
        return 0


def item(t, default='song', fallback=''):
    if not isinstance(t, dict):
        return None
    k = t.get('resultType') or default
    if t.get('videoId'):
        k = 'song'
        vid = t['videoId']
    elif t.get('playlistId') and k != 'album':
        k = 'playlist'
        vid = t['playlistId']
    elif t.get('browseId'):
        vid = t['browseId']
        k = 'artist' if str(vid).startswith('UC') else 'album'
    elif t.get('channelId'):
        k = 'artist'
        vid = t['channelId']
    else:
        return None
    if not re.fullmatch(r'[\w.-]{2,180}', str(vid)):
        return None
    artists = t.get('artists') or []
    by = ', '.join(a.get('name', '') for a in artists if isinstance(a, dict) and a.get('name'))
    by = (
        by
        or t.get('artist')
        or t.get('author')
        or t.get('description')
        or {'playlist': 'Плейлист', 'album': 'Альбом', 'artist': 'Виконавець'}.get(k, 'YouTube Music')
    )
    if isinstance(by, list):
        by = ', '.join(str(a.get('name') or '') if isinstance(a, dict) else a
                       for a in by if isinstance(a, (dict, str))).strip(', ') or 'YouTube Music'
    if isinstance(by, dict):
        by = by.get('name', '')
    name = t.get('title') or t.get('artist') or t.get('name')
    if k == 'playlist' and vid == 'LM':
        name, by = 'Музика, яка сподобалася', 'YouTube Music'
    if not name:
        return None
    album = t.get('album') or {}
    img = image_for(t) or fallback
    return dict(
        title=str(name)[:220],
        artist=str(by)[:180],
        album=str(album.get('name', '') if isinstance(album, dict) else album)[:200],
        artist_id=(artists[0].get('id') or '') if artists and isinstance(artists[0], dict) else '',
        kind=k,
        id=str(vid),
        duration=seconds(t.get('duration_seconds') or t.get('duration')),
        art=key_for(img) if img else '',
        url=img,
    )


def offline():
    for directory in (MUSIC / 'SimpPear', MUSIC / 'NkShawa', MUSIC, IMPORT):
        if not directory.is_dir():
            continue
        for f in sorted(
            directory.iterdir() if directory == MUSIC else directory.rglob('*'),
            key=lambda v: v.name.casefold(),
        ):
            if not f.is_file() or f.suffix.lower() not in ('.m4a', '.flac', '.ogg', '.wav', '.mp3', '.aac'):
                continue
            try:
                track = mutagen.File(f)
                a = mutagen.File(f, easy=True) or {}
                artist, sep, title = f.stem.partition(' - ')
                get = lambda k, default: str((a.get(k) or [default])[0])
                pic = next(
                    (
                        f.with_suffix(e).read_bytes()
                        for e in ['.jpg', '.png', '.jpeg']
                        if f.with_suffix(e).is_file() and f.with_suffix(e).stat().st_size < 3500000
                    ),
                    None,
                )
                if not pic and track and track.tags:
                    tags = track.tags
                    if f.suffix.lower() == '.m4a' and tags.get('covr'):
                        pic = bytes(tags['covr'][0])
                    elif hasattr(tags, 'getall') and tags.getall('APIC'):
                        pic = tags.getall('APIC')[0].data
                    elif getattr(track, 'pictures', None):
                        pic = track.pictures[0].data
                key = ''
                if pic and len(pic) < 3500000:
                    key = key_for(str(f) + str(f.stat().st_mtime_ns))
                    if not (COV / key).exists():
                        (COV / key).write_bytes(pic)
                yield dict(
                    kind='file',
                    id=str(f),
                    title=get('title', title or f.stem),
                    artist=get('artist', artist if sep else 'На пристрої'),
                    album=get('album', ''),
                    art=key,
                    duration=int(getattr(track.info, 'length', 0) or 0),
                )
            except Exception:
                continue


def imported():
    for f in IMPORT.rglob('*.csv'):
        try:
            with f.open(encoding='utf-8-sig', newline='') as file:
                for row in csv.DictReader(file):
                    d = {str(k).strip().lower(): v for k, v in row.items()}

                    def val(*keys):
                        return next((d[k] for k in keys if d.get(k)), '')

                    v = val('video id', 'song id', 'videoid', 'ідентифікатор відео', 'ідентифікатор пісні')
                    if not re.fullmatch(r'[\w-]{11}', v):
                        continue
                    yield item(
                        {
                            'title': val('song title', 'title', 'track title', 'назва пісні', 'назва') or v,
                            'videoId': v,
                            'artist': val('artist names', 'artist name', 'artist', 'виконавець') or f.stem,
                            'album': val('album title', 'album'),
                        }
                    )
        except (OSError, csv.Error, UnicodeError):
            continue


def query(kind, value):
    if kind == 'file':
        return sorted(offline(), key=lambda r: not r.get('art'))
    if kind == 'import':
        return [t for t in offline() if Path(t['id']).is_relative_to(IMPORT)] + list(imported())
    yt = api()
    if kind == 'match':
        return [item(t) for t in yt.search(value, filter='songs', limit=5)[:5]]
    if kind == 'search':
        return [item(t) for t in yt.search(value, filter='songs', limit=36)] + [
            item(t) for t in yt.search(value, filter='albums', limit=6)[:5]
        ]
    if kind == 'mix':
        return [
            item(t)
            for t in yt.get_watch_playlist(videoId=value, limit=35, radio=True).get('tracks', [])
            if t.get('videoId') != value
        ]
    if kind == 'home':
        h = yt.get_home(8)
        if not any(t.get('videoId') for sec in h for t in sec.get('contents', [])):
            h.append(dict(contents=yt.search('Українські хіти', filter='songs', limit=18)))
        return [item(t) for sec in h for t in sec.get('contents', []) if t.get('videoId')] + [
            item(t) for sec in h for t in sec.get('contents', []) if not t.get('videoId')
        ]
    if kind == 'explore':
        data = yt.get_explore()
        return (
            [item(t, 'album') for t in (data.get('new_releases') or [])]
            + [item(t, 'playlist') for t in (data.get('top_songs') or []) if isinstance(t, dict)]
            + [item(t) for t in (data.get('new_videos') or [])]
        )
    if kind == 'album':
        a = yt.get_album(value)
        return [item(t, fallback=image_for(a)) for t in a.get('tracks', [])]
    if kind == 'artist':
        a = yt.get_artist(value)
        return [
            item(t)
            for sec in ('songs', 'albums', 'singles')
            for t in (a.get(sec) or {}).get('results', [])
        ]
    if kind == 'playlist':
        return [item(t) for t in yt.get_playlist(value, limit=250).get('tracks', [])]
    if kind == 'library':
        if not (BASE / 'google.bin').exists():
            return []  # Guest library must never enumerate the music folders
        return (
            [item(t, 'playlist') for t in yt.get_library_playlists(limit=90)]
            + [item(t, 'album') for t in yt.get_library_albums(limit=90)]
            + [item(t, 'artist') for t in yt.get_library_artists(limit=80)]
        )
    if kind == 'uploads':
        return [item(t) for t in yt.get_library_upload_songs(limit=250)]
    if kind == 'songs':
        return [item(t) for t in yt.get_library_songs(limit=250)]
    if kind == 'history':
        return [item(t) for t in yt.get_history()[:140]]
    raise ValueError('unknown')


# --- SimpMusic-style YouTube Music Audio Stream Resolver & Cache ---

def cached_audio(vid):
    for ext in ('m4a', 'mp3', 'ogg', 'aac', 'wav'):
        p = CACHE / f'{vid}.{ext}'
        if p.is_file() and p.stat().st_size > 8192:
            try:
                os.utime(p, None)
            except OSError:
                pass
            return p
    return None


def resolve_audio(vid):
    if not re.fullmatch(r'[A-Za-z0-9_-]{11}', vid):
        raise ValueError('Некоректний Video ID')
    hit = cached_audio(vid)
    if hit:
        return hit, 0
    if yt_dlp is None:
        raise RuntimeError('Модуль yt-dlp не знайдено в runtime/packages.')

    with stream_locks_guard:
        lock = stream_locks.setdefault(vid, threading.Lock())
    with lock:
        hit = cached_audio(vid)
        if hit:
            return hit, 0

        cookie = get_auth_cookie()
        http_headers = {'User-Agent': UA}
        if cookie:
            http_headers['Cookie'] = cookie

        tmp_stem = CACHE / f'.{vid}.{threading.get_ident()}'
        opts = {
            'quiet': True,
            'no_warnings': True,
            'noprogress': True,
            'noplaylist': True,
            'overwrites': True,
            'nopart': True,
            'format': 'bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/bestaudio[ext=mp3]/bestaudio[ext=ogg]/bestaudio',
            'outtmpl': str(tmp_stem) + '.%(ext)s',
            'socket_timeout': 14,
            'retries': 2,
            'http_headers': http_headers,
        }
        url = f'https://music.youtube.com/watch?v={vid}'
        downloaded = None
        try:
            with yt_dlp.YoutubeDL(opts) as ydl:
                info = ydl.extract_info(url, download=True)
                if not info:
                    raise RuntimeError('Не вдалося отримати аудіопотік YouTube Music.')
                downloaded = Path(ydl.prepare_filename(info))
            if not downloaded.is_file() or downloaded.stat().st_size < 4096:
                raise RuntimeError('Отримано порожній аудіопотік.')
            ext = downloaded.suffix.lstrip('.').lower() or 'm4a'
            if ext not in ('m4a', 'mp3', 'ogg', 'aac', 'wav'):
                ext = 'm4a'
            dest = CACHE / f'{vid}.{ext}'
            downloaded.replace(dest)
            duration = int(info.get('duration') or 0)
            images.submit(prune_audio)
            return dest, duration
        except Exception:
            if downloaded and downloaded.exists():
                downloaded.unlink(missing_ok=True)
            for leftover in CACHE.glob(f'.{vid}.{threading.get_ident()}.*'):
                leftover.unlink(missing_ok=True)
            raise


def handle_stream(vid, seq):
    try:
        path, duration = resolve_audio(vid)
        emit(op='stream', id=vid, seq=seq, path=str(path), duration=duration)
    except Exception as error:
        emit(
            op='error',
            task='stream',
            id=vid,
            seq=seq,
            msg='Не вдалося відтворити трек із YouTube Music. Перевір мережу або спробуй ще раз.',
            reason=f'{type(error).__name__}: {error}'[:160],
        )


def handle_prefetch(vid):
    try:
        resolve_audio(vid)
    except Exception:
        pass


# --- SimpMusic-style Google Account Login (Browser Window + Cookie Paste + OAuth) ---

def find_chromium():
    candidates = [
        Path(os.environ.get('PROGRAMFILES(X86)', r'C:\Program Files (x86)')) / 'Microsoft/Edge/Application/msedge.exe',
        Path(os.environ.get('PROGRAMFILES', r'C:\Program Files')) / 'Microsoft/Edge/Application/msedge.exe',
        Path(os.environ.get('PROGRAMFILES', r'C:\Program Files')) / 'Google/Chrome/Application/chrome.exe',
        Path(os.environ.get('PROGRAMFILES(X86)', r'C:\Program Files (x86)')) / 'Google/Chrome/Application/chrome.exe',
        Path(os.environ.get('LOCALAPPDATA', '')) / 'Google/Chrome/Application/chrome.exe',
    ]
    for p in candidates:
        if p.is_file():
            return str(p)
    for name in ('msedge.exe', 'chrome.exe', 'brave.exe'):
        found = shutil.which(name)
        if found:
            return found
    return None


def free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(('127.0.0.1', 0))
        return s.getsockname()[1]


def cdp_get_cookies(ws_url):
    parsed = urlsplit(ws_url)
    host = parsed.hostname or '127.0.0.1'
    port = parsed.port or 80
    path = parsed.path + (f'?{parsed.query}' if parsed.query else '')
    key = base64.b64encode(os.urandom(16)).decode()

    s = socket.create_connection((host, port), timeout=5)
    try:
        req = (
            f'GET {path} HTTP/1.1\r\n'
            f'Host: {host}:{port}\r\n'
            f'Upgrade: websocket\r\n'
            f'Connection: Upgrade\r\n'
            f'Sec-WebSocket-Key: {key}\r\n'
            f'Sec-WebSocket-Version: 13\r\n\r\n'
        )
        s.sendall(req.encode())
        buf = b''
        while b'\r\n\r\n' not in buf:
            chunk = s.recv(4096)
            if not chunk:
                return []
            buf += chunk
        header, rest = buf.split(b'\r\n\r\n', 1)
        if b' 101 ' not in header:
            return []

        payload = json.dumps({'id': 1, 'method': 'Network.getAllCookies'}).encode()
        mask = os.urandom(4)
        masked = bytes(b ^ mask[i % 4] for i, b in enumerate(payload))
        n = len(payload)
        if n < 126:
            frame = bytes([0x81, 0x80 | n]) + mask + masked
        elif n < 65536:
            frame = bytes([0x81, 0x80 | 126]) + struct.pack('!H', n) + mask + masked
        else:
            frame = bytes([0x81, 0x80 | 127]) + struct.pack('!Q', n) + mask + masked
        s.sendall(frame)

        def recv_exact(count):
            nonlocal rest
            while len(rest) < count:
                chunk = s.recv(65536)
                if not chunk:
                    raise EOFError()
                rest += chunk
            out, rest = rest[:count], rest[count:]
            return out

        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            b1, b2 = recv_exact(2)
            opcode = b1 & 0x0F
            length = b2 & 0x7F
            is_masked = bool(b2 & 0x80)
            if length == 126:
                length = struct.unpack('!H', recv_exact(2))[0]
            elif length == 127:
                length = struct.unpack('!Q', recv_exact(8))[0]
            m = recv_exact(4) if is_masked else None
            data = recv_exact(length)
            if m:
                data = bytes(b ^ m[i % 4] for i, b in enumerate(data))
            if opcode == 0x1:
                msg = json.loads(data.decode('utf-8', 'replace'))
                if msg.get('id') == 1:
                    return msg.get('result', {}).get('cookies', [])
            elif opcode == 0x8:
                break
    finally:
        try:
            s.close()
        except Exception:
            pass
    return []


def verify_and_save_cookie(cookie_str, authuser='0'):
    rev = revision
    headers = build_browser_headers(cookie_str, authuser)
    yt = YTMusic(location='UA', auth=headers, requests_session=Http())
    account_name = ''
    try:
        info = yt.get_account_info()
        account_name = (info or {}).get('accountName') or ''
    except Exception:
        # Fallback validation: try reading liked songs or library playlists
        yt.get_library_playlists(limit=1)
    label = f'Підключено Google · {account_name}' if account_name else 'Підключено Google'
    change_account(dict(mode='browser', cookie=cookie_str, authuser=str(authuser or '0'), account=account_name), label, rev)


def parse_cookie_input(raw):
    raw = (raw or '').strip()
    if not raw:
        raise ValueError('Порожнє поле cookies.')
    authuser = '0'
    # Case 1: JSON (browser.json or exported cookies array)
    if raw.startswith('{') or raw.startswith('['):
        try:
            data = json.loads(raw)
            if isinstance(data, dict):
                lower = {k.lower(): v for k, v in data.items()}
                if 'cookie' in lower:
                    return str(lower['cookie']).strip(), str(lower.get('x-goog-authuser', '0')).strip()
            elif isinstance(data, list):
                pairs = [
                    f"{c['name']}={c['value']}"
                    for c in data
                    if isinstance(c, dict) and c.get('name') and c.get('value') is not None
                ]
                if pairs:
                    return '; '.join(pairs), '0'
        except json.JSONDecodeError:
            pass
    # Case 2: DevTools request headers (multi-line)
    if '\n' in raw:
        cookie_val = ''
        lines = [l.strip() for l in raw.splitlines() if l.strip()]
        for i, line in enumerate(lines):
            low = line.lower()
            if low.startswith('cookie:'):
                v = line.split(':', 1)[1].strip()
                if not v and i + 1 < len(lines):
                    v = lines[i + 1]
                cookie_val = v
            elif low.startswith('x-goog-authuser:'):
                v = line.split(':', 1)[1].strip()
                if not v and i + 1 < len(lines):
                    v = lines[i + 1]
                if v.isdigit():
                    authuser = v
        if cookie_val:
            return cookie_val, authuser
    # Case 3: Raw Cookie string (with or without leading "Cookie: ")
    if raw.lower().startswith('cookie:'):
        raw = raw.split(':', 1)[1].strip()
    return raw, authuser


def cancel_browser_login():
    global login_proc, login_token
    with login_proc_lock:
        login_token += 1
        p = login_proc
        login_proc = None
    if p and p.poll() is None:
        try:
            p.terminate()
        except Exception:
            pass


def login_browser():
    global login_proc, login_token
    cancel_browser_login()
    browser = find_chromium()
    if not browser:
        return emit(
            op='login',
            msg='Не знайдено Microsoft Edge або Chrome. Встав Cookie з music.youtube.com нижче.',
        )
    AUTH_PROFILE.mkdir(exist_ok=True, parents=True)
    port = free_port()
    with login_proc_lock:
        my_token = login_token
        proc = subprocess.Popen(
            [
                browser,
                f'--app=https://music.youtube.com',
                f'--user-data-dir={AUTH_PROFILE}',
                f'--remote-debugging-port={port}',
                '--window-size=540,720',
                '--no-first-run',
                '--no-default-browser-check',
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        login_proc = proc

    emit(op='login', msg='Відкрито вікно Google / YouTube Music. Увійди в акаунт — підключення завершиться автоматично…')

    until = time.monotonic() + 360
    try:
        while time.monotonic() < until:
            with login_proc_lock:
                if my_token != login_token:
                    return
            if proc.poll() is not None:
                return emit(op='login', msg='Вікно входу закрито до завершення авторизації.')
            try:
                targets = requests.get(f'http://127.0.0.1:{port}/json', timeout=2).json()
                ws = next(
                    (
                        t.get('webSocketDebuggerUrl')
                        for t in targets
                        if t.get('type') == 'page' and t.get('webSocketDebuggerUrl')
                    ),
                    None,
                )
                if ws:
                    all_cookies = cdp_get_cookies(ws)
                    yt_cookies = {}
                    for c in all_cookies:
                        dom = (c.get('domain') or '').lower()
                        if dom.endswith('youtube.com'):
                            yt_cookies[c['name']] = c['value']
                    has_sapisid = any(k in yt_cookies for k in ('SAPISID', '__Secure-3PAPISID', '__Secure-1PAPISID'))
                    has_sid = any(k in yt_cookies for k in ('SID', '__Secure-3PSID', '__Secure-1PSID'))
                    if has_sapisid and has_sid:
                        cookie_str = '; '.join(f'{k}={v}' for k, v in yt_cookies.items())
                        emit(op='login', msg='Перевіряю сесію YouTube Music…')
                        verify_and_save_cookie(cookie_str, '0')
                        try:
                            proc.terminate()
                        except Exception:
                            pass
                        return
            except Exception:
                pass
            time.sleep(1.1)
        emit(op='login', msg='Час очікування входу вичерпано. Спробуй ще раз.')
    finally:
        with login_proc_lock:
            if login_proc is proc:
                login_proc = None
        if proc.poll() is None:
            try:
                proc.terminate()
            except Exception:
                pass


def login_cookie(req):
    try:
        cookie_str, authuser = parse_cookie_input(req.get('cookie', ''))
        emit(op='login', msg='Перевіряю Cookie у YouTube Music…')
        verify_and_save_cookie(cookie_str, authuser)
    except Exception as error:
        emit(op='login', msg=f'Не вдалося підключити: {error}')


def login_oauth(req):
    rev = revision
    ident = req['client'].strip()
    secret = req['secret'].strip()
    cred = OAuthCredentials(ident, secret, session=Http())
    code = cred.get_code()
    emit(op='login', msg='google.com/device   ·   ' + code['user_code'])
    until = time.monotonic() + min(code.get('expires_in', 300), 600)
    wait = max(5, int(code.get('interval', 5)))
    while time.monotonic() < until and rev == revision:
        time.sleep(wait)
        if rev != revision:
            return
        t = cred.token_from_code(code['device_code'])
        if t.get('access_token') and t.get('refresh_token'):
            t = {k: v for k, v in t.items() if k in ('access_token', 'refresh_token', 'scope', 'expires_in', 'token_type')}
            t['expires_at'] = int(time.time()) + int(t['expires_in'])
            return change_account(dict(mode='oauth', id=ident, secret=secret, token=t), 'Підключено Google', rev)
        if t.get('error') == 'slow_down':
            wait += 5
        elif t.get('error') != 'authorization_pending':
            break
    emit(op='login', msg='Підключення скасовано або код прострочено')


VIDEO_ID = re.compile(r'[A-Za-z0-9_-]{11}')


def liked_snapshot(yt):
    tracks = yt.get_liked_songs(limit=None)['tracks']
    if not isinstance(tracks, list):
        raise ValueError('missing liked songs')
    by_id = {}
    for track in tracks:
        vid = track.get('videoId') if isinstance(track, dict) else None
        if isinstance(vid, str) and VIDEO_ID.fullmatch(vid):
            by_id.setdefault(vid, track)
    return by_id


def needs_login(exc):
    text = str(exc).lower()
    return (isinstance(exc, SessionUnavailable)
            or getattr(getattr(exc, 'response', None), 'status_code', None) == 401
            or any(key in text for key in ('http 401', 'login_required', 'invalid_grant',
                                            'unauthenticated', 'request is missing required authentication')))


def handle_ratings(r, rev):
    k, seq = r['op'], r.get('seq', 0)
    change = k == 'rating'
    listing = k in ('likes', 'playlist')
    refresh = k == 'ratings' and r.get('refresh') is True
    vid = r.get('id', '') if change else ''
    try:
        if rev != revision:
            return
        if not (BASE / 'google.bin').is_file():
            raise SessionUnavailable()
        if change and not (type(seq) is int and seq > 0 and type(r.get('liked')) is bool
                           and type(r.get('revision')) is int and r['revision'] == rev
                           and isinstance(vid, str) and VIDEO_ID.fullmatch(vid)):
            raise ValueError('invalid rating')
        if refresh:
            local.revision = -1
        yt = api()
        if rev != revision:
            return
        if change:
            # Never retry a mutation. Only confirm it via read-only requests.
            status = LikeStatus.LIKE if r['liked'] else LikeStatus.INDIFFERENT
            result = yt.rate_song(vid, status)
            if not isinstance(result, dict) or 'error' in result:
                raise ValueError('unconfirmed rating')
        try:
            tracks = liked_snapshot(yt)
        except (requests.ConnectionError, requests.Timeout):
            if rev != revision:
                return
            time.sleep(0.8)
            tracks = liked_snapshot(yt)
        if change and (vid in tracks) != r['liked'] and rev == revision:
            time.sleep(0.65)
            tracks = liked_snapshot(yt)
        rows = [row for t in tracks.values() if (row := item(t))] if listing else []
        with session_lock:
            if rev != revision:
                return
            if change:
                emit(op=k, revision=rev, seq=seq, id=vid, ids=list(tracks),
                     verified=(vid in tracks) == r['liked'])
            else:
                emit(op='ratings', revision=rev, ids=list(tracks), refresh=refresh)
            if listing:
                emit(op=k, seq=seq, revision=rev, rows=rows)
        for row in rows:
            if row.get('url') and not (COV / row['art']).exists():
                images.submit(cover, row['url'])
    except Exception as exc:
        with session_lock:
            if rev != revision:
                return
            reauth = needs_login(exc)
            if reauth:
                local.revision = -1
            if listing and reauth:
                emit(op='error', task='ratings', revision=rev, reauth=True)
            emit(op='error', task=k, seq=seq, id=vid, revision=rev, reauth=reauth, refresh=refresh,
                 msg='Перевір вхід у Google.' if reauth else 'Не вдалося оновити «Сподобалося». Перевір мережу.')


# Radio Browser is a metadata directory. Never send Google headers or cookies here.
STATION_HOSTS = ('all.api.radio-browser.info', 'de1.api.radio-browser.info', 'fi1.api.radio-browser.info')
STATION_AGENT = 'NkShawa/8.1 (+https://github.com/NkShawa/NkShawa-Ripple)'
station_pool = ThreadPoolExecutor(2)
station_lock = threading.Lock()
station_cache = {}
station_query = 0
# Search suggestions are metadata only, with their own sequence and small in-memory cache.
match_query = 0
match_cache = {}
SPEECH = {'news', 'talk', 'talk radio', 'news talk', 'news and talk', 'news radio', 'newstalk',
          'spoken word', 'political talk', 'sports talk', 'sports news', 'weather', 'traffic',
          'information', 'noticias', 'actualités', 'nachrichten', 'новини', 'розмовне', 'wiadomości'}
MUSIC_TAG = re.compile(r'\b(music\w*|m[uú]sica|musique|musik|pop|rock|dance|rap|jazz|edm|house|chill|hits?|'
                       r'classical|blues|reggae|folk|oldies|metal|hip hop|techno|trance|country|soul|'
                       r'choral|orchestral|музик\w*|музык\w*|пісні|хіти|рок|поп|джаз)\b', re.I)


def broadcast_url(raw, resolve=False):
    import ipaddress
    if not isinstance(raw, str) or len(raw) > 2048 or re.search(r'[\x00-\x20\\]', raw):
        return ''
    try:
        parsed = urlsplit(raw)
        host = parsed.hostname or ''
        if (parsed.scheme not in ('https', 'http') or parsed.username is not None
                or parsed.password is not None or not host or '.' not in host
                or host.endswith(('.local', '.localhost', '.internal', '.lan', '.home', '.arpa'))
                or not re.fullmatch('[a-z0-9.-]+', host) or parsed.port == 0):
            return ''
        if re.fullmatch(r'[0-9.]+', host) and not ipaddress.ip_address(host).is_global:
            return ''
        if resolve:
            addresses = socket.getaddrinfo(host, parsed.port or 80, type=socket.SOCK_STREAM)
            if not addresses or any(not ipaddress.ip_address(a[4][0]).is_global for a in addresses):
                return ''
        return raw
    except (OSError, ValueError, UnicodeError):
        return ''


# The renderer only receives opaque cache keys. Artwork uses its own small worker
# pool, never the signed-in catalog session, media URLs or browser credentials.
logo_pool = ThreadPoolExecutor(3, thread_name_prefix="station-icon")
logo_lock = threading.Lock()
logo_sources = {}
logo_retry = {}
LOGO_MAX = 1024 * 1024
LOGO_AGE = 7 * 86400


def logo_url(raw):
    """Only direct public image paths on HTTPS, with no credentials or custom ports."""
    if not isinstance(raw, str):
        return ''
    raw = raw.strip()
    if raw.startswith('//'):
        raw = 'https:' + raw
    if raw.startswith('http://'):
        raw = 'https://' + raw[7:]
    if not raw.startswith('https://') or not broadcast_url(raw):
        return ''
    p = urlsplit(raw)
    if p.port not in (None, 443) or not p.path.isascii() or not p.query.isascii():
        return ''
    if not re.search(r'\.(?:ico|jpe?g|webp|png|svg)$', p.path, re.I):
        return ''
    return p._replace(fragment='').geturl()


def register_logo(raw):
    url = logo_url(raw)
    if not url:
        return ''
    key = key_for('radio-icon:' + url)
    with logo_lock:
        if key not in logo_sources and len(logo_sources) >= 2048:
            first = next(iter(logo_sources))
            del logo_sources[first]
            logo_retry.pop(first, None)
        logo_sources[key] = url
    return key


def logo_data_ok(data):
    if not data or len(data) > LOGO_MAX:
        return False
    if data.startswith((b'\x00\x00\x01\x00', b'\x89PNG\r\n\x1a\n', b'\xff\xd8\xff')):
        return True
    if data[:4] == b'RIFF' and data[8:12] == b'WEBP':
        return True
    if len(data) <= 128 * 1024:
        return b'<svg' in data[:1024].lower() and b'<!entity' not in data.lower()
    return False


def fetch_logo(url):
    import ipaddress
    import urllib3
    url = logo_url(url)
    if not url:
        return None
    p = urlsplit(url)
    host = p.hostname
    addresses = socket.getaddrinfo(host, 443, type=socket.SOCK_STREAM)
    ips = [ipaddress.ip_address(addr[4][0]) for addr in addresses]
    if not ips or any(not ip.is_global or ip.is_multicast for ip in ips):
        return None
    # Pin the checked IP for the connection while verifying TLS against the original host.
    ip = min(ips, key=lambda item: item.version)
    path = p.path + ('?' + p.query if p.query else '')
    with urllib3.HTTPSConnectionPool(str(ip), 443, assert_hostname=host, server_hostname=host,
                                     cert_reqs='CERT_REQUIRED', ca_certs=requests.certs.where()) as pool:
        resp = pool.urlopen('GET', path, redirect=False, retries=False, preload_content=False,
                            timeout=urllib3.Timeout(connect=2.5, read=4),
                            headers={'Host': host, 'User-Agent': STATION_AGENT,
                                     'Accept': 'image/png,image/x-icon,image/jpeg,image/webp,image/svg+xml',
                                     'Accept-Encoding': 'identity'})
        try:
            mime = resp.headers.get('Content-Type', '').split(';')[0].strip().lower()
            if resp.status != 200 or mime not in (
                'image/png', 'image/jpeg', 'image/x-icon', 'image/vnd.microsoft.icon',
                'image/ico', 'image/webp', 'image/svg+xml', 'application/octet-stream'
            ) or int(resp.headers.get('Content-Length', 0)) > LOGO_MAX:
                return None
            data = resp.read(LOGO_MAX + 1, decode_content=False)
            return data if logo_data_ok(data) else None
        finally:
            resp.close()


# Same-host touch icons advertised by the station when the directory has only a tiny ICO.
# Keep the directory URL as a fallback if the larger image disappears.
TOUCH_ICONS = {
    "https://www.radiobayraktar.ua/favicon.ico":
        "https://www.radiobayraktar.ua/static/img/apple-touch-icon.jpg",
}


def preferred_logo(url):
    alternate = TOUCH_ICONS.get(url)
    if alternate:
        try:
            data = fetch_logo(alternate)
            if data:
                return data
        except Exception:
            pass
    return fetch_logo(url)


def station_logo(key):
    if not isinstance(key, str) or not re.fullmatch('[0-9a-f]{36}', key):
        return
    ok = False
    try:
        with logo_lock:
            url = logo_sources.get(key)
            blocked = logo_retry.get(key, 0) > time.monotonic()
        if not url:
            return
        path = COV / key
        ok = path.is_file() and 0 < path.stat().st_size <= LOGO_MAX
        if blocked or (ok and time.time() - path.stat().st_mtime < LOGO_AGE):
            return
        with logo_lock:
            logo_retry[key] = time.monotonic() + 300
        data = preferred_logo(url)
        if not data:
            return
        tmp = path.with_suffix(f'.{threading.get_ident()}.tmp')
        try:
            tmp.write_bytes(data)
            tmp.replace(path)
            ok = True
        finally:
            tmp.unlink(missing_ok=True)
        with logo_lock:
            logo_retry.pop(key, None)
    except Exception:
        # An unavailable icon never cancels a directory response or interrupts playback.
        pass
    finally:
        emit(op='station_logo', id=key, ok=ok)


def parse_stations(data):
    rows, urls = {}, {}
    def label(s, size):
        return ' '.join(str(s or '').split())[:size]
    for s in data:
        if not isinstance(s, dict) or s.get('lastcheckok') != 1:
            continue
        key = s.get('stationuuid')
        if not isinstance(key, str) or not re.fullmatch(r'[a-f0-9-]{36}', key):
            continue
        name = label(s.get('name'), 88)
        if not name:
            continue
        tags = [label(v, 48).lower() for v in str(s.get('tags') or '').split(',') if v.strip()]
        uri = broadcast_url(s.get('url_resolved') or s.get('url'))
        playable = bool(uri and SPEECH.intersection(tags) and not MUSIC_TAG.search(name + ' ' + ' '.join(tags)))
        codec = label(s.get('codec'), 10)
        bitrate = s.get('bitrate')
        # Directory tags are user-supplied. Never present them as a station description.
        spoken = label(s.get('language'), 26)
        details = [label(s.get('country'), 35), spoken[:1].upper() + spoken[1:]]
        if codec and codec != 'UNKNOWN':
            details.append(codec)
        if isinstance(bitrate, int) and 0 < bitrate <= 4096:
            details.append(f'{bitrate} kbps')
        row = dict(id=key, name=name, description='  ·  '.join(v for v in details if v),
                   country=label(s.get('countrycode'), 2).upper(), playable=playable,
                   homepage=label(s.get('homepage'), 180))
        icon = register_logo(s.get('favicon'))
        if icon:
            row['logo'] = icon
        dedup = (name.casefold(), row['country'])
        if dedup in rows:
            old = rows[dedup]
            # Duplicate listings can have different metadata for the same station.
            if icon:
                old.setdefault('logo', icon)
            elif 'logo' in old:
                row['logo'] = old['logo']
            if not playable or (old['playable'] and not uri.startswith('https://')):
                continue
            urls.pop(old['id'], None)
        rows[dedup] = row
        if playable:
            urls[key] = uri
    return sorted(rows.values(), key=lambda row: not row['playable']), urls


def search_stations(query):
    params = dict(limit=65, hidebroken='true', order='clickcount', reverse='true')
    if query:
        params['name'] = query
    else:
        params['tag'] = 'news'
    for host in STATION_HOSTS:
        try:
            with requests.get('https://' + host + '/json/stations/search', params=params,
                              headers={'User-Agent': STATION_AGENT, 'Accept': 'application/json'},
                              timeout=(2.5, 5), allow_redirects=False) as resp:
                if resp.status_code == 429:
                    break
                if resp.status_code != 200:
                    continue
                raw = resp.json()
                if isinstance(raw, list):
                    return parse_stations(raw[:65])
        except (requests.RequestException, ValueError):
            continue
    raise RuntimeError('station directory unavailable')


def station_matches(req):
    """A slow directory cannot block the separate music search or replace an open radio dialog."""
    seq = req['seq']
    q = ' '.join(req.get('query', '').split())[:96]
    key = q.casefold()
    with station_lock:
        if seq != match_query:
            return
        saved = match_cache.get(key)
    try:
        if len(q) < 2:
            rows = []
        elif saved and time.monotonic() - saved[0] < 120 and not req.get('refresh'):
            rows = saved[1]
        else:
            data, _ = search_stations(q)
            if not data and req.get('radio_hint'):
                # A directory may omit the conventional "radio" prefix or use a different script.
                term = re.sub(r'^(?:радіо|радио|радыё|radio|rádio|radyo|радіостанція)\s+|'
                              r'\s+(?:радіо|радио|radio|fm)$', '', q, flags=re.I).strip()
                if len(term) > 1 and term != q:
                    data, _ = search_stations(term)
            rows = [{f: item[f] for f in ('name', 'country', 'description', 'logo') if f in item}
                    for item in data[:65]]
            def rank(item):
                name = item['name'].casefold()
                return (name != key, not name.startswith(key), not name.endswith(' ' + key))
            rows.sort(key=rank)
        with station_lock:
            if seq != match_query:
                return
            if len(q) >= 2 and (not saved or rows is not saved[1]):
                match_cache[key] = (time.monotonic(), rows)
                if len(match_cache) > 20:
                    del match_cache[min(match_cache, key=lambda k: match_cache[k][0])]
        emit(op='station_matches', seq=seq, rows=rows)
    except Exception:
        emit(op='error', task='station_matches', seq=seq)


def stations_command(r):
    global station_cache
    op, seq = r['op'], r['seq']
    try:
        if op == 'stations':
            with station_lock:
                if seq != station_query:
                    return
            rows, urls = search_stations(' '.join(r.get('query', '').split())[:96])
            with station_lock:
                if seq == station_query:
                    station_cache = urls
                    emit(op=op, seq=seq, rows=rows)
            return
        with station_lock:
            uri = station_cache.get(r.get('id'), '')
        uri = broadcast_url(uri, resolve=True)
        if not uri:
            raise ValueError('unsupported station')
        emit(op='tune', seq=seq, uri=uri)
    except Exception:
        emit(op='error', task=op, seq=seq)


def perform(r):
    k = r['op']
    v = r.get('id', '')
    s = r.get('seq', 0)
    try:
        if k == 'cover':
            u = r.get('url', '')
            if image_for(dict(thumbnails=[dict(url=u)])) == u and u and key_for(u) == v:
                images.submit(cover, u)
            return
        if k == 'stream':
            streams.submit(handle_stream, v, s)
            return
        if k == 'prefetch':
            prefetches.submit(handle_prefetch, v)
            return
        if k == 'login_browser':
            return login_browser()
        if k == 'login_cancel':
            return cancel_browser_login()
        if k == 'login_cookie':
            return login_cookie(r)
        if k == 'login':
            return login_oauth(r)
        if k == 'logout':
            cancel_browser_login()
            return change_account(None, 'Від’єднано Google')
        if k == 'library' and r.get('refresh'):
            local.revision = -1
        if k == 'lyrics':
            if not re.fullmatch(r'[A-Za-z0-9_-]{11}', v):
                raise ValueError('id')
            lid = api().get_watch_playlist(videoId=v, limit=2).get('lyrics')
            return emit(
                op=k,
                seq=s,
                msg=(api().get_lyrics(lid).get('lyrics') if lid else '') or 'Для цієї пісні немає тексту.',
            )
        key = ('user' if (BASE / 'google.bin').exists() else 'public') + ':' + k + ':' + v
        rev = revision
        cache = None
        if k not in ('file', 'import', 'library', 'likes', 'songs', 'history', 'uploads') and not r.get('refresh'):
            with db_lock:
                cache = db.execute('select at,data from pages where name=?', (key,)).fetchone()
        if cache and time.time() - cache[0] < 720:
            rows = json.loads(cache[1])
        else:
            try:
                rows = query(k, v)
            except Exception:
                if not cache:
                    raise
                rows = json.loads(cache[1])
            if rev != revision:
                return
            rows = list({(t['kind'], t['id']): t for t in rows if t}.values())[:350]
            if rows and k not in ('file', 'import', 'library', 'likes', 'songs', 'history', 'uploads'):
                with db_lock:
                    db.execute('insert or replace into pages values(?,?,?)', (key, time.time(), json.dumps(rows)))
                    db.execute(
                        'delete from pages where rowid in (select rowid from pages order by at desc limit -1 offset 60)'
                    )
                    db.commit()
        emit(op=k, seq=s, rows=rows)
        for row in rows:
            if row.get('url') and not (COV / row['art']).exists():
                images.submit(cover, row['url'])
    except Exception as error:
        messages = {
            'login': 'Не вдалося підключити Google. Перевір дані OAuth.',
            'lyrics': 'Не вдалося отримати текст.',
        }
        emit(
            op='error',
            task=k,
            seq=s,
            msg=messages.get(k, 'Не вдалося отримати список. Перевір мережу або доступ до акаунта.'),
            reason=type(error).__name__,
        )


if __name__ == '__main__':
    images.submit(prune)
    ready()
    # The embedded interpreter runs with -I, so resolve only the bundled module.
    import runpy
    listening = runpy.run_path(str(Path(__file__).with_name('scrobble.py')))['Scrobbler'](
        lambda data=None: store(data, scrobble=True), emit)
    listening.submit({'action': 'status'})
    for line in sys.stdin:
        try:
            req = json.loads(line)
            if req['op'] == 'scrobble':
                listening.submit(req)
            elif req['op'] == 'station_logo':
                logo_pool.submit(station_logo, req.get('id'))
            elif req['op'] == 'station_matches':
                with station_lock:
                    match_query = req['seq']
                station_pool.submit(station_matches, req)
            elif req['op'] in ('stations', 'tune'):
                if req['op'] == 'stations':
                    with station_lock:
                        station_query = req['seq']
                station_pool.submit(stations_command, req)
            elif req['op'] in ('rating', 'ratings', 'likes') or (
                req['op'] == 'playlist' and req.get('id') in ('LM', 'VLLM')
            ):
                votes.submit(handle_ratings, req, revision)
            else:
                pool.submit(perform, req)
        except (KeyError, ValueError):
            pass
    cancel_browser_login()
    os._exit(0)
