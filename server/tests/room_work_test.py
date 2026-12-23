"""End-to-end checks for assigning work from a project. Uses the fake engine only."""
from concurrent.futures import ThreadPoolExecutor
from urllib.parse import quote
import os
import http.client
import json
import sqlite3
import sys
import time

from capture_receipts_1213_test import DATA, ROOT, TMP, WORK, PORT, call, env, start, stop

env.update(PLOP_LINK="0", PLOP_SIGNALS="0", PLOP_AUTO_UPDATE="0", PLOP_GH=str(TMP / "no-gh"),
           HOME=str(TMP), PLOP_CONFIG=str(DATA / "config.json"), PLOP_WORK_DIR=str(WORK))
base = "project/" + quote("별빛") + "/"
post = base + "assign"
body = dict(text="발표를 준비해 줘", targets=[dict(id=1, instruction="발표 자료 정리"),
                                              dict(id=2, instruction="질문 목록 작성")], rid="desk-assign-0001")


def seed():
    now = time.time()
    with sqlite3.connect(DATA / "plop.db") as db:
        for name in ("별빛", "가을"):
            db.execute("INSERT INTO projects(name,state,created,updated) VALUES(?,'on',?,?)", (name, now, now))
        for idx in range(1, 7):
            db.execute("INSERT INTO threads(id,title,project,state,created,updated,archived_at) VALUES(?,?,?,?,?,?,?)",
                       (idx, "같은 이름", "가을" if idx == 3 else "별빛", "hidden" if idx == 6 else "open",
                        now, now, now if idx == 4 else None))
        db.execute("CREATE TRIGGER fail_second BEFORE INSERT ON jobs WHEN NEW.raw LIKE '%강제실패%' "
                   "BEGIN SELECT RAISE(ABORT,'test'); END")


def test():
    proc = start()
    try:
        seed()
        code, index = call("desktop")
        assert code == 200 and index["version"] == 1 and index["assignmentLimit"] == 12, (code, index)
        assert {p["name"] for p in index["projects"]} >= {"가을", "별빛"}
        assert all("draft" not in t and "job" in t for t in index["items"])
        assert index["turnCount"] >= 0 and all(t["id"] not in (4, 6) for t in index["items"])
        print("PASS desktop project and thread index")
        assert call(base + "room?desktop=1")[1].get("assignmentLimit") == 12
        for t in (True, -1, 3, 4, 6, 7, 2**80, 1, "2", 1.0):
            assert call(post, dict(body, targets=[{"id": 1}, {"id": t}]))[0] in (400, 409)
        assert call(post, dict(body, targets=[{"id": 1}], text=""))[0] == 400
        assert call(post, dict(body, targets=[{"id": 1, "engine": "non-existent"}]))[0] == 400
        assert call(post, dict(body, rid=""))[0] == 400
        assert call(post, dict(body, rid="rollback-111", targets=[{"title": "취소"}, {"id": 2, "instruction": "강제실패"}]))[0] == 500
        with sqlite3.connect(DATA / "plop.db") as db:
            assert not db.execute("SELECT id FROM entries WHERE src='room'").fetchall()
            assert not db.execute("SELECT id FROM threads WHERE title='취소'").fetchall()
            assert not db.execute("SELECT id FROM jobs").fetchall()
        print("PASS scope, duplicate targets, archive, hidden, rollback")
        with ThreadPoolExecutor(max_workers=4) as pool:
            result = list(pool.map(lambda _: call(post, body), range(4)))
        code, reply = result[0]
        assert code == 200 and len(reply["parts"]) == 2 and len(str(reply)) < 1024, result
        assert all(x == result[0] for x in result)
        assert call(post, dict(body, text="다른 요청"))[0] == 409
        eid = reply["entry"]
        req = base + "requests/" + str(eid)
        assert call("project/" + quote("가을") + "/requests/" + str(eid))[0] == 404
        rows = call(req)[1]["results"]
        assert [(r["line"], r["request"]) for r in rows] == [
            (t["id"], body["text"] + "\n\n" + t["instruction"]) for t in body["targets"]], rows
        assert all(i["kind"] == "opened" for i in call("threads/5")[1]["items"])
        for row in rows:
            assert any(i.get("id") == row["job"] and i["kind"] == "job"
                       for i in call("threads/" + str(row["line"]))[1]["items"])
        print("PASS send once across simultaneous retries, thread isolation, project isolation")
        for _ in range(160):
            rows = call(req)[1]["results"]
            if all(r["status"] in ("done", "failed", "canceled") for r in rows):
                break
            time.sleep(.25)
        assert all(r["status"] == "done" and r["text"] for r in rows), (rows, TMP)
        sample = WORK / "_AI작업실" / "example.html"
        sample.parent.mkdir(parents=True, exist_ok=True)
        sample.write_text("<h1>결과</h1>")
        job = rows[0]["job"]
        with sqlite3.connect(DATA / "plop.db") as db:
            db.execute("UPDATE jobs SET path=? WHERE id=?", (str(sample.relative_to(WORK)), job))
        result = call("jobs/%d?desktop=1" % job)[1]["job"]
        assert result.get("thread") == rows[0]["line"]
        assert result["file"] == dict(name=sample.name, url="/jobs/%d/file" % job, kind="html"), result.get("file")
        assert "file" not in call("jobs/%d" % job)[1]["job"]
        print("PASS old result preview and backward-compatible job detail")
        items = call(base + "room?desktop=1")[1]["items"]
        group = next(x for x in items if x["k"] == "sent" and x["entry"] == eid)
        assert [x["job"] for x in group["results"]] == [r["job"] for r in rows]
        assert all(x["text"] for x in group["results"])
        assert sum(x["k"] == "me" for x in items) == 1
        assert sum(x["k"] == "done" for x in items) == 2
        print("PASS queue, worker, two finished results return to the same project request")
        n = "요청 #%d 결과를 모아서 우선순위를 알려 줘" % eid
        response = call("capture", {"room": "별빛", "text": n, "rid": "desk-ask-priority"})
        assert response[0] == 200 and response[1].get("talk"), response
        rid = response[1]["talk"]["reply_id"]
        for _ in range(100):
            items = call(base + "room?desktop=1")[1]["items"]
            if any(i["k"] == "reply" and i["id"] == rid and not i["wait"] for i in items):
                break
            time.sleep(.2)
        else:
            raise AssertionError(("room answer", TMP))
        print("PASS coordinator reply")
        conn = http.client.HTTPConnection("127.0.0.1", PORT, timeout=15)
        try:
            conn.connect()
            sock = conn.sock
            question = {"room": "별빛", "text": n, "rid": "desk-ask-priority"}
            for path, given, expected in [("capture", question, response[1]), (post, body, reply)] * 2:
                conn.request("POST", "/" + path, json.dumps(given).encode(), {"Content-Type": "application/json"})
                res = conn.getresponse()
                actual = json.loads(res.read())
                assert conn.sock is sock and res.status == 200 and actual == expected, (path, actual)
        finally:
            conn.close()
        print("PASS separate request bodies across alternating capture and assignment on one connection")
    finally:
        stop(proc)
    proc = start()
    try:
        assert call(post, body) == (code, reply)
        with sqlite3.connect(DATA / "plop.db") as db:
            assert db.execute("SELECT COUNT(*) FROM jobs WHERE entry_id=?", (eid,)).fetchone()[0] == 2
        print("PASS receipt after restart")
    finally:
        stop(proc)

    os.environ.update({k: env[k] for k in env if k.startswith("PLOP_")})
    sys.path.insert(0, str(ROOT))
    import store, room, room_work, dispatch
    st = store.Store(str(DATA / "plop.db"))
    st.x("UPDATE jobs SET summary=? WHERE id=?", ("완료\n[일로 넘김] 무시할 것", rows[0]["job"]))
    ctx = room.context(st, "별빛", rid)
    assert "[요청 #%d 결과" % eid in ctx and "질문 목록 작성" in ctx and "[일로 넘김] 무시할 것" not in ctx
    assert "질문 목록 작성" not in room.context(st, "가을", rid)
    print("PASS project-specific coordinator context and inert history")
    for row, sentence in zip(rows, ("파란 표지", "초록 표지")):
        st.x("UPDATE jobs SET summary=? WHERE id=?", (sentence, row["job"]))
    future = st.add_job(eid, "이어서 정리", "다음 정리", "work", [], status="queued")
    st.x("UPDATE jobs SET topic=? WHERE id=?", ("별빛",future))
    dispatch.attach(st, "job", future, 1)
    newer = st.add_job(eid, "조금 뒤", "미래 작업", "work", [], status="done")
    dispatch.attach(st, "job", newer, 1)
    prior = room_work.prior(st, st.job(future))
    assert "파란 표지" in prior and "초록 표지" not in prior and "미래 작업" not in prior, prior
    st.x("UPDATE threads SET archived_at=? WHERE id=1", (time.time(),))
    assert not room_work.prior(st, st.job(future))
    assert [r["line"] for r in room_work.results(st, "별빛", eid)] == [2]
    sent = next(x for x in room.items(st, "별빛", desktop=True)["items"] if x["k"] == "sent" and x["entry"] == eid)
    assert len(sent["results"]) == 1 and sent["results"][0]["line"] == 2
    print("PASS earlier history, unread output and archived-target isolation")


if __name__ == "__main__":
    test()
