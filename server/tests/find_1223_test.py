#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""컴퓨터에서 파일·사진 찾기 (fast5-1223): 폴더 이름까지 보기, 찾을 곳을 짚은 말, 띄어쓰기와 자모로 풀린 한글 이름, 비슷한 것.
그리고 답하는 AI 가 "찾아서 보여 달라"고 적은 줄(`[보여주기] 찾기: …`)이 답에 붙는지 본다. python3 tests/find_1223_test.py"""
import os, sys, tempfile, threading, time, unicodedata

HOME = os.path.realpath(tempfile.mkdtemp(prefix="find-"))
os.environ.update(HOME=HOME, PLOP_DATA=HOME + "/data", PLOP_CONFIG=HOME + "/data/config.json", PLOP_WORK_DIR=HOME + "/Work")
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _kit  # noqa


def put(rel, ago=0.0):
    p = os.path.join(HOME, rel)
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w") as f:
        f.write("x")
    os.utime(p, (time.time() - ago * 86400,) * 2)


for rel in ("data/x", "Work/벽화/도안 최종.png", "Work/여행/IMG_0001.jpg", "Downloads/세금계산서 12월.pdf", "Desktop/여름 이불.jpg",
            "Documents/임대차_계약서.hwp", "Work/plop/데스크탑 앱 시안.png", "Work/X.app/여행/a.jpg", "Work/node_modules/여행/b.jpg", "Work/여행/.env"):
    put(rel, ago=1)
put("Work/여행/IMG_0002.jpg")
put("Downloads/스크린샷 2026.png", ago=3)
put(unicodedata.normalize("NFD", "Downloads/여름휴가 계획.hwp"), ago=2)   # macOS 가 받아 두는 모양
import find  # noqa: E402  (HOME 을 바꾼 뒤에 읽는다)
ask_spotlight = find._mdfind
find._mdfind = lambda *a, **k: None   # Spotlight 는 임시 폴더를 모른다. 어디서 돌려도 폴더를 훑게

ok = 0


def check(name, got, want):
    global ok
    print(("  통과  " if got == want else "  실패  ") + name, flush=True)
    if got != want:
        print("        ", got, "≠", want)
        raise SystemExit(1)
    ok += 1


def names(q, where="file"):
    return [i["name"] for i in find.mac(q, where)["items"]]


def places(q, where="file"):
    return [find.root_name(r) for r in find.mac(q, where)["roots"]]


check("폴더 이름과 파일 이름에 나뉘어 든 낱말", names("벽화 도안", "photo"), ["도안 최종.png"])
check("폴더 이름만 맞으면 그 안의 것, 최근 것부터. 꾸러미와 숨은 것 속은 보지 않는다", names("여행 사진", "photo"), ["IMG_0002.jpg", "IMG_0001.jpg"])
check("띄어 말해도 붙은 이름을, 자모로 풀린 이름도", names("여름 휴가 계획"), ["여름휴가 계획.hwp"])
check("밑줄이 든 이름", names("임대차 계약서"), ["임대차_계약서.hwp"])
check("짚은 폴더에서 먼저", (names("다운로드 폴더에서 세금 계산서"), places("다운로드 폴더에서 세금 계산서")), (["세금계산서 12월.pdf"], ["다운로드"]))
check("짚은 폴더에 없으면 다른 데서도", names("다운로드 폴더에서 벽화 도안", "photo"), ["도안 최종.png"])
check("무엇인지 말이 없으면 그 폴더의 최근 것", names("다운로드에서 최근 받은 파일"), ["세금계산서 12월.pdf", "여름휴가 계획.hwp", "스크린샷 2026.png"])
check("이름의 한 부분인 '데스크탑'은 폴더가 아니다", names("데스크탑 앱 시안", "photo"), ["데스크탑 앱 시안.png"])
r = find.mac("겨울 이불", "photo")
check("꼭 맞는 것이 없으면 비슷한 것이라고 알린다", ([i["name"] for i in r["items"]], r["loose"]), (["여름 이불.jpg"], True))
check("없는 것은 없다고", names("없는것이름"), [])
check("비밀 파일은 폴더 이름이 맞아도 나오지 않는다", sorted(names("여행")), ["IMG_0001.jpg", "IMG_0002.jpg"])


class Slow:
    """Spotlight 흉내. 폴더마다 정한 만큼 뜸을 들였다 답하고, 끊으면 거기서 멈춘다."""
    wait = {}

    def __init__(self, argv, **_):
        self.root, self.cut = argv[2], threading.Event()

    @property
    def stdout(self):
        if not self.cut.wait(self.wait.get(self.root, 0.3)):
            yield self.root + "/도안.txt\n"

    def kill(self):
        self.cut.set()


def asked(**kw):
    popen, find.subprocess.Popen, t0 = find.subprocess.Popen, Slow, time.time()
    try:
        return ask_spotlight({"words": ["도안"]}, ["/가", "/나", "/다", "/라"], **kw), time.time() - t0
    finally:
        find.subprocess.Popen = popen


got, took = asked()
check("폴더 넷을 한꺼번에 묻고 폴더 차례대로 모은다", (got, took < 0.9), (["/가/도안.txt", "/나/도안.txt", "/다/도안.txt", "/라/도안.txt"], True))
Slow.wait = {"/나": 60}
got, took = asked(budget=0.6)
check("한 폴더가 말이 없으면 시계가 끊고 나머지는 그대로 낸다", (got, took < 3), (["/가/도안.txt", "/다/도안.txt", "/라/도안.txt"], True))

os.environ["PLOP_TALK_FRONT"] = "1"
from route_eval import build, worker_mod as wm  # noqa: E402
st, w = build()
for name in ("_find_mac", "_find_plop"):   # 시험판이 막아 둔 찾기를 진짜로
    setattr(w, name, getattr(wm.Worker, name).__get__(w))


def shown(q, ans):
    return w._dress(0, q, ans)


ans, extra = shown("지난번에 그린 벽화 도안 어디 있지?", "찾아볼게요.\n[보여주기] 찾기: 벽화 도안")
check("답하는 AI 가 적은 '찾기'는 찾은 것으로 바뀐다", (ans.split("\n")[0], [i["name"] for i in extra["find"]["items"]]), ("1개 찾았어요.", ["도안 최종.png"]))
ans, extra = shown("이불 사진 보여 줘", "여름에 찍은 것이 있어요.\n[보여주기] 찾기: 이불 사진")
check("답이 따로 있으면 그 답 뒤에", (ans.startswith("여름에 찍은 것이 있어요.\n\n1개 찾았어요."), extra["find"]["where"]), (True, "photo"))
ans, extra = shown("계약서 보여 줘", "여기 있어요.\n[보여주기] %s/Documents/옛 계약서.hwp" % HOME)
check("적은 자리에 없는 파일이면 이름으로 다시 찾는다", ([i["name"] for i in extra["find"]["items"]], "[보여주기]" in ans, HOME in ans), (["임대차_계약서.hwp"], False, False))
print("모두 통과 (%d)" % ok)
