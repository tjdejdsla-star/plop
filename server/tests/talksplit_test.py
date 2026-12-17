#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-188 시험: 한 말에 물음과 맡길 일이 섞이면, 물음은 대화로 답하고 맡길 부분만 일로 올린다.
python3 tests/talksplit_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ["HUB_FEEDBACK_MODE"] = "job"   # 설치판(.git 없음)은 기본이 note 라서
os.environ.setdefault("HUB_RAM_GATE", "0")
os.environ.pop("HUB_FEEDBACK_MODE", None)

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub188-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0")
env.pop("HUB_PARALLEL", None)
os.makedirs(tmp + "/Work")
os.makedirs(tmp + "/data")
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)


def check(name, cond):
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def talk_row(tid):
    return next((t for t in call("/state")[1]["talk"] if t["id"] == tid), None)


def all_jobs():
    st = call("/state")[1]
    return st["jobs"] + st.get("done", [])


print("0. 넘김 줄 떼기·가리기")
chk = ("import worker as w\n"
       "a, c = w.cut_marks('답이에요.\\n[플롭 피드백] 사진 첨부 안 됨\\n[일로 넘김] 표 만들기')\n"
       "assert a == '답이에요.' and c == [('[플롭 피드백]', '사진 첨부 안 됨'), ('[일로 넘김]', '표 만들기')], (a, c)\n"
       "assert w.cut_marks('[일로 넘김]') == ('[일로 넘김]', [])\n"   # 내용 없는 넘김은 예전 길 그대로
       "assert w.hide_marks('답이에요.\\n[일로 넘김] 표') == '답이에요.'\n"
       "assert w.hide_marks('답이에요.\\n[일') == '답이에요.'\n"
       "assert w.hide_marks('[일로') == '[일로'\n"   # 맨 앞은 통째 넘김을 알아보는 쪽이 본다
       "assert w.hide_marks('답이에요. [괄호] 그대로') == '답이에요. [괄호] 그대로'\n")
r = subprocess.run([sys.executable, "-c", chk], cwd=HUB, env=env, capture_output=True, text=True)
check("떼기와 가리기가 맞다" + ("" if r.returncode == 0 else " " + r.stderr[-400:]), r.returncode == 0)

srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("1. 물음과 맡길 일이 섞인 말")
    ids0 = {j["id"] for j in all_jobs()}
    c, d = call("/capture", {"text": "섞어말 여기 보면 글씨체 관련한 게 있는데? 그리고 대화창에서는 왜 사진 첨부가 안 돼"})
    rid = (d.get("talk") or {}).get("reply_id")
    check("처음에는 대화로 받는다", c == 200 and rid is not None and not d.get("parts"))
    row = wait_for(lambda: (talk_row(rid) or {}).get("done") and talk_row(rid))
    check("물음 부분의 답만 대화에 남는다", row and row["text"] == "보관함 둘째 줄이 글씨체 자료예요.")
    new = wait_for(lambda: [j for j in all_jobs() if j["id"] not in ids0] if len(all_jobs()) >= len(ids0) + 2 else None)
    check("맡길 부분 두 개가 일로 올라간다", new and len(new) == 2)
    then = ((talk_row(rid).get("extra") or {}).get("then") or {}).get("jobs") or []
    check("답에 이어진 일이 적힌다(799)", {x["id"] for x in then} == {j["id"] for j in new})
    full = [call("/jobs/%d" % j["id"])[1]["job"] for j in new]
    fix = [j for j in full if (j["body"] or "").startswith("[플롭 고치기] ")]
    check("플롭 의견 부분은 '플롭 고치기' 일이 된다", len(fix) == 1 and "사진 첨부" in fix[0]["raw"])
    check("다른 부분은 보통 일이다", any("비교표" in j["raw"] and j not in fix for j in full))
    talk = call("/state")[1]["talk"]
    check("대화에 '일로 맡김' 줄이 답 뒤에 남는다",
          any(t["id"] > rid and ("일로 맡겼어요" in (t.get("text") or "") or "끝났어요" in (t.get("text") or "")) for t in talk))
    check("답에 넘김 표시가 보이지 않는다", "[" not in talk_row(rid)["text"])

    print("2. 모두 맡길 일이면 예전처럼 대화 줄이 '일로 맡김'으로")
    c, d = call("/capture", {"text": "전부일 이거 어때?"})
    rid2 = (d.get("talk") or {}).get("reply_id")
    row2 = wait_for(lambda: (talk_row(rid2) or {}).get("done") and talk_row(rid2))
    check("대화 줄이 일로 맡김 줄이 된다", row2 and ("일로 맡겼어요" in row2["text"] or "끝났어요" in row2["text"]))

    print("3. 섞이지 않은 물음은 그대로 답")
    c, d = call("/capture", {"text": "오늘 무슨 요일이야?"})
    rid3 = (d.get("talk") or {}).get("reply_id")
    row3 = wait_for(lambda: (talk_row(rid3) or {}).get("done") and talk_row(rid3))
    check("평소 답", row3 and "바로 답합니다" in row3["text"])
    print("모두 통과")
finally:
    srv.terminate()
    srv.wait(timeout=10)
