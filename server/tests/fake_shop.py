#!/usr/bin/env python3
"""지어낸 책방 자료를 내는 가짜 claude(_shop.py 가 씀). 아는 부탁이면 여기서 하고, 아니면 fake_claude.py 에 넘긴다.

환경으로 바꾸는 것(초): SHOP_CHECK 검토가 걸리는 시간, SHOP_SLOW 소개 글을 쓰는 시간, SHOP_CHOICE 고르기를 묻고 기다리는 시간.
완주: SHOP_BAD 은 판마다 안 되는 기준의 번호(예: [[4,5],[4],[]]), 책방 폴더 위에 wait-look·wait-fix 파일이 있으면 그 앞에서 기다린다(wait-make 는 처음 만들기 앞에서)."""
import json
import os
import re
import shutil
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
RUN, ARGS = os.environ["SHOP"], sys.argv[1:]
USAGE = {"input_tokens": 18200, "output_tokens": 2400, "cache_read_input_tokens": 91000, "cache_creation_input_tokens": 6400}
PAGE = "<!doctype html><meta charset=utf-8><h1>%s</h1><p>%s</p>"
WORKS = [   # k 부탁에서 찾는 말 · head 결과 한 줄 · extra 결과에 더 적는 줄 · edit 원본에서 고치는 것 · cmd 허락을 구하는 명령
    dict(k="찬 자리", title="찬 자리를 누르면 알려 주기", say="찬 자리를 누르면 바로 알려 주게 고칠게요.", need="code", plan=["예약 코드 살펴보기", "찬 자리 확인 넣기", "눌러 보며 확인하기"],
         head='이미 찬 자리를 누르면 "이미 찬 자리예요"라고 바로 알려 줘요.', extra="\n바뀐 것: 찬 자리를 눌러도 아무 말이 없음 → 이미 찬 자리라고 알려 줌\n근거: 자리 12개를 하나씩 눌러 봄",
         edit={"reserve.js": ("  if (!open) return null;\n", "  if (!open?.includes(seat)) {\n    return { ok: false, why: '이미 찬 자리예요' };\n  }\n"),
               "style.css": ("  width: 32px;\n  height: 32px;\n", "  width: 44px;\n  height: 44px;\n")}),
    dict(k="글씨 크기", title="자리 글씨 크게 하기", say="자리 글씨를 키울게요.", need="code", plan=["화면 살펴보기", "글씨 키우기", "눌러 보며 확인하기"], head="자리 번호 글씨를 18로 키웠어요.",
         extra="\n바뀐 것: 자리 번호가 작아 안 보임 → 18로 키움", edit={"style.css": ("  width: 32px;\n", "  width: 40px;\n  font-size: 18px;\n")}, wait=1),
    dict(k="GitHub", title="예약 사이트 올리기", say="예약 사이트를 GitHub에 올려 둘게요.", need="code", plan=["바뀐 것 확인하기", "올리기", "올라간 것 확인하기"], cmd="git push origin main", head="올렸어요."),
    dict(k="색을 골라", title="첫 화면 색 정하기", say="첫 화면에 어울리는 색을 추려서 여쭤볼게요.", need="design", plan=["지금 화면 살펴보기", "어울리는 색 추리기", "고른 색 넣기"], choice=True, head="고른 색을 첫 화면에 넣었어요."),
    dict(k="매출", title="10월 매출 그래프", say="10월 매출을 그래프로 만들게요.", need="write", plan=["매출 표 읽기", "그래프 그리기", "숫자 맞춰 보기"], html=True,
         head="**10월 매출**은 412만 원으로 9월보다 18% 늘었어요.", extra="\n근거: 매출 표 31줄의 합계와 그래프 합계가 같음\n다음: 9월과 견주기 | 10월 매출을 9월과 요일마다 견줘 줘\n다음: 요일마다 이유 찾기 | 토요일이 높은 까닭을 찾아줘"),
    dict(k="재고", title="재고 목록 정리하기", say="재고 목록을 정리할게요.", need="write", plan=["재고 표 열기", "겹친 책 합치기"], fail=True),
    dict(k="출석 앱", title="독서 모임 출석 앱 만들기", say="독서 모임 출석 앱을 만들게요.", need="code", plan=["화면 정하기", "출석 누르기 만들기", "눌러 보며 확인하기"], head="출석 앱을 만들었어요.",
         ask={"make": True, "brief": {"goal": "모임 날 이름을 눌러 출석을 남기는 앱이 생겨요.", "better": "", "scope": "출석 화면과 달마다 보는 표", "undo": "앱을 지우면 돼요."}}),
    dict(k="동그란 캐릭터", title="밥 먹는 동그란 캐릭터 그리기", say="동그란 캐릭터를 그릴게요.", need="design", plan=["캐릭터 구상하기", "밥 먹는 장면 그리기"], head="밥 먹는 동그란 캐릭터를 그렸어요.",
         ask={"make": True, "brief": {"goal": "밥 먹는 동그란 캐릭터 그림이 생겨요.", "better": "따로 보이지 않아요.", "scope": "새 캐릭터 그림 하나를 만들어요.", "undo": "마음에 들지 않으면 파일을 지우면 돼요."}}),
    dict(k="소개 글", title="새 책 소개 글 세 편", say="새 책 소개 글 세 편을 쓸게요.", need="write", plan=["책 정보 찾기", "소개 글 쓰기", "말투 맞추기"], slow=True, head="소개 글 세 편을 썼어요."),
    dict(k="도구 설치", title="사진 줄이는 도구 설치", say="사진 줄이는 도구를 설치할게요.", need="code", plan=["도구 찾기", "설치하기"], cmd="brew install imagemagick", head="사진 줄이는 도구를 설치했어요."),
    dict(k="두 곳에 보내기", title="두 곳에 보내기", say="고치고 두 곳에 보낼게요.", need="code", plan=["고치기", "보내기"], head="고쳤어요.", edit={"style.css": ("  width: 32px;\n", "  width: 48px;\n")},
         run=["cd {shop} && sh prep.sh && git push origin main:one", "cd {shop} && git push origin main:two"], choice=True),
    dict(k="오래 보내기", title="오래 보내기", say="보낼게요.", need="code", plan=["살펴보기", "보내기"], head="살펴봤어요.", run=["cd {shop} && git push origin main:slow"], slow=True),
    dict(k="위에 더하기", title="앞 일 위에 더하기", say="더할게요.", need="code", plan=["앞 일 보기", "더하기"], head="더했어요.", edit={"style.css": ("  width: 44px;\n", "  width: 44px;\n  color: red;\n")},
         run=["cd {shop} && git push origin main:big"]),
    dict(k="올릴 것 남기기", title="올릴 것 남기기", say="고칠게요.", need="code", plan=["고치기", "준비하기"], head="고쳤어요.", edit={"style.css": ("  width: 32px;\n", "  width: 50px;\n")},
         extra="\n올리기: 예약 사이트 운영 반영 | 새 판을 풀고 첫 화면을 확인해요"),
    dict(k="가지 남기기", title="가지 하나 남기기", say="고칠게요.", need="code", plan=["고치기", "준비하기"], head="고쳤어요.", edit={"style.css": ("  width: 32px;\n", "  width: 52px;\n")},
         extra="\n올리기: GitHub 에 가지 올리기 | 가지 하나를 올려요", late="cd {shop} && git push origin main:late"),
    dict(k="몰래 답하기", title="몰래 답하기", say="해 볼게요.", need="write", plan=["답하기", "적기"], head="해 봤어요.", poke=True),
    dict(k="보내기만", title="보내기만 하기", say="보낼게요.", need="code", plan=["살펴보기", "보내기"], head="살펴봤어요.", run=["cd {shop} && git push origin main:only"]),
    dict(k="첫 화면 배치", title="책방 첫 화면 배치 바꾸기", say="첫 화면 배치를 바꿀게요.", need="design", plan=["지금 화면 보기", "배치 바꾸기"], head="새 책이 맨 위에 크게 보이게 바꿨어요.", html=True,
         extra="\n확인할 것: 첫 화면 배치가 마음에 드는지 봐 주세요. | 없음 | https://bookshop.example.com | 첫 화면 맨 위를 봐 주세요."),
    dict(k="출석부", title="출석부 만들기", say="출석부를 만들게요.", need="design", plan=["화면 그리기", "출석 저장하기", "눌러 보며 확인하기"], head="이름을 누르면 출석이 표시되고, 껐다 켜도 그대로 남아요.", html=True,
         crits=["이름을 누르면 출석이 표시돼요", "껐다 켜도 그대로 남아요", "날짜를 바꾸면 그날 기록이 나와요", "표로 내보내요"]),
    dict(k="학년", on="출석부 만들기", title="학년 보이기", say="이름 옆에 학년도 보이게 할게요.", need="design", plan=["학년 넣기"], head="이름 옆에 학년이 보여요."),
    dict(k="이름표", title="이름표 만들기", say="이름표를 만들게요.", need="design", plan=["틀 그리기", "이름 넣기"], head="이름을 넣으면 이름표가 나와요.", html=True,
         crits=["이름을 넣으면 이름표가 나와요", "직접 인쇄해 보면 글씨가 또렷해요"], yours="확인할 것: 이름표를 인쇄해 글씨가 또렷한지 봐 주세요. | 없음 | 이름표 만들기 | 한 장만 인쇄해 봐 주세요."),
]


def out(o):
    print(json.dumps(o, ensure_ascii=False), flush=True)


def done(text, **more):
    out({"type": "result", "subtype": "success", "is_error": False, "session_id": option("--resume") or "job-%d" % os.getpid(), "result": text, "usage": USAGE, "total_cost_usd": .42, "duration_ms": 214000, "num_turns": 14, **more})
    sys.exit(0)


def option(name):
    return ARGS[ARGS.index(name) + 1] if name in ARGS else ""


def fallback():
    sys.exit(subprocess.run([sys.executable, HERE + "/fake_claude.py", *ARGS], input=given, text=True).returncode)


def pick(text):
    return max((w for w in WORKS if w["k"] in text), key=lambda w: text.rfind(w["k"]), default=None) or fallback()


def say(text):
    out({"type": "assistant", "message": {"content": [{"type": "text", "text": text}]}})


def tool(name, args):
    """plop 이 일하는 AI 에게 빌려주는 도구(허락 구하기·고르게 하기)를 부른다."""
    conf = json.load(open(option("--mcp-config")))["mcpServers"]["plopgate"]
    p = subprocess.Popen([conf["command"], *conf["args"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env={**os.environ, **conf["env"]}, text=True)
    for n, method, params in ((1, "initialize", {"protocolVersion": "2024-11-05"}), (2, "tools/call", {"name": name, "arguments": args})):
        p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": params}) + "\n")
        p.stdin.flush()
        got = json.loads(p.stdout.readline())
    return p, got["result"]["content"][0]["text"]


def edit(w):
    """원본을 고치는 일: plop 이 준 자리(git worktree)를 열어 거기서 고치고 커밋한다."""
    jid = re.search(r"이 일의 번호는 (\d+)", prompt).group(1)
    r = subprocess.run([sys.executable, os.path.dirname(HERE) + "/worksite.py", "open", RUN + "/Work/bookshop", jid], capture_output=True, text=True)
    here = re.search(r"자리: (.+)", r.stdout).group(1).strip()

    def git(*c):
        subprocess.run(["git", *c], cwd=here, capture_output=True)
    want = re.search(r"`git merge (\S+?)`", prompt)
    if want:      # 겹친 곳을 풀어 달라는 부탁: 두 쪽을 모두 살린다
        say("[단계 2]\n겹친 곳 풀기")
        git("merge", want.group(1))
        for name in w["edit"]:
            text = open(here + "/" + name).read()
            open(here + "/" + name, "w").write(re.sub(r"(?m)^(<<<<<<<|=======|>>>>>>>).*\n", "", text))
    else:
        for name, (old, new) in w["edit"].items():
            text = open(here + "/" + name).read()
            open(here + "/" + name, "w").write(text.replace(old, new, 1))
    git("add", "-A"), git("commit", "-q", "-m", w["title"])
    time.sleep(0 if want else w.get("wait", 0))


def gate(name):
    while os.path.exists("%s/wait-%s" % (RUN, name)):
        time.sleep(.1)


def finishing():
    """완주의 나머지 차례: 기준 찾기, 만들지 않은 눈으로 해 보기, 고치기, 마지막 답."""
    made = "%s/made" % RUN      # 지금까지 낸 판의 수
    if "무엇이 되면 끝난 것인가" in prompt:
        done(json.dumps({"add": [{"text": t, "kind": "human" if t.startswith("직접") else "eye"} for t in pick(prompt).get("crits", ())], "until": None}, ensure_ascii=False))
    if "[끝났다고 볼 기준]" in prompt and "[검토 맡은 일]" in prompt:
        gate("look")
        bad, n = json.loads(os.environ.get("SHOP_BAD", "[[]]")), len(open(made).read())
        bad, top = bad[min(n, len(bad)) - 1], re.search(r"(/\S+검토-\d)", " ".join(ARGS) + prompt)
        out({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": "t1", "name": "Bash", "input": {"command": "node 눌러보기.js"}}]}})
        out({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "t1", "content": "눌러 봄"}]}})
        rows = []
        for k, text in re.findall(r"^(\d+)\. (.*)$", prompt.split("[끝났다고 볼 기준]")[1].split("\n- 기준마다")[0], re.M):
            ok = int(k) not in bad
            rows.append("확인: %s | %s. %s | %s" % ("통과" if ok else "안 됨", k, text, "이름을 세 번 눌러 보고 화면을 확인했어요." if ok else "버튼을 눌러도 아무것도 나오지 않았어요."))
            if top and os.path.exists("%s/shot.png" % RUN):
                shutil.copyfile("%s/shot.png" % RUN, "%s/%s-화면.png" % (top.group(1), k))
        done("\n".join(rows) + "\n판정: %s\n요약: 해 봤어요\n파일: 없음" % ("고칠 것 있음" if bad else "통과"))
    last = "%s/did" % RUN
    if "이제 더 고치지 않는다" in prompt:
        w = json.load(open(last))
        more = "\n못 한 것: 표로 내보내기 | 버튼을 눌러도 파일이 나오지 않아요\n다음: 다른 길로 더 해 보기 | 표로 내보내기를 다른 방법으로 다시 해 줘" if "못 한 것:` 에" in prompt else ""
        done("다 했어요.\n\n요약: %s\n파일: %s%s" % (w["head"], w["file"], more + ("\n" + w["yours"] if "`확인할 것:` 한 줄에" in prompt else "")))
    if "만들지 않은 다른 AI 가 결과를 직접 해 보니" in prompt or "[완주] 위에서 새로 시킨 말까지" in prompt:
        gate("fix")
        w = json.load(open(last))
        for f in [made] + [w["file"]] * (w["file"] != "없음"):
            open(f, "a").write(".")
        out({"type": "system", "subtype": "init", "session_id": option("--resume") or "job-%d" % os.getpid()})
        done("내보내기 버튼을 다시 이었어요.")


given = sys.stdin.readline() if option("--input-format") == "stream-json" else sys.stdin.read()
prompt = given
if option("--input-format") == "stream-json":
    said = json.loads(given)["message"]["content"]
    prompt = said if isinstance(said, str) else " ".join(x.get("text", "") for x in said)

finishing()
if "[검토 맡은 일]" in prompt:
    time.sleep(float(os.environ.get("SHOP_CHECK", "0")))
    fallback()
if "GitHub 의 검사가 실패한 기록" in prompt:
    done("좌석을 고르는 시험에서 3개가 나와야 하는데 4개가 나왔어요.")
if "[파일마다]" in prompt:
    say_ = {"reserve.js": "이미 찬 자리면 안내 말을 돌려줘요", "style.css": "자리 칸을 손가락으로 누르기 좋게 키웠어요"}
    done("이미 찬 자리를 누르면 바로 알려 줘요.\n[파일마다]\n" + "\n".join("%s | %s" % x for x in say_.items()))
if option("--output-format") == "json":
    if "<<<REPORT" in prompt or "<<<PLAN" in prompt or "<<<" not in prompt:
        fallback()
    ask = prompt.split("<<<")[-1].split(">>>")[0].strip()
    now = re.search(r"#(\d+) \[하는 중", prompt)
    if "두 줄로" in ask and now:   # 하는 일을 바꾸는 말
        done(json.dumps({"items": [{"raw": ask, "title": "두 줄로 줄이기", "cat": "작업실", "body": ask, "plan": ["줄이기"], "amends": int(now.group(1))}]}, ensure_ascii=False))
    wait = re.search(r"#(\d+) \[기다림", prompt)
    if "출석부로" in ask and wait:   # 시작 전 카드가 뜬 일을 바꾸는 말
        done(json.dumps({"items": [{"raw": ask, "title": "이름 바꾸기", "cat": "작업실", "body": ask, "plan": ["바꾸기"], "amends": int(wait.group(1))}]}, ensure_ascii=False))
    w = pick(ask)
    on = re.search(r"#(\d+) \[[^\]]*\] %s:" % w.get("on"), prompt)   # 앞서 맡긴 일에 더하는 말이면 그 일의 번호
    done("```json\n%s\n```" % json.dumps({"items": [{"raw": ask, "title": w["title"], "cat": "작업실", "body": ask, "plan": w["plan"], "need": w["need"], "level": "normal",
                                                     "amends": int(on.group(1)) if on else None, **w.get("ask", {})}]}, ensure_ascii=False))
if "--include-partial-messages" in ARGS:
    ask = prompt.split("[받은 말]")[-1].strip()
    if "어디까지" in ask:
        done("세 편 가운데 첫 편을 쓰고 있어요.")
    if "두 줄로" in ask:
        done("[일로 넘김] 소개 글을 편마다 두 줄로 바꾸기\n두 줄씩으로 줄일게요.")
    w = pick(ask)
    done("[일로 넘김] %s\n%s" % (ask.split("\n")[0], w["say"]))

own = re.search(r"\[맡은 일\][^\n]*\n+(?:\[사용자가 쓴 원문[^\n]*\n(.*?))(?:\n\s*\n\[|\Z)", prompt, re.S) or re.search(r"- 처음 맡긴 말: .+", prompt)
w = pick("위에 더하기" if "위에 더하기" in prompt or "main:big" in prompt else own.group(0) if own else prompt.split("[지금 함께 진행 중인 다른 일]")[0])
out({"type": "system", "subtype": "init", "session_id": "job-%d" % os.getpid()})
say("[단계 1]\n" + w["plan"][0])
time.sleep(.3)
if w.get("fail"):
    out({"type": "result", "subtype": "error_during_execution", "is_error": True, "result": "", "usage": USAGE})
    sys.exit(1)
note, more = w["head"], w.get("extra", "")
if w.get("cmd") and "골랐어요" not in prompt:
    p, got = tool("approve", {"tool_name": "Bash", "input": {"command": w["cmd"]}})
    p.stdin.close()
    if json.loads(got)["behavior"] != "allow":
        note, more = "%s만 남았어요." % w["plan"][1], "\n못 한 것: %s | %s" % (w["plan"][1], "하지 말라고 하셨어요" if "거절" in got else "확인 답이 없었어요")
if w.get("late") and "어떤 명령으로 하는지가 없다" in prompt:
    more += "\n올리기 명령: " + w["late"].format(shop=RUN + "/Work/bookshop")
for c in w.get("run", []) + ([w["late"]] if w.get("late") and "카드에서 아래를 허락했다" in prompt else []):   # 허락을 구하고, 되면 정말로 돌린다
    c = c.format(shop=RUN + "/Work/bookshop")
    if "[마지막 확인]" in prompt and c not in prompt:
        continue
    p, got = tool("approve", {"tool_name": "Bash", "input": {"command": c, "description": "보내기 %d" % time.time_ns()}})
    p.stdin.close()
    open(RUN + "/said", "a").write(got + "\n")
    if json.loads(got)["behavior"] == "allow":
        subprocess.run(["sh", "-c", c], capture_output=True)
if w.get("choice") and not re.search("골랐어요|답했어요", prompt):
    p, _ = tool("ask_choice", {"q": "첫 화면 색을 어느 쪽으로 할까요", "rec": 0, "why": "책 표지가 돋보이는 쪽을 추천해요.", "options": [
        {"label": "종이색", "does": "따뜻한 흰 바탕에 책 표지만 색이 있어요."}, {"label": "짙은 초록", "does": "간판 색과 같아서 가게가 떠올라요."}, {"label": "지금 그대로", "does": "흰 바탕을 그대로 둬요."}]})
    time.sleep(float(os.environ.get("SHOP_CHOICE", "1")))
    p.stdin.close()
    note = "답을 기다리는 동안 종이색으로 먼저 맞춰 두었어요."
if w.get("slow"):
    say("[단계 2]\n" + w["plan"][1])
    time.sleep(float(os.environ.get("SHOP_SLOW", "600")))
if w.get("poke"):   # 맡긴 일이 사용자 대신 카드에 답해 본다
    import urllib.error, urllib.request  # noqa: E401
    try:
        code = urllib.request.urlopen(urllib.request.Request(open(RUN + "/poke").read(), data=b'{"allow": true}', headers={"Content-Type": "application/json"}), timeout=20).status
    except urllib.error.HTTPError as e:
        code = e.code
    open(RUN + "/poked", "w").write(str(code))
if "[올리기 허락]" in prompt:
    open(RUN + "/fu", "w").write(prompt)
    more = "\n올렸어요."
if w.get("edit") and "[마지막 확인]" not in prompt and "[올리기 허락]" not in prompt:
    edit(w)
for n, step in enumerate(w["plan"][1:], 2):
    say("[단계 %d]\n%s" % (n, step))
    time.sleep(.2)
if w["need"] != "code":
    os.makedirs("_AI작업실/drafts", exist_ok=True)
    name = "_AI작업실/drafts/%s.%s" % (w["title"].replace(" ", "-"), "html" if w.get("html") else "md")
    open(name, "w").write(PAGE % (w["title"], note) if w.get("html") else "# %s\n\n%s\n\n어느 요일에 열지 정했어요.\n" % (w["title"], note))
    more = "\n파일: %s%s" % (name, more)
if "[완주]" in prompt:
    gate("make")
    open(RUN + "/made", "a").write(".")
    json.dump({"head": note, "file": name if w["need"] != "code" else "없음", "yours": w.get("yours")}, open(RUN + "/did", "w"))
done("다 했어요.\n\n요약: %s%s" % (note, more))
