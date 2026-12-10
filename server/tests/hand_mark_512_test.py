#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-512 시험: 작은 AI 가 넘김 줄을 `[일로 넘김] …` 처럼 감싸 써도 말풍선에서 떼고 일로만 올린다.
목록만 있는 답도 앱에 글 덩이(blocks)로 보내 새 양식으로 그린다.
python3 tests/hand_mark_512_test.py"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")
os.environ.pop("HUB_FEEDBACK_MODE", None)

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
sys.path.insert(0, HUB)
os.environ["HUB_DATA"] = os.path.realpath(tempfile.mkdtemp(prefix="hub512u-"))   # 실제 설정·기록은 건드리지 않는다
import worker as W
import readable as R

ok = 0


def check(name, cond, got=None):
    global ok
    print(("  통과  " if cond else "  실패  ") + name + ("" if cond or got is None else "  ← %r" % (got,)), flush=True)
    if not cond:
        raise SystemExit(1)
    ok += 1


print("1. 감싼 넘김 줄 떼기")
PHOTO = "500번 일의 앱 수정을 진행하고, 앞으로는 모든 작업에서 웹과 앱이 함께 고려되도록 할게요.\n\n`[일로 넘김] 500번 일 앱 코드 반영 및 향후 모든 작업에 웹·앱 동시 수정 적용`"
ans, cuts = W.cut_marks(PHOTO)
check("사진 속 답: 백틱으로 감싼 넘김 줄을 뗀다", cuts == [("[일로 넘김]", "500번 일 앱 코드 반영 및 향후 모든 작업에 웹·앱 동시 수정 적용")] and "[일로 넘김]" not in ans and ans.endswith("할게요."), (ans, cuts))
for name, line in (("굵게 감쌈", "**[일로 넘김] 표 만들기**"), ("목록 표시", "- [일로 넘김] 표 만들기"), ("굵은 머리", "**[일로 넘김]** 표 만들기"),
                   ("목록+백틱", "- `[일로 넘김] 표 만들기`"), ("겹 백틱", "``[일로 넘김] 표 만들기``"), ("플롭 피드백", "`[플롭 피드백] 표 만들기`")):
    a, c = W.cut_marks("답이에요.\n" + line)
    check(name + " 도 넘김 줄로", a == "답이에요." and len(c) == 1 and c[0][1] == "표 만들기", (a, c))
a, c = W.cut_marks("답이에요.\n```\n[일로 넘김] 표 만들기\n```")
check("코드 칸 안의 넘김 줄: 빈 코드 칸을 남기지 않는다", a == "답이에요." and c == [("[일로 넘김]", "표 만들기")], (a, c))
a, c = W.cut_marks("`[일로 넘김]` 줄이 말풍선에 그대로 보여요.\n이 줄은 plop 이 떼어 내야 해요.")
check("표시를 말하는 줄은 그대로 둔다", c == [] and a.startswith("`[일로 넘김]` 줄이"), (a, c))
a, c = W.cut_marks("사진에는 `[일로 넘김]` 줄이 보여요.")
check("줄 가운데 표시는 그대로", c == [] and a == "사진에는 `[일로 넘김]` 줄이 보여요.", (a, c))
check("통째 넘김도 알아본다", W.unwrap_marks("`[일로 넘김] 급식 메뉴 확인하기`").startswith(W.MARK_TASK))
check("감싸지 않은 넘김 줄은 예전 그대로", W.cut_marks("답이에요.\n[일로 넘김] 표 만들기") == ("답이에요.", [("[일로 넘김]", "표 만들기")]))
check("넘김 줄 없는 답은 그대로", W.cut_marks("**굵게** 와 `코드`\n- 목록") == ("**굵게** 와 `코드`\n- 목록", []))

print("2. 글자가 늘어나는 동안 가리기")
for part in ("답이에요.\n\n`", "답이에요.\n\n`[", "답이에요.\n\n`[일로", "답이에요.\n\n`[일로 넘김] 500번 일", "답이에요.\n\n`[일로 넘김] 500번 일 적용`",
             "답이에요.\n**[일로", "답이에요.\n```\n[일로 넘김] 표", "답이에요.\n```\n[일"):
    got = W.hide_marks(part)
    check("가림 %r" % part[-14:], got in ("답이에요.", "답이에요.\n\n`"), got)
check("코드 칸은 넘김 줄이 아니면 그대로", W.hide_marks("답이에요.\n```bash\nls") == "답이에요.\n```bash\nls")

print("3. 옛 답 화면에서 가리기 (worker 가 올라와 있을 때)")
sys.modules.setdefault("worker", W)
check("사진 속 옛 답: 넘김 줄이 말풍선 글에서 빠진다", R.hide_hand(PHOTO) == PHOTO.split("\n\n")[0], R.hide_hand(PHOTO))
check("넘김 줄만 있던 글은 그대로(빈 말풍선 막기)", R.hide_hand("`[일로 넘김] 표`") == "`[일로 넘김] 표`")
check("표시를 말하는 답은 그대로", R.hide_hand("사진에는 `[일로 넘김]` 줄이 보여요.") == "사진에는 `[일로 넘김]` 줄이 보여요.")
items = [{"role": "me", "text": "웹 앱 같이 고쳐"}, {"id": 2, "role": "hub", "text": PHOTO}]
R.decorate_talk(None, items)
check("대화 목록 글(text·rich·blocks)에 넘김 줄이 없다", "넘김" not in json.dumps(items[1], ensure_ascii=False), items[1])

print("4. 목록만 있는 답도 새 양식으로")
LIST = "고를 수 있는 길은 두 가지예요.\n- 첫째: 오늘 바로 하기\n- 둘째: 내일 하기"
check("목록만 있어도 꾸밀 글로 본다", R.has_rich_md(LIST))
check("번호 목록도", R.has_rich_md("순서예요.\n1. 켜기\n2. 끄기"))
check("평범한 두 문장은 그대로 평문", not R.has_rich_md("네, 맞아요. 지금 켜져 있어요."))
check("줄 안의 - 는 목록이 아님", not R.has_rich_md("3 - 1 = 2 예요."))
items = [{"role": "me", "text": "뭐가 있어?"}, {"id": 3, "role": "hub", "text": LIST}]
R.decorate_talk(None, items)
kinds = [b["t"] for b in items[1].get("blocks") or []]
check("앱에 글 덩이(문단+목록)를 보낸다", kinds == ["p", "li", "li"] and "- 첫째" in (items[1].get("rich") or ""), items[1])

print("5. 대화 끝까지: 감싼 넘김 줄은 일로 올라가고 말풍선엔 답만")
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hub512-"))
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
# 가짜 claude: 받은 말에 "감싼넘김" 이 있으면 작은 AI 처럼 넘김 줄을 백틱으로 감싸 답한다. 나머지는 tests/fake_claude.py 그대로.
with open(tmp + "/fake512.py", "w") as f:
    f.write(r'''import json, subprocess, sys, time
a = sys.argv[1:]
data = sys.stdin.read()
if "--include-partial-messages" in a and "감싼넘김" in data:
    def out(o):
        sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n"); sys.stdout.flush()
    out({"type": "system", "subtype": "init", "session_id": "talk-512"})
    ans = "급식 메뉴를 확인해 볼게요.\n\n`[일로 넘김] 감싼넘김 급식 메뉴 확인하기`"
    for i in range(0, len(ans), 3):
        out({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": ans[i:i + 3]}}})
        time.sleep(0.03)
    out({"type": "result", "subtype": "success", "is_error": False, "result": ans, "usage": {"input_tokens": 1, "output_tokens": 1}, "total_cost_usd": 0, "duration_ms": 100, "num_turns": 1})
    sys.exit(0)
sys.exit(subprocess.run([sys.executable, "%s/fake_claude.py"] + a, input=data, text=True).returncode)
''' % HERE)
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s/fake512.py" "$@"\n' % (sys.executable, tmp))
os.chmod(tmp + "/claude", 0o755)


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=30):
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
    s = call("/state")[1]
    return s["jobs"] + s.get("done", [])


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    ids0 = {j["id"] for j in all_jobs()}
    c, d = call("/capture", {"text": "감싼넘김 오늘 급식 뭐야? 확인해 줘"})
    rid = (d.get("talk") or {}).get("reply_id")
    check("대화로 받는다", c == 200 and rid is not None, d)
    row = wait_for(lambda: (talk_row(rid) or {}).get("done") and talk_row(rid))
    check("말풍선엔 답 한 줄만(넘김 줄 없음)", row and row["text"].strip() == "급식 메뉴를 확인해 볼게요." and "넘김" not in json.dumps(row, ensure_ascii=False), row)
    new = wait_for(lambda: [j for j in all_jobs() if j["id"] not in ids0] or None)
    check("넘김 줄의 내용이 일로 올라간다", new and any("급식 메뉴 확인하기" in (call("/jobs/%d" % j["id"])[1]["job"].get("raw") or "") for j in new),
          [call("/jobs/%d" % j["id"])[1]["job"].get("raw") for j in (new or [])])
finally:
    srv.terminate()
    srv.wait(timeout=10)
print("모두 통과 (%d)" % ok)
