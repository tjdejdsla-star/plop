"""route 의 비교할 표(gold.json)를 만든다: 지어낸 부탁을 파이썬 판에 직접 물어 [부탁, 답] 을 적는다.
쓰는 법: python3 gold.py <server 폴더> <개수> <씨앗> > gold.json"""
import functools, json, operator, os, random, sys, tempfile

server, count, seed = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
home = tempfile.mkdtemp()
os.makedirs(home + "/data")
for k in ("HUB", "PLOP"):
    os.environ.update({k + "_DATA": home + "/data", k + "_WORK_DIR": home, k + "_PROBE": "0", k + "_CARDS": os.path.join(server, "cards.json")})
sys.path.insert(0, server)
import alloc, config, model_harness as harness, route  # noqa: E402

route.sum = lambda xs: functools.reduce(operator.add, xs, 0)   # 파이썬 3.12 부터는 소수를 다르게 더해, 꼭 0.2 차이인 부탁의 까닭이 Mac(3.9)과 달라진다

GEMINI = ["gemini-4-hydrogen-low", "gemini-4-neon-medium", "gemini-4-neon-high", "gemini-4-neon-xhigh", "gemini-4-carbon-low", "gemini-4-carbon-medium", "gemini-4-carbon-high"]
AIS = {"claude": ("Claude", "claude_code", "subscription", ["fable", "opus", "sonnet", "haiku"]), "gemini": ("Gemini", "agy", "subscription", GEMINI),
       "codex": ("Codex", "codex", "subscription", ["gpt-6.3-astra", "gpt-6.2-sol", "gpt-6-luna"]),
       "local": ("로컬 모델", "openai", "local", ["qwen3-26b"]), "key": ("열쇠 AI", "openai", "key", ["big-large"])}


class Eng:
    conf = {}

    def __init__(self, name):
        self.name, (self.label, self.type, self.auth, self.ids) = name, AIS[name]

    def models(self):
        return self.ids


class Owner:   # 저장소도 쉬는 모델도 없는 일꾼
    def _mcooled(self, *_):
        return False


def answer(c):
    role = c.get("role", "work")
    config.save({"route": {k: c[k] for k in ("save", "mode") if k in c}})
    harness._ranked = None
    engs = [Eng(n) for n in c["ais"]]
    uses = c["uses"].split(",") if c.get("uses") else []
    req = route.request(c["text"], role=role, need=c.get("need"), size=c.get("size"), level=c.get("level"), uses=uses)
    req.update(role=role, stuck=bool(c.get("stuck")), redo=c.get("redo", 0), quick=bool(c.get("quick")))
    if c.get("pace"):
        req["pace"] = {n: {"state": s, "pct": p, "name": w} for n, (s, p, w) in c["pace"].items()}
    tabs = {route._kind(e): route.alloc_table(e) for e in map(Eng, AIS)}
    req["hist"] = alloc.stats([{"kind": k, "need": n, "feel": f, "lv": lv, "step": s, "marks": m} for k, n, f, lv, s, m, times in c.get("hist", []) for _ in range(times)],
                              {k: {kk: v for kk, v in t.items() if kk != "since"} for k, t in tabs.items() if t})
    cands, scores = harness.choose_models([(e, "") for e in engs], req, route, Owner())
    if not cands:
        return None
    learned = {tuple(k.split("|")) if k.split("|")[1] else (k.split("|")[0], None): v for k, v in c.get("learned", {}).items()}
    order, pick = route.rank(cands, dict(req, by=req.get("by")), used=c.get("used", {}), learned=learned, load=c.get("load"), adjustments=scores)
    first, model = order[0]
    asked = c.get("effort") or ""
    model = route.apply_effort_model(first, model, asked)
    d = route.detail(pick, first, model, req.get("level"), role, asked, req)
    return {"order": ["%s:%s" % (e.name, m) for e, m in order], "why": d["why"], "by": d["by"], "effort": d.get("effort", ""), "how": d.get("how", ""), "model": d.get("model", ""),
            "model_label": d.get("model_label", ""), "need": d.get("need", ""), "step": [d["alloc"]["step"], d["alloc"]["base"]] if d.get("alloc") else None}


def made(r):
    """지어낸 부탁 하나."""
    maybe = lambda p, f: f() if r.random() < p else None
    names = list(AIS)
    c = {"text": r.choice(["포스터 이미지 만들어 줘", "안녕", "로그인 버그 고쳐 줘", "요즘 노트북 가격 비교해 줘", "이 문장 번역해 줘", "이 보고서 읽고 요약해 줘", "안내문 써 줘", "바탕화면 파일 정리해 줘",
                           "이사 계획을 따져 봐 줘", "이거 뭐야\n\n[첨부]\n- 사진: a.png", "들어 봐\n\n[첨부]\n- 음성: b.m4a\n  받아쓴 글: 없음", "https://example.com 봐 줘"]),
         "role": r.choice(["work"] * 4 + ["talk"] * 2 + ["plan"]), "ais": r.sample(names, r.randint(1, 5)),
         "need": maybe(.6, lambda: r.choice(["research", "longread", "media", "code", "write", "files", "think", "simple"])), "level": maybe(.7, lambda: r.choice(["easy", "normal", "hard"])),
         "size": maybe(.6, lambda: r.choice(["light", "normal", "heavy"])), "uses": maybe(.4, lambda: ",".join(sorted(r.sample(["web", "see", "hear", "long", "feel", "risk"], r.randint(1, 2))))),
         "stuck": maybe(.1, lambda: True), "quick": maybe(.1, lambda: True), "redo": maybe(.15, lambda: r.randint(1, 3)), "save": maybe(.3, lambda: r.choice(["quality", "balance", "save"])),
         "mode": maybe(.05, lambda: "order"), "effort": maybe(.12, lambda: r.choice(["low", "medium", "high", "xhigh", "max"])),
         "pace": maybe(.4, lambda: {n: [r.choice(["tight", "crit", "reserve"]), r.choice([30, 60, 93, 98]), r.choice(["5시간", "이번 주"])] for n in r.sample(names[:3], r.randint(1, 2))}),
         "used": maybe(.2, lambda: {n: r.choice([20, 85, 95]) for n in r.sample(names[:3], r.randint(1, 2))}),
         "load": maybe(.2, lambda: {n: r.choice([0, .3, .7]) for n in r.sample(names[:3], 2)}),
         "learned": maybe(.2, lambda: {"%s|%s" % (r.choice(names), r.choice(["", "code", "think", "write"])): r.choice([-1.2, -.4, .5, 1.1])}),
         "hist": maybe(.25, lambda: [[r.choice(["claude_code", "agy", "codex"]), r.choice(["code", "think", "write", "research"]), r.randint(0, 1), r.randint(2, 4), r.randint(0, 4), r.choice(["done", "done,down"]), r.choice([4, 9])]
                                     for _ in range(3)])}
    return {k: v for k, v in c.items() if v is not None}


def main():
    r, out = random.Random(seed), []
    while len(out) < count:
        c = made(r)
        got = answer(c)
        if got:
            out.append([c, got])
    json.dump(out, sys.stdout, ensure_ascii=False, separators=(",", ":"))


main()
