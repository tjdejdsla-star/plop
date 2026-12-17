#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""proj2-1211: 프로젝트 폴더 묶기·찾기·아이콘·환경·커밋 틀·git 아닌 폴더 사본. 바깥으로 안 나감. python3 tests/proj2_1211_test.py"""
import json, os, subprocess, sys, tempfile, time

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="proj2-1211-"))
DATA = tmp + "/data"
os.makedirs(DATA)
json.dump({"worksite": {"root": tmp + "/sites"}}, open(DATA + "/config.json", "w"))
os.environ.update(HUB_DATA=DATA, HUB_CONFIG=DATA + "/config.json", HUB_LINK="0", HUB_SITE_FETCH="0")
sys.path.insert(0, HUB)
sys.dont_write_bytecode = True
import config, siteopts, projhome, worksite, store as storemod  # noqa: E402
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


def git_repo(p):
    os.makedirs(p)
    subprocess.run(["git", "init", "-q", p], check=True)


W = tmp + "/work"
git_repo(W + "/app")
git_repo(W + "/server")
os.makedirs(W + "/notes/deep")
st = storemod.Store(tmp + "/hub.db")
st.x("CREATE TABLE IF NOT EXISTS threads(id INTEGER PRIMARY KEY AUTOINCREMENT, project TEXT, cand TEXT, title TEXT, state TEXT DEFAULT 'open', created REAL, updated REAL)")
st.x("CREATE TABLE IF NOT EXISTS thread_items(kind TEXT, ref INTEGER, thread INTEGER, at REAL, PRIMARY KEY(kind, ref))")
if "topic" not in [r[1] for r in st.db.execute("PRAGMA table_info(jobs)")]:
    st.x("ALTER TABLE jobs ADD COLUMN topic TEXT")
projhome.STORE["s"] = st
worksite.COMMIT_TITLE = projhome.commit_title

print("1. 폴더 묶기 (160·196)")
f = projhome.add_folder("가게", W + "/app")
check("첫 폴더는 dir", f["dir"] == W + "/app" and f["dirs"] == [], f)
f = projhome.add_folder("가게", W + "/server")
check("둘째는 dirs", f["dirs"] == [W + "/server"] and len(f["all"]) == 2 and f["all"][0]["git"], f)
projhome.add_folder("가게", W + "/server")
check("같은 폴더 두 번 안 들어감", projhome.folders("가게")["dirs"] == [W + "/server"])
try:
    projhome.add_folder("가게", os.path.expanduser("~"))
    check("집 폴더는 거절", False)
except ValueError:
    check("집 폴더는 거절", True)
f = projhome.remove_folder("가게", W + "/app")
check("dir 떼면 다음 것이 dir", f["dir"] == W + "/server" and f["dirs"] == [], f)
projhome.add_folder("가게", W + "/app")

print("2. 저장소 찾기 (197)·받기 주소")
found = projhome.scan(W)
check("안의 git 저장소 둘", sorted(x["name"] for x in found) == ["app", "server"], found)
for bad in ("file:///etc", "--upload-pack=x", "ftp://a/b"):
    try:
        projhome.clone("가게", bad)
        check("이상한 주소 거절 " + bad, False)
    except ValueError:
        check("이상한 주소 거절 " + bad, True)

print("3. 아이콘·색 (214)")
check("아이콘 없으면 None", projhome.icon_path("가게") is None)
open(W + "/app/icon.png", "wb").write(b"\x89PNG\r\n\x1a\n" + b"0" * 20)
check("폴더의 icon.png 찾음", projhome.icon_path("가게") == W + "/app/icon.png")
siteopts.save_rules("가게", {"color": "teal"})
lk = projhome.look(st)["items"]["가게"]
check("look 에 icon·color·dirs", lk["icon"] is True and lk["color"] == "teal" and lk["dirs"] == [W + "/app"], lk)
try:
    siteopts.save_rules("가게", {"color": "무지개"})
    check("모르는 색 거절", False)
except ValueError:
    check("모르는 색 거절", True)

print("4. 환경 값 (219)")
open(W + "/app/.env", "w").write("# 주석\nFOO=1\nexport BASE_URL=\"http://x\"\nAPI_KEY=sk-xxx\nDB_PASSWORD=pw\n")
r = projhome.import_env("가게", W + "/app/.env")
check(".env 비밀 아닌 것만", sorted(r["added"]) == ["BASE_URL", "FOO"] and sorted(r["secret"]) == ["API_KEY", "DB_PASSWORD"], r)
env = siteopts.all_rules()["가게"]["env"]
check("규칙에 비밀 값 없음", "API_KEY" not in env and env["BASE_URL"] == "http://x", env)
try:
    projhome.import_env("가게", "/etc/hosts")
    check("묶은 폴더 밖 파일 거절", False)
except ValueError:
    check("묶은 폴더 밖 파일 거절", True)
try:
    siteopts.save_rules("가게", {"env": {"GH_TOKEN": "x"}})
    check("env 에 비밀 이름 거절", False)
except ValueError:
    check("env 에 비밀 이름 거절", True)
siteopts.save_rules("가게", {"keys": ["stripe"]})
j1 = st.add_job(None, "가게 일", "가게 일", "work", [], status="running")
st.x("UPDATE jobs SET topic=? WHERE id=?", ("가게", j1))


class Req:
    job_id = j1


check("env_for 는 그 프로젝트 값", projhome.env_for(Req()) == {"FOO": "1", "BASE_URL": "http://x"}, projhome.env_for(Req()))
note = projhome.job_note(st, j1)
check("지시문에 폴더들·키·환경 이름", "[이 프로젝트의 폴더들]" in note and "stripe" in note and "FOO" in note, note)
j0 = st.add_job(None, "딴 일", "딴 일", "work", [], status="running")
st.x("UPDATE jobs SET topic=? WHERE id=?", ("다른곳", j0))
check("다른 프로젝트 일엔 없음", projhome.job_note(st, j0) == "" and projhome.env_for(type("R", (), {"job_id": j0})()) == {})

print("5. 커밋 첫 줄 (221)")
check("틀 없으면 None", projhome.commit_title(j1, "버튼 고침") is None)
siteopts.save_rules("가게", {"commit": "feat: {title} (#{n})"})
check("틀 그대로", projhome.commit_title(j1, "버튼 고침") == "feat: 버튼 고침 (#%d)" % j1, projhome.commit_title(j1, "버튼 고침"))
siteopts.save_rules("가게", {"commit": "fix: 로 시작해요"})
check("앞머리만 적은 말", projhome.commit_title(j1, "버튼 고침") == "fix: 버튼 고침", projhome.commit_title(j1, "버튼 고침"))
siteopts.save_rules("가게", {"commit": ""})

print("6. git 아닌 폴더 사본·되돌리기 (198)")
N = W + "/notes"
open(N + "/a.txt", "w").write("원래")
os.makedirs(N + "/node_modules/x")
open(N + "/node_modules/x/big.js", "w").write("x")
WS = tmp + "/wsdata"
os.makedirs(WS)
r = worksite.open_site(N + "/a.txt", 77, "메모 고치기", data=WS)
check("open 은 git 아님 + 사본 떠 둠", "error" in r and "사본을 떠 뒀어요" in r["error"], r)
r2 = worksite.open_site(N, 77, "메모 고치기", data=WS)
check("두 번째는 이미 떠 둠", "이미 떠 뒀어요" in r2["error"], r2)
open(N + "/a.txt", "w").write("바뀜")
open(N + "/new.txt", "w").write("새 파일")
res = worksite.undo(77, data=WS, trash=tmp + "/trash")
check("되돌리기 ok", res["ok"] and any("사본으로 되돌렸어요" in x for x in res["done"]), res)
check("원래 글로", open(N + "/a.txt").read() == "원래")
check("새로 만든 파일은 정리대기로", not os.path.exists(N + "/new.txt") and os.path.exists(tmp + "/trash/plop-되돌림-77/notes-되돌리기전/new.txt"))
check("node_modules 는 그 자리", os.path.exists(N + "/node_modules/x/big.js"))
check("plop 데이터 폴더는 안 뜸", worksite.plain_snap(DATA, 78, WS) == "")

print("7. 커밋에 틀 쓰임")
R = W + "/repo2"
git_repo(R)
subprocess.run(["git", "-C", R, "-c", "user.name=t", "-c", "user.email=t@t", "commit", "-q", "--allow-empty", "-m", "init"], check=True)
siteopts.save_rules("가게", {"commit": "chore: {title}"})
open(R + "/x.txt", "w").write("1")
ok = worksite._commit_site({"dir": R}, j1, "파일 하나")
msg = subprocess.run(["git", "-C", R, "log", "-1", "--format=%s"], capture_output=True, text=True).stdout.strip()
check("커밋 첫 줄이 틀대로", ok and msg == "chore: 파일 하나", msg)
print("통과 %d, 실패 0" % ok_n)
