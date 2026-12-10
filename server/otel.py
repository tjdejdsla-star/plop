# -*- coding: utf-8 -*-
"""일마다 사용량 기록 (meter-1203, 하네스 추천 6번).

plop 이 띄우는 Claude Code 에 OpenTelemetry 를 켜고(CLAUDE_CODE_ENABLE_TELEMETRY), 그 사건을 plop 안의
작은 수집기(표준 라이브러리만, 설치 없음)가 받아 data/meter.db 에 쌓는다.

- 받는 곳: 127.0.0.1 의 빈 포트, POST /v1/logs (OTLP http/json). 켤 때마다 새로 만든 열쇠 머리글
  x-plop-meter 가 맞아야 받는다 (Mac 안의 다른 프로그램이 가짜 기록을 넣지 못하게).
- 무엇을 남기나: 요청(api_request: 모델·노력·토큰·비용·걸린 시간), 오류·재시도(api_error), 거절(api_refusal),
  도구 허락(tool_decision: 허용/거절, 누가 정했나 config·hook·user_temporary(plop 카드·자동 허락)·user_reject…),
  도구 결과(tool_result: 성공·걸린 시간), 훅 시간(hook_execution_complete), 하위 에이전트(subagent_completed).
- 남기지 않는 것: 사용자 말·AI 답·도구 내용(OTEL_LOG_* 를 0 으로 둠), 메일·계정 번호(user.*, organization.id).
- 어느 일인지: 자원 속성 plop.job / plop.role / plop.mcp (plop 연결 도구=허락 중계 hub 를 단 실행이면 hub).
  대화(role talk)는 켜 둔 Claude 를 여러 차례 쓰므로 일 번호를 싣지 않는다.

주소 (install):
  GET /jobs/:id/meter          → 그 일(프로젝트면 딸린 미션까지)의 쓴 양
  GET /usage/meter?hours=24    → 최근 기간 묶음 (일별 순위, 역할별, 모델별, 허락, plop 연결 도구가 붙은 요청 비율)
  GET /jobs/:id 의 job.meter   → 위와 같은 것 (server.r_job 이 붙임)
  state.usage.meter            → 오늘(자정부터) 한 줄 {cost, calls, jobs, hub_share, asked, denied, errors, sub}
끄기: data/config.json "meter": {"off": true} 또는 환경 HUB_METER=0. 남기는 날 수 meter.keep_days (기본 30).
"""
from __future__ import annotations

import oops  # c1-1210
import gzip, hmac, json, os, secrets, sqlite3, sys, threading, time
from http.server import ThreadingHTTPServer, BaseHTTPRequestHandler

KEEP = {"api_request", "api_error", "api_refusal", "tool_decision", "tool_result", "hook_execution_complete", "subagent_completed"}
MAX_BODY = 8 * 1024 * 1024
HDR = "x-plop-meter"
_S = {"port": None, "token": None, "db": None, "srv": None, "store": None, "pruned": 0.0, "got": 0, "bad": 0, "err": ""}
_LOCK = threading.Lock()

SCHEMA = """
CREATE TABLE IF NOT EXISTS ev(
  id INTEGER PRIMARY KEY, k TEXT UNIQUE, at REAL, job INTEGER, role TEXT, mcp TEXT, sess TEXT, prompt TEXT,
  name TEXT, model TEXT, effort TEXT, qsrc TEXT, cost REAL DEFAULT 0, tin INTEGER DEFAULT 0, tout INTEGER DEFAULT 0,
  tcr INTEGER DEFAULT 0, tcw INTEGER DEFAULT 0, dur INTEGER DEFAULT 0, tool TEXT, tsrc TEXT, decision TEXT,
  source TEXT, ok INTEGER, info TEXT);
CREATE INDEX IF NOT EXISTS ev_job ON ev(job);
CREATE INDEX IF NOT EXISTS ev_at ON ev(at);
"""


# ---------- 설정 ----------
def _conf():   # 설정 칸 읽기는 config.part 하나로
    import config
    return config.part("meter")


def on():
    return _S["port"] is not None and os.environ.get("HUB_METER") != "0" and not _conf().get("off")


# ---------- Claude 에 붙일 환경 ----------
def env(req, mcp=""):
    """claude 실행 환경에 더할 값. 수집기가 꺼져 있으면 빈 dict (예전 그대로)."""
    if not on():
        return {}
    role = str(getattr(req, "role", "") or "")
    attrs = ["plop.role=%s" % _safe(role or "run")]
    jid = getattr(req, "job_id", None)
    if role != "talk" and jid not in (None, "", 0):
        attrs.append("plop.job=%s" % _safe(jid))
    if mcp:
        attrs.append("plop.mcp=%s" % _safe(mcp))
    port = _S["port"]
    return {
        "CLAUDE_CODE_ENABLE_TELEMETRY": "1",
        "OTEL_LOGS_EXPORTER": "otlp",
        "OTEL_METRICS_EXPORTER": "none",      # 같은 값이 사건(api_request)에 다 있다
        "OTEL_TRACES_EXPORTER": "none",
        "OTEL_EXPORTER_OTLP_PROTOCOL": "http/json",
        "OTEL_EXPORTER_OTLP_LOGS_PROTOCOL": "http/json",
        "OTEL_EXPORTER_OTLP_LOGS_ENDPOINT": "http://127.0.0.1:%d/v1/logs" % port,
        "OTEL_EXPORTER_OTLP_HEADERS": "%s=%s" % (HDR, _S["token"]),
        "OTEL_LOGS_EXPORT_INTERVAL": str(int(_conf().get("interval_ms") or 2000)),
        "OTEL_RESOURCE_ATTRIBUTES": ",".join(attrs),
        # 말·답·도구 내용은 남기지 않는다
        "OTEL_LOG_USER_PROMPTS": "0", "OTEL_LOG_ASSISTANT_RESPONSES": "0", "OTEL_LOG_TOOL_DETAILS": "0",
        "OTEL_LOG_TOOL_CONTENT": "0", "OTEL_METRICS_INCLUDE_ACCOUNT_UUID": "false",
    }


def _safe(v):
    return "".join(ch for ch in str(v) if ch.isalnum() or ch in "-_.")[:40] or "x"


# ---------- 저장 ----------
def _db():
    return sqlite3.connect(_S["db"], timeout=10)


def _init(path):
    _S["db"] = path
    c = _db()
    try:
        c.executescript(SCHEMA)
        c.execute("PRAGMA journal_mode=WAL")
        c.commit()
    finally:
        c.close()
    try:
        os.chmod(path, 0o600)
    except OSError:
        pass


def _prune():
    if time.time() - _S["pruned"] < 6 * 3600:
        return
    _S["pruned"] = time.time()
    days = float(_conf().get("keep_days") or 30)
    c = _db()
    try:
        c.execute("DELETE FROM ev WHERE at < ?", (time.time() - days * 86400,))
        c.commit()
    finally:
        c.close()


def _val(v):
    if not isinstance(v, dict):
        return v
    for k in ("stringValue", "boolValue", "doubleValue"):
        if k in v:
            return v[k]
    if "intValue" in v:
        try:
            return int(v["intValue"])
        except (TypeError, ValueError):
            return v["intValue"]
    if "arrayValue" in v:
        return [_val(x) for x in (v["arrayValue"] or {}).get("values") or []]
    if "kvlistValue" in v:
        return {x.get("key"): _val(x.get("value")) for x in (v["kvlistValue"] or {}).get("values") or []}
    return None


def _attrs(lst):
    return {a.get("key"): _val(a.get("value")) for a in lst or [] if isinstance(a, dict)}


def _int(x):
    try:
        return int(float(x))
    except (TypeError, ValueError):
        return 0


def _num(x):
    try:
        return float(x)
    except (TypeError, ValueError):
        return 0.0


INFO_KEYS = ("status_code", "attempt", "error_type", "speed", "ttft_ms", "hook_event", "num_hooks", "agent.name",
             "skill.name", "plugin.name", "mcp_server.name", "mcp_tool.name", "classifier_verdict", "permission_mode",
             "agent_type", "subagent_type", "total_tokens", "tool_use_count")


def rows_from(body):
    """OTLP http/json logs 묶음 → 저장할 줄들."""
    out = []
    for rl in (body or {}).get("resourceLogs") or []:
        ra = _attrs((rl.get("resource") or {}).get("attributes"))
        job = ra.get("plop.job")
        job = int(job) if str(job or "").isdigit() else None
        role, mcp = str(ra.get("plop.role") or ""), str(ra.get("plop.mcp") or "")
        for sl in rl.get("scopeLogs") or []:
            for lr in sl.get("logRecords") or []:
                a = _attrs(lr.get("attributes"))
                name = str(a.get("event.name") or _val(lr.get("body")) or "")
                if name.startswith("claude_code."):
                    name = name[len("claude_code."):]
                if name not in KEEP:
                    continue
                at = _int(lr.get("timeUnixNano")) / 1e9 or _int(lr.get("observedTimeUnixNano")) / 1e9 or time.time()
                sess = str(a.get("session.id") or "")
                rid = a.get("request_id") or a.get("client_request_id") or ""
                key = "%s|%s|%s|%s|%s" % (name, sess, a.get("tool_use_id") or rid, a.get("event.sequence", ""), a.get("attempt", ""))
                info = {k: a[k] for k in INFO_KEYS if a.get(k) not in (None, "")}
                if name == "api_error" and a.get("error"):
                    info["error"] = str(a.get("error"))[:200]
                if name == "hook_execution_complete":
                    info["hook_ms"] = _int(a.get("total_duration_ms"))
                ok = a.get("success")
                out.append(dict(
                    k=key, at=at, job=job, role=role, mcp=mcp, sess=sess, prompt=str(a.get("prompt.id") or ""), name=name,
                    model=str(a.get("model") or ""), effort=str(a.get("effort") or ""), qsrc=str(a.get("query_source") or ""),
                    cost=_num(a.get("cost_usd")), tin=_int(a.get("input_tokens")), tout=_int(a.get("output_tokens")),
                    tcr=_int(a.get("cache_read_tokens")), tcw=_int(a.get("cache_creation_tokens")),
                    dur=_int(a.get("duration_ms") or a.get("total_duration_ms")), tool=str(a.get("tool_name") or ""),
                    tsrc=str(a.get("tool_source") or a.get("mcp_server_scope") or ""), decision=str(a.get("decision") or ""),
                    source=str(a.get("source") or a.get("decision_source") or ""),
                    ok=None if ok is None else (1 if str(ok).lower() == "true" else 0),
                    info=json.dumps(info, ensure_ascii=False) if info else ""))
    return out


COLS = ("k", "at", "job", "role", "mcp", "sess", "prompt", "name", "model", "effort", "qsrc", "cost", "tin", "tout",
        "tcr", "tcw", "dur", "tool", "tsrc", "decision", "source", "ok", "info")


def save(rows):
    if not rows:
        return 0
    with _LOCK:
        c = _db()
        try:
            n = c.total_changes
            c.executemany("INSERT OR IGNORE INTO ev(%s) VALUES(%s)" % (",".join(COLS), ",".join("?" * len(COLS))),
                          [tuple(r.get(k) for k in COLS) for r in rows])
            c.commit()
            return c.total_changes - n
        finally:
            c.close()


# ---------- 받는 곳 ----------
class _H(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server_version = "plop-meter"

    def _reply(self, code, body=b"{}"):
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_POST(self):
        n = _int(self.headers.get("Content-Length"))
        if n <= 0 or n > MAX_BODY:
            self.close_connection = True
            return self._reply(413)
        raw = self.rfile.read(n)
        if not hmac.compare_digest(str(self.headers.get(HDR) or ""), str(_S["token"] or "-")):
            _S["bad"] += 1
            return self._reply(401)
        host = (self.headers.get("Host") or "").split(":")[0]
        if host not in ("127.0.0.1", "localhost"):
            return self._reply(403)
        if self.path.split("?")[0] != "/v1/logs":
            return self._reply(200)   # 지표·추적은 켜지 않지만 오면 조용히 받는다
        try:
            if "gzip" in str(self.headers.get("Content-Encoding") or ""):
                raw = gzip.decompress(raw)
            if not (self.headers.get("Content-Type") or "").startswith("application/json"):
                return self._reply(415)
            got = save(rows_from(json.loads(raw)))
            _S["got"] += got
            _prune()
        except Exception as e:
            _S["err"] = "%s %s" % (time.strftime("%H:%M:%S"), type(e).__name__)
            return self._reply(400)
        self._reply(200)

    def do_GET(self):
        self._reply(404)

    def log_message(self, *a):
        pass


def start(data_dir, port=0):
    """수집기를 켠다. 실패하면 꺼진 채(예전 그대로)로 둔다."""
    if os.environ.get("HUB_METER") == "0" or _conf().get("off"):
        return None
    _init(os.path.join(data_dir, "meter.db"))
    _S["token"] = secrets.token_urlsafe(24)
    want = port or _int(_conf().get("port"))
    srv = None
    for p in ([want] if want else []) + [0]:
        try:
            srv = ThreadingHTTPServer(("127.0.0.1", p), _H)
            break
        except OSError:
            continue
    if srv is None:
        return None
    srv.daemon_threads = True
    _S["srv"], _S["port"] = srv, srv.server_address[1]
    threading.Thread(target=srv.serve_forever, name="meter", daemon=True).start()
    return _S["port"]


def stop():
    srv = _S["srv"]
    _S.update(srv=None, port=None)
    if srv is not None:
        srv.shutdown()
        srv.server_close()


# ---------- 묶어 보기 ----------
AUTO = ("config", "hook")            # 설정·훅이 묻지 않고 허용
PLOP = ("user_temporary",)           # plop 허락 중계(카드·자동 허락)를 거쳐 허용
KEPT = ("user_permanent",)           # 늘 허용으로 기억한 것


def _sum(rows):
    req = [r for r in rows if r["name"] == "api_request"]
    dec = [r for r in rows if r["name"] == "tool_decision"]
    res = [r for r in rows if r["name"] == "tool_result"]
    err = [r for r in rows if r["name"] == "api_error"]
    hook = [r for r in rows if r["name"] == "hook_execution_complete"]
    models, roles, tools = {}, {}, {}
    for r in req:
        m = models.setdefault(r["model"] or "?", {"model": r["model"] or "?", "calls": 0, "cost": 0.0})
        m["calls"] += 1
        m["cost"] += r["cost"] or 0
        o = roles.setdefault(r["role"] or "?", {"role": r["role"] or "?", "calls": 0, "cost": 0.0})
        o["calls"] += 1
        o["cost"] += r["cost"] or 0
    for r in res:
        t = tools.setdefault(r["tool"] or "?", {"name": r["tool"] or "?", "n": 0, "fail": 0, "ms": 0})
        t["n"] += 1
        t["fail"] += 1 if r["ok"] == 0 else 0
        t["ms"] += r["dur"] or 0
    by = {}
    for r in dec:
        k = (r["source"] or "?") if r["decision"] == "accept" else "reject:" + (r["source"] or "?")
        by[k] = by.get(k, 0) + 1
    asks = {"auto": sum(1 for r in dec if r["decision"] == "accept" and r["source"] in AUTO),
            "plop": sum(1 for r in dec if r["decision"] == "accept" and r["source"] in PLOP),
            "kept": sum(1 for r in dec if r["decision"] == "accept" and r["source"] in KEPT),
            "denied": sum(1 for r in dec if r["decision"] == "reject"), "by": by}
    hub = [r for r in req if r["mcp"] == "hub"]
    cost = sum(r["cost"] or 0 for r in req)
    out = {
        "cost": round(cost, 4), "calls": len(req),
        "tokens": {"in": sum(r["tin"] for r in req), "out": sum(r["tout"] for r in req),
                   "cache_read": sum(r["tcr"] for r in req), "cache_write": sum(r["tcw"] for r in req)},
        "api_ms": sum(r["dur"] for r in req),
        "models": sorted(({**m, "cost": round(m["cost"], 4)} for m in models.values()), key=lambda x: -x["cost"]),
        "roles": sorted(({**o, "cost": round(o["cost"], 4)} for o in roles.values()), key=lambda x: -x["cost"]),
        "tools": {"n": len(res), "fail": sum(1 for r in res if r["ok"] == 0), "ms": sum(r["dur"] for r in res),
                  "top": sorted(tools.values(), key=lambda x: (-x["n"], x["name"]))[:6]},
        "asks": asks,
        "errors": len(err), "retries": sum(1 for r in err if _attempt(r) > 1) + sum(1 for r in req if _attempt(r) > 1),
        "refusals": sum(1 for r in rows if r["name"] == "api_refusal"),
        "hooks_ms": sum(_hook_ms(r) for r in hook),
        "hub_calls": len(hub), "hub_share": round(len(hub) / len(req), 3) if req else None,
        "first": min((r["at"] for r in rows), default=None), "last": max((r["at"] for r in rows), default=None),
    }
    out["lines"] = lines(out)
    out["say"] = out["lines"][0] if out["lines"] else ""
    return out


def _info(r):
    try:
        return json.loads(r["info"] or "{}")
    except ValueError:
        return {}


def _attempt(r):
    return _int(_info(r).get("attempt"))


def _hook_ms(r):
    return _int(_info(r).get("hook_ms"))


def _tok(n):
    n = int(n or 0)
    if n >= 10000:
        return "%s만" % (("%.1f" % (n / 10000.0)).rstrip("0").rstrip("."))
    return "{:,}".format(n)


def _sec(ms):
    s = (ms or 0) / 1000.0
    return "%d분 %d초" % (s // 60, s % 60) if s >= 60 else ("%.1f초" % s if s < 10 else "%d초" % s)


def _model(m):
    m = (m or "").lower()
    for k, v in (("fable", "Fable"), ("opus", "Opus"), ("sonnet", "Sonnet"), ("haiku", "Haiku")):
        if k in m:
            return v
    return m or "?"


TOOL_KO = {"Bash": "명령", "Read": "읽기", "Edit": "고치기", "Write": "쓰기", "Grep": "찾기", "Glob": "파일 찾기",
           "WebSearch": "웹 검색", "WebFetch": "웹 읽기", "Task": "하위 AI", "Agent": "하위 AI", "TodoWrite": "할 일 표"}


def _tool(n):
    if n.startswith("mcp__"):
        parts = n.split("__")
        return "연결 %s" % (parts[1] if len(parts) > 1 else n)
    return TOOL_KO.get(n, n)


def lines(s):
    """화면에 그대로 보일 짧은 줄 (해요체가 아닌 표기 줄)."""
    if not s or not s.get("calls") and not s.get("tools", {}).get("n"):
        return []
    t = s["tokens"]
    total = t["in"] + t["out"] + t["cache_read"] + t["cache_write"]
    out = ["$%.2f어치 · 요청 %d번 · 토큰 %s" % (s["cost"], s["calls"], _tok(total))]
    if total:
        out.append("새로 읽음 %s · 다시 읽음 %s · 씀 %s" % (_tok(t["in"] + t["cache_write"]), _tok(t["cache_read"]), _tok(t["out"])))
    if s["models"]:
        out.append("모델 " + ", ".join("%s %d번 $%.2f" % (_model(m["model"]), m["calls"], m["cost"]) for m in s["models"][:3]))
    tl = s["tools"]
    if tl["n"]:
        top = ", ".join("%s %d" % (_tool(x["name"]), x["n"]) for x in tl["top"][:4])
        out.append("도구 %d번%s · %s" % (tl["n"], (" (실패 %d)" % tl["fail"]) if tl["fail"] else "", top))
    a = s["asks"]
    if a["auto"] or a["plop"] or a["kept"] or a["denied"]:
        bits = []
        if a["auto"]:
            bits.append("설정대로 %d" % a["auto"])
        if a["kept"]:
            bits.append("기억한 허용 %d" % a["kept"])
        if a["plop"]:
            bits.append("plop 이 허용 %d" % a["plop"])
        if a["denied"]:
            bits.append("거절 %d" % a["denied"])
        out.append("허락 " + " · ".join(bits))
    tail = []
    if s["errors"]:
        tail.append("오류 %d번" % s["errors"])
    if s["refusals"]:
        tail.append("거절된 요청 %d번" % s["refusals"])
    if s["hooks_ms"] >= 1000:
        tail.append("훅 %s" % _sec(s["hooks_ms"]))
    if s.get("api_ms"):
        tail.append("AI 응답 %s" % _sec(s["api_ms"]))
    if tail:
        out.append(" · ".join(tail))
    return out


def _rows(where, args):
    if not _S["db"] or not os.path.exists(_S["db"]):
        return []
    c = _db()
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute("SELECT * FROM ev WHERE " + where, args)]
    finally:
        c.close()


def job_meter(ids):
    ids = [int(i) for i in ids or [] if str(i).isdigit()]
    if not ids:
        return None
    rows = _rows("job IN (%s)" % ",".join("?" * len(ids)), tuple(ids))
    return _sum(rows) if rows else None


def window(hours=24, titles=None):
    hours = max(1.0, min(float(hours or 24), 24 * 30))
    since = time.time() - hours * 3600
    rows = _rows("at >= ?", (since,))
    s = _sum(rows)
    jobs = {}
    for r in rows:
        if r["name"] == "api_request" and r["job"] is not None:
            j = jobs.setdefault(r["job"], {"id": r["job"], "cost": 0.0, "calls": 0})
            j["cost"] += r["cost"] or 0
            j["calls"] += 1
    top = sorted(jobs.values(), key=lambda x: -x["cost"])[:8]
    for j in top:
        j["cost"] = round(j["cost"], 4)
        if titles:
            try:
                j["title"] = titles(j["id"]) or ""
            except Exception as _oops_e:
                oops.note(_oops_e)
    s.update(hours=hours, since=since, jobs=len(jobs), top=top, collector=status())
    if s.get("hub_calls"):
        s["lines"].append("plop 허락 중계가 붙은 요청 %d%% · 그중 plop 이 실제로 물은 허락 %d번" % (
            round(100 * s["hub_share"]), s["asks"]["plop"] + s["asks"]["by"].get("reject:user_reject", 0)))
    elif s.get("calls"):
        s["lines"].append("plop 허락 중계가 붙은 요청 없음")
    return s


_BRIEF = {"at": 0.0, "v": None}


def brief(ttl=60):
    """state.usage.meter: 오늘(자정부터) plop 이 띄운 Claude 가 쓴 것 한 줄. 60초 묶어 둠."""
    if time.time() - _BRIEF["at"] < ttl:
        return _BRIEF["v"]
    lt = time.localtime()
    since = time.mktime((lt.tm_year, lt.tm_mon, lt.tm_mday, 0, 0, 0, 0, 0, -1))
    rows = _rows("at >= ?", (since,))
    v = None
    if rows:
        s = _sum(rows)
        jobs = len({r["job"] for r in rows if r["name"] == "api_request" and r["job"] is not None})
        bits = ["일 %d개" % jobs if jobs else "", "요청 %d번" % s["calls"]]
        asked = s["asks"]["plop"] + s["asks"]["by"].get("reject:user_reject", 0)
        if s["hub_calls"]:
            bits.append("허락 중계 붙은 요청 %d%%" % round(100 * s["hub_share"]))
            bits.append("plop 이 물은 허락 %d번" % asked)
        v = {"cost": s["cost"], "calls": s["calls"], "jobs": jobs, "hub_share": s["hub_share"], "asked": asked,
             "denied": s["asks"]["denied"], "errors": s["errors"], "since": since, "sub": " · ".join(b for b in bits if b)}
    _BRIEF.update(at=time.time(), v=v)
    return v


def status():
    return {"on": on(), "port": _S["port"], "got": _S["got"], "bad": _S["bad"], "err": _S["err"]}


# ---------- 주소 ----------
def install(store, routes, bad, data_dir):
    _S["store"] = store
    start(data_dir)
    base = getattr(store, "usage_fn", None)

    def usage_fn(st):   # state.usage.meter 를 더한다 (예전 값은 그대로)
        u = base(st) if base else None
        if isinstance(u, dict) and on():
            try:
                m = brief()
                if m:
                    u["meter"] = m
            except Exception as _oops_e:
                oops.note(_oops_e)
        return u

    if base is not None:
        store.usage_fn = usage_fn

    def _title(jid):
        try:
            r = store.q("SELECT title FROM jobs WHERE id=?", (jid,))
            return (r[0]["title"] if r else "") or ""
        except Exception:
            return ""

    def r_job(h, qs, jid):
        jid = int(jid)
        ids = [jid]
        try:
            ids += [k["id"] for k in store.children(jid)]
        except Exception as _oops_e:
            oops.note(_oops_e)
        return {"job": jid, "meter": job_meter(ids), "collector": status()}

    def r_window(h, qs):
        try:
            hours = float((qs.get("hours") or qs.get("h") or ["24"])[0])
        except ValueError:
            raise bad(400, "hours 는 숫자여야 해요.")
        return {"meter": window(hours, _title)}

    routes += [(r"/jobs/(\d+)/meter", "GET", r_job), (r"/usage/meter", "GET", r_window)]
    return _S["port"]
