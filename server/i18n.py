# -*- coding: utf-8 -*-
"""plop 의 말을 사용자 언어로 (i18n-1210, 2026-12-10 사용자 "언어 선택도 할 수 있게, 외국에서도 쓸 수 있게").

plop 안쪽 글은 한국어 원문 그대로 두고, 밖으로 나가는 자리에서만 사용자 언어로 옮긴다.
  - 한국어 사용자: 아무것도 바뀌지 않는다(사전을 열지도 않음).
  - 다른 언어: 사전(locales/<언어>.json)에서 원문을 찾아 바꾼다. "%s"·"{}" 로 채운 글은 틀({1} {2})로 맞춰 옮긴다.
    못 옮긴 글은 data/i18n-miss.json 에 모아(GET /internal/i18n) 사전을 채운다.

언어 정하기 (lang())
  1. 요청마다: 앱이 보내는 X-Plop-Lang(앱 설정에서 고른 언어 또는 기기 언어) → 그 요청의 답은 그 언어로.
  2. 요청 밖(알림·AI 에게 줄 말): 설정 lang 이 "auto"(기본)가 아니면 그 값, auto 면 마지막으로 받은 X-Plop-Lang,
     그것도 없으면 이 Mac 의 언어.
  지원 언어 밖이면 영어.

쓰는 법
  T("한국어 원문")          새 코드에서 바로 옮길 때 (한국어면 그대로)
  out(글)                   밖으로 나가는 글 하나를 옮김 (한국어면 그대로)
  deep(obj)                 JSON 으로 나갈 값 전체를 옮김
  ai_rule()                 AI 에게 붙일 언어 지시 한 단락 (한국어면 "")
  is_ko() / lang()
표준 라이브러리만 쓴다. 어떤 글이 와도 예외를 내지 않는다.
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import safefile  # a1-1210

import contextvars
import json
import os
import re
import subprocess
import threading
import time
import config, outgate as _og, rules as _ru, when as _wh

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.environ.get("PLOP_DATA") or os.path.join(HERE, "data")
LOCALES = os.path.join(HERE, "locales")
LANGS = ("ko", "en")                     # 사전이 있는 언어. 새 언어는 locales/<코드>.json 만 넣으면 여기에 저절로 더함
NAMES = {"ko": "한국어", "en": "English"}
HAN = re.compile(r"[가-힣]")

_req = contextvars.ContextVar("plop_lang", default=None)
_lock = threading.RLock()
_cat = {}          # 언어 → {"mtime", "exact", "tpl": [(key, rx, value, weight)], "cache"}
_state = {"device": None, "sys": None, "loaded": False}
_miss = {}
_miss_dirty = [0.0]


# ------------------------------------------------------------------ 언어
def norm(code):
    """'en-US' · 'ko_KR' · 'English' → 'en' · 'ko'. 모르면 None."""
    c = str(code or "").strip().lower().replace("_", "-")
    if not c:
        return None
    c = c.split(",")[0].split(";")[0].split("-")[0]
    if c in ("english",):
        c = "en"
    if c in ("korean", "한국어"):
        c = "ko"
    return c if re.fullmatch(r"[a-z]{2,3}", c) else None


def available():
    out = set(LANGS)
    with suppress(OSError):
        for f in os.listdir(LOCALES):
            if f.endswith(".json") and not f.startswith("_"):
                out.add(f[:-5])
    with suppress(OSError):   # extend-1211(861) 사용자가 더한 사전 data/locales/<코드>.json
        for f in os.listdir(os.path.join(DATA, "locales")):
            if f.endswith(".json") and not f.startswith("_") and re.fullmatch(r"[a-z]{2,3}\.json", f):
                out.add(f[:-5])
    return sorted(out)


def _fit(code):
    c = norm(code)
    if not c:
        return None
    return c if c in available() else "en"


@oops.give('auto')
def _setting():
    v = (config.get() or {}).get("lang") or "auto"
    return str(v)


def _load_state():
    if _state["loaded"]:
        return
    _state["loaded"] = True
    with oops.quiet():
        with open(os.path.join(DATA, "i18n.json"), encoding="utf-8") as f:
            _state["device"] = _fit(json.load(f).get("device"))


def _system():
    """이 Mac 의 언어. 시험·launchd 처럼 HOME·PATH 가 다른 곳에서도 읽히게 사용자 설정 파일을 먼저 본다."""
    if _state["sys"] is None:
        code = os.environ.get("PLOP_LANG") or ""
        if not code:
            try:
                import plistlib, pwd
                home = pwd.getpwuid(os.getuid()).pw_dir
                with open(os.path.join(home, "Library", "Preferences", ".GlobalPreferences.plist"), "rb") as f:
                    g = plistlib.load(f)
                code = (g.get("AppleLanguages") or [""])[0] or g.get("AppleLocale") or ""
            except Exception:
                code = ""
        if not code:
            try:
                code = subprocess.run(["/usr/bin/defaults", "read", "-g", "AppleLocale"], capture_output=True, text=True, timeout=3).stdout
            except Exception:
                code = ""
        if not code:
            code = os.environ.get("LC_ALL") or os.environ.get("LANG") or ""
        _state["sys"] = _fit(code) or "en"
    return _state["sys"]


def lang():
    """지금 글을 쓸 언어."""
    r = _req.get()
    if r:
        return r
    return home_lang()


def home_lang():
    """요청 밖에서 쓸 언어(알림·AI 결과·저장되는 글)."""
    s = _fit(_setting()) if _setting() != "auto" else None
    if s:
        return s
    with _lock:
        _load_state()
        if _state["device"]:
            return _state["device"]
    return _system()


def is_ko(code=None):
    return (code or lang()) == "ko"


def seen(code):
    """앱이 보낸 언어를 기억한다(바뀔 때만 파일에 씀). 돌려주는 값은 맞춘 언어 코드."""
    c = _fit(code)
    if not c:
        return None
    with _lock:
        _load_state()
        if _state["device"] != c:
            _state["device"] = c
            with suppress(OSError):
                os.makedirs(DATA, exist_ok=True)
                safefile.write_json(os.path.join(DATA, "i18n.json"), {"device": c, "at": int(time.time())}, ensure_ascii=True)
    return c


def use(code):
    """이 요청(스레드) 동안 쓸 언어. 돌려준 표를 reset 에 넘기면 되돌린다."""
    return _req.set(_fit(code))


def reset(token):
    try:
        _req.reset(token)
    except Exception:
        _req.set(None)


def from_headers(headers):
    """요청 머리에서 언어: X-Plop-Lang 이 있으면 그것, 없으면 Accept-Language. 여기서는 기억하지 않는다:
    기억(seen)은 guard 를 지난 요청만(install 의 guard 감싸기). 막힌 요청이 서버 언어를 바꾸던 것(12-17 점검 중간)."""
    with oops.quiet():
        x = headers.get("X-Plop-Lang")
        if x:
            return _fit(x)
        a = headers.get("Accept-Language")
        if a and _setting() == "auto" and not _state.get("device"):
            return _fit(a)
    return None


# ------------------------------------------------------------------ 사전
_HOLE = re.compile(r"\{(\d+)\}")


_TIED = re.compile(r"[가-힣]\s?\{\d+\}|\{\d+\}\s?[가-힣]")


def _tied(key):
    """자리와 말이 이어진 짧은 틀("{1} 메모", "오늘 {1}", "{1}으로 바꾸기"). 사용자가 적은 글도 이 꼴이라 다 옮겨질 때만 쓴다."""
    return bool(_TIED.search(key)) and len(HAN.findall(_HOLE.sub("", key))) < (6 if key.endswith("기") else 5)


def _compile(key):
    parts = _HOLE.split(key)
    rx, lits = "", []
    for i, p in enumerate(parts):
        if i % 2 == 0:
            rx += re.escape(p)
            if p.strip():
                lits.append(p)
        else:
            rx += "(?P<h%s>.+?)" % p if ("(?P<h%s>" % p) not in rx else ".+?"
    weight = sum(len(x) for x in lits)
    anchor = max(lits, key=len).strip() if lits else ""
    return re.compile("^" + rx + "$", re.S), anchor, weight


def catalog(code):
    """{"exact": {원문: 옮김}, "tpl": [...]} — 파일이 바뀌면 다시 읽음."""
    p = os.path.join(LOCALES, code + ".json")
    p2 = os.path.join(DATA, "locales", code + ".json")   # extend-1211(861) 사용자가 더한 말이 plop 사전 위에
    mts = []
    for q in (p, p2):
        try:
            mts.append(os.path.getmtime(q))
        except OSError:
            mts.append(None)
    if mts == [None, None]:
        return None
    mt = tuple(mts)
    with _lock:
        c = _cat.get(code)
        if c and c["mtime"] == mt:
            return c
        strings = {}
        for q in (p, p2):
            if not os.path.isfile(q):
                continue
            try:
                with open(q, encoding="utf-8") as f:
                    raw = json.load(f)
            except Exception:
                if q == p:
                    return c
                continue
            strings.update(raw.get("strings", raw) if isinstance(raw, dict) else {})
        exact, tpl = {}, []
        for k, v in strings.items():
            if not isinstance(k, str) or k.startswith("_") or v in (None, ""):
                continue
            if _HOLE.search(k):
                exact[k] = v      # T("…{1}…") 처럼 틀 그대로 불러도 맞게
                with suppress(re.error):
                    rx, anchor, w = _compile(k)
                    tpl.append((k, rx, v, w, anchor, _tied(k)))
            else:
                exact[k] = v
        tpl.sort(key=lambda t: -t[3])
        c = {"mtime": mt, "exact": exact, "tpl": tpl, "cache": {}}
        _cat[code] = c
        return c


def _pick(v, n=None):
    """수에 따라 고르는 값 {"one": .., "other": ..}."""
    if isinstance(v, dict):
        if n is not None:
            with suppress(ValueError):
                if float(str(n).replace(",", "")) == 1:
                    return v.get("one") or v.get("other") or ""
        return v.get("other") or v.get("one") or ""
    return str(v)


_PARTICLE_TAIL = re.compile(r"^(.*[A-Za-z0-9)\]」』\"'])\s?(?:이|가|은|는|을|를|에게|에게서|에|에서|로|으로|와|과|의|랑|이랑|도|만|께|한테|이에요|예요|이야|야|이고|고)$", re.S)


_KO_TAIL = re.compile(r"^(.*[가-힣])(?:에게|으로|로|이|가|은|는|을|를)$")   # "로컬 모델에게"


_NAME = re.compile(r"(?:Mon|Tue|Wed|Thu|Fri|Sat|Sun|Mac|Google|Claude|Gemini|Codex|Super|Settings|Studio)\b")   # 문장 가운데서도 크게 쓰는 이름
_DAYS = re.compile(r"([월화수목금토일](?:·[월화수목금토일])+)(?:요일)?")   # "월·수·금"


def _fill(value, groups, code, depth):
    first_num = None
    for i in sorted(groups, key=int):
        if re.fullmatch(r"\s*[\d.,]+\s*", groups[i] or ""):
            first_num = groups[i]
            break
    text = _pick(value, first_num)

    def rep(m):
        g = groups.get(m.group(1))
        if g is None:
            return m.group(0)
        g = _PARTICLE_TAIL.sub(r"\1", g)     # 'Gemini가'·'Claude에게' 처럼 이름 뒤에 붙은 조사는 뗌
        if not HAN.search(g):
            return g
        if m.start() > 0 and text[m.start() - 1] in "'\"‘“「『" :
            return g        # '{1}'·「{1}」 처럼 따옴표 안 자리는 제목·이름이라 그대로
        t = _tr(g, code, depth + 1)
        if HAN.search(t):
            m2 = _KO_TAIL.match(g)
            t = _pick(((catalog(code) or {}).get("exact") or {}).get(m2[1], t)) if m2 else t
        # 옮긴 조각이 문장 가운데 들어가면 첫 글자를 작게("Tomorrow night" → "tomorrow night"), "Mac"·"Claude"·"Mon" 같은 이름은 그대로
        if (m.start() > 0 and re.search(r"[^\s.!?:]\s*$", text[:m.start()]) and re.match(r"[A-Z][a-z]", t)
                and not re.match(r"[A-Za-z]", g) and not _NAME.match(t)):
            t = t[0].lower() + t[1:]
        return t
    return _HOLE.sub(rep, text)


def _tr_one(s, code, c, depth):
    """한 덩어리를 통째로: 그대로 → 앞뒤 꾸밈 빼고 → 틀. 못 하면 None."""
    hit = c["exact"].get(s)
    if hit is not None:
        return _pick(hit)
    m = _DAYS.fullmatch(s)
    if m:
        return ", ".join(_pick(c["exact"].get(x + "요일", x))[:3] for x in m.group(1).split("·"))
    m = re.match(r"^((?:[\s\-•·*>#\])]|\d+[.)](?=\s))*)(.*?)([\s.。:：…!?]*)$", s, re.S)
    head, core, tail = (m.group(1), m.group(2), m.group(3)) if m else ("", s, "")
    if core != s and core:
        hit = c["exact"].get(core)
        if hit is None:
            hit = c["exact"].get(core + tail.strip())
            if hit is not None:
                return head + _pick(hit)
        if hit is not None:
            return head + _pick(hit) + tail
    if depth > 3:
        return None
    size = len(HAN.findall(s))   # 한글 글자만 센다: 영어 시각·이름이 길게 들어간 "Saturday 10:31 PM에 풀려요" 도 틀에 걸리게
    for key, rx, value, w, anchor, tied in c["tpl"]:
        if anchor and anchor not in s:
            continue
        if w < 0.35 * size or (w < 2 and size > 4):     # '{1}일'·'매{1}' 같은 짧은 틀이 긴 글 한가운데에 걸리지 않게
            continue
        mm = rx.match(s)
        if mm:
            groups = {k[1:]: v for k, v in mm.groupdict().items()}
            if any(_ACROSS.search(v or "") for v in groups.values()):
                continue        # 자리 하나가 " · "·줄바꿈을 넘으면 틀이 아니라 이어 붙인 글 → 나눠 옮기기에 맡김
            res = _fill(value, groups, code, depth)
            if tied and _han_out(res):
                continue        # 적어 둔 "지민이 상담 준비" 를 "Prepare 지민이 상담" 으로 바꾸지 않게
            return res
    return None


_ACROSS = re.compile(r"\n|\s·\s")
_SPLITS = (re.compile(r"(\n)"), re.compile(r"(\s+·\s+|\s+—\s+|\s+-\s+)"), re.compile(r"((?<=[요다\.\?!])\s+)"), re.compile(r"(:\s+|,\s+)"))


def _tr(s, code, depth=0):
    if not s or not HAN.search(s):
        return s
    core = s.strip()
    if core != s:       # 앞뒤 빈칸은 그대로 두고 가운데만(웹의 i18n.js 와 같게)
        at = s.index(core)
        return s[:at] + _tr(core, code, depth) + s[at + len(core):]
    c = catalog(code)
    if not c:
        return s
    hit = c["cache"].get(s)
    if hit is not None:
        return hit
    res = _tr_one(s, code, c, depth)
    if res is None:
        res = _split(s, code, c, depth, 0)
        if _han_out(res) > 0.15 * max(1, _han_out(s)):
            res = s      # 반쯤만 옮긴 글은 섞어 보이지 않고 원문 그대로(못 옮긴 조각은 모음에 남음)
    elif _han_out(res) and _SPLITS[2].search(s):   # "받는 곳: {1}." 이 뒤 문장까지 삼켰을 수 있다: 문장마다 옮긴 쪽이 한글이 덜 남으면 그쪽
        res = min(res, _split(s, code, c, depth, 2), key=_han_out)
    if len(c["cache"]) > 20000:
        c["cache"].clear()
    c["cache"][s] = res
    return res


_QUOTED = re.compile(r"「[^」]*」|『[^』]*』|'[^'\n]{1,60}'|\"[^\"\n]{1,60}\"|“[^”\n]{1,60}”|`[^`\n]*`")


def _han_out(s):
    """따옴표·「」 밖에 남은 한글 수 (따옴표 안은 사용자 말·이름이라 남아도 됨)."""
    return len(HAN.findall(_QUOTED.sub("", s)))


def _split(s, code, c, depth, level):
    if level >= len(_SPLITS):
        _note_miss(s)
        return s
    parts = _SPLITS[level].split(s)
    if len(parts) == 1:
        return _split(s, code, c, depth, level + 1)
    out = []
    for i, p in enumerate(parts):
        if i % 2 == 1 or not HAN.search(p):
            out.append(p)
            continue
        r = _tr_one(p, code, c, depth)
        out.append(r if r is not None else _split(p, code, c, depth, level + 1))
    return "".join(out)


def _note_miss(s):
    s = s.strip()
    if not s or len(s) > 400:
        return
    with _lock:
        n = _miss.get(s)
        if n is None and len(_miss) >= 3000:
            return
        _miss[s] = (n or 0) + 1
        if time.time() - _miss_dirty[0] > 30:
            _miss_dirty[0] = time.time()
            _save_miss()


def _save_miss():
    with suppress(OSError):
        p = os.path.join(DATA, "i18n-miss.json")
        old = {}
        with oops.quiet():
            with open(p, encoding="utf-8") as f:
                old = json.load(f)
        for k, v in _miss.items():
            old[k] = max(int(old.get(k) or 0), v)
        safefile.write_json(p, dict(sorted(old.items(), key=lambda kv: -kv[1])[:3000]), indent=0)


def misses():
    with _lock:
        _save_miss()
        try:
            with open(os.path.join(DATA, "i18n-miss.json"), encoding="utf-8") as f:
                return json.load(f)
        except Exception:
            return dict(_miss)


# ------------------------------------------------------------------ 밖으로
def out(s, code=None):
    """밖으로 나가는 글 하나. 한국어면 그대로."""
    try:
        code = code or lang()
        if code == "ko" or not isinstance(s, str) or not HAN.search(s):
            return s
        return _tr(s, code)
    except Exception:
        return s


T = out


def _flat(v):
    """이름·코드 칸은 글자나 글자 목록일 때만 그대로 둔다(안에 묶음이 들었으면 그 안은 보통처럼)."""
    return isinstance(v, str) or (isinstance(v, list) and all(isinstance(x, str) for x in v))


def deep(obj, code=None, _d=0):
    """JSON 으로 나갈 값 전체. 열쇠(이름)는 두고 값만 옮긴다."""
    code = code or lang()
    if code == "ko" or _d > 40:
        return obj
    if isinstance(obj, str):
        return out(obj, code)
    if isinstance(obj, dict):
        return {k: (v if k in KEEP_KEYS and _flat(v) else deep(v, code, _d + 1)) for k, v in obj.items()}
    if isinstance(obj, list):
        return [deep(v, code, _d + 1) for v in obj]
    return obj


# 옮기면 안 되는 칸: 경로·주소·찾기 열쇠, 그리고 앱이 다시 보내 오는 이름·코드 값(프로젝트 이름, 종류, 상태 …).
# 화면에 보이는 칸(title, text, label, say, summary, error …)만 옮긴다.
KEEP_KEYS = frozenset({"path", "paths", "file", "files", "url", "cwd", "id", "key", "token", "q", "query", "raw",
                       "sig", "hash", "etag", "prompt", "diff", "cmd", "argv",
                       "name", "project", "proj", "projects", "cat", "cats", "category", "board", "folder", "tag", "tags",
                       "model", "engine", "engines", "role", "kind", "status", "do", "type", "mode", "value",
                       "code", "slug", "open", "nid", "lang", "level", "effort", "who", "src", "frm", "by"})


# ------------------------------------------------------------------ AI 에게
AI_RULE = {
    "en": ("[Language] The person using plop reads English. Write every sentence they will see in clear, plain English, "
           "even where the instructions above are written in Korean or ask for Korean or for 해요체 endings. "
           "Keep code, commands, file names, paths, quoted titles and fixed values exactly as they are. "
           "Keep any field labels or markers the instructions ask for (such as 다음:, 파일:, 요약:) exactly as written "
           "and translate only what follows them. JSON keys and option values the instructions fix stay unchanged."),
}


def ai_rule(code=None):
    code = code or home_lang()
    if code == "ko":
        return ""
    r = AI_RULE.get(code)
    if r:
        return r
    name = NAMES.get(code) or code
    return AI_RULE["en"].replace("reads English", "reads %s (%s)" % (name, code)).replace("plain English", "plain " + name)


# ------------------------------------------------------------------ plop 에 붙이기 (plugins.py EARLY 맨 앞)
def _wrap(obj, name, make):
    old = getattr(obj, name, None)
    if old is None or getattr(old, "_i18n", False):
        return False
    new = make(old)
    new._i18n = True
    setattr(obj, name, new)
    return True


def install(srv):
    H = srv.H

    def mk_route(old):
        def route(self, method):
            tok = None
            try:
                code = from_headers(self.headers)
                if code:
                    tok = use(code)
            except Exception:
                tok = None
            try:
                return old(self, method)
            finally:
                if tok is not None:
                    reset(tok)
        return route
    _wrap(H, "route", mk_route)

    def mk_guard(old):
        def guard(self, write):
            out = old(self, write)
            x = self.headers.get("X-Plop-Lang")
            if x:
                with oops.quiet():
                    seen(x)
            return out
        return guard
    _wrap(H, "guard", mk_guard)

    def mk_send(old):
        def send_json(self, obj, code=200):
            if lang() != "ko":
                with oops.quiet():
                    obj = deep(obj)
            return old(self, obj, code)
        return send_json
    _wrap(H, "send_json", mk_send)

    # AI 에게: 모든 실행 주문서(Req)에 언어 지시를 덧붙인다. 한국어면 아무것도 안 붙음
    with oops.quiet():
        from engines import base as _eb

        def mk_req(old):
            def __init__(self, role, prompt, *a, **k):
                old(self, role, prompt, *a, **k)
                rule = ai_rule(lang())
                if rule and isinstance(self.prompt, str) and "[Language]" not in self.prompt:
                    self.prompt = self.prompt.rstrip() + "\n\n" + rule
            return __init__
        _wrap(_eb.Req, "__init__", mk_req)

    # 보고 다듬기: 한국어가 아니면 '영어가 섞였다'로 다시 쓰게 하지 않는다
    with oops.quiet():

        def mk_nk(old):
            def not_korean(s, short=False):
                return False if lang() != "ko" else old(s, short)
            return not_korean
        _wrap(_og, "not_korean", mk_nk)

    # 바깥 알림(텔레그램·웹훅·명령·아이폰 푸시)
    with oops.quiet():
        import channels as _ch

        def mk_call(old):
            def __call__(self, kind, title, text, extra):
                code = home_lang()
                return old(self, kind, out(title, code), out(text, code), extra)
            return __call__
        _wrap(_ch.Notifier, "__call__", mk_call)
        push = _ch.apns.PUSH

        def mk_post(old):
            def post(token, env, note, *a):
                code = home_lang()
                if code != "ko" and isinstance(note, dict):
                    with oops.quiet():
                        note = dict(note)
                        pay = dict(note.get("payload") or {})
                        aps = dict(pay.get("aps") or {})
                        if "alert" in aps:
                            aps["alert"] = deep(aps["alert"], code)
                        pay["aps"] = aps
                        note["payload"] = pay
                return old(token, env, note, *a)
            return post
        _wrap(push, "post_fn", mk_post)
    with oops.quiet():

        import livepush as _lp
        def mk_lpost(old):
            def post(token, env, payload, *a):
                code = home_lang()
                if code != "ko" and isinstance(payload, dict):
                    with oops.quiet():
                        payload = dict(payload)
                        aps = dict(payload.get("aps") or {})
                        if "content-state" in aps:
                            aps["content-state"] = deep(aps["content-state"], code)
                        payload["aps"] = aps
                return old(token, env, payload, *a)
            return post
        _wrap(_lp.LIVE, "post_fn", mk_lpost)

    # 때 읽기: 한국어로 못 읽은 글은 영어로도 읽어 본다(예약·할 일 마감). 말은 사용자 언어로
    with oops.quiet():
        import when_en as _we
        _latin = re.compile(r"[A-Za-z]{3}")

        def mk_find(old, en):
            def find(text, now):
                r = old(text, now)
                if r is None and isinstance(text, str) and _latin.search(text) and not HAN.search(text):
                    r = en(text, now)
                return r
            return find
        _wrap(_wh, "find", lambda old: mk_find(old, _we.find))
        _wrap(_wh, "read", lambda old: mk_find(old, _we.read))
        for nm in ("say_time", "say_rule", "say"):
            def mk_say(old, en=getattr(_we, nm)):
                def f(*a):
                    return en(*a) if home_lang() != "ko" else old(*a)
                return f
            _wrap(_wh, nm, mk_say)

        def mk_due(old):
            def due(text, now=None):
                r = old(text, now)
                if r is None and isinstance(text, str) and _latin.search(text) and not HAN.search(text):
                    r = _we.due(text, now)
                return r
            return due
        _wrap(_ru, "due", mk_due)

    Bad = srv.Bad

    def r_get(h, qs):
        return {"ok": True, "lang": lang(), "home": home_lang(), "setting": _setting(),
                "langs": [{"code": c, "name": NAMES.get(c, c)} for c in available()]}

    def r_set(h, qs):
        d = h.body()
        v = str(d.get("lang") or "").strip()
        if v != "auto" and not norm(v):
            raise Bad(400, "lang 은 auto 또는 언어 코드(ko, en …)여야 해요.")
        config.save({"lang": "auto" if v == "auto" else _fit(v)})
        return r_get(h, qs)

    def r_dict(h, qs, code):
        code = _fit(code) or "en"
        if code == "ko":
            return {"ok": True, "lang": "ko", "strings": {}}
        p = os.path.join(LOCALES, code + ".json")
        try:
            with open(p, encoding="utf-8") as f:
                raw = json.load(f)
        except Exception:
            raw = {}
        return {"ok": True, "lang": code, "strings": raw.get("strings", raw) if isinstance(raw, dict) else {}}

    def r_js(h, qs):
        p = os.path.join(HERE, "web", "i18n.js")
        try:
            with open(p, "rb") as f:
                body = f.read()
        except OSError:
            raise Bad(404, "i18n.js 가 없어요.")
        h.send_response(200)
        h.send_header("Content-Type", "text/javascript; charset=utf-8")
        h.send_header("Content-Length", str(len(body)))
        h.send_header("Cache-Control", "no-cache")
        h.end_headers()
        if h.command != "HEAD":
            h.wfile.write(body)

    def r_miss(h, qs):
        m = misses()
        return {"ok": True, "lang": home_lang(), "count": len(m), "miss": m}

    srv.ROUTES[:0] = [(r"/i18n", "GET", r_get), (r"/i18n", "POST", r_set),
                      (r"/i18n/([a-zA-Z_-]{2,8})\.json", "GET", r_dict), (r"/i18n\.js", "GET", r_js),
                      (r"/internal/i18n", "GET", r_miss)]
