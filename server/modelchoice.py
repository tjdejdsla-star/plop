# -*- coding: utf-8 -*-
"""cfgnow-1203: "누가, 얼마나 공들여 할지" 창에 보일 쉬운 말.

GET /engines?models=1 의 엔진마다 덧붙인다.
- choices: 고를 수 있는 모델 [{id, name, title, note, efforts}] (쉬운 말 제목·한 줄 설명, 고를 수 없는 것은 뺌)
- rest:    사용량을 다 써서 쉬는 중이면 "사용량을 다 써서 쉬어요 · 12월 8일(화) 오후 3시 29분에 풀려요"
- off_why: 쓸 수 없는 AI 면 그 까닭 한 줄
순수 계산만 한다(엔진을 띄우지 않는다)."""
import oops  # c1-1210
import re, time

WEEK = "월화수목금토일"

CLAUDE = [   # (모델 id 에 든 낱말, 이름, 쉬운 제목, 한 줄)
    ("fable", "Fable", "가장 깊게", "어렵고 큰 일에, 사용량이 빨리 차요"),
    ("opus", "Opus", "꼼꼼하게", "대부분의 일에 알맞아요"),
    ("sonnet", "Sonnet", "빠르고 넉넉하게", "가벼운 일·대화에"),
    ("haiku", "Haiku", "아주 가볍게", "짧은 일만, 공들이는 정도는 못 골라요"),
]
GEMINI = [
    ("neon", "Neon", "가장 똑똑하게", "생각이 많은 일·코드에"),
    ("argon", "Argon", "정확하게 찾아보기", "조사에, 모르면 모른다고 해요"),
    ("carbon", "Carbon", "글 잘 쓰게", "글쓰기·정리에"),
    ("hydrogen", "Hydrogen", "빠르고 가볍게", "짧은 물음·가벼운 일에"),
]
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


def choices(etype, models):
    """엔진 종류와 모델 목록 → 고를 것들. 모르는 종류면 이름 그대로."""
    models = [str(m) for m in (models or []) if m]
    out = []
    if etype == "claude_code":
        for m in models:
            for key, name, title, note in CLAUDE:
                if key in m.lower():
                    out.append({"id": m, "name": name, "title": title, "note": note,
                                "efforts": [] if key == "haiku" else list(EFF)})
                    break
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
        for key, name, title, note in GEMINI:   # 정한 차례대로(똑똑한 것 먼저)
            for base, effs in fams.items():
                if key in base.lower():
                    out.append({"id": base, "name": name, "title": title, "note": note,
                                "efforts": [e for e in EFF if e in effs]})
        return out
    if etype == "codex":   # detect-1210 ChatGPT 구독으로 도는 Codex: 회사가 붙인 이름 그대로, 앞선 것이 새 모델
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
                    "title": pretty.title() if pretty.islower() else pretty, "note": "이 Mac 안에서, 사용량 없이", "efforts": []})
    return out


def off_why(eng):
    """쓸 수 없는 AI 의 까닭 한 줄."""
    try:
        if eng is not None and getattr(eng, "auth", "") == "local":
            return "이 Mac 의 모델 프로그램이 꺼져 있어요"
        if eng is not None and not eng.where():
            return "이 Mac 에 깔려 있지 않아서 고를 수 없어요"
    except Exception as _oops_e:
        oops.note(_oops_e)
    return "지금은 연결되지 않아 고를 수 없어요"


def decorate(items, worker, get_engine):
    """GET /engines 답의 엔진 목록에 choices·rest·off_why 를 붙인다."""
    now = time.time()
    for e in items or []:
        eng = get_engine(e.get("name"))
        until = (getattr(worker, "cool", {}) or {}).get(e.get("name"), 0)
        if until and until > now:
            e["rest"] = rest_text(until, now)
            e["rest_until"] = int(until)
        if not e.get("ok"):
            e["off_why"] = off_why(eng)
        if e.get("models") and eng is not None:
            e["choices"] = choices(getattr(eng, "type", ""), e["models"])
    return items
