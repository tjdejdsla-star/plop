#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-661 2단계 시험:
1) 0단계 규칙 즉시 통과(AI 호출 0회, 0.5초 이내) 및 안전 차단(새로 만들기·앞일 참조·복합·첨부·플롭 고치기)
2) 1단계 경량 핵심 정리(plan_fast.md) 및 escalate/heavy/make 시 2단계 심화 계획(plan.md) 자동 승격
3) 2단계 심화 계획 직행(새로 만들기·설계·시안·위험 → 브리프 누락 0건)
4) 탐색 범위 축소: dispatch.fill 프로젝트·열린 줄·이동 예 가지치기, _amend_targets 가지치기, _plan_talk_lines 조건부 첨부
"""
import json, os, sys, tempfile, time

os.environ["HUB_RAM_GATE"] = "0"
HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubplanfast2-")
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
os.environ["HUB_DATA"] = tmp + "/data"
os.environ["HUB_WORK_DIR"] = tmp + "/Work"
sys.path.insert(0, HUB)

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

st = store.Store(tmp + "/data/hub.db")
dispatch.ensure(st)
w = worker.Worker(st, "http://127.0.0.1:8787")

ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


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


# ---- 1. 0단계 즉시 통과 및 안전 차단 검증
eng_zero = ScriptedEng([])
w._candidates = lambda role, size=None, want=None, cat=None: ([(eng_zero, "sonnet")], [], [(eng_zero, "sonnet")])

now = time.time()
st.db.execute("INSERT OR REPLACE INTO projects(name, about, state, created, updated) VALUES (?,?,?,?,?)",
              ("회사업무", "회사 행정·일정·문서 처리", "on", now, now))
st.db.commit()

eid_cal = st.add_entry("내일 오후 3시 치과 캘린더에 등록해 줘 (프로젝트: 회사업무)", "web")
jid_cal = st.add_job(eid_cal, "내일 오후 3시 치과 캘린더에 등록해 줘", "임시", "작업실", [], status="planning")
t0 = time.time()
w._plan(eid_cal)
dt = time.time() - t0
j_cal = st.job(jid_cal)

check(f"0단계 즉시 통과: AI 호출 0회, {dt:.3f}초 만에 완료", len(eng_zero.prompts) == 0 and dt < 0.5)
check("0단계 결과 필드 확정(size=light, lvl=easy, need=files, topic=회사업무)",
      j_cal["size"] == "light" and j_cal["lvl"] == "easy" and j_cal["need"] == "files" and j_cal["topic"] == "회사업무")

eid_tr = st.add_entry("이 문장 영어로 번역해 줘", "web")
st.add_job(eid_tr, "이 문장 영어로 번역해 줘", "임시", "작업실", [], status="planning")
check("단순 번역 요청은 0단계(instant) 판정", w._plan_tier(st.entry(eid_tr)) == "instant")

# 안전 차단 케이스들
check("새로 만들기 요청은 반드시 2단계(full)", w._plan_tier({"text": "새 출석부 앱 만들어 줘"}) == "full")
check("기획·설계 요청은 반드시 2단계(full)", w._plan_tier({"text": "결제 모듈 아키텍처 설계해 줘"}) == "full")
check("시안·디자인 요청은 반드시 2단계(full)", w._plan_tier({"text": "포스터 시안 3개 만들어 줘"}) == "full")
check("첨부 포함 요청은 반드시 2단계(full)", w._plan_tier({"text": "이 사진 정리해 줘\n\n[첨부]\n- 사진: /tmp/a.png"}) == "full")
check("복합 요청은 반드시 2단계(full)", w._plan_tier({"text": "다운로드 폴더 정리하고\n보고서 초안도 써 줘"}) == "full")
check("앞일 참조('아까')는 0단계 차단 → 1단계(fast)", w._plan_tier({"text": "아까 그 일정 4시로 바꿔 줘"}) == "fast")
check("일반 단일 수정은 1단계(fast)", w._plan_tier({"text": "회의 메모 오타만 고쳐 줘"}) == "fast")

# ---- 2. 1단계 경량 핵심 정리(plan_fast.md) 실행 및 자동 2단계 승격 검증
fast_ok_json = json.dumps({
    "escalate": False,
    "items": [{"raw": "회의 메모 오타만 고쳐 줘", "title": "회의 메모 오타 고치기", "cat": "작업실",
               "topic": "", "line": None, "line_title": "회의 메모 오타 고치기",
               "body": "회의 메모의 오타를 확인하고 고친다.", "mine": False, "feedback": False,
               "plan": ["현재 파일 확인", "오타 수정"], "size": "light", "need": "write",
               "level": "easy", "uses": [], "checks": [], "amends": None, "redo": False, "same": False, "correct": False, "order": None}]
}, ensure_ascii=False)
eng_fast = ScriptedEng([fast_ok_json])
w._candidates = lambda role, size=None, want=None, cat=None: ([(eng_fast, "sonnet")], [], [(eng_fast, "sonnet")])

eid_f = st.add_entry("회의 메모 오타만 고쳐 줘", "web")
jid_f = st.add_job(eid_f, "회의 메모 오타만 고쳐 줘", "임시", "작업실", [], status="planning")
w._plan(eid_f)
check("1단계 경량 경로는 plan_fast.md 를 1회만 호출", len(eng_fast.prompts) == 1 and "간단한 단일 요청을 빠르게 정리하는" in eng_fast.prompts[0])
check("1단계 경량 경로로 작업 제목·크기 확정", st.job(jid_f)["title"] == "회의 메모 오타 고치기" and st.job(jid_f)["size"] == "light")

# 자동 2단계 승격 (1단계에서 escalate=True 반환 → 즉시 plan.md 로 승격하여 brief 저장)
fast_esc_json = json.dumps({"escalate": True, "items": [{"raw": "출석 체크 기능 손봐 줘", "title": "출석 체크 기능", "size": "heavy"}]}, ensure_ascii=False)
full_res_json = json.dumps({
    "items": [{"raw": "출석 체크 기능 손봐 줘", "title": "출석 체크 기능 만들기", "cat": "작업실",
               "topic": "회사업무", "line": None, "line_title": "출석 체크 기능",
               "body": "새 출석 체크 화면과 저장 기능을 만든다.", "mine": False, "feedback": False,
               "plan": ["현재 구조 확인", "기능 구현", "시험 확인"], "size": "heavy", "need": "code",
               "level": "normal", "uses": [], "feel": False, "risk": "low",
               "make": True, "brief": {"goal": "출석 체크 화면이 생겨요", "better": "", "scope": "회사업무 앱", "undo": "되돌리기 단추로 취소"},
               "side": False, "side_why": "회사업무와 이어져요", "checks": ["출석 저장이 동작한다"],
               "missions": [], "amends": None, "redo": False, "same": False, "correct": False, "order": None, "order_why": ""}]
}, ensure_ascii=False)
eng_esc = ScriptedEng([fast_esc_json, full_res_json])
w._candidates = lambda role, size=None, want=None, cat=None: ([(eng_esc, "sonnet")], [], [(eng_esc, "sonnet")])

eid_e = st.add_entry("출석 체크 기능 손봐 줘", "web")
jid_e = st.add_job(eid_e, "출석 체크 기능 손봐 줘", "임시", "작업실", [], status="planning")
w._plan(eid_e)
check("1단계 escalate=True 시 자동으로 2단계(plan.md) 승격 호출",
      len(eng_esc.prompts) == 2 and "간단한 단일 요청을 빠르게 정리하는" in eng_esc.prompts[0] and "받은 글을 일 단위로 나누는" in eng_esc.prompts[1])
check("승격 후 2단계 심화 계획 결과(title·size=heavy) 정상 반영",
      st.job(jid_e)["title"] == "출석 체크 기능 만들기" and st.job(jid_e)["size"] == "heavy")

# ---- 3. prompts/plan_fast.md 캐시 친화 및 경량화 비율 검증
with open(os.path.join(HUB, "prompts", "plan.md"), encoding="utf-8") as f:
    p_full = f.read()
with open(os.path.join(HUB, "prompts", "plan_fast.md"), encoding="utf-8") as f:
    p_fast = f.read()
check(f"plan_fast.md 가 plan.md 대비 45% 이하 경량({len(p_fast)} vs {len(p_full)})", len(p_fast) < len(p_full) * 0.45)
ctx_idx = p_fast.index("\n[현재 맥락]\n")
check("plan_fast.md 도 고정 앞부분(캐시 대상) 90% 이상", ctx_idx / float(len(p_fast)) >= 0.90)

# ---- 4. 탐색 범위 축소(가지치기) 검증
# 4-1. 프로젝트 15개 + 열린 줄 18개 + 이동 10개 생성 후 fill(slim=True / False) 확인
for i in range(15):
    pname = f"프로젝트{i}" if i != 12 else "알파카앱"
    pabout = f"설명 {i}" if i != 12 else "알파카 이미지 편집기"
    st.db.execute("INSERT OR REPLACE INTO projects(name, about, state, created, updated) VALUES (?,?,?,?,?)",
                  (pname, pabout, "on", now - i * 100, now - i * 100))
    st.db.execute("INSERT INTO threads(project, title, state, created, updated) VALUES (?,?, 'open', ?, ?)",
                  (pname, f"{pname} 줄 작업 {i}", now - i * 100, now - i * 100))
st.db.commit()
st.set(dispatch.MOVES, [{"text": f"이동예시 {i}", "to": f"프로젝트{i}"} for i in range(10)])

tpl = "P:\n{projects}\nL:\n{lines}\nM:\n{moves}"
filled_slim = dispatch.fill(st, tpl, {"text": "알파카앱 아이콘 색상 조정해 줘"}, slim=True)
filled_full = dispatch.fill(st, tpl, {"text": "알파카앱 아이콘 색상 조정해 줘"}, slim=False)

p_slim_n = len([ln for ln in filled_slim.split("L:\n")[0].splitlines() if ln.strip().startswith("- ")])
l_slim_n = len([ln for ln in filled_slim.split("L:\n")[1].split("M:\n")[0].splitlines() if ln.strip().startswith("L")])
m_slim_n = len([ln for ln in filled_slim.split("M:\n")[1].splitlines() if ln.strip().startswith('"')])
p_full_n = len([ln for ln in filled_full.split("L:\n")[0].splitlines() if ln.strip().startswith("- ")])
l_full_n = len([ln for ln in filled_full.split("L:\n")[1].split("M:\n")[0].splitlines() if ln.strip().startswith("L")])

check(f"dispatch.fill(slim=True) 가지치기: 프로젝트 {p_slim_n}<=5, 줄 {l_slim_n}<=6, 이동 {m_slim_n}<=3",
      p_slim_n == 5 and l_slim_n == 6 and m_slim_n == 3)
check(f"dispatch.fill(slim=False) 가지치기: 프로젝트 {p_full_n}<=8, 줄 {l_full_n}<=10",
      p_full_n == 8 and l_full_n == 10)
check("관련 프로젝트('알파카앱')가 오래됐어도 키워드 매칭으로 상위 포함됨", "알파카앱" in filled_slim)

# 4-2. _amend_targets 가지치기 검증
for i in range(14):
    e_old = st.add_entry(f"예전 일 {i}", "web")
    title_i = "알파카 배너 고치기" if i == 0 else f"무관한 작업 {i}"
    st.add_job(e_old, title_i, title_i, "작업실", [], status="done")
    st.db.execute("UPDATE jobs SET finished=? WHERE entry_id=?", (now - (14 - i) * 60, e_old))
st.db.commit()
e_now = st.add_entry("알파카 배너 글씨 키워 줘", "web")
t_slim = w._prune_amend_targets(w._amend_targets(e_now), query="알파카 배너 글씨 키워 줘", slim=True)
t_full = w._prune_amend_targets(w._amend_targets(e_now), query="알파카 배너 글씨 키워 줘", slim=False)
check(f"_amend_targets(slim=True) 5건으로 가지치기 & 관련 일 포함",
      len(t_slim) == 5 and any("알파카 배너" in x["title"] for x in t_slim))
check(f"_amend_targets(slim=False) 8건으로 가지치기", len(t_full) == 8)

# 4-3. _plan_talk_lines 조건부 첨부 검증 (30분 전 대화는 독립 요청에서 생략, 지시어 요청에서는 포함)
st.db.execute("DELETE FROM talk")
st.db.execute("INSERT INTO talk(role, text, at, done) VALUES ('me', '30분 전 나눈 옛 대화 내용입니다', ?, 1)", (now - 1800,))
st.db.commit()
tl_indep = w._plan_talk_lines({"created": now, "text": "알파카앱 아이콘 색상을 조금 더 밝게 고쳐 줘"})
tl_ref = w._plan_talk_lines({"created": now, "text": "아까 말한 그거 색상을 조금 더 밝게 고쳐 줘"})
check("독립 요청에서는 10분 이상 지난 대화 생략", len(tl_indep) == 0)
check("지시어('아까·그거') 요청에서는 90분 이내 대화 포함", len(tl_ref) == 1 and "30분 전" in tl_ref[0])

print("\n모두 통과 (%d개)" % ok_n)
