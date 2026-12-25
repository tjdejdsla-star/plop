# -*- coding: utf-8 -*-
"""메모: 담기 → 곱씹기 → 꺼내 묻기 (memo-1210, 2026-12-10 사용자 "이대로 만들기", 기획·시안.

링크만 보내거나 "메모: …"라고 적으면 plop 은 바로 길게 답하지 않고 조용히 담는다("담아 뒀어요" 한 줄).
뒤에서 가벼운 AI 가 읽고, 지금 하는 일에 비추어 따져 본 생각(요지·쓸 곳·드는 품·걸리는 것·해 본다면)을 메모 옆에 적어 둔다.
지금 해도 좋은 것만 plop 이 먼저 꺼내 '내 차례' 카드로 묻는다. 꺼내는 기준은 넷 모두다.
  1 쓸 곳이 분명하다      살아 있는 프로젝트에 닿는다
  2 작고 되돌릴 수 있다   설치·결제·보내기·지우기·운영 서버가 끼지 않는다
  3 지금이 때다           닿는 프로젝트의 줄이 요즘 움직였거나, 날짜가 가깝거나, 같은 얘기가 세 번째다
  4 방해가 아니다         하루 하나, 내 차례가 셋을 넘으면 미루고, 조용한 시간에는 묻지 않는다
"더 두기"를 고르면 사정이 바뀔 때까지 다시 묻지 않고, 그만큼 꺼내는 눈높이가 올라간다(적용하면 조금 내려간다).

합친 것(같은 표 memos 를 쓴다. 따로 두 벌 만들지 않는다)
- 링크 메모장(linkmemo.py, 일 459): 저장·찾기·적용은 그대로 쓰고, 이 파일이 상태(state)와 생각(think)·기록(log)을 얹는다.
  대화 답 끝의 긴 메모 안내와 바로 붙던 적용 제안 단추는 없앤다(답에서 떼어 메모의 생각으로만 남긴다).
- plop 이 찾아 둔 것(suggest.py)의 보관: 보관하면 메모로 들어온다(origin=found). "이렇게 적용해 볼까요?" 카드는 내지 않고 위 기준으로만 꺼낸다.
따로 두는 것: 나를 기억하기(aboutme), 일정(keep), 받아 둔 말(held), 피드백.

상태 state: reading(읽는 중) · kept(담아 둠) · out(plop 의 제안) · applied(적용함) · folded(보관)
화면 낱말(2026-12-17): 접어 두기 → 보관, 되돌리기는 "다시 담기", 더 두기 → 나중에, plop 이 꺼냈어요 → plop 의 제안.
지우기: 메모를 trash_memos 로 옮겨 30일 동안 되살릴 수 있다(줄·프로젝트의 '최근 삭제된 항목'과 한 목록, trash.py).
내일 알려 주기: 메모는 담아 둔 채 알림만 건다(remind 칸). 적용함은 AI 에게 맡긴 것만.
저장: memos 표에 칸을 더한다(state, origin, body, think, log, fresh, grp, out_*, later_*, pondered_at, ponder_n, redo, try_at, tries).
      묶음 이름은 kv memo_groups, 눈높이는 kv memo_tune, 하루 하나는 kv memo_out.
API  GET /memos · POST /memos {text, files?} · GET /memos/<n> · POST /memos/<n>/apply|later|fold|unfold|note|seen|relook
     GET /memos/<n>/files/<i>  붙인 사진·파일 하나(플롭-526). files 는 /capture 와 같은 꼴, note 에도 붙일 수 있다.
     (예전 /archive·/restore 는 fold·unfold 와 같다) 줄의 need.kind = "memo" (acts apply·later).
     state.memos = {n, out, fresh, reading, apply_n, recent_at}.
설정(config.json "memo"): {"on": true, "quiet": true, "per_hour": 6, "per_day": 30, "out_per_day": 1, "max_turns": 3, "fit": 70,
     "live_days": 14, "move_hours": 48, "rest_hours": 3, "offer": false}   rest_hours: 담은 뒤 이만큼은 꺼내 묻지 않는다(보내자마자 되묻지 않게).   offer 를 true 로 하면 '찾아 둔 것'이 예전처럼 스스로 적용 카드를 낸다(기본은 안 냄)
"""
from __future__ import annotations
from contextlib import suppress

import oops  # c1-1210
import json, os, re, sys, threading, time

import linkmemo
import plain
import aboutme, config, dropin, keep, notice, route, rules, schedule, usage

COLS = [("state", "TEXT"), ("origin", "TEXT"), ("body", "TEXT DEFAULT ''"), ("think", "TEXT"), ("log", "TEXT"), ("fresh", "INTEGER DEFAULT 0"),
        ("grp", "TEXT"), ("out_at", "REAL"), ("out_thread", "INTEGER"), ("later_at", "REAL"), ("later_n", "INTEGER DEFAULT 0"),
        ("later_sig", "TEXT"), ("pondered_at", "REAL"), ("ponder_n", "INTEGER DEFAULT 0"), ("redo", "INTEGER DEFAULT 0"),
        ("try_at", "REAL"), ("tries", "INTEGER DEFAULT 0"), ("files", "TEXT"), ("reason", "TEXT"), ("remind", "TEXT")]   # memowhy-1210 reason: 공유하며 적은 '보낸 이유'
DEFAULT = {"on": True, "quiet": True, "per_hour": 6, "per_day": 30, "out_per_day": 1, "max_turns": 3, "fit": 70, "live_days": 14,
           "move_hours": 48, "timeout": 420, "offer": False, "rest_hours": 3}
STATES = ("reading", "kept", "out", "applied", "folded")
LIVE = ("reading", "kept", "out")
GROUPS, TUNE, OUT, MIG = "memo_groups", "memo_tune", "memo_out", "memo_migrated"
LATER_REST = 3 * 86400        # "나중에" 뒤 적어도 이만큼은 다시 묻지 않는다(그 뒤에도 사정이 바뀌어야)
RELOOK_EVERY = 7 * 86400      # 같은 메모를 저절로 다시 보는 것은 일주일에 한 번까지
RELOOK_MAX = 6
DATE_NEAR = 3 * 86400
LOG_MAX = 24
RISKY = re.compile(r"설치|인스톨|install|결제|구매|구독|송금|이체|보내|전송|발송|게시|올리기|업로드|삭제|지우|배포|운영\s*서버|push|deploy", re.I)
LINK_TYPES = ("youtube", "web", "instagram", "pinterest", "gdoc", "pdf", "image", "media")
_NOTE_TAIL = re.compile(r"\s*(?:라고|이라고|를|을)?\s*(?:" + linkmemo._MEMO_SAVE_RE.pattern + r")[\s.!~?？요]*$", re.I)
_SHARE = re.compile(r"Take a look!?|Check (?:this|it) out!?|Look at this!?|이\s*(?:GIF|핀|아이디어)(?:를|을)?\s*(?:확인해\s*)?보세요\.*|"
                    r"[\U0001F300-\U0001FAFF\u2600-\u27BF\uFE0F]")      # 공유 단추가 붙이는 문구와 그림 글자는 말로 치지 않는다
_lock = threading.RLock()
_wake = threading.Event()
_S = {"store": None, "worker": None, "srv": None, "runs": [], "busy": None}
_ASK = None       # 시험용: (worker, store, memo, prompt, drop) → (답 글|None, 누가)


def _now():
    return time.time()


def _one(s, n=None):
    t = " ".join(str(s or "").split())
    return t[:n] if n else t


def conf():
    try:
        over = config.get().get("memo") or {}
    except Exception:
        over = {}
    c = dict(DEFAULT)
    c.update({k: v for k, v in over.items() if k in DEFAULT})
    return c


# ------------------------------------------------------------ 표
def ensure(store):
    linkmemo.ensure(store)
    if getattr(store, "_memo_ready", False):
        return
    with _lock:
        have = [r[1] for r in store.q("PRAGMA table_info(memos)")]
        for name, kind in COLS:
            if name not in have:
                store.x("ALTER TABLE memos ADD COLUMN %s %s" % (name, kind))
        store.x("CREATE INDEX IF NOT EXISTS memos_state ON memos(state, updated)")
        store._memo_ready = True
    migrate(store)


def migrate(store):
    """예전 메모장 줄에 상태와 기록을 채운다(한 번). 생각은 예전에 적힌 요약·적용 줄을 그대로 옮기고, 새 눈으로는 천천히 다시 본다."""
    rows = store.q("SELECT * FROM memos WHERE state IS NULL")
    for r in rows:
        d = dict(r)
        ap = _json(d.get("applied"), {})
        st = "applied" if (isinstance(ap, dict) and (ap.get("jobs") or ap.get("line"))) else ("folded" if d.get("archived") else "kept")
        props = linkmemo._load_proposals(d.get("proposals"))
        step = d.get("apply_plan") or (props[0]["idea"] if props else "")
        prog = d.get("program") or (props[0].get("program") if props else "") or ""
        think = {"gist": d.get("summary") or "", "line": _one(d.get("intent") or "", 60), "project": prog or None,
                 "where": prog or "아직 없어요", "step": step, "old": True}
        log = [{"at": d.get("created") or _now(), "text": "담았어요."}]
        if st == "applied":
            log.append({"at": (ap.get("at") if isinstance(ap, dict) else None) or d.get("updated") or _now(), "text": "일로 넘겼어요."})
        store.x("UPDATE memos SET state=?, origin=?, think=?, log=?, fresh=0, ponder_n=0, pondered_at=? WHERE id=?",
                (st, "note" if d.get("kind") == "note" else "link", json.dumps(think, ensure_ascii=False),
                 json.dumps(log, ensure_ascii=False), d.get("updated") or _now(), d["id"]))
    if rows:
        store.changed()
    if not store.get("memo_bare_titles"):      # 한 번: 제목이 주소뿐인 링크 메모는 읽어 둔 제목을 붙이고, 없으면 담아 둔 것만 다시 읽게 한다
        n = 0
        for r in store.q("SELECT id, url, source, title, state, think FROM memos WHERE IFNULL(url,'')<>''"):
            d = dict(r)
            if not _bare_title(d):
                continue
            t = _one(_json(d.get("think"), {}).get("title") or "", 100)
            if t and not _bare_title(dict(d, title=t)):
                store.x("UPDATE memos SET title=? WHERE id=?", (t, d["id"]))
                n += 1
            elif d.get("state") == "kept":
                store.x("UPDATE memos SET redo=1, try_at=NULL WHERE id=?", (d["id"],))
                n += 1
        store.set("memo_bare_titles", {"n": n, "at": _now()})
        if n:
            store.changed()


def _json(raw, default):
    if not raw:
        return default
    try:
        v = json.loads(raw) if isinstance(raw, str) else raw
    except (TypeError, ValueError):
        return default
    return v if isinstance(v, type(default)) else default


def row(store, mid):
    r = store.q("SELECT * FROM memos WHERE id=?", (int(mid),))
    return dict(r[0]) if r else None


def _sync(store, every=0):
    """메모장 옛 길(말로 적용·보관, 링크가 든 일)로 생기거나 바뀐 것도 상태에 맞춘다."""
    if every and _now() - _S.get("sync", 0) < every:
        return
    _S["sync"] = _now()
    migrate(store)
    if store.q("SELECT 1 FROM memos WHERE (IFNULL(applied,'') LIKE '%\"jobs\": [%' AND IFNULL(applied,'') NOT LIKE '%\"jobs\": []%' AND state IN ('reading','kept','out')) "
               "OR (archived=1 AND state!='folded') OR (archived=0 AND state='folded') LIMIT 1"):
        store.x("UPDATE memos SET state='applied' WHERE IFNULL(applied,'') LIKE '%\"jobs\": [%' AND IFNULL(applied,'') NOT LIKE '%\"jobs\": []%' AND state IN ('reading','kept','out')")
        store.x("UPDATE memos SET state='folded' WHERE archived=1 AND state!='folded'")
        store.x("UPDATE memos SET state='kept' WHERE archived=0 AND state='folded'")


_REMINDED = re.compile(r"알려 드리기로 했어요\.$|^알림을 지우셨어요\.$")   # 켜고 끈 알림은 지금 걸린 것만 알림 칸에 보인다. 기록에는 늘어놓지 않는다


def _log(store, mid, text, at=None, who=None, say=None):
    """기록 한 줄. who: me(덧붙인 말)·plop(그 말에 한 답) — 화면이 입력창 옆 주고받기로 따로 보인다(플롭-820)."""
    one = {"at": at or _now(), "text": _one(text, 200)}
    if who:
        one["who"] = who
    if say:
        one["say"] = _one(say, 600)
    with _lock:   # 읽고-붙이고-쓰기를 한 번에: 메모 스레드와 덧붙인 말이 겹치면 한 줄이 사라지던 것(12-17 점검 중간)
        m = row(store, mid)
        if not m:
            return
        log = _json(m.get("log"), [])
        log.append(one)
        store.x("UPDATE memos SET log=? WHERE id=?", (json.dumps(log[-LOG_MAX:], ensure_ascii=False), int(mid)))


_NOTE_HEAD = "덧붙이셨어요: "


def _talk(log):
    """기록에서 덧붙인 말과 plop 의 답을 짝지어 꺼낸다(옛 '덧붙이셨어요:' 줄도). → [{"me", "re", "at"}]"""
    out = []
    for x in log or []:
        t = x.get("text") or ""
        if x.get("who") == "me" or (not x.get("who") and t.startswith(_NOTE_HEAD)):
            out.append({"me": x.get("say") or t[len(_NOTE_HEAD):], "re": None, "at": x.get("at")})
        elif x.get("who") == "plop" and out and out[-1]["re"] is None:
            out[-1]["re"] = t
    return out


def _unanswered(m):
    """아직 답하지 않은 덧붙인 말들(마지막 답 뒤의 것)."""
    talk = _talk(_json(m.get("log"), []))
    left = []
    for x in reversed(talk):
        if x["re"] is not None:
            break
        left.append(x["me"])
    return list(reversed(left))


def _day(ts):
    t = time.localtime(ts or 0)
    return "%d월 %d일" % (t.tm_mon, t.tm_mday)


# ------------------------------------------------------------ 붙인 것(플롭-526, 12-10 사용자 "메모에서도 사진등 첨부할 수 있어야함")
# 대화창과 같은 길: server.save_files 가 _AI작업실/첨부/날짜/ 에 저장하고 [첨부] 글을 돌려주면, 그 줄을 읽어 메모의 files 칸(JSON)에 둔다.
# 화면은 GET /memos/<n>/files/<i> 로 다시 연다(자리는 표에서만 꺼내므로 주소로 다른 파일에 닿을 수 없다).
FILE_MAX = 20
_FILE_VIEW = {".jpg": "image", ".jpeg": "image", ".png": "image", ".webp": "image", ".gif": "image", ".pdf": "pdf",
              ".txt": "text", ".md": "text", ".csv": "text", ".webm": "audio", ".m4a": "audio", ".aac": "audio",
              ".mp3": "audio", ".wav": "audio", ".ogg": "audio"}
_ATT_ONE = re.compile(r"^- (사진|음성|문서): (\S.*?)\s*$")
_ATT_VID = re.compile(r"^- 영상 [^:\n]*: 기록 (\S+)")
_ATT_SCENE = re.compile(r"^\s+장면 \d+장: (.+)$")


def files_from_att(att, sent=None):
    """server.save_files 가 돌려준 [첨부] 글 → [{"kind": 사진|음성|문서|영상, "path", "name"}]. sent: 보낸 files(이름을 붙이려고, 같은 차례)."""
    out, sent = [], [f for f in (sent or []) if isinstance(f, dict)]
    lines = str(att or "").splitlines()
    for i, line in enumerate(lines):
        m, v = _ATT_ONE.match(line), _ATT_VID.match(line)
        if not (m or v):
            continue
        given = sent[len(out)] if len(out) < len(sent) else {}
        name = os.path.basename(str(given.get("name") or "")).strip()[:120]
        if m:
            out.append({"kind": m.group(1), "path": m.group(2), "name": name or os.path.basename(m.group(2))})
            continue
        scene = _ATT_SCENE.match(lines[i + 1]) if i + 1 < len(lines) else None    # 영상은 원본을 지우고 장면만 남긴다: 첫 장면을 보인다
        first = scene.group(1).split(", ")[0].strip() if scene else ""
        out.append({"kind": "영상", "path": first or v.group(1), "name": "영상 장면"})
    return out


def _files(m):
    got = _json((m or {}).get("files"), [])
    return [f for f in got if isinstance(f, dict) and f.get("path")]


def files_public(m):
    """화면에 줄 붙인 것 목록. view: 결과 보기 창의 종류(image·pdf·text·audio·file)."""
    out = []
    for i, f in enumerate(_files(m)):
        ext = os.path.splitext(str(f["path"]))[1].lower()
        out.append({"n": i, "kind": f.get("kind") or "문서", "name": f.get("name") or os.path.basename(f["path"]),
                    "view": _FILE_VIEW.get(ext, "file"), "url": "/memos/%d/files/%d" % (int(m["id"]), i)})
    return out


def files_label(files):
    """사진 2장 · 파일 1개 처럼 짧게."""
    c = {}
    for f in files or []:
        k = f.get("kind") or "문서"
        c[k] = c.get(k, 0) + 1
    parts = [("%s %d%s" % ("파일" if k == "문서" else k, n, "장" if k == "사진" else "개")) for k, n in c.items()]
    return " · ".join(parts)


def attach(store, mid, files):
    """메모에 붙인 것을 더한다(앞의 것은 그대로). 기록에 한 줄."""
    if not files:
        return
    m = row(store, mid)
    if not m:
        return
    got = (_files(m) + list(files))[-FILE_MAX:]
    store.x("UPDATE memos SET files=? WHERE id=?", (json.dumps(got, ensure_ascii=False), int(mid)))
    _log(store, mid, "%s 붙였어요." % files_label(files))


# ------------------------------------------------------------ 보이는 모양
def groups(store):
    g = store.get(GROUPS, None) or {}
    out = []
    for gid, d in g.items():
        n = store.q("SELECT COUNT(*) c FROM memos WHERE grp=? AND state IN ('reading','kept','out')", (gid,))[0]["c"]
        if n >= 2:
            out.append({"id": gid, "title": d.get("title") or "", "line": d.get("line") or "", "n": n})
    return out


def _thread_title(store, tid):
    if not tid:
        return None
    r = store.q("SELECT title FROM threads WHERE id=?", (int(tid),))
    return (r[0]["title"] or None) if r else None


def public(store, r, full=False):
    d = dict(r)
    out = linkmemo.public(d, store, full=full)
    th = _json(d.get("think"), {})
    st = d.get("state") if d.get("state") in STATES else "kept"
    line = th.get("line") or ""
    if st == "reading":
        line = "읽고 있어요."
    where = th.get("where") or "아직 없어요"
    cost, step = th.get("cost") or "", th.get("step") or ""
    # 쓸 곳이 '구상'인 메모(지시문 규칙: 구상은 드는 품·해 본다면을 비운다)는 저장돼 있던 값도 내보내지 않는다
    dormant = "구상" in where
    act = (th.get("act") or "") if step else ""   # 1217: 적용 단추 이름(지금 단계에 맞게). 비면 화면이 "지금 하기"
    if dormant:
        cost, step, act = "", "", ""
    out.update({"state": st, "origin": d.get("origin") or ("note" if d.get("kind") == "note" else "link"), "say": d.get("body") or "",
                "fresh": bool(d.get("fresh")) and st in ("kept", "out"), "line": line, "gist": th.get("gist") or out.get("summary") or "",
                "where": where, "cost": cost, "block": th.get("block") or "", "step": step, "act": act,
                "group": d.get("grp") or None, "files": files_public(d), "reason": d.get("reason") or "",   # memowhy-1210 보낸 이유
                "log": [dict({"day": _day(x.get("at")), "at": x.get("at"), "text": x.get("text") or ""}, **({"who": x["who"]} if x.get("who") else {}))
                        for x in _json(d.get("log"), []) if not _REMINDED.search(x.get("text") or "")]})
    # 플롭-820: 덧붙인 말과 답(입력창 옆에 보인다). wait: plop 이 다시 보는 중, stuck: 다시 보려다 못 해 곧 또 본다
    talk = _talk(_json(d.get("log"), []))
    waiting = bool(talk) and talk[-1]["re"] is None and bool(d.get("redo")) and st in LIVE
    out["talk"] = [{"me": x["me"], "re": x["re"], "day": _day(x.get("at")), "at": x.get("at")} for x in talk[-3:]]
    out["talk_wait"] = waiting
    out["talk_stuck"] = waiting and int(d.get("tries") or 0) > 0
    if talk and out["say"]:     # 덧붙인 말은 위 '함께 적은 말'에 섞어 보이지 않는다(입력창 옆에 따로 보인다)
        said = {x["me"] for x in talk}
        out["say"] = "\n".join(s for s in out["say"].split("\n") if s.strip() not in said).strip()
    if dormant:   # 구상 메모는 적용하기 제안을 내지 않는다(웹·앱 모두 빈 값이면 단추가 안 뜬다)
        out["proposals"], out["apply_plan"] = [], ""
        if out.get("action") == "apply":
            out["action"] = "memo"
    out["who"] = who(d)   # 822 "mine" = 사람이 몸으로 하는 걸음. 적용하기가 묻지 않고 내일 알림으로 간다
    rm = _remind_of(store, d) if d.get("remind") else None
    if rm:      # 걸어 둔 알림(아직 안 울림). 지우기는 POST /memos/:id/unremind
        out["remind"] = {"line": rm.get("line") or "", "day": rm.get("day"), "sched": rm.get("sched")}
    if st == "out":
        out["ask"] = th.get("ask") or ""
        out["why"] = th.get("out_why") or th.get("why") or ""
        out["thread_id"] = d.get("out_thread")
    tid = None
    if st == "applied":
        ap = _json(d.get("applied"), {})
        for jid in (ap.get("jobs") or [])[:1]:
            try:
                import dispatch
                tid = dispatch.mapped(store, "job", int(jid))
            except Exception:
                tid = None
        tid = tid or d.get("out_thread")
    if tid:
        out["thread_id"], out["thread"] = tid, _thread_title(store, tid)
    # '다른 곳에 쓴다면'이 '해 본다면'과 같은 문장을 다시 내지 않게 한다(글자 공백·끝 마침표 무시)
    key = re.sub(r"[\s.]", "", out["step"] or "")
    if key and out.get("proposals"):
        out["proposals"] = [p for p in out["proposals"] if re.sub(r"[\s.]", "", p.get("idea") or "") != key]
    return out


def listing(store, q="", state="", kind="", limit=300):
    """state: 비우면 접은 것만 빼고(예전 메모장 화면과 같게), all 이면 전부, kept 는 읽는 중·담아 둠·꺼낸 것."""
    ensure(store)
    _sync(store)
    rows = [dict(r) for r in store.q("SELECT * FROM memos ORDER BY updated DESC LIMIT ?", (max(1, min(int(limit or 300), 500)),))]
    ql = _one(q).lower()
    items = []
    for r in rows:
        rs = r.get("state") if r.get("state") in STATES else "kept"
        if (not state and rs == "folded") or (state and state != "all" and rs != state and not (state == "kept" and rs in LIVE)):
            continue
        if kind and (r.get("kind") or "web") != kind:
            continue
        if ql and ql not in " ".join(str(r.get(k) or "") for k in ("title", "summary", "body", "program", "tags", "think")).lower():
            continue
        items.append(public(store, r))
    rank = {"out": 0, "reading": 1}
    items.sort(key=lambda x: (rank.get(x["state"], 2), 0 if x.get("pinned") else 1, 0 if x["fresh"] else 1, -(x.get("updated") or 0)))
    c = dict(linkmemo.counts(store))
    c.update(seg(store))
    out_id = next((x["id"] for x in items if x["state"] == "out"), None)
    return {"items": items, "groups": groups(store), "out": out_id, "counts": c, "seg": seg(store),
            "programs": [p["name"] for p in linkmemo.programs(store)]}


def seg(store):
    c = {"kept": 0, "applied": 0, "folded": 0, "reading": 0, "out": 0, "fresh": 0}
    for r in store.q("SELECT state, fresh, COUNT(*) c FROM memos GROUP BY state, fresh"):
        st = r["state"] if r["state"] in STATES else "kept"
        if st in LIVE:
            c["kept"] += r["c"]
            if st != "kept":
                c[st] += r["c"]
            if r["fresh"] and st != "reading":
                c["fresh"] += r["c"]
        else:
            c[st] += r["c"]
    return c


def brief(store):
    """state.memos: 서랍 '메모' 줄의 수와 방울 모양에 쓴다."""
    ensure(store)
    _sync(store, every=20)
    s = seg(store)
    r = store.q("SELECT MAX(updated) u FROM memos WHERE state IN ('reading','kept','out')")
    o = store.q("SELECT id FROM memos WHERE state='out' ORDER BY out_at DESC LIMIT 1")
    return {"n": s["kept"], "out": (o[0]["id"] if o else None), "fresh": s["fresh"], "reading": s["reading"],
            "apply_n": s["out"], "recent_at": (r[0]["u"] if r and r[0]["u"] else 0)}


# ------------------------------------------------------------ 담기
def note_of(text):
    """링크 없이 '메모: …'·'… 메모해 둬'처럼 직접 적어 달라는 말이면 적을 글, 아니면 None."""
    t = _one(text)
    if not (4 <= len(t) <= 2000) or linkmemo.find_urls(t):
        return None
    cmd = linkmemo.command(t) if len(t) <= 300 else None
    if cmd:
        return cmd["text"] if cmd.get("op") == "add" else None
    m = linkmemo._C_ADD.match(t)
    if m and len(_one(m.group("x"))) >= 2:
        return _one(m.group("x"))
    m = _NOTE_TAIL.search(t)
    if m:
        body = t[:m.start()].strip(" .,:;\"'")
        if len(re.sub(r"^(이거|이건|이것|그거|저거|방금\s*것?|위\s*내용|이\s*내용)\s*", "", body)) >= 6:
            return body
    return None


def capture(store, text, src="hub", talk_id=None, origin=None, files=None):
    """조용히 담는다. 링크면 링크마다 하나, 아니면 글 하나. → {"ok", "items": [...], "say", "again": 전에 담은 것인가}
    files: files_from_att 꼴. 붙인 것은 첫 메모에 둔다. 글 없이 붙인 것만 와도 메모 하나가 된다."""
    ensure(store)
    body = str(text or "").split("\n\n[첨부]\n")[0].strip()
    if not body and files:
        body = files_label(files)
    urls = linkmemo.find_urls(body)[:6]
    say_part = _one(linkmemo._MEMO_SAVE_RE.sub(" ", linkmemo._URL_RE.sub(" ", body)), 600).strip(" .,:;")
    if len(say_part) < 2:
        say_part = ""
    made, again, why, done = [], False, None, False
    now = _now()
    for u in (urls or [""]):
        nu = linkmemo.norm_url(u) if u else ""
        old = store.q("SELECT id, state FROM memos WHERE norm_url=? ORDER BY archived ASC, id DESC LIMIT 1", (nu,)) if nu else []
        if u:
            res = linkmemo.save_memo(store, url=u, title="", summary="", raw_notes="", talk_id=talk_id)
        else:
            res = linkmemo.save_memo(store, kind="note", title=_one(body, 70), summary=_one(body, 500), raw_notes=body[:linkmemo.RAW_CAP],
                                     talk_id=talk_id)
        if not res.get("ok"):
            why = res.get("why")
            continue
        mid = res["item"]["id"]
        if old:
            again = True
            m = row(store, mid)
            add = (" 덧붙인 말: " + say_part) if say_part and say_part not in (m.get("body") or "") else ""
            st = _unfolded(m) if m.get("state") in ("folded", None) else m["state"]
            done = done or st == "applied"
            store.x("UPDATE memos SET state=?, archived=0, body=TRIM(IFNULL(body,'') || ?), redo=?, try_at=NULL, updated=? WHERE id=?",
                    (st, (" " + say_part) if add else "", 0 if st == "applied" else 1, now, mid))
            _log(store, mid, "다시 보내셨어요." + add, now)
        else:
            store.x("UPDATE memos SET state='reading', origin=?, body=?, think=NULL, fresh=0, ponder_n=0, redo=0, tries=0, try_at=NULL, log=? WHERE id=?",
                    (origin or ("link" if u else "note"), say_part if u else body[:2000],
                     json.dumps([{"at": now, "text": "담았어요."}], ensure_ascii=False), mid))
        made.append(mid)
    if not made:
        return {"ok": False, "why": why or "담을 것이 비어 있어요.", "say": why or "담지 못했어요."}
    if files:
        attach(store, made[0], files)
    store.changed()
    _wake.set()
    say = "담아 뒀어요."
    if again and len(made) == 1:
        say = "전에 담아서 이미 적용한 거예요." if done else "전에 담아 둔 거예요. 다시 볼게요."
    return {"ok": True, "items": [public(store, row(store, m)) for m in made], "say": say, "again": again}


_ASKS = re.compile(r"(?:[은는던]가|[한된간될]가|나|까|냐|니|궁금\S*)[\s.!~]*$")


def asks(why):
    """공유 창에 적은 말이 담는 까닭이 아니라 답을 바라는 물음이나 부탁인가."""
    why = str(why or "").strip()
    return bool(why) and (rules.kind(why) in ("ask", "task") or bool(_ASKS.search(why)))


def take_shared(store, text, memo_d, files=None):
    """memowhy-1210 공유 창에서 온 것: 링크(+ 붙인 것)와 '왜 담는지' 한 줄. 말이 있어도 일로 나누지 않고 메모로 담는다.
    why 는 메모의 reason(보낸 이유)이자 말(body)이 된다. 같은 링크를 다시 담으면 덧붙인 말로 남긴다."""
    ensure(store)
    why = _one(str((memo_d or {}).get("why") or ""), 300).strip()
    body = str(text or "").strip()
    me = store.add_talk("me", body + (("\n" + why) if why else ""))
    with oops.quiet():   # take() 와 같게: 담기만 한 말은 줄로 나누지 않는다
        seen_ids = list(store.get("dispatch_talk_seen") or [])
        seen_ids.append(me)
        store.set("dispatch_talk_seen", seen_ids[-400:])
    got = capture(store, body, "share", talk_id=me, files=files or None)
    ids = [i["id"] for i in got.get("items") or []]
    if got.get("ok") and why:
        now = _now()
        for mid in ids:
            m = row(store, mid) or {}
            if got.get("again"):
                if why not in (m.get("body") or ""):
                    store.x("UPDATE memos SET body=TRIM(IFNULL(body,'') || ?), reason=?, updated=? WHERE id=?", (" " + why, why, now, mid))
                    _log(store, mid, "덧붙인 말: " + why, now)
            else:
                store.x("UPDATE memos SET body=?, reason=?, updated=? WHERE id=?", (why, why, now, mid))
        store.changed()
    extra = {"memo": {"id": ids[0], "n": len(ids)}} if ids else None
    rep = store.add_talk("hub", got.get("say") or "담지 못했어요.", extra=extra)
    store.changed()
    return {"parts": [], "memo": "keep" if got.get("ok") else "fail", "memo_ids": ids, "memo_id": ids[0] if ids else None,
            "say": got.get("say") or got.get("why") or "", "talk": {"id": me, "reply_id": rep}}


def take(worker, text, src, mode, want, att):
    """나누기 전에: 링크만 던졌거나 메모로 적어 달라는 말이면 조용히 담고 capture 결과를 돌려준다. 아니면 None(예전 길)."""
    c = conf()
    if not (c["on"] and c["quiet"]) or mode != "auto" or att:
        return None
    st = worker.store
    body = str(text or "").strip()
    with oops.quiet():
        if aboutme.command(body, has_maybe=False):
            return None
    if linkmemo.find_urls(body):
        try:
            d = dropin.look(body, att) if dropin.settings()["on"] else None
        except Exception:
            d = None
        if not d:
            return None
        left = re.sub(r"[\s.,!?~…:;\-·\"'()\[\]]+", "", _SHARE.sub(" ", d.get("say") or ""))
        keep = linkmemo.only_keeps if plain.read_by_ai(worker, body, src, mode, want) else linkmemo.is_memo_link
        if left and not keep(body):      # "이거 뭐야"·"요약해 줘"처럼 한마디라도 물었으면 예전처럼 바로 답한다
            return None
        if any(i.get("type") not in LINK_TYPES for i in d["items"]):
            return None
        what = body
    else:
        what = note_of(body)
        if not what or (not linkmemo._C_ADD.match(_one(body)) and plain.read_by_ai(worker, body, src, mode, want)):
            return None      # "메모: …" 말고는("회의록 파일로 저장해 줘", "아까 그거 메모해 둬") 대화 AI 가 앞뒤를 읽고 `[적어 두기]` 로 넘긴다
    me = st.add_talk("me", text)
    with oops.quiet():   # 담기만 한 말은 줄로 나누지 않는다(메모마다 새 줄이 생기고, 그 줄을 '닿는 줄'로 잘못 보게 된다)
        seen_ids = list(st.get("dispatch_talk_seen") or [])
        seen_ids.append(me)
        st.set("dispatch_talk_seen", seen_ids[-400:])
    got = capture(st, what, src, talk_id=me)
    extra = {"memo": {"id": got["items"][0]["id"], "n": len(got["items"])}} if got.get("ok") else None
    rep = st.add_talk("hub", got["say"], extra=extra)
    st.changed()
    return {"parts": [], "memo": "keep" if got.get("ok") else "fail", "memo_ids": [i["id"] for i in got.get("items") or []],
            "talk": {"id": me, "reply_id": rep}}


# ------------------------------------------------------------ 곱씹기
@oops.give(list)
def _projects(store):
    return [r[0] for r in store.q("SELECT name FROM projects WHERE state='on'")]


def _project(store, name):
    if not name or str(name).lower() in ("null", "none", "없음"):
        return None
    n = re.sub(r"[\s_\-·]", "", str(name)).lower()
    names = _projects(store)
    with oops.quiet():
        names += [r[0] for r in store.q("SELECT DISTINCT project FROM threads WHERE IFNULL(project,'')!=''") if r[0] not in names]
    for p in names:
        if re.sub(r"[\s_\-·]", "", p).lower() == n:
            return p
    return None


def _prompt(store, worker, m):
    import dispatch
    tmpl = None
    try:
        import worker as W
        tmpl = W.read_prompt("memo.md")
    except Exception:
        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "prompts", "memo.md"), encoding="utf-8") as f:
            tmpl = f.read()
    drop, what = None, ""
    if m.get("url"):
        try:
            drop = dropin.look(m["url"])
        except Exception:
            drop = None
        what = "주소: %s" % m["url"]
    else:
        what = "직접 적은 메모:\n%s" % (m.get("body") or m.get("summary") or m.get("title") or "")
    if m.get("url") and m.get("body"):
        what += "\n함께 적은 말: \"%s\"" % _one(m["body"], 400)
    att = _files(m)
    if att:      # 플롭-526: 붙인 사진·파일도 읽고 따진다(Read 로 연다)
        what += "\n붙인 것(Read 도구로 그 파일을 열어 보고 따진다):\n" + "\n".join("- %s: %s" % (f.get("kind") or "문서", f["path"]) for f in att[:8])
    sent = ""
    if m.get("talk_id"):
        with oops.quiet():
            tid = dispatch.mapped(store, "talk", int(m["talk_id"]))
            t = dispatch.thread(store, tid) if tid else None
            if t and t.get("state") != "hidden":
                sent = "\n[보낸 곳] L%d 줄 '%s'(%s) 안에서 보냈다. 이 줄에 쓰려는 것일 수 있다.\n" % (tid, t.get("title") or "", t.get("project") or "프로젝트 없음")
    others = ["  #%d %s%s" % (r["id"], _one(r["title"], 50), (" (묶음 %s)" % r["grp"]) if r["grp"] else "")
              for r in store.q("SELECT id, title, grp FROM memos WHERE id!=? AND state IN ('kept','out') ORDER BY updated DESC LIMIT 40", (m["id"],))]
    th = _json(m.get("think"), {})
    prev = ""
    if th and not th.get("old") and m.get("ponder_n"):
        prev = "\n[전에 적어 둔 생각] (%s) %s / 쓸 곳: %s / 걸리는 것: %s\n다시 보는 것이니 그 사이 바뀐 사정(줄이 끝났는지, 날짜가 다가왔는지)을 보고 고친다. 바뀐 것이 없으면 line 을 그대로 둔다.\n" % (
            _day(m.get("pondered_at")), th.get("line") or "", th.get("where") or "", th.get("block") or "")
    if m.get("later_at"):
        prev += "(사용자가 %s 에 '나중에'를 골랐다. 사정이 바뀌지 않았으면 fit 을 올리지 않는다.)\n" % _day(m["later_at"])
    asked = _unanswered(m)
    if asked:      # 플롭-820: 덧붙인 말에는 답을 한다(입력창 옆에 보인다)
        prev += ("\n[덧붙인 말] 사용자가 이 메모 화면에서 방금 이렇게 덧붙였다:\n%s\n"
                 "이 말에 바로 하는 답을 JSON 의 \"reply\" 에 한두 문장(해요체, 120자 안)으로 적는다. 물음이면 답을, 부탁이면 할 수 있는지와 첫걸음을 적는다. "
                 "덧붙인 말 때문에 생각이 바뀌면 다른 칸도 고친다.\n") % "\n".join("- \"%s\"" % _one(a, 400) for a in asked[-3:])
    me = ""
    with oops.quiet():
        me = aboutme.context(store, (m.get("title") or "") + " " + (m.get("body") or ""), "talk", learn=False) or ""
    try:
        projects, lines = dispatch.cards_text(store), dispatch.lines_text(store)
    except Exception:
        projects, lines = "  (모름)", "  (모름)"
    text = (tmpl.replace("{what}", what).replace("{projects}", projects).replace("{lines}", lines).replace("{sent}", sent)
            .replace("{others}", "\n".join(others) or "  (없음)").replace("{prev}", prev).replace("{me}", ("\n" + me.strip() + "\n") if me.strip() else "")
            .replace("{today}", time.strftime("%Y-%m-%d (%a)")))
    return text, drop


def _ask_ai(worker, store, m, prompt, drop):
    """가벼운 AI 에게 읽고 따져 보게 한다. 링크는 열어 볼 수 있는 AI 만. → (답 글|None, 누가 또는 못 한 까닭)"""
    if _ASK is not None:
        return _ASK(worker, store, m, prompt, drop)
    fake = os.environ.get("PLOP_MEMO_FAKE")
    if fake:
        with open(fake, encoding="utf-8") as f:
            return f.read(), "시험"
    import worker as W
    from engines.base import Req
    q = m.get("url") or m.get("body") or m.get("title") or ""
    req = dropin.req(drop, q) if drop else route.request(q, role="talk")
    cands, _, _ = worker._choose_talk(req)
    if drop:
        cands = [c for c in cands if worker._can_open(c, req)]
    if not cands:
        return None, "지금은 읽어 볼 수 있는 AI 가 없어요"
    limit = max(int(conf()["timeout"]), dropin.timeout(drop, 240) if drop else 180)
    why = "답을 받지 못했어요"
    for eng, model in cands[:3]:
        system = prompt
        if drop:
            with oops.quiet():
                system += "\n\n[담긴 것을 여는 법]\n" + dropin._item_lines(drop, route.card(eng, model))
        started = _now()
        try:
            rq = Req("talk", "위 안내대로 이 메모를 읽고 따져 본 생각을 JSON 하나로 적어 줘.", system=system, model=model, cwd=W.WORK_DIR, resume=None,
                     tools="read", stream=True, timeout=limit, plop_url=worker.plop_url, data_dir=W.DATA, here=W.HERE)
            rq.web = bool(drop)
            run = eng.start(rq)
            text, result = "", None
            for ev in run.events():
                if ev["t"] == "delta":
                    text += ev["text"]
                elif ev["t"] == "limit":
                    usage.note_rate_limit(store, ev["raw"])
                elif ev["t"] == "result":
                    result = ev
        except Exception as e:
            why = "%s 에서 문제가 생겼어요 (%s)" % (eng.label, type(e).__name__)
            continue
        result = result or {"ok": False, "fail": "other"}
        u = dict(result.get("usage") or {})
        u["ok"] = bool(result.get("ok"))
        with oops.quiet():
            store.add_run(None, "memo", started, u, engine=eng.name, model=model)
        if u["ok"]:
            return (result.get("text") or text), eng.label
        if result.get("fail") == "limit":
            worker._cool(eng, result)
            why = "%s 사용 한도에 닿았어요" % eng.label
    return None, why


def parse(text):
    """AI 답에서 JSON 객체 하나를 꺼내 다듬는다. 못 읽으면 None."""
    s = str(text or "")
    a, b = s.find("{"), s.rfind("}")
    if a < 0 or b <= a:
        return None
    try:
        d = json.loads(s[a:b + 1])
    except ValueError:
        return None
    if not isinstance(d, dict):
        return None
    out = {}
    for k, n in (("title", 100), ("gist", 500), ("line", 80), ("where", 60), ("cost", 60), ("block", 120), ("step", 200), ("act", 16), ("topic", 30),
                 ("ask", 160), ("why", 160), ("reply", 200)):
        v = d.get(k)
        out[k] = _one(v, n) if isinstance(v, str) else ""
    out["act"] = re.sub(r"[^\w\s·]", "", out["act"]).strip()   # 단추 이름: 글자·빈칸만(링크 글에서 온 값이라)
    out["project"] = _one(d.get("project"), 40) if isinstance(d.get("project"), str) else None
    try:
        out["thread"] = int(d["thread"]) if d.get("thread") not in (None, "", "null") else None
    except (TypeError, ValueError):
        out["thread"] = None
    out["small"], out["safe"] = d.get("small") is True, d.get("safe") is True
    out["needs"] = [x for x in (d.get("needs") or []) if x in ("install", "pay", "send", "delete", "prod")] if isinstance(d.get("needs"), list) else []
    try:
        out["fit"] = max(0, min(100, int(float(d.get("fit") or 0))))
    except (TypeError, ValueError):
        out["fit"] = 0
    out["same"] = [int(x) for x in (d.get("same") or []) if isinstance(x, (int, float)) or (isinstance(x, str) and x.isdigit())][:6] \
        if isinstance(d.get("same"), list) else []
    dt = d.get("date")
    out["date"] = dt if isinstance(dt, str) and re.match(r"^\d{4}-\d{2}-\d{2}$", dt) else None
    out["read"] = d.get("read") if d.get("read") in ("all", "part", "none") else "all"
    return out


_LREF_P = re.compile(r"\s*\((?:줄\s*)?L\d+(?:\s*줄)?\)")
_LREF = re.compile(r"(?<![A-Za-z0-9])L(\d+)(?![A-Za-z0-9])(\s*줄)?")


def _no_line_ids(store, text):
    """글에 새어 든 줄 번호(L12)를 줄 이름으로 바꾼다. 사람은 번호를 모른다."""
    t = _LREF_P.sub("", str(text or ""))

    def name(m):
        title = _thread_title(store, int(m.group(1)))
        return ("'%s' 줄" % _one(title, 24)) if title else "그 줄"
    return _LREF.sub(name, t)


def _group(store, mid, th):
    """같은 얘기끼리 묶는다(AI 가 짚은 번호만). 묶음 이름은 주제."""
    same = [x for x in th.get("same") or [] if x != mid]
    rows = [dict(r) for r in store.q("SELECT id, grp FROM memos WHERE id IN (%s) AND state IN ('reading','kept','out')" % ",".join("?" * len(same)),
                                      tuple(same))] if same else []
    if not rows:
        return None
    gid = next((r["grp"] for r in rows if r["grp"]), None) or ("g%d" % min([mid] + [r["id"] for r in rows]))
    ids = [mid] + [r["id"] for r in rows]
    store.x("UPDATE memos SET grp=? WHERE id IN (%s)" % ",".join("?" * len(ids)), (gid,) + tuple(ids))
    g = dict(store.get(GROUPS, None) or {})
    n = store.q("SELECT COUNT(*) c FROM memos WHERE grp=? AND state IN ('reading','kept','out')", (gid,))[0]["c"]
    cur = dict(g.get(gid) or {})
    cur["title"] = cur.get("title") or th.get("topic") or "같은 얘기"
    cur["line"] = "%s 같은 얘기예요." % ("둘이" if n == 2 else "셋이" if n == 3 else "%d개가" % n)
    g[gid] = cur
    store.set(GROUPS, g)
    return gid


def ponder(store, worker, mid):
    """메모 하나를 읽고 생각을 적는다. → True(적음) | False(못 함, 나중에 다시)"""
    ensure(store)
    m = row(store, mid)
    if not m or m.get("state") not in LIVE:
        return False
    first = not m.get("ponder_n")
    t0 = _now()
    prompt, drop = _prompt(store, worker, m)
    try:
        text, who = _ask_ai(worker, store, m, prompt, drop)
    except Exception as e:
        text, who = None, "%s" % type(e).__name__
    th = parse(text) if text else None
    now = _now()
    if not th:
        tries = int(m.get("tries") or 0) + 1
        wait = min(6 * 3600, 600 * (3 ** (tries - 1)))
        sets, args = "tries=?, try_at=?", [tries, now + wait]
        if m["state"] == "reading" and tries >= 4:   # 끝없이 '읽는 중'으로 두지 않는다
            old = _json(m.get("think"), {})
            old.update({"line": "아직 읽지 못했어요. 나중에 다시 볼게요.", "read": "none"})
            sets += ", state='kept', think=?"
            args.append(json.dumps(old, ensure_ascii=False))
        store.x("UPDATE memos SET %s WHERE id=?" % sets, tuple(args) + (int(mid),))
        store.changed()
        sys.stderr.write("[plop] memo ponder #%s: %s\n" % (mid, _one(who, 120)))
        return False
    old = _json(m.get("think"), {})
    proj = _project(store, th.get("project"))
    th["project"] = proj
    if not proj and th.get("thread"):
        r = store.q("SELECT project FROM threads WHERE id=? AND state!='hidden'", (th["thread"],))
        th["project"] = proj = (r[0]["project"] if r and r[0]["project"] else None)
    if th["needs"] or RISKY.search(th.get("step") or ""):
        th["safe"] = False
    if not th.get("where"):
        th["where"] = proj or "아직 없어요"
    for k in ("line", "gist", "where", "cost", "block", "step", "ask", "why"):
        if th.get(k) and "L" in th[k]:
            th[k] = _no_line_ids(store, th[k])
    th["at"], th["by"] = now, who
    reply_ai = th.pop("reply", "")
    changed = first or _one(old.get("line")) != _one(th.get("line")) or old.get("where") != th.get("where")
    ring = changed and not old.get("old")      # 옛 메모장·보관에서 넘어온 것을 새 눈으로 처음 볼 때는 고리를 켜지 않는다(한꺼번에 수십 개가 켜지지 않게)
    title = th.get("title") or m.get("title") or ""
    # 제목은 방금 담은 링크(아직 제목이 없는 것)에만 붙인다. 직접 적은 메모, 이미 제목이 있는 메모, 못 연 링크는 그대로 둔다
    bare = _bare_title(m)
    keep_title = not bare and (m.get("origin") == "note" or m["state"] != "reading" or th.get("read") == "none")
    if bare and (_bare_title(dict(m, title=title)) or th.get("read") == "none"):      # 끝내 못 읽었으면 함께 적은 말을 제목으로
        said = _one(_NOTE_SPLIT.split(m.get("body") or "")[0], 70).strip(" .,:;")
        title = said if len(said) >= 2 else (m.get("title") or title)
    gid = _group(store, int(mid), th)
    store.x("UPDATE memos SET title=?, summary=?, program=?, apply_plan=?, think=?, state=CASE WHEN state='reading' THEN 'kept' ELSE state END, "
            "fresh=CASE WHEN ? THEN 1 ELSE fresh END, pondered_at=?, ponder_n=IFNULL(ponder_n,0)+1, "
            "redo=CASE WHEN redo=1 AND IFNULL(updated,0)>? THEN 1 ELSE 0 END, tries=0, try_at=NULL, updated=? WHERE id=?",   # 읽는 사이 덧붙인 말이 오면 한 번 더 본다
            (m["title"] if keep_title else _one(title, 100), _one(th.get("gist"), 500), proj or "", _one(th.get("step"), 240),
             json.dumps(th, ensure_ascii=False), 1 if ring else 0, now, t0, now if ring else (m.get("updated") or now), int(mid)))
    asked = _unanswered(m)
    if first:
        _log(store, mid, th.get("line") or "읽어 봤어요.", now)
        if gid:
            _log(store, mid, "비슷한 메모와 묶었어요.", now)
    if asked:       # 플롭-820: 덧붙인 말에는 생각이 그대로여도 답을 남긴다(입력창 옆에 보인다)
        reply = reply_ai or ("생각을 고쳤어요. " if changed else "다시 봤는데 생각은 그대로예요. ") + (th.get("line") or "")
        _log(store, mid, reply, now, who="plop")
    if not first and (changed or asked):
        _log(store, mid, "다시 봤어요. " + (th.get("line") or ""), now)
    store.changed()
    return True


def _budget_ok(reading):
    c, now = conf(), _now()
    _S["runs"] = [t for t in _S["runs"] if now - t < 86400]
    day = len(_S["runs"])
    hour = len([t for t in _S["runs"] if now - t < 3600])
    if reading:
        return day < int(c["per_day"]) * 2
    return day < int(c["per_day"]) and hour < int(c["per_hour"])


def _moved_at(store, proj):
    """그 프로젝트의 줄이 마지막으로 움직인 때(메모가 꺼내며 연 줄은 빼고)."""
    if not proj:
        return 0, 0
    r = store.q("SELECT MAX(updated) u, MAX(created) c FROM threads WHERE project=? AND state!='hidden' "
                "AND id NOT IN (SELECT out_thread FROM memos WHERE out_thread IS NOT NULL)", (proj,))
    return (r[0]["u"] or 0, r[0]["c"] or 0) if r else (0, 0)


_NOTE_SPLIT = re.compile(r"\n| 덧붙인 말: ")


def _bare_title(m):
    """제목이 비었거나 주소·사이트 이름뿐인가(instagram.com 처럼). 이런 제목은 읽은 제목으로 바꿔도 된다."""
    t = str(m.get("title") or "").strip().lower()
    if not t:
        return True
    u = str(m.get("url") or "").strip()
    if not u:
        return False
    return t in {linkmemo.source_of(u), str(m.get("source") or "").strip().lower(), u.lower(), linkmemo.norm_url(u).lower()} or bool(re.fullmatch(r"(https?://)?[\w.-]+\.[a-z]{2,}(/\S*)?", t))


def next_job(store):
    """다음에 읽을 메모 하나. → (id, 처음 읽는가) 또는 None"""
    now = _now()
    r = store.q("SELECT id FROM memos WHERE state='reading' AND IFNULL(try_at,0)<? ORDER BY id LIMIT 1", (now,))
    if r:
        return (r[0]["id"], True) if _budget_ok(True) else None
    if not _budget_ok(False):
        return None
    r = store.q("SELECT id FROM memos WHERE state IN ('kept','out') AND redo=1 AND IFNULL(try_at,0)<? ORDER BY updated DESC LIMIT 1", (now,))
    if r:
        return r[0]["id"], False
    c = conf()
    move = float(c["move_hours"]) * 3600
    cands = [dict(x) for x in store.q("SELECT id, program, think, pondered_at, ponder_n, updated FROM memos WHERE state='kept' AND IFNULL(try_at,0)<? "
                                      "ORDER BY updated DESC LIMIT 200", (now,))]
    fresh_old = [x for x in cands if not x["ponder_n"]]          # 옛 메모장에서 넘어왔거나 보관으로 들어온 것: 새 눈으로 한 번
    if fresh_old:
        fresh_old.sort(key=lambda x: (0 if (x["program"] and now - _moved_at(store, x["program"])[0] < move) else 1, -(x["updated"] or 0)))
        return fresh_old[0]["id"], False
    for x in cands:
        if x["ponder_n"] >= RELOOK_MAX:
            continue
        th = _json(x["think"], {})
        age = now - (x["pondered_at"] or 0)
        if th.get("date"):
            try:
                due = time.mktime(time.strptime(th["date"], "%Y-%m-%d"))
            except ValueError:
                due = 0
            if 0 <= due - now <= DATE_NEAR and age > 86400:
                return x["id"], False
        if age > RELOOK_EVERY and x["program"] and _moved_at(store, x["program"])[0] > (x["pondered_at"] or 0):
            return x["id"], False
    return None


def once(store, worker):
    """한 걸음: 읽을 것이 있으면 하나 읽고, 꺼낼 것이 있는지 본다. → 읽은 메모 id 또는 None"""
    if not conf()["on"]:
        return None
    job = next_job(store)
    if not job:
        try_out(store)
        return None
    mid, _ = job
    _S["busy"] = mid
    _S["runs"].append(_now())
    try:
        ponder(store, worker, mid)
    finally:
        _S["busy"] = None
    try_out(store)
    return mid


# ------------------------------------------------------------ 꺼내 묻기
def _tune(store):
    return int((store.get(TUNE, None) or {}).get("strict") or 0)


def _tune_add(store, n):
    v = max(-10, min(20, _tune(store) + n))
    store.set(TUNE, {"strict": v, "at": _now()})


def situation(store, m, th=None):
    th = th if th is not None else _json(m.get("think"), {})
    now = _now()
    moved, made = _moved_at(store, th.get("project"))
    grp_n = store.q("SELECT COUNT(*) c FROM memos WHERE grp=? AND state IN ('reading','kept','out')", (m["grp"],))[0]["c"] if m.get("grp") else 0
    date_hit = False
    if th.get("date"):
        with suppress(ValueError):
            date_hit = 0 <= time.mktime(time.strptime(th["date"], "%Y-%m-%d")) + 86399 - now <= DATE_NEAR + 86400
    return {"moved": moved, "made": made, "grp_n": grp_n, "date_hit": date_hit}


def why_not(store, m, now=None):
    """이 메모를 지금 꺼내도 되는가. → (None, 까닭 글) 이면 꺼낼 수 있음, (걸린 기준, 설명) 이면 못 꺼냄"""
    c, now = conf(), now or _now()
    th = _json(m.get("think"), {})
    if m.get("state") != "kept" or not m.get("ponder_n") or th.get("old") or th.get("read") == "none":
        return "ready", "아직 따져 보지 못했어요"
    if now - float(m.get("created") or 0) < float(c["rest_hours"]) * 3600:
        return "rest", "담은 지 얼마 안 됐어요"
    proj = th.get("project")
    sit = situation(store, m, th)
    if not proj or now - sit["moved"] > float(c["live_days"]) * 86400:
        return "where", "쓸 곳이 분명하지 않아요"
    if not (th.get("small") and th.get("safe")) or th.get("needs") or RISKY.search(th.get("step") or "") or not th.get("step") or not th.get("ask"):
        return "small", "작고 되돌릴 수 있는 일이 아니에요"
    if int(th.get("fit") or 0) < int(c["fit"]) + _tune(store):
        return "fit", "지금 먼저 물을 만큼은 아니에요"
    when = None
    if sit["date_hit"]:
        when = "날짜가 가까워요"
    elif sit["grp_n"] >= 3:
        when = "같은 얘기가 %d번째예요" % sit["grp_n"]
    elif now - sit["moved"] <= float(c["move_hours"]) * 3600:
        when = "닿는 줄이 요즘 움직였어요"
    if not when:
        return "when", "아직 때가 아니에요"
    if m.get("later_at"):
        sig = _json(m.get("later_sig"), {})
        changed = (sit["grp_n"] >= 3 and sit["grp_n"] > int(sig.get("grp_n") or 0)) or (sit["date_hit"] and not sig.get("date_hit")) \
            or (sit["made"] > m["later_at"] and now - m["later_at"] > LATER_REST)
        if not changed:
            return "later", "나중에 보기로 하셨고 사정이 그대로예요"
    return None, when


def calm(store, now=None):
    """방해가 아닌가(메모와 상관없이 지금 물어도 되는 때인가). → None 이면 됨, 아니면 까닭"""
    c, now = conf(), now or _now()
    if store.q("SELECT 1 FROM memos WHERE state='out' LIMIT 1"):
        return "이미 하나를 꺼내 여쭤보는 중이에요"
    o = store.get(OUT, None) or {}
    if o.get("day") == time.strftime("%Y-%m-%d", time.localtime(now)) and int(o.get("n") or 0) >= int(c["out_per_day"]):
        return "오늘은 이미 하나를 꺼냈어요"
    with oops.quiet():
        if notice.quiet_now(now):
            return "조용한 시간이에요"
    with oops.quiet():
        import flow
        if int(flow.inbox(store, full=False)["count"]) > int(c["max_turns"]):
            return "내 차례가 많이 쌓여 있어요"
    return None


def try_out(store, now=None):
    """기준 넷을 모두 넘는 메모가 있으면 가장 알맞은 하나를 꺼낸다. → 꺼낸 메모 id 또는 None"""
    if not conf()["on"] or calm(store, now):
        return None
    best = None
    for r in store.q("SELECT * FROM memos WHERE state='kept' AND IFNULL(ponder_n,0)>0 ORDER BY updated DESC LIMIT 200"):
        m = dict(r)
        bad, when = why_not(store, m, now)
        if bad:
            continue
        fit = int(_json(m.get("think"), {}).get("fit") or 0)
        if best is None or fit > best[0]:
            best = (fit, m, when)
    if not best:
        return None
    return surface(store, best[1]["id"], best[2], now)


def surface(store, mid, when="", now=None):
    """메모 하나를 꺼내 묻는다: 닿는 프로젝트에 줄을 열고 내 차례 카드로 올린다."""
    import dispatch
    m = row(store, mid)
    if not m or m.get("state") != "kept":
        return None
    now = now or _now()
    th = _json(m.get("think"), {})
    title = _one(m.get("title") or th.get("topic") or "담아 둔 메모", 40)
    tid = dispatch.new_thread(store, title, th.get("project"))
    why = _one(th.get("why") or when or "", 200)
    th["out_why"] = why
    store.x("UPDATE memos SET state='out', out_at=?, out_thread=?, think=?, fresh=0, updated=? WHERE id=?",
            (now, tid, json.dumps(th, ensure_ascii=False), now, int(mid)))
    _log(store, mid, "꺼내서 여쭤봤어요.", now)
    o = store.get(OUT, None) or {}
    day = time.strftime("%Y-%m-%d", time.localtime(now))
    store.set(OUT, {"day": day, "n": (int(o.get("n") or 0) + 1) if o.get("day") == day else 1})
    ask = th.get("ask") or "담아 둔 메모를 지금 해 볼까요?"
    try:
        dispatch.attach(store, "talk", store.add_talk("hub", "담아 둔 메모에서 꺼냈어요. %s" % ask, extra={"memo": {"id": int(mid)}}), tid, at=now)
    except Exception as e:
        sys.stderr.write("[plop] memo say: %s\n" % type(e).__name__)
    try:
        import flow
        flow.bump()
        flow.add_news(store, tid, flow.phase(store, dispatch.thread(store, tid)))
        flow._send(store, "turn", title, ask, {"level": 1, "open": "thread:%d" % tid, "nid": "memo-%d" % int(mid), "thread": tid, "flow": True})
    except Exception as e:
        sys.stderr.write("[plop] memo news: %s %s\n" % (type(e).__name__, str(e)[:120]))
    store.changed()
    return int(mid)


def need_of(m):
    th = _json(m.get("think"), {})
    n = m["id"]
    if who(m) == "mine":   # 822 몸으로 하는 걸음: AI 에게 맡길 수 없으니 알림으로
        acts = [{"id": "apply", "label": "내일 알려 주기", "call": {"path": "/memos/%d/apply" % n, "body": {"to": "remind"}}}]
    else:                  # AI 도 할 수 있는 걸음: 누가 할지 고른다
        acts = [{"id": "apply", "label": _one(th.get("act"), 16) or "지금 하기", "call": {"path": "/memos/%d/apply" % n, "body": {"to": "task"}}}]
    acts.append({"id": "later", "label": "나중에", "call": {"path": "/memos/%d/later" % n, "body": {}}})
    if len(acts) == 2 and acts[0]["label"] != "내일 알려 주기":
        acts.append({"id": "remind", "label": "내일 알려 주기", "place": "more", "call": {"path": "/memos/%d/apply" % n, "body": {"to": "remind"}}})
    ask = th.get("ask") or "담아 둔 메모를 지금 해 볼까요?"
    return {"kind": "memo", "text": ask, "sub": th.get("out_why") or th.get("why") or ask, "acts": acts, "ref": "memo:%d" % n,
            "step": "해 볼지 고르기", "memo": n, "note": _one("%s · %s" % (th.get("where") or "", th.get("cost") or ""), 120).strip(" ·")}


def pending(store, tid):
    r = store.q("SELECT * FROM memos WHERE out_thread=? AND state='out' ORDER BY id DESC LIMIT 1", (int(tid),))
    return dict(r[0]) if r else None


def _bump(store):
    with oops.quiet():
        import flow
        flow.bump()
    store.changed()


def _hide_thread(store, tid):
    """꺼내며 연 줄에 맡긴 일이 없으면 줄을 거둔다(목록에 빈 줄이 남지 않게)."""
    if not tid:
        return
    if store.q("SELECT 1 FROM thread_items WHERE thread=? AND kind='job' LIMIT 1", (int(tid),)):
        return
    store.x("UPDATE threads SET state='hidden' WHERE id=?", (int(tid),))


def who(m):
    """822: 이 메모의 한 걸음을 누가 할지. "mine" = 몸·손으로만 하는 일이라 AI 에게 맡기지 않고 알림으로, "ask" = AI 도 할 수 있어 고르게 묻는다."""
    th = _json(m.get("think"), {}) if isinstance(m, dict) else {}
    step = th.get("step") or (m.get("apply_plan") if isinstance(m, dict) else "") or ""
    try:
        if "install" in (th.get("needs") or []):   # 1217: 스킬·프로그램 설치는 컴퓨터 일(손으로 하는 '설치'로 잘못 나뉘어 내일 알려 주기만 떴다)
            return "ask"
        return "mine" if rules.hands_only(step) else "ask"
    except Exception:
        return "ask"


def apply(store, worker, mid, note=None, line=None, program=None, proposal_index=None, to=None, when=None):
    """적용하기: 메모의 '해 본다면' 한 걸음을 일로 맡긴다. 꺼낸 것이면 그 줄에, 아니면 plop 이 알맞은 줄에 둔다.
    822 to="remind": AI 에게 맡기지 않고 내일 아침 알림으로 적는다(몸으로 하는 걸음이면 to 가 없어도). 옛 앱은 "mine" 으로 보낸다."""
    ensure(store)
    m = row(store, mid)
    if not m:
        return {"ok": False, "why": "그런 메모는 없어요."}
    if m.get("state") == "applied":
        return {"ok": False, "why": "이미 적용한 메모예요."}
    if m.get("state") == "reading":
        return {"ok": False, "why": "아직 읽는 중이에요. 다 읽으면 맡길 수 있어요."}
    th = _json(m.get("think"), {})
    was_out, tid = m.get("state") == "out", m.get("out_thread")
    if proposal_index is None and (to in ("remind", "mine") or (to is None and who(m) == "mine")):
        return _to_remind(store, m, line or th.get("step") or m.get("apply_plan") or m.get("title") or "메모 해 보기", was_out, tid, when)
    # 두 번 눌러도 한 번만: 처음 바꾼 쪽만 이어 간다(읽고 쓰기 사이에 두 요청이 같이 들어오던 것, 12-17 점검 중간)
    with store.lock:
        took = store.db.execute("UPDATE memos SET state='applied', archived=0 WHERE id=? AND state=?", (int(mid), m.get("state"))).rowcount
    if not took:
        return {"ok": False, "why": "이미 적용한 메모예요."}
    try:
        if proposal_index is not None:      # 예전 메모장 화면의 '몇 번째 제안 적용'
            res = linkmemo.apply_memo(store, worker, int(mid), program=program, line=line, note=note, proposal_index=proposal_index)
        else:
            res = linkmemo.apply_memo(store, worker, int(mid), program=program or th.get("project") or None, line=line or th.get("step") or None, note=note)
    except Exception as e:   # 예외면 '적용함'으로 남고 일은 없던 것
        oops.note(e)
        res = {"ok": False, "why": "맡기지 못했어요(%s)." % type(e).__name__}
    if not res.get("ok"):
        store.x("UPDATE memos SET state=? WHERE id=?", (m["state"], int(mid)))
        return res
    jobs = res.get("jobs") or []
    if was_out and tid:
        try:
            import dispatch
            for jid in jobs:
                dispatch.attach(store, "job", int(jid), int(tid))
            dispatch.attach(store, "talk", store.add_talk("hub", "알겠어요. 바로 해 볼게요.", extra={"memo": {"id": int(mid)}}), int(tid))
        except Exception as e:
            sys.stderr.write("[plop] memo apply bind: %s\n" % type(e).__name__)
        _tune_add(store, -3)
    else:
        tid = None
        with oops.quiet():
            import dispatch
            tid = next((dispatch.mapped(store, "job", int(j)) for j in jobs), None)
    name = _thread_title(store, tid)
    _log(store, mid, ("'%s' 줄로 넘겼어요." % name) if name else "일로 넘겼어요.")
    store.x("UPDATE memos SET fresh=0, updated=? WHERE id=?", (_now(), int(mid)))
    _bump(store)
    return {"ok": True, "item": public(store, row(store, mid)), "jobs": jobs, "thread": tid, "say": res.get("say") or "맡겼어요."}


_remind_lock = threading.Lock()


def _to_remind(store, m, line, was_out, tid, when=None):
    """822: 메모의 한 걸음을 알림으로 적는다(when 이 없으면 내일 아침). 두 번 눌러도 한 번만(먼저 applied 로 바꾼다)."""
    mid = int(m["id"])
    ev = keep.read(when or "내일")
    if not ev or not keep.remind_at(ev, keep.datetime.now()):
        return {"ok": False, "why": "언제 알릴지 알아듣지 못했어요. 앞으로 올 때로 적어 주세요."}
    with _remind_lock:      # 두 번 눌러도 알림은 하나
        cur = row(store, mid) or {}
        if cur.get("state") == "applied":
            return {"ok": False, "why": "이미 적용한 메모예요."}
        if _remind_of(store, cur):
            if not when:
                return {"ok": False, "why": "이미 알림을 걸어 뒀어요."}
            _drop_remind(store, cur)        # 때를 다시 고르면 걸어 둔 알림을 그때로 옮긴다
        got = keep.put(store, _one(line, 80), src="memo", hint=when or "내일")
        sid = (got.get("schedule") or {}).get("id")
        ev = (got.get("schedule") or {}).get("event") or {}
        sit = situation(store, cur)
        # 메모는 담아 둔 채로 둔다(적용함은 AI 에게 맡긴 것만). 알림을 걸었으니 사정이 바뀔 때까지 다시 묻지 않는다
        store.x("UPDATE memos SET state=CASE WHEN state='out' THEN 'kept' ELSE state END, archived=0, remind=?, later_at=?, later_sig=?, fresh=0, "
                "out_thread=NULL, updated=? WHERE id=?",
                (json.dumps({"line": got["title"], "sched": sid, "day": ev.get("day"), "at": _now()}, ensure_ascii=False), _now(),
                 json.dumps({"grp_n": sit["grp_n"], "date_hit": sit["date_hit"]}), _now(), mid))
    day = keep.say_day(ev) if when else "내일"
    day += "에" if when and not day.endswith(("오늘", "내일", "모레")) else ""
    _log(store, mid, "%s 알려 드리기로 했어요." % day)
    if was_out and tid:
        _hide_thread(store, tid)
    _bump(store)
    return {"ok": True, "item": public(store, row(store, mid)), "to": "remind", "say": ("%s 알려 드릴게요." % day if when else "내일 아침에 알려 드릴게요.") + " 메모는 담아 둔 채로 있어요."}


@oops.give(None)
def _sched():
    return schedule.SCH


def _remind_of(store, m):
    """이 메모에 걸려 있는(아직 울리지 않은) 알림 {"sched", "day", "line"} 또는 None."""
    rm = _json((m or {}).get("remind"), {})
    if not isinstance(rm, dict) or not rm.get("sched"):
        return None
    sch = _sched()
    r = sch.row(rm["sched"]) if sch is not None else None
    if not r or r.get("status") not in ("on", "paused"):
        return None
    return rm


def _drop_remind(store, m):
    """메모에 걸어 둔 알림을 지운다. → 지웠는가"""
    rm = _remind_of(store, m)
    store.x("UPDATE memos SET remind=NULL WHERE id=?", (int(m["id"]),))
    if not rm:
        return False
    try:
        _sched().set_status(int(rm["sched"]), "cancelled")
        return True
    except Exception as e:
        oops.note(e)
        return False


def unremind(store, mid):
    """걸어 둔 알림만 지운다. 메모는 그대로."""
    m = row(store, mid)
    if not m:
        return None
    if not _drop_remind(store, m):
        return {"ok": False, "why": "걸어 둔 알림이 없어요."}
    _log(store, mid, "알림을 지우셨어요.")
    _bump(store)
    return {"ok": True, "item": public(store, row(store, mid)), "say": "알림을 지웠어요."}


def unapply(store, worker, mid):
    """적용 되돌리기: 메모를 담아 둠으로 돌린다. 걸어 둔 알림은 지우고, 아직 시작하지 않은 일은 그만둔다. 이미 한 일은 그 줄에 남는다."""
    m = row(store, mid)
    if not m:
        return None
    if m.get("state") != "applied":
        return {"ok": False, "why": "적용한 메모가 아니에요."}
    ap = _json(m.get("applied"), {})
    ap = ap if isinstance(ap, dict) else {}
    stopped, left, alarm = 0, 0, False
    for jid in ap.get("jobs") or []:
        with oops.quiet():
            j = store.job(int(jid))
            if j and j["status"] in ("planning", "queued") and worker.cancel(int(jid)):
                stopped += 1
            elif j:
                left += 1
    if ap.get("to") in ("remind", "mine"):      # 예전 판: 알림으로 보내며 적용함이 된 메모. 같은 이름의 아직 안 울린 알림을 찾아 지운다
        sch = _sched()
        for r in (sch.rows() if sch is not None else []):
            ev = (_json(r.get("rule"), {}) or {}).get("event") or {}
            if r.get("kind") == "remind" and ev.get("title") and ev.get("title") == ap.get("line"):
                sch.set_status(r["id"], "cancelled")
                alarm = True
                break
    sit = situation(store, m)
    store.x("UPDATE memos SET state='kept', archived=0, applied='', action='memo', later_at=?, later_sig=?, fresh=0, out_thread=NULL, updated=? WHERE id=?",
            (_now(), json.dumps({"grp_n": sit["grp_n"], "date_hit": sit["date_hit"]}), _now(), int(mid)))
    _log(store, mid, "적용을 되돌리셨어요.")
    _bump(store)
    say = "담아 둠으로 되돌렸어요."
    if alarm:
        say += " 걸어 둔 알림도 지웠어요."
    if stopped:
        say += " 아직 시작하지 않은 일 %d개는 그만뒀어요." % stopped
    if left:
        say += " 이미 한 일은 그 줄에 그대로 있어요."
    return {"ok": True, "item": public(store, row(store, mid)), "say": say, "stopped": stopped, "left": left}


def edit(store, mid, title=None, text=None):
    """메모 글 고치기. title: 제목, text: 직접 적은 메모의 글(링크 메모면 함께 적은 말). 글이 바뀌면 plop 이 다시 본다."""
    m = row(store, mid)
    if not m:
        return None
    t = _one(title, 100) if isinstance(title, str) else None
    b = str(text).strip()[:2000] if isinstance(text, str) else None
    if (t is None or len(t) < 1) and b is None:
        return {"ok": False, "why": "고칠 글을 보내 주세요."}
    with oops.quiet():
        for x in (t, b):
            why = aboutme.refuse(x) if x else None
            if why and "까지" not in why and "비어" not in why:
                return {"ok": False, "why": "비밀번호나 개인정보처럼 보이는 내용은 적을 수 없어요."}
    now = _now()
    if b is not None and b != (m.get("body") or ""):
        if not m.get("url"):       # 직접 적은 메모: 글이 곧 메모
            if len(b) < 2:
                return {"ok": False, "why": "메모 글이 비어 있어요."}
            auto = not t and _one(m.get("title")) in ("", _one(m.get("body"), 70), _one(m.get("summary"), 70))
            store.x("UPDATE memos SET body=?, summary=?, raw_notes=?, updated=? WHERE id=?", (b, _one(b, 500), b[:linkmemo.RAW_CAP], now, int(mid)))
            if auto:
                t = _one(b, 70)
        else:
            store.x("UPDATE memos SET body=?, updated=? WHERE id=?", (b, now, int(mid)))
        if m.get("state") in LIVE:
            store.x("UPDATE memos SET redo=1, try_at=NULL WHERE id=?", (int(mid),))
            _wake.set()
    if t:
        store.x("UPDATE memos SET title=?, updated=? WHERE id=?", (t, now, int(mid)))
    _log(store, mid, "고치셨어요.", now)
    store.changed()
    return {"ok": True, "item": public(store, row(store, mid)), "say": "고쳤어요."}


# ------------------------------------------------------------ 지우기 (최근 삭제된 항목, 30일)
TRASH_SCHEMA = "CREATE TABLE IF NOT EXISTS trash_memos(id INTEGER PRIMARY KEY, row TEXT, title TEXT, kind TEXT, deleted_at REAL)"
TRASH_DAYS = 30


def _trash_ready(store):
    if not getattr(store, "_memo_trash", False):
        store.x(TRASH_SCHEMA)
        store._memo_trash = True


def delete(store, mid):
    """메모를 지운다. 바로 없애지 않고 '최근 삭제된 항목'으로 옮겨 30일 동안 되살릴 수 있다."""
    ensure(store)
    _trash_ready(store)
    m = row(store, mid)
    if not m:
        return None
    now = _now()
    with _lock:
        _drop_remind(store, m)
        if m.get("state") == "out":
            _hide_thread(store, m.get("out_thread"))
        m = row(store, mid)
        store.x("INSERT OR REPLACE INTO trash_memos(id, row, title, kind, deleted_at) VALUES(?,?,?,?,?)",
                (int(mid), json.dumps(m, ensure_ascii=False), m.get("title") or "", m.get("kind") or "", now))
        store.x("DELETE FROM memos WHERE id=?", (int(mid),))
    _bump(store)
    return {"ok": True, "id": int(mid), "title": m.get("title") or "", "until": now + TRASH_DAYS * 86400,
            "say": "최근 삭제된 항목으로 옮겼어요. %d일 안에는 되살릴 수 있어요." % TRASH_DAYS}


def delete_many(store, state):
    """한 칸을 통째로 비운다(보관 칸의 '모두 지우기'). 모두 최근 삭제된 항목으로 간다."""
    if state != "folded":
        return {"ok": False, "why": "보관한 메모만 한꺼번에 지울 수 있어요."}
    ids = [r["id"] for r in store.q("SELECT id FROM memos WHERE state='folded'")]
    n = sum(1 for i in ids if delete(store, i))
    return {"ok": True, "n": n, "say": ("%d개를 지웠어요." % n) if n else "지울 메모가 없어요."}


def undelete(store, mid):
    """최근 삭제된 항목에서 되살린다. 꺼내 묻던 것·읽던 것은 담아 둠으로 돌아온다."""
    ensure(store)
    _trash_ready(store)
    r = store.q("SELECT * FROM trash_memos WHERE id=?", (int(mid),))
    if not r:
        return None
    d = _json(r[0]["row"], {})
    cols = [c[1] for c in store.q("PRAGMA table_info(memos)")]
    d = {k: v for k, v in d.items() if k in cols}
    if d.get("state") == "out":
        d["state"] = "kept"
    d.update(out_thread=None, fresh=0, remind=None, updated=_now())
    with _lock:
        if store.q("SELECT 1 FROM memos WHERE id=?", (int(mid),)):      # 그 번호를 새 메모가 쓰고 있으면 새 번호로
            d.pop("id", None)
        keys = list(d.keys())
        new_id = store.x("INSERT INTO memos(%s) VALUES(%s)" % (",".join(keys), ",".join("?" * len(keys))), tuple(d[k] for k in keys))
        new_id = d.get("id") or new_id
        store.x("DELETE FROM trash_memos WHERE id=?", (int(mid),))
    _log(store, new_id, "되살리셨어요.")
    _bump(store)
    _wake.set()
    return {"ok": True, "id": new_id, "item": public(store, row(store, new_id)), "say": "되살렸어요."}


def _left_days(at):
    return max(0, TRASH_DAYS - int((_now() - (at or 0)) // 86400))


def trash_list(store):
    """최근 삭제된 항목에 보일 메모들. 30일 지난 것은 이때 실제로 지운다."""
    _trash_ready(store)
    store.x("DELETE FROM trash_memos WHERE deleted_at<?", (_now() - TRASH_DAYS * 86400,))
    return [{"id": r["id"], "title": r["title"] or "메모", "kind": r["kind"] or "", "deleted_at": r["deleted_at"], "left_days": _left_days(r["deleted_at"])}
            for r in store.q("SELECT id, title, kind, deleted_at FROM trash_memos ORDER BY deleted_at DESC LIMIT 300")]


def trash_purge(store, mid=None):
    """완전히 지우기(되살릴 수 없음). mid 가 없으면 지운 메모 모두. 붙인 파일은 작업 폴더에 그대로 둔다. → 지운 수"""
    _trash_ready(store)
    if mid is None:
        n = store.q("SELECT COUNT(*) n FROM trash_memos")[0]["n"]
        store.x("DELETE FROM trash_memos")
        return n
    if not store.q("SELECT 1 FROM trash_memos WHERE id=?", (int(mid),)):
        raise KeyError(mid)
    store.x("DELETE FROM trash_memos WHERE id=?", (int(mid),))
    return 1


def later(store, mid):
    """나중에: 다시 담아 두고, 사정이 바뀔 때까지 묻지 않는다."""
    m = row(store, mid)
    if not m or m.get("state") != "out":
        return None
    sit = situation(store, m)
    store.x("UPDATE memos SET state='kept', later_at=?, later_n=IFNULL(later_n,0)+1, later_sig=?, out_thread=NULL, updated=? WHERE id=?",
            (_now(), json.dumps({"grp_n": sit["grp_n"], "date_hit": sit["date_hit"]}), _now(), int(mid)))
    _log(store, mid, "나중에 보기로 하셨어요. 사정이 바뀌면 다시 여쭤볼게요.")
    _hide_thread(store, m.get("out_thread"))
    _tune_add(store, 5)
    _bump(store)
    return {"ok": True, "item": public(store, row(store, mid))}


def _unfolded(m):
    """접었던 메모가 돌아갈 자리. 적용한 적이 있으면 적용함, 아니면 담아 둠(다시 적용해 알림·일이 겹치지 않게)."""
    ap = _json(m.get("applied"), {})
    return "applied" if isinstance(ap, dict) and (ap.get("to") or ap.get("jobs") or ap.get("line")) else "kept"


def fold(store, mid, on=True):
    m = row(store, mid)
    if not m:
        return None
    if on:
        if m.get("state") == "folded":
            return {"ok": True, "item": public(store, m)}
        store.x("UPDATE memos SET state='folded', archived=1, fresh=0, out_thread=NULL, updated=? WHERE id=?", (_now(), int(mid)))
        _log(store, mid, "보관하셨어요.")
        if m.get("state") == "out":
            _hide_thread(store, m.get("out_thread"))
    else:
        if m.get("state") != "folded":
            return {"ok": True, "item": public(store, m)}
        store.x("UPDATE memos SET state=?, archived=0, updated=? WHERE id=?", (_unfolded(m), _now(), int(mid)))
        _log(store, mid, "다시 담으셨어요.")
    _bump(store)
    return {"ok": True, "item": public(store, row(store, mid))}


def add_note(store, mid, text, files=None):
    """메모에 생각을 덧붙인다. plop 이 그 말을 넣어 다시 본다. files: 함께 붙인 것(글 없이 붙인 것만 와도 된다)."""
    m = row(store, mid)
    t = _one(text, 600)
    if m and files and len(t) < 2:
        attach(store, mid, files)
        store.x("UPDATE memos SET redo=1, try_at=NULL, updated=? WHERE id=?", (_now(), int(mid)))
        store.changed()
        _wake.set()
        return {"ok": True, "item": public(store, row(store, mid))}
    if not m or len(t) < 2:
        return None
    with oops.quiet():
        why = aboutme.refuse(t)
        if why and "까지" not in why and "비어" not in why:
            return {"ok": False, "why": "비밀번호나 개인정보처럼 보이는 내용은 적을 수 없어요."}
    back = m.get("state") == "folded" and _unfolded(m) == "kept"
    store.x("UPDATE memos SET body=TRIM(IFNULL(body,'') || ?), redo=1, try_at=NULL, updated=? WHERE id=?", ("\n" + t, _now(), int(mid)))
    _log(store, mid, _NOTE_HEAD + _one(t, 120), who="me", say=t)
    if back:      # 접은 메모는 plop 이 다시 보지 않는다. 말을 덧붙였으면 다시 담아 두고 본다
        store.x("UPDATE memos SET state='kept', archived=0 WHERE id=?", (int(mid),))
        _log(store, mid, "덧붙이셔서 다시 담아 뒀어요.")
    attach(store, mid, files)
    store.changed()
    _wake.set()
    return {"ok": True, "item": public(store, row(store, mid))}


def seen(store, mid):
    store.x("UPDATE memos SET fresh=0 WHERE id=? AND fresh=1", (int(mid),))
    store.changed()
    m = row(store, mid)
    return {"ok": True, "item": public(store, m)} if m else None


def relook(store, mid):
    m = row(store, mid)
    if not m or m.get("state") not in LIVE:
        return None
    store.x("UPDATE memos SET redo=1, try_at=NULL, tries=0 WHERE id=?", (int(mid),))
    _wake.set()
    return {"ok": True, "item": public(store, row(store, mid))}


# ------------------------------------------------------------ 찾아 둔 것(suggest)의 보관을 메모로
def adopt_found(store, it):
    """plop 이 찾아 둔 것에서 보관한 자료를 메모로 들인다. → 메모 id"""
    ensure(store)
    url = it.get("url") or ""
    res = linkmemo.save_memo(store, url=url, title=it.get("title") or "", summary=it.get("why") or "", source=it.get("source") or "")
    if not res.get("ok"):
        return None
    mid = res["item"]["id"]
    m = row(store, mid)
    if m.get("origin") == "found" or (res.get("updated") and m.get("state") in STATES and m.get("ponder_n")):
        return mid
    think = {"gist": _one(it.get("why"), 500), "line": "", "where": "아직 없어요", "step": _one(it.get("apply"), 200), "old": True}
    store.x("UPDATE memos SET state='kept', origin='found', think=?, fresh=0, ponder_n=0, archived=0, log=? WHERE id=?",
            (json.dumps(think, ensure_ascii=False), json.dumps([{"at": _now(), "text": "plop 이 찾아 온 것을 담으셨어요."}], ensure_ascii=False), mid))
    store.changed()
    return mid


def wrap_suggest(store):
    try:
        import suggest
    except Exception:
        return
    if getattr(suggest.act, "_memo", False):
        return
    raw_act, raw_offer = suggest.act, suggest.offer

    def act(st, worker, iid, what):
        out, say = raw_act(st, worker, iid, what)
        try:
            if out and what in ("keep", "more"):
                mid = adopt_found(st, out)
                if mid and what == "keep":
                    say = "메모에 담아 뒀어요. 비슷한 것을 더 찾을게요."
            elif out and what == "unkeep" and out.get("url"):
                r = st.q("SELECT id FROM memos WHERE norm_url=? AND origin='found' AND state IN ('kept','reading')", (linkmemo.norm_url(out["url"]),))
                if r:
                    fold(st, r[0]["id"], True)
        except Exception as e:
            sys.stderr.write("[plop] memo adopt: %s\n" % type(e).__name__)
        return out, say
    act._memo = True

    def offer(st, iid, line, asked=False, found=None):
        """plop 이 스스로 내던 '이렇게 적용해 볼까요?' 카드는 내지 않는다(먼저 묻는 길은 메모의 기준 하나로). 적용 한 줄은 보관한 메모의 '해 본다면'으로 남긴다.
        사람이 '더 알아봐 줘'라고 한 자료(asked)의 답 카드는 부탁에 대한 답이라 그대로 낸다."""
        if asked or not conf()["on"] or conf()["offer"]:
            return raw_offer(st, iid, line, asked, found)
        with oops.quiet():
            d = suggest._load(st)
            it = next((i for i in d["items"] if i.get("id") == iid), None)
            if it and it.get("status") == "kept":
                mid = adopt_found(st, dict(it, apply=line))
                if mid:
                    st.x("UPDATE memos SET redo=1 WHERE id=? AND IFNULL(ponder_n,0)=0", (mid,))
        return None
    suggest.act, suggest.offer = act, offer
    try:   # 이미 보관해 둔 것도 한 번 들인다
        if not store.get(MIG, None):
            for it in suggest._load(store)["items"]:
                if it.get("status") == "kept":
                    adopt_found(store, it)
            store.set(MIG, {"at": _now()})
    except Exception as e:
        sys.stderr.write("[plop] memo suggest migrate: %s\n" % type(e).__name__)


# ------------------------------------------------------------ 메모장 옛 길 다듬기
_TAIL = re.compile(r"\n*[^\n]*메모장에 적어 뒀어요[^\n]*$")


def wrap_linkmemo(store):
    if getattr(linkmemo.learn, "_memo", False):
        return
    raw_learn, raw_cmd, raw_extra = linkmemo.learn, linkmemo.handle_command, linkmemo.talk_extra

    def learn(st, user_text, reply_text, drop=None, talk_id=None, want_action=None):
        """링크와 함께 물어본 말의 답: 답은 그대로 보이고, 메모 안내 긴 줄과 적용 제안 단추는 붙이지 않는다(메모의 생각으로만 남긴다)."""
        shown, item = raw_learn(st, user_text, reply_text, drop=drop, talk_id=talk_id, want_action=want_action)
        if item and conf()["on"]:
            shown = _TAIL.sub("", shown).rstrip()
            with oops.quiet():
                ensure(st)
                m = row(st, item["id"])
                if m and not m.get("ponder_n") and not _json(m.get("log"), []):
                    migrate(st)
                    st.x("UPDATE memos SET redo=1 WHERE id=? AND state IN ('kept','reading')", (item["id"],))
                    _wake.set()
        return shown, item
    learn._memo = True

    def talk_extra(memo):
        out = raw_extra(memo)
        if out and conf()["on"]:      # 말풍선에는 담아 둔 링크라는 것만(적용 제안 단추 없음)
            out.update(proposals=[], apply_plan="", action="memo")
        return out

    def handle_command(st, worker, cmd):
        if cmd.get("op") == "add" and conf()["on"]:
            got = capture(st, cmd["text"], "hub")
            return {"say": got["say"], "extra": ({"memo": {"id": got["items"][0]["id"]}} if got.get("ok") else None)}
        return raw_cmd(st, worker, cmd)
    linkmemo.learn, linkmemo.handle_command, linkmemo.talk_extra, linkmemo.brief = learn, handle_command, talk_extra, brief


# ------------------------------------------------------------ 붙이기
def wrap_flow(store):
    import flow
    if getattr(flow.phase, "_memo", False):
        return
    raw_phase, raw_cand = flow.phase, flow._candidates

    def phase(st, t):
        p = raw_phase(st, t)
        if p.get("phase") == "me":
            return p
        try:
            m = pending(st, dict(t)["id"])
        except Exception:
            m = None
        if not m:
            return p
        need = need_of(m)
        return {"phase": "me", "now": need["text"], "need": need, "steps": p.get("steps") or []}
    phase._memo = True
    for k in ("_signals",):
        if getattr(raw_phase, k, False):
            setattr(phase, k, True)

    def _candidates(st):
        rows = raw_cand(st)
        with oops.quiet():
            have = {r["id"] for r in rows}
            more = [dict(x) for x in st.q("SELECT t.* FROM memos m JOIN threads t ON t.id=m.out_thread WHERE m.state='out' AND t.state!='hidden'")]
            rows = rows + [x for x in more if x["id"] not in have]
        return rows
    flow.phase, flow._candidates = phase, _candidates


def wrap_worker():
    try:
        import worker as W
    except Exception:
        return
    cls = W.Worker
    if getattr(cls._capture_me_drop, "_memo", False):
        return
    raw = cls._capture_me_drop

    def _capture_me_drop(self, text, src, mode, want, att):
        try:
            got = take(self, text, src, mode, want, att)
        except Exception as e:
            sys.stderr.write("[plop] memo take: %s %s\n" % (type(e).__name__, str(e)[:120]))
            got = None
        if got is not None:
            return got
        return raw(self, text, src, mode, want, att)
    _capture_me_drop._memo = True
    cls._capture_me_drop = _capture_me_drop


def info(store):
    c = conf()
    return {"on": c["on"], "quiet": c["quiet"], "busy": _S["busy"], "strict": _tune(store), "calm": calm(store),
            "runs_hour": len([t for t in _S["runs"] if _now() - t < 3600]), "seg": seg(store)}


def install(srv):
    store, worker = srv.STORE, srv.WORKER
    ensure(store)
    _S.update(store=store, worker=worker, srv=srv)
    wrap_linkmemo(store)
    wrap_suggest(store)
    wrap_flow(store)
    wrap_worker()
    Bad = srv.Bad

    def need(out, code=404, why="그런 메모는 없어요."):
        if not out:
            raise Bad(code, why)
        if isinstance(out, dict) and out.get("ok") is False:
            raise Bad(400, out.get("why") or "하지 못했어요.")
        return out

    def r_list(h, qs):
        q = (qs.get("q") or [""])[0]
        state = (qs.get("state") or [""])[0]
        if (qs.get("archived") or ["0"])[0] in ("1", "true", "yes"):
            state = "folded"
        out = listing(store, q=q, state=state, kind=(qs.get("kind") or [""])[0])
        out["info"] = info(store)
        return out

    def r_get(h, qs, mid):
        m = row(store, mid)
        return {"item": public(store, need(m), full=True)}

    def saved(d):
        """보낸 files 를 대화창과 같은 자리에 저장하고 메모에 둘 목록으로(플롭-526). 없으면 []."""
        sent = d.get("files")
        if not (isinstance(sent, list) and sent):
            return []
        return files_from_att(srv.save_files(sent, srv.worker_mod.WORK_DIR), sent)

    def r_add(h, qs):
        d = h.body(srv.MAX_UPLOAD) or {}
        text = _one(d.get("text") or "", 4000) if not d.get("url") else (str(d.get("url")).strip() + " " + _one(d.get("text") or "", 2000)).strip()
        has_files = isinstance(d.get("files"), list) and len(d["files"]) > 0
        if len(text) < 2 and not has_files:
            raise Bad(400, "담을 글이나 주소를 보내 주세요.")
        got = capture(store, text, "screen", files=saved(d))
        need(got)
        return {"ok": True, "item": got["items"][0], "items": got["items"], "say": got["say"], "again": got["again"]}

    def r_file(h, qs, mid, n):
        """메모에 붙인 사진·파일 하나. 자리는 표에서만 꺼내고, 첨부 폴더 안의 것만 보낸다."""
        m = need(row(store, mid))
        fl = _files(m)
        if int(n) >= len(fl):
            raise Bad(404, "그 파일이 없어요.")
        p = os.path.realpath(fl[int(n)]["path"])
        box = os.path.realpath(os.path.join(srv.worker_mod.WORK_DIR, srv.config.workshop(), "첨부"))
        if not p.startswith(box + os.sep) or not os.path.isfile(p):
            raise Bad(404, "그 파일을 찾지 못했어요.")
        ext = os.path.splitext(p)[1].lower()
        kind = h.FILE_KINDS.get(ext)
        if kind and kind[0] != "html":
            h._send_file_range(p, kind[1], csp=h.MEDIA_CSP, cache="private, max-age=86400")
        else:      # 한글·워드 같은 문서: 그대로 내려받게
            h._send_file_range(p, "application/octet-stream", csp=h.MEDIA_CSP, attachment_name=fl[int(n)].get("name") or os.path.basename(p))

    def r_act(h, qs, mid, what):
        d = h.body(srv.MAX_UPLOAD if what == "note" else srv.MAX_BODY) or {}
        mid = int(mid)
        if what == "apply":
            return need(apply(store, worker, mid, note=d.get("note") if isinstance(d.get("note"), str) else None,
                              line=d.get("line") if isinstance(d.get("line"), str) else None,
                              program=d.get("program") if isinstance(d.get("program"), str) else None,
                              proposal_index=d.get("proposal_index") if isinstance(d.get("proposal_index"), int) else None,
                              to=d.get("to") if d.get("to") in ("task", "remind", "mine") else None,
                              when=d.get("when") if isinstance(d.get("when"), str) else None))
        if what == "later":
            return need(later(store, mid), 409, "꺼내 여쭤보는 중인 메모가 아니에요.")
        if what in ("fold", "archive"):
            return need(fold(store, mid, True))
        if what in ("unfold", "restore"):
            return need(fold(store, mid, False))
        if what == "note":
            if not row(store, mid):
                raise Bad(404, "그런 메모는 없어요.")
            return need(add_note(store, mid, d.get("text"), files=saved(d)), 400, "덧붙일 글을 보내 주세요.")
        if what == "seen":
            return need(seen(store, mid))
        if what == "delete":
            return need(delete(store, mid))
        if what == "undelete":
            return need(undelete(store, mid), 404, "최근 삭제된 항목에 없어요.")
        if what == "unapply":
            return need(unapply(store, worker, mid))
        if what == "unremind":
            return need(unremind(store, mid))
        if what == "edit":
            return need(edit(store, mid, title=d.get("title"), text=d.get("text")))
        return need(relook(store, mid), 409, "다시 볼 수 없는 메모예요.")

    def r_clear(h, qs):
        d = h.body() or {}
        return need(delete_many(store, d.get("state")))

    srv.ROUTES[:0] = [(r"/memos", "GET", r_list), (r"/memos", "POST", r_add), (r"/memos/(\d+)", "GET", r_get),
                      (r"/memos/(\d+)/files/(\d+)", "GET", r_file),
                      (r"/memos/clear", "POST", r_clear),
                      (r"/memos/(\d+)/(apply|later|fold|unfold|archive|restore|note|seen|relook|delete|undelete|unapply|unremind|edit)", "POST", r_act)]

    def loop():
        time.sleep(float(os.environ.get("PLOP_MEMO_WAIT") or 40))
        while True:
            try:
                did = once(store, worker)
            except Exception as e:
                sys.stderr.write("[plop] memo loop: %s %s\n" % (type(e).__name__, str(e)[:160]))
                did = None
            if did is None:
                _wake.wait(float(os.environ.get("PLOP_MEMO_TICK") or 120))
                _wake.clear()
            else:
                time.sleep(3)
    if os.environ.get("PLOP_MEMO", "1") != "0":
        threading.Thread(target=loop, daemon=True, name="memo").start()
