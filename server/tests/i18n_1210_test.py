"""i18n-1210 시험 (AI·서버 안 부름). plop 폴더에서: python3 tests/i18n_1210_test.py"""
import json, os, sys, tempfile
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
os.environ["HUB_DATA"] = tempfile.mkdtemp()
os.environ["PLOP_LANG"] = "en"
import i18n

ok = fail = 0
def check(name, cond):
    global ok, fail
    if cond: ok += 1
    else:
        fail += 1; print("실패:", name)

loc = tempfile.mkdtemp()
i18n.LOCALES = loc
json.dump({"strings": {
    "그 일이 없어요.": "That job doesn't exist.",
    "하던 일 {1}개를 멈추고 닫았어요.": {"one": "Stopped and closed {1} running job.", "other": "Stopped and closed {1} running jobs."},
    "「{1}」보다 먼저 하게 그 앞으로 옮겼어요": "Moved it ahead of “{1}”",
    "{1} 에 새 판을 넣었어요.": "Installed the new version on {1}.",
    "아이폰": "iPhone",
    "검토를 마쳤어요": "Review done",
    "확인이 필요해요": "Needs your OK",
    "{1}일": "{1} days",
    "가장 잘 맞는 {1} 한도에 닿아 {2} 맡겼어요.": "The best match, {1}, hit its limit, so I handed this to {2}.",
}}, open(os.path.join(loc, "en.json"), "w"), ensure_ascii=False)

# 1. 언어 정하기
check("Mac 언어(PLOP_LANG)", i18n.home_lang() == "en")
check("모르는 언어는 영어", i18n._fit("fr") == "en" and i18n._fit("ko-KR") == "ko" and i18n._fit("en_US") == "en")
i18n.seen("ko")
check("앱이 보낸 언어를 기억", i18n.home_lang() == "ko")
check("기억이 파일에", json.load(open(os.path.join(os.environ["HUB_DATA"], "i18n.json")))["device"] == "ko")
check("한국어면 그대로", i18n.out("그 일이 없어요.") == "그 일이 없어요.")
tok = i18n.use("en")
check("요청 동안은 그 요청의 언어", i18n.lang() == "en" and i18n.home_lang() == "ko")
i18n.reset(tok)
check("요청이 끝나면 되돌림", i18n.lang() == "ko")
i18n.seen("en")

# 2. 옮기기
check("그대로 맞추기", i18n.out("그 일이 없어요.") == "That job doesn't exist.")
check("수 하나", i18n.out("하던 일 1개를 멈추고 닫았어요.") == "Stopped and closed 1 running job.")
check("수 여럿", i18n.out("하던 일 3개를 멈추고 닫았어요.") == "Stopped and closed 3 running jobs.")
check("틀 자리에 사용자 말", i18n.out("「학급 안내문」보다 먼저 하게 그 앞으로 옮겼어요") == "Moved it ahead of “학급 안내문”")
check("틀 자리 글도 사전에 있으면 옮김", i18n.out("아이폰 에 새 판을 넣었어요.") == "Installed the new version on iPhone.")
check("앞뒤 꾸밈", i18n.out("- 검토를 마쳤어요.") == "- Review done.")
check("여러 줄", i18n.out("검토를 마쳤어요\n확인이 필요해요") == "Review done\nNeeds your OK")
check("가운데 점으로 이은 글", i18n.out("검토를 마쳤어요 · 확인이 필요해요") == "Review done · Needs your OK")
check("영어·숫자는 그대로", i18n.out("plop 1.16") == "plop 1.16")
check("못 옮긴 글은 그대로", i18n.out("사전에 없는 글이에요") == "사전에 없는 글이에요")
m = i18n.misses()
check("못 옮긴 글 모음", "사전에 없는 글이에요" in m)

check("짧은 틀이 긴 글에 걸리지 않음", i18n.out("새 3일 동안 캐시를 37% 줄였어요 그리고 더") == "새 3일 동안 캐시를 37% 줄였어요 그리고 더")
check("짧은 틀은 짧은 글에서만", i18n.out("3일") == "3 days")
check("이름 뒤 조사 뗌", i18n.out("가장 잘 맞는 Gemini가 한도에 닿아 Claude에게 맡겼어요.") == "The best match, Gemini, hit its limit, so I handed this to Claude.")
check("반쯤만 옮겨지면 원문 그대로", i18n.out("검토를 마쳤어요\n이건 사전에 없는 꽤 긴 문장이라 옮길 수 없어요") == "검토를 마쳤어요\n이건 사전에 없는 꽤 긴 문장이라 옮길 수 없어요")

# 3. JSON 통째로
st = {"talk": [{"who": "hub", "text": "검토를 마쳤어요"}], "path": "~/Work/검토를 마쳤어요", "n": 3,
      "acts": [{"label": "확인이 필요해요", "id": "확인이 필요해요"}]}
d = i18n.deep(st)
check("값은 옮김", d["talk"][0]["text"] == "Review done" and d["acts"][0]["label"] == "Needs your OK")
check("경로·id 는 그대로", d["path"] == st["path"] and d["acts"][0]["id"] == "확인이 필요해요" and d["n"] == 3)
check("한국어면 통째로 그대로", i18n.deep(st, "ko") is st)

# 4. AI 지시
check("영어면 지시 붙음", "English" in i18n.ai_rule("en") and "다음:" in i18n.ai_rule("en"))
check("한국어면 지시 없음", i18n.ai_rule("ko") == "")
check("다른 언어도", "fr" in i18n.ai_rule("fr"))

# 5. 머리에서 언어
class Hd(dict):
    def get(self, k, d=None):
        return dict.get(self, k, d)
check("X-Plop-Lang", i18n.from_headers(Hd({"X-Plop-Lang": "ko-KR"})) == "ko")
i18n.seen("en")

# 6. 진짜 사전 파일이 있으면 틀이 모두 바르게 읽히는지
real = os.path.join(HERE, "locales", "en.json")
if os.path.exists(real):
    i18n.LOCALES = os.path.join(HERE, "locales")
    c = i18n.catalog("en")
    check("진짜 사전 읽힘", c and len(c["exact"]) + len(c["tpl"]) > 1000)
    bad = [k for k, v in json.load(open(real, encoding="utf-8"))["strings"].items()
           if isinstance(v, str) and sorted(set(i18n._HOLE.findall(k))) != sorted(set(i18n._HOLE.findall(v)))]
    check("자리 수가 원문과 같음 (%d개 다름)" % len(bad), not bad)
    if bad: print("  예:", bad[:5])

print("통과 %d, 실패 %d" % (ok, fail))
sys.exit(1 if fail else 0)
