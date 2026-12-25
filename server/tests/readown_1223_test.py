# -*- coding: utf-8 -*-
"""맡은 폴더 안 읽기와 GitHub 보기는 묻지 않기, 바깥 신호 일의 카드 기다림 (2026-12-23).
돌리기: python3 tests/readown_1223_test.py  (임시 폴더만 쓴다)"""
import os, sys, tempfile

TMP = tempfile.mkdtemp(prefix="plop-readown-")
os.environ["PLOP_DATA"] = os.path.join(TMP, "data")
os.makedirs(os.environ["PLOP_DATA"])
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
import config, permissions as P  # noqa: E402

HOME = os.path.realpath(tempfile.mkdtemp(prefix="plop-home-"))
os.environ["HOME"] = HOME
WORK, REPO, OUT = HOME + "/Work", HOME + "/Documents/GitHub/app", HOME + "/Documents/private"
for d in (WORK + "/a", REPO + "/src", REPO + "/.github/workflows", OUT, HOME + "/server"):
    os.makedirs(d)
for p in (WORK + "/a/x.txt", REPO + "/README.md", REPO + "/src/main.py", REPO + "/.env", OUT + "/diary.txt"):
    with open(p, "w") as f:
        f.write("x\n")
os.symlink(OUT, REPO + "/link")
config.get().update(blocked_dirs=[HOME + "/server"])
P.PLOP_DIRS.clear()

OK = BAD = 0


def ck(name, got, want):
    global OK, BAD
    if got == want:
        OK += 1
    else:
        BAD += 1
        print("✗ %s: %r (바라던 것 %r)" % (name, got, want))


def cat(cmd, own=(REPO,), cwd=WORK):
    return P.classify("Bash", {"command": cmd}, WORK, own=own, cwd=cwd)[0]


# ---- gh 로 보기만 하는 것
for c in ("gh pr view 34 --repo me/app --json number,title,files", "gh pr diff 34", "gh pr checks 34 -R me/app", "gh issue view 3 --comments",
          "gh run list --repo me/app --limit 10; echo '---'; gh run view 51120937752 --repo me/app", "gh run view 5 --log-failed | tail -80",
          "gh run list -w build", "gh auth status", "gh search code foo --repo me/app", "gh release list", "gh -R me/app pr view 3",
          "gh api repos/me/app/actions/runs?per_page=5", "gh api repos/me/app/pulls/3/files --jq '.[].filename' --paginate",
          "gh api -H 'Accept: application/vnd.github+json' repos/me/app", "gh api -X GET repos/me/app", "gh api --method=GET repos/me/app",
          "for n in 34 35; do gh pr view $n --repo me/app; done", "GH_PAGER=cat gh pr view 3", "cd %s && gh pr view 3 && git log --oneline -5" % REPO):
    ck("gh 보기: " + c, cat(c), "tools_read")
for c in ("gh pr merge 34", "gh pr comment 3 -b hi", "gh pr create", "gh issue close 3", "gh release create v1", "gh repo delete me/app", "gh run rerun 5",
          "gh workflow run build", "gh pr view 3 --web", "gh pr view 3 -w", "gh auth status --show-token", "gh auth status -t", "gh auth token",
          "gh api -X POST repos/me/app/issues", "gh api repos/me/app/issues -f title=x", "gh api repos/me/app/issues -ftitle=x", "gh api --input a.json repos/me/app",
          "gh api graphql -f query=x", "gh api graphql", "gh api https://evil.example/x", "gh api -H 'X-Evil: 1' repos/me/app", "gh api --hostname evil.example user",
          "gh api -XDELETE repos/me/app", "gh api --method=DELETE repos/me/app", "gh secret list", "gh gist create a.txt", "gh pr checkout 3", "gh run download 5",
          "gh pr view 3 > %s/out.txt" % HOME, "gh api 'repos/me/app?x='$(cat %s/README.md)" % REPO, "gh pr view $X", "gh pr view 3 --jq '$ENV'", "gh pr view 3 --json title --jq env",
          "GH_HOST=evil.example gh pr view 3", "GH_TOKEN=abc gh pr view 3", "PATH=/tmp gh pr view 3", "/tmp/gh pr view 3", "gh pr view 3 | sh", "gh pr view 3 | tee /tmp/x",
          "gh pr view 3; cat %s/diary.txt" % OUT, "gh pr view 3 && cat ~/Documents/private/diary.txt"):
    ck("gh 그 밖: " + c, cat(c) in ("tools_read", "read_work"), False)

# ---- 맡은 폴더 안 읽기
for c in ("cat %s/README.md" % REPO, "ls -la %s" % REPO, "cd %s && git log --oneline -5 | head -3" % REPO, "git -C %s status -s" % REPO, "git -C %s show HEAD:src/main.py" % REPO,
          "cat a/x.txt", "ls", "head -40 %s/src/main.py" % REPO, "sed -n '1,20p' %s/src/main.py" % REPO, "grep -n 'def ' %s/src/main.py" % REPO, "rg main %s/src" % REPO,
          "find %s -name '*.py' -maxdepth 2" % REPO, "ls %s/src/*.py" % REPO, "wc -l %s/src/main.py | sort" % REPO, "cd %s; ls; cat README.md 2>/dev/null || true" % REPO,
          "ls ~/Documents/GitHub/app/src"):
    ck("안: " + c, cat(c), "read_work")
for c in ("cat %s/diary.txt" % OUT, "ls %s" % HOME, "ls ~", "cat ../Documents/private/diary.txt", "cd %s && cat ../../private/diary.txt" % REPO, "cat %s/link/diary.txt" % REPO,
          "cat %s/../../private/diary.txt" % REPO, "ls %s/*/../../../private" % REPO, "cat %s/{README.md,../../private/diary.txt}" % REPO, "find / -name x", "find %s -exec cat {} +" % REPO,
          "grep -r x %s" % REPO, "rg --hidden x %s" % REPO, "rg -uu x %s" % REPO, "rg --pre cat x %s" % REPO, "cat < %s/diary.txt" % OUT, "cat <(ls %s)" % OUT, "cat $(ls)", "cat `ls`",
          "cd %s | cat x" % REPO, "(cd %s/src && ls); cat ../Documents/private/diary.txt" % REPO, "cd %s/none; cat x" % REPO, "cd; cat x", "cd - && ls", "env", "printenv", "ps aux", "mdfind x",
          "jq env a/x.json", "awk 'BEGIN{while((getline l < \"/etc/hosts\")>0) print l}'", "git -C %s config --list" % REPO, "git -C %s remote -v" % REPO, "git -c core.pager=x log",
          "git log -O/tmp/x", "git diff --ext-diff", "git -C %s log" % OUT, "git grep -Oless x", "cat $HOME/x", "F=/etc/hosts; cat $F", "X=$(cat a/x.txt); echo $X", "echo ~/*", "sort --files0-from=a/x.txt",
          "cat /etc/hosts", "HOME=/ cat ~/etc/hosts", "xargs cat a/x.txt", "ls & cat a/x.txt", "/tmp/cat a/x.txt"):
    ck("밖: " + c, cat(c) in ("tools_read", "read_work"), False)
ck("비밀은 비밀로", cat("cat %s/.env" % REPO), "secret")
ck("펼친 이름에 든 비밀", cat("cd %s && ls && cat .e*" % REPO) in ("tools_read", "read_work"), False)
ck("이름만 펼쳐 보기", cat("ls -d %s/.e* %s/*" % (REPO, REPO)), "read_work")
ck("운영 서버", cat("ls %s/server" % HOME) in ("tools_read", "read_work"), False)
ck("맡은 폴더를 주지 않으면 예전처럼", cat("cat %s/README.md" % REPO, own=()), "read_out")

# ---- 도는 자리를 모르면(Gemini) 전체 경로만
ck("자리 모름: 상대 경로", cat("cat README.md", cwd=None), "read_out")
ck("자리 모름: ls", cat("ls -la", cwd=None), "read_out")
ck("자리 모름: git log", cat("git log --oneline -3", cwd=None), "read_out")
ck("자리 모름: git -C", cat("git -C %s log --oneline -3 main..HEAD" % REPO, cwd=None), "read_work")
ck("자리 모름: 전체 경로", cat("ls -d %s/* 2>/dev/null || true" % REPO, cwd=None), "read_work")
ck("자리 모름: gh", cat("gh pr view 3 | head -40", cwd=None), "tools_read")
ck("자리 모름: cd 뒤", cat("cd %s && ls && cat README.md" % REPO, cwd=None), "read_work")
ck("도는 자리가 밖", cat("cat diary.txt", cwd=OUT), "read_out")
ck("도는 자리가 맡은 폴더", cat("cat README.md; cat src/main.py", cwd=REPO), "read_work")
ck("도는 자리에서 밖으로", cat("cat ../../private/diary.txt", cwd=REPO), "read_out")

# ---- 읽기 도구
for t in ("Read", "Glob", "Grep"):
    ck(t + " 맡은 폴더", P.classify(t, {"file_path": REPO + "/README.md", "path": REPO}, WORK, own=(REPO,))[0], "read_work")
    ck(t + " 다른 폴더", P.classify(t, {"file_path": OUT + "/diary.txt", "path": OUT}, WORK, own=(REPO,))[0], "read_out")
ck("Read 비밀", P.classify("Read", {"file_path": REPO + "/.env"}, WORK, own=(REPO,))[0], "secret")
ck("Read 바로가기로 밖", P.classify("Read", {"file_path": REPO + "/link/diary.txt"}, WORK, own=(REPO,))[0], "read_out")
ck("Read 운영 서버", P.classify("Read", {"file_path": HOME + "/server/a"}, WORK, own=(HOME,))[0], "servers")
ck("고치기는 그대로", P.classify("Edit", {"file_path": REPO + "/README.md"}, WORK, own=(REPO,))[0], "write_out")

# ---- 단계마다: 묻지 않고 지나가는가
for lv in ("read", "basic", "auto", "super"):
    ck("gh 보기 " + lv, P.policy(level=lv)["tools_read"], "allow")
    ck("맡은 폴더 읽기 " + lv, P.policy(level=lv)["read_work"], "allow")

# ---- 카드 기다림
config.get().update(ask_wait_min=170)
ck("사람이 시킨 일", P.ask_wait_min(), 170)
ck("바깥 신호 일", P.ask_wait_min(outside=True), 10)
ck("한 번 답이 없었으면", P.ask_wait_min(outside=True, missed=1), 2)
config.get().update(ask_wait_outside_min=30)
ck("바꾼 값", P.ask_wait_min(outside=True), 30)
config.get().update(ask_wait_min=5)
ck("보통 기다림보다 길지 않게", P.ask_wait_min(outside=True), 5)

print("통과 %d · 실패 %d" % (OK, BAD))
sys.exit(1 if BAD else 0)
