# -*- coding: utf-8 -*-
"""줄·프로젝트 지우기 (trash-1203, 2026-12-03 사용자 "스레드 삭제 기능도 만들고, 프로젝트랑").

실수에 대비해 바로 없애지 않고 아이폰 사진 앱의 '최근 삭제된 항목'처럼 30일 동안 되살릴 수 있게 둔다.
- 줄 지우기: threads.state='hidden'(다른 모든 목록·내 차례 숫자가 이미 거르는 칸) + deleted_at·deleted_was.
  그 줄에서 돌거나 기다리는 일(planning·queued·running)과 멈춘 일(failed, 다시 하기 대기)은 함께 그만둔다.
- 프로젝트 지우기: projects 줄을 trash_projects 로 옮긴다(나누는 AI 의 프로젝트 목록에서 빠지고,
  같은 이름의 새 부탁이 오면 새 프로젝트가 생긴다). 그 프로젝트의 줄은 모두 함께 지운다(deleted_by=이름).
- state(=GET /state, /events)의 jobs·done·mine·talk 에서 지운 줄의 일과, 지운 프로젝트 이름표만 남은 옛 일을 뺀다.
  (아이폰 서랍은 일의 topic 으로도 프로젝트를 묶으므로)
- 30일 지나면 실제로 지운다(purge1-1211: 줄·그 줄의 말·끝난 일·물음·결과 기록. 쓴 양 기록 runs 는 남김).
  '최근 삭제된 항목'에서 '완전히 지우기'로 바로 지울 수도 있다(줄 하나·프로젝트 하나·모두).

API
  POST /threads/<id>/delete            → {"ok", "id", "title", "stopped": [일], "until"}
  POST /threads/<id>/restore           → {"ok", "id", "project"}
  POST /projects/delete {"name"}       → {"ok", "name", "threads": n, "stopped": [일], "until"}
  POST /projects/restore {"name"}      → {"ok", "name", "threads": n}
  GET  /trash                          → {"days": 30, "projects": [{name, about, threads, deleted_at, left_days}],
                                          "threads": [{id, title, project, deleted_at, left_days, project_gone}]}
  GET  /threads/<id>/delete-info       → {"id", "title", "running": n}  (지우기 전 확인 문구용: 도는 일이 있으면 알려 주기)
  GET  /projects/delete-info?name=     → {"name", "threads": n, "running": n}
  POST /trash/purge {"thread": id} | {"project": name} | {"memo": id} | {"all": true}
                                       → {"ok", "threads": n, "projects": n, "memos": n}  (되살릴 수 없음, 최근 삭제된 항목에 있는 것만)
  메모(memo.py 가 지운 것)도 GET /trash 의 "memos": [{id, title, kind, deleted_at, left_days}] 로 함께 보인다.
  지우기·되살리기는 POST /memos/<id>/delete · /memos/<id>/undelete.
server.py 에는 install 한 줄만 붙인다(없거나 잘못돼도 plop 은 그대로 돈다).
"""
from __future__ import annotations

import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json, threading, time

KEEP_DAYS = 30
ACTIVE = ("planning", "queued", "running", "failed")
_lock = threading.RLock()

SCHEMA = """
CREATE TABLE IF NOT EXISTS trash_projects(name TEXT PRIMARY KEY, row TEXT, deleted_at REAL, purged INTEGER DEFAULT 0);
"""


def ensure(store):
    with store.lock:
        store.db.executescript(SCHEMA)
        cols = [r[1] for r in store.db.execute("PRAGMA table_info(threads)")]
        for c, t in (("deleted_at", "REAL"), ("deleted_was", "TEXT"), ("deleted_by", "TEXT"), ("purged", "INTEGER")):
            if c not in cols:
                store.db.execute("ALTER TABLE threads ADD COLUMN %s %s" % (c, t))
        store.db.commit()


def _clean(name):
    return " ".join(str(name or "").split())[:40]


def _left(at):
    return max(0, KEEP_DAYS - int((time.time() - float(at or 0)) // 86400))


def _bump():
    try:
        import flow
        flow.bump()
    except Exception as _oops_e:
        oops.note(_oops_e)


def _thread(store, tid):
    r = store.q("SELECT * FROM threads WHERE id=?", (int(tid),))
    return dict(r[0]) if r else None


def _jobs_of(store, tid, active_only=True):
    sql = ("SELECT j.id, j.status FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.kind='job' AND i.thread=?")
    rows = [dict(r) for r in store.q(sql, (int(tid),))]
    return [r for r in rows if r["status"] in ACTIVE] if active_only else rows


def _stop(store, worker, tid):
    stopped = []
    for j in _jobs_of(store, tid):
        ok = False
        try:
            ok = bool(worker.cancel(j["id"])) if worker else False
        except Exception:
            ok = False
        if not ok:
            store.x("UPDATE jobs SET status='canceled', finished=? WHERE id=? AND status IN (%s)" % ",".join("?" * len(ACTIVE)),
                    (time.time(), j["id"]) + ACTIVE)
        try:
            store.cancel_asks_of(j["id"])
        except Exception as _oops_e:
            oops.note(_oops_e)
        stopped.append(j["id"])
    return stopped


def sweep(store):
    """다시 쓰여 열린 줄(사람이 지운 줄에 새 말이 붙는 등)은 지운 표시를 걷고, 30일 지난 것은 목록에서 뺀다."""
    ensure(store)
    _reopen(store)
    cut = time.time() - KEEP_DAYS * 86400
    # purge1-1211: 표시만 하던 것을 실제로 지움(옛 판이 purged=1 로 둔 것도 함께)
    olds = [r["id"] for r in store.q("SELECT id FROM threads WHERE deleted_at IS NOT NULL AND state='hidden' "
                                     "AND (deleted_at<? OR IFNULL(purged,0)=1)", (cut,))]
    for tid in olds:
        _purge_thread_rows(store, tid)
    store.x("DELETE FROM trash_projects WHERE deleted_at<? OR purged=1", (cut,))
    return len(olds)


def _reopen(store):
    store.x("UPDATE threads SET deleted_at=NULL, deleted_was=NULL, deleted_by=NULL WHERE deleted_at IS NOT NULL AND state!='hidden'")


def _purge_thread_rows(store, tid):
    """줄 하나를 실제로 지운다: 줄·묶인 말·그 줄에만 있던 끝난 일(딸린 미션 포함)과 그 물음·결과 기록.
    한 번에(SAVEPOINT) 지워 중간에 멈춰도 반쯤 남지 않는다. 도는 일이 있으면 그 일과 줄은 남긴다(12-17 점검 중간)."""
    tid = int(tid)
    with store.lock:
        db = store.db
        db.execute("SAVEPOINT purge_thread")
        try:
            items = [dict(r) for r in db.execute("SELECT kind, ref FROM thread_items WHERE thread=?", (tid,)).fetchall()]
            kept = []
            for jid in [i["ref"] for i in items if i["kind"] == "job"]:
                r = db.execute("SELECT status FROM jobs WHERE id=?", (jid,)).fetchone()
                if r and r["status"] in ACTIVE and r["status"] != "failed":
                    kept.append(jid)
                    continue
                ids = [jid] + [c["id"] for c in db.execute("SELECT id FROM jobs WHERE parent=?", (jid,)).fetchall()]
                for x in ids:
                    db.execute("DELETE FROM asks WHERE job_id=?", (x,))
                    db.execute("DELETE FROM done WHERE job_id=?", (x,))
                    db.execute("DELETE FROM jobs WHERE id=?", (x,))
            for t in [i["ref"] for i in items if i["kind"] == "talk"]:
                db.execute("DELETE FROM talk WHERE id=?", (t,))
            if kept:
                db.execute("DELETE FROM thread_items WHERE thread=? AND NOT (kind='job' AND ref IN (%s))" % ",".join("?" * len(kept)),
                           (tid,) + tuple(kept))
            else:
                db.execute("DELETE FROM thread_items WHERE thread=?", (tid,))
                db.execute("DELETE FROM threads WHERE id=?", (tid,))
            db.execute("RELEASE purge_thread")
        except BaseException:
            if db.in_transaction:
                db.execute("ROLLBACK TO purge_thread")
                db.execute("RELEASE purge_thread")
            raise


def _memo():
    try:
        import memo
        return memo
    except Exception as e:
        oops.note(e)
        return None


def purge(store, thread=None, project=None, everything=False, memo=None):
    """'최근 삭제된 항목'의 '완전히 지우기'. 그 목록에 있는 것만 지운다(되살릴 수 없음)."""
    ensure(store)
    n_t = n_p = n_m = 0
    if memo is not None:
        mm = _memo()
        if mm is None:
            raise KeyError(memo)
        n_m = mm.trash_purge(store, int(memo))
        _bump()
        store.changed()
        return {"ok": True, "threads": 0, "projects": 0, "memos": n_m}
    if everything and _memo() is not None:
        n_m = _memo().trash_purge(store)
    with _lock:
        if everything:
            tids = [r["id"] for r in store.q("SELECT id FROM threads WHERE deleted_at IS NOT NULL AND state='hidden'")]
            n_p = len(store.q("SELECT name FROM trash_projects"))
            store.x("DELETE FROM trash_projects")
        elif project is not None:
            nm = _clean(project)
            if not store.q("SELECT 1 FROM trash_projects WHERE name=?", (nm,)):
                raise KeyError(nm)
            tids = [r["id"] for r in store.q("SELECT id FROM threads WHERE deleted_by=? AND deleted_at IS NOT NULL "
                                             "AND state='hidden'", (nm,))]
            store.x("DELETE FROM trash_projects WHERE name=?", (nm,))
            n_p = 1
        else:
            t = _thread(store, thread)
            if not t:
                raise KeyError(thread)
            if not (t.get("deleted_at") and t.get("state") == "hidden"):
                raise ValueError("최근 삭제된 항목에 있는 줄만 완전히 지울 수 있어요.")
            tids = [t["id"]]
        for tid in tids:
            _purge_thread_rows(store, tid)
            n_t += 1
    _bump()
    store.changed()
    return {"ok": True, "threads": n_t, "projects": n_p, "memos": n_m}


# ------------------------------------------------------------ 줄
def delete_thread(store, worker, tid, by=None, at=None):
    ensure(store)
    with _lock:
        t = _thread(store, tid)
        if not t:
            raise KeyError(tid)
        if t.get("deleted_at") and t.get("state") == "hidden":
            return {"ok": True, "id": t["id"], "title": t.get("title") or "", "stopped": [], "until": t["deleted_at"] + KEEP_DAYS * 86400}
        stopped = _stop(store, worker, t["id"])
        now = at or time.time()
        store.x("UPDATE threads SET deleted_was=?, deleted_at=?, deleted_by=?, purged=0, state='hidden' WHERE id=?",
                (t.get("state") or "open", now, by, t["id"]))
    if by is None:
        _bump()
        store.changed()
    return {"ok": True, "id": t["id"], "title": t.get("title") or "", "stopped": stopped, "until": now + KEEP_DAYS * 86400}


def _revive_project_row(store, name):
    """지운 프로젝트의 줄을 되살릴 때 프로젝트 칸도 되살린다(같은 이름이 새로 생겼으면 그대로 그곳으로)."""
    if not name:
        return
    if store.q("SELECT 1 FROM projects WHERE name=?", (name,)):
        store.x("DELETE FROM trash_projects WHERE name=?", (name,))
        return
    r = store.q("SELECT * FROM trash_projects WHERE name=?", (name,))
    if not r:
        return
    row = json.loads(r[0]["row"] or "{}")
    store.x("INSERT OR IGNORE INTO projects(name,about,state,created,updated) VALUES(?,?,?,?,?)",
            (name, row.get("about"), row.get("state") or "on", row.get("created") or time.time(), time.time()))
    store.x("DELETE FROM trash_projects WHERE name=?", (name,))


def restore_thread(store, tid):
    ensure(store)
    with _lock:
        t = _thread(store, tid)
        if not t:
            raise KeyError(tid)
        if not t.get("deleted_at"):
            return {"ok": True, "id": t["id"], "project": t.get("project")}
        if t.get("purged"):
            raise ValueError("30일이 지나 되살릴 수 없어요.")
        _revive_project_row(store, t.get("project") or t.get("cand"))
        was = t.get("deleted_was") or "open"
        store.x("UPDATE threads SET state=?, deleted_at=NULL, deleted_was=NULL, deleted_by=NULL, purged=NULL, updated=MAX(IFNULL(updated,0),?) WHERE id=?",
                (was, time.time(), t["id"]))   # 지우기 전에 이미 숨겨져 있던 빈 줄은 숨김 그대로
    _bump()
    store.changed()
    return {"ok": True, "id": t["id"], "project": t.get("project")}


def thread_info(store, tid):
    t = _thread(store, tid)
    if not t:
        raise KeyError(tid)
    run = [j for j in _jobs_of(store, t["id"]) if j["status"] != "failed"]
    out = {"id": t["id"], "title": t.get("title") or "", "running": len(run)}
    try:   # site2-1211(194) 지울 때 잃을 것: 합치지 않은 고친 것
        import worksite
        u = worksite.unmerged([j["id"] for j in _jobs_of(store, t["id"], active_only=False)])
        if u["files"]:
            out["unmerged"], out["unmerged_say"] = u["files"], u["say"]
    except Exception as _oops_e:
        oops.note(_oops_e)
    return out


# ------------------------------------------------------------ 프로젝트
def _project_threads(store, name):
    return [dict(r) for r in store.q("SELECT * FROM threads WHERE (project=? OR (project IS NULL AND cand=?)) AND deleted_at IS NULL", (name, name))]


def _find_project(store, name):
    name = _clean(name)
    r = store.q("SELECT * FROM projects WHERE name=?", (name,))
    if r:
        return dict(r[0])
    k = name.replace(" ", "").lower()
    for p in store.q("SELECT * FROM projects"):
        if str(p["name"]).replace(" ", "").lower() == k:
            return dict(p)
    return None


def project_info(store, name):
    p = _find_project(store, name)
    nm = p["name"] if p else _clean(name)
    ts = [t for t in _project_threads(store, nm) if t.get("state") != "hidden"]
    run = sum(len([j for j in _jobs_of(store, t["id"]) if j["status"] != "failed"]) for t in ts)
    out = {"name": nm, "threads": len(ts), "running": run, "exists": bool(p)}
    try:   # site2-1211(194)
        import worksite
        u = worksite.unmerged([j["id"] for t in ts for j in _jobs_of(store, t["id"], active_only=False)])
        if u["files"]:
            out["unmerged"], out["unmerged_say"] = u["files"], u["say"]
    except Exception as _oops_e:
        oops.note(_oops_e)
    return out


def delete_project(store, worker, name):
    ensure(store)
    with _lock:
        p = _find_project(store, name)
        nm = p["name"] if p else _clean(name)
        if not nm:
            raise ValueError("이름이 비어 있어요.")
        ts = _project_threads(store, nm)
        if not p and not ts and not store.q("SELECT 1 FROM jobs WHERE topic=? LIMIT 1", (nm,)):
            raise KeyError(nm)
        now = time.time()
        stopped, n = [], 0
        for t in ts:
            visible = t.get("state") != "hidden"
            res = delete_thread(store, worker, t["id"], by=nm, at=now)
            stopped += res["stopped"]
            n += 1 if visible else 0
        # 줄에 붙지 않은 옛 일(예전 주제 이름표)도 그만둔다
        for j in store.q("SELECT id, status FROM jobs WHERE topic=? AND status IN (%s)" % ",".join("?" * len(ACTIVE)), (nm,) + ACTIVE):
            try:
                if worker and worker.cancel(j["id"]):
                    stopped.append(j["id"])
            except Exception as _oops_e:
                oops.note(_oops_e)
        row = dict(p) if p else {"name": nm, "state": "on"}
        store.x("INSERT OR REPLACE INTO trash_projects(name,row,deleted_at,purged) VALUES(?,?,?,0)",
                (nm, json.dumps(row, ensure_ascii=False), now))
        store.x("DELETE FROM projects WHERE name=?", (nm,))
    _bump()
    store.changed()
    return {"ok": True, "name": nm, "threads": n, "stopped": stopped, "until": now + KEEP_DAYS * 86400}


def restore_project(store, name):
    ensure(store)
    nm = _clean(name)
    with _lock:
        r = store.q("SELECT * FROM trash_projects WHERE name=?", (nm,))
        if not r:
            if store.q("SELECT 1 FROM projects WHERE name=?", (nm,)):
                return {"ok": True, "name": nm, "threads": 0}
            raise KeyError(nm)
        if r[0]["purged"]:
            raise ValueError("30일이 지나 되살릴 수 없어요.")
        at = r[0]["deleted_at"]
        _revive_project_row(store, nm)
        ts = store.q("SELECT id FROM threads WHERE deleted_by=? AND deleted_at IS NOT NULL AND IFNULL(purged,0)=0", (nm,))
        for t in ts:
            restore_thread(store, t["id"])
    _bump()
    store.changed()
    return {"ok": True, "name": nm, "threads": len(ts)}


# ------------------------------------------------------------ 최근 삭제된 항목
def listing(store):
    ensure(store)
    _reopen(store)   # 영구 지우기는 trash-sweep 스레드만 한다: 휴지통을 여는 GET 이 지우지 않게(12-17 점검 중간)
    projects = []
    gone = set()
    for r in store.q("SELECT * FROM trash_projects WHERE purged=0 ORDER BY deleted_at DESC"):
        row = json.loads(r["row"] or "{}")
        n = store.q("SELECT COUNT(*) n FROM threads WHERE deleted_by=? AND deleted_at IS NOT NULL AND IFNULL(purged,0)=0 "
                    "AND deleted_was!='hidden'", (r["name"],))[0]["n"]
        gone.add(r["name"])
        projects.append({"name": r["name"], "about": row.get("about") or "", "threads": n,
                         "deleted_at": r["deleted_at"], "left_days": _left(r["deleted_at"])})
    threads = []
    for t in store.q("SELECT * FROM threads WHERE deleted_at IS NOT NULL AND state='hidden' AND IFNULL(purged,0)=0 "
                     "AND IFNULL(deleted_was,'')!='hidden' ORDER BY deleted_at DESC LIMIT 200"):
        t = dict(t)
        if t.get("deleted_by") and t["deleted_by"] in gone:
            continue   # 프로젝트와 함께 지운 줄은 프로젝트 한 칸으로 보인다
        threads.append({"id": t["id"], "title": t.get("title") or "", "project": t.get("project") or "",
                        "deleted_at": t["deleted_at"], "left_days": _left(t["deleted_at"]),
                        "project_gone": bool((t.get("project") or t.get("cand")) and
                                             store.q("SELECT 1 FROM trash_projects WHERE name=? AND purged=0", (t.get("project") or t.get("cand"),)))})
    memos = []
    try:
        memos = _memo().trash_list(store) if _memo() is not None else []
    except Exception as e:
        oops.note(e)
    return {"days": KEEP_DAYS, "projects": projects, "threads": threads, "memos": memos, "purge": True}


# ------------------------------------------------------------ state 에서 빼기
def hidden_sets(store):
    tids = {r["id"] for r in store.q("SELECT id FROM threads WHERE deleted_at IS NOT NULL AND state='hidden'")}
    jobs = {r["ref"] for r in store.q("SELECT i.ref FROM thread_items i JOIN threads t ON t.id=i.thread "
                                      "WHERE i.kind='job' AND t.deleted_at IS NOT NULL AND t.state='hidden'")}
    live = {r["name"] for r in store.q("SELECT name FROM projects")}
    names = {r["name"] for r in store.q("SELECT name FROM trash_projects")} - live
    return tids, jobs, names


def filter_state(store, out):
    if not isinstance(out, dict):
        return out
    try:
        tids, jobs, names = hidden_sets(store)
    except Exception:
        return out
    if not tids and not names:
        return out

    def keep(d):
        if not isinstance(d, dict):
            return True
        jid = d.get("id") if d.get("id") is not None else d.get("job")
        if jid is not None and jid in jobs:
            return False
        if names and d.get("topic") in names:
            return False
        return True
    for k in ("jobs", "done", "mine"):
        if isinstance(out.get(k), list):
            out[k] = [d for d in out[k] if keep(d)]

    def talk_keep(d):   # 지운 줄의 말은 대화 기록·첫 화면에서도 뺀다(Claude 앱에서 대화를 지우면 그 말도 사라지듯)
        if not isinstance(d, dict):
            return True
        for k in ("thread", "line"):
            v = d.get(k)
            if isinstance(v, dict) and v.get("id") in tids:
                return False
        return True
    if tids and isinstance(out.get("talk"), list):
        out["talk"] = [d for d in out["talk"] if talk_keep(d)]
    return out


def install(store, worker, routes, bad):
    ensure(store)
    sweep(store)
    def state(out):
        return filter_state(store, out)
    hooks.post(store, "state", state, by="trash")

    def r_del(h, qs, tid):
        try:
            return delete_thread(store, worker, int(tid))
        except KeyError:
            raise bad(404, "그런 줄이 없어요.")

    def r_res(h, qs, tid):
        try:
            return restore_thread(store, int(tid))
        except KeyError:
            raise bad(404, "그런 줄이 없어요.")
        except ValueError as e:
            raise bad(410, str(e))

    def r_tinfo(h, qs, tid):
        try:
            return thread_info(store, int(tid))
        except KeyError:
            raise bad(404, "그런 줄이 없어요.")

    def r_pdel(h, qs, *g):
        try:
            return delete_project(store, worker, (h.body() or {}).get("name"))
        except KeyError:
            raise bad(404, "그런 프로젝트가 없어요.")
        except ValueError as e:
            raise bad(400, str(e))

    def r_pres(h, qs, *g):
        try:
            return restore_project(store, (h.body() or {}).get("name"))
        except KeyError:
            raise bad(404, "최근 삭제된 항목에 없어요.")
        except ValueError as e:
            raise bad(410, str(e))

    def r_pinfo(h, qs, *g):
        return project_info(store, (qs.get("name") or [""])[0])

    def r_trash(h, qs, *g):
        return listing(store)

    def r_purge(h, qs, *g):
        b = h.body() or {}
        try:
            if b.get("all") is True:
                return purge(store, everything=True)
            if b.get("project"):
                return purge(store, project=b.get("project"))
            if b.get("thread") is not None:
                return purge(store, thread=int(b.get("thread")))
            if b.get("memo") is not None:
                return purge(store, memo=int(b.get("memo")))
        except KeyError:
            raise bad(404, "최근 삭제된 항목에 없어요.")
        except (TypeError, ValueError) as e:
            raise bad(400, str(e) or "줄 번호가 이상해요.")
        raise bad(400, "무엇을 지울지 알려 주세요(thread·project·memo·all).")

    routes.append((r"/threads/(\d+)/delete", "POST", r_del))
    routes.append((r"/threads/(\d+)/restore", "POST", r_res))
    routes.append((r"/threads/(\d+)/delete-info", "GET", r_tinfo))
    routes.append((r"/projects/delete", "POST", r_pdel))
    routes.append((r"/projects/restore", "POST", r_pres))
    routes.append((r"/projects/delete-info", "GET", r_pinfo))
    routes.append((r"/trash", "GET", r_trash))
    routes.append((r"/trash/purge", "POST", r_purge))

    def loop():
        while True:
            time.sleep(3600)
            try:
                sweep(store)
            except Exception as _oops_e:
                oops.note(_oops_e)
    threading.Thread(target=loop, daemon=True, name="trash-sweep").start()
    return True
