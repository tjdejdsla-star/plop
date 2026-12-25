#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""verify-1203 시험: 계획 때 통과 기준 → 일 AI 에게 기준 → 끝나면 다른 Claude 가 샌드박스 안에서 직접 돌려 보고 판정 →
안 되면 같은 대화로 한 번 고치게 하고 다시 돌려 봄. AI 를 부르지 않는다(가짜 엔진).
python3 tests/verify_1203_test.py"""
import json, os, sys, tempfile, time
from unittest.mock import patch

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
            print(json.dumps(show, ensure_ascii=False, default=str)[:2500] if not isinstance(show, str) else show[:2500])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="verify1203-"))
os.environ["PLOP_DATA"] = T + "/data"
os.environ["PLOP_CONFIG"] = T + "/data/config.json"
os.environ["PLOP_WORK_DIR"] = T + "/Work"
os.makedirs(T + "/data")
os.makedirs(T + "/Work/drafts")
json.dump({"parallel": 4, "ram_gate": False, "report_gate": {"off": True}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import store, verify, worker, route  # noqa: E402
from engines import base as ebase  # noqa: E402
from engines import claude_code  # noqa: E402

D = T + "/data"

# ───────────────────────── 1. 통과 기준
print("1. 계획 때 통과 기준")
check("기준은 4개까지, 한 줄씩", verify.clean(["  앱이 빌드된다 ", "앱이 빌드된다", "x", "a b c d", "가나다라", "마바사아", "자차카타"]) == ["앱이 빌드된다", "a b c d", "가나다라", "마바사아"])
check("비코드 일도 기준이 있으면 시작 전에 남긴다", verify.save_plan(D, 9001, {"need": "write", "checks": ["안내문에 장소와 시간이 있다"]}) == ["안내문에 장소와 시간이 있다"] and verify.load(D, 9001)["checks"] == ["안내문에 장소와 시간이 있다"])
got = verify.save_plan(D, 9002, {"need": "code", "checks": ["tests/a_test.py 가 통과한다", "첫 화면에 단추가 보인다"]})
check("코드 일은 data/verify/<번호>.json 에 남긴다", got and verify.load(D, 9002)["checks"][1] == "첫 화면에 단추가 보인다", verify.load(D, 9002))
check("미션은 프로젝트의 기준을 받는다", verify.checks_for(None, D, {"id": 9099, "parent": 9002}) == got)
plan_md = open(os.path.join(PLOP, "prompts", "plan.md"), encoding="utf-8").read()
check("나누기 지시문이 위험·어려움·주관 판단에도 기준을 세운다", "risk 가 high" in plan_md and "feel 이 true" in plan_md and "시작하기 전" in plan_md and "\"checks\":[]" in plan_md)
check("일 AI 에게 줄 말에 기준이 번호로", "[통과 기준]" in verify.work_note(got) and "2. 첫 화면에 단추가 보인다" in verify.work_note(got) and verify.work_note([]) == "")
check("독립 검토 선별이 큰 일 밖 위험·어려움·주관성도 본다",
      route.council_wanted("big", {"risk": "high"}) and route.council_wanted("big", {"level": "hard"})
      and route.council_wanted("big", {"feel": True}) and route.council_wanted("big", {}, big=True)
      and not route.council_wanted("big", {}) and not route.council_wanted("off", {"risk": "high"}))
with patch.object(route, "settings", return_value={"save": "save"}):
    check("절약 모드의 big 검토는 큰 일과 명시 요청에만 붙는다",
          not route.council_wanted("big", {"risk": "high", "level": "hard", "feel": True})
          and route.council_wanted("big", {}, big=True) and route.council_wanted("big", {}, requested=True)
          and route.council_wanted("always", {}) and not route.council_wanted("off", {}, requested=True))

# ───────────────────────── 2. 맡을지
print("2. 어떤 일을 직접 돌려 볼까")
C = "요약: 고쳤어요\n바뀐 것: 단추 없음 → 단추 있음\n파일: 없음"
N = "요약: 살펴봤어요\n바뀐 것: 없음\n파일: 없음"
check("코드 일 + 바뀐 것 있음 → 돌려 본다", verify.wants({"need": "code", "lvl": "normal"}, C, None, D, {})[0])
check("바뀐 것이 없으면 안 돌린다", not verify.wants({"need": "code"}, N, None, D, {})[0])
check("코드 일이 아니면 안 돌린다", not verify.wants({"need": "write"}, C, None, D, {})[0])
check("기준이 있는 비코드 결과는 바뀐 것 표기와 무관하게 검토한다",
      verify.wants({"id": 9001, "need": "write", "lvl": "easy"}, N, None, D, {})[0])
check("쉬운 일은 안 돌린다(기준이 없을 때)", not verify.wants({"need": "code", "lvl": "easy"}, C, None, D, {})[0])
check("쉬운 일이라도 계획 때 기준이 있으면 돌린다", verify.wants({"id": 9002, "need": "code", "lvl": "easy"}, C, None, D, {})[0])
check("검토·가벼운 일은 안 돌린다", not verify.wants({"need": "code", "kind": "quick"}, C, None, D, {})[0])
check("설정 off", not verify.wants({"need": "code"}, C, None, D, {"off": True})[0] and not verify.wants({"need": "code"}, C, None, D, {"who": "off"})[0])
check("who=all 이면 바뀐 것이 없어도", verify.wants({"need": "code"}, N, None, D, {"who": "all"})[0])
check("평가자 보정 사례는 기준 미달·얕은 확인·취향 지적을 구분한다",
      "사소하다" in verify.calibration_note() and "확인 못 함" in verify.calibration_note() and "취향" in verify.calibration_note())
check("모델: 어려운 일 opus, 나머지 sonnet", verify.model_for({"lvl": "hard"}, {}) == "opus" and verify.model_for({"lvl": "normal"}, {}) == "sonnet")

# ───────────────────────── 3. 결과 틀·판정
print("3. 결과 틀과 판정")
so = {"checks": [{"criterion": "시험 통과", "result": "통과", "how": "python3 tests/a_test.py 12개 통과"},
                 {"criterion": "단추가 보인다", "result": "안 됨", "how": "찍어 보니 단추가 작성칸 밖으로 잘림"},
                 {"criterion": "아이폰에서 진동", "result": "확인 못 함", "how": "실제 기기가 필요"}],
      "verdict": "통과", "fixes": [], "summary": "단추 하나가 잘려요", "shot": "/tmp/x.png"}
t = verify.rebuild("[검토]\n돌려 봤어요.\n판정: 옛 줄\n요약: 옛 요약", so)
check("안 됨이 있으면 판정은 고칠 것 있음(AI 가 통과라 해도)", "판정: 고칠 것 있음" in t and "1. 기준을 넘지 못했어요: 단추가 보인다" in t, t)
check("틀 → 확인 줄 + 파일에 찍은 사진", "확인: 통과 | 시험 통과 | python3 tests/a_test.py 12개 통과" in t and "파일: /tmp/x.png" in t and "옛 요약" not in t and "돌려 봤어요." in t, t)
ok, notes = worker.Worker._verdict(t)
check("worker 의 예전 판정 읽기가 그대로 읽는다", ok is False and "단추가 보인다" in notes, [ok, notes])
v = verify.parse(t)
check("verify.parse 도 같은 판정 + 기준별 결과", v["ok"] is False and len(v["checks"]) == 3 and v["checks"][2]["result"] == "확인 못 함" and v["shot"] == "/tmp/x.png", v)
v2 = verify.parse(verify.rebuild("", dict(so, checks=so["checks"][:1] + so["checks"][2:])))
check("확인 못 함이 남으면 전체 통과하지 않는다", v2["ok"] is None and not verify.stamp(v2), v2)
tl = verify.tail(v, "Claude Sonnet")
check("일 결과 끝에 붙는 줄은 요약:/파일: 을 쓰지 않는다", "\n요약" not in tl and "\n파일" not in tl and "검토 확인: 안 됨 · 단추가 보인다 (찍어 보니" in tl and "/tmp/x.png" not in tl and "못 한 것: 직접 돌려 본 검토에서" in tl, tl)
v_ok = verify.parse(verify.rebuild("", dict(so, checks=so["checks"][:1])))
check("통과면 요약 끝에 ' · 직접 돌려 본 검토 통과'", verify.stamp(v_ok) == " · 직접 돌려 본 검토 통과" and verify.stamp(v_ok, 1).endswith("반영함") and verify.stamp(v) == "")

# 필수 기준 누락·빈 근거·중복·틀/글 경로를 같은 판정으로 막는다.
required = ["저장에 성공한다", "다시 열어도 남는다"]
full = [{"criterion": required[0], "result": "통과", "how": "저장 시험에서 성공 응답을 확인"},
        {"criterion": required[1], "result": "통과", "how": "다시 연 글과 저장한 글이 같음"}]
cases = [
    ("필수 기준 누락", full[:1]),
    ("전부 누락", []),
    ("빈 근거", [full[0], dict(full[1], how="   ")]),
    ("대신 적은 빈 표시", [full[0], dict(full[1], how="-")]),
    ("확인 못 함 포함", [full[0], dict(full[1], result="확인 못 함", how="실제 기기 없음")]),
    ("다른 기준으로 바꿈", [full[0], dict(full[1], criterion="창이 다시 보인다")]),
    ("같은 기준 중복", full + [full[0]]),
    ("알 수 없는 상태", [full[0], dict(full[1], result="아마 통과")]),
]
import kit
for label, rows in cases:
    data = dict(checks=rows, verdict="통과", fixes=[], summary="모두 통과했어요.", shot="")
    for mode, text in [("틀", verify.rebuild("", data)), ("일반 검토 틀", kit.rebuild("review", "", data)),
                       ("글", "\n".join("확인: {result} | {criterion} | {how}".format(**c) for c in rows) + "\n판정: 통과")]:
        got = verify.settle(verify.parse(text, required))
        check(label + " · " + mode, got["ok"] is None and not verify.stamp(got) and "직접 돌려 봄 · 통과" not in verify.tail(got, "검토 AI"), got)
        check(label + " · " + mode + " · 필수 항목 보존", all(any(c["criterion"] == x for c in got["checks"]) for x in required), got)
check("판정 한 줄만으로는 통과하지 않는다", verify.parse("판정: 통과")["ok"] is None)
check("조건 없는 옛 일도 근거가 있으면 통과", verify.parse(verify.rebuild("", dict(checks=full, verdict="통과")))["ok"] is True)
check("조건의 순서와 공백 차이는 허용", verify.parse(verify.rebuild("", dict(checks=[dict(full[1], criterion="다시  열어도 남는다"), full[0]], verdict="통과")), required)["ok"] is True)
bad = verify.parse(verify.rebuild("", dict(checks=[dict(full[0], result="안 됨")], verdict="통과")), required)
check("실패와 누락이 함께면 실패가 우선", verify.settle(bad)["ok"] is False and bad["checks"][-1]["result"] == "확인 못 함")
text, summary = verify.finalize(verify.rebuild("", dict(checks=full[:1], verdict="통과", summary="모두 통과")), required)
check("검토 일 저장 글과 요약도 누락을 표시", "판정: 확인 못 함" in text and "모두 통과" not in summary and required[1] in text, text)
check("일반 프로젝트 판정도 필수 조건을 대조", worker.Worker._verdict(verify.rebuild("", dict(checks=full[:1], verdict="통과")), required)[0] is None)
check("근거 없는 실패를 사후 통과로 올리지 않음", verify.settle(dict(ok=False, checks=[dict(full[0], how="")], notes="지적"))["ok"] is False)

# ───────────────────────── 4. 샌드박스
print("4. 검토 AI 의 샌드박스")
sb = verify.sandbox(7, {"title": "아이폰 앱 서랍 고치기", "need": "code"}, T + "/Work", "drafts", "_정리대기", PLOP, D)
roots = sb["roots"]
check("쓸 수 있는 곳: 자기 상자·화면 사진 자리(원본·사본은 아님)", roots[0].endswith("verify/box-7") and roots[1].endswith("플롭-7-검토")
      and not any(r == os.path.realpath(PLOP) or r.startswith(os.path.realpath(PLOP) + "/") for r in roots), roots)
dn = sb["settings"]["permissions"]["deny"]
check("Edit·Write 는 모든 곳에서 막는다", "Edit" in dn and "Write" in dn and "NotebookEdit" in dn, dn)
check("샌드박스 켬 + 가짜 서버 화면 비교는 밖에서", sb["settings"]["sandbox"]["enabled"] and any("vischeck" in x for x in sb["settings"]["sandbox"]["excludedCommands"]))
check("앱 일은 빌드 중간 파일 자리", any(r.endswith("Library/Developer") for r in roots))
sysm = verify.system(open(os.path.join(PLOP, "prompts", "verify.md"), encoding="utf-8").read(), sb["cwd"], sb["shots"])
check("지시문: 직접 돌려 보기·누르지 않기·고치지 않기", "기본은 의심" in sysm and "누르거나 끌거나" in sysm and "고치는 도구(Edit·Write)는 쓰지 못한다" in sysm and "{box}" not in sysm)

# ───────────────────────── 5. 엔진 명령
print("5. Claude 명령")
eng = claude_code.ClaudeCode("claude", {})
req = ebase.Req("review", "검토해", system="S", model="sonnet", cwd=sb["cwd"], tools="full", timeout=60, job_id=7,
                plop_url="http://127.0.0.1:1", data_dir=D, here=PLOP, effort="high")
req.job = {"title": "앱 고치기", "need": "code"}
req.sbx, req.verify, req.nolive = sb, True, True
run = eng.start(req)
cmd = run.cmd
js = cmd[cmd.index("--json-schema") + 1] if "--json-schema" in cmd else ""
check("검토 틀(checks 칸)을 받는다", "\"checks\"" in js and "확인 못 함" in js, cmd)
dis = cmd[cmd.index("--disallowedTools") + 1]
check("고치는 도구는 없이", "Edit" in dis and "Write" in dis, dis)
st_json = json.loads(cmd[len(cmd) - 1 - cmd[::-1].index("--settings") + 1])
check("샌드박스 설정이 실린다", st_json.get("sandbox", {}).get("enabled") and "Edit" in st_json["permissions"]["deny"], st_json)
check("일의 실행 자리(run/live)를 쓰지 않는다", not run._detach_ok())
check("결과 틀 이름은 verify", req._schema == "verify")
stt = {"result": None, "text": "", "plain": []}
for m in [{"type": "assistant", "message": {"content": [{"type": "text", "text": "[검토]\n돌려 봤어요."}]}},
          {"type": "result", "subtype": "success", "is_error": False, "result": "{}", "usage": {}, "structured_output": so}]:
    list(eng.parse(m, stt, req) or ())
check("결과 줄 → 확인·판정 줄", "확인: 안 됨 | 단추가 보인다" in stt["result"]["text"] and "판정: 고칠 것 있음" in stt["result"]["text"], stt["result"])
req2 = ebase.Req("work", "해", system="S", model="opus", cwd=T, tools="full", timeout=60, job_id=8, plop_url="http://127.0.0.1:1", data_dir=D, here=PLOP)
run2 = eng.start(req2)
check("보통 일 명령은 그대로(Edit 막지 않음, 일 틀)", "Edit" not in run2.cmd[run2.cmd.index("--disallowedTools") + 1] and req2._schema == "work")

# ───────────────────────── 6. worker 흐름
print("6. worker: 끝난 코드 일 → 직접 돌려 봄 → 고치게 → 다시 돌려 봄")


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
    type = ""

    def __init__(self, name, label, script, typ=""):
        self.name, self.label, self.script, self.calls, self.type = name, label, list(script), [], typ
        self.conf = {}

    def available(self):
        return True

    def models(self):
        return ["opus", "sonnet"]

    def where(self):
        return None

    def start(self, req):
        self.calls.append({"prompt": req.prompt, "resume": req.resume, "model": req.model, "tools": req.tools, "system": req.system,
                           "verify": getattr(req, "verify", False), "sbx": getattr(req, "sbx", None), "cwd": req.cwd, "nolive": getattr(req, "nolive", False)})
        text = self.script.pop(0)
        evs = [{"t": "session", "id": "%s-s%d" % (self.name, len(self.calls))}] if not getattr(req, "verify", False) else []
        res = {"t": "result", "ok": True, "text": text, "fail": None, "stderr": "", "usage": {"duration_ms": 10, "cost": 0, "turns": 1}}
        return FRun(evs + [res])


st = store.Store(D + "/plop.db")
w = worker.Worker(st, "http://127.0.0.1:1")
w._limit_plan = lambda jid, j, c, p: (c, p)
w._cool = lambda eng, blob="": time.time() + 3600
w._model_limit = lambda *a, **k: None

peer = FEng("peer", "다른 AI", ['{"item":{"title":"검토","checks":["계획 검토 기준"]},"changes":"기준을 다듬었어요"}'])
old_large = w._large
w._large = lambda *a, **k: ([(peer, "sonnet")], "")
plan_after, _seen = w._plan_council({"title": "보고서 쓰기", "body": "보고서 작성", "checks": ["초안 기준"],
                                     "size": "heavy", "need": "write", "level": "normal", "uses": [], "missions": []},
                                    "보고서를 써 줘", FEng("planner", "계획 AI", []), "작업실")
w._large = old_large
check("두 번째 계획 AI 가 기존 기준을 보고 확정 기준을 돌려준다",
      "초안 기준" in peer.calls[0]["prompt"] and plan_after["checks"] == ["계획 검토 기준"],
      [peer.calls[0]["prompt"], plan_after])


def run_job(jid, cands, verifier):
    w._choose_job = lambda j, free=False: (cands, cands, None)
    w._verifier = lambda j: verifier
    with w.lock:
        w.active[jid] = {"live": True}
    try:
        w._run(jid)
    finally:
        with w.lock:
            w.active.pop(jid, None)
    return st.job(jid)


WORK1 = "[단계 1]\n고쳤어요.\n요약: 보내기 단추를 작성칸 안으로 옮겼어요\n바뀐 것: 단추가 밖 → 안\n근거: 시험 통과\n파일: 없음"
WORK2 = "[단계 1]\n다시 고쳤어요.\n요약: 단추가 잘리던 것을 고쳤어요\n바뀐 것: 잘림 → 안 잘림\n근거: 찍어 봄\n파일: 없음"
V_BAD = "[단계 1]\n돌려 봤어요.\n확인: 통과 | 시험 통과 | tests 12개 통과\n확인: 안 됨 | 단추가 보인다 | 찍어 보니 잘림\n판정: 고칠 것 있음\n고칠 것:\n1. RootView 의 단추 폭이 작성칸보다 넓어요. 폭을 줄이면 돼요.\n요약: 단추가 잘려요\n파일: 없음"
V_OK = "[단계 1]\n다시 돌려 봤어요.\n확인: 통과 | 시험 통과 | tests 12개 통과\n확인: 통과 | 단추가 보인다 | 찍어 보니 안 잘림\n판정: 통과\n요약: 모두 통과해요\n파일: 없음"

jid = st.add_job(None, "보내기 단추 작성칸 안으로 옮겨줘", "보내기 단추 옮기기", "작업실", [{"t": "고치기", "s": "w"}, {"t": "확인", "s": "w"}], status="queued", need="code", lvl="normal")
verify.save_plan(D, jid, {"need": "code", "checks": ["시험 통과", "단추가 보인다"]})
A = FEng("fa", "Gemini", [WORK1, WORK2])
V = FEng("claude", "Claude", [V_BAD, V_OK], typ="claude_code")
V.isolated_verify = True
jj = run_job(jid, [(A, "neon")], (V, "sonnet"))
check("일은 끝남", jj["status"] == "done", jj)
check("일 AI 는 통과 기준을 받았다", "[통과 기준]" in A.calls[0]["prompt"] and "2. 단추가 보인다" in A.calls[0]["prompt"], A.calls[0]["prompt"][-800:])
check("검토 AI: 고치는 도구 없이, 샌드박스, 자기 상자, 일 실행 자리 안 씀", V.calls[0]["tools"] == "full" and V.calls[0]["verify"] and V.calls[0]["sbx"]
      and V.calls[0]["cwd"].endswith("box-%d" % jid) and V.calls[0]["nolive"], V.calls[0])
check("검토 AI 는 원문·시작 전 기준·일 AI 결과를 받는다", "보내기 단추 작성칸 안으로 옮겨줘" in V.calls[0]["prompt"] and "1. 시험 통과" in V.calls[0]["prompt"] and "단추가 밖 → 안" in V.calls[0]["prompt"], V.calls[0]["prompt"])
check("안 되는 것 → 같은 대화로 고치게 했다", len(A.calls) == 2 and A.calls[1]["resume"] == "fa-s1" and "RootView 의 단추 폭" in A.calls[1]["prompt"], A.calls[-1])
check("고친 뒤 다시 돌려 봤다", len(V.calls) == 2 and "단추가 잘리던 것을 고쳤어요" in V.calls[1]["prompt"])
check("요약은 고친 결과 + ' · 직접 돌려 본 검토 반영함'", jj["summary"].startswith("단추가 잘리던 것을 고쳤어요") and jj["summary"].endswith("직접 돌려 본 검토 반영함"), jj["summary"])
check("결과 글에 검토 확인 줄", "검토 확인: 통과 · 단추가 보인다" in (jj["result_text"] or ""), jj["result_text"])
rec = verify.load(D, jid)
check("data/verify 에 두 번의 판정이 남는다", len(rec.get("rounds") or []) == 2 and rec["last"]["ok"] is True and rec["last"]["fixed"] == 1, rec)

for label, review_text in [
    ("필수 조건 누락", V_OK.replace("확인: 통과 | 단추가 보인다 | 찍어 보니 안 잘림\n", "")),
    ("빈 확인 근거", V_OK.replace("찍어 보니 안 잘림", "")),
    ("미확인 항목", V_OK.replace("통과 | 단추가 보인다 | 찍어 보니 안 잘림", "확인 못 함 | 단추가 보인다 | 기기 없음")),
]:
    missing_id = st.add_job(None, "저장 단추 고쳐줘", "저장 단추 고치기", "작업실", [{"t": "고치기", "s": "w"}], status="queued", need="code", lvl="normal")
    verify.save_plan(D, missing_id, {"checks": ["시험 통과", "단추가 보인다"]})
    author = FEng("fa", "작업 AI", [WORK1])
    reviewer = FEng("claude", "검토 AI", [review_text], typ="claude_code")
    done = run_job(missing_id, [(author, "neon")], (reviewer, "sonnet"))
    record = verify.load(D, missing_id)
    check(label + " · 저장된 판정과 요약에 통과 없음", record["last"]["ok"] is None and "검토 통과" not in done["summary"], record)
    check(label + " · 결과에 미확인 표시와 자동 수정 없음", "검토 확인: 확인 못 함 · 단추가 보인다" in done["result_text"] and len(author.calls) == 1 and len(reviewer.calls) == 1, done["result_text"])

jid2 = st.add_job(None, "학급 안내문 써줘", "안내문 쓰기", "작업실", [{"t": "쓰기", "s": "w"}, {"t": "확인", "s": "w"}], status="queued", need="write")
A2 = FEng("fa", "Gemini", ["다 썼어요.\n요약: 안내문을 썼어요\n바뀐 것: 없음 → 안내문\n파일: 없음"])
V2 = FEng("claude", "Claude", [], typ="claude_code")
jj2 = run_job(jid2, [(A2, "neon")], (V2, "sonnet"))
check("글 일은 직접 돌려 보지 않는다", jj2["status"] == "done" and not V2.calls and "검토" not in (jj2["summary"] or ""), jj2)

jid3 = st.add_job(None, "로그 줄이는 스크립트 고쳐줘", "스크립트 고치기", "작업실", [{"t": "고치기", "s": "w"}, {"t": "확인", "s": "w"}], status="queued", need="code", lvl="normal")
A3 = FEng("fa", "Gemini", [WORK1])
V3 = FEng("claude", "Claude", [V_OK], typ="claude_code")
jj3 = run_job(jid3, [(A3, "neon")], (V3, "sonnet"))
check("옛 일에 사후 기준을 새로 만들지 않고 통과면 한 번만", "결과를 본 뒤 새 요구를 통과 조건으로 만들지 말고" in V3.calls[0]["prompt"] and len(A3.calls) == 1
      and jj3["summary"].endswith("직접 돌려 본 검토 통과"), [V3.calls[0]["prompt"][:600], jj3["summary"]])

jid4 = st.add_job(None, "버그 고쳐줘", "버그 고치기", "작업실", [{"t": "고치기", "s": "w"}, {"t": "확인", "s": "w"}], status="queued", need="code", lvl="normal")
A4 = FEng("fa", "Gemini", [WORK1])
jj4 = run_job(jid4, [(A4, "neon")], (None, None))
check("돌려 볼 Claude 가 없으면 건너뛰고 일은 끝남", jj4["status"] == "done" and "직접 돌려 본" not in jj4["summary"] and verify.load(D, jid4)["last"].get("skipped"), [jj4, verify.load(D, jid4)])

# ───────────────────────── 7. 큰 일의 검토
print("7. 큰 일의 '다른 AI 의 검토'")
pid = st.add_job(None, "앱 고쳐줘", "앱 고치기", "작업실", [{"t": "x", "s": "w"}], status="running", need="code")
st.update_job(pid, quiet=True, kind="project")
mid = st.add_job(None, "앱 고쳐줘", "앱 고치기", "작업실", [{"t": "x", "s": "w"}], kind="mission", parent=pid, need="code")
st.update_job(mid, quiet=True, status="done", result_text=WORK1, summary="옮겼어요", engine="fa")
rid = st.add_job(None, "앱 고쳐줘", "다른 AI 의 검토", "작업실", [{"t": "x", "s": "w"}], kind="review", parent=pid, after=[mid])
rj = st.job(rid)
check("Claude 가 검토를 맡으면 직접 돌려 보는 검토", verify.project_mode(rj, st, D, V, {}))
check("다른 AI 가 맡으면 예전처럼 읽기만", not verify.project_mode(rj, st, D, A, {}))
sbp, sysp, prp = w._verify_setup(rj, project=True)
check("큰 일 검토 말: 원문과 마지막 미션 결과", "앱 고쳐줘" in prp and "단추가 밖 → 안" in prp and sbp["cwd"].endswith("box-%d" % rid), prp[:500])
verify.save_plan(D, pid, {"need": "write", "checks": ["결과에 세 항목이 각각 근거와 상태를 갖는다"]})
review_prompt = w._review_prompt(rj)
check("일반 독립 검토에도 시작 전 기준과 보정 원칙이 전달된다",
      "시작 전 통과 기준" in review_prompt and "결과에 세 항목" in review_prompt and "사소하다" in review_prompt,
      review_prompt)
mid2 = st.add_job(None, "앱 고쳐줘", "모아 정리하기", "작업실", [{"t": "x", "s": "w"}], kind="mission", parent=pid, need="code")
check("미션이면 마지막 미션만 직접 돌려 본다", not verify.wants(st.job(mid), C, st, D, {})[0] and verify.wants(st.job(mid2), C, st, D, {})[0])

# ───────────────────────── 8. 가벼운 모델이 한 일은 Opus 가 마지막에 확인 (last-1217)
print("8. 가벼운 모델이 한 일")
check("가벼운 모델: 쉬운 코드 일·기준 없어도 돌린다", verify.wants({"need": "code", "lvl": "easy"}, C, None, D, {}, light=True)[0])
check("가벼운 모델: 바뀐 것 없다고 해도 코드 일이면 돌린다", verify.wants({"need": "code"}, N, None, D, {}, light=True)[0])
check("가벼운 모델: 가벼운 부탁도 바꿨으면 돌린다", verify.wants({"need": "write", "kind": "quick"}, C, None, D, {}, light=True)[0])
check("가벼운 모델: 바꾼 것 없는 글 답은 안 돌린다", not verify.wants({"need": "write", "kind": "quick"}, N, None, D, {}, light=True)[0])
check("가벼운 모델: 바꾼 것 없이 못 했다고 적었으면 안 돌린다", not verify.wants({"need": "code"}, N + "\n못 한 것: 권한이 막혀 못 고쳤어요", None, D, {}, light=True)[0])
check("가벼운 모델: 설정 off 면 안 돌린다", not verify.wants({"need": "code"}, C, None, D, {"off": True}, light=True)[0])
check("확인 모델은 Opus (Fable 로 정해 뒀으면 그대로)", verify.strong("sonnet") == "opus" and verify.strong("") == "opus" and verify.strong("fable") == "fable")
import engines  # noqa: E402
ce = engines.get("claude")
if ce:
    check("Haiku 는 가벼운 모델, Sonnet·Opus 는 아님", w._light_run(ce, "haiku").startswith("Haiku") and w._light_run(ce, "claude-haiku-5-5").startswith("Haiku")
          and not w._light_run(ce, "sonnet") and not w._light_run(ce, "opus"))
old_light = w._light_run
w._light_run = lambda e, m: "Haiku" if m == "haiku" else ""
jid5 = st.add_job(None, "제목 글씨 크기 줄여줘", "제목 글씨 줄이기", "작업실", [{"t": "고치기", "s": "w"}, {"t": "확인", "s": "w"}], status="queued", need="code", lvl="easy")
A5 = FEng("fa", "Claude", [WORK1])
V5 = FEng("claude", "Claude", [V_OK], typ="claude_code")
jj5 = run_job(jid5, [(A5, "haiku")], (V5, "sonnet"))
check("Haiku 가 한 쉬운 일 → Opus 가 마지막에 직접 확인", len(V5.calls) == 1 and V5.calls[0]["model"] == "opus" and "[마지막 확인]" in V5.calls[0]["prompt"]
      and "Haiku" in V5.calls[0]["prompt"] and jj5["summary"].endswith("직접 돌려 본 검토 통과"), [V5.calls, jj5["summary"]])
check("결과 글에 Opus 가 확인했다고 남는다", "검토: Claude Opus 직접 돌려 봄 · 통과" in (jj5["result_text"] or ""), jj5["result_text"])
jid6 = st.add_job(None, "제목 글씨 크기 줄여줘", "제목 글씨 줄이기", "작업실", [{"t": "고치기", "s": "w"}, {"t": "확인", "s": "w"}], status="queued", need="code", lvl="easy")
A6 = FEng("fa", "Claude", [WORK1])
V6 = FEng("claude", "Claude", [], typ="claude_code")
jj6 = run_job(jid6, [(A6, "sonnet")], (V6, "sonnet"))
check("Sonnet 이 한 쉬운 일은 예전처럼 건너뛴다", jj6["status"] == "done" and not V6.calls, jj6)
w._light_run = old_light

print("\n%d개 모두 통과" % ok_n)
