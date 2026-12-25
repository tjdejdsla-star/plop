#!/usr/bin/env python3
"""고친 것이 원본에 들어갔는지(landed-1223): 들어감·되돌리기·다시 합치기, 못 들어간 까닭과 '둘 다 살려 합치기', 버리기·되살리기, 저절로 풀리기.
python3 tests/landed_1223_test.py   (AI 는 fake_shop.py, 원본은 임시 폴더의 git)"""
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), HERE]
from _shop import Shop, act  # noqa: E402
from _tools import Check, wait_for  # noqa: E402

check = Check(stop=False)


def line(s, j):
    """결과 카드 아래 '원본에 …' 한 줄."""
    return next((x for x in (s.job(j, "?cards=3").get("card") or {}).get("lines") or [] if x["id"] == "merge"), None)


def state(s, j):
    return (line(s, j) or {}).get("state")


def work(s, name):
    j = s.put(name)
    s.finished(j)
    return j, s.thread(j)


print("[1] 들어감 → 되돌리기 → 다시 합치기")
with Shop() as s:
    s.repo()
    j, tid = work(s, "찬자리")
    check("저절로 원본에 들어감", wait_for(lambda: state(s, j) == "in", 8) and "44px" in s.read("style.css"), line(s, j))
    check("내 차례로 오지 않음", s.me(tid) is None)
    got = line(s, j)
    check("한 줄과 '되돌리기'", got["text"] == "원본에 들어갔어요" and [a["label"] for a in got["acts"]] == ["되돌리기"], got)
    s.swap("reserve.js", "export function", "// 적던 것\nexport function")
    s.press(got["acts"][0])
    check("되돌리면 그 일만 빠지고 적던 것은 남음", "44px" not in s.read("style.css") and "적던 것" in s.read("reserve.js") and "이미 찬 자리예요" not in s.read("reserve.js"), s.read("reserve.js"))
    got = line(s, j)
    check("줄이 '다시 합치기'로", got["state"] == "off" and [a["label"] for a in got["acts"]] == ["다시 합치기"], got)
    s.press(got["acts"][0])
    check("다시 합쳐짐", "44px" in s.read("style.css") and "적던 것" in s.read("reserve.js") and state(s, j) == "in", line(s, j))

print("[2] 둘이 같은 곳을 고침: plop 이 먼저 풀어 봄")
with Shop() as s:
    s.repo()
    a = s.put("글씨")
    s.running(a)
    b = s.put("찬자리")
    s.finished(a), s.finished(b)
    check("물어보지 않고 둘 다 들어감", wait_for(lambda: state(s, a) == state(s, b) == "in", 20), [line(s, a), line(s, b)])

print("[3] 저장하지 않은 바뀜과 겹침")
with Shop() as s:
    s.repo()
    s.swap("style.css", "width: 32px", "width: 36px")
    j, tid = work(s, "찬자리")
    need = s.turn(tid)
    check("내 차례로 옴", need and need["ref"] == "site:%d" % j and need["text"] == "원본에 아직 못 합쳤어요", need)
    check("까닭에 파일 이름", "style.css" in need["line"], need["line"])
    check("되는 단추만", [a["label"] for a in need["acts"]] == ["둘 다 살려 합치기", "버리기"], need["acts"])
    check("내 차례 카드가 떠 있으면 결과 카드는 되풀이하지 않음", all("lines" not in x for x in s.items(tid) if x["kind"] == "result"), s.items(tid)[-1])
    s.press(need["close"])
    got = [x for x in s.items(tid) if x["kind"] == "result"][-1].get("lines")
    check("X 로 닫으면 결과 카드에 까닭과 단추가", s.me(tid) is None and got and got[0]["state"] == "held" and got[0]["acts"], got)
    check("새 결과로 다시 뜨지 않음", not [x for x in s.inbox()["new"] if x["id"] == tid])
    s.press(need["close"]["undo"])

    print("[4] 버리기 → 되살리기")
    s.press(act(need, "drop"))
    check("버리면 내 차례에서 빠지고 원본은 그대로", s.me(tid) is None and "36px" in s.read("style.css"), s.me(tid))
    got = line(s, j)
    check("되살릴 수 있음", got["state"] == "off" and [a["label"] for a in got["acts"]] == ["되살리기"], got)
    s.press(got["acts"][0])
    check("되살리면 다시 내 차례", s.turn(tid))

    print("[5] 둘 다 살려 합치기")
    s.press(act(s.me(tid)["need"], "both"))
    check("누르면 AI 가 이어서 풂", s.me(tid) is None, s.me(tid))
    most = [0, 0]

    def both_in():
        r = [x for x in s.items(tid) if x["kind"] == "result"]
        most[:] = max(most[0], len(r)), max(most[1], sum("checking" in x for x in r))
        return state(s, j) == "in"
    check("둘 다 남음", wait_for(both_in, 30) and "36px" in s.read("style.css") and "height: 44px" in s.read("style.css"), [line(s, j), s.read("style.css")])
    check("이어서 푸는 동안에도 결과 카드는 하나", most == [1, 1], most)

print("[6] 막던 것이 없어지면 저절로")
with Shop() as s:
    s.repo()
    s.swap("style.css", "width: 32px", "width: 36px")
    j, tid = work(s, "찬자리")
    s.turn(tid)
    s.git("checkout", "--", "style.css")
    check("저절로 들어가고 내 차례에서도 빠짐", wait_for(lambda: state(s, j) == "in" and s.me(tid) is None, 25) and "44px" in s.read("style.css"), line(s, j))

print("[7] 큰 일을 나눠 시켰으면 고친 자리가 나눈 일마다 따로 있다")


def fold(s, jobs, tid):
    """끝난 일들을 큰 일 하나가 나눠 시킨 것으로 고쳐 적는다. → 큰 일의 번호"""
    cols = "entry_id, pos, raw, title, cat, body, step, status, plan, summary, path, result_text, created, started, finished, engine, model, size, need, lvl"
    s.db("INSERT INTO jobs (%s, kind) SELECT %s, 'project' FROM jobs WHERE id=?" % (cols, cols), jobs[-1])
    big = s.db("SELECT MAX(id) FROM jobs")[0][0]
    for i in jobs:
        s.db("UPDATE jobs SET kind='mission', parent=? WHERE id=?", big, i)
        s.db("DELETE FROM thread_items WHERE kind='job' AND ref=?", i)
    s.db("INSERT INTO thread_items (kind, ref, thread, at) VALUES ('job', ?, ?, ?)", big, tid, time.time())
    return big


with Shop() as s:
    s.repo()
    a, _ = work(s, "글씨")
    b, tid = work(s, "찬자리")
    wait_for(lambda: state(s, a) == state(s, b) == "in", 20)
    first = s.read("style.css")
    big = fold(s, [a, b], tid)
    got = wait_for(lambda: line(s, big), 8)
    check("둘 다 들어갔으면 한 줄, 되돌리기도 한 번", got and got["state"] == "in" and [x["call"]["path"] for x in got["acts"]] == ["/site/%d/undo" % big], got)
    s.press(got["acts"][0])
    got = line(s, big)
    check("한 번에 모두 되돌림", s.read("style.css") != first and "이미 찬 자리예요" not in s.read("reserve.js") and got["state"] == "off", [got, s.read("style.css")])
    s.press(got["acts"][0])
    check("다시 합치면 모두 돌아옴", s.read("style.css") == first and "이미 찬 자리예요" in s.read("reserve.js") and line(s, big)["state"] == "in", [line(s, big), s.read("style.css")])

with Shop() as s:
    s.repo()
    s.swap("style.css", "width: 32px", "width: 36px")
    j, tid = work(s, "찬자리")
    s.turn(tid)
    big = fold(s, [j], tid)
    need = s.turn(tid)
    check("나눈 일이 못 들어가도 내 차례로", need and need["ref"] == "site:%d" % j, [need, s.inbox()])
    check("그동안 스레드의 결과 카드는 되풀이하지 않음", all("lines" not in x for x in s.items(tid) if x["kind"] == "result"), s.items(tid)[-1])
    s.press(act(need, "both"))
    check("푸는 동안에는 내 차례에서 빠지고 합치는 중", s.me(tid) is None and line(s, big)["text"] == "원본에 합치고 있어요", [s.me(tid), line(s, big)])
    check("둘 다 남고 되돌릴 수 있음", wait_for(lambda: line(s, big)["state"] == "in", 30) and "36px" in s.read("style.css") and "height: 44px" in s.read("style.css")
          and [x["id"] for x in line(s, big)["acts"]] == ["undo"], [line(s, big), s.read("style.css")])

print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad or ""))
sys.exit(1 if check.bad else 0)
