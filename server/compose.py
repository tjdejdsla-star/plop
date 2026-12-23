# -*- coding: utf-8 -*-
"""작성칸 손질 (compose2-1211, 대조 2차 04: 277·278·283·289·290·297·331·350).

이미 있던 것과 합친 모양:
  - 맡기는 길은 그대로 POST /capture. 여기서 더하는 칸: refs(@ 로 가리킨 것), when(일하는 중 보내기 방식).
  - 기다리는 일 줄 세우기는 Store.reorder, 그만두기는 이미 있는 /jobs/N/cancel. '먼저 끝나면 시작'은 jobs.after(미션과 같은 칸).
  - 갈래 치기는 새 줄 + 그 줄 맥락(dispatch.thread_context) + 원래 줄에 '여기서 갈라짐' 한 줄.
  - / 목록은 자주 쓰는 부탁 + 내 기능(addons) + 몇 가지 시작말. 같은 부탁을 세 번 하면 저장을 권한다(capture 답 suggest_snippet).

API
  GET  /snippets · POST /snippets {text, name?} · POST /snippets/<id>/delete · POST /snippets/decline {text}
  GET  /slash?q=&project=        → {"items": [{kind: snippet|addon|start, id, label, insert}]}
  GET  /mention?q=               → {"items": [{kind: project|thread|memo|file, id, label, sub?}]}
  POST /capture {..., refs: [{kind, id}], when: "now"|"after"|"stop"}   (server.py 가 이 모듈을 부른다)
  POST /jobs/<n>/edit {text}      기다리는 일 글 고치기(시작 전만)
  POST /jobs/<n>/now              기다리는 일 맨 앞으로
  POST /threads/<id>/fork {text, job?}   여기서 따로 해 보기 → {"ok", "thread", "parts"}
  POST /jobs/<n>/terminal         이 일 세션을 Mac 터미널에서 열기(claude --resume / codex resume)
"""
from __future__ import annotations
from contextlib import suppress

import oops  # c1-1210
import os, re, time
import shlex, subprocess
import hooks, rules

SNIP = "snippets"
SEEN = "snippets:seen"
MAX = 40
STARTS = [
    {"id": "schedule", "label": "예약 만들기", "insert": "매일 아침 7시에 "},
    {"id": "memo", "label": "메모로 담기", "insert": "메모해 둬: "},
    {"id": "remember", "label": "기억해 두기", "insert": "기억해 둬: "},
    {"id": "addon", "label": "내 기능 만들기", "insert": "에이전트 만들어 줘: "},
]


def _norm(t):
    return re.sub(r"[\s.,!?~·…\"'“”‘’()\[\]]+", "", str(t or "")).lower()


def snippets(store):
    return [x for x in (store.get(SNIP, None) or []) if isinstance(x, dict) and x.get("text")]


def add_snippet(store, text, name=None, project=None):
    t = str(text or "").strip()[:2000]
    if not t:
        raise ValueError("저장할 글이 없어요.")
    pj = " ".join(str(project or "").split())[:80]   # 513: 그 프로젝트에서만 보이는 부탁
    lst = [x for x in snippets(store) if not (_norm(x["text"]) == _norm(t) and (x.get("project") or "") == pj)]
    sid = "s%d" % int(time.time() * 1000)
    rec = {"id": sid, "text": t, "name": " ".join(str(name or "").split())[:30] or t.split("\n")[0][:30], "at": time.time()}
    if pj:
        rec["project"] = pj
    lst.insert(0, rec)
    store.set(SNIP, lst[:MAX])
    store.changed()
    return {"ok": True, "item": rec}


def del_snippet(store, sid):
    lst = snippets(store)
    if not any(x["id"] == sid for x in lst):
        raise KeyError(sid)
    store.set(SNIP, [x for x in lst if x["id"] != sid])
    store.changed()
    return {"ok": True}


def decline(store, text):
    seen = store.get(SEEN, None) or {}
    k = _norm(text)
    if k in seen:
        seen[k][0] = -999   # 다시 권하지 않는다
        store.set(SEEN, seen)
    return {"ok": True}


def note_capture(store, text):
    """같은 부탁(띄어쓰기·문장부호 무시)을 세 번 하면 한 번 권한다. → suggest 또는 None."""
    t = str(text or "").strip()
    k = _norm(t)
    if not (8 <= len(k) <= 300) or "\n- " in t:
        return None
    if any(_norm(x["text"]) == k for x in snippets(store)):
        return None
    seen = store.get(SEEN, None) or {}
    c = seen.get(k) or [0, 0, t]
    c = [int(c[0]) + 1, time.time(), t]
    seen[k] = c
    if len(seen) > 200:
        for kk in sorted(seen, key=lambda x: seen[x][1])[:len(seen) - 200]:
            seen.pop(kk, None)
    store.set(SEEN, seen)
    if c[0] == 3:
        return {"text": t, "say": "자주 하는 부탁이에요. 저장해 두면 / 에서 바로 골라요."}
    return None


def slash(store, q="", project=None):
    q = _norm(q)
    pj = str(project or "").strip()
    mine = [x for x in snippets(store) if pj and x.get("project") == pj]   # 513: 이 프로젝트 것 먼저, 남의 프로젝트 것은 안 보임
    rest = [x for x in snippets(store) if not x.get("project")]
    out = [dict({"kind": "snippet", "id": x["id"], "label": x["name"], "insert": x["text"]}, **({"project": pj} if x in mine else {}))
           for x in mine + rest]
    with oops.quiet():
        import addons
        for a in addons.load():
            if a.get("error") or not addons.is_on(store, a):
                continue
            nm = a.get("name") if isinstance(a.get("name"), str) else str(a.get("id") or "")
            say = a.get("say") if isinstance(a.get("say"), str) else nm
            out.append({"kind": "addon", "id": a.get("id"), "label": nm or str(a.get("id") or ""), "insert": (say or "") + " "})
    out += [dict(x, kind="start") for x in STARTS]
    if q:
        out = [x for x in out if q in _norm(x["label"]) or q in _norm(x.get("insert"))]
    return {"items": out[:30]}


def mention(store, q=""):
    qn = _norm(q)
    out = []
    for p in store.q("SELECT name, about FROM projects WHERE state!='hidden' ORDER BY updated DESC LIMIT 40"):
        out.append({"kind": "project", "id": p["name"], "label": p["name"], "sub": (p["about"] or "")[:40]})
    for t in store.q("SELECT id, title, project FROM threads WHERE state!='hidden' ORDER BY updated DESC LIMIT 40"):
        out.append({"kind": "thread", "id": t["id"], "label": t["title"] or "줄 %d" % t["id"], "sub": t["project"] or ""})
    with suppress(Exception):
        for m in store.q("SELECT id, title FROM memos WHERE archived=0 ORDER BY id DESC LIMIT 20"):
            out.append({"kind": "memo", "id": m["id"], "label": m["title"] or ""})
    seen = set()
    for r in store.q("SELECT id, title, path FROM jobs WHERE path IS NOT NULL AND path!='' ORDER BY id DESC LIMIT 60"):
        for pth in str(r["path"]).split("\n"):
            pth = pth.strip()
            if pth and pth not in seen and os.path.exists(os.path.expanduser(pth)):
                seen.add(pth)
                out.append({"kind": "file", "id": r["id"], "label": os.path.basename(pth.rstrip("/")), "sub": r["title"] or ""})
    if qn:
        out = [x for x in out if qn in _norm(x["label"]) or qn in _norm(x.get("sub"))]
    return {"items": out[:30]}


def refs_text(store, refs):
    """capture 의 refs → 지시문 끝에 붙일 '[가리킨 것]' 몇 줄(사람 눈엔 칩)."""
    lines = []
    for r in list(refs or [])[:8]:
        if not isinstance(r, dict):
            continue
        k, i = r.get("kind"), r.get("id")
        with oops.quiet():
            if k == "project":
                p = store.q("SELECT name, about FROM projects WHERE name=?", (str(i),))
                if p:
                    lines.append("- 프로젝트 %s: %s" % (p[0]["name"], (p[0]["about"] or "")[:120]))
                    with oops.quiet():   # auto3-1211(384) 프로젝트를 부르면 그 맥락(기억 한 장·폴더)도 함께
                        import memsheet
                        mem = [x.strip() for x in (memsheet.project_text(p[0]["name"]) or "").splitlines() if x.strip().startswith(("-", "*"))]
                        if mem:
                            lines.append("  기억: " + " / ".join(m.lstrip("-* ")[:80] for m in mem[:8]))
                        import projhome
                        ds = projhome.all_dirs(p[0]["name"])
                        if ds:
                            lines.append("  폴더: " + ", ".join(ds[:4]))
            elif k == "thread":
                t = store.q("SELECT id, title, project FROM threads WHERE id=?", (int(i),))
                if t:
                    import dispatch
                    j = dispatch.latest_done_job(store, t[0]["id"])
                    lines.append("- 줄 #%d %s%s" % (t[0]["id"], t[0]["title"] or "", (" (최근 결과: %s)" % (j.get("summary") or "")[:160]) if j else ""))
            elif k == "memo":
                m = store.q("SELECT title, summary note FROM memos WHERE id=?", (int(i),))
                if m:
                    lines.append("- 메모: %s %s" % (m[0]["title"] or "", (m[0]["note"] or "")[:160]))
            elif k == "file":
                j = store.q("SELECT id, title, path FROM jobs WHERE id=?", (int(i),))
                if j and j[0]["path"]:
                    lines.append("- 파일(일 #%d %s): %s" % (j[0]["id"], j[0]["title"] or "", str(j[0]["path"]).split("\n")[0]))
    return ("\n\n[사용자가 @ 로 가리킨 것]\n" + "\n".join(lines)) if lines else ""


def _thread_active(store, tid):
    return [r["id"] for r in store.q("SELECT j.id FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job' "
                                     "AND j.status IN ('planning','queued','running')", (int(tid),))]


def before_capture(store, worker, d):
    """when=stop: 그 줄의 돌던 일을 그만두고 새로. → 그만둔 일 번호들"""
    th = d.get("thread")
    if d.get("when") != "stop" or th is None or isinstance(th, bool):
        return []
    stopped = []
    for jid in _thread_active(store, th):
        with oops.quiet():
            if worker.cancel(jid):
                stopped.append(jid)
    return stopped


def after_capture(store, d, out, before_active):
    """when=after: 새 일은 그 줄에서 돌던 일이 끝난 뒤 시작."""
    if d.get("when") != "after" or not before_active:
        return
    ids = [p.get("id") for p in (out.get("parts") or []) if isinstance(p, dict) and isinstance(p.get("id"), int)]
    for jid in ids:
        if jid in before_active:
            continue
        store.x("UPDATE jobs SET after=? WHERE id=? AND status IN ('planning','queued')", (",".join(str(a) for a in before_active), jid))
    out["when"] = "after"


def edit_job(store, jid, text):
    j = store.job(int(jid))
    if not j:
        raise KeyError(jid)
    if j["status"] not in ("queued", "planning") or j.get("started"):
        raise ValueError("시작한 일은 고칠 수 없어요. 이어서 말하기로 알려 주세요.")
    t = str(text or "").strip()
    if not t:
        raise ValueError("글이 비어 있어요.")
    title = t.split("\n")[0][:60]
    with suppress(Exception):
        title = rules.clean_title(title) or title
    import worker as _w
    t, was, body = t[:20000], str(j.get("raw") or ""), str(j.get("body") or "")
    # 옛 글로 정리한 지시가 새 글과 함께 가지 않게 한다. plop 고치기 표시와 뒤에 들어온 요청은 남긴다
    body = (_w.PLOPFIX_TAG if body.startswith(_w.PLOPFIX_TAG) else "") + t + (body[body.index(_w.Worker.AMEND_HEAD):] if _w.Worker.AMEND_HEAD in body else "")
    store.x("UPDATE jobs SET raw=?, title=?, body=? WHERE id=?", (t, title, body, int(jid)))
    e = store.entry(j["entry_id"]) if j.get("entry_id") else None
    if e:   # 받은 글도 고친 대로. 한 글에서 나온 다른 일의 말은 그대로 둔다
        said, mark, att = str(e["text"] or "").partition(_w.ATT_MARK)
        alone = len(store.q("SELECT id FROM jobs WHERE entry_id=? AND status!='canceled'", (e["id"],))) < 2
        said = t if alone else (said.replace(was, t, 1) if was and was in said else said + "\n" + t)
        store.x("UPDATE entries SET text=? WHERE id=?", (said + mark + att, e["id"]))
    store.changed()
    return {"ok": True, "id": int(jid), "title": title}


def run_now(store, worker, jid):
    j = store.job(int(jid))
    if not j:
        raise KeyError(jid)
    if j["status"] != "queued":
        raise ValueError("기다리는 일만 앞으로 옮길 수 있어요.")
    store.reorder([int(jid)])
    with suppress(Exception):
        worker.wake.set()
    return {"ok": True, "id": int(jid)}


def fork(store, worker, tid, text, job=None):
    import dispatch
    t = dispatch.thread(store, int(tid))
    if not t:
        raise KeyError(tid)
    text = str(text or "").strip()
    if not text:
        raise ValueError("어떻게 다르게 해 볼지 적어 주세요.")
    ctx = dispatch.thread_context(store, t["id"], guide=False)
    ctx = ctx.replace("[지금 대화 중인 줄(결과 화면)]", "[갈라 나온 줄의 맥락: 아래 흐름에서 여기부터 다르게 해 본다]")
    if job:
        ctx += "\n- 갈라진 자리: 일 #%d" % int(job)
    new = dispatch.new_thread(store, ("갈래 · " + (t.get("title") or ""))[:40], t.get("project"))
    out = worker.capture(text + ctx, "hub", "task", None)
    dispatch.bind_capture(store, new, out)
    with oops.quiet():   # 원래 줄에 한 줄
        tk = store.add_talk("hub", "여기서 갈라져 새 줄에서 다르게 해 봐요: %s" % text[:80])
        if isinstance(tk, int):
            dispatch.attach(store, "talk", tk, t["id"])
    store.changed()
    return {"ok": True, "thread": new, "parts": out.get("parts") or []}


def terminal(store, jid, opener=None):
    j = store.job(int(jid))
    if not j:
        raise KeyError(jid)
    sid = str(j.get("session_id") or "")
    if not re.match(r"^[A-Za-z0-9-]{8,80}$", sid):
        raise ValueError("이 일에는 이어 열 세션이 없어요.")
    eng = str(j.get("engine") or "")
    import engines
    c = engines.confs().get(eng) or {}
    typ = c.get("type")
    if typ == "claude_code":
        cmd = ["claude", "--resume", sid]
    elif typ == "codex":
        cmd = ["codex", "resume", sid]
    else:
        raise ValueError("이 AI 는 터미널에서 이어 열 수 없어요.")
    cwd = ""
    with suppress(Exception):
        import worksite
        ss = worksite.open_sites(int(jid))
        cwd = ss[0]["dir"] if ss else ""
    if not cwd:
        import worker as _w
        cwd = getattr(_w, "WORK_DIR", "") or os.path.expanduser("~")
    line = "cd %s && %s" % (shlex.quote(cwd), " ".join(shlex.quote(x) for x in cmd))
    if opener:
        opener(line)
    else:
        import diag
        d = os.path.join(diag._data(), "run")
        os.makedirs(d, exist_ok=True)
        p = os.path.join(d, "plop-이어열기.command")
        with open(p, "w", encoding="utf-8") as f:
            f.write("#!/bin/bash\n# plop 일 #%d 의 세션을 이어 열어요.\n%s\n" % (int(jid), line))
        os.chmod(p, 0o700)
        subprocess.Popen(["/usr/bin/open", "-a", "Terminal", p], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return {"ok": True, "cmd": line}


def install(srv):
    store, Bad, worker = srv.STORE, srv.Bad, srv.WORKER

    def cap_post(out, text=None, *a, **k):
        with oops.quiet():
            if isinstance(out, dict) and text:
                s = note_capture(store, text)
                if s:
                    out["suggest_snippet"] = s
        return out
    hooks.post(worker, "capture", cap_post, by="compose")

    def g(fn):
        def r(h, qs, *a):
            try:
                return fn(h, qs, *a)
            except KeyError:
                raise Bad(404, "찾지 못했어요.")
            except ValueError as e:
                raise Bad(400, str(e))
        return r

    b = lambda h: h.body() or {}
    q1 = lambda qs: (qs.get("q") or [""])[0]
    srv.ROUTES += [
        (r"/snippets", "GET", lambda h, qs, *a: {"items": snippets(store)}),
        (r"/snippets", "POST", g(lambda h, qs: add_snippet(store, b(h).get("text"), b(h).get("name"), b(h).get("project")))),
        (r"/snippets/decline", "POST", g(lambda h, qs: decline(store, b(h).get("text")))),
        (r"/snippets/([A-Za-z0-9]+)/delete", "POST", g(lambda h, qs, sid: del_snippet(store, sid))),
        (r"/slash", "GET", lambda h, qs, *a: slash(store, q1(qs), (qs.get("project") or [""])[0])),
        (r"/mention", "GET", lambda h, qs, *a: mention(store, q1(qs))),
        (r"/jobs/(\d+)/edit", "POST", g(lambda h, qs, j: edit_job(store, j, b(h).get("text")))),
        (r"/jobs/(\d+)/now", "POST", g(lambda h, qs, j: run_now(store, worker, j))),
        (r"/jobs/(\d+)/terminal", "POST", g(lambda h, qs, j: terminal(store, j))),
        (r"/threads/(\d+)/fork", "POST", g(lambda h, qs, t: fork(store, worker, t, b(h).get("text"), b(h).get("job")))),
    ]
    return True
