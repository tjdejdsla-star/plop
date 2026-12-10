# -*- coding: utf-8 -*-
"""talkfast-1203 켜 둔 Claude 로 대화 답하기.

2026-12-03 사용자 "plop 대화 답이 Claude 데스크톱 앱보다 느리게 느껴짐" (일 417 을 넘겨받음).
잼(Mac, Sonnet·보통 노력, 지금 방식): 답마다 `claude -p` 를 새로 켜서 켜지는 데 1.1~6.5초(바쁠 때 더), 첫 글자 4.2~9.4초.
  - Mac 에 깔린 플러그인 18개와 훅이 대화마다 같이 켜짐(훅 사건 12개) → claude_code.lean_args() 로 대화·나누기에서는 끔.
  - 그래도 매번 프로그램을 켜고 지난 대화를 다시 읽는다 → 여기서 한 번 켜 두고 줄마다 한 차례씩 묻는다
    (`--input-format stream-json`, 1.16.8 의 Gemini 켜 두기와 같은 생각).

자리는 하나만 둔다(램 230~380MB). 이어 묻는 말은 그 자리의 대화(sid)로, 새 대화는 아직 안 쓴 새 자리로.
쓰는 중이거나, 다른 대화를 잇거나, 켜 둔 것이 말없이 죽으면 예전 길(cold: 한 번 켜고 끝나는 CliRun)로 간다.
"""
from __future__ import annotations
import oops  # c1-1210
import hashlib, json, os, queue, signal, subprocess, threading, time

from .base import Run, classify, empty_usage, settle

_LOCK = threading.Lock()
_SLOT = {"key": None, "w": None}
_LAST = {"spec": None}   # 마지막으로 쓴 켜기 모양 (미리 켜 두기에 씀)


class _Proc:
    def __init__(self, cmd, cwd, env, sid=None):
        self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                  cwd=cwd, env=env, start_new_session=True)
        self.q = queue.Queue()
        self.sid, self.turns, self.born, self.at = sid, 0, time.time(), time.time()
        self.cost = 0.0   # 켜 둔 동안 쌓인 값 (차례마다 그 차례 몫만 적으려고)
        self.busy = threading.Lock()

        def pump():
            try:
                for raw in self.p.stdout:
                    self.q.put(raw)
            except Exception as _oops_e:
                oops.note(_oops_e)
            self.q.put(None)
        threading.Thread(target=pump, daemon=True).start()

    def alive(self):
        return self.p.poll() is None

    def close(self):
        try:
            self.p.stdin.close()
        except Exception as _oops_e:
            oops.note(_oops_e)
        try:
            os.killpg(self.p.pid, signal.SIGTERM)
        except Exception:
            try:
                self.p.terminate()
            except Exception as _oops_e:
                oops.note(_oops_e)


def _key(cmd, cwd, engine=None, env=None):
    return hashlib.sha1(json.dumps([cmd, cwd, getattr(engine, "name", ""), (env or {}).get("CLAUDE_CONFIG_DIR", "")], ensure_ascii=False).encode("utf-8")).hexdigest()


def _conf(engine, name, default):
    try:
        v = engine.conf.get(name)
        return default if v is None else type(default)(v)
    except Exception:
        return default


def _drop(w):
    with _LOCK:
        if _SLOT["w"] is w:
            _SLOT.update(key=None, w=None)
    w.close()


def _take(engine, cmd, cwd, env, resume):
    """쓸 수 있는 켜 둔 Claude 를 가져온다. 없으면 이 대화로 새로 켠다. 다른 차례가 쓰는 중이면 None (예전 길로)."""
    key = _key(cmd, cwd, engine=engine, env=env)
    most = _conf(engine, "warm_turns", 30)
    life = _conf(engine, "warm_life_sec", 3 * 3600)
    with _LOCK:
        w = _SLOT["w"]
        if w is not None and w.busy.locked():
            return None
        ok = (w is not None and _SLOT["key"] == key and w.alive() and w.turns < most and time.time() - w.born < life
              and ((resume and w.sid == resume) or (not resume and w.turns == 0 and w.sid is None)))
        if not ok:
            if w is not None:
                w.close()
            w = _Proc(cmd + (["--resume", str(resume)] if resume else []), cwd, env, sid=str(resume) if resume else None)
            _SLOT.update(key=key, w=w)
        if not w.busy.acquire(blocking=False):
            return None
        return w


def prewarm(engine, fresh_after=30 * 60):
    """새 대화가 오면 바로 받도록 아직 안 쓴 Claude 하나를 켜 둔다 (worker 가 1분마다 부름).
    - 자리가 비었거나 죽었으면 켠다.
    - 자리의 대화가 fresh_after 초 넘게 쉬었으면(다음 말은 새 대화) 새 것으로 바꾼다.
    - 안 쓴 채 warm_recycle_sec 가 지나면 새로 켠다 (로그인·프로그램이 바뀌었을 수 있다)."""
    spec = _LAST["spec"]
    if not spec:
        return "no_spec"
    cmd, cwd, env = spec
    key = _key(cmd, cwd, engine=engine, env=env)
    recycle = _conf(engine, "warm_recycle_sec", 3600)
    with _LOCK:
        w = _SLOT["w"]
        if w is not None and w.busy.locked():
            return "busy"
        if w is not None and _SLOT["key"] == key and w.alive():
            if w.turns == 0 and w.sid is None and time.time() - w.born < recycle:
                return "ready"
            if (w.turns > 0 or w.sid) and time.time() - w.at < fresh_after:
                return "talking"   # 이어 물을 수 있게 그대로 둔다
        if w is not None:
            w.close()
        _SLOT.update(key=key, w=_Proc(cmd, cwd, env))
        return "spawned"


def close_all():
    with _LOCK:
        w = _SLOT["w"]
        _SLOT.update(key=None, w=None)
    if w is not None:
        w.close()


def status():
    w = _SLOT["w"]
    if w is None:
        return None
    return {"alive": w.alive(), "sid": (w.sid or "")[:8], "turns": w.turns, "age": int(time.time() - w.born),
            "idle": int(time.time() - w.at), "busy": w.busy.locked(), "pid": w.p.pid}


class WarmTalk(Run):
    """켜 둔 Claude 에 한 차례를 보내고 그 차례의 사건을 낸다."""

    def __init__(self, engine, req, cmd, env, cold):
        self.engine, self.req, self.env, self.cold = engine, req, env, cold
        c = list(cmd)
        if "--resume" in c:   # 이어 갈 대화는 _take 가 붙인다 (켜 둔 것을 알아보는 열쇠에 섞이지 않게)
            i = c.index("--resume")
            del c[i:i + 2]
        self.cmd = c + ["--input-format", "stream-json"]
        self.cwd = req.cwd
        self.w, self.killed, self.coldrun = None, False, None

    def kill(self):
        self.killed = True
        if self.coldrun:
            self.coldrun.kill()
        if self.w is not None:   # 한 차례만 멈출 수는 없다: 켜 둔 것을 끄고 다음에 새로 켠다
            _drop(self.w)

    def _cold(self):
        self.coldrun = self.cold()
        for ev in self.coldrun.events():
            yield ev

    def events(self):
        resume = getattr(self.req, "resume", None)
        _LAST["spec"] = (list(self.cmd), self.cwd, self.env)
        try:
            w = _take(self.engine, self.cmd, self.cwd, self.env, resume)
        except Exception:
            w = None
        if w is None:
            yield {"t": "log", "line": "warm busy → cold"}
            for ev in self._cold():
                yield ev
            return
        self.w = w
        started = time.time()
        state = {"result": None, "text": "", "usage": empty_usage(), "plain": []}
        got_any = False
        try:
            line = json.dumps({"type": "user", "message": {"role": "user", "content": self.req.prompt}}, ensure_ascii=False) + "\n"
            w.p.stdin.write(line.encode("utf-8"))
            w.p.stdin.flush()
            if w.sid:
                yield {"t": "session", "id": w.sid}
            end = started + float(self.req.timeout or 180)
            mute = _conf(self.engine, "warm_first_line_sec", 20.0)   # 한 줄도 안 나오면 켜 둔 것이 고장: 예전 길로
            while state["result"] is None and not self.killed and time.time() < end:
                try:
                    raw = w.q.get(timeout=0.5)
                except queue.Empty:
                    if not got_any and time.time() - started > mute:
                        state["err"] = "mute"
                        break
                    continue
                if raw is None:
                    break
                try:
                    m = json.loads(raw.decode("utf-8", "replace"))
                except ValueError:
                    continue
                if not isinstance(m, dict):
                    continue
                got_any = True
                for ev in self.engine.parse(m, state, self.req) or ():
                    if ev.get("t") == "session":
                        if w.sid and ev["id"] == w.sid:
                            continue   # 차례마다 다시 오는 같은 번호는 한 번만
                        w.sid = ev["id"]
                    yield ev
        except Exception as e:
            state["err"] = type(e).__name__
        finally:
            w.turns += 1
            w.at = time.time()
            try:
                w.busy.release()
            except Exception as _oops_e:
                oops.note(_oops_e)
        res = state["result"]
        if res is None and not self.killed and not state["text"]:
            # 켜 둔 것이 말없이 끝났다(못 켬·로그인 풀림·이어 갈 대화가 없음 등): 버리고 예전 길로 다시
            _drop(w)
            self.w = None
            yield {"t": "log", "line": "warm silent (%s) → cold" % ("any" if got_any else "none")}
            for ev in self._cold():
                yield ev
            return
        if res is None:   # 끝을 못 받았다: 켜 둔 것을 버린다
            _drop(w)
            res = {"ok": False, "text": state["text"], "subtype": "warm_" + (state.get("err") or ("killed" if self.killed else "timeout"))}
        u = res.setdefault("usage", state["usage"])
        u["duration_ms"] = int((time.time() - started) * 1000)
        try:   # total_cost_usd 가 켜 둔 동안 쌓인 값이면 이 차례 몫만
            c = float(u.get("cost") or 0)
            if w.cost and c >= w.cost:
                u["cost"] = round(c - w.cost, 6)
            w.cost = c
        except Exception as _oops_e:
            oops.note(_oops_e)
        settle(res)
        if res.get("ok"):
            res["fail"] = None
        elif not res.get("fail"):
            res["fail"] = "timeout" if "timeout" in str(res.get("subtype")) else classify(" ".join([res.get("text") or "", str(res.get("subtype") or "")]))
        res.update(t="result", stderr="", exit=0)
        yield {"t": "log", "line": "warm turn %d %s" % (w.turns, res.get("subtype"))}
        yield res
