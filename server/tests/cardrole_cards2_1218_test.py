#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""옛 앱 호환(cardrole-1218): 결과 줄의 process 객체는 ?cards=2 일 때만. 임시 DB 로만 돈다. python3 tests/cardrole_cards2_1218_test.py"""
import json, os, sys, tempfile, time, types

HUB = os.environ.get("HUB_DIR") or os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HUB)
os.environ.setdefault("HUB_RAM_GATE", "0")
import store as S
import dispatch as D
import flow as F
import talkreply as T
import roundlog as R
import cardrole as C

tmp = tempfile.mkdtemp(prefix="hubcards2-")
st = S.Store(os.path.join(tmp, "hub.db"))
D.ensure(st)
F.ensure(st)
bad = []


def check(name, cond, got=None):
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or got is None else "  ← %r" % (got,)), flush=True)
    if not cond:
        bad.append(name)


class FakeWorker:
    def _talk_split(self, *a):
        pass


class FakeH:
    def r_job(self, qs, jid):
        j = st.job(int(jid))
        rep = json.loads(j["report"]) if j.get("report") else {}
        return {"job": {"id": j["id"], "status": j["status"], "report": rep, "result_text": j.get("result_text")}}

    def _result_file(self, p):
        return None


def r_one(h, qs, tid):
    t = D.thread(st, int(tid))
    d = D.thread_public(st, t, brief=False)
    d["items"] = F.flow_items(st, int(tid), D.thread_items(st, int(tid)))
    return d


srv = types.SimpleNamespace(STORE=st, WORKER=FakeWorker(), H=FakeH, ROUTES=[(r"/threads/(\d+)", "GET", r_one), (r"/jobs/(\d+)", "GET", FakeH.r_job)])
T.install(srv)
R.install(srv)
check("cardrole 붙이기", C.install(srv) is True)
get_one = srv.ROUTES[0][2]

t0 = time.time() - 3600
jid = st.add_job(1, "시안 만들기", "시안 만들기", "작업실", [{"t": "읽기"}, {"t": "쓰기"}], status="planning")
st.x("UPDATE jobs SET created=?, status='running', started=? WHERE id=?", (t0, t0 + 5, jid))
tid = D.new_thread(st, "시안", "작업실")
D.attach(st, "job", jid, tid)
st.finish_job(jid, "시안 3개를 만들었어요.", None, "시안 3개를 만들었어요.")
st.x("UPDATE jobs SET finished=?, report=? WHERE id=?", (t0 + 900, json.dumps({"head": "시안 3개를 만들었어요."}, ensure_ascii=False), jid))


def old_app_ok(items):
    """옛 앱 디코딩: process 는 없거나 글 목록이어야 한다."""
    for i in items:
        p = i.get("process")
        if p is not None and not (isinstance(p, list) and all(isinstance(x, str) for x in p)):
            return False
    return True


d = json.loads(json.dumps(get_one(None, {"steps": ["3"]}, str(tid)), ensure_ascii=False))
res = [i for i in d["items"] if i["kind"] == "result"]
check("cards 없이: 결과 줄은 있음", len(res) == 1 and res[0].get("latest"), d["items"])
check("cards 없이: 결과 줄에 process 객체 없음(옛 앱이 읽음)", old_app_ok(d["items"]) and "process" not in res[0], res)
d2 = get_one(None, {"steps": ["3"], "cards": ["2"]}, str(tid))
res2 = [i for i in d2["items"] if i["kind"] == "result"]
check("cards=2: 결과 줄에 process 객체", len(res2) == 1 and isinstance(res2[0].get("process"), dict), res2)
d3 = get_one(None, {"steps": ["3"]}, str(tid))
check("다음 요청에 cards=2 가 남지 않음", "process" not in [i for i in d3["items"] if i["kind"] == "result"][0])

print("실패 %d" % len(bad))
sys.exit(1 if bad else 0)
