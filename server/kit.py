# -*- coding: utf-8 -*-
"""harness-1203·bundle-1210 일 AI 시작 환경과 결과 틀 (모두 규칙으로, AI 를 부르지 않음).

1) 꾸러미(bundle-1210)  run_args(info, text) / plugin_settings(info, text) / mcp_servers(info, text) / notes(info, text, engine)
   plop 이 맡긴 Claude 일은 사용자 개인 설정(전역 플러그인·스킬·사용자 MCP·훅)을 읽지 않고(--setting-sources project,local),
   plop 꾸러미(bundle/bundle.json)에서 이 일에 맞는 것만 --plugin-dir 로 붙인다. 함께 나눠 주는 것은 bundle/plugins/<이름>,
   처음 쓸 때 받는 것은 data/bundle/<이름>(bundle/pack.py get). 사용자 막기 규칙(permissions.deny)은 --settings 로 그대로 옮기고,
   사용자 MCP 는 꾸러미 목록의 규칙에 맞을 때만(목록에 없는 것은 사용자가 단 것이니 늘) 이 일의 --mcp-config 에 넣는다.
   Claude 밖 AI(Codex·Antigravity)에게는 고른 스킬의 쓰는 법 파일 경로를 일 지시문에 적어 준다.
   예전처럼 사용자 플러그인을 쓰려면 "job_kit": {"user_plugins": true}.
   claude.ai 커넥터(캘린더·메일·드라이브 등)는 그런 일에서만 켠다(claudeai_on).

2) 결과 틀  schema(role) / form_note(role) / rebuild(role, said, data)
   claude --json-schema 로 끝맺는 칸을 JSON 으로 받고, 예전 '요약:/바뀐 것:/근거:/파일:/다음:/못 한 것:/내가 할 일:'
   (검토는 '판정:/고칠 것:/요약:/파일:') 줄로 다시 써서 글 끝에 붙인다. 그래서 outgate·nextact·worker 의 읽는 곳은 그대로다.

설정 (data/config.json) "job_kit": {"off": false, "schema": true, "user_plugins": false, "user_mcp": "pick|all|known",
    "sources": "project,local", "plugins": {"이름": "정규식", ...}, "always": [], "claudeai": "auto|on|off"}
"""
from __future__ import annotations
from contextlib import suppress
import devkit
import oldnames
import oops  # c1-1210
import glob
import json
import os
import re
import shutil
import config, permmode

HERE = os.path.dirname(os.path.abspath(__file__))
BUNDLE = os.path.join(HERE, "bundle")
# lean-1218 plop 일이 쓰는 기본 도구(StructuredOutput 결과 틀·MCP 도구는 따로 붙는다)
TOOLS = "Task,Bash,Read,Edit,Write,Skill,WebSearch,WebFetch,ToolSearch,Monitor,TaskStop"
CLAUDEAI = r"캘린더|일정|calendar|gmail|메일|드라이브|drive|구글\s*(문서|시트|슬라이드)|google\s*(docs|sheets|slides)|figma|피그마|bigquery"
# 사용자 설정을 읽지 않아도 늘 막는 것(사용자 막기 규칙은 여기에 더해 옮긴다)
DEFAULT_DENY = ["Read(//**/*.pem)", "Read(//**/*.key)", "Read(//**/.env)", "Read(//**/.env.*)", "Read(//**/credentials.json)",
                "Read(//**/token*.json)", "Read(//**/id_rsa*)", "Read(//**/id_ed25519*)", "Read(~/.ssh/**)"]


def conf():   # 설정 칸 읽기는 config.part 하나로
    return config.part("job_kit")


def data_dir():
    try:
        return config.DATA
    except Exception:
        return os.environ.get("PLOP_DATA") or os.path.join(HERE, "data")


def _cached(cache, path, read):
    try:
        mt = os.path.getmtime(path)
    except OSError:
        return read(None)
    if cache.get("p") != path or cache.get("mt") != mt:
        try:
            cache["v"] = read(path)
        except Exception:
            cache["v"] = read(None)
        cache.update(p=path, mt=mt)
    return cache["v"]


_MF, _OWN = {}, {}


def manifest(path=None):
    """꾸러미 목록(bundle/bundle.json). 파일이 바뀔 때만 다시 읽는다."""
    path = path or os.path.join(BUNDLE, "bundle.json")
    return _cached(_MF, path, lambda p: json.load(open(p, encoding="utf-8")) if p else {"items": []})


def items(kind=None):
    own = os.path.join(os.path.dirname(os.path.abspath(__file__)), "mine", "tools.json")   # 나만 쓰는 도구(mine/ 이 있을 때만)
    got = (manifest().get("items") or []) + (_cached(_OWN, own, lambda p: json.load(open(p, encoding="utf-8")).get("items") or []) if os.path.exists(own) else [])
    out = [it for it in got if isinstance(it, dict) and it.get("name")]
    if kind == "mcp":
        return [it for it in out if it.get("kind") == "mcp"]
    if kind == "kit":   # 일에 붙이는 것(플러그인·스킬)
        return [it for it in out if it.get("kind") in ("plugin", "skills")]
    return out


def rules(c=None):
    """이름 → 켤 때 찾는 말. 설정 plugins 가 덮어쓴다."""
    c = conf() if c is None else c
    r = {it["name"]: it.get("rule") or "" for it in items()}
    for k, v in (c.get("plugins") or {}).items():
        r[str(k).split("@")[0]] = v
    return r


def _bin(name):
    if shutil.which(name):
        return True
    return any(os.access(os.path.join(d, name), os.X_OK) for d in (os.path.expanduser("~/.local/bin"), "/opt/homebrew/bin", "/usr/local/bin"))


def needs_ok(it):
    n = it.get("needs") or {}
    return all(_bin(b) for b in n.get("bin") or []) and all(os.path.exists(os.path.expanduser(a)) for a in n.get("app") or [])


def _hay(info, text=""):
    info = info or {}
    parts = [info.get("title"), info.get("raw"), info.get("cat"), info.get("need"), " ".join(info.get("uses") or [])]
    return " ".join(str(p or "") for p in parts).lower() + "\n" + str(text or "")[:4000].lower()


def _wanted(it, hay, code, keep, r):
    if it["name"] in keep:
        return True
    if code and it.get("code"):
        return True
    rx = r.get(it["name"])
    return bool(rx and re.search(rx, hay, re.I))


BAD = {}       # trust1-1211(963): 이름 → 까닭. 받은 때와 달라져 붙이지 않은 꾸러미(diag 가 한 줄로 보임)
_SHA = {}      # 폴더 → ((가장 새 파일 시각, 파일 수), 확인 값)


def _want_sha(it, d):
    """그 폴더가 맞아야 할 값: 받을 때 적은 .plop-source.json 의 sha256, 없으면 꾸러미 목록(hashes.json·bundle.json)."""
    with suppress(OSError, ValueError):
        v = json.load(open(os.path.join(d, ".plop-source.json"), encoding="utf-8")).get("sha256")
        if v:
            return v
    if it.get("sha256"):
        return it["sha256"]
    try:
        v = json.load(open(os.path.join(BUNDLE, "hashes.json"), encoding="utf-8")).get(it["name"])
        return (v or {}).get("sha256") if isinstance(v, dict) else None
    except (OSError, ValueError):
        return None


def _sha_ok(it, d):
    want = _want_sha(it, d)
    if not want:
        return True   # 값을 모르는 옛 것은 그대로(받을 때부터 적음)
    stamp, n = 0.0, 0
    for root, dirs, files in os.walk(d):
        dirs[:] = [x for x in dirs if x not in (".git", "__pycache__")]
        for f in files:
            with suppress(OSError):
                stamp = max(stamp, os.lstat(os.path.join(root, f)).st_mtime)
            n += 1
    hit = _SHA.get(d)
    if not hit or hit[0] != (stamp, n):
        import importlib.util
        spec = importlib.util.spec_from_file_location("plop_bundle_pack", os.path.join(BUNDLE, "pack.py"))
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        hit = _SHA[d] = ((stamp, n), mod.tree_sha(d))
    if hit[1] != want:
        BAD[it["name"]] = "받은 때와 파일이 달라졌어요"
        return False
    BAD.pop(it["name"], None)
    return True


def item_dir(it):
    """이 Mac 에서 쓸 수 있는 플러그인 폴더(없으면 None). 함께 나눠 주는 것은 bundle/plugins, 받은 것은 data/bundle.
    trust1-1211: 받은 때(또는 꾸러미 목록)의 확인 값과 달라진 폴더는 붙이지 않는다."""
    for d in (os.path.join(BUNDLE, "plugins", it["name"]), os.path.join(data_dir(), "bundle", it["name"])):
        if os.path.isfile(os.path.join(d, ".claude-plugin", "plugin.json")):
            with oops.quiet():
                if not _sha_ok(it, d):
                    continue
            return d
    return None


def pick_items(info, text="", c=None):
    """이 일에 붙일 꾸러미 항목(플러그인·스킬) 목록."""
    c = conf() if c is None else c
    hay = _hay(info, text)
    code = str((info or {}).get("need") or "") == "code"
    keep = set(str(x).split("@")[0] for x in (c.get("always") or []))
    r = rules(c)
    got = [it for it in items("kit") if _wanted(it, hay, code, keep, r) and needs_ok(it)]
    with oops.quiet():   # shot-1211(560)
        import preview
        got = preview.gate_items(got, info)
    return got


def plugin_dirs(info, text="", c=None):
    """(붙일 폴더들, 아직 안 받은 항목들)."""
    dirs, missing = [], []
    for it in pick_items(info, text, c):
        d = item_dir(it)
        if d:
            dirs.append(d)
        elif it.get("ship") == "get":
            missing.append(it)
    mine = os.path.join(data_dir(), "bundle", "mine")   # 사용자가 직접 만든 스킬 묶음(pack.py mine) 은 늘
    if os.path.isfile(os.path.join(mine, ".claude-plugin", "plugin.json")):
        dirs.append(mine)
    return dirs, missing


def user_mode(c):
    return bool(c.get("user_plugins"))


def run_args(info, text="", c=None):
    """claude 에 더할 인자: 사용자 설정 빼기 + 꾸러미 폴더. 끄기·예전 방식이면 []."""
    c = conf() if c is None else c
    if c.get("off"):
        return []
    args = []
    if not user_mode(c):
        args += ["--setting-sources", str(c.get("sources") or "project,local")]
    for d in plugin_dirs(info, text, c)[0]:
        args += ["--plugin-dir", d]
    tl = c.get("tools", TOOLS)   # lean-1218 쓰지 않는 기본 도구(예약·계획 모드·워크트리·노트북·알림 등) 빼기. "" 면 예전처럼 모두
    if tl:
        args += ["--tools", ",".join(tl) if isinstance(tl, list) else str(tl)]
    return args


# ───────────────────────── 사용자 설정에서 옮겨 올 것

_US = {}


def _user_settings(path=None):
    path = path or os.path.expanduser("~/.claude/settings.json")
    return _cached(_US, path, lambda p: json.load(open(p, encoding="utf-8")) if p else {})


def enabled_plugins(path=None):
    """사용자 설정에 켜 둔 플러그인 이름들(이름@출처). 예전 방식(user_plugins)에서만 쓴다."""
    d = _user_settings(path)
    return [k for k, v in (d.get("enabledPlugins") or {}).items() if v]


def user_deny(path=None):
    d = _user_settings(path)
    return [x for x in ((d.get("permissions") or {}).get("deny") or []) if isinstance(x, str)]


def pick_plugins(info, text="", names=None, c=None):
    """예전 방식: 사용자가 켜 둔 플러그인 가운데 이 일에 켤 것(이름@출처)."""
    c = conf() if c is None else c
    names = enabled_plugins() if names is None else names
    hay = _hay(info, text)
    code = str((info or {}).get("need") or "") == "code"
    keep = set(str(x).split("@")[0] for x in (c.get("always") or []))
    r = rules(c)
    code_kit = {it["name"] for it in items() if it.get("code")}
    for short, rx in r.items():
        if rx and re.search(rx, hay, re.I):
            keep.add(short)
    if code:
        keep.update(code_kit)
    return [n for n in names if n.split("@")[0] in keep]


def plugin_settings(info, text="", names=None, c=None):
    """--settings 에 넘길 JSON. 꾸러미 방식: 막기 규칙만(사용자 것 + 기본). 예전 방식: 켜 둔 플러그인 가운데 고른 것만. 끄기면 None.
    (guard.py 가 이 함수를 감싸 PreToolUse 훅을 더한다.)"""
    c = conf() if c is None else c
    if c.get("off"):
        return None
    if user_mode(c):
        names = enabled_plugins() if names is None else names
        if not names:
            return None
        on = set(pick_plugins(info, text, names, c))
        return json.dumps({"enabledPlugins": {n: (n in on) for n in names}}, ensure_ascii=False)
    with oops.quiet():   # perm-1210 Super: 무엇이든 (사용자 막기 규칙도 이 일에는 붙이지 않음)
        if permmode.ultra((info or {}).get("id") if isinstance(info, dict) else None):
            return json.dumps({"permissions": {"deny": []}}, ensure_ascii=False)
    deny = list(DEFAULT_DENY)
    deny += [x for x in user_deny() if x not in deny]
    return json.dumps({"permissions": {"deny": deny}}, ensure_ascii=False)


_UM = {}


def user_mcp(path=None):
    """사용자 MCP(~/.claude.json 의 맨 위 mcpServers). 사용자 설정을 빼면 같이 빠져서, 맞는 것만 이 일에 다시 붙인다."""
    path = path or os.path.expanduser("~/.claude.json")
    d = _cached(_UM, path, lambda p: json.load(open(p, encoding="utf-8")) if p else {})
    m = d.get("mcpServers") if isinstance(d, dict) else None
    return m if isinstance(m, dict) else {}


def mcp_servers(info, text="", c=None, user=None, cwd=None):   # mcp-trim-1217 cwd: 그 폴더에 단 MCP 도 맞을 때만
    """이 일의 --mcp-config 에 더할 서버들 {이름: 설정}. 예전 방식·끄기면 {}(사용자 설정이 그대로 읽힘)."""
    c = conf() if c is None else c
    if c.get("off") or user_mode(c):
        return {}
    mode = str(c.get("user_mcp") or "pick")
    user = user_mcp() if user is None else user
    hay = _hay(info, text)
    r = rules(c)
    keep = set(str(x).split("@")[0] for x in (c.get("always") or []))
    known = {it["name"]: it for it in items("mcp")}
    out = {}
    for name, v in user.items():
        if name == oldnames.GATE or not isinstance(v, dict):
            continue
        it = known.get(name)
        if mode == "all" or (it is None and mode != "known") or (it is not None and _wanted(it, hay, False, keep, r)):
            out[name] = v
    allk = _known_any()   # mcp-trim-1217 폴더에 단 것: 목록에 규칙이 있으면 맞을 때만, 모르는 것은 사용자가 단 것이니 늘
    for name, v in project_mcp(cwd).items():
        if name in out or name == "hub" or not isinstance(v, dict):
            continue
        it = allk.get(MCP_ALIAS.get(name, name))
        if it is None or _wanted(it, hay, False, keep, r):
            out[name] = v
    for name, it in known.items():
        if name in out or name in user or it.get("user_only") or not isinstance(it.get("server"), dict):
            continue
        if needs_ok(it) and _wanted(it, hay, False, keep, r):
            out[name] = dict(it["server"])
    with oops.quiet():   # shot-1211(560) Mac 앱 조작(컴퓨터 사용) 도구는 그 일이 Super 일 때만
        import preview
        out = preview.gate_mcp(out, info)
    return out


# ───────────────────────── mcp-trim-1217 폴더·Codex 에 단 MCP 도 일에 맞을 때만

MCP_ALIAS = {"blender": "blender-mcp", "xcode": "swift-lsp"}   # 폴더·Codex 에 단 이름 → 꾸러미 목록 이름(켜는 규칙을 빌림)
_PJ, _CX = {}, {}


def project_mcp(cwd, path=None):
    """~/.claude.json projects[이 폴더].mcpServers: Claude Code 가 이 폴더에서 일마다 저절로 띄우던 것."""
    if not cwd:
        return {}
    path = path or os.path.expanduser("~/.claude.json")
    d = _cached(_PJ, path, lambda p: json.load(open(p, encoding="utf-8")) if p else {})
    pj = (d.get("projects") or {}) if isinstance(d, dict) else {}
    for key in (str(cwd).rstrip("/"), os.path.realpath(str(cwd))):
        v = pj.get(key)
        m = v.get("mcpServers") if isinstance(v, dict) else None
        if isinstance(m, dict) and m:
            return m
    return {}


def _known_any():
    return {it["name"]: it for it in items()}


def plugin_mcp(dirs):
    """붙일 플러그인 가운데 자기 MCP 를 띄우는 폴더(--strict-mcp-config 면 같이 꺼진다)."""
    out = []
    for d in dirs or []:
        if os.path.isfile(os.path.join(d, ".mcp.json")):
            out.append(d)
            continue
        try:
            pj = json.load(open(os.path.join(d, ".claude-plugin", "plugin.json"), encoding="utf-8"))
        except (OSError, ValueError):
            continue
        if isinstance(pj, dict) and pj.get("mcpServers"):
            out.append(d)
    return out


def strict(info, text="", c=None):
    """이 일을 --strict-mcp-config 로 띄울까. 설정 job_kit.strict=false 면 늘 예전 그대로."""
    c = conf() if c is None else c
    if c.get("off") or user_mode(c) or c.get("strict") is False:
        return False
    try:
        return not plugin_mcp(plugin_dirs(info, text, c)[0])
    except Exception as _oops_e:
        oops.note(_oops_e)
        return False


def codex_mcp(path=None):
    """~/.codex/config.toml 에 단 MCP 이름들."""
    path = path or os.path.join(os.environ.get("CODEX_HOME") or os.path.expanduser("~/.codex"), "config.toml")
    return _cached(_CX, path, lambda p: re.findall(r"(?m)^\[mcp_servers\.([A-Za-z0-9_-]+)\]\s*$", open(p, encoding="utf-8").read()) if p else [])


def codex_mcp_off(info, text="", c=None):
    """Codex 일에 더할 인자: 꾸러미 목록에 규칙이 있는데 이 일에 안 맞는 MCP 는 끈다(node_repl 은 codex.py 가 따로)."""
    c = conf() if c is None else c
    if c.get("off") or c.get("strict") is False:
        return []
    hay, r, known = _hay(info, text), rules(c), _known_any()
    keep = set(str(x).split("@")[0] for x in (c.get("always") or []))
    out = []
    for name in codex_mcp():
        if name == "node_repl":
            continue
        it = known.get(MCP_ALIAS.get(name, name))
        if it is not None and not _wanted(it, hay, False, keep, r):
            out += ["-c", "mcp_servers.%s.enabled=false" % name]
    return out


def _skill_files(d):
    return sorted(glob.glob(os.path.join(d, "skills", "*", "SKILL.md")))


def notes(info, text="", engine=""):
    """일 지시문에 붙일 글: 아직 안 받은 꾸러미 항목 안내, Claude 밖 AI 에겐 고른 스킬의 쓰는 법 파일."""
    c = conf()
    if c.get("off"):
        return ""
    try:
        dirs, missing = plugin_dirs(info, text, c)
    except Exception:
        return ""
    out = []
    if engine != "claude_code" or user_mode(c):
        files = [f for d in dirs for f in _skill_files(d)][:8]
        if files:
            out.append("[꾸러미 스킬] 이 일에 맞는 쓰는 법 파일이다. 맞으면 먼저 읽고 따른다(아니면 무시).\n" + "\n".join("- " + f for f in files))
    if missing:
        py = os.path.join(BUNDLE, "pack.py")
        lines = ["- %s: `%s` 로 받은 뒤 %s/bundle/%s/skills/*/SKILL.md 를 읽고 따른다%s" % (
            it["name"], devkit.command(py, "get", it["name"]), data_dir(), it["name"], " (화면을 누르거나 분해하는 도구라 쓸 때 권한 카드를 거친다)" if it.get("ask") else "")
            for it in missing[:4]]
        out.append("[꾸러미에서 받을 것] 이 일에 쓸모 있는 도구지만 아직 이 Mac 에 없다. 꼭 필요할 때만 받는다(받으면 다음 일부터 저절로 붙는다).\n" + "\n".join(lines))
    return ("\n\n" + "\n\n".join(out)) if out else ""


def claudeai_on(info, text="", allow=None, c=None):
    """claude.ai 커넥터를 이 실행에 붙일까. 바깥 연결 일(캘린더·메일·드라이브…)이거나 연결 도구를 열어 준 때만."""
    c = conf() if c is None else c
    mode = str(c.get("claudeai") or "auto")
    if c.get("off") or mode == "on":
        return True
    if mode == "off":
        return False
    if any("claude_ai" in str(a) for a in (allow or [])):
        return True
    return bool(re.search(CLAUDEAI, _hay(info, text), re.I))


# ───────────────────────── 결과 틀

def _s(desc):
    return {"type": "string", "description": desc}


WORK = {
    "type": "object",
    "properties": {
        "summary": _s("요약: 무엇을 해서 어떻게 됐는지 한두 문장, 60자 안, 끝맺은 완결된 문장, 쉬운 해요체"),
        "changes": {"type": "array", "maxItems": 3, "description": "바뀐 것: 한 가지에 하나(전→후, 각 쪽 짧게). 알아보기·답하기만 했으면 []",
                    "items": {"type": "object", "properties": {"before": _s("전"), "after": _s("후")}, "required": ["before", "after"]}},
        "evidence": {"type": "array", "maxItems": 3, "items": {"type": "string"}, "description": "근거: 돌려 본 시험·읽은 자료·확인한 화면, 한 줄씩"},
        "file": _s("파일: 결과 파일 경로 하나만(작업 폴더 기준이나 절대 경로). 마크다운 링크·따옴표·설명을 붙이지 않는다. 없으면 빈 글자"),
        "next": {"type": "array", "maxItems": 2, "description": "다음: 곧바로 plop 에게 이어 맡길 만한 걸음(뚜렷할 때만). 없으면 []",
                 "items": {"type": "object", "properties": {"label": _s("단추 이름, 8자 안팎, 동사로 끝남"), "ask": _s("누르면 plop 에게 맡길 말 한 문장")},
                           "required": ["label", "ask"]}},
        # plopfix-539: 사용자에게 영향 있는 것만. 원래 실패하던 시험 같은 속사정은 근거·결과 파일로.
        "missed": _s("못 한 것: 맡긴 일 가운데 끝내지 못해 사용자에게 영향이 있는 것만 한 줄. 무엇이 어떻게 되는지와 사용자가 할 일이 있는지까지 쉬운 말로. "
                     "네가 고칠 수 있는 것은 끝내고 보고하고, 원래부터 실패하던 시험·관계없는 문제 같은 속사정은 근거에만. 없으면 빈 글자"),
        "mine": {"type": "array", "maxItems": 3, "description": "내가 할 일: AI 가 절대 대신할 수 없는 것만(결과를 켜 보거나 보는 확인은 여기 말고 글의 '확인할 것:' 줄로). 없으면 []",
                 "items": {"type": "object", "properties": {"title": _s("할 일 이름 20자 안팎"), "how": _s("무엇을 어디서 어떻게, 한두 문장"),
                                                            "due": _s("오늘·내일·이번 주·12월 5일 15시처럼")}, "required": ["title", "how", "due"]}},
    },
    "required": ["summary", "changes", "evidence", "file", "next", "missed", "mine"],
}

REVIEW = {
    "type": "object",
    "properties": {
        "checks": {"type": "array", "minItems": 1, "maxItems": 6, "items": {"type": "object", "properties": {
            "criterion": _s("시작 전 기준 문구 그대로"),
            "result": {"type": "string", "enum": ["통과", "안 됨", "확인 못 함"]},
            "how": _s("직접 확인한 자료나 실행 결과. 확인 못 함이면 까닭")}, "required": ["criterion", "result", "how"]}},
        "verdict": {"type": "string", "enum": ["통과", "고칠 것 있음", "확인 못 함"], "description": "모든 필수 기준이 근거와 함께 통과해야 통과"},
        "fixes": {"type": "array", "maxItems": 5, "items": {"type": "string"}, "description": "고칠 것: 어디의 무엇이 왜 문제인지·어떻게 고치면 되는지 한두 문장씩. 통과면 []"},
        "summary": _s("요약: 검토 결과 한 문장, 쉬운 말"),
    },
    "required": ["checks", "verdict", "fixes", "summary"],
}


def schema(role, light=False, c=None):
    """이 실행에 쓸 결과 틀(JSON 글) 또는 None."""
    c = conf() if c is None else c
    if c.get("off") or c.get("schema") is False or light:
        return None
    if role == "work":
        return json.dumps(WORK, ensure_ascii=False)
    if role == "review":
        return json.dumps(REVIEW, ensure_ascii=False)
    return None


def form_note(role):
    if role == "review":
        return ("\n\n[결과 틀] 검토를 마치면 마지막에 StructuredOutput 도구로 결과 틀을 채운다(checks=기준마다 결과와 근거, verdict=판정, fixes=고칠 것, summary=요약). "
                "틀을 채웠으면 '확인:/판정:/고칠 것:/요약:/파일:' 줄은 글에 다시 쓰지 않는다.")
    return ("\n\n[결과 틀] 일을 마치면 마지막에 StructuredOutput 도구로 결과 틀을 채운다. 칸은 위 '마지막 답의 끝' 줄들과 같은 뜻이다"
            "(summary=요약, changes=바뀐 것, evidence=근거, file=파일, next=다음, missed=못 한 것, mine=내가 할 일). "
            "틀을 채웠으면 그 일곱 줄은 글에 다시 쓰지 않는다. '일정 적기:', '확인할 것:', '아이폰:', '고르기:', '시안:', '다시 켜기:' 처럼 틀에 없는 줄은 예전처럼 글에 쓴다. "
            "틀은 [단계]·[검토] 표시와 마지막 말까지 다 쓴 뒤 맨 끝에 한 번만 채운다.")


WORK_KEYS = r"(?:요약|바뀐\s*것|근거|파일|다음|못\s*한\s*것|내가\s*할\s*일)"


def _one(s):
    return " ".join(str(s or "").split()).strip()


def clean_path(p):
    """'[이름](경로)', '`경로`', '경로 (설명)' 같은 것을 경로만으로."""
    p = _one(p)
    m = re.search(r"\]\(([^)]+)\)", p)
    if m:
        p = m.group(1)
    p = p.strip("`'\"<> ")
    if p.startswith("file://"):
        p = p[7:]
    p = re.sub(r"\s+[(（].*$", "", p) if re.search(r"\.[A-Za-z0-9]{1,6}\s+[(（]", p) else p
    return p


def lines(role, data):
    """틀 → 예전 끝맺는 줄들."""
    d = data if isinstance(data, dict) else {}
    out = []
    if role == "review":
        import verify
        return verify.lines(dict(d, shot=""))
    out.append("요약: " + _one(d.get("summary")))
    ch = [c for c in (d.get("changes") or []) if isinstance(c, dict) and (_one(c.get("before")) or _one(c.get("after")))]
    if ch:
        for c in ch[:3]:
            b, a = _one(c.get("before")), _one(c.get("after"))
            out.append("바뀐 것: %s → %s" % (b, a) if b else "바뀐 것: " + a)
    else:
        out.append("바뀐 것: 없음")
    for e in [x for x in (d.get("evidence") or []) if _one(x)][:3]:
        out.append("근거: " + _one(e))
    f = clean_path(d.get("file"))
    out.append("파일: " + (f if f and not re.match(r"^(없음|none|null|-)$", f, re.I) else "없음"))
    nx = [n for n in (d.get("next") or []) if isinstance(n, dict) and _one(n.get("label"))]
    if nx:
        for n in nx[:2]:
            out.append("다음: %s | %s" % (_one(n.get("label")), _one(n.get("ask"))))
    else:
        out.append("다음: 없음")
    if _one(d.get("missed")) and not re.match(r"^(없음|없어요|없습니다)", _one(d.get("missed"))):
        out.append("못 한 것: " + _one(d.get("missed")))
    for m in (d.get("mine") or [])[:3]:
        if isinstance(m, dict) and _one(m.get("title")):
            out.append("내가 할 일: %s | %s | %s" % (_one(m.get("title")), _one(m.get("how")), _one(m.get("due")) or "이번 주"))
    return out


def strip_end(role, said):
    """글에서 틀이 대신할 끝맺는 줄을 뺀다(다른 줄은 둔다)."""
    t = str(said or "")
    if role == "review":
        m = re.search(r"^\s*(?:확인|판정)\s*[:：]", t, re.M)
        if m:
            t = t[:m.start()]
        t = re.sub(r"^\s*(?:요약|파일)\s*[:：].*$", "", t, flags=re.M)
    else:
        t = re.sub(r"^\s*%s\s*[:：].*$" % WORK_KEYS, "", t, flags=re.M)
    return re.sub(r"\n{3,}", "\n\n", t).strip()


def rebuild(role, said, data):
    """AI 의 마지막 글 + 틀 → plop 이 읽는 결과 글."""
    body = strip_end(role, said)
    tail = "\n".join(lines(role, data))
    return (body + "\n\n" + tail) if body else tail


def structured(m):
    """claude 의 result 줄에서 틀 값(dict)을 꺼낸다. 없으면 None."""
    so = m.get("structured_output") if isinstance(m, dict) else None
    if isinstance(so, str):
        try:
            so = json.loads(so)
        except ValueError:
            so = None
    return so if isinstance(so, dict) else None

# choice-1210 '고르기:' 줄은 틀 밖
