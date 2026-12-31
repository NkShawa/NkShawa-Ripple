"""JSON-lines worker with SimpMusic-style YouTube Music streaming & Google browser/cookie auth."""
import sys, os, threading, time, json, re, sqlite3, hashlib, csv, ctypes, base64, socket, struct, subprocess, shutil
from pathlib import Path
from contextlib import contextmanager
from concurrent.futures import ThreadPoolExecutor
from urllib.parse import urlsplit
import requests, mutagen
from ytmusicapi import YTMusic as BaseYTMusic, OAuthCredentials, LikeStatus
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
OFFLINE = BASE / "Offline"
OFFLINE.mkdir(exist_ok=True, parents=True)
OFFLINE_INDEX = OFFLINE / "index.json"
LYRICS_CACHE = BASE / "LyricsCache"
LYRICS_CACHE.mkdir(exist_ok=True, parents=True)
QUALITY_FILE = BASE / "audio_quality.txt"
AUTH_PROFILE = BASE / "AuthBrowser"
MUSIC = Path.home() / "Music"
offline_lock = threading.RLock()
ytdlp_update_lock = threading.Lock()
OFFLINE_ID_RE = re.compile(r'^(?:[A-Za-z0-9_-]{11}|sc_[A-Za-z0-9_-]{1,64})$')


def get_innertube_http():
    sess = getattr(local, 'innertube_http', None)
    if sess is None:
        sess = requests.Session()
        sess.trust_env = False
        local.innertube_http = sess
    return sess

db = sqlite3.connect(BASE / "catalog.sqlite3", check_same_thread=False, timeout=5)
db.execute("create table if not exists pages (name text primary key, at integer, data text)")
db.execute("delete from pages where at < ?", (time.time() - 86400 * 7,))
db.commit()
db_lock = threading.Lock()
print_lock = threading.Lock()
local = threading.local()

stream_locks_guard = threading.Lock()
stream_locks = {}
latest_stream_seq = 0
active_streams = 0
login_proc_lock = threading.Lock()
login_proc = None
login_token = 0

UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"


def prune():
    now = time.time()
    for p in COV.iterdir():
        if p.is_file() and p.name.endswith('.tmp'):
            try:
                if now - p.stat().st_mtime > 3600:
                    p.unlink(missing_ok=True)
            except OSError:
                pass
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
            if p.is_file() and not p.name.endswith('.tmp') and p.name != 'sc_index.json'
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
exports = ThreadPoolExecutor(1)
export_cancel_lock = threading.Lock()
export_cancel_event = threading.Event()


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
    if sys.platform.startswith('linux'):
        from linux_vault import protect
        raw = protect(b, bool(pack))
    else:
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


def extract_sapisid(cookie_str):
    cookies = cookie_dict(cookie_str or '')
    return cookies.get('__Secure-3PAPISID') or cookies.get('SAPISID') or cookies.get('__Secure-1PAPISID') or ''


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


class ProfileBusy(SessionUnavailable):
    """Protected storage could not be opened. Google has not rejected a login."""


def requires_signin(data):
    """Only a sign-in action in the main message means a rejected session."""
    if not isinstance(data, dict):
        return False
    contents = data.get('contents') or {}
    if not isinstance(contents, dict):
        return False
    browse = (contents.get('singleColumnBrowseResultsRenderer')
              or contents.get('twoColumnBrowseResultsRenderer')
              or {})
    if not isinstance(browse, dict):
        return False
    containers = list(browse.get('tabs') or [])
    secondary = browse.get('secondaryContents')
    if isinstance(secondary, dict):
        containers.append({'tabRenderer': {'content': secondary}})
    for tab in containers:
        if not isinstance(tab, dict):
            continue
        content = tab.get('tabRenderer', {}).get('content', {})
        if not isinstance(content, dict):
            continue
        for section in content.get('sectionListRenderer', {}).get('contents', []):
            if not isinstance(section, dict):
                continue
            items = section.get('itemSectionRenderer', {}).get('contents', [section])
            for item in items:
                if not isinstance(item, dict):
                    continue
                button = item.get('messageRenderer', {}).get('button', {}).get('buttonRenderer', {})
                if 'signInEndpoint' in button.get('navigationEndpoint', {}):
                    return True
    return False


def is_logged_out(data):
    if not isinstance(data, dict):
        return False
    ctx = data.get('responseContext') or {}
    if isinstance(ctx, dict):
        web = ctx.get('mainAppWebResponseContext') or {}
        if isinstance(web, dict) and web.get('loggedOut') is True:
            return True
    err = data.get('error')
    if isinstance(err, dict):
        code = err.get('code')
        status = str(err.get('status') or '').upper()
        if code == 401 or status in ('UNAUTHENTICATED', 'LOGIN_REQUIRED'):
            return True
    return False


@contextmanager
def profile_writer():
    # Serialize sign-in, sign-out and background renewals across app windows.
    if sys.platform.startswith('linux'):
        import fcntl
        with (BASE / 'session.lock').open('a+b') as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            yield
        return
    import msvcrt
    with (BASE / 'session.lock').open('a+b') as lock:
        lock.seek(0)
        msvcrt.locking(lock.fileno(), msvcrt.LK_LOCK, 1)
        try:
            yield
        finally:
            lock.seek(0)
            msvcrt.locking(lock.fileno(), msvcrt.LK_UNLCK, 1)


def profile_stamp():
    try:
        st = (BASE / 'google.bin').stat()
        return (st.st_ino, st.st_mtime_ns, st.st_size)
    except OSError:
        return None


class BrowserHttp(Http):
    """Keep server-issued changes separate from the static headers used by ytmusicapi."""
    def __init__(self):
        super().__init__()
        self.updates = {}

    def request(self, method, url, **kwargs):
        # ytmusicapi bootstraps X-Goog-Visitor-Id with a guest GET. It must
        # never contribute cookies to the authenticated session or its jar.
        headers = requests.structures.CaseInsensitiveDict(kwargs.get('headers') or {})
        if not (headers.get('cookie') and headers.get('authorization')):
            with Http() as guest:
                return guest.request(method, url, **kwargs)
        response = super().request(method, url, **kwargs)
        # Keep cookie updates isolated from RequestsCookieJar across requests.
        self.cookies.clear()
        if not response.cookies or not response.ok or response.history:
            return response
        target = urlsplit(response.url)
        if (method.upper() == 'POST' and target.scheme == 'https'
                and target.netloc == 'music.youtube.com' and target.path.startswith('/youtubei/')):
            # A login prompt can also arrive as HTTP 200 with guest cookies.
            try:
                payload = response.json()
                if (not isinstance(payload, dict) or 'error' in payload or requires_signin(payload)
                        or payload.get('responseContext', {}).get('mainAppWebResponseContext', {}).get('loggedOut') is True):
                    return response
            except (ValueError, AttributeError, TypeError):
                return response
            for cookie in response.cookies:
                if (cookie.domain.lstrip('.') in ('youtube.com', 'music.youtube.com')
                        and cookie.path == '/' and cookie.secure and not cookie.is_expired()
                        and cookie.value and not any(ch in cookie.value for ch in ';\r\n')):
                    self.updates[cookie.name] = cookie.value
        return response

    def renewed(self, original):
        cookies = cookie_dict(original)
        if not any(cookies.get(k) != v for k, v in self.updates.items()):
            return original
        cookies.update(self.updates)
        return '; '.join(f'{k}={v}' for k, v in cookies.items())


def save_renewal(original, updated, rev):
    if original == updated:
        return
    # A late response must never restore a disconnected account or replace a newer sign-in.
    with session_lock:
        if rev != revision:
            return
        try:
            with profile_writer():
                if store() == original:
                    store(updated)
                    return profile_stamp()
        except (OSError, ValueError):
            # A failed disk write must not turn a successful request into a sign-out.
            return


class YTMusic(BaseYTMusic):
    saved_profile = None

    def save_session(self):
        cfg = self.saved_profile
        if not cfg:
            return
        if cfg.get('mode') == 'browser':
            renewed = self._session.renewed(cfg['cookie'])
            if renewed == cfg['cookie']:
                return
            updated = dict(cfg, cookie=renewed)
        else:
            token = getattr(self, '_token', None)
            if not token:
                return
            # Read the refreshed fields without invoking another network refresh.
            fields = vars(token)
            if not fields.get('access_token') or fields['access_token'] == cfg['token'].get('access_token'):
                return
            updated = dict(cfg, token={k: fields.get(k, v) for k, v in cfg['token'].items()})
        stamp = save_renewal(cfg, updated, self.profile_revision)
        if stamp is not None:
            self.saved_profile = updated
            if cfg.get('mode') == 'browser':
                sapisid = extract_sapisid(renewed)
                if hasattr(self, 'base_headers') and isinstance(self.base_headers, dict):
                    self.base_headers['cookie'] = renewed
                    if sapisid:
                        self.base_headers['authorization'] = get_authorization(f'{sapisid} https://music.youtube.com')
                if sapisid:
                    self.sapisid = sapisid
                self._session.updates.clear()
            if getattr(local, 'yt', None) is self:
                local.stamp = stamp
        else:
            if cfg.get('mode') == 'browser' and hasattr(self, '_session'):
                self._session.updates.clear()
            if getattr(local, 'yt', None) is self:
                local.revision = -1

    def _send_request(self, endpoint, body, additionalParams=""):
        response = super()._send_request(endpoint, body, additionalParams)
        # YouTube can return HTTP 200 with a sign-in prompt instead of playlist data.
        # Catch it before the playlist parser raises a generic missing-header KeyError.
        browse_id = str(body.get('browseId', '')) if endpoint == 'browse' and isinstance(body, dict) else ''
        private_list = (browse_id in ('VLLM', 'FEmusic_history') or
                        browse_id.startswith(('FEmusic_liked_', 'FEmusic_library_', 'FEmusic_upload')))
        private_endpoint = (
            private_list
            or endpoint == 'account/account_menu'
            or str(endpoint).startswith(('like/', 'subscription/', 'playlist/create', 'playlist/delete', 'browse/edit_playlist', 'feedback'))
        )
        if private_endpoint and (requires_signin(response) or is_logged_out(response)):
            raise SessionUnavailable()
        if endpoint == 'browse' and browse_id.startswith('UC'):
            self.artist_counts = song_counts(response)
        self.save_session()
        return response


def session_config():
    # A locked file or temporarily unavailable Windows profile is not a sign-out.
    for delay in (0, 0.12, 0.35, 0.7):
        if delay:
            time.sleep(delay)
        try:
            cfg = store()
            if cfg is None and not (BASE / 'google.bin').is_file():
                return None
            if isinstance(cfg, dict):
                if (cfg.get('mode') == 'browser' and cfg.get('cookie')) or (
                    cfg.get('token') and cfg.get('id') and cfg.get('secret')
                ):
                    return cfg
                raise SessionUnavailable()
        except SessionUnavailable as exc:
            if type(exc) is SessionUnavailable:
                raise
        except (OSError, ValueError, TypeError, AttributeError):
            pass
    raise ProfileBusy()


def change_account(pack, label, expected=None):
    global revision
    with session_lock:
        if expected is not None and expected != revision:
            return False
        with profile_writer():
            if pack is None:
                (BASE / 'google.bin').unlink(missing_ok=True)
            else:
                store(pack)
        revision += 1
        with db_lock:
            db.execute('delete from pages')
            db.commit()
        emit(op='account', revision=revision, auth=bool(pack), msg=label, account=(pack or {}).get('account', ''))
        return True


def ready():
    with session_lock:
        try:
            cfg = session_config()
            emit(op='ready', revision=revision, auth=bool(cfg), account=(cfg or {}).get('account', ''))
        except ProfileBusy:
            # Let the next account request retry without replacing the protected file.
            emit(op='ready', revision=revision, auth=True, account='', retry_profile=True)
        except SessionUnavailable:
            emit(op='ready', revision=revision, auth=True, account='', reauth=True)


def reset_local_client():
    yt = getattr(local, 'yt', None)
    sess = getattr(yt, '_session', None)
    if sess is not None and hasattr(sess, 'close'):
        try:
            sess.close()
        except Exception:
            pass
    local.yt = None
    local.revision = -1
    local.stamp = None


def api():
    with session_lock:
        rev = revision
        stamp = profile_stamp()
        if getattr(local, 'revision', -1) == rev and getattr(local, 'stamp', None) == stamp:
            return local.yt
        cfg = session_config()
    http = BrowserHttp() if cfg and cfg.get('mode') == 'browser' else Http()
    options = {}
    if cfg:
        if cfg.get('mode') == 'browser':
            options = dict(auth=build_browser_headers(cfg['cookie'], cfg.get('authuser', '0')))
        else:
            options = dict(
                auth=dict(cfg['token']),
                oauth_credentials=OAuthCredentials(cfg['id'], cfg['secret'], session=Http()),
            )
    yt = YTMusic(location='UA', requests_session=http, **options)
    if cfg and cfg.get('mode') == 'browser' and isinstance(yt, BaseYTMusic):
        sapisid = extract_sapisid(cfg['cookie'])
        if sapisid:
            yt.sapisid = sapisid
    yt.saved_profile, yt.profile_revision = cfg, rev
    with session_lock:
        if rev != revision:
            raise SessionUnavailable()
        local.yt, local.revision, local.stamp = yt, rev, stamp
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


def file_gain(tags):
    # A ReplayGain track tag is already a signed correction in dB.
    for key in ('replaygain_track_gain', 'TXXX:replaygain_track_gain',
                'TXXX:REPLAYGAIN_TRACK_GAIN', '----:com.apple.iTunes:replaygain_track_gain'):
        value = tags.get(key)
        if not value:
            continue
        if isinstance(value, (list,tuple)):
            value = value[0]
        if isinstance(value,bytes):
            value = value.decode('ascii','ignore')
        m = re.fullmatch(r'\s*([+-]?\d{1,3}(?:\.\d+)?)\s*(?:dB)?\s*',str(value),re.I)
        if m:
            return max(-24.0,min(12.0,float(m[1])))
    return 0.0


def offline():
    for directory in (MUSIC / 'SimpPear', MUSIC / 'NkShawa', MUSIC, IMPORT):
        if not directory.is_dir():
            continue
        for f in sorted(
            directory.iterdir() if directory == MUSIC else directory.rglob('*'),
            key=lambda v: v.name.casefold(),
        ):
            if not f.is_file() or f.suffix.lower() not in ('.m4a', '.flac', '.ogg', '.opus', '.wav', '.mp3', '.aac'):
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
                    replay_db=file_gain(track.tags or {}),
                    duration=int(getattr(track.info, 'length', 0) or 0),
                )
            except Exception:
                continue


def load_offline_index():
    with offline_lock:
        if OFFLINE_INDEX.is_file():
            try:
                data = json.loads(OFFLINE_INDEX.read_text(encoding='utf-8'))
                if isinstance(data, dict):
                    return data
            except Exception:
                pass
        return {}


def save_offline_index(idx):
    with offline_lock:
        tmp = OFFLINE_INDEX.with_suffix('.tmp')
        tmp.write_text(json.dumps(idx, ensure_ascii=False), encoding='utf-8')
        tmp.replace(OFFLINE_INDEX)


def imported():
    # Include permanently pinned offline tracks first so they are always browsable without internet.
    idx = load_offline_index()
    for vid, meta in idx.items():
        if not OFFLINE_ID_RE.fullmatch(str(vid)):
            continue
        if any((OFFLINE / f'{vid}.{ext}').is_file() for ext in ('m4a', 'mp3', 'ogg', 'aac', 'wav')):
            yield {
                'id': vid,
                'kind': 'song',
                'source': meta.get('source') or ('SoundCloud' if vid.startswith('sc_') else 'YouTube Music'),
                'title': str(meta.get('title') or vid)[:220],
                'artist': str(meta.get('artist') or '')[:180],
                'album': str(meta.get('album') or '')[:180],
                'artist_id': str(meta.get('artist_id') or ''),
                'duration': int(meta.get('duration') or 0),
                'art': str(meta.get('art') or ''),
                'url': str(meta.get('url') or ''),
                'replay_db': float(meta.get('replay_db') or 0.0),
            }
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


def advanced_search(yt, value):
    import unicodedata

    spec = json.loads(value)
    kinds = ('song', 'artist', 'album', 'playlist')
    index = spec['kind']
    if type(index) is not int or not 0 <= index < len(kinds):
        return []
    kind = kinds[index]
    fields = {'title': spec.get('name', '').strip()}
    if kind in ('song', 'album'):
        fields['artist'] = spec.get('artist', '').strip()
    if kind == 'song':
        fields['album'] = spec.get('album', '').strip()

    def normalize(text):
        text = unicodedata.normalize('NFKC', text.casefold())
        return ' '.join(re.findall(r'\w+', re.sub("[’ʼ']", '', text)))

    terms = {key: normalize(text) for key, text in fields.items() if text}
    if not terms or not all(terms.values()):
        return []
    query_text = ' '.join(filter(None, fields.values()))
    matches = []
    for raw in yt.search(query_text, filter=kind + 's', limit=60):
        # Search returns a VL-prefixed browseId for many playlists.
        if kind == 'playlist' and isinstance(raw, dict) and not raw.get('playlistId'):
            browse = raw.get('browseId') or ''
            if browse.startswith('VL'):
                raw = dict(raw, playlistId=browse[2:])
        row = item(raw, default=kind)
        if not row or row['kind'] != kind:
            continue
        normalized = {key: normalize(row[key]) for key in terms}
        if all(all(word in normalized[key] for word in term.split())
               for key, term in terms.items()):
            matches.append(row)
    return matches


def song_counts(data):
    # The library omits the audience column for some artist layouts.
    counts = {}
    def visit(node):
        if isinstance(node, list):
            for child in node:
                visit(child)
        elif isinstance(node, dict):
            if 'musicShelfRenderer' in node:
                for record in node['musicShelfRenderer'].get('contents', []):
                    row = record.get('musicResponsiveListItemRenderer', {})
                    key = row.get('playlistItemData', {}).get('videoId')
                    cols = row.get('flexColumns', [])
                    if key and len(cols) >= 4:
                        cell = cols[2].get('musicResponsiveListItemFlexColumnRenderer', {}).get('text', {})
                        runs = cell.get('runs') or []
                        if runs and not runs[0].get('navigationEndpoint'):
                            counts[key] = str(runs[0].get('text') or '')[:48]
                return
            if 'musicCarouselShelfRenderer' not in node:
                for child in node.values():
                    visit(child)
    visit(data.get('contents'))
    return counts


def get_artist_page(yt, channel, language):
    # The bundled parser matches shelf names in English. Preserve those sections
    # even when the localized artist response contains only a header and songs.
    artist = yt.get_artist(channel)
    if language == 'uk':
        client = yt.context['context']['client']
        old = client['hl']
        try:
            client['hl'] = 'uk'
            localized = yt.get_artist(channel)
            for key in ('name', 'description', 'subscribers', 'monthlyListeners'):
                if localized.get(key):
                    artist[key] = localized[key]
            local_hits = (localized.get('songs') or {}).get('results')
            if local_hits:
                artist['songs'] = localized['songs']
        except Exception:
            pass
        finally:
            client['hl'] = old
    counts = getattr(yt, 'artist_counts', {})
    for track in (artist.get('songs') or {}).get('results') or []:
        if isinstance(track, dict) and not track.get('views'):
            track['views'] = counts.get(track.get('videoId'))
    return artist_rows(artist, channel)


def artist_rows(artist, channel):
    # Keep the original wide artwork. Album thumbnails are normally resized to a square.
    url = image_for(artist)
    if url:
        url = artist['thumbnails'][-1]['url']
        if url.startswith('//'):
            url = 'https:' + url
    header = dict(kind='profile', id=artist.get('channelId') or channel,
                  title=artist.get('name') or '', bio=(artist.get('description') or '').strip()[:6000],
                  listeners=re.sub(r'\s+(слухачів на місяць|monthly listeners|monthly audience)$', '', str(artist.get('monthlyListeners') or ''), flags=re.I), fans=str(artist.get('subscribers') or ''),
                  following=artist.get('subscribed') is True, url=url, art=key_for(url) if url else '')
    header['counts'] = []
    rows, seen = [header], set()
    for section, label, expected in [('songs', 'hits', 'song'), ('albums', 'albums', 'album'),
                                     ('singles', 'singles', 'album'), ('related', 'related', 'artist')]:
        header[label] = 0
        for raw in (artist.get(section) or {}).get('results') or []:
            row = item(raw, default=expected)
            if not row or row['kind'] != expected or (row['kind'], row['id']) in seen:
                continue
            seen.add((row['kind'], row['id']))
            if expected == 'song':
                header['counts'].append(str(raw.get('views') or ''))
                row['artist_id'] = row['artist_id'] or header['id']
            elif expected == 'artist':
                row['artist'] = str(raw.get('subscribers') or '')
            else:
                row['artist'] = str(raw.get('year') or header['title'])
            header[label] += 1
            rows.append(row)
            if header[label] >= 30:
                break
    return rows


def follow_artist(req, rev):
    channel, follow = req.get('id'), req.get('follow')
    if not isinstance(channel, str) or not re.fullmatch(r'UC[\w-]{22}', channel) or type(follow) is not bool:
        raise ValueError('artist')
    if not (BASE / 'google.bin').is_file():
        raise SessionUnavailable()
    yt = api()
    if rev != revision:
        return
    result = yt.subscribe_artist(channel) if follow else yt.unsubscribe_artists([channel])
    if not isinstance(result, dict) or 'error' in result:
        raise ValueError('subscription')
    with session_lock:
        if rev != revision:
            return
        with db_lock:
            db.execute("delete from pages where name like 'user:artist-profile:%'")
            db.commit()
        emit(op='follow_artist', seq=req['seq'], id=channel, following=follow)
def search_creators(yt, term, songs, language):
    # Keep the group first, then a matching solo profile, then other channels.
    def names(q, category, limit):
        try:
            hits = yt.search(q, filter=category, limit=limit) or []
        except Exception:
            return []
        rows = []
        for hit in hits[:limit]:
            if not isinstance(hit, dict):
                continue
            name = hit.get('title') or hit.get('artist') or hit.get('name')
            channel = hit.get('browseId') or hit.get('channelId') or ''
            if not isinstance(name, str) or not str(channel).startswith('UC'):
                continue
            row = item(dict(title=name, browseId=channel, thumbnails=hit.get('thumbnails') or []))
            if row:
                row['artist'] = ('Канал' if language=='uk' else 'Channel') if category=='profiles' else (
                    'Виконавець' if language=='uk' else 'Artist')
                rows.append(row)
        return rows

    main = names(term, 'artists', 8)
    profiles = names(term, 'profiles', 5)
    first = re.split(r'\s+(?:і|й|та|и|&|and|feat\.?|ft\.?|x|\+)\s+', term.strip(), maxsplit=1, flags=re.I)[0]
    related = []
    if first != term.strip() and len(first)>=3:
        key = first.casefold()
        related = [a for a in names(first, 'artists', 6)
                   if key in a['title'].casefold() and a['title'].casefold()!=term.strip().casefold()]
    for song in songs[:10]:
        for a in song.get('artists') or []:
            if isinstance(a, dict) and str(a.get('id') or '').startswith('UC') and a.get('name'):
                if first.casefold() in a['name'].casefold() or a['name'].casefold() in term.casefold():
                    row = item(dict(title=a['name'],browseId=a['id']))
                    if row:
                        row['artist']='YouTube Music'
                        profiles.append(row)
    def relevant(row):
        words = re.findall(r'\w+',term.casefold())
        title = row['title'].casefold()
        compact = ''.join(re.findall(r'\w+',title))
        return (bool(compact) and (compact in ''.join(words) or ''.join(words) in compact or
                any(len(w)>=4 and w in title for w in words)))
    main = [r for r in main if relevant(r)]
    if first != term.strip():
        main = [r for r in main if first.casefold() in r['title'].casefold()][:1]
    profiles = [r for r in profiles if relevant(r)]
    seen = {}
    for row in main[:1] + related[:1] + profiles[:1] + main[1:] + profiles[1:]:
        seen.setdefault(row['id'],row)
    return list(seen.values())[:16]


def query(kind, value, language="en"):
    if kind == 'file':
        return sorted(offline(), key=lambda r: not r.get('art'))
    if kind == 'import':
        return [t for t in offline() if Path(t['id']).is_relative_to(IMPORT)] + list(imported())
    yt = api()
    if kind == 'advanced':
        return advanced_search(yt, value)
    if kind == 'match':
        return [item(t) for t in yt.search(value, filter='songs', limit=5)[:5]]
    if kind in ('search','creators'):
        if kind == 'creators':
            return search_creators(yt, value, [], language)
        songs = yt.search(value, filter='songs', limit=36) or []
        try:
            albums = yt.search(value, filter='albums', limit=6) or []
        except Exception:
            albums = []
        return ([item(t) for t in songs] + [item(t) for t in albums[:5]]
                + search_creators(yt, value, songs, language))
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
        return get_artist_page(yt, value, language)
    if kind == 'playlist':
        return [item(t) for t in yt.get_playlist(value, limit=250).get('tracks', [])]
    if kind == 'playlist' and value in ('LM', 'VLLM') and not (BASE / 'google.bin').is_file():
        raise SessionUnavailable()
    if kind == 'library':
        if not (BASE / 'google.bin').is_file():
            raise SessionUnavailable()
        return (
            [item(t, 'playlist') for t in yt.get_library_playlists(limit=90)]
            + [item(t, 'album') for t in yt.get_library_albums(limit=90)]
            + [item(t, 'artist') for t in yt.get_library_artists(limit=80)]
        )
    if kind == 'uploads':
        if not (BASE / 'google.bin').is_file():
            raise SessionUnavailable()
        return [item(t) for t in yt.get_library_upload_songs(limit=250)]
    if kind == 'songs':
        if not (BASE / 'google.bin').is_file():
            raise SessionUnavailable()
        return [item(t) for t in yt.get_library_songs(limit=250)]
    if kind == 'history':
        if not (BASE / 'google.bin').is_file():
            raise SessionUnavailable()
        return [item(t) for t in yt.get_history()[:140]]
    raise ValueError('unknown')


# --- SimpMusic-style YouTube Music Audio Stream Resolver & Cache ---

class StreamCancelled(Exception):
    pass


consecutive_stream_errors = 0
last_error_update_check = 0.0

GOOGLE_AUTH_COOKIE_NAMES = frozenset({
    'SAPISID', '__Secure-1PAPISID', '__Secure-3PAPISID',
    'SID', '__Secure-1PSID', '__Secure-3PSID',
    '__Secure-1PSIDTS', '__Secure-3PSIDTS',
    'HSID', 'SSID', 'APISID', 'LOGIN_INFO', 'ACCOUNT_CHOOSER',
})


def get_audio_quality():
    try:
        if QUALITY_FILE.is_file():
            q = QUALITY_FILE.read_text(encoding='utf-8').strip().lower()
            if q in ('low', 'medium', 'high'):
                return q
    except OSError:
        pass
    q = (os.getenv('NKSHAWA_AUDIO_QUALITY') or 'high').strip().lower()
    return q if q in ('low', 'medium', 'high') else 'high'


def set_audio_quality(quality):
    q = str(quality or 'high').strip().lower()
    if q not in ('low', 'medium', 'high'):
        q = 'high'
    try:
        QUALITY_FILE.write_text(q, encoding='utf-8')
    except OSError:
        pass
    return q


def select_audio_formats(quality=None):
    """Return (primary, fallback) yt-dlp format strings for the requested quality tier."""
    q = (quality or get_audio_quality()).strip().lower()
    if q == 'low':
        return (
            'bestaudio[abr<=72][ext=m4a]/bestaudio[abr<=72][acodec!=opus]/worstaudio[ext=m4a]/bestaudio[ext=m4a]',
            'bestaudio[abr<=96]/worstaudio/bestaudio',
        )
    if q == 'medium':
        return (
            'bestaudio[abr<=136][ext=m4a]/bestaudio[abr<=136][acodec!=opus]/bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]',
            'bestaudio[abr<=144]/bestaudio[ext=m4a]/best[ext=mp4]',
        )
    return (
        'bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/bestaudio[ext=mp3]/bestaudio[ext=ogg]/bestaudio[acodec!=opus]',
        'bestaudio[ext=m4a]/bestaudio[acodec^=mp4a]/best[ext=mp4][acodec^=mp4a]/best[ext=mp4]',
    )


def collect_auth_cookies(all_cookies):
    """Merge .youtube.com cookies with essential .google.com session cookies (.youtube.com wins)."""
    merged = {}
    for c in all_cookies or ():
        dom = (c.get('domain') or '').lower()
        name = c.get('name') or ''
        if not name:
            continue
        if dom.endswith('google.com') and name in GOOGLE_AUTH_COOKIE_NAMES:
            merged.setdefault(name, c.get('value', ''))
        elif dom.endswith('youtube.com'):
            merged[name] = c.get('value', '')
    return merged


def is_rate_or_bot_error(exc):
    text = str(exc or '').lower()
    if 'http error 429' in text or 'too many requests' in text:
        return 'rate'
    if 'sign in to confirm' in text or 'not a bot' in text:
        return 'bot'
    return ''


def is_stale_stream(seq):
    if seq is None:
        return False
    with stream_locks_guard:
        return seq < latest_stream_seq


def write_netscape_cookies(cookie_str, path):
    cookies = cookie_dict(cookie_str)
    if not cookies:
        return None
    lines = ['# Netscape HTTP Cookie File\n']
    exp = int(time.time()) + 86400 * 30
    for k, v in cookies.items():
        if not k or '\n' in k or '\r' in k or '\n' in v or '\r' in v:
            continue
        lines.append(f'.youtube.com\tTRUE\t/\tTRUE\t{exp}\t{k}\t{v}\n')
        lines.append(f'music.youtube.com\tFALSE\t/\tTRUE\t{exp}\t{k}\t{v}\n')
    path.write_text(''.join(lines), encoding='utf-8')
    return str(path)


def find_ffmpeg():
    exe = 'ffmpeg.exe' if os.name == 'nt' else 'ffmpeg'
    here = Path(__file__).resolve().parent
    for cand in (here / exe, here / 'runtime' / exe, BASE / exe):
        if cand.is_file():
            return str(cand)
    return shutil.which('ffmpeg')


def cached_audio(vid):
    for folder in (OFFLINE, CACHE):
        for ext in ('m4a', 'mp3', 'ogg', 'opus', 'aac', 'wav', 'webm'):
            p = folder / f'{vid}.{ext}'
            if p.is_file() and p.stat().st_size > 8192:
                if folder is CACHE:
                    try:
                        os.utime(p, None)
                    except OSError:
                        pass
                return p
    return None


def fast_innertube_resolve(vid, seq=None, cancel_event=None):
    """Fast direct InnerTube ANDROID_VR audio stream resolver (~0.4-0.8s vs ~3.5s yt-dlp+deno).
    Returns (Path, duration_sec) on direct unencrypted URL hit, or None to fall back to yt-dlp.
    """
    if cancel_event is not None and cancel_event.is_set():
        raise StreamCancelled()
    if vid.startswith('sc_') or is_stale_stream(seq):
        return None
    payload = {
        'videoId': vid,
        'contentCheckOk': True,
        'racyCheckOk': True,
        'context': {
            'client': {
                'clientName': 'ANDROID_VR',
                'clientVersion': '1.60.19',
                'androidSdkVersion': 32,
                'userAgent': 'com.google.android.apps.youtube.vr.oculus/1.60.19 (Linux; U; Android 12L; eureka-user Build/SQ3A.220605.009.A1) gzip',
                'hl': 'en',
                'gl': 'US',
                'osName': 'Android',
                'osVersion': '12L',
            }
        },
    }
    headers = {
        'Content-Type': 'application/json',
        'X-YouTube-Client-Name': '28',
        'X-YouTube-Client-Version': '1.60.19',
        'User-Agent': payload['context']['client']['userAgent'],
    }
    resp = get_innertube_http().post(
        'https://www.youtube.com/youtubei/v1/player?prettyPrint=false',
        json=payload,
        headers=headers,
        timeout=(3.5, 6.0),
    )
    if resp.status_code != 200:
        return None
    data = resp.json()
    if (data.get('playabilityStatus') or {}).get('status') != 'OK':
        return None
    formats = (data.get('streamingData') or {}).get('adaptiveFormats') or []
    mp4a = [
        f for f in formats
        if f.get('url')
        and 'audio/mp4' in (f.get('mimeType') or '')
        and 'signatureCipher' not in f
    ]
    if not mp4a:
        return None
    q = get_audio_quality()
    mp4a.sort(key=lambda f: int(f.get('bitrate') or 0))
    if q == 'low':
        chosen = mp4a[0]
    elif q == 'medium':
        mid = [f for f in mp4a if int(f.get('bitrate') or 0) <= 148000]
        chosen = mid[-1] if mid else mp4a[0]
    else:
        chosen = mp4a[-1]

    stream_url = chosen['url']
    tid = threading.get_ident()
    tmp = CACHE / f'.fast.{vid}.{tid}.tmp'
    try:
        with get_innertube_http().get(
            stream_url,
            headers={'User-Agent': headers['User-Agent']},
            stream=True,
            timeout=(3.5, 14.0),
        ) as dl:
            if dl.status_code not in (200, 206):
                return None
            total = 0
            with tmp.open('wb') as out:
                for chunk in dl.iter_content(chunk_size=262144):
                    if cancel_event is not None and cancel_event.is_set():
                        raise StreamCancelled()
                    if is_stale_stream(seq):
                        raise StreamCancelled()
                    if seq is None and cancel_event is None:
                        with stream_locks_guard:
                            if active_streams > 0:
                                raise StreamCancelled()
                    if chunk:
                        out.write(chunk)
                        total += len(chunk)
        if total < 4096:
            tmp.unlink(missing_ok=True)
            return None
        dest = CACHE / f'{vid}.m4a'
        tmp.replace(dest)
        dur = int((data.get('videoDetails') or {}).get('lengthSeconds') or 0)
        images.submit(prune_audio)
        return dest, dur
    except StreamCancelled:
        tmp.unlink(missing_ok=True)
        raise
    except Exception:
        tmp.unlink(missing_ok=True)
        return None


def resolve_audio(vid, seq=None, cancel_event=None):
    global active_streams, consecutive_stream_errors, last_error_update_check
    if not re.fullmatch(r'([A-Za-z0-9_-]{11}|sc_[A-Za-z0-9_-]{1,64})', vid):
        raise ValueError('Некоректний Video ID')
    if (cancel_event is not None and cancel_event.is_set()) or is_stale_stream(seq):
        raise StreamCancelled()
    hit = cached_audio(vid)
    if hit:
        return hit, 0
    if yt_dlp is None:
        raise RuntimeError('Модуль yt-dlp не знайдено в runtime/packages.')

    with stream_locks_guard:
        if len(stream_locks) > 128:
            for old_k in [k for k, lk in list(stream_locks.items()) if not lk.locked()][:64]:
                stream_locks.pop(old_k, None)
        lock = stream_locks.setdefault(vid, threading.Lock())
        if seq is not None:
            active_streams += 1
    try:
        with lock:
            if (cancel_event is not None and cancel_event.is_set()) or is_stale_stream(seq):
                raise StreamCancelled()
            hit = cached_audio(vid)
            if hit:
                return hit, 0

            # Fast path: direct InnerTube ANDROID_VR stream (~0.4-0.8s) before spawning yt-dlp + deno.
            if not vid.startswith('sc_'):
                fast_hit = fast_innertube_resolve(vid, seq=seq, cancel_event=cancel_event)
                if fast_hit is not None:
                    with stream_locks_guard:
                        consecutive_stream_errors = 0
                    return fast_hit

            cookie = get_auth_cookie()
            tid = threading.get_ident()
            ck_path = CACHE / f'.ck.{tid}.txt'
            cookiefile = None
            try:
                if cookie:
                    try:
                        cookiefile = write_netscape_cookies(cookie, ck_path)
                    except OSError:
                        cookiefile = None

                def hook(_d):
                    if (cancel_event is not None and cancel_event.is_set()) or is_stale_stream(seq):
                        raise StreamCancelled()
                    if seq is None and cancel_event is None:
                        with stream_locks_guard:
                            if active_streams > 0:
                                raise StreamCancelled()

                ffmpeg_path = find_ffmpeg()
                if vid.startswith('sc_'):
                    sc_url = ''
                    for sc_idx_path in (BASE / 'sc_index.json', CACHE / 'sc_index.json'):
                        if sc_idx_path.is_file():
                            try:
                                sc_url = json.loads(sc_idx_path.read_text(encoding='utf-8')).get(vid, '')
                            except Exception:
                                sc_url = ''
                        if sc_url:
                            break
                    if not sc_url or 'soundcloud%3Atracks%3A' in sc_url:
                        raise RuntimeError('Трек SoundCloud застарів в індексі — повтори пошук у SoundCloud.')
                    url = sc_url
                    base_opts = {
                        'quiet': True,
                        'no_warnings': True,
                        'noprogress': True,
                        'noplaylist': True,
                        'overwrites': True,
                        'nopart': True,
                        'socket_timeout': 18,
                        'retries': 3,
                        'fragment_retries': 3,
                        'http_headers': {'User-Agent': UA},
                        'progress_hooks': [hook],
                    }
                    if ffmpeg_path:
                        base_opts['ffmpeg_location'] = ffmpeg_path
                    attempts = [
                        ('bestaudio[protocol^=http][ext=mp3]/bestaudio[protocol^=http][ext=m4a]/bestaudio[ext=mp3]/bestaudio[ext=m4a]/bestaudio[acodec!=opus]/bestaudio', {}),
                        ('bestaudio/best', {}),
                    ]
                else:
                    deno_path = next(
                        (
                            str(p)
                            for p in (
                                Path(__file__).resolve().parent / 'runtime' / 'deno.exe',
                                BASE / 'deno.exe',
                                Path(shutil.which('deno') or ''),
                            )
                            if p.is_file()
                        ),
                        None,
                    )

                    url = f'https://music.youtube.com/watch?v={vid}'
                    base_opts = {
                        'quiet': True,
                        'no_warnings': True,
                        'noprogress': True,
                        'noplaylist': True,
                        'overwrites': True,
                        'nopart': True,
                        'socket_timeout': 18,
                        'retries': 3,
                        'fragment_retries': 3,
                        'cachedir': str(CACHE / '.ytdlp_cache'),
                        'http_headers': {'User-Agent': UA},
                        'progress_hooks': [hook],
                    }
                    if deno_path:
                        base_opts['js_runtimes'] = {'deno': {'path': deno_path}}
                        base_opts['remote_components'] = ['ejs:github']
                    if ffmpeg_path:
                        base_opts['ffmpeg_location'] = ffmpeg_path

                    fmt_primary, fmt_fallback = select_audio_formats()

                    attempts = []
                    if cookiefile:
                        attempts.append((fmt_primary, {'cookiefile': cookiefile}))
                    attempts.append((fmt_primary, {}))
                    attempts.append((fmt_fallback, {'extractor_args': {'youtube': {'player_client': ['android_vr', 'ios', 'web']}}}))

                last_error = None
                for fmt, extra in attempts:
                    if (cancel_event is not None and cancel_event.is_set()) or is_stale_stream(seq):
                        raise StreamCancelled()
                    tmp_stem = CACHE / f'.{vid}.{tid}'
                    opts = dict(base_opts, format=fmt, outtmpl=str(tmp_stem) + '.%(ext)s', **extra)
                    downloaded = None
                    try:
                        with yt_dlp.YoutubeDL(opts) as ydl:
                            info = ydl.extract_info(url, download=True)
                            if not info:
                                raise RuntimeError('Не вдалося отримати аудіопотік.')
                            req_dls = info.get('requested_downloads') or []
                            fp = req_dls[0].get('filepath') if req_dls and isinstance(req_dls[0], dict) else None
                            downloaded = Path(fp) if fp else Path(ydl.prepare_filename(info))
                            if not downloaded.is_file():
                                candidates = [p for p in CACHE.glob(f'.{vid}.{tid}.*') if p.is_file() and p.stat().st_size >= 4096]
                                if candidates:
                                    downloaded = candidates[0]
                        if not downloaded.is_file() or downloaded.stat().st_size < 4096:
                            raise RuntimeError('Отримано порожній аудіопотік.')
                        ext = downloaded.suffix.lstrip('.').lower() or 'm4a'
                        if ext not in ('m4a', 'mp3', 'ogg', 'opus', 'aac', 'wav', 'webm'):
                            ext = 'm4a'
                        dest = CACHE / f'{vid}.{ext}'
                        downloaded.replace(dest)
                        duration = int(info.get('duration') or 0)
                        with stream_locks_guard:
                            consecutive_stream_errors = 0
                        images.submit(prune_audio)
                        return dest, duration
                    except StreamCancelled:
                        if downloaded and downloaded.exists():
                            downloaded.unlink(missing_ok=True)
                        for leftover in CACHE.glob(f'.{vid}.{tid}.*'):
                            leftover.unlink(missing_ok=True)
                        raise
                    except Exception as exc:
                        last_error = exc
                        if downloaded and downloaded.exists():
                            downloaded.unlink(missing_ok=True)
                        for leftover in CACHE.glob(f'.{vid}.{tid}.*'):
                            leftover.unlink(missing_ok=True)
                        kind = is_rate_or_bot_error(exc)
                        if kind == 'rate':
                            raise RuntimeError('YouTube Music тимчасово обмежив запити (429). Зачекай хвилину й спробуй ще раз.') from exc
                if not vid.startswith('sc_'):
                    trigger_update = False
                    with stream_locks_guard:
                        consecutive_stream_errors += 1
                        now_m = time.monotonic()
                        if consecutive_stream_errors >= 2 and now_m - last_error_update_check > 900:
                            last_error_update_check = now_m
                            consecutive_stream_errors = 0
                            trigger_update = True
                    if trigger_update:
                        threading.Thread(target=maybe_update_ytdlp, kwargs={'force': True}, daemon=True).start()
                    if is_rate_or_bot_error(last_error) == 'bot':
                        raise RuntimeError('YouTube попросив підтвердити акаунт. Онови вхід у Google в налаштуваннях.') from last_error
                raise last_error or RuntimeError('Не вдалося отримати аудіопотік YouTube Music.')
            finally:
                ck_path.unlink(missing_ok=True)
    finally:
        if seq is not None:
            with stream_locks_guard:
                active_streams = max(0, active_streams - 1)


def handle_stream(vid, seq):
    try:
        path, duration = resolve_audio(vid, seq=seq)
        if not is_stale_stream(seq):
            emit(op='stream', id=vid, seq=seq, path=str(path), duration=duration)
    except StreamCancelled:
        return
    except Exception as error:
        if is_stale_stream(seq):
            return
        emit(
            op='error',
            task='stream',
            id=vid,
            seq=seq,
            msg='Не вдалося відтворити трек із YouTube Music. Перевір мережу або спробуй ще раз.',
            reason=f'{type(error).__name__}: {error}'[:160],
        )


def handle_prefetch(vid):
    with stream_locks_guard:
        if active_streams > 0:
            return
    try:
        resolve_audio(vid, seq=None)
    except Exception:
        pass


def maybe_update_ytdlp(force=False):
    if yt_dlp is None:
        return
    if not ytdlp_update_lock.acquire(blocking=False):
        return
    stamp = BASE / 'ytdlp_check.txt'
    try:
        if not force and stamp.is_file() and time.time() - stamp.stat().st_mtime < 86400 * 7:
            return
        pkg_dir = Path(__file__).resolve().parent / 'runtime' / 'packages'
        if not pkg_dir.is_dir():
            return
        meta = requests.get('https://pypi.org/pypi/yt-dlp/json', timeout=(4, 8)).json()
        latest = meta['info']['version']
        current = getattr(getattr(yt_dlp, 'version', None), '__version__', '')
        if not latest or latest == current:
            stamp.write_text(latest or current, encoding='utf-8')
            return
        wheel_entry = next(
            (u for u in meta.get('urls', []) if u.get('packagetype') == 'bdist_wheel'),
            None,
        )
        if not wheel_entry:
            return
        wheel_url = wheel_entry.get('url') or ''
        expected_sha = ((wheel_entry.get('digests') or {}).get('sha256') or '').lower()
        parsed_wheel = urlsplit(wheel_url)
        if (
            parsed_wheel.scheme != 'https'
            or parsed_wheel.hostname != 'files.pythonhosted.org'
            or not re.fullmatch(r'[0-9a-f]{64}', expected_sha)
        ):
            return
        import zipfile, io
        resp = requests.get(wheel_url, timeout=(6, 30), stream=True)
        resp.raise_for_status()
        chunks = []
        total = 0
        for chunk in resp.iter_content(chunk_size=65536):
            total += len(chunk)
            if total > 25 * 1024 * 1024:
                return
            chunks.append(chunk)
        raw = b''.join(chunks)
        if hashlib.sha256(raw).hexdigest().lower() != expected_sha:
            return
        pkg_root = pkg_dir.resolve()
        with zipfile.ZipFile(io.BytesIO(raw)) as zf:
            for info in zf.infolist():
                dest = (pkg_root / info.filename).resolve()
                if pkg_root != dest and pkg_root not in dest.parents:
                    return
            zf.extractall(pkg_root)
        stamp.write_text(latest, encoding='utf-8')
    except Exception:
        pass
    finally:
        ytdlp_update_lock.release()


# --- SimpMusic-style Google Account Login (Browser Window + Cookie Paste + OAuth) ---

def find_chromium():
    if sys.platform.startswith('linux'):
        return next((p for browser in ('google-chrome', 'chromium', 'chromium-browser', 'brave-browser')
                     if (p := shutil.which(browser))), None)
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


def is_music_page_url(url):
    p = urlsplit(str(url or ''))
    return p.scheme == 'https' and (p.hostname or '').lower() == 'music.youtube.com'


def filter_browser_cookies(all_cookies):
    """Collect non-expired, safe YouTube/Google auth cookies for browser sign-in."""
    now = time.time()
    merged = {}
    for c in all_cookies or ():
        if not isinstance(c, dict):
            continue
        dom = str(c.get('domain') or '').lower()
        name = str(c.get('name') or '')
        val = c.get('value')
        if not name or val is None:
            continue
        val = str(val)
        if not val or any(ch in val for ch in ';\r\n') or any(ch in name for ch in '=;\r\n'):
            continue
        exp = c.get('expires')
        if isinstance(exp, (int, float)) and exp > 0 and exp < now:
            continue
        if dom in ('google.com', '.google.com') and name in GOOGLE_AUTH_COOKIE_NAMES:
            merged.setdefault(name, val)
        elif dom in ('youtube.com', '.youtube.com', 'music.youtube.com', '.music.youtube.com'):
            merged[name] = val
    return merged


def verify_and_save_cookie(cookie_str, authuser='0', expected_token=None):
    rev = revision
    headers = build_browser_headers(cookie_str, authuser)
    http = BrowserHttp()
    yt = YTMusic(location='UA', auth=headers, requests_session=http)
    if isinstance(yt, BaseYTMusic):
        sapisid = extract_sapisid(cookie_str)
        if sapisid:
            yt.sapisid = sapisid
    account_name = ''
    try:
        info = yt.get_account_info()
        account_name = (info or {}).get('accountName') or ''
    except (requests.RequestException, SessionUnavailable):
        raise
    except Exception as exc:
        if needs_login(exc):
            raise SessionUnavailable() from exc
    # Always verify a private library endpoint so expired or partial cookies cannot pass.
    snapshot = yt.get_liked_songs(limit=1)
    if not isinstance(snapshot, dict) or not isinstance(snapshot.get('tracks'), list):
        raise SessionUnavailable()
    label = f'Підключено Google · {account_name}' if account_name else 'Підключено Google'
    profile = dict(mode='browser', cookie=http.renewed(cookie_str),
                   authuser=str(authuser or '0'), account=account_name)
    if expected_token is None:
        return change_account(profile, label, rev)
    # Cancellation and commit must agree on which login owns this response.
    # All network calls above have already finished before we enter this lock.
    with login_proc_lock:
        if expected_token != login_token:
            return False
        return change_account(profile, label, rev)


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
                    cookie_val = str(lower['cookie']).strip()
                    if any(ch in cookie_val for ch in '\r\n'):
                        raise ValueError('Некоректний формат cookies.')
                    return cookie_val, str(lower.get('x-goog-authuser', '0')).strip()
            elif isinstance(data, list):
                if any(isinstance(c, dict) and c.get('domain') for c in data):
                    merged = filter_browser_cookies(data)
                    if merged:
                        return '; '.join(f'{k}={v}' for k, v in merged.items()), '0'
                pairs = [
                    f"{c['name']}={c['value']}"
                    for c in data
                    if isinstance(c, dict) and c.get('name') and c.get('value') is not None
                    and not any(ch in str(c['value']) for ch in ';\r\n')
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
    if any(ch in raw for ch in '\r\n'):
        raise ValueError('Некоректний формат cookies.')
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
            p.wait(timeout=2)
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
                '--new-window',
                '--disable-extensions',
                '--no-first-run',
                '--no-default-browser-check',
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        login_proc = proc

    emit(op='login', msg='Відкрито вікно Google / YouTube Music. Увійди в акаунт — підключення завершиться автоматично…')

    started_at = time.monotonic()
    until = started_at + 360
    cdp_seen = False
    cdp_miss = 0
    rejected_fps = set()
    prompted_relogin = False
    try:
        while time.monotonic() < until:
            with login_proc_lock:
                if my_token != login_token:
                    return
            if proc.poll() is not None and (cdp_seen or time.monotonic() - started_at > 8):
                return emit(op='login', msg='Вікно входу закрито до завершення авторизації.')
            try:
                targets = requests.get(f'http://127.0.0.1:{port}/json', timeout=2).json()
                cdp_seen = True
                cdp_miss = 0
                page = next(
                    (
                        t
                        for t in targets
                        if t.get('type') == 'page' and t.get('webSocketDebuggerUrl')
                        and is_music_page_url(t.get('url'))
                    ),
                    None,
                )
                ws = page.get('webSocketDebuggerUrl') if page else None
                all_cookies = cdp_get_cookies(ws) if ws else []
            except Exception:
                if cdp_seen:
                    cdp_miss += 1
                    if cdp_miss >= 3:
                        return emit(op='login', msg='Вікно входу закрито до завершення авторизації.')
                time.sleep(1.0)
                continue

            if ws:
                yt_cookies = filter_browser_cookies(all_cookies)
                has_sapisid = any(k in yt_cookies for k in ('SAPISID', '__Secure-3PAPISID', '__Secure-1PAPISID'))
                has_sid = any(k in yt_cookies for k in ('SID', '__Secure-3PSID', '__Secure-1PSID'))
                if has_sapisid and has_sid:
                    cookie_str = '; '.join(f'{k}={v}' for k, v in yt_cookies.items())
                    fp = hashlib.sha256(cookie_str.encode()).hexdigest()
                    if fp in rejected_fps:
                        if not prompted_relogin:
                            emit(op='login', msg='Відкрито вікно Google / YouTube Music. Увійди в акаунт — підключення завершиться автоматично…')
                            prompted_relogin = True
                        time.sleep(1.0)
                        continue
                    time.sleep(1.2)
                    with login_proc_lock:
                        if my_token != login_token:
                            return
                    try:
                        refreshed = filter_browser_cookies(cdp_get_cookies(ws))
                        if refreshed:
                            yt_cookies = refreshed
                            cookie_str = '; '.join(f'{k}={v}' for k, v in yt_cookies.items())
                            fp = hashlib.sha256(cookie_str.encode()).hexdigest()
                    except Exception:
                        pass
                    if fp in rejected_fps:
                        time.sleep(1.0)
                        continue
                    emit(op='login', msg='Перевіряю сесію YouTube Music…')
                    try:
                        saved = verify_and_save_cookie(cookie_str, '0', expected_token=my_token)
                        if saved:
                            try:
                                proc.terminate()
                            except Exception:
                                pass
                        return
                    except (requests.Timeout, requests.ConnectionError):
                        emit(op='login', msg='Немає з’єднання з інтернетом')
                        time.sleep(2.0)
                        continue
                    except Exception as exc:
                        if isinstance(exc, (SessionUnavailable, ValueError)) or needs_login(exc):
                            rejected_fps.add(fp)
                            prompted_relogin = True
                            emit(op='login', msg='Увійди в акаунт Google у відкритому вікні та заверши вхід.')
                        else:
                            emit(op='login', msg='Не вдалося підтвердити вхід. Повтори спробу.')
                        time.sleep(1.2)
                        continue
            time.sleep(1.0)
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
        if verify_and_save_cookie(cookie_str, authuser):
            cancel_browser_login()
    except requests.Timeout:
        emit(op='login', msg='YouTube Music не відповідає. Спробуй ще раз.')
    except requests.ConnectionError:
        emit(op='login', msg='Немає з’єднання з інтернетом')
    except ValueError as exc:
        msg = str(exc)
        if msg in ('Порожнє поле cookies.', 'У cookies відсутній SAPISID — переконайся, що ти увійшов в акаунт Google.'):
            emit(op='login', msg=msg)
        else:
            emit(op='login', msg='Не вдалося підтвердити вхід. Повтори спробу.')
    except Exception as exc:
        if needs_login(exc):
            emit(op='login', msg='Перевір вхід у Google.')
        else:
            emit(op='login', msg='Не вдалося підтвердити вхід. Повтори спробу.')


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
        try:
            t = cred.token_from_code(code['device_code'])
        except (requests.Timeout, requests.ConnectionError):
            continue
        if t.get('access_token') and t.get('refresh_token'):
            t = {k: v for k, v in t.items() if k in ('access_token', 'refresh_token', 'scope', 'expires_in', 'token_type')}
            t['expires_at'] = int(time.time()) + int(t['expires_in'])
            if change_account(dict(mode='oauth', id=ident, secret=secret, token=t), 'Підключено Google', rev):
                cancel_browser_login()
            return
        if t.get('error') == 'slow_down':
            wait += 5
        elif t.get('error') != 'authorization_pending':
            break
    if rev != revision:
        return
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
    if isinstance(exc, (ProfileBusy, requests.Timeout, requests.ConnectionError)):
        return False
    text = str(exc).lower()
    status = getattr(getattr(exc, 'response', None), 'status_code', None)
    return (isinstance(exc, SessionUnavailable)
            or status == 401
            or any(key in text for key in ('http 401', 'login_required', 'invalid_grant',
                                            'invalid_token', 'token has been expired or revoked',
                                            'unauthenticated', 'request is missing required authentication',
                                            'missing sapisid', 'відсутній sapisid')))


def handle_ratings(r, rev):
    k, seq = r['op'], r.get('seq', 0)
    change = k == 'rating'
    listing = k in ('likes', 'playlist')
    refresh = k == 'ratings' and r.get('refresh') is True
    vid = r.get('id', '') if change else ''
    try:
        if rev != revision:
            return
        if not change and r.get('revision') is not None and r.get('revision') != rev:
            return
        if not (BASE / 'google.bin').is_file():
            raise SessionUnavailable()
        if change and not (type(seq) is int and seq > 0 and type(r.get('liked')) is bool
                           and type(r.get('revision')) is int and r['revision'] == rev
                           and isinstance(vid, str) and VIDEO_ID.fullmatch(vid)):
            raise ValueError('invalid rating')
        if refresh or (listing and r.get('refresh')):
            reset_local_client()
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
        except (requests.ConnectionError, requests.Timeout, SessionUnavailable):
            if rev != revision:
                return
            # Re-open the current profile once. Retry the read, never the mutation.
            time.sleep(0.8)
            reset_local_client()
            yt = api()
            if rev != revision:
                return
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
                emit(op='ratings', revision=rev, ids=list(tracks), refresh=refresh, account=(yt.saved_profile or {}).get('account', '') if isinstance(yt.saved_profile, dict) else '')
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
            if reauth or isinstance(exc, (requests.ConnectionError, requests.Timeout)):
                reset_local_client()
            if listing and reauth:
                emit(op='error', task='ratings', revision=rev, reauth=True)
            emit(op='error', task=k, seq=seq, id=vid, revision=rev, reauth=reauth, refresh=refresh,
                 msg='Перевір вхід у Google.' if reauth else (
                     'Не вдалося оновити «Сподобалося». Перевір мережу.'
                     if isinstance(exc, (requests.ConnectionError, requests.Timeout))
                     else 'Не вдалося оновити «Сподобалося». Повтори спробу.'))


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
        uri = broadcast_url(s.get('url_resolved') or s.get('url'))
        playable = bool(uri)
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


def lyrics_cache_path(key):
    digest = hashlib.sha256(key.encode('utf-8')).hexdigest()[:24]
    return LYRICS_CACHE / f'{digest}.json'


def read_cached_lyrics(key):
    p = lyrics_cache_path(key)
    if p.is_file():
        try:
            data = json.loads(p.read_text(encoding='utf-8'))
            if isinstance(data, dict) and data.get('lyrics'):
                return data
        except Exception:
            pass
    return None


def write_cached_lyrics(key, text, credit):
    if not text or text == 'Для цієї пісні немає тексту.':
        return
    try:
        p = lyrics_cache_path(key)
        p.write_text(json.dumps({'lyrics': text, 'credit': credit}, ensure_ascii=False), encoding='utf-8')
    except OSError:
        pass


def lookup_synced(r):
    # Explicit opt-in only. No user session, video ID or playback data.
    title, artist = r.get('title', '').strip(), r.get('artist', '').strip()
    duration = float(r.get('duration') or 0)
    if not title or not artist or duration <= 0:
        return ''
    cache_key = f'lrclib:{title.casefold()}:{artist.casefold()}:{int(round(duration))}'
    cached = read_cached_lyrics(cache_key)
    if cached:
        return cached['lyrics']
    response = requests.get(
        'https://lrclib.net/api/search',
        params={'track_name': title, 'artist_name': artist},
        headers={'User-Agent': 'NkShawa Ripple/8.11.0'}, timeout=(3, 6),
        allow_redirects=False)
    response.raise_for_status()
    if 'application/json' not in response.headers.get('Content-Type', '').lower():
        raise ValueError('Unexpected LRCLIB response')
    def normalize(s):
        return ' '.join((s or '').casefold().split())
    best, margin = '', 2.0
    for entry in response.json():
        if (normalize(entry.get('trackName')) != normalize(title) or
                normalize(entry.get('artistName')) != normalize(artist)):
            continue
        delta = abs(float(entry.get('duration') or 0) - duration)
        lrc = entry.get('syncedLyrics') or ''
        if delta <= margin and len(lrc) <= 200000 and re.search(r'(?m)^\[\d+:[0-5]\d(?:\.\d+)?\].*\S', lrc):
            best, margin = lrc, delta
    if best:
        write_cached_lyrics(cache_key, best, 'LRCLIB')
    return best


def skip_ranges(video, length):
    if not re.fullmatch(r'[A-Za-z0-9_-]{11}',video) or length<=0:
        return []
    categories = ['intro','outro','music_offtopic','sponsor']
    prefix=hashlib.sha256(video.encode('ascii')).hexdigest()[:4]
    response=requests.get('https://sponsor.ajay.app/api/skipSegments/'+prefix,
                          params={'categories':json.dumps(categories,separators=(',',':'))},
                          headers={'User-Agent':'NkShawa/8.13'},timeout=(2,4),allow_redirects=False)
    if response.status_code!=200:
        return []
    ranges=[]
    for entry in response.json():
        if entry.get('videoID')!=video:
            continue
        for row in entry.get('segments',[]):
            if row.get('category') not in categories or row.get('actionType','skip')!='skip':
                continue
            try:
                a,b=map(float,row['segment'])
                recorded=float(row.get('videoDuration') or 0)
            except (ValueError,TypeError,KeyError):
                continue
            if recorded and abs(recorded-length)>max(2,length*0.01):
                continue
            if 0<=a<b<=length+0.5 and 0.25<=b-a<length*0.85:
                ranges.append([a,min(b,length)])
    merged=[]
    for a,b in sorted(ranges):
        if merged and a<=merged[-1][1]+0.05:
            merged[-1][1]=max(b,merged[-1][1])
        else:
            merged.append([a,b])
    return merged if sum(b-a for a,b in merged)<length*0.85 else []


def handle_export_fetch(vid, req_id, cancel_event, art_url=''):
    try:
        if art_url:
            try:
                if image_for(dict(thumbnails=[dict(url=art_url)])) == art_url:
                    k = key_for(art_url)
                    if not (COV / k).is_file():
                        cover(art_url)
            except Exception:
                pass
        path, _ = resolve_audio(vid, seq=None, cancel_event=cancel_event)
        emit(op='export_fetch', req=req_id, id=vid, path=str(path))
    except StreamCancelled:
        emit(op='export_fetch', req=req_id, id=vid, cancelled=True)
    except Exception as exc:
        emit(op='export_fetch', req=req_id, id=vid, error=str(exc) or 'Download failed')


def pin_offline_worker(items):
    idx = load_offline_index()
    valid = [
        it for it in (items or [])
        if isinstance(it, dict) and re.fullmatch(r'([A-Za-z0-9_-]{11}|sc_[A-Za-z0-9_-]{1,64})', str(it.get('id') or ''))
    ]
    total = len(valid)
    if total == 0:
        emit(op='offline_status', pinned=len(idx), done=0, total=0, msg='Немає онлайн-треків для збереження офлайн.')
        return
    saved = 0
    keep_running = threading.Event()
    for pos, it in enumerate(valid, 1):
        vid = str(it['id'])
        try:
            existing = next((OFFLINE / f'{vid}.{e}' for e in ('m4a', 'mp3', 'ogg', 'aac', 'wav') if (OFFLINE / f'{vid}.{e}').is_file()), None)
            if existing is None:
                src_path, dur = resolve_audio(vid, seq=None, cancel_event=keep_running)
                ext = src_path.suffix.lstrip('.').lower() or 'm4a'
                dest = OFFLINE / f'{vid}.{ext}'
                if src_path.resolve() != dest.resolve():
                    tmp = OFFLINE / f'.pin.{vid}.{ext}.tmp'
                    shutil.copy2(src_path, tmp)
                    tmp.replace(dest)
                if dur and not it.get('duration'):
                    it = dict(it, duration=dur)
            with offline_lock:
                idx = load_offline_index()
                idx[vid] = {
                    'title': str(it.get('title') or vid)[:220],
                    'artist': str(it.get('artist') or '')[:180],
                    'album': str(it.get('album') or '')[:180],
                    'artist_id': str(it.get('artist_id') or ''),
                    'source': str(it.get('source') or ('SoundCloud' if vid.startswith('sc_') else 'YouTube Music')),
                    'duration': int(it.get('duration') or 0),
                    'art': str(it.get('art') or ''),
                    'url': str(it.get('url') or ''),
                    'replay_db': float(it.get('replay_db') or 0.0),
                    'saved_at': int(time.time()),
                }
                save_offline_index(idx)
                pinned_count = len(idx)
            saved += 1
            emit(op='offline_status', pinned=pinned_count, done=pos, total=total,
                 msg=f'Збережено офлайн · {saved}/{total}')
        except Exception:
            emit(op='offline_status', pinned=len(idx), done=pos, total=total,
                 msg=f'Пропущено трек · {pos}/{total}')
    emit(op='offline_status', pinned=len(idx), done=total, total=total,
         msg=f'Офлайн готово · {saved}/{total} (всього {len(idx)})')


def perform(r):
    k = r['op']
    v = r.get('id', '')
    s = r.get('seq', 0)
    req_rev = r.get('revision')
    if req_rev is not None and req_rev != revision:
        return
    request_revision = revision
    try:
        if k == 'audio_quality':
            q = set_audio_quality(r.get('quality'))
            return emit(op='audio_quality', quality=q)
        if k == 'pin_offline':
            threading.Thread(target=pin_offline_worker, args=(r.get('items') or [],), daemon=True).start()
            return
        if k == 'unpin_offline':
            vid = str(v or '')
            if not OFFLINE_ID_RE.fullmatch(vid):
                return emit(op='offline_status', pinned=len(load_offline_index()), msg='Некоректний ID треку')
            with offline_lock:
                idx = load_offline_index()
                if vid in idx:
                    idx.pop(vid, None)
                    save_offline_index(idx)
                offline_root = OFFLINE.resolve()
                for ext in ('m4a', 'mp3', 'ogg', 'opus', 'aac', 'wav', 'webm'):
                    cand = (offline_root / f'{vid}.{ext}').resolve()
                    if offline_root in cand.parents:
                        cand.unlink(missing_ok=True)
                pinned_count = len(idx)
            return emit(op='offline_status', pinned=pinned_count, msg='Прибрано з офлайн-сховища')
        if k == 'segments':
            try:
                ranges=skip_ranges(v,float(r.get('duration') or 0))
            except Exception:
                ranges=[]
            return emit(op='segments',seq=s,ranges=ranges)
        if k == 'cover':
            u = r.get('url', '')
            if image_for(dict(thumbnails=[dict(url=u)])) == u and u and key_for(u) == v:
                images.submit(cover, u)
            return
        if k == 'stream':
            global latest_stream_seq
            with stream_locks_guard:
                if s > latest_stream_seq:
                    latest_stream_seq = s
            streams.submit(handle_stream, v, s)
            return
        if k == 'update_ytdlp':
            images.submit(maybe_update_ytdlp, True)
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
        if k in ('library', 'songs', 'history', 'uploads', 'likes') and r.get('refresh'):
            reset_local_client()
        if k == 'lyrics':
            if r.get('lookup'):
                return emit(op=k, seq=s, msg=lookup_synced(r), credit='LRCLIB')
            if not re.fullmatch(r'[A-Za-z0-9_-]{11}', v):
                raise ValueError('id')
            yt_cache_key = f'yt:{v}'
            cached = read_cached_lyrics(yt_cache_key)
            if cached:
                return emit(op=k, seq=s, msg=cached['lyrics'], credit=cached.get('credit') or 'YouTube Music')
            lid = api().get_watch_playlist(videoId=v, limit=2).get('lyrics')
            result = {}
            if lid:
                try:
                    result = api().get_lyrics(lid, timestamps=True) or {}
                except Exception:
                    result = {}
                if not result.get("lyrics"):
                    result = api().get_lyrics(lid) or {}
            lines = result.get("lyrics")
            if isinstance(lines, list):
                def cue(ms, text):
                    return f"[{ms // 60000:02d}:{ms % 60000 / 1000:06.3f}]{text}"
                stamped = []
                last_end = None
                for row in lines:
                    if not row.text or row.start_time < 0:
                        continue
                    if last_end and row.start_time - last_end >= 1500:
                        stamped.append(cue(last_end, '♪'))
                    stamped.append(cue(row.start_time, row.text))
                    last_end = getattr(row, 'end_time', None)
                    if last_end and last_end <= row.start_time:
                        last_end = None
                if last_end:
                    stamped.append(cue(last_end, '♪'))
                lines = "\n".join(stamped)
            credit = result.get("source") or "YouTube Music"
            if lines:
                write_cached_lyrics(yt_cache_key, lines, credit)
            return emit(op=k, seq=s, msg=lines or "Для цієї пісні немає тексту.",
                        credit=credit)
        if k == 'follow_artist':
            return follow_artist(r, revision)
        language = 'uk' if r.get('language') == 'uk' else 'en'
        if k in ('sp-search','am-search','sc-search'):
            import runpy
            catalog = runpy.run_path(str(Path(__file__).with_name('services.py')))
            try:
                rows = catalog['catalog_search'](k, v)
            except Exception as e:
                message = str(e) if str(e) in ('SoundCloud access token required','Connect Spotify to search') else 'Catalog unavailable'
                return emit(op='error',task=k,seq=s,msg=message)
            for row in rows:
                if row['url']:
                    row['art'] = key_for(row['url'])
            emit(op=k,seq=s,rows=rows)
            for row in rows:
                if row['url'] and not (COV / row['art']).exists():
                    images.submit(cover,row['url'])
            return
        cache_kind = ('search-creators-v1:' + language if k == 'search' else
                      'artist-profile:' + language if k == 'artist' else k)
        key = ('user' if (BASE / 'google.bin').exists() else 'public') + ':' + cache_kind + ':' + v
        rev = revision
        cache = None
        uncached = (k in ('file', 'import', 'library', 'likes', 'songs', 'history', 'uploads')
                    or (k == 'playlist' and v in ('LM', 'VLLM')))
        if not uncached and not r.get('refresh'):
            with db_lock:
                cache = db.execute('select at,data from pages where name=?', (key,)).fetchone()
        fresh = False
        if cache and time.time() - cache[0] < 720:
            rows = json.loads(cache[1])
        else:
            try:
                rows = query(k, v, language)
                fresh = True
            except Exception as exc:
                retry_private = (
                    k in ('library', 'songs', 'uploads', 'history')
                    and rev == revision
                    and not isinstance(exc, ProfileBusy)
                    and isinstance(exc, (requests.ConnectionError, requests.Timeout, SessionUnavailable))
                )
                if retry_private:
                    time.sleep(0.8)
                    reset_local_client()
                    if rev != revision:
                        return
                    rows = query(k, v, language)
                    fresh = True
                elif not cache or needs_login(exc):
                    raise
                else:
                    rows = json.loads(cache[1])
            rows = list({(t['kind'], t['id']): t for t in rows if t}.values())[:350]
        extra = {'revision': rev} if 'revision' in r else {}
        with session_lock:
            if rev != revision:
                return
            if rows and fresh and not uncached:
                with db_lock:
                    db.execute('insert or replace into pages values(?,?,?)', (key, time.time(), json.dumps(rows)))
                    db.execute(
                        'delete from pages where rowid in (select rowid from pages order by at desc limit -1 offset 60)'
                    )
                    db.commit()
            emit(op=k, seq=s, rows=rows, **extra)
        for row in rows:
            if row.get('url') and not (COV / row['art']).exists():
                images.submit(cover, row['url'])
    except Exception as error:
        messages = {
            'follow_artist': 'Не вдалося змінити підписку. Перевір вхід у Google.',
            'login': 'Не вдалося підключити Google. Перевір дані OAuth.',
            'lyrics': 'Не вдалося отримати текст.',
        }
        reauth = (
            (k in ('library', 'songs', 'history', 'uploads', 'likes', 'follow_artist')
             or (k == 'playlist' and v in ('LM', 'VLLM')))
            and request_revision == revision
            and needs_login(error)
        )
        is_offline = isinstance(error, (requests.ConnectionError, requests.Timeout))
        if reauth or (is_offline and request_revision == revision):
            reset_local_client()
        default_msg = (
            'Перевір вхід у Google.' if reauth else
            'YouTube Music не відповідає. Спробуй ще раз.' if isinstance(error, requests.Timeout) else
            'Немає з’єднання з інтернетом' if isinstance(error, requests.ConnectionError) else
            'Відновлюю вхід у YouTube Music…' if isinstance(error, ProfileBusy) else
            'Не вдалося отримати список. Перевір мережу або доступ до акаунта.'
        )
        extra = {'revision': request_revision} if 'revision' in r else {}
        emit(
            op='error',
            task=k,
            seq=s,
            msg=default_msg if (reauth or is_offline or isinstance(error, ProfileBusy)) else messages.get(k, default_msg),
            reason=type(error).__name__,
            reauth=reauth,
            **extra,
        )


if __name__ == '__main__':
    images.submit(prune)
    images.submit(maybe_update_ytdlp, False)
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
            elif req['op'] == 'export_fetch':
                with export_cancel_lock:
                    export_cancel_event = threading.Event()
                    ev = export_cancel_event
                exports.submit(
                    handle_export_fetch,
                    str(req.get('id') or ''),
                    req.get('req', 0),
                    ev,
                    str(req.get('art_url') or ''),
                )
            elif req['op'] == 'export_cancel':
                with export_cancel_lock:
                    export_cancel_event.set()
            elif req['op'] == 'login_browser':
                threading.Thread(target=login_browser, daemon=True).start()
            elif req['op'] == 'login_cancel':
                cancel_browser_login()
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
