# -*- coding: utf-8 -*-
"""말 나누기 이어 붙이기 (v1.14, v1.15 정확도: 내 할 일의 때 mine.due, 이번 주 맞힌 비율 state.route.week·GET /route/week, 받은 말 기록 kv route_log): 받은 말이 대화·일·내 할 일 가운데 어디로 갔는지 화면에 알리고, 잘못 갔으면 옮기고, 옮긴 것을 기억한다.

사용자 2026-11-29: "대화로 할지 일로 할지 나누고 넘기는 과정이 부자연스럽고 연결이 안 돼".
지금까지는 애매한 말이 대화로 먼저 열렸다가 답하던 AI 가 `[일로 넘김]` 을 내면 닫히고 일 목록으로 옮겨졌다.
이 조각은 나누는 규칙과 AI 는 그대로 두고, 그 둘레를 잇는다.

- 갈 곳 알리기: POST /capture 의 답에 route {to, by, why?, reply_id?} 를 붙인다.
    to = talk | task | mine | schedule | mixed | pending | other
    pending: 규칙으로는 애매해서 대화 AI 가 정하는 중. 정해지면 event: route {reply_id, to, jobs?} 가 온다.
    화면은 pending 이면 대화를 열지 말고 물방울만 생각하게 두었다가 route 를 받고 움직인다.
- 미리 보기: POST /guess {text} → {to, why, ai?}. 쓰는 동안 "↩ 일로 맡겨요"를 띄울 때 (규칙만 써서 바로 답한다).
- 옮기기: POST /reroute {job|talk|mine: 번호, to: talk|task|mine|drop} → 올린 일을 거두고 다른 쪽으로 옮긴다.
- 기억: 옮긴 말은 data 의 kv route_fixes 에 남아, 같은(비슷한) 말이 다시 오면 처음부터 그쪽으로 보내고, 대화 AI 에게도 보기로 준다.
- 대화 기록에 남기기: 일·내 할 일로 간 말도 대화 기록에 한 줄(extra.trace)로 남고, 그 일이 끝나면 같은 줄에 끝남과 결과가 붙는다.
  설정 talk_trace: false 면 남기지 않는다.

worker 가 부르는 자리 두 곳: worker.route_hook(reply, to, parts) 와 worker.route_context(q) (없으면 그냥 지나간다).
"""
from __future__ import annotations
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json, re, sys, threading, time

import config, rules

try:
    import when
except Exception:      # 예약 조각이 없는 판
    when = None

FIX_KEY = "route_fixes"     # [{"text", "to", "at", "was"?}] 사람이 옮긴 말 (was: 처음에 간 곳)
LOG_KEY = "route_log"       # [{"at", "to", "by", "n", "ids", "final"?, "fixed"?}] 받은 말마다 처음 간 곳 (v1.15, 이번 주 맞힌 비율)
LOG_DAYS = 15
LOG_MAX = 3000
TRACE_KEY = "route_traces"  # {"<일 번호>": <대화 줄 번호>} 끝나기를 기다리는 일
MAX_FIX = 60
TOS = ("talk", "task", "mine", "drop")


# ---------------------------------------------------------------- 비슷한 말 찾기

def _voice_short(s, n=30):
    """voice-1203: 목록 한 줄 제목을 낱말 경계에서 자르고 '…'."""
    try:
        from voice import short
        return short(s, n)
    except Exception:
        return str(s or "")[:n]

def _words(t):
    t = re.sub(r"[^\w가-힣 ]", " ", str(t or "")).lower()
    return {w for w in t.split() if len(w) >= 2}


def similar(a, b):
    """두 말이 같은 부탁으로 보이면 True (낱말 겹침 0.6 이상, 또는 다듬은 제목이 같음)."""
    if rules.tidy(a) == rules.tidy(b):
        return True
    wa, wb = _words(a), _words(b)
    if len(wa) < 2 or len(wb) < 2:
        return False
    return len(wa & wb) / float(len(wa | wb)) >= 0.6


def fixes(store):
    v = store.get(FIX_KEY) or []
    return v if isinstance(v, list) else []


def fixed_to(store, text):
    """예전에 사람이 옮긴 말과 비슷하면 그때 옮긴 곳 (가장 최근 것)."""
    for f in reversed(fixes(store)):
        if isinstance(f, dict) and f.get("to") in ("talk", "task", "mine") and similar(text, f.get("text") or ""):
            return f["to"]
    return None


def remember(store, text, to, was=None):
    text = str(text or "").strip()[:300]
    if not text:
        return
    L = [f for f in fixes(store) if isinstance(f, dict) and not similar(text, f.get("text") or "")]
    f = {"text": text, "to": to, "at": int(time.time())}
    if was:
        f["was"] = was
    L.append(f)
    store.set(FIX_KEY, L[-MAX_FIX:])


# ---------------------------------------------------------------- 이번 주 맞힌 비율 (v1.15)
_log_lock = threading.RLock()


def log_route(store, to, by, n=0, ids=None):
    """받은 말 하나가 처음 간 곳을 적는다. 사람이 바꾸기로 고치면 fixed 가 붙는다."""
    now = int(time.time())
    with _log_lock:
        L = [e for e in (store.get(LOG_KEY) or []) if isinstance(e, dict) and e.get("at", 0) > now - LOG_DAYS * 86400]
        L.append({"at": now, "to": to, "by": by, "n": int(n or 0), "ids": [str(i) for i in (ids or []) if i is not None][:12]})
        store.set(LOG_KEY, L[-LOG_MAX:])


def _log_mark(store, key, **kv):
    """ids 에 key 가 든 가장 최근 기록에 값을 단다 (final: AI 가 정한 곳, fixed: 사람이 옮긴 곳)."""
    key = str(key)
    with _log_lock:
        L = store.get(LOG_KEY) or []
        for e in reversed(L):
            if isinstance(e, dict) and key in (e.get("ids") or []):
                e.update(kv)
                store.set(LOG_KEY, L)
                return e
    return None


def week(store, days=7):
    """최근 7일 받은 말 가운데 사람이 고치지 않은 비율.
    {"n", "fixed", "rate", "by_ai", "merged", "line"}. rate 는 % (말이 없으면 None).
    - fixed: 바꾸기 단추로 옮긴 말 · by_ai: 규칙으로 애매해 AI 가 정한 말 · merged: 나눈 일 가운데 AI 가 다시 합친 말"""
    since = time.time() - days * 86400
    L = [e for e in (store.get(LOG_KEY) or []) if isinstance(e, dict) and e.get("at", 0) > since]
    n = len(L)
    fixed = sum(1 for e in L if e.get("fixed"))
    by_ai = sum(1 for e in L if e.get("to") == "pending")
    merged = 0
    try:
        rows = store.q("SELECT entry_id, notes FROM jobs WHERE status='canceled' AND parent IS NULL AND created>?", (since,))
        merged = len({r["entry_id"] for r in rows if "합쳐" in (r["notes"] or "")})
    except Exception as _oops_e:
        oops.note(_oops_e)
    rate = round(100.0 * (n - fixed) / n) if n else None
    if not n:
        line = "이번 주에 받은 말이 아직 없어요"
    elif fixed:
        line = "이번 주 맞힌 비율 %d%% · 받은 말 %d개 중 %d개를 바꿨어요" % (rate, n, fixed)
    else:
        line = "이번 주 맞힌 비율 100%% · 받은 말 %d개, 바꾼 것 없음" % n
    return {"n": n, "fixed": fixed, "rate": rate, "by_ai": by_ai, "merged": merged, "days": days, "line": line}


# ---------------------------------------------------------------- 내 할 일의 때 (v1.15)
def put_due(store, mid, raw):
    """내 할 일 글에서 때를 읽어 mine.due 에 적고, 제목에서 때를 뗀다. 붙인 {"day","time"} 또는 None."""
    try:
        d = rules.due(raw)
    except Exception:
        d = None
    if not d:
        return None
    due = {"day": d["day"], "time": d["time"]}
    title = rules.clean_title(rules.mine_title(d["rest"])) if d.get("rest") and len(d["rest"]) >= 2 else None
    try:
        num = int(str(mid).lstrip("m"))
        if title:
            store.x("UPDATE mine SET due=?, title=? WHERE id=?", (json.dumps(due), title[:80], num))
        else:
            store.x("UPDATE mine SET due=? WHERE id=?", (json.dumps(due), num))
    except Exception as e:
        sys.stderr.write("[hub] talkroute due: %s\n" % type(e).__name__)
        return None
    return dict(due, title=title) if title else due


def context(store, q):
    """대화 AI 에게 줄 보기: 사용자가 예전에 옮긴 말들 (최근 8개)."""
    L = [f for f in fixes(store) if isinstance(f, dict) and f.get("to") in ("talk", "task")][-8:]
    if not L:
        return ""
    lines = ["- \"%s\" → %s" % (str(f["text"])[:80], "바로 답하기" if f["to"] == "talk" else "일로 넘김") for f in L]
    return ("\n\n[사용자가 예전에 직접 고친 나누기 - 비슷한 말은 이쪽을 따른다]\n" + "\n".join(lines))


# ---------------------------------------------------------------- 쓰는 동안 미리 보기
def guess(store, text):
    """규칙만으로 본 갈 곳. 모델을 부르지 않는다."""
    t = str(text or "").strip()
    if len(t) < 2:
        return {"to": "unsure", "why": ""}
    hit = fixed_to(store, t)
    if hit:
        return {"to": hit, "why": "예전에 이렇게 옮겼어요", "by": "you"}
    if when is not None:
        try:
            w = when.find(t, _now())
        except Exception:
            w = None
        if w and w.get("rest") is not None:
            return {"to": "schedule", "why": w.get("say") or "", "by": "rule"}
    pieces = rules.split(t)[:8]
    if len(pieces) == 1 and rules.is_mine(t):
        return {"to": "mine", "why": "직접 하실 일로 보여요", "by": "rule"}
    if rules.find(t):
        return {"to": "talk", "why": "찾아서 바로 알려요", "by": "rule"}
    if rules.quick(t):
        return {"to": "talk", "why": "금방 끝나는 부탁이에요", "by": "rule"}
    kinds = [rules.kind(p) for p in pieces]
    if "task" in kinds:
        return {"to": "task", "why": "", "by": "rule", "n": sum(1 for k in kinds if k == "task")}
    if "ask" in kinds:
        return {"to": "talk", "why": "", "by": "rule"}
    return {"to": "unsure", "why": "보내면 알아서 나눠요", "by": "rule"}


def _now():
    from datetime import datetime
    return datetime.now()


# ---------------------------------------------------------------- 붙이기
def install(store, worker, routes, bad):
    lock = threading.RLock()

    def on():
        return config.get().get("talk_route", True) is not False

    def trace_on():
        return config.get().get("talk_trace", True) is not False

    def _trace(jobs=None, mine=None, text=""):
        """대화 기록에 "일로 맡김 · 제목" 한 줄. 끝나기를 기다리는 일은 적어 둔다."""
        if not trace_on():
            return None
        ex = {"trace": {"to": "task" if jobs else "mine"}}
        if jobs:
            ex["trace"]["jobs"] = [{"id": p["id"], "title": p.get("title") or ""} for p in jobs]
            say = "일로 맡겼어요 · " + ", ".join((p.get("title") or "")[:30] for p in jobs[:3]) + (" 외 %d개" % (len(jobs) - 3) if len(jobs) > 3 else "")
        else:
            ex["trace"]["mine"] = [{"id": p["id"], "title": p.get("title") or ""} for p in mine]
            say = "내 할 일에 적었어요 · " + ", ".join((p.get("title") or "")[:30] for p in mine[:3])
        tid = store.add_talk("hub", say, extra=ex)
        if jobs:
            with lock:
                m = dict(store.get(TRACE_KEY) or {})
                for p in jobs:
                    m[str(p["id"])] = tid
                store.set(TRACE_KEY, dict(list(m.items())[-200:]))
        return tid

    def _settle(*_):
        """기다리던 일이 끝났으면 대화 기록의 그 줄에 끝남과 결과를 붙인다 (store.changed 때마다, 가볍게)."""
        with lock:
            m = dict(store.get(TRACE_KEY) or {})
            if not m:
                return
            ids = [int(k) for k in m if str(k).isdigit()]
            rows = store.q("SELECT id, status, title, path FROM jobs WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids)) if ids else []
            ended = {r["id"]: r for r in rows if r["status"] in ("done", "canceled", "failed")}
            gone = [k for k in m if not str(k).isdigit() or int(k) not in {r["id"] for r in rows}]
            if not ended and not gone:
                return
            touched = {}
            for jid, r in ended.items():
                touched.setdefault(m[str(jid)], []).append(r)
            for k in list(ended.keys()):
                m.pop(str(k), None)
            for k in gone:
                m.pop(k, None)
            store.set(TRACE_KEY, m)
        for tid, rs in touched.items():
            got = store.q("SELECT text, extra FROM talk WHERE id=?", (tid,))
            if not got:
                continue
            import json
            try:
                ex = json.loads(got[0]["extra"] or "{}")
            except ValueError:
                ex = {}
            key = "trace" if ex.get("trace") else "moved"   # 바로 일로 간 줄(trace)과 대화 AI 가 넘긴 줄(moved) 둘 다
            tr = ex.get(key) or {}
            tr["jobs"] = [j if isinstance(j, dict) else {"id": j} for j in tr.get("jobs") or []]
            for j in tr.get("jobs") or []:
                r = next((x for x in rs if x["id"] == j.get("id")), None)
                if r:
                    j["status"] = r["status"]
                    j["title"] = j.get("title") or r["title"]
                    if r["status"] == "done":
                        j["done"] = True
            ex[key] = tr
            left = [j for j in tr.get("jobs") or [] if not j.get("status")]
            done = [j for j in tr.get("jobs") or [] if j.get("done")]
            text = got[0]["text"]
            if not left and done:
                text = "끝났어요 · " + ", ".join(_voice_short(j.get("title")) for j in done[:3])
            store.set_talk(tid, text, done=True, quiet=True, extra=ex)

    store.listeners.append(_settle)

    # ---- 갈 곳은 말 하나에 꼭 한 번만 알린다
    # 화면은 pending 이면 물방울만 생각하게 두고 route 를 기다린다. 그래서 어떤 길로 끝나든(답, 넘김, 실패, 연결 안내) 꼭 한 번 와야 하고,
    # 두 번 오면(대화로 펼친 뒤 일로) 움직임이 꼬인다. 대화 줄에 글이 처음 들어가기 직전에 아직 안 알렸으면 talk 로 알린다.
    pending, routed, moved = set(), set(), set()
    raw_set_talk = store.set_talk

    def set_talk(tid, text, done=False, failed=False, quiet=False, extra=None):
        mv = (extra or {}).get("moved") if isinstance(extra, dict) else None
        if tid in moved:
            return   # 사람이 이미 다른 쪽으로 옮긴 말: 뒤늦게 오는 답이나 넘김은 버린다 (옮긴 쪽은 raw_set_talk 로 적는다)
        if tid in pending and tid not in routed and (text or done):
            if mv:
                _emit(tid, mv.get("to") or "task", mv.get("jobs"))
            else:
                _emit(tid, "talk")
        return raw_set_talk(tid, text, done=done, failed=failed, quiet=quiet, extra=extra)

    def _emit(reply, to, jobs=None):
        with lock:
            if reply in routed:
                return None
            routed.add(reply)
            pending.discard(reply)
            if len(routed) > 500:
                routed.clear()
        ev = {"reply_id": reply, "to": to}
        if jobs:
            ev["jobs"] = list(jobs)
        store.emit("route", ev)
        try:
            _log_mark(store, "t%s" % reply, final=to)
        except Exception as _oops_e:
            oops.note(_oops_e)
        return ev

    store.set_talk = set_talk

    # ---- 받은 말 감싸기
    inner = worker.capture

    def capture(text, src, mode="auto", want=None, att="", **kw):
        if not on():
            return inner(text, src, mode, want, att=att, **kw)
        by, why = "rule", None
        if mode == "auto" and not kw.get("many"):
            hit = fixed_to(store, text)
            if hit in ("talk", "task"):   # 예전에 사람이 옮긴 말과 비슷하면 처음부터 그쪽으로
                mode, by, why = ("ask" if hit == "talk" else "task"), "you", "예전에 이렇게 옮겼어요"
        out = inner(text, src, mode, want, att=att, **kw)
        if not isinstance(out, dict):
            return out
        parts = [p for p in out.get("parts") or [] if isinstance(p, dict)]
        jobs = [p for p in parts if not p.get("mine") and p.get("id") is not None and not str(p.get("id")).startswith("m")]
        mines = [p for p in parts if p.get("mine")]
        tk = out.get("talk") or {}
        if out.get("schedule"):
            to = "schedule"
        elif tk.get("reply_id") is not None and (jobs or mines):
            to = "mixed"
        elif tk.get("reply_id") is not None:
            pend = mode == "auto" and by != "you" and not out.get("find") and not out.get("quick") and not out.get("memo") and not out.get("me") and not out.get("drop") and _unsure(text)
            to = "pending" if pend else "talk"
            if pend:
                with lock:
                    if tk["reply_id"] not in routed:
                        pending.add(tk["reply_id"])
        elif jobs and mines:
            to = "mixed"
        elif jobs:
            to = "task"
        elif mines:
            to = "mine"
        else:
            to = "other"
        for p in mines:   # v1.15: "3시에 책 반납" → 내 할 일에 때(due)를 붙이고 제목에서 뗀다
            got = put_due(store, p.get("id"), p.get("raw") or p.get("title") or "")
            if got:
                p["due"] = {"day": got["day"], "time": got["time"]}
                if got.get("title"):
                    p["title"] = got["title"]
        r = {"to": to, "by": by}
        if to == "mine" and any(rules.todo(p.get("raw") or "")[0] == "ask" for p in mines):
            r["ask"], why = True, "plop 에게 맡길까요?"   # 플롭-206: "할 일"이 든 애매한 말은 올려 두고 화면이 묻는다
        if why:
            r["why"] = why
        if tk.get("reply_id") is not None:
            r["reply_id"] = tk["reply_id"]
        out["route"] = r
        if mode == "auto" and src != "schedule" and not kw.get("many"):
            try:
                ids = [p["id"] for p in jobs] + [p["id"] for p in mines] + (["t%s" % tk["reply_id"]] if tk.get("reply_id") is not None else [])
                log_route(store, to, by, len(jobs), ids)
            except Exception as e:
                sys.stderr.write("[hub] talkroute log: %s\n" % type(e).__name__)
        if jobs or mines:   # 일·내 할 일로 간 말도 대화 기록에 남긴다 (대화로 간 말은 이미 남는다)
            try:
                if tk.get("reply_id") is None:
                    me_tid = store.add_talk("me", str(text).split("\n\n[붙임")[0].strip()[:4000])
                    if me_tid:
                        r["me_id"] = me_tid
                tid = _trace(jobs=jobs) if jobs else None
                mine_tid = _trace(mine=mines) if mines else None
                if tid or mine_tid:
                    r["trace_id"] = tid or mine_tid
                store.changed()
            except Exception as e:
                sys.stderr.write("[hub] talkroute trace: %s\n" % type(e).__name__)
        return out

    def _unsure(text):
        pieces = rules.split(str(text))[:8]
        return all(rules.kind(p) == "unsure" for p in pieces)

    worker.capture = capture

    # ---- 대화 AI 가 정했을 때 (worker._talk_one 이 부른다)
    def route_hook(reply, to, parts=None):
        jobs = [p["id"] for p in parts or [] if isinstance(p, dict) and p.get("id") is not None]
        if jobs and trace_on():
            with lock:
                m = dict(store.get(TRACE_KEY) or {})
                for j in jobs:
                    m[str(j)] = reply
                store.set(TRACE_KEY, m)
        return _emit(reply, to, jobs)

    worker.route_hook = route_hook
    worker.route_trace = lambda jobs: _trace(jobs=jobs)   # 답은 대화에 두고 떼어 낸 일만 "일로 맡김" 줄로 (플롭-188)
    worker.route_moved = lambda reply: reply in moved
    worker.route_context = lambda q: context(store, q)

    # ---- 주소
    def r_guess(h, qs):
        d = h.body()
        t = d.get("text")
        if not isinstance(t, str):
            raise bad(400, "text 가 비어 있어요.")
        g = guess(store, t[:2000])
        if g["to"] == "task":
            try:
                import route as route_mod, engines
                cand = [e for e in (engines.get(n) for n in engines.confs()) if e]
                named = route_mod.named(t, cand)
                if named:
                    e = engines.get(named)
                    g["ai"] = {"engine": named, "label": getattr(e, "label", named)}
            except Exception as _oops_e:
                oops.note(_oops_e)
        return g

    def _me_before(reply_id):
        r = store.q("SELECT text FROM talk WHERE id<? AND role='me' ORDER BY id DESC LIMIT 1", (reply_id,))
        return r[0]["text"] if r else ""

    def r_reroute(h, qs):
        d = h.body()
        to = d.get("to")
        if to not in TOS:
            raise bad(400, "to 는 talk, task, mine, drop 가운데 하나예요.")
        if d.get("job") is not None:
            return _from_job(d["job"], to)
        if d.get("talk") is not None:
            return _from_talk(d["talk"], to)
        if d.get("mine") is not None:
            return _from_mine(d["mine"], to)
        raise bad(400, "job, talk, mine 가운데 하나에 번호를 적어 주세요.")

    def _num(v):
        try:
            return int(str(v).lstrip("m"))
        except (TypeError, ValueError):
            raise bad(400, "번호가 맞지 않아요.")

    def _from_job(jid, to):
        j = store.job(_num(jid))
        if not j:
            raise bad(404, "그 일을 찾지 못했어요.")
        if to == "task":
            return {"ok": True, "job": j["id"]}
        if j["status"] not in ("planning", "queued", "running", "failed"):
            raise bad(409, "이미 끝난 일은 옮길 수 없어요.")
        raw = (j.get("raw") or j.get("title") or "").strip()
        if not worker.cancel(j["id"]):
            raise bad(409, "지금은 옮길 수 없어요.")
        tid0 = _retrace(j, to)
        _log_mark(store, j["id"], fixed=to)
        store.note(j["id"], {"talk": "대화로 바꿨어요.", "mine": "내 할 일로 옮겼어요.", "drop": "거뒀어요."}[to], quiet=True)
        out = {"ok": True}
        if to == "talk":
            # 기록에 이미 내 말이 있으면(일로 맡김 줄 바로 앞) 다시 적지 않고 그 아래에 답만 단다
            prev = store.q("SELECT id, text FROM talk WHERE id<? AND role='me' ORDER BY id DESC LIMIT 1", (tid0,)) if tid0 else []
            me = prev[0]["id"] if prev and raw and raw[:20] in (prev[0]["text"] or "") else store.add_talk("me", raw)
            reply = store.add_talk("hub", "", done=False)
            worker.talk_q.put((reply, raw, "hub", True, None, None))
            out["talk"] = {"id": me, "reply_id": reply}
            remember(store, raw, "talk", was="task")
        elif to == "mine":
            mid = store.add_mine(rules.mine_title(raw), quiet=True)
            put_due(store, mid, raw)
            out["mine"] = "m%d" % mid
            remember(store, raw, "mine", was="task")
        store.changed()
        return out

    def _retrace(j, to):
        """일로 맡겼던 기록 줄을 '대화로 바꿨어요 · 제목'처럼 고쳐 둔다 (끝나기를 기다리지 않게 목록에서도 뺀다)."""
        import json
        with lock:
            m = dict(store.get(TRACE_KEY) or {})
            tid = m.pop(str(j["id"]), None)
            store.set(TRACE_KEY, m)
        if not tid:
            return None
        got = store.q("SELECT extra FROM talk WHERE id=?", (tid,))
        try:
            ex = json.loads((got[0]["extra"] if got else None) or "{}")
        except ValueError:
            ex = {}
        key = "trace" if ex.get("trace") else "moved"
        c = ex.get(key) or {}
        c["jobs"] = [dict(x, status="moved", to=to) if isinstance(x, dict) and x.get("id") == j["id"] else x
                     for x in (c.get("jobs") or [])]
        ex[key] = c
        say = {"talk": "대화로 바꿨어요", "mine": "내 할 일로 옮겼어요", "drop": "거뒀어요"}.get(to, "옮겼어요")
        raw_set_talk(tid, "%s · %s" % (say, _voice_short(j.get("title"))), done=True, quiet=True, extra=ex)
        return tid

    def _from_talk(tid, to):
        tid = _num(tid)
        r = store.q("SELECT id, role FROM talk WHERE id=?", (tid,))
        if not r:
            raise bad(404, "그 말을 찾지 못했어요.")
        reply = tid if r[0]["role"] == "hub" else (store.q("SELECT id FROM talk WHERE id>? AND role='hub' ORDER BY id LIMIT 1", (tid,)) or [{"id": None}])[0]["id"]
        q = _me_before(reply) if reply else ""
        if r[0]["role"] == "me":
            q = store.q("SELECT text FROM talk WHERE id=?", (tid,))[0]["text"]
        q = (q or "").strip()
        if not q:
            raise bad(409, "옮길 말을 찾지 못했어요.")
        if to == "talk":
            return {"ok": True}
        out = {"ok": True}
        if reply:
            with lock:
                moved.add(reply)
            _log_mark(store, "t%s" % reply, fixed=to)
        if to == "task":
            parts = worker._capture_tasks(q, rules.split(q)[:8], "hub")
            out["parts"] = parts
            if reply:
                raw_set_talk(reply, "일로 바꿨어요.", done=True, extra={"moved": {"to": "task", "jobs": [p["id"] for p in parts]}})
                route_hook(reply, "task", parts)
            worker.wake.set()
        elif to == "mine":
            mid = store.add_mine(rules.mine_title(q), quiet=True)
            put_due(store, mid, q)
            out["mine"] = "m%d" % mid
            if reply:
                raw_set_talk(reply, "내 할 일에 적었어요.", done=True, extra={"moved": {"to": "mine", "mine": ["m%d" % mid]}})
        if to != "drop":
            remember(store, q, to, was="talk")
        store.changed()
        return out

    def _from_mine(mid, to):
        m = store.mine(_num(mid))
        if not m or m["status"] not in ("open", "done"):
            raise bad(404, "그 할 일을 찾지 못했어요.")
        # 화면의 할 일 목록에서 빠진다. 지우기는 틀 스레드의 POST /mine/:id/drop 과 같은 'dropped'
        store.x("UPDATE mine SET status=? WHERE id=?", ("dropped" if to == "drop" else "handed", m["id"]))
        if to != "drop":
            _log_mark(store, "m%d" % m["id"], fixed=to)
        title = m["title"]
        out = {"ok": True}
        if to == "talk":
            me = store.add_talk("me", title)
            reply = store.add_talk("hub", "", done=False)
            worker.talk_q.put((reply, title, "hub", True, None, None))
            out["talk"] = {"id": me, "reply_id": reply}
        elif to == "task":
            out["parts"] = worker._capture_tasks(title, [title], "hub")
            worker.wake.set()
        if to in ("talk", "task"):
            remember(store, title, to, was="mine")
        store.changed()
        return out

    def r_reroute_ev(h, qs):
        out = r_reroute(h, qs)
        try:   # 같은 플롭을 보고 있는 다른 기기(아이폰·맥)도 따라 움직이게
            store.emit("reroute", {k: v for k, v in out.items() if k != "ok"})
        except Exception as _oops_e:
            oops.note(_oops_e)
        return out

    # ---- 이번 주 맞힌 비율: state.route.week 와 GET /route/week (설정 화면 한 줄)
    cache = {"at": 0, "v": None}

    def _week():
        if time.time() - cache["at"] > 30 or cache["v"] is None:
            cache["v"], cache["at"] = week(store), time.time()
        return cache["v"]

    def state(out):
        try:
            if isinstance(out, dict):
                out["route"] = {"week": _week()}
        except Exception as _oops_e:
            oops.note(_oops_e)
    hooks.post(store, "state", state, by="talkroute")

    def r_week(h, qs):
        cache["at"] = 0
        out = []
        for f in fixes(store)[-20:]:
            d = {k: f.get(k) for k in ("text", "to", "was")}
            at = f.get("at")
            if isinstance(at, (int, float)):
                d["ts"], d["at"] = int(at), time.strftime("%m-%d %H:%M", time.localtime(at))
            else:
                d["at"] = at
            out.append(d)
        return dict(_week(), fixes=out)

    # ---- 대화 답은 빠른 AI 로 (1.15): 그냥 묻는 말은 첫 글자가 1~2초 안에 오는 AI 가 먼저 받는다.
    #      설정 talk_fast: "claude:sonnet"(기본) | "엔진:모델" | false(끄기). 사람이 고른 AI·인터넷 찾기·사진·소리·긴 글은 그대로.
    raw_choose = worker._choose

    def choose(role, req=None, size=None, want=None, cat=None, how="user", stick=None, **kw):   # plopfix-336: worker._choose 에 더해진 인자(free)는 그대로 넘긴다
        out = raw_choose(role, req=req, size=size, want=want, cat=cat, how=how, stick=stick, **kw)
        try:
            if stick and str(stick).partition(":")[0] != str(config.get().get("talk_fast", "claude:sonnet")).partition(":")[0]:
                return out   # 다른 AI 와 하던 대화를 잇는 물음은 그 AI 가 (앞 내용을 안다)
            return _fast(role, req, want, cat, out)
        except Exception:
            return out

    def _fast(role, req, want, cat, out):
        order, ch, pick = out
        conf = config.get().get("talk_fast", "claude:sonnet")   # 1.16.7 다시 Sonnet (Opus 는 Claude 한도를 더 씀)
        if role != "talk" or want or not conf or not order:
            return out
        r = req or {}
        if any(r.get(k) for k in ("web", "see", "hear", "long", "heavy")):
            return out
        # 1.16.7 조사·글 다듬기·생각·추천·영상·긴 글 이야기는 빠른 길로 가로채지 않는다: 능력 카드대로(대개 Gemini) 고른다
        skip = config.get().get("talk_fast_skip")
        if r.get("kind") in (skip if isinstance(skip, list) else ("research", "write", "think", "media", "longread")):
            return out
        if cat and cat in (config.get().get("local_only_cats") or []):
            return out
        name, _, model = str(conf).partition(":")
        name, model = name.strip(), model.strip() or None
        if worker.cool.get(name, 0) > time.time():
            return out
        hit = [c for c in order if c[0].name == name]
        if not hit:
            return out   # 대화 역할(roles.talk)에 없는 AI 는 끼워 넣지 않는다 (로컬만 쓰는 설정 등)
        first = (hit[0][0], model or hit[0][1])
        first = worker._fit(*first)
        if order[0][0].name == name:   # 1.16.6 이미 그 AI 가 첫째면 고른 까닭은 두고 모델만 빠른 쪽으로
            if not model or order[0][1] == first[1]:
                return out
            return [first] + list(order[1:]), ch, (dict(pick, model=first[1]) if isinstance(pick, dict) and first[1] else pick)
        rest = [c for c in order if c[0].name != name]
        why = "바로 답하려고 빠른 %s 받았어요." % route_ga(first[0].label)
        fast = {"engine": first[0].name, "label": first[0].label, "why": why, "by": "fast"}
        if first[1]:
            fast["model"] = first[1]
        return [first] + rest, ch, fast

    def route_ga(label):
        try:
            import route as _r
            return _r._ga(label)
        except Exception:
            return label + "가"

    worker._choose = choose

    routes += [(r"/guess", "POST", r_guess), (r"/reroute", "POST", r_reroute_ev), (r"/route/week", "GET", r_week)]
    return worker
