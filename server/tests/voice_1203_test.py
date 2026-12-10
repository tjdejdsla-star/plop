#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""voice-1203: plop 이 쓰는 글(이름 plop, 해요체)과 다시 켜기 알림.  python3 tests/voice_1203_test.py  (AI 를 부르지 않는다)"""
import os, sys, tempfile, time, subprocess
os.environ.setdefault("HUB_RAM_GATE", "0")
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import voice  # noqa: E402

FAIL = []


def check(name, ok, got=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  ← %r" % (got,)))
    if not ok:
        FAIL.append(name)


print("1. 이름")
check("플롭을 → plop 을", voice.say("넣으려고 플롭을 잠깐 다시 켜요.") == "넣으려고 plop 을 잠깐 다시 켜요.")
check("플롭화면 → plop 화면", voice.say("플롭화면에서 정리") == "plop 화면에서 정리")
check("플롭(plop) → plop", voice.say("1. 플롭(plop) 앱 화면") == "1. plop 앱 화면")
check("파일 이름·경로·꼬리표는 그대로", voice.say("`플롭-12-후.png` 와 ~/Work/drafts/플롭-12-최종.md, [플롭 피드백]")
      == "`플롭-12-후.png` 와 ~/Work/drafts/플롭-12-최종.md, [플롭 피드백]")
check("「일 제목」과 '프로젝트 이름'은 그대로(서버가 그 글자로 찾음)", voice.say("「플롭 버튼 고치기」 끝났어요. 이 부탁은 '플롭' 쪽으로 옮겨요.")
      == "「플롭 버튼 고치기」 끝났어요. 이 부탁은 '플롭' 쪽으로 옮겨요.")
check("홈 허브는 그대로", voice.say("홈 허브에 넣어 둔 규칙만 돌아가요.") == "홈 허브에 넣어 둔 규칙만 돌아가요.")

print("2. 자잘한 것")
check("오류 이름 떼기", voice.say("답하다가 문제가 생겼어요 (KeyError). 다시 물어봐 주세요.") == "답하다가 문제가 생겼어요. 다시 물어봐 주세요.")
check("한글 뒤 띄운 조사 붙이기", voice.say("plop 맥 앱 에 새 판을 넣었어요.") == "plop 맥 앱에 새 판을 넣었어요.")
check("라틴 글자 뒤 조사는 띄운 채", voice.say("Mac 에서 plop 을 켜요.") == "Mac 에서 plop 을 켜요.")
check("목록 제목 자르기", voice.short("일 목록이 플롭 방울에 가려져 굴절 투영되는게 아니고 굴절돼야 해", 30) == "일 목록이 플롭 방울에 가려져 굴절 투영되는게 아니고…")

print("3. 해요체")
pairs = [("이해했어. 기준을 정하는 방식이야.", "이해했어요. 기준을 정하는 방식이에요."),
         ("만들 수 있어. 구조 자체는 어렵지 않아.", "만들 수 있어요. 구조 자체는 어렵지 않아요."),
         ("10장짜리 게시물입니다.", "10장짜리 게시물이에요."), ("카드뉴스입니다.", "카드뉴스예요."),
         ("내용을 읽지 못했습니다. 바로 확인해 드리겠습니다.", "내용을 읽지 못했어요. 바로 확인해 드리겠어요."),
         ("색을 맞출 수 있게 했다 · 못 한 것: 아이폰이 연결되지 않음", "색을 맞출 수 있게 했어요 · 못 한 것: 아이폰이 연결되지 않았어요"),
         ("잘못 쉬던 판별을 고침", "잘못 쉬던 판별을 고쳤어요"), ("(앱 쪽은 추가로 고쳐야 함)", "(앱 쪽은 추가로 고쳐야 해요)"),
         ("확인이 필요함", "확인이 필요해요"), ("오늘 일정은 아래 3개야.", "오늘 일정은 아래 3개예요."),
         ("보고를 봐야 해.", "보고를 봐야 해요."), ("- **꽉 차 있어.** 다 하고 있어.", "- **꽉 차 있어요.** 다 하고 있어요."),
         ("일치합니다.", "일치해요."), ("화면을 찍은 스크린샷이다.", "화면을 찍은 스크린샷이에요."), ("할게.", "할게요."), ("할까?", "할까요?")]
for a, b in pairs:
    check("%s → %s" % (a, b), voice.say(a) == b, voice.say(a))
keep = ["사진 보관함.", "영어 단어.", "국어", "그렇습니다.", "쉽습니다.", "관심 분야.", "설정에 포함)", "끝났어요 · 그거 고민해봐",
        "일로 맡겼어요 · 안됨", "(1분 걸림)", "'고쳤다' 라고 적혔다고 해요.", "작업 폴더는 `~/x`이에요."]
for a in keep:
    check("그대로: %s" % a, voice.say(a) == a, voice.say(a))
check("쓰는 중(말끝 끔)에는 말끝을 안 건드림", voice.say("있어", polite_on=False) == "있어")

print("4. store 가 거르는 자리")
import store  # noqa: E402
st = store.Store(os.path.join(tempfile.mkdtemp(prefix="hubvoice"), "t.db"))
t1 = st.add_talk("hub", "플롭이 정리했어.")
t2 = st.add_talk("me", "플롭 고쳐줘")
rows = {r["id"]: r["text"] for r in st.q("SELECT id, text FROM talk")}
check("plop 말은 다듬음", rows[t1] == "plop 이 정리했어요.", rows[t1])
check("사용자 말은 그대로", rows[t2] == "플롭 고쳐줘", rows[t2])
st.set_talk(t1, "플롭이 쓰는 중이야", done=False)
check("쓰는 중에는 이름만", st.q("SELECT text FROM talk WHERE id=?", (t1,))[0]["text"] == "plop 이 쓰는 중이야")
st.set_talk(t1, "플롭이 다 썼어.", done=True)
check("다 쓰면 말끝까지", st.q("SELECT text FROM talk WHERE id=?", (t1,))[0]["text"] == "plop 이 다 썼어요.")
m1 = st.msg_send("plop", "플롭 아이폰 앱 에 새 판을 넣었다.")
m2 = st.msg_send("classroom", "학교 있는 동안 비 소식 없음")
msgs = {r["id"]: r["text"] for r in st.q("SELECT id, text FROM msgs")}
check("plop 알림은 해요체", msgs[m1] == "plop 아이폰 앱에 새 판을 넣었어요.", msgs[m1])
check("바깥 에이전트 글은 말끝 그대로", msgs[m2] == "학교 있는 동안 비 소식 없음", msgs[m2])

print("5. 다시 켜기 알림")
import worker, config  # noqa: E402
calls = []
subprocess.Popen = lambda *a, **k: calls.append(a)   # 진짜로 다시 켜지 않는다
worker.sys.platform = "darwin"
w = worker.Worker(st, "http://127.0.0.1:1")
w._restart_ok = lambda: True
n0 = len(st.q("SELECT id FROM talk"))
w.restart_wanted, w.restart_since = -1, time.time()
w._maybe_restart()
check("바깥 부탁(-1)은 대화에 적지 않음", len(st.q("SELECT id FROM talk")) == n0)
check("그래도 다시 켜기는 함", len(calls) == 1, calls)
w.restart_wanted = -1
w._maybe_restart()
check("다시 켜라고 시킨 뒤 1분 안의 부탁은 또 켜지 않음", len(calls) == 1, calls)
w.restarting = 0
j1 = st.x("INSERT INTO jobs(title, body, status, created) VALUES(?,?,?,?)", ("웹 단추 고치기", "[플롭 고치기] x", "done", time.time()))
w.restart_wanted = j1
w._maybe_restart()
rows = st.q("SELECT id, text FROM talk WHERE id>? ORDER BY id", (t2,))
check("고치기 일은 한 줄로 알림", len(rows) == 1 and rows[0]["text"] == "「웹 단추 고치기」\n고친 것을 넣느라 plop 을 잠깐 다시 켜요.", [dict(r) for r in rows])
w.restarting = 0
j2 = st.x("INSERT INTO jobs(title, body, status, created) VALUES(?,?,?,?)", ("서버 글 다듬기", "[플롭 고치기] y", "done", time.time()))
w.restart_wanted = j2
w._maybe_restart()
rows = st.q("SELECT id, text FROM talk WHERE id>? ORDER BY id", (t2,))
check("몇 분 안에 또 켜면 앞 줄에 일 이름만 더함", len(rows) == 1 and rows[0]["text"].startswith("「웹 단추 고치기」「서버 글 다듬기」"), [dict(r) for r in rows])

print("voice_1203_test: 실패 %d" % len(FAIL))
sys.exit(1 if FAIL else 0)
