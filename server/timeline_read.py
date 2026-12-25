"""상세 대화의 시간 순서와 참조 자료. 표시할 문자열은 dispatch·talkreply·roundlog에서 정한다."""
import oops
from contextlib import suppress
from collections import defaultdict
from bisect import bisect_left
import json

import app_receipts
from thread_read import detail_for, grouped, select_ids

NEAR = 3   # 말과 그 말로 생긴 일은 이만큼 안에서 앞서거니 뒤서거니 적힌다


@oops.give(dict, TypeError, ValueError)
def extra_fields(raw):
    value = json.loads(raw) if raw else None
    return value if isinstance(value, dict) else {}


def job_refs(extra, keys=("moved", "trace")):
    ids = {}
    for key in keys:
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
        with suppress(TypeError, ValueError):
            return int(rel["thread"])
    return None


def _bare(text):
    return "".join(str(text or "").split("\n\n[")[0].split())


class Timeline:
    """말풍선·작업의 실제 순서와 옮겨진 작업을 분리해, 먼저 나온 카드만 보인다."""
    def __init__(self, store, tid):
        with store.lock:
            page = detail_for(store, tid)
            self.receipts = page.receipts if page else app_receipts.records(store)
            self.rows = store.q("""
                SELECT i.kind, i.ref, i.at AS put, t.id, t.role, t.text, t.at, t.engine, t.done, t.failed, t.extra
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
        self._in_order()

    def _in_order(self):
        """말하고 맡긴 때의 순서로 세운다. 줄에는 일이 맡기자마자, 말은 답이 끝난 뒤에 붙어서
        붙은 때로 세우면 일이 그 일을 맡긴 말보다 먼저 온다.
        그 말로 생긴 일은 그 답 바로 뒤에 둔다: 답이 그 일을 가리키거나(trace·moved·then), 가리킴이 없으면 거의 같은 때의 말."""
        talks = {r["id"]: r for r in self.rows if r["id"] is not None}
        asked = {}   # 답 → 그 답을 받은 내 말
        for i, r in talks.items():
            me = talks.get(self.extra.get(i, {}).get("reply_to") or i - 1) if r["role"] != "me" else None
            if me is not None and me["role"] == "me":
                asked[i] = me
        answer = {me["id"]: i for i, me in asked.items()}
        born = {}    # 일 → 그 일을 맡긴 말의 답
        for i in sorted(asked):
            said = _bare(asked[i]["text"])
            for jid in job_refs(self.extra.get(i, {}), ("trace", "moved", "then")):
                job = self.jobs.get(jid)
                if job and jid not in born and (float(talks[i]["at"] or 0) - float(job["created"] or 0) <= NEAR
                                                or said and said == _bare(job.get("raw"))):   # 뒤에 이어 시킨 말은 그 일을 만든 말이 아니다
                    born[jid] = i
        mine = sorted((float(r["at"]), i) for i, r in talks.items() if r["role"] == "me" and r["at"])
        for r in self.rows:
            job = self.jobs.get(r["ref"]) if r["kind"] == "job" else None
            if job and job["created"] and r["ref"] not in born:
                k = bisect_left(mine, (float(job["created"]), 0))
                if k < len(mine) and mine[k][0] - float(job["created"]) <= NEAR:
                    born[r["ref"]] = answer.get(mine[k][1], mine[k][1])
        self.asked = asked
        # 맡긴 말이 이 대화에 보이는 일: 카드에 그 말을 또 적지 않는다
        self.said = {jid for jid, i in born.items() if i in asked or talks[i]["role"] == "me"}

        def place(r):
            if r["kind"] == "job":
                if r["ref"] in born:
                    i = born[r["ref"]]
                    return float(talks[i]["at"] or 0), i, 1, r["ref"]
                job = self.jobs.get(r["ref"])
                return float(job and job["created"] or r["put"] or 0), float("inf"), 1, r["ref"]
            return float(r["at"] or r["put"] or 0), r["ref"], 0, r["ref"]
        self.rows = sorted(self.rows, key=place)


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
