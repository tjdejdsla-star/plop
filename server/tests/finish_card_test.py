#!/usr/bin/env python3
"""완주가 화면에 보이는 모습: 하는 중, 멈춤, 이어서 하기, 끝남, 더 시킨 말, 직접 볼 것, 막힘, 지금 결과로 마치기.
python3 tests/finish_card_test.py   (AI 는 fake_shop.py. 서버 셋을 함께 띄운다)"""
import base64
import os
import sys
import threading
import time
import traceback
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), HERE]
from _shop import Shop, act  # noqa: E402
from _tools import Check, wait_for  # noqa: E402

PNG = base64.b64decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==")
ids = lambda acts: [a["id"] for a in acts or []]
marks = lambda fin: [r["mark"] for r in fin["rows"]]


class Finish(Shop):
    def __init__(self, bad, *wait):
        super().__init__(SHOP_BAD=bad)
        for name in wait:
            open("%s/wait-%s" % (self.dir, name), "w").close()
        with open(self.dir + "/shot.png", "wb") as f:
            f.write(PNG)

    def let(self, name):
        os.remove("%s/wait-%s" % (self.dir, name))

    def doing(self, j, do):
        return wait_for(lambda: (self.job(j).get("finish") or {}).get("do") == do and self.thread(j), 30)

    def last(self, j):
        return self.items(self.thread(j))[-1]

    def sub(self, j):
        return next(t["sub"] for t in self.call("/threads")[1]["threads"] if t["id"] == self.thread(j))

    def paused(self):
        return self.call("/state")[1]["paused_jobs"]


def whole(check):
    with Finish("[[5],[]]", "make", "look", "fix") as s:
        j = s.put("출석부", effort="finish")
        s.doing(j, "make"), wait_for(lambda: s.last(j).get("now") == "눌러 보며 확인하기", 10)
        it = s.last(j)
        check("만드는 중: 작은 카드에 멈추기", it["kind"] == "step" and ids(it.get("acts")) == ["pause"] and "fin" not in it, it)
        check("멈춘 일이 없으면 빈 목록", s.paused() == [], s.paused())

        s.let("make"), s.doing(j, "look")
        it = s.last(j)
        fin = it["fin"]
        check("확인하는 중: 나온 결과가 먼저 보임", it["kind"] == "result" and it["head"].startswith("이름을 누르면") and it["files"], it)
        check("지금 하는 것 한 줄", (fin["state"], fin["say"], fin["sum"]) == ("working", "다른 AI 가 직접 해 보고 있어요", "") and s.sub(j) == fin["say"], [fin, s.sub(j)])
        check("첫 기준은 하신 말씀 그대로, 모두 확인하는 중", fin["rows"][0]["text"] == "하신 말씀 그대로" and {r["note"] for r in fin["rows"]} == {"확인하는 중"} and len(fin["rows"]) == 5, fin["rows"])
        check("멈추기와 지금 결과로 마치기", ids(fin["acts"]) == ["pause", "enough"], fin["acts"])

        s.let("look"), s.doing(j, "fix")
        fin = s.last(j)["fin"]
        check("안 되는 것 하나를 고치는 중", marks(fin) == ["pass"] * 4 + ["fail"] and fin["rows"][4]["note"] == "고치는 중" and fin["sum"] == "5개 중 4개 통과", fin)
        check("무엇을 해 봤는지와 누가 봤는지", "아무것도 나오지 않았어요" in fin["rows"][4]["how"] and fin["rows"][4]["by"], fin["rows"][4])
        with urllib.request.urlopen("http://127.0.0.1:%d%s" % (s.port, fin["rows"][1]["shot"]), timeout=10) as r:
            check("그때의 화면", r.read() == PNG and r.headers["Content-Type"] == "image/png", r.headers)

        code, got = s.press(act(fin, "pause"))
        it = wait_for(lambda: (lambda x: x if x.get("lines") else None)(s.last(j)), 10) or s.last(j)
        hold = (it.get("lines") or [{}])[0]
        check("멈추면 AI 를 끄고 줄에 세움", code == 200 and wait_for(lambda: s.job(j)["status"] == "queued", 10) and s.paused() == [j], [code, got, s.paused()])
        check("이어서 하기 하나가 가장 눈에 띔", (hold.get("text"), ids(hold.get("acts")), hold["acts"][0]["main"]) == ("멈춰 뒀어요.", ["resume"], True) and ids(it["fin"]["acts"]) == ["enough"], it)
        check("목록에도 멈춰 뒀다고 보임, 내 차례는 아님", s.sub(j) == "멈춰 뒀어요." and not s.me(s.thread(j)), s.sub(j))
        s.let("fix"), time.sleep(1.5)
        check("누를 때까지 움직이지 않음", s.job(j)["status"] == "queued" and s.job(j)["finish"]["do"] == "fix", s.job(j)["status"])
        s.press(act(hold, "resume")), s.finished(j)
        it = s.last(j)
        fin = it["fin"]
        check("끝: 모두 통과", (fin["state"], fin["say"], marks(fin), fin["acts"]) == ("done", "완주 · 5개 모두 통과", ["pass"] * 5, []) and not it.get("lines"), it)
        check("멈춘 목록에서 빠짐", s.paused() == [], s.paused())

        s.call("/capture", {"text": "출석부 이름 옆에 학년도 보여줘", "thread": s.thread(j)})
        again = wait_for(lambda: s.job(j)["status"] == "done" and s.job(j)["finish"]["all"] == 6, 30)
        it = s.last(j)
        got = (again, s.job(j)["effort"], it["round"], it["fin"]["say"], it["fin"]["rows"][5]["text"])
        check("더 시킨 말도 같은 일에서 끝까지", got == (True, "finish", 2, "완주 · 6개 모두 통과", "출석부 이름 옆에 학년도 보여줘"), got)


def yours(check):
    with Finish("[[]]") as s:
        j = s.put("명찰", effort="finish")
        s.finished(j)
        tid = s.thread(j)
        fin = s.last(j)["fin"]
        check("직접 볼 것이 남음", (fin["state"], fin["say"], marks(fin)) == ("left", "3개 중 2개 통과 · 1개는 직접 봐 주세요", ["pass", "pass", "human"]) and fin["rows"][2]["note"] == "직접 보실 것", fin)
        check("내 차례로 올리지 않고 좋아요는 결과 카드에", s.me(tid) is None and [a["id"] for a in fin["acts"]] == ["fine"], [s.me(tid), fin["acts"]])
        ran = s.db("SELECT COUNT(*) FROM runs")
        s.press(next(a for a in fin["acts"] if a["id"] == "fine"))
        fin = wait_for(lambda: (lambda f: f if f["state"] == "done" else None)(s.last(j)["fin"]), 10) or s.last(j)["fin"]
        check("좋아요를 누르면 AI 를 더 부르지 않고 완주", fin["say"] == "완주 · 3개 모두 통과" and s.db("SELECT COUNT(*) FROM runs") == ran and s.job(j)["status"] == "done", [fin, ran])


def short(check):
    with Finish("[[5]]") as s:
        j = s.put("출석부", effort="finish")
        s.finished(j)
        it = s.last(j)
        check("막힘: 되는 것은 두고 안 되는 것을 적음", (it["fin"]["state"], it["fin"]["say"], marks(it["fin"])) == ("stuck", "5개 중 4개 통과", ["pass"] * 4 + ["fail"]) and it["fin"]["rows"][4]["note"] == "안 됨", it)
        check("다른 길로 더 해 보기가 첫 단추", it["next"][0]["label"] == "다른 길로 더 해 보기" and it["next"][0]["primary"], it["next"])


def enough(check):
    with Finish("[[5]]", "fix") as s:
        j = s.put("출석부", effort="finish")
        s.doing(j, "fix")
        s.press(act(s.last(j)["fin"], "enough")), s.finished(j)
        fin = s.last(j)["fin"]
        check("지금 결과로 마치기", (fin["state"], fin["say"], fin["acts"]) == ("enough", "5개 중 4개까지 통과하고 마쳤어요", []) and s.job(j)["status"] == "done", fin)


check = Check(stop=False)
said = {f: [] for f in (whole, yours, short, enough)}


def run(f):
    try:
        f(lambda name, ok, got="": said[f].append((name, ok, got)))
    except Exception:
        said[f].append(("끝까지 돌았다", False, traceback.format_exc()))


threads = [threading.Thread(target=run, args=(f,)) for f in said]
for t in threads:
    t.start()
for t in threads:
    t.join()
for f, rows in said.items():
    print("[%s]" % f.__name__)
    for name, ok, got in rows:
        check(name, ok, got)
print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad))
sys.exit(1 if check.bad else 0)
