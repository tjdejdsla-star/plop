# -*- coding: utf-8 -*-
"""끝난 일 보고의 문지기 (1.15).

일을 마친 AI 의 마지막 답에서 '끝남 카드'에 보일 것과 '열어 보기'에 보일 것을 나눠 꺼내고,
사람에게 보이기 전에 한 번 거른다.

  끝남 카드  : head(한 일 한 문장) + changes(전 → 후, 세 줄까지) + missed(못 한 것 한 줄)
  열어 보기  : 결과 파일(원본) + evidence(근거, 세 줄까지) + said(AI 가 마지막에 한 말, 한국어)

거르는 것
  - 한국어만: 영어 문장이 섞이면 고쳐 쓴다(코드·명령·파일 이름·고유한 이름은 그대로).
  - 이름: Flop·플랍 → 플롭 (모델 없이 바로 고침).
  - 길이: 요약은 세 문장 안. 넘치면 고쳐 쓴다.
  - 직접 하실 것: AI 가 할 수 없는 것(로그인·결제·몸으로 가기·취향 고르기·바깥에 올리기)만 남긴다.
걸린 것이 있으면 가벼운 모델로 딱 한 번 고쳐 쓴다(rewrite 콜백). 그래도 남으면 규칙으로 자르고 넘긴다. 일을 막지 않는다.

이 파일은 표준 라이브러리만 쓰고, 모델 부르기는 부르는 쪽(worker)이 넘긴 함수로만 한다.
"""
import oops  # c1-1210
import json
import re
import config

V = 1
HEAD_MAX = 120        # 요약 한 덩이 글자 수
HEAD_SENT = 3         # 요약 문장 수
SIDE_MAX = 60         # 전·후 한쪽 글자 수
LINES = 3             # 바뀐 것·근거 줄 수
SAID_MAX = 1500       # 열어 보기에 둘 AI 의 마지막 말

# 보고 수준 (설정 report_level). 화면 이름은 초급자·중급자·고급자, 기본은 초급자.
LEVELS = [("easy", "초급자", "쉬운 말로만. 파일 위치·출처·코드 말은 빼요"),
          ("mid", "중급자", "파일 이름까지 보여요"),
          ("pro", "고급자", "위치·명령·출처까지 모두 보여요")]
LEVEL_IDS = [k for k, _, _ in LEVELS]
DEFAULT_LEVEL = "easy"

# 초급자에게도 그대로 둘 이름 (나머지 영어 낱말은 고쳐 쓴다)
EASY_KEEP = {w.lower() for w in "plop Claude Gemini Codex ChatGPT Mac iPhone iPad Apple Google YouTube Instagram Telegram AI Wi-Fi Wi Fi PDF OK".split()}
# 초급자에게 보이면 안 되는 프로그래밍 낱말
_JARGON = re.compile(r"함수|변수|스크립트|커밋|브랜치|빌드|컴파일|파싱|정규식|엔드포인트|포트\s*\d|프로세스|토큰|백엔드|프론트엔드|프런트엔드|배포|패치|모듈|"
                     r"저장소|레포|디렉터리|디렉토리|경로|절대 경로|설정 파일|서버 코드|코드를|코드 |소스|로그 파일|터미널|명령어|명령을|환경 변수|의존성|라이브러리|패키지|시뮬레이터|"
                     r"\bAPI\b|\bJSON\b|\bHTML\b|\bCSS\b|\bSQL\b|\bCLI\b|\bMCP\b|\bURL\b")
_ABS = re.compile(r"(?:~|/Users|/home|/tmp|/mnt|/opt|/var)/\S+|_AI작업실/\S+|\b\w+/\w+/\S+")


def level():
    """지금 설정의 보고 수준."""
    try:
        v = str(config.get().get("report_level") or DEFAULT_LEVEL)
    except Exception:
        v = DEFAULT_LEVEL
    return v if v in LEVEL_IDS else DEFAULT_LEVEL


def levels():
    return [{"id": k, "label": l, "desc": s} for k, l, s in LEVELS]


def techy(s, lv):
    """이 수준에서 보이면 안 되는 것이 들었는지."""
    s = str(s or "")
    if lv == "pro" or not s:
        return False
    if _CODE.search(s) or _URL.search(s) or _ABS.search(s):
        return True
    return lv != "mid" and bool(hard_words(s))


def hard_words(s):
    """처음 쓰는 사람에게 낯선 말들: 파일·코드 이름, 프로그래밍 낱말, 영어 낱말. iPhone 처럼 누구나 아는 이름은 뺀다."""
    t = _URL.sub(" ", _CODE.sub(" ", str(s or "")))
    t = _WORD.sub(lambda m: " " if m.group(0).lower().strip("'-") in EASY_KEEP else m.group(0), t)
    out = [m.group(0) for m in _PATH.finditer(t)] + [m.group(0).strip() for m in _JARGON.finditer(t)]
    out += [w for w in _WORD.findall(_PATH.sub(" ", t)) if len(w) >= 2]
    return list(dict.fromkeys(w for w in out if w))


def plain(s, lv):
    """모델 없이 할 수 있는 만큼: 코드 표시·주소·위치를 걷어 낸다 (고쳐 쓰기가 안 될 때만)."""
    s = str(s or "")
    if lv == "pro":
        return s
    s = _URL.sub("", s)
    s = _ABS.sub("", s)
    s = _CODE.sub(lambda m: "" if lv == "easy" else m.group(0).strip("`"), s)
    if lv == "easy":
        s = re.sub(r"\(\s*\)|\(\s*[,·]\s*\)", "", s)
    s = re.sub(r"\s+([,.·)])", r"\1", " ".join(s.split()))
    return s.strip(" ,·")


RULES = {
    "easy": "- 읽는 사람은 처음 쓰는 사람이다. 무엇이 어땠고 무엇을 했는지만 분명하고 쉬운 말로 쓴다. 파일 이름, 폴더 위치, 주소, 출처, 명령, 코드, 프로그래밍 낱말(함수, 서버 코드, 커밋, 빌드, 경로, 저장소 등)과 영어 낱말은 쓰지 않고 일상어로 바꾼다. 예: 'server.py 를 고침' → 'plop 이 일을 받는 부분을 고쳤어요'.",
    "mid": "- 파일 이름은 써도 되지만 긴 폴더 위치, 주소, 코드, 명령은 쓰지 않는다.",
    "pro": "- 파일 이름, 위치, 명령을 그대로 써도 된다.",
}


def prompt_rule(lv=None):
    """일하는 AI 의 지시문(prompts/work.md 의 {report_rule})에 넣을 한 줄."""
    lv = lv or level()
    return "끝맺는 요약·바뀐 것·근거·못 한 것은 이렇게 쓴다(결과 파일은 예전처럼 자세히 써도 된다):\n" + RULES[lv]

# 영어로 남아도 되는 낱말 (고유한 이름, 흔한 약자). 소문자로 비교한다.
KEEP = {w.lower() for w in """
plop Claude Code Codex Gemini Gemma Fable Opus Sonnet Haiku GPT ChatGPT OpenAI Anthropic Google LM Studio Ollama
Mac macOS iPhone iPad iOS Apple Xcode Swift SwiftUI Safari Chrome Finder Dock Spotlight Tailscale Cloudflare
GitHub git Telegram YouTube Instagram Notion Slack Drive Gmail Calendar Docs Sheets Wi Fi Wi-Fi
AI API CLI MCP URL HTML CSS JS JSON PDF SVG PNG JPG CSV MD SQL SQLite DB RAM CPU GPU SSD USB SSH VNC QR OS UI UX
OK ID PR CI TestFlight launchd cron python python3 node npm brew pip zsh bash sh curl yt-dlp ffmpeg sips
""".split()}

_CODE = re.compile(r"`[^`\n]*`")
_URL = re.compile(r"https?://\S+")
_PATH = re.compile(r"(?:~|\.{0,2})?/[\w.\-/가-힣~]+|[\w\-가-힣]+\.(?:py|md|html|json|js|swift|sh|txt|csv|svg|png|jpg|pdf|plist|db|tgz|log|command)\b|\b\w+_\w+\b|\b[a-z]+[A-Z]\w*\b")
_WORD = re.compile(r"[A-Za-z][A-Za-z'\-]*")
_HANGUL = re.compile(r"[가-힣]")
_BRAND = [(re.compile(r"\bF[Ll][Oo][Pp]s?\b"), "plop"), (re.compile(r"\bflop\b"), "plop"), (re.compile(r"플랍"), "plop")]   # voice-1203: 이름은 plop
_NONE = re.compile(r"^\s*(없음|없어요|없습니다|해당 없음|-)\s*[.]?\s*$")

# 직접 하실 것으로 남겨도 되는 것 / AI 가 할 수 있어 남기면 안 되는 것
_MINE_OK = re.compile(r"비우기|지우기|삭제|로그인|인증|본인|결제|구매|충전|잔액|비밀번호|약관|동의|서명|가져오|가지고 오|챙기|들고|가서|방문|만나|전화|"
                      r"고르|골라|선택|정해 주|마음에 드는|올리|게시|보내|발송|제출|신청|등록하기|업로드|붙이기|꽂|연결해 주|켜 주|눌러 주|허용해 주|승인")
_MINE_AI = re.compile(r"확인하기|확인해|살펴|읽어|읽기|검토|돌려|실행|시험|테스트|설치|고치|수정|정리|옮기|복사|저장|찾아|찾기|만들|"
                      r"다시 켜|재시작|껐다|끄기|켜기|조사|비교|정하기|결정|판단|알아보")


def fix_brand(s):
    s = str(s or "")
    for rx, to in _BRAND:
        s = rx.sub(to, s)
    with oops.quiet():   # voice-1203: 한글 '플롭'도 plop 으로(파일 이름·꼬리표는 그대로)
        import voice
        s = voice.brand(s)
    return s


def _polite(s):
    """voice-1203: 사람에게 보이는 보고 글의 말끝을 해요체로."""
    try:
        import voice
        return voice.say(s) if isinstance(s, str) and s else s
    except Exception:
        return s


def english_words(s):
    """코드·주소·경로·고유한 이름을 빼고 남은 영어 낱말들."""
    t = _CODE.sub(" ", str(s or ""))
    t = _URL.sub(" ", t)
    t = _PATH.sub(" ", t)
    return [w for w in _WORD.findall(t) if len(w) >= 2 and w.lower().strip("'-") not in KEEP]


def not_korean(s, short=False):
    """영어 문장이 섞였는지. short 는 요약 한 줄처럼 짧은 글(낱말 셋이면 걸림)."""
    ws = english_words(s)
    if not ws:
        return False
    if short:
        return len(ws) >= 3
    han = len(_HANGUL.findall(str(s)))
    lat = sum(len(w) for w in ws)
    return len(ws) >= 6 and lat > 0.25 * (lat + han)


def sentences(s):
    s = " ".join(str(s or "").split())
    parts = [p.strip() for p in re.split(r"(?<=[.!?。])\s+", s) if p.strip()]
    return parts or ([s] if s else [])


def cut(s, n):
    s = " ".join(str(s or "").split())
    if len(s) <= n:
        return s
    out = ""
    for p in sentences(s):
        if len(out) + len(p) + 1 > n:
            break
        out = (out + " " + p).strip()
    return out or (s[:n - 1].rstrip() + "…")


def _lines(text, key):
    rx = re.compile(r"^\s*%s\s*[:：]\s*(.+)$" % key, re.M)
    return [m.strip() for m in rx.findall(text or "") if m.strip() and not _NONE.match(m)]


def parse_change(s):
    """'전 → 후' 한 줄을 {before, after} 로. 화살표가 없으면 after 만."""
    s = " ".join(str(s or "").split()).strip("- ")
    m = re.split(r"\s*(?:→|->|=>|⇒)\s*", s, maxsplit=1)
    if len(m) == 2 and m[0] and m[1]:
        return {"before": m[0].strip(), "after": m[1].strip()}
    return {"before": "", "after": s} if s else None


END_KEYS = r"(?:요약|바뀐 것|더\s*알아\s*둘\s*것|보여\s*줄\s*것|근거|파일|못 한 것|내가 할 일|다음|다시\s*켜기|판정|고칠 것)"


_NOT_LIST = ("요약", "파일")            # 하나만 적는 줄. 아래 목록에서 첫 줄만 쓴다
_PLAIN_END = r"(?!고칠|판정)" + END_KEYS   # 고칠 것과 판정은 검토(verify.parse)가 목록째 읽는다
_END_ROW = re.compile(r"^\s*(?:(?:[-*•>]|#+|\d+[.)])\s+)?(?:\*\*|__|`)?\s*(%s)\s*(?:\*\*|__|`)?\s*[:：]\s*(?:\*\*|__|`)?\s*(.*?)\s*$" % _PLAIN_END)
_ITEM_ROW = re.compile(r"^\s*(?:[-*•]|\d+[.)])\s+(.+?)\s*$")
_PASS_ROW = re.compile(r"^\s*(?:$|```|-{3,}\s*$|\[[^\]]+\]|[가-힣][가-힣 ]{0,11}[:：])")


def plain_ends(text):
    """맨 끝에 모아 적는 줄(요약·파일·다음 …)을 굵게나 목록으로 적은 답도 약속한 꼴로 바꾼다. "**파일:** a.md" → "파일: a.md",
    "다음:" 아래의 "- 올리기" → "다음: 올리기". 앞의 본문은 건드리지 않고, 제 꼴로 적은 줄이 있는 이름은 그대로 둔다."""
    rows = str(text or "").split("\n")
    have = {m[1] for m in (re.match(r"^\s*(%s)\s*[:：]\s*\S" % _PLAIN_END, r) for r in rows) if m}
    i, items = len(rows), []
    while i:
        i -= 1
        m, it = _END_ROW.match(rows[i]), _ITEM_ROW.match(rows[i])
        if m:
            if m[1] not in have:
                if m[2]:
                    rows[i] = "%s: %s" % (m[1], m[2])
                elif items:
                    for k in items[-1:] if m[1] in _NOT_LIST else items:
                        rows[k] = "%s: %s" % (m[1], _ITEM_ROW.match(rows[k])[1])
                    rows[i] = ""
            items = []
        elif it:
            items.append(i)   # 아래에서 위로 보므로 첫 줄이 맨 뒤
        elif not _PASS_ROW.match(rows[i]):
            break
    return "\n".join(rows)


def last_words(text):
    """AI 가 마지막에 사람에게 한 말: 마지막 [단계]/[검토] 표시 뒤의 글에서 끝맺는 줄을 뺀 것."""
    t = str(text or "")
    marks = list(re.finditer(r"^\s*\[(?:단계\s*\d+|검토)\]\s*$", t, re.M))
    if marks:
        t = t[marks[-1].end():]
    t = re.sub(r"^\s*%s\s*[:：].*$" % END_KEYS, "", t, flags=re.M)
    t = re.sub(r"^\s*\[이어\s*계획\].*$", "", t, flags=re.M)   # flowcheck-1203: 이어하기 단계 짜기 줄은 사람에게 한 말이 아님
    t = re.sub(r"\n{3,}", "\n\n", t).strip()
    return t[-6000:]


def mine_ok(item):
    """직접 하실 것으로 남겨도 되는지. (True 남김, False 뺌)"""
    title = str(item.get("title") if isinstance(item, dict) else item or "")
    if _MINE_OK.search(title):
        return True
    if _MINE_AI.search(title):
        return False
    return True   # 애매하면 남긴다 (사람이 지우기는 쉽다)


def parse(text, summary=None):
    """마지막 답에서 보고의 날것을 꺼낸다."""
    head = summary if summary is not None else ((_lines(text, "요약") or [""])[-1])
    mine = []
    for raw in _lines(text, "내가 할 일")[:3]:
        t, _, note = raw.partition("|")
        if t.strip():
            mine.append({"title": t.strip(), "note": note.strip()})
    missed = _lines(text, "못 한 것")
    return {
        "head": head or "",
        "changes": [c for c in (parse_change(x) for x in _lines(text, "바뀐 것")[:LINES + 2]) if c],
        "evidence": _lines(text, "근거")[:LINES + 2],
        "missed": missed[-1] if missed else "",
        "mine": mine,
        "said": last_words(text),
        "has_changes_line": bool(re.search(r"^\s*바뀐 것\s*[:：]", text or "", re.M)),
        "next": _lines(text, "다음")[:2],   # next-1203 결과 화면 단추: 이 결과에 이어 맡길 만한 다음 걸음 (nextact.py)
        "has_next_line": bool(re.search(r"^\s*다음\s*[:：]", text or "", re.M)),
    }


def check(r, lv="pro"):
    """걸리는 것 목록. [(종류, 어디)]"""
    out = []
    for k in ("head", "missed"):
        if techy(r[k], lv):
            out.append(("plain", k))
    if any(techy(c["before"] + " " + c["after"], lv) for c in r["changes"]):
        out.append(("plain", "changes"))
    if any(techy(e, lv) for e in r["evidence"]):
        out.append(("plain", "evidence"))
    if not_korean(r["head"], short=True):
        out.append(("lang", "head"))
    for c in r["changes"]:
        if not_korean(c["before"] + " " + c["after"], short=True):
            out.append(("lang", "changes"))
            break
    for e in r["evidence"]:
        if not_korean(e, short=True):
            out.append(("lang", "evidence"))
            break
    if r["missed"] and not_korean(r["missed"], short=True):
        out.append(("lang", "missed"))
    if r["said"] and not_korean(r["said"]):
        out.append(("lang", "said"))
    if len(sentences(r["head"])) > HEAD_SENT or len(r["head"]) > HEAD_MAX + 40:
        out.append(("long", "head"))
    if not r["has_changes_line"] and not r["changes"]:
        out.append(("nochange", "changes"))
    return out


REWRITE = """아래는 다른 AI 가 일을 마치고 쓴 보고다. 사람에게 보이기 전에 다듬는다. 설명 없이 JSON 하나만 답한다.

지킬 것
- 모두 쉬운 한국어로 쓴다. 영어 문장은 한국어로 옮긴다. %(names)s은 그대로 둔다.
- 이 앱의 이름은 'plop'(소문자 영문)이다. '플롭'·Flop 으로 쓰지 않는다.
- 문장은 부드러운 해요체(…했어요, …예요)로 끝낸다. '~했다'·'~함'·합니다체로 끝내지 않는다.
- 확인 창에 관한 말은 '허락' 대신 '권한'·'허용'으로 쓴다(예: '허락 설정' → '권한 설정').
- head: 무엇을 해서 어떻게 됐는지 한 문장, %(head)d자 안.
- changes: 무엇이 어떻게 달라졌는지. 한 가지에 {"before": 전, "after": 후}, 각 %(side)d자 안, 최대 %(lines)d개. 알아보기만 했거나 바뀐 게 없으면 [].
- evidence: 그렇게 말할 수 있는 근거(돌려 본 시험, 읽은 자료, 확인한 화면) 최대 %(lines)d줄, 각 80자 안. 보고에 없으면 지어내지 말고 [].
- missed: 하지 못한 것 한 줄(없으면 "").
- 보고의 칸이 비어 있어도 뒤에 붙은 AI 의 말에 달라진 것·확인한 것·못 한 것이 적혀 있으면 찾아서 그 칸을 채운다. 개수·금액·날짜는 남긴다.
%(said_rule)s
%(level_rule)s
- 보고에 없는 사실을 보태지 않는다.

답 모양: {"head": "", "changes": [], "evidence": [], "missed": ""%(said_key)s}

[맡긴 일] %(title)s
<<<REPORT
%(body)s
REPORT>>>"""


def rewrite_prompt(r, title, issues, tail, lv="pro"):
    need_said = any(k == "lang" and w == "said" for k, w in issues)
    body = {"head": r["head"], "changes": r["changes"], "evidence": r["evidence"], "missed": r["missed"]}
    text = json.dumps(body, ensure_ascii=False, indent=1)
    extra = r["said"][:4000] if need_said else tail[-3000:] if not r["changes"] and tail else ""
    if extra:
        text += "\n\n[%s]\n%s" % ("AI 가 마지막에 한 말" if need_said else "결과 글의 끝부분", extra)
    hard = ""
    if lv == "easy":
        said = " ".join([r["head"], r["missed"], extra] + r["evidence"] + [c["before"] + " " + c["after"] for c in r["changes"]])
        found = hard_words(said)
        if 0 < len(found) <= 12:   # 더 많으면 통째로 영어인 글이다
            hard = " 아래 보고에서 그대로 옮기지 말고 뜻으로 풀거나 뺄 말: %s." % ", ".join(found)
    return REWRITE % {"head": HEAD_MAX, "side": SIDE_MAX, "lines": LINES, "title": title or "",
                      "names": "고유한 이름(Claude, Gemini, Mac 등)" if lv == "easy" else "코드, 명령, 파일 이름, 고유한 이름(Claude, Gemini, Mac 등)",
                      "said_rule": "- said: [AI 가 마지막에 한 말] 을 한국어로 옮겨 다듬은 글(%d자 안, 줄바꿈 유지). 문단 짜임은 그대로 둔다." % SAID_MAX if need_said else "",
                      "said_key": ', "said": ""' if need_said else "", "body": text,
                      "level_rule": RULES.get(lv, RULES["pro"]) + hard + " (said 는 이 규칙과 상관없이 한국어로만 옮긴다)"}


def _json(s):
    s = re.sub(r"^```(?:json)?\s*|\s*```$", "", str(s or "").strip())
    a, b = s.find("{"), s.rfind("}")
    if a < 0 or b <= a:
        raise ValueError("no json")
    return json.loads(s[a:b + 1])


def _apply(r, got, need_said):
    """고쳐 쓴 답을 받아들인다. 모양이 틀린 칸은 앞의 것을 그대로 둔다."""
    if isinstance(got.get("head"), str) and got["head"].strip():
        r["head"] = got["head"].strip()
    if isinstance(got.get("changes"), list):
        ch = []
        for c in got["changes"]:
            if isinstance(c, dict) and str(c.get("after") or "").strip():
                ch.append({"before": str(c.get("before") or "").strip(), "after": str(c["after"]).strip()})
            elif isinstance(c, str):
                p = parse_change(c)
                if p:
                    ch.append(p)
        r["changes"] = ch
        r["has_changes_line"] = True
    if isinstance(got.get("evidence"), list):
        r["evidence"] = [str(e).strip() for e in got["evidence"] if str(e).strip()]
    if isinstance(got.get("missed"), str):
        r["missed"] = got["missed"].strip()
    if need_said and isinstance(got.get("said"), str) and got["said"].strip():
        r["said"] = got["said"].strip()
    return r


def _finish(r, lv="pro"):
    """규칙으로 마무리: 이름 고치기, 수준에 안 맞는 것 걷어 내기, 자르기."""
    if techy(r["head"], lv) or any(techy(c["before"] + " " + c["after"], lv) for c in r["changes"]) or techy(r["missed"], lv) or any(techy(e, lv) for e in r["evidence"]):
        r["head"] = plain(r["head"], lv) or r["head"]
        r["changes"] = [{"before": plain(c["before"], lv), "after": plain(c["after"], lv) or c["after"]} for c in r["changes"]]
        r["missed"] = plain(r["missed"], lv)
        r["evidence"] = [x for x in (plain(e, lv) for e in r["evidence"]) if x]
    r["head"] = cut(fix_brand(r["head"]), HEAD_MAX) or "끝났어요."
    r["changes"] = [{"before": cut(fix_brand(c["before"]), SIDE_MAX), "after": cut(fix_brand(c["after"]), SIDE_MAX)} for c in r["changes"]][:LINES]
    r["evidence"] = [cut(fix_brand(e), 100) for e in r["evidence"]][:LINES]
    r["missed"] = cut(fix_brand(r["missed"]), 90)
    r["said"] = fix_brand(r["said"])
    if len(r["said"]) > SAID_MAX * 3:
        r["said"] = r["said"][:SAID_MAX * 3].rstrip() + "…"
    return r


def gate(text, title="", summary=None, rewrite=None, lv=None):
    """보고 하나를 거른다.
    text     : AI 의 마지막 답(끝맺는 줄 포함)
    summary  : 이미 꺼낸 요약이 있으면 그것(없으면 text 의 '요약:' 줄)
    rewrite  : fn(prompt) -> str | None. 가벼운 모델로 한 번 고쳐 쓰기. None 이면 규칙만.
    → {"v", "head", "changes", "evidence", "missed", "mine", "dropped", "said", "gate": {"issues", "fixed", "by", "ok"}}"""
    r = parse(text, summary)
    lv = lv if lv in LEVEL_IDS else level()
    if not re.search(r"^\s*요약\s*[:：]", text or "", re.M) and (broken_text(r["head"]) or broken_text(last_words(text))):
        # plain-1203: 한도·오류 글만 왔다. 고쳐 쓰는 모델을 부르지 않고 규칙으로 우리말 한 줄(영어 안내가 카드·첫 화면에 그대로 보이던 것)
        h = broken_head(r["head"] or last_words(text))
        return {"v": V, "level": lv, "head": h, "changes": [], "evidence": [], "missed": "", "mine": [], "dropped": [], "said": h,
                "broken": True, "gate": {"issues": ["broken"], "fixed": ["broken"], "by": "rule", "ok": True}}
    for k in ("head", "missed", "said"):
        r[k] = fix_brand(r[k])
    r["changes"] = [{"before": fix_brand(c["before"]), "after": fix_brand(c["after"])} for c in r["changes"]]
    r["evidence"] = [fix_brand(e) for e in r["evidence"]]
    brand = fix_brand(text) != str(text or "")
    lv = lv if lv in LEVEL_IDS else level()
    issues = check(r, lv)
    g = {"issues": sorted({"%s:%s" % i for i in issues}), "fixed": [], "by": "rule", "ok": True}
    if brand:
        g["fixed"].append("이름")
    if issues and rewrite:
        need_said = any(k == "lang" and w == "said" for k, w in issues)
        try:
            ans = rewrite(rewrite_prompt(r, title, issues, last_words(text), lv))
            if ans:
                _apply(r, _json(ans), need_said)
                g["by"] = "model"
                g["fixed"] += sorted({k for k, _ in issues})
        except Exception as e:   # 고쳐 쓰기가 안 되면 규칙으로만 마무리한다
            g["error"] = str(e)[:120]
        r["head"] = fix_brand(r["head"])
    _finish(r, lv)
    left = check(dict(r, has_changes_line=True), lv)
    if left:
        g["ok"] = False
        g["left"] = sorted({"%s:%s" % i for i in left})
    keep, dropped = [], []
    for m in r["mine"]:
        (keep if mine_ok(m) else dropped).append({"title": cut(fix_brand(m["title"]), 40), "note": cut(fix_brand(m["note"]), 160)})
    r["head"], r["missed"] = _polite(r["head"]), _polite(r["missed"])   # voice-1203
    if r.get("said"):
        r["said"] = _polite(r["said"])
    out = {"v": V, "level": lv, "head": r["head"], "changes": r["changes"], "evidence": r["evidence"], "missed": r["missed"],
           "mine": keep, "dropped": dropped, "gate": g}
    if r["said"]:
        out["said"] = r["said"]
    if r.get("has_next_line"):   # next-1203: 줄이 있으면("없음" 포함) 그대로, 없으면 키를 두지 않아 nextact 가 가벼운 모델로 채운다
        try:
            import nextact
            out["next"] = nextact.clean_next([fix_brand(x) for x in r["next"]])
        except Exception:
            out["next"] = []
        out["next_by"] = "ai"
    with oops.quiet():   # readable-1203: 더 알아둘 것(more)·보여 줄 것(show_files, 화면에는 안 나감), 사람에게 보이는 칸의 마크다운 기호 걷기
        import readable
        out.update(readable.extra(text, lv))
        readable.tidy_report(out, lv)
    if keep:   # 사람만 할 수 있는 것은 목록으로 쌓지 않고 그 결과의 '더 알아둘 것'에 보인다
        out["more"] = ["직접 하실 것: %s" % " · ".join(x for x in (m["title"], m["note"]) if x) for m in keep] + out.get("more", [])
    return out


# plain-1203: 결과 대신 한도·오류 안내 글만 온 것(영어 그대로 끝남 카드·첫 화면에 보이던 것). '요약:' 줄이 있는 제대로 된 보고는 보지 않고,
#   말 전체가 짧을 때만 본다(한도를 다루는 일의 보고 "한도에 닿으면 알림" 같은 것이 걸리지 않게)
BROKEN_EN = re.compile(r"quota (reached|exceeded)|rate.?limit(ed)? (reached|exceeded)|usage limit|limit reached|upgrade your (plan|subscription)|"
                       r"try again later|internal server error|overloaded|you've hit your|resets? in \d", re.I)
BROKEN_KO = re.compile(r"한도(에|가)?\s*(닿아|찼|다 차)|사용량(을)? 다 (써|썼)|답을 받지 못|결과를 받지 못|결과가 비어", re.I)
LIMIT_WORD = re.compile(r"quota|rate.?limit|usage limit|limit|한도|사용량", re.I)
BROKEN_HEAD = {"limit": "사용량 한도에 닿아 결과를 받지 못했어요.", "error": "AI 쪽 오류로 결과를 받지 못했어요."}


def broken_text(s, short=400):
    """말 전체가 짧은 한도·오류 안내뿐인지. 우리말 꼴은 사람이 쓴 보고에도 나올 수 있어 말 전체가 아주 짧을 때만 본다."""
    s = " ".join(str(s or "").split())
    if not s or len(s) >= short:
        return False
    return bool(BROKEN_EN.search(s)) or (len(s) < 120 and bool(BROKEN_KO.search(s)))


def broken_head(s):
    """한도·오류 글을 우리말 한 줄로 (이미 우리말 안내면 그대로)."""
    t = str(s or "")
    if t in BROKEN_HEAD.values():
        return t
    return BROKEN_HEAD["limit" if LIMIT_WORD.search(t) else "error"]


def legacy_summary(rep):
    """예전 화면·알림이 읽는 summary 한 줄(300자 안): 요약만. 못 한 것은 report.missed 에 따로 둔다
    (cardrole-1218: 이어 붙이면 결과 카드에 같은 글이 두 번 나옴. 옛 기록의 붙은 꼴은 cardrole.split_missed 가 내보낼 때 뗀다)."""
    return rep["head"][:300]


def install(store, routes, bad):
    """GET /report/level → {report_level, report_levels:[{id,label,desc}]}, POST /report/level {report_level} (설정의 '보고 수준')."""
    def r_get(h, qs):
        return {"report_level": level(), "report_levels": levels()}

    def r_set(h, qs):
        d = h.body()
        v = d.get("report_level", d.get("level"))
        if v not in LEVEL_IDS:
            raise bad(400, "report_level 은 %s 가운데 하나예요." % ", ".join(LEVEL_IDS))
        config.save({"report_level": v})
        store.changed()
        return dict(r_get(h, qs), ok=True)

    routes += [(r"/report/level", "GET", r_get), (r"/report/level", "POST", r_set)]
