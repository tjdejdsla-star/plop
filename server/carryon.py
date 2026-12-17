# -*- coding: utf-8 -*-
"""끝낸 일에 이어서 고치기 (carryon, 1.16.4).

사용자 2026-11-30 17:38: "플롭에서 끝낸 일을 바탕으로 피드백 주면 처음부터 다시 하는 문제도 해결해 줘."

실제 기록에서 본 까닭 (2026-11-30, 일 #224·233·238·269 등)
1. 뒤에 온 말이 고칠 수 있는 "앞 일" 목록에 큰 일(미션으로 나눈 일, kind=project)이 빠져 있었다.
   그래서 "광고영상 파일로 보내줘"(#269)가 #233 에 이어지지 못하고 새 일로 처음부터 찾았다.
2. 끝낸 일에 이어 시키던 것이 멈추면(다시 켜기, 그만두기) 그 일이 '그만둠'이 되어, 그 뒤에는 이어 시킬 수 없었다(#224·233).
3. 하는 중·기다리는 일이 많으면(동시 10개) 최근 끝낸 일이 앞 일 목록 25개 밖으로 밀렸고, 6시간이 지나면 아예 빠졌다.
4. 이어서 시킬 때 하던 대화를 못 이으면(다른 AI 가 맡음, Gemini 가 지난 대화를 못 찾음) 처음 지시 + 이어 시킨 말 + 결과 끝 3000자만 받아,
   결과 파일이 어디 있는지 모르고 처음부터 다시 만들었다.
5. 결과를 놓고 하던 대화에서 새 일로 넘어간 말은 쪽지만 붙고, 그 결과 자체는 받지 못했다.

고친 것 (worker 는 고치지 않고 바깥에서 감싼다. talkabout.install 끝에서 부른다)
- _amend_targets: 하는 중·기다림 20개 + 최근 24시간 끝낸 일 15개를 따로 싣는다. 큰 일도, 이어 하다 멈춰 '그만둠'이 된 끝낸 일도 넣는다.
  지금 결과를 놓고 이야기하는 일은 맨 앞에 "지금 보는 결과"로 싣는다. 끝낸 일에는 요약 한 토막을 붙여 나누기 AI 가 알아보게 한다.
- _amend: 결과가 있는데 '그만둠/멈춤'이 된 일도 끝낸 일처럼 이어서 시킨다.
- _others_text: 끝낸 일에 이어 시키는 차례면 "앞서 낸 결과"(결과 파일의 온전한 위치, 요약, 보고, 처음 맡긴 말)와
  "처음부터 다시 만들지 말고 그 파일 위에서 고친다"를 지시 끝에 붙인다. 하던 대화를 이어도, 못 이어도 같은 것을 받는다.
  결과를 놓고 하던 대화에서 새 일로 넘어간 말(kv carry:<새 일>)이면 그 앞 일의 결과를 같은 식으로 붙인다.
- _run_one: 끝낸 일에 이어 시키던 것이 그만둠으로 끝나면 '끝남'으로 되돌린다(앞 결과는 그대로이므로). 바꾼 요청 때문에 멈춘 것은 그대로 둔다.
"""
from __future__ import annotations
import hooks  # c2-1210 본체에 끼어드는 자리
import oops  # c1-1210
import json, os, sys, time

CARRY = "carry:%d"            # 새 일 번호 → {"job": 바탕이 된 앞 일 번호}
DONE_H = 24 * 3600            # 이만큼 안 된 끝낸 일까지 "앞 일"로 본다 (예전 6시간)
ACTIVE_N, DONE_N = 20, 15
SKIP_HEADS = ("[시안 고름]", "[시안 다시]")   # 시안 고르기(drafts.py)가 따로 안내하는 이어 시키기


def has_result(j):
    """끝낸 결과가 있는 일인가: 끝남, 또는 끝낸 뒤 이어 하다 멈춰 그만둠·멈춤이 된 일."""
    if not j:
        return False
    if j.get("status") == "done":
        return True
    return j.get("status") in ("canceled", "failed") and bool(j.get("summary") or j.get("path"))


def _report(j):
    rep = j.get("report")
    if isinstance(rep, str):
        try:
            rep = json.loads(rep)
        except ValueError:
            rep = {"head": rep}
    if not isinstance(rep, dict):
        return []
    out = []
    if rep.get("head"):
        out.append("- 보고 한 줄: %s" % str(rep["head"])[:300])
    ch = rep.get("changes")
    if isinstance(ch, list) and ch:
        items = []
        for x in ch[:4]:
            if isinstance(x, dict):
                items.append(" → ".join(str(x.get(k)) for k in ("before", "after") if x.get(k)))
            else:
                items.append(str(x))
        out.append("- 바뀐 것: %s" % "; ".join(i[:160] for i in items if i))
    if rep.get("missed"):
        out.append("- 못 한 것: %s" % str(rep["missed"])[:300])
    return out


def _file_line(j, work_dir):
    p = j.get("path")
    if not p:
        return []
    full = p if os.path.isabs(p) else os.path.join(work_dir, p)
    return ["- 결과 파일: %s%s" % (full, "" if os.path.exists(full) else " (지금은 그 자리에 없음. 비슷한 이름을 찾아본다)")]


def prior_lines(j, work_dir):
    lines = ["- 일: #%d %s" % (j["id"], j.get("title") or "")]
    lines += _file_line(j, work_dir)
    if j.get("summary"):
        lines.append("- 요약: %s" % " ".join(str(j["summary"]).split())[:400])
    lines += _report(j)
    if j.get("raw"):
        lines.append("- 처음 맡긴 말: %s" % " ".join(str(j["raw"]).split("\n\n[첨부]")[0].split())[:300])
    return lines


def follow_block(j, work_dir):
    """끝낸 일에 이어 시키는 차례에 붙이는 말."""
    return "\n".join(["", "", "[앞서 끝낸 결과 - 이어서 고치는 차례]",
                      "이 일은 이미 한 번 끝냈다. 지금은 사용자가 그 결과를 보고 준 말(위에 적힌 이어서 시키는 말)을 반영하는 차례다.",
                      "처음부터 다시 조사하거나 새로 만들지 않는다. 아래 결과 파일과 앞서 고친 파일을 먼저 열어 지금 상태를 보고, "
                      "이미 된 것은 살리고 말한 부분만 고치거나 더한다. 따로 새 파일을 만들라는 말이 없으면 그 결과 파일을 고친다."]
                     + prior_lines(j, work_dir)
                     + ["요약에는 이번에 무엇을 고쳤는지를 적는다(처음 한 일을 다시 늘어놓지 않는다)."])


def base_block(a, work_dir):
    """결과를 놓고 하던 대화에서 새 일로 넘어간 말에 붙이는 말."""
    return "\n".join(["", "", "[이 부탁의 바탕이 된 앞 결과]",
                      "사용자가 끝낸 일 #%d 의 결과를 놓고 이야기하다가 이 부탁을 했다. 그 결과를 먼저 열어 보고 그 위에서 한다. "
                      "그 결과로 이미 된 것을 처음부터 다시 만들거나 다시 조사하지 않는다." % a["id"]]
                     + prior_lines(a, work_dir))


def install(store, worker, talk_about_now=None):
    import worker as worker_mod
    work_dir = getattr(worker_mod, "WORK_DIR", "") or os.path.expanduser("~/Work")
    fix_tag = getattr(worker_mod, "PLOPFIX_TAG", "")
    att = getattr(worker_mod, "ATT_MARK", "\n\n[첨부]")

    def short(r):
        return " ".join(str(r.get("body") or r.get("raw") or "").replace(fix_tag, "").split(att)[0].split())

    # ---- 1. 뒤에 온 말이 고칠 수 있는 앞 일
    def amend_targets(eid):
        cond = "IFNULL(entry_id,-1)<? AND IFNULL(kind,'') IN ('','project') AND parent IS NULL"
        act = [dict(r) for r in store.q("SELECT id, title, body, raw, status, topic FROM jobs WHERE " + cond + " "
                      "AND status IN ('planning','queued','running') ORDER BY id DESC LIMIT %d" % ACTIVE_N, (eid,))]
        done = [dict(r) for r in store.q("SELECT id, title, body, raw, status, summary, topic FROM jobs WHERE " + cond + " AND finished>? "
                       "AND (status='done' OR (status IN ('canceled','failed') AND (summary IS NOT NULL OR path IS NOT NULL))) "
                       "ORDER BY finished DESC LIMIT %d" % DONE_N, (eid, time.time() - DONE_H))]
        name = {"planning": "받음", "queued": "기다림", "running": "하는 중"}
        out, seen = [], set()
        try:
            cur = talk_about_now() if talk_about_now else None
        except Exception:
            cur = None
        if cur and cur.get("job"):
            j = store.job(int(cur["job"]))
            if j and j.get("parent") is None and has_result(j) and (j.get("entry_id") or -1) < eid:
                out.append({"id": j["id"], "s": "끝남, 지금 사용자가 보고 이야기하는 결과", "title": j["title"], "p": j.get("topic") or "",
                            "body": (short(j)[:120] + (" → " + " ".join(str(j["summary"]).split())[:80] if j.get("summary") else ""))})
                seen.add(j["id"])
        for r in act:
            if r["id"] not in seen:
                out.append({"id": r["id"], "s": name[r["status"]], "title": r["title"], "p": r.get("topic") or "", "body": short(r)[:160]})
                seen.add(r["id"])
        for r in done:
            if r["id"] not in seen:
                out.append({"id": r["id"], "s": "끝남", "title": r["title"], "p": r.get("topic") or "",
                            "body": short(r)[:120] + (" → " + " ".join(str(r["summary"]).split())[:80] if r.get("summary") else "")})
                seen.add(r["id"])
        return out

    worker._amend_targets = amend_targets

    # ---- 2. 결과가 있는데 그만둠·멈춤이 된 일도 이어서 시키기
    raw_amend = worker._amend

    def amend(old, new, text, same=False, redo=False):
        j = store.job(old)
        if j and old != new and j.get("status") in ("canceled", "failed") and has_result(j):
            store.update_job(old, quiet=True, status="done", step=4, error=None, followup=None)
        return raw_amend(old, new, text, same, redo=redo)

    worker._amend = amend

    # ---- 3. 이어 시키는 차례에 앞 결과를 붙이기
    raw_others = worker._others_text

    def others_text(jid):
        base = raw_others(jid)
        try:
            j = store.job(jid)
            if not j or j.get("kind") == "review":
                return base
            fu = str(j.get("followup") or "")
            if fu and (j.get("summary") or j.get("path")):
                if fu.lstrip().startswith(SKIP_HEADS):
                    return base
                return base + follow_block(j, work_dir)
            if not fu:
                c = store.get(CARRY % jid) or {}
                a = store.job(int(c["job"])) if c.get("job") else None
                if a and a["id"] != jid and has_result(a):
                    return base + base_block(a, work_dir)
        except Exception as e:
            sys.stderr.write("[hub] carryon 앞 결과 붙이기: %s\n" % type(e).__name__)
        return base

    worker._others_text = others_text

    def restore_result(jid, job, quiet=False, expected=None):
        # 취소 시각이 새 결과 시각으로 둔갑하면 이미 확인한 알림이 되살아난다.
        prior = store.q("SELECT at FROM done WHERE job_id=? ORDER BY at DESC, id DESC LIMIT 1", (jid,))
        when = {"finished": prior[0]["at"]} if prior else {}
        import fixrelease
        fixrelease.interrupted(store, jid)
        store.update_job(jid, quiet=quiet, expected_status=expected, status="done", step=4, error=None, followup=None,
                         plan=store.drop_pending_followup_plan(job), **when)
        return (store.job(jid) or {}).get("status") == "done"

    # ---- 4. 이어 시키던 것이 그만둠으로 끝나면 끝남으로 되돌리기
    def run_one(raw_run_one, jid, *a, **k):   # c2-1210 끼울 자리 worker._run_one (모든 인자 그대로)
        j0 = store.job(jid) or {}
        was = bool(j0.get("followup") and (j0.get("summary") or j0.get("path")))
        out = raw_run_one(jid, *a, **k)
        if was and out != "next":
            try:
                j = store.job(jid)
                if j and j["status"] == "canceled" and jid not in getattr(worker, "amends", {}):
                    restore_result(jid, j, quiet=True)
                    store.note(jid, "이어서 고치던 것을 멈췄어요. 앞서 낸 결과는 그대로 있어요.", quiet=True)
                    store.changed()
            except Exception as e:
                sys.stderr.write("[hub] carryon 되돌리기: %s\n" % type(e).__name__)
        return out

    hooks.around(worker, "_run_one", run_one, by="carryon")

    # ---- 5. 아직 시작 전인 이어 시키기를 그만두면 끝남으로 (앞 결과는 그대로)
    raw_cancel = worker.cancel

    def cancel(jid):
        j = store.job(jid)
        if j and j["status"] in ("planning", "queued") and j.get("followup") and (j.get("summary") or j.get("path")):
            with worker.lock:
                busy = jid in worker.active
            # 확인과 쓰기 사이에 일이 시작됐으면 status 가 바뀌어 쓰지 않는다: 그때는 보통 그만두기로(12-17 점검 중간)
            if not busy and restore_result(jid, j, expected=j["status"]):
                store.note(jid, "이어서 시키려던 것을 그만뒀어요. 앞서 낸 결과는 그대로 있어요.", quiet=True)
                store.changed()
                return True
        return raw_cancel(jid)

    worker.cancel = cancel
    return True


def mark(store, new_jid, base_jid):
    """결과를 놓고 하던 대화에서 새 일로 넘어간 말: 새 일이 그 앞 결과를 받게 적어 둔다."""
    try:
        if new_jid and base_jid and int(new_jid) != int(base_jid):
            store.set(CARRY % int(new_jid), {"job": int(base_jid), "at": time.time()})
    except Exception as _oops_e:
        oops.note(_oops_e)
