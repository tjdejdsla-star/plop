"""공통 상태를 구성하는 읽기 경로. 설정·알림·쓰기 경로와 분리한다.

Store.state → snapshot (한 시점의 작업, 허가, 완료, 대화) → 실시간 상태 → 기존 확장.
목록 정렬과 공개할 필드는 여기서 정한다. 저장 행 자체를 응답에 넣지 않는다.
"""
from datetime import datetime
import json
import sqlite3

import app_receipts
import codex_display
import oops
import store as store_module
from thread_read import grouped, select_ids


ACTIVE = """
    SELECT * FROM jobs WHERE parent IS NULL AND IFNULL(kind,'')!='quick'
      AND (status IN ('planning','queued','running','failed') OR (status='done' AND finished>?))
    ORDER BY (status='done') DESC, (status='running') DESC, pos
"""
RECENT = """
    SELECT d.*, j.pick jpick, j.engine, j.model, j.session_id, j.started, j.finished, j.status,
           j.rate jrate, j.report jreport, j.handoff jhandoff
    FROM done d LEFT JOIN jobs j ON j.id=d.job_id ORDER BY d.at DESC,d.id DESC LIMIT 30
"""


def _topics(store, ids):
    try:
        return {r["ref"]: r["project"] or None for r in select_ids(store, """
            SELECT i.ref,t.project FROM thread_items i JOIN threads t ON t.id=i.thread
            WHERE i.kind='job' AND t.state!='hidden' AND i.ref IN ({ids})
        """, ids)}
    except sqlite3.OperationalError:   # 대화 기능을 아직 연결하지 않은 저장소
        return {}


def _ask_jobs(store, asks):
    # 허가 요청은 미션의 상위 작업까지 필요하고 긴 결과 원문은 필요 없다.
    sql = "SELECT id,title,raw,plan,parent FROM jobs WHERE id IN ({ids})"
    jobs = {}
    ids = {a["job_id"] for a in asks if a["job_id"]}
    for _ in range(2):
        for row in select_ids(store, sql, ids):
            j = dict(row)
            j["plan"] = json.loads(j["plan"] or "[]")
            jobs[j["id"]] = j
        ids = {j["parent"] for j in jobs.values() if j["parent"]} - jobs.keys()
    return jobs


def _ask_card(a, job, now):
    d = {"id": a["id"], "kind": a["kind"], "title": a["title"], "what": a["what"], "from": a["frm"]}
    if a["mac"]:
        d["mac"] = True
    if a["sig"]:
        d["remember"] = True  # 허락하면 같은 종류는 다음부터 묻지 않음
    if a["cat"]:
        d["cat"] = a["cat"]   # 허락 설정의 종류 (GET /permissions 의 items[].id)
        if a["cat"] in store_module.CARD_ALWAYS and a["sig"] and not a["mac"]:
            d["can_always"] = True  # 카드에서 "이런 일은 앞으로 묻지 않기"를 보여도 되는 종류 (보내기·설치·작업 폴더 밖 고치기는 설정에서만)
    if a["why"]:
        d["why"] = a["why"]   # 왜 묻는지 한 줄
    # v1.11.3: 어느 일에서(job), AI 가 적은 까닭(say), 플롭이 읽은 것(does), 허용하면·거절하면(if_yes·if_no), 원래 명령(detail)
    if job:
        d["job"] = job
    try:
        more = json.loads(a["more"]) if a["more"] else None
    except (ValueError, TypeError):
        more = None
    if isinstance(more, dict):
        for k in ("say", "does", "if_yes", "if_no", "detail"):
            if more.get(k):
                d[k] = more[k]
        for k, head in (("if_yes", "허용하면 "), ("if_no", "거절하면 ")):   # 앱이 앞말을 붙여 보여 준다
            if str(d.get(k) or "").startswith(head):
                d[k] = d[k][len(head):]
        # 사본 올리기에서 같은 설명이 두 번 오는 경우 기존 앱에도 한 번만 보낸다.
        if more.get("ship") and d.get("why") and d.get("if_yes") == d["why"]:
            d.pop("if_yes")
        if more.get("brief") or more.get("ship") or a["kind"] == "고르기":
            try:
                import brief as _brief
                d.update(_brief.public(more))
            except Exception as _oops_e:
                oops.note(_oops_e)
        src = more.get("src")
        if isinstance(src, dict):   # v1.11.6: 플롭 밖에서 도는 AI 세션이 묻는 카드. 늘 직접 정한다.
            d["src"] = {k: src[k] for k in ("app", "label", "where", "cwd", "mode") if src.get(k)}
            d.pop("can_always", None)
            d.pop("remember", None)
            if src.get("until"):
                d["left_min"] = max(0, int((float(src["until"]) - now) // 60))
    if a["expires"] and "src" not in d:
        d["left_min"] = max(0, int((a["expires"] - now) // 60))  # 이만큼 지나면 답이 없는 것으로 치고 넘어감
    return d


def _done_card(r, latest, receipts, tproj):
    t = datetime.fromtimestamp(r["at"])
    d = {"title": r["title"], "at": t.strftime("%H:%M"), "day": t.strftime("%Y-%m-%d"), "cat": r["cat"]}
    if r["job_id"]:
        d["id"] = r["job_id"]
    if r["path"]:
        d["path"] = r["path"]
    if r["summary"]:
        d["summary"] = r["summary"]
    pick = codex_display.display_pick(dict(r, pick=r["jpick"]))
    if pick:
        d["pick"] = {k: pick[k] for k in ("engine", "label", "why", "model", "model_label", "effort", "effort_label", "effort_step", "effort_of") if pick.get(k) is not None}
    if r["jrate"]:
        d["rate"] = r["jrate"]   # 좋아요 1 · 별로 -1 (v1.10)
    if r["job_id"] and r["job_id"] in tproj:
        if tproj[r["job_id"]]:
            d["topic"] = tproj[r["job_id"]]
    elif r["topic"]:
        d["topic"] = r["topic"]   # plopfix-88
    d["notif_stamp"] = t.strftime("%Y-%m-%d %H:%M:%S")
    if r["fresh"]:
        d["fresh"] = True   # plopfix-196: 아직 열어 보지 않았다

    # jobs.report는 매 차례 덮어쓰므로 앞선 결과는 자체 요약을 쓴다.
    d["done_id"] = r["id"]
    rep = store_module._report_card(r["jreport"]) if latest and r["status"] in ("done", "canceled") else None
    if latest:
        rec = app_receipts.confirmed(receipts, r["job_id"], r["at"], r["id"])
        if rec:
            d["summary"] = rec["summary"]
            d["notif_stamp"] = datetime.fromtimestamp(float(rec["in_at"])).strftime("%Y-%m-%d %H:%M:%S")
            d["app_delivery"] = app_receipts.delivery(rec)
            rep = app_receipts.project(rep, rec)
    if rep:
        d["report"] = rep   # 1.15 끝남 카드: 한 일 한 문장 + 전과 후
    if r["job_id"]:
        try:   # super-1210 슈퍼권한을 쓴 횟수 (끝난 일 줄의 표시. 쓴 곳 목록은 GET /jobs/:id 의 job.super)
            import superpower
            su = superpower.used(r["job_id"])
            if su:
                d["super"] = su
        except Exception as _oops_e:
            oops.note(_oops_e)
    return d


def _job_cards(store, rows, waiting, tproj, receipts):
    project_ids = [r["id"] for r in rows if r["kind"] == "project"]
    children = grouped((store.decode_child(r) for r in select_ids(
        store, "SELECT * FROM jobs WHERE parent IN ({ids}) ORDER BY id", project_ids)), "parent")
    try:
        import dispatch as _disp_mod
    except Exception:
        _disp_mod = None
    jobs = []
    for r in rows:
        d = store.job_public(dict(r), tproj=tproj, receipts=receipts,
                             children=children.get(r["id"], ()), waiting=waiting)
        if r["id"] not in tproj and d.get("topic") and _disp_mod:
            try:   # plopfix-312: 아직 줄에 붙기 전(planning)에도 후보·별칭 이름으로 새지 않게 정규 프로젝트로 맞춤
                p = _disp_mod.project_row(store, d["topic"])
                if p and p.get("state") == "on":
                    d["topic"] = p["name"]
                elif p and p.get("state") == "maybe":
                    d.pop("topic", None)
            except Exception as _oops_e:
                oops.note(_oops_e)
        if r["id"] in waiting:
            d["waiting"] = True
        jobs.append(d)
    return jobs


def snapshot(store, now):
    """호출자가 저장소 잠금을 잡는다. 같은 요청에서만 공유한다."""
    active = store.q(ACTIVE, (now - store_module.KEEP_DONE_SEC,))
    recent = store.q(RECENT)
    pending = store.q("SELECT * FROM asks WHERE status='pending' ORDER BY id")
    # 만료 직후 정리 전까지 대기 표시는 유지하되 카드 자체는 숨긴다.
    waiting = {a["job_id"] for a in pending if a["blocking"]}
    visible = [a for a in pending if a["expires"] is None or now < a["expires"]]
    linked = _ask_jobs(store, visible)
    topics = _topics(store, [j["id"] for j in active] + [r["job_id"] for r in recent if r["job_id"]])
    receipts = app_receipts.records(store)
    jobs = _job_cards(store, active, waiting, topics, receipts)
    asks = [_ask_card(a, store.ask_job(a["job_id"], linked), now) for a in visible]
    seen, done = set(), []
    import notifkey   # notif-1217: 칸·열쇠는 한 곳(notifkey)에서
    for row in recent:
        d = _done_card(row, row["job_id"] not in seen, receipts, topics)
        d["place"] = notifkey.done_place(store, d)
        done.append(d)
        seen.add(row["job_id"])
    usage = store.usage_fn(store) if store.usage_fn else {
        "week": None, "five": None, "gemini": 0, "days": store.done_days()}
    return {"jobs": jobs, "asks": asks, "done": done, "usage": usage, "talk": store.talk_list(),
            "mine": store.mine_list(), "worker": "idle", "msgs": notifkey.fold_store(store),
            "agents": store.agent_list(), "today": store.today_get(), "feedback": store.feedback_list(limit=20)}
