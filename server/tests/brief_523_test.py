#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""brief-523: 새로 만들기 일만 시작 전 다섯 줄 브리프·곁가지 거르기 카드.
임시 폴더와 가짜 일꾼만 쓴다:  PLOP_RAM_GATE=0 python3 tests/brief_523_test.py"""
from __future__ import annotations
from _tools import check
import json, os, sys, tempfile, time

os.environ.setdefault("PLOP_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True


T = os.path.realpath(tempfile.mkdtemp(prefix="brief523-"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_WORK_DIR=T + "/Work", PLOP_PROBE="0", PLOP_SELF_RESTART="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"parallel": 4, "ram_gate": False, "allow_every": True, "ask_wait_min": 60, "brief": {"short_min": 0}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import brief, flow, store  # noqa: E402

st = store.Store(T + "/data/plop.db")
st.x("CREATE TABLE IF NOT EXISTS projects(name TEXT PRIMARY KEY, about TEXT, state TEXT DEFAULT 'on', created REAL, updated REAL)")   # dispatch.py 와 같은 꼴
st.x("INSERT OR IGNORE INTO projects(name,state) VALUES('손글씨 폰트','on')")


class W:
    """hold 가 쓰는 만큼만 흉내 낸 일꾼"""
    def __init__(self, s):
        self.store, self.canceled = s, []

    def cancel(self, jid):
        self.canceled.append(jid)
        self.store.update_job(jid, status="canceled")
        return True


w = W(st)
plan = [{"t": "일 하기", "s": "w"}]


def job(raw, topic=None):
    jid = st.add_job(None, raw, raw[:20], "작업실", plan)
    st.update_job(jid, quiet=True, status="queued", need="code", **({"topic": topic} if topic else {}))
    return jid


# ───────────────────────── 1. 새로 만들기만 적어 둔다
print("1. 새로 만들기 가르기")
check("짐작: '출석 앱 만들어 줘'는 새로 만들기", brief.guess_make("출석 체크 앱 하나 만들어 줘"))
check("짐작: '버튼 오류 고쳐 줘'는 아님", not brief.guess_make("보내기 버튼 오류 고쳐 줘"))
check("짐작: '오늘 날씨 알려 줘'는 아님", not brief.guess_make("오늘 날씨 알려 줘"))
j_fix = job("보내기 버튼 고쳐 줘")
check("나누는 AI 가 make=false 면 적지 않음", brief.save(st, j_fix, {"raw": "보내기 버튼 고쳐 줘", "make": False}) is None and st.get("brief:%d" % j_fix) is None)
j_am = job("그 앱에 탭 하나 더 만들어 줘")
check("앞 일에 합치는 말(amends)은 make=true 여도 적지 않음", brief.save(st, j_am, {"raw": "x", "make": True, "amends": 3}) is None)
check("새로 만들기가 아닌 일은 카드 없이 바로 감", brief.hold(w, st.job(j_fix)) is False and not st.q("SELECT id FROM asks"))

# ───────────────────────── 2. 카드 한 장
print("2. 카드 한 장")
j1 = job("손글씨 폰트 미리보기 화면 만들어 줘", topic="손글씨 폰트")
rec = brief.save(st, j1, {"raw": "손글씨 폰트 미리보기 화면 만들어 줘", "make": True,
                          "brief": {"goal": "글씨체를 바로 써 보는 화면이 생겨요.", "better": "", "scope": "미리보기 파일 하나만 생겨요."}})
check("브리프를 적어 둠", rec and rec["make"] and rec["goal"].startswith("글씨체"), rec)
check("모두 맡기기가 켜져 있어도 카드를 올리고 기다림", brief.hold(w, st.job(j1)) is True)
a = st.q("SELECT * FROM asks WHERE job_id=?", (j1,))[0]
m = json.loads(a["more"])
check("종류 '시작 전', 기다리는 카드", a["kind"] == brief.KIND and a["blocking"] == 1, dict(a))
check("알려 줄 것이 있는 줄만: 더 좋은 방법은 비어 있어 없음", [r["k"] for r in m["brief"]] == ["끝나면 생기는 것", "만들 것", "걸리는 시간"], m["brief"])
check("걸리는 시간은 어림으로 채움", "분" in m["brief"][2]["v"], m["brief"][2])
check("단추: 하는 일의 이름 / 나중에", (m["yes_label"], m["no_label"]) == ("만들기", "나중에"), m)
check("옛 화면용 does 는 넷까지", 0 < len(m["does"]) <= 4, m["does"])
check("답을 기다리는 동안은 계속 기다림, 카드는 한 장만", brief.hold(w, st.job(j1)) is True and len(st.q("SELECT id FROM asks WHERE job_id=?", (j1,))) == 1)

pub = [x for x in st.state()["asks"] if x["id"] == a["id"]][0]
check("화면 자료에 줄과 단추 이름이 실림", len(pub.get("brief") or []) == 3 and (pub.get("yes_label"), pub.get("no_label")) == ("만들기", "나중에"), pub)

need = flow._need(st, [st.job(j1)], [j1])
check("줄의 내 차례 단추도 같은 이름", need and [x["label"] for x in need["acts"]] == ["만들기", "나중에"], need)

import turncard  # noqa: E402
c = turncard.ask_card(a)
check("카드는 물음 하나와 짧은 글, 단추 둘", c["text"].endswith("화면을 만들까요?") and c["line"].startswith("글씨체를 바로 써 보는 화면이 생겨요. ") and c["line"].endswith("걸려요.")
      and "rows" not in c and "write" not in c and len(c["acts"]) == 2, c)
check("나머지는 접어 둠", (c["detail"], c["detail_label"]) == ("만들 것: 미리보기 파일 하나만 생겨요.", "자세히"), c)
for title, want in (("출석 앱 만들기", ("출석 앱을 만들까요?", "만들기")), ("로고 새로 그리기", ("로고 새로 그릴까요?", "그리기")), ("지도에 검색 추가하기", ("지도에 검색을 추가할까요?", "추가하기")),
                    ("출석 앱", ("출석 앱, 시작할까요?", "시작하기")), ("우리 반 이야기", ("우리 반 이야기, 시작할까요?", "시작하기"))):
    check(title, brief.asking(title) == want, brief.asking(title))

st.decide(a["id"], True)
check("시작을 누르면 바로 시작", brief.hold(w, st.job(j1)) is False and j1 not in w.canceled)

# ───────────────────────── 3. 묻지 않는 일, 답이 없을 때, 나중에
print("3. 묻지 않는 일과 답")
j2 = job("밥 먹는 동그란 캐릭터 그려 줘")
st.update_job(j2, quiet=True, need="design")
brief.save(st, j2, {"raw": "밥 먹는 동그란 캐릭터 그려 줘", "make": True, "brief": {"goal": "그림이 생겨요.", "better": "따로 보이지 않아요."}})
check("그림 한 장은 묻지 않고 바로 시작", brief.hold(w, st.job(j2)) is False and not st.q("SELECT id FROM asks WHERE job_id=?", (j2,)))
j2 = job("초대장 틀 만들어 줘")
st.update_job(j2, quiet=True, need="write")
brief.save(st, j2, {"raw": "초대장 틀 만들어 줘", "make": True, "brief": {"goal": "틀이 생겨요.", "better": "지난달에 만든 틀을 고쳐 쓰면 더 빨라요."}})
check("더 좋은 방법이 있으면 물음", brief.hold(w, st.job(j2)) is True)
captured = []
import memo  # noqa: E402
memo.capture = lambda s, text, src="hub", **k: captured.append((text, src)) or {"ok": True}
a2 = st.q("SELECT * FROM asks WHERE job_id=?", (j2,))[0]
st.decide(a2["id"], False, status="expired")
check("답이 없으면 맡긴 말대로 시작", brief.hold(w, st.job(j2)) is False and j2 not in w.canceled and not captured)

j4 = job("새 위젯 만들어 줘", topic="손글씨 폰트")
brief.save(st, j4, {"raw": "새 위젯 만들어 줘", "make": True})
brief.hold(w, st.job(j4))
a4 = st.q("SELECT * FROM asks WHERE job_id=?", (j4,))[0]
st.decide(a4["id"], False)
n0 = len(captured)
check("나중에를 누르면 메모에 담고 그만둠", brief.hold(w, st.job(j4)) is True and j4 in w.canceled and len(captured) == n0 + 1)

# ───────────────────────── 4. 끄기, 이어서 시키기
print("4. 끄기와 이어서 시키기")
j5 = job("새 화면 만들어 줘")
brief.save(st, j5, {"raw": "새 화면 만들어 줘", "make": True})
st.update_job(j5, quiet=True, followup=1)
check("이어서 시키는 차례에는 묻지 않음", brief.hold(w, st.job(j5)) is False)
st.update_job(j5, quiet=True, followup=0)
json.dump({"parallel": 4, "ram_gate": False, "brief": {"on": False}}, open(T + "/data/config.json", "w"))
config.reload()
check("설정 brief.on=false 면 카드를 내지 않음", brief.hold(w, st.job(j5)) is False and not st.q("SELECT id FROM asks WHERE job_id=?", (j5,)))

print("\n모두 통과 (%d개)" % check.n)
