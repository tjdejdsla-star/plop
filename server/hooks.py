# -*- coding: utf-8 -*-
"""plop 조각이 본체에 끼어드는 자리(끼울 자리).

예전에는 조각마다 본체 함수를 꺼내 자기 함수로 바꿔 끼웠다(감싸기). 같은 함수를 여러 조각이 겹겹이 감싸면
붙는 순서에 따라 결과가 달라지고, 어디서 무엇이 끼어드는지 한눈에 보이지 않았다(STORE.finish_job 8겹, STORE.state 14겹).
이제 자주 끼어드는 곳은 본체가 끼울 자리를 갖고, 조각은 그 자리에 함수를 붙이기만 한다.

자리                       본체가 부르는 때                          붙이는 함수
Store.state                 state() 를 다 만든 뒤                     post(out) -> 새 out 또는 None(그 자리에서 고침)
Store.finish_job            끝내기 앞 / 끝낸 뒤                        pre(jid, summary, path, result_text) -> None 또는 {"summary"|"path": 새 값}
                                                                      post(None, jid, summary, path, result_text)
server.full_state           화면에 보낼 state 를 다 만든 뒤            post(out) -> 새 out 또는 None
nextact.for_done            끝난 일 단추를 다 고른 뒤                  post(items, done, rep, ctx) -> 새 items 또는 None
worker.first_note           새 일의 첫 글을 만든 뒤(이어 하기 빼고)        post(prompt, 일) -> 새 prompt 또는 None
worker.read_prompt          지시문을 읽은 뒤                           post(text, name) -> 새 text 또는 None

붙는 차례는 server.py 의 조각 목록(plugins.py PLUGINS) 차례 그대로다.
- post 는 먼저 붙은 것부터(예전 감싸기에서 안쪽부터 돌던 것과 같다).
- pre 는 나중에 붙은 것부터(예전 감싸기에서 바깥 조각의 앞부분이 먼저 돌던 것과 같다).
한 조각이 실패해도 나머지는 돈다(오류는 server.log 에 한 줄).

끼울 자리가 없는 물건(시험용 가짜 등)에 붙이면 예전처럼 감싸서 똑같이 동작한다.
지금 붙은 것 보기: hooks.listing() (GET /internal/hooks)
"""
import oops  # c1-1210
import sys
import threading

_lock = threading.Lock()


def table(names):
    """본체가 끼울 자리 표를 만든다: {"이름": {"pre": [], "post": []}}"""
    return {n: {"pre": [], "post": [], "around": []} for n in names}


def _reg(target):
    reg = getattr(target, "hooks", None)
    if isinstance(reg, dict):
        return reg
    reg = getattr(target, "HOOKS", None)
    return reg if isinstance(reg, dict) else None


def _who(fn, by):
    if by:
        return by
    mod = getattr(fn, "__module__", "") or ""
    return mod.rsplit(".", 1)[-1] or "?"


def post(target, name, fn, by=None):
    """target.name 의 결과를 fn(결과, *인자) 로 다듬는다."""
    reg = _reg(target)
    if reg is not None and name in reg:
        with _lock:
            reg[name]["post"].append((_who(fn, by), fn))
        return
    raw = getattr(target, name)

    def wrapped(*a, **k):
        out = raw(*a, **k)
        try:
            r = fn(out, *a, **k)
        except Exception as e:
            _err(_who(fn, by), name, e)
            return out
        return out if r is None else r
    setattr(target, name, wrapped)


def pre(target, name, fn, by=None):
    """target.name 을 부르기 전에 fn(*인자) 를 부른다. dict 를 돌려주면 그 이름의 인자를 바꾼다."""
    reg = _reg(target)
    if reg is not None and name in reg:
        with _lock:
            reg[name]["pre"].append((_who(fn, by), fn))
        return
    raw = getattr(target, name)
    import inspect
    try:
        params = [p for p in inspect.signature(raw).parameters]
    except (TypeError, ValueError):
        params = []

    def wrapped(*a, **k):
        try:
            ch = fn(*a, **k)
        except Exception as e:
            _err(_who(fn, by), name, e)
            ch = None
        if isinstance(ch, dict) and ch:
            a = list(a)
            for key, v in ch.items():
                if key in params and params.index(key) < len(a):
                    a[params.index(key)] = v
                else:
                    k[key] = v
        return raw(*a, **k)
    setattr(target, name, wrapped)


def around(target, name, fn, by=None):
    """c2-1210 target.name 을 fn(다음, *인자) 로 둘러싼다. fn 은 다음(*인자) 를 불러 본래 일을 잇는다.
    먼저 붙은 것이 안쪽(예전 감싸기와 같은 차례). 자리가 없으면 예전처럼 감싼다."""
    reg = _reg(target)
    if reg is not None and name in reg:
        with _lock:
            reg[name].setdefault("around", []).append((_who(fn, by), fn))
        return
    raw = getattr(target, name)

    def wrapped(*a, **k):
        return fn(raw, *a, **k)
    setattr(target, name, wrapped)


def run_around(reg, name, core, *a, **k):
    """붙은 차례대로 겹을 만들어 부른다. 나중에 붙은 것이 바깥."""
    call = core
    for who, fn in list(reg[name].get("around") or []):
        call = (lambda f, nxt: (lambda *aa, **kk: f(nxt, *aa, **kk)))(fn, call)
    return call(*a, **k)


def run_post(reg, name, out, *a, **k):
    for who, fn in list(reg[name]["post"]):
        try:
            r = fn(out, *a, **k)
        except Exception as e:
            _err(who, name, e)
            continue
        if r is not None:
            out = r
    return out


def run_pre(reg, name, args, *a, **k):
    """args: 바꿀 수 있는 인자 dict. 나중에 붙은 것부터 부른다."""
    for who, fn in reversed(list(reg[name]["pre"])):
        try:
            ch = fn(*a, **dict(args, **k))
        except Exception as e:
            _err(who, name, e)
            continue
        if isinstance(ch, dict):
            for key, v in ch.items():
                if key in args:
                    args[key] = v
    return args


def _err(who, name, e):
    try:
        sys.stderr.write("[hub] %s %s: %s %s\n" % (who, name, type(e).__name__, str(e)[:160]))
    except Exception as _oops_e:
        oops.note(_oops_e)


_known = []   # (이름, 표) — listing 이 본다


def known(label, reg):
    _known.append((label, reg))
    return reg


def listing():
    out = []
    for label, reg in _known:
        for name, d in reg.items():
            if d["pre"] or d["post"] or d.get("around"):
                out.append({"at": "%s.%s" % (label, name), "pre": [w for w, _ in d["pre"]][::-1],
                            "post": [w for w, _ in d["post"]],
                            "around": [w for w, _ in d.get("around") or []][::-1]})   # c2-1210 바깥부터
    return out
