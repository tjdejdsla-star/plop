# -*- coding: utf-8 -*-
"""perm-1210 권한 단계 하나 (2026-12-10 사용자 "권한 기능 세부적으로 나누고, 상용화 앱은 어떻게 나누었는지",
"울트라는 그 어떤 것도 허락, 시간 제한은 없애도 돼", 21:22 "매뉴얼, 오토, 슈퍼모드 세 가지로 줄이고",
21:23 "입력창에서 그 모드를 지정, 프로젝트·각 스레드 단위로 지정", 22:11 "Basic, Manual, Auto, Super 다 영어로, Super 만 아이콘").

예전에는 세 곳이 같은 일을 겹쳐 골랐다: 확인 수준(preset careful·normal·free·none), 자동 허용(allow_level off·all·most·every),
슈퍼권한 스위치(super_mode). 이제 단계(level) 하나가 원본이고, 옛 값은 이 단계에서 다시 써 준다(옛 앱·옛 코드가 그대로 돌게).

  Basic    basic  plop 이 정한 기본값: 처음 한 번 묻고 기억한다. 새 사용자 기본값. = 옛 preset normal / allow_level off
  Manual   manual 종류마다 사용자가 직접 정한 표(config permissions)대로만. 항목을 고치면 저절로 Manual. (Orca Manual·Claude Code 규칙)
  Auto     auto   묻지 않고 끝까지. 애매·위험한 일(설치, 바깥으로 보내기, 화면 누르기, plop 고치기 …)은 검토 AI(review.py)가
                  먼저 보고, 안전선(지우기→정리대기, 비밀 파일 건너뛰기, 운영 서버 읽기만)은 지킨다. plop 권한 설정만 묻는다.
                  = 옛 free / all / most / every / none 을 하나로                                           (Orca Yolo + Claude Code·Codex 자동 검토)
  Super    super  하는 동안 묻지 않음. 외부 전송·원본 삭제 등 중요한 작업은 다 한 뒤 한 번에 확인. super_check·lastask 참조.
                  시간 제한 없음. 사람만 켠다(설정 화면, 앱은 Face ID). 줄(일) 하나에만 켤 수도 있다.
  Read only read   단계 줄에는 없고 입력창·줄·프로젝트·일마다 고르는 옵션: 읽고 찾기만, 아무것도 바꾸지 않는다. (Paseo plan · Codex 읽기 전용)

범위(좁은 것이 이김): 일(perm_jobs) > 입력창에서 고른 것(perm_entries, 그 부탁에서 나온 일 모두) > 줄(perm_threads)
  > 프로젝트(perm_projects) > AI 마다(perm_engines, Orca 의 에이전트마다 스위치) > 기본(perm_level).
일 하나의 허락을 볼 때 server 가 bound() 로 그 일의 단계를 이 스레드에 걸어 두고, permissions·superpower 는 effective() 만 본다.
일이 어느 부탁·줄·프로젝트·AI 인지는 server 가 꽂아 두는 LOOKUP(job_id) 가 알려 준다.
"""
from __future__ import annotations
import contextlib
import threading
import oops  # c1-1210
import os
import config, permissions

ORDER = ("read", "basic", "manual", "auto", "super")
# levels[].tag 는 옛 앱이 읽는 칸이라 남기고(i18n 이 tag 칸은 옮기지 않음), 화면 글은 hint(옮겨짐)를 쓴다.

# 이름은 어디서나 영어(2026-12-10 22:11 사용자 "Basic, Manual, Auto, Super 다 영어로, Super 만 아이콘과 함께")
LEVELS = [
    {"id": "basic", "label": "Basic", "tag": "처음만 묻기",
     "desc": "plop 이 정한 기본값이에요. 처음 한 번 묻고, 허용한 건 기억해요. 설치, Mac 깊은 설정, plop 고치기는 매번 물어요."},
    {"id": "manual", "label": "Manual", "tag": "내가 정하기",
     "desc": "종류마다 허용, 처음만 묻기, 늘 묻기, 허용 안 함을 직접 정해요. 정한 대로만 해요."},
    {"id": "auto", "label": "Auto", "tag": "알아서 끝까지",
     "desc": "묻지 않고 끝까지 해요. 설치나 바깥으로 보내기처럼 조심할 일은 검토 AI 가 먼저 보고 정해요. "
             "지울 건 지우는 대신 따로 옮겨 두고, 비밀 파일은 건너뛰고, 운영 서버는 읽기만 해요. plop 의 권한 설정을 바꿀 때만 물어요.",
     "warn": "설치와 외부 전송은 AI가 먼저 검토해요."},
    {"id": "super", "label": "Super", "tag": "마지막에 한 번만 확인", "icon": "super",
     "desc": "하는 동안 묻지 않고 끝까지 해요. 원본에 넣기, 원본 삭제, 인증 정보, 결제·외부 전송, 운영 서버와 보안 설정 변경은 다 한 뒤 한 번에 여쭤봐요. Mac 접근은 직접 켜 주세요.",
     "warn": "다른 폴더의 파일도 수정할 수 있어요. 모든 변경을 되돌릴 수 있는 건 아니에요."},
]
READ_ONLY = {"id": "read", "label": "Read only", "tag": "읽기만", "desc": "읽고 찾기만 하고 아무것도 바꾸지 않아요."}
# Read only 는 설정 단계 줄(levels)에는 없지만 기본 단계로도 둘 수 있다(12-11 첫 실행 한 장의 권한 메뉴: Read only·Basic·Manual·Auto).

# 바깥 통로(신호·대화 봇·메일·웹훅)로 들어온 부탁은 기본 단계가 더 넓어도 이 단계까지만 (대조표 317, Paseo 의 봇 권한).
# 그 부탁·줄·일에 사람이 직접 정한 단계는 그대로 따른다. 설정 perm_outside 로 바꿈.
OUTSIDE_SRC = ("signal", "bot", "telegram", "mail", "webhook")
OUTSIDE_DEFAULT = "basic"
BY_ID = {x["id"]: x for x in LEVELS + [READ_ONLY]}
ALIAS = {"ask": "basic", "default": "basic", "normal": "basic", "custom": "manual", "yolo": "auto", "all": "auto", "every": "auto", "most": "auto",
         "work": "auto", "ultra": "super", "supermode": "super", "readonly": "read", "read only": "read", "view": "read", "plan": "read",
         "기본": "basic", "베이직": "basic", "매뉴얼": "manual", "메뉴얼": "manual", "오토": "auto", "욜로": "auto", "슈퍼모드": "super", "슈퍼": "super",
         "울트라": "super", "보기만": "read"}   # 화면 이름·옛 이름으로 와도 받는다 (옛 ask 는 지금의 Basic)

# Manual 화면: 종류를 묶어 보여 주는 차례와 고르는 값의 이름
GROUPS = [
    {"title": "읽기·찾기", "items": ["read_out", "web", "tools"]},
    {"title": "파일 고치기", "items": ["write_work", "write_shop", "write_out"]},
    {"title": "실행·앱", "items": ["command", "apps", "press", "install", "tweak"]},
    {"title": "바깥으로", "items": ["send"]},
    {"title": "plop·Mac·서버", "items": ["system", "hub", "servers"]},
    {"title": "비밀·지우기", "items": ["secret", "delete"]},
]
MODE_LABELS = {"allow": "허용", "remember": "처음만 묻기", "ask": "늘 묻기", "block": "허용 안 함"}

# 옛 값들 (permissions.LEVEL_FLAGS 와 같은 뜻). "all" 은 고르는 단계가 아니라 코드 안에서 "Auto 의 정책"을 부르는 이름.
_OFF = {"allow_all": False, "allow_most": False, "allow_every": False, "super_mode": False}
_EVERY = {"allow_all": True, "allow_most": False, "allow_every": True, "super_mode": False}
FLAGS = {"read": dict(_OFF), "basic": dict(_OFF), "manual": dict(_OFF), "auto": dict(_EVERY), "all": dict(_EVERY),
         "super": {"allow_all": True, "allow_most": False, "allow_every": True, "super_mode": True}}
# 단계마다 견주는 항목 묶음 (permissions.PRESETS 의 이름). Basic·보기만은 늘 normal 묶음으로 본다(사용자가 정한 표는 Manual 에서만).
PRESET_OF = {"read": "normal", "basic": "normal", "manual": "normal", "auto": "none", "super": "none"}
# 옛 화면이 보내는 값 → 단계 (옛 "자주 묻기" 묶음은 그 표를 쓰므로 Manual)
FROM_PRESET = {"careful": "manual", "normal": "basic", "free": "auto", "none": "auto"}
FROM_ALLOW = {"off": "basic", "all": "auto", "most": "auto", "every": "auto"}
SCOPES = (("job_level", "perm_jobs", "job"), ("entry_level", "perm_entries", "entry"), ("thread_level", "perm_threads", "thread"),
          ("project_level", "perm_projects", "project"), ("engine_level", "perm_engines", "engine"))
CAP = {"perm_jobs": 300, "perm_entries": 300, "perm_threads": 300}   # 끝난 것은 오래 둘 까닭이 없다

LOOKUP = None   # server 가 꽂음: job_id → {"entry", "thread", "project", "engine"}

_T = threading.local()


def norm(x):
    x = ALIAS.get(str(x or "").strip().lower(), str(x or "").strip().lower())
    return x if x in BY_ID else None


def _conf(c=None):
    if c is not None:
        return c
    try:
        return config.get()
    except Exception:
        return {}


def stored(c=None):
    """설정에 적힌 기본 단계. 새 칸(perm_level)이 없으면 옛 값에서 읽는다."""
    c = _conf(c)
    lv = norm(c.get("perm_level"))
    if lv:
        return lv
    if c.get("super_mode") is True:
        return "super"
    if c.get("allow_every") is True or c.get("allow_most") is True or c.get("allow_all") is True:
        return "auto"
    return "manual" if _custom(c) else "basic"


def _custom(c):
    """옛 설정에서 항목을 기본 묶음과 다르게 정해 두었나 (그러면 Manual 로 본다)."""
    mine = c.get("permissions") if isinstance(c.get("permissions"), dict) else {}
    if not mine:
        return False
    try:
        base = permissions.PRESETS["normal"]["modes"]
    except Exception:
        return False
    return any(mine.get(k) not in (None, v) for k, v in base.items())


def _facts(job_id=None, job=None):
    """일이 어느 부탁·줄·프로젝트·AI 인지."""
    out = {}
    if isinstance(job, dict):
        pick = job.get("pick") if isinstance(job.get("pick"), dict) else {}
        out = {"entry": job.get("entry_id"), "project": job.get("project") or job.get("topic"),
               "engine": job.get("engine") or pick.get("engine")}
    if job_id is not None and LOOKUP:
        with oops.quiet():
            got = LOOKUP(job_id) or {}
            for k, v in got.items():
                if v not in (None, "") and out.get(k) in (None, ""):
                    out[k] = v
    return out


def outside_cap(c=None):
    c = _conf(c)
    return norm(c.get("perm_outside")) or OUTSIDE_DEFAULT


def of_job(job_id=None, job=None, c=None):
    """이 일에 걸리는 단계와 까닭. → (단계, "job"|"entry"|"thread"|"project"|"engine"|"base"|"outside")"""
    c = _conf(c)
    f = _facts(job_id, job)
    keys = {"job": job_id, "entry": f.get("entry"), "thread": f.get("thread"), "project": f.get("project"), "engine": f.get("engine")}
    lv, why = None, "base"
    for _, field, name in SCOPES:
        table = c.get(field) if isinstance(c.get(field), dict) else {}
        k = keys.get(name)
        if k not in (None, "") and norm(table.get(str(k))):
            lv, why = norm(table.get(str(k))), name
            break
        if name == "entry" and norm(f.get("request_level")):
            lv, why = norm(f["request_level"]), "entry"
            break
    if lv is None:
        lv = stored(c)
    if why in ("project", "engine", "base") and str(f.get("src") or "") in OUTSIDE_SRC:   # 바깥 통로로 온 부탁은 넓은 단계를 줄임
        cap = outside_cap(c)
        if ORDER.index(lv) > ORDER.index(cap):
            return cap, "outside"
    if why in ("thread", "project", "engine") and f.get("capped") and ORDER.index(lv) > ORDER.index(stored(c)):   # 좁은 키나 맡긴 일은 줄을 골라 단계를 넓히지 못한다
        lv, why = stored(c), "outside"
    if lv == "super" and _super_disabled():
        return "basic", "base"
    return lv, why


def _super_disabled():
    return os.environ.get("PLOP_SUPER") == "0"


@contextlib.contextmanager
def bound(job_id=None, job=None):
    """일 하나의 허락을 보는 동안 그 일의 단계를 걸어 둔다."""
    old = getattr(_T, "lv", None)
    try:
        _T.lv = of_job(job_id, job)[0]
    except Exception:
        _T.lv = None
    try:
        yield _T.lv
    finally:
        _T.lv = old


def effective(c=None):
    """지금 볼 단계: 일에 걸어 둔 것이 있으면 그것, 없으면 설정의 기본 단계."""
    lv = getattr(_T, "lv", None)
    chosen = lv if lv in BY_ID else stored(c)
    return "basic" if chosen == "super" and _super_disabled() else chosen


def flags(c=None):
    return FLAGS[effective(c)]


def at_least(lv, c=None):
    lv = norm(lv) or lv
    return ORDER.index(effective(c)) >= ORDER.index(lv)


def ultra(job_id=None, c=None):
    """슈퍼모드인가. job_id 를 주면 그 일의 단계로 본다(걸어 둔 것이 없을 때). PLOP_SUPER=0 이면 늘 아님. (옛 이름 그대로 둠)"""
    if _super_disabled():
        return False
    if getattr(_T, "lv", None) in BY_ID:
        return _T.lv == "super"
    if job_id is not None:
        return of_job(job_id, None, c)[0] == "super"
    return stored(c) == "super"


def patch(data, c=None):
    """화면에서 온 값 → 설정 조각. 새 값 {level, job_level/entry_level/thread_level/project_level/engine_level: {<이름>, level}}와
    옛 값 {preset, allow_level, allow_all/most/every, super_mode} 를 모두 받는다. 틀리면 ValueError. 단계가 안 바뀌면 {}."""
    c = _conf(c)
    out = {}
    lv = None
    if data.get("level") is None and data.get("perm_level") is not None:   # 설정 조각을 다시 넣어도 같은 단계로
        data = dict(data, level=data["perm_level"])
    if data.get("super_mode") is not None and not isinstance(data["super_mode"], bool):
        raise ValueError("super_mode 는 true 또는 false 여야 해요.")
    if data.get("level") is not None:
        lv = norm(data["level"])
        if not lv:
            raise ValueError("level 은 read, basic, manual, auto, super(Read only·Basic·Manual·Auto·Super) 가운데 하나여야 해요.")
    elif data.get("super_mode") is True:
        lv = "super"
    elif data.get("allow_level") is not None:
        lv = FROM_ALLOW.get(data["allow_level"])
        if not lv:
            raise ValueError("allow_level 은 off, all, most, every 가운데 하나여야 해요.")
        if lv == "auto" and stored(c) == "super":
            lv = "super"
    elif data.get("preset") is not None:   # COMPAT(옛 preset 값을 보내는 앱)
        lv = FROM_PRESET.get(data["preset"])
    elif any(isinstance(data.get(k), bool) for k in ("allow_all", "allow_most", "allow_every")):   # 옛 스위치 셋
        was = stored(c)
        if any(data.get(k) is True for k in ("allow_all", "allow_most", "allow_every")):
            lv = "super" if was == "super" else "auto"
        else:   # 옛 스위치를 끔: Auto(또는 Super)였으면 Basic 으로
            lv = "basic" if was in ("auto", "super") else was
    elif data.get("super_mode") is False:
        lv = "auto" if stored(c) == "super" else stored(c)
    elif isinstance(data.get("modes"), dict) and data["modes"] and stored(c) != "manual":
        lv = "manual"   # 항목을 직접 정하면 Manual (Basic 은 plop 기본값, Auto 이상은 항목 값을 덮으므로)
    if lv:
        out["perm_level"] = lv
        out.update(FLAGS[lv])
    for key, field, name in SCOPES:
        v = data.get(key)
        if v is None:
            continue
        if not isinstance(v, dict) or v.get(name) in (None, ""):
            raise ValueError("%s 는 {\"%s\": …, \"level\": …} 꼴이어야 해요." % (key, name))
        cur = dict(c.get(field) or {}) if isinstance(c.get(field), dict) else {}
        k = str(v[name])[:120]
        if v.get("level") in (None, "", "base"):
            cur.pop(k, None)   # 위 범위를 따르게
        else:
            one = norm(v.get("level"))
            if not one:
                raise ValueError("level 이 틀렸어요. basic, manual, auto, super, read 가운데 하나예요.")
            cur[k] = one
        cap = CAP.get(field)
        if cap and len(cur) > cap:
            for old in sorted(cur, key=lambda s: int(s) if str(s).isdigit() else 0)[:len(cur) - cap]:
                cur.pop(old, None)
        out[field] = cur
    return out


def overview(c=None):
    """GET /permissions 에 더할 것."""
    c = _conf(c)
    lv = stored(c)

    def table(field):
        t = c.get(field) if isinstance(c.get(field), dict) else {}
        return {k: norm(v) for k, v in t.items() if norm(v)}
    jobs, threads = table("perm_jobs"), table("perm_threads")
    return {"level": lv, "levels": [dict(x, hint=x["tag"]) for x in LEVELS], "level_read": dict(READ_ONLY, hint=READ_ONLY["tag"]), "level_outside": outside_cap(c),
            "manual_groups": [dict(g) for g in GROUPS], "mode_labels": dict(MODE_LABELS),
            "level_projects": table("perm_projects"), "level_threads": threads, "level_engines": table("perm_engines"),
            "level_jobs": jobs, "level_entries": table("perm_entries"),
            "supermode": {"on": lv == "super",
                      "threads": sorted(int(k) for k, v in threads.items() if v == "super" and str(k).isdigit()),
                      "jobs": sorted(int(k) for k, v in jobs.items() if v == "super" and str(k).isdigit()),
                      "keeps": ["원본 삭제·인증 정보", "운영 서버·보안 설정 변경", "결제·외부 전송", "Mac 접근 권한"]}}
