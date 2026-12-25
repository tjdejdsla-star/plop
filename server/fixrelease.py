"""plop 사본과 앱 고침에 같은 결정을 한 번만 적용한다."""
import hashlib
import os
import re
import threading
import time

import fixws
import json
import oldnames

KEY = "fixrelease:%d"
LOCK = threading.RLock()
BUTTON = "이 결과를 모든 해당 앱에 올려 줘. 승인 번호 "
PENDING = ("pick", "review", "applying")
STARTED = time.time()
GUIDE = """
[plop 반영 기준]
- 오타·글 잘림·기존 동작 오류처럼 고칠 답이 하나인 작은 수정은 묻지 않는다. 해당하는 웹·윈도우 공용 화면, 맥·아이폰의 동작을 각각 시험하고 근거에 구분해 적는다.
- 사용자가 직접 보고 고르거나 다듬을 변경은 사본에서만 준비한다. 여러 안이면 기존 '시안:' 줄로 보여 주고, 한 안이거나 고른 안을 완성했으면 전후 모습이나 결과와 함께 '올리기: 바뀔 내용 | 확인한 것' 한 줄을 남긴다. 승인 전에는 반영했다고 쓰지 않는다.
- 앱 수정 요청서를 저장해도 기기에는 설치되지 않는다. 설치를 시작하지 않았다면 사용자에게 남은 수정과 설치 대기 이유를 분명히 알린다. 실제로 진행한 단계와 막힌 원인을 진행 기록에 남긴다. 기기별 설치와 실행을 확인하기 전에는 완료로 알리지 않는다."""


def state(store, jid):
    return store.get(KEY % int(jid)) or {}


def pending(store, jid):
    return state(store, jid).get("phase") in PENDING


def mode(store, j, text):
    """super-end-1225 Super 로 맡긴 일은 저절로 반영하지 않고 마지막 카드의 답을 기다린다. 고르기는 추천대로 이미 정했다."""
    got = _mode(store, j, text)
    import lastask
    if not lastask.on(store, j["id"], j):
        return got
    import drafts
    from worker import WORK_DIR
    return "pick" if len(drafts.parse(text, WORK_DIR)) >= 2 or (drafts.record(store, j["id"]) or {}).get("state") == "open" else "review"


def _mode(store, j, text):
    import drafts, choice, shipgate
    from worker import WORK_DIR, Worker
    jid = j["id"]
    if (len(drafts.parse(text, WORK_DIR)) >= 2 or choice.LINE.search(text)
            or (drafts.record(store, jid) or {}).get("state") == "open"
            or store.q("SELECT id FROM asks WHERE job_id=? AND kind=? AND status='pending'", (jid, choice.KIND))):
        return "pick"
    # 확인할 것은 작은 고침에도 붙는 전후 사진이다. 승인과 구분한다.
    body = j.get("body") or ""
    amendment = body.rsplit(Worker.AMEND_HEAD, 1)[-1] if Worker.AMEND_HEAD in body else ""
    request = str(j.get("followup") or amendment or j.get("raw") or j.get("body") or j.get("title") or "")
    request = request.split("\n\n[첨부]")[0]
    # 이미 일어난 승인 뒤의 오류를 설명하는 말은 새 승인을 요청하는 말이 아니다.
    request = re.sub(r"(?:승인|허락)(?:을)?\s*(?:후|뒤)(?=\s*(?:(?:실행|전송|설치).{0,10})?(?:실패|오류|중단))", "실행", request)
    if re.search(r"(?:올리|반영하|적용하)지\s*마|먼저\s*(?:보여|물어)|보고\s*(?:고르|고를|결정|수정|정할)|"
                 r"(?:승인|허락)(?:을)?\s*(?:후|받|전|해|할)|(?:내가|직접)\s*확인|고른\s*뒤|확인\s*(?:후|받)|"
                 r"보고\s*나서|올리기\s*전에|선택\s*(?:후|뒤)|시안.*(?:보고|고르|보여)", request):
        return "review"
    if re.search(r"(?:바로\s*)?(?:올려|반영해|적용해)\s*(?:줘|주세요|라)?[.! ]*$", request):
        return "auto"
    tail = (text or "")[-4000:]
    if shipgate.parse(tail) or re.search(r"승인\s*(?:대기|필요)|선택\s*(?:대기|필요)|고르시면|골라\s*주세요", tail):
        return "review"
    if pending(store, jid) or re.search(r"직접\s*(?:보고|고르|선택|수정)|내가\s*(?:고|수정|선택)|고르게|골라\s*볼|"
                                        r"미리\s*보여|승인\s*필요|보여\s*줘|검토\s*후|^\[시안 고름\]", request):
        return "review"
    if re.search(r"(?:테마|색상|레이아웃|스타일|로고|아이콘|디자인|효과음|배치|화면).{0,14}(?:바꾸|바꿔|새로|만들|변경)|시안\s*(?:을|으로)?\s*(?:보여|만들)", request):
        return "review"
    if re.search(r"취향|골라|고를|꾸며|개편|새\s*기능|선택할|결정할|승인을|허락을", request):
        return "review"
    if re.search(r"오류|버그|오타|잘리|잘림|겹치|가려|깨져|안\s*(?:돼|되|보)|떨림|잘못|누락|복구", request):
        return "auto"
    if re.search(r"시안|승인|허락|결정|선택|다듬|디자인|색깔|레이아웃|새로\s*만들", request):
        return "review"
    return "auto"


def finish(worker, j, text):
    """보류면 True, 바로 합쳤으면 False, 겹쳐서 다시 작업해야 하면 None."""
    if prepare(worker, j, text):
        return True
    if worker._fix_merge(j["id"], j, text) is None:
        return None
    release(worker, j)
    return False


def fingerprint(here, jid, handoff):
    """승인 화면 이후 사본이나 앱 담당에게 줄 내용이 바뀌었으면 예전 허락을 쓰지 않는다."""
    digest = hashlib.sha256()
    for rel in fixws.changes(here, jid)[0]:
        digest.update(rel.encode() + b"\0")
        with open(os.path.join(fixws.work_dir(here, jid), rel), "rb") as f:
            digest.update(hashlib.sha256(f.read()).digest())
    if handoff:
        with open(handoff, "rb") as f:
            digest.update(hashlib.sha256(f.read()).digest())
    return digest.hexdigest()


def interrupted(store, jid):
    """미완료 병합을 설치 성공으로 기록하거나 적용 중으로 남겨 두지 않는다."""
    with LOCK:
        rec = state(store, jid)
        if rec.get("phase") not in ("applying", "retrying"):
            return
        store.set(KEY % jid, dict(rec, phase="interrupted", stopped=time.time()))
        store.note(jid, "최신판에 합치는 작업이 중단됐어요. 앞선 결과와 수정 사본은 보관했어요.", quiet=True)


def prepare(worker, j, text):
    """합치기 이전에 앱과 사본을 묶는다. 고르는 중이면 재시작과 앱 담당 전달도 보류한다."""
    from worker import HERE, WORK_DIR
    import flow
    store, jid = worker.store, j["id"]
    old = state(store, jid)
    up = getattr(worker, "app_updater", None)
    keys = up.affected(j, plop=True) if up else []
    import appcopy
    patch = appcopy.collect(HERE, jid)
    path = os.path.join(WORK_DIR, flow._appfix_rel(jid))
    handoff = path if os.path.isfile(path) and os.path.getmtime(path) >= (j.get("started") or j.get("created") or 0) - 60 else None
    if old.get("phase") in PENDING + ("retrying", "interrupted"):
        keys = sorted(set(keys + old["keys"]))
        handoff = handoff or old.get("handoff")
        if not patch and handoff and handoff == old.get("handoff"):
            patch = old.get("patch")
    waiting = old.get("phase") == "released" and (flow.appfix_all(store).get(str(jid)) or {}).get("state") == "wait"
    if waiting and not patch and handoff and old.get("handoff") == handoff:
        # 설치 문의가 앞선 수정 파일을 잃지 않도록 한다. 다른 요청서나 완료된 판은 제외한다.
        prior = old.get("patch")
        if prior and os.path.isfile(prior) and not os.path.islink(prior):
            with open(handoff, encoding="utf-8", errors="replace") as doc:
                if os.path.basename(prior) in doc.read():
                    patch = prior
    files = fixws.changes(HERE, jid)[0]
    phase = mode(store, j, text)
    reuse_approval = False
    if old.get("approved") and old.get("phase") in ("retrying", "interrupted"):
        reuse_approval = fingerprint(HERE, jid, handoff) == old.get("digest")
        phase = "auto" if reuse_approval else "review"
    if not (keys or handoff or files or phase == "pick"):
        if old and not waiting:
            store.set(KEY % jid, None)
        return False
    rec = {"phase": phase, "keys": keys, "handoff": handoff, "patch": patch if handoff else None, "at": time.time(),
           "server": any(f.endswith(".py") and not f.startswith("tests/") for f in files),
           "web": any(f.startswith("web/") for f in files)}
    if reuse_approval:
        rec.update(approved=True, digest=old.get("digest"), aid=old.get("aid"))
    if phase != "auto":
        rec["digest"] = fingerprint(HERE, jid, handoff)
    store.set(KEY % jid, rec)
    if up and keys:
        up.reserve(jid, keys)
    if phase != "auto":
        store.note(jid, "선택을 기다려요." if phase == "pick" else "결과를 확인하고 올리기를 누르면 해당 앱에 함께 반영해요.", quiet=True)
    return phase != "auto"


def release(worker, j, approved=False):
    import flow, plopdelivery
    store, jid = worker.store, j["id"]
    rec = state(store, jid)
    if not rec:
        return
    triple = plopdelivery.enabled() and plopdelivery.applies(rec)
    if rec["handoff"]:
        from worker import WORK_DIR
        path = rec["handoff"]
        flow.appfix_mark(store, jid, os.path.relpath(path, WORK_DIR), os.path.getmtime(path))
        if not rec["keys"]:
            store.note(jid, flow.APPFIX_NOW, quiet=True)
            record = flow.appfix_all(store).get(str(jid), {})
            if record.get("state") == "wait" and not triple:
                reason = ("수정본을 저장했어요. 앱 원본에 합치고 기기에 설치한 기록이 아직 없어요."
                          if rec.get("patch") else "수정 요청만 저장됐어요. 앱 코드와 설치 결과를 기다리고 있어요.")
                flow.appfix_progress(store, jid, "blocked", reason, record["at"])
    if rec["keys"]:
        worker.app_updater.release(j, approved, triple=triple)
    rec = dict(rec, phase="released", approved=bool(approved or rec.get("approved")))
    if triple:
        rec["dispatch_at"] = time.time()
    store.set(KEY % jid, rec)
    if rec["server"] or rec["web"]:
        with LOCK:
            checks = store.get("fixrelease_checks") or {}
            checks[str(jid)] = {"at": time.time(), "restart": rec["server"],
                                "waiting": ["웹", "윈도우"] + (["아이폰", "맥"] if rec["server"] else [])}
            store.set("fixrelease_checks", dict(list(checks.items())[-30:]))
    flow.bump()
    store.changed()


def delivered(store, agent):
    """반영 뒤 기기에 첫 상태를 정상 전송했을 때만 기록한다. 기기 식별자나 상태 내용은 남기지 않는다."""
    if agent.startswith(oldnames.MAC_APPS):
        client = "맥"
    elif agent.startswith(oldnames.PHONE_APP):
        client = "아이폰"
    elif "Windows NT" in agent:
        client = "윈도우"
    elif "Mozilla/" in agent:
        client = "웹"
    else:
        return
    with LOCK:
        checks = store.get("fixrelease_checks") or {}
        changed = False
        for jid, check in list(checks.items()):
            if check["restart"] and STARTED <= check["at"]:
                continue
            if client in check["waiting"]:
                check["waiting"].remove(client)
                store.note(int(jid), "%s에 반영 후 첫 상태를 보냈어요." % client, quiet=True)
                changed = True
                if not check["waiting"]:
                    checks.pop(jid)
        if changed:
            store.set("fixrelease_checks", checks)


def ask(store, jid, summary, text):
    import lastask, shipgate
    if lastask.on(store, jid):
        return   # 마지막 카드 한 장에 함께(lastask.settle)
    with LOCK:
        rec = state(store, jid)
        if rec.get("phase") != "review" or rec.get("aid"):
            return
        title = (store.job(jid).get("title") or "plop")[:40]
        what, how = shipgate.parse(text) or (summary[:80] or title, "")
        why = "웹·맥·아이폰·윈도우 중 해당하는 곳에 함께 반영해요. 미루면 사본만 보관해요."
        if rec.get("handoff") and not rec.get("keys"):
            why = "웹 변경은 반영하고 아이폰과 맥은 수정 대기에 등록해요. 앱 설치 여부는 이 대화에 따로 표시해요." if rec.get("web") else "아이폰과 맥의 수정 요청을 저장해요. 앱 설치 여부는 이 대화에 따로 표시해요."
        more = {"ship": True, "fix": True, "later": True, "say": summary[:180], "does": [what],
                "yes_label": "올리기", "no_label": "나중에", "if_yes": why}
        aid = store.add_ask(shipgate.KIND, "'%s' 올릴까요" % title, how or what, title,
                            job_id=jid, blocking=False, timeout=0, why=why, more=more)
        store.set(KEY % jid, dict(rec, aid=aid, summary=store.job(jid)["summary"]))
        store.set(shipgate.SHIP_CARD % jid, {"aid": aid, "at": time.time(), "what": what})
        store.changed()


def button(worker, jid, text):
    """결과 단추와 승인 카드 모두 같은 번호를 쓴다. 미룬 뒤에도 결과에서 올릴 수 있다."""
    store = worker.store
    with LOCK:
        rec = state(store, jid)
        aid = rec.get("aid")
        if not aid or rec["phase"] != "review" or text != BUTTON + str(aid):
            return False
        a = store.ask(aid) or {}
        if a.get("status") == "pending":
            return store.decide(aid, True) and state(store, jid).get("phase") == "released"
        if a.get("status") == "denied" and a.get("note") != "반영하지 않고 끝내기":
            return approve(worker, jid, aid)
        return False


def approve(worker, jid, aid):
    """두 곳의 올리기 단추가 같은 사본만 합친다. 별도 AI 차례나 운영 서버 권한은 쓰지 않는다."""
    from worker import HERE
    store = worker.store
    with LOCK:
        rec = state(store, jid)
        j = store.job(jid) or {}
        valid_phase = rec.get("phase") == "review" or (rec.get("phase") == "interrupted" and rec.get("approved"))
        if not valid_phase or rec.get("aid") != aid or j.get("status") != "done":
            return False
        try:
            same = os.path.isdir(fixws.work_dir(HERE, jid)) and fingerprint(HERE, jid, rec["handoff"]) == rec["digest"]
            if same and rec["keys"]:
                import appupdate
                targets = worker.app_updater.targets
                same = all(k in targets and not appupdate.changed(targets[k]["dirs"], rec["at"]) for k in rec["keys"])
            if same and rec.get("patch"):
                with open(rec["patch"], "rb") as f:
                    same = rec["patch"].endswith("-" + hashlib.sha256(f.read()).hexdigest()[:16] + ".patch")
        except OSError:
            same = False
        if not same:
            store.note(jid, "보여 드린 뒤 사본이 바뀌어 올리지 않았어요. 새 결과를 준비해요.")
            store.update_job(jid, status="queued", step=1, followup="사본을 다시 확인하고 바뀐 결과를 보여 준 뒤 올리기 승인을 받아 줘.")
            worker.wake.set()
            return False
        rec = dict(rec, approved=True)
        store.set(KEY % jid, dict(rec, phase="applying"))
        store.set("ship_quiet:%d" % jid, None)
        try:
            merged = worker._fix_merge(jid, j, j.get("result_text") or "")
        except Exception:
            interrupted(store, jid)
            raise
        if merged is None:
            if (store.job(jid) or {}).get("status") == "queued":
                store.set(KEY % jid, dict(rec, phase="retrying"))
            else:
                interrupted(store, jid)
            return False
        release(worker, j, approved=True)
        _close_preview_checks(store, jid)
        store.note(jid, "승인한 결과를 합쳤어요. 앱별로 넣을 것이 있으면 그 결과도 따로 알려요.")
        return True


def _close_preview_checks(store, jid):
    """올리기 카드에서 전후 화면을 보고 승인한 직후, 같은 차례의 사진 확인 부탁(좋아요)이 중복으로 뜨지 않게 닫는다."""
    for r in store.q("SELECT id, detail FROM mine WHERE status='open' AND kind='check' AND job_id=?", (int(jid),)):
        try:
            det = json.loads(r["detail"] or "{}") or {}
        except (ValueError, TypeError):
            det = {}
        where = det.get("where") if isinstance(det.get("where"), dict) else None
        if not (where and where.get("how")):
            store.set_mine(r["id"], True)
