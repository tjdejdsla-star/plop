"""플롭-798: 바깥 행동(Gmail·Drive·알림·Mac 앱 조작) 기록과, 꺼졌다 켜질 때 확인 카드로 멈추는 복구 시험.
임시 폴더와 가짜 연결만 쓴다. 실행: python3 tests/outward_record_test.py"""
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
tmp = tempfile.TemporaryDirectory()
root = Path(tmp.name)
os.environ.update(PLOP_DATA=str(root), PLOP_CONFIG=str(root / 'config.json'), PLOP_KEYBOX_STORE=str(root / 'keys'),
                  PLOP_WORK_DIR=str(root))
import hashlib
import json

import direct as d
import store

DB = str(root / 'plop.db')
ok_n = 0


def ok(cond, msg):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + msg, flush=True)
    assert cond, msg
    ok_n += 1


def new_job(st, text):
    eid = st.add_entry(text, "app")
    return st.add_job(eid, text, text, "작업실", [], status="running", body=text, size="light", need="files", lvl="easy", kind="quick")


def unsure_ask(st, jid):
    return [dict(r) for r in st.q("SELECT id, status, kind FROM asks WHERE job_id=? AND kind=? AND status='pending'", (jid, store.UNSURE_KIND))]


# 1) 끝난 바깥 행동은 기록만 남고 확인 대상이 아니다
st = store.Store(DB, owner=True)
j_ok = new_job(st, "알림 끝난 일")
key = d.outward_begin(j_ok, 'notify')
d.outward_done(key)
ok(j_ok not in d.unsure_jobs(), "끝난 알림은 확인 대상이 아님")

# 2) 보내는 중 꺼진 Gmail 전송과 Mac 앱 조작은 확인 대상이다 (실제 전송 대신 같은 표시를 직접 남김)
j_crash = new_job(st, "보내다 꺼진 일")
fp = hashlib.sha256(json.dumps([j_crash, 'mail', ['x']], ensure_ascii=False).encode()).hexdigest()
ok(d._claim(fp, j_crash) is None, "Gmail 전송 기록을 새로 만듦")
d._mark(fp, 'writing')
mac_key = d.outward_begin(j_crash, 'mac')   # 끝내기 전에 꺼짐
ok(sorted(d.unsure_jobs().get(j_crash, [])) == sorted(['Gmail·Drive 전송', 'Mac 앱 조작']),
   "보내는 중 기록 두 개가 확인 대상 이름으로 보임")

# 3) 다시 켜면 그 일은 줄에 서고 확인 카드로 멈춘다 (다른 끝난 일은 그대로 줄에 선다)
st2 = store.Store(DB, owner=True)
ok(st2.job(j_crash)["status"] == "queued", "다시 켜면 보내던 일도 줄에 섬")
asks = unsure_ask(st2, j_crash)
ok(len(asks) == 1, "확인 카드 하나가 열림")
ok(j_crash in st2.waiting_ids(), "확인 카드 답을 기다리는 일로 표시됨")
# 3-1) 실제 줄 세우는 자리(_dispatch)를 불러도 그 일은 시작되지 않고 줄에 남는다
import worker
w2 = worker.Worker(st2, "http://127.0.0.1:0")
st2.x("UPDATE jobs SET status='done' WHERE id!=? AND status IN ('queued','running')", (j_crash,))   # 시험 안에서 다른 줄은 비워 둔다(엔진을 실제로 부르지 않게)
w2._dispatch()
ok(j_crash not in w2.active and st2.job(j_crash)["status"] == "queued", "_dispatch 를 불러도 확인 카드 답 전에는 일이 시작되지 않고 queued 로 남음")
ok(j_crash in w2.wait_reasons, "줄에서 기다리는 이유가 화면용으로 남음")

# 4) 또 꺼졌다 켜져도 답하기 전에는 카드가 하나만 남고 멈춘 상태가 유지된다
st3 = store.Store(DB, owner=True)
ok(len(unsure_ask(st3, j_crash)) == 1 and j_crash in st3.waiting_ids(), "다시 꺼져도 카드 하나로 계속 멈춤")

# 5) 확인하고 이어하기: 기록이 확인 끝으로 바뀌고 일은 멈춤이 풀린다
aid = unsure_ask(st3, j_crash)[0]["id"]
st3.decide(aid, True)
ok(j_crash not in d.unsure_jobs(), "확인 뒤에는 확인 대상이 없음")
ok(j_crash not in st3.waiting_ids() and st3.job(j_crash)["status"] == "queued", "확인 뒤 일은 줄에서 풀려 이어 감")
try:
    d._claim(fp, j_crash)
    blocked = False
except ValueError:
    blocked = True
ok(blocked, "확인 뒤에도 같은 Gmail 전송은 다시 보내지 않고 막힘")

# 6) 그만두기: 같은 상황에서 거절하면 일을 취소한다
j_no = new_job(st3, "그만둘 일")
fp2 = hashlib.sha256(json.dumps([j_no, 'drive', ['y']], ensure_ascii=False).encode()).hexdigest()
d._claim(fp2, j_no)
d._mark(fp2, 'uncertain')
st4 = store.Store(DB, owner=True)
aid2 = unsure_ask(st4, j_no)
ok(len(aid2) == 1, "그만둘 일에도 확인 카드가 열림")
st4.decide(aid2[0]["id"], False)
ok(st4.job(j_no)["status"] == "canceled", "그만두기를 고르면 일이 취소됨")

print("outward_record_test %d개 통과" % ok_n, flush=True)
