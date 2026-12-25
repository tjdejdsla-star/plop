# -*- coding: utf-8 -*-
"""시작 전 브리프 카드 (brief-523, 2026-12-10 사용자 "plop 개선안 1단계대로 새로 만들기 일에만 뜨는 시작 전 다섯 줄 브리프와 곁가지 거르기를 한 카드로").

'새로 만들기' 일(없던 앱·기능·화면·도구·문서 틀을 새로 만들어 내는 일)만 시작하기 전에 한 번 멈춰 세운다.
조회·답하기·고치기·정리·이어서 시키기는 지금처럼 바로 간다.

묻는 때: 앱이나 기능을 만드는 일, 여러 갈래로 나눌 큰 일, 남은 한도를 넘을 수 있는 일, 더 좋은 방법이 있는 일.
그림이나 문서처럼 파일 하나가 새로 생기고 마는 일과 금방 끝날 일은 묻지 않고 바로 시작한다(2026-12-25).

카드 한 장
  한 줄  끝나면 생기는 것
  줄들   더 좋은 방법 / 만들 것 / 걸리는 시간   (알려 줄 것이 없는 줄은 없다)
  단추   "만들기"(하는 일의 이름) / "나중에"
         나중에 = 일을 그만두고 맡긴 말을 메모에 담는다(메모가 곱씹다 때가 되면 다시 꺼내 묻는다).
  답이 없으면  맡긴 말이니 그대로 시작한다(기다리는 시간은 설정 ask_wait_min).

줄은 일을 나누는 AI 가 나눌 때 함께 적는다(prompts/plan.md 의 make·brief). 따로 AI 를 부르지 않는다.
걸리는 시간만 시작할 때 estimate 로 새로 어림한다.

저장: kv "brief:<일 번호>" = {"make", "goal", "better", "scope", "asked"?}
설정(config "brief"): {"on": true, "short_min": 10}. on 이 false 면 카드를 내지 않는다.
  short_min: 길어도 이 시간(분) 안에 끝날 것으로 어림한 작은 일은 카드 없이 바로 시작한다(2026-12-22 사용자 "짧은 일은 바로 시작"). 0 이면 늘 묻는다.
  허락 설정의 '모두 맡기기'와는 따로다. 이 카드는 권한을 묻는 것이 아니라 시작 전에 한 번 멈추는 브레이크라서다.
화면: asks[] 의 kind "시작 전", 칸 brief=[{k,v}]·yes_label·no_label (옛 화면은 say·does·if_yes·if_no 로 그대로 읽힌다).
      줄의 need.acts 단추 이름도 yes_label·no_label 을 따른다(flow.py).
"""
from __future__ import annotations
from contextlib import suppress

import oops  # c1-1210
import json, re

import config
import plainask

KIND = "시작 전"
KEY = "brief:%d"
ROWS = ("끝나면 생기는 것", "더 좋은 방법", "만들 것", "걸리는 시간")
NO = "나중에"
TOLD = "바꿀 점을 말해서 시작"   # 단추를 누른 것이 아니므로 대화에 답으로 남기지 않는다(flow._human_ask)
OVER = "남은 한도보다 많을 수 있어요"
_DO = re.compile(r"(만들|짜|넣|붙이|그리|쓰|바꾸|고치|옮기|하)기$")   # 하는 일의 이름으로 끝난 제목
_JOSA = re.compile(r"([을를이가은는에의도로]|에서|부터|까지)$")
_NONE = re.compile(r"(따로\s*)?(없|보이지 않)\S*\.?$")   # 더 좋은 방법이 없다는 말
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


def _worth(store, j, rec):
    """멈춰 물을 만한 일인가. 금방 끝날 일은 아니고, 코드 일이거나 크거나 한도를 넘을 수 있거나 더 좋은 방법이 있을 때만 묻는다. 길게 잡은 어림으로 본다."""
    e = {}
    with oops.quiet():
        import estimate
        e = estimate.for_job(store, j)
    heavy = e.get("big") or e.get("over") or e.get("warn")
    most = (e.get("time") or {}).get("max")
    if most and most <= settings()["short_min"] * 60 and not heavy:
        return False
    return bool(heavy or rec.get("better") or rec.get("fix") or j.get("need") == "code" or j.get("kind") == "project")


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
    better = _s(b.get("better"))
    rec = {"make": True, "goal": _s(b.get("goal")), "better": "" if _NONE.match(better) else better, "scope": _s(b.get("scope")), "fix": bool(fix)}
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


def card(store, j, rec):
    """카드에 실을 줄 [{k, v}]. 첫 줄은 끝나면 생기는 것, 나머지는 알려 줄 것이 있는 줄만."""
    took = ""
    with oops.quiet():
        import estimate
        e = estimate.for_job(store, j)
        took = " · ".join(x for x in (e.get("text"), e.get("warn") and OVER) if x)
    rows = (rec.get("goal") or _s(j.get("title"), 60), rec.get("better"), rec.get("scope"), took)
    return [{"k": k, "v": v} for k, v in zip(ROWS, rows) if v]


def asking(title):
    """'출석 앱 만들기', '출석 앱 만들어 줘' → ('출석 앱을 만들까요?', '만들기')"""
    title = re.sub(r"\s*줘(요)?$", "", _s(title, 80).rstrip("."))
    title = (plainask.stem(title) + "기") if plainask.stem(title) else title
    if not _DO.search(title) or " " not in title:
        return title + ", 시작할까요?", "시작하기"
    what, act = title.rsplit(" ", 1)
    if re.search(r"[가-힣]$", what) and not _JOSA.search(what):
        what += "을" if (ord(what[-1]) - 0xAC00) % 28 else "를"
    return "%s %s" % (what, plainask.shall(act[:-1])), act


def words(a, m):
    """확인 한 줄 → 내 차례 카드의 (물음, 한 줄, 접어 둘 글)."""
    rows = {r["k"]: r["v"] for r in m.get("brief") or [] if isinstance(r, dict) and r.get("v") and r.get("k")}
    stop = lambda s: s + ("" if not s or s[-1] in ".!?" else ".")
    took = rows.get(ROWS[3], "").split(" · ")   # 어림은 "3~5분 · 5시간 한도의 2%"
    line = " ".join(x for x in (stop(rows.get(ROWS[0]) or str(m.get("say") or "")), took[0] and took[0] + " 걸려요.") if x)
    if rows.get(ROWS[1]):
        line += "\n%s: %s" % (ROWS[1], rows[ROWS[1]])
    if OVER in took:
        line += "\n%s." % OVER
    return asking(a["frm"])[0], line, "\n".join("%s: %s" % (k, rows[k]) for k in ROWS[2:] if rows.get(k) and (k != ROWS[3] or len(took) > 1))


@oops.give(None)
def go(store, jid):
    """시작 전 카드가 떠 있는 일에 바꿀 점을 말했다: 바꿔서 시작하라는 말이다."""
    rec = store.get(KEY % jid)
    asked = isinstance(rec, dict) and rec.get("asked")
    if asked and (store.ask(asked) or {}).get("status") == "pending":
        store.decide(asked, True, note=TOLD)


def _put_aside(worker, store, top, rec, why):
    """나중에 하기: 맡긴 말을 메모에 담고 일을 그만둔다. 한 일에 한 번만 담는다(미션이 여럿이어도)."""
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
    import lastask
    if lastask.on(store, top["id"], top):   # super-end-1225 Super 는 시작 전에도 묻지 않는다
        return False
    rec = store.get(KEY % top["id"])
    if not isinstance(rec, dict) or not rec.get("make"):
        return False
    asked = rec.get("asked")
    if asked:   # 이미 물었다: 답을 본다
        a = store.ask(asked)
        if a and a["status"] == "pending":
            return True
        if a and a["status"] == "denied":
            _put_aside(worker, store, top, rec, "나중에 하기로 하고 메모에 담아 뒀어요.")
            return True
        return False
    if rec.get("go") or not _worth(store, top, rec):
        if not rec.get("go"):   # 한 번 정하면 도중에 어림이 바뀌어도 멈춰 세우지 않는다
            rec["go"] = True
            store.set(KEY % top["id"], rec)
        return False
    rows = card(store, top, rec)
    more = {"say": rows[0]["v"], "brief": rows, "yes_label": asking(top["title"])[1], "no_label": NO,
            "fix_label": "이렇게 고쳐서",   # 대조 305: 한 줄 적어 POST /ask/{id} {"allow": true, "fix": …} → 지시에 붙이고 시작
            "does": ["%s: %s" % (r["k"], r["v"]) for r in rows if r["k"] != ROWS[1]][:4],
            "if_yes": "바로 시작해요.", "if_no": "메모에 담아 두고, 때가 되면 다시 여쭤봐요.",
            "brief_of": top["id"]}
    wait = max(60, int(float(config.get().get("ask_wait_min") or 60) * 60))
    why = "새로 만드는 일이라 시작하기 전에 정리했어요. 답이 없으면 그대로 시작해요."
    # brief-514 what 에 줄을 모두 싣는다: 줄 칸(brief)을 아직 모르는 앱(아이폰·맥)은 what 만 보여 준다. 웹은 brief 가 있으면 what 을 쓰지 않는다
    what = "\n".join("%s: %s" % (r["k"], r["v"]) for r in rows)
    aid = store.add_ask(KIND, "시작하기 전에 볼까요", what, top["title"], job_id=top["id"], blocking=True, timeout=wait,
                        why=why, more=more)
    rec["asked"] = aid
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
    for k in ("yes_label", "no_label"):
        if isinstance(more.get(k), str) and more[k].strip():
            out[k] = _s(more[k], 12)
    return out
