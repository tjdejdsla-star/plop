"""승인과 실행 결과를 분리한다. 재시도는 실행 전 실패가 확인된 경우에만 한다."""
import json
import re
import threading
import time

KEY = "execution:%d"
RETRY = "기존 승인으로 남은 실행을 다시 시도해 줘."
LOCK = threading.RLock()
LABELS = {"failed": "끝내지 못했어요", "waiting": "연결을 기다리고 있어요", "retrying": "다시 해 보고 있어요",
          "action": "직접 확인해 주세요"}


def classify(text="", fail=None, safe=False):
    text = str(text or "")
    if re.search(r"사용자.{0,12}(?:거절|취소)|user.{0,12}(?:rejected|cancel)|approval denied|승인.{0,6}거절", text, re.I):
        return "action", "실행이 취소됐어요. 같은 요청을 다시 보내지 않아요.", False
    if re.search(r"승인\s*창|approval.*(?:unavailable|not available)|elicitation|non.interactive", text, re.I):
        return "action", "연결 서비스에서 직접 승인을 확인해야 해요.", False
    if fail == "login" or re.search(r"로그인|인증|invalid_grant|접근.*거부|권한.*(?:거절|막|없)|permission denied", text, re.I):
        return "action", "연결된 계정의 로그인과 접근 권한을 확인해야 해요.", False
    if re.search(r"거절|취소|rejected|cancelled|canceled", text, re.I):
        return "action", "실행이 취소됐어요. 같은 요청을 다시 보내지 않아요.", False
    if fail == "down" or re.search(r"연결|network|connection|일시|응답.*없", text, re.I):
        return "waiting", "연결되지 않아 실행을 마치지 못했어요.", safe
    said = text.strip().split("\n")[0]
    if re.search(r"[가-힣].*요\.?$", said) and len(said) <= 120:   # plop 이 사람에게 적은 까닭
        return "failed", said, False
    return "failed", "실행을 마치지 못했어요. 앞선 처리 결과를 확인해야 해요.", False


def current(store, job, *, fresh=False):
    jid = int(job["id"])
    if job.get("status") == "canceled":
        return {}
    import thread_read
    page = None if fresh else thread_read.current(store)
    metadata = page.execution_meta if page and jid in page.by_id else None
    get = metadata.get if metadata is not None else store.get
    consent = get("ship_done:%d" % jid) or {}
    approved = bool(consent and consent.get("finished") == job.get("finished"))
    rec = get(KEY % jid) or {}
    if rec and rec.get("finished") == job.get("finished"):
        return _again(job, dict(rec, approved=bool(approved or rec.get("approved"))))
    fr = get("fixrelease:%d" % jid) or {}
    if fr.get("approved") and fr.get("phase") in ("applying", "retrying", "interrupted"):
        stopped = fr["phase"] == "interrupted"
        return dict(state="failed" if stopped else "retrying", approved=True, can_retry=stopped,
                    reason="승인한 수정본을 합치다 멈췄어요." if stopped else "승인한 수정본을 합치고 있어요.", fix=True)
    # 과거 기록도 승인한 차례라는 근거가 있을 때만 복원한다.
    import shipgate
    outcome = (consent.get("outcome") or "done") if approved else None
    if metadata is None:
        outcome = shipgate.last_outcome(store, jid, job)
    if outcome == "blocked":
        state, reason, retry = classify(shipgate._round_text(job) + " " + str(job.get("error") or ""))
        return dict(state=state, reason=reason, can_retry=retry, approved=True)
    if job.get("status") == "failed":
        state, reason, retry = classify(job.get("error"))
        return _again(job, dict(state=state, reason=reason, can_retry=retry))
    return {}


def _again(job, rec):
    """승인한 실행도, 보내다 끊긴 것도 아닌 그냥 멈춘 일: 까닭은 일에 적힌 말 그대로, 사람이 '다시 하기'로 하던 데서 이어 할 수 있다."""
    if job.get("status") == "failed" and not guarded(rec):
        rec["again"] = True
        rec["reason"] = str(job.get("error") or "").strip() or rec["reason"]
    return rec


def guarded(rec):
    """이 기록이 보통 '다시 하기'·'AI 바꿔 다시'를 막아야 하는가. 승인한 실행, 도구를 쓰다 연결이 끊긴 것(겹쳐 보낼 수 있음),
    자동 재시도 중, 다시 시도 단추가 따로 있는 것만 막는다. 그냥 실패까지 막으면 멈춘 일을 다시 할 길이 없다(12-17 점검 높음 5)."""
    return bool(rec) and bool(rec.get("approved") or rec.get("can_retry") or rec.get("state") in ("retrying", "waiting"))


def record_failure(store, job, result, *, resumed=False):
    """도구·텍스트 이벤트가 없던 최초 실행의 연결 실패만 자동 복구한다."""
    jid = job["id"]
    old = store.get(KEY % jid) or {}
    safe = (result.get("acted") is False and not resumed and result.get("fail") == "down")
    text = str(result.get("text") or "")
    state, reason, retry = classify(text if len(text) <= 300 else "", result.get("fail"), safe)
    attempts = int(old.get("attempts") or 0)
    auto = retry and attempts < 2
    rec = dict(state="retrying" if auto else state, reason=reason, can_retry=retry,
               finished=job.get("finished"), attempts=attempts,
               retry_at=time.time() + (5 if attempts == 0 else 20) if auto else None)
    if auto:
        rec["reason"] = "연결이 끊겨 잠시 뒤 자동으로 다시 시도해요."
    store.set(KEY % jid, rec)


def record_blocked(store, job, text, approved=False):
    state, reason, retry = classify(text)
    store.set(KEY % int(job["id"]), dict(state=state, reason=reason, can_retry=retry,
                                       approved=approved, finished=job.get("finished")))


def _guidance(job, rec):
    plan = job.get("plan") or []
    if isinstance(plan, str):
        try:
            plan = json.loads(plan)
        except (TypeError, ValueError):
            plan = []
    if not isinstance(plan, list):
        plan = []
    rows = [p for p in plan if isinstance(p, dict)]
    # 이어서 한 차례의 완료만 쓴다. 이전 차례의 완료를 이번 차례로 오인하지 않는다.
    if rows:
        turn = rows[-1].get("followup") or 0
        rows = [p for p in rows if (p.get("followup") or 0) == turn]
    done = next((str(p.get("t") or "").strip() for p in reversed(rows)
                 if p.get("s") == "d" and str(p.get("t") or "").strip()), "")
    done = re.sub(r"\s+", " ", done)[:80]
    if rec.get("again"):
        return " ".join(s for s in (rec.get("reason"), "「%s」 단계까지는 했어요." % done if done else "") if s), "다시 하기를 누르면 하던 데서 이어서 해요."
    completed = "‘%s’ 단계를 마쳤어요." % done if done else "어디까지 끝났는지 확인하지 못했어요."
    state = rec.get("state")
    if state == "retrying":
        next_step = "실행 상태를 계속 확인해요."
    elif rec.get("can_retry"):
        next_step = "다시 시도 단추로 이어서 할 수 있어요."
    elif state == "action":
        next_step = rec.get("reason") or "필요한 조치를 확인해야 해요."
    elif state == "waiting":
        next_step = "연결과 앞선 처리 결과를 확인해야 해요."
    else:
        next_step = "앞선 처리 결과를 확인해야 해요."
    return completed, next_step


def public(store, job):
    rec = current(store, job)
    if not rec:
        return None
    completed, next_step = _guidance(job, rec)
    return {k: v for k, v in dict(state=rec["state"], label=LABELS[rec["state"]],
                                reason=rec["reason"], can_retry=bool(rec.get("can_retry") or rec.get("again")),
                                approved=bool(rec.get("approved")), completed=completed,
                                next_step=next_step).items()}


def actions(store, job, items):
    rec = current(store, job)
    if not guarded(rec):
        return items
    # 실행 보류 때 AI가 쓴 재전송/올리기나 AI 바꾸기 단추가 되살아나지 않는다.
    from engines.codex import DESKTOP_ACTION
    out = [b for b in items if b.get("id") not in ("ship", "install", "retry", "rerun", "redo", "execution-retry")
           and (b.get("do") != "follow" or b.get("text") == DESKTOP_ACTION)]
    if rec.get("can_retry") and rec["state"] != "retrying":
        out.insert(0, dict(id="execution-retry", label="다시 시도", do="follow" if job["status"] == "done" else "retry",
                           text=RETRY, place="dock", primary=True))
    return out


def decorate(store, job, target):
    state = public(store, job)
    if state:
        target["execution"] = state
        report = target.get("report")
        if not isinstance(report, dict):
            report = {"head": target.get("summary") or job.get("summary") or "실행을 마치지 못했어요."}
        target["report"] = dict(report, execution=state)
        target["next"] = actions(store, job, target.get("next") or [])


def retry(worker, jid, automatic=False):
    """오래된 단추·중복 클릭·취소 후 재시도를 서버에서 다시 거른다."""
    store = worker.store
    with LOCK:
        job = store.job(jid) or {}
        rec = current(store, job, fresh=True) if job else {}
        if (job.get("status") not in ("done", "failed") or not rec.get("can_retry")
                or automatic != (rec.get("state") == "retrying")):
            return False
        if rec.get("fix"):
            import fixrelease
            return fixrelease.approve(worker, jid, fixrelease.state(store, jid).get("aid"))
        import shipgate
        previous = store.get(shipgate.SHIP_DONE % jid) or {}
        grant = previous.get("grant")
        if grant:
            # 원래 승인 시각을 보존한다. 서비스 승인이나 권한을 새로 부여하지 않는다.
            if time.time() - float(grant.get("at") or 0) >= shipgate.OK_FOR:
                store.set(KEY % jid, dict(rec, state="action", reason="실행 권한의 유효 시간이 지났어요.",
                                         can_retry=False, retry_at=None))
                return False
            store.set(shipgate.SHIP_OK % jid, grant)
        text = shipgate.ship_text("사용자", grant.get("what") or "준비한 것", "앞서") if grant else "멈췄던 일이다. 실행 전에 연결이 끊겼다. 남은 작업을 이어서 해 줘."
        store.set(KEY % jid, dict(rec, state="retrying", reason="남은 실행을 다시 시도하고 있어요.",
                                 can_retry=False, retry_at=None, attempts=int(rec.get("attempts") or 0) + 1))
        store.update_job(jid, status="queued", step=1, error=None, followup=text)
        worker.wake.set()
        return True


def tick(worker):
    now = time.time()
    for row in worker.store.q("SELECT id FROM jobs WHERE status='failed'"):
        rec = worker.store.get(KEY % row["id"]) or {}
        if rec.get("state") == "retrying" and rec.get("retry_at") and rec["retry_at"] <= now:
            retry(worker, row["id"], automatic=True)
