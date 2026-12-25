#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.13 시험: 캘린더·메일·드라이브 연결(connectors.py)과 클라우드 작업 현황(cloud.py).  python3 tests/v113_test.py
진짜 Claude 와 진짜 구글 계정을 쓰지 않는다 (가짜 claude 가 연결 목록과 답을 흉내 낸다)."""
import json, os, subprocess, sys, tempfile, threading, time, urllib.request, urllib.error
from unittest.mock import patch
from _tools import check, wait_for

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="plop113-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
ARGS = tmp + "/argv.log"
env = dict(os.environ, PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=WORK, PLOP_SERVER_PORT=str(PORT), PLOP_CLAUDE=tmp + "/claude",
           PYTHONDONTWRITEBYTECODE="1", PLOP_PROBE="0", FAKE_ARGS=ARGS, FAKE_STRICT_SEES="1")
env.pop("PLOP_PARALLEL", None)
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
    print("claude.ai Gmail: https://gmail.mcp.claude.com/mcp (HTTP) - ✔ Connected")   # 로그인이 풀려도 목록은 이렇게 말한다. 첫 줄의 needs-auth 가 맞다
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
if prompt.startswith('{"type"'):
    said = json.loads(prompt)["message"]["content"]
    prompt = said if isinstance(said, str) else "".join(x.get("text") or "" for x in said)
with open(os.environ["FAKE_ARGS"] + ".said", "a", encoding="utf-8") as f:
    f.write(prompt + "\n")
fmt = a[a.index("--output-format") + 1] if "--output-format" in a else "json"
U = {"input_tokens": 10, "output_tokens": 20, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}
if fmt == "json":
    text = prompt.split("<<<")[-1].split(">>>")[0].strip()
    handed = prompt.partition("맡기기로 한 일]\n- ")[2].split("\n")[0]   # 대화 AI 가 앞 대화까지 읽고 풀어 쓴 줄
    items = [{"raw": text, "title": handed or text[:20], "cat": "작업실", "body": text, "plan": ["하기"]}]
    out({"type": "result", "subtype": "success", "is_error": False, "result": json.dumps({"items": items}, ensure_ascii=False), "usage": U, "total_cost_usd": 0.01, "duration_ms": 10, "num_turns": 1})
    sys.exit(0)
last = prompt.split("[받은 말]")[-1]
linked = "--allowedTools" in a and "mcp__" in a[a.index("--allowedTools") + 1]
answer = ("내일은 10시에 회의 회의가 있어요." if linked else "[일로 넘김] 모레 캘린더 일정이 있는지 알려 주기\n확인해 볼게요." if "그 다음 날은" in last
          else "[일로 넘김] 치과 일정을 금요일로 옮기기\n옮겨 둘게요." if "금요일로 옮겨" in last else "보통 답")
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


def linked(a):   # 바깥 연결의 도구를 열고 켰는가 (보통 대화는 인터넷 찾기만 열려 있다)
    return "--allowedTools" in a and "mcp__" in a[a.index("--allowedTools") + 1]


def argv_lines():
    try:
        with open(ARGS, encoding="utf-8") as f:
            return [json.loads(l) for l in f if l.strip()]
    except OSError:
        return []


sys.path.insert(0, PLOP)
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=WORK, FAKE_ARGS=ARGS, FAKE_STRICT_SEES="1")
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
acts = {"캘린더에 금요일 3시 치과 넣기": "write", "내일 회의를 금요일 3시로 옮기기": "write", "내일 회의 취소하기": None, "캘린더의 내일 회의 취소하기": "remove", "구글 시트 매출표에 오늘 값 적기": "write",
        "캘린더 일정 3시로 수정해 줘": "write", "김 선생님 메일에 답장하기": "out", "메일 내용 요약하기": "read", "어제 수정된 구글 문서 찾아 줘": "read", "내일 캘린더 일정이 몇 개인지 알려 주기": "read"}
check("앞 대화까지 읽고 지은 제목도 하는 일을 알아듣는다", {t: (d(t) or {}).get("act") for t in acts} == acts)
check("긴 글은 규칙으로 잡지 않는다", d("캘린더 " * 200) is None)
m = C.mentioned
check("한 말에 든 서비스를 모두 안다(이름을 짚은 것이 먼저)", list(m("오늘 일정이랑 안 읽은 메일 알려줘").items()) == [("mail", True), ("calendar", False)]
      and list(m("메일이랑 캘린더, 드라이브 새 파일도 봐 줘")) == ["calendar", "mail", "drive"] and m("사진 찾아 줘") == m(None) == {})

print("2. 연결된 도구가 하는 일 가르기")
lv = C.level_of
g = "mcp__claude_ai_Google_Calendar__"
check("보기", all(lv(g + t) == "read" for t in ("list_events", "search_events", "get_event", "suggest_time")))
check("적기", lv(g + "create_event") == "write" and lv(g + "update_event") == "write" and lv("mcp__claude_ai_Gmail__create_draft") == "write")
check("다른 사람에게 가는 것", all(lv(n) == "out" for n in (g + "respond_to_event", "mcp__claude_ai_Gmail__forward", "mcp__claude_ai_Gmail__send_draft",
                                                 "mcp__claude_ai_Gmail__send_message", "mcp__claude_ai_Google_Drive__share_file", "mcp__claude_ai_Google_Drive__request_access")))
check("메일 답장은 사람에게 가는 것", lv("mcp__claude_ai_Gmail__reply") == lv("mcp__mail__replyAll") == "out"
      and P.classify("mcp__claude_ai_Gmail__reply", {"body": "네"}, WORK) == P.classify("mcp__mail__sendEmail", {}, WORK) == ("outbox", None))
check("초안을 보기만 하는 것은 읽기", lv("mcp__claude_ai_Gmail__list_drafts") == lv("mcp__claude_ai_Gmail__get_draft") == "read" and lv("mcp__claude_ai_Gmail__update_draft") == "write")
check("메신저로 말을 보내거나 답하는 것도 사람에게 가는 것", all(P.classify("mcp__" + n, {}, WORK) == ("outbox", None) for n in (
    "slack__slack_post_message", "slack__slack_reply_to_thread", "slack__conversations_add_message", "telegram__reply", "discord__sendMessage", "x__send_dm")))
check("사람에게 가지 않는 도구는 그대로", all(P.classify("mcp__" + n, {}, WORK)[0] not in ("outbox", "unclear") for n in (
    "figma__send_feedback", "x__post_process_text", "x__get_dm_history", "slack__slack_send_message_draft", "x__create_chat_completion"))
      and P.classify("mcp__nodeRepl__runRepl", {}, WORK)[0] == "unclear")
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
rows = C.parse_mcp_list("Checking…\n\nclaude.ai Google Calendar: https://x/mcp (HTTP) - ✓ Connected\nplugin:a:gmail:  (HTTP) - - Not configured\nx: https://y (HTTP) - × Failed to connect — z\nm: https://y (HTTP) - ! Needs authentication\n")
check("목록 글 읽기", [(r["name"], r["ok"]) for r in rows] == [("claude.ai Google Calendar", True), ("plugin:a:gmail", False), ("x", False), ("m", False)])
check("이름을 도구 이름 모양으로", C.server_id("claude.ai Google Calendar") == "claude_ai_Google_Calendar")
b = C.build(listed=rows)
check("목록만으로도 캘린더를 찾는다", list(b) == ["calendar"] and b["calendar"]["tools"][0] == "mcp__claude_ai_Google_Calendar__list_events")
many = ["mcp__a_Google_Docs__read_doc", "mcp__a_Google_Drive__search_files", "mcp__a_Google_Drive_2__search_files", "mcp__a_Google_Sheets__get_values"]
b = C.build(tool_names=["mcp__school__get_calendar", *many, "mcp__a_Google_Calendar__list_events", "mcp__suite__gmail_search", "mcp__suite__gmail_get"])
check("같은 서비스에 연결이 여럿이면(문서·드라이브·시트, 계정 둘) 도구를 모두 모은다", b["drive"]["tools"] == many)
check("도구 이름만 비슷한 연결은 그 서비스의 연결이 없을 때만", b["calendar"]["tools"] == ["mcp__a_Google_Calendar__list_events"]
      and b["mail"]["tools"] == ["mcp__suite__gmail_search", "mcp__suite__gmail_get"])
b = C.build(listed=[{"name": "a Google Docs", "ok": True}, {"name": "a Google Drive", "ok": True}, {"name": "b Google Drive", "ok": False}])
check("목록으로 짐작할 때도 이어진 것을 모두", {t.split("__")[1] for t in b["drive"]["tools"]} == {"a_Google_Docs", "a_Google_Drive"})
os.environ["PLOP_CLAUDE"] = tmp + "/claude"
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
drv = "mcp__claude_ai_Google_Drive__"
pl = C.plan("드라이브 최근 파일이랑 내일 일정 알려줘")
check("둘을 함께 물으면 둘 다 연다", pl["route"] == "light" and {g + "list_events", drv + "search_files"} <= set(pl["tools"]) and pl["label"] == "드라이브·캘린더"
      and "[바깥 연결: 드라이브]" in pl["guide"] and "[바깥 연결: 캘린더]" in pl["guide"] and not {g + "create_event", drv + "share_file"} & set(pl["tools"]))
pl = C.plan("안 읽은 메일이랑 내일 일정 알려줘")
check("하나가 이어져 있지 않으면 되는 것은 열고 안 되는 것은 알리게 한다", pl["route"] == "light" and pl["kind"] == "calendar" and all(t.startswith(g) for t in pl["tools"])
      and "메일 쪽은 아직 연결되지 않았어요" in pl["guide"])
check("적는 말도 물음이면 보기로 연다", C.plan("캘린더에 넣어 둔 치과 있어?", act="read")["route"] == "light" and C.plan("내일 회의 메일 초안 써 줘")["route"] == "reply")
check("쓰지 않을 연결과, 같은 연결의 보기 아닌 도구를 막는다", "mcp__blender" in C.others(C.tools("calendar", "claude"))
      and {"mcp__claude_ai_Google_Drive", g + "create_event", g + "delete_event"} <= set(C.others(C.tools("calendar", "claude")))
      and not {"mcp__claude_ai_Google_Calendar", g + "list_events"} & set(C.others(C.tools("calendar", "claude"))))
known = C._raw()
C._save(dict(known, engines=dict({"codex": {"calendar": {"server": "codex_apps", "tools": ["mcp__codex_apps__google_calendar_search"], "from": "seen"}}}, **known["engines"])))
check("도구를 다 아는 AI 가 써 본 것만 아는 AI 보다 먼저", C.engines_for("calendar") == ["claude", "codex"]
      and next(i for i in C.status()["items"] if i["kind"] == "calendar")["can"] == ["일정 보기", "일정 적기"])
C._save(known)
check("이미 아는 도구를 보면 그대로", C.saw("claude", g + "list_events") is False and C.saw("claude", "mcp__blender__x") is False and C.saw("claude", "Bash") is False)
check("처음 보는 도구 이름은 적어 둔다", C.saw("claude", g + "list_tasks") is True and g + "list_tasks" in C.tools("calendar", "claude"))
check("실제 이름을 받아 둔 뒤 새 연결을 보면 더하기만 한다", C.saw("claude", "mcp__Google_Calendar__list_events") is True
      and {"mcp__Google_Calendar__list_events", g + "list_events"} <= set(C.tools("calendar", "claude")))
os.environ.update(FAKE_STRICT_SEES="0", FAKE_NO_TOOLS="1")
C.probe(binary=tmp + "/claude")
check("짐작과 다른 실제 이름을 보면 고쳐 세운다", C.saw("claude", "mcp__Google_Calendar__list_events") is True
      and C.tools("calendar", "claude")[0] == "mcp__Google_Calendar__list_events" and g + "list_events" not in C.tools("calendar", "claude"))
os.environ.update(FAKE_STRICT_SEES="1", FAKE_NO_TOOLS="0")
C.probe(binary=tmp + "/claude")
C._save(dict(known, engines={"claude": {"drive": {"server": "x", "tools": ["mcp__x_Drive__search_files"], "from": "tools"}}}))
open(ARGS, "w").close()
p = C.probe(binary=tmp + "/claude", quick=True)["engines"]["claude"]
check("답을 기다리는 사람이 있을 때는 첫 줄만 보고 새로 이어진 것을 더한다", "list_events" in str(p["calendar"]["tools"]) and "drive" in p and len(argv_lines()) == 1
      and "--strict-mcp-config" not in argv_lines()[0] and C._raw()["strict_ok"] is True)
C.probe(binary=tmp + "/claude")
with patch.object(C, "probe", side_effect=lambda: hold.wait(5)) as look, patch.object(C, "_load", return_value={"at": time.time() - 7 * 3600}):
    hold = threading.Event()
    with patch.dict(os.environ, PLOP_PROBE="0"):
        check("스스로 다시 알아보기를 꺼 두면 알아보지 않음", C.refresh_if_old() is False and not look.called)
    check("오래됐으면 알아보고, 도는 동안에는 겹쳐 돌지 않음", [C.refresh_if_old(), C.refresh_if_old(), C.refresh_if_old(force=True)] == [True, False, False] and look.call_count == 1)
    hold.set()
with patch.object(C, "probe") as look, patch.dict(os.environ, PLOP_PROBE="1"):
    for ago, want in ((30, 0), (3600, 1)):
        with patch.object(C, "_load", return_value={"at": time.time() - ago}):
            check("이어져 있지 않다고 답하기 전에 다시 알아본다(방금 알아봤으면 그대로) %d" % want, C.recheck() is bool(want) and look.call_count == want)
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
from types import SimpleNamespace
from worker import Worker
with patch.object(C, "engines_for", return_value=["codex", "claude"]), patch.object(C, "tools", return_value=["읽기"]):
    who = lambda **k: C.plan("내일 일정 뭐야", **k)["engine"]
    check("같은 연결이 여러 AI 에 있으면 쉬지 않는 AI 에게", who() == "codex" and who(resting=["codex"]) == "claude" and who(resting=["claude", "codex"]) == "codex")
    for cool, used in (({"codex": time.time() + 60, "claude": 1}, {}), ({}, {"codex": 100, "claude": 99})):
        check("한도로 쉬거나 한도를 다 쓴 AI 는 일꾼이 안다", Worker._link_plan(SimpleNamespace(cool=cool, _used=lambda: used), "내일 일정 뭐야")["engine"] == "claude")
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

print("4-1. 사람 없이 메일·일정을 읽는 확인")
import signals
from engines import claude_code
from engines.base import Req
got = []
class Said:
    def __init__(self, eng, req, cmd, **kw):
        got.append((req, cmd))
    def events(self):
        yield {"t": "result", "ok": True, "text": "[]"}
with patch.object(claude_code, "CliRun", Said), patch.object(claude_code.ClaudeCode, "available", lambda self: True), patch.object(P, "talk_read_dirs", return_value=["/문서"]):
    check("일정 읽기", signals._ask_link("calendar", "곧 시작하는 일정") == "[]")
    req, cmd = got.pop()
    check("인터넷·파일 찾기 도구 없이 그 연결의 보기 도구만", cmd[cmd.index("--tools") + 1] == "Read" and "--add-dir" not in cmd and g + "list_events" in cmd[cmd.index("--allowedTools") + 1])
    check("지금 시각을 알려 준다", time.strftime("%Y-%m-%d") in req.prompt and req.prompt.endswith("곧 시작하는 일정"))
    claude_code.ClaudeCode("claude", {}).start(Req("talk", "봐 줘", tools="read", allow=["mcp__plugin_a_mail__get"], data_dir=tmp + "/data", here=PLOP))
    cmd = got.pop()[1]
    check("플러그인에서 온 연결이면 플러그인을 끄지 않는다", "--disable-slash-commands" not in cmd and "mcp__claude_ai_Google_Calendar" in cmd[cmd.index("--disallowedTools") + 1] and "/문서" in cmd)

srv = subprocess.Popen([sys.executable, PLOP + "/server.py"], env=env, stdout=subprocess.PIPE)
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
    used = next(a for a in argv_lines() if linked(a))
    allowed = used[used.index("--allowedTools") + 1].split(",")
    check("읽기 도구만 열어 준다", g + "list_events" in allowed and g + "create_event" not in allowed and g + "delete_event" not in allowed
          and not any("Drive" in x or "blender" in x for x in allowed))
    denied = used[used.index("--disallowedTools") + 1].split(",")
    check("다른 연결 도구는 띄우지 않고, 보기 아닌 도구는 막는다", "--strict-mcp-config" in used and "mcp__blender" in denied and g + "create_event" in denied and not set(allowed) & set(denied))
    check("연결을 볼 때도 플러그인·훅 없이 켠다", "--disable-slash-commands" in used and used[used.index("--tools") + 1] == "Read,Glob,Grep,WebSearch,WebFetch")
    check("이번 말에 그 연결을 쓰는 법이 붙는다", "[바깥 연결: 캘린더]" in open(ARGS + ".said", encoding="utf-8").read())
    open(ARGS + ".said", "w").close()
    rid = call("/capture", {"text": "그 다음 날은?", "from": "hub"})[1]["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    check("연결을 말하지 않고 이어 물어도 일로 만들지 않고 그 자리에서 답한다", t and "회의 회의" in t["text"] and not call("/state")[1]["jobs"] and not call("/state")[1]["done"])
    check("앞 대화로 읽은 뜻을 함께 알린다", "'모레 캘린더 일정이 있는지 알려 주기'라는 말이다" in open(ARGS + ".said", encoding="utf-8").read())
    open(ARGS, "w").close()
    r = call("/capture", {"text": "드라이브에서 모임 계획서 찾아 줘", "from": "hub"})[1]
    check("드라이브 찾기는 인터넷 찾기나 일 목록이 아니라 대화로", not r.get("find") and not r.get("parts") and r.get("talk"))
    rid = r["talk"]["reply_id"]
    wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    used = next((a for a in argv_lines() if linked(a)), None)
    check("드라이브 보기 도구만 열어 준다", used and all("Google_Drive" in x for x in used[used.index("--allowedTools") + 1].split(","))
          and "mcp__claude_ai_Google_Drive__share_file" not in used[used.index("--allowedTools") + 1])
    open(ARGS, "w").close()
    r = call("/capture", {"text": "오늘 날씨 어때?", "from": "hub"})[1]
    rid = r["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    check("보통 물음에는 연결 도구를 열지 않는다", t and t["text"] == "보통 답" and not any(linked(a) for a in argv_lines()))
    open(ARGS, "w").close()
    open(ARGS + ".said", "w").close()
    r = call("/capture", {"text": "메일 초안 써 줘", "from": "hub"})[1]
    rid = r["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    said = open(ARGS + ".said", encoding="utf-8").read()
    check("메일이 이어져 있지 않다는 것을 답하는 AI 가 안다(메일함을 봐야 하는 말인지는 AI 가 정한다)",
          t and t["text"] == "보통 답" and "이렇게 알린다" in said and "연결되지 않았어요" in said and not r.get("parts"))

    print("6. 서버: 적는 일과 허락")
    r = call("/capture", {"text": "캘린더에 금요일 3시 치과 넣어 줘", "from": "hub"})[1]
    check("적는 부탁은 일 목록으로", len(r["parts"]) == 1)
    jid = r["parts"][0]["id"]
    wait_for(lambda: any(d.get("id") == jid for d in call("/state")[1]["done"]))
    work = [a for a in argv_lines() if "--permission-prompt-tool" in a]
    check("일을 맡은 AI 에게 캘린더 지시가 간다", work and "[바깥 연결: 캘린더]" in work[-1][work[-1].index("--append-system-prompt") + 1])
    with open(tmp + "/data/config.json", "w") as f:   # 받은 말을 대화 AI 가 읽고 가를 때
        json.dump({"talk_front": True}, f)
    time.sleep(2.2)   # 설정 파일은 2초에 한 번 본다
    open(ARGS, "w").close()
    r = call("/capture", {"text": "그거 금요일로 옮겨 줘", "from": "hub"})[1]
    work = wait_for(lambda: [a for a in argv_lines() if "--permission-prompt-tool" in a])
    guide = work and work[-1][work[-1].index("--append-system-prompt") + 1]
    check("이어서 시킨 일은 일로 가고, 바꾸는 일로 알려 준다", r["route"]["to"] == "pending" and guide and "[바깥 연결: 캘린더]" in guide and "보기만 한다" not in guide)
    kept = lambda: {j["id"] for k in ("jobs", "done") for j in call("/state")[1][k]}
    before = kept()
    rid = call("/capture", {"text": "그 다음 날은?", "from": "hub"})[1]["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    check("AI 가 가를 때도 이어 묻는 말은 그 자리에서 답한다", t and "회의 회의" in t["text"] and kept() == before)
    os.remove(tmp + "/data/config.json")
    time.sleep(2.2)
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
    check("카드에 누구에게 무엇을 보내는지 보인다", c["title"] == "메일을 보내도 될까요?" and "kim@school.kr" in c["what"] and "회의 자료" in c["what"])
    call("/ask/%d" % aid, {"allow": True, "remember": True})
    aid2, st2 = ask("mcp__claude_ai_Gmail__forward", {"to": ["kim@school.kr"], "subject": "회의 자료"})
    check("허락해도 기억하지 않고 다음에 또 묻는다", st2 == "pending")
    call("/ask/%d" % aid2, {"allow": False, "remember": False})
    aid, st1 = ask(g + "create_event", {"summary": "치과", "attendees": [{"email": "a@b.c"}]})
    check("다른 사람을 초대하는 일정도 묻는다", st1 == "pending" and card(aid)["title"] == "초대를 보내도 될까요?")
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
    open(ARGS, "w").close()
    r = call("/capture", {"text": "캘린더 보여 줘", "from": "hub"})[1]
    rid = r["talk"]["reply_id"]
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if x["id"] == rid and x.get("done")), None))
    check("꺼 둔 연결은 열지 않고, 꺼 두었다고 알리게 한다", t and "꺼 두셨어요" in open(ARGS + ".said", encoding="utf-8").read()
          and not any(linked(a) for a in argv_lines()))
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
    print("\n모두 통과 (%d개)" % check.n)
finally:
    srv.terminate()
