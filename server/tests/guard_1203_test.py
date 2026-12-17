# -*- coding: utf-8 -*-
"""덮어쓰기 지킴이(guard-1203) 시험. 진짜 저장소는 건드리지 않고 집 폴더 아래 임시 저장소에서만 돈다.
python3 tests/guard_1203_test.py"""
import json, os, shutil, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("HUB_SITE", "0")   # site-1210 자리 막기는 site_1210_test 가 본다
sys.path.insert(0, HERE)
import guard  # noqa: E402

OK = [0]
BAD = []


def check(name, cond, extra=""):
    if cond:
        OK[0] += 1
    else:
        BAD.append(name + (" :: " + str(extra) if extra else ""))
        print("실패:", name, extra)


def sh(d, *a, env=None):
    e = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t")
    if env:
        e.update(env)
    return subprocess.run(["git", "-C", d] + list(a), capture_output=True, text=True, env=e, check=True).stdout


class FakeStore:
    def __init__(self):
        self.kv = {}
        self.jobs = {}

    def get(self, k, default=None):
        return self.kv.get(k, default)

    def set(self, k, v):
        self.kv[k] = v

    def job(self, jid):
        return self.jobs.get(int(jid))


base = os.path.expanduser("~/Work/_AI작업실/tmp/guard-1203/t")
os.makedirs(base, exist_ok=True)
root = tempfile.mkdtemp(prefix="g", dir=base)
data = os.path.join(root, "data")
try:
    main = os.path.join(root, "App")
    os.makedirs(main)
    sh(main, "init", "-q", "-b", "main")
    for f in ("a.swift", "b.swift", "c.swift"):
        open(os.path.join(main, f), "w").write("x\n")
    sh(main, "add", ".")
    old_date = "@%d +0900" % int(time.time() - 7200)
    sh(main, "commit", "-qm", "첫", env={"GIT_AUTHOR_DATE": old_date, "GIT_COMMITTER_DATE": old_date})
    t0 = time.time() - 5
    plop_wt = os.path.join(root, "App-500")
    claude_wt = os.path.join(root, "App-c")
    sh(main, "worktree", "add", "-q", plop_wt, "-b", "feat/plop-500")
    sh(main, "worktree", "add", "-q", claude_wt, "-b", "claude/work")
    guard._wt_cache.clear()
    guard._root_cache.clear()

    st = FakeStore()
    st.jobs[500] = {"id": 500, "engine": "gemini"}
    tops = guard.tops_in("편집 %s/a.swift 끝" % plop_wt)
    check("경로에서 작업 폴더 찾기", list(tops) == [plop_wt], tops)
    check("집 폴더는 저장소로 안 봄", guard.root_of(os.path.expanduser("~/Work/_AI작업실/x.md")) is None)

    g = guard.scan(st, 1, t0, fam=[500], jobs=[], tops=tops)
    check("아무도 안 바꿨으면 겹침 없음", not g["busy"], g)
    check("clash 없음", guard.clash_of(g) is None)

    # 이 줄(plop-500)이 a.swift 를 고쳐 커밋
    open(os.path.join(plop_wt, "a.swift"), "w").write("plop\n")
    sh(plop_wt, "commit", "-qam", "plop 고침")
    g = guard.scan(st, 1, t0, fam=[500], jobs=[], tops=tops)
    check("내 가지만 움직이면 겹침 없음", not g["busy"], g)

    # 다른 작업(claude/work)이 a.swift 를 고쳐 커밋
    open(os.path.join(claude_wt, "a.swift"), "w").write("claude\n")
    sh(claude_wt, "commit", "-qam", "다른 작업\n\nCo-Authored-By: Claude <noreply@anthropic.com>")
    guard._proc_cache["at"] = 0
    g = guard.scan(st, 1, t0, fam=[500], jobs=[], tops=tops)
    check("다른 가지가 움직이면 겹침", g["busy"], g)
    check("다른 작업의 AI 는 claude", any(w.get("ai") == "claude" for w in g["who"]), g["who"])
    check("겹치는 파일 a.swift", g["overlap"] == ["a.swift"], g["overlap"])
    c = guard.clash_of(g)
    check("clash 글", c and "다른 작업" in c["text"] and "겹치는 파일 1개" in c["sub"], c)
    check("clash 색 점", c and c["ai"] == ["claude"], c)
    check("방금 바뀌면 지금 손보는 중", c and c["live"], c)

    # 다른 작업의 저장 안 한 바뀜
    open(os.path.join(claude_wt, "b.swift"), "w").write("wip\n")
    g = guard.scan(st, 1, t0, fam=[500], jobs=[], tops=tops)
    check("저장 안 한 바뀜도 봄", any(w["kind"] == "edit" and w["files"] == 1 for w in g["who"]), g["who"])

    # 예전 시점 뒤로는 안 봄
    g2 = guard.scan(st, 1, time.time() + 60, fam=[500], jobs=[], tops=tops)
    check("since 뒤 바뀜만", not g2["busy"], g2)

    # 이 줄이 이미 다른 가지를 합쳐 받았으면 겹침 아님
    sh(plop_wt, "merge", "-q", "-X", "ours", "claude/work", "-m", "합침")
    sh(claude_wt, "checkout", "-q", "--", "b.swift")
    g3 = guard.scan(st, 1, t0, fam=[500], jobs=[], tops=tops)
    check("합쳐 받은 가지는 겹침 아님", not any(w["kind"] == "branch" and w["name"] == "claude/work" for w in g3["who"]), g3["who"])

    # 지난 바뀜이 겹치지 않고 지금 손보는 중도 아니면 카드에는 안 알림
    check("지난 바뀜·겹침 없음은 카드에 안 알림", guard.clash_of({"busy": True, "live": False, "overlap": [], "at": time.time() - 9999, "who": [{"ai": "claude"}]}) is None)
    check("지난 바뀜이라도 겹치면 알림", guard.clash_of({"busy": True, "live": False, "overlap": ["a"], "at": time.time() - 9999, "who": []})["text"].startswith("이 결과가 나온 뒤"))

    # 고친 곳만 내 폴더로 (읽기만 한 곳은 뺀다)
    import types
    fake = types.ModuleType("appupdate")
    lines = [json.dumps({"file_path": os.path.join(claude_wt, "a.swift")}),                       # 읽기
             json.dumps({"file_path": os.path.join(plop_wt, "a.swift"), "old_string": "x", "new_string": "y"}),   # 고치기
             json.dumps({"command": "git -C %s log --oneline" % main}),                            # 읽기 명령
             json.dumps({"command": "cd %s && git commit -am x" % claude_wt})]                     # 바꾸는 명령
    fake.job_traces = lambda store, j: "\n".join(lines[:3])
    sys.modules["appupdate"] = fake
    t1 = guard.touched_tops(st, {"id": 9001, "status": "done", "finished": 1})
    check("고친 폴더만", list(t1) == [plop_wt], t1)
    fake.job_traces = lambda store, j: "\n".join(lines)
    t2 = guard.touched_tops(st, {"id": 9002, "status": "done", "finished": 1})
    check("바꾸는 명령의 폴더도", set(t2) == {plop_wt, claude_wt}, t2)
    del sys.modules["appupdate"]

    # 카드 단추
    n = {"kind": "check", "text": "봐 주세요", "ref": "mine:m9",
         "acts": [{"id": "ok", "label": "좋아요", "call": {"path": "/mine/m9", "body": {"done": True}}}, {"id": "fix", "label": "고칠 곳 말하기", "open": "compose"}]}
    d1 = guard.decorate_need(json.loads(json.dumps(n)), 7, None)
    check("check 겹침 없음: 셋째는 반영하지 않고 끝내기", [a["id"] for a in d1["acts"]] == ["ok", "fix", "skip"], d1["acts"])
    check("셋째는 more", d1["acts"][2].get("place") == "more")
    check("press 는 좋아요 설명", "바뀌지 않아요" in d1["press"])
    check("겹침 없으면 clash 없음", "clash" not in d1)
    d2 = guard.decorate_need(json.loads(json.dumps(n)), 7, c)
    check("check 겹침: 보류 더함", [a["id"] for a in d2["acts"]] == ["ok", "fix", "hold", "skip"], d2["acts"])
    check("skip 길", d2["acts"][3]["call"] == {"path": "/guard/skip", "body": {"ref": "mine:m9", "thread": 7}})
    s = {"kind": "ship", "text": "올릴까요?", "ref": "ask:44",
         "acts": [{"id": "ship", "label": "올리기", "call": {"path": "/ask/44", "body": {"allow": True}}},
                  {"id": "later", "label": "나중에", "call": {"path": "/ask/44", "body": {"allow": False}}}]}
    d3 = guard.decorate_need(json.loads(json.dumps(s)), 7, None)
    check("ship 겹침 없음", [a["id"] for a in d3["acts"]] == ["ship", "later", "skip"], d3["acts"])
    d4 = guard.decorate_need(json.loads(json.dumps(s)), 7, c)
    check("ship 겹침: 맞춰 올리기·보류·반영 안 함", [a["id"] for a in d4["acts"]] == ["rebase", "hold", "skip"], d4["acts"])
    check("맞춰 올리기 길", d4["acts"][0]["call"]["path"] == "/guard/ship/44")
    check("보류는 알약", "place" not in d4["acts"][1])
    check("ship press", "최신 위에" in d4["press"])

    # 백업: 작업 폴더는 그대로
    open(os.path.join(plop_wt, "c.swift"), "w").write("unsaved\n")
    before = sh(plop_wt, "status", "--porcelain")
    b = guard.backup(plop_wt, 500, "시험", data_dir=data)
    after = sh(plop_wt, "status", "--porcelain")
    check("백업 기록", b and os.path.exists(b["file"]), b)
    check("백업에 가지 끝", b and "refs/heads/claude/work" in b["refs"], b and list(b["refs"]))
    check("저장 안 한 바뀜 묶음", b and b["wip"] and sh(plop_wt, "rev-parse", b["wip"]).strip(), b)
    check("작업 폴더 그대로", before == after and open(os.path.join(plop_wt, "c.swift")).read() == "unsaved\n")
    check("묶음에 바뀜이 들어 있음", b and "unsaved" in sh(plop_wt, "show", b["wip"] + ":c.swift"))
    check("백업 목록", len(guard.backups(500, data_dir=data)) == 1)

    # AI 안내
    g = guard.scan(st, 1, t0, fam=[500], jobs=[], tops=tops)
    txt = guard.guide_text({"busy": True, "live": True, "who": [{"kind": "branch", "name": "claude/work", "at": time.time(), "files": 2}],
                            "overlap": ["a.swift"]}, "하늘", rebase=True, skipped=[381], baks=[b])
    check("안내: 강제 올리기 금지", "push --force" in txt)
    check("안내: 맞춰 올리기", "맞춰 올리기" in txt and "rebase" in txt)
    check("안내: 반영하지 않기", "381" in txt and "합치거나 올리지" in txt)
    check("안내: 겹치는 파일", "a.swift" in txt)
    check("안내: 되돌릴 자리", b["head"][:10] in txt)
    check("기본 안내는 늘", guard.GENERIC in guard.guide_text(None))

    # 훅
    hook = os.path.join(HERE, "guard_hook.py")

    def run_hook(jid, payload):
        p = subprocess.run([sys.executable, hook, str(jid), data], input=json.dumps(payload), capture_output=True, text=True, timeout=30)
        return p.returncode, p.stdout.strip()

    os.makedirs(os.path.join(data, "guard", "run"), exist_ok=True)
    with open(os.path.join(data, "guard", "run", "600"), "w") as fh:
        json.dump({"at": time.time(), "own": [plop_wt]}, fh)
    rc, out = run_hook(600, {"tool_name": "Bash", "tool_input": {"command": "cd %s && git push -f origin feat/plop-500" % plop_wt}, "cwd": root})
    check("훅: 강제 올리기 막음", rc == 0 and '"deny"' in out, out)
    rc, out = run_hook(600, {"tool_name": "Bash", "tool_input": {"command": "git push --force-with-lease"}, "cwd": plop_wt})
    check("훅: force-with-lease 도 막음", '"deny"' in out, out)
    rc, out = run_hook(600, {"tool_name": "Bash", "tool_input": {"command": "git push origin feat/plop-500"}, "cwd": plop_wt})
    check("훅: 보통 올리기는 지나감", out == "", out)
    rc, out = run_hook(600, {"tool_name": "Bash", "tool_input": {"command": "ls -la && git status"}, "cwd": plop_wt})
    check("훅: 읽기만은 지나감", out == "", out)
    rc, out = run_hook(600, {"tool_name": "Edit", "tool_input": {"file_path": os.path.join(plop_wt, "a.swift")}, "cwd": root})
    check("훅: 내 폴더 고치기는 지나감", out == "", out)
    # 다른 작업 폴더: 저장 안 한 바뀜(차례 시작 전에 고친 것)
    open(os.path.join(claude_wt, "b.swift"), "w").write("wip2\n")
    old = time.time() - 600
    os.utime(os.path.join(claude_wt, "b.swift"), (old, old))
    rc, out = run_hook(600, {"tool_name": "Write", "tool_input": {"file_path": os.path.join(claude_wt, "b.swift")}, "cwd": root})
    check("훅: 남의 폴더 처음 쓰기는 한 번 멈춤", '"deny"' in out and "worktree add" in out, out)
    rc, out = run_hook(600, {"tool_name": "Write", "tool_input": {"file_path": os.path.join(claude_wt, "b.swift")}, "cwd": root})
    check("훅: 두 번째는 지나감", out == "", out)
    check("훅: 처음 만진 저장소 백업", len(guard.backups(600, data_dir=data)) >= 2, guard.backups(600, data_dir=data))
    n0 = len(guard.backups(600, data_dir=data))
    rc, out = run_hook(600, {"tool_name": "Bash", "tool_input": {"command": "git -C %s reset --hard HEAD" % plop_wt}, "cwd": root})
    check("훅: 지우는 명령 앞 한 번 더 백업", out == "" and len(guard.backups(600, data_dir=data)) == n0 + 1, out)
    rc, out = run_hook(600, {"tool_name": "Edit", "tool_input": {"file_path": "/nonexistent/zz/a.txt"}, "cwd": "/"})
    check("훅: 저장소 아니면 지나감", out == "" and rc == 0, out)
    p = subprocess.run([sys.executable, hook, "x", data], input="not json", capture_output=True, text=True)
    check("훅: 틀린 입력도 막지 않음", p.returncode == 0 and p.stdout.strip() == "", p.stdout)
finally:
    subprocess.run(["git", "-C", os.path.join(root, "App"), "worktree", "prune"], capture_output=True)
    shutil.rmtree(root, ignore_errors=True)

print("통과 %d, 실패 %d" % (OK[0], len(BAD)))
sys.exit(1 if BAD else 0)
