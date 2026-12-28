#!/usr/bin/env python3
"""점검할 때 Claude 노릇을 한다(PLOP_CLAUDE 로 켠다). 진짜 Claude Code 와 같은 꼴로 말하고, 진짜 허용 통로로 묻고, 파일을 만든다.

무엇을 할지는 대본에 적는다: PLOP_ACTS 가 가리키는 JSON 목록을 먼저 보고, 없거나 맞는 것이 없으면 아래의 ACTS 를 쓴다.
  when  받은 말에 이 글(정규식)이 있으면 이 대본을 쓴다
  plan  일로 나눌 때 더할 칸(title, need …). 목록이면 일이 여러 개
  talk  대화에 할 답
  look  대화에 답하기 전에 부르는 도구들 [{use, with, wait}]. wait 초 뒤에 돌아온다
  json  짧은 물음에 할 답. 물음에 맞는 것이 없으면 함께 온 안내(메모의 글은 여기에 있다)에서 찾는다
  words 짧은 물음에 JSON 이 아니라 글로 할 답(Auto 의 검토처럼)
  pick  인터넷 사진의 후보를 보고 고른 답("가: 1, 3"). 없으면 후보를 모두 고른다
  wait  talk, json, words 를 이 초만큼 뒤에 답한다
  do    맡은 일을 하는 차례. 걸음의 이름은 STEPS 에 있다
  mcp   이 계정에 연결된 것의 이름들. `claude mcp list` 에 답한다
받은 말은 대본 옆의 .told 폴더에 하나씩 남아, 무엇을 받았는지와 어느 계정(account)으로 일했는지 볼 수 있다."""
import base64
import json
import os
import pathlib
import re
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor

for stream in (sys.stdin, sys.stdout):
    stream.reconfigure(encoding="utf-8")
args = sys.argv[1:]
USE = {"input_tokens": 1200, "output_tokens": 900}
NOW = {"fable": "5-2", "opus": "5-6", "sonnet": "5-6", "haiku": "5-5"}

TRIP = """# 제주 2박 3일 가족 여행

아이와 걷기 좋은 곳만 골라 **하루 세 곳**으로 묶었어요. 차로 움직이는 시간은 하루 두 시간을 넘지 않아요.

| 날 | 아침 | 낮 | 저녁 |
|---|---|---|---|
| 첫날 | 공항에서 차 빌리기 | 애월 해안 산책 | 숙소 근처 고기국수 |
| 둘째 날 | 성산 일출봉 | 섭지코지와 아쿠아리움 | 동문시장 |
| 셋째 날 | 사려니숲길 | 카페에서 쉬기 | 공항 |

## 미리 할 것

- 아쿠아리움은 하루 앞까지 예매하면 더 싸요.
- 둘째 날 오후에 비가 오면 섭지코지를 실내 전시로 바꿔요.

> [!팁] 첫날 짐이 많으면 숙소에 먼저 맡기고 움직이세요.
"""
ACTS = [
    {"when": "설치", "plan": {"title": "사진 정리 도구 설치하기"}, "do": [
        {"say": "[단계 1]\n알맞은 도구를 고르고 있어요."},
        {"ask": "winget install --id ImageMagick.ImageMagick", "why": "사진 크기를 한 번에 줄이는 도구를 깔려고"},
        {"end": "다 했어요.\n\n요약: 사진 정리 도구를 깔았어요.\n파일: 없음", "refused": "다 했어요.\n\n요약: 허락이 없어 깔지 않았어요.\n파일: 없음"}]},
    {"when": "", "plan": {"title": "제주 2박 3일 여행 일정 짜기"}, "do": [
        {"say": "[단계 1]\n가족이 함께 가기 좋은 곳을 고르고 있어요."},
        {"say": "[단계 2]\n하루에 세 곳씩 묶고 있어요."},
        {"write": "제주-여행-일정.md", "text": TRIP},
        {"end": TRIP.split("\n", 2)[2] + "\n요약: 제주 2박 3일 일정을 하루 세 곳씩 짰어요.\n바뀐 것: 없음 → 사흘 일정표 한 장\n파일: {file}"}]},
]


def after(name, default=""):
    return args[args.index(name) + 1] if name in args else default


def heard():
    if after("--input-format") != "stream-json":
        return sys.stdin.read()
    line = json.loads(sys.stdin.readline())
    if line.get("type") == "control_request":   # 말이 아니라, 고를 수 있는 모델과 그 판을 묻는 것
        tell(type="control_response", response={"response": {"models": [{"value": k, "resolvedModel": f"claude-{k}-{v}"} for k, v in NOW.items()]}})
        sys.exit()
    said = line["message"]["content"]
    return said if isinstance(said, str) else " ".join(x.get("text", "") for x in said)


def told():
    """물음과 함께 온 안내. 윈도우의 배치 파일에는 명령줄이 아니라 파일로 온다."""
    file = after("--append-system-prompt-file")
    return pathlib.Path(file).read_text(encoding="utf-8") if file else after("--append-system-prompt")


def acts():
    mine = os.environ.get("PLOP_ACTS")
    return (json.loads(pathlib.Path(mine).read_text(encoding="utf-8")) if mine else []) + ACTS


def act_for(text, *kinds):
    """받은 말에 맞는 첫 대본. kinds 는 그 자리에서 쓸 수 있는 칸의 이름이다."""
    return next((a for a in acts() if any(k in a for k in kinds) and re.search(a["when"], text)), {})


def tell(**line):
    print(json.dumps(line, ensure_ascii=False), flush=True)


def end(text, wrong=False):
    tell(type="result", subtype="error_during_execution" if wrong and not text else "success", is_error=wrong, result=text, session_id="acted", usage=USE, total_cost_usd=0.01, duration_ms=900, num_turns=1)
    sys.exit(int(wrong))


class Gate:
    """plop 의 허용 통로(plopgate)나 plop 이 주는 도구(plop). 진짜 Claude 와 똑같이 MCP 도구로 부른다."""

    def __init__(self, name="plopgate"):
        way = json.loads(pathlib.Path(after("--mcp-config")).read_text(encoding="utf-8"))["mcpServers"][name]
        self.p = subprocess.Popen([way["command"], *way["args"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env={**os.environ, **way["env"]})
        self.call("initialize", {"protocolVersion": "2024-11-05"})

    def call(self, method, params):
        self.p.stdin.write((json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}) + "\n").encode())
        self.p.stdin.flush()
        return json.loads(self.p.stdout.readline())["result"]

    def tool(self, name, given):
        return json.loads(self.call("tools/call", {"name": name, "arguments": given})["content"][0]["text"])


class Work:
    """맡은 일 하나. 대본의 걸음을 차례로 한다."""

    def __init__(self, prompt):
        number = re.search(r"이 일의 번호는 (\d+) 이다", " ".join(args) + prompt)
        self.number, self.file, self.allowed, self.told, self.gate = number[1] if number else 1, "없음", True, "", None

    def tool(self, name, given):
        self.gate = self.gate or Gate()
        return self.gate.tool(name, given)

    def say(self, step):
        tell(type="assistant", message={"content": [{"type": "text", "text": step["say"]}]})
        time.sleep(0.4)

    def use(self, step):
        """도구를 쓰는 것처럼 보이기. 화면의 '하는 중' 줄에 나온다. out 이 있으면 그 도구가 낸 글로 작업 출력에 남는다."""
        one = f"use{time.monotonic_ns()}"
        tell(type="assistant", message={"content": [{"type": "tool_use", "id": one, "name": step["use"], "input": step.get("with", {})}]})
        if "out" in step:
            tell(type="user", message={"content": [{"type": "tool_result", "tool_use_id": one, "content": step["out"]}]})

    def wait(self, step):
        time.sleep(step["wait"])

    @staticmethod
    def wish(step):
        return {"tool_name": step.get("tool", "Bash"), "input": step.get("with") or {"command": step["ask"], "description": step.get("why", "")}}

    def ask(self, step):
        said = self.tool("approve", self.wish(step))
        self.allowed, self.told = said["behavior"] == "allow", said.get("message", "")

    def asks(self, step):
        """도구 여럿을 한꺼번에 쓰려 할 때처럼 적은 차례로 잇달아 묻고 함께 기다린다. 하나라도 거절되면 끝 글은 refused 다."""
        def one(turn):
            time.sleep(turn[0] * 0.4)
            return Gate().tool("approve", self.wish(turn[1]))

        with ThreadPoolExecutor() as pool:
            said = list(pool.map(one, enumerate(step["asks"])))
        self.allowed, self.told = all(s["behavior"] == "allow" for s in said), " ".join(s.get("message", "") for s in said)

    def call(self, step):
        """plop 이 주는 도구를 쓴다. 안 되면 거절된 것으로 친다."""
        got = Gate("plop").tool(step["call"], {k: v.replace("{file}", self.file.split("작업실/")[-1]) for k, v in step["with"].items()})
        self.allowed, self.told = "error" not in got, json.dumps(got, ensure_ascii=False)

    def choose(self, step):
        """고르는 카드를 내고, 답이 올 때까지(길어야 wait 초) 추천대로 하며 기다린다."""
        card, until = self.tool("ask_choice", step["choose"]), time.time() + step.get("wait", 60)
        while time.time() < until:
            got = self.tool("choice_answer", {"id": card["id"]})
            if got.get("status") != "pending":
                self.told = "고르신 대로 할게요: " + str(got.get("label") or got.get("words"))
                return self.say({"say": self.told})
            time.sleep(0.4)

    def write(self, step):
        """결과 파일. base64 로 주면 그림 같은 글이 아닌 파일이다. at 이 있으면 그 자리의 파일을 고친다."""
        folder = pathlib.Path("작업실/drafts")
        file = pathlib.Path(step["at"]) if "at" in step else folder / f"플롭-{self.number}-{step['write']}"
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(base64.b64decode(step["base64"]) if "base64" in step else step["text"].encode())
        self.file = file.as_posix()

    def remove(self, step):
        """그 자리의 파일을 지운다."""
        pathlib.Path(step["remove"]).unlink()

    def run(self, step):
        """프로그램을 켜 두고 다음 걸음으로 간다. AI 가 개발 서버를 띄운 것과 같다."""
        subprocess.Popen(step["run"], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def limit(self, step):
        """한도에 닿은 것처럼 끝낸다. 그 초 뒤에 풀린다."""
        full = {"utilization": 1, "resetsAt": int(time.time()) + step["limit"], "status": "rejected"}
        tell(type="rate_limit_event", rate_limit_info={"status": "rejected", "resetsAt": full["resetsAt"], "rateLimitType": "five_hour", "unifiedWindows": {"five_hour": full}})
        end("You've hit your 5-hour limit · resets soon", wrong=True)

    def fail(self, step):
        end(step["fail"], wrong=True)

    def end(self, step):
        """끝 글. {told} 는 거절되며 들은 말이나, 고른 것이다."""
        said = step["end"] if self.allowed else step.get("refused", step["end"])
        end(said.replace("{file}", self.file).replace("{told}", " ".join(self.told.split())))

    STEPS = ("say", "use", "ask", "asks", "call", "choose", "wait", "write", "remove", "run", "limit", "fail", "end")   # choose 는 wait 를 함께 쓰므로 앞에 둔다

    def play(self, steps):
        for step in steps:
            if step.get("model", "") in after("--model"):   # model 을 적은 걸음은 그 모델이 맡았을 때만 한다
                getattr(self, next(k for k in self.STEPS if k in step))(step)
        end("다 했어요.\n\n요약: 다 했어요.\n파일: " + self.file)


def main_words(prompt):
    """이 일의 말만 남긴다. 함께 붙어 오는 다른 일의 제목과 앞 대화에 끌리지 않게."""
    text = prompt.split("[지금 함께 진행 중인 다른 일]")[0]
    # Mac에 붙어 있는 도구의 사용법에 ‘설치’가 있어도 설치 대본을 고르지 않는다.
    text = re.sub(r"\n\[붙여 둔 도구\][^\n]*(?:\n- [^\n]+)*", "", text)
    return re.sub(r"\n*\[이 일을 맡기기 전에 나눈 대화[^\n]*\n(?:[^\n]+\n?)*", "\n", text)


def planned(text):
    """맡긴 말을 일로 나눈 답."""
    act = act_for(text, "plan", "do").get("plan", {})
    base = {"raw": text, "title": text[:20], "cat": "작업실", "body": text, "need": "write", "plan": ["자료 읽기", "만들기", "확인하고 저장"]}
    return {"items": [{**base, **more} for more in (act if isinstance(act, list) else [act])]}


def picked(prompt):
    """인터넷 사진의 후보를 보고 고른 답: 대상마다 한 줄. 가짜 인터넷은 어느 이름에나 같은 사진을 주므로 하나씩 밀어서 고른다."""
    rows = re.split(r"^[가-힣]: ", prompt.split("대상과 후보:")[-1], flags=re.M)[1:]
    found = [re.findall(r"^  (\d+)\. ", row, re.M) for row in rows]
    every = "\n".join(f"{mark}: " + ", ".join(own[n % len(own):] + own[:n % len(own)]) for n, (mark, own) in enumerate(zip("가나다라마바", found)))
    return act_for(prompt, "pick").get("pick", every)


def linked():
    """`claude mcp list` 의 글. 진짜처럼 이름, 주소, 상태를 한 줄씩."""
    names = next((a["mcp"] for a in acts() if "mcp" in a), [])
    print("Checking MCP server health...\n")
    for name in names:
        print(f"{name}: https://mcp.example/{len(name)} - ✔ Connected")


def signing():
    """로그인을 묻거나 하는 부름. 더한 계정은 제 자료 폴더(CLAUDE_CONFIG_DIR)가 있고, 로그인하기 앞에는 로그인되지 않은 것으로 답한다."""
    own = os.environ.get("CLAUDE_CONFIG_DIR")
    mark = pathlib.Path(own, "signed") if own else None
    if mark and args[1] == "login":
        mark.parent.mkdir(parents=True, exist_ok=True)
        mark.touch()
    print(json.dumps({"loggedIn": not mark or mark.exists()}))


def keep(said):
    """받은 것을 적어 둔다. 여럿이 함께 적어도 섞이지 않게 저마다 한 파일에, 다 적은 뒤에 보이게."""
    folder = pathlib.Path(os.environ["PLOP_ACTS"] + ".told")
    folder.mkdir(exist_ok=True)
    part = folder / f"{time.time_ns()}-{os.getpid()}.part"
    part.write_text(json.dumps(said, ensure_ascii=False), encoding="utf-8")
    part.rename(part.with_suffix(".json"))


def main():
    if args[:1] == ["--version"]:
        return print("2.1.358 (Claude Code)")
    if args and not args[0].startswith("-"):   # 일이 아닌 부름. Codex 와 Gemini 의 도구 노릇도 할 때는 로그인되어 있다고만 답한다
        if args[:2] == ["mcp", "list"]:
            return linked()
        return signing() if args[0] == "auth" else print("Logged in" if args[0] == "login" else "")
    prompt = heard()
    # 켜 둔 자리로 오는 짧은 물음은 대화처럼 줄마다 말하지만, 답의 꼴(--json-schema)이 정해져 있다
    streams = after("--output-format") != "json"
    short = not streams or "--json-schema" in args
    chat = "--include-partial-messages" in args or after("--tools") == "Read,Glob,Grep"   # 파일만 보고 답하는 물음은 답을 한 번에 준다
    if os.environ.get("PLOP_ACTS"):
        how, account = "short" if short else "chat" if chat else "work", os.path.basename(os.environ.get("CLAUDE_CONFIG_DIR", ""))
        keep({"how": how, "args": args, "told": told(), "text": prompt, "account": account})
    if streams:
        tell(type="system", subtype="init", session_id="acted")
    if "사진 후보를 번호를 달아 한 장에 모은 그림" in prompt:
        end(picked(prompt))
    if short:
        plan = "일 단위로 나누는" in prompt
        said = prompt.split("<<<")[-1].split(">>>")[0].strip() if plan else prompt
        act = {} if plan else act_for(prompt, "json", "words") or act_for(told(), "json", "words")
        time.sleep(act.get("wait", 0))
        if "words" in act:
            end(act["words"])
        end("```json\n" + json.dumps(planned(said) if plan else act.get("json", {}), ensure_ascii=False) + "\n```")
    if chat:
        # 사람이 한 말이 아니라 plop 이 스스로 묻는 것(파일이 붙은 메모)은 물을 것이 안내에 있다
        act = act_for(prompt.split("[받은 말]")[-1], "talk") or ({} if "[받은 말]" in prompt else act_for(told(), "talk"))
        answer = act.get("talk", "[일로 넘김]")
        for n, step in enumerate(act.get("look", [])):
            tell(type="assistant", message={"content": [{"type": "tool_use", "id": f"look{n}", "name": step["use"], "input": step.get("with", {})}]})
            time.sleep(step.get("wait", 0))
            tell(type="user", message={"content": [{"type": "tool_result", "tool_use_id": f"look{n}", "content": "됐어요"}]})
        time.sleep(act.get("wait", 0))
        tell(type="stream_event", event={"type": "content_block_delta", "delta": {"type": "text_delta", "text": answer}})
        end(answer)
    Work(prompt).play(act_for(main_words(prompt), "do")["do"])


main()
