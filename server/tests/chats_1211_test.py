#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""chats-1211: 터미널 AI 대화 찾기·이어 맡기기(가짜 기록). python3 tests/chats_1211_test.py"""
import json, os, sys, tempfile, time
import _tools
check = _tools.Check(stop=False)

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
T = os.path.realpath(tempfile.mkdtemp(prefix="sess-"))
os.environ.update(PLOP_DATA=T + "/data", PLOP_CONFIG=T + "/data/config.json", PLOP_WORK_DIR=T + "/Work", PLOP_PROBE="0",
                  PLOP_SESS_CLAUDE=T + "/claude", PLOP_SESS_CODEX=T + "/codex")
os.makedirs(T + "/data/secrets"); os.makedirs(T + "/Work")
json.dump({"ram_gate": False}, open(T + "/data/config.json", "w"))
import config  # noqa
config.reload()
import store, dispatch, chats as sessions  # noqa


def w(p, rows):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")


w(T + "/claude/-Users-me-app/aaaa1111-2222.jsonl", [
    {"type": "user", "cwd": "/Users/me/app", "sessionId": "aaaa1111-2222", "message": {"content": "<command-name>/clear</command-name>"}},
    {"type": "user", "cwd": "/Users/me/app", "sessionId": "aaaa1111-2222", "message": {"content": "로그인 화면 버그 고쳐 줘 sk-ant-abcdefghijklmnopqrstuvwxyz123456"}},
    {"type": "assistant", "message": {"content": [{"type": "text", "text": "원인을 찾았어요. 토큰 만료예요."}]}},
    {"type": "user", "message": {"content": [{"type": "tool_result", "content": "x"}]}},
    {"type": "user", "message": {"content": "그럼 고쳐 줘"}}])
w(T + "/claude/-Users-me-plop/bbbb3333-4444.jsonl", [
    {"type": "user", "cwd": "/Users/me/Work/projects/plop-일자리/5/app", "sessionId": "bbbb3333-4444", "message": {"content": "plop 일"}}])
w(T + "/claude/-Users-me-x/cccc5555-6666.jsonl", [
    {"type": "user", "cwd": "/Users/me/x", "sessionId": "cccc5555-6666", "message": {"content": "plop 이 돌린 세션"}}])
w(T + "/codex/2026/12/10/rollout-x.jsonl", [
    {"type": "session_meta", "payload": {"id": "dddd7777-8888", "cwd": "/Users/me/site"}},
    {"type": "response_item", "payload": {"type": "message", "role": "user", "content": [{"type": "input_text", "text": "사이트 글꼴 바꿔 줘"}]}},
    {"type": "response_item", "payload": {"type": "message", "role": "assistant", "content": [{"type": "output_text", "text": "바꿨어요"}]}}])
st = store.Store(T + "/data/plop.db")
dispatch.ensure(st)
j = st.add_job(None, "x", "x", None, [], status="done")
st.update_job(j, session_id="cccc5555-6666", quiet=True)
L = sessions.listing(st, fresh=True)
ids = {(x["engine"], x["id"]) for x in L["items"]}
check("351 터미널 Claude·Codex", ids == {("claude", "aaaa1111-2222"), ("codex", "dddd7777-8888")}, ids)
a = [x for x in L["items"] if x["id"] == "aaaa1111-2222"][0]
check("첫 말(명령 줄 건너뜀)", a["first"].startswith("로그인 화면 버그") and "sk-ant-abcdefghij" not in a["first"], a["first"])
check("_path 안 보임", all("_path" not in x for x in L["items"]))
check("찾기", [x["id"] for x in sessions.listing(st, "글꼴")["items"]] == ["dddd7777-8888"])
d = sessions.detail(st, "claude", "aaaa1111-2222")
check("352 마지막 흐름", [t["who"] for t in d["tail"]] == ["me", "ai", "me"] and d["cwd"] == "/Users/me/app", d)
try:
    sessions.detail(st, "claude", "bbbb3333-4444"); check("plop 자리 세션 없음", False)
except KeyError:
    check("plop 자리 세션 없음", True)
try:
    sessions.detail(st, "claude", "../../etc"); check("이상한 id", False)
except KeyError:
    check("이상한 id", True)
caps = []


class FW:
    def capture(self, text, *a, **k):
        caps.append(text)
        return {"parts": [{"id": st.add_job(None, "이어", text, None, [], status="queued")}]}


r = sessions.carry(st, FW(), "claude", "aaaa1111-2222", "테스트도 붙여 줘")
check("226 이어 맡기기", r["ok"] and caps[0].startswith("테스트도 붙여 줘") and "/Users/me/app" in caps[0] and "토큰 만료" in caps[0], caps[0][:300])
check("226 새 줄", dispatch.thread_of(st, "job", r["parts"][0]["id"]) == r["thread"])
check("화면에는 내가 한 말만", dispatch._ask_text(caps[0]) == "테스트도 붙여 줘", dispatch._ask_text(caps[0]))
print("통과 %d, 실패 %d" % (check.n, len(check.bad)))
sys.stdout.flush()
sys.exit(1 if len(check.bad) else 0)
