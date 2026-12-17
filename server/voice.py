"""plop 이 사람에게 보이는 글의 목소리를 한곳에서 맞춘다 (voice-1203, 사용자 "해요체로 통일").

- brand(s)  : 앱 이름은 'plop'. 한글로 쓴 '플롭'·'플랍'은 plop 으로 바꾸고, 뒤에 붙은 조사는 띄어 쓴다('plop 을' - Mac 에서 처럼
              이 앱의 라틴 글자 뒤 조사 관례). 파일 이름('플롭-12-후.png')·경로·주소·`코드` 안과 일 표시 꼬리표([플롭 피드백])는 그대로 둔다.
              「제목」과 '이름'처럼 따옴표 안도 그대로 둔다: 일 제목·프로젝트 이름은 사용자 말이고, 서버가 그 글자로 일을 찾는다.
              '허브'는 바꾸지 않는다: '홈 허브'(Apple 홈)처럼 다른 뜻으로 대화에 나온다.
- tidy(s)   : 사람에게 쓸모없는 오류 이름 '(KeyError)'를 떼고, 한글 낱말 뒤에 띄어 쓴 조사('맥 앱 에')를 붙인다.
- polite(s) : 문장 끝의 반말·합니다체·'~했다'·'~함'을 해요체로 바꾼다. 틀릴 일이 거의 없는 흔한 꼴만 고르고, 애매하면 그대로 둔다.
- say(s)    : 셋을 차례로. store 의 대화(hub 쪽)·알림·일 기록·확인 카드·끝낸 일 요약이 이것을 거친다. 사용자 말은 건드리지 않는다.
- short(s,n): 목록 한 줄에 넣을 제목을 낱말 경계에서 자르고 '…'을 붙인다.

설정 data/config.json 의 voice: {"off": true} 면 아무것도 바꾸지 않는다. {"polite": false} 면 말끝만 그대로 둔다.
표준 라이브러리만 쓴다. 어떤 글이 와도 예외를 내지 않는다(실패하면 받은 글 그대로).
"""
import re

try:
    import config as _config
except Exception:   # 시험·다른 자리에서 혼자 불러도 돈다
    _config = None


def _conf():
    try:
        v = (_config.get() or {}).get("voice") if _config else None
        return v if isinstance(v, dict) else {}
    except Exception:
        return {}


# ------------------------------------------------------------------ 지키는 조각 (바꾸지 않는 곳)
_FENCE = re.compile(r"```.*?(?:```|$)", re.S)
_KEEP = re.compile(r"「[^」\n]*」|'[^'\n]{1,40}'|`[^`\n]*`|\(프로젝트:\s*[^)\n]{1,40}\)|https?://\S+|\[플롭 [^\]\n]{1,8}\]|(?:~|\.{0,2})?/[^\s'\"()]+|\S*플롭[-_.]\S*")


def _protected(s, fn):
    """지킬 조각은 자리표로 빼 두고 나머지에만 fn 을 건 뒤 되돌린다."""
    keep = []

    def hold(m):
        keep.append(m.group(0))
        return "\x00%d\x00" % (len(keep) - 1)

    t = _FENCE.sub(hold, s)
    t = _KEEP.sub(hold, t)
    t = fn(t)
    return re.sub(r"\x00(\d+)\x00", lambda m: keep[int(m.group(1))], t)


# ------------------------------------------------------------------ 이름
_PARTICLE = r"(?:에서는|에서도|에서|에게|에는|에도|에|으로는|으로|로는|로|이라는|이라고|이라|이에요|이야|이고|이나|이랑|이|은|는|을|를|과|와|가|도|만|의|처럼|보다|부터|까지|한테|께)"
_BRAND_RX = re.compile(r"(?:플롭|플랍)(?:\s*\((?:plop|Plop|PLOP)\))?(" + _PARTICLE + r"(?![가-힣])|(?=[가-힣]))?")


def _brand_core(t):
    def rep(m):
        tail = m.group(1)
        if tail is None:
            return "plop"
        if tail == "":            # 바로 뒤에 다른 한글 낱말이 붙음('플롭화면') → 띄움
            return "plop "
        return "plop " + tail
    t = _BRAND_RX.sub(rep, t)
    t = re.sub(r"plop\s*\(\s*plop\s*\)", "plop", t)
    return t


def brand(s):
    if not s or ("플롭" not in s and "플랍" not in s):
        return s
    try:
        return _protected(s, _brand_core)
    except Exception:
        return s


# ------------------------------------------------------------------ 자잘한 정리
_ERRNAME = re.compile(r"\s*\((?:[A-Z][A-Za-z]*(?:Error|Exception|Timeout|Exit|Interrupt|Warning)|timeout|timed out)\)")
_JOIN = re.compile(r"([가-힣]) (에서는|에서도|에서|에는|에도|에게|에|은|는|을|를|으로는|으로)(?=[\s.,·!?)]|$)")


def _tidy_core(t):
    t = _ERRNAME.sub("", t)
    t = _JOIN.sub(r"\1\2", t)
    return t


def tidy(s):
    if not s:
        return s
    try:
        return _protected(s, _tidy_core)
    except Exception:
        return s


# ------------------------------------------------------------------ 말끝 (해요체)
_BASE, _JUNG, _JONG = 0xAC00, 28, 21 * 28
_J_NONE, _J_SS = 0, 20
# 받침마다: 이 받침으로 끝나는 줄기에 '-어요/-아요'를 붙여도 불규칙이 없는가 (ㄷ·ㅂ·ㅅ·ㄹ·ㅎ 일부는 불규칙이라 뺀다)
_SAFE = {1, 2, 5, 6, 9, 10, 11, 13, 15, 16, 18, 22, 23, 24, 25, 26}   # ㄱㄲ ㄵㄶ ㄺㄻ ㄼ ㄾ ㅀ ㅁ ㅄ ㅈ ㅊ ㅋ ㅌ ㅍ
_SAFE_A = _SAFE - {1, 2, 5}    # '-아/-어'만 붙는 반말 끝(국어·단어 같은 낱말과 헷갈리지 않게 ㄱ·ㄴ 계열은 뺀다)
_H_OK = set("좋놓넣낳쌓닿찧")   # ㅎ 받침은 그렇다·빨갛다처럼 불규칙이 많아 규칙인 줄기만


def _split(ch):
    o = ord(ch) - _BASE
    if not (0 <= o < 11172):
        return None
    return o // _JONG, (o % _JONG) // _JUNG, o % _JUNG


def _jong(ch):
    p = _split(ch)
    return None if p is None else p[2]


def _bright(ch):
    """ㅏ·ㅗ 계열이면 '-아요', 아니면 '-어요'."""
    p = _split(ch)
    return bool(p) and p[1] in (0, 2, 8, 12)   # ㅏ ㅑ ㅗ ㅛ


def _eo(ch):
    return "아요" if _bright(ch) else "어요"


def _safe(ch, pool=None):
    j = _jong(ch)
    return j in (pool or _SAFE) or (j == 27 and ch in _H_OK)


_IBNIDA = {"합니다": "해요", "됩니다": "돼요", "드립니다": "드려요", "갑니다": "가요", "봅니다": "봐요", "줍니다": "줘요",
           "옵니다": "와요", "냅니다": "내요", "납니다": "나요", "씁니다": "써요", "둡니다": "둬요", "바랍니다": "바라요"}
_NOUN_M = {"함": "했어요", "됨": "됐어요", "고침": "고쳤어요", "바꿈": "바꿨어요", "넣음": "넣었어요", "뺌": "뺐어요", "옮김": "옮겼어요",
           "맞춤": "맞췄어요", "남김": "남겼어요", "만듦": "만들었어요", "줄임": "줄였어요", "늘림": "늘렸어요", "없앰": "없앴어요",
           "붙임": "붙였어요", "찾음": "찾았어요", "막음": "막았어요", "나눔": "나눴어요", "지움": "지웠어요",
           "끔": "껐어요", "켬": "켰어요", "씀": "썼어요", "둠": "뒀어요", "올림": "올렸어요", "보냄": "보냈어요",
           "살림": "살렸어요", "펼침": "펼쳤어요", "숨김": "숨겼어요", "합침": "합쳤어요", "다듬음": "다듬었어요", "되돌림": "되돌렸어요", "비움": "비웠어요"}
_STATE_HA = ("필요", "가능", "충분", "부족", "비슷", "안전", "확실", "중요", "간단", "편리", "불편", "깔끔", "분명", "유효",
             "적절", "동일", "정확", "원활", "양호", "무관", "정상", "충실", "명확", "곤란")
_I_VERB = ("보이다", "줄이다", "붙이다", "높이다", "먹이다", "속이다", "죽이다", "녹이다", "끓이다", "기울이다", "숙이다", "쌓이다",
           "섞이다", "놓이다", "덮이다", "늘이다", "옮이다", "졸이다", "절이다")
_YA_NOT = ("분야", "해야", "봐야", "돼야", "아야", "어야", "여야", "와야", "줘야", "써야", "둬야", "가야", "와야", "내야", "해서야")
_NOT_VERB = ("포함", "보관함", "우편함", "사물함", "편지함", "메일함", "휴지함", "수납함", "상자함", "투표함", "서랍함")
_GE = re.compile(r"[가-힣]게$")

# 문장 끝: 마침표·물음표·느낌표, 줄 끝, ' · ', 닫는 괄호 앞
_END = re.compile(r"([가-힣]+)(?=[*_]*(?:[.!?]+[*_]*(?:\s|$)|\s*$|\s+·\s|\s*\)))", re.M)
_LABEL_TITLE = re.compile(r"^(\s*[^·\n]{1,14}요)(\s+·\s.*)$")   # '끝났어요 · 제목' - 뒤의 제목(사용자 말일 수 있음)은 두고 앞만


def _polite_word(w):
    n = len(w)
    if n < 2 and w not in _NOUN_M:
        return w
    # 합니다체
    if w.endswith("습니다") and n >= 4:
        c = w[-4]
        j = _jong(c)
        if j == _J_SS:
            return w[:-3] + "어요"
        if _safe(c):
            return w[:-3] + _eo(c)
        return w
    if w.endswith("입니다"):
        stem = w[:-3]
        if not stem:
            return w
        j = _jong(stem[-1])
        return stem + ("이에요" if j not in (None, _J_NONE) else "예요")
    for k, v in _IBNIDA.items():
        if w.endswith(k):
            return w[:-len(k)] + v
    if w.endswith("니다"):       # 그 밖의 '-ㅂ니다'는 애매해서 그대로
        return w
    # 이름 + '-이다'
    if w.endswith("이다") and n >= 3 and not w.endswith(_I_VERB):
        stem = w[:-2]
        return stem + ("이에요" if _jong(stem[-1]) not in (None, _J_NONE) else "예요")
    # 쓴 말 '-다'
    if w.endswith("다") and n >= 2:
        c = w[-2]
        j = _jong(c)
        if j == _J_SS:
            return w[:-1] + "어요"
        if w.endswith(("한다", "된다")):
            return w[:-2] + ("해요" if w.endswith("한다") else "돼요")
        if _safe(c):
            return w[:-1] + _eo(c)
        return w
    # 이름꼴 '-함·-음'
    if w.endswith(_NOT_VERB):
        return w
    for k in _STATE_HA:
        if w.endswith(k + "함"):
            return w[:-1] + "해요"
    for k, v in sorted(_NOUN_M.items(), key=lambda kv: -len(kv[0])):
        if w.endswith(k):
            return w[:-len(k)] + v
    if w.endswith("음") and n >= 2:
        c = w[-2]
        j = _jong(c)
        if j == _J_SS:
            return w[:-1] + "어요"
        if j == 18:                 # 없음
            return w[:-1] + "어요"
        if j == 6:                  # 않음: 끝낸 일 요약에서는 '하지 않았다'는 뜻
            return w[:-1] + "았어요"
        return w
    # 반말
    if w.endswith(("어", "아")) and n >= 2:
        c = w[-2]
        j = _jong(c)
        if j == _J_SS or _safe(c, _SAFE_A):
            return w + "요"
        return w
    if w.endswith("거야"):
        return w[:-2] + "거예요"
    if w.endswith("아니야"):
        return w[:-3] + "아니에요"
    if w.endswith("이야") and n >= 3 and _jong(w[-3]) not in (None, _J_NONE):
        return w[:-2] + "이에요"
    if w == "이야":
        return "이에요"
    if w.endswith("야") and n >= 2 and _jong(w[-2]) == _J_NONE and not w.endswith(_YA_NOT):
        return w[:-1] + "예요"
    if _GE.search(w) and n >= 2 and _jong(w[-2]) == 8:    # 할게·줄게·볼게 (ㄹ받침 + 게)
        return w + "요"
    if w.endswith("까") and n >= 2 and _jong(w[-2]) == 8:  # 할까
        return w + "요"
    return w


def _polite_core(t):
    t = re.sub(r"야 (함|됨|해|돼)(?=[*_]*[.!?)]|[*_]*\s*$)", lambda m: "야 " + ("해요" if m.group(1) in ("함", "해") else "돼요"), t, flags=re.M)
    out = []
    for line in t.split("\n"):
        m = _LABEL_TITLE.match(line)
        if m:
            out.append(_END.sub(lambda x: _polite_word(x.group(1)), m.group(1)) + m.group(2))
            continue
        out.append(_END.sub(lambda x: _polite_word(x.group(1)), line))
    return "\n".join(out)


_QUOTED = re.compile(r"「[^」]{0,3000}」|『[^』]{0,3000}』|“[^”]{1,3000}”|'[^'\n]{1,80}'|\"[^\"\n]{1,80}\"|‘[^’\n]{1,80}’"
                     # 인용 줄(> …)과 '초안' 제목 아래 덩이는 사람이 쓸 글이라 말투를 바꾸지 않는다(12-17 점검 높음 18)
                     r"|^>.*$"
                     r"|^(?:#{1,6} [^\n]{0,40}초안[^\n]{0,40}|\*\*[^\n*]{0,40}초안[^\n*]{0,40}\*\*|[^\n]{0,30}초안[^\n]{0,10}[:：])[ \t]*\n(?:(?!#{1,6} )[^\n]*\n?)+", re.M)


def polite(s):
    if not s or not re.search(r"[가-힣]", s):
        return s
    try:
        return _protected(s, lambda t: _protect_quotes(t, _polite_core))
    except Exception:
        return s


def _protect_quotes(t, fn):
    keep = []

    def hold(m):
        keep.append(m.group(0))
        return "\x01%d\x01" % (len(keep) - 1)
    t = _QUOTED.sub(hold, t)
    t = fn(t)
    return re.sub(r"\x01(\d+)\x01", lambda m: keep[int(m.group(1))], t)


# ------------------------------------------------------------------ 한데 묶기
def say(s, polite_on=True):
    if not isinstance(s, str) or not s:
        return s
    c = _conf()
    if c.get("off"):
        return s
    t = tidy(brand(s))
    if polite_on and c.get("polite", True):
        t = polite(t)
    return t


def short(s, n=30):
    """목록 한 줄용 제목: n 자 안이면 그대로, 넘으면 낱말 경계에서 자르고 '…'."""
    s = " ".join(str(s or "").split())
    if len(s) <= n:
        return s
    cut = s[:n]
    sp = cut.rfind(" ")
    if sp >= n * 0.6:
        cut = cut[:sp]
    return cut.rstrip(" ,·:;-") + "…"
