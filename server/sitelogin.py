# -*- coding: utf-8 -*-
"""저장된 계정으로 로그인 단추 누르기 (super-end-1225, Super 일만): Safari·Chrome 이 이미 저장해 둔 계정을 채우게 하고 로그인 단추를 누른다.

하는 것: 앞에 있는 창의 주소가 부탁한 사이트인지 보고, 암호 칸에 커서를 두고, 브라우저가 내민 계정이 하나면 누르고, 로그인 단추를 누른다.
하지 않는 것: 암호 글자를 읽거나 쳐 넣기(칸이 찼는지는 글자 수로만 안다), 열쇠고리 열기, Mac 암호·Touch ID 창 누르기,
가입·암호 바꾸기 화면, 은행·결제 사이트. 계정 이름은 돌려주지도 적지도 않는다.
"""
import ctypes as c
import os
import re
import time
from contextlib import contextmanager
from urllib.parse import urlsplit

import direct_mac as mac

LOGIN = re.compile(r"^(?:로그인(?:하기)?|sign ?in|log ?in|login)$", re.I)
NEXT = re.compile(r"^(?:계속(?:하기)?|다음|continue|next)$", re.I)
MONEY = re.compile(r"은행|뱅킹|증권|카드사|신용카드|체크카드|결제|송금|bank|paypal|payment|checkout|stripe|brokerage|coinbase|binance|upbit|bithumb|toss|securities|invest|broker|trading|credit ?union|"
                   r"(?:^|[.])(?:chase|schwab|fidelity|robinhood|venmo|wellsfargo|citi|capitalone|americanexpress|discover|vanguard|etrade|revolut|wise|monzo|n26|klarna|"
                   r"kraken|bitget|bybit|okx|kbstar|shinhan|wooribank|hanabank|nonghyup|kebhana|kbanknow|kakaobank|ibk|kiwoom|samsungpop|miraeasset|nhqv|truefriend|"
                   r"hyundaicard|lottecard|bccard|samsungcard|kginicis|inicis|nicepay|kakaopay|naverpay)\.|"
                   r"(?:^|[.-])(?:pay|card|wallet)(?:[.-]|$)|(?:pay|card)\.(?:com|co\.kr|kr)$", re.I)
OTHER = re.compile(r"관리|다른|모든|설정|생성|제안|강력|새 (?:암호|비밀번호)|패스키|QR|신용카드|없음|manage|other|all |settings|suggest|strong|generate|passkey|card", re.I)
SIGNUP = re.compile(r"회원 ?가입|가입하기|계정 ?(?:만들|생성)|(?:암호|비밀번호)를? ?(?:재설정|변경|바꾸|찾기|잊)|새 (?:암호|비밀번호)|"
                    r"sign[ -]?up|register|registration|create (?:an? |your )?(?:\w+ )?account|(?:reset|change|forgot|new|update)[ _-]?(?:your )?password", re.I)
SIGNUP_URL = re.compile(r"sign-?_?up|regist(?:er|ration)|/join\b|create-?_?account|(?:reset|change|forgot|new|update)-?_?(?:password|pw)|password/(?:reset|change|new|edit)|(?:password|pw)-?_?(?:reset|change)", re.I)
SITE = re.compile(r"[a-z0-9](?:[a-z0-9.-]{0,250}[a-z0-9])?")
LOOPBACK = ("127.0.0.1", "localhost", "::1")
PER_SITE, SITES = 3, 3      # 한 일에서 한 사이트에 누르는 횟수, 사이트 수. 틀린 암호로 계정이 잠기지 않게
KEY = "sitelogin:%d"


class Stop(PermissionError):
    """여기부터는 사람이 한다."""


SECOND = set("co com net org or go gov ac edu ne re pe mil hs ms es sc kg".split())   # 나라 이름 앞에 한 칸 더 붙는 것

SHARED = set("github.io gitlab.io vercel.app netlify.app pages.dev workers.dev web.app firebaseapp.com herokuapp.com azurewebsites.net cloudfront.net blogspot.com tistory.com".split())


def base(host):
    """같은 곳인지 볼 이름: a.b.example.co.kr → example.co.kr"""
    p = str(host or "").lower().split(".")
    if ".".join(p[-2:]) in SHARED:   # 앞 이름마다 주인이 다르다
        return ".".join(p)
    return ".".join(p[-3:] if len(p) > 2 and len(p[-1]) == 2 and (p[-2] in SECOND or len(p[-2]) <= 3) else p[-2:])


def allowed(url, site):
    """창의 주소가 부탁한 사이트인가. → 호스트"""
    u = urlsplit(url or "")
    host = (u.hostname or "").lower()
    if not host or not (u.scheme == "https" or (u.scheme == "http" and host in LOOPBACK)):
        raise Stop("안전한 주소(https)가 아니라서 로그인하지 않았어요.")
    if (host != site and not host.endswith("." + site)) or base(host) != base(site):   # site 를 co.kr 처럼 넓게 적은 것도
        raise ValueError("앞에 있는 창은 %s 예요. %s 로그인 화면을 먼저 열어 주세요." % (host, site))
    if MONEY.search(host):
        raise Stop("은행과 결제 사이트에는 로그인하지 않아요.")
    return host


class Page:
    """앞에 있는 브라우저 창 하나. 접근성 나무만 보고 화면 글자는 돌려주지 않는다."""

    def __init__(self, api):
        self.api = api
        cf = c.CDLL("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
        self.length = mac._bind(cf, "CFStringGetLength", mac.L, mac.P)
        self.url_text = mac._bind(cf, "CFURLGetString", mac.P, mac.P)
        self.url_type = mac._bind(cf, "CFURLGetTypeID", c.c_ulong)()
        self.app_of = mac._bind(c.CDLL(mac.AX), "AXUIElementCreateApplication", mac.P, mac.I)
        self.held = []

    def close(self):
        for x in self.held:
            self.api.release(x)
        self.held = []

    def keep(self, node):
        self.held.append(self.api.retain(node))
        return node

    def kids(self, node):
        with self.api.attr(node, "AXChildren") as arr:
            if arr and self.api.type(arr) == self.api.array_type:
                for i in range(min(400, self.api.count(arr))):
                    k = self.api.at(arr, i)
                    if k and self.api.type(k) == self.api.ax_type:
                        yield k

    def name(self, node):
        return (self.api.label(node, "AXTitle") or self.api.label(node, "AXDescription")).strip()

    def url(self, node):
        with self.api.attr(node, "AXURL") as u:
            if not u or self.api.type(u) != self.url_type:
                return ""
            buf = c.create_string_buffer(4096)
            return buf.value.decode("utf-8", "replace") if self.api.string(self.url_text(u), buf, len(buf), mac.UTF8) else ""

    def filled(self, node):
        """칸에 든 글자 수. 글자는 꺼내지 않는다."""
        with self.api.attr(node, "AXValue") as v:
            return self.length(v) if v and self.api.type(v) == self.api.str_type else 0

    def enabled(self, node):
        with self.api.attr(node, "AXEnabled") as e:
            return bool(e and self.api.equal(e, self.api.true))

    def walk(self, node, web=None, depth=0, box=None):
        """(칸, 역할, 갈래, 들어 있는 웹 화면의 주소)를 차례로."""
        box = box or {"n": 6000, "end": time.monotonic() + 6}
        box["n"] -= 1
        if box["n"] < 0 or time.monotonic() > box["end"] or depth > 60:
            return
        role = self.api.label(node, "AXRole")
        if role == "AXMenuBar":
            return
        if role == "AXWebArea":
            web = self.url(node) or web
        yield node, role, self.api.label(node, "AXSubrole"), web
        for k in self.kids(node):
            yield from self.walk(k, web, depth + 1, box)

    def look(self, window):
        """로그인 화면에서 쓸 것만: 주소, 암호 칸, 아이디 칸, 단추, 돈 이야기."""
        got = {"url": "", "secret": [], "text": [], "buttons": [], "money": False, "signup": False}
        for node, role, sub, web in self.walk(window):
            if not web:
                continue
            got["url"] = got["url"] or web
            if role == "AXHeading" or role == "AXWebArea":
                got["money"] = got["money"] or bool(MONEY.search(self.name(node)))
                got["signup"] = got["signup"] or bool(SIGNUP.search(self.name(node)))   # 제목만 본다. 로그인 화면에도 '가입하기' 링크는 있다
            elif sub == "AXSecureTextField" or role == "AXSecureTextField":
                got["secret"].append((self.keep(node), web))
            elif role in ("AXTextField", "AXComboBox"):
                got["text"].append((self.keep(node), web))
            elif role == "AXButton" and (LOGIN.match(self.name(node)) or NEXT.match(self.name(node))):
                got["buttons"].append((self.keep(node), web, self.name(node)))
        return got

    def offers(self, pid, window):
        """브라우저가 내민 저장된 계정들: 웹 화면 밖에 뜬 목록만."""
        app = self.app_of(pid)
        self.held.append(app)
        out = []

        def visit(node, inside, depth, up=()):
            if depth > 30:
                return
            role, sub = self.api.label(node, "AXRole"), self.api.label(node, "AXSubrole")
            if role in ("AXWebArea", "AXMenuBar", "AXToolbar", "AXTabGroup"):
                return
            inside = inside or role in ("AXMenu", "AXPopover") or (role == "AXWindow" and sub != "AXStandardWindow" and not self.api.equal(node, window))
            if inside and role in ("AXMenuItem", "AXButton", "AXCell", "AXRow", "AXOption", "AXStaticText"):   # Chrome 은 줄마다 글자(AXStaticText)만 이름을 갖는다
                n = self.name(node) or (self.shown(node) if role == "AXStaticText" else "")
                if n:
                    if not OTHER.search(n):
                        out.append([self.keep(x) for x in (node, *up[:3])])
                    return
            for k in self.kids(node):
                visit(k, inside, depth + 1, (node, *up))
        visit(app, False, 0)
        return out

    def shown(self, node):
        """목록에 보이는 글자(AXStaticText 만). 입력 칸에는 쓰지 않는다."""
        return self.api.label(node, "AXValue").strip()

    def down(self, pid):
        """커서가 있는 칸에서 아래 화살표: 브라우저가 저장된 계정 목록을 편다. 글자는 치지 않는다."""
        cg, cf = c.CDLL(mac.CG), self.api
        make = mac._bind(cg, "CGEventCreateKeyboardEvent", mac.P, mac.P, c.c_uint16, c.c_bool)
        post = mac._bind(cg, "CGEventPostToPid", None, mac.I, mac.P)
        for d in (True, False):
            e = make(None, 125, d)
            post(pid, e)
            cf.release(e)
            time.sleep(.05)

    def act(self, node, what="AXPress"):
        with self.api.cfstr(what) as k:
            return self.api.press(node, k) == 0

    def focus(self, node):
        with self.api.cfstr("AXFocused") as k:
            return self.api.set(node, k, self.api.true) == 0


class Front:
    """그 브라우저의 앞 창. 다른 앱이 앞에 있어도 된다(화면을 빼앗지 않는다)."""

    def __init__(self, api):
        self.api = api
        self.app_of = mac._bind(c.CDLL(mac.AX), "AXUIElementCreateApplication", mac.P, mac.I)

    def __getattr__(self, name):
        return getattr(self.api, name)

    def pids_of(self, app):
        bases = [mac.APPS[app]] + (["/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app", "/System/Cryptexes/App/System/Applications/Safari.app"] if app == "safari" else [])
        heads = tuple(os.path.realpath(b) + "/Contents/MacOS/" for b in bases)
        ids, path = (mac.I * 8192)(), c.create_string_buffer(4096)
        for pid in ids[:max(0, self.api.pids(ids, c.sizeof(ids)))]:
            if pid > 0 and self.api.proc(pid, path, len(path)) > 0 and os.path.realpath(os.fsdecode(path.value)).startswith(heads):
                yield pid

    @contextmanager
    def front(self, app):
        if not mac.trusted():
            raise PermissionError("Mac 시스템 설정의 %s에서 %s 를 켜야 해요." % (mac.control()["name"], mac.who()["name"]))
        pid = next(self.pids_of(app), None)
        if not pid:
            raise ValueError("브라우저가 켜져 있지 않아요. 로그인 화면을 먼저 열어 주세요.")
        root = self.app_of(pid)
        try:
            self.api.timeout(root, 1.0)
            with self.api.attr(root, "AXFocusedWindow") as focused, self.api.attr(root, "AXMainWindow") as main:
                window = focused or main
                if not window or self.api.type(window) != self.api.ax_type or self.api.label(window, "AXSubrole") != "AXStandardWindow":
                    raise Stop("브라우저에 확인 창이 떠 있어요. 그 창은 누르지 않아요.")
                with self.api.attr(window, "AXSheets") as sheets:
                    if sheets and self.api.type(sheets) == self.api.array_type and self.api.count(sheets):
                        raise Stop("브라우저에 확인 창이 떠 있어요. 그 창은 누르지 않아요.")
                yield pid, window
        finally:
            self.api.release(root)


def _wait(fn, sec):
    end = time.monotonic() + sec
    while time.monotonic() < end:
        v = fn()
        if v:
            return v
        time.sleep(.25)
    return None


def _fill(page, front, field, others):
    """브라우저가 저장된 계정을 채우게 한다. 이미 찼으면 그대로."""
    done = lambda: page.filled(field)   # noqa: E731
    if done():
        return
    for f in [field] + others:
        page.focus(f)
        page.act(f)
        if _wait(done, 1.5):
            return
        with front() as (pid, window):
            got = page.offers(pid, window)
            if not got:
                page.down(pid)
                got = _wait(lambda: page.offers(pid, window), 2) or []
            if len(got) > 1:
                raise Stop("저장된 계정이 여러 개라 어느 것인지 직접 골라 주세요.")
            time.sleep(1 if got else 0)   # 브라우저는 막 뜬 목록을 바로 누르면 못 들은 척한다(잘못 누름 막기)
            for item in got[0] if got else []:   # 글자가 눌리지 않으면 그것을 담은 줄을 누른다
                if page.act(item) and _wait(done, 2):
                    return
    raise Stop("브라우저가 채워 줄 저장된 계정이 없어요.")


def login(api, app, site, count=lambda: None):
    """→ {"site", "steps", "left"}. left: 로그인 화면이 아직 그대로인가. count: 단추를 누르기 바로 앞에 부른다."""
    steps = []

    def front():
        return api.front(app)
    for _ in range(3):   # 아이디 → 다음 → 암호 로 나뉜 화면까지
        page = Page(api)
        try:
            with front() as (_pid, window):
                got = page.look(window)
                host = allowed(got["url"], site)
                if got["money"]:
                    raise Stop("은행과 결제 화면에는 로그인하지 않아요.")
                if len(got["secret"]) > 1 or got["signup"] or SIGNUP_URL.search(urlsplit(got["url"]).path):
                    raise Stop("가입하거나 암호를 바꾸는 화면이라 누르지 않았어요.")
                field = got["secret"][0] if got["secret"] else got["text"][0] if len(got["text"]) == 1 else None
                if not field or not got["buttons"]:
                    if steps:
                        return {"site": host, "steps": steps, "left": False}
                    raise ValueError("이 화면에서 로그인 칸과 단추를 찾지 못했어요.")
                node, web = field
                where = urlsplit(web).hostname or ""
                if base(where) != base(host) or MONEY.search(where):
                    raise Stop("로그인 칸이 다른 곳(%s)의 것이라 누르지 않았어요." % where)
                button = next((b for rx in (LOGIN, NEXT) for b in got["buttons"] if b[1] == web and rx.match(b[2])), None)
                if not button:
                    raise ValueError("이 화면에서 로그인 단추를 찾지 못했어요.")
            _fill(page, front, node, [t for t, w in got["text"] if w == web][:1] if got["secret"] else [])
            with front() as (_pid, window):   # 채우는 사이 다른 창이 앞에 왔거나 다른 곳으로 갔으면 누르지 않는다
                now = page.look(window)
                if now["url"] != got["url"] or not any(api.equal(button[0], b[0]) for b in now["buttons"]):
                    raise ValueError("화면이 바뀌었어요. 다시 확인해 주세요.")
                if not steps:
                    count()   # 누른 뒤에 무엇이 떠서 멈추더라도 센 것은 남는다
                if not page.act(button[0]):
                    raise ValueError("로그인 단추를 누르지 못했어요.")
            steps.append(button[2])

            def moved():
                with front() as (_p, w):
                    x = page.look(w)
                    return x if x["url"] and (x["url"] != got["url"] or len(x["secret"]) != len(got["secret"])) else None
            x = _wait(moved, 8)
            if not x:
                return {"site": host, "steps": steps, "left": True}
            if not x["secret"] and not (len(x["text"]) == 1 and x["buttons"]):
                return {"site": host, "steps": steps, "left": False}
            if got["secret"]:   # 암호까지 냈는데 또 묻는다: 틀렸거나 인증 번호다. 되풀이하지 않는다
                return {"site": host, "steps": steps, "left": True}
        finally:
            page.close()
    return {"site": site, "steps": steps, "left": True}


def run(store, jid, d, front_api=None):
    """plop_mac {action: login, app, site}. 부르는 쪽(direct.mac_control)이 도는 일인지와 단계를 보았다."""
    import lastask
    app, site = d.get("app"), str(d.get("site") or "").strip().lower().rstrip(".")
    if app not in ("safari", "chrome"):
        raise ValueError("Safari 나 Chrome 에서만 할 수 있어요.")
    if not SITE.fullmatch(site) or ("." not in site and site != "localhost"):
        raise ValueError("site 는 developer.apple.com 처럼 사이트 이름만 적어 주세요.")
    if not lastask.on(store, jid):
        raise PermissionError("Super 로 맡긴 일에서만 할 수 있어요.")
    if MONEY.search(site):
        lastask.by_hand(store, jid, site + " 에 로그인하기")
        raise Stop("은행과 결제 사이트에는 로그인하지 않아요. 나머지를 끝까지 하세요. 이 로그인은 마지막 확인에 적어 두었어요.")
    where = base(site)   # 앞 이름만 바꿔 세 번을 넘기지 못하게
    seen = dict(store.get(KEY % int(jid)) or {})
    if seen.get(where, 0) >= PER_SITE or (where not in seen and len(seen) >= SITES):
        lastask.by_hand(store, jid, site + " 에 로그인하기")
        raise Stop("이 일에서 누를 수 있는 횟수를 다 썼어요. 다시 누르지 말고 나머지를 끝까지 하세요. 이 로그인은 마지막 확인에 적어 두었어요.")

    def count():
        seen[where] = seen.get(where, 0) + 1
        store.set(KEY % int(jid), seen)
    try:
        with mac._lock:
            out = login(front_api or Front(mac._native()), app, site, count)
    except Stop as e:
        lastask.by_hand(store, jid, "%s 에 로그인하기 (%s)" % (site, str(e).rstrip(".")))
        raise Stop(str(e) + " 다른 길로 로그인하지 말고 나머지를 끝까지 하세요. 이 로그인은 마지막 확인에 적어 두었어요.")
    _log(store, jid, out["site"], seen.get(where, 0))
    return {"ok": not out["left"], "site": out["site"], "pressed": out["steps"],
            "say": "눌렀지만 아직 로그인 화면이에요. 인증 번호나 Mac 암호가 필요하면 직접 넣지 말고, 나머지를 끝까지 하세요." if out["left"] else "로그인 단추를 눌렀어요. 화면을 다시 확인하세요."}


def _log(store, jid, host, n):
    """권한 기록 한 줄: 사이트 이름과 횟수만."""
    now, j = time.time(), store.job(int(jid)) or {}
    store.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,status,note,blocking,created,decided,cat) VALUES(?,?,?,?,?,0,'allowed',?,0,?,?,'press')",
            (int(jid), "Mac에서 직접", "%s 에 로그인" % host, "저장된 계정을 채우고 로그인 단추를 눌렀어요 · %d번째" % n, (j.get("title") or "plop")[:80],
             "Super: 저장된 계정으로 로그인", now, now))
    store.note(int(jid), "%s 에 저장된 계정으로 로그인했어요 (%d번째)" % (host, n), quiet=True)
