#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""bell-off-1217: 알림 탭을 없앤 뒤의 서버 규칙.
보고 글은 log(기록만), 할 일 없는 경고만 news → plop 대화에 한 줄, 푸시 갈 곳은 알림 화면·오늘 탭이 아닌 곳.
python3 tests/bell_off_1217_test.py"""
import json, os, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="belloff1217-"))
DATA = tmp + "/data"
os.makedirs(DATA)
with open(DATA + "/config.json", "w") as f:
    json.dump({"notify": {"quiet": "", "ring": []}}, f)
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_LINK="0")
sys.path.insert(0, os.path.dirname(HERE))
sys.dont_write_bytecode = True
import notifkey as nk  # noqa: E402
import flow  # noqa: E402
from store import Store  # noqa: E402

bad = 0


def check(name, ok, got=None):
    global bad
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  %r" % (got,)))
    bad += 0 if ok else 1


check("기본 보기는 alerts", nk.news_view() == "alerts")
s = Store(os.path.join(DATA, "plop.db"))
sent = []
s.notify_fns.append(lambda kind, title, text, extra: sent.append((kind, extra)))
s.msg_send("tidy", "Mac 정리: 임시 파일 3개를 지웠어요", kind="report")
s.msg_send("daily", "■ 작업 끝 │ 2건", kind="info")
s.msg_send("disk", "디스크가 거의 찼어요\n둘째 줄", kind="alert", label="디스크")
s.msg_send("up", "새 판을 넣을까요?", options=["넣기", "나중에"], wait=True)
got = {m["agent"]: m["place"] for m in nk.fold_store(s)}
check("보고·정보 글은 기록만(log)", got.get("tidy") == "log" and got.get("daily") == "log", got)
check("할 일 없는 경고는 news", got.get("disk") == "news", got)
check("답할 것은 me", got.get("up") == "me", got)
check("알림 칸 소식에는 경고만", [x["agent"] for x in flow.news(s)] == ["disk"], flow.news(s))

opens = {e.get("agent"): e.get("open") for k, e in sent if k == "msg"}
check("경고 푸시는 plop 대화로", opens.get("disk") == "talk", opens)
check("답할 것 푸시는 그 말로", opens.get("up") == "agent:up", opens)

al = flow.talk_alerts(s, "")
check("경고가 plop 대화 한 줄로", len(al) == 1 and al[0]["role"] == "plop" and al[0]["kind"] == "news"
      and "line" not in al[0] and al[0]["text"].endswith("디스크가 거의 찼어요") and "둘째 줄" not in al[0]["text"], al)
talk = [{"id": 1, "role": "me", "text": "a", "day": "2000-01-01", "at": "00:00"},
        {"id": 2, "role": "plop", "text": "b", "day": "2999-01-01", "at": "00:00"}]
woven = flow.talk_news(s, talk)
check("시간 자리에 끼움", [d["id"] for d in woven] == [1, al[0]["id"], 2], [d["id"] for d in woven])
check("대화 기록보다 앞선 경고는 안 넣음", flow.talk_alerts(s, "2999-01-01 00:00") == [])

sent.clear()
s.add_done("줄 없는 일", "작업실")
check("일 번호 없는 끝남 푸시는 오늘 탭 대신 plop 대화", sent and sent[-1][1].get("open") == "talk", sent)

src = open(os.path.join(os.path.dirname(HERE), "channels", "apns.py"), encoding="utf-8").read()
check("푸시 갈 곳에 알림 화면·오늘 탭 없음", '"notif:done"' not in src and '"open": "today"' not in src)

print("bell_off_1217 실패 %d" % bad if bad else "bell_off_1217 시험 통과")
sys.exit(1 if bad else 0)
