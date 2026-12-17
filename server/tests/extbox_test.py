#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-480 2단계: 긴 자료 바깥 자료함과 목차 먼저 주기 (extbox.py, worker 연결).  python3 tests/extbox_test.py
임시 폴더에만 쓴다."""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubxb-")
os.makedirs(tmp + "/Work/_AI작업실/첨부", exist_ok=True)
os.makedirs(tmp + "/data", exist_ok=True)
os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_CONFIG=tmp + "/data/config.json")
sys.path.insert(0, HUB)
import config, extbox  # noqa: E402

ok_n = 0


def check(name, cond, extra=""):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name + (("  " + str(extra)[:300]) if not cond and extra else ""))
    if not cond:
        raise SystemExit(1)
    ok_n += 1


print("1. 짧은 자료는 그대로")
ATT = "\n\n[첨부]\n"
short_att = ATT + "- 사진: /tmp/a.png\n- 사진: /tmp/b.png\n(사진은 Read 도구로 그 파일을 열어 내용을 직접 보고 처리한다.)"
check("사진 두 장 첨부는 그대로", extbox.attach(short_att, 1) == short_att)
check("짧은 원문은 그대로", extbox.raw(1, "이거 정리해 줘") == "이거 정리해 줘")
check("짧은 영상 내용은 그대로", extbox.section(1, "영상", "\n\n[영상 내용] 짧다") == "\n\n[영상 내용] 짧다")
check("자료함 폴더를 만들지 않음", not os.path.isdir(extbox.box_dir(1)))

print("2. 긴 원문은 앞뒤만 남기고 전체는 자료함에")
long_raw = "맨 앞 부탁: 이 공문을 세 줄로 요약해 줘\n" + "가운데 내용 문장입니다. " * 400 + "\n맨 끝 부탁: 표로도 만들어 줘"
out = extbox.raw(7, long_raw + ATT + "- 사진: /tmp/x.png")
check("앞 부탁이 남음", out.startswith("맨 앞 부탁"))
check("끝 부탁이 남음", "맨 끝 부탁: 표로도 만들어 줘" in out)
check("첨부 덩어리는 건드리지 않음", out.endswith(ATT + "- 사진: /tmp/x.png"))
check("확 줄어듦", len(out) < len(long_raw) * 0.5, len(out))
full = os.path.join(extbox.box_dir(7), "원문-전체.md")
check("원문 전체가 자료함 파일에", os.path.isfile(full) and open(full, encoding="utf-8").read() == long_raw)
check("지시문에 파일 자리가 적힘", full in out and extbox.used(out))

print("3. 글 든 첨부가 많거나 길면 목차로")
docs = []
for n in range(3):
    p = os.path.join(tmp, "doc%d.txt" % n)
    with open(p, "w", encoding="utf-8") as f:
        f.write("문서%d 제목\n\n둘째 줄 %d\n셋째 줄\n넷째 줄은 목차에 안 나옴\n" % (n, n) + "본문 " * 500)
    docs.append(p)
blk = ATT + "\n".join("- 문서: %s\n  뽑은 글: %s (약 2600자)" % (p, p) for p in docs) + "\n- 음성: /tmp/v.webm\n  받아쓴 글: " + "회의 내용 " * 200 + "\n(사진은 Read 도구로 그 파일을 열어 내용을 직접 보고 처리한다.)"
got = extbox.attach(blk, 8)
check("목차 표시", got.startswith(ATT) and extbox.used(got), got[:200])
check("문서 줄은 그대로 남음", all(("- 문서: " + p) in got for p in docs))
check("문서마다 앞 3줄 미리보기", "| 문서0 제목" in got and "| 둘째 줄 0" in got and "| 셋째 줄" in got and "넷째 줄은" not in got, got)
check("문서마다 분량", got.count("약 ") >= 3)
check("긴 받아쓴 글은 파일로", "회의 내용 회의 내용 회의 내용" not in got.split("앞부분:")[0] and os.path.isfile(os.path.join(extbox.box_dir(8), "받아쓴글-4.md")))
check("원래 첨부 글 전체 보관", os.path.isfile(os.path.join(extbox.box_dir(8), "첨부-원본.md")))
check("끝 안내 줄 유지", got.rstrip().endswith("직접 보고 처리한다.)"))
check("받아쓴 글이 줄어 전체가 짧아짐", len(got) < len(blk))

print("4. 긴 영상 내용은 조각마다 목차로, 짧은 조각은 그대로")
notes = ("\n\n[영상 내용 - Gemini 이(가) 직접 보고 적은 것] https://youtu.be/abc\n" + "장면 설명 " * 1500 +
         "\n\n[웹 링크 미리 읽기] https://example.com\n   제목: 짧은 페이지")
sec = extbox.section(9, "영상과-링크", notes)
check("영상 내용은 바깥으로", "장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명 장면 설명" not in sec, sec[:300])
check("영상 머리줄(주소)은 남음", "https://youtu.be/abc" in sec)
check("짧은 웹 미리 읽기는 그대로", "[웹 링크 미리 읽기] https://example.com\n   제목: 짧은 페이지" in sec)
check("영상 내용 파일", any(n.startswith("영상과-링크") for n in os.listdir(extbox.box_dir(9))))
check("안내 문구", "Read" in extbox.guide() and extbox.TAG in extbox.guide())

print("5. 스위치와 엔진")
with open(os.environ["HUB_CONFIG"], "w", encoding="utf-8") as f:
    json.dump({"ext_box": False}, f)
config.reload()


class E:
    type = "claude_code"


class L:
    type = "openai"


check("ext_box=false 면 꺼짐", extbox.on(E()) is False)
with open(os.environ["HUB_CONFIG"], "w", encoding="utf-8") as f:
    json.dump({}, f)
config.reload()
check("기본은 켜짐", extbox.on(E()) is True)
check("파일을 못 여는 로컬 모델은 예전처럼", extbox.on(L()) is False)

print("6. 실제 일 지시문 (가짜 claude 로 서버 전체 흐름)")
import _kit  # a2-1210: 빈 포트
PORT = os.environ.get("PLOP_PORT") or str(_kit.free_port())
LOG = tmp + "/prompts.jsonl"
wrap = tmp + "/claude_wrap.py"
with open(wrap, "w", encoding="utf-8") as f:
    f.write("import json, os, subprocess, sys\n"
            "a = sys.argv[1:]\n"
            "if '--input-format' in a:\n"
            "    os.execv(sys.executable, [sys.executable, %r] + a)\n"
            "data = sys.stdin.read()\n"
            "with open(%r, 'a', encoding='utf-8') as fp:\n"
            "    fp.write(json.dumps({'prompt': data}, ensure_ascii=False) + '\\n')\n"
            "r = subprocess.run([sys.executable, %r] + a, input=data, text=True)\n"
            "sys.exit(r.returncode)\n" % (HERE + "/fake_claude.py", LOG, HERE + "/fake_claude.py"))
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, wrap))
os.chmod(tmp + "/claude", 0o755)
env = dict(os.environ, HUB_PORT=PORT, HUB_CLAUDE=tmp + "/claude", PYTHONDONTWRITEBYTECODE="1",
           HUB_CARDS=HERE + "/cards-test.json", HUB_PROBE="0", HUB_SUGGEST_CLOCK="0", HUB_LINK_OFFLINE="1")
env.pop("ANTHROPIC_API_KEY", None)
BASE = "http://127.0.0.1:" + PORT


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def work_prompts():
    try:
        rows = [json.loads(x) for x in open(LOG, encoding="utf-8") if x.strip()]
    except OSError:
        return []
    return [r["prompt"] for r in rows if "[맡은 일]" in r["prompt"]]


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
try:
    srv.stdout.readline()
    body = "이 글을 세 줄로 요약해 줘\n" + "봄의 기록입니다.\n" * 2500 + "가운데표식" + "가을 기록입니다.\n" * 2500 + "끝표식"
    check("빈 글은 거절", call("/capture", {"text": "  "})[0] == 400)
    short = "가" * 8000 + "끝"
    c, d = call("/capture", {"text": short, "mode": "ask"})
    check("8001자 질문 접수", c == 200 and d.get("talk"), c)
    talk_path = os.path.join(extbox.box_dir("대화-%d" % d["talk"]["reply_id"]), "원문-전체.md")
    end = time.time() + 15
    while time.time() < end and not os.path.isfile(talk_path):
        time.sleep(0.1)
    check("대화 원문을 줄여 전달", len(extbox.question(91, short, E())) < 4000)
    check("실제 대화 경로에서 원문 보존", os.path.isfile(talk_path) and open(talk_path, encoding="utf-8").read() == short)
    check("파일을 못 읽는 AI에는 원문 전달", extbox.question(91, short, L()) == short)
    first = extbox.message(92, body, "이어서")
    second = extbox.message(92, body + "추가", "이어서")
    check("후속 글 압축과 앞 차례 보존", len(first) < 4000 and second.endswith("추가") and len(os.listdir(extbox.box_dir(92))) == 2)
    c, d = call("/capture", {"text": body, "mode": "task"})
    check("여러 줄 긴 글을 한 번에 끝까지 접수", c == 200 and len(d["parts"]) == 1 and d["parts"][0]["raw"] == body, c)
    end = time.time() + 60
    while time.time() < end and not [x for x in work_prompts() if extbox.used(x)]:
        time.sleep(0.3)
    ps = [x for x in work_prompts() if extbox.used(x)]
    check("긴 글 일 지시문에 바깥 자료함 표시", bool(ps), [x[:300] for x in work_prompts()])
    p = ps[-1]
    check("자료함 읽는 법 안내가 붙음", "통째로 읽지 말고" in p, p[:400])
    check("지시문 전체가 긴 원문 하나보다도 짧음 (%d자 < %d자)" % (len(p), len(body)), len(p) < len(body), len(p))
    check("가운데와 끝 발췌 및 전체 확인 안내", "가운데표식" in p and "끝표식" in p and "빠지는 구간 없이" in p)
    plans = [json.loads(x)["prompt"] for x in open(LOG, encoding="utf-8") if "중 발췌" in x and "[맡은 일]" not in x]
    check("계획 단계부터 압축", any("끝표식" in x and len(x) < len(body) for x in plans))
    box = os.path.join(tmp, "Work", "_AI작업실", "첨부", "자료함")
    files = [os.path.join(dp, n) for dp, _, ns in os.walk(box) for n in ns]
    check("자료함에 원문 전체 파일", any(n.endswith("원문-전체.md") for n in files), files)
    check("계획을 거쳐도 작업에 연결된 파일은 원문과 일치", any(x in p and open(x, encoding="utf-8").read() == body for x in files if x.endswith("원문-전체.md")))
    import sqlite3
    db = sqlite3.connect("file:" + tmp + "/data/hub.db?mode=ro", uri=True)
    jid = d["parts"][0]["id"]
    end = time.time() + 30
    while time.time() < end and db.execute("SELECT status FROM jobs WHERE id=?", (jid,)).fetchone()[0] != "done":
        time.sleep(0.2)
    follow = body + "후속표식"
    c, d = call("/jobs/%d/followup" % jid, {"text": follow})
    check("큰 후속 요청 접수", c == 200, c)
    end = time.time() + 20
    while time.time() < end and not any(name.startswith("이어서-") for name in os.listdir(extbox.box_dir(jid))):
        time.sleep(0.2)
    check("실제 이어 시키기 원문 일치", any(open(os.path.join(extbox.box_dir(jid), name), encoding="utf-8").read() == follow
                                       for name in os.listdir(extbox.box_dir(jid)) if name.startswith("이어서-")))
    c, d = call("/feedback", {"text": body})
    check("의견 원문 일치", c == 200 and db.execute("SELECT 1 FROM feedback WHERE text=?", (body,)).fetchone(), c)
    c, d = call("/capture/held", {"items": [{"text": body, "rid": "held-long-687"}]})
    check("전송 대기 원문 일치", c == 200 and db.execute("SELECT 1 FROM held WHERE text=?", (body,)).fetchone(), c)
    db.close()
finally:
    srv.terminate()
    try:
        srv.wait(timeout=10)
    except Exception:
        srv.kill()
print("바깥 자료함 시험 %d개 통과" % ok_n)
