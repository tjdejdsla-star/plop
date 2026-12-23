#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""나누기 시험 (plopfix-661, fast5-1223):
1) 어떤 부탁이든 나누는 AI 를 한 번만 부른다. 짧은 지시문으로 먼저 나눠 보고 다시 부르던 길과, 낱말만 보고 AI 없이 정하던 길은 없앴다
2) 새로 만들기는 브리프까지 한 번에 정해진다
3) 탐색 범위 축소: dispatch.fill 프로젝트·열린 줄·이동 예 가지치기, _amend_targets 가지치기, _plan_talk_lines 조건부 첨부
"""
import json, os, sys, tempfile, time
from _tools import check

os.environ["PLOP_RAM_GATE"] = "0"
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="plopplanfast2-")
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ["PLOP_DATA"] = tmp + "/data"
os.environ["PLOP_WORK_DIR"] = tmp + "/Work"
sys.path.insert(0, PLOP)

import config, dispatch, store, worker

cfg = {
    "owner": {"name": "시험", "about": ""},
    "cats": [{"name": "작업실", "match": ""}],
    "engines": {
        "claude": {"type": "claude_code"},
        "gemini": {"type": "agy"},
    },
    "roles": {
        "plan": ["claude:sonnet", "gemini"],
        "talk": ["claude:sonnet", "gemini"],
        "work": ["claude", "gemini"],
    },
}
with open(tmp + "/data/config.json", "w", encoding="utf-8") as f:
    json.dump(cfg, f, ensure_ascii=False)
config.reload()

st = store.Store(tmp + "/data/plop.db")
dispatch.ensure(st)
w = worker.Worker(st, "http://127.0.0.1:8787")


class SeqRun:
    def __init__(self, text):
        self._text = text

    def kill(self):
        pass

    def events(self):
        yield {"t": "result", "ok": True, "text": self._text, "usage": {}, "fail": None, "subtype": "", "stderr": ""}


class ScriptedEng:
    def __init__(self, responses):
        self.name = "claude"
        self.type = "claude_code"
        self.auth = "subscription"
        self.label = "Claude"
        self.conf = {}
        self.responses = list(responses)
        self.prompts = []

    def available(self):
        return True

    def models(self):
        return ["sonnet", "haiku"]

    def start(self, req):
        self.prompts.append(req.prompt)
        txt = self.responses.pop(0) if self.responses else "{}"
        return SeqRun(txt)


# ---- 1. 부탁 하나에 나누는 AI 한 번
now = time.time()
st.db.execute("INSERT OR REPLACE INTO projects(name, about, state, created, updated) VALUES (?,?,?,?,?)",
              ("회사업무", "회사 행정·일정·문서 처리", "on", now, now))
st.db.commit()


def plan(text, **item):
    """글 하나를 나눈다. → (나누는 AI, 일 번호)"""
    base = {"raw": text, "title": text[:20], "cat": "작업실", "topic": "", "line": None, "line_title": text[:20], "body": text,
            "mine": False, "feedback": False, "plan": ["현재 상태 확인", "처리"], "size": "light", "need": "files", "level": "easy",
            "uses": [], "checks": [], "missions": [], "amends": None, "redo": False, "same": False, "correct": False, "order": None}
    eng = ScriptedEng([json.dumps({"items": [dict(base, **item)]}, ensure_ascii=False)])
    w._candidates = lambda role, size=None, want=None, cat=None: ([(eng, "sonnet")], [], [(eng, "sonnet")])
    eid = st.add_entry(text, "web")
    jid = st.add_job(eid, text, "임시", "작업실", [], status="planning")
    w._plan(eid)
    return eng, jid


def once(eng):
    return len(eng.prompts) == 1 and "받은 글을 일 단위로 나누는" in eng.prompts[0]


eng, jid = plan("내일 오후 3시 치과 캘린더에 등록해 줘 (프로젝트: 회사업무)", title="치과 일정 등록하기", topic="회사업무")
j = st.job(jid)
check("간단한 부탁도 나누는 AI 가 뜻을 보고 정한다", once(eng) and j["title"] == "치과 일정 등록하기" and j["topic"] == "회사업무")
eng, jid = plan("회의 메모 오타만 고쳐 줘", title="회의 메모 오타 고치기", need="write")
check("오타 고치기: 한 번, 가벼운 일", once(eng) and st.job(jid)["title"] == "회의 메모 오타 고치기" and st.job(jid)["size"] == "light")

# ---- 2. 큰 일도 한 번에: 다시 부르지 않고 브리프까지
eng, jid = plan("출석 체크 기능 손봐 줘", title="출석 체크 기능 만들기", topic="회사업무", size="heavy", need="code", level="normal",
                make=True, brief={"goal": "출석 체크 화면이 생겨요", "better": "", "scope": "회사업무 앱", "undo": "되돌리기 단추로 취소"},
                checks=["출석 저장이 동작한다"])
j = st.job(jid)
check("큰 일도 나누는 AI 는 한 번만", once(eng) and j["title"] == "출석 체크 기능 만들기" and j["size"] == "heavy")
check("브리프를 빠뜨리지 않는다", (st.get("brief:%d" % jid) or {}).get("goal") == "출석 체크 화면이 생겨요")

# ---- 3. 탐색 범위 축소(가지치기) 검증
# 3-1. 프로젝트 20개 + 열린 줄 20개 + 이동 10개 생성 후 fill 확인
for i in range(20):
    pname = f"프로젝트{i}" if i != 12 else "알파카앱"
    pabout = f"설명 {i}" if i != 12 else "알파카 이미지 편집기"
    st.db.execute("INSERT OR REPLACE INTO projects(name, about, state, created, updated) VALUES (?,?,?,?,?)",
                  (pname, pabout, "on", now - i * 100, now - i * 100))
    st.db.execute("INSERT INTO threads(project, title, state, created, updated) VALUES (?,?, 'open', ?, ?)",
                  (pname, f"{pname} 줄 작업 {i}", now - i * 100, now - i * 100))
st.db.commit()
st.set(dispatch.MOVES, [{"text": f"이동예시 {i}", "to": f"프로젝트{i}"} for i in range(10)])

filled = dispatch.fill(st, "P:\n{projects}\nL:\n{lines}\nM:\n{moves}", {"text": "알파카앱 아이콘 색상 조정해 줘"})
p_n = len([ln for ln in filled.split("L:\n")[0].splitlines() if ln.strip().startswith("- ")])
l_n = len([ln for ln in filled.split("L:\n")[1].split("M:\n")[0].splitlines() if ln.strip().startswith("L")])
m_n = len([ln for ln in filled.split("M:\n")[1].splitlines() if ln.strip().startswith('"')])
check(f"dispatch.fill 가지치기: 프로젝트 {p_n}=14, 줄 {l_n}=14, 이동 {m_n}=5", p_n == 14 and l_n == 14 and m_n == 5)
check("관련 프로젝트('알파카앱')가 오래됐어도 키워드 매칭으로 상위 포함됨", "알파카앱" in filled)

# 3-2. _amend_targets 가지치기 검증
for i in range(14):
    e_old = st.add_entry(f"예전 일 {i}", "web")
    title_i = "알파카 배너 고치기" if i == 0 else f"무관한 작업 {i}"
    st.add_job(e_old, title_i, title_i, "작업실", [], status="done")
    st.db.execute("UPDATE jobs SET finished=? WHERE entry_id=?", (now - (14 - i) * 60, e_old))
st.db.commit()
e_now = st.add_entry("알파카 배너 글씨 키워 줘", "web")
kept = w._prune_amend_targets(w._amend_targets(e_now), query="알파카 배너 글씨 키워 줘")
check("_amend_targets 8건으로 가지치기 & 관련 일 포함", len(kept) == 8 and any("알파카 배너" in x["title"] for x in kept))

# 3-3. 바로 앞 대화는 90분 안의 네 줄까지 늘 함께 싣는다 (낱말로 가려 빼면 "그거"라고 하지 않은 이어 말을 못 알아듣는다)
st.db.execute("DELETE FROM talk")
for ago, said in ((7200, "두 시간 전 이야기"), (1800, "30분 전 나눈 대화 내용입니다"), (1700, "둘"), (1600, "셋"), (1500, "넷"), (1400, "다섯")):
    st.db.execute("INSERT INTO talk(role, text, at, done) VALUES ('me', ?, ?, 1)", (said, now - ago))
st.db.commit()
lines = w._plan_talk_lines({"created": now, "text": "알파카앱 아이콘 색상을 조금 더 밝게 고쳐 줘"})
check("앞 대화는 최근 네 줄", len(lines) == 4 and "다섯" in lines[-1] and not any("30분" in x for x in lines))
st.db.execute("DELETE FROM talk WHERE at>?", (now - 1750,))
st.db.commit()
lines = w._plan_talk_lines({"created": now, "text": "글씨도 키워 줘"})
check("90분이 넘은 말은 싣지 않는다", len(lines) == 1 and "30분 전" in lines[0])

print("\n모두 통과 (%d개)" % check.n)
