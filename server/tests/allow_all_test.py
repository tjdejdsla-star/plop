#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""전부 허용 모드 시험 (2026-11-28): 켜면 일반 작업은 묻지 않고, 위험한 일은 그대로 묻거나 막고, 끄면 원래대로.  python3 tests/allow_all_test.py"""
import os, sys, tempfile
os.environ.setdefault("HUB_RAM_GATE", "0")
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub-allowall-"))
os.environ["HUB_DATA"] = tmp
os.environ.pop("HUB_CONFIG", None)
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import config, permissions as P  # noqa: E402

WORK = tmp + "/Work"
os.makedirs(WORK + "/작업실")
n = 0


def check(name, cond):
    global n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    n += 1


def how(cmd):
    cat, _ = P.classify("Bash", {"command": cmd}, WORK)
    return cat, P.mode(cat)


def save(d):
    config.save(P.patch(d))
    config.reload()


config.save(dict(config.get(), blocked_dirs=["mysite-host", "other-host"]))   # vault-1210: 운영 서버 이름은 설정에서
config.reload()
save({"modes": {"tools": "block"}})
before = dict(P.policy())
check("꺼져 있을 때 기본은 프로그램 실행을 처음 한 번 묻기", before["command"] == "remember" and not P.overview()["allow_all"])

save({"allow_all": True})
on = P.policy()
for c in P.EASY:
    if c != "tools":
        check("켜면 묻지 않음: " + c, on[c] == "allow")
check("금지로 둔 것은 켜도 금지", on["tools"] == "block")
check("오토에서도 plop 권한은 묻고 지우기는 금지 (perm-1210)", on["system"] == "ask" and on["delete"] == "block")
for c in ("press", "unclear", "send", "install", "outbox", "secret"):   # 검토 AI·안전선이 거른다
    check("오토는 검토 AI·안전선에 맡긴다: " + c, on[c] == "allow")
check("지우기는 켜도 금지", how("rm -rf ~/Work/수업")[1] == "block")
check("plain 명령은 켜면 바로", how("python3 tests/smoke.py")[1] == "allow")
check("설치는 오토에서 검토 AI 가 본다 (perm-1210)", how("brew install ffmpeg")[1] == "allow")
check("Claude 끄기는 늘 금지", P.mode("lifeline") == "block")
ov = P.overview()
check("화면에는 종류별 원래 설정이 보임", next(i for i in ov["items"] if i["id"] == "command")["mode"] == "remember")
check("화면에 켜짐과 계속 묻는 목록", ov["allow_all"] is True and any(k.startswith("지우기") for k in ov["allow_all_keeps"]) and "프로그램 실행" not in ov["allow_all_keeps"])

save({"allow_all": False})
check("끄면 원래대로", P.policy() == before)
try:
    P.patch({"allow_all": "yes"})
    check("틀린 값은 거절", False)
except ValueError:
    check("틀린 값은 거절", True)

# 모두 맡기기 (2026-11-29)
save({"allow_every": True})
ev = P.policy()
for c in ("send", "install", "secret", "servers", "press", "unclear", "outbox", "hub", "tweak", "command"):
    check("모두 맡기기면 묻지 않음: " + c, ev[c] == "allow")
check("욜로에서도 plop 권한·관리자 권한은 묻는다 (perm-1210)", ev["system"] == "ask")
check("모두 맡기기여도 금지로 둔 것은 금지", ev["tools"] == "block")
check("모두 맡기기여도 지우기는 금지", ev["delete"] == "block" and how("rm -rf ~/Work/수업")[1] == "block")
check("모두 맡기기여도 Claude 끄기는 금지", P.mode("lifeline") == "block")
check("설치도 바로", how("brew install ffmpeg")[1] == "allow")
ov = P.overview()
check("화면에 모두 맡기기 켜짐", ov["allow_every"] is True and ov["allow_all_keeps"] == P.EVERY_KEEPS)
check("안전선: 비밀 파일은 거절", P.every_stop("secret", "Read", {"file_path": "/x/.env"}) == P.EVERY_SECRET)
check("안전선: 운영 서버는 읽기만", P.every_stop("servers", "Read", {"file_path": "/x"}) is None and P.every_stop("servers", "Bash", {"command": "cat a.txt"}) is None
      and P.every_stop("servers", "Edit", {"file_path": "/x"}) == P.EVERY_SERVERS and P.every_stop("servers", "Bash", {"command": "launchctl kickstart x"}) == P.EVERY_SERVERS)
check("안전선: 다른 종류는 그냥 지나감", all(P.every_stop(c, "Bash", {"command": "x"}) is None for c in ("send", "install", "system", "hub", "press", "command")))
check("안전선: 글로 묻는 카드", P.every_stop_text("임시 폴더를 지워도 될까요") == P.EVERY_TEXT_MSG and P.every_stop_text("mysite-host 를 고쳐도 될까요")
      and P.every_stop_text("새 글꼴을 설치해도 될까요") is None)
save({"allow_every": False})
check("모두 맡기기를 끄면 원래대로", P.policy() == before and P.overview()["allow_every"] is False)
try:
    P.patch({"allow_every": 1})
    check("모두 맡기기 틀린 값은 거절", False)
except ValueError:
    check("모두 맡기기 틀린 값은 거절", True)
# 단계 (2026-11-30): 끔·일반 작업·대부분·전부
save({"allow_most": True, "allow_all": True})
mo = P.policy()
check("옛 '대부분'도 이제 오토 하나 (perm-1210)", mo == ev and P.allow_level() == "every" and P.overview()["level"] == "auto")
save({"allow_most": False, "allow_all": False})
for lv in ("off", "all", "most", "every"):
    save(P.patch({"allow_level": lv}))
    want = {"all": "every", "most": "every"}.get(lv, lv)   # perm-1210 옛 '일반 작업'·'대부분'·'전부'는 오토 하나로
    check("단계 고르기: " + lv, P.allow_level() == want and P.overview()["allow_level"] == want)
ov = P.overview()
check("단계 목록과 경고 글", [x["id"] for x in ov["allow_levels"]] == ["off", "all", "most", "every"] and all(x.get("warn") for x in ov["allow_levels"][2:]))
save(P.patch({"allow_every": False, "allow_all": True}))
check("옛 두 스위치로 고르면 오토로 (perm-1210)", P.allow_level() == "every" and P.overview()["level"] == "auto")
save(P.patch({"allow_level": "off"}))
check("끄면 원래대로", P.policy() == before)
try:
    P.patch({"allow_level": "max"})
    check("틀린 단계는 거절", False)
except ValueError:
    check("틀린 단계는 거절", True)
# 확인 수준 안 묻기 (2026-11-30)
save({"preset": "none"})
ov = P.overview()
check("안 묻기를 고르면 자동 허용도 전부", P.allow_level() == "every" and ov["preset"] == "none")
check("안 묻기 칸에 경고 글", any(x["id"] == "none" and x.get("warn") for x in ov["presets"]) and not any(x.get("warn") for x in ov["presets"] if x["id"] != "none"))
save({"preset": "normal"})
check("보통을 고르면 전부는 내려가고 보통으로", P.allow_level() in ("all", "off") and P.overview()["preset"] == "normal")
save({"allow_level": "every"})
check("자동 허용 전부를 고르면 확인 수준은 안 묻기로 보인다", P.overview()["preset"] == "none")
save({"allow_level": "off"})
print("모두 통과 (%d)" % n)
