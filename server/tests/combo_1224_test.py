#!/usr/bin/env python3
"""연결한 AI 의 조합마다의 분배 (2026-12-24): Claude·Gemini·Codex 를 셋 다, 둘씩, 하나씩, 내 컴퓨터의 AI 만 이은 사람 모두에게
일의 모습마다 알맞은 AI 와 모델·노력이 있어야 한다. 하나가 한도로 쉬면 그 AI 없이 이은 사람과 같아야 하고, 이은 차례로 답이 달라지면 안 된다.
AI 는 부르지 않는다."""
import itertools, json, os, subprocess, sys, tempfile, time
from types import SimpleNamespace as NS
from _tools import Check

HERE = os.path.dirname(os.path.abspath(__file__))
T = os.path.realpath(tempfile.mkdtemp(prefix="plopcombo-"))
os.environ.update(PLOP_DATA=T, PLOP_CONFIG=T + "/config.json", PLOP_WORK_DIR=T, PLOP_PROBE="0", PLOP_RAM_GATE="0", PLOP_SELF_RESTART="0", PLOP_CARDS=os.path.dirname(HERE) + "/cards.json")
json.dump({}, open(T + "/config.json", "w"))
sys.path.insert(0, os.path.dirname(HERE))
import config, detect, engines, i18n, jobsbox, route, store, verify, worker  # noqa: E402
jobsbox._CAGE[:] = [True]   # 시험이 이미 샌드박스 안에서 돌면 겹쳐 가둘 수 없어 못 가둔다고 나온다
from engines import acp  # noqa: E402

check = Check(stop=False)
NAME = {"C": "claude", "G": "gemini", "X": "codex", "L": "local"}
SHORT = {v: k for k, v in NAME.items()}
MODELS = {"claude": ["fable", "opus", "sonnet", "haiku"],
          "gemini": ["gemini-4-%s-%s" % (f, e) for f in ("neon", "carbon", "hydrogen") for e in ("medium", "low", "high", "xhigh") if (f, e) != ("carbon", "xhigh")],
          "codex": ["gpt-6.3-astra", "gpt-6.2-sol", "gpt-6.1-terra"], "local": ["google/gemma-4-26b-a4b"]}
COMBOS = "CGX CG CX GX C G X".split()
# 일의 모습: (종류, 난이도, 크기, 표시) → 위 조합 차례대로 맡을 AI
WANT = {
    ("simple", "easy", "light", "", "quick"): "GGCGCGX", ("simple", "easy", "light", ""): "GGCGCGX",
    ("code", "easy", "light", ""): "CCCXCGX", ("code", "normal", "light", ""): "CCCXCGX", ("code", "normal", "heavy", ""): "CCCXCGX", ("code", "hard", "light", ""): "CCCXCGX",
    ("code", "hard", "heavy", ""): "CCCXCGX", ("code", "normal", "light", "feel"): "CCCXCGX", ("code", "normal", "light", "risk"): "CCCXCGX",
    ("think", "easy", "light", ""): "GGCGCGX", ("think", "normal", "light", ""): "CCCGCGX", ("think", "hard", "light", ""): "CCCGCGX", ("think", "hard", "heavy", ""): "CCCXCGX",
    ("write", "easy", "light", ""): "CCCGCGX", ("write", "normal", "light", ""): "CCCGCGX", ("write", "hard", "light", ""): "CCCGCGX",
    ("research", "easy", "light", ""): "GGCGCGX", ("research", "normal", "light", ""): "GGCGCGX", ("research", "hard", "heavy", ""): "CCCGCGX",
    ("files", "easy", "light", ""): "CCCGCGX", ("files", "normal", "light", ""): "CCCGCGX", ("files", "normal", "heavy", ""): "CCCXCGX",
    ("media", "normal", "light", "see"): "GGXGCGX", ("media", "normal", "light", "hear"): "GGXGCGX", ("media", "normal", "heavy", "hear"): "GGXGCGX",
    ("longread", "normal", "light", "long"): "GGCGCGX", (None, "normal", "light", ""): "GGCGCGX", (None, "normal", "heavy", ""): "CCCXCGX"}
# 하나만 이은 사람의 모델과 노력 (조합이 달라도 같은 AI 면 같다)
LINE = {("simple", "easy", "light", "", "quick"): {"C": "sonnet low", "G": "hydrogen-low", "X": "sol low"}, ("code", "easy", "light", ""): {"C": "sonnet medium", "G": "hydrogen-low", "X": "sol medium"},
        ("code", "normal", "light", ""): {"C": "opus high", "G": "neon-medium", "X": "astra high"}, ("code", "hard", "heavy", ""): {"C": "opus xhigh", "G": "neon-xhigh", "X": "astra xhigh"},
        ("think", "normal", "light", ""): {"C": "opus high", "G": "neon-high", "X": "astra high"}, ("research", "normal", "light", ""): {"C": "opus high", "G": "carbon-medium", "X": "astra high"}}


def plop(names, down="", order=None, pace=None):
    """names 를 이은 사람의 plop. down 은 한도로 쉬는 AI, order 는 이은 차례, pace 는 한도를 쓰는 빠르기."""
    roles = detect.roles_for({NAME[c] for c in names})
    if order:
        at = [NAME[c] for c in order]
        roles = {k: sorted(v, key=lambda x: at.index(x.split(":")[0]) if x.split(":")[0] in at else 9) for k, v in roles.items()}
    json.dump({"roles": roles, "engines": {"gemini": {"type": "agy"}, "local": {"type": "openai", "model": MODELS["local"][0]}}}, open(T + "/config.json", "w"))
    config.reload()
    for n in list(engines.confs()):
        e = engines.get(n)
        if e is not None:
            e.available = lambda *a, ok=(SHORT.get(n) or "-") in names, **k: ok
            if n in MODELS:
                e.models = e.routing_models = lambda *a, v=MODELS[n], **k: list(v)
    w = worker.Worker.__new__(worker.Worker)
    w.store, w.mcool, w._learn, w._learn_at, w.plop_url = store.Store(T + "/%s.db" % names), {}, None, 0, ""
    w.cool = {NAME[c]: time.time() + 7200 for c in down}
    w._pace = lambda: {n: {"state": (pace or {}).get(SHORT[n], "ok"), "pct": 94, "name": "이번 주"} for n in MODELS}
    w._used, w._load, w._redo_n, w._no_ai = (lambda: {}), (lambda *a, **k: None), (lambda j: 0), (lambda: False)
    return w


def job(shape):
    need, lvl, size, uses = shape[:4]
    return dict({k: None for k in ("entry_id", "want", "followup", "parent", "session_id", "effort", "engine", "model", "after")}, id=1, raw="", title="", topic="", need=need, lvl=lvl, size=size,
                uses=uses, kind=shape[4] if len(shape) > 4 else None, cat="작업실", redo=0, status="queued", plan=[])


def picks(w):
    out = {}
    for s in WANT:
        order, _, _ = w._choose_job(job(s))
        if order:
            e, m = order[0]
            eff = route.effort_for(e, w._job_req(job(s)).get("level"), m, req=w._job_req(job(s)))
            out[s] = (SHORT[e.name], ("%s %s" % (m, eff or "")).strip())
    return out


print("1. 조합마다")
full = {c: picks(plop(c)) for c in COMBOS}
for i, c in enumerate(COMBOS):
    got = {s: full[c].get(s, "없음")[0] for s in WANT}
    check("%s: 일의 모습 %d가지가 모두 알맞은 AI 로" % (c, len(WANT)), all(got[s] == WANT[s][i] for s in WANT), {s: g for s, g in got.items() if g != WANT[s][i]})
check("같은 AI 가 맡으면 조합이 달라도 모델과 노력이 같다", all(full[c][s][1] == full[full[c][s][0]][s][1] for c in COMBOS for s in WANT))
check("모델과 노력", all(full[c][s][1].endswith(v) for s, row in LINE.items() for c, v in row.items()), {(s, c): full[c][s] for s, row in LINE.items() for c, v in row.items() if not full[c][s][1].endswith(v)})

print("2. 하나가 쉴 때, 이은 차례가 다를 때")
for c in COMBOS[:4]:
    for d in c:
        rest = "".join(x for x in c if x != d)
        got = picks(plop(c, down=d))
        check("%s 에서 %s 가 쉬면 %s 만 이은 사람과 같다" % (c, d, rest), got == full[rest], {s: (got.get(s), full[rest].get(s)) for s in WANT if got.get(s) != full[rest].get(s)})
    diff = {s for p in itertools.permutations(c) for s, v in picks(plop(c, order=p)).items() if v != full[c][s]}
    check("%s: 이은 차례가 달라도 같다" % c, diff <= {(None, "normal", "light", "")}, diff)   # 종류를 모르는 보통 일은 가릴 것이 없어 이은 차례를 따른다

print("3. 내 컴퓨터의 AI 만")
w = plop("L")
got = picks(w)
no = [s for s in WANT if s not in got]
check("찾아봐야 하는 일과 그림을 봐야 하는 일만 못 맡는다", all(s[0] == "research" or "see" in s[3] for s in no) and len(no) == 4, no)
for shape, word in ((("research", "normal", "light", ""), "인터넷을 찾아볼"), (("media", "normal", "light", "see"), "그림을 볼")):
    say = w._missing_text(w._choose_job(job(shape))[1], w._job_req(job(shape)))
    check("못 맡으면 까닭과 할 일을 말한다: " + word, say.startswith(word) and "연결" in say and not i18n.HAN.search(i18n.out(say, "en")), say)

print("4. 직접 돌려 보는 검토")
if os.path.exists("/usr/bin/sandbox-exec"):
    who = lambda c, **k: SHORT.get(getattr(plop(c, **k)._verifier(job(("code", "normal", "light", "")))[0], "name", ""), "없음")
    check("어떤 조합에서도 맡을 AI 가 있다", [who(c) for c in COMBOS] == list("CCCXCGX"), [who(c) for c in COMBOS])
    check("Claude 가 쉬면 다른 AI 가 맡는다", [who("CGX", down="C"), who("CG", down="C")] == ["X", "G"])
    check("Claude 한도가 거의 다 찼으면 양보하고, 혼자면 그대로", [who("CG", pace={"C": "reserve"}), who("C", pace={"C": "reserve"})] == ["G", "C"], who("CG", pace={"C": "reserve"}))
    plop("CGX")
    sbx = {"roots": [T], "cwd": T}
    heads = {n: engines.get(n).cage(NS(sbx=sbx)) for n in ("gemini", "codex")}
    check("Gemini 와 Codex 는 가둔 채 띄운다", all(h[0] == "/usr/bin/sandbox-exec" and "PLOP_CAGE=1" in h and ("/.gemini" if n == "gemini" else "/.codex") in h[2] for n, h in heads.items()), heads)
    check("검토가 아니면 가두지 않는다", engines.get("gemini").cage(NS(sbx=None)) == [] and engines.get("codex").cage(NS()) == [])
    run = lambda c: subprocess.run(jobsbox.cage([T], T) + ["/bin/sh", "-c", c], capture_output=True).returncode
    if run("true") == 0:   # 다른 샌드박스 안에서는 또 칠 수 없다
        out = os.path.join(HERE, "가두기-밖.txt")
        check("상자 안에는 쓰고 밖에는 못 쓴다", run("echo a > '%s/가.txt'" % T) == 0 and run("echo a > '%s'" % out) != 0 and not os.path.exists(out))
a = acp.AcpRun.__new__(acp.AcpRun)
a.req, a.box = NS(tools="full", verify=True, sbx={"roots": [T], "cwd": T}), NS(_path=lambda p: p)
put = lambda p: a._decide({"kind": "edit", "rawInput": {"path": p}, "locations": [{"path": p}]})
check("검토 중에는 제 자리에만 쓴다", put(T + "/t.py")[0] and not put("/Users/me/Work/결과.md")[0] and "고치지 않는다" in put("/Users/me/Work/결과.md")[1], put("/Users/me/Work/결과.md"))
for say in ("Gemini가 결과를 직접 돌려 보며 검토해요(시험·빌드·화면).", "다른 Claude가 결과를 직접 돌려 보며 검토해요(시험·빌드·화면).", "Haiku가 한 일이라, 마지막으로 Gemini가 부탁대로 됐는지·다른 데 이상은 없는지 직접 돌려 보며 확인해요."):
    check("영어로도: " + say[:24], not i18n.HAN.search(i18n.out(say, "en")), i18n.out(say, "en"))

print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad))
sys.exit(bool(check.bad))
