"""Google desktop OAuth and restricted Workspace requests for the local plop server."""
import base64
import hashlib
import hmac
import http.client
import http.server
import json
import re
import secrets
import threading
import time
import urllib.error
import urllib.parse as url
import urllib.request

import keybox

AUTH = 'https://accounts.google.com/o/oauth2/v2/auth'
TOKEN = 'https://oauth2.googleapis.com/token'
REVOKE = 'https://oauth2.googleapis.com/revoke'
PROFILE = 'https://www.googleapis.com/oauth2/v2/userinfo'
MAIL = 'https://gmail.googleapis.com/gmail/v1/users/me/messages/send'
DRIVE = 'https://www.googleapis.com/upload/drive/v3/files'
SCOPE = {'mail': 'https://www.googleapis.com/auth/gmail.send',
         'drive': 'https://www.googleapis.com/auth/drive.file'}
EMAIL = 'https://www.googleapis.com/auth/userinfo.email'
KEY = 'plop.direct.google.v1'
CLIENT = 'plop.direct.desktop.v1'
TIMEOUT = 300
_lock = threading.RLock()
_pending = None
_notice = ''
_access = None
_services = frozenset()


class Problem(ValueError):
    """Display-safe message. Do not include responses, request parameters or tokens."""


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
        exc.close()
        if code in (400, 401) and endpoint == TOKEN:
            raise Problem('Google 인증이 만료됐거나 앱 정보가 달라요. Mac에서 다시 연결하세요.') from None
        if code == 403:
            raise Problem('Google이 요청을 거절했어요. API 사용 설정과 계정의 권한을 확인하세요.') from None
        if code == 401:
            raise Problem('Mac에서 Google 계정을 다시 연결하세요.') from None
        if code == 404:
            raise Problem('선택한 폴더를 찾을 수 없거나 플롭에 접근 권한이 없어요.') from None
        if code == 429:
            raise Problem('Google 사용 한도에 도달했어요. 잠시 후 확인하세요.') from None
        if not writing or 400 <= code < 500 and code != 408:
            raise Problem('Google이 요청을 처리하지 못했어요. HTTP %d' % code) from None
    except (OSError, ValueError, http.client.HTTPException):
        if not writing:
            raise Problem('Google 연결을 확인해 주세요. 인증을 완료하지 못했어요.') from None
    raise Ambiguous('전송 결과가 불확실해요. 같은 요청을 반복하지 말고 Google에서 확인해 주세요.')


def _form(d):
    return url.urlencode(d).encode('ascii')


def _b64(data):
    return base64.urlsafe_b64encode(data).decode('ascii').rstrip('=')


def _load():
    try:
        raw = keybox._store_get(KEY)
        if not raw:
            return None
        saved = json.loads(raw)
        if (saved.get('version') != 1 or not all(isinstance(saved.get(k), str) and saved[k]
                for k in ('id', 'secret', 'refresh', 'email', 'uid', 'grant')) or
                not isinstance(saved.get('services'), list) or not set(saved['services']) <= set(SCOPE)):
            raise ValueError()
        return saved
    except keybox.KeyboxError:
        raise Problem('플롭 서버에서 Mac 키체인에 접근할 수 없어요. 로그인 상태와 서명된 도우미를 확인하세요.') from None
    except (ValueError, AttributeError, TypeError):
        raise Problem('저장된 Google 연결 정보를 확인할 수 없어요. 다시 연결하세요.') from None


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
        if _pending or _load() or _registered():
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
        if _pending or _load():
            raise Problem('Google 계정 연결을 먼저 종료하세요.')
        try:
            keybox._store_del(CLIENT)
        except keybox.KeyboxError:
            raise Problem('이 Mac에서 앱 등록을 지우지 못했어요.') from None
        _notice = '이 Mac에서 데스크톱 앱 등록을 지웠어요.'


def status():
    global _services
    with _lock:
        g = _load()
        _services = frozenset(g['services']) if g else frozenset()
        return {'connected': bool(g), 'registered': bool(_registered()), 'email': g['email'] if g else '',
                'services': list(g['services']) if g else [],
                'pending': bool(_pending), 'message': _notice}


def paused(kind):
    import connectors
    return kind in connectors._load()['off']


def ready(kind, act):
    return (kind, act) in (('mail', 'out'), ('drive', 'upload')) and kind in _services


def identity(service):
    with _lock:
        g = _load()
        if not g or service not in g['services']:
            raise Problem('Mac의 플롭 설정에서 해당 Google 서비스를 연결해 주세요.')
        return g['grant'], g['email']


def _valid_token(result):
    token = result.get('access_token')
    if not isinstance(token, str) or not re.fullmatch(r'[\x21-\x7e]{8,4096}', token):
        raise Problem('Google 인증 결과가 유효하지 않아요.')
    return token


def _finish(flow, code):
    global _access, _services
    reply = _request(TOKEN, _form({'client_id': flow['id'], 'client_secret': flow['secret'],
                    'code_verifier': flow['verifier'], 'code': code, 'redirect_uri': flow['redirect'],
                    'grant_type': 'authorization_code'}))
    access = _valid_token(reply)
    scopes = set(str(reply.get('scope', '')).split())
    if not all(SCOPE[k] in scopes for k in flow['services']):
        raise Problem('선택한 서비스 일부가 허용되지 않았어요. 필요한 서비스만 골라 다시 연결하세요.')
    refresh = reply.get('refresh_token')
    if not isinstance(refresh, str) or not refresh:
        raise Problem('지속 연결에 필요한 동의를 받지 못했어요. 다시 연결하세요.')
    who = _request(PROFILE, bearer=access)
    if not (who.get('verified_email') is True and who.get('id') and isinstance(who.get('email'), str)
            and re.fullmatch(r'[^@\s]+@[^@\s]+', who['email'])):
        raise Problem('Google 계정의 확인된 이메일을 받지 못했어요.')
    record = dict(version=1, id=flow['id'], secret=flow['secret'], email=who['email'], uid=str(who['id']),
                  refresh=refresh, services=flow['services'], grant=secrets.token_hex(16))
    raw = json.dumps(record, separators=(',', ':'))
    with _lock:
        if _pending is not flow or time.monotonic() >= flow['deadline']:
            raise Problem('이 연결 요청은 끝났어요.')
        if len(raw.encode()) > keybox.MAX_LEN:
            raise Problem('연결 정보가 키체인 한도를 넘었어요.')
        try:
            keybox._store_put(KEY, raw)
        except keybox.KeyboxError:
            raise Problem('Mac 키체인에 연결 정보를 저장하지 못했어요.') from None
        _access = None
        _services = frozenset(record['services'])


def _same_state(flow, value):
    return isinstance(value, str) and value.isascii() and hmac.compare_digest(value, flow['state'])


class Callback(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _reply(self, code, msg):
        page = ('<!doctype html><html lang="ko"><meta charset="utf-8"><title>plop</title>'
                '<h2>plop</h2><p>' + msg + '</p><p>창을 닫고 플롭으로 돌아가세요.</p></html>').encode()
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
        try:
            if 'error' in q or len(q.get('code', [])) != 1 or not q['code'][0]:
                raise Problem('Google 연결을 취소했어요.')
            _finish(flow, q['code'][0])
            msg, code = 'Google 계정을 연결했어요.', 200
        except Problem as exc:
            msg, code = str(exc), 400
        except Exception:
            msg, code = 'Google 연결을 완료하지 못했어요.', 500
        _close(flow, msg)
        self._reply(code, msg)


class Loopback(http.server.HTTPServer):
    def get_request(self):
        sock, addr = super().get_request()
        sock.settimeout(3)
        return sock, addr

    def handle_error(self, request, address):
        pass


def _close(flow, msg):
    global _pending, _notice
    with _lock:
        if _pending is flow:
            _pending, _notice = None, msg
        flow['closed'].set()


def _listen(server):
    f = server.flow
    try:
        with server:
            while not f['closed'].is_set() and time.monotonic() < f['deadline']:
                server.handle_request()
    finally:
        _close(f, '연결 시간이 지났어요. 다시 시작하세요.')


def begin(doc, services):
    global _pending, _notice
    if not isinstance(services, list) or not services or not all(isinstance(k, str) and k in SCOPE for k in services):
        raise Problem('연결할 서비스를 골라 주세요.')
    with _lock:
        if _pending:
            raise Problem('이미 연결 중이에요. 이전 요청을 취소하거나 완료하세요.')
        old = _load()
        registered = _registered()
        if doc is None and (old or registered):
            client, secret = (old['id'], old['secret']) if old else registered
        else:
            client, secret = _desktop(doc)
        if registered and registered != (client, secret):
            raise Problem('등록한 데스크톱 앱이 달라요. 먼저 이 Mac의 등록을 확인하세요.')
        if old and client != old['id']:
            raise Problem('다른 앱으로 바꾸려면 기존 연결을 먼저 해제하세요.')
        chosen = sorted(set(services))
        server = Loopback(('127.0.0.1', 0), Callback)
        server.timeout = .5
        flow = {'state': secrets.token_urlsafe(32), 'verifier': secrets.token_urlsafe(64),
                'deadline': time.monotonic() + TIMEOUT, 'id': client, 'secret': secret,
                'redirect': 'http://127.0.0.1:%d/' % server.server_port,
                'services': chosen, 'used': False, 'closed': threading.Event()}
        _pending = server.flow = flow
        _notice = '브라우저에서 Google 동의를 마쳐 주세요.'
        threading.Thread(target=_listen, args=(server,), daemon=True, name='plop-google-consent').start()
        return AUTH + '?' + url.urlencode(dict(client_id=client, redirect_uri=flow['redirect'],
            response_type='code', access_type='offline', prompt='consent select_account',
            scope=' '.join([EMAIL] + [SCOPE[k] for k in chosen]), state=flow['state'],
            code_challenge=_b64(hashlib.sha256(flow['verifier'].encode()).digest()), code_challenge_method='S256'))


def cancel():
    with _lock:
        if _pending:
            _close(_pending, 'Google 연결을 취소했어요.')


def disconnect():
    global _access, _notice, _services
    with _lock:
        cancel()
        g = _load()
        if g:
            _request(REVOKE, _form({'token': g['refresh']}))
            try:
                keybox._store_del(KEY)
            except keybox.KeyboxError:
                raise Problem('Google에서 해제했지만 Mac에서 연결 정보를 지우지 못했어요.') from None
        _access, _services, _notice = None, frozenset(), 'Google 연결을 해제했어요.'


def _access_for(service, grant):
    global _access
    g = _load()
    if not g or g['grant'] != grant or service not in g['services']:
        raise Problem('승인할 때와 Google 연결이 달라졌어요.')
    if _access and _access[0] == grant and _access[1] > time.monotonic():
        return _access[2]
    result = _request(TOKEN, _form(dict(client_id=g['id'], client_secret=g['secret'],
                                      refresh_token=g['refresh'], grant_type='refresh_token')))
    token = _valid_token(result)
    if 'scope' in result and SCOPE[service] not in result['scope'].split():
        raise Problem('필요한 Google 접근 권한이 없어요.')
    _access = (grant, time.monotonic() + max(0, min(int(result.get('expires_in', 0)), 3600) - 90), token)
    return token


def transmit(service, grant, data, content_type, check):
    # Lock account selection until the write returns. Never retry a write, including on 401.
    with _lock:
        token = _access_for(service, grant)
        endpoint = MAIL if service == 'mail' else DRIVE + '?uploadType=multipart&fields=id,name,size,md5Checksum'
        check()
        return _request(endpoint, data, token, content_type, writing=True)
