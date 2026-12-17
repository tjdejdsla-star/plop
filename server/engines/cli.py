# -*- coding: utf-8 -*-
"""명령줄 프로그램으로 도는 엔진의 공통 부분: 띄우기, 시간 제한, 멈추기, 줄 단위 JSON 읽기."""
from __future__ import annotations
import oops  # c1-1210
import json, os, shutil, signal, subprocess, threading, time

from .base import Engine, Run, classify, empty_usage, settle, billing
try:   # 12-03 plop 을 다시 켜도 돌던 AI 를 이어받기 (파일이 없으면 예전처럼 통로로만)
    import runlive
except Exception:
    runlive = None


def find_bin(names, env_var=None, extra=()):
    """실행 파일 찾기는 detect.find_bin 하나로 (detect-1210): 흔한 자리에 더해 회사 앱 안의 공식 도구
    (Claude 앱 안 Claude Code, ChatGPT 앱 안 Codex)도 본다. detect 를 못 읽으면 예전 방식."""
    try:
        import detect
        return detect.find_bin(names, env_var, extra)
    except ImportError:
        return _find_bin_plain(names, env_var, extra)


def _find_bin_plain(names, env_var=None, extra=()):
    """(detect 를 못 읽을 때만) 실행 파일을 찾는다. launchd 로 켜면 PATH 가 짧으므로 흔한 자리도 본다."""
    if env_var and os.environ.get(env_var):
        return os.environ[env_var]
    home = os.path.expanduser("~")
    for n in names:
        if os.path.sep in n:
            p = os.path.expanduser(n)
            if os.path.exists(p):
                return p
            continue
        c = shutil.which(n)
        if c:
            return c
        for d in (home + "/.local/bin", "/opt/homebrew/bin", "/usr/local/bin") + tuple(extra):
            p = os.path.join(os.path.expanduser(d), n)
            if os.path.exists(p):
                return p
    return None


def guard_orphans(p, state):
    """1.16.5 주 프로그램이 끝났는데, 그것이 띄운 딸린 프로그램(MCP 서버 등)이 출력 통로를 물려받아 쥐고 있으면
    표준 출력 읽기가 끝나지 않아 일이 '하는 중'으로 영영 남는다(2026-12-01 일 287, Gemini 검토).
    주 프로그램이 끝나고 잠시 지나도 읽기가 안 끝나면 그 실행 무리(같은 세션)를 끈다. 읽기가 끝났으면 아무것도 하지 않는다."""
    grace = float(os.environ.get("HUB_ORPHAN_GRACE") or 15)
    after = float(os.environ.get("HUB_AFTER_RESULT") or 90)

    def watch():
        while p.poll() is None:
            if state.get("eof"):
                return
            # 결과 줄을 낸 뒤에도 본체가 AI 가 띄워 둔 뒷일(개발 서버, sleep 고리)을 기다리며 끝나지 않는 경우 (2026-12-01 일 286):
            # 결과 뒤 after 초 동안 새 줄이 없으면 이 실행 무리를 끈다. 뒷일이 끝나 새 차례가 이어지면 줄이 나오므로 끊지 않는다.
            if state.get("result") is not None and time.time() - state.get("_seen_at", time.time()) > after:
                state["after_result"] = True
                break
            time.sleep(1)
        if not state.get("after_result"):
            end = time.time() + grace
            while time.time() < end:
                if state.get("eof"):
                    return
                time.sleep(0.5)
        state["orphan"] = True
        for sig in (signal.SIGTERM, signal.SIGKILL):
            if state.get("eof"):
                return
            try:
                os.killpg(p.pid, sig)   # start_new_session 으로 띄웠으니 무리 번호 = 주 프로그램 번호
            except Exception:
                return
            time.sleep(3)
    threading.Thread(target=watch, daemon=True).start()


class CliRun(Run):
    """프로그램 하나를 띄워 표준 출력의 JSON 줄을 사건으로 바꾼다. 줄 해석은 엔진의 parse(line, state) 가 한다."""

    def __init__(self, engine, req, cmd, stdin_text=None, env=None, cwd=None):
        self.engine, self.req, self.cmd, self.stdin_text = engine, req, cmd, stdin_text
        self.env, self.cwd = env, cwd or req.cwd
        try:   # vault-1210 키 보관소: 빌려줄 키가 있으면 그 일 전용 가짜 표(PLOP_VAULT_URL·PLOP_VAULT_TICKET)
            import keylend
            extra = keylend.env_for(req)
            if extra:
                self.env = dict(self.env if self.env is not None else os.environ, **extra)
        except Exception as _oops_e:
            oops.note(_oops_e)
        try:   # proj2-1211(219) 그 일 프로젝트의 환경 값(비밀 아닌 것)
            import projhome
            extra = projhome.env_for(req)
            if extra:
                self.env = dict(self.env if self.env is not None else os.environ, **extra)
        except Exception as _oops_e:
            oops.note(_oops_e)
        try:   # ports-1211(556) 일마다 빈 포트 하나 (PORT·PLOP_PORT)
            import ports
            extra = ports.env_for(req)
            if extra:
                self.env = dict(self.env if self.env is not None else os.environ, **extra)
        except Exception as _oops_e:
            oops.note(_oops_e)
        self.p = None
        self.killed = False
        self.live = None   # 12-03 파일로 도는 실행 (runlive.Live)

    @property
    def detached(self):
        """plop 이 다시 켜져도 이 실행을 이어받을 수 있는가 (worker 가 다시 켜도 되는지 볼 때 쓴다)."""
        return self.live is not None

    def kill(self):
        self.killed = True
        if self.live is not None:
            self.live.kill()
            return
        p = self.p
        if p and p.poll() is None:
            try:
                os.killpg(os.getpgid(p.pid), signal.SIGTERM)
            except Exception:
                try:
                    p.terminate()
                except Exception as _oops_e:
                    oops.note(_oops_e)
        elif p:   # 1.16.5 본체는 끝났는데 딸린 프로그램이 통로를 쥐고 있을 수 있다: 무리째 끈다
            try:
                os.killpg(p.pid, signal.SIGTERM)
            except Exception as _oops_e:
                oops.note(_oops_e)

    def events(self):
        if self._detach_ok():
            for ev in self._live_events():
                yield ev
            return
        started = time.time()
        try:
            p = subprocess.Popen(self.cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                 cwd=self.cwd, env=self.env, start_new_session=True)
        except OSError as e:
            yield {"t": "result", "ok": False, "text": "", "usage": empty_usage(), "fail": "down", "subtype": type(e).__name__, "stderr": str(e)[:300]}
            return
        self.p = p
        err_tail = []
        threading.Thread(target=lambda: err_tail.extend(p.stderr.read().decode("utf-8", "replace")[-2000:].splitlines()), daemon=True).start()
        timed = {"out": False}

        def _timeout():
            timed["out"] = True
            self.kill()
        killer = threading.Timer(self.req.timeout, _timeout)
        killer.daemon = True
        killer.start()
        try:
            p.stdin.write((self.stdin_text or "").encode("utf-8"))
            p.stdin.close()
        except Exception as _oops_e:
            oops.note(_oops_e)
        state = {"result": None, "text": "", "usage": empty_usage(), "plain": []}
        guard_orphans(p, state)
        for raw in p.stdout:
            state["_seen_at"] = time.time()
            line = raw.decode("utf-8", "replace")
            try:
                m = json.loads(line)
            except ValueError:
                if line.strip():
                    state["plain"].append(line)
                continue
            if isinstance(m, list):  # 옛 claude 는 메시지 배열로 줄 때가 있음
                for x in m:
                    if isinstance(x, dict):
                        for ev in self.engine.parse(x, state, self.req) or ():
                            yield ev
                continue
            if not isinstance(m, dict):
                continue
            for ev in self.engine.parse(m, state, self.req) or ():
                yield ev
        state["eof"] = True
        p.wait()
        killer.cancel()
        time.sleep(0.05)
        for ev in self._finish(state, p.returncode, err_tail, started, timed["out"]):
            yield ev

    def _feed(self, line, state):
        """출력 한 줄을 사건으로 바꾼다 (통로로 받든 파일로 받든 같다)."""
        try:
            m = json.loads(line)
        except ValueError:
            if line.strip():
                state["plain"].append(line)
            return
        if isinstance(m, list):  # 옛 claude 는 메시지 배열로 줄 때가 있음
            for x in m:
                if isinstance(x, dict):
                    for ev in self.engine.parse(x, state, self.req) or ():
                        yield ev
            return
        if not isinstance(m, dict):
            return
        for ev in self.engine.parse(m, state, self.req) or ():
            yield ev

    def _detach_ok(self):
        """12-03 일(job)을 하는 실행만 파일로 띄워 plop 이 다시 켜져도 이어받는다. 대화·나누기처럼 짧은 것은 예전처럼."""
        r = self.req
        return (runlive is not None and runlive.on() and bool(getattr(r, "job_id", None)) and bool(getattr(r, "data_dir", None))
                and getattr(r, "role", "") in ("work", "review") and getattr(r, "tools", "") in ("full", "read")
                and not getattr(r, "nolive", False))   # verify-1203 일 안에서 잠깐 도는 검토는 일의 실행 자리를 쓰지 않는다

    def _live_events(self):
        """출력을 파일로 받는 실행. 이 일의 살아 있는 실행이 이미 있으면(plop 이 다시 켜짐) 새로 띄우지 않고 이어받는다."""
        live = runlive.attach(self.req.data_dir, self.req.job_id)
        if live is None:
            try:
                live = runlive.spawn(self.req.data_dir, self.req.job_id, self.cmd, self.stdin_text, self.env, self.cwd,
                                     extra={"engine": self.engine.name, "model": self.req.model or "", "role": self.req.role})
            except OSError as e:
                yield {"t": "result", "ok": False, "text": "", "usage": empty_usage(), "fail": "down", "subtype": type(e).__name__, "stderr": str(e)[:300]}
                return
        else:
            yield {"t": "log", "line": "adopted pid=%s" % live.pid}
            yield {"t": "adopted", "pid": live.pid}
        self.live = live
        started = float(live.meta.get("started") or time.time())
        timed = {"out": False}

        def _timeout():
            timed["out"] = True
            self.kill()
        killer = threading.Timer(max(1.0, self.req.timeout - (time.time() - started)), _timeout)
        killer.daemon = True
        killer.start()
        state = {"result": None, "text": "", "usage": empty_usage(), "plain": []}
        after = float(os.environ.get("HUB_AFTER_RESULT") or 90)
        last = {"at": time.time()}

        def stop():
            # 결과 줄을 낸 뒤에도 AI 가 띄워 둔 뒷일(개발 서버 등)을 기다리며 끝나지 않으면 after 초 뒤 무리째 끈다 (1.16.5 와 같은 규칙)
            if state["result"] is not None and time.time() - last["at"] > after and not live.done():
                state["after_result"] = True
                live.kill()
            return False
        for line in live.lines(stop=stop):
            last["at"] = time.time()
            state["_seen_at"] = last["at"]
            for ev in self._feed(line, state):
                yield ev
        state["eof"] = True
        killer.cancel()
        live.sweep()
        err_tail = live.stderr_tail().splitlines()
        rc = live.returncode()
        for ev in self._finish(state, rc if rc is not None else -9, err_tail, started, timed["out"]):
            yield ev
        live.consumed()

    def _finish(self, state, returncode, err_tail, started, timed_out):
        if state["result"] is None and state["plain"]:  # 여러 줄에 걸친 JSON 하나로 답하는 프로그램
            try:
                whole = json.loads("".join(state["plain"]))
                for x in (whole if isinstance(whole, list) else [whole]):
                    if isinstance(x, dict):
                        for ev in self.engine.parse(x, state, self.req) or ():
                            yield ev
                state["plain"] = []
            except ValueError:
                pass
        res = state["result"]
        stderr = " | ".join(err_tail[-5:])[:600]
        if res is None:  # 끝 줄이 없었다: 글만 뱉는 프로그램이거나 중간에 죽음
            text = state["text"] or "".join(state["plain"]).strip()
            ok = returncode == 0 and bool(text) and not self.killed
            res = {"ok": ok, "text": text, "subtype": "" if ok else "no_result"}
        res.setdefault("usage", state["usage"])
        if not res["usage"].get("duration_ms"):
            res["usage"]["duration_ms"] = int((time.time() - started) * 1000)
        settle(res)   # plopfix-336: 한도 안내만 답으로 온 것은 끝남이 아니다
        if not res.get("ok"):
            if timed_out:
                res["fail"] = "timeout"
            elif not res.get("fail"):
                res["fail"] = classify(" ".join([res.get("text") or "", stderr, str(res.get("subtype") or "")]))
            if res.get("subtype") != "billing" and billing(" ".join([res.get("text") or "", stderr])):   # credit-1210
                res.update(fail="limit", subtype="billing")
        else:
            res["fail"] = None
        if not res.get("ok") and res.get("subtype") == "no_result" and res.get("fail") == "other" and not self.killed:
            res.update(fail="down", mute=True)   # handoff-1203 끝 줄 없이 죽음(다시 켜기 중 고아 등): 다음 AI 가 넘김 파일로 이어받게
        res.update(t="result", stderr=stderr, exit=returncode)
        yield {"t": "log", "line": "exit %s stderr=%s" % (returncode, stderr)}
        yield res


class CliEngine(Engine):
    bins = ()
    env_var = None

    def __init__(self, name, conf):
        super().__init__(name, conf)
        self._bin = None
        self._bin_at = 0

    def bin(self):
        if self.conf.get("bin"):
            p = os.path.expanduser(str(self.conf["bin"]))
            return p if os.path.exists(p) or shutil.which(p) else None
        if self._bin is None or time.time() - self._bin_at > 60:
            self._bin, self._bin_at = find_bin(self.bins, self.env_var), time.time()
        return self._bin

    def available(self):
        return bool(self.bin())

    def where(self):
        return self.bin()

    def env(self, req):
        return dict(os.environ)

    def parse(self, m, state, req):
        return ()
