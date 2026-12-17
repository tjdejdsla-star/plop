"""상세 대화의 시간 순서와 참조 자료. 표시할 문자열은 dispatch·talkreply·roundlog에서 정한다."""
from collections import defaultdict
from bisect import bisect_left
import json

import app_receipts
from thread_read import detail_for, grouped, select_ids


def extra_fields(raw):
    try:
        value = json.loads(raw) if raw else None
        return value if isinstance(value, dict) else {}
    except (TypeError, ValueError):
        return {}


def job_refs(extra):
    ids = {}
    for key in ("moved", "trace"):
        group = extra.get(key)
        if not isinstance(group, dict):
            continue
        for job in group.get("jobs") or ():
            try:
                ids[int(job["id"] if isinstance(job, dict) else job)] = None
            except (KeyError, TypeError, ValueError):
                continue
    return list(ids)


def destination(extra):
    rel = extra.get("relocated")
    if isinstance(rel, dict) and rel.get("thread"):
        try:
            return int(rel["thread"])
        except (TypeError, ValueError):
            pass
    return None


class Timeline:
    """말풍선·작업의 실제 순서와 옮겨진 작업을 분리해, 먼저 나온 카드만 보인다."""
    def __init__(self, store, tid):
        with store.lock:
            page = detail_for(store, tid)
            self.receipts = page.receipts if page else app_receipts.records(store)
            self.rows = store.q("""
                SELECT i.kind, i.ref, t.id, t.role, t.text, t.at, t.engine, t.done, t.failed, t.extra
                FROM thread_items i LEFT JOIN talk t ON i.kind='talk' AND t.id=i.ref
                WHERE i.thread=? ORDER BY i.at,i.ref
            """, (int(tid),))
            self.extra = {r["id"]: extra_fields(r["extra"]) for r in self.rows
                          if r["id"] is not None and r["role"] != "me" and r["extra"]}
            self.moved = {i: job_refs(ex) for i, ex in self.extra.items()}
            self.relocated = {}
            for i, extra in self.extra.items():
                target = destination(extra)
                if target is not None:
                    job = extra["relocated"].get("job")
                    try:
                        job = int(job) if job is not None else None
                    except (TypeError, ValueError):
                        continue
                    self.relocated[i] = (job, target)
            moved = {k for ids in self.moved.values() for k in ids}
            moved.update(job for job, _ in self.relocated.values() if job is not None)
            ids = moved | {r["ref"] for r in self.rows if r["kind"] == "job"}
            self.jobs = {i: store.decode_job(j) for i, j in page.by_id.items()} if page else {}
            for row in select_ids(store, "SELECT * FROM jobs WHERE id IN ({ids})", ids - self.jobs.keys()):
                self.jobs[row["id"]] = store.decode_job(row)
            self.runs = grouped(select_ids(store, """
                SELECT job_id,kind,engine,model,started,ok FROM runs
                WHERE job_id IN ({ids}) ORDER BY job_id,started,id
            """, ids), "job_id")
            self.where = dict(select_ids(store, """
                SELECT ref,thread FROM thread_items WHERE kind='job' AND ref IN ({ids})
            """, moved))
            targets = set(self.where.values()) | {target for _, target in self.relocated.values()}
            self.threads = {r["id"]: dict(r) for r in select_ids(
                store, "SELECT id,project,title FROM threads WHERE state!='hidden' AND id IN ({ids})", targets)}


def history_for(store, tid, jobs, rounds_key):
    page = detail_for(store, tid)
    if page is None:
        return History(store, jobs, rounds_key)
    key = (int(tid), rounds_key)
    if key not in page.history:
        page.history[key] = History(store, page.jobs[int(tid)], rounds_key)
    return page.history[key]


class History:
    """여러 차례의 완료 시점과 실제 실행 기록. 저장된 보고서는 수정하지 않는다."""
    def __init__(self, store, jobs, rounds_key):
        ids = [j["id"] for j in jobs]
        self.starts = defaultdict(list)
        self.work = defaultdict(list)
        with store.lock:
            try:
                self.records = store.get(rounds_key) or {}
            except (TypeError, ValueError):
                self.records = {}
            self.done = grouped(select_ids(store, """
                SELECT job_id,id,at,summary,path FROM done WHERE job_id IN ({ids})
                ORDER BY job_id,at,id
            """, ids), "job_id")
            for r in select_ids(store, """
                SELECT job_id,started,engine,model,kind FROM runs
                WHERE job_id IN ({ids}) AND kind!='gate' AND started IS NOT NULL
                ORDER BY job_id,started,id DESC
            """, ids):
                self.starts[r["job_id"]].append(r["started"])
                if r["kind"] in ("work", "followup", "review", "mission"):
                    self.work[r["job_id"]].append(r)

    def took(self, jid, start, end):
        times = self.starts[jid]
        i = bisect_left(times, float(start) - 1)
        first = times[i] if i < len(times) and times[i] <= float(end) else None
        return max(0, int(float(end) - float(first or start)))

    def model(self, jid, start, end):
        return next((r for r in reversed(self.work[jid]) if start - 1 <= r["started"] <= end), None)
