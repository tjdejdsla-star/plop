"""시험 기록을 줄여도 실패 근거와 판정은 보존되는지 확인한다."""
import os
import subprocess
import sys
from unittest.mock import patch

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from tools import check_changed as runner


def report(out, code=0):
    return runner.log_report("696", [("example_test.py", code, out, 0.1)])


passed = "".join("  통과  항목 %d\n" % i for i in range(800))
good = passed + "모두 통과: 800\n"
with patch.object(runner, "archive", return_value="/local/record.log") as save:
    short, rc = report("  통과  확인\n모두 통과: 1\n")
    assert not rc and "  통과  확인" in short and not save.called
    brief, rc = report(good)
    assert not rc and "항목 799" not in brief and "모두 통과: 800" in brief
    assert "/local/record.log" in brief and good.encode() in save.call_args.args[1]
    for unknown in (passed, "알 수 없는 상태\n" + good, "새로운 기록\n" * 900):
        assert unknown in report(unknown)[0]
    for contradictory in (passed + "모두 통과: 799\n", "  실패  가림\n" + good,
                          "기준높이=48 관측높이=12\n" + good, "ERROR: 중단\n" + good):
        same, rc = report(contradictory)
        assert rc == 1 and contradictory in same
    failure = "시작 원인\n" + passed + "중간 원인\n" + passed + "끝 근거\n"
    mixed, rc = runner.log_report("696", [("a", 0, good, 1), ("b", 7, failure, 2)])
    assert rc == 1 and failure in mixed and "종료 7" in mixed and good not in mixed
    assert good in report(good, 1)[0]
    save.side_effect = OSError("저장 불가")
    assert good in report(good)[0]

with patch.object(runner.subprocess, "run", side_effect=subprocess.TimeoutExpired(
        ["test"], 1, output="중단 직전 증거".encode())):
    _, rc, out, _ = runner.run("가상시험")
    assert rc == 124 and "중단 직전 증거" in out

print("기록 축약·실패 근거·집계 모순·저장 실패·시간 초과 확인 완료")
