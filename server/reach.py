# -*- coding: utf-8 -*-
"""b3c-1211 원격(SSH)·여러 Mac·로그인 상태 (대조 163·164·165·166·878·1000·949). 바깥에서 부르는 꾸러미(152·153)는 clients/plop.py·plop.mjs.

163-166 프로젝트마다 SSH 대상. 기본 꺼짐, 화면에서는 '자세히 보기'에만.
  값은 프로젝트 규칙(siteopts project_rules.json)에 칸을 더해 둔다: ssh(별칭 또는 user@host) · ssh_dir · remote(켬) · remote_hide
  - ~/.ssh/config 의 Host 이름(별칭)을 먼저 권한다. 그 파일의 Host 줄만 읽고 키 파일은 열지 않는다.
  - remote 가 켜진 프로젝트의 일은 AI 실행을 `ssh -t <대상> 'cd <폴더> && <명령>'` 으로 감싼다.
    실행 파일은 원격의 PATH 에서 찾는다(이름만 건넴). 이 Mac 의 환경 변수·키는 원격으로 가지 않는다.
  - 포트 잇기: ssh -N -L <이 Mac 포트>:localhost:<원격 포트>. 이 plop 이 띄운 것만 끈다.
878·1000 GET /macs → 이 Mac + peers.py 로 붙은 Mac 한 목록 + 일을 맡길 Mac(peers.pick("auto"): 이 Mac 이 바쁘면 쉬는 Mac).
949 GET /logins → gh·Claude·Codex·Gemini·구글 연결(캘린더·메일·드라이브) 상태. 5분 묶음, ?fresh=1 이면 지금.

API
  GET  /remote/<이름>                     → {project, ssh, dir, on, hide, aliases, alias_known, forwards: [{port, remote_port, alive}]}
  POST /remote/<이름> {ssh?, dir?, on?, hide?} → 같은 꼴 (켤 때 ssh 가 있어야 함)
  POST /remote/<이름>/forward {port, remote_port?, on} → 같은 꼴
  GET  /macs                              → {macs: [{id, name, me, online, idle, running, queued?, via?}], pick, how, note?}
  GET  /logins                            → {items: [{id, name, state: ready|login|install|none|paused|unknown, say, user?, via?}], at}
끄기: config "reach": {"off": true}.
"""
import os
import re
import shlex
import subprocess
import threading
import time

try:
    import oops
except Exception:
    class oops:   # noqa: N801
        @staticmethod
        def note(e):
            pass

SRV = None
HOST_RE = re.compile(r"^[A-Za-z0-9_][A-Za-z0-9._@:-]{0,120}$")
FWD = {}          # (프로젝트, 포트) → {"p": Popen, "remote_port"}
_lock = threading.Lock()
_logins = {"at": 0, "v": None}


def ssh_bin():
    return os.environ.get("HUB_SSH") or "ssh"


def ssh_hosts(path=None):
    """~/.ssh/config 의 Host 별칭들(* ? ! 가 든 것은 뺌). Host 줄만 읽는다."""
    p = path or os.path.join(os.path.expanduser("~"), ".ssh", "config")
    out = []
    try:
        with open(p, encoding="utf-8", errors="replace") as f:
            for line in f:
                m = re.match(r"^\s*Host\s+(.+)$", line, re.I)
                if not m:
                    continue
                for h in m.group(1).split():
                    if not re.search(r"[*?!]", h) and HOST_RE.match(h) and h not in out:
                        out.append(h)
    except OSError:
        pass
    return out


# ------------------------------------------------------------ 규칙 칸
def _clean(orig):
    def clean(d, strict=True):
        out = orig(d, strict)
        if not isinstance(d, dict):
            return out
        if "ssh" in d:
            v = str(d["ssh"] or "").strip()
            if v and not HOST_RE.match(v):
                if strict:
                    raise ValueError("ssh 는 ~/.ssh/config 의 별칭이나 user@host 예요(빈칸·- 로 시작 안 됨).")
                v = ""
            out["ssh"] = v
        if "ssh_dir" in d:
            v = str(d["ssh_dir"] or "").strip()
            if v and (not re.match(r"^(~|/)", v) or re.search(r"[\n\r'\"`$;|&<>]", v)):
                if strict:
                    raise ValueError("ssh_dir 는 원격의 / 나 ~ 로 시작하는 폴더예요(따옴표·$·; 는 안 됨).")
                v = ""
            out["ssh_dir"] = v[:300]
        for k in ("remote", "remote_hide"):
            if k in d:
                if not isinstance(d[k], bool):
                    if strict:
                        raise ValueError("%s 는 true 나 false 예요." % k)
                else:
                    out[k] = d[k]
        return out
    return clean


def rules_of(name):
    import siteopts
    return dict(siteopts.all_rules().get(name) or {})


def view(name):
    r = rules_of(name)
    al = ssh_hosts()
    fw = []
    with _lock:
        for (pn, port), x in list(FWD.items()):
            if pn == name:
                fw.append({"port": port, "remote_port": x["remote_port"], "alive": x["p"].poll() is None})
    return {"project": name, "ssh": r.get("ssh") or "", "dir": r.get("ssh_dir") or "", "on": bool(r.get("remote")),
            "hide": bool(r.get("remote_hide")), "aliases": al, "alias_known": (r.get("ssh") or "") in al, "forwards": fw}


def save(name, d):
    import siteopts
    patch = {}
    for src, dst in (("ssh", "ssh"), ("dir", "ssh_dir"), ("on", "remote"), ("hide", "remote_hide")):
        if src in d:
            patch[dst] = d[src]
    cur = rules_of(name)
    if patch.get("remote") is True and not (patch.get("ssh", cur.get("ssh"))):
        raise ValueError("켜려면 ssh 대상(별칭이나 user@host)이 있어야 해요.")
    siteopts.save_rules(name, patch)
    return view(name)


# ------------------------------------------------------------ AI 실행 감싸기
def wrap_cmd(cmd, host, rdir=""):
    """[bin, 인자…] → ssh -t host 'cd 폴더 && 이름 인자…'. 실행 파일은 원격 PATH 에서 찾게 이름만."""
    parts = [os.path.basename(cmd[0])] + list(cmd[1:])
    line = " ".join(shlex.quote(str(x)) for x in parts)
    if rdir:
        cd = ("cd ~/" + shlex.quote(rdir[2:])) if rdir.startswith("~/") else ("cd ~" if rdir == "~" else "cd " + shlex.quote(rdir))
        line = cd + " && " + line
    return [ssh_bin(), "-t", "-o", "BatchMode=yes", "-o", "ConnectTimeout=15", host, line]


def remote_for_job(jid):
    st = SRV.STORE
    j = st.job(int(jid)) or {}
    name = j.get("topic")
    if not name:
        import dispatch
        tid = dispatch.thread_of(st, "job", int(jid))
        if not tid and j.get("parent"):
            tid = dispatch.thread_of(st, "job", j["parent"])
        if tid:
            r = st.q("SELECT project FROM threads WHERE id=?", (int(tid),))
            name = r[0]["project"] if r else None
    if not name:
        return None
    r = rules_of(name)
    if r.get("remote") and r.get("ssh"):
        return {"project": name, "host": r["ssh"], "dir": r.get("ssh_dir") or ""}
    return None


def _cli_init(nxt, self, engine, req, cmd, *a, **k):
    out = nxt(self, engine, req, cmd, *a, **k)   # 다른 감싸기(aiops 인자 덧붙이기 등)가 다 끝난 명령을 감싼다
    try:
        jid = getattr(req, "job_id", None)
        t = remote_for_job(jid) if jid else None
        if t and self.cmd:
            self.cmd = wrap_cmd(list(self.cmd), t["host"], t["dir"])
    except Exception as e:
        oops.note(e)
    return out


# ------------------------------------------------------------ 포트 잇기
def forward(name, d):
    r = rules_of(name)
    try:
        port = int(d.get("port"))
        rport = int(d.get("remote_port") or port)
    except (TypeError, ValueError):
        raise ValueError("port·remote_port 는 숫자예요.")
    if not (1024 <= port <= 65535 and 1 <= rport <= 65535):
        raise ValueError("port 는 1024~65535, remote_port 는 1~65535 예요.")
    key = (name, port)
    if d.get("on") is False:
        with _lock:
            x = FWD.pop(key, None)
        if x and x["p"].poll() is None:
            x["p"].terminate()
            try:
                x["p"].wait(5)
            except subprocess.TimeoutExpired:
                x["p"].kill()
        return view(name)
    if d.get("on") is not True:
        raise ValueError("on 은 true 나 false 예요.")
    if not r.get("ssh"):
        raise ValueError("이 프로젝트에 ssh 대상이 없어요.")
    with _lock:
        old = FWD.get(key)
        if old and old["p"].poll() is None:
            raise LookupError("그 포트는 이미 잇는 중이에요.")
    p = subprocess.Popen([ssh_bin(), "-N", "-o", "BatchMode=yes", "-o", "ExitOnForwardFailure=yes", "-o", "ConnectTimeout=15",
                          "-L", "%d:localhost:%d" % (port, rport), r["ssh"]],
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, start_new_session=True)
    time.sleep(float(os.environ.get("HUB_SSH_SETTLE") or 1.0))
    if p.poll() is not None:
        err = (p.stderr.read() or b"").decode("utf-8", "replace").strip().splitlines()
        raise RuntimeError("ssh 가 바로 끝났어요: %s" % ((err or ["?"])[-1][:160]))
    with _lock:
        FWD[key] = {"p": p, "remote_port": rport}
    return view(name)


def stop_all():
    with _lock:
        xs = list(FWD.values())
        FWD.clear()
    for x in xs:
        if x["p"].poll() is None:
            x["p"].terminate()


# ------------------------------------------------------------ 여러 Mac
def macs():
    """이 Mac + peers.py 로 붙은 Mac(709·702). 고르기는 POST /capture {mac: "auto"} 와 같은 peers.pick 을 쓴다."""
    st = SRV.STORE
    run = st.q("SELECT COUNT(*) AS n FROM jobs WHERE status='running'")[0]["n"]
    que = st.q("SELECT COUNT(*) AS n FROM jobs WHERE status IN ('queued','planning')")[0]["n"]
    others, pick = [], None
    try:
        import peers
        lst = peers.listing()
        name = lst.get("me") or ""
        for p in lst.get("peers") or []:
            others.append({"id": p["name"], "name": p["name"], "me": False, "online": bool(p.get("online")),
                           "running": int(p.get("running") or 0), "idle": bool(p.get("online")) and not p.get("running"),
                           "via": p.get("via") or "", **({"error": p["error"]} if p.get("error") else {})})
        pick = peers.pick("auto", SRV.WORKER)
    except Exception as e:
        oops.note(e)
        import socket
        name = socket.gethostname().split(".")[0]
    me = {"id": name, "name": name, "me": True, "online": True, "running": run, "queued": que, "idle": run == 0}
    out = {"macs": [me] + others, "pick": pick or name, "how": "POST /capture {\"mac\": 이름|\"auto\"|\"here\"}"}
    if not others:
        out["note"] = "붙은 Mac 이 아직 없어요. 다른 Mac 의 연결 화면 QR 글로 POST /peers {qr} 하면 여기에 함께 보이고, auto 는 쉬는 Mac 을 골라요."
    return out


# ------------------------------------------------------------ 로그인 상태
def logins(fresh=False):
    with _lock:
        if not fresh and _logins["v"] and time.time() - _logins["at"] < 300:
            return _logins["v"]
    items = []
    try:
        import gitpr
        g = gitpr.gh_state(fresh=True)
        items.append({"id": "gh", "name": "GitHub(gh)", "state": g.get("state") or "unknown", "user": g.get("user") or "",
                      "say": {"ready": "로그인돼 있어요.", "login": "gh auth login 이 필요해요.", "install": "gh 가 없어요."}.get(g.get("state"), "")})
    except Exception as e:
        oops.note(e)
    import detect
    for id_ in [k for k in detect.NAMES if k != "local"]:
        try:
            d = detect.check(id_)
            items.append({"id": id_, "name": d.get("name") or id_, "state": d.get("state") or "unknown", "say": d.get("say") or "",
                          "via": d.get("via") or ""})
        except Exception as e:
            oops.note(e)
    try:
        import connectors
        for x in connectors.status().get("items") or []:
            st = {"on": "ready", "off": "login"}.get(x.get("state"), x.get("state") or "unknown")
            items.append({"id": "google_" + x["kind"], "name": x.get("label") or x["kind"], "state": st,
                          "say": "" if st == "ready" else (x.get("how") or ""), "via": ", ".join(x.get("via") or [])})
    except Exception as e:
        oops.note(e)
    v = {"items": items, "at": time.strftime("%Y-%m-%dT%H:%M:%S")}
    with _lock:
        _logins.update(at=time.time(), v=v)
    return v


# ------------------------------------------------------------ 붙이기
def install(srv):
    global SRV
    SRV = srv
    try:
        import config
        if (config.section("reach") or {}).get("off"):
            return
    except Exception:
        pass
    Bad = srv.Bad
    import hooks
    import siteopts
    from engines import cli as ecli
    siteopts._clean = _clean(siteopts._clean)
    hooks.around(ecli.CliRun, "__init__", _cli_init, by="reach")
    import atexit
    atexit.register(stop_all)
    from urllib.parse import unquote

    def r_remote(h, qs, p):
        name = unquote(p)
        if h.command == "GET":
            return view(name)
        try:
            return save(name, h.body())
        except ValueError as e:
            raise Bad(400, str(e))

    def r_fwd(h, qs, p):
        try:
            return forward(unquote(p), h.body())
        except ValueError as e:
            raise Bad(400, str(e))
        except LookupError as e:
            raise Bad(409, str(e))
        except RuntimeError as e:
            raise Bad(502, str(e))

    def r_macs(h, qs):
        return macs()

    def r_logins(h, qs):
        return logins(fresh=(qs.get("fresh") or ["0"])[0] == "1")

    srv.ROUTES[0:0] = [(r"/remote/([^/]+)", "GET", r_remote), (r"/remote/([^/]+)", "POST", r_remote),
                       (r"/remote/([^/]+)/forward", "POST", r_fwd), (r"/macs", "GET", r_macs), (r"/logins", "GET", r_logins)]
