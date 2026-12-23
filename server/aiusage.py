# -*- coding: utf-8 -*-
"""AI별 사용량과 요금제 (plopfix-337, 사용자: "제미나이 코덱스 등도 사용량 알려주기(요금제에 따라 필요내용 기재)").

state.usage.plans = [{ai, name, kind, plan, state, windows:[{name, pct, reset?, group?}], at?, est?, ...}]
  kind  sub    구독: 5시간·이번 주 한도를 몇 % 썼고 언제 새로 시작하는지
        key    쓴 만큼 내기: 한도 대신 이번 달 쓴 토큰과 금액(기록에 있을 때만)
        local  내 Mac: 한도가 없으니 이번 주 쓴 토큰만
  state ok | wait(아직 모름) | off(이 Mac 에 없음)
값은 각 프로그램이 스스로 알려 주는 것만 쓴다(모델을 부르지 않음, 열쇠 파일을 읽지 않음). 모르는 값은 지어내지 않고 뺀다.
  Claude  한도 = usage.py(rate_limit_event)  · 요금제 이름 = `claude auth status`
  Gemini  `agy usage --json` (agy 1.5.22 실측)
  Codex   `codex app-server` 의 account/rateLimits/read (공식 문서 모양. 이 Mac 에는 codex 가 없어 가짜 프로그램으로만 시험)
"""
from __future__ import annotations
import oops  # c1-1210
import sys  # new1-1210
import json, subprocess, threading, time
from datetime import datetime

import engines
import tempfile
import talkctx, usage, usage as _umod

KV = "ai_usage"     # {ai 이름: {"at", "plan"?, "account"?, "windows"?: [{name, pct, reset?, group?}]}}
EVERY = 60          # 화면이 상태를 물을 때, 이보다 오래됐으면 뒤에서 다시 알아본다 (계정 전환 빠른 반영)
STALE = 1800        # 이보다 오래된 값은 est
ACCOUNT_PCT_JUMP = 15  # agy 사용량이 이만큼(%p) 이상 크게 바뀌면 계정을 다시 확인
ON = False          # 서버가 켤 때만 True (시험이 진짜 프로그램을 부르지 않게)
ON_SWITCH = None    # 계정 전환 감지 시 부르는 콜백: fn(name, old_acct, new_acct)
ON_LIFT = None      # 꽉 찼던 한도가 예정보다 일찍 풀린 것을 알았을 때 부르는 콜백: fn(name, 아직 꽉 찬 모델들)
LIFT_EVERY = 3600   # 풀렸다는데도 다시 거절되는 AI 를 되풀이해 깨우지 않게, 한 AI 는 이 시간에 한 번만 깨운다
_busy = threading.Lock()
_last = {"at": 0}
_probed_accounts = set()         # 이 서버 프로세스에서 agy 계정을 가상 터미널로 1회 이상 확인한 엔진 이름
_force_pending = threading.Event()

# 남은 한도를 물어볼 수 없는 구독 엔진(acp 로 붙인 다른 프로그램)은 wait 로 남는다
PLAN_WORD = {"key": "쓴 만큼 내기", "local": "내 Mac", "sub": "구독"}


def _num(v):
    return v if isinstance(v, (int, float)) and not isinstance(v, bool) else None


def _ts(s):
    """'2026-12-08T06:28:05Z' → 초. 1970(= 아직 시작 안 함)이나 이상한 값은 None."""
    try:
        t = datetime.fromisoformat(str(s).replace("Z", "+00:00")).timestamp()
    except (ValueError, OverflowError):
        return None
    return t if t > 86400 * 365 else None


def _win(name, pct, reset=None, group=""):
    w = {"name": name, "pct": max(0, min(100, round(pct)))}
    if reset:
        w["reset"] = reset
    if group:
        w["group"] = group
    return w


def parse_agy(d):
    """agy usage --json → 한도 창들. 남은 비율이 없는 칸은 뺀다."""
    out = []
    for g in (((d.get("command") or {}).get("data") or {}).get("groups") or []):
        for b in g.get("buckets") or []:
            left = _num(b.get("remaining_fraction"))
            name = {"5h": "5시간", "weekly": "이번 주"}.get(b.get("window"))
            if left is None or not name:
                continue
            main = str(b.get("id") or "").startswith("gemini")
            if not main and left >= 1:   # 구독에 딸린 다른 모델 묶음은 쓴 적이 있을 때만
                continue
            out.append(_win(name, 100 - left * 100, _ts(b.get("reset_time")), "" if main else "Claude·GPT" if str(b.get("id")).startswith("3p") else str(g.get("name") or "")))
    return sorted(out, key=lambda w: (w.get("group", ""), w["name"] != "5시간"))


def parse_codex(d):
    """account/rateLimits/read 의 result → (요금제, 한도 창들). primary·secondary 는 길이로 이름을 정한다."""
    lim = d.get("rateLimits") or {}
    out = []
    for k in ("primary", "secondary"):
        w = lim.get(k) or {}
        pct = _num(w.get("usedPercent"))
        if pct is None:
            continue
        mins = _num(w.get("windowDurationMins"))
        name = "한도" if mins is None else "이번 주" if mins == 10080 else "%d일" % (mins // 1440) if mins >= 1440 else "%d시간" % (mins // 60) if mins >= 60 else "%d분" % mins
        out.append(_win(name, pct, _num(w.get("resetsAt"))))
    return str(lim.get("planType") or ""), out


def _run(eng, *args):
    r = subprocess.run([eng.bin()] + list(args), stdin=subprocess.DEVNULL, capture_output=True, timeout=30, env=eng.env(None))
    return json.loads(r.stdout.decode("utf-8", "replace"))


def _ask_codex(eng, method="account/rateLimits/read", params=None, args=(), cwd=None):
    p = subprocess.Popen([eng.bin(), *args, "app-server"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, env=eng.env(None), cwd=cwd)
    stop = threading.Timer(20, p.kill)
    stop.start()
    try:
        def send(m):
            p.stdin.write((json.dumps(m) + "\n").encode("utf-8"))
            p.stdin.flush()

        def wait(i):
            for line in p.stdout:
                m = json.loads(line)
                if m.get("id") == i:
                    if "result" not in m:
                        raise ValueError("codex 가 답하지 않음")
                    return m["result"]
            raise ValueError("codex 가 그냥 끝남")
        send({"id": 0, "method": "initialize", "params": {"clientInfo": {"name": "plop", "title": "plop", "version": "1"}}})
        wait(0)
        send({"method": "initialized"})
        send({"id": 1, "method": method, **({"params": params} if params else {})})
        return wait(1)
    finally:
        stop.cancel()
        p.kill()
        p.wait()
        p.stdin.close()
        p.stdout.close()


def _usage_jumped(old_wins, new_wins):
    """사용량 수치가 크게 바뀌었는지 판단한다 (계정 전환·급변 감지용)."""
    if not old_wins and not new_wins:
        return False
    if bool(old_wins) != bool(new_wins):
        return True
    om = {(w.get("group", ""), w.get("name", "")): w for w in old_wins if isinstance(w, dict)}
    nm = {(w.get("group", ""), w.get("name", "")): w for w in new_wins if isinstance(w, dict)}
    if set(om) != set(nm):
        return True
    for k, nw in nm.items():
        ow = om[k]
        op, np = _num(ow.get("pct")), _num(nw.get("pct"))
        if op is not None and np is not None:
            if abs(np - op) >= ACCOUNT_PCT_JUMP:
                return True
            if op - np >= 5:
                return True
        orst, nrst = _num(ow.get("reset")), _num(nw.get("reset"))
        if orst is not None and nrst is not None and abs(nrst - orst) > 600:
            return True
    return False



# use2-1211(397) 사용량 읽기 꼴: 프로그램 종류 → fn(eng, prev, force_account) → {"windows", "plan"?, "account"?}
SOURCES = {}
READ_KEY = "usage_read"   # kv {"off": bool} (399)


def _ask_cmd(eng, prev=None, force_account=False):
    """붙인 AI 설정에 usage_cmd 가 있으면 그 명령의 JSON {"windows": [{name, pct, reset?, group?}], "plan"?} 을 읽는다."""
    cmd = (eng.conf or {}).get("usage_cmd")
    cmd = cmd.split() if isinstance(cmd, str) else list(cmd or [])
    if not cmd:
        return {}
    r = subprocess.run([str(x) for x in cmd[:12]], capture_output=True, timeout=20, stdin=subprocess.DEVNULL)
    d = json.loads(r.stdout.decode("utf-8", "replace") or "{}")
    wins = [_win(str(w.get("name") or "한도")[:20], w["pct"], _ts(w.get("reset")), str(w.get("group") or "")[:20])
            for w in (d.get("windows") or []) if isinstance(w, dict) and _num(w.get("pct")) is not None]
    out = {"windows": wins}
    if d.get("plan"):
        out["plan"] = str(d["plan"])[:40]
    return out


def _reads(eng):
    return eng.type in ("agy", "codex", "claude_code") or eng.type in SOURCES or bool((eng.conf or {}).get("usage_cmd"))


def read_off(store):
    return bool((store.get(READ_KEY, None) or {}).get("off")) if store else False


def set_read(store, on):
    store.set(READ_KEY, {"off": not on, "at": time.time()})
    store.changed()
    return not read_off(store)


def _ask(eng, prev=None, force_account=False):
    fn = SOURCES.get(eng.type) or (_ask_cmd if (eng.conf or {}).get("usage_cmd") else None)   # use2-1211(397)
    if fn:
        return fn(eng, prev, force_account)
    if eng.type == "agy":
        data = _run(eng, "usage", "--json")
        wins = parse_agy(data)
        out = {"windows": wins}
        old_wins = (prev or {}).get("windows") or []
        old_acct = str((prev or {}).get("account") or "").strip()
        need_probe = bool(
            force_account
            or eng.name not in _probed_accounts
            or _usage_jumped(old_wins, wins)
        )
        if need_probe:
            _probed_accounts.add(eng.name)
        try:
            from engines import agy as _agy
            acct = _agy.active_account(eng, data, allow_probe=need_probe)
            if acct:
                out["account"] = acct
            elif old_acct:
                out["account"] = old_acct
        except Exception:
            if old_acct:
                out["account"] = old_acct
        return out
    if eng.type == "codex":
        plan, wins = parse_codex(_ask_codex(eng))
        return {"plan": plan, "windows": wins}
    if eng.type == "claude_code":
        d = _run(eng, "auth", "status")
        out = {"plan": str(d.get("planTier") or d.get("subscriptionType") or "")}
        acct = str(d.get("email") or d.get("accountEmail") or "").strip()
        if acct:
            out["account"] = acct
        return out


def claude_usage_text(eng):
    """usagefix-1203: `claude -p` 에 "/usage" 를 넣으면 모델을 부르지 않고 공식 사용량 글을 준다(토큰 0, 1초쯤).
    MCP·플러그인을 켜지 않게 --strict-mcp-config, 프로젝트 설정이 끼지 않게 임시 폴더에서 돈다."""
    r = subprocess.run([eng.bin(), "-p", "--output-format", "json", "--strict-mcp-config"], input=b"/usage",
                       capture_output=True, timeout=40, env=eng.env(None), cwd=tempfile.gettempdir())
    d = json.loads(r.stdout.decode("utf-8", "replace"))
    return str(d.get("result") or "")


def refresh(store, force_account=False):
    """프로그램마다 한 번씩 물어 적어 둔다. 실패한 것은 옛값을 그대로 둔다(오래되면 est).
    force_account=True 이면 agy 계정도 가상 터미널로 강제 확인한다."""
    if read_off(store):   # use2-1211(399) 사용량 읽기를 꺼 두면 묻지 않음(한도 예측·분배는 어림으로)
        return
    if force_account:
        _force_pending.set()
    if not _busy.acquire(blocking=False):
        return
    try:
        while True:
            want_force = force_account or _force_pending.is_set()
            _force_pending.clear()
            force_account = False
            _last["at"] = time.time()
            old = store.get(KV) or {}
            new = dict(old)
            for name in engines.confs():
                eng = engines.get(name)
                if not eng or _kind(eng) != "sub" or not _reads(eng) or not eng.available():   # use2-1211(397)
                    continue
                full0 = _full(store, eng, name, old.get(name))
                with oops.quiet():
                    got = _ask(eng, prev=old.get(name), force_account=want_force)
                    old_acct = str((old.get(name) or {}).get("account") or "").strip()
                    new_acct = str((got or {}).get("account") or "").strip()
                    new[name] = dict(got, at=time.time())
                    if old_acct and new_acct and old_acct != new_acct:
                        _handle_switch(store, eng, name, old_acct, new_acct)
                if eng.type == "claude_code":   # usagefix-1203: plop 이 Claude 를 돌리지 않을 때도 한도를 새로 받는다
                    with oops.quiet():
                        k_kinds = usage.usage_cmd_key("usage_cmd_kinds", name)
                        def pcts():
                            return {k: (store.get(usage.limit_key(k, name)) or {}).get("pct") for k in ["five", "week"] + list(store.get(k_kinds) or [])}
                        before = pcts()
                        usage.note_usage_text(store, claude_usage_text(eng), engine=name)
                        if pcts() != before:
                            store.changed()
                with oops.quiet():
                    _lift(store, name, full0, _full(store, eng, name, new.get(name)))
            store.set(KV, new)
            with oops.quiet():   # use2-1211(398) 선불 키의 남은 돈(6시간에 한 번)
                import keylend
                keylend.refresh_balances()
            def shown(d):
                return {k: {x: y for x, y in v.items() if x != "at"} for k, v in d.items()}
            if shown(new) != shown(old):
                store.changed()
            if not _force_pending.is_set():
                break
    finally:
        _busy.release()


def _full(store, eng, name, rec):
    """지금 꽉 찬 한도 창 이름들."""
    if eng.type == "claude_code":
        return usage.full_windows(store, name)
    now = time.time()
    return {"%s %s" % (w.get("group") or "", w.get("name")) for w in (rec or {}).get("windows") or [] if (w.get("pct") or 0) >= 100 and (w.get("reset") or 0) > now}


def _lift(store, name, before, after):
    """꽉 찼던 창이 예정보다 일찍 풀렸으면(한도를 새로 받음 등) 그 때문에 쉬던 AI 를 바로 깨운다."""
    seen = store.get("limit_lift") or {}
    rec = seen.get(name) or {}
    models = {k[5:] for k in after if k.startswith("week_")}
    blocked = len(after) > len(models)   # AI 전체 한도가 아직 꽉 차 있음
    due = not blocked and bool(rec.get("due") or before - after)
    wake = due and time.time() - (rec.get("at") or 0) >= LIFT_EVERY
    new = {"at": time.time() if wake else rec.get("at") or 0, "due": due and not wake}
    if new != rec and (rec or due):
        store.set("limit_lift", dict(seen, **{name: new}))
    if wake and callable(ON_LIFT):
        ON_LIFT(name, models)


def _handle_switch(store, eng, name, old_acct, new_acct):
    """구글/클로드 계정 전환 감지 시 이전 계정의 쿨다운·대화 세션·상시 프로세스를 초기화한다."""
    with oops.quiet():
        cool = dict(store.get("engine_cool") or {})
        if name in cool:
            cool.pop(name, None)
            store.set("engine_cool", cool)
        if store.get("limit_wait"):
            store.set("limit_wait", None)
    with oops.quiet():
        talkctx.forget(store, name)
    with oops.quiet():
        from engines import warm
        warm.pool(name).close()
    if callable(ON_SWITCH):
        with oops.quiet():
            ON_SWITCH(name, old_acct, new_acct)


def _kind(eng):
    if eng.auth in ("key", "local"):
        return eng.auth
    return "key" if eng.conf.get("use_api_key") else "sub"


def _plan(v):
    """'max_20x' → 'Max 20x', 'plus' → 'Plus'"""
    return str(v or "").replace("_", " ").strip().capitalize()


def _iso(ts):
    return datetime.fromtimestamp(ts).astimezone().isoformat(timespec="minutes")


def _live(wins, now):
    """새로 시작한 창의 옛값은 버린다."""
    return [dict(w, reset=_iso(w["reset"])) if w.get("reset") else dict(w) for w in wins if not w.get("reset") or w["reset"] > now]


def public(store, usage, month0, wk0):
    """state.usage.plans. usage.build 가 만든 것(Claude 한도, enginesWeek)에 프로그램들이 알려 준 것을 얹는다."""
    now = time.time()
    if ON and now - _last["at"] > EVERY and not read_off(store):   # use2-1211(399)
        threading.Thread(target=refresh, args=(store,), daemon=True).start()
    seen, week, out = store.get(KV) or {}, usage.get("enginesWeek") or {}, []
    for name in engines.confs():
        eng = engines.get(name)
        if not eng:
            continue
        kind, rec = _kind(eng), seen.get(name) or {}
        d = {"ai": name, "name": eng.label, "kind": kind, "state": "ok", "windows": [],
             "plan": _plan(rec.get("plan") if kind == "sub" else "") or PLAN_WORD[kind]}
        if rec.get("account"):
            d["account"] = rec["account"]
        if kind != "sub":                      # 한도가 없는 것: 쓴 것만. 쓰지 않았으면 보이지 않는다
            r = store.q("SELECT COALESCE(SUM(input_tokens+output_tokens),0) t, COALESCE(SUM(cost),0) c FROM runs WHERE engine=? AND started>=?",
                        (name, month0 if kind == "key" else wk0))[0]
            if not r["t"] and name not in week:
                continue
            d["tokens"] = r["t"]
            if kind == "key" and r["c"]:
                d["cost"] = round(r["c"], 2)
        elif eng.type == "claude_code":
            for k, label in (("five", "5시간"), ("week", "이번 주")):
                if name == "claude":
                    if usage.get(k) is not None:
                        d["windows"].append(dict({"name": label, "pct": usage[k]}, **({"reset": usage[k + "Reset"]} if usage.get(k + "Reset") else {})))
                else:
                    r = store.get(_umod.limit_key(k, name)) or {}
                    rst = r.get("reset")
                    if r.get("pct") is not None and r.get("seen") and (not rst or rst > now):
                        d["windows"].append(dict({"name": label, "pct": r["pct"]}, **({"reset": _iso(rst)} if rst and rst > now else {})))
            seen_at = max(store.get(_umod.usage_cmd_key("usage_cmd_at", name)) or 0, (store.get(_umod.limit_key("week", name)) or {}).get("seen") or 0)
            if seen_at:   # usagefix-1203: 언제 받은 값인지 (다른 AI 와 같은 자리)
                d["at"] = _iso(seen_at)
                if now - seen_at > STALE:
                    d["est"] = True
            groups = [("week_opus", "Opus"), ("week_sonnet", "Sonnet"), ("week_fable", "Fable")]   # 요금제에 모델별 주간 한도가 따로 있을 때만 온다
            groups += [(k, k[5:].replace("_", " ").title()) for k in (store.get(_umod.usage_cmd_key("usage_cmd_kinds", name)) or []) if k not in dict(groups)]
            for k, model in groups:
                r = store.get(_umod.limit_key(k, name)) or {}
                if r.get("pct") is not None and (r.get("reset") or 0) > now:
                    d["windows"].append({"name": "이번 주", "group": model, "pct": r["pct"], "reset": _iso(r["reset"])})
        elif not eng.available():
            if eng.type not in ("agy", "codex"):   # 붙여 두기만 한 다른 프로그램은 없으면 말하지 않는다
                continue
            d.update(state="off", plan="")
        else:
            d["windows"] = _live(rec.get("windows") or [], now)
            if rec.get("at"):
                d["at"] = _iso(rec["at"])
                if now - rec["at"] > STALE:
                    d["est"] = True
        if d["state"] == "ok" and kind == "sub" and not d["windows"]:
            d["state"] = "wait"
        acct = str(rec.get("account") or "").strip()
        if acct and d["state"] != "off":
            d["account"] = acct
            d["plan"] = acct.split("@", 1)[0].strip() or acct
        out.append(d)
    try:   # new1-1210: 지금 속도면 언제 닿는지(windows[].hit·hitSay, plans[].say)
        import pace
        pace.decorate(store, out, now)
    except Exception as e:
        sys.stderr.write("[plop] pace %s\n" % type(e).__name__)
    return out
