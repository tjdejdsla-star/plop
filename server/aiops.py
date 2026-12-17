# -*- coding: utf-8 -*-
"""AI·모델·사용량·과정 (aiops-1211, 대조표 3a: 249·250·252·928·793·269·96·372·392·404·984).

GET  /models                       → {models: {엔진: [{id, label, old?, custom?}]}, at}
POST /models/refresh               → 위와 같음(AI 마다 고를 수 있는 모델을 다시 찾음. 못 찾으면 지금 목록, 사라진 것은 old). 6시간마다 저절로
POST /models/custom {engine, id, on} → 켤 때 한 번 짧게 불러 보고 저장. 안 되면 400 과 쉬운 까닭
GET  /engines/<이름>/diag          → {engine, lines: [확인한 것], text: 복사용 글(비밀·집 경로 뺌)}
GET  /engines/<이름>/run           → {cmd, args_extra, found}
POST /engines/<이름>/run {cmd?, args_extra?} → 실행 파일을 --version 으로 검사한 뒤 config engines.<이름>.bin·args_extra 에 저장
POST /engines/<이름>/via {key, base_url?, on} → 키 보관소의 키 하나로 그 AI 를 돌린다(Claude Code·Codex: 호환 주소와 키).
       키 값은 실행할 때 그 프로그램의 환경 변수로만 건네고 설정·기록에는 이름만 남긴다
GET  /jobs/N/trace 에 더해짐: sub [{id, name, did, started, finished, steps, result?}] (Task·Agent 하위 에이전트), ctx {used, limit, pct}
state.jobs[] (하는 중) 에 ctx. 끝난 일의 맥락이 80% 를 넘으면 넘김 파일(handoff)을 써 두고, 다음에 이어 시키면 새 세션에서 이어 한다
GET  /usage/report?days=7|30|90    → {days, total, by_day, by_model, by_project} (runs 표 기준: 모든 AI)
GET  /import/sessions              → {sessions: [{engine, id, title, at, folder}]} 이 Mac 의 최근 Claude Code·Codex 대화
POST /import/session {engine, id}  → {job, thread, resume: true|false} 그 대화를 이어 가는 줄을 만든다(같은 폴더면 --resume, 아니면 넘김 파일)
끄기: config "aiops": {"off": true}
"""
from __future__ import annotations

import copy
import glob
import json
import os
import re
import subprocess
import threading
import time

import config
import hooks
import oops

SRV = None
MKEY, CKEY = "models_cache", "models_custom"
MODEL_ID = re.compile(r"^[A-Za-z0-9._:/\[\]-]{1,80}$")
SUB_T = ("Task", "Agent")
CTX_HANDOFF = 80
SECRETISH = re.compile(r"(sk-[A-Za-z0-9]|(key|token|secret|password)\s*=)", re.I)
VIA_VARS = {"claude_code": ("ANTHROPIC_API_KEY", "ANTHROPIC_BASE_URL"), "codex": ("OPENAI_API_KEY", "OPENAI_BASE_URL")}
_scan = {}
_lock = threading.Lock()
_refresh_lock = threading.Lock()


def conf():
    return config.section("aiops")


def engines_mod():
    import engines
    return engines


# ------------------------------------------------------------ 모델 목록 (249·250)
def _ids(eng):
    try:
        return [str(m) for m in (eng.models() or []) if str(m).strip()][:60]
    except Exception as _oops_e:
        oops.note(_oops_e)
        return []


def refresh(store, *, force=False, codex_only=False):
    # 수동 갱신과 주기 갱신이 서로의 저장 결과를 덮지 않도록 한다.
    with _refresh_lock:
        if force:
            import detect
            detect.clear_codex_models()
        return _refresh(store, codex_only)


def _refresh(store, codex_only):
    E = engines_mod()
    prev = (store.get(MKEY, None) or {}).get("engines") or {}
    out = dict(prev) if codex_only else {}
    for name, conf in E.confs().items():
        if codex_only and conf.get("type") != "codex":
            continue
        eng = E.get(name)
        if not eng:
            continue
        try:
            if not eng.available():
                continue
        except Exception:
            continue
        ids = _ids(eng)
        out[name] = _model_rows(ids, prev.get(name) or [], confirmed=not ids and _empty_catalog(eng))
    store.set(MKEY, {"at": round(time.time(), 1), "engines": out})
    return listing(store, live_codex=False)


def _empty_catalog(eng):
    from model_harness import inventory
    return bool(getattr(eng, "routing_models", None)) and inventory(eng) == []


def _model_rows(ids, before, *, confirmed=False):
    if not ids and not confirmed:
        ids = [m["id"] for m in before if not m.get("old")]
    ids = list(dict.fromkeys(ids))
    ids = [i for i in ids if not re.search(r"embed", i, re.I)]   # 글자를 숫자로 바꾸는 모델은 일에 못 씀
    old = [m["id"] for m in before if m["id"] not in ids and not re.search(r"embed", m["id"], re.I)][:10]
    return [{"id": i, "label": i} for i in ids] + [{"id": i, "label": i, "old": True} for i in old]


def listing(store, *, live_codex=True):
    c = store.get(MKEY, None) or {}
    ms = copy.deepcopy(c.get("engines") or {})
    if live_codex:
        # /engines?models=1과 같은 30분 캐시를 사용한다. 읽을 때는 저장 목록과 갱신 시각을 덮지 않는다.
        engines = engines_mod()
        for name, conf in engines.confs().items():
            if conf.get("type") != "codex":
                continue
            engine = engines.get(name)
            ids = _ids(engine) if engine else []
            if ids or (engine and _empty_catalog(engine)):
                ms[name] = _model_rows(ids, ms.get(name) or [], confirmed=True)
    for name, ids in (store.get(CKEY, None) or {}).items():
        have = {m["id"] for m in ms.get(name) or []}
        ms.setdefault(name, []).extend({"id": i, "label": i, "custom": True} for i in ids if i not in have)
    return {"models": ms, "at": c.get("at")}


def try_model(name, mid):
    """그 AI 로 아주 짧게 한 번 불러 본다. 되면 None, 안 되면 쉬운 까닭."""
    import worker as W
    from engines.base import Req
    eng = engines_mod().get(name)
    if not eng or not eng.available():
        return "그 AI 를 이 Mac 에서 쓸 수 없어요."
    try:
        run = eng.start(Req("plan", "ok 라고만 답해 주세요.", model=mid, cwd=W.WORK_DIR, tools="none", timeout=int(conf().get("try_timeout") or 90),
                            hub_url=getattr(SRV.WORKER, "hub_url", None), data_dir=W.DATA, here=W.HERE, light=True))
        res = None
        for ev in run.events():
            if ev.get("t") == "result":
                res = ev
    except Exception as e:
        return "불러 보다 멈췄어요(%s)." % type(e).__name__
    if res and res.get("ok"):
        return None
    why = " ".join(str((res or {}).get("error") or (res or {}).get("text") or "").split())[:120]
    return "그 모델로 답을 받지 못했어요%s." % ((": " + why) if why else "")


def set_custom(store, name, mid, on):
    cur = store.get(CKEY, None) or {}
    ids = [i for i in cur.get(name) or [] if i != mid]
    if on:
        ids.append(mid)
    if ids:
        cur[name] = ids[-20:]
    else:
        cur.pop(name, None)
    store.set(CKEY, cur)


# ------------------------------------------------------------ AI 진단 (252·928)
def _version(path):
    try:
        r = subprocess.run([path, "--version"], capture_output=True, timeout=10, stdin=subprocess.DEVNULL)
        if r.returncode != 0:
            return ""
        out = (r.stdout or r.stderr or b"").decode("utf-8", "replace").strip().splitlines()
        return out[0][:80] if out else ""
    except (OSError, subprocess.SubprocessError):
        return ""


def engine_diag(store, name):
    E = engines_mod()
    c = E.confs().get(name)
    if not c:
        return None
    eng = E.get(name)
    lines = ["AI: %s (%s)%s" % (name, c.get("type"), " · 꺼 둠" if c.get("off") else "")]
    path = None
    try:
        path = eng.where() if eng and hasattr(eng, "where") else None
    except Exception:
        path = None
    lines.append("경로: %s" % (path or "찾지 못했어요"))
    if path and os.path.isfile(path):
        lines.append("판: %s" % (_version(path) or "알 수 없어요"))
    if c.get("bin") or c.get("args_extra"):
        lines.append("바꾼 실행: %s %s" % (c.get("bin") or "(기본)", " ".join(c.get("args_extra") or [])))
    if (c.get("via") or {}).get("key"):
        lines.append("다른 키로 돌림: 키 이름 %s%s" % (c["via"]["key"], (" · " + c["via"]["base_url"]) if c["via"].get("base_url") else ""))
    try:
        info = eng.info() if eng else {}
        st = [str(info[k]) for k in ("status", "state", "login", "say") if info.get(k) not in (None, "")]
        lines.append("상태: %s" % (" · ".join(st) if st else ("쓸 수 있음" if eng and eng.available() else "쓸 수 없음")))
    except Exception as e:
        lines.append("상태: 읽지 못했어요(%s)" % type(e).__name__)
    r = store.q("SELECT COUNT(*) n, SUM(ok) good FROM runs WHERE engine=? AND started>?", (name, time.time() - 86400))
    if r and r[0]["n"]:
        lines.append("최근 하루 실행: %d번 · 성공 %d번" % (r[0]["n"], r[0]["good"] or 0))
    bad = store.q("SELECT id, error FROM jobs WHERE engine=? AND IFNULL(error,'')<>'' ORDER BY IFNULL(finished,0) DESC LIMIT 1", (name,))
    lines.append("마지막 오류: %s" % (("일 #%d · %s" % (bad[0]["id"], " ".join(str(bad[0]["error"]).split())[:160])) if bad else "없어요"))
    text = "\n".join(lines)
    try:
        import diag
        text = diag.scrub(text)
        lines = text.splitlines()
    except Exception as _oops_e:
        oops.note(_oops_e)
    return {"engine": name, "lines": lines, "text": text}


# ------------------------------------------------------------ 실행 명령·인자 (793), 다른 키로 돌리기 (269)
def _save_engine(name, fn):
    engs = copy.deepcopy(config.get().get("engines") or {})
    c = engs.setdefault(name, {})
    fn(c)
    for k in [k for k, v in c.items() if v in (None, "", [], {})]:
        c.pop(k)
    if not c:
        engs.pop(name, None)
    config.save({"engines": engs})


def check_run(cmd, args):
    if cmd:
        p = os.path.expanduser(str(cmd))
        if not (os.path.isfile(p) and os.access(p, os.X_OK)):
            return "실행할 수 있는 파일이 아니에요: %s" % cmd
        if not _version(p):
            return "%s --version 이 답하지 않아요." % os.path.basename(p)
    if not isinstance(args, list) or len(args) > 20 or not all(isinstance(a, str) and 0 < len(a) <= 200 and "\n" not in a for a in args):
        return "args_extra 는 글 20개까지의 목록이에요."
    if any(SECRETISH.search(a) for a in args):
        return "인자에 키 같은 값이 보여요. 키는 키 보관소에 넣고 via 로 이어 주세요."
    if any(_BYPASS.match(a) for a in args):   # 권한·샌드박스를 푸는 인자는 받지 않는다(12-17 점검 중간)
        return "권한이나 샌드박스를 바꾸는 인자는 넣을 수 없어요."
    return None


_BYPASS = re.compile(r"^--?(dangerously|yolo|permission|allowed-?tools|disallowed-?tools|settings|add-dir|sandbox|bypass|full-auto|"
                     r"ask-for-approval|approval|mcp-config|config|c$|s$|a$)", re.I)


def _cli_init(nxt, self, engine, req, cmd, *a, **k):
    extra = (getattr(engine, "conf", None) or {}).get("args_extra")
    if extra and isinstance(cmd, list) and cmd:
        cmd = cmd[:1] + [str(x) for x in extra] + cmd[1:]
    return nxt(self, engine, req, cmd, *a, **k)


def _env(nxt, self, req):
    env = nxt(self, req)
    via = (self.conf or {}).get("via") or {}
    kv = VIA_VARS.get((self.conf or {}).get("type"))
    if via.get("key") and kv:
        try:
            import keybox
            v = keybox.get(via["key"])
        except Exception:
            v = None
        if v:
            env[kv[0]] = v
            env.pop("ANTHROPIC_AUTH_TOKEN", None)
            if via.get("base_url"):
                env[kv[1]] = via["base_url"]
    return env


# ------------------------------------------------------------ 하위 에이전트·맥락 (96·372·392)
def _ts(v):
    try:
        import expert
        return expert._ts(v)
    except Exception:
        return None


def _short(s, n=160):
    s = " ".join(str(s or "").split())
    return s if len(s) <= n else s[:n - 1] + "…"


def limit_of(model):
    m = str(model or "").lower()
    return 1000000 if ("[1m]" in m or m.endswith("-1m")) else int(conf().get("ctx_limit") or 200000)


def scan(jid):
    """일 출력(out.jsonl) 한 번 읽기 → {sub, ctx}. 파일이 그대로면 다시 읽지 않는다."""
    import runlive
    p = os.path.join(runlive.dir_for(config.DATA, int(jid)), "out.jsonl")
    try:
        st = os.stat(p)
    except OSError:
        return {"sub": [], "ctx": None}
    key = (st.st_size, st.st_mtime)
    with _lock:
        hit = _scan.get(int(jid))
        if hit and hit[0] == key:
            return hit[1]
    subs, order, usage, model = {}, [], None, None
    with open(p, encoding="utf-8", errors="replace") as f:
        for ln in f:
            try:
                o = json.loads(ln)
            except ValueError:
                continue
            if not isinstance(o, dict):
                continue
            t = o.get("type")
            if t == "system" and o.get("subtype") == "init":
                model = o.get("model") or model
            m = o.get("message") if isinstance(o.get("message"), dict) else {}
            pid = o.get("parent_tool_use_id")
            if t == "assistant":
                if not pid and isinstance(m.get("usage"), dict):
                    usage, model = m["usage"], m.get("model") or model
                if pid in subs:
                    subs[pid]["steps"] += 1
                for c in m.get("content") or []:
                    if isinstance(c, dict) and c.get("type") == "tool_use" and c.get("name") in SUB_T and c.get("id"):
                        inp = c.get("input") if isinstance(c.get("input"), dict) else {}
                        subs[c["id"]] = {"id": c["id"], "name": inp.get("subagent_type") or c["name"],
                                         "did": _short(inp.get("description") or inp.get("prompt"), 120),
                                         "started": _ts(o.get("timestamp")), "finished": None, "steps": 0}
                        order.append(c["id"])
            elif t == "user":
                for c in m.get("content") if isinstance(m.get("content"), list) else []:
                    if isinstance(c, dict) and c.get("type") == "tool_result" and c.get("tool_use_id") in subs:
                        s = subs[c["tool_use_id"]]
                        s["finished"] = _ts(o.get("timestamp")) or time.time()
                        body = c.get("content")
                        if isinstance(body, list):
                            body = " ".join(str(x.get("text") or "") for x in body if isinstance(x, dict))
                        s["result"] = _short(body, 200)
    ctx = None
    if usage:
        used = sum(int(usage.get(k) or 0) for k in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
        lim = limit_of(model)
        ctx = {"used": used, "limit": lim, "pct": min(100, round(used * 100.0 / lim))}
    v = {"sub": [subs[i] for i in order], "ctx": ctx}
    with _lock:
        _scan[int(jid)] = (key, v)
        if len(_scan) > 300:
            _scan.pop(next(iter(_scan)))
    return v


def _state(out):
    if not isinstance(out, dict):
        return None
    for j in out.get("jobs") or []:
        if isinstance(j, dict) and j.get("status") == "running" and isinstance(j.get("id"), int):
            try:
                c = scan(j["id"])["ctx"]
                if c:
                    j["ctx"] = c
            except Exception as _oops_e:
                oops.note(_oops_e)
    return None


def _finish(_none, jid, *a):
    """끝난 차례의 맥락이 거의 찼으면 넘김 파일을 써 두고, 다음 이어 하기는 새 세션으로(handoff.dead_session)."""
    store = SRV.STORE
    c = scan(int(jid))["ctx"]
    if not c or c["pct"] < int(conf().get("ctx_handoff") or CTX_HANDOFF):
        return None
    j = store.job(int(jid)) or {}
    if not j.get("session_id"):
        return None
    import handoff
    import worker as W
    handoff.write(W.DATA, int(jid), j, j.get("engine") or "AI", j.get("model") or "", "context", sid=j["session_id"], work_dir=W.WORK_DIR)
    _say(int(jid), "맥락이 %d%% 차서, 다음에 이어 시키면 넘김 파일을 들고 새 세션으로 이어 해요." % c["pct"])
    return None


def _say(jid, text):
    try:
        import gitpr
        if gitpr.SRV:
            return gitpr.say(jid, text)
    except Exception as _oops_e:
        oops.note(_oops_e)
    SRV.STORE.note(jid, text, quiet=True)


# ------------------------------------------------------------ 사용량 분석 (404)
def report(store, days):
    since = time.time() - days * 86400
    rows = store.q("SELECT job_id, engine, model, started, input_tokens, output_tokens, cache_read, cache_write, cost FROM runs WHERE started>=?", (since,))
    proj = {}
    for r in store.q("SELECT ti.ref job, t.project p FROM thread_items ti JOIN threads t ON t.id=ti.thread WHERE ti.kind='job'"):
        proj[int(r["job"])] = r["p"] or ""
    parent = {int(r["id"]): r["parent"] for r in store.q("SELECT id, parent FROM jobs WHERE parent IS NOT NULL")}
    tot = {"runs": 0, "tokens": 0, "cost": 0.0}
    by_day, by_model, by_proj = {}, {}, {}

    def add(d, k, r, tok, extra=None):
        x = d.setdefault(k, dict({"runs": 0, "tokens": 0, "cost": 0.0}, **(extra or {})))
        x["runs"] += 1
        x["tokens"] += tok
        x["cost"] += float(r["cost"] or 0)
        return x

    for r in rows:
        tok = sum(int(r[k] or 0) for k in ("input_tokens", "output_tokens", "cache_read", "cache_write"))
        tot["runs"] += 1
        tot["tokens"] += tok
        tot["cost"] += float(r["cost"] or 0)
        add(by_day, time.strftime("%Y-%m-%d", time.localtime(r["started"] or 0)), r, tok)
        add(by_model, (r["engine"] or "?", r["model"] or "(기본)"), r, tok)
        jid = int(r["job_id"] or 0)
        root = parent.get(jid) or jid
        x = add(by_proj, proj.get(root, proj.get(jid, "")) or "", r, tok, {"jobs": set()})
        x["jobs"].add(root)
    rnd = lambda x: dict(x, cost=round(x["cost"], 4))
    return {"days": days, "total": rnd(tot),
            "by_day": [dict(rnd(v), day=k) for k, v in sorted(by_day.items())],
            "by_model": sorted((dict(rnd(v), engine=k[0], model=k[1]) for k, v in by_model.items()), key=lambda x: -x["tokens"]),
            "by_project": sorted((dict(rnd({k2: v2 for k2, v2 in v.items() if k2 != "jobs"}), project=k or "(프로젝트 없음)", jobs=len(v["jobs"]))
                                  for k, v in by_proj.items()), key=lambda x: -x["tokens"])}


# ------------------------------------------------------------ 밖 AI 세션 가져오기 (984)
HOME = os.path.expanduser("~")


def _claude_dir():
    return os.environ.get("PLOP_CLAUDE_PROJECTS") or os.path.join(HOME, ".claude", "projects")


def _codex_dir():
    return os.environ.get("PLOP_CODEX_SESSIONS") or os.path.join(HOME, ".codex", "sessions")


def _head(path, n=80):
    out = []
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            for i, ln in enumerate(f):
                if i >= n:
                    break
                try:
                    o = json.loads(ln)
                except ValueError:
                    continue
                if isinstance(o, dict):
                    out.append(o)
    except OSError:
        pass
    return out


def _text_of(content):
    if isinstance(content, str):
        return content
    if isinstance(content, list):
        return " ".join(str(c.get("text") or "") for c in content if isinstance(c, dict) and c.get("type") in ("text", "input_text"))
    return ""


def _claude_one(p):
    rows = _head(p)
    sid, cwd, title = os.path.basename(p)[:-6], "", ""
    for o in rows:
        cwd = cwd or o.get("cwd") or ""
        if o.get("type") == "summary" and o.get("summary"):
            title = title or o["summary"]
        if o.get("type") == "user" and not title:
            t = _text_of((o.get("message") or {}).get("content"))
            if t.strip() and not t.lstrip().startswith("<"):
                title = t
    return {"engine": "claude", "id": sid, "title": _short(title or "(제목 없음)", 80), "at": round(os.path.getmtime(p), 1), "folder": cwd, "path": p}


def _codex_one(p):
    rows = _head(p)
    sid, cwd, title = "", "", ""
    for o in rows:
        pl = o.get("payload") if isinstance(o.get("payload"), dict) else {}
        if o.get("type") == "session_meta":
            sid, cwd = pl.get("id") or sid, pl.get("cwd") or cwd
        if o.get("type") == "response_item" and pl.get("role") == "user" and not title:
            t = _text_of(pl.get("content"))
            if t.strip() and not t.lstrip().startswith("<"):
                title = t
    if not sid:
        return None
    return {"engine": "codex", "id": sid, "title": _short(title or "(제목 없음)", 80), "at": round(os.path.getmtime(p), 1), "folder": cwd, "path": p}


def sessions(limit=30):
    files = [("c", p) for p in glob.glob(os.path.join(_claude_dir(), "*", "*.jsonl"))]
    files += [("x", p) for p in glob.glob(os.path.join(_codex_dir(), "**", "rollout-*.jsonl"), recursive=True)]
    files.sort(key=lambda x: -os.path.getmtime(x[1]) if os.path.exists(x[1]) else 0)
    out = []
    for k, p in files[:limit * 2]:
        try:
            s = _claude_one(p) if k == "c" else _codex_one(p)
        except OSError:
            s = None
        if s:
            out.append(s)
        if len(out) >= limit:
            break
    return out


def _tail(path, n=12):
    """그 대화의 마지막 말 몇 개(넘김 파일에 붙일 것)."""
    said = []
    try:
        with open(path, encoding="utf-8", errors="replace") as f:
            for ln in f:
                try:
                    o = json.loads(ln)
                except ValueError:
                    continue
                if not isinstance(o, dict):
                    continue
                pl = o.get("payload") if isinstance(o.get("payload"), dict) else {}
                if o.get("type") in ("user", "assistant"):
                    t = _text_of((o.get("message") or {}).get("content"))
                    who = "사람" if o["type"] == "user" else "AI"
                elif o.get("type") == "response_item" and pl.get("role") in ("user", "assistant"):
                    t, who = _text_of(pl.get("content")), ("사람" if pl["role"] == "user" else "AI")
                else:
                    continue
                if t.strip() and not t.lstrip().startswith("<"):
                    said.append("%s: %s" % (who, _short(t, 600)))
                    said = said[-n:]
    except OSError:
        pass
    return "\n".join(said)


def import_session(store, engine, sid):
    import dispatch
    import worker as W
    s = next((x for x in sessions(200) if x["engine"] == engine and x["id"] == sid), None)
    if not s:
        return None
    wd = os.path.realpath(W.WORK_DIR)
    same = engine == "codex" or os.path.basename(os.path.dirname(s["path"])) == re.sub(r"[^A-Za-z0-9]", "-", wd)
    title = "가져온 대화: %s" % s["title"]
    raw = "%s 에서 하던 대화를 plop 에서 이어 가요. (%s · %s)" % ("Claude Code" if engine == "claude" else "Codex", s["folder"] or "-", s["id"])
    eid = store.add_entry(raw, "hub")
    jid = store.add_job(eid, raw, title[:80], "작업실", [{"t": "가져온 대화", "s": "d"}], status="done", body=raw)
    tail = _tail(s["path"])
    store.update_job(jid, quiet=True, engine=engine, session_id=s["id"] if same else None, summary=_short(tail.splitlines()[-1] if tail else s["title"], 300),
                     result_text=tail[-4000:] or None, finished=time.time(), step=4)
    if not same:
        import handoff
        handoff.write(W.DATA, jid, store.job(jid), "Claude Code" if engine == "claude" else "Codex", "", "import", tail_text=tail, work_dir=W.WORK_DIR)
    tid = dispatch.new_thread(store, title[:60])
    dispatch.attach(store, "job", jid, tid, at=time.time())
    store.note(jid, "밖 대화를 가져왔어요. %s" % ("이어 시키면 같은 대화를 이어 가요." if same else "폴더가 달라 넘김 파일을 들고 새 세션으로 이어 가요."), quiet=True)
    store.changed()
    return {"job": jid, "thread": tid, "resume": bool(same)}


# ------------------------------------------------------------ 주소
def _wrap(srv, pat, method, fn):
    for i, (p, m, f) in enumerate(srv.ROUTES):
        if p == pat and m == method:
            srv.ROUTES[i] = (p, m, (lambda orig: (lambda h, qs, *g: fn(orig, h, qs, *g)))(f))
            return True
    return False


def _loop():
    while True:
        try:
            refresh(SRV.STORE)
        except Exception as e:
            import sys
            sys.stderr.write("[hub] aiops models: %s %s\n" % (type(e).__name__, str(e)[:160]))
        time.sleep(float(os.environ.get("HUB_MODELS_EVERY") or 6 * 3600))


def install(srv):
    global SRV
    if conf().get("off"):
        return False
    SRV = srv
    Bad, store = srv.Bad, srv.STORE
    E = engines_mod()

    def known(name):
        if name not in E.confs():
            raise Bad(404, "그런 AI 는 없어요.")
        return name

    def r_models(h, qs):
        return listing(store)

    def r_refresh(h, qs):
        h.body()
        return refresh(store, force=True)

    def r_custom(h, qs):
        d = h.body()
        name, mid = str(d.get("engine") or ""), str(d.get("id") or "").strip()
        known(name)
        if not MODEL_ID.match(mid):
            raise Bad(400, "모델 이름은 글자·숫자·.-_:/[] 로 80자까지예요.")
        if d.get("on") is not False:
            why = try_model(name, mid)
            if why:
                raise Bad(400, why)
        set_custom(store, name, mid, d.get("on") is not False)
        return dict(listing(store), ok=True)

    def r_diag(h, qs, name):
        out = engine_diag(store, known(name))
        return out

    def r_run_get(h, qs, name):
        c = E.confs().get(known(name)) or {}
        eng = E.get(name)
        found = None
        try:
            found = eng.where() if eng and hasattr(eng, "where") else None
        except Exception:
            pass
        return {"cmd": c.get("bin"), "args_extra": c.get("args_extra") or [], "found": found}

    def r_run_set(h, qs, name):
        known(name)
        d = h.body()
        c = E.confs().get(name) or {}
        cmd = d.get("cmd", c.get("bin"))
        args = d.get("args_extra", c.get("args_extra") or [])
        why = check_run(cmd, args)
        if why:
            raise Bad(400, why)

        def put(cc):
            cc["bin"] = os.path.expanduser(cmd) if cmd else None
            cc["args_extra"] = list(args)
        try:
            _save_engine(name, put)
        except ValueError as e:
            raise Bad(400, "설정에 넣지 못했어요: %s" % e)
        return r_run_get(h, qs, name)

    def r_via(h, qs, name):
        known(name)
        d = h.body()
        typ = (E.confs().get(name) or {}).get("type")
        if typ not in VIA_VARS:
            raise Bad(400, "이 AI 는 다른 키로 돌리기를 아직 못 해요(Claude Code·Codex 만).")
        if d.get("on") is False:
            _save_engine(name, lambda cc: cc.pop("via", None))
            return {"ok": True, "via": None}
        import keybox
        key, base = str(d.get("key") or ""), str(d.get("base_url") or "").strip()
        if key not in keybox.names():
            raise Bad(400, "키 보관소에 그 이름의 키가 없어요.")
        if base and not re.match(r"^(https://[^\s/]+|http://(127\.0\.0\.1|localhost)(:\d+)?)(/[^\s]*)?$", base):
            raise Bad(400, "base_url 은 https:// 주소(또는 이 Mac 안의 http://127.0.0.1)여야 해요.")
        _save_engine(name, lambda cc: cc.__setitem__("via", {"key": key, "base_url": base or None}))
        return {"ok": True, "via": {"key": key, "base_url": base or None}}

    def trace_get(orig, h, qs, jid):
        out = orig(h, qs, jid)
        if isinstance(out, dict):
            v = scan(int(jid))
            out["sub"], out["ctx"] = v["sub"], v["ctx"]
        return out
    _wrap(srv, r"/jobs/(\d+)/trace", "GET", trace_get)

    def r_report(h, qs):
        try:
            days = int((qs.get("days") or ["7"])[0])
        except ValueError:
            days = 7
        if days not in (7, 30, 90):
            raise Bad(400, "days 는 7, 30, 90 가운데 하나예요.")
        return report(store, days)

    def r_sessions(h, qs):
        return {"sessions": [{k: v for k, v in s.items() if k != "path"} for s in sessions()]}

    def r_import(h, qs):
        d = h.body()
        if d.get("engine") not in ("claude", "codex") or not isinstance(d.get("id"), str):
            raise Bad(400, "engine(claude·codex)과 id 를 주세요.")
        out = import_session(store, d["engine"], d["id"])
        if not out:
            raise Bad(404, "이 Mac 의 최근 대화에서 그 id 를 찾지 못했어요.")
        return out

    srv.ROUTES += [(r"/models", "GET", r_models), (r"/models/refresh", "POST", r_refresh), (r"/models/custom", "POST", r_custom),
                   (r"/engines/([\w.-]+)/diag", "GET", r_diag), (r"/engines/([\w.-]+)/run", "GET", r_run_get),
                   (r"/engines/([\w.-]+)/run", "POST", r_run_set), (r"/engines/([\w.-]+)/via", "POST", r_via),
                   (r"/usage/report", "GET", r_report), (r"/import/sessions", "GET", r_sessions), (r"/import/session", "POST", r_import)]
    hooks.post(store, "state", _state, by="aiops")
    hooks.post(store, "finish_job", _finish, by="aiops")
    from engines import cli as ecli, claude_code, codex
    hooks.around(ecli.CliRun, "__init__", _cli_init, by="aiops")
    hooks.around(claude_code.ClaudeCode, "env", _env, by="aiops")
    hooks.around(codex.Codex, "env", _env, by="aiops")
    if os.environ.get("HUB_MODELS_REFRESH") != "0":
        threading.Thread(target=_loop, daemon=True, name="aiops-models").start()
    return True
