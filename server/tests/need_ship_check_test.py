#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""좋아요(check)·올리기(ship) 노출 알고리즘 교정 회귀 시험 (plop-654)."""
import json
import os
import sys
import tempfile
import threading
import time
from pathlib import Path

HUB = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(HUB))

tmp = tempfile.TemporaryDirectory(prefix="plop-need-ship-")
root = Path(tmp.name).resolve()
live = root / "hub"
(live / "web").mkdir(parents=True)
(root / "data").mkdir()
os.environ.update(
    HUB_WORK_DIR=str(root),
    HUB_DATA=str(root / "data"),
    HUB_CONFIG=str(root / "data/config.json"),
    HUB_FIXWS_ROOT=str(root / "copies"),
    HUB_RAM_GATE="0",
    HUB_SELF_RESTART="0",
)

import dispatch
import fixrelease
import fixws
import flow
import server
import shipgate
import store
import worker

worker.HERE = server.HERE = str(live)
db = server.STORE = store.Store(str(root / "data/test.db"))
dispatch.ensure(db)
flow.ensure(db)
w = server.WORKER = worker.Worker.__new__(worker.Worker)
w.store, w.restart_wanted, w.wake = db, None, threading.Event()
w.hooks = worker.hooks.table(("_run_one",))
w.app_updater = None
with open(os.environ["HUB_CONFIG"], "w") as cfg:
    json.dump({"work_dir": str(root)}, cfg)
server.config.reload()
shipgate.install(server)

ok_n = 0


def check(name, cond, extra=""):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or not extra else "  ← %s" % extra), flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def make_thread_job(title, raw=None, body=None, status="done"):
    jid = db.add_job(None, title, raw or title, "작업실", [], status=status, body=body or (raw or title))
    tid = dispatch.new_thread(db, title, "plop")
    dispatch.attach(db, "job", jid, tid)
    return tid, jid


# 1. 앱 설치 대기(appfix=wait) 중에는 좋아요(check)가 뜨지 않고 pending_app으로 표시, 설치 후 노출
tid1, j1 = make_thread_job("아이폰 물방울 오류 고치기", status="running")
db.finish_job(j1, "사본에서 고쳤어요.", None, "요약: 고침")
flow.add_checks(db, j1, "확인할 것: 아이폰에서 물방울이 안정적인지 봐 주세요. | 없음 | 아이폰 | 탭을 오가며 확인해 주세요.")
flow.appfix_mark(db, j1, "drafts/플롭-%d-앱고칠거리.md" % j1, time.time())
p1 = flow.phase(db, dispatch.thread(db, tid1))
check("앱 설치 대기 중에는 좋아요(check)가 안 뜨고 pending_app", p1["phase"] == "done" and p1.get("pending_app") and p1.get("need") is None, p1)

flow.appfix_in(db, j1, build="20261214", notify=False)
p1_in = flow.phase(db, dispatch.thread(db, tid1))
check("앱 설치 완료 후에는 확인 부탁(좋아요)이 정상 노출", p1_in["phase"] == "me" and (p1_in.get("need") or {}).get("kind") == "check", p1_in)


# 2. 올리기 미루기(ship_quiet) 또는 fixrelease 미완료(review/interrupted) 상태에서는 좋아요(check) 차단
tid2, j2 = make_thread_job("운영 화면 다듬기", status="running")
db.finish_job(j2, "준비했어요.", None, "요약: 준비")
flow.add_checks(db, j2, "확인할 것: 화면을 봐 주세요. | 없음 | 웹 | 첫 화면을 열어 보세요.")
db.set(shipgate.SHIP_QUIET % j2, {"what": "웹 반영", "how": "", "at": time.time()})
p2 = flow.phase(db, dispatch.thread(db, tid2))
check("올리기 미룬(ship_quiet) 상태에서는 좋아요가 안 뜸", p2.get("need") is None, p2)

db.set(shipgate.SHIP_QUIET % j2, None)
db.set(fixrelease.KEY % j2, {"phase": "review", "keys": [], "handoff": None, "at": time.time()})
p2_rev = flow.phase(db, dispatch.thread(db, tid2))
check("fixrelease review 상태에서는 좋아요가 안 뜸", p2_rev.get("need") is None, p2_rev)

db.set(fixrelease.KEY % j2, {"phase": "interrupted", "keys": [], "handoff": None, "at": time.time()})
p2_int = flow.phase(db, dispatch.thread(db, tid2))
check("fixrelease interrupted 상태에서는 좋아요가 안 뜸", p2_int.get("need") is None, p2_int)


# 3. 같은 일이 다시 돌고 있거나(running) 새 차례가 끝났으면 이전 차례의 낡은 좋아요·올리기가 안 뜸
tid3, j3 = make_thread_job("사진 선택 고치기", status="running")
t0 = time.time() - 60
db.finish_job(j3, "1차 수정", None, "요약: 1차")
mids = flow.add_checks(db, j3, "확인할 것: 사진 선택을 봐 주세요. | 없음 | 아이폰 | 더하기를 눌러 보세요.")
db.x("UPDATE mine SET created=? WHERE id=?", (t0, mids[0]))
db.update_job(j3, status="running", started=t0 + 20)
aid3 = db.add_ask("올리기", "'사진 선택' 올릴까요", "반영", "사진", job_id=j3, blocking=False, timeout=3600,
                  more={"ship": True, "does": ["반영"]})
p3_run = flow.phase(db, dispatch.thread(db, tid3))
check("실행 중에는 이전 차례의 좋아요·비차단 올리기 카드가 안 뜨고 run", p3_run["phase"] == "run" and p3_run.get("need") is None, p3_run)

db.decide(aid3, False)
db.finish_job(j3, "2차 수정 완료", None, "요약: 2차")
p3_done = flow.phase(db, dispatch.thread(db, tid3))
check("새 차례 완료 후 이전 차례의 낡은 좋아요는 안 뜸", p3_done.get("need") is None, p3_done)


# 4. 같은 일에 add_checks를 다시 부르면 이전 open check는 dropped로 정리
tid4, j4 = make_thread_job("중복 확인 정리", status="running")
db.finish_job(j4, "1차", None, "요약")
m1 = flow.add_checks(db, j4, "확인할 것: 1차 확인해 주세요. | 없음 | 웹 | 1차")
m2 = flow.add_checks(db, j4, "확인할 것: 2차 확인해 주세요. | 없음 | 웹 | 2차")
open_checks = db.q("SELECT id FROM mine WHERE job_id=? AND kind='check' AND status='open'", (j4,))
check("새 확인 부탁 등록 시 이전 open 확인 부탁은 정리됨", [r["id"] for r in open_checks] == m2 and m1[0] not in m2, [dict(r) for r in open_checks])


# 5. fixrelease.mode(): 바로 올려 줘 우선 & 본문 오탐 제거
j5_auto = {"id": 501, "raw": "버튼 잘림 고쳐서 바로 올려 줘", "body": worker.PLOPFIX_TAG + "버튼 잘림 고쳐서 바로 올려 줘"}
check("바로 올려 줘 요청은 결과에 올리기 줄이 있어도 auto",
      fixrelease.mode(db, j5_auto, "올리기: 버튼 고침 | 확인함\n승인 후 반영") == "auto")

j5_rev = {"id": 502, "raw": "승인 후 반영해 줘", "body": worker.PLOPFIX_TAG + "승인 후 반영해 줘"}
check("승인 후 반영해 줘 요청은 그대로 review",
      fixrelease.mode(db, j5_rev, "고쳤어요.") == "review")

j5_bug = {"id": 503, "raw": "사진 선택 안 되는 오류 고쳐 줘", "body": worker.PLOPFIX_TAG + "사진 선택 안 되는 오류 고쳐 줘"}
check("버그 수정 본문에 '승인 후' 설명이 있어도 auto",
      fixrelease.mode(db, j5_bug, "승인 후 반영되는 구조를 점검하고 오류를 고쳤어요.") == "auto")


# 6. fixrelease._close_preview_checks(): 사진만 있는 check는 승인 시 닫고, where 있는 check는 유지
tid6, j6 = make_thread_job("승인 후 중복 좋아요 방지", status="done")
mid_preview = db.add_mine("전후 사진 확인", frm="테스트", quiet=True, job_id=j6, note="")
db.x("UPDATE mine SET kind='check', detail=? WHERE id=?",
     (json.dumps({"text": "전후 사진을 봐 주세요.", "show": [{"kind": "image", "url": "/done/1/show/0"}], "where": None}, ensure_ascii=False), mid_preview))
mid_where = db.add_mine("아이폰 직접 확인", frm="테스트", quiet=True, job_id=j6, note="아이폰에서 열어 보세요.")
db.x("UPDATE mine SET kind='check', detail=? WHERE id=?",
     (json.dumps({"text": "아이폰에서 확인해 주세요.", "show": [], "where": {"how": "아이폰에서 열어 보세요."}}, ensure_ascii=False), mid_where))
fixrelease._close_preview_checks(db, j6)
st_preview = db.q("SELECT status FROM mine WHERE id=?", (mid_preview,))[0]["status"]
st_where = db.q("SELECT status FROM mine WHERE id=?", (mid_where,))[0]["status"]
check("올리기 승인 시 사진 전용 check는 자동 완료, where check는 유지", st_preview == "done" and st_where == "open", (st_preview, st_where))


# 7. shipgate: 이미 반영됨 / 바뀐 것 없음 / 기능명 언급 / 조건·수식 표현·중간 단계 문구 오탐 없음
check("이미 적용돼 있어 새로 올리지 않았어요는 strip_done에서 제거",
      not shipgate.UNSHIPPED.search(" ".join(shipgate.strip_done("이미 적용돼 있어 새로 올리지 않았어요. 올리기 전 상태는 백업해 뒀어요.").split())))
check("바뀐 것: 없음 패턴 인식", bool(shipgate.NO_CHANGE.search("요약: 이미 반영돼 있어요.\n바뀐 것: 없음\n")))
check("기능 이름 '올리기 뜨는 알고리즘'은 배포 요청이 아님",
      shipgate.intent("좋아요와 올리기 뜨는 알고리즘을 좀 교정해야할듯") is None)
check("기능 이름 '올리기 버튼 오류'는 배포 요청이 아님",
      shipgate.intent("올리기 버튼이 자꾸 떠요") is None)
check("실제 배포 요청 '앱에 올리기까지 해 줘'는 여전히 said",
      shipgate.intent("고쳐서 앱에 올리기까지 해 줘") == "said")
check("조건·수식 표현 '아직 올리지 않은 상태'는 미반영 오탐 아님",
      not shipgate.UNSHIPPED.search("앱 설치 대기 중이거나 아직 올리지 않은 상태에서도 좋아요가 떴어요."))
check("실제 미반영 서술 '운영에는 아직 올리지 않았어요'는 여전히 감지",
      bool(shipgate.UNSHIPPED.search("운영에는 아직 올리지 않았어요.")))
check("중간 단계([단계 2])의 설명 대신 [검토] 최종 결론만 검사",
      "최종 결론" in shipgate.final_section("[단계 2]\n운영에는 아직 올리지 않았어요.\n[검토]\n최종 결론: 모두 반영하고 시험을 통과했어요."))

print("\n모두 통과 (%d개)" % ok_n)
