"""프로젝트를 가로지르는 대화 색인. 초안은 명시적 저장만 허용하고 AI 문맥에 넣지 않는다."""
import json
import oops
import time

import codex_display
import flow
import jobctl

PREFIX = "workbench:draft:"
VISIBLE = "state!='hidden' AND archived_at IS NULL"
ORDER = {"me": 0, "run": 1, "paused": 1, "new": 2, "apply": 3, "done": 4, "later": 5, "wait": 3}


def snapshot(store, desktop=False):
    box = flow.inbox(store, full=False)
    phases = {row["id"]: (key, row) for key in ("me", "new", "later") for row in box.get(key, [])}
    running = {entry["id"]: entry.get("now", "") for entry in box.get("running", [])}
    fix = flow.appfix_all(store)
    jobs = {}
    # 한 대화에 여러 일이 있으면 진행 중을 먼저, 그 안에서 최신 한 건을 고른다.
    for job in store.q("""
        SELECT i.thread, j.id, j.status, j.engine, j.model, j.started, j.finished, j.session_id
        FROM thread_items i JOIN jobs j ON j.id=i.ref
        WHERE i.kind='job' AND (j.status!='canceled' OR COALESCE(j.summary,'')!='' OR COALESCE(j.path,'')!='')
        ORDER BY j.id DESC"""):
        tid = job["thread"]
        waiting = (fix.get(str(job["id"])) or {}).get("state") == "wait"
        priority = 3 if job["status"] in ("running", "planning") else 2 if job["status"] in flow.ACTIVE else int(waiting)
        if tid not in jobs or priority > jobs[tid][0]:
            jobs[tid] = (priority, job)
    runs = {}
    # 선택한 작업의 실행만 읽는다. 계획·보고용 모델을 실제 작업 모델로 표시하지 않는다.
    ids = list({j["id"] for _, j in jobs.values() if j["status"] not in flow.ACTIVE})
    for start in range(0, len(ids), 800):
        batch = ids[start:start+800]
        marks = ",".join("?" * len(batch))
        for r in store.q(f"""SELECT job_id,engine,model FROM runs
                             WHERE job_id IN ({marks}) AND kind IN ('work','followup','mission','quick','talk')
                             ORDER BY started DESC,id DESC""", batch):
            runs.setdefault(r["job_id"], r)
    drafts = {} if desktop else {k: json.loads(v) for k, v in store.q("SELECT k,v FROM kv WHERE k LIKE ?", (PREFIX + "%",))}
    rows = []
    visible = VISIBLE
    if "deleted_at" in {r[1] for r in store.q("PRAGMA table_info(threads)")}:
        visible += " AND deleted_at IS NULL"
    prs = {}
    if desktop:
        with oops.quiet():
            import prmore
            prs = prmore.by_thread(store)
    for t in store.q("SELECT id,project,title,pinned,updated FROM threads WHERE " + visible):
        tid = t["id"]
        priority, j = jobs.get(tid, (0, None))
        phase, detail = phases.get(tid, ({3: "run", 2: "run", 1: "apply", 0: "done"}[priority], {}))
        sub = detail.get("sub") or ""
        if phase == "apply":
            sub = flow.appfix_status(fix.get(str(j["id"])) or {})
        elif phase == "run":
            sub = {"queued": "시작을 기다려요", "planning": "계획을 세우고 있어요"}.get(j["status"], "")
            if desktop and j["status"] == "running":
                sub = running.get(tid) or ""
        saved = drafts.get(PREFIX + str(tid), {})
        engine = model = ""
        if j and j["status"] not in ("queued", "planning"):
            # 작업 설정의 기본 모델을 실제 실행 모델로 추측하지 않는다.
            run = runs.get(j["id"]) if j["status"] != "running" else None
            engine = (run and run["engine"]) or j["engine"] or ""
            name = run["model"] if run else None
            if not name and engine == j["engine"]:
                name = j["model"]
            if (not codex_display.valid_model(name) and engine == j["engine"]
                    and "codex" in engine.lower() and j["session_id"]):
                name = codex_display.session_model(j["session_id"], started=j["started"],
                                                   finished=None if j["status"] == "running" else j["finished"])
            if codex_display.valid_model(name):
                model = codex_display.label(name)
        updated = max(t["updated"] or 0, saved.get("at", 0), (j and (j["finished"] or j["started"])) or 0)
        rows.append(dict(id=tid, title=t["title"] or "제목 없는 대화", project=t["project"] or "",
                         phase=phase, sub=flow.plain(sub, 100), updated=updated,
                         pinned=bool(t["pinned"]), engine=engine, model=model,
                         draft=saved.get("text", ""), rev=saved.get("rev", 0)))
        if phase == "run" and jobctl.resting(store, [j["id"]]):
            rows[-1].update(phase="paused", sub="")
        elif phase == "run" and j["status"] == "queued":
            # Older workbench filters include queued requests in the run group.
            # Preserve that API while distinguishing work awaiting a worker.
            if desktop:
                rows[-1]["phase"] = "wait"
            else:
                rows[-1]["queued"] = True
        if desktop:
            # Index only. Drafts remain on their explicit read/write path.
            row = rows[-1]
            row.pop("draft")
            row.pop("rev")
            row.update(job=j["id"] if j else None, need=detail.get("need"))
            if tid in prs:
                row["pr"] = prs[tid]
    rows.sort(key=lambda t: (not t["pinned"], ORDER[t["phase"]], -t["updated"], -t["id"]))
    out = {"version": 1, "items": rows}
    if desktop:
        out["turnCount"] = box["count"]
    return out


def save(store, tid, data, bad):
    if not isinstance(data, dict) or not isinstance(data.get("text"), str) or type(data.get("rev")) is not int:
        raise bad(400, "초안과 저장 버전을 확인해 주세요.")
    text = data["text"]
    if len(text) > 4000 or "\0" in text or any(0xD800 <= ord(x) <= 0xDFFF for x in text):
        raise bad(400, "초안은 4,000자까지 저장할 수 있어요.")
    text = text if text.strip() else ""
    key = PREFIX + str(tid)
    # Store는 단일 서버에서 RLock을 공유한다. 확인과 쓰기 사이에 다른 기기가 개입하지 못한다.
    with store.lock:
        if not store.q("SELECT 1 FROM threads WHERE id=? AND " + VISIBLE, (tid,)):
            raise bad(404, "대화를 찾지 못했어요. 보관 여부를 확인해 주세요.")
        old = store.get(key, {"rev": 0, "text": "", "at": 0})
        if old["text"] == text:
            return old
        if old["rev"] != data["rev"]:
            raise bad(409, "다른 기기에서 초안이 바뀌었어요. 작성한 글을 복사한 뒤 최신 초안을 확인해 주세요.")
        record = dict(text=text, rev=old["rev"] + 1, at=time.time())
        store.set(key, record)
    # Broadcast only after commit, outside the store lock. Readers fetch the current revision.
    store.emit("workbench", {"id": tid})
    return record


def install(srv):
    def get_all(h, qs):
        return snapshot(srv.STORE)

    def save_one(h, qs, tid):
        return save(srv.STORE, int(tid), h.body(), srv.Bad)

    srv.ROUTES += [(r"/workbench", "GET", get_all), (r"/workbench/(\d+)/draft", "POST", save_one)]
