"""Isolated workbench tests. No production store or AI."""
import json, os, sys, tempfile, time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from unittest.mock import patch
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
tmp = tempfile.mkdtemp(prefix="plop-workbench-")
Path(tmp, "config.json").write_text("{}")
os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=tmp+"/config.json", PLOP_LINK="0", PLOP_SITE_FETCH="0", PLOP_PROBE="0")
import dispatch, flow, jobctl, lineopt, workbench as wb
from store import Store

class Bad(Exception):
    pass

s = Store(tmp+"/plop.db", owner=True)
dispatch.ensure(s)
flow.ensure(s)
s.listeners.append(flow.bump)
a, b, c, d = [dispatch.new_thread(s, "같은 제목", p) for p in ["하나", "둘", None, "넷"]]
lineopt.archive(s, c)
s.x("UPDATE threads SET state='hidden' WHERE id=?", (d,))
j = s.add_job(None, "디자인", "디자인", "work", [], status="running")
dispatch.attach(s, "job", j, a, at=time.time())
s.x("UPDATE jobs SET engine='codex', model='gpt-5.4' WHERE id=?", (j,))
def items():
    return wb.snapshot(s)["items"]
def save(text, rev=0, tid=a):
    try:
        return wb.save(s, tid, dict(text=text, rev=rev), Bad)
    except Bad as exc:
        return exc.args[0]
assert len(items()) == 2 and items()[0]["phase"] == "run"
assert items()[0]["model"] == "GPT-5.4"
s.x("UPDATE jobs SET model=NULL, session_id='test-session', started=30 WHERE id=?", (j,))
with patch("codex_display.session_model", return_value="gpt-5.4-mini") as session:
    assert items()[0]["model"] == "GPT-5.4-mini"
    session.assert_called_once_with("test-session", started=30, finished=None)
s.x("UPDATE jobs SET session_id=NULL WHERE id=?", (j,))
assert items()[0]["model"] == ""
s.add_ask("perm", "확인할까요?", "x", "Claude", job_id=j)
s.changed()
assert items()[0]["phase"] == "me"
jobctl.later(s, a, "내일 아침 9시")
assert items()[1]["phase"] == "later"
events = []
s.emitters.append(lambda name, payload: events.append(payload) if name == "workbench" else None)
lineopt.pin(s, a)
assert events == [{}]
assert items()[0]["id"] == a
assert all(save("x", 0, i) == 404 for i in (c, d, 999))
assert save("x"*4001) == 400 and save(23) == 400 and save("", True) == 400
with ThreadPoolExecutor(6) as pool:
    out = list(pool.map(lambda i: save("only-workbench-%d" % i), range(6)))
assert out.count(409) == 5, out
row = items()[0]
assert row["rev"] == 1 and row["draft"].startswith("only-workbench-")
assert save(row["draft"])["rev"] == 1
assert events == [{}, {"id": a}], events
assert "only-workbench-" not in json.dumps(dispatch.thread_public(s, dispatch.thread(s, a)))
assert "only-workbench-" not in json.dumps(flow.inbox(s, False))
assert save(" ", 1)["rev"] == 2 and not items()[0]["draft"]
assert save("stale", 0) == 409 and save("새 글", 2)["rev"] == 3
assert len(s.q("SELECT id FROM jobs")) == 1
k = s.add_job(None, "대기", "대기", "work", [], status="done")
dispatch.attach(s, "job", k, b, at=time.time())
s.set(flow.APPFIX, {str(k): {"state": "wait"}})
s.changed()
assert items()[1]["phase"] == "apply" and items()[1]["sub"] == flow.APPFIX_NOW
assert flow.phase(s, dispatch.thread(s, b))["phase"] == "done"
live = s.add_job(None, "새 일", "새 일", "work", [], status="queued")
dispatch.attach(s, "job", live, b, at=time.time())
s.changed()
assert items()[1]["phase"] == "run" and items()[1]["sub"] == "시작을 기다려요"
assert items()[1]["queued"] is True
assert next(t for t in wb.snapshot(s, desktop=True)["items"] if t["id"] == b)["phase"] == "wait"
assert flow.phase(s, dispatch.thread(s, b))["phase"] == "run"
s.x("UPDATE jobs SET status='done' WHERE id=?", (live,))
s.x("INSERT INTO runs(job_id,kind,engine,model,started) VALUES(?,?,?,?,?)", (live, "work","codex","gpt-5.4-mini",1))
s.x("INSERT INTO runs(job_id,kind,engine,model,started) VALUES(?,?,?,?,?)", (live, "gate","claude","opus",2))
s.set(flow.APPFIX, {})
s.changed()
assert items()[1]["model"] == "GPT-5.4-mini"
print("workbench ok")
