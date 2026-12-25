# -*- coding: utf-8 -*-
"""스레드에는 내 말과 그 아래 결과 카드 하나만 (card-1223). GET /threads/N?steps=3&cards=3 과 GET /jobs/N?cards=3 이 쓴다.

줄의 종류는 다섯이고, 온 차례대로 그리면 된다. 답의 맨 바깥에 "cards": 3 이 있으면 이 모양이다.
  talk    내 말(한 번만)과 plop 의 답. 끝난 일의 "~할게요"는 뺀다(결과가 그 자리를 갖는다)
  answer  내가 고른 것(선택지·시안·올리기). 허용·거절은 과정이라 뺀다
  step    지금 하는 것(s 가 r·w·m)
  result  결과 카드 하나
  moved   다른 스레드로 옮긴 것

result = {job, round, at, latest, head, missed?, show?, preview?, files?, lines?, next?, more?, foot, process?, checking?, fin?, failed?}
  show     그림·화면·표(0~4개, 예전과 같은 모양)       preview  글 파일의 첫 세 줄
  lines    멈춰 있는 까닭(id hold), 원본에 들어갔는지, 답이 없어 건너뛴 일. acts 의 main 은 가장 눈에 띄게 그릴 단추
  next     바로 누를 다음 할 일(최대 셋)               more     … 안에 둘 것      foot  "4분 · Claude"
  checking 결과가 먼저 나왔고 아직 확인 중(이때 next 없음). fin 이나 멈춘 까닭 줄이 있으면 그것이 대신한다
  fin      완주: {state, say, sum, ok, all, rows [{n, text, mark, note, how, shot}], acts}. 접힌 줄은 say 와 sum, 펼치면 기준의 표(finish.public)
하는 중(step)에도 멈춰 있으면 lines, 완주면 acts(멈추기)가 붙는다.
같은 말이 한 화면에 두 번 나오지 않게, 내 차례 카드가 이미 떠 있는 일은 그 줄과 단추를 뺀다.
"""
import json
import os
import re

import oops

NEXT_MAX = 3
SKIPPED_MAX = 2
ACK = re.compile(r"^[^\n]{1,90}게요[.!]?$")        # "찬 자리를 누르면 알려 주게 고칠게요."
PICKED = ("고르기", "올리기", "시작 전")            # 고른 것이 대화의 한 마디로 남는 카드
AT_ONCE = ("follow", "reply", "rerun", "retry", "link", "post")
CHECKING = {"check": "마지막 확인 중이에요", "fix": "확인하다 찾은 것을 고치고 있어요", "wait": "차례를 기다려요"}
SHORT = "1분 안쪽"                                  # cardinfo.dur_text 가 1분 아래에 쓰는 말
BUSY = ("planning", "queued", "running", "waiting")


# ------------------------------------------------------------ 카드의 칸
def foot(j, took, process=None, ai=None):
    """'4분 · Claude'. 여러 AI 가 이어서 했으면 모두 적는다."""
    import cardinfo
    import dispatch
    who = [w["name"] for w in ((process or {}).get("used") or {}).get("who") or [] if w.get("role") == "일" and w.get("name")]
    names = [dispatch.model_label(x) for x in dict.fromkeys(who or [ai or dispatch.ai_family(j.get("engine"), j.get("model"))])]
    return " · ".join(x for x in (cardinfo.dur_text(took) if took is not None else "", ", ".join(n for n in names if n)) if x)


def tidy(p):
    """펼쳐 보는 과정에는 지나온 단계와 그 단계에서 한 일만. 기획, 걸음 수, 1분도 안 걸린 시간, 단계 말의 되풀이는 작업 기록에 있고 전체 시간은 맨 아래 줄에 있다."""
    p = dict(p)
    if p.get("phases"):
        p["phases"] = [{k: v for k, v in x.items() if k in ("name", "done", "now", "desc", "sec") or k == "time" and v != SHORT} for x in p["phases"] if x.get("kind") != "plan"]
        p.pop("step_now", None)
    if p.get("used"):
        used = {k: v for k, v in p["used"].items() if k not in ("time", "sec")}
        if used.get("who"):
            used["who"] = [{k: v for k, v in w.items() if (k, v) != ("role", "일")} for w in used["who"]]
        p["used"] = used
    return p


def actions(items):
    """단추들 → (바로 누를 다음 할 일, … 안에 둘 것). 파일을 누르면 열리는 것과 합치기 줄에 있는 것은 뺀다."""
    now, more = [], []
    for b in items or []:
        if b.get("do") in ("write", "open", "mine") or str(b.get("id")).startswith("site_"):
            continue
        (now if b.get("do") in AT_ONCE and b.get("level") != "expert" and b.get("place") != "more" else more).append(b)
    return now[:NEXT_MAX], now[NEXT_MAX:] + more


def lines(store, j, running=False, need=""):
    """결과 아래 한 줄들. need 는 지금 떠 있는 내 차례 카드의 ref: 그 카드가 말하는 것은 여기서 되풀이하지 않는다."""
    import flow
    import landed
    import turncard
    out = []
    one = landed.line_for(store, j, running, need)
    if one:
        out.append(one)
    with oops.quiet():
        import prmore
        pr = prmore.line_for(store, j, running, need)
        if pr:
            out.append(pr)
    if not running:
        see = flow.look(store, [j]) if j.get("effort") != "finish" else None      # 완주는 기준의 표가 직접 볼 것을 말한다
        if see:
            out.append({"id": "look", "state": "doc", "text": see["text"], "line": see.get("note") or "", "acts": []})
        for a in turncard.missed_of(store, landed.pieces(store, j))[:SKIPPED_MAX]:
            if need != "ask:%d" % a["id"]:
                m = turncard.missed_need(a)
                out.append({"id": "skipped", "state": "held", "text": m["text"], "line": m["note"], "acts": m["acts"]})
    return out


def held(store, j, need=""):
    """(완주의 표, 멈춰 있는 까닭 한 줄). 한 단추는 한 곳에만 둔다. 내 차례 카드가 이미 말하는 까닭은 뺀다."""
    import finish
    import jobctl
    fin = finish.card(store, j)
    acts = fin["acts"] if fin else []
    line = jobctl.line(j, [a for a in acts if a["id"] == "enough"])
    kind, _, ref = need.partition(":")
    mine = need == "job:%d" % j["id"] or kind in ("ask", "mine") and (getattr(store, kind)(int(ref.lstrip("m"))) or {}).get("job_id") == j["id"]
    if fin:
        there = [a["id"] for a in line["acts"]] if line else ["fine"] if mine else []      # 직접 볼 것이 남은 완주의 "좋아요"는 내 차례 카드에 있다
        fin["acts"] = [a for a in acts if a["id"] not in there]
    return fin, None if mine else line


def stopped(store, j):
    """끝내지 못한 일의 한 줄."""
    import execution
    import flow
    return flow.plain((execution.current(store, j) or {}).get("reason") or j.get("error"), 120) or "끝내지 못했어요."


def _full(store, H, j, it, need, early=None):
    """마지막 차례의 결과: 지금 상태에 맞는 줄과 단추까지. early 는 확인이 끝나기 전에 먼저 나온 결과일 때만 준다."""
    import jobctl
    import landed
    busy = j["status"] in BUSY
    fin, hold = held(store, j, need) if early or j["status"] in ("done", "canceled") else (None, None)
    if fin:
        it["fin"] = fin
        if it.get("process"):
            it["process"] = {k: v for k, v in it["process"].items() if k != "basis"}      # 확인한 것은 기준의 표에 있다
    if early:
        it["checking"] = jobctl.why(j) or (" · ".join(x for x in (fin["say"], fin["sum"]) if x) if fin else CHECKING[early])
        if hold:
            it["lines"] = [hold]
        return it
    got = lines(store, j, busy, need)
    if got:
        it["lines"] = got
    if "답이 없" in str(it.get("missed")) and (any(x["id"] == "skipped" for x in got) or need.startswith("ask:")):
        del it["missed"]   # 답이 없어 건너뛴 것은 그 줄이나 내 차례 카드에 '다시 하기'와 함께 있다
    if not busy:
        now, more = actions(it.pop("next", None))
        with oops.quiet():
            import expert
            import prmore
            files = [f for i in landed.pieces(store, j) for f in expert.changed(i, wait=False) or []]
            if files:
                said, line = "바뀐 파일 %d개" % len(files), next((x for x in got if x["id"] == "merge"), None)
                if line:
                    line.update(note=said, open="changes")
                else:
                    it["lines"] = [{"id": "changes", "state": "doc", "text": said, "open": "changes", "acts": []}, *got]
            make = files and prmore.make_button(store, j)
            if make:
                more = [b for b in more if b.get("id") != "x_pr"]
                more = [make, *more]
        if now:
            it["next"] = now
        if more:
            it["more"] = more
    else:
        it.pop("next", None)
    return it


KEEP = ("kind", "job", "round", "at", "latest", "t", "head", "missed", "show", "preview", "files", "next", "process", "ai", "model", "effort")


def once(card, title=""):
    """남은 기호와 머리말을 떼고, 같은 것을 두 번 적지 않는다: 이름 없는 파일 칸(show 에 이미 있는 그림·화면), 제목, 결과 문장, 파일 이름을 되풀이한 미리보기 줄."""
    import cardrole
    files = [f for f in card.pop("files", None) or [] if f.get("name")]
    kept = [f for f in files if not cardrole.is_log(f["name"])]
    if len(kept) < len(files) and (kept or any(s.get("url") for s in card.get("show") or [])):
        files = kept   # 다른 결과물이 있으면 작업 기록 파일은 과정의 작업 기록에서만 읽는다
        card.pop("preview", None)
    if files:
        card["files"] = files
    for k in ("head", "missed"):
        if card.get(k):
            card[k] = cardrole.said(card[k])
    said = [_bare(s) for s in (title, card.get("t"), card.get("head"), *(os.path.splitext(f["name"])[0] for f in files))]
    seen = [x for x in map(cardrole.said, card.pop("preview", None) or []) if not any(_bare(x) in s for s in said)]
    if len(seen) > 1 or seen and len(_bare(seen[0])) > 5:   # '결과' 같은 제목 한 줄만 남으면 뺀다
        card["preview"] = seen


def _bare(s):
    return re.sub(r"[\W_]+", "", str(s or ""))


def result(store, H, it, need=""):
    """예전 결과 줄(steps=3&cards=2) → 결과 카드."""
    j = store.job(int(it["job"])) or {}
    out = {k: it[k] for k in KEEP if it.get(k) not in (None, [], "")}
    once(out)
    out["foot"] = foot(j, it.get("took"), it.get("process") if it.get("latest") else None, it.get("ai"))
    if out.get("process"):
        out["process"] = tidy(out["process"])
    if not it.get("latest"):
        out.pop("next", None)
        return out
    if len(out.get("next") or ()) == 3:   # 옛 화면에 맞춰 셋에서 잘린 것: … 안에 둘 것까지 다시 받는다
        import roundlog
        out["next"] = roundlog.next_for(store, j, j, H, most=None)
    return _full(store, H, j, out, need)


def step(store, j, it, need=""):
    """하는 중인 줄. 멈춰 있으면 까닭과 단추를, 완주면 멈추기를 붙인다."""
    fin, hold = held(store, j, need)
    return dict(it, **({"lines": [hold]} if hold else {}), **({"acts": fin["acts"]} if fin and fin["acts"] else {}))


def early(store, H, j, it, need=""):
    """아직 확인하는 중인 일의 먼저 나온 결과. 끝난 결과와 같은 카드에 '마지막 확인 중'이 붙는다."""
    import cardrole
    import dispatch
    import flow
    import roundlog
    show, rep = flow.job_show(store, j["id"])
    out = {"kind": "result", "job": j["id"], "round": it.get("round") or 1, "at": it.get("at"), "latest": True, "t": it.get("t"),
           "head": cardrole.fit(store, cardrole.head_of(rep or {}, j.get("summary") or ""), cardrole.HEAD_MAX, j["id"]),
           "missed": cardrole.missed_of(rep or {}, j.get("summary") or ""), "show": roundlog._card_show(show)}
    out["files"], out["preview"] = cardrole.files_of(H, j["id"], j.get("path"), out["show"])
    out.update({k: it[k] for k in ("ai", "model", "effort") if it.get(k)})
    once(out)
    out["foot"] = foot(j, None, None, it.get("ai"))
    return _full(store, H, j, {k: v for k, v in out.items() if v not in (None, [], "")}, need, dispatch.early_of(j))


def failed(store, j, it):
    """끝내지 못한 차례: 까닭과 '다시 하기'."""
    import nextact
    out = {"kind": "result", "job": j["id"], "round": it.get("round") or 1, "at": it.get("at"), "latest": True, "failed": True, "t": it.get("t"),
           "head": stopped(store, j), "foot": foot(j, it.get("took"), None, it.get("ai"))}
    out.update({k: it[k] for k in ("ai", "model", "effort") if it.get(k)})
    now, more = actions([b for b in nextact.for_failed(j) if b.get("do") != "cancel"])
    out.update({k: v for k, v in (("next", now), ("more", more)) if v})
    return out


# ------------------------------------------------------------ 줄 다시 놓기
def _acks(store, items):
    """일을 맡으며 한 plop 의 짧은 대답: {말 번호: 그 일들}"""
    import timeline_read
    ids = [it["id"] for it in items if it.get("kind") == "talk" and it.get("who") != "me" and it.get("id") and ACK.match(str(it.get("text") or "").strip())]
    if not ids:
        return {}
    rows = store.q("SELECT id, extra FROM talk WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids))
    return {r["id"]: jobs for r in rows for jobs in [timeline_read.job_refs(timeline_read.extra_fields(r["extra"]), ("trace", "moved", "then"))] if jobs}


def _picked(store, items):
    """남겨 둘 고른 것: {ref: 그 일}"""
    refs = [str(it.get("ref") or "") for it in items if it.get("kind") == "answer"]
    ids = [int(r[4:]) for r in refs if r.startswith("ask:")]
    keep = {r: int(r[4:]) for r in refs if r.startswith("job:")}
    if ids:
        for a in store.q("SELECT id, kind, job_id FROM asks WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids)):
            if a["kind"] in PICKED:
                keep["ask:%d" % a["id"]] = a["job_id"]
    return keep


def _answer(out, it, jid):
    """하는 동안 고른 것은 그 결과보다 앞에 놓는다(결과는 고른 대로 나온 것이다)."""
    at = next((n for n, x in enumerate(out) if x.get("kind") == "result" and x.get("job") == jid and float(x.get("at") or 0) > float(it.get("at") or 0)), len(out))
    out.insert(at, it)


def _told(out, it):
    """이 일을 맡긴 말이 바로 위 대화에 이미 있는지(예전 기록에는 대화와 일이 이어져 있지 않다)."""
    mine = next((x for x in reversed(out) if x.get("who") == "me" or x.get("kind") in ("result", "step", "answer")), {})
    return mine.get("text") == it["ask"] and abs(float(it.get("at") or 0) - float(mine.get("at") or 0)) < 5


def _taken_back(store, text, at):
    """되돌리며 거둔 말인가. 그 말로 이어 하던 일은 앞 스레드에 남아 있어, 그대로 두면 거둔 말이 다시 나온다(jobctl 의 "되돌리기 전 · ")."""
    return bool(store.q("SELECT 1 FROM talk k JOIN thread_items i ON i.kind='talk' AND i.ref=k.id JOIN threads t ON t.id=i.thread "
                        "WHERE k.role='me' AND k.text=? AND ABS(k.at-?)<60 AND t.archived_at IS NOT NULL AND t.title LIKE '되돌리기 전 · %' LIMIT 1", (text, at)))


def _handed(store, out, it):
    """결과의 단추나 결과 화면에서 이어 맡긴 차례의 말. 대화에는 적히지 않으므로 그 차례 앞에 내 말로 놓는다."""
    if (it.get("round") or 1) < 2:
        return
    for x in reversed(out):
        if x.get("who") == "me" or x.get("kind") == "answer":
            return
        if x.get("kind") in ("result", "step") and x.get("job") == it["job"]:
            break
    import talkreply
    j = store.job(int(it["job"]))
    r = next((r for r in talkreply.rounds(store, j) if r["i"] == it["round"]), None) if j else None
    text = str((r or {}).get("text") or "").split("\n\n[")[0].strip()
    if text and r["mine"] and not _taken_back(store, text, r["start"]):   # 아니면 plop 이 이어 하며 쓴 지시문
        out.append({"kind": "talk", "who": "me", "text": text, "at": r["start"], "done": True})


def _back(tid, items):
    """뒤에 다른 차례가 더 있는 결과의 … 안에 '여기로 되돌리기'."""
    later = set()
    for it in reversed(items):
        if it.get("kind") == "result" and later - {it["job"]}:
            it["more"] = [*(it.get("more") or []), {
                "id": "rewind", "label": "여기로 되돌리기", "do": "post", "url": "/threads/%d/rewind/%d" % (int(tid), it["job"]), "body": {"job": it["job"]},
                "ask": "이 뒤의 대화는 보관하고, 고친 것도 되돌려요"}]
        if it.get("kind") in ("result", "step"):
            later.add(it["job"])
        elif it.get("from_job"):
            later.add(it["from_job"])
    return items


def lay(store, H, items, need=""):
    """steps=3&cards=2 의 줄들 → 내 말, 하는 중, 결과."""
    import readable
    acks, picked = _acks(store, items), _picked(store, items)
    waits = (store.ask(int(need[4:])) or {}).get("job_id") if need.startswith("ask:") else None
    doing = {it.get("job") for it in items if it.get("kind") == "step" and it.get("s") in ("r", "w", "m") and not it.get("early")}
    last, ended = {}, {}      # 일 → 그 일을 맡으며 한 마지막 대답 · 마지막으로 끝난 때
    for it in items:
        if it.get("kind") == "result":
            ended[it["job"]] = float(it.get("at") or 0)
        for jid in acks.get(it.get("id"), ()) if it.get("kind") == "talk" else ():
            last[jid] = it["id"]
    out = []
    for it in items:
        kind = it.get("kind")
        if kind == "job":
            if it.get("ask") and not _told(out, it):
                out.append({"kind": "talk", "who": "me", "text": it["ask"], "at": it.get("at"), "done": True, "from_job": it["id"]})
        elif kind == "talk":
            if it.get("who") == "me":
                if not (out and out[-1].get("who") == "me" and out[-1].get("text") == it.get("text")):
                    out.append(it)
            elif it.get("id") in acks:
                if any(jid in doing and last.get(jid) == it["id"] and float(it.get("at") or 0) > ended.get(jid, 0) for jid in acks[it["id"]]):
                    out.append(it)
            elif not readable.is_relay(it.get("text")):
                out.append(it)
        elif kind == "answer":
            if it.get("ref") in picked:
                _answer(out, dict(it, pick=re.sub(r" 선택$", "", str(it.get("pick") or ""))), picked[it["ref"]])
        elif kind == "step":
            j = store.job(int(it["job"])) if it.get("job") is not None else None
            if j:
                _handed(store, out, it)
            if it.get("s") != "d":
                if str(it.get("t") or "").startswith("["):   # plop 이 스스로 이어 하는 차례(겹친 곳 풀기)의 지시문
                    it = dict(it, t=(j or {}).get("title") or "")
                if it.get("job") == waits:
                    it = dict(it, now="답을 기다리고 있어요", waits=True)
                elif (it.get("round") or 1) > 1 and _bare(it.get("now") or it.get("t")) == _bare(it.get("t")):   # 바로 위 내 말과 같은 글
                    it = dict(it, now="이어서 하고 있어요")
                out.append(it if not j else early(store, H, j, it, need) if it.get("early") else step(store, j, it, need))
            elif it.get("failed") and j and j["status"] == "failed":
                if need != "job:%d" % j["id"]:   # 까닭과 '다시 하기'를 내 차례 카드가 말하는 동안에는 그것 하나만
                    out.append(failed(store, j, it))
            elif it.get("sum") or j and j.get("summary"):   # 결과 줄이 없는 옛 차례
                out.append({"kind": "result", "job": it["job"], "round": it.get("round") or 1, "at": it.get("at"), "latest": False, "t": it.get("t"),
                            "head": it.get("sum") or j["summary"].split(" · ")[0], "foot": foot(j or {}, it.get("took"), None, it.get("ai"))})
        elif kind == "result":
            _handed(store, out, it)
            out.append(result(store, H, it, need))
        elif kind == "moved":
            out.append(it)
    return _below(_last_only(out), picked)


def _last_only(items):
    """내가 더 시키지 않았는데 plop 이 이어서 한 차례(겹친 곳 풀기, 다시 해 보기)는 앞 결과를 덮는다: 내 말 하나에 결과 카드 하나.
    뒤 차례가 같은 파일을 고쳤으면 그림과 파일은 마지막 카드에만 둔다(앞 카드에 두어도 지금 파일이 열린다)."""
    out, seen, shown = [], {}, set()      # seen: 일 → 확인하는 중에 먼저 나온 결과가 뒤에 있는지
    for it in reversed(items):
        if it.get("kind") == "result":
            if it["job"] in seen and (seen[it["job"]] or not it.get("latest")):
                continue
            seen[it["job"]] = "checking" in it
            if str(it.get("t") or "").startswith("["):
                del it["t"]
            for k in ("show", "files"):
                left = [x for x in it.pop(k, None) or [] if x.get("url") not in shown]
                if left:
                    it[k] = left
            shown.update(x.get("url") for k in ("show", "files") for x in it.get(k) or [] if x.get("url"))
        elif it.get("who") == "me" or it.get("kind") == "answer":
            seen.clear()
        out.append(it)
    return out[::-1]


def _below(items, picked):
    """결과를 보고 고른 것(올리기) 뒤에 그 일이 더 낸 것이 없으면 결과를 그 말 아래로 옮긴다. '올려 주세요'의 답은 카드의 '원본에 들어갔어요'다."""
    for n in range(len(items) - 2, -1, -1):
        it, end = items[n], n + 1
        while end < len(items) and items[end].get("kind") == "answer" and picked.get(items[end].get("ref")) == it.get("job"):
            end += 1
        if it.get("kind") == "result" and end > n + 1 and not any(x.get("kind") in ("result", "step") and x.get("job") == it["job"] for x in items[end:]):
            items.insert(end - 1, items.pop(n))
    return items


# ------------------------------------------------------------ 결과 화면(GET /jobs/N)
def job_card(store, H, d, three):
    """job.card 에 새 칸을 더한다. 옛 앱이 읽는 칸(head·missed·files·preview·next)은 그대로 두고, cards=3 으로 부르면 단추도 새로 나눈다."""
    j = store.job(int(d["id"])) or {}
    import dispatch
    if d.get("status") not in ("done", "failed") and not dispatch.early_of(j):
        return
    card = dict(d.get("card") or {})
    if d["status"] == "failed":
        card.update(head=stopped(store, j), failed=True)
    elif not card:      # 먼저 나온 결과
        card = {k: v for k, v in early(store, H, j, {}).items() if k in ("head", "missed", "files", "preview", "show", "checking")}
    took = float(j["finished"]) - float(j["started"]) if j.get("finished") and j.get("started") else None
    card["foot"] = foot(j, took, d.get("process"))
    if three:
        card["next"] = [b for b in d.get("next") or [] if b.get("do") != "cancel"]
        import flow
        import roundlog
        card.update({"show": s for s in [roundlog._card_show(flow.job_show(store, j["id"])[0])] if s})
        once(card, d.get("title"))
        card = _full(store, H, j, card, "", dispatch.early_of(j))
    elif "checking" not in card:
        got = lines(store, j, d["status"] in BUSY)
        if got:
            card["lines"] = got
    d["card"] = card
    if three and d.get("process"):
        d["process"] = tidy(d["process"])


# ------------------------------------------------------------ 붙이기
def install(srv):
    store, H = srv.STORE, srv.H

    def asked(qs):
        return isinstance(qs, dict) and str((qs.get("cards") or [""])[0]) == "3"

    def thread_one(raw):
        def r_one(h, qs, tid):
            out = raw(h, qs, tid)
            if asked(qs) and isinstance(out, dict) and isinstance(out.get("items"), list):
                with oops.quiet():
                    need = str((out.get("need") or {}).get("ref") or "")
                    out = dict(out, items=_back(tid, lay(store, H, out["items"], need)), cards=3)
            return out
        return r_one

    def job_one(raw):
        def r_job(h, qs, jid):
            out = raw(h, qs, jid)
            d = (out or {}).get("job")
            if isinstance(d, dict):
                with oops.quiet():
                    job_card(store, H, d, asked(qs))
            return out
        return r_job

    for i, r in enumerate(srv.ROUTES):
        if r[1] == "GET" and r[0] == r"/threads/(\d+)":
            srv.ROUTES[i] = (r[0], r[1], thread_one(r[2])) + tuple(r[3:])
        elif r[1] == "GET" and r[0] == r"/jobs/(\d+)":
            srv.ROUTES[i] = (r[0], r[1], job_one(r[2])) + tuple(r[3:])
