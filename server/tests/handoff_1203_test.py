#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""handoff-1203·harness-1203 시험: 넘김 파일, 빈 결과·한도 글은 끝남 아님, 이어받기는 새 세션 + 넘김 글, 같은 모델은 resume,
그리고 Claude 일 AI 의 시작 환경(플러그인 고르기)·결과 틀(json → 예전 줄). AI 를 부르지 않는다(가짜 엔진).
python3 tests/handoff_1203_test.py"""
import json, os, sys, tempfile, time

os.environ.setdefault("PLOP_RAM_GATE", "0")
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, PLOP)
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False, default=str)[:2000] if not isinstance(show, str) else show[:2000])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="handoff1203-"))
os.environ["PLOP_DATA"] = T + "/data"
os.environ["PLOP_CONFIG"] = T + "/data/config.json"
os.environ["PLOP_WORK_DIR"] = T + "/Work"
os.makedirs(T + "/data")
os.makedirs(T + "/Work/drafts")
json.dump({"parallel": 4, "ram_gate": False, "report_gate": {"off": True}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import handoff, kit, store, worker  # noqa: E402
from engines import base as ebase  # noqa: E402
from engines import claude_code  # noqa: E402

# ───────────────────────── 1. 판정 하나: 빈 결과·한도 글은 끝남이 아니다
print("1. 끝남 판정")
r = ebase.settle({"ok": True, "text": "   "})
check("(c) 빈 결과는 끝남이 아니다(다음 AI 로 넘길 멈춤)", not r["ok"] and r["fail"] == "down" and r["subtype"] == "empty", r)
r = ebase.settle({"ok": True, "text": "⚠ Individual quota reached. Resets in 1h13m29s."})
check("(b) Gemini 한도 글뿐이면 끝남이 아니다", not r["ok"] and r["fail"] == "limit", r)
r = ebase.settle({"ok": True, "text": "⚠ failed to construct executor: plan model not specified\n\n⚠ failed to construct executor: plan model not specified"})
check("시작하지 못한 까닭만 온 답은 끝남이 아님", r["ok"] is False and r["fail"] == "other")
r = ebase.settle({"ok": True, "text": "⚠ 버튼 색이 옅어요"})
check("한국어 답은 그대로", r["ok"] is True)
r = ebase.settle({"ok": True, "text": "한도를 설명했어요.\n요약: 한도 안내를 정리했어요"})
check("요약이 있는 정상 답은 그대로 끝남", r["ok"])

# ───────────────────────── 2. 넘김 파일
print("2. 넘김 파일")
D = T + "/data"
os.makedirs(D + "/run/live/7")
with open(D + "/run/live/7/out.jsonl", "w") as f:
    for m in [{"type": "assistant", "message": {"content": [{"type": "text", "text": "[단계 1]\n자료를 읽어요"}]}},
              {"type": "assistant", "message": {"content": [{"type": "thinking", "thinking": "표를 먼저 만들자"},
                                                            {"type": "tool_use", "name": "Write", "input": {"file_path": T + "/Work/drafts/표.md", "content": "x"}}]}},
              {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "Bash", "input": {"command": "export TOKEN=sk-ant-abcdefghijklmnop1234 && ls"}}]}}]:
        f.write(json.dumps(m, ensure_ascii=False) + "\n")
began = time.time() - 5
open(T + "/Work/drafts/표.md", "w").write("표")
ws = T + "/ws/7/plop"
os.makedirs(ws + "/web")
open(ws + "/web/index.html", "w").write("<p>")
job = {"id": 7, "title": "표 만들기", "raw": "자료로 표 만들어 줘", "plan": [{"t": "자료 읽기", "s": "d"}, {"t": "표 만들기", "s": "c"}, {"t": "정리", "s": "w"}]}
n, p = handoff.write(D, 7, job, "Claude", "opus", "limit", "You've hit your limit", started=began, work_dir=T + "/Work", ws_dir=ws, sid="s1")
body = open(p).read()
check("넘김 파일을 만든다(원문·남은 것·마지막 도구·생각)", n == 1 and "자료로 표 만들어 줘" in body and "- 표 만들기" in body and "- 정리" in body
      and "자료 읽기" not in body.split("### 남은 것")[1].split("###")[0] and "Write" in body and "표를 먼저 만들자" in body, body)
check("(f) 고치기 사본에서 바뀐 파일을 적는다", "web/index.html" in body and "고치기 사본" in body, body)
check("AI 가 쓴 파일도 바뀐 파일에 들어간다", "표.md" in body, body)
check("비밀값은 가린다", "sk-ant-abcdefghijklmnop1234" not in body and "[가림]" in body, body)
check("결과물이 아니라고 적어 둔다", "결과물이 아니에요" in body)
n2, _ = handoff.write(D, 7, job, "Gemini", "", "empty", started=began, work_dir=T + "/Work")
check("(g) 두 번 끊기면 차례 2 로 이어 적는다", n2 == 2 and "## 차례 2 · Gemini" in open(p).read() and open(p).read().count("## 부탁 원문") == 1)
check("넘김 글은 '먼저 읽고 남은 것부터'로 시작한다", handoff.preface(D, 7).startswith("[넘겨받은 일] 앞 AI 가 하다 끊긴 일이에요"))
check("화면용 기록", handoff.card(D, 7) == {"n": 2, "from": "Gemini", "to": "", "fail": "empty", "file": "data/handoff/7.md"}, handoff.card(D, 7))

# ───────────────────────── 3. 가짜 엔진으로 worker 흘려 보기
print("3. worker: 끊기면 넘김 파일 → 다음 AI 는 새 세션 + 넘김 글")


class FRun:
    detached = False

    def __init__(self, evs):
        self.evs = evs

    def events(self):
        for e in self.evs:
            yield e

    def kill(self):
        pass


class FEng:
    nudge = False
    type = "fake"

    def __init__(self, name, label, script):
        self.name, self.label, self.script, self.calls = name, label, list(script), []
        self.conf = {}

    def available(self):
        return True

    def models(self):
        return ["opus", "sonnet"]

    def where(self):
        return None

    def start(self, req):
        self.calls.append({"prompt": req.prompt, "resume": req.resume, "model": req.model})
        kind = self.script.pop(0)
        evs = [{"t": "session", "id": "%s-s%d" % (self.name, len(self.calls))}]
        if kind == "limit":
            res = {"ok": False, "text": "You've hit your limit · resets 5am", "fail": "limit", "subtype": "error", "stderr": ""}
        elif kind == "quota":
            res = ebase.settle({"ok": True, "text": "⚠ Individual quota reached. Resets in 1h13m29s.", "stderr": ""})
        elif kind == "empty":
            res = ebase.settle({"ok": True, "text": "", "stderr": ""})
        else:
            res = {"ok": True, "text": "[단계 1]\n이어서 끝냈어요.\n요약: 표를 마저 만들었어요\n바뀐 것: 없음\n파일: 없음", "fail": None, "stderr": ""}
        res.update(t="result", usage={"duration_ms": 10, "cost": 0, "turns": 1})
        res.setdefault("fail", None)
        return FRun(evs + [res])


st = store.Store(D + "/plop.db")
w = worker.Worker(st, "http://127.0.0.1:1")
w._limit_plan = lambda jid, j, c, p: (c, p)
w._cool = lambda eng, blob="": time.time() + 3600
w._model_limit = lambda *a, **k: None


def new_job(raw):
    jid = st.add_job(None, raw, raw[:20], "작업실", [{"t": "일 하기", "s": "w"}], status="queued")
    return jid


def run(jid, cands):
    w._choose_job = lambda j, free=False: (cands, cands, None)
    with w.lock:
        w.active[jid] = {"live": True}
    try:
        w._run(jid)
    finally:
        with w.lock:
            w.active.pop(jid, None)
    return st.job(jid)


A = FEng("fa", "Claude", ["limit"])
B = FEng("fb", "Gemini", ["done"])
j1 = new_job("보고서 표 만들어 줘")
jj = run(j1, [(A, "opus"), (B, "neon")])
check("(a) Claude 한도 → Gemini 가 이어서 끝냄", jj["status"] == "done", jj)
check("(a) Gemini 는 새 세션(resume 없음) + 넘김 글을 받는다", B.calls[0]["resume"] is None and B.calls[0]["prompt"].startswith("[넘겨받은 일]"), B.calls)
check("(a) 넘김 파일이 남고 받아 간 AI 가 적힌다", handoff.card(D, j1)["to"].startswith("Gemini") and handoff.card(D, j1)["from"] == "Claude", handoff.card(D, j1))
notes = json.dumps(st.job(j1), ensure_ascii=False)
check("일 기록에 누가 이어서 하는지 한 줄", any(n["t"] == "한도가 다 돼서 다른 AI 가 이어서 하고 있어요." for n in st.job(j1)["notes"]), st.job(j1)["notes"])
import dispatch
check("바깥 과정 줄에는 그 한 줄만(넘기는 뒷이야기는 일 기록에만)",
      [x for x in dispatch.job_process(st.job(j1)) if "이어" in x or "넘" in x] == ["한도가 다 돼서 다른 AI 가 이어서 하고 있어요."], dispatch.job_process(st.job(j1)))
check("일 카드에 handoff 가 실린다", json.loads(st.job(j1)["handoff"])["n"] == 1)

A2 = FEng("fa", "Claude", ["done"])
B2 = FEng("fb", "Gemini", ["quota"])
j2 = new_job("자료 조사해 줘")
jj = run(j2, [(B2, "neon"), (A2, "opus")])
check("(b) Gemini 한도 글만 → 끝남 아니고 Claude 가 넘김 글로 이어받음", jj["status"] == "done" and A2.calls[0]["prompt"].startswith("[넘겨받은 일]"), jj)

A3 = FEng("fa", "Claude", ["empty"])
B3 = FEng("fb", "Gemini", ["done"])
j3 = new_job("정리해 줘")
jj = run(j3, [(A3, "opus"), (B3, "neon")])
check("(c) 빈 결과 → 끝남 아니고 다음 AI 가 이어받음", jj["status"] == "done" and B3.calls and handoff.card(D, j3)["fail"] == "empty", [jj, handoff.card(D, j3)])

A4 = FEng("fa", "Claude", ["empty"])
j4 = new_job("마지막 하나만 해 줘")
jj = run(j4, [(A4, "opus")])
check("넘길 AI 가 없으면 멈춤(끝남 아님) + 넘김 파일", jj["status"] == "failed" and handoff.meta(D, j4).get("n") == 1, jj)
st.update_job(j4, status="queued", followup="이어서 끝까지 해 줘", engine="fa", model="opus", session_id=handoff.meta(D, j4).get("dead_sid") or "fa-s1")
A4b = FEng("fa", "Claude", ["done"])
jj = run(j4, [(A4b, "opus")])
check("(d) 빈 결과로 끊긴 일에 이어 시키기 → 죽은 세션을 잇지 않고 새 세션 + 넘김 글", A4b.calls[0]["resume"] is None and A4b.calls[0]["prompt"].startswith("[넘겨받은 일]") and jj["status"] == "done", A4b.calls)

A5 = FEng("fa", "Claude", ["limit"])
j5 = new_job("긴 일 해 줘")
jj = run(j5, [(A5, "opus")])
check("넘길 곳 없는 한도 → 줄에 다시 서서 기다림(끝남 아님)", jj["status"] == "queued" and handoff.meta(D, j5).get("fail") == "limit", jj)
A5b = FEng("fa", "Claude", ["done"])
jj = run(j5, [(A5b, "opus")])
check("(e) 같은 AI·같은 모델이 한도 풀린 뒤 → 하던 대화를 resume", A5b.calls[0]["resume"] == st.job(j5)["session_id"] or A5b.calls[0]["resume"] == "fa-s1", A5b.calls)
check("(e) resume 땐 넘김 글을 다시 붙이지 않는다", not A5b.calls[0]["prompt"].startswith("[넘겨받은 일]"))

A6 = FEng("fa", "Claude", ["limit"])
j6 = new_job("또 긴 일 해 줘")
run(j6, [(A6, "opus")])
A6b = FEng("fa", "Claude", ["done"])
run(j6, [(A6b, "sonnet")])
check("한도 풀린 뒤 다른 모델이 맡으면 새 세션 + 넘김 글", A6b.calls[0]["resume"] is None and A6b.calls[0]["prompt"].startswith("[넘겨받은 일]"), A6b.calls)

# 앞 AI 가 못 끝냈고 이어 할 AI 가 쉬는 중: 버리지 않고 풀릴 때 잇는다. 쉬는 AI 도 없으면 까닭을 말하고 멈춘다 (tenx-1223)
for resting in (True, False):
    A7, B7 = FEng("fa", "Claude", ["empty"]), FEng("fb", "Gemini", ["done"])
    j7 = new_job("이어 할 AI 가 %s 일" % ("쉬는" if resting else "없는"))
    w.cool.clear()
    if resting:
        w.cool["fb"] = time.time() + 3000
    first = iter([[(A7, "opus"), (B7, "neon")]])
    w._choose_job = lambda j, free=False: (next(first, []), [(A7, "opus"), (B7, "neon")], None)
    with w.lock:
        w.active[j7] = {"live": True}
    w._run(j7)
    with w.lock:
        w.active.pop(j7, None)
    jj = st.job(j7)
    if resting:
        check("이어 할 AI 가 쉬는 중이면 줄에 서서 기다림", jj["status"] == "queued" and any("자동으로 이어서" in n["t"] for n in jj["notes"]) and not B7.calls, jj)
    else:
        check("쉬는 AI 도 없으면 멈추고 까닭을 말함", jj["status"] == "failed" and jj["error"] == "Claude가 끝내지 못했고, 이어서 할 수 있는 다른 AI 가 없어요.", jj)
w.cool.clear()
w.paused_until = 0
st.set("limit_wait", None)

# ───────────────────────── 4. 일 AI 시작 환경·결과 틀 (harness-1203)
print("4. Claude 일 AI 시작 환경과 결과 틀")
names = ["swift-lsp@o", "swiftui-pro@s", "impeccable@i", "kordoc@k", "caveman@c", "context-mode@c", "security-guidance@o", "korean-law@k", "modern-web-guidance@g", "plannotator@p"]
pk = kit.pick_plugins({"title": "아이폰 앱 서랍 고치기", "need": "code"}, "", names, {})
check("앱 일은 Swift 플러그인만(+코드 일의 보안 안내)", set(pk) == {"swift-lsp@o", "swiftui-pro@s", "security-guidance@o"}, pk)
check("조사 일은 플러그인 없이", kit.pick_plugins({"title": "요즘 AI 뉴스 조사", "need": "research"}, "", names, {}) == [])
s = json.loads(kit.plugin_settings({"title": "안내문 hwp"}, "", names, {"user_plugins": True}))   # polish-1210: 기본이 꾸러미 방식(bundle-1210)이 돼서, 켜 둔 플러그인 고르기는 예전 방식(user_plugins)일 때만
check("켜 둔 것 가운데 고른 것만 true, 나머지 false", s["enabledPlugins"]["kordoc@k"] is True and s["enabledPlugins"]["context-mode@c"] is False and len(s["enabledPlugins"]) == len(names), s)
check("설정 off 면 예전 그대로", kit.plugin_settings({}, "", names, {"off": True}) is None)
check("캘린더 일만 claude.ai 커넥터", kit.claudeai_on({"title": "내일 일정 캘린더에 넣어 줘"}, "", None, {}) and not kit.claudeai_on({"title": "표 만들기"}, "", None, {}))
check("연결 도구를 열어 준 대화는 커넥터", kit.claudeai_on({}, "", ["mcp__claude_ai_Google_Calendar__list_events"], {}))

eng = claude_code.ClaudeCode("claude", {})


class Q:
    pass


q = Q()
q._schema = "work"
stt = {"result": None, "text": "", "plain": []}
msgs = [{"type": "assistant", "message": {"content": [{"type": "text", "text": "[단계 1]\n다 만들었어요.\n시안: A | 하나 | 한 줄 | a.html\n요약: 옛 줄"}]}},
        {"type": "assistant", "message": {"content": [{"type": "tool_use", "name": "StructuredOutput", "input": {}}]}},
        {"type": "result", "subtype": "success", "is_error": False, "result": "{\"summary\":\"x\"}", "usage": {},
         "structured_output": {"summary": "표를 만들었어요", "changes": [{"before": "표 없음", "after": "표 있음"}], "evidence": ["열어 봄"],
                               "file": "[표](drafts/표.md)", "next": [{"label": "캘린더에 넣기", "ask": "마감을 캘린더에 넣어 줘"}], "missed": "", "mine": []}}]
for m in msgs:
    list(eng.parse(m, stt, q) or ())
t = stt["result"]["text"]
check("결과 틀 → 예전 끝맺는 줄(파일은 경로만, 다음 단추)", "요약: 표를 만들었어요" in t and "파일: drafts/표.md" in t and "다음: 캘린더에 넣기 | 마감을 캘린더에 넣어 줘" in t
      and "바뀐 것: 표 없음 → 표 있음" in t and "요약: 옛 줄" not in t, t)
check("틀에 없는 줄(시안:)과 마지막 말은 남긴다", "시안: A | 하나 | 한 줄 | a.html" in t and "다 만들었어요." in t, t)
import outgate  # noqa: E402
rep = outgate.parse(t)
check("outgate 가 그대로 읽는다", rep["head"] == "표를 만들었어요" and rep["next"] == ["캘린더에 넣기 | 마감을 캘린더에 넣어 줘"] and rep["changes"][0]["after"] == "표 있음", rep)
stt = {"result": None, "text": "", "plain": []}
for m in [{"type": "assistant", "message": {"content": [{"type": "text", "text": "끝났어요\n요약: 줄로 쓴 요약\n파일: 없음"}]}},
          {"type": "result", "subtype": "error_max_structured_output_retries", "is_error": True, "result": "", "usage": {}}]:
    list(eng.parse(m, stt, q) or ())
check("틀을 못 채웠으면 글의 끝맺는 줄로 읽고 끝남으로 둔다", stt["result"]["ok"] and "요약: 줄로 쓴 요약" in stt["result"]["text"], stt["result"])
stt = {"result": None, "text": "", "plain": []}
for m in [{"type": "result", "subtype": "error", "is_error": True, "result": "You've hit your limit", "usage": {}}]:
    list(eng.parse(m, stt, q) or ())
check("한도로 끝나면 한도 글 그대로(판정이 한도로 본다)", not stt["result"]["ok"] and "limit" in stt["result"]["text"])

qq = Q()
qq._schema = "review"
stt = {"result": None, "text": "", "plain": []}
for m in [{"type": "assistant", "message": {"content": [{"type": "text", "text": "[검토]\n읽었어요."}]}},
          {"type": "result", "subtype": "success", "is_error": False, "result": "{}", "usage": {},
           "structured_output": {"verdict": "고칠 것 있음", "fixes": ["표의 합계가 틀려요"], "summary": "합계 하나"}}]:
    list(eng.parse(m, stt, qq) or ())
ok, notes = worker.Worker._verdict(stt["result"]["text"])
check("검토 틀 → 판정·고칠 것을 worker 가 그대로 읽는다", ok is False and "합계가 틀려요" in notes, stt["result"]["text"])

print("\n%d개 모두 통과" % ok_n)
