# -*- coding: utf-8 -*-
"""jobctl-1211 줄·일 다루기 (대조 2차 329·332·625·334·336·354·361).

329 GET /threads/N?limit=30&before=<at>  → 그 줄의 차례를 최근 것부터 limit 개만(before 보다 앞선 것). 더 있으면 more:true·oldest_at.
    칸을 안 주면 예전 그대로(전부).
332·625 POST /threads/N/rewind {at: 그 말의 at | talk: 말 번호 | ask: 일에만 적힌 내 말의 일 번호 | job: 일 번호}
    → 그 말 뒤의 차례를 새 줄("되돌리기 전 · 제목", 보관한 줄)로 옮기고, 옮긴 일 중 도는 것은 멈추고 원본에 넣은 것은 되돌린다
      (worksite undo). 그 앞에 시작해 뒤까지 이어진 일의 고친 것은 그대로 두고 알려 준다. → {ok, moved, text(말로 되감으면 그 말 글: 작성칸에 다시 넣기), undone, kept, stopped, old_thread, say}
    그다음 같은 줄에 새로 말하면 거기서 다시 이어진다(옮긴 차례는 맥락에 안 들어감).
334 POST /ask/N 에 files(맡기기와 같은 꼴)를 붙이면 답 글에 [첨부]로 이어 붙인다. 추천 답 표시는 고르는 카드(choice)의 rec 그대로.
336 일 AI 결과 끝 줄 "로그인: <주소> | 무엇에" → 내 차례 카드 "로그인이 필요해요"(Mac 에서 열기 · 나중에).
    'Mac 에서 열기'를 누르면 Mac 에 그 주소를 열고 "로그인했어요 · 이어 하기" 카드를 다시 낸다. 그걸 누르면 일이 이어진다.
354 POST /jobs/N/pause · /jobs/N/resume → 저장하고 멈추기 · 이어서 하기. AI 를 끄고 하던 데를 적어 두므로 plop 을 다시 켜도 멈춘 채로 있고,
    사용자가 이어서 하기를 누를 때까지 움직이지 않는다. 멈춘 일은 줄에 선 채(queued)로 있고 state.paused_jobs [번호] 에 든다.
    한도·연결·로그인·저장 공간 때문에 선 일도 같은 자리(jobs.hold)에 까닭을 적고, 풀리면 저절로 잇는다(held).
373 POST /jobs/N/change {text} → 미션(하위 일) 하나만 바꾸기: 시작 전이면 지시문에 덧붙이고, 하는 중이거나 멈춰 뒀으면 그 자리에서 바뀐 말로
    이어 하고(worker.amends), 끝났으면 이어 하기로 다시 줄에 선다. 멈추기만은 /jobs/N/pause·cancel. 하신 말은 그 스레드에도 남는다.
385 POST /threads/N/later {until: "내일 아침"|epoch|null} → 내 차례 카드를 그때까지 내림(/inbox 의 later 로), null 이면 다시
    POST /threads/N/auto → 그 줄의 고르는 카드를 모두 추천대로 답함(허락 카드는 건드리지 않음) → {answered, left, say}
361 GET /worker/stopall → {running, queued, say}  POST /worker {action:"stop_all"} → 도는 일·기다리는 일 모두 그만두고 일꾼 멈춤
    (Mac 앱 "모두 멈추고 plop 끄기"가 이걸 부른 뒤 launchctl 로 끔).
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import json, re, shutil, subprocess, threading, time
import hooks, when

LOGIN_LINE = re.compile(r"^\s*로그인\s*[:：]\s*(https?://\S+)\s*(?:\|\s*(.+))?$", re.M)


# ------------------------------------------------------------ 329 나눠 받기
def page(items, limit=None, before=None):
    if limit is None and before is None:
        return items, None
    try:
        lim = max(1, min(200, int(limit or 40)))
    except (TypeError, ValueError):
        lim = 40
    xs = list(items)
    if before is not None:
        with suppress(TypeError, ValueError):
            b = float(before)
            xs = [x for x in xs if float(x.get("at") or 0) < b]
    more = len(xs) > lim
    xs = xs[-lim:]
    return xs, {"more": more, "oldest_at": (xs[0].get("at") if xs else None), "limit": lim}


# ------------------------------------------------------------ 332 되감기
def _made_by(store, talk, rows, point):
    """그 말로 새로 만든 일들. 일이 말보다 먼저 적히므로 때로는 가를 수 없고, 바로 다음 대답이 가리킨다."""
    import timeline_read
    talks = [r for r in rows if r["kind"] == "talk"]
    after = min((int(r["ref"]) for r in talks if int(r["ref"]) > talk), default=None)
    said = {r["id"]: r for r in store.q("SELECT id, role, extra FROM talk WHERE id IN (%s)" % ",".join("?" * len(talks)), tuple(int(r["ref"]) for r in talks))}
    if after not in said or said[after]["role"] == "me":
        return set()
    before = max((r["at"] for r in talks if r["at"] < point and int(r["ref"]) in said and said[int(r["ref"])]["role"] == "me"), default=0)
    refs = set(timeline_read.job_refs(timeline_read.extra_fields(said[after]["extra"])))
    return {int(r["ref"]) for r in rows if r["kind"] == "job" and r["at"] > before and int(r["ref"]) in refs}


def rewind(store, worker, tid, at=None, talk=None, job=None, ask=None):
    import dispatch
    t = dispatch.thread(store, int(tid))
    if not t:
        raise KeyError(tid)
    with oops.quiet(), store.lock, dispatch._lock:
        dispatch._trace_attach(store)   # 아직 스레드에 안 붙은 말이 나중에 붙으면 보관한 스레드를 다시 꺼내 놓는다
    # 말은 늦게 붙기도 하므로 붙은 때가 아니라 한 때로 줄을 세운다
    rows = [dict(r) for r in store.q("SELECT i.kind, i.ref, MIN(i.at, IFNULL(t.at, i.at)) AS at FROM thread_items i "
                                     "LEFT JOIN talk t ON i.kind='talk' AND t.id=i.ref WHERE i.thread=? ORDER BY 3, 2", (int(tid),))]
    point = None
    mine = talk is not None or ask is not None   # 내 말로 되감으면 그 말부터 옮긴다(그 말을 고쳐 다시 하게, 글은 text 로 돌려줌)
    if ask is not None and talk is None:   # 그 일을 만든 말이 스레드에 따로 있으면 그 말부터
        talk = next((r["ref"] for r in reversed(rows) if r["kind"] == "talk" and int(ask) in _made_by(store, int(r["ref"]), rows, r["at"])), None)
    if mine or job is not None:
        kind, ref = ("talk", talk) if talk is not None else ("job", ask if ask is not None else job)
        point = next((r["at"] for r in rows if r["kind"] == kind and int(r["ref"]) == int(ref)), None)
    elif at is not None:
        point = float(at)
    if point is None:
        raise ValueError("되돌아갈 말을 이 스레드에서 찾지 못했어요.")
    if mine:
        made = _made_by(store, int(talk), rows, point) if talk is not None else set()
        tail = [r for r in rows if r["at"] >= point - 1e-6 or r["kind"] == "job" and int(r["ref"]) in made]
    else:                  # 일·때로 되감으면 그 일까지는 남긴다
        tail = [r for r in rows if r["at"] > point + 1e-6]
    if not tail:
        return {"ok": True, "moved": 0, "undone": [], "kept": [], "stopped": [], "old_thread": None, "say": "그 말 뒤로는 아무것도 없어요."}
    moved_jobs = [int(r["ref"]) for r in tail if r["kind"] == "job"]
    stopped, undone, failed = [], [], []
    for jid in moved_jobs:
        j = store.job(jid) or {}
        if j.get("status") in ("planning", "queued", "running"):
            with oops.quiet():
                if worker.cancel(jid):
                    stopped.append(jid)
    if stopped:
        time.sleep(1.0)
    for jid in moved_jobs:
        with oops.quiet():
            import worksite
            st_ = worksite.status(jid)
            if any(s.get("rounds") for s in st_.get("sites") or []) or worksite.load(jid).get("plain") or worksite.load(jid).get("hub"):
                res = worksite.undo(jid)
                undone += res.get("done") or []
                failed += res.get("failed") or []
    # 그 앞에 시작해 뒤에도 이어진 일(이어 하기 차례가 뒤에 있음)
    kept = []
    for r in rows:
        if r["kind"] == "job" and r["at"] <= point and r not in tail:
            j = store.job(int(r["ref"])) or {}
            if float(j.get("finished") or 0) > point + 1:
                kept.append(int(r["ref"]))
    old = dispatch.new_thread(store, ("되돌리기 전 · " + (t.get("title") or ""))[:40], t.get("project"), t.get("cand"))   # words4-1211
    for r in tail:
        store.x("UPDATE thread_items SET thread=? WHERE kind=? AND ref=?", (old, r["kind"], int(r["ref"])))
    now = time.time()
    store.x("UPDATE threads SET archived_at=?, updated=? WHERE id=?", (now, now, old))
    store.x("UPDATE threads SET updated=? WHERE id=?", (now, int(tid)))
    with oops.quiet():
        tk = store.add_talk("hub", "여기로 되돌아왔어요. 그 뒤 차례 %d개는 보관한 스레드 '되돌리기 전'에 있어요." % len(tail))
        if isinstance(tk, int):
            dispatch.attach(store, "talk", tk, int(tid), at=(point - 0.001) if mine else point + 0.9)
    store.changed()
    parts = ["그 말 뒤 차례 %d개를 보관한 스레드로 옮겼어요." % len(tail)]
    if stopped:
        parts.append("도는 일 %d개는 멈췄어요." % len(stopped))
    if undone:
        parts.append("원본에 넣은 것 %d곳을 되돌렸어요." % len(undone))
    if failed:
        parts.append("되돌리지 못한 곳이 있어요: " + failed[0])
    if kept:
        parts.append("그 앞에 시작한 일 #%s 의 고친 것은 그대로예요(결과 화면에서 되돌릴 수 있어요)." % ", #".join(str(x) for x in kept[:3]))
    said = ""
    if mine:
        with oops.quiet():
            said = (store.q("SELECT text FROM talk WHERE id=?", (int(talk),))[0]["text"] if talk is not None else dispatch._ask_text((store.job(int(ask)) or {}).get("raw"))) or ""
    return {"ok": not failed, "moved": len(tail), "text": said, "undone": undone, "failed": failed, "kept": kept, "stopped": stopped,
            "old_thread": old, "say": " ".join(parts)}


# ------------------------------------------------------------ 354 저장하고 멈추기와 이어 하기
AGAIN = "멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘."
YOURS = ("user", "still", "broken")   # 사용자가 이어서 하기를 눌러야만 다시 움직인다. 나머지는 까닭이 풀리면 저절로
FREE = 5_000_000_000                  # 저장 공간이 모자라 멈춘 일은 이만큼 비면 잇는다
SAY = {   # 까닭, 이어서 하기를 누르면 되는 것(단추가 바로 곁에 있는 카드에서는 뺀다)
    "user": ("멈춰 뒀어요.", "이어서 하기를 누르면 하던 데서 이어 해요."),
    "still": ("이어 해도 자꾸 같은 데서 멈춰서 세워 뒀어요.", "이어서 하기를 누르면 다시 해 봐요."),
    "broken": ("세 번 멈췄는데 까닭을 찾지 못해 세워 뒀어요.", "이어서 하기를 누르면 다시 해 봐요."),
    "limit": ("{who} 사용 한도가 차서 쉬고 있어요. {when}쯤 저절로 이어 해요.",),
    "share": ("대화에 쓸 몫을 남겨 두려고 쉬고 있어요. {when}쯤 저절로 이어 해요.", "이어서 하기를 누르면 지금 해요."),
    "eyes": ("결과를 확인할 AI 의 사용 한도가 차서 쉬고 있어요. {when}쯤 저절로 이어 해요.",),
    "net": ("인터넷 연결을 기다리고 있어요. 이어지면 저절로 이어 해요.",),
    "login": ("Mac 에서 {who} 로그인을 해 주세요. 되면 저절로 이어 해요.",),
    "disk": ("Mac 의 저장 공간이 모자라 멈췄어요. 자리가 나면 저절로 이어 해요.",),
}
_peeking = set()   # 인터넷이 이어졌는지 지금 살피는 일


def of(j):
    """멈춰 둔 까닭 {why, at, until, who, engine}. 멈춰 있지 않으면 {}."""
    try:
        return json.loads((j or {}).get("hold") or "{}")
    except ValueError:
        return {}


def why(j, most=2):
    """왜 멈춰 있고 어떻게 다시 움직이는지 한 줄. 멈춰 있지 않으면 ""."""
    h = of(j)
    if not h:
        return ""
    import modelchoice
    return " ".join(SAY[h["why"]][:most]).format(who=h.get("who") or "AI", when=modelchoice.when_ko(h.get("until") or time.time()))


def yours(j):
    return of(j).get("why") in YOURS


def resting(store, jids):
    """남은 일이 모두 사용자가 이어서 하기를 눌러야 움직이는 것인가(state.paused_jobs 와 같은 기준). 큰 일은 미션으로 본다. 남은 일이 없으면 False."""
    left = [store.job(int(j)) for j in {j for j in jids if j}]
    kids = lambda j: _kids(store, j, True) + _kids(store, j, False) if j.get("kind") == "project" else []
    return bool(left) and all(yours(k) for j in left for k in kids(j) or [j])


def act(j, aid, label, path, **body):
    return {"id": aid, "label": label, "call": {"path": "/jobs/%d/%s" % (j["id"], path), "body": body}}


def line(j, rest=()):
    """멈춰 있는 일의 카드에 놓을 한 줄과 단추(onecard 의 lines 와 같은 꼴). 멈춰 있지 않으면 None. rest 는 저절로 풀리기를 기다리는 동안 둘 단추."""
    h = of(j)
    if not h:
        return None
    you = h["why"] in YOURS + ("login", "disk")
    acts = [dict(act(j, "resume", "이어서 하기", "resume"), main=you)] if you or h["why"] == "share" else list(rest)
    return {"id": "hold", "state": "held" if you and h["why"] != "user" else "off", "text": why(j, 1), "acts": acts}


def need(j):
    """plop 이 스스로 풀지 못해 세워 둔 일의 내 차례 카드. 사용자가 멈춘 것과 저절로 풀리는 것은 내 차례가 아니다."""
    if of(j).get("why") not in ("still", "broken"):
        return None
    got = line(j)
    return {"kind": "stuck", "text": got["text"], "acts": got["acts"], "ref": "job:%d" % j["id"], "step": "이어서 하기"}


def _swap(store, jid, was, now):
    """멈춤 표시를 본 그대로일 때만 바꾼다. 살피는 사이에 사용자가 멈추거나 그만둔 것을 덮지 않게."""
    with store.lock:
        hit = store.db.execute("UPDATE jobs SET hold=? WHERE id=? AND hold=?", (now, int(jid), was)).rowcount
    return bool(hit)


def hold(store, jid, why, until=None, **more):
    """하던 일을 세워 줄에 둔다. 하던 대화가 있으면 거기서 잇는다. 사용자가 멈춘 것은 다른 까닭이 덮지 않는다."""
    rec = {k: v for k, v in dict(more, why=why, at=time.time(), until=until).items() if v}
    with store.lock:
        j = store.job(int(jid))
        keep = j["hold"] if of(j).get("why") == "user" else json.dumps(rec, ensure_ascii=False)
        store.update_job(j["id"], status="queued", step=1, error=None, hold=keep, followup=j.get("followup") or (AGAIN if j.get("session_id") else None))


def parked(store, jid):
    """멈추라고 한 일의 실행이 끝났다: 하던 데서 이을 수 있게 줄에 세운다. 그사이 끝났거나 그만둔 일이면 멈춤 표시만 지운다."""
    j = store.job(int(jid))
    if not j or j["status"] != "running":
        if j and j["status"] != "queued":
            store.update_job(j["id"], hold=None)
        return
    put = dict(status="queued", step=1, error=None, followup=j.get("followup") or (AGAIN if j.get("session_id") else None))
    again = store.early_again(j.get("report"))
    if again:
        put["report"] = again
    store.update_job(j["id"], **put)


def held(worker, j):
    """줄 세우는 일꾼이 묻는다: 멈춰 둔 일이면 화면에 보일 까닭 한 줄, 시작해도 되면 ""."""
    h = of(j)
    if not h:
        return ""
    store, now = worker.store, time.time()
    if h["why"] not in YOURS:
        if j.get("effort") == "finish":
            import finish
            if finish.late(worker, j["id"]):
                return "말씀하신 때가 되어 지금 결과로 마쳐요"
        if _free(worker, j, h, now) and _swap(store, j["id"], j["hold"], None):
            store.note(j["id"], "이어서 해요.", quiet=True)
            return ""
    return why(j)


def _free(worker, j, h, now):
    """저절로 풀리는 까닭이 풀렸나."""
    if h["why"] == "disk":
        return shutil.disk_usage(worker.store.data_dir).free >= FREE
    if h["why"] == "login":
        import detect
        got = detect.state()
        if str(got["at"] or "") > time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(h["at"])) \
                and any(detect._engine_name(t["id"]) == h.get("engine") and t.get("state") == "ready" for t in got["tools"]):
            return True
        if now >= (h.get("until") or 0):       # 로그인했는지 5분마다 다시 본다
            _swap(worker.store, j["id"], j["hold"], json.dumps(dict(h, until=now + 300), ensure_ascii=False))
            detect.poke()
        return False
    if now < (h.get("until") or 0):
        return False
    if h["why"] != "net":
        return True
    if j["id"] not in _peeking:   # 닿는지 보는 데 몇 초가 걸린다. 다른 일이 시작하는 것을 막지 않게 옆에서
        _peeking.add(j["id"])
        threading.Thread(target=_peek, args=(worker, j["id"], j["hold"], h), daemon=True).start()
    return False


def _peek(worker, jid, was, h):
    import engines
    try:
        eng = engines.get(h.get("engine") or "")
        off = bool(eng and eng.offline())
        if _swap(worker.store, jid, was, json.dumps(dict(h, until=time.time() + 60), ensure_ascii=False) if off else None) and not off:
            worker.store.note(jid, "인터넷이 이어져서 하던 데서 이어 해요.", quiet=True)
            worker.store.changed()
            worker.wake.set()
    finally:
        _peeking.discard(jid)


def _kids(store, j, stopped):
    return [k for k in store.children(j["id"]) if k["status"] in ("queued", "running") and bool(k.get("hold")) == stopped]


def pause(store, worker, jid):
    """하던 것을 적어 두고 AI 를 끈다. 켜 둔 채 세우지 않으므로 plop 을 다시 켜도, 며칠 뒤에도 그 자리에서 이을 수 있다."""
    j = store.job(int(jid))
    if not j:
        raise KeyError(jid)
    if j.get("kind") == "project":
        kids = _kids(store, j, False)
        if not kids:
            raise ValueError("멈출 일이 없어요.")
        for k in kids:
            pause(store, worker, k["id"])
        return {"ok": True, "paused": True, "say": why(store.job(kids[0]["id"]))}
    if j["status"] not in ("queued", "running"):
        raise ValueError("하고 있거나 기다리는 일만 멈출 수 있어요.")
    store.update_job(j["id"], quiet=True, hold=json.dumps({"why": "user", "at": time.time()}))   # 먼저 적는다: 끄는 사이에 plop 이 꺼져도 멈춘 채로
    with worker.lock:
        a = worker.active.get(j["id"])
        if a is not None:
            worker.pauses.add(j["id"])
            a["cancel"] = True
    if a is not None:
        worker._kill(j["id"])
    elif j["status"] == "running":
        store.update_job(j["id"], hold=None)
        raise ValueError("지금 막 끝나고 있어요.")
    store.note(j["id"], "멈춰 뒀어요.", quiet=True)
    store.changed()
    return {"ok": True, "paused": True, "say": why(store.job(j["id"]))}


def resume(store, worker, jid):
    """사용자가 이어서 하기를 눌렀다: 줄 맨 앞에서 하던 데를 잇는다."""
    j = store.job(int(jid))
    if not j:
        raise KeyError(jid)
    if j.get("kind") == "project":
        for k in _kids(store, j, True):
            resume(store, worker, k["id"])
        return {"ok": True, "paused": False}
    if not j.get("hold"):
        return {"ok": True, "paused": False}
    import finish
    finish.pressed(store, j)
    with worker.lock:
        worker.resting.pop(j["id"], None)
    top = store.q("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')")[0]["m"]
    store.update_job(j["id"], quiet=True, hold=None, pos=(j["pos"] if top is None else top) - 1)
    store.note(j["id"], "이어서 해요.", quiet=True)
    store.changed()
    worker.wake.set()
    return {"ok": True, "paused": False}


# ------------------------------------------------------------ 361 모두 멈추기
def stopall_info(store):
    run = [r["id"] for r in store.q("SELECT id FROM jobs WHERE status='running'")]
    wait = [r["id"] for r in store.q("SELECT id FROM jobs WHERE status IN ('queued','planning')")]
    if run or wait:
        say = "하는 중 %d개%s를 그만두고 plop 을 꺼요." % (len(run), (" · 기다리는 %d개" % len(wait)) if wait else "")
    else:
        say = "하는 일이 없어요. 바로 꺼도 돼요."
    return {"running": len(run), "queued": len(wait), "ids": run + wait, "say": say}


def stop_all(store, worker):
    info = stopall_info(store)
    store.set("paused", True)
    n = 0
    for jid in info["ids"]:
        with oops.quiet():
            if worker.cancel(jid):
                n += 1
    store.changed()
    return {"ok": True, "stopped": n, "paused": True, "say": "%d개를 그만두고 일꾼을 멈췄어요." % n if n else "일꾼을 멈췄어요."}


# ------------------------------------------------------------ 336 로그인 카드
def login_cards(store, jid, text):
    n = 0
    for m in LOGIN_LINE.finditer(str(text or "")):
        url, what = m.group(1)[:500], (m.group(2) or "").strip()[:80]
        import choice
        aid, err = choice.create(store, jid, ("%s 에 로그인이 필요해요." % what) if what else "로그인이 필요해요.",
                                 [{"label": "Mac 에서 로그인 열기", "does": "Mac 화면에 로그인 페이지를 열어요. 로그인한 뒤 이어 하기를 눌러요."},
                                  {"label": "나중에", "does": "카드를 내리고 일은 여기서 멈춰 둬요."}], 0, None, True, via="login")
        if aid:
            choice._set_more(store, aid, login={"url": url, "what": what, "step": 1})
            n += 1
        if n >= 1:
            break
    return n


def _open_on_mac(url):
    if not re.match(r"^https?://[^\s\"'<>]+$", url or ""):
        return False
    try:
        subprocess.Popen(["/usr/bin/open", url], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return True
    except OSError:
        return False


# ------------------------------------------------------------ 373 미션 하나 바꾸기
def put_words(store, worker, j, text):
    """시작 전이거나 멈춰 둔 일에 바뀐 말을 넣는다. 사용자가 멈춰 둔 일이면 그 말대로 바로 이어 한다. → 알릴 말"""
    if j["status"] == "planning" or not j.get("session_id"):
        store.update_job(j["id"], quiet=True, body=(j.get("body") or j.get("raw") or "") + worker.AMEND_HEAD + text)
        say = "시작 전이라 지시에 바로 넣었어요."
    else:   # 하던 대화가 있는 일(멈춰 둔 것, 이어 하려고 선 것)은 처음 지시를 다시 읽지 않는다
        import shipgate
        was = j.get("followup") or ""
        was = "" if not was or was.startswith(shipgate.RESUME) else was.split("[바뀐 요청]\n", 1)[-1] + "\n\n"
        store.update_job(j["id"], quiet=True, followup=worker.AMEND_FOLLOW % (was + text))
        say = "이어 할 때 바뀐 말대로 할게요."
    if yours(j):
        resume(store, worker, j["id"])
        say = "말씀하신 대로 이어서 할게요."
    return say


def change(store, worker, jid, text):
    t = " ".join(str(text or "").split())[:2000]
    if len(t) < 2:
        raise ValueError("바꿀 말(text)이 비어 있어요.")
    j = store.job(int(jid))
    if not j:
        raise KeyError(jid)
    s = j.get("status")
    if s in ("planning", "queued"):
        how, say = "queued", put_words(store, worker, j, t)
    elif s == "running":
        with worker.lock:
            a = worker.active.get(j["id"])
            if a is None:
                raise ValueError("지금 막 끝나고 있어요. 끝난 뒤 이어 하기로 바꿔 주세요.")
            worker.amends[j["id"]] = (worker.amends[j["id"]] + "\n\n" + t) if j["id"] in worker.amends else t
            a["cancel"] = True
        worker._kill(j["id"])
        how, say = "running", "하던 것을 멈추고, 멈춘 자리에서 바뀐 말대로 이어 해요."
    elif s == "done":
        worker._requeue_amended(j["id"], t, from_done=True)
        how, say = "done", "끝난 일이라 바뀐 말로 이어서 다시 해요."
    else:
        raise ValueError("멈춘 일은 다시 하기로 시작해 주세요.")
    store.note(j["id"], "바꿔 달라는 말: " + t[:200], quiet=True)
    with oops.quiet():   # 하신 말이 스레드에서 사라지지 않게
        import dispatch
        tid = dispatch.mapped(store, "job", j["id"])
        if tid:
            me = store.add_talk("me", t)
            dispatch.attach(store, "talk", me, tid)
            dispatch.attach(store, "talk", store.add_talk("hub", say, extra={"reply_to": me}), tid)
    store.changed()
    return {"ok": True, "how": how, "say": say}


# ------------------------------------------------------------ 385 나중에·알아서
def later(store, tid, until):
    import dispatch
    dispatch.ensure(store)
    if not dispatch.thread(store, int(tid)):
        raise KeyError(tid)
    ts = None
    if isinstance(until, (int, float)) and not isinstance(until, bool):
        ts = float(until)
    elif isinstance(until, str) and until.strip():
        from datetime import datetime
        got = when.read(until.strip()[:80], datetime.now())
        if not got:
            raise ValueError("언제(until)를 알아듣지 못했어요. \"내일 아침\", \"오후 3시\"처럼 적어 주세요.")
        ts = got["next"].timestamp()
    if ts is not None and ts <= time.time():
        raise ValueError("지난 때로는 미룰 수 없어요.")
    store.x("UPDATE threads SET later_until=? WHERE id=?", (ts, int(tid)))
    store.changed()
    if ts is None:
        return {"ok": True, "later": None, "say": "다시 내 차례에 올렸어요."}
    from datetime import datetime
    return {"ok": True, "later": ts, "say": "%s에 다시 보여 드릴게요." % re.sub(r"\([^)]*\)", "", when.say_time(datetime.fromtimestamp(ts), datetime.now())),
            "undo": {"path": "/threads/%d/later" % int(tid), "body": {"until": None}}}


def auto_answer(store, worker, tid):
    import choice
    rows = store.q("SELECT a.id FROM asks a JOIN thread_items i ON i.kind='job' AND i.ref=a.job_id WHERE i.thread=? AND a.status='pending' AND a.kind=?",
                   (int(tid), choice.KIND))
    done = []
    for r in rows:
        a = store.ask(int(r["id"])) or {}
        try:
            rec = int((json.loads(a.get("more") or "{}") or {}).get("rec", 0))
        except (ValueError, TypeError):
            rec = 0
        if choice.answer(store, r["id"], pick=rec, by="auto") is not None:
            done.append(int(r["id"]))
            with oops.quiet():
                choice.carry_on(store, worker, r["id"])
    left = store.q("SELECT COUNT(*) c FROM asks a JOIN thread_items i ON i.kind='job' AND i.ref=a.job_id WHERE i.thread=? AND a.status='pending'",
                   (int(tid),))[0]["c"]
    store.changed()
    say = ("고르는 카드 %d개를 추천대로 골랐어요." % len(done)) if done else "추천대로 고를 카드가 없어요."
    if left:
        say += " 허락이 필요한 카드 %d개는 직접 봐 주세요." % left
    return {"ok": True, "answered": done, "left": left, "say": say}


def install(srv):
    import choice
    store, worker, Bad = srv.STORE, srv.WORKER, srv.Bad

    def state_plus(out, *a, **k):
        rows = [r["id"] for r in store.q("SELECT id, hold FROM jobs WHERE status='queued' AND hold IS NOT NULL ORDER BY id") if yours(dict(r))]
        if isinstance(out, dict):
            out["paused_jobs"] = rows   # 없을 때도 빈 목록으로: 다른 데서 이어서 하기를 누른 것을 화면이 알게
        return out
    hooks.post(store, "state", state_plus, by="jobctl")

    def finish_job(_out, jid, summary, path, result_text=None, *a, **k):
        with oops.quiet():
            if result_text and "로그인" in result_text and login_cards(store, jid, result_text):
                store.changed()
    hooks.post(store, "finish_job", finish_job, by="jobctl")

    # 329 나눠 받기 + 332 되감기: 줄 하나 GET 을 바깥에서 감쌈
    for i, r in enumerate(srv.ROUTES):
        if r[0] == r"/threads/(\d+)" and r[1] == "GET":
            orig = r[2]

            def thread_get(h, qs, tid, _o=orig):
                out = _o(h, qs, tid)
                lim, bef = (qs.get("limit") or [None])[0], (qs.get("before") or [None])[0]
                if isinstance(out, dict) and isinstance(out.get("items"), list) and (lim is not None or bef is not None):
                    out["items"], pg = page(out["items"], lim, bef)
                    out["page"] = pg
                return out
            srv.ROUTES[i] = (r[0], r[1], thread_get)
            break

    # 334 답에 첨부 · 336 로그인 카드 누름
    for i, r in enumerate(srv.ROUTES):
        if r[0] == r"/ask/(\d+)" and r[1] == "POST":
            orig_ask = r[2]

            def ask_post(h, qs, aid, _o=orig_ask):
                d = h.body()
                if isinstance(d.get("files"), list) and d["files"]:
                    att = srv.save_files(d.pop("files"), srv.worker_mod.WORK_DIR)
                    if att:
                        if isinstance(d.get("text"), str) and d["text"].strip():
                            d["text"] = d["text"] + att
                        else:
                            d["note"] = (d.get("note") if isinstance(d.get("note"), str) else "") + att
                h.body = lambda *a_, **k_: d
                a = store.ask(int(aid)) or {}
                lg = None
                try:
                    lg = (json.loads(a.get("more") or "{}") or {}).get("login") if a.get("kind") == choice.KIND else None
                except ValueError:
                    lg = None
                pick = d.get("pick") if not isinstance(d.get("pick"), bool) else None
                if lg and lg.get("step") == 1 and (pick == 0 or (pick is None and d.get("allow") is True)):
                    choice._set_more(store, aid, carried=time.time())   # 여는 것만: 아직 이어 하지 않음
                    out = _o(h, qs, aid)
                    opened = _open_on_mac(lg.get("url"))
                    aid2, _ = choice.create(store, a.get("job_id"), "로그인했으면 이어 할까요?",
                                            [{"label": "로그인했어요 · 이어 하기", "does": "멈춘 데서 일을 이어 가요."},
                                             {"label": "그만두기", "does": "이 일은 여기서 끝내요."}], 0, None, True, via="login")
                    if aid2:
                        choice._set_more(store, aid2, login=dict(lg, step=2))
                    store.changed()
                    return dict(out if isinstance(out, dict) else {}, opened=opened, next=aid2)
                return _o(h, qs, aid)
            srv.ROUTES[i] = (r[0], r[1], ask_post)
            break

    def g(fn):
        def r(h, qs, *a):
            try:
                return fn(h, qs, *a)
            except KeyError:
                raise Bad(404, "찾지 못했어요.")
            except ValueError as e:
                raise Bad(400, str(e))
        return r

    def r_rewind(h, qs, tid, job=None):
        d = h.body() or {}
        if not d and job:   # 깔려 있는 앱은 단추의 body 에서 참·거짓만 싣고, 주소의 물음표는 글자로 바꾼다
            d = {"job": job}
        return rewind(store, worker, int(tid), **{k: d.get(k) for k in ("at", "talk", "job", "ask")})

    srv.ROUTES += [
        (r"/jobs/(\d+)/change", "POST", g(lambda h, qs, j: change(store, worker, int(j), h.body().get("text")))),
        (r"/threads/(\d+)/later", "POST", g(lambda h, qs, t: later(store, int(t), h.body().get("until")))),
        (r"/threads/(\d+)/auto", "POST", g(lambda h, qs, t: auto_answer(store, worker, int(t)))),
        (r"/threads/(\d+)/rewind(?:/(\d+))?", "POST", g(r_rewind)),
        (r"/jobs/(\d+)/pause", "POST", g(lambda h, qs, j: (h.body(), pause(store, worker, j))[1])),
        (r"/jobs/(\d+)/resume", "POST", g(lambda h, qs, j: (h.body(), resume(store, worker, j))[1])),
        (r"/worker/stopall", "GET", lambda h, qs, *a: stopall_info(store)),
    ]
    return True
