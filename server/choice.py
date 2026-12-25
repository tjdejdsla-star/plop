# -*- coding: utf-8 -*-
"""고르는 카드 (choice-1210, 2026-12-10 사용자 "작업 중간에 결정할 수 있도록").

일 AI 가 일하다가 사용자의 목표가 갈리는 선택이나 되돌릴 수 없는 단계 앞에 서면, 물음 한 줄과 보기 2~4개
(보기마다 고르면 어떻게 되는지 한 줄, 하나는 추천)를 내 차례 카드로 낸다. 일은 멈추지 않는다: 되돌릴 수 있는 것은
추천대로 해 두고, 되돌릴 수 없는 것(hold)은 남겨 둔 채 할 수 있는 데까지 한다. 답이 오면 이어 간다.

새 카드 종류를 만들지 않고 있던 것을 넓혔다.
  - 자리: 확인 카드(asks) 한 줄, kind '고르기', blocking 0(일이 기다리지 않음), 사흘 뒤 내려감(답 없으면 추천대로 둔 채).
  - 화면: 줄의 내 차례 카드(flow need) 그대로. kind "ask", form "choose", acts 마다 sub(고르면 어떻게 되는지)·rec(추천).
    acts 에 sub 가 있으면 세로 목록, 없으면 예전처럼 단추 줄 — 올리기·허락 카드도 같은 그림으로 그릴 수 있다.
  - 답: 예전 POST /ask/<id> 에 {"pick": 번호} 를 더함. 예전 앱이 {"allow": true} 를 보내면 추천을, false 면 '고르지 않기'.
    줄에 말을 쓰면 그 말이 답이 된다(보기 밖의 답).

내는 길 둘
  1) Claude 일: plop MCP(approve.py)의 ask_choice 도구 → POST /internal/choice → {id}. 끝맺기 전에 choice_answer 로 답을 본다.
  2) 어느 AI 든: 결과 끝 줄 "고르기: {JSON}" (끝난 뒤에 내 차례로 뜸).

답이 온 뒤
  - 일이 아직 돌면: 일 AI 가 choice_answer 로 받아 이어 간다. 끝날 때까지 받지 않았으면 끝난 뒤 이어 하기를 붙인다.
  - 일이 끝났으면: 추천과 다른 것을 골랐거나, 남겨 둔 것(hold)이 있거나, 말로 답했으면 그 일에 이어 하기(followup).
    추천대로 골랐고 남겨 둔 것도 없으면 기록 한 줄만(이미 그렇게 해 두었으니).

API
  POST /internal/choice {job_id, q, options:[{label, does}], rec?, why?, hold?}  → {id, status}
  GET  /internal/choice/<id>  → {status: pending|answered|expired|none, pick?, label?, words?, rec}
  POST /ask/<id> {"pick": n} | {"text": "말"} | {"allow": bool}
  GET  /choices[?all=1]  → 최근 고르는 카드
"""
from __future__ import annotations

import oops  # c1-1210
import hooks
import request_scope
import json, re, sys, threading, time

KIND = "고르기"
TTL = 3 * 86400          # 이만큼 답이 없으면 내려간다(추천대로 둔 채)
MAX_OPTS = 4
LABEL_MAX = 40
DOES_MAX = 120
Q_MAX = 80
WHY_MAX = 120
LINE = re.compile(r"^\s*고르기\s*[:：]\s*(\{.*\})\s*$", re.M)
ACTIVE = ("running", "planning", "queued")
_lock = threading.RLock()
_SRV = {}


def _plain(s, n):
    s = re.sub(r"\*\*|`|^#+\s*|^>\s*", "", str(s or "").strip()).strip()   # 마크다운 기호만 (설정 > AI 같은 화살표는 둠)
    s = " ".join(s.split())
    return s[:n].rstrip() if n and len(s) > n else s


def _more(a):
    try:
        m = json.loads(a["more"]) if a and a.get("more") else {}
    except (ValueError, TypeError):
        m = {}
    return m if isinstance(m, dict) else {}


def is_choice(a):
    return bool(a) and (a.get("kind") == KIND) and isinstance(_more(a).get("options"), list)


PUT_OFF = re.compile(r"(나중에|다음에|미루|보류|그만|취소|중단|안\s*(할|하))")


def clean(q, options, rec=0, why=None):
    """AI 가 낸 물음·보기를 다듬는다. 모양이 틀리면 (None, 까닭)."""
    q = _plain(q, Q_MAX)
    if not q:
        return None, "q(물음 한 줄)가 비었어요."
    opts = []
    for o in options if isinstance(options, list) else []:
        if isinstance(o, str):
            o = {"label": o}
        if not isinstance(o, dict):
            continue
        lab = _plain(o.get("label"), LABEL_MAX)
        if not lab or any(x["label"] == lab for x in opts):
            continue
        opts.append({"label": lab, "does": _plain(o.get("does") or o.get("description"), DOES_MAX)})
    if len(opts) < 2:
        return None, "보기(options)는 서로 다른 것으로 2개 이상이어야 해요."
    opts = opts[:MAX_OPTS]
    try:
        rec = int(rec)
    except (TypeError, ValueError):
        rec = 0
    if not 0 <= rec < len(opts):
        rec = 0
    if PUT_OFF.match(opts[rec]["label"]):   # 부탁한 일을 나아가게 하는 보기가 있으면 미루기·그만두기를 추천하지 않는다
        rec = next((i for i, o in enumerate(opts) if not PUT_OFF.match(o["label"])), rec)
    if not q.endswith(("?", "？")):
        q = q.rstrip(".") + "?"
    return {"q": q, "options": opts, "rec": rec, "why": _plain(why, WHY_MAX) or None}, None


def create(store, job_id, q, options, rec=0, why=None, hold=False, via="mcp"):
    """고르는 카드 하나를 낸다. 같은 일에 같은 물음이 떠 있으면 그것을 돌려준다. → (id, None) | (None, 까닭)"""
    c, err = clean(q, options, rec, why)
    if err:
        return None, err
    import lastask
    if job_id and lastask.on(store, job_id):   # super-end-1225 묻지 않고 추천대로. 되돌릴 수 없는 단계(hold)는 마지막 카드로
        lastask.choose(store, job_id, c, hold)
        more = {"say": c["q"], "options": c["options"], "rec": c["rec"], "hold": bool(hold), "via": via, "auto": True}
        now = time.time()
        return store.x("INSERT INTO asks(job_id,kind,title,what,frm,mac,blocking,status,note,created,decided,more) VALUES(?,?,?,?,?,0,0,'expired',?,?,?,?)",
                       (job_id, KIND, c["q"], c["options"][c["rec"]]["label"], (store.job(job_id) or {}).get("title") or "plop",
                        "마지막에 여쭐 것" if hold else "추천대로 정했어요", now, now, json.dumps(more, ensure_ascii=False))), None
    with _lock:
        for r in store.q("SELECT * FROM asks WHERE kind=? AND status='pending' AND job_id IS ?", (KIND, job_id)):
            if _more(dict(r)).get("say") == c["q"]:
                return int(r["id"]), None
        j = store.job(job_id) if job_id else None
        frm = (j or {}).get("title") or "plop"
        more = {"say": c["q"], "options": c["options"], "rec": c["rec"], "hold": bool(hold), "via": via,
                # 예전 화면(허용·거절 두 단추)에서도 뜻이 맞게: 허용 = 추천, 거절 = 고르지 않기
                "yes_label": c["options"][c["rec"]]["label"][:12], "no_label": "고르지 않기"}
        what = "\n".join("%d. %s%s" % (i + 1, o["label"], (" · " + o["does"]) if o["does"] else "") for i, o in enumerate(c["options"]))
        aid = store.add_ask(KIND, c["q"], what, frm, job_id=job_id, blocking=False, timeout=TTL, why=c["why"], more=more)
    if job_id:
        store.note(job_id, "고르기 '%s' 를 내 차례로 냈어요(추천: %s)." % (c["q"], c["options"][c["rec"]]["label"]), quiet=True)
    return int(aid), None


def state_of(store, aid, ack=False):
    a = store.ask(int(aid))
    if not is_choice(a):
        return {"status": "none"}
    m = _more(a)
    out = {"status": a["status"] if a["status"] in ("pending", "answered", "expired") else "expired", "rec": m.get("rec", 0),
           "q": m.get("say"), "options": m.get("options")}
    if m.get("auto"):   # super-end-1225
        rec = m.get("rec", 0)
        out.update(status="held" if m.get("hold") else "answered", say="이 단계는 하지 말고 나머지를 끝까지 한다. 일이 끝난 뒤 사용자에게 여쭌다." if m.get("hold")
                   else "묻지 않고 추천대로 정했다. 이대로 끝까지 한다.")
        if not m.get("hold"):
            out.update(pick=rec, label=m["options"][rec]["label"])
        return out
    if a["status"] == "answered":
        if isinstance(m.get("picked"), int):
            out.update(pick=m["picked"], label=(m["options"][m["picked"]] or {}).get("label"))
        if m.get("words"):
            out["words"] = m["words"]
        if ack and not m.get("acked"):
            _set_more(store, a["id"], acked=time.time())
    return out


def _set_more(store, aid, **kw):
    with _lock:
        a = store.ask(int(aid))
        m = _more(a)
        m.update(kw)
        store.x("UPDATE asks SET more=? WHERE id=?", (json.dumps(m, ensure_ascii=False), int(aid)))
    return m


def answer(store, aid, pick=None, words=None, by="card"):
    """답을 적는다. 이미 답했거나 고르는 카드가 아니면 None."""
    with _lock:
        a = store.ask(int(aid))
        if not is_choice(a) or a["status"] != "pending":
            return None
        if a.get("expires") is not None and time.time() >= a["expires"]:
            _expire(store, aid)
            return None
        m = _more(a)
        opts = m["options"]
        if pick is not None and not (type(pick) is int and 0 <= pick < len(opts)):
            raise ValueError("pick 은 0부터 %d 사이 번호여야 해요." % (len(opts) - 1))
        words = _plain(words, 500) or None
        if pick is None and not words:
            raise ValueError("pick 이나 text 가 필요해요.")
        m.update(picked=pick, words=words, by=by)
        if by == "thread":
            m["carried"] = time.time()   # 줄에 쓴 말은 그 말로 새 일이 이어 간다(옛 일에 또 잇지 않음)
        label = opts[pick]["label"] if pick is not None else words
        store.x("UPDATE asks SET status='answered', note=?, decided=?, more=? WHERE id=? AND status='pending'",
                (label[:200], time.time(), json.dumps(m, ensure_ascii=False), int(aid)))
    if a.get("job_id"):
        store.note(a["job_id"], "고름 '%s': %s" % (m.get("say"), label), quiet=True)
    store.changed()
    store.notify("clear", "", "", {"nids": ["ask-%d" % int(aid)]})
    return dict(a, more=json.dumps(m, ensure_ascii=False), status="answered")


def _expire(store, aid, why="답이 없어 추천대로 두었어요"):
    with _lock:
        a = store.ask(int(aid))
        if not is_choice(a) or a["status"] != "pending":
            return False
        store.x("UPDATE asks SET status='expired', note=?, decided=? WHERE id=? AND status='pending'", (why, time.time(), int(aid)))
    if a.get("job_id"):
        store.note(a["job_id"], "고르기 '%s': %s." % (_more(a).get("say"), why), quiet=True)
    store.changed()
    store.notify("clear", "", "", {"nids": ["ask-%d" % int(aid)]})
    return True


def needs_more(m):
    """답을 받은 뒤 일에 이어 하기가 필요한가: 말로 답함 · 추천과 다른 것 · 남겨 둔 것."""
    return bool(m.get("words")) or bool(m.get("hold")) or (isinstance(m.get("picked"), int) and m["picked"] != m.get("rec", 0))


def asked_before(store, jid):
    """이 일에 이어 하는 말이 그 스레드의 열린 물음에 대한 답이면 그 말 앞에 붙일 글, 아니면 빈 글.
    일이 시작되기 전에 말과 함께 적혀야 한다(나중에 덧붙이면 물음을 모르고 시작한다)."""
    if request_scope.from_ai():
        return ""
    import dispatch
    tid = dispatch.thread_of(store, "job", int(jid))
    jids = [r["ref"] for r in store.q("SELECT ref FROM thread_items WHERE kind='job' AND thread=?", (tid,))] if tid else []
    a = max(pending_for(store, jids), key=lambda x: x["id"], default=None)   # 답을 받는 카드와 같은 것(bind_capture)
    return "(앞서 물었던 '%s' 에 대한 답이에요) " % _more(a).get("say") if a and a["job_id"] == int(jid) else ""


def followup_text(m):
    q, opts, rec = m.get("say"), m.get("options") or [], m.get("rec", 0)
    recl = (opts[rec] if rec < len(opts) else {}).get("label", "")
    if m.get("words"):
        head = "작업 중에 물었던 '%s'에 사용자가 보기 대신 이렇게 답했어요: %s" % (q, m["words"])
    else:
        o = opts[m["picked"]]
        head = "작업 중에 물었던 '%s'에 사용자가 '%s'을(를) 골랐어요%s." % (q, o["label"], (" (" + o["does"] + ")") if o.get("does") else "")
    if m.get("hold"):
        tail = "고른 뒤에 하기로 남겨 둔 부분을 이 답대로 끝내 줘."
    elif m.get("words") or m.get("picked") != rec:
        tail = "그동안 추천안 '%s'(으)로 해 두었으니, 답에 맞게 바꿔서 마무리해 줘. 이미 맞게 된 부분은 그대로 둔다." % recl
    else:
        tail = "이 답대로 마무리해 줘."
    return head + " " + tail


def _followup(store, worker, jid, text):
    """끝난 일에 이어서 시킨다 (server.r_job_act 의 followup·phone._followup 과 같음)."""
    j = store.job(jid)
    if not j or j["status"] != "done":
        return False
    if not store.requeue_followup(j, text.strip()[:20000]):
        return False
    with oops.quiet():
        import dispatch
        dispatch.touch_job_thread(store, j["id"])
    if worker is not None:
        worker.wake.set()
    return True


def carry_on(store, worker, aid):
    """답이 온 카드를 일에 잇는다. 이은 일 번호 또는 None."""
    a = store.ask(int(aid))
    if not is_choice(a) or a["status"] != "answered" or not a.get("job_id"):
        return None
    m = _more(a)
    if m.get("carried") or m.get("acked"):
        return None
    j = store.job(a["job_id"]) or {}
    if j.get("status") in ACTIVE:
        return None   # 아직 도는 중: 일 AI 가 choice_answer 로 받는다(받지 않고 끝나면 끝날 때 잇는다)
    if not needs_more(m) and (store.get("fixrelease:%d" % a["job_id"]) or {}).get("phase") != "pick":
        _set_more(store, aid, carried=time.time())
        store.note(a["job_id"], "추천대로 해 두었던 그대로라 더 할 것은 없어요.", quiet=True)
        return None
    if _followup(store, worker, a["job_id"], followup_text(m)):
        _set_more(store, aid, carried=time.time())
        return a["job_id"]
    return None


def from_result(store, jid, text):
    """결과 글의 "고르기: {JSON}" 줄 → 카드. 낸 카드 수."""
    n = 0
    for raw in LINE.findall(str(text or ""))[:2]:
        try:
            d = json.loads(raw)
        except ValueError:
            continue
        if not isinstance(d, dict):
            continue
        aid, err = create(store, jid, d.get("q"), d.get("options"), d.get("rec", 0), d.get("why"), bool(d.get("hold")), via="line")
        if aid:
            n += 1
    return n


def need_of(a):
    """flow 의 내 차례 카드(need) 모양. 허락 카드와 같은 kind "ask" 에 form·sub·rec 을 더한 것."""
    m = _more(a)
    acts = [{"id": "o%d" % i, "label": o["label"], **({"sub": o["does"]} if o.get("does") else {}),
             **({"rec": True} if i == m.get("rec", 0) else {}),
             "call": {"path": "/ask/%d" % a["id"], "body": {"pick": i}}} for i, o in enumerate(m.get("options") or [])]
    return {"kind": "ask", "form": "choose", "text": m.get("say") or a["title"], "note": a.get("why") or None,
            "acts": acts, "ref": "ask:%d" % a["id"], "step": "고르기", "job": a.get("job_id")}


def pending_for(store, ids):
    ids = [int(i) for i in ids or [] if i]
    if not ids:
        return []
    now = time.time()
    rows = store.q("SELECT * FROM asks WHERE kind=? AND status='pending' AND job_id IN (%s) ORDER BY id" % ",".join("?" * len(ids)),
                   (KIND,) + tuple(ids))
    return [dict(r) for r in rows if not r["expires"] or now < r["expires"]]


def with_question(ctx, store, tid):
    """줄의 대화 맥락에 떠 있는 고르기 하나를 붙인다. "2번", "둘째로"가 무엇을 고른 말인지 대화 AI 가 안다."""
    pend = pending_for(store, [r["ref"] for r in store.q("SELECT ref FROM thread_items WHERE kind='job' AND thread=?", (int(tid),))])
    if not pend:
        return None
    m = _more(pend[-1])   # 답은 가장 최근 물음 하나에만 간다(bind_capture)
    rows = ["%d. %s%s%s" % (n + 1, o.get("label"), " - %s" % o["does"] if o.get("does") else "", " (추천)" if n == m.get("rec", 0) else "")
            for n, o in enumerate(m.get("options") or [])]
    return "\n\n".join(x for x in (ctx, "[이 스레드에서 사용자의 답을 기다리는 물음]\n%s\n%s\n"
                                  "사용자의 말이 이 물음의 답이면 고른 것을 풀어 써서 일로 넘긴다." % (m.get("say"), "\n".join(rows))) if x)


def install(srv):
    """srv: server 모듈. flow·phone·shipgate 뒤에 부른다."""
    store, Bad, routes, worker = srv.STORE, srv.Bad, srv.ROUTES, srv.WORKER
    _SRV["srv"] = srv
    conf = {}
    try:
        conf = (srv.config.get() or {}).get("choice") or {}
    except Exception:
        conf = {}
    if conf.get("off"):
        return

    # 1) 내 차례 카드: 지금 멈춰 기다리는 허락 카드가 먼저, 그다음 고르기, 그다음 올리기·확인 부탁·멈춤·아이폰
    import flow
    raw_need = flow._need

    def _need(st, jobs, fam):
        n = raw_need(st, jobs, fam)
        if n and n.get("kind") == "ask":
            return n
        with oops.quiet():
            ids = list(fam or []) or [j["id"] for j in jobs or []]
            p = pending_for(st, ids)
            if p:
                return need_of(p[0])
        return n
    flow._need = _need

    # 2) 줄 기록에 '물음 · 고른 것' 한 줄
    raw_items = flow.flow_items

    def flow_items(st, tid, items):
        out = raw_items(st, tid, items)
        try:
            jids = [j["id"] for j in flow._jobs(st, tid)]
            if not jids:
                return out
            add = []
            for a in st.q("SELECT * FROM asks WHERE kind=? AND status IN ('answered','expired') AND job_id IN (%s)" % ",".join("?" * len(jids)),
                          (KIND,) + tuple(jids)):
                a = dict(a)
                m = _more(a)
                pick = ""   # 사람이 고른 것만. 시간이 지나 추천대로 둔 것은 사람 말로 보이지 않게
                if a["status"] == "answered" and isinstance(m.get("picked"), int):
                    got = m["options"][m["picked"]]["label"]
                    pick = "%s 선택" % got
                elif a["status"] == "answered":
                    got = pick = _plain(m.get("words"), 40)
                else:
                    got = "추천대로 둠"
                q = _plain(m.get("say"), 28)
                add.append({"kind": "answer", "t": "%s · %s" % (q, got), "q": q, "pick": pick, "at": float(a["decided"] or a["created"]),
                            "ref": "ask:%d" % a["id"]})
            if not add:
                return out
            res = list(out)
            for it in sorted(add, key=lambda x: x["at"]):
                k = len(res)
                for i, x in enumerate(res):
                    try:
                        if x.get("at") is not None and float(x["at"]) > it["at"]:
                            k = i
                            break
                    except (TypeError, ValueError):
                        continue
                res.insert(k, it)
            return res
        except Exception as e:
            oops.note(e)
            return out
    flow.flow_items = flow_items

    # 3) 일이 끝나도 고르는 카드는 남긴다(답은 끝난 뒤에 와도 된다). 취소된 일이면 함께 내린다.
    raw_cancel = store.cancel_asks_of
    keep = threading.local()

    def cancel_asks_of(jid):
        j = store.job(jid) or {}
        if j.get("status") not in ("done", "failed"):
            for r in pending_for(store, [jid]):
                _expire(store, r["id"], "일을 멈춰서 내렸어요")
            return raw_cancel(jid)
        keep.on = True   # 아래 예전 거두기(일꾼·올리기)가 부르는 decide(expired) 가 고르는 카드는 건너뛴다
        try:
            return raw_cancel(jid)
        finally:
            keep.on = False
    store.cancel_asks_of = cancel_asks_of

    # 4) 다른 길(모두 허용, 만료, 예전 허락 답)이 고르는 카드를 허용·거절로 닫지 않게
    raw_decide = store.decide

    def decide(aid, allow, note=None, status=None):
        a = store.ask(aid)
        if is_choice(a):
            if status == "expired" and not getattr(keep, "on", False):
                return _expire(store, aid)
            return False   # 고르는 카드는 answer() 로만 닫힌다
        return raw_decide(aid, allow, note=note, status=status)
    store.decide = decide

    # 5) POST /ask/<id>: 고르는 카드면 pick·text, 예전 화면의 allow 는 추천·고르지 않기
    def r_ask_wrap(orig):
        def r_ask(h, qs, aid):
            a = store.ask(int(aid))
            if not is_choice(a):
                return orig(h, qs, aid)
            d = h.body()
            if a.get("expires") is not None and time.time() >= a["expires"]:
                _expire(store, aid)
                raise Bad(409, "이미 끝난 물음이에요.")
            pick, words = d.get("pick"), d.get("text") if isinstance(d.get("text"), str) else None
            m = _more(a)
            if pick is None and not words and isinstance(d.get("allow"), bool):
                if not d["allow"]:
                    if not _expire(store, aid, "고르지 않아 추천대로 두었어요"):
                        raise Bad(409, "이미 답한 물음이에요.")
                    return {"ok": True, "picked": None}
                pick = m.get("rec", 0)
            if isinstance(pick, bool) or (pick is not None and not isinstance(pick, int)):
                raise Bad(400, "pick 은 보기 번호(0부터)여야 해요.")
            try:
                done = answer(store, aid, pick=pick, words=words, by="card")
            except ValueError as e:
                raise Bad(400, str(e))
            if not done:
                raise Bad(409, "이미 답했거나 없는 물음이에요.")
            cont = carry_on(store, worker, aid)
            worker.wake.set()
            j = store.job(a["job_id"]) if a.get("job_id") else None
            return {"ok": True, "picked": pick, "label": m["options"][pick]["label"] if pick is not None else None,
                    "continued": bool(cont), "running": bool(j and j.get("status") in ACTIVE)}
        return r_ask
    for i, r in enumerate(routes):
        if r[0] == r"/ask/(\d+)" and r[1] == "POST":
            routes[i] = (r[0], r[1], r_ask_wrap(r[2]))
            break

    # 6) 일 AI 가 내고 보는 길 (approve.py 의 ask_choice·choice_answer)
    def i_new(h, qs, *g):
        d = h.body()
        jid = d.get("job_id") if isinstance(d.get("job_id"), int) else None
        if jid is None or not store.job(jid):
            raise Bad(400, "job_id 가 필요해요.")
        aid, err = create(store, jid, d.get("q"), d.get("options"), d.get("rec", 0), d.get("why"), bool(d.get("hold")), via="mcp")
        if err:
            raise Bad(400, err)
        return dict(state_of(store, aid), id=aid)

    def i_get(h, qs, aid):
        return state_of(store, int(aid), ack=True)

    def r_list(h, qs, *g):
        allq = (qs.get("all") or [""])[0] in ("1", "true")
        rows = store.q("SELECT * FROM asks WHERE kind=? %s ORDER BY id DESC LIMIT 50" % ("" if allq else "AND status='pending'"), (KIND,))
        out = []
        for a in rows:
            a = dict(a)
            out.append(dict(state_of(store, a["id"]), id=a["id"], job=a["job_id"], need=need_of(a) if a["status"] == "pending" else None))
        return {"items": out}

    routes += [(r"/internal/choice", "POST", i_new), (r"/internal/choice/(\d+)", "GET", i_get), (r"/choices", "GET", r_list)]

    # 7) 일이 끝날 때: "고르기:" 줄로 카드 내기, 도는 동안 답을 받지 않았으면 이어 하기
    def finish_job(_out, jid, summary, path, result_text=None, *a, **k):
        with oops.quiet():
            j = store.job(jid) or {}
            if j.get("kind") not in ("review", "quick") and result_text and from_result(store, jid, result_text):
                store.changed()
        rows = store.q("SELECT id FROM asks WHERE kind=? AND status='answered' AND job_id=?", (KIND, jid))
        if rows:
            def later():
                for _ in range(40):   # 일꾼이 끝남을 적은 뒤에 (2분까지 기다림)
                    time.sleep(3)
                    if (store.job(jid) or {}).get("status") not in ACTIVE:
                        break
                for r in rows:
                    with oops.quiet():
                        carry_on(store, worker, r["id"])
            threading.Thread(target=later, daemon=True).start()
    hooks.post(store, "finish_job", finish_job, by="choice")

    # 8) 고르는 카드가 떠 있는 줄에 말을 쓰면 그 말이 답이 된다(보기 밖의 답)
    with oops.quiet():
        import dispatch
        raw_bind = dispatch.bind_capture

        def bind_capture(st, tid, out):
            res = raw_bind(st, tid, out)
            if request_scope.from_ai():   # 일이 하위 일을 맡기거나 다른 스레드에 묻는 말은 사용자의 답이 아니다
                return res
            with oops.quiet():
                tid2 = int(res or tid)
                jids = [r["ref"] for r in st.q("SELECT ref FROM thread_items WHERE kind='job' AND thread=?", (tid2,))]
                parts = [p for p in (out.get("parts") or []) if isinstance(p, dict) and isinstance(p.get("id"), int)]
                new = {p["id"] for p in parts if not p.get("followup")}   # 이어 하기(followup)는 같은 일이 그 말을 받아 잇는다
                q = out.get("quick") if isinstance(out.get("quick"), dict) else {}
                if isinstance(q.get("job"), int):
                    new.add(q["job"])
                text = str(out.get("said") or "") or next((str(p.get("raw") or "") for p in parts if p.get("raw")), "")
                for n in ([] if text else new):
                    jj = st.job(n) or {}
                    text = text or str(jj.get("raw") or jj.get("title") or "")
                # 열린 고르기가 여럿이어도 가장 최근 것 하나에만 답한다: 한 말이 모든 카드의 답이 되던 것(12-17 점검 중간)
                pend = pending_for(st, [x for x in jids if x not in new]) if text else []
                if pend:
                    answer(st, max(pend, key=lambda x: x["id"])["id"], words=text, by="thread")
            return res
        dispatch.bind_capture = bind_capture
        hooks.post(dispatch, "thread_context", lambda out, st, tid, *a, **k: with_question(out, st, tid), by="choice")
