# -*- coding: utf-8 -*-
"""12-03 plop 을 다시 켜도 돌던 AI 가 끊기지 않게 (이어받기).

예전에는 AI 프로그램의 출력을 통로(pipe)로 받아서, plop 이 다시 켜지면 통로가 끊기고
새 plop 은 같은 일을 처음부터(또는 '이어서 해') 다시 돌렸다. 그동안 옛 AI 는 plop 밖에서 혼자 돌았다(고아).

이제 일(job)을 하는 AI 는 출력을 파일에 쓰게 띄우고 plop 은 그 파일을 따라 읽는다.
  data/run/live/<일 번호>/meta.json  누가·언제 띄웠나 (pid, 시작 시각, 엔진, 모델)
                         in.txt     AI 에게 준 글 (표준 입력)
                         out.jsonl  AI 의 출력 (표준 출력)
                         err.txt    AI 의 오류 출력
                         rc         끝났을 때 종료 코드 (sh 가 씀)
                         consumed   plop 이 결과까지 다 읽었다는 표시
plop 이 다시 켜지면 store._recover 가 adoptable() 로 살아 있는(또는 그사이 끝난) 실행을 찾아 그 일은 '하는 중'으로 두고,
worker 가 같은 파일을 처음부터 다시 읽어 이어받는다. 표준 라이브러리만 쓴다.
"""
from __future__ import annotations
import oops  # c1-1210
import safefile  # a1-1210
import json, os, shutil, signal, subprocess, threading, time

WRAP = 'IN="$1"; OUT="$2"; ERR="$3"; RC="$4"; shift 4; "$@" < "$IN" > "$OUT" 2> "$ERR"; echo $? > "$RC.tmp" && mv "$RC.tmp" "$RC"'


def on():
    """설정 detach_runs(기본 켬). HUB_DETACH=0 이면 예전처럼 통로로 받는다."""
    if os.environ.get("HUB_DETACH") == "0":
        return False
    try:
        import config
        return bool(config.get().get("detach_runs", True))
    except Exception:
        return True


def dir_for(data_dir, jid):
    return os.path.join(data_dir, "run", "live", str(jid))


def _lstart(pid):
    """프로세스가 시작된 시각 글자(ps lstart). 같은 번호를 다른 프로그램이 다시 받았는지 가리는 데 쓴다.
    끝났는데 거둬지지 않은 것(좀비)은 빈 글자로 돌려 죽은 것으로 본다."""
    # _PS_UNKNOWN_1203: ps 를 못 돌렸으면(바쁜 Mac 에서 시간 넘김, fork 실패) None = 모름. 죽었다고 보지 않는다.
    try:
        out = subprocess.run(["ps", "-o", "stat=,lstart=", "-p", str(int(pid))], capture_output=True, text=True, timeout=5).stdout.split()
    except Exception:
        return None
    if not out:
        try:
            os.kill(int(pid), 0)
            return None   # 프로세스는 있는데 ps 가 아무것도 못 줬다: 모름
        except ProcessLookupError:
            return ""
        except Exception:
            return None
    if out[0].startswith("Z"):
        return ""
    return " ".join(out[1:])


def _read_json(path):
    try:
        with open(path, encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def alive(meta):
    pid = (meta or {}).get("pid")
    if not pid:
        return False
    try:
        os.kill(int(pid), 0)
    except ProcessLookupError:
        return False
    except PermissionError:
        pass
    want = meta.get("lstart")
    if not want:
        return True
    got = _lstart(pid)
    return got is None or got == want


def state(data_dir, jid):
    """이 일의 이어받을 실행: None | {"meta":…, "done": rc 가 있나}. 다 읽은 것·죽은 것은 None."""
    d = dir_for(data_dir, jid)
    meta = _read_json(os.path.join(d, "meta.json"))
    if not meta or os.path.exists(os.path.join(d, "consumed")):
        return None
    if os.path.exists(os.path.join(d, "rc")):
        return {"meta": meta, "done": True}
    if alive(meta):
        return {"meta": meta, "done": False}
    return None


def adoptable(data_dir):
    """다시 켜진 plop 이 이어받을 일 번호들 → meta."""
    root = os.path.join(data_dir, "run", "live")
    out = {}
    try:
        names = os.listdir(root)
    except OSError:
        return out
    for n in names:
        if not n.isdigit():
            continue
        s = state(data_dir, int(n))
        if s:
            out[int(n)] = s["meta"]
    return out


def clear(data_dir, jid):
    shutil.rmtree(dir_for(data_dir, jid), ignore_errors=True)


def spawn(data_dir, jid, cmd, stdin_text, env, cwd, extra=None):
    """AI 를 출력이 파일로 가게 띄운다. 새 세션(무리)으로 띄워 plop 이 꺼져도 함께 꺼지지 않는다."""
    d = dir_for(data_dir, jid)
    shutil.rmtree(d, ignore_errors=True)
    os.makedirs(d, exist_ok=True)
    try:
        os.chmod(d, 0o700)
    except OSError:
        pass
    p_in, p_out, p_err, p_rc = (os.path.join(d, x) for x in ("in.txt", "out.jsonl", "err.txt", "rc"))
    with open(p_in, "w", encoding="utf-8") as f:
        f.write(stdin_text or "")
    open(p_out, "w").close()
    p = subprocess.Popen(["/bin/sh", "-c", WRAP, "sh", p_in, p_out, p_err, p_rc] + list(cmd),
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         cwd=cwd, env=env, start_new_session=True)
    meta = dict(extra or {}, pid=p.pid, lstart=_lstart(p.pid), started=time.time(), cmd0=os.path.basename(str(cmd[0])))
    safefile.write_json(os.path.join(d, "meta.json"), meta)
    return Live(d, meta, p)


def attach(data_dir, jid):
    s = state(data_dir, jid)
    return Live(dir_for(data_dir, jid), s["meta"], None) if s else None


class Live:
    """파일로 도는 실행 하나. lines() 로 출력 줄을 따라 읽는다."""

    def __init__(self, d, meta, popen):
        self.d, self.meta, self.popen = d, meta, popen
        self.pid = int(meta["pid"])
        self.adopted = popen is None
        self._checked = None   # 이어받은 실행의 시작 시각(ps) 대조를 마지막으로 한 때
        self._ok = True

    def path(self, name):
        return os.path.join(self.d, name)

    def done(self):
        return os.path.exists(self.path("rc"))

    def running(self):
        if self.done():
            return False
        if self.popen is not None:
            return self.popen.poll() is None
        return self._alive_cheap()

    def _alive_cheap(self, every=30.0):
        """flowcheck-1203: 이어받은 실행은 lines() 가 0.1초마다 묻는다. 그때마다 ps 를 띄우면(fork) plop 서버 전체가
        10~35초씩 멎었다(줄 화면이 오래 돎). 번호가 살아 있는지는 kill 0 으로만 보고, 시작 시각 대조(ps)는 30초에 한 번."""
        try:
            os.kill(self.pid, 0)
        except ProcessLookupError:
            return False
        except PermissionError:
            pass
        now = time.monotonic()
        if self._checked is None or now - self._checked >= every:
            self._checked = now
            self._ok = alive(self.meta)
        return self._ok

    def returncode(self):
        try:
            with open(self.path("rc")) as f:
                return int(f.read().strip() or 0)
        except (OSError, ValueError):
            return None if self.running() else -9

    def stderr_tail(self, n=2000):
        try:
            with open(self.path("err.txt"), "rb") as f:
                f.seek(0, 2)
                size = f.tell()
                f.seek(max(0, size - n))
                return f.read().decode("utf-8", "replace")
        except OSError:
            return ""

    def lines(self, stop=lambda: False, tick=0.1):
        """출력 파일의 줄을 처음부터 읽고, 끝날 때까지 새로 붙는 줄을 따라 읽는다.
        끝은 rc 파일이 생기고 남은 줄을 다 읽었을 때, 또는 프로세스가 rc 없이 사라졌을 때(강제로 꺼짐)."""
        buf = b""
        gone_at = None
        with open(self.path("out.jsonl"), "rb") as f:
            while True:
                chunk = f.read(65536)
                if chunk:
                    buf += chunk
                    while b"\n" in buf:
                        line, buf = buf.split(b"\n", 1)
                        yield line.decode("utf-8", "replace") + "\n"
                    continue
                if self.done():
                    rest = f.read()
                    if rest:
                        buf += rest
                        continue
                    if buf.strip():
                        yield buf.decode("utf-8", "replace")
                    return
                if not self.running():
                    gone_at = gone_at or time.time()
                    if time.time() - gone_at > 2:   # rc 를 쓰기 전에 무리째 꺼졌다
                        if buf.strip():
                            yield buf.decode("utf-8", "replace")
                        return
                if stop():
                    return
                time.sleep(tick)

    def _reused(self):
        """적어 둔 번호를 지금은 다른 프로그램이 쓰고 있나(시작 시각이 다름). 그 프로그램의 무리를 죽이지 않게(12-17 점검 중간)."""
        want = self.meta.get("lstart")
        got = _lstart(self.pid) if want else None
        return bool(got) and got != want

    def kill(self, sig=signal.SIGTERM, hard_after=8.0):
        if self._reused():
            return
        try:
            os.killpg(self.pid, sig)   # start_new_session 으로 띄웠으니 무리 번호 = sh 의 번호
        except Exception:
            try:
                os.kill(self.pid, sig)
            except Exception as _oops_e:
                oops.note(_oops_e)
            return
        if sig != signal.SIGKILL and hard_after:   # SIGTERM 을 무시하는 딸린 프로그램은 몇 초 뒤 SIGKILL
            t = threading.Timer(hard_after, self._finish_kill)
            t.daemon = True
            t.start()

    def _finish_kill(self):
        try:
            os.killpg(self.pid, 0)
        except OSError:
            return   # 무리가 다 끝났다
        if not self._reused():
            try:
                os.killpg(self.pid, signal.SIGKILL)
            except OSError:
                pass

    def sweep(self):
        """끝난 뒤 AI 가 띄워 두고 간 딸린 프로그램(MCP 서버, 개발 서버)이 남아 있으면 무리째 끈다.
        rc 가 없는데 sh 가 아직 살아 있으면(끝난 게 아니다) 끄지 않는다 (12-03 #346)."""
        if not self.done():
            try:
                os.kill(self.pid, 0)
                return
            except ProcessLookupError:
                pass
            except Exception:
                return
        self.kill(signal.SIGTERM)

    def consumed(self):
        try:
            open(self.path("consumed"), "w").close()
            os.remove(self.path("in.txt"))
        except OSError:
            pass
        if self.popen is not None:
            try:
                self.popen.wait(timeout=1)
            except Exception as _oops_e:
                oops.note(_oops_e)


def sweep_old(data_dir, keep_sec=3 * 86400):
    """다 읽은 지 오래된 실행 폴더와, 죽었는데 끝나지도 않은 폴더를 치운다 (다시 켤 때 한 번)."""
    root = os.path.join(data_dir, "run", "live")
    try:
        names = os.listdir(root)
    except OSError:
        return
    now = time.time()
    for n in names:
        d = os.path.join(root, n)
        try:
            age = now - os.path.getmtime(d)
        except OSError:
            continue
        if os.path.exists(os.path.join(d, "consumed")) and age > keep_sec:
            shutil.rmtree(d, ignore_errors=True)
        elif n.isdigit() and state(data_dir, int(n)) is None and not os.path.exists(os.path.join(d, "consumed")) and age > 3600:
            shutil.rmtree(d, ignore_errors=True)
