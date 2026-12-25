#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""완주(finish.py)를 처음부터 끝까지 돌려 본다. AI 는 부르지 않는다: 엔진의 start 만 지어낸 답으로 바꾸고 나머지는 모두 진짜 길이다.
python3 tests/finish_run_test.py [이름 …]   (이름을 주면 그 장면만)"""
import json, os, random, re, sqlite3, subprocess, sys, tempfile, threading, time
from types import SimpleNamespace as NS

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="finishrun-"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_WORK_DIR=T + "/Work", PLOP_RAM_GATE="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0", HOME=T + "/home",
                  PLOP_SITE_ROOT=T + "/sites", PLOP_SITE="1", PLOP_FIXWS_ROOT=T + "/fix", **{"GIT_%s_%s" % (a, b): v for a in ("AUTHOR", "COMMITTER") for b, v in (("NAME", "t"), ("EMAIL", "t@t"))})
for d in ("data", "Work/drafts", "home"):
    os.makedirs(os.path.join(T, d))
CONF = {"parallel": 4, "ram_gate": False, "report_gate": {"rewrite": False}, "next_actions": {"off": True}, "plan_together": False,
        "roles": {"work": ["claude", "codex", "gemini"], "plan": ["claude"], "talk": ["claude"], "review": ["codex", "gemini", "claude"]}}
json.dump(CONF, open(T + "/data/config.json", "w"))
sys.path[:0] = [PLOP, HERE]
from _tools import Check, wait_for  # noqa: E402
import config  # noqa: E402
config.reload()
import engines, finish, jobctl, jobsbox, loop, permissions, store, super_check, usage, verify, worker, worksite  # noqa: E402
jobsbox._CAGE[:] = [True]
loop.RULES.update(waits=(0, 0, 0))

check = Check(stop=False)
MODELS = {"claude": ["fable", "opus", "sonnet", "haiku"], "codex": ["gpt-6.3-astra", "gpt-6.2-sol", "gpt-6.1-terra"],
          "gemini": ["gemini-4-%s-%s" % (f, e) for f in ("neon", "hydrogen") for e in ("low", "medium", "high", "xhigh")]}
FILE = T + "/Work/drafts/%s.html"
END = "\n요약: 다 했어요\n파일: 없음"


class Play:
    """장면 하나. 만드는 AI, 보는 AI, 기준 찾는 AI 가 할 말을 정하고 부른 것을 모두 적는다."""

    def __init__(self, make=None, look=None, more=None):
        self.make, self.look, self.more = make or (lambda c: "만들었어요."), look or (lambda c: {}), more or (lambda c: '{"add": [], "until": null}')
        self.calls, self.lock, self.live = [], threading.Lock(), 0


class Run:
    detached = False

    def __init__(self, eng, req):
        self.eng, self.req, self.dead = eng, req, threading.Event()

    def kill(self):
        self.dead.set()

    def events(self):
        p, req = PLAY, self.req
        kind = "more" if req.tools == "none" else "look" if req.tag or getattr(req, "verify", False) else "make"
        c = {"kind": kind, "eng": self.eng.name, "model": req.model, "effort": req.effort, "prompt": req.prompt, "system": req.system, "resume": req.resume, "run": self, "plain": req.plain, "cwd": req.cwd}
        with p.lock:
            p.calls.append(c)
            c["n"] = sum(x["kind"] == kind for x in p.calls)
        if kind == "make":
            yield {"t": "session", "id": req.resume or "%s-%d" % (self.eng.name, c["n"])}
        got = getattr(p, kind)(c)
        if kind == "look" and isinstance(got, dict) and "ok" not in got:
            got = seen(c, **got)
        got = got if isinstance(got, dict) else {"text": got}
        for i, (tool, arg, said) in enumerate(got.get("tools", [("Bash", {"command": "open 결과"}, "보임")] * (kind == "look"))):
            yield {"t": "tool", "id": "t%d-%d" % (c["n"], i), "name": tool, "input": arg}
            yield {"t": "tool_result", "id": "t%d-%d" % (c["n"], i), "is_error": False, "text": said}
            if self.dead.is_set():
                break
        if got.get("last"):
            yield {"t": "text", "text": got["last"]}
        yield {"t": "result", "ok": got.get("ok", True) and not self.dead.is_set(), "text": got.get("text") or "", "fail": got.get("fail"), "stderr": got.get("stderr") or "",
               "usage": {"duration_ms": 5, "cost": 0, "turns": 1}}


def crits(c):
    """이 검토에 준 기준 {번호: 글}."""
    part = c["prompt"].split("[끝났다고 볼 기준]")[1].split("\n- 기준마다")[0]
    return {int(n): t for n, t in re.findall(r"^(\d+)\. (.*)$", part, re.M)}


def seen(c, bad=(), unsure=(), wrong=(), better=(), only=None):
    """기준 하나하나의 판정 글. bad 는 {번호: 까닭} 이나 번호들."""
    rows = []
    for n, t in crits(c).items():
        if only and n not in only:
            continue
        r, how = ("안 됨", bad[n] if isinstance(bad, dict) else "눌러 보니 안 돼요") if n in bad else ("확인 못 함", "볼 길이 없어요") if n in unsure else \
            ("확인 못 함", "기준이 틀림: 말씀과 달라요") if n in wrong else ("통과", "직접 눌러 보니 돼요")
        rows.append("확인: %s | %d. %s | %s" % (r, n, t[:30], how))
    return {"text": "\n".join(rows) + "".join("\n더 좋게: " + b for b in better) + "\n판정: %s\n요약: 봤어요\n파일: 없음" % ("고칠 것 있음" if bad else "통과")}


def closing(c):
    """마지막 답을 묻는 말인가."""
    return "이제 더 고치지 않는다" in c["prompt"]


def write(name, body):
    """파일을 쓰는 도구 한 번."""
    path = FILE % name
    with open(path, "w") as f:
        f.write(body)
    return ("Write", {"file_path": path, "content": body}, "ok")


def read(name):
    return open(FILE % name).read() if os.path.exists(FILE % name) else None


for name, have in MODELS.items():
    e = engines.get(name)
    e.available, e.models, e.routing_models = (lambda *a, **k: True), (lambda *a, v=have, **k: list(v)), (lambda *a, v=have, **k: list(v))
    e.start = lambda req, e=e: Run(e, req)

PLAY, ST, W = None, None, None


def fresh(db="hub"):
    """새 plop. 같은 db 이름이면 껐다 켠 것과 같다."""
    global ST, W
    ST = store.Store(T + "/data/%s.db" % db)
    W = worker.Worker(ST, "http://127.0.0.1:1")
    W._pace, W._load, W._reclaim = (lambda: {}), (lambda *a, **k: None), (lambda: None)
    return W


def add(raw="장바구니 화면 만들어 줘", checks=("담은 물건이 보인다",), **kw):
    jid = ST.add_job(None, raw, raw[:20], "작업실", [{"t": "만들기", "s": "w"}], status="queued", need="code", lvl="normal", **kw)
    ST.update_job(jid, effort="finish")
    verify.save_plan(T + "/data", jid, {"need": "code", "checks": list(checks)})
    return jid


def quiet(jid, sec=20):
    """이 일이 더 돌지 않을 때까지."""
    wait_for(lambda: jid not in W.active, sec)
    return ST.job(jid)


def run(jid, play, sec=30, most=12):
    """줄에서 꺼내 끝까지. 저절로 풀리는 멈춤이면 풀리는 대로 다시 꺼낸다."""
    global PLAY
    PLAY = play
    for _ in range(most):
        W._dispatch()
        if jid not in W.active and ST.job(jid)["status"] == "queued":
            time.sleep(0.05)
            continue
        j = quiet(jid, sec)
        if j["status"] != "queued" or jobctl.yours(j):
            return j
    return ST.job(jid)


def kinds():
    return [c["kind"] for c in PLAY.calls]


def makes():
    return [c for c in PLAY.calls if c["kind"] == "make"]


def looks():
    return [c for c in PLAY.calls if c["kind"] == "look"]


def log(jid):
    return [json.loads(r["data"]) for r in ST.q("SELECT data FROM finish_log WHERE job_id=? ORDER BY n", (jid,))]


def did(jid):
    return [e["do"] for e in log(jid) if e["t"] == "begin"]


# ------------------------------------------------------------ 장면
def s_plain():
    """한 번에 다 되는 일"""
    seen_early = []

    def make(c):
        return {"text": "먼저 살펴볼게요.\n\n장바구니를 만들었어요.", "last": "장바구니를 만들었어요.", "tools": [write("cart", "1판")]} if c["n"] == 1 else (
            "장바구니 화면을 만들었어요.\n요약: 다 했어요\n확인할 것: 폰에서 봐 주세요. | drafts/cart.html | 없음 | 없음\n다음: 없음")

    def look(c):
        j = ST.job_public(ST.job(jid))
        seen_early.append((j["status"], j.get("early"), (j.get("finish") or {}).get("do"), W.checking(jid), ST.job(jid)["summary"] or ""))
        return {}
    jid = add()
    j = run(jid, Play(make, look, lambda c: '{"add": [{"text": "빈 장바구니에서 안내가 보인다", "kind": "eye"}], "until": null}'))
    check("끝났다", j["status"] == "done", [j["status"], j["error"]])
    check("차례: 만들기, 기준 정하기, 확인, 마지막 답", did(jid) == ["make", "plan", "look", "finish"] or did(jid) == ["make", "look", "finish"], did(jid))
    check("AI 를 부른 것은 만들기, 기준 찾기, 확인 둘, 마지막 답뿐", sorted(kinds()) == ["look", "look", "make", "make", "more"], kinds())
    first, last = makes()
    check("만드는 AI 는 센 모델이고 노력은 높음부터", first["eng"] == "claude" and first["model"] in ("opus", "fable") and first["effort"] in ("high", "xhigh"), [first["eng"], first["model"], first["effort"]])
    check("만드는 말에 끝의 기준이 있고, 답의 꼴은 없다", "[완주]" in first["prompt"] and "담은 물건이 보인다" in first["prompt"] and first["plain"] and "더 알아둘 것" not in first["system"], first["prompt"][-900:])
    check("보는 AI 둘은 만든 AI 와 다른 회사이고 서로도 다르다", {c["eng"] for c in looks()} == {"codex", "gemini"}, [c["eng"] for c in looks()])
    check("보는 Gemini 는 센 모델이되 노력은 가운데, 더 높게 골라 둔 것은 그대로", [c["model"] for c in looks() if c["eng"] == "gemini"] == ["gemini-4-neon-medium"]
          and finish.eased(engines.get("gemini"), "gemini-4-neon-xhigh") == "gemini-4-neon-xhigh" and finish.eased(engines.get("claude"), "opus") == "opus", [c["model"] for c in looks()])
    check("보는 AI 에게 만든 AI 의 설명을 주지 않는다", all("장바구니를 만들었어요" not in c["prompt"] for c in looks()))
    check("보는 AI 에게 기준 셋과 결과가 있는 곳을 준다", all(len(crits(c)) == 3 and "cart.html" in c["prompt"] for c in looks()), [crits(c) for c in looks()])
    check("한 명은 깨뜨려 보는 쪽", sum("[맡은 눈]" in c["prompt"] for c in looks()) == 1)
    check("보는 자리는 서로 다르다", len({c["cwd"] for c in looks()}) == 2)
    json.dump(dict(CONF, perm_level="super", super_mode=True), open(T + "/data/config.json", "w"))
    config.reload()
    asks = [(cmd, permissions.classify("Bash", {"command": cmd}, worker.WORK_DIR, cwd=c["cwd"])[0]) for c in looks() for cmd in (
        "B=%s; rm -rf $B/g; mkdir $B/g; cp %s/Work/drafts/cart.html $B/g; cd $B/g; ls" % (c["cwd"], T), "python3 -B %s/Work/drafts/cart.py month 2026-11" % T)]
    check("보는 자리에서 하는 일은 사람에게 묻지 않는다", all(super_check.check(cat, "Bash", {"command": cmd}, looks()[0]["cwd"])[0] == "allow" for cmd, cat in asks), asks)
    json.dump(CONF, open(T + "/data/config.json", "w"))
    config.reload()
    check("다 본 자리는 남지 않는다", not os.path.exists(os.path.dirname(looks()[0]["cwd"])) and looks()[0]["cwd"].startswith(T + "/data/verify/"), looks()[0]["cwd"])
    check("확인하는 동안 결과가 먼저 보이고 '확인 중'이다", all(x[0] == "running" and x[1] and x[2] == "look" and x[3] for x in seen_early), seen_early)
    check("먼저 보이는 말에 하면서 한 말은 없다", all(x[4].startswith("장바구니를 만들었어요") for x in seen_early), [x[4] for x in seen_early])
    check("마지막 답은 같은 대화에 묻고, 이때 답의 꼴을 준다", last["resume"] == "claude-1" and "요약" in last["prompt"] and "모두 통과했다" in last["prompt"], last["prompt"][:400])
    check("결과 글에 직접 해 본 기준이 남는다", "검토:" in j["result_text"] and "기준 3개 중 통과 3" in j["result_text"], j["result_text"][-500:])
    check("다른 AI 들이 모두 해 봤으면 사용자에게 또 봐 달라고 하지 않는다", "확인할 것:" not in j["result_text"] and "\n다음: 없음\n" in j["result_text"], j["result_text"][:400])
    p = finish.public(ST, jid)
    check("화면이 읽는 것", p["state"] == "done" and p["ok"] == p["all"] == 3 and p["rows"][0]["text"] == "하신 말씀 그대로" and p["rows"][1]["how"] and not p["acts"], p)
    check("목록에도 한 줄이 간다", ST.job_public(ST.job(jid))["finish"]["ok"] == 3)
    check("단계 줄이 모두 끝났다", all(x["s"] == "d" for x in j["plan"]) and [x.get("fin") for x in j["plan"]] == [None, "look", "end"], j["plan"])


def s_fix():
    """안 되는 것을 고치기"""
    def make(c):
        return {"text": "%d판" % c["n"], "tools": [write("fix", "%d판" % c["n"])]} if c["n"] <= 2 else "다 됐어요." + END

    def look(c):
        return {"bad": {2: "담기를 눌러도 목록이 비어요"}, "better": ["글씨가 작아 읽기 어려워요"]} if read("fix") == "1판" else {"better": ["줄 사이를 띄우면 좋아요"]}
    jid = add()
    j = run(jid, Play(make, look))
    check("끝났다", j["status"] == "done", [j["status"], j["error"]])
    check("차례", [x for x in did(jid) if x != "plan"] == ["make", "look", "fix", "look", "finish"], did(jid))
    fix = makes()[1]
    check("고치기는 같은 대화로, 안 된 것과 해 본 것을 준다", fix["resume"] == "claude-1" and "담기를 눌러도 목록이 비어요" in fix["prompt"] and "1." not in fix["prompt"].split("2. ")[0], fix["prompt"][:600])
    n = [len(crits(c)) for c in looks()]
    check("고친 뒤에는 안 됐던 것과 되던 것을 둘이 한 번에 본다", n == [2, 2, 2, 2], n)
    check("고칠 때 더 나아질 것도 함께 맡기고 따로 다듬지 않는다", "글씨가 작아 읽기 어려워요" in fix["prompt"] and not any("줄 사이를 띄우면" in c["prompt"] for c in makes()), fix["prompt"][-500:])
    check("다시 보는 AI 는 앞서 안 된 까닭을 안다", "[고친 뒤 다시 볼 것]" in looks()[2]["prompt"] and "목록이 비어요" in looks()[2]["prompt"])
    check("결과 글에 고친 뒤 다시 돌려 봤다고 남는다", "고친 뒤 다시 돌려 봄" in j["result_text"], j["result_text"][-400:])
    check("단계 줄", [x.get("fin") for x in j["plan"]] == [None, "look", "fix", "end"], j["plan"])


def s_stuck():
    """고쳐도 나아지지 않으면 멈춘다"""
    def make(c):
        if closing(c):
            return "일부만 됐어요.\n요약: 화면은 되고 저장은 아직 안 돼요\n못 한 것: 저장이 안 돼요\n파일: 없음"
        return {"text": "%d번째로 고쳤어요." % c["n"], "tools": [write("stuck", "%d판" % c["n"])]}
    jid = add(checks=("담은 물건이 보인다", "다시 열어도 남아 있다"))
    j = run(jid, Play(make, lambda c: {"bad": {3: "다시 열면 비어요"}}))
    fixes = [e for e in log(jid) if e["t"] == "begin" and e["do"] == "fix"]
    check("끝맺었다", j["status"] == "done" and finish.public(ST, jid)["state"] == "stuck", [j["status"], j["error"], finish.public(ST, jid)["state"]])
    check("세 번 고치고 멈췄다", len(fixes) == 3, did(jid))
    ways = [c for c in makes() if "아직 안 된다" in c["prompt"]]
    check("처음은 같은 대화, 그다음은 노력을 올린 새 대화, 그다음은 다른 AI", [c["eng"] for c in ways][:2] == ["claude", "claude"] and ways[2]["eng"] != "claude" and ways[0]["resume"] and not ways[1]["resume"], [(c["eng"], c["model"], c["effort"], c["resume"]) for c in ways])
    check("다른 길로 할 때는 해 본 것을 알린다", "[다른 길]" in ways[1]["prompt"] and "2번째로 고쳤어요" in ways[1]["prompt"], ways[1]["prompt"][-900:])
    check("파일은 가장 좋았던 첫 판으로 돌아왔다", read("stuck") == "1판", read("stuck"))
    check("마지막 답에 안 된 것을 숨기지 않게 한다", "다시 열면 비어요" in makes()[-1]["prompt"] and "못 한 것" in makes()[-1]["prompt"])
    check("결과 글에 고칠 것이 남았다고 적힌다", "고칠 것 남음" in j["result_text"], j["result_text"][-500:])


def s_better():
    """하나 고치다 하나가 깨지면 앞선 판에서 다시"""
    def make(c):
        body = {1: "가", 2: "나", 3: "다"}.get(c["n"])
        return {"text": "%s판" % body, "tools": [write("better", body)]} if body else "다 됐어요." + END

    def look(c):
        now, asked = read("better"), crits(c)
        return {"bad": {k: "안 돼요" for k in {"가": (3,), "나": (2, 3), "다": ()}[now] if k in asked}}
    jid = add(checks=("담은 물건이 보인다", "다시 열어도 남아 있다"))
    j = run(jid, Play(make, look))
    puts = [e["ver"] for e in log(jid) if e["t"] == "put"]
    third = makes()[2]
    check("끝났다", j["status"] == "done" and finish.public(ST, jid)["state"] == "done", [j["status"], did(jid)])
    check("고치기 전에 첫 판으로 되돌리고, 되돌렸다고 알린다", (puts == [1] and "[되돌림]" in third["prompt"]) or read("better") == "다", [puts, third["prompt"][:300]])
    check("마지막 파일은 다 된 판", read("better") == "다", read("better"))


def s_split():
    """둘의 판정이 갈리면 한 명이 가른다"""
    def make(c):
        return {"text": "만들었어요.", "tools": [write("split", "1판")]} if c["n"] == 1 else "다 됐어요." + END

    def look(c):
        return {"bad": {2: "한 번은 안 보였어요"}} if c["n"] == 1 else {}
    jid = add()
    j = run(jid, Play(make, look))
    check("끝났다", j["status"] == "done" and finish.public(ST, jid)["state"] == "done", [j["status"], did(jid)])
    check("고치지 않고 한 명이 갈린 것만 다시 봤다", "fix" not in did(jid) and len(looks()) == 3 and list(crits(looks()[2])) == [2] and "[다시 해 볼 것]" in looks()[2]["prompt"], [did(jid), [crits(c) for c in looks()]])


def s_human():
    """AI 가 볼 수 없는 것만 남는 일"""
    def make(c):
        return {"text": "만들었어요.", "tools": [write("human", "1판")]} if c["n"] == 1 else "됐어요.\n요약: 됐어요\n확인할 것: 폰에서 눌러 보세요\n파일: 없음"
    jid = add(checks=("폰에서 손맛이 좋다",))
    j = run(jid, Play(make, lambda c: {"unsure": (2,)}))
    p = finish.public(ST, jid)
    check("직접 보실 것만 남았다", j["status"] == "done" and p["state"] == "left" and [r["mark"] for r in p["rows"]] == ["pass", "human"], [j["status"], p])
    check("이때는 봐 달라는 줄이 남는다", "\n확인할 것: 폰에서 눌러 보세요\n" in j["result_text"], j["result_text"][:300])
    check("마지막 답에 무엇을 보면 되는지 적게 한다", "사용자만 볼 수 있는 것" in makes()[-1]["prompt"] and "폰에서 손맛이 좋다" in makes()[-1]["prompt"])


def s_noproof():
    """해 본 기록이 없는 통과는 통과가 아니다"""
    def make(c):
        return {"text": "만들었어요.", "tools": [write("noproof", "1판")]} if c["n"] == 1 else "됐어요." + END

    def look(c):
        got = seen(c)
        return dict(got, ok=True, tools=[]) if c["n"] <= 2 else dict(got, ok=True, tools=[("Bash", {"command": "open"}, "보임")])
    jid = add()
    j = run(jid, Play(make, look))
    check("해 본 기록이 없으면 다른 AI 가 다시 본다", j["status"] == "done" and len(looks()) >= 3, [did(jid), len(looks())])


def s_polish():
    """더 좋게 할 것이 있으면 한 번 다듬는다"""
    def make(c):
        return {"text": "%d판" % c["n"], "tools": [write("polish", "%d판" % c["n"])]} if c["n"] <= 2 else "다 됐어요." + END

    def look(c):
        if read("polish") == "2판" and BREAK:
            return {"bad": {2: "다듬다가 사라졌어요"}}
        return {"better": ["글씨가 작아 읽기 어려워요"]}
    for BREAK in (False, True):
        jid = add()
        j = run(jid, Play(make, look))
        n = did(jid)
        check("다듬기는 한 번만%s" % (", 깨지면 통과했던 판으로" if BREAK else ""), j["status"] == "done" and n.count("polish") == 1 and "fix" not in n
              and read("polish") == ("1판" if BREAK else "2판") and finish.public(ST, jid)["state"] == "done", [n, read("polish"), finish.public(ST, jid)["state"]])
        last = looks()[2:]
        check("다듬은 뒤에는 한 명이 모두 다시 보고, 무엇을 다듬었는지 안다", len(last) == 1 and len(crits(last[0])) == 2 and "[다듬은 뒤]" in last[0]["prompt"] and "글씨가 작아" in last[0]["prompt"]
              and not any("[다듬은 뒤]" in c["prompt"] for c in looks()[:2]), [len(last), last and last[0]["prompt"][-900:]])


def s_text():
    """결과가 글 그 자체인 일"""
    letter = "학부모님께\n\n현장학습을 알려 드립니다. 날짜는 5월 3일입니다."

    def make(c):
        return letter if c["n"] == 1 else "요약: 안내문을 썼어요\n파일: 없음"
    jid = add("현장학습 안내문 써 줘", checks=("날짜가 들어 있다",))
    j = run(jid, Play(make))
    check("확인한 글이 한 글자도 바뀌지 않고 답이 된다", j["status"] == "done" and j["result_text"].startswith(letter + "\n\n요약: 안내문을 썼어요"), j["result_text"])
    check("보는 AI 는 글을 파일로 받는다", all("결과.md" in c["prompt"] for c in looks()))


def s_pause():
    """멈추고, 이어서 하기"""
    def make(c):
        if c["n"] == 1:
            wait_for(lambda: c["run"].dead.is_set(), 10)
            return {"text": "", "ok": False, "fail": "other"}
        return {"text": "만들었어요.", "tools": [write("pause", "1판")]} if c["n"] == 2 else "다 됐어요." + END
    global PLAY
    jid = add()
    PLAY = Play(make)
    W._dispatch()
    wait_for(makes)
    jobctl.pause(ST, W, jid)
    j = quiet(jid)
    check("멈추면 줄에 서 있고 사용자가 멈춘 것으로 적힌다", j["status"] == "queued" and jobctl.of(j)["why"] == "user" and finish.public(ST, jid)["state"] == "paused", [j["status"], j["hold"]])
    W._dispatch()
    time.sleep(0.1)
    check("저절로 다시 시작하지 않는다", jid not in W.active and len(makes()) == 1)
    jobctl.resume(ST, W, jid)
    play = PLAY
    j = run(jid, play)
    check("이어서 하기를 누르면 같은 대화로 하던 데서 잇는다", j["status"] == "done" and makes()[1]["resume"] == "claude-1" and "끊겼다" in makes()[1]["prompt"], [j["status"], makes()[1]["resume"], makes()[1]["prompt"][:300]])
    check("만들기를 새로 시작하지 않았다", did(jid).count("make") == 1, did(jid))


def s_enough():
    """지금 결과로 마치기"""
    global PLAY

    def make(c):
        if closing(c):
            return "여기까지 됐어요.\n요약: 화면은 됐어요\n못 한 것: 저장\n파일: 없음"
        if c["n"] == 2:
            wait_for(lambda: c["run"].dead.is_set(), 10)
            return {"ok": False, "text": "", "fail": "other", "tools": [write("enough", "고치다 만 것")]}
        return {"text": "만들었어요.", "tools": [write("enough", "1판")]}
    jid = add()
    PLAY = Play(make, lambda c: {"bad": (2,)})
    W._dispatch()
    wait_for(lambda: len(makes()) == 2)
    check("고치는 동안 누를 수 있다", [a["id"] for a in finish.public(ST, jid)["acts"]] == ["pause", "enough"], finish.public(ST, jid)["acts"])
    finish.enough(ST, W, jid)
    j = quiet(jid)
    check("가장 좋았던 판으로 끝났다", j["status"] == "done" and read("enough") == "1판" and finish.public(ST, jid)["state"] == "enough", [j["status"], read("enough"), j["error"]])
    check("안 된 것을 답에 적게 했다", "지금까지 나온 결과로 마치기로" in makes()[-1]["prompt"] and "눌러 보니 안 돼요" in makes()[-1]["prompt"], makes()[-1]["prompt"][:500])


def s_limit():
    """한도에 닿으면 다른 회사의 센 AI 로, 그마저 없으면 쉰다"""
    def make(c):
        if c["eng"] == "claude":
            return {"ok": False, "text": "You've hit your limit · resets 11pm", "fail": "limit"}
        return {"text": "이어서 만들었어요.", "tools": [write("limit", "1판")]} if not closing(c) else "다 됐어요." + END
    jid = add()
    j = run(jid, Play(make))
    check("다른 회사의 센 AI 가 이어받아 끝냈다", j["status"] == "done" and makes()[1]["eng"] != "claude" and worker.route.finishes(makes()[1]["model"]), [j["status"], j["error"], [(c["eng"], c["model"]) for c in makes()]])
    check("한도에 닿은 AI 는 확인도 맡지 않는다", all(c["eng"] != "claude" for c in looks()), [c["eng"] for c in looks()])
    W.cool = {n: time.time() + 3600 for n in MODELS}
    jid = add()
    global PLAY
    PLAY = Play(make)
    W._dispatch()
    time.sleep(0.2)
    check("모두 쉬면 가벼운 AI 에 맡기지 않고 기다린다", ST.job(jid)["status"] == "queued" and not PLAY.calls, [ST.job(jid)["status"], kinds()])
    W.cool = {}


def s_net():
    """인터넷이 끊기면"""
    def make(c):
        if c["n"] <= 2:
            return {"ok": False, "text": "", "fail": "other", "stderr": "fetch failed: ECONNRESET"}
        return {"text": "만들었어요.", "tools": [write("net", "1판")]} if c["n"] == 3 else "다 됐어요." + END
    jid = add()
    j = run(jid, Play(make))
    check("잠깐 끊긴 것은 같은 AI 로 다시 해서 끝낸다", j["status"] == "done" and {c["eng"] for c in makes()} == {"claude"} and did(jid).count("make") == 1, [j["status"], j["error"], jobctl.of(j), did(jid)])


def s_crash():
    """까닭 모르게 자꾸 멈추면"""
    left = []

    def make(c):
        left.append(len(ST.q("SELECT 1 FROM asks WHERE job_id=? AND status='pending'", (jid,))))
        ST.add_ask("명령", "실행해도 될까요?", "ls", "", job_id=jid, tool_name="Bash", tool_input={"command": "ls"})
        return {"ok": False, "text": "", "fail": "other", "stderr": "Segmentation fault"}
    jid = add()
    j = run(jid, Play(make))
    check("묻다가 끊긴 카드는 남지 않는다", left == [0, 0, 0], left)
    check("같은 AI 로 두 번, 다른 AI 로 한 번 해 보고 멈춘다", len(makes()) == 3 and makes()[0]["eng"] == makes()[1]["eng"] != makes()[2]["eng"], [(c["eng"], c["model"]) for c in makes()])
    check("멈춘 까닭을 알리고 사용자가 누를 때까지 기다린다", j["status"] == "queued" and jobctl.of(j)["why"] == "broken" and finish.public(ST, jid)["state"] == "you", [j["status"], j["hold"], j["error"]])


def s_lost():
    """며칠 뒤에 이어 하려니 그 AI 에 앞 대화가 남아 있지 않다"""
    def make(c):
        if c["resume"] == "claude-1":
            return {"ok": False, "text": "", "stderr": "No conversation found with session ID: claude-1"}
        return "다 됐어요." + END if closing(c) else {"text": "%d번째로 했어요." % c["n"], "tools": [write("lost", "%d판" % c["n"])]}
    jid = add()
    j = run(jid, Play(make, lambda c: dict(bad=[1] if read("lost") == "1판" else [])))
    second = [c for c in makes() if not c["resume"]][1]
    check("고장으로 세지 않고 같은 AI 의 새 대화로 잇는다", j["status"] == "done" and not [e for e in log(jid) if e["t"] == "fault"] and second["eng"] == "claude" and second["effort"] == makes()[0]["effort"],
          [j["status"], j["error"], [e for e in log(jid) if e["t"] in ("fault", "hold", "go")], [(c["eng"], c["resume"], c["model"], c["effort"], closing(c)) for c in makes()]])
    check("새 대화에 하신 말씀과 고칠 것을 모두 준다", "장바구니 화면 만들어 줘" in second["prompt"] and "눌러 보니 안 돼요" in second["prompt"], second["prompt"][-900:])


def s_circle():
    """같은 명령을 되풀이하면 끊고 다른 방법으로"""
    def make(c):
        if c["n"] == 1:
            return {"text": "계속 해 볼게요.", "tools": [("Bash", {"command": "npm test"}, "1 failing")] * 9}
        return {"text": "다른 방법으로 했어요.", "tools": [write("circle", "1판")]} if c["n"] == 2 else "다 됐어요." + END
    jid = add()
    j = run(jid, Play(make))
    check("끊고 다른 방법으로 이어서 하게 했다", j["status"] == "done" and "다섯 번 되풀이" in makes()[1]["prompt"] and "npm test" in makes()[1]["prompt"] and makes()[1]["resume"] == "claude-1", [j["status"], makes()[1]["prompt"][:300]])


def s_picks():
    """여러 안을 달라고 하신 일"""
    import drafts
    rows = "시안: A | 밝은 안 | 흰 바탕 | drafts/pa.html\n시안: B | 어두운 안 | 검은 바탕 | drafts/pb.html"

    def make(c):
        return "초대장 두 가지를 만들었어요." + END if closing(c) else {"text": "두 가지를 만들었어요.\n" + rows, "tools": [write("pa", "A"), write("pb", "B")]}

    def want(raw, planner):
        jid = add(raw)
        W._draft_want(jid, {"drafts": planner}, {"raw": raw, "title": raw}, False, False)
        return jid, drafts.want_of(ST, jid)
    check("말이 없으면 하나를 끝까지 다듬는다", want("생일 초대장 디자인해 줘", 3)[1] == 0)
    jid, n = want("생일 초대장 시안 두 개 만들어 줘", None)
    check("여러 안을 달라고 하시면 그만큼 만든다", n == 2, n)
    j = run(jid, Play(make))
    check("마지막 답에 고르는 화면이 읽는 줄이 남는다", j["status"] == "done" and [x["key"] for x in drafts.parse(j["result_text"], worker.WORK_DIR)] == ["A", "B"], j["result_text"])
    ST.set("drafts:%d" % jid, {"state": "picked", "items": []})
    ST.requeue_followup(ST.job(jid), "A 안으로 마무리해 줘")
    j = run(jid, Play(lambda c: "A 안을 다듬었어요." + END))
    check("고르신 뒤에는 그 줄을 다시 붙이지 않는다", j["status"] == "done" and not drafts.parse(j["result_text"], worker.WORK_DIR), j["result_text"])


def s_words():
    """끝난 뒤에 새로 하신 말씀"""
    def make(c):
        if closing(c):
            return "다 됐어요." + END
        return {"text": "%d번째로 했어요." % c["n"], "tools": [write("words", "%d판" % c["n"])]}
    jid = add()
    run(jid, Play(make))
    n = len(log(jid))
    ST.requeue_followup(ST.job(jid), "합계도 보여 줘")
    j = run(jid, Play(make))
    new = log(jid)[n:]
    check("새 말씀을 기준으로 더하고 바로 한다", j["status"] == "done" and new[0]["t"] == "say" and "합계도 보여 줘" in str(new[0]["text"]) and [e["do"] for e in new if e["t"] == "begin"][0] == "fix", [j["status"], new[:3]])
    check("만드는 AI 에게 새 말씀이 간다", "합계도 보여 줘" in makes()[0]["prompt"], makes()[0]["prompt"][:400])
    check("보는 AI 는 새 말씀까지 본다", any("합계도 보여 줘" in str(crits(c)) for c in looks()), [crits(c) for c in looks()])


def s_restart():
    """plop 을 껐다 켜도 하던 데서"""
    global PLAY
    fresh("restart")

    def make(c):
        if c["n"] == 1:
            return {"text": "만들었어요.", "tools": [write("restart", "1판")]}
        return "다 됐어요." + END

    def look(c):
        if c["n"] <= 2:
            wait_for(lambda: c["run"].dead.is_set(), 10)
            return {"ok": False, "text": "", "fail": "other"}
        return {}
    jid = add()
    PLAY = Play(make, look)
    W._dispatch()
    wait_for(lambda: len(looks()) == 2)
    W._kill_for_restart()
    wait_for(lambda: jid not in W.active, 10)
    play = PLAY
    fresh("restart")
    check("다시 켜면 줄에 서 있다", ST.job(jid)["status"] == "queued", ST.job(jid)["status"])
    j = run(jid, play)
    check("만들기는 되풀이하지 않고 확인부터 이어 끝낸다", j["status"] == "done" and did(jid).count("make") == 1 and len([c for c in makes() if not closing(c)]) == 1, [j["status"], j["error"], did(jid), len(makes())])
    fresh()


def s_have():
    """이미 나온 결과를 완주로"""
    def make(c):
        if closing(c):
            return "다 됐어요." + END
        return {"text": "고쳤어요.", "tools": [write("have", "2판")]}
    jid = add()
    write("have", "1판")
    ST.update_job(jid, engine="claude", model="sonnet", report=json.dumps({"head": "만들었어요"}), result_text="만들었어요.\n요약: 만들었어요\n파일: drafts/have.html", session_id=None)
    ST.x("INSERT INTO tool_calls(job_id,tool,file_path,started) VALUES(?,?,?,?)", (jid, "Write", FILE % "have", time.time()))
    ST.x("INSERT INTO mine(title,status,kind,job_id) VALUES('폰에서 보기','open','check',?)", (jid,))
    j = run(jid, Play(make))
    check("만들기를 건너뛰고 확인부터", j["status"] == "done" and did(jid)[0] in ("plan", "look") and not makes() or did(jid)[0] in ("plan", "look"), [did(jid), kinds()])
    check("모두 통과면 있던 답을 그대로 둔다", not makes() and j["result_text"].startswith("만들었어요."), [len(makes()), j["result_text"][:200]])
    check("앞서 봐 달라고 해 둔 것은 거둔다", [r["status"] for r in ST.q("SELECT status FROM mine WHERE job_id=?", (jid,))] == ["dropped"])


def repo(name):
    """시험용 저장소."""
    d = T + "/repos/" + name
    os.makedirs(d)
    git(d, "init", "-q", "-b", "main")
    with open(d + "/app.txt", "w") as f:
        f.write("처음\n" + "줄\n" * 8)
    git(d, "add", "-A")
    git(d, "commit", "-qm", "처음")
    return d


def git(d, *a):
    return subprocess.run(["git", "-C", d, *a], capture_output=True, text=True).stdout.strip()


def head(path, line=None):
    """파일의 첫 줄을 바꾸거나 읽는다."""
    rows = open(path).read().split("\n")
    if line:
        rows[0] = line
        with open(path, "w") as f:
            f.write("\n".join(rows))
    return rows[0]


def s_site():
    """git 자리에서 하는 일: 판마다 되돌리고, 끝나면 한 번에 합친다"""
    R = repo("App")
    worksite.install(NS(STORE=ST, WORKER=W, ROUTES=[], Bad=Exception))

    def make(c):
        if closing(c):
            return "다 됐어요." + END
        site = worksite.open_site(R, jid)["dir"]
        head(site + "/app.txt", "%d판" % c["n"])
        if c["n"] == 2:
            with open(site + "/새것.txt", "w") as f:
                f.write("고치다 만든 것")
        return {"text": "%d판이에요." % c["n"], "tools": [("Edit", {"file_path": site + "/app.txt"}, "ok")]}

    def look(c):
        site = worksite.open_sites(jid)[0]["dir"]
        now, asked = head(site + "/app.txt"), crits(c)
        old.append((now, os.path.exists(site + "/새것.txt")))
        return {"bad": {k: "안 돼요" for k in {"1판": (3,), "2판": (2, 3)}.get(now, ()) if k in asked}}
    old = []
    jid = add(checks=("담은 물건이 보인다", "다시 열어도 남아 있다"))
    ST.update_job(jid, raw="앱 고치기", need="code")
    j = run(jid, Play(make, look))
    check("끝났고 원본에 합쳐졌다", j["status"] == "done" and head(R + "/app.txt") == "3판", [j["status"], j["error"], head(R + "/app.txt"), j["result_text"][-300:]])
    check("더 나빠진 둘째 판에서 만든 파일은 다음 판에 남지 않는다", ("2판", True) in old and ("3판", False) in old and not os.path.exists(R + "/새것.txt"), old)
    check("원본 기록에는 이 일의 커밋이 하나와 합친 것 하나만 남는다", len(git(R, "log", "--format=%h").split()) == 3, git(R, "log", "--format=%s", "--graph"))
    check("보는 AI 에게 자리를 알려 준다", all("/sites/%d/App" % jid in c["prompt"] for c in looks()))

    # 합치려는 사이 원본의 같은 줄이 바뀌었다
    def make2(c):
        if closing(c):
            if c["n"] == 2:
                head(R + "/app.txt", "다른 일이 바꿈")
                git(R, "commit", "-qam", "다른 일")
            return "다 됐어요." + END
        site = worksite.open_site(R, jid)["dir"]
        if "각자 자리" in c["prompt"]:
            git(site, "merge", "-X", "ours", "main")
            with open(site + "/app.txt", "a") as f:
                f.write("둘 다 살림\n")
            git(site, "commit", "-qam", "풀었어요")
            return {"text": "겹친 곳을 풀었어요.", "tools": [("Edit", {"file_path": site + "/app.txt"}, "ok")]}
        head(site + "/app.txt", "합계도 보임")
        return {"text": "만들었어요.", "tools": [("Edit", {"file_path": site + "/app.txt"}, "ok")]}
    jid = add()
    ST.update_job(jid, raw="앱 고치기", need="code")
    j = run(jid, Play(make2))
    check("합치다 막히면 풀고, 다시 직접 확인한 뒤 합친다", j["status"] == "done" and "둘 다 살림" in open(R + "/app.txt").read() and did(jid)[-3:] == ["merge", "look", "finish"],
          [j["status"], j["error"], did(jid), open(R + "/app.txt").read()[:60], j["result_text"][-300:]])


def s_model():
    """고른 모델만 한도에 닿으면 같은 회사의 다른 센 모델로"""
    def make(c):
        if c["model"] == "fable":
            return {"ok": False, "text": "You've hit your Fable limit · resets Dec 30", "fail": "limit"}
        return "다 됐어요." + END if closing(c) else {"text": "만들었어요.", "tools": [write("model", "1판")]}
    jid = add()
    ST.update_job(jid, want="claude:fable")
    j = run(jid, Play(make))
    check("Opus 가 이어받아 끝냈다", j["status"] == "done" and [c["model"] for c in makes()][:2] == ["fable", "opus"], [j["status"], j["error"], [(c["eng"], c["model"]) for c in makes()]])


def s_want():
    """고른 AI 가 한도에 닿으면 다른 회사로 바꾸지 않고 쉬었다가 잇는다"""
    def make(c):
        if c["n"] == 1:
            return {"ok": False, "text": "You've hit your limit · resets 11pm", "fail": "limit"}
        return "다 됐어요." + END if closing(c) else {"text": "만들었어요.", "tools": [write("want", "1판")]}
    global PLAY
    jid = add()
    ST.update_job(jid, want="claude:opus")
    PLAY = play = Play(make)
    W._dispatch()
    j = quiet(jid)
    p = finish.public(ST, jid)
    check("쉬는 중이고, 언제 다시 할지 안다", j["status"] == "queued" and (p["state"] == "rest" or jid in W.resting or W._rested(j)) and {c["eng"] for c in makes()} == {"claude"}, [j["status"], j["error"], p["state"], [(c["eng"], c["model"]) for c in makes()]])
    W._dispatch()
    time.sleep(0.1)
    check("쉬는 동안 다시 부르지 않는다", len(makes()) == 1 and jid not in W.active, len(makes()))
    W.cool, W.mcool, W.resting = {}, {}, {}
    W.paused_until = 0
    ST.set("engine_cool", {})
    jobctl_free(jid)
    j = run(jid, play)
    check("풀리면 같은 AI 로 이어 끝낸다", j["status"] == "done" and {c["eng"] for c in makes()} == {"claude"}, [j["status"], j["error"], [(c["eng"], c["model"]) for c in makes()]])


def jobctl_free(jid):
    """기다리던 때가 된 것으로."""
    h = jobctl.of(ST.job(jid))
    if h:
        ST.update_job(jid, hold=json.dumps(dict(h, until=time.time() - 1)))


def s_login():
    """로그인이 풀렸으면 할 일을 알리고, 되면 저절로 잇는다"""
    ok = []

    def make(c):
        if not ok:
            return {"ok": False, "text": "", "fail": "login", "stderr": "Please run /login"}
        return "다 됐어요." + END if closing(c) else {"text": "만들었어요.", "tools": [write("login", "1판")]}
    global PLAY
    jid = add()
    ST.update_job(jid, want="claude:opus")
    PLAY = play = Play(make)
    W._dispatch()
    j = quiet(jid)
    asks = ST.q("SELECT * FROM asks WHERE job_id=?", (jid,))
    check("사용자가 하실 일로 멈추고 까닭을 말한다", j["status"] == "queued" and finish.public(ST, jid)["state"] == "you" and "로그인" in finish.public(ST, jid)["say"], [j["status"], j["error"], j["hold"], finish.public(ST, jid)])
    check("Mac 에서 할 일 카드가 하나 있다", len(asks) == 1, [dict(a) for a in asks])
    ok.append(1)
    import detect
    was = detect.state
    detect.state = lambda: {"at": "9999", "tools": [{"id": "claude", "state": "ready"}]}
    try:
        jobctl_free(jid)
        j = run(jid, play)
    finally:
        detect.state = was
    check("로그인하면 저절로 이어 끝낸다", j["status"] == "done", [j["status"], j["error"], j["hold"]])


def s_share():
    """대화에 남겨 둘 몫까지 왔으면 확인과 고치기를 쉬고, 이어서 하기를 누르면 끝까지 쓴다"""
    def make(c):
        return "다 됐어요." + END if closing(c) else {"text": "%d판" % c["n"], "tools": [write("share", "%d판" % c["n"])]}

    def look(c):
        return {"bad": (2,)} if read("share") == "1판" else {}
    global PLAY
    json.dump(dict(CONF, roles={k: ["claude"] for k in CONF["roles"]}), open(T + "/data/config.json", "w"))
    config.reload()
    try:
        ST.set(usage.limit_key("five", "claude"), {"pct": 85, "reset": time.time() + 3000, "at": time.time()})
        jid = add()
        PLAY = play = Play(make, look)
        W._dispatch()
        j = quiet(jid)
        p = finish.public(ST, jid)
        check("만들기는 했고 확인 앞에서 쉰다", j["status"] == "queued" and did(jid) in (["make", "plan", "look"], ["make", "look"]) and p["state"] == "rest" and p["acts"][0]["id"] == "resume", [j["status"], did(jid), p])
        jobctl.resume(ST, W, jid)
        j = run(jid, play)
        check("이어서 하기를 누르면 몫을 쓰며 끝까지 한다", j["status"] == "done", [j["status"], j["error"], j["hold"], did(jid)])
    finally:
        ST.set(usage.limit_key("five", "claude"), {})
        json.dump(CONF, open(T + "/data/config.json", "w"))
        config.reload()


def s_amend():
    """하는 중에 하신 말씀"""
    def make(c):
        if closing(c):
            return "다 됐어요." + END
        if c["n"] == 1:
            wait_for(lambda: c["run"].dead.is_set(), 10)
            return {"ok": False, "text": "", "fail": "other"}
        return {"text": "%d판" % c["n"], "tools": [write("amend", "%d판" % c["n"])]}
    global PLAY
    jid = add()
    PLAY = play = Play(make)
    W._dispatch()
    wait_for(makes)
    jobctl.change(ST, W, jid, "합계도 보여 줘")
    j = run(jid, play)
    check("끊고, 새 말씀까지 기준에 넣어 끝낸다", j["status"] == "done" and any("합계도 보여 줘" in str(e.get("text")) for e in log(jid) if e["t"] == "say") and any("합계도 보여 줘" in str(crits(c)) for c in looks()), [j["status"], j["error"], did(jid)])
    check("만들던 것을 되풀이해 시키지 않는다", len([c for c in makes() if not closing(c)]) == 2 and "합계도 보여 줘" in makes()[1]["prompt"], [c["prompt"][:200] for c in makes()])


def s_cancel():
    """그만두기"""
    global PLAY

    def look(c):
        wait_for(lambda: c["run"].dead.is_set(), 10)
        return {"ok": False, "text": "", "fail": "other"}
    jid = add()
    PLAY = Play(lambda c: {"text": "만들었어요.", "tools": [write("cancel", "1판")]}, look)
    W._dispatch()
    wait_for(lambda: len(looks()) == 2)
    W.cancel(jid)
    j = quiet(jid)
    W._dispatch()
    time.sleep(0.1)
    check("함께 보던 AI 둘까지 끊고 그만둔다", j["status"] == "canceled" and jid not in W.active and len(PLAY.calls) <= 4 and all(c["run"].dead.is_set() for c in looks()), [j["status"], kinds()])


def s_late():
    """"7시까지"처럼 말씀하신 때가 되면 지금 결과로 마친다"""
    global PLAY

    def make(c):
        if closing(c):
            return "여기까지 됐어요." + END
        if c["n"] > 1:
            wait_for(lambda: c["run"].dead.is_set(), 10)
            return {"ok": False, "text": "", "fail": "other"}
        return {"text": "만들었어요.", "tools": [write("late", "1판")]}
    jid = add("7시까지 장바구니 만들어 줘")
    PLAY = Play(make, lambda c: {"bad": (2,)})
    W._dispatch()
    wait_for(lambda: len(makes()) == 2)
    b = finish.book(ST, jid)
    b.until = time.time() - 1
    check("때가 되면 마친다", finish.late(W, jid))
    j = quiet(jid)
    check("그때까지 나온 결과로 끝났다", j["status"] == "done" and finish.public(ST, jid)["state"] == "enough" and read("late") == "1판", [j["status"], finish.public(ST, jid)["state"]])


def s_two():
    """완주 둘이 함께 돌면 램이 넉넉할 때는 함께, 모자랄 때는 한 번에 하나씩 확인한다"""
    global PLAY
    now, most = [], []

    def look(c):
        job = re.search(r"box-(\d+)", c["cwd"]).group(1)
        now.append(job)
        if RAM == "ok":
            wait_for(lambda: len(set(now)) > 1, 5)
        most.append((len(set(now)), len(now)))
        time.sleep(0.1)
        now.remove(job)
        return {}

    def make(c):
        if closing(c):
            return "다 됐어요." + END
        n = "1" if "첫째" in c["prompt"] else "2"
        return {"text": "만들었어요.", "tools": [write("two" + n, "1판")]}
    was = W._ram
    for RAM in ("ok", "warn"):
        W._ram = lambda: (RAM, None)
        a, b = add("첫째 화면 만들어 줘"), add("둘째 화면 만들어 줘")
        PLAY, most[:] = Play(make, look), []
        for x in (a, b):
            W.launch(x, "claude")
        done = wait_for(lambda: all(ST.job(x)["status"] == "done" for x in (a, b)), 20)
        check({"ok": "램이 넉넉하면 두 일을 함께 본다", "warn": "모자라면 한 번에 한 일, 한 명씩"}[RAM], done and len(most) == 4 and (max(most)[0] == 2 if RAM == "ok" else max(most) == (1, 1)), [did(a), did(b), most])
    W._ram = was


def s_small():
    """센 AI 가 하나도 없으면"""
    was = {n: engines.get(n).models for n in MODELS}
    for n in MODELS:
        weak = [m for m in MODELS[n] if not worker.route.finishes(m)]
        engines.get(n).models = engines.get(n).routing_models = lambda *a, v=weak, **k: list(v)
    try:
        jid = add()
        j = run(jid, Play(lambda c: "만들었어요." + END))
        check("보통 일로 하고 그렇다고 알린다", j["status"] == "done" and not log(jid) and "보통 일로 해요" in json.dumps(j["notes"], ensure_ascii=False), [j["status"], j["error"], len(log(jid)), j["notes"]])
    finally:
        for n, f in was.items():
            engines.get(n).models = engines.get(n).routing_models = f


def s_shake():
    """아무 때나 끊기고, 멈추고, 꺼지고, 말씀이 바뀌어도 (FINISH_SHAKE=번수, FINISH_SEED=첫 씨앗)"""
    n, first = int(os.environ.get("FINISH_SHAKE") or 12), int(os.environ.get("FINISH_SEED") or 1)
    ends, odd = {}, []
    for seed in range(first, first + n):
        end, bad = shake(seed)
        ends[end] = ends.get(end, 0) + 1
        odd += ["씨앗 %d: %s" % (seed, b) for b in bad]
    check("%d번 모두 끝맺었고 어긋난 것이 없다 (%s)" % (n, ", ".join("%s %d" % x for x in sorted(ends.items()))), not odd, "\n".join(odd[:12]))


def shake(seed):
    """지어낸 일 하나를 마구 흔든다. 파일에는 지금 되는 기준의 번호가 적혀 있어, 무엇이 정말 되는지 시험은 안다. → (끝, 어긋난 것)"""
    global PLAY
    rnd, bad, db, name = random.Random(seed), [], "shake%d" % seed, "shake%d" % seed
    fresh(db)
    W.cool, W.mcool, W.resting = {}, {}, {}
    all_ = ["기준%d 이 된다" % k for k in range(rnd.randint(1, 4))]
    luck, blind = rnd.choice((0.25, 0.6, 0.9)), rnd.choice((0, 0.05, 0.15))

    def trouble(c):
        time.sleep(rnd.random() * 0.01)
        x = rnd.random()
        if x < 0.03:
            return {"ok": False, "text": "", "fail": "other", "stderr": "socket hang up"}
        if x < 0.06:
            return {"ok": False, "text": "", "fail": "other", "stderr": "panic"}
        if x < 0.08:
            return {"ok": False, "text": "You've hit your limit · resets 11pm", "fail": "limit"}
        if x < 0.09:
            return {"text": ""}
        if x < 0.10:
            return {"text": "해 볼게요", "tools": [("Bash", {"command": "make"}, "실패")] * 6}

    def now():
        return set((read(name) or "").split())

    def make(c):
        if closing(c):
            if rnd.random() < 0.1:
                write(name, "답만 쓰라 했는데 고침")
            return trouble(c) or "다 됐어요." + END
        if rnd.random() < 0.05:
            write(name, "쓰다 만 것")
        got = trouble(c)
        if got:
            return got
        have, want = now(), {t.split()[0] for t in re.findall(r"^\d+\. (기준\d.*)$", c["prompt"], re.M)}
        if "가장" in c["prompt"] and rnd.random() < 0.05:
            return {"text": "고친 것: 없음"}
        have = (have | {x for x in want if rnd.random() < luck}) - {x for x in have if rnd.random() < 0.08}
        return {"text": "했어요 %d" % c["n"], "tools": [write(name, " ".join(sorted(have)))]}

    def look(c):
        got = trouble(c)
        if got:
            return got
        have, out = now(), {}
        for k, t in crits(c).items():
            true = t.split()[0] in have if t.startswith("기준") else True
            if rnd.random() < blind:
                true = not true
            if not true:
                out[k] = "해 보니 안 돼요"
        return {"bad": out, "unsure": [k for k in crits(c) if rnd.random() < 0.02], "better": ["더 크게"] if rnd.random() < 0.1 else ()}

    jid = add(checks=all_)
    PLAY = play = Play(make, look, lambda c: '{"add": [{"text": "기준%d 이 된다", "kind": "eye"}], "until": null}' % (7 + seed % 2))
    t0, said, pressed_ = time.time(), 0, 0
    while time.time() - t0 < 40:
        W._dispatch()
        for _ in range(rnd.randint(1, 12)):
            if jid in W.active:
                time.sleep(0.01)
        j, x = ST.job(jid), rnd.random()
        if j["status"] not in ("queued", "running"):
            break
        with_ver = finish.book(ST, jid).t["ver"] if ST.q("SELECT 1 FROM finish_log WHERE job_id=?", (jid,)) else 0
        try:
            if x < 0.06:
                jobctl.pause(ST, W, jid)
                quiet(jid)
                W._dispatch()
                if jid in W.active or ST.job(jid)["status"] == "queued" and not jobctl.yours(ST.job(jid)):
                    bad.append("멈춘 일이 저절로 움직임 %s" % ST.job(jid)["hold"])
            elif x < 0.10 and said < 2:
                said += 1
                jobctl.change(ST, W, jid, "기준%d 도 되게 해 줘" % (4 + said))
            elif x < 0.12 and with_ver:
                finish.enough(ST, W, jid)
            elif x < 0.20:
                reboot(db, clean=x < 0.16)
            elif x < 0.5:
                W.cool, W.mcool, W.resting, W.paused_until = {}, {}, {}, 0
                jobctl_free(jid)
            if jobctl.yours(ST.job(jid)) and jid not in W.active:
                pressed_ += 1
                jobctl.resume(ST, W, jid)
        except (ValueError, KeyError):
            pass
        PLAY = play
    j = quiet(jid)
    b, live = finish.Book(ST, jid), finish.book(ST, jid)
    if j["status"] != "done":
        return j["status"], bad + ["끝맺지 못함: %s %s %s %s" % (j["status"], j["error"], j["hold"], did(jid)[-6:])]
    p = finish.public(ST, jid)
    if b.t != live.t:
        bad.append("기록을 다시 읽으면 표가 다름")
    if finish.snap(W, jid) != b.made[b.t["ver"]]["snap"]:
        bad.append("파일이 확인한 판과 다름: %s" % read(name))
    if p["state"] == "done" and any(r["mark"] != "pass" or not r["how"] for r in p["rows"]):
        bad.append("통과하지 않은 기준이 있는데 끝: %s" % p["rows"])
    if p["state"] == "done" and not blind and not {t.split()[0] for t in b.text.values() if t.startswith("기준")} <= now():
        bad.append("안 된 것이 있는데 끝: %s / %s" % (now(), b.text))
    if set(x for l in b.looks for x in l["who"]) & set(b.t["makers"]):
        bad.append("만든 대화가 확인함")
    if "요약:" not in j["result_text"]:
        bad.append("끝맺는 줄이 없음")
    if len(play.calls) > 70 * (1 + said + pressed_):
        bad.append("AI 를 %d번 부름" % len(play.calls))
    return p["state"], bad


def reboot(db, clean=True):
    """plop 을 껐다 켠다. clean 이 거짓이면 전기가 나간 것처럼: 끄기 전에 아무것도 적지 못한다."""
    here = T + "/data/%s.db" % db
    if clean:
        W._kill_for_restart()
        wait_for(lambda: not W.active, 10)
    else:
        copy = sqlite3.connect(here + ".cut")
        with ST.lock:
            sqlite3.connect(here).backup(copy)
        copy.close()
        W._kill_for_restart()
        wait_for(lambda: not W.active, 10)
        for x in ("", "-wal", "-shm"):
            if os.path.exists(here + x):
                os.remove(here + x)
        os.rename(here + ".cut", here)
    fresh(db)


if __name__ == "__main__":
    fresh()
    want = sys.argv[1:]
    for name, fn in [(k[2:], v) for k, v in list(globals().items()) if k.startswith("s_")]:
        if want and name not in want:
            continue
        at = time.time()
        print("%s: %s" % (name, fn.__doc__))
        W.cool, W.mcool, W.resting = {}, {}, {}
        try:
            fn()
        except BaseException as e:  # noqa: BLE001
            import traceback
            traceback.print_exc()
            check("%s 가 오류 없이 끝난다" % name, False, repr(e))
        print("   %.1f초" % (time.time() - at))
    print("통과 %d, 실패 %d" % (check.n, len(check.bad)), check.bad)
    os._exit(bool(check.bad))
