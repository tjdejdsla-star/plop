"""통합 알림 읽음 기록을 아이폰·맥이 함께 쓰게 (12-03 사용자 "한 곳에서 확인하면 어디서나", 명세 ai-system/알림-한곳에/명세.md 2절).

읽음 ≠ 확인. 끝난 일 확인은 그대로 done.fresh(/jobs/:id/seen)이고, 여기는 알림 화면의 '읽음'만 둔다.
꼴은 앱(RNotifSeen)과 같다: at = 이 시각("YYYY-MM-DD HH:MM:SS", Mac 시각)까지 온 것은 읽음,
asks = 시각이 없는 물음 가운데 읽은 번호. 여러 기기가 보내도 뒤로 가지 않게 at 은 큰 쪽, asks 는 합친다.

GET  /notif/seen → {"at": str|None, "asks": [int], "unread": [str]}
POST /notif/seen {"at": str?, "asks": [int]?, "keys": [str]?} → {"ok": true, "at", "asks", "unread", "changed": bool}
POST /notif/unseen {"key": "done:123"} → 다시 안 읽음으로 (notify1-1211, 대조 583)
  thread:N·done:<일>·job:<일> 이면 그 줄도 끝난 일 목록(/inbox new)에 다시 (583-1211, 답 inbox)
  unread = 읽음 시각(at)보다 앞이어도 안 읽음으로 보일 알림 열쇠들(앱이 쓰는 꼴 그대로, 예 "done:123"·"ask:45"·"msg:7").
  읽으면 앱이 seen 에 keys 로 보내 뺀다. at 만 올려서는 빠지지 않는다(일부러 안 읽음으로 둔 것이니).
한 건 열기는 opened에 종류:번호와 표시 시각을 보낸다. 전체 시각 at은 모두 읽음에서만 보낸다.
state.notif_seen 에도 같은 것을 실어 열린 화면이 바로 따라온다.
"""
import re
import threading
import time

# 같은 시각의 다른 알림까지 읽히지 않게, 직접 연 것만 종류·번호와 그때의 시각으로 구분한다.
_WRITE = threading.RLock()
KEEP_OPENED = 300

KEY = "notif_seen"
KEEP_ASKS = 300
KEEP_UNREAD = 100
_AT = re.compile(r"^\d{4}-\d\d-\d\d \d\d:\d\d(:\d\d)?$")
_KEYRE = re.compile(r"^[a-z]{1,12}:[A-Za-z0-9_.-]{1,40}$")


def get(store):
    v = store.get(KEY, None) or {}
    at = v.get("at") if isinstance(v.get("at"), str) else None
    asks = [int(x) for x in (v.get("asks") or []) if isinstance(x, int) or (isinstance(x, str) and x.isdigit())]
    unread = [str(x) for x in (v.get("unread") or []) if isinstance(x, str) and _KEYRE.match(x)]
    result = {"at": at, "asks": asks, "unread": unread}
    if isinstance(v.get("opened"), dict) and v["opened"]:
        result["opened"] = v["opened"]
    return result


def unseen(store, key):
    with _WRITE:
        return _unseen(store, key)


def _unseen(store, key):
    """알림 하나를 다시 안 읽음으로."""
    key = str(key or "").strip()
    if not _KEYRE.match(key):
        raise ValueError("key")
    cur = get(store)
    moved = _thread_unseen(store, key)   # 583-1211 끝난 일 목록(/inbox new)도 같이
    if key in cur["unread"]:
        if moved:
            store.changed()
        return dict(cur, changed=moved, inbox=moved)
    un = (cur["unread"] + [key])[-KEEP_UNREAD:]
    store.set(KEY, dict(cur, unread=un))
    store.changed()
    return dict(cur, unread=un, changed=True, inbox=moved)


def _thread_unseen(store, key):
    """thread:N · done:<일> · job:<일> 이면 그 줄을 다시 '새 결과'로(줄의 마지막 끝난 일 fresh=1, 줄 seen_at 비움)."""
    kind, _, n = key.partition(":")
    if kind not in ("thread", "done", "job") or not n.isdigit():
        return False
    n = int(n)
    try:
        if kind == "thread":
            tid = n
        else:
            find = lambda jid: store.q("SELECT thread FROM thread_items WHERE kind='job' AND ref=? ORDER BY rowid DESC LIMIT 1", (jid,))
            r = find(n)
            if not r:   # 나눠 돈 하위 일이면 부모 일의 줄
                par = store.q("SELECT parent FROM jobs WHERE id=?", (n,))
                r = find(par[0]["parent"]) if par and par[0]["parent"] else []
            if not r:
                return False
            tid = r[0]["thread"]
        last = store.q("SELECT d.job_id FROM done d JOIN thread_items i ON i.kind='job' AND i.ref=d.job_id "
                       "WHERE i.thread=? ORDER BY d.at DESC LIMIT 1", (tid,))
        if not last:
            return False
        store.x("UPDATE done SET fresh=1 WHERE job_id=?", (last[0]["job_id"],))
        store.x("UPDATE threads SET seen_at=NULL WHERE id=?", (tid,))
        return True
    except Exception as _oops_e:
        import oops
        oops.note(_oops_e)
        return False


def mark(store, at=None, asks=None, keys=None, opened=None):
    with _WRITE:
        return _mark(store, at, asks, keys, opened)


def _mark(store, at, asks, keys, opened):
    if opened is not None:
        if not isinstance(opened, dict) or len(opened) > KEEP_OPENED:
            raise ValueError("opened")
        for k, stamp in opened.items():
            if not isinstance(k, str) or not _KEYRE.fullmatch(k) or not isinstance(stamp, str) or not _AT.fullmatch(stamp):
                raise ValueError("opened")
    cur = get(store)
    nat = cur["at"]
    if at is not None:
        if not isinstance(at, str) or not _AT.match(at.strip()):
            raise ValueError("at")
        at = at.strip()
        if len(at) == 16:
            at += ":00"
        cap = time.strftime("%Y-%m-%d %H:%M:%S", time.localtime(time.time() + 300))
        if at > cap:   # 앞선 기기 시계·잘못된 값이 미래로 굳어 새 알림을 모두 읽음으로 만들던 것(12-17 점검 중간)
            at = cap
        if nat is not None and nat > cap:   # 이미 미래로 굳은 값도 풀어 준다
            nat = None
        if nat is None or at > nat:
            nat = at
    ids = set(cur["asks"])
    for x in asks or []:
        if isinstance(x, bool):
            continue
        if isinstance(x, int) or (isinstance(x, str) and x.isdigit()):
            ids.add(int(x))
    nasks = sorted(ids)[-KEEP_ASKS:]
    gone = {str(k) for k in (keys or []) if isinstance(k, str)}
    nun = [k for k in cur["unread"] if k not in gone]
    marks = dict(cur.get("opened", {}))
    for k, stamp in (opened or {}).items():
        marks[k] = max(marks.get(k, ""), stamp if len(stamp) == 19 else stamp + ":00")
    # 모두 읽음 이전의 개별 기록은 불필요하다. 안 읽음 표시는 별도로 유지한다.
    marks = {k: v for k, v in marks.items() if v > (nat or "")}
    val = {"at": nat, "asks": nasks, "unread": nun}
    if marks:
        val["opened"] = dict(sorted(marks.items(), key=lambda x: x[1])[-KEEP_OPENED:])
    if val != cur:
        store.set(KEY, val)
        store.changed()
    return dict(val, changed=val != cur)


def install(store, routes, bad):
    def r_get(h, qs):
        return get(store)

    def r_set(h, qs):
        d = h.body() or {}
        asks = d.get("asks")
        if asks is not None and not isinstance(asks, list):
            raise bad(400, "asks 는 번호 목록이어야 해요.")
        keys = d.get("keys")
        if keys is not None and not isinstance(keys, list):
            raise bad(400, "keys 는 글 목록이어야 해요.")
        try:
            out = mark(store, d.get("at"), asks, keys, d.get("opened"))
        except ValueError as err:
            if str(err) == "opened":
                raise bad(400, "opened에는 알림 번호와 읽은 항목의 시각이 필요해요.")
            raise bad(400, "at 은 'YYYY-MM-DD HH:MM:SS' 꼴이어야 해요.")
        return dict(out, ok=True)

    def r_unseen(h, qs):
        d = h.body() or {}
        try:
            out = unseen(store, d.get("key"))
        except ValueError:
            raise bad(400, "key 는 'done:123' 같은 꼴이어야 해요.")
        return dict(out, ok=True)

    routes += [(r"/notif/seen", "GET", r_get), (r"/notif/seen", "POST", r_set), (r"/notif/unseen", "POST", r_unseen)]
