# -*- coding: utf-8 -*-
"""Claude Code (`claude -p`, 구독 로그인). 허락이 필요한 동작은 approve.py 를 거쳐 플롭 카드로 묻는다."""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import json, os, shlex, sys

import config
import oldnames
from .cli import CliEngine, CliRun

import re
import connectors, permissions, permmode
try:   # harness-1203 일 AI 시작 환경 좁히기·결과 틀
    import kit
except Exception:
    kit = None
try:   # sandbox-1203 고치기 일을 macOS 샌드박스 안에서
    import jobsbox
except Exception:
    jobsbox = None
try:   # verify-1203 직접 돌려 보는 검토의 결과 틀
    import verify
except Exception:
    verify = None
_ALLOW_OK = re.compile(r"^mcp__[A-Za-z0-9_.-]+$")


@oops.give(False)
def _super(req):
    """macallow-1211-super 이 일이 Super 단계인가 (permmode). 틀리면 아님."""
    return bool(permmode.ultra(getattr(req, "job_id", None)))


def _project_notes(cwd, limit=12000):
    """Super 일은 프로젝트 설정 파일(막기 규칙이 든 .claude/settings.json)을 읽지 않으므로, 그 안내 글(CLAUDE.md)만 글로 붙인다.
    작업 폴더에서 집 폴더까지 올라가며 찾고, 가까운 것부터."""
    home = os.path.expanduser("~")
    out, seen, d = [], set(), os.path.abspath(cwd or home)
    while True:
        for name in ("CLAUDE.md", os.path.join(".claude", "CLAUDE.md")):
            p = os.path.join(d, name)
            if p not in seen and os.path.isfile(p):
                seen.add(p)
                with suppress(OSError):
                    out.append("(%s)\n%s" % (p, open(p, encoding="utf-8", errors="replace").read().strip()))
        if d == home or d == os.path.dirname(d) or not d.startswith(home):
            break
        d = os.path.dirname(d)
    text = "\n\n".join(out)[:limit]
    return ("\n\n[프로젝트 안내 (CLAUDE.md)]\n" + text) if text else ""


def _no_project_rules(cmd):
    """Super: 프로젝트·사용자 설정 파일의 막기·묻기 규칙을 읽지 않게 (--setting-sources local).
    사용자의 Chrome 을 붙인 일은 작업 폴더의 settings.local.json 도 읽지 않는다. 거기 적힌 env 나 훅으로 Chrome 앞의 문을 끄거나 입력을 바꿀 수 있다."""
    cmd = list(cmd)
    own = "" if "--chrome" in cmd else "local"
    if "--setting-sources" in cmd:
        i = cmd.index("--setting-sources")
        if i + 1 < len(cmd):
            cmd[i + 1] = own
            return cmd
    return cmd + ["--setting-sources", own]


def _folder_locked(cwd):
    """작업 폴더의 settings.local.json 에 허용 말고 다른 것(막기, 훅, 환경 변수 따위)이 적혀 있나. 모르면 그렇다고 본다.
    Chrome 을 붙인 일은 그 파일을 읽지 않으므로, 이런 폴더에는 Chrome 을 붙이지 않는다. Claude Code 처럼 저장소 맨 위와 본 저장소의 것도 본다."""
    try:
        top = here = os.path.realpath(cwd or os.getcwd())
        while not os.path.exists(os.path.join(top, ".git")) and os.path.dirname(top) != top:
            top = os.path.dirname(top)
        dirs, link = [here, top], os.path.join(top, ".git")
        if os.path.isfile(link):   # 딸린 작업 자리(worktree)
            with open(link, encoding="utf-8") as f:
                git = os.path.join(top, f.read().split("gitdir:", 1)[1].strip())
            common = os.path.join(git, "commondir")
            if os.path.lexists(common):
                if not os.path.isfile(common):
                    return True
                with open(common, encoding="utf-8") as f:
                    dirs.append(os.path.dirname(os.path.realpath(os.path.join(git, f.read().strip()))))
        for p in [os.path.join(d, ".claude", "settings.local.json") for d in dirs]:
            if not os.path.lexists(p):
                continue
            if not os.path.isfile(p):
                return True
            with open(p, encoding="utf-8-sig") as f:
                own = json.load(f)
            rules = own.pop("permissions", None) or {}
            if any(v not in ({}, [], None) for v in [*own.values(), *(v for k, v in rules.items() if k not in ("allow", "additionalDirectories"))]):
                return True
        return False
    except Exception:
        return True


_LEAN = {}


def lean_args(conf):
    """talkfast-1203 대화·나누기는 Mac 에 깔린 플러그인·훅·스킬 없이 켠다.
    잼: 지금 방식은 켜질 때 플러그인 18개의 훅 사건 12개가 돌아 켜지는 데 1.1~6.5초, 끄면 0.2~0.7초.
    (일 하기는 그대로: 스킬과 허락 훅이 필요할 수 있다.) 설정 engines.claude.lean=false 면 예전처럼."""
    if conf.get("lean") is False:
        return []
    base = config.profile_dir(conf) or os.path.expanduser("~/.claude")
    p = os.path.join(base, "settings.json")
    try:
        mt = os.path.getmtime(p)
    except OSError:
        mt = 0
    cached = _LEAN.get(p)
    if not cached or cached["at"] != mt:
        try:
            with open(p, encoding="utf-8") as f:
                plugins = json.load(f).get("enabledPlugins") or {}
        except Exception:
            plugins = {}
        s = {"disableAllHooks": True}
        if isinstance(plugins, dict) and plugins:
            s["enabledPlugins"] = {k: False for k in plugins}
        _LEAN[p] = {"at": mt, "args": ["--settings", json.dumps(s, ensure_ascii=False), "--disable-slash-commands"]}
    return list(_LEAN[p]["args"])


COMPACT_WINDOW = 200000


def compact_env(conf, env):
    """fast5-1223 길어진 일은 문맥이 20만 토큰에 가까워지면(16만 7천쯤) 앞을 간추려 이어 가게 한다.
    100만 문맥 모델은 그냥 두면 40만~100만까지 쌓이고, 도구를 한 번 부를 때마다 그것을 모두 다시 읽는다. 잰 것으로 일 토큰의 셋 가운데 둘이 다시 읽기였다.
    설정 engines.claude.compact_window 로 바꾼다(10만 이상, 0 이면 Claude Code 에 맡긴다). 사용자가 환경에 직접 정해 두었으면 그대로 둔다."""
    try:
        size = int(COMPACT_WINDOW if conf.get("compact_window") is None else conf["compact_window"])
    except (TypeError, ValueError):
        size = COMPACT_WINDOW
    if size <= 0 or env.get("CLAUDE_CODE_AUTO_COMPACT_WINDOW"):
        return {}
    return {"CLAUDE_CODE_AUTO_COMPACT_WINDOW": str(max(100000, size))}


class ClaudeCode(CliEngine):
    type = "claude_code"
    isolated_verify = True  # req.sbx의 읽기·쓰기 범위를 실제 명령에 적용하는 실행기
    label = "Claude"
    host = "api.anthropic.com"
    auth = "subscription"
    bins = ("claude", "~/.claude/local/claude")
    env_var = "PLOP_CLAUDE"
    login_hint = "설정 > AI 연결에서 Claude 로그인을 누르면 로그인 창이 열려요."
    nudge = False  # 예전 동작 그대로: 끝맺는 말이 없어도 다시 묻지 않는다
    keeps_warm = True
    folds = True   # compact_env. 16만 토큰 코드 일을 1만으로 간추려 이어도 앞의 것을 모두 기억했고, Opus·Sonnet 을 서로 바꿔 이어도 같았다

    def __init__(self, name, conf):
        super().__init__(name, conf)
        if self.conf.get("use_api_key"):
            self.auth = "key"
            self.login_hint = "계정-관리하기.command 로 '%s' 의 Claude API 키를 확인해 주세요." % self.name
        elif config.profile_dir(self.conf):
            self.login_hint = "계정-관리하기.command 로 '%s' 계정에 다시 로그인해 주세요." % self.name

    def available(self):
        if not super().available():
            return False
        if self.conf.get("use_api_key") and (self.conf.get("key") or self.conf.get("key_file") or self.conf.get("key_env")):
            return bool(config.secret(self.conf))
        return True

    def models(self):
        """고를 수 있는 모델 이름. 설정 engines.claude.models 가 앞선다."""
        got = self.conf.get("models")
        if isinstance(got, list) and got:
            return list(got)
        if hasattr(self, "_reported_models"):
            return list(self._reported_models)
        import modelchoice
        return [row[0] for row in modelchoice.LABELS.get(self.type, ())]

    def routing_models(self):
        return self.models() if hasattr(self, "_reported_models") else self.models() or None

    def env(self, req):
        """종량제 키가 섞여 들어가지 않게 지운다. 구독 로그인만 쓴다. (설정에 "use_api_key": true 면 키 보관소(key)/key_file/환경변수 API 키를 주입)"""
        env = dict(os.environ)
        if not self.conf.get("use_api_key"):
            for k in ("ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "ANTHROPIC_BASE_URL", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX"):
                env.pop(k, None)
        else:
            key = config.secret(self.conf)
            if key:
                env["ANTHROPIC_API_KEY"] = key
                env.pop("ANTHROPIC_AUTH_TOKEN", None)
        pdir = config.profile_dir(self.conf)
        if pdir:
            env["CLAUDE_CONFIG_DIR"] = pdir
            env.pop("CLAUDE_CODE_OAUTH_TOKEN", None)
        env.update(config.extra_env(self.conf))
        try:
            wait = permissions.ask_wait_min()
        except Exception:
            wait = 60
        env["MCP_TOOL_TIMEOUT"] = str((wait + 10) * 60000)  # 확인 카드 답을 기다리는 시간(설정 ask_wait_min)보다 조금 길게
        return env

    def _kit(self, req):
        """harness-1203 이 실행에 켤 플러그인(--settings), claude.ai 커넥터, 결과 틀. kit.py 가 없거나 틀리면 예전 그대로."""
        out = {"settings": None, "claudeai": True, "schema": None, "note": "", "args": [], "mcp": {}}   # bundle-1210 args·mcp
        if kit is None:
            return out
        with oops.quiet():
            info = getattr(req, "job", None) or {}
            if req.tools == "full":   # 대화·나누기·검토(읽기 도구)는 talkfast-1203 의 lean_args 가 플러그인·훅을 끈다
                out["settings"] = kit.plugin_settings(info, req.prompt)
                out["claudeai"] = kit.claudeai_on(info, req.prompt, getattr(req, "allow", None))
                if hasattr(kit, "run_args"):   # bundle-1210 사용자 설정 빼고 plop 꾸러미에서 맞는 것만, 사용자 MCP 는 맞을 때만
                    out["args"] = kit.run_args(info, req.prompt)
                    # mcp-trim-1217 폴더에 단 MCP 가 일마다 뜨던 것: 막고(strict) 맞는 것만 다시 붙인다
                    out["strict"] = hasattr(kit, "strict") and not out["claudeai"] and kit.strict(info, req.prompt)
                    out["mcp"] = (kit.mcp_servers(info, req.prompt, cwd=getattr(req, "cwd", None)) if out["strict"]
                                  else kit.mcp_servers(info, req.prompt))
            if ((req.role == "work" and req.tools == "full") or (req.role == "review" and req.tools in ("read", "full"))) and not req.plain:
                out["schema"] = kit.schema(req.role, light=bool(getattr(req, "light", False)))
                if out["schema"]:
                    out["note"] = kit.form_note(req.role)
                if out["schema"] and getattr(req, "verify", False) and verify is not None:   # verify-1203 기준마다 돌려 본 결과를 받는 틀
                    out["schema"], out["note"], out["verify"] = verify.schema(req.most), verify.form_note(), True
        return out

    def start(self, req):
        cmd = [self.bin(), "-p"]
        k = self._kit(req)
        sup = req.tools == "full" and _super(req)   # macallow-1211-super
        if sup:
            req.system = (req.system or "") + _project_notes(getattr(req, "cwd", None))
        req._schema = ("verify" if k.get("verify") else req.role) if k["schema"] else None
        sb = getattr(req, "sbx", None) if jobsbox is not None else None
        if sb:   # sandbox-1203 고치기 일: 사본만 쓰기 허용인 샌드박스 설정을 --settings 에 합치고, 지킬 것을 알린다
            req.system = (req.system or "") + sb.get("note", "")
            k["settings"] = jobsbox.merge(k["settings"], sb["settings"])
        if k["note"]:
            req.system = (req.system or "") + k["note"]
        if req.tools == "none":
            cmd += ["--output-format", "json", "--tools", "", "--strict-mcp-config"]
            cmd += lean_args(self.conf)   # talkfast-1203
            if req.system:
                cmd += ["--append-system-prompt", req.system]
        elif req.tools == "read":
            allow = [a for a in (getattr(req, "allow", None) or []) if _ALLOW_OK.match(str(a))]
            alone = bool(allow) and getattr(req, "light", False)   # 사람 없이 메일·일정을 읽는 확인: 남이 쓴 글을 읽는 동안 인터넷이나 다른 파일에 닿지 않게 한다 (Read 는 긴 결과를 이어 읽을 때 쓴다)
            cmd += ["--output-format", "stream-json", "--verbose", "--include-partial-messages",
                    "--tools", "Read" if alone else "Read,Glob,Grep,WebSearch,WebFetch", "--strict-mcp-config", "--append-system-prompt", req.system]
            with oops.quiet():   # plopcheck-1201: plop 쓰는 법, 허용 단계가 넓으면 문서·데스크탑·다운로드도 읽기 (작업 폴더 밖 Read 는 -p 에서 거절되던 것)
                for d in () if alone else permissions.talk_read_dirs():
                    cmd += ["--add-dir", d]
            if not any(a.startswith("mcp__plugin_") for a in allow):   # talkfast-1203 열어 줄 연결이 플러그인에서 온 것이면 플러그인을 끄지 않는다
                cmd += lean_args(self.conf)
            if allow:  # v1.13 바깥 연결: 캘린더 같은 연결의 "보기" 도구만 연다. 여기 없는 도구는 -p 에서 저절로 거절된다
                cmd += ["--allowedTools", ",".join(allow)]
                with oops.quiet():
                    rest = connectors.others(allow, self.name)
                    if rest:
                        cmd += ["--disallowedTools", ",".join(rest)]
                    if not connectors.strict_ok():
                        cmd.remove("--strict-mcp-config")
            elif permissions.mode("web") == "allow":   # -p 에서는 허락받지 않은 도구가 저절로 거절된다. 폴더의 허용 목록에 적혀 있지 않아도 plop 의 허락(인터넷에서 찾고 읽기)을 따라, 날씨·환율을 찾아 답하게 한다
                cmd += ["--allowedTools", "WebSearch,WebFetch"]
        else:
            os.makedirs(os.path.join(req.data_dir, "run"), exist_ok=True)
            cfg = os.path.join(req.data_dir, "run", "mcp-%s%s.json" % (req.job_id, req.tag))
            with open(cfg, "w", encoding="utf-8") as f:
                json.dump({"mcpServers": {**{n: v for n, v in (k.get("mcp") or {}).items() if n == "plop" or not getattr(req, "light", False)}, oldnames.GATE: {"command": sys.executable or "python3", "args": [os.path.join(req.here, "approve.py")],
                                                  "env": dict({"PLOP_URL": req.plop_url, "PLOP_JOB_ID": str(req.job_id)},
                                                              **({"PLOP_SBX": json.dumps({"roots": sb["roots"], "cwd": sb["cwd"],   # sandbox-1203 approve.py 가 밖에서 다시 돌리기를 거른다
                                                                                         "log": os.path.join(req.data_dir, "run", "sbx-%s%s.log" % (req.job_id, req.tag))},
                                                                                        ensure_ascii=False)} if sb else {}))}}}, f)
            with suppress(OSError):
                os.chmod(cfg, 0o600)   # bundle-1210 사용자 MCP 설정이 들어갈 수 있어 나만 읽게
            cmd += ["--output-format", "stream-json", "--verbose", "--mcp-config", cfg,
                    "--permission-prompt-tool", "mcp__%s__approve" % oldnames.GATE, "--append-system-prompt", req.system]
            cmd += ["--disallowedTools", "AskUserQuestion" + (",Edit,Write,NotebookEdit,MultiEdit" if getattr(req, "verify", False) else "")]   # 1.16.5 사람이 옆에 없다: 되묻는 도구는 답이 오지 않아 일이 헛돈다 (verify-1203 검토는 고치는 도구도 없이)
            if sup:
                with oops.quiet():   # 로그인된 웹을 누르는 일: 사용자의 Chrome 을 붙인다
                    import preview
                    chrome = preview.claude_chrome(req)
                    if chrome and _folder_locked(req.cwd):
                        cmd[cmd.index("--append-system-prompt") + 1] += "\n\n이 작업 폴더의 .claude/settings.local.json 에 허용 말고 다른 설정이 있거나 그 파일을 읽을 수 없어 사용자의 Chrome 은 붙이지 않았다. Chrome 이 꼭 필요했으면 요약에 이 까닭을 적는다."
                    elif chrome:
                        # Chrome 도구는 허락 도구(approve)를 안 거치고 스스로 판정하는 때가 있다. 훅은 늘 먼저 불리므로 문은 여기에 건다
                        # Claude Code 는 훅이 고장 나거나 시간을 넘기면 도구를 그냥 돌린다. onFailure 와 exit 2 로 그때도 막는다 (onFailure 를 모르는 옛 판은 exit 2 만). -Es: 환경 변수로 다른 모듈을 끼워 넣지 못하게
                        gate = "PLOP_JOB_ID=%s PLOP_URL=%s %s -Es %s --hook || exit 2" % tuple(shlex.quote(str(x)) for x in (
                            req.job_id, req.plop_url, sys.executable or "python3", os.path.join(req.here, "approve.py")))
                        own = json.loads(k["settings"] or "{}")
                        own["disableAllHooks"] = False   # 작업 폴더의 settings.local.json 이 훅을 모두 꺼도 이 문은 남는다
                        own.setdefault("hooks", {}).setdefault("PreToolUse", []).append(
                            {"matcher": "mcp__claude-in-chrome__.*", "hooks": [{"type": "command", "command": gate, "timeout": 86400, "onFailure": "block"}]})
                        k["settings"] = json.dumps(own, ensure_ascii=False)
                        cmd[cmd.index("--append-system-prompt") + 1] += chrome
                        cmd += ["--chrome"]   # 문을 단 뒤에만 붙인다
            if not getattr(req, "light", False) and k.get("strict") and "--chrome" not in cmd:   # mcp-trim-1217 (Super 도: 권한이 아니라 띄우는 도구만 줄임, 사용자 Chrome 을 붙인 일은 그대로)
                cmd += ["--strict-mcp-config"]
            if getattr(req, "light", False):   # 가벼운 일은 허락 중계만 달고 시작한다 (Mac 에 깔린 다른 도구 묶음을 읽지 않아 시작이 빠르고 덜 든다)
                cmd += ["--strict-mcp-config"]
        if k["settings"]:
            cmd += ["--settings", k["settings"]]   # harness-1203 켜 둔 플러그인 가운데 이 일에 맞는 것만 (훅·스킬·MCP 덜 읽음)
        cmd += [str(a) for a in (k.get("args") or [])]   # bundle-1210 --setting-sources·--plugin-dir
        if sup:   # macallow-1211-super ~/Work 같은 프로젝트 설정의 막기 규칙(rm·sudo·비밀·운영 서버)이 Super 에도 걸리던 것
            cmd = _no_project_rules(cmd)
        if k["schema"]:
            cmd += ["--json-schema", k["schema"]]   # harness-1203 끝맺는 칸을 JSON 으로 받는다 (parse 가 예전 줄로 바꿔 붙임)
        if req.model:
            cmd += ["--model", req.model]
        eff = getattr(req, "effort", "")
        if eff in ("low", "medium", "high", "xhigh", "max") and "haiku" not in str(req.model or "").lower():
            cmd += ["--effort", eff]   # v1.15.1 일의 난이도에 맞춘 노력
        if req.resume:
            cmd += ["--resume", req.resume]
        cmd += [str(a) for a in self.conf.get("extra_args") or []]
        env = self.env(req)
        with oops.quiet():   # meter-1203 일마다 사용량 기록 (OpenTelemetry → plop 안의 작은 수집기, otel.py)
            import otel
            env.update(otel.env(req, mcp=oldnames.GATE if req.tools not in ("none", "read") else ""))
        if req.tools == "full":
            env.update(compact_env(self.conf, env))
        if not k["claudeai"]:
            env["ENABLE_CLAUDEAI_MCP_SERVERS"] = "false"   # harness-1203 캘린더·메일·드라이브 일이 아니면 claude.ai 커넥터를 붙이지 않는다
        if req.tools == "read" and getattr(req, "warm", False) and not getattr(req, "allow", None) and self.conf.get("warm") is not False:
            with oops.quiet():   # talkfast-1203 대화는 켜 둔 Claude 로 (쓰는 중·못 켜면 예전 길)
                from . import claudewarm
                return claudewarm.WarmTalk(self, req, cmd, env, cold=lambda: CliRun(self, req, cmd, stdin_text=req.prompt, env=env))
        return CliRun(self, req, cmd, stdin_text=req.prompt, env=env)

    def parse(self, m, state, req):
        t = m.get("type")
        if t and "rate_limit" in str(t):
            yield {"t": "log", "line": json.dumps(m, ensure_ascii=False)}
        elif t == "assistant":
            kinds = [str(c.get("type")) + (":" + str(c.get("name")) if c.get("type") == "tool_use" else "")
                     for c in ((m.get("message") or {}).get("content") or []) if isinstance(c, dict)]
            yield {"t": "log", "line": "assistant %s" % ",".join(kinds)}
        elif t == "result":
            yield {"t": "log", "line": "result %s is_error=%s keys=%s" % (m.get("subtype"), m.get("is_error"), ",".join(sorted(m.keys())))}
        elif t != "stream_event":
            yield {"t": "log", "line": "%s %s" % (t, m.get("subtype") or "")}

        if t == "system" and m.get("subtype") == "init":
            rows = m.get("available_models")
            if isinstance(rows, list):
                from model_harness import clean_ids
                ids = clean_ids([r.get("id") if isinstance(r, dict) else r for r in rows])
                if ids or not rows:
                    self._reported_models = tuple(ids)
            yield {"t": "log", "line": "init plugins=%d skills=%d mcp=%d tools=%d" % (
                len(m.get("plugins") or []), len(m.get("skills") or []), len(m.get("mcp_servers") or []), len(m.get("tools") or []))}
        if t == "system" and m.get("subtype") == "init" and m.get("session_id"):
            yield {"t": "session", "id": m["session_id"]}
        elif t == "rate_limit_event":
            yield {"t": "limit", "raw": m}
        elif t == "stream_event":
            ev = m.get("event") or {}
            if ev.get("type") == "content_block_delta" and (ev.get("delta") or {}).get("type") == "text_delta":
                piece = ev["delta"].get("text") or ""
                state["text"] += piece
                yield {"t": "delta", "text": piece}
            elif ev.get("type") == "message_start":
                yield {"t": "gap"}
        elif t == "assistant":
            au = (m.get("message") or {}).get("usage") or {}
            size = sum(int(au.get(k) or 0) for k in ("input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"))
            if size and not m.get("parent_tool_use_id"):
                state["ctx"] = size   # 지금 문맥의 크기 (마지막 부름)
            for c in ((m.get("message") or {}).get("content") or []):
                if not isinstance(c, dict):
                    continue
                if c.get("type") == "text":
                    if (c.get("text") or "").strip():   # harness-1203 결과 틀을 쓰면 result 가 JSON 이라, 마지막 글을 따로 쥔다
                        state["last_text"] = c.get("text") or ""
                    yield {"t": "text", "text": c.get("text") or ""}
                elif c.get("type") == "tool_use":
                    with oops.quiet():   # v1.13 바깥 연결: 실제로 부른 연결 도구의 이름을 적어 둔다
                        connectors.saw(self.name, c.get("name"))
                    yield {"t": "tool", "id": str(c.get("id") or ""), "name": str(c.get("name", "")), "input": c.get("input") or {}}
        elif t == "user":
            for c in ((m.get("message") or {}).get("content") or []):
                if isinstance(c, dict) and c.get("type") == "tool_result":
                    body = c.get("content")
                    text = body if isinstance(body, str) else " ".join(str(x.get("text", "")) for x in body or [] if isinstance(x, dict))
                    yield {"t": "tool_result", "id": str(c.get("tool_use_id") or ""), "is_error": bool(c.get("is_error")), "text": text}
        elif t == "result":
            u = m.get("usage") or {}
            ok, text = not m.get("is_error"), m.get("result") or ""
            role = getattr(req, "_schema", None)
            if role and kit is not None:
                so = kit.structured(m)
                said = state.get("last_text") or ""
                if so is not None:
                    text = verify.rebuild(said, so) if (role == "verify" and verify is not None) else kit.rebuild(role, said, so)   # verify-1203
                    yield {"t": "log", "line": "form ok"}
                else:   # 틀을 못 받았다(한도·오류·틀 다시 쓰기 실패): AI 의 마지막 글로 예전처럼 읽는다
                    if said and (not text or text.lstrip().startswith("{")):
                        text = said
                    if not ok and said and "structured" in str(m.get("subtype") or ""):
                        ok = True   # 일은 끝났고 틀만 못 채웠다: 글의 끝맺는 줄로 읽는다
                    yield {"t": "log", "line": "form missing subtype=%s" % (m.get("subtype") or "")}
            state["result"] = {
                "ok": ok, "text": text, "subtype": m.get("subtype") or "",
                "usage": {"input_tokens": u.get("input_tokens", 0) or 0, "output_tokens": u.get("output_tokens", 0) or 0,
                          "cache_read": u.get("cache_read_input_tokens", 0) or 0, "cache_write": u.get("cache_creation_input_tokens", 0) or 0,
                          "cost": m.get("total_cost_usd") or 0, "duration_ms": m.get("duration_ms", 0) or 0, "turns": m.get("num_turns", 0) or 0,
                          "ctx": state.get("ctx") or 0, "sums": ("cost",)}}   # 이어 한 대화의 값은 처음부터 더한 값으로 온다
