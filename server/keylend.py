"""키 빌려주기 (vault-1210): 일 AI 에게 진짜 키 대신 그 일 전용 가짜 표를 주고, plop 의 문에서 진짜 키로 바꿔 끼운다.

흐름
1. 일 시작: 엔진이 AI 를 띄울 때 env_for() 가 PLOP_VAULT_URL·PLOP_VAULT_TICKET 을 넣는다(빌려줄 키가 있을 때만).
   표(plop_vt_…)는 그 일 하나에만 통하고, 일이 '하는 중'이 아니게 되면 바로 못 쓴다(따로 거두는 걸음이 필요 없음).
2. AI 요청: AI 는 원래 API 주소 대신 $PLOP_VAULT_URL/<키이름>/<원래 경로> 로, 키 자리에 표를 넣어 보낸다.
3. 확인: Mac 안(127.0.0.1)에서 온 것인지, 표가 살아 있는지, 보낸 프로세스가 그 일의 프로세스인지(환경의 표가 같은지),
   키에 '쓸 수 있는 곳'이 정해져 있는지, 이번 달 한도 안인지, 처음 쓰는 것이면 폰 허락(확인 카드)을 받았는지 본다.
4. 바꿔 끼우기: 진짜 키를 정해 둔 자리(Authorization·x-api-key·x-goog-api-key·?key=)에 붙여 그 곳으로 보내고, 답을 그대로 흘려 준다.
   답에 진짜 키가 섞여 있으면 가린다.
5. 기록: 키·일·곳·결과·토큰 수를 data/keybox.db 에 남긴다. 요금은 따로 적지 않는다(일의 요금은 meter.db 하나만 본다).

설치: server.py 가 install(STORE, ROUTES, Bad) 를 부르고, H.route 맨 앞에서 /keybox/use/ 로 오는 요청을 serve(h, method) 로 넘긴다.
"""
from contextlib import suppress
import oops  # c1-1210
import ctypes
import hashlib
import http.client
import json
import os
import re
import secrets
import sqlite3
import ssl
import struct
import subprocess
import threading
import time
from urllib.parse import parse_qsl, quote, urlencode, urlparse

import config
import keybox
import localpeer
import datetime

PREFIX = "/keybox/use/"
TOKEN_RE = re.compile(r"plop_vt_[A-Za-z0-9_-]{20,80}")
TOKEN_LIFE = 12 * 3600
ASK_WAIT = 600                 # 폰 허락을 기다리는 시간(초). 넘으면 이번 요청은 실패
MAX_BODY = 50 * 1024 * 1024
EMPTY_REST = 6 * 3600          # 잔액이 없다고 답한 키는 이만큼 쉰다(plop-credit-1210 과 같은 길이)
HOP = {"connection", "keep-alive", "proxy-authenticate", "proxy-authorization", "te", "trailer", "transfer-encoding",
       "upgrade", "host", "content-length", "accept-encoding"}
AUTH_HEADERS = {"authorization", "x-api-key", "x-goog-api-key", "api-key"}
EMPTY_WORDS = re.compile(r"credit balance|insufficient_quota|billing|quota exceeded|payment required|exceeded your current quota", re.I)
USAGE = {"in": re.compile(r'"(?:prompt_tokens|input_tokens|promptTokenCount)"\s*:\s*(\d+)'),
         "out": re.compile(r'"(?:completion_tokens|output_tokens|candidatesTokenCount)"\s*:\s*(\d+)')}

STORE = None
_lock = threading.Lock()
_tokens = {}                   # 일 번호 -> 표(이 서버가 켜져 있는 동안만 기억, 꺼졌다 켜지면 새 표를 준다)
_said = {}                     # 같은 알림을 자꾸 보내지 않게: 이름 -> 보낸 때
_who = {}                      # (상대 포트) -> (판정, 때). 한 연결에서 여러 번 오면 다시 재지 않음


# ---- 저장소
_ready = set()


def _db():
    p = os.path.join(config.DATA, "keybox.db")
    if p not in _ready:   # 처음 쓸 때 표를 만든다(install 을 거치지 않은 시험·도구에서도)
        _ready.add(p)
        _init()
    c = sqlite3.connect(p, timeout=10)
    c.row_factory = sqlite3.Row
    return c


def _init():
    p = os.path.join(config.DATA, "keybox.db")
    os.makedirs(config.DATA, exist_ok=True)
    _ready.add(p)
    c0 = sqlite3.connect(p, timeout=10)
    with c0 as c:
        c.executescript("""
        CREATE TABLE IF NOT EXISTS tokens(hash TEXT PRIMARY KEY, job INTEGER, created REAL, expires REAL);
        CREATE TABLE IF NOT EXISTS grants(job INTEGER, key TEXT, at REAL, PRIMARY KEY(job, key));
        CREATE TABLE IF NOT EXISTS uses(id INTEGER PRIMARY KEY, at REAL, job INTEGER, key TEXT, host TEXT, path TEXT,
            method TEXT, code INTEGER, tin INTEGER DEFAULT 0, tout INTEGER DEFAULT 0, ms INTEGER DEFAULT 0, note TEXT);
        CREATE INDEX IF NOT EXISTS uses_key_at ON uses(key, at);
        CREATE INDEX IF NOT EXISTS uses_job ON uses(job);
        """)
        with suppress(sqlite3.OperationalError):   # 이미 있는 열
            c.execute("ALTER TABLE grants ADD COLUMN turn INTEGER DEFAULT 0")
    with suppress(OSError):
        os.chmod(p, 0o600)


def _h(tok):
    return hashlib.sha256(tok.encode()).hexdigest()


def _month_start(now=None):
    t = time.localtime(now or time.time())
    return time.mktime((t.tm_year, t.tm_mon, 1, 0, 0, 0, 0, 0, -1))


# ---- 일에게 주는 것
def lendable():
    """빌려줄 수 있는 키: 쓸 수 있는 곳이 정해진 것만."""
    out = []
    for n in keybox.names():
        p = keybox.policy(n) or {}
        if p.get("hosts"):
            out.append((n, p))
    return out


def token_for(job_id):
    with _lock:
        tok = _tokens.get(job_id)
        if tok:
            return tok
        tok = "plop_vt_" + secrets.token_urlsafe(32)
        now = time.time()
        with _db() as c:
            c.execute("INSERT OR REPLACE INTO tokens(hash,job,created,expires) VALUES(?,?,?,?)", (_h(tok), job_id, now, now + TOKEN_LIFE))
            c.execute("DELETE FROM tokens WHERE expires<?", (now - 86400,))
        _tokens[job_id] = tok
        return tok


def base_url():
    try:
        port = int(open(os.path.join(config.DATA, "port")).read().strip())
    except (OSError, ValueError):
        port = 8787
    return "http://127.0.0.1:%d%s" % (port, PREFIX.rstrip("/"))


@oops.give(dict)
def env_for(req):
    """엔진이 AI 를 띄울 때 더할 환경 변수. 빌려줄 키가 없거나, 일이 아니거나, 읽기만 하는 실행이면 빈 것."""
    jid = int(getattr(req, "job_id", 0) or 0)
    if not jid or getattr(req, "tools", "") in ("none", "read") or not lendable():
        return {}
    return {"PLOP_VAULT_URL": base_url(), "PLOP_VAULT_TICKET": token_for(jid)}


def prompt_line():
    """일 지시문 끝에 붙일 한 단락(빌려줄 키가 있을 때만)."""
    keys = lendable()
    if not keys:
        return ""
    lst = ", ".join("%s(%s)" % (n, p["hosts"][0]) for n, p in keys[:8])
    return ("\n\n# 키 보관소\n이 Mac 의 키 보관소에서 빌려 쓸 수 있는 키: %s.\n"
            "- 키 값은 볼 수 없고 볼 필요도 없어요. 그 API 를 부를 땐 주소의 'https://<원래 곳>' 을 '$PLOP_VAULT_URL/<키 이름>' 으로 바꾸고,"
            " 키를 넣는 자리(Authorization: Bearer, x-api-key, x-goog-api-key, ?key=)에 $PLOP_VAULT_TICKET 을 넣어요. 예: "
            "curl \"$PLOP_VAULT_URL/%s/v1/models\" -H \"Authorization: Bearer $PLOP_VAULT_TICKET\"\n"
            "- SDK 는 base_url 을 \"$PLOP_VAULT_URL/<키 이름>\" 으로, api_key 를 $PLOP_VAULT_TICKET 으로 주면 돼요.\n"
            "- 처음 쓸 때 사용자 폰에 허락 카드가 뜨니 답이 올 때까지 기다려요. 보관소에 없는 키를 찾으려고 파일·키체인·환경을 뒤지지 마요."
            % (lst, keys[0][0]))


# ---- 문
def _status_ok(jid):
    try:
        j = STORE.job(jid) if STORE else None
    except Exception:
        j = None
    return bool(j) and j.get("status") == "running"


def job_of(tok):
    if not tok or not TOKEN_RE.fullmatch(tok):
        return None
    with _db() as c:
        r = c.execute("SELECT job, expires FROM tokens WHERE hash=?", (_h(tok),)).fetchone()
    if not r or r["expires"] < time.time():
        return None
    return int(r["job"]) if _status_ok(int(r["job"])) else None


def _token_from(h, qs):
    cands = []
    a = h.headers.get("Authorization") or ""
    if a.lower().startswith("bearer "):
        cands.append(a[7:].strip())
    for k in ("x-api-key", "x-goog-api-key", "api-key", "X-Plop-Token"):
        if h.headers.get(k):
            cands.append(h.headers.get(k).strip())
    for k, v in qs:
        if k == "key":
            cands.append(v)
    for c in cands:
        if TOKEN_RE.fullmatch(c or ""):
            return c
    return None


@oops.give(None)
def _procargs_env(pid):
    """같은 사용자 프로세스의 처음 환경 변수(못 읽으면 None)."""
    libc = ctypes.CDLL(None)
    argmax = ctypes.c_int(0)
    size = ctypes.c_size_t(ctypes.sizeof(argmax))
    if libc.sysctl((ctypes.c_int * 2)(1, 8), 2, ctypes.byref(argmax), ctypes.byref(size), None, 0) != 0:
        return None
    buf = ctypes.create_string_buffer(argmax.value)
    size = ctypes.c_size_t(argmax.value)
    if libc.sysctl((ctypes.c_int * 3)(1, 49, pid), 3, buf, ctypes.byref(size), None, 0) != 0:
        return None
    raw = buf.raw[:size.value]
    argc = struct.unpack("i", raw[:4])[0]
    parts = raw[4:].split(b"\0")
    i = 1
    while i < len(parts) and parts[i] == b"":
        i += 1
    rest = parts[i:]
    env = []
    for s in rest[argc:]:
        if not s:
            break
        env.append(s.decode("utf-8", "replace"))
    return env


def _caller_ok(h, tok):
    """보낸 프로세스의 환경에 다른 표가 들어 있으면(남의 일 표를 훔쳐 씀) 막는다. 알 수 없으면 통과(기록만)."""
    port = h.client_address[1]
    hit = _who.get(port)
    if hit and time.time() - hit[1] < 30:
        return hit[0]
    verdict = (True, "모름")
    with oops.quiet():
        # curl·sh 같은 macOS 기본 프로그램은 환경을 보여 주지 않으니, 보이는 조상(대개 그 일의 AI 프로세스)까지 거슬러 올라간다
        cur = localpeer.peer_pid(port, h.server.server_address[1]) or 0
        for _ in range(6):
            if cur <= 1 or cur == os.getpid():
                break
            env = _procargs_env(cur) or []
            mine = [e.split("=", 1)[1] for e in env if e.startswith("PLOP_VAULT_TICKET=")]
            if mine:
                verdict = (True, "같은 일") if mine[0] == tok else (False, "다른 일의 표")
                break
            cur = localpeer.parent(cur) or 0
    _who[port] = (verdict, time.time())
    if len(_who) > 500:
        _who.clear()
    return verdict


def _say_once(name, title, text, every=3600, level=3):
    now = time.time()
    if now - _said.get(name, 0) < every:
        return
    _said[name] = now
    with oops.quiet():
        STORE.notify("alert", title, text, {"level": level, "open": "keys", "nid": "key-" + name})


def month_uses(key):
    with _db() as c:
        r = c.execute("SELECT COUNT(*) n, SUM(tin) i, SUM(tout) o FROM uses WHERE key=? AND at>=? AND code<500 AND code>0",
                      (key, _month_start())).fetchone()
    return {"n": int(r["n"] or 0), "tin": int(r["i"] or 0), "tout": int(r["o"] or 0)}


def _turn(jid):
    """사용자가 이어 시킨 차례 번호. 빌려준 허락은 그 차례가 끝날 때까지라, 끝난 일에 이어 시키면 다시 묻는다."""
    import store
    return store.Store.user_turn(STORE.job(jid))


def _granted(jid, key):
    with _db() as c:
        return bool(c.execute("SELECT 1 FROM grants WHERE job=? AND key=? AND turn=?", (jid, key, _turn(jid))).fetchone())


def _job_label(jid):
    """폰 카드에 쓸 이름: 줄(목표) 이름이 있으면 그것, 없으면 일 이름."""
    try:
        j = STORE.job(jid) or {}
    except Exception:
        j = {}
    for k in ("thread_title", "line_title", "goal"):
        if j.get(k):
            return str(j[k])[:40]
    try:
        aj = STORE.ask_job(jid) or {}
        return str(aj.get("title") or j.get("title") or "일")[:40]
    except Exception:
        return str(j.get("title") or "일")[:40]


def _passed(h):
    """바깥으로 그대로 넘기는 머리말."""
    return {k: v for k, v in h.headers.items() if not (k.lower() in HOP or k.lower() in AUTH_HEADERS or k.lower().startswith(("x-plop-", "cf-")) or k.lower() == "x-forwarded-for")}


def _extra(h):
    """허락할 요청에 함께 묶는 머리말: 늘 붙는 것만 빼고."""
    return sorted("%s: %s" % (k.lower(), v) for k, v in _passed(h).items() if k.lower() not in ("user-agent", "accept", "accept-encoding", "content-length", "host"))


def _plain(qs, body, extra=()):
    """마지막 카드에 보일, 머리말과 주소 뒤 물음과 보내는 글. 글이 아니면 크기와 지문."""
    out = list(extra) + ["%s=%s" % (k, v) for k, v in qs if not TOKEN_RE.fullmatch(v or "")]
    if body:
        try:
            out.append(body.decode("utf-8"))
        except UnicodeDecodeError:
            out.append("글이 아닌 자료 %d바이트 (지문 %s)" % (len(body), hashlib.sha256(body).hexdigest()[:16]))
    return "\n".join(out)


def _ask(jid, key, host, method, path, pol, sent="", show=""):
    """폰 허락. 돌려주는 것: (허락했나, 까닭). sent: 주소 뒤 물음과 보내는 글의 지문. show: 그것을 사람이 읽을 글로."""
    import lastask
    if lastask.on(STORE, jid):   # super-end-1225 하는 동안 묻지 않고 마지막 카드로. 그 요청 하나만 허락된다
        ti = {"key": key, "host": host, "method": method, "path": path, "sent": sent}
        if lastask.take(STORE, jid, "키", ti, "/"):
            return True, ""
        return False, lastask.defer(STORE, jid, "키", ti, "/", "%s 키를 빌려줄까요?" % key, "%s %s%s" % (method, host, path[:120]),
                                    "%s https://%s%s\n%s" % (method, host, path, show), out=True, redo="앞서 막힌 바로 그 요청(%s https://%s%s, 보내는 글까지 같게)" % (method, host, path))
    label = _job_label(jid)
    what = "%s %s%s" % (method, host, path[:120])
    more = {"say": "'%s'이 %s 키로 %s 에 요청을 보내려 해요." % (label, key, host),
            "does": ["키 값은 AI 에게 보이지 않고 plop 이 대신 붙여 보내요.", "보내는 곳: %s" % host],
            "if_yes": "이번만" if pol.get("ask") == "once" else "이 일이 끝날 때까지 %s 키를 빌려 써요." % key,
            "if_no": "이 요청은 실패하고, AI 는 키 없이 할 수 있는 길로 이어 가요.",
            "detail": what, "key": key}
    aid = STORE.add_ask("키", "%s 키를 빌려줄까요" % key, what, label, job_id=jid, timeout=ASK_WAIT, cat="secret",
                        why="키 보관소의 키를 이 일에서 처음 써요." if pol.get("ask") != "once" else "이 키는 쓸 때마다 묻도록 해 두었어요.",
                        more=more)
    a = STORE.wait_ask(aid, ASK_WAIT + 5) or {}
    if a.get("status") != "allowed":
        return False, "폰에서 허락하지 않았어요" if a.get("status") == "denied" else "허락 답을 기다리다 시간이 지났어요"
    note = str(a.get("note") or "")
    if note == "always":
        keybox.set_policy(key, ask="always")
    elif pol.get("ask") != "once" and note != "once":
        with _db() as c:
            c.execute("INSERT OR REPLACE INTO grants(job,key,at,turn) VALUES(?,?,?,?)", (jid, key, time.time(), _turn(jid)))
    return True, ""


def _fail(h, code, msg):
    h.close_connection = True
    body = json.dumps({"ok": False, "error": msg, "from": "plop 키 보관소"}, ensure_ascii=False).encode()
    h.send_response(code)
    h.send_header("Content-Type", "application/json; charset=utf-8")
    h.send_header("Content-Length", str(len(body)))
    h.end_headers()
    if h.command != "HEAD":
        h.wfile.write(body)


def _record(jid, key, host, path, method, code, tin=0, tout=0, ms=0, note=""):
    with oops.quiet():
        with _db() as c:
            c.execute("INSERT INTO uses(at,job,key,host,path,method,code,tin,tout,ms,note) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
                      (time.time(), jid, key, host, path[:200], method, code, tin, tout, ms, note[:120]))


def _read_body(h):
    if (h.headers.get("Transfer-Encoding") or "").lower() == "chunked":
        out = b""
        while True:
            line = h.rfile.readline(1024).strip()
            n = int(line.split(b";")[0] or b"0", 16)
            if n == 0:
                h.rfile.readline(1024)
                return out
            out += h.rfile.read(n)
            h.rfile.read(2)
            if len(out) > MAX_BODY:
                raise ValueError("too big")
    n = int(h.headers.get("Content-Length") or 0)
    if n > MAX_BODY:
        raise ValueError("too big")
    return h.rfile.read(n) if n else b""


def serve(h, method):
    """/keybox/use/<키>/<경로> 를 받아 진짜 키로 바꿔 끼워 보낸다. 늘 스스로 답을 쓴다."""
    u = urlparse(h.path)
    rest = u.path[len(PREFIX):]
    key, _, tail = rest.partition("/")
    path = "/" + tail
    qs = parse_qsl(u.query, keep_blank_values=True)
    if h.via_tunnel() or h.client_address[0] not in ("127.0.0.1", "::1"):
        return _fail(h, 403, "키 빌려주기는 이 Mac 안에서 도는 일만 쓸 수 있어요.")
    tok = _token_from(h, qs)
    jid = job_of(tok)
    if not jid:
        return _fail(h, 401, "빌린 표가 없거나 끝났어요. plop 의 일 안에서 $PLOP_VAULT_TICKET 을 써 주세요.")
    pol = keybox.policy(key)
    if not pol:
        return _fail(h, 404, "키 보관소에 '%s' 키가 없어요." % key[:40])
    hosts = pol.get("hosts") or []
    if not hosts:
        return _fail(h, 403, "'%s' 키는 쓸 수 있는 곳이 정해지지 않아 빌려줄 수 없어요." % key)
    host = h.headers.get("X-Plop-Host", "").strip().lower() or hosts[0]
    if host not in hosts:
        _record(jid, key, host, path, method, 0, note="정해 두지 않은 곳")
        _say_once("host-%s-%s" % (key, host), "키를 정해 두지 않은 곳으로 보내려 해서 막았어요",
                  "%s 키 → %s ('%s')" % (key, host, _job_label(jid)), every=600)
        return _fail(h, 403, "'%s' 키는 %s 에만 쓸 수 있어요." % (key, ", ".join(hosts)))
    ok, why = _caller_ok(h, tok)
    if not ok:
        _record(jid, key, host, path, method, 0, note=why)
        return _fail(h, 403, "이 표는 다른 일의 것이에요.")
    if pol.get("empty_at") and time.time() - float(pol["empty_at"]) < EMPTY_REST:
        return _fail(h, 402, "'%s' 키는 잔액이 없다는 답을 받아 잠시 쉬고 있어요." % key)
    lim = int(pol.get("limit") or 0)
    if lim and month_uses(key)["n"] >= lim:
        _say_once("limit-" + key, "%s 키가 이번 달 한도에 닿았어요" % key, "한도 %d번. 키 보관소에서 한도를 바꿀 수 있어요." % lim, every=86400)
        return _fail(h, 429, "'%s' 키가 이번 달 한도(%d번)에 닿았어요." % (key, lim))
    ask, body = pol.get("ask") or "job", None
    if ask == "once" or (ask == "job" and not _granted(jid, key)):
        try:   # super-end-1225 무엇을 보내는지까지 견주려고 먼저 읽는다
            body = _read_body(h)
        except (ValueError, OSError):
            return _fail(h, 413, "보내는 글이 너무 커요.")
        extra = _extra(h)
        sent = hashlib.sha256(json.dumps([sorted(x for x in qs if not TOKEN_RE.fullmatch(x[1] or "")), extra]).encode() + b"\0" + (body or b"")).hexdigest()
        yes, why = _ask(jid, key, host, method, path, pol, sent, _plain(qs, body, extra))
        if not yes:
            _record(jid, key, host, path, method, 0, note=why)
            return _fail(h, 403, why)
    real = keybox.get(key)
    if not real:
        if keybox.locked_since():
            _say_once("locked", "Mac 에 로그인하면 이어서 해요", "키체인이 잠겨 있어 키가 필요한 일만 잠시 쉬어요.", every=6 * 3600, level=2)
            return _fail(h, 503, "Mac 키체인이 잠겨 있어요. Mac 에 로그인하면 이어서 돼요.")
        return _fail(h, 503, "키 보관소에서 키를 꺼내지 못했어요.")
    try:
        body = _read_body(h) if body is None else body
    except (ValueError, OSError):
        return _fail(h, 413, "보내는 글이 너무 커요.")
    return _forward(h, method, jid, key, host, path, qs, body, real, pol)


def _forward(h, method, jid, key, host, path, qs, body, real, pol):
    auth = pol.get("auth") or keybox.guess_auth([host])
    qs2 = [(k, v) for k, v in qs if not (k == "key" and TOKEN_RE.fullmatch(v or ""))]
    if auth == "query-key":
        qs2.append(("key", real))
    url = quote(path, safe="/:@-._~!$&'()*+,;=%") + ("?" + urlencode(qs2) if qs2 else "")
    hdr = _passed(h)
    hdr["Host"] = host
    hdr["Accept-Encoding"] = "identity"
    if auth == "bearer":
        hdr["Authorization"] = "Bearer " + real
    elif auth in ("x-api-key", "x-goog-api-key"):
        hdr[auth] = real
    if body or method in ("POST", "PUT", "PATCH"):
        hdr["Content-Length"] = str(len(body))
    t0 = time.time()
    tail = b""
    code = 0
    try:
        test = os.environ.get("PLOP_KEYLEND_TEST_UPSTREAM") if os.environ.get("PLOP_KEYBOX_STORE") else None
        if test:   # 시험 때만(가짜 보관소일 때): 바깥 대신 가짜 곳으로
            conn = http.client.HTTPConnection(test.split(":")[0], int(test.split(":")[1]), timeout=60)
        else:
            conn = http.client.HTTPSConnection(host, 443, timeout=600, context=ssl.create_default_context())
        conn.request(method, url, body=body if body else None, headers=hdr)
        res = conn.getresponse()
        code = res.status
        h.send_response(res.status, res.reason)
        for k, v in res.getheaders():
            if k.lower() in HOP:
                continue
            h.send_header(k, v.replace(real, "[plop 보관 키]"))
        h.send_header("Transfer-Encoding", "chunked")
        h.send_header("X-Plop-Key", key)
        h.end_headers()
        while method != "HEAD":
            chunk = res.read1(65536) if hasattr(res, "read1") else res.read(65536)
            if not chunk:
                break
            chunk = chunk.replace(real.encode(), b"[plop key]")
            tail = (tail + chunk)[-262144:]
            h.wfile.write(b"%x\r\n%s\r\n" % (len(chunk), chunk))
            h.wfile.flush()
        if method != "HEAD":
            h.wfile.write(b"0\r\n\r\n")
        conn.close()
    except (BrokenPipeError, ConnectionResetError):
        pass
    except Exception as e:
        if not code:
            _record(jid, key, host, path, method, 0, ms=int((time.time() - t0) * 1000), note="보내기 실패 " + type(e).__name__)
            return _fail(h, 502, "%s 에 닿지 못했어요." % host)
    finally:
        h.close_connection = True
    text = tail.decode("utf-8", "replace")
    tin = max([int(x) for x in USAGE["in"].findall(text)] or [0])
    tout = max([int(x) for x in USAGE["out"].findall(text)] or [0])
    note = ""
    if code in (400, 402, 403, 429) and EMPTY_WORDS.search(text):
        note = "잔액 없음"
        _mark_empty(key)
    _record(jid, key, host, path, method, code, tin, tout, int((time.time() - t0) * 1000), note)
    return None


def _mark_empty(key):
    with oops.quiet():
        d = keybox._load()
        if isinstance(d.get(key), dict):
            d[key]["empty_at"] = time.time()
            keybox._save(d)
    _say_once("empty-" + key, "%s 키 잔액이 없대요" % key, "6시간 쉬었다가 다시 써 봐요. 그동안 이 키가 필요한 일은 다른 길로 가요.", every=EMPTY_REST)


# ---- 화면에 보일 것
def job_summary(jid):
    """일 결과 화면 맨 아래 한 줄: 빌린 키·쓴 횟수. 쓴 적 없으면 None."""
    try:
        with _db() as c:
            rows = c.execute("SELECT key, COUNT(*) n, SUM(code>0 AND code<400) ok FROM uses WHERE job=? GROUP BY key", (jid,)).fetchall()
    except Exception:
        return None
    if not rows:
        return None
    n = sum(int(r["n"]) for r in rows)
    keys = [r["key"] for r in rows]
    return {"keys": keys, "count": n, "line": "빌린 키 %d개(%s) · %d번" % (len(keys), ", ".join(keys[:3]), n)}


def key_stats():
    """키 화면: 이번 달 쓴 횟수·토큰, 최근 쓴 일 5개."""
    out = {}
    for n in keybox.names():
        m = month_uses(n)
        try:
            with _db() as c:
                rec = c.execute("SELECT job, MAX(at) at, COUNT(*) n FROM uses WHERE key=? GROUP BY job ORDER BY at DESC LIMIT 5", (n,)).fetchall()
        except Exception:
            rec = []
        recent = []
        for r in rec:
            recent.append({"job": r["job"], "title": _job_label(r["job"]) if STORE else "", "at": r["at"], "n": r["n"]})
        out[n] = {"month": m, "recent": recent}
        out[n]["last"] = _last_line(n, recent)   # 230-1211
        try:   # 잔액 없음으로 쉬는 중이면 언제까지
            ea = float((keybox._load().get(n) or {}).get("empty_at") or 0)
        except (TypeError, ValueError):
            ea = 0
        if ea and ea + EMPTY_REST > time.time():
            out[n]["paused_until"] = ea + EMPTY_REST
    return out


def _when(at):
    """'오늘 14:05'·'어제 14:05'·'12월 3일 14:05'."""
    lt, now = time.localtime(at), time.localtime()
    hm = "%02d:%02d" % (lt.tm_hour, lt.tm_min)
    d = (datetime.date(*now[:3]) - datetime.date(*lt[:3])).days
    if d == 0:
        return "오늘 " + hm
    if d == 1:
        return "어제 " + hm
    return "%d월 %d일 %s" % (lt.tm_mon, lt.tm_mday, hm)


def _last_line(name, recent):
    """키 화면 한 줄(230-1211): 마지막으로 쓴 때와 그때 쓴 일. 일 밖(plop 안)에서 쓴 것이 더 늦으면 때만."""
    try:
        used = float((keybox.policy(name) or {}).get("used") or 0)
    except (TypeError, ValueError):
        used = 0
    at = float(recent[0]["at"] or 0) if recent else 0
    if not (used or at):
        return {"at": None, "say": "아직 쓴 적 없어요"}
    if at and at >= used - 120:
        t = recent[0].get("title") or "일 %s" % recent[0]["job"]
        return {"at": at, "job": recent[0]["job"], "title": t, "say": "마지막 %s · %s" % (_when(at), t)}
    return {"at": used, "say": "마지막 %s" % _when(used)}


# 958-1211 키 시험: 곳마다 해가 없는 읽기 한 번(모델 목록·내 계정)
PROBE = {
    "api.anthropic.com": "/v1/models",
    "api.openai.com": "/v1/models",
    "generativelanguage.googleapis.com": "/v1beta/models",
    "api.github.com": "/user",
    "api.mistral.ai": "/v1/models",
    "api.groq.com": "/openai/v1/models",
    "openrouter.ai": "/api/v1/key",
    "api.deepseek.com": "/models",
    "api.x.ai": "/v1/models",
    "api.telegram.org": "/bot{}/getMe",
}
NAME_HOST = (("gemini", "generativelanguage.googleapis.com"), ("google", "generativelanguage.googleapis.com"),
             ("claude", "api.anthropic.com"), ("anthropic", "api.anthropic.com"), ("openai", "api.openai.com"),
             ("gpt", "api.openai.com"), ("github", "api.github.com"), ("telegram", "api.telegram.org"),
             ("openrouter", "openrouter.ai"), ("mistral", "api.mistral.ai"), ("groq", "api.groq.com"))
TEST_EVERY = 10
_TEST_AT = {}


def _tested(name, ok, host, say, code=0):
    rec = {"at": time.time(), "ok": ok, "host": host, "say": say, "code": int(code or 0)}
    with keybox._lock:
        d = keybox._load()
        if isinstance(d.get(name), dict):
            d[name]["tested"] = rec
            keybox._save(d)
    return rec


def _get_with(name, real, pol, host, path, guessed):
    """use2-1211: 키 하나로 그 곳에 GET 한 번 (키 시험·잔액이 함께 씀). → (코드, 글)"""
    auth = keybox.guess_auth([host]) if guessed else (pol.get("auth") or keybox.guess_auth([host]))
    hdr = {"Host": host, "User-Agent": "plop", "Accept": "application/json", "Accept-Encoding": "identity"}
    if "{}" in path:
        path = path.format(quote(real, safe=":"))
    elif auth == "query-key":
        path += "?key=" + quote(real, safe="")
    elif auth == "bearer":
        hdr["Authorization"] = "Bearer " + real
    elif auth in ("x-api-key", "x-goog-api-key"):
        hdr[auth] = real
    if host == "api.anthropic.com":
        hdr["anthropic-version"] = "2023-06-01"
    test = os.environ.get("PLOP_KEYLEND_TEST_UPSTREAM") if os.environ.get("PLOP_KEYBOX_STORE") else None
    if test:   # 시험 때만(가짜 보관소일 때): 바깥 대신 가짜 곳으로
        conn = http.client.HTTPConnection(test.split(":")[0], int(test.split(":")[1]), timeout=15)
    else:
        conn = http.client.HTTPSConnection(host, 443, timeout=15, context=ssl.create_default_context())
    conn.request("GET", path, headers=hdr)
    res = conn.getresponse()
    code, text = res.status, res.read(4096).decode("utf-8", "replace")
    conn.close()
    return code, text


# use2-1211(398) 선불 잔액: 곳마다 해가 없는 읽기 한 번
BALANCE = {"openrouter.ai": "/api/v1/credits", "api.deepseek.com": "/user/balance"}
BALANCE_EVERY = 6 * 3600


def _hosts_of(name, pol):
    hosts = list(pol.get("hosts") or [])
    if not hosts:
        low = name.lower()
        hosts = [h for w, h in NAME_HOST if w in low][:1] + [h for h in BALANCE if h.split(".")[-2] in low][:1]
    return hosts


def _parse_balance(host, d):
    if host == "openrouter.ai":
        x = d.get("data") or {}
        return float(x.get("total_credits") or 0) - float(x.get("total_usage") or 0), "$"
    if host == "api.deepseek.com":
        infos = d.get("balance_infos") or []
        b = next((i for i in infos if i.get("currency") == "USD"), infos[0] if infos else None)
        if not b:
            return None, ""
        return float(b.get("total_balance") or 0), {"USD": "$", "CNY": "¥"}.get(b.get("currency"), b.get("currency") or "")
    return None, ""


@oops.give(2.0)
def low_balance():
    return float(((config.get().get("usage") or {}).get("low_balance")) or 2)


def key_balance(name):
    """키 하나의 남은 돈을 한 번 읽어 키 목록에 적는다. 잔액을 알 수 없는 곳이면 None. 값은 남기지 않는다."""
    pol = keybox.policy(name) or {}
    host = next((h for h in _hosts_of(name, pol) if h in BALANCE), None)
    if not host:
        return None
    rec = {"at": time.time(), "host": host}
    try:
        real = keybox._store_get(name)
        if not real:
            raise keybox.KeyboxError("키를 꺼내지 못했어요.")
        code, text = _get_with(name, real, pol, host, BALANCE[host], not pol.get("hosts"))
        if 200 <= code < 300:
            left, unit = _parse_balance(host, json.loads(text or "{}"))
            if left is None:
                rec.update(ok=False, say="잔액 글을 읽지 못했어요.")
            else:
                rec.update(ok=True, left=round(left, 2), unit=unit)
        else:
            rec.update(ok=False, say="%s 에서 잔액을 알려 주지 않았어요(%d)." % (host, code))
    except Exception as e:
        rec.update(ok=False, say="잔액을 읽지 못했어요(%s)." % type(e).__name__)
    with keybox._lock:
        d = keybox._load()
        if isinstance(d.get(name), dict):
            d[name]["balance"] = rec
            keybox._save(d)
    return rec


def refresh_balances(force=False):
    for n in keybox.names():
        pol = keybox.policy(n) or {}
        if not any(h in BALANCE for h in _hosts_of(n, pol)):
            continue
        b = pol.get("balance") or {}
        if force or time.time() - float(b.get("at") or 0) > BALANCE_EVERY:
            key_balance(n)


def balances():
    """state.usage.balances: [{key, host, left, unit, at, low}]"""
    out, lim = [], low_balance()
    for n in keybox.names():
        b = (keybox.policy(n) or {}).get("balance")
        if isinstance(b, dict) and b.get("ok"):
            out.append({"key": n, "host": b.get("host"), "left": b.get("left"), "unit": b.get("unit") or "",
                        "at": b.get("at"), "low": float(b.get("left") or 0) < lim})
    return out


def balance_problems():
    """diag.EXTRA: 모자란 잔액은 문제 줄 하나씩."""
    return [{"id": "balance:%s" % b["key"], "kind": "money", "name": b["key"],
             "say": "%s 남은 돈이 %s%s 이에요. 곧 그 AI 를 못 쓸 수 있어요." % (b["key"], b["unit"], b["left"])} for b in balances() if b["low"]]


def test_key(name):
    """키가 맞는지 한 번 물어본다(958-1211). 값은 답에도 기록에도 남기지 않고, '쓴 때'도 바꾸지 않는다."""
    name = str(name or "")
    pol = keybox.policy(name)
    if not pol:
        raise keybox.KeyboxError("그 이름의 키가 없어요.")
    now = time.time()
    if now - _TEST_AT.get(name, 0) < TEST_EVERY:
        raise keybox.KeyboxError("방금 시험했어요. 10초 뒤에 다시 해 주세요.")
    _TEST_AT[name] = now
    hosts = list(pol.get("hosts") or [])
    guessed = not hosts
    if guessed:   # 쓸 곳을 안 적은 옛 키: 이름으로 짐작(gemini·claude 처럼)
        low = name.lower()
        hosts = [h for w, h in NAME_HOST if w in low][:1]
    if not hosts:
        return _tested(name, None, "", "쓸 곳 주소가 없어 시험할 수 없어요. 쓸 곳을 먼저 적어 주세요.")
    host = next((x for x in hosts if x in PROBE), hosts[0])
    try:
        real = keybox._store_get(name)   # keybox.get 은 '마지막 쓴 때'를 바꾸니 바로 꺼냄
    except keybox.KeyboxError as e:
        return _tested(name, False, host, str(e))
    if not real:
        return _tested(name, False, host, "키 보관소에서 키를 꺼내지 못했어요.")
    code, text = 0, ""
    try:   # use2-1211 잔액 읽기와 같은 길(_get_with)
        code, text = _get_with(name, real, pol, host, PROBE.get(host, "/"), guessed)
    except Exception as e:
        return _tested(name, False, host, "%s 에 닿지 못했어요(%s)." % (host, type(e).__name__))
    known = host in PROBE
    low = text.lower()
    if 200 <= code < 300:
        ok, say = True, "맞는 키예요. 방금 %s 에서 확인했어요." % host
    elif code in (401, 403) or (code == 400 and "invalid" in low and ("api key" in low or "api_key" in low)):
        ok = False
        say = ("%s 에서 이 키를 받지 않았어요. 값이 틀렸거나 지워진 키예요." if known else
               "%s 에서 이 키를 받지 않았어요. 값이 틀렸거나, 이 곳은 다른 주소로 확인해야 할 수 있어요.") % host
    elif code in (402, 429) or any(w in low for w in ("credit", "quota", "balance")):
        ok, say = True, "키는 맞지만 %s 에서 잔액이나 한도가 남지 않았다고 해요." % host
    elif not known and code < 500:
        ok, say = None, "%s 에 닿았어요. 이 곳은 키를 확인할 주소를 몰라 연결만 봤어요." % host
    else:
        ok, say = False, "%s 에서 지금 답을 못 해요(%d). 잠시 뒤 다시 해 봐요." % (host, code)
    return _tested(name, ok, host, say, code)


PAGE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "web", "keys.html")


def _page(h, qs):
    """Mac 에서 키를 맡기고 고치는 화면(/internal/keybox/page, 이 Mac 에서만 열림)."""
    try:
        with open(PAGE, "rb") as f:
            data = f.read()
    except OSError:
        raise _BAD(404, "키 보관소 화면 파일이 없어요.")
    h.send_response(200)
    h.send_header("Content-Type", "text/html; charset=utf-8")
    h.send_header("Content-Length", str(len(data)))
    h.send_header("Cache-Control", "no-store")
    h.end_headers()
    h.wfile.write(data)
    return None


_BAD = Exception


def install(store, routes, bad):
    global STORE, _BAD
    STORE = store
    _BAD = bad
    routes[0:0] = [(r"/internal/keybox/page", "GET", _page)]
    _init()
