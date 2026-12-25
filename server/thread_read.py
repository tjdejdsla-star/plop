"""대화 목록 한 번에 필요한 읽기 전용 자료. 순서와 표시 정책은 dispatch, flow에 둔다.

목록, 프로젝트, 보관함, 받은 일 → reading → thread_public / phase → _need.
기존 확장 함수의 인자를 유지하기 위해 페이지를 현재 호출 안에서만 공유한다.
저장소가 다르거나 대상 밖이면 재사용하지 않는다. 쓰기 작업에는 쓰지 않는다.
"""
from contextlib import suppress
from collections import defaultdict
from contextlib import contextmanager
from contextvars import ContextVar
import json

import app_receipts


def select_ids(store, sql, ids):
    """내부 SQL의 {ids} 하나만 채운다. 순서가 필요한 호출자는 키별로 묶거나 따로 정렬한다."""
    keys = list(dict.fromkeys(ids))
    for start in range(0, len(keys), 800):
        part = keys[start:start + 800]
        yield from store.q(sql.format(ids=",".join("?" * len(part))), tuple(part))


def grouped(rows, key):
    out = defaultdict(list)
    for row in rows:
        out[row[key]].append(row)
    return out


def pending(store, ids):
    return grouped(select_ids(store, """
        SELECT * FROM asks WHERE status='pending' AND job_id IN ({ids}) ORDER BY id
    """, ids), "job_id")


def open_tasks(store, ids):
    return grouped(select_ids(store, """
        SELECT * FROM mine WHERE status='open' AND job_id IN ({ids}) ORDER BY id DESC
    """, ids), "job_id")


def ordered(index, ids, reverse=False):
    return sorted((r for key in set(ids) for r in index.get(key, ())),
                  key=lambda r: r["id"], reverse=reverse)


def drafts(store, ids):
    rows = select_ids(store, "SELECT k,v FROM kv WHERE k IN ({ids})",
                      ("drafts:%d" % i for i in ids))
    out = {}
    for row in rows:
        try:
            value = json.loads(row["v"])
        except (TypeError, ValueError):
            continue
        if isinstance(value, dict):
            out[int(row["k"].split(":")[1])] = value
    return out


SOFAR_KEY = "flow_sofar:%d"

# 긴 글과 첨부 원문은 상세 요청에서 읽는다. 진행 중인 프로젝트 계획만 job_public이 필요하다.
JOBS = """
    SELECT i.thread, i.ref, j.id, j.status, j.kind, j.title, j.summary, j.path,
           j.created, j.started, j.finished, j.error, j.pick, j.engine, j.model,
           j.effort, j.session_id, j.report, j.hold, j.finish,
           CASE WHEN j.status IN ('running','planning') THEN j.notes END AS notes,
           CASE WHEN j.status IN ('running','planning','queued') THEN j.plan END AS plan
    FROM thread_items i LEFT JOIN jobs j ON j.id=i.ref
    WHERE i.kind='job' AND i.thread IN ({ids}) ORDER BY i.thread, i.ref
"""

# 같은 시각이면 기존 단건 조회처럼 먼저 들어온 항목. 모든 대화 본문을 가져오지 않는다.
LAST = """
    SELECT t.id AS thread, i.kind, i.ref, a.text
    FROM threads t JOIN thread_items i ON i.rowid=(
        SELECT rowid FROM thread_items WHERE thread=t.id ORDER BY at DESC, rowid LIMIT 1)
    LEFT JOIN talk a ON i.kind!='job' AND a.id=i.ref
    WHERE t.id IN ({ids})
"""


DETAIL_JOBS = """
    SELECT i.thread,i.ref,j.* FROM thread_items i LEFT JOIN jobs j ON j.id=i.ref
    WHERE i.kind='job' AND i.thread IN ({ids}) ORDER BY i.thread, i.ref
"""


class Page:
    def __init__(self, store, ids, preview, generation, detail):
        self.detail = detail
        self.history = {}
        self._existing = {}
        self.store = store
        self.ids = ids
        self.preview = preview
        self.jobs = {tid: [] for tid in ids}
        self.owner = {}
        self.by_id = {}
        self.refs = defaultdict(list)
        self.children = defaultdict(list)
        self.runs = {}
        self.generation = generation
        self.shots = None
        # 자료를 읽는 동안만 같은 저장소의 쓰기와 분리한다. 표시·파일 접근·확장 호출은 잠금 밖이다.
        with store.lock:
            self._read_jobs()
            self._read_status()
            if preview:
                self._read_preview()

    def _read_jobs(self):
        for row in select_ids(self.store, DETAIL_JOBS if self.detail else JOBS, self.ids):
            tid = row["thread"]
            self.refs[tid].append(row["ref"])
            if row["id"] is None:
                continue
            job = dict(row)
            del job["thread"], job["ref"]
            self.jobs[tid].append(job)
            self.owner[job["id"]] = tid
            self.by_id[job["id"]] = job
        for row in select_ids(self.store, "SELECT id,parent FROM jobs WHERE parent IN ({ids}) ORDER BY id", self.owner):
            self.children[row["parent"]].append(row["id"])
        projects = [k for k, j in self.by_id.items()
                    if j["kind"] == "project" and j["status"] in ("running", "planning", "queued")]
        if not self.detail:
            for row in select_ids(self.store, "SELECT * FROM jobs WHERE id IN ({ids})", projects):
                self.by_id[row["id"]].update(dict(row))
        self.missions = grouped(select_ids(self.store, """
            SELECT * FROM jobs WHERE parent IN ({ids}) ORDER BY id
        """, projects), "parent")

    def _read_status(self):
        self.receipts = app_receipts.records(self.store)
        keys = (pattern % jid for jid in self.by_id for pattern in ("execution:%d", "ship_done:%d", "fixrelease:%d"))
        self.execution_meta = {}
        for row in select_ids(self.store, "SELECT k,v FROM kv WHERE k IN ({ids})", keys):
            with suppress(TypeError, ValueError):
                self.execution_meta[row["k"]] = json.loads(row["v"])
        family = list(self.owner) + [k for kids in self.children.values() for k in kids]
        self.asks = pending(self.store, family)
        self.blocking = {key for key, asks in self.asks.items() if any(a["blocking"] for a in asks)}
        self.tasks = open_tasks(self.store, (k for refs in self.refs.values() for k in refs))
        self.drafts = drafts(self.store, self.owner)
        self.fresh = {r[0] for r in select_ids(self.store, """
            SELECT DISTINCT job_id FROM done WHERE fresh=1 AND job_id IN ({ids})
        """, self.owner)}
        running = [k for k, j in self.by_id.items() if j["status"] == "running"]
        for run in select_ids(self.store, """
            SELECT job_id,engine,model FROM runs WHERE ok IS NULL AND job_id IN ({ids})
            ORDER BY started DESC, id
        """, running):
            self.runs.setdefault(run["job_id"], run)

    def _read_preview(self):
        self.last = {r["thread"]: r for r in select_ids(self.store, LAST, self.ids)}
        keys = (SOFAR_KEY % tid for tid in self.ids if len(self.jobs[tid]) > 1)
        self.sofar = dict(select_ids(self.store, "SELECT k,v FROM kv WHERE k IN ({ids})", keys))

    def has_metadata(self, jid, patterns):
        """상세 카드 꾸미기 전용. 저장된 값이나 허락 여부는 보관하지 않는다."""
        if not self.detail or jid not in self.by_id:
            return True
        if patterns not in self._existing:
            keys = (key % i for i in self.by_id for key in patterns)
            rows = select_ids(self.store, "SELECT k FROM kv WHERE k IN ({ids})", keys)
            self._existing[patterns] = {row[0] for row in rows}
        return any(key % jid in self._existing[patterns] for key in patterns)

    def family(self, jobs):
        ids = [j["id"] for j in jobs]
        return ids + sorted(k for i in ids for k in self.children.get(i, ()))

    def latest(self, tid):
        # 옛 state는 NULL일 때만 거둔 일로 친다. phase는 빈 문자열도 거른다.
        choices = (j for j in self.jobs[tid] if not (
            j["status"] == "canceled" and j["summary"] is None and j["path"] is None))
        return max(choices, default=None, key=lambda j: (
            j["status"] == "running", j["status"] in ("planning", "queued"), j["id"]))

    def waiting(self, tid):
        return any(j["status"] not in ("done", "canceled") and j["id"] in self.asks
                   for j in self.jobs[tid])


_current = ContextVar("plop_thread_read", default=None)


def detail_for(store, tid):
    page = current(store)
    return page if page and page.detail and int(tid) in page.ids else None


def current(store):
    value = _current.get()
    return value if value is not None and value.store is store else None


@contextmanager
def reading(store, ids, generation, preview=True, detail=False):
    ids = set(map(int, ids))
    page = current(store)
    if not ids or (page and ids <= page.ids and (not preview or page.preview) and (not detail or page.detail)):
        yield page
        return
    page = Page(store, ids, preview, generation, detail)
    token = _current.set(page)
    try:
        yield page
    finally:
        _current.reset(token)
