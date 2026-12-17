"""개별 열기·안 읽음·모두 읽음의 경계와 동시 갱신."""
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import sys
import tempfile
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
import notifseen as ns
from store import Store

with tempfile.TemporaryDirectory() as tmp:
    s = Store(str(Path(tmp) / "local.db"))
    stamp = "2026-12-12 12:15:00"
    r = ns.mark(s, opened={"done:7": stamp})
    assert r["at"] is None and r["opened"] == {"done:7": stamp}
    assert not ns.mark(s, opened={"done:7": stamp})["changed"]
    ns.unseen(s, "msg:7")
    ns.unseen(s, "msg:8")
    r = ns.mark(s, keys=["msg:7"], opened={"msg:7": stamp})
    assert r["unread"] == ["msg:8"] and r["opened"]["done:7"] == stamp
    with ThreadPoolExecutor(4) as pool:
        list(pool.map(lambda i: ns.mark(s, opened={"thread:%d" % i: stamp}), range(32)))
    assert len(ns.get(s)["opened"]) == 34
    assert ns.mark(s, opened={"thread:1": "2026-12-11 12:00"})["opened"]["thread:1"] == stamp
    for bad in ([], {"bad": stamp}, {"done:7": 1}, {"msg:1": "bad"}):
        try:
            ns.mark(s, opened=bad)
        except ValueError:
            continue
        raise AssertionError(bad)
    r = ns.mark(s, stamp, [7])
    assert "opened" not in r and r["asks"] == [7] and r["unread"] == ["msg:8"]
    assert ns.mark(s, keys=["msg:8"])["unread"] == []
print("workflow ok")
