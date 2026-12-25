# -*- coding: utf-8 -*-
"""site-1210 각자 자리 시험. 가짜 저장소·가짜 plop 폴더만 쓴다(진짜 plop·저장소는 건드리지 않음).
cd <plop> && python3 tests/site_1210_test.py"""
import json, os, shutil, subprocess, sys, tempfile, time
import _tools
check = _tools.Check(stop=False)

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
T = tempfile.mkdtemp(prefix="site1210-")
os.environ["PLOP_SITE_ROOT"] = os.path.join(T, "plop-일자리")
os.environ["PLOP_DATA"] = os.path.join(T, "data")
os.environ["PLOP_FIXWS_ROOT"] = os.path.join(T, "plop-고치기사본")
os.environ["PLOP_SITE"] = "1"
os.environ["PLOP_WORK_DIR"] = os.path.join(T, "Work")
import worksite as W  # noqa: E402


def sh(d, *a):
    return subprocess.run(["git", "-C", d] + list(a), capture_output=True, text=True,
                          env=dict(os.environ, GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t"))


def write(p, s):
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "w") as f:
        f.write(s)


def read(p):
    with open(p) as f:
        return f.read()


def mkrepo(name):
    d = os.path.join(T, "repos", name)
    os.makedirs(d)
    sh(d, "init", "-q", "-b", "main")
    sh(d, "config", "user.email", "t@t")
    sh(d, "config", "user.name", "t")
    write(os.path.join(d, "app.txt"), "a\nb\nc\nd\ne\nf\ng\n")
    write(os.path.join(d, ".gitignore"), "Secrets.cfg\nbuild/\n")
    write(os.path.join(d, "Secrets.cfg"), "KEY=1\n")
    write(os.path.join(d, "build", "big.o"), "x" * 100)
    sh(d, "add", "-A")
    sh(d, "commit", "-q", "-m", "first")
    return d


def verdict(jid, okv):
    os.makedirs(os.path.join(T, "data", "verify"), exist_ok=True)
    with open(os.path.join(T, "data", "verify", "%d.json" % jid), "w") as f:
        json.dump({"last": {"at": time.time(), "ok": okv}}, f)


# ---- 1. 자리 열기
R = mkrepo("App")
r = W.open_site(os.path.join(R, "app.txt"), 101, "첫 일")
check("자리 열림", not r.get("error") and os.path.isdir(r["dir"]), r)
check("자리는 한곳(plop-일자리/번호/이름)", r["dir"] == os.path.join(os.environ["PLOP_SITE_ROOT"], "101", "App"), r.get("dir"))
check("가지 plop-101", r["branch"] == "plop-101" and r["base_branch"] == "main")
check("무시 파일(열쇠 설정)은 복제", os.path.exists(os.path.join(r["dir"], "Secrets.cfg")))
check("빌드 찌꺼기는 복제 안 함", not os.path.exists(os.path.join(r["dir"], "build")))
r2 = W.open_site(R, 101)
check("다시 열면 같은 자리", r2["dir"] == r["dir"] and not r2.get("new"))
check("자리 경로를 주면 그 자리", W.open_site(r["dir"], 101)["dir"] == r["dir"])
check("다른 일의 자리를 주면 거절", "error" in W.open_site(r["dir"], 999))
check("git 아닌 곳은 거절", "error" in W.open_site(T, 101))
g = W.guide(101)
check("안내에 명령과 열린 자리", "worksite.py open" in g.replace("'", "") and r["dir"] in g, g)   # 폴더 이름에 빈칸이나 한글이 있으면 경로에 따옴표가 붙는다

# ---- 2. 검토 판정 없음 → 합침, 원본 그대로였던 곳만 바뀜
write(os.path.join(r["dir"], "app.txt"), "a\nB\nc\nd\ne\nf\ng\n")
write(os.path.join(R, "note.md"), "사람이 저장 안 한 다른 파일\n")   # 겹치지 않는 저장 안 한 바뀜
out = W.finish(101, "첫 일", time.time() - 60)
check("합침", out["merged"] and out["merged"][0][1] == 1, out)
check("원본에 들어감", read(os.path.join(R, "app.txt")).startswith("a\nB\n"))
check("저장 안 한 다른 파일은 그대로", read(os.path.join(R, "note.md")).startswith("사람이"))
check("자리 치움", not os.path.isdir(r["dir"]))
check("merge 커밋", "plop #101 합치기" in sh(R, "log", "-1", "--format=%s").stdout)
st = W.status(101)
check("되돌릴 수 있음", st["can_undo"] and st["sites"][0]["state"] == "merged", st)
check("단추 되돌리기", [b["id"] for b in W.buttons(101)] == ["site_undo"])

# ---- 3. 되돌리기 (뒤에 다른 커밋이 있어도)
write(os.path.join(R, "app.txt"), read(os.path.join(R, "app.txt")).replace("g\n", "G\n"))
sh(R, "commit", "-qam", "다른 사람 커밋")
u = W.undo(101)
check("되돌림", u["ok"] and u["done"], u)
check("이 일이 바꾼 줄만 돌아감", read(os.path.join(R, "app.txt")) == "a\nb\nc\nd\ne\nf\nG\n", read(os.path.join(R, "app.txt")))
check("기록 지우지 않음(revert)", "Revert" in sh(R, "log", "-1", "--format=%s").stdout)
check("다시 되돌리면 할 것 없음", not W.undo(101)["ok"])
check("되돌린 뒤 단추 없음", W.buttons(101) == [])

# ---- 4. 검토 안 됨 → 자리에 둠 → 그래도 합치기
r = W.open_site(R, 102, "둘째 일")
write(os.path.join(r["dir"], "app.txt"), read(os.path.join(r["dir"], "app.txt")).replace("c\n", "C\n"))
verdict(102, False)
out = W.finish(102, "둘째 일", time.time() - 60)
check("검토 안 됨이면 자리에 둠", out["held"] and not out["merged"], out)
check("원본은 그대로", "C\n" not in read(os.path.join(R, "app.txt")))
check("자리 남음", os.path.isdir(r["dir"]))
check("단추 마저 고치기·버리기·그래도 합치기", [b["id"] for b in W.buttons(102)] == ["site_more", "site_drop", "site_merge"], W.buttons(102))
r3 = W.open_site(R, 102)
check("이어 하면 자리에 둔 것을 그대로", "C\n" in read(os.path.join(r3["dir"], "app.txt")), r3)
out = W.finish(102, "둘째 일", time.time(), force=True)
check("그래도 합치기", out["merged"], out)
check("원본에 들어감2", "C\n" in read(os.path.join(R, "app.txt")))

# ---- 5. 버리기
r = W.open_site(R, 103, "셋째")
write(os.path.join(r["dir"], "new.txt"), "x\n")
verdict(103, False)
W.finish(103, "셋째", time.time() - 60)
check("버리기", W.drop(103) == 1 and not os.path.isdir(r["dir"]))
check("버린 뒤에도 가지는 남음", sh(R, "rev-parse", "--verify", "plop-103").returncode == 0)
check("원본에 새 파일 없음", not os.path.exists(os.path.join(R, "new.txt")))

# ---- 6. 겹침
r = W.open_site(R, 104, "넷째")
write(os.path.join(r["dir"], "app.txt"), read(os.path.join(r["dir"], "app.txt")).replace("e\n", "E-자리\n"))
write(os.path.join(R, "app.txt"), read(os.path.join(R, "app.txt")).replace("e\n", "E-원본\n"))
sh(R, "commit", "-qam", "같은 줄을 먼저")
out = W.finish(104, "넷째", time.time() - 60)
check("겹침 알아냄", out["conflict"] and not out["merged"], out)
check("원본은 겹침 표시 없이 그대로", "<<<<" not in read(os.path.join(R, "app.txt")) and "E-원본" in read(os.path.join(R, "app.txt")))
check("merge 중 상태 아님", not os.path.exists(os.path.join(R, ".git", "MERGE_HEAD")))
check("자리 그대로 열림", W.status(104)["sites"][0]["state"] == "open")
# AI 가 자리에서 겹침을 푼다
sh(r["dir"], "merge", "main")
write(os.path.join(r["dir"], "app.txt"), read(os.path.join(R, "app.txt")).replace("E-원본\n", "E-원본+자리\n"))
sh(r["dir"], "add", "-A")
sh(r["dir"], "commit", "-qm", "겹침 풂")
out = W.finish(104, "넷째", time.time() - 60)
check("풀고 나면 합침", out["merged"], out)
check("둘 다 살림", "E-원본+자리" in read(os.path.join(R, "app.txt")))

# ---- 7. 원본에 저장 안 한 바뀜이 있어도 줄이 다르면 합치고, 그 바뀜은 저장 안 한 채로 살린다
r = W.open_site(R, 105, "다섯째")
write(os.path.join(r["dir"], "app.txt"), read(os.path.join(r["dir"], "app.txt")).replace("f\n", "F\n"))
write(os.path.join(r["dir"], "new.txt"), "새 파일\n")
write(os.path.join(R, "app.txt"), "사람이 쓰는 중\n" + read(os.path.join(R, "app.txt")))
out = W.finish(105, "다섯째", time.time() - 60)
now = read(os.path.join(R, "app.txt"))
check("저장 안 한 바뀜이 있어도 줄이 다르면 합침", out["merged"] and "F\n" in now and os.path.exists(os.path.join(R, "new.txt")), out)
check("사람 바뀜은 저장 안 한 채로 그대로", now.startswith("사람이 쓰는 중\n") and "사람이 쓰는 중" not in sh(R, "show", "HEAD:app.txt").stdout
      and sh(R, "status", "--porcelain", "-uno").stdout.strip() == "M app.txt", sh(R, "status", "--porcelain").stdout)
u = W.undo(105, trash=os.path.join(T, "trash"))
check("그 상태에서 되돌려도 사람 바뀜은 그대로", u["ok"] and read(os.path.join(R, "app.txt")).startswith("사람이 쓰는 중\n") and "F\n" not in read(os.path.join(R, "app.txt")), u)
check("되돌린 것을 다시 넣기", W.redo(105)["ok"] and "F\n" in read(os.path.join(R, "app.txt")) and W.load(105)["sites"][0]["state"] == "merged")
check("다시 넣은 것도 되돌리기", W.undo(105)["ok"] and "F\n" not in read(os.path.join(R, "app.txt")))
sh(R, "checkout", "--", "app.txt")

r = W.open_site(R, 115, "같은 줄")
write(os.path.join(r["dir"], "app.txt"), read(os.path.join(r["dir"], "app.txt")).replace("f\n", "F-자리\n"))
write(os.path.join(R, "app.txt"), read(os.path.join(R, "app.txt")).replace("f\n", "F-사람\n"))
tip = sh(R, "rev-parse", "HEAD").stdout
out = W.finish(115, "같은 줄", time.time() - 60)
check("같은 줄이면 자리에 둠", out["held"] and "저장 안 한" in out["held"][0][1] and W.load(115)["sites"][0]["code"] == "dirty", out)
check("아무것도 안 바뀜", "F-사람\n" in read(os.path.join(R, "app.txt")) and sh(R, "rev-parse", "HEAD").stdout == tip and sh(R, "diff", "--cached", "--quiet").returncode == 0)
sh(R, "checkout", "--", "app.txt")

# ---- 8. 원본 폴더가 다른 가지로 바뀌어도 원래 가지에 합치고 폴더는 건드리지 않는다
r = W.open_site(R, 106, "여섯째")
write(os.path.join(r["dir"], "x.txt"), "x\n")
sh(R, "checkout", "-q", "-b", "other")
out = W.finish(106, "여섯째", time.time() - 60)
check("원래 가지에 합침", out["merged"] and sh(R, "show", "main:x.txt").stdout == "x\n" and not os.path.exists(os.path.join(R, "x.txt")), out)
sh(R, "checkout", "-q", "main")

# ---- 9. 바뀐 것 없음 → 자리만 치움, 되돌릴 것 없음
r = W.open_site(R, 107, "일곱째")
out = W.finish(107, "일곱째", time.time() - 60)
check("빈 자리", out["empty"] == ["App"] and not os.path.isdir(r["dir"]), out)
check("빈 자리는 단추 없음", W.buttons(107) == [])

# ---- 10. 오래된 검토 판정은 이번 차례에 안 씀
r = W.open_site(R, 108, "여덟째")
write(os.path.join(r["dir"], "y.txt"), "y\n")
verdict(108, False)
out = W.finish(108, "여덟째", time.time() + 100)
check("지난 차례 판정은 무시", out["merged"], out)

# ---- 11. plop 자기 코드(fixws) 전·후 기록과 되돌리기
import fixws  # noqa: E402
H = os.path.join(T, "plop")
write(os.path.join(H, "a.py"), "x = 1\ny = 2\nz = 3\n")
write(os.path.join(H, "web", "i.html"), "<p>1</p>\n<p>2</p>\n<p>3</p>\n<p>4</p>\n<p>5</p>\n")
w = fixws.prepare(H, 201)
write(os.path.join(w, "a.py"), "x = 1\ny = 20\nz = 3\n")
write(os.path.join(w, "web", "i.html"), "<p>ONE</p>\n<p>2</p>\n<p>3</p>\n<p>4</p>\n<p>5</p>\n")
write(os.path.join(w, "new.py"), "n = 1\n")
before = W.plop_before(H, 201)
res = fixws.merge(H, 201, os.path.join(T, "data"))
W.plop_after(H, 201, before, res)
check("fixws 합침", res["ok"] and len(res["files"]) == 3, res)
check("전·후 기록", W.status(201)["can_undo"])
# 그 뒤 다른 일이 같은 파일 다른 줄을 바꿈
write(os.path.join(H, "web", "i.html"), read(os.path.join(H, "web", "i.html")).replace("<p>5</p>", "<p>FIVE</p>"))
trash = os.path.join(T, "trash")
u = W.undo(201, trash=trash)
check("plop 되돌림", u["ok"] and u["py"], u)
check("a.py 돌아감", read(os.path.join(H, "a.py")) == "x = 1\ny = 2\nz = 3\n")
check("다른 일 줄은 살림", read(os.path.join(H, "web", "i.html")) == "<p>1</p>\n<p>2</p>\n<p>3</p>\n<p>4</p>\n<p>FIVE</p>\n", read(os.path.join(H, "web", "i.html")))
check("새로 만든 파일은 지우지 않고 정리대기로", not os.path.exists(os.path.join(H, "new.py")) and os.path.exists(os.path.join(trash, "plop-되돌림-201", "new.py")))
# 되돌릴 수 없을 때: 그 뒤 같은 줄을 또 바꿈
w = fixws.prepare(H, 202)
write(os.path.join(w, "a.py"), "x = 1\ny = 200\nz = 3\n")
before = W.plop_before(H, 202)
res = fixws.merge(H, 202, os.path.join(T, "data"))
W.plop_after(H, 202, before, res)
write(os.path.join(H, "a.py"), "x = 1\ny = 999\nz = 3\n")
u = W.undo(202)
check("같은 줄을 또 바꿨으면 손대지 않고 알림", not u["ok"] and "또 바꿔서" in u["failed"][0], u)
check("그대로 둠", read(os.path.join(H, "a.py")) == "x = 1\ny = 999\nz = 3\n")

# ---- 12. 치우기
r = W.open_site(R, 109, "아홉째")
write(os.path.join(r["dir"], "z.txt"), "z\n")
rec = W.load(109)
rec["sites"][0]["opened"] = time.time() - 3 * 86400
W.save(rec)
n = W.sweep(lambda i: i == 109)
check("끝난 일의 오래 열린 자리 치움", n == 1 and not os.path.isdir(r["dir"]))
check("치우기 전 고친 것은 가지에 남김", "z.txt" in sh(R, "show", "--stat", "--format=", "plop-109").stdout)
check("안 끝난 일은 안 치움", W.sweep(lambda i: False) == 0)

# ---- 13. 명령줄
p = subprocess.run([sys.executable, os.path.join(HERE, "worksite.py"), "open", R, "110"], capture_output=True, text=True, env=os.environ)
check("명령줄 open", p.returncode == 0 and "자리: " in p.stdout, p.stdout + p.stderr)

# ---- 14. 훅: 원본에 바로 쓰기 막기
hk = os.path.join(HERE, "guard_hook.py")
if "site_check" in read(hk):
    def hook(tool, ti, jid=111, cwd=T):
        q = subprocess.run([sys.executable, hk, str(jid), os.path.join(T, "data")], input=json.dumps({"tool_name": tool, "tool_input": ti, "cwd": cwd}),
                           capture_output=True, text=True, env=os.environ, timeout=60)
        return q.stdout
    o = hook("Edit", {"file_path": os.path.join(R, "app.txt")})
    check("원본 Edit 막음", "deny" in o and "worksite.py open" in o.replace("'", ""), o)
    o = hook("Edit", {"file_path": os.path.join(W.open_site(R, 111)["dir"], "app.txt")})
    check("자리 Edit 지나감", "deny" not in o, o)
    o = hook("Bash", {"command": "git -C %s push origin main" % R})
    check("push 는 지나감", "deny" not in o, o)
    o = hook("Bash", {"command": "cd %s && sed -i '' s/a/b/ app.txt" % R})
    check("원본 Bash 바꾸기 막음", "deny" in o, o)
    o = hook("Edit", {"file_path": os.path.join(R, "app.txt")})
    o = hook("Edit", {"file_path": os.path.join(R, "app.txt")})
    check("같은 저장소 두 번 넘으면 지나감", "원본이에요" not in o, o)
    o = hook("Edit", {"file_path": os.path.join(T, "plain.txt")})
    check("git 아닌 곳은 지나감", "deny" not in o, o)

shutil.rmtree(T, ignore_errors=True)
print("통과 %d, 실패 %d" % (check.n, len(check.bad)))
sys.exit(1 if len(check.bad) else 0)
