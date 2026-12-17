# -*- coding: utf-8 -*-
"""줄 손질 (lines2-1211, 대조 2차 02): 고정·보관·메모 한 줄·여러 줄 한꺼번에.

이미 있던 것과 합친 모양:
  - 칸은 dispatch.ensure 가 만든다(threads.pinned·archived_at·memo, projects.pinned). 목록(GET /threads·/projects/cards)이
    고정을 맨 위로, 보관한 줄을 빼고 보여 준다. thread_public 에 pinned·archived·memo 가 실린다.
  - 보관은 지우기(trash, 30일 뒤 사라짐)와 다르다: 일·기록은 그대로, 목록에서만 빠진다. 그 줄에 새 일·말이 붙으면 저절로 꺼낸다.
    내 차례·새 결과(/inbox)는 보관한 줄도 그대로 알린다(놓치지 않게).
  - 메모는 그 줄의 다음 일 AI 와 줄 안 대화에 함께 넘긴다(worker 의 기억 한 장 옆, dispatch.thread_context).
  - 여러 줄 한꺼번에는 원래 함수(trash.delete_thread·restore_thread, flow.seen, notifseen.unseen)를 그대로 부른다.

API
  POST /threads/<id>/pin {on}          맨 위에 고정(on 빼면 true)
  POST /threads/<id>/archive {on}      보관(목록에서만 빼기) / 꺼내기
  POST /threads/<id>/memo {text}       메모 한 줄(빈 글이면 지움, 500자)
  GET  /threads/archived               보관함
  POST /threads/bulk {ids, do}         do: delete·restore·archive·unarchive·pin·unpin·seen·unseen → {ok, done, failed}
  POST /projects/pin {name, on}        프로젝트 고정
"""
from __future__ import annotations

import oops  # c1-1210
import time

MEMO_MAX = 500
BULK_MAX = 200
DOS = ("delete", "restore", "archive", "unarchive", "pin", "unpin", "seen", "unseen")


def _changed(store):
    try:
        import flow
        flow.bump()
    except Exception as _oops_e:
        oops.note(_oops_e)
    store.changed()
    store.emit("workbench", {})


def _row(store, tid):
    r = store.q("SELECT * FROM threads WHERE id=?", (int(tid),))
    if not r:
        raise KeyError(tid)
    return dict(r[0])


def pin(store, tid, on=True, quiet=False):
    _row(store, tid)
    store.x("UPDATE threads SET pinned=? WHERE id=?", (time.time() if on else None, int(tid)))
    if not quiet:
        _changed(store)
    return {"ok": True, "id": int(tid), "pinned": bool(on)}


def archive(store, tid, on=True, quiet=False):
    t = _row(store, tid)
    if on and t.get("deleted_at"):
        raise ValueError("지운 줄은 보관할 수 없어요.")
    store.x("UPDATE threads SET archived_at=? WHERE id=?", (time.time() if on else None, int(tid)))
    if not quiet:
        _changed(store)
    return {"ok": True, "id": int(tid), "archived": bool(on)}


def set_memo(store, tid, text):
    _row(store, tid)
    m = " ".join(str(text or "").split())[:MEMO_MAX] or None
    store.x("UPDATE threads SET memo=? WHERE id=?", (m, int(tid)))
    _changed(store)
    return {"ok": True, "id": int(tid), "memo": m}


def pin_project(store, name, on=True):
    name = " ".join(str(name or "").split())
    if not store.q("SELECT 1 FROM projects WHERE name=?", (name,)):
        raise KeyError(name)
    store.x("UPDATE projects SET pinned=? WHERE name=?", (time.time() if on else None, name))
    _changed(store)
    return {"ok": True, "name": name, "pinned": bool(on)}


def memo_of_job(store, jid):
    try:
        r = store.q("SELECT t.memo FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND "
                    "i.ref IN (?, IFNULL((SELECT parent FROM jobs WHERE id=?), -1)) AND IFNULL(t.memo,'')!='' LIMIT 1",
                    (int(jid), int(jid)))
    except Exception:
        return ""
    return (r[0]["memo"] or "") if r else ""


def job_note(store, jid):
    """worker 가 일 AI 지시문 끝에 붙인다(그 줄에 메모가 있을 때만)."""
    m = memo_of_job(store, jid)
    out = ("\n\n[이 줄에 사용자가 적어 둔 메모] " + m + "\n(이 줄의 일을 할 때 늘 염두에 둔다. 메모와 지금 부탁이 다르면 지금 부탁을 따른다.)") if m else ""
    try:   # proj2-1211 프로젝트 폴더들·이어 둔 키·환경 값 한 줄
        import projhome
        out += projhome.job_note(store, jid)
    except Exception as _oops_e:
        oops.note(_oops_e)
    return out


def bulk(store, worker, ids, do):
    if do not in DOS:
        raise ValueError("모르는 동작이에요: %s" % do)
    try:
        ids = list(dict.fromkeys(int(x) for x in ids or []))
    except (TypeError, ValueError):
        raise ValueError("줄 번호가 이상해요.")
    if not ids:
        raise ValueError("고른 줄이 없어요.")
    if len(ids) > BULK_MAX:
        raise ValueError("한 번에 %d줄까지 돼요." % BULK_MAX)
    done, failed = [], []
    for tid in ids:
        try:
            if do == "delete":
                import trash
                trash.delete_thread(store, worker, tid)
            elif do == "restore":
                import trash
                trash.restore_thread(store, tid)
            elif do in ("archive", "unarchive"):
                archive(store, tid, do == "archive", quiet=True)
            elif do in ("pin", "unpin"):
                pin(store, tid, do == "pin", quiet=True)
            elif do == "seen":
                import flow
                _row(store, tid)
                flow.seen(store, tid)
            elif do == "unseen":
                import notifseen
                _row(store, tid)
                notifseen.unseen(store, "thread:%d" % tid)
            done.append(tid)
        except KeyError:
            failed.append({"id": tid, "why": "그런 줄이 없어요"})
        except Exception as e:
            failed.append({"id": tid, "why": str(e)[:80] or type(e).__name__})
    _changed(store)
    return {"ok": not failed, "done": done, "failed": failed}


def install(srv):
    store = srv.STORE
    import dispatch
    dispatch.ensure(store)
    Bad = srv.Bad

    def body(h):
        return h.body() or {}

    def on_of(h):
        return body(h).get("on") is not False

    def wrap(fn):
        def r(h, qs, *g):
            try:
                return fn(h, *g)
            except KeyError:
                raise Bad(404, "그런 줄이 없어요.")
            except ValueError as e:
                raise Bad(400, str(e))
        return r

    def r_archived(h, qs, *g):
        rows = store.q("SELECT * FROM threads WHERE archived_at IS NOT NULL AND state!='hidden' ORDER BY archived_at DESC LIMIT 100")
        return {"threads": dispatch.threads_public(store, rows)}

    def r_ppin(h, qs, *g):
        try:
            return pin_project(store, body(h).get("name"), on_of(h))
        except KeyError:
            raise Bad(404, "그런 프로젝트가 없어요.")

    srv.ROUTES += [
        (r"/threads/(\d+)/pin", "POST", wrap(lambda h, tid: pin(store, int(tid), on_of(h)))),
        (r"/threads/(\d+)/archive", "POST", wrap(lambda h, tid: archive(store, int(tid), on_of(h)))),
        (r"/threads/(\d+)/memo", "POST", wrap(lambda h, tid: set_memo(store, int(tid), body(h).get("text")))),
        (r"/threads/archived", "GET", r_archived),
        (r"/threads/bulk", "POST", wrap(lambda h: bulk(store, srv.WORKER, body(h).get("ids"), body(h).get("do")))),
        (r"/projects/pin", "POST", r_ppin),
    ]
    return True
