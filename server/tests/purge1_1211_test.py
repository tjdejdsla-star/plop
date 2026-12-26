#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""purge1-1211: 최근 삭제된 항목 '완전히 지우기'와 30일 지난 것 실제로 지움.
임시 폴더만 쓴다:  python3 tests/purge1_1211_test.py"""
from __future__ import annotations
from _tools import check
import json, os, sys, tempfile, time, types, subprocess

os.environ.setdefault("PLOP_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True


T = os.path.realpath(tempfile.mkdtemp(prefix="purge1211-"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_WORK_DIR=T + "/Work", PLOP_PROBE="0", PLOP_SELF_RESTART="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work")
json.dump({"ram_gate": False}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import store, dispatch, trash  # noqa: E402

st = store.Store(T + "/data/plop.db")
try:
    dispatch.ensure(st)
except Exception:
    pass
st.x("CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL)")
st.x("CREATE TABLE IF NOT EXISTS thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref))")
trash.ensure(st)
now = time.time()


def thread(title, project="plop", status="done"):
    st.x("INSERT INTO threads(project,title,state,created,updated) VALUES(?,?,?,?,?)", (project, title, "open", now, now))
    tid = st.q("SELECT MAX(id) m FROM threads")[0]["m"]
    jid = st.add_job(None, title + " 일", title + " 일", project, [], status=status)
    st.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(?,?,?,?)", (tid, "job", jid, now))
    st.x("INSERT INTO talk(role,text,at) VALUES(?,?,?)", ("me", title + " 말", now))
    talk = st.q("SELECT MAX(id) m FROM talk")[0]["m"]
    st.x("INSERT INTO thread_items(thread,kind,ref,at) VALUES(?,?,?,?)", (tid, "talk", talk, now))
    st.x("INSERT INTO asks(kind,title,what,status,blocking,job_id,created) VALUES(?,?,?,?,?,?,?)", ("perm", "허락", "쓰기", "done", 1, jid, now))
    st.x("INSERT INTO done(job_id,title,at) VALUES(?,?,?)", (jid, title, now))
    st.x("INSERT INTO runs(job_id,kind,started) VALUES(?,?,?)", (jid, "work", now))
    return tid, jid, talk


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class FW:
    def cancel(self, jid):
        st.x("UPDATE jobs SET status='canceled' WHERE id=?", (jid,))
        return True


routes = []
trash.install(st, FW(), routes, Bad)
R = {(r[0], r[1]): r[2] for r in routes}


class H:
    def __init__(self, b=None):
        self._b = b or {}

    def body(self, *a, **k):
        return self._b


def call(path, method, b=None, *g):
    try:
        return 200, R[(path, method)](H(b), {}, *g)
    except Bad as e:
        return e.code, e.msg


def gone(tid, jid, talk):
    return (not st.q("SELECT 1 FROM threads WHERE id=?", (tid,)) and not st.q("SELECT 1 FROM jobs WHERE id=?", (jid,))
            and not st.q("SELECT 1 FROM talk WHERE id=?", (talk,)) and not st.q("SELECT 1 FROM asks WHERE job_id=?", (jid,))
            and not st.q("SELECT 1 FROM done WHERE job_id=?", (jid,)) and not st.q("SELECT 1 FROM thread_items WHERE thread=?", (tid,)))


print("1. 줄 하나 완전히 지우기")
a = thread("가")
b = thread("나")
c, out = call(r"/trash/purge", "POST", {"thread": a[0]})
check("지우지 않은 줄은 400", c == 400 and "최근 삭제된 항목" in out, (c, out))
call(r"/threads/(\d+)/delete", "POST", None, str(a[0]))
c, out = call(r"/trash", "GET")
check("목록에 purge 표시와 줄", out.get("purge") is True and any(t["id"] == a[0] for t in out["threads"]), out)
c, out = call(r"/trash/purge", "POST", {"thread": a[0]})
check("완전히 지우기: 줄 1", c == 200 and out == {"ok": True, "threads": 1, "projects": 0, "memos": 0}, (c, out))
check("줄·일·말·물음·결과 모두 없어짐", gone(*a))
check("쓴 양 기록(runs)은 남김", st.q("SELECT 1 FROM runs WHERE job_id=?", (a[1],)))
check("다른 줄은 그대로", st.q("SELECT 1 FROM threads WHERE id=?", (b[0],)) and st.q("SELECT 1 FROM jobs WHERE id=?", (b[1],)))
c, out = call(r"/trash/purge", "POST", {"thread": a[0]})
check("없는 줄은 404", c == 404, (c, out))
c, out = call(r"/trash/purge", "POST", {"thread": "x"})
check("이상한 번호는 400", c == 400, (c, out))
c, out = call(r"/trash/purge", "POST", {})
check("아무것도 안 주면 400", c == 400 and "thread" in out, (c, out))

print("2. 프로젝트 완전히 지우기")
p1 = thread("다", project="정원")
p2 = thread("라", project="정원")
call(r"/projects/delete", "POST", {"name": "정원"})
c, out = call(r"/trash/purge", "POST", {"project": "정원"})
check("프로젝트 하나·줄 둘", c == 200 and out["projects"] == 1 and out["threads"] == 2, (c, out))
check("두 줄 다 없어짐", gone(*p1) and gone(*p2))
check("trash_projects 에서도 빠짐", not st.q("SELECT 1 FROM trash_projects WHERE name='정원'"))
c, out = call(r"/projects/restore", "POST", {"name": "정원"})
check("되살리기는 404", c == 404, (c, out))
c, out = call(r"/trash/purge", "POST", {"project": "없는곳"})
check("없는 프로젝트 404", c == 404, (c, out))

print("3. 모두 완전히 지우기")
q1 = thread("마")
q2 = thread("바", project="책")
call(r"/threads/(\d+)/delete", "POST", None, str(q1[0]))
call(r"/projects/delete", "POST", {"name": "책"})
c, out = call(r"/trash/purge", "POST", {"all": True})
check("모두: 줄 2·프로젝트 1", c == 200 and out["threads"] == 2 and out["projects"] == 1, (c, out))
check("둘 다 없어짐", gone(*q1) and gone(*q2))
check("지우지 않은 줄은 남음", st.q("SELECT 1 FROM threads WHERE id=?", (b[0],)))
c, out = call(r"/trash", "GET")
check("최근 삭제된 항목 비었음", out["threads"] == [] and out["projects"] == [], out)

print("4. 30일 지난 것은 저절로 실제로 지움")
o1 = thread("사")
o2 = thread("아")
o3 = thread("자", project="옛것")
call(r"/threads/(\d+)/delete", "POST", None, str(o1[0]))
call(r"/threads/(\d+)/delete", "POST", None, str(o2[0]))
call(r"/projects/delete", "POST", {"name": "옛것"})
old = now - 31 * 86400
st.x("UPDATE threads SET deleted_at=? WHERE id IN (?,?)", (old, o1[0], o3[0]))
st.x("UPDATE trash_projects SET deleted_at=? WHERE name='옛것'", (old,))
n = trash.sweep(st)
check("31일 된 줄 둘(하나는 프로젝트 줄)을 지움", n == 2 and gone(*o1) and gone(*o3), n)
check("29일 안 된 줄은 남음", st.q("SELECT 1 FROM threads WHERE id=?", (o2[0],)))
check("31일 된 프로젝트도 빠짐", not st.q("SELECT 1 FROM trash_projects WHERE name='옛것'"))
st.x("UPDATE threads SET purged=1 WHERE id=?", (o2[0],))
trash.sweep(st)
check("옛 판이 purged=1 로만 둔 줄도 지움", gone(*o2))

print("5. 도는 일은 건드리지 않음")
r1 = thread("차", status="running")
st.x("UPDATE threads SET deleted_at=?, state='hidden' WHERE id=?", (now, r1[0]))   # 지운 표시만(멈추지 않은 채)
call(r"/trash/purge", "POST", {"thread": r1[0]})
check("도는 일이 있으면 그 일과 줄은 남김", st.q("SELECT 1 FROM threads WHERE id=?", (r1[0],)) and st.q("SELECT 1 FROM jobs WHERE id=?", (r1[1],)))

print("통과 %d" % check.n)
