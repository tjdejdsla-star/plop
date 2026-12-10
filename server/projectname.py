# -*- coding: utf-8 -*-
"""프로젝트 이름 바꾸기 (2026-12-01 사용자 "프로젝트 이름 수정 가능하게, 수정하면 아이콘도 자동으로").

아이폰 서랍·프로젝트 화면은 일의 topic(없으면 cat)으로 프로젝트를 묶는다. 이름을 바꾸면
그 이름으로 묶이던 일(jobs)과 끝낸 일(done)의 topic 을 새 이름으로 옮긴다. 아이콘은 아이폰이 이름에서 고르므로 따로 저장하지 않는다.
같은 이름이 이미 있으면 두 프로젝트가 하나로 합쳐진다(그대로 둔다: 사람이 원한 것).

POST /projects/rename {"from": "옛 이름", "to": "새 이름"} → {"ok": true, "from", "to", "jobs": n, "done": n}
server.py 에는 install 한 줄만 붙인다(없거나 잘못돼도 플롭은 그대로 돈다).
"""
from __future__ import annotations

MAX = 40


def clean(name):
    s = " ".join(str(name or "").split())
    return s[:MAX]


def rename(store, old, new):
    old, new = clean(old), clean(new)
    if not old or not new:
        raise ValueError("이름이 비어 있어요.")
    if old == new:
        return {"ok": True, "from": old, "to": new, "jobs": 0, "done": 0}
    # plopfix-312: topic 이 비어 있는 프로젝트 없는 일이 분류명(cat)만으로 다른 프로젝트에 딸려가지 않게 topic 일치만 바꾼다
    where = "topic=?"
    with store.lock:
        cur = store.db.execute("UPDATE jobs SET topic=? WHERE " + where, (new, old))
        nj = cur.rowcount
        cur = store.db.execute("UPDATE done SET topic=? WHERE " + where, (new, old))
        nd = cur.rowcount
    store.changed()
    return {"ok": True, "from": old, "to": new, "jobs": max(0, nj), "done": max(0, nd)}


def install(store, routes, bad):
    def r_rename(h, qs, *g):
        d = h.body()
        try:
            return rename(store, d.get("from"), d.get("to"))
        except ValueError as e:
            raise bad(400, str(e))

    routes.append((r"/projects/rename", "POST", r_rename))
