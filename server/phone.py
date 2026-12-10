# -*- coding: utf-8 -*-
"""phone-1203: 아이폰 일꾼 통로. plop 의 일 AI 가 아이폰에서만 할 수 있는 동작(아이폰 캘린더·미리 알림·연락처·사진,
문자·메일 작성 창, 단축어)을 줄의 내 차례(need.kind "phone")로 올리고, 사람이 앱에서 단추를 누르면 앱이 실행해
POST /phone/result 로 결과를 돌려준다. 읽은 결과는 그 일에 이어서 시켜 하던 일을 끝내게 한다.

계기(2026-12-04 00:30 KST 사용자): "아이폰 메모·캘린더·메일·연락처·문자·사진·사파리에 다 접근 가능하게" → 결정 카드 "되는 것부터 넣기".
약속은 앱 원본 담당과 맞춤(API.md 끝 절):
- need = {"kind":"phone", "text", "sub", "acts":[{"id":"run","label","phone":{"op","args","back":{"path":"/phone/result"}}},
          {"id":"skip","label":"하지 않기","call":{"path":"/phone/<n>/skip","body":{}}}], "ref":"phone:<n>", "step"}
- 앱은 사람이 누를 때만 실행한다. 서버·AI 가 대신 누르는 길은 없다.
- POST /phone/result {"ref","thread","op","ok","data","error"} → 그 부탁을 풀고 일을 잇는다.
- 일 AI 는 결과 끝에 "아이폰: op | {args JSON} | 한 문장" 줄을 적는다(prompts/work.md).
막힌 것(받은 문자, 메일 앱 내용, 메모 내용, 사파리 기록)은 op 가 없다.
"""
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json
import re
import sys
import threading
import time

KEY = "phone_asks"
MAX_KEEP = 300
MAX_PER_JOB = 5
LINE = re.compile(r"^\s*(?:아이폰|iPhone)(?:에서 할 일)?\s*[:：]\s*(.+)$", re.M | re.I)

# op → (단추 이름, 읽기인가)
OPS = {
    "calendar.read": ("일정 보기", True),
    "calendar.add": ("캘린더에 넣기", False),
    "reminders.read": ("미리 알림 보기", True),
    "reminders.add": ("미리 알림에 넣기", False),
    "reminders.done": ("끝냄으로 표시", False),
    "contacts.find": ("연락처 찾기", True),
    "photos.find": ("사진 찾기", True),
    "photos.album": ("앨범에 모으기", False),
    "photos.delete": ("사진 지우기", False),
    "message.compose": ("문자 쓰기", False),
    "mail.compose": ("메일 쓰기", False),
    "shortcut.run": ("단축어 실행", False),
}
NEED_ARGS = {
    "calendar.read": ("from", "to"), "calendar.add": ("title", "start"), "reminders.add": ("title",),
    "reminders.done": ("id",), "contacts.find": ("query",), "photos.album": ("name", "ids"), "photos.delete": ("ids",),
    "message.compose": ("to", "body"), "mail.compose": ("to", "subject", "body"), "shortcut.run": ("name",),
}
BACK = {"path": "/phone/result"}
_lock = threading.RLock()


def _now():
    return time.time()


def _plain(s, n=80):
    s = " ".join(str(s or "").replace("**", "").replace("`", "").split())
    return s if len(s) <= n else s[:n - 1].rstrip() + "…"


def _all(store):
    v = store.get(KEY) or []
    return v if isinstance(v, list) else []


def _save(store, items):
    store.set(KEY, items[-MAX_KEEP:])


def parse(text):
    """결과 글의 "아이폰: op | {json} | 한 문장" 줄들 → [(op, args, 문장)]. 모양이 틀린 줄은 버린다."""
    out = []
    dec = json.JSONDecoder()
    for raw in LINE.findall(text or ""):
        head, _, rest = raw.partition("|")
        op = head.strip().strip("`").lower()
        if op not in OPS:
            continue
        rest = rest.strip()
        args, tail = {}, rest
        i = rest.find("{")
        if i >= 0:
            try:
                args, end = dec.raw_decode(rest[i:])
                tail = rest[i + end:]
            except ValueError:
                continue
        if not isinstance(args, dict) or len(json.dumps(args, ensure_ascii=False)) > 4000:
            continue
        if any(not args.get(k) for k in NEED_ARGS.get(op, ())):
            continue
        if op == "photos.find":
            try:
                args["limit"] = max(1, min(50, int(args.get("limit") or 20)))
            except (TypeError, ValueError):
                args["limit"] = 20
        for k in ("to", "ids"):
            if k in args and isinstance(args[k], str):
                args[k] = [args[k]]
        say = _plain(tail.strip().lstrip("|").strip(), 90) or OPS[op][0]
        out.append((op, args, say))
    return out[:MAX_PER_JOB]


def add(store, jid, op, args, text):
    with _lock:
        items = _all(store)
        n = max([int(x.get("id") or 0) for x in items] or [0]) + 1
        items.append({"id": n, "job": int(jid), "op": op, "args": args, "text": text, "label": OPS[op][0],
                      "status": "pending", "at": _now()})
        _save(store, items)
    return n


def add_from_result(store, jid, text):
    """같은 일에 같은 동작·같은 값이 이미 있으면(이어서 시킨 결과가 앞 줄을 되풀이) 다시 올리지 않는다."""
    have = {(x.get("op"), json.dumps(x.get("args") or {}, sort_keys=True, ensure_ascii=False))
            for x in _all(store) if int(x.get("job") or 0) == int(jid)}
    got = []
    for op, args, say in parse(text):
        key = (op, json.dumps(args, sort_keys=True, ensure_ascii=False))
        if key in have:
            continue
        have.add(key)
        got.append(add(store, jid, op, args, say))
    return got


def get(store, n):
    for x in _all(store):
        if int(x.get("id") or 0) == int(n):
            return dict(x)
    return None


def _set(store, n, **kw):
    with _lock:
        items = _all(store)
        for x in items:
            if int(x.get("id") or 0) == int(n):
                x.update(kw)
        _save(store, items)


def pending_for(store, job_ids):
    ids = {int(j) for j in job_ids or []}
    return [x for x in _all(store) if x.get("status") == "pending" and int(x.get("job") or 0) in ids]


def need_of(x):
    n = int(x["id"])
    return {"kind": "phone", "text": x["text"], "sub": x["text"], "note": None,
            "acts": [{"id": "run", "label": x.get("label") or OPS[x["op"]][0],
                      "phone": {"op": x["op"], "args": x.get("args") or {}, "back": dict(BACK)}},
                     {"id": "skip", "label": "하지 않기", "call": {"path": "/phone/%d/skip" % n, "body": {}}}],
            "ref": "phone:%d" % n, "step": x.get("label") or "아이폰에서 하기"}


def _ref_id(ref):
    m = re.match(r"^\s*phone:(\d+)\s*$", str(ref or ""))
    return int(m.group(1)) if m else None


def _summary(op, data):
    """읽은 결과를 일 AI 에게 넘길 글로(너무 길면 자른다)."""
    s = json.dumps(data if data is not None else {}, ensure_ascii=False)
    return s if len(s) <= 12000 else s[:12000] + " …(잘림)"


def _done_line(x, data):
    op = x["op"]
    d = data if isinstance(data, dict) else {}
    if op in ("message.compose", "mail.compose"):
        r = d.get("result")
        return {"sent": "아이폰에서 보냈어요", "saved": "아이폰에 초안으로 남겼어요", "cancelled": "아이폰에서 보내지 않고 닫았어요"}.get(r, "아이폰에서 작성 창을 열었어요")
    if op == "photos.delete":
        return "아이폰에서 사진 %s장을 지웠어요" % d.get("deleted", "")
    if op == "photos.album":
        return "아이폰 앨범 '%s'에 %s장을 모았어요" % (d.get("album") or (x.get("args") or {}).get("name") or "", d.get("added", ""))
    if op == "shortcut.run":
        return "아이폰에서 단축어를 실행했어요"
    return "아이폰에서 %s 했어요" % (x.get("label") or "")


def install(srv):
    """srv: server 모듈. flow.install 뒤에 부른다."""
    store, Bad, routes, worker = srv.STORE, srv.Bad, srv.ROUTES, srv.WORKER
    import flow

    raw_need = flow._need

    def _need(st, jobs, fam):
        n = raw_need(st, jobs, fam)
        if n:
            return n
        try:
            ids = list(fam or []) or [j["id"] for j in jobs or []]
            p = pending_for(st, ids)
            if p:
                return need_of(p[0])
        except Exception as e:
            sys.stderr.write("[hub] phone need: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return None
    flow._need = _need

    def finish_job(_out, jid, summary, path, result_text=None, *a, **k):
        try:
            j = store.job(jid) or {}
            if j.get("kind") not in ("review", "quick") and result_text:
                if add_from_result(store, jid, result_text):
                    store.changed()
        except Exception as e:
            sys.stderr.write("[hub] phone finish: %s %s\n" % (type(e).__name__, str(e)[:120]))
    hooks.post(store, "finish_job", finish_job, by="phone")

    def _followup(jid, text):
        """끝난 일에 이어서 시킨다 (server.r_job_act 의 followup 과 같음)."""
        j = store.job(jid)
        if not j or j["status"] != "done":
            return False
        pos = (store.q("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')")[0]["m"] or j["pos"]) - 1
        plan = store.append_followup_plan(j, text=text)
        store.update_job(j["id"], status="queued", step=1, followup=text.strip()[:getattr(srv, "MAX_TEXT", 20000)], pos=pos, plan=plan)
        try:
            import dispatch
            dispatch.touch_job_thread(store, j["id"])
        except Exception as _oops_e:
            oops.note(_oops_e)
        worker.wake.set()
        return True

    def r_result(h, qs, *g):
        d = h.body() or {}
        n = _ref_id(d.get("ref"))
        x = get(store, n) if n else None
        if not x:
            raise Bad(404, "그런 아이폰 부탁이 없어요.")
        if x.get("status") != "pending":
            return {"ok": True, "already": x.get("status")}
        ok = bool(d.get("ok"))
        data = d.get("data")
        err = _plain(d.get("error"), 160)
        jid = int(x["job"])
        read = OPS.get(x["op"], ("", False))[1]
        cancelled = isinstance(data, dict) and data.get("result") == "cancelled"
        _set(store, n, status="done" if ok else "failed", done_at=_now(), ok=ok, error=err or None,
             data=(data if len(json.dumps(data, ensure_ascii=False)) <= 20000 else None) if data is not None else None)
        cont = False
        if ok and read:
            cont = _followup(jid, "아이폰에서 '%s' 결과를 받았어요(%s). 이 결과로 하던 일을 이어서 끝내 줘. "
                                  "결과에 없는 것은 지어내지 않는다.\n[아이폰 결과 %s]\n%s" % (x.get("label"), x["text"], x["op"], _summary(x["op"], data)))
            if not cont:
                store.note(jid, "아이폰에서 %s 결과를 받았어요." % x.get("label"), quiet=True)
        elif ok:
            store.note(jid, _done_line(x, data) + (" · " + x["text"] if not cancelled else ""), quiet=True)
        else:
            store.note(jid, "아이폰에서 %s 못 했어요%s" % (x.get("label"), (": " + err) if err else "."), quiet=True)
        store.changed()
        return {"ok": True, "continued": cont}

    def r_skip(h, qs, n):
        x = get(store, int(n))
        if not x:
            raise Bad(404, "그런 아이폰 부탁이 없어요.")
        if x.get("status") == "pending":
            _set(store, int(n), status="skipped", done_at=_now())
            store.note(int(x["job"]), "아이폰에서 %s 하지 않기로 했어요." % x.get("label"), quiet=True)
            store.changed()
        return {"ok": True}

    def r_list(h, qs, *g):
        items = _all(store)
        if (qs.get("all") or [""])[0] not in ("1", "true"):
            items = [x for x in items if x.get("status") == "pending"]
        return {"items": [dict(x, need=need_of(x)) for x in items[-50:]], "ops": sorted(OPS)}

    routes.insert(0, (r"/phone/result", "POST", r_result))
    routes.insert(0, (r"/phone/(\d+)/skip", "POST", r_skip))
    routes.insert(0, (r"/phone", "GET", r_list))
