"""12-03 공식 기준표: Claude 일에서 Fable 은 어렵고 큰 설계·판단과 '모자라서 다시 하는' 어려운 일에만, 나머지는 Opus/Sonnet."""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import route

class Eng:
    type, name, label, conf = "claude_code", "claude", "Claude", {}
    def models(self):
        return ["fable", "opus", "sonnet", "haiku"]
    def available(self):
        return True

e = Eng()
fails = 0
def ok(name, got, want):
    global fails
    flag = "ok " if got == want else "BAD"
    if got != want:
        fails += 1
    print(flag, name, "->", got, "(want %s)" % want)

mf, ef = route.model_for, route.effort_for
ok("가벼운 일", mf(e, "simple", 2), "sonnet")
ok("보통 코드", mf(e, "code", 3), "opus")
ok("어려운 코드", mf(e, "code", 4), "opus")
ok("어렵고 큰 코드", mf(e, "code", 5), "opus")
ok("어렵고 큰 설계·판단", mf(e, "think", 5), "fable")
ok("어려운 설계(크지 않음)", mf(e, "think", 4), "opus")
ok("검토에서 모자라 다시 하는 어려운 일", mf(e, "code", 4, stuck=True), "fable")
ok("모자라 다시 하는 쉬운 일", mf(e, "write", 3, stuck=True), "opus")
ok("대화는 빠른 모델 길", mf(e, "think", 5, role="talk") != "fable", True)
ok("종류 모름", mf(e, None, None), "opus")
ok("노력 보통 Opus", ef(e, 3, "opus"), "high")
ok("노력 쉬운 Opus", ef(e, 2, "opus"), "high")
ok("노력 어려운 Opus", ef(e, 4, "opus"), "xhigh")
ok("노력 Fable", ef(e, 5, "fable"), "high")
r = route.request("새 기능 설계와 구조 전체 기획", role="work", need="think", size="heavy", level="hard")
ok("요청 등급 (어렵고 큰)", r["level"], 5)
print("FAIL %d" % fails if fails else "ALL OK")
sys.exit(1 if fails else 0)
