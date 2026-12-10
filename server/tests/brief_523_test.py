#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""brief-523: 새로 만들기 일만 시작 전 다섯 줄 브리프·곁가지 거르기 카드.
임시 폴더와 가짜 일꾼만 쓴다:  HUB_RAM_GATE=0 python3 tests/brief_523_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="brief523-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0", HUB_SELF_RESTART="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"parallel": 4, "ram_gate": False, "allow_every": True, "ask_wait_min": 60}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import brief, flow, store  # noqa: E402

st = store.Store(T + "/data/hub.db")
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
    st.update_job(jid, quiet=True, status="queued", **({"topic": topic} if topic else {}))
    return jid


# ───────────────────────── 1. 새로 만들기만 적어 둔다
print("1. 새로 만들기 가르기")
check("짐작: '출석 앱 만들어 줘'는 새로 만들기", brief.guess_make("출석 체크 앱 하나 만들어 줘"))
check("짐작: '버튼 오류 고쳐 줘'는 아님", not brief.guess_make("보내기 버튼 오류 고쳐 줘"))
check("짐작: '오늘 급식 알려 줘'는 아님", not brief.guess_make("오늘 급식 알려 줘"))
j_fix = job("보내기 버튼 고쳐 줘")
check("나누는 AI 가 make=false 면 적지 않음", brief.save(st, j_fix, {"raw": "보내기 버튼 고쳐 줘", "make": False}) is None and st.get("brief:%d" % j_fix) is None)
j_am = job("그 앱에 탭 하나 더 만들어 줘")
check("앞 일에 합치는 말(amends)은 make=true 여도 적지 않음", brief.save(st, j_am, {"raw": "x", "make": True, "amends": 3}) is None)
check("새로 만들기가 아닌 일은 카드 없이 바로 감", brief.hold(w, st.job(j_fix)) is False and not st.q("SELECT id FROM asks"))

# ───────────────────────── 2. 가까운 일: 다섯 줄, 시작 / 메모에 두기
print("2. 가까운 일")
j1 = job("손글씨 폰트 미리보기 화면 만들어 줘", topic="손글씨 폰트")
rec = brief.save(st, j1, {"raw": "손글씨 폰트 미리보기 화면 만들어 줘", "make": True, "side": False, "side_why": "지금 하는 폰트 일과 이어져요",
                          "brief": {"goal": "글씨체를 바로 써 보는 화면이 생겨요.", "better": "", "scope": "미리보기 파일 하나만 생겨요.", "undo": ""}})
check("브리프를 적어 둠", rec and rec["make"] and rec["goal"].startswith("글씨체"), rec)
check("모두 맡기기가 켜져 있어도 카드를 올리고 기다림", brief.hold(w, st.job(j1)) is True)
a = st.q("SELECT * FROM asks WHERE job_id=?", (j1,))[0]
m = json.loads(a["more"])
check("종류 '시작 전', 기다리는 카드", a["kind"] == brief.KIND and a["blocking"] == 1, dict(a))
check("다섯 줄 순서: 목표·더 나은 길·바뀔 범위·시간·한도·되돌리는 법", [r["k"] for r in m["brief"]] == list(brief.ROWS), m["brief"])
check("비운 줄은 기본 문장으로 채움", m["brief"][1]["v"] == "따로 보이지 않아요." and m["brief"][4]["v"], m["brief"])
check("시간·한도 줄은 어림으로 채움", m["brief"][3]["v"] and "분" in m["brief"][3]["v"], m["brief"][3])
check("첫 줄: 가까움 + 켜 둔 프로젝트", m["side"]["near"] is True and m["side"]["text"].startswith("가까움") and "손글씨 폰트" in m["side"]["text"], m["side"])
check("단추: 시작 / 메모에 두기", m["yes_label"] == "시작" and m["no_label"] == "메모에 두기", m)
check("옛 화면용 does 는 넷까지", 0 < len(m["does"]) <= 4, m["does"])
check("답을 기다리는 동안은 계속 기다림, 카드는 한 장만", brief.hold(w, st.job(j1)) is True and len(st.q("SELECT id FROM asks WHERE job_id=?", (j1,))) == 1)

pub = [x for x in st.state()["asks"] if x["id"] == a["id"]][0]
check("화면 자료에 brief·side·단추 이름이 실림", len(pub.get("brief") or []) == 5 and pub.get("yes_label") == "시작" and pub.get("no_label") == "메모에 두기" and pub.get("side", {}).get("near") is True, pub)

need = flow._need(st, [st.job(j1)], [j1])
check("줄의 내 차례 단추도 같은 이름", need and [x["label"] for x in need["acts"]] == ["시작", "메모에 두기"], need)

st.decide(a["id"], True)
check("시작을 누르면 바로 시작", brief.hold(w, st.job(j1)) is False and j1 not in w.canceled)

# ───────────────────────── 3. 곁가지: 그래도 지금 / 메모에 두기, 답이 없으면 메모
print("3. 곁가지")
j2 = job("주말에 쓸 레시피 정리 앱 만들어 줘")
brief.save(st, j2, {"raw": "주말에 쓸 레시피 정리 앱 만들어 줘", "make": True, "side": True, "side_why": "켜 둔 프로젝트 어디에도 닿지 않아요",
                    "brief": {"goal": "레시피를 모아 보는 앱이 생겨요."}})
check("곁가지도 카드를 올림", brief.hold(w, st.job(j2)) is True)
a2 = st.q("SELECT * FROM asks WHERE job_id=?", (j2,))[0]
m2 = json.loads(a2["more"])
check("첫 줄 곁가지, 단추 '그래도 지금'", m2["side"]["near"] is False and m2["side"]["text"].startswith("곁가지") and m2["yes_label"] == "그래도 지금", m2)
captured = []
import memo  # noqa: E402
memo.capture = lambda s, text, src="hub", **k: captured.append((text, src)) or {"ok": True}
st.decide(a2["id"], False, status="expired")
check("곁가지에 답이 없으면 메모에 담고 그만둠", brief.hold(w, st.job(j2)) is True and j2 in w.canceled and captured and "레시피" in captured[-1][0], (w.canceled, captured))

j3 = job("가까운 새 화면 만들어 줘", topic="손글씨 폰트")
brief.save(st, j3, {"raw": "가까운 새 화면 만들어 줘", "make": True, "side": False})
brief.hold(w, st.job(j3))
a3 = st.q("SELECT * FROM asks WHERE job_id=?", (j3,))[0]
st.decide(a3["id"], False, status="expired")
check("가까운 일은 답이 없으면 그대로 시작", brief.hold(w, st.job(j3)) is False and j3 not in w.canceled)

j4 = job("새 위젯 만들어 줘", topic="손글씨 폰트")
brief.save(st, j4, {"raw": "새 위젯 만들어 줘", "make": True, "side": False})
brief.hold(w, st.job(j4))
a4 = st.q("SELECT * FROM asks WHERE job_id=?", (j4,))[0]
st.decide(a4["id"], False)
n0 = len(captured)
check("메모에 두기를 누르면 메모에 담고 그만둠", brief.hold(w, st.job(j4)) is True and j4 in w.canceled and len(captured) == n0 + 1)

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

print("\n모두 통과 (%d개)" % ok_n)
