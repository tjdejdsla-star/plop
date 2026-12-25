# -*- coding: utf-8 -*-
"""플롭 설정. `data/config.json` 하나에서 읽는다 (PLOP_CONFIG 로 자리를 바꿀 수 있음).

- 파일이 없으면 기본값으로 돈다: Claude Code 하나가 모든 역할을 맡는다(지금까지와 같은 동작).
- 파일을 고치면 서버를 다시 켜지 않아도 몇 초 안에 반영된다. (work_dir 만은 다시 켜야 반영)
- 파일이 깨져 있으면 마지막으로 읽힌 설정을 그대로 쓰고, `error()` 에 이유를 남긴다.
  처음부터 깨져 있으면 기본값으로 돌되 자동 허용은 끈다(모두 카드로 묻기).
- 열쇠(API 키, 봇 토큰)는 여기에 적지 않는다. 키 보관소 이름(`key`, 플롭-511), 환경 변수 이름(`key_env`),
  `data/secrets/` 안의 파일 이름(`key_file`)만 적는다. `key_file` 은 같은 이름이 키 보관소에 있으면 보관소 것을 먼저 쓴다.

자세한 항목 설명은 `docs/설정.md`, 보기는 `config.example.json`.
"""
from __future__ import annotations
from contextlib import suppress
import oldnames  # noqa: F401  names-1222 옛 환경 변수 이름
import oops  # c1-1210
import safefile  # a1-1210
import copy, json, os, threading, time
import re

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.environ.get("PLOP_DATA") or os.path.join(HERE, "data")
PATH = os.environ.get("PLOP_CONFIG") or os.path.join(DATA, "config.json")

ROLES = ("plan", "talk", "work")  # 나누기, 바로 답하기, 일 처리

_lock = threading.RLock()
_cache = None
_mtime = None
_checked = 0.0
_error = None
_broken_at_start = False


def _defaults():
    env = os.environ.get
    return {
        "owner": {"name": "사용자", "about": ""},
        "work_dir": env("PLOP_WORK_DIR") or os.path.abspath(os.path.join(HERE, "..", "..", "..")),
        "workshop": "_AI작업실",          # work_dir 기준. 플롭이 마음대로 써도 되는 구역
        "drafts": "",                     # 결과물을 둘 자리. 비우면 <workshop>/drafts
        "trash": "_정리대기",             # work_dir 기준. 지우는 대신 옮겨 두는 자리
        "guide_file": "CLAUDE.md",        # work_dir 에 있는 사용자 규칙 파일 이름
        "cats": [],                       # [{"name": "여행", "match": "여행|숙소|항공", "desc": "여행 계획과 예약"}]
        "default_cat": "작업실",
        "blocked_dirs": [],               # 이 이름이 든 명령은 언제나 카드로 묻는다 (운영 서버 폴더 등)
        "deny_commands": [r"\brm\b", r"\brmdir\b", r"\bsudo\b"],  # 플롭 내장 일꾼(로컬 모델)이 절대 실행하지 않는 명령
        "engines": {},                    # 이름 → {"type": ..., ...}. 적지 않아도 claude, gemini, codex, local 은 기본으로 있음
        "roles": {
            "plan": [{"engine": "claude", "model": env("PLOP_PLAN_MODEL", "sonnet")}],
            "talk": [{"engine": "claude", "model": env("PLOP_TALK_MODEL", "sonnet")}],
            "work": [{"engine": "claude", "model": env("PLOP_WORK_MODEL", "")}],
        },
        "route": {"mode": "best",         # best: 부탁마다 내용을 보고 가장 잘할 AI 를 고른다. order: 예전처럼 적힌 순서대로
                  "save": "balance",      # 한도 아끼기: quality(품질만 봄) | balance(80% 넘게 쓰면 조금씩 양보) | save(50% 부터 양보)
                  "learn": True,          # 그동안의 결과(실패, 좋아요·별로)로 점수를 고친다 (v1.10)
                  "missions": "big",      # 큰 일을 미션으로 나눠 미션마다 맞는 AI 에게: off | big(큰 일만) | always (v1.11)
                  "council": "big"},      # 다른 AI 가 계획과 결과를 검토: off | big(큰 일·고위험·어려움·주관 판단) | always (v1.11)
        "parallel": int(env("PLOP_PARALLEL", "10")),  # 한꺼번에 처리할 일의 수 (1 이면 한 줄로, 10 까지). plopfix-248: 기본 3 → 10
        "parallel_save_at": 85,           # 5시간 한도를 이만큼(%) 쓰면 풀릴 때까지 한 번에 하나씩만
        "ram_gate": env("PLOP_RAM_GATE", "1") != "0",   # 램 문지기: 램이 모자라면 한 번에 하나씩, 거의 없으면 새 일을 기다리게 (v1.11.4). False 로 끔
        "ram_need_gb": 0,                 # 새 일을 받기 전에 남아 있어야 할 램(GB). 0 이면 전체 램에 맞춤(32GB 이상 4, 16GB 는 2)
        "ram_check_sec": 10,              # 램을 다시 재는 간격(초)
        "ram_max_wait_min": 30,           # 램이 거의 없어 아무 일도 못 한 채 이만큼(분) 지나면 하나만 보냄. 0 이면 끝까지 기다림
        "context_slim": env("PLOP_CONTEXT_SLIM", "1") != "0",  # 저장 메모 문맥 선별·1줄 목차 첨부 (False 면 예전 전체 첨부로 즉시 복귀)
        "ext_box": env("PLOP_EXT_BOX", "1") != "0",   # 플롭-480 2단계 긴 자료는 바깥 자료함에 두고 목차만 (False 면 예전처럼 다 싣는다, extbox.py)
        "baton": env("PLOP_BATON", "1") != "0",       # 플롭-480 3단계 끝난 차례마다 바통 카드를 적고, 다음 미션은 그 카드를 받는다 (handoff.write_baton)
        "baton_split": env("PLOP_BATON_SPLIT", "1") != "0",   # 이어서 시키기가 길게 쌓인 일은 앞 대화를 잇지 않고 바통만 들고 새로 시작 (긴 대화를 스스로 간추리는 Claude 는 늘 잇는다)
        "baton_split_after": 3,           # 같은 대화로 이어 한 차례가 이만큼 쌓였으면 다음 이어서 시키기부터 새로 시작
        "permissions": {},                # 허락 설정: {"종류": "allow|remember|ask|block"}. 적지 않은 종류는 기본값 (docs/설정.md, permissions.py)
        "ask_wait_min": 60,               # 확인 카드의 답을 기다리는 시간(분). 지나면 그 동작만 건너뛰고 일을 이어 감
        "result_first": True,             # 결과가 나오면 마지막 확인(직접 돌려 보기)이 끝나기 전에 먼저 보인다. False 면 확인까지 끝난 뒤에 보인다
        "ask_wait_outside_min": 10,       # 바깥 신호(GitHub 실패·메일 등)로 시작한 일의 카드를 기다리는 시간(분). 한 번 답이 없었으면 다음 카드는 2분
        "status_file": "플롭-현황.md",     # 작업실에 적어 두는 현황 글 (비우면 적지 않음)
        "feedback_file": "플롭-피드백.md", # 플롭 자체에 대한 의견을 모으는 파일 (비우면 적지 않음)
        "feedback_mode": env("PLOP_FEEDBACK_MODE") or ("job" if os.path.exists(os.path.join(HERE, ".git")) else "note"),  # 플롭 자체를 고쳐 달라는 말: job(바로 '플롭 고치기' 일로, 원본 저장소에서 켠 plop 의 기본) | note(적어만 둠, 설치판의 기본)
        "talk_front": env("PLOP_TALK_FRONT", "1") != "0",   # 첫 화면의 말도 대화 AI 가 앞 대화까지 읽고 가른다(답·일·할 일). False 면 낱말 규칙(rules.py)이 가른다. 쓸 AI 가 없을 때도 규칙이 가른다
        "talk_offer": True,               # 답했지만 맡아서 해 둘 일이 남은 말에만 '일로 맡기기'를 권한다 (offer.py)
        "talk_draw": True,                # 그림을 그려 달라는 말에 대화에서 바로 한 장을 그린다. 로그인한 Gemini 가 있을 때만 (drawing.py)
        "talk_parallel": 3,               # 한꺼번에 답할 말의 수 (1~4)
        "self_restart": env("PLOP_SELF_RESTART", "1") != "0",  # 플롭 고치기 일이 서버 코드를 고쳤으면 다른 일이 없을 때 스스로 다시 켠다 (1.11.5)
        "launchd_label": "app.plop.server",   # 스스로 다시 켤 때 쓰는 launchd 이름 (설치판 기본. 예전 Mac 은 config 에 적어 둠)
        "app_bundle": "app.sungdong.hub",     # 아이폰 앱 묶음 id (푸시 주제 apns-topic). 앱 id 를 바꾸면 여기만
        "live_services": [],              # 운영 중인 서버 폴더 이름. 이 차례에서 바로 넣지 않고 준비만 함 (shipgate)
        "services": [],                   # 설정 화면 "내 서비스" 바로 가기 [{"label", "url", "note"?, "mac"?}]
        "live_words": [],                 # 이 말(정규식)이 든 부탁은 실제로 쓰는 서비스를 고치는 것으로 봄 (shipgate)
        "tidy_dir": "",                   # Mac 정리 도구 자리. 비우면 <workshop>/projects/mac-cleanup
        "app_src": "",                    # 아이폰·맥 앱 원본 자리(plop 을 만드는 사람만). 비우면 plop 폴더 옆 plop-ios
        "timeouts": {"plan": int(env("PLOP_PLAN_TIMEOUT", "90")), "talk": int(env("PLOP_TALK_TIMEOUT", "180")),
                     "work": int(env("PLOP_WORK_TIMEOUT", str(3 * 3600)))},
        "agents": {},                     # 이름 → {"label": "집 기기"}  (적지 않아도 처음 보낼 때 저절로 등록)
        "agents_local_open": True,        # Mac 안에서 오는 에이전트는 열쇠 없이 받는다
        "channels": {},                   # 이름 → {"type": "telegram"|"webhook"|"command", ...}  바깥 알림 통로 (기본 없음)
        "controls": [],                   # 켜고 끌 수 있는 것들 (LM Studio, Claude 원격 제어 등)
        "llm_status_dir": "~/.llm-status",
    }


def _merge(base, over):
    for k, v in over.items():
        if isinstance(v, dict) and isinstance(base.get(k), dict) and k not in ("engines", "channels", "agents", "permissions"):
            _merge(base[k], v)
        else:
            base[k] = v
    return base


def _load():
    global _cache, _mtime, _error, _broken_at_start
    try:
        mt = os.stat(PATH).st_mtime
    except OSError:
        mt = None
    if _cache is not None and mt == _mtime:
        return
    cfg = _defaults()
    err = None
    if mt is not None:
        try:
            with open(PATH, encoding="utf-8") as f:
                user = json.load(f)
            if not isinstance(user, dict):
                raise ValueError("맨 바깥이 { } 가 아니에요")
            _merge(cfg, user)
            _check(cfg)
        except (OSError, ValueError) as e:
            err = "설정 파일을 읽지 못했어요: %s" % str(e)[:200]
    if err:
        if _cache is None:
            _broken_at_start = True
            _cache = _defaults()
        _error = err  # 깨진 파일은 무시하고 앞의 설정을 그대로 쓴다
    else:
        _cache, _error, _broken_at_start = cfg, None, False
    _mtime = mt


def _check(cfg):
    if not isinstance(cfg.get("roles"), dict):
        raise ValueError("roles 는 { } 여야 해요")
    for r in ROLES:
        cfg["roles"][r] = [_ref(x) for x in _aslist(cfg["roles"].get(r))] or _defaults()["roles"][r]
    for k in ("engines", "channels", "agents", "permissions", "route"):
        if not isinstance(cfg.get(k), dict):
            raise ValueError("%s 는 { } 여야 해요" % k)
    for k in ("cats", "controls", "blocked_dirs", "deny_commands"):
        if not isinstance(cfg.get(k), list):
            raise ValueError("%s 는 [ ] 여야 해요" % k)


def _aslist(v):
    return v if isinstance(v, list) else ([] if v is None else [v])


def _ref(x):
    """"claude:sonnet" 또는 {"engine": "claude", "model": "sonnet"} → {"engine", "model"}
    사람이 노력까지 골랐으면 뒤에 @ 로 붙는다: "claude:opus@high" → {"engine", "model", "effort"}"""
    if isinstance(x, str):
        x, _, effort = x.partition("@")
        name, _, model = x.partition(":")
        return dict({"engine": name.strip(), "model": model.strip()}, **({"effort": effort} if effort else {}))
    if isinstance(x, dict) and isinstance(x.get("engine"), str):
        return {"engine": x["engine"], "model": str(x.get("model") or "")}
    raise ValueError("roles 의 항목은 \"엔진이름\" 또는 \"엔진이름:모델\" 이어야 해요")


def who(want):
    """고른 것 가운데 AI 부분만: "claude:opus@high" → "claude:opus". 노력만 골랐으면("@high") None (맡을 AI 는 알아서)."""
    return (want or "").partition("@")[0] or None


def get():
    """지금 설정(딕셔너리). 고치지 말고 읽기만 한다."""
    global _checked
    with _lock:
        now = time.time()
        if _cache is None or now - _checked > 2:
            _checked = now
            _load()
        return _cache


def error():
    get()
    return _error


def broken():
    """설정 파일이 처음부터 깨져 있었는가 (그렇다면 자동 허용을 끈다)."""
    get()
    return _broken_at_start


def reload():
    global _checked, _mtime
    with _lock:
        _checked, _mtime = 0.0, object()
    return get()


def save(patch):
    """설정 파일의 일부 항목만 바꿔 쓴다(다른 항목은 그대로). 화면에서 엔진 순서를 바꿀 때 쓴다."""
    with _lock:
        try:
            with open(PATH, encoding="utf-8") as f:
                user = json.load(f)
        except OSError:
            user = {}
        user.update(patch)
        test = _merge(_defaults(), copy.deepcopy(user))
        _check(test)  # 틀린 값이면 여기서 ValueError
        os.makedirs(os.path.dirname(PATH), exist_ok=True)
        safefile.write_json(PATH, user, indent=2, mode=0o600)
        with suppress(OSError):
            os.chmod(PATH, 0o600)
    return reload()


# ---- 자주 쓰는 값
def work_dir():
    return os.path.abspath(os.path.expanduser(get()["work_dir"]))


def workshop():
    return get().get("workshop") or "_AI작업실"


def drafts():
    return get().get("drafts") or (workshop() + "/drafts")


def owner_text():
    o = get().get("owner") or {}
    name, about = str(o.get("name") or "사용자"), str(o.get("about") or "")
    return name + ("(%s)" % about if about else "")


def launch_labels():
    """plop 서버로 쓰일 수 있는 launchd 이름들: 설정 launchd_label 과 설치판 기본."""
    return tuple(dict.fromkeys([str(get().get("launchd_label") or "app.plop.server"), "app.plop.server"]))


def workshop_dir():
    """plop 이 마음대로 써도 되는 구역의 절대 경로 (work_dir/workshop)."""
    return os.path.join(work_dir(), workshop())


def app_src_path():
    """아이폰·맥 앱 원본 자리(config app_src). 비우면 plop 폴더 옆 plop-ios. 있는지는 보지 않는다."""
    return os.path.normpath(os.path.expanduser(str(get().get("app_src") or os.path.join(HERE, "..", "plop-ios"))))


def app_bundle():
    return str(get().get("app_bundle") or "app.sungdong.hub")


def owner_name():
    return str((get().get("owner") or {}).get("name") or "사용자")


def secret(conf):
    """엔진·통로 설정에서 열쇠를 꺼낸다. 없으면 None.
    차례: key_env(환경 변수, 사람이 일부러 준 것) → key(키 보관소 이름) → key_file 과 같은 이름의 키 보관소 항목 → key_file(data/secrets/ 안의 옛 파일).
    옛 파일을 키 보관소로 옮긴 뒤에는 옛 파일이 없어도 그대로 돈다(플롭-511)."""
    if conf.get("key_env") and os.environ.get(str(conf["key_env"])):
        return os.environ[str(conf["key_env"])].strip()
    with oops.quiet():
        import keybox
        for nm in (conf.get("key"), os.path.basename(str(conf.get("key_file") or ""))):
            if nm:
                v = keybox.get(str(nm))
                if v:
                    return v.strip()
    if conf.get("key_file"):
        name = os.path.basename(str(conf["key_file"]))
        try:
            with open(os.path.join(DATA, "secrets", name), encoding="utf-8") as f:
                return f.read().strip()
        except OSError:
            return None
    return None


def profile_dir(conf):
    """다중 계정용 격리 프로필 폴더(data/secrets/profiles/<이름>, 권한 0700). profile 설정이 없으면 None."""
    raw = str((conf or {}).get("profile") or "").strip()
    if not raw or not re.match(r"^[A-Za-z0-9_-]{1,40}$", raw):
        return None
    base = os.path.join(DATA, "secrets", "profiles")
    pdir = os.path.join(base, raw)
    with suppress(OSError):
        for d in (os.path.join(DATA, "secrets"), base, pdir):
            os.makedirs(d, mode=0o700, exist_ok=True)
            with suppress(OSError):
                os.chmod(d, 0o700)
    return pdir


def extra_env(conf):
    """엔진 설정의 env 딕셔너리에서 문자열 환경변수만 꺼낸다."""
    raw = (conf or {}).get("env")
    if not isinstance(raw, dict):
        return {}
    return {str(k): str(v) for k, v in raw.items() if isinstance(k, str) and k and isinstance(v, (str, int, float))}


def home_short(path):
    home = os.path.expanduser("~")
    return path.replace(home, "~", 1) if path.startswith(home) else path


def part(name):
    """설정의 한 칸을 사본으로(고쳐도 설정에 번지지 않음). 없거나 모양이 다르면 빈 딕셔너리."""
    return dict(section(name))


def switch(c, part_name=None):
    """조각의 켜짐: 칸 전체가 off 면 꺼짐, part_name 이 있으면 그 갈래가 false 가 아닐 때만 켜짐."""
    if c.get("off"):
        return False
    return part_name is None or c.get(part_name, True) is not False


def section(name):   # judge-1210: 설정의 한 칸(딕셔너리). 없거나 모양이 다르면 빈 딕셔너리. 모듈마다 _conf 를 따로 두지 않게
    try:
        c = get().get(name)
    except Exception:
        return {}
    return c if isinstance(c, dict) else {}
