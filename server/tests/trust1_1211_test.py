#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""trust1-1211: 꾸러미 확인 값(963)·꾸러미 밖 기능 켤 때 경고 한 번(967). 임시 폴더만. python3 tests/trust1_1211_test.py"""
import json, os, shutil, sys, tempfile, time, types, importlib.util

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="trust1211-"))
D = T + "/data"
os.makedirs(D + "/addons")
os.environ.update(HUB_DATA=D, HUB_CONFIG=D + "/config.json", HUB_DIAG_NET="0", HUB_DIAG_LOOP="0")
json.dump({"ram_gate": False}, open(D + "/config.json", "w"))
import config  # noqa: E402
config.reload()
spec = importlib.util.spec_from_file_location("pack", os.path.join(HERE, "bundle", "pack.py"))
pack = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pack)

print("1. 확인 값(963)")
a = T + "/a"
os.makedirs(a + "/skills/x")
open(a + "/skills/x/SKILL.md", "w").write("쓰는 법")
s1 = pack.tree_sha(a)
open(a + "/.plop-source.json", "w").write("{}")
open(a + "/.DS_Store", "w").write("x")
check("출처 파일·.DS_Store 는 값에 안 들어감", pack.tree_sha(a) == s1)
open(a + "/skills/x/SKILL.md", "w").write("바뀐 쓰는 법")
check("내용이 바뀌면 값이 바뀜", pack.tree_sha(a) != s1)
check("목록 값: bundle.json 항목 sha256 이 먼저", pack.known_sha({"name": "zz", "sha256": "abc"}) == "abc")

# make 가 git 으로 받은 것을 목록 값과 맞추는지(가짜 git)
src = T + "/src"
os.makedirs(src + "/skills/hello")
open(src + "/skills/hello/SKILL.md", "w").write("hi")
open(src + "/LICENSE", "w").write("MIT")


def fake_git(url, paths, out):
    shutil.copytree(src, out)
    return "deadbeef" * 5


pack._git = fake_git
it = {"name": "hello", "kind": "skills", "ship": "get", "license": "MIT", "skills": ["hello"], "git": {"url": "https://github.com/x/y"},
      "source": "https://github.com/x/y"}
dst = D + "/bundle/hello"
os.makedirs(D + "/bundle")
how, ver = pack.make(it, dst)
src_json = json.load(open(dst + "/.plop-source.json"))
check("받은 폴더에 sha256 기록", src_json.get("sha256") == pack.tree_sha(dst), src_json)
good = src_json["sha256"]
it2 = dict(it, sha256="0" * 64)
try:
    pack.make(it2, D + "/bundle/hello2")
    check("목록 값과 다르면 받지 않음", False)
except RuntimeError as e:
    check("목록 값과 다르면 받지 않음", "확인 값과 달라요" in str(e) and not os.path.exists(D + "/bundle/hello2"), e)
it3 = dict(it, sha256=good)
pack.make(it3, D + "/bundle/hello3")
check("목록 값과 같으면 받음", os.path.isdir(D + "/bundle/hello3"))

print("2. 붙이기 전 확인(kit)")
import kit  # noqa: E402
kit.BUNDLE = T + "/nobundle"
os.makedirs(kit.BUNDLE + "/plugins")
shutil.copy2(os.path.join(HERE, "bundle", "pack.py"), kit.BUNDLE + "/pack.py")
os.makedirs(dst + "/.claude-plugin", exist_ok=True)
check(".claude-plugin 이 있어도 값은 받은 때 것", True)
# make 가 이미 plugin.json 을 만듦 → 받은 그대로면 붙음
d = kit.item_dir({"name": "hello"})
check("받은 그대로면 붙음", d == dst and "hello" not in kit.BAD, (d, kit.BAD))
time.sleep(0.05)
open(dst + "/skills/hello/SKILL.md", "w").write("누가 몰래 바꿈")
d = kit.item_dir({"name": "hello"})
check("달라지면 붙이지 않고 BAD 에 남김", d is None and "hello" in kit.BAD, (d, kit.BAD))
import diag  # noqa: E402
ps = diag.check_files(D)
check("diag 가 꾸러미 한 줄", any(p["id"] == "data:bundle:hello" for p in ps), ps)
open(dst + "/skills/hello/SKILL.md", "w").write("hi")
check("되돌리면 다시 붙음", kit.item_dir({"name": "hello"}) == dst and "hello" not in kit.BAD)
old = D + "/bundle/old"
os.makedirs(old + "/.claude-plugin")
open(old + "/.claude-plugin/plugin.json", "w").write("{}")
check("값을 모르는 옛 것은 그대로 붙음", kit.item_dir({"name": "old"}) == old)

print("3. 꾸러미 밖 기능 경고 한 번(967)")
import store, addons  # noqa: E402
st = store.Store(D + "/hub.db")
os.makedirs(D + "/addons/fetcher")
json.dump({"name": "남이 만든 가져오기", "fetch": {"argv": ["python3", "x.py"]}, "on": False}, open(D + "/addons/fetcher/addon.json", "w"), ensure_ascii=False)
os.makedirs(D + "/addons/plain")
json.dump({"name": "글만", "prompt": "정리해 줘", "on": False}, open(D + "/addons/plain/addon.json", "w"), ensure_ascii=False)
a1 = addons.get("fetcher")
check("명령 있는 사용자 기능은 outside", addons.outside(a1) and addons.public(st, a1)["outside"] is True)
check("글만 있는 기능은 아님", not addons.outside(addons.get("plain")))
out = addons.update(st, "fetcher", {"on": True})
check("처음 켤 때 경고 한 줄", out.get("warn") == addons.WARN_OUTSIDE and out["on"] is True, out)
addons.update(st, "fetcher", {"on": False})
out = addons.update(st, "fetcher", {"on": True})
check("두 번째부턴 경고 없음", "warn" not in out, out)
out = addons.update(st, "plain", {"on": True})
check("글만 있는 기능은 경고 없음", "warn" not in out, out)
print("통과 %d" % ok_n)
