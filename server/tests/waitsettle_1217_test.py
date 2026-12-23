#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""notif-1217 기다림 알림 거두기: 기다린다는 알림은 기다림이 끝났다는 신호가 오면 저절로 거둔다
(읽음, status settled, 칸 log. 지우지 않음). 밖 AI 의 영어 기다림 글은 읽을 때 쉬운 말로.
python3 tests/waitsettle_1217_test.py"""
import json, os, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
tmp = os.path.realpath(tempfile.mkdtemp(prefix="waitsettle1217-"))
DATA = tmp + "/data"
os.makedirs(DATA)
with open(DATA + "/config.json", "w") as f:
    json.dump({"lang": "ko", "notify": {"ring": []}}, f)
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=DATA + "/config.json", PLOP_LINK="0", PLOP_LANG="ko")
os.environ.update(CLAUDE_CODE_ENTRYPOINT="cli")   # 터미널 세션처럼(데스크톱 앱 세션은 기다림 알림을 안 보냄)
for k in ("PLOP_INSIDE", "PLOP_TERM"):
    os.environ.pop(k, None)
ROOT = os.path.dirname(HERE)
sys.path.insert(0, ROOT)
sys.path.insert(0, os.path.join(ROOT, "tools"))
sys.dont_write_bytecode = True
import notifkey as nk  # noqa: E402
from store import Store  # noqa: E402
import ai_hook  # noqa: E402

# 1. 글: 영어 원문 → 제목 + 쉬운 밑줄 (저장된 글은 그대로)
W = "Claude Code 가 답을 기다려요 · plop"
assert nk.wait_text(W + ": Claude needs your permission to use Bash") == W + "\n명령을 실행해도 되는지 묻고 있어요"
assert nk.wait_text(W + ": Bash 쓰기를 허락해 주세요") == W + "\n명령을 실행해도 되는지 묻고 있어요", "8e88a70 때 저장된 꼴"
assert nk.wait_text(W + ": Claude needs your permission to use Edit") == W + "\n파일을 고쳐도 되는지 묻고 있어요"
assert nk.wait_text(W + ": Claude is waiting for your input") == W + "\n입력을 기다리고 있어요"
assert nk.wait_text(W + ": Something new happened") == W + "\n답을 기다리고 있어요\n\n원문: Something new happened", "모르는 영어는 원문을 자세히에"
assert nk.wait_text(W + ": 확인해 주세요 (plop 터미널)") == W + " (plop 터미널)\n확인해 주세요"
assert nk.wait_text(W) == W and nk.wait_text("Claude Code 가 끝났어요 · plop") == "Claude Code 가 끝났어요 · plop"

# 2. 칸: 거둔 것은 log
A = lambda **kw: dict({"from": "agent", "agent": "claude-code", "kind": "alert", "text": "t", "day": "2026-12-17", "at": "14:00"}, **kw)
assert nk.msg_place(A(), "group") == "news" and nk.msg_place(A(status="settled"), "group") == "log"

# 3. 저장소: 같은 nid 새 기다림 알림 · settle · 끝 시각 지남
s = Store(os.path.join(DATA, "plop.db"))
sent = []
s.notify = lambda kind, title, text, extra=None: sent.append((kind, text, extra or {}))
TTL = 12 * 3600
a1 = s.msg_send("claude-code", W + ": Claude needs your permission to use Bash", kind="alert", ttl=TTL, nid="wait-claude-s1")
row = lambda i: s.q("SELECT * FROM msgs WHERE id=?", (i,))[0]
pub = lambda i: s.msg_public(row(i))
assert pub(a1)["text"] == W + "\n명령을 실행해도 되는지 묻고 있어요" and row(a1)["text"].endswith("use Bash"), "읽을 때만 바꿈"
assert sent[-1][1] == W + "\n명령을 실행해도 되는지 묻고 있어요", "폰 알림 글도 같은 말"
assert pub(a1)["unread"] and pub(a1)["nid"] == "wait-claude-s1"
a2 = s.msg_send("claude-code", W + ": Claude is waiting for your input", kind="alert", ttl=TTL, nid="wait-claude-s1")
assert row(a1)["status"] == "settled" and row(a1)["read"] == 1, "같은 세션 새 기다림 → 앞의 것 거둠"
assert row(a2)["status"] == "" and not any(k == "clear" for k, _, _ in sent), "갈아 끼울 땐 폰 알림을 지우지 않음(새 푸시가 바꿈)"
other = s.msg_send("claude-code", "Claude Code 가 답을 기다려요 · Work: Claude needs your permission to use Bash", kind="alert", ttl=TTL, nid="wait-claude-s2")
assert s.msg_settle("claude-code", "wait-claude-s1") == 1 and row(a2)["status"] == "settled" and row(other)["status"] == "", "그 세션 것만"
assert sent[-1][0] == "clear" and sent[-1][2]["nids"] == ["wait-claude-s1"], "폰 알림도 지움"
assert s.msg_settle("claude-code", "wait-claude-s1") == 0, "두 번 거둬도 그대로"
assert nk.msg_place(pub(a2), "group") == "log" and "unread" not in pub(a2)
plain = s.msg_send("servers", "서버가 멈췄어요", kind="alert", nid="srv-1")
s.msg_send("servers", "서버가 멈췄어요", kind="alert", nid="srv-1")
assert row(plain)["status"] == "" and row(plain)["read"] == 0, "끝 시각 없는 경고는 기다림 알림이 아님: 그대로"
s.x("UPDATE msgs SET expires=? WHERE id=?", (time.time() - 1, other))
s.expire_msgs()
assert row(other)["status"] == "settled" and row(other)["read"] == 1, "12시간 지나면 저절로"
assert row(plain)["status"] == "", "일반 경고에는 적용하지 않음"
assert s.q("SELECT COUNT(*) c FROM msgs")[0]["c"] == 5, "지우지 않음"

# 4. 확인했어요: 알림 화면은 같은 열쇠 경고를 한 줄로 묶으니 확인도 묶음 전체에
b = [s.msg_send("claude-code", "Claude Code 가 답을 기다려요 · repo: Claude needs your permission to use Bash", kind="alert") for _ in range(3)]
c = s.msg_send("claude-code", "Claude Code 가 답을 기다려요 · etc: Claude needs your permission to use Bash", kind="alert")
folded = [m for m in nk.fold(s.msg_list(n=50), "group") if m["id"] == b[-1]][0]
assert folded["n"] == 3 and folded["unread"]
s.msg_read(mid=b[-1])
assert all(row(i)["read"] == 1 for i in b) and row(c)["read"] == 0, "같은 묶음만 읽음"
folded = [m for m in nk.fold(s.msg_list(n=50), "group") if m["id"] == b[-1]][0]
assert not folded.get("unread"), "확인했어요 뒤 점이 다시 안 생김"

# 5. 훅: 표시 파일이 있을 때만, 기다리던 도구가 돌면 거둔다
calls = []
ai_hook.call = lambda path, body=None, timeout=10: calls.append((path, body)) or {"settled": 1}
assert ai_hook.WAITDIR == os.path.join(DATA, "waiting")
M = {"session_id": "abc12345-0000", "cwd": "/x/plop"}
ai_hook.event("claude", "notify", dict(M, message="Claude needs your permission to use Bash"))
nid = "wait-claude-abc12345-0000"
assert calls[-1][1]["nid"] == nid and calls[-1][1]["ttl"] == TTL and calls[-1][1]["text"].endswith("use Bash"), calls[-1]
assert open(os.path.join(ai_hook.WAITDIR, nid)).read() == "Bash"
n0 = len(calls)
ai_hook.settle("claude", dict(M, hook_event_name="PostToolUse", tool_name="Read"))
assert len(calls) == n0 and os.path.exists(os.path.join(ai_hook.WAITDIR, nid)), "다른 도구(함께 돈 것)는 신호가 아님"
ai_hook.settle("claude", dict(M, session_id="zzz99999-1", hook_event_name="UserPromptSubmit"))
assert len(calls) == n0, "다른 세션은 그대로"
ai_hook.settle("claude", dict(M, hook_event_name="PostToolUse", tool_name="Bash"))
assert calls[-1] == ("/agent/settle", {"agent": "claude-code", "nid": nid}) and not os.path.exists(ai_hook.WAITDIR), "거두고 빈 폴더도 치움"
ai_hook.event("claude", "notify", dict(M, message="Claude is waiting for your input"))
ai_hook.event("claude", "stop", dict(M))
assert calls[-2] == ("/agent/settle", {"agent": "claude-code", "nid": nid}) and calls[-1][1]["kind"] == "report", "끝남도 신호"
os.makedirs(ai_hook.WAITDIR, exist_ok=True)
old = os.path.join(ai_hook.WAITDIR, "wait-claude-gone0000")
open(old, "w").close()
os.utime(old, (time.time() - TTL - 60,) * 2)
ai_hook.settle("claude", dict(M, hook_event_name="SessionEnd"))
assert not os.path.exists(ai_hook.WAITDIR), "12시간 지난 표시는 치움"

# 6. 설치: 가벼운 꼴의 훅(폴더 없으면 파이썬 안 띄움)도 우리 것으로 알아봄
cmd = ai_hook._event_cmd("/usr/bin/python3", "settle", "claude")
assert cmd.startswith('test -d "') and cmd.endswith(" || true") and "--event settle" in cmd
assert ai_hook._owned({"type": "command", "command": cmd})
assert ai_hook._owned({"type": "command", "command": ai_hook._event_cmd("/usr/bin/python3", "stop", "claude")})
assert not ai_hook._owned({"type": "command", "command": "test -d /tmp && echo mine || true"})
assert set(ai_hook.SETTLE_ON) <= set(ai_hook.EVENTS["claude"])
print("waitsettle_1217_test ok")
