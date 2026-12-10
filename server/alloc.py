# -*- coding: utf-8 -*-
"""plop 분배표 (12-03): 일 하나를 어떤 모델·노력으로 시작하고, 언제 올리고 내릴지.

공식 기준(Anthropic 의 모델·노력 안내)을 바탕으로, 이 plop 이 실제로 아는 것만으로 정한다. AI 를 따로 부르지 않는다.

  1. 일의 모습    종류(need) · 난이도(level) · 크기(size) · 손맛(feel) · 위험(risk)   ← 나누는 AI 가 한 번에 적어 준 것
  2. 지난 결과    같은 모습의 일을 이 단계에서 했더니 다시 하게 된 비율                  ← 이 plop 의 일 기록
  3. 지금 이 일   몇 번째 다시 하는가 (검토에서 지적받음, 사람이 다시 시킴)
  4. 한도 빠르기  5시간·이번 주 한도를 쓰는 빠르기와 풀릴 때까지 남은 시간               ← 각 AI 가 스스로 알려 주는 값
  5. 기다림       바로 답해야 하는 자리인가 (대화·나누기는 빠른 모델에 남겨 둔다)

단계(steps)는 cards.json 의 engines.<종류>.alloc 에 적는다 (가벼운 것부터). 그 파일만 바꾸면 기준이 바뀐다.
  공식 근거: 노력을 모델보다 먼저 조절한다 · 조사·지식 일은 노력을 더 줘도 결과가 거의 같다 · 긴 코딩은 노력만큼 나아진다 ·
            싸게 시작하고 모자란 것만 한 단계 올려 다시 하면 처음부터 높게 한 것과 결과가 같고 값은 절반쯤이다 ·
            모델은 대화 중간이 아니라 일과 일 사이에 바꾼다.
이 파일은 순수한 계산만 한다 (파일·시계·서버를 직접 보지 않는다). 값은 worker 가 모아 req 에 실어 준다.
"""
from __future__ import annotations

FLAGS = ("feel", "risk")                # 일의 모습에 덧붙는 표시 (jobs.uses 칸에 함께 적는다)
KNOWLEDGE = ("research", "longread", "write", "files", "simple", "media")
EFFORT_LABEL = {"low": "낮음", "medium": "보통", "high": "높음", "xhigh": "아주 높음", "max": "최대"}
SPAN = {"5시간": 5 * 3600, "이번 주": 7 * 86400}
STATES = ("ok", "tight", "crit", "reserve")
BAD = ("redo", "fix", "failed", "down")   # 다시 하게 만든 결과
GOOD = ("pass", "up")                     # 뚜렷이 좋았던 결과 (말없이 끝난 것은 done)


# ------------------------------------------------------------ 한도 빠르기
def pace(windows, now, recent=None, save="balance"):
    """한도 창들에서 지금 얼마나 빠듯한지를 낸다.

    windows  [{"name": "5시간"|"이번 주", "pct": 쓴 비율, "reset": 풀리는 시각, "span"?: 창 길이(초)}]
    recent   {"이번 주": 최근 몇 시간의 빠르기(%/시간)} 처럼 창마다 최근 빠르기를 알면 준다 (갑자기 몰아 쓴 것을 본다)
    → {"state": ok|tight|crit|reserve, "pct", "name", "eta_h", "left_h", "ratio"} 가장 빠듯한 창 기준. 모르면 {"state": "ok"}.
      ratio = 이 빠르기로 버틸 수 있는 시간 / 풀릴 때까지 남은 시간.  1 이상이면 넉넉, 0.5 아래면 위험.
    """
    worst = {"state": "ok"}
    if save == "quality":
        return worst
    for w in windows or []:
        try:
            pct, reset = float(w.get("pct")), float(w.get("reset") or 0)
        except (TypeError, ValueError):
            continue
        span = float(w.get("span") or SPAN.get(w.get("name"), 0))
        left = reset - now
        if left <= 0 or span <= 0:
            continue
        el = max(60.0, span - left)
        frac = min(1.0, el / span)
        sust = 100.0 / span                       # 창을 고르게 쓸 때의 빠르기 (%/초)
        obs = pct / el
        k = min(1.0, frac / 0.25)                 # 창 초반에는 잰 값이 들쭉날쭉해 고른 빠르기 쪽으로 기운다
        rate = k * obs + (1 - k) * sust
        r = (recent or {}).get(w.get("name"))
        if isinstance(r, (int, float)) and r >= 0:
            rate = 0.5 * rate + 0.5 * (r / 3600.0)
        rate = max(rate, 1e-9)
        eta = (100.0 - pct) / rate
        ratio = eta / left
        if pct >= 92:
            state = "reserve"
        elif pct < 8 and not r:                   # 거의 안 썼으면 빠르기를 말하기 이르다
            state = "ok"
        elif ratio < (0.65 if save == "save" else 0.5):
            state = "crit"
        elif ratio < (1.3 if save == "save" else 1.0):
            state = "tight"
        else:
            state = "ok"
        cur = {"state": state, "pct": int(round(pct)), "name": w.get("name") or "", "eta_h": round(eta / 3600.0, 1),
               "left_h": round(left / 3600.0, 1), "ratio": round(ratio, 2)}
        if STATES.index(state) > STATES.index(worst["state"]) or (state == worst["state"] and state != "ok" and ratio < worst.get("ratio", 9)):
            worst = cur
    return worst


def pace_penalty(p, role="work", light=True, hard=False):
    """AI 를 고를 때 깎는 점수: 한도가 빠듯한 구독 AI 는 다른 AI 가 비슷하게 할 수 있는 일부터 양보한다.
    깎는 크기(0.2)는 능력 카드의 한 칸(0.25)보다 작다 → 이 AI 가 뚜렷이 더 잘하는 일(예: 코드)은 남고,
    그 일은 AI 를 바꾸는 대신 분배표가 같은 AI 안에서 한 단계 낮춘다 (다른 AI 의 한도까지 한꺼번에 쓰지 않게).
    어려운 일은 한 박자 늦게(위험할 때부터) 양보한다. 거의 다 쓰면 모든 일을 넘긴다.
    바로 답해야 하는 자리(대화·나누기)는 거의 다 쓸 때까지 깎지 않는다 (그 몫은 작고, 느린 AI 로 가면 기다림이 열 배)."""
    st = (p or {}).get("state") or "ok"
    if role in ("talk", "plan"):
        return 1.0 if st == "reserve" and (p.get("pct") or 0) >= 97 else 0.0
    if st == "reserve":
        return 1.6
    if st == "crit" or (st == "tight" and not hard):
        return 0.2
    return 0.0


def pace_text(p):
    """한도 사정 한마디 ("이번 주 한도를 빠르게 쓰고 있어(21%)")."""
    if not p or p.get("state") in (None, "ok"):
        return ""
    name = p.get("name") or "한도"
    head = "%s 한도" % name if name != "한도" else "한도"
    if p["state"] == "reserve":
        return "%s를 거의 다 써서(%d%%)" % (head, p.get("pct") or 0)
    return "%s를 %s 쓰고 있어(%d%%)" % (head, "아주 빠르게" if p["state"] == "crit" else "빠르게", p.get("pct") or 0)


# ------------------------------------------------------------ 지난 결과
def step_of(tab, model, effort=""):
    """기록에 남은 모델·노력이 분배표의 몇 번째 단계였는지. 모르면 None."""
    m, e = str(model or "").lower(), str(effort or "").lower()
    if not m or not tab:
        return None
    hit = None
    for i, s in enumerate(tab.get("steps") or []):
        sm = str(s.get("model") or "").lower()
        if sm and (sm == m or sm in m or m in sm):
            if not s.get("effort") or not e or s.get("effort") == e:
                return i
            hit = i if hit is None else hit
    for line in (tab.get("lines") or {}).values():
        for i, sm in enumerate(line or []):
            if sm and str(sm).lower() == m:
                return i
    return hit


def stats(rows, tabs):
    """끝난 일들의 기록을 (엔진 종류, 일의 종류, 손맛, 난이도, 단계) 별로 모은다.

    rows  [{"kind": 엔진 종류, "need", "feel", "lv", "model", "effort", "step"?, "marks": "done,redo,…"}]
    tabs  {엔진 종류: 분배표}
    → {(엔진 종류, need, feel(0|1), lv, 단계): {"n", "bad", "good"}}  need·feel 을 뭉친 줄((종류, need, None, lv, 단계), (종류, None, None, lv, 단계))도 함께.
    """
    out = {}
    for r in rows or []:
        tab = (tabs or {}).get(r.get("kind"))
        step = r.get("step")
        if step is None:
            step = step_of(tab, r.get("model"), r.get("effort"))
        if step is None:
            continue
        marks = [m for m in str(r.get("marks") or "").split(",") if m]
        if not marks:
            continue
        bad = any(m in BAD for m in marks)
        good = (not bad) and any(m in GOOD for m in marks)
        lv = int(r.get("lv") or 3)
        for key in ((r.get("kind"), r.get("need"), 1 if r.get("feel") else 0, lv, int(step)),
                    (r.get("kind"), r.get("need"), None, lv, int(step)),
                    (r.get("kind"), None, None, lv, int(step))):
            d = out.setdefault(key, {"n": 0, "bad": 0, "good": 0})
            d["n"] += 1
            d["bad"] += 1 if bad else 0
            d["good"] += 1 if good else 0
    return out


def _look(hist, kind, need, feel, lv, step):
    """가장 잘게 나눈 줄부터 기록이 넉넉한 줄을 찾는다. → (줄, 얼마나 잘게 본 것인가 2|1|0) 또는 (None, None)."""
    if not hist:
        return None, None
    for depth, key in ((2, (kind, need, 1 if feel else 0, lv, step)), (1, (kind, need, None, lv, step)), (0, (kind, None, None, lv, step))):
        d = hist.get(key)
        if d and d["n"] >= (4 if depth else 8):
            return d, depth
    return None, None


def learned(hist, kind, need, feel, lv, step, can_down=False):
    """지난 결과로 한 단계 올리거나(+1) 내릴지(-1). → (바꿀 칸 수, 까닭에 쓸 기록)
    올림: 이 단계에서 다시 하게 된 일이 열에 넷을 넘는다.
    내림: can_down(아껴야 할 때)이고, 한 단계 아래에서 해 본 기록이 깨끗하거나(아래 단계 4번 넘게, 열에 하나 아래)
          이 단계 기록이 아주 깨끗해(8번 넘게, 열에 하나 아래) 한 번 내려 볼 만하다. 내려서 다시 하게 되면 그 기록이 다시 올린다."""
    cur, _ = _look(hist, kind, need, feel, lv, step)
    if cur and cur["bad"] / float(cur["n"]) >= 0.4:
        return 1, cur
    if can_down and step > 0:
        low, _ = _look(hist, kind, need, feel, lv, step - 1)
        if low:
            return (-1, low) if low["bad"] / float(low["n"]) <= 0.15 else (0, None)
        if cur and cur["n"] >= 8 and cur["bad"] / float(cur["n"]) <= 0.1:
            return -1, cur
    return 0, None


# ------------------------------------------------------------ 단계 고르기
def _i(v, d=0):
    try:
        return int(v)
    except (TypeError, ValueError):
        return d


def plan(tab, req, kind="", models=None):
    """이 일을 이 AI 에게 맡길 때의 단계. tab 은 그 AI 종류의 분배표, req 는 일에 필요한 것(route.request + worker 가 실은 것).

    req 에서 보는 것: kind(일의 종류) lv(난이도 2~4) heavy feel risk redo(이 일을 다시 하는 횟수) stuck quick
                      pace({엔진 이름: pace()}) 가운데 이 엔진 것 = req["_pace"], hist(stats()), save(quality|balance|save)
    models 는 그 AI 가 지금 내놓는 모델 이름들 (없는 모델의 단계는 건너뛴다).
    → {"step", "base", "model", "effort", "trace": [{"k", "t", "d"}]} 또는 None(분배표가 없음: 예전 방식으로).
    """
    steps = (tab or {}).get("steps") or []
    if not steps:
        return None
    need = req.get("kind")
    lv = _i(req.get("lv") or 0) or max(2, _i(req.get("level"), 3) - (1 if req.get("heavy") else 0))
    lv = max(2, min(4, lv))
    heavy, feel, risk = bool(req.get("heavy")), bool(req.get("feel")), bool(req.get("risk"))
    redo = _i(req.get("redo")) + (1 if req.get("stuck") and not _i(req.get("redo")) else 0)
    save = req.get("save") or "balance"
    top = tab.get("top") if isinstance(tab.get("top"), dict) else None
    top_step = _i(top.get("step"), len(steps) - 1) if top else None
    work_top = _i(tab.get("work_top"), (top_step - 1) if top_step is not None else len(steps) - 1)
    trace = []

    def note(k, t, d=0):
        trace.append({"k": k, "t": t, "d": d})

    if req.get("quick") and isinstance(tab.get("quick"), dict):   # 가벼운 부탁: 기다리는 사람이 있다
        q = tab["quick"]
        return {"step": 0, "base": 0, "model": q.get("model") or steps[0].get("model"), "effort": q.get("effort") or "",
                "trace": [{"k": "quick", "t": "바로 답할 가벼운 부탁이라", "d": 0}]}

    base_map = tab.get("base") or {"2": 0, "3": 1, "4": 2}
    step = _i(base_map.get(str(lv)), 1)
    note("level", {2: "쉬운 일이라", 3: "보통 난이도라", 4: "어려운 일이라"}[lv])
    if heavy and lv >= 3 and need in (tab.get("heavy_up") or []) and step < work_top:
        step += 1
        note("heavy", "여러 단계로 길게 이어지는 일이라 노력을 한 칸 더", 1)
    cap = (tab.get("cap") or {}).get(need) if need else None
    if cap is not None and step > _i(cap, step):
        step = _i(cap)
        note("cap", "이런 일은 노력을 더 줘도 결과가 거의 같아서", -1)
    if feel and lv >= 3 and need in (tab.get("feel_up") or []) and step < work_top:
        step += 1
        note("feel", "보고 느끼는 완성도로 갈리는 일이라 한 칸 더", 1)
    gate = False
    if top and lv >= _i(top.get("level"), 4):
        kinds = top.get("kinds") or []
        gate = (heavy and need in kinds) or (feel and (heavy or need in kinds))
    if gate:
        step = top_step
        note("top", "어렵고 섬세한 설계·디자인이라 가장 큰 모델로" if feel else "어렵고 큰 설계·판단이라 가장 큰 모델로", 1)
    base = step

    # 지난 결과: 이런 일을 이 단계에서 자주 다시 했으면 올리고, 아껴야 할 때 깨끗했던 종류는 한 칸 내려 본다
    p = req.get("_pace") or {}
    pst = p.get("state") or "ok"
    tightish = pst != "ok" or save == "save"
    if not gate and not redo:
        d, rec = learned(req.get("hist"), kind, need, feel, lv, step, can_down=tightish and not risk and lv < 4)
        if d > 0 and step < work_top:
            step += 1
            note("learn_up", "이런 일은 한 단계 가볍게 했을 때 %d번 가운데 %d번 다시 하게 돼서" % (rec["n"], rec["bad"]), 1)
        elif d < 0:
            step -= 1
            note("learn_down", "이런 일은 가볍게 해도 %d번 가운데 %d번만 다시 해서" % (rec["n"], rec["bad"]), -1)

    # 한도 빠르기: 노력부터 줄이고(공식 순서), 위험할 때만 모델을 내린다. 다시 하는 일과 위험한 일은 건드리지 않는다
    if pst != "ok" and not redo:
        was = step
        if gate:
            step = work_top                      # 가장 큰 모델은 넉넉할 때만
        tcap = _i((tab.get("pace") or {}).get("tight_cap"), max(0, work_top - 1))
        if step > tcap:
            step = tcap                          # 빠듯하면 맨 위 노력은 쓰지 않는다
        if pst in ("crit", "reserve") and not risk:
            # 어려운 일과 손맛으로 갈리는 일은 모델을 내리지 않는다 (모델이 결과를 가르는 일이라 노력만 줄인다)
            floor = _i((tab.get("pace") or {}).get("crit_hard"), tcap) if (lv >= 4 or feel) else _i((tab.get("pace") or {}).get("crit_normal"), max(0, tcap - 1))
            if lv <= 2:
                floor = 0
            step = min(step, floor)
        if step < was:
            note("pace", "%s 한 단계 가볍게" % pace_text(p), step - was)

    if risk:
        rf = _i(tab.get("risk_floor"), 1)
        if step < rf:
            step = rf
            note("risk", "잘못되면 되돌리기 어려운 일이라 가볍게 하지 않고", 1)

    # 지금 이 일을 다시 하는 중: 한 번에 한 칸씩 올린다 (먼저 노력, 그다음 모델). 어려운 일만 가장 큰 모델까지
    if redo:
        limit = top_step if (top and _i(req.get("level"), lv) >= _i(top.get("stuck_level"), 4)) else work_top
        was = step
        step = min(max(step, base) + redo, limit if limit is not None else len(steps) - 1)
        if step > was:
            note("redo", "앞 결과가 모자라 다시 하는 일이라 한 단계 올려" if redo == 1 else "앞 결과가 모자라 %d번째 다시 하는 일이라 더 올려" % redo, step - was)

    step = max(0, min(len(steps) - 1, step))
    line = (tab.get("lines") or {}).get(need) if need else None

    def at(i):
        s = dict(steps[i])
        if isinstance(line, list) and i < len(line) and line[i]:
            s["model"] = line[i]
        return s

    s = at(step)
    if models:   # 지금 내놓지 않는 모델이면 가까운 아래 단계, 없으면 공통 줄
        ok = lambda m: m in models
        if not ok(s.get("model")):
            if ok(steps[step].get("model")):
                s = dict(steps[step])
            else:
                for i in list(range(step - 1, -1, -1)) + list(range(step + 1, len(steps))):
                    if ok(at(i).get("model")):
                        s, step = at(i), i
                        break
                    if ok(steps[i].get("model")):
                        s, step = dict(steps[i]), i
                        break
                else:
                    return None
    return {"step": step, "base": base, "model": s.get("model") or "", "effort": s.get("effort") or "", "trace": trace}


def why(a, model_label=""):
    """고른 모델·노력의 까닭 한 줄. 기본 그대로면 "" (덧붙일 말이 없다)."""
    if not a:
        return ""
    keys = [t for t in a.get("trace") or [] if t["k"] in ("top", "learn_up", "learn_down", "pace", "risk", "redo", "cap")]
    if not keys:
        return ""
    t = keys[-1] if keys[-1]["k"] in ("redo", "pace") else keys[0]
    what = model_label or a.get("model") or ""
    eff = EFFORT_LABEL.get(a.get("effort") or "", "")
    what = ("%s %s" % (what, eff)).strip() if eff and what else what
    tail = "%s%s 해요." % (what, "으로" if _batchim(what) == 1 else "로") if what else "해요."
    return "%s %s" % (t["t"], tail)


def _batchim(word):
    ch = (word or " ").rstrip()[-1:]
    if not ("가" <= ch <= "힣"):
        return 0
    j = (ord(ch) - 0xAC00) % 28
    return 0 if j == 0 else (2 if j == 8 else 1)


# ------------------------------------------------------------ 값 어림 (기록에서)
def cost_per_point(log, runs):
    """한도 1% 가 이 plop 의 일 값(달러어치)으로 얼마쯤인지 어림한다 (위쪽 끝). 한도가 오른 구간마다
    그 사이 plop 이 쓴 값을 오른 % 로 나눠, 그 가운데 큰 쪽 값을 쓴다 (다른 곳에서도 한도를 쓰므로 실제는 이보다 크다).

    log   [{"at", "pct", "reset"}] 한 창의 기록(시간 순)   runs  [{"started", "cost"}]
    → 달러/1% 또는 None"""
    pts, i, n = [], 0, len(log or [])
    while i < n - 1:
        j = i
        while j + 1 < n and log[j + 1].get("reset") == log[i].get("reset") and log[j + 1]["pct"] >= log[j]["pct"] and log[j + 1]["at"] - log[i]["at"] <= 8 * 3600:
            j += 1
        dp = log[j]["pct"] - log[i]["pct"]
        if dp >= 10:
            c = sum((r.get("cost") or 0) for r in runs or [] if log[i]["at"] <= (r.get("started") or 0) < log[j]["at"])
            if c > 0:
                pts.append(c / dp)
        i = max(j, i + 1)
    if len(pts) < 2:
        return None
    pts.sort()
    return round(pts[int(len(pts) * 0.75)], 2)
