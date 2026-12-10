#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""brief-514: 시작 전 브리프 카드(brief-523)의 빈틈 세 가지.
  1 다섯 줄을 아직 모르는 앱도 읽게 what 에 첫 줄과 다섯 줄을 모두 싣는다
  2 서버가 다시 켜져도 카드는 닫히지 않는다(답 없이 시작되거나 메모로 넘어가지 않는다)
  3 메모·제안에서 사람이 이미 고른 일에는 카드를 다시 내지 않는다
임시 폴더와 가짜 일꾼만 쓴다:  HUB_RAM_GATE=0 python3 tests/brief_514_test.py"""
from __future__ import annotations
import json, os, sys, tempfile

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


T = os.path.realpath(tempfile.mkdtemp(prefix="brief514-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0", HUB_SELF_RESTART="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"parallel": 4, "ram_gate": False, "allow_every": True, "ask_wait_min": 60}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import brief, store  # noqa: E402

DB = T + "/data/hub.db"
st = store.Store(DB)
st.x("CREATE TABLE IF NOT EXISTS projects(name TEXT PRIMARY KEY, about TEXT, state TEXT DEFAULT 'on', created REAL, updated REAL)")
st.x("INSERT OR IGNORE INTO projects(name,state) VALUES('손글씨 폰트','on')")


class W:
    def __init__(self, s):
        self.store, self.canceled, self.made = s, [], []

    def cancel(self, jid):
        self.canceled.append(jid)
        self.store.update_job(jid, status="canceled")
        return True

    def _capture_tasks(self, text, pieces, src, want=None, note=None):
        jid = self.store.add_job(None, text, text[:20], "작업실", plan)
        self.made.append(jid)
        return [{"id": jid}]

    def fix_mode(self):
        return False


plan = [{"t": "일 하기", "s": "w"}]


def job(s, raw, topic=None):
    jid = s.add_job(None, raw, raw[:20], "작업실", plan)
    s.update_job(jid, quiet=True, status="queued", **({"topic": topic} if topic else {}))
    return jid


w = W(st)

# ───────────────────────── 1. what 에 여섯 줄
print("1. 앱이 읽는 글(what)")
j1 = job(st, "레시피 정리 앱 만들어 줘")
brief.save(st, j1, {"raw": "레시피 정리 앱 만들어 줘", "make": True, "side": True, "side_why": "켜 둔 프로젝트 어디에도 닿지 않아요",
                    "brief": {"goal": "레시피를 모아 보는 앱이 생겨요.", "scope": "새 앱 폴더 하나가 생겨요."}})
check("카드를 올림", brief.hold(w, st.job(j1)) is True)
a1 = st.q("SELECT * FROM asks WHERE job_id=?", (j1,))[0]
lines = a1["what"].split("\n")
check("what 은 첫 줄 + 다섯 줄", len(lines) == 6, lines)
check("첫 줄은 곁가지 판정", lines[0].startswith("곁가지: "), lines[0])
check("다섯 줄은 이름: 글 꼴, 정해진 순서", [l.split(": ")[0] for l in lines[1:]] == list(brief.ROWS), lines)
check("목표 줄에 나누는 AI 가 적은 글", "레시피를 모아 보는 앱" in lines[1], lines[1])
pub = [x for x in st.state()["asks"] if x["id"] == a1["id"]][0]
check("화면 자료의 what 도 같고, 다섯 줄 칸도 그대로", pub["what"] == a1["what"] and len(pub.get("brief") or []) == 5, pub)

# ───────────────────────── 2. 서버가 다시 켜져도 카드는 그대로
print("2. 서버 다시 켜짐")
j2 = job(st, "새 미리보기 화면 만들어 줘", topic="손글씨 폰트")
brief.save(st, j2, {"raw": "새 미리보기 화면 만들어 줘", "make": True, "side": False})
brief.hold(w, st.job(j2))
other = st.add_ask("명령", "해도 될까요", "ls", "어떤 일", job_id=j2, blocking=True, timeout=600)
st2 = store.Store(DB)   # 다시 켜짐: _recover 가 돈다
w2 = W(st2)
rows = {r["id"]: r["status"] for r in st2.q("SELECT id, status FROM asks")}
check("보통 확인 카드는 예전처럼 닫힘", rows[other] == "expired", rows)
check("시작 전 카드는 둘 다 그대로 기다림", rows[a1["id"]] == "pending" and all(
    r["status"] == "pending" for r in st2.q("SELECT status FROM asks WHERE kind=?", (brief.KIND,))), rows)
check("가까운 일: 답 없이 시작되지 않고 계속 기다림", brief.hold(w2, st2.job(j2)) is True and j2 not in w2.canceled)
check("곁가지: 메모로 넘어가지 않고 계속 기다림", brief.hold(w2, st2.job(j1)) is True and j1 not in w2.canceled and st2.job(j1)["status"] == "queued")
check("카드를 새로 또 만들지 않음", len(st2.q("SELECT id FROM asks WHERE kind=?", (brief.KIND,))) == 2)
st2.decide(a1["id"], True)
check("다시 켜진 뒤에도 '그래도 지금'을 누르면 시작", brief.hold(w2, st2.job(j1)) is False)

# ───────────────────────── 3. 이미 고른 일은 다시 묻지 않음
print("3. 이미 고른 일")
j3 = job(st2, "새 위젯 만들어 줘")
brief.skip(st2, [j3])
check("skip 뒤에는 나누는 AI 가 make=true 라 해도 적지 않음", brief.save(st2, j3, {"raw": "새 위젯 만들어 줘", "make": True}) is None)
check("카드 없이 바로 시작", brief.hold(w2, st2.job(j3)) is False and not st2.q("SELECT id FROM asks WHERE job_id=?", (j3,)))
j4 = job(st2, "새 탭 만들어 줘")
brief.skip(st2, [{"id": j4}, {"id": None}, "x"])
check("capture 가 돌려준 parts 꼴도 받음", (st2.get("brief:%d" % j4) or {}).get("skip") is True)

import linkmemo  # noqa: E402
linkmemo.ensure(st2) if hasattr(linkmemo, "ensure") else None
res = linkmemo.save_memo(st2, kind="note", title="주말 레시피 앱", summary="레시피 정리 앱 만들어 줘", raw_notes="레시피 정리 앱 만들어 줘")
check("메모 하나 담기", res.get("ok"), res)
out = linkmemo.apply_memo(st2, w2, res["item"]["id"], line="레시피 정리 앱 만들기")
check("메모에서 적용하면 일이 생김", out.get("ok") and w2.made, out)
jm = w2.made[-1]
check("그 일에는 시작 전 카드를 다시 내지 않음", (st2.get("brief:%d" % jm) or {}).get("skip") is True
      and brief.save(st2, jm, {"raw": "레시피 정리 앱 만들어 줘", "make": True, "side": True}) is None
      and brief.hold(w2, dict(st2.job(jm), status="queued")) is False)

src = lambda name: open(os.path.join(HERE, name), encoding="utf-8").read()
check("제안 적용·기능 붙이기도 같은 표시를 남김", "_brief.skip(store, jobs)" in src("suggest.py") and "_brief.skip(w.store" in src("addonplan.py"))

print("\n모두 통과 (%d개)" % ok_n)
