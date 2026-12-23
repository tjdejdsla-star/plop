"""사용 내역, 한도 추정, 예약 연결, 완료 검색의 경계값을 가상 자료로 확인한다."""
import os
import json
import sys
import tempfile
import unittest
from datetime import datetime
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

root = Path(tempfile.mkdtemp(prefix="plop-activity-"))
os.environ.update(PLOP_DATA=str(root), PLOP_CONFIG=str(root / "config.json"),
                  PLOP_WORK_DIR=str(root), PLOP_PROBE="0")
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import estimate
import find
import history_search
import schedule
import usage
import when
from store import Store


class ActivityReads(unittest.TestCase):
    def setUp(self):
        self.store = Store(str(root / (self._testMethodName + ".db")))
        self.addCleanup(self.store.db.close)

    def test_usage_midnight_and_future(self):
        today = datetime.now().replace(hour=0, minute=0, second=0, microsecond=0).timestamp()
        start = today - 2 * 86400
        for at in (start - 0.001, start, today - 86400 - 0.001, today, today + 86400):
            self.store.x("INSERT INTO runs(started, cost) VALUES(?,?)", (at, 0.125))
        detail = usage.detail(self.store, 3)
        self.assertEqual([d["runs"] for d in detail["days"]], [2, 0, 1])
        self.assertEqual([d["cost_usd_equiv"] for d in detail["days"]], [0.25, 0.0, 0.125])
        self.assertEqual(detail["totals"]["runs"], 4)
        self.assertEqual(detail["by_engine"][0]["runs"], 4)

    def test_window_endpoints_and_resets(self):
        logs = [dict(at=t, pct=p, reset=r) for t, p, r in
                [(100, 10, 600), (120, 9, 600), (130, 20, 900), (140, 20, 600),
                 (140, 21, 600), (170, 22, 720), (171, 24, 721)]]
        runs = [dict(started=s, finished=f, cost=c) for s, f, c in
                [(40, 99, 3), (40, 100, .25), (39, 110, 1), (60, 120, .25),
                 (80, 140, .5), (140, 170, 1)]]
        expected = []
        for i, a in enumerate(logs):
            for b in logs[i+1:]:
                if b["at"] - a["at"] > 70 or abs(b["reset"] - a["reset"]) > 120 or b["pct"] < a["pct"]:
                    continue
                cost = sum(r["cost"] for r in runs if a["at"] <= r["finished"] <= b["at"]
                           and r["started"] >= a["at"] - 60)
                if cost >= estimate.MIN_COST:
                    expected.append((b["pct"] - a["pct"] + 1) / cost)
        self.assertEqual(list(estimate._window_ratios(logs, runs, 70)), expected)

    def test_fractional_threshold_uses_interpreters_sum(self):
        costs = [0.3 / 13] * 13
        logs = [dict(at=i, pct=i, reset=50) for i in (0, 13)]
        runs = [dict(started=0, finished=i, cost=c) for i,c in enumerate(costs)]
        total = sum(costs)
        expected = [14 / total] if total >= estimate.MIN_COST else []
        self.assertEqual(list(estimate._window_ratios(logs, runs, 13)), expected)

    def test_schedule_legacy_priority_and_refresh(self):
        sch = schedule.Scheduler(self.store, SimpleNamespace(capture=None))
        for idx, state, thread in [(1, "on", None), (2, "paused", 80), (3, "done", 81)]:
            self.store.x("INSERT INTO sched(id, status, thread, say) VALUES(?,?,?,?)",
                         (idx, state, thread, "예시"))
        self.store.set("sched_more:1", {"thread": True, "thread_id": 80})
        self.store.set("sched_more:2", {"thread": 82})
        self.assertEqual({k: v["id"] for k, v in sch.by_thread().items()}, {80: 2, 82: 2})
        self.store.set("sched_more:1", {"thread": 83})
        sch._tcache = None
        self.assertEqual(sch.by_thread()[83]["id"], 1)

    def test_recurring_week_across_year(self):
        rule = dict(type="weekly", days=[4, 0], every=3, anchor="2027-01-01", at="08:00")
        self.assertEqual(when.next_after(rule, datetime(2026,12,25)), datetime(2026,12,28,8))
        self.assertEqual(when.next_after(rule, datetime(2027,1,1,8)), datetime(2027,1,18,8))
        del rule["anchor"]
        self.assertEqual(when.next_after(rule, datetime(2027,1,1,8)), datetime(2027,1,4,8))

    def test_search_cap_raw_and_ties(self):
        rows = [(n, "기록", "done", "예시", None, n // 3 + 1000) for n in range(1, 605)]
        self.store.db.executemany("INSERT INTO jobs(id,title,status,raw,kind,finished) VALUES(?,?,?,?,?,?)", rows)
        self.store.x("UPDATE jobs SET raw='MATCH' WHERE id IN (1,601,603,604)")
        self.store.x("UPDATE jobs SET kind='review' WHERE id=601")
        result = find.plop("match", self.store)
        self.assertEqual([r["id"] for r in result["items"]], [603, 604])
        self.assertEqual(find.plop("", self.store, limit=1)["total"], 600)

    def test_memo_legacy_schema_and_text(self):
        notes = json.dumps(["AZ", {"t": "ÄZ   예시", "at": 12}, {"t": "기타"}])
        self.store.x("INSERT INTO jobs(id, title, notes) VALUES(1, '기록', ?)", (notes,))
        self.store.x("INSERT INTO jobs(id, notes) VALUES(2, '깨진 기록')")
        self.assertEqual(history_search.find_notes(self.store, "äz")["items"][0]["text"], "ÄZ 예시")
        self.store.x("CREATE TABLE memos(id INTEGER PRIMARY KEY, summary TEXT, at REAL)")
        self.store.x("INSERT INTO memos VALUES(2, 'ÄZ', 12)")
        result = history_search.find_notes(self.store, "äz")
        self.assertEqual([item["kind"] for item in result["items"]], ["job", "memo"])
        self.assertEqual(result["items"][1]["at"], 12)

    def test_notes_without_the_word_are_not_parsed(self):
        rows = [(1, ['a"b 를 고침', "줄\n바꿈"]), (2, [{"t": "Report 정리", "at": 5}]), (3, ["다른 말"])]
        for idx, notes in rows:
            self.store.x("INSERT INTO jobs(id, title, notes) VALUES(?, '기록', ?)", (idx, json.dumps(notes, ensure_ascii=False)))
        with patch.object(history_search.json, "loads", wraps=json.loads) as loads:
            found = list(history_search._job_notes(self.store, ["report"]))
            self.assertEqual([hit[3] for hit in found], [2])
            self.assertEqual(loads.call_count, 1)
        self.assertEqual([hit[3] for hit in history_search._job_notes(self.store, ['a"b'])], [1])
        self.assertEqual(len(list(history_search._job_notes(self.store, []))), 4)

    def test_saved_costs_preserve_distinct_jobs(self):
        for idx in range(1, 4):
            self.store.x("INSERT INTO jobs(id, need, size, kind) VALUES(?, '정리', 'light', 'work')", (idx,))
            self.store.x("INSERT INTO runs(job_id, engine, kind, ok, started) VALUES(?, 'local', 'work', 1, 10)", (idx,))
        with patch.object(usage, "_SAVED_CACHE", {"at":0, "out":None}), \
             patch.object(estimate, "calib", return_value={"k":2}), \
             patch.object(estimate, "one", return_value={"engine":"claude", "cost":[1,2,3]}) as one:
            saved = usage.saved_limit(self.store, 9, 5)
        self.assertEqual(saved["jobs"], 3)
        self.assertEqual(saved["today"], 12)
        self.assertEqual(saved["week"], 12)
        self.assertEqual(one.call_count, 1)


if __name__ == "__main__":
    unittest.main()
