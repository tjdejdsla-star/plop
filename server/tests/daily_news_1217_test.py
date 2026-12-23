#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""notif-1217 묶음 4: 하루 정리에 '소식: 보낸 곳 N, …' 한 줄. 소식 보기가 brief 면 이 카드가 그날 소식 한 줄(소식 칸),
아니면 예전처럼 조용히(기록 칸). 바깥으로는 아무것도 보내지 않는다. python3 tests/daily_news_1217_test.py"""
import json, os, sys, tempfile
from datetime import datetime, date, time as dtime

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="daily1217-"))
DATA = tmp + "/data"
os.makedirs(DATA)


def conf(notify):
    with open(DATA + "/config.json", "w") as f:
        json.dump({"notify": notify}, f)
    config.reload()


with open(DATA + "/config.json", "w") as f:
    json.dump({"notify": {"quiet": ""}}, f)
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_LINK="0")
sys.path.insert(0, os.path.dirname(HERE))
sys.dont_write_bytecode = True
import config, daily, notifkey  # noqa: E402
from store import Store  # noqa: E402

st = Store(DATA + "/plop.db")
for i in range(3):
    st.msg_send("school", "오늘 급식 %d" % i, label="학교")
st.msg_send("claude-code", "끝났어요", label="Claude Code")
st.msg_send("servers", "책장 · 꺼졌어요", kind="alert", label="서버 감시")
st.msg_send("tidy", "임시 파일 정리", kind="report", label="정리", quiet=True)          # 조용한 보고: 셈에 안 듦
st.msg_send("school", "답해 주세요", label="학교", wait=True, options=["예", "아니요"])  # 내 차례: 셈에 안 듦
now = datetime.combine(date.today(), dtime(21, 0))

d = daily.build(st, None, now)
assert d["news"][0] == ("학교", 3), d["news"]
assert dict(d["news"]) == {"학교": 3, "Claude Code": 1, "서버 감시": 1}, d["news"]
line = daily.news_line(d["news"])
assert line.startswith("소식: 학교 3, ") and "정리" not in line, line
assert line in daily.text(d) and "학교 3" in daily.page(d)
assert daily.news_line([("a%d" % i, 1) for i in range(7)]).endswith(" 외 2곳")
assert daily.news_line([]) == ""
assert d["brief"] is False

# 기본(group): 예전처럼 조용히 → 기록 칸
daily.send(st, None, now)
m = max((x for x in st.msg_list(n=50) if x["agent"] == "plop"), key=lambda x: x["id"])
assert m.get("quiet") and notifkey.msg_place(m) == "log", m

# brief: 하루 한 장이 소식 칸에, 다른 소식은 기록 칸으로
conf({"quiet": "", "news_view": "brief"})
d = daily.build(st, None, now)
assert d["brief"] is True and dict(d["news"])["학교"] == 3, "brief 카드는 소식 셈에 안 듦"
daily.send(st, None, now)
m = max((x for x in st.msg_list(n=50) if x["agent"] == "plop"), key=lambda x: x["id"])
assert m["nid"] == "brief-" + d["day"] and not m.get("quiet"), m
rows = notifkey.fold_store(st)
places = {(r["agent"], r["place"]) for r in rows}
assert ("plop", "news") in places and ("school", "news") not in places, places
assert ("servers", "news") in places, "할 일 없는 경고는 brief 에서도 소식 칸"
print("daily_news_1217_test ok")
