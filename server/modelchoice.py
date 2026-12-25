# -*- coding: utf-8 -*-
"""cfgnow-1203: "누가, 얼마나 공들여 할지" 창에 보일 쉬운 말.

GET /engines?models=1 의 엔진마다 덧붙인다.
- ladder:  밀어서 고르는 자리에 놓을 모델 [{id, name, efforts}] (계열마다 하나, 가벼운 것부터)
            완주를 맡길 수 있는 센 모델에는 finish: true 가 붙는다(choices 에도)
- choices: 고를 수 있는 모델 [{id, name, title, note, efforts}] (쉬운 말 제목·한 줄 설명, 고를 수 없는 것은 뺌)
- rest:    사용량을 다 써서 쉬는 중이면 "사용량을 다 써서 쉬어요 · 12월 8일(화) 오후 3시 29분에 풀려요"
- off_why: 쓸 수 없는 AI 면 그 까닭 한 줄
순수 계산만 한다(엔진을 띄우지 않는다)."""
import oops  # c1-1210
import re, time
import model_harness as harness, route

WEEK = "월화수목금토일"

from pathlib import Path
import json

# 공급자가 목록을 노출하지 않을 때 쓰는 별칭과 기존 화면 문구만 둔다. 선택 자격은 이 표에 의존하지 않는다.
try:
    LABELS = json.loads(Path(__file__).with_name("model_labels.json").read_text(encoding="utf-8"))
except (OSError, ValueError):
    LABELS = {}
SHORT_NAMES = tuple((row[0], row[1]) for rows in LABELS.values() for row in rows)
EFF = ("low", "medium", "high", "xhigh", "max")


def when_ko(ts, now=None):
    """시각을 쉬운 말로: "오늘 오후 3시 29분", "내일 오전 9시", "12월 8일(화) 오후 3시 29분"."""
    now = now or time.time()
    t, n = time.localtime(ts), time.localtime(now)
    h, m = t.tm_hour, t.tm_min
    ap = "오전" if h < 12 else "오후"
    hh = h % 12 or 12
    clock = "%s %d시" % (ap, hh) + (" %d분" % m if m else "")
    days = (time.mktime((t.tm_year, t.tm_mon, t.tm_mday, 0, 0, 0, 0, 0, -1))
            - time.mktime((n.tm_year, n.tm_mon, n.tm_mday, 0, 0, 0, 0, 0, -1))) / 86400
    if round(days) == 0:
        return "오늘 " + clock
    if round(days) == 1:
        return "내일 " + clock
    return "%d월 %d일(%s) %s" % (t.tm_mon, t.tm_mday, WEEK[t.tm_wday], clock)


def rest_text(until, now=None):
    return "사용량을 다 써서 쉬어요 · %s에 풀려요" % when_ko(until, now)


def _strip_eff(m):
    for e in EFF:
        if m.lower().endswith("-" + e):
            return m[: -len(e) - 1], e
    return m, None


def numbered(name, model):
    """화면 이름 뒤에 판 번호: "Opus 5.6", "Neon 4". 번호는 모델 이름에서, 별칭(opus)이면 Claude Code 가 알려 준 지금 판에서. 모르면 이름만."""
    low = str(model or "").lower()
    n = (re.search(r"gemini-(\d+(?:\.\d+)?)-", low) or re.search(r"claude-%s-(\d{1,2}(?:-\d{1,2})?)(?!\d)" % re.escape(name.lower()), low))
    if n:
        return "%s %s" % (name, n.group(1).replace("-", "."))
    import detect
    return ("%s %s" % (name, detect.claude_version(low))).strip()


def choices(etype, models, *, local=True):
    """엔진 종류와 모델 목록 → 고를 것들. 모르는 종류면 이름 그대로."""
    models = harness.clean_ids(models)
    out = []
    if etype == "claude_code":
        for m in models:
            for key, name, title, note, supports_effort in LABELS.get(etype, ()):
                if key in m.lower():
                    out.append({"id": m, "name": numbered(name, m), "title": title, "note": note,
                                "efforts": list(EFF) if supports_effort else []})
                    break
            else:
                out.append({"id": m, "name": m, "title": m, "note": "", "efforts": []})
        return out
    if etype == "agy":
        fams = {}
        for m in models:
            low = m.lower()
            if not low.startswith("gemini-") or "orchestrator" in low:   # 다른 회사 모델·묶어 돌리는 방식은 고를 것에서 뺀다
                continue
            base, eff = _strip_eff(m)
            fams.setdefault(base, [])
            if eff and eff not in fams[base]:
                fams[base].append(eff)
        for key, name, title, note in LABELS.get(etype, ()):
            for base, effs in fams.items():
                if key in base.lower():
                    out.append({"id": base, "name": numbered(name, base), "title": title, "note": note,
                                "efforts": [e for e in EFF if e in effs]})
        named = {item["id"] for item in out}
        for base, effs in fams.items():
            if base not in named:
                out.append({"id": base, "name": base, "title": base, "note": "",
                            "efforts": [e for e in EFF if e in effs]})
        return out
    if etype == "codex":
        try:
            import detect
            label = detect.codex_label
        except Exception:
            label = lambda s: (s, [])
        for i, m in enumerate(models):
            name, effs = label(m)
            out.append({"id": m, "name": name, "title": name,
                        "note": "ChatGPT 구독으로, 가장 새 모델" if i == 0 else "ChatGPT 구독으로",
                        "efforts": [e for e in EFF if e in effs]})
        return out
    for m in models:   # 이 Mac 안의 모델: 글을 쓰지 않는 것(문장 숫자 바꾸기·소리)은 뺀다
        low = m.lower()
        if "embed" in low or re.search(r"(^|[-_])\d+m($|[-_])", low):
            continue
        name = m.split("/")[-1]
        pretty = re.sub(r"-(\d+)", r" \1", name.split("-a")[0] if "gemma" in name.lower() else name)
        out.append({"id": m, "name": pretty.title() if pretty.islower() else pretty,
                    "title": pretty.title() if pretty.islower() else pretty, "note": "이 Mac 안에서, 사용량 없이" if local else "", "efforts": []})
    return out


def ladder(items):
    """밀어서 고르는 자리: 계열마다 가장 새 모델 하나씩, 가벼운 것 → 센 것 차례 (choices 는 센 것·새 것부터 온다)."""
    best = {}
    for it in items:
        words = re.findall(r"[^\W\d_]+|\d[\d.]*", re.sub(r"(?i)^(gpt|gemini)[- ]", "", it["name"]))
        family = " ".join(w for w in words if not w[0].isdigit())
        best.setdefault(family.lower(), dict({k: it[k] for k in ("id", "efforts", "finish") if k in it},
                                             name=" ".join([family] + [w for w in words if w[0].isdigit()]).strip()))
    return list(reversed(best.values())) if len(best) > 1 else []


def off_why(eng):
    """쓸 수 없는 AI 의 까닭 한 줄."""
    with oops.quiet():
        if eng is not None and getattr(eng, "auth", "") == "local":
            return "이 Mac 의 모델 프로그램이 꺼져 있어요"
        if eng is not None and not eng.where():
            return "이 Mac 에 깔려 있지 않아서 고를 수 없어요"
    return "지금은 연결되지 않아 고를 수 없어요"


def decorate(items, worker, get_engine):
    """GET /engines 답의 엔진 목록에 choices·rest·off_why 를 붙인다."""
    now = time.time()
    custom = harness.custom(worker)
    for e in items or []:
        eng = get_engine(e.get("name"))
        until = (getattr(worker, "cool", {}) or {}).get(e.get("name"), 0)
        if until and until > now:
            e["rest"] = rest_text(until, now)
            e["rest_until"] = int(until)
        if not e.get("ok"):
            e["off_why"] = off_why(eng)
        if "models" in e and eng is not None:
            models = harness.clean_ids(e["models"])
            current = models or harness.inventory(eng)
            models = harness.combined(current, custom.get(eng.name)) or []
            e["models"] = [m for m in models if harness.permits(harness.profile(eng, m), "work")
                           and (getattr(worker, "mcool", {}) or {}).get("%s:%s" % (eng.name, m), 0) <= now]
            e["choices"] = choices(getattr(eng, "type", ""), e["models"], local=getattr(eng, "auth", "") == "local")
            for item in e["choices"]:
                allowed = harness.profile(eng, item["id"]).get("efforts")
                if isinstance(allowed, list):
                    item["efforts"] = [eff for eff in EFF if eff in allowed]
                if route.finishes(item["id"]):
                    item["finish"] = True
            e["ladder"] = ladder(e["choices"])
    return items
