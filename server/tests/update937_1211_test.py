"""plop 새 판 받기 시험(937). 바깥·launchctl·진짜 설치는 건드리지 않는다. python3 tests/update937_1211_test.py"""
import json, os, re, shutil, subprocess, sys, tempfile, time, types
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
T = tempfile.mkdtemp(prefix="upd937-")
APP = os.path.join(T, "root", "app")
os.makedirs(APP)
shutil.copy2(os.path.join(HERE, "selfupdate.py"), APP)
shutil.copy2(os.path.join(HERE, "oops.py"), APP) if os.path.exists(os.path.join(HERE, "oops.py")) else None
open(os.path.join(APP, "server.py"), "w").write('VERSION = "1.17.0"\n')
os.environ["PLOP_DATA"] = os.path.join(T, "data")
sys.path.insert(0, APP)
sys.path.insert(1, HERE)
import selfupdate as U  # noqa
OK, BAD = 0, []
def check(n, c, i=""):
    global OK
    if c: OK += 1
    else: BAD.append(n); print("실패:", n, i)
class St:
    def __init__(s): s.kv = {}; s.n = 0
    def get(s, k, d=None): return s.kv.get(k, d)
    def set(s, k, v): s.kv[k] = v
    def changed(s): s.n += 1
st = St()
check("개발 판은 꺼짐", U.status(st)["can"] is False and "원본" in U.status(st)["say"] and U.problem(st) is None)
called = []
U.check(st, force=True, fetch=lambda u: called.append(u) or {})
check("개발 판은 바깥 안 봄", called == [])
json.dump({"repo": "me/plop", "version": "1.17.0", "team": "ABCDE12345"}, open(os.path.join(APP, "release.json"), "w"))
rel = {"tag_name": "v1.18.0", "body": "고친 것", "assets": [{"name": "plop-1.18.0.dmg", "browser_download_url": "https://x/plop-1.18.0.dmg", "digest": ""}]}
s = U.check(st, force=True, fetch=lambda u: called.append(u) or rel)
check("릴리스 주소", called[-1] == "https://api.github.com/repos/me/plop/releases/latest", called)
check("새 판 있음", s["can"] and s["latest"] == "1.18.0" and s["say"] == "plop 새 판이 있어요" and s["notes"] == "고친 것", s)
p = U.problem(st)
check("문제 줄", p and p["id"] == "update:plop" and p["detail"] == "1.17.0 → 1.18.0" and p["action"]["do"] == "plop_update", p)
U.check(st, force=False, fetch=lambda u: called.append(u) or rel)
check("하루 한 번", len(called) == 1, called)
rel2 = dict(rel, tag_name="v1.16.0", assets=[{"name": "plop-1.16.0.dmg", "browser_download_url": "u"}])
s = U.check(st, force=True, fetch=lambda u: rel2)
check("옛 판이면 없음", not s["can"] and s["say"] == "지금이 새 판이에요", s)
s = U.check(st, force=True, fetch=lambda u: (_ for _ in ()).throw(OSError("x")))
check("못 보면 앞 값 유지", st.kv["selfupdate:last"].get("error") == "OSError", st.kv)
# verify
dmg = os.path.join(T, "a.dmg"); open(dmg, "wb").write(b"abc")
U._team = lambda p: "ABCDE12345"   # codesign 대신
ok, why = U.verify(dmg, "sha256:" + "0" * 64, "ABCDE12345", run=lambda *a, **k: types.SimpleNamespace(returncode=0))
check("digest 다르면 거절", not ok and "달라" in why)
ok, why = U.verify(dmg, "sha256:" + U._sha256(dmg), "ABCDE12345", run=lambda *a, **k: types.SimpleNamespace(returncode=3))
check("공증 아니면 거절", not ok and "공증" in why)
ok, why = U.verify(dmg, "", "ABCDE12345", run=lambda *a, **k: types.SimpleNamespace(returncode=0))
check("확인 값 없으면 거절(12-17 점검)", not ok and "확인 값" in why)
ok, why = U.verify(dmg, "sha256:" + U._sha256(dmg), "", run=lambda *a, **k: types.SimpleNamespace(returncode=0))
check("팀 안 정했으면 거절(12-17 점검)", not ok and "팀" in why)
ok, why = U.verify(dmg, "sha256:" + U._sha256(dmg), "ABCDE12345", run=lambda *a, **k: types.SimpleNamespace(returncode=0))
check("확인 값·공증·팀이 맞으면 받음", ok, why)
# apply: 받기→확인→코드 남기기→떨어진 스크립트
import hashlib
st.kv["selfupdate:last"] = {"at": time.time(), "latest": "1.18.0", "url": "https://x/plop-1.18.0.dmg", "digest": "sha256:" + hashlib.sha256(b"dmg").hexdigest()}
json.dump({"repo": "me/plop", "version": "1.17.0", "team": "ABCDE12345"}, open(os.path.join(APP, "release.json"), "w"))
got = []
U.apply(st, fetch_file=lambda u, p: open(p, "wb").write(b"dmg"), run=lambda *a, **k: types.SimpleNamespace(returncode=0),
        popen=lambda argv, **k: got.append(argv))
for _ in range(50):
    if got: break
    time.sleep(0.1)
check("떨어진 스크립트로 설치", got and got[0][0] == "/bin/bash" and got[0][1].endswith("run.sh"), got)
sh = open(os.path.join(os.environ["PLOP_DATA"], "updates", "run.sh"), encoding="utf-8").read()
check("스크립트: dmg 설치·실패하면 되돌림", "install.command" in sh and "PLOP_NO_OPEN=1" in sh and "tar xzf" in sh and "kickstart" in sh, sh)
check("앞 판 코드 남김", os.path.exists(os.path.join(os.environ["PLOP_DATA"], "updates", "app-1.17.0.tgz")))
check("바꾸는 중", U._S["busy"] == "바꾸는 중")
U._S["busy"] = None
# runtime-1222: 받은 dmg 의 설치하기가 멈추면 까닭이 보이고, 쓰던 plop 이 살아 있으면 남긴 코드를 풀지 않는다. hdiutil·curl 은 흉내
if shutil.which("bash"):
    BIN, UPD = os.path.join(T, "bin"), os.path.join(os.environ["PLOP_DATA"], "updates")
    os.makedirs(BIN)
    fake = "\n".join(["#!/bin/bash", 'if [ "$1" = attach ]; then R="$5/plop.app/Contents/Resources"; mkdir -p "$R"',
                      'printf "echo 설치를 멈췄어요.; echo @plop fail space; exit 1" > "$R/install.command"; fi'])
    for name, body in (("hdiutil", fake), ("curl", "#!/bin/bash\nexit ${CURL_RC:-0}"), ("tar", "#!/bin/bash\ntouch '%s/untar'" % T), ("launchctl", "#!/bin/bash")):
        with open(os.path.join(BIN, name), "w") as f:
            f.write(body + "\n")
        os.chmod(os.path.join(BIN, name), 0o755)
    play = re.sub(r"/usr/bin/(hdiutil|curl|tar)|/bin/(launchctl)", lambda m: "'%s/%s'" % (BIN, m.group(1) or m.group(2)), sh).replace("sleep 1", ":")
    subprocess.run(["bash", "-c", play], capture_output=True, env=dict(os.environ, CURL_RC="0"))
    s = U.status(st)
    check("멈춘 까닭이 보인다", s["can"] and s["say"] == "새 판으로 바꾸지 못했어요" and s["fail"] == "저장 공간이 모자라요", s)
    p = U.problem(st)
    check("문제 줄: 까닭과 다시 하기", p["detail"] == "저장 공간이 모자라요" and p["action"] == {"do": "plop_update", "label": "다시 하기"}, p)
    check("쓰던 plop 이 살아 있으면 그대로 둔다", not os.path.exists(os.path.join(T, "untar")))
    subprocess.run(["bash", "-c", play], capture_output=True, env=dict(os.environ, CURL_RC="7"))
    check("안 켜졌을 때만 남긴 코드를 푼다", os.path.exists(os.path.join(T, "untar")))
    os.remove(os.path.join(UPD, "failed"))
    check("까닭이 없으면 여느 새 판 알림", U.status(st)["say"] == "plop 새 판이 있어요" and "fail" not in U.status(st), U.status(st))
got.clear()
r = U.undo(st, popen=lambda argv, **k: got.append(argv))
check("되돌리기", r["to"] == "1.17.0" and got and "tar xzf" in open(got[0][1]).read())
check("되돌리기: 앞 판의 등록 파일이 없으면 다시 켜기만", "kickstart" in open(got[0][1]).read() and "bootstrap" not in open(got[0][1]).read())
was = os.path.join(os.environ["PLOP_DATA"], "updates", "server-1.17.0.plist")
open(was, "w").close()
got.clear()
U.undo(st, popen=lambda argv, **k: got.append(argv))
back = open(got[0][1], encoding="utf-8").read()
check("되돌리기: 앞 판의 등록 파일이 있으면 그것으로 켠다", was in back and "bootout" in back and "bootstrap" in back and "kickstart" not in back, back)
check("되돌리기: Mac 앱을 되돌리는 일은 지금 파이썬으로", back.splitlines()[3].startswith("'%s' " % sys.executable), back)
os.remove(was)
check("status undo", U.status(st).get("undo") == "1.17.0")
# 실패: 공증 거절이면 스크립트 없음, 실패 기록
U._S["busy"] = None
got.clear()
U.apply(st, fetch_file=lambda u, p: open(p, "wb").write(b"dmg"), run=lambda *a, **k: types.SimpleNamespace(returncode=1),
        popen=lambda argv, **k: got.append(argv))
for _ in range(50):
    if "selfupdate:fail" in st.kv: break
    time.sleep(0.1)
check("공증 거절이면 안 바꿈", not got and "공증" in st.kv.get("selfupdate:fail", {}).get("why", ""), st.kv.get("selfupdate:fail"))
# 지우기(welcome-1222): 받아서 깐 plop 만, 밖에 복사한 스크립트로, 한 번만. 스크립트는 흉내
got.clear()
try:
    U.remove(True, popen=lambda *a, **k: got.append(a)); no = ""
except ValueError as e:
    no = str(e)
check("지우기 스크립트가 없으면(원본에서 도는 plop) 거절", U.status(st)["remove"] is False and "원본" in no and not got, no)
os.makedirs(os.path.dirname(U.UNINSTALL))
with open(U.UNINSTALL, "w") as f:
    f.write('env | grep ^PLOP_ | sort > "%s/removed"; echo "$0" >> "%s/removed"\n' % (T, T))
check("받아서 깐 plop 은 지울 수 있다", U.status(st)["remove"] is True)
U._S["busy"] = "받는 중"
try:
    U.remove(True, popen=lambda *a, **k: got.append(a)); no = ""
except ValueError as e:
    no = str(e)
U._S["busy"] = None
check("새 판으로 바꾸는 중이면 거절", "바꾸는 중" in no and not got, no)
for keep in (True, False):
    start = lambda argv, **k: got.append(argv) or subprocess.Popen([argv[0], argv[1], argv[2].replace("sleep 1", "sleep 0.2")] + argv[3:], **k)
    got.clear()
    U.remove(keep, popen=start), U.remove(keep, popen=start)
    U._S["remove"].wait(20)
    said = open(os.path.join(T, "removed")).read().split("\n")
    drop = "0" if keep else "1"
    check("지우기: 자료 %s" % ("남김" if keep else "까지"), {"PLOP_DEL_DATA=" + drop, "PLOP_DEL_KEYS=" + drop, "PLOP_ROOT=" + os.path.join(T, "root")} <= set(said), said)
    check("지우기: 두 번 눌러도 한 번", len(got) == 1, got)
    check("지우기: 옮겨질 폴더 밖에서 돌고 뒤를 치운다", not said[-2].startswith(T + "/root") and not os.path.exists(os.path.dirname(said[-2])), said)
src = open(os.path.join(HERE, "diag.py"), encoding="utf-8").read()
check("진단에 붙음", "selfupdate.problem(store)" in src and 'do == "plop_update"' in src)
check("plugins", '"selfupdate", "srv"' in open(os.path.join(HERE, "plugins.py"), encoding="utf-8").read())
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
