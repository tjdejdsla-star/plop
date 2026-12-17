#!/usr/bin/env python3
"""새 앱 만들기 도구(newapp): 아이폰·맥·웹 틀과 아이콘. 빌드·시뮬레이터는 돌리지 않는다(BUILD=1 이면 맥 앱만 빌드해 화면까지 찍음).
  python3 tests/newapp_1217_test.py"""
import functools
import http.server
import json
import os
import subprocess
import sys
import tempfile
import threading

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SH = HERE + "/tools/newapp/newapp.sh"
tmp = tempfile.mkdtemp(prefix="newapp-")
env = dict(os.environ, NEWAPP_DRY="1", NEWAPP_CONFIG=tmp + "/c.env")
open(tmp + "/c.env", "w").write("APPS_DIR=%s\nBUNDLE_PREFIX=app.test\nTEAM=ABCDE12345\nWEB_DIR=\nWEB_URL=\n" % tmp)   # 이 Mac 에 정해 둔 진짜 자리를 덮는다
SVG = '<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024"><rect width="1024" height="1024" fill="#26f"/></svg>'
open(tmp + "/i.svg", "w").write(SVG)
bad = []


def run(*a):
    r = subprocess.run(["bash", SH, *a], env=env, capture_output=True, text=True)
    return r.returncode, r.stdout + r.stderr


def check(name, ok):
    print("  %s  %s" % ("통과" if ok else "실패", name))
    if not ok:
        bad.append(name)


for slug, flags in (("phone", []), ("desk", ["--mac"]), ("bar", ["--menubar"]), ("page", ["--web"])):
    rc, out = run("create", slug, '시험 "앱" & 하나', *flags)
    d = "%s/%s" % (tmp, slug)
    check(slug + " 틀", rc == 0 and os.path.exists(d + "/.newapp.json") and os.path.isdir(d + "/.git"))
    rc, out = run("icon", d, tmp + "/i.svg")
    check(slug + " 아이콘", rc == 0)
pj = {s: open("%s/%s/%s.xcodeproj/project.pbxproj" % (tmp, s, s.title()), encoding="utf-8").read() for s in ("phone", "desk", "bar")}
check("아이폰은 아이폰으로", "SDKROOT = iphoneos" in pj["phone"] and "MACOSX" not in pj["phone"])
check("맥은 맥으로", "SDKROOT = macosx" in pj["desk"] and "IPHONEOS" not in pj["desk"] and "LSUIElement" not in pj["desk"])
check("메뉴 막대 앱은 Dock 에 안 뜸", "INFOPLIST_KEY_LSUIElement = YES" in pj["bar"])
check("맥 아이콘 열 장", len([f for f in os.listdir(tmp + "/desk/Desk/Assets.xcassets/AppIcon.appiconset") if f.endswith(".png")]) == 10)
page = open(tmp + "/page/index.html", encoding="utf-8").read()
check("웹 이름은 안전하게", "&quot;앱&quot; &amp; 하나" in page and json.load(open(tmp + "/page/manifest.webmanifest"))["name"] == '시험 "앱" & 하나')
open(tmp + "/page/index.html", "w").write("내 것")
run("create", "page", "다시", "--web")
check("있는 파일은 덮어쓰지 않음", open(tmp + "/page/index.html").read() == "내 것")
check("정사각형 아닌 아이콘은 거절", (open(tmp + "/w.svg", "w").write(SVG.replace('height="1024"><rect', 'height="500"><rect')), run("icon", tmp + "/desk", tmp + "/w.svg"))[1][0] != 0)
check("웹 앱은 TestFlight 거절", run("testflight", tmp + "/page")[0] != 0)
# 주소로 올리기: 남에게 보여도 되는 파일만, 남의 자리는 안 덮고, 다시 올리면 바뀌고, 내리면 없어진다
check("올릴 곳이 없으면 거절", "WEB_DIR" in run("publish", tmp + "/page")[1])
web = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(type("Q", (http.server.SimpleHTTPRequestHandler,), {"log_message": lambda *a: None}), directory=tmp + "/web"))
threading.Thread(target=web.serve_forever, daemon=True).start()
open(tmp + "/c.env", "a").write("WEB_DIR=%s/web\nWEB_URL=http://127.0.0.1:%d\n" % (tmp, web.server_port))
env.pop("NEWAPP_DRY", None)
for f in ("secret.env", "note.md", ".hidden.html", "build/x.html"):
    os.makedirs(os.path.dirname(tmp + "/page/" + f), exist_ok=True)
    open(tmp + "/page/" + f, "w").write("x")
os.symlink("/etc/hosts", tmp + "/page/link.json")
rc, out = run("publish", tmp + "/page")
got = sorted(os.listdir(tmp + "/web/page")) if rc == 0 else []
check("주소로 올리기", rc == 0 and "/page/" in out and "index.html" in got and not {"secret.env", "note.md", ".hidden.html", "build", "link.json", ".git", ".newapp.json"} & set(got))
open(tmp + "/page/index.html", "w").write("새 판")
check("다시 올리면 새 판", run("publish", tmp + "/page")[0] == 0 and open(tmp + "/web/page/index.html").read() == "새 판")
open(tmp + "/page/index.html", "w").write("<a href='file:///Users/me/a'>")
check("이 Mac 자리가 든 글은 거절", run("publish", tmp + "/page")[0] != 0 and open(tmp + "/web/page/index.html").read() == "새 판")
open(tmp + "/web/page/.from", "w").write("/다른/앱")
check("남의 주소는 덮지 않음", run("publish", tmp + "/page")[0] != 0 and run("unpublish", tmp + "/page")[0] != 0)
open(tmp + "/web/page/.from", "w").write(tmp + "/page")
rc, out = run("unpublish", tmp + "/page")
check("내리기", rc == 0 and not os.path.exists(tmp + "/web/page"))
check("폰 앱은 주소로 못 올림", run("publish", tmp + "/phone")[0] != 0)
if os.environ.get("BUILD"):
    env["NEWAPP_CONFIG"] = ""
    rc, out = run("shot", tmp + "/bar")
    check("맥 앱 화면 찍기", rc == 0 and os.path.exists(tmp + "/bar/build/shots/모아보기.png"))
print("모두 통과" if not bad else "실패: " + ", ".join(bad))
sys.exit(1 if bad else 0)
