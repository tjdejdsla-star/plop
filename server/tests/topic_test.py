"""plopfix-88: 주제 묶기 시험. python3 tests/topic_test.py"""
import os, sys, tempfile
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from store import Store, topic_of, FIX_TOPIC

known = ["플롭 고치기", "책장", "SHOP"]
assert topic_of("플롭고치기", known) == "플롭 고치기"          # 띄어쓰기만 다르면 있던 이름
assert topic_of("shop", known) == "SHOP"                       # 대소문자만 다르면 있던 이름
assert topic_of("  자격증  기본서 ", known) == "자격증 기본서"      # 새 주제
assert topic_of("", known, "책장 안내문 고쳐 줘") == "책장"  # AI 가 비워도 원문에 주제 이름이 있으면
assert topic_of("", known, "점심 메뉴 찾아 줘") is None
assert topic_of(None, []) is None

d = tempfile.mkdtemp()
s = Store(os.path.join(d, "plop.db"))
a = s.add_job(1, "r", "가 하기", "작업실", [], status="queued")
s.update_job(a, topic="책장")
b = s.add_job(1, "r", "나 하기", "작업실", [], status="queued", body="[플롭 고치기] 고쳐")
s.finish_job(a, "끝", None)
st = s.state()
assert st["done"][0]["topic"] == "책장", st["done"]
assert s.topics() == ["책장"]
s2 = Store(os.path.join(d, "plop.db"))                           # 다시 열면 옛 플롭 고치기 일에 주제가 채워진다
assert s2.job(b)["topic"] == FIX_TOPIC
assert [j.get("topic") for j in s2.state()["jobs"] if j["id"] == b] == [FIX_TOPIC]
print("topic_test 통과")
