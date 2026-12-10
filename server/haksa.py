# -*- coding: utf-8 -*-
"""학사일정과 여러 날 보기 (플롭-537, 2026-12-10 사용자: "오늘에서 캘린더를 오른쪽 왼쪽으로 계속 넘겨서 미래·과거를 볼 수 있게,
오늘의 일정만 보이면 안 되고 다 보여야 한다, 학교 일정을 plop 에 맞게 유려하게").

- 학사일정: 나이스 교육정보 개방 포털(open.neis.go.kr)의 학교 학사일정을 plop 이 직접 받아 둔다(열쇠 없이, 공개 자료).
  열쇠 없이 부르면 한 번에 5줄까지만 오므로 기간으로 묻고, 다 오지 않았으면(list_total_count > 받은 줄) 반으로 나눠 다시 묻는다.
  받은 날은 data/haksa.json 에 둔다(오늘 앞뒤는 반나절, 지난 날은 한 달 동안 다시 쓴다).
  화면에 주는 길(today_get, /days)은 받아 둔 것만 읽고 기다리지 않는다. 없는 날은 뒤에서 받고, 다 받으면 state 를 다시 보낸다.
- 어느 학교인지: 설정 "school": {"office": "B10", "code": "7132148", "name": "○○중학교"} 가 먼저,
  없으면 에이전트가 오늘 자료(POST /agent/today)에 실어 보낸 "school"(마지막으로 받은 것, kv haksa_school).
  둘 다 없으면 학사일정은 비어 있다. POST /school {office, code, name} 로 설정에 적고, GET /school/find?q=학교이름 으로 찾는다.
- 여러 날: GET /days?from=YYYY-MM-DD&to=YYYY-MM-DD (62일까지) →
  {"days": [{"day", "agents": [에이전트가 보낸 line·due·events·facts·note], "haksa": [{"title","grades","off"}]}, ...],
   "school": {"on", "name"}, "filling": 뒤에서 받는 중인지}
- GET /today?day= 와 state.today 에도 "haksa" 가 붙는다. 아이폰 앱은 이 칸으로 학사일정을 그린다(모르는 칸은 옛 앱이 무시한다).
"""
from __future__ import annotations

import json, os, re, threading, time, urllib.parse, urllib.request
from datetime import date, timedelta

import config

NEIS = (os.environ.get("HUB_NEIS_URL") or "https://open.neis.go.kr/hub").rstrip("/")
DAY = re.compile(r"^\d{4}-\d{2}-\d{2}$")
OFFICE = re.compile(r"^[A-Z]\d{2}$")
CODE = re.compile(r"^\d{7,10}$")
MAX_DAYS = 62            # /days 한 번에
RUN = 31                 # 나이스에 한 번에 묻는 기간(일)
FRESH = 12 * 3600        # 오늘 앞뒤 날은 반나절마다 새로
OLD_FRESH = 30 * 86400   # 지난 날은 한 달
BACKOFF = 300            # 받지 못하면 5분 쉬었다가
SKIP = {"토요휴업일"}
OFF = {"휴업일", "공휴일"}   # SBTR_DD_SC_NM: 해당없음 / 휴업일 / 공휴일
GRADES = ((1, "ONE"), (2, "TW"), (3, "THREE"), (4, "FR"), (5, "FIV"), (6, "SIX"))

_lock = threading.RLock()
_cache = None
_want = set()
_busy = False
_fail_until = 0.0
_store = None
STATS = {"calls": 0, "err": ""}


def _path():
    return os.path.join(config.DATA, "haksa.json")


def _ok(s):
    return isinstance(s, dict) and isinstance(s.get("office"), str) and bool(OFFICE.match(s["office"])) and bool(CODE.match(str(s.get("code") or "")))


def school():
    """지금 쓰는 학교 {office, code, name, src} 또는 None."""
    c = config.section("school")
    if _ok(c):
        return {"office": c["office"], "code": str(c["code"]), "name": str(c.get("name") or "")[:40], "src": "config"}
    if _store is not None:
        try:
            s = _store.get("haksa_school")
        except Exception:
            s = None
        if _ok(s):
            return {"office": s["office"], "code": str(s["code"]), "name": str(s.get("name") or "")[:40], "src": "agent"}
    return None


def _key(s):
    return s["office"] + "/" + s["code"]


def _days(s):
    """그 학교의 받아 둔 날 {day: {"at", "rows"}}. 학교가 바뀌면 비운다."""
    global _cache
    if _cache is None:
        try:
            with open(_path(), encoding="utf-8") as f:
                _cache = json.load(f)
        except (OSError, ValueError):
            _cache = {}
        if not isinstance(_cache, dict):
            _cache = {}
    if _cache.get("school") != _key(s) or not isinstance(_cache.get("days"), dict):
        _cache = {"school": _key(s), "days": {}}
    return _cache["days"]


def _save():
    lo, hi = (date.today() - timedelta(days=400)).isoformat(), (date.today() + timedelta(days=400)).isoformat()
    _cache["days"] = {k: v for k, v in _cache["days"].items() if lo <= k <= hi}
    tmp = _path() + ".tmp"
    try:
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(_cache, f, ensure_ascii=False)
        os.replace(tmp, _path())
    except OSError:
        pass


def _stale(day, hit):
    age = time.time() - (hit.get("at") or 0)
    return age > (OLD_FRESH if day < (date.today() - timedelta(days=1)).isoformat() else FRESH)


def rows(day):
    """그날 학사일정(받아 둔 것만, 기다리지 않음). 없거나 오래됐으면 뒤에서 받게 한다."""
    s = school()
    if not s or not DAY.match(day or ""):
        return []
    with _lock:
        hit = _days(s).get(day)
        need = not hit or _stale(day, hit)
    if need:
        want([day])
    return [dict(r) for r in hit["rows"]] if hit else []


def want(days):
    """이 날들을 뒤에서 받는다. 받기 시작했거나 이미 받는 중이면 True."""
    global _busy
    s = school()
    if not s or time.time() < _fail_until:
        return False
    with _lock:
        _want.update(d for d in days if DAY.match(d or ""))
        if _busy:
            return True
        _busy = True
    threading.Thread(target=_fill, args=(s,), daemon=True, name="haksa").start()
    return True


def filling():
    with _lock:
        return _busy


def _each(a, b):
    d, e = date.fromisoformat(a), date.fromisoformat(b)
    while d <= e:
        yield d.isoformat()
        d += timedelta(days=1)


def _runs(days):
    """정렬된 날들을 이어진 기간(RUN 일까지)으로 묶는다."""
    out = []
    for d in days:
        if out and (date.fromisoformat(d) - date.fromisoformat(out[-1][1])).days == 1 and \
                (date.fromisoformat(d) - date.fromisoformat(out[-1][0])).days < RUN:
            out[-1][1] = d
        else:
            out.append([d, d])
    return out


def _fill(s):
    global _busy, _fail_until
    got = False
    try:
        while True:
            with _lock:
                have = _days(s)
                need = sorted(d for d in _want if d not in have or _stale(d, have[d]))
                _want.clear()
                if not need:
                    _busy = False
                    break
            for a, b in _runs(need):
                try:
                    res = _range(s, a, b)
                except Exception as e:
                    STATS["err"] = type(e).__name__
                    with _lock:
                        _fail_until = time.time() + BACKOFF
                        _want.clear()
                    break
                now = time.time()
                with _lock:
                    have = _days(s)
                    for d in _each(a, b):
                        have[d] = {"at": now, "rows": res.get(d, [])}
                    got = True
            with _lock:
                if got:
                    _save()
    finally:
        with _lock:
            _busy = False
        if got and _store is not None:
            try:
                _store.changed()
            except Exception:
                pass


def _get(path, params):
    STATS["calls"] += 1
    q = urllib.parse.urlencode(dict(params, Type="json"))
    with urllib.request.urlopen(NEIS + "/" + path + "?" + q, timeout=12) as r:
        return json.loads(r.read().decode("utf-8", "replace"))


def _block(body, name):
    """나이스 답에서 (전체 줄 수, 받은 줄). 자료 없음은 (0, [])."""
    blk = body.get(name) if isinstance(body, dict) else None
    if not blk:
        res = (body or {}).get("RESULT") or {}
        if res.get("CODE") == "INFO-200":
            return 0, []
        raise ValueError(res.get("CODE") or "나이스 답 모양이 달라요")
    total, got = 0, []
    for part in blk:
        for h in part.get("head") or []:
            if isinstance(h, dict) and "list_total_count" in h:
                total = int(h["list_total_count"] or 0)
        got += part.get("row") or []
    return total, got


def _grades(r):
    g = [n for n, k in GRADES if r.get(k + "_GRADE_EVENT_YN") == "Y"]
    return "" if not g or g == [1, 2, 3] or len(g) == 6 else "·".join(map(str, g)) + "학년"


def _range(s, a, b):
    """a~b 의 학사일정 {day: [{"title","grades","off"}]}. 다 오지 않았으면 반으로 나눠 다시 묻는다."""
    total, got = _block(_get("SchoolSchedule", {"ATPT_OFCDC_SC_CODE": s["office"], "SD_SCHUL_CODE": s["code"],
                                                "AA_FROM_YMD": a.replace("-", ""), "AA_TO_YMD": b.replace("-", "")}), "SchoolSchedule")
    if total > len(got) and a != b:
        da, db = date.fromisoformat(a), date.fromisoformat(b)
        mid = (da + (db - da) // 2).isoformat()
        out = _range(s, a, mid)
        out.update(_range(s, (date.fromisoformat(mid) + timedelta(days=1)).isoformat(), b))
        return out
    out = {}
    for r in got:
        ymd, name = str(r.get("AA_YMD") or ""), str(r.get("EVENT_NM") or "").strip()
        if len(ymd) != 8 or not name or name in SKIP:
            continue
        day = ymd[:4] + "-" + ymd[4:6] + "-" + ymd[6:]
        L = out.setdefault(day, [])
        if any(x["title"] == name for x in L):
            continue
        item = {"title": name[:60]}
        if _grades(r):
            item["grades"] = _grades(r)
        if r.get("SBTR_DD_SC_NM") in OFF:
            item["off"] = True
        L.append(item)
    return out


def find(q):
    """학교 이름으로 찾기 [{office, code, name, kind, addr}] (열쇠 없이 다섯 곳까지)."""
    q = str(q or "").strip()[:40]
    if len(q) < 2:
        return []
    _total, got = _block(_get("schoolInfo", {"SCHUL_NM": q}), "schoolInfo")
    return [{"office": r.get("ATPT_OFCDC_SC_CODE"), "code": str(r.get("SD_SCHUL_CODE") or ""), "name": r.get("SCHUL_NM") or "",
             "kind": r.get("SCHUL_KND_SC_NM") or "", "addr": r.get("ORG_RDNMA") or ""} for r in got if r.get("SD_SCHUL_CODE")]


def info():
    s = school()
    return {"on": bool(s), "name": (s or {}).get("name", ""), "src": (s or {}).get("src", "")}


def install(srv):
    """서버에 붙인다: today_get 에 haksa, today_put 에서 학교 기억, /days · /school 주소."""
    global _store
    store, Bad = srv.STORE, srv.Bad
    _store = store

    orig_get = store.today_get

    def today_get(*a, **kw):
        out = orig_get(*a, **kw)
        try:
            out["haksa"] = rows(out.get("day"))
        except Exception:
            out["haksa"] = []
        return out
    store.today_get = today_get

    orig_put = store.today_put

    def today_put(agent, day, data, label=None):
        s = data.pop("school", None) if isinstance(data, dict) else None
        if _ok(s):
            try:
                if store.get("haksa_school") != s:
                    store.set("haksa_school", s)
            except Exception:
                pass
        return orig_put(agent, day, data, label=label)
    store.today_put = today_put

    def r_days(self, qs):
        a, b = (qs.get("from") or [""])[0], (qs.get("to") or [""])[0]
        if not DAY.match(a) or not DAY.match(b):
            raise Bad(400, "from 과 to 는 YYYY-MM-DD 로 적어 주세요.")
        try:
            da, db = date.fromisoformat(a), date.fromisoformat(b)
        except ValueError:
            raise Bad(400, "없는 날짜예요.")
        if db < da or (db - da).days >= MAX_DAYS:
            raise Bad(400, "기간은 %d일까지예요." % MAX_DAYS)
        days = list(_each(a, b))
        if school():
            want(days)
        return {"from": a, "to": b, "days": [store.today_get(d) for d in days], "school": info(), "filling": filling()}

    def r_school(self, qs):
        return dict(info(), office=(school() or {}).get("office", ""), code=(school() or {}).get("code", ""))

    def r_school_set(self, qs):
        d = self.body()
        if d.get("clear") is True:
            config.save({"school": {}})
            return info()
        if not _ok(d):
            raise Bad(400, "office(교육청, 예: B10) 와 code(학교 번호) 가 맞지 않아요.")
        config.save({"school": {"office": d["office"], "code": str(d["code"]), "name": str(d.get("name") or "")[:40]}})
        want([(date.today() + timedelta(days=i)).isoformat() for i in range(-7, 31)])
        store.changed()
        return info()

    def r_school_find(self, qs):
        try:
            return {"items": find((qs.get("q") or [""])[0])}
        except Exception as e:
            raise Bad(502, "나이스에서 학교를 찾지 못했어요 (%s)." % type(e).__name__)

    srv.ROUTES[:0] = [(r"/days", "GET", r_days), (r"/school", "GET", r_school), (r"/school", "POST", r_school_set),
                      (r"/school/find", "GET", r_school_find)]
