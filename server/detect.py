# -*- coding: utf-8 -*-
"""깔린 AI 저절로 찾기 (detect-1210). plop 안에서 AI·도구 실행 파일을 찾는 일은 모두 여기 하나로 한다.

- find_bin(names, env_var, extra): 실행 파일 하나 찾기. 엔진 공통(engines/cli.py)·처음 설정(tools/install/first_config.py)·
  주간 보고(weekly.py)·Antigravity 계정(engines/agy.py)이 같이 쓴다.
  launchd 로 켜면 PATH 가 짧으므로 흔한 자리와, 회사 앱 안에 든 공식 도구 자리(Claude 앱 안 Claude Code,
  ChatGPT 앱 안 Codex)까지 본다. 터미널판이 있으면 그것이 먼저다.
- scan(): AI 마다 상태 넷. ready(바로 씀) | login(로그인만 하면 됨) | install(깔면 씀) | none(없음).
  로그인 확인은 각 도구의 공식 상태 명령만 쓴다(claude auth status, codex login status, agy login --status).
  로그인 정보 파일이나 열쇠고리는 열지 않는다(세 회사 모두 금지하는 선).
- 켤 때와 한 시간마다, 그리고 로그인이 풀렸다는 결과가 오거나 연결 단추를 누른 뒤에 다시 찾는다.
  새로 붙은 AI 는 역할(roles)에 더한다. 한 번 더한 AI 는 사용자가 빼도 다시 넣지 않는다(data/detect.json 의 seen).
- connect(id, do): 터미널 없이 공식 설치·로그인을 plop 이 뒤에서 시작한다. 로그인은 그 회사 창(브라우저·앱)에서 사용자가 누른다.
- 화면: GET /engines 의 "connect"(같은 것이 state.engines 에도), POST /engines/connect {"id", "do"}, POST /engines/scan.
- 끄기: 설정 "detect": {"on": false} 이면 찾기만 하고 역할은 건드리지 않는다("roles": false 도 같은 뜻).
"""
from __future__ import annotations
from contextlib import suppress
import devkit
import oops  # c1-1210
import safefile  # a1-1210
import glob, json, os, re, shutil, subprocess, threading, time, urllib.request
import calendar, tempfile
import config

HOME = os.path.expanduser("~")
HERE = os.path.dirname(os.path.abspath(__file__))

# 터미널판 도구가 흔히 깔리는 자리. 앞에서부터 본다.
SEARCH = ("~/.local/bin", "~/.claude/local", "/opt/homebrew/bin", "/usr/local/bin",
          "~/.npm-global/bin", "~/.bun/bin", "~/.volta/bin", "~/.lmstudio/bin")
SYS = ("/usr/bin", "/bin", "/usr/sbin", "/sbin")

# 회사 앱 안에 든 공식 도구. 터미널판이 없을 때만 쓴다. 판이 바뀌면 자리가 바뀌므로 찾을 때마다 가장 새 것을 고른다.
APP_BINS = {
    "claude": ("~/Library/Application Support/Claude/claude-code/*/*/claude.app/Contents/MacOS/claude",),
    "codex": ("/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",
              "~/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",
              "/Applications/Codex.app/Contents/Resources/codex",
              "/Applications/Codex.app/Contents/Resources/*/codex"),
}

APPS = {   # 회사 앱 (있으면 '깔면 씀', 로그인 안내에 씀)
    "claude": ("/Applications/Claude.app", "~/Applications/Claude.app"),
    "codex": ("/Applications/ChatGPT.app", "~/Applications/ChatGPT.app", "/Applications/Codex.app"),
    "gemini": ("/Applications/Antigravity.app", "/Applications/Gemini.app", "~/Applications/Gemini.app"),
    "local": ("/Applications/LM Studio.app", "/Applications/Ollama.app"),
}

# 공식 설치 한 줄 (회사 문서 그대로, 2026-12-10 확인)
INSTALL = {
    "claude": "curl -fsSL https://claude.ai/install.sh | bash",               # code.claude.com/docs/en/setup
    "gemini": "curl -fsSL https://antigravity.google/cli/install.sh | bash",  # antigravity.google/docs/cli/install
}

NAMES = {"claude": "Claude", "codex": "Codex", "gemini": "Gemini", "local": "로컬"}
TYPES = {"claude": "claude_code", "codex": "codex", "gemini": "agy", "local": "openai"}
BINS = {"claude": ("claude",), "codex": ("codex",), "gemini": ("agy",)}
ENVS = {"claude": "PLOP_CLAUDE", "codex": "PLOP_CODEX", "gemini": "PLOP_AGY"}
ORDER = ("claude", "codex", "gemini", "local")


def _ver_key(path):
    m = re.search(r"/(\d+(?:\.\d+)+)/", path)
    v = [int(x) for x in m.group(1).split(".")] if m else [0]
    try:
        t = os.path.getmtime(path)
    except OSError:
        t = 0
    return (v, t)


def _app_bin(name):
    """회사 앱 안에 든 공식 도구 (없으면 None). 여러 판이 있으면 가장 새 것."""
    for pat in APP_BINS.get(name, ()):
        hits = [p for p in glob.glob(os.path.expanduser(pat)) if os.path.isfile(p) and os.access(p, os.X_OK)]
        if hits:
            return sorted(hits, key=_ver_key)[-1]
    return None


def search_dirs(extra=()):
    """도구가 보이는 자리 목록. nvm 처럼 판마다 자리가 다른 것은 가장 새 것 하나."""
    dirs = [os.path.expanduser(d) for d in tuple(extra) + SEARCH]
    nvm = os.path.join(HOME, ".nvm/versions/node")
    if os.path.isdir(nvm):
        vers = sorted(os.listdir(nvm), key=lambda v: [int(x) if x.isdigit() else 0 for x in v.lstrip("v").split(".")])
        if vers:
            dirs.append(os.path.join(nvm, vers[-1], "bin"))
    out = []
    for d in dirs:
        if d not in out:
            out.append(d)
    return out


def tool_path(extra=()):
    """AI 도구가 보이는 PATH 글 (있는 자리만)."""
    return ":".join(devkit.path([d for d in search_dirs(extra) + list(SYS) if os.path.isdir(d)]))


def find_bin(names, env_var=None, extra=()):
    """실행 파일을 찾는다. 차례: 환경 변수 → 경로로 적은 이름 → PATH → 흔한 자리 → 회사 앱 안의 공식 도구."""
    if env_var and os.environ.get(env_var):
        return os.environ[env_var]
    for n in names:
        if os.path.sep in n:
            p = os.path.expanduser(n)
            if os.path.exists(p):
                return p
            continue
        c = shutil.which(n)
        if c:
            return c
        for d in search_dirs(extra):
            p = os.path.join(d, n)
            if os.path.isfile(p) and os.access(p, os.X_OK):
                return p
    for n in names:
        if os.path.sep not in n:
            p = _app_bin(n)
            if p:
                return p
    return None


def _app(id_):
    for p in APPS.get(id_, ()):
        p = os.path.expanduser(p)
        if os.path.isdir(p):
            return p
    return None


def _env():
    env = dict(os.environ)
    for k in ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "OPENAI_API_KEY"):
        env.pop(k, None)   # 상태 명령이 종량제 키를 로그인으로 착각하지 않게
    env["PATH"] = tool_path() + ":" + env.get("PATH", "")
    return env


def _run(cmd, timeout=20, *, env=None):
    """(종료 코드, 출력). 못 돌리면 (None, 까닭)."""
    try:
        r = subprocess.run(cmd, stdin=subprocess.DEVNULL, capture_output=True, timeout=timeout, env=env or _env(), cwd=HOME)
        return r.returncode, (r.stdout or b"").decode("utf-8", "replace") + (r.stderr or b"").decode("utf-8", "replace")
    except subprocess.TimeoutExpired:
        return None, "timeout"
    except OSError as e:
        return None, str(e)


_claude = {}   # opus → "5.6": 별칭이 지금 가리키는 판. 새 판이 나오면 Claude Code 가 알려 주는 대로 저절로 바뀐다


def claude_versions(b):
    """Claude Code 에 고를 수 있는 모델을 물어 별칭마다 지금 판 번호를 적어 둔다. 모델을 부르지 않아 사용량은 0, 2초쯤."""
    ask = b'{"type":"control_request","request_id":"1","request":{"subtype":"initialize"}}\n'
    r = subprocess.run([b, "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--strict-mcp-config",
                        "--settings", '{"disableAllHooks":true}'], input=ask, capture_output=True, timeout=30, env=_env(), cwd=tempfile.gettempdir())
    for line in r.stdout.splitlines():
        if b"control_response" in line:
            for m in ((json.loads(line).get("response") or {}).get("response") or {}).get("models") or []:
                n = re.fullmatch(r"claude-([a-z]+)-(\d{1,2}(?:-\d{1,2})?)(?:-\d{8})?", str(m.get("resolvedModel") or ""))
                if n and m.get("value") == n.group(1):
                    _claude[n.group(1)] = n.group(2).replace("-", ".")
    return dict(_claude)


def claude_version(alias):
    return _claude.get(str(alias).lower(), "")


_ends = {}   # AI → 로그인이 끝나는 때(초). 도구가 알려 주는 것만


def _logged_in(id_, b):
    """공식 상태 명령으로 로그인 여부. True | False | None(알 수 없음: 막지 않는다)."""
    if id_ == "claude":
        rc, out = _run([b, "auth", "status"])
        end = re.search(r'"loginExpiresAt"\s*:\s*"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)', out or "")   # 세계 표준시
        _ends[id_] = calendar.timegm(time.strptime(end[1], "%Y-%m-%dT%H:%M:%S")) if end else 0
        m = re.search(r'"loggedIn"\s*:\s*(true|false)', out or "")
        return (m.group(1) == "true") if m else None
    if id_ == "codex":
        rc, out = _run([b, "login", "status"])
        if rc is None:
            return None
        return rc == 0 and "logged in" in out.lower() and "not logged in" not in out.lower()
    if id_ == "gemini":
        rc, out = _run([b, "login", "--status"])
        return None if rc not in (0, 1) else rc == 0
    return None


@oops.give(dict)
def _local_conf():
    import engines
    return engines.confs().get("local") or {}


@oops.give(False)
def _local_up(base):
    with urllib.request.urlopen(base.rstrip("/") + "/models", timeout=1.5) as r:
        return r.status == 200


def _via(id_, b):
    if not b:
        return ""
    if "/Claude/claude-code/" in b:
        return "Claude 앱 안"
    if "/ChatGPT.app/" in b:
        return "ChatGPT 앱 안"
    if "/Codex.app/" in b:
        return "Codex 앱 안"
    return "이 Mac"


def check(id_):
    """AI 하나의 상태."""
    now = time.strftime("%Y-%m-%dT%H:%M:%S")
    d = {"id": id_, "name": NAMES[id_], "type": TYPES[id_], "checked": now, "action": None}
    if id_ == "local":
        lms = find_bin(["lms"]) or _app("local")
        oll = find_bin(["ollama"])
        base = str(_local_conf().get("base_url") or "http://127.0.0.1:1234/v1")
        if not (lms or oll):
            d.update(state="none", hide=True, say="내 컴퓨터 안에서 도는 AI 는 없어요.")
            return d
        up = _local_up(base)
        d.update(state="ready", via="LM Studio" if lms else "Ollama",
                 say="켜져 있어요. 구독 없이 돌아요." if up else "필요할 때 plop 이 켜요. 구독 없이 돌아요.")
        return d
    b = find_bin(BINS[id_], ENVS[id_])
    app = _app(id_)
    d["via"] = _via(id_, b)
    d["bin"] = b or ""
    if not b:
        if id_ == "codex":
            if app:
                d.update(state="install", say="ChatGPT 앱은 있어요. 앱에서 Codex 를 한 번 열면 plop 이 저절로 붙여요.",
                         action={"do": "open", "label": "ChatGPT 열기"})
            else:
                d.update(state="none", say="ChatGPT 앱을 깔고 로그인하면 저절로 붙어요.",
                         action={"do": "open", "label": "받으러 가기"})
            return d
        what = "Claude 앱은 있어요." if (id_ == "claude" and app) else ("Gemini 앱은 있어요." if app else "")
        d.update(state="install" if app else "none",
                 say=(what + " 설치를 누르면 plop 이 공식 도구를 깔고 로그인 창을 열어요.").strip(),
                 action={"do": "install", "label": "설치"})
        return d
    li = _logged_in(id_, b)
    if li is False:
        where = {"claude": "브라우저에서 Claude 계정으로", "codex": "ChatGPT 앱에서", "gemini": "브라우저에서 Google 계정으로"}[id_]
        d.update(state="login", say="로그인만 하면 돼요. 로그인을 누르면 %s 로그인하는 창이 열려요." % where,
                 action={"do": "login", "label": "로그인"})
        return d
    say = "바로 써요."
    if d["via"] != "이 Mac":
        say = "%s에 든 것으로 바로 써요." % d["via"]
    d.update(state="ready", say=say)
    return d


# ------------------------------------------------------------------ Codex 모델 (ChatGPT 앱이 고른 모델을 터미널판이 못 쓸 때)
_cx = {}   # bin → (때, 고를 수 있는 모델들)
_cx_label = {}   # slug → (화면 이름, 고를 수 있는 공들이는 정도)
_cx_lock = threading.Lock()
_cx_fetching = set()
_cx_guard = threading.Lock()


def codex_snapshot(b, refresh=None, home=None):
    """계정마다 별도로 조회한다. 배정은 조회 완료를 기다리지 않는다."""
    if not b:
        return None
    key = (b, home) if home else b
    hit = _cx.get(key)
    if not hit or time.time() - hit[0] >= CODEX_MODELS_TTL:
        with _cx_guard:
            if key not in _cx_fetching and _cx_after.get(key, 0) <= time.monotonic():
                _cx_fetching.add(key)
                threading.Thread(target=_warm_models, args=(key, refresh or (lambda: codex_models(b))), daemon=True).start()
    return list(hit[1]) if hit else None


_cx_after = {}


def _warm_models(key, refresh):
    try:
        refresh()
    finally:
        with _cx_guard:
            _cx_fetching.discard(key)
            _cx_after[key] = time.monotonic() + 60


def _listed_models(rc, out):
    if rc:
        return None
    with suppress(TypeError, ValueError, AttributeError):
        rows = json.loads(out[out.index("{"):]).get("models")
        if isinstance(rows, list) and all(isinstance(row, dict) for row in rows):
            return rows
    return None

CODEX_MODELS_TTL = 30 * 60   # 선택 화면을 다시 열 때, 30분 지난 목록만 CLI 에서 갱신


def _codex_default():
    """~/.codex/config.toml 의 model 한 줄 (설정 글만, 로그인 정보는 보지 않음)."""
    with suppress(OSError):
        with open(os.path.join(HOME, ".codex", "config.toml"), encoding="utf-8") as f:
            for line in f:
                if line.startswith("["):
                    break
                m = re.match(r'\s*model\s*=\s*"([^"]+)"', line)
                if m:
                    return m.group(1)
    return ""


def clear_codex_models():
    # 진행 중인 조회가 끝난 뒤 비워야 이전 목록이 뒤늦게 돌아오지 않는다.
    with _cx_lock:
        _cx.clear()
        _cx_label.clear()


def codex_models(b, env=None):
    """이 계정이 고를 수 있는 Codex 모델(공식 `codex debug models`, 화면에 보이는 것만, 앞선 차례). 30분 기억."""
    if not b:
        return []
    with _cx_lock:
        return _codex_models(b, env)


def _codex_models(b, env=None):
    key = (b, env["CODEX_HOME"]) if env and env.get("CODEX_HOME") else b
    hit = _cx.get(key)
    if hit and time.time() - hit[0] < CODEX_MODELS_TTL:
        return hit[1]
    rc, out = _run([b, "debug", "models"], timeout=30, **({"env":env} if env else {}))
    names = []
    try:
        ms = _listed_models(rc, out)
        if ms is None:  # 없는 목록을 저장하지 않는다. 정상 응답의 빈 목록은 아래에서 저장한다.
            return list(hit[1]) if hit else []
        ms = sorted((m for m in ms if m.get("visibility") == "list" and m.get("slug")), key=lambda m: m.get("priority") or 99)
        names = [str(m["slug"]) for m in ms]
        for m in ms:
            _cx_label[str(m["slug"])] = (str(m.get("display_name") or m["slug"]),
                                         [str(x.get("effort")) for x in m.get("supported_reasoning_levels") or [] if isinstance(x, dict)])
    except (ValueError, AttributeError):
        names = []
    _cx[key] = (time.time(), names)
    return names


def codex_label(slug):
    """모델 고르는 창에 보일 이름과 공들이는 정도 (codex_models 를 한 번 부른 뒤에 앎)."""
    return _cx_label.get(slug) or (slug.replace("gpt-", "GPT-"), [])


def codex_model(b):
    """plop 이 Codex 에 따로 줄 모델. Codex 설정의 기본 모델을 이 계정이 쓸 수 있으면 None(그대로 둠),
    못 쓰면(ChatGPT 앱이 고른 모델이 터미널판 목록에 없을 때, 12-10 gpt-6-astra) 목록의 첫 모델."""
    names = codex_models(b)
    if not names:
        return None
    d = _codex_default()
    return None if (not d or d in names) else names[0]


# ------------------------------------------------------------------ 기록·역할
def _data_dir():
    return os.environ.get("PLOP_DATA") or os.path.join(HERE, "data")


def _path():
    return os.path.join(_data_dir(), "detect.json")


_lock = threading.RLock()
_last = {"at": "", "tools": []}
_wake = threading.Event()
_store = None   # 서버에 붙으면 그 저장소 (install)
_jobs = {}    # id → {"do", "started", "done", "ok", "note"}


@oops.give(dict, OSError, ValueError)
def _load():
    with open(_path(), encoding="utf-8") as f:
        d = json.load(f)
    return d if isinstance(d, dict) else {}


def _save(d):
    p = _path()
    os.makedirs(os.path.dirname(p), exist_ok=True)
    safefile.write_json(p, d, indent=2)


def roles_for(found):
    """연결된 AI 를 세 역할에 모두 넣는다. found: 엔진 이름들(claude, gemini, codex, local). 누가 먼저 맡을지는 그때그때 표가 정하고
    (대화는 cards.json 의 talk, 일은 능력 카드), 여기 적는 차례는 '정한 순서'로 바꿨거나 어느 AI 든 비슷할 때만 쓰인다."""
    names = [n for n in ("claude", "gemini", "codex", "local") if n in found]
    quick = ["claude:sonnet" if n == "claude" else n for n in names]
    work = [n for n in names if n != "local"] or names
    return {k: list(v) for k, v in (("plan", quick), ("talk", quick), ("work", work)) if v}


def _engine_name(id_):
    """이 AI 를 맡는 엔진 이름(설정에서 이름을 바꿨으면 그 이름). 기본은 id 와 같음."""
    try:
        import engines
        cs = engines.confs()
    except Exception:
        return id_
    if id_ in cs and cs[id_].get("type") == TYPES[id_] and not cs[id_].get("off"):
        return id_
    for name, c in cs.items():
        if c.get("type") == TYPES[id_] and not c.get("off") and not c.get("use_api_key") and not c.get("profile"):
            return name
    return id_


def _merge_roles(cur, add):
    """지금 역할(cur)에 AI(add: 엔진 이름들)를 빠진 자리마다 뒤에 더한다. 바뀌었으면 새 roles, 아니면 None."""
    new = {r: [config._ref(x) for x in (v or [])] for r, v in cur.items()}   # work:light 같은 다른 줄도 그대로 둔다
    have = {r: {x["engine"] for x in new[r]} for r in new}
    plan = roles_for(set(add) | {x for r in have.values() for x in r})
    changed = False
    for r, refs in plan.items():
        for ref in refs:
            ref = config._ref(ref)
            if ref["engine"] in add and ref["engine"] not in have.get(r, set()):
                line = new.setdefault(r, [])
                at = len(line)
                while at and line[at - 1]["engine"] == "local":   # 내 컴퓨터의 AI 는 느려서 늘 맨 뒤
                    at -= 1
                line.insert(at, ref)
                have.setdefault(r, set()).add(ref["engine"])
                changed = True
    return new if changed else None


def _sync_roles(tools):
    """새로 '바로 씀'이 된 AI 를 역할에 더한다. 처음 보는 AI 만(seen) 더하니 사용자가 뺀 것은 다시 넣지 않는다. → 고친 내용 한 줄 또는 ''"""
    sec = config.section("detect")
    if sec.get("on") is False or sec.get("roles") is False:
        return ""
    if _in_temp(config.DATA) and os.environ.get("PLOP_DETECT_ROLES") != "1":   # polish5-1210: 시험·사본 plop(임시 폴더)은 이 Mac 에 깔린 진짜 AI 를 역할에 더하지 않는다
        return ""
    st = _load()
    seen = st.get("seen")
    roles = config.get()["roles"]
    if not isinstance(seen, list):   # 처음: 이미 역할에 있는 AI 만 본 것으로 친다(그래야 지금 새로 찾은 AI 가 붙는다)
        seen = sorted({config._ref(x)["engine"] for r in roles.values() for x in (r or [])})
    ready = [_engine_name(t["id"]) for t in tools if t.get("state") == "ready"]
    add = [n for n in ready if n not in seen]
    if not st.get("all_roles"):   # 전에는 Codex 를 일에만 넣어, 앞의 AI 가 한도로 쉬면 대화와 나누기를 맡을 AI 가 없었다. 그렇게 짜인 설정을 한 번만 채운다
        st["all_roles"] = True
        work, quick = ({config._ref(x)["engine"] for r in rs for x in (roles.get(r) or [])} for rs in (("work",), ("talk", "plan")))
        add += sorted(n for n in work - quick - set(add) if roles_for({n}))
    if add and _local_only(roles):   # polish2-1210: 일부러 내 컴퓨터 AI 만 쓰게 정해 둔 설정에는 구독 AI 를 저절로 더하지 않는다
        add = []
    note = ""
    if add:
        new = _merge_roles(roles, add)
        if new:
            try:
                config.save({"roles": {k: [x["engine"] + (":" + x["model"] if x["model"] else "") for x in v] for k, v in new.items()}})
                note = "%s 를 찾아 맡을 일에 더했어요." % ", ".join(NAMES.get(_id_of(n), n) for n in add)
            except Exception as e:
                note = ""
                st["error"] = "역할을 고치지 못했어요: %s" % str(e)[:120]
    st["seen"] = sorted(set(seen) | set(add))
    if note:
        st.setdefault("log", []).append({"at": time.strftime("%Y-%m-%dT%H:%M:%S"), "note": note})
        st["log"] = st["log"][-20:]
    _save(st)
    return note


def _in_temp(path):
    p = os.path.realpath(path or "")
    for t in {tempfile.gettempdir(), "/tmp", "/private/tmp", "/var/folders", "/private/var/folders"}:
        t = os.path.realpath(t)
        if p == t or p.startswith(t.rstrip("/") + "/"):
            return True
    return False


@oops.give(False)
def _local_only(roles):
    """polish2-1210: 역할에 든 AI 가 모두 내 컴퓨터(로컬) AI 인가. '구독 없이 로컬만' 으로 정해 둔 사람의 뜻을 지킨다."""
    import config, engines
    names = {config._ref(x)["engine"] for r in roles.values() for x in (r or [])}
    if not names:
        return False
    for n in names:
        e = engines.get(n)
        if e is None or getattr(e, "auth", "") != "local":
            return False
    return True


def _id_of(engine_name):
    for k, v in TYPES.items():
        if engine_name == k:
            return k
    return engine_name


def scan(sync=True):
    """다시 찾기. 결과를 기억하고 돌려준다."""
    tools = []
    for id_ in ORDER:
        try:
            tools.append(check(id_))
        except Exception as e:
            tools.append({"id": id_, "name": NAMES[id_], "state": "none", "say": "확인하지 못했어요.", "error": type(e).__name__})
    note = ""
    if sync:
        try:
            note = _sync_roles(tools)
        except Exception:
            note = ""
    with _lock:
        _last["at"] = time.strftime("%Y-%m-%dT%H:%M:%S")
        _last["tools"] = tools
        if note:
            _last["note"] = note
    with oops.quiet():
        for t in tools:
            if t["id"] == "claude" and t["state"] == "ready":
                claude_versions(t["bin"])
    with oops.quiet():
        _tell_logins(tools)
    with oops.quiet():
        st = _load()
        st["at"], st["tools"] = _last["at"], [{k: v for k, v in t.items() if k != "bin"} for t in tools]
        st["claude"] = dict(_claude)
        _save(st)
    return state()


def state():
    """화면용 (GET /engines 의 connect). bin 자리는 보여 주지 않는다."""
    with _lock:
        tools = [dict({k: v for k, v in t.items() if k != "bin"}) for t in _last["tools"]]
        for t in tools:
            j = _jobs.get(t["id"])
            if j and not j.get("done"):
                t["busy"] = j["do"]
                t["say"] = {"install": "공식 도구를 까는 중이에요.", "login": "로그인 창을 열었어요. 거기서 로그인하면 저절로 붙어요.",
                            "open": "앱을 열었어요. 로그인하면 저절로 붙어요."}.get(j["do"], t.get("say"))
            elif j and j.get("done") and not j.get("ok") and j.get("note"):
                t["note"] = j["note"]
        return {"at": _last["at"], "tools": tools, **({"note": _last["note"]} if _last.get("note") else {})}


def scanned():
    """켠 뒤 한 번은 찾아봤나. 그 앞에는 "쓸 수 있는 AI 가 없다"고 말하지 않는다(켜자마자 작성칸이 잠겼다 풀리던 까닭)."""
    return bool(_last["at"])


def ready_names():
    return [t["id"] for t in _last["tools"] if t.get("state") == "ready"]


# ------------------------------------------------------------------ 연결 단추 (터미널 없이)
def _log(text):
    with suppress(OSError):
        with open(os.path.join(_data_dir(), "detect-connect.log"), "a", encoding="utf-8") as f:
            f.write("%s %s\n" % (time.strftime("%Y-%m-%d %H:%M:%S"), text))


def _watch_until(id_, want, minutes):
    """연결을 누른 뒤 상태가 바뀔 때까지 15초마다 다시 본다(로그인은 브라우저에서 끝나므로)."""
    end = time.time() + minutes * 60
    while time.time() < end:
        time.sleep(15)
        t = check(id_)
        if t.get("state") in want:
            scan()
            return t
    scan()
    return None


def connect(id_, do):
    """POST /engines/connect. 뒤에서 시작하고 바로 돌아온다."""
    if id_ not in NAMES or id_ == "local":
        raise ValueError("연결할 수 없는 AI 예요.")
    if do not in ("install", "login", "open"):
        raise ValueError("do 는 install, login, open 가운데 하나예요.")
    with _lock:
        j = _jobs.get(id_)
        if j and not j.get("done"):
            return state()
        _jobs[id_] = {"do": do, "started": time.time(), "done": False}
    threading.Thread(target=_connect_run, args=(id_, do), daemon=True).start()
    return state()


def _finish(id_, ok, note=""):
    with _lock:
        _jobs[id_].update(done=True, ok=ok, note=note)


def _connect_run(id_, do):
    try:
        if do == "open":
            app = _app(id_)
            if app:
                _run(["/usr/bin/open", app], timeout=15)
            else:
                _run(["/usr/bin/open", {"codex": "https://chatgpt.com/codex"}.get(id_, "https://claude.ai/download")], timeout=15)
            _log("%s open" % id_)
            got = _watch_until(id_, ("ready",), 15)
            _finish(id_, bool(got))
            return
        if do == "install":
            cmd = INSTALL.get(id_)
            if not cmd:
                _finish(id_, False, "이 AI 는 앱에서 깔아요.")
                return
            _log("%s install start" % id_)
            rc, out = _run(["/bin/bash", "-c", cmd], timeout=900)
            _log("%s install rc=%s %s" % (id_, rc, (out or "")[-400:].replace("\n", " ")))
            t = check(id_)
            if t.get("state") == "login":
                do = "login"   # 깔고 나면 로그인 창까지 이어서 연다
            elif t.get("state") == "ready":
                scan()
                _finish(id_, True)
                return
            else:
                scan()
                _finish(id_, False, "설치를 끝내지 못했어요. 인터넷 연결을 확인하고 다시 눌러 주세요.")
                return
        if do == "login":
            b = find_bin(BINS[id_], ENVS[id_])
            if not b:
                _finish(id_, False, "먼저 설치를 눌러 주세요.")
                return
            if id_ == "codex" and _app("codex") and "/ChatGPT.app/" in b:
                _run(["/usr/bin/open", _app("codex")], timeout=15)   # ChatGPT 앱에서 로그인하면 안의 Codex 도 같이 로그인됨
                _log("codex login via ChatGPT app")
            else:
                cmd = {"claude": [b, "auth", "login", "--claudeai"], "codex": [b, "login"], "gemini": [b, "login"]}[id_]
                # 브라우저 로그인 창을 열고, 사용자가 로그인하면 스스로 끝나는 공식 명령. 터미널 창은 띄우지 않는다.
                p = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                     env=_env(), cwd=HOME, start_new_session=True)
                _log("%s login started pid=%s" % (id_, p.pid))
                threading.Thread(target=_reap, args=(p, 15 * 60), daemon=True).start()
            got = _watch_until(id_, ("ready",), 15)
            _finish(id_, bool(got), "" if got else "로그인이 아직 안 끝났어요. 다시 누르면 창을 새로 열어요.")
            return
    except Exception as e:
        _log("%s %s error %s" % (id_, do, e))
        _finish(id_, False, "시작하지 못했어요.")


def _reap(p, limit):
    try:
        p.wait(timeout=limit)
    except Exception:
        with oops.quiet():
            p.terminate()


SOON = 3 * 86400   # 로그인이 끝나기 이만큼 앞서 한 번 알린다


def login_news(tools, told, ends, now):
    """로그인이 풀렸거나 곧 풀릴 AI 의 소식 → ([(AI, 제목, 글)], 다음에 견줄 기록). 같은 일은 한 번만 알린다."""
    news, keep = [], {}
    for t in tools:
        id_, name, was = t["id"], t["name"], told.get(t["id"])
        if t.get("state") == "ready":
            end = ends.get(id_) or 0
            keep[id_] = "ready"
            if 0 < end - now < SOON:
                keep[id_] = "soon:%d" % (end // 86400)
                if was != keep[id_]:
                    news.append((id_, "%s 로그인이 %s 끝나요" % (name, time.strftime("%-m월 %-d일", time.localtime(end))),
                                 "그 전에 Mac 의 설정 > AI 연결에서 다시 로그인해 두면 끊기지 않아요."))
        elif t.get("state") == "login" and was:   # 쓰던 AI 만. 처음부터 로그인하지 않은 AI 는 알릴 것이 아니다
            keep[id_] = "out"
            if was != "out":
                news.append((id_, "%s 로그인이 풀렸어요" % name, "Mac 의 설정 > AI 연결에서 로그인을 누르면 이어져요. 그때까지는 다른 AI 가 대신 답해요."))
        elif was:
            keep[id_] = was
    return news, keep


def _tell_logins(tools):
    if not _store:
        return
    told = _store.get("ai_login_told") or {}
    news, keep = login_news(tools, told, _ends, time.time())
    if keep != told:
        _store.set("ai_login_told", keep)
    for id_, title, text in news:
        _store.notify("alert", title, text, {"level": 3, "open": "ai", "nid": "login-" + id_})
    back = ["login-" + id_ for id_, state in keep.items() if state == "ready" and told.get(id_) not in (None, "ready")]
    if back:   # 다시 로그인했으면 알림을 지운다
        _store.notify("clear", "", "", {"nids": back})


def poke():
    """로그인이 풀렸다는 결과가 왔을 때: 곧 다시 찾는다."""
    _wake.set()


# ------------------------------------------------------------------ 서버에 붙이기
def _loop(every):
    while True:
        try:
            scan()
        except Exception as e:
            _log("scan error %s" % e)
        _wake.wait(every)
        if _wake.is_set():
            _wake.clear()
            time.sleep(5)   # 한꺼번에 여러 번 찔려도 한 번만


LOGIN_HINT = {"claude_code": "설정 > AI 연결에서 Claude 로그인을 누르면 로그인 창이 열려요.",
              "codex": "ChatGPT 앱에서 다시 로그인하면 저절로 이어져요.",
              "agy": "설정 > AI 연결에서 Gemini 로그인을 누르면 로그인 창이 열려요."}


def install(srv):
    """server 모듈. tidyweek 앞에 부른다."""
    every = 3600
    with oops.quiet():
        every = int(config.section("detect").get("every_min") or 60) * 60
    worker = srv.WORKER
    global _store
    _store = srv.STORE
    _claude.update(_load().get("claude") or {})   # 켜자마자부터 번호가 보이게

    raw_state = worker.engines_state

    def engines_state():
        out = raw_state()
        with oops.quiet():
            st = state()
            out["connect"] = st
            by = {_engine_name(t["id"]): t for t in st["tools"]}
            for e in out.get("engines") or []:   # 엔진 줄마다 연결 상태 한 칸(state.engines 에도 실림)
                t = by.get(e.get("name"))
                if t:
                    e["link"] = {k: t.get(k) for k in ("state", "say", "action", "via", "busy", "note") if t.get(k) is not None}
        return out
    worker.engines_state = engines_state
    srv.STORE.engines_fn = engines_state

    raw_login = worker._login_text

    def login_text(eng):
        poke()   # 로그인이 풀린 것을 곧 다시 확인해 설정 화면에도 '로그인만 하면 됨'으로 보이게
        if getattr(eng, "auth", "") == "subscription" and eng.type in LOGIN_HINT and not eng.conf.get("profile"):
            return "Mac 의 %s 로그인이 풀렸어요. %s" % (eng.label, LOGIN_HINT[eng.type])
        return raw_login(eng)
    worker._login_text = login_text

    Bad = srv.Bad

    def r_connect(h, qs):
        d = h.body() or {}
        try:
            return connect(str(d.get("id") or ""), str(d.get("do") or ""))
        except ValueError as e:
            raise Bad(400, str(e))

    def r_scan(h, qs):
        import aiops
        result = scan()
        aiops.refresh(srv.STORE, force=True, codex_only=True)
        return result

    srv.ROUTES += [(r"/engines/connect", "POST", r_connect), (r"/engines/scan", "POST", r_scan)]
    threading.Thread(target=_loop, args=(every,), daemon=True, name="detect").start()
    return True
