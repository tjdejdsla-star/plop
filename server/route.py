# -*- coding: utf-8 -*-
"""부탁마다 가장 잘할 AI 고르기 (v1.10).

어떤 AI 를 붙였든 같은 방식으로 돈다. AI 이름으로 정해 둔 표가 아니라, 세 가지를 맞춰 본다.

  1. AI 마다의 능력 카드 (card): 인터넷을 볼 수 있는가, 파일을 다루는가, 그림·음성을 다루는가,
     한 번에 얼마나 읽는가, 어려운 일을 어디까지 해내는가(1~5), 비용이 어떤 종류인가, 내 컴퓨터 안에서 도는가.
     알 수 있는 것은 스스로 채우고(엔진 프로그램의 사실, 모델 서버에 물어본 것), 설정의 card 로 고친다.
  2. 부탁에 필요한 것 (request): 인터넷이 필요한가, 그림을 봐야 하는가, 긴 자료인가, 얼마나 어려운가.
     낱말 규칙으로 바로 가르고(0초), 어차피 한 번 도는 나누기(plan)가 적어 주면 그것을 따른다. AI 를 따로 부르지 않는다.
  3. 그동안의 결과 (learned): 이 사람의 플롭에서 그 AI 가 그런 일을 해낸 기록(실패, 좋아요·별로)으로 점수를 고친다.

필요한 것을 못 하는 AI 는 뒤로 빼고, 남은 것 가운데 난이도에 맞는 AI 를 고른다.
설정에 적힌 순서(roles)는 "누가 맡을 수 있는가", "그 일을 똑같이 잘할 때 누구 먼저", "안 될 때 넘길 차례"로만 쓴다.
알려진 AI 의 특기(PRIOR)는 처음 시작값일 뿐이고, 설정의 good 과 그동안의 결과가 그 위에 얹힌다.
고른 까닭은 한 줄(pick.why)로 남겨 화면에 보인다.
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import json, os, re
from functools import lru_cache

import config
import alloc
import model_harness

HERE = os.path.dirname(os.path.abspath(__file__))
CARDS = os.environ.get("PLOP_CARDS") or os.path.join(HERE, "cards.json")

# 일의 종류. 나누는 AI 는 이 가운데 "big" 을 뺀 하나를 need 로 적는다. (기록을 모으고 까닭을 말할 때 쓴다)
TRAITS = ("research", "longread", "media", "code", "write", "files", "think", "simple", "big")
NEEDS = TRAITS[:-1]
NAMES = {
    "research": "찾아보고 조사하기", "longread": "긴 자료 읽기", "media": "그림·영상·음성", "code": "코드",
    "write": "글쓰기", "files": "Mac 파일·도구 다루기", "think": "깊이 따지기", "simple": "가벼운 일", "big": "오래 걸리는 큰 일",
}
WHY = {  # "…(이)라 OO 에게 맡겼어요" 의 앞부분
    "research": "찾아보고 조사하는 일이라", "longread": "긴 자료를 읽고 정리하는 일이라", "media": "그림·영상·음성을 다루는 일이라",
    "code": "코드를 만들고 고치는 일이라", "write": "글을 공들여 쓰는 일이라", "files": "Mac 의 파일과 연결된 도구를 다루는 일이라",
    "think": "깊이 따져 봐야 하는 일이라", "simple": "가볍게 끝나는 일이라", "big": "여러 단계로 오래 걸리는 일이라",
}
USES = ("web", "see", "hear", "long", "hands")   # 부탁이 꼭 필요로 할 수 있는 것
MUST = ("web", "see", "hear", "hands")            # 못 하는 AI 를 뒤로 물리는 것
LEVELS = {"easy": 2, "normal": 3, "hard": 4}   # 난이도 → 필요한 등급

# ---- 능력 카드의 처음 값
# 값은 cards.json 에 근거와 함께 적어 두고(그 파일만 바꾸면 기준이 바뀐다), 아래는 그 파일이 없을 때만 쓰는 최소한의 값이다.
# None 은 "모름".
BASE = {
    "claude_code":  {"web": True, "tools": True, "see": True, "hear": False, "hands": True, "context": 200, "level": 4},
    "agy":          {"web": True, "tools": True, "see": True, "hear": True, "hands": False, "context": 1000, "level": 4},
    "codex":        {"web": True, "tools": True, "see": True, "hear": False, "context": 400, "level": 4},
    "acp":          {"web": None, "tools": True, "see": None, "hear": False, "context": None, "level": 3},
    # 플롭 내장 도구로 일하는 모델(로컬, 열쇠로 쓰는 API): 파일 읽기·쓰기·명령은 되고, 인터넷 찾기와 그림 건네기는 아직 없다
    "openai:local": {"web": False, "tools": True, "see": False, "hear": False, "context": None, "level": 2},
    "openai:key":   {"web": False, "tools": True, "see": False, "hear": False, "context": None, "level": 3},
}
_SIZE = re.compile(r"(?<![\w.])(\d+(?:\.\d+)?)\s*b\b", re.I)   # "26b", "7B", "3.8b" 처럼 적힌 모델 크기
_data_cache = {"at": None, "v": None}


@model_harness.once
def data():
    """cards.json 을 읽는다(바뀌면 다시 읽는다). → {"engines": {종류: {"card", "good", "evidence"}}, "models": [{"match", "engine"?, "card", "good"?, "evidence"?}],
    "talk": {갈래: [AI 종류]}, "help": {"more"|"some": {모델 이름에 든 낱말}}}"""
    try:
        at = os.path.getmtime(CARDS)
    except OSError:
        at = 0
    if _data_cache["v"] is None or _data_cache["at"] != at:
        v = {"engines": {}, "models": [], "talk": {}}
        with suppress(OSError, ValueError):
            with open(CARDS, encoding="utf-8") as f:
                raw = json.load(f)
            if isinstance(raw.get("engines"), dict):
                v["engines"] = {k: e for k, e in raw["engines"].items() if isinstance(e, dict)}
            for m in raw.get("models") or []:
                if isinstance(m, dict) and isinstance(m.get("match"), str):
                    with suppress(re.error):
                        v["models"].append(dict(m, rx=re.compile(m["match"], re.I)))
            v["talk"] = {k: line for k, line in ((raw.get("talk") or {}).get("order") or {}).items() if isinstance(line, list)}
            v["help"] = {k: {str(w).lower() for w in ws} for k, ws in (raw.get("help") or {}).items() if isinstance(ws, list)}
            v["finish"] = [str(m).lower() for m in raw.get("finish") or []]
            for k in ("updated", "status"):
                if raw.get(k):
                    v[k] = str(raw[k])
        _data_cache["at"], _data_cache["v"] = at, v
    return _data_cache["v"]


def _model_matcher(rows):
    """능력표 한 판에만 속하는 색인. 같은 종류의 여러 계정이 식별 규칙을 공유한다."""
    @lru_cache(maxsize=512)
    def find(kind, engine_type, name):
        for row in rows:
            if row.get("engine") in (None, "", "*", kind, engine_type) and row["rx"].search(name):
                return row
        return {}
    return find


def _known(eng, model):
    """표를 다시 읽으면 지난 판에서 찾은 모델 정보도 함께 버린다."""
    d = data()
    kind = _kind(eng)
    e = d["engines"].get(kind) or {}
    if not model or eng.auth == "local":
        return e, {}
    source, find = _data_cache.get("matcher", (None, None))
    if source is not d:
        find = _model_matcher(d["models"])
        _data_cache["matcher"] = (d, find)
    return e, find(kind, getattr(eng, "type", kind), str(model))


PRIOR = {"claude_code": ("code", "write", "files", "think"), "agy": ("research", "longread", "media"), "codex": ("code",)}   # cards.json 이 없을 때만
P_GOOD = 0.5      # 특기 한 가지에 주는 덤
P_MISS = 5.0      # 꼭 필요한 것을 못 하면 깎는 점수 (사실상 맨 뒤로)
P_UNKNOWN = 0.3   # 할 수 있는지 모르면
P_SHORT = 1.2     # 등급이 한 단계 모자랄 때마다
P_EXTRA = 0.25    # 등급이 남을 때 (쉬운 일은 가벼운 AI 쪽으로, 어려운 일은 센 AI 쪽으로)
TIE = 0.2         # 점수 차이가 이보다 작으면 비슷한 것으로 보고, 그 일을 더 잘하는 쪽, 그것도 같으면 적힌 순서
SPREAD_GAP = 0.15 # (12-03) 비슷할 때 맡은 몫이 이만큼 덜한 구독 AI 가 있으면 그쪽으로 (어려운 일은 그대로 적힌 순서)

# ---- 낱말 규칙: 글에서 일의 종류를 가른다
# 낱말 사이는 \s+ 로 꼭 띄어 쓴다. (\S+\s*){n} 처럼 빈칸을 비워 둘 수 있게 쓰면 빈칸 없는 긴 덩어리(주소·코드)에서
# 되돌아가기가 폭발해 서버 전체가 멈춘다(12-17 점검 치명 2, 400자에 22초).
_P = {
    "research": r"인터넷|웹에서|구글|검색|조사|알아\s*봐|알아\s*보|최신|요즘|뉴스|동향|트렌드|가격|최저가|후기|리뷰|시세|날씨|환율|출처|사례|통계|자료\s*(를|좀)?\s*찾|찾아\s*봐|비교해",
    "longread": r"(pdf|논문|보고서|영상|유튜브|youtube|강의|회의록|녹취|전문|기본서|교재|책|문서|자료|파일들)\S*?(?:\s+\S+?){0,3}\s*(읽|요약|훑|분석|정리)|요약해|긴\s*글|통째로|전부\s*읽|다\s*읽|youtu\.?be|유튜브",
    "media": r"(그림|이미지|일러스트|삽화|포스터|썸네일|아이콘|로고|사진|영상|동영상|배경화면)\S*?(?:\s+(?:을|를|도|좀))?(?:\s+\S+?){0,2}\s*(그려|만들|생성|뽑아|편집|합성)|그려\s*(줘|주|봐)|(영상|동영상|유튜브|음성|녹음)\S*?(?:\s+\S+?){0,2}\s*(보고|듣고|받아\s*써|자막)",
    "code": r"코드|코딩|버그|에러|오류\s*(를|좀)?\s*고|스크립트|프로그램\s*(을|를)?\s*(만들|짜|고쳐)|함수|배포|빌드|\bgit\b|깃허브|github|html|css|파이썬|python|swift|자바스크립트|javascript|\bapi\b|웹사이트|사이트\s*(를|을)?\s*(만들|고쳐)|개발|디버그|리팩터|앱\s*(을|를)?\s*(만들|고쳐)|서버",
    "write": r"(글|문장|초안|원고|공문|메일|편지|해설|안내문|소개글|기획안|계획서|대본|발표문|자소서|에세이|보고서|문구|카피)\S*?(?:\s+\S+?){0,3}\s*(써|작성|다듬|첨삭|윤문|고쳐|만들)|다듬어|첨삭|윤문",
    "files": r"(파일|폴더|바탕화면|다운로드|디렉터리)\S*?(?:\s+\S+?){0,3}\s*(정리|옮겨|이름|찾아|모아|백업|복사|압축|바꿔)|용량|백업해|세션\s*(을|를)?\s*닫|프로그램\s*(을|를)?\s*(꺼|켜|종료)|캘린더|일정\s*(을|를)?\s*(넣|등록|잡)|메일\s*(을|를)?\s*보내|드라이브|단축어",
    "think": r"추천|아이디어|의견|어떻게\s*생각|어떨까|브레인스토밍|더\s*나은\s*방법|설계|기획|전략|구조\s*(를|을)?\s*잡|아키텍처|방향\s*(을|를)?\s*(잡|정)|장단점|따져|계획\s*(을|를)?\s*세|로드맵|어떻게\s*하면\s*좋",
    "simple": r"번역|맞춤법|한\s*줄로|간단히|짧게|제목\s*(을|를)?\s*지어|이름\s*(을|를)?\s*지어|계산해|몇\s*(개|명|일|시간)",
}
_RX = {k: re.compile(v, re.I) for k, v in _P.items()}
_AUDIO = re.compile(r"^- 음성: .*\n\s*받아쓴 글: 없음|^  \(영상 파일인데", re.M)   # 둘째는 anyfile.settle 이 적는 말
_PHOTO = re.compile(r"^- 사진: ", re.M)
_URL = re.compile(r"https?://", re.I)
_ATT = "\n\n[첨부]\n"
# 나누는 AI 가 적어 주지 못했을 때만 쓰는 짐작 (12-03 분배표)
_FEEL = re.compile(r"디자인|시안|모션|애니메이션|느낌|분위기|세련|예쁘|아름답|매끄럽|자연스럽|손맛|감성|로고|포스터|색감|글꼴|레이아웃|문구|카피|이름\s*(을|를)?\s*지", re.I)
_RISK = re.compile(r"운영\s*(서버|에|중)|실서버|프로덕션|production|배포|삭제|지워|결제|송금|발송|제출|게시|마이그레이션|덮어\s*써|초기화|되돌릴\s*수\s*없", re.I)


def rule_kinds(text):
    """글에서 걸리는 일의 종류들 (NEEDS 순서대로)."""
    body = str(text or "").partition(_ATT)[0]
    return [k for k in NEEDS if _RX[k].search(body)]


def request(text, role="work", need=None, size=None, level=None, uses=None):
    """부탁 하나에 필요한 것.

    need, size, level, uses 는 나누는 AI 가 적어 준 것(없으면 낱말 규칙으로 짐작한다).
    → {"kind": 일의 종류|None, "by": "ai"|"rule"|None, "level": 필요한 등급(2~5), "web", "see", "hear", "long", "hands": 꼭 필요한가, "heavy", "role"}
    """
    body, _, att = str(text or "").partition(_ATT)
    kinds = rule_kinds(body)
    ai = need in NEEDS
    kind = need if ai else (kinds[0] if kinds else None)
    flags = [u for u in (uses or []) if u in alloc.FLAGS]   # 12-03 분배표: 손맛(feel)·위험(risk). 나누는 AI 가 적고, 없을 때만 낱말로 짐작
    uses = [u for u in (uses or []) if u in USES]
    r = {"kind": kind, "by": "ai" if ai else ("rule" if kind else None), "role": role, "heavy": size == "heavy", "light": size == "light"}
    r["feel"] = "feel" in flags or (not ai and bool(_FEEL.search(body)))
    r["risk"] = "risk" in flags or (not ai and bool(_RISK.search(body)))
    if ai:   # AI 가 본 것이 있으면 낱말에 걸린 것으로 조건을 더하지 않는다 ("설문 조사 정리"를 인터넷 조사로 잘못 보지 않게)
        r["web"], r["long"] = need == "research", need == "longread"
    else:
        r["web"], r["long"] = "research" in kinds or bool(_URL.search(body)), "longread" in kinds
    r["web"], r["long"] = r["web"] or "web" in uses, r["long"] or "long" in uses
    r["see"] = "see" in uses or bool(att and _PHOTO.search(att))
    r["hands"] = "hands" in uses
    r["hear"] = "hear" in uses or bool(att and _AUDIO.search(att))   # 받아쓰지 못한 음성은 직접 들어야 한다
    lv = LEVELS.get(level) or (LEVELS["easy"] if kind == "simple" else LEVELS["normal"])
    r["lv"] = lv   # 크기를 더하기 전의 난이도 (분배표가 난이도와 크기를 따로 본다)
    r["level"] = min(5, lv + (1 if size == "heavy" else 0))
    return r


# ---- "제미나이로 해 줘"처럼 사람이 AI 를 짚어 말한 것. 부르는 말 → 모델(그 AI 면 아무 모델이나 좋으면 "")
_ALIAS = {"claude_code": {"클로드": "", "claude": "", "오푸스": "opus", "opus": "opus", "소네트": "sonnet", "소넷": "sonnet", "sonnet": "sonnet",
                          "페이블": "fable", "fable": "fable", "하이쿠": "haiku", "haiku": "haiku"},
          "agy": {"제미나이": "", "재미나이": "", "gemini": ""}, "codex": {"코덱스": "", "codex": "", "챗지피티": "", "gpt": ""},
          "openai:local": {"로컬": "", "local": "", "내 컴퓨터": "", "젬마": "", "gemma": ""}}
_TO = r"\s*(?:로|으로|한테|에게|보고)\S*?(?:\s+\S+?){0,4}?\s*(?:해|시켜|맡겨|물어|부탁|처리|답|돌려|써|만들|찾|조사|정리)"


def _said(text, engs, tail=""):
    """글에 이름이 나온 AI 들 {"claude", "claude:opus", "gemini"}. tail 은 이름 바로 뒤에 와야 하는 말. 같은 AI 의 계정이 여럿이면 앞의 것 하나로 본다."""
    out, kinds = set(), set()
    text = str(text or "").partition(_ATT)[0]
    for e in engs:
        words = {} if _kind(e) in kinds else dict(_ALIAS.get(_kind(e), {}))
        kinds.add(_kind(e))
        words.update({w: "" for w in (e.name, e.label) if w and w not in ("AI", "로컬 모델")})
        out |= {e.name + (m and ":" + m) for w, m in words.items() if re.search(re.escape(w) + tail, text, re.I)}
    return out


def _one(refs):
    """짚은 것이 AI 하나면 그것(모델까지 하나로 짚었으면 "claude:opus"), 없거나 여럿이면 None."""
    names, models = {x.partition(":")[0] for x in refs}, [x for x in refs if ":" in x]
    return None if len(names) != 1 else (models[0] if len(models) == 1 else names.pop())


def named(text, engs):
    """글에서 사람이 AI 하나를 짚어 시켰으면 그 AI. 둘 넘게 짚었으면 어느 걸음이 누구 몫인지 낱말로는 알 수 없어 None (나누는 AI 가 읽고 적는다: who)."""
    return _one(_said(text, engs, _TO))


def who(name, text, engs):
    """나누는 AI 가 "사람이 이 일을 맡으라고 정한 AI"로 적은 이름 → 맡길 AI. 받은 글에 그 이름이 정말 나올 때만 믿는다(나누는 AI 가 스스로 고른 것이 아니게)."""
    ref, there = _one(_said(name, engs)), _said(text, engs)
    if not ref or ref in there:
        return ref
    return next((x.partition(":")[0] for x in there if x.partition(":")[0] == ref.partition(":")[0]), None)


# ---- 한국어 조사
_batchim = alloc.batchim


def _eul(label):
    return "%s에게" % label


def _ga(label):
    return label + ("이" if _batchim(label) else "가")


def _ro(label):
    return label + ("으로" if _batchim(label) == 1 else "로")


# ---- 능력 카드
def _kind(eng):
    kind = getattr(eng, "type", "acp")
    return ("openai:" + ("local" if eng.auth == "local" else "key")) if kind == "openai" else kind


def _local_level(model):
    """내 컴퓨터의 모델은 이름에 적힌 크기로 등급을 짐작한다. 짐작할 수 없으면 None."""
    name = str(model or "")
    m = _SIZE.search(name)
    if m:
        b = float(m.group(1))
        return 3 if b >= 60 else (2 if b >= 12 else 1)
    return 1 if re.search(r"mini|small|tiny|nano", name, re.I) else None


CARD_KEYS = ("web", "tools", "see", "hear", "hands", "context", "level", "note")


@model_harness.once
def card(eng, model=""):
    """엔진 하나의 능력 카드. 값마다 어디서 왔는지(src)를 함께 준다: default(시작값) < auto(스스로 알아낸 것) < user(설정에서 고친 것).

    web   인터넷에서 찾아볼 수 있는가        tools 파일과 명령을 다룰 수 있는가
    see   그림을 볼 수 있는가                hear  음성을 들을 수 있는가
    context 한 번에 읽을 수 있는 양(천 토큰)   level 어려운 일을 어디까지 해내는가 (1~5)
    local 내 컴퓨터 안에서만 도는가          cost  subscription(구독) | key(쓴 만큼 냄) | local(내 컴퓨터)
    """
    conf = getattr(eng, "conf", None) or {}
    name = str(model or conf.get("model") or "")
    known, row = _known(eng, name)
    out = dict(BASE.get(_kind(eng)) or BASE["acp"])
    for k, v in (known.get("card") or {}).items():
        if k in out:
            out[k] = v
    src = {k: "default" for k in out}
    for k, v in (row.get("card") or {}).items():   # 알려진 모델 이름
        if k in out and v is not None:
            out[k], src[k] = v, "auto"
    if eng.auth == "local":
        lv = _local_level(name)
        if lv:
            out["level"], src["level"] = lv, "auto"
    probe = getattr(eng, "probe_card", None)
    if probe:   # 모델 서버에 물어본 것 (로컬 모델의 읽는 양, 도구를 쓸 줄 아는가)
        with oops.quiet():
            got = probe(name) or {}
            for k, v in got.items():
                if k in out and v is not None:
                    out[k], src[k] = v, "auto"
            if not name and got.get("model"):   # 모델을 적지 않았으면 지금 올라와 있는 모델로 본다
                name = str(got["model"])
                lv = _local_level(name)
                if lv:
                    out["level"], src["level"] = lv, "auto"
    if conf.get("no_tools"):
        out["tools"], src["tools"] = False, "user"
    per_model = model_harness.profile(eng, name)
    user = dict(conf.get("card")) if isinstance(conf.get("card"), dict) else {}
    for key in ("tools", "see", "hear", "hands", "web", "level", "context"):
        if key in per_model and user.get(key) is not False:
            user[key] = per_model[key]
    if conf.get("no_tools"):
        user["tools"] = False
    for k in CARD_KEYS:
        v = user.get(k)
        if k in ("web", "tools", "see", "hear", "hands") and isinstance(v, bool):
            out[k], src[k] = v, "user"
        elif k == "level" and isinstance(v, (int, float)) and not isinstance(v, bool):
            out[k], src[k] = max(1, min(5, int(v))), "user"
        elif k == "context" and isinstance(v, (int, float)) and not isinstance(v, bool) and v > 0:
            out[k], src[k] = int(v), "user"
        elif k == "note" and isinstance(v, str) and v.strip():
            out[k], src[k] = v.strip()[:200], "user"
    out["local"], out["cost"] = eng.auth == "local", eng.auth
    if name:
        out["model"] = name
    out["src"] = src
    ev = [e for e in list(known.get("evidence") or []) + list(row.get("evidence") or []) if isinstance(e, dict) and e.get("text")]
    if ev:   # 이 값들의 근거 (설정 화면에서 보여 준다)
        out["evidence"] = [{k: str(e[k])[:300] for k in ("about", "text", "url") if e.get(k)} for e in ev][:12]
    return out


def _weights(v):
    """good 을 {일의 종류: 0~1} 로. 목록이면 모두 1, {"code": 1, "write": 0.5} 꼴이면 그대로(1 뚜렷이 앞섬, 0.5 조금 앞섬)."""
    if isinstance(v, (list, tuple)):
        return {k: 1.0 for k in v if k in TRAITS}
    if isinstance(v, dict):
        out = {}
        for k, w in v.items():
            if k in TRAITS and isinstance(w, (int, float)) and not isinstance(w, bool) and w > 0:
                out[k] = min(1.0, float(w))
        return out
    return None


def good_w(eng, model=""):
    """이 엔진(과 모델)이 다른 AI 보다 앞선다고 보는 일의 종류와 그 정도. 설정의 good > cards.json 의 모델 줄 > 엔진 줄."""
    conf = getattr(eng, "conf", None) or {}
    known, row = _known(eng, str(model or conf.get("model") or ""))
    start = _weights(row.get("good"))
    if start is None:
        start = _weights(known.get("good"))
    if start is None:
        start = _weights(PRIOR.get(getattr(eng, "type", "acp"), ()))
    good = conf.get("good")
    if isinstance(good, list):
        return _weights(good)
    if isinstance(good, dict):   # {"write": 3, "code": 1} (1.9 의 0~3 점수: 3 이면 특기, 그 아래면 특기에서 뺌) 또는 {"write": 1, "code": 0.5}
        base = dict(start)
        old = any(isinstance(v, (int, float)) and v > 1 for v in good.values())
        for k, v in good.items():
            if k not in TRAITS or not isinstance(v, (int, float)) or isinstance(v, bool):
                continue
            w = (1.0 if v >= 3 else (0.5 if v >= 2.5 else 0.0)) if old else max(0.0, min(1.0, float(v)))
            if w > 0:
                base[k] = w
            else:
                base.pop(k, None)
        return base
    return start


def goods(eng, model=""):
    """특기 목록 (많이 앞서는 것부터)."""
    w = good_w(eng, model)
    return sorted([k for k in TRAITS if w.get(k, 0) >= 0.5], key=lambda k: -w[k])


def alloc_table(eng):
    """이 엔진의 분배표 (cards.json 의 alloc, 설정 engines.<이름>.alloc 이 앞선다). 모델을 못박았거나 껐으면 None."""
    conf = getattr(eng, "conf", None) or {}
    if conf.get("model") or conf.get("alloc") is False or conf.get("by_kind") is False:
        return None
    t = conf.get("alloc") if isinstance(conf.get("alloc"), dict) else (data()["engines"].get(_kind(eng)) or {}).get("alloc")
    return t if isinstance(t, dict) and t.get("steps") else None


def alloc_for(eng, req):
    """이 일을 이 엔진에 맡길 때의 단계(모델·노력·까닭). 분배표가 없거나 대화면 None (예전 방식으로)."""
    if not isinstance(req, dict) or req.get("role") == "talk":
        return None
    tab = alloc_table(eng)
    if not tab:
        return None
    r = dict(req)
    r["_pace"] = (req.get("pace") or {}).get(getattr(eng, "name", ""))
    r["save"] = settings()["save"]
    try:
        models = model_harness.awake(eng, req)   # 한도에 닿아 쉬는 모델이면 표에서 가까운 아래 단계로
    except Exception:
        models = None
    try:
        return alloc.plan(tab, r, kind=_kind(eng), models=models)
    except Exception:
        return None


def _names(v):
    """모델 한 칸: 이름 하나 또는 좋은 차례의 목록. 모델은 나왔다가 사라지니 다음에 쓸 것을 함께 적어 둘 수 있다."""
    return [m for m in (v if isinstance(v, list) else [v]) if m and isinstance(m, str)]


def model_for(eng, kind, level=None, role=None, stuck=False, req=None):
    """이 종류·난이도의 일을 이 엔진에 맡길 때 쓸 모델. cards.json(설정 engines.<이름> 의 같은 칸이 앞선다)을 아래 차례로 보고
    그 엔진이 지금 내놓는 첫 모델을 준다. 하나도 없으면 "" (엔진의 기본 모델).
      일      분배표(alloc) → by_kind(종류) → top(가장 큰 모델: top.kinds 의 일이 top.min_level 이상이거나, 한 번 해 본 결과가
              검토에서 모자랐던 어려운 일) → by_level(난이도) → default
      대화    by_role.talk → by_kind(조사·영상·긴 글) → by_level. 기다리는 사람이 있어 빨리 답하는 모델이 늘 먼저다
      나누기  by_role.plan → default. 글을 읽고 가르기만 하니 맡긴 일이 어렵다고 무거운 모델을 고르지 않는다"""
    conf = getattr(eng, "conf", None) or {}
    if conf.get("model") or conf.get("by_kind") is False:
        return ""
    row = data()["engines"].get(_kind(eng)) or {}

    def table(key):
        return next((t[key] for t in (conf, row) if isinstance(t.get(key), dict)), {})
    try:
        avail = model_harness.awake(eng, req)
        a = alloc_for(eng, req) if (req is not None and role not in ("talk", "plan")) else None
        if a and a.get("model"):   # 12-03 분배표: 일의 모습·지난 결과·한도 빠르기로 고른 단계
            return a["model"] if a["model"] in (avail or ()) else ""
        mine = _names(table("by_role").get(role)) if role else []
        if avail is None and mine:   # 켜자마자처럼 목록을 아직 모를 때. 기본 모델은 무거워서 첫 답이 30초씩 걸린다 (Codex 는 표에 가족 이름만 있어 목록 없이는 부를 수 없다)
            return "" if _kind(eng) == "codex" else mine[0]
        want, lv = list(mine), int(level or 0)
        if role != "plan":
            if role != "talk" or kind in ("research", "media", "longread"):
                want += _names(table("by_kind").get(kind))
            top = table("top")
            if role != "talk" and lv and ((kind in (top.get("kinds") or []) and lv >= int(top.get("min_level") or 5))
                                          or (stuck and lv >= int(top.get("stuck_level") or 4))):
                want += _names(top.get("model"))
            want += _names(table("by_level").get(str(lv)) or table("by_level").get(lv))
        if role != "talk":
            want += _names(conf["default"] if isinstance(conf.get("default"), (str, list)) else row.get("default"))
        return next(filter(None, (alloc.named(m, avail or ()) for m in want)), "")
    except Exception as e:
        oops.note(e)
        return ""


def small_model(eng, model=""):
    """나누기·한 줄 정리·보고 다듬기처럼 글 한 번으로 끝나는 작은 일에 쓸 모델. 정해 준 모델이 없으면 그 AI 의 가벼운 모델(by_role.plan)."""
    return model or model_for(eng, None, role="plan")


def effort_for(eng, level=None, model="", req=None):
    """이 난이도의 일을 이 엔진에 맡길 때 쓸 노력(low·medium·high·xhigh) 또는 "" (엔진 기본). (1.15.1)
    cards.json 의 effort_by_level(설정 engines.<이름>.effort_by_level 이 앞선다). 설정 effort 가 글이면 늘 그것, false 면 끔."""
    conf = getattr(eng, "conf", None) or {}
    if conf.get("effort") is False or not level:
        return ""
    if isinstance(conf.get("effort"), str):
        return conf["effort"]
    a = alloc_for(eng, req) if req is not None else None
    if a and a.get("effort") and (not model or a.get("model") == model):   # 분배표가 고른 모델 그대로일 때만 (한도로 모델이 바뀌었으면 아래 표로)
        return a["effort"]
    row = data()["engines"].get(_kind(eng)) or {}
    bm = conf.get("effort_by_model") if isinstance(conf.get("effort_by_model"), dict) else row.get("effort_by_model")
    if isinstance(bm, dict) and model:   # 12-03 모델마다 공식 출발점이 다르다 (Fable 은 high 부터)
        for k, v in bm.items():
            if k in str(model).lower() and isinstance(v, str):
                return v
    bl = conf.get("effort_by_level") if isinstance(conf.get("effort_by_level"), dict) else row.get("effort_by_level")
    if not isinstance(bl, dict):
        return ""
    e = bl.get(str(int(level))) or bl.get(int(level))
    return e if isinstance(e, str) else ""


EFFORTS = ("low", "medium", "high", "xhigh", "max")
FINISH = "finish"   # 노력의 맨 끝. AI 에게 주는 노력이 아니라 다 될 때까지 하는 방식이다 (finish.py)
PICKS = EFFORTS + (FINISH,)   # 사람이 고를 수 있는 것
EFFORT_LABEL = dict(alloc.EFFORT_LABEL, **{FINISH: "완주"})


def model_label(model):
    """표시용 별칭은 선택 창과 공유한다. 새 이름은 호출하는 쪽에서 원문을 쓴다."""
    from modelchoice import SHORT_NAMES, numbered
    name = str(model or "").lower()
    return next((numbered(title, name) for key, title in SHORT_NAMES if key in name), "")


def apply_effort_model(eng, model="", effort=""):
    """Gemini(agy)처럼 노력이 모델 이름 끝에 붙는 엔진에서, 고른 노력에 맞는 모델 이름으로 바꾼다."""
    eff = str(effort or "").strip().lower()
    m = str(model or "").strip()
    if not eng or getattr(eng, "type", "") != "agy" or eff not in EFFORTS:
        return m
    base = m
    for x in EFFORTS:
        if base.lower().endswith("-" + x):
            base = base[:-(len(x) + 1)]
            break
    avail = model_harness.inventory(eng)
    if not base:
        return next((x for x in (avail or ()) if x.endswith("-" + eff)), m)
    if avail is None:
        return "%s-%s" % (base, eff)
    return next((c for x in reversed(EFFORTS[:EFFORTS.index(eff) + 1]) for c in ("%s-%s" % (base, x),) if c in avail), m)   # 그 모델에 없는 노력이면 바로 아래 것


def detail(pick, eng, model="", level=None, role="work", effort_override="", req=None):
    """고른 까닭(pick)에 실제로 쓸 모델과 노력을 붙인다 (1.16.3, 화면이 "Opus · 노력 2/4" 처럼 그린다).
    model, model_label, effort, effort_label, effort_step(1부터), effort_of(단계 수). 모르는 값은 빠진다."""
    if not isinstance(pick, dict) or eng is None:
        return pick
    d = {k: v for k, v in pick.items() if k not in ("model", "model_label", "effort", "effort_label", "effort_step", "effort_of", "alloc", "how")}
    m = str(model or (getattr(eng, "conf", None) or {}).get("model") or "")
    if m:
        d["model"] = m
        if model_label(m):
            d["model_label"] = model_label(m)
    e = ""
    ov = str(effort_override or "").strip().lower()
    tail = m.lower().rsplit("-", 1)[-1] if "-" in m else ""
    if ov == FINISH and finishes(m):
        d.update(effort=FINISH, effort_label=EFFORT_LABEL[FINISH], effort_step=len(PICKS), effort_of=len(PICKS))
    elif tail in EFFORTS:   # Gemini 는 노력이 모델 이름 끝에 있다
        e = tail
    elif ov in EFFORTS and "haiku" not in m.lower():
        e = ov
    else:
        e = effort_for(eng, level, m, req=req) if role == "work" else ""
    if e:
        d["effort"], d["effort_label"] = e, EFFORT_LABEL[e]
        d["effort_step"], d["effort_of"] = EFFORTS.index(e) + 1, (5 if e == "max" else 4)
    a = alloc_for(eng, req) if (req is not None and role == "work") else None
    base = d.pop("why0", None) or d.get("why") or ""
    if a and (not m or a.get("model") == m):   # 12-03 분배표: 이 모델·노력을 고른 까닭 (pick.alloc 은 따져 본 것 전부, pick.how 는 한 줄)
        d["alloc"] = {"step": a["step"], "base": a["base"], "trace": a["trace"]}
        how = alloc.why(a, model_label(m) or m) if ov not in PICKS else ""
        if how:
            d["how"], d["why0"] = how, base
            d["why"] = ("%s %s" % (base, how)).strip()
            return d
    if base:
        d["why"] = base
    return d


def finishes(model):
    """완주(끝까지 만들고 써 보고 고치기)를 맡길 만큼 센 모델인가. 계열 이름은 cards.json 의 finish."""
    return bool(set(re.findall(r"[a-z]+", str(model).lower())) & set(data().get("finish") or ()))


def ladder(eng):
    """같은 엔진 안에서 한도가 차면 넘어갈 모델 차례 (큰 것부터). 설정 ladder 가 앞선다. (1.11.5)"""
    conf = getattr(eng, "conf", None) or {}
    lad = conf.get("ladder") if isinstance(conf.get("ladder"), list) else (data()["engines"].get(_kind(eng)) or {}).get("ladder")
    return [str(m) for m in lad] if isinstance(lad, list) else []


def fallback(eng, model):
    """model 의 한도가 찼을 때 넘어갈 다음 모델. 차례에 없거나 마지막이면 "". """
    lad = ladder(eng)
    m = str(model or "").lower()
    for i, x in enumerate(lad):
        if x.lower() == m or (m and m.startswith("claude-") and x.lower() in m):
            return lad[i + 1] if i + 1 < len(lad) else ""
    return ""


def good_names(eng, n=4, model=""):
    """설정 화면용: 이 엔진의 특기 이름."""
    return [NAMES[k] for k in goods(eng, model)][:n]


@model_harness.once
def settings():
    r = config.get().get("route")
    r = r if isinstance(r, dict) else {}
    mode = r.get("mode") if r.get("mode") in ("best", "order") else "best"
    save = r.get("save") if r.get("save") in ("quality", "balance", "save") else "balance"
    three = lambda v: v if v in ("off", "big", "always") else "big"
    return {"mode": mode, "save": save, "learn": r.get("learn") is not False,
            "missions": three(r.get("missions")),   # 큰 일을 미션으로 나누기 (v1.11): off | big(큰 일만) | always(나눌 수 있으면 언제나)
            "council": three(r.get("council")),     # 다른 AI 가 계획과 결과를 검토: off | big(큰 일·고위험·어려움·주관 판단) | always
            "council_style": "both" if r.get("council_style") == "both" else "review",   # auto3-1211(368) review(계획 고쳐 보기) | both(따로 계획 → 합침)
            "pace": "off" if r.get("pace") == "off" else "auto"}   # 12-03 한도를 쓰는 빠르기로 아끼기: auto | off(한도를 보지 않고 늘 기준표대로)


def council_wanted(mode, item, big=False, requested=False):
    """big 은 절약 모드에서 큰 일과 명시 요청만, 평소에는 위험·난이도·주관 판단도 본다."""
    if mode not in ("big", "always"):
        return False
    if requested or mode == "always":
        return True
    if settings()["save"] == "save":
        return bool(big)
    item = item if isinstance(item, dict) else {}
    return bool(big or item.get("risk") == "high" or item.get("level") == "hard" or item.get("feel") is True)


# ---- 그동안의 결과로 배우기
def learn_adj(done=0, failed=0, up=0, down=0):
    """기록에서 점수 보정값(-1.5 ~ +1.5)을 낸다. 실패와 "별로"는 크게, 말없이 끝난 일은 조금만 친다.
    많이 맡았다는 것만으로 점수가 오르거나 내리지 않게: 말없이 끝난 일은 모두 합쳐 좋아요 한 번만큼까지만 치고, 열두 번 넘게 맡은 AI 는
    횟수가 아니라 비율로 본다 (12-23: 246번에 25번 다시 한 Claude 가 99번에 15번 다시 한 Gemini 보다 나빠 보였다)."""
    n = done + failed
    w = min(1.0, 12.0 / n) if n else 1.0
    quiet = max(0, done - up - down)
    good = min(1.0, 0.1 * quiet) + w * up
    bad = w * (failed + 2.0 * down)
    return round(1.5 * (good - bad) / (good + bad + 6.0), 3)   # 한 번의 결과로 뒤집히지 않게 6 을 깔아 둔다


def _learned(learned, name, kind):
    """learned: {(엔진 이름, 일의 종류 또는 None): 보정값}. 그 종류의 기록에, 종류를 가리지 않은 기록을 절반 얹는다."""
    if not learned:
        return 0.0
    v = 0.5 * learned.get((name, None), 0.0)
    if kind:
        v += learned.get((name, kind), 0.0)
    return max(-1.5, min(1.5, v))


# ---- 점수
def _pressure(pct, save, light):
    """한도를 많이 쓴 구독 엔진에서 깎는 점수. pct 는 지금까지 쓴 비율(%)."""
    if pct is None or save == "quality":
        return 0.0
    start, top = (50, 1.5) if save == "save" else (80, 1.0)
    if pct < start:
        return 0.0
    return round(min(1.0, (pct - start) / float(100 - start)) * top * (1.0 if light else 0.5), 3)


CAN = {  # 꼭 필요한 것 → (일의 모습, 그 능력)
    "web": ("인터넷에서 찾아봐야 하는 일이라", "인터넷을 볼 수 있는"),
    "see": ("그림을 봐야 하는 일이라", "그림을 볼 수 있는"),
    "hear": ("음성을 들어야 하는 일이라", "음성을 들을 수 있는"),
    "hands": ("로그인된 웹이나 앱 화면을 직접 눌러야 하는 일이라", "로그인된 웹을 직접 다룰 수 있는"),
    "tools": ("파일을 다뤄야 하는 일이라", "파일을 다룰 수 있는"),
}


def parts(eng, model, req, used=None, learned=None, st=None, capability=None):
    """엔진 하나가 이 부탁에 얼마나 맞는지를 조각별 점수로 낸다. → ({조각: 점수}, 못 하는 것들)"""
    st = st or settings()
    c = capability or card(eng, model)
    req = req or {}
    out = {"can": 0.0, "level": 0.0, "long": 0.0, "cost": 0.0, "good": 0.0, "learn": 0.0}
    miss = []
    needs = [k for k in MUST if req.get(k)] + (["tools"] if req.get("role") == "work" else [])
    for k in needs:
        if c.get(k) is False:
            miss.append(k)
            out["can"] -= P_MISS
        elif c.get(k) is None:
            out["can"] -= P_UNKNOWN
    need_lv = req.get("level") or LEVELS["normal"]
    gap = (c.get("level") or 3) - need_lv
    if gap < 0:
        out["level"] = P_SHORT * gap
    elif gap > 0:
        if st["save"] == "quality" or (st["save"] == "balance" and need_lv >= LEVELS["hard"]):
            out["level"] = P_EXTRA * gap      # 센 AI 쪽으로
        elif st["save"] == "save" or (st["save"] == "balance" and need_lv <= LEVELS["easy"] and req.get("kind")):
            out["level"] = -P_EXTRA * gap     # 쉬운 일은 가벼운 AI 쪽으로 (쉬운 일인 줄 알 때만)
    if req.get("long"):
        out["long"] = model_harness.context_score(c.get("context"))
    light = not req.get("heavy")
    pc = (req.get("pace") or {}).get(eng.name) if isinstance(req.get("pace"), dict) else None
    if c["cost"] == "subscription" and pc is not None:   # 12-03 쓴 비율이 아니라 쓰는 빠르기로 양보한다. 바로 답하는 자리는 끝까지 남긴다
        out["cost"] = -alloc.pace_penalty(pc, req.get("role") or "work", light, (req.get("lv") or 0) >= 4) - (0.3 if st["save"] == "save" else 0.0)
    elif c["cost"] == "subscription":
        out["cost"] = -_pressure((used or {}).get(eng.name), st["save"], light) - (0.3 if st["save"] == "save" else 0.0)
    elif c["cost"] == "key" and st["save"] != "quality":
        out["cost"] = -0.8 if st["save"] == "save" else -0.3
    kind = req.get("kind")
    good = good_w(eng, model)
    if kind:
        out["good"] = P_GOOD * good.get(kind, 0.0)
    if req.get("heavy"):
        out["good"] += P_GOOD * 0.5 * good.get("big", 0.0)
    if st["learn"]:
        out["learn"] = _learned(learned, eng.name, kind)
    return out, miss


def score(eng, model, req, **kw):
    return round(sum(parts(eng, model, req, **kw)[0].values()), 3)


def rank(cands, req, used=None, alone=None, learned=None, load=None, adjustments=None):
    """맡길 수 있는 (엔진, 모델) 목록을 이 부탁을 잘할 차례로 다시 세운다.

    cands   적힌 순서대로의 (엔진, 모델). 지금 쓸 수 있는 것만.
    req     request() 가 낸 "부탁에 필요한 것"
    used    {엔진 이름: 한도를 쓴 비율(%)}. 모르는 엔진은 빼 둔다.
    alone   맡길 수 있는 AI 가 정말 하나뿐인가 (다른 AI 가 잠깐 쉬는 중이라 하나만 남은 것과 가른다)
    learned {(엔진 이름, 일의 종류|None): 보정값}  그동안의 결과
    load    {엔진 이름: 요즘(하루) 맡은 일의 몫 0~1}. 주면 비슷한 일을 덜 맡은 구독 AI 에게 돌린다 (12-03)
    → (다시 세운 목록, {"engine", "label", "why", "by", "need"?})
    """
    cands = list(cands)
    if not cands:
        return cands, None
    st = settings()
    req = req or {}
    kind = req.get("kind")
    full = {}
    if st["mode"] != "order" and adjustments is None:  # 직접 호출했을 때만 모델을 정한다
        given = cands
        cands = [(e, m or model_for(e, kind, req.get("level"), role=req.get("role") if req.get("role") == "talk" else None,
                                    stuck=bool(req.get("stuck")), req=req)) for e, m in given]
        if isinstance(req.get("pace"), dict):
            # 누가 이 일을 잘하는지는 한도 때문에 낮추기 전의 모델로 견준다. 한도는 parts 의 양보 점수 하나로만 본다
            # (낮춘 모델로 견주면 한도를 두 번 세어, 뚜렷이 더 잘하는 일까지 다른 AI 로 몰려 그쪽 한도마저 찬다)
            bare = {k: v for k, v in req.items() if k != "pace"}
            full = {id(e): (m or model_for(e, kind, req.get("level"), role=req.get("role") if req.get("role") == "talk" else None,
                                           stuck=bool(req.get("stuck")), req=bare)) for e, m in given}
    elif st["mode"] != "order" and isinstance(req.get("pace"), dict):   # 이미 고른 모델이 분배표가 한도 때문에 낮춘 것이면, 견주는 것은 낮추기 전 모델로
        bare = {k: v for k, v in req.items() if k != "pace"}
        for e, m in cands:
            if (alloc_for(e, req) or {}).get("model") == m:
                full[id(e)] = (alloc_for(e, bare) or {}).get("model") or m
    first = cands[0][0]
    if (len(cands) == 1) if alone is None else alone:
        return cands, _pick(first, "맡길 수 있는 AI 가 %s 하나라 %s 맡겼어요." % (first.label, _eul(first.label)), "only", kind, cands[0][1])
    if st["mode"] == "order":
        return cands, _pick(first, "정해 둔 순서대로 %s 맡겼어요." % _eul(first.label), "order", kind)
    if req.get("role") == "talk":
        return _talk_rank(cands, req)
    rows = []
    for i, (eng, model) in enumerate(cands):
        sm = full.get(id(eng), model)
        capability = card(eng, sm)
        p, miss = parts(eng, sm, req, used=used, learned=learned, st=st, capability=capability)
        if adjustments:
            p["run"] = adjustments.get((eng.name, model), 0)
        gap = (capability.get("level") or 3) - (req.get("level") or LEVELS["normal"])
        rows.append({"i": i, "eng": eng, "model": model, "p": p, "miss": miss, "val": sum(p.values()), "gap": gap})
    top = max(r["val"] for r in rows)
    tied = [r for r in rows if top - r["val"] < TIE]
    win = min(tied, key=lambda r: (-_fit(r), r["i"]))   # 12-24: 연결한 차례만 달라도 같은 일이 다른 AI 로 가던 것
    alt = _alike_first(win, tied, req, st)   # cardinfo-1210 가볍고 비슷한 일은 '비슷하면 먼저' 표시가 있는 AI(Gemini)에게
    if alt is not None:
        win = alt
    alt = _spread(win, tied, req, used, load, st)
    if alt is not None:
        win = alt
    rest = sorted([r for r in rows if r is not win], key=lambda r: (-r["val"], r["i"]))
    order = [(win["eng"], win["model"])] + [(r["eng"], r["model"]) for r in rest]
    why, by = _why(win, rest, req, used or {}, st)
    return order, _pick(win["eng"], why, by, kind, win["model"])


def _fit(r):
    """비슷한 AI 끼리 가릴 점수: 잘하는 정도와 한도 사정만. 지난 결과·잇던 대화처럼 흔들리는 덤은 뺀다."""
    return round(sum(r["p"][k] for k in ("can", "level", "long", "cost", "good")), 3)


# ---- 대화는 점수가 아니라 차례표로 (cards.json 의 talk)
_TALK_WHY = {"look": CAN["web"][0], "see": CAN["see"][0], "hear": CAN["hear"][0], "long": WHY["longread"]}


def words_in(eng, model=""):
    """모델 이름에 든 낱말들. 모델을 적지 않았으면 이 AI 에 정해 둔 모델의 것."""
    return re.findall(r"[a-z]+", str(model or (getattr(eng, "conf", None) or {}).get("model") or "").lower())


def help_level(eng, model=""):
    """이 모델을 얼마나 거들까: 2 가벼운 모델(내 컴퓨터에서 도는 것은 모두), 1 가운데 모델, 0 센 모델(하는 법을 묶지 않는다). 낱말은 cards.json 의 help."""
    words, helps = set(words_in(eng, model)), data().get("help") or {}
    return 2 if getattr(eng, "auth", "") == "local" or words & helps.get("more", set()) else 1 if words & helps.get("some", set()) else 0


def talk_kind(req):
    """이 말이 차례표의 어느 갈래인가. 꼭 필요한 것(소리·긴 글·그림·찾아보기)이 글의 종류보다 앞선다."""
    for need, kind in (("hear", "hear"), ("long", "long"), ("see", "see"), ("web", "look")):
        if req.get(need):
            return kind
    return req.get("kind") or "plain"


def talk_line(kind):
    """이 갈래를 먼저 받을 차례(AI 이름이나 종류). 표에 줄이 없는 갈래는 plain 줄을 쓴다. 설정 talk_order 에 적은 AI 가 표보다 앞선다."""
    table, mine = data()["talk"], config.get().get("talk_order")
    mine = mine if isinstance(mine, dict) else {}
    own = kind if kind in mine or kind in table else "plain"
    return _names(mine.get(own)) + _names(table.get(own) or table.get("plain"))


def _talk_rank(cands, req):
    """차례표에서 연결되어 있고 지금 쓸 수 있는 AI 만 남기면 그대로 차례가 된다. 그래서 어떤 AI 를 이었든, 한 AI 가 한도로 쉬든 따로 정할 것이 없다.
    꼭 필요한 것을 못 하는 AI 는 뒤로 물리고, 한도를 거의 다 쓴 구독 AI 는 다른 구독 AI 가 있으면 그 뒤에 세운다."""
    kind = talk_kind(req)
    line, pace = talk_line(kind), req.get("pace") if isinstance(req.get("pace"), dict) else {}
    rows = []
    for i, (eng, model) in enumerate(cands):
        can = card(eng, model)
        rows.append({"eng": eng, "model": model, "i": i, "miss": [k for k in MUST if req.get(k) and can.get(k) is False],
                     "at": -1 if eng.name == req.get("stay") and eng.auth != "local" else next((n for n, who in enumerate(line) if who in (eng.name, _kind(eng))), len(line)),
                     "full": eng.auth == "subscription" and alloc.pace_penalty(pace.get(eng.name), "talk") > 0})
    best = min(rows, key=lambda r: (len(r["miss"]), r["at"], r["i"]))
    spare = [r["at"] for r in rows if r["eng"].auth == "subscription" and not r["full"]]
    rows.sort(key=lambda r: (len(r["miss"]), max(spare + [r["at"]]) + 0.5 if r["full"] else r["at"], r["i"]))
    win = rows[0]
    label, by = win["eng"].label, "rule"
    to = "%s 맡겼어요." % _eul(label)
    if win["miss"]:
        why, by = "%s AI 가 없어서, 그 가운데 가장 맞는 %s" % (CAN[win["miss"][0]][1], to), "none"
    elif win is not best:
        why, by = "%s %s, %s" % (_ga(best["eng"].label), alloc.pace_text(pace[best["eng"].name]), to), "save"
    elif win["at"] < 0:
        why = "하던 이야기를 이어서 %s" % to
    elif kind in _TALK_WHY:
        why = "%s %s" % (_TALK_WHY[kind], to)
    else:
        why, by = "바로 답하려고 빠른 %s 받았어요." % _ga(label), "fast"
    return [(r["eng"], r["model"]) for r in rows], _pick(win["eng"], why, by, req.get("kind"), win["model"])


def _share(r, used, load):
    """이 AI 가 요즘 맡은 몫(0~1): 하루 동안 맡은 일의 몫과 알려진 한도 쓴 비율 가운데 큰 것."""
    name = r["eng"].name
    pct = (used or {}).get(name)
    return max(float((load or {}).get(name) or 0.0), (float(pct) / 100.0) if pct is not None else 0.0)


def alike_first(eng):
    """비슷한 가벼운 일을 먼저 받을 AI 인가: 설정 engines.<이름>.first_if_alike > cards.json 엔진 줄의 first_if_alike."""
    conf = getattr(eng, "conf", None) or {}
    if isinstance(conf.get("first_if_alike"), bool):
        return conf["first_if_alike"]
    try:
        return bool((_known(eng, "")[0] or {}).get("first_if_alike"))
    except Exception:
        return False


def _alike_first(win, tied, req, st):
    """(cardinfo-1210) 12-03 점검: 어느 AI 든 비슷한 일은 적힌 순서의 첫 AI(Claude)로 가서 가벼운 일까지 Claude 한도를 썼다.
    어렵지 않고(보통 이하), 크지 않고, 손맛·위험이 없는 일에서 점수가 비슷하면 first_if_alike 인 AI 에게 먼저 준다. 아니면 None."""
    if len(tied) < 2 or st.get("save") == "quality":
        return None
    if (req.get("level") or LEVELS["normal"]) >= LEVELS["hard"] or req.get("heavy") or req.get("feel") or req.get("risk") or req.get("stuck"):
        return None
    easy = (req.get("lv") or req.get("level") or LEVELS["normal"]) <= LEVELS["easy"]
    if not easy and (not req.get("light") or req.get("kind") in ("think", "code")):
        return None   # 가벼운 일만: 쉬운 일, 또는 나누는 AI 가 작다고 본 일. 보통 난이도의 판단·코드는 비슷해 보여도 적힌 순서(더 센 쪽)
    if req.get("role") not in (None, "work", "plan"):
        return None   # 대화(talk)는 설정의 talk 순서가 이미 빠른 AI 를 앞에 둔다
    pool = [r for r in tied if not r["miss"] and alike_first(r["eng"])]
    if not pool or any(r is win for r in pool):
        return None
    alt = min(pool, key=lambda r: r["i"])
    alt["alike"] = True
    return alt


def _spread(win, tied, req, used, load, st):
    """(12-03) 비슷한 AI 가 여럿이면 늘 적힌 순서의 첫 AI(Claude)만 받아 그 한도만 빨리 차던 것(11-30·12-01 일 결과의 88%)을 고친다.
    어렵지 않은 일이고, 둘 다 구독 AI 이고, 다른 AI 가 요즘 맡은 몫이 SPREAD_GAP 넘게 적으면 그쪽에게. 아니면 None."""
    if not load or len(tied) < 2 or st.get("save") == "quality":
        return None
    if (req.get("level") or LEVELS["normal"]) >= LEVELS["hard"]:
        return None
    sub = lambda r: card(r["eng"], r["model"]).get("cost") == "subscription"
    if not sub(win):
        return None
    pool = [r for r in tied if r is not win and sub(r) and not r["miss"]]
    if not pool:
        return None
    alt = min(pool, key=lambda r: (_share(r, used, load), r["i"]))
    if _share(win, used, load) - _share(alt, used, load) < SPREAD_GAP:
        return None
    alt["spread"] = True
    return alt


def _why(win, rest, req, used, st):
    """왜 이 AI 인지 한 줄. 이긴 AI 와 그다음 AI 의 점수를 조각별로 견줘, 가장 크게 가른 조각으로 말한다."""
    label = win["eng"].label
    kind = req.get("kind")
    to = "%s 맡겼어요." % _eul(label)
    if win.get("alike") and not win.get("spread"):   # cardinfo-1210
        return "%s 어느 AI 든 비슷해서 %s 먼저 맡겼어요." % (WHY[kind] if kind else "가볍고", _eul(label)), "alike"
    if win.get("spread"):   # 12-03 비슷해서 요즘 덜 맡은 AI 에게
        return "%s 어느 AI 든 비슷해서, 요즘 덜 맡은 %s" % (WHY[kind] if kind else "특별히 가릴 것이 없는 일이라", to), "spread"
    if win["miss"]:   # 꼭 필요한 것을 해낼 AI 가 하나도 없다
        return "%s AI 가 없어서, 그 가운데 가장 맞는 %s" % (CAN[win["miss"][0]][1], to), "none"
    if not rest:
        return (WHY[kind] + " " + to) if kind else to, req.get("by") or "order"
    # 견줄 상대: 적힌 순서의 첫 AI 가 밀렸으면 그 AI("왜 순서대로가 아닌가"), 첫 AI 가 맡았으면 그다음으로 점수가 높은 AI
    run = next((r for r in rest if r["i"] == 0), rest[0])
    diff = {k: win["p"][k] - run["p"][k] for k in win["p"]}
    key = max(diff, key=lambda k: diff[k])
    if win["val"] - run["val"] < TIE or diff[key] < TIE:   # 견줄 만한 차이가 없어 적힌 순서로 정해졌다
        if kind and win["p"]["good"] > run["p"]["good"]:   # 특기라서 한도 양보를 하고도 남았다
            return WHY[kind] + " " + to, req.get("by") or "rule"
        if _fit(win) > _fit(run):
            return "%s 조금 더 알맞은 %s" % (WHY[kind] if kind else "특별히 가릴 것이 없는 일이라", to), "rule"
        if kind:
            return "%s 어느 AI 든 비슷해서, 정해 둔 순서대로 %s" % (WHY[kind], to), "order"
        return "특별히 가릴 것이 없는 일이라 정해 둔 순서대로 %s" % to, "order"
    if key == "can":
        k = (run["miss"] or [x for x in MUST + ("tools",) if req.get(x) or x == "tools"])[0]
        return "%s %s %s" % (CAN[k][0], CAN[k][1], to), "can"
    if key == "level":
        need_lv = req.get("level") or LEVELS["normal"]
        hard = need_lv >= LEVELS["hard"]
        if run["gap"] < 0 or win["gap"] > run["gap"]:   # 견준 AI 가 이 일에 모자라거나, 더 센 AI 를 골랐다
            if hard:
                return "어려운 일이라, 어려운 일을 더 잘 해내는 %s" % to, "level"
            if need_lv <= LEVELS["easy"] and win["gap"] <= 0:
                return "%s 이 일을 해낼 만한 가장 가벼운 %s" % (WHY[kind] if kind else "어렵지 않은 일이라", to), "level"
            return "%s 더 잘 해내는 %s" % (WHY[kind] if kind else "이 일을 해낼 만한 AI 가운데", to), "level"
        return "%s 가벼운 %s" % (WHY[kind] if kind else "어렵지 않은 일이라", to), "level"
    if key == "long":
        return "긴 자료를 읽어야 하는 일이라, 한 번에 많이 읽는 %s" % to, "can"
    if key == "cost":
        pc = (req.get("pace") or {}).get(run["eng"].name) if isinstance(req.get("pace"), dict) else None
        if pc and pc.get("state") not in (None, "ok"):
            return "%s %s %s, %s" % (WHY[kind] if kind else "어느 AI 든 비슷한 일이고", _ga(run["eng"].label), alloc.pace_text(pc), to), "save"
        pct = used.get(run["eng"].name)
        if pct is not None and run["eng"].auth == "subscription" and _pressure(pct, st["save"], True) > 0:
            others = dict(run["p"], cost=0.0)
            if kind and sum(others.values()) - (win["val"] - win["p"]["cost"]) >= TIE:
                return "%s %s 더 맞지만, 한도를 %d%% 써서 %s" % (WHY[kind], _ga(run["eng"].label), int(pct), to), "save"
            return "어느 AI 든 비슷한 일이고 %s 한도를 %d%% 써서, %s" % (_ga(run["eng"].label), int(pct), to), "save"
        return "%s 비용이 덜 드는 %s" % (WHY[kind] if kind else "어느 AI 든 비슷한 일이라", to), "save"
    if key == "learn":
        return "%s 그동안 결과가 더 좋았던 %s" % ("이런 일은" if kind else "이 plop 에서", to), "learn"
    return (WHY[kind] + " " + to) if kind else to, req.get("by") or "rule"   # 특기(good)


def _pick(eng, why, by, need, model=""):
    d = {"engine": eng.name, "label": eng.label, "why": why, "by": by}
    if need:
        d["need"] = need
    if model:
        d["model"] = model
    return d


def fixed(eng, kind, extra=""):
    """고르지 않고 정해진 경우의 한 줄."""
    label = eng.label
    why = {
        "user": "직접 고르셔서 %s 맡겼어요." % _eul(label),
        "named": "%s 하라고 하셔서 %s 맡겼어요." % (_ro(label), _eul(label)),
        "resume": "하던 대화를 이어서 %s 합니다." % _ga(label),
        "local": "이 분류는 내 컴퓨터 안에서만 하기로 해서 %s 맡겼어요." % _eul(label),
        "wait": "맡을 AI 가 모두 쉬는 중이라 %s 다시 해 봅니다." % _eul(label),
        "cool": "가장 맞는 %s 한도에 닿아 쉬는 중이라 %s 맡겼어요." % (_ga(extra), _eul(label)),
        "chosen_rest": "직접 고르신 %s 지금 쓸 수 없어서 %s 대신 맡겼어요." % (_ga(extra), _eul(label)),   # cfgnow-1203
        "handoff": "%s %s 이어받았어요." % (extra, _ga(label)),
        "short": "%s 남은 한도로는 끝까지 하기 어려워서 %s 맡겼어요." % (extra, _eul(label)),   # plopfix-336 시작 전에 미리 넘김
        "finish": "완주는 센 모델만 맡아서 %s 맡겼어요." % _eul(label),
        "review": "만든 AI 와 다른 AI 가 보도록 %s 검토를 맡겼어요." % _eul(label),
    }[kind]
    return _pick(eng, why, kind, None)
