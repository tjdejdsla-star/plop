# -*- coding: utf-8 -*-
"""site-1211 작업 자리 옵션과 프로젝트 규칙 한 곳 (대조 174·180·181·56·800·803).

1) 맡길 때 작업 자리 고르기(174): POST /capture 와 POST /jobs/N/followup 에 site 칸
     "new"(기본, 지금처럼 일마다 새 자리) | "direct"(자리 없이 원본에서 바로) | "reuse:N"(일 N 의 가지·자리 이어 쓰기)
   고른 값은 data/siteopts.json 에(부탁 entry 와 일 job 마다). worksite.open_site·지시문·guard_hook 이 mode_of() 를 본다.
   GET /site/options?project=P → 이어 쓸 수 있는 가지 목록.
2) 가지 이름 바꾸기(180): POST /site/N/branch {name} → git branch -m, 자리 기록을 새 이름으로(guard 는 기록의 이름도 이 줄 것으로 앎).
3) 프로젝트 규칙 한 곳(181·56·800·803): GET/POST /project/P/rules
     {setup: [명령], shared: [파일·폴더](자리마다 원본으로 링크), branch_prefix(기본 "plop-"), pr: "ask"|"never"(기본 ask), term?: 터미널 열 때 명령, dir?: 프로젝트 폴더}
   저장소 맨 위 plop.json 이 있으면 그 칸이 먼저(plop 쪽 값을 덮음). 옛 plop.json 꼴(setup 글 하나, share)도 읽는다.
   GET /project/P/rules/guess → 저장소를 보고 준비 명령 초안. plop.json 이 깨졌으면 그 일 결과 첫머리에 한 줄과 diag 문제 한 줄.
   pr: "never" 여도 PR·푸시는 원래대로 늘 묻는다(never 면 PR 단추·제안을 내지 않을 뿐). 명령줄·git 스레드가 이 칸을 읽는다.
"""
from __future__ import annotations
import oops  # c1-1210
import json, os, re, subprocess, threading, time
from urllib.parse import unquote

import config
import safefile

DEFAULT_PREFIX = "plop-"
PR = ("ask", "never")
_lock = threading.Lock()
BAD = {}   # origin → 깨진 plop.json 까닭


def _p(name):
    return os.path.join(config.DATA, name)


# ------------------------------------------------------------ 작업 자리 옵션
def check(v):
    """맞는 값이면 정리해 돌려주고, 없으면 None, 틀리면 ValueError."""
    if v is None or v == "":
        return None
    v = str(v).strip()
    if v in ("new", "direct") or re.match(r"^reuse:\d{1,9}$", v):
        return v
    raise ValueError('site 는 "new", "direct", "reuse:번호" 중 하나예요.')


def _modes(data=None):
    return safefile.read_json(os.path.join(data or config.DATA, "siteopts.json"), {}) or {}


def _set(kind, key, v):
    with _lock:
        d = _modes()
        d.setdefault(kind, {})[str(key)] = v
        safefile.write_json(_p("siteopts.json"), d, indent=1)


def set_job(jid, v):
    v = check(v)
    if v:
        _set("jobs", int(jid), v)
    return v


def mode_of(jid, data=None):
    """일의 작업 자리 옵션: 일 → 부탁(entry) → 부모 일 → "new"."""
    d = _modes(data)
    jobs, ents = d.get("jobs") or {}, d.get("entries") or {}
    if str(jid) in jobs:
        return jobs[str(jid)]
    if not ents:
        return "new"
    try:
        import sqlite3
        db = sqlite3.connect("file:%s?mode=ro" % os.path.join(data or config.DATA, "hub.db"), uri=True, timeout=3)
        try:
            r = db.execute("SELECT entry_id, parent FROM jobs WHERE id=?", (int(jid),)).fetchone()
        finally:
            db.close()
    except Exception:
        return "new"
    if r and r[0] is not None and str(r[0]) in ents:
        return ents[str(r[0])]
    if r and r[1]:
        return jobs.get(str(r[1])) or "new"
    return "new"


def on_capture(store, d, out):
    """server.r_capture 끝에서 부른다. 틀린 값은 ValueError(400)."""
    v = check(d.get("site"))
    if not v or not isinstance(out, dict):
        return
    ids = [p.get("id") for p in (out.get("parts") or []) if isinstance(p, dict) and isinstance(p.get("id"), int)]
    q = out.get("quick") if isinstance(out.get("quick"), dict) else {}
    if isinstance(q.get("job"), int):
        ids.append(q["job"])
    for jid in ids:
        _set("jobs", jid, v)
        try:
            r = store.q("SELECT entry_id FROM jobs WHERE id=?", (jid,))
            if r and r[0]["entry_id"]:
                _set("entries", int(r[0]["entry_id"]), v)
        except Exception as _oops_e:
            oops.note(_oops_e)
    out["site"] = v


def options(store, project=None):
    """이어 쓸 수 있는 가지 [{id:"reuse:N", job, title, branch, origin, state}]."""
    import worksite
    import workwhere
    ids = None
    if project:
        try:
            ids = {int(r["id"]) for r in store.q("SELECT id FROM jobs WHERE topic=? ORDER BY id DESC LIMIT 300", (project,))}
        except Exception:
            ids = set()
    out, seen = [], set()
    for jid, origin, _d, state in workwhere.origins():
        if ids is not None and jid not in ids:
            continue
        for s in worksite.load(jid).get("sites") or []:
            br = s.get("branch")
            if s.get("origin") != origin or not br or (origin, br) in seen or state in ("reused",):
                continue
            seen.add((origin, br))
            if not os.path.isdir(origin) or subprocess.run(["git", "-C", origin, "rev-parse", "--verify", "--quiet", "refs/heads/" + br],
                                                           capture_output=True, timeout=5, stdin=subprocess.DEVNULL).returncode != 0:
                continue
            title = ""
            try:
                j = store.job(jid)
                title = (j or {}).get("title") or s.get("title") or ""
            except Exception:
                title = s.get("title") or ""
            out.append({"id": "reuse:%d" % jid, "job": jid, "title": title, "branch": br, "origin": origin, "name": s.get("name"), "state": state})
        if len(out) >= 20:
            break
    return [{"id": "new", "default": True}, {"id": "direct"}] + out


def hook_open(jid, top, origin, rec, data=None):
    """worksite.open_site 가 새 자리를 만들기 전에 부른다. reuse:N 이면 N 의 자리(있으면)를 넘겨받는다.
    → (자리 dict 또는 None, 쓸 가지 이름)"""
    import worksite
    mode = mode_of(jid, data)
    prefix = rules_for_dir(origin).get("branch_prefix") or DEFAULT_PREFIX
    br = "%s%d" % (prefix, int(jid))
    m = re.match(r"^reuse:(\d+)$", mode or "")
    if not m or int(m.group(1)) == int(jid):
        return None, br
    n = int(m.group(1))
    rn = worksite.load(n, data)
    for s in rn.get("sites") or []:
        if s.get("origin") != origin:
            continue
        if os.path.isdir(s.get("dir") or "") and worksite._out(s["dir"], "rev-parse", "--show-toplevel"):
            s2 = dict(s, state="open", opened=time.time(), reused_from=n)
            s2.pop("merges", None)
            s["state"], s["reused_by"] = "reused", int(jid)
            worksite.save(rn, data)
            return s2, s.get("branch") or br
        return None, s.get("branch") or br   # 자리는 치워졌지만 가지는 남아 있으면 그 가지로 새 자리
    return None, br


# ------------------------------------------------------------ 프로젝트 규칙
def all_rules():
    return safefile.read_json(_p("project_rules.json"), {}) or {}


def _clean(d, strict=True):
    out = {}
    if "setup" in d:
        v = d["setup"]
        v = [v] if isinstance(v, str) else v
        if not isinstance(v, list) or not all(isinstance(x, str) for x in v):
            raise ValueError("setup 은 명령 목록이에요.")
        out["setup"] = [x.strip()[:300] for x in v if x.strip()][:10]
    if "shared" in d or "share" in d:
        v = d.get("shared", d.get("share"))
        if not isinstance(v, list) or not all(isinstance(x, str) for x in v):
            raise ValueError("shared 는 파일·폴더 목록이에요.")
        got = []
        for x in v[:20]:
            x = x.strip().strip("/")
            if not x or os.path.isabs(x) or ".." in x.split("/") or x.startswith(".git"):
                if not strict:   # 저장소의 plop.json: 틀린 칸만 건너뜀(옛 동작)
                    continue
                raise ValueError("shared 에는 저장소 안 상대 경로만 적어요: %s" % x)
            got.append(x)
        out["shared"] = got
    if "branch_prefix" in d:
        v = str(d["branch_prefix"] or "").strip()
        if v and not re.match(r"^[A-Za-z0-9][A-Za-z0-9._/-]{0,30}$", v):
            raise ValueError("branch_prefix 는 영문·숫자·-_./ 로 31자까지예요.")
        out["branch_prefix"] = v or DEFAULT_PREFIX
    if "pr" in d:
        if d["pr"] not in PR:
            raise ValueError('pr 은 "ask" 또는 "never" 예요.')
        out["pr"] = d["pr"]
    if "term" in d:
        out["term"] = str(d["term"] or "").strip()[:300]
    if "dir" in d:
        v = str(d["dir"] or "").strip()
        if v:
            v = os.path.realpath(os.path.expanduser(v))
            if not os.path.isdir(v):
                raise ValueError("dir 폴더가 없어요.")
        out["dir"] = v
    if "policy" in d and d["policy"] in ("ask", "run", "skip"):
        out["policy"] = d["policy"]
    # proj2-1211(196·219·221·214) 더 묶은 폴더·환경 값·이어 둔 키·커밋 틀·아이콘·색 (projhome.py 가 씀)
    if "dirs" in d:
        v = d["dirs"] if isinstance(d["dirs"], list) else []
        got = []
        for x in v[:12]:
            x = os.path.realpath(os.path.expanduser(str(x or "").strip())) if str(x or "").strip() else ""
            if x and os.path.isdir(x) and x not in got:
                got.append(x)
            elif x and strict:
                raise ValueError("dirs 에 없는 폴더가 있어요: %s" % x)
        out["dirs"] = got
    if "env" in d:
        v = d["env"] if isinstance(d["env"], dict) else {}
        env = {}
        for k, val in list(v.items())[:40]:
            k = str(k).strip()
            if not re.match(r"^[A-Za-z_][A-Za-z0-9_]{0,60}$", k):
                continue
            if re.search(r"(KEY|TOKEN|SECRET|PASS(WORD)?|PWD|CREDENTIAL|PRIVATE|AUTH|COOKIE|SESSION|DSN)", k, re.I):
                if strict:
                    raise ValueError("%s 는 비밀 값으로 보여요. 키 보관소에 넣고 keys 로 이어 주세요." % k)
                continue
            env[k] = str(val)[:300]
        out["env"] = env
    if "keys" in d:
        v = d["keys"] if isinstance(d["keys"], list) else []
        out["keys"] = [str(x).strip()[:60] for x in v[:20] if str(x).strip()]
    for key in ("tools", "tools_off"):   # auto3-1211(390) 이 프로젝트 일에 늘 붙일·뺄 꾸러미 항목
        if key in d:
            v = d[key] if isinstance(d[key], list) else []
            out[key] = [str(x).strip()[:80] for x in v[:40] if str(x).strip()]
    if "mcp" in d:   # 내 MCP 고르기(null 이면 저절로)
        v = d["mcp"] if isinstance(d["mcp"], list) else []
        out["mcp"] = None if d["mcp"] is None else [str(x).strip()[:80] for x in v[:30] if str(x).strip()]
    if "commit" in d:
        out["commit"] = str(d["commit"] or "").strip()[:120]
    if "icon" in d:
        v = str(d["icon"] or "").strip()
        if v:
            v = os.path.realpath(os.path.expanduser(v))
            if not os.path.isfile(v) or os.path.splitext(v)[1].lower() not in (".png", ".jpg", ".jpeg", ".ico", ".svg"):
                if strict:
                    raise ValueError("icon 은 png·jpg·ico·svg 그림 파일이에요.")
                v = ""
        out["icon"] = v
    if "color" in d:
        v = str(d["color"] or "").strip().lower()
        if v and not re.match(r"^(#[0-9a-f]{6}|gray|red|orange|yellow|green|teal|blue|indigo|purple|pink|brown)$", v):
            if strict:
                raise ValueError("color 는 이름(blue 등)이나 #rrggbb 예요.")
            v = ""
        out["color"] = v
    return out


def save_rules(project, d):
    name = " ".join(str(project or "").split())[:80]
    if not name:
        raise ValueError("프로젝트 이름이 비어 있어요.")
    clean = _clean(d if isinstance(d, dict) else {})
    with _lock:
        allr = all_rules()
        cur = dict(allr.get(name) or {})
        cur.update(clean)
        allr[name] = cur
        safefile.write_json(_p("project_rules.json"), allr, indent=1)
    try:
        import workwhere
        workwhere._cache["roots"] = None
    except Exception as _oops_e:
        oops.note(_oops_e)
    return cur


def read_repo(origin):
    """저장소의 plop.json → (dict 또는 None, 까닭 또는 None). 옛 꼴 share 는 shared 로."""
    if not origin:
        return None, None
    p = os.path.join(origin, "plop.json")
    if not os.path.isfile(p):
        return None, None
    try:
        with open(p, encoding="utf-8") as f:
            d = json.load(f)
        if not isinstance(d, dict):
            raise ValueError("JSON 객체가 아니에요")
        return _clean(d, strict=False), None
    except (OSError, ValueError) as e:
        return None, str(e)[:160]


def project_of_dir(origin):
    """그 폴더의 프로젝트 이름(규칙 dir 또는 그 프로젝트 일들이 쓰던 저장소)."""
    import workwhere
    rp = os.path.realpath(origin)
    allr = all_rules()
    for name, r in allr.items():
        if isinstance(r, dict) and r.get("dir") and os.path.realpath(r["dir"]) == rp:
            return name
    for name in allr:
        d = workwhere.project_dir(name)
        if d and os.path.realpath(d) == rp:
            return name
    return None


def rules_for_dir(origin, where=""):
    """그 폴더에 걸리는 규칙(plop 쪽 + plop.json 이 덮음). 기본값 채움."""
    name = None
    if str(where or "").startswith("project:"):
        name = where.split(":", 1)[1]
    name = name or (project_of_dir(origin) if origin else None)
    base = dict(all_rules().get(name) or {}) if name else {}
    repo, _ = read_repo(_top(origin))
    base.update(repo or {})
    base.setdefault("branch_prefix", DEFAULT_PREFIX)
    base.setdefault("pr", "ask")
    return base


def _top(d):
    if not d or not os.path.isdir(d):
        return d
    try:
        t = subprocess.run(["git", "-C", d, "rev-parse", "--show-toplevel"], capture_output=True, text=True, timeout=5,
                           stdin=subprocess.DEVNULL).stdout.strip()
        return t or d
    except (OSError, subprocess.SubprocessError):
        return d


def pr_mode(origin):
    return rules_for_dir(origin).get("pr") or "ask"


def bad_setup(origin, e):
    BAD[os.path.realpath(origin)] = str(e)[:160]


def setup_spec(origin, repo_raw):
    """worksite.read_setup 이 부른다: plop 쪽 규칙 위에 plop.json(repo_raw, 옛 꼴)을 덮어 옛 꼴 {setup 글, share, policy} 로."""
    name = project_of_dir(origin)
    base = dict(all_rules().get(name) or {}) if name else {}
    r = dict(base)
    if isinstance(repo_raw, dict):
        try:
            r.update(_clean(repo_raw, strict=False))
        except ValueError as e:
            bad_setup(origin, e)
        for k in ("setup_timeout", "teardown", "teardown_timeout"):   # proj2-1211: site2(184) teardown 도 넘김
            if k in repo_raw:
                r[k] = repo_raw[k]
    if not (r.get("setup") or r.get("shared") or r.get("teardown")):
        return None
    out = {"setup": " && ".join(r.get("setup") or []), "share": list(r.get("shared") or []), "policy": r.get("policy") or "ask"}
    for k in ("setup_timeout", "teardown", "teardown_timeout"):
        if r.get(k):
            out[k] = r[k]
    # 저장소 글쓴이가 정한 명령은 내 쪽 규칙이 같은 값을 'run' 으로 허락했을 때만 묻지 않고 돈다(12-17 점검 중간)
    same = (r.get("setup") or []) == (base.get("setup") or []) and str(r.get("teardown") or "") == str(base.get("teardown") or "")
    if out["policy"] == "run" and not (same and base.get("policy") == "run"):
        out["policy"] = "ask"
    return out


def guess(d):
    """저장소를 보고 준비 명령 초안 {setup: [...], shared: [...], term, found: [...]}."""
    d = _top(d) if d else d
    if not d or not os.path.isdir(d):
        return {"setup": [], "shared": [], "term": "", "found": []}
    has = lambda n: os.path.exists(os.path.join(d, n))
    setup, shared, found, term = [], [], [], ""
    if has("package.json"):
        found.append("package.json")
        if has("pnpm-lock.yaml"):
            setup.append("pnpm install --frozen-lockfile"); found.append("pnpm-lock.yaml")
        elif has("yarn.lock"):
            setup.append("yarn install --frozen-lockfile"); found.append("yarn.lock")
        elif has("bun.lockb") or has("bun.lock"):
            setup.append("bun install"); found.append("bun.lock")
        elif has("package-lock.json"):
            setup.append("npm ci"); found.append("package-lock.json")
        else:
            setup.append("npm install")
        if has("node_modules"):
            shared.append("node_modules")
    if has(".nvmrc"):
        found.append(".nvmrc")
        term = "nvm use"
    if has("uv.lock"):
        setup.append("uv sync"); found.append("uv.lock")
    elif has("poetry.lock"):
        setup.append("poetry install"); found.append("poetry.lock")
    elif has("requirements.txt"):
        setup.append("python3 -m venv .venv && .venv/bin/pip install -r requirements.txt"); found.append("requirements.txt")
    elif has("pyproject.toml"):
        setup.append("python3 -m venv .venv && .venv/bin/pip install -e ."); found.append("pyproject.toml")
    if has(".venv") and not term:
        term = "source .venv/bin/activate"
    if has("Package.swift"):
        setup.append("swift package resolve"); found.append("Package.swift")
    if has("Gemfile"):
        setup.append("bundle install"); found.append("Gemfile")
    if has("go.mod"):
        setup.append("go mod download"); found.append("go.mod")
    if has("Cargo.toml"):
        setup.append("cargo fetch"); found.append("Cargo.toml")
    if has("Makefile"):
        found.append("Makefile")
        try:
            tg = re.findall(r"^(setup|deps|bootstrap|install)\s*:", open(os.path.join(d, "Makefile"), encoding="utf-8", errors="replace").read(), re.M)
            if tg and not setup:
                setup.append("make " + tg[0])
        except OSError:
            pass
    return {"setup": setup, "shared": shared, "term": term, "found": found}


def rules_view(store, project):
    import workwhere
    d = workwhere.project_dir(project)
    plop_side = dict(all_rules().get(project) or {})
    repo, err = read_repo(_top(d)) if d else (None, None)
    eff = dict(plop_side)
    eff.update(repo or {})
    eff.setdefault("setup", [])
    eff.setdefault("shared", [])
    eff.setdefault("branch_prefix", DEFAULT_PREFIX)
    eff.setdefault("pr", "ask")
    out = {"project": project, "dir": d, "rules": eff, "plop": plop_side, "repo": repo}
    if err:
        out["repo_error"] = "준비 파일 plop.json 을 읽지 못했어요: %s" % err
    return out


# ------------------------------------------------------------ 가지 이름 (180)
def rename_branch(jid, name):
    import worksite
    name = str(name or "").strip()
    if not name or subprocess.run(["git", "check-ref-format", "--branch", name], capture_output=True, timeout=5,
                                  stdin=subprocess.DEVNULL).returncode != 0:
        raise ValueError("가지 이름이 git 에 맞지 않아요.")
    with worksite._flock():
        rec = worksite.load(jid)
        done = []
        for s in rec.get("sites") or []:
            if s.get("kind") != "git" or not s.get("branch") or s["branch"] == name:
                continue
            rc, _, err = worksite.git(s["origin"], "branch", "-m", s["branch"], name)
            if rc != 0:
                raise ValueError("가지 이름을 바꾸지 못했어요: %s" % ((err or "").strip().splitlines() or ["?"])[-1][:160])
            s.setdefault("old_branches", []).append(s["branch"])
            s["branch"] = name
            done.append(s.get("name"))
        if not done:
            raise LookupError("이 일에 이름을 바꿀 가지가 없어요.")
        worksite.save(rec)
    return {"ok": True, "branch": name, "sites": done}


# ------------------------------------------------------------ 붙이기
def _problems():
    return [{"id": "plopjson:" + o, "kind": "file", "name": "plop.json", "say": "준비 파일 plop.json 을 읽지 못했어요(%s): %s" % (os.path.basename(o), why)}
            for o, why in list(BAD.items()) if os.path.isfile(os.path.join(o, "plop.json"))]


def install(srv):
    Bad = srv.Bad
    store = srv.STORE

    def r_opts(h, qs):
        p = (qs.get("project") or [""])[0].strip() or None
        return {"options": options(store, p)}

    def r_branch(h, qs, jid):
        try:
            return rename_branch(int(jid), h.body().get("name"))
        except ValueError as e:
            raise Bad(400, str(e))
        except LookupError as e:
            raise Bad(404, str(e))

    def r_rules(h, qs, p):
        return rules_view(store, unquote(p))

    def r_rules_set(h, qs, p):
        try:
            save_rules(unquote(p), h.body())
        except ValueError as e:
            raise Bad(400, str(e))
        return rules_view(store, unquote(p))

    def r_guess(h, qs, p):
        import workwhere
        d = workwhere.project_dir(unquote(p))
        if not d:
            raise Bad(404, "그 프로젝트의 폴더를 아직 몰라요. 프로젝트 규칙에 dir 를 적어 주세요.")
        return dict(guess(d), dir=d)

    srv.ROUTES += [(r"/site/options", "GET", r_opts), (r"/site/(\d+)/branch", "POST", r_branch),
                   (r"/project/([^/]+)/rules", "GET", r_rules), (r"/project/([^/]+)/rules", "POST", r_rules_set),
                   (r"/project/([^/]+)/rules/guess", "GET", r_guess)]

    # plop.json 이 깨졌으면 그 일 결과 첫머리에 한 줄
    def pre_finish(jid, summary, path, result_text=None, *a, **k):
        try:
            import worksite
            for s in worksite.load(jid).get("sites") or []:
                why = BAD.get(os.path.realpath(s.get("origin") or ""))
                if why:
                    line = "준비 파일 plop.json 을 읽지 못했어요: %s" % why
                    if line not in str(summary or ""):
                        return {"summary": line + "\n" + str(summary or "")}
        except Exception as _oops_e:
            oops.note(_oops_e)
        return None
    try:
        import hooks
        hooks.pre(store, "finish_job", pre_finish, by="siteopts")
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        import diag
        if hasattr(diag, "EXTRA") and _problems not in diag.EXTRA:
            diag.EXTRA.append(_problems)
    except Exception as _oops_e:
        oops.note(_oops_e)
    return True
