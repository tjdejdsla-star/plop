# -*- coding: utf-8 -*-
"""켜 둔 AI 에 한 차례씩 묻기.

대화 AI(Claude·Gemini)는 물을 때마다 새로 켜면 켜지는 데만 1~6초가 들고 지난 대화도 다시 읽는다. 한 번 켜 두고 줄마다 한 차례씩
물으면(`--input-format stream-json`) 그만큼 빠르다. 1.16.8 의 Gemini, talkfast-1203 의 Claude 가 따로 갖고 있던 것을 fast5-1223 에서
하나로 모았다.

- 이어 묻는 말은 그 대화가 켜져 있는 자리로, 새 대화는 아직 안 쓴 새 자리로 간다. 스레드마다 대화가 따로라(worker._sess_key) 자리도 여럿이다.
- 새 자리는 worker 가 1분마다 하나를 미리 켜 둔다(keep). 많아지면 가장 오래 쉰 자리부터 닫는다. 자리 하나에 램 130~380MB.
- 한 번 묻고 닫는 일(나누기, 보고 다듬기)은 말이 왔을 때 켜기 시작한 자리(spare)로 간다. 대화가 답하는 동안 다 켜져서 켜지는 시간을 기다리지 않는다.
- 같은 대화를 다른 차례가 쓰는 중이거나, 못 켜거나, 켜 둔 것이 말없이 죽으면 한 번 켜고 끝나는 예전 길(cold)로 간다.
"""
from __future__ import annotations
import hashlib, json, os, queue, signal, subprocess, threading, time

import oops
from .base import Run, classify, empty_usage, settle

POOLS = {}            # 엔진 이름 → Pool. 설정이 바뀌어 엔진을 다시 만들어도 켜 둔 자리를 놓치지 않게 여기 둔다
KEEP = 3 * 3600       # 이만큼 쉰 대화 자리는 이어 쓰지 않는다
FRESH = 3600          # 안 쓴 채 이만큼 지난 새 자리는 다시 켠다 (로그인·프로그램이 바뀌었을 수 있다)
ONCE = 15 * 60        # 한 번 묻고 닫을 자리는 이만큼 쓰지 않으면 닫는다 (다음 말이 오면 다시 켠다)
WHOSE = ("CLAUDE_CONFIG_DIR", "XDG_CONFIG_HOME", "HOME")    # 계정이 갈리는 환경


def pool(name):
    return POOLS.setdefault(name, Pool())


def close_all():
    for p in list(POOLS.values()):
        p.close()


def room(free):
    """켜 둘 자리 수. free 는 남은 램 비율(%), 모르면 None. 넉넉할 때만 여럿 켜 둔다."""
    try:
        total = os.sysconf("SC_PHYS_PAGES") * os.sysconf("SC_PAGE_SIZE") / 2.0 ** 30
    except (AttributeError, OSError, ValueError):
        total = 8.0
    left = total * (50 if free is None else free) / 100.0
    return 3 if left >= 8 else 2 if left >= 4 else 1


class Seat:
    """켜 둔 프로그램 하나 = 대화 하나."""

    def __init__(self, cmd, cwd, env, sid=None, once=False):
        self.once = once    # 한 번 묻고 닫을 자리. 대화 자리 수에 넣지 않는다
        self.p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                  cwd=cwd, env=env, start_new_session=True)
        self.q = queue.Queue()
        self.sid, self.turns, self.born, self.at = sid, 0, time.time(), time.time()
        self.busy = threading.Lock()
        threading.Thread(target=self._pump, daemon=True).start()

    def _pump(self):
        with oops.quiet():
            for raw in self.p.stdout:
                self.q.put(raw)
        self.q.put(None)

    def fresh(self):
        return self.turns == 0 and self.sid is None

    def alive(self):
        return self.p.poll() is None

    def close(self):
        with oops.quiet():
            self.p.stdin.close()
        try:
            os.killpg(self.p.pid, signal.SIGTERM)
        except Exception:
            with oops.quiet():
                self.p.terminate()


class Pool:
    """엔진 하나가 켜 둔 자리들. 켜는 모양(명령·폴더·계정)이 다르면 서로 섞지 않는다."""

    def __init__(self):
        self.lock = threading.Lock()
        self.seats = {}     # 열쇠 → [Seat, …]
        self.shapes = {}    # 열쇠 → {"cmd", "cwd", "env", "at"}
        self.bad = {}       # 열쇠 → 켜자마자 꺼진 때. 그 모양은 한동안 미리 켜 두지 않는다
        self.most = 3       # 켜 두는 자리 수. worker 가 램을 보고 바꾼다

    @staticmethod
    def key(cmd, cwd, env):
        return hashlib.sha1(json.dumps([list(cmd), cwd] + [(env or {}).get(k, "") for k in WHOSE], ensure_ascii=False).encode("utf-8")).hexdigest()

    def learn(self, cmd, cwd, env):
        """이 모양으로 대화한다: 새 자리를 이 모양으로 미리 켜 둔다."""
        k = self.key(cmd, cwd, env)
        self.shapes[k] = {"cmd": list(cmd), "cwd": cwd, "env": env, "at": time.time()}
        return k

    def _shut(self, closing):
        for w in closing:
            w.close()

    def _remove(self, key, w):
        L = self.seats.get(key) or []
        if w in L:
            L.remove(w)
        if not L:
            self.seats.pop(key, None)

    def _stale(self, now, rest, turns=None):
        """죽었거나, 오래 쉬었거나, 차례가 너무 많은 자리를 뺀다. (lock 안에서) → 닫을 것들"""
        out = []
        for key in list(self.seats):
            for w in list(self.seats[key]):
                if not w.busy.locked() and (not w.alive() or now - w.at > (ONCE if w.once else FRESH if w.fresh() else rest)
                                            or (turns and w.turns >= turns)):
                    if w.fresh() and not w.alive():
                        self.bad[key] = now
                    self._remove(key, w)
                    out.append(w)
        return out

    def _talking(self):
        return sum(not w.once for L in self.seats.values() for w in L)

    def _trim(self, spare=None):
        """많이 켜졌으면 가장 오래 쉰 것부터. 방금 켠 새 자리(spare)는 남긴다. (lock 안에서) → 닫을 것들"""
        rows = sorted(((w.at, key, w) for key, L in self.seats.items() for w in L if w is not spare and not w.once and not w.busy.locked()),
                      key=lambda x: x[0])
        over = self._talking() - max(1, self.most)
        out = []
        for _, key, w in rows[:max(0, over)]:
            self._remove(key, w)
            out.append(w)
        return out

    def take(self, cmd, cwd, env, resume=None, resume_flag="--resume", rest=KEEP, turns=None):
        """이어 갈 대화면 그 대화의 자리, 새 대화면 아직 안 쓴 자리. 없으면 켠다. 잡은 채로 돌려준다.
        같은 대화를 다른 차례가 쓰는 중이면 None (예전 길로)."""
        resume = str(resume) if resume else None
        with self.lock:
            key = self.learn(cmd, cwd, env)
            closing = self._stale(time.time(), rest, turns)
            L = self.seats.setdefault(key, [])
            want = [w for w in L if (w.sid == resume if resume else w.fresh())]
            w = next((w for w in want if w.busy.acquire(blocking=False)), None)
            if w is None and not (resume and want):
                w = Seat(list(cmd) + ([resume_flag, resume] if resume else []), cwd, env, sid=resume)
                w.busy.acquire()
                L.append(w)
            if not L:
                self.seats.pop(key, None)
            closing += self._trim()
        self._shut(closing)
        return w

    def drop(self, w):
        with self.lock:
            for key in list(self.seats):
                self._remove(key, w)
        w.close()

    def leave(self, sid):
        """더 이어 가지 않을 대화의 자리를 닫는다 (문맥이 다 차서 다음 말은 새 대화로 갈 때)."""
        with self.lock:
            gone = [w for L in self.seats.values() for w in L if sid and w.sid == str(sid) and not w.busy.locked()]
        for w in gone:
            self.drop(w)

    def keep(self, rest=30 * 60, unused=2 * 3600):
        """다음 새 대화가 기다리지 않게 마지막에 쓴 모양으로 새 자리 하나를 켜 둔다 (worker 가 1분마다).
        rest 초 넘게 쉰 대화 자리는 닫고, unused 초 동안 이 AI 로 대화한 적이 없으면 켜 두지 않는다."""
        now, made = time.time(), None
        with self.lock:
            closing = self._stale(now, rest)
            for k in [k for k, v in self.shapes.items() if now - v["at"] > unused]:
                self.shapes.pop(k)
                for w in [w for w in self.seats.get(k) or [] if w.fresh() and not w.busy.locked()]:
                    self._remove(k, w)
                    closing.append(w)
            if self.shapes:
                key = max(self.shapes, key=lambda k: self.shapes[k]["at"])
                for k in list(self.seats):      # 예전 모양(지시문·모델이 바뀌기 전)의 새 자리는 쓸 일이 없다
                    for w in [w for w in self.seats[k] if k != key and w.fresh() and not w.once and not w.busy.locked()]:
                        self._remove(k, w)
                        closing.append(w)
                spare = any(w.fresh() for w in self.seats.get(key) or [])
                full = self._talking() >= self.most and self.most < 2   # 램이 빠듯하면 하던 대화를 지킨다
                if not spare and not full and now - self.bad.get(key, 0) > FRESH:
                    s = self.shapes[key]
                    with oops.quiet():
                        made = Seat(s["cmd"], s["cwd"], s["env"])
                        self.seats.setdefault(key, []).append(made)
                        closing += self._trim(spare=made)
        self._shut(closing)
        return "spawned" if made else "ready"

    def spare(self, cmd, cwd, env):
        """한 번 묻고 닫을 자리를 하나 켜 둔다. 이미 있으면 그대로, 램이 빠듯하면 켜지 않는다."""
        key, now = self.key(cmd, cwd, env), time.time()
        with self.lock:
            closing = self._stale(now, KEEP)
            for k in list(self.seats):      # 켜는 모양이 바뀌기 전의 것
                for w in [w for w in self.seats[k] if k != key and w.once and not w.busy.locked()]:
                    self._remove(k, w)
                    closing.append(w)
            have = next((w for w in self.seats.get(key) or [] if w.once and w.fresh() and not w.busy.locked()), None)
            if have:
                have.at = now
            elif self.most > 1 and now - self.bad.get(key, 0) > FRESH:
                try:
                    self.seats.setdefault(key, []).append(Seat(cmd, cwd, env, once=True))
                except OSError as _oops_e:
                    oops.note(_oops_e)
                    if not self.seats[key]:
                        self.seats.pop(key)
        self._shut(closing)

    def grab(self, cmd, cwd, env):
        """켜 둔 한 번짜리 자리를 잡는다. 없으면 None."""
        with self.lock:
            return next((w for w in self.seats.get(self.key(cmd, cwd, env)) or []
                         if w.once and w.fresh() and w.alive() and w.busy.acquire(blocking=False)), None)

    def close(self):
        """모두 닫는다 (계정 바꾸기, 램 부족, 끄기)."""
        with self.lock:
            gone = [w for L in self.seats.values() for w in L]
            self.seats.clear()
            self.shapes.clear()
        self._shut(gone)

    def status(self):
        with self.lock:
            return [{"alive": w.alive(), "sid": (w.sid or "")[:8], "turns": w.turns, "age": int(time.time() - w.born),
                     "idle": int(time.time() - w.at), "busy": w.busy.locked(), "pid": w.p.pid}
                    for L in self.seats.values() for w in L]


class WarmRun(Run):
    """켜 둔 자리에 한 차례를 보내고 그 차례의 사건을 낸다."""
    resume_flag = "--resume"
    first_line = 0      # 이 초 동안 한 줄도 안 나오면 켜 둔 것이 고장 난 것으로 본다 (0 이면 보지 않음)

    def __init__(self, engine, req, cmd, env, cold):
        self.engine, self.req, self.cmd, self.cwd, self.env, self.cold = engine, req, cmd, req.cwd, env, cold
        self.pool = pool(engine.name)
        self.w, self.killed, self.coldrun = None, False, None

    def line(self):
        """이 AI 가 받는 꼴의 한 차례."""
        raise NotImplementedError

    def learn(self):
        """켜지 않고 켜는 모양만 적어 둔다 (worker 가 첫 말 전에 새 자리를 켜 둘 때)."""
        self.pool.learn(self.cmd, self.cwd, self.env)

    def seat(self):
        """이 차례를 맡을 자리를 잡아 온다. 없으면 None (예전 길로)."""
        return self.pool.take(self.cmd, self.cwd, self.env, getattr(self.req, "resume", None), self.resume_flag,
                              rest=self.conf("warm_life_sec", float(KEEP)), turns=self.conf("warm_turns", 60))

    def broken(self, res):
        """켜 둔 모양 자체가 이 프로그램에 맞지 않아 난 실패인가. 그러면 cold 로 다시 묻는다."""
        return False

    def conf(self, name, default):
        try:
            v = self.engine.conf.get(name)
            return default if v is None else type(default)(v)
        except (TypeError, ValueError):
            return default

    def kill(self):
        self.killed = True
        if self.coldrun:
            self.coldrun.kill()
        if self.w is not None:   # 한 차례만 멈출 수는 없다: 켜 둔 것을 끄고 다음에 새로 켠다
            self.pool.drop(self.w)

    def _cold(self, why):
        yield {"t": "log", "line": "warm %s → cold" % why}
        self.coldrun = self.cold()
        for ev in self.coldrun.events():
            yield ev

    def events(self):
        try:
            w = self.seat()
        except Exception as _oops_e:
            oops.note(_oops_e)
            w = None
        if w is None:
            for ev in self._cold("busy"):
                yield ev
            return
        self.w = w
        started, got_any = time.time(), False
        state = {"result": None, "text": "", "usage": empty_usage(), "plain": []}
        mute = self.conf("warm_first_line_sec", float(self.first_line))
        try:
            w.p.stdin.write((json.dumps(self.line(), ensure_ascii=False) + "\n").encode("utf-8"))
            w.p.stdin.flush()
            if w.sid:
                yield {"t": "session", "id": w.sid}
            end = started + float(self.req.timeout or 180)
            while state["result"] is None and not self.killed and time.time() < end:
                try:
                    raw = w.q.get(timeout=0.5)
                except queue.Empty:
                    if mute and not got_any and time.time() - started > mute:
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
                        if w.sid == ev["id"]:
                            continue   # 차례마다 다시 오는 같은 번호는 한 번만
                        w.sid = ev["id"]
                    yield ev
        except Exception as e:
            state["result"], state["err"] = None, type(e).__name__
        finally:
            w.turns += 1
            w.at = time.time()
            w.busy.release()
            if w.once:
                self.pool.drop(w)
        res = state["result"]
        broken = bool(res) and not self.killed and self.broken(res)
        if broken or (res is None and not self.killed and not state["text"]):
            # 켜 둔 것이 말없이 끝났다(못 켬·로그인 풀림·이어 갈 대화가 없음 등): 버리고 예전 길로 다시
            self.pool.drop(w)
            self.w = None
            for ev in self._cold("broken" if broken else "silent (%s)" % ("any" if got_any else "none")):
                yield ev
            return
        if res is None:   # 끝을 못 받았다: 켜 둔 것을 버린다
            self.pool.drop(w)
            res = {"ok": False, "text": state["text"], "subtype": "warm_" + (state.get("err") or ("killed" if self.killed else "timeout"))}
        res.setdefault("usage", state["usage"])["duration_ms"] = int((time.time() - started) * 1000)   # AI 가 주는 값은 켜 둔 동안 쌓인 것일 수 있다
        settle(res)   # plopfix-336: 한도 안내만 답으로 온 것은 끝남이 아니다
        if res.get("ok"):
            res["fail"] = None
        elif not res.get("fail"):
            res["fail"] = "timeout" if "timeout" in str(res.get("subtype")) else classify(" ".join([res.get("text") or "", str(res.get("subtype") or "")]))
        res.update(t="result", stderr="", exit=0)
        yield {"t": "log", "line": "warm turn %d %s" % (w.turns, res.get("subtype"))}
        yield res
