#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""정해진 꼴의 말만 바로 처리하고 나머지는 대화 AI 가 읽는다 (plain.py, fast5-1223). 임시 폴더와 가짜 AI 만 쓴다.
  1) 진짜 server.py 에 여러 말을 보내 누가 받는지 본다 2) `[예약]` 줄 읽기 3) 예약을 말로 바꾸기 4) 기억하고 잊기 5) 메모 6) 던진 주소와 파일 7) 지켜보기
  python3 tests/plain_1223_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.error, urllib.request
from _tools import check
from datetime import datetime

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
os.environ["PLOP_TALK_FRONT"] = "1"
sys.path.insert(0, HERE)
sys.path.insert(0, PLOP)
import _kit
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plain-"))


def shim(name, script):
    with open(tmp + "/" + name, "w") as f:
        f.write('#!/bin/sh\nexec "%s" "%s/%s" "$@"\n' % (sys.executable, HERE, script))
    os.chmod(tmp + "/" + name, 0o755)
    return tmp + "/" + name


NOW = """메모: 우유 두 팩
메모 목록 보여줘
기억해 줘: 날씨는 서울 기준으로 알려 주기
뭘 기억하고 있어?
예약 목록
알림 소리 바꿔 줘
알림 설정 열어 줘
https://example.com/a"""
READ = """방금 만든 표 엑셀로 저장해 줘
지금까지 얘기한 거 정리해서 메모해 줘
아까 그 조리법 재료만 뽑아서 메모장에 적어 줘
메모 앱 하나 만들어 줘
비밀번호는 어디에 저장해 두는 게 안전해?
항상 위에 떠 있는 타이머 앱 만들어 줘
매번 로그인해야 하는데 이거 고쳐 줘
앞으로 여행 갈 때 쓸 짐 목록 만들어 줘
나 요즘 약속을 자꾸 까먹어
내가 뭘 좋아하는지 기억해서 저녁 메뉴 추천해 줘
매일 아침 8시에 날씨 알려 줘
30분 뒤에 빨래 꺼내라고 알려 줘
내일 3시 회의 자료 만들어 줘
매주 월요일마다 회의가 있어서 피곤해
2번 빼 줘
예약 취소해 줘
방금 거 잊어 줘
아니
설정 화면 디자인 좀 다듬어 줘
이 앱에 알림 기능 추가해 줘
알림이 왜 이렇게 많이 와?
구글 캘린더 연결하면 뭐가 좋아?
노션 연결해서 할 일 가져와 줘
부동산 에이전트한테 보낼 메일 써 줘
세탁기 멈추면 알려 줘
서버 꺼지면 알려 주는 앱 만들어 줘
온라인 쇼핑몰 홈페이지 코드 고쳐 줘
https://example.com/plugin/abc 이 스킬 추가해 줘
https://example.com/a 바탕화면에 저장해 줘
save this as a pdf
every monday send me the sales report"""

port = _kit.free_port()
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_SERVER_PORT=str(port), PLOP_CLAUDE=shim("claude", "fake_claude.py"), PLOP_AGY=shim("agy", "fake_agy.py"),
           PLOP_SESSIONS_DIR=tmp + "/sessions", PLOP_RAM_GATE="0", PLOP_PROBE="0", PLOP_SELF_RESTART="0", PLOP_SUGGEST_CLOCK="0", PLOP_LINK_OFFLINE="1", PYTHONDONTWRITEBYTECODE="1")
for d in ("/Work/_AI작업실", "/data", "/sessions", "/one"):
    os.makedirs(tmp + d)
CONF = {"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "notify": {"quiet": ""}, "lang": "ko", "roles": {r: ["claude"] for r in ("plan", "talk", "review", "gate", "line")}}
for d in ("/data", "/one"):
    json.dump(CONF, open(tmp + d + "/config.json", "w"))


def capture(text):
    req = urllib.request.Request("http://127.0.0.1:%d/capture" % port, data=json.dumps({"text": text}).encode(), headers={"Content-Type": "application/json"})
    try:
        with urllib.request.urlopen(req, timeout=20) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        return json.loads(e.read() or b"{}")


print("1. 누가 받는가")
srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(tmp + "/server.log", "w"))
srv.stdout.readline()
try:
    got = {t: capture(t) for t in (NOW + "\n" + READ).splitlines()}
    to = {t: (r.get("route") or {"to": "talk" if r.get("open") else None}).get("to") for t, r in got.items()}
    check("정해진 꼴은 AI 를 기다리지 않는다 (%d)" % len(NOW.splitlines()), all(to[t] == "talk" for t in NOW.splitlines()), {t: got[t] for t in NOW.splitlines() if to[t] != "talk"})
    check("다른 말이 섞이면 AI 가 읽고 정한다 (%d)" % len(READ.splitlines()), all(to[t] == "pending" for t in READ.splitlines()), {t: got[t] for t in READ.splitlines() if to[t] != "pending"})
finally:
    srv.terminate()
    srv.wait(timeout=10)

os.environ.update(PLOP_DATA=tmp + "/one", PLOP_CONFIG=tmp + "/one/config.json", PLOP_WORK_DIR=tmp + "/Work")
import config
config.reload()
import aboutme, dropin, keep, linkmemo, plain, rules, schedule, signals, store, when   # noqa: E402

st = store.Store(tmp + "/one/plop.db", owner=True)
WED = datetime(2026, 12, 23, 10, 0)


class Reader:
    """쓸 대화 AI 가 있는 worker."""
    store = st
    capture = None

    def reads(self, *a):
        return True


sch = schedule.SCH = schedule.Scheduler(st, Reader(), tick=3600, now=lambda: WED)
newest = lambda: max(sch.rows(), key=lambda r: r["id"])

print("2. `[예약]` 줄 읽기")
BOOK = [   # AI 가 쓴 줄 → (하는 일, 언제, 종류)
    ("매일 오전 8시 | 날씨 알려 줘", "날씨 알려 줘", "매일 오전 8시", "run"),
    ("매주 월·수·금 9:00 | 할 일 정리해 줘", "할 일 정리해 줘", "매주 월·수·금요일 오전 9시", "run"),
    ("평일 7시 30분 | 뉴스 세 줄로 정리해 줘", "뉴스 세 줄로 정리해 줘", None, "run"),
    ("매월 말일 오후 6시 | 카드값 정리해 줘", "카드값 정리해 줘", None, "run"),
    ("30분 후 | 알림: 빨래 꺼내기", "빨래 꺼내기", None, "remind"),
    ("12/24 09:00 | 알림: 케이크 찾기", "케이크 찾기", None, "remind"),
    ("2026-12-24 21:00 | 택배 조회해 줘", "택배 조회해 줘", None, "run"),
    ("2026-12-26 오후 3시 | 알림: 약국 가기", "약국 가기", "12월 26일 토요일 오후 3시", "remind"),
    ("내일 오전 9시에 택배 조회해 줘", "택배 조회해 줘", None, "run"),   # 가운데 줄을 빠뜨려도
]
for line, text, say, kind in BOOK:
    out = sch.book(line)
    r = newest()
    check(line, out and out.startswith("예약했어요(%d번)." % r["id"]) and (r["text"], r["kind"]) == (text, kind) and say in (None, r["say"]), (out, r))
check("때를 알 수 없는 줄은 못 읽는다고 돌려준다(부르는 쪽이 일로 맡긴다)", sch.book("언젠가 여유 있을 때 | 사진 정리하기") is None and len(sch.rows()) == len(BOOK))
check("AI 가 때를 못 옮겼으면 사용자가 한 말에서 찾는다", "내일" in (sch.book("그때 | 우산 챙기라고 알려 주기", said="내일 아침 8시에 우산 챙기라고 알려 줘") or ""), newest())

DAYS = (("12월 26일(토) 오후 3시 결혼식", "2026-12-26", "15:00"), ("26일(토) 3시 결혼식", "2026-12-26", "15:00"), ("1월 3일(일) 오전 11시 결혼식", "2027-01-03", "11:00"),
        ("2026. 12. 26.(토) 15:00 결혼식", "2026-12-26", "15:00"), ("2027-01-05 오전 10시 30분 결혼식", "2027-01-05", "10:30"), ("2026년 12월 26일 토요일 오후 3시 결혼식", "2026-12-26", "15:00"),
        ("12월 26일 토 오후 3시 결혼식", "2026-12-26", "15:00"), ("12월 26일(토) 결혼식", "2026-12-26", None), ("26일 일 끝내기", "2026-12-26", None))
got = [(rules.due(t, WED) or {}) for t, _, _ in DAYS]
check("요일을 덧붙이거나 해까지 적은 날짜", [(g.get("day"), g.get("time")) for g in got] == [(d, h) for _, d, h in DAYS] and all(g["rest"] in ("결혼식", "일 끝내기") for g in got), got)
check("지난해 날짜는 올해로 읽지 않는다", rules.due("2025년 12월 26일 3시 결혼식", WED) is None and when.find("예약: 2025.12.26 3시 꽃 보내 줘", WED) is None and keep.read("2025.12.26 3시", WED) is None)
check("숫자로만 적은 날짜의 예약도 오늘로 읽지 않는다", [(sch.read_line(t) or {}).get("say") for t in ("예약: 12.26(토) 15:00 꽃 보내 줘", "12/26 15:00에 택배 조회해 줘")] == ["12월 26일 토요일 오후 3시"] * 2)

print("3. 예약을 말로 바꾸기")
a, b = sorted(r["id"] for r in sch.rows())[:2]
check("때만", "매일 오전 7시: 날씨 알려 줘" in sch.book("%d번 | 매일 오전 7시" % a) and (sch.row(a)["say"], sch.row(a)["text"]) == ("매일 오전 7시", "날씨 알려 줘"), sch.row(a))
check("할 일까지", sch.book("%d번 | 매일 오전 7시 | 날씨와 미세먼지 알려 줘" % a) and sch.row(a)["text"] == "날씨와 미세먼지 알려 줘", sch.row(a))
for cell, want in (("부산 날씨 알려 줘", ("매일 오전 7시", "부산 날씨 알려 줘")), ("매일 오전 6시 서울 날씨 알려 줘", ("매일 오전 6시", "서울 날씨 알려 줘")), ("그대로 | 오늘 서울 날씨 알려 줘", ("매일 오전 6시", "오늘 서울 날씨 알려 줘")),
                   ("오늘 대전 날씨 알려 줘", ("매일 오전 6시", "오늘 대전 날씨 알려 줘")), ("매일 오전 7시 | 날씨와 미세먼지 알려 줘", ("매일 오전 7시", "날씨와 미세먼지 알려 줘"))):
    out = sch.book("%d번 | %s" % (a, cell))
    check("바꾼 것만 적은 줄: " + cell, out and (sch.row(a)["say"], sch.row(a)["text"]) == want, (out, sch.row(a)))
check("바꾼 때를 알 수 없으면 할 일로 적지 않는다", sch.book("%d번 | 언젠가 여유 있을 때" % a) is None and sch.row(a)["text"] == "날씨와 미세먼지 알려 줘", sch.row(a))
c = next(r["id"] for r in sch.rows() if r["text"] == "케이크 찾기")
check("알림은 알릴 말만 바뀐다", [sch.book("%d번 | %s" % (c, w)) and (sch.row(c)["kind"], sch.row(c)["text"]) for w in ("알림: 케이크와 초 찾기", "촛대 찾기", "2026-12-24 10:00 | 알림: 케이크 찾기")]
      == [("remind", "케이크와 초 찾기"), ("remind", "촛대 찾기"), ("remind", "케이크 찾기")], sch.row(c))
check("알림을 맡기는 일로 바꾼다", sch.book("%d번 | 택배 조회해 줘" % c) and (sch.row(c)["kind"], sch.row(c)["text"]) == ("run", "택배 조회해 줘") and sch.book("%d번 | 알림: 케이크 찾기" % c) and sch.row(c)["kind"] == "remind", sch.row(c))
check("현황에서는 알리기만 하는 예약이 보인다", any(x.startswith("- 예약 %d번. " % c) and x.endswith(": 알림: 케이크 찾기") for x in sch.brief(50)), sch.brief(50))
check("멈추고 다시 켜고 지운다", [sch.book("%d번 %s" % (b, w)) and sch.row(b)["status"] for w in ("멈추기", "다시 켜기", "취소")] == ["paused", "on", "cancelled"], sch.row(b))
check("지운 예약은 바꾸지 않는다", sch.book("%d번 | 매일 오전 7시" % b) is None and sch.row(b)["status"] == "cancelled")
n = len(sch.rows())
ev = keep.put(st, "치과 가기", hint="2026-12-24 15:00", now=WED)
i = newest()["id"]
check("일정은 이름 그대로 날과 시각이 바뀐다", len(sch.rows()) == n + 1 and "일정" in "".join(sch.brief(50)) and sch.book("%d번 | 2026-12-28 11:00" % i)
      and [json.loads(sch.row(i)["rule"])["event"][k] for k in ("title", "day", "time")] == ["치과 가기", "2026-12-28", "11:00"], sch.row(i))
event = lambda: tuple(json.loads(sch.row(i)["rule"])["event"][k] for k in ("title", "day", "time"))
moved = [(sch.book("%d번 | %s" % (i, w)) and event()[1:]) for w in ("오후 3시", "12월 29일", "2026-12-28 오전 11시")]
check("일정은 시각만, 날만, 둘 다 바꿀 수 있다", moved == [("2026-12-28", "15:00"), ("2026-12-29", "15:00"), ("2026-12-28", "11:00")], moved)
check("일정의 이름만", sch.book("%d번 | 안과 가기" % i) and event() == ("안과 가기", "2026-12-28", "11:00"), sch.row(i))
check("현황에는 번호, 때, 할 일이 한 줄씩", "- 예약 %d번. 매일 오전 7시: 날씨와 미세먼지 알려 줘" % a in sch.brief(50), sch.brief(50))
check("바로 앞이 예약 얘기일 때만 '2번 빼 줘'를 바로 한다", not sch.plainly("2번 빼 줘"))
st.add_talk("hub", sch.list_text())
check("예약 목록을 본 다음에는 바로", sch.plainly("2번 빼 줘"))
TOLD = {"약 먹으라고 알려 줘": "약 먹기", "빨래 꺼내라고 알려 줘": "빨래 꺼내기", "스티커 붙이라고 말해 줘": "스티커 붙이기", "열쇠 반납하라고 알려 줘": "열쇠 반납", "일어나라고 깨워 줘": "일어나기",
        "회의 있다고 알려 줘": "회의 있다", "이제 나가자고 알려 줘": "이제 나가자", "오늘 쉬는 날이라고 알려 줘": "오늘 쉬는 날", "회의라고 알려 줘": "회의", "엄마가 온다고 했다고 알려 줘": "엄마가 온다고 했다"}
check("AI 가 없을 때도 알릴 말이 잘리지 않는다", {t: schedule._remind_text(t) for t in TOLD} == TOLD, {t: schedule._remind_text(t) for t in TOLD if schedule._remind_text(t) != TOLD[t]})

TIME = {"내일 아침에 다시 보내 줘": 1, "이 공연 표 열리는 날 챙겨 줘": 1, "할인 시작하면 말해 줘": 1, "3번 예약 취소": 1, "remind me at 3": 1, "가격만 뽑아 줘": 0, "이거 어때?": 0, "날씨 어때": 0, "번역해 줘": 0}
check("때를 말했는가", all(schedule.asks_time(t) == bool(v) for t, v in TIME.items()), {t: schedule.asks_time(t) for t in TIME})

print("4. 기억하고 잊기")
items = lambda: [x["text"] for x in aboutme._load(st)["items"]]
said = lambda ans, me: aboutme.learn(st, ans, said=me)
check("기억해 달라고 했으면 적고 알리기만 한다", said("[기억] 채식을 한다", "나 채식하는 거 기억해 둬") == ("", ["기억해 둘게요: 채식을 한다"]) and items() == ["채식을 한다"], items())
shown, notes = said("좋은 생각이에요.\n[기억] 서울에 산다", "서울은 오늘 춥네")
check("스스로 알아챈 것은 빼는 길도 알린다", shown == "좋은 생각이에요." and "잊어 줘" in notes[0] and len(items()) == 2, notes)
num = {x["text"]: x["id"] for x in aboutme._load(st)["items"]}
check("번호로 지운다", said("[기억 %d] 지우기" % num["채식을 한다"], "그건 잊어 줘") == ("", ["잊었어요: 채식을 한다"]) and items() == ["서울에 산다"], items())
check("번호로 바꾼다", said("[기억 %d] 부산에 산다" % num["서울에 산다"], "나 부산으로 이사했어, 기억해")[0] == "" and items() == ["부산에 산다"], items())
check("없는 번호면 지울 것이 없다고 답한다", said("[기억 99] 지우기", "그건 잊어 줘") == ("", ["지울 기억이 없어요."]) and items() == ["부산에 산다"])
conf = lambda **me: (json.dump(dict(CONF, me=me), open(tmp + "/one/config.json", "w")), config.reload())
conf(learn="off")
check("스스로 적기를 끄면 부탁한 것만 적는다", said("[기억] 커피를 좋아한다", "커피 맛있다")[1] == [] and said("[기억] 답은 짧게 한다", "앞으로 답은 짧게 해 줘")[1] and items() == ["부산에 산다", "답은 짧게 한다"], items())
check("그때는 스스로 적으라고 하지 않는다", "스스로 알게 된 것은 적지 않는다" in aboutme.context(st, "안녕", "talk") and "[기억 3] 지우기" in aboutme.context(st, "안녕", "talk"))
conf(on=False)
check("기억하기를 끄면 켜는 곳을 알려 준다", "설정에서 기억하기를 켜면" in aboutme.context(st, "안녕", "talk") and said("[기억] 새 것", "기억해 줘") == ("", [aboutme.OFF_SAY]))
conf()
last = lambda t: st.add_talk("hub", t)
last("네, 알겠어요.")
check("앞말이 기억 얘기가 아니면 '방금 거 잊어 줘'는 AI 가", not aboutme.plainly(st, "방금 거 잊어 줘", {"op": "forget_last"}))
last("기억해 둘게요: 부산에 산다")
check("방금 적었으면 바로", aboutme.plainly(st, "방금 거 잊어 줘", {"op": "forget_last"}))

print("5. 메모")
got = keep.put(st, "메모: 공연은 12월 30일 저녁 7시로 바뀜", now=WED)
check("'메모:' 로 넘긴 글은 날짜가 들어 있어도 메모", got["to"] == "memo" and "12월 30일" in got["title"], got)
got = keep.put(st, "12월 30일 저녁 7시 공연 가기", now=WED)
check("몸으로 갈 약속은 일정", got["to"] == "schedule", got)
for t, yes in (("https://example.com/a 저장해 줘", True), ("이 링크 나중에 보게 메모해 줘 https://example.com/a", True), ("https://example.com/a 바탕화면에 저장해 줘", False),
               ("https://example.com/a 요약해서 저장해 줘", False), ("https://example.com/a 신기하네", False)):
    check("담아만 두라는 말인가: " + t, linkmemo.only_keeps(t) == yes)

print("6. 던진 주소와 파일")
PIC = "\n\n[첨부]\n- 사진: /tmp/a.jpg"
for t, att, yes in (("https://example.com/a", "", True), ("이거 뭐야? https://example.com/a", "", True), ("https://example.com/a 이 스킬 추가해 줘", "", False), ("이거 뭐야?", PIC, True),
                    ("첨부한 것을 보고 알아서 처리해 줘.", PIC, True), ("배경 지워 줘", PIC, False), ("글자 읽어 줘", PIC, False)):
    check("%s: %s%s" % ("던지기만" if yes else "시킨 말이 있음", t, " + 사진" if att else ""), bool(dropin.thrown(t, att)) == yes, dropin.thrown(t, att))
check("AI 가 없을 때는 예전처럼 짧은 말도 던진 것으로", bool(dropin.thrown("배경 지워 줘", PIC, by_ai=False)))

print("7. 지켜보기")
hit = lambda t: signals.words(st, t, any_url=False, sure=True)
check("있는 서버를 말한 것이 아니면 AI 가 읽는다", hit("세탁기 멈추면 알려 줘") is None and hit("서버 꺼지면 알려 주는 앱 만들어 줘") is None)
check("이름의 일부만 같아서는 그 서버가 아니다", signals._is_name("블로그", "블로그") and signals._is_name("블로그", "내 블로그") and not signals._is_name("블로그 방문자 수", "블로그"))

print("8. 말 전체가 그 명령뿐인가")
for t, yes in (("알림 소리 바꿔 줘", True), ("알림 소리 좀 바꿔 줄래?", True), ("알림 소리 바꾸고 싶어", True), ("알림 소리 어울리는 거 추천해 줘", False), ("알림 소리가 왜 안 나?", False)):
    check(t, plain.only(t, r"알림\s*소리", r"바꿔|바꾸|열어") == yes)
print("모두 통과 (%d)" % check.n)
