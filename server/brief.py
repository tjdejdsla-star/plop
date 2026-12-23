# -*- coding: utf-8 -*-
"""시작 전 브리프 카드 (brief-523, 2026-12-10 사용자 "plop 개선안 1단계대로 새로 만들기 일에만 뜨는 시작 전 다섯 줄 브리프와 곁가지 거르기를 한 카드로").

개선안 플롭-517 4절 A(실행 전 5줄 브리프)와 F(곁가지 보류)를 한 장으로 합친 것.
'새로 만들기' 일(없던 앱·기능·화면·도구·문서 틀을 새로 만들어 내는 일)만 시작하기 전에 한 번 멈춰 세운다.
조회·답하기·고치기·정리·이어서 시키기는 지금처럼 바로 간다.

카드 한 장
  첫 줄  가까움 / 곁가지   지금 켜 둔 프로젝트와 가까운 일인가, 곁가지인가
  다섯 줄  목표 / 더 나은 길 / 바뀔 범위 / 시간·한도 / 되돌리는 법
  단추   가까우면 "시작" · 곁가지면 "그래도 지금"   /   늘 "메모에 두기"
         메모에 두기 = 일을 그만두고 맡긴 말을 메모에 담는다(메모가 곱씹다 때가 되면 다시 꺼내 묻는다).
  답이 없으면  가까운 일은 시작하고, 곁가지는 메모에 둔다(기다리는 시간은 설정 ask_wait_min).

다섯 줄은 일을 나누는 AI 가 나눌 때 함께 적는다(prompts/plan.md 의 make·brief·side). 따로 AI 를 부르지 않는다.
시간·한도 줄만 시작할 때 estimate 로 새로 어림한다. 나누는 AI 가 비워 둔 줄은 쉬운 기본 문장으로 채운다.

저장: kv "brief:<일 번호>" = {"make", "goal", "better", "scope", "undo", "side", "side_why", "asked"?}
설정(config "brief"): {"on": true, "short_min": 10}. on 이 false 면 카드를 내지 않는다.
  short_min: 길어도 이 시간(분) 안에 끝날 것으로 어림한 작은 일은 카드 없이 바로 시작한다(2026-12-22 사용자 "짧은 일은 바로 시작"). 0 이면 늘 묻는다.
  허락 설정의 '모두 맡기기'와는 따로다. 이 카드는 권한을 묻는 것이 아니라 시작 전에 한 번 멈추는 브레이크라서다.
화면: asks[] 의 kind "시작 전", 칸 brief=[{k,v}]·side={near,text}·yes_label·no_label (옛 화면은 say·does·if_yes·if_no 로 그대로 읽힌다).
      줄의 need.acts 단추 이름도 yes_label·no_label 을 따른다(flow.py).
"""
from __future__ import annotations
from contextlib import suppress

import oops  # c1-1210
import json, re

import config

KIND = "시작 전"
KEY = "brief:%d"
ROWS = ("목표", "더 나은 길", "바뀔 범위", "시간·한도", "되돌리는 법")
YES_NEAR, YES_SIDE, NO = "시작", "그래도 지금", "메모에 두기"
# 나누는 AI 가 make 를 적지 못했을 때만 쓰는 짐작: 새로 만들라는 말
_MAKE = re.compile(r"(새로|새\s|처음부터|하나\s*더)?\s*(앱|어플|기능|화면|페이지|사이트|도구|툴|봇|위젯|카드|탭|메뉴|단추|버튼|설정\s*칸|스크립트|프로그램|템플릿|틀|게임)"
                   r"\S*\s*(\S+\s*){0,3}(만들어|만들기|만들자|만들면|추가해|넣어\s*줘|붙여\s*줘|새로\s*짜)", re.I)
_NOT_MAKE = re.compile(r"고쳐|수정|바꿔|오류|버그|안\s*돼|안\s*되|알려\s*줘|찾아\s*줘|정리해|요약|확인해|조사|비교", re.I)


def settings():
    b = config.get().get("brief")
    b = b if isinstance(b, dict) else {}
    m = b.get("short_min")
    m = m if isinstance(m, (int, float)) and not isinstance(m, bool) and 0 <= m <= 120 else 10
    return {"on": b.get("on") is not False, "short_min": m}


def _short(store, j):
    """금방 끝날 일인가. 길게 잡은 어림으로 본다. 여러 미션으로 나뉜 큰 일, 어림하지 못한 일, 남은 한도를 넘을 수 있는 일은 아니다."""
    try:
        import estimate
        e = estimate.for_job(store, j)
        most = (e.get("time") or {}).get("max")
        return bool(most) and most <= settings()["short_min"] * 60 and not (e.get("big") or e.get("over") or e.get("warn"))
    except Exception as _oops_e:
        oops.note(_oops_e)
        return False


def _s(v, n=60):
    return " ".join(str(v or "").split())[:n] if isinstance(v, str) else ""


def guess_make(text):
    """나누는 AI 가 make 를 적지 않았을 때: 글이 새로 만들라는 말인가 (고치기·찾기·정리 말이 섞이면 아니다)."""
    body = str(text or "").partition("\n\n[첨부]\n")[0]
    return bool(_MAKE.search(body)) and not _NOT_MAKE.search(body)


@oops.give(None)
def save(store, jid, it, fix=False):
    """나누는 AI 의 한 항목(it)에서 브리프를 적어 둔다. 새로 만들기가 아니면 적지 않는다(지워 둔다)."""
    old = store.get(KEY % jid)
    if isinstance(old, dict) and old.get("skip"):
        return None   # brief-514 사람이 이미 지금 하기로 고른 일(skip)
    make = it.get("make")
    if not isinstance(make, bool):
        make = guess_make(it.get("raw") or it.get("title"))
    if it.get("amends") or it.get("redo") or it.get("same"):
        make = False   # 앞 일에 합치거나 다시 하는 말은 새로 만들기가 아니다
    if not make:
        if store.get(KEY % jid) is not None:
            store.x("DELETE FROM kv WHERE k=?", (KEY % jid,))
        return None
    b = it.get("brief") if isinstance(it.get("brief"), dict) else {}
    side = it.get("side")
    rec = {"make": True, "goal": _s(b.get("goal")), "better": _s(b.get("better")), "scope": _s(b.get("scope")),
           "undo": _s(b.get("undo")), "side": side if isinstance(side, bool) else None, "side_why": _s(it.get("side_why"), 50),
           "fix": bool(fix)}
    store.set(KEY % jid, rec)
    return rec


def skip(store, parts):
    """brief-514 사람이 메모·제안 카드에서 이미 '지금 하기'를 누른 일에는 카드를 다시 내지 않는다.
    parts: 일 번호들, 또는 capture 가 돌려준 parts([{"id": 번호}, …])."""
    with oops.quiet():
        for p in parts or []:
            jid = p.get("id") if isinstance(p, dict) else p
            if isinstance(jid, int) and not isinstance(jid, bool):
                store.set(KEY % jid, {"make": False, "skip": True})


def _topic_on(store, topic):
    if not topic:
        return False
    try:
        r = store.q("SELECT state FROM projects WHERE name=?", (topic,))
        return bool(r) and r[0]["state"] == "on"
    except Exception:
        return False


def _undo_default(rec, j):
    with oops.quiet():
        import worksite
        if worksite.on() and (j.get("need") == "code" or rec.get("fix")):
            return "따로 떼어 낸 자리에서 만들고, 끝남 창의 되돌리기 단추로 되돌려요."
    return "새 파일만 생겨요. 필요 없으면 지우지 않고 정리대기로 옮겨요."


def card(store, j, rec):
    """카드에 실을 것: (첫 줄 {near, text}, 다섯 줄 [{k, v}], 시간·한도 어림 글)"""
    topic = j.get("topic") or ""
    near = rec.get("side") is False or (rec.get("side") is None and _topic_on(store, topic))
    if near:
        side_text = "가까움: " + (("지금 켜 둔 '%s' 프로젝트의 일이에요." % topic) if _topic_on(store, topic) else (rec.get("side_why") or "지금 하는 일과 이어져요."))
    else:
        side_text = "곁가지: " + (rec.get("side_why") or "지금 켜 둔 프로젝트와 거리가 있어요.")
    est_text = ""
    with oops.quiet():
        import estimate
        e = estimate.for_job(store, j)
        est_text = e.get("text") or ""
        if e.get("warn"):
            est_text += " · 남은 한도보다 많을 수 있어요"
    rows = [rec.get("goal") or _s(j.get("title"), 60),
            rec.get("better") or "따로 보이지 않아요.",
            rec.get("scope") or "맡긴 일 안에서만 새로 만들어요.",
            est_text or "어림할 기록이 아직 없어요.",
            rec.get("undo") or _undo_default(rec, j)]
    return {"near": bool(near), "text": side_text}, [{"k": k, "v": v} for k, v in zip(ROWS, rows)], est_text


def _put_aside(worker, store, top, rec, why):
    """메모에 두기: 맡긴 말을 메모에 담고 일을 그만둔다. 한 일에 한 번만 담는다(미션이 여럿이어도)."""
    if not rec.get("aside"):
        rec["aside"] = True
        store.set(KEY % top["id"], rec)
        with oops.quiet():
            import memo
            memo.capture(store, str(top.get("raw") or top.get("title") or ""), src="brief")
        store.note(top["id"], why, quiet=True)
    if top["status"] not in ("canceled", "done"):
        worker.cancel(top["id"])


@oops.give(False)
def hold(worker, j):
    """새로 만들기 일이면 시작 전에 브리프 카드를 올리고 True(그동안 줄에 세워 둔다). 답을 받은 뒤 시작해도 되면 False.
    미션과 검토는 속한 큰 일의 카드를 따른다. 한 일에 한 번만 묻는다. 이어서 시키는 말에는 묻지 않는다."""
    if not settings()["on"] or j.get("followup") or j.get("kind") in ("quick", "review"):
        return False
    store = worker.store
    top = store.job(j["parent"]) if j.get("parent") else j
    if not top or top.get("followup"):
        return False
    rec = store.get(KEY % top["id"])
    if not isinstance(rec, dict) or not rec.get("make"):
        return False
    asked = rec.get("asked")
    if asked:   # 이미 물었다: 답을 본다
        a = store.ask(asked)
        if a and a["status"] == "pending":
            return True
        near = rec.get("near", True)
        if a and (a["status"] == "denied" or (a["status"] == "expired" and not near)):
            _put_aside(worker, store, top, rec, "메모에 담아 두고 지금은 시작하지 않았어요." if a["status"] == "denied"
                       else "곁가지라 답을 기다리다 메모에 담아 뒀어요.")
            return True
        return False
    if rec.get("short") or _short(store, top):
        if not rec.get("short"):   # 한 번 정하면 도중에 어림이 바뀌어도 멈춰 세우지 않는다
            rec["short"] = True
            store.set(KEY % top["id"], rec)
        return False
    side, rows, est_text = card(store, top, rec)
    yes = YES_NEAR if side["near"] else YES_SIDE
    more = {"say": side["text"], "brief": rows, "side": side, "yes_label": yes, "no_label": NO,
            "fix_label": "이렇게 고쳐서",   # 대조 305: 한 줄 적어 POST /ask/{id} {"allow": true, "fix": …} → 지시에 붙이고 시작
            "does": ["%s: %s" % (r["k"], r["v"]) for r in rows if r["k"] != "더 나은 길"][:4],
            "if_yes": "지금 시작해요.", "if_no": "일을 멈추고 맡긴 말을 메모에 담아 둬요. 메모에서 언제든 다시 맡길 수 있어요.",
            "brief_of": top["id"]}
    wait = max(60, int(float(config.get().get("ask_wait_min") or 60) * 60))
    why = "새로 만드는 일이라 시작하기 전에 다섯 줄로 정리했어요. " + (
        "답이 없으면 그대로 시작해요." if side["near"] else "답이 없으면 메모에 담아 둬요.")
    # brief-514 what 에 첫 줄과 다섯 줄을 모두 싣는다: 다섯 줄 칸(brief)을 아직 모르는 앱(아이폰·맥)은 what 만 보여 준다. 웹은 brief 가 있으면 what 을 쓰지 않는다
    what = "\n".join([side["text"]] + ["%s: %s" % (r["k"], r["v"]) for r in rows])
    aid = store.add_ask(KIND, "시작하기 전에 볼까요", what, top["title"], job_id=top["id"], blocking=True, timeout=wait,
                        why=why, more=more)
    rec.update(asked=aid, near=side["near"])
    store.set(KEY % top["id"], rec)
    with suppress(ValueError, TypeError):   # 어림 카드가 같은 일에 또 묻지 않게 같은 카드로 친다
        est = json.loads(top["est"]) if top.get("est") else None
        if isinstance(est, dict) and not est.get("asked"):
            est["asked"] = aid
            store.update_job(top["id"], quiet=True, est=json.dumps(est, ensure_ascii=False))
    return True


def public(more):
    """화면용: 확인 카드의 more 에서 브리프 칸만 (store.state 가 asks[] 에 싣는다)."""
    out = {}
    if not isinstance(more, dict):
        return out
    if more.get("fix_label"):
        out["fix_label"] = more["fix_label"]
    rows = more.get("brief")
    if isinstance(rows, list):
        out["brief"] = [{"k": _s(r.get("k"), 12), "v": _s(r.get("v"), 110)} for r in rows if isinstance(r, dict) and r.get("v")][:5]
    if isinstance(more.get("side"), dict):
        out["side"] = {"near": bool(more["side"].get("near")), "text": _s(more["side"].get("text"), 80)}
    for k in ("yes_label", "no_label"):
        if isinstance(more.get(k), str) and more[k].strip():
            out[k] = _s(more[k], 12)
    return out
