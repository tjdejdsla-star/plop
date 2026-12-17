#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""trace2-1211: 출력에서 묶음 한 줄·걸린 시간·전체 출력·배경 작업·생각·할 일·압축. python3 tests/trace2_1211_test.py"""
import json, os, sys, tempfile

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
T = os.path.realpath(tempfile.mkdtemp(prefix="trace2-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json")
os.makedirs(T + "/data/run/live/7")
json.dump({"ram_gate": False}, open(T + "/data/config.json", "w"))
import config  # noqa
config.reload()
import store, expert  # noqa
ok = bad = 0


def check(n, c, i=None):
    global ok, bad
    if c:
        ok += 1
    else:
        bad += 1
        print("실패:", n, str(i)[:500])


def A(ts, *content):
    return {"type": "assistant", "timestamp": ts, "message": {"content": list(content)}}


def U(ts, tid, text, err=False):
    return {"type": "user", "timestamp": ts, "message": {"content": [{"type": "tool_result", "tool_use_id": tid, "content": text, "is_error": err}]}}


big = "줄\n" * 2000
lines = [
    A("2026-12-11T01:00:00.000Z", {"type": "thinking", "thinking": "먼저 파일을 본다"}),
    A("2026-12-11T01:00:01.000Z", {"type": "tool_use", "id": "r1", "name": "Read", "input": {"file_path": "/a.py"}}),
    U("2026-12-11T01:00:01.500Z", "r1", "내용"),
    A("2026-12-11T01:00:02.000Z", {"type": "tool_use", "id": "r2", "name": "Grep", "input": {"pattern": "def"}}),
    U("2026-12-11T01:00:02.100Z", "r2", "a.py:1"),
    A("2026-12-11T01:00:03.000Z", {"type": "tool_use", "id": "t1", "name": "TodoWrite", "input": {"todos": [
        {"content": "읽기", "status": "completed"}, {"content": "고치기", "status": "in_progress"}, {"content": "시험", "status": "pending"}]}}),
    A("2026-12-11T01:00:04.000Z", {"type": "tool_use", "id": "b1", "name": "Bash", "input": {"command": "python3 -m pytest"}}),
    {"type": "system", "subtype": "task_started", "task_id": "k1", "description": "시험 돌리기", "is_backgrounded": False, "written_at": "2026-12-11T01:00:04.100Z"},
    U("2026-12-11T01:00:06.500Z", "b1", big, err=True),
    {"type": "system", "subtype": "task_notification", "task_id": "k1", "status": "completed", "written_at": "2026-12-11T01:00:06.500Z"},
    {"type": "system", "subtype": "background_tasks_changed", "tasks": [{"task_id": "k2", "description": "시험 서버 띄우기"}], "written_at": "2026-12-11T01:00:07Z"},
    A("2026-12-11T01:00:08.000Z", {"type": "tool_use", "id": "e1", "name": "Edit", "input": {"file_path": "/a.py"}}),
    U("2026-12-11T01:00:08.200Z", "e1", "ok"),
    {"type": "system", "subtype": "compact_boundary", "compact_metadata": {"trigger": "auto", "pre_tokens": 150000}},
    A("2026-12-11T01:00:09.000Z", {"type": "tool_use", "id": "w1", "name": "WebSearch", "input": {"query": "x"}}),
    "깨진 줄",
]
with open(T + "/data/run/live/7/out.jsonl", "w") as f:
    for l in lines:
        f.write((json.dumps(l, ensure_ascii=False) if isinstance(l, dict) else l) + "\n")
expert.DATA = T + "/data"
expert.STORE = store.Store(T + "/data/hub.db")
lv = expert.live(7)
check("321 묶음 한 줄", lv["tools_say"] == "파일 2개 살펴봄 · 명령 1번 돌림 · 파일 1개 고침 · 웹 1번 찾아봄", lv["tools_say"])
check("325 할 일", lv["todo_say"] == "1/3 마침" and lv["todos"][1]["status"] == "in_progress", lv["todos"])
check("323 배경 작업", lv["bg_running"] == 1 and lv["bg"][0]["desc"] == "시험 서버 띄우기", lv["bg"])
check("337 압축 수", lv["compacted"] == 1)
tr = expert.trace(7)
st = tr["steps"][-1]
bash = [c for c in st["cmds"] if c["cmd"].startswith("python3")][0]
check("322 걸린 시간", bash.get("secs") == 2.5, bash)
check("322 오류·더 있음", bash["error"] and bash.get("more", 0) > 600 and len(bash["out"]) <= 600, bash)
check("내부 칸 안 보임", all(not k.startswith("_") for c in st["cmds"] for k in c))
check("324 생각", st["thinking"][0]["text"] == "먼저 파일을 본다")
check("337 압축 줄", st["compacted"][0]["tokens"] == 150000)
check("TodoWrite 는 명령 목록에 없음", not any("TodoWrite" in c["cmd"] for c in st["cmds"]))
i = [n for n, c in enumerate(st["cmds"]) if c["cmd"].startswith("python3")][0]
full = expert.cmd_output(7, i)
check("322 전체 출력", full["out"].count("줄") == 2000, len(full["out"]))
try:
    expert.cmd_output(7, 99)
    check("없는 명령", False)
except KeyError:
    check("없는 명령", True)
check("없는 일", expert.live(8)["tools_say"] == "")
check("파일 그대로면 캐시", expert._parse(expert.DATA, 7) is expert._parse(expert.DATA, 7))
print("통과 %d, 실패 %d" % (ok, bad))
sys.stdout.flush()
sys.exit(1 if bad else 0)
