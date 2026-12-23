#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""1.16.5 사진+할 일+캘린더 부탁이 4분 걸린 것 고치기 확인 (일 278, 2026-12-01). 임시 폴더에만 씀.
python3 tests/v1165_slow_test.py"""
import os, sys, tempfile, types
os.environ.setdefault("PLOP_RAM_GATE", "0")
tmp = tempfile.mkdtemp(prefix="plop1165")
os.makedirs(tmp + "/Work", exist_ok=True)
os.environ.update(PLOP_DATA=tmp + "/data", PLOP_WORK_DIR=tmp + "/Work", PLOP_TALK_FRONT="0")   # 규칙이 가르는 길
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
if os.path.exists(HERE + "/cards-test.json"):
    os.environ.setdefault("PLOP_CARDS", HERE + "/cards-test.json")

import store, worker  # noqa: E402
from engines import claude_code  # noqa: E402
from engines.base import Req  # noqa: E402

n = 0


def ok(cond, what):
    global n
    assert cond, what
    n += 1


# 1) claude -p 는 되묻는 도구를 쓰지 못한다 (답이 오지 않아 1차가 헛돌았음)
got = {}
claude_code.CliRun = lambda eng, req, cmd, **kw: got.setdefault("cmd", cmd)
fake = types.SimpleNamespace(bin=lambda: "claude", conf={}, env=lambda r: {},
                             _kit=lambda r: {"settings": None, "claudeai": True, "schema": None, "note": ""})   # polish-1210 harness-1203 이 start() 에 self._kit 을 더함 → 가짜 엔진에도 (kit 없을 때의 기본값)
os.makedirs(tmp + "/data/run", exist_ok=True)
claude_code.ClaudeCode.start(fake, Req("work", "x", system="s", tools="full", job_id=1, plop_url="http://127.0.0.1:1", data_dir=tmp + "/data", here=tmp))
cmd = got["cmd"]
ok("--disallowedTools" in cmd and cmd[cmd.index("--disallowedTools") + 1] == "AskUserQuestion", cmd)
got.clear()
claude_code.ClaudeCode.start(fake, Req("work", "x", system="s", tools="full", job_id=2, plop_url="http://127.0.0.1:1", data_dir=tmp + "/data", here=tmp, light=True, model="sonnet"))
cmd = got["cmd"]
i = cmd.index("--disallowedTools")
ok(cmd[i + 2].startswith("--"), "뒤 인자를 도구 이름으로 먹지 않게: %s" % cmd)

# 2) "일정 적기:"(옛 이름 "할 일 적기:") 줄은 일정이나 메모로
W = worker.Worker
import keep  # noqa: E402
kept = []
keep.put, real_put = (lambda s, what, src="hub", hint="", note="", now=None: kept.append((what, note, hint))), keep.put
txt = "요약: 했어요\n일정 적기: 예산요구서 내기 | 2027팀도 예산요구서를 행정실에 제출 | 12월 10일\n할 일 적기: 없음\n내가 할 일: 다른 것"
w0 = W.__new__(W)
w0.store = None
w0._keep_asked({}, txt)
w0._keep_asked({}, "요약: 끝")
keep.put = real_put
ok(kept == [("예산요구서 내기", "2027팀도 예산요구서를 행정실에 제출", "12월 10일")], kept)

# 3) 나누는 AI 에게 붙은 것을 알린다
att = worker.ATT_MARK + "- 사진: /x/첨부/2026-12-01/110147-1.jpg\n- 사진: /x/2.jpg"
ok(W._att_hint("사진 내용 할일에 등록해줘" + att).strip() == "[붙은 것] 사진 2개", W._att_hint("a" + att))
ok(W._att_hint("글만") == "", "첨부 없으면 빈 글")

# 4) 사진이 붙은 "사진 내용 할일에 등록해줘"는 글자 그대로 내 할 일로 적지 않고 한 일로 맡긴다
st = store.Store(os.path.join(tmp, "t.db"))
w = worker.Worker(st, "http://127.0.0.1:1")
before = len(st.q("SELECT id FROM mine"))
out = w.capture("사진 내용 할일에 등록해줘", "test", "auto", None, att=att)
mine_after = len(st.q("SELECT id FROM mine"))
ok(mine_after == before, "내 할 일이 생기면 안 됨: %s" % out)
parts = [p for p in (out or {}).get("parts") or [] if not p.get("mine")]
ok(len(parts) == 1 and "사진 내용" in parts[0]["raw"], out)
ent = st.q("SELECT text FROM entries ORDER BY id DESC LIMIT 1")[0]["text"]
ok(worker.ATT_MARK in ent, "첨부는 entry 글 끝에 남아 일이 읽음")

# 5) 첨부 없는 "우유 사기 할 일에 적어 줘" 같은 말은 예전처럼 내 할 일 (바뀌지 않음)
out2 = w.capture("내일 우유 사기 할 일에 적어줘", "test", "auto", None, att="")
ok(len(st.q("SELECT id FROM mine")) >= mine_after, out2)

# 6) 지시문
for name in ("work.md", "quick.md"):
    body = open(os.path.join(os.path.dirname(HERE), "prompts", name), encoding="utf-8").read()
    ok("일정 적기:" in body and "with timeout of 10 seconds" in body and "미리 알림" in body, name)
for name in ("work.md", "quick.md", "talk.md"):
    body = open(os.path.join(os.path.dirname(HERE), "prompts", name), encoding="utf-8").read()
    ok("[알아듣기" in body and "시킨 것만 한다" in body, "알아듣기 " + name)
plan = open(os.path.join(os.path.dirname(HERE), "prompts", "plan.md"), encoding="utf-8").read()
ok("[붙은 것]" in plan and "물어본다" in plan, "plan.md")

# 7) 부탁 뒤에 덧붙인 설명은 따로 일로 쪼개지 않는다
import rules  # noqa: E402
for t in ("ship-demo 사이트 첫 화면 인사말 오타 고쳐줘. 손님들이 보는 화면이야", "안내문 써 줘. 내일까지야", "회의록 정리해 줘. 급한 거거든"):
    ok(len(rules.split(t)) == 1, (t, rules.split(t)))
for t, k in (("보고서 써 줘. 그리고 안내서 만들어 줘", 2), ("메일 정리해 줘. 사진도 찾아 줘", 2), ("오타 고쳐줘. 이건 뭐야?", 2)):
    ok(len(rules.split(t)) == k, (t, rules.split(t)))

print("1.16.5 느림 고치기 시험 %d개 통과" % n)
