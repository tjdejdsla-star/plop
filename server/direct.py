"""Local connection settings and job-scoped Google and Mac operations."""
from contextlib import suppress
import base64
import hashlib
import json
import mimetypes
import os
import re
import secrets
import sqlite3
import stat
import time
import unicodedata
from contextlib import contextmanager
from email.message import EmailMessage
from email.policy import SMTP
from pathlib import Path

import config
import direct_google as google
import direct_mac as mac
import lastask
import permissions
import permmode
import preview
import sitelogin
import superpower
import talkreply

ASK = '플롭 직접 전송'
MAX = 15 * 1024 * 1024
SUFFIX = set('txt md csv pdf hwp hwpx doc docx ppt pptx xls xlsx rtf png jpg jpeg gif heic webp mp3 wav m4a mp4 mov zip'.split())
MAILBOX = re.compile(r"[a-zA-Z0-9_+%'-]+(?:\.[a-zA-Z0-9_+%'-]+)*@[a-zA-Z0-9](?:[a-zA-Z0-9-]*[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]*[a-zA-Z0-9])?)+")
UNSAFE = re.compile(r'[\x00-\x1f\x7f-\x9f\u200b-\u200f\u2028-\u202e\u2066-\u2069]')


def _text(value, maximum, field):
    if not isinstance(value, str) or not value.strip() or len(value) > maximum or UNSAFE.search(value):
        raise ValueError('%s 항목을 확인해 주세요.' % field)
    return value.strip()


def _file(name, limit):
    """Freeze the upload bytes before asking. Descend by fd without following symlinks."""
    path = Path(_text(name, 1024, '파일 경로'))
    root = Path(config.workshop_dir())
    norm = lambda s: unicodedata.normalize('NFC', str(s))
    if path.is_absolute():
        try:
            path = Path(norm(path)).relative_to(norm(root))
        except ValueError:
            raise PermissionError('작업실 안의 파일을 골라 주세요.') from None
    if path.parts and norm(path.parts[0]) == norm(root.name):
        path = Path(*path.parts[1:])
    if (len(path.parts) < 2 or norm(path.parts[0]) not in ('drafts', '첨부', 'reports') or
            any(x.startswith('.') for x in path.parts) or path.suffix.lower()[1:] not in SUFFIX or
            permissions.SECRET.search(str(path)) or re.search(r'password|비밀번호|암호|개인키', str(path), re.I)):
        raise PermissionError('작업실의 첨부·drafts·reports 안에서 전송 가능한 일반 파일을 골라 주세요.')
    try:
        flags = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
        directory = os.open(root, flags)
        try:
            for part in path.parts[:-1]:
                child = os.open(part, flags, dir_fd=directory)
                os.close(directory)
                directory = child
            fd = os.open(path.name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
            with os.fdopen(fd, 'rb') as f:
                info = os.fstat(fd)
                if not stat.S_ISREG(info.st_mode) or info.st_nlink != 1 or not 0 < info.st_size <= limit:
                    raise ValueError('파일 종류와 크기를 확인해 주세요. 메일은 합계 15MB, Drive는 파일당 5MB까지예요.')
                data = f.read(limit + 1)
                if len(data) != info.st_size or os.fstat(fd).st_mtime_ns != info.st_mtime_ns:
                    raise ValueError('파일이 바뀌었어요. 저장한 뒤 다시 지정해 주세요.')
        finally:
            os.close(directory)
    except OSError:
        raise ValueError('파일을 안전하게 열 수 없어요. 바로가기 대신 원본을 선택하세요.') from None
    return path.name, mimetypes.guess_type(path.name)[0] or 'application/octet-stream', data


def _mail(d, sender):
    if set(d) - {'to', 'subject', 'body', 'files'}:
        raise ValueError('받는 사람, 제목, 본문과 첨부만 지정하세요.')
    to = _text(d.get('to'), 254, '수신자')
    subject = _text(d.get('subject'), 200, '제목')
    body, paths = d.get('body'), d.get('files', [])
    if not MAILBOX.fullmatch(to) or not MAILBOX.fullmatch(sender):
        raise ValueError('확인된 이메일 주소 한 개를 지정하세요.')
    if not isinstance(body, str) or not body.strip() or len(body) > 16000 or UNSAFE.search(body.replace('\n', '').replace('\r', '').replace('\t', '')):
        raise ValueError('메일 본문은 1~16,000자로 적어 주세요.')
    if not isinstance(paths, list) or len(paths) > 5:
        raise ValueError('첨부 파일은 5개까지 가능해요.')
    message = EmailMessage(policy=SMTP)
    message['From'], message['To'], message['Subject'] = sender, to, subject
    message.set_content(body)
    info, left = [], MAX
    for path in paths:
        name, mime, data = _file(path, left)
        left -= len(data)
        major, minor = mime.split('/', 1)
        message.add_attachment(data, maintype=major, subtype=minor, filename=name)
        info.append((name, len(data), hashlib.sha256(data).hexdigest()))
    what = '보내는 계정  %s\n받는 사람  %s\n제목  %s' % (sender, to, subject)
    if info:
        what += '\n첨부  ' + ', '.join('%s (%d B)' % (n, size) for n, size, _ in info)
    what += '\n\n' + body
    raw = base64.urlsafe_b64encode(message.as_bytes()).decode('ascii')
    return what, [sender, to, subject, body, info], json.dumps({'raw': raw}).encode(), 'application/json', None


def _drive(d, sender):
    if set(d) - {'file'}:
        raise ValueError('plop 에서 새 파일을 만들 때는 파일 경로만 지정하세요.')
    name, mime, data = _file(d.get('file'), 5 * 1024 * 1024)
    boundary = secrets.token_hex(24)
    delimiter = ('--' + boundary).encode('ascii')
    meta = json.dumps({'name': name, 'mimeType': mime}, ensure_ascii=False).encode()
    wire = b'\r\n'.join([delimiter, b'Content-Type: application/json; charset=UTF-8', b'', meta, delimiter,
                        ('Content-Type: ' + mime).encode('ascii'), b'', data, delimiter + b'--', b''])
    what = '계정  %s\n위치  내 드라이브 최상위\n파일  %s (%d B)\n새 파일로 저장하며 공유하지 않아요.' % (sender, name, len(data))
    return (what, [sender, name, hashlib.sha256(data).hexdigest()], wire, 'multipart/related; boundary=' + boundary,
            (name, len(data), hashlib.md5(data).hexdigest()))


def _check(store, jid, category, service=None):
    j = store.job(jid)
    if not j or j.get('status') != 'running' or j.get('kind') in ('review', 'project'):
        raise PermissionError('현재 실행 중인 작업에서만 쓸 수 있어요.')
    lv, why = permmode.of_job(jid, j)
    if (lv not in ('basic', 'manual', 'auto', 'super') or why == 'outside' or
            permmode._facts(jid, j).get('src') in permmode.OUTSIDE_SRC or
            permissions.policy(stored=True).get(category) == 'block' or
            permissions.policy(level=lv).get(category) == 'block' or
            (service and google.paused(service))):
        raise PermissionError('이 작업의 권한이나 연결 설정으로는 실행할 수 없어요.')
    return j


@contextmanager
def _ledger():
    # Keep only an opaque fingerprint and the receipt, not message contents or addresses.
    db = sqlite3.connect(os.path.join(config.DATA, 'direct-receipts.db'), timeout=5, isolation_level=None)
    try:
        db.execute('CREATE TABLE IF NOT EXISTS receipts (k TEXT PRIMARY KEY, jid INTEGER, phase TEXT, receipt TEXT, stamp REAL)')
        yield db
    finally:
        db.close()


def _mark(key, phase, receipt=None):
    with _ledger() as db:
        db.execute('UPDATE receipts SET phase=?,receipt=?,stamp=? WHERE k=?', (phase, receipt, time.time(), key))


# 플롭-798: Gmail·Drive 말고 다른 바깥 행동(알림, Mac 앱 누르기·글 바꾸기)도 같은 장치로 적는다.
# 행동마다 임의의 키를 하나 쓰므로 같은 행동을 여러 번 해도 서로 막지 않는다. 끝나기 전에 서버가 꺼지면 'writing' 으로 남는다.
OUTWARD = {'notify': 'plop 알림', 'mac': 'Mac 앱 조작'}


def outward_begin(jid, service):
    key = secrets.token_hex(16)
    with _ledger() as db:
        db.execute("INSERT INTO receipts VALUES(?,?,'writing',?,?)", (key, jid, OUTWARD[service], time.time()))
    return key


def outward_done(key):
    _mark(key, 'done', 'local')


def outward_fail(key):
    _mark(key, 'rejected')


def ack_unsure(jid):
    """사용자가 확인 카드에 답했다. 보냈는지 확인한 기록으로 바꾸고, 같은 Gmail·Drive 전송은 계속 다시 보내지 않게 막는다."""
    with _ledger() as db:
        db.execute("UPDATE receipts SET phase='acked', stamp=? WHERE jid=? AND phase IN ('writing','uncertain')", (time.time(), int(jid)))


def unsure_jobs():
    """보내던 중에 꺼져서 보냈는지 모르는 바깥 행동이 남은 일들: {일 번호: 행동 이름들}."""
    out = {}
    with _ledger() as db:
        for jid, label in db.execute("SELECT jid, receipt FROM receipts WHERE phase IN ('writing','uncertain') AND jid IS NOT NULL"):
            out.setdefault(int(jid), set()).add(label or 'Gmail·Drive 전송')
    return {k: sorted(v) for k, v in out.items()}


def _claim(key, jid):
    with _ledger() as db:
        if db.execute("INSERT OR IGNORE INTO receipts VALUES(?,?,'review',NULL,?)", (key, jid, time.time())).rowcount:
            return None
        phase, receipt = db.execute('SELECT phase,receipt FROM receipts WHERE k=?', (key,)).fetchone()
    if phase == 'done':
        return {'ok': True, 'id': receipt, 'already_completed': True}
    if phase == 'declined':
        raise PermissionError('이미 거절했거나 만료된 요청이에요. 다시 실행하지 않았어요.')
    if phase == 'rejected':
        raise ValueError('이 전송은 실패했어요. 계정과 권한을 확인하고 새 작업으로 요청하세요.')
    raise ValueError('진행 중이거나 결과를 확인할 수 없어요. 중복 전송을 막았으니 먼저 Google에서 확인하세요.')


class Later(PermissionError):
    """super-end-1225 Super 로 맡긴 일: 지금 하지 않고 마지막 카드에 적어 두었다."""


def _approve(store, jid, title, what, kind=ASK, exact=None, redo=''):
    """exact: 첨부 내용의 지문까지 든, 같은 요청인지 견줄 것."""
    if lastask.on(store, jid):
        ti = {"title": title, "what": what, "exact": exact}
        if lastask.take(store, jid, kind, ti, '/'):
            return
        head = next((r.split('  ', 1)[1].strip() for r in what.split('\n') if r.startswith(('받는 사람  ', '파일  '))), what.split('\n', 1)[0])
        raise Later(lastask.defer(store, jid, kind, ti, '/', title, head, what, out=kind == ASK, redo=redo))
    timeout = 120 if kind == ASK else 45
    aid = store.add_ask(kind, title, what, 'plop', job_id=jid, blocking=True, timeout=timeout,
                        why='표시된 내용에 한 번만 적용돼요. 답하지 않으면 실행하지 않아요.',
                        more={'say': title, 'yes_label': '이번만 허용', 'no_label': '거절'})
    reply = store.wait_ask(aid, timeout + 2) or {}
    if reply.get('status') != 'allowed':
        raise PermissionError('확인을 받지 못해 중단했어요. 다시 시도하지 않았어요.')


def _told(store, jid, j, service, sender, d, who=None):
    """Super 일에서 카드 없이 보내도 되나: Drive 는 내 자리에 저장이라 되고, 메일은 받는 사람이 나이거나 내가 쓴 글에 있는 주소가 그 하나뿐일 때만(여럿이면 붙여 넣은 글일 수 있어 카드로).
    AI 가 기본이 아닌 계정(who)을 골랐으면 그 별칭·주소가 내가 쓴 글에 있을 때만 카드 없이 간다."""
    if permmode.of_job(jid, j)[0] != 'super':
        return False
    row = store.q('SELECT text FROM entries WHERE id=?', (j.get('entry_id'),)) if j.get('entry_id') else []
    last, said = (talkreply._recs(store, jid) or [{}])[-1], ''
    fu = str(j.get('followup') or '')
    if last.get('mine') and str(last.get('text') or '').strip() and str(last['text']).strip() in fu:   # 이어 시킨 글은 plop 이 지은 것도 많다. 화면에서 적어 보냈다고 표시된 글만 사용자의 말이다
        said = str(last['text'])
        said = said if len(said) < 600 else said.rsplit(None, 1)[0]   # 기록은 600자에서 잘려 마지막 낱말은 온전하지 않을 수 있다
    words = ' '.join([str(row[0]['text'] or '') if row else '', said]).lower()
    if who and who.strip().lower() not in words:
        return False
    if service != 'mail':
        return True
    to = str(d.get('to') or '').strip().lower()
    return to == sender.lower() or {m.group(0) for m in MAILBOX.finditer(words)} == {to}


def _send(store, jid, d, service):
    cat = 'outbox' if service == 'mail' else 'send'
    def check():
        return _check(store, jid, cat, service)
    j = check()
    if not isinstance(d, dict):
        raise ValueError('요청 형식을 확인해 주세요.')
    who = d.get('account')
    if who is not None and not isinstance(who, str):
        raise ValueError('account 는 계정 별칭이나 주소 한 개로 적어 주세요.')
    grant, account = google.identity(service, who)
    d = {k: v for k, v in d.items() if k != 'account'}
    what, identity, data, media, verify = (_mail if service == 'mail' else _drive)(d, account)
    fp = hashlib.sha256(json.dumps([jid, service, identity], ensure_ascii=False).encode()).hexdigest()
    duplicate = _claim(fp, jid)
    if duplicate:
        return duplicate
    try:
        title = 'Gmail로 이 메일을 보낼까요?' if service == 'mail' else '내 Drive에 파일을 올릴까요?'
        if _told(store, jid, j, service, account, d, who):
            superpower.note(jid, 'plop_gmail_send' if service == 'mail' else 'plop_drive_upload', {}, cat, 'ask',
                            label='Gmail 보내기' if service == 'mail' else 'Drive 올리기')
        else:
            _approve(store, jid, title, what, exact=identity,
                     redo='%s %s' % ('plop_gmail_send' if service == 'mail' else 'plop_drive_upload', json.dumps(dict(d, **({'account': who} if who else {})), ensure_ascii=False)))
        if check().get('started') != j.get('started'):
            raise PermissionError('작업이 재시작되어 전송을 중단했어요.')
    except Later:   # 아직 묻지 않았다: 허락받은 뒤 같은 요청을 다시 할 수 있게 표를 거둔다
        with _ledger() as db:
            db.execute("DELETE FROM receipts WHERE k=? AND phase='review'", (fp,))
        raise
    except Exception:
        _mark(fp, 'declined')
        raise

    def ready():
        if check().get('started') != j.get('started'):
            raise PermissionError('같은 실행인지 확인할 수 없어요.')
        _mark(fp, 'writing')
    try:
        result = google.transmit(service, grant, data, media, ready)
        receipt = result.get('id')
        if not isinstance(receipt, str) or not re.fullmatch('[a-zA-Z0-9_-]{1,256}', receipt):
            raise google.Ambiguous('Google에서 완료 번호를 받지 못했어요. 다시 보내지 말고 결과를 확인하세요.')
        if verify and (result.get('name'), str(result.get('size')), result.get('md5Checksum')) != (verify[0], str(verify[1]), verify[2]):
            raise google.Ambiguous('Drive에서 응답한 파일과 원본이 달라요. 다시 올리지 말고 Drive를 확인하세요.')
    except google.Ambiguous:
        _mark(fp, 'uncertain')
        raise
    except (google.Problem, PermissionError):
        _mark(fp, 'rejected')
        raise
    _mark(fp, 'done', receipt)
    return {'ok': True, 'id': receipt, 'already_completed': False, 'verified': 'checksum' if verify else 'gmail_id'}


def gmail_send(store, jid, d):
    return _send(store, jid, d, 'mail')


def drive_upload(store, jid, d):
    return _send(store, jid, d, 'drive')


def mac_control(store, jid, d):
    action = d.get('action')
    cat = 'press' if action in ('press', 'set_text', 'login') else 'apps'
    j = _check(store, jid, cat)
    if action != 'status':
        if not isinstance(d.get('app'), str) or d['app'] not in mac.APPS:
            raise ValueError('지원하는 앱을 지정하세요.')
        with permmode.bound(jid, j):
            if not preview.mac_ok(jid, ['플롭 Mac 제어']):
                raise PermissionError('Mac 조작을 허용하지 않았어요.')
        if action == 'set_text':
            text = d.get('text')
            if not isinstance(text, str) or not 0 < len(text) <= 8000:
                raise ValueError('바꿀 본문을 확인하세요.')
            _approve(store, jid, 'Mac 문서의 본문을 바꿀까요?', d['app'] + '\n' + text, '플롭 본문 변경',
                     redo='plop_mac 으로 %s 의 본문을 위 글로 바꾸기(set_text)' % d['app'])
        current = _check(store, jid, cat)
        grant = preview._grants().get(str(jid))
        if (current.get('started') != j.get('started') or
                not (grant == 'allow' or (grant == 'super' and preview._super(jid)))):
            raise PermissionError('Mac 조작 허용이나 작업 상태가 달라졌어요.')
    if action not in ('press', 'set_text', 'login'):
        return mac.execute(jid, d)
    key = outward_begin(jid, 'mac')
    try:
        result = sitelogin.run(store, jid, d) if action == 'login' else mac.execute(jid, d)
    except Exception:
        outward_fail(key)
        raise
    outward_done(key)
    return result


def _local(h, bad, write=False):
    h.guard_internal()
    host = h.headers.get('Host', '').lower()
    if (not re.fullmatch(r'(?:127\.0\.0\.1|localhost|\[::1\]):\d+', host)
            or any(h.headers.get(k) for k in ('Forwarded', 'X-Forwarded-Host', 'X-Real-IP', 'Via'))):
        raise bad(403, 'plop 이 실행되는 Mac에서만 설정할 수 있어요.')
    if write and (h.headers.get('Origin') != 'http://' + host or h.headers.get('X-Plop-Settings') != 'direct'
                  or h.headers.get('Sec-Fetch-Site', 'same-origin') != 'same-origin'):
        raise bad(403, 'plop 의 Mac 연결 화면을 다시 열어 주세요.')


def install(srv):
    with suppress(google.Problem):
        google.status()  # Warm only service names. The refresh token stays in the keychain.

    def page(h, qs):
        _local(h, srv.Bad)
        module = h.path.partition('?')[0].rstrip('/').endswith('/panel.js')
        content = Path(__file__).with_name('web').joinpath('direct_panel.js' if module else 'direct.html').read_bytes()
        nonce = secrets.token_hex(16)
        content = content.replace(b'__NONCE__', nonce.encode())
        h.send_response(200)
        h.send_header('Content-Type', ('text/javascript' if module else 'text/html') + '; charset=utf-8')
        h.send_header('Cross-Origin-Resource-Policy', 'same-origin')
        h.send_header('X-Content-Type-Options', 'nosniff')
        h.send_header('Cache-Control', 'no-store')
        h.send_header('Referrer-Policy', 'no-referrer')
        h.send_header('Content-Security-Policy', "default-src 'none'; connect-src 'self'; font-src 'self'; style-src 'nonce-%s'; script-src 'nonce-%s' 'strict-dynamic'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'" % (nonce, nonce))
        h.send_header('Content-Length', str(len(content)))
        h.end_headers()
        if h.command != 'HEAD':
            h.wfile.write(content)

    def access(h, qs):
        _local(h, srv.Bad)
        try:
            return dict(mac.status(), pid=os.getpid())
        except (ValueError, OSError, AttributeError):
            raise srv.Bad(503, 'Mac에서 권한 상태를 확인하지 못했어요.')

    def google_status():
        try:
            return google.status()
        except google.Problem as exc:
            return {'error': str(exc)}

    def google_only(h, qs):   # polled while a sign-in is open, without checking Mac permissions or AI accounts
        _local(h, srv.Bad)
        return google_status()

    def state(h, qs):
        _local(h, srv.Bad)
        result = {'mac': {}, 'google': google_status(), 'paused': [k for k in google.SCOPE if google.paused(k)]}
        try:
            result['mac'] = mac.status()
        except (ValueError, OSError, AttributeError):
            result['mac'] = {'error': 'Mac의 권한 상태를 확인하지 못했어요.'}
        return result

    def update(h, qs):
        _local(h, srv.Bad, True)
        d = h.body(limit=16384)
        action = d.get('action')
        try:
            if action == 'connect':
                return google.begin(d.get('desktop'), d.get('services'), d.get('label'))
            if action == 'register':
                google.register(d.get('desktop'))
            elif action == 'forget':
                google.forget()
            elif action == 'disconnect':
                google.disconnect(d.get('uid'))
            elif action == 'default':
                google.set_default(d.get('uid'))
            elif action == 'rename':
                google.rename(d.get('uid'), d.get('label'))
            elif action == 'cancel':
                google.cancel()
            elif action == 'mac_all':
                mac.ask_all()
            elif action == 'settings':
                mac.settings(d.get('pane'))
            else:
                raise ValueError('지원하지 않는 설정이에요.')
        except (ValueError, PermissionError) as exc:
            raise srv.Bad(400, str(exc)) from None
        return {'ok': True}

    srv.ROUTES[:0] = [(r'/internal/direct', 'GET', page), (r'/internal/direct/panel\.js', 'GET', page),
                      (r'/internal/direct/state', 'GET', state),
                      (r'/internal/direct/google', 'GET', google_only),
                      (r'/internal/direct/access', 'GET', access),
                      (r'/internal/direct', 'POST', update)]
