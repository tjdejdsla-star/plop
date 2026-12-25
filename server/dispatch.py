# -*- coding: utf-8 -*-
"""한 줄 나누기 (2026-12-01 사용자 "가운데에 쓰면 프로젝트로, 프로젝트는 줄로, 줄 안에서 모델까지 알아서").

화면 말로는 "프로젝트"와 그 안의 "줄"(한 갈래의 대화와 일). 코드에서는 projects·threads.
- 프로젝트: 이름(= jobs.topic, 아이폰이 이 이름으로 묶음), 목적 한 줄, state on|maybe.
  한 번으로 끝날 일은 프로젝트 없이 두고(사용자 결정 oneoff=loose), 나누는 AI 가 처음 짓는 이름은 '후보'(maybe)로 두었다가
  같은 갈래가 다시 오면 그때 프로젝트(on)로 올리고 앞의 줄도 함께 옮긴다.
- 줄(threads): 한 갈래의 대화와 일이 이어지는 자리. 새 일은 나누는 AI(plan.md 의 line)가 열린 줄에 잇거나 새로 연다.
  대화만 오간 말은 뒤에서 가벼운 AI 한 번으로 묶는다(여러 말을 한꺼번에, 기다리지 않음).
- 단계별 AI: 줄 안의 일마다 실제로 돈 기록(runs)을 단계로 보여 준다(나누기·하기·검토·보고 다듬기…). 고르는 것은 지금처럼 route.py.

낱말 규칙을 두지 않는다. 판단은 AI 가 쓴 자리·앞 대화·프로젝트 카드·열린 줄·사람이 옮긴 예를 보고 한다.
없거나 잘못돼도 plop 은 예전처럼 돈다(worker 는 try 로 부르고, 실패하면 예전 주제 이름표만 쓴다).

API
  GET  /threads?project=이름&limit=30   줄 목록(새것부터). project="-" 면 프로젝트 없는 줄
  GET  /threads/<id>                    줄 하나: 대화와 일이 시간 순으로, 일마다 단계별 AI
  POST /threads/<id>/move {"project": "이름"|""}   다른 프로젝트로 옮김(예시로 기억)
  POST /threads/<id>/rename {"title": "..."}
  GET  /projects/cards                  프로젝트 카드(목적, 최근 줄, 후보)
"""
from __future__ import annotations
from contextlib import suppress

import app_receipts
import thread_read
import timeline_read
import once
import oops  # c1-1210
import route
import codex_display
import json, os, re, sys, threading, time
import config, config as _cfg

SCHEMA = """
CREATE TABLE IF NOT EXISTS projects(name TEXT PRIMARY KEY, about TEXT, state TEXT DEFAULT 'on', created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref));
CREATE INDEX IF NOT EXISTS thread_items_t ON thread_items(thread);
"""
MOVES = "dispatch_moves"
BOOT = "dispatch_boot"
OPEN_DAYS = 10          # 이만큼 안 건드린 줄은 프로젝트 카드·열린 줄 목록에서 빠진다(지우지는 않음)
LINES_N = 30
TALK_BATCH = 6
NAME_MAX = 32
ABOUT_MAX = 298         # 플롭-499 Skill++ 설명 상한(298자)

_lock = threading.RLock()   # 12-10 멈춤 고침: 늘 store.lock 을 먼저 잡고 이것을 잡는다(worker._plan 은 store.lock 을 쥔 채 on_item 을 부름, 거꾸로 잡으면 서로 기다려 서버가 멈춤)


def conf():   # 설정 칸 읽기는 config.part 하나로
    return config.part("dispatch")


def ensure(store):
    with store.lock:
        store.db.executescript(SCHEMA)
        cols = {r[1] for r in store.db.execute("PRAGMA table_info(projects)").fetchall()}
        for col in ("raw_name", "raw_about", "body"):
            if col not in cols:
                store.db.execute("ALTER TABLE projects ADD COLUMN %s TEXT" % col)
        if "pinned" not in cols:   # lines2-1211 고정·보관·메모 (lineopt.py)
            store.db.execute("ALTER TABLE projects ADD COLUMN pinned REAL")
        tcols = {r[1] for r in store.db.execute("PRAGMA table_info(threads)").fetchall()}
        for col, kind in (("pinned", "REAL"), ("archived_at", "REAL"), ("memo", "TEXT"), ("later_until", "REAL"), ("origin", "TEXT")):
            if col not in tcols:
                store.db.execute("ALTER TABLE threads ADD COLUMN %s %s" % (col, kind))


def clean_name(s):
    return " ".join(str(s or "").split()).strip(" []「」\"'")[:NAME_MAX]


def _key(s):
    return re.sub(r"\s+", "", str(s or "")).lower()


def _ago(t):
    if not t:
        return ""
    d = max(0, time.time() - float(t))
    if d < 3600:
        return "%d분 전" % max(1, d // 60)
    if d < 86400:
        return "%d시간 전" % (d // 3600)
    return "%d일 전" % (d // 86400)


# ------------------------------------------------------------ 프로젝트
# 1.16.13 같은 대상은 한 프로젝트: 이름 끝의 "하는 일의 종류"는 떼고 대상 이름으로 견준다("플롭 고치기" = "플롭", "SHOP 디자인" = "SHOP")
KIND_WORDS = ("고치기", "고침", "수정", "작업", "개발", "디자인", "개선", "손보기", "다듬기", "프로젝트")


def target_name(s):
    """프로젝트 이름에서 끝에 붙은 하는 일의 종류를 뗀 대상 이름. 떼고 나서 두 글자가 안 되면 그대로."""
    name = clean_name(s)
    words = name.split(" ") if name else []
    while len(words) > 1 and words[-1] in KIND_WORDS:
        words.pop()
    if len(words) == 1:
        for k in KIND_WORDS:
            w = words[0]
            if w.endswith(k) and len(w) - len(k) >= 2:
                words[0] = w[:-len(k)]
                break
    return " ".join(words)


def target_key(s):
    return _key(target_name(s))


def project_row(store, name):
    if not name:
        return None
    rows = [dict(r) for r in store.q("SELECT * FROM projects")]
    k = _key(name)
    hit = next((r for r in rows if _key(r["name"]) == k), None)
    if hit:
        return hit
    tk = target_key(name)
    same = [r for r in rows if tk and target_key(r["name"]) == tk]   # 같은 대상의 다른 이름
    if same:
        same.sort(key=lambda r: (r["state"] != "on", _key(r["name"]) != tk, -(r.get("updated") or 0)))
        return same[0]
    # 플롭-499: 한정어가 붙어 정제된 프로젝트도 정제 전 이름(raw_name)으로 찾아 같은 갈래가 중복 생성되지 않게 한다
    raw_same = [r for r in rows if r.get("raw_name") and (_key(r["raw_name"]) == k or (tk and target_key(r["raw_name"]) == tk))]
    if raw_same:
        raw_same.sort(key=lambda r: (r["state"] != "on", _key(r["raw_name"]) != k, -(r.get("updated") or 0)))
        return raw_same[0]
    return None


def merge_similar(store):
    """같은 대상인데 이름이 달라 갈라진 프로젝트를 하나로. 대상 이름 그대로인 것(없으면 일이 많은 것)으로 모은다."""
    rows = [dict(r) for r in store.q("SELECT * FROM projects")]
    groups = {}
    for r in rows:
        groups.setdefault(target_key(r["name"]), []).append(r)
    merged = []
    for tk, rs in groups.items():
        if not tk or len(rs) < 2:
            continue
        def weight(r):
            n = store.q("SELECT COUNT(*) n FROM jobs WHERE topic=?", (r["name"],))[0]["n"]
            return (_key(r["name"]) == tk, r["state"] == "on", n)
        rs.sort(key=weight, reverse=True)
        to = rs[0]
        for r in rs[1:]:
            with store.lock:
                store.db.execute("UPDATE jobs SET topic=? WHERE topic=?", (to["name"], r["name"]))
                store.db.execute("UPDATE done SET topic=? WHERE topic=?", (to["name"], r["name"]))
            store.x("UPDATE threads SET project=? WHERE project=?", (to["name"], r["name"]))
            store.x("UPDATE threads SET cand=NULL, project=? WHERE cand=?", (to["name"], r["name"]))
            if r.get("about") and not to.get("about"):
                store.x("UPDATE projects SET about=? WHERE name=?", (r["about"], to["name"]))
                to["about"] = r["about"]
            store.x("UPDATE projects SET state='on', updated=MAX(IFNULL(updated,0), ?) WHERE name=?", (r.get("updated") or 0, to["name"]))
            store.x("DELETE FROM projects WHERE name=?", (r["name"],))
            merged.append((r["name"], to["name"]))
    names = {r["name"] for r in store.q("SELECT name FROM projects")}
    for r in store.q("SELECT DISTINCT topic FROM jobs WHERE topic IS NOT NULL AND topic!='' AND created>?", (time.time() - 30 * 86400,)):
        if r["topic"] in names:
            continue
        p = project_row(store, r["topic"])   # 프로젝트 없이 다른 이름표만 남은 일(예: 따로 붙은 '플롭 고치기')도 그 프로젝트 이름으로
        if p and target_key(p["name"]) == target_key(r["topic"]):
            with store.lock:
                store.db.execute("UPDATE jobs SET topic=? WHERE topic=?", (p["name"], r["topic"]))
                store.db.execute("UPDATE done SET topic=? WHERE topic=?", (p["name"], r["topic"]))
            merged.append((r["topic"], p["name"]))
    if merged:
        log = list(store.get("dispatch_merged") or [])
        log += [{"from": a, "to": b, "at": time.time()} for a, b in merged]
        store.set("dispatch_merged", log[-40:])
        store.changed()
    return merged


def _project_history(store, exclude=None):
    """플롭-499: Skill++ 정제용 기존 프로젝트 원본 기록(H_{t-1}). 정제본이 아닌 원본(raw_name, raw_about, body)을 읽는다."""
    ensure(store)
    out = []
    ex_k = _key(exclude) if exclude else ""
    for r in store.q("SELECT name, about, raw_name, raw_about, body FROM projects ORDER BY created ASC, name ASC"):
        d = dict(r)
        if ex_k and _key(d["name"]) == ex_k:
            continue
        raw_name = d.get("raw_name") or d["name"]
        raw_about = d.get("raw_about") or d.get("about") or auto_about(store, d["name"])
        out.append({
            "name": d["name"],
            "raw_name": raw_name,
            "raw_desc": raw_about or "",
            "body": d.get("body") or "",
        })
    return out


def _refine_project(store, base_name, about, body=None, exclude=None):
    """플롭-499: 새 프로젝트 이름·설명을 기존 원본 기록 대비로 Skill++ 자동 정제.
    기존 항목이 없거나 설명·본문이 모두 비어 있으면 그대로 둔다."""
    raw_name = clean_name(base_name)
    raw_about = " ".join(str(about or "").split()).strip()
    raw_body = str(body or "").strip()[:1600]
    hist = _project_history(store, exclude=exclude)
    if not hist or (not raw_about and not raw_body):
        return raw_name, (raw_about[:ABOUT_MAX] if raw_about else None), raw_name, raw_about, raw_body, None
    try:
        import skillrefine
        res = skillrefine.refine(
            raw_name, raw_about, raw_body,
            existing=hist, max_name=NAME_MAX, desc_max=ABOUT_MAX, kind="project",
        )
        return (
            clean_name(res["name"]) or raw_name,
            (res["desc"][:ABOUT_MAX] if res.get("desc") else None),
            res["raw_name"],
            res["raw_desc"],
            raw_body,
            res,
        )
    except Exception:
        return raw_name, (raw_about[:ABOUT_MAX] if raw_about else None), raw_name, raw_about, raw_body, None


def touch_project(store, name, state="on", about=None, body=None, refine=True):
    ensure(store)
    now = time.time()
    p = project_row(store, name)
    if p:
        sets, args = ["updated=?"], [now]
        if state == "on" and p["state"] != "on":
            sets.append("state='on'")
        if about and not p.get("about"):
            if refine:
                _, ref_about, _, raw_ab, raw_bd, _ = _refine_project(store, p["name"], about, body=body, exclude=p["name"])
                sets += ["about=?", "raw_about=?"]
                args += [ref_about or str(about)[:ABOUT_MAX], raw_ab]
                if raw_bd and not p.get("body"):
                    sets.append("body=?")
                    args.append(raw_bd)
            else:
                sets.append("about=?")
                args.append(str(about)[:ABOUT_MAX])
        store.x("UPDATE projects SET %s WHERE name=?" % ",".join(sets), tuple(args) + (p["name"],))
        return p["name"]
    base = target_name(name) or clean_name(name)   # 1.16.13 새 프로젝트는 대상 이름으로
    if refine:
        final_name, final_about, raw_name, raw_about, raw_body, _ = _refine_project(store, base, about, body=body)
    else:
        final_name, final_about = base, (str(about)[:ABOUT_MAX] if about else None)
        raw_name, raw_about, raw_body = base, (str(about or "").strip()), str(body or "").strip()[:1600]
    store.x("INSERT INTO projects(name,about,state,created,updated,raw_name,raw_about,body) VALUES(?,?,?,?,?,?,?,?)",
            (final_name, final_about, state, now, now, raw_name, raw_about or None, raw_body or None))
    return final_name


def add_project(store, name, about="", body="", state="on"):
    """플롭-499: 새 프로젝트를 기존 원본 기록과 비교·정제해 새로 등록한다.
    기존 항목과 이름이 겹쳐도 기존 항목은 건드리지 않고 본문 근거 한정어를 붙여 구분한다."""
    ensure(store)
    base = target_name(name) or clean_name(name)
    if not base:
        raise ValueError("프로젝트 이름이 비어 있어요.")
    now = time.time()
    with store.lock, _lock:
        final_name, final_about, raw_name, raw_about, raw_body, meta = _refine_project(store, base, about, body=body)
        if store.q("SELECT 1 FROM projects WHERE name=?", (final_name,)):
            raise ValueError("이미 같은 이름의 프로젝트가 있어요: %s" % final_name)
        store.x("INSERT INTO projects(name,about,state,created,updated,raw_name,raw_about,body) VALUES(?,?,?,?,?,?,?,?)",
                (final_name, final_about, state if state in ("on", "maybe") else "on", now, now, raw_name, raw_about or None, raw_body or None))
        store.changed()
        return {
            "name": final_name,
            "about": final_about or "",
            "state": state if state in ("on", "maybe") else "on",
            "raw_name": raw_name,
            "raw_about": raw_about,
            "refinement": meta,
        }


def auto_about(store, name):
    """목적을 아직 모르는 프로젝트(예전 주제 이름표)는 최근 일 제목으로 갈래를 보여 준다(AI 를 부르지 않음)."""
    rows = store.q("SELECT title FROM jobs WHERE topic=? AND IFNULL(kind,'') IN ('','project','quick') AND parent IS NULL ORDER BY id DESC LIMIT 4", (name,))
    t = [str(r["title"] or "")[:24] for r in rows if r["title"]]
    return ("최근: " + ", ".join(t)) if t else ""


def bootstrap(store):
    """처음 한 번: 예전 주제 이름표를 프로젝트로, 최근 2주 일을 줄 하나씩으로."""
    if store.get(BOOT):
        return
    now = time.time()
    with store.lock:
        for r in store.q("SELECT topic, MIN(created) c, MAX(created) u FROM jobs WHERE topic IS NOT NULL AND topic!='' GROUP BY topic"):
            if not project_row(store, r["topic"]):
                store.x("INSERT INTO projects(name,about,state,created,updated) VALUES(?,NULL,'on',?,?)", (r["topic"], r["c"] or now, r["u"] or now))
        for j in store.q("SELECT id, title, topic, created, finished, status FROM jobs WHERE created>? AND parent IS NULL "
                         "AND IFNULL(kind,'') IN ('','project','quick') AND status!='canceled' ORDER BY id", (now - 14 * 86400,)):
            if mapped(store, "job", j["id"]):
                continue
            tid = store.x("INSERT INTO threads(project,title,state,created,updated) VALUES(?,?,?,?,?)",
                          (j["topic"] or None, _plop_title(j["title"]), "open", j["created"] or now, j["finished"] or j["created"] or now))
            attach(store, "job", j["id"], tid, at=j["created"])
    fix_updated(store)
    store.set(BOOT, {"at": now})


def hide_empty(store):
    """합쳐져 거둔 일만 든 줄(대화 없음)은 숨긴다. "앞 일 #N 에 반영"이면 그 일은 #N 의 줄로 옮긴다."""
    for r in store.q("SELECT i.ref, i.thread, j.error FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND j.status='canceled' "
                     "AND j.summary IS NULL AND j.path IS NULL AND IFNULL(j.error,'') LIKE '%#%' AND j.created>?", (time.time() - 3 * 86400,)):
        m = re.search(r"#(\d+)", r["error"] or "")
        to = mapped(store, "job", int(m.group(1))) if m else None
        if to and to != r["thread"]:
            store.x("UPDATE thread_items SET thread=? WHERE kind='job' AND ref=?", (to, r["ref"]))
    store.x("UPDATE threads SET state='hidden' WHERE state!='hidden' AND NOT EXISTS (SELECT 1 FROM thread_items i WHERE i.thread=threads.id AND i.kind='talk') "
            "AND NOT EXISTS (SELECT 1 FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=threads.id AND i.kind='job' "
            "AND NOT (j.status='canceled' AND j.summary IS NULL AND j.path IS NULL))")


def fix_updated(store):
    """줄의 마지막 움직임 = 든 것 가운데 가장 늦은 때(일은 끝난 때까지)."""
    store.x("UPDATE threads SET updated=(SELECT MAX(MAX(i.at, IFNULL(j.finished, 0), IFNULL(j.started, 0))) FROM thread_items i "
            "LEFT JOIN jobs j ON i.kind='job' AND j.id=i.ref WHERE i.thread=threads.id) WHERE EXISTS (SELECT 1 FROM thread_items i WHERE i.thread=threads.id)")


def _sync_thread_topics(store, tid, proj):
    """plopfix-311: 한 줄에 속한 일(jobs)과 끝낸 일(done)의 topic 을 그 줄의 프로젝트와 늘 맞춘다."""
    store.x("UPDATE jobs SET topic=? WHERE id IN (SELECT ref FROM thread_items WHERE kind='job' AND thread=?)", (proj, int(tid)))
    store.x("UPDATE done SET topic=? WHERE job_id IN (SELECT ref FROM thread_items WHERE kind='job' AND thread=?)", (proj, int(tid)))


def sync_topics(store):
    """plopfix-311: 열린 줄의 project 와 어긋난 jobs.topic·done.topic 을 줄의 project 로 맞춘다."""
    with store.lock:
        c1 = store.db.execute(
            "UPDATE jobs SET topic=(SELECT t.project FROM thread_items i JOIN threads t ON t.id=i.thread "
            "WHERE i.kind='job' AND i.ref=jobs.id AND t.state!='hidden' LIMIT 1) "
            "WHERE EXISTS (SELECT 1 FROM thread_items i JOIN threads t ON t.id=i.thread "
            "WHERE i.kind='job' AND i.ref=jobs.id AND t.state!='hidden' AND IFNULL(jobs.topic,'')!=IFNULL(t.project,''))"
        ).rowcount
        c2 = store.db.execute(
            "UPDATE done SET topic=(SELECT t.project FROM thread_items i JOIN threads t ON t.id=i.thread "
            "WHERE i.kind='job' AND i.ref=done.job_id AND t.state!='hidden' LIMIT 1) "
            "WHERE done.job_id IS NOT NULL AND EXISTS (SELECT 1 FROM thread_items i JOIN threads t ON t.id=i.thread "
            "WHERE i.kind='job' AND i.ref=done.job_id AND t.state!='hidden' AND IFNULL(done.topic,'')!=IFNULL(t.project,''))"
        ).rowcount
        store.db.commit()
    if c1 or c2:
        store.changed()
    return c1 + c2


# ------------------------------------------------------------ 줄
def mapped(store, kind, ref):
    r = store.q("SELECT thread FROM thread_items WHERE kind=? AND ref=?", (kind, int(ref)))
    return r[0]["thread"] if r else None


# 첫 기록과 함께 저장된 접수 안내(같은 요청의 0.001초 뒤)는 기존 대화의 일 접수 근거다.
# 나중에 옮겨 온 항목의 원래 시각은 더 이를 수 있으므로, 처음 연결된 기록은 rowid로 찾는다.
FIRST_THREAD_KIND = """
    SELECT CASE WHEN first.kind='talk' AND EXISTS (
        SELECT 1 FROM thread_items i JOIN talk a ON i.kind='talk' AND a.id=i.ref
        WHERE i.thread=first.thread AND i.rowid>first.rowid AND ABS(i.at-first.at-0.001)<0.00001
        AND CASE WHEN json_valid(a.extra) THEN json_extract(a.extra, '$.trace.to') END='task'
    ) THEN 'job' ELSE first.kind END
    FROM thread_items first WHERE first.thread=threads.id AND first.kind IN ('job','talk')
    ORDER BY first.rowid LIMIT 1
"""


def attach(store, kind, ref, thread, at=None):
    store.x("INSERT INTO thread_items(kind,ref,thread,at) VALUES(?,?,?,?) ON CONFLICT(kind,ref) DO UPDATE SET thread=excluded.thread",
            (kind, int(ref), int(thread), at or time.time()))
    store.x(f"UPDATE threads SET origin=COALESCE(origin, ({FIRST_THREAD_KIND})), "
            "updated=MAX(IFNULL(updated,0), ?), state='open'%s WHERE id=?" % ("" if at else ", archived_at=NULL"),
            (at or time.time(), int(thread)))   # 옛 일을 넣을 땐 그때로 · lines2-1211 새 것이 붙으면 보관함에서 꺼냄
    if kind == "talk" and hasattr(store, "talk_thread"):   # talkthread-1203: 말풍선이 줄에 붙은 것을 바로 알린다
        with oops.quiet():
            th = store.talk_thread(int(ref))
            if th:
                store.emit("talk_thread", {"id": int(ref), "thread": th})


def _plop_title(t):
    try:
        import flow
        return flow.plop_word(t)[:40]
    except Exception:
        return str(t or "")[:40]


def new_thread(store, title, project=None, cand=None, *, origin=None):
    now = time.time()
    title = _plop_title(title)   # words3-1211 제목의 '플롭' → 'plop'
    return store.x("INSERT INTO threads(project,cand,title,state,created,updated,origin) VALUES(?,?,?,?,?,?,?)",
                   (project or None, cand or None, str(title or "")[:40], "open", now, now, origin))


def thread(store, tid):
    r = store.q("SELECT * FROM threads WHERE id=?", (int(tid),))
    return dict(r[0]) if r else None


def _latest_job(store, tid):
    r = store.q("SELECT j.* FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job' "
                "AND NOT (j.status='canceled' AND j.summary IS NULL AND j.path IS NULL) "
                "ORDER BY (j.status='running') DESC, (j.status IN ('planning','queued')) DESC, j.id DESC LIMIT 1", (int(tid),))
    return dict(r[0]) if r else None


def latest_done_job(store, tid):
    """plopfix-312: 이 줄의 가장 최근 끝난 일(결과가 있는 일). 진행 중인 일이 맨 앞이면 None."""
    j = _latest_job(store, tid)
    if not j:
        return None
    if j.get("status") in ("running", "planning", "queued"):
        return None
    if j.get("status") == "done" or j.get("summary") or j.get("path"):
        return j
    return None


def thread_context(store, tid, exclude_reply=None, exclude_me=None, limit=8, guide=True):
    """plopfix-312: 스레드(결과 화면) 안에서 보낸 대화에 이 줄의 제목·프로젝트·앞선 흐름을 붙여 준다.
    guide: 이 줄에서 온 말을 어떻게 가를지도 적는다 (끝난 일을 놓고 하는 말이면 talkabout.context_text 가 적는다)."""
    t = thread(store, int(tid))
    if not t or t.get("state") == "hidden":
        return ""
    items = thread_items(store, t["id"])
    lines = ["", "", "[지금 대화 중인 줄(결과 화면)]",
             "- 제목: %s" % (t.get("title") or "줄 #%d" % t["id"])]
    if t.get("project"):
        lines.append("- 프로젝트: %s" % t["project"])
    if t.get("memo"):   # lines2-1211
        lines.append("- 사용자가 이 줄에 적어 둔 메모: %s" % t["memo"])
    recent = []
    for it in items:
        if it.get("kind") == "talk" and not it.get("relay"):
            if exclude_reply is not None and it.get("id") == exclude_reply:
                continue
            if exclude_me is not None and it.get("id") == exclude_me:
                continue
            txt = " ".join(str(it.get("text") or "").split())
            if not txt:
                continue
            who = "사용자" if it.get("who") == "me" else "플롭"
            recent.append("  %s: %s" % (who, txt[:260]))
        elif it.get("kind") == "job":
            st = {"done": "끝남", "running": "하는 중", "planning": "나누는 중",
                  "queued": "기다림", "failed": "멈춤", "canceled": "그만둠"}.get(it.get("status"), it.get("status") or "")
            sm = " ".join(str(it.get("summary") or "").split())[:200]
            recent.append("  [일 #%s · %s] %s%s" % (it.get("id"), st, it.get("title") or "", (" — " + sm) if sm else ""))
    if recent:
        lines.append("- 이 줄의 앞선 흐름:")
        lines.extend(recent[-limit:])
    if guide:
        from talkabout import APART_GUIDE
        lines.append("사용자가 이 줄의 입력창에서 말을 걸었다. 이 줄의 일과 결과에 대한 물음은 위 맥락으로 답하고, 앞선 일과 상관없는 이야기에도 여느 때처럼 답한다. "
                     "고치거나 새로 만들거나 실행해 달라는 말이면 [가르기]대로 넘긴다. 이미 그렇게 되어 있는 것이 분명하면 넘기지 않고 근거를 알려 준다. "
                     + APART_GUIDE.replace("{here}", "이 줄"))
    return "\n".join(lines)


def amended(store, old, new):
    """뒤 일(new)을 앞 일(old)에 합쳤을 때: 같은 스레드에서 한 말에 이미 답했으면 그 답이 앞 일을 가리키게 한다.
    하던 일의 진행 줄이 그 말 아래로 온다(talkreply.place_steps). 그렇게 했으면 True."""
    tid = mapped(store, "job", int(old))
    for r in store.q("SELECT t.id, t.extra FROM talk t JOIN thread_items i ON i.kind='talk' AND i.ref=t.id "
                     "WHERE i.thread=? AND t.role!='me' AND t.extra LIKE '%\"then\"%' ORDER BY t.id DESC LIMIT 5", (tid,)) if tid else ():
        extra = timeline_read.extra_fields(r["extra"])
        if int(new) in timeline_read.job_refs(extra, ("then",)):
            store.x("UPDATE talk SET extra=? WHERE id=?", (json.dumps(dict(extra, then={"jobs": []}, amends=int(old)), ensure_ascii=False), r["id"]))
            return True
    return False


def touch_job_thread(store, jid):
    """plopfix-312: 일이 다시 돌거나 이어질 때 소속 줄의 updated 를 즉시 끌어올려 서랍·목록과 어긋나지 않게 한다."""
    tid = mapped(store, "job", int(jid))
    if tid:
        store.x("UPDATE threads SET updated=MAX(IFNULL(updated,0), ?), state='open' WHERE id=?", (time.time(), int(tid)))
    return tid


def bind_capture(store, tid, out):
    """plopfix-312: 스레드 안에서 보낸 말(대화·일·흔적)을 전송 즉시 그 스레드에 묶는다."""
    ensure(store)
    try:
        tid = int(tid)
    except (TypeError, ValueError):
        return None
    t = thread(store, tid)
    if not t or t.get("state") == "hidden" or not isinstance(out, dict):
        return None
    now = time.time()
    proj = t.get("project") or None
    changed = False
    tk = out.get("talk") if isinstance(out.get("talk"), dict) else {}
    rt = out.get("route") if isinstance(out.get("route"), dict) else {}
    me_id = tk.get("id") if tk.get("id") is not None else rt.get("me_id")
    reply_id = tk.get("reply_id")
    trace_id = rt.get("trace_id")
    jobs = [(idx, p) for idx, p in enumerate(out.get("parts") or [])
            if isinstance(p, dict) and not p.get("mine") and isinstance(p.get("id"), int)]
    if jobs and not t.get("origin"):
        # 첫 요청을 일로 받으면, 같은 요청의 말풍선을 먼저 붙이더라도 시작은 일이다.
        store.x(f"UPDATE threads SET origin=COALESCE(({FIRST_THREAD_KIND}), 'job') WHERE id=? AND origin IS NULL", (tid,))
    if me_id is not None:
        attach(store, "talk", int(me_id), tid, at=now)
        changed = True
    if reply_id is not None:
        attach(store, "talk", int(reply_id), tid, at=now + 0.001)
        changed = True
    if trace_id is not None and trace_id != reply_id:
        attach(store, "talk", int(trace_id), tid, at=now + 0.001)
        changed = True
    for idx, p in jobs:
        attach(store, "job", p["id"], tid, at=now + 0.002 + idx * 0.001)
        if proj:
            store.x("UPDATE jobs SET topic=? WHERE id=?", (proj, p["id"]))
        changed = True
    if changed:
        store.changed()
    return tid


def thread_state(store, tid):
    """한 줄 상태: 하는 중 / 기다림 / 내 차례 / 끝남 N 전 / 대화. (state1-1210 '답 기다림' → '내 차례')"""
    page = thread_read.current(store)
    if page and int(tid) not in page.ids:
        page = None
    j = page.latest(int(tid)) if page else _latest_job(store, tid)
    if not j:
        return "대화"
    waiting = page.waiting(int(tid)) if page else store.q("SELECT 1 FROM asks a JOIN thread_items i ON i.kind='job' AND i.ref=a.job_id "
               "JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND a.status='pending' AND j.status NOT IN ('done','canceled') LIMIT 1", (int(tid),))
    if waiting:
        return STATE_ME
    s = j["status"]
    import jobctl
    if s == "running" or (s == "queued" and jobctl.resting(store, [j["id"]])):   # latest는 진행 중인 일을 먼저 고른다. 사람이 멈춘 일은 대기로 적혀 있어도 이 글이다(옛 앱은 다른 글이면 내 차례로 묶는다). 멈춤은 phase 가 말한다
        return "하는 중"
    if s in ("planning", "queued"):
        return "기다림"
    if s == "done":
        return "끝남 " + _ago(j.get("finished"))
    if s == "failed":
        return "멈춤"
    return "그만둠"


STATE_ME = "내 차례"   # state1-1210 낱말 표(앱-고칠-목록): 사람이 답할 차례
NOW_ANSWER = "내 차례예요"   # now-1203: 줄의 지금 단계 한 줄 (state1-1210 '답을 기다려요' → '내 차례예요')
NOW_QUEUED = "차례를 기다려요"
NOW_PLANNING = "준비하는 중"


def _active_job(store, tid, statuses=("running", "planning", "queued")):
    page = thread_read.current(store)
    if page and int(tid) in page.ids:
        return next((j for j in reversed(page.jobs[int(tid)]) if j["status"] in statuses), None)
    marks = ",".join("?" * len(statuses))
    r = store.q("SELECT j.* FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job' "
                "AND j.status IN (%s) ORDER BY j.id DESC LIMIT 1" % marks, (int(tid),) + tuple(statuses))
    return dict(r[0]) if r else None


def _job_now(store, j):
    """state.jobs[].now 와 같은 글(store.job_public 이 dispatch.job_process(j, n=1) 마지막 줄을 씀)."""
    p = now_line(j)
    if p:
        return p
    if j.get("kind") == "project":   # 미션을 거느린 일: 하는 중인 미션의 과정
        page = thread_read.current(store)
        if page and page.by_id.get(j["id"]) is j:
            rows = [r for r in reversed(page.missions.get(j["id"], ())) if r["status"] == "running"][:3]
        else:
            rows = store.q("SELECT * FROM jobs WHERE parent=? AND status='running' ORDER BY id DESC LIMIT 3", (j["id"],))
        for c in rows:
            p = now_line(dict(c))
            if p:
                return p
    return ""


def _step_ai(store, j):
    """지금 돌고 있는 AI 갈래. 끝난 돌기만 runs 에 남으므로, 덜 끝난 돌기가 없으면 그 일이 지금 맡긴 엔진(engine·model)."""
    page = thread_read.current(store)
    try:
        if page and j["id"] in page.by_id:
            r = [page.runs[j["id"]]] if j["id"] in page.runs else []
        else:
            r = store.q("SELECT engine, model FROM runs WHERE job_id=? AND ok IS NULL ORDER BY started DESC LIMIT 1", (j["id"],))
    except Exception:
        r = []
    eng, mdl = (r[0]["engine"], r[0]["model"]) if r else (j.get("engine"), j.get("model"))
    f = ai_family(eng, mdl) if eng else None
    return f if f and f != "tool" else None


def thread_now(store, tid, state=None):
    """now-1203: (지금 단계 한 줄, 맡은 AI 갈래). 끝난 줄·대화만 있는 줄은 ("", None)."""
    state = state or thread_state(store, tid)
    if state in (STATE_ME, "답 기다림"):   # COMPAT(옛 글 '답 기다림'으로 넘겨받은 state, 2027-01 지나면 뺌)
        return NOW_ANSWER, None
    if state == "하는 중":
        j = _active_job(store, tid, ("running",))
        if j:
            now, ai = _job_now(store, j), _step_ai(store, j)
            if ai == "codex":
                pick = codex_display.display_pick(j)
                now = codex_display.progress(pick.get("model_label") or "모델 미확인", now)
            return now, ai
    if state in ("하는 중", "기다림"):   # 사람이 멈춘 일은 줄에 선 채 하는 중으로 적힌다
        j = _active_job(store, tid, ("planning", "queued"))
        if not j:
            return "", None
        if j["status"] == "planning":
            return (job_process(j, n=1) or [NOW_PLANNING])[-1], None
        return now_line(j), None
    return "", None


def open_threads(store, prefer=None, n=LINES_N):
    rows = [dict(r) for r in store.q("SELECT * FROM threads WHERE updated>? AND state!='hidden' AND archived_at IS NULL ORDER BY updated DESC LIMIT 60",
                                      (time.time() - OPEN_DAYS * 86400,))]
    if prefer:
        k = _key(prefer)
        rows.sort(key=lambda t: 0 if _key(t.get("project")) == k else 1)   # 쓴 자리 프로젝트의 줄을 먼저
    return rows[:n]


# ------------------------------------------------------------ 나누는 AI 에게 줄 자료 (plan.md 의 {projects} {lines} {moves})
_TAG = re.compile(r"\(프로젝트:\s*([^)\n]{1,40})\)\s*$")


def place_of(text):
    m = _TAG.search(str(text or "").split("\n\n[첨부]")[0].rstrip())
    return clean_name(m.group(1)) if m else None


_QWORD = re.compile(r"[가-힣A-Za-z0-9]{2,}")


def _qwords(text):
    """요청 본문에서 프로젝트·줄 관련도 비교에 쓸 2글자 이상 낱말 집합."""
    s = str(text or "").split("\n\n[첨부]")[0]
    s = _TAG.sub("", s)
    return {w.lower() for w in _QWORD.findall(s)}


def _hit_score(qwords, *texts):
    if not qwords:
        return 0
    blob = " ".join(str(t or "") for t in texts).lower()
    if not blob.strip():
        return 0
    return sum(1 for w in qwords if w in blob)


def names(store, n=12):
    """켜 둔 프로젝트 이름. 요즘 쓴 것부터."""
    ensure(store)
    return [r["name"] for r in store.q("SELECT name FROM projects WHERE state='on' ORDER BY updated DESC LIMIT ?", (n,))]


def cards_text(store, query="", prefer=None, limit=None):
    rows = [dict(r) for r in store.q("SELECT * FROM projects WHERE updated>? OR state='on' ORDER BY updated DESC LIMIT 24", (time.time() - 60 * 86400,))]
    enriched = []
    for idx, p in enumerate(rows):
        lines = [t["title"] for t in store.q("SELECT title FROM threads WHERE project=? ORDER BY updated DESC LIMIT 3", (p["name"],))]
        if p["state"] == "maybe":
            lines = [t["title"] for t in store.q("SELECT title FROM threads WHERE cand=? ORDER BY updated DESC LIMIT 2", (p["name"],))]
        about = p.get("about") or auto_about(store, p["name"])
        enriched.append((idx, p, about, lines))
    if limit and len(enriched) > limit:
        qw = _qwords(query)
        pk = _key(prefer) if prefer else ""
        def _rank(item):
            idx, p, about, lines = item
            sc = _hit_score(qw, p["name"], about, " ".join(lines))
            same_p = 1 if (pk and _key(p["name"]) == pk) else 0
            is_on = 1 if p.get("state") == "on" else 0
            return (-same_p, -sc, -is_on, idx)
        enriched.sort(key=_rank)
        enriched = enriched[:limit]
    out = []
    for _, p, about, lines in enriched:
        out.append("  - %s%s: %s%s" % (p["name"], " (후보)" if p["state"] == "maybe" else "", about or "목적 모름",
                                       (" / 최근 줄: " + ", ".join(lines)) if lines else ""))
    return "\n".join(out) or "  (아직 없음)"


def lines_text(store, prefer=None, query="", limit=None):
    rows = open_threads(store, prefer, n=max(LINES_N, int(limit or 0)))
    if limit and len(rows) > limit:
        qw = _qwords(query)
        pk = _key(prefer) if prefer else ""
        def _lrank(item):
            idx, t = item
            proj = t.get("project") or t.get("cand") or ""
            sc = _hit_score(qw, proj, t.get("title") or "")
            same_p = 1 if (pk and _key(proj) == pk) else 0
            return (-same_p, -sc, idx)
        ranked = sorted(enumerate(rows), key=_lrank)
        rows = [t for _, t in ranked[:limit]]
    out = []
    for t in rows:
        out.append("  L%d [%s] %s · %s" % (t["id"], t.get("project") or (t.get("cand") and t["cand"] + " 후보") or "프로젝트 없음",
                                          t.get("title") or "", thread_state(store, t["id"])))
    return "\n".join(out) or "  (없음)"


def moves_text(store, query="", limit=8):
    mv = list(store.get(MOVES) or [])[-16:]
    if limit and len(mv) > limit:
        qw = _qwords(query)
        if qw:
            ranked = sorted(enumerate(mv), key=lambda x: (-_hit_score(qw, x[1].get("text"), x[1].get("to")), -x[0]))
            mv = [m for _, m in ranked[:limit]]
        else:
            mv = mv[-limit:]
    return "\n".join('  "%s" → %s' % (m.get("text", "")[:50], m.get("to") or "프로젝트 없음") for m in mv) or "  (없음)"


def fill(store, prompt, entry=None):
    ensure(store)
    raw = (entry or {}).get("text") or ""
    place = place_of(raw)
    try:
        prune = _cfg.get().get("plan_prune", True) is not False
    except Exception:
        prune = True
    if prune and raw:
        return (prompt.replace("{projects}", cards_text(store, query=raw, prefer=place, limit=14))
                      .replace("{lines}", lines_text(store, prefer=place, query=raw, limit=14))
                      .replace("{moves}", moves_text(store, query=raw, limit=5)))
    return (prompt.replace("{projects}", cards_text(store))
                  .replace("{lines}", lines_text(store, place))
                  .replace("{moves}", moves_text(store)))


# ------------------------------------------------------------ 나누는 AI 의 답을 받아 줄에 넣기
def on_item(store, jid, it, f, entry=None):
    """_plan_one 이 일 하나를 만들거나 고친 직후. it 은 AI 의 답 한 항목, f 는 정리한 값(topic 은 topic_of 를 거친 것)."""
    ensure(store)
    with store.lock, _lock:
        origin0 = mapped(store, "job", jid)   # relocate-1203: 보낸 자리(스레드 안에서 보내 묶였던 줄)
        name = clean_name(f.get("topic"))
        about = str(it.get("topic_about") or "").strip()
        line = it.get("line")
        try:
            line = int(str(line).lstrip("Ll")) if line not in (None, "", False, "null") else None
        except (TypeError, ValueError):
            line = None
        t = thread(store, line) if line else None
        if t is None:
            existing = mapped(store, "job", jid)   # plopfix-312: 스레드 안에서 직접 보낸 일은 그 스레드에 유지한다
            if existing:
                t = thread(store, existing)
        if t and t.get("state") == "hidden":
            t = None
        loose = (conf().get("oneoff") or "loose") == "loose"
        item_body = str(f.get("body") or f.get("raw") or f.get("title") or "").strip()
        proj, cand = None, None
        if name:
            p = project_row(store, name)
            if p and p["state"] == "on":
                proj = p["name"]
            elif p and p["state"] == "maybe":
                eid = (entry or {}).get("id")
                again = store.q("SELECT 1 FROM threads t JOIN thread_items i ON i.thread=t.id AND i.kind='job' JOIN jobs j ON j.id=i.ref "
                                "WHERE t.cand=? AND IFNULL(j.entry_id,-1)!=? LIMIT 1", (p["name"], eid if eid is not None else -2))
                if again:
                    proj = promote(store, p["name"])      # 같은 갈래가 다른 때 다시 왔다: 프로젝트가 된다
                else:
                    cand = p["name"]                      # 한 말 안의 여러 일은 한 번으로 친다
            elif loose and not (t and t.get("project")):
                cand = touch_project(store, name, state="maybe", about=about, body=item_body)   # 처음 보는 이름: 후보로만
            else:
                proj = touch_project(store, name, state="on", about=about, body=item_body)
        planned = clean_name(it.get("topic"))
        if t and planned and t.get("project") and target_key(planned) != target_key(t["project"]):
            t = None     # 1.16.12 나누는 AI 가 다른 프로젝트로 본 일은 그 줄에 잇지 않는다(줄은 한 프로젝트에만). 바로잡는 말이면 redirect 가 앞 일을 데려온다
        if t and planned and not t.get("project") and t.get("cand") and target_key(planned) != target_key(t["cand"]):
            t = None     # relocate-1203: 후보 프로젝트의 줄도 다른 대상의 일은 잇지 않는다
        if t and t.get("project") and not proj:
            proj = t["project"]      # plopfix-311: 줄을 잇는 일은 그 줄의 프로젝트를 늘 따른다
        if t:
            if proj and t.get("project") != proj and not t.get("project"):
                store.x("UPDATE threads SET project=?, cand=NULL WHERE id=?", (proj, t["id"]))
                _sync_thread_topics(store, t["id"], proj)   # plopfix-311: 줄에 이미 있던 앞 일·끝낸 일도 새 프로젝트로 함께 맞춘다
            tid = t["id"]
            base = _latest_job(store, tid)
            if base and base["id"] != jid and base["status"] in ("done", "failed", "canceled") and (base.get("summary") or base.get("path")):
                with oops.quiet():
                    import carryon
                    carryon.mark(store, jid, base["id"])   # 같은 줄의 앞 결과를 받아 이어서 한다
            lt = str(it.get("line_title") or "").strip()   # flow-1203: 잇는 일이 줄의 목표를 다시 적었으면 제목을 바꾼다(사람이 지은 제목은 그대로)
            if lt and lt.lower() not in ("null", "none"):
                with oops.quiet():
                    import flow
                    flow.set_title(store, tid, lt, by="auto")
        else:
            lt = str(it.get("line_title") or "").strip()   # flow-1203: 새 줄은 걸음이 아니라 목표로 이름 짓는다
            if lt.lower() in ("null", "none"):
                lt = ""
            tid = new_thread(store, lt or f.get("title") or it.get("title"), proj, cand, origin="job")
        attach(store, "job", jid, tid)
        try:   # relocate-1203: 보낸 자리와 다른 곳으로 갔으면 보낸 자리에 한 줄
            src_tid = origin0 or _pop_from(store, jid)
            if src_tid and int(src_tid) != int(tid):
                _say_moved(store, int(src_tid), jid, tid)
        except Exception as e:
            sys.stderr.write("[plop] relocate note: %s\n" % type(e).__name__)
        store.x("UPDATE jobs SET topic=? WHERE id=?", (proj, jid))   # 아이폰은 topic 으로 묶는다. 후보·한 번짜리는 묶지 않음
        store.x("UPDATE done SET topic=? WHERE job_id=?", (proj, jid))
        if proj:
            touch_project(store, proj, about=about, body=item_body)
        tj = store.q("SELECT talk_id FROM jobs WHERE id=?", (jid,))
        if tj and tj[0]["talk_id"]:
            _attach_talk_pair(store, tj[0]["talk_id"], tid)
        return tid


# ------------------------------------------------------------ relocate-1203 옮겨 처리할 때 보낸 자리에 알리기
RELOC = "relocate_from"
RELOC_SAID = "relocate_said"


def _pop_from(store, jid):
    d = dict(store.get(RELOC) or {})
    v = d.pop(str(int(jid)), None)
    if v is not None:
        store.set(RELOC, d)
    return v


def moved_text(src, dst):
    """보낸 자리 줄(src)·옮긴 줄(dst) → 알림 한 줄."""
    to_p = dst.get("project") or dst.get("cand")
    from_p = src.get("project") or src.get("cand")
    title = " ".join(str(dst.get("title") or "").split())[:30]
    if to_p and target_key(to_p) != target_key(from_p or ""):
        return "이 부탁은 '%s' 쪽으로 옮겨 처리해요." % to_p
    if title:
        return "이 부탁은 '%s'에서 따로 처리해요." % title
    return "이 부탁은 따로 떼어 처리해요."


def _say_moved(store, src_tid, jid, tid):
    said = list(store.get(RELOC_SAID) or [])
    if int(jid) in said:
        return None
    src, dst = thread(store, src_tid), thread(store, tid)
    if not src or not dst:
        return None
    text = moved_text(src, dst)
    tk = store.add_talk("hub", text, extra={"relocated": {"job": int(jid), "thread": int(tid), "project": dst.get("project"),
                                                          "from": int(src_tid)}})
    attach(store, "talk", tk, src_tid)
    store.set(RELOC_SAID, (said + [int(jid)])[-200:])
    return tk


def thread_of(store, kind, ref):
    r = store.q("SELECT thread FROM thread_items WHERE kind=? AND ref=?", (kind, int(ref)))
    return r[0]["thread"] if r else None


def redirect(store, old, new):
    """1.16.12 바로잡는 말: 앞 일(old)을 새 일(new)이 이어받는다. 둘을 한 줄에 두고, 그 줄을 새 일의 프로젝트로 옮긴다.
    앞 일의 줄에 다른 일이 없으면 줄째로(대화도 함께), 있으면 앞 일만 새 일의 줄로. 프로젝트가 바뀌었으면 '이 사람의 기준' 예시로 남긴다."""
    ensure(store)
    with store.lock, _lock:
        jo = store.q("SELECT id, raw, title, topic FROM jobs WHERE id=?", (int(old),))
        jn = store.q("SELECT id, title, topic FROM jobs WHERE id=?", (int(new),))
        if not jo or not jn:
            return None
        jo, jn = dict(jo[0]), dict(jn[0])
        to = clean_name(jn.get("topic")) or None
        if to:
            to = touch_project(store, to, state="on")
        t_old, t_new = thread_of(store, "job", old), thread_of(store, "job", new)
        cand = None if to else (thread(store, t_new) or {}).get("cand") if t_new else None
        frm = thread(store, t_old) if t_old else None
        others = store.q("SELECT ref FROM thread_items WHERE thread=? AND kind='job' AND ref NOT IN (?,?)", (t_old, int(old), int(new))) if t_old else [1]
        if t_old and not others:
            tid = t_old
            if t_new and t_new != t_old:
                store.x("UPDATE thread_items SET thread=? WHERE thread=?", (tid, t_new))
                store.x("UPDATE threads SET state='hidden' WHERE id=?", (t_new,))
            attach(store, "job", new, tid)
            store.x("UPDATE threads SET project=?, cand=?, title=?, state='open', updated=? WHERE id=?",
                    (to, cand, str(jn.get("title") or (frm or {}).get("title") or "")[:40], time.time(), tid))
        else:
            tid = t_new or new_thread(store, jn.get("title"), to, cand)
            attach(store, "job", new, tid)
            attach(store, "job", old, tid)
        _sync_thread_topics(store, tid, to)
        was = (frm or {}).get("project") or (frm or {}).get("cand")
        if frm and was != to:
            mv = list(store.get(MOVES) or [])
            mv.append({"text": " ".join(_ask_text(jo.get("raw") or jo.get("title")).split())[:80], "from": was, "to": to, "at": time.time(), "by": "correct"})
            store.set(MOVES, mv[-40:])
        store.changed()
        return tid


def promote(store, name):
    """후보 → 프로젝트. 후보로 기다리던 줄과 그 일도 함께 옮긴다."""
    store.x("UPDATE projects SET state='on', updated=? WHERE name=?", (time.time(), name))
    for t in store.q("SELECT id FROM threads WHERE cand=?", (name,)):
        store.x("UPDATE threads SET project=?, cand=NULL WHERE id=?", (name, t["id"]))
        _sync_thread_topics(store, t["id"], name)
    return name


def _attach_talk_pair(store, tid_talk, thread_id):
    """대화 한 쌍(내 말과 plop 답)을 같은 줄에. tid_talk 가 답이면 바로 앞 내 말도."""
    rows = store.q("SELECT id, role FROM talk WHERE id<=? ORDER BY id DESC LIMIT 2", (int(tid_talk),))
    for r in rows:
        if r["id"] == int(tid_talk) or r["role"] == "me":
            attach(store, "talk", r["id"], thread_id)
            if r["role"] == "me":
                break


# ------------------------------------------------------------ 옮기기·이름
def move(store, tid, project):
    t = thread(store, tid)
    if not t:
        raise KeyError(tid)
    to = clean_name(project) or None
    if to:
        to = touch_project(store, to, state="on")
    store.x("UPDATE threads SET project=?, cand=NULL, updated=? WHERE id=?", (to, time.time(), t["id"]))
    _sync_thread_topics(store, t["id"], to)
    first = store.q("SELECT j.raw FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job' ORDER BY j.id LIMIT 1", (t["id"],))
    text = _ask_text(first[0]["raw"] if first else "") or t.get("title") or ""   # sig2-1210
    mv = list(store.get(MOVES) or [])
    mv.append({"text": " ".join(str(text).split())[:80], "from": t.get("project") or t.get("cand"), "to": to, "at": time.time()})
    store.set(MOVES, mv[-40:])
    store.changed()
    return {"ok": True, "id": t["id"], "project": to}


def move_talk(store, ref, to=None):
    """말 하나와 그 답, 거기서 나온 일을 다른 스레드로 옮긴다(to 가 없으면 새 스레드). 번호는 내 말이나 그 답의 것."""
    rows, mine, last = [], {}, None
    for r in store.q("SELECT id, at, role, text, done, extra FROM talk WHERE id>? AND id<? ORDER BY id", (int(ref) - 400, int(ref) + 400)):
        r = dict(r, extra=timeline_read.extra_fields(r["extra"]))
        last = r["id"] if r["role"] == "me" else last
        mine[r["id"]] = r["id"] if r["role"] == "me" else r["extra"].get("reply_to") or last      # 일 접수 답에는 reply_to 가 없다
        rows.append(r)
    said = [r for r in rows if mine[r["id"]] == mine.get(int(ref))]
    me = said[0] if said and said[0]["role"] == "me" else None
    if not me:
        raise KeyError(ref)
    if not all(r["done"] for r in said):
        raise ValueError("답이 끝나면 옮길 수 있어요.")
    src = thread(store, mapped(store, "talk", me["id"]) or 0)
    if to is None:
        to = new_thread(store, _ask_text(me["text"]), src and src["project"])
    elif (thread(store, to) or {}).get("state") in (None, "hidden"):
        raise KeyError(to)
    elif src and src["id"] == to:
        raise ValueError("이미 그 스레드에 있어요.")
    # 앞서 맡긴 일에 이어 시킨 말이면 그 일은 제 스레드에 둔다
    jobs = [j for j in dict.fromkeys(j for r in said for j in timeline_read.job_refs(r["extra"], ("trace", "moved", "then")))
            if (store.job(j) or {}).get("created", 0) >= me["at"] - 5]
    for kind, refs in (("talk", [r["id"] for r in said]), ("job", jobs)):
        for i in refs:
            attach(store, kind, i, to)
    if src:     # 다 옮겨 빈 스레드는 남기지 않는다(고정했거나 적어 둔 것이 있으면 둔다)
        store.x("DELETE FROM threads WHERE id=? AND pinned IS NULL AND IFNULL(memo,'')='' "
                "AND NOT EXISTS (SELECT 1 FROM thread_items WHERE thread=threads.id)", (src["id"],))
    store.changed()
    return {"ok": True, "thread": to, "from": src and src["id"], "moved": [r["id"] for r in said], "jobs": jobs}


def rename_project(store, old, new):
    """projectname.rename 과 함께: 카드와 줄의 이름도 옮긴다(같은 이름이 있으면 합침)."""
    old, new = clean_name(old), clean_name(new)
    if not old or not new or old == new:
        return
    p = project_row(store, old)
    if p:
        if project_row(store, new):
            store.x("DELETE FROM projects WHERE name=?", (p["name"],))
        else:
            store.x("UPDATE projects SET name=? WHERE name=?", (new, p["name"]))
    store.x("UPDATE threads SET project=? WHERE project=?", (new, old))
    store.x("UPDATE threads SET cand=? WHERE cand=?", (new, old))
    sync_topics(store)


# ------------------------------------------------------------ 보여 주기
def ai_family(engine, model=""):
    e = (str(engine or "") + " " + str(model or "")).lower()
    if "claude" in e or any(w in e for w in ("opus", "sonnet", "haiku", "fable")):
        return "claude"
    if any(w in e for w in ("agy", "gemini")):
        return "gemini"
    if any(w in e for w in ("codex", "gpt")):
        return "codex"
    if not e.strip():
        return "tool"
    return "local"


def model_label(engine, model=""):
    if ai_family(engine, model) == "codex" and model:
        return codex_display.label(model)
    m = str(model or "").lower()
    for w, lab in (("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku"), ("fable", "Fable"),
                   ("argon", "Gemini Argon"), ("carbon", "Gemini Carbon"), ("neon", "Gemini Neon"), ("helium", "Gemini Helium"),
                   ("hydrogen", "Gemini Hydrogen"), ("flash", "Gemini Flash"), ("gemma", "Gemma"), ("qwen", "Qwen")):
        if w in m:
            return lab
    f = ai_family(engine, model)
    return {"claude": "Claude", "gemini": "Gemini", "codex": "Codex", "local": "내 Mac AI"}.get(f, "")


def _effort_label(effort="", model=""):
    labels = route.EFFORT_LABEL
    return labels.get(str(effort or "").strip().lower()) or labels.get(str(model or "").strip().lower().rpartition("-")[2], "")


def job_model_meta(j):
    """모든 AI(Claude·Gemini·Codex·로컬)의 현재 실행 모델·노력 정보를 정리한다."""
    if not isinstance(j, dict):
        return {}
    pk = codex_display.display_pick(j)
    engine = j.get("engine") or pk.get("engine") or ""
    raw_model = j.get("model") or pk.get("model") or ""
    ai = ai_family(engine, raw_model)
    if not ai or ai == "tool":
        return {}
    if ai == "codex":
        lab = pk.get("model_label") or (codex_display.label(raw_model) if raw_model else "모델 미확인")
    else:
        lab = str(pk.get("model_label") or "").strip() or model_label(engine, raw_model)
    eff = str(pk.get("effort_label") or "").strip() or _effort_label(pk.get("effort") or j.get("effort"), raw_model)
    out = {"ai": ai}
    if lab:
        out["model"] = lab
    if eff:
        out["effort"] = eff
    return out


def job_plan_steps(store, j, only_active_round=True):
    """일의 현재 회차 세부 단계 목록(plan)을 대화창 표시용으로 간결하게 정리한다."""
    if not isinstance(j, dict):
        return []
    raw_plan = None
    if store is not None and j.get("kind") == "project":
        try:
            page = thread_read.current(store)
            if page and page.by_id.get(j["id"]) is j:
                children = [store.decode_child(r) for r in page.missions.get(j["id"], ())]
                card = store.job_public(j, tproj={}, children=children, waiting=page.blocking)
            else:
                card = store.job_public(j)
            raw_plan = card.get("plan") or []
        except Exception:
            raw_plan = None
    if raw_plan is None:
        raw_plan = j.get("plan")
        if isinstance(raw_plan, str):
            try:
                raw_plan = json.loads(raw_plan or "[]")
            except ValueError:
                raw_plan = []
        if isinstance(raw_plan, list) and raw_plan and store is not None and hasattr(store, "_fill_step_meta"):
            with suppress(Exception):
                raw_plan = store._fill_step_meta(raw_plan, codex_display.display_pick(j))
    if not isinstance(raw_plan, list) or not raw_plan:
        return []
    steps = [p for p in raw_plan if isinstance(p, dict) and str(p.get("t") or "").strip()]
    if not steps:
        return []
    if only_active_round:
        active_fu = max((int(p.get("followup") or 0) for p in steps if (p.get("followup") or 0) > 0 and p.get("s") != "d"), default=0)
        if active_fu:
            steps = [p for p in steps if int(p.get("followup") or 0) == active_fu]
    out = []
    for p in steps:
        row = {"t": " ".join(str(p.get("t") or "").split())[:60], "s": str(p.get("s") or "w")}
        who = p.get("engine") or p.get("who") or ""
        raw_m = p.get("model") or ""
        f = ai_family(who, raw_m)
        if f and f != "tool":
            row["ai"] = f
            row["engine"] = f
        if p.get("who"):
            row["who"] = str(p["who"])
        ml = str(p.get("model_label") or "").strip()
        if not ml and raw_m:
            ml = codex_display.label(raw_m) if f == "codex" else model_label(who, raw_m)
        if ml:
            row["model"] = ml
        ef = str(p.get("effort_label") or "").strip() or _effort_label(p.get("effort"), raw_m)
        if ef:
            row["effort"] = ef
        if p.get("followup"):
            row["followup"] = int(p["followup"])
        out.append(row)
    return out


STEP = {"plan": "알아듣기", "work": "하기", "followup": "이어서 하기", "review": "검토", "gate": "보고 다듬기",
        "watch": "영상 보기", "quick": "답하기", "talk": "답하기", "mission": "나눠 하기", "verify": "직접 확인", "criteria": "끝의 기준 정하기"}


def job_steps(store, j, rows=None):
    if rows is None:
        rows = store.q("SELECT kind, engine, model, started, ok FROM runs WHERE job_id=? ORDER BY started", (j["id"],))
    pk = codex_display.display_pick(j)
    # 한 세션의 이름을 앞선 회차나 별도의 검토에 소급하지 않는다.
    last_work = next((r for r in reversed(rows) if r["kind"] in ("work", "followup", "review", "mission")), None)
    out = []
    for r in rows:
        k = str(r["kind"] or "work")
        if ai_family(r["engine"], r["model"]) == "codex":
            current = r is last_work and j["status"] != "running" and r["engine"] == pk.get("engine")
            lab = codex_display.label(r["model"]) if r["model"] else (pk.get("model_label") if current else None) or "모델 미확인"
        else:
            lab = model_label(r["engine"], r["model"] or (j.get("model") if r["engine"] == j.get("engine") else ""))
        if lab in ("Claude", "Gemini") and pk.get("model_label") and r["engine"] == pk.get("engine"):
            lab = pk["model_label"]   # 기본 모델로 돈 기록은 고를 때 적어 둔 이름으로
        st = {"what": STEP.get(k, "하기"), "ai": ai_family(r["engine"], r["model"]), "model": lab}
        if out and out[-1]["what"] == st["what"] and out[-1]["model"] == st["model"]:
            continue
        out.append(st)
    if not out or (j["status"] == "running" and "codex" in str(pk.get("engine")).lower()):
        if pk.get("engine"):
            out.append({"what": "하기", "ai": ai_family(pk.get("engine"), pk.get("model")),
                        "model": pk.get("model_label") or model_label(pk.get("engine"), pk.get("model")), "planned": j["status"] in ("planning", "queued")})
    return out


def threads_public(store, rows):
    """한 번 읽은 자료로 목록을 만든다. 각 줄은 일정 등 기존 확장 함수를 그대로 거친다."""
    rows = [dict(r) for r in rows]
    import flow
    with flow.read_threads(store, (t["id"] for t in rows)):
        return [thread_public(store, t) for t in rows]


def thread_public(store, t, brief=True):
    import flow
    with flow.read_threads(store, [t["id"]]) as page:
        return _thread_card(store, t, page)


def _thread_card(store, t, page):
    d = {"id": t["id"], "title": t.get("title") or "", "project": t.get("project") or None, "state": thread_state(store, t["id"]),
         "updated": t.get("updated")}
    if t.get("pinned"):   # lines2-1211
        d["pinned"] = True
    if t.get("archived_at"):
        d["archived"] = True
    if t.get("memo"):
        d["memo"] = t["memo"]
    if t.get("later_until") and t["later_until"] > time.time():   # flowb-1211(385)
        d["later"] = t["later_until"]
    try:   # now-1203: 줄의 지금 단계 한 줄(하는 중·기다림만, 없으면 빈 글)
        nw, nai = thread_now(store, t["id"], d["state"])
    except Exception:
        nw, nai = "", None
    d["now"] = nw or ""
    if nai:
        d["now_ai"] = nai
    if t.get("cand"):
        d["cand"] = t["cand"]
    dots = []
    for r in reversed(page.jobs[t["id"]][-4:]):
        family = ai_family(r["engine"], r["model"])
        if family != "tool" and family not in dots:
            dots.append(family)
    d["ai"] = dots
    last = page.last.get(t["id"])
    if last and last["kind"] == "job":
        j = page.by_id.get(last["ref"])
        rec = app_receipts.current(page.receipts, j) if j else None
        d["last"] = ((rec or {}).get("summary") or j["summary"] or j["title"] or "")[:80] if j else ""
    elif last:
        d["last"] = " ".join(str(last["text"] or "").split())[:80]
    try:   # flow-1203: 줄 상태 넷(phase)·내 차례(need)·걸음(steps)·밑글(sub)·title_by. 옛 칸은 그대로
        import flow
        flow.decorate(store, t, d)
    except Exception as e:
        sys.stderr.write("[plop] flow decorate: %s\n" % type(e).__name__)
    return d


_BRIEF = re.compile(r"\n\n(?:아래 구분선 안은 바깥에서 들어온 글이에요|\[첨부\]|\[지금 대화 중인 줄|\[갈라 나온 줄의 맥락|\[터미널 (?:Claude|Codex) 에서 하던 대화)")


def _own(raw):
    """사람이 한 말만. 뒤에 붙인, 일하는 AI 에게만 주는 글은 뗀다."""
    return _BRIEF.split(str(raw or ""), maxsplit=1)[0]


def _ask_text(raw):
    """plopcheck-1201: 일을 맡긴 사람의 말. 첨부·붙임·참고 자료·프로젝트 표시는 뗀다.
    sig2-1210 바깥 신호 일은 일 AI 에게만 주는 감싼 지시문·바깥 글을 떼고 첫 줄(무슨 일인지)만."""
    s = _own(raw).split("\n\n[붙임")[0]
    s = re.sub(r"\s*\(참고 자료:.*$", "", s, flags=re.S)
    return _TAG.sub("", s.rstrip()).strip()[:400]


# plopcheck-1201 2차: 일 기록(notes)에서 "과정" 뽑기. 허락 중계가 남긴 "자동 허용: <무엇을 하려고> · <명령>" 의 앞부분이 곧 단계.
_NOTE_NOISE = re.compile(r"연결해 둔 도구|를 쓰려고 해요 \(|^서버가 다시 켜져서|^plop 이 다시 켜졌지만|^못 한 것|^결과를 놓고|^뒤에 들어온 일|^올리기를"
                         r"|넘김 파일을 (?:남겼|받아|보고)|다음 AI 로 넘겨서|하던 대화를 그대로 이어|바통 한 장만|^(?:고르기|고름|확인) '")   # 일 기록에는 남는다
_NOTE_HEAD = re.compile(r"^(?:자동 허용|기억한 허락|모두 맡기기|허용함|허용|허락받음|허락)\s*:\s*(?:안전선\s*:\s*)?")
_NOTE_ROUND = ("결과를 놓고 한 대화에서 이어서 시켰어요", "뒤에 들어온 일", "올리기를 허락받아", "서버가 다시 켜져서 이 일을 처음부터")
_OUTER_PATH = re.compile(r"(?:file://\S+|(?:/Users/|/Volumes/|/tmp/|/var/|/etc/|/opt/|/Library/|/Applications/|/System/|~/|\.\./|\./)[^\s\"'`<>()]+)")
_OUTER_CMD = re.compile(r"^(?:sudo\s+)?(?:ls|cd|cat|head|tail|grep|egrep|fgrep|rg|find|git|python3?|bash|sh|zsh|cp|mv|rm|mkdir|touch|sed|awk|curl|wget|swift|xcodebuild|npm|npx|node|sqlite3|ps|kill|chmod|chown|env|export|echo|wc|sort|uniq|cut|tr|xargs|open|plutil|defaults|osascript|for\s+\w+\s+in)\b")
_HAS_KO = re.compile(r"[가-힣]")


def clean_outer_note(text):
    """plopfix-318: 바깥 화면(목록·스레드 요약)에 파일 주소나 터미널 명령이 드러나지 않게 거른다."""
    t = str(text or "").strip()
    if not t:
        return ""
    if _OUTER_CMD.match(t):
        return ""
    t = _OUTER_PATH.sub("", t)
    t = re.sub(r"\s{2,}", " ", t).strip(" ·:-|,;()")
    if not t or _OUTER_CMD.match(t):
        return ""
    if not _HAS_KO.search(t) and re.search(r"[/\\=|;$`]", t):
        return ""
    return t


def _ryeogo(t):
    """now-1203: "…려고"로 끝난 과정을 "…기"로. "으"는 앞 글자에 받침이 있을 때만 뗀다."""
    if not t.endswith("려고"):
        return t
    if t.endswith("으려고") and len(t) > 3 and "가" <= t[-4] <= "힣" and (ord(t[-4]) - 0xAC00) % 28:
        return t[:-3] + "기"
    return t[:-2] + "기"


def _rows(j, key):
    """notes·plan 을 목록으로(store.job 은 이미 풀어 준다)."""
    v = j.get(key)
    if not isinstance(v, list):
        try:
            v = json.loads(v or "[]")
        except (TypeError, ValueError):
            v = []
    return v if isinstance(v, list) else []


def job_process(j, n=20):
    notes = _rows(j, "notes")
    start = 0
    for k, x in enumerate(notes):   # 이어서 시킨 일이면 그 뒤의 과정만 (앞 차례 과정은 앞 결과에 이미)
        if str((x or {}).get("t") or "").startswith(_NOTE_ROUND):
            start = k + 1
    out = []
    for x in notes[start:]:
        t = str((x or {}).get("t") or "").strip()
        if not t or _NOTE_NOISE.search(t):
            continue
        t = _NOTE_HEAD.sub("", t).split(" · ")[0].strip()
        t = _ryeogo(t)   # now-1203   # "앱 위치를 읽으려고" → "앱 위치를 읽기"
        t = clean_outer_note(t)
        if not t:
            continue
        t = t if len(t) <= 60 else t[:58].rstrip() + "…"
        if out and out[-1] == t:
            continue
        out.append(t)
    return out[-n:]


def _report(j):
    r = j.get("report")
    if not isinstance(r, dict):
        try:
            r = once.fresh(once.loads(r)) if r else {}
        except (TypeError, ValueError):
            r = {}
    return r if isinstance(r, dict) else {}


# 하는 중인데 결과가 먼저 나와 있는 일(worker._show_early): 결과는 보이고, 남은 것은 이 한 줄로 알린다
EARLY_NOW = {"check": "다 했어요. 마지막으로 확인하고 있어요.", "fix": "확인하다 찾은 것을 고치고 있어요.", "wait": NOW_QUEUED}


def early_of(j):
    """"check"(결과가 나왔고 마지막으로 확인하는 중) · "fix"(확인하다 찾은 것을 고치는 중) · "wait"(결과는 나왔고 멈춰 있거나 차례를 기다림) · "" """
    if j.get("status") not in ("running", "queued"):
        return ""
    v = _report(j).get("early")
    return "" if not v else "wait" if j["status"] == "queued" else v if v in EARLY_NOW else ""


def now_line(j):
    """하는 중이거나 멈춰 있는 일의 지금 한 줄."""
    import finish
    import jobctl
    e = early_of(j)
    if j.get("status") == "queued":
        return jobctl.why(j, 1) or NOW_QUEUED
    if e:
        return finish.now(j) or EARLY_NOW[e]
    notes = _rows(j, "notes")
    step = next((p for p in _rows(j, "plan") if isinstance(p, dict) and p.get("s") == "c"), None) if notes else None
    if step and step.get("t") and float(step.get("started") or 0) > float((notes[-1] or {}).get("at") or 0):
        return step["t"]   # 단계가 넘어간 뒤로 적힌 말이 없으면 지금 단계 이름이 가장 새 말이다
    p = job_process(j, n=1)
    return p[-1] if p else ""


def job_item(store, j, receipts=None, runs=None):
    rep = _report(j)
    rec = app_receipts.current(receipts if receipts is not None else app_receipts.records(store), j)
    if rec:
        rep = app_receipts.project(rep, rec)
    it = {"kind": "job", "id": j["id"], "title": j.get("title") or "", "status": j["status"], "at": j.get("created"),
          "summary": rep.get("head") or j.get("summary") or "", "steps": job_steps(store, j, runs), "ask": _ask_text(j.get("raw"))}
    pick = codex_display.display_pick(j)
    if "codex" in str(pick.get("engine")).lower() and pick.get("model"):
        it.update(ai="codex", model=pick["model_label"])
    meta = job_model_meta(j)
    for k in ("ai", "model", "effort"):
        if meta.get(k) and not it.get(k):
            it[k] = meta[k]
    plan = job_plan_steps(store, j)
    if plan:
        it["plan"] = plan
    proc = job_process(j)
    if proc:
        it["process"] = proc
    if j["status"] in ("running", "planning"):
        now = now_line(j)
        if now:
            it["now"] = now
        if early_of(j):
            it["early"] = early_of(j)
    ch = [{"before": str(c.get("before") or "")[:120], "after": str(c.get("after") or "")[:160]}
          for c in (rep.get("changes") or [])[:3] if isinstance(c, dict) and c.get("after")]
    if ch:
        it["changes"] = ch
    if rep.get("missed"):
        it["missed"] = str(rep["missed"])[:200]
    return it


def _moved_jobs(extra):
    return timeline_read.job_refs(timeline_read.extra_fields(extra))


def _gone(j):
    return not j or (j["status"] == "canceled" and not (j.get("summary") or j.get("path")))   # 다른 일과 합쳐져 거둔 일


def _talk_item(r, data):
    txt = _own(r["text"])   # sig2-1210 바깥 신호로 맡긴 말은 첫 줄만
    txt = _TAG.sub("", txt.rstrip()).rstrip() or ("붙인 것을 보냈어요" if "\n\n[첨부]" in str(r["text"] or "") else txt)   # plopcheck-1201
    it = {"kind": "talk", "id": r["id"], "who": "me" if r["role"] == "me" else "plop", "text": txt, "at": r["at"], "done": bool(r["done"])}
    if r["role"] != "me" and r["failed"]:   # 일 799: 쓰다가 끊긴 답은 끝난 답과 다르게 보이게
        it["failed"] = True
    if r["role"] != "me" and r["engine"]:
        it["ai"], it["model"] = ai_family(r["engine"]), model_label(r["engine"])
    extra = data.extra.get(r["id"], {})
    target = timeline_read.destination(extra)
    if target is not None:
        rel = extra["relocated"]
        dest = data.threads.get(target, {})
        it["relocated"] = {"job": rel.get("job"), "thread": target,
                           "project": dest.get("project") or rel.get("project"), "title": dest.get("title")}
        it["to_thread"], it["to_project"] = target, it["relocated"]["project"]
    if extra.get("amends"):
        it["amends"] = extra["amends"]
    memo = extra.get("link_memo")
    if isinstance(memo, dict) and memo.get("id"):
        it["link_memo"] = memo
    return it


def thread_items(store, tid):
    import readable
    data = timeline_read.Timeline(store, tid)
    origin = int(tid)
    items, shown = [], set()
    notices = {ref: (job, target) for ref, (job, target) in data.relocated.items()
               if target != origin and target in data.threads
               and (job is None or data.where.get(job) == target)}
    announced = set(notices.values())
    linked = set()
    for idx, row in enumerate(data.rows):
        talk = row["kind"] == "talk"
        if talk and row["id"] is None:
            continue
        if not talk and row["kind"] != "job":
            continue
        refs = data.moved.get(row["id"], ()) if talk else (row["ref"],)
        foreign = {job for job in refs if data.where.get(job, origin) != origin} if talk else set()
        if foreign and len(foreign) == len(refs) and idx and items:
            # Only hide a request that immediately precedes this reply and matches the moved job.
            previous = data.rows[idx - 1]
            if (previous["role"] == "me" and previous["id"] + 1 == row["id"]
                    and items[-1].get("kind") == "talk" and items[-1]["id"] == previous["id"]
                    and (text := (previous["text"] or "").strip())
                    and any(text == ((data.jobs.get(job) or {}).get("raw") or "").strip() for job in foreign)):
                items.pop()
        before, cards = len(items), []
        for jid in refs:
            if jid in foreign:
                target = data.where[jid]
                move = (jid, target)
                if (target in data.threads and move not in linked
                        and move not in announced and (None, target) not in announced):
                    items.append({"kind": "relay", "relocated": {"thread": target}, "at": row["at"]})
                    linked.add(move)
                continue
            j = data.jobs.get(jid)
            if jid in shown or _gone(j):
                continue
            shown.add(jid)
            card = job_item(store, j, data.receipts, data.runs.get(jid, ()))
            if jid in data.said:   # 맡긴 말이 바로 위에 있다
                card["ask"] = ""
            cards.append(card)
        if talk and cards and row["id"] in data.asked and not readable.is_relay(row["text"]):
            items.append(_talk_item(row, data))   # "~할게요" 한 줄은 그 일보다 먼저
        items += cards
        if not talk:
            continue
        if "relocated" in data.extra.get(row["id"], {}):
            move = notices.get(row["id"])
            if move and move not in linked:
                item = _talk_item(row, data)
                item["relay"] = True   # flow publishes the link, not a second chat bubble.
                items.append(item)
                linked.add(move)
        elif not foreign and len(items) == before:
            items.append(_talk_item(row, data))
    return items


# ------------------------------------------------------------ 뒤에서: 대화만 오간 말과 줄 없는 일 묶기
TALK_PROMPT = """너는 plop 에서 대화를 갈래별로 묶는 역할이다. 도구는 쓰지 말고 JSON 하나만 출력한다.
아래 "새 대화"의 말마다, 그 말이 "열린 줄" 가운데 어느 줄의 이야기인지 고른다.
- 같은 대상·같은 문제·같은 결과물을 두고 하는 말이면 그 줄 번호(숫자).
- 열린 줄과 다르지만 무언가를 함께 따지거나 만들어 가는 이야기면 "new" 와 짧은 제목(24자 이내, 무엇에 대한 이야기인지).
  그 갈래가 프로젝트 카드 하나와 같으면 project 에 그 이름을, 아니면 "".
- 인사, 고마움, 가벼운 잡담, 한 번 묻고 끝나는 짧은 물음은 null (줄을 만들지 않는다).
말투나 낱말이 아니라 앞뒤 맥락으로 판단한다. 짧은 말은 바로 앞 말과 같은 줄일 가능성이 크다.

프로젝트 카드:
{projects}
열린 줄:
{lines}
새 대화(번호: 사람 말 / plop 답):
{talk}

출력 형식
{"items":[{"id":번호,"line":12 또는 "new" 또는 null,"title":"","project":""}]}"""


def _pending_talk(store, n=TALK_BATCH):
    """줄에 아직 안 들어간 사람 말(답이 끝난 것), 2시간 안, 오래된 것부터."""
    rows = store.q("SELECT t.id, t.text, t.at FROM talk t WHERE t.role='me' AND t.at>? "
                   "AND NOT EXISTS (SELECT 1 FROM thread_items i WHERE i.kind='talk' AND i.ref=t.id) ORDER BY t.id LIMIT 40",
                   (time.time() - 2 * 3600,))
    out = []
    seen = set(store.get("dispatch_talk_seen") or [])
    for r in rows:
        if r["id"] in seen:
            continue
        rep = store.q("SELECT id, text, done, extra FROM talk WHERE id>? AND role!='me' ORDER BY id LIMIT 1", (r["id"],))
        if not rep or not rep[0]["done"]:
            continue
        if _moved_jobs(rep[0]["extra"]) and r["at"] > time.time() - 600:
            continue   # 1.16.12 일로 넘긴 말은 그 일의 줄로 간다(_trace_attach). 일이 줄에 들기 전에 따로 새 줄을 만들지 않는다
        out.append({"id": r["id"], "me": " ".join(str(r["text"] or "").split("\n\n[첨부]")[0].split())[:300],
                    "reply_id": rep[0]["id"], "reply": " ".join(str(rep[0]["text"] or "").split())[:300]})
        if len(out) >= n:
            break
    return out


def _trace_attach(store):
    """1.16.12 일로 넘긴 말(답에 trace·moved 일이 적힌 것)은 AI 에게 묻지 않고 그 일의 줄에 둔다."""
    n = 0
    rows = store.q("SELECT t.id FROM talk t WHERE t.role='me' AND t.at>? "
                   "AND NOT EXISTS (SELECT 1 FROM thread_items i WHERE i.kind='talk' AND i.ref=t.id) ORDER BY t.id LIMIT 40",
                   (time.time() - 2 * 3600,))
    for r in rows:
        rep = store.q("SELECT id, extra FROM talk WHERE id>? AND role!='me' ORDER BY id LIMIT 1", (r["id"],))
        if not rep:
            continue
        for jid in _moved_jobs(rep[0]["extra"]):
            tid = thread_of(store, "job", jid)
            if tid:
                attach(store, "talk", r["id"], tid)
                attach(store, "talk", rep[0]["id"], tid)
                n += 1
                break
    return n


def classify_talk(store, worker):
    if conf().get("talk_lines") is False:
        return 0
    with store.lock, _lock:
        _trace_attach(store)
    batch = _pending_talk(store)
    if not batch:
        return 0
    cands = worker.small()[:2]
    if not cands:   # 모두 한도로 쉬는 중이면 풀린 뒤에
        return 0
    import worker as wm
    prompt = (TALK_PROMPT.replace("{projects}", cards_text(store)).replace("{lines}", lines_text(store))
              .replace("{talk}", "\n".join("  %d: %s / %s" % (b["id"], b["me"], b["reply"]) for b in batch)))
    res = None
    for eng, model in cands:
        res = worker.ask_once(eng, model, prompt, "line", 90)
        if res.get("ok"):
            break
    seen = list(store.get("dispatch_talk_seen") or [])
    seen += [b["id"] for b in batch]
    store.set("dispatch_talk_seen", seen[-400:])   # 줄이 없다고 본 말도 다시 묻지 않는다
    if not res or not res.get("ok"):
        return 0
    try:
        items = wm.extract_json(res.get("text") or "").get("items") or []
    except ValueError:
        return 0
    by = {b["id"]: b for b in batch}
    n = 0
    with store.lock, _lock:
        for it in items:
            b = by.get(it.get("id")) if isinstance(it, dict) else None
            if not b:
                continue
            ln = it.get("line")
            tid = None
            if isinstance(ln, int) and not isinstance(ln, bool) and thread(store, ln):
                tid = ln
            elif str(ln).strip().lower() == "new":
                pj = project_row(store, clean_name(it.get("project")))
                tid = new_thread(store, str(it.get("title") or b["me"])[:40], pj["name"] if pj and pj["state"] == "on" else None)
            if tid:
                attach(store, "talk", b["id"], tid)
                attach(store, "talk", b["reply_id"], tid)
                n += 1
    if n:
        store.changed()
    return n


def sweep_jobs(store):
    """나누는 AI 를 거치지 않은 일(가벼운 부탁·나누기 실패)도 줄에 넣는다. AI 를 부르지 않는다:
    대화에서 생긴 일이면 그 대화의 줄, 주제가 있으면 그 프로젝트의 새 줄, 없으면 프로젝트 없는 새 줄."""
    rows = store.q("SELECT id, title, topic, talk_id, created, status, error, summary, path FROM jobs j WHERE created>? AND created<? AND parent IS NULL "
                   "AND IFNULL(kind,'') IN ('','project','quick') AND status!='planning' "
                   "AND NOT (status='canceled' AND summary IS NULL AND path IS NULL AND IFNULL(error,'') NOT LIKE '%#%') "
                   "AND NOT EXISTS (SELECT 1 FROM thread_items i WHERE i.kind='job' AND i.ref=j.id) ORDER BY id LIMIT 20",
                   (time.time() - 6 * 3600, time.time() - 90))
    n = 0
    for j in rows:
        tid = None
        if j["status"] == "canceled" and not (j["summary"] or j["path"]):
            m = re.search(r"#(\d+)", j["error"] or "")     # "앞 일 #291 에 반영했어요": 합쳐진 일은 그 일의 줄에
            tid = mapped(store, "job", int(m.group(1))) if m else None
            if not tid:
                continue
            attach(store, "job", j["id"], tid, at=j["created"])
            n += 1
            continue
        if j["talk_id"]:
            tid = mapped(store, "talk", j["talk_id"])
        if not tid:
            p = project_row(store, j["topic"]) if j["topic"] else None
            tid = new_thread(store, j["title"], p["name"] if p and p["state"] == "on" else None, origin="job")
            if p and p["state"] == "on" and p["name"] != j["topic"]:
                store.x("UPDATE jobs SET topic=? WHERE id=?", (p["name"], j["id"]))   # 1.16.13 같은 대상의 다른 이름이면 그 프로젝트 이름으로
                store.x("UPDATE done SET topic=? WHERE job_id=?", (p["name"], j["id"]))
            if j["talk_id"]:
                _attach_talk_pair(store, j["talk_id"], tid)   # 가벼운 부탁의 대화도 같은 줄에(뒤에서 따로 묶지 않게)
        else:
            t_cur = thread(store, tid)
            if t_cur and (t_cur.get("project") or None) != (j["topic"] or None):
                store.x("UPDATE jobs SET topic=? WHERE id=?", (t_cur.get("project") or None, j["id"]))
                store.x("UPDATE done SET topic=? WHERE job_id=?", (t_cur.get("project") or None, j["id"]))
        attach(store, "job", j["id"], tid, at=j["created"])
        n += 1
    return n


def _loop(store, worker):
    while True:
        time.sleep(int(conf().get("sweep_sec") or 25))
        try:
            sweep_jobs(store)
        except Exception as e:
            sys.stderr.write("[plop] dispatch sweep: %s %s\n" % (type(e).__name__, str(e)[:120]))
        with oops.quiet():
            merge_similar(store)  # 1.16.13 다른 이름으로 같은 대상이 새로 생겼으면 합침(이름표만 보는 가벼운 일)
            hide_empty(store)    # 앞 일에 합쳐져 빈 줄은 숨김
            sync_topics(store)   # plopfix-311: 줄과 일·끝낸 일의 프로젝트 일치
            fix_updated(store)   # 줄 안의 일이 끝나면 그 줄이 위로
        try:
            classify_talk(store, worker)
        except Exception as e:
            sys.stderr.write("[plop] dispatch talk: %s %s\n" % (type(e).__name__, str(e)[:120]))


# ------------------------------------------------------------ 붙이기
def install(store, worker, routes, bad, loop=True):
    ensure(store)
    try:
        bootstrap(store)
        merge_similar(store)   # 1.16.13 같은 대상인데 갈라진 프로젝트를 하나로
        hide_empty(store)
        sync_topics(store)     # plopfix-311: 기존에 어긋난 줄·일·끝낸 일의 프로젝트를 켤 때 맞춤
        fix_updated(store)
    except Exception as e:
        sys.stderr.write("[plop] dispatch boot: %s %s\n" % (type(e).__name__, str(e)[:160]))

    with oops.quiet():   # 프로젝트 이름 바꾸기와 함께 움직이게
        import projectname
        raw = projectname.rename

        def rename(st, old, new):
            out = raw(st, old, new)
            with oops.quiet():
                rename_project(st, old, new)
            return out
        projectname.rename = rename

    def r_list(h, qs, *g):
        # 12-03 job-thread: GET /threads?job=N 은 그 일이 든 줄 하나만(앱의 일 화면 "대화 보기"가 그 줄 대화만 보이게).
        # 답에 "job" 을 함께 실어, 이 값을 모르는 옛 서버의 전체 목록과 헷갈리지 않게 한다.
        job = (qs.get("job") or [None])[0]
        if job is not None:
            try:
                jid = int(job)
            except ValueError:
                raise bad(400, "일 번호가 이상해요.")
            tid = thread_of(store, "job", jid)
            t = thread(store, tid) if tid else None
            return {"job": jid, "threads": [thread_public(store, t)] if t else []}
        proj = (qs.get("project") or [None])[0]
        try:
            lim = max(1, min(100, int((qs.get("limit") or ["30"])[0])))
        except ValueError:
            lim = 30
        ar = "IS NOT NULL" if (qs.get("archived") or ["0"])[0] == "1" else "IS NULL"   # lines2-1211 보관한 줄은 빼고, 고정은 맨 위
        order = "ORDER BY IFNULL(pinned,0) DESC, updated DESC LIMIT ?"
        if proj == "-":
            rows = store.q("SELECT * FROM threads WHERE project IS NULL AND state!='hidden' AND archived_at %s %s" % (ar, order), (lim,))
        elif proj:
            rows = store.q("SELECT * FROM threads WHERE project=? AND state!='hidden' AND archived_at %s %s" % (ar, order), (proj, lim))
        else:
            rows = store.q("SELECT * FROM threads WHERE state!='hidden' AND archived_at %s %s" % (ar, order), (lim,))
        return {"threads": threads_public(store, rows)}

    def r_one(h, qs, tid):
        t = thread(store, int(tid))
        if not t:
            raise bad(404, "그런 줄이 없어요.")
        d = thread_public(store, t)
        d["items"] = thread_items(store, t["id"])
        origin = t.get("origin")
        if origin is None:
            rows = store.q(f"SELECT ({FIRST_THREAD_KIND}) AS kind FROM threads WHERE id=?", (t["id"],))
            origin = rows[0]["kind"] if rows else None
        d["origin"] = origin
        return d

    def r_move(h, qs, tid):
        try:
            return move(store, int(tid), (h.body() or {}).get("project"))
        except KeyError:
            raise bad(404, "그런 줄이 없어요.")

    def r_move_talk(h, qs, ref):
        d = h.body() or {}
        if not isinstance(d.get("thread"), int) and d.get("new") is not True:
            raise bad(400, "옮길 스레드(thread)나 new 를 주세요.")
        try:
            return move_talk(store, int(ref), d.get("thread"))
        except KeyError:
            raise bad(404, "그 말이나 스레드를 찾지 못했어요.")
        except ValueError as e:
            raise bad(409, str(e))

    def r_rename(h, qs, tid):
        title = " ".join(str((h.body() or {}).get("title") or "").split())[:40]
        if not title or not thread(store, int(tid)):
            raise bad(400, "이름이 비어 있어요.")
        store.x("UPDATE threads SET title=? WHERE id=?", (title, int(tid)))
        store.changed()
        return {"ok": True, "id": int(tid), "title": title}

    def r_cards(h, qs, *g):
        out, groups = [], []
        for p in store.q("SELECT * FROM projects ORDER BY IFNULL(pinned,0) DESC, updated DESC LIMIT 40"):   # lines2-1211
            p = dict(p)
            col = "cand" if p["state"] == "maybe" else "project"
            ts = store.q(
                "SELECT * FROM threads WHERE %s=? AND state!='hidden' AND archived_at IS NULL "
                "ORDER BY IFNULL(pinned,0) DESC, EXISTS(SELECT 1 FROM thread_items i JOIN jobs j ON i.kind='job' AND j.id=i.ref "
                "WHERE i.thread=threads.id AND j.status IN ('running','planning','queued')) DESC, updated DESC LIMIT 5" % col,
                (p["name"],),
            )
            groups.append([dict(t) for t in ts])
            out.append({"name": p["name"], "about": p.get("about") or auto_about(store, p["name"]), "state": p["state"],
                        "updated": p.get("updated")})
            if p.get("pinned"):
                out[-1]["pinned"] = True
        import flow
        with flow.read_threads(store, (t["id"] for group in groups for t in group)):
            for card, group in zip(out, groups):
                card["threads"] = [thread_public(store, t) for t in group]
        return {"projects": out}

    def r_project_add(h, qs, *g):
        d = h.body() or {}
        try:
            out = add_project(store, d.get("name"), d.get("about") or d.get("desc") or "",
                              body=d.get("body") or "", state=d.get("state") or "on")
            return {"ok": True, "project": out}
        except ValueError as e:
            raise bad(400, str(e))

    routes.append((r"/threads", "GET", r_list))
    routes.append((r"/threads/(\d+)", "GET", r_one))
    routes.append((r"/threads/(\d+)/move", "POST", r_move))
    routes.append((r"/talk/(\d+)/move", "POST", r_move_talk))
    routes.append((r"/threads/(\d+)/rename", "POST", r_rename))
    routes.append((r"/projects", "POST", r_project_add))
    routes.append((r"/projects/cards", "GET", r_cards))
    if loop:
        threading.Thread(target=_loop, args=(store, worker), name="dispatch", daemon=True).start()
    return True
