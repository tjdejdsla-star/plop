# -*- coding: utf-8 -*-
"""Gemini (Antigravity CLI `agy`, Google 계정 로그인 = 구독 한도).

실측(agy 1.5.17): `agy --print='글' --output-format stream-json [--model M] [--mode accept-edits|auto|plan] [--conversation ID]`
- 글은 반드시 `--print=` 에 붙여야 한다(띄어 쓰면 다음 옵션을 글로 먹는다).
- 따로 붙이는 지시문 옵션이 없어서, 지시문은 글 앞에 붙여 보낸다.
- 글만 뱉는 길(--print)에서는 허락이 필요한 데서 조용히 멈춘다. 그래서 일 처리(work)는 `agy acp` 로 돌린다(engines/acp.py):
  명령 실행이나 파일 고치기 허락이 플롭 카드로 온다. 설정에 "work_via": "print" 를 적으면 예전 길(--mode accept-edits)로 간다.
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import json, os, re, signal, subprocess, threading, time

import config
from . import warm
from .base import Run
from .cli import CliEngine, CliRun
from .acp import AcpRun
import shutil
import permissions

# fast5-1223 보통의 agy 는 코드를 고치는 도우미라, 한마디만 물어도 제 지시문과 도구 설명 1만 3천 토큰을 먼저 읽고
# 대화에는 없어도 될 명령 실행과 파일 고치기까지 쥐고 있다. 대화와 글로만 답하는 일은 짧은 우리 에이전트로 부른다
# (첫 차례 실측: 도구 없음 430, 읽기 2,800 토큰). 도구 이름은 agy 가 아는 것이어야 한다. 모르는 이름이 하나라도 있으면 시작하지 못한다.
AGENTS = {"none": ("plop-text", ()), "read": ("plop-read", ("view_file", "search_web")), "draw": ("plop-draw", ("generate_image",)), "seek": ("plop-seek", ("search_web",))}
AGENT_BODY = "너는 plop 이 부르는 AI 다. 글 앞에 [지시문]이 있으면 처음부터 끝까지 그대로 따른다."
AGENT_READ = " 파일을 읽을 때는 늘 / 로 시작하는 전체 경로를 쓴다."
AGENT_DRAW = "받은 글대로 generate_image 를 한 번만 불러 그림을 한 장 만든다. 실패해도 다시 부르지 않는다. 끝나면 \"끝\" 한 글자만 쓴다."
NO_AGENT = re.compile(r"unknown agent|failed to construct executor|unknown component|(?:unknown|undefined) (?:flag|option)|flag provided but not defined", re.I)


def agent_dir():
    """우리 에이전트 파일을 둔 폴더 (--add-dir 로 알려 준다). 사용자의 agy 설정에는 손대지 않는다."""
    root = os.path.join(config.DATA, "run", "agy")
    d = os.path.join(root, ".agents", "agents")
    os.makedirs(d, exist_ok=True)
    for kind, (name, tools) in AGENTS.items():
        body = AGENT_DRAW if kind == "draw" else AGENT_BODY + (AGENT_READ if tools else "")
        text = ("---\nname: %s\ndescription: plop 이 묻는 글에 답하기\nexcludeDefaultComponents: true\nmainAgent: true\nsubagent: false\n"
                "tools: [%s]\n---\n%s\n" % (name, ", ".join(tools), body))
        p = os.path.join(d, name + ".md")
        with suppress(OSError):
            with open(p, encoding="utf-8") as f:
                if f.read() == text:
                    continue
        tmp = "%s.%d.tmp" % (p, threading.get_ident())
        with open(tmp, "w", encoding="utf-8") as f:
            f.write(text)
        os.replace(tmp, p)
    return root


class Agy(CliEngine):
    type = "agy"
    provider_default = True  # 명시적 선호와 측정 근거가 없을 때 실행기의 자동 선택을 보존한다.
    label = "Gemini"
    host = "www.googleapis.com"
    auth = "subscription"
    bins = ("agy",)
    env_var = "PLOP_AGY"
    home = "~/.gemini"
    login_hint = "설정 > AI 연결에서 Gemini 로그인을 누르면 로그인 창이 열려요."
    keeps_warm = True
    system_sticks = True   # 지시문 옵션이 없어 첫 말 앞에 붙인다. 대화에 남으니 이어 말할 때는 다시 붙이지 않는다

    def __init__(self, name, conf):
        super().__init__(name, conf)
        if config.profile_dir(self.conf):
            self.login_hint = "계정-관리하기.command 로 '%s' 계정에 다시 로그인해 주세요." % self.name

    def env(self, req):
        env = dict(os.environ)
        if not self.conf.get("use_api_key"):
            for k in ("GEMINI_API_KEY", "GOOGLE_API_KEY", "GOOGLE_GENAI_USE_VERTEXAI"):
                env.pop(k, None)
        pdir = config.profile_dir(self.conf)
        if pdir:
            if str(self.conf.get("profile_mode") or "xdg").lower() == "home":
                env["HOME"] = pdir
                for k in ("XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"):
                    env.pop(k, None)
            else:
                for k, sub in (("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"), ("XDG_CACHE_HOME", "cache")):
                    sd = os.path.join(pdir, sub)
                    with suppress(OSError):
                        os.makedirs(sd, mode=0o700, exist_ok=True)
                    env[k] = sd
        env.update(config.extra_env(self.conf))
        return env

    def models(self):
        """`agy models` 가 내놓는 모델 이름들 (v1.10). 기다리게 하지 않으려고 뒤에서 알아 오고, 알기 전에는 빈 목록을 준다."""
        now = time.time()
        if now >= getattr(self, "_models_until", 0) and not getattr(self, "_models_busy", False) and self.bin():
            self._models_busy = True
            threading.Thread(target=self._fetch_models, daemon=True).start()
        return list(getattr(self, "_models", []))

    def routing_models(self):
        # 같은 실행기가 내놓는 타사 모델과 자동 조합은 계정 범위 밖이다.
        got = self.models()
        if not got:
            return [] if getattr(self, "_confirmed_empty", False) else None
        return [m for m in got if m.lower().startswith("gemini-") and "orchestrator" not in m.lower()]

    def _fetch_models(self):
        """정상인 빈 목록과 일시 오류를 구별하고, 오류로 기존 목록을 지우지 않는다."""
        updated = False
        try:
            result = subprocess.run([self.bin(), "models"], capture_output=True, timeout=20, env=self.env(None))
            out = result.stdout.decode("utf-8", "replace")
            ids = [m.group(1) for line in out.splitlines()
                   if (m := re.match(r"^([A-Za-z0-9][\w.\-]{2,127})\t", line))]
            if not result.returncode and (ids or not out.strip()):
                self._confirmed_empty = not ids
                self._models = ids
                updated = bool(ids)
        except Exception as exc:
            oops.note(exc)
        finally:
            self._models_until = time.time() + (1800 if updated else 60)
            self._models_busy = False

    def _agent(self, req):
        """이 주문을 우리 에이전트로 부를 옵션. 바깥 연결 도구나 명령 실행이 필요한 일, 에이전트를 모르는 agy 는 빈 목록(예전 길)."""
        if (req.tools not in AGENTS or req.role not in ("talk", "plan") or getattr(req, "allow", None)
                or self.conf.get("agent") is False or time.time() < getattr(self, "_agent_off", 0)):
            return []
        try:
            return ["--agent", AGENTS[req.tools][0], "--add-dir", agent_dir()]
        except OSError as _oops_e:
            oops.note(_oops_e)
            return []

    def no_agent(self, res):
        """우리 에이전트를 못 불러 난 실패인가. 그러면 한동안 예전 길로만 간다."""
        if res.get("ok") or not NO_AGENT.search("%s %s" % (res.get("text") or "", res.get("stderr") or "")):
            return False
        self._agent_off = time.time() + 6 * 3600
        return True

    def draws(self):
        """대화에서 그림을 그려도 되나 (drawing.py). API 열쇠로 부르면 그림마다 돈이 든다."""
        env = self.env(None)
        return not (self.conf.get("agent") is False or time.time() < getattr(self, "_agent_off", 0) or env.get("GEMINI_API_KEY") or env.get("GOOGLE_API_KEY"))

    def brain(self, cid):
        """그 대화에서 만든 그림이 놓이는 폴더."""
        home = self.env(None).get("HOME") or os.path.expanduser("~")
        return os.path.join(home, ".gemini", "antigravity-cli", "brain", os.path.basename(str(cid)))

    def start(self, req):
        if req.tools == "full" and self.conf.get("work_via", "acp") == "acp":
            return AcpRun(self, req, self.cage(req) + [self.bin(), "acp"] + [str(a) for a in self.conf.get("acp_args") or []], env=self.env(req))
        agent = self._agent(req)
        if req.tools == "draw":   # 우리 에이전트로만 그린다. 예전 길은 명령 실행까지 쥐고 있다
            return self._start(req, agent) if agent else None
        plain = lambda: self._start(req, [])
        run = self._start(req, agent, plain)
        return AgentRun(self, run, plain) if agent and isinstance(run, CliRun) else run

    def _text(self, req, agent):
        """agy 는 지시문 옵션이 없어 글 앞에 붙인다."""
        text = req.prompt
        if req.system:
            text = "[지시문]\n%s\n\n[받은 글]\n%s" % (req.system, req.prompt)
        if agent:
            if req.tools == "read" and (req.system or not req.resume):
                text = "[파일 도구의 시작 폴더] %s\n\n%s" % (req.cwd or os.getcwd(), text)
            return text
        if req.tools == "none":
            text = "도구를 쓰지 말고 글로만 답한다.\n\n" + text
        elif req.tools == "read" and req.role == "talk" and not getattr(req, "web", False) and self.conf.get("talk_tools", "web") == "web":
            # 1.16.8 대화는 인터넷이 필요할 때만 도구를 쓴다. 시키지 않아도 웹·파일을 뒤져 30~70초 걸리던 것 (도구 없이 7~16초)
            text = "도구를 쓰지 말고 글로만 답한다. 필요한 사정은 아래에 다 있다.\n\n" + text
        elif req.tools == "read":
            text = "파일을 만들거나 고치지 말고, 읽기와 찾기만 해서 답한다.\n\n" + text
        return text

    def _start(self, req, agent, plain=None):
        """agent 는 우리 에이전트로 부르는 옵션, plain 은 그것이 안 될 때 갈 예전 길."""
        text = self._text(req, agent)
        cmd = [self.bin(), "--print=" + text, "--output-format", "stream-json", "--print-timeout", "%ds" % int(req.timeout)] + agent
        modes = self.conf.get("modes") or {}
        mode = modes.get(req.role, "accept-edits" if req.tools == "full" else "")
        if mode:
            cmd += ["--mode", str(mode)]
        model = req.model or self.conf.get("model")
        if model:
            cmd += ["--model", str(model)]
        if req.resume:
            cmd += ["--conversation", req.resume]
        cmd += [str(a) for a in self.conf.get("extra_args") or []]
        dirs = []
        if req.tools == "read":   # plopcheck-1201: plop 쓰는 법, 허용 단계가 넓으면 문서·데스크탑·다운로드도 읽기
            try:
                dirs = permissions.talk_read_dirs()
            except Exception:
                dirs = []
            for d in dirs:
                cmd += ["--add-dir", d]
        once = bool(agent) and req.tools == "none" and getattr(req, "once", False)
        if (once or req.role == "talk" and req.tools in ("none", "read")) and self.conf.get("warm", not os.environ.get("PLOP_AGY")) and not getattr(req, "allow", None):
            wcmd = [self.bin(), "--print=", "--input-format", "stream-json", "--output-format", "stream-json", "--disable-slash-commands"] + agent
            if model:
                wcmd += ["--model", str(model)]
            wcmd += [str(a) for a in self.conf.get("extra_args") or []]
            for d in dirs:
                wcmd += ["--add-dir", d]
            cold = lambda: CliRun(self, req, cmd, env=self.env(req))
            if once:
                return WarmOnce(self, req, wcmd, self.env(req), text, lambda: AgentRun(self, cold(), plain), plain)
            return WarmAsk(self, req, wcmd, self.env(req), text, cold, plain if agent else None)
        return CliRun(self, req, cmd, env=self.env(req))

    def parse(self, m, state, req):
        ev = m.get("event")
        if ev == "init":
            yield {"t": "log", "line": "init"}
            if m.get("conversation_id"):
                yield {"t": "session", "id": m["conversation_id"]}
        elif ev == "step_update":
            s = m.get("step_update") or {}
            kind = s.get("step_type")
            if kind == "agent_response":
                piece = s.get("text_delta") or ""
                if piece:
                    if state.get("step") != s.get("step_index") and state["text"]:
                        yield {"t": "gap"}
                    state["step"] = s.get("step_index")
                    state["text"] += piece
                    state["cur"] = state.get("cur", "") + piece
                    yield {"t": "delta", "text": piece}
                if s.get("state") == "DONE":
                    yield {"t": "log", "line": "assistant text"}
                    if state.get("cur"):
                        yield {"t": "text", "text": state["cur"]}
                    state["cur"] = ""
            elif kind == "tool" and s.get("state") == "ACTIVE":
                cid = str(s.get("step_index") if s.get("step_index") is not None else "")
                yield {"t": "log", "line": "tool %s" % s.get("tool_name")}
                yield {"t": "tool", "id": cid, "name": str(s.get("tool_name") or ""), "input": (s.get("tool_info") or {}).get("parameters") or {}}
            elif kind == "tool" and s.get("state") in ("DONE", "FAILED", "ERROR"):
                cid = str(s.get("step_index") if s.get("step_index") is not None else "")
                info = s.get("tool_info") or {}
                out = info.get("result") or info.get("output") or info.get("error") or ""
                yield {"t": "tool_result", "id": cid, "is_error": s.get("state") in ("FAILED", "ERROR") or bool(info.get("error")),
                       "text": out if isinstance(out, str) else str(out)[:2000]}
        elif ev == "result":
            r = m.get("result") or {}
            u = r.get("usage") or {}
            ok = str(r.get("status") or "").upper() == "SUCCESS"
            yield {"t": "log", "line": "result %s" % r.get("status")}
            state["result"] = {
                "ok": ok, "text": r.get("response") or (r.get("error") or "" if not ok else ""), "subtype": str(r.get("status") or ""),
                "usage": {"input_tokens": u.get("input_tokens", 0) or 0, "output_tokens": u.get("output_tokens", 0) or 0,
                          "cache_read": u.get("cache_read_tokens", 0) or 0, "cache_write": 0, "cost": 0,
                          "duration_ms": int((r.get("duration_seconds") or 0) * 1000), "turns": r.get("num_turns", 0) or 0,
                          "sums": ("input_tokens", "output_tokens", "cache_read")}}   # agy 의 토큰 수는 그 대화를 연 때부터 더한 값이다


class AgentRun(Run):
    """우리 에이전트로 묻고, 이 agy 가 그것을 모르면 예전 길로 다시 묻는다."""

    def __init__(self, engine, run, plain):
        self.engine, self.run, self.plain = engine, run, plain

    @property
    def detached(self):
        return getattr(self.run, "detached", False)

    def kill(self):
        self.run.kill()

    def events(self):
        for ev in self.run.events():
            if ev["t"] == "result" and self.engine.no_agent(ev):
                break
            yield ev
        else:
            return
        yield {"t": "log", "line": "agent unknown → plain"}
        self.run = self.plain()
        for ev in self.run.events():
            yield ev


class WarmAsk(warm.WarmRun):
    """1.16.8 켜 둔 agy 로 대화하기: 부를 때마다 켜는 데 3초쯤 들고 지난 대화를 다시 읽는다 (2026-12-01 잼: 6.0초 → 3.4초)."""
    resume_flag = "--conversation"

    def __init__(self, engine, req, cmd, env, text, cold, plain=None):
        super().__init__(engine, req, cmd, env, cold)
        self.text, self.plain = text, plain

    def line(self):
        return {"event": "user", "message": {"role": "user", "content": self.text}}

    def broken(self, res):
        if not self.plain or not self.engine.no_agent(res):
            return False
        self.cold = self.plain
        return True


class WarmOnce(WarmAsk):
    """한 번 묻고 닫는 일(나누기, 보고 다듬기). 미리 켜 둔 자리가 있을 때만 쓰고, 없으면 기다리지 않고 예전 길로 간다."""
    first_line = 20.0

    def seat(self):
        return self.pool.grab(self.cmd, self.cwd, self.env)

    def ready(self):
        """다음 일이 쓸 자리를 켜 둔다."""
        self.pool.spare(self.cmd, self.cwd, self.env)


def _find_email(obj):
    if isinstance(obj, str):
        m = re.search(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}", obj)
        return m.group(0) if m else ""
    if isinstance(obj, dict):
        for k in ("email", "account", "active", "user", "user_email", "account_email"):
            if k in obj:
                got = _find_email(obj[k])
                if got:
                    return got
        for v in obj.values():
            got = _find_email(v)
            if got:
                return got
    if isinstance(obj, list):
        for v in obj:
            got = _find_email(v)
            if got:
                return got
    return ""


_ANSI_RE = re.compile(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[@-Z\\-_]")


def _probe_banner_email(bin_path, env, cwd=None, timeout=10.0):
    """agy TUI 시작 배너('user@example.com (Google AI Pro)')에서 현재 로그인 계정을 읽는다."""
    import pty, select, fcntl, struct, termios
    master, slave = pty.openpty()
    p = None
    buf = bytearray()
    trusted = False
    try:
        with oops.quiet():
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 120, 0, 0))
        penv = dict(env or os.environ)
        penv.setdefault("TERM", "xterm-256color")
        penv["COLUMNS"] = "120"
        penv["LINES"] = "30"
        def _attach():
            os.setsid()
            with oops.quiet():
                fcntl.ioctl(slave, termios.TIOCSCTTY, 0)
        p = subprocess.Popen([bin_path], stdin=slave, stdout=slave, stderr=slave,
                             cwd=cwd, env=penv, preexec_fn=_attach, close_fds=True)
        os.close(slave)
        slave = -1
        end = time.time() + timeout
        while time.time() < end:
            r, _, _ = select.select([master], [], [], min(0.25, max(0.05, end - time.time())))
            if r:
                try:
                    chunk = os.read(master, 4096)
                except OSError:
                    break
                if not chunk:
                    break
                if b"\x1b[6n" in chunk:
                    with suppress(OSError):
                        os.write(master, b"\x1b[1;1R")
                if b"\x1b]11;?" in chunk:
                    with suppress(OSError):
                        os.write(master, b"\x1b]11;rgb:0000/0000/0000\x1b\\")
                if b"\x1b[c" in chunk or b"\x1b[0c" in chunk:
                    with suppress(OSError):
                        os.write(master, b"\x1b[?62;c")
                buf.extend(chunk)
                raw = buf.decode("utf-8", "replace")
                txt = _ANSI_RE.sub(" ", re.sub(r"\x1b\[[0-9;]*m", "", raw))
                got = _find_email(txt)
                if got:
                    with suppress(OSError):
                        lp = os.path.join(config.DATA, "agy-probe.log")
                        if os.path.exists(lp):
                            os.remove(lp)
                    return got
                if not trusted and "Do you trust" in txt:
                    trusted = True
                    with suppress(OSError):
                        os.write(master, b"\r")
            elif p.poll() is not None:
                break
    except Exception as e:
        buf.extend(("\nEXC: " + repr(e)).encode("utf-8"))
    finally:
        if p is not None and p.poll() is None:
            try:
                os.killpg(p.pid, signal.SIGKILL)
            except Exception:
                with oops.quiet():
                    p.kill()
            with oops.quiet():
                p.wait(timeout=1)
        for fd in (master, slave):
            if fd >= 0:
                with suppress(OSError):
                    os.close(fd)
    with oops.quiet():
        log_path = os.path.join(config.DATA, "agy-probe.log")
        raw = buf.decode("utf-8", "replace")
        txt = _ANSI_RE.sub(" ", re.sub(r"\x1b\[[0-9;]*m", "", raw))
        with open(log_path, "w", encoding="utf-8") as f:
            f.write(f"len={len(buf)} poll={p.poll() if p else None}\n{txt[:1500]}\n")
    return ""


def active_account(eng, usage_data=None, allow_probe=True):
    """현재 agy 에 로그인된 Google 계정 이메일/아이디를 알아낸다. 모르면 빈 글.
    allow_probe=False 이면 가상 터미널(TUI 배너) 실행을 건너뛴다."""
    if usage_data:
        got = _find_email(usage_data)
        if got:
            return got
    b = eng.bin()
    env = eng.env(None)
    auth_bin = shutil.which("agy-auth", path=env.get("PATH"))
    if not auth_bin:   # detect-1210 흔한 자리도
        try:
            import detect
            auth_bin = detect.find_bin(["agy-auth"])
        except Exception:
            auth_bin = None
    if auth_bin:
        with oops.quiet():
            r = subprocess.run([auth_bin, "current"], stdin=subprocess.DEVNULL, capture_output=True, timeout=5, env=env)
            got = _find_email((r.stdout or b"").decode("utf-8", "replace"))
            if got:
                return got
    if allow_probe and b:
        plop_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        got = _probe_banner_email(b, env, cwd=plop_dir)
        if got:
            return got
    home = env.get("HOME") or os.path.expanduser("~")
    xdg = env.get("XDG_CONFIG_HOME")
    cands = [
        os.path.join(home, ".gemini", "antigravity-cli", "account.json"),
        os.path.join(home, ".config", "antigravity", "account.json"),
    ]
    if xdg:
        cands.insert(0, os.path.join(xdg, "antigravity", "account.json"))
    for p in cands:
        if not os.path.isfile(p):   # noise1-1211: 없는 후보는 흔한 일이라 '넘긴 오류'로 적지 않음
            continue
        with oops.quiet():
            with open(p, encoding="utf-8") as f:
                got = _find_email(json.load(f))
            if got:
                return got
    return ""
