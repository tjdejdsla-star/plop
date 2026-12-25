#!/usr/bin/env python3
"""내 차례 카드(turn-1223): 쉬운 말, 어디서나 같은 카드, 단추 둘, 이번만으로 바꾸기, 모두 허용, 5초 안에 취소, 지나간 물음 다시 하기, X 로 닫기.
python3 tests/turncard_1223_test.py   (AI 는 fake_shop.py)"""
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), HERE]
from _shop import Shop, act  # noqa: E402
from _tools import Check, wait_for  # noqa: E402
import plainask  # noqa: E402

check = Check(stop=False)

shown = lambda need: [x["label"] for x in need["acts"] if not x.get("place")]

print("[1] 명령을 읽어 쉬운 말로")
SAYS = [   # 명령 · 물음 · 줄에 들 말 · 밖으로 나가는 일인가
    ("rm -rf build dist", "파일을 지워도 될까요?", "build", False),
    ("killall Preview", "프로그램을 꺼도 될까요?", "Preview", False),
    ("brew install imagemagick", "프로그램을 설치해도 될까요?", "imagemagick", False),
    ("npm install", "필요한 프로그램을 설치해도 될까요?", "이 프로젝트", False),
    ("curl https://example.com/a.json", "인터넷에서 읽어 와도 될까요?", "example.com", False),
    ("curl -X POST https://example.com/a -d x=1", "인터넷으로 내용을 보내도 될까요?", "되돌리기 어려워요", True),
    ("vercel deploy --prod", "인터넷에 새 판을 올려도 될까요?", "쓰는 사람에게 바로", True),
    ("vercel deploy", "인터넷에 새 판을 올려도 될까요?", "미리보기", True),
    ("npm publish", "누구나 받을 수 있게 공개해도 될까요?", "npm", True),
    ("sudo rm -rf /tmp/a", "관리자 권한으로 실행해도 될까요?", "Mac 전체", False),
    ("ssh me@10.0.0.2 uptime", "다른 컴퓨터에서 명령을 실행해도 될까요?", "10.0.0.2", False),
]
for cmd, text, line, out in SAYS:
    got = plainask.make("Bash", {"command": cmd}, "run")
    check(cmd, got and got["text"] == text and line in got["line"] and got["out"] is out, got)
got = plainask.make("Bash", {"command": "rm -rf build && git push origin main"}, "run")
check("둘이 섞이면 무거운 것을 묻고 나머지는 한마디", got["text"] == "파일을 지워도 될까요?" and "GitHub에 올리기도 함께" in got["line"], got)
got = plainask.make("mcp__gmail__send_message", {"to": "a@example.com", "subject": "안내"}, "send")
check("메일은 받는 사람과 제목, 잠금 화면에는 안 씀", got["text"] == "메일을 보내도 될까요?" and "a@example.com" in got["line"] and "안내" in got["line"] and got["shut"], got)
for was, now in (("파일을 지워도 될까요?", ("파일을 지울까요?", "지우기")), ("파일을 통째로 바꿔 써도 될까요?", ("파일을 통째로 바꿔 쓸까요?", "바꿔 쓰기")),
                 ("GitHub 저장소를 공개해도 될까요?", ("GitHub 저장소를 공개할까요?", "공개")), ("GitHub에 PR을 만들어도 될까요?", ("GitHub에 PR을 만들까요?", "만들기")),
                 ("GitHub에 비밀 값을 넣어도 될까요?", ("GitHub에 비밀 값을 넣을까요?", "넣기")), ("Mac을 끄거나 다시 켜도 될까요?", None)):
    check(was, plainask.will(was) == now, plainask.will(was))
got = plainask.make("Bash", {"command": "git push --force origin main"}, "run")
check("덮어쓰기는 그렇게 물음", plainask.will(got["text"])[1] == "덮어쓰기" and "되돌릴 수 없어요" in got["line"], got)
check("읽지 못한 명령도 말이 있음", plainask.make("Bash", {"command": "eval \"$(base64 -d <<< aGk=)\""}, "unclear")["text"] == "이 명령을 실행해도 될까요?")
check("이상한 입력에도 멈추지 않음", all(plainask.make(t, x, "run") is None or True for t, x in (("Bash", None), ("", {}), ("Bash", {"command": ["a"]}), ("Edit", {"file_path": 3}))))

with Shop() as s:
    print("[2] 어디서나 같은 카드")
    j = s.put("소개")
    s.running(j)
    tid = s.thread(j)
    a = s.ask(j, "Bash", {"command": "killall Preview"})
    need, card = s.turn(tid), s.card(a["id"])
    check("스레드 카드와 확인 목록의 카드가 같음", need["text"] == card["text"] == "프로그램을 끌까요?" and need["acts"] == card["acts"], [need, card])
    check("잃는 것이 있는 일은 단추가 그 일을 말함", need["grave"] and shown(need) == ["끄기", "그만두기"], need)
    check("이번만은 옛 앱에만", act(need, "once")["place"] == "after", need["acts"])
    check("명령은 접어 둠", need["detail"] == "killall Preview" and need["detail_label"] == "명령", need)
    check("남은 시간을 알 수 있음", 0 < need["until"] - time.time() < 7200, need.get("until"))
    check("AI 가 기다리는 물음에는 X 가 없음(거절이 닫기)", "close" not in need, need)
    ib = s.inbox()
    check("수는 카드 수", ib["count"] == 1, ib["count"])

    print("[3] 이번만과 허용")
    got = s.press(act(need, "once"))[1]
    check("이번만 허락됨(옛 앱)", s.asked(a["id"]) == "allowed" and "once" not in got, got)
    b = s.ask(j, "Bash", {"command": "killall Preview"})
    check("이번만은 다음에 또 물음", b["status"] == "pending", b)
    got = s.press(act(s.card(b["id"]), "allow"))[1]
    check("허용은 기억함", s.ask(j, "Bash", {"command": "killall Preview"}).get("status") == "allowed")
    check("방금 한 허용은 이번만으로 바꿀 수 있음", s.press(got["once"])[1]["say"] == "이번만 허용했어요")
    b = s.ask(j, "Bash", {"command": "killall Preview"})
    check("그러면 다음에 또 물음", b["status"] == "pending", b)
    check("두 번은 안 됨(409)", s.call(got["once"]["path"], {})[0] == 409)
    s.press(act(s.card(b["id"]), "deny"))
    b = s.ask(j, "Bash", {"command": "brew install imagemagick"})
    check("되돌릴 수 있는 일은 허용과 거절", shown(s.card(b["id"])) == ["허용", "거절"] and "grave" not in s.card(b["id"]), s.card(b["id"]))
    s.press(act(s.card(b["id"]), "deny"))

    print("[4] 밖으로 보내는 일은 5초 안에 취소")
    a = s.ask(j, "Bash", {"command": "git push origin main"})
    allow = act(s.card(a["id"]), "allow")
    check("허용에 5초가 실리고 이름은 그 일", allow["call"]["body"].get("after") == 5 and allow["label"] == "올리기", allow)
    s.press(allow)
    check("그동안은 아직 허락 전", s.asked(a["id"]) == "pending" and 0 < s.card(a["id"])["hold"]["left"] <= 5, s.card(a["id"]))
    check("취소하면 카드가 그대로 남음", s.call("/ask/%d/undo" % a["id"], {})[0] == 200 and s.asked(a["id"]) == "pending" and "hold" not in s.card(a["id"]) and s.me(tid))
    s.press(allow)
    check("5초가 지나면 나감", wait_for(lambda: s.asked(a["id"]) == "allowed", 9))
    check("늦은 취소는 안 됨(409)", s.call("/ask/%d/undo" % a["id"], {})[0] == 409)

    print("[5] 모두 허용")
    xs = [s.ask(j, "Bash", {"command": "npm install left-pad"}), s.ask(j, "Write", {"file_path": s.dir + "/other/a.txt", "content": "x"}), s.ask(j, "Bash", {"command": "gh pr create --title a"})]
    check("밖으로 보내는 일은 들지 않음", [bool(s.card(x["id"]).get("batch")) for x in xs] == [True, True, False], [s.card(x["id"]) for x in xs])
    s.call("/asks/selected", {"ids": [x["id"] for x in xs], "allow": True})
    check("나머지만 허락됨", [s.asked(x["id"]) for x in xs] == ["allowed", "allowed", "pending"])
    again = s.ask(j, "Bash", {"command": "npm install left-pad"})
    check("기억하지 않음", again["status"] == "pending", again)
    for n in (xs[2]["id"], again["id"]):
        s.press(act(s.card(n), "deny"))
    check("다 답하면 내 차례가 빔", s.me(tid) is None and s.inbox()["count"] == 0, s.inbox()["me"])

    print("[6] 고르기")
    j = s.put("색")
    s.finished(j)
    tid = s.thread(j)
    need = s.turn(tid)
    opts = [x for x in need["acts"] if x["id"] != "skip"]
    check("선택지마다 설명", len(opts) == 3 and all(x.get("sub") for x in opts), need["acts"])
    check("추천은 하나", sum(1 for x in opts if x.get("rec")) == 1, need["acts"])
    check("다르게 쓰는 줄", (need.get("write") or {}).get("key") == "text", need)
    s.press(opts[1])
    s.finished(j)
    check("고르면 내 차례에서 빠짐", s.me(tid) is None, s.me(tid))
    said = [x for x in s.items(tid) if x["kind"] == "answer"]
    check("고른 것이 대화의 한 마디로", [x["pick"] for x in said] == ["짙은 초록"], said)

    print("[7] 답 없이 지나간 물음")
    j = s.put("설치")
    s.running(j)
    a = wait_for(lambda: next(iter(s.call("/state")[1]["asks"]), None))
    s.db("UPDATE asks SET expires=? WHERE id=?", time.time() + .5, a["id"])
    s.finished(j)
    tid = s.thread(j)
    need = s.turn(tid)
    check("내 차례에 '다시 하기'", need["kind"] == "missed" and [x["label"] for x in need["acts"]][:1] == ["다시 하기"], need)
    check("X 가 있음", need.get("close"), need)
    s.press(need["acts"][0])
    check("누르면 이어서 함", s.me(tid) is None, s.me(tid))
    last = lambda: s.db("SELECT id, status FROM asks ORDER BY id DESC LIMIT 1")[0]
    check("다시 묻지 않고 허락됨", wait_for(lambda: last()[0] > a["id"] and last()[1] == "allowed", 15), last())
    s.finished(j)

    print("[8] X 로 닫기")
    for name, what in (("재고", "끝내지 못한 일"),):
        j = s.put(name)
        s.finished(j)
        tid = s.thread(j)
        need = s.turn(tid)
        n = s.inbox()["count"]
        s.press(need["close"])
        ib, th = s.inbox(), s.call("/threads/%d" % tid)[1]
        check("%s: 내 차례에서 사라짐" % what, s.me(tid) is None and ib["count"] == n - 1 and th["need"] is None and th["phase"] != "me", [ib["count"], th["need"]])
        check("%s: 새 결과로 다시 뜨지 않음" % what, not [x for x in ib["new"] if x["id"] == tid], ib["new"])
        s.press(need["close"]["undo"])
        back = s.me(tid)
        check("%s: 되돌리면 같은 카드" % what, back and (back["need"]["text"], back["need"]["acts"]) == (need["text"], need["acts"]), back)
        s.press(need["close"])
    j = s.db("SELECT id FROM jobs WHERE status='failed'")[0][0]
    s.call("/jobs/%d/retry" % j, {})
    time.sleep(.6)
    s.finished(j)
    check("닫은 뒤 다시 멈추면 새 카드", s.turn(s.thread(j)))
    s.call("/agent/send", {"agent": "shop", "text": "표지 색은 무엇으로 할까요?", "options": ["하양", "검정"], "wait": True, "ttl": 600, "label": "책방"})
    msg = lambda: next((x for x in s.inbox().get("me_more") or [] if x["kind"] == "msg"), None)
    m = msg()
    s.press(m["close"])
    check("답을 기다리는 글도 닫힘", msg() is None)
    s.press(m["close"]["undo"])
    check("되돌리면 다시 뜸", msg())

print("[9] 시작 전 카드")
s = Shop(SHOP_SLOW="60")
conf = s.dir + "/data/config.json"
d = dict(json.load(open(conf)), brief={"on": True, "short_min": 0})
json.dump(d, open(conf, "w"))
with s:
    j = s.put("독서 모임 출석 앱 만들어 줘")
    need = wait_for(lambda: (s.me(s.thread(j)) or {}).get("need"), 9)
    tid = s.thread(j)
    check("만들까요? 만들기 / 나중에", need["text"] == "독서 모임 출석 앱을 만들까요?" and shown(need) == ["만들기", "나중에"] and "write" not in need, need)
    time.sleep(1.6)   # 1.5초 안에 난 답은 사람이 누른 것으로 치지 않는다
    s.call("/capture", {"text": "제목을 출석부로 바꿔 줘", "thread": tid})
    ask = int(need["ref"][4:])
    check("작성칸에 바꿀 점을 쓰면 바꿔서 시작", wait_for(lambda: s.asked(ask) == "allowed", 15), s.asked(ask))
    check("새 일이 따로 생기지 않음", "제목을 출석부로" in s.db("SELECT body FROM jobs WHERE id=?", j)[0][0] and not s.db("SELECT id FROM jobs WHERE id>? AND status<>'canceled'", j))
    check("누르지 않은 단추가 대화에 남지 않음", not [x for x in s.items(tid) if x["kind"] == "answer"], s.items(tid))

print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad or ""))
sys.exit(1 if check.bad else 0)
