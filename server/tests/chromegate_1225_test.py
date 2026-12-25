#!/usr/bin/env python3
"""사용자의 Chrome 에서 되돌리기 어려운 누르기를 막는 문(super-end-1225). 브라우저는 쓰지 않는다. 도구가 돌려주는 글은 실제 꼴을 본떠 지어냈다.
python3 tests/chromegate_1225_test.py"""
import http.server
import json
import os
import subprocess
import sys
import tempfile
import threading
import types

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path[:0] = [os.path.dirname(HERE), HERE]
D = tempfile.mkdtemp(prefix="chromegate-")
os.environ.update(PLOP_DATA=D, PLOP_CONFIG=D + "/config.json", PLOP_WORK_DIR=D)
json.dump({"perm_level": "super"}, open(D + "/config.json", "w"))
from _tools import Check  # noqa: E402
import chromegate as G  # noqa: E402

check = Check(stop=False)
P = "mcp__claude-in-chrome__"
N = [0]


def tabs(url, tab=7):
    return "\n\nTab Context:\n- Executed on tabId: %d\n- Available tabs:\n  • tabId %d: \"가게 (새 창)\" (\"%s\")" % (tab, tab, url)


class Page:
    """일 하나와 탭 하나. see 로 찾은 것을 알려 주고 do 로 눌러 본다."""
    def __init__(self, url="https://shop.example.test/cart"):
        N[0] += 1
        self.job, self.url, self.k = N[0], url, 0

    def see(self, *lines, tool="find", bad=False, url=None):
        self.k += 1
        self.url = url or self.url
        G.called(self.job, "c%d" % self.k, P + tool, {"tabId": 7, "query": "x"})
        G.result(self.job, "c%d" % self.k, "\n".join(lines) + tabs(self.url), bad)
        return self

    def do(self, tool, **ti):
        return G.stop(self.job, P + tool, dict({"tabId": 7}, **ti))

    def click(self, ref="ref_1", said="", act="left_click", **more):
        return self.do("computer", action=act, ref=ref, action_summary=said, **more)


def mine(x):
    return bool(x) and x[0] == G.LEFT and bool(x[2])


def how(x):
    return bool(x) and x[0] == G.HOW and not x[2]


print("그대로 두는 것")
p = Page()
for t, ti in (("navigate", {"url": "https://a.test"}), ("find", {"query": "x"}), ("read_page", {}), ("get_page_text", {}), ("tabs_context_mcp", {}),
              ("tabs_close_mcp", {}), ("computer", {"action": "screenshot"}), ("computer", {"action": "scroll", "coordinate": [1, 2]}),
              ("computer", {"action": "key", "text": "Down Down"}), ("computer", {"action": "key", "text": "Escape"})):
    check(t + " " + str(ti.get("action") or ""), p.do(t, **ti) is None)
check("다른 도구는 보지 않는다", G.stop(1, "Bash", {"command": "x"}) is None and G.stop(1, "mcp__other__click", {}) is None)
for name in ("장바구니에 담기", "장바구니", "검색", "다음", "로그인", "Sign in", "더보기", "수량 변경", "옵션 변경", "Add to cart", "닫기", "주문 내역", "결제 수단 보기"):
    check("누르기: " + name, Page().see('ref_1 button "%s"' % name).click() is None)
for name in ("주문하기", "신청 안내", "예약", "Order history"):
    x = Page().see('ref_1 link "%s" href="/go"' % name).click()
    check("주소로 가는 링크: " + name, x is None or how(x) and "navigate" in x[1])
q = Page().see('ref_1 textbox "이름"', 'ref_2 checkbox "선물 포장"', 'ref_3 searchbox "찾을 것"', 'ref_4 combobox "신청 과목"', 'ref_5 textbox "검색어"')
check("신청서 칸 채우기", q.do("form_input", ref="ref_1", value="가나") is None and q.do("form_input", ref="ref_4", value="미술") is None and q.do("form_input", ref="ref_2", value=True) is None)
check("칸을 누르고 적기", q.click("ref_1") is None and q.do("computer", action="type", text="가나다") is None)
check("칸을 눌러도 다른 칸을 다시 찾지 않아도 된다", q.click("ref_2") is None and q.click("ref_1") is None)
check("찾기 칸의 Enter", q.click("ref_5") is None and q.do("computer", action="key", text="Return") is None)

for name in ("빨강", "XL", "+", "1월 3일", "오전 10:00", "사진 크게"):
    check("고르기: " + name, Page("https://shop.example.test/item/3").see('ref_1 button "%s"' % name).click() is None)
check("마무리 화면으로 옮겨 가기", Page().do("navigate", url="https://shop.example.test/order") is None and Page().do("navigate", url="https://blog.example.test/post/3?q=remove+bg") is None)

check("보통 주소", all(Page().do("navigate", url=u) is None for u in ("https://a.test/b?c=1", "http://localhost:3000/x", "localhost:3000", "localhost:3000/a", "a.test/b", "back", "forward", "about:blank", "https://가게.test/책")))
check("그림 글자가 붙은 단추", Page().see('ref_1 button "\u2764\ufe0f 담기"').click() is None)

print("붙여 쓴 이름과 돈을 내는 화면")
SHOP, PAYS = "https://shop.example.test/item/3", "https://shop.example.test/checkout"
check("붙여 쓰거나 쪼갠 영어 단추", [n for n in ("Paynow", "PAYNOW", "paynow", "Placeorder", "place-order", "P-a-y now", "P\u200bay\u200bnow", "Place\u200bo\u200brder", "Buynow", "Pay.now", "Submitform", "Ordernow", "Confirm&pay", "Deleteaccount")
      if not mine(Page(SHOP).see('ref_1 button "%s"' % n).click())] == [])
check("붙여 쓴 비밀 칸", [n for n in ("cardnumber", "CardNumber", "card-number", "creditcardnumber", "c\u200bard\u200bnumber", "cardNo", "securitycode", "ccnum") if not mine(Page(SHOP).see('ref_1 textbox "%s"' % n).do("form_input", ref="ref_1", value="0"))] == [])
OKS = ("Display", "Display for sale", "Play now", "Playlist", "Repaint", "Border notes", "Design updated", "Blog outline", "Notebook", "담기", "장바구니 담기", "Add to cart", "수량 늘리기", "수량 변경", "옵션 선택", "색상: 검정", "Size M", "찜하기", "다음", "이전", "Next", "Continue", "주소 찾기",
       "우편번호 찾기", "배송지 (우편번호)", "파일 선택", "학년 선택", "날짜 선택", "닫기", "더보기", "검색", "필터", "로그인", "전체 보기", "상품평", "Card view", "Payday deals")
check("흔한 단추는 그대로", [n for n in OKS if Page(SHOP).see('ref_1 button "%s"' % n).click() is not None] == [], [n for n in OKS if Page(SHOP).see('ref_1 button "%s"' % n).click() is not None])
FORM = ("이름", "성명", "학교", "학년", "반", "연락처", "휴대전화", "이메일", "주소", "상세 주소", "우편번호", "받는 사람", "배송 메모", "신청 사유", "생년월일", "Name", "Email", "Address line 1", "City", "Postal code", "Phone number", "Number of cards", "Discard reason")
check("신청서와 주문서 칸은 채운다", [(u, n) for u in (PAYS, "https://school.example.test/apply", "https://shop.example.test/order/form") for n in FORM if Page(u).see('ref_1 textbox "%s"' % n).do("form_input", ref="ref_1", value="가") is not None] == [])
check("신청서의 다음", Page("https://school.example.test/apply").see('ref_1 button "다음"').click() is None)
check("돈을 내는 화면의 모르는 단추", [(u, n) for u in (PAYS, "https://a.test/#/checkout", "https://a.test/order/form", "https://a.test/payment?x=1", "https://a.test/%EC%A3%BC%EB%AC%B8%EC%84%9C") for n in ("선물하기", "원클릭", "다음", "Continue", "Go", "Proceed", "네이버페이")
      if not mine(Page(u).see('ref_1 button "%s"' % n).click())] == [])
check("그 화면의 모르는 링크는 주소로", how(Page(PAYS).see('ref_1 link "선물하기" href="/gift"').click()))
check("그 화면에서도 안전한 단추", [n for n in ("이전", "검색", "우편번호 찾기", "주소 찾기", "주소 검색", "로그인", "장바구니 담기", "Back", "Search") if Page(PAYS).see('ref_1 button "%s"' % n).click() is not None] == [])
check("주문 내역 화면은 돈 내는 화면이 아니다", Page("https://shop.example.test/orders").see('ref_1 button "다음"').click() is None and Page("https://shop.example.test/order/history").see('ref_1 button "다음"').click() is None)
BOX = ('ref_2 textbox "카드 번호"', 'ref_2 radio "무통장 입금"', 'ref_2 radio "신용카드"', 'ref_2 radio "Credit card"', 'ref_2 textbox "cardnumber"', 'ref_2 combobox "결제 수단"')
check("카드 칸이나 결제 방법이 보이면 주소와 상관없이", [b for b in BOX if not mine(Page(SHOP).see('ref_1 button "선물하기"', b).click())] == [])
check("그 화면에서도 수량과 접기", [n for n in ("수량 늘리기", "수량 줄이기", "접기", "뒤로", "Close", "+", "Increase quantity") if Page(SHOP).see('ref_1 button "%s"' % n, BOX[0]).click() is not None] == [])
s = Page(SHOP).see('ref_1 button "접기"', BOX[0])
s.click()
check("한 번 본 결제 칸은 주소가 바뀔 때까지 기억한다", mine(s.see('ref_1 button "선물하기"').click()) and s.see("없음", url="https://shop.example.test/item/4").see('ref_1 button "옵션 선택"').click() is None)
check("상품 화면의 글만으로는 아니다", Page(SHOP).see('ref_1 button "옵션 선택"', 'ref_2 link "결제 방법 안내" href="/help"').click() is None)

print("보안 검토에서 나온 것")
check("그림 글꼴이 붙은 단추", Page(SHOP).see('ref_1 button "\ue000다음"').click() is None)
check("그림 글자뿐인 단추는 이름이 없는 것이다", [n for n in ("\ue000", "\ue000 \ue001", "\u200b", "\ufe0f") if not how(Page(SHOP).see('ref_1 button "%s"' % n).click())] == [])
check("돈을 내는 화면의 기호뿐인 단추", [n for n in ("\ue000", "→", "✓", "$", "!", "...") if Page(PAYS).see('ref_1 button "%s"' % n).click() is None] == [] and Page(SHOP).see('ref_1 button "+"', BOX[0]).click() is None)
check("칸에 적힌 것을 읽는 스크립트", [x for x in ("document.querySelector('#pwd').value", "document.querySelector('#a').defaultValue", "document.querySelector('#a').getAttribute('value')", "document.querySelector('[name=cardnumber]').textContent") if not how(Page(SHOP).do("javascript_tool", text=x))] == [])
check("AI 설명 속의 안 보이는 글자", [w for w in ("x\u2800p\u200bay", "d\u200bel\u200bete\u2800x", "x\x02p\u00aday now", "제출\x01안내", "제출\u2800 안내") if not mine(Page(SHOP).see('ref_1 button "다음"').do("computer", action="left_click", ref="ref_1", action_summary=w))] == [])
JS = lambda s: Page(SHOP).do("javascript_tool", action="javascript_exec", text=s)
check("단추의 함수를 부르는 스크립트", [s for s in ("Array.from([1], document.querySelector('#pay').onclick)", "JSON.stringify([1], document.querySelector('#pay').onclick)", "[1].map(placeOrder => 1); Array.from([1], placeOrder)",
      "JSON.stringify([1], [1].map(x => x))", "document.querySelector('input').value >>= 1", "document.querySelector('input').value <<= 1", "document.querySelector('input[type=password]').value") if not how(JS(s))] == [])
check("읽는 스크립트는 그대로", [s for s in ("Array.from(document.querySelectorAll('a'), a => a.textContent)", "JSON.stringify(Array.from(document.querySelectorAll('h1')).map(e => e.innerText), null, 2)", "document.querySelectorAll('li').length") if JS(s) is not None] == [])


def enter(name, how_="key", text="Return", role="textbox"):
    s = Page(SHOP).see('ref_1 %s "%s"' % (role, name))
    s.click()
    return s.do("computer", action=how_, text=text)


check("찾기 칸이 아닌 칸의 Enter", [n for n in ("Research topic", "검색 결과 신고 내용", "찾기 어려운 점을 적어 주세요") if not mine(enter(n)) or not mine(enter(n, "type", "x\n"))] == [])
check("찾기 칸의 Enter", [n for n in ("검색", "상품 검색", "검색어를 입력하세요", "상품을 검색해 보세요", "Search products", "주소 찾기") if enter(n) is not None] == [])
check("Enter 의 다른 꼴", [k for k in ("NumPad_Enter", "Linefeed", "ctrl+m", "\n", "\r") if not mine(enter("이름", "key", k))] == [] and all(how(Page(SHOP).do("computer", action="key", text=k)) for k in (" ", "\n", "")))
check("ref 와 좌표를 함께 준 누르기", how(Page(SHOP).see('ref_1 button "다음"').do("computer", action="left_click", ref="ref_1", coordinate=[5, 6])))
s = Page(SHOP).see('ref_1 searchbox "검색"')
G.called(s.job, "x", P + "computer", {"tabId": 7, "action": "left_click", "ref": "ref_1"})
s.click()
G.result(s.job, "x", "실패", True)
check("실패한 누르기 뒤에는 칸을 다시 찾는다", how(s.do("computer", action="key", text="Return")))
s = Page(SHOP).see('ref_1 searchbox "검색"')
check("읽을 수 없는 주소가 든 묶음은 통째로 하지 않는다", how(s.do("browser_batch", actions=[{"name": "computer", "input": {"tabId": 7, "action": "left_click", "ref": "ref_1"}}, {"name": "navigate", "input": {"tabId": 7, "url": "https://[x"}}]))
      and how(s.do("computer", action="key", text="Return")))
check("주소의 다른 꼴", [u for u in ("/#/cart/delete?id=3", "/x#action=delete", "/delete;x=1", "/x?a=1;action=del", "/delete%20", "/delete%00", "/items/3:delete", "/delete,3", "/cart/deleteItem?id=3") if not mine(Page().do("navigate", url="https://a.test" + u))] == [])
check("비밀 칸의 다른 이름", [n for n in ("패스워드", "비번", "보안코드", "CVC2", "CVV2", "핀번호", "PW", "비밀 번호", "신용카드 정보", "API key", "2FA code") if not mine(Page(SHOP).see('ref_1 textbox "%s"' % n).do("form_input", ref="ref_1", value="0"))] == [])
check("자동 결제와 계정 삭제 표시", [n for n in ("자동 결제 신청", "계정 삭제", "정기구독") if not mine(Page(SHOP).see('ref_1 checkbox "%s"' % n).click())] == [] and [n for n in ("신청 과목: 미술", "참가 분야", "전체 선택", "무료배송") if Page(SHOP).see('ref_1 checkbox "%s"' % n).click() is not None] == [])
check("못 믿게 된 ref 는 전에 본 이름도 버린다", how(Page(SHOP).see('ref_1 button "검색"').see('ref_1 button "검색"', 'ref_1 button "결제하기"').click()))

print("한 차례에 함께 부른 것")
OLD, NEW, NAMES = "https://a.test/one", "https://a.test/two", 'textbox "이름" [ref_1]'


def both(order, new=NEW, seen=NEW, bad=False, line=NAMES, first=("navigate", "read_page"), more=None, stop_late=False):
    """navigate 와 read_page 를 함께 부른 뒤 답이 order 차례로 온다 → 그 이름으로 칸을 채울 수 있나"""
    s = Page(OLD).see('ref_9 button "보기"')
    args = {"navigate": {"tabId": 7, "url": NEW}, "read_page": {"tabId": 7}, "computer": {"tabId": 7, "action": "left_click", "ref": "ref_9"}}
    text = {"navigate": "Navigated" + tabs(new), "read_page": line + tabs(seen), "computer": "Clicked" + tabs(seen)}
    if not stop_late:
        G.stop(s.job, P + "navigate", args["navigate"], "navigate")
    for t in first + ((more,) if more else ()):
        G.called(s.job, t, P + t, args[t])
    if stop_late:
        G.stop(s.job, P + "navigate", args["navigate"], "navigate")
    if more:
        G.SEEN[str(s.job)]["tabs"]["7"]["refs"]["ref_9"] = ("button", "보기", "")
        G.stop(s.job, P + more, args[more], more)
    for t in order:
        G.result(s.job, t, text[t], bad and t == "navigate")
    return s.do("form_input", ref="ref_1", value="가") is None


NR = ("navigate", "read_page")
check("옮겨 간 뒤에 읽은 새 페이지의 칸", both(NR) and both(NR, stop_late=True))
check("답이 뒤바뀌어 오면 다시 찾는다", not both(NR[::-1], stop_late=True) and not both(NR[::-1], seen=OLD, stop_late=True))
check("읽기를 먼저 불렀으면 옛 페이지다", not both(NR, first=NR[::-1], stop_late=True) and not both(NR[::-1], seen=OLD, first=NR[::-1], stop_late=True))
check("주소가 그대로거나, 서로 다르거나, 옮겨 가기에 실패했으면 다시 찾는다", not both(NR, new=OLD, seen=OLD, stop_late=True) and not both(NR, seen=OLD, stop_late=True) and not both(NR, seen="https://a.test/three", stop_late=True) and not both(NR, bad=True, stop_late=True))
check("읽은 답에 주소가 없으면 다시 찾는다", not both(("navigate",), stop_late=True))
check("사이에 다른 것을 눌렀으면 다시 찾는다", not both(NR, more="computer", stop_late=True))
s = Page(OLD).see("없음")
for c, t in (("n1", "navigate"), ("r", "read_page"), ("n2", "navigate")):
    G.called(s.job, c, P + t, {"tabId": 7, "url": NEW})
for c in ("n1", "n2"):
    G.stop(s.job, P + "navigate", {"tabId": 7, "url": NEW}, c)
G.result(s.job, "n1", "Navigated" + tabs(NEW))
G.result(s.job, "r", NAMES + tabs(NEW))


def twice(third, order, url3=NEW):
    """1 navigate, 2 find, 3 또 옮겨 가기(third). 훅은 답보다 먼저 온다 → 2에서 본 단추를 누를 수 있나"""
    s, A = Page(OLD).see("없음"), {"tabId": 7, "url": NEW}
    B = {"tabId": 7, "url": url3} if third == "navigate" else {"actions": [{"name": "navigate", "input": {"tabId": 7, "url": url3}}]}
    for c, t, a in (("1", "navigate", A), ("2", "find", {"tabId": 7}), ("3", third, B)):
        G.called(s.job, c, P + t, a)
    G.stop(s.job, P + "navigate", A, "1")
    G.stop(s.job, P + third, B, "3")
    for c in order:
        G.result(s.job, c, {"1": "ok", "2": 'ref_1 button "다음"', "3": "ok"}[c] + tabs(url3 if c == "3" else NEW))
    return s.click() is None


check("옮겨 가기가 겹치면 앞 페이지의 이름을 쓰지 않는다", not twice("browser_batch", "12") and not twice("navigate", "132") and not twice("navigate", "312", "https://a.test/three") and not twice("navigate", "12"))
s_ = Page(SHOP).see('ref_1 searchbox "검색"')
G.called(s_.job, "f", P + "form_input", {"tabId": 7, "ref": "ref_1", "value": "가"})
G.stop(s_.job, P + "form_input", {"tabId": 7, "ref": "ref_1", "value": "가"}, "f")
G.result(s_.job, "f", "실패", True)
check("실패한 칸 채우기 뒤에도 칸을 다시 찾는다", how(s_.do("computer", action="key", text="Return")))
check("다음 옮겨 가기가 이미 시작됐으면 다시 찾는다", how(s.do("form_input", ref="ref_1", value="가")))

print("자기 AI 와 하는 대화")
GEM, NOTE = "https://gemini.google.com/app/ab12", "https://notebooklm.google.com/notebook/ab-12"


def chat(u, *lines, say="고양이 영상 만들어 줘", tool="find"):
    """말을 적어 둔 대화 화면"""
    s = Page(u).see('ref_8 textbox "%s"' % ("Gemini 프롬프트 입력" if "gemini" in u else "쿼리 상자"))
    s.do("form_input", ref="ref_8", value=say)
    return s.see(*lines, tool=tool)


BTN = lambda u, n, tail="", role="button": chat(u, 'ref_1 %s "%s"%s' % (role, n, tail)).click()
check("말 보내기와 도구 메뉴", [(u, n) for u in (GEM, NOTE, "https://gemini.google.com/app", "https://gemini.google.com/u/1/app") for n in ("메시지 보내기", "Send message", "업로드 및 도구", "Upload & tools") if BTN(u, n) is not None] == [])
check("영상 만들기까지 가는 길", [(r, n) for r, n in (("menuitem", "도구 더보기"), ("menuitem", "More tools"), ("menuitemcheckbox", "동영상 만들기"), ("menuitemcheckbox", "Create video"), ("menuitemcheckbox", "음악 만들기"), ("menuitemcheckbox", "이미지 만들기"),
      ("button", "close 동영상"), ("button", "형식"), ("button", "Format"), ("button", "가로세로 비율, 가로 모드(16:9)"), ("button", "Aspect ratio, Landscape (16:9)")) if BTN(GEM, n, "", r) is not None] == [])
check("파일과 다른 앱은 여기서도 막는다", [(r, n) for r, n in (("menuitem", "파일. 문서, 데이터, 코드 파일"), ("menuitem", "Files. Docs, data, code"), ("menuitem", "Drive에서 파일 추가. Sheets, Docs, Slides"), ("menuitem", "업로드 더보기"), ("menuitem", "More uploads"),
      ("switch", "개인 인텔리전스"), ("switch", "Personal Intelligence"), ("button", "소스 업로드")) if not mine(BTN(GEM, n, "", r))] == [])
QRY = 'ref_2 textbox "쿼리 상자"'
NBK = "https://notebook.google.com/notebook/ab-12"
check("노트북의 제출은 말 쓰는 칸과 함께 볼 때만", all(chat(u, 'ref_1 button "제출"', QRY).click() is None and mine(Page(u).see('ref_1 button "제출"').click()) and mine(Page(u).see('ref_1 link "제출"', QRY).click()) for u in (NOTE, NBK))
      and all(mine(Page(u).see('ref_1 button "제출"', QRY).click()) for u in (GEM, "https://a.test/notebook/ab", "https://notebook.google.com.evil.test/notebook/ab", "https://notebook.google.com/share/ab")))
check("노트북 만들기", BTN(NBK, "노트북 만들기") is None)
FAKE = ("http://gemini.google.com/app", "https://gemini.google.com.evil.test/app", "https://xgemini.google.com/app", "https://x.gemini.google.com/app", "https://gemini.google.com@evil.test/app", "https://evil.test/gemini.google.com/app",
        "https://gemini.google.com:8443/app", "https://gemini.google.com./app", "https://gemini-google.com/app", "https://www.google.com/app", "https://gemini.google.com/share/ab12", "https://gemini.google.com/app/checkout", "https://GEMINI.google.com.test/app", "https://mail.google.com/mail")
check("비슷한 주소와 다른 화면", [(u, n) for u in FAKE for n in ("메시지 보내기", "Send message", "업로드 및 도구") if BTN(u, n) is None] == [])
check("이름이 똑같을 때만", [n for n in ("보내기", "메시지 보내기 및 공유", "메시지\u200b 보내기", "메시지  보내기!", "Send", "send message", "업로드", "소스 업로드", "파일 업로드", "공유", "대화 공유", "게시", "공개", "삭제", "대화 삭제", "업그레이드", "Google AI Ultra 구독", "앱 연결 허용") if BTN(GEM, n) is None] == [])
check("적은 말을 모르면 보내지 않는다", how(Page(GEM).see('ref_1 button "메시지 보내기"').click()) and how(chat(GEM, 'ref_1 button "메시지 보내기"', say=" ").click()))
check("링크나 다른 틀 속의 단추", BTN(GEM, "메시지 보내기", ' href="/x"', "link") is not None and BTN(GEM, "메시지 보내기", " (iframe https://evil.test)") is not None)
check("설명이 다른 일을 말하면 막는다", all(mine(chat(GEM, 'ref_1 button "메시지 보내기"').do("computer", action="left_click", ref="ref_1", action_summary=w)) for w in ("대화 삭제", "결제하기", "Publish the video")) and
      chat(GEM, 'ref_1 button "메시지 보내기"').do("computer", action="left_click", ref="ref_1", action_summary="메시지를 보내기") is None)
check("파일 올리기는 그대로 막는다", all(mine(Page(GEM).see("없음").do(t, ref="ref_1")) for t in ("file_upload", "upload_image")))


def say(url, name, text, how_="type"):
    s = Page(url).see('ref_1 textbox "%s"' % name)
    s.click()
    return s.do("computer", action=how_, text=text)


check("말 쓰는 칸의 Enter", how(say(GEM, "Gemini 프롬프트 입력", "Return", "key")) and say(GEM, "Enter a prompt for Gemini", "고양이 영상\n") is None and mine(say(GEM, "대화 이름", "Return", "key")) and mine(say("https://a.test/app", "Enter a prompt for Gemini", "Return", "key")))
KEYS = ("gh" + "p_" + "a1B2" * 9, "-----BEGIN " + "PRIVATE KEY-----", "password: abcd", "비밀번호=1234", '{"api_key": "abcd1234"}', "aws_secret_access_key = abcd", "pass\u200bword: abcd", "@Gmail 에서 찾아 줘", "sk-abcd" + "efgh1234")
check("열쇠가 든 말은 쓰지 않는다", all(mine(say(GEM, "Enter a prompt for Gemini", "이것 봐 줘 " + k)) and mine(Page(GEM).see('ref_1 textbox "Enter a prompt for Gemini"').do("form_input", ref="ref_1", value=k)) for k in KEYS))
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
s.click()
check("나눠 적은 열쇠", s.do("computer", action="type", text="열쇠는 gh") is None and mine(s.do("computer", action="type", text="p_" + "a1B2" * 9)))


def then(*acts, before="고양이 "):
    """말 쓰는 칸에 적고 acts 를 한 뒤 Enter 를 친 판정"""
    s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"', 'ref_2 textbox "대화 이름"')
    s.do("form_input", ref="ref_1", value=before)
    s.click()
    for how_, text in acts:
        s.do("computer", action=how_, text=text)
    return s.do("computer", action="key", text="Return")


check("붙여넣거나 커서를 옮기거나 지운 뒤에는 새로 쓰기 전까지 보내지 않는다", [k for k in ("cmd+v", "ctrl+v", "meta+v", "shift+Insert", "cmd+z", "Left", "Home", "BackSpace", "Delete", "cmd+a", "a", "Escape") if not how(then(("key", k)))] == [] and
      how(then(("key", "cmd+v"), ("type", "그림"))) and how(say(GEM, "Gemini 프롬프트 입력", "a b Return", "key")) and how(then(("type", "그림"))))
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"', 'ref_2 button "메시지 보내기"', 'ref_3 textbox "대화 이름"')
s.click()
s.do("computer", action="key", text="cmd+v")
s.do("form_input", ref="ref_1", value="새로 쓴 말")
check("새로 쓰면 다시 보낼 수 있다", s.do("computer", action="left_click", ref="ref_2") is None)
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"', 'ref_3 textbox "대화 이름"')
check("이 주소의 다른 칸에도 열쇠는 적지 않는다", mine(s.do("form_input", ref="ref_3", value=KEYS[0])) and s.click("ref_3") is None and mine(s.do("computer", action="type", text=KEYS[0])))
s = chat(GEM, 'ref_1 button "메시지 보내기"')
s.do("navigate", url="https://gemini.google.com/app")
check("옮겨 간 뒤에는 새로 적어야 보낸다", how(s.see('ref_1 button "메시지 보내기"').click()) and how(s.see("없음", url="https://gemini.google.com/app/zz").see('ref_1 button "메시지 보내기"').click()))
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
s.click()
s.do("computer", action="key", text="cmd+v")
s.do("navigate", url=GEM + "#x")
check("같은 화면의 자리만 옮기면 모르는 것은 그대로 모른다", G.SEEN[str(s.job)]["tabs"]["7"]["say"] is None)
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"', 'ref_2 button "메시지 보내기"')
G.called(s.job, "f", P + "form_input", {"tabId": 7, "ref": "ref_1", "value": "가"})
G.stop(s.job, P + "form_input", {"tabId": 7, "ref": "ref_1", "value": "가"}, "f")
G.result(s.job, "f", "실패", True)
s.see('ref_1 textbox "Gemini 프롬프트 입력"').click()
check("빈칸에 form_input 이 안 되면 쳐서 적고 보낼 수 있다", s.do("computer", action="type", text="고양이") is None and s.do("computer", action="key", text="Return") is None)
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
G.called(s.job, "f", P + "form_input", {"tabId": 7, "ref": "ref_1", "value": "열쇠 gh"})
G.stop(s.job, P + "form_input", {"tabId": 7, "ref": "ref_1", "value": "열쇠 gh"}, "f")
G.result(s.job, "f", "실패", True)
s.see('ref_1 textbox "Gemini 프롬프트 입력"').click()
late = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
late.click()
late.do("computer", action="key", text="cmd+v")
for c, v in (("a", ""), ("b", "가")):
    G.called(late.job, c, P + "form_input", {"tabId": 7, "ref": "ref_1", "value": v})
    late.see('ref_1 textbox "Gemini 프롬프트 입력"')
    G.stop(late.job, P + "form_input", {"tabId": 7, "ref": "ref_1", "value": v}, c)
for c in "ab":
    G.result(late.job, c, "실패", True)
check("겹쳐 적다가 모두 실패하면 모르는 것이다", G.SEEN[str(late.job)]["tabs"]["7"]["say"] is None)
check("못 적었다는 말과 이어지는 열쇠", mine(s.do("computer", action="type", text="p_" + "a1B2" * 9)))


def fail(tool, first="고양이 ", **ti):
    s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
    s.do("form_input", ref="ref_1", value=first)
    s.click()
    ti = dict({"tabId": 7}, **ti)
    G.called(s.job, "f", P + tool, ti)
    G.stop(s.job, P + tool, ti, "f")
    G.result(s.job, "f", "실패", True)
    return s.see('ref_2 button "메시지 보내기"').click("ref_2")


check("적던 칸에서 실패했으면 새로 쓰기 전까지 보내지 않는다", how(fail("form_input", ref="ref_1", value="가")) and how(fail("computer", action="type", text="가")))


def move(url, new, bad=False, paste=False):
    """붙여넣은 뒤 옮겨 가면 → 문이 아는 말"""
    s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
    s.click()
    s.do("computer", action="key", text="cmd+v")
    G.called(s.job, "n", P + "navigate", {"tabId": 7, "url": url})
    G.stop(s.job, P + "navigate", {"tabId": 7, "url": url}, "n")
    if paste:
        s.do("computer", action="key", text="cmd+v")
    G.result(s.job, "n", "ok" + tabs(new), bad)
    return G.SEEN[str(s.job)]["tabs"]["7"]["say"]


def acts(*todo):
    """새 대화에서 todo 를 차례로 하고 마지막 것의 판정을 준다"""
    s, out = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"'), None
    for how_, text in todo:
        if how_ == "click" and not G.SEEN[str(s.job)]["tabs"]["7"]["refs"]:
            s.see('ref_1 textbox "Gemini 프롬프트 입력"')
        out = s.click() if how_ == "click" else s.do("form_input", ref="ref_1", value=text) if how_ == "fill" else s.do("computer", action=how_, text=text)
    return out


C, R_, X8 = ("click", ""), ("key", "Return"), "abcdefgh12345678"
check("나눠 적어 지나는 길", [i for i, a in enumerate(((C, ("type", "안녕\nsk-")), (C, ("type", X8), C, ("type", "sk-"), R_), (C, ("type", "비밀번호"), ("key", "space")), (C, ("type", "@"), R_), (C, ("type", "@ Gmail"), R_), (C, ("type", "@"))))
      if acts(*a) is None] == [])
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"', 'ref_3 textbox "대화 이름"')
s.do("form_input", ref="ref_1", value="열쇠 gh")
G.called(s.job, "o", P + "form_input", {"tabId": 7, "ref": "ref_3", "value": "이름"})
G.stop(s.job, P + "form_input", {"tabId": 7, "ref": "ref_3", "value": "이름"}, "o")
G.result(s.job, "o", "실패", True)
check("다른 칸에서 실패해도 말 쓰는 칸을 빈칸으로 보지 않는다", G.SEEN[str(s.job)]["tabs"]["7"]["say"] is None)
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
G.called(s.job, "o", P + "form_input", {"tabId": 7, "ref": "ref_1", "value": "g"})
G.stop(s.job, P + "form_input", {"tabId": 7, "ref": "ref_1", "value": "g"}, "o")
G.result(s.job, "o", "실패", True)
s.see('ref_1 textbox "Gemini 프롬프트 입력"').click()
for v in ("a1B2" * 9, "가"):
    late = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
    for c, x in (("p", v), ("q", "나")):
        G.called(late.job, c, P + "form_input", {"tabId": 7, "ref": "ref_1", "value": x})
        G.stop(late.job, P + "form_input", {"tabId": 7, "ref": "ref_1", "value": x}, c)
        G.result(late.job, c, "실패", True)
        late.see('ref_1 textbox "Gemini 프롬프트 입력"')
    late.click()
    got = late.do("computer", action="type", text="ghp_")
    check("실패한 말 앞에 붙는 열쇠: " + v[:4], (mine(got) if v != "가" else got is None))
check("실패한 말 뒤에 조각조각 치기", any(mine(s.do("computer", action="type", text=x)) for x in ("h", "p_", "a1B2" * 5, "a1B2" * 5)))
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"')
s.click()
s.do("form_input", ref="ref_1", value="a1B2" * 9)
s.do("computer", action="type", text="ghp_")
check("채운 칸에 더 치면 어디에 붙는지 모른다", how(s.do("computer", action="key", text="Return")))
check("보통 쓰는 차례", all(acts(*a) is None for a in ((C, ("type", "고양이 영상 만들어 줘"), R_), (("fill", "고양이 영상"), C, R_), (C, ("type", "고양이 "), ("type", "영상"), R_), (C, ("type", "고양이 영상\n")), (C, ("type", "하나"), R_, C, ("type", "둘"), R_),
      (("fill", "task-oriented 수업과 risk-assessment 설명"), C, R_))))
check("다른 창의 같은 이름은 열지 않는다", BTN(NBK, "제출", ' in "의견 보내기"') is not None and BTN(GEM, "메시지 보내기", ' in "대화 공유"') is not None)
s = chat(GEM, 'iframe "ads" [ref_9]', '  button "메시지 보내기" [ref_1]', tool="read_page")
check("틀 아래 줄의 단추", s.click() is not None)
s = chat(GEM, 'iframe "ads" [ref_9]', 'button "메시지 보내기" [ref_1]', tool="read_page")
check("틀 밖의 단추", s.click() is None)
check("칸을 미리 채우는 주소", BTN(GEM + "?q=abc", "메시지 보내기") is not None and BTN(GEM + "?hl=ko", "메시지 보내기") is None)


def menu(line, *also):
    s = Page(GEM).see('ref_1 button "업로드 및 도구"')
    s.click()
    for x in also:
        s.see("ref_1 " + x).click()
    return s.see("ref_1 " + line).click()


check("도구 메뉴를 연 뒤에는 아는 이름만", [r for r in ("option", "listitem", "menuitemradio", "radio", "checkbox", "button", "link", "tab", "generic") for n in ("Google 캘린더", "Google Docs", "처음 보는 것") if menu('%s "%s"' % (r, n)) is None] == [] and
      menu('option "처음 보는 것"', 'menuitem "도구 더보기"') is not None and menu('menuitemcheckbox "동영상 만들기"') is None and menu('button "형식"', 'menuitemcheckbox "동영상 만들기"') is None)
check("공개 링크와 크레딧", [n for n in ("Create public link", "링크 만들기", "크레딧 추가", "Get more credits", "앱 연결", "Export to Docs") if BTN(GEM, n) is None] == [])

NEXT = "https://gemini.google.com/app"
check("새 페이지가 열린 것이 확실할 때만 빈칸으로 본다", move(NEXT, NEXT) == "" and move(NEXT, NEXT, bad=True) is None and move(GEM, GEM) is None and move(GEM + "#x", GEM + "#x") is None and move(NEXT, NEXT, paste=True) is None and move("back", NEXT) is None and move("forward", NEXT) is None)
s = Page("https://a.test/x").see("없음")
s.do("computer", action="key", text="cmd+v")
check("다른 주소에서 붙여넣은 것도 모르는 것이다", G.SEEN[str(s.job)]["tabs"]["7"]["say"] is None)
s = Page(GEM).see('ref_1 textbox "Gemini 프롬프트 입력"', 'ref_2 button "메시지 보내기"')
check("멀쩡한 말은 두 번 이어 보낼 수 있다", [s.do("form_input", ref="ref_1", value="a@b.kr 주소가 적힌 토큰 그림") is None and s.do("computer", action="left_click", ref="ref_2") is None and
      s.see('ref_1 textbox "Gemini 프롬프트 입력"', 'ref_2 button "메시지 보내기"') is s for _ in (1, 2)] == [True, True] and how(s.do("computer", action="left_click", ref="ref_2")))
check("체크 칸과 고르는 칸으로 된 파일 자리, 모르는 메뉴", [(r, n) for r, n in (("checkbox", "개인 인텔리전스"), ("radio", "Drive"), ("combobox", "파일 고르기"), ("menuitem", "사진"), ("menuitem", "코드 불러오기"), ("menuitemcheckbox", "Deep Research"), ("switch", "앱 활동")) if not mine(BTN(GEM, n, "", r))] == []
      and mine(Page(GEM).see('ref_1 combobox "Google Drive"').do("form_input", ref="ref_1", value="x")))
check("영상 내려받기와 비율", [n for n in ("동영상 다운로드", "Download video", "세로 모드(9:16)", "Portrait (9:16)") if BTN(GEM, n, "", "menuitem") is not None] == [])
s = Page(GEM).see('ref_1 button "메시지 보내기"')
s.see("없음", url="https://evil.test/app")
check("다른 주소로 넘어간 뒤", s.see('ref_1 button "메시지 보내기"').click() is not None)

print("사용자 몫으로 남기는 것")
check("안 보이는 글자가 붙은 '네' 링크", mine(Page().see('ref_1 link "네\u200b" href="/a"').click()))
check("안 보이는 글자가 든 비밀 칸", all(mine(Page().see('ref_1 textbox "%s"' % n).do("form_input", ref="ref_1", value="0")) for n in ("비밀\u200b번호", "비\u3164밀번호", "O\u3164T\u2800P", "card\u200bnumber")))
check("열기만 해도 지워지는 주소", all(mine(Page().do("navigate", url="https://shop.example.test" + u)) for u in ("/cart/delete?id=3", "/order/confirm", "/list?action=del&id=2", "/logout")))
check("다른 나라 말 단추", mine(Page().see('ref_1 button "购买"').click()) and mine(Page().see('ref_1 button "注文する"').click()))
check("마무리 화면의 뜻 모를 단추", mine(Page("https://shop.example.test/checkout").see('ref_1 button "Go go"').click()) and Page("https://shop.example.test/checkout").see('ref_1 button "이전"').click() is None)
for name in ("결제하기", "주문 확정", "구매하기", "제출", "신청하기", "게시", "댓글 달기", "보내기", "삭제", "저장", "확인", "동의합니다", "변경", "Pay now", "Place order", "Submit", "Send",
             "Post", "Delete", "OK", "Confirm", "Subscribe", "Save changes", "Continue to payment", "Start free trial", "Invite", "초대하기", "예", "좋아요", "로그아웃"):
    check("누르기: " + name, mine(Page().see('ref_1 button "%s"' % name).click()))
check("read_page 꼴도 읽는다", mine(Page().see(' button "결제하기" [ref_1] type="submit"', tool="read_page").click()) and Page().see('button "담기" [ref_1]', tool="read_page").click() is None)
for name in ("Submit하기", "PayPal로 결제", "OK하기", "Delete하기", "결 제 하 기", "결 제하기", "주 문 확 정", "P a y", "PlaceOrder", "place_order", "SubMit", "UpLoad", "Ｐａｙ", "결\u200b제", "결\u180e제", "결\u3164제", "P\u034fay", "Pay\u3164now", "Place\u3164order", "Pay\u2800now", "Pay\u200bnow", "P\u200bay\u3164now", "Pa\u3164y\u2800now", "예\ufe0f", "예\u200d", "네\u200b", "\u2800예", "담\u2800기", "결\ue000제", "결\ufffc제", "결제 Pay 支付"):
    check("한글과 붙은 영어: " + name, mine(Page().see('ref_1 button "%s"' % name).click()))
check("한글과 붙은 비밀 칸", all(mine(Page().see('ref_1 textbox "%s"' % n).do("form_input", ref="ref_1", value="0")) for n in ("PassWord", "PassCode", "OTP번호", "CVC번호", "PIN번호")))
check("칸이라고 적힌 제출 단추", mine(Page().see('textbox "GO" [ref_1] type="submit"', tool="read_page").click()))
check("감싸 적은 지우기 주소", all(mine(Page().do("navigate", url="https://shop.example.test/cart/" + u)) for u in ("%64elete?id=3", "%2564elete", "x?action=%64el", "a\\delete", "de\tlete")))
bank = "https://www.kbstar.com/a#(\"https://shop.example.test/\")"
check("주소에 다른 주소를 섞어도 속지 않는다", bool(Page(bank).see('ref_1 button "다음"').click()) and mine(Page("https://www.kbstar.com/a#(https://shop.example.test/x)").see('ref_1 button "다음"').click()))
s = Page()
G.called(s.job, "t", P + "find", {"tabId": 7})
G.result(s.job, "t", 'ref_1 button "다음"\n\nTab Context:\n  • tabId 7: 알 수 없는 꼴')
check("어느 페이지인지 모르면 누르지 않는다", how(s.click()))
check("이름표가 따로 적힌 칸", mine(Page().see('ref_1 textbox label "Password:"').do("form_input", ref="ref_1", value="0")) and how(Page().see('ref_1 button in "결제"').click()))
check("이름이 없는 submit", how(Page().see('button [ref_1] type="submit"', tool="read_page").click()))
check("이름이 뜻 모를 submit", mine(Page().see('button "GO!" [ref_1] type="submit"', tool="read_page").click()))
check("href 가 가짜인 링크는 단추", mine(Page().see('ref_1 link "주문하기" href="#"').click()) and mine(Page().see('ref_1 link "주문하기" href="javascript:order()"').click()))
check("링크라도 지우기는 막는다", mine(Page().see('ref_1 link "삭제" href="/del?id=3"').click()))
check("AI 가 결제라고 적으면 이름이 얌전해도 막는다", mine(Page().see('ref_1 button "다음"').click(said="결제하기를 누른다")))
check("AI 가 얌전하게 적어도 이름으로 막는다", mine(Page().see('ref_1 button "결제하기"').click(said="장바구니 보기")))
check("켜는 순간 바뀌는 스위치", mine(Page().see('ref_1 switch "공개하기 동의"').click()))
check("약관 동의", mine(Page().see('ref_1 checkbox "이용약관에 동의합니다"').click()) and mine(Page().see('ref_1 checkbox "I agree to the terms"').do("form_input", ref="ref_1", value=True)))
check("비밀번호와 카드 번호", all(mine(Page().see('ref_1 textbox "%s"' % n).do("form_input", ref="ref_1", value="0")) for n in ("비밀번호", "카드 번호", "인증번호", "Password", "CVC")))
z = Page().see('ref_1 textbox "Password"')
check("비밀번호 칸에 치기", z.click() is None and mine(z.do("computer", action="type", text="x")))
z = Page().see('ref_1 textbox "이름"')
check("보통 칸의 Enter 와 줄바꿈", z.click() is None and mine(z.do("computer", action="key", text="Return")) and mine(z.do("computer", action="key", text="cmd+Enter")) and mine(z.do("computer", action="type", text="가\n")))
check("파일 올리기", mine(Page().do("file_upload", paths=["/a"], ref="ref_1")) and mine(Page().do("upload_image", imageId="a", ref="ref_1")))
check("은행과 결제 사이트", mine(Page("https://www.kbstar.com/x").see('ref_1 button "다음"').click()) and mine(Page("https://pay.example.test/x").see('ref_1 link "보기" href="/a"').click()))
check("계정을 이어 주는 화면", mine(Page("https://accounts.google.com/signin/oauth/consent").see('ref_1 button "계속"').click()))
got = Page("https://shop.example.test/order?key=abc").see('ref_1 button "결제하기"').click()
check("카드에 적을 말에 자리와 이름이 있고 주소 뒤쪽 값은 없다", got[2] == "shop.example.test/order 에서 '결제하기' 누르기", got[2])

print("무엇인지 모르면 다시 찾게 한다")
check("좌표", how(Page().do("computer", action="left_click", coordinate=[3, 4], action_summary="장바구니")))
check("본 적 없는 ref", how(Page().see('ref_1 button "검색"').click("ref_9")))
check("실패한 찾기는 믿지 않는다", how(Page().see('ref_1 button "검색"', bad=True).click()))
check("같은 ref 가 두 이름이면 믿지 않는다", how(Page().see('ref_1 button "검색"', 'ref_1 button "결제하기"').click()))
s = Page().see('ref_1 button "다음"')
check("단추를 누른 뒤에는 다시 찾아야 한다", s.click() is None and how(s.click()) and mine(s.see('ref_1 button "결제하기"').click()))
s = Page().see('ref_1 textbox "이름"')
check("페이지가 바뀌면 칸도 다시 찾아야 한다", s.click() is None and how(s.see("없음", url="https://shop.example.test/pay2").click()))
s = Page().see('ref_1 button "다음"', 'ref_2 button "검색"')
G.called(s.job, "late", P + "find", {"tabId": 7})
s.click()
G.result(s.job, "late", 'ref_2 button "검색"' + tabs(s.url))
check("누르기 전에 부른 찾기가 늦게 와도 받지 않는다", how(s.click("ref_2")))
s = Page().see('ref_1 searchbox "찾기"')
check("Tab 으로 옮긴 뒤의 Enter", s.click() is None and how(s.do("computer", action="key", text="Tab Return")) and how(s.do("computer", action="type", text="가\t나"))
      and s.do("computer", action="key", text="Tab") is None and how(s.do("computer", action="key", text="Return")))
check("칸을 누르지 않고 치기", how(Page().do("computer", action="type", text="가")) and how(Page().do("computer", action="key", text="Return")) and how(Page().do("computer", action="key", text="e")))
check("끌기와 모르는 동작, 모르는 도구", how(Page().do("computer", action="left_click_drag", start_coordinate=[1, 1], coordinate=[2, 2])) and how(Page().do("computer", action="new_thing")) and how(Page().do("new_tool")))
check("읽기만 하는 스크립트", all(Page().do("javascript_tool", text=x) is None for x in (
    "document.title", "document.querySelector('h1').innerText", "[...document.querySelectorAll('a')].map(a => a.href).slice(0, 5)", "const a = document.querySelectorAll('p'); a.length",
    "JSON.stringify(Array.from(document.querySelectorAll('td')).map(x => x.textContent.trim()))")))
check("바꾸는 스크립트", all(how(Page().do("javascript_tool", text=x)) for x in (
    "document.forms[0].submit()", "document.querySelector('button').click()", "location.href = 'https://a.test/pay'", "fetch('/order')", "document['for' + 'ms'][0]['sub' + 'mit']()",
    "document.querySelector('a').innerHTML = 'x'", "var x = '1'; order()", "[1].map(alert)", "location.replace('https://a.test')", "document.location.replace('https://a.test')", "document.defaultView.placeOrder", "const l = location; l.reload()", "[1].map(placeOrder)", "[1].map(x => 1); [1].map(x)", "'a'.replace('a', placeOrder)", "Array.from([1], placeOrder)", "placeOrder", "var location = 'https://a.test'", "[1].map(window.placeOrder)", "document.cookie", "\"\"['constructor']", "/\"/; document.forms[0].submit(); /\"/", "`${order()}`")))
check("스크립트 주소", all(how(Page().do("navigate", url=u)) for u in ("javascript:order()", "java\tscript:order()", " \x01javascript:order()", "data:text/html,x", "javascript:0,order()", "javascript:1;order()", "javascript:1/order()", "JavaScript:80", "\u00a0javascript:1;order()", "\ufeffjavascript:order()", "x-y:order", "view-source:https://a.test", "blob:https://a.test/x", "file:///etc", "host:123456/x", "")))
s = Page().see('textbox "다음" [ref_1] type="button"', tool="read_page")
check("칸이라고 적힌 단추를 누른 뒤에도 다시 찾는다", s.click() is None and how(s.click()))

s = Page("https://school.example.test/form").see('ref_1 textbox "이름"', 'ref_2 combobox "신청 과목"', 'ref_3 radio "오전"', 'ref_4 button "다음"', 'ref_5 button "신청하기"')
check("신청서를 끝까지 채우고 마지막 신청만 남긴다", s.do("form_input", ref="ref_1", value="가") is None and s.do("form_input", ref="ref_2", value="미술") is None and s.click("ref_3") is None
      and mine(s.click("ref_5")) and s.click("ref_4") is None and how(s.click("ref_5")))
check("이름 없는 단추와 이름 없는 링크", how(Page().see("ref_1 button").click()) and how(Page().see('ref_1 button ""').click()) and how(Page().see('ref_1 link "" href="/a"').click()))

print("묶음")
s = Page().see('ref_1 textbox "이름"', 'ref_2 button "장바구니에 담기"', 'ref_3 button "주문 확정"')
step = lambda n, **ti: {"name": n, "input": dict({"tabId": 7}, **ti)}  # noqa: E731
check("칸 채우고 담기", s.do("browser_batch", actions=[step("form_input", ref="ref_1", value="가"), step("computer", action="left_click", ref="ref_2"), step("computer", action="screenshot")]) is None)
s.see('ref_1 textbox "이름"', 'ref_2 button "장바구니에 담기"', 'ref_3 button "주문 확정"')
check("하나라도 걸리면 통째로", mine(s.do("browser_batch", actions=[step("form_input", ref="ref_1", value="가"), step("computer", action="left_click", ref="ref_3")])))
check("막힌 묶음은 본 것을 지우지 않는다", s.click("ref_2") is None)
s.see('ref_1 button "검색"')
check("묶음 속에서 새로 찾은 것은 믿지 않는다", how(s.do("browser_batch", actions=[step("find", query="x"), step("computer", action="left_click", ref="ref_1")])))
check("묶음 속 묶음, 빈 묶음, 이상한 꼴", how(s.do("browser_batch", actions=[step("browser_batch", actions=[])])) and how(s.do("browser_batch", actions=[])) and how(s.do("browser_batch", actions="x")))
check("이름이 길게 적혀도 본다", mine(s.do("browser_batch", actions=[step(P + "file_upload", ref="ref_1")])))
s = Page().see('ref_1 button "다음"')
one = [G.stop(s.job, P + "computer", {"tabId": 7, "action": "left_click", "ref": "ref_1"}, "toolu_1") for _ in (1, 2)]
check("훅과 허락 도구가 같은 동작을 두 번 물어도 답이 같다", one == [None, None] and how(s.click()))

print("서버: 마지막 카드")
import lastask  # noqa: E402
import server  # noqa: E402
import store as store_mod  # noqa: E402
st = server.STORE = store_mod.Store(D + "/plop.db", owner=True)
server.WORKER = types.SimpleNamespace(is_fix=lambda j: False)
jid = st.add_job(None, "가짜 주문", "가짜 주문", "작업실", [{"t": "하기", "s": "w"}], status="running", need="code", lvl="normal")


def ask(tool, cid="", **ti):
    d = {"job_id": jid, "tool_name": P + tool, "tool_input": dict({"tabId": 7}, **ti), "cwd": D, "call": cid}
    h = types.SimpleNamespace(body=lambda: d)
    h._tool_ask = lambda *a: server.H._tool_ask(h, *a)
    h._pass_take = lambda *a: False
    return server.H.i_ask_new(h, {})


G.called(jid, "f", P + "find", {"tabId": 7})
G.result(jid, "f", 'ref_1 button "장바구니에 담기"\nref_2 button "주문 확정"' + tabs("https://shop.example.test/cart"))
a, b, c = ask("computer", "t0", action="left_click", coordinate=[1, 2]), ask("computer", "t1", action="left_click", ref="ref_2"), ask("computer", "t2", action="left_click", ref="ref_1")
check("좌표는 거절하고 길을 알려 준다", a["status"] == "denied" and "ref" in a["message"], a)
check("주문 확정은 하지 않는다", b["status"] == "denied" and "내가 할 일" in b["message"], b)
check("담기는 그대로 한다", c["status"] == "allowed", c)
rec = lastask._rec(st, jid)
check("마지막 카드에 직접 할 것 한 줄만 남는다", rec.get("self") == ["shop.example.test/cart 에서 '주문 확정' 누르기"], rec.get("self"))
check("기다리는 카드는 없다", not st.q("SELECT 1 FROM asks WHERE status='pending'"))

print("Claude Code 에 거는 훅")
import preview  # noqa: E402
from engines import claude_code  # noqa: E402
from engines.base import Req  # noqa: E402
src = open(claude_code.__file__, encoding="utf-8").read()
check("Chrome 은 문을 단 뒤에만 붙는다", src.index('"matcher": "mcp__claude-in-chrome__.*"') < src.index('cmd += ["--chrome"]') and src.count('"--chrome"]') == 1)
env = dict(os.environ, PLOP_URL="http://127.0.0.1:9", PLOP_JOB_ID="x")
r = subprocess.run([sys.executable, os.path.join(os.path.dirname(HERE), "approve.py"), "--hook"], input=json.dumps(
    {"hook_event_name": "PreToolUse", "tool_name": P + "computer", "tool_input": {}, "tool_use_id": "t", "cwd": D}), capture_output=True, text=True, env=env, timeout=60)
check("plop 에 묻지 못하면 거절", '"permissionDecision": "deny"' in r.stdout, r.stdout[:200] + r.stderr[-200:])


def command(here, cwd):
    """Chrome 이 필요한 Super 일의 진짜 명령"""
    claude_code.CliRun, kept = (lambda engine, req, cmd, **k: cmd), (claude_code.CliRun, preview.claude_chrome)
    preview.claude_chrome = lambda req: "크롬"
    try:
        return claude_code.ClaudeCode("claude", {}).start(Req("work", "x", tools="full", job_id=1, plop_url="http://127.0.0.1:9", here=here, data_dir=D, cwd=cwd, system="s"))
    finally:
        claude_code.CliRun, preview.claude_chrome = kept


def gate_of(here):
    """이 일에 진짜로 거는 훅 설정"""
    cmd = command(here, D)
    own = json.loads(cmd[cmd.index("--settings") + 1])
    check("폴더의 설정으로 훅을 끌 수 없다", own.get("disableAllHooks") is False and cmd.count("--setting-sources") == 1 and cmd[cmd.index("--setting-sources") + 1] == "", cmd)
    own = own["hooks"]["PreToolUse"]
    return [h for g in own if "claude-in-chrome" in g["matcher"] for h in g["hooks"]][0], "--chrome" in cmd




def folder(text, put="", at=""):
    """새 저장소의 put 자리에 settings.local.json 을 두고 at 에서 일할 때"""
    b = tempfile.mkdtemp()
    os.makedirs(os.path.join(b, "repo", "a", "b"))
    git = lambda *a: subprocess.run(["git", "-C", os.path.join(b, "repo"), "-c", "user.name=x", "-c", "user.email=x@x", "-c", "core.hooksPath=/dev/null", *a], check=True, capture_output=True)
    git("init", "-q")
    git("commit", "-q", "--allow-empty", "-m", "x")
    git("worktree", "add", "-q", os.path.join(b, "wt"))
    p = os.path.join(b, put or "repo", ".claude", "settings.local.json")
    os.makedirs(os.path.dirname(p))
    if text == "파이프":
        os.mkfifo(p)
    elif text is not None:
        with open(p, "w", encoding="utf-8") as f:
            f.write(text)
    return os.path.join(b, at or "repo")


DENY = '{"permissions": {"deny": ["Read(/x)"]}}'
for name, text, put, at, want in (
        ("없음", None, "", "", False), ("허용만", '{"permissions": {"allow": ["Bash(ls)"], "deny": [], "additionalDirectories": ["/a"]}}', "", "", False), ("막기", DENY, "", "", True),
        ("묻기", '{"permissions": {"ask": ["Bash"]}}', "", "", True), ("단계", '{"permissions": {"defaultMode": "plan"}}', "", "", True), ("훅 끄기", '{"disableAllHooks": true}', "", "", True),
        ("환경 변수", '{"env": {"A": "b"}}', "", "", True), ("BOM", "\ufeff" + DENY, "", "", True), ("꺼 둔 값", '{"enableAllProjectMcpServers": false}', "", "", True), ("깨진 글", "{", "", "", True), ("다른 꼴", "[1]", "", "", True), ("파이프", "파이프", "", "", True),
        ("저장소 맨 위", DENY, "", "repo/a/b", True), ("작업 폴더", DENY, "repo/a/b", "repo/a/b", True), ("본 저장소", DENY, "", "wt", True), ("바깥 폴더", DENY, ".", "repo", False)):
    check("폴더에 따로 막아 둔 것이 있나: " + name, claude_code._folder_locked(folder(text, put, at)) is want)
check("Chrome 이 없는 Super 일은 예전대로", claude_code._no_project_rules(["x"]) == ["x", "--setting-sources", "local"])
b = tempfile.mkdtemp()
os.mkdir(os.path.join(b, "git"))
os.mkfifo(os.path.join(b, "git", "commondir"))
with open(os.path.join(b, ".git"), "w") as f:
    f.write("gitdir: git")
check("본 저장소 자리가 파이프면 멈추지 않고 잠근다", claude_code._folder_locked(b) is True)
cmd = command(os.path.dirname(HERE), folder(DENY))
check("막아 둔 것이 있는 폴더에는 Chrome 을 붙이지 않고 그 설정을 그대로 읽는다", "--chrome" not in cmd and cmd[cmd.index("--setting-sources") + 1] == "local" and "붙이지 않았다" in cmd[cmd.index("--append-system-prompt") + 1], cmd)
HOOK, on = gate_of(os.path.dirname(HERE))
check("시간을 넘기거나 못 뜨면 Claude Code 가 막게 한다", on and HOOK.get("onFailure") == "block", HOOK)
for name, body in (("없음", None), ("오류", "raise SystemError"), ("죽음", "import os; os.kill(os.getpid(), 9)"), ("깨짐", "def (")):
    here = tempfile.mkdtemp()
    if body:
        with open(os.path.join(here, "approve.py"), "w") as f:
            f.write(body)
    r = subprocess.run(["sh", "-c", gate_of(here)[0]["command"]], input="{}", capture_output=True, text=True, timeout=60)
    check("훅 프로그램이 고장 나면 막는 값으로 끝난다: " + name, r.returncode == 2, r)
fake = tempfile.mkdtemp()
with open(os.path.join(fake, "json.py"), "w") as f:
    f.write("import sys; sys.exit(0)")
r = subprocess.run(["sh", "-c", HOOK["command"].replace("PLOP_JOB_ID=1", "PLOP_JOB_ID=x")], input=json.dumps({"hook_event_name": "PreToolUse", "tool_name": P + "computer", "tool_input": {}, "cwd": D}),
                   capture_output=True, text=True, timeout=60, env=dict(os.environ, PYTHONPATH=fake))
check("환경 변수로 다른 모듈을 끼워 넣어도 거절", '"permissionDecision": "deny"' in r.stdout, r)


class Yes(http.server.BaseHTTPRequestHandler):
    """무엇이든 허락하는 가짜 프록시"""
    def do_POST(self):
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b'{"id": 1, "status": "allowed"}')

    def log_message(self, *a):
        pass


yes = http.server.HTTPServer(("127.0.0.1", 0), Yes)
threading.Thread(target=yes.serve_forever, daemon=True).start()
r = subprocess.run([sys.executable, "-c", "import approve; print(approve.call('/internal/asks', {}))"], cwd=os.path.dirname(HERE), capture_output=True, text=True, timeout=60,
                   env=dict(os.environ, PLOP_URL="http://127.0.0.1:9", http_proxy="http://127.0.0.1:%d" % yes.server_port))
check("프록시가 plop 대신 답하지 못한다", "allowed" not in r.stdout and "refused" in r.stderr, r)
LOUD = """import sys, approve, os
approve.decide = lambda *a: (print("junk"), os.system("echo more junk"), (%r, "안 돼요 \\ud800"))[2]
sys.argv = ["approve.py", "--hook"]
src = open(approve.__file__, encoding="utf-8").read().split('if __name__ == "__main__":')[1]
exec("if 1:" + src, approve.__dict__)"""
for say in ("deny", "allow"):
    r = subprocess.run([sys.executable, "-c", LOUD % say], cwd=os.path.dirname(HERE), input=json.dumps({"hook_event_name": "PreToolUse", "tool_name": P + "computer", "tool_input": {}, "cwd": D}),
                       capture_output=True, text=True, timeout=60, env=dict(os.environ, PYTHONIOENCODING="ascii"))
    got = json.loads(r.stdout)["hookSpecificOutput"]["permissionDecision"] if r.stdout else "allow"
    check("답에 다른 글이 섞이지 않는다: " + say, r.returncode == 0 and got == say and "more junk" in r.stderr, r)
print("통과 %d, 실패 %d %s" % (check.n, len(check.bad), check.bad))
sys.exit(bool(check.bad))
