# -*- coding: utf-8 -*-
"""jobctl-1211 줄·일 다루기 (대조 2차 329·332·625·334·336·354·361).

329 GET /threads/N?limit=30&before=<at>  → 그 줄의 차례를 최근 것부터 limit 개만(before 보다 앞선 것). 더 있으면 more:true·oldest_at.
    칸을 안 주면 예전 그대로(전부).
332·625 POST /threads/N/rewind {at: 그 말의 at | talk: 말 번호 | job: 일 번호}
    → 그 말 뒤의 차례를 새 줄("되돌리기 전 · 제목", 보관한 줄)로 옮기고, 옮긴 일 중 도는 것은 멈추고 원본에 넣은 것은 되돌린다
      (worksite undo). 그 앞에 시작해 뒤까지 이어진 일의 고친 것은 그대로 두고 알려 준다. → {ok, moved, text(말로 되감으면 그 말 글: 작성칸에 다시 넣기), undone, kept, stopped, old_thread, say}
    그다음 같은 줄에 새로 말하면 거기서 다시 이어진다(옮긴 차례는 맥락에 안 들어감).
334 POST /ask/N 에 files(맡기기와 같은 꼴)를 붙이면 답 글에 [첨부]로 이어 붙인다. 추천 답 표시는 고르는 카드(choice)의 rec 그대로.
336 일 AI 결과 끝 줄 "로그인: <주소> | 무엇에" → 내 차례 카드 "로그인이 필요해요"(Mac 에서 열기 · 나중에).
    'Mac 에서 열기'를 누르면 Mac 에 그 주소를 열고 "로그인했어요 · 이어 하기" 카드를 다시 낸다. 그걸 누르면 일이 이어진다.
354 POST /jobs/N/pause · /jobs/N/resume → 도는 AI 를 잠시 멈추기(SIGSTOP)·이어 하기(SIGCONT). 2시간 지나면 저절로 이어 함.
    state.paused_jobs [번호]. 멈춘 일을 취소하면 먼저 깨워서 끈다(worker.cancel).
373 POST /jobs/N/change {text} → 미션(하위 일) 하나만 바꾸기: 시작 전이면 지시문에 덧붙이고, 하는 중이면 멈춘 자리에서 바뀐 말로
    이어 하고(worker.amends), 끝났으면 이어 하기로 다시 줄에 선다. 멈추기만은 /jobs/N/pause·cancel.
385 POST /threads/N/later {until: "내일 아침"|epoch|null} → 내 차례 카드를 그때까지 내림(/inbox 의 later 로), null 이면 다시
    POST /threads/N/auto → 그 줄의 고르는 카드를 모두 추천대로 답함(허락 카드는 건드리지 않음) → {answered, left, say}
361 GET /worker/stopall → {running, queued, say}  POST /worker {action:"stop_all"} → 도는 일·기다리는 일 모두 그만두고 일꾼 멈춤
    (Mac 앱 "모두 멈추고 plop 끄기"가 이걸 부른 뒤 launchctl 로 끔).
"""
from __future__ import annotations
import oops  # c1-1210
import json, os, re, signal, subprocess, threading, time

PAUSE_MAX = 2 * 3600
LOGIN_LINE = re.compile(r"^\s*로그인\s*[:：]\s*(https?://\S+)\s*(?:\|\s*(.+))?$", re.M)
_lock = threading.Lock()
PAUSED = {}   # jid → {at, pid}
ST = {"store": None, "worker": None}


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
        try:
            b = float(before)
            xs = [x for x in xs if float(x.get("at") or 0) < b]
        except (TypeError, ValueError):
            pass
    more = len(xs) > lim
    xs = xs[-lim:]
    return xs, {"more": more, "oldest_at": (xs[0].get("at") if xs else None), "limit": lim}


# ------------------------------------------------------------ 332 되감기
def rewind(store, worker, tid, at=None, talk=None, job=None):
    import dispatch
    t = dispatch.thread(store, int(tid))
    if not t:
        raise KeyError(tid)
    rows = [dict(r) for r in store.q("SELECT kind, ref, at FROM thread_items WHERE thread=? ORDER BY at, ref", (int(tid),))]
    point = None
    if talk is not None:
        point = next((r["at"] for r in rows if r["kind"] == "talk" and int(r["ref"]) == int(talk)), None)
    elif job is not None:
        point = next((r["at"] for r in rows if r["kind"] == "job" and int(r["ref"]) == int(job)), None)
    elif at is not None:
        point = float(at)
    if point is None:
        raise ValueError("되돌아갈 말을 이 줄에서 찾지 못했어요.")
    if talk is not None:   # 말로 되감으면 그 말부터 옮긴다(그 말을 고쳐 다시 하게, 글은 text 로 돌려줌)
        tail = [r for r in rows if r["at"] >= point - 1e-6]
    else:                  # 일·때로 되감으면 그 일까지는 남긴다
        tail = [r for r in rows if r["at"] > point + 1e-6]
    if not tail:
        return {"ok": True, "moved": 0, "undone": [], "kept": [], "stopped": [], "old_thread": None, "say": "그 말 뒤로는 아무것도 없어요."}
    moved_jobs = [int(r["ref"]) for r in tail if r["kind"] == "job"]
    stopped, undone, failed = [], [], []
    for jid in moved_jobs:
        j = store.job(jid) or {}
        if j.get("status") in ("planning", "queued", "running"):
            try:
                if worker.cancel(jid):
                    stopped.append(jid)
            except Exception as _oops_e:
                oops.note(_oops_e)
    if stopped:
        time.sleep(1.0)
    for jid in moved_jobs:
        try:
            import worksite
            st_ = worksite.status(jid)
            if any(s.get("rounds") for s in st_.get("sites") or []) or worksite.load(jid).get("plain") or worksite.load(jid).get("hub"):
                res = worksite.undo(jid)
                undone += res.get("done") or []
                failed += res.get("failed") or []
        except Exception as _oops_e:
            oops.note(_oops_e)
    # 그 앞에 시작해 뒤에도 이어진 일(이어 하기 차례가 뒤에 있음)
    kept = []
    for r in rows:
        if r["kind"] == "job" and r["at"] <= point:
            j = store.job(int(r["ref"])) or {}
            if float(j.get("finished") or 0) > point + 1:
                kept.append(int(r["ref"]))
    old = dispatch.new_thread(store, ("되돌리기 전 · " + (t.get("title") or ""))[:40], t.get("project"), t.get("cand"))   # words4-1211
    for r in tail:
        store.x("UPDATE thread_items SET thread=? WHERE kind=? AND ref=?", (old, r["kind"], int(r["ref"])))
    now = time.time()
    store.x("UPDATE threads SET archived_at=?, updated=? WHERE id=?", (now, now, old))
    store.x("UPDATE threads SET updated=? WHERE id=?", (now, int(tid)))
    try:
        tk = store.add_talk("hub", "여기로 되돌아왔어요. 그 뒤 차례 %d개는 보관한 줄의 '되돌리기 전'에 있어요." % len(tail))
        if isinstance(tk, int):
            dispatch.attach(store, "talk", tk, int(tid), at=(point - 0.001) if talk is not None else point + 0.9)
    except Exception as _oops_e:
        oops.note(_oops_e)
    store.changed()
    parts = ["그 말 뒤 차례 %d개를 보관한 줄로 옮겼어요." % len(tail)]
    if stopped:
        parts.append("도는 일 %d개는 멈췄어요." % len(stopped))
    if undone:
        parts.append("원본에 넣은 것 %d곳을 되돌렸어요." % len(undone))
    if failed:
        parts.append("되돌리지 못한 곳이 있어요: " + failed[0])
    if kept:
        parts.append("그 앞에 시작한 일 #%s 의 고친 것은 그대로예요(결과 화면에서 되돌릴 수 있어요)." % ", #".join(str(x) for x in kept[:3]))
    said = ""
    if talk is not None:
        try:
            said = (store.q("SELECT text FROM talk WHERE id=?", (int(talk),)) or [{}])[0]["text"] or ""
        except Exception as _oops_e:
            oops.note(_oops_e)
    return {"ok": not failed, "moved": len(tail), "text": said, "undone": undone, "failed": failed, "kept": kept, "stopped": stopped,
            "old_thread": old, "say": " ".join(parts)}


# ------------------------------------------------------------ 354 잠시 멈추기
def _pgid_of(worker, jid):
    with worker.lock:
        a = worker.active.get(int(jid))
        run = a.get("run") if a else None
    if run is None:
        return None
    pid = (getattr(getattr(run, "p", None), "pid", None) or getattr(run, "pid", None)
           or getattr(getattr(run, "live", None), "pid", None))   # 12-18 파일로 띄운 실행(runlive, 보통 일은 다 이쪽)은 live.pid: 이게 없어 멈추기가 늘 '멈출 실행이 없어요'였다
    if not pid:
        return None
    try:
        g = os.getpgid(int(pid))
    except OSError:
        return None
    if g == os.getpgid(0) or g <= 1:   # plop 자신의 무리면 절대 보내지 않음
        return None
    return g


def pause(store, worker, jid):
    jid = int(jid)
    j = store.job(jid) or {}
    if j.get("status") != "running":
        raise ValueError("도는 일만 잠시 멈출 수 있어요.")
    g = _pgid_of(worker, jid)
    if g is None:
        raise ValueError("이 일은 지금 멈출 수 있는 실행이 없어요(기다리는 중이거나 대화형 실행).")
    os.killpg(g, signal.SIGSTOP)
    with _lock:
        PAUSED[jid] = {"at": time.time(), "pgid": g}
    _persist(store)
    store.note(jid, "잠시 멈췄어요.", quiet=True)
    store.changed()
    return {"ok": True, "paused": True, "until": int(time.time() + PAUSE_MAX)}


def resume(store, jid, why=None):
    jid = int(jid)
    with _lock:
        p = PAUSED.pop(jid, None)
    if not p:
        return {"ok": True, "paused": False}
    _persist(store)
    try:
        os.killpg(p["pgid"], signal.SIGCONT)
    except OSError:
        pass
    store.note(jid, why or "다시 이어 해요.", quiet=True)
    store.changed()
    return {"ok": True, "paused": False}


def release(jid):
    """worker.cancel 이 부른다: 멈춰 둔 일이면 먼저 깨운다(멈춘 채로는 끄는 신호가 안 닿음)."""
    with _lock:
        p = PAUSED.pop(int(jid), None)
    if p:
        _persist(ST["store"])
        try:
            os.killpg(p["pgid"], signal.SIGCONT)
        except OSError:
            pass


_KV = "jobctl:paused"


def _persist(store):
    """멈춤 목록을 DB 에도 적는다: plop 이 다시 켜져도 멈춘 AI 를 잊지 않게(12-17 점검 중간)."""
    if not store:
        return
    with _lock:
        snap = {str(k): v for k, v in PAUSED.items()}
    try:
        store.set(_KV, snap)
    except Exception as _oops_e:
        oops.note(_oops_e)


def _restore(store):
    """켤 때: 적어 둔 멈춤 가운데 일이 아직 돌고 그 무리가 살아 있는 것은 멈춤으로 되살린다(2시간 뒤 저절로 이어 함)."""
    try:
        saved = store.get(_KV) or {}
    except Exception as _oops_e:
        oops.note(_oops_e)
        return
    for k, p in saved.items():
        try:
            jid, g = int(k), int(p["pgid"])
            os.killpg(g, 0)
        except (ValueError, KeyError, TypeError, OSError):
            continue
        if (store.job(jid) or {}).get("status") == "running" and g != os.getpgid(0) and g > 1:
            with _lock:
                PAUSED[jid] = {"at": float(p.get("at") or time.time()), "pgid": g}
    _persist(store)


def _sweep():
    while True:
        time.sleep(60)
        try:
            st = ST["store"]
            for jid, p in list(PAUSED.items()):
                j = st.job(jid) if st else None
                if not j or j.get("status") != "running":
                    release(jid)
                elif time.time() - p["at"] > PAUSE_MAX:
                    resume(st, jid, "2시간 지나 저절로 이어 해요.")
        except Exception as _oops_e:
            oops.note(_oops_e)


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
        try:
            if worker.cancel(jid):
                n += 1
        except Exception as _oops_e:
            oops.note(_oops_e)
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
def change(store, worker, jid, text):
    t = " ".join(str(text or "").split())[:2000]
    if len(t) < 2:
        raise ValueError("바꿀 말(text)이 비어 있어요.")
    j = store.job(int(jid))
    if not j:
        raise KeyError(jid)
    s = j.get("status")
    if s in ("planning", "queued"):
        store.update_job(j["id"], quiet=True, body=(j.get("body") or j.get("raw") or "") + worker.AMEND_HEAD + t)
        how, say = "queued", "시작 전이라 지시에 바로 넣었어요."
    elif s == "running":
        release(j["id"])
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
        import when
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
    import when
    from datetime import datetime
    return {"ok": True, "later": ts, "say": "%s에 다시 보여 드릴게요." % when.say_time(datetime.fromtimestamp(ts), datetime.now())}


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
            try:
                choice.carry_on(store, worker, r["id"])
            except Exception as _oops_e:
                oops.note(_oops_e)
    left = store.q("SELECT COUNT(*) c FROM asks a JOIN thread_items i ON i.kind='job' AND i.ref=a.job_id WHERE i.thread=? AND a.status='pending'",
                   (int(tid),))[0]["c"]
    store.changed()
    say = ("고르는 카드 %d개를 추천대로 골랐어요." % len(done)) if done else "추천대로 고를 카드가 없어요."
    if left:
        say += " 허락이 필요한 카드 %d개는 직접 봐 주세요." % left
    return {"ok": True, "answered": done, "left": left, "say": say}


def install(srv):
    import hooks, choice
    store, worker, Bad = srv.STORE, srv.WORKER, srv.Bad
    ST.update(store=store, worker=worker)
    _restore(store)
    threading.Thread(target=_sweep, daemon=True, name="jobctl-sweep").start()

    def state_plus(out, *a, **k):
        if isinstance(out, dict) and PAUSED:
            out["paused_jobs"] = sorted(PAUSED)
        return out
    hooks.post(store, "state", state_plus, by="jobctl")

    def finish_job(_out, jid, summary, path, result_text=None, *a, **k):
        try:
            if result_text and "로그인" in result_text and login_cards(store, jid, result_text):
                store.changed()
        except Exception as _oops_e:
            oops.note(_oops_e)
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

    def r_rewind(h, qs, tid):
        d = h.body() or {}
        return rewind(store, worker, int(tid), at=d.get("at"), talk=d.get("talk"), job=d.get("job"))

    srv.ROUTES += [
        (r"/jobs/(\d+)/change", "POST", g(lambda h, qs, j: change(store, worker, int(j), h.body().get("text")))),
        (r"/threads/(\d+)/later", "POST", g(lambda h, qs, t: later(store, int(t), h.body().get("until")))),
        (r"/threads/(\d+)/auto", "POST", g(lambda h, qs, t: auto_answer(store, worker, int(t)))),
        (r"/threads/(\d+)/rewind", "POST", g(r_rewind)),
        (r"/jobs/(\d+)/pause", "POST", g(lambda h, qs, j: (h.body(), pause(store, worker, j))[1])),
        (r"/jobs/(\d+)/resume", "POST", g(lambda h, qs, j: (h.body(), resume(store, j))[1])),
        (r"/worker/stopall", "GET", lambda h, qs, *a: stopall_info(store)),
    ]
    return True
