# -*- coding: utf-8 -*-
"""site2-1211 시험(177·176·178·184·193·194·216). 가짜 저장소만 쓴다.
cd <plop> && python3 tests/site2_1211_test.py"""
import json, os, subprocess, sys, tempfile, time
import _tools
check = _tools.Check(stop=False)

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
T = tempfile.mkdtemp(prefix="site2-")
os.environ["PLOP_SITE_ROOT"] = os.path.join(T, "plop-일자리")
os.environ["PLOP_DATA"] = os.path.join(T, "data")
os.environ["PLOP_FIXWS_ROOT"] = os.path.join(T, "plop-고치기사본")
os.environ["PLOP_SITE"] = "1"
ENV = dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t")
os.environ.update({k: ENV[k] for k in ("GIT_AUTHOR_NAME", "GIT_AUTHOR_EMAIL", "GIT_COMMITTER_NAME", "GIT_COMMITTER_EMAIL")})
import worksite as W  # noqa: E402


def sh(d, *a):
    return subprocess.run(["git", "-C", d] + list(a), capture_output=True, text=True, env=ENV)


def out(d, *a):
    return sh(d, *a).stdout.strip()


def write(p, s):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w") as f:
        f.write(s)


def commit(d, f, s, m):
    write(os.path.join(d, f), s)
    sh(d, "add", "-A")
    sh(d, "commit", "-q", "-m", m)


# 원격(bare) + 원본 두 벌(하나는 남, 하나는 내 원본)
bare = os.path.join(T, "remote.git")
subprocess.run(["git", "init", "-q", "--bare", "-b", "main", bare], env=ENV)
src = os.path.join(T, "repos", "app")
os.makedirs(src)
sh(src, "init", "-q", "-b", "main")
commit(src, "app.txt", "a\n", "first")
write(os.path.join(src, "plop.json"), json.dumps({"teardown": "echo bye > ../teardown-ran.txt"}))
sh(src, "add", "-A"); sh(src, "commit", "-q", "-m", "plop.json")
sh(src, "remote", "add", "origin", bare)
sh(src, "push", "-q", "-u", "origin", "main")
other = os.path.join(T, "other")
subprocess.run(["git", "clone", "-q", bare, other], env=ENV)
commit(other, "b.txt", "b\n", "remote ahead")
sh(other, "push", "-q", "origin", "main")
rh = out(other, "rev-parse", "HEAD")

# 177 원격이 앞서 있으면 최신에서 시작
r = W.open_site(src, 1, "a")
check("177 열림", not r.get("error"), r)
check("177 최신에서 시작", out(r["dir"], "rev-parse", "HEAD") == rh, (out(r["dir"], "rev-parse", "HEAD"), rh))
check("177 말", "뒤처져" in (r.get("fresh") or ""), r.get("fresh"))
commit(r["dir"], "c.txt", "c\n", "plop change")
res = W.finish(1, "a", 0, force=True)
check("177 합침", res["merged"], res)
check("177 원본에 원격 것도", os.path.exists(os.path.join(src, "b.txt")) and os.path.exists(os.path.join(src, "c.txt")))
# 12-17 점검: 저장소 plop.json 이 정한 치우기 명령은 내 쪽 규칙의 허락(run) 없이 돌지 않는다
check("184 남의 teardown 은 묻지 않고 돌리지 않음", not os.path.exists(os.path.join(T, "plop-일자리", "1", "teardown-ran.txt")) and
      not os.path.exists(os.path.join(T, "plop-일자리", "teardown-ran.txt")), os.listdir(os.path.join(T, "plop-일자리")))

# 193 합친 가지는 sweep 이 지움
check("193 가지 아직", out(src, "rev-parse", "--verify", "--quiet", "refs/heads/plop-1") != "")
W.sweep(lambda j: True)
check("193 합친 가지 지움", out(src, "rev-parse", "--verify", "--quiet", "refs/heads/plop-1") == "")

# 갈라졌으면 그대로 + 말
commit(other, "d.txt", "d\n", "remote 2"); sh(other, "push", "-q", "origin", "main")
commit(src, "e.txt", "e\n", "local only")
r2 = W.open_site(src, 2, "b")
check("177 갈라짐 말", "갈라져" in (r2.get("fresh") or ""), r2.get("fresh"))
check("177 갈라짐 원본에서", out(r2["dir"], "rev-parse", "HEAD") == out(src, "rev-parse", "HEAD"))
# 194 잃을 것
commit(r2["dir"], "f.txt", "f\n", "unmerged work")
write(os.path.join(r2["dir"], "g.txt"), "g\n")
u = W.unmerged([2])
check("194 잃을 것 둘", u["files"] == 2 and "2개" in u["say"], u)
check("194 없는 일", W.unmerged([99])["files"] == 0)
# 193 버릴 때 가지도
W.drop(2, branch=True)
check("193 버리기+가지", out(src, "rev-parse", "--verify", "--quiet", "refs/heads/plop-2") == "")
check("193 버린 상태", W.status(2)["sites"][0]["state"] == "dropped")

# 176 --from 다른 가지: 원본 폴더는 main 그대로, develop 에 합침
sh(src, "branch", "develop", "HEAD~1")
dev0 = out(src, "rev-parse", "develop")
r3 = W.open_site(src, 3, "dev", frm="develop")
check("176 열림", not r3.get("error"), r3)
check("176 develop 에서", out(r3["dir"], "rev-parse", "HEAD") == dev0)
check("176 base", r3.get("base_branch") == "develop" and r3.get("from") == "가지 develop", r3)
commit(r3["dir"], "h.txt", "h\n", "dev work")
res = W.finish(3, "dev", 0, force=True)
check("176 합침", res["merged"], res)
check("176 원본 폴더는 main", out(src, "symbolic-ref", "--short", "HEAD") == "main")
check("176 develop 앞으로", out(src, "rev-parse", "develop") != dev0 and
      "h.txt" in out(src, "ls-tree", "--name-only", "develop"))
check("176 두 부모", len(out(src, "rev-list", "--parents", "-n", "1", "develop").split()) == 3)
check("176 main 엔 없음", not os.path.exists(os.path.join(src, "h.txt")))
u3 = W.undo(3)
check("176 되돌리기", u3["ok"] and out(src, "rev-parse", "develop") == dev0, u3)

# develop 이 그사이 앞서 가도 합침
r4 = W.open_site(src, 4, "dev2", frm="develop")
commit(r4["dir"], "i.txt", "i\n", "dev2 work")
sh(src, "update-ref", "refs/heads/develop", out(src, "commit-tree", out(src, "rev-parse", "develop^{tree}"), "-p", dev0, "-m", "moved"))
moved = out(src, "rev-parse", "develop")
res = W.finish(4, "dev2", 0, force=True)
check("176 앞서 간 가지도 합침", res["merged"] and out(src, "merge-base", "--is-ancestor", moved, "develop") == "" and
      sh(src, "merge-base", "--is-ancestor", moved, "develop").returncode == 0, res)

# 커밋에서 시작 → 합칠 가지 없음
r5 = W.open_site(src, 5, "c", frm=dev0)
check("176 커밋", r5.get("base_branch") is None and "커밋" in (r5.get("from") or ""), r5)
commit(r5["dir"], "j.txt", "j\n", "x")
res = W.finish(5, "c", 0)
check("176 커밋은 둠", res["held"] and "합칠 가지가 없어요" in res["held"][0][1], res)
res = W.finish(5, "c", 0, force=True)
check("176 넣으라고 하면 지금 가지에", res["merged"] and out(src, "show", "HEAD:j.txt") == "j", res)
check("176 없는 가지", "없어요" in W.open_site(src, 6, "n", frm="nope-zz").get("error", ""))
check("176 이상한 값", W.open_site(src, 7, "n", frm="--evil").get("error"))

# 178 PR 받기(가짜: refs/pull/9/head 를 원격에 올림)
commit(other, "pr.txt", "pr\n", "pr work")
sh(other, "push", "-q", "origin", "HEAD:refs/pull/9/head")
write(os.path.join(src, "plop.json"), json.dumps({"setup": "echo hi > setup-ran.txt", "policy": "run"}))
r8 = W.open_site(src, 8, "pr", frm="https://github.com/a/b/pull/9")
check("178 PR 열림", not r8.get("error") and r8.get("base_branch") == "pr-9" and os.path.exists(os.path.join(r8["dir"], "pr.txt")), r8)
check("178 준비 명령 안 돌림", not os.path.exists(os.path.join(r8["dir"], "setup-ran.txt")) and (r8.get("prep") or {}).get("careful"), r8.get("prep"))

# 216 공간·치우기
sp = W.space(fresh=True)
check("216 공간", sp["n"] >= 1 and ("GB" in sp["say"] or "MB" in sp["say"]), sp)   # proj2-1211: 작으면 MB
os.utime(r8["dir"], (time.time() - 5 * 86400, time.time() - 5 * 86400))
n = W.clean_old(3)
check("216 오래된 것 치움", n >= 1 and not os.path.isdir(r8["dir"]), n)
check("216 가지는 남김", out(src, "rev-parse", "--verify", "--quiet", "refs/heads/plop-8") != "")

# 명령줄 --from
p = subprocess.run([sys.executable, os.path.join(HERE, "worksite.py"), "open", src, "10", "--from", "develop"], capture_output=True, text=True, env=os.environ)
check("명령줄 --from", "시작: 가지 develop" in p.stdout, p.stdout + p.stderr)
check("guide --from", "--from" in W.guide(11))

# fetch 끄기
os.environ["PLOP_SITE_FETCH"] = "0"
commit(other, "k.txt", "k\n", "r3"); sh(other, "push", "-q", "origin", "main")
r12 = W.open_site(src, 12, "nofetch")
check("fetch 끔", not r12.get("fresh"), r12.get("fresh"))

print("통과 %d, 실패 %d" % (check.n, len(check.bad)))
sys.stdout.flush()
sys.exit(1 if len(check.bad) else 0)
