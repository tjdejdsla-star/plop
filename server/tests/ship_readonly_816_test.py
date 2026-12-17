#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-816: 화면만 찍거나 조사만 한 일에는 '올리기'·'넣기' 단추가 붙지 않는다. python3 tests/ship_readonly_816_test.py
일 #801 '배포판 전체 화면 캡처해 보여주기'는 앱 폴더에서 `cd hub-ios && git log`, CLAUDE.md 읽기만 했다.
같은 때 다른 일(서랍 끝 저항 넣기)이 앱을 고치자 appupdate 가 이 일도 앱을 고친 것으로 잡아
'새 판' 카드에 제목이 들어가고, 결과 화면 맨 앞에 '아이폰·맥에 넣기' 단추가 떴다.
결과 글의 검토 '안 됨', '못 한 것' 문구는 올리기 판정(roundlog.unshipped_text)에 걸리지 않았다."""
import json, os, sys, tempfile, time
tmp = os.path.realpath(tempfile.mkdtemp(prefix="ship816-"))
os.environ["HOME"] = tmp
os.environ["TMPDIR"] = "/nonexistent-ship816"   # 시험 HOME 이 임시 폴더 안이라, 모든 경로가 '임시 자리'로 읽히지 않게
os.environ["HUB_DATA"] = os.path.join(tmp, "conf")
os.makedirs(os.environ["HUB_DATA"])
with open(os.path.join(os.environ["HUB_DATA"], "config.json"), "w") as f:
    json.dump({"work_dir": "~/Work"}, f)
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from store import Store
import appupdate as A
import roundlog

ok_n = 0
def check(name, cond, got=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or got is None else "  ← %r" % (got,)), flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


class W:
    def is_fix(self, j):
        return False


ios = os.path.join(tmp, "Work/_AI작업실/projects/hub-ios")
for d in ("Hub", "HubMac", "AppShared"):
    os.makedirs(os.path.join(ios, d))
T = [{"key": "plop-iphone", "name": "plop 아이폰 앱", "dirs": [ios + "/Hub", ios + "/AppShared"], "cmd": ["/bin/true"], "result": "", "ok": ""},
     {"key": "plop-mac", "name": "plop 맥 앱", "dirs": [ios + "/HubMac", ios + "/AppShared"], "cmd": ["/bin/true"], "result": "", "ok": ""}]
s = Store(os.path.join(tmp, "data", "hub.db"))
up = A.Updater(s, W(), targets=T, wait=600)
proj = os.path.join(tmp, ".claude/projects/-Users-x-Work")
os.makedirs(proj)


def job(title, calls, sid):
    t0 = time.time() - 30
    jid = s.x("INSERT INTO jobs(title,status,created,started,session_id) VALUES(?,?,?,?,?)", (title, "done", t0, t0, sid))
    with open(os.path.join(proj, sid + ".jsonl"), "w") as f:
        for name, inp in calls:
            f.write(json.dumps({"message": {"content": [{"type": "tool_use", "name": name, "input": inp}]}}, ensure_ascii=False) + "\n")
    return jid


def other_session_edits():   # 같은 때 다른 일이 앱 원본을 고침
    with open(os.path.join(ios, "AppShared", "Drawer.swift"), "w") as f:
        f.write(str(time.time()))


def pending():
    return {k: v["jobs"] for k, v in (up.st().get("pending") or {}).items()}


print("1. 화면만 찍은 일(#801 모양): 앱 폴더를 읽기만 함 → 넣기 카드에 들지 않음")
cap = job("배포판 전체 화면 캡처해 보여주기", [
    ("Read", {"file_path": ios + "/CLAUDE.md"}),
    ("Bash", {"command": "cd ~/Work/_AI작업실/projects/hub-ios && git log --oneline -8 && git branch --show-current && git status --short | head; "
                         "grep -rn \"CURRENT_PROJECT_VERSION\\|MARKETING_VERSION\" Config/*.xcconfig 2>/dev/null | head; ls tools docs"}),
    ("Bash", {"command": "ls -d ~/Applications/plop.app 2>/dev/null; for a in ~/Applications/plop.app; do [ -d \"$a\" ] && "
                         "/usr/libexec/PlistBuddy -c \"Print CFBundleVersion\" \"$a/Contents/Info.plist\"; done; ls ~/Work/_AI작업실/projects/hub-ios"}),
    ("Grep", {"pattern": "debugPage", "path": ios + "/AppShared"}),
    ("Bash", {"command": "cd ~/Work/_AI작업실/tmp/plop-802/src && xcodebuild -project Hub.xcodeproj -scheme HubMac build"}),
    ("Write", {"file_path": tmp + "/Work/_AI작업실/drafts/플롭-802-화면.html", "content": "x"}),
], "sid-capture-0801")
other_session_edits()
check("예전 판정(읽기 포함)은 이 일을 앱 고침으로 잡았음", up.affected(s.job(cap)) == ["plop-iphone", "plop-mac"])
up.job_done(cap)
check("이제 넣기 대기에 이 일 제목이 없음", not any("배포판 전체 화면 캡처해 보여주기" in v for v in pending().values()))

print("2. 검토 '안 됨'·'못 한 것' 문구가 있어도 올리기 문구 판정은 아님")
rep = {"head": "배포판 맥 15장·아이폰 18장 데모 화면을 다시 정리했어요.",
       "missed": "직접 돌려 본 검토에서 아직 안 되는 것이 있어요 - 맥 '만든 것' 화면이 깨져 있어요."}
text = ("요약: 데모 화면을 다시 정리했어요.\n바뀐 것: 맥 11장 → 맥 15장\n근거: 맥에 깔린 판은 202612151954 그대로예요\n"
        "못 한 것: 맥 '만든 것' 화면은 깨져서 결과에서 뺐어요. 따로 하실 일은 없어요.\n"
        "검토: 직접 돌려 봄 · 고칠 것 남음 (기준 4개 중 통과 2, 안 됨 2)\n"
        "검토 확인: 안 됨 · 1. 탭 사진이 순서대로 있다 (만든 것 탭 사진이 없다.)\n"
        "못 한 것: 직접 돌려 본 검토에서 아직 안 되는 것이 있어요 - 맥 '만든 것' 화면이 깨져 있다.")
check("unshipped_text = False", roundlog.unshipped_text(rep, text) is False)

print("3. 앱을 실제로 고친 일은 그대로 넣기 카드에 듦")
fix = job("서랍 끝 저항 넣기", [("Read", {"file_path": ios + "/CLAUDE.md"}),
                                ("Edit", {"file_path": ios + "/AppShared/Drawer.swift", "old_string": "a", "new_string": "b"})], "sid-edit-0809")
other_session_edits()
up.job_done(fix)
p = pending()
check("아이폰·맥 넣기 대기에 듦", "서랍 끝 저항 넣기" in p.get("plop-iphone", []) and "서랍 끝 저항 넣기" in p.get("plop-mac", []))
sed = job("셸로 고친 일", [("Bash", {"command": "cd ~/Work/_AI작업실/projects/hub-ios && sed -i '' 's/a/b/' Hub/X.swift"})], "sid-sed-00001")
up.job_done(sed)
check("cd 뒤 sed -i 로 고친 일도 듦", "셸로 고친 일" in pending().get("plop-iphone", []))
red = job("넘김으로 쓴 일", [("Bash", {"command": "cd ~/Work/_AI작업실/projects/hub-ios && echo x > Hub/X.swift"})], "sid-redir-0001")
up.job_done(red)
check("cd 뒤 > 로 쓴 일도 듦", "넘김으로 쓴 일" in pending().get("plop-iphone", []))

print("4. 올리지 않은 변경이 있다고 쓴 결과는 올리기 단추 판정 그대로")
check("'운영에는 아직 올리지 않았어요' → True",
      roundlog.unshipped_text({"head": "고쳤어요. 운영에는 아직 올리지 않았어요."}, "요약: 고쳤어요\n바뀐 것: 가 → 나") is True)

print("5. 읽기만 하는 명령 가르기")
for c, want in [("cd ~/x && git log --oneline -3 | head", True),
                ("grep -rn \"a\\|b\" Config/*.xcconfig 2>/dev/null | head", True),
                ("S=~/x; ls $S 2>&1 | head", True),
                ("find . -name '*.swift' -delete", False),
                ("cd ~/x && git checkout -- Hub", False),
                ("cd ~/x && git branch -D old", False),
                ("cd ~/x && rsync -a ./ ~/y/", False),
                ("cat a > b", False),
                ("echo $(rm -rf x)", False),
                ("/usr/libexec/PlistBuddy -c 'Set :A 1' Info.plist", False),
                ("cd ~/x && python3 patch.py", False)]:
    check("%s → %s" % (c[:48], "읽기" if want else "쓸 수 있음"), A._read_only_cmd(c) is want)

print("6. 결과 화면 '올리기' 단추: 바꾼 기록이 없는 캡처 일에는 '안 올림' 문구가 있어도 없음 (검토 지적 1)")
import types
import dispatch as D, flow as F, talkreply as TR, nextact, shipgate as G
st = Store(os.path.join(tmp, "data2", "hub.db"))
D.ensure(st)
F.ensure(st)


class _W:
    def _talk_split(self, *a):
        pass


class _H:
    def r_job(self, qs, jid):
        return {"job": {}}

    def _result_file(self, p):
        return None


srv = types.SimpleNamespace(STORE=st, WORKER=_W(), H=_H, ROUTES=[(r"/jobs/(\d+)", "GET", _H.r_job)])
check("talkreply 붙이기", TR.install(srv) is True)
check("roundlog 붙이기", roundlog.install(srv) is True)


def done_job(raw, calls, sid):
    t0 = time.time() - 60
    jid = st.x("INSERT INTO jobs(raw,title,status,created,started,finished,session_id,engine) VALUES(?,?,?,?,?,?,?,?)",
               (raw, raw[:30], "done", t0, t0, time.time(), sid, "claude"))
    with open(os.path.join(proj, sid + ".jsonl"), "w") as f:
        for name, inp in calls:
            f.write(json.dumps({"message": {"content": [{"type": "tool_use", "name": name, "input": inp}]}}, ensure_ascii=False) + "\n")
    return jid


def buttons(jid, head, missed):
    text = "요약: %s\n바뀐 것: 맥 11장 → 맥 15장\n못 한 것: %s" % (head, missed)
    rep = {"head": head, "missed": missed}
    st.x("UPDATE jobs SET report=?, result_text=? WHERE id=?", (json.dumps(rep, ensure_ascii=False), text, jid))
    nx = nextact.for_done({"id": jid, "title": st.job(jid)["title"], "summary": head}, rep, {"cards": {}, "result_text": text})
    return [b["id"] for b in nx], rep, text


CAP_CALLS = [("Read", {"file_path": ios + "/CLAUDE.md"}),
             ("Bash", {"command": "cd ~/Work/_AI작업실/projects/hub-ios && git log --oneline -3"}),
             ("Bash", {"command": "cd ~/Work/_AI작업실/tmp/plop-802/src && xcodebuild -scheme HubMac build > ~/Work/_AI작업실/tmp/plop-802/b.log 2>&1; "
                                  "cd .. && mv mac/a.png old/a.png; rsync -a ./ ~/Work/_AI작업실/tmp/plop-802/x/"}),
             ("Bash", {"command": "cd $TMPDIR && cat > chk.mjs <<'EOF'\nrm -rf /\nEOF\nnode chk.mjs"}),
             ("Write", {"file_path": os.path.expanduser("~/Work/_AI작업실/drafts/플롭-802-화면.html"), "content": "x"}),
             ("Edit", {"file_path": os.path.expanduser("~/Work/_AI작업실/tmp/plop-802/src/HubMac/App.swift"), "old_string": "a", "new_string": "b"})]
PHRASES = ["배포 반영은 못 했어요", "운영 서버에는 아직 안 올렸어요", "앱은 고치지 않았고, 운영에는 올리지 않았어요"]
for i, ph in enumerate(PHRASES):
    jid = done_job("배포판 전체 화면 캡처해 보여주기", CAP_CALLS, "sid-cap-81600%d" % i)
    ids, rep, text = buttons(jid, "화면을 찍어 정리했어요.", ph)
    check("'%s': 문구만 보면 올리기로 읽힘(재현)" % ph, roundlog.unshipped_text(rep, text) is True)
    check("'%s': 바꾼 기록 없음" % ph, G.changed_anything(st, st.job(jid)) is False)
    check("'%s': 캡처 일 결과에 올리기 단추 없음" % ph, "ship" not in ids, ids)
    keep, G.nothing_to_ship = G.nothing_to_ship, (lambda *a: False)
    try:
        old_ids, _r, _t = buttons(jid, "화면을 찍어 정리했어요.", ph)
    finally:
        G.nothing_to_ship = keep
    check("'%s': (대조) 변경 기록을 안 보면 예전처럼 단추가 붙음" % ph, old_ids[:1] == ["ship"], old_ids)
    check("'%s': 줄 화면 확인 막힘도 없음" % ph, F._check_blocked(st, jid, [st.job(jid)], {}) is False)
    check("'%s': 올리기 카드 조건(명시 줄·올려 달라는 부탁) 없음" % ph, G.parse(text) is None and G.intent(st.job(jid)["raw"]) is None)

EDIT_CALLS = [("Edit", {"file_path": "/Users/someone/Projects/shop/host/a.js", "old_string": "a", "new_string": "b"})]
for i, ph in enumerate(PHRASES):
    jid = done_job("책장 글자 크기 고치기", EDIT_CALLS, "sid-edit-81600%d" % i)
    ids, rep, text = buttons(jid, "글자 크기를 고쳤어요.", ph)
    check("'%s': 앱·코드를 고친 일에는 올리기 단추 그대로" % ph, ids[:1] == ["ship"], ids)
jid = done_job("책장 고치기", [("Bash", {"command": "cd /Users/someone/Projects/shop && echo x > host/a.js"})], "sid-redir-816001")
check("저장소에 > 로 쓴 일도 바꾼 것", G.changed_anything(st, st.job(jid)) is True)
jid = done_job("책장 고치기", [("Bash", {"command": "cd /Users/someone/Projects/shop && git commit -am x"})], "sid-commit-81601")
check("git commit 한 일도 바꾼 것", G.changed_anything(st, st.job(jid)) is True)
jid = st.x("INSERT INTO jobs(raw,title,status,created,started,finished,engine) VALUES(?,?,?,?,?,?,?)",
           ("화면 찍기", "화면 찍기", "done", time.time() - 60, time.time() - 60, time.time(), "codex"))
ids, rep, text = buttons(jid, "화면을 찍었어요.", PHRASES[1])
check("기록이 없는 다른 AI 일은 예전처럼 단추 둠(모르면 막지 않음)", G.changed_anything(st, st.job(jid)) is None and ids[:1] == ["ship"], ids)

print("7. '배포판'·'배포된'은 올려 달라는 말이 아님 (검토 지적 2)")
for raw, want in [("배포판 전체 화면 캡처해 보여주기", None), ("지금 배포된 버전에서 데모 보여줘", None), ("배포본 화면 찍어 줘", None),
                  ("배포해 줘", "said"), ("이거 고쳐서 배포까지 해 줘", "said"), ("고친 거 배포하고 확인해", "said"), ("운영 서버에 반영해 줘", "said")]:
    check("%s → %s" % (raw, want), G.intent(raw) == want, G.intent(raw))

print("\n모두 통과: %d개" % ok_n)
