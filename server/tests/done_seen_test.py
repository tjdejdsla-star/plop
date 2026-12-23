"""plopfix-196: 끝났지만 열어 보지 않은 일은 state.done[].fresh, 열면(/jobs/:id/seen → done_seen) 꺼진다.
옛 기록(열이 비어 있음)은 확인한 것으로 친다."""
import os, sys, tempfile
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from store import Store

with tempfile.TemporaryDirectory() as d:
    s = Store(os.path.join(d, "plop.db"))
    s.x("INSERT INTO done(job_id,title,cat,at) VALUES(1,'옛 일','작업실',1)")   # 이 고침 전에 끝난 일
    s.add_done("새 일", "작업실", job_id=2)
    by = {x["title"]: x for x in s.state()["done"]}
    assert "fresh" not in by["옛 일"], by["옛 일"]
    assert by["새 일"].get("fresh") is True, by["새 일"]
    assert s.done_seen(2) is True
    assert s.done_seen(2) is False   # 두 번째는 바뀔 게 없다
    assert "fresh" not in {x["title"]: x for x in s.state()["done"]}["새 일"]
print("done_seen_test ok")
