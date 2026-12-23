"""oops (c1-1210): 말없이 넘기던 오류를 한 줄씩 남긴다 (Paseo '건너뜀을 기록에 한 줄' 참고).

예전엔 `except Exception: pass` 로 아무것도 남기지 않아, 무언가 조용히 안 될 때 까닭을 찾기 어려웠다.
이제 그 자리에서 oops.note(e) 를 부른다. 동작은 그대로(멈추지도 않고 숨기지도 않음).
- 자리(파일:줄)마다 센다. 같은 자리는 10분에 한 번만 server.log 에 한 줄(내용·비밀은 빼고 오류 종류만).
- 서버 안에서만 적는다(ON). 따로 도는 도구·훅에서는 세기만 한다.
GET /internal/oops → {"total", "sites": [{"where", "n", "kind", "last"}]} 자주 넘기는 자리부터.
"""
import functools
import os
import sys
import threading
import time

ON = False
EVERY = 600
_lock = threading.Lock()
_sites = {}     # where → [n, kind, last, logged_at]


def note(e=None, tb=None):
    try:
        f = tb.tb_frame if tb else sys._getframe(1)
        where = "%s:%d" % (os.path.basename(f.f_code.co_filename), tb.tb_lineno if tb else f.f_lineno)
        func = f.f_code.co_name
    except Exception:
        where, func = "?", ""
    kind = type(e).__name__ if e is not None else "?"
    now = time.time()
    say = False
    with _lock:
        s = _sites.get(where)
        if s is None:
            s = _sites[where] = [0, kind, now, 0.0]
        s[0] += 1
        s[1], s[2] = kind, now
        if ON and now - s[3] >= EVERY:
            s[3] = now
            say = True
    if say:
        try:
            sys.stderr.write("[plop] 넘긴 오류 %s (%s) %s · %d번째\n" % (where, func, kind, s[0]))
        except Exception:
            pass


class quiet:
    """with oops.quiet(): … — 그 안의 오류는 한 줄 남기고 넘어간다. 종류를 주면 그 종류만."""
    __slots__ = ("kinds",)

    def __init__(self, *kinds):
        self.kinds = kinds or (Exception,)

    def __enter__(self):
        pass

    def __exit__(self, kind, e, tb):
        if kind is None or not issubclass(kind, self.kinds):
            return False
        note(e, tb)
        return True


def give(value, *kinds):
    """@oops.give(None) — 그 함수에서 오류가 나면 이 값을 준다. list·dict 를 주면 부를 때마다 새 빈 것."""
    kinds = kinds or (Exception,)

    def deco(fn):
        @functools.wraps(fn)
        def run(*a, **kw):
            try:
                return fn(*a, **kw)
            except kinds:
                return value() if value in (list, dict) else value
        return run
    return deco


def listing(limit=60):
    with _lock:
        rows = sorted(_sites.items(), key=lambda kv: -kv[1][0])
        total = sum(v[0] for v in _sites.values())
    return {"total": total, "sites": [{"where": k, "n": v[0], "kind": v[1], "last": time.strftime("%H:%M:%S", time.localtime(v[2]))}
                                      for k, v in rows[:limit]]}


def install(srv):
    global ON
    ON = True
    srv.ROUTES += [(r"/internal/oops", "GET", lambda h, qs: listing())]
