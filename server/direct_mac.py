"""Native Mac operations run in the plop server's own macOS permission context."""
import ctypes as c
import os
import re
import secrets
import subprocess
import sys
import threading
import time
from contextlib import contextmanager

APPS = {
    'finder': '/System/Library/CoreServices/Finder.app',
    'textedit': '/System/Applications/TextEdit.app',
    'notes': '/System/Applications/Notes.app',
    'preview': '/System/Applications/Preview.app',
    'calendar': '/System/Applications/Calendar.app',
    'mail': '/System/Applications/Mail.app',
    'safari': '/Applications/Safari.app',
    'chrome': '/Applications/Google Chrome.app',
}
PANES = {'accessibility': 'Privacy_Accessibility', 'screen': 'Privacy_ScreenCapture',
         'automation': 'Privacy_Automation'}
_lock = threading.RLock()
_api = None
# Do not enumerate page content, system dialogs, authentication fields or other apps.
SKIP = {'AXWebArea', 'AXSheet', 'AXDialog', 'AXPopover', 'AXMenu', 'AXMenuBar', 'AXSecureTextField'}
DANGER = re.compile(r'암호|비밀번호|보안|로그인|결제|구입|구매|인증|승인|동의|접근|허용|삭제|보내기|전송|공유|휴지통|'
                    r'password|secure|credential|sign.in|log.in|passkey|authorize|approve|accept|allow|permission|'
                    r'delete|trash|purchase|send|share|pay\b|buy\b', re.I)
P, I, L, B = c.c_void_p, c.c_int32, c.c_long, c.c_ubyte
UTF8 = 0x08000100


def _bind(lib, name, result, *args):
    fn = getattr(lib, name)
    fn.argtypes, fn.restype = list(args), result
    return fn


class Native:
    def __init__(self):
        def framework(name):
            return c.CDLL('/System/Library/Frameworks/%s.framework/%s' % (name, name))
        cf, ax, cg = [framework(f) for f in ('CoreFoundation', 'ApplicationServices', 'CoreGraphics')]
        self.trusted = _bind(ax, 'AXIsProcessTrusted', B)
        self.record = _bind(cg, 'CGPreflightScreenCaptureAccess', B)
        self.prompt = _bind(ax, 'AXIsProcessTrustedWithOptions', B, P)
        self.option = P.in_dll(ax, 'kAXTrustedCheckOptionPrompt')
        self.true = P.in_dll(cf, 'kCFBooleanTrue')
        self.dictionary = _bind(cf, 'CFDictionaryCreate', P, P, c.POINTER(P), c.POINTER(P), L, P, P)
        self.release = _bind(cf, 'CFRelease', None, P)
        self.retain = _bind(cf, 'CFRetain', P, P)
        self.equal = _bind(cf, 'CFEqual', B, P, P)
        self.make = _bind(cf, 'CFStringCreateWithCString', P, P, c.c_char_p, c.c_uint32)
        self.string = _bind(cf, 'CFStringGetCString', B, P, P, L, c.c_uint32)
        self.type = _bind(cf, 'CFGetTypeID', c.c_ulong, P)
        self.str_type = _bind(cf, 'CFStringGetTypeID', c.c_ulong)()
        self.array_type = _bind(cf, 'CFArrayGetTypeID', c.c_ulong)()
        self.ax_type = _bind(ax, 'AXUIElementGetTypeID', c.c_ulong)()
        self.count = _bind(cf, 'CFArrayGetCount', L, P)
        self.at = _bind(cf, 'CFArrayGetValueAtIndex', P, P, L)
        self.system = _bind(ax, 'AXUIElementCreateSystemWide', P)
        self.pid = _bind(ax, 'AXUIElementGetPid', I, P, c.POINTER(I))
        self.timeout = _bind(ax, 'AXUIElementSetMessagingTimeout', I, P, c.c_float)
        self.copy = _bind(ax, 'AXUIElementCopyAttributeValue', I, P, P, c.POINTER(P))
        self.press = _bind(ax, 'AXUIElementPerformAction', I, P, P)
        self.set = _bind(ax, 'AXUIElementSetAttributeValue', I, P, P, P)
        self.proc = _bind(c.CDLL('/usr/lib/libproc.dylib'), 'proc_pidpath', I, I, P, c.c_uint32)
        self.cache = {}

    def request(self):
        opts = self.dictionary(None, c.byref(self.option), c.byref(self.true), 1, None, None)
        if not opts:
            raise ValueError('손쉬운 사용 권한을 요청할 수 없어요.')
        try:
            self.prompt(opts)
        finally:
            self.release(opts)

    @contextmanager
    def cfstr(self, value):
        p = self.make(None, value.encode('utf-8'), UTF8)
        if not p:
            raise ValueError('Mac에서 글자를 읽지 못했어요.')
        try:
            yield p
        finally:
            self.release(p)

    @contextmanager
    def attr(self, obj, name):
        out = P()
        with self.cfstr(name) as key:
            ok = self.copy(obj, key, c.byref(out)) == 0
        try:
            yield out.value if ok else None
        finally:
            if ok and out.value:
                self.release(out)

    def label(self, obj, name):
        with self.attr(obj, name) as p:
            if p and self.type(p) == self.str_type:
                buf = c.create_string_buffer(4096)
                if self.string(p, buf, len(buf), UTF8):
                    return ' '.join(buf.value.decode('utf-8', 'replace').split())[:128]
        return ''

    @contextmanager
    def front(self, app):
        if not self.trusted():
            raise PermissionError('Mac에서 서버 플롭 본체에 손쉬운 사용 권한을 허용하세요.')
        root = self.system()
        if not root:
            raise ValueError('Mac의 활성 앱을 확인할 수 없어요.')
        try:
            self.timeout(root, 0.4)
            with self.attr(root, 'AXFocusedApplication') as target:
                pid, path = I(), c.create_string_buffer(4096)
                if (not target or self.type(target) != self.ax_type or self.pid(target, c.byref(pid))
                        or self.proc(pid.value, path, len(path)) <= 0):
                    raise ValueError('활성 앱을 확인할 수 없어요.')
                actual = os.fsdecode(path.value)
                allowed = [APPS[app]]
                if app == 'safari':
                    allowed.append('/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app')
                    allowed.append('/System/Cryptexes/App/System/Applications/Safari.app')
                if not any(os.path.realpath(actual).startswith(os.path.realpath(base) + '/Contents/MacOS/') for base in allowed):
                    raise PermissionError('요청한 앱이 앞에 있지 않아요. 먼저 해당 앱을 열어 주세요.')
                self.timeout(target, 0.4)
                with self.attr(target, 'AXFocusedWindow') as window:
                    if (not window or self.type(window) != self.ax_type or
                            self.label(window, 'AXSubrole') != 'AXStandardWindow'):
                        raise PermissionError('일반 작업 창에서만 사용할 수 있어요.')
                    with self.attr(window, 'AXModal') as modal:
                        if modal and self.equal(modal, self.true):
                            raise PermissionError('시스템 확인 창을 조작할 수 없어요.')
                    with self.attr(window, 'AXSheets') as sheets:
                        if sheets and self.type(sheets) == self.array_type and self.count(sheets):
                            raise PermissionError('확인 창을 먼저 Mac에서 처리해 주세요.')
                    yield pid.value, window
        finally:
            self.release(root)

    def clear(self, jid):
        entry = self.cache.pop(jid, None)
        if entry:
            self.release(entry['window'])
            for elem, _, _ in entry['nodes'].values():
                self.release(elem)

    def describe(self, node, app):
        role = self.label(node, 'AXRole')
        sub = self.label(node, 'AXSubrole')
        if not role or role in SKIP or sub in SKIP or 'Secure' in sub or 'Dialog' in sub:
            return None
        if role not in ('AXButton', 'AXCheckBox', 'AXRadioButton', 'AXTextField', 'AXTextArea'):
            return ('', '', '')
        name = self.label(node, 'AXTitle') or self.label(node, 'AXDescription')
        if DANGER.search(name):
            return None
        with self.attr(node, 'AXEnabled') as enabled:
            if not enabled or not self.equal(enabled, self.true):
                return None
        if role in ('AXTextField', 'AXTextArea'):
            if app not in ('textedit', 'notes') or role != 'AXTextArea':
                return None
            return ('set_text', name or '문서 본문', role)
        return ('press', name, role) if name else None

    def walk(self, root, app):
        deadline = time.monotonic() + 3
        remain = [200]
        def visit(node, depth):
            remain[0] -= 1
            info = self.describe(node, app)
            if info is None:
                return
            if info[0]:
                yield node, info
                return
            if depth >= 10:
                return
            with self.attr(node, 'AXChildren') as children:
                if not children or self.type(children) != self.array_type:
                    return
                for i in range(min(200, self.count(children))):
                    if remain[0] <= 0 or time.monotonic() > deadline:
                        break
                    child = self.at(children, i)
                    if child and self.type(child) == self.ax_type:
                        yield from visit(child, depth + 1)
        yield from visit(root, 0)

    def inspect(self, jid, app):
        self.clear(jid)
        with self.front(app) as (pid, window):
            while len(self.cache) >= 12:
                self.clear(next(iter(self.cache)))
            title = self.label(window, 'AXTitle')
            if DANGER.search(title):
                raise PermissionError('보안 또는 전송 화면은 직접 확인해 주세요.')
            entry = dict(pid=pid, window=self.retain(window), title=title, app=app,
                         nodes={}, until=time.monotonic() + 60)
            self.cache[jid] = entry
            items = []
            for node, info in self.walk(window, app):
                token = secrets.token_hex(10)
                entry['nodes'][token] = (self.retain(node), info, app)
                items.append(dict(control=token, action=info[0], title=info[1], role=info[2]))
                if len(items) >= 50:
                    break
            return dict(app=app, window=title, controls=items, valid_seconds=60)

    def perform(self, jid, app, action, control, text):
        entry = self.cache.get(jid)
        if not entry or control not in entry['nodes'] or entry['app'] != app:
            raise ValueError('먼저 해당 앱의 현재 창을 확인하세요.')
        try:
            elem, info, _ = entry['nodes'][control]
            if time.monotonic() > entry['until'] or action != info[0]:
                raise ValueError('화면을 다시 확인해 주세요.')
            with self.front(app) as (pid, window):
                if (entry['pid'] != pid or not self.equal(window, entry['window']) or
                        self.label(window, 'AXTitle') != entry['title'] or
                        not any(self.equal(elem, node) and label == info for node, label in self.walk(window, app))):
                    raise ValueError('창이나 버튼이 바뀌었어요. 다시 확인해 주세요.')
                with self.front(app) as (pid2, current):
                    if pid2 != pid or not self.equal(current, window) or time.monotonic() > entry['until']:
                        raise ValueError('화면이 바뀌었어요.')
                    if action == 'press':
                        with self.cfstr('AXPress') as name:
                            rc = self.press(elem, name)
                    else:
                        with self.cfstr('AXValue') as name, self.cfstr(text) as value:
                            rc = self.set(elem, name, value)
                    if rc:
                        raise ValueError('앱에서 실행 결과를 확인할 수 없어요. 화면을 확인하세요.')
                    return dict(ok=True, app=app, action=action, check_again=True)
        finally:
            self.clear(jid)


def _native():
    global _api
    if sys.platform != 'darwin':
        raise ValueError('이 기능은 Mac 서버에서 사용할 수 있어요.')
    if _api is None:
        _api = Native()
    for jid, item in list(_api.cache.items()):
        if item['until'] < time.monotonic():
            _api.clear(jid)
    return _api


def status():
    with _lock:
        api = _native()
        return dict(accessibility=bool(api.trusted()), screen=bool(api.record()),
                    apps=[app for app, path in APPS.items() if os.path.isdir(path)])


def _open(path):
    try:
        p = subprocess.run(['/usr/bin/open', path], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, timeout=8)
    except (OSError, subprocess.TimeoutExpired):
        raise ValueError('Mac에서 앱을 열 수 없어요.') from None
    if p.returncode:
        raise ValueError('Mac에서 앱을 찾을 수 없어요.')


def settings(pane):
    if not isinstance(pane, str) or pane not in PANES:
        raise ValueError('설정 항목을 확인해 주세요.')
    if pane == 'accessibility':
        with _lock:
            api = _native()
            if not api.trusted():
                api.request()
    _open('x-apple.systempreferences:com.apple.preference.security?' + PANES[pane])


def execute(jid, d):
    with _lock:
        action, app = d.get('action'), d.get('app')
        if action == 'status':
            return status()
        if not isinstance(app, str) or app not in APPS or not os.path.isdir(APPS[app]):
            raise ValueError('지원하는 Mac 앱을 지정해 주세요.')
        api = _native()
        if action == 'open':
            api.clear(jid)
            _open(APPS[app])
            return dict(open_requested=True, app=app)
        if action == 'inspect':
            return api.inspect(jid, app)
        control, text = d.get('control'), d.get('text')
        if action not in ('press', 'set_text') or not isinstance(control, str):
            raise ValueError('동작과 화면에서 받은 항목을 확인하세요.')
        if action == 'set_text' and (not isinstance(text, str) or not text or len(text) > 8000 or '\0' in text):
            raise ValueError('문서에 쓸 글을 1~8,000자로 지정하세요.')
        return api.perform(jid, app, action, control, text)
