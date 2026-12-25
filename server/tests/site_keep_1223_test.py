# -*- coding: utf-8 -*-
"""작업 자리에서 고친 것이 사라지거나, 사람이 하던 것이 망가지지 않는가. 가짜 저장소만 쓴다.
python3 tests/site_keep_1223_test.py"""
import json, os, shutil, subprocess, sys, tempfile, time
import _tools
check = _tools.Check(stop=False)

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
T = os.path.realpath(tempfile.mkdtemp(prefix="sitekeep-"))
os.environ.update(PLOP_SITE_ROOT=T + "/plop-일자리", PLOP_DATA=T + "/data", PLOP_WORK_DIR=T + "/Work", PLOP_CONFIG=T + "/data/config.json",
                  PLOP_SITE="1", PLOP_SITE_FETCH="0")
os.makedirs(T + "/data")
with open(T + "/data/config.json", "w") as f:
    json.dump({"work_dir": T + "/Work"}, f)
import diffx  # noqa: E402
import files  # noqa: E402
import landed  # noqa: E402
import worksite as W  # noqa: E402

TRASH = files.trash_dir()
check("시험은 진짜 정리대기를 쓰지 않음", TRASH.startswith(T), TRASH)


def sh(d, *a, ok=True):
    r = subprocess.run(["git", "-C", d] + list(a), capture_output=True, text=True)
    if ok and r.returncode != 0:
        raise SystemExit("git %s: %s" % (a, r.stderr))
    return r.stdout.strip()


def write(p, s):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w", encoding="utf-8") as f:
        f.write(s)


def read(p):
    with open(p, encoding="utf-8") as f:
        return f.read()


LINES = "".join("%s\n" % c for c in "abcdefghijklmnop")


def mkrepo(name):
    d = T + "/repos/" + name
    os.makedirs(d)
    sh(d, "init", "-q", "-b", "main")
    sh(d, "config", "user.email", "t@t")
    sh(d, "config", "user.name", "t")
    write(d + "/app.txt", LINES)
    write(d + "/.gitignore", "build/\n")
    sh(d, "add", "-A")
    sh(d, "commit", "-q", "-m", "first")
    return d


def swap(p, a, b):
    write(p, read(p).replace(a, b))


def put(R, a, b, say="사람이 고침"):
    swap(R + "/app.txt", a, b)
    sh(R, "commit", "-qam", say)


def merging(R):
    return os.path.exists(R + "/.git/MERGE_HEAD")


# ---- 1. 사람이 원본에서 하던 합치기를 멈추지 않는다
R = mkrepo("App")
sh(R, "branch", "side")
put(R, "a\n", "A-main\n")
sh(R, "checkout", "-q", "side")
put(R, "a\n", "A-side\n")
sh(R, "checkout", "-q", "main")
r = W.open_site(R, 1, "하나")
write(r["dir"] + "/new.txt", "새 것\n")
sh(R, "merge", "side", ok=False)
check("(준비) 사람이 합치다 겹쳐서 풀던 중", merging(R) and "<<<<<<<" in read(R + "/app.txt"))
swap(R + "/app.txt", "<<<<<<< HEAD\n", "풀던 중\n")
out = W.finish(1, "하나", time.time())
check("사람이 하던 합치기가 있으면 자리에 둠", out["held"] and "하던 합치기" in out["held"][0][1], out)
check("하던 합치기와 풀던 글이 그대로", merging(R) and "풀던 중" in read(R + "/app.txt"))
check("결과의 한 줄이 까닭을 말함", landed.line_of(1)["line"] == "원본 폴더에서 하던 합치기가 아직 안 끝났어요." and [b["label"] for b in W.buttons(1)] == ["다시 합치기", "버리기"], landed.line_of(1))
sh(R, "merge", "--abort")
out = W.finish(1, "하나", time.time(), force=True)
check("끝난 뒤에는 합쳐짐", out["merged"] and read(R + "/new.txt") == "새 것\n", out)
sh(R, "merge", "side", ok=False)
u = W.undo(1)
check("되돌리기도 하던 합치기를 건드리지 않음", not u["ok"] and "하던 합치기" in u["failed"][0] and merging(R), u)
sh(R, "merge", "--abort")
check("끝난 뒤에는 되돌려짐", W.undo(1)["ok"] and not os.path.exists(R + "/new.txt"))

# ---- 2. 가지에 담지 못한 것을 지우지 않는다
r = W.open_site(R, 2, "둘")
write(r["dir"] + "/keep.txt", "잃으면 안 되는 것\n")
lock = os.path.join(sh(r["dir"], "rev-parse", "--absolute-git-dir"), "index.lock")
write(lock, "")
out = W.finish(2, "둘", time.time())
check("담지 못하면 합치지도 치우지도 않음", out["conflict"] and not out["empty"] and os.path.exists(r["dir"] + "/keep.txt"), out)
check("까닭을 적음", "담지 못했어요" in W.load(2)["sites"][0]["why"], W.load(2))
check("버리기를 눌러도", W.drop(2) == 1 and not os.path.exists(r["dir"]))
kept = [os.path.join(p, f) for p, _, fs in os.walk(TRASH) for f in fs if f == "keep.txt"]
check("담지 못한 것은 정리대기에 남음", len(kept) == 1 and "잃으면 안 되는 것" in read(kept[0]), kept)
r = W.open_site(R, 3, "셋")
write(r["dir"] + "/lost.txt", "원본이 없어진 자리\n")
os.rename(R, R + "-옮김")
W.drop(3)
check("원본 폴더가 옮겨진 자리도 지우지 않음", any("lost.txt" in fs for _, _, fs in os.walk(TRASH)))
os.rename(R + "-옮김", R)
sh(R, "worktree", "prune")

# ---- 3. 겹침을 풀다 만 것과 겹침 표시
r = W.open_site(R, 4, "넷")
swap(r["dir"] + "/app.txt", "c\n", "C-자리\n")
sh(r["dir"], "commit", "-qam", "자리")
put(R, "c\n", "C-원본\n")
sh(r["dir"], "merge", "main", ok=False)
out = W.finish(4, "넷", time.time())
check("풀다 만 자리는 담지 않음", out["conflict"] == [("App", [], r["dir"])] and "풀다 만" in W.load(4)["sites"][0]["why"], out)
check("표시가 가지에 들어가지 않음", "<<<<<<<" not in sh(R, "show", "plop-4:app.txt"))
sh(r["dir"], "add", "-A")
sh(r["dir"], "commit", "-qm", "표시를 둔 채 커밋")
out = W.finish(4, "넷", time.time())
check("표시가 남은 채 커밋한 것도 알아봄", out["conflict"] and out["conflict"][0][1] == ["app.txt"] and "겹침 표시" in W.load(4)["sites"][0]["why"], out)
check("이어 시키는 말에 까닭과 파일", "겹침 표시" in W.redo_text(W.load(4)["sites"][0], ["app.txt"]) and "git merge main" in W.redo_text(W.load(4)["sites"][0], ["app.txt"]))
check("원본은 깨끗", "<<<<<<<" not in read(R + "/app.txt") and not merging(R))
s = read(r["dir"] + "/app.txt")
write(r["dir"] + "/app.txt", s[:s.index("<<<<<<<")] + "C-둘 다\n" + s[s.index("\n", s.index(">>>>>>>")) + 1:])
out = W.finish(4, "넷", time.time())
check("다 풀면 합쳐짐", out["merged"] and "C-둘 다" in read(R + "/app.txt"), out)
r = W.open_site(R, 5, "다섯")
write(r["dir"] + "/설명.md", "제목\n=======\n\n본문\n")
out = W.finish(5, "다섯", time.time())
check("밑줄로 쓴 제목은 겹침 표시가 아님", out["merged"], out)
r = W.open_site(R, 6, "여섯")
swap(r["dir"] + "/app.txt", "d\n", "D\n")
sh(r["dir"], "commit", "-qam", "d")
put(R, "p\n", "P-원본\n")
sh(r["dir"], "merge", "-q", "--no-commit", "--no-ff", "main")
out = W.finish(6, "여섯", time.time())
check("커밋만 안 한 합치기는 마저 담음", out["merged"] and "D\n" in read(R + "/app.txt") and "P-원본" in read(R + "/app.txt"), out)

# ---- 4. AI 가 제 가지를 팠거나 옛 커밋에서 고친 자리
r = W.open_site(R, 7, "일곱")
sh(r["dir"], "checkout", "-q", "-b", "codex/feature")
write(r["dir"] + "/own.txt", "제 가지에서\n")
sh(r["dir"], "add", "-A")
sh(r["dir"], "commit", "-qm", "제 가지")
write(r["dir"] + "/own2.txt", "커밋 안 한 것\n")
out = W.finish(7, "일곱", time.time())
check("제 가지에서 고친 것도 합쳐짐", out["merged"] and os.path.exists(R + "/own.txt") and os.path.exists(R + "/own2.txt"), out)
r = W.open_site(R, 8, "여덟")
sh(r["dir"], "checkout", "-q", "--detach", "HEAD~3")
write(r["dir"] + "/old.txt", "옛 커밋에서\n")
sh(r["dir"], "add", "-A")
sh(r["dir"], "commit", "-qm", "옛 커밋 위")
out = W.finish(8, "여덟", time.time())
check("옛 커밋 위에 쌓은 것은 비었다고 치우지 않음", out["conflict"] and os.path.exists(r["dir"] + "/old.txt"), out)
r = W.open_site(R, 9, "아홉")
os.makedirs(r["dir"] + "/inner")
sh(r["dir"] + "/inner", "init", "-q", "-b", "main")
write(r["dir"] + "/inner/x.txt", "속\n")
sh(r["dir"] + "/inner", "add", "-A")
sh(r["dir"] + "/inner", "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", "속")
out = W.finish(9, "아홉", time.time())
check("안에 따로 만든 저장소의 속이 사라지지 않음", out["conflict"] and out["conflict"][0][1] == ["inner"] and os.path.exists(r["dir"] + "/inner/x.txt"), out)

# ---- 5. 저장소의 훅이 돌지 않는다
R2 = mkrepo("Hooked")
for h in ("post-checkout", "post-merge", "post-commit", "pre-commit", "commit-msg", "prepare-commit-msg", "pre-merge-commit", "reference-transaction"):
    write(R2 + "/.hooks/" + h, "#!/bin/sh\necho %s >> '%s/ran.txt'\n" % (h, T))
    os.chmod(R2 + "/.hooks/" + h, 0o755)
sh(R2, "add", "-A")
sh(R2, "commit", "-qm", "훅")
sh(R2, "config", "core.hooksPath", ".hooks")
r = W.open_site(R2, 10, "열")
write(r["dir"] + "/한글 이름.txt", "x\n")
out = W.finish(10, "열", time.time())
check("합쳐짐", out["merged"] and os.path.exists(R2 + "/한글 이름.txt"), out)
check("한글 파일 이름을 그대로 적음", W.load(10)["sites"][0]["rounds"][0]["files"] == ["한글 이름.txt"], W.load(10)["sites"][0]["rounds"])
W.undo(10)
check("훅은 하나도 돌지 않음", not os.path.exists(T + "/ran.txt"), read(T + "/ran.txt") if os.path.exists(T + "/ran.txt") else "")

# ---- 6. 결과라고 적은 파일은 자리를 치운 뒤에도 열린다
r = W.open_site(R, 11, "열하나")
d = r["dir"]
write(d + "/보고서.md", "글\n")
write(d + "/build/앱 안내.pdf", "pdf\n")
write(d + "/build/site/index.html", "<img src=a.png>\n")
write(d + "/build/site/a.png", "png\n")
write(d + "/build/big.o", "o\n")
text = "요약: 다 했어요.\n파일: %s/보고서.md\n- 안내: %s/build/앱 안내.pdf 를 보세요\n- 화면: %s\n" % (
    d, d, "~" + (d + "/build/site/index.html")[len(W.HOME):] if d.startswith(W.HOME) else d + "/build/site/index.html")
out = W.finish(11, "열하나", time.time(), text=text, path=d + "/build/site/index.html")
now = W.at_home(text, out["moved"])
check("자리는 치워짐", out["merged"] and not os.path.exists(d), out)
check("글 속의 길이 원본을 가리킴", R + "/보고서.md" in now and "plop-일자리" not in now, now)
pdf = now.split("안내: ")[1].split(" 를 보세요")[0]
page = now.split("화면: ")[1].strip()
check("git 이 무시하는 결과 파일은 결과물 폴더로", pdf.startswith(T + "/Work/") and read(pdf) == "pdf\n", pdf)
check("화면은 딸린 그림까지", read(page) == "<img src=a.png>\n" and os.path.exists(os.path.dirname(page) + "/a.png"), page)
check("결과로 적지 않은 빌드 찌꺼기는 두고 감", not any("big.o" in fs for _, _, fs in os.walk(T + "/Work")))
check("이름이 비슷한 다른 폴더는 그대로", W.at_home("/a/app-2/x /a/app/x", [("/a/app", "/b")]) == "/a/app-2/x /b/x")
check("짧게 적은 길도", W.at_home("파일: projects/자리/1/App/x, ./projects/자리/1/App/y\n- my-projects/자리/1/App/x", [(T + "/Work/projects/자리/1/App", "/b")]) == "파일: /b/x, /b/y\n- my-projects/자리/1/App/x")

# ---- 7. 파일 하나 되돌리기: 그 뒤에 고친 것은 살린다
r = W.open_site(R, 12, "열둘")
swap(r["dir"] + "/app.txt", "g\n", "G-일\n")
write(r["dir"] + "/pages/[id].txt", "새 파일\n")
write(r["dir"] + "/pages/i.txt", "비슷한 이름\n")
W.finish(12, "열둘", time.time())
put(R, "o\n", "O-사람\n")
c, o = diffx.revert_file(12, "app.txt")
check("그 뒤에 사람이 고친 줄은 살고 일이 한 것만 되돌려짐", c == 200 and "g\n" in read(R + "/app.txt") and "G-일" not in read(R + "/app.txt") and "O-사람" in read(R + "/app.txt"), o)
c, o = diffx.revert_file(12, "pages/[id].txt")
check("대괄호가 든 이름은 그 파일만", c == 200 and not os.path.exists(R + "/pages/[id].txt") and os.path.exists(R + "/pages/i.txt"), o)
r = W.open_site(R, 13, "열셋")
swap(r["dir"] + "/app.txt", "h\n", "H-일\n")
W.finish(13, "열셋", time.time())
put(R, "H-일\n", "H-사람\n")
was, tip = read(R + "/app.txt"), sh(R, "rev-parse", "HEAD")
c, o = diffx.revert_file(13, "app.txt")
check("같은 줄을 또 고쳤으면 아무것도 바꾸지 않음", c == 409 and "또 바뀌" in o["error"] and read(R + "/app.txt") == was and sh(R, "rev-parse", "HEAD") == tip
      and sh(R, "status", "--porcelain") == "", o)
r = W.open_site(R, 14, "열넷")
swap(r["dir"] + "/app.txt", "i\n", "I-첫 차례\n")
W.finish(14, "열넷", time.time())
r = W.open_site(R, 14, "열넷")
write(r["dir"] + "/other.txt", "둘째 차례는 다른 파일\n")
W.finish(14, "열넷", time.time())
c, o = diffx.revert_file(14, "app.txt")
check("앞 차례에 고친 파일도 되돌려짐", c == 200 and "i\n" in read(R + "/app.txt") and os.path.exists(R + "/other.txt"), o)
r = W.open_site(R, 15, "열다섯")
swap(r["dir"] + "/app.txt", "j\n", "J-일\n")
sh(r["dir"], "commit", "-qam", "j")
put(R, "m\n", "M-사람\n")
sh(r["dir"], "merge", "-q", "--no-edit", "main")
c, o = diffx.revert_file(15, "app.txt")
check("자리에서 되돌려도 받아 온 원본의 것은 산다", c == 200 and "j\n" in read(r["dir"] + "/app.txt") and "M-사람" in read(r["dir"] + "/app.txt"), read(r["dir"] + "/app.txt"))

# ---- 8. 자리에 둔 것을 나중에 눌러서 합친다
r = W.open_site(R, 16, "열여섯")
swap(r["dir"] + "/app.txt", "k\n", "<<<<<<< HEAD\nK-하나\n=======\nK-둘\n>>>>>>> main\n")
write(r["dir"] + "/build/표.csv", "1,2\n")
W.finish(16, "열여섯", time.time())
W.save(dict(W.load(16), sites=[dict(s, state="held", held_at=time.time()) for s in W.load(16)["sites"]]))
got = landed.line_of(16)
check("겹침 표시가 남았으면 까닭과 되는 단추", got["line"] == "app.txt에 겹침 표시가 남아 있어요." and [a["label"] for a in got["acts"]] == ["마저 고치기", "버리기", "그래도 합치기"], got)
W.save(dict(W.load(16), sites=[dict(s, code="review", why=W.HELD["review"]) for s in W.load(16)["sites"]]))
out = W.finish(16, "열여섯", time.time(), force=True)
check("다른 까닭을 보고 누른 것이면 표시부터 알림", out["conflict"] and landed.code_of(W.load(16)["sites"][0]) == "torn" and "<<<<<<<" not in read(R + "/app.txt"), out)


class Book:
    """끝난 일 한 줄만 아는 저장소."""
    row, done = {"title": "열여섯", "result_text": "요약: 표를 만들었어요.\n파일: %s/build/표.csv" % r["dir"], "summary": "표를 만들었어요.",
                 "path": os.path.relpath(r["dir"] + "/build/표.csv", T + "/Work")}, []

    def job(self, jid):
        return dict(self.row)

    def x(self, sql, args):
        if " jobs " in sql:
            self.row.update(result_text=args[0], summary=args[1], path=args[2])
        else:
            self.done.append(args)


book = Book()
out = W.finish_now(book, 16, book.job(16))
check("표시를 보고도 누르면 합쳐짐", out["merged"] and "K-하나" in read(R + "/app.txt"), out)
check("이미 적어 둔 결과의 길도 새 길로", "plop-일자리" not in book.row["result_text"] and read(book.row["result_text"].split("파일: ")[1]) == "1,2\n"
      and read(os.path.join(T + "/Work", book.row["path"])) == "1,2\n" and book.done[0][1] == book.row["path"], [book.row, book.done])
r = W.open_site(R, 17, "열일곱")
write(r["dir"] + "/n.txt", "n\n")
sh(r["dir"], "add", "-A")
sh(r["dir"], "commit", "-qm", "n")
sh(r["dir"], "checkout", "-q", "--detach")
sh(R, "branch", "-D", "plop-17")
out = W.finish(17, "열일곱", time.time())
check("가지가 없어진 자리는 치우지 않음", not out["empty"] and os.path.exists(r["dir"] + "/n.txt"), out)

shutil.rmtree(T, ignore_errors=True)
print("통과 %d, 실패 %d" % (check.n, len(check.bad)))
sys.exit(1 if check.bad else 0)
