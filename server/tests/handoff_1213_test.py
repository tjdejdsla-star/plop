"""실제 엔진·기기·서버에 연결하지 않고 취소 경계와 배지 수를 검증한다."""
import json, os, sys, tempfile, time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
with tempfile.TemporaryDirectory(prefix='handoff-') as tmp:
    os.environ.update(PLOP_WORK_DIR=tmp, PLOP_DATA=tmp, PLOP_LINK="0", PLOP_PROBE="0")
    import config, store, worker, dispatch, flow, fixrelease, notifseen
    st = store.Store(str(Path(tmp)/'plop.db'))
    dispatch.ensure(st)
    flow.ensure(st)
    w = worker.Worker(st, "http://127.0.0.1:1")
    def make(title):
        e = st.add_entry(title, "ui")
        j = st.add_job(e, title, title, "일", [{"t": "하기"}], status="planning")
        return e,j
    eid,jid = make("사진 목록 수정")
    class Slow:
        name = "mock"
        label = "Mock"
        killed = False
        def start(self, request):
            return self
        def kill(self):
            self.killed = True
        def events(self):
            assert w.cancel(jid)
            yield {"t": "result", "ok": True, "text": json.dumps({"items":[{"title":"다시 만들어지면 실패"}]})}
    engine = Slow()
    assert w._plan_one(eid, st.entry(eid), engine, "stub")
    assert engine.killed and not w.plan_runs
    assert [r["status"] for r in st.q("SELECT status FROM jobs WHERE entry_id=?", (eid,))] == ["canceled"]
    print("PASS canceled planner, ignored late result and no duplicate job")
    eid, jid = make("자료 완성")
    tid = dispatch.new_thread(st,"자료", "시험")
    dispatch.attach(st,"job",jid,tid)
    st.x("UPDATE jobs SET status='running' WHERE id=?", (jid,))
    st.finish_job(jid, "준비됐어요.", None, "준비됐어요.")
    flow.bump()
    ib = flow.inbox(st, full=False)
    assert ib["count"] == 0 and flow.result_badge(st,ib) == [jid], ib
    assert flow.result_badge(st,dict(new=ib["new"]*2)) == [jid]
    now = time.strftime("%Y-%m-%d %H:%M:%S")
    key = "done:%s"%jid
    notifseen.mark(st, opened={key:now}, keys=[key])
    assert flow.result_badge(st,ib) == []
    notifseen.unseen(st,key)
    assert flow.result_badge(st,ib) == [jid]
    flow.seen(st,tid)
    flow.bump()
    assert flow.result_badge(st,flow.inbox(st,full=False)) == []
    print("PASS one result, no duplication, read, unread and thread opened")
    st.set(fixrelease.KEY%jid, {"phase":"applying","patch":"preserve.patch"})
    fixrelease.interrupted(st,jid)
    rec=fixrelease.state(st,jid)
    assert rec["phase"]=="interrupted" and rec["patch"]=="preserve.patch" and not fixrelease.pending(st,jid)
    print("PASS interrupted release preserves the patch without a running status")

    # An app update for an earlier job can land after a follow-up in the same conversation.
    _,follow = make("설치 상태 확인")
    dispatch.attach(st, "job", follow, tid)
    st.x("UPDATE jobs SET status='running' WHERE id=?", (follow,))
    st.finish_job(follow, "아직 반영 대기", None, "아직 반영 대기")
    flow.seen(st,tid)
    flow.appfix_mark(st,jid,"test.md")
    flow.appfix_in(st,jid,build="1730",summary="설치 확인",notify=False)
    ib = flow.inbox(st, full=False)
    assert flow.result_badge(st,ib) == [jid], ib
    assert ib['new'][0]['sub'] == "설치 확인"
    assert flow.inbox(st)['new'][0]['end']['job'] == jid
    flow.seen(st,tid)
    flow.bump()
    assert flow.result_badge(st,flow.inbox(st,full=False)) == []
    _,after = make("또 다른 요청")
    dispatch.attach(st, "job", after, tid)
    st.x("UPDATE jobs SET status='running' WHERE id=?", (after,))
    st.finish_job(after, "추가 결과", None, "추가 결과")
    flow.bump()
    assert flow.result_badge(st,flow.inbox(st,full=False)) == [after]
    print("PASS late receipt wins once and yields to the next completion")

    from unittest.mock import patch
    hand = Path(tmp)/flow._appfix_rel(after)
    hand.parent.mkdir(parents=True,exist_ok=True)
    previous = hand.parent/'preserved.patch'
    previous.write_text("original")
    hand.write_text("설치 문의 " + previous.name)
    st.set(fixrelease.KEY%after, dict(phase="released",handoff=str(hand),patch=str(previous),keys=[]))
    flow.appfix_mark(st,after,str(hand))
    with patch.object(worker, 'WORK_DIR', tmp), patch("appcopy.collect", return_value=None), patch("fixws.changes", return_value=([],[])), patch("fixrelease.mode",return_value="auto"):
        fixrelease.prepare(w,dict(id=after), "진행 확인")
        assert fixrelease.state(st,after)["patch"] == str(previous)
        st.set(fixrelease.KEY%after, dict(phase="released",handoff=str(hand),patch=str(previous),keys=[]))
        hand.write_text("별개 요청")
        fixrelease.prepare(w,dict(id=after), "새 요청")
        assert not fixrelease.state(st,after)["patch"]
    print("PASS pending handoff retains a referenced patch only")
