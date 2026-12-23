"""공통 조회와 대기열 회귀 시험. 임시 저장소와 예시 자료만 사용한다."""
import json
import os
from pathlib import Path
import sys
import tempfile
import time
import unittest
from concurrent.futures import ThreadPoolExecutor
from unittest.mock import patch

root = Path(tempfile.mkdtemp(prefix="plop-read-"))
os.environ.update(PLOP_DATA=str(root), PLOP_CONFIG=str(root / "config.json"),
                  PLOP_WORK_DIR=str(root), PLOP_PROBE="0", PLOP_RAM_GATE="0", PLOP_LINK="0")
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import dispatch
import flow
import queue_policy
import roundlog
import thread_read
import timeline_read
from store import Store


class ReadTests(unittest.TestCase):
    def setUp(self):
        self.s = Store(str(root / (self._testMethodName + ".db")))
        dispatch.ensure(self.s)
        flow._ready.discard(id(self.s))  # 닫힌 시험 저장소와 같은 객체 번호를 받을 수 있다.
        flow.ensure(self.s)
        self.s.listeners.append(flow.bump)
        self.addCleanup(self.s.db.close)

    def add(self, tid=None, status="done", kind=None, parent=None):
        s = self.s
        if tid is None:
            tid = dispatch.new_thread(s, "같은 이름", None)
        jid = s.add_job(None, "예시", "작업", "일", [{"t": "단계", "s": "c"}],
                        status=status, kind=kind, parent=parent)
        if not parent:
            dispatch.attach(s, "job", jid, tid)
        if status == "done":
            s.update_job(jid, finished=time.time(), summary="완료")
            s.add_done("작업", "일", summary="완료", job_id=jid)
        return tid, jid

    def measured(self, fn):
        calls = []
        # dbmemo 가 표 이름과 바깥 쓰기를 알아보는 물음(EXPLAIN·PRAGMA)은 자료를 읽는 물음이 아니라 세지 않는다
        self.s.db.set_trace_callback(lambda sql: calls.append(sql) if sql.split()[0] not in ("EXPLAIN", "PRAGMA") else None)
        try:
            result = fn()
        finally:
            self.s.db.set_trace_callback(None)
        return result, len(calls)

    def test_bounded_reads(self):
        rows = [dispatch.thread(self.s, self.add()[0]) for _ in range(70)]
        first, one = self.measured(lambda: dispatch.threads_public(self.s, rows[:1]))
        many, all_count = self.measured(lambda: dispatch.threads_public(self.s, rows))
        self.assertEqual(first, many[:1])
        self.assertEqual([d["id"] for d in many], [t["id"] for t in rows])
        self.assertLessEqual(all_count, one + 1)
        self.assertLess(all_count, 14)
        self.assertIsNone(thread_read.current(self.s))

    def test_nested_and_concurrent_reads(self):
        tid, jid = self.add(status="running")
        other, _ = self.add()
        s = self.s
        with flow.read_threads(s, [tid]) as old:
            with self.assertRaises(ValueError):
                with flow.read_threads(s, [other]) as fresh:
                    self.assertIsNot(old, fresh)
                    raise ValueError("예시")
            self.assertIs(thread_read.current(s), old)
            s.update_job(jid, status="done", finished=time.time())
            with ThreadPoolExecutor(max_workers=1) as pool:
                state = pool.submit(dispatch.thread_state, s, tid).result(timeout=10)
            self.assertTrue(state.startswith("끝남"))
            self.assertEqual(dispatch.thread_state(s, tid), "하는 중")
        self.assertTrue(dispatch.thread_state(s, tid).startswith("끝남"))
        self.assertIsNone(thread_read.current(s))

    def test_project_and_approval(self):
        tid, parent = self.add(status="running", kind="project")
        _, child = self.add(tid, "running", "mission", parent)
        s = self.s
        s.x("UPDATE jobs SET notes=? WHERE id=?", (json.dumps([{"t": "검토하는 중"}]), child))
        s.add_ask("perm", "확인", "내용", "예시", job_id=child)
        row = dispatch.thread_public(s, dispatch.thread(s, tid))
        self.assertEqual(row["state"], "하는 중")
        self.assertEqual(row["now"], "검토하는 중")
        self.assertEqual(row["phase"], "me")
        self.assertEqual(row["need"]["kind"], "ask")
        self.assertTrue(row["steps"][0]["plan"])
        state = s.state()
        self.assertEqual(state["asks"][0]["job"]["id"], parent)
        self.assertTrue(state["jobs"][0]["missions"][0]["waiting"])
        self.assertEqual(state["jobs"][0], s.job_public(s.job(parent)))

    def test_relocated_chat(self):
        s = self.s
        other, jid = self.add()
        here = dispatch.new_thread(s, "다른 곳")
        for extra in ({"trace": {"jobs": [jid, {"id": jid}]}},
                      {"relocated": {"thread": other}, "link_memo": {"id": 7}}):
            msg = s.add_talk("hub", "예시", extra=extra)
            dispatch.attach(s, "talk", msg, here)
        for _ in range(60):
            dispatch.attach(s, "talk", s.add_talk("me", "예시"), here)
        items, calls = self.measured(lambda: dispatch.thread_items(s, here))
        self.assertFalse(any(j["kind"] == "job" for j in items))
        self.assertTrue(items[0]["relay"])
        self.assertEqual(items[0]["to_thread"], other)
        self.assertEqual(items[0]["link_memo"], {"id": 7})
        self.assertEqual([i["to"]["id"] for i in flow.flow_items(s, here, items) if i["kind"] == "moved"], [other])
        self.assertLessEqual(calls, 7)

    def test_relocation_filters_only_the_moved_exchange(self):
        s = self.s
        here, local = self.add(status="queued")
        other, foreign = self.add(status="queued")
        unrelated = s.add_talk("me", "남아야 할 말")
        dispatch.attach(s, "talk", unrelated, here)
        request = s.add_talk("me", "예시")
        dispatch.attach(s, "talk", request, here)
        reply = s.add_talk("hub", "다른 대화에 보낼 답", extra={"trace": {"jobs": [foreign]}})
        dispatch.attach(s, "talk", reply, here)
        dispatch._say_moved(s, here, foreign, other)
        dispatch.attach(s, "talk", s.add_talk("hub", "같은 자리로 옮겼어요", extra={
            "relocated": {"job": foreign, "thread": other}}), here)

        before = s.db.total_changes
        for _ in range(2):
            with flow.read_threads(s, [here], detail=True):
                items = flow.flow_items(s, here, dispatch.thread_items(s, here))
            self.assertEqual([i["to"]["id"] for i in items if i["kind"] == "moved"], [other])
            self.assertEqual([i["id"] for i in items if i["kind"] == "job"], [local])
            self.assertEqual([i["id"] for i in items if i.get("who") == "me"], [unrelated])
            context = dispatch.thread_context(s, here)
            self.assertIn("남아야 할 말", context)
            self.assertNotIn("다른 대화에 보낼 답", context)
            self.assertNotIn("따로 처리해요", context)
        self.assertEqual([i["id"] for i in dispatch.thread_items(s, other) if i["kind"] == "job"], [foreign])
        self.assertEqual(s.db.total_changes, before)

    def test_mixed_references_and_a_returned_job(self):
        s = self.s
        other, foreign = self.add(status="queued")
        here = dispatch.new_thread(s, "같은 이름")
        local = s.add_job(None, "같이 볼 요청", "현재 대화의 일", "일", [], status="queued")
        pending_request = s.add_talk("me", "묶어서 부탁한 말")
        dispatch.attach(s, "talk", pending_request, here)
        reply = s.add_talk("hub", "묶음 응답", extra={"moved": {"jobs": [foreign, local]}})
        dispatch.attach(s, "talk", reply, here)
        dispatch.attach(s, "job", local, here)
        later = s.add_talk("me", "바로 앞에 쓴 별개 이야기")
        dispatch.attach(s, "talk", later, here)
        reply = s.add_talk("hub", "다른 곳으로 간 답", extra={"trace": {"jobs": [foreign]}})
        dispatch.attach(s, "talk", reply, here)

        items = flow.flow_items(s, here, dispatch.thread_items(s, here))
        self.assertEqual([i["to"]["id"] for i in items if i["kind"] == "moved"], [other])
        self.assertEqual([i["id"] for i in items if i["kind"] == "job"], [local])
        self.assertEqual([i["id"] for i in items if i.get("who") == "me"], [pending_request, later])

        dispatch._say_moved(s, here, foreign, other)
        dispatch.attach(s, "job", foreign, here)
        items = flow.flow_items(s, here, dispatch.thread_items(s, here))
        self.assertFalse(any(i.get("relocated") or i["kind"] == "moved" for i in items))
        self.assertEqual({i["id"] for i in items if i["kind"] == "job"}, {local, foreign})

    def test_history_and_chunking(self):
        tid, jid = self.add()
        for _ in range(25):
            self.add(tid)
        records, calls = self.measured(lambda: roundlog.result_items(self.s, tid))
        self.assertEqual(len(records), 26)
        self.assertLess(calls, 12)
        rows = list(thread_read.select_ids(self.s, "SELECT id FROM jobs WHERE id IN ({ids})",
                                           list(range(801, 1700)) + [jid, jid]))
        self.assertEqual([r[0] for r in rows], [jid])
        self.assertEqual(list(thread_read.select_ids(self.s, "SELECT 1", [])), [])

    def test_detail_scope(self):
        s = self.s
        tid, jid = self.add()
        other, other_job = self.add()
        patterns = ("fixrelease:%d", "ship_card:%d")
        with flow.read_threads(s, [tid, other], detail=True) as page:
            def history(key):
                return timeline_read.history_for(s, key, flow._jobs(s, key), "talkreply_rounds")
            one = history(tid)
            self.assertIs(one, history(tid))
            self.assertNotIn(other_job, one.done)
            self.assertIn(other_job, history(other).done)
            self.assertFalse(page.has_metadata(jid, patterns))
            self.assertEqual(dispatch.thread_items(s, tid)[0]["id"], jid)
        s.set("fixrelease:%d" % jid, {"phase": "review"})
        with flow.read_threads(s, [tid], detail=True) as page:
            self.assertTrue(page.has_metadata(jid, patterns))
            self.assertIsNot(history(tid), one)

    def test_media_isolation(self):
        import server
        s = self.s
        tid, parent = self.add()
        _, child = self.add(tid, "done", "mission", parent)
        other, job = self.add()
        files = ["플롭-%d-후-%s.png" % pair for pair in ((child, "미션"), (job, "다른일"))]
        with patch.dict(flow._SRV, H=server.H), patch.object(server.H, "_result_file",
                side_effect=lambda path: (path, "image") if path else None), \
                patch.object(server.os.path, "getmtime", return_value=42), \
                patch.object(server.os, "listdir", return_value=files) as listing:
            with flow.read_threads(s, [tid, other]) as page:
                pairs = flow._job_shots(server.H, page, parent)
                self.assertEqual(pairs[0]["name"], "미션")
                self.assertEqual(flow._job_shots(server.H, page, job)[0]["name"], "다른일")
            self.assertEqual(listing.call_count, 1)

    def test_closed_and_pending(self):
        s = self.s
        tid, jid = self.add(status="running")
        s.add_ask("perm", "기한 지남", "예시", "예시", job_id=jid, timeout=-5)
        self.assertFalse(s.state()["asks"])
        self.assertTrue(s.state()["jobs"][0]["waiting"])
        self.assertEqual(flow.phase(s, dispatch.thread(s, tid))["phase"], "run")
        _, canceled = self.add(tid, "canceled")
        s.update_job(canceled, summary="")
        self.assertEqual(dispatch.thread_public(s, dispatch.thread(s, tid))["steps"][0]["job"], jid)

    def test_old_steps_fold_before_model_lookup(self):
        jobs = [dict(id=i, title="예시", status="done") for i in range(80)]
        with patch.object(dispatch, "job_model_meta", return_value={}) as lookup:
            steps = flow._steps(jobs, {"text": "확인"}, True)
        self.assertEqual(len(steps), flow.STEPS_MAX)
        self.assertEqual(lookup.call_count, flow.STEPS_MAX - 3)
        self.assertEqual(steps[0]["t"], "71단계 끝남")
        self.assertEqual([row["s"] for row in steps[-2:]], ["m", "w"])

    def test_reservations(self):
        active = {1: {"engine": "a", "thread": 4, "code": ("plop:web",)}}
        slots = queue_policy.Capacity.capture(active, {1}, 1)
        self.assertFalse(slots.full)
        self.assertEqual(slots.busy, {})
        wait = queue_policy.Reservations({}, 900)
        self.assertTrue(wait.conflict(slots, 4, None))
        self.assertTrue(wait.conflict(slots, 5, ("plop:web:list",)))
        wait.reserve(2, 8, ("plop:server",), 10)
        self.assertTrue(wait.conflict(slots, 8, None))
        self.assertIsNone(wait.conflict(slots, 9, ("plop:server",)))
        wait.reserve(2, 8, ("plop:server",), 910)
        self.assertTrue(wait.conflict(slots, 9, ("plop:server",)))


if __name__ == "__main__":
    unittest.main()
