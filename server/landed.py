# -*- coding: utf-8 -*-
"""원본에 들어갔나 (merge-1223): 고친 것이 원본에 들어갔는지 결과 카드에 한 줄로 말하고,
못 들어갔으면 plop 이 먼저 풀어 보고, 정할 것만 까닭과 함께 내 차례로 올린다.

  line_of(jid, running)  결과 카드의 한 줄  {"id": "merge", "state": in·held·run·off, "text", "line"?, "acts"} 또는 None
  line_for(store, j)     그 한 줄을 나눠 시킨 일까지 모아서. 큰 일을 나누면 고친 자리는 나눈 일마다 따로 있다
  need_of(store, ids)    내 차례 카드(flow 가 turncard.leftover 를 거쳐 부른다)
  settle(store)          사람이 정할 것이 없어진 자리를 저절로 넣거나 정리한다(뒤에서 1분마다. 원본이 그대로면 다시 해 보지 않는다)

합치기·되돌리기 자체는 worksite 가 한다. 여기는 까닭을 말로 바꾸고, 그 까닭에 실제로 되는 단추만 고른다.

주소
  POST /site/N/both   둘 다 살려 합치기: 지금 다시 합쳐 보고, 같은 곳이 겹치면 그 일의 AI 가 이어서 푼다
  POST /site/N/more   검토에서 안 된 것을 마저 고치게 한다
"""
import os
import re
import threading
import time

import once
import oops
import worksite

BUSY = ("planning", "queued", "running")
KEEP = worksite.KEEP_HELD
BUSY_WAIT = 3600         # 원본에서 다른 합치기가 도는 동안은 이만큼 기다렸다가 말한다
TICK = 60
RETRY = 1800             # 원본이 그대로여도 이만큼 지나면 한 번 더 본다
_OLD = (("review", r"검토에서 안 된"), ("torn", r"겹침 표시"), ("clash", r"겹침을 두 번|같은 곳을 먼저"), ("dirty", r"저장 안 한"), ("start", r"에서 시작한 자리"), ("loose", r"가지 없이"),
        ("dirty", r"다른 가지\("), ("nobase", r"합칠 가지"), ("gone", r"없어졌어요"), ("race", r"경주"))   # code 를 적기 전 기록의 글 → 까닭 이름

# 까닭 이름 → (제목, 까닭 한 줄, 단추들. 첫째가 으뜸)
NOT_YET = "원본에 아직 못 합쳤어요"
WHY = {
    "clash": (NOT_YET, "다른 작업도 같은 곳을 바꿨어요.", ("both", "drop")),
    "dirty": (NOT_YET, "원본에 저장하지 않은 바뀜이 같은 곳에 있어요.", ("both", "drop")),
    "review": ("원본에 아직 안 합쳤어요", "검토에서 안 된 것이 있어요.", ("more", "drop", "force")),
    "start": ("원본에 넣을까요?", "예전 판에서 시작한 일이라 저절로 넣지 않았어요.", ("put", "drop")),
    "loose": (NOT_YET, "원본 폴더가 어느 가지에도 있지 않아요.", ("put", "drop")),
    "nobase": (NOT_YET, "합칠 가지가 없어졌어요.", ("put", "drop")),
    "busy": (NOT_YET, "원본 폴더에서 하던 합치기가 아직 안 끝났어요.", ("again", "drop")),
    "gone": (NOT_YET, "원본 폴더가 없어졌어요.", ("drop",)),
    "lost": (NOT_YET, "고친 것이 든 가지를 찾지 못했어요.", ("drop",)),
    "torn": (NOT_YET, "겹친 곳을 풀다 만 파일이 있어요.", ("more", "drop", "force")),
    "inner": (NOT_YET, "안에 따로 만든 저장소가 있어서 그 속은 담기지 않아요.", ("more", "drop", "force")),
    "unkept": (NOT_YET, "고친 것을 Git에 담지 못했어요.", ("more", "drop")),
    "other": (NOT_YET, "Git이 합치기를 거절했어요.", ("again", "drop")),
    "last": ("원본에 아직 안 넣었어요", "아래 카드에서 누르시면 들어가요.", ()),                  # super-end-1225 카드(lastask)가 따로 여쭌다
    "kept": ("원본에 아직 안 넣었어요", "마지막 확인에서 빼 두었어요.", ("put", "drop")),
}
ACTS = {"both": ("둘 다 살려 합치기", "both", {}), "more": ("마저 고치기", "more", {}), "put": ("원본에 넣기", "merge", {}),
        "again": ("다시 합치기", "merge", {}), "force": ("그래도 합치기", "merge", {}), "drop": ("버리기", "drop", {}),
        "undo": ("되돌리기", "undo", {}), "redo": ("다시 합치기", "redo", {}), "back": ("되살리기", "drop", {"undo": True})}


FILE_LINE = {"clash": "다른 작업도 %s의 같은 곳을 바꿨어요.", "dirty": "원본의 %s에 저장하지 않은 바뀜이 있어요.",
             "torn": "%s에 겹침 표시가 남아 있어요.", "inner": "%s 안에 따로 만든 저장소가 있어요."}


def _act(jid, name):
    label, what, body = ACTS[name]
    return {"id": name, "label": label, "call": {"path": "/site/%d/%s" % (int(jid), what), "body": dict(body)}}


# ------------------------------------------------------------ 자리 기록 읽기
def code_of(s):
    why = str(s.get("why") or "")
    return s.get("code") or next((name for name, pat in _OLD if re.search(pat, why)), "other")


def _file_line(code, s):
    """겹친 파일을 알면 이름까지 말한다."""
    files, say = [os.path.basename(x) for x in s.get("stuck") or []], FILE_LINE.get(code)
    if not files or not say:
        return ""
    return say % (files[0] + (" 밖에 %d개" % (len(files) - 1) if len(files) > 1 else ""))


def _review_line(jid):
    """직접 돌려 본 검토에서 안 된 첫 가지."""
    import verify
    last = verify.load(worksite.data_dir(), jid).get("last") or {}
    bad = next((c["criterion"] for c in last.get("checks") or [] if c.get("result") == "안 됨" and c.get("criterion")), "")
    return "검토에서 안 된 것: %s" % " ".join(bad.split())[:80] if bad else ""


def _where(s):
    rows = ["폴더: %s" % s["name"], "가지: %s → %s" % (s["branch"], s.get("base_branch") or "아직 없음")]
    if s.get("from"):
        rows.append("시작한 곳: %s" % s["from"])
    if s.get("stuck"):
        rows.append("겹친 파일: %s" % ", ".join(s["stuck"][:8]))
    return "\n".join(rows)


def _look(jid):
    rec = worksite.load(jid)
    sites, plop = [s for s in rec["sites"] if s.get("kind", "git") == "git"], rec.get("hub") or []
    held = next((s for s in sites if s.get("state") == "held" and code_of(s) != "race" or s.get("state") == "open" and s.get("joining")), None)
    if held:   # run: AI 가 이어서 풀고 있다. 그 일이 멈추면 다시 사람 차례다
        code = code_of(held)
        return {"state": "held" if held["state"] == "held" else "run", "code": code, "at": float(held.get("joining") or held.get("held_at") or 0), "detail": _where(held),
                "line": (_review_line(jid) if code == "review" else _file_line(code, held)) or WHY[code][1]}
    if rec.get("plop_held"):
        return {"state": "held", "code": "review", "at": float(rec["plop_held"].get("at") or 0), "detail": "", "line": _review_line(jid) or WHY["review"][1]}
    states = {s.get("state") for s in sites} | {{"merged": "merged", "undone": "undone"}.get(h.get("state"), "") for h in plop}
    if "merged" in states:
        live = any(not r.get("reverted") for s in sites for r in s.get("rounds") or []) or any(h.get("state") == "merged" for h in plop)
        return {"state": "in", "acts": ("undo",) if live else ()}
    if "undone" in states:
        return {"state": "off", "text": "되돌렸어요. 원본은 그대로예요", "acts": ("redo",)}
    if "dropped" in states or rec.get("plop_dropped"):
        back = rec.get("plop_dropped") or any(s.get("state") == "dropped" and not s.get("branch_gone") for s in sites)
        return {"state": "off", "text": "버렸어요. 원본은 그대로예요", "acts": ("back",) if back else ()}
    if rec.get("plop_off"):
        return {"state": "off", "text": "원본에는 안 들어갔어요", "acts": ()}
    return None


_seen = once.Once(600)


def look(jid):
    """자리 기록 하나 → 지금 모습. 파일이 그대로면 다시 읽지 않는다."""
    p = worksite.rec_path(jid)
    try:
        st = os.stat(p)
    except OSError:
        return None
    return _seen((p, st.st_mtime_ns, st.st_size), lambda: _look(int(jid)))


# ------------------------------------------------------------ 결과 카드의 한 줄, 내 차례 카드
def line_of(jid, running=False):
    v = look(jid)
    if not v:
        return None
    if v["state"] in ("held", "run"):
        if running:
            return {"id": "merge", "state": "run", "text": "원본에 합치고 있어요", "acts": []} if v["state"] == "run" else None
        title, _, acts = WHY[v["code"]]
        return {"id": "merge", "state": "held", "text": title, "line": v["line"], "acts": [_act(jid, a) for a in acts]}
    return {"id": "merge", "state": v["state"], "text": v.get("text") or "원본에 들어갔어요",
            "acts": [] if running else [_act(jid, a) for a in v["acts"]]}   # 이어서 고치는 동안에는 되돌리지 않는다


def pieces(store, j):
    """이 일과 나눠 시킨 일들의 번호."""
    if j.get("kind") != "project":
        return [j["id"]]
    return [j["id"]] + [r["id"] for r in store.q("SELECT id FROM jobs WHERE parent=? AND kind='mission' ORDER BY id", (j["id"],))]


def line_for(store, j, running=False, need=""):
    """결과 카드의 한 줄. 정할 것이 남은 일을 먼저 말하고, 여럿이 들어갔으면 한 번에 되돌린다. need(지금 떠 있는 내 차례 카드)가 말하는 것은 되풀이하지 않는다."""
    ids = pieces(store, j)
    got = [(i, v) for i in ids for v in (look(i),) if v]
    if not got or need in ["site:%d" % i for i in ids]:
        return None
    i, v = min(got, key=lambda x: ("held", "run", "in", "off").index(x[1]["state"]))
    line = line_of(i, running or i != j["id"] and (store.job(i) or {}).get("status") in BUSY)
    if line and line["acts"] and v.get("acts") in (("undo",), ("redo",)) and sum(x.get("acts") == v["acts"] for _, x in got) > 1:
        line["acts"] = [_act(j["id"], v["acts"][0])]
    return line


def need_of(store, ids):
    """이 스레드의 일(나눠 시킨 일까지) 가운데 사람이 정해야 원본에 들어가는 것(가장 나중 것) → 카드 또는 None."""
    now, held = time.time(), held_jobs()
    for i in reversed(ids):
        v = i in held and look(i)
        if not v or v["state"] not in ("held", "run") or now - v["at"] > KEEP or v["code"] == "busy" and now - v["at"] < BUSY_WAIT:
            continue
        if (store.job(i) or {}).get("status") in BUSY:   # 나눠 시킨 일을 이어서 풀고 있다
            continue
        title, _, acts = WHY[v["code"]]
        if not acts or v["code"] == "kept":   # 마지막 확인 카드가 여쭙고 있거나, 이미 빼기로 정한 것
            continue
        need = {"kind": "merge", "text": title, "sub": title, "note": v["line"], "acts": [_act(i, a) for a in acts],
                "ref": "site:%d" % i, "step": ACTS[acts[0]][0], "since": v["at"]}
        return dict(need, detail=v["detail"], detail_label="자세히") if v["detail"] else need
    return None


_held = {"ids": frozenset(), "sign": None, "at": 0, "looked": 0, "saves": -1}


def held_jobs():
    """사람을 기다리는 자리가 있는 일 번호들. 스레드마다 부르므로, 기록 폴더가 그대로면 다시 훑지 않는다(기록은 갈아 끼우며 쓰니 폴더의 고친 때가 바뀐다)."""
    now, h = time.time(), _held
    if h["saves"] == worksite.saves() and 0 <= now - h["looked"] < .05:
        return h["ids"]
    saves, d = worksite.saves(), os.path.join(worksite.data_dir(), "site")
    try:
        sign = (d, os.stat(d).st_mtime_ns)
        if h["sign"] != sign or now - h["at"] > (TICK if h["at"] - sign[1] / 1e9 > 1 else .2):   # 막 바뀐 폴더는 같은 때에 또 바뀔 수 있어 잠깐만 믿는다
            with os.scandir(d) as it:
                names = [e.name[:-5] for e in it if e.name.endswith(".json") and e.name[:-5].isdigit() and now - e.stat().st_mtime < KEEP]
            h.update(sign=sign, at=now, ids=frozenset(int(n) for n in names if (look(n) or {}).get("state") in ("held", "run")))
    except OSError:
        h.update(sign=None, ids=frozenset())
    h.update(looked=now, saves=saves)
    return h["ids"]


# ------------------------------------------------------------ 저절로 풀리는 것
_tried = {}              # 일 번호 → (그때 원본의 모습, 언제)


def _sign(rec):
    """원본이 그사이 바뀌었는지 git 을 부르지 않고 본다."""
    got = []
    for s in rec["sites"]:
        if s.get("state") == "held":
            o = s.get("origin") or ""
            g = os.path.join(o, ".git")
            for p in [os.path.join(g, x) for x in ("index", "HEAD", "logs/HEAD", "MERGE_HEAD")] + [os.path.join(o, x) for x in s.get("stuck") or []]:
                try:
                    got.append(os.stat(p).st_mtime_ns)
                except OSError:
                    got.append(0)
    return tuple(got)


def _settle_one(store, jid, title):
    """→ 이번에 원본에 들어갔거나 정리됐으면 True"""
    import fixws
    got, changed, moved, j = False, False, [], store.job(jid) or {}
    with worksite._flock():
        rec = worksite.load(jid)
        for s in rec["sites"]:
            code = code_of(s)
            if s.get("state") != "held" or code in ("race", "unkept", "last"):
                continue
            before = (s.get("code"), s.get("why"), s.get("stuck"))
            if code in ("review", "start", "kept") + worksite.UNFIT:   # 사람이 정하기로 한 것: 다른 길로 이미 들어갔는지만 본다
                base = "refs/heads/%s" % s["base_branch"] if s.get("base_branch") else "HEAD"
                st = "empty" if os.path.isdir(s["origin"]) and worksite._inside(s["origin"], base, s["branch"]) else "held"
            else:
                st, why, _ = worksite.merge_one(s, jid, title or s.get("title"))
                if st in ("held", "conflict"):
                    s.update(why=why, code="clash" if st == "conflict" else s["code"])
            if st in ("merged", "empty"):
                s.update(state="merged", merged_at=time.time(), why=None)
                moved += worksite._clear(s, jid, j.get("result_text") or "", None)
                got = True
                store.note(jid, "%s: %s." % (s["name"], "막던 것이 없어져서 원본에 합쳤어요" if st == "merged" else "고친 것이 다른 길로 이미 원본에 들어가 있어요"), quiet=True)
            changed = changed or got or before != (s.get("code"), s.get("why"), s.get("stuck"))
        if rec.get("plop_held") and not os.path.isdir(fixws.work_dir(worksite.HERE, jid)):   # 고친 사본이 이미 치워졌다
            rec["plop_off"] = rec.pop("plop_held")
            got = changed = True
        if changed:
            worksite.save(rec)
    worksite.rehome(store, jid, moved)
    return got


def settle(store, force=False):
    """→ 이번에 정리된 일 번호들"""
    done = []
    for jid in sorted(held_jobs()):
        j = store.job(jid) or {}
        if j.get("status") in BUSY:
            continue
        rec = worksite.load(jid)
        sign, (old, at) = _sign(rec), _tried.get(jid, (None, 0))
        if not force and sign == old and time.time() - at < RETRY:
            continue
        with oops.quiet():
            if _settle_one(store, jid, j.get("title") or ""):
                done.append(jid)
        _tried[jid] = (_sign(worksite.load(jid)), time.time())
    if done:
        import flow
        flow.bump()
        store.changed()
    return done


# ------------------------------------------------------------ AI 가 이어서 푸는 것
def _reopen(s, jid, title):
    """둔 자리를 다시 펼친다(치웠으면 가지에서). → 자리 폴더. 못 펼치면 ValueError"""
    base = s.get("base_branch")
    got = worksite.open_site(s["origin"], jid, title)
    if got.get("error"):
        raise ValueError(got["error"])
    with worksite._flock():
        rec = worksite.load(jid)
        for x in rec["sites"]:
            if x["origin"] == s["origin"]:
                x.update(joining=time.time(), base_branch=base or x.get("base_branch"))
        worksite.save(rec)
    return got["dir"]


def both(store, worker, jid, j, only=None):
    """둘 다 살려 합친다. only: 이 이름의 자리만. → 화면에 보일 답"""
    out = worksite.finish_now(store, jid, j, only)
    left = next((s for s in worksite.load(jid)["sites"] if s.get("state") == "held" and (only is None or s["name"] in only)), None)
    if not left:
        for name, n in out["merged"]:
            store.note(jid, "%s 원본에 합쳤어요(파일 %d개)." % (name, n), quiet=True)
        return {"ok": True, **worksite._said(jid, {"ok": True}, "원본에 합쳤어요", "undo")}
    code = code_of(left)
    if code not in ("clash", "dirty"):
        raise ValueError(WHY[code][1])
    here = worksite._folder_of(left["origin"], left.get("base_branch")) or left["origin"]
    took = worksite._snapshot(here, left["stuck"]) if code == "dirty" and left.get("stuck") else None
    site = _reopen(left, jid, j.get("title") or "")
    if took:
        with worksite._flock():
            rec = worksite.load(jid)
            for x in rec["sites"]:
                if x["origin"] == left["origin"]:
                    x["took"] = took
            worksite.save(rec)
    text = worksite.redo_text(dict(left, dir=site, base_branch=took or left.get("base_branch") or "HEAD"), left.get("stuck") or [])   # took: 원본에 저장하지 않은 바뀜을 담은 커밋
    store.set("site_retry:%d" % jid, 0)
    _follow(store, worker, j, text, "둘 다 살려 합치기")
    return {"ok": True, "say": "둘 다 살려서 합치고 있어요"}


def more(store, worker, jid, j):
    """검토에서 안 된 것이나 풀다 만 것을 같은 일의 AI 가 마저 고친다."""
    import verify
    rec = worksite.load(jid)
    left = next((s for s in rec["sites"] if s.get("state") == "held"), None)
    if left:
        site = _reopen(left, jid, j.get("title") or "")
    elif rec.get("plop_held"):
        with worksite._flock():
            rec = worksite.load(jid)
            rec.pop("plop_held", None)
            worksite.save(rec)
    if left and code_of(left) != "review":
        text = worksite.redo_text(dict(left, dir=site), left.get("stuck") or [])
    else:
        last = verify.load(worksite.data_dir(), jid).get("last") or {}
        bad = ["- %s: %s" % (c.get("criterion"), c.get("how") or "안 됨") for c in last.get("checks") or [] if c.get("result") == "안 됨"]
        text = "[검토] 직접 돌려 본 검토에서 아래가 안 됐다. 마저 고치고 다시 확인한 뒤 같은 형식(요약: / 파일:)으로 끝맺어라.\n" + ("\n".join(bad) or str(last.get("notes") or "안 된 것이 남았다."))[:3000]
    _follow(store, worker, j, text, "마저 고치기")
    return {"ok": True, "say": "마저 고치고 있어요"}


def _follow(store, worker, j, text, label):
    import turncard
    if not turncard.follow(store, worker, j, text, label):
        raise ValueError("이 일을 지금 하고 있어요. 끝난 뒤에 다시 눌러 주세요.")


# ------------------------------------------------------------ 붙이기
def install(srv):
    store, worker, Bad = srv.STORE, srv.WORKER, srv.Bad

    def route(fn):
        def r(h, qs, jid):
            h.body()
            j = store.job(int(jid))
            if not j:
                raise Bad(404, "없는 일이에요.")
            if j["status"] in BUSY:
                raise Bad(409, "이 일을 지금 하고 있어요. 끝난 뒤에 다시 눌러 주세요.")
            try:
                out = fn(store, worker, int(jid), j)
            except ValueError as e:
                raise Bad(409, str(e))
            store.changed()
            return out
        return r
    srv.ROUTES += [(r"/site/(\d+)/both", "POST", route(both)), (r"/site/(\d+)/more", "POST", route(more))]

    def loop():
        time.sleep(15)
        while True:
            with oops.quiet():
                settle(store)
            time.sleep(TICK)
    if os.environ.get("PLOP_SITE_SETTLE") != "0":
        threading.Thread(target=loop, daemon=True, name="site-settle").start()
