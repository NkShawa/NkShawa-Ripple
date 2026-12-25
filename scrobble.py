"""Optional listening metadata delivery. No catalog requests, media URLs or account cookies."""
import os
import re
import threading
import time
from concurrent.futures import ThreadPoolExecutor

import requests

BRAINZ = 'https://api.listenbrainz.org/1/'
HEADERS = {'User-Agent': 'NkShawa-Ripple/8.1 (https://github.com/NkShawa/NkShawa-Ripple)'}
SERVICES = ('lb',)
AUTOMATIC = {'now', 'listen', 'retry', 'private', 'public', 'status'}


class ServiceError(Exception):
    def __init__(self, code):
        self.code = code


def request(method, url, **kwargs):
    # Avoid implicit credentials from .netrc or the YouTube Music session.
    with requests.Session() as client:
        client.trust_env = False
        client.headers.update(HEADERS)
        response = client.request(method, url, timeout=(3, 6), allow_redirects=False, **kwargs)
        if response.status_code in (429, 408) or response.status_code >= 500:
            raise ServiceError('offline')
        if response.status_code in (401, 403) and url.startswith(BRAINZ):
            raise ServiceError('auth')
        try:
            value = response.json()
        except ValueError:
            raise ServiceError('offline')
        if not isinstance(value, dict):
            raise ServiceError('offline')
        if not 200 <= response.status_code < 300:
            raise ServiceError('invalid')
        return value


def brainz(token, payload=None):
    headers = {'Authorization': 'Token ' + token}
    if payload is None:
        return request('GET', BRAINZ + 'validate-token', headers=headers)
    return request('POST', BRAINZ + 'submit-listens', json=payload, headers=headers)


def clean_track(raw):
    if not isinstance(raw, dict):
        return None
    fields = {k: str(raw.get(k) or '').strip()[:512] for k in ('title', 'artist', 'album')}
    if not fields['title'] or not fields['artist']:
        return None
    duration, started = raw.get('duration'), raw.get('started')
    if not isinstance(duration, int) or duration <= 30 or not isinstance(started, int) or started <= 0:
        return None
    return dict(fields, duration=duration, started=started)


def deliver(provider, account, item, now):
    if provider != 'lb':
        raise ServiceError('invalid')
    meta = {'artist_name': item['artist'], 'track_name': item['title'],
            'additional_info': {'duration_ms': item['duration'] * 1000, 'media_player': 'NkShawa'}}
    if item['album']:
        meta['release_name'] = item['album']
    payload = {'track_metadata': meta}
    if not now:
        payload['listened_at'] = item['started']
    result = brainz(account['token'], {'listen_type': 'playing_now' if now else 'single',
                                       'payload': [payload]})
    if result.get('status') != 'ok':
        raise ServiceError('rejected')


class Scrobbler:
    """One ordered worker. Persist eligible listens before transmission, never now-playing."""
    def __init__(self, storage, emit):
        self.storage, self.emit = storage, emit
        self.worker = ThreadPoolExecutor(1, thread_name_prefix='listen')
        self.private = threading.Event()
        self.unlinking = {name: threading.Event() for name in SERVICES}
        self.state = None
        self.version = 1
        self.retry_at = {}

    def submit(self, req):
        action = req.get('action')
        if action == 'private':
            self.private.set()
        elif action in ('now', 'listen') and self.private.is_set():
            return
        if action == 'lb-off':
            self.unlinking[action[:2]].set()
        self.worker.submit(self.run, req)

    def save(self):
        self.storage(self.state)

    def update(self, name, account):
        state = self.state
        old = dict(state)
        if name:
            state.pop(name, None)
            if account:
                state[name] = account
            state['queue'] = [r for r in state['queue'] if r['to'] != name]
            state['enabled'] = bool(account) or (state['enabled'] and any(s in state for s in SERVICES))
        else:
            state['enabled'] = not state['enabled'] and any(s in state for s in SERVICES)
        try:
            self.save()
        except Exception:
            self.state = old
            raise
        self.retry_at.pop(name, None)
        self.version += 1

    def run(self, req):
        action = req.get('action')
        status = ''
        try:
            if self.state is None:
                self.state = self.storage() or {'queue': [], 'enabled': False}
                # Retire old provider entries in memory, without deleting the user's profile.
                self.state = {k:v for k,v in self.state.items() if k in ('lb','queue','enabled')}
                self.state['queue'] = [r for r in self.state.get('queue', []) if r.get('to') == 'lb']
                self.state['enabled'] = bool(self.state.get('enabled') and self.state.get('lb'))
            status = self.handle(action, req) or ''
        except ServiceError as exc:
            status = {'offline': 'Service unavailable', 'approve': 'Approve access in the browser first',
                      'auth': 'Check your credentials'}.get(exc.code, 'Check your credentials')
        except requests.RequestException:
            status = 'Service unavailable'
        except Exception:
            status = 'Could not open or save the connection'
        state = self.state or {}
        self.emit(op='scrobble', generation=self.version,
                  lb=state.get('lb', {}).get('name', ''),
                  enabled=bool(state.get('enabled')), pending=len(state.get('queue', [])),
                  done=action not in AUTOMATIC, status=status)

    def handle(self, action, req):
        if action == 'private':
            self.private.set()
            return
        if action == 'public':
            self.private.clear()
            return
        if action == 'lb-settings':
            if os.name == 'nt':
                os.startfile('https://listenbrainz.org/settings/')
            else:
                import webbrowser
                webbrowser.open('https://listenbrainz.org/settings/')
            return
        if action == 'lb-connect':
            token = req.get('secret', '')
            if not re.fullmatch(r'[a-zA-Z0-9_-]{16,160}', token):
                return 'Check your credentials'
            res = brainz(token)
            if res.get('valid') is not True or not res.get('user_name'):
                return 'Check your credentials'
            self.update('lb', dict(token=token, name=res['user_name']))
            self.unlinking['lb'].clear()
            return 'Connected · starts with the next song'
        if action == 'lb-off':
            self.update(action[:2], None)
            self.unlinking[action[:2]].clear()
            return 'Disconnected'
        if action == 'toggle':
            self.update(None, None)
            return 'Enabled' if self.state['enabled'] else 'Off'
        if self.private.is_set() or not self.state['enabled']:
            return
        if action in ('retry', 'status'):
            return self.flush() if self.state['queue'] else ''
        if action not in ('now', 'listen') or req.get('generation') != self.version:
            return
        item = clean_track(req.get('track'))
        if not item:
            return
        if action == 'now':
            # No stale Now Playing updates after reconnecting.
            if time.time() - item['started'] < 45:
                for name in SERVICES:
                    if (name in self.state and not self.private.is_set() and not self.unlinking[name].is_set()
                            and self.retry_at.get(name, 0) <= time.monotonic()):
                        try:
                            deliver(name, self.state[name], item, True)
                        except (ServiceError, requests.RequestException):
                            pass
            return
        queue = self.state['queue']
        for name in SERVICES:
            entry = dict(to=name, item=item)
            if name in self.state and entry not in queue:
                queue.append(entry)
        del queue[:-500]
        self.save()
        return self.flush()

    def flush(self):
        queue = self.state['queue']
        problem = ''
        for name in SERVICES:
            if name not in self.state or self.retry_at.get(name, 0) > time.monotonic():
                continue
            for entry in [r for r in queue if r['to'] == name][:8]:
                if self.private.is_set() or self.unlinking[name].is_set():
                    return
                try:
                    deliver(name, self.state[name], entry['item'], False)
                except (ServiceError, requests.RequestException) as exc:
                    code = getattr(exc, 'code', 'offline')
                    if code == 'auth':
                        self.retry_at[name] = time.monotonic() + 3600
                        problem = 'Reconnect the service'
                        break
                    if code == 'offline':
                        self.retry_at[name] = time.monotonic() + 60
                        break
                    problem = 'Service rejected a listen'
                queue.remove(entry)
                self.save()
        return problem or ('Waiting to sync' if queue else 'Synced')
