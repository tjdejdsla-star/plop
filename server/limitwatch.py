# -*- coding: utf-8 -*-
"""사용 한도가 모자랄 때 (plopfix-336, 2026-12-03 사용자: "1. 사용량으로 업무를 완수하지 못할 것 같으면 주의 띄우기
2. 마치기 힘들거라 판단되면 다른 모델 사용하기 3. 다른 모델을 써서 퀄리티가 안 좋을 것 같다면 사용량 회복 시 재작업 목록으로 등록하기").

1. 주의      state.limit = {"key", "level": "stop"|"warn", "text"}  (없으면 항목 없음)
             stop  맡을 AI 가 모두 한도에 닿아 일이 멈춰 있다
             warn  한도에 닿아 쉬는 AI·모델이 있다 / Claude 한도가 거의 찼는데 남은 일이 있다
             일 하나의 주의는 그 일의 기록(notes)에 "주의: …" 로 남는다 (worker._limit_plan).
2. 다른 모델  short(): 맡을 AI 의 남은 한도로는 이 일을 끝까지 못 할 것 같은가. worker 가 시작 전에 보고 다음 AI 를 앞에 세운다.
             한도에 닿은 뒤에 넘기는 길(다음 AI, 같은 AI 의 다음 모델)은 worker 에 예전부터 있다.
3. 재작업    done(): 한도 때문에 원래 맡을 AI 대신 다른 AI·모델이 일을 끝냈고 결과가 그만 못할 것 같으면 목록에 올린다.
             state.redo = [{id, title, did, want, ready, when?}]     POST /redo/<일 번호> {"act": "go"|"drop"}
             go 는 원래 맡을 AI 로 그 일을 다시 줄에 세운다(끝난 일 다시 하기와 같은 길). 저절로 다시 하지는 않는다:
             이미 받아 쓴 결과를 덮거나 한도를 말없이 쓰지 않게, 풀렸다고 알리고 사람이 고른다.
             저장: kv "redo" = [{id, title, did, engine, model, label, until, at, told}]. 14일 지난 것, 30개를 넘는 옛것은 버린다.
"""
from __future__ import annotations
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import threading, time

import engines, route, usage

KV = "redo"
KEEP_DAYS = 14
MAX = 30
LOW_LEFT = 5        # 어림이 없을 때: 남은 한도가 이 % 이하면 "끝까지 못 할 것 같다"
NEAR = {"five": 85, "week": 95}   # 이만큼 썼고 남은 일이 있으면 주의 (worker._claude_saving 과 같은 수)
PRESSED = 80        # 이만큼 쓴 Claude 는 다른 AI 에게 양보했을 수 있다 (route._pressure 가 깎기 시작하는 곳)
_lock = threading.Lock()
_next = {"at": 0}


def _hm(ts):
    same = time.strftime("%Y%m%d", time.localtime(ts)) == time.strftime("%Y%m%d")
    lt = time.localtime(ts)
    return time.strftime("%H:%M", lt) if same else "%d월 %d일 %s" % (lt.tm_mon, lt.tm_mday, time.strftime("%H:%M", lt))


def _name(eng, model=""):
    return (eng.label + " " + (route.model_label(model) or "")).strip()


def _ga_sp(label):
    """limit1-1210 짧은 알림 줄의 조사: 영어 낱말 뒤는 띄우고(Gemini 가), 한글 뒤는 붙인다(로컬 모델이)."""
    label = str(label or "").strip()
    ga = route._ga(label)
    return ga if ("가" <= label[-1:] <= "힣") else label + " " + ga[len(label):]


def _eun_sp(label):
    """words3-1211 '는/은': 영어 낱말 뒤는 띄우고(Gemini 는), 한글 뒤는 붙인다(로컬 모델은)."""
    label = str(label or "").strip()
    eun = "은" if route._batchim(label) else "는"
    return label + eun if ("가" <= label[-1:] <= "힣") else label + " " + eun


def _left(store, kind):
    """Claude 의 남은 한도(%)와 풀리는 시각. 모르면 (None, None)."""
    rec = store.get("limit_" + kind) or {}
    if rec.get("pct") is None or not rec.get("seen") or (rec.get("reset") or 0) <= time.time():
        return None, None
    return max(0, 100 - rec["pct"]), rec["reset"]


# ---------------------------------------------------------------- 2. 끝까지 못 할 것 같은가
def short(store, j, eng):
    """eng 의 남은 한도로는 이 일을 끝까지 못 할 것 같으면 그 까닭(문장 조각), 아니면 "".
    한도를 알려 주는 AI(Claude)만 본다. 시작 전 어림이 있으면 어림의 가운데가 남은 한도를 넘을 때, 없으면 남은 한도가 LOW_LEFT% 이하일 때."""
    if getattr(eng, "type", "") != "claude_code" or getattr(eng, "auth", "") == "key" or j.get("kind") == "quick":   # credit-1210 종량제 열쇠엔 구독 한도가 없다
        return ""
    lim = {}
    with oops.quiet():
        import estimate
        lim = (estimate.public(j) or {}).get("limit") or {}
    for kind, name in (("five", "5시간"), ("week", "이번 주")):
        left, _ = _left(store, kind)
        if left is None:
            continue
        band = lim.get(kind)
        if band and (band["min"] + band["max"]) / 2.0 > left:
            return "남은 %s 한도(%d%%)보다 많이(약 %d%%) 쓸 것 같아" % (name, left, round((band["min"] + band["max"]) / 2.0))
        if left <= LOW_LEFT:
            return "%s 한도가 %d%%밖에 남지 않아" % (name, left)
    return ""


def limited_until(worker, eng, model=""):
    """이 (AI, 모델) 을 한도 때문에 지금 제대로 못 쓰면 풀리는 시각, 아니면 0."""
    now = time.time()
    t = [worker.cool.get(eng.name, 0), worker.mcool.get("%s:%s" % (eng.name, str(model or "").lower()), 0)]
    if eng.type == "claude_code" and getattr(eng, "auth", "") != "key":   # credit-1210
        for kind in ("five", "week"):
            left, reset = _left(worker.store, kind)
            if left is not None and 100 - left >= PRESSED:
                t.append(reset)
    return max([x for x in t if x > now] or [0])


# ---------------------------------------------------------------- 1. 주의 한 줄
def state(worker):
    store, now = worker.store, time.time()
    if worker.paused_until > now and not store.get("paused"):
        return {"key": "stop:%d" % (worker.paused_until // 900), "level": "stop",
                "text": "사용 한도에 닿아 %s쯤까지 쉬어요 · 풀리면 스스로 이어서 해요" % _hm(worker.paused_until),   # words3-1211
                "short": "사용 한도에 닿아 일을 멈췄어요", "until": int(worker.paused_until)}   # limit1-1210
    rest = [(until, engines.get(name), "") for name, until in list(worker.cool.items()) if until > now and engines.get(name)]
    rest += [(until, engines.get(k.partition(":")[0]), k.partition(":")[2]) for k, until in list(worker.mcool.items())
             if until > now and engines.get(k.partition(":")[0])]
    if rest:
        until, eng, model = min(rest, key=lambda r: r[0])
        resting = set(e.name for _, e, m in rest if not m)
        other = next((e for e, _ in engines.chain("work") if e.available() and e.name not in resting and (model or e.name != eng.name)), None)
        tail = ("그동안 %s 대신 해요." % route._ga(route.model_label(route.fallback(eng, model)) or eng.label) if model and route.fallback(eng, model)
                else "그동안 %s 대신 해요." % route._ga(other.label) if other else "풀리면 스스로 이어서 해요.")
        # limit1-1210 화면이 글을 자르지 않게: 한 마디(short)·풀리는 때(until)·대신 하는 AI(by, by_label)
        fb = route.fallback(eng, model) if model else ""
        if fb:
            by, by_label = "%s:%s" % (eng.name, fb), route.model_label(fb) or eng.label
        elif other:
            by, by_label = other.name, other.label
        else:
            by = by_label = None
        out = {"key": "cool:%s:%s:%d" % (eng.name, model, until // 900), "level": "warn",
               "text": ("%s %s쯤까지 쉬어요 · %s 대신 해요" % (_eun_sp(_name(eng, model)), _hm(until), _ga_sp(by_label)) if by
                        else "%s %s쯤까지 쉬어요 · 풀리면 스스로 이어서 해요" % (_eun_sp(_name(eng, model)), _hm(until))),   # words3-1211
               "short": ("%s 한도에 닿아 %s 대신 해요" % (_ga_sp(_name(eng, model)), _ga_sp(by_label)) if by
                         else "%s 한도에 닿았어요" % _ga_sp(_name(eng, model))),
               "until": int(until)}
        if by:
            out.update(by=by, by_label=by_label)
        return out
    for kind, name in (("five", "5시간"), ("week", "이번 주")):
        left, reset = _left(store, kind)
        if left is None or 100 - left < NEAR[kind]:
            continue
        n = store.q("SELECT COUNT(*) c FROM jobs WHERE status IN ('planning','queued','running') AND IFNULL(kind,'')!='project'")[0]["c"]
        if n:
            return {"key": "near:%s:%d" % (kind, reset), "level": "warn",
                    "text": "Claude %s 한도를 %d%% 썼어요 · 남은 일 %d개는 모자라면 다른 AI 로 넘겨요" % (name, 100 - left, n),   # words3-1211
                    "short": "Claude %s 한도를 %d%% 썼어요" % (name, 100 - left), "until": int(reset)}   # limit1-1210
    return None


# ---------------------------------------------------------------- 3. 재작업 목록
def _all(store):
    got = store.get(KV) or []
    edge = time.time() - KEEP_DAYS * 86400
    return [e for e in got if isinstance(e, dict) and e.get("id") is not None and (e.get("at") or 0) >= edge][-MAX:] if isinstance(got, list) else []


def _back(store, e):
    """원래 맡을 AI 를 다시 쓸 수 있는 때. 적어 둔 때가 지났어도 공식 사용량이 아직 꽉 차 있으면 그 창이 풀리는 때."""
    now, eng = time.time(), engines.get(e["engine"])
    if getattr(eng, "type", "") == "claude_code":
        full = [r["reset"] for r in (store.get(usage.limit_key(k, e["engine"])) for k in ("five", "week")) if usage.is_full(r, now)]
    else:
        wins = ((store.get("ai_usage") or {}).get(e["engine"]) or {}).get("windows") or []
        full = [w["reset"] for w in wins if not w.get("group") and usage.is_full(w, now)]
    return max([e["until"]] + full)


def lift(worker, name, keep=()):
    """이 AI 의 한도가 예정보다 일찍 풀렸다: 쉬던 것을 깨우고, 기다리던 '다시 할 일'도 지금 할 수 있게 한다. keep 은 아직 꽉 찬 모델."""
    worker.clear_cooldown(name, keep)
    now = time.time()
    with _lock:
        items = _all(worker.store)
        for e in items:
            if e["engine"] == name and str(e.get("model") or "").lower() not in keep and e["until"] > now:
                e["until"] = now
        worker.store.set(KV, items)
        _next["at"] = 0


def worse(ideal, did, req):
    """대신 한 (AI, 모델) 의 결과가 원래 맡을 쪽보다 못할 것 같은가: 한도·비용을 뺀 능력 점수(등급, 이 종류의 특기)가 뚜렷이 낮을 때."""
    q = lambda e, m: route.score(e, m, req, st={"save": "quality", "learn": False})
    return q(*ideal) - q(*did) >= route.TIE


@oops.give(None)
def done(worker, j, eng, model):
    """일이 끝났을 때 worker 가 부른다. 재작업 목록에 올렸으면 그 줄을, 아니면 None."""
    with worker.lock:
        ideal = (worker.active.get(j["id"]) or {}).get("ideal")
    if not ideal or j.get("kind") in ("quick", "review") or j.get("effort") == route.FINISH:   # 완주는 다른 AI 들이 직접 해 보고 끝냈다
        return None
    ie, im = ideal
    if ie.name == eng.name and str(im or "").lower() == str(model or "").lower():
        return None
    until = limited_until(worker, ie, im)
    if not until or not worse((ie, im), (eng, model), worker._job_req(j)):
        return None
    store = worker.store
    e = {"id": j["id"], "title": (j.get("title") or "")[:80], "did": _name(eng, model), "engine": ie.name, "model": im or "",
         "label": _name(ie, im), "until": until, "at": time.time(), "told": False}
    with _lock:
        store.set(KV, [x for x in _all(store) if x["id"] != j["id"]] + [e])
        _next["at"] = 0
    store.note(j["id"], "%s 한도 때문에 %s 대신 했어요. 한도가 풀리면 다시 할 수 있게 '다시 할 일'에 올렸어요." % (e["label"], route._ga(e["did"])), quiet=True)
    return e


def listing(store):
    now = time.time()
    out = []
    for e in reversed(_all(store)):
        back = _back(store, e)
        d = {"id": e["id"], "title": e["title"], "did": e["did"], "want": e["label"], "ready": back <= now}
        if not d["ready"]:
            d["when"] = _hm(back)
        out.append(d)
    return out


def drop(store, jid):
    with _lock:
        items = _all(store)
        keep = [e for e in items if e["id"] != jid]
        if len(keep) != len(items):
            store.set(KV, keep)
        return len(keep) != len(items)


def go(worker, jid):
    """재작업 목록의 일을 원래 맡을 AI 로 다시 줄에 세운다. → (성공인가, HTTP 코드, 오류 글 또는 일)"""
    store = worker.store
    e = next((x for x in _all(store) if x["id"] == jid), None)
    if not e:
        return False, 404, "다시 할 일 목록에 없는 일이에요."
    j = store.job(jid)
    if not j:
        drop(store, jid)
        return False, 404, "그 일을 찾지 못했어요."
    ok, code, res = worker.configure_job(jid, engine=e["engine"], model=e["model"] or None, effort=j.get("effort"), rerun=True)
    if ok:
        drop(store, jid)
    return ok, code, res


def tick(worker):
    """한도가 풀린 재작업을 대화에 한 번 알린다 (worker 의 일 고리가 5초마다 부르지만, 풀릴 때가 되기 전에는 아무것도 읽지 않는다)."""
    now = time.time()
    if now < _next["at"]:
        return
    store = worker.store
    with _lock:
        items = _all(store)
        waiting = [(e, _back(store, e)) for e in items if not e.get("told")]
        fresh = [e for e, back in waiting if back <= now]
        _next["at"] = min([back for _, back in waiting if back > now] + [now + 300])
        if not fresh:
            return
        for e in fresh:
            e["told"] = True
        store.set(KV, items)
    names = sorted(set(e["label"] for e in fresh))
    store.add_talk("hub", "%s 한도가 풀렸어요. 그동안 다른 AI 가 대신 한 일 %d개를 다시 할 수 있어요.\n%s\n사용량 화면의 '다시 할 일'에서 고르면 돼요."
                   % (", ".join(names), len(fresh), "\n".join("· " + e["title"] for e in fresh[:5])))
    store.changed()


def install(srv):
    store, worker, Bad = srv.STORE, srv.WORKER, srv.Bad
    def full(out):
        with oops.quiet():
            lim = state(worker)
            if lim:
                out["limit"] = lim
            out["redo"] = listing(store)
    hooks.post(store, "state", full, by="limitwatch")

    def r_redo(self, qs, jid):
        act = self.body().get("act")
        if act == "drop":
            drop(store, int(jid))
        elif act == "go":
            ok, code, res = go(worker, int(jid))
            if not ok:
                raise Bad(code, res)
        else:
            raise Bad(400, "act 는 go(다시 하기) 또는 drop(그대로 두기) 이어야 해요.")
        store.changed()
        return {"ok": True, "redo": listing(store)}

    srv.ROUTES[:0] = [(r"/redo/(\d+)", "POST", r_redo)]
