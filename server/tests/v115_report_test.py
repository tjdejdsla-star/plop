#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""1.15 끝난 일 보고 문지기 시험: 한국어만, 세 문장 안, 전과 후, 내 할 일 거르기, 가벼운 모델로 한 번만 고쳐 쓰기.
python3 tests/v115_report_test.py   (실제 Claude 는 부르지 않는다. 플롭은 임시 자리·다른 포트로 띄운다)"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
import outgate as g

ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


print("1. 규칙 (모델 없이)")
EN156 = ("[검토]\nI worked out how to auto-approve everything, but I couldn't apply it. Before editing, the command that makes backup copies "
         "raised a confirmation card. Nobody answered it for 30 minutes, so it was turned down automatically.\n\n"
         "- **Inside Flop:** the \"전부 허용\" (allow all) mode is already on.\n\n"
         "요약: 지금 허락 설정을 다 살펴보고 '모두 맡기기' 스위치 방법을 정해 결과 파일에 적었어요.\n파일: _AI작업실/drafts/플롭-156.md\n"
         "못 한 것: 사본 만들기 카드에 30분 답이 없어 고치지 못함")
r = g.gate(EN156, "모든 허용 자동 승인 설정하기", lv="pro")
check("영어로 끝맺은 마지막 말을 알아본다 (#156)", "lang:said" in r["gate"]["issues"])
check("요약은 한국어라 걸리지 않는다", "lang:head" not in r["gate"]["issues"])
check("Flop 은 plop 으로 고친다", "Flop" not in r.get("said", "") and "plop" in r.get("said", "") and "이름" in r["gate"]["fixed"])   # voice-1203
check("바뀐 것 줄이 없으면 걸린다", "nochange:changes" in r["gate"]["issues"])
check("모델이 없으면 규칙으로만 마무리하고 남은 것을 적는다", r["gate"]["by"] == "rule" and r["gate"]["ok"] is False and "lang:said" in r["gate"]["left"])
check("못 한 것은 따로 남는다(12-18 요약에 이어 붙이지 않음)", r["missed"].startswith("사본 만들기") and "못 한 것" not in g.legacy_summary(r))

check("코드·경로·고유한 이름은 영어로 쳐 주지 않는다",
      not g.not_korean("`bypassPermissions` 를 쓰지 않고 ~/Work/.claude/settings.json 과 Claude Code·Gemini 설정을 고쳤어요", short=True))
check("짧은 영어 문장은 걸린다", g.not_korean("Updated the settings page for everyone", short=True))
long_head = "하나를 했어요. 둘을 했어요. 셋을 했어요. 넷도 했어요. 다섯도 했어요."
r = g.gate("요약: %s\n바뀐 것: 없음\n파일: 없음" % long_head, lv="pro")
check("네 문장 넘는 요약은 걸린다", "long:head" in r["gate"]["issues"])
check("규칙으로 자를 때는 문장 단위로 자른다", len(r["head"]) <= g.HEAD_MAX and r["head"].endswith("요."))
check("'바뀐 것: 없음' 은 바뀐 것 없는 일로 본다", "nochange:changes" not in r["gate"]["issues"] and r["changes"] == [])

ok = g.gate("[검토]\n다 했어요.\n요약: 설정 창을 고쳤어요.\n바뀐 것: 스위치 3개만 보임 → 7개 모두 보임\n바뀐 것: 저장 단추 없음 -> 저장 단추 생김\n"
            "근거: 브라우저로 열어 봄\n파일: x.md\n내가 할 일: 시험 돌려서 확인하기 | 돌려 보세요\n내가 할 일: 계정 로그인하기 | Apple 계정\n"
            "내가 할 일: 시안 하나 고르기 | 결과 파일", rewrite=lambda p: (_ for _ in ()).throw(AssertionError("부르면 안 됨")), lv="easy")
check("걸린 것이 없으면 모델을 부르지 않는다", ok["gate"]["by"] == "rule" and ok["gate"]["ok"] and not ok["gate"]["issues"])
check("전과 후를 꺼낸다 (→ 와 -> 모두)", ok["changes"] == [{"before": "스위치 3개만 보임", "after": "7개 모두 보임"}, {"before": "저장 단추 없음", "after": "저장 단추 생김"}])
check("근거는 열어 보기 몫으로 따로 둔다", ok["evidence"] == ["브라우저로 열어 봄"])
check("AI 가 할 수 있는 내 할 일은 뺀다", [m["title"] for m in ok["dropped"]] == ["시험 돌려서 확인하기"])
check("로그인·고르기는 남긴다", [m["title"] for m in ok["mine"]] == ["계정 로그인하기", "시안 하나 고르기"])

calls = []


def fake(p):
    calls.append(p)
    return json.dumps({"head": "모두 맡기기 방법을 정해 적었어요.", "changes": [{"before": "카드가 뜸", "after": "카드 없이 넘김"}],
                       "evidence": ["설정 파일 세 곳을 읽음"], "missed": "사본 카드에 답이 없어 고치지 못함", "said": "한국어로 옮긴 마지막 말"}, ensure_ascii=False)


r = g.gate(EN156, "모든 허용", rewrite=fake, lv="pro")
check("걸리면 딱 한 번만 고쳐 쓴다", len(calls) == 1 and r["gate"]["by"] == "model")
check("고쳐 쓸 때 영어 마지막 말을 함께 넘긴다", "[AI 가 마지막에 한 말]" in calls[0] and "said" in calls[0])
check("고쳐 쓴 보고가 들어간다", r["head"].startswith("모두 맡기기") and r["changes"][0]["after"] == "카드 없이 넘김" and r["said"] == "한국어로 옮긴 마지막 말")
check("고친 뒤에는 남은 것이 없다", r["gate"]["ok"] is True)
bad = g.gate(EN156, rewrite=lambda p: "JSON 아님", lv="pro")
check("고쳐 쓰기 답이 이상해도 일은 막지 않는다", bad["head"] and bad["gate"]["by"] == "rule" and "error" in bad["gate"])
mean = g.gate("요약: Done with the thing you asked for today\n파일: 없음", rewrite=lambda p: json.dumps({"head": "Still English words here now"}), lv="pro")
check("고쳐 써도 영어면 그대로 두되 남은 것을 적는다", mean["gate"]["ok"] is False and "lang:head" in mean["gate"]["left"])

print("1-2. 보고 수준 (초급자·중급자·고급자)")
TECH = ("요약: `server.py` 의 finish_job 함수를 고쳐 ~/Work/_AI작업실/projects/hub/data 에 저장되게 했어요.\n"
        "바뀐 것: 결과가 사라짐 → 결과가 남음\n근거: tests/smoke.py 65개 통과\n파일: 없음")
seen = []
easy = g.gate(TECH, rewrite=lambda p: seen.append(p) or json.dumps({"head": "결과가 사라지지 않고 남도록 고쳤어요.", "changes": [{"before": "결과가 사라짐", "after": "결과가 남음"}],
                                                                       "evidence": ["시험 65개를 돌려 모두 통과했어요"], "missed": ""}), lv="easy")
check("초급자: 파일 이름·위치·코드 낱말이 있으면 고쳐 쓴다", "plain:head" in easy["gate"]["issues"] and "plain:evidence" in easy["gate"]["issues"] and easy["gate"]["by"] == "model")
check("초급자: 고쳐 쓰기 지시에 쉬운 말 규칙이 들어간다", "처음 쓰는 사람" in seen[0])
check("초급자: 고친 보고는 쉬운 말", easy["head"] == "결과가 사라지지 않고 남도록 고쳤어요." and easy["gate"]["ok"] and easy["level"] == "easy")
rule_easy = g.gate(TECH, lv="easy")
check("초급자: 모델이 없으면 코드 표시와 위치를 걷어 낸다", "`" not in rule_easy["head"] and "_AI작업실" not in rule_easy["head"] and "~/" not in rule_easy["head"])
mid = g.gate(TECH, rewrite=lambda p: None, lv="mid")
check("중급자: 코드 표시·긴 위치는 걸리고 파일 이름만은 괜찮다", "plain:head" in mid["gate"]["issues"] and "plain:evidence" not in mid["gate"]["issues"])
pro = g.gate(TECH, rewrite=lambda p: (_ for _ in ()).throw(AssertionError("부르면 안 됨")), lv="pro")
check("고급자: 위치·코드는 그대로 둔다", "server.py" in pro["head"] and not [i for i in pro["gate"]["issues"] if i.startswith("plain")])
check("초급자도 Mac·Claude 같은 이름은 영어로 둔다", not g.techy("Mac 에서 Claude 와 Gemini 로 확인했어요", "easy"))
check("초급자는 '함수'·'저장소' 같은 낱말을 걸러 낸다", g.techy("저장소에 올렸어요", "easy") and g.techy("함수를 고쳤어요", "easy"))
check("수준 이름은 셋", [x["id"] for x in g.levels()] == ["easy", "mid", "pro"] and [x["label"] for x in g.levels()] == ["초급자", "중급자", "고급자"])
check("일하는 AI 지시문에 수준 한 줄", "처음 쓰는 사람" in g.prompt_rule("easy") and "그대로 써도" in g.prompt_rule("pro"))

print("2. 플롭에서 (가짜 Claude)")
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub115r-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_REPORT_GATE", None)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=40):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.25)
    return None


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def done(jid):
    return wait_for(lambda: job(jid)["status"] in ("done", "failed")) and job(jid)["status"] == "done"


def gate_models():
    try:
        return [l.strip() for l in open(tmp + "/Work/gate.log")]
    except OSError:
        return []


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    lv = call("/report/level")[1]
    check("보고 수준은 처음에 초급자", lv["report_level"] == "easy" and len(lv["report_levels"]) == 3 and call("/state")[1].get("report_level") == "easy")
    c, lv = call("/report/level", {"report_level": "pro"})
    check("수준을 바꿀 수 있다", c == 200 and lv["report_level"] == "pro" and call("/state")[1]["report_level"] == "pro")
    check("모르는 수준은 받지 않는다", call("/report/level", {"report_level": "god"})[0] == 400)
    call("/report/level", {"report_level": "easy"})
    j1 = call("/capture", {"text": "설정 화면 고쳐 줘 영어보고", "mode": "task"})[1]["parts"][0]["id"]
    check("영어로 끝맺은 일도 끝난다", done(j1))
    d = job(j1)
    rep = d.get("report") or {}
    check("일 자세히에 보고가 실린다", rep.get("head") and rep.get("checked", {}).get("by") == "model")
    print("    보고:", json.dumps(rep, ensure_ascii=False)[:300])
    check("요약이 한국어로 고쳐진다", rep["head"] == "한국어로 고친 요약이에요.")
    check("마지막 말도 한국어로 (열어 보기 몫)", rep.get("said") == "마지막 말을 한국어로 옮겼어요.")
    check("가벼운 모델(haiku)로 한 번만 고쳐 쓴다", gate_models() == ["haiku"])
    st = call("/state")[1]
    dn = next(x for x in st["done"] if x.get("id") == j1)
    check("끝난 일 목록 summary 도 고친 요약", dn["summary"].startswith("한국어로 고친 요약이에요."))
    check("끝남 카드 모양에는 마지막 말을 싣지 않는다", "said" not in dn["report"] and dn["report"]["head"] == rep["head"])
    more = " ".join(dn["report"].get("more") or [])
    check("AI 가 할 수 있는 것은 빠지고 로그인은 더 알아둘 것에 남는다", "직접 하실 것: 본인 계정으로 로그인하기" in more and "시험 돌려서 확인하기" not in more)
    check("뺀 것은 일 기록에 남긴다", any("직접 하실 것에서 뺐어요" in n["t"] for n in d["notes"]))
    runs = [r for r in d["runs"] if r["kind"] == "gate"]
    check("고쳐 쓰기도 사용량 기록에 남는다", len(runs) == 1 and runs[0]["model"] == "haiku")

    j2 = call("/capture", {"text": "설정 정리해 줘 보고시험", "mode": "task"})[1]["parts"][0]["id"]
    check("형식을 지킨 일도 끝난다", done(j2))
    rep2 = job(j2).get("report") or {}
    check("지킨 보고는 고쳐 쓰지 않는다", rep2.get("checked", {}).get("by") == "rule" and len(gate_models()) == 1)
    check("전과 후가 끝남 카드에", next(x for x in call("/state")[1]["done"] if x.get("id") == j2)["report"]["changes"]
          == [{"before": "설정 창에 스위치 3개만 보임", "after": "스위치 7개가 모두 보임"}])
    check("근거는 일 자세히에만", rep2.get("evidence") == ["고친 화면을 브라우저로 열어 봄"])

    with open(tmp + "/data/config.json", "w") as f:
        json.dump({"route": {"missions": "off", "council": "off"}, "report_gate": {"off": True}, "report_level": "easy"}, f)
    time.sleep(2.5)
    j3 = call("/capture", {"text": "메모 고쳐 줘 영어보고", "mode": "task"})[1]["parts"][0]["id"]
    check("문지기를 끄면", done(j3))
    check("예전처럼 보고 없이 끝난다", not job(j3).get("report") and len(gate_models()) == 1)
finally:
    srv.terminate()
    srv.wait(5)
print("\n%d개 모두 통과" % ok_n)
