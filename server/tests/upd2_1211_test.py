#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""upd2-1211(790): 새 판 확인 끄기·저절로 밤에 올리기·미리 보기 판·며칠 뒤에. 바깥에 안 나감(가짜 fetch·가짜 apply).
python3 tests/upd2_1211_test.py"""
import json, os, sys, tempfile, time
from _tools import check

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True


T = os.path.realpath(tempfile.mkdtemp(prefix="upd2-1211-"))
D = T + "/data"
os.makedirs(D)
os.environ.update(PLOP_DATA=D, PLOP_CONFIG=D + "/config.json", PLOP_UPDATE_LOOP="0", PLOP_UPDATE_NET="0")
json.dump({"ram_gate": False}, open(D + "/config.json", "w"))
import config  # noqa: E402
config.reload()
import store, selfupdate as su  # noqa: E402
st = store.Store(D + "/plop.db")
su._S["store"] = st
su.release = lambda: {"repo": "o/plop", "version": "1.17.0", "team": "ABCDE12345"}
su.current = lambda: "1.17.0"
NOW = time.mktime((2026, 12, 20, 3, 10, 0, 0, 0, -1))   # 새벽 3시 10분
calls = []


def rel(tag, pub, pre=False):
    return {"tag_name": "v" + tag, "body": "고친 것", "published_at": pub, "prerelease": pre, "draft": False,
            "assets": [{"name": "plop-%s.dmg" % tag, "browser_download_url": "https://x/plop-%s.dmg" % tag, "digest": "sha256:ab"}]}


def fetch(url):
    calls.append(url)
    if url.endswith("/releases?per_page=30"):
        return [rel("1.19.0-beta", "2026-12-19T00:00:00Z", True), rel("1.18.0", "2026-12-10T00:00:00Z")]
    return rel("1.18.0", "2026-12-10T00:00:00Z")


print("1. 설정")
check("기본은 확인 켬·밤에 저절로·안정판·2일 뒤", su.prefs(st) == {"check": True, "auto": "night", "channel": "stable", "delay_days": 2})
for bad in ({"auto": "now"}, {"channel": "nightly"}, {"check": "yes"}, {"delay_days": "x"}):
    try:
        su.set_prefs(st, bad)
        check("막혀야 함 %s" % bad, False)
    except ValueError:
        check("이상한 값 막음 %s" % list(bad)[0], True)
check("며칠은 0~30", su.set_prefs(st, {"delay_days": 99})["delay_days"] == 30)
su.set_prefs(st, {"delay_days": 2})

print("2. 확인 끄기·채널")
su.set_prefs(st, {"check": False})
su.check(st, fetch=fetch)
check("확인을 끄면 하루 확인을 쉼", calls == [])
s = su.check(st, force=True, fetch=fetch)
check("'확인'을 누르면 봄", len(calls) == 1 and s["latest"] == "1.18.0" and s["can"], s)
su.set_prefs(st, {"check": True, "channel": "beta"})
check("채널을 바꾸면 다시 보게 지움", not st.get("selfupdate:last"))
s = su.check(st, fetch=fetch)
check("미리 보기 판도 받음", s["latest"] == "1.19.0-beta" and calls[-1].endswith("per_page=30"), s)
su.set_prefs(st, {"channel": "stable"})
s = su.check(st, fetch=fetch)
check("안정판으로 돌아옴", s["latest"] == "1.18.0" and s["prefs"]["channel"] == "stable")

print("3. 저절로 밤에")
last = st.get("selfupdate:last")
check("나온 지 2일 지났으면 오늘 밤", su.auto_plan(st, last, now=NOW) == "오늘 밤 새벽에 저절로 올려요")
check("하루 전에 나왔으면 며칠 뒤", su.auto_plan(st, dict(last, published="2026-12-19T12:00:00Z"), now=NOW) == "2일 뒤 밤에 저절로 올려요")
su._busy_jobs = lambda store: 1
check("도는 일이 있으면 안 올림", su.auto_tick(st, now=NOW, apply_fn=lambda s: calls.append("apply")) is None and "apply" not in calls)
su._busy_jobs = lambda store: 0
check("낮에는 안 올림", su.auto_tick(st, now=NOW + 8 * 3600, apply_fn=lambda s: calls.append("apply")) is None)
su.set_prefs(st, {"auto": "ask"})
check("묻기만이면 안 올림", su.auto_tick(st, now=NOW, apply_fn=lambda s: calls.append("apply")) is None and su.auto_plan(st, last, now=NOW) is None)
su.set_prefs(st, {"auto": "night"})
check("새벽·일 없음·2일 지남이면 올림", su.auto_tick(st, now=NOW, apply_fn=lambda s: calls.append("apply")) == "1.18.0" and calls[-1] == "apply")
n = calls.count("apply")
check("한 판에 한 번만 해 봄", su.auto_tick(st, now=NOW + 3600, apply_fn=lambda s: calls.append("apply")) is None and calls.count("apply") == n)
check("해 본 뒤엔 계획 줄 없음", "auto" not in su.status(st))
st.set("selfupdate:auto_tried", None)
su.current = lambda: "1.18.0"   # 사람이 눌러 올린 뒤
os.makedirs(D + "/updates", exist_ok=True)
open(D + "/updates/app-1.17.0.tgz", "w").close()
su.undo(st, popen=lambda *a, **k: None)
su.current = lambda: "1.17.0"   # 되돌린 뒤
check("되돌린 판은 밤에 저절로 다시 올리지 않음", su.auto_tick(st, now=NOW, apply_fn=lambda s: calls.append("apply")) is None and "auto" not in su.status(st))
check("되돌렸어도 눌러서는 올릴 수 있음", su.status(st)["can"])

print("4. 미리 보기를 깐 사람 (firstuse-1222)")
check("판 차례: 미리 보기 9 < 10 < 정식", su._v("1.17.0-preview.9") < su._v("v1.17.0-preview.10") < su._v("1.17.0") < su._v("1.17.1-preview.1"))
su.current = lambda: "1.17.0-preview.8"
su.set_prefs(st, {"channel": "stable"})
PRE = [rel("1.17.0-preview.%d" % n, "2026-12-21T00:00:00Z", True) for n in (9, 8, 7, 10, 6)]   # GitHub 목록은 판 차례가 아닐 수 있음


def only_pre(url):
    if url.endswith("/releases/latest"):
        raise OSError("404")   # 정식 판이 아직 없음
    return PRE


r = su.check(st, force=True, fetch=only_pre)
check("정식 판이 없어도 가장 높은 미리 보기를 알림", r["can"] and r["latest"] == "1.17.0-preview.10", r)
PRE.append(rel("1.17.0", "2026-12-25T00:00:00Z"))
check("정식 판이 나오면 정식 판으로", su.check(st, force=True, fetch=only_pre)["latest"] == "1.17.0")
su.current = lambda: "1.17.0"
check("정식 판에게 앞선 미리 보기를 권하지 않음", not su.status(st)["can"])

print("\n통과 %d개" % check.n)
