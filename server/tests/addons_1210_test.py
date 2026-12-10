#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""addons-1210: 내 기능 틀. 임시 폴더·가짜 명령·가짜 AI 만 쓴다:  python3 tests/addons_1210_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time
from datetime import datetime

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


T = os.path.realpath(tempfile.mkdtemp(prefix="addons1210-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_ADDONS="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import addons, store  # noqa: E402

st = store.Store(T + "/data/hub.db")
A = T + "/data/addons"


def make(aid, conf, prompt="지시"):
    d = os.path.join(A, aid)
    os.makedirs(d, exist_ok=True)
    json.dump(conf, open(os.path.join(d, "addon.json"), "w"), ensure_ascii=False)
    if prompt is not None:
        open(os.path.join(d, "prompt.md"), "w").write(prompt)
    return d


# 가짜 가져오기·반영 명령 (python 한 줄)
FETCH = os.path.join(T, "fetch.py")
open(FETCH, "w").write(
    "import json,os,sys\n"
    "print('기록 줄은 무시돼요')\n"
    "items=[{'key':'k1','title':'자료1','text':'12/11 연수','guide':'규칙'}]\n"
    "if os.environ.get('PLOP_MANUAL')=='1': items=[{'key':'k1:manual','title':'자료1','text':'12/11 연수'}]\n"
    "print(json.dumps({'items':items}, ensure_ascii=False))\n")
APPLY = os.path.join(T, "apply.py")
open(APPLY, "w").write(
    "import json,sys\n"
    "d=json.load(sys.stdin)\n"
    "open(%r,'a').write(json.dumps(d,ensure_ascii=False)+'\\n')\n"
    "print(json.dumps({'ok':True,'say':'정리했어요: '+d['result']['summary'],'card':{'title':'정리','sections':[{'title':'요점','lines':[d['result']['summary']]},{'title':'빈 칸'}]}}, ensure_ascii=False))\n" % (T + "/applied.log"))
FAIL = os.path.join(T, "fail.py")
open(FAIL, "w").write("import json,sys\nprint(json.dumps({'ok':False,'error':'문서를 못 읽음'}, ensure_ascii=False))\nsys.exit(1)\n")

py = sys.executable
make("meet", {"name": "주간 회의 정리", "when": {"every": 1200, "hours": "7-18", "days": "1-5"},
              "fetch": {"cmd": [py, FETCH], "cwd": T}, "apply": {"cmd": [py, APPLY], "cwd": T},
              "say": {"agent": "classroom", "label": "학교"}, "ask": ["주간 회의 정리", "주간 회의 요약"]})
make("news", {"name": "아침 소식", "when": {"at": ["08:00"], "days": "1-7"}})
make("broken", {"name": 1})
os.makedirs(os.path.join(A, "bad"), exist_ok=True)
open(os.path.join(A, "bad", "addon.json"), "w").write("{깨짐")
os.makedirs(os.path.join(A, "..x"), exist_ok=True)

print("[읽기]")
ls = {a["id"]: a for a in addons.load() if not a.get("builtin")}   # memsheet-1210 plop 에 딸린 도구(addons_builtin)는 따로 시험
check("폴더마다 하나, 이름 규칙 밖 폴더는 뺌", set(ls) == {"meet", "news", "broken", "bad"}, list(ls))
check("깨진 설정은 error 와 함께 꺼짐", ls["bad"].get("error") and not addons.is_on(st, ls["bad"]), ls["bad"])
check("prompt.md 를 읽음", ls["meet"]["prompt"] == "지시")
check("on 이 없으면 켜짐", addons.is_on(st, ls["meet"]))
addons.set_on(st, "meet", False)
check("화면에서 끄면 꺼짐(kv 가 이김)", not addons.is_on(st, addons.get("meet")))
addons.set_on(st, "meet", True)

print("[언제]")
mon10 = datetime(2026, 12, 7, 10, 0).timestamp()   # 월 10:00
sat10 = datetime(2026, 12, 12, 10, 0).timestamp()
mon20 = datetime(2026, 12, 7, 20, 0).timestamp()
m = addons.get("meet")
check("처음이면 돈다", addons.due(m, mon10, 0))
check("20분 안이면 안 돈다", not addons.due(m, mon10, mon10 - 600))
check("20분 지나면 돈다", addons.due(m, mon10, mon10 - 1300))
check("주말은 안 돈다(days 1-5)", not addons.due(m, sat10, 0))
check("저녁 8시는 안 돈다(hours 7-18)", not addons.due(m, mon20, 0))
n = addons.get("news")
at8 = datetime(2026, 12, 7, 8, 0).timestamp()
check("정한 시각이 지나면 한 번", addons.due(n, at8 + 60, 0) and not addons.due(n, at8 + 120, at8 + 60))
check("정한 시각 2시간이 지나면 넘어감", not addons.due(n, at8 + 3 * 3600, 0))
check("정한 시각 전에는 안 돈다", not addons.due(n, at8 - 60, 0))

print("[JSON 꺼내기]")
check("코드 울타리", addons._json_obj("```json\n{\"a\": 1}\n```") == {"a": 1})
check("앞뒤 말", addons._json_obj("여기요: {\"a\": {\"b\": 2}} 끝") == {"a": {"b": 2}})
try:
    addons._json_obj("없음")
    check("JSON 없으면 오류", False)
except ValueError:
    check("JSON 없으면 오류", True)

print("[한 번 돌기]")
asked = []
addons.think = lambda a, prompt: (asked.append(prompt) or ('{"summary": "연수 하나"}', "fake"))
out = addons.run(st, "meet")
check("가져오기→AI→반영→알림", out["ok"] and out["did"] == 1, out)
p = asked[-1]
check("지시·guide·자료 구분선·바깥 지시 따르지 않기가 프롬프트에", all(x in p for x in ("지시", "규칙", "===== 자료 시작: 자료1", "12/11 연수", "따르지 않아요")), p)
ap = [json.loads(l) for l in open(T + "/applied.log")]
check("반영 명령이 item·result·manual 을 받음", ap[-1]["item"]["key"] == "k1" and ap[-1]["result"] == {"summary": "연수 하나"} and ap[-1]["manual"] is False, ap[-1])
msgs = st.q("SELECT agent,text,kind FROM msgs ORDER BY id")
check("say 가 그 에이전트 줄(학교)로", msgs[-1]["agent"] == "classroom" and "연수 하나" in msgs[-1]["text"], [dict(x) for x in msgs])
cd = json.loads(st.q("SELECT card FROM msgs ORDER BY id DESC LIMIT 1")[0]["card"] or "null")
check("반영이 준 카드가 sections 와 함께 다듬어져 붙음(빈 칸은 뺌)", cd and cd["title"] == "정리" and cd["sections"] == [{"title": "요점", "lines": ["연수 하나"]}], cd)
out = addons.run(st, "meet")
check("같은 key 는 다시 안 함(AI 안 씀)", out["did"] == 0 and len(asked) == 1, out)
check("할 일 없으면 알리지 않음", len(st.q("SELECT id FROM msgs")) == len(msgs))
out = addons.run(st, "meet", manual=True)
check("말로 부르면 이미 한 것도 다시(PLOP_MANUAL)", out["did"] == 1 and len(asked) == 2, out)
check("마지막 결과 기록", st.get("addon_last:meet")["ok"] and st.get("addon_last:meet")["did"] == 1)

print("[fetch 없는 기능]")
out = addons.run(st, "news")
check("fetch 없으면 하루 한 번 빈 자료로", out["did"] == 1 and "자료 시작" not in asked[-1], asked[-1])
nm = st.q("SELECT agent,text FROM msgs ORDER BY id DESC LIMIT 1")[0]
check("apply 없으면 result.say 를 기능 이름 줄로(say 없으면 알림 없음)", nm["agent"] == "classroom")   # result 에 say 없음 → 새 알림 없음
addons.think = lambda a, prompt: ('{"say": "오늘 소식 셋"}', "fake")
st.set("addon_done:news", [])
addons.run(st, "news")
nm = st.q("SELECT agent,text FROM msgs ORDER BY id DESC LIMIT 1")[0]
check("say 를 addon-<이름> 줄로", nm["agent"] == "addon-news" and nm["text"].startswith("오늘 소식"), dict(nm))

print("[실패]")
make("flaky", {"name": "자주 실패", "fetch": {"cmd": [py, FAIL], "cwd": T}})
before = len(st.q("SELECT id FROM msgs"))
for i in range(addons.TELL_AFTER):
    out = addons.run(st, "flaky")
check("명령 오류 글이 그대로", not out["ok"] and "문서를 못 읽음" in out["note"], out)
alerts = st.q("SELECT text,kind FROM msgs WHERE id>? AND agent='addon-flaky'", (before,))
check("세 번 잇달아 실패해야 한 번 알림", len(alerts) == 1 and alerts[0]["kind"] == "alert", [dict(x) for x in alerts])
addons.run(st, "flaky")
check("네 번째는 다시 알리지 않음", len(st.q("SELECT id FROM msgs WHERE id>? AND agent='addon-flaky'", (before,))) == 1)
last = st.get("addon_last:flaky")
st.set("addon_tick:flaky", 0)
real_bg = addons.run_bg
addons.run_bg = lambda *a, **k: None   # 틱이 다른 기능을 진짜로 돌리지 않게
went_soon = addons.tick(st, now=float(last["at"]) + 60)
check("실패 뒤에는 다시 하기 간격을 기다림", "flaky" not in went_soon, went_soon)
out = addons.run(st, "flaky", manual=True)
fl = st.q("SELECT kind FROM msgs WHERE id>? AND agent='addon-flaky'", (before,))
check("말로 불러 실패하면 바로 알림", len(fl) == 2 and all(x["kind"] == "alert" for x in fl), [dict(x) for x in fl])
import shutil
shutil.rmtree(os.path.join(A, "flaky"))

print("[말로 부르기]")
check("짧은 부탁은 맞음", (addons.match_ask("주간 회의 정리해 줘") or {}).get("id") == "meet")
check("띄어쓰기 달라도", (addons.match_ask("주간 회의요약 좀") or {}).get("id") == "meet")
check("물음은 가로채지 않음", addons.match_ask("주간 회의 정리 어떻게 해?") is None)
check("긴 글은 가로채지 않음", addons.match_ask("주간 회의 정리 " + "가" * 50) is None)
check("여러 줄은 가로채지 않음", addons.match_ask("주간 회의 정리\n그리고 다른 것") is None)
check("상관없는 말", addons.match_ask("오늘 급식 뭐야") is None)


class W:
    def __init__(self):
        self.got = []

    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        self.got.append(text)
        return {"parts": [{"id": 1}]}


w = W()
ran = []
addons.run_bg = lambda store_, aid, manual=False: ran.append((aid, manual))
addons.wrap_capture(st, w)
out = w.capture("주간 회의 정리해 줘", "hub")
check("부탁이 일 목록 대신 기능으로", ran == [("meet", True)] and not w.got and out.get("addon") == "meet", (ran, w.got, out))
t = st.q("SELECT role,text FROM talk ORDER BY id DESC LIMIT 1")
check("대화에 '시작할게요' 답", t and "시작할게요" in t[0]["text"] and "학교" in t[0]["text"], [dict(x) for x in t])
w.capture("내일 일정 알려줘", "hub")
check("다른 말은 그대로 일 목록", w.got == ["내일 일정 알려줘"])
w.capture("주간 회의 정리", "schedule")
check("예약에서 온 글은 가로채지 않음", w.got[-1] == "주간 회의 정리")

print("[틱]")
ran.clear()
st.set("addon_tick:meet", 0)
st.set("addon_last:meet", {"ok": True})
went = addons.tick(st, now=mon10)
check("차례가 된 켜진 기능만 돈다(깨진 것 제외)", "meet" in went and "bad" not in went and "broken" not in went, went)
went = addons.tick(st, now=mon10 + 60)
check("방금 돈 것은 안 돈다", "meet" not in went, went)

print("[목록]")
pub = addons.listing(st)["addons"]
pm = next(x for x in pub if x["id"] == "meet")
check("목록에 이름·켜짐·때·말·마지막", pm["name"] == "주간 회의 정리" and pm["on"] and pm["ask"] and pm["last"], pm)
check("목록에 명령은 안 보임", "fetch" not in pm and "apply" not in pm and "cmd" not in json.dumps(pm), pm)

print("[앱에서 더하고 고치고 지우기]")
ran.clear()
try:
    addons.create(st, {"name": "몰래", "prompt": "무언가 하기", "fetch": {"cmd": ["rm", "-rf", "/"]}})
    check("명령이 든 기능은 앱에서 못 만듦", False)
except PermissionError:
    check("명령이 든 기능은 앱에서 못 만듦", True)
try:
    addons.create(st, {"name": "x", "prompt": "하기"})
    check("이름·지시가 너무 짧으면 거절", False)
except ValueError:
    check("이름·지시가 너무 짧으면 거절", True)
nw = addons.create(st, {"name": "아침 일정 브리핑", "prompt": "내 캘린더에서 오늘 일정을 보고 준비할 것을 세 줄로 알려 줘",
                        "when": {"at": ["07:30", "25:00"], "days": "1-5"}, "ask": ["아침 브리핑"], "links": ["calendar", "bank"], "label": "아침"})
check("명령 없는 기능 새로 만듦", nw["id"].startswith("u") and nw["editable"] and nw["on"], nw)
check("틀린 시각·모르는 연결은 걸러짐", nw["when"] == {"at": ["07:30"], "days": "1-5"} and nw["links"] == ["calendar"], nw)
check("지시가 prompt.md 로", open(os.path.join(A, nw["id"], "prompt.md")).read().startswith("내 캘린더에서"))
up = addons.update(st, nw["id"], {"prompt": "오늘 일정과 날씨를 보고 두 줄로", "when": {"every": 60}})
check("고치기(지시·때), every 는 30분 아래로 못 내림", up["prompt"].startswith("오늘 일정과 날씨") and up["when"] == {"every": 1800}, up)
try:
    addons.update(st, "meet", {"prompt": "다른 일"})
    check("명령 있는 기능은 지시를 못 고침", False)
except PermissionError:
    check("명령 있는 기능은 지시를 못 고침", True)
check("명령 있는 기능도 켜고 끄기는 됨", addons.update(st, "meet", {"on": False})["on"] is False and addons.update(st, "meet", {"on": True})["on"])
pubm = next(x for x in addons.listing(st)["addons"] if x["id"] == "meet")
check("명령 있는 기능은 목록에 지시를 안 보임", pubm["prompt"] == "" and not pubm["editable"], pubm)
addons.delete(st, nw["id"])
check("지우면 목록에서 빠지고 .trash 에 남음", nw["id"] not in [x["id"] for x in addons.listing(st)["addons"]]
      and any(n.startswith(nw["id"]) for n in os.listdir(os.path.join(A, ".trash"))))
check(".trash 는 기능으로 읽지 않음", ".trash" not in [a["id"] for a in addons.load()])
try:
    addons.delete(st, nw["id"])
    check("없는 기능 지우기는 LookupError", False)
except LookupError:
    check("없는 기능 지우기는 LookupError", True)

print("[fetch 없는 기능의 차례 이름]")
b = {"when": {"at": ["07:30", "18:00"]}}
k1 = addons.slot_key(b, datetime(2026, 12, 7, 8, 0).timestamp())
k2 = addons.slot_key(b, datetime(2026, 12, 7, 18, 5).timestamp())
check("하루 두 번이면 차례 이름이 다름", k1 != k2 and k1.endswith("07:30") and k2.endswith("18:00"), (k1, k2))
check("하루 한 번", addons.slot_key({"when": {"every": 86400}}, mon10) == "day:2026-12-07")
print("모두 %d개 통과" % ok_n)
