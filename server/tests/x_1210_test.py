#!/usr/bin/env python3
"""x-1210 시험: 전문가 모드 자료(expert.py) — 바뀐 파일·diff·과정·결과 단추·state.done[].x·PR 막기.
python3 tests/x_1210_test.py"""
import http.client, json, os, socket, subprocess, sys, tempfile, time
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

PLOP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TMP = tempfile.mkdtemp(prefix="x1210-")
DATA = os.path.join(TMP, "data")
os.makedirs(DATA)
json.dump({"engines": {}, "roles": {}, "expert": {"buttons": True}}, open(os.path.join(DATA, "config.json"), "w"))
os.environ.update(PLOP_DATA=DATA, PLOP_CONFIG=os.path.join(DATA, "config.json"), PLOP_SIGNALS="0", PLOP_LOCKWATCH="0",
                  PLOP_SITE_ROOT=os.path.join(TMP, "sites"))
sys.path.insert(0, PLOP)
sys.dont_write_bytecode = True
bad = 0


def check(name, cond, extra=None):
    global bad
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or extra is None else "  %r" % (extra,)), flush=True)
    bad += 0 if cond else 1


import store as store_mod, worksite, expert
st = store_mod.Store(os.path.join(DATA, "plop.db"))
expert.STORE, expert.DATA = st, DATA

repo = os.path.join(TMP, "repo")
os.makedirs(repo)
g = lambda d, *a: subprocess.run(["git", "-C", d] + list(a), capture_output=True, text=True)
open(os.path.join(repo, "a.txt"), "w").write("하나\n둘\n")
g(repo, "init", "-q", "-b", "main"); g(repo, "config", "user.email", "t@t"); g(repo, "config", "user.name", "t")
g(repo, "add", "-A"); g(repo, "commit", "-qm", "첫")
jid = st.add_job(None, "고쳐 줘", "a.txt 고치기", "code", [])

print("1. 합치기 전")
r = worksite.open_site(repo, jid, "a.txt 고치기", data=DATA)
site = r["dir"]
open(os.path.join(site, "a.txt"), "w").write("하나\n셋\n넷\n")
open(os.path.join(site, "b.txt"), "w").write("api_key=sk-abcdefghijklmnopqrstuvwx\n")
g(site, "add", "-A"); g(site, "commit", "-qm", "고침")
d = expert.diff(jid)
paths = sorted(f["path"] for f in d["files"])
check("바뀐 파일 둘", paths == ["a.txt", "b.txt"], d["files"])
a = [f for f in d["files"] if f["path"] == "a.txt"][0]
check("더한 줄·뺀 줄", a["add"] == 2 and a["del"] == 1, a)
check("diff 원문이 있다", "diff --git" in d["sites"][0]["patch"])
check("비밀은 가림", "sk-abcdefghijklmnopqrstuvwx" not in d["sites"][0]["patch"], d["sites"][0]["patch"][-200:])
x = expert.x_of(jid)
check("state.done[].x 숫자 셋", x == {"files": 2, "add": 3, "del": 1}, x)

print("2. 합친 뒤")
rec = worksite.load(jid, DATA)
s = rec["sites"][0]
res = worksite.merge_one(s, jid, "a.txt 고치기", DATA)
worksite.save(rec, DATA)
check("합쳐짐", res[0] == "merged", res)
d2 = expert.diff(jid)
check("합친 뒤에도 같은 파일", sorted(f["path"] for f in d2["files"]) == ["a.txt", "b.txt"], d2["files"])
check("범위는 합치기 전..후", ".." in d2["sites"][0]["range"] and "..." not in d2["sites"][0]["range"], d2["sites"][0]["range"])

print("3. 과정")
live = os.path.join(DATA, "run", "live", str(jid))
os.makedirs(live)
with open(os.path.join(live, "out.jsonl"), "w") as f:
    f.write(json.dumps({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "python3 -m pytest"}}]}}) + "\n")
    f.write(json.dumps({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "is_error": True, "content": "1 failed"}]}}) + "\n")
    f.write(json.dumps({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t2", "name": "Edit", "input": {"file_path": site + "/a.txt"}}]}}) + "\n")
st.x("INSERT INTO runs(job_id, kind, started, finished, input_tokens, output_tokens, cost, engine, model) VALUES(?,?,?,?,?,?,?,?,?)",
     (jid, "work", time.time() - 60, time.time(), 1000, 200, 0.12, "claude", "opus"))
t = expert.trace(jid)
check("차례 하나", len(t["steps"]) == 1 and t["steps"][0]["engine"] == "claude" and t["steps"][0]["tokens"] == 1200, t["steps"])
cm = t["steps"][0]["cmds"]
check("돌린 명령과 결과", cm and cm[0]["cmd"] == "python3 -m pytest" and cm[0]["out"] == "1 failed" and cm[0]["error"], cm)
check("고친 파일", t["steps"][0]["files"] == [site + "/a.txt"], t["steps"][0]["files"])

print("4. 결과 단추")
items = expert._more([{"id": "talk"}], {"id": jid}, None, {})
x_ = [i for i in items if i["id"].startswith("x_")]
check("GitHub 저장소가 아니면 '바뀐 것 보기'만, 전문가 표시", [i["id"] for i in x_] == ["x_diff"] and x_[0]["level"] == "expert", x_)
import config as _cfg
_old = _cfg.get
_cfg.get = lambda: {"expert": {}}
check("설정에서 켜기 전엔 단추 없음(옛 앱 초보 화면 보호)", expert._more([{"id": "talk"}], {"id": jid}, None, {}) == [{"id": "talk"}])
_cfg.get = _old
check("작업 자리 없는 일은 그대로", expert._more([{"id": "talk"}], {"id": 99999}, None, {}) == [{"id": "talk"}])
out = {"done": [{"id": jid}, {"id": 99999}]}
expert._state(out)
check("state.done 에 x 는 자리 있는 일만", out["done"][0].get("x", {}).get("files") == 2 and "x" not in out["done"][1], out)

print("5. PR")
check("GitHub 아니면 만들지 않음", not expert.pr(jid).get("ok"))
g(repo, "remote", "add", "origin", "https://github.com/someone/somerepo.git")
check("GitHub 저장소로 알아봄", expert._gh_repo(repo) == ("someone", "somerepo"))
items = expert._more([], {"id": jid}, None, {})
prb = [i for i in items if i["id"] == "x_pr"]
check("PR 단추는 늘 한 번 묻는다", prb and prb[0].get("ask") and prb[0].get("body") == {"confirm": True}, prb)

print("6. 서버 주소")
s_ = socket.socket(); s_.bind(("127.0.0.1", 0)); PORT = s_.getsockname()[1]; s_.close()
D2 = os.path.join(TMP, "srv")
os.makedirs(D2)
json.dump({"engines": {}, "roles": {}}, open(os.path.join(D2, "config.json"), "w"))
env = dict(os.environ, PLOP_DATA=D2, PLOP_CONFIG=os.path.join(D2, "config.json"), PLOP_WORK_DIR=os.path.join(TMP, "work"), PLOP_SERVER_PORT=str(PORT))
p = subprocess.Popen([sys.executable, "-B", os.path.join(PLOP, "server.py")], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
try:
    p.stdout.readline()
    c = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    c.request("GET", "/jobs/5/diff")
    r1 = c.getresponse(); b1 = json.loads(r1.read())
    check("GET /jobs/N/diff (자리 없는 일은 빈 목록)", r1.status == 200 and b1 == {"files": [], "sites": []}, b1)
    c.request("GET", "/jobs/5/trace")
    r2 = c.getresponse(); b2 = json.loads(r2.read())
    check("GET /jobs/N/trace", r2.status == 200 and b2.get("steps") == [], b2)
    c.request("POST", "/site/5/pr", body=b"{}", headers={"Content-Type": "application/json"})
    r3 = c.getresponse(); r3.read()
    check("confirm 없는 PR 은 거절", r3.status == 400)
    c = http.client.HTTPConnection("127.0.0.1", PORT, timeout=30)
    c.request("GET", "/health")
    h = json.loads(c.getresponse().read())
    check("features 에 expert", (h.get("features") or {}).get("expert") == 1, h.get("features"))
finally:
    p.terminate()
    p.wait(10)

print("\n모두 통과" if not bad else "\n실패 %d개" % bad)
sys.exit(1 if bad else 0)
