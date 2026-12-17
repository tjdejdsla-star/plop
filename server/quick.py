# -*- coding: utf-8 -*-
"""quick-1211 빠른 말 (대조 513): 자주 맡기는 말을 저장해 두고 눌러서 맡긴다.

compose2-1211 의 '자주 쓰는 부탁'(compose.py, store 칸 "snippets", GET/POST /snippets)과 한 저장소를 쓴다.
/snippets 가 본 길이고, /quick 은 그 위에 고치기·차례·프로젝트·바로 맡기기·되풀이 제안만 더한 얇은 길.

API
  GET  /quick                 → {items: [{id, text, name, at, project?}], suggest: [{text, n}]}  (지난 30일 부탁에서 두 번 넘게 되풀이한 말 세 개쯤)
  POST /quick {text, project?}         → 더한 것 (= POST /snippets + project)
  POST /quick/<id> {text?, project?}   → 고친 것
  POST /quick/<id>/delete              → {ok}   (= POST /snippets/<id>/delete)
  POST /quick/order {ids: [...]}       → 차례 바꾸기
  POST /quick/<id>/run {perm?, site?}  → 맡기기(POST /capture 와 같은 길·같은 답)
"""
from __future__ import annotations
import re, threading, time

import compose

_lock = threading.Lock()
_S = {"store": None}


def _st():
    return _S["store"]


def items():
    return compose.snippets(_st())


def _save(lst):
    _st().set(compose.SNIP, lst)
    _st().changed()


def _text(t):
    t = " ".join(str(t or "").split()) if "\n" not in str(t or "") else str(t).strip()
    if not t:
        raise ValueError("말이 비어 있어요.")
    return t[:2000]


def _proj(p):
    p = " ".join(str(p or "").split())[:80]
    return p or None


def add(text, project=None):
    with _lock:
        it = compose.add_snippet(_st(), _text(text))["item"]
        if _proj(project):
            lst = items()
            for x in lst:
                if x["id"] == it["id"]:
                    x["project"] = it["project"] = _proj(project)
            _save(lst)
        return it


def edit(qid, d):
    with _lock:
        lst = items()
        for it in lst:
            if it["id"] == qid:
                if "text" in d:
                    it["text"] = _text(d["text"])
                    it["name"] = it["text"].split("\n")[0][:30]
                if "project" in d:
                    if _proj(d["project"]):
                        it["project"] = _proj(d["project"])
                    else:
                        it.pop("project", None)
                _save(lst)
                return it
    raise LookupError("그 빠른 말이 없어요.")


def delete(qid):
    with _lock:
        try:
            compose.del_snippet(_st(), qid)
        except KeyError:
            raise LookupError("그 빠른 말이 없어요.")


def order(ids):
    if not isinstance(ids, list):
        raise ValueError("ids 는 목록이에요.")
    with _lock:
        lst = items()
        by = {x["id"]: x for x in lst}
        out = [by.pop(i) for i in ids if i in by]
        out += [x for x in lst if x["id"] in by]
        _save(out)
        return out


def suggest(store, n=3):
    have = {compose._norm(x["text"]) for x in items()}
    since = time.time() - 30 * 86400
    try:
        rows = store.q("SELECT raw FROM jobs WHERE created>? AND raw IS NOT NULL AND IFNULL(kind,'') IN ('','quick') AND parent IS NULL", (since,))
    except Exception:
        return []
    cnt = {}
    for r in rows:
        t = " ".join(str(r["raw"] or "").split())
        t = re.sub(r"^(?:[-*•·]+|\d{1,2}[.)])\s*", "", t)   # fix4-1211 여러 줄 할 일에서 나뉜 줄의 머리표·구분선은 빼기
        if len(re.findall(r"[가-힣A-Za-z]", t)) * 2 < len(t.replace(" ", "")):
            continue
        if 4 <= len(t) <= 80 and not t.startswith("[") and compose._norm(t) not in have:
            cnt[t] = cnt.get(t, 0) + 1
    top = sorted(((c, t) for t, c in cnt.items() if c >= 2), key=lambda x: (-x[0], x[1]))[:n]
    return [{"text": t, "n": c} for c, t in top]


def install(srv):
    Bad = srv.Bad
    _S["store"] = srv.STORE

    def r_list(h, qs):
        return {"items": items(), "suggest": suggest(srv.STORE)}

    def r_add(h, qs):
        d = h.body()
        try:
            return add(d.get("text"), d.get("project"))
        except ValueError as e:
            raise Bad(400, str(e))

    def r_edit(h, qs, qid):
        try:
            return edit(qid, h.body())
        except ValueError as e:
            raise Bad(400, str(e))
        except LookupError as e:
            raise Bad(404, str(e))

    def r_del(h, qs, qid):
        try:
            delete(qid)
        except LookupError as e:
            raise Bad(404, str(e))
        return {"ok": True}

    def r_order(h, qs):
        try:
            return {"items": order(h.body().get("ids"))}
        except ValueError as e:
            raise Bad(400, str(e))

    def r_run(h, qs, qid):
        d = h.body()
        it = [x for x in items() if x["id"] == qid]
        if not it:
            raise Bad(404, "그 빠른 말이 없어요.")
        body = {"text": it[0]["text"], "from": "hub"}
        if it[0].get("project"):
            body["project"] = it[0]["project"]
        for k in ("perm", "site"):
            if isinstance(d.get(k), str):
                body[k] = d[k]
        h.body = lambda *a, **k: dict(body)   # POST /capture 와 같은 길로
        return srv.H.r_capture(h, {})

    srv.ROUTES += [(r"/quick", "GET", r_list), (r"/quick", "POST", r_add), (r"/quick/order", "POST", r_order),
                   (r"/quick/([A-Za-z0-9]+)", "POST", r_edit), (r"/quick/([A-Za-z0-9]+)/delete", "POST", r_del),
                   (r"/quick/([A-Za-z0-9]+)/run", "POST", r_run)]
    return True
