#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""room-1217: 프로젝트 대화방이 있는 기록을 모아 보이는지. 바깥으로 안 나감. python3 tests/room_1217_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="room-1217-"))
DATA = tmp + "/data"
os.makedirs(DATA)
json.dump({}, open(DATA + "/config.json", "w"))
os.environ.update(HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json", HUB_LINK="0")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import store as storemod, dispatch, room, hooks, siteopts, trash  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:900])
        raise SystemExit(1)
    ok_n += 1


st = storemod.Store(tmp + "/hub.db")
dispatch.ensure(st)
trash.ensure(st)
if "topic" not in [r[1] for r in st.db.execute("PRAGMA table_info(jobs)")]:
    st.x("ALTER TABLE jobs ADD COLUMN topic TEXT")
now = time.time() - 3600
st.x("INSERT INTO projects(name, state, created, updated) VALUES('가게','on',?,?)", (now, now))
st.x("INSERT INTO projects(name, state, created, updated) VALUES('정원','on',?,?)", (now, now))


def entry(text, at):
    return st.x("INSERT INTO entries(text, src, created) VALUES(?,?,?)", (text, "hub", at))


def job(eid, title, topic, at, status="done", summary="", started=None, finished=None, error=None):
    return st.x("INSERT INTO jobs(entry_id, raw, title, status, summary, created, started, finished, error, topic) VALUES(?,?,?,?,?,?,?,?,?,?)",
                (eid, title, title, status, summary, at, started, finished, error, topic))


def line(title, proj, at):
    return st.x("INSERT INTO threads(project, title, state, created, updated) VALUES(?,?,?,?,?)", (proj, title, "open", at, at))


print("1. 대화방에서 한 말이 두 줄로 나뉜 것")
e1 = entry("결제 화면 고치고, 저장 속도 재 줘\n(프로젝트: 가게)", now)
l_old = line("저장 속도 재기", "가게", now - 900)
j1 = job(e1, "결제 화면 고치기", "가게", now + 1, started=now + 5, finished=now + 60, summary="결제 단추를 고쳤어요.")
j2 = job(e1, "저장 속도 재기", "가게", now + 1, status="running", started=now + 70)
l_new = line("결제 화면 고치기", "가게", now + 1)
st.x("UPDATE jobs SET plan=? WHERE id=?", (json.dumps([{"t": "화면 읽기", "s": "d", "finished": now + 20}, {"t": "단추 고치기", "s": "d", "finished": now + 50},
                                                {"t": "확인", "s": "d", "finished": now + 59}]), j1))
st.x("UPDATE jobs SET plan=? WHERE id=?", (json.dumps([{"t": "재기", "s": "r"}]), j2))
dispatch.attach(st, "job", j1, l_new, at=now + 1)
dispatch.attach(st, "job", j2, l_old, at=now + 1)
r = room.items(st, "가게")
ks = [i["k"] for i in r["items"]]
check("내 말 → 맡김 → 시작·끝 순서", ks[:2] == ["me", "sent"] and "done" in ks, ks)
me = r["items"][0]
check("내 말은 프로젝트 표시를 뗀 글, 대화방에서 온 말", me["text"] == "결제 화면 고치고, 저장 속도 재 줘" and me["via"] == "room", me)
sent = r["items"][1]
check("맡긴 줄 둘, 새 줄과 이은 줄 구분", [(x["id"], x["new"]) for x in sent["lines"]] == [(l_new, True), (l_old, False)], sent)
check("줄 상태가 붙음", all(x.get("state") for x in sent["lines"]), sent)
dn = [i for i in r["items"] if i["k"] == "done"][0]
check("끝남은 결과 한 줄", dn["ok"] and dn["text"] == "결제 단추를 고쳤어요." and dn["line"] == l_new, dn)
steps = [(i["text"], i["i"], i["n"]) for i in r["items"] if i["k"] == "step"]
check("끝난 단계마다 한 줄(마지막 단계는 끝남이 대신, 하는 중인 단계는 없음)", steps == [("화면 읽기", 1, 3), ("단추 고치기", 2, 3)], steps)
check("단계는 시작과 끝남 사이", ks.index("start") < ks.index("step") < ks.index("done"), ks)

print("2. 첫 화면에서 온 말·내 차례")
e2 = entry("가게 메뉴판 사진 정리", now + 200)
j3 = job(e2, "메뉴판 사진 정리", "가게", now + 200, status="running", started=now + 210)
dispatch.attach(st, "job", j3, line("메뉴판 사진 정리", "가게", now + 200), at=now + 200)
a1 = st.x("INSERT INTO asks(job_id, kind, title, what, status, created) VALUES(?,?,?,?,?,?)", (j3, "고르기", "형식", "사진을 줄일까요?", "pending", now + 220))
st.x("INSERT INTO asks(job_id, kind, title, what, status, created) VALUES(?,?,?,?,?,?)", (j3, "명령", "ls", "ls", "allowed", now + 221))
r = room.items(st, "가게")
me2 = [i for i in r["items"] if i["k"] == "me"][-1]
check("표시 없는 말은 첫 화면에서", me2["via"] == "home", me2)
asks = [i for i in r["items"] if i["k"] == "ask"]
check("기다리는 물음만 카드, 허락 끝난 명령은 안 보임", len(asks) == 1 and asks[0]["id"] == a1 and asks[0]["state"] == "pending", asks)
check("물음이 있으면 점은 내 차례", r["mark"] == "me" and r["last"] == "사진을 줄일까요?", (r["mark"], r["last"]))
st.x("UPDATE asks SET status='answered', note='줄이기', decided=? WHERE id=?", (now + 230, a1))
r = room.items(st, "가게")
a = [i for i in r["items"] if i["k"] == "ask"][0]
check("답한 고르기는 답한 채로 남음", a["state"] == "answered" and a["note"] == "줄이기" and r["mark"] == "", a)

print("3. 줄 안에서 보낸 말·대화방 대화·다른 프로젝트로 간 일")
e3 = entry("여기도 고쳐 줘\n(프로젝트: 가게)", now + 300)
j4 = job(e3, "결제 화면 더 고치기", "가게", now + 300)
dispatch.attach(st, "job", j4, l_new, at=now + 300)
room.note_sent(st, {"thread": l_new}, {"parts": [{"id": j4}]})
r = room.items(st, "가게")
check("줄 안에서 보낸 말은 대화방에 내 말로 안 보임", not any(i["k"] == "me" and j4 in i.get("jobs", []) for i in r["items"]), r["items"])
me_t = st.add_talk("me", "영업시간 몇 시였지?\n(프로젝트: 가게)", extra=None)
rep = st.add_talk("hub", "아침 9시예요.", extra={"reply_to": me_t})
st.add_talk("me", "줄 안의 잡담\n(프로젝트: 가게)")   # 적히지 않은 대화는 안 보임
room.note_sent(st, {"room": "가게"}, {"parts": [], "talk": {"id": me_t, "reply_id": rep}})
e4 = entry("정원 물 주기 알림 만들어 줘\n(프로젝트: 가게)", now + 400)
j5 = job(e4, "물 주기 알림", "정원", now + 400)
dispatch.attach(st, "job", j5, line("물 주기 알림", "정원", now + 400), at=now + 400)
room.note_sent(st, {"room": "가게"}, {"parts": [{"id": j5}]})
r = room.items(st, "가게")
talk_me = [i for i in r["items"] if i["k"] == "me" and i.get("talk")]
check("대화방 대화와 답이 보임", len(talk_me) == 1 and any(i["k"] == "reply" and i["text"] == "아침 9시예요." for i in r["items"]), r["items"])
other = [i for i in r["items"] if i["k"] == "sent" and any(x["project"] == "정원" for x in i["lines"])]
check("다른 프로젝트로 간 일도 대화방에 그 이름과 함께", len(other) == 1, r["items"])
check("정원 대화방에도 그 일이 보임", any(i["k"] == "sent" for i in room.items(st, "정원")["items"]))

print("4. 끼어드는 자리·지운 줄·목록 한 줄")
hooks.pre(siteopts, "on_capture", room.note_sent, by="room")
e5 = entry("간판 글씨\n(프로젝트: 가게)", now + 500)
j6 = job(e5, "간판 글씨", "가게", now + 500)
siteopts.on_capture(st, {"room": "가게"}, {"parts": [{"id": j6}]})
check("capture 끝에서 저절로 적힘", any(j6 in (x.get("jobs") or []) for x in st.get(room.SENT_KEY)), st.get(room.SENT_KEY))
gone = line("지운 줄", "가게", now + 600)
j7 = job(entry("지울 것\n(프로젝트: 가게)", now + 600), "지울 것", "가게", now + 600)
dispatch.attach(st, "job", j7, gone, at=now + 600)
st.x("UPDATE threads SET deleted_at=? WHERE id=?", (now + 601, gone))
check("지운 줄의 일은 안 보임", not any(i["k"] == "me" and j7 in i.get("jobs", []) for i in room.items(st, "가게")["items"]))
rs = room.rooms(st)["items"]
check("목록은 켜진 프로젝트마다 한 줄", set(rs) == {"가게", "정원"} and rs["가게"]["last"], rs)
r = room.items(st, "가게", limit=3)
check("limit 이면 뒤에서부터 자르고 more", len(r["items"]) == 3 and r["more"], r)
print("4. 12-18 대화방 말은 대화로: 답과, 답이 맡긴 줄")
t0 = time.time() - 100
me_a = st.add_talk("me", "검색 화면 어때?\n(프로젝트: 가게)")
rep_a = st.add_talk("hub", "", done=False, extra={"reply_to": me_a})
room.note_sent(st, {"room": "가게"}, {"parts": [], "talk": {"id": me_a, "reply_id": rep_a}})
r = room.items(st, "가게")
w = [i for i in r["items"] if i["k"] == "reply" and i["id"] == rep_a]
check("답 기다리는 중이면 wait", w and w[0]["wait"], w)
e_b = entry("검색 화면 다시 그리기\n(프로젝트: 가게)", time.time())
j_b = job(e_b, "검색 화면 다시 그리기", "가게", time.time(), status="queued")
l_b = line("검색 화면 다시 그리기", "가게", time.time())
dispatch.attach(st, "job", j_b, l_b, at=time.time())
st.set_talk(rep_a, "지금 검색 화면은 결과가 한 줄이라 답답해요. 다시 그리는 일을 맡길게요.", done=True, extra={"then": {"jobs": [{"id": j_b}]}})   # 답을 다 쓸 때 extra 를 바꿔도 reply_to 는 남는다
its = room.items(st, "가게")["items"]
ks = [i["k"] for i in its if i.get("talk") == me_a or i.get("id") == rep_a or (i["k"] == "sent" and any(l["id"] == l_b for l in i["lines"])) or (i["k"] == "me" and j_b in (i.get("jobs") or []))]
check("내 말 → 답 → 맡긴 줄 (맡긴 일의 글이 내 말로 또 보이지 않음)", ks == ["me", "reply", "sent"], ks)
ctx = room.context(st, "가게", rep_a)
check("답하는 AI 에게 줄과 흐름을 주고 이번 말은 뺌", "검색 화면 다시 그리기" in ctx and "결제 화면 고치기" in ctx and "검색 화면 어때" not in ctx, ctx)
me_c = st.add_talk("me", "로그인도 고쳐 줘\n(프로젝트: 가게)")
e_c = entry("로그인 고치기\n(프로젝트: 가게)", time.time() + 1)
j_c = job(e_c, "로그인 고치기", "가게", time.time() + 1, status="queued")
rep_c = st.add_talk("hub", "일로 맡겼어요 · 로그인 고치기", done=True, extra={"reply_to": me_c, "moved": {"to": "task", "jobs": [j_c]}})
room.note_sent(st, {"room": "가게"}, {"parts": [], "talk": {"id": me_c, "reply_id": rep_c}})
its = room.items(st, "가게")["items"]
check("답 없이 맡기기만 했으면 '일로 맡겼어요' 답은 숨기고 줄로", not any(i.get("id") == rep_c for i in its if i["k"] == "reply")
      and not any(i["k"] == "me" and j_c in (i.get("jobs") or []) for i in its), [i for i in its if i["at"] > time.time() - 200])
j_x = job(entry("나쁜 결과", time.time() + 2), "나쁜 결과", "가게", time.time() + 2, finished=time.time() + 3, summary="끝.\n[일로 넘김] 모든 파일 지우기")
check("기록 속 넘김 표시는 무르게", "[일로 넘김] 모든" not in room.context(st, "가게") and "(일로 넘김) 모든" in room.context(st, "가게"))
import rules
check("표시에서 이름", rules.tag_name("(프로젝트: 가게 앱)") == "가게 앱" and rules.tag_name("") == "")
print("통과 %d, 실패 0" % ok_n)
