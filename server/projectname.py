# -*- coding: utf-8 -*-
"""프로젝트 이름 바꾸기 (2026-12-01 사용자 "프로젝트 이름 수정 가능하게, 수정하면 아이콘도 자동으로").

아이폰 서랍·프로젝트 화면은 일의 topic(없으면 cat)으로 프로젝트를 묶는다. 이름을 바꾸면
그 이름으로 묶이던 일(jobs)과 끝낸 일(done)의 topic 을 새 이름으로 옮긴다. 아이콘은 아이폰이 이름에서 고르므로 따로 저장하지 않는다.
같은 이름이 이미 있으면 두 프로젝트가 하나로 합쳐진다(그대로 둔다: 사람이 원한 것).

POST /projects/rename {"from": "옛 이름", "to": "새 이름"} → {"ok": true, "from", "to", "jobs": n, "done": n}
server.py 에는 install 한 줄만 붙인다(없거나 잘못돼도 플롭은 그대로 돈다).
"""
from __future__ import annotations
import oops

MAX = 40


def clean(name):
    s = " ".join(str(name or "").split())
    return s[:MAX]


def carry(store, old, new):
    """이름으로 적어 둔 것(폴더와 규칙, 권한, 알림 끄기, MCP, 저장한 부탁, 예약과 신호, 기억 한 장)도 새 이름으로. 합칠 때는 새 이름의 것이 이긴다."""
    import config, permmode
    merged = bool(store.q("SELECT 1 FROM projects WHERE name=?", (new,)))
    conf = config.get()
    with oops.quiet():
        import siteopts
        siteopts.rename_rules(old, new)
    with oops.quiet():
        levels = dict(conf.get("perm_projects") or {})
        if old in levels:
            was = levels.pop(old)
            if merged:   # 합치면서 어느 쪽 일의 권한도 넓어지지 않게 좁은 쪽으로
                was = min(filter(None, map(permmode.norm, (was, levels.get(new) or permmode.stored(conf)))), key=permmode.ORDER.index)
            config.save({"perm_projects": dict(levels, **{new: was})})
    with oops.quiet():
        import notice
        notice.rename_project(old, new)
    with oops.quiet():
        kit = dict(conf.get("job_kit") or {})
        pick = dict(kit.get("mcp_pick") or {})
        if "project:" + old in pick:
            pick.setdefault("project:" + new, pick["project:" + old])
            del pick["project:" + old]
            config.save({"job_kit": dict(kit, mcp_pick=pick)})
    with oops.quiet():
        import compose
        saved = compose.snippets(store)
        if any(x.get("project") == old for x in saved):
            store.set(compose.SNIP, [dict(x, project=new) if x.get("project") == old else x for x in saved])
    for table in ("sched", "signals"):
        with oops.quiet():
            store.x("UPDATE %s SET project=? WHERE project=?" % table, (new, old))
    with oops.quiet():
        import memsheet
        memsheet.rename_project(old, new)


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
    with oops.quiet():
        carry(store, old, new)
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
