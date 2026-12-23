#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""notif-1217 묶음 2: 알림 열쇠 하나로 칸(me·new·news·log)과 묶기. 저장된 글은 그대로, 읽을 때 묶는다.
python3 tests/notifkey_1217_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="notifkey1217-"))
DATA = tmp + "/data"
os.makedirs(DATA)
CONF = {"notify": {"quiet": "", "ring": []}}


def conf(**kw):
    CONF["notify"].update(kw)
    with open(DATA + "/config.json", "w") as f:
        json.dump(CONF, f)
    config.reload()


with open(DATA + "/config.json", "w") as f:
    json.dump(CONF, f)
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_LINK="0")
sys.path.insert(0, os.path.dirname(HERE))
sys.dont_write_bytecode = True
import config, notifkey as nk  # noqa: E402
from store import Store  # noqa: E402

# 열쇠
assert nk.shape("Mac 정리: 임시 파일 12개(473MB)를 지웠어요.\n둘째 줄") == "Mac 정리: 임시 파일 #개(#MB)를 지웠어요."
assert nk.shape("■ 책장 작업 끝 │ 13:21~13:59") == "■ 책장 작업 끝 │ #~#"
t0 = time.mktime((2026, 12, 15, 9, 0, 0, 0, 0, -1))
assert nk.key(thread=42) == "t:42"
assert nk.key(src="tidy", text="정리 3개", at=t0) == nk.key(src="tidy", text="정리 9개", at=t0 + 3600) == "s:tidy|정리 #개|2026-12-15"
assert nk.key(src="tidy", text="정리 3개", at=t0) != nk.key(src="tidy", text="정리 3개", at=t0 + 86400), "날짜가 다르면 다른 열쇠"

# 칸
A = lambda **kw: dict({"from": "agent", "agent": "a", "kind": "info", "text": "t", "day": "2026-12-15", "at": "09:00"}, **kw)
assert nk.msg_place(A(waiting=True)) == "me"
assert nk.msg_place(A(quiet=True)) == "log" and nk.msg_place(A(level=5)) == "log"
assert nk.msg_place(A(kind="ask")) == "log", "답한 물음은 알림에 안 남김"
assert nk.msg_place(A(kind="alert"), "group") == "news", "할 일 없는 경고는 소식"
assert nk.msg_place(A(), "off") == "log"
assert nk.msg_place(A(), "brief") == "log" and nk.msg_place(A(kind="alert"), "brief") == "news"
assert nk.msg_place(A(kind="report", nid="brief-2026-12-15"), "brief") == "news", "하루 정리 한 장"
assert nk.msg_place(dict(A(), **{"from": "me"})) == "none"

# 묶기: group 은 보낸 곳 × 날짜, 경고는 보낸 곳 × 꼴 × 날짜, 나머지 칸은 그대로
ms = [A(id=1, agent="school", text="작업 끝 1"), A(id=2, agent="tidy", text="정리 1개", quiet=True),
      A(id=3, agent="school", text="작업 끝 2", unread=True), A(id=4, agent="tidy", kind="alert", text="메모리 15%"),
      A(id=5, agent="tidy", kind="alert", text="메모리 9%"), A(id=6, agent="school", text="좋은 아침"),
      A(id=7, agent="up", waiting=True, text="넣을까요?"), A(id=8, agent="tidy", kind="alert", text="디스크 부족")]
f = nk.fold(ms, "group")
ids = [m["id"] for m in f]
assert ids == [2, 5, 6, 7, 8], ids
six = f[2]
assert six["n"] == 3 and [k["id"] for k in six["kids"]] == [3, 1] and six["unread"] is True and six["key"] == "g:school|2026-12-15", six
assert f[1]["n"] == 2 and f[1]["kids"][0]["id"] == 4 and f[1]["key"].startswith("s:tidy|메모리 #%|"), f[1]
assert f[0]["place"] == "log" and f[0]["n"] == 1 and f[3]["place"] == "me", "log·me 는 묶지 않음"
assert len(nk.fold(ms, "group", keep=2)) == 2
assert [m["id"] for m in nk.fold(ms, "brief")] == [1, 2, 3, 5, 6, 7, 8], "brief: 글은 log, 경고만 묶음"
assert len(nk.fold(ms, "group", on=False)) == 8
assert all(m["n"] == 1 for m in nk.fold(ms, "group", on=False))

# 저장소: state.msgs 는 묶어서 60줄, 저장된 글은 그대로
d = tempfile.mkdtemp(dir=tmp)
s = Store(os.path.join(d, "plop.db"))
for i in range(80):
    s.msg_send("school", "■ 작업 끝 │ %d건" % i, kind="info")
s.msg_send("tidy", "Mac 정리: %d개" % 3, kind="report", quiet=True)
s.msg_send("up", "새 판을 넣을까요?", options=["넣기", "나중에"], wait=True)
assert s.q("SELECT COUNT(*) c FROM msgs")[0]["c"] == 82
conf(news_view="group")   # 12-17 기본은 alerts(보고 글은 log). 묶음 시험은 group 으로
got = nk.fold_store(s)
assert len(got) == 3 and got[0]["n"] == 80 and len(got[0]["kids"]) == nk.KIDS, [(m["id"], m["n"]) for m in got]
assert [m["place"] for m in got] == ["news", "log", "me"]
assert got[0]["id"] == max(m["id"] for m in s.msg_list(n=100) if m["agent"] == "school"), "묶은 줄은 가장 새 글의 번호"
conf(fold=False)
assert len(nk.fold_store(s)) == 60, "fold=false 면 예전처럼 최신 60개"
conf(fold=True, news_view="off")
import flow  # noqa: E402
assert flow.news(s) == []
conf(news_view="group")
n = flow.news(s)
assert len(n) == 1 and n[0]["n"] == 80 and n[0]["key"].startswith("g:school|"), n
mm = flow.me_more(s, [])
assert [x["kind"] for x in mm] == ["msg"] and mm[0]["options"] == ["넣기", "나중에"], mm

# 뒤처리 일: 결과 칸·푸시에 안 뜨고(log), 멈추면 내 차례
nk.aftercare("delivery_test")
jid = s.add_job(None, "배포 확인", "배포 확인", "작업실", [], status="queued", kind="delivery_test")
assert nk.is_aftercare(s, jid) and nk.done_place(s, {"id": jid}) == "log" and nk.done_place(s, {"id": jid + 99}) == "new"

# 열쇠 묶음(Gate): 등급 1 은 늘, 소식 글은 울리지 않음(ring 만), 경고는 그날 처음만
g = nk.Gate()
ok, why, k = g.check(s, "msg", 6, {"agent": "school", "kind": "info"}, "학교", "좋은 아침이에요", t0)
assert not ok and why == "소식은 울리지 않음"
rules = [("school", __import__("re").compile("^좋은 아침"))]
assert g.check(s, "msg", 6, {"agent": "school", "kind": "info"}, "학교", "좋은 아침이에요", t0, rules)[0]
ok, why, k = g.check(s, "msg", 3, {"agent": "tidy", "kind": "alert"}, "tidy", "메모리 15%", t0)
assert ok
g.mark(k, "msg", 3, t0)
assert g.check(s, "msg", 3, {"agent": "tidy", "kind": "alert"}, "tidy", "메모리 9%", t0 + 7200)[1] == "오늘 이미 같은 경고"
assert g.check(s, "msg", 3, {"agent": "tidy", "kind": "alert"}, "tidy", "메모리 9%", t0 + 86400)[0], "다음 날은 다시"
assert g.check(s, "ask", 1, {"thread": 5}, "고칠까요", "", t0)[0]
g.mark("t:5", "ask", 1, t0)
assert g.check(s, "done", 4, {"thread": 5, "id": 900}, "끝", "", t0 + 60) == (False, "내 차례 뒤 끝남", "t:5")
assert g.check(s, "done", 4, {"thread": 5, "id": 900}, "끝", "", t0 + 601)[0], "10분 지나면 다시"
assert g.check(s, "done", 4, {"id": jid}, "배포 확인", "", t0)[1] == "뒤처리 일"
g.mark("t:6", "done", 4, t0)
assert g.check(s, "done", 4, {"thread": 6, "id": 901}, "끝", "", t0 + 30)[1] == "10분 안 되풀이"
print("notifkey_1217_test ok")
