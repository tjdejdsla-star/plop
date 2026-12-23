"""배정 한 번에만 유효한 모델 목록과 실행 통계. 외부 호출이나 작업 실행은 하지 않는다."""
from contextlib import suppress
from sqlite3 import Error as DatabaseError
from math import isfinite
from operator import itemgetter
from time import monotonic
from contextvars import ContextVar
from functools import wraps, lru_cache
import re

# 같은 배정 안에서만 디스크 자료와 모델별 기능을 공유한다. 다음 요청은 갱신된 상태로 시작한다.
_snapshot = ContextVar("routing_snapshot", default=None)
_NO_STATS = {}


def decision(fn):
    @wraps(fn)
    def run(*args, **kw):
        if _snapshot.get() is not None:
            return fn(*args, **kw)
        token = _snapshot.set({})
        try:
            return fn(*args, **kw)
        finally:
            _snapshot.reset(token)
    return run


def once(fn):
    @wraps(fn)
    def read(*args, **kw):
        cache = _snapshot.get()
        if cache is None or kw:
            return fn(*args, **kw)
        key = (fn, id(args[0]), *args[1:]) if args else fn
        if key not in cache:
            cache[key] = fn(*args)
        return cache[key]
    return read


def rejected(result):
    """모델을 열지 못했다는 실행기 오류만 인정한다. 일반 답변 속 문구는 재실행 사유가 아니다."""
    usage = result.get("usage") or {}
    if result.get("ok") or usage.get("turns") or usage.get("output_tokens") or result.get("fail") in ("login", "limit", "timeout"):
        return False
    return (result.get("subtype") in ("model_not_found", "invalid_model", "model_deprecated")
            or bool(re.search(r"(?i)\b(model_not_found|invalid_model|model_deprecated|unknown model|model (?:is )?not supported)\b",
                              str(result.get("stderr") or "")[:600])))


def number(value, default=0):
    if isinstance(value, (float, int)) and isfinite(value) and value >= 0:
        return value
    return default


def clean_ids(values):
    if not isinstance(values, (list, tuple)):
        return []
    try:
        return list(_validated(tuple(values)))
    except TypeError:  # 목록에 사전처럼 해시할 수 없는 항목이 섞인 경우
        return list(_validated(tuple(v for v in values if isinstance(v, str))))


@lru_cache(maxsize=1024)
def _valid_id(value):
    if isinstance(value, str) and value.isprintable():
        name = value.strip()
        if name and not name.startswith("-"):
            return name
    return None


@lru_cache(maxsize=64)
def _validated(values):
    """공급자 순서와 대소문자를 보존한다. 옵션이나 제어 문자는 모델 이름으로 쓰지 않는다."""
    return tuple(dict.fromkeys(filter(None, map(_valid_id, values))))


def profile(engine, model):
    profiles = (getattr(engine, "conf", None) or {}).get("model_profiles")
    row = profiles.get(model) if isinstance(profiles, dict) else None
    return row if isinstance(row, dict) else {}


@once
def inventory(engine):
    """None은 아직 모름, 빈 목록은 사용 가능한 모델이 없다고 확인됨."""
    conf = getattr(engine, "conf", None) or {}
    if isinstance(conf.get("models"), list) and conf["models"]:
        return clean_ids(conf["models"])
    try:
        source = getattr(engine, "routing_models", None)
        if source:
            ids = source()
            return None if ids is None else clean_ids(ids)
        return clean_ids(engine.models()) or None
    except Exception:
        return None


@once
def custom(owner):
    store = getattr(owner, "store", None)
    return (store.get("models_custom") or {}) if hasattr(store, "get") else {}


def combined(ids, registered):
    if not registered or ids == []:
        return ids
    return clean_ids(list(ids or ()) + list(registered))


def usage_windows(records, now):
    """보조 모델 묶음과 만료된 창을 제외한 현재 계정의 한도 사용률."""
    out = {}
    for name, rec in (records or {}).items():
        if not isinstance(rec, dict) or now - number(rec.get("at")) > 300:
            continue
        for win in rec.get("windows") or []:
            if not isinstance(win, dict) or win.get("group") or win.get("pct") is None:
                continue
            if win.get("reset") and number(win.get("reset")) <= now:
                continue
            out[name] = max(out.get(name, 0), min(100, number(win["pct"])))
    return out


def recent(owner):
    """실행 내용 없이 최근 표본의 합계만 읽는다. 큰 기록도 마지막 512행 이내."""
    now = monotonic()
    cached = getattr(owner, "_model_stats", None)
    if cached and now - cached[0] < 60:
        return cached[1]
    out = {}
    with suppress(AttributeError, KeyError, TypeError, DatabaseError):   # 기록을 제공하지 않는 실행기
        rows = owner.store.q("""
            SELECT engine, model, kind, count(*) AS n, sum(ok) AS wins,
                   avg(cost) AS cost, avg(duration_ms) AS ms,
                   avg(input_tokens + output_tokens) AS tokens
              FROM (SELECT engine, model, kind, ok, cost, duration_ms, input_tokens, output_tokens
                      FROM runs ORDER BY id DESC LIMIT 512)
             WHERE engine <> '' AND ok IN (0, 1)
             GROUP BY engine, model, kind""")
        out = {(r["engine"], r["model"] or "", r["kind"]): dict(r) for r in rows}
    owner._model_stats = (now, out)
    return out


def adjustment(row, stats, policy):
    """실패·응답 시간·실비·사용량을 제한된 범위에서 반영한다. 새 모델에 가상의 실적을 주지 않는다."""
    samples = number(stats.get("n"))
    weight = samples / (samples + 4)
    reliability = (number(stats.get("wins")) / samples - .8) * 2 * weight if samples else 0
    delay = number(row.get("latency_ms"), weight * number(stats.get("ms")))
    price = number(row.get("cost"), weight * number(stats.get("cost")))
    tokens = weight * number(stats.get("tokens"))
    saving = {"quality": 0, "save": 1.5}.get(policy, .65)
    return (reliability - .45 * delay / (delay + 30000)
            - saving * (price / (price + 1) + .25 * tokens / (tokens + 16000))
            - min(1, number(row.get("used_pct")) / 100) ** 3)


def context_score(ctx):
    """한 계정 안에서나 계정 사이에서나 긴 글을 다루는 능력은 같은 기준으로 비교한다."""
    return -0.2 if ctx is None else (-1.0 if ctx < 64 else (-0.4 if ctx < 200 else (0.3 if ctx >= 500 else 0.0)))


def permits(row, role, free=False):
    return (row.get("available") is not False and not row.get("retired")
            and ("roles" not in row or role in (row["roles"] or ()))
            and (free or number(row.get("used_pct")) < 100))


def _best(engine, choices, preferred, pin, route, req, needed, stats, policy, free, min_level, owner, shared):
    """목록과 점수가 같으면 이미 세운 순서를 쓴다. 일시 중지 여부는 선택 직전에 다시 검사한다."""
    role, level, heavy = req.get("role", "work"), req.get("level") or 3, bool(req.get("heavy"))
    conf = getattr(engine, "conf", None) or {}
    # 실시간으로 기능을 묻는 로컬 서버에는 저장된 순위를 쓰지 않는다.
    reusable = len(choices) > 1 and not getattr(engine, "probe_card", None)
    prior = {}
    ranked = None
    if reusable:
        cache = getattr(owner, "_ranked_models", None)
        if cache is None or len(cache) >= 96:
            owner._ranked_models = cache = {}
        ids = tuple(choices)
        schema = (getattr(engine, "type", None), engine.auth, repr(conf.get("card")),
                  repr(conf.get("model_profiles")), bool(conf.get("no_tools")))
        signature = (engine.name, schema, preferred, pin, role, level, heavy,
                     bool(req.get("long")), needed, policy["save"], free, min_level)
        rules = route.data()
        hit = cache.get(signature)
        if hit and hit[0] is rules and hit[1] is stats:
            if hit[2] == ids:
                ranked = hit[3]
            else:
                # 추가·중단 시 지금도 목록에 있는 모델의 점수만 이어받고 동점 순서는 다시 정한다.
                prior = hit[4]
    if ranked is None:
        # 같은 배정 안에서 동일한 기능표만 공유한다. 실적·한도·순위는 계정별로 계산한다.
        cards = shared.setdefault(schema, {}) if reusable else {}
        ranked = []
        for model in choices:
            if model in prior:
                ranked.append(prior[model])
                continue
            row = profile(engine, model)
            if not permits(row, role, free):
                continue
            if model not in cards:
                cards[model] = route.card(engine, model)
            card = cards[model]
            if any(card.get(k) is False for k in needed):
                continue
            ability = card.get("level") or 3
            if ability < min_level:
                continue
            stat = stats.get((engine.name, model, role), {})
            if free and row.get("used_pct"):
                row = dict(row, used_pct=0)
            delta = adjustment(row, stat, policy["save"]) if row or stat else 0
            gap = ability - level
            fit = min(gap, 0) + (.15 * max(gap, 0) if heavy else 0)
            if req.get("long"):
                fit += context_score(card.get("context"))
            score = fit + delta + (.55 if preferred and model == preferred else 0)
            ranked.append((model, delta, score))
        if len(ranked) > 1:
            key = (lambda item: (item[0] == pin, item[2])) if pin else itemgetter(2)
            ranked.sort(key=key, reverse=True)
        if reusable:
            cache[signature] = (rules, stats, ids, ranked, {item[0]: item for item in ranked})
    for model, delta, _ in ranked:
        if free or not owner._mcooled(engine, model):
            return model, delta
    return None, 0


@decision
def choose_models(pairs, req, route, owner, *, free=False, exclude=(), min_level=0):
    """역할별 허용 목록 안에서만 고른다. 각 계정의 대표 모델과 계정 간 비교에 쓸 보정값을 돌려준다."""
    req = req or {}
    role = req.get("role", "work")
    policy = route.settings()
    stats = recent(owner) if policy["learn"] else _NO_STATS
    needed = tuple(k for k in ("tools", "web", "see", "hear") if req.get(k) or (role == "work" and k == "tools"))
    catalog, scores, selected, seen, shared = {}, {}, [], set(), {}
    for engine, explicit in pairs:
        name = engine.name
        if name in exclude:
            continue
        if name not in catalog:
            catalog[name] = combined(inventory(engine), custom(owner).get(name))
        ids = catalog[name]
        if ids == []:
            continue
        conf = getattr(engine, "conf", None) or {}
        pin = explicit or conf.get("model") or ""
        preferred = pin
        if not preferred and policy["mode"] != "order":
            preferred = route.model_for(engine, req.get("kind"), req.get("level"),
                                        role=role if role in ("talk", "plan") else None,
                                        stuck=bool(req.get("stuck")), req=req)
        choices = ids if ids is not None else [preferred or ""]
        # 명시적 기본 설정과 순서 모드는 모델을 강제로 고르지 않는다.
        if ids and not preferred and not conf.get("model_profiles"):
            use_default = (policy["mode"] == "order" or conf.get("by_kind") is False
                           or getattr(engine, "provider_default", False))
            if use_default and not any((name, m, role) in stats or owner._mcooled(engine, m) for m in ids):
                choices = [""]
        best, delta = _best(engine, choices, preferred, pin, route, req, needed,
                            stats, policy, free, min_level, owner, shared)
        if best is not None:
            scores[name, best] = delta
        if best is not None and (name, best) not in seen:
            seen.add((name, best))
            selected.append((engine, best))
    return selected, scores


def remaining(candidates, tried):
    """실패한 계정은 이번 인계에서만 건너뛴다. 순서는 새 배정의 점수 순이다."""
    return [(e, m) for e, m in candidates if e.name not in tried]
