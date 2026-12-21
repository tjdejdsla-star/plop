# -*- coding: utf-8 -*-
"""proj2-1211 프로젝트에 폴더·저장소 묶기와 꾸미기·환경 (대조 2차 160·196·197·214·219·221·225).

값은 프로젝트 규칙 한 곳(siteopts project_rules.json)에 칸을 더해 둔다(새 저장 파일 없음):
  dir(첫 폴더, 원래 칸) · dirs(더 묶은 폴더들, 196) · env{이름: 값}(비밀 아닌 것만, 219) · keys[키 보관소 이름](219)
  · commit(커밋 첫 줄 틀 "{title}"·"{n}", 221) · icon(그림 파일 경로, 214) · color(214)

API
  GET  /project/P/folders                → {dir, dirs, all:[{path, git, name}]}
  POST /project/P/folders {add: 경로}      묶기(첫 폴더면 dir, 아니면 dirs)
                          {remove: 경로}   떼기
                          {clone: "https://github.com/a/b(.git)" | "git@…" | "a/b", into?: 부모 폴더} → 받아서 묶기(160)
                          {scan: 부모 폴더, add?: true}  → {found:[{path, name}]} 안의 git 저장소(깊이 2) 찾기, add 면 모두 묶기(197)
  GET  /project/P/icon                    → 그림(png·jpg·ico·svg). 규칙 icon 이 먼저, 없으면 묶은 폴더에서 찾음. 없으면 404
  POST /project/P/env/import {path}       → .env 를 읽어 비밀 아닌 값만 env 에 더함 → {added:[이름], secret:[이름], say}
                                             비밀로 보이는 값(KEY·TOKEN·SECRET·PASSWORD…)은 읽어 두지 않고 이름만 알려 줌(키 보관소에 넣게)
  GET  /projects/look                     → {items:{이름:{dir, dirs, icon:bool, color}}}  목록 화면이 한 번에 읽음
일에 건네기
  - 지시문(lineopt.job_note 가 부름): 이 프로젝트의 폴더들 · 이어 둔 키 이름 한 줄
  - 환경(engines 가 env_for 를 부름): env 값 그대로
  - 커밋 첫 줄(worksite.COMMIT_TITLE): 규칙 commit 틀, 없으면 프로젝트 기억 한 장의 "커밋:" 줄
225 첫 실행에서 고른 폴더로 프로젝트를 만들 때 그 폴더를 dir 로 묶는다(firstrun._link_projects).

auto3-1211 (대조 2차 390·379)
  GET  /project/P/tools  → {items:[{name, kind, say, state: on|off|auto}], mcp:[{name, state}], say}
  POST /project/P/tools {tools:[이름], tools_off:[이름], mcp:[이름]|null}  이 프로젝트 일에 늘 붙일·뺄 꾸러미 항목·내 MCP(null 이면 저절로)
       → kit.pick_items·mcp_servers 뒤에 이 프로젝트 규칙을 더한다(kit 이 꺼졌거나 예전 방식이면 MCP 는 못 거름)
  GET  /project/P/bot    → 프로젝트를 봇처럼 보는 한 장 {memory:{lines, head}, folders, tools, schedules, threads, say}
"""
from __future__ import annotations
import oops  # c1-1210
import os, re, subprocess
from urllib.parse import unquote

import config

HOME = os.path.expanduser("~")
SECRET_NAME = re.compile(r"(KEY|TOKEN|SECRET|PASS(WORD)?|PWD|CREDENTIAL|PRIVATE|AUTH|COOKIE|SESSION|DSN)", re.I)
ENV_NAME = re.compile(r"^[A-Za-z_][A-Za-z0-9_]{0,60}$")
ICON_EXT = {".png": "image/png", ".jpg": "image/jpeg", ".jpeg": "image/jpeg", ".ico": "image/x-icon", ".svg": "image/svg+xml"}
ICON_TRY = ("icon.png", "logo.png", "logo.svg", "icon.svg", "favicon.png", "favicon.ico", "public/favicon.png", "public/favicon.ico",
            "public/logo.png", "public/logo.svg", "static/favicon.png", "assets/icon.png", "assets/logo.png", "web/favicon.png",
            "app/favicon.ico", "src/app/favicon.ico", ".github/logo.png", "docs/logo.png")
COLORS = ("", "gray", "red", "orange", "yellow", "green", "teal", "blue", "indigo", "purple", "pink", "brown")
GIT_URL = re.compile(r"^(https://[\w.-]+/[\w.-]+/[\w.-]+?(\.git)?/?|git@[\w.-]+:[\w.-]+/[\w.-]+?(\.git)?|[\w.-]+/[\w.-]+)$")


def _rules(name):
    import siteopts
    return dict(siteopts.all_rules().get(name) or {})


def _save(name, d):
    import siteopts
    return siteopts.save_rules(name, d)


def _real(p):
    return os.path.realpath(os.path.expanduser(str(p or "").strip()))


def _ok_dir(p):
    import workwhere
    if not p or not os.path.isdir(p):
        raise ValueError("없는 폴더예요: %s" % p)
    if p in ("/", os.path.realpath(HOME)) or workwhere.blocked(p):
        raise ValueError("그 폴더는 묶을 수 없어요: %s" % p)
    return p


def folders(name):
    r = _rules(name)
    d = r.get("dir") or ""
    dirs = [x for x in r.get("dirs") or [] if x != d]
    allp = ([d] if d else []) + dirs
    return {"dir": d, "dirs": dirs, "all": [{"path": p, "name": os.path.basename(p), "git": os.path.isdir(os.path.join(p, ".git")),
                                            "here": os.path.isdir(p)} for p in allp]}


def all_dirs(name):
    return [x["path"] for x in folders(name)["all"] if x["here"]]


def add_folder(name, path):
    p = _ok_dir(_real(path))
    import workwhere
    if not workwhere.in_roots(p) and not workwhere.super_on():
        # 작성칸 한 줄로 ~/Library·숨은 폴더까지 작업 폴더가 되던 것(12-17 점검 중간). 집 안 보통 폴더는 그대로 묶는다
        # shortcut: 보통 폴더는 Super 없이 묶인다, 바깥 AI 말로 묶는 길을 따로 막게 되면 여기서 need_ok 로 바꾼다
        rel = os.path.relpath(p, os.path.realpath(HOME))
        mine = not rel.startswith("..")
        if (mine and (rel.split(os.sep)[0] == "Library" or any(x.startswith(".") for x in rel.split(os.sep)))) or \
                (not mine and p.split(os.sep)[1:2] in (["System"], ["Library"], ["etc"], ["usr"], ["bin"], ["sbin"], ["private"]) and
                 not p.startswith(("/private/tmp/", "/private/var/folders/"))):
            raise ValueError("그 폴더는 Super 단계에서만 묶을 수 있어요: %s" % p)
    r = _rules(name)
    if not r.get("dir") or not os.path.isdir(r["dir"]):
        _save(name, {"dir": p})
    elif p != r["dir"] and p not in (r.get("dirs") or []):
        _save(name, {"dirs": list(r.get("dirs") or []) + [p]})
    return folders(name)


def remove_folder(name, path):
    p = _real(path)
    r = _rules(name)
    dirs = [x for x in r.get("dirs") or [] if x != p]
    patch = {"dirs": dirs}
    if r.get("dir") == p:
        patch["dir"] = dirs[0] if dirs else ""
        patch["dirs"] = dirs[1:]
    _save(name, patch)
    return folders(name)


def scan(parent, depth=2, limit=40):
    base = _ok_dir(_real(parent))
    found = []
    skip = {"node_modules", ".venv", "venv", "build", "dist", "DerivedData", ".build", "Pods", "Library", ".Trash"}

    def walk(d, lv):
        if len(found) >= limit:
            return
        if os.path.isdir(os.path.join(d, ".git")):
            found.append({"path": d, "name": os.path.basename(d)})
            return
        if lv >= depth:
            return
        try:
            names = sorted(os.listdir(d))
        except OSError:
            return
        for n in names:
            if n.startswith(".") or n in skip:
                continue
            p = os.path.join(d, n)
            if os.path.isdir(p) and not os.path.islink(p):
                walk(p, lv + 1)
    walk(base, 0)
    return found


def clone(name, url, into=None):
    url = str(url or "").strip()
    if not GIT_URL.match(url) or url.startswith("-"):
        raise ValueError("Git 주소 모양이 아니에요(https://…, git@…, 사용자/저장소).")
    if re.match(r"^[\w.-]+/[\w.-]+$", url):
        url = "https://github.com/%s.git" % url
    parent = _ok_dir(_real(into or (config.get().get("projects") or {}).get("clone_root") or config.work_dir()))
    repo = re.sub(r"\.git/?$", "", url.rstrip("/").split("/")[-1].split(":")[-1]) or "repo"
    dest = os.path.join(parent, repo)
    if os.path.exists(dest):
        if os.path.isdir(os.path.join(dest, ".git")):
            return add_folder(name, dest), dest, "이미 받아 둔 폴더라 그대로 묶었어요."
        raise ValueError("같은 이름 폴더가 이미 있어요: %s" % dest)
    env = dict(os.environ, GIT_TERMINAL_PROMPT="0", GIT_SSH_COMMAND="ssh -o BatchMode=yes")
    try:
        p = subprocess.run(["git", "clone", "--", url, dest], capture_output=True, text=True, timeout=600, stdin=subprocess.DEVNULL, env=env)
    except subprocess.TimeoutExpired:
        raise ValueError("받는 데 10분이 넘어서 멈췄어요.")
    if p.returncode != 0:
        err = (p.stderr or "").strip().splitlines()[-1:] or [""]
        raise ValueError("받지 못했어요: %s" % err[0][:160])
    return add_folder(name, dest), dest, "받아서 묶었어요."


# ------------------------------------------------------------ 꾸미기 (214)
def icon_path(name):
    r = _rules(name)
    if r.get("icon") and os.path.isfile(r["icon"]) and os.path.splitext(r["icon"])[1].lower() in ICON_EXT:
        return r["icon"]
    for d in all_dirs(name):
        for rel in ICON_TRY:
            p = os.path.join(d, rel)
            if os.path.isfile(p) and os.path.getsize(p) < 2 * 1024 * 1024:
                return p
        try:   # Xcode 앱 아이콘
            import glob
            for p in sorted(glob.glob(os.path.join(d, "*", "Assets.xcassets", "AppIcon.appiconset", "*.png")) +
                            glob.glob(os.path.join(d, "*", "*", "Assets.xcassets", "AppIcon.appiconset", "*.png")), key=lambda x: -os.path.getsize(x))[:1]:
                if os.path.getsize(p) < 2 * 1024 * 1024:
                    return p
        except OSError:
            pass
    return None


def look(store):
    out = {}
    try:
        import siteopts
        for name, r in siteopts.all_rules().items():
            if not isinstance(r, dict):
                continue
            f = folders(name)
            if f["all"] or r.get("color") or r.get("icon"):
                out[name] = {"dir": f["dir"], "dirs": f["dirs"], "icon": bool(icon_path(name)), "color": r.get("color") or ""}
    except Exception as _oops_e:
        oops.note(_oops_e)
    return {"items": out}


# ------------------------------------------------------------ 환경 (219)
def import_env(name, path):
    p = _real(path)
    if not os.path.isfile(p) or os.path.getsize(p) > 64 * 1024:
        raise ValueError(".env 파일이 없거나 너무 커요.")
    if not any(os.path.realpath(p).startswith(d + os.sep) for d in all_dirs(name)):
        raise ValueError("이 프로젝트에 묶은 폴더 안의 .env 만 읽어요.")
    added, secret, env = [], [], dict(_rules(name).get("env") or {})
    with open(p, encoding="utf-8", errors="replace") as f:
        for raw in f:
            s = raw.strip()
            if not s or s.startswith("#") or "=" not in s:
                continue
            k, v = s.split("=", 1)
            k = k.replace("export ", "").strip()
            if not ENV_NAME.match(k):
                continue
            if SECRET_NAME.search(k):
                secret.append(k)
                continue
            v = v.strip().strip('"').strip("'")
            if len(v) > 300:
                continue
            env[k] = v
            added.append(k)
    _save(name, {"env": env})
    say = "값 %d개를 이 프로젝트 일에 넣어 둘게요." % len(added)
    if secret:
        say += " 비밀로 보이는 %d개(%s)는 읽지 않았어요. 키 보관소에 넣고 프로젝트에 이어 주세요." % (len(secret), ", ".join(secret[:5]))
    return {"added": added, "secret": secret, "say": say}


def _project_of_job(store, jid):
    try:
        r = store.q("SELECT t.project, t.cand FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=?", (int(jid),))
        if r and (r[0]["project"] or r[0]["cand"]):
            return r[0]["project"] or r[0]["cand"]
        r = store.q("SELECT topic FROM jobs WHERE id=?", (int(jid),))
        return (r[0]["topic"] or None) if r else None
    except Exception:
        return None


STORE = {"s": None}


def _selected(store, jid):
    import workfolders
    value = workfolders.for_job(store, store.job(jid))
    return value.get("path") if value else None


def env_for(req):
    """engines 가 AI 를 띄울 때 더할 환경: 그 일 프로젝트의 env(비밀 아닌 값)."""
    try:
        jid = int(getattr(req, "job_id", 0) or 0)
        st = STORE["s"]
        if not jid or st is None:
            return {}
        name = _project_of_job(st, jid)
        selected = _selected(st, jid)
        if selected and (not name or selected not in all_dirs(name)):
            return {}
        env = _rules(name).get("env") if name else None
        return {str(k): str(v) for k, v in (env or {}).items() if ENV_NAME.match(str(k)) and not SECRET_NAME.search(str(k))}
    except Exception:
        return {}


def job_note(store, jid):
    name = _project_of_job(store, jid)
    if not name:
        return ""
    r = _rules(name)
    dirs = all_dirs(name)
    selected = _selected(store, jid)
    if selected:
        if selected not in dirs:
            return ""
        dirs = []
    parts = []
    if len(dirs) > 1:
        parts.append("[이 프로젝트의 폴더들] " + " · ".join(dirs) + " (여러 저장소를 함께 쓰는 프로젝트다. 고칠 곳에 맞는 폴더를 고른다.)")
    elif dirs:
        parts.append("[이 프로젝트의 폴더] " + dirs[0])
    keys = [k for k in r.get("keys") or [] if isinstance(k, str)]
    if keys:
        parts.append("[이 프로젝트에 이어 둔 키] " + ", ".join(keys[:10]) + " (키 보관소에서 빌려 쓴다. 진짜 값은 묻지 않는다.)")
    if r.get("env"):
        parts.append("[이 프로젝트 환경 변수] " + ", ".join(sorted(r["env"])[:20]) + " 가 일 환경에 들어 있다.")
    return ("\n\n" + "\n".join(parts)) if parts else ""


# ------------------------------------------------------------ 커밋 첫 줄 (221)
def _memory_rule(name):
    try:
        import memsheet
        t = memsheet.project_text(name) or ""
    except Exception:
        return ""
    for ln in t.splitlines():
        m = re.match(r"^\s*[-*]?\s*커밋\s*(문구|메시지|규칙)?\s*[:：]\s*(.+)$", ln)
        if m:
            return m.group(2).strip()[:120]
    return ""


def commit_title(jid, title):
    """worksite._commit_site 가 부른다. 틀이 없으면 None(원래 'plop #N: 제목')."""
    st = STORE["s"]
    if st is None:
        return None
    name = _project_of_job(st, jid)
    if not name:
        return None
    tpl = str(_rules(name).get("commit") or "").strip() or _memory_rule(name)
    if not tpl:
        return None
    t = (title or "").strip()[:72] or "고친 것"
    if "{title}" in tpl or "{n}" in tpl:
        out = tpl.replace("{title}", t).replace("{n}", str(jid))
    else:   # "feat: 로 시작" 같은 말: 앞머리로만 쓴다
        m = re.match(r"^[\"'`]?([\w()!/-]{1,20}[:：])", tpl)
        out = (m.group(1).replace("：", ":") + " " + t) if m else None
    return out[:100] if out else None


# ------------------------------------------------------------ auto3-1211 390 이 프로젝트에서 쓸 도구·연결
def tools_list(name):
    import kit
    r = _rules(name)
    on, off = set(r.get("tools") or []), set(r.get("tools_off") or [])
    items = []
    for it in kit.items("kit"):
        n = it.get("name")
        if not n:
            continue
        items.append({"name": n, "kind": it.get("kind") or "kit", "say": str(it.get("say") or it.get("desc") or it.get("description") or "")[:80],
                      "state": "on" if n in on else ("off" if n in off else "auto")})
    mon = r.get("mcp")
    mcp = [{"name": n, "state": ("auto" if mon is None else ("on" if n in mon else "off"))} for n in sorted(kit.user_mcp())]
    n_on = sum(1 for x in items if x["state"] == "on") + sum(1 for x in mcp if x["state"] == "on")
    return {"items": items, "mcp": mcp, "say": ("이 프로젝트 일에 늘 붙이는 것 %d개" % n_on) if n_on else "일에 맞게 저절로 붙여요"}


def set_tools(name, d):
    r = _rules(name)
    for k in ("tools", "tools_off"):
        if k in d:
            v = d[k] if isinstance(d[k], list) else []
            r[k] = [str(x).strip()[:80] for x in v[:40] if str(x).strip()]
    if "mcp" in d:
        if d["mcp"] is None:
            r["mcp"] = None
        else:
            v = d["mcp"] if isinstance(d["mcp"], list) else []
            r["mcp"] = [str(x).strip()[:80] for x in v[:30] if str(x).strip()]
    both = set(r.get("tools") or []) & set(r.get("tools_off") or [])
    if both:
        raise ValueError("같은 항목을 붙이기와 빼기에 함께 둘 수 없어요: %s" % ", ".join(sorted(both)[:3]))
    _save(name, r)
    return tools_list(name)


def _pick_post(got, info=None, text="", c=None, *a, **k):
    name = (info or {}).get("topic") if isinstance(info, dict) else None
    if not name or not isinstance(got, list):
        return None
    r = _rules(name)
    on, off = r.get("tools") or [], set(r.get("tools_off") or [])
    if not on and not off:
        return None
    import kit
    allk = {it.get("name"): it for it in kit.items("kit")}
    out = [it for it in got if it.get("name") not in off]
    names = {it.get("name") for it in out}
    for n in on:
        if n in allk and n not in names:
            out.append(allk[n])
    return out


def _mcp_post(got, info=None, text="", c=None, user=None, *a, **k):
    name = (info or {}).get("topic") if isinstance(info, dict) else None
    if not name or not isinstance(got, dict):
        return None
    r = _rules(name)
    if r.get("mcp") is None:
        return None
    import kit
    cc = kit.conf()
    if cc.get("off") or kit.user_mode(cc):
        return None
    um = kit.user_mcp()
    want = set(r["mcp"])
    out = {kk: v for kk, v in got.items() if kk not in um or kk in want}   # plop 자체 서버는 그대로
    for n in want:
        if n in um:
            out[n] = um[n]
    return out


# ------------------------------------------------------------ auto3-1211 379 프로젝트를 봇처럼 보는 한 장
def bot(store, name):
    r = _rules(name)
    mem = ""
    try:
        import memsheet
        mem = memsheet.project_text(name) or ""
    except Exception as _oops_e:
        oops.note(_oops_e)
    lines = [x for x in mem.splitlines() if x.strip().startswith(("-", "*"))]
    tids = [x["id"] for x in store.q("SELECT id FROM threads WHERE project=? AND state!='hidden'", (name,))]
    sched = []
    try:
        import schedule
        sch = getattr(schedule, "SCH", None)
        if sch is not None and tids:
            sched = [sch.public(x) for x in sch.rows() if x.get("thread") in tids]
    except Exception as _oops_e:
        oops.note(_oops_e)
    tl = tools_list(name) if (r.get("tools") or r.get("mcp") is not None) else {"say": "일에 맞게 저절로 붙여요"}
    dirs = all_dirs(name)
    parts = []
    if lines:
        parts.append("기억 %d줄" % len(lines))
    if sched:
        parts.append("맡아 둔 자동화 %d개" % len(sched))
    if dirs:
        parts.append("폴더 %d곳" % len(dirs))
    return {"name": name, "memory": {"lines": len(lines), "head": "\n".join(lines[:8])}, "folders": dirs, "tools": tl.get("say"),
            "schedules": sched, "threads": len(tids), "say": " · ".join(parts) if parts else "아직 맡겨 둔 것이 없어요"}


def install(srv):
    Bad, store = srv.Bad, srv.STORE
    STORE["s"] = store
    try:
        import worksite
        worksite.COMMIT_TITLE = commit_title
    except Exception as _oops_e:
        oops.note(_oops_e)

    def g(fn):
        def r(h, qs, p, *a):
            try:
                return fn(h, qs, unquote(p), *a)
            except ValueError as e:
                raise Bad(400, str(e))
        return r

    def r_folders(h, qs, p):
        return folders(p)

    def r_folders_set(h, qs, p):
        d = h.body() or {}
        if d.get("add"):
            return add_folder(p, d["add"])
        if d.get("remove"):
            return remove_folder(p, d["remove"])
        if d.get("clone"):
            f, dest, say = clone(p, d["clone"], d.get("into"))
            return dict(f, path=dest, say=say)
        if d.get("scan"):
            found = scan(d["scan"])
            if d.get("add") is True or d.get("add_all"):
                for x in found:
                    add_folder(p, x["path"])
            return dict(folders(p), found=found)
        raise ValueError("add·remove·clone·scan 가운데 하나가 있어야 해요.")

    def r_icon(h, qs, p):
        path = icon_path(p)
        if not path:
            raise Bad(404, "아이콘이 없어요.")
        with open(path, "rb") as f:
            b = f.read()
        h.send_response(200)
        h.send_header("Content-Type", ICON_EXT.get(os.path.splitext(path)[1].lower(), "application/octet-stream"))
        h.send_header("Content-Length", str(len(b)))
        h.send_header("Cache-Control", "max-age=300")
        h.end_headers()
        if h.command != "HEAD":
            h.wfile.write(b)
        return None

    def r_env(h, qs, p):
        return import_env(p, (h.body() or {}).get("path"))

    try:   # auto3-1211(390) 프로젝트 규칙의 도구·연결을 꾸러미 고르기 뒤에
        import hooks, kit
        hooks.post(kit, "pick_items", _pick_post, by="projhome")
        hooks.post(kit, "mcp_servers", _mcp_post, by="projhome")
    except Exception as _oops_e:
        oops.note(_oops_e)

    srv.ROUTES += [(r"/project/([^/]+)/tools", "GET", g(lambda h, qs, p: tools_list(p))),
                   (r"/project/([^/]+)/tools", "POST", g(lambda h, qs, p: set_tools(p, h.body() or {}))),
                   (r"/project/([^/]+)/bot", "GET", g(lambda h, qs, p: bot(store, p)))]
    srv.ROUTES += [(r"/project/([^/]+)/folders", "GET", g(r_folders)), (r"/project/([^/]+)/folders", "POST", g(r_folders_set)),
                   (r"/project/([^/]+)/icon", "GET", g(r_icon)), (r"/project/([^/]+)/env/import", "POST", g(r_env)),
                   (r"/projects/look", "GET", lambda h, qs, *a: look(store))]
    return True
