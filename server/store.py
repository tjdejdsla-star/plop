# -*- coding: utf-8 -*-
"""플롭 상태 저장소 (SQLite). 서버를 껐다 켜도 남는다."""
from __future__ import annotations
from contextlib import suppress
import app_receipts
import dbmemo
import request_scope
import once
import oops  # c1-1210
import codex_display
import json, os, re, sqlite3, threading, time
import hooks
import notifkey
from resultguard import ResultGuard
from datetime import datetime, timedelta
import faulthandler, sys
import config, i18n, rules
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
# 참고(검사는 안 함): 확인 카드 asks.status, 확인할 것 mine.status, 예약 sched.status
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
-- State and thread lookups read a small, id-ordered set many times per refresh.
CREATE INDEX IF NOT EXISTS asks_pending ON asks(status) WHERE status='pending';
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
CREATE TABLE IF NOT EXISTS tool_calls(
  id INTEGER PRIMARY KEY AUTOINCREMENT, job_id INTEGER, step_idx INTEGER, step_title TEXT,
  engine TEXT, model TEXT, call_id TEXT, tool TEXT, input TEXT, file_path TEXT,
  ok INTEGER, result TEXT, started REAL, finished REAL, duration_ms INTEGER DEFAULT 0);
CREATE INDEX IF NOT EXISTS tool_calls_job ON tool_calls(job_id, id);
CREATE INDEX IF NOT EXISTS tool_calls_started ON tool_calls(started);
CREATE TABLE IF NOT EXISTS finish_log(job_id INTEGER, n INTEGER, at REAL, data TEXT, PRIMARY KEY(job_id, n));
"""

_TRACE_SECRET_KEY = re.compile(r"(?i)(?:api[_-]?key|token|secret|password|passwd|authorization|cookie|private[_-]?key|credential|session[_-]?key)")
_TRACE_NAMED = (r"(?i:[\"\']?(?:api[_-]?key|access[_-]?token|refresh[_-]?token|plop[_-]?token|hub[_-]?token|secret[_-]?access[_-]?key|token|secret|password|passwd"
                r"|authorization|cookie|private[_-]?key)[\"\']?\s*[=:]\s*[\"\']?)")
_TRACE_SECRET_RE = re.compile(
    r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z0-9 ]*PRIVATE KEY-----"
    r"|sk-(?:ant-|proj-)?[A-Za-z0-9_\-]{12,}"
    r"|gh[pousr]_[A-Za-z0-9]{20,}"
    r"|AIza[0-9A-Za-z_\-]{20,}"
    r"|xox[abpr]-[A-Za-z0-9\-]{10,}"
    r"|eyJ[A-Za-z0-9_\-]{8,}\.eyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}"
    r"|(?i:(?:bearer|basic)\s+)[A-Za-z0-9._\-+/=]{12,}"
    r"|" + _TRACE_NAMED + r"(?i:(?:bearer|basic|digest|token)\s+)?[^\s\"',;}{]{6,}"   # Authorization: Bearer 열쇠 — 'Bearer' 가 아니라 그 뒤를 가린다
)
_TRACE_KEEP = re.compile(r"(?i:(?:bearer|basic)\s+)|" + _TRACE_NAMED)


def scrub_trace(s, limit=0):
    """도구 호출 로그(plopfix-659): API 키·토큰·비밀번호·개인키를 가리고 길이를 자른다."""
    text = str(s or "")
    if not text:
        return ""
    def _mask(m):
        eq = _TRACE_KEEP.match(m.group(0))
        return (eq.group(0) + "[가림]") if eq else "[가림]"
    cleaned = _TRACE_SECRET_RE.sub(_mask, text)
    if limit and len(cleaned) > limit:
        return cleaned[:limit - 1].rstrip() + "…"
    return cleaned


def _scrub_obj(obj, depth=0):
    if depth > 3:
        return "…"
    if isinstance(obj, dict):
        out = {}
        for k, v in list(obj.items())[:20]:
            ks = str(k)
            if _TRACE_SECRET_KEY.search(ks):
                out[ks] = "[가림]"
            else:
                out[ks] = _scrub_obj(v, depth + 1)
        return out
    if isinstance(obj, list):
        return [_scrub_obj(x, depth + 1) for x in obj[:10]]
    if isinstance(obj, str):
        return scrub_trace(obj, 300)
    return obj


def _tool_file_path(tool_input):
    if not isinstance(tool_input, dict):
        return ""
    for k in ("file_path", "path", "notebook_path", "target_file", "TargetFile", "AbsolutePath", "Path"):
        v = tool_input.get(k)
        if isinstance(v, str) and v.strip():
            return scrub_trace(v.strip(), 300)
    changes = tool_input.get("changes")
    if isinstance(changes, list):
        for ch in changes:
            if isinstance(ch, dict) and ch.get("path"):
                return scrub_trace(str(ch["path"]).strip(), 300)
    return ""


def tool_brief(tool_name, tool_input, limit=600):
    """도구 입력을 비밀값 가림 처리된 짧은 한 줄 요약으로 만든다."""
    if tool_input is None:
        return ""
    if isinstance(tool_input, str):
        return scrub_trace(" ".join(tool_input.split()), limit)
    if isinstance(tool_input, dict):
        safe = _scrub_obj(tool_input)
        for k in ("command", "CommandLine", "file_path", "path", "Path", "notebook_path", "url", "Url", "query", "Query", "pattern", "description"):
            v = safe.get(k)
            if isinstance(v, str) and v.strip():
                return scrub_trace(" ".join(v.split()), limit)
        if isinstance(safe.get("changes"), list) and safe["changes"]:
            paths = [str(x.get("path") or "") for x in safe["changes"] if isinstance(x, dict) and x.get("path")]
            if paths:
                return scrub_trace(", ".join(paths[:6]), limit)
        try:
            raw = json.dumps(safe, ensure_ascii=False, separators=(",", ":"))
        except (TypeError, ValueError):
            raw = str(safe)
        return scrub_trace(raw, limit)
    return scrub_trace(str(tool_input), limit)

# 나중에 더해진 열. 옛 저장소를 열 때 없으면 붙인다.
CARD_ALWAYS = {"read_out", "write_shop", "write_work", "command", "web", "tools", "apps"}
ADDED = [("talk", "many", "TEXT"), ("jobs", "est", "TEXT"),  # 같이 묻기·어림: talk.many = 나란히 보일 답의 묶음 {id, n, of, label, picked?}, jobs.est = 시작 전 어림 (askmany.py, estimate.py)
         ("mine", "job_id", "INTEGER"), ("mine", "note", "TEXT"), ("mine", "due", "TEXT"), ("mine", "kind", "TEXT"), ("mine", "detail", "TEXT"), ("asks", "sig", "TEXT"), ("asks", "cat", "TEXT"), ("asks", "why", "TEXT"), ("jobs", "engine", "TEXT"), ("jobs", "model", "TEXT"), ("jobs", "size", "TEXT"), ("jobs", "want", "TEXT"),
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
         ("jobs", "handoff", "TEXT"),
         # 멈춰 둔 까닭 {why, at, until, …} (jobctl), 완주의 지금 모습 {ok, all, …} (finish). 완주의 기록은 finish_log 에 한 줄씩
         ("jobs", "hold", "TEXT"), ("jobs", "finish", "TEXT"),
         # 대화 AI 가 넘긴 일: entries.text 는 사용자가 쓴 글 그대로, sense 는 그 글을 앞 대화까지 읽고 넘긴 줄들(한 줄에 일 하나)
         ("entries", "sense", "TEXT")]

# 큰 표(jobs·asks·runs·msgs)를 처음부터 끝까지 훑던 물음의 길. 메모리가 모자랄 때 이 훑기가 몇 초씩 자물쇠를 쥐었다
INDEXES = """
CREATE INDEX IF NOT EXISTS jobs_status ON jobs(status, finished);
CREATE INDEX IF NOT EXISTS jobs_parent ON jobs(parent) WHERE parent IS NOT NULL;
CREATE INDEX IF NOT EXISTS jobs_entry ON jobs(entry_id);
CREATE INDEX IF NOT EXISTS jobs_created ON jobs(created);
CREATE INDEX IF NOT EXISTS done_at ON done(at);
CREATE INDEX IF NOT EXISTS done_job ON done(job_id);
CREATE INDEX IF NOT EXISTS runs_started ON runs(started);
CREATE INDEX IF NOT EXISTS runs_job ON runs(job_id);
CREATE INDEX IF NOT EXISTS asks_job ON asks(job_id, kind);
CREATE INDEX IF NOT EXISTS marks_job ON marks(job_id);
CREATE INDEX IF NOT EXISTS msgs_reply ON msgs(reply_to) WHERE reply_to IS NOT NULL;
CREATE INDEX IF NOT EXISTS talk_at ON talk(at);
"""

FIX_TOPIC = "플롭 고치기"


NEWS = 6   # 828: 소식 등급. 번호는 순서가 아니라 이름이다(5 조용한 보고보다 덜 중요하다는 뜻이 아님)


def msg_level(kind, waiting, quiet, level=None):
    """플롭-246 알림 등급(설계 플롭-242 1장): 1 답 기다림 · 2 때 됨 · 3 문제 · 4 끝남 · 5 조용한 보고 · 6 소식.
    828: 등급 없이 온 말(아침 소식·안내 같은 info)은 끝남(4)이 아니라 소식(6)이다. 끝남은 report(보고·밖 AI 끝남)만."""
    if waiting:
        return 1
    if level in (1, 2, 3, 4, 5, NEWS):
        return level
    if quiet:
        return 5
    return 3 if kind == "alert" else 4 if kind == "report" else NEWS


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


_TALK_ATT_RE = re.compile(r"(?:^|\r?\n\r?\n?)\[첨부\]\r?\n(- (?:사진: |음성: |문서: |영상[: ])[\s\S]*)$")
_TALK_PIC_RE = re.compile(r"^- 사진: .*?[/\\]첨부[/\\](\d{4}-\d{2}-\d{2})[/\\](\d{6}-\d+(?:-\d+)?\.(?:jpg|png|webp|gif))\s*$", re.M)


def talk_pics(text):
    """[첨부] 덩어리에서 server.save_files 가 저장한 사진만 골라 ["날짜/파일이름", ...] 으로 돌려준다."""
    m = _TALK_ATT_RE.search(str(text or ""))
    return ["%s/%s" % p for p in _TALK_PIC_RE.findall(m.group(1))] if m else []


_VIDEO_LINE = re.compile(
    r"^- 영상[^\r\n]*?[/\\]첨부[/\\](\d{4}-\d{2}-\d{2})[/\\](\d{6}-\d+(?:-\d+)?)"
    r"(?:-영상기록\.md|\.(mp4|mov|m4v))\s*$", re.M)


def talk_videos(raw):
    """같은 말의 기록 번호로만 연결한다. 예전 장면을 재생 가능한 영상으로 표시하지 않는다."""
    videos = []
    for day, stem, ext in _VIDEO_LINE.findall(raw)[:10]:
        base = os.path.join(config.workshop_dir(), "첨부", day, stem)
        url = "/att/%s/%s" % (day, stem)
        frames = [url + "-frame-%d.jpg" % i for i in range(1, 5)
                  if os.path.isfile(base + "-장면-%d.jpg" % i)]
        files = [ext] if ext else ["mp4", "mov", "m4v"]
        playable = [url + "." + e for e in files if os.path.isfile(base + "." + e)]
        if frames or len(playable) == 1:
            videos.append({"frames": frames, "url": playable[0] if len(playable) == 1 else None})
    return videos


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
        d = once.loads(s) if s else None   # fast5-1223 같은 보고를 화면 상태마다 여러 번 풀지 않는다
    except (ValueError, TypeError):
        return None
    if not isinstance(d, dict):
        return None
    out = {k: once.fresh(d[k]) for k in ("head", "changes", "evidence", "missed", "said", "level", "early") if d.get(k)}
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
UNSURE_KIND = "전송 확인"   # 플롭-798: 보내던 중에 꺼진 바깥 행동을 확인하는 카드 (답하기 전까지 그 일은 줄에서 멈춤)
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


class LockedDB:
    """polish3-1210: sqlite 연결 하나를 여러 스레드가 함께 쓰므로, 부를 때마다 store.lock 을 잡고 결과를 다 읽어 돌려준다.
    (조각마다 store.db.execute 를 바로 부르면 다른 스레드의 물음과 섞여 'another row available' 이 나거나 오래 멈췄다.)"""
    def __init__(self, conn, lock):
        object.__setattr__(self, "_c", conn)
        object.__setattr__(self, "_lock", lock)
        object.__setattr__(self, "memo", dbmemo.Memo(conn))   # fast5-1223: 그사이 바뀌지 않은 표의 답은 다시 묻지 않는다

    def execute(self, sql, args=()):
        with self._lock:
            return self.memo.execute(sql, args)

    def executemany(self, sql, seq):
        with self._lock:
            return self.memo.many(sql, seq)

    def executescript(self, script):
        with self._lock:
            return self.memo.script(script)

    def stamp(self):
        """DB 가 바뀌었는지 견줄 값(같으면 그사이 아무도 쓰지 않았다)."""
        with self._lock:
            return self.memo.stamp()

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
        with oops.quiet():
            sys.stderr.write("[plop] 느린 DB %.1f초 %s: %s\n" % (d, threading.current_thread().name, " ".join(str(sql).split())[:160]))


def _lockwatch(store, hold=20, every=600):
    """polish2-1210: DB 자물쇠가 hold 초 넘게 잡혀 있으면 모든 스레드 위치를 server.log 에 남긴다(every 초에 한 번까지).
    지켜보기만 하고 아무것도 바꾸지 않는다. PLOP_LOCKWATCH=0 이면 끈다."""
    if os.environ.get("PLOP_LOCKWATCH") == "0":
        return

    def loop():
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
            with oops.quiet():
                sys.stderr.write("[plop] DB 자물쇠가 %d초 넘게 잡혀 있어요. 모든 스레드 위치:\n" % int(time.time() - t))
                sys.stderr.flush()
                faulthandler.dump_traceback(file=sys.stderr, all_threads=True)

    threading.Thread(target=loop, name="lockwatch", daemon=True).start()


def ask_extra(a, more):
    """확인 카드(asks 한 줄) → 알림에 싣는 것. 처음 뜰 때와 다시 울릴 때(channels/apns.py)가 같은 말과 단추를 쓴다."""
    if isinstance(more, str):
        try:
            more = json.loads(more)
        except ValueError:
            more = None
    more = more if isinstance(more, dict) else {}
    plain = more.get("plain") or {}   # turn-1223 plop 이 읽은 "생기는 일" 한 줄. 받는 사람·제목이 든 줄(shut)은 카드 안에만
    # 플롭-246: 잠금화면·아이폰 푸시에는 명령 원문(what) 대신 쉬운 말(say)만 쓴다
    say = ("" if plain.get("shut") else plain.get("line")) if plain else more.get("say")
    return {"id": a["id"], "kind": a["kind"], "from": a["frm"], "level": 1, "mac": bool(a["mac"]), "open": "ask:%d" % a["id"], "nid": "ask-%d" % a["id"],
            "say": say or "", "two": bool(a["tool_name"] and not (a["sig"] and a["kind"] != "중요한 작업" and not a["mac"]))}   # two: 기억하지 않는 허용이라 '이번만'이 따로 없다


class Store:
    def __init__(self, path: str, owner=False):
        """owner: 서버 자리(lock_server)를 잡은 서버가 만든다는 표시. 서버가 켜져 있는 data 를 다른 프로그램이 열 때는 하던 일을 되돌리지 않는다."""
        os.makedirs(os.path.dirname(path), exist_ok=True)
        self.data_dir = os.path.dirname(os.path.abspath(path))
        self._tool_pruned = 0.0
        fresh = not os.path.exists(path) or not os.path.getsize(path)
        self.db = sqlite3.connect(path, check_same_thread=False, isolation_level=None, cached_statements=400)
        self.db.row_factory = sqlite3.Row
        self.db.execute("PRAGMA journal_mode=WAL")
        self.db.execute("PRAGMA synchronous=NORMAL")   # WAL 에서는 쓸 때마다 디스크를 기다리지 않아도 파일이 깨지지 않는다(정전이면 마지막 몇 초만 되돌아감)
        self.db.execute("PRAGMA cache_size=-16000")    # 기본 2MB 는 jobs 한 번 훑으면 다 갈린다
        self.db.executescript(SCHEMA)
        for table, col, kind in ADDED:
            if col not in [r[1] for r in self.db.execute("PRAGMA table_info(%s)" % table).fetchall()]:
                self.db.execute("ALTER TABLE %s ADD COLUMN %s %s" % (table, col, kind))
        self.db.executescript(INDEXES)
        # 예전에 남긴 "내가 할 일"에 그 일을 남긴 일의 번호를 채운다 (v1.8.2: 화면이 그 일의 결과를 바로 열 수 있게)
        with suppress(sqlite3.Error):
            self.db.execute("UPDATE mine SET job_id=(SELECT MAX(id) FROM jobs WHERE jobs.title=mine.frm AND jobs.status='done') WHERE job_id IS NULL AND frm IS NOT NULL")
        # plopfix-88: 예전 '플롭 고치기' 일과 그 끝난 기록에도 주제를 채운다 (처음 한 번만 실제로 바뀐다)
        self.db.execute("UPDATE jobs SET topic=? WHERE topic IS NULL AND body LIKE ?", (FIX_TOPIC, "[" + FIX_TOPIC + "] %"))
        self.db.execute("UPDATE done SET topic=(SELECT topic FROM jobs WHERE jobs.id=done.job_id) WHERE topic IS NULL AND job_id IS NOT NULL")
        self.lock = threading.RLock()
        self.cond = threading.Condition(self.lock)
        self.db = LockedDB(self.db, self.lock)   # polish3-1210: 모든 store.db 부름이 같은 자물쇠를 거치게
        if owner:
            _lockwatch(self)   # polish2-1210: 자물쇠가 오래 잡히면 모든 스레드 위치를 server.log 에 남긴다
        self._kept = {}       # 셈해 둔 것: 이름 → (설정, 끝, epoch, 쓴 횟수, 읽은 표, 값)
        self.listeners = []
        self.usage_fn = None  # usage.py 가 채움
        self.worker_fn = None  # 일꾼 상태("idle"|"busy"|"paused")를 돌려주는 함수
        self.engines_fn = None  # worker 가 채움 (엔진 목록과 상태)
        self.ram_fn = None  # worker 가 채움 (램이 모자라 일을 늦추는 중이면 그 까닭, v1.11.4)
        self.wait_fn = None  # plopfix-313: worker 가 채움 (줄에서 기다리는 일마다 왜 기다리는지 한 줄)
        self.notify_fns = []    # 바깥 알림 통로 (channels) 가 채움: fn(kind, title, text, extra)
        self.notice_fn = None   # notice.py 가 채움: 알림 설정과 아이폰 푸시 상태 (플롭-246)
        self.emitters = []    # (event, data) 를 화면으로 바로 보내는 통로
        if fresh:   # 1.17.1 부터 새로 만든 자료에만 있는 표시. 예전부터 쓰던 plop 은 기본값이 바뀌어도 쓰던 대로 둔다(signals.conf)
            self.db.execute("INSERT OR IGNORE INTO kv(k,v) VALUES('born',?)", (json.dumps(time.time()),))
        self.hooks = hooks.known("STORE", hooks.table(("state", "finish_job")))   # 조각이 끼어드는 자리 (hooks.py)
        self.result_guard = ResultGuard(self.data_dir, bool(self.get("storage_build_hold")))
        if owner or not server_alive(os.path.dirname(path)):
            self.result_guard.restore(self)
            self._recover()
        if owner:
            self.result_guard.prepare()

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

    def kept(self, name, make, ttl=30.0):
        """셈해 둔 것(fast5-1223). make() 가 읽은 표와 설정이 그대로면 앞에 셈한 것을 다시 준다.
        같은 물건을 여럿이 나눠 받으니 고치지 않는다(고칠 것이면 부르는 쪽이 사본을 뜬다).
        ttl: DB 밖의 것(시각·파일)에도 기대는 셈이 낡지 않게 두는 끝(초)."""
        memo = self.db.memo
        if not memo.on:
            return make()
        conf, now = config.get(), time.monotonic()
        with self.lock:
            memo.look()
            k = self._kept.get(name)
            if k and k[0] is conf and now < k[1] and k[2] == memo.epoch and k[3] == memo.count(k[4]):
                memo.saw(k[4])
                return k[5]
            epoch, wrote = memo.epoch, dict(memo.wrote)
        memo.watch()
        try:
            value = make()
        finally:
            tables = memo.unwatch()
        with self.lock:   # 셈하는 사이에 누가 썼으면 앞의 횟수로 적혀 다음에 다시 셈한다
            if len(self._kept) > 400:
                self._kept.clear()
            self._kept[name] = (conf, now + ttl, epoch, memo.count(tables, wrote), tuple(tables), value)
        return value

    def changed(self):
        with self.cond:
            self.cond.notify_all()
        for fn in list(self.listeners):
            with oops.quiet():
                fn()

    def notify(self, kind, title, text, extra=None):
        """바깥 알림 통로로 한 줄 보낸다 (통로가 없으면 아무 일도 없음)."""
        for fn in list(self.notify_fns):
            with oops.quiet():
                fn(kind, title, text, extra or {})

    def emit(self, event, data):
        for fn in list(self.emitters):
            with oops.quiet():
                fn(event, data)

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
        tid = request_scope.insert(self, "talk", "INSERT INTO talk(role,text,at,done,att,pics,extra) VALUES(?,?,?,?,?,?,?)",
                     (role, text, time.time(), 1 if done else 0, att, pics, json.dumps(extra, ensure_ascii=False) if extra else None))
        return tid

    def set_talk(self, tid, text, done=False, failed=False, quiet=False, extra=None):
        text = _voiced(text, polite=bool(done))   # voice-1203: 말끝은 다 쓴 뒤에만(쓰는 중에 '있어'+'요'가 겹치지 않게)
        cols, vals = "text=?, done=?, failed=?", [text, 1 if done else 0, 1 if failed else 0]
        ev = {"id": tid, "text": text, "done": bool(done), "failed": bool(failed)}
        if extra is not None:   # 찾은 것, 좁히는 단추 (v1.12)
            old = self.q("SELECT extra FROM talk WHERE id=? AND json_valid(extra)", (tid,))
            keep = json.loads(old[0]["extra"]).get("reply_to") if old else None
            if keep is not None and (not extra or "reply_to" not in extra):   # room-1217 어느 말의 답인지는 extra 를 바꿔도 남긴다(대화방이 답을 찾는 끈)
                extra = dict(extra or {}, reply_to=keep)
            cols += ", extra=?"
            vals.append(json.dumps(extra, ensure_ascii=False) if extra else None)
            if extra:
                ev["extra"] = extra
        self.x("UPDATE talk SET %s WHERE id=?" % cols, vals + [tid])   # 한 번에 적는다: 다 쓴 답인데 딸린 것이 아직 없는 순간이 보이지 않게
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
        rows = self.q("SELECT * FROM talk ORDER BY id DESC LIMIT ?", (n,))
        from thread_read import select_ids
        try:
            links = {r["ref"]: {"id": r["id"], "title": r["title"] or "", "project": r["project"] or None}
                     for r in select_ids(self, """
                         SELECT i.ref,t.id,t.title,t.project FROM thread_items i JOIN threads t ON t.id=i.thread
                         WHERE i.kind='talk' AND i.ref IN ({ids})
                     """, (r["id"] for r in rows))}
        except sqlite3.OperationalError:
            links = {}
        for r in reversed(rows):
            t = datetime.fromtimestamp(r["at"])
            txt = r["text"]
            att = r["att"] if "att" in r.keys() else None
            raw = ""
            if r["role"] == "me":
                match = _TALK_ATT_RE.search(txt or "")
                if match:
                    raw = match.group(1)
                if isinstance(att, str) and _TALK_ATT_RE.match("[첨부]\n" + att):
                    raw, att = att, split_talk_att("글\n\n[첨부]\n" + att)[1]
                txt, auto_att = split_talk_att(txt)
                att = att or auto_att or None
            d = {"id": r["id"], "role": r["role"], "text": txt, "at": t.strftime("%H:%M"), "day": t.strftime("%Y-%m-%d"), "done": bool(r["done"])}
            if att:
                d["att"] = att
            try:
                pics = json.loads(r["pics"]) if "pics" in r.keys() and r["pics"] else []
            except ValueError:
                pics = []
            if r["failed"]:
                d["failed"] = True
            if r["engine"]:
                d["engine"] = r["engine"]
            if r["why"]:
                d["why"] = r["why"]   # 왜 이 AI 가 답했는지 한 줄 (v1.9)
            if r["many"]:   # 여러 AI 에게 같이 물은 답: 같은 id 끼리 나란히 놓는다
                with suppress(ValueError, TypeError):
                    d["many"] = json.loads(r["many"])
            if r["extra"]:
                with suppress(ValueError, TypeError):
                    ex_d = json.loads(r["extra"])   # v1.12: {"find": {...}} 찾은 것과 좁히는 단추, {"quick": {...}} 가벼운 일
                    if isinstance(ex_d, dict) and "_att_raw" in ex_d:
                        raw = ex_d["_att_raw"] if isinstance(ex_d["_att_raw"], str) else raw
                        ex_d = {k: v for k, v in ex_d.items() if k != "_att_raw"}
                    if ex_d:
                        d["extra"] = ex_d
            if r["role"] == "me":
                paths = list(pics) if isinstance(pics, list) else []
                if raw:
                    paths.extend(talk_pics("[첨부]\n" + raw))
                    videos = talk_videos(raw)
                    if videos:
                        d["videos"] = videos
                paths = dict.fromkeys(p for p in paths if isinstance(p, str) and re.fullmatch(
                    r"\d{4}-\d{2}-\d{2}/\d{6}-\d+(?:-\d+)?\.(?:jpg|png|webp|gif)", p))
                if paths:
                    d["pics"] = ["/att/" + p for p in paths]
            th = links.get(r["id"])
            if not th and isinstance(d.get("extra"), dict):
                th = self.talk_thread(r["id"], d["extra"])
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

    @staticmethod
    def early_again(report):
        """결과가 나온 뒤 마지막 확인을 하던 일이면, 다시 할 때 확인부터 잇게 고친 보고(worker._run_one). 아니면 ""."""
        with suppress(ValueError, TypeError, AttributeError):
            rep = json.loads(report)
            if rep.get("early") == "check":
                return json.dumps(dict(rep, early="again"), ensure_ascii=False)
        return ""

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
                    r = self.q("SELECT status, hold FROM jobs WHERE id=?", (jid,))
                    if r and r[0]["status"] == "running" and not r[0]["hold"]:
                        adopt[jid] = meta
                    elif not r or r[0]["hold"] or r[0]["status"] in ("canceled", "failed", "done"):
                        runlive.Live(runlive.dir_for(self.data_dir, jid), meta, None).kill()   # 그만둔 일의 AI 가 혼자 돌지 않게
                runlive.sweep_old(self.data_dir)
        except Exception:
            adopt = {}
        self.set("adopt_runs", {str(k): v for k, v in adopt.items()})
        if adopt:
            mine += " AND id NOT IN (%s)" % ",".join(str(int(k)) for k in adopt)
        again = RECOVER_AGAIN
        for r in self.q("SELECT id, report FROM jobs WHERE report LIKE '%\"early\"%' AND " + mine):
            rep = self.early_again(r["report"])
            if rep:
                self.x("UPDATE jobs SET report=? WHERE id=?", (rep, r["id"]))
        for r in self.q("SELECT id, session_id, followup, hold FROM jobs WHERE " + mine):
            keep = bool(r["session_id"]) and not r["followup"]   # 하던 대화가 있으면 이어서 (같은 것을 두 번 보내거나 한도를 또 쓰지 않게)
            if not r["hold"]:   # 멈추고 있던 일은 멈춘 채로 둔다
                self.note(r["id"], "서버가 다시 켜져서 이 일을 %s 합니다." % ("하던 데서 이어서" if keep or r["followup"] else "처음부터 다시"), quiet=True)
            if keep:
                self.x("UPDATE jobs SET followup=? WHERE id=?", (again, r["id"]))
        self.x("UPDATE jobs SET status='queued', step=1 WHERE " + mine)
        # brief-514 시작 전 브리프 카드(brief.KIND)는 닫지 않는다: 답을 기다리는 쪽이 꺼진 AI 가 아니라 줄 세우기라, 닫으면 다시 켜질 때마다 답 없이 시작되거나 메모로 넘어간다
        self.x("UPDATE asks SET status='expired', decided=? WHERE status='pending' AND blocking=1 AND IFNULL(kind,'')!='시작 전'" +
               (" AND IFNULL(job_id,0) NOT IN (%s)" % ",".join(str(int(k)) for k in adopt) if adopt else ""), (now,))   # 이어받는 일의 확인 카드는 그대로
        self.x("UPDATE talk SET done=1, failed=1, text=CASE WHEN text='' THEN '서버가 다시 켜져서 답이 끊겼어요. 다시 물어봐 주세요.' ELSE text END WHERE done=0")
        # 플롭-798: 보내던 중에 꺼진 바깥 행동(Gmail·Drive, 알림, Mac 앱 조작)이 있으면 보냈는지 모르니, 확인 카드에 답할 때까지 줄에서 붙잡는다.
        try:
            import direct
            unsure = direct.unsure_jobs()
        except Exception:
            unsure = {}
        for jid, labels in unsure.items():
            if not self.q("SELECT 1 FROM jobs WHERE id=? AND status='queued'", (jid,)):
                continue
            self.add_ask(UNSURE_KIND, "확인 못 한 전송이 있어요", "멈추기 전에 보내던 것: %s\n" % ", ".join(labels) +
                         "보냈는지 Gmail·Drive나 해당 앱에서 먼저 확인해 주세요. 확인하지 않고 이어 가면 같은 것을 또 보낼 수 있어요.",
                         "plop", job_id=jid, blocking=True, timeout=None,
                         why="서버가 꺼지기 직전에 보내던 것이라 보냈는지 알 수 없어요.",
                         more={"say": "확인 못 한 전송이 있어요", "yes_label": "확인했고 이어하기", "no_label": "그만두기"})

    # ---- kv
    def get(self, k, default=None):
        with self.lock:
            v = self.db.memo.kv_get(k)
        return json.loads(v) if v is not None else default

    def set(self, k, v):
        v = json.dumps(v, ensure_ascii=False)
        with self.lock:
            t = time.time()
            self.db.memo.kv_set(k, v)
            _slow(t, "kv " + str(k))

    # ---- 글 받기
    def add_entry(self, text, src, sense=None):
        return request_scope.insert(self, "entry", "INSERT INTO entries(text,src,created,sense) VALUES(?,?,?,?)", (text, src, time.time(), sense))

    def entry(self, eid):
        r = self.q("SELECT * FROM entries WHERE id=?", (eid,))
        return dict(r[0]) if r else None

    # ---- 플롭 자체에 대한 의견 (플롭의 AI 가 처리하지 않고 모아 두었다가 만드는 쪽에서 읽어 감)
    def add_feedback(self, text, src=None, quiet=False):
        fid = self.x("INSERT INTO feedback(text,src,status,created,updated) VALUES(?,?,?,?,?)",
                     (text.strip(), src, "new", time.time(), time.time()))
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

    # ---- 내가 확인할 것 (끝난 일이 남긴 확인 부탁·시안 고르기). 체크하는 할 일 목록은 없다: 사람이 하는 일은 keep.py 가 일정·메모로
    def add_mine(self, title, frm=None, quiet=False, job_id=None, note=None):
        with oops.quiet():   # 12-03 어디서 온 제목이든 "할 일 등록" 같은 부탁 말·프로젝트 표시는 떼고 넣는다
            tag = rules.strip_tag(title)[1]
            if tag and not frm:   # "(프로젝트: 여행)" 는 제목 대신 어디서 왔는지로 남긴다
                frm = re.sub(r"^\((프로젝트|project)\s*[:：]\s*|\)$", "", tag, flags=re.I).strip() or None
            title = rules.clean_title(title) or title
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
        import drafts
        out = []
        cut = time.time() - KEEP_MINE_DAYS * 86400
        for r in self.q("SELECT * FROM mine WHERE (kind='check' OR title=?) AND (status='open' OR (status='done' AND done_at>?)) ORDER BY (status='done'), id DESC",
                        (drafts.PICK_TITLE, cut)):
            d = {"id": "m%d" % r["id"], "title": r["title"], "done": r["status"] == "done"}
            if r["frm"]:
                d["from"] = r["frm"]
            if r["job_id"]:
                d["job"] = r["job_id"]   # 이 할 일을 남긴 일의 번호 (done[].id 와 같은 값)
            if r["note"]:
                d["note"] = r["note"]    # 무엇을 어디서 보고 하면 되는지 한두 문장
            if r["done_at"]:
                t = datetime.fromtimestamp(r["done_at"])
                d["at"], d["day"] = t.strftime("%H:%M"), t.strftime("%Y-%m-%d")
            out.append(d)
        return out

    def add_job(self, entry_id, raw, title, cat, plan, status="planning", body=None, front=False, size=None, want=None, need=None, lvl=None, uses=None,
                kind=None, parent=None, after=None):
        check_status(status)   # a3-1210
        want, _, effort = (want or "").partition("@")   # 사람이 고른 AI 뒤에 노력이 붙어 온다 (config._ref)
        with self.lock:
            if front:
                pos = (self.q("SELECT MIN(pos) m FROM jobs")[0]["m"] or 0) - 1
            else:
                pos = (self.q("SELECT MAX(pos) m FROM jobs")[0]["m"] or 0) + 1
            step = 0 if status == "planning" else 1
            return self.x(
                "INSERT INTO jobs(entry_id,pos,raw,title,cat,body,step,status,plan,created,size,want,effort,need,lvl,uses,kind,parent,after) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                (entry_id, pos, raw, title, cat, body, step, status, json.dumps(plan, ensure_ascii=False), time.time(), size, want or None, effort or None, need, lvl, uses,
                 kind, parent, ",".join(str(a) for a in after) if after else None))

    def topics(self, days=30, n=20):
        """최근에 쓴 주제 이름들 (최근 것부터). 나누는 AI 가 같은 주제를 같은 이름으로 고르게 보여 준다."""
        return [r["topic"] for r in self.q("SELECT topic, MAX(created) c FROM jobs WHERE topic IS NOT NULL AND topic!='' AND created>? GROUP BY topic ORDER BY c DESC LIMIT ?", (time.time() - days * 86400, n))]

    def job(self, jid):
        r = self.q("SELECT * FROM jobs WHERE id=?", (jid,))
        return self.decode_job(r[0]) if r else None

    @staticmethod
    def decode_job(row):
        d = dict(row)
        d["plan"] = json.loads(d["plan"] or "[]")
        d["notes"] = json.loads(d["notes"] or "[]")
        d["pick"] = _pick(d.get("pick"))
        return d

    def update_job(self, jid, quiet=False, *, expected_status=None, expected_started=None, **f):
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
        sql = "UPDATE jobs SET %s WHERE id=?" % cols
        args = tuple(f.values()) + (jid,)
        if expected_started is not None:
            sql += " AND started=?"
            args += (expected_started,)
        if expected_status is None:
            self.x(sql, args)
        else:
            with self.lock:   # 다른 쓰기처럼 자물쇠 안에서
                hit = self.db.execute(sql + " AND status=?", args + (expected_status,)).rowcount
            if not hit:
                return False   # 그사이 상태가 바뀌어 쓰지 않았다
        if not quiet:
            self.changed()
        if f.get("status") == "failed" and self.notify_fns:
            j = self.job(jid)
            if not (j and j.get("parent")):   # 미션이 멈춘 것은 프로젝트가 대신 알린다
                self.notify("failed", j["title"] if j else "일", f.get("error") or "", {"id": jid, "level": 3, "open": "job:%d" % jid, "nid": "failed-%d" % jid})
        return True

    def note(self, jid, text, quiet=False):
        entry = {"at": time.time(), "t": _voiced(text)}   # voice-1203
        with self.lock:   # 읽고-붙이고-쓰기를 한 번에: 두 스레드가 같은 일에 적으면 한 줄이 사라졌다(12-17 점검 중간)
            j = self.job(jid)
            if not j:
                return
            plan = j.get("plan") or []
            step_idx = next((i for i, p in enumerate(plan) if isinstance(p, dict) and p.get("s") == "c"), None)
            if step_idx is None and plan:
                step_idx = next((i for i in range(len(plan) - 1, -1, -1) if isinstance(plan[i], dict) and plan[i].get("s") == "d"), None)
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
        if out is False:  # 취소 또는 다른 차례가 먼저 처리했다.
            return
        if reg["finish_job"]["post"]:
            hooks.run_post(reg, "finish_job", out, jid, summary, path, result_text)
        return out

    def _finish_core(self, jid, summary, path, result_text=None):
        j = self.job(jid)
        if not j or j["status"] in ("done", "canceled"):
            return False
        summary = _voiced(summary)   # voice-1203: 끝낸 일 목록(done)에도 같은 글이 가게
        now = time.time()
        done_plan = []
        for p in j["plan"]:
            if not isinstance(p, dict):
                done_plan.append(p)
                continue
            sp = dict(p, s="d")
            if not sp.get("finished"):
                sp["finished"] = now
                if isinstance(sp.get("started"), (int, float)):
                    sp["dur_ms"] = int(max(0.0, now - sp["started"]) * 1000)
            done_plan.append(sp)
        item = dict(kind="finish", id=jid, started=j["started"], status=j["status"], summary=summary,
                    path=path, result_text=result_text, plan=done_plan, finished=now)
        if not self.result_guard.save(self, item, lambda: self._commit_finished(item)):
            return False
        self.changed()
        if not j.get("parent"):
            self._notify_done(j["title"], j["cat"], path, summary, jid)

    def _commit_finished(self, item):
        """완료 상태와 읽지 않은 결과를 함께 기록한다. 알림과 외부 동작은 잠금 밖에서 한 번만."""
        jid = item["id"]
        with self.lock:
            self.db.execute("SAVEPOINT finish_result")
            try:
                row = self.db.execute(
                    "UPDATE jobs SET status='done',step=4,summary=?,path=?,result_text=?,finished=?,error=NULL,plan=? "
                    "WHERE id=? AND status=? AND started IS ?",
                    (item["summary"], item["path"], item["result_text"], item["finished"],
                     json.dumps(item["plan"], ensure_ascii=False), jid, item["status"], item["started"]))
                if row.rowcount:
                    j = self.db.execute("SELECT parent,title,cat,topic FROM jobs WHERE id=?", (jid,)).fetchone()
                    if not j["parent"]:
                        self._insert_done(j["title"], j["cat"], item["path"], item["summary"],
                                          jid, j["topic"], item["finished"])
                self.db.execute("RELEASE finish_result")
                return bool(row.rowcount)
            except BaseException:
                # SQLITE_FULL은 트랜잭션 자체를 이미 되돌렸을 수 있다.
                if self.db.in_transaction:
                    self.db.execute("ROLLBACK TO finish_result")
                    self.db.execute("RELEASE finish_result")
                raise

    @staticmethod
    def followup_label(text, default="이어서 작업하기"):
        """이어서 시키는 말에서 단계 목록에 보일 짧은 한 줄을 뽑는다 (plopfix-315)."""
        s = str(text or "").strip()
        if not s:
            return default
        if "[바뀐 요청]" in s:
            s = s.split("[바뀐 요청]", 1)[1].strip()
        s = s.split("\n\n[첨부]")[0].split("\n\n[붙임")[0].strip()
        if "(원문:" in s:
            m = re.search(r"\(원문:\s*(.+?)\)\s*$", s, re.S)
            if m and m.group(1).strip():
                s = m.group(1).strip()
        s = re.sub(r"\s*\(프로젝트:\s*[^)]+\)\s*", " ", s)
        s = re.sub(r"^\s*\[[^\]]+\]\s*", "", s)
        s = " ".join(s.split())
        if not s:
            return default
        return s if len(s) <= 32 else s[:31].rstrip() + "…"

    def requeue_followup(self, j, text, label=None, **extra):
        """끝난(멈춘) 일 j 에 이어 시킬 말 text 를 붙여 맨 앞에 다시 세운다. 한 잠금 안에서 status 가 그대로일 때만 → 바꿨나.
        같은 일에 두 곳에서 동시에 이어 시키면 한쪽 글이 덮이던 것, MIN(pos)·pos 가 둘 다 비면 죽던 것(12-17 점검 중간)."""
        # 자물쇠를 쥔 채 update_job 훅을 부르지 않는다: UPDATE … WHERE status=? 한 문장이 둘 중 하나만 통과시킨다
        cur = self.job(j["id"]) or {}
        if cur.get("status") != j["status"]:
            return False
        top = self.q("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')")[0]["m"]
        pos = (top if top is not None else (cur.get("pos") or 0)) - 1
        plan = self.append_followup_plan(cur, text=text, label=label)
        return self.update_job(j["id"], expected_status=j["status"], status="queued", step=1, followup=text, pos=pos, plan=plan, **extra) is not False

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

    @staticmethod
    def decode_child(row):
        d = dict(row)
        d["plan"] = json.loads(d["plan"] or "[]")
        d["pick"] = _pick(d.get("pick"))
        return d

    def children(self, pid):
        """프로젝트에 딸린 미션과 검토 (만든 순서대로)."""
        return [self.decode_child(r) for r in self.q("SELECT * FROM jobs WHERE parent=? ORDER BY id", (pid,))]

    def missions_public(self, pid, children=None, waiting=None):
        """화면용 미션 목록. 전체 상태에서는 같은 요청이 읽은 자료를 받는다."""
        if waiting is None:
            waiting = {r["job_id"] for r in self.q("SELECT job_id FROM asks WHERE status='pending' AND blocking=1")}
        out = []
        for k in self.children(pid) if children is None else children:
            if k["status"] == "canceled" and k["kind"] == "review":
                continue
            st = {"done": "d", "running": "c", "failed": "f", "canceled": "f"}.get(k["status"], "w")
            d = {"id": k["id"], "title": k["title"], "s": st, "kind": k["kind"] or "mission",
                 "status": k["status"], "editable": k["status"] in ("planning", "queued", "failed", "canceled")}
            pick = codex_display.display_pick(k)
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
        """분배표가 배울 기록: 단계가 적힌 표시를 (일, 단계)마다 모은다. → [{"engine", "need", "feel", "lv", "step", "day", "marks": "done,redo"}]"""
        return [dict(r) for r in self.q(
            "SELECT engine, kind AS need, MAX(IFNULL(feel,0)) AS feel, MAX(lv) AS lv, step, date(MIN(at),'unixepoch','localtime') AS day, GROUP_CONCAT(what) AS marks FROM marks "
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
        """→ [{"engine", "kind", "done", "failed", "up", "down"}] 최근 days 일 동안의 기록.
        다시 하게 만든 결과(redo)는 끝까지 못 간 것과 같은 무게로 친다. 검토에서 나온 고칠 것(fix)은 검토 통과(pass)와 서로 지우고 남는 만큼만:
        그대로 다 세면 검토를 자주 받는 AI 일수록 나빠 보인다."""
        out = {}
        for r in self.q("SELECT engine, kind, what, COUNT(*) n FROM marks WHERE at>? GROUP BY engine, kind, what", (time.time() - days * 86400,)):
            d = out.setdefault((r["engine"], r["kind"]), {"engine": r["engine"], "kind": r["kind"], "done": 0, "failed": 0, "up": 0, "down": 0, "fix": 0, "pass": 0})
            what = "failed" if r["what"] == "redo" else r["what"]
            if what in d:
                d[what] += r["n"]
        for d in out.values():
            d["failed"] += max(0, d.pop("fix") - d.pop("pass"))
        return list(out.values())

    def add_done(self, title, cat, path=None, summary=None, job_id=None, topic=None):
        self._insert_done(title, cat, path, summary, job_id, topic, time.time())
        self.changed()
        self._notify_done(title, cat, path, summary, job_id)

    def _insert_done(self, title, cat, path, summary, job_id, topic, at):
        self.x("INSERT INTO done(job_id,title,cat,at,path,summary,topic,fresh) VALUES(?,?,?,?,?,?,?,1)",
               (job_id, title, cat or "작업실", at, path, summary, topic or None))

    def _notify_done(self, title, cat, path, summary, job_id):
        self.notify("done", title, summary or "", {"path": path, "cat": cat, "id": job_id, "level": 4,
                                                   "open": "done:%d" % job_id if job_id else "talk", "nid": "done-%s" % (job_id or title[:40])})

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
                blocking=True, timeout=1800, sig=None, cat=None, why=None, more=None, tell=True):
        """tell=False: 바로 저절로 허용할 카드(기록만 남김). 누를 것이 없어 알리지 않는다."""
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
        more = more if isinstance(more, dict) else {}
        does = None if more.get("plain") else more.get("does")
        ex = ask_extra({"id": aid, "kind": kind, "frm": frm, "mac": mac, "tool_name": tool_name, "sig": sig}, more)
        say = ex["say"]
        line =" · ".join(x for x in ["'%s' 일에서" % frm if frm and frm != "플롭" else "", say, does[0] if does else ""] if x)
        # Keep recipients, mail bodies and draft text inside the plop review card.
        text = title if kind in ("플롭 직접 전송", "플롭 본문 변경", "중요한 작업") else ((line + "\n" + what) if line else what)
        if tell:
            self.notify("ask", title, text, ex)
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

    def ask_job(self, job_id, linked=None):
        """확인 카드에 보일 '어느 일에서': 일 번호와 이름, 지금 단계. 미션이면 속한 큰 일을 이름으로, 미션은 part 로."""
        lookup = self.job if linked is None else linked.get
        j = lookup(job_id) if job_id else None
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
            p = lookup(j["parent"])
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
            # 정기 만료 처리 직전에 도착해도 같은 잠금 안에서 기한을 지킨다.
            now = time.time()
            late = status != "expired" and a["expires"] is not None and now >= a["expires"]
            if not late:
                st = status or ("allowed" if allow else "denied")
                self.x("UPDATE asks SET status=?, note=?, decided=? WHERE id=?", (st, note, now, aid))
        if late:
            # 정기 만료와 같은 경로를 거쳐 올리기 등 연결된 대기 상태도 정리한다.
            self.decide(aid, False, status="expired")
            return False
        if a["job_id"]:
            word = {"allowed": "허용", "denied": "거절", "expired": "답이 없어 자동 거절"}.get(st, st)
            self.note(a["job_id"], "확인 '%s': %s" % (a["title"], word), quiet=True)
            if a["kind"] == UNSURE_KIND:
                # 플롭-798: 확인 카드에 답하면 그 일의 보내던 기록을 확인 끝(acked)으로 바꾼다. 그만두기면 일도 멈춘다.
                with suppress(Exception):
                    import direct
                    direct.ack_unsure(a["job_id"])
                if st == "denied":
                    self.x("UPDATE jobs SET status='canceled' WHERE id=? AND status='queued'", (a["job_id"],))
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

    def asked_secs(self, job_id, since=0):
        """그 일이 since 뒤로 확인 카드의 답을 기다린 초. 카드가 겹친 동안은 한 번만 센다."""
        now, end, total = time.time(), float(since or 0), 0.0
        for r in self.q("SELECT created, IFNULL(decided, ?) AS till FROM asks WHERE job_id=? AND blocking=1 AND IFNULL(decided, ?)>MAX(created, ?) ORDER BY created",
                        (now, job_id, now, end)):
            begin = max(r["created"], end)
            if r["till"] > begin:
                total += r["till"] - begin
                end = r["till"]
        return total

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

    # ---- 통합 도구 호출 로그 (plopfix-659)
    def _prune_tool_calls(self, keep_days=30):
        now = time.time()
        if now - getattr(self, "_tool_pruned", 0.0) < 6 * 3600:
            return
        self._tool_pruned = now
        with oops.quiet():
            self.x("DELETE FROM tool_calls WHERE started < ?", (now - float(keep_days) * 86400,))

    def start_tool_call(self, job_id, engine="", model="", tool="", tool_input=None, call_id="", step_idx=None, step_title="", started=None):
        """모든 엔진 공통 도구 호출 시작 기록(비밀값 가림 포함). 행 번호를 돌려준다."""
        now = float(started) if started is not None else time.time()
        if step_idx is None and job_id is not None:
            with oops.quiet():
                j = self.job(job_id)
                plan = (j or {}).get("plan") or []
                step_idx = next((i for i, p in enumerate(plan) if isinstance(p, dict) and p.get("s") == "c"), None)
                if step_idx is not None and not step_title:
                    step_title = str(plan[step_idx].get("t") or "")[:80]
        inp_txt = tool_brief(tool, tool_input, limit=600)
        fpath = _tool_file_path(tool_input)
        rid = self.x(
            "INSERT INTO tool_calls(job_id,step_idx,step_title,engine,model,call_id,tool,input,file_path,ok,result,started,finished,duration_ms) "
            "VALUES(?,?,?,?,?,?,?,?,?,NULL,'',?,NULL,0)",
            (job_id, step_idx, str(step_title or "")[:80], str(engine or ""), str(model or "") or None,
             str(call_id or "")[:120], str(tool or "")[:80], inp_txt, fpath, now),
        )
        self._prune_tool_calls()
        return rid

    def finish_tool_call(self, row_id=None, job_id=None, call_id="", ok=True, result="", finished=None):
        """열려 있는 도구 호출에 결과·성공 여부·소요 시간을 채운다."""
        fin = float(finished) if finished is not None else time.time()
        row = None
        if row_id:
            r = self.q("SELECT id, started FROM tool_calls WHERE id=?", (int(row_id),))
            row = r[0] if r else None
        if row is None and job_id is not None and call_id:
            r = self.q("SELECT id, started FROM tool_calls WHERE job_id=? AND call_id=? AND finished IS NULL ORDER BY id DESC LIMIT 1",
                       (int(job_id), str(call_id)[:120]))
            row = r[0] if r else None
        if row is None and job_id is not None:
            r = self.q("SELECT id, started FROM tool_calls WHERE job_id=? AND finished IS NULL ORDER BY id DESC LIMIT 1",
                       (int(job_id),))
            row = r[0] if r else None
        if row is None:
            return False
        started = row["started"] if isinstance(row["started"], (int, float)) else fin
        dur_ms = int(max(0.0, fin - started) * 1000)
        res_txt = scrub_trace(str(result or "").strip(), limit=1200)
        self.x("UPDATE tool_calls SET ok=?, result=?, finished=?, duration_ms=? WHERE id=?",
               (1 if ok else 0, res_txt, fin, dur_ms, row["id"]))
        return True

    def close_open_tool_calls(self, job_id, reason="실행이 중간에 끝났어요", finished=None):
        """실행이 중단·종료될 때 닫히지 않은 도구 호출을 정리한다."""
        if job_id is None:
            return 0
        fin = float(finished) if finished is not None else time.time()
        rows = self.q("SELECT id, started FROM tool_calls WHERE job_id=? AND finished IS NULL", (int(job_id),))
        for r in rows:
            started = r["started"] if isinstance(r["started"], (int, float)) else fin
            dur_ms = int(max(0.0, fin - started) * 1000)
            self.x("UPDATE tool_calls SET ok=0, result=?, finished=?, duration_ms=? WHERE id=?",
                   (scrub_trace(reason, 300), fin, dur_ms, r["id"]))
        return len(rows)

    def tool_calls(self, job_id, limit=200):
        """일의 도구 호출 로그를 시간순으로 돌려준다(최근 limit 건)."""
        lim = max(1, min(1000, int(limit or 200)))
        rows = self.q("SELECT * FROM (SELECT * FROM tool_calls WHERE job_id=? ORDER BY id DESC LIMIT ?) ORDER BY id ASC",
                      (int(job_id), lim))
        out = []
        for r in rows:
            out.append({
                "id": r["id"], "job_id": r["job_id"], "step_idx": r["step_idx"], "step_title": r["step_title"] or "",
                "engine": r["engine"] or "", "model": r["model"] or "", "call_id": r["call_id"] or "",
                "tool": r["tool"] or "", "input": r["input"] or "", "file_path": r["file_path"] or "",
                "ok": None if r["ok"] is None else bool(r["ok"]), "result": r["result"] or "",
                "started": r["started"], "finished": r["finished"], "duration_ms": int(r["duration_ms"] or 0),
            })
        return out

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
        codex = "codex" in str(meta.get("engine")).lower()
        latest = max((int(p.get("followup") or 0) for p in steps if isinstance(p, dict)), default=0) if codex else 0
        out = []
        for p in steps:
            if not isinstance(p, dict) or (latest and int(p.get("followup") or 0) < latest):
                out.append(p)
                continue
            if (p.get("job_id") is None and codex
                    and cls._same_ai_label(p.get("engine") or p.get("who"), "Codex")
                    and not p.get("model") and p.get("model_label") in (None, "", "Codex")):
                row = dict(meta, **p)
                for key in ("model", "model_label"):
                    if meta.get(key):
                        row[key] = meta[key]
                out.append(row)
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
    def job_public(self, j, tproj=None, *, receipts=None, children=None, waiting=None):
        d = {"id": j["id"], "raw": j["raw"], "title": j["title"], "cat": j["cat"], "step": j["step"],
             "status": j.get("status") or "",
             "plan": j["plan"] if isinstance(j["plan"], list) else json.loads(j["plan"] or "[]")}
        if j.get("kind") == "project":   # 미션으로 나눈 일 (v1.11): 단계 목록이 곧 미션 목록이다. 예전 화면도 그대로 보인다.
            d["kind"] = "project"
            if children is None:
                children = self.children(j["id"])
            ms = self.missions_public(j["id"], children, waiting)
            if ms:
                d["missions"] = ms
                one = [m for m in ms if m["kind"] == "mission"]
                kid = next((k for k in children if k["id"] == one[0]["id"]), None) if len(one) == 1 else None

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
                    d["plan"] = self._fill_step_meta(list(kid["plan"]), codex_display.display_pick(kid)) + [_mstep(m, m["s"] if m["s"] != "f" else "w", "다른 AI") for m in ms if m["kind"] == "review"]
                else:
                    d["plan"] = [_mstep(m, m["s"] if m["s"] != "f" else "c", "AI") for m in ms]
                if kid and not j.get("pick"):   # 누가 맡았는지는 그 일 하나의 것을 그대로 보인다
                    j = dict(j, pick=codex_display.display_pick(kid), engine=j.get("engine") or kid.get("engine"),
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
            with suppress(sqlite3.OperationalError):
                tr = self.q("SELECT t.project FROM thread_items i JOIN threads t ON t.id=i.thread WHERE i.kind='job' AND i.ref=? AND t.state!='hidden' LIMIT 1", (j["id"],))
                if tr:
                    if tr[0]["project"]:
                        d["topic"] = tr[0]["project"]
                    else:
                        d.pop("topic", None)
        elif tproj is not None and j.get("id") in tproj:
            if tproj[j["id"]]:
                d["topic"] = tproj[j["id"]]
            else:
                d.pop("topic", None)
        if j.get("status") in ("running", "planning"):   # plopcheck-1201 · plopfix-661: 작업·준비 단계의 지금 하는 것 한 줄
            with oops.quiet():
                import dispatch
                p = dispatch.now_line(j)
                if p:
                    d["now"] = p
                elif j.get("status") == "planning":
                    d["now"] = dispatch.NOW_PLANNING
        rep = _report_full(j.get("report"))
        if rep:
            early = rep.pop("early", None)
            if early in ("check", "fix") and j.get("status") == "running":
                d["early"] = early   # 결과가 먼저 나와 있고, 마지막으로 확인하거나(check) 찾은 것을 고치는 중(fix)
            d["report"] = rep   # 1.15 열어 보기: 근거·AI 가 마지막에 한 말(한국어)까지
        if j.get("engine"):
            d["engine"] = j["engine"]
        if j.get("want"):
            d["want"] = j["want"]
        if j.get("effort"):
            d["effort"] = j["effort"]
        if j.get("finish"):   # 완주: 기준 가운데 몇 개가 통과했나. 자세한 것은 /jobs/N/finish
            d["finish"] = json.loads(j["finish"])
        if j.get("hold"):     # 멈춰 뒀거나 풀리기를 기다리는 까닭 한 줄
            import jobctl
            d["hold"] = {"why": jobctl.of(j).get("why"), "say": jobctl.why(j), "yours": jobctl.yours(j)}
        ho = _pick(j.get("handoff"))
        if ho:
            d["handoff"] = ho   # handoff-1203 끊겨서 다른 AI 가 넘김 파일로 이어받은 기록
        pick = codex_display.display_pick(j)
        if j.get("status") == "running" and "codex" in str(pick.get("engine")).lower():
            d["now"] = codex_display.progress(pick["model_label"], d.get("now"))
        if pick:  # 이 일을 맡은(맡을) AI 와 그 까닭 한 줄 (v1.9) + 모델·노력 (1.16.3, plopfix-317)
            d["pick"] = {k: pick[k] for k in ("engine", "label", "why", "by", "need", "model", "model_label", "effort", "effort_label", "effort_step", "effort_of") if pick.get(k) is not None}
            if d.get("plan"):
                d["plan"] = self._fill_step_meta(d["plan"], pick)
        if j["summary"] or j["path"]:
            d["result"] = {"summary": j["summary"] or "", "path": j["path"]}
        if j["status"] == "done":
            rec = app_receipts.current(receipts if receipts is not None else app_receipts.records(self), j)
            if rec:
                d["report"] = app_receipts.project(rep, rec, detail=True)
                d["result"] = {"summary": rec["summary"], "path": j["path"]}
                d["app_delivery"] = app_receipts.delivery(rec)
        if j.get("rate"):
            d["rate"] = j["rate"]
        if j.get("est"):   # 시작 전 어림: 걸릴 시간과 사용 한도 (estimate.py)
            with suppress(ValueError, TypeError, AttributeError):
                d["estimate"] = {k: v for k, v in json.loads(j["est"]).items() if k != "at" and v is not None}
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
            p_row = plan[sl["index"]] if 0 <= sl["index"] < len(plan) and isinstance(plan[sl["index"]], dict) else {}
            for tk in ("started", "finished", "dur_ms", "failed_at", "fail_reason"):
                if p_row.get(tk) is not None:
                    item[tk] = p_row[tk]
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
        from state_read import snapshot
        with self.lock:
            out = snapshot(self, time.time())
        if self.worker_fn:
            with oops.quiet():
                out["worker"] = self.worker_fn()
        if self.engines_fn:
            with oops.quiet():
                out["engines"] = self.engines_fn()["engines"]
        if self.notice_fn:
            with oops.quiet():
                out["notice"] = self.notice_fn()
        if self.ram_fn:
            with oops.quiet():
                ram = self.ram_fn()
                if ram:
                    out["ram"] = ram   # 램이 모자라 새 일을 늦추는 중 (v1.11.4). 여유로우면 이 항목이 없다
        if self.wait_fn:
            with oops.quiet():
                waits = self.wait_fn() or {}
                for d in out["jobs"]:
                    if d.get("status") == "queued" and waits.get(d["id"]):
                        d["wait_why"] = waits[d["id"]]
        return out

    def done_days(self, n=7):
        """한 번에 센다. 일광 절약 시간 전환일에도 종전 자정 기준 24시간 구간을 지킨다."""
        today = datetime.now().date()
        starts = []
        for i in range(n - 1, -1, -1):
            d = today - timedelta(days=i)
            starts.append(datetime(d.year, d.month, d.day).timestamp())
        if not starts:
            return []
        if any(b - a != 86400 for a, b in zip(starts, starts[1:])):
            return [self.q("SELECT COUNT(*) FROM done WHERE at>=? AND at<?", (a, a + 86400))[0][0]
                    for a in starts]
        counts = [0] * n
        for day, count in self.q("SELECT CAST((at-?)/86400 AS INTEGER), COUNT(*) FROM done "
                                 "WHERE at>=? AND at<? GROUP BY 1", (starts[0], starts[0], starts[-1] + 86400)):
            counts[day] = count
        return counts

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
        if nid and ttl and kind == "alert":   # notif-1217: 같은 nid 의 새 기다림 알림이 오면 앞의 것은 거둔다
            self._settle("agent=? AND nid=? AND id<?", (agent, nid, mid), clear=False)   # 폰 알림은 같은 nid 새 푸시가 갈아 끼움
        self.x("UPDATE agents SET typing=0 WHERE id=?", (agent,))
        m = self.msg_public(self.q("SELECT * FROM msgs WHERE id=?", (mid,))[0])
        self.emit("msg", m)
        self.changed()
        if not quiet:
            self.notify("msg", self.agent_label(agent), m["text"] if kind == "alert" and agent in notifkey.OUTSIDE else text, {"id": mid, "agent": agent, "kind": kind, "waiting": waiting,
                                                               "level": m["level"], "nid": m["nid"], "rewrite": bool(nid),
                                                               # 12-17 알림 탭 없앰: 답할 것 없는 경고는 plop 대화의 그 한 줄로
                                                               "open": open or ("talk" if kind == "alert" and not waiting else "agent:%s" % agent)})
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
                # 같은 질문에 두 기기가 동시에 답해도 잠금 안에서 한 번만 받는다.
                if r[0]["status"] in ("answered", "expired"):
                    return None
                if r[0]["status"] == "waiting":
                    if r[0]["expires"] is not None and time.time() >= r[0]["expires"]:
                        self.x("UPDATE msgs SET status='expired' WHERE id=?", (reply_to,))
                        self.changed()
                        self.notify("clear", "", "", {"nids": ["msg-%d" % int(reply_to)]})
                        return None
                    self.x("UPDATE msgs SET status='answered' WHERE id=?", (reply_to,))
                    self.notify("clear", "", "", {"nids": ["msg-%d" % int(reply_to)]})   # 플롭-246
            mid = self.x("INSERT INTO msgs(agent,dir,kind,text,options,reply_to,status,at,read) VALUES(?,?,?,?,?,?,?,?,1)",
                         (agent, "out", "reply" if reply_to else "say", text, json.dumps(option, ensure_ascii=False) if option is not None else None,
                          reply_to, "", time.time()))
            if reply_to:
                self.x("UPDATE msgs SET read=1 WHERE id=?", (reply_to,))
            else:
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
                if m["status"] in ("expired", "closed") or (m["expires"] and now >= m["expires"]):   # closed: 사용자가 답하지 않고 닫았다(turncard)
                    if m["status"] not in ("expired", "closed"):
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

    def msg_read(self, agent=None, *, mid=None):
        if mid is not None:
            self.x("UPDATE msgs SET read=1 WHERE id=? AND dir='in' AND read=0", (mid,))
            self._read_fold(mid)
        elif agent:
            self.x("UPDATE msgs SET read=1 WHERE agent=? AND dir='in' AND read=0", (agent,))
        else:
            self.x("UPDATE msgs SET read=1 WHERE dir='in' AND read=0")
        self.changed()

    def _read_fold(self, mid):
        """notif-1217: 알림 화면은 같은 열쇠(보낸 곳·제목 꼴·날짜)의 경고를 한 줄로 묶어 보인다. 확인했어요도 그 묶음 전체에."""
        r = self.q("SELECT * FROM msgs WHERE id=? AND dir='in' AND kind='alert'", (mid,))
        if not r:
            return
        k = notifkey.msg_key(self.msg_public(r[0]))
        start = datetime.fromtimestamp(r[0]["at"]).replace(hour=0, minute=0, second=0, microsecond=0).timestamp()
        ids = [o["id"] for o in self.q("SELECT * FROM msgs WHERE agent IS ? AND dir='in' AND kind='alert' AND read=0 AND at>=? AND at<?",
                                       (r[0]["agent"], start, start + 86400))
               if notifkey.msg_key(self.msg_public(o)) == k]
        if ids:
            self.x("UPDATE msgs SET read=1 WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids))

    def _settle(self, where, args, clear=True):
        """notif-1217 기다림 알림 거두기: 끝 시각이 있는 alert 를 읽음 + status settled 로(지우지 않음). 거둔 수."""
        cond = "dir='in' AND kind='alert' AND status='' AND expires IS NOT NULL AND " + where
        rows = self.q("SELECT id, nid FROM msgs WHERE " + cond, args)
        if not rows:
            return 0
        self.x("UPDATE msgs SET read=1, status='settled' WHERE id IN (%s)" % ",".join("?" * len(rows)), tuple(r["id"] for r in rows))
        self.changed()
        if clear:   # 폰 알림도 지운다
            self.notify("clear", "", "", {"nids": sorted({r["nid"] or "msg-%d" % r["id"] for r in rows})})
        return len(rows)

    def msg_settle(self, agent, nid):
        """보낸 쪽이 '기다림이 끝났어요' 라고 알림(POST /agent/settle)."""
        return self._settle("agent=? AND nid=?", (agent, nid))

    def expire_msgs(self):
        now = time.time()
        n = self.q("SELECT COUNT(*) c FROM msgs WHERE status='waiting' AND expires IS NOT NULL AND expires<?", (now,))[0]["c"]
        if n:
            self.x("UPDATE msgs SET status='expired' WHERE status='waiting' AND expires IS NOT NULL AND expires<?", (now,))
            self.changed()
        self._settle("expires<?", (now,))   # notif-1217: 신호가 끝내 안 온 기다림 알림(터미널을 닫음 등)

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
            if r["expires"] is not None and time.time() >= r["expires"]:
                d["status"] = "expired"
            else:
                d["waiting"] = True
        elif r["status"]:
            d["status"] = r["status"]
        if r["dir"] == "in" and not r["read"]:
            d["unread"] = True
        keys = r.keys()
        if "card" in keys and r["card"]:
            with suppress(ValueError, TypeError):
                d["card"] = json.loads(r["card"])
        if "quiet" in keys and r["quiet"]:
            d["quiet"] = True
        if r["dir"] == "in":   # 플롭-246: 알림 등급과 알림 이름. 앱·웹이 이 값으로 띄우는 방식을 고른다
            d["level"] = msg_level(r["kind"], bool(d.get("waiting")), d.get("quiet"), r["level"] if "level" in keys else None)
            d["nid"] = (r["nid"] if "nid" in keys else None) or "msg-%d" % r["id"]
            if r["kind"] == "alert" and r["agent"] in notifkey.OUTSIDE:   # notif-1217: 밖 AI 기다림 글을 쉬운 말로(한국어 화면만)
                with oops.quiet():
                    if i18n.is_ko():
                        d["text"] = notifkey.wait_text(d["text"])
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
