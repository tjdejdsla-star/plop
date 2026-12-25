"""하는 중인 스레드에 보낸 말이 바로 전해지는지: 물음은 일을 멈추지 않고 답하고, 바꾸는 말은 하던 일에 바로 들어간다.
두 말 모두 스레드에 한 번만 남아야 한다."""
import sys
import time

from _shop import Shop
from _tools import wait_for

bad = 0


def ok(what, good, more=""):
    global bad
    bad += not good
    print(("통과 " if good else "실패 ") + what, "" if good else more)


def once(items, word):
    return sum(word in str(i.get("text") or i.get("raw") or "") for i in items if i.get("who") in ("me", None) or i.get("role") == "me")


with Shop(SHOP_SLOW="6", PLOP_TALK_FRONT="1") as s:
    s.repo()
    j = s.put("소개")
    s.running(j)
    t = s.thread(j)
    s.call("/capture", {"text": "어디까지 했어?", "thread": t})
    ok("물음에 바로 답함", wait_for(lambda: "첫 편을 쓰고" in str(s.items(t)), 5), s.items(t))
    ok("답하는 동안 일은 그대로 함", s.job(j)["status"] == "running")
    row = lambda path, key: next((x for x in s.call(path)[1].get(key) or [] if x["id"] == t), {}).get("phase")
    s.call("/jobs/%d/pause" % j, {})
    ok("멈춘 스레드는 목록에서 멈춤", row("/threads", "threads") == "paused" and row("/workbench", "items") == "paused", (row("/threads", "threads"), row("/workbench", "items")))
    s.call("/jobs/%d/resume" % j, {})
    ok("이어 하면 다시 하는 중", row("/threads", "threads") == "run" and row("/workbench", "items") == "run", (row("/threads", "threads"), row("/workbench", "items")))
    at = time.time()
    s.call("/capture", {"text": "편마다 두 줄로 줄여줘", "thread": t})
    ok("바꾸는 말이 하던 일에 들어감", wait_for(lambda: "두 줄" in str(s.db("SELECT followup FROM jobs WHERE id=?", j)), 5), s.db("SELECT id, status, title, error FROM jobs"))
    print("     걸린 시간 %.1f초" % (time.time() - at))
    s.finished(j)
    got = s.items(t)
    ok("일은 하나로 이어져 끝남", s.job(j)["status"] == "done" and s.thread(j) == t)
    for w in ("어디까지 했어", "두 줄로 줄여줘"):
        ok("보낸 말이 스레드에 한 번 남음: " + w, once(got, w) == 1, got)
    if "-v" in sys.argv:
        for i in got:
            print({k: str(v)[:90] for k, v in i.items()})
print("실패", bad)
sys.exit(bool(bad))
