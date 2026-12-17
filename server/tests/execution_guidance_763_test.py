"""실패 안내는 기록된 완료 단계와 실제 가능한 다음 행동만 보여 준다."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import execution


class FailureGuidance(unittest.TestCase):
    def test_completed_only_from_current_turn(self):
        job = {"plan": [{"t": "이전 결과", "s": "d"},
                        {"t": "자료 찾기", "s": "d", "followup": 1},
                        {"t": "실행하기", "s": "c", "followup": 1}]}
        completed, action = execution._guidance(job, {"state": "failed"})
        self.assertEqual(completed, "‘자료 찾기’ 단계를 마쳤어요.")
        self.assertEqual(action, "앞선 처리 결과를 확인해야 해요.")

    def test_no_invented_completion_or_unsafe_retry(self):
        job = {"plan": [{"t": "이전 결과", "s": "d"},
                        {"t": "실행하기", "s": "c", "followup": 1}]}
        completed, action = execution._guidance(job, {"state": "waiting", "can_retry": False})
        self.assertEqual(completed, "어디까지 끝났는지 확인하지 못했어요.")
        self.assertNotIn("다시 시도", action)

    def test_state_specific_next_step(self):
        self.assertIn("다시 시도", execution._guidance({}, {"state": "failed", "can_retry": True})[1])
        self.assertIn("계속 확인", execution._guidance({}, {"state": "retrying", "can_retry": True})[1])
        self.assertEqual(execution._guidance({}, {"state": "action", "reason": "로그인이 필요해요."})[1], "로그인이 필요해요.")


if __name__ == "__main__":
    unittest.main()
