# -*- coding: utf-8 -*-
"""말을 다른 스레드로 옮기기와 메모를 고른 때에 알리기 (지어낸 책방 자료)."""
import os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from _shop import Shop


def main():
    with Shop(SHOP_SLOW="30") as s:
        s.repo()
        s.call("/firstrun", {"done": True})
        j = s.put("소개")
        s.running(j)
        a = s.thread(j)
        s.call("/capture", {"text": "다 되면 인쇄용으로도 만들어 줘", "thread": a})     # 말, 답, 거기서 나온 둘째 일
        for _ in range(40):         # 답까지 끝난 뒤
            items = [x for x in s.call("/threads/%d?limit=30" % a)[1]["items"] if x["kind"] == "talk"]
            if len(items) > 1 and s.thread(j + 1) and all(x.get("done", True) for x in items):
                break
            time.sleep(.5)
        me = next(x for x in items if x["who"] == "me")
        reply = next(x for x in items if x["who"] != "me")

        assert s.call("/talk/%d/move" % me["id"], {})[0] == 400
        assert s.call("/talk/99999/move", {"new": True})[0] == 404
        assert s.call("/talk/%d/move" % me["id"], {"thread": 99999})[0] == 404
        assert s.call("/talk/%d/move" % me["id"], {"thread": a})[0] == 409

        code, got = s.call("/talk/%d/move" % reply["id"], {"new": True})      # 답의 번호로도 옮긴다
        assert code == 200 and got["from"] == a and got["thread"] != a and got["jobs"] == [j + 1], got
        assert me["id"] in got["moved"] and reply["id"] in got["moved"], got
        assert s.thread(j) == a and s.thread(j + 1) == got["thread"]          # 앞서 맡긴 일은 제자리
        assert s.call("/jobs/%d" % j)[1]["job"]["status"] == "running"        # 하던 일은 그대로 한다
        listed = [t["id"] for t in s.call("/threads?limit=30")[1]["threads"]]
        assert got["thread"] in listed and a in listed, listed

        code, back = s.call("/talk/%d/move" % me["id"], {"thread": a})
        assert code == 200 and s.thread(j + 1) == a, back
        listed = [t["id"] for t in s.call("/threads?limit=30")[1]["threads"]]
        assert got["thread"] not in listed, listed                            # 빈 스레드는 보이지 않는다

        code, m = s.call("/memos", {"text": "창가 자리에 화분 놓아 보기"})
        assert code == 200, m
        n = (m.get("items") or [m.get("item")])[0]["id"]
        s.db("UPDATE memos SET state='kept' WHERE id=?", n)                    # 가짜 AI 가 읽기를 기다리지 않는다
        assert s.call("/memos/%d/apply" % n, {"to": "remind", "when": "아무 때나"})[1]["error"].startswith("언제 알릴지")
        assert s.call("/memos/%d/apply" % n, {"to": "remind", "when": "2020-01-01"})[1]["error"].startswith("언제 알릴지")
        day = time.strftime("%Y-%m-%d", time.localtime(time.time() + 5 * 86400))
        code, r = s.call("/memos/%d/apply" % n, {"to": "remind", "when": day + " 09:00"})
        assert code == 200 and r["item"]["remind"]["day"] == day, r
        print(r["say"])
    print("ok move_talk")


main()
