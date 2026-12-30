"""Read-only playlist connections for the NkShawa desktop app. No audio endpoints."""
import base64
import ctypes
import hashlib
import http.server
import json
import os
from pathlib import Path
import queue
import re
import secrets
import sys
import threading
import time
from urllib.parse import urlencode, urlsplit, parse_qs, quote
import webbrowser
import requests

BASE = Path(os.environ['LOCALAPPDATA']) / 'NkShawa' / 'Native8' / 'Studio'
DOWNLOADS = BASE / 'Downloads'
SP = 'Spotify'
AM = 'Apple Music'
CALLBACK = 'http://127.0.0.1:43829/callback'
TOKEN = 'https://accounts.spotify.com/api/token'
lock = threading.RLock()
output = threading.Lock()


class Problem(Exception):
    pass


def emit(**data):
    with output:
        print(json.dumps(data, ensure_ascii=True), flush=True)


def protect(data, encrypt):
    if sys.platform.startswith('linux'):
        import linux_vault
        return linux_vault.protect(data, encrypt)
    class Blob(ctypes.Structure):
        _fields_ = [('size', ctypes.c_uint32), ('ptr', ctypes.c_void_p)]
    src = ctypes.create_string_buffer(data)
    arg = Blob(len(data), ctypes.addressof(src))
    out = Blob()
    api = ctypes.windll.crypt32
    fn = api.CryptProtectData if encrypt else api.CryptUnprotectData
    if not fn(ctypes.byref(arg), None, None, None, None, 1, ctypes.byref(out)):
        raise Problem('Sign in again')
    try:
        return ctypes.string_at(out.ptr, out.size)
    finally:
        ctypes.windll.kernel32.LocalFree(ctypes.c_void_p(out.ptr))


def vault(service):
    return BASE / ('spotify.dpapi' if service == SP else 'apple-music.dpapi')


def save(service, token):
    path = vault(service)
    path.parent.mkdir(exist_ok=True, parents=True)
    tmp = path.with_suffix('.tmp')
    tmp.write_bytes(protect(json.dumps(token).encode(), True))
    os.replace(tmp, path)


def read(service):
    with lock:
        if not vault(service).exists():
            raise Problem('Sign in again')
        return json.loads(protect(vault(service).read_bytes(), False))


def accounts():
    emit(spotify=vault(SP).exists(), apple=vault(AM).exists())


def request(url, **options):
    r = requests.request('POST' if 'data' in options else 'GET', url, timeout=(6, 18),
                         allow_redirects=False, **options)
    if r.status_code == 429:
        raise Problem('Try again later')
    if r.status_code == 403 and url == "https://api.spotify.com/v1/me/playlists":
        raise Problem("Spotify denied access. Check the app's user list.")
    if url == TOKEN and r.status_code in (400, 401):
        try:
            code = r.json().get("error")
        except (ValueError, AttributeError):
            code = None
        if code in ("invalid_client", "unauthorized_client"):
            raise Problem("Invalid developer credential")
    if r.status_code == 400 and url != TOKEN:
        raise Problem('Access denied')
    if r.status_code in (400, 401):
        raise Problem('Sign in again')
    if r.status_code in (403, 404):
        raise Problem('Access denied')
    if r.status_code != 200:
        raise Problem('Connection failed')
    return r.json()


def exchange(fields, old=None):
    obj = request(TOKEN, data=fields)
    return dict(access=obj['access_token'], refresh=obj.get('refresh_token') or (old or {})['refresh'],
                expires=time.time() + int(obj['expires_in']), client=fields['client_id'])


def b64(data):
    return base64.urlsafe_b64encode(data).rstrip(b'=').decode()


# The issuer is configured by the distributor. It never receives a Music User Token.
_issuer_lock = threading.Lock()
_issuer_cache = None


def developer_token():
    global _issuer_cache
    url = os.getenv('NKSHAWA_APPLE_TOKEN_URL', '').strip()
    if not url:
        return os.getenv('NKSHAWA_APPLE_MUSIC_TOKEN', '').strip()
    with _issuer_lock:
        if _issuer_cache and _issuer_cache[0] == url and _issuer_cache[1] > time.time() + 180:
            return _issuer_cache[2]
        try:
            parts = urlsplit(url)
            if (parts.scheme != 'https' or not parts.hostname or parts.username is not None
                    or parts.password is not None or parts.query or parts.fragment):
                raise ValueError()
            with requests.get(url, timeout=(5, 8), allow_redirects=False, stream=True) as response:
                if response.status_code != 200:
                    raise ValueError()
                raw = response.raw.read(16385, decode_content=True)
                if len(raw) > 16384:
                    raise ValueError()
                token = json.loads(raw)['token']
            if not re.fullmatch(r'[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+\.[A-Za-z0-9_-]+', token):
                raise ValueError()
            # Decode only for scheduling. Apple verifies the signature at its API.
            header, claims, _ = token.split('.')
            if json.loads(base64.urlsafe_b64decode(header + '==='))['alg'] != 'ES256':
                raise ValueError()
            exp = json.loads(base64.urlsafe_b64decode(claims + '==='))['exp']
            if type(exp) is not int or not time.time() + 180 < exp <= time.time() + 86400:
                raise ValueError()
        except (ValueError, TypeError, KeyError, OSError, requests.RequestException) as error:
            raise Problem('Service temporarily unavailable') from error
        _issuer_cache = url, exp, token
        return token


def authorize(service, key):
    is_sp = service == SP
    key = key or (os.getenv('NKSHAWA_SPOTIFY_CLIENT_ID', '').strip() if is_sp else developer_token())
    if not re.fullmatch(r'[a-zA-Z0-9]{32}' if is_sp else r'[\w-]+\.[\w-]+\.[\w-]+', key):
        raise Problem('Invalid developer credential')
    verifier = secrets.token_urlsafe(64)
    state = secrets.token_urlsafe(36)
    port = 43829 if is_sp else 43830
    host = '127.0.0.1:' + str(port)
    origin = 'http://' + host
    result = {}
    if is_sp:
        url = 'https://accounts.spotify.com/authorize?' + urlencode(dict(
            client_id=key, response_type='code', redirect_uri=CALLBACK,
            scope='playlist-read-private playlist-read-collaborative user-library-read user-follow-read', state=state,
            code_challenge=b64(hashlib.sha256(verifier.encode()).digest()), code_challenge_method='S256'))
    else:
        url = origin + '/' + state

    class Callback(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def reply(self, msg, code=200):
            data = msg.encode()
            self.send_response(code)
            self.send_header('Content-Type', 'text/html; charset=utf-8')
            self.send_header('Cache-Control', 'no-store')
            self.send_header('Content-Length', str(len(data)))
            self.send_header('Referrer-Policy', 'no-referrer')
            self.send_header('X-Frame-Options', 'DENY')
            self.end_headers()
            self.wfile.write(data)

        def do_GET(self):
            if self.headers.get('Host') != host:
                return self.reply('', 403)
            parsed = urlsplit(self.path)
            if is_sp and parsed.path == '/callback':
                params = parse_qs(parsed.query)
                if params.get('state') != [state]:
                    return self.reply('', 403)
                result['code'] = params.get('code', [''])[0]
                return self.reply('NkShawa · Return to the player.')
            if not is_sp and self.path == '/' + state:
                return self.reply(APPLE_PAGE.replace('DEVELOPER_JWT', json.dumps(key)))
            return self.reply('', 404)

        def do_POST(self):
            if is_sp or self.headers.get('Host') != host or self.headers.get('Origin') != origin or self.path != '/' + state:
                return self.reply('', 403)
            size = int(self.headers.get('Content-Length', 0))
            if not 1 <= size <= 16384:
                return self.reply('', 400)
            result['code'] = self.rfile.read(size).decode()
            return self.reply('OK')

    class LocalServer(http.server.HTTPServer):
        def get_request(self):
            sock, addr = super().get_request()
            sock.settimeout(5)
            return sock, addr

        def handle_error(self, request, client_address):
            # Never echo authorization data in logs.
            pass

    with LocalServer(('127.0.0.1', port), Callback) as server:
        server.timeout = 0.5
        deadline = time.monotonic() + 180
        if not webbrowser.open(url):
            raise Problem('Connection failed')
        while not result and time.monotonic() < deadline:
            server.handle_request()
    if not result.get('code'):
        raise Problem('Access denied')
    if is_sp:
        return exchange(dict(grant_type='authorization_code', code=result['code'], client_id=key,
                             redirect_uri=CALLBACK, code_verifier=verifier))
    return {'developer': key, 'user': result['code']}


APPLE_PAGE = """<!doctype html><meta charset=utf-8><title>NkShawa · Apple Music</title>
<style>body{background:linear-gradient(140deg,#352346,#141728);color:white;display:grid;place-content:center;height:98vh;font:18px system-ui;text-align:center}
button{font:inherit;border:0;border-radius:32px;background:#eadbff;padding:18px 32px;cursor:pointer}</style>
<h1>NkShawa</h1><button disabled>Apple Music · Sign in</button><p>Loading MusicKit…</p>
<script>
const button=document.querySelector('button'), note=document.querySelector('p');
document.addEventListener('musickitloaded',async()=>{
try{
await MusicKit.configure({developerToken:DEVELOPER_JWT,app:{name:'NkShawa',build:'9.0.0'}});
button.disabled=false;note.textContent='Import playlist names and track metadata';
button.onclick=async()=>{
button.disabled=true;
try{const token=await MusicKit.getInstance().authorize();
if(!token)throw Error();
const r=await fetch(location.pathname,{method:'POST',body:token});
if(!r.ok)throw Error();
button.disabled=true;note.textContent='Return to NkShawa';}
catch{button.disabled=false;note.textContent='Authorization incomplete. Try again.'}

};
if(MusicKit.getInstance().isAuthorized)button.click();
}catch{note.textContent='Apple Music is unavailable. Please return to NkShawa.'}
});
</script><script src="https://js-cdn.music.apple.com/musickit/v3/musickit.js"></script>"""


def page(service, path, params, token):
    if service == SP:
        if token['expires'] < time.time() + 60:
            with lock:
                stored = read(service)
                if stored['client'] != token['client']:
                    raise Problem('Sign in again')
                if stored['expires'] < time.time() + 60:
                    stored = exchange(dict(grant_type='refresh_token', refresh_token=stored['refresh'],
                                           client_id=stored['client']), stored)
                    save(service, stored)
                token.update(stored)
        headers = {'Authorization': 'Bearer ' + token['access']}
        base = 'https://api.spotify.com/v1'
    else:
        base = 'https://api.music.apple.com/v1'
        developer = developer_token() or token['developer']
        headers = {'Authorization': 'Bearer ' + developer, 'Music-User-Token': token['user']}
    return request(base + path, headers=headers, params=params)


def catalog_search(kind, term):
    term = ' '.join(term.split())[:150]
    if not term:
        return []
    rows = {}
    def add(ident, title, by, duration=0, image='', artist=False):
        if not ident or not title:
            return
        category = 'catalog-artist' if artist else 'catalog-song'
        source = {'sp-search':SP, 'am-search':AM, 'sc-search':'SoundCloud'}[kind]
        key = f'{kind}:{category}:{ident}'
        picture = urlsplit(image or '')
        host = picture.hostname or ''
        if (picture.scheme != 'https' or not host.endswith(('.mzstatic.com','.scdn.co','.sndcdn.com'))
                or picture.username or picture.password or picture.port not in (None,443)):
            image = ''
        rows[key] = dict(id=key, title=str(title)[:220], artist=str(by or source)[:180],
                         source=source, kind=category, url=image or '', duration=int(duration or 0)//1000)

    if kind == 'sp-search':
        if not vault(SP).exists():
            raise Problem('Connect Spotify to search')
        data = page(SP, '/search', dict(q=term,type='artist,track',limit=10), read(SP))
        def photo(obj):
            return ((obj.get('images') or [{}])[0] or {}).get('url')
        for a in (data.get('artists') or {}).get('items',[])[:4]:
            if a:
                add(a.get('id'),a.get('name'),'Artist',image=photo(a),artist=True)
        for t in (data.get('tracks') or {}).get('items',[]):
            if t:
                add(t.get('id'),t.get('name'),', '.join(a['name'] for a in t['artists']),
                    t.get('duration_ms'),photo(t.get('album') or {}))
    elif kind == 'am-search':
        data = request('https://itunes.apple.com/search',params=dict(
            term=term,country='UA',media='music',entity='musicArtist,song',limit=36))
        for a in data.get('results',[]):
            if a.get('wrapperType')=='artist':
                add(a.get('artistId'),a.get('artistName'),'Artist',artist=True)
        for t in data.get('results',[]):
            if t.get('kind')=='song':
                add(t.get('trackId'),t.get('trackName'),t.get('artistName'),
                    t.get('trackTimeMillis'),t.get('artworkUrl100'))
    elif kind == 'sc-search':
        import hashlib
        sc_idx_durable = BASE.parent / 'sc_index.json'
        sc_idx_path = BASE.parent / 'AudioCache' / 'sc_index.json'
        sc_idx_path.parent.mkdir(parents=True, exist_ok=True)
        sc_index = {}
        for idx_file in (sc_idx_path, sc_idx_durable):
            if idx_file.is_file():
                try:
                    data_idx = json.loads(idx_file.read_text(encoding='utf-8'))
                    if isinstance(data_idx, dict):
                        sc_index.update(data_idx)
                except Exception:
                    pass

        def add_sc_song(url_or_id, title, by, duration_ms=0, image=''):
            if not url_or_id or not title:
                return
            sc_url = str(url_or_id)
            if not sc_url.startswith('http'):
                sc_url = f'https://api.soundcloud.com/tracks/{sc_url}'
            sid = 'sc_' + hashlib.sha256(sc_url.encode('utf-8')).hexdigest()[:8]
            sc_index[sid] = sc_url
            picture = urlsplit(image or '')
            host = picture.hostname or ''
            if (picture.scheme != 'https' or not host.endswith(('.mzstatic.com','.scdn.co','.sndcdn.com'))
                    or picture.username or picture.password or picture.port not in (None,443)):
                image = ''
            rows[sid] = dict(id=sid, title=str(title)[:220], artist=str(by or 'SoundCloud')[:180],
                             source='SoundCloud', kind='song', url=image or '', duration=int(duration_ms or 0)//1000)

        token = os.getenv('NKSHAWA_SOUNDCLOUD_TOKEN','').strip()
        if token:
            def find(resource,limit):
                data=request('https://api.soundcloud.com/'+resource,headers={'Authorization':'OAuth '+token},
                             params=dict(q=term,limit=limit))
                return data if isinstance(data,list) else data.get('collection',[])
            for a in find('users',4):
                add(a.get('urn') or a.get('id'),a.get('username'),'Artist',image=a.get('avatar_url'),artist=True)
            for t in find('tracks',25):
                add_sc_song(t.get('permalink_url') or t.get('id'), t.get('title'), (t.get('user') or {}).get('username'),
                            t.get('duration'), t.get('artwork_url'))
        else:
            import yt_dlp
            with yt_dlp.YoutubeDL({'quiet':True,'no_warnings':True,'extract_flat':True,'socket_timeout':12}) as ydl:
                info = ydl.extract_info(f'scsearch25:{term}', download=False) or {}
            for e in (info.get('entries') or []):
                if not isinstance(e, dict):
                    continue
                thumbs = e.get('thumbnails') or []
                pic = e.get('thumbnail') or (thumbs[-1].get('url') if thumbs and isinstance(thumbs[-1], dict) else '')
                if pic and '-large.' in pic:
                    pic = pic.replace('-large.', '-t500x500.')
                add_sc_song(e.get('webpage_url') or e.get('url') or e.get('id'),
                            e.get('title'), e.get('uploader') or e.get('channel'),
                            int(float(e.get('duration') or 0) * 1000), pic)
        try:
            with lock:
                if len(sc_index) > 20000:
                    keys = list(sc_index.keys())[-15000:]
                    sc_index = {k: sc_index[k] for k in keys}
                encoded_idx = json.dumps(sc_index, ensure_ascii=False)
                suffix = f'.{os.getpid()}.{threading.get_ident()}.tmp'
                for target_idx in (sc_idx_durable, sc_idx_path):
                    tmp_idx = target_idx.with_name(target_idx.name + suffix)
                    tmp_idx.write_text(encoded_idx, encoding='utf-8')
                    tmp_idx.replace(target_idx)
        except OSError:
            pass
    return list(rows.values())


class Superseded(Exception):
    pass


sync_context = threading.local()


def check_section(service):
    # Cancel only background reads. Imports and user sign-in run separately.
    section = getattr(sync_context, 'section', None)
    if section is not None:
        with lock:
            if QUERIES.get(service, section) != section or not vault(service).exists():
                raise Superseded()


def pages(service, token, playlist=None):
    sp = service == SP
    if playlist:
        slug = quote(playlist, safe='')
        path = f'/playlists/{slug}/items' if sp else f'/me/library/playlists/{slug}/tracks'
    else:
        path = '/me/playlists' if sp else '/me/library/playlists'
    offset = 0
    seen_links = set()
    while True:
        check_section(service)
        doc = page(service, path, dict(offset=offset, limit=50), token)
        items = doc['items' if sp else 'data']
        if not items:
            break
        yield from items
        offset += len(items)
        link = doc.get('next')
        if not link or link in seen_links:
            break
        seen_links.add(link)


def list_library(service, token):
    out = []
    for row in pages(service, token):
        if not row or not row.get('id'):
            continue
        name = (row if service == SP else row['attributes']).get('name')
        if name:
            out.append(dict(name=name[:160], key=row['id']))
    return out


def cloud_pages(service, token, kind, album=None):
    sp = service == SP
    cursor = sp and kind == 'artists'
    if album:
        slug = quote(album, safe='')
        path = f'/albums/{slug}/tracks' if sp else f'/me/library/albums/{slug}/tracks'
    elif cursor:
        path = '/me/following'
    elif sp:
        path = '/me/' + ('tracks' if kind == 'songs' else 'albums')
    else:
        path = '/me/library/' + kind
    params = dict(type='artist', limit=50) if cursor else dict(offset=0, limit=50)
    seen = set()
    while True:
        check_section(service)
        data = page(service, path, params.copy(), token)
        doc = data['artists'] if cursor else data
        rows = doc['items' if sp else 'data']
        if not rows:
            return
        yield from rows
        if not doc.get('next'):
            return
        if cursor:
            after = (doc.get('cursors') or {}).get('after')
            if not after or after in seen:
                return
            seen.add(after)
            params['after'] = after
        else:
            link = doc['next']
            if isinstance(link, str):
                if link in seen:
                    return
                seen.add(link)
            params['offset'] += len(rows)


def collections(service, token, kind):
    result = []
    seen = set()
    for record in cloud_pages(service, token, kind):
        record = record or {}
        if service == SP and kind != 'artists':
            record = record.get('track' if kind == 'songs' else 'album') or {}
        ident = record.get('id')
        attrs = record if service == SP else record.get('attributes') or {}
        name = attrs.get('name')
        if not ident or not name or ident in seen or record.get('is_local'):
            continue
        seen.add(ident)
        entry = dict(name=name[:160], key=ident)
        if kind != 'artists':
            people = attrs.get('artists') or [{}]
            artist = people[0].get('name') if service == SP else attrs.get('artistName')
            if artist:
                entry['info'] = artist[:160]
        result.append(entry)
    return result


def track_rows(service, key):
    if key.startswith('album:'):
        yield from cloud_pages(service, read(service), 'songs', key[6:])
    elif key == 'saved:songs':
        yield from cloud_pages(service, read(service), 'songs')
    else:
        yield from pages(service, read(service), key)


def tracks(service, key):
    for row in track_rows(service, key):
        if service == SP:
            item = (row or {}) if key.startswith('album:') else ((row or {}).get('item') or (row or {}).get('track') or {})
            if item.get('type', 'track') != 'track' or item.get('is_local'):
                continue
            people = item.get('artists') or [{}]
            artist, title = people[0].get('name'), item.get('name')
        else:
            item = row.get('attributes') or {}
            artist, title = item.get('artistName'), item.get('name')
        if artist and title:
            yield title[:256], artist[:256]

LIBRARIES = {}
JOBS = {}
PENDING = queue.Queue()
BUSY = set()
serial = 0


QUERIES = {}
WORKERS = set()


def sync_section(service, section):
    if section == 0:
        refresh(service)
        return
    if not vault(service).exists():
        return
    kind = ('playlists', 'songs', 'albums', 'artists')[section]
    rows = collections(service, read(service), kind)
    with lock:
        if not vault(service).exists():
            return
        index = LIBRARIES.setdefault(service, {})
        if kind == 'albums':
            for ident in list(index):
                if ident.startswith('album:'):
                    del index[ident]
            for entry in rows:
                entry['key'] = 'album:' + entry['key']
                index[entry['key']] = entry['name']
                if entry.get('info'):
                    entry['name'] += ' · ' + entry['info']
        if kind == 'songs':
            title = 'Liked songs' if service == SP else 'Library songs'
            index.pop('saved:songs', None)
            if rows:
                index['saved:songs'] = title
            for entry in rows:
                entry['key'] = 'saved:songs'
                if entry.get('info'):
                    entry['name'] += ' — ' + entry['info']
        emit(service=service, section=section, libraries=rows, message='' if rows else 'No items')


def schedule_sync(service, section):
    # Keep only the last tab requested while a page is in flight.
    with lock:
        QUERIES[service] = section
        if service in WORKERS:
            return
        WORKERS.add(service)

    def worker():
        while True:
            with lock:
                current = QUERIES.pop(service, None)
                if current is None:
                    WORKERS.remove(service)
                    return
            try:
                sync_context.section = current
                sync_section(service, current)
            except Superseded:
                pass
            except Exception as error:
                emit(service=service, section=current,
                     message=str(error) if isinstance(error, Problem) else 'Connection failed')
            finally:
                sync_context.section = None
                emit(service=service, section=current)
    threading.Thread(target=worker, daemon=True).start()


def refresh(service, key=None, unlink=False):
    with lock:
        if service in BUSY:
            emit(message='Try again later')
            return
        BUSY.add(service)
    authorized = False
    try:
        if unlink:
            with lock:
                QUERIES.pop(service, None)
                vault(service).unlink(missing_ok=True)
                LIBRARIES.pop(service, None)
                for job in JOBS.values():
                    if job['service'] == service:
                        job['cancel'].set()
            emit(service=service, unlinked=service, libraries=[], message='Account disconnected')
            return
        if key is None and not vault(service).exists():
            emit(service=service, libraries=[])
            return
        token = authorize(service, key.strip()) if key is not None else read(service)
        # Spotify has already exchanged the code. A failed playlist fetch
        # must not force another trip through the consent page.
        if service == SP and key is not None:
            with lock:
                save(service, token)
                LIBRARIES.pop(service, None)
            authorized = True
            accounts()
        if key is not None and service == SP:
            emit(unlinked=service)
        lists = list_library(service, token)
        with lock:
            if key is not None and service != SP:
                save(service, token)
                emit(unlinked=service)
            LIBRARIES[service] = {entry['key']: entry['name'] for entry in lists}
        emit(service=service, section=0, libraries=lists, message='' if lists else 'No playlists available')
    except Superseded:
        return
    except Problem as error:
        if (key is None or authorized) and str(error) == 'Sign in again':
            with lock:
                QUERIES.pop(service, None)
                vault(service).unlink(missing_ok=True)
                LIBRARIES.pop(service, None)
            emit(service=service, libraries=[])
        if getattr(sync_context, 'section', None) is not None:
            emit(service=service, section=0, message=str(error))
        else:
            emit(message=str(error))
    except Exception:
        emit(message='Connection failed')
    finally:
        with lock:
            BUSY.discard(service)
        accounts()


def show():
    with lock:
        emit(jobs=[{k: j[k] for k in ('id', 'state', 'name', 'progress', 'info')}
                   for j in reversed(list(JOBS.values()))])


def update(job, done, total):
    with lock:
        job.update(info=f'{done} / {total}', progress=done / max(total, 1))
        show()


def stopped(job):
    if job['cancel'].is_set():
        raise Problem('Cancelled')


def artwork(job, url):
    part = urlsplit(url)
    if part.scheme != 'https' or part.hostname not in {'i.ytimg.com', 'i1.ytimg.com', 'i2.ytimg.com',
            'i3.ytimg.com', 'i4.ytimg.com', 'lh3.googleusercontent.com', 'yt3.ggpht.com',
            'yt3.googleusercontent.com'} or part.username or part.port:
        raise Problem('Access denied')
    name = hashlib.sha256(url.encode()).hexdigest()[:36]
    with requests.get(url, timeout=(5, 12), stream=True, allow_redirects=False) as r:
        ext = {'image/jpeg': 'jpg', 'image/png': 'png', 'image/webp': 'webp'}.get(
            r.headers.get('Content-Type', '').split(';')[0].lower())
        if not ext or r.status_code != 200:
            raise Problem('Access denied')
        file = DOWNLOADS / f'{name}.{ext}'
        if file.exists():
            return
        tmp = file.with_suffix('.part')
        try:
            with tmp.open('wb') as f:
                for chunk in r.iter_content(65536):
                    stopped(job)
                    if f.tell() + len(chunk) > 10 * 1024 * 1024:
                        raise Problem('Access denied')
                    f.write(chunk)
                if not f.tell():
                    raise Problem('Connection failed')
            os.replace(tmp, file)
        finally:
            tmp.unlink(missing_ok=True)


def copy_files(job):
    folder=DOWNLOADS/'Offline'
    folder.mkdir(exist_ok=True,parents=True)
    for i,name in enumerate(job['files'],1):
        stopped(job)
        source=Path(name).resolve(strict=True)
        if not source.is_file() or source.suffix.lower() not in (
                '.m4a','.flac','.ogg','.opus','.wav','.mp3','.aac'):
            raise Problem('Access denied')
        dest=folder/source.name
        if dest.exists() and dest.samefile(source):
            update(job,i,len(job['files']))
            continue
        if dest.exists():
            dest=folder/(source.stem+'-'+secrets.token_hex(4)+source.suffix)
        tmp=folder/(secrets.token_hex(12)+'.part')
        try:
            with source.open('rb') as src, tmp.open('xb') as out:
                while chunk:=src.read(1024*1024):
                    stopped(job)
                    out.write(chunk)
            stopped(job)
            tmp.rename(dest)
        finally:
            tmp.unlink(missing_ok=True)
        update(job,i,len(job['files']))


def plan_sync(lists, links):
    keys = {}
    for entry in lists:
        key = entry.get('key')
        link = links.get(key) or {}
        if key and link.get('label', '').strip() and link.get('fingerprint', '').strip():
            keys[key] = None
    return list(keys)


def queue_updates(service, links):
    global serial
    with lock:
        index = LIBRARIES.get(service, {})
        active = {j.get('key') for j in JOBS.values() if j['service'] == service
                  and j['state'] in ('Queued', 'Downloading')}
        for key in plan_sync([dict(key=k) for k in index], links):
            if key in active or key.startswith(('album:', 'saved:')):
                continue
            serial += 1
            title = index[key]
            job = dict(service=service, name=service + ' · ' + title, title=title, key=key,
                       previous=links[key]['fingerprint'], id=serial, state='Queued',
                       info='', progress=0, cancel=threading.Event())
            JOBS[serial] = job
            PENDING.put(job)


def run(job):
    stopped(job)
    DOWNLOADS.mkdir(exist_ok=True, parents=True)
    service = job['service']
    if 'files' in job:
        return copy_files(job)
    if not service:
        urls = job['urls']
        errors = 0
        for i, url in enumerate(urls, 1):
            stopped(job)
            try:
                artwork(job, url)
            except (requests.RequestException, OSError, Problem, ValueError):
                errors += 1
            update(job, i - errors, len(urls))
        stopped(job)
        if errors:
            raise Problem('Connection failed')
        return
    pairs = []
    for pair in tracks(service, job['key']):
        stopped(job)
        pairs.append(pair)
    stopped(job)
    if not pairs:
        raise Problem('No playlist entries')
    previous = job.get('previous', '')
    fingerprint = hashlib.sha256(json.dumps([job['title'], pairs], ensure_ascii=False,
                                             separators=(',', ':')).encode()).hexdigest()
    if previous == fingerprint:
        job['progress'] = 1
        return
    import runpy
    match = runpy.run_path(str(Path(__file__).with_name('studio_tools.py')))['match']
    from ytmusicapi import YTMusic
    yt = YTMusic()
    matched, cache = [], {}
    for i, pair in enumerate(pairs, 1):
        stopped(job)
        if pair not in cache:
            cache[pair] = match(yt, *pair)
        if cache[pair]:
            matched.append(cache[pair])
        update(job, i, len(pairs))
    stopped(job)
    key = job['key']
    playlist_key = '' if key.startswith(('album:', 'saved:')) else key
    if previous:
        # Only replace a previously imported playlist when all rows resolved.
        if len(matched) != len(pairs):
            raise Problem('No matching songs')
        with lock:
            stopped(job)
            emit(name=job['title'], rows=matched, service=service, total=len(pairs),
                 automatic=True, previous=previous, playlist_key=playlist_key, fingerprint=fingerprint)
        return
    document = dict(service=service, name=job['title'],
                    items=[dict(title=t, artist=a) for t, a in pairs])
    path = DOWNLOADS / f'{service}-{secrets.token_hex(6)}.json'
    tmp = path.with_suffix('.part')
    try:
        with tmp.open('x', encoding='utf-8') as f:
            json.dump(document, f, ensure_ascii=False, indent=2)
        stopped(job)
        os.replace(tmp, path)
    finally:
        tmp.unlink(missing_ok=True)
    with lock:
        job['info'] = f'{len(matched)} / {len(pairs)} · JSON'
        stopped(job)
        emit(name=job['title'], rows=matched, service=service, total=len(pairs),
             playlist_key=playlist_key, fingerprint=fingerprint)


def process():
    while True:
        job = PENDING.get()
        with lock:
            if job['state'] != 'Queued':
                continue
            job['state'] = 'Downloading'
            show()
        try:
            run(job)
            final = 'Completed'
        except Problem as error:
            final = 'Cancelled' if job['cancel'].is_set() else 'Failed'
            if final == 'Failed':
                emit(message=str(error))
        except Exception:
            final = 'Failed'
            emit(message='Connection failed')
        with lock:
            job['state'] = final
            if job.get('previous'):
                JOBS.pop(job['id'], None)
            show()


def handle(req):
    global serial
    cmd = req['cmd']
    service = req['service']
    if service not in (SP, AM):
        return
    if cmd == 'hub-sync':
        queue_updates(service, req['links'])
        return
    if cmd in ('hub-login', 'hub-unlink', 'hub-refresh'):
        accounts()
        show()
        if cmd == 'hub-refresh' and req['id'] == 2:
            return
        if cmd == 'hub-refresh':
            section = req.get('section', 0)
            if section in (0, 1, 2, 3):
                schedule_sync(service, section)
            return
        def run_account():
            try:
                refresh(service, req.get('key'), cmd == 'hub-unlink')
            finally:
                if cmd == 'hub-login':
                    emit(service=service, section=0)
                    emit(login_finished=service)
        threading.Thread(target=run_account, daemon=True).start()
        return
    with lock:
        if cmd == 'hub-clear':
            for k in list(JOBS):
                if JOBS[k]['state'] in ('Completed', 'Cancelled'):
                    del JOBS[k]
        elif cmd == 'hub-toggle':
            job = JOBS.get(req['id'])
            if job and job['state'] in ('Failed', 'Cancelled'):
                job = job.copy()
                JOBS[req['id']] = job
                job.update(state='Queued', progress=0, cancel=threading.Event(), info='')
                PENDING.put(job)
            elif job and job['state'] in ('Downloading', 'Queued'):
                job['cancel'].set()
                if job['state'] == 'Queued':
                    job['state'] = 'Cancelled'
        elif cmd in ('hub-import', 'hub-art','hub-audio'):
            serial += 1
            if cmd=='hub-audio':
                files=list(dict.fromkeys(req.get('files',[])))[:500]
                if not files:
                    emit(message='No local files in queue')
                    return
                job=dict(service='',name='Offline files',files=files)
            elif cmd == 'hub-art':
                urls = list(dict.fromkeys(x['url'] for x in req['items']))
                if not urls:
                    emit(message='No artwork in queue')
                    return
                job = dict(service='', name='YouTube Music · JPG / PNG / WebP', urls=urls)
            else:
                key = req['key']
                title = LIBRARIES.get(service, {}).get(key)
                if not title:
                    emit(message='Refresh playlists')
                    return
                job = dict(service=service, name=service + ' · ' + title, title=title, key=key)
            job.update(id=serial, state='Queued', info='', progress=0, cancel=threading.Event())
            JOBS[serial] = job
            PENDING.put(job)
        show()


if __name__ == '__main__':
    threading.Thread(target=process, daemon=True).start()
    for line in sys.stdin:
        try:
            handle(json.loads(line))
        except Exception:
            emit(message='Studio tool failed')
