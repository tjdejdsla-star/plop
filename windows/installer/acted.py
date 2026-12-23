#!/usr/bin/env python3
"""사진을 찍을 때 Claude 노릇을 한다. 확인 기계에서만 PLOP_CLAUDE 로 켠다. 받은 말에 '설치'가 있으면 허용을 묻고, 아니면 여행 일정을 만든다."""
import json
import os
import pathlib
import re
import subprocess
import sys
import time

for stream in (sys.stdin, sys.stdout):
    stream.reconfigure(encoding="utf-8")
args = sys.argv[1:]


def after(name, default=""):
    return args[args.index(name) + 1] if name in args else default


def heard():
    if after("--input-format") != "stream-json":
        return sys.stdin.read()
    said = json.loads(sys.stdin.readline())["message"]["content"]
    return said if isinstance(said, str) else " ".join(x.get("text", "") for x in said)


def tell(**line):
    print(json.dumps(line, ensure_ascii=False), flush=True)


def end(text):
    use = {"input_tokens": 1200, "output_tokens": 900}
    tell(type="result", subtype="success", is_error=False, result=text, session_id="acted", usage=use, total_cost_usd=0.01, duration_ms=900, num_turns=1)
    sys.exit(0)


def say(text):
    tell(type="assistant", message={"content": [{"type": "text", "text": text}]})
    time.sleep(0.4)


def allowed(command, why):
    """진짜 Claude 와 같은 길(허용 통로)로 묻고 답을 기다린다."""
    gate = next(iter(json.loads(pathlib.Path(after("--mcp-config")).read_text(encoding="utf-8"))["mcpServers"].values()))
    p = subprocess.Popen([gate["command"], *gate["args"]], stdin=subprocess.PIPE, stdout=subprocess.PIPE, env={**os.environ, **gate["env"]})
    asks = [("initialize", {"protocolVersion": "2024-11-05"}),
            ("tools/call", {"name": "approve", "arguments": {"tool_name": "Bash", "input": {"command": command, "description": why}}})]
    for n, (method, params) in enumerate(asks):
        p.stdin.write((json.dumps({"jsonrpc": "2.0", "id": n, "method": method, "params": params}) + "\n").encode())
        p.stdin.flush()
        answer = json.loads(p.stdout.readline())
    p.stdin.close()
    return json.loads(answer["result"]["content"][0]["text"])["behavior"] == "allow"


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

prompt = heard()
if after("--output-format") == "json":
    text = prompt.split("<<<")[-1].split(">>>")[0].strip()
    title = "사진 정리 도구 설치하기" if "설치" in text else "제주 2박 3일 여행 일정 짜기"
    item = {"raw": text, "title": title, "cat": "작업실", "body": text, "need": "write", "plan": ["자료 읽기", "일정 짜기", "확인하고 저장"]}
    end("```json\n" + json.dumps({"items": [item]}, ensure_ascii=False) + "\n```")
tell(type="system", subtype="init", session_id="acted")
if "--include-partial-messages" in args and "--mcp-config" not in args:
    answer = "[일로 넘김]"
    tell(type="stream_event", event={"type": "content_block_delta", "delta": {"type": "text_delta", "text": answer}})
    end(answer)
say("[단계 1]\n가족이 함께 가기 좋은 곳을 고르고 있어요.")
if "설치" in prompt:
    ok = allowed("winget install --id ImageMagick.ImageMagick", "사진 크기를 한 번에 줄이는 도구를 깔려고")
    end("다 했어요.\n\n요약: " + ("사진 정리 도구를 깔았어요." if ok else "허락이 없어 깔지 않았어요.") + "\n파일: 없음")
say("[단계 2]\n하루에 세 곳씩 묶고 있어요.")
number = re.search(r"플롭-(\d+)-", " ".join(args) + prompt)
drafts = pathlib.Path("작업실/drafts")
drafts.mkdir(parents=True, exist_ok=True)
file = drafts / f"플롭-{number[1] if number else 1}-제주-여행-일정.md"
file.write_text(TRIP, encoding="utf-8")
end(TRIP.split("\n", 2)[2] + f"\n요약: 제주 2박 3일 일정을 하루 세 곳씩 짰어요.\n바뀐 것: 없음 → 사흘 일정표 한 장\n파일: {file.as_posix()}")
