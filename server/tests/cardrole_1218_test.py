# -*- coding: utf-8 -*-
"""과정·결과 카드 나눔(cardrole-1218): 옛 요약에서 못 한 것 떼기, 문장 끝 자르기, 단계 묶기."""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import _kit  # noqa: F401  진짜 도구 대신 빈 도구
import cardrole as c

bad = []


def check(name, ok):
    print(("  통과  " if ok else "  실패  ") + name)
    if not ok:
        bad.append(name)


check("못 한 것 떼기", c.split_missed("A 했어요. · 못 한 것: B · 직접 돌려 본 검토 반영했어요") == ("A 했어요. · 직접 돌려 본 검토 반영했어요", "B"))
check("붙은 것 없으면 그대로", c.split_missed("A 했어요.") == ("A 했어요.", ""))
s = "맥 뷰어 설명을 고쳤어요. 열림과 쪽 수는 같아요. 문서 자체는 그대로 두었어요."
check("문장 끝에서 자르기", c.cut(s, 30) == "맥 뷰어 설명을 고쳤어요. 열림과 쪽 수는 같아요.")
check("짧으면 그대로", c.cut(s, 200) == s)
check("첫 문장부터 길면 줄임표", c.cut("가" * 80, 60).endswith("…") and len(c.cut("가" * 80, 60)) == 60)
check("기계 글 알아보기", c.machine("처리함 (함께)") and not c.machine("두 곳을 키웠어요"))
check("보고 요약 먼저, 기계 글이면 옛 요약", c.head_of({"head": "처리함"}, "글자를 키웠어요. · 못 한 것: 없음") == "글자를 키웠어요.")
check("파일 종류 이름", c.file_kind("a/b.hwpx") == "한글 문서" and c.file_kind("x.md") == "글" and c.file_kind("x") == "파일")
check("메타 파일 수", c.files_meta([{"kind": "글"}, {"kind": "글"}]) == {"n": 2, "kind": "글"} and c.files_meta([]) is None)
plan = [{"t": "읽기", "s": "d", "dur_ms": 120000}, {"t": "쓰기", "s": "c"}]
det = [{"index": 0, "notes": [{"at": 0, "t": "요청 접수 · 바로 준비 중"}, {"at": 0, "t": "자동 허용: 읽기"}, {"at": 0, "t": "안내 읽기"}]},
       {"index": 1, "notes": [{"at": 0, "t": "못 한 것: 메일"}]}]
ph, now = c.phases_of(plan, det)
check("단계: 걸음은 접수 줄을 빼고 셈", ph[0]["steps"] == 2 and ph[0]["time"] == "2분")
check("단계: 허락·못 한 것 줄은 보이지 않음", [i["text"] for i in ph[0]["items"]] == ["안내 읽기"] and ph[1]["items"] == [])
check("단계: 지금 하는 단계", now == 1 and ph[1].get("now") is True and "time" not in ph[1])

# 12-18 완결된 요약·과정 설명
class St(dict):
    def get(self, k, d=None): return dict.get(self, k, d)
    def set(self, k, v): self[k] = v
    def tool_calls(self, jid, n): return [{"tool": "Bash", "input": "ls ~/x", "result": "a", "step_idx": 0, "started": 5}]
c.SYNC = True
asked = []
def fake(jid, prompt):
    asked.append(prompt)
    if "결과 요약이에요" in prompt:
        return "글꼴 문제를 찾아 적었어요."
    return '{"plan": "두 단계로 하기로 했어요.", "steps": ["안내를 읽고 설치가 안 된 것을 알았어요.", "~/x 를 고쳤어요."]}'
c._light = fake
st = St()
long1 = "가" * 70 + "했어요. 나머지예요."
check("짧은 앞 문장은 그대로", c.fit(st, "앞 문장이에요. " + "다" * 70 + "요.", 60, 1) == "앞 문장이에요.")
check("첫 문장부터 넘치면 가벼운 모델 글", c.fit(st, long1, 60, 1) == "글꼴 문제를 찾아 적었어요." and len(asked) == 1)
check("한 번 만든 것은 다시 묻지 않음", c.fit(st, long1, 60, 1) == "글꼴 문제를 찾아 적었어요." and len(asked) == 1)
check("모델이 없으면 첫 문장 그대로(줄임표 없음)", c.fit(None, long1, 60) == "가" * 70 + "했어요.")
check("대화방 60자 안팎", c.fit(None, "가" * 66 + "요.", 60) == "가" * 66 + "요.")
check("결과를 옮긴 단계 말은 과정에서 뺌", c._is_result("글꼴이 바뀌어 굵은 글씨가 가늘어진다고 적었어요", "맥에 없는 글꼴이 바뀌어 굵은 글씨가 가늘어진다고 적었어요."))
j = {"id": 9, "status": "done", "raw": "설치해 줘", "notes": []}
p = c.process_of(type("S", (St,), {"q": lambda self, *a: []})(), j, {"said": "결과 글이에요."}, plan, det, 0, 100)
names = [x["name"] for x in p["phases"]]
check("기획 단계가 맨 앞", names == ["기획", "읽기", "쓰기"] and p["phases"][0]["kind"] == "plan" and p["step_now"] == 2)
check("단계 설명은 모델 글, 경로 든 글은 버리고 단계 말로", p["phases"][0]["desc"] == "두 단계로 하기로 했어요."
      and p["phases"][1]["desc"] == "안내를 읽고 설치가 안 된 것을 알았어요." and "desc" not in p["phases"][2])
check("작업 기록에 결과 글을 싣지 않음", "text" not in p.get("log", {}))
c._light = lambda jid, prompt: None
check("모델이 없으면 기획은 단계 이름으로", c.plan_phase({}, plan, det)["desc"] == "읽기부터 쓰기까지 2단계로 나눠 하기로 했어요.")

print("실패 %d" % len(bad))
sys.exit(1 if bad else 0)
