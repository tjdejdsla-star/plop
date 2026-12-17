#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""플롭-480 3단계: 단계별 바통 넘기기 (handoff.write_baton / baton_preface, worker 연결).  python3 tests/baton_test.py
임시 폴더에만 쓴다."""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error
os.environ.setdefault("HUB_RAM_GATE", "0")

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = tempfile.mkdtemp(prefix="hubbaton-")
os.makedirs(tmp + "/Work/_AI작업실", exist_ok=True)
os.makedirs(tmp + "/data", exist_ok=True)
sys.path.insert(0, HUB)
import handoff  # noqa: E402

ok_n = 0


def check(name, cond, extra=""):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name + (("  " + str(extra)[:400]) if not cond and extra else ""))
    if not cond:
        raise SystemExit(1)
    ok_n += 1


D, W = tmp + "/data", tmp + "/Work"
print("1. 바통 카드 적기")
made = os.path.join(W, "_AI작업실", "drafts", "결과.md")
os.makedirs(os.path.dirname(made), exist_ok=True)
open(made, "w").write("결과")
live = os.path.join(D, "run", "live", "5")
os.makedirs(live, exist_ok=True)
with open(os.path.join(live, "out.jsonl"), "w", encoding="utf-8") as f:
    f.write(json.dumps({"type": "assistant", "message": {"content": [
        {"type": "tool_use", "name": "Write", "input": {"file_path": made}},
        {"type": "tool_use", "name": "Edit", "input": {"file_path": made + ".bak-x"}}]}}) + "\n")
rep = {"changes": [{"before": "표 없음", "after": "표 두 개"}, "그림 한 장 더함"],
       "evidence": ["시험 12개 통과"], "missed": "인쇄는 못 했어요"}
text = "본문\n더 알아둘 것: 둘째 표의 숫자는 2025년 기준\n근거: 무시됨(보고가 앞섬)\n"
p = handoff.write_baton(D, 5, {"title": "보고서 표 만들기"}, "표 두 개를 만들었어요", "_AI작업실/drafts/결과.md", text, rep, W)
b = handoff.baton(D, 5)
check("바통 파일 자리", p == handoff.baton_path(D, 5) and p.endswith("5-baton.md") and os.path.isfile(p))
check("머리줄과 결론", b.startswith("[바통] 일 5 · 보고서 표 만들기") and "- 결론: 표 두 개를 만들었어요" in b, b)
check("결과 파일", "- 결과 파일: _AI작업실/drafts/결과.md" in b)
check("바꾼 것(전 → 후)", "- 바꾼 것: 표 없음 → 표 두 개 / 그림 한 장 더함" in b, b)
check("고친 파일(작업 폴더 기준, 백업 빼고)", "- 고친 파일: _AI작업실/drafts/결과.md" in b and ".bak-" not in b, b)
check("근거는 보고에서", "- 근거: 시험 12개 통과" in b and "무시됨" not in b, b)
check("주의점: 못 한 것 + 더 알아둘 것", "인쇄는 못 했어요" in b and "2025년 기준" in b, b)

print("2. 보고가 없으면 결과 글의 줄에서, 비밀은 가리고, 길이는 1200자 안")
text2 = ("요약: 끝\n바뀐 것: 없던 안내 → 안내 한 장\n바뀐 것: 없음\n근거: 화면을 찍어 봄\n못 한 것: 없음\n"
         "더 알아둘 것: 열쇠 sk-ant-abcdefghijklmnop1234 는 바꿔야 함\n")
handoff.write_baton(D, 6, {"title": "안내"}, "x" * 2000, None, text2, None, W)
b2 = handoff.baton(D, 6)
check("결과 글의 바뀐 것(없음 줄은 뺌)", "- 바꾼 것: 없던 안내 → 안내 한 장" in b2 and "/ 없음" not in b2, b2)
check("못 한 것: 없음 은 주의점에 안 들어감", "없음 /" not in b2)
check("비밀 가림", "sk-ant-" not in b2 and "[가림]" in b2, b2)
check("결과 파일 없음", "- 결과 파일: 없음" in b2)
check("1200자 안", len(b2) <= handoff.BATON_MAX, len(b2))
huge = {"changes": ["가" * 400] * 3, "evidence": ["나" * 400] * 2, "missed": "다" * 400}
handoff.write_baton(D, 7, {"title": "긴 것"}, "결론 " * 200, "a.md", "", huge, W)
b3 = handoff.baton(D, 7)
check("넘쳐도 1200자 안, 결론·결과 파일은 남음", len(b3) <= handoff.BATON_MAX and "- 결론:" in b3 and "- 결과 파일: a.md" in b3, len(b3))
check("바통 없는 일은 빈 글", handoff.baton(D, 99) == "" and handoff.baton_preface(D, 99) == "")
pf = handoff.baton_preface(D, 5)
check("바통 머리말: 새로 시작·결과물 아님·카드 내용", pf.startswith("[바통 받은 일]") and "새로 시작" in pf and "'파일:' 줄에 적지 않는다" in pf and "[바통] 일 5" in pf and pf.rstrip().endswith("[바통 끝]"))

print("3. 실제 서버: 끝난 일마다 바통, 이어서 시키기가 쌓이면 바통만 들고 새로 시작")
import _kit  # a2-1210: 빈 포트
PORT = str(_kit.free_port())
LOG = tmp + "/prompts.jsonl"
wrap = tmp + "/claude_wrap.py"
with open(wrap, "w", encoding="utf-8") as f:
    f.write("import json, os, subprocess, sys\n"
            "a = sys.argv[1:]\n"
            "if '--input-format' in a:\n"
            "    os.execv(sys.executable, [sys.executable, %r] + a)\n"
            "data = sys.stdin.read()\n"
            "with open(%r, 'a', encoding='utf-8') as fp:\n"
            "    fp.write(json.dumps({'prompt': data, 'resume': '--resume' in a}, ensure_ascii=False) + '\\n')\n"
            "r = subprocess.run([sys.executable, %r] + a, input=data, text=True)\n"
            "sys.exit(r.returncode)\n" % (HERE + "/fake_claude.py", LOG, HERE + "/fake_claude.py"))
with open(tmp + "/claude", "w") as f:
    f.write('#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, wrap))
os.chmod(tmp + "/claude", 0o755)
sd = tmp + "/srv"
os.makedirs(sd + "/data", exist_ok=True)
os.makedirs(sd + "/Work", exist_ok=True)
env = dict(os.environ, HUB_DATA=sd + "/data", HUB_WORK_DIR=sd + "/Work", HUB_PORT=PORT, HUB_CLAUDE=tmp + "/claude",
           PYTHONDONTWRITEBYTECODE="1", HUB_CARDS=HERE + "/cards-test.json", HUB_PROBE="0", HUB_SUGGEST_CLOCK="0", HUB_LINK_OFFLINE="1")
env.pop("ANTHROPIC_API_KEY", None)
env.pop("HUB_CONFIG", None)
BASE = "http://127.0.0.1:" + PORT


def call(path, body=None):
    req = urllib.request.Request(BASE + path, data=json.dumps(body).encode() if body is not None else None,
                                 headers={"Content-Type": "application/json"}, method="POST" if body is not None else "GET")
    try:
        with urllib.request.urlopen(req, timeout=40) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def logs():
    try:
        return [json.loads(x) for x in open(LOG, encoding="utf-8") if x.strip()]
    except OSError:
        return []


def wait(fn, sec=40):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.3)
    return None


def done(jid):
    return wait(lambda: (lambda j: j if j and j["status"] == "done" and not j.get("followup") else None)(call("/jobs/%d" % jid)[1].get("job")))


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)
try:
    srv.stdout.readline()
    c, d = call("/capture", {"text": "안내서 하나 만들어 줘", "mode": "task"})
    check("일 받음", c == 200, d)
    jid = (d.get("parts") or [{}])[0].get("id") or wait(lambda: (call("/state")[1].get("jobs") or [{}])[0].get("id"))
    check("일이 끝남", bool(done(jid)))
    bp = os.path.join(sd, "data", "handoff", "%d-baton.md" % jid)
    check("끝난 일에 바통 카드가 생김", os.path.isfile(bp) and open(bp, encoding="utf-8").read().startswith("[바통] 일 %d" % jid))
    kinds = []
    for n in range(1, 5):
        before = len(logs())
        check("이어서 시키기 %d 받음" % n, call("/jobs/%d/followup" % jid, {"text": "표로 %d번 고쳐줘" % n})[0] == 200)
        check("이어서 시키기 %d 끝남" % n, bool(done(jid)))
        new = [r for r in logs()[before:] if "[바통 받은 일]" in r["prompt"] or "[이어서 시키는 말]" in r["prompt"]]
        kinds.append(("바통" if new and new[0]["prompt"].startswith("[바통 받은 일]") else ("이음" if new and new[0]["resume"] else "새로")) if new else "없음")
    check("앞 세 번은 하던 대화를 잇고 네 번째는 바통으로 새로 (%s)" % " · ".join(kinds), kinds == ["이음", "이음", "이음", "바통"], kinds)
    last = [r for r in logs() if r["prompt"].startswith("[바통 받은 일]")][-1]
    check("새로 시작한 지시문에 바통 카드·원문·이어서 시킨 말", "[바통] 일 %d" % jid in last["prompt"] and "안내서 하나 만들어 줘" in last["prompt"]
          and "표로 4번 고쳐줘" in last["prompt"] and not last["resume"], last["prompt"][:500])
    j = call("/jobs/%d" % jid)[1]["job"]
    check("일 기록에 바통으로 새로 시작했다는 줄", any("바통 한 장만 들고 새로 시작" in n["t"] for n in j.get("notes") or []))
    before = len(logs())
    call("/jobs/%d/followup" % jid, {"text": "제목만 바꿔줘"})
    done(jid)
    nx = [r for r in logs()[before:] if "[이어서 시키는 말]" in r["prompt"]]
    check("새로 시작한 뒤 다음 이어서 시키기는 다시 그 대화를 이음", bool(nx) and nx[0]["resume"] and not nx[0]["prompt"].startswith("[바통 받은 일]"))
finally:
    srv.terminate()
    try:
        srv.wait(timeout=10)
    except Exception:
        srv.kill()

print("4. 스위치")
cfgp = sd + "/data/config.json"
with open(cfgp, "w", encoding="utf-8") as f:
    json.dump({"baton": False}, f)
os.environ.update(HUB_DATA=sd + "/data", HUB_CONFIG=cfgp)
import importlib, config  # noqa: E402
importlib.reload(config)
import worker  # noqa: E402
worker.config = config
check("baton=false 면 꺼짐", worker.Worker._baton_on() is False)
with open(cfgp, "w", encoding="utf-8") as f:
    json.dump({}, f)
config.reload()
check("기본은 켜짐", worker.Worker._baton_on() is True)

print("5. 다음 미션은 앞 미션의 한 줄 요약 대신 바통 카드를 받는다")


class FakeStore:
    J = {1: {"id": 1, "title": "큰 일", "raw": "보고서 만들어 줘"},
         2: {"id": 2, "kind": "work", "status": "done", "title": "자료 모으기", "summary": "모았어요", "path": "a.md"},
         3: {"id": 3, "kind": "work", "status": "done", "title": "표 만들기", "summary": "표 끝", "path": "b.md"},
         4: {"id": 4, "kind": "work", "status": "running", "title": "모아서 쓰기", "parent": 1, "after": "2,3"}}

    def job(self, i):
        return self.J.get(i)

    def children(self, i):
        return [self.J[2], self.J[3], self.J[4]]


class Stub:
    store = FakeStore()
    _baton_on = staticmethod(worker.Worker._baton_on)


handoff.write_baton(worker.DATA, 2, FakeStore.J[2], "자료 12건을 모았어요", "a.md", "", {"evidence": ["출처 목록은 a.md 맨 끝"]}, W)
mt = worker.Worker._mission_text(Stub(), FakeStore.J[4])
check("바통이 있는 앞 미션은 카드로", "[바통] 일 2 · 자료 모으기" in mt and "- 근거: 출처 목록은 a.md 맨 끝" in mt, mt)
check("바통이 없는 앞 미션은 예전 한 줄로", "- 표 만들기: 표 끝 (파일: b.md)" in mt, mt)
with open(cfgp, "w", encoding="utf-8") as f:
    json.dump({"baton": False}, f)
config.reload()
mt2 = worker.Worker._mission_text(Stub(), FakeStore.J[4])
check("바통을 끄면 모두 예전 한 줄", "[바통]" not in mt2 and "- 자료 모으기: 모았어요 (파일: a.md)" in mt2, mt2)
print("바통 시험 %d개 통과" % ok_n)
