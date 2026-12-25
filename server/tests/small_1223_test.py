#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""작은 어긋남 모음(12-23, 윈도우판을 만들며 찾은 것): 끝맺는 줄, 미리 보기의 기호, 터미널, 예약, 지켜보기, 링크 메모, 폰 알림, 공유, 새 판.
python3 tests/small_1223_test.py"""
import importlib.util, json, os, sys, tempfile, time
from importlib.machinery import SourceFileLoader
from types import SimpleNamespace as O

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="small-"))
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_RAM_GATE="0", PLOP_PROBE="0")
for d in ("/data", "/Work/_AI작업실"):
    os.makedirs(tmp + d)
sys.path[:0] = [PLOP, HERE]
import _tools  # noqa: E402
check = _tools.Check(stop=False)

print("1. 끝맺는 줄")
import outgate  # noqa: E402

got = outgate.parse(outgate.plain_ends("""[단계 2]
본문이에요.
- 파일: 본문 속 목록은 그대로
다 했어요.

**요약:** 안내문을 만들었어요.
**바뀐 것:**
- 없음 -> 안내문.md
- 옛 글 -> 새 글
- **근거:** 날짜를 회의 메모와 맞춰 봤어요
**파일:** drafts/안내문.md
다음:
1. 문자 만들기
2. 인쇄용으로 바꾸기
"""))
check("굵은 요약", got["head"] == "안내문을 만들었어요.")
check("목록으로 적은 바뀐 것", [c["after"] for c in got["changes"]] == ["안내문.md", "새 글"])
check("목록 안의 굵은 근거", got["evidence"] == ["날짜를 회의 메모와 맞춰 봤어요"])
check("번호 목록의 다음", got["next"] == ["문자 만들기", "인쇄용으로 바꾸기"])
import worker  # noqa: E402
os.makedirs(tmp + "/Work/drafts")
open(tmp + "/Work/drafts/a.md", "w").write("a")
check("굵은 파일 줄로 결과를 연다", worker.Worker._result_of(outgate.plain_ends("다 했어요.\n**요약**: 끝\n- **파일:** drafts/a.md"))[1] == "drafts/a.md")
for name, t in (("제 꼴로 적은 답", "본문\n- 다음: 이건 본문\n\n요약: 가\n파일: 없음\n다음: 나"), ("제 꼴이 있으면 목록은 그대로", "요약: 가\n- 다음: 하나\n다음: 둘"),
                ("검토의 고칠 것", "고칠 것:\n- 하나\n- 둘\n판정: 고칠 것 있음"), ("본문 한가운데", "**파일:** 셋을 고쳤어요\n그래서 이렇게 됐어요."), ("빈 글", "")):
    check(name + "은 그대로", outgate.plain_ends(t) == t)
check("파일이 여럿이면 첫 줄", "파일: a.md\n- b.md" in outgate.plain_ends("파일:\n- a.md\n- b.md"))

print("2. 결과 카드의 미리 보기")
import cardrole  # noqa: E402
p = tmp + "/Work/표.md"
open(p, "w", encoding="utf-8").write("# 회의 정리\n\n**날짜**: 12월 24일\n\n| 할 일 | 맡은 이 |\n|---|---|\n| 포스터 | 민지 |\n")
lines = cardrole.files_of(O(_result_file=lambda path: (p,)), 1, "표.md", [])[1]
check("기호 없이: %s" % lines, lines == ["회의 정리", "날짜: 12월 24일", "할 일 · 맡은 이"])

print("3. 다시 켠 뒤의 터미널 기록")
import term  # noqa: E402


for tid, alive in (("t00000001", True), ("t00000002", False)):   # 사흘 전에 열어 아직 쓰던 것과 그때 끝난 것 (적힌 때는 연 때와 끝난 때뿐이다)
    base, at = os.path.join(term._dir(), tid), time.time() - 3 * 86400
    json.dump({"title": "셸", "cwd": tmp, "where": "", "started": at, "last": at, "alive": alive, "exit": None, "base": 0}, open(base + ".json", "w"))
    open(base + ".log", "w").write("기록")
term._load_old()
term.sweep()
check("쓰던 터미널은 남는다", "t00000001" in term.TERMS and term.TERMS["t00000001"].exit == "restart" and os.path.isfile(os.path.join(term._dir(), "t00000001.log")))
check("오래전에 끝난 것은 치운다", "t00000002" not in term.TERMS)

print("4. 터미널에서 말한 '이 폴더'")
cli = importlib.util.module_from_spec(importlib.util.spec_from_loader("plopcli", SourceFileLoader("plopcli", os.path.join(PLOP, "tools", "plop"))))
cli.__loader__.exec_module(cli)
sent, deny = [], []


def fake(method, path, body=None, **k):
    sent.append(body)
    if deny and body.get("folder"):
        raise cli.Fail("안 돼요")
    return {"parts": [{"id": 7, "title": "일"}]}


cli.call, cli.say = fake, lambda data, text: None
os.chdir(tmp + "/Work")
s = os.stat(".")
want = {"path": os.path.realpath("."), "stamp": "%x-%x" % (s.st_dev, s.st_ino)}
for t in ("이 폴더 정리해 줘", "여기 오타 고쳐 줘", "fix the tests in this repo"):
    sent.clear()
    cli.cmd_capture([t])
    check(t, sent == [{"text": t, "mode": "task", "from": "hub", "folder": want}])
for t in ("안내문 초안 써 줘", "여기저기 흩어진 메모 모아 줘"):
    sent.clear()
    cli.cmd_capture([t])
    check("폴더를 말하지 않음: " + t, "folder" not in sent[0])
sent.clear()
cli.cmd_capture(["--folder", tmp + "/Work/drafts", "정리해 줘"])
check("--folder", sent[0]["folder"]["path"] == tmp + "/Work/drafts" and sent[0]["text"] == "정리해 줘")
deny.append(1)
sent.clear()
cli.cmd_capture(["이 폴더 정리해 줘"])
check("고를 수 없는 폴더면 말만 보낸다", len(sent) == 2 and "folder" not in sent[1])
try:
    cli.cmd_capture(["--folder", tmp + "/Work/drafts", "정리해 줘"])
    check("정해 준 폴더를 쓸 수 없으면 알린다", False)
except cli.Fail:
    check("정해 준 폴더를 쓸 수 없으면 알린다", True)

print("5. 예약")
import itertools, schedule, when  # noqa: E402
from datetime import datetime
now = datetime(2026, 12, 23, 22, 0)   # 수요일 밤
rules = [{"type": "weekly", "days": list(d), "at": "08:00"} for n in range(1, 8) for d in itertools.combinations(range(7), n)]
rules += [{"type": "every", "min": 30, "win": ["09:00", "18:00"]}, {"type": "every", "min": 120, "win": ["09:30", "18:00"], "days": [1, 3]}, {"type": "daily", "at": "00:00"},
          {"type": "monthly", "day": -1, "at": "09:00"}, {"type": "monthly", "nth": 3, "wd": 4, "at": "15:00"}]
check("plop 이 말하는 되풀이는 모두 다시 읽는다", [r for r in rules if (when.read(when.say_rule(r), now) or {}).get("rule") != r] == [])
for t, days in (("월, 수요일마다 8시", [0, 2]), ("매주 월 수 금 8시", [0, 2, 4]), ("매주 화/목 저녁 6시 30분", [1, 3]), ("매주 월요일, 수·금요일 7시", [0, 2, 4])):
    check(t, (when.read(t, now) or {"rule": {}})["rule"].get("days") == days)
got = when.find("할 일, 수요일마다 8시에 정리해 줘", now)
check("쉼표 앞의 '일'은 요일이 아니다", got and got["rule"]["days"] == [2] and got["rest"] == "할 일, 정리해 줘")

import store  # noqa: E402
st = store.Store(tmp + "/data/plop.db")


class Bad(Exception):
    pass


def post(path, body, *g):
    fn = next(f for pat, m, f in routes if pat == path and m == "POST")
    return fn(O(body=lambda: dict(body)), {}, *g)


routes = []
wk = O(capture=lambda *a, **k: {"parts": []}, store=st)
sch = schedule.install(st, wk, routes, lambda code, msg: Bad(code, msg))
sch.now = lambda: now
end = lambda mo, d: datetime(2026, mo, d, 23, 59).timestamp()
it = post("/schedule", {"text": "매일 아침 8시에 뉴스 정리해 줘 10번만"})["item"]
check("화면에서 만든 '10번만'", sch._more(it["id"]).get("max_runs") == 10 and it["text"] == "뉴스 정리해 줘")
it = post("/schedule", {"when": "매일 아침 8시, 이번 달까지", "text": "https://a.kr/x 가 바뀌면 알려 줘. 달라진 게 없으면 조용히"})["item"]
check("이번 달까지·바뀌면·조용히", abs(sch._u(sch.row(it["id"])) - end(12, 31)) < 90 and it["quiet"] and it["checks"] == {"url": "https://a.kr/x"})
it = post("/schedule/(\\d+)", {"text": "https://a.kr/x 보고 알려 줘", "when": "매주 월·수요일 오전 8시"}, it["id"])["item"]
check("할 일을 고치면 조용히·바뀌면도 함께", "quiet" not in it and "checks" not in it and it["say"] == "매주 월·수요일 오전 8시" and it.get("until"))
st.x("UPDATE sched SET runs=20 WHERE id=?", (it["id"],))
post("/schedule/(\\d+)", {"when": "5번만"}, it["id"])
check("하던 예약의 '5번만'은 앞으로 다섯 번", sch._more(it["id"]).get("max_runs") == 25 and sch.row(it["id"])["say"] == "매주 월·수요일 오전 8시")
it = post("/schedule", {"text": "물 주기 알려 줘", "when": "매일 9시", "until": "12월 31일까지"})["item"]
check("주소로 보낸 '12월 31일까지'", abs(sch._u(sch.row(it["id"])) - end(12, 31)) < 90)
check("끝 때 읽기", [round((schedule.read_until(v, now) or 0) - end(12, d)) in range(0, 60) for v, d in (("이번 달까지", 31), ("2026-12-23", 23), ("다음 주 금요일까지", 1), ("내일까지만", 24))] == [True, True, False, True]
      and schedule.read_until("언젠가", now) is None)

print("6. 지켜보기와 링크")
import signals  # noqa: E402
signals.ensure(st)
fired = []
signals.fire = lambda *a, **k: fired.append(k.get("ask_only"))
signals.server_items = lambda *a: [{"id": n, "label": n, "kind": "url", "url": "http://127.0.0.1:1/", "do": n, "check": lambda: False} for n in ("ask", "run")]
for _ in range(signals.DOWN_MISS):
    signals.tick_server(st, {"do": "run"})
check("'먼저 묻기'로 둔 서버는 묻기만", fired == [True, False])
st.set(signals.SEEN_KEY % "github", {"ids": ["gh-issue:%d" % i for i in range(1600)], "ev": []})
signals._S["gh_user"] = "me"
runs = [{"id": 77, "name": "CI", "status": "completed", "conclusion": "success", "head_branch": "main"}]
signals.tick_github(st, {"events": []}, lambda a: [{"full_name": "me/a", "pushed_at": "9"}] if "user/repos" in a[0] else {"workflow_runs": runs} if "actions" in a[0] else None)
ids = st.get(signals.SEEN_KEY % "github")["ids"]
check("본 번호가 넘치면 먼저 본 것부터 잊는다", len(ids) == 1500 and ids[-1] == "77" and ids[0] == "gh-issue:101")

import linkmemo  # noqa: E402
check("주소의 괄호", [linkmemo._trim_url(u) for u in ("https://ko.wikipedia.org/wiki/배_(과일)", "https://a.kr/x).", "https://a.kr/f(1)).")] == ["https://ko.wikipedia.org/wiki/배_(과일)", "https://a.kr/x", "https://a.kr/f(1)"])
page = """<meta property='og:title' content='"배" 이야기'><meta name="description" content="It's > good"><META CONTENT=짧게 NAME=twitter:title>"""
check("따옴표가 든 meta", [linkmemo._meta(page, n) for n in ("og:title", "description", "twitter:title", "og:url")] == ['"배" 이야기', "It's > good", "짧게", ""])
old = '<meta http-equiv="Content-Type" content="text/html; charset=euc-kr"><title>똠방각하</title>'.encode("cp949")
check("euc-kr 제목", "똠방각하" in linkmemo._decode(old, "text/html") and linkmemo._decode("가".encode(), 'text/html; charset="utf-8"') == "가")
t = time.time()
for bad in ("<meta " * 50000, "<meta " + "a" * 290000 + ">", "<meta x='" * 30000):
    linkmemo._meta(bad, "og:title")
check("큰 쪽도 금방", time.time() - t < 2)

print("7. 폰, 공유, 새 판")
import livepush, selfupdate, share  # noqa: E402
from channels import apns  # noqa: E402
apns.key_path, apns._link_push = lambda: "", lambda: True
check("애플 열쇠가 없으면 실시간 현황은 못 보낸다고", livepush.LIVE.ready_fn() is False)
note = apns.PUSH.plan("msg", "블로그", "꺼졌어요", {"nid": "srv-블로그", "level": 2, "agent": "servers"}, time.time())
check("알림 묶음 이름은 영문 64자", note["collapse"].isascii() and len(note["collapse"]) == 64 and note["payload"]["nid"] == "srv-블로그")
check("결과 공유의 물결표", [b["s"] for b in share.blocks("3~5일 걸려요\n~/Work/a.md 와 (/Users/me/b.md)")] == ["3~5일 걸려요", "… 와 (…)"])
selfupdate.release = lambda: {"repo": "a/b"}
os.environ.pop("PLOP_UPDATE_NET", None)
tries = []


def fetch(url):
    tries.append(url)
    raise OSError


for ago, want_n in ((0, 1), (3500, 2), (60, 2)):
    if tries:
        st.set("selfupdate:last", dict(st.get("selfupdate:last"), at=time.time() - ago))
    selfupdate.check(st, fetch=fetch)
    check("새 판을 못 봤으면 한 시간 뒤 다시 (%d초 뒤)" % ago, len(tries) == want_n)

print("\n%d개 통과" % check.n)
sys.exit(1 if check.bad else 0)
