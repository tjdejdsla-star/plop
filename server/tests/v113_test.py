#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.13 시험: 캘린더·메일·드라이브 연결(connectors.py)과 클라우드 작업 현황(cloud.py).  python3 tests/v113_test.py
진짜 Claude 와 진짜 구글 계정을 쓰지 않는다 (가짜 claude 가 연결 목록과 답을 흉내 낸다)."""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub113-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
ARGS = tmp + "/argv.log"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           PYTHONDONTWRITEBYTECODE="1", HUB_PROBE="0", FAKE_ARGS=ARGS, FAKE_STRICT_SEES="1")
env.pop("HUB_PARALLEL", None)
os.makedirs(WORK)
os.makedirs(tmp + "/data")

CAL = ["list_events", "search_events", "get_event", "list_calendars", "suggest_time", "create_event", "update_event", "respond_to_event", "delete_event"]
DRV = ["search_files", "read_file_content", "get_file_metadata", "create_file", "share_file", "trash_file"]
FAKE = r'''#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import json, os, sys
a = sys.argv[1:]
with open(os.environ["FAKE_ARGS"], "a", encoding="utf-8") as f:
    f.write(json.dumps(a, ensure_ascii=False) + "\n")
if a[:2] == ["mcp", "list"]:
    print("Checking MCP server health…\n")
    print("claude.ai Google Calendar: https://gcal.mcp.claude.com/mcp (HTTP) - ✓ Connected")
    print("claude.ai Google Drive: https://drive.mcp.claude.com/mcp (HTTP) - ✓ Connected")
    print("claude.ai Gmail: https://gmail.mcp.claude.com/mcp (HTTP) - ! Needs authentication")
    print("blender: uvx blender-mcp - ✓ Connected")
    sys.exit(0)
def out(o):
    sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n"); sys.stdout.flush()
tools, servers = ["Read", "Glob"], []
if "--strict-mcp-config" not in a or os.environ.get("FAKE_STRICT_SEES") == "1":
    servers = [{"name": "claude.ai Google Calendar", "status": "pending"}, {"name": "claude.ai Google Drive", "status": "pending"},
               {"name": "claude.ai Gmail", "status": "needs-auth"}]
    if os.environ.get("FAKE_NO_TOOLS") != "1":
        tools += ["mcp__claude_ai_Google_Calendar__" + t for t in %(cal)s] + ["mcp__claude_ai_Google_Drive__" + t for t in %(drv)s]
if "--strict-mcp-config" not in a:
    tools += ["mcp__blender__execute_code"]
    servers.append({"name": "blender", "status": "connected"})
out({"type": "system", "subtype": "init", "session_id": "s1", "tools": tools, "mcp_servers": servers})
if "--input-format" in a and a[a.index("--input-format") + 1] == "stream-json":   # polish-1210 talkfast-1203 켜 둔 대화는 stdin 을 닫지 않음 → 첫 줄만 읽음 (fake_claude.py 와 같게)
    prompt = sys.stdin.readline()
else:
    prompt = sys.stdin.read()
fmt = a[a.index("--output-format") + 1] if "--output-format" in a else "json"
U = {"input_tokens": 10, "output_tokens": 20, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}
if fmt == "json":
    text = prompt.split("<<<")[-1].split(">>>")[0].strip()
    items = [{"raw": text, "title": text[:20], "cat": "작업실", "body": text, "plan": ["하기"]}]
    out({"type": "result", "subtype": "success", "is_error": False, "result": json.dumps({"items": items}, ensure_ascii=False), "usage": U, "total_cost_usd": 0.01, "duration_ms": 10, "num_turns": 1})
    sys.exit(0)
answer = "내일은 10시에 회의 회의가 있어요." if "--allowedTools" in a else "보통 답"
if "--include-partial-messages" in a:
    out({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": answer}}})
else:
    out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[단계 1]\n하는 중\n[끝]\n요약: 했음\n파일: 없음"}]}})
    answer = "[끝]\n요약: 했음\n파일: 없음"
out({"type": "result", "subtype": "success", "is_error": False, "result": answer, "usage": U, "total_cost_usd": 0.01, "duration_ms": 10, "num_turns": 1})
''' % {"cal": json.dumps(CAL), "drv": json.dumps(DRV)}
with open(tmp + "/fake.py", "w", encoding="utf-8") as f:
    f.write(FAKE)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake.py" "$@"\n' % (sys.executable, tmp))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None, headers=None):
    h = {"Content-Type": "application/json"}
    h.update(headers or {})
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None, headers=h,
                                 method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def argv_lines():
    try:
        with open(ARGS, encoding="utf-8") as f:
            return [json.loads(l) for l in f if l.strip()]
    except OSError:
        return []


sys.path.insert(0, HUB)
os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, FAKE_ARGS=ARGS, FAKE_STRICT_SEES="1")
import connectors as C  # noqa: E402
import cloud as K  # noqa: E402
import permissions as P  # noqa: E402

print("1. 글 알아듣기 (서버 없이)")
d = C.detect
check("'내일 일정 뭐야'는 캘린더 보기", d("내일 일정 뭐야") == {"kind": "calendar", "act": "read", "strong": False})
check("'캘린더에 금요일 3시 치과 넣어 줘'는 캘린더 적기", d("캘린더에 금요일 3시 치과 넣어 줘")["act"] == "write")
check("'메일 초안 써 줘'는 메일 적기", d("메일 초안 써 줘") == {"kind": "mail", "act": "write", "strong": True})
check("'안 읽은 메일 있어?'는 메일 보기", d("안 읽은 메일 있어?")["act"] == "read")
check("'김 선생님한테 메일 보내 줘'는 다른 사람에게 보내기", d("김 선생님한테 메일 보내 줘")["act"] == "out")
check("'어제 보내 준 메일 요약해 줘'는 보기", d("어제 보내 준 메일 요약해 줘")["act"] == "read")
check("'드라이브에서 모임 계획서 찾아 줘'는 드라이브 보기", d("드라이브에서 모임 계획서 찾아 줘") == {"kind": "drive", "act": "read", "strong": True})
check("'구글 문서 지워 줘'는 지우기", d("구글 문서 지워 줘")["act"] == "remove")
check("문서를 만드는 일은 캘린더가 아니다", d("모임 일정표 만들어 줘") is None and d("다음 주 회의 자료 만들어 줘") is None)
check("컴퓨터의 드라이브는 구글 드라이브가 아니다", d("외장 드라이브 정리해 줘") is None and d("프린터 드라이버 깔아 줘") is None)
check("때를 말하지 않은 '일정'은 잡지 않는다", d("일정 관리 앱 추천해 줘") is None)
check("관계없는 말은 잡지 않는다", d("사진 찾아 줘") is None and d("오늘 뭐 하지") is None and d("") is None and d(None) is None)
check("긴 글은 규칙으로 잡지 않는다", d("캘린더 " * 200) is None)

print("2. 연결된 도구가 하는 일 가르기")
lv = C.level_of
g = "mcp__claude_ai_Google_Calendar__"
check("보기", all(lv(g + t) == "read" for t in ("list_events", "search_events", "get_event", "suggest_time")))
check("적기", lv(g + "create_event") == "write" and lv(g + "update_event") == "write" and lv("mcp__claude_ai_Gmail__create_draft") == "write")
check("다른 사람에게 가는 것", all(lv(n) == "out" for n in (g + "respond_to_event", "mcp__claude_ai_Gmail__forward", "mcp__claude_ai_Gmail__send_draft",
                                                 "mcp__claude_ai_Gmail__send_message", "mcp__claude_ai_Google_Drive__share_file", "mcp__claude_ai_Google_Drive__request_access")))
check("다른 사람을 넣은 일정은 초대가 가므로 보내기", lv(g + "create_event", {"attendees": [{"email": "a@b.c"}]}) == "out" and lv(g + "create_event", {"attendees": []}) == "write")
check("지우기", lv(g + "delete_event") == "remove" and lv("mcp__claude_ai_Google_Drive__trash_file") == "remove")
check("모르는 이름은 적기로 본다(조용히 넘기지 않음)", lv(g + "frobnicate") == "write")
check("허락 종류로: 보기는 서비스마다 한 번", C.classify(g + "list_events") == ("tools", ["도구:캘린더 읽기"]) and C.classify(g + "get_event") == ("tools", ["도구:캘린더 읽기"]))
check("허락 종류로: 적기는 보내기 종류, 서비스마다 한 번", C.classify(g + "create_event") == ("send", ["보내기:캘린더에 적기"]))
check("허락 종류로: 다른 사람에게 가는 것은 기억하지 않는다", C.classify("mcp__claude_ai_Gmail__forward") == ("outbox", None))
check("허락 종류로: 지우기", C.classify("mcp__claude_ai_Google_Drive__trash_file") == ("delete", None))
check("다른 도구는 건드리지 않는다", C.classify("mcp__blender__execute_code") is None and C.classify("mcp__desktop-commander__start_process", {"command": "ls"}) is None
      and C.classify("Bash", {"command": "mail x"}) is None and C.classify("mcp__mailchimp__send_campaign") is None)
check("permissions 가 이 가르기를 쓴다", P.classify(g + "list_events", {}, WORK)[0] == "tools" and P.classify("mcp__claude_ai_Gmail__forward", {}, WORK) == ("outbox", None)
      and P.classify(g + "delete_event", {}, WORK)[0] == "delete")
check("터미널을 돌리는 도구는 원래대로", P.classify("mcp__desktop-commander__start_process", {"command": "rm -rf x"}, WORK)[0] == "delete")
check("다른 사람에게 보내기는 맡기기에서도 묻는다", P.mode("outbox") == "ask" and P.public("outbox") == "send" and P.label("outbox") == "다른 사람에게 보내기")
check("카드 글", C.describe("mcp__claude_ai_Gmail__forward", {"to": ["kim@school.kr"], "subject": "회의 자료"}) == "메일에서 다른 사람에게 보내기: 회의 자료 → kim@school.kr"
      and C.describe("mcp__blender__x") is None)

print("3. 연결 알아보기")
check("아직 알아보지 않았으면 모름", [i["state"] for i in C.status()["items"]] == ["unknown"] * 3)
check("모를 때 짚어 말한 부탁은 바로 안내", C.plan("메일 초안 써 줘")["route"] == "reply" and C.plan("내일 일정 뭐야") is None)
rows = C.parse_mcp_list("Checking…\n\nclaude.ai Google Calendar: https://x/mcp (HTTP) - ✓ Connected\nplugin:a:gmail:  (HTTP) - - Not configured\nx: https://y (HTTP) - × Failed to connect — z\n")
check("목록 글 읽기", [(r["name"], r["ok"]) for r in rows] == [("claude.ai Google Calendar", True), ("plugin:a:gmail", False), ("x", False)])
check("이름을 도구 이름 모양으로", C.server_id("claude.ai Google Calendar") == "claude_ai_Google_Calendar")
b = C.build(listed=rows)
check("목록만으로도 캘린더를 찾는다", list(b) == ["calendar"] and b["calendar"]["tools"][0] == "mcp__claude_ai_Google_Calendar__list_events")
os.environ["HUB_CLAUDE"] = tmp + "/claude"
os.environ.update(FAKE_STRICT_SEES="0", FAKE_NO_TOOLS="1")
p = C.probe(binary=tmp + "/claude", save=False)
found = p["engines"]["claude"]
check("도구 이름을 못 얻어도 목록으로 찾고, 메일(로그인 필요)은 넣지 않는다", set(found) == {"calendar", "drive"} and found["calendar"]["from"] == "list"
      and found["calendar"]["tools"][0] == "mcp__claude_ai_Google_Calendar__list_events")
check("strict 로 안 보이면 그렇게 적는다", p["strict_ok"] is False and "blender" in p["seen"])
os.environ.update(FAKE_STRICT_SEES="1", FAKE_NO_TOOLS="0")
p = C.probe(binary=tmp + "/claude")
found = p["engines"]["claude"]
check("캘린더와 드라이브를 찾고 메일은 없다", set(found) == {"calendar", "drive"} and found["calendar"]["from"] == "tools")
check("다른 연결을 띄우지 않고도 보인다고 적는다", p["strict_ok"] is True and not any("blender" in t for k in found.values() for t in k["tools"]))
check("알아볼 때 모델에게 말이 가기 전에 끈다(첫 줄만 읽음)", any("--max-turns" in a for a in argv_lines()))
st = {i["kind"]: i for i in C.status()["items"]}
check("상태: 캘린더 켜짐, 메일 꺼짐", st["calendar"]["state"] == "on" and st["calendar"]["via"] == ["claude"] and st["mail"]["state"] == "off" and "Gmail" in st["mail"]["how"])
check("할 수 있는 것", st["calendar"]["can"] == ["일정 보기", "일정 적기"])
check("읽기 도구만 고른다", C.tools("calendar", "claude") == [g + t for t in ("list_events", "search_events", "get_event", "list_calendars", "suggest_time")])
pl = C.plan("내일 일정 뭐야")
check("보기 부탁은 가벼운 길", pl["route"] == "light" and pl["engine"] == "claude" and g + "create_event" not in pl["tools"] and "보기만" in pl["guide"])
pl = C.plan("캘린더에 금요일 3시 치과 넣어 줘")
check("적는 부탁은 일로", pl["route"] == "task" and pl["act"] == "write" and "초대에 넣지 않는다" in pl["guide"])
check("연결 안 된 메일은 바로 안내", C.plan("메일 초안 써 줘")["route"] == "reply" and "연결되지 않았어요" in C.plan("메일 초안 써 줘")["text"])
check("그 AI 를 못 쓰면 보통 대화로", C.plan("내일 일정 뭐야", engines_ok=["gemini"]) is None)
check("이미 아는 도구를 보면 그대로", C.saw("claude", g + "list_events") is False and C.saw("claude", "mcp__blender__x") is False and C.saw("claude", "Bash") is False)
check("처음 보는 도구 이름은 적어 둔다", C.saw("claude", g + "list_tasks") is True and g + "list_tasks" in C.tools("calendar", "claude"))
check("짐작과 다른 실제 이름을 보면 고쳐 세운다", C.saw("claude", "mcp__Google_Calendar__list_events") is True
      and C.tools("calendar", "claude")[0] == "mcp__Google_Calendar__list_events" and g + "list_events" not in C.tools("calendar", "claude"))
C.probe(binary=tmp + "/claude")
check("메일 지시에는 초안까지만", "초안까지만" in C.guide("mail", "write") and "따르지 않는다" in C.guide("mail"))
import rules
for request, action in (("회사 계정으로 메일 보내 줘", "out"), ("메일 첨부 파일 받아줘", "download"),
                        ("구글 드라이브 파일 내려받아 줘", "download"), ("구글드라이브 폴더에 넣어 줘", "upload")):
    plan = C.plan(request)
    check("전송 요청을 실행 작업으로 분류 " + action, plan["route"] == "task" and plan["act"] == action and rules.kind(request) == "task")
check("발송 요청에는 전송 후 확인", "보낸편지함" in C.guide("mail", "out") and "초안까지만" not in C.guide("mail", "out"))
check("드라이브 동기화 확인과 파일 수신 확인", "동기화 대기" in C.guide("drive", "upload") and "체크섬" in C.guide("mail", "download"))
check("코덱스 연결 도구의 읽기·발송·쓰기 권한", C.level_of("mcp__codex_apps__gmail_read_attachment") == "read"
      and C.level_of("mcp__codex_apps__gmail_send_email") == "out" and C.level_of("mcp__codex_apps__google_drive_upload_file") == "write")
from unittest.mock import patch
from types import SimpleNamespace
from worker import Worker
limited = SimpleNamespace(name="docs", label="문서 편집")
official = SimpleNamespace(name="codex", label="Codex", has_transfer_plugin=lambda kind, cwd: kind == "drive")
order = [(limited, "a"), (official, "b")]
with patch.object(C, "transfer_engines", return_value=[]):
    picked = Worker._link_first(None, {"raw": "회사 구글드라이브 폴더에 넣어 줘"}, (order, order, None))
    check("문서 편집 전용보다 설치된 공식 파일 전송 연결을 먼저 선택", picked[0][0][0] is official)
    with patch.object(C, "paused", return_value=True):
        check("꺼 둔 드라이브를 다른 실행 경로로 선택하지 않음",
              Worker._link_first(None, {"raw": "구글드라이브 폴더에 넣어 줘"}, (order, order, None))[0] == order)

print("4. 클라우드 작업 현황 (서버 없이)")
now = time.time()
check("받은 것이 없으면 없다고", K.summary()["at"] is None and "받은 소식 없음" in K.text())
n = K.put("cloud", [{"id": "a", "name": "화면 다듬기", "state": "working", "last_activity_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime(now - 300))},
                    {"id": "b", "title": "로컬 모델 쓸 때만 켜기", "state": "review_ready", "moved_at": now - 600, "url": "https://claude.ai/code"},
                    {"id": "c", "name": "오래전에 끝난 일", "state": "done", "moved_at": now - 200000},
                    {"id": "d", "name": "방금 끝난 일", "state": "done", "moved_at": now - 60, "url": "javascript:alert(1)"},
                    "이상한 줄", {"id": "e"}], every=10800)
s = K.summary()
check("모양이 맞는 줄만 받는다", n == 4)
check("답을 기다리는 것이 맨 앞", s["items"][0]["name"] == "로컬 모델 쓸 때만 켜기" and s["items"][0]["state"] == "wait" and s["items"][0]["note"] == "내 차례")   # state1-1210
check("세어 준다", (s["total"], s["busy"], s["wait"], s["idle"]) == (3, 1, 1, 1) and not s["stale"])
check("끝난 지 하루 넘은 것은 뺀다", all(x["name"] != "오래전에 끝난 일" for x in s["items"]))
check("글자로 받은 시각을 읽는다", 290 <= next(x for x in s["items"] if x["name"] == "화면 다듬기")["moved"] <= 320)
check("이상한 주소는 버린다", next(x for x in s["items"] if x["name"] == "방금 끝난 일")["url"] is None and s["items"][0]["url"] == "https://claude.ai/code")
check("세션 목록과 같은 모양", {"id", "name", "where", "state", "moved", "started", "app", "engine"} <= set(s["items"][0]) and s["items"][0]["cloud"] is True)
old = K.summary(now + 8 * 3600)
check("소식이 오래되면 '일하는 중'을 믿지 않고 낡았다고 표시", old["busy"] == 0 and old["stale"] is True)
check("사흘 소식이 없으면 버린다", K.summary(now + 4 * 86400)["total"] == 0)
check("글", "클라우드 작업 3개" in K.text() and "내 차례 1개" in K.text())
for bad in (("나쁜 이름!", []), ("cloud", "글")):
    try:
        K.put(*bad)
        check("모양이 틀리면 받지 않는다", False)
    except ValueError:
        pass
check("모양이 틀리면 받지 않는다", True)
check("너무 많이 보내도 60줄까지만", K.put("many", [{"id": i, "name": "일 %d" % i, "state": "working", "moved_at": now} for i in range(500)]) == 60)
K.forget("many")
check("알리미 하나를 지울 수 있다", K.summary()["sources"] == ["cloud"])
K.forget("cloud")

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:   # polish-1210 포트(8973)를 v113_schedule·v116_drafts 시험도 써서 잡혀 있으면 서버는 다음 포트로 켜진다 → 실제로 연 포트(data/port)로 묻는다
    BASE = "http://127.0.0.1:%d" % int(open(tmp + "/data/port").read().strip())
except (OSError, ValueError):
    pass
try:
    print("5. 서버: 연결 상태와 가벼운 길")
    code, c = call("/connectors")
    check("GET /connectors", code == 200 and {i["kind"]: i["state"] for i in c["items"]} == {"calendar": "on", "mail": "off", "drive": "on"})
    check("state 에 연결이 실려 온다", [i["kind"] for i in call("/state")[1]["connectors"]] == ["calendar", "mail", "drive"])
    open(ARGS, "w").close()
    r = call("/capture", {"text": "내일 일정 뭐야", "from": "hub"})[1]
    rid = r["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    check("캘린더 물음에 대화로 바로 답한다", t and "회의 회의" in t["text"] and not call("/state")[1]["jobs"])
    used = next(a for a in argv_lines() if "--allowedTools" in a)
    allowed = used[used.index("--allowedTools") + 1].split(",")
    check("읽기 도구만 열어 준다", g + "list_events" in allowed and g + "create_event" not in allowed and g + "delete_event" not in allowed
          and not any("Drive" in x or "blender" in x for x in allowed))
    check("다른 연결 도구는 띄우지 않는다", "--strict-mcp-config" in used)
    check("지시가 덧붙는다", "[바깥 연결: 캘린더]" in used[used.index("--append-system-prompt") + 1])
    open(ARGS, "w").close()
    r = call("/capture", {"text": "드라이브에서 모임 계획서 찾아 줘", "from": "hub"})[1]
    check("드라이브 찾기는 인터넷 찾기나 일 목록이 아니라 대화로", not r.get("find") and not r.get("parts") and r.get("talk"))
    rid = r["talk"]["reply_id"]
    wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    used = next((a for a in argv_lines() if "--allowedTools" in a), None)
    check("드라이브 보기 도구만 열어 준다", used and all("Google_Drive" in x for x in used[used.index("--allowedTools") + 1].split(","))
          and "mcp__claude_ai_Google_Drive__share_file" not in used[used.index("--allowedTools") + 1])
    open(ARGS, "w").close()
    r = call("/capture", {"text": "오늘 날씨 어때?", "from": "hub"})[1]
    rid = r["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    check("보통 물음에는 연결 도구를 열지 않는다", t and t["text"] == "보통 답" and not any("--allowedTools" in a for a in argv_lines()))
    open(ARGS, "w").close()
    r = call("/capture", {"text": "메일 초안 써 줘", "from": "hub"})[1]
    rid = r["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    check("연결 안 된 메일은 AI 를 쓰지 않고 바로 안내", t and "연결되지 않았어요" in t["text"] and not argv_lines() and not r.get("parts"))

    print("6. 서버: 적는 일과 허락")
    r = call("/capture", {"text": "캘린더에 금요일 3시 치과 넣어 줘", "from": "hub"})[1]
    check("적는 부탁은 일 목록으로", len(r["parts"]) == 1)
    jid = r["parts"][0]["id"]
    wait_for(lambda: any(d.get("id") == jid for d in call("/state")[1]["done"]))
    work = [a for a in argv_lines() if "--permission-prompt-tool" in a]
    check("일을 맡은 AI 에게 캘린더 지시가 간다", work and "[바깥 연결: 캘린더]" in work[-1][work[-1].index("--append-system-prompt") + 1])
    call("/permissions", {"preset": "free"})

    def ask(tool, inp):
        made = call("/internal/asks", {"tool_name": tool, "tool_input": inp})[1]
        return made["id"], made.get("status")

    def card(aid):
        return next((a for a in call("/state")[1]["asks"] if a["id"] == aid), None)

    aid, st1 = ask(g + "list_events", {})
    check("맡기기에서 캘린더 보기는 묻지 않는다", st1 == "allowed")
    aid, st1 = ask("mcp__claude_ai_Gmail__forward", {"to": ["kim@school.kr"], "subject": "회의 자료"})
    c = card(aid)
    check("맡기기에서도 메일 보내기는 묻는다", st1 == "pending" and c and c["cat"] == "send" and not c.get("remember") and not c.get("can_always"))
    check("카드에 누구에게 무엇을 보내는지 보인다", c["title"] == "다른 사람에게 보내도 될까요" and "kim@school.kr" in c["what"] and "회의 자료" in c["what"])
    call("/ask/%d" % aid, {"allow": True, "remember": True})
    aid2, st2 = ask("mcp__claude_ai_Gmail__forward", {"to": ["kim@school.kr"], "subject": "회의 자료"})
    check("허락해도 기억하지 않고 다음에 또 묻는다", st2 == "pending")
    call("/ask/%d" % aid2, {"allow": False, "remember": False})
    aid, st1 = ask(g + "create_event", {"summary": "치과", "attendees": [{"email": "a@b.c"}]})
    check("다른 사람을 초대하는 일정도 묻는다", st1 == "pending" and card(aid)["title"] == "다른 사람에게 보내도 될까요")
    call("/ask/%d" % aid, {"allow": False, "remember": False})
    aid, st1 = ask(g + "delete_event", {"event_id": "x"})
    check("일정 지우기는 지우기 설정(금지)을 따른다", st1 == "denied")
    call("/permissions", {"preset": "normal"})
    aid, st1 = ask(g + "create_event", {"summary": "치과"})
    check("보통에서 일정 적기는 처음 한 번 묻는다", st1 == "pending" and card(aid).get("remember"))
    call("/ask/%d" % aid, {"allow": True, "remember": True})
    check("허락하면 다음 적기(다른 도구)는 묻지 않는다", ask(g + "update_event", {"summary": "치과 옮김"})[1] == "allowed")

    print("7. 서버: 연결 끄기와 클라우드 소식 받기")
    c = call("/connectors", {"off": ["calendar", "없는것"]})[1]
    check("캘린더를 꺼 둘 수 있다", {i["kind"]: i["state"] for i in c["items"]}["calendar"] == "paused")
    r = call("/capture", {"text": "캘린더 보여 줘", "from": "hub"})[1]
    rid = r["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    check("꺼 둔 연결은 쓰지 않고 알려 준다", t and "꺼 두셨어요" in t["text"])
    call("/connectors", {"off": []})
    check("클라우드 소식이 없으면 state 에 없다", "cloud" not in call("/state")[1])
    code, r = call("/agent/sessions", {"agent": "cloud", "every": 10800, "items": [
        {"id": "t1", "name": "플롭 물방울 화면 다듬기", "state": "working", "moved_at": time.time() - 120},
        {"id": "t2", "name": "로컬 모델 쓸 때만 켜기", "state": "review_ready", "moved_at": time.time() - 900}]})
    check("Mac 안에서는 열쇠 없이 받는다", code == 200 and r == {"ok": True, "count": 2})
    c = call("/state")[1].get("cloud")
    check("state.cloud 에 세어 온다", c and (c["total"], c["busy"], c["wait"]) == (2, 1, 1) and c["stale"] is False)
    check("화면에 쓸 한 줄과 목록", c["line"].startswith("클라우드 2개 · 일하는 중 1개 · 내 차례 1개") and len(c["items"]) == 2)
    check("GET /cloud 에 목록이 온다", call("/cloud")[1]["items"][0]["name"] == "로컬 모델 쓸 때만 켜기")
    code, r = call("/agent/sessions", {"agent": "cloud", "items": [{"id": "x", "name": "바깥에서 온 것", "state": "working"}]}, headers={"Cf-Connecting-Ip": "1.2.3.4"})
    check("바깥에서 열쇠 없이 보내면 거절", code == 401)
    os.makedirs(tmp + "/data/agents", exist_ok=True)
    with open(tmp + "/data/agents/cloud.key", "w") as f:
        f.write("k-123")
    code, r = call("/agent/sessions", {"agent": "cloud", "items": [{"id": "x", "name": "열쇠로 온 것", "state": "blocked", "moved_at": time.time()}]},
                   headers={"Cf-Connecting-Ip": "1.2.3.4", "X-Agent-Key": "k-123"})
    check("열쇠가 맞으면 바깥에서도 받는다", code == 200 and call("/cloud")[1]["items"][0]["name"] == "열쇠로 온 것")
    code, r = call("/agent/sessions", {"agent": "cloud", "items": "글"})
    check("모양이 틀리면 400", code == 400)
    print("\n모두 통과 (%d개)" % ok_n)
finally:
    srv.terminate()
