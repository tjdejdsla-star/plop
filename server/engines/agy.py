# -*- coding: utf-8 -*-
"""Gemini (Antigravity CLI `agy`, Google 계정 로그인 = 구독 한도).

실측(agy 1.5.17): `agy --print='글' --output-format stream-json [--model M] [--mode accept-edits|auto|plan] [--conversation ID]`
- 글은 반드시 `--print=` 에 붙여야 한다(띄어 쓰면 다음 옵션을 글로 먹는다).
- 따로 붙이는 지시문 옵션이 없어서, 지시문은 글 앞에 붙여 보낸다.
- 글만 뱉는 길(--print)에서는 허락이 필요한 데서 조용히 멈춘다. 그래서 일 처리(work)는 `agy acp` 로 돌린다(engines/acp.py):
  명령 실행이나 파일 고치기 허락이 플롭 카드로 온다. 설정에 "work_via": "print" 를 적으면 예전 길(--mode accept-edits)로 간다.
"""
from __future__ import annotations
import oops  # c1-1210
import os, re, subprocess, threading, time

import config
from .cli import CliEngine, CliRun
from .acp import AcpRun


class Agy(CliEngine):
    type = "agy"
    provider_default = True  # 명시적 선호와 측정 근거가 없을 때 실행기의 자동 선택을 보존한다.
    label = "Gemini"
    auth = "subscription"
    bins = ("agy",)
    env_var = "HUB_AGY"
    login_hint = "설정 > AI 연결에서 Gemini 로그인을 누르면 로그인 창이 열려요."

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
                    try:
                        os.makedirs(sd, mode=0o700, exist_ok=True)
                    except OSError:
                        pass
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

    def start(self, req):
        if req.tools == "full" and self.conf.get("work_via", "acp") == "acp":
            return AcpRun(self, req, [self.bin(), "acp"] + [str(a) for a in self.conf.get("acp_args") or []], env=self.env(req))
        text = req.prompt
        if req.system:
            text = "[지시문]\n%s\n\n[받은 글]\n%s" % (req.system, req.prompt)
        if req.tools == "none":
            text = "도구를 쓰지 말고 글로만 답한다.\n\n" + text
        elif req.tools == "read" and req.role == "talk" and not getattr(req, "web", False) and self.conf.get("talk_tools", "web") == "web":
            # 1.16.8 대화는 인터넷이 필요할 때만 도구를 쓴다. 시키지 않아도 웹·파일을 뒤져 30~70초 걸리던 것 (도구 없이 7~16초)
            text = "도구를 쓰지 말고 글로만 답한다. 필요한 사정은 아래에 다 있다.\n\n" + text
        elif req.tools == "read":
            text = "파일을 만들거나 고치지 말고, 읽기와 찾기만 해서 답한다.\n\n" + text
        cmd = [self.bin(), "--print=" + text, "--output-format", "stream-json", "--print-timeout", "%ds" % int(req.timeout)]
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
        if req.tools == "read":   # plopcheck-1201: 허용 단계가 넓으면 문서·데스크탑·다운로드도 읽기
            try:
                import permissions
                dirs = permissions.talk_read_dirs()
            except Exception:
                dirs = []
            for d in dirs:
                cmd += ["--add-dir", d]
        if req.role == "talk" and req.tools in ("none", "read") and self.conf.get("warm", not os.environ.get("HUB_AGY")) and not getattr(req, "allow", None):
            wcmd = [self.bin(), "--print=", "--input-format", "stream-json", "--output-format", "stream-json", "--disable-slash-commands"]
            if model:
                wcmd += ["--model", str(model)]
            wcmd += [str(a) for a in self.conf.get("extra_args") or []]
            for d in dirs:
                wcmd += ["--add-dir", d]
            key = (self.name, str(model or ""), str(req.cwd or ""), tuple(dirs))
            return WarmRun(self, req, key, wcmd, req.cwd, self.env(req), text, lambda: CliRun(self, req, cmd, env=self.env(req)))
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
                          "duration_ms": int((r.get("duration_seconds") or 0) * 1000), "turns": r.get("num_turns", 0) or 0}}


# ---- 1.16.8 켜 둔 agy 로 대화하기: agy 는 부를 때마다 켜는 데 3초쯤 들고, 대화를 이으려면 지난 대화를 다시 읽는다.
#      `--input-format stream-json` 으로 한 번 켜 두고 줄마다 한 차례씩 물으면 둘째 물음부터 그만큼 빠르다 (2026-12-01 잼: 6.0초 → 3.4초).
import json as _json, queue as _queue, signal as _signal
from .base import Run as _Run, classify as _classify, empty_usage as _empty_usage, settle as _settle

_WARM = {}
_WARM_LOCK = threading.Lock()


def close_warm(name=None):
    """계정 전환 등으로 켜 둔 agy 세션을 닫아야 할 때 부른다."""
    with _WARM_LOCK:
        keys = [k for k in _WARM if name is None or k[0] == name]
        procs = [_WARM.pop(k) for k in keys]
    for w in procs:
        try:
            w.close()
        except Exception as _oops_e:
            oops.note(_oops_e)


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
        try:
            fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 120, 0, 0))
        except Exception as _oops_e:
            oops.note(_oops_e)
        penv = dict(env or os.environ)
        penv.setdefault("TERM", "xterm-256color")
        penv["COLUMNS"] = "120"
        penv["LINES"] = "30"
        def _attach():
            os.setsid()
            try:
                fcntl.ioctl(slave, termios.TIOCSCTTY, 0)
            except Exception as _oops_e:
                oops.note(_oops_e)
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
                    try:
                        os.write(master, b"\x1b[1;1R")
                    except OSError:
                        pass
                if b"\x1b]11;?" in chunk:
                    try:
                        os.write(master, b"\x1b]11;rgb:0000/0000/0000\x1b\\")
                    except OSError:
                        pass
                if b"\x1b[c" in chunk or b"\x1b[0c" in chunk:
                    try:
                        os.write(master, b"\x1b[?62;c")
                    except OSError:
                        pass
                buf.extend(chunk)
                raw = buf.decode("utf-8", "replace")
                txt = _ANSI_RE.sub(" ", re.sub(r"\x1b\[[0-9;]*m", "", raw))
                got = _find_email(txt)
                if got:
                    try:
                        lp = os.path.join(config.DATA, "agy-probe.log")
                        if os.path.exists(lp):
                            os.remove(lp)
                    except OSError:
                        pass
                    return got
                if not trusted and "Do you trust" in txt:
                    trusted = True
                    try:
                        os.write(master, b"\r")
                    except OSError:
                        pass
            elif p.poll() is not None:
                break
    except Exception as e:
        buf.extend(("\nEXC: " + repr(e)).encode("utf-8"))
    finally:
        if p is not None and p.poll() is None:
            try:
                os.killpg(p.pid, _signal.SIGKILL)
            except Exception:
                try:
                    p.kill()
                except Exception as _oops_e:
                    oops.note(_oops_e)
            try:
                p.wait(timeout=1)
            except Exception as _oops_e:
                oops.note(_oops_e)
        for fd in (master, slave):
            if fd >= 0:
                try:
                    os.close(fd)
                except OSError:
                    pass
    try:
        log_path = os.path.join(config.DATA, "agy-probe.log")
        raw = buf.decode("utf-8", "replace")
        txt = _ANSI_RE.sub(" ", re.sub(r"\x1b\[[0-9;]*m", "", raw))
        with open(log_path, "w", encoding="utf-8") as f:
            f.write(f"len={len(buf)} poll={p.poll() if p else None}\n{txt[:1500]}\n")
    except Exception as _oops_e:
        oops.note(_oops_e)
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
    import shutil
    auth_bin = shutil.which("agy-auth", path=env.get("PATH"))
    if not auth_bin:   # detect-1210 흔한 자리도
        try:
            import detect
            auth_bin = detect.find_bin(["agy-auth"])
        except Exception:
            auth_bin = None
    if auth_bin:
        try:
            r = subprocess.run([auth_bin, "current"], stdin=subprocess.DEVNULL, capture_output=True, timeout=5, env=env)
            got = _find_email((r.stdout or b"").decode("utf-8", "replace"))
            if got:
                return got
        except Exception as _oops_e:
            oops.note(_oops_e)
    if allow_probe and b:
        hub_dir = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
        got = _probe_banner_email(b, env, cwd=hub_dir)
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
        try:
            with open(p, encoding="utf-8") as f:
                got = _find_email(_json.load(f))
            if got:
                return got
        except Exception as _oops_e:
            oops.note(_oops_e)
    return ""


class _WarmProc:
    def __init__(self, cmd, cwd, env):
        self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                  cwd=cwd, env=env, start_new_session=True)
        self.q = _queue.Queue()
        self.turns, self.at, self.sid = 0, time.time(), None
        self.busy = threading.Lock()

        def pump():
            for raw in self.p.stdout:
                self.q.put(raw)
            self.q.put(None)
        threading.Thread(target=pump, daemon=True).start()

    def alive(self):
        return self.p.poll() is None

    def close(self):
        try:
            os.killpg(self.p.pid, _signal.SIGTERM)
        except Exception:
            try:
                self.p.terminate()
            except Exception as _oops_e:
                oops.note(_oops_e)


class WarmRun(_Run):
    """켜 둔 agy 에 한 차례를 보내고 그 차례의 사건을 낸다. 쓰는 중이거나 못 켜면 예전 길(cold)로."""

    def __init__(self, engine, req, key, cmd, cwd, env, text, cold):
        self.engine, self.req, self.key, self.cmd, self.cwd, self.env, self.text, self.cold = engine, req, key, cmd, cwd, env, text, cold
        self.proc, self.killed, self.coldrun = None, False, None

    def kill(self):
        self.killed = True
        if self.coldrun:
            self.coldrun.kill()
        if self.proc:   # 한 차례만 멈출 수는 없다: 켜 둔 것을 끄고 다음에 새로 켠다
            with _WARM_LOCK:
                if _WARM.get(self.key) is self.proc:
                    _WARM.pop(self.key, None)
            self.proc.close()

    def _get(self, resume=None):
        keep = float(self.engine.conf.get("warm_keep_sec") or 3 * 3600)
        most = int(self.engine.conf.get("warm_turns") or 20)
        with _WARM_LOCK:
            w = _WARM.get(self.key)
            if w and w.busy.locked():
                return w   # 다른 대화가 쓰는 중: 부르는 쪽이 예전 길로 간다
            if w and (not w.alive() or time.time() - w.at > keep or w.turns >= most or (resume and w.sid and resume != w.sid)):
                _WARM.pop(self.key, None)
                w.close()
                w = None
            if w is None:   # 이어 갈 대화가 있으면 그 대화로 켠다
                w = _WarmProc(self.cmd + (["--conversation", str(resume)] if resume else []), self.cwd, self.env)
                w.sid = str(resume) if resume else None
                _WARM[self.key] = w
            return w

    def events(self):
        resume = getattr(self.req, "resume", None)
        try:
            w = self._get(resume)
        except Exception:
            w = None
        if w is None or not w.busy.acquire(blocking=False):
            self.coldrun = self.cold()   # 다른 대화가 쓰는 중이거나 다른 대화를 잇는다: 예전 길
            for ev in self.coldrun.events():
                yield ev
            return
        self.proc = w
        started = time.time()
        state = {"result": None, "text": "", "usage": _empty_usage(), "plain": []}
        try:
            w.p.stdin.write((_json.dumps({"event": "user", "message": {"role": "user", "content": self.text}}, ensure_ascii=False) + "\n").encode("utf-8"))
            w.p.stdin.flush()
            if w.sid:
                yield {"t": "session", "id": w.sid}
            end = started + float(self.req.timeout or 180)
            while state["result"] is None and not self.killed and time.time() < end:
                try:
                    raw = w.q.get(timeout=1)
                except _queue.Empty:
                    continue
                if raw is None:
                    break
                try:
                    m = _json.loads(raw.decode("utf-8", "replace"))
                except ValueError:
                    continue
                if not isinstance(m, dict):
                    continue
                for ev in self.engine.parse(m, state, self.req) or ():
                    if ev.get("t") == "session":
                        w.sid = ev["id"]
                    yield ev
        except Exception as e:
            state["result"] = None
            state["err"] = type(e).__name__
        finally:
            w.turns += 1
            w.at = time.time()
            w.busy.release()
        res = state["result"]
        if res is None and not self.killed and not state["text"]:   # 켜 둔 것이 말없이 끝났다(못 켬·로그인 풀림 등): 버리고 예전 길로 다시
            with _WARM_LOCK:
                if _WARM.get(self.key) is w:
                    _WARM.pop(self.key, None)
            w.close()
            self.coldrun = self.cold()
            for ev in self.coldrun.events():
                yield ev
            return
        if res is None:   # 끝을 못 받았다: 켜 둔 것을 버린다
            self.kill()
            text = state["text"]
            res = {"ok": False, "text": text, "subtype": "warm_" + (state.get("err") or ("killed" if self.killed else "timeout"))}
        res.setdefault("usage", state["usage"])
        if not res["usage"].get("duration_ms"):
            res["usage"]["duration_ms"] = int((time.time() - started) * 1000)
        res["usage"]["duration_ms"] = int((time.time() - started) * 1000)   # agy 가 주는 값은 켜 둔 동안 쌓인 것이라 이 차례만 잰다
        _settle(res)   # plopfix-336: 한도 안내만 답으로 온 것은 끝남이 아니다
        if res.get("ok"):
            res["fail"] = None
        elif not res.get("fail"):
            res["fail"] = "timeout" if "timeout" in str(res.get("subtype")) else _classify(" ".join([res.get("text") or "", str(res.get("subtype") or "")]))
        res.update(t="result", stderr="", exit=0)
        yield {"t": "log", "line": "warm turn %d %s" % (w.turns, res.get("subtype"))}
        yield res
