#!/usr/bin/env python3
"""저장된 계정으로 로그인 단추 누르기(super-end-1225).
python3 tests/sitelogin_1225_test.py          규칙만(화면 없이, 지어낸 접근성 나무)
python3 tests/sitelogin_1225_test.py real     Mac 화면에서 진짜로: 시험용 크로미엄(새 프로필·가짜 열쇠고리), 지어낸 페이지와 계정"""
import contextlib
import glob
import http.server
import json
import os
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), HERE]
D = tempfile.mkdtemp(prefix="sitelogin-")
os.environ.update(PLOP_DATA=D, PLOP_CONFIG=D + "/config.json", PLOP_WORK_DIR=D)
json.dump({"perm_level": "super"}, open(D + "/config.json", "w"))
from _tools import Check  # noqa: E402
import direct_mac as mac  # noqa: E402
import lastask  # noqa: E402
import sitelogin as S  # noqa: E402
import store as store_mod  # noqa: E402

check = Check(stop=False)
st = store_mod.Store(D + "/plop.db")


def job(title="가짜 일"):
    return st.add_job(None, title, title, "작업실", [{"t": "하기", "s": "w"}], status="running", need="code", lvl="normal")


def raises(kind, fn):
    try:
        fn()
    except kind as e:
        return str(e) or "?"
    except Exception as e:
        return print("        다른 오류", type(e).__name__, e)
    return print("        오류 없이 지나감")


class Node:
    def __init__(self, role, name="", sub="", kids=(), url="", n=0, on=None, enabled=True):
        self.role, self.name, self.sub, self.kids, self.u, self.n, self.on, self.enabled = role, name, sub, list(kids), url, n, on, enabled


class FakePage(S.Page):
    """접근성 나무를 지어낸 것으로. 암호 글자를 꺼내는 길은 없다(글자 수만)."""

    def __init__(self, api):
        self.api, self.held = api, []

    def close(self): pass
    def keep(self, node): return node
    def kids(self, node): return node.kids
    def name(self, node): return node.name
    def url(self, node): return node.u
    def filled(self, node): return node.n
    def app_of(self, pid): return self.api.app
    def focus(self, node): return True
    def down(self, pid): pass
    def shown(self, node): return ""

    def enabled(self, node): return node.enabled

    def act(self, node, what="AXPress"):
        self.api.pressed.append(node.name)
        node.on and node.on()
        return True


class FakeApi:
    def __init__(self, page, popup=()):
        self.pressed, self.page = [], page
        self.window = Node("AXWindow", "창", "AXStandardWindow", [page])
        self.app = Node("AXApplication", "브라우저", "", [self.window, *popup])

    @contextlib.contextmanager
    def front(self, app):
        yield 1, self.window

    def label(self, node, key): return {"AXRole": node.role, "AXSubrole": node.sub, "AXTitle": node.name, "AXDescription": ""}[key]
    def equal(self, a, b): return a is b


def screen(url="https://login.example.com/in", title="책방 로그인", secret=1, popup=0, button="로그인", frame=None, filled=0):
    """→ (가짜 화면, 암호 칸들)"""
    pw = [Node("AXTextField", "암호", "AXSecureTextField", n=filled) for _ in range(secret)]
    web = Node("AXWebArea", title, url=url)
    body = [Node("AXTextField", "아이디"), *pw, Node("AXButton", "Google로 로그인"), Node("AXButton", button, on=lambda: setattr(web, "kids", []))]
    web.kids = [Node("AXWebArea", "", url=frame, kids=body)] if frame else body

    def fill():
        for p in pw:
            p.n = 9
    items = [Node("AXMenuItem", "계정%d" % i, on=fill) for i in range(popup)] + [Node("AXMenuItem", "비밀번호 관리...")]
    return FakeApi(web, [Node("AXWindow", "", "AXUnknown", [Node("AXMenu", "", kids=items)])] if popup else [])


def rules():
    S.Page, real = FakePage, S.Page
    S._wait, wait = (lambda fn, sec: fn()), S._wait
    go = lambda api, site="example.com", app="safari", j=None: S.run(st, j or job(), {"action": "login", "app": app, "site": site}, api)   # noqa: E731
    print("[1] 되는 길")
    api = screen(popup=1)
    j = job()
    got = go(api, j=j)
    check("계정 하나를 누르고 로그인 단추까지", got["ok"] and api.pressed[-2:] == ["계정0", "로그인"], [got, api.pressed])
    check("계정 이름과 암호는 답·기록·쪽지에 없음", "계정0" not in json.dumps(got, ensure_ascii=False) and not st.q("SELECT 1 FROM asks WHERE what LIKE '%계정0%' OR title LIKE '%계정0%'"))
    log = [dict(r) for r in st.q("SELECT title, what, status, cat FROM asks WHERE job_id=?", (j,))]
    check("권한 기록에 사이트와 횟수", len(log) == 1 and "login.example.com" in log[0]["title"] and "1번째" in log[0]["what"], log)
    api = screen(filled=9)
    go(api)
    check("이미 채워졌으면 단추만", api.pressed == ["로그인"], api.pressed)
    api = screen(frame="https://idmsa.example.com/x", popup=1)
    check("같은 곳의 안쪽 화면", go(api)["ok"], api.pressed)

    print("[2] 누르지 않는 것")
    for name, api, site in (("은행 주소", screen(url="https://www.mybank.com/login", filled=9), "mybank.com"),
                            ("결제 주소", screen(url="https://pay.example.com/login", filled=9), "example.com"),
                            ("결제 제목", screen(title="카드사 결제", filled=9), "example.com"),
                            ("암호 바꾸기·가입", screen(secret=2, filled=9), "example.com"),
                            ("암호 칸이 하나인 가입 화면", screen(title="계정 만들기", button="계속", filled=9), "example.com"),
                            ("주소로 알아보는 암호 바꾸기", screen(url="https://login.example.com/reset-password", button="계속", filled=9), "example.com"),
                            ("이름에 은행이 없는 은행", screen(url="https://secure.chase.com/in", filled=9), "chase.com"),
                            ("https 아님", screen(url="http://login.example.com/", filled=9), "example.com"),
                            ("다른 곳의 안쪽 화면", screen(frame="https://evil.test/x", filled=9), "example.com"),
                            ("계정이 여럿", screen(popup=2), "example.com"),
                            ("저장된 계정 없음", screen(), "example.com")):
        j = job()
        said = raises(S.Stop, lambda: go(api, site, j=j))
        check(name, said and "로그인" not in api.pressed and not st.q("SELECT 1 FROM asks WHERE job_id=?", (j,)), [said, api.pressed])
        check("  마지막 카드에 직접 할 것 한 줄", len(lastask._rec(st, j).get("self") or []) == 1, lastask._rec(st, j))
    api = screen(url="https://example.com.evil.test/", filled=9)
    check("비슷한 다른 주소", raises(ValueError, lambda: go(api)) and api.pressed == [], api.pressed)
    api = screen(button="동의하고 가입", filled=9)
    check("가입·동의 단추", raises(ValueError, lambda: go(api)) and api.pressed == [], api.pressed)
    check("다른 앱", raises(ValueError, lambda: go(screen(filled=9), app="mail")))
    j = job()
    for _ in range(3):   # 누른 뒤에 확인 창이 떠서 멈춘 것도 한 번으로 센다
        api = screen(filled=9)
        raw = api.front

        def front(app, raw=raw, api=api):
            if "로그인" in api.pressed:
                raise S.Stop("확인 창")
            return raw(app)
        api.front = front
        raises(S.Stop, lambda: go(api, j=j))
    api = screen(filled=9)
    check("누르고 멈춘 것도 세 번까지", raises(S.Stop, lambda: go(api, j=j)) and api.pressed == [], api.pressed)
    j = job()
    for _ in range(3):
        go(screen(filled=9), j=j)
    api = screen(filled=9)
    check("앞 이름을 바꿔도 같은 사이트", raises(S.Stop, lambda: go(screen(filled=9), "login.example.com", j=j)))
    check("주인이 다른 앞 이름은 다른 사이트", S.base("a.github.io") != S.base("b.github.io") and S.base("a.b.co.kr") == "b.co.kr" and S.base("login.example.com") == "example.com")
    check("넓게 적은 이름", raises(ValueError, lambda: go(screen(url="https://a.co.kr/in", filled=9), "co.kr")))
    check("한 사이트에 세 번까지", raises(S.Stop, lambda: go(api, j=j)) and api.pressed == [], api.pressed)
    json.dump({"perm_level": "auto"}, open(D + "/config.json", "w"))
    time.sleep(2.2)   # 설정은 2초마다 다시 읽는다
    api = screen(filled=9)
    check("Super 가 아니면 안 됨", raises(PermissionError, lambda: go(api)) and api.pressed == [], api.pressed)
    S.Page, S._wait = real, wait


GOT = []
FORM = '<title>%s</title><h1>%s</h1><form method=post action="/in%s">%s<button>%s</button></form>'
USER = '<input name=u autocomplete=username aria-label="아이디">'
PASS = '<input name=p type=password autocomplete="current-password" aria-label="암호">'
PAGES = {"/login": FORM % ("책방 로그인", "책방", "", USER + PASS, "로그인"), "/two": FORM % ("책방 가입", "책방", "", USER + PASS + PASS, "로그인"),
         "/pay": FORM % ("책방 결제", "카드 결제", "", USER + PASS, "로그인"), "/step": FORM % ("책방 로그인", "책방", "?step", USER, "다음")}


class Web(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass

    def out(self, text):
        b = ("<!doctype html><meta charset=utf-8>" + text).encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)

    def do_GET(self): self.out(PAGES.get(self.path, "없음"))

    def do_POST(self):
        d = dict(urllib.parse.parse_qsl(self.rfile.read(int(self.headers["Content-Length"])).decode()))
        if self.path == "/in?step":
            return self.out(PAGES["/login"])
        GOT.append(d)
        self.out("<title>들어옴</title><h1>들어왔어요</h1>" if d.get("p") == "fake-pass-1" else PAGES["/login"])


def real():
    app = sorted(glob.glob(os.path.expanduser("~/Library/Caches/ms-playwright/chromium-*/*/*.app")))[-1]
    mac.APPS["chrome"] = app
    web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Web)
    threading.Thread(target=web.serve_forever, daemon=True).start()
    home, prof, api = "http://127.0.0.1:%d" % web.server_port, D + "/profile", mac._native()

    @contextlib.contextmanager
    def browser(path):
        p = subprocess.Popen([glob.glob(app + "/Contents/MacOS/*")[0], "--user-data-dir=" + prof, "--use-mock-keychain", "--no-first-run", "--no-default-browser-check",
                              "--force-renderer-accessibility", "--window-size=700,500", home + path], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        time.sleep(4)
        page = S.Page(api)
        try:
            yield page, page.app_of(p.pid)
        finally:
            page.close()
            p.terminate()
            p.wait(15)

    def find(page, root, name, role):
        return next(page.keep(n) for n, r, _s, _w in page.walk(root) if r == role and page.name(n) == name)

    print("[3] 진짜 화면: 지어낸 계정을 시험용 브라우저에 저장")
    with browser("/login") as (page, root):
        for name, text in (("아이디", "shopkeeper"), ("암호", "fake-pass-1")):
            with api.cfstr("AXValue") as k, api.cfstr(text) as v:
                api.set(find(page, root, name, "AXTextField"), k, v)
        page.act(find(page, root, "로그인", "AXButton"))
        time.sleep(2)
        page.act(find(page, root, "저장", "AXButton"))
        time.sleep(1.5)
    check("저장함", GOT == [{"u": "shopkeeper", "p": "fake-pass-1"}], GOT)
    for path, want in (("/login", ["로그인"]), ("/step", ["다음", "로그인"])):
        GOT.clear()
        with browser(path):
            j = job()
            try:
                got = S.run(st, j, {"action": "login", "app": "chrome", "site": "127.0.0.1"})
            except (ValueError, PermissionError) as e:
                got = str(e)
        check("%s 에서 단추만 눌러 들어감" % path, isinstance(got, dict) and got["ok"] and got["pressed"] == want and GOT == [{"u": "shopkeeper", "p": "fake-pass-1"}], [got, GOT])
        check("  답과 기록에 계정·암호 없음", "shopkeeper" not in str(got) and "fake-pass" not in str(got) and b"fake-pass" not in open(D + "/plop.db", "rb").read())
    for path in ("/pay", "/two"):
        GOT.clear()
        with browser(path):
            check("%s 는 누르지 않음" % path, raises(S.Stop, lambda: S.run(st, job(), {"action": "login", "app": "chrome", "site": "127.0.0.1"})) and GOT == [], GOT)


rules() if len(sys.argv) < 2 else real()
print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad))
sys.exit(bool(check.bad))
