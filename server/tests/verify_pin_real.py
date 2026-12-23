#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Mac 에서 진짜로: 핀터레스트 주소를 로그인 없이 읽고, 그림을 볼 수 있는 AI 가 받아 둔 그림을 직접 보고 답하는지 한 번만 확인한다.
돌고 있는 플롭(서버·일꾼)은 건드리지 않는다. 그림은 진짜 보관 자리(_AI작업실/첨부/핀터레스트/)에 남는다. 결과는 data-verify/검증-핀터레스트.md.
  python3 tests/verify_pin_real.py [핀터레스트 주소] [--engine 이름]

보는 것: 읽기가 되는가, 그림 파일이 받아졌는가, 답 첫 줄이 "못 열었다"가 아닌가, 답이 그림에서만 알 수 있는 것(색·모양)을 말하는가(사람이 읽어 봄)."""
import os, re, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, PLOP)
os.environ.setdefault("PLOP_DATA", os.path.join(PLOP, "data"))
import engines, route, dropin, worker  # noqa: E402
from engines.base import Req  # noqa: E402

URL = next((a for a in sys.argv[1:] if a.startswith("http")), "https://www.pinterest.com/pin/424605071146444013/")
WANT = sys.argv[sys.argv.index("--engine") + 1] if "--engine" in sys.argv else None
OUT_DIR = os.path.join(PLOP, "data-verify")
os.makedirs(OUT_DIR, exist_ok=True)
OUT = os.path.join(OUT_DIR, "검증-핀터레스트.md")
L = []


def say(s=""):
    print(s, flush=True)
    L.append(s)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("\n".join(L) + "\n")


say("# 핀터레스트 진짜 확인 %s" % time.strftime("%Y-%m-%d %H:%M"))
say("- 주소: %s" % URL)
t0 = time.time()
info, err = dropin.pin_read(URL)
if not info:
    say("- 읽기: 실패 (%s)" % err)
    raise SystemExit(1)
files = [f for f in [info.get("file")] + list(info.get("more_files") or []) + [p.get("file") for p in info.get("pins") or []] if f]
say("- 읽기: %.1f초, %s \"%s\", 받아 둔 그림 %d장 (%s)" % (time.time() - t0, info["kind"], info.get("title", "")[:60], len(files), info.get("folder")))
seers = [e for e in (engines.get(n) for n in engines.confs()) if e and e.available() and route.card(e, "").get("see") is True]
if WANT:
    seers = [e for e in seers if e.name == WANT] or seers
if not seers:
    say("- 결과: 확인 못 함 (그림을 볼 수 있는 AI 가 없음)")
    raise SystemExit(1)
eng = seers[0]
drop = dropin.look(URL)
system = worker.read_prompt("talk.md").replace("{status}", "- (확인용이라 현황 없음)") + dropin.system(drop, worker.read_prompt("drop.md"), route.card(eng, ""))
t1 = time.time()
run = eng.start(Req("talk", "[받은 말]\n" + URL, system=system, cwd=worker.WORK_DIR, tools="read", stream=True, timeout=300,
                    data_dir=worker.DATA, here=PLOP))
text, result = "", None
for ev in run.events():
    if ev["t"] == "delta":
        text += ev["text"]
    elif ev["t"] == "result":
        result = ev
result = result or {"ok": False, "text": ""}
ans = (result.get("text") or text or "").strip()
first = ans.splitlines()[0] if ans else ""
blind = bool(re.search(r"열지\s*못|못\s*열|볼\s*수\s*없|보지\s*못|읽지\s*못", first))
say("- 답한 AI: %s(%s), %.0f초, 성공 %s" % (eng.label, eng.name, time.time() - t1, bool(result.get("ok"))))
say("- 첫 줄: %s" % first[:200])
say("")
say("## 받은 답")
say(ans[:4000] or "(빈 답)")
say("")
ok = bool(result.get("ok")) and bool(files) and not blind
say("- 결과: %s" % ("통과 (읽고, 그림을 받아, 보고 답함. 그림을 정말 봤는지는 답을 읽어 확인)" if ok else "확인 필요"))
raise SystemExit(0 if ok else 2)
