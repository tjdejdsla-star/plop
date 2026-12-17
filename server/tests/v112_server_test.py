#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""v1.12 서버 시험: 찾기(Mac 파일·사진·플롭 기록·인터넷), 가벼운 부탁은 대화로 바로, 세션 현황과 메모리 알림, 최근 스크린샷 붙이기.
가짜 Claude 로 돈다. python3 tests/v112_server_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub112-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
WORK = tmp + "/Work"
SESS = tmp + "/sessions"
RAM = tmp + "/ram.json"   # 이 파일이 생기면 램이 모자란 것으로 (ramgate 의 시험용 길)
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=WORK, HUB_PORT=str(PORT), HUB_CLAUDE=tmp + "/claude",
           HUB_AGY=tmp + "/none", HUB_CODEX=tmp + "/none", HUB_CARDS=HERE + "/../cards.json", PYTHONDONTWRITEBYTECODE="1",
           HUB_SELF_RESTART="0", HUB_SESSIONS_DIR=SESS, HUB_RAM_FAKE=RAM, HUB_RAM_GATE="1")
env.pop("HUB_PARALLEL", None)
env.pop("HUB_FEEDBACK_MODE", None)
for d in (WORK + "/_AI작업실/drafts", WORK + "/모임/벽화", WORK + "/사진", tmp + "/data", SESS):
    os.makedirs(d)
with open(tmp + "/data/config.json", "w") as f:
    json.dump({"route": {"missions": "off", "council": "off"}, "find": {"roots": [WORK]}, "ram_max_wait_min": 0}, f)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake_claude.py" "$@"\n' % (sys.executable, HERE))
os.chmod(tmp + "/claude", 0o755)
PNG = bytes.fromhex("89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4890000000d49444154789c6300010000050001"
                    "0d0a2db40000000049454e44ae426082")
open(WORK + "/모임/벽화/벽화모임-안내서.md", "w").write("# 벽화 안내서\n")
open(WORK + "/모임/벽화/.env", "w").write("SECRET=1\n")
open(WORK + "/사진/바다 풍경.png", "wb").write(PNG)
old = time.time() - 3 * 86400
open(WORK + "/사진/스크린샷 2026-11-25 오전 9.00.00.png", "wb").write(PNG)
os.utime(WORK + "/사진/스크린샷 2026-11-25 오전 9.00.00.png", (old, old))
open(WORK + "/사진/스크린샷 2026-11-28 오후 1.00.00.png", "wb").write(PNG)
now_ms = int(time.time() * 1000)
json.dump({"pid": os.getpid(), "sessionId": "aaaa1111-x", "cwd": "/Users/x/Projects/shop", "name": "전시관 점검", "status": "busy",
           "startedAt": now_ms - 60000, "updatedAt": now_ms - 3000, "entrypoint": "claude-desktop"}, open(SESS + "/%d.json" % os.getpid(), "w"))
json.dump({"pid": 1, "sessionId": "bbbb2222-y", "cwd": "/Users/x/Work", "name": "오래 쉰 세션", "status": "idle",
           "startedAt": now_ms - 7200000, "updatedAt": now_ms - 5400000, "entrypoint": "cli"}, open(SESS + "/1.json", "w"))
open(SESS + "/%d.secret.key" % os.getpid(), "w").write("SECRETKEY")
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
        data = e.read() or b"{}"
        return e.code, (data if raw else json.loads(data))


def wait_for(fn, sec=25):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.2)
    return None


def talk(tid):
    return next((t for t in call("/state")[1]["talk"] if t["id"] == tid), None)


def talk_done(tid, sec=25):
    return wait_for(lambda: (talk(tid) or {}).get("done") and talk(tid), sec)


def job(jid):
    return call("/jobs/%d" % jid)[1]["job"]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    check("버전 1.12 이상", tuple(int(x) for x in call("/health")[1]["version"].split(".")[:2]) >= (1, 12))  # polish-1210 버전이 올라가 1.12 로 시작할 수 없음 → 이상으로

    print("1. Mac 의 파일 찾기는 AI 없이 바로")
    st, r = call("/capture", {"text": "벽화 안내서 찾아줘"})
    check("일 목록에 올리지 않는다", st == 200 and r["parts"] == [] and r.get("find", {}).get("where") == "file")
    t = talk(r["talk"]["reply_id"])
    items = ((t or {}).get("extra") or {}).get("find", {}).get("items") or []
    check("바로 답이 달리고 찾은 파일이 보인다: " + (t or {}).get("text", "")[:40], t and t["done"] and any(i["name"] == "벽화모임-안내서.md" for i in items))
    check("자리 이름이 사람 말로: " + items[0]["where"], items[0]["where"] == "작업 폴더 › 벽화")
    check("비밀 파일은 찾지 않는다", not any(i["name"] == ".env" for i in items))
    check("AI 를 부르지 않았다", not os.path.exists(WORK + "/models.log") and not os.path.exists(WORK + "/quick.log"))
    st, body = call(items[0]["url"], raw=True)
    check("찾은 파일을 표로 연다", st == 200 and "벽화 안내서" in body.decode("utf-8"))
    bad = items[0]["url"][:-3] + ("000" if not items[0]["url"].endswith("000") else "111")
    check("표를 고치면 열리지 않는다", call(bad, raw=True)[0] == 404)
    st, f = call("/find?q=" + urllib.request.quote("벽화") + "&where=file")
    check("GET /find 도 같은 것을 준다", st == 200 and f["total"] >= 1 and f["places"] == ["작업 폴더"])

    print("2. 사진 찾기: 무엇인지 말이 없으면 최근 것부터 보이고 좁히는 단추")
    st, r = call("/capture", {"text": "사진 찾아줘"})
    t = talk(r["talk"]["reply_id"])
    fx = (t.get("extra") or {}).get("find") or {}
    check("최근 사진이 보인다: " + t["text"].split("\n")[0], fx.get("where") == "photo" and len(fx.get("items") or []) == 3 and "최근" in t["text"])
    check("좁히는 단추가 있다", [c["label"] for c in fx.get("chips") or []][:2] == ["스크린샷만", "오늘 것만"])
    check("그림은 미리 보기 주소가 있다", all(i.get("thumb") for i in fx["items"]))
    st, r = call("/capture", {"text": "고래 나온 사진 찾아줘"})
    t = talk(r["talk"]["reply_id"])
    chips = [c["label"] for c in ((t.get("extra") or {}).get("find") or {}).get("chips") or []]
    check("없으면 어디를 찾아봤는지와 다른 길: " + t["text"][:40], "찾지 못했어요" in t["text"] and "인터넷에서 찾기" in chips and "사진을 열어 보며 찾기" in chips)

    print("3. 가벼운 부탁은 일 목록에 올리지 않고 대화로 바로")
    st, r = call("/capture", {"text": "drafts 폴더에 파일 몇 개인지 세어 줘"})
    check("가벼운 길로 받는다", st == 200 and r["parts"] == [] and r.get("quick", {}).get("job"))
    qj = r["quick"]["job"]
    check("일 목록(state.jobs)에 보이지 않는다", all(j["id"] != qj for j in call("/state")[1]["jobs"]))
    t = talk_done(r["talk"]["reply_id"])
    check("답이 말풍선에 온다 (파일 줄 없이): " + " ".join((t or {}).get("text", "").split())[:30], t and "처리했어요" in t["text"] and "파일:" not in t["text"] and not t.get("failed"))  # polish-1210 voice-1203 해요체(처리함→처리했어요)
    check("말풍선에 가벼운 일 표시", (t.get("extra") or {}).get("quick", {}).get("state") == "done")
    check("가볍게 시작했다 (딸린 도구 묶음을 읽지 않음)", open(WORK + "/quick.log").read().startswith("strict"))
    check("일 기록은 끝남", job(qj)["status"] == "done")
    check("끝낸 일 목록에 올리지 않는다", all(d.get("id") != qj for d in call("/state")[1]["done"]))
    st, r = call("/capture", {"text": "크게넘김 서버 상태 확인해줘"})
    t = talk_done(r["talk"]["reply_id"])
    check("해 보니 큰 일이면 일 목록으로 옮긴다: " + (t or {}).get("text", ""), t and "일 목록에 올렸어요" in t["text"])
    jid = r["quick"]["job"]
    check("옮긴 일은 보통 일로 끝까지", wait_for(lambda: job(jid)["status"] == "done", 30) and not job(jid).get("kind"))
    st, r = call("/capture", {"text": "안내문 써 줘"})
    check("쓰는 일은 가벼운 길로 가지 않는다", len(r["parts"]) == 1 and not r.get("quick"))
    wait_for(lambda: job(r["parts"][0]["id"])["status"] == "done", 30)

    print("4. 플롭이 한 일에서 찾기")
    st, r = call("/capture", {"text": "인스타 계정 기획안 만들어줘", "mode": "task"})
    pj = r["parts"][0]["id"]
    check("기획 일을 끝낸다", wait_for(lambda: job(pj)["status"] == "done", 30))
    st, r = call("/capture", {"text": "저번에 인스타 기획한 거 어디 있어?"})
    t = talk(r["talk"]["reply_id"])
    it = ((t.get("extra") or {}).get("find") or {}).get("items") or []
    check("예전에 한 일을 찾아 보인다: " + t["text"].split("\n")[0], r.get("find", {}).get("where") == "plop" and it and it[0]["id"] == pj)
    check("결과 파일을 바로 열 주소", it[0].get("url") == "/jobs/%d/file" % pj)

    print("5. 인터넷 찾기는 대화로 바로 (일로 넘기지 않음)")
    n_jobs = len(call("/state")[1]["jobs"])
    st, r = call("/capture", {"text": "요즘 동호회 음악 AI 모임 사례 검색해줘"})
    t = talk_done(r["talk"]["reply_id"])
    check("대화로 답한다: " + (t or {}).get("text", "")[:30], t and r.get("find", {}).get("where") == "web" and t["text"].startswith("바로 답합니다"))
    check("일 목록은 그대로", len(call("/state")[1]["jobs"]) <= n_jobs)

    print("6. 최근 스크린샷 붙이기")
    st, w = call("/wanted", {"text": "최근 스크린샷 2장 참고해서 카드뉴스 기획해"})
    check("POST /wanted 가 몇 장인지 알려 준다", w == {"ok": True, "n": 2, "kind": "shot", "since": None})
    check("가리키지 않으면 0", call("/wanted", {"text": "안내문 써 줘"})[1]["n"] == 0)
    st, r = call("/capture", {"text": "최근 스크린샷 2장 참고해서 카드뉴스 기획해", "mode": "task"})
    sj = r["parts"][0]["id"]
    j = job(sj)
    notes = " ".join(n["t"] for n in j.get("notes") or [])
    check("일에 붙였다고 적는다: " + notes[:50], "스크린샷 2장을 찾아 붙였어요" in notes)
    ent = call("/state")[1]["talk"]
    folder = WORK + "/_AI작업실/첨부/" + time.strftime("%Y-%m-%d")
    got = sorted(os.listdir(folder)) if os.path.isdir(folder) else []
    check("작업실 첨부 폴더로 복사했다", len([g for g in got if "찾음" in g]) == 2)
    check("일이 끝까지 간다", wait_for(lambda: job(sj)["status"] == "done", 30))
    st, r = call("/capture", {"text": "오늘 찍은 스크린샷 참고해서 인스타 글 써 줘"})
    j = job(r["parts"][0]["id"])
    check("오늘 것만 고른다", "스크린샷 1장을 찾아 붙였어요" in " ".join(n["t"] for n in j.get("notes") or []))
    wait_for(lambda: job(r["parts"][0]["id"])["status"] == "done", 30)

    print("7. 세션 현황")
    st, s = call("/sessions")
    check("살아 있는 세션만 (끝난 것 제외)", st == 200 and s["total"] == 2 and s["busy"] == 1)
    check("열쇠 글이 새지 않는다", "SECRETKEY" not in json.dumps(s, ensure_ascii=False))
    ss = call("/state")[1].get("sessions") or {}
    check("state.sessions 한 줄: " + ss.get("line", ""), ss.get("line") == "세션 2개 · 일하는 중 1개" and ss["items"][0]["name"] == "전시관 점검")
    check("현황 글에도 나온다", "열려 있는 세션 2개" in urllib.request.urlopen(BASE + "/status.txt").read().decode())

    print("8. 메모리가 모자라면 알린다 (아무것도 끄지 않음)")
    json.dump({"level": 2, "avail_gb": 0.8, "total_gb": 32}, open(RAM, "w"))
    low = wait_for(lambda: (call("/state")[1].get("sessions") or {}).get("low"), 45)
    check("세션 줄에 모자람 표시: " + (low or {}).get("text", ""), low and "메모리가 모자라요" in low["text"])
    t = wait_for(lambda: next((x for x in call("/state")[1]["talk"] if "메모리가 모자라요" in (x.get("text") or "")), None), 10)
    check("대화에 한 번 알리고 오래 쉰 세션을 짚는다", t and "오래 쉰 세션" in t["text"] and "아무것도 끄지 않아요" in t["text"])
    os.remove(RAM)
    check("돌아오면 표시가 사라진다", wait_for(lambda: not (call("/state")[1].get("sessions") or {}).get("low"), 45))
    n = len([x for x in call("/state")[1]["talk"] if "메모리가 모자라요" in (x.get("text") or "")])
    check("대화 알림은 한 번만", n == 1)
finally:
    srv.terminate()
    srv.wait(5)

print()
print("모두 통과 (%d개)" % ok_n)
