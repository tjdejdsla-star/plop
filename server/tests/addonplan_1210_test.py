#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""addonplan-1210: 말로 기능 붙이기(plop 이 짜서 제안 → 붙이기). 임시 폴더·가짜 AI 답만 쓴다:  python3 tests/addonplan_1210_test.py"""
from __future__ import annotations
import json, os, socket, subprocess, sys, tempfile, time, urllib.request
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:900])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="addonplan1210-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_ADDONS="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
MAIL = {"fit": "addon", "name": "고객 메일 골라 주기", "about": "아침마다 고객가 보낸 메일만 골라 누가 무엇을 물었는지 알려 줘요.",
        "prompt": "어제 아침부터 온 메일을 읽어요. 보낸 사람이 고객로 보이는 것만 골라요. 누가, 무엇을 물었는지 한 줄씩 알려 줘요.",
        "when": {"at": ["07:30"], "days": "1-5"}, "links": ["mail", "nope"], "ask": ["고객 메일"], "input": "새 메일",
        "output": "고객 메일 요약 카드", "why": "회사 메일은 평일 아침에 보는 게 좋아서 7시 30분으로 정했어요.", "check": ""}
CONF = {"report_gate": {"off": True}, "next_actions": {"off": True}, "addonplan": {"fake": MAIL}}


def conf(**over):
    c = json.loads(json.dumps(CONF))
    c["addonplan"].update(over)
    json.dump(c, open(T + "/data/config.json", "w"), ensure_ascii=False)
    config.reload()


import config  # noqa: E402
json.dump(CONF, open(T + "/data/config.json", "w"), ensure_ascii=False)
config.reload()
import addons, addonplan, store  # noqa: E402

st = store.Store(T + "/data/hub.db")
try:
    import dispatch
    dispatch.ensure(st)
except Exception as e:
    print("dispatch.ensure:", e)


class FakeWorker:
    def __init__(self):
        self.got = []

    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        self.got.append((text, src, mode))
        return {"parts": [{"job": 900 + len(self.got)}]}


W = FakeWorker()
addonplan._S["worker"] = W

print("1. 작성칸 알아듣기(넓게 잡지 않기)")
for t in ("매일 아침 고객 메일만 골라 알려 주는 에이전트 만들어 줘", "내 기능에 저녁마다 내일 일정 정리 붙여 줘",
          "마감 앞둔 일 알려 주는 걸 기능으로 붙여 줘", "주식 뉴스 모아 주는 봇 하나 만들어 줘"):
    check("기능 부탁: %s" % t, addonplan.wants(t))
for t in ("plop 에 에이전트 화면 추가해 줘", "가계북 앱에 카드 기능 추가해 줘", "에이전트가 뭐야?", "내 기능 어떻게 써?",
          "로봇 청소기 사 줘", "보고서 만들어 줘", "고객 메일 정리해 줘"):
    check("기능 부탁 아님: %s" % t, not addonplan.wants(t))

print("2. 때 읽기")
check("평일 07:30", addonplan.when_label({"at": ["07:30"], "days": "1-5"}) == "평일 07:30")
check("매일 08:00", addonplan.when_label({"at": ["08:00"]}) == "매일 08:00")
check("주말", addonplan.when_label({"at": ["09:00"], "days": "6-7"}) == "주말 09:00")
check("시간마다", addonplan.when_label({"every": 7200, "hours": "7-18"}) == "매일 7시~19시 2시간마다", addonplan.when_label({"every": 7200, "hours": "7-18"}))
check("월·수·금", addonplan.when_label({"at": ["18:00"], "days": "1,3,5"}) == "월·수·금요일 18:00")

check("조사 을/를", addonplan.josa("세 줄 요약", "을/를") == "을" and addonplan.josa("골라 주기", "을/를") == "를")
check("조사 은/는·숫자", addonplan.josa("답장 초안", "은/는") == "은" and addonplan.josa("정리 2", "을/를") == "를" and addonplan.josa("정리 3", "을/를") == "을")

print("3. 짜기 → 제안 한 장")
p = addonplan.start(st, "매일 아침 고객 메일만 골라서 알려줘", wait=True)
check("다 짬", p["state"] == "draft", p)
v = p["view"]
check("이름·한 줄·때", v["name"] == "고객 메일 골라 주기" and v["when_label"] == "평일 07:30" and v["about"], v)
check("모르는 연결은 버림", v["links"] == ["mail"], v)
check("권한은 표준 낱말로(메일 읽기·plop 알리기)", [x["id"] for x in v["perms"]] == ["mail.read", "plop.say"], v["perms"])
check("받는 것·내놓는 것", v["input"] == "새 메일" and v["output"] == "고객 메일 요약 카드", v)
check("연결 안 됐으면 필요하다고", v["needs"] == ["메일 연결"], v)
check("제안 글과 단추", "붙일까요" in p["say"] and [a["id"] for a in p["acts"]] == ["attach", "drop"], p)
check("짠 까닭", "7시 30분" in p["why"])
check("붙이기 전엔 아무것도 안 생김", addons.load() == [] or all(a.get("builtin") for a in addons.load()))

print("4. 붙이기")
r = addonplan.attach(st, p["id"])
a = addons.get(r["plan"]["addon"])
check("기능이 생김", a and a["name"] == "고객 메일 골라 주기", r)
check("때·연결·부를 말", a["when"] == {"at": ["07:30"], "days": "1-5"} and a["ai"]["links"] == ["mail"] and a["ask"] == ["고객 메일"], a)
check("지시 끝에 결과 꼴(say)", a["prompt"].strip().endswith("알리지 않아요).") and "\"say\"" in a["prompt"], a["prompt"][-200:])
pub = addons.public(st, a)
check("내가 붙임·한 줄·받는 것", pub["made"] == "me" and pub["about"].startswith("아침마다") and pub["input"] == "새 메일", pub)
check("고칠 수 있는 기능", pub["editable"] is True)
try:
    addonplan.attach(st, p["id"])
    check("두 번 붙이기 막음", False)
except RuntimeError:
    check("두 번 붙이기 막음", True)

print("5. 같은 기능이면 고치기")
conf(fake=dict(MAIL, fit="same", same=a["id"], when={"at": ["08:10"], "days": "1-5"}, prompt="고객 메일만 골라 급한 것부터 알려 줘요. 팀장 반 고객를 먼저."))
p2 = addonplan.start(st, "고객 메일 알려 주는 거 8시 10분으로, 급한 것부터", wait=True)
check("같은 기능이라고", p2["fit"] == "same" and p2["view"]["same"]["id"] == a["id"], p2)
check("단추 고치기·따로 붙이기·그만두기", [x["id"] for x in p2["acts"]] == ["attach", "new", "drop"], p2["acts"])
addonplan.attach(st, p2["id"])
a2 = addons.get(a["id"])
check("그 기능이 고쳐짐", a2["when"]["at"] == ["08:10"] and "급한 것부터" in a2["prompt"], a2)
check("기능 수는 그대로", len([x for x in addons.load() if not x.get("builtin")]) == 1)
p3 = addonplan.start(st, "고객 메일 하나 더", wait=True)
addonplan.attach(st, p3["id"], as_new=True)
names = sorted(x["name"] for x in addons.load() if not x.get("builtin"))
check("따로 붙이면 이름이 겹치지 않게", names == ["고객 메일 골라 주기", "고객 메일 골라 주기 2"], names)

print("6. 읽기만으로 안 되면 Mac 에서 만드는 일로")
conf(fake=dict(MAIL, fit="mac", name="고객 답장 초안", mac_task="메일함에 답장 초안을 만들어 두는 명령"))
p4 = addonplan.start(st, "고객 메일에 답장 초안까지 써서 메일함에 넣어 줘", wait=True)
check("mac 안", p4["fit"] == "mac" and "'고객 답장 초안'은 Mac 에서" in p4["say"] and p4["acts"][0]["label"] == "만들어 붙이기", p4)
check("Mac 안엔 지시를 보이지 않음", p4["view"]["prompt"] == "")
r4 = addonplan.attach(st, p4["id"])
check("일로 맡김", r4["plan"]["state"] == "sent" and r4["plan"]["job"] == 901 and W.got[-1][2] == "task", (r4, W.got))
check("맡긴 글에 바람·만들 것", "답장 초안까지" in W.got[-1][0] and "메일함에 답장 초안을 만들어 두는 명령" in W.got[-1][0], W.got[-1][0][:400])

print("7. 기능이 아니면 그냥 맡기기")
conf(fake={"fit": "not", "name": "보고서", "not_why": "한 번만 할 일이라서요."})
p5 = addonplan.start(st, "이번 주 보고서 에이전트로 만들어 줘", wait=True)
check("not 안", p5["fit"] == "not" and p5["acts"][0]["label"] == "그냥 맡기기" and "한 번만" in p5["say"], p5)
addonplan.attach(st, p5["id"])
check("not 안엔 때·권한을 보이지 않음", p5["view"]["perms"] == [] and p5["view"]["when_label"] == "" and p5["view"]["input"] == "", p5["view"])
check("원래 말 그대로 맡김", W.got[-1][0] == "이번 주 보고서 에이전트로 만들어 줘", W.got[-1])

print("8. 다르게 말하기·그만두기·실패")
conf(fake=MAIL)
p6 = addonplan.start(st, "아침 메일 정리", wait=True)
conf(fake=dict(MAIL, when={"at": ["06:50"], "days": "1-7"}))
p6b = addonplan.revise(st, p6["id"], "주말에도, 6시 50분에", wait=True)
check("다시 짬", p6b["state"] == "draft" and p6b["view"]["when_label"] == "매일 06:50" and p6b["changes"] == ["주말에도, 6시 50분에"], p6b)
d = addonplan.drop(st, p6["id"])
check("그만두면 dropped", d["plan"]["state"] == "dropped" and "acts" not in d["plan"])
conf(fake="이건 JSON 이 아니에요")
p7 = addonplan.start(st, "무언가 해 주는 기능", wait=True)
check("못 짜면 failed 와 까닭", p7["state"] == "failed" and "짜지 못했어요" in p7["error"], p7)
conf(fake=MAIL)
try:
    addonplan.start(st, "응")
    check("짧은 말 거절", False)
except ValueError as e:
    check("짧은 말 거절", "조금 더" in str(e))
check("목록", len(addonplan.listing(st)["plans"]) >= 7, [(x["id"], x["state"]) for x in addonplan.listing(st)["plans"]])

print("9. 작성칸에서 → 줄·내 차례 카드 → 이어 말하기 → 붙이기")


class Inner:
    def __init__(self):
        self.got = []

    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        self.got.append(text)
        return {"parts": [], "inner": True}


inner = Inner()
addonplan.wrap_capture(st, inner)
out = inner.capture("고객 메일 정리해 줘", "app")
check("기능 부탁이 아니면 그대로", out.get("inner") and inner.got == ["고객 메일 정리해 줘"])
out = inner.capture("매일 아침 고객 메일만 골라 알려 주는 에이전트 만들어 줘 (프로젝트: 회사 일)", "app")
check("바로 한 줄 답", out.get("addon_plan") and out["talk"]["reply_id"], out)
pid = out["addon_plan"]
for _ in range(50):
    if addonplan.get(st, pid)["state"] != "thinking":
        break
    time.sleep(0.1)
dd = addonplan.get(st, pid)
check("프로젝트 표시는 떼고 짬", dd["text"] == "매일 아침 고객 메일만 골라 알려 주는 에이전트 만들어 줘", dd["text"])
check("다 짜면 줄이 열림", dd["state"] == "draft" and dd.get("thread"), dd)
th = dispatch.thread(st, dd["thread"])
check("줄 이름", th["title"].startswith("기능: 고객 메일"), th)
talks = [dict(r) for r in st.q("SELECT * FROM talk ORDER BY id DESC LIMIT 3")] if st.q("SELECT name FROM sqlite_master WHERE name='talk'") else []
check("줄에 제안 글(받는 것·권한)", any("붙일까요" in (x.get("text") or "") and "메일 읽기" in (x.get("text") or "") for x in talks), talks)
import flow  # noqa: E402
addonplan.wrap_flow()
ph = flow.phase(st, dispatch.thread(st, dd["thread"]))
check("내 차례 카드", ph["phase"] == "me" and ph["need"]["kind"] == "addon_plan" and [x["id"] for x in ph["need"]["acts"]] == ["attach", "drop"], ph)
check("카드 밑글에 때·권한", "평일 07:30" in ph["need"]["note"] and "메일 읽기" in ph["need"]["note"], ph["need"])
addonplan._T.thread = dd["thread"]
out = inner.capture("아침 7시로 하고 팀장 반만", "app")
check("줄에서 이어 말하면 다르게 말하기", out.get("addon_plan") == pid and len(inner.got) == 1, out)
for _ in range(50):
    if addonplan.get(st, pid)["state"] != "thinking":
        break
    time.sleep(0.1)
check("고친 말이 쌓임", addonplan.get(st, pid)["changes"] == ["아침 7시로 하고 팀장 반만"])
addonplan._T.thread = dd["thread"]
out = inner.capture("좋아 붙여 줘", "app")
addonplan._T.thread = None
check("좋아 붙여 줘 → 붙임", addonplan.get(st, pid)["state"] == "attached" and out["talk"]["reply_id"], (addonplan.get(st, pid), out))
ph = flow.phase(st, dispatch.thread(st, dd["thread"]))
check("붙인 뒤 내 차례에서 내려감", ph["phase"] != "me" or (ph.get("need") or {}).get("kind") != "addon_plan", ph)
conf(fake=MAIL, off=True)
out = inner.capture("주식 뉴스 모아 주는 봇 하나 만들어 줘", "app")
check("끄면 작성칸은 예전처럼", out.get("inner"))
conf(fake=MAIL)

print("10. 사본 서버(가짜 AI)")


def free_port():
    s = socket.socket()
    s.bind(("127.0.0.1", 0))
    p_ = s.getsockname()[1]
    s.close()
    return p_


S = os.path.realpath(tempfile.mkdtemp(prefix="addonplan1210s-"))
os.makedirs(S + "/data/secrets")
os.makedirs(S + "/Work/drafts")
SCONF = dict(CONF, engines={"claude": {"type": "claude_code", "bin": "/usr/bin/false"}, "gemini": {"type": "agy", "bin": "/usr/bin/false"}},
             roles={"plan": ["claude:sonnet"], "talk": ["claude:sonnet"], "work": ["claude"]})   # 진짜 AI 를 부르지 않게
json.dump(SCONF, open(S + "/data/config.json", "w"), ensure_ascii=False)
port = free_port()
env = dict(os.environ, HUB_DATA=S + "/data", HUB_CONFIG=S + "/data/config.json", HUB_WORK_DIR=S + "/Work", HUB_PORT=str(port),
           HUB_ADDONS="0", HUB_SIGNALS="0", HUB_CARDS=HERE + "/cards-test.json", PYTHONDONTWRITEBYTECODE="1")
for _k in ("GEMINI_API_KEY", "GOOGLE_API_KEY"):
    env.pop(_k, None)
log = open(S + "/server.log", "w")
srv = subprocess.Popen([sys.executable, os.path.join(HERE, "server.py")], cwd=HERE, env=env, stdout=log, stderr=log)
B = "http://127.0.0.1:%d" % port


def call(path, body=None, method=None):
    req = urllib.request.Request(B + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json", "X-Hub-Local": "1"}, method=method or ("POST" if body is not None else "GET"))
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read().decode() or "{}")
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode() or "{}")


try:
    for _ in range(80):
        try:
            if call("/addons")[0] == 200:
                break
        except Exception:
            time.sleep(0.25)
    c, j = call("/addons/plan", {"text": "매일 아침 고객 메일만 골라 알려 줘", "wait": True})
    check("POST /addons/plan 이 /addons/<이름> 에 먹히지 않음", c == 200 and j["plan"]["state"] == "draft", (c, j))
    pid = j["plan"]["id"]
    c, j = call("/addons/plan/%s" % pid)
    check("GET 안 하나", c == 200 and j["plan"]["view"]["when_label"] == "평일 07:30", j)
    c, j = call("/addons/plan", {"text": "아침 메일"})
    check("기다리지 않으면 thinking 으로 바로", c == 200 and j["plan"]["state"] in ("thinking", "draft"), j)
    c, j = call("/addons/plan/%s/attach" % pid, {})
    check("붙이기 → 내 기능 목록에", c == 200 and any(x["name"] == "고객 메일 골라 주기" for x in j["addons"]), j)
    c, j = call("/addons/plan/%s/attach" % pid, {})
    check("두 번 붙이기 409", c == 409, (c, j))
    c, j = call("/addons/plan/zzzz")
    check("없는 안 404", c == 404)
    c, j = call("/addons/plans")
    check("목록", c == 200 and len(j["plans"]) >= 2)
    c, j = call("/capture", {"text": "저녁마다 내일 일정 정리해 주는 에이전트 만들어 줘", "src": "app"})
    check("작성칸 → 짜 볼게요", c == 200 and j.get("addon_plan"), j)
    pid2 = j.get("addon_plan")
    for _ in range(60):
        c, j = call("/addons/plan/%s" % pid2)
        if j["plan"]["state"] != "thinking":
            break
        time.sleep(0.2)
    tid = j["plan"].get("thread")
    check("줄이 열림", j["plan"]["state"] == "draft" and tid, j)
    c, j = call("/capture", {"text": "8시 반으로 해 줘", "src": "app", "thread": tid})
    check("그 줄에서 말하면 다르게 말하기", c == 200 and j.get("addon_plan") == pid2, j)
    for _ in range(60):
        c, j = call("/addons/plan/%s" % pid2)
        if j["plan"]["state"] != "thinking":
            break
        time.sleep(0.2)
    check("고친 말 기록", j["plan"]["changes"] == ["8시 반으로 해 줘"], j)
    c, j = call("/capture", {"text": "응 붙여", "src": "app", "thread": tid})
    c, j = call("/addons/plan/%s" % pid2)
    check("응 붙여 → 붙음", j["plan"]["state"] == "attached", j)
    c, j = call("/threads/%d" % tid)
    check("줄 열기 됨", c == 200, (c, j))
finally:
    srv.terminate()
    try:
        srv.wait(10)
    except Exception:
        srv.kill()
    log.close()
print("\n%d개 통과" % ok_n)
