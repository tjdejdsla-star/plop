#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""watchadd-1217: 지켜볼 서버를 말·화면으로 더하고 빼기, 비면 줄 숨김, Mac 에서 도는 서버 찾기.
임시 폴더·가짜 포트만 쓴다:  python3 tests/watchadd_1217_test.py"""
from __future__ import annotations
import json, os, sys, tempfile

os.environ.setdefault("HUB_RAM_GATE", "0")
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


T = os.path.realpath(tempfile.mkdtemp(prefix="watchadd1217-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_ADDONS="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work")
CONF = {"report_gate": {"off": True}, "next_actions": {"off": True},
        "controls": [{"id": "lmstudio", "label": "LM Studio", "check": {"http": "http://127.0.0.1:1234/v1/models"}}]}
json.dump(CONF, open(T + "/data/config.json", "w"), ensure_ascii=False)
import config  # noqa: E402
config.reload()
import store, signals  # noqa: E402

st = store.Store(T + "/data/hub.db")
signals.ensure(st)
import dispatch  # noqa: E402
dispatch.ensure(st) if hasattr(dispatch, "ensure") else None
signals._S["store"] = st
HOME = os.path.expanduser("~")
ROWS = [{"port": 8711, "pid": 11, "proc": "Python", "url": "http://localhost:8711"},
        {"port": 4000, "pid": 12, "proc": "node", "url": "http://localhost:4000"},
        {"port": 5000, "pid": 13, "proc": "ControlCe", "url": "http://localhost:5000"},
        {"port": 6000, "pid": 14, "proc": "node", "url": "http://localhost:6000", "mine": True, "job": 3},
        {"port": 5432, "pid": 15, "proc": "postgres", "url": "http://localhost:5432"},
        {"port": 7000, "pid": 16, "proc": "AirPlayRe", "url": "http://localhost:7000"},
        {"port": 8100, "pid": 17, "proc": "Python", "url": "http://localhost:8100"},
        {"port": 8200, "pid": 18, "proc": "Python", "url": "http://localhost:8200"},
        {"port": 8300, "pid": 19, "proc": "Bionic", "url": "http://localhost:8300"}]
CWD = {11: HOME + "/Work/diary/server", 12: HOME + "/Work/blog", 13: "/", 14: HOME + "/x", 15: "/usr/local/var", 16: "/", 17: HOME,
       18: HOME + "/Work/_AI/tmp/fake-macask", 19: "/Applications/Bionic.app/Contents"}
FAKE = dict(listen=lambda: ROWS, cwd=lambda pid: CWD.get(pid, ""), probe=lambda u: ":5432" not in u)
srow = lambda: next(x for x in signals.listing(st)["sources"] if x["id"] == "server")

print("1. 지켜볼 것이 없으면 줄을 숨김")
check("처음엔 지켜보는 서버 없음", signals.server_items(st) == [])
check("서버 줄에 empty 표시", srow()["empty"] is True, srow())

print("2. Mac 에서 도는 서버 찾기")
f = signals.found(st, wait=True, fresh=True, **FAKE)
names = {r["label"]: r["port"] for r in f}
check("diary/server 는 diary 로", names.get("diary") == 8711, f)
check("blog 폴더 이름", names.get("blog") == 4000, f)
check("시스템·plop 일·HTTP 아닌 것은 뺌", not ({5000, 6000, 5432} & set(names.values())), f)
check("홈 밖·홈 자체(이름 없는 파이썬)·임시·시험 폴더·앱 꾸러미는 뺌", not ({7000, 8100, 8200, 8300} & set(names.values())), f)
L = signals.listing(st)
check("목록에 found 와 offer", L.get("offer") is True and len(L.get("found") or []) == 2, L.get("found"))

print("3. 말로 더하기")
r = signals.words(st, "Diary 멈추면 알려 줘", **FAKE)
check("Diary 를 찾아 더함", r and r["did"] == "add" and "Diary" in r["say"], r)
it = signals.server_items(st)
check("주소는 찾은 포트", any(x["url"] == "http://127.0.0.1:8711" for x in it), it)
check("서버 줄이 이제 보임", srow()["empty"] is False)
check("이미 지키는 것은 found 에서 빠짐", 8711 not in {x["port"] for x in signals.found(st, wait=False)})
r = signals.words(st, "diary 서버가 꺼지면 알려줘", **FAKE)
check("같은 것 다시 말하면 이미 지켜봄", r and r["did"] == "have", r)
r = signals.words(st, "plop, 내 블로그 서버가 죽으면 바로 알려줘", **FAKE)
check("블로그 → blog 폴더는 못 맞추면 주소 물음 또는 더함", r and r["did"] in ("add", "ask"), r)
r = signals.words(st, "blog 꺼지면 알려 줘", **FAKE)
check("blog 더함", r and r["did"] == "add", r)
r = signals.words(st, "가게 http://shop.example.com 멈추면 알려 줘", **FAKE)
check("주소를 함께 말하면 그대로 더함", r and r["did"] == "add" and any(x.get("url") == "http://shop.example.com" for x in signals.server_items(st)), r)
check("이름은 가게", any(x["label"] == "가게" for x in signals.server_items(st)))
r = signals.words(st, "9100번 포트 꺼지면 알려 줘", **FAKE)
check("포트 번호만 말해도 더함", r and r["did"] == "add" and any(x.get("url") == "http://127.0.0.1:9100" for x in signals.server_items(st)), r)
r = signals.words(st, "모르는거 멈추면 알려 줘", **FAKE)
check("못 찾으면 주소를 물음", r and r["did"] == "ask" and "주소" in r["say"], r)
check("뜻이 약한 '지켜봐'는 못 찾으면 넘김", signals.words(st, "이 일 잘 되는지 지켜봐 줘", **FAKE) is None)
check("상관없는 말은 넘김", signals.words(st, "내일 날씨 알려 줘", **FAKE) is None)
r = signals.words(st, "LM Studio 꺼지면 알려 줘", **FAKE)
check("서비스 목록에 있으면 '꺼지면 알림'을 켬", r and r["did"] == "add" and "lmstudio" in (st.get("watch_controls") or []), r)

print("4. 빼기·되돌리기")
r = signals.words(st, "Diary 그만 지켜봐", **FAKE)
check("말로 뺌", r and r["did"] == "remove" and r["item"]["url"] == "http://127.0.0.1:8711", r)
check("목록에서 빠짐", not any(x.get("url") == "http://127.0.0.1:8711" for x in signals.server_items(st)))
g = signals.add_server(st, r["item"]["label"], r["item"]["url"])
check("같은 값으로 다시 더하면 되돌림", g["new"] and any(x.get("url") == "http://127.0.0.1:8711" for x in signals.server_items(st)), g)
gone = signals.remove_server(st, "ctl:lmstudio")
check("서비스 항목 빼면 꺼지면 알림도 끔", gone and "lmstudio" not in (st.get("watch_controls") or []), gone)
check("없는 것 빼기는 None", signals.remove_server(st, "nope") is None)
try:
    signals.add_server(st, "x", "file:///etc/passwd")
    bad = False
except ValueError:
    bad = True
check("http(s) 가 아닌 주소는 거절", bad)

print("5. 설정 파일에 적힌 것(설정 파일에 미리 적어 둔 경우)")
CONF["signals"] = {"server": {"targets": [{"id": "diary", "label": "Diary", "url": "http://127.0.0.1:8711"}]}}
json.dump(CONF, open(T + "/data/config.json", "w"), ensure_ascii=False)
config.reload()
items = signals.server_items(st)
check("같은 주소는 한 번만", sum(1 for x in items if str(x.get("url") or "").rstrip("/") == "http://127.0.0.1:8711") == 1, items)
check("설정 파일의 것이 앞에 섬", any(x["id"] == "diary" for x in items))
signals.remove_server(st, "diary")
check("빼면 같은 주소는 모두 빠짐(설정 파일 것은 숨김)", not any(str(x.get("url") or "").rstrip("/") == "http://127.0.0.1:8711" for x in signals.server_items(st)))
g = signals.add_server(st, "Diary", "http://127.0.0.1:8711")
check("다시 더하면 숨김만 풂", g["id"] == "diary" and any(x["id"] == "diary" for x in signals.server_items(st)), g)

print("6. 작성칸에서")


class W:
    def __init__(self):
        self.got = []

    def capture(self, text, src, mode="auto", want=None, att="", **kw):
        self.got.append(text)
        return {"parts": [1]}


w = W()
signals.wrap_capture(st, w)
signals._F.update(at=signals._now())   # 찾기는 기억해 둔 것 쓰기
out = w.capture("blog 그만 지켜봐", "hub")
check("빼는 말은 일로 안 넘기고 한 줄 답", out.get("watch") == "remove" and not w.got, out)
out = w.capture("회의록 정리해 줘", "hub")
check("다른 말은 그대로 넘김", w.got == ["회의록 정리해 줘"], out)
out = w.capture("Diary 멈추면 알려 줘", "schedule")
check("예약에서 온 말은 건드리지 않음", w.got[-1] == "Diary 멈추면 알려 줘")

out = w.capture("집 공유기 http://192.168.0.1 멈추면 알려 줘", "hub")
check("작성칸(바깥 통로 포함)에선 Mac 밖 주소를 더하지 않음", out.get("watch") == "ask" and not any("192.168" in str(x.get("url")) for x in signals.server_items(st)), out)
out = w.capture("9300번 포트 꺼지면 알려 줘", "hub")
check("작성칸에서도 이 Mac 주소는 더함", out.get("watch") == "add", out)

print("7. 서버 꺼짐 확인은 그대로")
signals._S["down"].clear()
seen = []
c = signals.conf(st)[0]["server"]
for _ in range(2):
    signals.tick_server(st, c, ok=lambda u: False)
check("두 번 잇달아 꺼지면 줄을 엶(사용자가 더한 것도)", st.q("SELECT COUNT(*) c FROM signals WHERE source='server'")[0]["c"] >= 1)

print("\n%d개 통과" % ok_n)
