#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""aiops-1211 시험. python3 tests/aiops_1211_test.py"""
import json, os, sqlite3, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
import _kit  # noqa: E402

T = os.path.realpath(tempfile.mkdtemp(prefix="aiops-"))
DATA, PORT = T + "/data", _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
GHD = T + "/ghdata"
for d in (DATA, T + "/Work", T + "/home", GHD, T + "/sites"):
    os.makedirs(d)
json.dump({}, open(DATA + "/config.json", "w"))
for name, body in (("claude", '#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE)),
                   ("codex", '#!/bin/sh\n[ "$1 $2" = "debug models" ] || exit 1\ncat "$HOME/models.json"\n'),
                   ("gh", '#!/bin/sh\nexec "%s" "%s/fake_gh.py" "$@"\n' % (sys.executable, HERE))):
    with open(T + "/" + name, "w") as f:
        f.write(body)
    os.chmod(T + "/" + name, 0o755)
G = dict(GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t", HOME=T + "/home")
env = dict(os.environ, HOME=T + "/home", HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json", HUB_WORK_DIR=T + "/Work",
           HUB_PORT=str(PORT), HUB_CLAUDE=T + "/claude", HUB_CODEX=T + "/codex", HUB_AGY=T + "/none", HUB_GH=T + "/gh",
           FAKE_GH_DIR=GHD, HUB_SITE_ROOT=T + "/sites", HUB_GITPR_WATCH="0", HUB_DIFFX_WATCH="0", HUB_MODELS_REFRESH="0", PLOP_CLAUDE_PROJECTS=T + "/cprojects", PLOP_CODEX_SESSIONS=T + "/csessions",
           HUB_PROBE="0", HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0", HUB_AWAKE="0", HUB_RAM_GATE="0",
           PLOP_LINK_OFF="1", PYTHONDONTWRITEBYTECODE="1", **{k: v for k, v in G.items() if k != "HOME"})
for k in ("HUB_PARALLEL", "PLOP_INSIDE"):
    env.pop(k, None)
os.environ.update(FAKE_GH_DIR=GHD, HUB_DATA=DATA, HUB_SITE_ROOT=T + "/sites")
bad = []


def check(name, ok, info=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  " + str(info)[:900]), flush=True)
    if not ok:
        bad.append(name)




def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=120) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=40):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.3)
    return None


def db(sql, args=()):
    c = sqlite3.connect(DATA + "/hub.db")
    c.row_factory = sqlite3.Row
    try:
        return [dict(r) for r in c.execute(sql, args)]
    finally:
        c.close()


def jl(path, rows):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w") as f:
        for r in rows:
            f.write(json.dumps(r, ensure_ascii=False) + "\n")


# 밖 세션: 같은 폴더(T/Work) Claude 하나, 다른 폴더 하나, Codex 하나
import re  # noqa: E402
WD = os.path.realpath(T + "/Work")
jl(T + "/cprojects/%s/s-same.jsonl" % re.sub(r"[^A-Za-z0-9]", "-", WD),
   [{"type": "user", "cwd": WD, "message": {"role": "user", "content": "같은 폴더 대화예요"}},
    {"type": "assistant", "message": {"content": [{"type": "text", "text": "네 답했어요"}]}}])
jl(T + "/cprojects/-Users-x-other/s-other.jsonl",
   [{"type": "user", "cwd": "/Users/x/other", "message": {"role": "user", "content": [{"type": "text", "text": "다른 폴더 대화"}]}},
    {"type": "assistant", "message": {"content": [{"type": "text", "text": "다른 답"}]}}])
jl(T + "/csessions/2026/12/11/rollout-a.jsonl",
   [{"type": "session_meta", "payload": {"id": "cx-1", "cwd": "/Users/x/cx"}},
    {"type": "response_item", "payload": {"role": "user", "content": [{"type": "input_text", "text": "코덱스 대화"}]}}])
with open(T + "/claude2", "w") as f:
    f.write('#!/bin/sh\n[ "$1" = "--version" ] && { echo "2.9.0 (Claude Code)"; exit 0; }\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(T + "/claude2", 0o755)
os.environ.update(PLOP_CLAUDE_PROJECTS=T + "/cprojects", PLOP_CODEX_SESSIONS=T + "/csessions")

# ---- 0) 서버 없이
import aiops  # noqa: E402
check("맥락 한도", aiops.limit_of("claude-opus-5-5") == 200000 and aiops.limit_of("claude-opus-5-5[1m]") == 1000000)
import detect  # noqa: E402
old_detect_run, old_cx, old_cx_label = detect._run, dict(detect._cx), dict(detect._cx_label)
detect._cx.clear()
detect._cx_label.clear()
model_calls = []
detect._run = lambda cmd, timeout: (model_calls.append(cmd) or 0,
                                    '{"models":[{"slug":"gpt-current","display_name":"GPT Current","visibility":"list","priority":1}]}')
first = detect.codex_models("fake-codex")
second = detect.codex_models("fake-codex")
detect._cx["fake-codex"] = (time.time() - detect.CODEX_MODELS_TTL - 1, first)
third = detect.codex_models("fake-codex")
check("Codex 목록은 선택 시 읽고 30분 동안 재사용",
      first == second == third == ["gpt-current"] and len(model_calls) == 2, model_calls)
detect.clear_codex_models()
check("Codex 목록과 표시 이름을 함께 비움", not detect._cx and not detect._cx_label)
# 엔진 화면에서 30분 뒤에 읽은 차례가 6시간짜리 저장 목록에도 바로 보이는지 확인한다.
from types import SimpleNamespace
from unittest.mock import patch

cached = {aiops.MKEY: {"at": 1, "engines": {
    "cx": [{"id": v, "label": v} for v in ("a", "b", "gone")],
    "local": [{"id": "local-only", "label": "local-only"}]}},
    aiops.CKEY: {"cx": ["mine", "a"]}}
fake_engine = SimpleNamespace(models=lambda: detect.codex_models("fake-codex"))
fake_mod = SimpleNamespace(confs=lambda: {"cx": {"type": "codex"}, "local": {"type": "local"}},
                           get=lambda name: fake_engine if name == "cx" else None)
catalog = json.dumps({"models": [{"slug": v, "priority": i, "visibility": "list"}
                                  for i, v in enumerate(["b", "a", "new"], 1)]})
with patch.object(aiops, "engines_mod", return_value=fake_mod), patch.object(detect, "_run", return_value=(0, catalog)) as probe:
    detect._cx["fake-codex"] = (time.time() - detect.CODEX_MODELS_TTL - 1, ["a", "b", "gone"])
    picked = fake_engine.models()
    result = aiops.listing(cached)
    check("엔진 화면의 새 차례와 모델 목록이 일치", [m["id"] for m in result["models"]["cx"] if not (m.get("old") or m.get("custom"))] == picked)
    check("사라진 모델·직접 등록한 모델·로컬 목록 보존", result["models"]["cx"][-2:] == [
        {"id": "gone", "label": "gone", "old": True}, {"id": "mine", "label": "mine", "custom": True}]
        and result["models"]["local"] == cached[aiops.MKEY]["engines"]["local"])
    check("반복 조회가 CLI를 다시 실행하거나 저장본을 바꾸지 않음", aiops.listing(cached) == result
          and probe.call_count == 1 and cached[aiops.MKEY]["engines"]["cx"][0]["id"] == "a")
    detect.clear_codex_models()
    check("모델 목록을 먼저 열어도 차례가 같고 CLI는 한 번만 실행", [m["id"] for m in aiops.listing(cached)["models"]["cx"][:3]]
          == fake_engine.models() == ["b", "a", "new"] and probe.call_count == 2)
    detect.clear_codex_models()
    probe.return_value = (1, "")
    check("일시적인 CLI 오류는 저장한 목록 유지", aiops.listing(cached)["models"]["cx"][:3] == cached[aiops.MKEY]["engines"]["cx"])
    detect.clear_codex_models()

detect._run, detect._cx, detect._cx_label = old_detect_run, old_cx, old_cx_label
check("없는 실행 파일", "실행할 수 있는 파일이 아니에요" in (aiops.check_run("/nope/claude", []) or ""))
check("--version 답 없으면 안 됨", "답하지 않아요" in (aiops.check_run(T + "/claude", []) or ""), aiops.check_run(T + "/claude", []))
check("--version 답하면 됨", aiops.check_run(T + "/claude2", ["--verbose"]) is None)
check("키 같은 인자 거절", "키 같은 값" in (aiops.check_run(None, ["--token=abc"]) or ""))
check("인자 목록 꼴", "목록" in (aiops.check_run(None, "x") or ""))


class Eng:
    conf = {"args_extra": ["--verbose"]}


check("인자 덧붙이기(실행 파일 바로 뒤)", aiops._cli_init(lambda self, e, r, cmd, *a, **k: cmd, None, Eng(), None, ["bin", "-p"]) == ["bin", "--verbose", "-p"])
import keybox  # noqa: E402
keybox.get = lambda n: "secret-v" if n == "k1" else None


class Cl:
    conf = {"type": "claude_code", "via": {"key": "k1", "base_url": "https://api.example.com"}}


e = aiops._env(lambda self, req: {"ANTHROPIC_AUTH_TOKEN": "x"}, Cl(), None)
check("다른 키로 돌리기 환경", e.get("ANTHROPIC_API_KEY") == "secret-v" and e.get("ANTHROPIC_BASE_URL") == "https://api.example.com" and "ANTHROPIC_AUTH_TOKEN" not in e, e)
Cl.conf = {"type": "claude_code"}
check("via 없으면 그대로", aiops._env(lambda self, req: {"A": 1}, Cl(), None) == {"A": 1})
out = T + "/data/run/live/77/out.jsonl"
jl(out, [{"type": "system", "subtype": "init", "model": "claude-opus-5-5"},
         {"type": "assistant", "timestamp": "2026-12-11T01:00:00Z", "message": {"model": "claude-opus-5-5", "usage": {"input_tokens": 1000, "cache_read_input_tokens": 160000, "cache_creation_input_tokens": 9000},
                                                                     "content": [{"type": "tool_use", "id": "tu1", "name": "Task", "input": {"subagent_type": "Explore", "description": "파일 찾기"}}]}},
         {"type": "assistant", "parent_tool_use_id": "tu1", "message": {"content": [{"type": "text", "text": "찾는 중"}], "usage": {"input_tokens": 5}}},
         {"type": "user", "timestamp": "2026-12-11T01:00:30Z", "message": {"content": [{"type": "tool_result", "tool_use_id": "tu1", "content": [{"type": "text", "text": "세 개 찾음"}]}]}}])
v = aiops.scan(77)
check("하위 에이전트 묶음", len(v["sub"]) == 1 and v["sub"][0]["name"] == "Explore" and v["sub"][0]["steps"] == 1 and v["sub"][0]["result"] == "세 개 찾음"
      and v["sub"][0]["finished"] - v["sub"][0]["started"] == 30, v["sub"])
check("맥락 사용률", v["ctx"] == {"used": 170000, "limit": 200000, "pct": 85}, v["ctx"])
ss = aiops.sessions()
check("밖 세션 셋", sorted((s["engine"], s["id"]) for s in ss) == [("claude", "s-other"), ("claude", "s-same"), ("codex", "cx-1")], ss)
check("세션 제목·폴더", any(s["title"] == "다른 폴더 대화" and s["folder"] == "/Users/x/other" for s in ss))

# 맥락 80% 넘은 일: 넘김 파일·다음은 새 세션
import types  # noqa: E402
notes = []


class FS:
    def job(self, j):
        return {"id": j, "session_id": "sess-9", "engine": "claude", "model": "opus", "raw": "큰 일", "plan": []}

    def note(self, j, t, quiet=False):
        notes.append(t)


aiops.SRV = types.SimpleNamespace(STORE=FS())
sys.modules["worker"] = types.SimpleNamespace(DATA=DATA, WORK_DIR=WD)
aiops._finish(None, 77, "", "", "")
import handoff  # noqa: E402
check("80% 넘으면 넘김 파일", handoff.pending(DATA, 77) and handoff.dead_session(DATA, 77, "sess-9"), handoff.meta(DATA, 77))
check("줄에 한 줄", notes and "새 세션으로 이어" in notes[0], notes)
del sys.modules["worker"]

def codex_catalog(slug):
    with open(T + "/home/models.json", "w") as f:
        json.dump({"models": [{"slug": slug, "visibility": "list", "display_name": slug.upper()}]}, f)


codex_catalog("first")
srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=open(T + "/srv.err", "w"))
srv.stdout.readline()
try:
    # ---- 1) 모델 목록
    c, d = call("/models/refresh", {})
    check("모델 새로 고침", c == 200 and [m["id"] for m in d["models"].get("claude", [])][:2] == ["fable", "opus"] and d["at"], d)
    check("Codex 첫 목록", d["models"]["codex"][0]["id"] == "first")
    cur = json.loads(db("SELECT v FROM kv WHERE k='models_cache'")[0]["v"])
    cur["engines"]["claude"].append({"id": "claude-old-1", "label": "claude-old-1"})
    sqlite3.connect(DATA + "/hub.db").execute("UPDATE kv SET v=? WHERE k='models_cache'", (json.dumps(cur),)).connection.commit()
    codex_catalog("second")
    c, d = call("/models/refresh", {})
    check("모델 새로 고침은 캐시 만료 전에도 Codex 갱신", d["models"]["codex"][0]["id"] == "second")
    check("사라진 모델은 old", {"id": "claude-old-1", "label": "claude-old-1", "old": True} in d["models"]["claude"], d["models"]["claude"])
    codex_catalog("third")
    c, scan = call("/engines/scan", {})
    models = call("/models")[1]["models"]
    cx = next(e for e in call("/engines?models=1")[1]["engines"] if e["name"] == "codex")
    check("다시 찾기는 두 목록과 표시 이름을 갱신", c == 200 and "tools" in scan
          and [m["id"] for m in models["codex"] if not m.get("old")] == cx["models"] == ["third"]
          and cx["choices"][0]["name"] == "THIRD" and models["claude"] == d["models"]["claude"])
    check("모르는 AI 404", call("/models/custom", {"engine": "nope", "id": "x"})[0] == 404)
    check("이상한 모델 이름 400", call("/models/custom", {"engine": "claude", "id": "a b"})[0] == 400)
    c, d = call("/models/custom", {"engine": "claude", "id": "my-model-1"})
    check("맞춤 모델 검사 뒤 저장", c == 200 and any(m["id"] == "my-model-1" and m.get("custom") for m in d["models"]["claude"]), d)
    check("GET /models 에 맞춤", any(m["id"] == "my-model-1" for m in call("/models")[1]["models"]["claude"]))
    c, d = call("/models/custom", {"engine": "claude", "id": "my-model-1", "on": False})
    check("맞춤 모델 끄기", c == 200 and not any(m["id"] == "my-model-1" for m in d["models"]["claude"]))

    # ---- 2) 진단·실행 덮어쓰기·다른 키
    c, d = call("/engines/claude/diag")
    check("AI 진단 줄", c == 200 and any(l.startswith("경로:") for l in d["lines"]) and any(l.startswith("마지막 오류") for l in d["lines"]) and d["text"], d)
    check("진단 없는 AI 404", call("/engines/nope/diag")[0] == 404)
    c, d = call("/engines/claude/run", {"cmd": T + "/claude2", "args_extra": ["--verbose"]})
    check("실행 덮어쓰기 저장", c == 200 and d["cmd"] == T + "/claude2" and d["args_extra"] == ["--verbose"], d)
    cj = json.load(open(DATA + "/config.json"))
    check("설정에 bin·args_extra", cj["engines"]["claude"] == {"bin": T + "/claude2", "args_extra": ["--verbose"]}, cj)
    check("검사 실패 400", call("/engines/claude/run", {"cmd": T + "/claude"})[0] == 400)
    c, d = call("/engines/claude/run", {"cmd": None, "args_extra": []})
    check("되돌리기", c == 200 and d["cmd"] is None and "claude" not in (json.load(open(DATA + "/config.json")).get("engines") or {}), d)
    check("없는 키 via 400", call("/engines/claude/via", {"key": "없는키"})[0] == 400)

    # ---- 3) 일 하나: trace 의 sub·ctx, 사용량 분석
    c, d = call("/capture", {"text": "보고서 정리", "mode": "task"})
    j1 = d["parts"][0]["id"]
    wait_for(lambda: call("/jobs/%d" % j1)[1]["job"]["status"] == "done", 90)
    jl(DATA + "/run/live/%d/out.jsonl" % j1, [{"type": "assistant", "timestamp": "2026-12-11T01:00:00Z", "message": {"usage": {"input_tokens": 50000},
                                                "content": [{"type": "tool_use", "id": "t9", "name": "Agent", "input": {"description": "검토"}}]}}])
    c, d = call("/jobs/%d/trace" % j1)
    check("trace sub·ctx", c == 200 and d["sub"][0]["did"] == "검토" and d["ctx"]["pct"] == 25, {k: d.get(k) for k in ("sub", "ctx")})
    c, d = call("/usage/report?days=7")
    check("사용량 분석", c == 200 and d["total"]["runs"] >= 1 and d["by_model"] and d["by_day"] and d["by_project"], d)
    check("days 틀리면 400", call("/usage/report?days=5")[0] == 400)

    # ---- 4) 밖 세션 가져오기
    c, d = call("/import/sessions")
    check("GET /import/sessions", c == 200 and len(d["sessions"]) == 3 and "path" not in d["sessions"][0], d)
    c, d = call("/import/session", {"engine": "claude", "id": "s-same"})
    j = call("/jobs/%d" % d.get("job", 0))[1].get("job") or {}
    check("같은 폴더는 이어 가기", c == 200 and d["resume"] is True and d["thread"] and j.get("status") == "done", (d, j.get("status")))
    check("세션 번호 붙음", db("SELECT session_id FROM jobs WHERE id=?", (d["job"],))[0]["session_id"] == "s-same")
    c, d = call("/import/session", {"engine": "claude", "id": "s-other"})
    check("다른 폴더는 넘김 파일", c == 200 and d["resume"] is False and os.path.exists(DATA + "/handoff") and db("SELECT session_id FROM jobs WHERE id=?", (d["job"],))[0]["session_id"] is None, d)
    c, d = call("/import/session", {"engine": "codex", "id": "cx-1"})
    check("Codex 는 이어 가기", c == 200 and d["resume"] is True, d)
    check("모르는 세션 404", call("/import/session", {"engine": "claude", "id": "zzz"})[0] == 404)
finally:
    srv.terminate()
    srv.wait(10)
print("\n%s  (실패 %d)" % ("모두 통과" if not bad else "실패: " + ", ".join(bad), len(bad)))
sys.exit(1 if bad else 0)
