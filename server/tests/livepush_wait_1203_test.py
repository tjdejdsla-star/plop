# -*- coding: utf-8 -*-
"""12-03 알림 점검: '긴급' 빼기, 끝난 일 묶음 → 알림 끝남 칸, 실시간 현황이 무엇을 기다리는지.
python3 tests/livepush_wait_1203_test.py   (plop 폴더에서)"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
os.environ.setdefault("PLOP_RAM_GATE", "0")
import livepush
from channels import apns

bad = 0


def check(name, cond):
    global bad
    if not cond:
        bad += 1
        print("실패:", name)


run = {"id": 343, "status": "running", "title": "굵은 펜 손글씨 인식 계획 세우기", "engine": "claude",
       "plan": [{"t": "자료 모으기", "s": "d"}, {"t": "계획 짜기", "s": "c"}, {"t": "정리", "s": "w"}]}
run2 = {"id": 350, "status": "running", "title": "SHOP 사진 고치기", "engine": "gemini",
        "plan": [{"t": "고치기", "s": "c"}, {"t": "확인", "s": "w"}]}
upd = {"id": 192, "agent": "update", "from": "agent", "kind": "ask", "waiting": True,
       "text": "고르지 않아서 플롭 아이폰 앱, 플롭 맥 앱 에는 넣지 않았어요(앱 설치 멈춤 중).\n넣으려면 아래를 눌러 주세요."}
ask = {"id": 9, "status": "pending", "title": "SHOP 폴더 파일을 고쳐도 될까요?", "say": "사진 편집 화면 원인을 고치려고",
       "job": {"id": 350, "title": "SHOP 사진 고치기"}}

# 08:32 잠금화면: 하는 일 + 막지 않는 '새 판 넣기' 물음 → 일 제목 밑에 '답을 기다려요'가 붙던 것
cs, on = livepush.snapshot({"jobs": [run], "asks": [], "msgs": [upd], "inbox": {"count": 1}})
check("막지 않는 물음은 하는 중 그대로", on and cs["phase"] == "running")
check("일 제목과 지금 단계", cs["jobTitle"] == run["title"] and cs["stepTitle"] == "계획 짜기" and cs["stepCurrent"] == 2 and cs["stepTotal"] == 3)
check("답할 것 수와 무엇인지", cs["askCount"] == 1 and cs["askTitle"] == "고르지 않아서 플롭 아이폰 앱, 플롭 맥 앱 에는 넣지 않았어요")

# 일을 막는 확인 → 그 일을 앞세우고 무엇을 묻는지
cs, on = livepush.snapshot({"jobs": [run, run2], "asks": [ask], "msgs": []})
check("막는 확인이면 waitingAsk", on and cs["phase"] == "waitingAsk")
check("묻는 것이 큰 글", cs["jobTitle"] == "SHOP 폴더 파일을 고쳐도 될까요?")
check("어느 일에서인지 둘째 줄", cs["stepTitle"] == "SHOP 사진 고치기")
check("막힌 일의 AI 갈래", cs.get("agentName") == "gemini" and cs["activeCount"] == 2)

# 확인만 있으면 띄우지 않음(알림이 따로 감)
cs, on = livepush.snapshot({"jobs": [], "asks": [ask], "msgs": [upd], "inbox": {"count": 2}})
check("확인만 있으면 안 띄움", not on and cs["askCount"] == 2)

# notif-1217: 숫자는 따로 세지 않고 inbox.count 그대로(배지·위젯과 같은 숫자)
cs, on = livepush.snapshot({"jobs": [run], "asks": [ask], "msgs": [upd], "inbox": {"count": 5}})
check("askCount 는 inbox.count", cs["askCount"] == 5)
cs, on = livepush.snapshot({"jobs": [run], "asks": [ask], "msgs": [upd]})
check("inbox 없으면 0(따로 세지 않음)", cs["askCount"] == 0)

# 답한 물음·사람 말은 세지 않음
cs, on = livepush.snapshot({"jobs": [run], "asks": [dict(ask, status="allowed")],
                            "msgs": [dict(upd, waiting=None), {"from": "me", "waiting": True, "text": "지금 넣기"}]})
check("답한 것은 안 셈", on and cs["askCount"] == 0 and cs["phase"] == "running" and "askTitle" not in cs)

# 잠금화면 '긴급'(time-sensitive) 없음
check("LOUD 에 time-sensitive 없음", "time-sensitive" not in apns.LOUD.values())
src = open(os.path.join(os.path.dirname(apns.__file__), "..", "macask_push.py"), encoding="utf-8").read()
check("Mac 허용 창 푸시도 active", '"time-sensitive"' not in src)

P = apns.Push()
P.idle_fn = lambda: 999          # 자리에 없음
import notice
notice.quiet_now = lambda now: False
outs = [P.plan("done", "일 %d" % i, "", {"level": 4, "open": "done:%d" % i, "nid": "done-%d" % i}, 1000 + i) for i in range(3)]
check("하나씩일 때는 그 일로", outs[0]["payload"]["open"] == "done:0")
check("세 개째 묶음은 알림 탭 대신 plop 대화(줄 없음)", outs[2]["payload"]["open"] == "talk" and outs[2]["payload"]["nid"] == "done-batch")
check("묶음도 긴급 아님", outs[2]["payload"]["aps"]["interruption-level"] == "active")
o = P.plan("ask", "확인", "", {"level": 1, "id": 1, "open": "ask:1", "nid": "ask-1"}, 2000)
check("물음 알림도 active(긴급 아님)", o and o["payload"]["aps"]["interruption-level"] == "active")

print("livepush_wait_1203 실패 %d" % bad if bad else "livepush_wait_1203 시험 %d개 통과" % 15)
sys.exit(1 if bad else 0)
