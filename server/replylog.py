"""누가 눌렀는지 남기기 (replylog.py, 2026-12-01).

확인 카드 허용·거절, 물음에 답하기, 일 취소·이어 맡기기처럼 '사람이 누른 것'으로 보이는 쓰기 요청마다
언제·어느 기기(앱 증표 앞 6자리 또는 로그인한 사람, 맥 안쪽인지)·어떤 프로그램(User-Agent, 화면 종류)으로
무엇을 골랐는지 data/replylog.db 에 한 줄씩 남긴다. 결과 글이나 긴 글은 남기지 않는다(앞 40자까지만).

보기: GET /replylog?n=50  (맥 안쪽이나 로그인된 통로에서만, 다른 주소와 같은 문지기)
붙이기: server.py 에서  import replylog; replylog.install(sys.modules[__name__])
"""
import oops  # c1-1210
import os
import re
import sqlite3
import threading
import time

KEEP_DAYS = 90
SKIP = re.compile(r"^/(internal/|agent/typing$|msg/read$|jobs/\d+/seen$|order$)")
APP_HEADERS = ("X-Plop-Client", "X-Plop-Screen", "X-Plop-Device", "X-Plop-App", "X-Client")
SMALL = 40

_lock = threading.Lock()
_db = None


def _open(path):
    db = sqlite3.connect(path, check_same_thread=False, isolation_level=None)
    db.execute("PRAGMA journal_mode=WAL")
    db.execute("""CREATE TABLE IF NOT EXISTS replies(
        id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, method TEXT, path TEXT, code INTEGER,
        via TEXT, ip TEXT, who TEXT, ua TEXT, app TEXT, screen TEXT, pick TEXT)""")
    db.execute("CREATE INDEX IF NOT EXISTS replies_at ON replies(at)")
    try:
        os.chmod(path, 0o600)
    except OSError:
        pass
    return db


def _short(v):
    if isinstance(v, bool) or v is None or isinstance(v, (int, float)):
        return v
    if isinstance(v, str):
        v = v.replace("\n", " ").strip()
        return v[:SMALL] + ("…" if len(v) > SMALL else "")
    if isinstance(v, list):
        return "[%d개]" % len(v)
    if isinstance(v, dict):
        return "{%s}" % ",".join(sorted(v)[:6])
    return type(v).__name__


def pick_of(body):
    """고른 것만 짧게. allow/option/remember 같은 작은 값은 그대로, 글은 40자."""
    if not isinstance(body, dict) or not body:
        return ""
    keys = ("allow", "remember", "option", "text", "note", "pick", "action", "on", "mode", "value", "id", "ids")
    out = []
    for k in keys:
        if k in body:   # 사람이 쓴 글은 길이만: 학생 이름 같은 글이 90일 남던 것(12-17 점검 중간)
            v = body[k]
            out.append("%s=%s" % (k, ("%d자" % len(v)) if k in ("text", "note") and isinstance(v, str) else _short(v)))
    rest = [k for k in sorted(body) if k not in keys]
    if rest:
        out.append("+" + ",".join(rest[:8]))
    return " ".join(out)[:300]


def _mask(who):
    if who.startswith("email:"):
        name, _, dom = who[6:].partition("@")
        return "email:%s***@%s" % (name[:2], dom)
    return who


def who_of(handler):
    """(via, ip, who). via: local(맥 안쪽) | lan | tunnel | relay(계정 서버 중계)."""
    h = handler.headers
    ip = h.get("Cf-Connecting-Ip") or (h.get("X-Forwarded-For") or "").split(",")[0].strip() or handler.client_address[0]
    tunnel = bool(h.get("Cf-Connecting-Ip") or h.get("X-Forwarded-For") or h.get("Cf-Ray"))
    if not tunnel:
        return ("local" if handler.client_address[0] in ("127.0.0.1", "::1") else "lan"), ip, ""
    try:
        import link
        if link.is_link(h):
            return h.get("X-Plop-Via") or "link", ip, h.get("X-Plop-Device") or ""
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        import account
        if account.is_relay(h):
            return "relay", ip, "account"
    except Exception as _oops_e:
        oops.note(_oops_e)
    who = ""
    try:
        import access_guard
        ok, who, why = access_guard.check(h)
        who = _mask(who or "") or ("?" + (why or ""))
    except Exception as e:
        who = "?" + type(e).__name__
    return "tunnel", ip, who


def screen_of(h):
    """어떤 화면에서 왔는지 짐작: 앱이 보낸 머리말이 있으면 그것, 없으면 브라우저 여부와 Referer 경로."""
    s = h.get("X-Plop-Screen")
    if s:
        return s[:60]
    if h.get("Sec-Fetch-Mode") or h.get("Origin"):
        ref = h.get("Referer") or ""
        return "web" + ((":" + re.sub(r"^https?://[^/]+", "", ref).split("?")[0][:40]) if ref else "")
    return ""


def record(path_db, handler, method, path, code, body):
    global _db
    h = handler.headers
    via, ip, who = who_of(handler)
    app = " ".join("%s=%s" % (k[2:] if k.startswith("X-") else k, (h.get(k) or "")[:40]) for k in APP_HEADERS if h.get(k))
    row = (time.time(), method, path[:160], code, via, ip[:64], who[:80], (h.get("User-Agent") or "")[:200], app[:200],
           screen_of(h), pick_of(body))
    with _lock:
        if _db is None:
            _db = _open(path_db)
        _db.execute("INSERT INTO replies(at,method,path,code,via,ip,who,ua,app,screen,pick) VALUES(?,?,?,?,?,?,?,?,?,?,?)", row)
        if int(row[0]) % 50 == 0:
            _db.execute("DELETE FROM replies WHERE at < ?", (row[0] - KEEP_DAYS * 86400,))


def recent(path_db, n=50, path_like=None):
    global _db
    with _lock:
        if _db is None:
            _db = _open(path_db)
        cur = _db.execute("SELECT * FROM replies %s ORDER BY id DESC LIMIT ?" % ("WHERE path LIKE ?" if path_like else ""),
                          ((path_like, n) if path_like else (n,)))
        cols = [c[0] for c in cur.description]
        out = []
        for r in cur.fetchall():
            d = dict(zip(cols, r))
            d["time"] = time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(d["at"]))
            out.append(d)
        return out


def install(srv):
    H = srv.H
    if getattr(H, "_replylog", False):
        return
    H._replylog = True
    path_db = os.path.join(srv.DATA, "replylog.db")
    _open(path_db).close()

    body0 = H.body

    def body(self, *a, **k):
        d = body0(self, *a, **k)
        self._rl_body = d
        return d
    H.body = body

    send0 = H.send_response

    def send_response(self, code, *a, **k):
        if getattr(self, "_rl_code", None) is None:
            self._rl_code = code
        return send0(self, code, *a, **k)
    H.send_response = send_response

    route0 = H.route

    def route(self, method):
        self._rl_body, self._rl_code = None, None
        try:
            return route0(self, method)
        finally:
            if method == "POST":
                path = (self.path or "").split("?")[0].rstrip("/") or "/"
                if not SKIP.match(path):
                    try:
                        record(path_db, self, method, path, self._rl_code, self._rl_body)
                    except Exception as e:
                        import sys
                        sys.stderr.write("[hub] 누른 기록 남기지 못함: %s\n" % type(e).__name__)
    H.route = route

    def r_replylog(self, qs):
        try:
            n = max(1, min(500, int((qs.get("n") or ["50"])[0] or 50)))
        except ValueError:
            n = 50
        like = (qs.get("path") or [""])[0]
        return {"replies": recent(path_db, n, ("%" + like + "%") if like else None)}
    srv.ROUTES.insert(0, (r"/replylog", "GET", r_replylog))
