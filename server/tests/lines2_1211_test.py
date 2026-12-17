#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""lines2-1211: 줄 고정·보관·메모·여러 줄 한꺼번에. 임시 폴더만:  python3 tests/lines2_1211_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time, types

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = bad_n = 0


def check(name, cond, info=None):
    global ok_n, bad_n
    if cond:
        ok_n += 1
    else:
        bad_n += 1
        print("실패:", name, str(info)[:500])


T = os.path.realpath(tempfile.mkdtemp(prefix="lines2-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0", HUB_SELF_RESTART="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work")
json.dump({"ram_gate": False}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import store, dispatch, trash, flow, lineopt  # noqa: E402

st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)
trash.ensure(st)
flow.ensure(st)
now = time.time()


def thread(title, project="plop", at=None):
    tid = dispatch.new_thread(st, title, project)
    st.x("UPDATE threads SET updated=? WHERE id=?", (at or now, tid))
    jid = st.add_job(None, title + " 일", title + " 일", project, [], status="done")
    dispatch.attach(st, "job", jid, tid, at=at or now)
    return tid, jid


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


routes = []
srv = types.SimpleNamespace(STORE=st, ROUTES=routes, Bad=Bad, WORKER=None)
dispatch.install(st, None, routes, Bad, loop=False)
lineopt.install(srv)


class H:
    def __init__(self, body=None):
        self._b = body or {}

    def body(self):
        return self._b


def call(path, method="GET", body=None, qs=None):
    import re
    for pat, m, fn in routes:
        mm = re.fullmatch(pat, path)
        if mm and m == method:
            return fn(H(body), qs or {}, *mm.groups())
    raise AssertionError("주소 없음 " + path)


a, ja = thread("가", at=now - 300)
b, jb = thread("나", at=now - 200)
c, jc = thread("다", at=now - 100)
ids = lambda r: [t["id"] for t in r["threads"]]
check("처음 차례", ids(call("/threads"))[:3] == [c, b, a], ids(call("/threads")))
call("/threads/%d/pin" % a, "POST", {})
r = call("/threads")
check("205 고정 맨 위", ids(r)[0] == a and r["threads"][0].get("pinned"), ids(r))
call("/threads/%d/pin" % a, "POST", {"on": False})
check("205 고정 풀기", ids(call("/threads"))[0] == c)

call("/threads/%d/archive" % b, "POST", {})
check("190 보관하면 목록에서 빠짐", b not in ids(call("/threads")))
check("190 보관함", ids(call("/threads/archived")) == [b])
check("190 ?archived=1", ids(call("/threads", qs={"archived": ["1"]})) == [b])
cards = call("/projects/cards")
check("190 카드에서도 빠짐", b not in [t["id"] for p in cards["projects"] for t in p["threads"]])
check("190 열린 줄(나누는 AI)에서도", b not in [t["id"] for t in dispatch.open_threads(st)])
check("190 일은 그대로", st.job(jb)["status"] == "done")
jn = st.add_job(None, "새 일", "새 일", "plop", [], status="queued")
dispatch.attach(st, "job", jn, b)
check("190 새 일이 붙으면 꺼냄", b in ids(call("/threads")))
call("/threads/%d/archive" % b, "POST", {})
dispatch.attach(st, "job", jn, b, at=now - 50)
check("190 옛 것을 다시 붙이면 그대로 보관", b not in ids(call("/threads")))
call("/threads/%d/archive" % b, "POST", {"on": False})

r = call("/threads/%d/memo" % c, "POST", {"text": "  색은  무채색만  "})
check("212 메모", r["memo"] == "색은 무채색만")
check("212 목록에 메모", [t for t in call("/threads")["threads"] if t["id"] == c][0].get("memo") == "색은 무채색만")
check("212 일 AI 에 넘김", "무채색만" in lineopt.job_note(st, jc))
kid = st.add_job(None, "하위", "하위", "plop", [], status="queued", parent=jc)
check("212 하위 일에도", "무채색만" in lineopt.job_note(st, kid))
check("212 다른 줄은 없음", lineopt.job_note(st, ja) == "")
check("212 줄 대화에도", "무채색만" in dispatch.thread_context(st, c))
call("/threads/%d/memo" % c, "POST", {"text": ""})
check("212 지우기", lineopt.job_note(st, jc) == "")
check("212 길이", len(call("/threads/%d/memo" % c, "POST", {"text": "x" * 900})["memo"]) == 500)

r = call("/threads/bulk", "POST", {"ids": [a, b, 999], "do": "pin"})
check("192 여러 줄 고정", r["done"] == [a, b] and r["failed"][0]["id"] == 999, r)
r = call("/threads/bulk", "POST", {"ids": [a, b], "do": "delete"})
check("192 여러 줄 지우기", r["ok"] and not ({a, b} & set(ids(call("/threads")))), r)
check("192 최근 삭제됨에", {a, b} <= {t["id"] for t in trash.listing(st)["threads"]})
r = call("/threads/bulk", "POST", {"ids": [a, b], "do": "restore"})
check("192 되살리기", r["ok"] and {a, b} <= set(ids(call("/threads"))), r)
r = call("/threads/bulk", "POST", {"ids": [a], "do": "seen"})
check("192 읽음", r["ok"], r)
try:
    call("/threads/bulk", "POST", {"ids": [a], "do": "zap"})
    check("192 모르는 동작 400", False)
except Bad as e:
    check("192 모르는 동작 400", e.code == 400)
try:
    call("/threads/bulk", "POST", {"ids": list(range(300)), "do": "pin"})
    check("192 너무 많음", False)
except Bad as e:
    check("192 너무 많음", e.code == 400)
try:
    call("/threads/9999/pin", "POST", {})
    check("없는 줄 404", False)
except Bad as e:
    check("없는 줄 404", e.code == 404)

pn = dispatch.add_project(st, "고정할것", "about")
pn = pn.get("name") if isinstance(pn, dict) else "고정할것"
dispatch.add_project(st, "다른것", "about")
call("/projects/pin", "POST", {"name": pn})
check("205 프로젝트 고정", call("/projects/cards")["projects"][0]["name"] == pn and call("/projects/cards")["projects"][0].get("pinned"))
print("통과 %d, 실패 %d" % (ok_n, bad_n))
sys.stdout.flush()
sys.exit(1 if bad_n else 0)
