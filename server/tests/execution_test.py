"""승인 후 실패·복구를 가상 저장소에서 검사한다. 외부 실행과 실제 권한은 사용하지 않는다."""
import os
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
os.environ.setdefault("PLOP_DATA", tempfile.mkdtemp(prefix="execution-755-"))
import execution as E
import shipgate
import store


class Execution(unittest.TestCase):
    def setUp(self):
        self.db = store.Store(str(Path(tempfile.mkdtemp(prefix="execution-case-"))/"test.db"))
        self.n = self.db.add_job(None, "예시 작업", "예시 작업", "작업실", [], status="failed")
        self.db.update_job(self.n, finished=time.time())
        self.w = SimpleNamespace(store=self.db, wake=threading.Event())

    def job(self):
        return self.db.job(self.n)

    def failure(self, acted=False, **kw):
        E.record_failure(self.db, self.job(), dict(fail="down", acted=acted, **kw))

    def test_four_states(self):
        self.assertEqual(E.classify("오류")[0], "failed")
        self.assertEqual(E.classify("network timeout")[0], "waiting")
        self.assertEqual(E.classify("invalid_grant")[0], "action")
        self.failure()
        self.assertEqual(E.public(self.db, self.job())["state"], "retrying")
        self.assertIn("접근 권한",E.classify("permission denied")[1])
        self.assertIn("직접 승인",E.classify("MCP cancelled: approval unavailable")[1])

    def test_no_replay_after_tool_or_unknown_event(self):
        for acted in (True, None):
            self.failure(acted)
            self.assertFalse(E.retry(self.w, self.n))
            self.assertFalse(E.current(self.db, self.job())["can_retry"])
        E.record_failure(self.db, self.job(), dict(fail="down", acted=False), resumed=True)
        self.assertFalse(E.current(self.db, self.job())["can_retry"])

    def test_bounded_retry_and_duplicate(self):
        for attempt in range(2):
            self.failure()
            self.assertTrue(E.retry(self.w, self.n, automatic=True))
            self.assertFalse(E.retry(self.w, self.n, automatic=True))
            self.db.update_job(self.n, status="failed", finished=time.time())
        self.failure()
        rec=E.current(self.db, self.job())
        self.assertEqual(rec["state"], "waiting")
        self.assertIsNone(rec["retry_at"])
        self.assertTrue(E.retry(self.w, self.n))

    def test_approval_is_kept_without_extending_permission(self):
        grant={"at":time.time()-120,"what":"예시 결과", "aid":8}
        self.db.set(shipgate.SHIP_DONE % self.n, dict(outcome="blocked",finished=self.job()["finished"],grant=grant))
        self.failure()
        self.assertTrue(E.public(self.db,self.job())["approved"])
        self.assertTrue(E.retry(self.w,self.n,automatic=True))
        self.assertEqual(self.db.get(shipgate.SHIP_OK % self.n),grant)
        self.assertTrue(self.job()["followup"].startswith("[올리기 허락]"))

    def test_expired_grant_is_not_renewed(self):
        self.db.set(shipgate.SHIP_DONE % self.n, dict(outcome="blocked",finished=self.job()["finished"],grant={"at":1}))
        self.failure()
        self.assertFalse(E.retry(self.w,self.n,automatic=True))
        self.assertIsNone(self.db.get(shipgate.SHIP_OK % self.n))
        self.assertEqual(E.current(self.db,self.job())["state"],"action")

    def test_cancel_new_round_and_stale_retry(self):
        self.failure()
        self.db.update_job(self.n,status="canceled")
        self.assertFalse(E.retry(self.w,self.n,automatic=True))
        self.db.update_job(self.n,status="done",finished=time.time()+5)
        self.assertEqual(E.current(self.db,self.job()),{})

    def test_no_duplicate_ship_and_keep_manual_service_action(self):
        from engines.codex import DESKTOP_ACTION
        self.db.update_job(self.n,status="done")
        E.record_blocked(self.db,self.job(),"승인 창을 열 수 없어요",approved=True)
        buttons=[dict(id="ship",do="follow"),dict(id="redo",do="redo"),dict(id="next",do="follow",text="재전송"),
                 dict(id="desktop",do="follow",text=DESKTOP_ACTION),dict(id="write",do="write")]
        self.assertEqual([b["id"] for b in E.actions(self.db,self.job(),buttons)],["desktop","write"])

    def test_tick_rechecks_state_and_does_not_reapprove(self):
        self.failure()
        rec=E.current(self.db,self.job());rec["retry_at"]=1
        self.db.set(E.KEY % self.n,rec)
        with patch.object(self.db,"decide",side_effect=AssertionError("권한 승인 금지")):
            E.tick(self.w);E.tick(self.w)
        self.assertEqual(self.job()["status"],"queued")
        self.assertEqual(E.current(self.db,self.job())["attempts"],1)

    def test_all_job_types_share_the_same_rules(self):
        for kind in (None,"quick","review","mission","project"):
            self.db.update_job(self.n,kind=kind)
            self.failure(True)
            target={"report":{"head":"예시"},"next":[dict(id="retry",do="retry")]}
            E.decorate(self.db,self.job(),target)
            self.assertEqual(target["report"]["execution"]["label"],"연결을 기다리고 있어요")
            self.assertEqual(target["next"],[])

    def test_plain_failure_keeps_normal_retry(self):
        # 승인도 연결 끊김도 아닌 그냥 실패는 보통 '다시 하기'를 막지 않는다(12-17 점검 높음 5)
        E.record_failure(self.db, self.job(), dict(fail="other", acted=True, text="작업이 끝까지 가지 못했어요."))
        rec = E.current(self.db, self.job())
        self.assertEqual(rec["state"], "failed")
        self.assertFalse(E.guarded(rec))
        items = [dict(id="retry", do="retry")]
        self.assertEqual(E.actions(self.db, self.job(), items), items)
        E.record_failure(self.db, self.job(), dict(fail="down", acted=True))
        self.assertTrue(E.guarded(E.current(self.db, self.job())))

    def test_plain_failure_says_why_and_can_go_on(self):
        # 그냥 멈춘 일: AI 가 쓴 긴 글의 낱말(로그인)로 넘겨짚지 않고, 일에 적힌 까닭과 할 수 있는 일을 보인다
        why = "Claude가 1시간 30분 안에 끝내지 못해 멈췄어요."
        self.db.update_job(self.n, error=why, plan=[{"t": "화면 고치기", "s": "d"}, {"t": "시험하기", "s": "c"}])
        E.record_failure(self.db, self.job(), dict(fail="timeout", acted=True, text="로그인 화면을 고치고 있어요. " * 20))
        p = E.public(self.db, self.job())
        self.assertEqual((p["state"], p["reason"], p["can_retry"]), ("failed", why, True))
        self.assertEqual(p["completed"], why + " 「화면 고치기」 단계까지는 했어요.")
        self.assertIn("이어서", p["next_step"])
        self.failure(True)   # 도구를 쓰다 연결이 끊긴 것은 겹쳐 보낼 수 있어 그대로 막는다
        self.assertFalse(E.public(self.db, self.job())["can_retry"])

    def test_legacy_failed_approved_round(self):
        self.db.set(shipgate.SHIP_DONE % self.n,dict(finished=self.job()["finished"],outcome="blocked"))
        self.assertEqual(shipgate.last_outcome(self.db,self.n),"blocked")
        self.assertTrue(E.current(self.db,self.job())["approved"])

    def test_model_switch_cannot_replay_blocked_execution(self):
        from worker import Worker
        for status in ("failed", "done"):
            self.db.update_job(self.n,status=status)
            E.record_blocked(self.db,self.job(),"실행 결과 불명",approved=True)
            ok, code, _ = Worker.configure_job(self.w,self.n,rerun=True)
            self.assertFalse(ok)
            self.assertEqual(code,409)
            self.assertEqual(self.job()["status"],status)

    def test_old_result_without_report_keeps_execution_message(self):
        E.record_blocked(self.db,self.job(),"승인 창을 열 수 없어요",approved=True)
        target={"summary":"앞선 결과", "next":[]}
        E.decorate(self.db,self.job(),target)
        self.assertEqual(target["report"]["head"],"앞선 결과")
        self.assertEqual(target["report"]["execution"]["state"],"action")


if __name__ == "__main__":
    unittest.main()
