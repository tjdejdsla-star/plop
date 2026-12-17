"""plop 새 판 받기 시험(937). 바깥·launchctl·진짜 설치는 건드리지 않는다. python3 tests/update937_1211_test.py"""
import json, os, shutil, subprocess, sys, tempfile, time, types
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
T = tempfile.mkdtemp(prefix="upd937-")
APP = os.path.join(T, "root", "app")
os.makedirs(APP)
shutil.copy2(os.path.join(HERE, "selfupdate.py"), APP)
shutil.copy2(os.path.join(HERE, "oops.py"), APP) if os.path.exists(os.path.join(HERE, "oops.py")) else None
open(os.path.join(APP, "server.py"), "w").write('VERSION = "1.17.0"\n')
os.environ["HUB_DATA"] = os.path.join(T, "data")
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
sh = open(os.path.join(os.environ["HUB_DATA"], "updates", "run.sh"), encoding="utf-8").read()
check("스크립트: dmg 설치·실패하면 되돌림", "install.command" in sh and "PLOP_NO_OPEN=1" in sh and "tar xzf" in sh and "kickstart" in sh, sh)
check("앞 판 코드 남김", os.path.exists(os.path.join(os.environ["HUB_DATA"], "updates", "app-1.17.0.tgz")))
check("바꾸는 중", U._S["busy"] == "바꾸는 중")
U._S["busy"] = None
got.clear()
r = U.undo(st, popen=lambda argv, **k: got.append(argv))
check("되돌리기", r["to"] == "1.17.0" and got and "tar xzf" in open(got[0][1]).read())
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
src = open(os.path.join(HERE, "diag.py"), encoding="utf-8").read()
check("진단에 붙음", "selfupdate.problem(store)" in src and 'do == "plop_update"' in src)
check("plugins", '"selfupdate", "srv"' in open(os.path.join(HERE, "plugins.py"), encoding="utf-8").read())
print("통과 %d, 실패 %d" % (OK, len(BAD)))
sys.exit(1 if BAD else 0)
