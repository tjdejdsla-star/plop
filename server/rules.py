# -*- coding: utf-8 -*-
"""Claude 없이도 되는 빠른 나누기와 문구 다듬기 (화면 시안의 규칙과 같음)."""
from __future__ import annotations
import oops  # c1-1210
import re

import config
try:
    from extbox import LONG as LONG_INPUT
except ImportError:  # 자료함 모듈이 없는 설치본도 긴 글은 한 덩어리로 받는다.
    LONG_INPUT = 4000


def _cats():
    """설정의 분류 목록 [(정규식, 이름)]. 틀린 정규식은 건너뛴다."""
    out = []
    for c in config.get().get("cats") or []:
        if isinstance(c, dict) and c.get("name") and c.get("match"):
            out.append((str(c["match"]), str(c["name"])))
    return out


def cat_names() -> list:
    names = [str(c["name"]) for c in config.get().get("cats") or [] if isinstance(c, dict) and c.get("name")]
    d = config.get().get("default_cat") or "작업실"
    return names + ([d] if d not in names else [])


def cat(text: str) -> str:
    for pat, name in _cats():
        try:
            if re.search(pat, text, re.I):
                return name
        except re.error:
            continue
    return config.get().get("default_cat") or "작업실"


_WEAK = re.compile(r"(,|，|\.(?=\s|$)|[!?？](?=\s)|\s그리고\s|^그리고\s|하고 나서|(?<=주고)\s+)")
# 앞 말에 붙는 뒷말: "파일은 만들지 마", "다른 것은 하지 마", "한 줄로만", "~말고"
_TAIL = re.compile(r"(지\s*(마|말|마세요|말아|말고)|하지\s*마|말고|빼고|제외하고|없이)[\s.!~요]*$|^(단|다만|대신|근데|그런데|참고로)(?:[\s,]|$)")


def _alone(piece: str) -> bool:
    """혼자서도 하나의 부탁·물음·내 할 일·의견으로 서는 조각인가."""
    t = piece.strip()
    if len(t) < 2 or _TAIL.search(t) or _CHAT.match(t):   # 인사·"…시험입니다"는 뒤 말의 머리말
        return False
    if is_feedback(t) and len(feedback_text(t)) >= 8:
        return True
    return kind(t) != "unsure" or is_mine(t)


# v1.15 나누기 정확도: 앞 부탁을 꾸미기만 하는 조각 (어떻게 할지, 예시, 덧말). 혼자 서는 일로 세지 않고 앞 조각에 붙인다.
# 사용자 실제 말에서 본 것: "나눠서 해 줘", "같이 논의해서 해 줘", "제미나이와 협력하고 …", "다만, 웹앱도 함께", "정말 최소한만 …", "아무것도 지우지 말고 글만 …"
_HOW = re.compile(r"^\s*([(（]|(필요하다면|필요하면|가능하면|되도록|웬만하면)\s|(그리고\s*)?(다만|단|대신|근데|그런데|참고로|정말|즉|그러니까|그니까|특히|예를\s*들어|이를테면|사이사이|진행하면서|하면서|할\s*때|할때|그때)(?:[\s,]|$)"
                  r"|.*(나눠서|논의해서|협의해서|협력해|협력하고|검토하는\s*과정|확인하는\s*과정|에이전트도|여러\s*세션|세션을\s*세분화|지\s*말고|하지\s*말고|않고\s*\S*만|없이\s*\S*만)"
                  r"|(나눠서|같이\s*논의해서|함께\s*논의해서|논의해서)\s*(해|하기|해\s*줘|해\s*주세요)[\s.!~]*$)")
# 늘어놓은 예시가 이어지는 조각: "인스타 로그인하기, 회사에서 뭐 가져오기 이런 …", "SHOP, 책장, 플롭 같은 …"
_EXAMPLE = re.compile(r"^\s*\S+(\s+\S+){0,3}\s*(이런|이런것|이런\s*것|같은|처럼|등등|등)(\s|$)")
_GLUE = re.compile(r"(^|[\s,.])(다만|단|대신|근데|그런데|참고로|그리고|즉|특히)[\s,]*$")
_URL_ONLY = re.compile(r"^\s*(https?://\S+|www\.\S+)\s*$", re.I)


# 1.16.5 부탁 뒤에 덧붙인 설명: "손님들이 보는 화면이야", "내일까지야", "급한 거거든". 시키는 말이 아니라 앞 일의 사정이다.
_NOTE = re.compile(r"(이야|야|이에요|예요|에요|이에여|입니다|이거든|거든|거든요|이니까|니까|이라서|라서|이래|래|이래요|래요|이잖아|잖아|이고요|이고)[\s.!~]*$")


def _addon(piece: str) -> bool:
    """혼자 일이 아니라 앞 조각을 꾸미는 말인가."""
    t = piece.strip()
    if _NOTE.search(t) and kind(t) == "unsure" and not is_mine(t) and not is_feedback(t):
        return True
    return bool(_TAIL.search(t) or _HOW.search(t) or (len(t) <= 14 and re.search(r"만[\s.!~]*$", t)))


_JOIN = re.compile(r"(는데|은데|해서|하고|이고|고|며|면|등|및|와|과|랑|이나|거나|부터|에서|으로|로|을|를|의|도|은|는|이|가)$")


def _item(piece: str) -> bool:
    """앞의 부탁 뒤에 쉼표로 늘어놓은 짧은 할 일 이름인가 ("…써 줘, 포스터 아이디어")."""
    t = piece.strip()
    return 2 <= len(t) <= 24 and len(t.split()) <= 4 and not _TAIL.search(t) and not _JOIN.search(t)


def _lines(text: str) -> list:
    """줄 단위로 가르되, 혼자 서지 못하는 줄은 이웃 줄에 붙인다 (v1.15).
    - 앞 줄을 꾸미는 줄(다만…, 나눠서 해 줘, 근데 …고민이야)은 앞 줄에
    - 주소만 있는 줄, "대화 출력 대기시"처럼 말이 끝나지 않은 줄은 다음 줄에
    - 혼자 서지 못하는 덧말 줄("애니메이션 변칙성이 없어 전체적으로")은 앞 줄에"""
    raw = [x for x in re.split(r"\n|;", text) if len(x.strip()) >= 2]
    out, carry = [], ""
    for line in raw:
        t = line.strip()
        if carry:
            t, carry = carry + " " + t, ""
        if out and (_addon(t) or not (_alone(t) or _item_line(t))):
            if _URL_ONLY.match(t) or _open_end(t):
                carry = t
                continue
            out[-1] = out[-1] + " " + t
            continue
        if _URL_ONLY.match(t) or (_open_end(t) and not _alone(t)):
            carry = t
            continue
        out.append(t)
    if carry:
        if out:
            out[-1] = out[-1] + " " + carry
        else:
            out.append(carry)
    return out


_OPEN_END = re.compile(r"(시|때|에서|에는|중에|하면|는데|은데|고|며|면서|뒤에|다음에|위해|위해서|대해|대해서)$")


def _open_end(t: str) -> bool:
    """말이 끝나지 않고 다음 줄로 이어지는 줄인가 ("대화 출력 대기시", "뒤에")."""
    return bool(_OPEN_END.search(t.strip(" .,")))


def _item_line(t: str) -> bool:
    """줄 하나로 늘어놓은 할 일 이름 ("- 포스터 만들기")."""
    return bool(re.match(r"^\s*([-•*·]|\d+[.)])\s*\S", t))


# 1.16.9 앱이 프로젝트 화면에서 보낼 때 끝에 붙이는 "(프로젝트: 여행)" 줄은 사람이 한 말이 아니라 어디서 보냈는지 표시다.
# 말을 가를 때는 떼고 보고(그래야 "안녕"이 인사로 읽힌다), 일·대화에는 다시 붙여 넘긴다.
_PROJ_TAG = re.compile(r"\s*\n?\s*\((프로젝트|project)\s*[:：]\s*[^()\n]{1,60}\)?\s*$", re.I)


def tag_name(tag: str) -> str:
    """"(프로젝트: 여행)" → "여행"."""
    m = re.match(r"^\(\s*(?:프로젝트|project)\s*[:：]\s*(.*?)\s*\)$", str(tag or "").strip(), re.I)
    return m.group(1) if m else ""


def strip_tag(text: str):
    """(프로젝트 표시를 뗀 글, 뗀 표시 "(프로젝트: 여행)" 또는 "")."""
    t = str(text or "")
    m = _PROJ_TAG.search(t)
    if not m or not t[:m.start()].strip():
        return t, ""
    return t[:m.start()].rstrip(), m.group(0).strip()


# split-1210 머리 줄만 있는 줄("할 일", "오늘 할 일:", "[할일]", "todo")과 그 아래 늘어놓은 줄들.
# 12-07 "할 일 / 2팀은 … 12월 10일에 … / 1, 3팀은 … 12월 15일에 …" 가 한 덩이 할 일로 붙어 제목이 잘리고 날짜가 하나만 남았다.
_HEAD_ONLY = None


def _head_list(text: str):
    """머리 줄 + 둘 이상의 줄이면 ["할 일: 첫 줄", "할 일: 둘째 줄", …] (앞 줄을 꾸미는 덧말 줄은 앞 줄에 붙인다). 아니면 None."""
    global _HEAD_ONLY
    if _HEAD_ONLY is None:
        _HEAD_ONLY = re.compile(r"^\s*(\[\s*" + _TD + r"\s*\]|" + _TD_WHEN + _TD + r"|todo|to-?do)\s*[:：\-]?\s*$", re.I)
    lines = [x.strip() for x in str(text or "").split("\n") if x.strip()]
    if len(lines) < 3 or not _HEAD_ONLY.match(lines[0]):
        return None
    head = re.sub(r"\s*[:：\-]\s*$", "", lines[0]).strip("[] ") or "할 일"
    items = []
    for ln in lines[1:]:
        ln = re.sub(r"^\s*([-•*·]|\d+[.)])\s+", "", ln).strip()
        if items and _addon(ln) and not _alone(ln):
            items[-1] += " " + ln
        elif len(ln) > 1:
            items.append(ln)
    return ["%s: %s" % (head, it) for it in items] if len(items) >= 2 else None


def split(text: str) -> list:
    """글을 일 단위로 가른다 (AI 가 다듬기 전의 빠른 나누기).
    줄바꿈과 ; 은 늘 가른다. 쉼표·마침표·"그리고"는 앞쪽이 혼자 서는 부탁이고 뒤쪽도 부탁이거나 짧은 할 일 이름일 때만 가른다.
    그래서 "…한 줄로 답해 줘. 파일은 만들지 마."나 "A, B 그리고 C 정리해 줘"가 조각나지 않는다."""
    text = strip_tag(text)[0]
    # 긴 원문은 줄마다 일로 나누면 뒤쪽이 접수 목록(8개)에서 사라진다.
    if len(text) > LONG_INPUT:
        return [text.strip()]
    listed = _head_list(text)   # split-1210 "할 일" 머리 줄 아래 늘어놓은 줄은 하나씩
    if listed:
        return listed
    out = []
    for line in _lines(text):
        bits = _WEAK.split(line)  # [조각, 가름말, 조각, 가름말, …]
        cur, ok = bits[0], _alone(bits[0])
        stick = bool(_GLUE.search(cur))
        for i in range(1, len(bits), 2):
            sep, nxt = bits[i], bits[i + 1]
            if not nxt.strip():
                cur += sep + nxt
            elif ok and not stick and not _addon(nxt) and not (sep.strip() in (",", "，") and _EXAMPLE.search(nxt)) and (_alone(nxt) or _item(nxt)):
                out.append(cur)
                cur, ok = nxt, True
            else:
                cur = cur + sep + nxt
                ok = _alone(cur)
            stick = bool(_GLUE.search(cur))   # "…다만," 처럼 이음말로 끝났으면 다음 조각도 붙인다
        out.append(cur)
    out = [re.sub(r"\s+", " ", p).strip(" ,，") for p in out]
    out = [p for p in out if len(p) > 1]
    return out or [text.strip()]


_E = r"\s*(줘|주세요|줄래|줘요)[.!?~]*$"
_P = r"\s*(을|를|도|좀)?\s*"
_R = [
    (_P + r"(만들어|만들어서)" + _E, " 만들기"),
    (_P + r"(알려|찾아봐|찾아|알아봐)" + _E, " 알아보기"),
    (_P + r"정리\s*(해|해서)" + _E, " 정리하기"),
    (_P + r"(써|작성해)" + _E, " 쓰기"),
    (_P + r"(고쳐|수정해)" + _E, " 고치기"),
    (_P + r"(봐|확인해|검토해)" + _E, " 확인하기"),
    (_P + r"(해|해서)" + _E, " 하기"),
    (r"\s*(부탁해|부탁|해야\s*함|해야\s*돼|해야지|할\s*것)[.!?~]*$", ""),
    (r"아이디어$", "아이디어 내기"),
]


def tidy(s: str) -> str:
    s = re.sub(r"^(또|아 맞다|음+|아|참|일단)\s+", "", s)
    s = re.sub(r"\s+(좀|한번|빨리|일단)(?=\s)", "", s)
    s = re.sub(r"\s+", " ", s).strip()
    for pat, rep in _R:
        new = re.sub(pat, rep, s)
        if new != s:
            s = new
            break
    s = s.strip(" .!?~")
    return s[:40] if s else "새 일"


def default_plan() -> list:
    who = "AI"
    with oops.quiet():   # 일 처리 순서의 첫 엔진 이름을 적는다 (기본 Claude)
        import engines
        ch = engines.chain("work")
        if ch:
            who = ch[0][0].label
    return [
        {"t": "무엇을 원하는지 정리", "who": who, "s": "c"},
        {"t": "결과 만들기", "who": who, "s": "w"},
        {"t": "확인하고 저장", "who": who, "s": "w"},
    ]


# ---- 질문(바로 답하기)과 일(목록으로 처리) 가르기
_TASK = re.compile(r"(해|만들어|써|작성해|정리해|고쳐|수정해|바꿔|보내|올려|옮겨|저장해|추가해|넣어|설치해|등록해|준비해|그려|뽑아|찾아|조사해|확인해|검토해|기획해|구축해|분석해|요약해|번역해|돌려|실행해"
                   r"|(?:내려|다운)?받아|켜|꺼|닫아|열어|세어|틀어|비워|지워|멈춰|검색해|알아봐|구현해|적용해|기록해|분류해)\s*(줘|주세요|줄래|주라|놔|둬|봐\s*줘|봐줘|줄\s*수)|해야\s*(해|함|돼|한다|지|겠)|할\s*것\s*$|부탁|(하기|쓰기|만들기|고치기|알아보기)[\s.!~]*$"
                   # v1.12: "…구현해", "…저장해"처럼 '줘' 없이 시키는 말끝 (물음표로 끝나면 물음)
                   r"|(구현|적용|기록|분류|저장|정리|작성|수정|조사|분석|기획|요약|번역|설치|등록|준비|추가|실행|검색)해(\s*(라|봐))?[\s.!~]*$")
_TELL = re.compile(r"(알려|설명해|말해|가르쳐|얘기해)\s*(줘|주세요|줄래|줄\s*수)")
_QEND = re.compile(r"(뭐야|뭐지|뭘까|뭔가요|일까|인가|인가요|인지|나요|가요|을까|ㄹ까|될까|할까|어때|어떨까|맞아|맞지|맞나|있어|없어|있나|없나|됐어|됐나|됐니|언제야|어디야|누구야|몇\s*\S+|얼마야|얼마나\s*\S+|왜\s*\S+|어떻게\s*\S+)[\s.!~]*$")


# v1.15: 사용자 실제 말에서 '줘' 없이 맡기던 말끝들 (바람·당위·제안·반말 시킴·이름꼴 끝). 물음표로 끝나면 물음.
_WANT = re.compile(r"(으면|면)\s*(좋겠|좋겟|좋을\s*(듯|것\s*같))|해도\s*(돼|된다|괜찮아|좋아)[\s.!~]*(?!\?)|해\s*봐[\s.!~]*$|(해|하)라[\s.!~]*$|고\s*싶(어|다|네|은데|음)|있어야\s*(지|해|돼|겠|할\s*듯)|야\s*할\s*(듯|것\s*같)|해야겠"
                   r"|(되|하|바뀌|보이|움직이|열리|뜨|나오)게\s*(해|하자|좀|만들어)?[\s.!~]*$|[가-힣](하|해|주)자[\s.!~]*$"
                   r"|(없애|바꿔|고쳐|줄여|넣어|다듬어|새로\s*짜|다시\s*짜|구현해|적용해|세분화해|원상복구해|개선해|정리해|되돌려)\s*(라|봐|줘|주고|놔|둬)?[\s.!~]*$"
                   r"|(높여|낮춰|늘려|줄여|바꿔|고쳐|만들어|없애|넣어|다듬어|맞춰|키워|살려)\s*주(고|면|시고)(\s|,|$)"
                   r"|(하|쓰|출력하|보내|띄우|넣)지\s*마(라|세요|요)?[\s.!~]*$|(만들|할|낼|쓸|둘|볼|넣을|고칠)\s*것(?!\s*같)(?=[\s,.]|$)"
                   r"|(변경|개선|수정|구현|적용|정리|조사|도입|추가|제거|삭제|통일|반영|설치)[\s.!~]*$"
                   r"|[가-힣]\s?(줘|주세요|줄래|주라)(?=[\s.,!~]|$)|보여\s*(줘|주세요)|[가-힣]\s?주(고|시고)(?=[\s,]|$)"
                   r"|(더|좀|조금|약간)\s*[가-힣]{1,5}게[\s.!~]*$|다시\s*(돌려|켜|해|만들어|올려|넣어)[\s.!~]*$|(돌려|켜|꺼)\s*(봐|줘)?[\s.!~]*$")   # 1.16.10: 다시 시키는 말("~라고", "~서 다시")은 낱말로 정하지 않는다. 남 이야기("친구가 오라고 해서")와 갈리지 않아서, 앞 대화를 보는 AI 가 정한다
_ASKED = re.compile(r"(요청|부탁|말)\S{0,3}\s*했는데\s*(\S+\s*){0,2}(안\s*|아직|그대로|없)")
# 고장 알림: 물음이 아니면 고쳐 달라는 말로 본다 ("동작하지 않아", "너무 넓음", "모션도 어색하네")
_BROKEN = re.compile(r"(오류|버그|에러)\S*\s*(있|나|떠|생)|안\s*(보여|보이네|눌려|눌러져|먹혀|열려|켜져|꺼져|나와|들려|넘어가|바뀌어|바뀌네)|(?<!나쁘)(?<!싫)(?<!괜찮)지\s*않(아|네|음|는다|고)|이렇게\s*(떠|나와|보여|돼|뜨네)|(보임|안\s*됨|깨짐|안\s*뜸)[\s.!~]*$|안\s*움직|동작\S*\s*않|작동\S*\s*(안|않)|어색하|끊기|깨져|깨지|찐빠"
                     r"|너무\s*(자주|넓|좁|커|크|작|어둡|밝|많|느리|느려|길|짧|위태|뒤에|앞에|빨라|빠르|귀를)")
# 물음표 없이 묻는 말: "왜 맥화면 조작못해", "…왜 아직도 외부로 나가는거야", "필요한게 뭘지"
_QWORD = re.compile(r"^\s*왜\s|(무슨|어떤|어느|무엇)\s.*(야|이야|니|냐|지|데)[\s.!~]*$|(뭐|뭘|몇|얼마|어디|언제|누가)\s*\S*\s*(남았어|있어|했어|됐어|돼|해|야)[\s.!~]*$|(왜|뭐|뭘|어떻게|언제|어디|누가|몇)\S*\s.*(거야|건데|거지|건지|는지|ㄹ지|뭘지|을지|일지|할지|될지)[\s.!~]*$|(뭘지|일지|될지|할지|을지)[\s.!~]*$")
# 인사·짧은 시험 말·추천 부탁은 대화로 바로
_CHAT = re.compile(r"^\s*(안녕\S*|하이|헬로|hi|hello|ㅎㅇ|굿모닝|좋은\s*아침|잘\s*자|고마워\S*|감사\S*|ㅇㅋ|오케이|ok|응|어|넵|네|아니|ㄴㄴ|ㅋ+|ㅎ+|\d{1,2}"
                   r"|테스트\S*|시험\S*|\S{1,8}\s*(테스트|시험)\S*|(테스트|시험)\s*\S{1,6}|집\s*도착\S*|나\s*왔어\S*|들었어\S*"
                   r"|(안녕\S*\s*)?.{0,24}(연결\s*)?(시험|테스트)(이야|입니다|이에요|예요|중|해\s*볼게|해볼게)\S*)[\s.!?~]*$", re.I)
_CHAT_WORD = re.compile(r"고마워|고맙|감사|좋아|좋네|ㅋㅋ|ㅎㅎ|귀엽|굿|대박|오케이|알겠어|알았어|수고|잘했어|최고")
_RECO = re.compile(r"추천\s*(좀|해|해\s*줘|해줘|부탁|줘)|추천해\s*줄래|코스\s*(좀|알려)|코스[\s.!?~]*$|추천[\s.!?~]*$|날씨[\s.!?~]*$|몇\s*시[\s.!?~]*")


# 1.16.6 "…복사해. 그 뒤에 올려. 끝나면 알려줘"처럼 시키는 말 뒤에 붙은 '알려 줘'는 결과를 알려 달라는 말이다: 일로 본다
_DO = re.compile(r"(해|돌려|올려|만들어|지워|옮겨|바꿔|고쳐|넣어|붙여|열어|닫아|켜|꺼|보내|합쳐|받아\s*와|가져\s*와)\s*([.!(]|$)")


_DO_THEN = re.compile(r"(켜|꺼|돌려|올려|복사해|실행해|설치해|만들어|고쳐|바꿔|옮겨|지워|보내|붙여|합쳐|빌드해|배포해)(고|서)(\s|,|$)")   # "켜고 …알려줘", "돌려서 …알려줘"


def _tell_with_work(t: str) -> bool:
    rest = _TELL.sub(" ", t)
    for s in re.split(r"[.!\n]+", rest):
        s = s.strip()
        if s and (_TASK.search(s) or _WANT.search(s) or _DO.search(s)):
            return True
        m = _DO_THEN.search(s) if s else None
        if m and not re.search(r"(어떻게|왜|뭐|뭘|무엇|무슨|언제|어디|누가|어느)", s[:m.start()]):   # "어떻게 켜고 끄는지 알려줘"는 물음
            return True
    return False


def report_ask(text: str) -> bool:
    """1.16.9 시키는 말과 한 글에 온 "…도 같이 알려 줘"가 그 일의 결과·사정을 알려 달라는 말인가.
    물음표·물음말이 없고 "…도", "같이", "끝나면", "결과"처럼 그 일에 이어진 말이면 그 일의 보고 부탁으로 본다."""
    t = strip_tag(text)[0].strip()
    return bool(_TELL.search(t)) and not re.search(r"[?？]", t) and not _RECO.search(t) and not _QWORD.search(t) \
        and not re.search(r"(어떻게|왜|뭐|뭘|무엇|무슨|언제|어디|누가|어느|몇)", t) \
        and bool(re.search(r"[가-힣]도\s|같이|함께|끝나면|끝내면|다\s*되면|마치면|올린\s*뒤|결과|했는지|됐는지|들어갔는지|만들었는지", t))


# askfirst-1203: 시키는 낱말이 있어도 말끝이 되는지·할 수 있는지를 묻는 물음이면 규칙이 일로 정하지 않는다.
# 대화 AI 가 앞 맥락과 함께 보고 먼저 답한 뒤, 해 둘 일이 있으면 답과 함께 일로 넘긴다. 부탁하는 말끝(줘·줄래·줄 수 있어)은 그대로 일.
_ASKING_END = re.compile(r"([?？]|돼|되나|되니|될까|되나요|돼요|될까요|가능해|가능할까|가능한가|가능하니|가능해요|가능할까요|가능한가요"
                         r"|있어|있나|있니|있을까|있어요|있나요|있을까요|어때|어떨까|맞아|맞지|맞나)\s*(플롭|plop)?[\s.!~?？]*$", re.I)
_REQ_END = re.compile(r"(줘|줘요|주세요|줄래|줄래요|주라|주실래요|주겠어|주겠니|줄\s*수\s*(있어|있나|있니|있을까|있어요|있나요|있을까요)"
                      r"|주실\s*수\s*(있어요|있나요|있을까요|있으세요)|부탁(해|해요|드려요|드립니다)?)\s*(플롭|plop)?[\s.!~?？]*$", re.I)


_SOCIAL_REQUEST = re.compile(
    r"(?:(?:나랑|잠깐|우리|나|오늘|좀|그냥|너무|정말|많이|한\s*마디만?|재밌는|재미있는|웃긴|따뜻한|짧은|"
    r"심심해|심심한데|힘들어|힘들다|힘들었어|힘든데|지쳤어|피곤해|기분이\s*별로야)[, .!]*){0,8}"
    r"(?:수다|잡담|대화|얘기|이야기|농담|위로|응원|칭찬|말동무|놀아|괜찮다고)(?:나|를|을|도)?\s*"
    r"(?:한\s*(?:마디|번)|하나|좀)?\s*(?:떨어|나눠|들려|해|해\s*보)?\s*(?:줘|주세요|줄래|하자|할까|자|해|떨자)[요.!?~ ]*")


def social_request(text):
    return len(text) < 90 and bool(_SOCIAL_REQUEST.fullmatch(text.strip()))


def kind(text: str) -> str:
    """'ask' 바로 답할 질문, 'task' 목록으로 맡길 일, 'unsure' 애매함(대화 쪽에서 판단)."""
    t = strip_tag(text)[0].strip()
    if social_request(t) or (_TELL.search(t) and not _tell_with_work(t)):
        return "ask"
    if _CHAT.match(t) or _RECO.search(t) or (len(t) <= 12 and _CHAT_WORD.search(t) and not _TASK.search(t)):
        return "ask"
    if _TASK.search(t):
        if _ASKING_END.search(t) and not _REQ_END.search(t):   # askfirst-1203 "삭제해 줘, 이런 것도 돼?" 는 먼저 답할 물음
            return "unsure"
        return "task"
    if _ASKED.search(t):   # "요청했는데 안 움직이는데?" 는 물음이 아니라 다시 해 달라는 말
        return "task"
    if t.endswith(("?", "？")):
        return "ask"
    if re.search(r"[?？]", re.sub(r"https?://\S+", "", t)) and not _WANT.search(t):   # v1.15.1 "승인은 언제나? 금요일에 결제했는데" 처럼 물음 뒤에 사정을 붙인 말
        return "ask"
    if _WANT.search(t) or (_BROKEN.search(t) and not t.startswith("왜")):
        return "task"
    if _QEND.search(t) or _QWORD.search(t):
        return "ask"
    return "unsure"


# ---- 내가 직접 할 일 가르기 ("내일 열쇠 반납해야 해"처럼 AI 가 대신 못 하는 일)
_ASKAI = re.compile(r"(줘|주세요|줄래|주라|부탁)")
_MUST = re.compile(r"(해야|야)\s*(해|함|돼|된다|한다|지|겠|하는데)|할\s*것\s*$|잊지\s*말|까먹지|기억해|챙기기|하기\s*$|[가-힣]기\s*$")
# 때가 붙으면 내 할 일로 보는 말 ("3시에 책 반납", "모레 치과 상담 있어") - v1.15
_EVENT = re.compile(r"반납|제출|마감|상담|회의|미팅|면접|진료|치과|병원|약속|모임|출장|연수|방문|예약|결제|입금|송금|이체")
_PAST = re.compile(r"(했|였|었|았|갔|왔|냈|샀|됐)(는데|어|음|다|지|잖아)[\s.!~]*$|(저번|지난)\s*주|어제|그저께")   # 이미 한 일은 할 일이 아니다 (v1.15.1)
_BODY = re.compile(r"마트|장\s*보|반납|제출|내야|가야|가기|다녀|들러|들르|방문|참석|사야|사 ?오기|전화|연락|만나|챙기|챙겨|예약|결제|입금|송금|이체|병원|약속|서명|도장|빌리|돌려주|청소|빨래|운동|먹어야")
# 822: AI 가 대신 해 볼 수 있는 글·자료 일 ("사업계획서 작성"). 이런 할 일은 바로 정하지 않고 맡길지 묻는다
_AIWORK = re.compile(r"작성|초안|쓰기|써\s*(보기|두기|놓기)|만들|정리|조사|알아보|찾아보|요약|번역|계획서|보고서|기획|구상|안내문|공문|문서|자료|"
                     r"PPT|ppt|슬라이드|발표\s*자료|분석|검토|계산|편집|설계|문항|"
                     r"메일\s*(쓰|작성|초안)|답장|원고|시안|규칙표|목록\s*(만들|정리)|코드|코딩")
# 손·몸으로 해야 하는 일 (모눈종이에 칠하기, 사진 찍기)
_HANDS = re.compile(r"칠해|칠하|오려|오리기|붙여|붙이기|접어|접기|찍어|찍기|촬영|만져|가져|들고|옮기|설치|정리\s*정돈|치우")


def hands_only(text: str) -> bool:
    """몸·손으로만 할 수 있는 한 걸음이면 True (AI 몫으로 보이는 글·자료 일이 하나도 없을 때)."""
    t = strip_tag(str(text or ""))[0]
    return bool(_BODY.search(t) or _HANDS.search(t)) and not _AIWORK.search(t)


# "할 일"이라고 짚어 보낸 말 (플롭-206, 사용자 11-30 "할일이라고 해서 보내면 잘 해석해야 할 듯, 아니면 물어보거나")
_TD = r"(내\s*|나의\s*)?할\s*일\s*(목록|리스트)?"
_TD_PUT = r"(추가|넣|올려|올리|적어|적|등록|담아|담|저장|남겨)"
_TD_WHEN = r"((오늘|내일|모레|이번\s*주|다음\s*주|담주|주말|이따|나중에|[월화수목금토일]요일)\s*(의|에)?\s*)?"
_TD_HEAD = re.compile(r"^\s*(\[\s*" + _TD + r"\s*\]|" + _TD_WHEN + _TD + r"\s*[:：\-]|todo\s*[:：\-]?|" + _TD_WHEN + _TD + r"(?=\s))\s*", re.I)
_TD_ADD0 = re.compile(r"^\s*" + _TD + r"\s*(에|에다|로|으로)?\s*" + _TD_PUT + r"[가-힣]*(\s*(줘|주세요|줄래|주라))?(\s*[:：]\s*|\s+)(?P<x>(?!(줘|주세요|줄래|주라)[\s.!~]*$).{2,})$")
_TD_ADD = re.compile(r"\s*(을|를|도|은|는)?\s*" + _TD + r"\s*(에|에다|에다가|로|으로)\s*" + _TD_PUT + r"[가-힣\s]*[.!~]*$")
_TD_ADD2 = re.compile(r"^\s*" + _TD + r"\s*에\s*(?P<x>.+?)\s*(을|를|도)?\s*" + _TD_PUT + r"[가-힣\s]*[.!~]*$")
# 12-03 "내일 아홉시 유지안 장기결석회의 할일 등록": 조사 없이 "… 할 일 등록(해 줘)"로 끝나는 말. 뒤에 붙는 것은 부탁 말끝만 허용한다
_TD_ADD3 = re.compile(r"\s*(을|를|도|은|는)?\s*" + _TD + r"\s*(좀\s*)?" + _TD_PUT +
                      r"[가-힣]{0,4}(\s*(좀|줘|주세요|줄래|주라|둬|둬요|놔|놔줘|부탁해|부탁해요|부탁|해|해줘|해요|해주세요|하기|요))*[\s.!~]*$")
# 때·가리키는 말만 남으면 제목이 아니다 ("오늘 할 일 적어 줘" = 목록을 묻거나 앞 내용을 가리킴, AI 가 가른다)
_TD_BARE = re.compile(r"^\s*(오늘|내일|모레|이번\s*주|다음\s*주|담주|주말|이거|그거|저거|이것|그것|이건|그건|이걸|그걸|위에\s*거|위\s*내용|이\s*내용|사진\s*내용|이\s*사진|사진)?\s*(도|은|는|을|를)?\s*$")
# "할 일"이 문장 가운데 말감으로 들어간 긴 말 ("내가 할일 물어보면 … 말해야지")은 할 일 올리기가 아니다
_TD_CLAUSE = re.compile(r"(으면|하면|보면|라면|이면|려면|는데|지만|니까|아니라|해야지|돼야지|줘야지|하도록|하게)\s")
_TD_TAIL = re.compile(r"\s*(은|는)?\s*(내가|내|제가)\s*할\s*일(이야|임|이다|이에요|이요|로|이니까)?[\s.!~]*$")
_TD_ANY = re.compile(r"(^|[\s,(])할\s*일")
_TD_AI = re.compile(r"(너|네|니|AI|에이전트|클로드|제미나이|플롭|plop)\s*\S{0,2}\s*할\s*일", re.I)   # "네가 할 일"은 AI 몫
_TD_ABOUT = re.compile(r"할\s*일\s*(목록|리스트)?\s*(이|은|는|도|을|를|좀)?\s*(정리|보여|알려|뭐|뭘|몇|확인|많|없|남|너무|산더미|다\s*했|끝)")


def todo(text: str):
    """할 일로 올려 달라는 말이면 ("mine", 제목), "할 일"이 들어 있지만 누구 몫인지 애매하면 ("ask", 제목), 아니면 (None, "")."""
    t = re.sub(r"\s+", " ", text).strip()
    if not _TD_ANY.search(t) and not re.match(r"\s*todo\b", t, re.I) or _TD_AI.search(t) or len(t) > 120:
        return None, ""
    m = _TD_ADD0.match(t) or _TD_ADD2.match(t)
    if m:
        return "mine", m.group("x")
    if _TD_ADD.search(t):   # 올릴 것이 빠진 말("할 일로 올려 줘")은 여기서 정하지 않는다
        return ("mine", _TD_ADD.sub("", t)) if len(_TD_ADD.sub("", t).strip()) >= 2 else (None, "")
    m3 = _TD_ADD3.search(t)
    if m3 and m3.start() > 0 and not _TD_ABOUT.search(t):
        x = t[:m3.start()]
        if _TD_BARE.match(x) or len(x.strip()) < 2:
            return None, ""
        return "mine", x
    if _TD_ABOUT.search(t) or re.search(r"[?？]", t) or _QWORD.search(t):   # "할 일 뭐 남았어", "할 일 정리해 줘"는 목록을 묻는 말
        return None, ""
    h = _TD_HEAD.match(t)
    if h and len(t[h.end():].strip()) >= 2:
        return "mine", t[h.end():]
    if _TD_TAIL.search(t) and len(_TD_TAIL.sub("", t).strip()) >= 2:
        return "mine", _TD_TAIL.sub("", t)
    if len(t) > 40 or _TD_CLAUSE.search(t + " "):
        return None, ""
    return "ask", t


def is_mine(text: str) -> bool:
    """사람이 몸으로 직접 해야 하는 일로 보이면 True. 확실할 때만 True 를 낸다(나머지는 AI 가 다시 가른다)."""
    t = strip_tag(text)[0].strip()
    if todo(t)[0]:   # "할 일"이라고 짚은 말은 줘가 붙어도 내 할 일 (애매하면 올려 두고 화면이 AI 에게 맡길지 묻는다)
        return True
    if _ASKAI.search(t) or re.search(r"[?？]", re.sub(r"https?://\S+", "", t)) or _PAST.search(t) or _QWORD.search(t):
        return False
    # 때와 의무가 모두 명시된 개인 업무. 입력 요청·질문·과거 보고는 위에서 제외한다.
    if (len(t) <= 64 and re.search(r"(입력|등록|채점|출근|보고|검수|결재|확인)\s*해야\s*(해|돼|함|한다|겠어|지|해요|돼요)[.!~]*$", t)
            and not re.search(r"(?:네가|니가|너가|당신|플롭|plop|AI|에이전트|시스템|프로그램|앱이|자동으로)", t, re.I)
            and due(t)):
        return True
    if _MUST.search(t) and _BODY.search(t):
        return True
    # v1.15: 때가 붙은 개인 일정 ("3시에 책 반납", "모레 치과 상담 있어"). 플롭에게 시키는 말끝이면 아니다
    if _EVENT.search(t) and not _TASK.search(t) and not _WANT.search(t) and len(t) <= 40:
        d = due(t)
        return bool(d and d.get("phrase"))
    return False


# 숫자로만 적은 날짜("12/24", "12.24.", "12/24(목)")를 "12월 24일"로 읽는다. 버전(2.0.1)·분수·단위가 붙은 수(1.5배)는 건드리지 않는다.
_NUM_DATE = re.compile(r"(?<![\w./])(1[0-2]|0?[1-9])\s?([/.])\s?(3[01]|[12]\d|0?[1-9])\.?(?![\d./%])(\s?[(（][월화수목금토일][)）])?"
                       r"(?!\s*(?:조각|정도|쯤|만큼|이상|이하|컵|스푼|큰술|작은술|배|개|명|번|점|퍼|프로|버전|판|kg|g|cm|mm|km|m|ml|l|gb|mb|인치|원|만|억|천|달러|시간|분|초|년|월|주|회|쪽|장|권|차|도)\b)", re.I)
_DATE_CUE = re.compile(r"\s*(일|날|에|까지|부터|[월화수목금토일]요일|오전|오후|아침|점심|저녁|밤|낮|새벽|\d{1,2}\s*시)")
_FRACTION = {(1, 2), (1, 3), (2, 3), (1, 4), (3, 4)}


def _num_date(t: str) -> str:
    def fix(m):
        mo, sep, d = int(m.group(1)), m.group(2), int(m.group(3))
        if d > (29 if mo == 2 else 30 if mo in (4, 6, 9, 11) else 31):
            return m.group(0)
        if re.search(r"20\d\d\s?[./]\s?$", t[:m.start()]):
            return m.group(0)      # "2026. 12. 26." 은 해까지 한꺼번에 읽는다(when)
        cue = bool(m.group(4) or _DATE_CUE.match(t[m.end():]))
        if sep == "." and not (cue or m.start() == 0 or m.end() == len(t)):
            return m.group(0)      # 점으로 적은 것은 문장 맨 앞·맨 끝이거나 뒤에 때 말이 올 때만 날짜로 본다
        if sep == "/" and (mo, d) in _FRACTION and not cue:
            return m.group(0)      # 1/2·3/4 같은 흔한 분수는 뒤에 때 말이 올 때만
        return "%d월 %d일" % (mo, d)
    return _NUM_DATE.sub(fix, t)


def due(text: str, now=None):
    """내 할 일에 붙은 때 {"day": "YYYY-MM-DD", "time": "HH:MM" | None, "phrase": 읽은 말, "rest": 때를 뗀 글} 또는 None (v1.15).
    "3시에 책 반납" → 오늘(지났으면 내일) 15:00, "금요일까지 서류 제출" → 금요일, 시각 없음. 되풀이("매일 8시")는 할 일 때가 아니라 None."""
    try:
        import when
    except Exception:
        return None
    from datetime import datetime, timedelta
    now = now or datetime.now()
    t = " ".join(str(text or "").split())
    if len(t) < 3 or len(t) > 300:
        return None
    t = _num_date(t)
    day0 = now.replace(hour=0, minute=0, second=0, microsecond=0) - timedelta(seconds=1)   # polish5-1210
    best = None
    for m in when._START.finditer(t):
        a = m.start()
        if a and t[a - 1] not in " ,(":
            continue
        if re.search(r"(저번|지난|전)\s*주?\s*$", t[:a]):
            continue      # "저번주 금요일" 은 지난 때 (v1.15.1)
        try:
            s, b = when._scan(t, a)
        except Exception:
            continue
        if s and (s.rep or s.close == "마다"):
            return None      # 되풀이는 내 할 일의 때가 아니라 예약 몫
        if not s or s.close == "부터" or (s.rel and s.soft and not s.day):
            continue
        timed = bool(s.hm or s.part or s.rel)
        ph = t[a:b]   # polish6-1210 날짜·요일만 적은 말에만 '그날 끝나기 전엔 안 지남'. 오늘·내일·다음 주·N일 뒤 같은 상대 말은 지금 기준
        bare_day = bool(re.search(r"\d+\s*일|\d\s?[-./]\s?\d|[월화수목금토일]요일", ph)) and not re.search(r"오늘|금일|내일|낼|모레|글피|어제|뒤|후|이따|주|달|해", ph)
        try:   # polish5-1210: 날짜만 적은 때(12월 10일에·금요일까지)는 그날이 끝나기 전엔 지난 때가 아니다
            got = when._resolve(s, day0 if (bare_day and not timed) else now, lenient=True)
        except Exception:
            got = None
        if not got and when.past_year(s, now):
            return None
        if not got or got["rule"].get("type") != "once":
            continue
        nxt = got["next"]
        if b - a > (best or {}).get("_span", 0):
            rest = re.sub(r"\s+", " ", (t[:a] + " " + t[b:])).strip(" ,·")
            rest = re.sub(r"^(은|는|에는|엔|에)\s+", "", rest)
            best = {"day": nxt.strftime("%Y-%m-%d"), "time": nxt.strftime("%H:%M") if timed else None,
                    "phrase": t[a:b].strip(), "rest": rest, "_span": b - a}
    if best:
        best.pop("_span")
    return best


# ---- 플롭 자체에 대한 의견 가르기. 확실할 때만 True (나머지는 AI 가 다시 가른다)
_FB_HEAD = re.compile(r"^\s*(플롭|plop)?\s*(에\s*대한\s*)?피드백\s*[:：\-]?\s*", re.I)
_FB_SELF = re.compile(r"플롭|plop", re.I)


def is_feedback(text: str) -> bool:
    t = text.strip()
    if _FB_HEAD.match(t) and len(_FB_HEAD.sub("", t, count=1).strip()) >= 2:
        return True
    return bool("피드백" in t and _FB_SELF.search(t) and not _ASKAI.search(t))


def feedback_text(text: str) -> str:
    t = text.strip()
    return (_FB_HEAD.sub("", t, count=1).strip() if _FB_HEAD.match(t) else t) or t


_CT_TAIL = re.compile(r"\s*(을|를|도)?\s+" + _TD + r"\s*(에|에다|에다가|로|으로)?(\s*(좀\s*)?" + _TD_PUT +
                      r"[가-힣]{0,4}(\s*(좀|줘|주세요|줄래|주라|둬|놔|부탁해|부탁|해|해줘|해요|해주세요|요))*)?[\s.!~]*$")
_CT_HEAD = re.compile(r"^\s*(\[\s*" + _TD + r"\s*\]|" + _TD + r"\s*[:：\-]|todo\s*[:：\-])\s*", re.I)


# "독서 모임 일정 넣어 줘" → "독서 모임"
_CT_BOOK = re.compile(r"\s*(일정|캘린더|달력|스케줄)\s*(에다가?|에|을|를|으로|로)?\s*(좀\s*)?(넣어|추가해|등록해|잡아|적어|올려)\s*(줘|주세요|줄래|주라|둬|놔)?[\s.!~]*$")


def clean_title(title: str) -> str:
    """할 일 제목에서 부탁 말("할 일 등록", "할일에 추가해 줘", "할 일:")과 프로젝트 표시를 뗀다 (12-03).
    어디서 온 제목이든(규칙·AI) 내 할 일에 넣기 전에 한 번 거친다. 뗄 것이 없거나 다 떼면 비면 그대로 둔다."""
    s = re.sub(r"\s+", " ", strip_tag(str(title or ""))[0]).strip()
    if not s:
        return str(title or "").strip()
    for _ in range(2):
        a = _CT_BOOK.sub("", _CT_HEAD.sub("", s, count=1)).strip() or s
        m = _CT_TAIL.search(a)
        if m and m.start() > 0:
            b = a[:m.start()].strip(" ,·:：-")
            if len(b) >= 2 and not re.search(r"(에|에서|까지|때|은|는)$", b):
                a = b
        if a == s:
            break
        s = a
    return s.strip(" .!?~:：-") or str(title or "").strip()


def mine_title(text: str) -> str:
    v, x = todo(strip_tag(text)[0])
    s = re.sub(r"\s+", " ", x if v else strip_tag(text)[0]).strip(" .!?~:：-")
    s = re.sub(r"해야\s*(해|함|돼|된다|한다|지|겠어|겠다|하는데)$", "하기", s)
    s = re.sub(r"\s*(잊지\s*말기|잊지\s*말자|잊지\s*마|까먹지\s*말기|까먹지\s*마)$", "", s)
    s = re.sub(r"\s+(있어|있음|있다|있어요|있네)$", "", s)
    tag = strip_tag(text)[1]   # 프로젝트 표시는 뒤에 다시 붙여 store.add_mine 이 "어디서 왔는지"로 옮긴다
    return (clean_title(s) or "할 일")[:60] + (" " + tag if tag else "")


# ---- 찾기 알아듣기 (v1.12): "검색해 줘", "사진 찾아줘", "저번에 만든 거 어디 있어?"
# 무엇을(web 인터넷 · photo Mac 의 사진 · file Mac 의 파일 · plop 플롭이 한 일) 찾는지와 찾을 말을 돌려준다. 찾기가 아니면 None.
_FIND_VERB = re.compile(r"검색|찾아(?!\s*(내|낼|냈))|찾아봐|찾기|알아\s*봐|어디\s*(있|에\s*있|갔|뒀|저장)|보여\s*(줘|주세요|줄래)")
_FIND_WEB = re.compile(r"검색|인터넷|웹|구글|네이버|뉴스|날씨|최신|요즘|사례|가격|후기|리뷰|소식|알아봐")
_FIND_PHOTO = re.compile(r"사진|그림|이미지|스크린\s*샷|캡처|캡쳐|화면\s*찍")
_FIND_FILE = re.compile(r"파일|문서|자료|폴더|안내서|보고서|계획서|설명서|한글|hwp|pdf|엑셀|ppt|키노트|다운로드|받은|효과음|음성|녹음|오디오|소리\s*파일|영상\s*파일|\b(?:mp3|wav|m4a|caf|mp4|mov)\b", re.I)
_FIND_PLOP = re.compile(r"(저번|지난번|아까|예전|전에|어제|그때).{0,12}(시킨|맡긴|부탁한|한\s*거|했던|만든\s*거|기획|결과)|(시킨|맡긴|부탁한)\s*(거|것|일)|결과물?\s*어디")
_FIND_NOT = re.compile(r"로그|서버|확인해서|고쳐|분석해|왜\s*(꺼|멈|죽|안)"
                       r"|https?://|살펴|분석|조사|비교|최적화|개선|적용|반영|만들|위한\s*(자료|것|거)|관련(한|된)?\s*(자료|것|거)|참고\s*자료"
                       r"|(줘|주어|해)\s*야(지|\s*(해|돼|된다|한다|함|하는))?|보여\s*주(게|도록)|(으|하|치|하|되)면\s.{0,60}보여")   # 1.16.9   # v1.15: Mac 안을 살펴보는 일은 인터넷 찾기가 아니다
# 12-03: "~하면 … 보여줘야지"처럼 앞으로 이렇게 하라는 말(바람·규칙)은 지금 찾아 달라는 말이 아니다 (talk 668 이 사진 찾기로 감)
_FIND_BIG = re.compile(r"정리해서|보고서|비교해|자세히|표로|파일로")
_PICTURE = re.compile(
    r".*?\s*(?:사진|이미지|그림|짤)들?[을를도만]?\s*(?:좀\s*)?(?:[1-6한두세네]\s*장\s*)?(?:만\s*)?(?:좀\s*)?"
    r"(?:(?:(?:찾아|검색해)서?\s*)?(?:보여|찾아봐|찾아|검색해?|가져\s*와|가져\s*오|구해(?:\s*와)?|갖다\s*줘)"
    r"\s*(?:봐|줘요?|주세요|줄래요?|주라|달라|라고|달라고|줄\s*수\s*있어)?)?[.!?~ ]*")
_PRIVATE_PICTURE = re.compile(
    r"(?:^|\s)(?:내|제|제가|내가|우리|저희|나|맥|폰|아이폰|최근|어제|오늘|지난주|이번\s*주)(?:\s|에|의|가|서|$)"
    r"|보관함|갤러리|앨범|드라이브|카톡|저장|찍[은었어]|받[은았]|나온\s*사진|스크린\s*샷|캡[처쳐]|첨부"
    r"|학생|학번|학교|우리반|가족|친구|선생님|주소|연락처|전화|비밀|비번|암호|개인|비공개|증명|여권|신분|[0-9]{5}"
    r"|공유|보내|편집|올려|그리고|말고|직접|그려|보여\s*준|아까\s*본|결과|작업|이전|화면|보관|기록|내\s*사진"
    r"|우리|엄마|아빠|동생|아들|딸|얼굴|학년|[0-9]반|어제|메일|카메라|로컬|방금|내가|내꺼|내\s*폰|내\s*맥"
    r"|(?:^|\s)(?:이|저|방금|지난|그때|전에|핸드폰|휴대폰|컴퓨터|Mac)(?:\s|에|의|$)", re.I)


def picture_subject(subject):
    """공개 사진을 찾을 때 검색어는 짧은 대상명만 허용한다."""
    return (bool(re.fullmatch(r"[\w][\w ·'-]{0,59}", subject))
            and not (_PRIVATE_PICTURE.search(subject) or _FIND_FILE.search(subject)
                     or _FIND_NOT.search(subject) or _FIND_PLOP.search(subject)))


_REPLY_END = re.compile(r"(검색|찾아|알아|보여|들려|알려|조사|확인|비교|요약|번역|설명|추천|계산|골라|써|적어|지어)\s*(해|봐)?\s*(봐|줘요?|봐줘요?|주세요|줄래요?|주라|봐요)?[\s.!?~]*$")


def by_reply(text):
    """답 하나로 다 되는 부탁인가: 맨 끝에 한 말이 찾기·보기·글쓰기다("전부 사진 보여줘", "사과 문자 써 줘"). 만들고 고치는 일은 아니다."""
    return bool(_REPLY_END.search(strip_tag(text)[0].strip()))


def just_talk(text):
    """인사와 짧은 대꾸, 물음표로 끝난 말: 맡길 일이 들었을 리 없다."""
    t = strip_tag(text)[0].strip()
    return len(t) < 4 or bool(_CHAT.match(t)) or social_request(t) or t.endswith(("?", "？"))


_FIND_STOP = re.compile(r"(좀|한번|빨리|다시)?\s*(검색|찾아봐|찾아|알아봐|보여)\s*(해|해서)?\s*(줘|주세요|줄래|줄\s*수\s*있어|봐)?[\s.!?~요]*$|어디\s*(있|에\s*있|갔|뒀|저장)\S*[\s.!?~]*$")


def find(text: str):
    """찾아 달라는 말이면 {"where", "q", "vague", "deep"}, 아니면 None.
    where: web | photo | file | plop. q: 찾을 말(동사를 뗀 것). vague: 무엇인지 말이 없음("사진 찾아줘").
    deep: 찾은 것을 길게 정리해 달라는 말이 함께 있음(일로 넘길 것)."""
    t = re.sub(r"\s+", " ", text).strip()
    local_photo = bool(len(t) <= 160 and _PRIVATE_PICTURE.search(t) and _PICTURE.fullmatch(t)
                       and not re.search(r"인터넷|웹에서|구글|네이버", t))
    if (len(t) > 200 or not (_FIND_VERB.search(t) or local_photo) or _FIND_NOT.search(t)
            or re.search(r"(?:검색|찾기).*(?:되도록|기능.{0,15}(?:추가|수정)|하게\s*해\s*줘)", t)):
        return None
    if _FIND_PLOP.search(t):
        where = "plop"
    elif local_photo or (_FIND_PHOTO.search(t) and not re.search(r"검색|인터넷|웹|구글|네이버", t)):
        where = "photo"
    elif _FIND_FILE.search(t) and not re.search(r"검색|인터넷|웹|구글|네이버", t):
        where = "file"
    elif _FIND_WEB.search(t):
        where = "web"
    elif re.search(r"어디\s*(있|에\s*있|갔|뒀|저장)", t):
        where = "file"
    else:
        where = "web"
    q = _FIND_STOP.sub("", t).strip(" .!?~")
    q = re.sub(r"(을|를|은|는|이|가|도|좀)$", "", q).strip()
    bare = re.sub(r"(사진|그림|이미지|스크린\s*샷|캡처|캡쳐|파일|문서|자료|효과음|음성|녹음|오디오|내|그|저|이)", "", q).strip()
    return {"where": where, "q": q, "vague": where in ("photo", "file") and len(bare) < 2, "deep": bool(_FIND_BIG.search(t))}


# ---- 가벼운 부탁 (v1.12): 금방 끝나서 일 목록에 올리지 않고 대화로 바로 답할 것. 확실할 때만 True.
_QUICK_DO = re.compile(r"켜|꺼|끄|종료|닫아|열어|실행|재시작|멈춰|세어|몇\s*개|용량|상태|버전|확인|옮겨|이름\s*바꿔|복사|압축|풀어|읽어|알려|보여|틀어|재생")
_QUICK_NO = re.compile(r"만들|작성|써\s*(줘|주)|쓰기|기획|설계|구축|구현|개발|분석|정리해서|보고서|디자인|시안|고쳐|수정|번역|요약|조사|비교|자동화|설치|보내|올려|업로드|배포|push|"
                       r"지워|삭제|비워|예약|매일|매주|마다|나눠서|논의|검토|전부|모든\s*(파일|폴더)|"
                       r"아까|말고|대신에|앞에\s*(시킨|맡긴|한)|기능|넣어|그리고|출력", re.I)   # 앞 일을 바꾸는 말은 나누는 AI 가 앞 일과 이어 보게 (plopfix-139)


def quick(text: str) -> bool:
    t = text.strip()
    if len(t) > 70 or "\n" in t or kind(t) != "task":
        return False
    return bool(_QUICK_DO.search(t)) and not _QUICK_NO.search(t) and find(t) is None
