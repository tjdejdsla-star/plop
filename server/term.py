# -*- coding: utf-8 -*-
"""term-1211 plop 터미널 (Paseo·Orca 대조 501·511·512·516·402·515·991).

작업 자리·줄·프로젝트·폴더에서 로그인 셸(zsh -l)을 pty 로 연다. 창을 닫아도 셸은 살아 있고(511),
출력은 data/term/<id>.log(0600, 2MB 고리)에 남아 다시 붙으면 기록부터 보인다. plop 이 다시 켜져 셸이 끝났으면
기록은 그대로 보이고 alive:false. 끝난 지 하루 지난 기록은 치운다.

API (로그인·키 확인은 server.guard 그대로. 바깥 통로에서도 같은 확인을 거친다)
  POST /term {where, cols?, rows?, run?, profile?, title?}  → {id, cwd, title}
       where: site:N | thread:T | project:P | path:/폴더 (workwhere.py). 작업 폴더 밖은 Super 일 때만.
       profile:true 면 프로젝트 규칙의 term 명령(없으면 짐작한 것)을 먼저 돌린다(512).
  GET  /term                    → {terms: [{id, title, where, cwd, alive, exit, started, last, ai}]}
  GET  /term/<id>?since=&wait=  → {data, next, alive, exit}  (since 는 바이트 자리. 새 글이 없으면 wait 초(최대 25)까지 기다림)
  GET  /term/<id>/ws            웹소켓: 서버→ {"type":"data","data","next"} · {"type":"exit","exit"}
                                        손님→ {"type":"input","data"} · {"type":"resize","cols","rows"} · 그냥 글 = 입력
  POST /term/<id>/input {data} · /resize {cols, rows} · /close · POST /term/<id> {title}
  GET  /term/job/<N>?since=&wait= 일 N 의 AI 실행 출력(읽기만, 같은 꼴). plop logs N -f 가 쓴다(991).
  GET  /procs                   plop 이 띄운 것 {procs: [{id, kind, pid, title, job?, cpu, mem_mb, started}], disk}
  POST /procs/kill {id | pid}   plop 이 띄운 것만(일은 일 그만두기로). 그 밖의 pid 는 Super 일 때만.
  POST /internal/term/<id>/ai {state: "done"|"waiting"|"", app?}  (Mac 안에서만) tools/ai_hook.py 가 부른다(515).
state 의 하는 중인 일에 res {cpu, mem_mb}. ps 는 5초에 한 번만.
"""
from __future__ import annotations
import oops  # c1-1210
import fcntl, glob, json, os, re, shutil, signal, struct, subprocess, sys, termios, threading, time

import config
import workwhere

RING = 2 << 20          # 기록 고리 크기
KEEP = 1 << 20          # 고리가 넘치면 이만큼 남김
CHUNK = 256 << 10       # 한 번에 돌려주는 최대
MAX_WAIT = 25
MAX_ALIVE = 20
GONE_AFTER = 86400
ID_RE = re.compile(r"^t[0-9a-f]{8}$")
HELPER = "import os,sys,fcntl,termios\ntry: fcntl.ioctl(0, termios.TIOCSCTTY, 0)\nexcept OSError: pass\nos.execvp(sys.argv[1], sys.argv[1:])"
TERMS = {}
ENV_MORE = []   # 다른 조각이 더하는 환경 변수 (tid, cwd) -> dict (ports.py 의 PORT·PLOP_PORT)
_lock = threading.Lock()
_S = {"srv": None}


def _dir():
    d = os.path.join(config.DATA, "term")
    os.makedirs(d, exist_ok=True)
    try:
        os.chmod(d, 0o700)
    except OSError:
        pass
    return d


def _utf8_cut(b):
    """b 의 끝에 반쯤 잘린 UTF-8 글자가 있으면 그 앞까지의 길이."""
    n = len(b)
    for k in range(1, min(4, n) + 1):
        c = b[n - k]
        if c & 0xC0 == 0x80:
            continue
        need = 2 if c & 0xE0 == 0xC0 else 3 if c & 0xF0 == 0xE0 else 4 if c & 0xF8 == 0xF0 else 1
        return n - k if need > k else n
    return n


class Term:
    def __init__(self, tid, meta=None):
        self.id = tid
        self.cond = threading.Condition()
        self.fd = None
        self.proc = None
        m = meta or {}
        self.title = m.get("title") or ""
        self.where = m.get("where") or ""
        self.cwd = m.get("cwd") or ""
        self.pid = m.get("pid")
        self.started = m.get("started") or time.time()
        self.last = m.get("last") or self.started
        self.base = int(m.get("base") or 0)
        self.total = int(m.get("total") or 0)
        self.alive = bool(m.get("alive"))
        self.exit = m.get("exit")
        self.ai = m.get("ai") or ""
        self.job = m.get("job")

    @property
    def log(self):
        return os.path.join(_dir(), self.id + ".log")

    def meta(self):
        return {"id": self.id, "title": self.title, "where": self.where, "cwd": self.cwd, "pid": self.pid, "started": self.started,
                "last": self.last, "base": self.base, "total": self.total, "alive": self.alive, "exit": self.exit, "ai": self.ai, "job": self.job}

    def save(self):
        p = os.path.join(_dir(), self.id + ".json")
        tmp = p + ".tmp"
        fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(self.meta(), f, ensure_ascii=False)
        os.replace(tmp, p)

    def view(self):
        return {"id": self.id, "title": self.title, "where": self.where, "cwd": self.cwd, "alive": self.alive, "exit": self.exit,
                "started": self.started, "last": self.last, "ai": self.ai, "size": self.total}

    # ---- 기록
    def _append(self, b):
        fd = os.open(self.log, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
        try:
            os.write(fd, b)
        finally:
            os.close(fd)
        self.total += len(b)
        if self.total - self.base > RING:
            with open(self.log, "rb") as f:
                f.seek(-KEEP, 2)
                keep = f.read()
            tmp = self.log + ".tmp"
            fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
            with os.fdopen(fd, "wb") as f:
                f.write(keep)
            os.replace(tmp, self.log)
            self.base = self.total - len(keep)

    def read_from(self, since):
        since = max(int(since or 0), self.base)
        if since >= self.total:
            return "", self.total
        try:
            with open(self.log, "rb") as f:
                f.seek(since - self.base)
                b = f.read(CHUNK)
        except OSError:
            return "", self.total
        k = _utf8_cut(b) or len(b)
        return b[:k].decode("utf-8", "replace"), since + k

    def wait_new(self, since, secs):
        end = time.time() + max(0.0, min(float(secs), MAX_WAIT))
        with self.cond:
            while self.total <= max(since, self.base) and self.alive:
                left = end - time.time()
                if left <= 0:
                    break
                self.cond.wait(left)

    # ---- pty
    def _reader(self):
        while True:
            try:
                b = os.read(self.fd, 65536)
            except OSError:
                b = b""
            if not b:
                break
            with self.cond:
                try:
                    self._append(b)
                except OSError as _oops_e:
                    oops.note(_oops_e)
                self.last = time.time()
                self.cond.notify_all()
        rc = None
        try:
            rc = self.proc.wait(timeout=5) if self.proc else None
        except subprocess.TimeoutExpired:
            pass
        with self.cond:
            self.alive, self.exit, self.last = False, rc, time.time()
            try:
                os.close(self.fd)
            except OSError:
                pass
            self.fd = None
            self.cond.notify_all()
        self.save()

    def write(self, text):
        if not self.alive or self.fd is None:
            raise workwhere.Err(409, "끝난 터미널이에요.")
        b = str(text).encode("utf-8")
        while b:
            n = os.write(self.fd, b[:4096])
            b = b[n:]
        self.last = time.time()

    def resize(self, cols, rows):
        if self.fd is None:
            return
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))

    def close(self):
        if self.alive and self.pid:
            for sig in (signal.SIGHUP, signal.SIGTERM):
                try:
                    os.killpg(self.pid, sig)
                except OSError:
                    pass
                with self.cond:
                    self.cond.wait_for(lambda: not self.alive, 1.5)
                if not self.alive:
                    break
            if self.alive:
                try:
                    os.killpg(self.pid, signal.SIGKILL)
                except OSError:
                    pass


def _size(d):
    try:
        c = max(20, min(500, int(d.get("cols") or 100)))
        r = max(5, min(200, int(d.get("rows") or 30)))
    except (TypeError, ValueError):
        raise workwhere.Err(400, "cols·rows 는 숫자예요.")
    return c, r


def open_term(where="", cols=100, rows=30, run="", title="", job=None, env_more=None):
    cwd = workwhere.resolve(where)
    with _lock:
        if sum(1 for t in TERMS.values() if t.alive) >= MAX_ALIVE:
            raise workwhere.Err(429, "열린 터미널이 너무 많아요(%d개). 쓰지 않는 것을 닫아 주세요." % MAX_ALIVE)
        tid = "t" + os.urandom(4).hex()
    t = Term(tid, {"where": where or ("path:" + cwd), "cwd": cwd, "title": (title or os.path.basename(cwd) or cwd)[:60], "job": job})
    master, slave = os.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    shell = os.environ.get("SHELL") or "/bin/zsh"
    if not os.path.exists(shell):
        shell = "/bin/zsh" if os.path.exists("/bin/zsh") else "/bin/sh"
    env = dict(os.environ, TERM="xterm-256color", COLORTERM="truecolor", PLOP_TERM=tid, PLOP_URL="http://127.0.0.1:%s" % os.environ.get("HUB_PORT", "8787"))
    if job is None:
        env.pop("PLOP_INSIDE", None)   # 사람이 쓰는 터미널이다. 남겨 두면 그 안 AI 의 끝남·기다림 표시와 허락 중계(ai_hook)가 늘 꺼진다(12-17 점검 높음 17)
    env.setdefault("LANG", "ko_KR.UTF-8")
    for fn in ENV_MORE:
        try:
            env.update(fn(tid, cwd) or {})
        except Exception as _oops_e:
            oops.note(_oops_e)
    env.update(env_more or {})
    try:
        p = subprocess.Popen([sys.executable, "-c", HELPER, shell, "-l"], stdin=slave, stdout=slave, stderr=slave, cwd=cwd, env=env,
                             start_new_session=True, close_fds=True)
    finally:
        os.close(slave)
    t.fd, t.proc, t.pid, t.alive = master, p, p.pid, True
    with _lock:
        TERMS[tid] = t
    t.save()
    threading.Thread(target=t._reader, daemon=True, name="term-" + tid).start()
    if run:
        t.write(str(run).rstrip("\n") + "\n")
    return t


def get(tid):
    t = TERMS.get(tid) if ID_RE.match(str(tid or "")) else None
    if not t:
        raise workwhere.Err(404, "그런 터미널이 없어요.")
    return t


def listing():
    return sorted((t.view() for t in list(TERMS.values())), key=lambda x: -x["last"])


def _load_old():
    for f in glob.glob(os.path.join(_dir(), "t*.json")):
        try:
            with open(f, encoding="utf-8") as fh:
                m = json.load(fh)
        except (OSError, ValueError):
            continue
        tid = os.path.basename(f)[:-5]
        if not ID_RE.match(tid) or tid in TERMS:
            continue
        t = Term(tid, m)
        try:   # 기록 길이는 파일이 원본 (meta 는 열 때·끝날 때만 적힘)
            t.total = t.base + os.path.getsize(t.log)
        except OSError:
            t.total = t.base
        if t.alive:   # 지난 plop 이 띄운 셸: pty 를 잃었으니 끝난 터미널
            t.alive, t.exit = False, "restart"
            t.save()
        TERMS[tid] = t


def sweep(now=None):
    now = now or time.time()
    for tid, t in list(TERMS.items()):
        if not t.alive and now - (t.last or 0) > GONE_AFTER:
            for ext in (".log", ".json"):
                try:
                    os.remove(os.path.join(_dir(), tid + ext))
                except OSError:
                    pass
            TERMS.pop(tid, None)


# ------------------------------------------------------------ 일 출력 (991)
def job_out(jid, since=0, secs=0):
    import runlive
    d = runlive.dir_for(config.DATA, int(jid))
    out = os.path.join(d, "out.jsonl")
    if not os.path.isfile(out):
        return {"data": "", "next": 0, "alive": False, "exit": None, "gone": True}

    def alive_now():
        if os.path.exists(os.path.join(d, "rc")):
            return False
        try:
            with open(os.path.join(d, "meta.json"), encoding="utf-8") as f:
                pid = int(json.load(f).get("pid") or 0)
            os.kill(pid, 0)
            return True
        except (OSError, ValueError, TypeError):
            return False

    since = max(0, int(since or 0))
    end = time.time() + max(0.0, min(float(secs or 0), MAX_WAIT))
    while os.path.getsize(out) <= since and time.time() < end and alive_now():
        time.sleep(0.5)
    with open(out, "rb") as f:
        f.seek(min(since, os.path.getsize(out)))
        b = f.read(CHUNK)
    k = _utf8_cut(b) or len(b)
    rc = None
    try:
        rc = int(open(os.path.join(d, "rc")).read().strip())
    except (OSError, ValueError):
        pass
    return {"data": b[:k].decode("utf-8", "replace"), "next": since + k, "alive": alive_now(), "exit": rc}


# ------------------------------------------------------------ 프로세스 (516·402)
_ps = {"at": 0.0, "rows": {}, "comm": {}}


def ps_rows():
    """{pid: (ppid, cpu, rss_kb)} 5초 기억."""
    if time.time() - _ps["at"] < 5:
        return _ps["rows"]
    rows, comm = {}, {}
    try:
        out = subprocess.run(["ps", "-axo", "pid=,ppid=,pcpu=,rss=,comm="], capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=5, stdin=subprocess.DEVNULL).stdout
        for line in out.splitlines():
            p = line.split(None, 4)
            if len(p) == 5:
                rows[int(p[0])] = (int(p[1]), float(p[2]), int(p[3]))
                comm[int(p[0])] = os.path.basename(p[4].strip())
    except (OSError, ValueError, subprocess.SubprocessError) as _oops_e:
        oops.note(_oops_e)
    _ps.update(at=time.time(), rows=rows, comm=comm)
    return rows


def tree(pid):
    """pid 와 그 아래 모두."""
    rows = ps_rows()
    kids = {}
    for p, (pp, _, _) in rows.items():
        kids.setdefault(pp, []).append(p)
    out, todo = [], [int(pid)]
    while todo:
        x = todo.pop()
        if x in rows and x not in out:
            out.append(x)
            todo += kids.get(x, [])
    return out


def res(pid):
    rows = ps_rows()
    ps = tree(pid)
    return {"cpu": round(sum(rows[p][1] for p in ps), 1), "mem_mb": round(sum(rows[p][2] for p in ps) / 1024.0, 1)} if ps else None


def _job_runs():
    """하는 중인 일의 AI 실행 [(jid, pid, started)]."""
    import runlive
    out = []
    for f in glob.glob(os.path.join(config.DATA, "run", "live", "*", "meta.json")):
        d = os.path.dirname(f)
        if os.path.exists(os.path.join(d, "rc")):
            continue
        try:
            with open(f, encoding="utf-8") as fh:
                m = json.load(fh)
            out.append((int(os.path.basename(d)), int(m["pid"]), m.get("started")))
        except (OSError, ValueError, KeyError, TypeError):
            continue
    return out


EXTRA = []   # 다른 조각이 더하는 목록 함수 () -> [{id, kind, pid, title, started}] (ports.py 의 서비스)


def procs():
    rows = ps_rows()
    out = []
    st = _S["srv"].STORE if _S["srv"] else None
    for jid, pid, started in _job_runs():
        if pid not in rows:
            continue
        title = ""
        try:
            j = st.job(jid) if st else None
            title = (j or {}).get("title") or ""
        except Exception as _oops_e:
            oops.note(_oops_e)
        out.append(dict({"id": "job:%d" % jid, "kind": "job", "pid": pid, "title": title, "job": jid, "started": started}, **(res(pid) or {})))
    for t in list(TERMS.values()):
        if t.alive and t.pid in rows:
            out.append(dict({"id": "term:" + t.id, "kind": "term", "pid": t.pid, "title": t.title, "job": t.job, "started": t.started}, **(res(t.pid) or {})))
    for fn in EXTRA:
        try:
            for x in fn() or []:
                if x.get("pid") in rows:
                    out.append(dict(x, **(res(x["pid"]) or {})))
        except Exception as _oops_e:
            oops.note(_oops_e)
    seen = set()
    for x in out:
        seen.update(tree(x["pid"]))
    me = os.getpid()
    for p, (pp, _, _) in rows.items():   # 그 밖에 plop 이 바로 띄운 것(대화 답·판정 같은 AI 호출 등). 도우미는 뺌
        name = _ps["comm"].get(p, "")
        if pp == me and p not in seen and name not in _HELPERS and not name.startswith("("):   # "(이름)" = 이미 끝난 것
            out.append(dict({"id": "pid:%d" % p, "kind": "plop", "pid": p, "title": name, "job": None, "started": None}, **(res(p) or {})))
    return out


_HELPERS = {"caffeinate", "dns-sd", "sh", "bash", "zsh", "ps", "lsof", "git", "osascript"}


def mine_pids():
    got = set()
    for p in procs():
        got.update(tree(p["pid"]))
    return got


def kill(d):
    srv = _S["srv"]
    pid_id = d.get("id")
    if isinstance(pid_id, str) and pid_id.startswith("job:") and pid_id[4:].isdigit():
        if not srv.WORKER.cancel(int(pid_id[4:])):
            raise workwhere.Err(409, "지금은 그 일을 그만둘 수 없어요.")
        return {"ok": True, "id": pid_id, "how": "cancel"}
    if isinstance(pid_id, str) and pid_id.startswith("term:"):
        t = get(pid_id[5:])
        t.close()
        return {"ok": True, "id": pid_id, "how": "close"}
    for p in procs():
        if pid_id is not None and p["id"] == pid_id:
            d = dict(d, pid=p["pid"])
    try:
        pid = int(d.get("pid"))
    except (TypeError, ValueError):
        raise workwhere.Err(400, "id 나 pid 가 필요해요.")
    if pid <= 1 or pid == os.getpid():
        raise workwhere.Err(400, "그 프로세스는 끌 수 없어요.")
    for p in procs():
        if p["kind"] == "job" and pid in tree(p["pid"]) and pid == p["pid"]:
            return kill({"id": p["id"]})
    if pid not in mine_pids() and not workwhere.super_on():
        raise workwhere.Err(403, "plop 이 띄운 것만 끌 수 있어요. 다른 프로세스는 Super 단계에서만요.")
    try:
        os.kill(pid, signal.SIGTERM)
    except ProcessLookupError:
        raise workwhere.Err(404, "그 프로세스가 이미 없어요.")
    except PermissionError:
        raise workwhere.Err(403, "그 프로세스를 끌 권한이 없어요.")
    _ps["at"] = 0
    return {"ok": True, "pid": pid, "how": "term"}


def disk():
    try:
        du = shutil.disk_usage(os.path.expanduser("~"))
        return {"free_gb": round(du.free / 1e9, 1), "total_gb": round(du.total / 1e9, 1)}
    except OSError:
        return None


# ------------------------------------------------------------ 프로필 (512)
def profile_cmd(cwd, where=""):
    try:
        import siteopts
        rules = siteopts.rules_for_dir(cwd, where)
        if rules.get("term"):
            return str(rules["term"])
        return siteopts.guess(cwd).get("term") or ""
    except Exception as _oops_e:
        oops.note(_oops_e)
        return ""


# ------------------------------------------------------------ 붙이기
def install(srv):
    Bad = srv.Bad
    _S["srv"] = srv
    workwhere.STORE["s"] = srv.STORE
    _load_old()
    sweep()

    def wrap(fn):
        def f(h, qs, *a):
            try:
                return fn(h, qs, *a)
            except workwhere.Err as e:
                raise Bad(e.code, e.msg)
        return f

    def q1(qs, k, dflt=None):
        v = (qs.get(k) or [None])[0]
        return dflt if v is None else v

    def r_new(h, qs):
        d = h.body() or {}
        cols, rows = _size(d)
        where = str(d.get("where") or "")
        run = d.get("run") if isinstance(d.get("run"), str) else ""
        if d.get("profile") is True:
            cwd = workwhere.resolve(where)
            pc = profile_cmd(cwd, where)
            run = "\n".join(x for x in (pc, run) if x)
        t = open_term(where, cols, rows, run=run[:2000], title=str(d.get("title") or "")[:60])
        return {"id": t.id, "cwd": t.cwd, "title": t.title, "where": t.where}

    def r_list(h, qs):
        return {"terms": listing()}

    def r_read(h, qs, tid):
        t = get(tid)
        try:
            since, wait = int(q1(qs, "since", 0)), float(q1(qs, "wait", 25))
        except ValueError:
            raise Bad(400, "since·wait 는 숫자예요.")
        if since < 0:
            since = max(t.base, t.total + since)
        t.wait_new(since, wait)
        data, nxt = t.read_from(since)
        return {"data": data, "next": nxt, "alive": t.alive, "exit": t.exit, "base": t.base}

    def r_input(h, qs, tid):
        d = h.body()
        if not isinstance(d.get("data"), str):
            raise Bad(400, "data 는 글이에요.")
        get(tid).write(d["data"])
        return {"ok": True}

    def r_resize(h, qs, tid):
        c, r = _size(h.body())
        get(tid).resize(c, r)
        return {"ok": True}

    def r_close(h, qs, tid):
        t = get(tid)
        t.close()
        return {"ok": True, "alive": t.alive}

    def r_rename(h, qs, tid):
        d = h.body()
        title = " ".join(str(d.get("title") or "").split())[:60]
        if not title:
            raise Bad(400, "title 이 비어 있어요.")
        t = get(tid)
        t.title = title
        t.save()
        return t.view()

    def r_ws(h, qs, tid):
        t = get(tid)
        host = (h.headers.get("Host") or "").lower()
        origin = h.headers.get("Origin")
        from urllib.parse import urlparse
        if origin and urlparse(origin).netloc.lower() != host:
            raise Bad(403, "다른 사이트에서 연 연결은 받지 않아요.")
        if (h.headers.get("Upgrade") or "").lower() != "websocket":
            raise Bad(400, "웹소켓으로 붙어 주세요. 아니면 GET /term/<id>?since= 를 써요.")
        import wsock
        h.connection.settimeout(None)   # 서버의 쉬는 연결 시간제한(75초)이 가만히 둔 터미널을 끊지 않게
        ws = wsock.WS.accept(h.connection, {k.lower(): v for k, v in h.headers.items()})
        h.close_connection = True
        try:
            pos = int(q1(qs, "since", 0))
        except ValueError:
            pos = 0
        stop = threading.Event()

        def rx():
            try:
                while not stop.is_set():
                    m = ws.recv()
                    if isinstance(m, bytes):
                        m = m.decode("utf-8", "replace")
                    try:
                        j = json.loads(m) if m.startswith("{") else None
                    except ValueError:
                        j = None
                    if isinstance(j, dict) and j.get("type") == "resize":
                        c, r = _size(j)
                        t.resize(c, r)
                    elif isinstance(j, dict) and j.get("type") == "input":
                        t.write(str(j.get("data") or ""))
                    elif isinstance(j, dict) and j.get("type") == "close":
                        break
                    elif j is None:
                        t.write(m)
            except Exception:
                pass
            stop.set()
            with t.cond:
                t.cond.notify_all()

        threading.Thread(target=rx, daemon=True, name="term-ws-" + tid).start()
        try:
            while not stop.is_set():
                t.wait_new(pos, 20)
                if stop.is_set():
                    break
                data, nxt = t.read_from(pos)
                if data:
                    ws.send(json.dumps({"type": "data", "data": data, "next": nxt}, ensure_ascii=False))
                    pos = nxt
                    continue
                if not t.alive:
                    ws.send(json.dumps({"type": "exit", "exit": t.exit}))
                    break
                ws.send(b"", opcode=9)   # ping
        except Exception:
            pass
        stop.set()
        ws.close()
        return None

    def r_job(h, qs, jid):
        try:
            return job_out(int(jid), int(q1(qs, "since", 0)), float(q1(qs, "wait", 25)))
        except ValueError:
            raise Bad(400, "since·wait 는 숫자예요.")

    def r_procs(h, qs):
        return {"procs": procs(), "disk": disk()}

    def r_kill(h, qs):
        return kill(h.body() or {})

    def r_ai(h, qs, tid):
        d = h.body()
        t = get(tid)
        t.ai = d.get("state") if d.get("state") in ("done", "waiting", "") else ""
        t.last = time.time()
        t.save()
        return {"ok": True}

    srv.ROUTES += [(r"/term", "POST", wrap(r_new)), (r"/term", "GET", wrap(r_list)),
                   (r"/term/job/(\d+)", "GET", wrap(r_job)),
                   (r"/term/(t[0-9a-f]{8})", "GET", wrap(r_read)), (r"/term/(t[0-9a-f]{8})", "POST", wrap(r_rename)),
                   (r"/term/(t[0-9a-f]{8})/ws", "GET", wrap(r_ws)),
                   (r"/term/(t[0-9a-f]{8})/input", "POST", wrap(r_input)), (r"/term/(t[0-9a-f]{8})/resize", "POST", wrap(r_resize)),
                   (r"/term/(t[0-9a-f]{8})/close", "POST", wrap(r_close)),
                   (r"/procs", "GET", wrap(r_procs)), (r"/procs/kill", "POST", wrap(r_kill)),
                   (r"/internal/term/(t[0-9a-f]{8})/ai", "POST", wrap(r_ai))]

    # 하는 중인 일에 res 한 줄
    def _state(out):
        if not isinstance(out, dict):
            return None
        try:
            runs = {jid: pid for jid, pid, _ in _job_runs()}
            for j in out.get("jobs") or []:
                if isinstance(j, dict) and j.get("status") == "running" and j.get("id") in runs:
                    r = res(runs[j["id"]])
                    if r:
                        j["res"] = r
        except Exception as _oops_e:
            oops.note(_oops_e)
        return None
    try:
        import hooks
        hooks.post(srv.STORE, "state", _state, by="term")
    except Exception as _oops_e:
        oops.note(_oops_e)

    def loop():
        while True:
            time.sleep(3600)
            try:
                sweep()
            except Exception as _oops_e:
                oops.note(_oops_e)
    threading.Thread(target=loop, daemon=True, name="term-sweep").start()
    return True
