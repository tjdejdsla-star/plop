#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""1.16 시안 고르기 시험: 만들기 부탁이면 시안 여러 개, 고르면 그 안으로 이어서 마무리, 다시 만들기, 글로 고르기.
가짜 Claude 로 돈다. python3 tests/v116_drafts_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub116-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=tmp + "/sessions", HUB_RAM_GATE="0", HUB_PROBE="0")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_FEEDBACK_MODE", None)
for d in (WORK + "/_AI작업실", tmp + "/data", tmp + "/sessions"):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "ram_max_wait_min": 0, "parallel": 1, "talk_route": False,
               "brief": {"on": False}}, f)   # polish-1210 brief-523(12-10) 시작 전 브리프 카드가 "카드 … 만들어 줘"를 답 기다림으로 세움 → 이 시험(시안)과 무관하니 끔
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_drafts.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
ok_n = 0


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


def call(path, body=None, raw=False):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            data = r.read()
            return r.status, (data if raw else json.loads(data))
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=30):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.25)
    return None


def state():
    return call("/state")[1]


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


def done_rows(jid):
    return [d for d in state()["done"] if d.get("id") == jid]


def job_of(text):
    st, r = call("/capture", {"text": text, "mode": "task"})
    assert st == 200, r
    jid = wait_for(lambda: next((j["id"] for j in state()["jobs"] if text[:6] in (j.get("full") or j.get("title") or "") or True), None) if False else None, 0.1)
    parts = r.get("parts") or []
    if parts:
        return parts[0]["id"]
    return wait_for(lambda: (call("/jobs/%d" % (max([j["id"] for j in state()["jobs"]] or [0])))[1] or {}).get("job", {}).get("id"))


def finished(jid, n_rows=1):
    return wait_for(lambda: job(jid)["status"] == "done" and len(done_rows(jid)) >= n_rows and done_rows(jid), 40)


def prompts():
    p = WORK + "/drafts-prompts.log"
    return [json.loads(l) for l in open(p)] if os.path.exists(p) else []


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:   # polish-1210 포트(8973)를 v113·v113_schedule 시험도 써서 잡혀 있으면 서버는 다음 포트로 켜진다 → 실제로 연 포트(data/port)로 묻는다
    BASE = "http://127.0.0.1:%d" % int(open(tmp + "/data/port").read().strip())
except (OSError, ValueError):
    pass
time.sleep(0.5)
try:
    print("1. 만들기 부탁은 기본으로 시안 3개")
    jid = job_of("전시 포스터 만들어 줘")
    rows = finished(jid)
    check("끝났다", rows)
    d = rows[0]
    dr = d.get("drafts")
    check("done[].drafts 에 시안 3개 A·B·C: %s" % (dr and [i["key"] for i in dr["items"]]), dr and [i["key"] for i in dr["items"]] == ["A", "B", "C"])
    check("시안마다 이름·한 줄·파일·작은 그림 주소", all(i["name"] and i.get("desc") and i["file"]["url"] == "/jobs/%d/draft/%s" % (jid, i["key"]) and i["file"]["kind"] == "html" and i["thumb"] for i in dr["items"]))
    check("state open, 고를 수 있음", dr["state"] == "open" and dr.get("live") is not False)
    check("끝난 일의 경로는 시안 A 파일", d["path"].endswith("시안A-안.html"))
    mine = [m for m in state()["mine"] if m.get("job") == jid and not m["done"]]
    check("내가 할 일에 '시안 고르기' 하나만 (AI 가 적은 것은 거둠): %s" % [m["title"] for m in mine], len(mine) == 1 and mine[0]["title"] == "시안 고르기" and mine[0].get("drafts") is True)
    check("일 지시문에 시안 안내가 붙었다", prompts()[-1]["guide"])
    st, body = call("/jobs/%d/draft/B" % jid, raw=True)
    check("시안 B 파일을 보낸다", st == 200 and "시안 B" in body.decode())
    st, _ = call("/jobs/%d/draft/Q" % jid, raw=True)
    check("없는 시안은 404", st == 404)

    print("2. B 를 고르면 같은 일이 그 안으로 이어서 마무리")
    st, r = call("/jobs/%d/pick" % jid, {"key": "b", "note": "글씨를 더 크게"})
    check("골랐다: %s" % r, st == 200 and r["picked"] == "B")
    st, r2 = call("/jobs/%d/pick" % jid, {"key": "A"})
    check("두 번 고르면 409", st == 409)
    check("할 일은 끝남으로", wait_for(lambda: all(m["done"] for m in state()["mine"] if m.get("job") == jid)))
    talk = state()["talk"]
    check("대화 기록에 'B안 … 으로 이어서 마무리' 한 줄", any("B안" in (t.get("text") or "") and (t.get("extra") or {}).get("trace", {}).get("act") == "pick" for t in talk))
    rows = finished(jid, 2)
    check("마무리 판이 끝남에 올랐다", rows and len(rows) == 2)
    p = prompts()[-1]
    check("마무리 지시에 [시안 고름], 시안 안내는 다시 붙지 않음", p["pick"] and not p["guide"])
    fin = next(x for x in rows if "최종" in (x.get("path") or ""))
    old = next(x for x in rows if x is not fin)
    check("마무리 판에 from_drafts B: %s" % fin.get("from_drafts"), (fin.get("from_drafts") or {}).get("key") == "B" and "drafts" not in fin)
    check("시안 판은 보기만 (state picked, live false)", old["drafts"]["state"] == "picked" and old["drafts"]["live"] is False and old["drafts"]["picked"] == "B")
    check("덧붙인 말이 지시에 갔다", "덧붙인 말 반영" in (fin.get("summary") or ""))

    print("3. 개수를 말하면 그 수, 모두 별로면 다시 만들기")
    jid2 = job_of("로고 시안 두 개 만들어 줘")
    rows = finished(jid2)
    dr = rows[0]["drafts"]
    check("시안 2개", [i["key"] for i in dr["items"]] == ["A", "B"])
    st, r = call("/jobs/%d/pick" % jid2, {"again": True, "note": "더 단순하게"})
    check("다시 만들기", st == 200 and r.get("again"))
    rows = finished(jid2, 2)
    p = prompts()[-1]
    check("다시 만들기 지시 [시안 다시]", p["again"] and not p["guide"])
    cur = next(x for x in rows if x.get("drafts") and x["drafts"]["state"] == "open")
    check("새 시안은 다른 글자 C·D: %s" % [i["key"] for i in cur["drafts"]["items"]], [i["key"] for i in cur["drafts"]["items"]] == ["C", "D"] and cur["drafts"]["round"] == 2)
    prev = next(x for x in rows if x is not cur)
    check("앞 판 끝남 줄에는 고를 시안이 없다(앞 판 파일은 그대로 볼 수 있음)", "drafts" not in prev or prev["drafts"].get("live") is False)
    st, _ = call("/jobs/%d/draft/A" % jid2, raw=True)
    check("앞 판 시안 A 도 열린다", st == 200)
    mine = [m for m in state()["mine"] if m.get("job") == jid2 and not m["done"]]
    check("할 일 '시안 고르기'는 하나만 남음", len(mine) == 1)

    print("4. 끝난 일에 이어서 'D안으로 해 줘'라고 써도 고른 것으로")
    st, r = call("/jobs/%d/followup" % jid2, {"text": "D안으로 해 줘"})
    check("이어서 시키기가 고르기로: %s" % r, st == 200 and r.get("picked") == "D")
    rows = finished(jid2, 3)
    check("D 로 마무리", rows and any((x.get("from_drafts") or {}).get("key") == "D" for x in rows))

    print("5. 시안 없이")
    jid3 = job_of("카드 하나만 만들어 줘")
    rows = finished(jid3)
    check("'하나만'이면 시안 안내 없음", rows and "drafts" not in rows[0] and not prompts()[-1]["guide"])
    jid4 = job_of("모임 자료 정리해 줘")
    rows = finished(jid4)
    check("정리 일은 시안 없음", rows and "drafts" not in rows[0] and not prompts()[-1]["guide"])
    jid5 = job_of("배너 만들어 줘 drafts=0")
    rows = finished(jid5)
    check("나누기 AI 가 0 이라 하면 없음", rows and "drafts" not in rows[0] and not prompts()[-1]["guide"])
    jid6 = job_of("소개 글 써 줘 drafts=2")
    rows = finished(jid6)
    check("나누기 AI 가 2 라 하면 시안 2개", rows and len((rows[0].get("drafts") or {}).get("items") or []) == 2)
    st, r = call("/jobs/%d/followup" % jid6, {"text": "표로 정리해서 다시 해 줘"})
    check("시안을 말하지 않은 이어서 시키기는 그냥 이어서 하기", st == 200 and not r.get("picked"))
    rows = finished(jid6, 2)
    check("…그 뒤에도 시안 판은 그대로 고를 수 있음", rows and any((x.get("drafts") or {}).get("state") == "open" for x in rows))

    print("6. 시안 줄에 없는 파일은 뺀다")
    jid7 = job_of("포스터 시안 3개 빼먹기 만들어 줘")
    rows = finished(jid7)
    check("Z 는 빠지고 A·B·C", [i["key"] for i in rows[0]["drafts"]["items"]] == ["A", "B", "C"])

    print("7. 고를 시안이 없는 일에 pick 은 404")
    st, _ = call("/jobs/%d/pick" % jid4, {"key": "A"})
    check("404", st == 404)
    print("\n%d개 모두 통과" % ok_n)
finally:
    srv.terminate()
