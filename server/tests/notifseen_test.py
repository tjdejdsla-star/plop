"""통합 알림 읽음 기록(notifseen.py): at 은 뒤로 가지 않고 asks 는 합친다, 잘못된 값은 거절."""
import os, sys, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from store import Store
import notifseen as ns

with tempfile.TemporaryDirectory() as d:
    s = Store(os.path.join(d, "plop.db"))
    hits = []
    s.listeners.append(lambda: hits.append(1))
    assert ns.get(s) == {"at": None, "asks": [], "unread": []}   # tests-1211: unread 칸
    r = ns.mark(s, "2026-12-03 07:30:00", [5, 3])
    assert r == {"at": "2026-12-03 07:30:00", "asks": [3, 5], "unread": [], "changed": True}, r
    assert hits, "화면에 알려야 함"
    r = ns.mark(s, "2026-12-03 07:10:00", [5])        # 다른 기기의 늦은 읽음: 뒤로 가지 않음
    assert r["at"] == "2026-12-03 07:30:00" and r["changed"] is False, r
    r = ns.mark(s, "2026-12-03 07:40", ["9", True])     # 분까지만, 글 번호, bool 은 버림
    assert r["at"] == "2026-12-03 07:40:00" and r["asks"] == [3, 5, 9], r
    r = ns.mark(s, None, list(range(1000, 1400)))
    assert len(r["asks"]) == ns.KEEP_ASKS and r["asks"][-1] == 1399, len(r["asks"])
    for bad in ("어제", "2026/12/03 07:00", 123):
        try:
            ns.mark(s, bad, None)
            raise SystemExit("거절해야 함: %r" % (bad,))
        except ValueError:
            pass
    s2 = Store(os.path.join(d, "plop.db"))               # 다시 켜도 남음
    assert ns.get(s2)["at"] == "2026-12-03 07:40:00"
print("notifseen_test ok")
