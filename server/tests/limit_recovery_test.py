#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-460: 사용량 다 됐을 때 요청한 내용들이 한도 회복 후 빠짐없이 다시 가져와지는지 검증하는 시험.
임시 폴더와 가짜 엔진만 쓴다:  PLOP_RAM_GATE=0 python3 tests/limit_recovery_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, threading, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

os.environ["PLOP_RAM_GATE"] = "0"
os.environ["PLOP_REPORT_GATE"] = "0"
T = os.path.dirname(os.path.abspath(__file__))
HERE = os.path.dirname(T)
sys.path.insert(0, HERE)

tmp = tempfile.mkdtemp(prefix="plop460-")
os.makedirs(tmp + "/Work/_AI작업실/drafts")
os.makedirs(tmp + "/data")

# 가짜 로컬(OpenAI 호환) 서버: 로컬 모델(Gemma)이 켜져 있는 상황을 재현
local_calls = []


class _LocalH(BaseHTTPRequestHandler):
    def log_message(self, *a):
        pass

    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps({"data": [{"id": "gemma-4-local"}]}).encode("utf-8"))

    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        body = json.loads((self.rfile.read(n) or b"{}").decode("utf-8"))
        local_calls.append(body)
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        if body.get("stream"):
            chunk = {"choices": [{"delta": {"content": "로컬 모델 일반 답이에요."}}]}
            self.wfile.write(("data: " + json.dumps(chunk) + "\n\ndata: [DONE]\n\n").encode("utf-8"))
        else:
            resp = {"choices": [{"message": {"role": "assistant", "content": "로컬 모델 일반 답이에요."}}]}
            self.wfile.write(json.dumps(resp).encode("utf-8"))


local_srv = ThreadingHTTPServer(("127.0.0.1", 0), _LocalH)
local_port = local_srv.server_address[1]
threading.Thread(target=local_srv.serve_forever, daemon=True).start()

json.dump({
    "engines": {
        "local": {"type": "openai", "base_url": "http://127.0.0.1:%d/v1" % local_port, "model": "gemma-4-local", "label": "Gemma"},
    },
    "roles": {
        "work": ["claude", "gemini"],
        "talk": ["claude", "gemini", "local"],
    },
}, open(tmp + "/data/config.json", "w"))

os.environ.update(
    PLOP_DATA=tmp + "/data",
    PLOP_WORK_DIR=tmp + "/Work",
    PLOP_CARDS=T + "/cards-test.json",
    PLOP_CLAUDE=T + "/fake_claude.py",
    PLOP_AGY=T + "/fake_agy.py",
    PLOP_CODEX="/nonexistent/codex",
)
for f in ("fake_claude.py", "fake_agy.py"):
    os.chmod(os.path.join(T, f), 0o755)

import dispatch, engines, server, store, talkretry, worker  # noqa: E402

ok_n = 0


def ok(cond, msg=""):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + msg, flush=True)
    assert cond, msg
    ok_n += 1


st = store.Store(os.path.join(tmp, "data", "plop.db"), owner=True)
dispatch.ensure(st)
st.set("paused", True)   # 테스트가 제어할 수 있게 작업 자동 꺼냄은 일단 일시정지
w = worker.Worker(st, "http://127.0.0.1:0")
server.STORE, server.WORKER = st, w
srv = server.Server(("127.0.0.1", 0), server.H)
w.plop_url = "http://127.0.0.1:%d" % srv.server_address[1]
threading.Thread(target=srv.serve_forever, daemon=True).start()
# talk_loop 만 켜서 talk_q 를 처리하게 둔다
threading.Thread(target=w._talk_loop, daemon=True).start()

# ---- 1) 유료 AI 가 모두 쿨다운 중이고 로컬(Gemma)만 켜졌을 때:
#         링크 요청은 로컬로 소모되지 않고 유료 AI(한도)로 가 실패 기록(재시도 대상)으로 남아야 한다.
now = time.time()
w.cool["claude"] = now + 3600
w.cool["gemini"] = now + 3600

local_before = len(local_calls)
# fake_claude 는 "한도시험" 에 limit 실패, fake_agy 는 "한도글만" 에 limit 실패
link_q = "https://example.com/한도시험-한도글만"
me1 = st.add_talk("me", link_q)
rep1 = st.add_talk("hub", "", done=False, extra={"reply_to": me1})
w.drops[rep1] = {"items": [{"type": "web", "url": link_q}], "bare": True, "say": ""}
w._talk(rep1, link_q, "app", True, None, "drop")
r1 = st.q("SELECT * FROM talk WHERE id=?", (rep1,))[0]
ok(len(local_calls) == local_before, "유료 AI 한도 중 링크 요청은 로컬 모델(Gemma)로 보내지 않는다")
ok(r1["done"] == 1 and r1["failed"] == 1 and "사용 한도에 닿아" in r1["text"] and "저절로 다시" in r1["text"],
   "링크 요청은 한도 실패 및 자동 복구 안내로 기록된다: %r" % r1["text"])

# 반면 웹·시각·청각이 필요 없는 단순 대화는 로컬 모델이 대신 답할 수 있다
me_plain = st.add_talk("me", "안녕 지금 되니?")
rep_plain = st.add_talk("hub", "", done=False, extra={"reply_to": me_plain})
w._talk(rep_plain, "안녕 지금 되니?", "app", True, None, None)
rp = st.q("SELECT * FROM talk WHERE id=?", (rep_plain,))[0]
ok(len(local_calls) == local_before + 1 and rp["done"] == 1 and rp["failed"] == 0,
   "단순 대화는 로컬 모델이 정상 응답한다")

# talkretry._ready(): 유료 AI 가 모두 쿨다운 중이고 로컬만 있으면 False 여야 한다 (미리 소모 방지!)
ok(talkretry._ready(w, link_q) is False, "유료 AI 쿨다운 중 로컬만 남았을 때 talkretry._ready 는 False")
ok(talkretry._ready(w, "shop UI 재제작") is False, "일반 보류 요청도 유료 AI 쿨다운 중엔 로컬로 소모하지 않음")

# ---- 2) 50시간 전(36시간 초과, 7일 이내)의 한도 실패 + 첨부(att) 복원 + reply_to 동시 요청 매칭
old_at = now - 50 * 3600
me_old = st.add_talk("me", "옛날 한도 요청\n\n[첨부]\n- 사진: /tmp/sample.png")
st.x("UPDATE talk SET at=? WHERE id=?", (old_at, me_old))
rep_old = st.add_talk("hub", "Claude 사용 한도에 닿아서 지금은 답할 수 없어요.", done=True, extra={"reply_to": me_old})
st.x("UPDATE talk SET failed=1, at=? WHERE id=?", (old_at + 1, rep_old))

# 동시 요청 엇갈림: me_a, me_b 가 연달아 들어온 뒤 plop_a(reply_to=me_a), plop_b(reply_to=me_b)
me_a = st.add_talk("me", "첫째 동시 질문")
me_b = st.add_talk("me", "둘째 동시 질문")
plop_a = st.add_talk("hub", "Claude 사용 한도에 닿아서 지금은 답할 수 없어요.", done=True, extra={"reply_to": me_a})
plop_b = st.add_talk("hub", "Claude 사용 한도에 닿아서 지금은 답할 수 없어요.", done=True, extra={"reply_to": me_b})
st.x("UPDATE talk SET failed=1 WHERE id IN (?,?)", (plop_a, plop_b))

cands = dict(talkretry.candidates(st))
ok(rep_old in cands and "[첨부]" in cands[rep_old] and "/tmp/sample.png" in cands[rep_old],
   "50시간 전 요청도 후보에 포함되고 첨부(att)가 온전히 복원된다")
listed_old = [x for x in st.talk_list(50) if x["id"] == me_old][0]
ok("_att_raw" not in (listed_old.get("extra") or {}),
   "화면 응답(talk_list)에는 내부 첨부 원문 키(_att_raw)가 노출되지 않는다")
ok(cands.get(plop_a) == "첫째 동시 질문" and cands.get(plop_b) == "둘째 동시 질문",
   "동시 요청도 reply_to 로 정확한 원문과 짝지어진다")

# ---- 3) 재시도 시 또 한도에 걸려도 시도 횟수(n)를 소모하지 않아 영구 포기되지 않는다
for i in range(4):
    got = talkretry.retry_one(w, rep1, link_q, wait=15, sleep=lambda _: time.sleep(0.05))
    ok(got == "limit", "재시도 %d회차 또 한도 감지" % (i + 1))
rec1 = (st.get("talk_retry") or {}).get(str(rep1)) or {}
ok(rec1.get("n", 0) == 0 and not rec1.get("new"), "또 한도에 걸려도 n=0 유지 및 실패 줄 정리: %r" % rec1)
# GAP(30분) 안에서는 일반 candidates 에 안 나오지만, ignore_gap=True(한도 회복 직후)에는 즉시 나온다!
ok(rep1 not in dict(talkretry.candidates(st, ignore_gap=False)), "평상시엔 GAP 동안 재시도 보류")
ok(rep1 in dict(talkretry.candidates(st, ignore_gap=True)), "한도 회복 신호(ignore_gap=True) 시 GAP 무시하고 즉시 대상 포함")

# ---- 4) 원래 스레드 연결 + 링크 던지기(drop) 복원 + 한도 해제 시 정상 복구
th_id = dispatch.new_thread(st, "한도 복구 테스트 줄", project="플롭")
dispatch.attach(st, "talk", me_a, th_id)
dispatch.attach(st, "talk", plop_a, th_id)

# 한도 해제(clear_cooldown) → talkretry 즉시 깨우기 확인
seen_drops = {}
orig_talk_drop = w._talk_drop


def spy_talk_drop(reply, q, src, forced, want=None, hint=None):
    seen_drops[reply] = (bool(w.drops.get(reply)), forced, hint)
    return orig_talk_drop(reply, q, src, forced, want, hint)


w._talk_drop = spy_talk_drop

# rep1 의 질문에서 한도 키워드를 빼서 한도 풀림 뒤 성공할 링크로 교체(실제 한도 풀림 시뮬레이션)
ok_link = "https://example.com/recovered-article"
st.x("UPDATE talk SET text=? WHERE id=?", (ok_link, me1))

# talkretry 루프를 시작하고(FIRST 를 길게 잡아 평상시엔 잠들게), clear_cooldown() 으로 즉시 깨워지는지 검증
talkretry.FIRST = 600
talkretry.EVERY = 600
talkretry._wake.clear()
talkretry._reset_gap.clear()
# wait polling 을 빠르게
orig_retry_one = talkretry.retry_one
talkretry.retry_one = lambda worker_, tid_, q_: orig_retry_one(worker_, tid_, q_, wait=20, sleep=lambda _: time.sleep(0.05))
talkretry.start(w)
time.sleep(0.2)

# 아직 쿨다운 중 → 아무것도 복구되지 않아야 함
ok(not ((st.get("talk_retry") or {}).get(str(rep1)) or {}).get("ok"), "쿨다운 중에는 복구 실행 안 됨")

# 이제 쿨다운 해제! → talkretry 가 10분/30분을 안 기다리고 즉시 깨어나 rep1, rep_old, plop_a, plop_b 모두 복구해야 함
w.clear_cooldown()
deadline = time.time() + 25
while time.time() < deadline:
    lg = st.get("talk_retry") or {}
    if all((lg.get(str(x)) or {}).get("ok") for x in (rep1, rep_old, plop_a, plop_b)):
        break
    time.sleep(0.1)

lg = st.get("talk_retry") or {}
ok(all((lg.get(str(x)) or {}).get("ok") for x in (rep1, rep_old, plop_a, plop_b)),
   "clear_cooldown 직후 밀린 4건 모두 즉시 자동 복구됨: %r" % lg)

new_rep1 = (lg[str(rep1)].get("new") or [None])[-1]
ok(new_rep1 in seen_drops and seen_drops[new_rep1] == (True, True, "drop"),
   "링크 던지기 요청은 dropin 컨텍스트와 forced=True, hint='drop' 으로 복원됨: %r" % seen_drops)

new_plop_a = (lg[str(plop_a)].get("new") or [None])[-1]
ok(dispatch.thread_of(st, "talk", new_plop_a) == th_id,
   "복구된 답 줄이 원래 스레드에 그대로 이어짐")

old_after = st.q("SELECT text FROM talk WHERE id=?", (rep1,))[0]["text"]
ok("대화 아래쪽에 다시 답했어요" in old_after, "원래 실패 줄에 복구 완료 안내 덧붙여짐")

# ---- 5) 가벼운 일(kind='quick') 한도 소진 시 실패로 버리지 않고 queued + paused_until 보류 후 복구
eid_q = st.add_entry("한도시험 한도글만 파일 확인", "app")
me_q = st.add_talk("me", "한도시험 한도글만 파일 확인")
rep_q = st.add_talk("hub", "", done=False, extra={"quick": {"state": "doing"}})
jid_q = st.add_job(eid_q, "한도시험 한도글만 파일 확인", "한도시험 한도글만 파일 확인", "작업실", [],
                   status="queued", body="한도시험 한도글만 파일 확인", size="light", need="files", lvl="easy", kind="quick")
st.update_job(jid_q, quiet=True, talk_id=rep_q)
st.set_talk(rep_q, "", done=False, extra={"quick": {"state": "doing", "job": jid_q}})

w.active[jid_q] = {"run": None, "cancel": False, "engine": None, "quick": True, "thread": None, "code": None}
try:
    w._run(jid_q)
finally:
    w.active.pop(jid_q, None)

jq = st.job(jid_q)
tq = st.q("SELECT * FROM talk WHERE id=?", (rep_q,))[0]
ok(jq["status"] == "queued" and not jq.get("finished"), "가벼운 일도 한도 소진 시 failed 가 아니라 queued 로 보류됨: %s" % jq["status"])
ok(w.paused_until > time.time() and bool(st.get("limit_wait")), "가벼운 일 한도 소진 시 paused_until 과 limit_wait 가 설정됨")
ok(tq["done"] == 0 and tq["failed"] == 0 and "기다리는 중이에요" in tq["text"], "말풍선도 대기 안내로 유지됨: %r" % tq["text"])

# ---- 6) 서버 재시작 시 queued 일 + 모든 work 엔진 쿨다운 상태면 limit_wait → paused_until 복원
w_restarted = worker.Worker(st, w.plop_url)
ok(w_restarted.paused_until > time.time(), "서버 재시작 후에도 줄 선 일의 한도 대기 시각(paused_until)이 복원됨")

# ---- 7) 쿨다운 자연 만료(_expire_cooldowns) 시 limit_wait 정리 및 talkretry 즉시 깨움
w.paused_until = time.time() - 1
w.cool["claude"] = time.time() - 1
w.cool["gemini"] = time.time() - 1
wake_calls = []
orig_wake = talkretry.wake
talkretry.wake = lambda reset_gap=False: (wake_calls.append(reset_gap), orig_wake(reset_gap=reset_gap))
try:
    w._expire_cooldowns()
finally:
    talkretry.wake = orig_wake
ok(w.paused_until == 0 and not st.get("limit_wait") and not w.cool, "쿨다운 만료 시 paused_until·limit_wait·cool 정리됨")
ok(wake_calls == [True], "쿨다운 만료 시 talkretry 즉시 깨움(reset_gap=True) 신호 발생: %r" % wake_calls)

# ---- 8) 과거에 한도로 failed 된 quick 말풍선을 talkretry 가 만나면 읽기 전용 talk 가 아니라 원래 quick 잡을 queued 로 되살림
eid_q2 = st.add_entry("가벼운 부탁 복구", "app")
me_q2 = st.add_talk("me", "가벼운 부탁 복구")
jid_q2 = st.add_job(eid_q2, "가벼운 부탁 복구", "가벼운 부탁 복구", "작업실", [],
                    status="failed", kind="quick")
rep_q2 = st.add_talk("hub", "Claude 사용 한도에 닿아서 지금은 하지 못했어요.", done=True,
                     extra={"quick": {"state": "failed", "job": jid_q2}, "reply_to": me_q2})
st.x("UPDATE talk SET failed=1 WHERE id=?", (rep_q2,))
st.update_job(jid_q2, quiet=True, talk_id=rep_q2, error="Claude 사용 한도에 닿아서 지금은 하지 못했어요.")
got_q2 = orig_retry_one(w, rep_q2, "가벼운 부탁 복구", wait=5, sleep=lambda _: time.sleep(0.05))
ok(got_q2 == "ok" and st.job(jid_q2)["status"] == "queued", "실패한 가벼운 일은 원래 잡을 queued 로 되살려 복구함")

# ---- 9) 일반 일에서 앞선 AI 가 한도로 넘긴 뒤 마지막 폴백 AI 가 실패해도 쿨다운 중인 AI 가 있으면 queued 로 보류
eid_fb = st.add_entry("한도뒤폴백실패", "app")
jid_fb = st.add_job(eid_fb, "한도글만 툭끊김 자료 조사", "한도뒤폴백실패", "작업실",
                    [{"t": "하기", "who": "AI", "s": "w"}], status="queued", need="research", lvl="normal")
# gemini 는 "한도글만" → limit, claude 는 "툭끊김" → other(실패) 가 나도록 want="gemini"
# 단 fake_claude 가 "툭끊김" 에 실패하는지 확인 대신, fake_agy 가 limit 후 fake_claude 가 "한도시험" 말고 실패를 내는 경우를 검증
st.update_job(jid_fb, quiet=True, want="gemini")
w.cool.clear()
w.paused_until = 0
w.active[jid_fb] = {"run": None, "cancel": False, "engine": None, "quick": False, "thread": None, "code": None}
try:
    # claude 가 fail="other" 를 내게 임시로 claude 를 흉내 내거나, fake_claude 를 확인해 직접 run
    orig_start = engines.get("claude").start

    class _FailRun:
        def events(self):
            yield {"t": "result", "ok": False, "text": "", "usage": {}, "fail": "down", "stderr": "폴백 연결 끊김"}

        def kill(self):
            pass

    engines.get("claude").start = lambda req: _FailRun()
    try:
        w._run(jid_fb)
    finally:
        engines.get("claude").start = orig_start
finally:
    w.active.pop(jid_fb, None)

jfb = st.job(jid_fb)
ok(jfb["status"] == "queued" and w._rested(jfb) > time.time(),
   "앞 AI 한도 후 마지막 폴백 AI 가 실패해도 한도 대기 중인 AI 가 있으면 failed 대신 queued 로 보류됨: %s" % jfb["status"])
said = " | ".join(x["t"] for x in jfb.get("notes") or [])
ok("Claude에서 끝내지 못해 멈췄어요. Gemini 한도가 풀리는" in said and "Claude 사용 한도" not in said, "한도에 닿지 않은 AI 를 한도 탓으로 적지 않음: %s" % said)

# ---- 9-1) 일 하나가 한도에 걸려 쉬어도 다른 AI 가 비어 있으면 나머지 일은 그 AI 가 한다 (fast5-1223)
ok(w.paused_until == 0 and not st.get("limit_wait"), "Claude 가 일할 수 있으니 모두 쉬지는 않음")
st.set("paused", True)   # 시험 서버의 일꾼 스레드가 끼어들지 않게 하고 손으로 한 바퀴씩 돌린다
for left in (jid_q, jid_q2):
    st.update_job(left, quiet=True, status="canceled")
th_rest = dispatch.new_thread(st, "쉬는 일의 스레드", "한도 시험", origin="job")
other = dispatch.new_thread(st, "다른 스레드", "한도 시험", origin="job")


def queued(raw, thread, need="think"):
    jid = st.add_job(st.add_entry(raw, "app"), raw, raw, "작업실", [{"t": "하기", "who": "AI", "s": "w"}], status="queued", need=need, lvl="easy")
    dispatch.attach(st, "job", jid, thread)
    return jid


dispatch.attach(st, "job", jid_fb, th_rest)
behind, free = queued("쉬는 일 다음 일", th_rest), queued("다른 AI 가 할 일", other)
started = []
w._slot = lambda jid: (started.append((jid, w.active[jid]["engine"])), w.active.pop(jid), st.update_job(jid, status="done", finished=time.time()))


def tick(n=1):
    for _ in range(n):
        w._dispatch()
        time.sleep(0.3)
    return started


ok(tick() == [(free, "claude")], "다른 일은 바로 시작: %s" % started)
ok(w.wait_reasons.get(jid_fb, "").startswith("한도가 풀리면 시작 · ") and w.wait_reasons.get(behind) == "같은 스레드 앞 일이 끝나면 시작", "쉬는 일과 같은 스레드의 뒤 일은 기다림: %s" % w.wait_reasons)
again = worker.Worker(st, w.plop_url)
ok(again._rested(st.job(jid_fb)) == w._rested(st.job(jid_fb)) > 0, "다시 켜도 그 일만 이어서 쉼")
st.update_job(jid_fb, quiet=True, want="claude")
ok(tick(2)[1:] == [(jid_fb, "claude"), (behind, "claude")], "사람이 AI 를 바꾸면 기다리지 않고 시작하고 뒤 일도 이어짐: %s" % started)
ok(jid_fb not in w.resting and not st.get("limit_rest"), "시작한 일은 쉬는 목록에서 빠짐")
late = queued("나중 일", other)
w._rest(late, time.time() + 900)
tick()
ok(late not in dict(started), "쉬는 동안은 시작하지 않음")
w.resting[late]["until"] = time.time() - 1
ok(late in dict(tick()), "때가 되면 시작")
w.cool["claude"] = w.cool["gemini"] = time.time() + 900
w._rest(queued("맡을 AI 가 없는 일", other), time.time() + 900)
ok(w.paused_until > time.time() and st.get("limit_wait"), "일할 AI 가 하나도 없으면 모두 쉼")
del w._slot
w.clear_cooldown()
ok(w.paused_until == 0 and not w.resting, "한도가 풀리면 모두 깨어남")

# ---- 10) 유료 AI 쿨다운 중 로컬 모델(Gemma)이 연결 끊김(down)으로 실패해도 한도 복구 대상으로 남는다
w.cool["claude"] = time.time() + 3600
w.cool["gemini"] = time.time() + 3600
me_down = st.add_talk("me", "로컬 꺼짐 때 보낸 질문")
rep_down = st.add_talk("hub", "", done=False, extra={"reply_to": me_down})
orig_local_start = engines.get("local").start


class _LocalDownRun:
    def events(self):
        yield {"t": "result", "ok": False, "text": "", "usage": {}, "fail": "down", "stderr": "connection refused"}

    def kill(self):
        pass


engines.get("local").start = lambda req: _LocalDownRun()
try:
    w._talk(rep_down, "로컬 꺼짐 때 보낸 질문", "app", True, None, None)
finally:
    engines.get("local").start = orig_local_start

r_down = st.q("SELECT * FROM talk WHERE id=?", (rep_down,))[0]
ok(r_down["failed"] == 1 and "사용 한도에 닿아" in r_down["text"],
   "유료 AI 쿨다운 중 로컬 모델이 down 으로 실패해도 한도 안내로 기록됨: %r" % r_down["text"])
ok(rep_down in dict(talkretry.candidates(st, ignore_gap=True)),
   "로컬 down 으로 끝난 한도 중 요청도 talkretry 복구 대상에 포함됨")

print("limit_recovery_test %d개 통과" % ok_n, flush=True)
os._exit(0)
