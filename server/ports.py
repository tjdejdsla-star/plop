# -*- coding: utf-8 -*-
"""ports-1211 포트·서비스·프로젝트 스크립트 (대조 556·557·551·558·555).

556 일·터미널마다 빈 포트 하나를 정해 환경 변수 PORT·PLOP_PORT 로 준다(일 지시문에 한 줄). plop 이 띄운 것이 듣는 포트는
    GET /ports 맨 앞과 state.ports(조작판에 저절로)에 보인다.
558 GET /ports → {ports: [{port, pid, proc, url, mine, job?, term?, shared?}]}  (lsof, 3초 기억, plop 것 먼저)
    POST /ports/kill {port} → plop 이 띄운 것만(아니면 Super)
557·551 POST /ports/share {port, minutes(기본 120)} → {path: "/p/<토큰>/", until}. plop 주소 아래로 그 포트를 거쳐 본다
    (로그인·키 확인은 plop 그대로라 아무나 못 봄). 보기만(GET·HEAD). 시간이 지나면 닫힘. POST /ports/share {port, off:true} 로 닫기.
555 GET /project/P/scripts → {scripts: [{name, cmd, from}]}  package.json scripts·Makefile 대상·plop.json scripts·시험 도구
    POST /project/P/scripts/run {name} → 그 프로젝트 폴더에서 터미널을 열어 실행 {term}
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import http.client, json, os, re, secrets, signal, socket, subprocess, threading, time
_LSOF = "/usr/sbin/lsof" if os.path.exists("/usr/sbin/lsof") else "lsof"   # lsof-1211: plop 은 launchd 로 떠서 PATH 에 /usr/sbin 이 없음
from urllib.parse import unquote

import config
import macproc
import safefile
import workwhere
import hooks

_lock = threading.Lock()
_ls = {"at": 0.0, "rows": []}
_near = {"at": 0.0, "rows": []}
SHARES = {}   # token → {port, until}
LOADED = {"on": False}
HOP = {"connection", "keep-alive", "transfer-encoding", "te", "trailer", "upgrade", "proxy-authorization", "proxy-authenticate", "content-length",
       "content-encoding"}


# ------------------------------------------------------------ 빈 포트 (556)
def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p = s.getsockname()[1]
    s.close()
    return p


def _book():
    return os.path.join(config.DATA, "ports.json")


def port_for(key):
    """key(job:N·term:ID) 마다 한 번 정한 포트(다시 켜도 같은 일은 같은 포트)."""
    with _lock:
        d = safefile.read_json(_book(), {}) or {}
        if key in d:
            return int(d[key])
        p = free_port()
        d[key] = p
        if len(d) > 300:
            for k in list(d)[:len(d) - 300]:
                d.pop(k, None)
        safefile.write_json(_book(), d, indent=1)
        return p


def env_for(req):
    """engines/cli.py 가 일 AI 를 띄울 때 부른다."""
    if not LOADED["on"]:
        return None
    jid = getattr(req, "job_id", None)
    if not jid:
        return None
    p = port_for("job:%d" % int(jid))
    sd = os.path.join(config.DATA, "sim")   # b6-1211(1010) tools/simshot.sh 가 이 일이 켠 기기를 적는 곳
    os.makedirs(sd, exist_ok=True)
    return {"PORT": str(p), "PLOP_PORT": str(p), "PLOP_JOB": str(int(jid)), "PLOP_SIM_LOG": os.path.join(sd, "%d.txt" % int(jid))}


def _term_env(tid, cwd):
    p = port_for("term:" + tid)
    return {"PORT": str(p), "PLOP_PORT": str(p)}


# ------------------------------------------------------------ 듣는 포트 (558)
def listening(fresh=False):
    if not fresh and time.time() - _ls["at"] < 3:
        return list(_ls["rows"])
    rows = {}
    with oops.quiet(OSError, ValueError, subprocess.SubprocessError):
        out = subprocess.run([_LSOF, "-nP", "-iTCP", "-sTCP:LISTEN", "-F", "pcn"], capture_output=True, text=True, timeout=8,
                             stdin=subprocess.DEVNULL).stdout
        pid, cmd = None, ""
        for line in out.splitlines():
            if line.startswith("p"):
                pid = int(line[1:])
            elif line.startswith("c"):
                cmd = line[1:]
            elif line.startswith("n") and pid:
                m = re.search(r":(\d+)$", line)
                if m:
                    port = int(m.group(1))
                    rows.setdefault(port, {"port": port, "pid": pid, "proc": cmd, "url": "http://localhost:%d" % port})
    out = sorted(rows.values(), key=lambda r: r["port"])
    _ls.update(at=time.time(), rows=out)
    return list(out)


def near():
    """plop 이 띄운 것이 듣고 있는 포트. 화면 상태를 만들 때마다 부르므로 lsof·ps 를 띄우지 않고, 띄운 것만 바로 들여다본다 (macproc)."""
    import term
    if time.time() - _near["at"] >= 3:
        me, seen, rows = os.getpid(), set(), {}
        owners = term.roots(lambda pid: bool(pid) and macproc.parent(pid) is not None)
        top = {x["pid"] for x in owners}
        owners += [{"kind": "plop", "pid": x} for x in macproc.children(me) if x not in top and not term.helper(macproc.name(x))]
        for o in owners:
            for pid in [o["pid"]] + macproc.below(o["pid"]):
                if pid == me or pid in seen:
                    continue
                seen.add(pid)
                for port, _, how in macproc.tcp(pid):
                    if how == macproc.LISTEN:
                        rows.setdefault(port, _owned({"port": port, "pid": pid, "proc": macproc.name(pid), "url": "http://localhost:%d" % port}, o))
        _near.update(at=time.time(), rows=[rows[p] for p in sorted(rows)])
    return [_shared(dict(r)) for r in _near["rows"]]


def _owned(r, o):
    """누구 것인지: 일 번호나 터미널."""
    if o.get("job"):
        r["job"] = o["job"]
    if o["kind"] == "term":
        r["term"] = o["id"][5:]
    return r


def _shared(r):
    """다른 기기에서 보게 열어 둔 포트면 그 주소를."""
    for k, v in list(SHARES.items()):
        if v["port"] == r["port"] and v["until"] > time.time():
            r["shared"] = {"path": "/p/%s/" % k, "until": int(v["until"])}
    return r


def ports():
    import term
    owner = {}
    with oops.quiet():
        for p in term.procs():
            for x in term.tree(p["pid"]):
                owner.setdefault(x, p)
    me = os.getpid()
    out = []
    for r in listening():
        r = dict(r)
        o = owner.get(r["pid"])
        r["mine"] = bool(o) and r["pid"] != me
        if r["pid"] == me:
            r["plop"] = True
        out.append(_shared(_owned(r, o) if o else r))
    out.sort(key=lambda r: (not r["mine"], r["port"]))
    return out


def kill_port(port):
    try:
        port = int(port)
    except (TypeError, ValueError):
        raise workwhere.Err(400, "port 는 숫자예요.")
    hit = [r for r in ports() if r["port"] == port]
    if not hit:
        raise workwhere.Err(404, "그 포트를 듣는 것이 없어요.")
    r = hit[0]
    if r.get("plop"):
        raise workwhere.Err(400, "plop 자신은 여기서 끌 수 없어요.")
    if not r["mine"] and not workwhere.super_on():
        raise workwhere.Err(403, "plop 이 띄운 것만 끌 수 있어요. 다른 것은 Super 단계에서만요.")
    try:
        os.kill(r["pid"], signal.SIGTERM)
    except ProcessLookupError:
        pass
    except PermissionError:
        raise workwhere.Err(403, "그 프로세스를 끌 권한이 없어요.")
    _ls["at"] = _near["at"] = 0
    return {"ok": True, "port": port, "pid": r["pid"]}


# ------------------------------------------------------------ 거쳐 보기 (557·551)
def share(d):
    try:
        port = int(d.get("port"))
    except (TypeError, ValueError):
        raise workwhere.Err(400, "port 는 숫자예요.")
    if not (1 <= port <= 65535):
        raise workwhere.Err(400, "port 는 1~65535 예요.")
    if d.get("off") is True:
        n = 0
        for k in [k for k, v in SHARES.items() if v["port"] == port]:
            SHARES.pop(k, None)
            n += 1
        return {"ok": True, "closed": n}
    try:
        mins = max(1, min(24 * 60, int(d.get("minutes") or 120)))
    except (TypeError, ValueError):
        raise workwhere.Err(400, "minutes 는 숫자예요.")
    if not any(r["port"] == port for r in listening(fresh=True)):
        raise workwhere.Err(404, "그 포트를 듣는 것이 없어요.")
    me_port = int(os.environ.get("PLOP_SERVER_PORT") or 8787)
    if port == me_port:
        raise workwhere.Err(400, "plop 자신의 포트는 거칠 필요가 없어요.")
    for k, v in list(SHARES.items()):
        if v["port"] == port:
            SHARES.pop(k, None)
    tok = secrets.token_urlsafe(18)
    SHARES[tok] = {"port": port, "until": time.time() + mins * 60}
    return {"ok": True, "port": port, "path": "/p/%s/" % tok, "until": int(SHARES[tok]["until"])}


def proxy(h, tok):
    v = SHARES.get(tok)
    if not v or v["until"] < time.time():
        SHARES.pop(tok, None)
        raise workwhere.Err(404, "닫혔거나 없는 거쳐 보기 주소예요.")
    raw = h.path.split("?", 1)
    rest = raw[0][len("/p/" + tok):] or "/"
    if not rest.startswith("/"):
        rest = "/" + rest
    target = rest + ("?" + raw[1] if len(raw) > 1 else "")
    hdrs = {k: val for k, val in h.headers.items() if k.lower() not in HOP and k.lower() not in ("host", "cookie", "origin", "referer",
                                                                                                 "cf-connecting-ip", "x-forwarded-for", "cf-ray", "accept-encoding")}
    hdrs["Host"] = "localhost:%d" % v["port"]
    try:
        c = http.client.HTTPConnection("127.0.0.1", v["port"], timeout=30)
        c.request(h.command if h.command in ("GET", "HEAD") else "GET", target, headers=hdrs)
        r = c.getresponse()
        body = r.read(50 << 20)
    except (OSError, http.client.HTTPException):
        raise workwhere.Err(502, "그 포트에 닿지 못했어요.")
    ctype = r.getheader("Content-Type") or ""
    base = "/p/%s" % tok
    if "text/html" in ctype:   # 맨 앞이 / 인 주소를 이 아래로
        txt = body.decode("utf-8", "replace")
        txt = re.sub(r'((?:src|href|action)=["\'])/(?!/|p/%s/)' % re.escape(tok), r"\1%s/" % base, txt)
        body = txt.encode("utf-8")
    h.send_response(r.status)
    for k, val in r.getheaders():
        kl = k.lower()
        if kl in HOP or kl == "set-cookie":
            continue
        if kl == "location" and val.startswith("/") and not val.startswith("//"):
            val = base + val
        h.send_header(k, val)
    # 거쳐 보는 화면은 plop 과 같은 주소에서 열린다. sandbox(allow-same-origin 없음)로 따로 떼어
    # 그 화면의 JS 가 plop 저장소를 읽거나 Origin 검사를 지나 plop 쓰기 주소를 부르지 못하게 한다(12-17 점검 높음 13).
    h.send_header("Content-Security-Policy", "sandbox allow-scripts allow-forms allow-popups allow-modals allow-downloads")
    h.send_header("Content-Length", str(len(body)))
    h.end_headers()
    if h.command != "HEAD":
        h.wfile.write(body)
    c.close()


# ------------------------------------------------------------ 스크립트 (555)
def scripts(d):
    out, names = [], set()

    def add(name, cmd, frm):
        n = name if name not in names else "%s:%s" % (frm, name)
        if n in names:
            return
        names.add(n)
        out.append({"name": n, "cmd": cmd, "from": frm})

    j = lambda n: os.path.join(d, n)
    runner = "pnpm" if os.path.exists(j("pnpm-lock.yaml")) else "yarn" if os.path.exists(j("yarn.lock")) else \
        "bun" if os.path.exists(j("bun.lockb")) or os.path.exists(j("bun.lock")) else "npm"
    with suppress(OSError, ValueError, AttributeError):
        pk = json.load(open(j("package.json"), encoding="utf-8"))
        for k in list((pk.get("scripts") or {}))[:30]:
            add(k, "%s run %s" % (runner, k), "package.json")
    with suppress(OSError, ValueError, AttributeError):
        pj = json.load(open(j("plop.json"), encoding="utf-8"))
        for k, v in list((pj.get("scripts") or {}).items())[:30]:
            if isinstance(v, str) and v.strip():
                add(str(k)[:40], v.strip()[:300], "plop.json")
    with suppress(OSError):
        mk = open(j("Makefile"), encoding="utf-8", errors="replace").read()
        for t in re.findall(r"^([A-Za-z0-9][A-Za-z0-9_.-]*)\s*:(?!=)", mk, re.M)[:30]:
            if t not in (".PHONY",):
                add(t, "make " + t, "Makefile")
    if os.path.exists(j("Package.swift")):
        add("swift build", "swift build", "Package.swift")
        add("swift test", "swift test", "Package.swift")
    if os.path.exists(j("Cargo.toml")):
        add("cargo test", "cargo test", "Cargo.toml")
    if os.path.exists(j("go.mod")):
        add("go test", "go test ./...", "go.mod")
    if os.path.isdir(j("tests")) and (os.path.exists(j("pyproject.toml")) or os.path.exists(j("requirements.txt")) or os.path.exists(j("pytest.ini"))):
        add("pytest", "python3 -m pytest", "tests")
    return out[:60]


# ------------------------------------------------------------ 붙이기
def install(srv):
    Bad = srv.Bad
    LOADED["on"] = True
    workwhere.STORE["s"] = srv.STORE
    with oops.quiet():
        import term
        term.ENV_MORE.append(_term_env)

    def wrap(fn):
        def f(h, qs, *a):
            try:
                return fn(h, qs, *a)
            except workwhere.Err as e:
                raise Bad(e.code, e.msg)
        return f

    def r_ports(h, qs):
        return {"ports": ports()}

    def r_kill(h, qs):
        return kill_port(h.body().get("port"))

    def r_share(h, qs):
        return share(h.body())

    def r_proxy(h, qs, tok, *rest):
        proxy(h, tok)
        return None

    def _pdir(p):
        d = workwhere.project_dir(unquote(p))
        if not d:
            raise Bad(404, "그 프로젝트의 폴더를 아직 몰라요. 프로젝트 규칙에 dir 를 적어 주세요.")
        return d

    def r_scripts(h, qs, p):
        d = _pdir(p)
        return {"dir": d, "scripts": scripts(d)}

    def r_run(h, qs, p):
        d = _pdir(p)
        name = str(h.body().get("name") or "")
        hit = [s for s in scripts(d) if s["name"] == name]
        if not hit:
            raise Bad(404, "그런 스크립트가 없어요.")
        import term
        t = term.open_term("project:" + unquote(p), run=hit[0]["cmd"], title=name[:60])
        return {"ok": True, "term": t.id, "cmd": hit[0]["cmd"]}

    srv.ROUTES += [(r"/ports", "GET", wrap(r_ports)), (r"/ports/kill", "POST", wrap(r_kill)), (r"/ports/share", "POST", wrap(r_share)),
                   (r"/p/([A-Za-z0-9_-]{20,40})(/.*)?", "GET", wrap(r_proxy)),
                   (r"/project/([^/]+)/scripts", "GET", wrap(r_scripts)), (r"/project/([^/]+)/scripts/run", "POST", wrap(r_run))]

    # 일 지시문에 한 줄
    def read_prompt(base, name):
        if name == "work.md":
            return base + ("\n\n[포트] 개발 서버를 띄울 땐 환경 변수 PORT(= PLOP_PORT, plop 이 이 일에 정해 준 빈 포트)를 쓴다. "
                           "다른 포트를 고르지 않는다. 띄운 서버는 plop 포트 목록에 저절로 보인다."
                           "\n[iOS 시뮬레이터] 앱을 띄워 볼 땐 %s boot → install → launch → shot 을 쓴다(Simulator 창은 열지 않음, "
                           "누르기는 하지 않음). 이 일이 켠 기기는 일이 끝나면 plop 이 끈다." % os.path.join(os.path.dirname(os.path.abspath(__file__)), "tools", "simshot.sh"))
        return None
    with oops.quiet():
        import worker as worker_mod
        hooks.post(worker_mod, "read_prompt", read_prompt, by="ports")

    # plop 이 띄운 것이 듣는 포트를 state.ports 에 (조작판에 저절로)
    def _state(out):
        if isinstance(out, dict) and (macproc.ok() or _ls["rows"]):
            with oops.quiet():
                rows = near() if macproc.ok() else [r for r in ports() if r["mine"]]
                out["ports"] = [{k: r[k] for k in ("port", "proc", "url", "job", "term", "shared") if k in r} for r in rows][:20]
        return None
    with oops.quiet():
        hooks.post(srv.STORE, "state", _state, by="ports")

    def loop():
        while True:
            time.sleep(15)
            with oops.quiet():
                if not macproc.ok():   # state 를 부를 때 lsof 를 기다리지 않게 뒤에서 가끔 새로
                    listening(fresh=True)
                now = time.time()
                for k in [k for k, v in SHARES.items() if v["until"] < now]:
                    SHARES.pop(k, None)
    threading.Thread(target=loop, daemon=True, name="ports").start()
    return True
