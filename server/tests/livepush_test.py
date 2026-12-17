# -*- coding: utf-8 -*-
"""livepush.py 시험: 하는 중 기준, content-state 모양, 같은 내용 안 보내기, 끝내기, 토큰 버리기. 진짜 APNs 는 부르지 않는다."""
import os, sys, tempfile, json
tmp = tempfile.mkdtemp(prefix="livepush-")
os.environ["HUB_DATA"] = tmp
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import livepush

ok = 0
def check(name, cond):
    global ok
    if not cond:
        print("실패:", name); sys.exit(1)
    ok += 1

sent = []
def post(token, env, payload, pri):
    sent.append((token, env, payload, pri))
    return (200, "") if token != "dead" * 16 else (410, "Unregistered")

active = set()
L = livepush.Live(path=os.path.join(tmp, "live.json"), post_fn=post, ready_fn=lambda: True, active_fn=lambda: active)

queued = {"id": 7, "status": "queued", "title": "기다리는 일", "plan": [{"t": "a", "s": "w"}]}
run = {"id": 9, "status": "queued", "title": "사용량 부족 대응", "engine": "claude",
       "plan": [{"t": "구조 확인", "s": "d"}, {"t": "주의 만들기", "s": "c", "engine": "claude"}, {"t": "정리", "s": "w"}]}

cs, on = livepush.snapshot({"jobs": [queued], "asks": []})
check("줄에서 기다리는 일만 있으면 안 보임", not on and cs["activeCount"] == 0)
cs, on = livepush.snapshot({"jobs": [queued, run], "asks": []}, active_ids={9})
check("일꾼이 돌리는 일은 상태가 queued 여도 하는 중", on and cs["activeCount"] == 1 and cs["jobTitle"] == "사용량 부족 대응")
check("지금 단계와 단계 수", cs["stepTitle"] == "주의 만들기" and cs["stepCurrent"] == 2 and cs["stepTotal"] == 3)
check("AI 갈래", cs["agentName"] == "claude")
cs, on = livepush.snapshot({"jobs": [], "asks": [{"say": "Mac 에서 허용할까요", "status": "pending"}], "inbox": {"count": 1}})
check("확인만 있으면 띄우지 않음(알림이 따로 감, 12-03)", not on and cs["phase"] == "waitingAsk" and cs["askCount"] == 1)

check("토큰 없으면 안 보냄", L.tick({"jobs": [run], "asks": []}) is False and not sent)
check("이상한 토큰은 거절", not L.register("xyz", "production", "a"))
check("토큰 받기", L.register("ab" * 32, "sandbox", "act1"))
active.add(9)
L.tick({"jobs": [run], "asks": []}, now=1000)
check("첫 갱신 보냄", len(sent) == 1 and sent[0][2]["aps"]["event"] == "update" and sent[0][1] == "sandbox")
check("content-state 칸", set(sent[0][2]["aps"]["content-state"]) >= {"phase", "jobTitle", "stepTitle", "activeCount", "askCount", "updatedAt"})
L.tick({"jobs": [run], "asks": []}, now=1010)
check("같은 내용은 다시 안 보냄", len(sent) == 1)
active.clear()
L.tick({"jobs": [], "asks": []}, now=1020)
check("다 끝나면 end", len(sent) == 2 and sent[1][2]["aps"]["event"] == "end" and sent[1][2]["aps"]["dismissal-date"] == 1020 + livepush.END_AFTER)
check("end 뒤 토큰 비움", L.tokens() == [])
L.register("dead" * 16, "production", "act2")
active.add(9)
L.tick({"jobs": [run], "asks": []}, now=2000)
check("410 토큰은 버림", L.tokens() == [])
print("livepush 시험 %d개 통과" % ok)
