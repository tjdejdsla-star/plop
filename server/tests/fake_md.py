#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""기억하기·던지기 시험용 가짜 AI. 부르는 모양에 따라 claude 처럼도 agy 처럼도 군다.
받은 지시문과 글을 FAKE_MD_LOG 파일에 한 줄씩 적어 두어, 시험이 "AI 가 무엇을 받았는지"를 볼 수 있게 한다."""
import json, os, re, sys, time

a = sys.argv[1:]
LOG = os.environ.get("FAKE_MD_LOG")


def note(who, role, system, prompt, now=None):
    """system 은 이 대화에서 여태 받은 지시와 맥락 전부, now 는 이번에 새로 받은 것만."""
    if LOG:
        with open(LOG, "a", encoding="utf-8") as f:
            f.write(json.dumps({"who": who, "role": role, "system": system, "now": now or system, "prompt": prompt, "args": a}, ensure_ascii=False) + "\n")


def heard(sid, resumed, text):
    """이 대화에서 여태 받은 것 전부. 앞 차례에 받은 현황·기억·안내는 다시 오지 않아도 대화에 남아 있다."""
    path = "%s.%s" % (LOG or "/dev/null", sid)
    if LOG and resumed and os.path.isfile(path):
        with open(path, encoding="utf-8") as f:
            text = f.read() + text
    if LOG:
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
    return text


def answer(who, system, said):
    """바로 답하기의 답."""
    if "[던진 것 처리 안내]" in system:
        if "직접 받을 수 없다" in system:
            return "영상을 직접 보지는 못했고 설명 글만 읽었어요. (%s)" % who
        got = re.findall(r"^\d+\. ([^:]+): (\S+)", system.split("던진 것\n")[-1], re.M)
        return "%s가 직접 열어 봄: %s\n- 핵심 하나\n더 할 수 있는 것: 자세히 정리하기, 안내서로 바꾸기" % (who, ", ".join("%s %s" % g for g in got))
    if "디자이너" in said:
        return "반갑습니다, 선생님.\n\n[기억] 디자이너다"
    if "부산으로 이사" in said:
        m = re.search(r"^- \((\d+)\) 날씨는 서울 기준", system, re.M)
        return "이사 축하드려요.\n[기억%s] 날씨는 부산 기준" % ((" " + m.group(1)) if m else "")
    if "고양이" in said:
        return "귀엽겠네요.\n\n[기억] 고양이를 키운다"
    if "비번" in said:
        return "알겠어요.\n[기억] 현관 비밀번호는 1234"
    return "%s 답: %s" % (who, "기억 있음" if "[기억해 둔 것]" in system else "기억 없음")


# ---------------------------------------------------------------- agy 처럼
if a[:1] == ["models"]:
    print("gemini-test-neon\tTest Neon (High)\ngemini-test-argon\tTest Argon (Medium)")
    sys.exit(0)
if any(x.startswith("--print=") for x in a):
    text = next(x[len("--print="):] for x in a if x.startswith("--print="))
    system, _, said = text.partition("\n\n[받은 글]\n")
    if not said:
        system, said = "", text
    cid = a[a.index("--conversation") + 1] if "--conversation" in a else "agy-md-1"

    def out(o):
        sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
        sys.stdout.flush()

    if "아래 유튜브 영상을 직접 보고" in text:   # 다른 AI 대신 영상 보기 (prompts/watch.md)
        note("gemini", "watch", "", text)
        url = re.search(r"영상: (\S+)", text).group(1)
        got = re.search(r"내려받아 두었다: 화면 (\S+?);? ", text)
        if got:   # 내려받은 파일로 보라는 부탁: 파일이 정말 있을 때만 본다
            ans = ("내려받은 영상 · 시험 채널 · 0:19\n요지: 파일로 봤다\n흐름:\n0:03 코끼리 앞에 선다\n0:12 코가 길다고 말한다\n화면에만 나오는 것: 우리"
                   if os.path.isfile(got.group(1)) and open(got.group(1), "rb").read(8) == b"FAKEMP4!" else "못 봄: 파일 없음")
        elif "nowatch0000" in url:
            ans = "못 봄: 열리지 않음"
        else:
            ans = "가짜 영상 · 시험 채널 · 3:20\n요지: 색 섞기를 보여 준다\n흐름:\n0:10 빨강과 파랑을 섞는다\n화면에만 나오는 것: 색상환 도표"
    else:
        context, _, said = ("\n\n" + said).rpartition("[받은 말]\n")   # 현황·기억·안내는 받은 말 앞에 온다
        now, system = system + context, heard(cid, "--conversation" in a, system + context)
        note("gemini", "talk", system, said, now)
        ans = answer("제미나이", system, said)
    out({"event": "init", "conversation_id": cid, "init": {"cwd": os.getcwd()}})
    for k in range(0, len(ans), 6):
        out({"event": "step_update", "step_update": {"conversation_id": cid, "step_index": 1, "state": "ACTIVE", "step_type": "agent_response", "text_delta": ans[k:k + 6]}})
        time.sleep(0.02)
    out({"event": "step_update", "step_update": {"conversation_id": cid, "step_index": 1, "state": "DONE", "step_type": "agent_response", "text_delta": "\n"}})
    out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": ans + "\n", "duration_seconds": 0.2, "num_turns": 1,
                                       "usage": {"input_tokens": 100, "output_tokens": 50, "cache_read_tokens": 0}}})
    sys.exit(0)

# ---------------------------------------------------------------- claude 처럼
prompt = sys.stdin.read()
fmt = a[a.index("--output-format") + 1]
system = a[a.index("--append-system-prompt") + 1] if "--append-system-prompt" in a else ""
U = {"input_tokens": 10, "output_tokens": 20, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}


def out(o):
    sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
    sys.stdout.flush()


if fmt == "json":   # 나누기: 줄마다 일 하나
    text = prompt.split("<<<")[-1].split(">>>")[0].split("\n\n[첨부]\n")[0].strip()
    note("claude", "plan", system, text)
    items = [{"raw": p.strip(), "title": "다듬은 " + p.strip()[:10], "cat": "작업실", "body": p.strip(), "plan": ["읽기", "만들기"], "size": "light"}
             for p in text.split("\n") if p.strip()]
    out({"type": "result", "subtype": "success", "is_error": False, "result": json.dumps({"items": items}, ensure_ascii=False), "usage": U,
         "total_cost_usd": 0.01, "duration_ms": 100, "num_turns": 1})
    sys.exit(0)
if "--include-partial-messages" in a:   # 바로 답하기
    context, _, said = ("\n\n" + prompt).rpartition("[받은 말]\n")
    now, system = system + context, heard("md-talk-1", "--resume" in a, system + context)
    note("claude", "talk", system, said, now)
    ans = answer("클로드", system, said)
    out({"type": "system", "subtype": "init", "session_id": "md-talk-1"})
    for i in range(0, len(ans), 3):   # 세 글자씩: `[기억]` 표시가 조각나서 와도 화면에 새지 않는지 본다
        out({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": ans[i:i + 3]}}})
        time.sleep(0.03)
    out({"type": "result", "subtype": "success", "is_error": False, "result": ans, "usage": U, "total_cost_usd": 0.01, "duration_ms": 200, "num_turns": 1})
    sys.exit(0)
# 일 처리
note("claude", "work", system, prompt)
out({"type": "system", "subtype": "init", "session_id": "md-work-1"})
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[단계 1]"}]}})
os.makedirs("_AI작업실/drafts", exist_ok=True)
m = re.search(r"plop-(\d+)-", system)
fn = "_AI작업실/drafts/plop-%s-결과.md" % (m.group(1) if m else "x")
open(fn, "w").write("결과\n")
bits = ["처리함"]
if "[기억해 둔 것]" in prompt:
    bits.append("기억 %d줄 받음" % len(re.findall(r"^- \(\d+\) ", prompt, re.M)))
if "[영상 내용 - " in prompt:
    bits.append("영상 내용 받음")
if "직접 볼 수 있는 AI 가 없거나 보지 못했다" in prompt:
    bits.append("영상은 못 봄")
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[검토]"}]}})
out({"type": "result", "subtype": "success", "is_error": False, "session_id": "md-work-1",
     "result": "다 했습니다.\n\n요약: %s\n파일: %s" % (", ".join(bits), fn), "usage": U, "total_cost_usd": 0.05, "duration_ms": 300, "num_turns": 2})
