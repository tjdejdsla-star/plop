#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Mac 에서 진짜 Gemini 가 유튜브 영상을 직접 보고 답하는지 한 번만 확인한다. 기본은 내려받아 파일로 보고 바로 지우는 길(1.13.2), 설정에 따라 Gemini API 나 hear 카드가 있는 AI. 돌고 있는 plop 은 건드리지 않는다.
결과는 data-verify/검증-던지기.md 에 적는다. Claude 는 부르지 않는다. 보내는 것은 공개 영상 주소와 보는 방법(watch.md)뿐이다. 지우는 것은 없다.
  python3 tests/verify_drop_real.py [유튜브 주소]

보는 것: 답 첫 줄이 "보지 못했다"로 시작하지 않는가, 분:초 대목이 적혀 있는가, 화면이나 소리에서만 알 수 있는 말이 있는가."""
import os, re, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, PLOP)
os.environ.setdefault("PLOP_DATA", os.path.join(PLOP, "data"))   # 설정(data/config.json)만 읽는다
import config, engines, route, dropin, worker  # noqa: E402
from engines.base import Req  # noqa: E402

URL = next((a for a in sys.argv[1:] if a.startswith("http")), "https://www.youtube.com/watch?v=jNQXAC9IVRw")   # 19초짜리 공개 영상(동물원 코끼리 앞)
OUT_DIR = os.path.join(PLOP, "data-verify")
os.makedirs(OUT_DIR, exist_ok=True)
OUT = os.path.join(OUT_DIR, "검증-던지기.md")
L = []


def say(s=""):
    print(s, flush=True)
    L.append(s)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("\n".join(L) + "\n")


say("# 던지기 진짜 확인 %s" % time.strftime("%Y-%m-%d %H:%M"))
say("- 주소: %s" % URL)
it = dropin.classify(URL)
s = dropin.settings()
mode = "dl" if dropin.dl_ready(s) else ("api" if dropin.api_ready(s) else "engine")
say("- 보는 길: %s (설정 youtube=%s, 내려받기 도구 %s)" % ({"dl": "내려받아 파일로 보고 지우기", "api": "Gemini API", "engine": "hear 카드가 있는 AI 에게 주소만"}[mode],
                                                s["youtube"], dropin.dl_bin(s) or "없음"))
started = time.time()
if mode == "dl":
    r = dropin.dl_watch(it, s=s)
    ans, ok_run, who = (r.get("text") or "").strip(), bool(r["ok"]), "%s(%s), 내려받은 영상은 지움" % (r.get("label"), r.get("engine"))
    fail = r.get("fail") and "%s %s" % (r.get("fail"), r.get("error") or "")
    left = os.listdir(os.path.join(worker.DATA, "drops", "tmp")) if os.path.isdir(os.path.join(worker.DATA, "drops", "tmp")) else []
    say("- 남은 임시 파일: %s" % (", ".join(left) or "없음"))
elif mode == "api":
    r = dropin.api_watch(it, s=s)
    ans, ok_run, who = (r.get("text") or "").strip(), bool(r["ok"]), "%s, 모델 %s" % (dropin.API_LABEL, r.get("model"))
    fail = r.get("fail") and "%s %s" % (r.get("fail"), r.get("error") or "")
else:
    seers = [e for e in (engines.get(n) for n in engines.confs()) if e and e.available() and route.card(e, "").get("hear") is True]
    if not seers:
        say("- 결과: 확인 못 함 (API 열쇠도, 영상을 받을 수 있는 AI 도 없음)")
        raise SystemExit(1)
    eng = seers[0]
    system = worker.read_prompt("talk.md").replace("{status}", "- (확인용이라 현황 없음)") + dropin.system(dropin.look(URL), worker.read_prompt("drop.md"), route.card(eng, ""))
    run = eng.start(Req("talk", "[받은 말]\n" + URL, system=system, cwd=worker.WORK_DIR, tools="read", stream=True, timeout=420,
                        data_dir=worker.DATA, here=PLOP))
    text, result = "", None
    for ev in run.events():
        if ev["t"] == "delta":
            text += ev["text"]
        elif ev["t"] == "result":
            result = ev
    result = result or {"ok": False, "text": ""}
    ans, ok_run, who, fail = (result.get("text") or text or "").strip(), bool(result.get("ok")), "%s(%s)" % (eng.label, eng.name), result.get("fail")
sec = time.time() - started
say("- 맡은 곳: %s, 걸린 시간 %.0f초, 성공 %s%s" % (who, sec, ok_run, (" (%s)" % fail) if fail else ""))
first = ans.splitlines()[0] if ans else ""
blind = first.startswith("못 봄") or bool(re.search(r"보지\s*못|볼\s*수\s*없|직접\s*보지|설명\s*글만|열리지\s*않|cannot (watch|view)|unable to", first, re.I))
stamps = re.findall(r"\b\d{1,2}:\d{2}\b", ans)
say("- 첫 줄: %s" % first[:200])
say("- 분:초 대목 %d곳, 못 봤다는 말 %s" % (len(stamps), "있음" if blind else "없음"))
say("")
say("## 받은 답")
say(ans[:4000] or "(빈 답)")
say("")
ok = ok_run and not blind and len(stamps) >= 2
say("- 결과: %s" % ("통과 (영상을 직접 본 답)" if ok else "확인 필요 (위 답을 사람이 읽어 볼 것)"))
raise SystemExit(0 if ok else 2)
