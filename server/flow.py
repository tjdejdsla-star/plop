# -*- coding: utf-8 -*-
"""줄 하나 = 목표 하나 (flow-1203, 2026-12-03 사용자 "스레드 제목이 포괄적이지 않아… 알림이 직관적이지 않아… 아주 깔끔하게").

명세: ai-system/일흐름-정돈/명세.md 2~7절. 화면은 줄의 상태 하나만 보인다.

줄 상태(phase) 넷, 위에서부터 먼저 맞는 것
  me   내 차례: 이 줄의 일에 사람이 답할 것이 남았다. need = {kind, text, note?, acts, ref}
       kind: ask(확인 카드) · pick(시안 고르기) · ship(올릴까요) · check(plop 이 넣은 확인 부탁) · stuck(멈춤, 다시 하기)
  run  하는 중: 돌고 있거나 차례를 기다리는 일이 있다, 또는 앱에 넣기를 기다리는 고침(appfix)이 있다
  new  새 결과: 마지막 일이 끝났고 아직 줄을 열어 보지 않았다(seen_at)
  done 끝남: 그 밖. 일이 없는 줄도 done(화면 글 "대화")
숫자는 어디서나 하나: 내 차례인 줄 수(inbox.count).

옛 칸(state·now·now_ai)은 dispatch.thread_public 이 그대로 낸다. 여기는 phase·need·steps·title_by 를 더할 뿐이다.

API
  POST /threads/<id>/seen           줄을 열었다(seen_at = 지금, 끝낸 일 '확인' 표시도 내림)
  GET  /inbox                       {"count", "me": [줄], "new": [줄], "news": [소식]}
  GET  /appfix                      앱에 넣기를 기다리는 고침 [{job, file, at, thread, title}]
  POST /appfix/<일> {"state": "in", "build": "202612…"}   앱에 들어감 → 그 줄이 새 결과가 된다
state 에 inbox = {"count", "new"} 와 mine[].kind(mine|check) 를 싣는다.
푸시는 두 가지: 내 차례(등급 1) "줄 제목" / need.text, 새 결과(등급 4) "줄 제목" / 결과 한 줄. 줄이 이어지는 가운데 걸음의 끝남은 보내지 않는다.

3판(명세 14-1~14-3, 12-03 20:39 사용자 폰 피드백)
  need 에 sub·show[]·where{how,label,url?}. 확인 부탁 text 는 부탁하는 한 문장, 단추 "좋아요"/"고칠 곳 말하기".
    볼 것도 갈 곳도 없는 확인 부탁은 내 차례로 올리지 않고 결과의 '더 알아둘 것'(report.more)으로. ship 은 전후 화면이 있으면 show pair.
    work.md "확인할 것: 무엇을 | 볼 것 | 어디서 | 어떻게" → mine.detail JSON, 볼 것은 report.show_files 에 붙여 /done/<일>/show/<n> 로.
  줄에 end{kind result|sofar, head, show, changes_n, job}. sofar head 는 걸음이 끝날 때마다 가벼운 모델로 다시 씀(kv flow_sofar:<줄>).
  GET /threads/:id items 에 opened·step·answer·moved, state.talk 에 kind news(kv flow_news) 와 line.step_i/step_n/step_t.
"""
from __future__ import annotations

import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json, os, re, sys, threading, time

ACTIVE = ("running", "planning", "queued")
NEW_DAYS = 7            # 이보다 오래 열어 보지 않은 결과는 새 결과로 치지 않는다(끝남)
INBOX_DAYS = 14         # 내 차례·새 결과를 찾을 줄의 범위(마지막으로 움직인 때)
STEPS_MAX = 12
APPFIX = "appfix"       # kv: {"391": {"file", "at", "state": "wait"|"in", "build"?, "in_at"?}}
APPFIX_FILE = "drafts/플롭-%d-앱고칠거리.md"   # work_dir 기준. 실제 자리는 _appfix_rel (config.drafts)
APPFIX_NOW = "아이폰·맥 앱에 넣기를 기다려요"
APPFIX_STEP = "아이폰·맥 앱에 넣기"
PUSH_WAIT = 3.5         # 끝남 푸시는 이만큼 기다렸다가 줄 상태를 보고 정한다(올리기 카드·이어 하기가 곧 붙는다)
CHECK_LINE = re.compile(r"^\s*확인할 것\s*[:：]\s*(.+)$", re.M)

ACT_OK = {"id": "ok", "label": "좋아요"}                       # 3판(명세 14-1): "봤어요," 뺌
ACT_FIX = {"id": "fix", "label": "고칠 곳 말하기", "open": "compose"}
SOFAR_KEY = "flow_sofar:%d"   # kv: 줄의 '지금까지' 요약 {"head", "n"(묶은 끝난 걸음 수), "at"}
NEWS_KEY = "flow_news"        # kv: [{"thread", "text", "at", "phase"}] 줄이 내 차례·새 결과가 된 순간(대화 기록 소식 줄)
NEWS_MAX = 60
END_TTL = 30                  # 맺음 카드의 볼 것(파일 찾기) 기억 시간(초)
_SRV = {}

_ready = set()
_cache = {"at": 0.0, "v": None, "gen": -1}
_gen = [0]
_timers = {}
_lock = threading.RLock()


def _now():
    return time.time()


# ------------------------------------------------------------ 칸 더하기
def ensure(store):
    k = id(store)
    if k in _ready:
        return
    with store.lock:
        have = [r[1] for r in store.db.execute("PRAGMA table_info(threads)").fetchall()]
        for col, kind in (("title_by", "TEXT"), ("seen_at", "REAL"), ("old_title", "TEXT")):
            if have and col not in have:
                store.db.execute("ALTER TABLE threads ADD COLUMN %s %s" % (col, kind))
        have = [r[1] for r in store.db.execute("PRAGMA table_info(mine)").fetchall()]
        if have and "kind" not in have:
            store.db.execute("ALTER TABLE mine ADD COLUMN kind TEXT")
        if have and "detail" not in have:   # 3판: 확인 부탁의 {"text", "show", "where"}
            store.db.execute("ALTER TABLE mine ADD COLUMN detail TEXT")
    _ready.add(k)


def bump(*a):
    _gen[0] += 1


# ------------------------------------------------------------ 글 다듬기 (경로·마크다운 기호가 화면에 새지 않게)
_MD_LINK = re.compile(r"\[([^\]]+)\]\([^)]*\)")
_MD_MARK = re.compile(r"(\*\*|__|`+|^#{1,6}\s+|^\s*[-*•]\s+|^\s*>\s?)", re.M)


def plain(s, n=None):
    t = str(s or "")
    t = _MD_LINK.sub(r"\1", t)
    t = _MD_MARK.sub("", t)
    try:
        import dispatch
        t = dispatch._OUTER_PATH.sub("", t)
    except Exception as _oops_e:
        oops.note(_oops_e)
    t = " ".join(t.split()).strip(" ·:-|")
    if n and len(t) > n:
        t = t[:n - 1].rstrip() + "…"
    return t


# ------------------------------------------------------------ 줄의 일
def _jobs(store, tid):
    rows = store.q("SELECT j.* FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job' ORDER BY j.id", (int(tid),))
    out = []
    for r in rows:
        j = dict(r)
        if j["status"] == "canceled" and not (j.get("summary") or j.get("path")):
            continue   # 다른 일과 합쳐져 거둔 일
        out.append(j)
    return out


def _family(store, jobs):
    """줄의 일 번호 + 그 일이 거느린 미션 번호(미션의 확인 카드도 그 줄의 것)."""
    ids = [j["id"] for j in jobs]
    if not ids:
        return []
    kids = store.q("SELECT id FROM jobs WHERE parent IN (%s)" % ",".join("?" * len(ids)), tuple(ids))
    return ids + [k["id"] for k in kids]


def appfix_all(store):
    v = store.get(APPFIX, None) or {}
    return v if isinstance(v, dict) else {}


def _more(a):
    try:
        m = json.loads(a["more"]) if a["more"] else {}
    except (ValueError, TypeError):
        m = {}
    return m if isinstance(m, dict) else {}


def mine_kind(row):
    """mine 한 줄의 갈래: check(plop 이 넣은 확인 부탁, 줄의 내 차례로 감) · mine(내가 말했거나 학교 마감)."""
    r = dict(row)
    if r.get("kind") in ("mine", "check"):
        return r["kind"]
    try:
        import drafts
        if r.get("job_id") and r.get("title") == drafts.PICK_TITLE:
            return "check"
    except Exception as _oops_e:
        oops.note(_oops_e)
    return "mine"


def _need(store, jobs, fam):
    if not jobs:
        return None
    ph = ",".join("?" * len(fam))
    now = _now()
    status = {j["id"]: j["status"] for j in jobs}
    asks = [dict(a) for a in store.q("SELECT * FROM asks WHERE status='pending' AND job_id IN (%s) ORDER BY id" % ph, tuple(fam))]
    asks = [a for a in asks if a["blocking"] or not a["expires"] or now < a["expires"]]
    ship = None
    for a in asks:
        m = _more(a)
        if m.get("ship") or a["kind"] == "올리기":
            ship = ship or (a, m)
            continue
        if status.get(a["job_id"], "running") in ("done", "canceled") and not a["blocking"]:
            continue
        acts = [{"id": "allow", "label": str(m.get("yes_label") or "허용")[:12], "call": {"path": "/ask/%d" % a["id"], "body": {"allow": True}}},
                {"id": "deny", "label": str(m.get("no_label") or "거절")[:12], "call": {"path": "/ask/%d" % a["id"], "body": {"allow": False}}}]   # brief-523 시작 전 카드는 시작·그래도 지금 / 메모에 두기
        if a["mac"]:
            acts = []   # Mac 앞에서 직접 하는 일
        return {"kind": "ask", "text": plain(m.get("say") or a["title"], 80), "note": plain(a["why"], 120) or None,
                "acts": acts, "ref": "ask:%d" % a["id"], "step": "확인하기"}
    try:
        import drafts
        for j in reversed(jobs):
            rec = drafts.record(store, j["id"])
            if rec and rec.get("state") == "open" and rec.get("items"):
                return {"kind": "pick", "text": "시안 %d개 가운데 하나를 골라 주세요" % len(rec["items"]), "acts": [],
                        "open": "drafts", "ref": "job:%d" % j["id"], "step": "시안 고르기"}
    except Exception as _oops_e:
        oops.note(_oops_e)
    if ship:
        a, m = ship
        what = plain((m.get("does") or [""])[0] or a["what"], 60)
        text = "올릴까요? " + what if what else "올릴까요?"
        need = {"kind": "ship", "text": text, "sub": text, "note": plain(a["why"], 120) or None,
                "acts": [{"id": "ship", "label": "올리기", "call": {"path": "/ask/%d" % a["id"], "body": {"allow": True}}},
                         {"id": "later", "label": "나중에", "call": {"path": "/ask/%d" % a["id"], "body": {"allow": False}}}],
                "ref": "ask:%d" % a["id"], "step": "올리기"}
        pairs = [s for s in job_show(store, a["job_id"])[0] if s.get("kind") == "pair" or s.get("clip")]   # 3판: 전후 화면이 있으면 같이 (capture-1210: 찍은 영상도)
        if pairs:
            need["show"] = pairs
        return need
    tids = store.q("SELECT DISTINCT thread FROM thread_items WHERE kind='job' AND ref=?", (jobs[0]["id"],))
    jids = [r["ref"] for r in store.q("SELECT ref FROM thread_items WHERE kind='job' AND thread=?", (tids[0]["thread"],))] if tids else [j["id"] for j in jobs]
    newest = max([float(j.get("created") or 0) for j in jobs] or [0])
    for r in store.q("SELECT * FROM mine WHERE status='open' AND job_id IN (%s) ORDER BY id DESC" % ",".join("?" * len(jids)), tuple(jids)):   # 거둔 일이 남긴 확인 부탁도
        if mine_kind(r) != "check":
            continue
        try:
            import drafts
            if r["title"] == drafts.PICK_TITLE:
                continue   # 시안 고르기는 위에서(기록이 닫혔으면 남은 할 일일 뿐)
        except Exception as _oops_e:
            oops.note(_oops_e)
        if newest > float(r["created"] or 0) + 1:
            continue   # 이 부탁 뒤에 이 줄에서 새 일을 맡겼다(고칠 곳을 말했다): 그 일이 이어 받는다
        need = check_need(r)
        if need:
            return need
    last = jobs[-1]
    if last["status"] == "failed" and not any(j["status"] in ACTIVE for j in jobs):
        return {"kind": "stuck", "text": plain(last.get("error"), 80) or "멈췄어요. 다시 해 볼까요?",
                "acts": [{"id": "retry", "label": "다시 하기", "call": {"path": "/jobs/%d/retry" % last["id"], "body": {}}}],
                "ref": "job:%d" % last["id"], "step": "다시 하기"}
    return None


# ------------------------------------------------------------ 3판: 확인 부탁 = 부탁하는 한 문장 + 볼 것 + 갈 곳 (명세 14-1)
_ASKING_END = re.compile(r"(주세요|주실래요|봐요|보세요|돼요|되나요|할까요|볼까요|드려요)[.!?]?\s*$")
_URLISH = re.compile(r"^(https?://\S+|[a-z][a-z0-9+.-]{1,20}://\S*)$", re.I)
_CHECK_WORD = re.compile(r"\s*(을|를)?\s*(확인|점검|살펴보기|보기)\s*(하기|해 주세요|해주세요)?\s*$")


def ask_sentence(text, name=""):
    """무엇을 봐 달라는지 부탁하는 한 문장. 이미 부탁 꼴이면 그대로, '○○ 확인' 같은 제목 꼴이면 부탁으로 바꾼다."""
    s = plain(text, 200)
    if s and _ASKING_END.search(s):
        return s if s.endswith((".", "?", "!")) else s + "."
    src = (s or plain(name, 60)).strip(" ,.")
    for end, say in (("들어 보기", "들어 봐 주세요."), ("보기", "봐 주세요."), ("고르기", "골라 주세요."), ("듣기", "들어 주세요."),
                     ("켜기", "켜 주세요."), ("해 보기", "해 봐 주세요."), ("하기", "해 주세요.")):
        if src.endswith(end) and len(src) > len(end) and not re.search(r"(확인|점검)\s*하기$", src):
            return src[:-len(end)].rstrip() + " " + say if src[:-len(end)].endswith(" ") else src[:-len(end)] + say
    base = _CHECK_WORD.sub("", src).strip(" ,.")
    if not base:
        return ""
    return "%s이 괜찮은지 봐 주세요." % base if _jong(base[-1]) else "%s가 괜찮은지 봐 주세요." % base


def _jong(ch):
    o = ord(ch)
    if 0xAC00 <= o <= 0xD7A3:
        return (o - 0xAC00) % 28 != 0
    return ch.isdigit() and ch in "013678"


def make_where(place, how):
    """어디서(앱 이름이나 주소) + 어떻게 → {"how", "label", "url"?}. 주소를 모르는 앱은 url 없이(앱은 단추 없이 how 만)."""
    place, how = plain(place, 80), plain(how, 240)
    if not place and not how:
        return None
    w = {"how": how or ("%s에서 봐 주세요." % place)}
    url = place if _URLISH.match(place or "") else None
    if not url:
        apps = ((_conf().get("where_urls")) or {})
        for k, v in apps.items():
            if k and k in (place or ""):
                url = v
                break
    if url:
        w["url"] = url
        host = re.sub(r"^[a-z]+://(www\.)?", "", url, flags=re.I).split("/")[0]
        nm = place if place and not _URLISH.match(place) else host
        w["label"] = "%s 열기" % (nm or "열기")
    elif place:
        w["label"] = "%s 열기" % place
    return w


def _conf():   # 설정 칸 읽기는 config.part 하나로
    import config
    return config.part("flow")


def check_need(r):
    """mine 한 줄(확인 부탁) → need. 볼 것도 갈 곳도 없으면 None(내 차례로 올리지 않는다)."""
    r = dict(r)
    try:
        det = json.loads(r.get("detail") or "{}") or {}
    except (ValueError, TypeError):
        det = {}
    note = plain(str(r.get("note") or "").split(" | ")[0], 240)
    text = det.get("text") or ask_sentence("", r.get("title"))
    show = [_fresh_show(s) for s in (det.get("show") or []) if isinstance(s, dict)]
    where = det.get("where") if isinstance(det.get("where"), dict) else None
    if not det and note:
        where = {"how": note}     # 옛 확인 부탁: 어디서 어떻게는 note 에만 있었다
    if not show and not (where and where.get("how")):
        return None
    mid = "m%d" % r["id"]
    need = {"kind": "check", "text": text or plain(r.get("title"), 60), "sub": plain(r.get("title"), 40) or text,
            "acts": [dict(ACT_OK, call={"path": "/mine/%s" % mid, "body": {"done": True}}), ACT_FIX],
            "ref": "mine:%s" % mid, "step": plain(r.get("title"), 24)}
    if show:
        need["show"] = show[:4]
    if where:
        need["where"] = where
        need["note"] = where.get("how")   # 옛 앱  COMPAT(note 대신 how 를 읽는 앱만 남으면 지움)
    return need


_show_memo = {}


def job_show(store, jid):
    """일 하나의 보여 줄 것(report.show 와 같은 틀)과 보고 → (show, rep). 결과 창(readable.show_for)과 같은 길."""
    H = _SRV.get("H")
    if not jid or not H:
        return [], {}
    key = (int(jid), _gen[0])
    hit = _show_memo.get(key)
    if hit and _now() - hit[0] < END_TTL:
        return hit[1], hit[2]
    show, rep = [], {}
    try:
        import readable
        rep, title, path = readable._rep(store, jid)
        rep = rep or {}
        one = {"id": int(jid), "title": title, "path": path}
        try:
            pairs = H._shots([int(jid)]).get(int(jid))
            if pairs:
                one["shots"] = H._shots_public(int(jid), pairs)
        except Exception as _oops_e:
            oops.note(_oops_e)
        got = H._result_file(path) if path else None
        if not got and path and hasattr(H, "_media_file"):
            got = H._media_file(path)
        if got:
            one["file"] = {"url": "/jobs/%s/file" % jid, "kind": got[1], "name": os.path.basename(got[0])}
            if got[1] != "audio":
                one["thumb"] = "/done/%s/thumb" % jid
            try:
                if H._explain_file(path):
                    one["explain"] = "/done/%s/explain" % jid
            except Exception as _oops_e:
                oops.note(_oops_e)
        show, _log = readable.show_for(one, rep, H)
    except Exception as e:
        sys.stderr.write("[hub] flow show: %s %s\n" % (type(e).__name__, str(e)[:120]))
    if len(_show_memo) > 400:
        _show_memo.clear()
    _show_memo[key] = (_now(), show, rep)
    return show, rep


def _done_jobs(jobs):
    return [j for j in jobs if j["status"] == "done" or (j["status"] == "canceled" and (j.get("summary") or j.get("path")))]


def end_of(store, t, p, jobs):
    """줄 맨 끝 맺음 카드(명세 14-2). 끝난 줄은 result, 하는 중·내 차례는 sofar. 첫 걸음이 끝나기 전에는 None."""
    dones = _done_jobs(jobs)
    if not dones:
        return None
    last = dones[-1]
    show, rep = job_show(store, last["id"])
    if p["phase"] in ("new", "done") and not any(j["status"] in ACTIVE for j in jobs):
        kind, head = "result", plain(rep.get("head") or last.get("summary"), 200)
        if p.get("result") and p["result"].startswith("아이폰·맥"):
            head = (head + " " if head else "") + p["result"]
    else:
        kind = "sofar"
        head = ""
        got = store.get(SOFAR_KEY % int(t["id"]), None) if len(dones) > 1 else None
        if isinstance(got, dict) and got.get("head") and int(got.get("n") or 0) >= len(dones) - 1:
            head = got["head"]
        head = head or plain(rep.get("head") or last.get("summary"), 200)
    if not head and not show:
        return None
    ch = [c for c in (rep.get("changes") or []) if isinstance(c, dict) and c.get("after")]
    media_show = [s for s in (show or []) if s.get("kind") in ("audio", "video", "image")]
    card_show = media_show[:4] if len(media_show) > 1 else list(show or [])[:1]
    e = {"kind": kind, "head": head, "show": card_show, "changes_n": len(ch), "job": last["id"]}
    if (p.get("need") or {}).get("show"):
        e["show"] = []      # 내 차례 카드에 볼 것이 있으면 맺음 카드의 그림은 뺀다
    return e


SOFAR_PROMPT = """너는 plop 의 줄(한 목표를 끝까지 맡는 대화 갈래)이 지금까지 해 온 일을 한두 문장으로 묶는다. 도구는 쓰지 말고 요약 글만 출력한다.
- 해요체, 쉬운 말. 파일 이름·경로·코드 낱말·마크다운 기호·따옴표 없이. 120자 안쪽.
- 무엇을 했고 지금 어디까지 왔는지가 보이게. 걸음을 하나하나 늘어놓지 말 것.

줄 제목: {title}
끝난 걸음(차례대로):
{lines}"""


def sofar_rewrite(store, tid, ask):
    """걸음이 끝날 때마다: 줄의 끝난 일 보고 head 들을 묶어 '지금까지' 한두 문장(가벼운 모델)."""
    import dispatch
    t = dispatch.thread(store, int(tid))
    if not t:
        return None
    jobs = _jobs(store, tid)
    dones = _done_jobs(jobs)
    if len(dones) < 2:
        return None
    lines = []
    for j in dones[-8:]:
        rep = {}
        try:
            rep = dispatch._report(j)
        except Exception as _oops_e:
            oops.note(_oops_e)
        h = plain(rep.get("head") or j.get("summary") or j.get("title"), 140)
        if h:
            lines.append("- %s: %s" % (plain(j.get("title"), 30), h))
    if not lines:
        return None
    ans = ask(SOFAR_PROMPT.replace("{title}", plain(t.get("title"), 40)).replace("{lines}", "\n".join(lines)))
    s = str(ans or "").strip()
    if not s:
        return None
    try:
        import readable
        s = readable.one_line(s)
    except Exception:
        s = plain(s)
    try:
        import voice
        s = voice.say(s)
    except Exception as _oops_e:
        oops.note(_oops_e)
    s = plain(s, 200)
    if not s:
        return None
    store.set(SOFAR_KEY % int(tid), {"head": s, "n": len(dones), "at": _now()})
    bump()
    return s


def _result_line(store, j):
    try:
        import dispatch
        rep = dispatch._report(j)
    except Exception:
        rep = {}
    return plain(rep.get("head") or j.get("summary") or "", 90)


def _steps(jobs, need, appfix_wait):
    out = []
    for j in jobs:
        s = j["status"]
        st = "d" if s in ("done", "canceled", "failed") else ("r" if s == "running" else "w")
        if s == "failed" and need and need.get("kind") == "stuck":
            continue   # 멈춘 걸음은 '다시 하기'로
        out.append({"t": plain(j.get("title"), 30) or "일", "s": st, "job": j["id"]})
    if need:
        out.append({"t": need.get("step") or need.get("text") or "", "s": "m"})
    if appfix_wait:
        out.append({"t": APPFIX_STEP, "s": "r"})
    if len(out) > STEPS_MAX:
        cut = len(out) - (STEPS_MAX - 1)
        head = out[:cut]
        if all(x["s"] == "d" for x in head):
            out = [{"t": "%d단계 끝남" % len(head), "s": "d"}] + out[cut:]
        else:
            out = out[-STEPS_MAX:]
    return out


def phase(store, t):
    """줄 하나 → {"phase", "now", "need", "steps", "result"?}."""
    ensure(store)
    t = dict(t)
    tid = t["id"]
    jobs = _jobs(store, tid)
    if not jobs:
        return {"phase": "done", "now": "대화", "need": None, "steps": []}
    fam = _family(store, jobs)
    af = appfix_all(store)
    wait = [j["id"] for j in jobs if (af.get(str(j["id"])) or {}).get("state") == "wait"]
    need = _need(store, jobs, fam)
    if need:
        need.setdefault("sub", need["text"])
    steps = _steps(jobs, need, bool(wait))
    if need:
        return {"phase": "me", "now": need["text"], "need": need, "steps": steps}
    if any(j["status"] in ACTIVE for j in jobs):
        try:
            import dispatch
            nw, _ = dispatch.thread_now(store, tid)
        except Exception:
            nw = ""
        return {"phase": "run", "now": plain(nw, 60), "need": None, "steps": steps}
    if wait:
        return {"phase": "run", "now": APPFIX_NOW, "need": None, "steps": steps}
    last = jobs[-1]
    res = _result_line(store, last)
    if last["status"] == "done" or (last["status"] == "canceled" and (last.get("summary") or last.get("path"))):
        fin = float(last.get("finished") or 0)
        a = af.get(str(last["id"])) or {}
        if a.get("state") == "in":
            fin = max(fin, float(a.get("in_at") or 0))
            res = "아이폰·맥 %s판에 들어갔어요" % ((a.get("build") + " ") if a.get("build") else "")
        seen = t.get("seen_at")
        if seen is None:
            fresh = store.q("SELECT 1 FROM done WHERE job_id=? AND fresh=1 LIMIT 1", (last["id"],))
            is_new = bool(fresh)
        else:
            is_new = fin > float(seen)
        if is_new and _now() - fin < NEW_DAYS * 86400:
            return {"phase": "new", "now": res, "need": None, "steps": steps, "result": res}
    return {"phase": "done", "now": "", "need": None, "steps": steps, "result": res}


def decorate(store, t, d):
    """dispatch.thread_public 끝에서 부른다. 옛 칸은 그대로 두고 더한다."""
    try:
        p = phase(store, t)
    except Exception as e:
        sys.stderr.write("[hub] flow phase: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return d
    d["phase"] = p["phase"]
    d["need"] = p["need"]
    d["steps"] = p["steps"]
    d["sub"] = p["now"] if p["phase"] != "done" else ""    # 줄 행의 밑글 한 줄(me: need.sub · run: now · new: 결과 한 줄)
    if p["phase"] == "me" and p["need"].get("sub"):
        d["sub"] = p["need"]["sub"]
    d["title_by"] = (t.get("title_by") if isinstance(t, dict) else None) or "auto"
    try:   # 3판: 줄 맨 끝 맺음 카드
        e = end_of(store, t, p, _jobs(store, t["id"]))
        if e:
            d["end"] = e
    except Exception as ex:
        sys.stderr.write("[hub] flow end: %s %s\n" % (type(ex).__name__, str(ex)[:120]))
    if d.get("title"):
        d["title"] = plain(d["title"], 40) or d["title"]
    return d


# ------------------------------------------------------------ 열어 봄
def seen(store, tid):
    ensure(store)
    now = _now()
    store.x("UPDATE threads SET seen_at=? WHERE id=?", (now, int(tid)))
    cleared = []
    for j in _jobs(store, tid):
        try:
            if store.q("SELECT 1 FROM done WHERE job_id=? AND fresh=1", (j["id"],)):
                _raw_done_seen(store)(j["id"])
                cleared.append(j["id"])
        except Exception as _oops_e:
            oops.note(_oops_e)
    store.changed()
    return {"ok": True, "id": int(tid), "seen_at": now, "cleared": cleared}


def _raw_done_seen(store):
    return getattr(store, "_flow_raw_done_seen", store.done_seen)


# ------------------------------------------------------------ 받은 편지함
def _thread_rows(store):
    return [dict(r) for r in store.q("SELECT * FROM threads WHERE state!='hidden' AND updated>? ORDER BY updated DESC LIMIT 120",
                                      (_now() - INBOX_DAYS * 86400,))]


def _candidates(store):
    """내 차례·새 결과일 수 있는 줄만 몇 번의 질의로 고른다(가벼운 inbox 용)."""
    now = _now()
    ids = set()
    q = lambda sql, a=(): [r[0] for r in store.q(sql, a)]
    ids.update(q("SELECT DISTINCT i.thread FROM asks a JOIN jobs j ON j.id=a.job_id JOIN thread_items i ON i.kind='job' "
                 "AND (i.ref=j.id OR i.ref=j.parent) WHERE a.status='pending'"))
    ids.update(q("SELECT DISTINCT i.thread FROM mine m JOIN thread_items i ON i.kind='job' AND i.ref=m.job_id WHERE m.status='open'"))
    ids.update(q("SELECT DISTINCT i.thread FROM thread_items i JOIN jobs j ON j.id=i.ref AND i.kind='job' WHERE j.status='failed' "
                 "AND IFNULL(j.finished, j.created)>?", (now - INBOX_DAYS * 86400,)))
    ids.update(q("SELECT DISTINCT i.thread FROM done d JOIN thread_items i ON i.kind='job' AND i.ref=d.job_id JOIN threads t ON t.id=i.thread "
                 "WHERE d.at>? AND (d.fresh=1 OR (t.seen_at IS NOT NULL AND d.at>t.seen_at))", (now - NEW_DAYS * 86400,)))
    jobs = []
    for k, v in store.q("SELECT k, v FROM kv WHERE k LIKE 'drafts:%'"):
        if k.count(":") == 1 and '"open"' in str(v or ""):
            try:
                jobs.append(int(k.split(":")[1]))
            except ValueError:
                pass
    for k, v in appfix_all(store).items():
        if (v or {}).get("state") == "in" and now - float(v.get("in_at") or 0) < NEW_DAYS * 86400:
            jobs.append(int(k))
    if jobs:
        ids.update(q("SELECT DISTINCT thread FROM thread_items WHERE kind='job' AND ref IN (%s)" % ",".join("?" * len(jobs)), tuple(jobs)))
    if not ids:
        return []
    return [dict(r) for r in store.q("SELECT * FROM threads WHERE state!='hidden' AND id IN (%s) ORDER BY updated DESC" % ",".join("?" * len(ids)),
                                      tuple(ids))]


def inbox(store, full=True):
    ensure(store)
    if not full:
        with _lock:
            if _cache["v"] is not None and _cache["gen"] == _gen[0] and _now() - _cache["at"] < 30:
                return _cache["v"]
    import dispatch
    me, new = [], []
    rows = _thread_rows(store) if full else _candidates(store)
    for t in rows:
        if full:
            d = dispatch.thread_public(store, t)
            ph = d.get("phase")
        else:
            p = phase(store, t)
            ph, d = p["phase"], {"id": t["id"], "title": plain(t.get("title"), 40), "project": t.get("project"), "phase": p["phase"],
                                  "sub": p["now"], "need": p["need"]}
        if ph == "me":
            me.append(d)
        elif ph == "new":
            new.append(d)
    out = {"count": len(me), "me": me, "new": new}
    if full:
        out["news"] = news(store)
    else:
        with _lock:
            _cache.update(at=_now(), v=out, gen=_gen[0])
    return out


def news(store, n=30):
    """소식: 에이전트 글(학교·Mac), 매일 정리, 할 일 기한. 숫자에 들어가지 않는다."""
    out = []
    try:
        for m in store.msg_list(n=40):
            if m.get("from") != "agent" or m.get("quiet"):
                continue
            out.append({"kind": "msg", "id": m["id"], "agent": m.get("agent"), "who": store.agent_label(m.get("agent")),
                        "text": plain(m.get("text"), 160), "day": m.get("day"), "at": m.get("at"),
                        "waiting": bool(m.get("waiting")), "unread": bool(m.get("unread"))})
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        today = time.strftime("%Y-%m-%d")
        for m in store.mine_list():
            if m.get("done") or m.get("kind") == "check":
                continue
            due = m.get("due") or {}
            if due.get("day") and due["day"] <= today:
                out.append({"kind": "due", "id": m["id"], "text": plain(m.get("title"), 60), "day": due["day"], "at": due.get("time") or "",
                            "late": due["day"] < today})
    except Exception as _oops_e:
        oops.note(_oops_e)
    out.sort(key=lambda x: (x.get("day") or "", x.get("at") or ""), reverse=True)
    return out[:n]


# ------------------------------------------------------------ 앱 고침은 앱에 들어가야 끝남
def _appfix_rel(jid):
    try:
        import config
        return "%s/플롭-%d-앱고칠거리.md" % (config.drafts().rstrip("/"), int(jid))
    except Exception:
        return APPFIX_FILE % int(jid)


def appfix_mark(store, jid, path=None, at=None):
    af = dict(appfix_all(store))
    k = str(int(jid))
    if (af.get(k) or {}).get("state") == "in":
        return af[k]
    af[k] = {"file": path or APPFIX_FILE % int(jid), "at": at or _now(), "state": "wait"}
    store.set(APPFIX, af)
    bump()
    return af[k]


def appfix_check(store, jid, work_dir):
    for rel in dict.fromkeys((_appfix_rel(jid), APPFIX_FILE % int(jid))):
        p = os.path.join(work_dir, rel)
        if os.path.isfile(p):
            j = store.job(int(jid)) or {}
            if os.path.getmtime(p) >= float(j.get("started") or j.get("created") or 0) - 60:
                return appfix_mark(store, jid, rel, os.path.getmtime(p))
    return None


def appfix_list(store):
    import dispatch
    out = []
    for k, v in sorted(appfix_all(store).items(), key=lambda kv: float((kv[1] or {}).get("at") or 0)):
        if (v or {}).get("state") != "wait":
            continue
        tid = dispatch.mapped(store, "job", int(k))
        t = dispatch.thread(store, tid) if tid else None
        j = store.job(int(k)) or {}
        out.append({"job": int(k), "file": v.get("file"), "at": v.get("at"), "thread": tid,
                    "title": plain((t or {}).get("title") or j.get("title"), 40), "job_title": plain(j.get("title"), 40)})
    return out


def appfix_in(store, jid, build=None):
    af = dict(appfix_all(store))
    k = str(int(jid))
    if k not in af:
        raise KeyError(k)
    now = _now()
    af[k] = dict(af[k], state="in", in_at=now, build=str(build or "")[:20] or None)
    store.set(APPFIX, af)
    tail = "아이폰·맥 %s판에 들어갔어요." % (af[k]["build"] + " " if af[k]["build"] else "")
    r = store.q("SELECT rowid AS rid, summary FROM done WHERE job_id=? ORDER BY at DESC LIMIT 1", (int(jid),))
    if r and tail not in str(r[0]["summary"] or ""):
        store.x("UPDATE done SET summary=?, fresh=1 WHERE rowid=?", (((r[0]["summary"] or "").rstrip() + " " + tail).strip(), r[0]["rid"]))
    bump()
    store.changed()
    try:
        import dispatch
        tid = dispatch.mapped(store, "job", int(jid))
        t = dispatch.thread(store, tid) if tid else None
        if t:
            _send(store, "done", plain(t.get("title"), 60), tail, {"id": int(jid), "level": 4, "open": "thread:%d" % tid,
                                                                 "thread": tid, "nid": "done-%d" % int(jid), "flow": True})
    except Exception as _oops_e:
        oops.note(_oops_e)
    return af[k]


# ------------------------------------------------------------ 확인할 것 (plop 이 넣은 확인 부탁)
_NONE_CELL = re.compile(r"^\s*(없음|없어요|없습니다|해당 없음|-|—)?\s*[.]?\s*$")


def _cell(s):
    s = str(s or "").strip()
    return "" if _NONE_CELL.match(s) else s


def _short_name(text):
    """부탁 문장 → 목록에 쓸 짧은 이름(20자 안팎)."""
    s = plain(text, 200)
    s = re.sub(r"\s*(이|가|을|를)?\s*(마음에 드는지|괜찮은지|제대로 [^\s]+지|잘 [^\s]+지|맞는지|보이는지|나오는지|들리는지)\b.*$", "", s)
    s = re.sub(r"[.!?]\s*$", "", s).strip()
    return plain(s, 24) or plain(text, 24)


def _report_add(store, jid, files=None, more=None):
    """일의 보고(jobs.report)에 보여 줄 것·더 알아둘 것을 덧붙인다. 붙인 보여 줄 것의 자리 번호 목록을 돌려준다."""
    r = store.q("SELECT report FROM jobs WHERE id=?", (int(jid),))
    try:
        rep = json.loads(r[0]["report"]) if r and r[0]["report"] else {}
    except (ValueError, TypeError):
        rep = {}
    if not isinstance(rep, dict):
        rep = {}
    idx = []
    if files:
        have = rep.setdefault("show_files", [])
        for f in files:
            n = next((i for i, x in enumerate(have) if x.get("path") == f["path"]), None)
            if n is None:
                have.append(f)
                n = len(have) - 1
            idx.append(n)
    if more:
        mm = rep.setdefault("more", [])
        for m in more:
            if m and m not in mm:
                mm.append(m)
    store.x("UPDATE jobs SET report=? WHERE id=?", (json.dumps(rep, ensure_ascii=False), int(jid)))
    return idx


def _show_files(store, jid, cell):
    """'볼 것' 칸의 파일들 → 보여 줄 것 [{kind,url,caption?}] (결과 창과 같은 길 /done/<일>/show/<n>)."""
    H = _SRV.get("H")
    if not cell or not H:
        return []
    try:
        import readable
        norm = readable.norm_path
    except Exception:
        norm = lambda p: p.strip()
    files = []
    for raw in re.split(r"\s*[,،、]\s+|\s+·\s+|\s*;\s*", cell):
        p, _, cap = raw.partition("(")
        p = norm(p.strip())
        if not p:
            continue
        got = H._result_file(p)
        if not got and hasattr(H, "_media_file"):
            got = H._media_file(p)
        if not got:
            continue
        files.append(({"path": p, "caption": plain(cap.rstrip(")"), 40)}, got[1], got[0]))
    if not files:
        return []
    idx = _report_add(store, jid, files=[f for f, _, _ in files[:6]])
    out = []
    for n, (f, kind, real) in zip(idx, files):
        s = _show_one(jid, n, kind, real, f.get("caption"))
        if s:
            s["path"] = f["path"]   # plop-486: 자리 번호가 바뀌어도 이 파일을 다시 찾게(화면에는 check_need 가 떼고 낸다)
            out.append(s)
    return out


def _show_one(jid, n, kind, real, caption=None):
    base = "/done/%d/show/%d" % (int(jid), n)
    name = os.path.basename(real)
    if kind == "html":
        s = {"kind": "page", "url": base, "thumb": base + "/thumb"}
    elif kind == "audio":
        s = {"kind": "audio", "url": base, "name": name}
        if os.path.splitext(real)[1].lower() in (".caf", ".aiff", ".aif"):
            s["play_url"] = base + "?play=1"
    elif kind == "video":
        s = {"kind": "video", "url": base, "thumb": base + "/thumb", "name": name}
    elif kind in ("image", "pdf"):
        s = {"kind": kind, "url": base, "name": name}
    elif kind == "text":
        s = {"kind": "doc", "url": base + "/doc"}
    else:
        return None
    if caption:
        s["caption"] = caption
    return s


SHOW_URL = re.compile(r"^/done/(\d+)/show/(\d+)(?:/doc)?$")


def _fresh_show(s):
    """plop-486: 확인 부탁에 담아 둔 볼 것 하나를 지금 파일에 맞춘다. /done/<일>/show/<n> 은 자리 번호라, 같은 일을 다시 돌려
    보여 줄 것 목록이 바뀌면 옛 '화면' 카드가 새 글(md)을 가리켰고 아이폰 보기 창이 그 날 글을 html 로 넣어 한 덩어리로 보였다.
    담아 둔 파일(path)이 있으면 그 파일의 지금 번호로(목록에서 빠졌으면 다시 붙여), 없으면(옛 부탁) 그 번호의 지금 파일 종류로."""
    out = {k: v for k, v in s.items() if k != "path"}
    m = SHOW_URL.match(str(s.get("url") or ""))
    H, srv = _SRV.get("H"), _SRV.get("srv")
    if not m or not H or not srv:
        return out
    try:
        import readable
        store = srv.STORE
        jid, n = int(m.group(1)), int(m.group(2))
        files = (readable._rep(store, jid)[0] or {}).get("show_files") or []
        path = s.get("path")
        if path:
            n = next((i for i, f in enumerate(files) if f.get("path") == path), None)
            if n is None:
                n = _report_add(store, jid, files=[{"path": path, "caption": s.get("caption") or ""}])[0]
        elif n < len(files):
            path = files[n].get("path")
        got = H._result_file(path) if path else None
        if not got and path and hasattr(H, "_media_file"):
            got = H._media_file(path)
        if not got:
            return out
        return _show_one(jid, n, got[1], got[0], s.get("caption")) or out
    except Exception as e:
        sys.stderr.write("[hub] flow fresh show: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return out


def add_checks(store, jid, text):
    """일의 마지막 답의 "확인할 것:" 줄 → 그 줄의 내 차례(확인 부탁).
    3판 네 칸: 무엇을(부탁 한 문장) | 볼 것(찍어 둔 파일) | 어디서(앱 이름이나 주소) | 어떻게(한두 문장).
    옛 두 칸(이름 | 어디서 무엇을 보면 되는지)도 받는다. 볼 것도 갈 곳도 없으면 결과의 '더 알아둘 것'으로."""
    got = []
    frm = (store.job(jid) or {}).get("title")
    for line in CHECK_LINE.findall(text or "")[:2]:
        cells = [c for c in line.strip().split("|")]
        what = plain(_cell(cells[0]), 200)
        if not what:
            continue
        if len(cells) >= 3:
            look, place, how = (_cell(c) for c in (cells + ["", "", ""])[1:4])
            show = _show_files(store, jid, look)
            where = make_where(place, how) if (place or how) else None
            sentence = ask_sentence(what)
            if not show and not where:
                _report_add(store, jid, more=[sentence])
                continue
            name = _short_name(sentence)
            det = {"text": sentence, "show": show, "where": where}
            mid = store.add_mine(name, frm=frm, quiet=True, job_id=jid, note=(where or {}).get("how") or "")
        else:
            name = plain(what, 40)
            note = plain(_cell(cells[1]) if len(cells) > 1 else "", 200)
            if not note:
                _report_add(store, jid, more=[ask_sentence("", name)])
                continue
            det = {"text": ask_sentence("", name), "show": [], "where": {"how": note}}
            mid = store.add_mine(name, frm=frm, quiet=True, job_id=jid, note=note)
        store.x("UPDATE mine SET kind='check', detail=? WHERE id=?", (json.dumps(det, ensure_ascii=False), mid))
        got.append(mid)
    return got


# ------------------------------------------------------------ 푸시 두 가지
def _send(store, kind, title, text, extra):
    raw = getattr(store, "_flow_raw_notify", None) or store.notify
    raw(kind, title, text, extra)


def _thread_of_job(store, jid):
    import dispatch
    j = store.job(int(jid)) if jid else None
    if not j:
        return None
    tid = dispatch.mapped(store, "job", int(j["id"]))
    if not tid and j.get("parent"):
        tid = dispatch.mapped(store, "job", int(j["parent"]))
    return tid


def _decide_done(store, tid, kind, title, text, extra):
    with _lock:
        _timers.pop(tid, None)
    import dispatch
    t = dispatch.thread(store, tid)
    if not t:
        return _send(store, kind, title, text, extra)
    p = phase(store, t)
    name = plain(t.get("title"), 60) or title
    ex = dict(extra, thread=tid, flow=True)
    add_news(store, tid, p)
    if p["phase"] == "run":
        return None                                   # 줄이 이어지는 가운데 걸음: 줄 화면에만
    if p["phase"] == "me":
        if p["need"]["kind"] in ("ask", "ship"):
            return None                               # 확인 카드가 이미 내 차례 푸시로 감
        return _send(store, "turn", name, p["need"]["text"], dict(ex, level=1, open="thread:%d" % tid, nid="turn-%d" % tid))
    return _send(store, kind, name, p.get("result") or text, ex)


def wrap_notify(store):
    raw = store.notify
    store._flow_raw_notify = raw

    def notify(kind, title, text, extra=None):
        extra = dict(extra or {})
        try:
            if extra.get("flow") or kind in ("clear", "msg", "test"):
                return raw(kind, title, text, extra)
            if kind == "done" and extra.get("id"):
                tid = _thread_of_job(store, extra["id"])
                if tid:
                    with _lock:
                        old = _timers.pop(tid, None)
                        if old:
                            old.cancel()
                        tm = threading.Timer(PUSH_WAIT, _decide_done, args=(store, tid, kind, title, text, extra))
                        tm.daemon = True
                        _timers[tid] = tm
                    tm.start()
                    return None
            if kind == "ask" and extra.get("id"):
                a = store.ask(int(extra["id"]))
                tid = _thread_of_job(store, a.get("job_id")) if a else None
                if tid:
                    import dispatch
                    t = dispatch.thread(store, tid) or {}
                    p = phase(store, t)
                    if p["need"]:
                        extra.update(thread=tid, say=p["need"]["text"])
                        title = plain(t.get("title"), 60) or title
                        add_news(store, tid, p)
                    with _lock:
                        old = _timers.pop(tid, None)
                        if old:
                            old.cancel()      # 끝남 푸시 대신 이 내 차례 푸시 하나
            if kind == "failed" and extra.get("id"):
                tid = _thread_of_job(store, extra["id"])
                if tid:
                    def later():
                        try:
                            import dispatch
                            t = dispatch.thread(store, tid) or {}
                            p = phase(store, t)
                            if p["phase"] == "me" and (p.get("need") or {}).get("kind") == "stuck":
                                add_news(store, tid, p)
                                return _send(store, "turn", plain(t.get("title"), 60) or title, p["need"]["text"],
                                             dict(extra, level=1, thread=tid, open="thread:%d" % tid, nid="turn-%d" % tid, flow=True))
                        except Exception as e:
                            sys.stderr.write("[hub] flow 멈춤 알림: %s\n" % type(e).__name__)
                        raw(kind, title, text, extra)   # polish-1210 멈춤 알림: 내 차례로 못 보내면 원래 멈춤 알림이라도
                    tm = threading.Timer(PUSH_WAIT, later)
                    tm.daemon = True
                    tm.start()
                    return None
        except Exception as e:
            sys.stderr.write("[hub] flow notify: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return raw(kind, title, text, extra)
    store.notify = notify


def patch_apns(store):
    """배지 = 내 차례 줄 수, 푸시에 줄 번호를 싣는다."""
    try:
        from channels import apns
    except Exception:
        return
    if getattr(apns.Push, "_flow", False):
        return
    raw_plan = apns.Push.plan

    def plan(self, kind, title, text, extra, now):
        note = raw_plan(self, kind, title, text, extra, now)
        if note and note.get("type") == "alert" and extra.get("thread"):
            note["payload"]["thread"] = int(extra["thread"])
        return note

    def badge(self):
        try:
            return int(inbox(self.store or store, full=False)["count"])
        except Exception:
            return None
    apns.Push.plan = plan
    apns.Push.badge = badge
    apns.Push._flow = True


# ------------------------------------------------------------ 제목
def set_title(store, tid, title, by="auto"):
    """by=auto 는 title_by=user 인 줄을 건드리지 않는다. 바꾸면 old_title 에 앞 제목."""
    ensure(store)
    title = plain(title, 40)
    if not title:
        return False
    r = store.q("SELECT title, title_by FROM threads WHERE id=?", (int(tid),))
    if not r:
        return False
    if by == "auto" and r[0]["title_by"] == "user":
        return False
    if (r[0]["title"] or "") == title:
        if by == "user":
            store.x("UPDATE threads SET title_by='user' WHERE id=?", (int(tid),))
        return False
    store.x("UPDATE threads SET old_title=?, title=?, title_by=? WHERE id=?", (r[0]["title"], title, by, int(tid)))
    bump()
    return True


RETITLE_KEY = "flow_retitle"
RETITLE_PROMPT = """너는 plop 의 줄(한 목표를 끝까지 맡는 대화 갈래) 제목을 다시 짓는다. 도구는 쓰지 말고 JSON 하나만 출력한다.
지금 제목은 줄을 연 첫 걸음의 이름이라 "시안 만들기·알아보기·계획 세우기·검토하기"처럼 걸음으로 끝나는 것이 많다.
줄마다 처음 맡긴 말과 걸음들을 보고, 그 줄이 끝내 이루려는 목표로 제목을 짓는다.
- 24자 안, 한국어, 목표가 드러나게(예: "카드 목록 속도 개선 시안 만들기"가 아니라 "카드 목록 빠르게 하기").
- 프로젝트 이름은 넣지 않는다. 지금 제목이 이미 목표를 잘 말하면 그대로 둔다(title 에 지금 제목).
줄:
{lines}
출력 형식
{"items":[{"id":번호,"title":"새 제목"}]}"""


def retitle_lines(store, days=10, n=40):
    rows = [dict(r) for r in store.q("SELECT * FROM threads WHERE state!='hidden' AND updated>? AND IFNULL(title_by,'auto')!='user' "
                                      "ORDER BY updated DESC LIMIT ?", (_now() - days * 86400, n))]
    out = []
    for t in rows:
        js = _jobs(store, t["id"])
        if not js:
            continue
        try:
            import dispatch
            ask = dispatch._ask_text(js[0].get("raw"))
        except Exception:
            ask = js[0].get("raw") or ""
        out.append((t, "  L%d 지금 제목: %s / 프로젝트: %s / 처음 맡긴 말: %s / 걸음: %s" % (
            t["id"], t.get("title") or "", t.get("project") or "없음", plain(ask, 160),
            ", ".join(plain(j.get("title"), 24) for j in js[-6:]))))
    return out


def retitle_apply(store, ans, rows):
    m = re.search(r"\{.*\}", ans or "", re.S)
    if not m:
        return []
    try:
        items = json.loads(m.group(0)).get("items") or []
    except ValueError:
        return []
    ids = {t["id"] for t, _ in rows}
    changed = []
    for it in items:
        try:
            tid = int(str(it.get("id")).lstrip("Ll"))
        except (TypeError, ValueError):
            continue
        if tid in ids and set_title(store, tid, it.get("title"), by="auto"):
            changed.append(tid)
    if changed:
        store.changed()
    return changed


def retitle_once(store, ask, force=False):
    """한 번 손보기: 최근 10일 열린 줄의 걸음 이름 제목을 가벼운 AI 한 번으로 목표 제목으로. old_title 로 되돌릴 수 있다."""
    if store.get(RETITLE_KEY) and not force:
        return None
    rows = retitle_lines(store)
    if not rows:
        store.set(RETITLE_KEY, {"at": _now(), "n": 0})
        return []
    ans = ask(RETITLE_PROMPT.replace("{lines}", "\n".join(x for _, x in rows)))
    if not ans:
        return None   # 다음에 켤 때 다시
    got = retitle_apply(store, ans, rows)
    store.set(RETITLE_KEY, {"at": _now(), "n": len(got), "ids": got})
    return got


def retitle_undo(store):
    v = store.get(RETITLE_KEY) or {}
    back = []
    for tid in v.get("ids") or []:
        r = store.q("SELECT old_title, title_by FROM threads WHERE id=?", (int(tid),))
        if r and r[0]["old_title"] and r[0]["title_by"] != "user":
            store.x("UPDATE threads SET title=old_title, old_title=NULL WHERE id=?", (int(tid),))
            back.append(tid)
    store.changed()
    return back


SORT_KEY = "flow_minesort"
SORT_PROMPT = """너는 plop 의 '내 할 일' 가운데 AI 가 남긴 것을 가른다. 도구는 쓰지 말고 JSON 하나만 출력한다.
할 일마다 셋 중 하나를 고른다.
- check: plop 이 만든 결과를 사람이 켜 보거나 보거나 들어 보며 확인하는 것(새 판 켜 보기, 화면·소리 확인, 시안 보기). 그 일의 줄 안에서 '내 차례'로 보인다.
- mine: 결과와 따로, 사람이 바깥에서 직접 해야 하는 일(계정 로그인·계약·결제, 서류 내기·도장, 어디 가기, 전화, 정해진 마감이 있는 일).
- drop: plop 이나 다른 AI 가 할 수 있어 사람에게 넘길 까닭이 없는 것(예: 앱 담당에게 넘기기, 파일 옮기기).
할 일(번호: 이름 / 설명 / 남긴 일):
{items}
출력 형식
{"items":[{"id":번호,"kind":"check"}]}"""


def sort_items(store):
    rows = [dict(r) for r in store.q("SELECT * FROM mine WHERE status='open' AND job_id IS NOT NULL AND kind IS NULL ORDER BY id DESC LIMIT 30")]
    try:
        import drafts
        rows = [r for r in rows if r["title"] != drafts.PICK_TITLE]
    except Exception as _oops_e:
        oops.note(_oops_e)
    return rows


def sort_apply(store, ans, rows):
    m = re.search(r"\{.*\}", ans or "", re.S)
    if not m:
        return {}
    try:
        items = json.loads(m.group(0)).get("items") or []
    except ValueError:
        return {}
    ids = {r["id"] for r in rows}
    got = {}
    for it in items:
        try:
            mid = int(str(it.get("id")).lstrip("m"))
        except (TypeError, ValueError):
            continue
        k = str(it.get("kind") or "")
        if mid not in ids or k not in ("check", "mine", "drop"):
            continue
        if k == "drop":
            store.x("UPDATE mine SET status='dropped', done_at=?, kind='check' WHERE id=?", (_now(), mid))
        else:
            store.x("UPDATE mine SET kind=? WHERE id=?", (k, mid))
        got[mid] = k
    if got:
        bump()
        store.changed()
    return got


def sort_once(store, ask, force=False):
    """남아 있는 AI 가 남긴 할 일을 check·mine·drop 으로 한 번 가른다(앞으로는 '확인할 것:' 줄로 처음부터 갈림)."""
    if store.get(SORT_KEY) and not force:
        return None
    rows = sort_items(store)
    if not rows:
        store.set(SORT_KEY, {"at": _now(), "n": 0})
        return {}
    lines = "\n".join("  m%d: %s / %s / %s" % (r["id"], plain(r["title"], 60), plain(r["note"], 140), plain(r["frm"], 40)) for r in rows)
    ans = ask(SORT_PROMPT.replace("{items}", lines))
    if not ans:
        return None
    got = sort_apply(store, ans, rows)
    store.set(SORT_KEY, {"at": _now(), "got": {str(k): v for k, v in got.items()}})
    return got


# ------------------------------------------------------------ 처음 한 번 맞추기
BOOT_KEY = "flow_boot"
BOOT_APPFIX = (384, 389, 391, 393)   # 12-03 19:30 앱에 안 들어간 채 끝난 앱 고침


def boot(store, work_dir=None):
    """옛 자료를 새 구조에 맞춘다(한 번만): 이미 열어 본 끝난 줄은 seen_at, 남은 확인 부탁의 갈래, 앱에 안 들어간 고침."""
    ensure(store)
    now = _now()
    if work_dir and not store.get(BOOT_KEY + "_appfix"):
        # 앱에 아직 안 들어간 고침(명세 5절 처음 값). 파일이 있는 것만
        n = 0
        for jid in BOOT_APPFIX:
            for rel in dict.fromkeys((_appfix_rel(jid), APPFIX_FILE % jid)):
                f = os.path.join(work_dir, rel)
                if os.path.isfile(f) and str(jid) not in appfix_all(store) and store.job(jid):
                    appfix_mark(store, jid, rel, os.path.getmtime(f))
                    n += 1
        store.set(BOOT_KEY + "_appfix", {"at": now, "n": n})
    if store.get(BOOT_KEY):
        return None
    # 열어 본 줄: 마지막 끝난 일의 fresh 가 없으면 지금 본 것으로
    for t in store.q("SELECT id FROM threads WHERE seen_at IS NULL"):
        js = _jobs(store, t["id"])
        last = js[-1] if js else None
        if not last or not store.q("SELECT 1 FROM done WHERE job_id=? AND fresh=1", (last["id"],)):
            store.x("UPDATE threads SET seen_at=? WHERE id=?", (now, t["id"]))
    store.set(BOOT_KEY, {"at": now})
    return True


# ------------------------------------------------------------ 3판: 줄 화면 경과 줄·대화 기록 소식 (명세 14-3)
def step_pos(steps):
    """걸음 목록 → {"step_i", "step_n", "step_t"} (접힌 "N걸음 끝남"도 셈에 넣는다). 걸음이 없으면 {}."""
    total, items = 0, []
    for s in steps or []:
        m = re.match(r"^(\d+)(?:걸음|단계) 끝남$", s.get("t") or "") if s.get("s") == "d" and "job" not in s else None   # COMPAT(12-10 앞 '걸음' 기록, 2027-01 지나면 '걸음' 뺌)
        if m:
            total += int(m.group(1))
            continue
        total += 1
        items.append((total, s))
    if not items:
        return {}
    cur = (next((x for x in items if x[1]["s"] in ("r", "m")), None) or next((x for x in items if x[1]["s"] == "w"), None)
           or items[-1])
    return {"step_i": cur[0], "step_n": total, "step_t": cur[1].get("t") or ""}


def _human_ask(a):
    note = str(a.get("note") or "")
    if a["status"] not in ("allowed", "denied") or "자동" in note or "안전선" in note:
        return False
    return float(a.get("decided") or 0) - float(a.get("created") or 0) >= 1.5


def flow_items(store, tid, items):
    """GET /threads/:id 의 items 에 opened·step·answer·moved 를 시간 자리에 끼운다(있던 것의 차례는 그대로)."""
    import dispatch
    t = dispatch.thread(store, int(tid)) or {}
    jobs = _jobs(store, tid)
    add = []
    for j in jobs:
        s = j["status"]
        title = plain(j.get("title"), 30) or "일"
        if s in ("done", "failed") or (s == "canceled" and (j.get("summary") or j.get("path"))):
            at = float(j.get("finished") or j.get("started") or j.get("created") or 0)
            st = {"kind": "step", "t": title, "s": "d", "at": at, "job": j["id"]}
            if j.get("started") and j.get("finished"):
                st["took"] = max(0, int(float(j["finished"]) - float(j["started"])))
            if s == "failed":
                st["failed"] = True
        elif s in ("running", "planning"):
            at = float(j.get("started") or j.get("created") or 0)
            st = {"kind": "step", "t": title, "s": "r", "at": at, "job": j["id"]}
        else:
            continue
        try:
            f = dispatch.ai_family(j.get("engine"), j.get("model"))
            if f and f != "tool":
                st["ai"] = f
        except Exception as _oops_e:
            oops.note(_oops_e)
        add.append(st)
    fam = _family(store, jobs)
    if fam:
        ph = ",".join("?" * len(fam))
        for a in store.q("SELECT * FROM asks WHERE status IN ('allowed','denied') AND job_id IN (%s) ORDER BY id" % ph, tuple(fam)):
            a = dict(a)
            if not _human_ask(a):
                continue
            m = _more(a)
            yes = a["status"] == "allowed"
            if m.get("ship") or a["kind"] == "올리기":
                txt = "올리기 · %s" % ("올렸어요" if yes else "나중에")
            else:
                txt = "%s · %s" % (plain(m.get("say") or a["title"], 28), (m.get("yes_label") or "허용") if yes else (m.get("no_label") or "거절"))
            add.append({"kind": "answer", "t": txt, "at": float(a["decided"]), "ref": "ask:%d" % a["id"]})
        try:
            import drafts
            for j in jobs:
                rec = drafts.record(store, j["id"]) or {}
                if rec.get("picked") and rec.get("picked_at"):
                    k = str(rec["picked"])
                    add.append({"kind": "answer", "t": "시안 고르기 · %s" % (k + "안" if k.isdigit() or len(k) == 1 else k),
                                "at": float(rec["picked_at"]), "ref": "job:%d" % j["id"]})
        except Exception as _oops_e:
            oops.note(_oops_e)
        ids = [j["id"] for j in jobs]
        for r in store.q("SELECT * FROM mine WHERE status='done' AND kind='check' AND done_at IS NOT NULL AND job_id IN (%s)" % ",".join("?" * len(ids)), tuple(ids)):
            add.append({"kind": "answer", "t": "%s · 좋아요" % plain(r["title"], 24), "at": float(r["done_at"]), "ref": "mine:m%d" % r["id"]})
    add.sort(key=lambda x: x["at"])
    out, k = [], 0
    first_at = float(t.get("created") or 0) or min([float(i.get("at") or 0) for i in items if i.get("at")] or [0])
    out.append({"kind": "opened", "at": first_at})
    for it in items:
        try:
            ia = float(it.get("at")) if it.get("at") is not None else None
        except (TypeError, ValueError):
            ia = None
        while ia is not None and k < len(add) and add[k]["at"] <= ia:
            out.append(add[k])
            k += 1
        out.append(it)
        to = it.get("relocated") or it.get("elsewhere")
        if isinstance(to, dict) and to.get("thread") and int(to["thread"]) != int(tid):
            tt = dispatch.thread(store, int(to["thread"])) or {}
            out.append({"kind": "moved", "to": {"id": int(to["thread"]), "title": plain(tt.get("title") or to.get("title"), 40)},
                        "at": ia})
    out.extend(add[k:])
    return out


def add_news(store, tid, p=None):
    """줄이 내 차례·새 결과가 된 순간을 대화 기록 소식 줄로 남긴다."""
    try:
        import dispatch
        t = dispatch.thread(store, int(tid))
        if not t:
            return None
        p = p or phase(store, t)
        if p["phase"] == "me":
            text = p["need"].get("sub") or p["need"]["text"]
        elif p["phase"] == "new":
            text = p.get("result") or "끝났어요"
        else:
            return None
        text = plain(text, 80)
        with _lock:
            lst = store.get(NEWS_KEY, None) or []
            lst = [x for x in lst if isinstance(x, dict)]
            for x in reversed(lst[-10:]):
                if x.get("thread") == int(tid):
                    if x.get("text") == text and x.get("phase") == p["phase"]:
                        return None      # 같은 순간을 두 번 남기지 않는다
                    break
            lst.append({"thread": int(tid), "text": text, "at": _now(), "phase": p["phase"]})
            store.set(NEWS_KEY, lst[-NEWS_MAX:])
        return text
    except Exception as e:
        sys.stderr.write("[hub] flow news: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return None


def talk_news(store, talk):
    """state.talk 에 소식 줄(kind news)을 시간 자리에 끼우고, 줄 딱지(line)에 걸음 진행(step_i·step_n·step_t)을 더한다."""
    import datetime
    try:
        import readable
    except Exception:
        readable = None
    cache, pos = {}, {}

    def line(tid):
        if readable is None:
            return None
        ln = readable.line_for(store, tid, cache)
        if ln and tid not in pos:
            try:
                import dispatch
                t = dispatch.thread(store, int(tid))
                pos[tid] = step_pos(phase(store, t)["steps"]) if t else {}
            except Exception:
                pos[tid] = {}
        if ln:
            ln.update(pos.get(tid) or {})
        return ln
    for d in talk:
        ln = d.get("line")
        if isinstance(ln, dict) and ln.get("id"):
            got = line(ln["id"])
            if got:
                d["line"] = dict(ln, **{k: got[k] for k in ("step_i", "step_n", "step_t") if k in got})
    lst = [x for x in (store.get(NEWS_KEY, None) or []) if isinstance(x, dict)]
    if not lst:
        return talk

    def key(d):
        return "%s %s" % (d.get("day") or "", d.get("at") or "")
    start = key(talk[0]) if talk else ""
    adds = []
    for x in lst:
        ts = float(x.get("at") or 0)
        dt = datetime.datetime.fromtimestamp(ts)
        it = {"id": -(int(ts) * 1000 + int(x["thread"]) % 1000), "role": "plop", "kind": "news", "text": x.get("text") or "",
              "at": dt.strftime("%H:%M"), "day": dt.strftime("%Y-%m-%d"), "done": True}
        if key(it) < start:
            continue
        ln = line(x["thread"])
        if not ln:
            continue
        it["line"] = dict(ln)
        it["thread"] = {"id": ln["id"], "title": ln.get("title") or "", "project": ln.get("project")}
        adds.append(it)
    if not adds:
        return talk
    out, k = [], 0
    for d in talk:
        while k < len(adds) and key(adds[k]) < key(d):
            out.append(adds[k])
            k += 1
        out.append(d)
    out.extend(adds[k:])
    return out


# ------------------------------------------------------------ 빈 줄 숨기기 (12-03 21:20 사용자 "너가 직접 해서 내용이 없는 것들 다 빼 버려")
HIDE_KEY = "flow_hidden"      # kv: [{"thread", "at", "title"}] 되돌리기용
HIDE_EVERY = 600


def empty_threads(store):
    """보이는 줄 가운데 일이 모두 아무것도 남기지 않고 거둬졌고(다른 곳에서 맡아 처리하거나 합쳐짐), 그 뒤로 내가 한 말도 없는 줄."""
    out = []
    for t in store.q("SELECT * FROM threads WHERE state!='hidden'"):
        t = dict(t)
        js = [dict(r) for r in store.q("SELECT j.* FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job'", (t["id"],))]
        if not js or any(not (j["status"] == "canceled" and not (j.get("summary") or j.get("path"))) for j in js):
            continue
        last = max(float(j.get("created") or 0) for j in js)
        later = store.q("SELECT 1 FROM thread_items i JOIN talk k ON k.id=i.ref WHERE i.thread=? AND i.kind='talk' AND k.role='me' AND k.at>? LIMIT 1",
                        (t["id"], last + 5))
        if later:
            continue
        out.append(t)
    return out


def hide_empty(store):
    ensure(store)
    got = empty_threads(store)
    if not got:
        return []
    with _lock:
        lst = [x for x in (store.get(HIDE_KEY, None) or []) if isinstance(x, dict)]
        for t in got:
            store.x("UPDATE threads SET state='hidden' WHERE id=?", (t["id"],))
            lst.append({"thread": t["id"], "at": _now(), "title": t.get("title") or "", "was": t.get("state") or "open"})
        store.set(HIDE_KEY, lst[-200:])
    bump()
    store.changed()
    return [t["id"] for t in got]


def unhide_empty(store, ids=None):
    """되돌리기: 숨긴 빈 줄을 다시 보이게(ids 없으면 모두)."""
    lst = [x for x in (store.get(HIDE_KEY, None) or []) if isinstance(x, dict)]
    back = []
    cols = [r[1] for r in store.q("PRAGMA table_info(threads)")]
    keep = " AND deleted_at IS NULL" if "deleted_at" in cols else ""   # 지우기(trash.py)로 지운 줄은 되살리지 않는다
    for x in lst:
        if ids is None or x["thread"] in ids:
            store.x("UPDATE threads SET state=? WHERE id=? AND state='hidden'" + keep, (x.get("was") or "open", x["thread"]))
            back.append(x["thread"])
    store.set(HIDE_KEY, [x for x in lst if x["thread"] not in back])
    bump()
    store.changed()
    return back


# ------------------------------------------------------------ 붙이기
def install(srv):
    """srv: server 모듈. 다른 install 뒤(마지막)에 부른다."""
    store, H = srv.STORE, srv.H
    _SRV.update(H=H, srv=srv)
    ensure(store)
    import dispatch
    import config
    work_dir = config.work_dir()
    store.listeners.append(bump)

    def gate_ask(jid=None):
        rw = srv.WORKER._gate_rewrite
        last = jid or store.q("SELECT MAX(id) m FROM jobs")[0]["m"]
        c = dict(config.get().get("report_gate") or {}, timeout=120, model=(config.get().get("flow") or {}).get("model") or "sonnet")
        return lambda p: rw(last, c)(p)

    def sofar_later(jid):
        try:
            tid = _thread_of_job(store, jid)
            if tid and sofar_rewrite(store, tid, gate_ask(jid)):
                store.changed()
        except Exception as e:
            srv.sys.stderr.write("[hub] flow sofar: %s %s\n" % (type(e).__name__, str(e)[:120]))

    try:
        boot(store, work_dir)
    except Exception as e:
        srv.sys.stderr.write("[hub] flow boot: %s %s\n" % (type(e).__name__, str(e)[:160]))

    def hide_loop():   # 내용 없이 거둬진 줄은 목록에서 뺀다(숨김, flow.unhide_empty 로 되돌림)
        while True:
            try:
                got = hide_empty(store)
                if got:
                    srv.sys.stderr.write("[hub] flow: 내용 없는 줄 %s 숨김\n" % got)
            except Exception as e:
                srv.sys.stderr.write("[hub] flow hide: %s %s\n" % (type(e).__name__, str(e)[:120]))
            time.sleep(HIDE_EVERY)
    if not (config.get().get("flow") or {}).get("hide_off"):
        threading.Thread(target=hide_loop, daemon=True, name="flow-hide").start()

    # 끝낸 일 '확인'(옛 앱)을 열면 그 줄도 열어 본 것으로  COMPAT('확인' 화면 없는 앱만 남으면 지움)
    raw_seen = store.done_seen
    store._flow_raw_done_seen = raw_seen

    def done_seen(job_id):
        out = raw_seen(job_id)
        try:
            tid = dispatch.mapped(store, "job", int(job_id))
            if tid:
                r = store.q("SELECT j.id FROM thread_items i JOIN jobs j ON j.id=i.ref WHERE i.thread=? AND i.kind='job' ORDER BY j.id DESC LIMIT 1", (tid,))
                if r and r[0]["id"] == int(job_id):
                    store.x("UPDATE threads SET seen_at=? WHERE id=?", (_now(), tid))
        except Exception as _oops_e:
            oops.note(_oops_e)
        return out
    store.done_seen = done_seen

    # 끝날 때: 앱 고칠 거리·확인할 것
    def finish_pre(jid, summary, path, result_text=None):
        try:
            appfix_check(store, jid, work_dir)
        except Exception as _oops_e:
            oops.note(_oops_e)

    def finish_post(_out, jid, summary, path, result_text=None):
        try:
            j = store.job(jid) or {}
            if not j.get("parent") and j.get("kind") not in ("review", "quick"):
                add_checks(store, jid, result_text)
                if not (config.get().get("flow") or {}).get("sofar_off"):
                    threading.Thread(target=sofar_later, args=(jid,), daemon=True, name="flow-sofar").start()
        except Exception as e:
            srv.sys.stderr.write("[hub] flow checks: %s\n" % type(e).__name__)
    hooks.pre(store, "finish_job", finish_pre, by="flow")
    hooks.post(store, "finish_job", finish_post, by="flow")

    wrap_notify(store)
    patch_apns(store)

    # state: inbox 와 mine[].kind
    def full_state(out):
        try:
            kinds = {"m%d" % r["id"]: mine_kind(r) for r in store.q("SELECT id, title, job_id, kind FROM mine WHERE status!='dropped' ORDER BY id DESC LIMIT 300")}
            for m in out.get("mine") or []:
                m["kind"] = kinds.get(m.get("id"), "mine")
            ib = inbox(store, full=False)
            out["inbox"] = {"count": ib["count"], "new": len(ib["new"])}
        except Exception as e:
            srv.sys.stderr.write("[hub] flow state: %s %s\n" % (type(e).__name__, str(e)[:120]))
        try:   # 3판: 대화 기록 소식 줄·줄 딱지 걸음 진행
            if isinstance(out.get("talk"), list):
                out["talk"] = talk_news(store, out["talk"])
        except Exception as e:
            srv.sys.stderr.write("[hub] flow talk: %s %s\n" % (type(e).__name__, str(e)[:120]))
    hooks.post(srv, "full_state", full_state, by="flow")

    # 이름 바꾸기는 사람이 지은 제목
    def r_rename(h, qs, tid):
        title = " ".join(str((h.body() or {}).get("title") or "").split())[:40]
        if not title or not dispatch.thread(store, int(tid)):
            raise srv.Bad(400, "이름이 비어 있어요.")
        set_title(store, int(tid), title, by="user")
        store.changed()
        return {"ok": True, "id": int(tid), "title": title, "title_by": "user"}

    def r_seen(h, qs, tid):
        if not dispatch.thread(store, int(tid)):
            raise srv.Bad(404, "그런 줄이 없어요.")
        return seen(store, int(tid))

    def r_inbox(h, qs, *g):
        return inbox(store, full=True)

    def r_appfix(h, qs, *g):
        return {"items": appfix_list(store)}

    def r_appfix_set(h, qs, jid):
        d = h.body() or {}
        if d.get("state") != "in":
            raise srv.Bad(400, "state 는 \"in\" 이어야 해요.")
        try:
            return dict(appfix_in(store, int(jid), d.get("build")), ok=True, job=int(jid))
        except KeyError:
            raise srv.Bad(404, "앱에 넣기를 기다리는 고침이 아니에요.")

    def wrap_one(raw):
        def r_one(h, qs, tid):
            out = raw(h, qs, tid)
            try:   # 3판: 줄 화면 경과 줄·답한 물음·옮긴 말·맨 앞 맡긴 때
                if isinstance(out, dict) and isinstance(out.get("items"), list):
                    out["items"] = flow_items(store, int(tid), out["items"])
            except Exception as e:
                srv.sys.stderr.write("[hub] flow items: %s %s\n" % (type(e).__name__, str(e)[:120]))
            return out
        return r_one

    for i, r in enumerate(srv.ROUTES):
        if r[0] == r"/threads/(\d+)/rename" and r[1] == "POST":
            srv.ROUTES[i] = (r[0], r[1], r_rename) + tuple(r[3:])
        elif r[0] == r"/threads/(\d+)" and r[1] == "GET":
            srv.ROUTES[i] = (r[0], r[1], wrap_one(r[2])) + tuple(r[3:])
    srv.ROUTES += [(r"/threads/(\d+)/seen", "POST", r_seen), (r"/inbox", "GET", r_inbox),
                   (r"/appfix", "GET", r_appfix), (r"/appfix/(\d+)", "POST", r_appfix_set)]

    # 한 번 손보기(제목): 가벼운 AI 한 번, 뒤에서
    def later():
        time.sleep(40)
        try:
            rw = srv.WORKER._gate_rewrite
            last = store.q("SELECT MAX(id) m FROM jobs")[0]["m"]
            c = dict(config.get().get("report_gate") or {}, timeout=120, model=(config.get().get("flow") or {}).get("model") or "sonnet")
            got = retitle_once(store, lambda p: rw(last, c)(p))
            if got:
                srv.sys.stderr.write("[hub] flow: 줄 제목 %d개를 목표로 다시 지음\n" % len(got))
            got = sort_once(store, lambda p: rw(last, c)(p))
            if got:
                srv.sys.stderr.write("[hub] flow: 남은 할 일 %d개를 갈래로 나눔\n" % len(got))
                bump()
            if not store.get("flow_sofar_boot"):   # 3판 처음 켤 때 한 번: 내 차례·하는 중인 줄의 '지금까지'
                n = 0
                for t in _thread_rows(store)[:60]:
                    if n >= 8:
                        break
                    js = _jobs(store, t["id"])
                    if len(_done_jobs(js)) < 2 or phase(store, t)["phase"] not in ("me", "run"):
                        continue
                    if sofar_rewrite(store, t["id"], lambda p: rw(last, c)(p)):
                        n += 1
                store.set("flow_sofar_boot", {"at": _now(), "n": n})
                if n:
                    srv.sys.stderr.write("[hub] flow: 줄 %d개의 지금까지 요약을 지음\n" % n)
                    store.changed()
        except Exception as e:
            srv.sys.stderr.write("[hub] flow retitle: %s %s\n" % (type(e).__name__, str(e)[:120]))
    if not (config.get().get("flow") or {}).get("retitle_off"):
        threading.Thread(target=later, daemon=True, name="flow-retitle").start()
    return True
