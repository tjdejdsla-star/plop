"""c3-1210: 내 기능 needs·plop 판 범위, COMPAT 꼬리표 목록."""
import json
import os
import subprocess
import sys
import tempfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, ROOT)
os.environ.setdefault("HUB_DATA", tempfile.mkdtemp(prefix="c3-"))
import addons

bad = []


def check(name, ok):
    print(("ok   " if ok else "FAIL ") + name)
    if not ok:
        bad.append(name)


v = addons.plop_version()
check("지금 판을 읽는다 (%s)" % v, bool(v) and v.count(".") >= 1)
check(">=1.17 맞음", addons.plop_fits(">=1.17", "1.17.0")[0])
check(">=1.18 안 맞음 + 까닭", addons.plop_fits(">=1.18", "1.17.0") == (False, "이 기능은 plop >=1.18 에서 돌아요(지금 1.17.0)."))
check("범위 >=1.17,<2", addons.plop_fits(">=1.17,<2", "1.17.0")[0] and not addons.plop_fits(">=1.17,<2", "2.0")[0])
check("맨 판 1.16 = 이상", addons.plop_fits("1.16", "1.17.0")[0])
try:
    addons.plop_fits("최신", "1.17.0")
    check("틀린 적는 법은 ValueError", False)
except ValueError:
    check("틀린 적는 법은 ValueError", True)

check("perms 없으면 읽기만", addons.needs_of({"perms": ["files.read", "calendar.read"]}) == "read")
check("파일 고치기는 write", addons.needs_of({"perms": ["files.write"]}) == "write")
check("명령은 run", addons.needs_of({"perms": ["files.read", "run"]}) == "run")
check("needs 를 perms 보다 낮게 적어도 높은 쪽", addons.needs_of({"needs": "read", "perms": ["github"]}) == "run")
check("needs 를 높게 적으면 그대로", addons.needs_of({"needs": "write", "perms": []}) == "write")

# 폴더에서 읽기: 안 맞는 판은 꺼진 채 까닭
base = tempfile.mkdtemp(prefix="c3a-")
os.makedirs(os.path.join(base, "future"))
json.dump({"name": "미래 기능", "plop": ">=9.0", "kind": "tool", "perms": ["run"]}, open(os.path.join(base, "future", "addon.json"), "w"))
os.makedirs(os.path.join(base, "now"))
json.dump({"name": "지금 기능", "plop": ">=1.0", "perms": ["files.write"]}, open(os.path.join(base, "now", "addon.json"), "w"))
f = addons._load_one(base, "future")
n = addons._load_one(base, "now")
check("안 맞는 판은 error·꺼짐", f.get("error", "").startswith("이 기능은 plop >=9.0") and f.get("on") is False)
check("맞는 판은 그대로", not n.get("error"))
s = addons.std(n)
check("표준 꼴에 needs·plop", s["needs"] == {"id": "write", "label": "만들고 고치기"} and s["plop"] == ">=1.0")
check("builtin newapp 은 run", addons.std(addons._load_one(os.path.join(ROOT, "addons_builtin"), "newapp"))["needs"]["id"] == "run")

out = subprocess.run([sys.executable, os.path.join(ROOT, "tools", "compat_list.py")], capture_output=True, text=True).stdout
check("COMPAT 목록 (%s)" % out.strip().split("\n")[-1], "COMPAT" in out and int(out.strip().split()[-1].rstrip("곳")) >= 5)

print("\n%d 실패" % len(bad) if bad else "\n모두 통과")
sys.exit(1 if bad else 0)
