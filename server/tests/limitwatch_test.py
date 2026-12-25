#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plopfix-336 사용 한도가 모자랄 때: 한도 글만 온 결과는 끝남이 아니다 · 주의 · 미리 다른 AI · 재작업 목록.
임시 폴더에만 쓴다 (가짜 Claude·Gemini):  PLOP_RAM_GATE=0 python3 tests/limitwatch_test.py"""
import json, os, sys, tempfile, threading, time, urllib.request, urllib.error

os.environ["PLOP_RAM_GATE"] = "0"
os.environ["PLOP_REPORT_GATE"] = "0"
T = os.path.dirname(os.path.abspath(__file__))
HERE = os.path.dirname(T)
sys.path.insert(0, HERE)
tmp = tempfile.mkdtemp(prefix="plop336-")
os.makedirs(tmp + "/Work/_AI작업실/drafts")
os.makedirs(tmp + "/data")
json.dump({"roles": {"work": ["claude", "gemini"]}}, open(tmp + "/data/config.json", "w"))
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_CARDS=T + "/cards-test.json",
                  PLOP_CLAUDE=T + "/fake_claude.py", PLOP_AGY=T + "/fake_agy.py")
for f in ("fake_claude.py", "fake_agy.py"):
    os.chmod(os.path.join(T, f), 0o755)

import engines, limitwatch, server, store, worker  # noqa: E402
from engines.base import Req, limit_notice, reset_in, settle  # noqa: E402

n = 0
QUOTA = "⚠ Individual quota reached. Please upgrade your subscription to increase your limits. Resets in 1h13m29s."


def ok(cond, what=""):
    global n
    assert cond, what
    n += 1


def http(url, body=None):
    data = json.dumps(body).encode("utf-8") if body is not None else None
    r = urllib.request.Request(url, data=data, headers={"Content-Type": "application/json"} if data else {})
    try:
        with urllib.request.urlopen(r, timeout=10) as resp:
            return resp.status, json.loads(resp.read().decode("utf-8"))
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read().decode("utf-8"))


# ---- 1) 한도 안내문 알아보기
for text, want in [(QUOTA, True), (QUOTA + "\n\n" + QUOTA, True), ("[단계 1] 찾아봅니다.\n[단계 2] 고칩니다.\n" + QUOTA, True),
                   ("You've hit your usage limit. Try again in 2 hours 5 minutes.", True),
                   ("요약: 한도 글을 걸러 내게 고쳤어요\n파일: 없음\nquota reached", False),      # 끝맺는 요약이 있으면 정상 답
                   ("Gemini 가 quota reached 라고 답하면 한도 멈춤으로 봅니다.", False),          # 한국어로 한도를 설명하는 답
                   ("The API returns 429 when the quota is low.", False), ("다 했습니다.\n\n요약: 끝\n파일: 없음", False), ("", False), (None, False)]:
    ok(limit_notice(text) == want, "limit_notice %r" % text)
ok(reset_in(QUOTA) == 4409 and reset_in("Try again in 2 hours 5 minutes.") == 7500 and reset_in("풀리는 때 없음") is None, "reset_in")
ok(settle({"ok": True, "text": QUOTA})["fail"] == "limit" and settle({"ok": True, "text": "요약: 끝"})["ok"], "settle")

st = store.Store(os.path.join(tmp, "data", "plop.db"))
st.set("paused", True)   # 일 고리가 스스로 꺼내지 않게 (시험이 직접 돌린다)
w = worker.Worker(st, "http://127.0.0.1:0")
server.STORE, server.WORKER = st, w
import talkroute  # noqa: E402
talkroute.install(st, w, server.ROUTES, server.Bad)   # 실제 플롭처럼 'AI 고르기'를 감싼 채로 돈다 (감싼 쪽이 새 인자를 못 받아 모든 일이 멈춘 적이 있다)
limitwatch.install(server)
srv = server.Server(("127.0.0.1", 0), server.H)
base = "http://127.0.0.1:%d" % srv.server_address[1]
w.plop_url = base
threading.Thread(target=srv.serve_forever, daemon=True).start()
gem, cla = engines.get("gemini"), engines.get("claude")

# ---- 2) 엔진: 한도 안내를 '성공'으로 내도 결과는 한도 멈춤 (일 처리 길 acp, 글만 뱉는 길 print 둘 다)
for role, tools in (("work", "full"), ("talk", "none")):
    res = [e for e in gem.start(Req(role, "한도글만", tools=tools, cwd=tmp + "/Work", timeout=30, job_id=1, plop_url=base, data_dir=tmp + "/data")).events()
           if e["t"] == "result"][-1]
    ok(res["ok"] is False and res["fail"] == "limit", "%s 길: %s" % (role, {k: res.get(k) for k in ("ok", "fail", "subtype")}))


def job(raw, need, want=None):
    eid = st.add_entry(raw, "test")
    jid = st.add_job(eid, raw, raw, "작업실", [{"t": "하기", "who": "AI", "s": "w"}], status="queued", need=need, lvl="normal")
    if want:
        st.update_job(jid, quiet=True, want=want)
    return jid


def run(jid):
    w.active[jid] = {"run": None, "cancel": False, "engine": None, "quick": False, "thread": None, "code": None}
    try:
        w._run(jid)
    finally:
        w.active.pop(jid, None)
    return st.job(jid)


def notes(j):
    return " | ".join(x["t"] for x in (j.get("notes") or []))


# ---- 3) 12-02 사고 그대로: Gemini 가 한도 글만 냄 → 끝남이 아니라 Claude 가 이어받아 끝낸다
a = run(job("한도글만 자료 조사", "research", want="gemini"))
ok(a["status"] == "done" and a["engine"] == "claude", "이어받아 끝남: %s %s" % (a["status"], a["engine"]))
ok("quota" not in (a["summary"] or "").lower(), "한도 글이 요약이 되면 안 됨: %s" % a["summary"])
ok("Gemini: 사용 한도에 닿았어요" in notes(a), notes(a))
left = w.cool.get("gemini", 0) - time.time()
ok(4380 < left < 4480, "안내문의 '1h13m29s' 만큼 쉰다: %d초" % left)
ok((st.get("engine_cool") or {}).get("gemini"), "쉬는 때를 적어 둔다")
ok(worker.Worker(st, base).cool.get("gemini", 0) > time.time(), "다시 켠 뒤에도 Gemini 가 쉬는 줄 안다")
lim = limitwatch.state(w)
ok(lim and lim["level"] == "warn" and "Gemini 는 " in lim["text"] and "쯤까지 쉬어요 · Claude 가 대신 해요" in lim["text"], lim)   # tests-1211-words3
ok(lim["short"] == "Gemini 가 한도에 닿아 Claude 가 대신 해요" and lim["by"] == "claude" and lim["by_label"] == "Claude"
   and abs(lim["until"] - w.cool["gemini"]) < 2, lim)   # limit1-1210
ok(limitwatch._ga_sp("로컬 모델") == "로컬 모델이" and limitwatch._ga_sp("Claude Sonnet") == "Claude Sonnet 이", "조사 띄우기")
# 조사는 Gemini 특기라 Claude 가 대신 한 결과는 재작업 목록에 오른다 (원래 맡을 AI = 사람이 고른 Gemini)
redo = limitwatch.listing(st)
ok(len(redo) == 1 and redo[0]["id"] == a["id"] and redo[0]["want"].startswith("Gemini") and redo[0]["did"].startswith("Claude") and not redo[0]["ready"], redo)
ok("다시 할 일" in notes(st.job(a["id"])), notes(st.job(a["id"])))

# ---- 4) 넘길 AI 가 없으면: 끝남이 아니라 줄로 돌아가 풀릴 때를 기다린다
b = run(job("한도글만 한도시험 둘째", "research", want="gemini"))   # 가짜 Claude 도 "한도시험" 에 한도로 멈춘다
ok(b["status"] == "queued" and not b.get("finished"), "줄로 돌아감: %s" % b["status"])
ok(30 < w.paused_until - time.time() < 120, "먼저 풀리는 AI(Claude, 1분쯤 뒤) 때까지 쉰다: %d" % (w.paused_until - time.time()))
st.set("paused", False)
ok(limitwatch.state(w)["level"] == "stop", limitwatch.state(w))
ok(w.wait_reasons_map().get(b["id"], "").startswith("한도가 풀리면 시작"), w.wait_reasons_map())
st.set("paused", True)
w.paused_until = 0
w.cool.clear()
st.set("limit_five", {})   # 가짜 Claude 가 남긴 '5시간 한도 100%' 를 지운다 (아래 시험이 그 값에 끌리지 않게)
st.update_job(b["id"], quiet=True, status="canceled")

# ---- 5) 한도에 닿아 쉬는 Claude 대신 Gemini 가 코드 일을 함 → 재작업 목록 (코드는 Claude 특기)
w.cool["claude"] = time.time() + 3600
c = run(job("코드 말없이 고치기", "code"))
ok(c["status"] == "done" and c["engine"] == "gemini", "%s %s" % (c["status"], c["engine"]))
redo = limitwatch.listing(st)
ok(redo[0]["id"] == c["id"] and redo[0]["want"].startswith("Claude") and redo[0]["did"] == "Gemini", redo)
# 같은 AI 가 그대로 했거나(한도와 무관) 결과가 못하지 않을 일은 올리지 않는다
w.cool.clear()
d = run(job("코드 그냥 고치기", "code"))
ok(d["status"] == "done" and d["engine"] == "claude" and all(r["id"] != d["id"] for r in limitwatch.listing(st)),
   "원래 AI 가 했으면 목록에 없음: %s %s %s %s" % (d["status"], d["engine"], d.get("error"), notes(d)))
ok(limitwatch.worse((cla, "opus"), (gem, ""), {"kind": "code", "role": "work"}) and not limitwatch.worse((cla, "opus"), (cla, "opus"), {"kind": "code"}), "worse")

# ---- 6) 시작 전에: Claude 한도가 3% 남았으면 주의를 남기고 Gemini 를 앞에 세운다
st.set("limit_five", {"pct": 97, "seen": time.time(), "reset": time.time() + 3600, "status": "allowed"})
e_id = job("코드 말없이 또 고치기", "code")
ej = st.job(e_id)
ok(limitwatch.short(st, ej, cla) == "5시간 한도가 3%밖에 남지 않아" and limitwatch.short(st, ej, gem) == "", limitwatch.short(st, ej, cla))
w.active[e_id] = {}
order, pick = w._limit_plan(e_id, ej, [(cla, "opus"), (gem, "")], {"engine": "claude", "by": "rule"})
ok(order[0][0].name == "gemini" and pick["by"] == "short" and "Claude 남은 한도로는" in pick["why"], pick)
ok("주의: Claude 5시간 한도가 3%밖에 남지 않아" in notes(st.job(e_id)), notes(st.job(e_id)))
ok(w.active[e_id]["ideal"][0].name == "claude", "한도가 넉넉했다면 Claude 가 맡았을 일")
lim = limitwatch.state(w)
ok(lim and lim["key"].startswith("near:five") and "97%" in lim["text"], lim)
ok(lim["short"] == "Claude 5시간 한도를 97% 썼어요" and lim["until"] > time.time() and "by" not in lim, lim)   # limit1-1210
e = run(e_id)
ok(e["status"] == "done" and e["engine"] == "gemini" and limitwatch.listing(st)[0]["id"] == e_id, "미리 넘긴 일도 재작업 목록에: %s" % e["engine"])
st.set("limit_five", {})

# ---- 7) 화면: state.redo / state.limit, POST /redo/<일 번호>
code, s = http(base + "/state")
ok(code == 200 and [r["id"] for r in s["redo"]] == [e_id, c["id"], a["id"]], s.get("redo"))
w.cool["gemini"] = time.time() + 600
ok("limit" in http(base + "/state")[1], "쉬는 AI 가 있으면 state.limit")
w.cool.clear()
ok("limit" not in http(base + "/state")[1], "없으면 항목 없음")
code, r = http(base + "/redo/%d" % c["id"], {"act": "go"})
cj = st.job(c["id"])
ok(code == 200 and cj["status"] == "queued" and str(cj["want"]).startswith("claude") and cj["followup"], "원래 AI 로 다시 줄에: %s %s" % (code, cj["want"]))
ok(all(x["id"] != c["id"] for x in r["redo"]), "다시 세운 일은 목록에서 빠짐")
code, r = http(base + "/redo/%d" % e_id, {"act": "drop"})
ok(code == 200 and [x["id"] for x in r["redo"]] == [a["id"]] and st.job(e_id)["status"] == "done", "그대로 두기")
ok(http(base + "/redo/%d" % a["id"], {"act": "x"})[0] == 400 and http(base + "/redo/999999", {"act": "go"})[0] == 404, "잘못된 요청")

# ---- 8) 한도가 풀리면 대화에 한 번 알린다
items = st.get("redo")
items[0]["until"] = time.time() - 1
st.set("redo", items)
limitwatch._next["at"] = 0
before = len(st.talk_list())
limitwatch.tick(w)
limitwatch._next["at"] = 0
limitwatch.tick(w)   # 두 번째에는 다시 알리지 않는다
talk = st.talk_list()
ok(len(talk) == before + 1 and "한도가 풀렸어요" in talk[-1]["text"] and "한도글만 자료 조사" in talk[-1]["text"], talk[-1] if talk else None)
ok(limitwatch.listing(st)[0]["ready"], "풀렸으면 '다시 하기'가 켜진다")
row = st.get("redo")[0]
used = lambda pct: st.set("ai_usage", {row["engine"]: {"at": time.time(), "windows": [{"name": "이번 주", "pct": pct, "reset": time.time() + 7200}]}})
used(100)
r0 = limitwatch.listing(st)[0]
ok(not r0["ready"] and r0["when"], "적어 둔 때가 지나도 공식 사용량이 꽉 차 있으면 아직 못 한다고 알림: %s" % r0)
used(40)
st.set("redo", [dict(row, until=time.time() + 7200, told=False)])
w.cool[row["engine"]] = time.time() + 7200
n0 = len([1 for t in st.talk_list(50) if "한도가 풀렸어요" in t["text"]])
limitwatch.lift(w, row["engine"])
limitwatch.tick(w)
ok(limitwatch.listing(st)[0]["ready"] and not w.cool.get(row["engine"]), "일찍 풀리면 쉬던 AI 와 다시 할 일이 함께 풀린다")
ok(len([1 for t in st.talk_list(50) if "한도가 풀렸어요" in t["text"]]) == n0 + 1, "풀렸다고 한 번 알린다")

srv.shutdown()
print("plopfix-336 한도 시험 통과: %d개" % n)
