# -*- coding: utf-8 -*-
"""맡기기 묶음 (ai3-1211, 대조 2차 03: 263). 끝난 일에서 '이 방식 저장' → AI·모델·노력·권한이 이름으로 남고,
작성칸에서 고르면 POST /capture {preset} 로 그대로 맡긴다.

이미 있던 것과 합친 모양: 맡기는 길은 그대로(capture 의 engine·perm, 일마다 바꾸기 WORKER.configure_job).
plop 의 분배(alloc)는 묶음을 고르지 않은 부탁에서 그대로 돈다(사용자가 고른 묶음만 앞선다).

API
  GET  /presets                       → {"items": [{name, engine, model, effort, perm, from_job, at}]}
  POST /presets {name, job?} 또는 {name, engine, model?, effort?, perm?}
  POST /presets/<이름>/delete
"""
from __future__ import annotations

import oops  # c1-1210
import time

KEY = "presets"
MAX = 20


def items(store):
    v = store.get(KEY, None) or []
    return [x for x in v if isinstance(x, dict) and x.get("name")]


def get(store, name):
    for x in items(store):
        if x["name"] == name:
            return x
    return None


def _perm_of_job(jid):
    """그 일에 정해 둔 단계(그 일·부탁·줄에 따로 고른 것만, 기본 단계는 묶음에 넣지 않음)."""
    try:
        import permmode
        lv, why = permmode.of_job(int(jid))
        return lv if why in ("job", "entry", "thread") else None
    except Exception as _oops_e:
        oops.note(_oops_e)
    return None


def save(store, d):
    import engines
    name = " ".join(str(d.get("name") or "").split())[:24]
    if not name:
        raise ValueError("이름이 필요해요.")
    rec = {"name": name, "at": time.time()}
    if d.get("job") is not None:
        j = store.job(int(d["job"]))
        if not j:
            raise KeyError(d["job"])
        rec.update(engine=j.get("engine"), model=j.get("model"), effort=j.get("effort"), from_job=j["id"])
        p = d.get("perm") or _perm_of_job(j["id"])
        if p:
            rec["perm"] = p
    else:
        for k in ("engine", "model", "effort", "perm"):
            if isinstance(d.get(k), str) and d[k].strip():
                rec[k] = d[k].strip()[:40]
    if not rec.get("engine") or not engines.get(rec["engine"]):
        raise ValueError("쓸 AI 를 알 수 없어요.")
    if rec.get("perm"):
        import permmode
        rec["perm"] = permmode.norm(rec["perm"])
        if not rec["perm"]:
            rec.pop("perm")
    lst = [x for x in items(store) if x["name"] != name]
    lst.insert(0, {k: v for k, v in rec.items() if v not in (None, "")})
    store.set(KEY, lst[:MAX])
    store.changed()
    return {"ok": True, "item": lst[0]}


def delete(store, name):
    lst = items(store)
    if not any(x["name"] == name for x in lst):
        raise KeyError(name)
    store.set(KEY, [x for x in lst if x["name"] != name])
    store.changed()
    return {"ok": True}


def apply(d, pre):
    """capture 몸통에 묶음을 채운다(사용자가 같이 보낸 값이 앞선다)."""
    d = dict(d)
    if pre.get("engine") and not d.get("engine"):
        d["engine"] = pre["engine"]
    if pre.get("perm") and not d.get("perm"):
        d["perm"] = pre["perm"]
    return d


def after(worker, out, pre, engine=None):
    """맡긴 일마다 모델·노력을 묶음대로. 사용자가 다른 AI(engine)를 골랐으면 손대지 않는다:
    묶음의 AI 로 다시 바꿔 버리던 것(12-17 점검 중간)."""
    if not (pre.get("model") or pre.get("effort")):
        return
    if engine and pre.get("engine") and engine != pre["engine"]:
        return
    ids = [p.get("id") for p in (out.get("parts") or []) if isinstance(p, dict) and isinstance(p.get("id"), int)]
    q = out.get("quick") if isinstance(out.get("quick"), dict) else {}
    if isinstance(q.get("job"), int):
        ids.append(q["job"])
    for jid in ids:
        try:
            worker.configure_job(jid, engine=pre.get("engine"), model=pre.get("model"), effort=pre.get("effort"), rerun=False)
        except Exception as _oops_e:
            oops.note(_oops_e)
    out["preset"] = pre["name"]


def install(srv):
    store, Bad = srv.STORE, srv.Bad

    def r_save(h, qs, *g):
        try:
            return save(store, h.body() or {})
        except KeyError:
            raise Bad(404, "그런 일이 없어요.")
        except ValueError as e:
            raise Bad(400, str(e))

    def r_del(h, qs, name):
        import urllib.parse
        try:
            return delete(store, urllib.parse.unquote(name))
        except KeyError:
            raise Bad(404, "그런 묶음이 없어요.")

    srv.ROUTES += [(r"/presets", "GET", lambda h, qs, *g: {"items": items(store)}), (r"/presets", "POST", r_save),
                   (r"/presets/([^/]+)/delete", "POST", r_del)]
    return True
