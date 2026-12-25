"""대화에서 바로 그림 그리기: 그리기 줄 읽기, 그려 붙이기, 앞 그림 고치기, 붐빔·한도·거절, 지시문. 진짜 AI 는 부르지 않는다(가짜 agy)."""
import json, os, stat, sys, time
from types import SimpleNamespace
from unittest.mock import patch

os.environ["PLOP_TALK_FRONT"] = "1"
from route_eval import build, tmp, worker_mod as wm
from _tools import Check
import config, drawing, engines, mediaout
from engines.agy import Agy

check = Check(stop=False)
home, plan = os.path.join(tmp, "home"), os.path.join(tmp, "plan.json")
fake = os.path.join(tmp, "agy")
with open(fake, "w") as f:   # 부를 때마다 plan 의 첫 줄대로: "ok" 면 그림을 만들고, 아니면 그 글이 오류다
    f.write('''#!%s
import json, os, sys, time
if not sys.argv[1].startswith('--print='): sys.exit()   # 모델 이름 묻기
plan = json.load(open(%r)); step = plan["steps"].pop(0); plan["seen"].append(sys.argv[1:]); json.dump(plan, open(%r, "w"))
say = lambda **m: print(json.dumps(m), flush=True)
cid = "c%%d" %% os.getpid()
say(event="init", conversation_id=cid)
tool = lambda state, **info: say(event="step_update", step_update={"step_type": "tool", "tool_name": "generate_image", "step_index": 1, "state": state, "tool_info": info})
if step == "talk":
    say(event="result", result={"status": "SUCCESS", "response": "This request goes against the safety policy."}); sys.exit()
tool("ACTIVE", parameters={"ImageName": "a"})
if step == "ok":
    d = os.path.expanduser("~/.gemini/antigravity-cli/brain/" + cid); os.makedirs(d)
    open(d + "/a_1.jpg", "wb").write(b"pic%%d" %% len(plan["seen"]))
    tool("DONE"); time.sleep(30)
tool("ERROR", error={"message": step})
say(event="result", result={"status": "SUCCESS", "response": "끝"})
''' % (sys.executable, plan, plan))
os.chmod(fake, os.stat(fake).st_mode | stat.S_IXUSR)


def script(*steps):
    json.dump({"steps": list(steps), "seen": []}, open(plan, "w"))


seen = lambda: json.load(open(plan))["seen"]
eng = Agy("gemini", {"type": "agy", "bin": fake})
eng.bin, eng.available = (lambda: fake), (lambda: True)
real_env = eng.env
eng.env = lambda req: dict(real_env(req), HOME=home)
engines.confs, engines.get = (lambda: {"gemini": {}}), (lambda name: eng)
drawing.AGAIN = (0.05, 0.05)

print("1. 그리기 줄 읽기")
wants = []
text, files = mediaout.extract("[보여주기] 그리기: 창가 고양이 | 비 오는 창가의 회색 고양이, 색연필, 16:9", wants=wants)
check("제목과 모습", (text, files, wants) == ("", [], [("draw", "창가 고양이", "비 오는 창가의 회색 고양이, 색연필, 16:9", "")]), wants)
wants = []
mediaout.extract("[보여주기] 그리기: 모자 | 빨간 털모자를 씌운다 | 앞 그림", wants=wants)
check("앞 그림 고치기", wants == [("draw", "모자", "빨간 털모자를 씌운다", "앞 그림")], wants)
wants = []
mediaout.extract("[보여주기] 그리기: 달을 보는 토끼", wants=wants)
check("제목만 있으면 그것이 모습", wants == [("draw", "달을 보는 토끼", "달을 보는 토끼", "")], wants)
check("쓰는 동안 보이지 않는다", mediaout.hide("[보여주기] 그리기: 창가") == "")

print("2. 대화에서 그리기")
st, worker = build()
worker._history_text, worker._status_text = (lambda q: ""), (lambda: "")
worker._ready_plan, worker._link_plan = (lambda: None), (lambda *a, **k: None)
wm.linkmemo = None
wm.offer.after = lambda *a: None   # 뒤에서 가벼운 AI 에게 묻는 것
reqs, log, place = [], [], {}
worker.talk_place = lambda reply: place.get("at", "")
real_route, real_emit = worker._route, st.emit
worker._route = lambda *a, **k: (log.append("route"), real_route(*a, **k))[1]
st.emit = lambda name, d=None, *a, **k: (log.append(d.get("say")) if name == "doing" else None, real_emit(name, d, *a, **k))[1]


def say(q, answer):
    evs = [{"t": "session", "id": "판"}, {"t": "delta", "text": answer}, {"t": "result", "ok": True, "text": answer, "usage": {}}]
    model = SimpleNamespace(name="demo", label="demo", auth="subscription", type="claude_code", nudge=False, conf={}, keeps_warm=False, system_sticks=False,
                            start=lambda req: (reqs.append(req), SimpleNamespace(kill=lambda: None, events=lambda: iter(evs)))[1])
    log.clear()
    me = st.add_talk("me", q)
    reply = st.add_talk("hub", "", done=False, extra={"reply_to": me})
    worker._talk_one(reply, q, "hub", False, model, "", [])
    r = st.q("SELECT text, extra, done FROM talk WHERE id=?", (reply,))[0]
    return r["text"], json.loads(r["extra"] or "{}").get("media_files") or [], r["done"]


script("ok")
t0 = time.time()
text, pics, done = say("비 오는 창가 고양이 그려 줘", "[보여주기] 그리기: 창가 고양이 | 비 오는 창가의 회색 고양이")
check("한 장이 붙는다", done and text == "그렸어요." and len(pics) == 1 and pics[0]["caption"] == "창가 고양이" and open(pics[0]["path"], "rb").read() == b"pic1", (text, pics))
check("맺는말은 기다리지 않는다", time.time() - t0 < 15, time.time() - t0)
check("작업실의 알아볼 이름으로", pics[0]["path"].startswith(os.path.realpath(os.path.join(config.workshop_dir(), "첨부", "그림"))) and pics[0]["name"].startswith("창가-고양이-"), pics)
args = seen()[0]
check("그리기만 쥔 에이전트로 부른다", args[args.index("--agent") + 1] == "plop-draw" and "tools: [generate_image]" in open(os.path.join(args[args.index("--add-dir") + 1], ".agents/agents/plop-draw.md")).read(), args)
check("갈 곳은 그리기 전에 알리고, 그리는 동안 하는 일을 보인다", log.index("route") < log.index("그림 그리는 중"), log)
check("화면에는 자리가 나가지 않는다", "path" not in json.dumps(mediaout.public_items(7, {"media_files": pics}, lambda p: (p, "image", "image/jpeg"))) and "drawn" not in json.dumps(mediaout.public_items(7, {"media_files": pics}, lambda p: (p, "image", "image/jpeg"))))
first = pics[0]["path"]

script("ok")
text, pics, _ = say("빨간 모자 씌워 줘", "모자를 씌워 볼게요.\n[보여주기] 그리기: 모자 쓴 고양이 | 빨간 털모자를 씌운다 | 앞 그림")
check("앞 그림을 바탕으로", first in seen()[0][0] and text == "고쳤어요." and pics[0]["path"] != first, (text, seen()))
check("AI 도 그린 그림을 안다", "plop 이 그린 그림" in reqs[-1].prompt and first in reqs[-1].prompt, reqs[-1].prompt[-500:])
script("ok")
text, pics, _ = say("처음 것에 씌워 줘", "[보여주기] 그리기: 고양이 | 모자를 씌운다 | " + first)
check("파일을 적으면 그 그림을", pics and first in seen()[0][0], seen())
script("ok")
text, pics, _ = say("이 사진 고쳐 줘", "[보여주기] 그리기: 사진 | 밝게 | /etc/secret.png")
check("그린 것이 아닌 파일은 내보내지 않는다", not pics and not seen(), text)
place["at"] = "thread:3"
script("ok")
text, pics, _ = say("모자 벗겨 줘", "[보여주기] 그리기: 고양이 | 모자를 벗긴다 | 앞 그림")
check("다른 대화의 그림은 고치지 않는다", not pics and "찾지 못했어요" in text and not seen(), text)
place.clear()

print("3. 잘 안 될 때")
script("HTTP 503: No capacity available for model", "ok")
text, pics, _ = say("그려 줘", "[보여주기] 그리기: 토끼 | 달을 보는 토끼")
check("붐비면 다시 해 본다", len(pics) == 1 and len(seen()) == 2, text)
script(*["HTTP 503: No capacity available for model"] * 5)
text, pics, done = say("그려 줘", "토끼 그림이에요.\n[보여주기] 그리기: 토끼 | 달을 보는 토끼")
check("끝내 붐비면 그렸다고 하지 않는다", done and not pics and "붐벼서" in text and "토끼 그림이에요" not in text and len(seen()) == 3, text)
script("talk")
text, pics, _ = say("그려 줘", "[보여주기] 그리기: 무엇 | 무엇")
check("그리지 않는 모습", not pics and "그리지 않아요" in text, text)
check("쉬는 때를 적지 않는다", not st.get("draw_rest"))
script("HTTP 429: You have exhausted your capacity on this model. Your quota will reset after 87h32m6s.")
text, pics, _ = say("그려 줘", "[보여주기] 그리기: 토끼 | 달을 보는 토끼")
rest = (st.get("draw_rest") or {}).get("gemini", 0) - time.time()
check("한도면 언제 풀리는지", not pics and "한도를 다 썼어요" in text and "월" in text and abs(rest - (87 * 3600 + 32 * 60 + 6)) < 30 and len(seen()) == 1, (text, rest))
say("또 그려 줘", "네.")
base = reqs[-1].system
check("쉬는 동안은 그렇게 알리게 한다", "한도를 다 썼어요" in base and "그리기: 짧은 제목" not in base, base[-300:])

print("4. 지시문")
st.set("draw_rest", {})
check("그릴 수 있으면 그리는 법", "그리기: 짧은 제목" in drawing.aid(st))
with patch.object(eng, "available", lambda: False):
    check("그릴 AI 가 없으면 아무 말도", drawing.aid(st) == "")
check("글 한도로 쉬는 AI 로는 그리지 않는다", drawing.aid(st, {"gemini": time.time() + 99}) == "")
with patch.object(eng, "env", lambda req: {"GEMINI_API_KEY": "x"}):
    check("API 열쇠로는 그리지 않는다", drawing.who(st) == (None, 0))
config.save({"talk_draw": False})
check("끄기", drawing.aid(st) == "")

print("모두 통과" if not check.bad else "실패 %d개: %s" % (len(check.bad), ", ".join(check.bad)))
sys.exit(bool(check.bad))
