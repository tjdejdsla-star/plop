"""judge-1210 시험 (AI 안 부름). plop 폴더에서: python3 tests/judge_1210_test.py"""
import json, os, sys, tempfile
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
os.environ.setdefault("HUB_DATA", tempfile.mkdtemp())
import judge, outgate

ok = fail = 0
def check(name, cond):
    global ok, fail
    if cond: ok += 1
    else:
        fail += 1; print("실패:", name)

BASE = "작업을 마쳤어요.\n요약: 학급 안내문을 만들었어요.\n바뀐 것: 없음 → 안내문 한 장\n근거: 글자 수를 셌어요.\n파일: 없음\n다음: 없음\n"

# 1. 종류와 글
j = judge.parse(BASE + "판단: 위험 | 마감 날짜가 학사 일정과 하루 어긋나 그대로 보내면 혼선이 생겨요.")
check("위험 종류", j and j["kind"] == "risk" and j["label"] == "위험")
check("글 그대로", j and j["text"].startswith("마감 날짜가"))
j = judge.parse(BASE + "판단: 더 나은 길 | 이미 있는 구글 설문 기능을 쓰면 손으로 모을 필요가 없어요.")
check("더 나은 길", j and j["kind"] == "better")
j = judge.parse(BASE + "판단: 득실 | 빠르게 만들었지만 그림 품질은 한 단계 낮아졌어요.")
check("득실", j and j["kind"] == "trade")
j = judge.parse(BASE + "판단: 위험: 백업 없이 옮겨서 되돌리기 어려워요.")
check("| 없이 콜론", j and j["kind"] == "risk" and j["text"].startswith("백업"))
j = judge.parse(BASE + "판단: 같은 일을 하는 기능이 이미 있어서 두 개가 겹쳐요.")
check("종류 없이도 글은 살림", j and j["text"])

# 2. 버리는 것
for s in ["없음", "특별한 위험은 없어요.", "별다른 문제는 딱히 없어요", "잘 됐어요.", "-"]:
    check("빈말 버림: " + s, judge.parse(BASE + "판단: 위험 | " + s) is None and judge.parse(BASE + "판단: " + s) is None)
check("권하는 말 버림", judge.parse(BASE + "판단: 더 나은 길 | 구글 설문으로 바꿔 드릴까요?") is None)
check("하세요 버림", judge.parse(BASE + "판단: 위험 | 보내기 전에 꼭 날짜를 확인하세요.") is None)
check("영어 버림", judge.parse(BASE + "판단: risk | The deadline conflicts with the school calendar.") is None)
check("줄 없으면 None", judge.parse(BASE) is None)
check("요약과 같은 말 버림", judge.parse(BASE + "판단: 위험 | 학급 안내문을 만들었어요.", head_line="학급 안내문을 만들었어요.") is None)

# 3. 기호·경로 걷기, 길이
j = judge.parse(BASE + "판단: 위험 | **`config.json`** 을 고치면 다른 기능 설정도 함께 바뀌어 예상과 다르게 움직일 수 있어요.")
check("기호 걷기", j and "**" not in j["text"] and "`" not in j["text"])
j = judge.parse(BASE + "판단: 위험 | " + "아주 긴 판단 글이에요 " * 20)
check("길이 자르기", j and len(j["text"]) <= judge.MAX_LEN)

# 4. gate 와 함께: END_KEYS, more 겹침, 보고 칸
class FakeSrv: pass
import store as store_mod
judge.install(FakeSrv())
judge.install(FakeSrv())   # 두 번 붙여도 한 겹
check("END_KEYS 에 판단", "판단" in outgate.END_KEYS and outgate.END_KEYS.count("판단") == 1)
check("gate 한 겹", getattr(outgate.gate, "_judge", False) and not getattr(getattr(outgate.gate, "__wrapped__", None), "_judge", False))
text = BASE.replace("파일: 없음", "더 알아둘 것: 마감 날짜가 학사 일정과 하루 어긋나 그대로 보내면 혼선이 생겨요.\n더 알아둘 것: 글꼴은 학교 기본 글꼴이에요.\n파일: 없음") + "판단: 위험 | 마감 날짜가 학사 일정과 하루 어긋나 그대로 보내면 혼선이 생겨요."
rep = outgate.gate(text, title="안내문", rewrite=None)
check("보고에 judge", rep.get("judge", {}).get("kind") == "risk")
check("같은 말 더 알아둘 것 뺌", rep.get("more") == ["글꼴은 학교 기본 글꼴이에요."] or rep.get("more") == ["글꼴은 학교 기본 글꼴이에요"])
check("said 에 판단 줄 없음", "판단:" not in (rep.get("said") or ""))
check("지시문에 판단 규칙", "판단:" in outgate.prompt_rule() and outgate.prompt_rule().count("판단: (종류") == 1)
s = json.dumps(rep, ensure_ascii=False)
check("보고 전체 칸", (store_mod._report_full(s) or {}).get("judge", {}).get("label") == "위험")
check("끝남 카드 칸", (store_mod._report_card(s) or {}).get("judge", {}).get("label") == "위험")
rep2 = outgate.gate(BASE, title="안내문", rewrite=None)
check("판단 없으면 칸 없음", "judge" not in rep2 and "judge" not in (store_mod._report_card(json.dumps(rep2, ensure_ascii=False)) or {}))

# 5. 끄기
judge._conf = lambda: {"off": True}
check("끄면 지시 빠짐", "판단:" not in outgate.prompt_rule())
check("끄면 칸 빠짐", "judge" not in (store_mod._report_card(s) or {}))
check("끄면 gate 도 안 얹음", "judge" not in outgate.gate(text, title="안내문", rewrite=None))

print("judge-1210: %d 통과, %d 실패" % (ok, fail))
sys.exit(1 if fail else 0)
