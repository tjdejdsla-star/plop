# -*- coding: utf-8 -*-
"""예약과 반복 (v1.13). "내일 아침 8시에 …", "매주 월요일마다 …"처럼 때를 정해 맡긴다.

따로 붙는 조각이다. 서버는 켜질 때 `schedule.install(...)` 한 줄만 부르고, 나머지는 여기서 한다:
- 받은 글에서 때를 읽어(when.py) 예약으로 적어 두고, 대화에 무엇을 언제 하기로 했는지 바로 답한다.
- 때가 되면 그 글을 보통 부탁처럼 플롭에 넣는다(worker.capture). 그래서 AI 고르기, 허락 카드, 한도 기다리기가 똑같이 적용된다.
  예약이라고 해서 허락을 건너뛰지 않는다.
- "~라고 알려 줘"는 AI 를 쓰지 않는 알림이다. 때가 되면 플롭이 메신저로 한 줄 보낸다.
- 예약을 보고(예약 목록), 지우고(3번 예약 취소), 멈추고, 지금 돌리는 말을 알아듣는다. AI 없이 답한다.
- Mac 이 꺼져 있어 때를 놓쳤으면: 2시간 안이면 늦게라도 하고, 더 지났으면 한 번짜리는 "지금 할까요?"를 묻고 되풀이는 다음 차례로 넘어간다.
- 앞 차례의 일이 아직 안 끝났으면 이번 차례는 건너뛴다(쌓이지 않게).

저장: hub.db 의 sched 표 (이 파일이 만든다). 화면에는 state.schedule 로 나간다. 주소는 GET/POST /schedule.
플롭이 스스로 보내는 말(알림, 예약한 물음의 답, 하루 정리)은 메신저의 "플롭"이 보낸다. 화면과 앱이 이미 알림을 띄우는 길이다.
"""
from __future__ import annotations
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json, re, sys, threading, time
from datetime import datetime, timedelta

import rules
import when

AGENT = "plop"            # 메신저에서 플롭 스스로를 가리키는 이름
MAX_ON = 50               # 켜 둘 수 있는 예약 수
MAX_TEXT = 2000
LATE_OK = 2 * 3600        # 이만큼까지는 늦어도 그대로 한다
ASK_TTL = 7 * 86400       # 놓친 예약을 "지금 할까요?"로 물어 두는 시간
KEEP_DAYS = 14            # 끝난·지운 예약을 표에 남겨 두는 날 수

SCHEMA = """
CREATE TABLE IF NOT EXISTS sched(
  id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, att TEXT, want TEXT, kind TEXT DEFAULT 'run',
  rule TEXT, say TEXT, next REAL, status TEXT DEFAULT 'on', src TEXT, created REAL,
  last REAL, last_note TEXT, last_ref TEXT, runs INTEGER DEFAULT 0, updated REAL);
CREATE INDEX IF NOT EXISTS sched_next ON sched(status, next);
"""

# ---- 알아듣는 말 (줄 전체가 맞을 때만. "식당 예약 취소 방법 알려 줘" 같은 부탁을 가로채지 않게)
_END = r"[\s.!~?？요]*$"
_C_LIST = re.compile(r"^예약(한|된)?\s*(거|것|일|목록|현황)?\s*(이|은|는|들)?\s*((뭐|뭐가|뭐뭐|어떤\s*게)\s*)?(있어|있지|있나|있니|보여\s*줘|보여\s*주세요|알려\s*줘|알려\s*주세요|확인|목록)?" + _END)
_DROP = r"(취소|지워|삭제|없애|빼)\s*(해|해서)?\s*(줘|주세요|줄래)?"
_C_CANCEL_N = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|을|를)?\s*" + _DROP + _END + r"|^예약\s*(\d{1,6})\s*번?\s*(?:은|는|을|를)?\s*" + _DROP + _END)
_C_CANCEL_ALL = re.compile(r"^예약\s*(다|모두|전부|싹)\s*" + _DROP + _END)
_C_CANCEL = re.compile(r"^(방금\s*)?예약\s*(한\s*(거|것)\s*)?" + _DROP + _END)
_C_PAUSE = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|을|를)?\s*(잠깐\s*)?(멈춰|쉬어|꺼|중지해|일시\s*정지해?)\s*(줘|주세요|둬|놔)?" + _END)
_C_RESUME = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|을|를)?\s*(다시\s*)?(켜|시작해|이어|이어서\s*해|살려)\s*(줘|주세요|둬|놔)?" + _END)
_C_RUN = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|을|를)?\s*지금\s*(바로\s*)?(해|돌려|실행해|시작해)\s*(줘|주세요)?" + _END)
# 알림: "열쇠 반납하라고 알려 줘", "회의 알림 줘", "깨워 줘"
_REMIND = [
    (re.compile(r"^(.{1,200}?)\s*(?:하라고|라고|다고|자고)\s*(?:나한테\s*|나에게\s*)?(?:알려|말해|얘기해|알림)\s*(?:줘|주세요|줄래)" + _END), None),
    (re.compile(r"^(.{1,200}?)\s*(?:알림|알람)\s*(?:해|보내|울려|맞춰)?\s*(?:줘|주세요|줄래)" + _END), None),
    (re.compile(r"^(?:나\s*)?(?:좀\s*)?깨워\s*(?:줘|주세요|줄래)" + _END), "일어날 시간이에요"),
]


def _remind_text(rest):
    """알림이면 알릴 말, 아니면 None."""
    for pat, fixed in _REMIND:
        m = pat.match(rest.strip())
        if m:
            return fixed or m.group(1).strip(" ,.")
    return None


def _actionable(rest):
    """때를 뗀 나머지가 혼자서도 부탁으로 서는가 ("내일 9시에 회의 있어"는 예약이 아니다)."""
    return rules.kind(rest) == "task" or bool(rules._TELL.search(rest))


def _obj(word):
    """낱말 뒤에 을/를을 붙인다 (따옴표·괄호는 건너뛰고 마지막 글자의 받침을 본다)."""
    core = word.rstrip("\"')] .!?~")
    ch = core[-1:] or " "
    if "가" <= ch <= "힣":
        return word + ("을" if (ord(ch) - 0xAC00) % 28 else "를")
    return word + ("을" if ch in "013678LMNRlmnr" else "를")


def _iso(ts):
    return datetime.fromtimestamp(ts).strftime("%Y-%m-%dT%H:%M")


class Scheduler:
    def __init__(self, store, worker, tick=20, now=datetime.now):
        self.store, self.worker, self.tick, self.now = store, worker, tick, now
        self.capture = worker.capture       # install 이 바꿔 끼우기 전의 원래 것
        self.extra = {}                     # 다른 조각이 붙이는 종류: kind → fire(row, late) → (적어 둘 말, 참고)
        self.commands = []                  # 다른 조각이 붙이는 말: fn(text) → 답할 글 또는 None
        self.watch = {}                     # 답을 기다리는 예약한 물음: 대화 번호 → (예약 번호, 글)
        self.lock = threading.RLock()
        with store.lock:
            store.db.executescript(SCHEMA)

    # ------------------------------------------------------------ 저장
    def row(self, sid):
        r = self.store.q("SELECT * FROM sched WHERE id=?", (int(sid),))
        return dict(r[0]) if r else None

    def rows(self, where="status IN ('on','paused')", args=()):
        return [dict(r) for r in self.store.q("SELECT * FROM sched WHERE %s ORDER BY (next IS NULL), next, id" % where, args)]

    def public(self, r):
        now = self.now()
        rule = json.loads(r["rule"] or "{}")
        d = {"id": r["id"], "text": r["text"], "title": rules.tidy(r["text"]), "kind": r["kind"], "say": r["say"],
             "repeat": rule.get("type") != "once", "status": r["status"], "runs": r["runs"] or 0}
        if r["next"] and r["status"] in ("on", "paused"):
            d["next"] = _iso(r["next"])
            d["next_say"] = when.say_time(datetime.fromtimestamp(r["next"]), now)
        if r["last"]:
            d["last"] = {"at": _iso(r["last"])}
            if r["last_note"]:
                d["last"]["note"] = r["last_note"]
        if r["want"]:
            d["engine"] = r["want"]
        return d

    def listing(self):
        return [self.public(r) for r in self.rows()]

    def add(self, text, rule, nxt, say, kind="run", src="hub", want=None, att=""):
        """예약 하나를 적는다. 돌려주는 것: 적힌 줄(dict). 너무 많으면 ValueError."""
        text = " ".join(str(text).split())[:MAX_TEXT]
        if len(text) < 2:
            raise ValueError("무엇을 할지가 비어 있어요.")
        if rule.get("type") != "once" and not when.next_after(rule, self.now()):
            raise ValueError("되풀이할 때를 알 수 없어요.")
        with self.lock:
            if self.store.q("SELECT COUNT(*) c FROM sched WHERE status IN ('on','paused')")[0]["c"] >= MAX_ON:
                raise ValueError("예약이 %d개로 가득 찼어요. 안 쓰는 것을 지운 뒤 다시 해 주세요." % MAX_ON)
            now = time.time()
            sid = self.store.x("INSERT INTO sched(text,att,want,kind,rule,say,next,status,src,created,updated) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
                               (text, att or "", want, kind, json.dumps(rule, ensure_ascii=False), say, nxt.timestamp(), "on", src, now, now))
        self.store.changed()
        return self.row(sid)

    def set_status(self, sid, status, note=None):
        r = self.row(sid)
        if not r:
            return None
        nxt = r["next"]
        if status == "on" and r["status"] == "paused":   # 다시 켤 때: 지나간 차례는 건너뛰고 다음 차례부터
            rule = json.loads(r["rule"] or "{}")
            if rule.get("type") != "once" and (not nxt or nxt <= time.time()):
                n = when.next_after(rule, self.now())
                nxt = n.timestamp() if n else None
        self.store.x("UPDATE sched SET status=?, next=?, last_note=COALESCE(?, last_note), updated=? WHERE id=?", (status, nxt, note, time.time(), int(sid)))
        self.store.changed()
        return self.row(sid)

    # ------------------------------------------------------------ 받은 글에서 예약 읽기
    def read_line(self, line, lenient=False):
        """한 줄이 예약이면 {"text","rule","next","say","kind"}, 아니면 None."""
        if rules.is_mine(line) or rules.is_feedback(line):
            return None      # "내일 3시에 병원 가야 해"는 내가 할 일, 플롭에 대한 의견은 피드백
        hit = when.find(line, self.now())
        if not hit:
            return None
        rest = hit["rest"]
        remind = _remind_text(rest)
        if not (remind or hit.get("lenient") or lenient or _actionable(rest)):
            return None
        return {"text": remind or rest, "rule": hit["rule"], "next": hit["next"], "say": hit["say"], "kind": "remind" if remind else "run"}

    def handle(self, text, src="hub", want=None, att=""):
        """받은 글을 먼저 본다. 예약 말(목록·취소…)이거나 때가 붙은 부탁이면 처리하고
        {"say": 답할 글, "schedule": [새로 적은 예약], "rest": 예약이 아닌 나머지 글} 을, 아무것도 아니면 None 을 돌려준다."""
        lines = [x.strip() for x in re.split(r"\n|;", str(text)) if len(x.strip()) > 1]
        if len(lines) == 1:
            say = self.command(lines[0])
            if say is not None:
                return {"say": say, "schedule": [], "rest": ""}
        made, rest, errors = [], [], []
        for line in lines:
            hit = self.read_line(line) if len(line) <= MAX_TEXT else None
            if not hit:
                rest.append(line)
                continue
            try:
                made.append(self.add(hit["text"], hit["rule"], hit["next"], hit["say"], hit["kind"], src, want, att if len(lines) == 1 else ""))
            except ValueError as e:
                errors.append(str(e))
        if not made and not errors:
            return None
        says = [self._made_text(r) for r in made] + errors
        if made:
            says.append("바꾸거나 지우려면 \"예약 목록\", \"%d번 예약 취소\"라고 하면 돼요." % made[-1]["id"])
        return {"say": "\n".join(says), "schedule": [self.public(r) for r in made], "rest": "\n".join(rest)}

    def _made_text(self, r):
        rule = json.loads(r["rule"])
        nxt = when.say_time(datetime.fromtimestamp(r["next"]), self.now())
        what = ("알림 \"%s\"" if r["kind"] == "remind" else "\"%s\"") % r["text"]
        act = "보낼게요" if r["kind"] == "remind" else "시작할게요"
        if rule.get("type") == "once":
            return "예약했어요(%d번). %s에 %s %s." % (r["id"], nxt, _obj(what), act)
        return "예약했어요(%d번). %s %s %s. 첫 차례는 %s이에요." % (r["id"], r["say"] if rule.get("type") == "every" else r["say"] + "에", _obj(what), act, nxt)

    # ------------------------------------------------------------ 예약을 다루는 말
    def list_text(self):
        rows = self.rows()
        if not rows:
            return "예약해 둔 것이 없어요. \"내일 아침 8시에 …\", \"매주 월요일 8시에 …\"처럼 때를 붙여 말하면 예약해요."
        out = ["예약 %d개" % len(rows)]
        for r in rows:
            p = self.public(r)
            line = "%d번. %s: %s" % (p["id"], p["say"] if p["repeat"] else p.get("next_say", p["say"]), "하루 정리" if p["kind"] == "daily" else p["text"])
            if p["repeat"] and p.get("next_say") and p["status"] == "on":
                line += " (다음 %s)" % p["next_say"]
            if p["status"] == "paused":
                line += " (멈춰 둠)"
            out.append(line)
        return "\n".join(out)

    def command(self, line):
        """예약을 다루는 말이면 답할 글, 아니면 None. AI 를 쓰지 않는다."""
        t = " ".join(line.split())
        for fn in self.commands:
            say = fn(t)
            if say is not None:
                return say
        if _C_LIST.match(t):
            return self.list_text()
        m = _C_CANCEL_ALL.match(t)
        if m:
            rows = [r for r in self.rows() if r["kind"] != "daily"]
            for r in rows:
                self.set_status(r["id"], "cancelled")
            return "예약 %d개를 모두 지웠어요." % len(rows) if rows else "지울 예약이 없어요."
        m = _C_CANCEL_N.match(t)
        if m:
            return self._do(int(m.group(1) or m.group(2)), "cancel")
        m = _C_RUN.match(t)
        if m:
            return self._do(int(m.group(1)), "run")
        m = _C_PAUSE.match(t)
        if m:
            return self._do(int(m.group(1)), "pause")
        m = _C_RESUME.match(t)
        if m:
            return self._do(int(m.group(1)), "resume")
        if _C_CANCEL.match(t):
            rows = [r for r in self.rows() if r["kind"] != "daily"]
            if not rows:
                return "지울 예약이 없어요."
            fresh = [r for r in rows if time.time() - r["created"] < 600]
            if len(rows) == 1 or len(fresh) == 1:
                return self._do((fresh or rows)[-1]["id"], "cancel")
            return "어느 예약을 지울까요? \"3번 예약 취소\"처럼 번호로 말해 주세요.\n" + self.list_text()
        return None

    def _do(self, sid, act):
        """번호로 고른 예약에 한 가지를 한다. 돌려주는 것: 답할 글."""
        r = self.row(sid)
        if not r or r["status"] not in ("on", "paused", "missed"):
            return "%d번 예약은 없어요.\n%s" % (sid, self.list_text())
        name = lambda: "%d번 예약(%s)" % (sid, "하루 정리" if r["kind"] == "daily" else rules.tidy(r["text"]))
        if act == "cancel":
            self.set_status(sid, "cancelled")
            return name() + "을 지웠어요."
        if act == "pause":
            self.set_status(sid, "paused")
            return name() + "을 멈춰 뒀어요. \"%d번 예약 다시 켜 줘\"라고 하면 이어 가요." % sid
        if act == "resume":
            r = self.set_status(sid, "on")
            return name() + "을 다시 켰어요." + (" 다음은 %s이에요." % when.say_time(datetime.fromtimestamp(r["next"]), self.now()) if r["next"] else "")
        if act == "run":
            self.fire(r, late=0, manual=True)
            if json.loads(r["rule"] or "{}").get("type") == "once":   # 한 번짜리는 지금 했으니 제때에 또 하지 않는다
                self.store.x("UPDATE sched SET status='done', next=NULL, updated=? WHERE id=?", (time.time(), sid))
                self.store.changed()
            return name() + "을 지금 시작했어요."
        return None

    # ------------------------------------------------------------ 때가 되면
    def start(self):
        threading.Thread(target=self._loop, daemon=True, name="schedule").start()

    def _loop(self):
        while True:
            try:
                self.once()
            except Exception as e:   # 예약 하나가 잘못돼도 시계는 멈추지 않는다 (글 내용은 적지 않음)
                sys.stderr.write("[hub] schedule: %s\n" % type(e).__name__)
            time.sleep(self.tick)

    def once(self):
        """한 번 살핀다: 때가 된 예약 돌리기, 예약한 물음의 답 전하기, 메신저로 온 말 받기, 오래된 줄 치우기."""
        self.store.agent_touch(AGENT, "플롭")
        now = time.time()
        for r in self.rows("status='on' AND next IS NOT NULL AND next<=?", (now,)):
            self._due(r, now)
        self._forward()
        self._inbox()
        self.store.x("DELETE FROM sched WHERE status IN ('done','cancelled','missed') AND updated<?", (now - KEEP_DAYS * 86400,))

    def _due(self, r, now):
        rule = json.loads(r["rule"] or "{}")
        once = rule.get("type") == "once"
        late = now - r["next"]
        nxt = None if once else when.next_after(rule, self.now())
        every = (nxt.timestamp() - now) if nxt else 0
        # 다음 차례를 먼저 적어 둔다 (돌리다 서버가 꺼져도 같은 차례가 두 번 돌지 않게)
        self.store.x("UPDATE sched SET next=?, status=?, updated=? WHERE id=?", (nxt.timestamp() if nxt else None, "on" if nxt else "done", now, r["id"]))
        if r["kind"] != "remind" and late > (LATE_OK if once else min(LATE_OK, every / 2 or LATE_OK)):
            if once:
                self._ask_missed(r, late)
            else:
                self._note(r["id"], "Mac 이 꺼져 있어 %s 차례를 건너뜀" % when.say_time(datetime.fromtimestamp(r["next"]), self.now()))
            self.store.changed()
            return
        if not once and self._still_running(r):
            self._note(r["id"], "앞 차례의 일이 아직 안 끝나 이번 차례를 건너뜀")
            self.store.changed()
            return
        self.fire(r, late)

    def _note(self, sid, note, ref=None, ran=False):
        self.store.x("UPDATE sched SET last_note=?, last=CASE WHEN ? THEN ? ELSE last END, runs=runs+?, last_ref=COALESCE(?, last_ref), updated=? WHERE id=?",
                     (note, 1 if ran else 0, time.time(), 1 if ran else 0, json.dumps(ref) if ref is not None else None, time.time(), sid))

    def _still_running(self, r):
        try:
            jobs = (json.loads(r["last_ref"] or "{}") or {}).get("jobs") or []
        except ValueError:
            return False
        if not jobs:
            return False
        marks = ",".join("?" * len(jobs))
        return bool(self.store.q("SELECT id FROM jobs WHERE id IN (%s) AND status IN ('planning','queued','running')" % marks, tuple(jobs)))

    def fire(self, r, late=0, manual=False):
        """예약 하나를 지금 돌린다. 돌려주는 것: 적어 둔 말."""
        note = "직접 시작" if manual else ("%d분 늦게 시작" % (late // 60) if late >= 300 else "")
        ref = {}
        if r["kind"] == "remind":
            mid = self.store.msg_send(AGENT, "알림: %s%s" % (r["text"], " (%d분 늦음)" % (late // 60) if late >= 300 else ""), kind="alert", label="플롭",
                                      level=2, open="talk")   # 플롭-246: 내가 정해 둔 때(등급 2)
            ref = {"msg": mid}
        elif r["kind"] in self.extra:
            got = self.extra[r["kind"]](r, late)
            note, ref = (got[0] or note), (got[1] or {})
        else:
            out = self.capture(r["text"], "schedule", "auto", r["want"], att=r["att"] or "")
            ref = {"jobs": [p["id"] for p in out.get("parts") or [] if isinstance(p.get("id"), int)]}
            talk = out.get("talk") or {}
            if talk.get("reply_id"):
                ref["talk"] = talk["reply_id"]
                self.watch[talk["reply_id"]] = (r["id"], r["text"])
                if talk.get("id"):   # 대화에 내가 쓴 말처럼 남는 줄에 예약에서 온 것임을 적는다
                    self.store.x("UPDATE talk SET text=? WHERE id=?", ("(예약) " + r["text"], talk["id"]))
        self._note(r["id"], note, ref, ran=True)
        self.store.changed()
        return note

    def _ask_missed(self, r, late):
        """때를 놓친 한 번짜리 예약: 그냥 버리지도, 뒤늦게 멋대로 하지도 않고 묻는다."""
        was = when.say_time(datetime.fromtimestamp(r["next"]), self.now())
        mid = self.store.msg_send(AGENT, "%s에 하기로 한 \"%s\"을 Mac 이 꺼져 있어 못 했어요. 지금 할까요?" % (was, rules.tidy(r["text"])),
                                  kind="ask", options=["지금 하기", "넘어가기"], wait=True, ttl=ASK_TTL, label="플롭")
        self.store.x("UPDATE sched SET status='missed', last_note=?, last_ref=?, updated=? WHERE id=?",
                     ("때를 놓쳐 물어봄", json.dumps({"ask": mid}), time.time(), r["id"]))

    def _forward(self):
        """예약한 물음의 답이 대화에 다 쓰이면 메신저로도 보낸다 (그래야 휴대폰에 알림이 간다)."""
        for tid, (sid, text) in list(self.watch.items()):
            r = self.store.q("SELECT text, done, failed FROM talk WHERE id=?", (tid,))
            if r and not r[0]["done"]:
                continue
            self.watch.pop(tid, None)
            if r and r[0]["text"]:
                self.store.msg_send(AGENT, "예약한 것: %s\n\n%s" % (text, r[0]["text"][:6000]), kind="alert" if r[0]["failed"] else "report", label="플롭")

    def _reply_hook(self, m):
        for fn in list(getattr(self, "reply_hooks", None) or []):
            try:
                if fn(m):
                    return True
            except Exception as e:
                sys.stderr.write("[hub] reply hook: %s\n" % type(e).__name__)
        return False

    def _inbox(self):
        """메신저에서 플롭에게 쓴 말과 누른 보기를 받는다."""
        after = self.store.get("sched_inbox", 0) or 0
        for m in self.store.q("SELECT * FROM msgs WHERE agent=? AND dir='out' AND id>? ORDER BY id LIMIT 20", (AGENT, after)):
            self.store.set("sched_inbox", m["id"])
            text = (m["text"] or "").strip()
            hit = None
            if m["reply_to"]:
                hit = next((r for r in self.rows("status='missed'") if (json.loads(r["last_ref"] or "{}") or {}).get("ask") == m["reply_to"]), None)
            if hit:
                if text.startswith("지금"):
                    self.fire(hit, manual=True)
                    self.store.x("UPDATE sched SET status='done', updated=? WHERE id=?", (time.time(), hit["id"]))
                    self.store.msg_send(AGENT, "\"%s\"을 지금 시작했어요." % rules.tidy(hit["text"]), label="플롭", level=5)   # 내 답에 대한 대답: 울리지 않음 (플롭-246)
                else:
                    self.store.x("UPDATE sched SET status='cancelled', last_note='놓친 뒤 넘어감', updated=? WHERE id=?", (time.time(), hit["id"]))
                    self.store.msg_send(AGENT, "넘어갔어요.", label="플롭", level=5)
                self.store.changed()
                continue
            if m["reply_to"] and self._reply_hook(m):   # 다른 조각이 낸 물음(제안의 '적용할까요?' 등)의 답은 그 조각이 받는다
                continue
            if not text:
                continue
            got = self.handle(text[:8000], "hub")
            rest = got["rest"] if got else text[:8000]
            if got:
                self.store.msg_send(AGENT, got["say"], label="플롭", level=5)
            if rest:   # 예약 말이 아닌 것은 보통 부탁으로 넣는다 (예약은 위에서 이미 적었으니 원래 문으로)
                self.capture(rest, "hub", "auto", None, att="")
                self.store.msg_send(AGENT, "받았어요. 대화와 일 목록에서 이어 갈게요.", label="플롭", level=5)


# ------------------------------------------------------------ 서버에 붙이기
def install(store, worker, routes, bad, tick=None):
    """서버가 켜질 때 한 번 부른다. 받은 글을 먼저 보게 worker.capture 를 감싸고, state.schedule 과 주소를 붙이고, 시계를 돌린다."""
    import os
    sch = Scheduler(store, worker, tick=float(tick or os.environ.get("HUB_SCHED_TICK") or 20))
    inner = worker.capture

    def capture(text, src, mode="auto", want=None, att="", **kw):
        """kw: 다른 조각이 더한 이름 붙은 값(같이 묻기의 many 등). 손대지 않고 그대로 넘긴다."""
        got = None
        if src != "schedule" and not kw.get("many"):   # 여러 AI 에게 같이 묻는 말은 예약으로 읽지 않는다
            try:
                got = sch.handle(text, src, want, att)
            except Exception as e:    # 예약 읽기가 잘못돼도 부탁은 그대로 받는다
                sys.stderr.write("[hub] schedule handle: %s\n" % type(e).__name__)
        if not got:
            return inner(text, src, mode, want, att=att, **kw)
        out = inner(got["rest"], src, mode, want, att=att, **kw) if got["rest"] else {"parts": []}
        me = store.add_talk("me", str(text).strip()) if not got["rest"] else None
        reply = store.add_talk("hub", got["say"])
        if not out.get("talk"):
            out["talk"] = {"id": me or reply, "reply_id": reply}
        if got["schedule"]:
            out["schedule"] = got["schedule"]
        store.changed()
        return out

    worker.capture = capture
    extra = lambda: {"schedule": sch.listing()}
    if hasattr(store, "state_fns"):
        store.state_fns.append(extra)
    else:                           # 저장소에 덧붙이는 자리가 없는 판: state() 를 감싼다
        def state_plus(out):
            try:
                out.update(extra())
            except Exception as _oops_e:
                oops.note(_oops_e)
        hooks.post(store, "state", state_plus, by="schedule")

    def body_when(d):
        """{"text", "when"} 또는 때가 든 {"text"} → 읽은 예약. 못 읽으면 400."""
        text = d.get("text")
        if not isinstance(text, str) or len(text.strip()) < 2:
            raise bad(400, "무엇을 할지(text)가 비어 있어요.")
        if len(text) > MAX_TEXT:
            raise bad(413, "글이 너무 길어요. %d자까지 받아요." % MAX_TEXT)
        if isinstance(d.get("when"), str) and d["when"].strip():
            got = when.read(d["when"].strip()[:200], sch.now())
            if not got:
                raise bad(400, "언제인지(when) 알아듣지 못했어요. \"내일 아침 8시\", \"매주 월요일 8시\", \"2026-12-01T08:00\"처럼 적어 주세요.")
            remind = _remind_text(text)
            return {"text": remind or text.strip(), "rule": got["rule"], "next": got["next"], "say": got["say"], "kind": "remind" if remind else "run"}
        hit = sch.read_line(text.strip(), lenient=True)
        if not hit:
            raise bad(400, "글에서 때를 찾지 못했어요. when 을 따로 보내거나 \"내일 아침 8시에 …\"처럼 적어 주세요.")
        return hit

    def r_list(h, qs):
        return {"schedule": sch.listing()}

    def r_new(h, qs):
        d = h.body()
        hit = body_when(d)
        want = d.get("engine") if isinstance(d.get("engine"), str) and re.match(r"^[A-Za-z0-9_-]{1,40}$", d["engine"]) else None
        try:
            r = sch.add(hit["text"], hit["rule"], hit["next"], hit["say"], hit["kind"], "hub", want)
        except ValueError as e:
            raise bad(409, str(e))
        return {"item": sch.public(r), "say": sch._made_text(r)}

    def r_act(h, qs, sid, act):
        h.body()
        r = sch.row(sid)
        if not r or r["status"] not in ("on", "paused", "missed"):
            raise bad(404, "그 예약은 없어요.")
        say = sch._do(int(sid), act)
        r = sch.row(sid)
        return {"ok": True, "say": say, "item": sch.public(r)}

    def r_edit(h, qs, sid):
        d = h.body()
        r = sch.row(sid)
        if not r or r["status"] not in ("on", "paused"):
            raise bad(404, "그 예약은 없어요.")
        text, rule, nxt, say = r["text"], r["rule"], r["next"], r["say"]
        if isinstance(d.get("when"), str) and d["when"].strip():
            got = when.read(d["when"].strip()[:200], sch.now())
            if not got:
                raise bad(400, "언제인지(when) 알아듣지 못했어요.")
            rule, nxt, say = json.dumps(got["rule"], ensure_ascii=False), got["next"].timestamp(), got["say"]
        if isinstance(d.get("text"), str) and len(d["text"].strip()) >= 2 and r["kind"] != "daily":
            text = " ".join(d["text"].split())[:MAX_TEXT]
        store.x("UPDATE sched SET text=?, rule=?, next=?, say=?, updated=? WHERE id=?", (text, rule, nxt, say, time.time(), int(sid)))
        store.changed()
        return {"ok": True, "item": sch.public(sch.row(sid))}

    routes += [(r"/schedule", "GET", r_list), (r"/schedule", "POST", r_new),
               (r"/schedule/(\d+)/(cancel|pause|resume|run)", "POST", r_act), (r"/schedule/(\d+)", "POST", r_edit)]
    try:
        store.agent_set(AGENT, label="플롭", commands=[{"cmd": "예약 목록", "desc": "예약해 둔 것 보기"}, {"cmd": "하루 정리", "desc": "오늘 정리를 지금 보기"}])
    except Exception as _oops_e:
        oops.note(_oops_e)
    sch.start()
    return sch
