#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""링크 분석·의도 파악·프로그램 적용·메모장(linkmemo.py) 전체 흐름 시험. 인터넷 없이 가짜 AI 로 돈다.
실행: HUB_RAM_GATE=0 python3 tests/linkmemo_test.py
"""
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request

os.environ.setdefault("HUB_RAM_GATE", "0")
os.environ["HUB_LINK_OFFLINE"] = "1"

HERE = os.path.dirname(os.path.abspath(__file__))
HUB = os.path.dirname(HERE)
tmp = os.path.realpath(tempfile.mkdtemp(prefix="hublm-"))
import _kit  # a2-1210: 빈 포트
PORT = _kit.free_port()
BASE = "http://127.0.0.1:%d" % PORT
os.makedirs(tmp + "/Work/_AI작업실")
os.makedirs(tmp + "/data")
LOG = tmp + "/ai.log"
ok_n = 0

# 가짜 CLAUDE.md 프로젝트 지도
with open(tmp + "/Work/CLAUDE.md", "w", encoding="utf-8") as f:
    f.write("""# 작업 공간
## 프로젝트 지도
| 이름 | 실제 위치 | 무엇 |
| --- | --- | --- |
| 책장 | ~/a | 안내문·소개글 글쓰기 도구 |
| SHOP | ~/b | 에세이 평가·AI 신호 도구 |
| HWP편집기 | ~/c | HWP 편집 맥 앱 |
| 모임자료/ | ~/d | 음악 감상·영화경매 모임 자료 |
| 폐기앱 | ~/e | 폐기함(2026-11-25) |
""")


def check(name, cond):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        raise SystemExit(1)
    ok_n += 1


# 가짜 AI 스크립트 (claude + agy 겸용)
FAKE_AI = tmp + "/fake_lm_ai.py"
with open(FAKE_AI, "w", encoding="utf-8") as f:
    f.write(r'''#!/usr/bin/env python3
import json, os, re, sys, time

a = sys.argv[1:]
LOG = os.environ.get("FAKE_LM_LOG")

def note(who, role, system, prompt):
    if LOG:
        with open(LOG, "a", encoding="utf-8") as fp:
            fp.write(json.dumps({"who": who, "role": role, "system": system, "prompt": prompt}, ensure_ascii=False) + "\n")

def make_talk_reply(who, full_text, said):
    if "youtu.be/shader12345" in said or "watch?v=shader12345" in said:
        return (
            "SwiftUI Metal 액체 굴절 셰이더 튜토리얼 영상이에요.\n"
            "- 물방울 가장자리 굴절과 배경 비침 공식을 다뤄요\n"
            "진행 중인 프로그램에 이렇게 적용해 볼 수 있어요:\n"
            "- plop: 물방울 셰이더에 프레넬 반사와 경계 굴절을 더해 배경 비침 품질을 높이기\n"
            "- 책장: 카드 전환 미리보기에 얇은 유리 질감 하이라이트 효과를 시범 적용하기\n"
            "더 할 수 있는 것: plop 물방울 셰이더에 적용하기, 핵심 공식 정리하기\n"
            "[링크메모] 적용 | 액체 물방울 굴절 셰이더 튜토리얼 | plop 물방울 배경 비침을 자연스럽게 개선하려고 보낸 영상 | plop | plop 물방울 셰이더에 가장자리 굴절 효과 적용하기 | 물방울, 셰이더, plop\n"
            "[적용제안] plop | 물방울 셰이더에 가장자리 프레넬 반사와 경계 왜곡 적용하기 | 배경 비침이 더 또렷해져요\n"
            "[적용제안] 책장 | 카드 전환 미리보기에 유리 질감 하이라이트 효과 적용하기 | 선택감이 더 살아나요"
        )
    if "instagram.com/reel/CxUI12345" in said:
        return (
            "카드형 문장 조각 선택 모션을 보여 주는 인스타그램 릴스예요.\n"
            "- 카드를 끌어 조합할 때 스프링 전환이 부드럽게 이어져요\n"
            "진행 중인 프로그램에 이렇게 적용해 볼 수 있어요:\n"
            "- 책장: 조각 카드 합치기·분리 동작에 스프링 감속 모션 넣기\n"
            "- plop: 메모장 카드 고정·보관 전환에 부드러운 접힘 모션 적용하기\n"
            "더 할 수 있는 것: 책장 조각 UI에 적용하기, 모션 수치 메모해 두기\n"
            "[링크메모] 적용 | 카드형 문장 조각 UI 모션 | 책장 조각 UI 편집 흐름을 부드럽게 만들려고 보낸 릴스 | 책장 | 책장 조각 카드 합치기에 스프링 모션 적용하기 | UI, 모션, 책장\n"
            "[적용제안] 책장 | 조각 카드 합치기 애니메이션에 스프링 전환과 스냅 피드백 적용하기 | 편집 손맛이 부드러워져요\n"
            "[적용제안] plop | 메모장 카드 고정·보관 전환에 부드러운 접힘 애니메이션 적용하기 | 목록 변화가 한눈에 보여요"
        )
    if "art-guide.example/lesson" in said:
        return (
            "음악 감상 모임 발문 설계 가이드 글이에요.\n"
            "- 색채·구도·질감을 회원 스스로 말하게 하는 질문 12가지를 다뤄요\n"
            "- 당장 코드에 넣기보다 다음 글쓰기 때 꺼내 쓰기 좋은 자료예요\n"
            "더 할 수 있는 것: 감상 안내서 만들기, 질문 목록 요약하기\n"
            "[링크메모] 메모 | 음악 감상 모임 발문 가이드 | 다음 음악 감상 모임 안내서 만들 때 꺼내 쓰려고 저장한 글 | 모임자료 | 없음 | 음악, 모임, 감상"
        )
    if "저장해 둔 링크·메모" in full_text:
        return "저장해 둔 물방울 셰이더 메모를 참고해서 답했어요."
    return "%s 응답 완료" % who

if a[:1] == ["models"]:
    print("gemini-test-neon\tTest Neon (High)")
    sys.exit(0)

if any(x.startswith("--print=") for x in a):
    text = next(x[len("--print="):] for x in a if x.startswith("--print="))
    system, _, said = text.partition("\n\n[받은 글]\n")
    if not said:
        system, said = "", text
    cid = a[a.index("--conversation") + 1] if "--conversation" in a else "agy-lm-1"
    note("gemini", "talk", system, said)
    ans = make_talk_reply("제미나이", system + "\n" + said, said.split("[받은 말]\n")[-1])
    def out(o):
        sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
        sys.stdout.flush()
    out({"event": "init", "conversation_id": cid, "init": {"cwd": os.getcwd()}})
    for k in range(0, len(ans), 12):
        out({"event": "step_update", "step_update": {"conversation_id": cid, "step_index": 1, "state": "ACTIVE", "step_type": "agent_response", "text_delta": ans[k:k+12]}})
        time.sleep(0.01)
    out({"event": "step_update", "step_update": {"conversation_id": cid, "step_index": 1, "state": "DONE", "step_type": "agent_response", "text_delta": "\n"}})
    out({"event": "result", "result": {"conversation_id": cid, "status": "SUCCESS", "response": ans + "\n", "duration_seconds": 0.1, "num_turns": 1, "usage": {"input_tokens": 50, "output_tokens": 30, "cache_read_tokens": 0}}})
    sys.exit(0)

prompt = sys.stdin.read()
fmt = a[a.index("--output-format") + 1]
system = a[a.index("--append-system-prompt") + 1] if "--append-system-prompt" in a else ""
U = {"input_tokens": 10, "output_tokens": 20, "cache_read_input_tokens": 0, "cache_creation_input_tokens": 0}

def out(o):
    sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
    sys.stdout.flush()

if fmt == "json":
    text = prompt.split("<<<")[-1].split(">>>")[0].split("\n\n[첨부]\n")[0].strip()
    note("claude", "plan", system, text)
    items = [{"raw": text, "title": text.splitlines()[0][:20], "cat": "작업실", "topic": "책장" if "책장" in text else ("plop" if "plop" in text else ""),
              "body": text, "plan": ["참고 메모 읽기", "프로그램에 적용하기"], "size": "light", "need": "code"}]
    out({"type": "result", "subtype": "success", "is_error": False, "result": json.dumps({"items": items}, ensure_ascii=False), "usage": U, "total_cost_usd": 0.01, "duration_ms": 50, "num_turns": 1})
    sys.exit(0)

if "--include-partial-messages" in a:
    said = prompt.split("[받은 말]\n")[-1]
    note("claude", "talk", system, said)
    ans = make_talk_reply("클로드", system + "\n" + prompt, said)
    out({"type": "system", "subtype": "init", "session_id": "lm-talk-1"})
    for i in range(0, len(ans), 10):
        out({"type": "stream_event", "event": {"type": "content_block_delta", "delta": {"type": "text_delta", "text": ans[i:i+10]}}})
        time.sleep(0.01)
    out({"type": "result", "subtype": "success", "is_error": False, "result": ans, "usage": U, "total_cost_usd": 0.01, "duration_ms": 80, "num_turns": 1})
    sys.exit(0)

note("claude", "work", system, prompt)
out({"type": "system", "subtype": "init", "session_id": "lm-work-1"})
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[단계 1]"}]}})
has_memo_ctx = "[저장해 둔 링크·메모" in prompt or "[참고 메모 #" in prompt
out({"type": "result", "subtype": "success", "is_error": False, "result": "완료했어요.\n\n요약: %s\n파일: 없음" % ("메모 참고 적용 완료" if has_memo_ctx else "일반 작업 완료"), "usage": U, "total_cost_usd": 0.02, "duration_ms": 100, "num_turns": 1})
''')
os.chmod(FAKE_AI, 0o755)


def shim(name):
    p = "%s/%s" % (tmp, name)
    with open(p, "w") as fp:
        fp.write('#!/bin/sh\nexec "%s" "%s" "$@"\n' % (sys.executable, FAKE_AI))
    os.chmod(p, 0o755)
    return p


cfg = {
    "owner": {"name": "하늘", "about": "디자이너"},
    "engines": {"claude": {"type": "claude_code", "bin": shim("claude")}, "gemini": {"type": "agy", "bin": shim("agy"), "warm": False}},
    "roles": {"plan": ["claude:sonnet"], "talk": ["claude:sonnet", "gemini"], "work": ["claude"]},
    "permissions": {"write_shop": "allow", "write_work": "allow"},
    "drop": {"dl": {"bin": "/nonexistent/yt-dlp"}, "web_preview": True},
    "talk_warm": False,
}
with open(os.path.join(tmp, "data", "config." + "json"), "w", encoding="utf-8") as fp:
    json.dump(cfg, fp, ensure_ascii=False)

os.environ.update(HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_CARDS=HERE + "/cards-test.json")
sys.path.insert(0, HUB)
import dropin     # noqa: E402
import linkmemo   # noqa: E402
import store as store_mod   # noqa: E402

print("1. 링크 정규화·분류·SSRF 방어·프로그램 지도 읽기")
check("유튜브 단축·쇼츠 주소 정규화",
      linkmemo.norm_url("https://youtu.be/shader12345?si=abc") == "https://youtube.com/watch?v=shader12345"
      and linkmemo.norm_url("https://www.youtube.com/shorts/shader12345?feature=share") == "https://youtube.com/watch?v=shader12345")
check("인스타 추적 파라미터 제거",
      linkmemo.norm_url("https://www.instagram.com/reel/CxUI12345/?igsh=xyz&utm_source=ig") == "https://instagram.com/reel/CxUI12345")
check("종류 분류",
      [linkmemo.classify_kind(u) for u in (
          "https://youtu.be/shader12345", "https://www.instagram.com/reel/CxUI12345/",
          "https://pin.it/abc", "https://art-guide.example/lesson", "")]
      == ["youtube", "instagram", "pinterest", "web", "note"])
check("SSRF 차단 (내부 IP·루프백·로컬 도메인)",
      all(not linkmemo._host_safe(u) for u in (
          "http://127.0.0.1:8787/state", "http://localhost/x", "http://169.254.169.254/latest",
          "http://192.168.0.1/", "http://10.0.0.1/", "http://mac.local/", "file:///etc/passwd")))

progs = [p["name"] for p in linkmemo.programs()]
check("CLAUDE.md 프로젝트 지도에서 현재 프로그램 추출 (폐기 제외)",
      "plop" in progs and "책장" in progs and "SHOP" in progs and "HWP편집기" in progs and "폐기앱" not in progs)
check("문장에서 연관 프로그램 매칭",
      linkmemo.match_program(None, "이걸 책장에 적용해 줘") == "책장"
      and linkmemo.match_program(None, "플롭 물방울에 넣어 줘") == "plop")

print("2. [링크메모]·[적용제안] 마커 가리기·파싱·명령 인식")
check("스트리밍 중 [링크메모]·[적용제안] 조각 가리기",
      linkmemo.hide("요약입니다.\n[링크") == "요약입니다."
      and linkmemo.hide("요약입니다.\n[링크메모] 적용 | 제목") == "요약입니다."
      and linkmemo.hide("요약입니다.\n[적용") == "요약입니다."
      and linkmemo.hide("요약입니다.\n[적용제안] plop | 굴절 개선") == "요약입니다.")
shown, parsed = linkmemo.parse_marker(
    "요약 글이에요.\n\n"
    "[링크메모] 적용 | 굴절 셰이더 | plop 배경 비침 개선 | plop | 셰이더 반사 추가 | 물방울, 셰이더\n"
    "[적용제안] plop | 물방울 경계에 프레넬 반사 넣기 | 배경 비침 선명\n"
    "[적용제안] 책장 | 카드 전환에 유리 하이라이트 추가 | 선택감 향상"
)
check("파이프 형식 [링크메모] + 다중 [적용제안] 파싱",
      shown == "요약 글이에요." and parsed["action"] == "apply" and parsed["title"] == "굴절 셰이더"
      and parsed["program"] == "plop" and parsed["tags"] == ["물방울", "셰이더"]
      and len(parsed["proposals"]) == 2
      and parsed["proposals"][0]["program"] == "plop"
      and parsed["proposals"][1]["program"] == "책장"
      and parsed["proposals"][1]["why"] == "선택감 향상")
shown2, parsed2 = linkmemo.parse_marker(
    '본문\n[링크메모] {"action":"memo","title":"모임 자료","intent":"다음 학기 참고","tags":["음악"]}'
)
check("JSON 형식 [링크메모] 파싱",
      shown2 == "본문" and parsed2["action"] == "memo" and parsed2["title"] == "모임 자료" and parsed2["tags"] == ["음악"])

check("메모 저장 링크 감지",
      linkmemo.is_memo_link("https://art-guide.example/lesson 이거 나중에 참고하게 메모장에 적어 둬")
      and not linkmemo.is_memo_link("https://youtu.be/shader12345 이 영상 보고 안내서 만들어 줘"))

check("말로 하는 메모·제안 명령 인식",
      linkmemo.command("메모 보여 줘") == {"op": "list"}
      and linkmemo.command("적용 제안 보여 줘") == {"op": "list_apply"}
      and linkmemo.command("메모에서 물방울 찾아 줘") == {"op": "search", "q": "물방울"}
      and linkmemo.command("3번 메모 보여 줘") == {"op": "show", "id": 3}
      and linkmemo.command("3번 메모 2번 제안 적용해 줘") == {"op": "apply", "id": 3, "program": "", "proposal_index": 1}
      and linkmemo.command("방금 링크 1번 제안 적용해 줘") == {"op": "apply", "id": None, "program": "", "proposal_index": 0}
      and linkmemo.command("3번 메모 책장에 적용해 줘") == {"op": "apply", "id": 3, "program": "책장"}
      and linkmemo.command("방금 링크 플롭에 적용해 줘") == {"op": "apply", "id": None, "program": "플롭"}
      and linkmemo.command("메모: 다음 모임 아이디어") == {"op": "add", "text": "다음 모임 아이디어"}
      and linkmemo.command("3번 메모 지워 줘") == {"op": "delete", "id": 3} and linkmemo.command("3번 메모 보관해 줘") == {"op": "archive", "id": 3}
      and linkmemo.command("메모 되돌려 줘") == {"op": "restore"})
check("일반 작업 부탁은 메모 명령으로 가로채지 않는다",
      all(linkmemo.command(t) is None for t in (
          "메모장 앱 만들어 줘", "회의 메모 정리해서 보고서 써 줘", "모임 안내서 만들어 줘",
          "https://art-guide.example/lesson 메모해 줘")))

print("3. dropin.system 에 현재 프로그램·적용 제안 안내 포함 (중괄호 누출 없음)")
tpl = open(HUB + "/prompts/drop.md", encoding="utf-8").read()
sys_yt = dropin.system(dropin.look("https://youtu.be/shader12345"), tpl, {"hear": True})
check("유튜브 drop 지시문에 현재 프로그램 목록·[링크메모]·[적용제안] 안내 포함 및 중괄호 없음",
      "[현재 진행 중인 프로그램·프로젝트" in sys_yt and "책장" in sys_yt
      and "[링크메모]" in sys_yt and "[적용제안]" in sys_yt and "{" not in sys_yt)

print("3b. 저장 메모 문맥 선별·새 주소 격리·1줄 목차·스위치 복귀 (context_slim)")
ust = store_mod.Store(tmp + "/unit_ctx.db")
linkmemo.save_memo(
    ust, url="https://youtu.be/gauss12345", kind="youtube",
    title="종로3가 3D 가우시안 스플래팅 실험",
    summary="걷기 영상을 맥북 한 대로 3D 가우시안 스플래팅으로 복원한 영상 기록이에요.",
    intent="전시 공간을 3D로 복원하는 방법 참고",
    program="SHOP", action="apply",
    proposals=[{"program": "SHOP", "idea": "전시 공간 아카이브 3D 파이프라인 적용"}],
    tags=["3D", "가우시안", "영상"],
)
linkmemo.save_memo(
    ust, url="https://youtu.be/shader12345", kind="youtube",
    title="액체 물방울 굴절 셰이더 튜토리얼",
    summary="물방울 가장자리 굴절과 배경 비침 공식을 다루는 영상이에요.",
    intent="plop 물방울 배경 비침 품질 개선 참고",
    program="plop", action="apply",
    proposals=[{"program": "plop", "idea": "물방울 셰이더 프레넬 반사 추가"}],
    tags=["물방울", "셰이더", "plop"],
)
linkmemo.save_memo(
    ust, url="https://art-guide.example/lesson", kind="web",
    title="음악 감상 모임 발문 가이드",
    summary="색채·구도·질감을 회원 스스로 말하게 하는 질문 12가지를 정리한 글이에요.",
    intent="다음 음악 감상 모임 안내서 참고",
    program="모임자료", action="memo",
    tags=["음악", "모임", "감상", "발문"],
)

ctx_new_url = linkmemo.context(ust, "https://youtu.be/brandnew999 이 영상에서 플롭에서 받아들일만한게 있는지 기록 및 제안해", slim=True)
check("새 유튜브 링크 요청 시 무관한 옛 저장 메모가 자동 첨부되지 않음", ctx_new_url == "")

ctx_same_url = linkmemo.context(ust, "https://youtu.be/shader12345?si=freshparam 이거 다시 분석해 줘", slim=True)
check("이미 저장된 URL 요청 시 일치하는 메모만 1줄 목차로 첨부",
      "액체 물방울 굴절 셰이더" in ctx_same_url
      and "가우시안" not in ctx_same_url and "음악 감상" not in ctx_same_url
      and "내용:" not in ctx_same_url and "적용 제안:" not in ctx_same_url
      and ctx_same_url.count("\n- (#") == 1)

ctx_generic = linkmemo.context(ust, "plop 프로젝트 작업 정리하고 제안해 줘", slim=True)
check("불용어·일반어 위주 요청에는 무관한 메모를 붙이지 않음", ctx_generic == "")

ctx_topic = linkmemo.context(ust, "음악 감상 발문 안내서 만들어 줘", slim=True)
check("핵심 낱말 2개 이상 일치 시 해당 메모만 1줄 목차로 첨부",
      "음악 감상 모임 발문 가이드" in ctx_topic
      and "가우시안" not in ctx_topic and "셰이더" not in ctx_topic
      and "내용:" not in ctx_topic and ctx_topic.count("\n- (#") == 1)

ctx_ref_topic = linkmemo.context(ust, "아까 저장한 물방울 셰이더 메모 참고해서 알려 줘", slim=True)
check("메모 명시 + 주제 요청 시 해당 메모만 선별 첨부",
      "액체 물방울 굴절 셰이더" in ctx_ref_topic
      and "가우시안" not in ctx_ref_topic and "음악 감상" not in ctx_ref_topic)

ctx_ref_only = linkmemo.context(ust, "아까 저장한 메모 참고해 줘", slim=True)
check("주제 없이 최근 메모를 직접 부르면 최근 항목 목차를 첨부",
      "[저장해 둔 링크·메모" in ctx_ref_only and ctx_ref_only.count("\n- (#") >= 1)

ctx_ref_id = linkmemo.context(ust, "1번 메모 참고해서 정리해 줘", slim=True)
check("번호로 메모를 가리키면 해당 번호 메모를 정확히 첨부",
      "종로3가 3D 가우시안" in ctx_ref_id and "음악 감상" not in ctx_ref_id)

ctx_legacy = linkmemo.context(ust, "아까 저장한 물방울 셰이더 메모 참고해서 알려 줘", slim=False)
check("context_slim=False 스위치로 예전 전체 첨부 방식 즉시 복귀",
      "내용:" in ctx_legacy and "적용 제안:" in ctx_legacy)

# ================================================================ 4. 실제 서버 통합 테스트
env = dict(os.environ, HUB_DATA=tmp + "/data", HUB_WORK_DIR=tmp + "/Work", HUB_PORT=str(PORT),
           PYTHONDONTWRITEBYTECODE="1", FAKE_LM_LOG=LOG, HUB_CARDS=HERE + "/cards-test.json",
           HUB_PROBE="0", HUB_SUGGEST_CLOCK="0", HUB_LINK_OFFLINE="1", HUB_MEMO="0")   # memo-1210: 뒤에서 읽는 시계는 끄고 본다(tests/memo_1210_test.py 가 따로 봄)


def call(path, body=None):
    req = urllib.request.Request(
        BASE + path,
        data=json.dumps(body).encode("utf-8") if body is not None else None,
        headers={"Content-Type": "application/json"},
        method="POST" if body is not None else "GET",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as r:
            return r.status, json.loads(r.read())
    except urllib.error.HTTPError as e:
        return e.code, json.loads(e.read() or b"{}")


def wait_for(fn, sec=20):
    end = time.time() + sec
    while time.time() < end:
        v = fn()
        if v:
            return v
        time.sleep(0.15)
    return None


def wait_talk(rid, sec=20):
    return wait_for(lambda: next((t for t in call("/state")[1]["talk"] if t["id"] == rid and t["done"]), None), sec)


def wait_job(jid, sec=30):
    return wait_for(lambda: (lambda j: j if j["status"] in ("done", "failed", "canceled") else None)(call("/jobs/%d" % jid)[1]["job"]), sec)


srv = subprocess.Popen([sys.executable, HUB + "/server.py"], env=env, stdout=subprocess.PIPE)
srv.stdout.readline()
try:
    print("4. 서버 통합: 유튜브 링크 전송 → 내용·의도 파악 → 적용 후보 메모 자동 저장")
    c, d = call("/capture", {"text": "https://youtu.be/shader12345 이거 봐줘"})
    check("유튜브 링크 캡처 응답이 즉시 talk 로 라우팅됨",
          c == 200 and d.get("drop") == ["youtube"] and (d.get("route") or {}).get("to") == "talk")
    t = wait_talk(d["talk"]["reply_id"])
    check("보이는 답에 [링크메모]·[적용제안] 원문이 새지 않고, 긴 메모 안내도 붙지 않음(memo-1210)",
          t is not None and "[링크메모]" not in t["text"] and "[적용제안]" not in t["text"]
          and "액체 굴절 셰이더" in t["text"] and "메모장에 적어 뒀어요" not in t["text"])
    lm = (t.get("extra") or {}).get("link_memo") or {}
    check("대화 extra.link_memo 는 담아 둔 링크라는 것만(적용 제안 단추 없음)",
          lm.get("id") == 1 and lm.get("program") == "plop" and "배경 비침" in (lm.get("intent") or "")
          and lm.get("proposals") == [] and lm.get("action") == "memo")
    m1 = call("/memos/1")[1]["item"]
    check("적용 제안 2건은 메모 안에 조용히 남음",
          len(m1.get("proposals") or []) == 2 and m1["proposals"][0]["program"] == "plop" and m1["proposals"][1]["program"] == "책장"
          and m1["state"] == "kept")
    st = call("/state")[1]
    check("state.memos 에 담아 둔 수, 꺼낸 것은 없음",
          st["memos"]["n"] == 1 and st["memos"]["out"] is None and st["memos"]["apply_n"] == 0)

    print("5. 서버 통합: 인스타그램 링크 + 웹 링크 메모 요청")
    c, d_ig = call("/capture", {"text": "https://www.instagram.com/reel/CxUI12345/ 이거 어때?"})
    t_ig = wait_talk(d_ig["talk"]["reply_id"])
    lm_ig = (t_ig.get("extra") or {}).get("link_memo") or {}
    m_ig = call("/memos/%d" % lm_ig.get("id", 0))[1].get("item") or {}
    check("인스타그램 링크를 물으면 답하고 → 책장·plop 적용 제안 2건은 메모에 저장",
          lm_ig.get("kind") == "instagram" and lm_ig.get("program") == "책장"
          and len(m_ig.get("proposals") or []) == 2)

    n_jobs_before = len(call("/state")[1]["jobs"]) + len(call("/state")[1]["done"])
    c, d_web = call("/capture", {"text": "https://art-guide.example/lesson 이 글 읽어 봐 줘"})
    t_web = wait_talk(d_web["talk"]["reply_id"])
    lm_web = (t_web.get("extra") or {}).get("link_memo") or {}
    check("웹 링크를 물으면 → 무거운 일 만들지 않고 답하고 메모에 정리 저장",
          c == 200 and d_web["parts"] == [] and lm_web.get("kind") == "web" and lm_web.get("action") == "memo"
          and "모임" in (lm_web.get("intent") or "")
          and len(call("/state")[1]["jobs"]) + len(call("/state")[1]["done"]) == n_jobs_before)

    print("6. 서버 통합: 말로 메모 조회·검색·상세·직접 추가·보관·되돌리기 (AI 호출 없음)")
    ai_before = len(open(LOG, encoding="utf-8").readlines())
    c, d_ls = call("/capture", {"text": "메모 보여 줘"})
    t_ls = wait_talk(d_ls["talk"]["reply_id"])
    check("메모 목록 즉시 조회",
          d_ls.get("memo") == "list" and (d_ls.get("route") or {}).get("to") == "talk"
          and "액체 물방울 굴절 셰이더" in t_ls["text"] and "카드형 문장 조각" in t_ls["text"])

    c, d_sr = call("/capture", {"text": "메모에서 모임 찾아 줘"})
    t_sr = wait_talk(d_sr["talk"]["reply_id"])
    check("키워드로 메모 검색해 꺼내기",
          d_sr.get("memo") == "search" and "음악 감상 모임 발문 가이드" in t_sr["text"] and "셰이더" not in t_sr["text"])

    c, d_la = call("/capture", {"text": "적용 제안 보여 줘"})
    t_la = wait_talk(d_la["talk"]["reply_id"])
    check("적용 제안 목록 즉시 조회",
          d_la.get("memo") == "list_apply" and "적용 제안 2" in t_la["text"] and "음악 감상" not in t_la["text"])

    c, d_sh = call("/capture", {"text": "1번 메모 보여 줘"})
    t_sh = wait_talk(d_sh["talk"]["reply_id"])
    check("번호로 메모 상세 꺼내 보기 (번호 붙은 적용 제안 포함)",
          d_sh.get("memo") == "show" and "보낸 이유:" in t_sh["text"]
          and "1) [plop]" in t_sh["text"] and "2) [책장]" in t_sh["text"])

    c, d_add = call("/capture", {"text": "메모: 다음 주 전시회 포스터 문구 후보"})
    t_add = wait_talk(d_add["talk"]["reply_id"])
    check("일반 텍스트 메모는 조용히 담음(memo-1210)",
          d_add.get("memo") == "keep" and t_add["text"] == "담아 뒀어요.")

    c, d_ar = call("/capture", {"text": "4번 메모 지워 줘"})
    t_ar = wait_talk(d_ar["talk"]["reply_id"])
    check("지워 달라면 최근 삭제된 항목으로", d_ar.get("memo") == "delete" and "최근 삭제된 항목" in t_ar["text"])
    check("지운 메모는 목록에서 빠지고 최근 삭제된 항목에 있음", len(call("/memos")[1]["items"]) == 3 and [m["id"] for m in call("/trash")[1]["memos"]] == [4])

    c, d_re = call("/capture", {"text": "메모 되돌려 줘"})
    t_re = wait_talk(d_re["talk"]["reply_id"])
    check("지운 메모 되살리기", d_re.get("memo") == "restore" and "되살렸어요" in t_re["text"] and len(call("/memos")[1]["items"]) == 4 and call("/trash")[1]["memos"] == [])
    c, d_ar2 = call("/capture", {"text": "4번 메모 보관해 줘"})
    t_ar2 = wait_talk(d_ar2["talk"]["reply_id"])
    check("보관해 달라면 보관", d_ar2.get("memo") == "archive" and "보관했어요" in t_ar2["text"] and len(call("/memos")[1]["items"]) == 3)
    c, d_re2 = call("/capture", {"text": "메모 되돌려 줘"})
    t_re2 = wait_talk(d_re2["talk"]["reply_id"])
    check("보관한 메모 되돌리기", d_re2.get("memo") == "restore" and "다시 담아 뒀어요" in t_re2["text"] and len(call("/memos")[1]["items"]) == 4)
    ai_after = len(open(LOG, encoding="utf-8").readlines())
    check("말로 하는 메모 조회·검색·추가·보관·복구는 AI 호출 0회", ai_after == ai_before)

    print("7. 서버 통합: 특정 적용 제안 선택 → 현재 프로그램 적용 일로 연결 (API + 말 명령)")
    c, ap = call("/memos/2/apply", {"proposal_index": 0})
    check("POST /memos/:id/apply {proposal_index:0} 로 1번 제안(책장) 적용 일 등록",
          c == 200 and ap["ok"] is True and len(ap.get("jobs") or []) == 1 and "책장" in ap["say"])
    jid = ap["jobs"][0]
    j = wait_job(jid)
    check("적용 일이 선택한 제안 내용·참고 메모를 받아 완료됨",
          j is not None and j["status"] == "done" and "메모 참고 적용 완료" in (j.get("result_text") or "")
          and "스프링 전환" in (j.get("body") or ""))
    m2 = call("/memos/2")[1]["item"]
    check("메모에 선택한 proposal_index 와 적용 완료 상태가 추적됨",
          (m2.get("applied") or {}).get("state") == "done"
          and (m2.get("applied") or {}).get("program") == "책장"
          and (m2.get("applied") or {}).get("proposal_index") == 0)

    c, d_ap_cmd = call("/capture", {"text": "1번 메모 2번 제안 적용해 줘"})
    check("말로 '1번 메모 2번 제안 적용해 줘' 실행 → 2번 제안(책장) 일 생성",
          c == 200 and d_ap_cmd.get("memo") == "apply" and len(d_ap_cmd.get("parts") or []) == 1)
    j1 = wait_job(d_ap_cmd["parts"][0]["id"])
    check("말로 선택한 2번 제안(책장) 일이 정상 완료됨",
          j1 is not None and j1["status"] == "done" and "유리 질감" in (j1.get("body") or ""))

    print("8. 서버 통합: 대화·작업 시 저장 메모 문맥 선별·목차 주입 + REST API 검증")
    c, d_ctx = call("/capture", {"text": "아까 저장한 물방울 셰이더 메모 참고해서 어떻게 쓰면 좋을까?"})
    t_ctx = wait_talk(d_ctx["talk"]["reply_id"])
    check("관련 질문 시 저장 메모가 AI 문맥에 자동 첨부됨",
          t_ctx is not None and "물방울 셰이더 메모를 참고" in t_ctx["text"])
    # 답 뒤에 다른 AI 호출이 로그 끝에 붙을 수 있어서, 마지막 줄이 아니라 이 질문을 담은 호출을 고른다
    q_logs = [json.loads(l) for l in open(LOG, encoding="utf-8").readlines() if "아까 저장한 물방울 셰이더" in l]
    last_log = q_logs[-1] if q_logs else {"system": ""}
    check("관련 질문 문맥에 해당 메모만 1줄 목차로 들어가고 무관한 메모·긴 요약은 제외됨",
          "액체 물방울 굴절 셰이더" in last_log["system"]
          and "카드형 문장 조각" not in last_log["system"]
          and "적용 제안:" not in last_log["system"])

    c, d_new = call("/capture", {"text": "https://youtu.be/brandnew99999 이거 봐줘"})
    t_new = wait_talk(d_new["talk"]["reply_id"])
    last_new_log = json.loads(open(LOG, encoding="utf-8").readlines()[-1])
    check("새 유튜브 링크 대화 시 기존 저장 메모가 AI 문맥에 섞이지 않음",
          t_new is not None and "[저장해 둔 링크·메모" not in last_new_log["system"])

    c, d_new_job = call("/capture", {"text": "https://youtu.be/brandnew88888 이 영상에서 plop에 적용할 만한 거 정리해 줘"})
    j_new = wait_job(d_new_job["parts"][0]["id"]) if d_new_job.get("parts") else None
    # 작업 단계(work) 호출만 본다. 이 요청으로 방금 담긴 같은 링크의 메모는 옛 메모가 아니므로 목차에 들어가도 된다.
    # 판정은 미리 담아 둔 옛 메모(물방울 셰이더·카드형 문장)가 섞였는지로 한다.
    job_work = [json.loads(l) for l in open(LOG, encoding="utf-8").readlines() if "brandnew88888" in l]
    job_work = [x for x in job_work if x.get("role") == "work"]
    # 대화 기록(이 일을 맡기기 전 대화)에는 옛 제목이 늘 들어 있으니, 저장 메모 목차 칸만 본다
    job_prompt = job_work[-1]["prompt"] if job_work else ""
    job_prompt = job_prompt.split("[저장해 둔 링크·메모", 1)[1].split("\n\n", 1)[0] if "[저장해 둔 링크·메모" in job_prompt else ""
    check("새 유튜브 링크 작업 요청 시 기존 저장 메모가 AI 지시문에 섞이지 않음",
          j_new is not None and j_new["status"] == "done" and bool(job_work)
          and "액체 물방울 굴절 셰이더" not in job_prompt and "카드형 문장 조각" not in job_prompt)

    c, bad_sec = call("/memos", {"text": "현관 비밀번호는 9999"})
    check("비밀번호·개인정보는 메모장 저장 차단 (400)", c == 400 and "적지 않아요" in bad_sec.get("error", ""))
    check("없는 메모 조회 404", call("/memos/9999")[0] == 404)
    c, ed = call("/memos/3", {"pinned": True, "tags": ["음악", "모임", "감상", "발문"]})
    check("메모 수정·고정 (고정한 메모가 맨 위)",
          c == 200 and ed["item"]["pinned"] is True and call("/memos")[1]["items"][0]["id"] == 3)
    c, flt = call("/memos?kind=instagram")
    check("종류 필터 검색 동작", c == 200 and len(flt["items"]) == 1 and flt["items"][0]["kind"] == "instagram")
    print("9. 서버 통합: 링크만 보내면 조용히 담기 (memo-1210)")
    ai_q = len(open(LOG, encoding="utf-8").readlines())
    c, d_q = call("/capture", {"text": "https://www.instagram.com/reel/QuietKeep777/"})
    t_q = wait_talk(d_q["talk"]["reply_id"])
    mq = call("/memos/%d" % d_q["memo_ids"][0])[1]["item"]
    check("링크만 보내면 바로 답하지 않고 '담아 뒀어요' 한 줄, AI 호출 없음",
          c == 200 and d_q.get("memo") == "keep" and d_q["parts"] == [] and t_q["text"] == "담아 뒀어요."
          and len(open(LOG, encoding="utf-8").readlines()) == ai_q)
    check("읽는 중으로 담기고 state.memos 에 보임",
          mq["state"] == "reading" and mq["kind"] == "instagram" and call("/state")[1]["memos"]["reading"] >= 1)
    c, d_q2 = call("/capture", {"text": "https://example.org/keep-this 나중에 보게 메모해 둬"})
    check("링크 + '메모해 둬'도 조용히", c == 200 and d_q2.get("memo") == "keep" and wait_talk(d_q2["talk"]["reply_id"])["text"] == "담아 뒀어요.")
    c, fo = call("/memos/%d/fold" % mq["id"], {})
    check("접어 두면 기본 목록에서 빠지고 state=all 에는 있음",
          c == 200 and fo["item"]["state"] == "folded" and mq["id"] not in [x["id"] for x in call("/memos")[1]["items"]]
          and mq["id"] in [x["id"] for x in call("/memos?state=all")[1]["items"]])
    c, la = call("/memos/%d/later" % mq["id"], {})
    check("꺼낸 것이 아닌 메모에 '더 두기'는 409", c == 409)
finally:
    srv.terminate()
    try:
        srv.wait(5)
    except Exception:
        srv.kill()

print("\n모두 통과 (%d개)" % ok_n)
