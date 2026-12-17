#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""auto3-1211: 여러 AI 경주(366)·따로 계획 → 합침(368)·같이 묻기 이어 말하기(389)·@프로젝트 맥락(384)·프로젝트 도구(390)·봇 한 장(379)·
겹친 기억 정리(387). 진짜 AI·바깥 없음. python3 tests/auto3_1211_test.py"""
import json, os, sys, tempfile, threading, time, types

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="auto3-1211-"))
os.makedirs(T + "/data")
os.makedirs(T + "/home")
json.dump({"route": {"council_style": "both"}, "memory": {"root": T + "/data/memory"}}, open(T + "/data/config.json", "w"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_LINK="0", HUB_SITE_FETCH="0", HUB_PROBE="0",
                  HUB_RAM_GATE="0", HOME=T + "/home")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import store, dispatch, choice, aiflow, worksite, worker, askmany, compose, projhome, siteopts, kit, memsheet, aboutme, route  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


st = store.Store(T + "/data/hub.db", owner=True)
dispatch.ensure(st)
aiflow.ST.update(store=st)


class FW:
    def __init__(self):
        self.lock = threading.Lock()
        self.active = {}
        self.wake = threading.Event()

    def _capture_tasks(self, text, pieces, src, want=None, note=None):
        eid = st.add_entry(text, src)
        out = []
        for raw in pieces:
            jid = st.add_job(eid, raw, raw[:30], "work", [], status="queued", want=want)
            out.append({"id": jid})
        return out


W = FW()


def finish(jid, summary):
    st.update_job(jid, status="done")
    st.x("INSERT INTO done(job_id,title,cat,at,path,summary) VALUES(?,?,?,?,?,?)", (jid, "t", "work", time.time(), "", summary))


print("1. 여러 AI 경주 (366)")
r = aiflow.race(st, W, "랜딩 페이지 첫 화면 시안 만들어 줘", ["claude", "gemini"])
js = r["jobs"]
check("AI 마다 일 하나씩", len(js) == 2 and {st.job(j)["want"] for j in js} == {"claude", "gemini"}, [st.job(j)["want"] for j in js])
tids = {dispatch.thread_of(st, "job", j) for j in js}
check("한 줄에 함께", len(tids) == 1 and None not in tids, tids)
worksite.HOLD = aiflow.hold_why
check("경주 중엔 합치지 않음", aiflow.hold_why(js[0]) and "경주" in aiflow.hold_why(js[0]))
finish(js[0], "파란 첫 화면")
check("하나만 끝나면 카드 없음", aiflow.race_finished(st, js[0]) is None)
finish(js[1], "흰 첫 화면")
aid = aiflow.race_finished(st, js[1])
a = st.ask(aid)
more = json.loads(a["more"])
check("다 끝나면 고르는 카드", aid and len(more["options"]) == 2 and more["race"]["group"] == r["group"], more)
check("두 번 내지 않음", aiflow.race_finished(st, js[1]) is None)
v = aiflow.race_view(st, r["group"])
check("경주 보기", [x["summary"] for x in v["jobs"]] == ["파란 첫 화면", "흰 첫 화면"] and v["picked"] is None, v)
p = aiflow.race_pick(st, r["group"], js[1])
check("고르면 picked·더는 안 막음", p["picked"] == js[1] and aiflow.hold_why(js[0]) is None and aiflow.race_view(st, r["group"])["picked"] == js[1], p)
try:
    aiflow.race(st, W, "x 해 줘요", ["claude"])
    check("AI 하나면 거절(큰 AI 가 없을 때)", False)
except (ValueError, AttributeError):
    check("AI 하나면 거절(큰 AI 가 없을 때)", True)

print("2. 따로 계획 → 합침 (368)")
check("설정 council_style both", route.settings()["council_style"] == "both")
w = worker.Worker(st, "http://127.0.0.1:1")
A = types.SimpleNamespace(name="claude", label="Claude")
B = types.SimpleNamespace(name="gemini", label="Gemini")
asked = []
replies = [{"item": {"title": "제미나이 안", "body": "따로 세운 지시", "missions": [{"title": "m1", "body": "b1"}, {"title": "m2", "body": "b2"}]}},
           {"item": {"title": "합친 안", "body": "합친 지시", "missions": [{"title": "m1", "body": "b1"}]}, "changes": "나누기는 B 에서"}]


def fake_ask(eng, model, prompt):
    asked.append((eng.name, prompt))
    return replies.pop(0) if replies else None


w._council_ask = fake_ask
w._large = lambda *a, **k: ([(B, "pro")], "")
it = {"title": "처음 안", "body": "처음 지시", "size": "heavy"}
out, seen = w._plan_council(it, "웹사이트 새로 만들어 줘", A, "work")
check("다른 AI 가 따로(글만 보고) 계획", asked[0][0] == "gemini" and "처음 지시" not in asked[0][1] and "웹사이트 새로" in asked[0][1], asked[0][1][:300])
check("처음 AI 가 두 안을 받아 합침", asked[1][0] == "claude" and "처음 지시" in asked[1][1] and "따로 세운 지시" in asked[1][1])
check("합친 계획·기록", out["title"] == "합친 안" and out["missions"] == [{"title": "m1", "body": "b1"}] and seen["style"] == "both" and seen["changes"], (out, seen))
replies[:] = [None]
w._council_ask = lambda eng, model, prompt: None
called = []
orig = w._plan_council_both
w._plan_council_both = lambda *a: (called.append(1), orig(*a))[1]
check("따로 계획이 안 되면 예전 검토 길로(None)", orig(it, "x", A, B, "pro", {"title": "a"}) is None)

print("3. 같이 묻기 이어 말하기 (389)")
askmany.ensure(st)
q = st.add_talk("me", "둘 다한테 물어봐 수채화 종이")
r1, r2 = st.add_talk("hub", "코튼지요"), st.add_talk("hub", "중성지요")
st.set_talk_engine(r1, "claude")
st.set_talk_engine(r2, "gemini")
st.set("many_groups", {str(q): {"sids": {}, "rids": [r1, r2], "at": time.time()}})
check("again → 바로 앞 묶음의 AI 들", askmany._again(st, "again") == ["claude", "gemini"])
check("{group} 로 고르기", askmany._again(st, {"group": q}) == ["claude", "gemini"])
check("없는 묶음은 True(가장 잘할 둘)", askmany._again(st, {"group": 999}) is True)

print("4. @프로젝트 맥락 (384)")
st.x("INSERT INTO projects(name, about, created, updated) VALUES(?,?,?,?)", ("플롭", "AI 맡기기 앱", time.time(), time.time()))
os.makedirs(os.path.dirname(memsheet.proj_path("플롭")), exist_ok=True)
open(memsheet.proj_path("플롭"), "w").write("# 플롭\n\n- 말투는 해요체\n- 무채색만\n")
txt = compose.refs_text(st, [{"kind": "project", "id": "플롭"}])
check("기억 한 장이 함께", "해요체" in txt and "무채색" in txt, txt)

print("5. 프로젝트 도구·연결 (390)")
items = kit.items("kit")
nm = items[0]["name"] if items else None
kit.user_mcp = lambda *a, **k: {"figma": {"command": "f"}, "notion": {"command": "n"}}
tl = projhome.tools_list("플롭")
check("목록: 꾸러미 항목·내 MCP, 처음엔 저절로", all(x["state"] == "auto" for x in tl["items"]) and [m["name"] for m in tl["mcp"]] == ["figma", "notion"], tl["mcp"])
if nm:
    projhome.set_tools("플롭", {"tools": [nm], "mcp": ["figma"]})
    got = projhome._pick_post([], {"topic": "플롭"}, "")
    check("늘 붙이기", got and got[0]["name"] == nm, got)
    projhome.set_tools("플롭", {"tools": [], "tools_off": [nm]})
    got = projhome._pick_post([dict(items[0])], {"topic": "플롭"}, "")
    check("늘 빼기", got == [], got)
    try:
        projhome.set_tools("플롭", {"tools": [nm], "tools_off": [nm]})
        check("붙이기·빼기 겹치면 거절", False)
    except ValueError:
        check("붙이기·빼기 겹치면 거절", True)
m = projhome._mcp_post({"hub": {"command": "h"}, "notion": {"command": "n"}}, {"topic": "플롭"}, "")
check("MCP: 고른 것만(plop 자체는 그대로)", m is not None and set(m) == {"hub", "figma"}, m)
projhome.set_tools("플롭", {"mcp": None})
check("null 이면 다시 저절로", projhome._mcp_post({"notion": {}}, {"topic": "플롭"}, "") is None and siteopts.all_rules()["플롭"].get("mcp") is None)
check("다른 프로젝트는 그대로", projhome._pick_post([1], {"topic": "딴것"}, "") is None)

print("6. 봇 한 장 (379)")
b = projhome.bot(st, "플롭")
check("기억·자동화·폴더 한 줄", b["memory"]["lines"] == 2 and "기억 2줄" in b["say"], b)

print("7. 겹친 기억 정리 (387)")
now = time.time()
its = [{"id": i + 1, "text": t, "kind": "tone", "at": now - 100 + i, "src": "said"} for i, t in enumerate(
    ["답은 짧게 해 줘", "답은 짧게 해줘", "이모지는 쓰지 마", "이모지는 쓰지마요", "결론부터 말해 줘"])]
st.set(aboutme.KEY, {"seq": 5, "items": its, "trash": [], "maybe": []})
pl = memsheet.tidy_plan(st)
check("겹친 둘 묶음", len(pl["groups"]) == 2 and pl["n"] == 5 and not pl["suggest"], pl)
r = memsheet.tidy_apply(st)
left = [i["text"] for i in aboutme._load(st)["items"]]
check("하나씩 남김(최근 것)", r["dropped"] == 2 and "답은 짧게 해줘" in left and "이모지는 쓰지마요" in left and len(left) == 3, left)
u = memsheet.tidy_undo(st)
check("되돌리기", u["back"] == 2 and len(aboutme._load(st)["items"]) == 5, u)
memsheet.TIDY_AT = 3
memsheet._tidy_cache["v"] = None
check("많고 겹치면 state 에 권함", (memsheet.tidy_hint(st) or {}).get("groups") == 2)

print("통과 %d, 실패 0" % ok_n)
