# -*- coding: utf-8 -*-
"""meter-1203 시험: 수집기 받기·열쇠·거르기·묶기·환경. 임시 폴더에서 돈다 (진짜 plop 기록을 건드리지 않음).
python3 tests/otel_1203_test.py"""
import json, os, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
os.environ.pop("HUB_METER", None)
import otel  # noqa: E402

otel._conf = lambda: {}
ok = fail = 0


def check(name, cond):
    global ok, fail
    if cond:
        ok += 1
    else:
        fail += 1
        print("실패:", name)


def kv(k, v):
    if isinstance(v, bool):
        return {"key": k, "value": {"boolValue": v}}
    if isinstance(v, int):
        return {"key": k, "value": {"intValue": str(v)}}
    if isinstance(v, float):
        return {"key": k, "value": {"doubleValue": v}}
    return {"key": k, "value": {"stringValue": str(v)}}


def rec(name, seq, **a):
    attrs = [kv("event.name", name), kv("event.sequence", seq), kv("session.id", "s1"), kv("user.email", "x@example.com"),
             kv("prompt.id", "p1")] + [kv(k.replace("__", "."), v) for k, v in a.items()]
    return {"timeUnixNano": str(int(time.time() * 1e9)), "body": {"stringValue": "claude_code." + name}, "attributes": attrs}


def batch(records, job="77", role="work", mcp="hub"):
    res = [kv("plop.role", role), kv("service.name", "claude-code")]
    if job:
        res.append(kv("plop.job", job))
    if mcp:
        res.append(kv("plop.mcp", mcp))
    return {"resourceLogs": [{"resource": {"attributes": res}, "scopeLogs": [{"logRecords": records}]}]}


def post(body, token=None, path="/v1/logs", ctype="application/json"):
    data = json.dumps(body).encode()
    r = urllib.request.Request("http://127.0.0.1:%d%s" % (otel._S["port"], path), data=data, method="POST",
                               headers={"Content-Type": ctype, otel.HDR: token if token is not None else otel._S["token"]})
    try:
        with urllib.request.urlopen(r, timeout=5) as f:
            return f.status
    except urllib.error.HTTPError as e:
        return e.code


tmp = tempfile.mkdtemp(prefix="meter-test-")
port = otel.start(tmp)
check("수집기가 켜짐", bool(port))
check("meter.db 생김", os.path.exists(os.path.join(tmp, "meter.db")))

class R:
    role, job_id, tools = "work", 77, "full"
e = otel.env(R(), mcp="hub")
check("환경: 켜기", e.get("CLAUDE_CODE_ENABLE_TELEMETRY") == "1")
check("환경: 주소", e.get("OTEL_EXPORTER_OTLP_LOGS_ENDPOINT") == "http://127.0.0.1:%d/v1/logs" % port)
check("환경: json", e.get("OTEL_EXPORTER_OTLP_LOGS_PROTOCOL") == "http/json")
check("환경: 일 번호·역할·연결", e.get("OTEL_RESOURCE_ATTRIBUTES") == "plop.role=work,plop.job=77,plop.mcp=hub")
check("환경: 말 안 남김", e.get("OTEL_LOG_USER_PROMPTS") == "0" and e.get("OTEL_LOG_TOOL_DETAILS") == "0")
check("환경: 열쇠", e.get("OTEL_EXPORTER_OTLP_HEADERS") == "%s=%s" % (otel.HDR, otel._S["token"]))
class T:
    role, job_id = "talk", 12
check("대화는 일 번호 없음", "plop.job" not in otel.env(T())["OTEL_RESOURCE_ATTRIBUTES"])
class Bad:
    role, job_id = "work", "7,evil=1"
check("속성 값 걸러짐", "," not in otel.env(Bad())["OTEL_RESOURCE_ATTRIBUTES"].split("plop.job=")[1])

recs = [
    rec("api_request", 1, model="claude-opus-5-5", cost_usd=0.40, input_tokens=10, output_tokens=200, cache_read_tokens=30000,
        cache_creation_tokens=5000, duration_ms=3000, request_id="r1", effort="high", query_source="main"),
    rec("api_request", 2, model="claude-haiku-4-5", cost_usd=0.01, input_tokens=100, output_tokens=20, duration_ms=300, request_id="r2"),
    rec("tool_decision", 3, tool_name="Bash", decision="accept", source="config", tool_use_id="t1"),
    rec("tool_decision", 4, tool_name="Write", decision="accept", source="user_temporary", tool_use_id="t2"),
    rec("tool_decision", 5, tool_name="Bash", decision="reject", source="user_reject", tool_use_id="t3"),
    rec("tool_result", 6, tool_name="Bash", success="true", duration_ms="120", tool_use_id="t1"),
    rec("tool_result", 7, tool_name="Write", success="false", duration_ms="5", tool_use_id="t2"),
    rec("api_error", 8, model="claude-opus-5-5", error="overloaded", status_code="529", attempt=2, request_id="r3"),
    rec("hook_execution_complete", 9, hook_event="PostToolUse", total_duration_ms="1500"),
    rec("user_prompt", 10, prompt="<REDACTED>"),
]
check("열쇠 없으면 거절", post(batch(recs), token="nope") == 401)
check("열쇠 맞으면 받음", post(batch(recs)) == 200)
check("같은 것 다시 와도 한 번", post(batch(recs)) == 200)
check("지표 주소는 조용히 받음", post({"resourceMetrics": []}, path="/v1/metrics") == 200)
check("json 아니면 거절", post(batch(recs), ctype="application/x-protobuf") == 415)
post(batch([rec("api_request", 1, model="claude-sonnet-5-5", cost_usd=0.05, request_id="t-1")], job=None, role="talk", mcp=""))

m = otel.job_meter([77])
check("일 묶음 있음", m is not None)
check("요청 2번", m["calls"] == 2)
check("비용 합", abs(m["cost"] - 0.41) < 1e-9)
check("토큰", m["tokens"] == {"in": 110, "out": 220, "cache_read": 30000, "cache_write": 5000})
check("모델 순서", m["models"][0]["model"] == "claude-opus-5-5")
check("허락: 설정 1, plop 1, 거절 1", (m["asks"]["auto"], m["asks"]["plop"], m["asks"]["denied"]) == (1, 1, 1))
check("도구 2번 실패 1", (m["tools"]["n"], m["tools"]["fail"]) == (2, 1))
check("오류·재시도", (m["errors"], m["retries"]) == (1, 1))
check("훅 시간", m["hooks_ms"] == 1500)
check("연결 붙은 비율", m["hub_share"] == 1.0)
check("말 기록은 안 쌓임", not otel._rows("name='user_prompt'", ()))
check("메일 안 쌓임", "example.com" not in open(os.path.join(tmp, "meter.db"), "rb").read().decode("latin-1"))
check("줄: 첫 줄", m["lines"][0].startswith("$0.41어치 · 요청 2번"))
check("줄: 허락", any(l.startswith("허락 설정대로 1") and "plop 이 허용 1" in l and "거절 1" in l for l in m["lines"]))
check("줄: 모델", any("Opus 1번 $0.40" in l for l in m["lines"]))
check("없는 일은 None", otel.job_meter([999]) is None)

w = otel.window(24, titles=lambda j: "제목%d" % j)
check("기간: 요청 3번", w["calls"] == 3)
check("기간: 일 1개", w["jobs"] == 1 and w["top"][0]["title"] == "제목77")
check("기간: 역할별", {r["role"] for r in w["roles"]} == {"work", "talk"})
check("기간: 연결 비율 2/3", w["hub_share"] == round(2 / 3, 3))
check("기간: 연결 줄", any(l.startswith("plop 허락 중계가 붙은 요청 67%") for l in w["lines"]))
check("상태", w["collector"]["on"] and w["collector"]["bad"] >= 1)
save_rows = otel.rows_from(batch([rec("api_request", 1, model="claude-sonnet-5-5", cost_usd=0.02, request_id="solo")], job="88", role="plan", mcp=""))
check("연결 없는 일 줄", otel._sum([dict(r, id=0) for r in save_rows])["hub_calls"] == 0)

b = otel.brief(ttl=0)
check("오늘 한 줄", b and b["calls"] == 3 and b["jobs"] == 1 and "허락 중계 붙은 요청 67%" in b["sub"] and "plop 이 물은 허락 2번" in b["sub"])
class St:
    usage_fn = staticmethod(lambda st: {"week": 1})
    def q(self, *a):
        return []
    def children(self, j):
        return []
st = St()
otel.stop()
routes = []
otel.install(st, routes, Exception, tmp)
check("주소 둘", [r[0] for r in routes] == [r"/jobs/(\d+)/meter", r"/usage/meter"])
otel._BRIEF["at"] = 0
u = st.usage_fn(st)
check("state.usage 에 meter", u.get("week") == 1 and u.get("meter", {}).get("calls") == 3)
check("일 주소", routes[0][2](None, {}, "77")["meter"]["calls"] == 2)
check("기간 주소", routes[1][2](None, {"hours": ["24"]})["meter"]["calls"] == 3)

otel.stop()
check("끄면 환경 없음", otel.env(R()) == {})
print("통과 %d, 실패 %d" % (ok, fail))
sys.exit(1 if fail else 0)
