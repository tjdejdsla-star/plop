# -*- coding: utf-8 -*-
"""플롭 상태 저장소 (SQLite). 서버를 껐다 켜도 남는다."""
from __future__ import annotations
import oops  # c1-1210
import json, os, re, sqlite3, threading, time
import hooks
from datetime import datetime, timedelta
try:
    import voice as _voice   # voice-1203: plop 이 쓰는 글의 목소리(이름 plop, 해요체)를 한곳에서. 없으면 예전 글 그대로
except Exception:
    _voice = None

_POLITE_AGENTS = {"plop", "update", "servers"}   # voice-1203: plop 이 직접 쓰는 알림. 바깥 에이전트 글은 이름·자잘한 것만 고친다


def _voiced(s, polite=True):
    if _voice is None or not isinstance(s, str) or not s:
        return s
    try:
        return _voice.say(s, polite_on=polite)
    except Exception:
        return s

STEPS = ["받음", "정리", "작업", "검토", "끝"]
# a3-1210: 일(jobs.status) 상태 낱말은 이것뿐. 새 낱말이 필요하면 여기에 먼저 더하고 화면·앱도 함께 고친다.
JOB_STATUSES = ("planning", "queued", "running", "done", "failed", "canceled")
# 참고(검사는 안 함): 확인 카드 asks.status, 할 일 mine.status, 예약 sched.status
ASK_STATUSES = ("pending", "allowed", "denied", "expired", "answered")
MINE_STATUSES = ("open", "done", "dropped", "handed")


def check_status(status):
    if status not in JOB_STATUSES:
        raise ValueError("모르는 일 상태 낱말: %r (store.JOB_STATUSES 에 없음)" % (status,))
    return status
KEEP_MINE_DAYS = 3  # 끝낸 "내가 할 일"을 화면에 남겨 두는 날 수
KEEP_DONE_SEC = 8  # 끝난 일을 jobs 에 잠깐 남겨 화면이 마지막 단계를 보여 줄 시간

SCHEMA = """
CREATE TABLE IF NOT EXISTS entries(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, src TEXT, created REAL);
CREATE TABLE IF NOT EXISTS jobs(
  id INTEGER PRIMARY KEY AUTOINCREMENT, entry_id INTEGER, pos REAL, raw TEXT, title TEXT, cat TEXT,
  body TEXT, step INTEGER DEFAULT 0, status TEXT DEFAULT 'planning', plan TEXT DEFAULT '[]',
  summary TEXT, path TEXT, result_text TEXT, session_id TEXT, followup TEXT, error TEXT,
  notes TEXT DEFAULT '[]', created REAL, started REAL, finished REAL);
CREATE TABLE IF NOT EXISTS asks(
  id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, kind TEXT, title TEXT, what TEXT, frm TEXT,
  mac INTEGER DEFAULT 0, status TEXT DEFAULT 'pending', tool_name TEXT, tool_input TEXT, note TEXT,
  blocking INTEGER DEFAULT 1, created REAL, decided REAL, expires REAL);
CREATE TABLE IF NOT EXISTS runs(
  id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, kind TEXT, started REAL, finished REAL,
  input_tokens INTEGER DEFAULT 0, output_tokens INTEGER DEFAULT 0, cache_read INTEGER DEFAULT 0,
  cache_write INTEGER DEFAULT 0, cost REAL DEFAULT 0, duration_ms INTEGER DEFAULT 0,
  turns INTEGER DEFAULT 0, gemini INTEGER DEFAULT 0, ok INTEGER DEFAULT 0);
CREATE TABLE IF NOT EXISTS done(
  id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, title TEXT, cat TEXT, at REAL, path TEXT, summary TEXT);
CREATE TABLE IF NOT EXISTS kv(k TEXT PRIMARY KEY, v TEXT);
CREATE TABLE IF NOT EXISTS talk(id INTEGER PRIMARY KEY AUTOINCREMENT, role TEXT, text TEXT, at REAL, done INTEGER DEFAULT 1, failed INTEGER DEFAULT 0);
CREATE TABLE IF NOT EXISTS mine(id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT, frm TEXT, status TEXT DEFAULT 'open', created REAL, done_at REAL);
CREATE TABLE IF NOT EXISTS agents(id TEXT PRIMARY KEY, label TEXT, seen REAL, commands TEXT, typing REAL DEFAULT 0, created REAL);
CREATE TABLE IF NOT EXISTS msgs(
  id INTEGER PRIMARY KEY AUTOINCREMENT, agent TEXT, dir TEXT, kind TEXT DEFAULT 'info', text TEXT, options TEXT,
  reply_to INTEGER, status TEXT DEFAULT '', at REAL, expires REAL, read INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS msgs_agent ON msgs(agent, id);
CREATE TABLE IF NOT EXISTS marks(id INTEGER PRIMARY KEY AUTOINCREMENT, engine TEXT, kind TEXT, what TEXT, job_id INTEGER, at REAL);
CREATE TABLE IF NOT EXISTS limit_log(id INTEGER PRIMARY KEY AUTOINCREMENT, at REAL, kind TEXT, pct REAL, reset REAL);
CREATE INDEX IF NOT EXISTS limit_log_kind ON limit_log(kind, at);
CREATE TABLE IF NOT EXISTS feedback(id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, src TEXT, status TEXT DEFAULT 'new', note TEXT, created REAL, updated REAL);
CREATE TABLE IF NOT EXISTS today(agent TEXT, day TEXT, data TEXT, at REAL, PRIMARY KEY(agent, day));
"""

# 나중에 더해진 열. 옛 저장소를 열 때 없으면 붙인다.
CARD_ALWAYS = {"read_out", "write_shop", "write_work", "command", "web", "tools", "apps"}
ADDED = [("talk", "many", "TEXT"), ("jobs", "est", "TEXT"),  # 같이 묻기·어림: talk.many = 나란히 보일 답의 묶음 {id, n, of, label, picked?}, jobs.est = 시작 전 어림 (askmany.py, estimate.py)
         ("mine", "job_id", "INTEGER"), ("mine", "note", "TEXT"), ("mine", "due", "TEXT"), ("asks", "sig", "TEXT"), ("asks", "cat", "TEXT"), ("asks", "why", "TEXT"), ("jobs", "engine", "TEXT"), ("jobs", "model", "TEXT"), ("jobs", "size", "TEXT"), ("jobs", "want", "TEXT"),
         ("runs", "engine", "TEXT"), ("runs", "model", "TEXT"), ("talk", "engine", "TEXT"),
         ("jobs", "need", "TEXT"), ("jobs", "pick", "TEXT"), ("talk", "why", "TEXT"),  # v1.9: 부탁마다 AI 고르기
         ("jobs", "lvl", "TEXT"), ("jobs", "uses", "TEXT"), ("jobs", "rate", "INTEGER"),  # v1.10: 난이도, 꼭 필요한 것, 좋아요(1)·별로(-1)
         # v1.11: 큰 일을 미션으로 나누기. kind: project(미션을 거느린 일) · mission · review(다른 AI 의 검토). parent: 속한 프로젝트, after: 먼저 끝나야 하는 일 번호들
         ("jobs", "kind", "TEXT"), ("jobs", "parent", "INTEGER"), ("jobs", "after", "TEXT"), ("jobs", "council", "TEXT"),
         ("asks", "more", "TEXT"),  # v1.11.3: 카드의 쉬운 풀이 (AI 가 적은 까닭, 플롭이 읽은 것, 허용하면·거절하면, 원래 명령)
         ("talk", "att", "TEXT"),  # 대화 말풍선 첨부 요약 (내부 [첨부] 경로·지시문 분리)
         ("talk", "pics", "TEXT"),  # 내가 보낸 사진들 (JSON ["날짜/파일이름"]). 화면은 /att/날짜/파일이름 으로 본다
         # v1.12: 찾은 것·단추처럼 말풍선에 딸린 것(talk.extra, JSON), 대화로 바로 답하는 가벼운 일(jobs.kind=quick)이 답할 말풍선(jobs.talk_id)
         ("talk", "extra", "TEXT"), ("jobs", "talk_id", "INTEGER"),
         # plopfix-88: 주제(프로젝트 스레드처럼 관련 일을 한데 묶는 이름). 나누는 AI 가 정하고, 화면이 주제별로 묶어 보인다
         ("jobs", "topic", "TEXT"), ("done", "topic", "TEXT"),
         # 알림 카드(card.py): msgs.card = 글 대신 그릴 카드(JSON), msgs.quiet = 정해진 보고(소리·바깥 알림 없이 묶음)
         ("msgs", "card", "TEXT"), ("msgs", "quiet", "INTEGER"),
         # 1.15 끝난 일 보고(outgate.py): {head, changes[{before,after}], evidence[], missed, mine[], dropped[], said, gate}
         ("jobs", "report", "TEXT"),
         # plopfix-196: 끝났지만 아직 열어 보지 않은 일(1). 옛 기록은 비어 있어 확인한 것으로 친다
         ("done", "fresh", "INTEGER"),
         # 플롭-246 알림 등급(1~5)과 같은 알림을 바꿔 쓰는 이름(예: 서버 꺼짐 → 다시 켜짐)
         ("msgs", "level", "INTEGER"), ("msgs", "nid", "TEXT"),
         # plopfix-317: 일·미션별 사용자가 직접 정한 노력 정도(low·medium·high·xhigh·max)
         ("jobs", "effort", "TEXT"),
         # 12-03 분배표: 표시를 남길 때의 모델·단계·난이도·손맛 (어느 단계에서 한 결과였는지로 배운다)
         ("marks", "model", "TEXT"), ("marks", "step", "INTEGER"), ("marks", "lv", "INTEGER"), ("marks", "feel", "INTEGER"),
         # handoff-1203 넘김 파일: {n 차례 수, from, to, fail, file}
         ("jobs", "handoff", "TEXT")]

FIX_TOPIC = "플롭 고치기"


def msg_level(kind, waiting, quiet, level=None):
    """플롭-246 알림 등급(설계 플롭-242 1장): 1 답 기다림 · 2 때 됨 · 3 문제 · 4 끝남 · 5 조용한 보고."""
    if waiting:
        return 1
    if level in (1, 2, 3, 4, 5):
        return level
    if quiet:
        return 5
    return 3 if kind == "alert" else 4


def topic_of(given, known=(), text=""):
    """나누는 AI 가 적은 주제를 다듬는다. 이미 있는 주제와 띄어쓰기·대소문자만 다르면 그 이름을 쓰고,
    AI 가 비워 뒀으면 원문에 이미 있는 주제 이름이 그대로 나올 때 그 주제로 묶는다. 없으면 None."""
    key = lambda s: re.sub(r"\s+", "", str(s or "")).lower()
    t = " ".join(str(given or "").split()).strip(" []「」\"'")[:16]
    if t:
        return next((k for k in known if key(k) == key(t)), t)
    flat = key(text)
    hit = [k for k in known if len(key(k)) >= 2 and key(k) in flat]
    return max(hit, key=lambda k: len(key(k))) if hit else None


_TALK_ATT_RE = re.compile(r"(?:^|\r?\n\r?\n?)\[첨부\]\r?\n(- (?:사진: |음성: |문서: |영상 )[\s\S]*)$")
_TALK_PIC_RE = re.compile(r"^- 사진: .*?[/\\]첨부[/\\](\d{4}-\d{2}-\d{2})[/\\](\d{6}-\d+(?:-\d+)?\.(?:jpg|png|webp|gif))\s*$", re.M)


def talk_pics(text):
    """[첨부] 덩어리에서 server.save_files 가 저장한 사진만 골라 ["날짜/파일이름", ...] 으로 돌려준다."""
    m = _TALK_ATT_RE.search(str(text or ""))
    return ["%s/%s" % p for p in _TALK_PIC_RE.findall(m.group(1))] if m else []


def split_talk_att(text):
    """대화 글에 섞인 내부 [첨부] 지시문을 떼어내고, (사람에게 보일 글, 짧은 첨부 표시) 를 돌려준다."""
    s = str(text or "")
    m = _TALK_ATT_RE.search(s)
    if not m:
        return s, ""
    body = s[:m.start()].rstrip()
    pic = snd = doc = etc = vid = 0
    for line in m.group(1).splitlines():
        if line.startswith("- 사진:"):
            pic += 1
        elif line.startswith("- 영상"):
            vid += 1
        elif line.startswith("- 음성:"):
            snd += 1
        elif line.startswith("- 문서:"):
            doc += 1
        elif line.startswith("- "):
            etc += 1
    parts = []
    if pic:
        parts.append("사진 첨부" if pic == 1 else "사진 %d장 첨부" % pic)
    if vid:
        parts.append("영상 첨부" if vid == 1 else "영상 %d개 첨부" % vid)
    if snd:
        parts.append("음성 첨부" if snd == 1 else "음성 %d개 첨부" % snd)
    if doc:
        parts.append("파일 첨부" if doc == 1 else "파일 %d개 첨부" % doc)
    if etc and not pic and not snd and not doc and not vid:
        parts.append("첨부 %d개" % etc)
    att = " · ".join(parts) or "첨부 파일"
    if not body:
        return att, ""
    return body, att


def _report_full(s):
    """jobs.report(JSON) → 화면용 전체 보고. 문지기(gate) 기록은 판정만 남긴다."""
    try:
        d = json.loads(s) if s else None
    except (ValueError, TypeError):
        return None
    if not isinstance(d, dict):
        return None
    out = {k: d[k] for k in ("head", "changes", "evidence", "missed", "said", "level") if d.get(k)}
    g = d.get("gate") or {}
    out["checked"] = {"by": g.get("by") or "rule", "ok": bool(g.get("ok", True)), "fixed": [x for x in g.get("fixed") or []]}
    return out if out.get("head") else None


def _report_card(s):
    """끝남 카드에 실을 가벼운 모양: head, changes, missed, evidence_n."""
    d = _report_full(s)
    if not d:
        return None
    out = {"head": d["head"], "changes": d.get("changes") or []}
    if d.get("missed"):
        out["missed"] = d["missed"]
    if d.get("evidence"):
        out["evidence_n"] = len(d["evidence"])
    return out


def _pick(v):
    """jobs.pick (글 또는 이미 푼 것) → 딕셔너리 또는 None."""
    if isinstance(v, dict):
        return v
    try:
        d = json.loads(v) if v else None
    except ValueError:
        return None
    return d if isinstance(d, dict) else None


# plopfix-334: 같은 data 폴더에 서버는 하나만. 둘이 켜지거나 다른 프로그램이 Store 를 만들면 _recover 가 하는 중인 일을 줄로 되돌렸다.
RECOVER_AGAIN = "서버가 다시 켜져서 멈췄던 일이다. 이미 한 것(만든 파일, 보낸 것, 올린 것)은 다시 하지 말고, 하던 데서 이어서 끝까지 해 줘."


def lock_server(data_dir):
    """이 data 폴더의 하나뿐인 서버 자리를 잡는다. 다른 서버가 이미 잡았으면 None. 돌려준 파일은 서버가 끝날 때까지 들고 있는다."""
    f = open(os.path.join(data_dir, "server.lock"), "a")
    try:
        import fcntl
        fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except ImportError:   # shortcut: fcntl 이 없는 곳(Windows)은 자물쇠 없이 예전처럼, 그곳에서 서버를 돌리게 되면 msvcrt 로
        pass
    except OSError:
        f.close()
        return None
    return f


def server_alive(data_dir):
    """켜져 있는 서버가 이 data 폴더를 쓰고 있는가."""
    if not os.path.exists(os.path.join(data_dir, "server.lock")):
        return False
    f = lock_server(data_dir)
    if f is None:
        return True
    f.close()
    return False


class _Rows:
    """polish3-1210: 자물쇠 안에서 다 읽어 둔 결과. 커서처럼 fetchall·fetchone·for·lastrowid·rowcount 를 쓴다."""
    def __init__(self, cur):
        self.lastrowid = cur.lastrowid
        self.rowcount = cur.rowcount
        self.description = cur.description
        self._rows = cur.fetchall() if cur.description else []
        self._i = 0

    def fetchall(self):
        r = self._rows[self._i:]
        self._i = len(self._rows)
        return r

    def fetchone(self):
        if self._i >= len(self._rows):
            return None
        self._i += 1
        return self._rows[self._i - 1]

    def fetchmany(self, size=1):
        r = self._rows[self._i:self._i + size]
        self._i += len(r)
        return r

    def __iter__(self):
        return iter(self.fetchall())

    def close(self):
        pass


class LockedDB:
    """polish3-1210: sqlite 연결 하나를 여러 스레드가 함께 쓰므로, 부를 때마다 store.lock 을 잡고 결과를 다 읽어 돌려준다.
    (조각마다 store.db.execute 를 바로 부르면 다른 스레드의 물음과 섞여 'another row available' 이 나거나 오래 멈췄다.)"""
    def __init__(self, conn, lock):
        object.__setattr__(self, "_c", conn)
        object.__setattr__(self, "_lock", lock)

    def execute(self, sql, args=()):
        with self._lock:
            return _Rows(self._c.execute(sql, args))

    def executemany(self, sql, seq):
        with self._lock:
            return _Rows(self._c.executemany(sql, seq))

    def executescript(self, script):
        with self._lock:
            return self._c.executescript(script)

    def commit(self):
        with self._lock:
            return self._c.commit()

    def __getattr__(self, name):
        return getattr(self._c, name)

    def __setattr__(self, name, value):
        setattr(self._c, name, value)


def _slow(t, sql):
    """polish2-1210: 3초 넘게 걸린 DB 물음은 server.log 에 한 줄 (다음 멈춤의 까닭을 바로 알게)."""
    d = time.time() - t
    if d > 3:
        try:
            import sys
            sys.stderr.write("[hub] 느린 DB %.1f초 %s: %s\n" % (d, threading.current_thread().name, " ".join(str(sql).split())[:160]))
        except Exception as _oops_e:
            oops.note(_oops_e)


def _lockwatch(store, hold=20, every=600):
    """polish2-1210: DB 자물쇠가 hold 초 넘게 잡혀 있으면 모든 스레드 위치를 server.log 에 남긴다(every 초에 한 번까지).
    지켜보기만 하고 아무것도 바꾸지 않는다. HUB_LOCKWATCH=0 이면 끈다."""
    if os.environ.get("HUB_LOCKWATCH") == "0":
        return

    def loop():
        import sys
        last = 0
        while True:
            time.sleep(10)
            t = time.time()
            if store.lock.acquire(timeout=hold):
                store.lock.release()
                continue
            if time.time() - last < every:
                continue
            last = time.time()
            try:
                import faulthandler
                sys.stderr.write("[hub] DB 자물쇠가 %d초 넘게 잡혀 있어요. 모든 스레드 위치:\n" % int(time.time() - t))
                sys.stderr.flush()
                faulthandler.dump_traceback(file=sys.stderr, all_threads=True)
            except Exception as _oops_e:
                oops.note(_oops_e)

    threading.Thread(target=loop, name="lockwatch", daemon=True).start()


class Store:
    def __init__(self, path: str, owner=False):
        """owner: 서버 자리(lock_server)를 잡은 서버가 만든다는 표시. 서버가 켜져 있는 data 를 다른 프로그램이 열 때는 하던 일을 되돌리지 않는다."""
        os.makedirs(os.path.dirname(path), exist_ok=True)
        self.data_dir = os.path.dirname(os.path.abspath(path))
        self.db = sqlite3.connect(path, check_same_thread=False, isolation_level=None)
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA journal_mode=WAL")
        self.db.executescript(SCHEMA)
        for table, col, kind in ADDED:
            if col not in [r[1] for r in self.db.execute("PRAGMA table_info(%s)" % table).fetchall()]:
                self.db.execute("ALTER TABLE %s ADD COLUMN %s %s" % (table, col, kind))
        # 예전에 남긴 "내가 할 일"에 그 일을 남긴 일의 번호를 채운다 (v1.8.2: 화면이 그 일의 결과를 바로 열 수 있게)
        try:
            self.db.execute("UPDATE mine SET job_id=(SELECT MAX(id) FROM jobs WHERE jobs.title=mine.frm AND jobs.status='done') WHERE job_id IS NULL AND frm IS NOT NULL")
        except sqlite3.Error:
            pass
        # plopfix-88: 예전 '플롭 고치기' 일과 그 끝난 기록에도 주제를 채운다 (처음 한 번만 실제로 바뀐다)
        self.db.execute("UPDATE jobs SET topic=? WHERE topic IS NULL AND body LIKE ?", (FIX_TOPIC, "[" + FIX_TOPIC + "] %"))
        self.db.execute("UPDATE done SET topic=(SELECT topic FROM jobs WHERE jobs.id=done.job_id) WHERE topic IS NULL AND job_id IS NOT NULL")
        self.lock = threading.RLock()
        self.cond = threading.Condition(self.lock)
        self.db = LockedDB(self.db, self.lock)   # polish3-1210: 모든 store.db 부름이 같은 자물쇠를 거치게
        if owner:
            _lockwatch(self)   # polish2-1210: 자물쇠가 오래 잡히면 모든 스레드 위치를 server.log 에 남긴다
        self.listeners = []
        self.usage_fn = None  # usage.py 가 채움
        self.worker_fn = None  # 일꾼 상태("idle"|"busy"|"paused")를 돌려주는 함수
        self.engines_fn = None  # worker 가 채움 (엔진 목록과 상태)
        self.ram_fn = None  # worker 가 채움 (램이 모자라 일을 늦추는 중이면 그 까닭, v1.11.4)
        self.wait_fn = None  # plopfix-313: worker 가 채움 (줄에서 기다리는 일마다 왜 기다리는지 한 줄)
        self.notify_fns = []    # 바깥 알림 통로 (channels) 가 채움: fn(kind, title, text, extra)
        self.notice_fn = None   # notice.py 가 채움: 알림 설정과 아이폰 푸시 상태 (플롭-246)
        self.emitters = []    # (event, data) 를 화면으로 바로 보내는 통로
        self.hooks = hooks.known("STORE", hooks.table(("state", "finish_job")))   # 조각이 끼어드는 자리 (hooks.py)
        if owner or not server_alive(os.path.dirname(path)):
            self._recover()

    # ---- 기본 도구
    def q(self, sql, args=()):
        with self.lock:
            t = time.time()
            r = self.db.execute(sql, args).fetchall()
            _slow(t, sql)
            return r

    def x(self, sql, args=()):
        with self.lock:
            t = time.time()
            r = self.db.execute(sql, args).lastrowid
            _slow(t, sql)
            return r

    def changed(self):
        with self.cond:
            self.cond.notify_all()
        for fn in list(self.listeners):
            try:
                fn()
            except Exception as _oops_e:
                oops.note(_oops_e)

    def notify(self, kind, title, text, extra=None):
        """바깥 알림 통로로 한 줄 보낸다 (통로가 없으면 아무 일도 없음)."""
        for fn in list(self.notify_fns):
            try:
                fn(kind, title, text, extra or {})
            except Exception as _oops_e:
                oops.note(_oops_e)

    def emit(self, event, data):
        for fn in list(self.emitters):
            try:
                fn(event, data)
            except Exception as _oops_e:
                oops.note(_oops_e)

    # ---- 대화
    def add_talk(self, role, text, done=True, att=None, extra=None):
        if role != "me":
            text = _voiced(text)   # voice-1203
        pics = None
        if role == "me":
            pl = talk_pics(text)
            pics = json.dumps(pl) if pl else None
            m_att = _TALK_ATT_RE.search(str(text or ""))
            if m_att:
                extra = dict(extra or {})
                extra.setdefault("_att_raw", m_att.group(1))
            text, auto_att = split_talk_att(text)
            att = att or auto_att or None
        tid = self.x("INSERT INTO talk(role,text,at,done,att,pics,extra) VALUES(?,?,?,?,?,?,?)",
                     (role, text, time.time(), 1 if done else 0, att, pics, json.dumps(extra, ensure_ascii=False) if extra else None))
        return tid

    def set_talk(self, tid, text, done=False, failed=False, quiet=False, extra=None):
        text = _voiced(text, polite=bool(done))   # voice-1203: 말끝은 다 쓴 뒤에만(쓰는 중에 '있어'+'요'가 겹치지 않게)
        self.x("UPDATE talk SET text=?, done=?, failed=? WHERE id=?", (text, 1 if done else 0, 1 if failed else 0, tid))
        ev = {"id": tid, "text": text, "done": bool(done), "failed": bool(failed)}
        if extra is not None:   # 찾은 것, 좁히는 단추 (v1.12)
            self.x("UPDATE talk SET extra=? WHERE id=?", (json.dumps(extra, ensure_ascii=False) if extra else None, tid))
            if extra:
                ev["extra"] = extra
        th = self.talk_thread(tid, extra or None)   # talkthread-1203
        if th:
            ev["thread"] = th
        self.emit("talk", ev)
        if done and not quiet:
            self.changed()

    def set_talk_engine(self, tid, engine, why=None):
        self.x("UPDATE talk SET engine=?, why=? WHERE id=?", (engine, why, tid))

    def talk_list(self, n=30):
        out = []
        for r in reversed(self.q("SELECT * FROM talk ORDER BY id DESC LIMIT ?", (n,))):
            t = datetime.fromtimestamp(r["at"])
            txt = r["text"]
            att = r["att"] if "att" in r.keys() else None
            if r["role"] == "me":
                txt, auto_att = split_talk_att(txt)
                att = att or auto_att or None
            d = {"id": r["id"], "role": r["role"], "text": txt, "at": t.strftime("%H:%M"), "day": t.strftime("%Y-%m-%d"), "done": bool(r["done"])}
            if att:
                d["att"] = att
            try:
                pics = json.loads(r["pics"]) if "pics" in r.keys() and r["pics"] else []
            except ValueError:
                pics = []
            if pics:
                d["pics"] = ["/att/" + p for p in pics]
            if r["failed"]:
                d["failed"] = True
            if r["engine"]:
                d["engine"] = r["engine"]
            if r["why"]:
                d["why"] = r["why"]   # 왜 이 AI 가 답했는지 한 줄 (v1.9)
            if r["many"]:   # 여러 AI 에게 같이 물은 답: 같은 id 끼리 나란히 놓는다
                try:
                    d["many"] = json.loads(r["many"])
                except (ValueError, TypeError):
                    pass
            if r["extra"]:
                try:
                    ex_d = json.loads(r["extra"])   # v1.12: {"find": {...}} 찾은 것과 좁히는 단추, {"quick": {...}} 가벼운 일
                    if isinstance(ex_d, dict) and "_att_raw" in ex_d:
                        ex_d = {k: v for k, v in ex_d.items() if k != "_att_raw"}
                    if ex_d:
                        d["extra"] = ex_d
                except (ValueError, TypeError):
                    pass
            th = self.talk_thread(r["id"], d.get("extra"))
            if th:
                d["thread"] = th
            out.append(d)
        return out

    def talk_thread(self, tid, extra=None):
        """talkthread-1203: 이 말풍선이 이어진 줄 {"id", "title", "project"(없으면 None)} 또는 None.
        줄에 붙은 말이면 그 줄, 아니면 말이 가리키는 일(옮김·일로 맡김)의 줄."""
        try:
            r = self.q("SELECT t.id, t.title, t.project FROM thread_items i JOIN threads t ON t.id=i.thread "
                       "WHERE i.kind='talk' AND i.ref=?", (int(tid),))
            if not r and isinstance(extra, dict):
                th = (extra.get("relocated") or {}).get("thread") if isinstance(extra.get("relocated"), dict) else None
                if th:
                    r = self.q("SELECT id, title, project FROM threads WHERE id=?", (int(th),))
                if not r:
                    jobs = ((extra.get("trace") or {}).get("jobs") if isinstance(extra.get("trace"), dict) else None) or []
                    jid = extra.get("job") or (jobs[0].get("id") if jobs and isinstance(jobs[0], dict) else None)
                    if jid:
                        r = self.q("SELECT t.id, t.title, t.project FROM thread_items i JOIN threads t ON t.id=i.thread "
                                   "WHERE i.kind='job' AND i.ref=?", (int(jid),))
        except Exception:
            return None
        if not r:
            return None
        return {"id": r[0]["id"], "title": r[0]["title"] or "", "project": r[0]["project"] or None}

    def _recover(self):
        """서버가 꺼질 때 하던 일은 다시 줄에 세우고, 기다리던 확인 카드는 닫는다."""
        now = time.time()
        # 미션을 거느린 프로젝트는 스스로 돌지 않으므로(미션이 돈다) 그대로 둔다. 이어서 시킨 말을 하던 중이었으면 다시 줄에 세운다.
        mine = "status='running' AND NOT (IFNULL(kind,'')='project' AND followup IS NULL)"
        # 12-03 다시 켜지기 전부터 돌던 AI(파일로 도는 실행, runlive)가 살아 있거나 그사이 끝났으면 그 일은 '하는 중'으로 두고 worker 가 이어받는다
        adopt = {}
        try:
            import runlive
            if runlive.on():
                runs = runlive.adoptable(self.data_dir)
                for jid, meta in runs.items():
                    r = self.q("SELECT status FROM jobs WHERE id=?", (jid,))
                    if r and r[0]["status"] == "running":
                        adopt[jid] = meta
                    elif not r or r[0]["status"] in ("canceled", "failed", "done"):
                        runlive.Live(runlive.dir_for(self.data_dir, jid), meta, None).kill()   # 그만둔 일의 AI 가 혼자 돌지 않게
                runlive.sweep_old(self.data_dir)
        except Exception:
            adopt = {}
        self.set("adopt_runs", {str(k): v for k, v in adopt.items()})
        if adopt:
            mine += " AND id NOT IN (%s)" % ",".join(str(int(k)) for k in adopt)
        again = RECOVER_AGAIN
        for r in self.q("SELECT id, session_id, followup FROM jobs WHERE " + mine):
            keep = bool(r["session_id"]) and not r["followup"]   # 하던 대화가 있으면 이어서 (같은 것을 두 번 보내거나 한도를 또 쓰지 않게)
            self.note(r["id"], "서버가 다시 켜져서 이 일을 %s 합니다." % ("하던 데서 이어서" if keep or r["followup"] else "처음부터 다시"), quiet=True)
            if keep:
                self.x("UPDATE jobs SET followup=? WHERE id=?", (again, r["id"]))
        self.x("UPDATE jobs SET status='queued', step=1 WHERE " + mine)
        # brief-514 시작 전 브리프 카드(brief.KIND)는 닫지 않는다: 답을 기다리는 쪽이 꺼진 AI 가 아니라 줄 세우기라, 닫으면 다시 켜질 때마다 답 없이 시작되거나 메모로 넘어간다
        self.x("UPDATE asks SET status='expired', decided=? WHERE status='pending' AND blocking=1 AND IFNULL(kind,'')!='시작 전'" +
               (" AND IFNULL(job_id,0) NOT IN (%s)" % ",".join(str(int(k)) for k in adopt) if adopt else ""), (now,))   # 이어받는 일의 확인 카드는 그대로
        self.x("UPDATE talk SET done=1, failed=1, text=CASE WHEN text='' THEN '서버가 다시 켜져서 답이 끊겼어요. 다시 물어봐 주세요.' ELSE text END WHERE done=0")

    # ---- kv
    def get(self, k, default=None):
        r = self.q("SELECT v FROM kv WHERE k=?", (k,))
        return json.loads(r[0]["v"]) if r else default

    def set(self, k, v):
        self.x("INSERT INTO kv(k,v) VALUES(?,?) ON CONFLICT(k) DO UPDATE SET v=excluded.v", (k, json.dumps(v, ensure_ascii=False)))

    # ---- 글 받기
    def add_entry(self, text, src):
        return self.x("INSERT INTO entries(text,src,created) VALUES(?,?,?)", (text, src, time.time()))

    def entry(self, eid):
        r = self.q("SELECT * FROM entries WHERE id=?", (eid,))
        return dict(r[0]) if r else None

    # ---- 플롭 자체에 대한 의견 (플롭의 AI 가 처리하지 않고 모아 두었다가 만드는 쪽에서 읽어 감)
    def add_feedback(self, text, src=None, quiet=False):
        fid = self.x("INSERT INTO feedback(text,src,status,created,updated) VALUES(?,?,?,?,?)",
                     (text.strip()[:4000], src, "new", time.time(), time.time()))
        if not quiet:
            self.changed()
        return fid

    def set_feedback(self, fid, status=None, note=None):
        r = self.q("SELECT id FROM feedback WHERE id=?", (fid,))
        if not r:
            return False
        if status in ("new", "taken", "done"):
            self.x("UPDATE feedback SET status=?, updated=? WHERE id=?", (status, time.time(), fid))
        if isinstance(note, str):
            self.x("UPDATE feedback SET note=?, updated=? WHERE id=?", (note.strip()[:1000], time.time(), fid))
        self.changed()
        return True

    def feedback_list(self, only=None, days=7, limit=50):
        """아직 안 끝난 것 모두와 최근에 끝난 것. only 를 주면 그 상태만."""
        cut = time.time() - days * 86400
        if only:
            rows = self.q("SELECT * FROM feedback WHERE status=? ORDER BY id DESC LIMIT ?", (only, limit))
        else:
            rows = self.q("SELECT * FROM feedback WHERE status!='done' OR updated>? ORDER BY (status='done'), id DESC LIMIT ?", (cut, limit))
        out = []
        for r in rows:
            t = datetime.fromtimestamp(r["created"])
            d = {"id": r["id"], "text": r["text"], "status": r["status"], "day": t.strftime("%Y-%m-%d"), "at": t.strftime("%H:%M")}
            if r["note"]:
                d["note"] = r["note"]
            out.append(d)
        return out

    # ---- 내가 할 일 (AI 가 아니라 사람이 직접 하는 일)
    def add_mine(self, title, frm=None, quiet=False, job_id=None, note=None):
        try:   # 12-03 어디서 온 제목이든 "할 일 등록" 같은 부탁 말·프로젝트 표시는 떼고 넣는다
            import rules
            tag = rules.strip_tag(title)[1]
            if tag and not frm:   # "(프로젝트: MySite)" 는 제목 대신 어디서 왔는지로 남긴다
                frm = re.sub(r"^\((프로젝트|project)\s*[:：]\s*|\)$", "", tag, flags=re.I).strip() or None
            title = rules.clean_title(title) or title
        except Exception as _oops_e:
            oops.note(_oops_e)
        mid = self.x("INSERT INTO mine(title,frm,status,created,job_id,note) VALUES(?,?,?,?,?,?)",
                     (title[:80], frm, "open", time.time(), job_id, (note or "")[:300] or None))
        if not quiet:
            self.changed()
        return mid

    def mine(self, mid):
        r = self.q("SELECT * FROM mine WHERE id=?", (mid,))
        return dict(r[0]) if r else None

    def set_mine(self, mid, done):
        m = self.mine(mid)
        if not m or m["status"] == "handed":
            return False
        self.x("UPDATE mine SET status=?, done_at=? WHERE id=?", ("done" if done else "open", time.time() if done else None, mid))
        self.changed()
        return True

    def mine_list(self):
        out = []
        cut = time.time() - KEEP_MINE_DAYS * 86400
        for r in self.q("SELECT * FROM mine WHERE status='open' OR (status='done' AND done_at>?) ORDER BY (status='done'), id DESC", (cut,)):
            d = {"id": "m%d" % r["id"], "title": r["title"], "done": r["status"] == "done"}
            if r["frm"]:
                d["from"] = r["frm"]
            if r["job_id"]:
                d["job"] = r["job_id"]   # 이 할 일을 남긴 일의 번호 (done[].id 와 같은 값)
            if r["note"]:
                d["note"] = r["note"]    # 무엇을 어디서 보고 하면 되는지 한두 문장
            if r["due"]:                 # v1.15: 말에 붙은 때 {"day": "YYYY-MM-DD", "time": "HH:MM" | null} (오늘 탭 세로 줄)
                try:
                    d["due"] = json.loads(r["due"])
                except ValueError:
                    pass
            if r["done_at"]:
                t = datetime.fromtimestamp(r["done_at"])
                d["at"], d["day"] = t.strftime("%H:%M"), t.strftime("%Y-%m-%d")
            out.append(d)
        return out

    def add_job(self, entry_id, raw, title, cat, plan, status="planning", body=None, front=False, size=None, want=None, need=None, lvl=None, uses=None,
                kind=None, parent=None, after=None):
        check_status(status)   # a3-1210
        with self.lock:
            if front:
                pos = (self.q("SELECT MIN(pos) m FROM jobs")[0]["m"] or 0) - 1
            else:
                pos = (self.q("SELECT MAX(pos) m FROM jobs")[0]["m"] or 0) + 1
            step = 0 if status == "planning" else 1
            return self.x(
                "INSERT INTO jobs(entry_id,pos,raw,title,cat,body,step,status,plan,created,size,want,need,lvl,uses,kind,parent,after) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                (entry_id, pos, raw, title, cat, body, step, status, json.dumps(plan, ensure_ascii=False), time.time(), size, want, need, lvl, uses,
                 kind, parent, ",".join(str(a) for a in after) if after else None))

    def topics(self, days=30, n=20):
        """최근에 쓴 주제 이름들 (최근 것부터). 나누는 AI 가 같은 주제를 같은 이름으로 고르게 보여 준다."""
        return [r["topic"] for r in self.q("SELECT topic, MAX(created) c FROM jobs WHERE topic IS NOT NULL AND topic!='' AND created>? GROUP BY topic ORDER BY c DESC LIMIT ?", (time.time() - days * 86400, n))]

    def job(self, jid):
        r = self.q("SELECT * FROM jobs WHERE id=?", (jid,))
        if not r:
            return None
        d = dict(r[0])
        d["plan"] = json.loads(d["plan"] or "[]")
        d["notes"] = json.loads(d["notes"] or "[]")
        d["pick"] = _pick(d.get("pick"))
        return d

    def update_job(self, jid, quiet=False, **f):
        if not f:
            return
        for k in ("summary", "error"):   # voice-1203: 사람에게 보이는 한 줄
            if isinstance(f.get(k), str):
                f[k] = _voiced(f[k])
        if "status" in f:
            check_status(f["status"])   # a3-1210
        if "plan" in f:
            f["plan"] = json.dumps(f["plan"], ensure_ascii=False)
        if isinstance(f.get("pick"), dict):
            f["pick"] = json.dumps(f["pick"], ensure_ascii=False)
        cols = ",".join("%s=?" % k for k in f)
        self.x("UPDATE jobs SET %s WHERE id=?" % cols, tuple(f.values()) + (jid,))
        if not quiet:
            self.changed()
        if f.get("status") == "failed" and self.notify_fns:
            j = self.job(jid)
            if not (j and j.get("parent")):   # 미션이 멈춘 것은 프로젝트가 대신 알린다
                self.notify("failed", j["title"] if j else "일", f.get("error") or "", {"id": jid, "level": 3, "open": "job:%d" % jid, "nid": "failed-%d" % jid})

    def note(self, jid, text, quiet=False):
        j = self.job(jid)
        if not j:
            return
        plan = j.get("plan") or []
        step_idx = next((i for i, p in enumerate(plan) if isinstance(p, dict) and p.get("s") == "c"), None)
        if step_idx is None and plan:
            step_idx = next((i for i in range(len(plan) - 1, -1, -1) if isinstance(plan[i], dict) and plan[i].get("s") == "d"), None)
        entry = {"at": time.time(), "t": _voiced(text)}   # voice-1203
        if step_idx is not None:
            entry["step"] = step_idx
        notes = j["notes"] + [entry]
        self.x("UPDATE jobs SET notes=? WHERE id=?", (json.dumps(notes[-150:], ensure_ascii=False), jid))
        if not quiet:
            self.changed()

    def next_job(self):
        r = self.q("SELECT id FROM jobs WHERE status='queued' ORDER BY pos LIMIT 1")
        return r[0]["id"] if r else None

    def queued_ids(self):
        """줄에 선 일 번호들 (앞에서부터)."""
        return [r["id"] for r in self.q("SELECT id FROM jobs WHERE status='queued' ORDER BY pos")]

    def reorder(self, ids):
        with self.lock:
            rows = self.q("SELECT id,pos FROM jobs WHERE status IN ('planning','queued','failed') ORDER BY pos")
            known = [r["id"] for r in rows]
            first = [i for i in ids if i in known]
            rest = [i for i in known if i not in first]
            slots = sorted(r["pos"] for r in rows)
            for n, jid in enumerate(first + rest):
                self.x("UPDATE jobs SET pos=? WHERE id=?", (slots[n], jid))
        self.changed()

    def finish_job(self, jid, summary, path, result_text=None):
        """일을 끝낸다. 조각은 hooks.pre/post(STORE, "finish_job", …) 로 앞뒤에 끼어든다."""
        reg = self.hooks
        if reg["finish_job"]["pre"]:
            ch = hooks.run_pre(reg, "finish_job", {"summary": summary, "path": path, "result_text": result_text}, jid)
            summary, path, result_text = ch["summary"], ch["path"], ch["result_text"]
        out = self._finish_core(jid, summary, path, result_text)
        if reg["finish_job"]["post"]:
            hooks.run_post(reg, "finish_job", out, jid, summary, path, result_text)
        return out

    def _finish_core(self, jid, summary, path, result_text=None):
        j = self.job(jid)
        if not j:
            return
        summary = _voiced(summary)   # voice-1203: 끝낸 일 목록(done)에도 같은 글이 가게
        now = time.time()
        self.update_job(jid, quiet=True, status="done", step=4, summary=summary, path=path,
                        result_text=result_text, finished=now, error=None,
                        plan=[dict(p, s="d") for p in j["plan"]])
        if j.get("parent"):   # 미션은 끝난 일 목록에 따로 올리지 않는다 (프로젝트가 끝날 때 한 번 올린다)
            self.changed()
            return
        self.add_done(j["title"], j["cat"], path, summary, job_id=jid, topic=j.get("topic"))

    @staticmethod
    def followup_label(text, default="이어서 작업하기"):
        """이어서 시키는 말에서 단계 목록에 보일 짧은 한 줄을 뽑는다 (plopfix-315)."""
        s = str(text or "").strip()
        if not s:
            return default
        if "[바뀐 요청]" in s:
            s = s.split("[바뀐 요청]", 1)[1].strip()
        if "(원문:" in s:
            m = re.search(r"\(원문:\s*(.+?)\)\s*$", s, re.S)
            if m and m.group(1).strip():
                s = m.group(1).strip()
        s = s.split("\n\n[첨부]")[0].split("\n\n[붙임")[0]
        s = re.sub(r"\s*\(프로젝트:\s*[^)]+\)\s*", " ", s)
        s = re.sub(r"^\s*\[[^\]]+\]\s*", "", s)
        s = " ".join(s.split())
        if not s:
            return default
        return s if len(s) <= 32 else s[:31].rstrip() + "…"

    def append_followup_plan(self, j, text=None, label=None, steps=None, who=None):
        """끝난 일에 이어서 작업할 때 이전 완료 단계는 모두 체크('d') 상태로 두고,
        그 아래에 이어하기 새 단계(followup=N)를 따로 덧붙인다 (plopfix-315)."""
        if not j:
            return []
        plan = j.get("plan")
        if not isinstance(plan, list):
            try:
                plan = json.loads(plan or "[]")
            except (TypeError, ValueError):
                plan = []
        plan = [dict(p) for p in plan if isinstance(p, dict)]

        if j.get("kind") == "project" and not any(p.get("followup") for p in plan):
            ms = self.missions_public(j["id"])
            if ms:
                one = [m for m in ms if m["kind"] == "mission"]
                kid = next((k for k in self.children(j["id"]) if k["id"] == one[0]["id"]), None) if len(one) == 1 else None
                if kid:
                    base = [dict(p) for p in (kid.get("plan") or []) if isinstance(p, dict)]
                    base += [{"t": m["title"], "who": m.get("who", "다른 AI"), "s": "d"} for m in ms if m["kind"] == "review"]
                else:
                    base = [{"t": m["title"], "who": m.get("who", "AI"), "s": "d"} for m in ms]
                if base:
                    plan = base

        if plan and any(p.get("followup") and p.get("s") != "d" for p in plan):
            return plan

        for p in plan:
            p["s"] = "d"
            p.pop("editable", None)
            p.pop("job_id", None)

        max_fu = max((int(p.get("followup") or 0) for p in plan), default=0)
        nxt_fu = max_fu + 1
        pick = _pick(j.get("pick")) or {}
        step_who = who or pick.get("label") or ""

        new_titles = []
        if steps:
            for s in steps:
                t = str(s.get("t") if isinstance(s, dict) else s or "").strip()
                if t:
                    new_titles.append(t[:32])
                if len(new_titles) >= 3:
                    break
        if not new_titles:
            t = str(label or "").strip()[:32] if label else self.followup_label(text)
            new_titles = [t or "이어서 작업하기"]

        for t in new_titles:
            row = {"t": t, "s": "w", "followup": nxt_fu}
            if step_who:
                row["who"] = step_who
            plan.append(row)
        return plan

    @staticmethod
    def user_turn(j):
        # polish-1210 이 일에 사용자가 이어 시킨 차례 번호: 계획의 이어하기 줄(followup=N) 가운데 가장 큰 N, 없으면 0
        plan = (j or {}).get("plan")
        if not isinstance(plan, list):
            try:
                plan = json.loads(plan or "[]")
            except (TypeError, ValueError):
                plan = []
        try:
            return max((int(p.get("followup") or 0) for p in plan if isinstance(p, dict)), default=0)
        except (TypeError, ValueError):
            return 0

    def drop_pending_followup_plan(self, j):
        """이어서 시키던 것을 그만둬 끝남으로 되돌릴 때, 끝나지 않은 마지막 이어하기 단계만 떼어 낸다."""
        if not j:
            return []
        plan = j.get("plan")
        if not isinstance(plan, list):
            try:
                plan = json.loads(plan or "[]")
            except (TypeError, ValueError):
                plan = []
        plan = [dict(p) for p in plan if isinstance(p, dict)]
        max_fu = max((int(p.get("followup") or 0) for p in plan), default=0)
        if max_fu > 0 and any(int(p.get("followup") or 0) == max_fu and p.get("s") != "d" for p in plan):
            plan = [p for p in plan if int(p.get("followup") or 0) != max_fu]
        for p in plan:
            p["s"] = "d"
        return plan

    def children(self, pid):
        """프로젝트에 딸린 미션과 검토 (만든 순서대로)."""
        out = []
        for r in self.q("SELECT * FROM jobs WHERE parent=? ORDER BY id", (pid,)):
            d = dict(r)
            d["plan"] = json.loads(d["plan"] or "[]")
            d["pick"] = _pick(d.get("pick"))
            out.append(d)
        return out

    def missions_public(self, pid):
        """화면용: 프로젝트의 미션 목록. s: w(기다림) c(하는 중) d(끝) f(멈춤)"""
        waiting = set(r["job_id"] for r in self.q("SELECT job_id FROM asks WHERE status='pending' AND blocking=1"))
        out = []
        for k in self.children(pid):
            if k["status"] == "canceled" and k["kind"] == "review":
                continue
            st = {"done": "d", "running": "c", "failed": "f", "canceled": "f"}.get(k["status"], "w")
            d = {"id": k["id"], "title": k["title"], "s": st, "kind": k["kind"] or "mission",
                 "status": k["status"], "editable": k["status"] in ("planning", "queued", "failed", "canceled")}
            pick = k["pick"] or {}
            if pick.get("label"):
                d["who"] = pick["label"]
            if pick.get("why"):
                d["why"] = pick["why"]
            for pk_key in ("engine", "model", "model_label", "effort", "effort_label", "effort_step", "effort_of"):
                if pick.get(pk_key) is not None:
                    d[pk_key] = pick[pk_key]
            if not d.get("engine") and k.get("engine"):
                d["engine"] = k["engine"]
            if not d.get("model") and k.get("model"):
                d["model"] = k["model"]
            if not d.get("effort") and k.get("effort"):
                d["effort"] = k["effort"]
            if k.get("want"):
                d["want"] = k["want"]
            if k["status"] == "done" and (k["summary"] or k["path"]):
                d["result"] = {"summary": k["summary"] or "", "path": k["path"]}
            if k["status"] == "failed":
                d["error"] = k["error"] or "문제가 생겨 멈췄어요."
            if k["id"] in waiting:
                d["waiting"] = True
            out.append(d)
        return out

    # ---- 결과로 배우기 (v1.10): 어느 AI 가 어떤 종류의 일을 어떻게 끝냈는지 적어 둔다
    MARKS = ("done", "failed", "up", "down", "redo", "fix", "pass")

    def mark(self, engine, kind, what, job_id=None, model=None, step=None, lv=None, feel=None):
        """what: done(끝냄) · failed(끝까지 못 감) · up(좋아요) · down(별로)
        12-03 분배표: redo(끝난 결과가 모자라 사람이 다시 시킴) · fix(다른 AI 의 검토에서 고칠 것이 나옴) · pass(검토 통과).
        model·step·lv·feel 은 그 결과를 낸 모델, 분배표의 단계, 난이도(2~4), 손맛이 걸린 일인가. 모르면 비운다."""
        if engine and what in self.MARKS:
            self.x("INSERT INTO marks(engine,kind,what,job_id,at,model,step,lv,feel) VALUES(?,?,?,?,?,?,?,?,?)",
                   (engine, kind or None, what, job_id, time.time(), model or None, step, lv, (1 if feel else 0) if feel is not None else None))

    def mark_job(self, jid, what, kind=None):
        """일 하나에 표시를 남긴다: 맡았던 AI·모델과 그때의 분배 단계(jobs.pick.alloc)를 함께 적는다. 남겼으면 True."""
        j = self.job(jid)
        if not j or not j.get("engine"):
            return False
        pick = j.get("pick") if isinstance(j.get("pick"), dict) else {}
        a = pick.get("alloc") if isinstance(pick.get("alloc"), dict) else {}
        flags = str(j.get("uses") or "").split(",")
        lv = {"easy": 2, "normal": 3, "hard": 4}.get(j.get("lvl"))
        self.mark(j["engine"], kind or j.get("need"), what, job_id=jid, model=j.get("model") or pick.get("model"),
                  step=a.get("step"), lv=lv, feel="feel" in flags)
        return True

    def alloc_rows(self, since=0, days=60):
        """분배표가 배울 기록: 단계가 적힌 표시를 (일, 단계)마다 모은다. → [{"engine", "need", "feel", "lv", "step", "marks": "done,redo"}]"""
        return [dict(r) for r in self.q(
            "SELECT engine, kind AS need, MAX(IFNULL(feel,0)) AS feel, MAX(lv) AS lv, step, GROUP_CONCAT(what) AS marks FROM marks "
            "WHERE at>? AND step IS NOT NULL AND job_id IS NOT NULL GROUP BY job_id, engine, step", (max(float(since or 0), time.time() - days * 86400),))]

    def rate_job(self, jid, rate, kind=None):
        """끝난 일에 좋아요(1)·별로(-1)를 남기거나 지운다(0). 그 일을 한 AI 의 기록에 반영된다."""
        j = self.job(jid)
        if not j:
            return None
        rate = 1 if rate > 0 else (-1 if rate < 0 else 0)
        with self.lock:
            self.x("DELETE FROM marks WHERE job_id=? AND what IN ('up','down')", (jid,))
            self.x("UPDATE jobs SET rate=? WHERE id=?", (rate or None, jid))
            if rate and j.get("engine"):
                self.mark_job(jid, "up" if rate > 0 else "down", kind=kind)
        self.changed()
        return rate

    def marks_sum(self, days=90):
        """→ [{"engine", "kind", "done", "failed", "up", "down"}] 최근 days 일 동안의 기록."""
        out = {}
        for r in self.q("SELECT engine, kind, what, COUNT(*) n FROM marks WHERE at>? GROUP BY engine, kind, what", (time.time() - days * 86400,)):
            d = out.setdefault((r["engine"], r["kind"]), {"engine": r["engine"], "kind": r["kind"], "done": 0, "failed": 0, "up": 0, "down": 0})
            if r["what"] in ("redo", "fix"):   # 12-03 다시 하게 만든 결과는 끝까지 못 간 것과 같은 무게로 친다 (pass 는 말없이 끝난 것과 같다)
                d["failed"] += r["n"]
            elif r["what"] in d:
                d[r["what"]] += r["n"]
        return list(out.values())

    def add_done(self, title, cat, path=None, summary=None, job_id=None, topic=None):
        self.x("INSERT INTO done(job_id,title,cat,at,path,summary,topic,fresh) VALUES(?,?,?,?,?,?,?,1)",
               (job_id, title, cat or "작업실", time.time(), path, summary, topic or None))
        self.changed()
        self.notify("done", title, summary or "", {"path": path, "cat": cat, "id": job_id, "level": 4,
                                                   "open": "done:%d" % job_id if job_id else "today", "nid": "done-%s" % (job_id or title[:40])})

    def done_seen(self, job_id):
        """plopfix-196: 끝난 일을 열어 봤다. 바뀐 게 있었으면 True."""
        if not self.q("SELECT 1 FROM done WHERE job_id=? AND fresh=1", (job_id,)):
            return False
        self.x("UPDATE done SET fresh=NULL WHERE job_id=?", (job_id,))
        self.changed()
        self.notify("clear", "", "", {"nids": ["done-%d" % int(job_id)]})   # 플롭-246: 한쪽에서 열어 보면 다른 기기 알림을 지운다
        return True

    # ---- 확인 카드
    def add_ask(self, kind, title, what, frm, mac=False, job_id=None, tool_name=None, tool_input=None,
                blocking=True, timeout=1800, sig=None, cat=None, why=None, more=None):
        title, why = _voiced(title, polite=False), _voiced(why)   # voice-1203 (what 은 명령 원문이라 그대로)
        if isinstance(more, dict) and isinstance(more.get("say"), str):
            more = dict(more, say=_voiced(more["say"]))
        now = time.time()
        aid = self.x(
            "INSERT INTO asks(job_id,kind,title,what,frm,mac,tool_name,tool_input,blocking,created,expires,sig,cat,why,more) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            (job_id, kind, title, what, frm, 1 if mac else 0, tool_name,
             json.dumps(tool_input, ensure_ascii=False) if tool_input is not None else None,
             1 if blocking else 0, now, now + timeout if timeout else None, sig, cat, why,
             json.dumps(more, ensure_ascii=False) if isinstance(more, dict) else None))
        self.changed()
        # 바깥 알림(텔레그램 등)에도 어느 일에서 무엇을 하려는지가 먼저 보이게 한다 (v1.11.3)
        does = (more or {}).get("does") if isinstance(more, dict) else None
        line = " · ".join(x for x in ["'%s' 일에서" % frm if frm and frm != "플롭" else "", (more or {}).get("say") if isinstance(more, dict) else "", does[0] if does else ""] if x)
        # 플롭-246: 잠금화면·아이폰 푸시에는 명령 원문(what) 대신 쉬운 말(say)만 쓴다
        say = (more or {}).get("say") if isinstance(more, dict) else None
        self.notify("ask", title, (line + "\n" + what) if line else what, {"id": aid, "kind": kind, "from": frm, "level": 1, "mac": bool(mac),
                                                                          "open": "ask:%d" % aid, "nid": "ask-%d" % aid, "say": say or ""})
        return aid

    def keep_outside(self, aid, seconds):
        """플롭 밖 세션의 카드: 묻는 쪽(훅)이 답을 기다리며 살아 있다는 표시. 표시가 끊기면 곧 사라진다. 정해 둔 끝 시각은 넘기지 않는다."""
        a = self.ask(aid)
        if not a or a["status"] != "pending" or not a.get("more"):
            return
        try:
            src = (json.loads(a["more"]) or {}).get("src")
        except (ValueError, TypeError):
            return
        if isinstance(src, dict) and src.get("until"):
            self.x("UPDATE asks SET expires=? WHERE id=? AND status='pending'", (min(float(src["until"]), time.time() + seconds), aid))

    def ask_job(self, job_id):
        """확인 카드에 보일 '어느 일에서': 일 번호와 이름, 지금 단계. 미션이면 속한 큰 일을 이름으로, 미션은 part 로."""
        j = self.job(job_id) if job_id else None
        if not j:
            return None
        d = {"id": j["id"], "title": j["title"] or ""}
        plan = j["plan"] if isinstance(j["plan"], list) else []
        cur = next((s for s in plan if isinstance(s, dict) and s.get("s") == "c"), None)
        if cur and cur.get("t"):
            d["step"] = str(cur["t"])[:80]
        if j.get("raw"):
            d["asked"] = " ".join(str(j["raw"]).split("\n\n아래 구분선 안은 바깥에서 들어온 글이에요")[0].split())[:120]   # 처음에 맡긴 말 그대로 (sig2-1210 바깥 신호는 첫 줄만)
        if j.get("parent"):
            p = self.job(j["parent"])
            if p:
                d.update({"id": p["id"], "title": p["title"] or d["title"], "part": j["title"] or ""})
                if p.get("raw"):
                    d["asked"] = " ".join(str(p["raw"]).split("\n\n아래 구분선 안은 바깥에서 들어온 글이에요")[0].split())[:120]   # sig2-1210
        return d

    def ask(self, aid):
        r = self.q("SELECT * FROM asks WHERE id=?", (aid,))
        return dict(r[0]) if r else None

    def decide(self, aid, allow, note=None, status=None):
        with self.lock:
            a = self.ask(aid)
            if not a or a["status"] != "pending":
                return False
            st = status or ("allowed" if allow else "denied")
            self.x("UPDATE asks SET status=?, note=?, decided=? WHERE id=?", (st, note, time.time(), aid))
        if a["job_id"]:
            word = {"allowed": "허용", "denied": "거절", "expired": "답이 없어 자동 거절"}.get(st, st)
            self.note(a["job_id"], "확인 '%s': %s" % (a["title"], word), quiet=True)
        self.changed()
        self.notify("clear", "", "", {"nids": ["ask-%d" % aid]})   # 플롭-246: 한쪽에서 답하면 다른 기기 알림을 지운다
        return True

    def wait_ask(self, aid, seconds):
        """답이 날 때까지(또는 seconds 초) 기다린다. 만료 시간이 지나면 자동 거절."""
        end = time.time() + seconds
        with self.cond:
            while True:
                a = self.ask(aid)
                if not a or a["status"] != "pending":
                    return a
                now = time.time()
                if a["expires"] and now >= a["expires"]:
                    break
                left = min(end, a["expires"] or end) - now
                if left <= 0:
                    return a
                self.cond.wait(min(left, 5))
        self.decide(aid, False, status="expired")
        return self.ask(aid)

    def waiting_ids(self):
        """확인 카드의 답을 기다리느라 멈춰 있는 일들."""
        return set(r["job_id"] for r in self.q("SELECT DISTINCT job_id FROM asks WHERE status='pending' AND blocking=1 AND job_id IS NOT NULL"))

    def expire_asks(self):
        now = time.time()
        for r in self.q("SELECT id FROM asks WHERE status='pending' AND expires IS NOT NULL AND expires<?", (now,)):
            self.decide(r["id"], False, status="expired")

    def cancel_asks_of(self, jid):
        for r in self.q("SELECT id FROM asks WHERE status='pending' AND job_id=?", (jid,)):
            self.decide(r["id"], False, status="expired")

    # ---- 사용 기록
    def add_run(self, job_id, kind, started, u, engine=None, model=None):
        self.x("INSERT INTO runs(job_id,kind,started,finished,input_tokens,output_tokens,cache_read,cache_write,cost,duration_ms,turns,gemini,ok,engine,model) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
               (job_id, kind, started, time.time(), u.get("input_tokens", 0), u.get("output_tokens", 0),
                u.get("cache_read", 0), u.get("cache_write", 0), u.get("cost", 0) or 0,
                u.get("duration_ms", 0), u.get("turns", 0), u.get("gemini", 0), 1 if u.get("ok") else 0, engine, model or None))

    @staticmethod
    def _same_ai_label(a, b):
        a = str(a or "").strip().lower()
        b = str(b or "").strip().lower()
        if not a or not b:
            return True
        def _k(x):
            if "claude" in x or "클로드" in x:
                return "claude"
            if "gemini" in x or "제미나이" in x:
                return "gemini"
            if "gpt" in x or "openai" in x or "codex" in x:
                return "gpt"
            return x
        return _k(a) == _k(b)

    @classmethod
    def _fill_step_meta(cls, steps, pick):
        """plopfix-316: 개별 단계에 모델·노력이 비어 있으면(보통 일·기존 일) 같은 AI 의 pick 정보를 채워 내려준다."""
        if not isinstance(steps, list) or not isinstance(pick, dict):
            return steps
        meta = {k: pick[k] for k in ("engine", "model", "model_label", "effort", "effort_label") if pick.get(k)}
        if not meta:
            return steps
        out = []
        for p in steps:
            if not isinstance(p, dict):
                out.append(p)
                continue
            if p.get("job_id") is not None or any(p.get(k) for k in ("model", "model_label", "effort", "effort_label")):
                out.append(p)
                continue
            if not cls._same_ai_label(p.get("who"), pick.get("label") or pick.get("engine")):
                out.append(p)
                continue
            row = dict(p)
            row.update(meta)
            out.append(row)
        return out

    # ---- 화면용 상태
    def job_public(self, j, tproj=None):
        d = {"id": j["id"], "raw": j["raw"], "title": j["title"], "cat": j["cat"], "step": j["step"],
             "status": j.get("status") or "",
             "plan": j["plan"] if isinstance(j["plan"], list) else json.loads(j["plan"] or "[]")}
        if j.get("kind") == "project":   # 미션으로 나눈 일 (v1.11): 단계 목록이 곧 미션 목록이다. 예전 화면도 그대로 보인다.
            d["kind"] = "project"
            ms = self.missions_public(j["id"])
            if ms:
                d["missions"] = ms
                one = [m for m in ms if m["kind"] == "mission"]
                kid = next((k for k in self.children(j["id"]) if k["id"] == one[0]["id"]), None) if len(one) == 1 else None

                def _mstep(m, st_val, default_who):
                    row = {"t": m["title"], "who": m.get("who", default_who), "s": st_val,
                           "job_id": m["id"], "editable": bool(m.get("editable"))}
                    for mk in ("engine", "model", "model_label", "effort", "effort_label", "want"):
                        if m.get(mk):
                            row[mk] = m[mk]
                    return row

                if j.get("followup"):   # 끝난 뒤 이어서 시킨 말을 하는 중이면 그 일의 단계를 보인다
                    pass
                elif kid:   # 나누지 않고 검토만 붙인 일: 그 일의 단계를 그대로 보이고 검토를 한 줄 더한다
                    d["plan"] = self._fill_step_meta(list(kid["plan"]), _pick(kid.get("pick"))) + [_mstep(m, m["s"] if m["s"] != "f" else "w", "다른 AI") for m in ms if m["kind"] == "review"]
                else:
                    d["plan"] = [_mstep(m, m["s"] if m["s"] != "f" else "c", "AI") for m in ms]
                if kid and not j.get("pick"):   # 누가 맡았는지는 그 일 하나의 것을 그대로 보인다
                    j = dict(j, pick=kid["pick"], engine=j.get("engine") or kid.get("engine"),
                             want=j.get("want") or kid.get("want"), effort=j.get("effort") or kid.get("effort"))
                if any(m.get("waiting") for m in ms):
                    d["waiting"] = True
            try:   # 함께 논의한 기록: plan(계획을 함께 본 AI 와 고친 것), review(결과를 검토한 AI, 통과했는지, 고칠 것, 고쳤는지)
                c = json.loads(j.get("council") or "{}")
            except ValueError:
                c = {}
            if c:
                d["council"] = c
        if j.get("status") in ("planning", "queued", "running") and j.get("followup") and d["plan"] and all(p.get("s") == "d" for p in d["plan"]):
            # plopfix-315: 이어하기 중인 일이 모두 체크('d')로만 보이지 않게 새 이어하기 단계를 붙여 내려준다
            plan_fu = self.append_followup_plan(dict(j, plan=d["plan"]), text=j.get("followup"))
            if j.get("status") == "running" and plan_fu and plan_fu[-1].get("s") == "w":
                plan_fu[-1]["s"] = "c"
            d["plan"] = plan_fu
        if j.get("topic"):
            d["topic"] = j["topic"]   # plopfix-88: 묶어 보일 주제
        if tproj is None and j.get("id") is not None:
            try:
                tr = self.q("SELECT t.project FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=? AND t.state!='hidden' LIMIT 1", (j["id"],))
                if tr:
                    if tr[0]["project"]:
                        d["topic"] = tr[0]["project"]
                    else:
                        d.pop("topic", None)
            except sqlite3.OperationalError:
                pass
        elif tproj is not None and j.get("id") in tproj:
            if tproj[j["id"]]:
                d["topic"] = tproj[j["id"]]
            else:
                d.pop("topic", None)
        if j.get("status") == "running":   # plopcheck-1201: 지금 하는 것 한 줄 (화면 "작업" 대신)
            try:
                import dispatch
                p = dispatch.job_process(j, n=1)
                if p:
                    d["now"] = p[-1]
            except Exception as _oops_e:
                oops.note(_oops_e)
        rep = _report_full(j.get("report"))
        if rep:
            d["report"] = rep   # 1.15 열어 보기: 근거·AI 가 마지막에 한 말(한국어)까지
        if j.get("engine"):
            d["engine"] = j["engine"]
        if j.get("want"):
            d["want"] = j["want"]
        if j.get("effort"):
            d["effort"] = j["effort"]
        ho = _pick(j.get("handoff"))
        if ho:
            d["handoff"] = ho   # handoff-1203 끊겨서 다른 AI 가 넘김 파일로 이어받은 기록
        pick = _pick(j.get("pick"))
        if pick:  # 이 일을 맡은(맡을) AI 와 그 까닭 한 줄 (v1.9) + 모델·노력 (1.16.3, plopfix-317)
            d["pick"] = {k: pick[k] for k in ("engine", "label", "why", "by", "need", "model", "model_label", "effort", "effort_label", "effort_step", "effort_of") if pick.get(k) is not None}
            if d.get("plan"):
                d["plan"] = self._fill_step_meta(d["plan"], pick)
        if j["summary"] or j["path"]:
            d["result"] = {"summary": j["summary"] or "", "path": j["path"]}
        if j.get("rate"):
            d["rate"] = j["rate"]
        if j.get("est"):   # 시작 전 어림: 걸릴 시간과 사용 한도 (estimate.py)
            try:
                d["estimate"] = {k: v for k, v in json.loads(j["est"]).items() if k != "at" and v is not None}
            except (ValueError, TypeError, AttributeError):
                pass
        if j["status"] == "failed":
            d["failed"] = True
            d["error"] = j["error"] or "문제가 생겨 멈췄어요."
        return d

    def job_step_details(self, j, pub_plan=None):
        """plopfix-319: 일 상세 화면의 단계 체크 목록을 펼쳤을 때 보여 줄 단계별 상세 내용과 통합 기록을 만든다.
        일반 일은 단계 인덱스별 notes 를 모으고, 프로젝트 일은 자식 미션·검토의 notes·요약·설명·오류·세부 단계까지 해당 단계에 매핑한다."""
        plan = list(pub_plan if pub_plan is not None else (self.job_public(j).get("plan") or []))
        if not plan:
            return [], list(j.get("notes") or [])

        try:
            import dispatch as _disp
        except Exception:
            _disp = None

        def _proc_last(job_row):
            if not _disp or not job_row:
                return ""
            try:
                p = _disp.job_process(job_row, n=1)
                return p[-1] if p else ""
            except Exception:
                return ""

        def _trim_body(body, parent_raw):
            b = str(body or "").strip()
            if not b:
                return ""
            for tag in ("[플롭 고치기]", "[바뀐 요청]"):
                if b.startswith(tag):
                    b = b[len(tag):].strip()
            if " ".join(b.split()) == " ".join(str(parent_raw or "").split()):
                return ""
            b = b.split("\n\n[첨부]")[0].split("\n\n[붙임")[0].strip()
            lines = [ln.strip() for ln in b.splitlines() if ln.strip() and not ln.strip().startswith("[")]
            if not lines:
                return ""
            out = " ".join(lines)
            return out if len(out) <= 220 else out[:218].rstrip() + "…"

        def _cur_of(pl):
            for idx, p in enumerate(pl):
                if isinstance(p, dict) and p.get("s") == "c":
                    return idx
            for idx, p in enumerate(pl):
                if isinstance(p, dict) and (p.get("s") or "w") == "w":
                    return idx
            return max(0, len(pl) - 1)

        cur_idx = _cur_of(plan)
        slots = [{"index": i, "notes": []} for i in range(len(plan))]
        seen_keys = [set() for _ in range(len(plan))]

        def _add_note(idx, at_val, text_val):
            t = str(text_val or "").strip()
            if not t or not (0 <= idx < len(slots)):
                return
            key = (int(at_val) if isinstance(at_val, (int, float)) else str(at_val or ""), t)
            if key in seen_keys[idx]:
                return
            seen_keys[idx].add(key)
            slots[idx]["notes"].append({"at": at_val, "t": t, "step": idx})

        def _notes_of(row):
            raw_n = (row or {}).get("notes")
            if isinstance(raw_n, list):
                return raw_n
            if isinstance(raw_n, str) and raw_n.strip():
                try:
                    v = json.loads(raw_n)
                    return v if isinstance(v, list) else []
                except ValueError:
                    return []
            return []

        def _attach_child(idx, c, include_body=True):
            if not c or not (0 <= idx < len(slots)):
                return
            sl = slots[idx]
            for n in _notes_of(c):
                if isinstance(n, dict):
                    _add_note(idx, n.get("at"), n.get("t"))
            if c.get("summary") and not sl.get("summary"):
                sl["summary"] = str(c["summary"]).strip()
            if c.get("status") == "failed" and c.get("error") and not sl.get("error"):
                sl["error"] = str(c["error"]).strip()
            if include_body and not sl.get("body"):
                bd = _trim_body(c.get("body"), j.get("raw"))
                if bd:
                    sl["body"] = bd
            cplan = c.get("plan") or []
            if cplan and not sl.get("substeps"):
                subs = [{"t": str(sp.get("t") or "").strip(), "s": sp.get("s") or "w"}
                        for sp in cplan if isinstance(sp, dict) and str(sp.get("t") or "").strip()]
                if subs:
                    sl["substeps"] = subs
            if c.get("status") == "running" and not sl.get("now"):
                nw = _proc_last(c)
                if nw:
                    sl["now"] = nw

        is_project = j.get("kind") == "project"
        if is_project:
            children = self.children(j["id"])
            by_id = {c["id"]: c for c in children}
            ms = self.missions_public(j["id"])
            one = [m for m in ms if m["kind"] == "mission"]
            kid = by_id.get(one[0]["id"]) if len(one) == 1 else None
            try:
                council = json.loads(j.get("council") or "{}")
            except (ValueError, TypeError):
                council = {}

            if not j.get("followup") and kid:
                kplan = kid.get("plan") or []
                klen = min(len(kplan), len(plan))
                kcur = _cur_of(kplan) if kplan else 0
                for n in _notes_of(kid):
                    if not isinstance(n, dict):
                        continue
                    ns = n.get("step")
                    target = ns if isinstance(ns, int) and 0 <= ns < klen else (kcur if klen > 0 else cur_idx)
                    _add_note(target, n.get("at"), n.get("t"))
                if kid.get("status") == "running" and 0 <= kcur < klen:
                    nw = _proc_last(kid)
                    if nw:
                        slots[kcur]["now"] = nw
                if kid.get("status") == "failed" and kid.get("error") and 0 <= kcur < klen:
                    slots[kcur]["error"] = str(kid["error"]).strip()
                for idx, p in enumerate(plan):
                    cid = p.get("job_id")
                    if cid and cid in by_id:
                        c = by_id[cid]
                        _attach_child(idx, c, include_body=(c.get("kind") != "review"))
                        if c.get("kind") == "review" and not slots[idx].get("summary"):
                            rv = council.get("review") if isinstance(council, dict) else None
                            if isinstance(rv, dict) and rv.get("by"):
                                ok = rv.get("ok")
                                verdict = "통과" if ok is True else ("고칠 점을 찾아 반영했어요" if rv.get("fixed") else ("검토를 마쳤어요" if ok is None else "고칠 점을 찾았어요"))
                                slots[idx]["summary"] = "%s 검토: %s" % (rv.get("by"), verdict)
            else:
                for idx, p in enumerate(plan):
                    cid = p.get("job_id")
                    if cid and cid in by_id:
                        c = by_id[cid]
                        _attach_child(idx, c, include_body=(c.get("kind") != "review"))

            # 부모 프로젝트 자체에 기록된 notes 도 함께 매핑(검토 관련 문구는 review 단계로 우선 배치)
            rev_idx = next((idx for idx, p in enumerate(plan) if p.get("job_id") in by_id and by_id[p["job_id"]].get("kind") == "review"), None)
            for n in _notes_of(j):
                if not isinstance(n, dict):
                    continue
                t = str(n.get("t") or "").strip()
                ns = n.get("step")
                if isinstance(ns, int) and 0 <= ns < len(plan):
                    target = ns
                elif rev_idx is not None and ("검토" in t):
                    target = rev_idx
                else:
                    target = cur_idx
                _add_note(target, n.get("at"), t)
        else:
            for n in _notes_of(j):
                if not isinstance(n, dict):
                    continue
                ns = n.get("step")
                target = ns if isinstance(ns, int) and 0 <= ns < len(plan) else cur_idx
                _add_note(target, n.get("at"), n.get("t"))
            if j.get("status") == "running" and 0 <= cur_idx < len(slots) and not slots[cur_idx].get("now"):
                nw = _proc_last(j)
                if nw:
                    slots[cur_idx]["now"] = nw
            if j.get("status") == "failed" and j.get("error") and 0 <= cur_idx < len(slots):
                slots[cur_idx]["error"] = str(j["error"]).strip()

        details = []
        merged = []
        for sl in slots:
            sl["notes"].sort(key=lambda x: x.get("at") if isinstance(x.get("at"), (int, float)) else 0)
            merged.extend(sl["notes"])
            item = {"index": sl["index"], "notes": sl["notes"][-40:]}
            for k in ("summary", "error", "body", "now", "substeps"):
                if sl.get(k):
                    item[k] = sl[k]
            details.append(item)

        if is_project:
            merged.sort(key=lambda x: x.get("at") if isinstance(x.get("at"), (int, float)) else 0)
            return details, merged[-150:]
        return details, list(j.get("notes") or [])

    def state(self):
        """화면에 보낼 상태. 조각은 hooks.post(STORE, "state", fn) 으로 칸을 더한다."""
        out = self._state_core()
        if self.hooks["state"]["post"]:
            out = hooks.run_post(self.hooks, "state", out)
        return out

    def _state_core(self):
        now = time.time()
        with self.lock:
            rows = self.q("SELECT * FROM jobs WHERE parent IS NULL AND IFNULL(kind,'')!='quick' AND (status IN ('planning','queued','running','failed') OR (status='done' AND finished>?)) ORDER BY (status='done') DESC, (status='running') DESC, pos", (now - KEEP_DONE_SEC,))
            waiting = set(r["job_id"] for r in self.q("SELECT job_id FROM asks WHERE status='pending' AND blocking=1"))
            tproj = {}   # plopfix-311: 열린 줄에 속한 일은 그 줄의 project 를 topic 으로 내려 스레드와 작업중 표시가 절대 어긋나지 않게 한다
            try:
                for tr in self.q("SELECT i.ref, t.project FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND t.state!='hidden'"):
                    tproj[tr["ref"]] = tr["project"] or None
            except sqlite3.OperationalError:
                pass
            try:
                import dispatch as _disp_mod
            except Exception:
                _disp_mod = None
            jobs = []
            for r in rows:
                d = self.job_public(dict(r), tproj=tproj)
                if r["id"] not in tproj and d.get("topic") and _disp_mod:
                    try:   # plopfix-312: 아직 줄에 붙기 전(planning)에도 후보·별칭 이름으로 새지 않게 정규 프로젝트로 맞춤
                        p = _disp_mod.project_row(self, d["topic"])
                        if p and p.get("state") == "on":
                            d["topic"] = p["name"]
                        elif p and p.get("state") == "maybe":
                            d.pop("topic", None)
                    except Exception as _oops_e:
                        oops.note(_oops_e)
                if r["id"] in waiting:
                    d["waiting"] = True
                jobs.append(d)
            asks = []
            for a in self.q("SELECT * FROM asks WHERE status='pending' ORDER BY id"):
                if not a["blocking"] and a["expires"] and now >= a["expires"]:
                    continue   # 묻던 밖 세션이 사라진 카드 (곧 정리된다)
                d = {"id": a["id"], "kind": a["kind"], "title": a["title"], "what": a["what"], "from": a["frm"]}
                if a["mac"]:
                    d["mac"] = True
                if a["sig"]:
                    d["remember"] = True  # 허락하면 같은 종류는 다음부터 묻지 않음
                if a["cat"]:
                    d["cat"] = a["cat"]   # 허락 설정의 종류 (GET /permissions 의 items[].id)
                    if a["cat"] in CARD_ALWAYS and not a["mac"]:
                        d["can_always"] = True  # 카드에서 "이런 일은 앞으로 묻지 않기"를 보여도 되는 종류 (보내기·설치·작업 폴더 밖 고치기는 설정에서만)
                if a["why"]:
                    d["why"] = a["why"]   # 왜 묻는지 한 줄
                # v1.11.3: 어느 일에서(job), AI 가 적은 까닭(say), 플롭이 읽은 것(does), 허용하면·거절하면(if_yes·if_no), 원래 명령(detail)
                job = self.ask_job(a["job_id"])
                if job:
                    d["job"] = job
                try:
                    more = json.loads(a["more"]) if a["more"] else None
                except (ValueError, TypeError):
                    more = None
                if isinstance(more, dict):
                    for k in ("say", "does", "if_yes", "if_no", "detail"):
                        if more.get(k):
                            d[k] = more[k]
                    if more.get("brief"):   # brief-523 시작 전 브리프: 다섯 줄(brief)·가까움/곁가지(side)·단추 이름(yes_label·no_label)
                        try:
                            import brief as _brief
                            d.update(_brief.public(more))
                        except Exception as _oops_e:
                            oops.note(_oops_e)
                    src = more.get("src")
                    if isinstance(src, dict):   # v1.11.6: 플롭 밖에서 도는 AI 세션이 묻는 카드. 늘 직접 정한다.
                        d["src"] = {k: src[k] for k in ("app", "label", "where", "cwd", "mode") if src.get(k)}
                        d.pop("can_always", None)
                        d.pop("remember", None)
                        if src.get("until"):
                            d["left_min"] = max(0, int((float(src["until"]) - now) // 60))
                if a["expires"] and "src" not in d:
                    d["left_min"] = max(0, int((a["expires"] - now) // 60))  # 이만큼 지나면 답이 없는 것으로 치고 넘어감
                asks.append(d)
            done = []
            for r in self.q("SELECT d.*, j.pick jpick, j.rate jrate, j.report jreport, j.handoff jhandoff FROM done d LEFT JOIN jobs j ON j.id=d.job_id ORDER BY d.at DESC LIMIT 30"):
                t = datetime.fromtimestamp(r["at"])
                d = {"title": r["title"], "at": t.strftime("%H:%M"), "day": t.strftime("%Y-%m-%d"), "cat": r["cat"]}
                if r["job_id"]:
                    d["id"] = r["job_id"]
                if r["path"]:
                    d["path"] = r["path"]
                if r["summary"]:
                    d["summary"] = r["summary"]
                pick = _pick(r["jpick"])
                if pick:
                    d["pick"] = {k: pick[k] for k in ("engine", "label", "why", "model", "model_label", "effort", "effort_label", "effort_step", "effort_of") if pick.get(k) is not None}
                if r["jrate"]:
                    d["rate"] = r["jrate"]   # 좋아요 1 · 별로 -1 (v1.10)
                if r["job_id"] and r["job_id"] in tproj:
                    if tproj[r["job_id"]]:
                        d["topic"] = tproj[r["job_id"]]
                elif r["topic"]:
                    d["topic"] = r["topic"]   # plopfix-88
                if r["fresh"]:
                    d["fresh"] = True   # plopfix-196: 아직 열어 보지 않았다

                rep = _report_card(r["jreport"])
                if rep:
                    d["report"] = rep   # 1.15 끝남 카드: 한 일 한 문장 + 전과 후
                if r["job_id"]:
                    try:   # super-1210 슈퍼권한을 쓴 횟수 (끝난 일 줄의 표시. 쓴 곳 목록은 GET /jobs/:id 의 job.super)
                        import superpower
                        su = superpower.used(r["job_id"])
                        if su:
                            d["super"] = su
                    except Exception as _oops_e:
                        oops.note(_oops_e)
                done.append(d)
            usage = self.usage_fn(self) if self.usage_fn else {"week": None, "five": None, "gemini": 0, "days": self.done_days()}
            talk = self.talk_list()
            out = {"jobs": jobs, "asks": asks, "done": done, "usage": usage, "talk": talk,
                   "mine": self.mine_list(), "worker": "idle",
                   "msgs": self.msg_list(), "agents": self.agent_list(), "today": self.today_get(), "feedback": self.feedback_list(limit=20)}
        if self.worker_fn:
            try:
                out["worker"] = self.worker_fn()
            except Exception as _oops_e:
                oops.note(_oops_e)
        if self.engines_fn:
            try:
                out["engines"] = self.engines_fn()["engines"]
            except Exception as _oops_e:
                oops.note(_oops_e)
        if self.notice_fn:
            try:
                out["notice"] = self.notice_fn()
            except Exception as _oops_e:
                oops.note(_oops_e)
        if self.ram_fn:
            try:
                ram = self.ram_fn()
                if ram:
                    out["ram"] = ram   # 램이 모자라 새 일을 늦추는 중 (v1.11.4). 여유로우면 이 항목이 없다
            except Exception as _oops_e:
                oops.note(_oops_e)
        if self.wait_fn:
            try:
                waits = self.wait_fn() or {}
                for d in out["jobs"]:
                    if d.get("status") == "queued" and waits.get(d["id"]):
                        d["wait_why"] = waits[d["id"]]
            except Exception as _oops_e:
                oops.note(_oops_e)
        return out

    def done_days(self, n=7):
        today = datetime.now().date()
        out = []
        for i in range(n - 1, -1, -1):
            d = today - timedelta(days=i)
            a = datetime(d.year, d.month, d.day).timestamp()
            out.append(self.q("SELECT COUNT(*) c FROM done WHERE at>=? AND at<?", (a, a + 86400))[0]["c"])
        return out

    # ---- 메신저: 에이전트가 보내고, 사용자가 답한다
    def agent_touch(self, agent, label=None):
        label = _voiced(label, polite=False) if label else label   # voice-1203
        now = time.time()
        with self.lock:
            if self.q("SELECT id FROM agents WHERE id=?", (agent,)):
                if label:
                    self.x("UPDATE agents SET label=?, seen=? WHERE id=?", (label, now, agent))
                else:
                    self.x("UPDATE agents SET seen=? WHERE id=?", (now, agent))
            else:
                self.x("INSERT INTO agents(id,label,seen,created) VALUES(?,?,?,?)", (agent, label or agent, now, now))

    def agent_set(self, agent, **f):
        self.agent_touch(agent)
        if "commands" in f:
            f["commands"] = json.dumps(f["commands"], ensure_ascii=False)
        self.x("UPDATE agents SET %s WHERE id=?" % ",".join("%s=?" % k for k in f), tuple(f.values()) + (agent,))
        self.changed()

    def msg_send(self, agent, text, kind="info", options=None, wait=False, ttl=None, label=None, reply_to=None, card=None, quiet=False,
                 level=None, nid=None, open=None):
        """에이전트 → 사용자. wait 면 답을 기다리는 말(물음). card 는 글 대신 그릴 카드(card.clean_card 를 거친 것),
        quiet 은 정해진 보고라 바깥 알림(소리) 없이 화면의 '조용히 온 보고'에 모인다.
        플롭-246: level 은 알림 등급(없으면 msg_level 이 정함), nid 는 같은 알림을 바꿔 쓸 이름, open 은 알림을 누르면 갈 곳."""
        text = _voiced(text, polite=agent in _POLITE_AGENTS)   # voice-1203
        label = _voiced(label, polite=False) if label else label
        self.agent_touch(agent, label)
        now = time.time()
        waiting = bool(wait) or kind == "ask"
        quiet = bool(quiet) and not waiting
        mid = self.x("INSERT INTO msgs(agent,dir,kind,text,options,reply_to,status,at,expires,card,quiet,level,nid) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
                     (agent, "in", kind, text, json.dumps(options, ensure_ascii=False) if options else None, reply_to,
                      "waiting" if waiting else "", now, now + ttl if ttl else None,
                      json.dumps(card, ensure_ascii=False) if card else None, 1 if quiet else 0, level, nid))
        self.x("UPDATE agents SET typing=0 WHERE id=?", (agent,))
        m = self.msg_public(self.q("SELECT * FROM msgs WHERE id=?", (mid,))[0])
        self.emit("msg", m)
        self.changed()
        if not quiet:
            self.notify("msg", self.agent_label(agent), text, {"id": mid, "agent": agent, "kind": kind, "waiting": waiting,
                                                               "level": m["level"], "nid": m["nid"], "rewrite": bool(nid),
                                                               "open": open or "agent:%s" % agent})
        return mid

    def msg_reply(self, agent, text, reply_to=None, option=None):
        """사용자 → 에이전트. reply_to 가 기다리던 물음이면 답한 것으로 표시한다. 없는 에이전트면 None."""
        with self.cond:
            if not self.q("SELECT id FROM agents WHERE id=?", (agent,)):
                return None
            if reply_to:
                r = self.q("SELECT * FROM msgs WHERE id=? AND agent=? AND dir='in'", (reply_to, agent))
                if not r:
                    return None
                if r[0]["status"] == "waiting":
                    self.x("UPDATE msgs SET status='answered' WHERE id=?", (reply_to,))
                    self.notify("clear", "", "", {"nids": ["msg-%d" % int(reply_to)]})   # 플롭-246
            mid = self.x("INSERT INTO msgs(agent,dir,kind,text,options,reply_to,status,at,read) VALUES(?,?,?,?,?,?,?,?,1)",
                         (agent, "out", "reply" if reply_to else "say", text, json.dumps(option, ensure_ascii=False) if option is not None else None,
                          reply_to, "", time.time()))
            self.x("UPDATE msgs SET read=1 WHERE agent=? AND dir='in'", (agent,))
            self.cond.notify_all()
        self.emit("msg", self.msg_public(self.q("SELECT * FROM msgs WHERE id=?", (mid,))[0]))
        self.changed()
        return mid

    def msg_answer(self, mid, seconds=0):
        """물음 mid 의 답을 돌려준다. {status: pending|answered|expired|none, text, option, id}. seconds 동안 기다릴 수 있다."""
        end = time.time() + seconds
        with self.cond:
            while True:
                r = self.q("SELECT * FROM msgs WHERE id=? AND dir='in'", (mid,))
                if not r:
                    return {"status": "none"}
                m = r[0]
                a = self.q("SELECT * FROM msgs WHERE reply_to=? AND dir='out' ORDER BY id LIMIT 1", (mid,))
                if a:
                    return {"status": "answered", "id": a[0]["id"], "text": a[0]["text"],
                            "option": json.loads(a[0]["options"]) if a[0]["options"] else None}
                now = time.time()
                if m["status"] == "expired" or (m["expires"] and now >= m["expires"]):
                    if m["status"] != "expired":
                        self.x("UPDATE msgs SET status='expired' WHERE id=?", (mid,))
                        self.changed()
                    return {"status": "expired"}
                left = min(end, m["expires"] or end) - now
                if left <= 0:
                    return {"status": "pending"}
                self.cond.wait(min(left, 5))

    def msg_inbox(self, agent, after=0, seconds=0):
        """사용자가 이 에이전트에게 쓴 말들 (id > after). 없으면 seconds 동안 기다린다. 텔레그램의 getUpdates 와 같은 구실."""
        self.agent_touch(agent)
        end = time.time() + seconds
        with self.cond:
            top = self.q("SELECT COALESCE(MAX(id),0) m FROM msgs")[0]["m"]
            if after > top:  # 다른 메신저에서 쓰던 큰 번호가 넘어온 경우: 지금부터 받는다
                after = top
            while True:
                rows = self.q("SELECT * FROM msgs WHERE agent=? AND dir='out' AND id>? ORDER BY id LIMIT 50", (agent, after))
                left = end - time.time()
                if rows or left <= 0:
                    return [{"id": r["id"], "text": r["text"], "reply_to": r["reply_to"], "at": r["at"],
                             "option": json.loads(r["options"]) if r["options"] else None} for r in rows]
                self.cond.wait(min(left, 5))

    def msg_read(self, agent=None):
        if agent:
            self.x("UPDATE msgs SET read=1 WHERE agent=? AND dir='in' AND read=0", (agent,))
        else:
            self.x("UPDATE msgs SET read=1 WHERE dir='in' AND read=0")
        self.changed()

    def expire_msgs(self):
        now = time.time()
        n = self.q("SELECT COUNT(*) c FROM msgs WHERE status='waiting' AND expires IS NOT NULL AND expires<?", (now,))[0]["c"]
        if n:
            self.x("UPDATE msgs SET status='expired' WHERE status='waiting' AND expires IS NOT NULL AND expires<?", (now,))
            self.changed()

    def agent_label(self, agent):
        r = self.q("SELECT label FROM agents WHERE id=?", (agent,))
        return (r[0]["label"] if r else None) or agent

    def msg_public(self, r):
        t = datetime.fromtimestamp(r["at"])
        d = {"id": r["id"], "agent": r["agent"], "from": "agent" if r["dir"] == "in" else "me", "kind": r["kind"],
             "text": r["text"], "at": t.strftime("%H:%M"), "day": t.strftime("%Y-%m-%d")}
        if r["options"] and r["dir"] == "in":
            d["options"] = json.loads(r["options"])
        if r["reply_to"]:
            d["reply_to"] = r["reply_to"]
        if r["status"] == "waiting":
            d["waiting"] = True
        elif r["status"]:
            d["status"] = r["status"]
        if r["dir"] == "in" and not r["read"]:
            d["unread"] = True
        keys = r.keys()
        if "card" in keys and r["card"]:
            try:
                d["card"] = json.loads(r["card"])
            except (ValueError, TypeError):
                pass
        if "quiet" in keys and r["quiet"]:
            d["quiet"] = True
        if r["dir"] == "in":   # 플롭-246: 알림 등급과 알림 이름. 앱·웹이 이 값으로 띄우는 방식을 고른다
            d["level"] = msg_level(r["kind"], r["status"] == "waiting", d.get("quiet"), r["level"] if "level" in keys else None)
            d["nid"] = (r["nid"] if "nid" in keys else None) or "msg-%d" % r["id"]
        return d

    # ---- 오늘 자료: 에이전트마다 하루 한 덩어리 (card.clean_today 를 거친 것). 같은 날 다시 보내면 바뀐다.
    def today_put(self, agent, day, data, label=None):
        self.agent_touch(agent, label)
        self.x("INSERT OR REPLACE INTO today(agent,day,data,at) VALUES(?,?,?,?)", (agent, day, json.dumps(data, ensure_ascii=False), time.time()))
        self.x("DELETE FROM today WHERE day<?", (datetime.fromtimestamp(time.time() - 8 * 86400).strftime("%Y-%m-%d"),))
        self.emit("today", {"agent": agent, "day": day})
        self.changed()

    def today_get(self, day=None):
        day = day or datetime.now().strftime("%Y-%m-%d")
        out = []
        for r in self.q("SELECT * FROM today WHERE day=? ORDER BY agent", (day,)):
            try:
                d = json.loads(r["data"])
            except (ValueError, TypeError):
                continue
            d = dict(d, agent=r["agent"], label=self.agent_label(r["agent"]), at=datetime.fromtimestamp(r["at"]).strftime("%H:%M"))
            out.append(d)
        return {"day": day, "agents": out}

    def msg_list(self, n=60, agent=None):
        if agent:
            rows = self.q("SELECT * FROM msgs WHERE agent=? ORDER BY id DESC LIMIT ?", (agent, n))
        else:
            rows = self.q("SELECT * FROM msgs ORDER BY id DESC LIMIT ?", (n,))
        return [self.msg_public(r) for r in reversed(rows)]

    def agent_list(self):
        now = time.time()
        out = []
        for a in self.q("SELECT * FROM agents ORDER BY created"):
            c = self.q("SELECT COALESCE(SUM(read=0),0) u, COALESCE(SUM(status='waiting'),0) w, MAX(at) last FROM msgs WHERE agent=? AND dir='in'", (a["id"],))[0]
            d = {"id": a["id"], "label": a["label"] or a["id"], "unread": c["u"] or 0, "waiting": c["w"] or 0,
                 "online": bool(a["seen"] and now - a["seen"] < 120)}
            if c["last"]:
                d["last"] = datetime.fromtimestamp(c["last"]).strftime("%Y-%m-%d %H:%M")
            if a["commands"]:
                d["commands"] = json.loads(a["commands"])
            if a["typing"] and a["typing"] > now:
                d["typing"] = True
            out.append(d)
        return out
