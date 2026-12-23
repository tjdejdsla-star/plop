"""Google desktop OAuth and restricted Workspace requests for the local plop server."""
import base64
import hashlib
import hmac
import http.client
import http.server
import json
import re
import secrets
import sys
import threading
import time
import urllib.error
import urllib.parse as url
import urllib.request

import keybox
import connectors, localweb

AUTH = 'https://accounts.google.com/o/oauth2/v2/auth'
TOKEN = 'https://oauth2.googleapis.com/token'
REVOKE = 'https://oauth2.googleapis.com/revoke'
PROFILE = 'https://www.googleapis.com/oauth2/v2/userinfo'
MAIL = 'https://gmail.googleapis.com/gmail/v1/users/me/messages/send'
DRIVE = 'https://www.googleapis.com/upload/drive/v3/files'
SCOPE = {'mail': 'https://www.googleapis.com/auth/gmail.send',
         'drive': 'https://www.googleapis.com/auth/drive.file'}
EMAIL = 'https://www.googleapis.com/auth/userinfo.email'
KEY = 'plop.direct.google.v1'      # one account (before multi-account); moved into KEY2 on first read
KEY2 = 'plop.direct.google.v2'     # {'version': 2, 'default': uid, 'accounts': [record, ...]}
CLIENT = 'plop.direct.desktop.v1'
TIMEOUT = 300
MAX_ACCOUNTS = 8
UNSAFE = re.compile(r'[\x00-\x1f\x7f-\x9f\u200b-\u200f\u2028-\u202e\u2066-\u2069]')
_lock = threading.RLock()
_pending = None
_notice = ''
_last = None                       # newest sign-in attempt: {'id', 'state', 'message'}; id is unrelated to OAuth state
_stale = set()                     # grants Google refused to refresh (memory only)
_access = {}                       # grant -> (expires, token)
_services = frozenset()


class Problem(ValueError):
    """Display-safe message. Do not include responses, request parameters or tokens. kind is for the log."""
    def __init__(self, message, kind='problem'):
        super().__init__(message)
        self.kind = kind


class Ambiguous(Problem):
    pass


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def _request(endpoint, data=None, bearer=None, content_type='application/x-www-form-urlencoded', writing=False):
    headers = {'Accept': 'application/json'}
    if data is not None:
        headers['Content-Type'] = content_type
    if bearer:
        headers['Authorization'] = 'Bearer ' + bearer
    try:
        # Never forward credentials to a redirect or a process-level proxy.
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect)
        req = urllib.request.Request(endpoint, data=data, headers=headers)
        with opener.open(req, timeout=35) as response:
            raw = response.read(1024 * 1024 + 1)
        if endpoint == REVOKE:
            return {}
        result = json.loads(raw)
        if not isinstance(result, dict):
            raise ValueError()
        return result
    except urllib.error.HTTPError as exc:
        code = exc.code
        if code == 400 and endpoint == REVOKE:
            try:
                if json.loads(exc.read(4096)).get('error') == 'invalid_token':
                    return {}  # Already revoked in Google Account settings.
            except (OSError, ValueError, AttributeError, http.client.HTTPException):
                pass
            finally:
                exc.close()
        kind = _error_kind(exc) if endpoint == TOKEN else ''
        exc.close()
        if code in (400, 401) and endpoint == TOKEN:
            raise Problem('Google 인증이 만료됐거나 앱 정보가 달라요. Mac에서 다시 연결하세요.', kind) from None
        if code == 403:
            raise Problem('Google이 요청을 거절했어요. API 사용 설정과 계정의 권한을 확인하세요.') from None
        if code == 401:
            raise Problem('Mac에서 Google 계정을 다시 연결하세요.') from None
        if code == 404:
            raise Problem('선택한 폴더를 찾을 수 없거나 plop 에 접근 권한이 없어요.') from None
        if code == 429:
            raise Problem('Google 사용 한도에 도달했어요. 잠시 후 확인하세요.') from None
        if not writing or 400 <= code < 500 and code != 408:
            raise Problem('Google이 요청을 처리하지 못했어요. HTTP %d' % code) from None
    except (OSError, ValueError, http.client.HTTPException):
        if not writing:
            raise Problem('Google 연결을 확인해 주세요. 인증을 완료하지 못했어요.') from None
    raise Ambiguous('전송 결과가 불확실해요. 같은 요청을 반복하지 말고 Google에서 확인해 주세요.')


def _error_kind(exc):
    """Only the OAuth error code (invalid_grant, invalid_client...), never the description."""
    try:
        kind = json.loads(exc.read(4096)).get('error')
    except (OSError, ValueError, AttributeError, http.client.HTTPException):
        kind = None
    return _code(kind) or 'http_%d' % exc.code


def _code(value):
    return value if isinstance(value, str) and re.fullmatch(r'[a-z_]{1,40}', value) else ''


def _log(what, kind='', email=''):
    sys.stderr.write('[plop] google %s%s%s\n' % (what, ' ' + kind if kind else '', ' %s***' % email[:2] if email else ''))


def _form(d):
    return url.urlencode(d).encode('ascii')


def _b64(data):
    return base64.urlsafe_b64encode(data).decode('ascii').rstrip('=')


def _record(saved):
    if (not isinstance(saved, dict) or not all(isinstance(saved.get(k), str) and saved[k]
            for k in ('id', 'secret', 'refresh', 'email', 'uid', 'grant')) or
            not isinstance(saved.get('services'), list) or not set(saved['services']) <= set(SCOPE)):
        raise ValueError()
    saved['label'] = _label(saved.get('label'))
    return saved


def _label(value):
    value = value.strip() if isinstance(value, str) else ''
    if len(value) > 20 or UNSAFE.search(value):
        raise ValueError()
    return value


def _book():
    """All connected accounts. Moves a one-account (v1) record into the list on first read."""
    try:
        raw = keybox._store_get(KEY2)
        if raw:
            book = json.loads(raw)
            if book.get('version') != 2 or not isinstance(book.get('accounts'), list):
                raise ValueError()
            book['accounts'] = [_record(a) for a in book['accounts']]
            if book.get('default') not in [a['uid'] for a in book['accounts']]:
                book['default'] = book['accounts'][0]['uid'] if book['accounts'] else ''
            return book
        raw = keybox._store_get(KEY)
        if not raw:
            return {'version': 2, 'default': '', 'accounts': []}
        old = json.loads(raw)
        if old.get('version') != 1:
            raise ValueError()
        old = _record({k: v for k, v in old.items() if k != 'version'})
        book = {'version': 2, 'default': old['uid'], 'accounts': [old]}
        _save(book)
        keybox._store_del(KEY)
        return book
    except keybox.KeyboxError:
        raise Problem('plop 이 Mac 키체인에 접근할 수 없어요. 로그인 상태와 서명된 도우미를 확인하세요.') from None
    except (ValueError, AttributeError, TypeError, KeyError, IndexError):
        raise Problem('저장된 Google 연결 정보를 확인할 수 없어요. 다시 연결하세요.') from None


def _save(book):
    global _services
    raw = json.dumps(book, separators=(',', ':'))
    if len(raw.encode()) > keybox.MAX_LEN:
        raise Problem('연결 정보가 키체인 한도를 넘었어요. 쓰지 않는 계정을 먼저 해제하세요.')
    if book['accounts']:
        keybox._store_put(KEY2, raw)
    else:
        keybox._store_del(KEY2)
    _services = frozenset(k for a in book['accounts'] for k in a['services'])


def _find(book, who):
    """who: uid, email or label (case-insensitive). None if nothing matches."""
    w = who.strip().lower() if isinstance(who, str) else ''
    if not w:
        return None
    hit = [a for a in book['accounts'] if w in (a['uid'], a['email'].lower(), a['label'].lower())]
    return hit[0] if len(hit) == 1 else None


def _brief(a):
    return (a['label'] + ' ' if a['label'] else '') + a['email']


def _desktop(doc):
    installed = doc.get('installed') if isinstance(doc, dict) else None
    if not isinstance(installed, dict):
        raise Problem('Google Cloud에서 데스크톱 앱 유형의 OAuth JSON을 선택하세요.')
    client, secret = installed.get('client_id'), installed.get('client_secret')
    if not (isinstance(client, str) and re.fullmatch(r'[a-zA-Z0-9_-]{6,160}\.apps\.googleusercontent\.com', client)
            and isinstance(secret, str) and re.fullmatch(r'[\x21-\x7e]{6,256}', secret)):
        raise Problem('데스크톱 앱의 클라이언트 ID 또는 비밀번호가 올바르지 않아요.')
    # Do not trust auth_uri, token_uri or redirect_uris supplied in a file.
    return client, secret


def _registered():
    try:
        raw = keybox._store_get(CLIENT)
        return _desktop(json.loads(raw)) if raw else None
    except (keybox.KeyboxError, ValueError):
        raise Problem('Mac 키체인의 데스크톱 앱 등록 정보를 확인할 수 없어요.') from None


def register(doc):
    global _notice
    client, secret = _desktop(doc)
    with _lock:
        if _pending or _book()['accounts'] or _registered():
            raise Problem('진행 중인 연결이나 기존 등록을 먼저 확인해 주세요.')
        try:
            # Persist only the two validated fields, never endpoints from an input file.
            keybox._store_put(CLIENT, json.dumps({'installed': {'client_id':client, 'client_secret':secret}}))
        except keybox.KeyboxError:
            raise Problem('데스크톱 앱을 Mac 키체인에 등록하지 못했어요.') from None
        if _registered() != (client, secret):
            raise Problem('데스크톱 앱 등록을 확인하지 못했어요.')
        _notice = '이 Mac에 등록했어요. 사용할 기능을 선택하고 Google을 연결하세요.'


def forget():
    global _notice
    with _lock:
        if _pending or _book()['accounts']:
            raise Problem('Google 계정 연결을 먼저 모두 해제하세요.')
        try:
            keybox._store_del(CLIENT)
        except keybox.KeyboxError:
            raise Problem('이 Mac에서 앱 등록을 지우지 못했어요.') from None
        _notice = '이 Mac에서 데스크톱 앱 등록을 지웠어요.'


def status():
    global _services
    with _lock:
        book = _book()
        _services = frozenset(k for a in book['accounts'] for k in a['services'])
        first = next((a for a in book['accounts'] if a['uid'] == book['default']), None)
        return {'connected': bool(first), 'registered': bool(_registered()), 'email': first['email'] if first else '',
                'services': sorted(_services),
                'accounts': [{'uid': a['uid'], 'email': a['email'], 'label': a['label'], 'services': a['services'],
                              'default': a['uid'] == book['default'], 'stale': a['grant'] in _stale} for a in book['accounts']],
                'pending': bool(_pending), 'message': _notice, 'last': dict(_last) if _last else None}


def accounts_line(kind):
    """One line for the AI: which accounts it may name in `account`. Empty with fewer than two."""
    try:
        with _lock:
            book = _book()
    except Problem:
        return ''
    rows = [a for a in book['accounts'] if kind in a['services']]
    if len(rows) < 2:
        return ''
    return ('연결된 Google 계정: ' + ', '.join(_brief(a) + (' (기본)' if a['uid'] == book['default'] else '') for a in rows) +
            '. 사용자가 계정을 말했으면 account 에 그 별칭이나 주소를 넣고, 말하지 않았으면 account 를 빼서 기본 계정을 쓴다.')


def paused(kind):
    return kind in connectors._load()['off']


def ready(kind, act):
    return (kind, act) in (('mail', 'out'), ('drive', 'upload')) and kind in _services


def identity(service, who=None):
    with _lock:
        book = _book()
        rows = [a for a in book['accounts'] if service in a['services']]
        if not rows:
            raise Problem('Mac의 plop 설정에서 해당 Google 서비스를 연결해 주세요.')
        if who not in (None, ''):
            g = _find(book, who)
            if not g or g not in rows:
                raise Problem('그 Google 계정이 없거나 이 기능을 켜지 않았어요. 연결된 계정: ' + ', '.join(_brief(a) for a in rows))
        else:
            g = next((a for a in rows if a['uid'] == book['default']), rows[0] if len(rows) == 1 else None)
            if not g:
                raise Problem('어느 Google 계정으로 할지 정해 주세요: ' + ', '.join(_brief(a) for a in rows))
        return g['grant'], g['email']


def _valid_token(result):
    token = result.get('access_token')
    if not isinstance(token, str) or not re.fullmatch(r'[\x21-\x7e]{8,4096}', token):
        raise Problem('Google 인증 결과가 유효하지 않아요.')
    return token


PARTIAL = {'mail': 'Drive는 허용하지 않아 메일만 연결했어요.', 'drive': '메일은 허용하지 않아 Drive만 연결했어요.'}


def _finish(flow, code):
    """Save the account. Returns (state, message, email)."""
    global _access, _services
    reply = _request(TOKEN, _form({'client_id': flow['id'], 'client_secret': flow['secret'],
                    'code_verifier': flow['verifier'], 'code': code, 'redirect_uri': flow['redirect'],
                    'grant_type': 'authorization_code'}))
    access = _valid_token(reply)
    scopes = set(str(reply.get('scope', '')).split())
    # Google's consent screen has one checkbox per service. Keep what was really allowed.
    allowed = [k for k in flow['services'] if SCOPE[k] in scopes]
    if not allowed:
        asked = '·'.join(n for k, n in (('mail', 'Gmail'), ('drive', 'Drive')) if k in flow['services'])
        raise Problem('Google 화면에서 %s 항목에 체크해 주세요.' % asked, 'no_scope')
    refresh = reply.get('refresh_token')
    if not isinstance(refresh, str) or not refresh:
        raise Problem('지속 연결에 필요한 동의를 받지 못했어요. 다시 연결하세요.')
    who = _request(PROFILE, bearer=access)
    if not (who.get('verified_email') is True and who.get('id') and isinstance(who.get('email'), str)
            and re.fullmatch(r'[^@\s]+@[^@\s]+', who['email'])):
        raise Problem('Google 계정의 확인된 이메일을 받지 못했어요.')
    record = dict(id=flow['id'], secret=flow['secret'], email=who['email'], uid=str(who['id']),
                  refresh=refresh, services=allowed, grant=secrets.token_hex(16), label=flow['label'])
    with _lock:
        if _pending is not flow or time.monotonic() >= flow['deadline']:
            raise Problem('연결 시간이 지났어요. 다시 시도해 주세요.', 'expired')
        book = _book()
        old = next((a for a in book['accounts'] if a['uid'] == record['uid']), None)
        if old:  # Same Google account again: new grant and services, keep its place and label.
            record['label'] = record['label'] or old['label']
            book['accounts'][book['accounts'].index(old)] = record
            _access.pop(old['grant'], None)
        elif len(book['accounts']) >= MAX_ACCOUNTS:
            raise Problem('Google 계정은 %d개까지 연결할 수 있어요.' % MAX_ACCOUNTS)
        else:
            book['accounts'].append(record)
        book['default'] = book['default'] or record['uid']
        try:
            _save(book)
        except keybox.KeyboxError:
            raise Problem('Mac 키체인에 연결 정보를 저장하지 못했어요.') from None
        relinked = bool(old and old['grant'] in _stale)
        if old:
            _stale.discard(old['grant'])
    if len(allowed) < len(flow['services']):
        return 'partial', PARTIAL[allowed[0]], record['email']
    if relinked:
        return 'done', 'Google 계정을 다시 연결했어요.', record['email']
    if old:
        return 'again', "이미 연결된 계정이라 새로 고쳤어요. 다른 계정을 더하려면 Google 화면에서 '다른 계정 사용'을 고르세요.", record['email']
    return 'done', 'Google 계정을 연결했어요.', record['email']


def _same_state(flow, value):
    return isinstance(value, str) and value.isascii() and hmac.compare_digest(value, flow['state'])


class Callback(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _reply(self, code, msg):
        page = ('<!doctype html><html lang="ko"><meta charset="utf-8"><title>plop</title>'
                '<h2>plop</h2><p>' + msg + '</p><p>창을 닫고 plop 으로 돌아가세요.</p></html>').encode()
        self.send_response(code)
        self.send_header('Content-Type', 'text/html; charset=utf-8')
        self.send_header('Cache-Control', 'no-store')
        self.send_header('Referrer-Policy', 'no-referrer')
        self.send_header('Content-Security-Policy', "default-src 'none'; frame-ancestors 'none'")
        self.send_header('Content-Length', str(len(page)))
        self.end_headers()
        self.wfile.write(page)

    def do_GET(self):
        flow = self.server.flow
        u = url.urlsplit(self.path)
        q = url.parse_qs(u.query, keep_blank_values=True)
        if (self.client_address[0] != '127.0.0.1' or self.headers.get('Host') != url.urlsplit(flow['redirect']).netloc
                or u.path != '/' or u.netloc or len(q.get('state', [])) != 1 or not _same_state(flow, q['state'][0])):
            return self._reply(400, '일치하는 요청이 없어요.')
        with _lock:
            if _pending is not flow or flow['used'] or time.monotonic() >= flow['deadline']:
                return self._reply(410, '이 연결 요청은 끝났어요.')
            flow['used'] = True
        kind = email = ''
        try:
            if q.get('error') == ['access_denied']:
                raise Problem('Google 연결을 취소했어요.', 'cancelled')
            if 'error' in q or len(q.get('code', [])) != 1 or not q['code'][0]:
                raise Problem('Google에서 연결을 마치지 못했어요. 다시 시도해 주세요.', _code(q.get('error', [''])[0]) or 'no_code')
            state, msg, email = _finish(flow, q['code'][0])
            code = 200
        except Problem as exc:
            kind, msg, code = exc.kind, str(exc), 400
            state = kind if kind in ('cancelled', 'expired') else 'failed'
        except Exception as exc:
            kind, msg, code, state = type(exc).__name__, 'Google 연결을 완료하지 못했어요.', 500, 'failed'
        _close(flow, state, msg, kind, email)
        self._reply(code, msg)


class Loopback(localweb.Local):
    def get_request(self):
        sock, addr = super().get_request()
        sock.settimeout(3)
        return sock, addr

    def handle_error(self, request, address):
        pass


def _close(flow, state, msg, kind='', email=''):
    global _pending, _notice, _last
    with _lock:
        if _pending is flow:
            _pending, _notice = None, msg
            _last = {'id': flow['n'], 'state': state, 'message': msg}
            _log(state, kind if kind != state else '', email)
        flow['closed'].set()


def _listen(server):
    f = server.flow
    try:
        with server:
            while not f['closed'].is_set() and time.monotonic() < f['deadline']:
                server.handle_request()
    finally:
        _close(f, 'expired', '연결 시간이 지났어요. 다시 시도해 주세요.')


def begin(doc, services, label=None):
    """Start a browser sign-in. An unfinished one is replaced, so closing the browser never blocks a retry."""
    global _pending, _notice, _last
    if not isinstance(services, list) or not services or not all(isinstance(k, str) and k in SCOPE for k in services):
        raise Problem('연결할 서비스를 골라 주세요.')
    try:
        label = _label(label)
    except ValueError:
        raise Problem('별칭은 20자 안으로 적어 주세요.') from None
    with _lock:
        accounts = _book()['accounts']
        old = accounts[0] if accounts else None
        registered = _registered()
        if doc is None and (old or registered):
            client, secret = registered or (old['id'], old['secret'])
        else:
            client, secret = _desktop(doc)
        if registered and registered != (client, secret):
            raise Problem('등록한 데스크톱 앱이 달라요. 먼저 이 Mac의 등록을 확인하세요.')
        if old and client != old['id']:
            raise Problem('다른 앱으로 바꾸려면 기존 연결을 먼저 모두 해제하세요.')
        chosen = sorted(set(services))
        server = Loopback(('127.0.0.1', 0), Callback)
        server.timeout = .5
        cancel()
        flow = {'n': secrets.token_hex(8), 'state': secrets.token_urlsafe(32), 'verifier': secrets.token_urlsafe(64),
                'deadline': time.monotonic() + TIMEOUT, 'id': client, 'secret': secret,
                'redirect': 'http://127.0.0.1:%d/' % server.server_port,
                'services': chosen, 'label': label, 'used': False, 'closed': threading.Event()}
        _pending = server.flow = flow
        _notice = '브라우저에서 Google 로그인을 마쳐 주세요.'
        _last = {'id': flow['n'], 'state': 'waiting', 'message': _notice}
        threading.Thread(target=_listen, args=(server,), daemon=True, name='plop-google-consent').start()
        return {'id': flow['n'], 'url': AUTH + '?' + url.urlencode(dict(client_id=client, redirect_uri=flow['redirect'],
            response_type='code', access_type='offline', prompt='consent select_account',
            scope=' '.join([EMAIL] + [SCOPE[k] for k in chosen]), state=flow['state'],
            code_challenge=_b64(hashlib.sha256(flow['verifier'].encode()).digest()), code_challenge_method='S256'))}


def cancel():
    with _lock:
        if _pending:
            _close(_pending, 'cancelled', 'Google 연결을 취소했어요.')


def _one(book, uid):
    if uid in (None, '') and len(book['accounts']) == 1:
        return book['accounts'][0]
    g = next((a for a in book['accounts'] if a['uid'] == uid), None)
    if not g:
        raise Problem('해당 Google 계정을 찾을 수 없어요. 화면을 다시 확인하세요.')
    return g


def disconnect(uid=None):
    global _notice
    with _lock:
        cancel()
        book = _book()
        if not book['accounts']:
            _notice = 'Google 연결을 해제했어요.'
            return
        g = _one(book, uid)
        _request(REVOKE, _form({'token': g['refresh']}))
        book['accounts'].remove(g)
        if book['default'] == g['uid']:
            book['default'] = book['accounts'][0]['uid'] if book['accounts'] else ''
        try:
            _save(book)
        except keybox.KeyboxError:
            raise Problem('Google에서 해제했지만 Mac에서 연결 정보를 지우지 못했어요.') from None
        _access.pop(g['grant'], None)
        _notice = '%s 연결을 해제했어요.' % g['email']


def set_default(uid):
    global _notice
    with _lock:
        book = _book()
        book['default'] = _one(book, uid)['uid']
        try:
            _save(book)
        except keybox.KeyboxError:
            raise Problem('Mac 키체인에 저장하지 못했어요.') from None
        _notice = ''


def rename(uid, label):
    global _notice
    try:
        label = _label(label)
    except ValueError:
        raise Problem('별칭은 20자 안으로 적어 주세요.') from None
    with _lock:
        book = _book()
        _one(book, uid)['label'] = label
        try:
            _save(book)
        except keybox.KeyboxError:
            raise Problem('Mac 키체인에 저장하지 못했어요.') from None
        _notice = ''


def _access_for(service, grant):
    g = next((a for a in _book()['accounts'] if a['grant'] == grant), None)
    if not g or service not in g['services']:
        raise Problem('승인할 때와 Google 연결이 달라졌어요.')
    hit = _access.get(grant)
    if hit and hit[0] > time.monotonic():
        return hit[1]
    try:
        result = _request(TOKEN, _form(dict(client_id=g['id'], client_secret=g['secret'],
                                          refresh_token=g['refresh'], grant_type='refresh_token')))
    except Problem as exc:
        if exc.kind == 'invalid_grant' and grant not in _stale:
            _stale.add(grant)
            _log('stale', exc.kind, g['email'])
        raise
    _stale.discard(grant)
    token = _valid_token(result)
    if 'scope' in result and SCOPE[service] not in result['scope'].split():
        raise Problem('필요한 Google 접근 권한이 없어요.')
    _access[grant] = (time.monotonic() + max(0, min(int(result.get('expires_in', 0)), 3600) - 90), token)
    return token


def transmit(service, grant, data, content_type, check):
    # Lock account selection until the write returns. Never retry a write, including on 401.
    with _lock:
        token = _access_for(service, grant)
        endpoint = MAIL if service == 'mail' else DRIVE + '?uploadType=multipart&fields=id,name,size,md5Checksum'
        check()
        return _request(endpoint, data, token, content_type, writing=True)
