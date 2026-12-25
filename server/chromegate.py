#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""사용자의 Chrome(claude-in-chrome 도구)에서 되돌리기 어려운 누르기를 막는 문.

Super 일은 로그인된 Chrome 을 그대로 쓴다. 보기, 옮겨 가기, 장바구니 담기, 칸 채우기는 그대로 두고,
결제, 주문 확정, 제출, 올리기, 보내기, 지우기처럼 남는 일은 누르지 않고 사용자 몫으로 적어 둔다.
페이지는 그새 달라지므로 나중에 대신 눌러 주지도 않는다.

무엇을 누르는지는 AI 가 적은 말이 아니라 find·read_page 가 돌려준 이름으로 본다. 그래서 좌표로는 누를 수 없다.
이름은 마지막으로 무언가 누른 뒤에 본 것만 믿는다(같은 단추가 '다음'에서 '결제하기'로 바뀌는 페이지가 있다).
shortcut: 이름을 엉뚱하게 붙인 페이지와, 목록에 없는 말로 적은 마무리 단추(돈을 내는 화면 밖의 것)는 가려내지 못한다. 그런 일이 생기면 누르기 전 화면을 AI 에게 한 번 더 보인다."""
import re
import threading
import unicodedata
from urllib.parse import unquote, urlsplit

import sitelogin

LOCK = threading.RLock()
SEEN = {}        # 일 → {"calls": {id: (도구, 입력, 그때 탭의 차례)}, "said": {id: 판정}, "tabs": {탭: {"refs", "focus", "url", "pay", 차례들}}}. 다시 켜면 비고, 그러면 다시 찾게 한다
KEEP = 60

_TOOL = re.compile(r"(?i)claude[-_ ]in[-_ ]chrome__(\w+)$")
READ = {"find", "read_page", "get_page_text", "read_console_messages", "read_network_requests", "resize_window", "list_connected_browsers",
        "select_browser", "switch_browser", "tabs_context_mcp", "tabs_create_mcp", "tabs_close_mcp", "tabs_context", "tabs_create", "tabs_close"}
LOOK = {"screenshot", "zoom", "wait", "scroll", "scroll_to", "hover", "mouse_move"}
CLICK = {"left_click", "right_click", "middle_click", "double_click", "triple_click"}
FIELD = {"textbox", "searchbox", "combobox", "textarea", "spinbutton", "select", "listbox", "slider"}
PICK = {"checkbox", "radio"}   # switch 는 켜는 순간 설정이 바뀌므로 단추로 본다

_LIST = re.compile(r"(?:주문|구매|결제|신청|예약|예매|등록|제출|구독|배송)\s*(?:내역|목록|조회|현황|상세|방법|수단|안내|상태|일정)(?!\s*(?:변경|삭제|취소|등록))|(?i:order (?:history|details|status)|payment methods?)")
_GO = re.compile(r"결제|구매|주문|신청|접수|예약|예매|등록|가입|공유|구독|(?i:(?a:\b)(?:buy|order|checkout|check out|apply|register|sign ?up|book|reserve|join|share|subscribe|comments?|reply|post|upload|donate)(?a:\b))")
_COMMIT = re.compile(
    r"결제|구매|주문|송금|이체|충전|후원|기부|제출|신청|접수|예약|예매|등록|가입|탈퇴|해지|구독|팔로우|팔로잉|좋아요|게시|발행|공유|올리기|업로드|보내|전송|발송|답장|댓글|"
    r"삭제|지우|비우기|초기화|저장|완료|확정|확인|동의|승인|허용|수락|거절|차단|신고|투표|참여|참가|참석|지원하기|응모|초대|체험|매수|매도|판매|입금|출금|베팅|배팅|갱신|업그레이드|활성화|요청|입찰|로그아웃|연결 ?해제|발급|연장|공개|반영|배포|병합|"
    r"(?<!수량 )(?<!옵션 )(?<!정렬 )(?<!수량)(?<!옵션)변경|^\s*(?:예|네)\s*$|"
    r"(?i:(?a:\b)(?:payments?|pay|buy|trial|invite|sell|trade|bet|pledge|deposit|renew|redeem|claim|upgrade|activate|enable|request|schedule|purchase|order|checkout|check out|submit|send|post|publish|tweet|reply|comment|share|upload|delete|remove|trash|discard|erase|empty|confirm|accept|agree|"
    r"allow|authorize|approve|grant|subscribe|unsubscribe|follow|unfollow|like|join|leave|register|sign ?up|create account|book|reserve|apply|donate|transfer|withdraw|save|update|"
    r"finish|complete|done|ok|okay|yes|log ?out|sign ?out|deactivate|disable|close account|block|report|vote|bid|reset|connect|disconnect|install|uninstall|enroll|merge|release|deploy|archive|revoke)(?a:\b))"
    r"|(?i:cancel (?:order|subscription|booking|reservation|account|plan))")
# 이름만으로는 모를 때 보는 것: 돈이나 신청을 마무리하는 화면인가, 우리가 읽을 수 있는 말(한글·영어)인가
_LAST = re.compile(r"(?i)checkout|payment|billing|(?a:\b)pay(?a:\b)|order|purchase|transfer|subscri|sign-?up|register|trial|apply|donat|reserv|booking|confirm")
_ACT = re.compile(r"(?i)(?:^|[^a-z0-9])(?:delete|remove|destroy|unsubscribe|log-?out|sign-?out|place-?_?order|confirm|approve|accept)(?=\s*(?:$|[^a-z0-9+%\s]))|(?-i:(?:delete|remove)[A-Z])|"
                  r"[?&;#](?:action|act|do|cmd|mode|op)=(?:del|buy|order|pay|submit|send|subscribe|cancel|add_?order)")
_SAID = re.compile(r"결제하|주문(?:을|를)?\s*(?:확정|완료|넣)|구매\s*확정|제출|게시|전송|발송|메시지.{0,6}보내|메일.{0,6}보내|삭제|지우|(?i:(?a:\b)(?:submits?|place[sd]? (?:the )?order|pays?|purchases?|publish(?:es)?|deletes?|sends?)(?a:\b))")
_CALM = re.compile(r"검색|찾기|조회|담기|장바구니|로그인|다음|이전|계속|더 ?보기|필터|(?i:(?a:\b)(?:search|next|previous|back|continue|log ?in|sign ?in|add to (?:cart|bag|basket)|filter|show|more)(?a:\b))")
_SECRET = re.compile(r"비밀 ?번호|비번|패스워드|암호|(?:인증|보안) ?(?:번호|코드)|핀 ?번호|카드 ?(?:번호|정보)|유효 ?기간|주민|계좌|(?i:passw|passcode|(?a:\b)pin(?a:\b)|(?a:\b)otp(?a:\b)|verification code|security code|(?a:\b)cvc2?(?a:\b)|(?a:\b)cvv2?(?a:\b)|(?a:\b)pw(?a:\b)|(?a:\b)2fa(?a:\b)|api key|card number|(?a:\b)ssn(?a:\b))")
# 띄어쓰기와 기호를 모두 뺀 영어 이름(Paynow, P-a-y now)에서 찾는 말. 다른 낱말 속에 우연히 들지 않게 긴 것만 두고, 누르기는 낱말이 시작하는 자리에서만 본다
_COMMIT1 = re.compile(r"paynow|pay(?:and|with|by|for|bill|order|total|securely)|payment|(?:place|submit|confirm|complete|finish|send|make)(?:my|your|the|an?)?(?:order|payment|purchase|application|form|request|booking|reservation|registration)|"
                      r"buy(?:it)?now|(?:order|book|reserve|apply|donate|register|join|submit|send|post|publish|delete)now|purchase|checkout|(?:un)?subscribe|signup|logout|signout|(?:create|close|delete)(?:my|your)?account|send(?:money|message|email)|transferfunds|placebid")
_SECRET1 = re.compile(r"card(?:number|num|no$)|ccnum|securitycode|verificationcode|onetime(?:code|pass)|passw|passcode")
# 돈을 내는 화면: 여기서는 거꾸로, 안전하다고 아는 이름만 누른다
_PAY = re.compile(r"(?i)checkout|payment|billing|(?a:\b)pay(?a:\b)|purchase|order(?!s(?a:\b)|[-_/]?(?:history|list|detail|status))|주문|결제")
_PAYBOX = re.compile(r"결제 ?(?:수단|방법)|신용 ?카드|체크 ?카드|카드 ?번호|무통장|계좌 ?이체|간편 ?결제|(?i:payment method|(?a:\b)(?:credit|debit) card|card ?number|(?a:\b)cvc|(?a:\b)cvv|paypal)")
_SAFE = re.compile(r"(?i)\W*(?:뒤로(?: ?가기)?|이전(?: ?단계)?|돌아가기|닫기|접기|펼치기|더 ?보기|자세히(?: ?보기)?|검색|찾기|조회|로그인|(?:상품 ?)?수량 ?(?:늘리기|줄이기|증가|감소|더하기|빼기)?|(?:장바구니(?:에)? ?)?담기|장바구니(?:로)? ?(?:보기|가기|돌아가기)?|"
                   r"(?:주소|우편 ?번호|배송지) ?(?:검색|찾기|조회|선택|입력)|(?:새|신규) ?(?:주소|배송지)(?: ?입력)?|쿠폰 ?(?:보기|조회|선택)|"
                   r"(?:go )?back|previous|return to (?:cart|bag|basket|shop)|close|collapse|expand|(?:show|hide|view) (?:more|less|details|cart|bag|basket)|(?:increase|decrease|reduce)(?: item)? quantity(?: by (?:one|1))?|quantity|"
                   r"search|(?:find|look ?up|enter) address(?: manually)?|add to (?:cart|bag|basket)|log ?in|sign ?in)\W*|\s*[-+−–×✕✖＋－]\s*")
# 자기 AI 와 하는 대화: 이 두 주소의 대화 화면에서만, 이름이 글자까지 똑같은 단추와 칸만 연다. 파일 올리기·공유·결제는 여기서도 그대로 막는다
_NOTE = re.compile(r"(?:/u/\d+)?/?(?:notebook/[\w-]+/?)?")
_AI = {"gemini.google.com": re.compile(r"(?:/u/\d+)?/?(?:(?:app|gem)(?:/[\w-]+){0,2}/?)?"), "notebooklm.google.com": _NOTE, "notebook.google.com": _NOTE}
_AI_SEND = {"메시지 보내기", "Send message"}
_AI_MENU = {"업로드 및 도구", "Upload & tools", "Upload &amp; tools"}
_AI_BOX = {"Gemini 프롬프트 입력", "Enter a prompt for Gemini", "쿼리 상자"}
# 내 파일이나 다른 앱의 내용이 넘어가는 것
_AI_NO = re.compile(r"파일|업로드|인텔리전스|드라이브|사진|포토|가져오기|연결된 ?앱|앱 ?연결|캘린더|링크 (?:만들기|복사)|크레딧|구글 ?문서|(?i:(?a:\b)(?:credits?|public link|export|calendar|google (?:docs|sheets|slides|keep|문서)|files?|uploads?|drive|intelligence|photos?|import|gmail|workspace|github|notebooklm|connected apps?)(?a:\b))")
_AI_ITEM = re.compile(r"(?i)도구 더보기|more tools|(?:동영상|음악|이미지) 만들기|create (?:videos?|music|images?)|(?:(?:동영상|음악|이미지) )?다운로드|download(?: (?:video|music|track|audio|image))?|(?:가로|세로|정사각형)[^,]*\(\d+:\d+\)|(?:landscape|portrait|square)[^,]*\(\d+:\d+\)")
_KEY = re.compile(r"(?<![A-Za-z0-9])sk[-_][\w-]{8,}|glpat-\w|npm_\w{20,}|GOCSPX-|(?<!\d)\d{8,10}:[\w-]{30,}|(?i:bearer\s+\S{16,})|gh[pousr]_\w{20,}|github_pat_\w+|xox[abp]-[\w-]{10,}|AIza[\w-]{20,}|AKIA[0-9A-Z]{12,}|ya29\.|eyJ[\w-]{20,}|-----BEGIN|(?i:(?:api[ _-]?key|access[ _-]?key|secret|token|password|passwd|비밀번호|비번|토큰)[\w-]*[\"'`]?\s*[:=]\s*[\"'`]?\S)|"
                  r"(?<![\w.])@")   # 마지막은 @Gmail 처럼 다른 앱을 부르는 말
_AGREE = re.compile(r"약관|동의|(?:자동|정기) ?(?:결제|구독)|(?:계정|회원) ?(?:삭제|탈퇴)|(?i:(?a:\b)(?:agree|consent|terms|accept)(?a:\b))")
_SEARCH = re.compile(r"검색어|(?:검색|찾기)(?: ?(?:창|칸|입력|하기|하세요|해 ?보세요))?\W*$|(?i:(?a:\b)(?:search|find)(?a:\b))")

_LINKUP = re.compile(r"(?i)oauth|authorize|consent")

_ENTER = re.compile(r"(?i)(?:^|[+\s])(?:return|enter|kp_enter|num_?pad_?enter|linefeed|space|spacebar|(?:ctrl|control)\+[mj])(?=$|[+\s])|[\r\n]")
_MOVE = re.compile(r"(?i)^(?:(?:shift\+)?(?:arrow)?(?:up|down|left|right)|esc|escape|home|end|page_?(?:up|down)|(?:cmd|ctrl|meta|control)\+[acfxvz])$")

_FOUND = re.compile(r'^\s*(?:[-•]\s*)?(ref_\d+)\s+([\w-]+)(?:(?:\s+(?!in\b)[a-z]+)?\s+"(.*?)")?(?=\s*$|\s+(?:in\s+"|\(|\w+=))(.*)$')
_READ = re.compile(r'^\s*(?:[-•]\s*)?([\w-]+)(?:\s+"(.*)")?\s+\[(ref_\d+)\](.*)$')
_TAB = re.compile(r'(?m)^\s*•\s*tabId\s+(\d+):(?:.*[ \t]\("?([^\s"]+)"?\)(?=[ \t]*(?:$|<)))?')   # 주소에는 빈칸이 없으니 줄의 마지막 괄호가 진짜 주소다

HOW = "사용자의 Chrome: 무엇을 누르는지 알 수 없음"
LEFT = "사용자의 Chrome: 사용자가 직접 누를 것"
BY_REF = ("[실행하지 않음] 무엇을 누르는지 plop 이 알 수 없어 하지 않았다. 좌표 대신 find 나 read_page 를 따로 불러(묶음 없이) 지금 페이지에서 그 자리를 찾고, "
          "받은 ref 로 다시 누른다. find 에 안 나오면 read_page 로 본다. 단추를 하나 누른 뒤에는 다음 단추를 누르기 전에 다시 찾는다.")
FIELD_FIRST = "[실행하지 않음] 어느 칸에 적는지 plop 이 알 수 없어 하지 않았다. 적을 칸을 find 나 read_page 로 찾아 form_input 으로 채우거나, 그 ref 를 누른 뒤에 적는다."
NO_JS = "[실행하지 않음] 이 스크립트가 읽기만 하는지 plop 이 알 수 없어 하지 않았다. 읽기는 get_page_text·read_page·find 로, 칸 채우기는 form_input 으로, 누르기는 find 로 찾은 ref 로 한다."
BY_URL = "[실행하지 않음] 이름만으로는 옮겨 가는 링크인지 신청이 되는 단추인지 알 수 없어 누르지 않았다. read_page 로 그 링크의 주소(href)를 보고 navigate 로 옮겨 간다."
NO_NAME = "[실행하지 않음] 이름이 없는 단추라 무엇을 하는지 알 수 없어 누르지 않았다. 이름이 있는 다른 단추나 주소로 옮겨 가는 길을 찾고, 없으면 '내가 할 일:' 에 어디서 무엇을 누르면 되는지 적는다."
STAY = ("[실행하지 않음] %s 결제, 주문 확정, 제출, 올리기, 보내기, 지우기처럼 남는 일은 사용자가 직접 누른다. 다른 길(주소, 스크립트, Enter)로 돌아가서 하지 않는다. "
        "바로 앞까지 해 두고 그 탭을 열어 둔 채 나머지 일을 끝까지 하고, 결과의 '내가 할 일:' 에 어디서 무엇을 누르면 되는지 적는다.")


def tool(name):
    m = _TOOL.search(str(name or ""))
    return m and m.group(1).lower()


def _job(jid):
    jid = str(jid)
    if jid not in SEEN:
        while len(SEEN) >= KEEP:
            SEEN.pop(next(iter(SEEN)))
        SEEN[jid] = {"calls": {}, "said": {}, "tabs": {}, "k": 0}
    return SEEN[jid]


def _tab(jid, ti):
    return _job(jid)["tabs"].setdefault(str(ti.get("tabId") or ""), {"refs": {}, "focus": None, "url": "", "n": 0, "m": 0, "pay": "", "nav": None, "last": 0, "going": set(), "say": "", "empty": True, "old": False, "clean": False, "moved": False, "menu": False, "tried": ()})


def _forget(tab, nav=False):
    """페이지가 달라졌을 수 있다: 본 이름을 버린다. 그 전에 부른 찾기가 뒤늦게 돌려주는 이름도 받지 않는다(차례 n, 옮겨 가기 말고 다른 까닭만 센 차례 m)."""
    tab.update(refs={}, focus=None, n=tab["n"] + 1, m=tab["m"] + (not nav))


def _fresh(tab, call, here):
    """이 찾기가 지금 페이지를 읽은 것인가. 부른 뒤로 아무 일도 없었거나, 바로 앞에 부른 navigate 하나만 끝났고 둘이 같은 새 주소를 댄 때만."""
    _, _, n, m, k = call
    nav = tab["nav"]
    return n == tab["n"] or bool(nav and not tab["going"] and m == tab["m"] and k > nav[0] and here == nav[1] == tab["url"])


# ------------------------------------------------------------ 본 것 (worker 가 도구를 부른 것과 받은 글을 차례대로 알려 준다)
def called(jid, cid, name, ti):
    t = tool(name)
    if t and cid:
        with LOCK:
            job, ti = _job(jid), ti if isinstance(ti, dict) else {}
            calls, tab = job["calls"], _tab(jid, ti)
            job["k"] += 1
            calls[cid] = (t, ti, tab["n"], tab["m"], job["k"])
            for a in _acts(ti) if t == "browser_batch" else [(t, ti)]:   # 옮겨 가기가 겹치면 마지막에 부른 것만 친다
                if a[0] == "navigate":
                    _tab(jid, a[1])["last"] = job["k"]
            while len(calls) > 200:
                calls.pop(next(iter(calls)))


def _refs(t, text):
    """찾은 것들 → {ref: (역할, 이름, 뒤에 붙은 것)}. 같은 ref 가 서로 다른 이름으로 두 번 나오면 믿지 않는다."""
    out, bad, frame = {}, set(), None
    for line in str(text or "").splitlines():
        deep = len(line) - len(line.lstrip())
        if frame is not None and line.strip() and deep <= frame:
            frame = None
        if re.match(r"\s*(?:[-•]\s*)?i?frame\b", line, re.I):
            frame = deep
        m = _FOUND.match(line) if t == "find" else _READ.match(line)
        if not m:
            continue
        ref, role, name, tail = m.groups() if t == "find" else (m[3], m[1], m[2], m[4])
        got = (role.lower(), " ".join((name or "").split()), (tail or "") + (" (iframe)" if frame is not None else ""))
        if out.setdefault(ref, got)[:2] != got[:2]:
            bad.add(ref)
    return {r: x for r, x in out.items() if r not in bad}


def result(jid, cid, text, bad=False):
    with LOCK:
        call = (SEEN.get(str(jid)) or {"calls": {}})["calls"].pop(cid, None)
        if not call:
            return
        t, ti = call[:2]
        mine, here = _tab(jid, ti), ""
        for tab, url in _TAB.findall(str(text or "")):
            tab = _tab(jid, {"tabId": tab})
            here = url if tab is mine else here
            if tab["url"] != url:
                was, tab["url"] = tab["url"], url
                nav = t == "navigate" and not bad and tab is mine
                new = nav and tab["clean"] and tab["last"] == call[4] and was.split("#")[0] != url.split("#")[0]
                tab["menu"] = False
                tab["empty"] = bool(new or tab["empty"])   # 새 페이지가 열린 것이 확실할 때만 빈칸이다
                tab["say"] = "" if tab["empty"] else None
                if was:
                    _forget(tab, nav)
                tab["nav"] = (call[4], url) if was and nav and tab["last"] == call[4] else None
        tab = mine
        if t == "navigate":
            tab["going"].discard(cid)
        if t in ("find", "read_page") and not bad and _fresh(tab, call, here):
            for r in re.findall(r"\bref_\d+", str(text or "")):   # 이번에 못 믿게 된 ref 는 전에 본 이름도 버린다
                tab["refs"].pop(r, None)
            tab["refs"].update(_refs(t, text))
            if any((r in FIELD or r in PICK) and _hit(_PAYBOX, name) for r, name, _ in tab["refs"].values()):
                tab["pay"] = tab["url"]   # 카드 번호 칸이나 결제 방법이 보인 화면. 주소가 바뀔 때까지 그렇게 본다
        elif bad and t in ("computer", "form_input", "browser_batch") and not _job(jid)["said"].get(cid):   # 하다가 실패했으면 어디까지 되었는지 모른다
            for a in _acts(ti) if t == "browser_batch" else [(t, ti)]:
                _forget(_tab(jid, a[1]))
                if t == "form_input" and tab["old"]:   # 빈칸에 못 적었다. 혹시 적혔더라도 이어 볼 수 있게 남긴다
                    tab.update(say="", empty=True, old=False, tried=tab["tried"] + (str(ti.get("value") or ""),))
                else:
                    _tab(jid, a[1]).update(say=None, empty=False, old=False)
        elif t == "browser_batch":   # 묶음의 답은 페이지 글과 섞여 와서 믿지 않는다. 그 속에서 ref 가 다시 매겨졌을 수 있어 비운다
            for a in _acts(ti):
                if a[0] in ("find", "read_page", "navigate"):
                    _forget(_tab(jid, a[1]))


# ------------------------------------------------------------ 판정
def _acts(ti):
    got = ti.get("actions")
    out = []
    for a in got if isinstance(got, list) else []:
        a = a if isinstance(a, dict) else {}
        n = str(a.get("name") or "")
        out.append((tool(n) or n.lower(), a.get("input") if isinstance(a.get("input"), dict) else {}))
    return out


def _clean(s, n=40):
    return " ".join(re.sub(r"[\"'`<>\n]", " ", str(s or "")).split())[:n]


def _where(tab):
    u = urlsplit(tab["url"] or "")
    return _clean((u.hostname or "") + (u.path if len(u.path) > 1 else ""), 70) or "Chrome 에 열어 둔 탭"


def _mine(tab, what, why):
    return LEFT, STAY % why, "%s 에서 %s" % (_where(tab), what)


def _wide(c):
    """빈칸처럼 보이지만 빈칸이 아닌 글자, 뜻이 없는 글자. 이런 것이 든 이름은 바로 읽었다고 믿을 수 없다."""
    return c in "\u115f\u1160\u2800\u3164\uffa0\ufffc\U0001d159" or unicodedata.category(c) in ("Cc", "Cn", "Cs") and c not in "\t\n\r"


def _thin(c):
    return unicodedata.category(c) in ("Cf", "Mn", "Me", "Co")   # Co 는 그림 글꼴의 글자: 이름 앞뒤에 흔히 붙는다


def _strange(s):
    """_wide 한 글자가 있거나, 폭 없는 글자가 한글·영어 낱말 속에 끼어 있다"""
    s = unicodedata.normalize("NFKC", str(s or ""))
    mark = "".join("\0" if _thin(c) else c for c in s if c != "\0")
    return any(_wide(c) for c in s) or bool(re.search(r"[0-9A-Za-z가-힣]\0+[0-9A-Za-z가-힣]", mark))


def _reads(s):
    """판정할 때 읽는 이름들. 안 보이는 글자는 뺀 것과 빈칸으로 바꾼 것을 따로 보고, 띄어 쓴 낱말(결 제)은 붙이고, 붙여 쓴 영어(PlaceOrder, place_order)는 뗀 것도 본다."""
    s, out = unicodedata.normalize("NFKC", str(s or "")).replace("_", " "), []
    for way in ("", " "):
        x = "".join(way if _wide(c) or _thin(c) else c for c in s)
        x = re.sub(r"(?<!\S)(\S)\s+(?=[가-힣]|\S(?!\S))", r"\1", x)
        out += [x, re.sub(r"(?<=[a-z])(?=[A-Z])", " ", x)]
    return list(dict.fromkeys(out))


def _hit(rx, s):
    return any(rx.search(x) for x in _reads(s))


def _glued(rx, s, start=True):
    """글자와 숫자만 남겨 붙인 이름에서 찾는다. start 면 원래 이름에서 낱말이 시작하던 자리에서 찾은 것만 친다."""
    s, out, at = unicodedata.normalize("NFKC", str(s or "")), "", set()
    for i, c in enumerate(s):
        if c.isalnum():
            if not i or not s[i - 1].isalnum() or not s[i - 1].isascii() or (c.isupper() and s[i - 1].islower()):
                at.add(len(out))
            out += c.lower()
    return any(rx.match(out, i) for i in at) if start else bool(rx.search(out))


def _secret(name):
    return _hit(_SECRET, name) or _strange(name) or _glued(_SECRET1, name, False)


def _paying(tab):
    """돈을 내는 화면인가: 주소가 그런 꼴이거나 카드 번호 칸, 결제 방법을 본 화면"""
    u = urlsplit(tab["url"] or "")
    return (tab["pay"] and tab["pay"] == tab["url"]) or bool(_PAY.search(unquote(u.path + "?" + u.query + "#" + u.fragment)))


def _field(got):
    """글을 적거나 고르는 칸인가. 칸이라고 적혔어도 type 이 단추면 아니다."""
    kind = re.search(r'type="(\w+)"', got[2])
    return got[0] in FIELD and not (kind and kind.group(1).lower() in ("submit", "button", "image", "reset"))


def _leaky(tab):
    """칸에 있는 말과, 못 적었다고 했지만 남았을지도 모르는 말(tried)을 이어서도 본다"""
    say = tab["say"] or ""
    return _leaks(say) or any(_leaks(x + say) or _leaks(say + x) for x in tab["tried"])


def _on_ai(tab):
    return urlsplit(tab["url"] or "").netloc.lower() in _AI


def _ai(tab):
    """사용자 자신의 AI 와 대화하는 화면인가"""
    u = urlsplit(tab["url"] or "")
    return u.scheme == "https" and u.netloc in _AI and bool(_AI[u.netloc].fullmatch(u.path)) and bool(re.fullmatch(r"(?:(?:hl|authuser|pli)=[\w-]*&?)*", u.query)) and not _paying(tab)


def _leaks(text):
    """AI 에게 보낼 말에 열쇠나 비밀번호로 보이는 것, 다른 앱을 부르는 말이 있나"""
    s = unicodedata.normalize("NFKC", str(text or ""))
    return any(_KEY.search(x) for x in (s, "".join(c for c in s if not _thin(c) and not _wide(c))))


def _ai_box(tab, got):
    return bool(got) and got[0] == "textbox" and got[1] in _AI_BOX and _ai(tab) and _here(got[2])


def _here(tail):
    """대화 화면의 것인가. 다른 틀이나 다른 창(in "의견 보내기") 속의 것은 아니다."""
    return "frame" not in tail.lower() and not re.search(r'(?:^|\s)in\s+"', tail)


def _ai_no(tab, role, name):
    """AI 대화 화면에서 파일이나 다른 앱의 내용을 넘기는 자리. 메뉴는 아는 이름만 연다."""
    if not _on_ai(tab) or role == "textbox" and name in _AI_BOX or role == "button" and name in _AI_MENU:
        return None
    if _hit(_AI_NO, name) or (tab["menu"] or role in ("menuitem", "menuitemcheckbox", "switch")) and not _AI_ITEM.fullmatch(name):   # 도구 메뉴를 연 뒤에는 역할이 무엇이든 아는 이름만
        return _mine(tab, "'%s' 누르기" % _clean(name), "AI 에게 파일이나 다른 앱의 내용을 넘기는 것은 사용자가 직접 한다.")


def _sent(tab):
    """적은 말(say)을 모두 알고, 그 속에 넘기면 안 되는 것이 없을 때만 보낸다 → 막는 까닭 또는 None. 붙여넣기나 다른 키를 쓴 뒤에는 None(모름)이다."""
    if not (tab["say"] or "").strip():
        return HOW, FIELD_FIRST, ""
    if _leaky(tab):
        return _mine(tab, "적어 둔 말 보내기", "열쇠나 비밀번호로 보이는 글, 다른 앱을 부르는 말은 보내지 않는다.")
    tab.update(say="", empty=True, tried=())


def _button(tab, ref, said):
    """이 ref 를 눌러도 되나 → 막는 까닭 또는 None"""
    if ref not in tab["refs"]:
        return HOW, BY_REF, ""
    if not tab["url"]:   # 어느 페이지인지 모르면 은행이나 마무리 화면인지도 모른다
        return HOW, BY_REF, ""
    role, name, tail = tab["refs"][ref]
    if sitelogin.MONEY.search(urlsplit(tab["url"] or "").hostname or ""):
        return _mine(tab, "'%s' 누르기" % (_clean(name) or "다음 단계"), "은행과 결제 사이트에서는 누르지 않는다.")
    if _LINKUP.search(urlsplit(tab["url"] or "").path):
        return _mine(tab, "'%s' 누르기" % (_clean(name) or "다음 단계"), "계정을 다른 곳에 이어 주는 화면에서는 누르지 않는다.")
    no = _ai_no(tab, role, name)
    if no:
        return no
    if _field(tab["refs"][ref]):
        return None
    if role in PICK:
        return _mine(tab, "'%s' 표시하기" % _clean(name), "약관과 동의는 사용자가 직접 고른다.") if _hit(_AGREE, name) or _strange(name) else None
    if not any(re.search(r"\w", x) or x.strip() and not any(_thin(c) or _wide(c) for c in name) for x in _reads(name)):   # 이름이 없거나 그림 글꼴의 글자뿐이다
        return HOW, NO_NAME, ""
    chat = urlsplit(tab["url"]).netloc in _AI
    note = name == "제출" and chat and "gemini" not in tab["url"].split("/")[2] and any(r == "textbox" and n == "쿼리 상자" for r, n, _ in tab["refs"].values())   # 흔한 이름이라 말 쓰는 칸과 함께 보았을 때만
    if role == "button" and (name in _AI_SEND | _AI_MENU or note) and _ai(tab) and _here(tail):
        rest = said if name in _AI_MENU else re.sub(r"(?i)메시지.{0,6}보내|(?a:\b)sends?(?a:\b)" + ("|제출|submits?" if note else ""), " ", said)
        if not _strange(said) and not any(_SAID.search(_LIST.sub(" ", x)) for x in _reads(rest)):
            if name in _AI_MENU:
                tab["menu"] = True
                return None
            return _sent(tab)
    said = _strange(said) or any(_SAID.search(_LIST.sub(" ", x)) for x in _reads(said))
    u = urlsplit(tab["url"] or "")
    last = re.search(r'type="submit"', tail) or _LAST.search(u.path + "?" + u.query)
    href = re.search(r'href="([^"]*)"', tail)
    goes = role == "link" and not (href and re.match(r"(?i)\s*(?:#|javascript:|data:|$)", href.group(1)))
    way = False
    for read in _reads(name):   # 읽는 법마다 따로 보고 하나라도 걸리면 누르지 않는다
        plain = _LIST.sub(" ", read)
        if goes and _COMMIT.search(plain) and not _COMMIT.search(_GO.sub(" ", plain)):   # '주문하기' 링크: 누르면 딸린 스크립트가 돌 수 있으니 주소로만 옮겨 간다
            way = True
            continue
        dim = last or re.sub(r"[\x00-\x7f가-힣ㄱ-ㅎㅏ-ㅣ\W\d_]", "", read)   # 뜻을 모르면 마무리 화면에서는 사용자에게 남긴다
        if said or _strange(name) or _COMMIT.search(plain) or (not goes and _glued(_COMMIT1, plain)) or (dim and not (goes or _CALM.search(plain))):
            return _mine(tab, "'%s' 누르기" % _clean(name), "'%s' 은(는) 누르지 않는다." % _clean(name))
    if way or (goes and any(_glued(_COMMIT1, _LIST.sub(" ", x)) for x in _reads(name))):
        return HOW, BY_URL, ""
    if _paying(tab) and not any(_SAFE.fullmatch(x) for x in _reads(name)):
        return (HOW, BY_URL, "") if goes else _mine(tab, "'%s' 누르기" % _clean(name), "돈을 내는 화면에서는 뜻이 뚜렷한 단추만 누른다.")
    return None


_CALLS = ("querySelector querySelectorAll getElementById getElementsByClassName getElementsByTagName getAttribute hasAttribute closest matches map filter find slice join trim "
          "from stringify includes match split test toString toLowerCase getBoundingClientRect some every").split()
_WORDS = set("document JSON Array Object String Number Math getComputedStyle true false null undefined typeof innerWidth innerHeight scrollY".split())
_JS_BAD = re.compile(r"(?i)[`\\/]|<<|>>|\.\s*on\w+|\]\s*\(|\)\s*\(|\?\.\s*\(|\[(?!\s*\d+\s*\]|\.\.\.)|(?<![=!<>])=(?![=>])|\+\+|--|\b(?:new|await|async|function|class|this|import|eval|delete|with|constructor|cookie|\w*storage|"
                     r"fetch|open|close|alert|submit|click|send\w*|request\w*|xml\w*|post\w*|assign|reload|write\w*|remove\w*|append\w*|set\w*|dispatch\w*|focus|navigat\w*|location|defaultview|execcommand|top|parent|opener)\b")


def _args(s, i):
    """s[i] 가 여는 괄호 바로 뒤일 때 그 부르기에 넘긴 것들"""
    out, deep, at = [], 0, i
    for k in range(i, len(s)):
        if s[k] in ")]}" and not deep:
            return out + [s[at:k]]
        deep += (s[k] in "([{") - (s[k] in ")]}")
        if s[k] == "," and not deep:
            out.append(s[at:k])
            at = k + 1
    return out + [s[at:]]


def _reads_only(js):
    """읽기만 하는 것이 뚜렷한 짧은 스크립트인가"""
    if _hit(_SECRET, js) or _glued(_SECRET1, js, False) or re.search(r"(?i)\bvalue|defaultValue", str(js or "")):   # 비밀 칸의 값을 읽는 길을 막는다. 칸에 적힌 것은 read_page 로 본다
        return False
    s = re.sub(r'"[^"\\\n]*"|\'[^\'\\\n]*\'', '""', str(js or ""))
    own = set(re.findall(r"\b(?:const|let)\s+([a-zA-Z_$]\w*)\s*=(?!=)", s)) | {w for a in re.findall(r"([\w$]+|\([\w$\s,]*\))\s*=>", s) for w in re.findall(r"[\w$]+", a)}
    s = re.sub(r"\b(?:const|let)\s+[a-zA-Z_$]\w*\s*=(?!=)", " ", s)
    if any(w not in own and w not in _WORDS for w in re.findall(r"(?<![\w$.])(?<!\. )[a-zA-Z_$][\w$]*", s.replace("...", " "))):   # 페이지가 만든 함수일 수 있다
        return False
    if re.search(r"\.\s*(?:map|filter|find|some|every)\s*\((?!\s*(?:[\w$]+|\([\w$\s,]*\))\s*=>)", s):   # 넘기는 함수는 그 자리에 적은 것만
        return False
    for m in re.finditer(r"\.\s*(?:from|stringify)\s*\(", s):   # 둘째부터는 불릴 수 있는 것이다
        if any(not re.match(r"\s*(?:null|\d+|\"\"|(?:[\w$]+|\([\w$\s,]*\))\s*=>.*)\s*$", a, re.S) for a in _args(s, m.end())[1:]):
            return False
    return len(s) < 2000 and not _JS_BAD.search(s) and all(
        (dot and w in _CALLS) or w == "getComputedStyle" for dot, w in re.findall(r"(\.\s*)?([\w$]+)\s*\(", s))


def _one(jid, t, ti):
    """동작 하나 → None(그대로) 또는 (기록할 말, AI 에게 줄 말, 카드에 적을 것)"""
    if t in READ:
        return None
    tab, act = _tab(jid, ti), str(ti.get("action") or "").lower()
    if t == "navigate":
        url = re.sub(r"[\x00-\x20]", "", str(ti.get("url") or "")).replace("\\", "/")   # 브라우저가 읽는 꼴로
        # 막을 것을 먼저 막고, 남은 것도 웹 주소(https://…, 이름:포트/…, 이름/…)일 때만 연다
        if re.match(r"(?i)\W*(?:javascript|data|vbscript|blob|file|view-source|filesystem):", url) or url != "about:blank" and not re.match(
                r"(?i)https?://[^/]|(?![a-z][\w+.-]*:(?!\d{1,5}(?:[/?#]|$)))[a-z0-9\[]", url):
            return HOW, NO_JS, ""
        to = urlsplit(url)
        way = [to.path + ("?" + to.query if to.query else "") + ("#" + to.fragment if to.fragment else "")]
        while len(way) < 6 and unquote(way[-1]) != way[-1]:
            way.append(unquote(way[-1]))
        if len(way) > 5 or any(_ACT.search(w) for w in way):
            return _mine(tab, "%s 열기" % _clean((to.hostname or "") + to.path, 70), "열기만 해도 지우거나 확정되는 주소일 수 있어 열지 않는다.")
        _forget(tab, True)
        tab["nav"] = None
        fresh = bool(re.match(r"(?i)https?://", url))   # 뒤로 가기는 적던 말을 되살릴 수 있다
        tab.update(clean=fresh, empty=fresh and tab["empty"], old=False)
        tab["say"] = "" if tab["empty"] else None
        return None
    if t == "gif_creator" and not ti.get("coordinate") and not ti.get("ref"):
        return None
    if t == "javascript_tool":
        return None if _reads_only(ti.get("text")) else (HOW, NO_JS, "")
    if t in ("file_upload", "upload_image", "gif_creator"):
        return _mine(tab, "파일 올리기", "파일을 사이트에 올리는 것은 바깥으로 보내는 일이라 하지 않는다.")
    if t == "form_input":
        got = tab["refs"].get(str(ti.get("ref") or ""))
        tab["old"] = False
        if not got:
            return HOW, FIELD_FIRST, ""
        no = _ai_no(tab, got[0], got[1])
        if no:
            return no
        if _on_ai(tab) and _leaks(ti.get("value")):
            return _mine(tab, "'%s' 칸 채우기" % _clean(got[1]), "열쇠나 비밀번호로 보이는 글, 다른 앱을 부르는 말은 적지 않는다.")
        if _ai_box(tab, got):
            tab.update(old=tab["empty"], empty=False, say=str(ti.get("value") or ""), clean=False, moved=True)   # 겹쳐 적으면 old 가 거짓이 된다
        if _secret(got[1]):
            return _mine(tab, "'%s' 칸 채우기" % _clean(got[1]), "비밀번호, 인증 번호, 카드 번호는 넣지 않는다.")
        if not _field(got):
            no = _button(tab, str(ti.get("ref")), "")
            if no:
                return no
        tab["focus"] = got
        return None
    if t != "computer":
        return HOW, BY_REF, ""   # 모르는 도구
    if act in LOOK:
        return None
    if act in CLICK:
        ref = str(ti.get("ref") or "")
        no = (HOW, BY_REF, "") if not ref or ti.get("coordinate") else _button(tab, ref, str(ti.get("action_summary") or ""))
        if no:
            return no
        tab["focus"] = got = tab["refs"][ref]
        tab["moved"] = True   # 커서가 어디로 갔는지 모른다
        tab["menu"] = tab["menu"] and (got[1] in _AI_MENU or got[1].lower() in ("도구 더보기", "more tools"))
        if not _field(tab["focus"]) and tab["focus"][0] not in PICK:   # 단추를 눌렀으니 페이지가 달라졌을 수 있다
            _forget(tab)
        return None
    if act in ("type", "key"):
        text, focus = str(ti.get("text") or ""), tab["focus"]
        field = focus and _field(focus)
        tab.update(clean=False, empty=False, old=False)
        if act == "key" and "esc" in text.lower():
            tab["menu"] = False
        if act == "key" and not all(_ENTER.fullmatch(k) and "space" not in k.lower() for k in text.split() or [""]):   # 붙여넣기, 지우기, 옮기기 뒤에는 칸에 무엇이 있는지 모른다. form_input 으로 새로 쓰면 다시 안다
            tab["say"] = None
        if act == "key" and text.split() and all(_MOVE.match(k) for k in text.split()):
            return None
        if act == "key" and re.match(r"(?i)^(?:shift\+)?tab$", text):
            tab["focus"] = None
            return None
        if re.search(r"(?i)\btab\b", text) if act == "key" else "\t" in text:   # 칸을 옮긴 뒤에 치는 것은 어디에 들어가는지 모른다
            return HOW, FIELD_FIRST, ""
        box = field and _ai_box(tab, focus)
        if act == "type" and field and _on_ai(tab):
            if box and re.search(r"[\r\n](?=.*\S)", text, re.S):   # 가운데 줄바꿈에서 앞쪽만 나간다
                return HOW, "[실행하지 않음] 줄바꿈은 보내기가 된다. 한 줄로 적거나 form_input 으로 채운다.", ""
            if box:   # 나눠 적어도 이어서 본다
                tab["say"] = None if tab["say"] is None or tab["moved"] and tab["say"] else tab["say"] + text
                tab["moved"] = False
            if _leaks(text) or _leaky(tab):
                return _mine(tab, "'%s' 칸 채우기" % _clean(focus[1]), "열쇠나 비밀번호로 보이는 글, 다른 앱을 부르는 말은 적지 않는다.")
        if _ENTER.search(text) if act == "key" else re.search(r"[\r\n]", text):
            if box:
                no = _sent(tab)
                if not no:
                    _forget(tab)
                return no
            if field and (focus[0] == "searchbox" or _SEARCH.search(focus[1])):
                _forget(tab)
                return None
            return _mine(tab, "Enter 로 내기", "찾기 칸이 아닌 곳의 Enter 는 제출일 수 있어 치지 않는다.") if field else (HOW, FIELD_FIRST, "")
        if not field:
            return HOW, FIELD_FIRST, ""
        return _mine(tab, "'%s' 칸 채우기" % _clean(focus[1]), "비밀번호, 인증 번호, 카드 번호는 넣지 않는다.") if _secret(focus[1]) else None
    return HOW, BY_REF, ""   # 끌기와 모르는 동작


def _copy(jid):
    return {k: dict(v, refs=dict(v["refs"]), going=set(v["going"])) for k, v in _job(jid)["tabs"].items()}


def stop(jid, name, ti, cid=""):
    """훅과 허락 도구가 같은 동작(cid)을 두 번 물으면 처음 판정을 그대로 준다.
    이 도구를 막아야 하면 (기록할 말, AI 에게 줄 말, 카드에 적을 것), 아니면 None."""
    t = tool(name)
    if not t:
        return None
    ti = ti if isinstance(ti, dict) else {}
    with LOCK:
        said = _job(jid)["said"]
        if cid and cid in said:
            return said[cid]
        was = _copy(jid)
        try:
            no = _batch(jid, ti) if t == "browser_batch" else _one(jid, t, ti)
        except ValueError:   # 읽을 수 없는 주소
            no = HOW, BY_REF, ""
        if no:
            _job(jid)["tabs"] = was
        elif t == "navigate":
            _tab(jid, ti)["going"].add(cid)
        if cid:
            said[cid] = no
            while len(said) > 200:
                said.pop(next(iter(said)))
        return no


def _batch(jid, ti):
    """묶음은 하나라도 걸리면 통째로 하지 않는다. 부르는 쪽이 자물쇠를 쥐고 있다."""
    acts = _acts(ti)
    if not acts:
        return HOW, BY_REF, ""
    for n, a in acts:
        no = (HOW, BY_REF, "") if n == "browser_batch" else _one(jid, n, a)
        if no:
            return no
        if n in ("find", "read_page"):   # 여기서 새로 매겨질 ref 의 이름은 아직 모른다
            _forget(_tab(jid, a))
    return None
