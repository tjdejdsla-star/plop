# -*- coding: utf-8 -*-
"""aiflow-1211 일하는 AI 가 plop 에 청하는 길 (대조 2차 363·364·374).

일 AI 가 결과 끝에 아래 줄을 남기면 plop 이 받아 처리한다(prompts/work.md [plop 에 청하기]).
  예약: <언제> | <무엇>          363 → 내 차례 카드 "이 예약을 만들까요?" → 만들기를 누르면 이 줄에 이어 붙는 예약(켜짐)
  맡기기: <무엇>                 364 → 같은 줄에 하위 일. 다 끝나면 결과를 모아 맡긴 일에 이어 하기(followup)로 돌려준다
  묻기: #<일 번호> | <물음>       374 → 그 일(같은 줄)의 AI 에게 결과를 바탕으로 답하게 하고, 답을 물은 일에 돌려준다
깊이 제한: 하위 일이 다시 맡기는 것은 한 번까지(DEPTH_MAX), 한 일에서 맡기기·묻기 합쳐 MAX_PER_JOB 개.
줄에는 "… 일이 하위 일을 맡겼어요" / "… 이 … 에게 물었어요" 한 줄이 남는다.
GET /aiflow → {subs:[{job, parent, kind, q, state}]}  (최근 30개)

366 같은 일 여러 AI 경주: POST /race {text, engines?: ["claude","gemini"], thread?} → {group, jobs, say}
    AI 마다 따로 일(각자 작업 자리)을 만들고, 다 끝나면 맨 앞 일에 고르는 카드 "어느 안으로 할까요?"를 낸다.
    경주 중인 일의 고친 것은 원본에 합치지 않고 자리에 둔다(worksite.HOLD). 고르면 그 안만 합치고 나머지 자리는 버린다.
    GET /race/<group> → {group, jobs:[{job, engine, label, status, summary}], picked}
"""
from __future__ import annotations
import oops  # c1-1210
import json, re, threading, time

DEPTH_MAX = 2
MAX_PER_JOB = 3
KV = "aiflow:subs"
KEEP = 200
SCHED_LINE = re.compile(r"^\s*예약\s*[:：]\s*([^|\n]{2,80}?)\s*\|\s*(.{2,300}?)\s*$", re.M)
SUB_LINE = re.compile(r"^\s*맡기기\s*[:：]\s*(.{4,600}?)\s*$", re.M)
ASK_LINE = re.compile(r"^\s*묻기\s*[:：]\s*#?\s*(\d{1,7})\s*\|\s*(.{4,600}?)\s*$", re.M)
_lock = threading.Lock()
ST = {"store": None, "worker": None}


def _subs(store):
    v = store.get(KV, None)
    return v if isinstance(v, dict) else {}


def _save(store, d):
    if len(d) > KEEP:
        for k in sorted(d, key=lambda x: d[x].get("at", 0))[:len(d) - KEEP]:
            d.pop(k, None)
    store.set(KV, d)


def depth(store, jid):
    s = _subs(store).get(str(int(jid)))
    return int(s.get("depth", 1)) if s else 0


def _thread(store, jid):
    try:
        import dispatch
        return dispatch.thread_of(store, "job", int(jid))
    except Exception as _oops_e:
        oops.note(_oops_e)
        return None


def _say(store, tid, text, extra=None):
    try:
        tk = store.add_talk("hub", text, extra=extra)
        if tid and isinstance(tk, int):
            import dispatch
            dispatch.attach(store, "talk", tk, int(tid), at=time.time())
        return tk
    except Exception as _oops_e:
        oops.note(_oops_e)
        return None


def _title(j):
    return str((j or {}).get("title") or "일")[:40]


def _new_job(store, worker, tid, text, want=None):
    """같은 줄에 맡길 일 하나 → 일 번호 또는 None."""
    out = worker._capture_tasks(text, [text], "hub", want=want)
    parts = [p for p in (out if isinstance(out, list) else (out or {}).get("parts") or []) if isinstance(p, dict) and isinstance(p.get("id"), int)]
    if not parts:
        return None
    jid = parts[0]["id"]
    if tid:
        try:
            import dispatch
            dispatch.bind_capture(store, tid, {"parts": parts})
        except Exception as _oops_e:
            oops.note(_oops_e)
    return jid


# ------------------------------------------------------------ 364·374 하위 일·묻기
def take(store, worker, jid, text):
    """끝난 일의 결과 글에서 맡기기·묻기 줄을 받아 하위 일을 만든다. → 만든 일 번호 목록."""
    text = str(text or "")
    if "맡기기" not in text and "묻기" not in text:
        return []
    j = store.job(int(jid)) or {}
    d0 = depth(store, jid)
    tid = _thread(store, jid)
    made, skipped = [], []
    lines = [("sub", None, m.group(1)) for m in SUB_LINE.finditer(text)] + [("ask", int(m.group(1)), m.group(2)) for m in ASK_LINE.finditer(text)]
    for kind, target, q in lines:
        if len(made) >= MAX_PER_JOB:
            skipped.append(q)
            continue
        if d0 + 1 > DEPTH_MAX:
            skipped.append(q)
            continue
        want, body = None, None
        if kind == "sub":
            body = "[맡긴 일 \"%s\" 이 나눠 맡긴 하위 일]\n%s\n\n끝나면 맡긴 일이 이어 받도록 결과를 짧고 분명하게 적어 줘." % (_title(j), q.strip())
        else:
            tj = store.job(target) or {}
            if not tj or (tid and _thread(store, target) != tid):
                skipped.append(q)
                continue
            if tj.get("status") in ("planning", "queued", "running"):
                _pend(store, jid, target, q)   # 그 일이 끝나면 묻는다
                _say(store, tid, "\"%s\" 이 \"%s\" 에게 물었어요. 그 일이 끝나면 답을 받아 올게요." % (_title(j), _title(tj)),
                     extra={"aiflow": {"kind": "ask", "from": int(jid), "to": target}})
                continue
            want = tj.get("engine") or None
            res = _result_of(store, target)
            body = ("[다른 일 \"%s\" 이 물어 왔어요. 아무것도 고치지 말고, 네가 한 일 \"%s\" 의 결과를 바탕으로 답만 해 줘]\n물음: %s\n\n[네가 한 일의 결과]\n%s"
                    % (_title(j), _title(tj), q.strip(), res[:3000]))
        nid = _new_job(store, worker, tid, body, want=want)
        if not nid:
            continue
        with _lock:
            d = _subs(store)
            d[str(nid)] = {"parent": int(jid), "kind": kind, "q": q.strip()[:200], "depth": d0 + 1, "at": time.time(),
                           **({"to": target} if kind == "ask" else {})}
            _save(store, d)
        made.append(nid)
        if kind == "sub":
            _say(store, tid, "\"%s\" 이 하위 일을 맡겼어요: %s" % (_title(j), q.strip()[:80]), extra={"aiflow": {"kind": "sub", "from": int(jid), "job": nid}})
        else:
            _say(store, tid, "\"%s\" 이 \"%s\" 에게 물었어요: %s" % (_title(j), _title(store.job(target)), q.strip()[:80]),
                 extra={"aiflow": {"kind": "ask", "from": int(jid), "to": target, "job": nid}})
    if skipped:
        store.note(int(jid), "더 나눠 맡기지 않았어요(한 일에 %d개·%d단계까지): %s" % (MAX_PER_JOB, DEPTH_MAX, " / ".join(s[:40] for s in skipped[:3])), quiet=True)
    if made:
        store.changed()
    return made


def _pend(store, jid, target, q):
    with _lock:
        lst = store.get(KV + ":wait", None) or []
        lst.append({"from": int(jid), "to": int(target), "q": q.strip()[:600], "at": time.time()})
        store.set(KV + ":wait", lst[-50:])


def _result_of(store, jid):
    r = store.q("SELECT summary FROM done WHERE job_id=? ORDER BY id DESC LIMIT 1", (int(jid),))
    s = (r[0]["summary"] if r else "") or ""
    if not s:
        j = store.job(int(jid)) or {}
        s = str(j.get("result") or j.get("note") or "")
    return s


def finished(store, worker, jid, result_text):
    """일 하나가 끝났을 때: ① 기다리던 묻기를 이제 보냄 ② 하위 일이면, 형제가 다 끝났을 때 맡긴 일에 돌려줌."""
    jid = int(jid)
    # 읽고-고치고-쓰기는 모두 _lock 안에서: 형제 일이 같이 끝나면 한쪽 질문이 사라지거나 결과가 두 번 가던 것(12-17 점검 중간)
    with _lock:
        wait = store.get(KV + ":wait", None) or []
        now_go = [w for w in wait if int(w.get("to", 0)) == jid]
        if now_go:
            store.set(KV + ":wait", [w for w in wait if int(w.get("to", 0)) != jid])
    for w in now_go:
        take(store, worker, w["from"], "묻기: #%d | %s" % (jid, w["q"]))
    result = str(result_text or _result_of(store, jid) or "")[:3000]
    with _lock:
        d = _subs(store)
        me = d.get(str(jid))
        if not me or me.get("back"):
            return None
        me["result"] = result
        me["state"] = (store.job(jid) or {}).get("status")
        d[str(jid)] = me
        parent = int(me["parent"])
        sibs = {k: v for k, v in d.items() if isinstance(v, dict) and v.get("parent") == parent and not v.get("back")}
        if any((store.job(int(k)) or {}).get("status") not in ("done", "failed", "canceled") for k in sibs):
            _save(store, d)
            return None   # 형제가 아직 도는 중
        for k in sibs:   # 돌려줄 차례를 여기서 차지한다: 다른 스레드가 같은 결과를 또 보내지 않게
            d[k]["back"] = time.time()
        _save(store, d)
    parts = []
    for k, v in sorted(sibs.items(), key=lambda kv: int(kv[0])):
        st = (store.job(int(k)) or {}).get("status")
        head = ("하위 일" if v["kind"] == "sub" else "물은 것") + " \"%s\"" % v["q"][:60]
        body = v.get("result") or ("(끝내지 못했어요)" if st != "done" else "")
        parts.append("- %s%s\n%s" % (head, "" if st == "done" else " — %s" % ("실패" if st == "failed" else "취소"), body[:2500]))
    text = "[맡긴 하위 일·물음의 결과가 왔어요]\n%s\n\n위 결과를 받아 원래 일을 이어서 마무리해 줘." % "\n".join(parts)
    import choice
    try:
        ok = choice._followup(store, worker, parent, text)
    except Exception as _oops_e:
        oops.note(_oops_e)
        ok = False
    if not ok:   # 맡긴 일이 이미 다시 도는 중이면 줄에 남겨 둔다
        _say(store, _thread(store, parent), text[:4000])
    store.changed()
    return parent


# ------------------------------------------------------------ 363 예약 청하기
def sched_cards(store, jid, text):
    import choice
    try:
        import schedule, when
    except Exception:
        return 0
    n = 0
    for m in SCHED_LINE.finditer(str(text or "")):
        w, what = m.group(1).strip(), m.group(2).strip()
        sch = getattr(schedule, "SCH", None)
        got = when.read(w, sch.now() if sch else __import__("datetime").datetime.now()) if w else None
        if not got:
            store.note(int(jid), "예약을 청했지만 언제인지 알아듣지 못했어요: %s" % w[:40], quiet=True)
            continue
        aid, err = choice.create(store, int(jid), "\"%s\" 을 %s 할까요?" % (what[:60], got["say"]),
                                 [{"label": "예약 만들기", "does": "%s 이 줄에서 이어 해요. 예약 목록에서 언제든 끄거나 지워요." % got["say"]},
                                  {"label": "만들지 않기", "does": "카드를 내려요."}], 0, None, True, via="sched")
        if aid:
            choice._set_more(store, aid, sched={"when": w, "what": what, "thread": _thread(store, jid)})
            n += 1
        if n >= 2:
            break
    return n


def make_sched(store, more):
    import schedule, when
    sch = getattr(schedule, "SCH", None)
    if sch is None:
        raise ValueError("예약 기능이 꺼져 있어요.")
    s = more.get("sched") or {}
    got = when.read(s.get("when") or "", sch.now())
    if not got:
        raise ValueError("언제인지 알아듣지 못했어요.")
    r = sch.add(s.get("what") or "", got["rule"], got["next"], got["say"], "run", "hub", None)
    if s.get("thread"):
        sch.bind(r["id"], thread=s["thread"])
    return sch.public(sch.row(r["id"]))


# ------------------------------------------------------------ 366 여러 AI 경주
RACE = "aiflow:race"


def _races(store):
    v = store.get(RACE, None)
    return v if isinstance(v, dict) else {}


def race_of(store, jid):
    for g, r in _races(store).items():
        if int(jid) in r.get("jobs", []):
            return g, r
    return None, None


def hold_why(jid):
    """worksite.finish 가 묻는다: 경주 중(아직 안 고름)이면 합치지 않을 까닭."""
    store = ST.get("store")
    if store is None:
        return None
    g, r = race_of(store, jid)
    if r and r.get("picked") is None:
        return "여러 AI 경주 중이라 고른 안만 원본에 합쳐요"
    return None


def race(store, worker, text, engines=None, tid=None):
    t = str(text or "").strip()
    if len(t) < 4:
        raise ValueError("맡길 글(text)이 비어 있어요.")
    import engines as E
    cands = []
    if isinstance(engines, list):
        for n in engines[:4]:
            e = E.get(n) if isinstance(n, str) else None
            if e and e.name not in [c.name for c in cands]:
                cands.append(e)
    if len(cands) < 2:
        try:
            got = worker._large(("work",), strict=False)[0]
        except Exception as _oops_e:
            oops.note(_oops_e)
            got = []
        for e, _m in got:
            if e.name not in [c.name for c in cands]:
                cands.append(e)
            if len(cands) >= 2:
                break
    if len(cands) < 2:
        raise ValueError("경주할 AI 가 둘 이상 있어야 해요. 지금 쓸 수 있는 큰 AI 가 모자라요.")
    gid = "r%d" % int(time.time() * 1000)
    if not tid:   # 따로 줄이 둘 생기지 않게 경주 줄 하나를 먼저 연다
        try:
            import dispatch, rules
            tid = dispatch.new_thread(store, (rules.tidy(t) or t)[:40], None)
        except Exception as _oops_e:
            oops.note(_oops_e)
    # 경주 기록을 일보다 먼저 적는다: 빨리 끝난 일이 기록 전에 원본에 합쳐지지 않게(hold_why). ready 전에는 고르는 카드를 안 띄움
    with _lock:
        d = _races(store)
        d[gid] = {"jobs": [], "text": t[:300], "at": time.time(), "picked": None, "thread": tid, "labels": {}, "ready": False}
        if len(d) > 30:
            for k in sorted(d, key=lambda k: d[k].get("at", 0))[:len(d) - 30]:
                d.pop(k, None)
        store.set(RACE, d)
    jobs = []
    for e in cands:
        body = "%s\n\n[여러 AI 경주] 같은 일을 다른 AI 도 따로 하고 있다. 사용자가 결과를 견줘 하나를 고른다. 네 방식대로 끝까지 완성해." % t
        jid = _new_job(store, worker, tid, body, want=e.name)
        if jid:
            jobs.append(jid)
            with _lock:
                d = _races(store)
                if gid in d:
                    d[gid]["jobs"].append(jid)
                    d[gid]["labels"][str(jid)] = e.label
                    store.set(RACE, d)
    with _lock:
        d = _races(store)
        if len(jobs) < 2:
            d.pop(gid, None)
        elif gid in d:
            d[gid]["ready"] = True
        store.set(RACE, d)
    if len(jobs) < 2:
        raise ValueError("경주할 일을 만들지 못했어요.")
    race_finished(store, jobs[0])   # 만드는 사이 다 끝났으면 지금 카드
    labels = [e.label for e in cands]
    if tid:
        _say(store, tid, "%s 같은 일을 따로 해요. 다 끝나면 견줘 고르게 할게요." % (", ".join(labels[:-1]) + " 와 " + labels[-1] if len(labels) > 1 else labels[0]),
             extra={"aiflow": {"kind": "race", "group": gid}})
    store.changed()
    return {"ok": True, "group": gid, "jobs": jobs, "say": "%d개 AI 가 따로 해요." % len(jobs)}


def race_view(store, gid):
    r = _races(store).get(gid)
    if not r:
        raise KeyError(gid)
    out = []
    for j in r["jobs"]:
        jj = store.job(j) or {}
        out.append({"job": j, "engine": jj.get("engine") or jj.get("want"), "label": r["labels"].get(str(j)), "status": jj.get("status"),
                    "summary": (_result_of(store, j) or "")[:300]})
    return {"group": gid, "jobs": out, "picked": r.get("picked")}


def race_finished(store, jid):
    """경주 일이 끝날 때: 다 끝났으면 고르는 카드."""
    with _lock:   # 확인과 '카드 띄우는 중' 표시를 한 번에: 두 스레드가 카드를 두 장 띄우던 것
        g, r = race_of(store, jid)
        if not r or r.get("picked") is not None or r.get("card") or r.get("ready") is False:
            return None
        sts = {j: (store.job(j) or {}).get("status") for j in r["jobs"]}
        if any(v not in ("done", "failed", "canceled") for v in sts.values()):
            return None
        ok = [j for j in r["jobs"] if sts[j] == "done"]
        if not ok:
            return None
        d = _races(store)
        d[g]["card"] = -1
        store.set(RACE, d)
    import choice
    opts = [{"label": ("%s 안" % (r["labels"].get(str(j)) or "#%d" % j))[:30], "does": (_result_of(store, j) or "결과를 열어 견줘 보세요.")[:180]} for j in ok[:4]]
    aid, err = choice.create(store, ok[0], "여러 AI 가 한 것 가운데 어느 안으로 할까요?", opts, 0,
                             "고른 안만 원본에 넣고 나머지는 버려요.", True, via="race")
    if aid:
        choice._set_more(store, aid, race={"group": g, "jobs": ok[:4]})
    with _lock:
        d = _races(store)
        if g in d:
            d[g]["card"] = aid or None
            store.set(RACE, d)
    if aid:
        store.changed()
    return aid


def race_pick(store, gid, jid):
    with _lock:
        d = _races(store)
        r = d.get(gid)
        if not r:
            raise KeyError(gid)
        if int(jid) not in r["jobs"]:
            raise ValueError("이 경주의 일이 아니에요.")
        if r.get("picked") is not None:
            raise ValueError("이미 골랐어요.")
        r["picked"] = int(jid)
        store.set(RACE, d)
    merged, dropped = [], []
    import worksite
    try:
        jj = store.job(int(jid)) or {}
        res = worksite.finish(int(jid), jj.get("title") or "", 0, force=True)
        merged = [m[0] for m in res.get("merged") or []]
    except Exception as _oops_e:   # 합치지 못했으면 고르지 않은 것으로 되돌린다: '골랐어요'만 보이고 안 합쳐지던 것
        oops.note(_oops_e)
        with _lock:
            d = _races(store)
            if gid in d:
                d[gid]["picked"] = None
                store.set(RACE, d)
        raise ValueError("고른 안을 원본에 넣지 못했어요. 다시 골라 주세요.")
    try:
        for other in r["jobs"]:
            if other != int(jid) and worksite.load(other).get("sites"):
                worksite.drop(other, branch=True)
                dropped.append(other)
    except Exception as _oops_e:
        oops.note(_oops_e)
    for other in r["jobs"]:
        if other != int(jid):
            store.note(other, "경주에서 다른 안을 골라 이 안은 넣지 않았어요.", quiet=True)
    store.note(int(jid), "경주에서 이 안을 골랐어요.", quiet=True)
    store.changed()
    say = "%s 안으로 했어요." % (r["labels"].get(str(jid)) or "그")
    if merged:
        say += " 원본에 넣었어요."
    return {"ok": True, "picked": int(jid), "merged": merged, "dropped": dropped, "say": say}


def install(srv):
    import hooks, choice
    store, worker, Bad = srv.STORE, srv.WORKER, srv.Bad
    ST.update(store=store, worker=worker)

    def finish_job(_out, jid, summary, path, result_text=None, *a, **k):
        try:
            t = result_text or ""
            if "예약" in t:
                sched_cards(store, jid, t)
            if "맡기기" in t or "묻기" in t:
                take(store, worker, jid, t)
            finished(store, worker, jid, summary or t)
            race_finished(store, jid)
        except Exception as _oops_e:
            oops.note(_oops_e)
    hooks.post(store, "finish_job", finish_job, by="aiflow")

    def on_update(_out, jid, *a, **f):   # 하위 일이 실패·취소로 끝나도 맡긴 일이 기다리지 않게
        try:
            if f.get("status") in ("failed", "canceled") and str(int(jid)) in _subs(store):
                threading.Thread(target=finished, args=(store, worker, int(jid), ""), daemon=True).start()
            if f.get("status") in ("failed", "canceled") and race_of(store, jid)[0]:
                threading.Thread(target=race_finished, args=(store, int(jid)), daemon=True).start()
        except Exception as _oops_e:
            oops.note(_oops_e)
    hooks.post(store, "update_job", on_update, by="aiflow")

    for i, r in enumerate(srv.ROUTES):
        if r[0] == r"/ask/(\d+)" and r[1] == "POST":
            orig = r[2]

            def ask_post(h, qs, aid, _o=orig):
                d = h.body()
                a = store.ask(int(aid)) or {}
                try:
                    more = json.loads(a.get("more") or "{}") if a.get("kind") == choice.KIND else {}
                except ValueError:
                    more = {}
                if more.get("race") and a.get("status") == "pending":
                    pick = d.get("pick") if not isinstance(d.get("pick"), bool) else None
                    if pick is None and d.get("allow") is True:
                        pick = 0
                    choice._set_more(store, aid, carried=time.time())
                    out = dict(_o(h, qs, aid) or {})
                    js = more["race"].get("jobs") or []
                    if isinstance(pick, int) and 0 <= pick < len(js):
                        try:
                            out["race"] = race_pick(store, more["race"]["group"], js[pick])
                            out["say"] = out["race"]["say"]
                        except (ValueError, KeyError) as e:
                            out["say"] = str(e) if isinstance(e, ValueError) else "그 경주를 찾지 못했어요."
                    return out
                if not more.get("sched") or a.get("status") != "pending":
                    return _o(h, qs, aid)
                pick = d.get("pick") if not isinstance(d.get("pick"), bool) else None
                yes = pick == 0 or (pick is None and d.get("allow") is True)
                choice._set_more(store, aid, carried=time.time())   # 이어 하기는 하지 않음: 예약만 만든다
                out = _o(h, qs, aid)
                out = dict(out if isinstance(out, dict) else {})
                if yes:
                    try:
                        out["schedule"] = make_sched(store, more)
                        out["say"] = "예약을 만들었어요. %s" % out["schedule"].get("next_say", "")
                    except ValueError as e:
                        out["say"] = str(e)
                store.changed()
                return out
            srv.ROUTES[i] = (r[0], r[1], ask_post)
            break

    def r_list(h, qs, *a):
        d = _subs(store)
        items = []
        for k, v in sorted(((k, v) for k, v in d.items() if isinstance(v, dict) and "parent" in v), key=lambda kv: -kv[1].get("at", 0))[:30]:
            items.append({"job": int(k), "parent": v["parent"], "kind": v["kind"], "q": v["q"], "state": (store.job(int(k)) or {}).get("status"),
                          "back": bool(v.get("back"))})
        return {"subs": items, "wait": store.get(KV + ":wait", None) or []}

    try:   # 366 경주 중엔 합치지 않음
        import worksite
        worksite.HOLD = hold_why
    except Exception as _oops_e:
        oops.note(_oops_e)

    def g(fn):
        def r(h, qs, *a):
            try:
                return fn(h, qs, *a)
            except KeyError:
                raise Bad(404, "찾지 못했어요.")
            except ValueError as e:
                raise Bad(400, str(e))
        return r

    def r_race(h, qs):
        d = h.body()
        th = d.get("thread")
        th = int(th) if isinstance(th, int) and not isinstance(th, bool) else None
        return race(store, worker, d.get("text"), d.get("engines"), th)

    srv.ROUTES += [(r"/aiflow", "GET", r_list), (r"/race", "POST", g(r_race)),
                   (r"/race/(r\d+)", "GET", g(lambda h, qs, gid: race_view(store, gid)))]
    return True
