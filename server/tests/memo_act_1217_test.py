"""1217: 메모 적용 단추 이름은 메모 단계에 맞게(act). 없으면 '지금 하기'."""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import memo

assert memo.parse('{"step": "권한 읽기", "act": "권한 확인하기"}')["act"] == "권한 확인하기"
assert memo.parse('{"step": "권한 읽기"}')["act"] == ""
m = {"id": 7, "think": json.dumps({"step": "스킬 출처와 권한 읽기", "act": "설치하기"}, ensure_ascii=False)}
assert memo.need_of(m)["acts"][0]["label"] == "설치하기"
m["think"] = json.dumps({"step": "스킬 출처와 권한 읽기"}, ensure_ascii=False)
assert memo.need_of(m)["acts"][0]["label"] == "지금 하기"
m["think"] = json.dumps({"step": "도식 스킬 설치하기", "needs": ["install"]}, ensure_ascii=False)
assert memo.who(m) == "ask"     # 스킬 설치는 내일 알려 주기가 아니라 맡기기
m["think"] = json.dumps({"step": "교실 프로젝터 설치하기", "needs": []}, ensure_ascii=False)
assert memo.who(m) == "mine"
print("모두 통과 (6개)")
