# -*- coding: utf-8 -*-
"""예약과 반복 (v1.13). "내일 아침 8시에 …", "매주 월요일마다 …"처럼 때를 정해 맡긴다.

따로 붙는 조각이다. 서버는 켜질 때 `schedule.install(...)` 한 줄만 부르고, 나머지는 여기서 한다:
- 받은 글에서 때를 읽어(when.py) 예약으로 적어 두고, 대화에 무엇을 언제 하기로 했는지 바로 답한다.
- 때가 되면 그 글을 보통 부탁처럼 플롭에 넣는다(worker.capture). 그래서 AI 고르기, 허락 카드, 한도 기다리기가 똑같이 적용된다.
  예약이라고 해서 허락을 건너뛰지 않는다.
- "~라고 알려 줘"는 AI 를 쓰지 않는 알림이다. 때가 되면 플롭이 메신저로 한 줄 보낸다.
- 예약을 보고(예약 목록), 지우고(3번 예약 취소), 멈추고, 지금 돌리는 말을 알아듣는다. AI 없이 답한다.
- Mac 이 꺼져 있어 때를 놓쳤으면: 2시간 안이면 늦게라도 하고, 더 지났으면 한 번짜리는 "지금 할까요?"를 묻고 되풀이는 다음 차례로 넘어간다.
- 앞 차례의 일이 아직 안 끝났으면 이번 차례는 건너뛴다(쌓이지 않게).

저장: 자료 파일의 sched 표 (이 파일이 만든다). 화면에는 state.schedule 로 나간다. 주소는 GET/POST /schedule.
플롭이 스스로 보내는 말(알림, 예약한 물음의 답, 하루 정리)은 메신저의 "플롭"이 보낸다. 화면과 앱이 이미 알림을 띄우는 길이다.
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json, re, sys, threading, time
from datetime import datetime, timedelta

import config
import plain
import rules
import when

AGENT = "plop"            # 메신저에서 플롭 스스로를 가리키는 이름
MAX_ON = 50               # 켜 둘 수 있는 예약 수
MAX_TEXT = 2000
LATE_OK = 2 * 3600        # 이만큼까지는 늦어도 그대로 한다
ASK_TTL = 7 * 86400       # 놓친 예약을 "지금 할까요?"로 물어 두는 시간
KEEP_DAYS = 14            # 끝난·지운 예약을 표에 남겨 두는 날 수


# auto2-1211(380·381) 자동화 예시 꾸러미: 고르면 말로 만들기 칸에 채워 넣는다(그대로 고쳐 써도 됨)
TEMPLATES = [
    {"group": "개인", "items": [
        {"label": "아침 브리핑", "text": "매일 아침 8시에 오늘 일정·날씨·밀린 할 일 정리해 줘"},
        {"label": "메일 요약", "text": "평일 오후 5시에 오늘 온 메일 중 답해야 할 것만 추려 줘"},
        {"label": "답 밀린 것", "text": "매일 저녁 9시에 내가 답을 안 한 메시지·카드 모아 줘"},
        {"label": "주간 돌아보기", "text": "매주 일요일 저녁 8시에 이번 주 한 일과 다음 주 할 일 정리해 줘"},
        {"label": "회의 준비", "text": "매주 월요일 아침 8시에 이번 주 회의마다 준비할 것 정리해 줘"},
        {"label": "구독·결제 점검", "text": "매월 1일 아침 9시에 이번 달 나갈 구독·결제 정리해 줘"}]},
    {"group": "코딩", "items": [
        {"label": "실패한 시험 보기", "text": "평일 아침 9시에 깨진 시험·빌드가 있으면 까닭 찾아 고쳐 줘"},
        {"label": "의존성 점검", "text": "매주 월요일 오전 10시에 의존성 업데이트와 보안 경고 정리해 줘"},
        {"label": "PR 정리", "text": "평일 오후 4시에 열린 PR 중 내 답이 필요한 것 모아 줘"},
        {"label": "할 일 주석", "text": "매주 금요일 오후 3시에 TODO 주석 모아 정리해 줘"},
        {"label": "변경 기록", "text": "매주 금요일 오후 5시에 이번 주 바뀐 것을 변경 기록으로 써 줘"},
        {"label": "문서 맞추기", "text": "매주 수요일 오후 2시에 코드와 어긋난 문서를 찾아 고쳐 줘"}]},
    {"group": "운영", "items": [
        {"label": "서버 살피기", "text": "매시간 서버가 살아 있는지 보고 이상하면 알려 줘"},
        {"label": "오류 기록 요약", "text": "매일 아침 7시에 밤사이 오류 기록을 요약해 줘"},
        {"label": "디스크·백업", "text": "매주 월요일 아침 6시에 디스크 여유와 백업 상태 확인해 줘"},
        {"label": "사용량 보고", "text": "매월 1일 아침 9시에 지난달 사용량·비용 정리해 줘"},
        {"label": "인증서 만료", "text": "매주 월요일 아침 9시에 곧 끝나는 인증서·도메인 있으면 알려 줘"},
        {"label": "느린 곳 찾기", "text": "매주 목요일 아침 10시에 느려진 페이지·요청 찾아 정리해 줘"}]},
    {"group": "계획·지원", "items": [
        {"label": "릴리스 준비", "text": "매주 목요일 오후 3시에 다음 출시에 들어갈 것과 막힌 것 정리해 줘"},
        {"label": "문의 정리", "text": "평일 오전 11시에 들어온 문의를 종류별로 묶고 답 초안 써 줘"},
        {"label": "피드백 모으기", "text": "매주 금요일 오후 4시에 이번 주 받은 피드백 모아 정리해 줘"},
        {"label": "목표 점검", "text": "매월 말일 오후 5시에 이번 달 목표 진행 정리해 줘"},
        {"label": "다음 주 계획", "text": "매주 금요일 오후 6시에 다음 주 계획 초안 써 줘"},
        {"label": "기한 알림", "text": "매일 아침 8시 30분에 사흘 안에 끝나는 마감 알려 줘"}]},
]
SCH = None   # auto2-1211: install 이 채움

SCHEMA = """
CREATE TABLE IF NOT EXISTS sched(
  id INTEGER PRIMARY KEY AUTOINCREMENT, text TEXT, att TEXT, want TEXT, kind TEXT DEFAULT 'run',
  rule TEXT, say TEXT, next REAL, status TEXT DEFAULT 'on', src TEXT, created REAL,
  last REAL, last_note TEXT, last_ref TEXT, runs INTEGER DEFAULT 0, updated REAL);
CREATE INDEX IF NOT EXISTS sched_next ON sched(status, next);
"""

# ---- 알아듣는 말 (줄 전체가 맞을 때만. "식당 예약 취소 방법 알려 줘" 같은 부탁을 가로채지 않게)
_END = r"[\s.!~?？요]*$"
_C_LIST = re.compile(r"^예약(한|된)?\s*(거|것|일|목록|현황)?\s*(이|은|는|들)?\s*((뭐|뭐가|뭐뭐|어떤\s*게)\s*)?(있어|있지|있나|있니|보여\s*줘|보여\s*주세요|알려\s*줘|알려\s*주세요|확인|목록)?" + _END)
_DROP = r"(취소|지워|삭제|없애|빼)\s*(해|해서)?\s*(줘|주세요|줄래)?"
_C_CANCEL_N = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|을|를)?\s*" + _DROP + _END + r"|^예약\s*(\d{1,6})\s*번?\s*(?:은|는|을|를)?\s*" + _DROP + _END)
_C_CANCEL_ALL = re.compile(r"^예약\s*(다|모두|전부|싹)\s*" + _DROP + _END)
_C_CANCEL = re.compile(r"^(방금\s*)?예약\s*(한\s*(거|것)\s*)?" + _DROP + _END)
_C_PAUSE = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|을|를)?\s*(잠깐\s*)?(멈춰|쉬어|꺼|중지해|일시\s*정지해?)\s*(줘|주세요|둬|놔)?" + _END)
_C_RESUME = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|을|를)?\s*(다시\s*)?(켜|시작해|이어|이어서\s*해|살려)\s*(줘|주세요|둬|놔)?" + _END)
_C_RUN = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|을|를)?\s*지금\s*(바로\s*)?(해|돌려|실행해|시작해)\s*(줘|주세요)?" + _END)
# 알림: "열쇠 반납하라고 알려 줘", "회의 알림 줘", "깨워 줘"
_REMIND = [
    (re.compile(r"^(.{1,200}?)\s*(하라고|으라고|이라고|라고|다고|자고)\s*(?:나한테\s*|나에게\s*)?(?:알려|말해|얘기해|알림|깨워)\s*(?:줘|주세요|줄래)" + _END), None),
    (re.compile(r"^(.{1,200}?)\s*(?:알림|알람)\s*(?:해|보내|울려|맞춰)?\s*(?:줘|주세요|줄래)" + _END), None),
    (re.compile(r"^(?:나\s*)?(?:좀\s*)?깨워\s*(?:줘|주세요|줄래)" + _END), "일어날 시간이에요"),
]


_I_VERB = re.compile(r"(?:붙|끓|줄|먹|높|녹|섞|들|모|움직)$")          # "붙이라고"는 움직임, "쉬는 날이라고"는 이름
_VERB = re.compile(r"[가오자사보주내기시나치리우쓰끄켜르지추구꾸]$")      # "꺼내라고"는 움직임, "회의라고"는 이름


def _told(said, tail):
    """"약 먹으라고"의 알릴 말은 "약 먹기", "회의 있다고"는 "회의 있다", "쉬는 날이라고"는 "쉬는 날"."""
    if tail == "으라고" or (tail == "라고" and _VERB.search(said)):
        return said + "기"
    if tail == "이라고" and _I_VERB.search(said):
        return said + "이기"
    return said + {"다고": "다", "자고": "자"}.get(tail, "")


def _remind_text(rest):
    """알림이면 알릴 말, 아니면 None."""
    for pat, fixed in _REMIND:
        m = pat.match(rest.strip())
        if m:
            return fixed or (_told(*m.groups()) if len(m.groups()) > 1 else m.group(1)).strip(" ,.")
    return None


def _actionable(rest):
    """때를 뗀 나머지가 혼자서도 부탁으로 서는가 ("내일 9시에 회의 있어"는 예약이 아니다)."""
    return rules.kind(rest) == "task" or bool(rules._TELL.search(rest))


def _obj(word):
    """낱말 뒤에 을/를을 붙인다 (따옴표·괄호는 건너뛰고 마지막 글자의 받침을 본다)."""
    core = word.rstrip("\"')] .!?~")
    ch = core[-1:] or " "
    if "가" <= ch <= "힣":
        return word + ("을" if (ord(ch) - 0xAC00) % 28 else "를")
    return word + ("을" if ch in "013678LMNRlmnr" else "를")


def _is(word):
    """"8시" → "8시예요", "30분" → "30분이에요"."""
    ch = word[-1:] or " "
    return word + ("이에요" if "가" <= ch <= "힣" and (ord(ch) - 0xAC00) % 28 else "예요")


def _event(r):
    """일정(keep.py 가 적은, 사람이 몸으로 가는 약속)이면 {"title", "day", "time"}, 예약이면 None."""
    return (json.loads(r["rule"] or "{}") or {}).get("event")


def _iso(ts):
    return datetime.fromtimestamp(ts).strftime("%Y-%m-%dT%H:%M")


# ---- 대화 AI 가 쓰는 `[예약]` 줄 (worker._talk_split → Scheduler.book)
_B_NUM = r"^(?:예약\s*|일정\s*)?(\d{1,6})\s*번\s*(?:예약|일정)?\s*"
_B_DO = re.compile(_B_NUM + r"(취소|삭제|지우기|멈추기|멈춤|끄기|다시\s*켜기|켜기|지금\s*하기)[\s.]*$")
_B_ACT = {"취소": "cancel", "삭제": "cancel", "지우기": "cancel", "멈추기": "pause", "멈춤": "pause", "끄기": "pause", "켜기": "resume", "다시켜기": "resume", "지금하기": "run"}
_B_EDIT = re.compile(_B_NUM + r"\|\s*(.+)$")
_B_TELL = re.compile(r"^알림\s*[:：]\s*(.+)$")
_B_ASK = re.compile(r"(?:줘|줘요|주세요)[\s.!]*$")
_B_SAME = re.compile(r"^(?:그대로|같은\s*(?:때|시각|시간)|기존(?:\s*(?:때|시각|시간))?|-)$")
_B_DAYS = re.compile(r"(?<![가-힣])([월화수목금토일])(?:요일)?((?:\s*[·,/]\s*[월화수목금토일](?:요일)?(?![가-힣]))+)")
_B_MD = re.compile(r"(?<![\d/])(\d{1,2})/(\d{1,2})(?![\d/])")
_B_DAY = re.compile(r"\d\s*일|\d[-/]\d|요일|오늘|내일|모레|글피|다음|이번")


def _phrase(at):
    """AI 가 적은 때를 when 이 읽는 꼴로: "매주 월·수·금 8시" → "매주 월수금 8시", "12/24 9:00" → "12월 24일 9:00"."""
    at = _B_DAYS.sub(lambda m: m.group(1) + "".join(re.findall(r"[월화수목금토일]", m.group(2).replace("요일", ""))) + "요일", " ".join(at.split()))
    return _B_MD.sub(r"\1월 \2일", at)


_TIMED = re.compile(r"\d+\s*(?:시|분|일|월|주|개월|년|초)|매[일주달월년번]|매시간|마다|내일|모레|글피|오늘|이따|나중|다음\s*[주달날]|주말|평일|월말|월초|연말|[월화수목금토일]요일|"
                    r"아침|점심|저녁|새벽|밤|오전|오후|정오|자정|전날|당일|날(?!씨)|(?<!어)때|(?:되|지나|끝나|시작하|열리|오)면|예약|일정|알림|깨워|챙겨|"
                    r"every|daily|weekly|monthly|tomorrow|tonight|later|remind|when|schedule|\bat\s+\d|\bin\s+\d", re.I)


def asks_time(said):
    """사용자가 한 말에 때나 예약 얘기가 있는가. 링크나 웹처럼 남이 쓴 글을 읽은 차례에 그 글이 시켜서 생긴 예약을 가려내는 데 쓴다."""
    return bool(_TIMED.search(str(said or "")))


# ---- sched2-1211(477·479·480·483·486·487·488·491·499) 예약 더 다듬기
import os
import calendar, plistlib, subprocess
import keep
ASK_SKIP = int(os.environ.get("PLOP_SCHED_ASK_SKIP") or 1800)   # 사람 없이 도는 차례가 물음에 이만큼 답을 못 받으면 그 차례를 건너뜀
QUIET_TAIL = "\n(앞 차례와 견주어 달라진 것이 없으면 결과 첫 줄을 '변화 없음' 한 마디로만 적어 주세요.)"
_P_TIMES = re.compile(r"[\s,]*(?:총\s*)?(\d{1,3}|%s)\s*번(?:만|까지만)\s*" % when._KN)
_P_UNTIL = re.compile(r"[\s,]*((?:\d{1,2}\s*월\s*)?\d{1,2}\s*일|이번\s*주|이번\s*달|다음\s*주|다음\s*달|올해|연말)\s*까지(?:만)?\s*")
_P_FOR = re.compile(r"[\s,]*(\d{1,3}|%s)\s*(일|주|달|개월)\s*동안(?:만)?\s*" % when._KN)
_P_QUIET = re.compile(r"(?:달라진|바뀐|변한)\s*(?:게|것이|거|점이|것)?\s*없으면\s*(?:조용히|알리지\s*말고|알림\s*없이|알리지\s*마)")
_P_CK_FILE = re.compile(r"((?:~|/)[^\s,]+)\s*(?:파일|폴더)?\s*(?:이|가)?\s*(?:바뀌면|바뀌었으면|달라지면|달라졌으면)")
_P_CK_URL = re.compile(r"(https?://[^\s,]+)\s*(?:페이지|주소)?\s*(?:이|가)?\s*(?:바뀌면|바뀌었으면|달라지면|달라졌으면)")
_P_CK_MAIL = re.compile(r"새\s*메일(?:이)?\s*(?:오면|왔으면|있으면)")
_P_PROJ = re.compile(r"(?:^|\s)([^\s,]{1,30})\s*프로젝트(?:에서|에|로)\s")
_C_WHY = re.compile(r"^(?:예약\s*)?(\d{1,6})\s*번\s*(?:예약\s*)?(?:은|는|이|가)?\s*왜\s*(?:안\s*(?:돌아|돌았|해|했|돼|됐|되|와)|멈췄|건너뛰었|건너뛰)")
LAUNCH_DIR = os.environ.get("PLOP_LAUNCH_DIR") or os.path.expanduser("~/Library/LaunchAgents")


def _mac_names():
    """(plop 이 붙인 launchd 이름의 앞머리들, 멈추면 plop 에 닿지 못해 지키는 것들)"""
    own = config.launch_labels()
    return ("app.plop.",) + tuple(x + "." for x in own), own + tuple(x + ".tunnel" for x in own)


def _launchctl(args):
    return subprocess.run(["/bin/launchctl"] + list(args), capture_output=True, text=True, timeout=10)


LAUNCHCTL = _launchctl   # 시험이 바꿔 끼움


@oops.give(0, TypeError, ValueError)
def _int0(v):
    return int(v)


def _cut(t, m):
    return " ".join((t[:m.start()] + " " + t[m.end():]).split())


def _until_of(w, now):
    w = " ".join(w.split())
    end = lambda d: datetime(d.year, d.month, d.day, 23, 59)
    if w.endswith("주"):
        return end(now + timedelta(days=(6 if w.startswith("이번") else 13) - now.weekday()))
    if w.endswith("달"):
        y, mo = now.year, now.month
        if w.startswith("다음"):
            y, mo = (y + 1, 1) if mo == 12 else (y, mo + 1)
        return datetime(y, mo, calendar.monthrange(y, mo)[1], 23, 59)
    if w in ("올해", "연말"):
        return datetime(now.year, 12, 31, 23, 59)
    m = re.match(r"(?:(\d{1,2})\s*월\s*)?(\d{1,2})\s*일", w)
    if not m:
        return None
    d = int(m.group(2))
    tries = [(now.year, int(m.group(1))), (now.year + 1, int(m.group(1)))] if m.group(1) else \
        [(now.year, now.month), (now.year + 1, 1) if now.month == 12 else (now.year, now.month + 1)]
    for y, mo in tries:
        try:
            c = datetime(y, mo, d, 23, 59)
        except ValueError:
            return None
        if c > now:
            return c
    return None


def read_until(v, now):
    """언제까지 → 그날 끝의 epoch. 숫자, 2026-12-31, "12월 31일까지", "이번 달까지", "다음 주 금요일". 못 읽으면 None."""
    if isinstance(v, (int, float)) and not isinstance(v, bool):
        return float(v)
    w = re.sub(r"\s*전?까지만?\s*$", "", str(v or "").strip()[:100])
    try:
        d = datetime.strptime(w, "%Y-%m-%d")
    except ValueError:
        d = _until_of(w, now) or (when.read(w, now) or {}).get("next") if w else None
    return d.replace(hour=23, minute=59, second=59, microsecond=0).timestamp() if d else None


def _ieyo(w):   # fix3-1211 받침 따라 이에요/예요
    c = (w or " ")[-1]
    if "가" <= c <= "힣":
        return w + ("이에요" if (ord(c) - 0xAC00) % 28 else "예요")
    return w + " 이에요"

@oops.give(dict, ValueError)
def _ck(r):
    return json.loads(r.get("checks") or "null") or {}


def _unchanged(s):
    s = (s or "").strip().lstrip("#*-> ").split("\n")[0].strip()
    return bool(re.match(r"^(변화\s*없음|달라진\s*(것|게|점)\s*(이\s*)?없|바뀐\s*(것|게|점)\s*(이\s*)?없)", s))


def _mac_what(prog):
    args = [a for a in (prog or []) if isinstance(a, str) and a and not a.startswith("-")]
    tail = [a for a in args if "/" in a]
    return os.path.basename((tail or args or [""])[-1])


def _cal_say(cal):
    out = []
    for c in (cal if isinstance(cal, list) else [cal]):
        if not isinstance(c, dict):
            continue
        at = "%02d:%02d" % (int(c.get("Hour", 0)), int(c.get("Minute", 0)))
        if "Weekday" in c:
            rule = {"type": "weekly", "days": [(int(c["Weekday"]) - 1) % 7], "at": at}
        elif "Day" in c:
            rule = {"type": "monthly", "day": int(c["Day"]), "at": at}
        elif "Hour" in c:
            rule = {"type": "daily", "at": at}
        else:
            out.append("매시 %d분" % int(c.get("Minute", 0)))
            continue
        out.append(when.say_rule(rule))
    return ", ".join(out)


def mac_list():
    """491 이 Mac 에 걸린 plop 쪽 정기 작업(launchd) 목록."""
    loaded = {}
    with oops.quiet():
        for ln in (LAUNCHCTL(["list"]).stdout or "").splitlines()[1:]:
            p = ln.split("\t")
            if len(p) == 3:
                loaded[p[2]] = p[0]
    items = []
    prefix, keep = _mac_names()
    names = sorted(os.listdir(LAUNCH_DIR)) if os.path.isdir(LAUNCH_DIR) else []
    for f in names:
        if not (f.endswith(".plist") and f.startswith(prefix)):
            continue
        try:
            with open(os.path.join(LAUNCH_DIR, f), "rb") as fh:
                pl = plistlib.load(fh)
        except Exception:
            continue
        label = pl.get("Label") or f[:-6]
        d = {"label": label, "file": f, "what": _mac_what(pl.get("ProgramArguments") or [pl.get("Program") or ""]),
             "on": label in loaded, "keep": label in keep}
        if pl.get("StartInterval"):
            d["every_min"] = max(1, int(pl["StartInterval"]) // 60)
            d["say"] = when.say_rule({"type": "every", "min": d["every_min"]})
        if pl.get("StartCalendarInterval"):
            d["say"] = _cal_say(pl["StartCalendarInterval"])
        if pl.get("KeepAlive"):
            d["always"] = True
            d.setdefault("say", "늘 켜 둠")
        if loaded.get(label) not in (None, "-", ""):
            d["running"] = True
        items.append(d)
    return items


def mac_act(label, action):
    """491 멈추기(다시 켜도 안 돎)·다시 켜기. plop 자신·바깥 길은 막는다."""
    if action not in ("pause", "resume"):
        raise ValueError("pause 나 resume 만 돼요.")
    it = next((x for x in mac_list() if x["label"] == label), None)
    if not it:
        raise LookupError("그 작업은 없어요.")
    if it["keep"]:
        raise PermissionError("plop 이 쓰는 것이라 여기서 멈출 수 없어요.")
    dom = "gui/%d" % os.getuid()
    if action == "pause":
        LAUNCHCTL(["disable", "%s/%s" % (dom, label)])
        r = LAUNCHCTL(["bootout", "%s/%s" % (dom, label)])
    else:
        LAUNCHCTL(["enable", "%s/%s" % (dom, label)])
        r = LAUNCHCTL(["bootstrap", dom, os.path.join(LAUNCH_DIR, it["file"])])
    ok = r.returncode == 0 or (action == "pause" and not it["on"]) or (action == "resume" and it["on"])
    return {"ok": bool(ok), "say": ("%s 을 멈췄어요." if action == "pause" else "%s 을 다시 켰어요.") % it["what"] if ok
            else "바꾸지 못했어요: " + ((r.stderr or "").strip()[:120] or "까닭을 알 수 없어요")}


class Scheduler:
    def __init__(self, store, worker, tick=20, now=datetime.now):
        self.store, self.worker, self.tick, self.now = store, worker, tick, now
        self.capture = worker.capture       # install 이 바꿔 끼우기 전의 원래 것
        self.extra = {}                     # 다른 조각이 붙이는 종류: kind → fire(row, late) → (적어 둘 말, 참고)
        self.commands = []                  # 다른 조각이 붙이는 말: fn(text) → 답할 글 또는 None
        self.watch = {}                     # 답을 기다리는 예약한 물음: 대화 번호 → (예약 번호, 글)
        self.lock = threading.RLock()
        with store.lock:
            store.db.executescript(SCHEMA)
            for col, typ in (("thread", "INTEGER"), ("until", "REAL"), ("checks", "TEXT"),
                             ("quiet", "INTEGER"), ("project", "TEXT")):   # sched2-1211   # auto2-1211(376): 이 줄 이어 하기·언제까지
                with suppress(Exception):
                    store.db.execute("ALTER TABLE sched ADD COLUMN %s %s" % (col, typ))
        with oops.quiet():   # merge1-1211 언제까지·같은 줄의 원본은 workmore kv(sched_more:<id>) 하나. 옛 칸 값은 옮기고 비움
            for r in store.q("SELECT id, thread, until FROM sched WHERE thread IS NOT NULL OR until IS NOT NULL"):
                mo = self._more(r["id"])
                patch = {}
                if r["until"] and not mo.get("until"):
                    patch["until"] = float(r["until"])
                if r["thread"] and not mo.get("thread"):
                    patch["thread"] = int(r["thread"])
                if patch:
                    self._more(r["id"], patch)
                store.x("UPDATE sched SET thread=NULL, until=NULL WHERE id=?", (r["id"],))

    # ------------------------------------------------------------ 저장
    def row(self, sid):
        r = self.store.q("SELECT * FROM sched WHERE id=?", (int(sid),))
        return dict(r[0]) if r else None

    def rows(self, where="status IN ('on','paused')", args=()):
        return [dict(r) for r in self.store.q("SELECT * FROM sched WHERE %s ORDER BY (next IS NULL), next, id" % where, args)]

    def public(self, r):
        now = self.now()
        rule = json.loads(r["rule"] or "{}")
        d = {"id": r["id"], "text": r["text"], "title": rules.tidy(r["text"]), "kind": r["kind"], "say": r["say"],
             "repeat": rule.get("type") != "once", "status": r["status"], "runs": r["runs"] or 0,
             "rule": {k: rule[k] for k in ("type", "at", "days", "day", "min", "every", "nth", "wd", "win", "tz") if k in rule}}   # 화면이 때를 고칠 때 씀
        if rule.get("event"):   # 일정(keep.py): 알릴 때(next)와 따로, 달력에 보일 날·시각 {"title", "day", "time"}
            d["event"] = rule["event"]
            d["title"] = rule["event"]["title"]
        if r["next"] and r["status"] in ("on", "paused"):
            d["next"] = _iso(r["next"])
            d["next_say"] = when.say_time(datetime.fromtimestamp(r["next"]), now)
        if r["last"]:
            d["last"] = {"at": _iso(r["last"])}
            if r["last_note"]:
                d["last"]["note"] = r["last_note"]
        if config.who(r["want"]):
            d["engine"] = config.who(r["want"])
        if self._th(r):   # auto2-1211(376) · merge1-1211 원본은 workmore kv
            d["thread"] = self._th(r)
        if self._u(r):
            d["until"] = _iso(self._u(r))
            d["until_say"] = when.say_time(datetime.fromtimestamp(self._u(r)), now) + "까지"
        if _ck(r):   # sched2-1211
            d["checks"] = _ck(r)
        if r.get("quiet"):
            d["quiet"] = True
        d["project"] = r.get("project") or None
        with oops.quiet():   # use2-1211(409) 건강·한 번에 드는 양
            d.update(self.cost_of(r["id"]))
        if r.get("last_note") and "건너" in r["last_note"]:
            d["skipped"] = r["last_note"]
        return d

    def listing(self):
        return [self.public(r) for r in self.rows()]

    def add(self, text, rule, nxt, say, kind="run", src="hub", want=None, att=""):
        """예약 하나를 적는다. 돌려주는 것: 적힌 줄(dict). 너무 많으면 ValueError."""
        text = " ".join(str(text).split())[:MAX_TEXT]
        if len(text) < 2:
            raise ValueError("무엇을 할지가 비어 있어요.")
        if rule.get("type") != "once" and not when.next_after(rule, self.now()):
            raise ValueError("되풀이할 때를 알 수 없어요.")
        with self.lock:
            if self.store.q("SELECT COUNT(*) c FROM sched WHERE status IN ('on','paused')")[0]["c"] >= MAX_ON:
                raise ValueError("예약이 %d개로 가득 찼어요. 안 쓰는 것을 지운 뒤 다시 해 주세요." % MAX_ON)
            now = time.time()
            sid = self.store.x("INSERT INTO sched(text,att,want,kind,rule,say,next,status,src,created,updated) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
                               (text, att or "", want, kind, json.dumps(rule, ensure_ascii=False), say, nxt.timestamp(), "on", src, now, now))
        self.store.changed()
        return self.row(sid)

    def bind(self, sid, thread=..., until=...):
        """auto2-1211(376) 예약을 줄에 잇기(그 줄에 이어 붙음)·언제까지. None 이면 뗌."""
        patch = {}   # merge1-1211 원본은 workmore kv 하나
        if thread is not ...:
            patch["thread"] = int(thread) if thread else None
        if until is not ...:
            patch["until"] = float(until) if until else None
        if patch:
            self._more(sid, patch)
            self.store.x("UPDATE sched SET thread=NULL, until=NULL, updated=? WHERE id=?", (time.time(), int(sid)))
        self.store.changed()
        return self.row(sid)

    def set_status(self, sid, status, note=None):
        r = self.row(sid)
        if not r:
            return None
        nxt = r["next"]
        if status == "on" and r["status"] in ("paused", "cancelled"):   # 다시 켤 때: 지나간 차례는 건너뛰고 다음 차례부터
            rule = json.loads(r["rule"] or "{}")
            if rule.get("type") != "once" and (not nxt or nxt <= time.time()):
                n = when.next_after(rule, self.now())
                nxt = n.timestamp() if n else None
        self.store.x("UPDATE sched SET status=?, next=?, last_note=COALESCE(?, last_note), updated=? WHERE id=?", (status, nxt, note, time.time(), int(sid)))
        self.store.changed()
        return self.row(sid)

    # ------------------------------------------------------------ 받은 글에서 예약 읽기
    def read_line(self, line, lenient=False):
        """한 줄이 예약이면 {"text","rule","next","say","kind"}, 아니면 None."""
        if rules.is_mine(line) or rules.is_feedback(line):
            return None      # "내일 3시에 병원 가야 해"는 일정(keep.py), 플롭에 대한 의견은 피드백
        line = rules._num_date(line)   # "12/26 15:00에"
        hit, ext = None, {}
        bare, got = self._extras(line)   # sched2-1211(477·479·480·483)
        if got:
            hit = when.find(bare, self.now())
            if hit and hit["rule"].get("type") == "once" and (got.get("until") or got.get("max_runs")):
                hit = None   # 한 번짜리에 '언제까지·몇 번'은 뜻이 없으니 원래 글로
            ext = got if hit else {}
        if not hit:
            hit = when.find(line, self.now())
        if not hit:
            return None
        rest = hit["rest"]
        remind = _remind_text(rest)
        if not (remind or hit.get("lenient") or lenient or _actionable(rest)):
            return None
        return {"text": remind or rest, "rule": hit["rule"], "next": hit["next"], "say": hit["say"], "kind": "remind" if remind else "run", "ext": ext}

    def handle(self, text, src="hub", want=None, att=""):
        """받은 글을 먼저 본다. 예약 말(목록·취소…)이거나 때가 붙은 부탁이면 처리하고
        {"say": 답할 글, "schedule": [새로 적은 예약], "rest": 예약이 아닌 나머지 글} 을, 아무것도 아니면 None 을 돌려준다."""
        lines = [x.strip() for x in re.split(r"\n|;", str(text)) if len(x.strip()) > 1]
        if len(lines) == 1:
            say = self.command(lines[0])
            if say is not None:
                return {"say": say, "schedule": [], "rest": ""}
        made, rest, errors = [], [], []
        for line in lines:
            hit = self.read_line(line) if len(line) <= MAX_TEXT else None
            if not hit:
                rest.append(line)
                continue
            try:
                row = self.add(hit["text"], hit["rule"], hit["next"], hit["say"], hit["kind"], src, want, att if len(lines) == 1 else "")
                if hit.get("ext"):   # sched2-1211
                    row = self.extend(row["id"], **hit["ext"])
                made.append(row)
            except ValueError as e:
                errors.append(str(e))
        if not made and not errors:
            return None
        says = [self._made_text(r) for r in made] + errors
        if made:
            says.append("바꾸거나 지우려면 \"예약 목록\", \"%d번 예약 취소\"라고 하면 돼요." % made[-1]["id"])
        return {"say": "\n".join(says), "schedule": [self.public(r) for r in made], "rest": "\n".join(rest)}

    # ------------------------------------------------------------ 대화 AI 가 맡긴 예약
    def book(self, line, said="", src="hub", want=None, att="", thread=None):
        """대화 AI 가 쓴 `[예약]` 한 줄을 처리한다 → 답할 글. 알아듣지 못하면 None(부르는 쪽이 일로 맡긴다).
        "언제 | 할 일", "언제 | 알림: 알릴 말", "3번 취소"(멈추기·다시 켜기·지금 하기), "3번 | 새 때 | 새 할 일"(할 일은 바뀔 때만).
        said: 이 예약 하나만 부탁한 말이면 그 말. AI 가 적은 때를 못 읽으면 여기서 다시 찾는다."""
        line = " ".join(str(line).split())
        m = _B_DO.match(line)
        if m:
            return self._do(int(m.group(1)), _B_ACT["".join(m.group(2).split())])
        m = _B_EDIT.match(line)
        if m:
            r = self.row(int(m.group(1)))
            if not r or r["status"] not in ("on", "paused"):
                return None
            at, bar, what = (x.strip() for x in m.group(2).partition("|"))
            if not bar:
                at, what = self._one_cell(r, at)
            elif _B_SAME.match(at):
                at = ""
            tell = _B_TELL.match(what)
            kind = "remind" if tell else "run" if r["kind"] == "remind" and not _event(r) and _B_ASK.search(what) else None
            try:
                return "예약을 바꿨어요. " + self._line(self.change(r, _phrase(at), tell.group(1) if tell else what, kind))
            except ValueError as e:
                sys.stderr.write("[plop] schedule change: %s\n" % e)
                return None
        at, bar, what = (x.strip() for x in line.partition("|"))
        hit = None
        if bar and what:
            hit = self.read_when(_phrase(at), what)
            if hit:
                tell = _B_TELL.match(what)
                hit.update(text=tell.group(1) if tell else what, kind="remind" if tell else "run")
        hit = hit or self.read_line("%s에 %s" % (at, what) if bar else line, lenient=True) or (self.read_line(said, lenient=True) if said else None)
        if not hit:
            return None
        try:
            row = self.add(hit["text"], hit["rule"], hit["next"], hit["say"], hit["kind"], src, want, att)
        except ValueError as e:
            return str(e)
        if hit.get("ext"):
            row = self.extend(row["id"], **hit["ext"])
        if thread and hit["kind"] != "remind":   # 스레드에서 맡긴 것은 그 스레드에 이어 붙는다
            row = self.bind(row["id"], thread=thread)
        return self._made_text(row)

    def read_when(self, at, what=""):
        """때 칸("매일 아침 8시, 10번만")과 할 일 글 → {"rule", "next", "say", "ext"} 또는 None."""
        bare, ext = self._extras(at)
        got = when.read(bare, self.now())
        if not got:
            return None
        if got["rule"].get("type") == "once":   # 한 번짜리에 '언제까지·몇 번'은 뜻이 없다
            ext = {}
        ext.update(self._stays(what))
        return dict(got, ext=ext)

    def _stays(self, what):
        """할 일 글에 남겨 두는 말(조용히·바뀌면·프로젝트)이 뜻하는 칸."""
        return {k: v for k, v in self._extras(what)[1].items() if k in ("quiet", "checks", "project")}

    def _one_cell(self, r, cell):
        """"3번 | …" 에 한 칸만 적혔다. "매일 오전 7시"면 때, "부산 날씨 알려 줘"면 할 일, "매일 오전 7시 부산 날씨 알려 줘"면 둘 다 → (때, 할 일)."""
        at = _phrase(cell)
        if _B_TELL.match(cell):
            return "", cell
        if _event(r):
            return (at, "") if keep.read(at, self.now()) or _TIMED.search(cell) else ("", cell)
        if when.read(at, self.now()):
            return at, ""
        hit = when.find(at, self.now())
        if hit and hit["rest"] != at and at.endswith(hit["rest"]) and _actionable(hit["rest"]):
            return at[:-len(hit["rest"])].strip(), hit["rest"]
        return ("", cell) if _actionable(cell) or not _TIMED.search(cell) else (at, "")

    def change(self, r, at="", text="", kind=None):
        """예약의 때와 할 일을 바꾼다. 빈 칸은 그대로 둔다 → 바뀐 줄. 때를 알아듣지 못하면 ValueError."""
        new, rule, nxt, say, ev, ext = r["text"], r["rule"], r["next"], r["say"], _event(r), {}
        kind = kind if kind and r["kind"] in ("run", "remind") else r["kind"]
        if ev:   # 일정은 날·시각·이름이 함께 바뀐다
            day = keep.read(at, self.now()) if at else None
            if day:   # "오후 3시"면 날은 그대로, "28일"이면 시각은 그대로
                day = {"day": day["day"] if _B_DAY.search(at) else ev["day"], "time": day["time"] or ev.get("time"), "exact": ev.get("exact")}
            if at and not (day and keep.remind_at(day, self.now())):
                raise ValueError("언제인지(when) 알아듣지 못했거나 지난 때예요.")
            new, rule, soon, say = keep.row_of(text[:80] if len(text) >= 2 else ev["title"], day or ev, self.now())
            rule, nxt = json.dumps(rule, ensure_ascii=False), soon.timestamp() if day else nxt
        else:
            at, ext = self._extras(at)   # "매일 아침 8시, 10번만", "이번 달까지만"
            if at:
                got = when.read(at, self.now())
                if not got:
                    raise ValueError("언제인지(when) 알아듣지 못했어요.")
                rule, nxt, say = json.dumps(got["rule"], ensure_ascii=False), got["next"].timestamp(), got["say"]
            if json.loads(rule or "{}").get("type") == "once":
                ext = {}
            elif ext.get("max_runs"):   # 지금까지 한 것 말고 앞으로 몇 번
                ext["max_runs"] += r["runs"] or 0
            if len(text) >= 2 and r["kind"] != "daily":
                new = " ".join(text.split())[:MAX_TEXT]
                was, will = self._stays(r["text"]), self._stays(new)
                ext.update({k: will.get(k) for k in set(was) | set(will) if was.get(k) != will.get(k)})
        self.store.x("UPDATE sched SET text=?, rule=?, next=?, say=?, kind=?, updated=? WHERE id=?", (new, rule, nxt, say, kind, time.time(), r["id"]))
        return self.extend(r["id"], **ext)

    def _line(self, r, tell=""):
        """예약이나 일정 한 줄: "3번. 매일 오전 8시: 날씨 알려 줘". 일정의 때는 적은 날이 아니라 지금에서 본 말로. tell: 알리기만 하는 예약 앞에 붙일 말."""
        ev, rule = _event(r), json.loads(r["rule"] or "{}")
        if ev:
            at, what = keep.row_of(ev["title"], ev, self.now())[3], ev["title"]
        else:
            at = r["say"] if rule.get("type") != "once" or not r["next"] else when.say_time(datetime.fromtimestamp(r["next"]), self.now())
            what = "하루 정리" if r["kind"] == "daily" else (tell if r["kind"] == "remind" else "") + r["text"]
        return "%d번. %s: %s" % (r["id"], at, what)

    def brief(self, most=10):
        """대화 AI 의 현황에 넣을 예약과 일정. 번호를 알아야 "아침 날씨는 그만 보내 줘"를 그 예약으로 알아듣는다."""
        return ["- %s %s%s" % ("일정" if _event(r) else "예약", self._line(r, "알림: ")[:160], " (멈춰 둠)" if r["status"] == "paused" else "") for r in self.rows()[:most]]

    def plainly(self, line):
        """예약을 다루는 말인지 앞뒤를 보지 않아도 되는가. "2번 빼 줘"나 "예약 취소해 줘"는 바로 앞에서 plop 의 예약 얘기를 했을 때만 그렇다."""
        t = " ".join(line.split())
        if re.search(r"예약|하루\s*정리|^(?:오늘\s*|새\s*)?제안", t) and not _C_CANCEL.match(t):
            return True
        last = self.store.q("SELECT text FROM talk WHERE role='hub' ORDER BY id DESC LIMIT 1")
        return bool(last and re.match(r"예약|일정에 적었어요|\d+번 예약", last[0]["text"] or ""))

    def _made_text(self, r):
        return self._made_base(r) + self._extra_say(r)   # sched2-1211

    def _made_base(self, r):
        rule = json.loads(r["rule"])
        nxt = when.say_time(datetime.fromtimestamp(r["next"]), self.now())
        what = ("알림 \"%s\"" if r["kind"] == "remind" else "\"%s\"") % r["text"]
        act = "보낼게요" if r["kind"] == "remind" else "시작할게요"
        if rule.get("type") == "once":
            return "예약했어요(%d번). %s에 %s %s." % (r["id"], nxt, _obj(what), act)
        return "예약했어요(%d번). %s %s %s. 첫 차례는 %s." % (r["id"], r["say"] if rule.get("type") == "every" else r["say"] + "에", _obj(what), act, _is(nxt))

    # ------------------------------------------------------------ 예약을 다루는 말
    def list_text(self):
        rows = self.rows()
        if not rows:
            return "예약해 둔 것이 없어요. \"내일 아침 8시에 …\", \"매주 월요일 8시에 …\"처럼 때를 붙여 말하면 예약해요."
        out = ["예약 %d개" % len(rows)]
        for r in rows:
            p = self.public(r)
            line = self._line(r)
            if p["repeat"] and p.get("next_say") and p["status"] == "on":
                line += " (다음 %s)" % p["next_say"]
            if p["status"] == "paused":
                line += " (멈춰 둠)"
            out.append(line)
        return "\n".join(out)

    def command(self, line):
        """예약을 다루는 말이면 답할 글, 아니면 None. AI 를 쓰지 않는다."""
        t = " ".join(line.split())
        for fn in self.commands:
            say = fn(t)
            if say is not None:
                return say
        if _C_LIST.match(t):
            return self.list_text()
        m = _C_CANCEL_ALL.match(t)
        if m:   # 일정(event)은 빼고, 한 번 더 말해야 지운다. 지운 것도 "N번 예약 다시 켜 줘"로 살린다(12-17 점검 중간)
            rows = [r for r in self.rows() if r["kind"] != "daily" and not _event(r)]
            if not rows:
                return "지울 예약이 없어요."
            ids = sorted(r["id"] for r in rows)
            asked = self.store.get("sched_cancel_all", None) or {}
            if asked.get("ids") != ids or time.time() - float(asked.get("at") or 0) > 180:
                self.store.set("sched_cancel_all", {"ids": ids, "at": time.time()})
                return "예약 %d개(%s)를 모두 지울까요? 맞으면 \"예약 다 취소\"를 한 번 더 말해 주세요. 일정은 그대로 둬요." % (
                    len(ids), ", ".join("%d번" % i for i in ids[:8]) + (" 등" if len(ids) > 8 else ""))
            self.store.set("sched_cancel_all", None)
            for r in rows:
                self.set_status(r["id"], "cancelled")
            return "예약 %d개를 모두 지웠어요. 하나를 살리려면 \"%d번 예약 다시 켜 줘\"라고 해 주세요." % (len(ids), ids[0])
        m = _C_CANCEL_N.match(t)
        if m:
            return self._do(int(m.group(1) or m.group(2)), "cancel")
        m = _C_RUN.match(t)
        if m:
            return self._do(int(m.group(1)), "run")
        m = _C_PAUSE.match(t)
        if m:
            return self._do(int(m.group(1)), "pause")
        m = _C_RESUME.match(t)
        if m:
            return self._do(int(m.group(1)), "resume")
        if _C_CANCEL.match(t):
            rows = [r for r in self.rows() if r["kind"] != "daily"]
            if not rows:
                return "지울 예약이 없어요."
            fresh = [r for r in rows if time.time() - r["created"] < 600]
            if len(rows) == 1 or len(fresh) == 1:
                return self._do((fresh or rows)[-1]["id"], "cancel")
            return "어느 예약을 지울까요? \"3번 예약 취소\"처럼 번호로 말해 주세요.\n" + self.list_text()
        return None

    def _do(self, sid, act):
        """번호로 고른 예약에 한 가지를 한다. 돌려주는 것: 답할 글."""
        r = self.row(sid)
        if not r or r["status"] not in ("on", "paused", "missed") + (("cancelled",) if act == "resume" else ()):
            return "%d번 예약은 없어요.\n%s" % (sid, self.list_text())
        name = lambda: "%d번 예약(%s)" % (sid, "하루 정리" if r["kind"] == "daily" else rules.tidy(r["text"]))
        ev = _event(r)
        if ev and act == "cancel":      # 사람이 가는 약속은 예약이 아니라 일정이라고 부른다
            self.set_status(sid, "cancelled")
            return "일정(%s)을 지웠어요." % ev.get("title")
        if act == "cancel":
            self.set_status(sid, "cancelled")
            return name() + "을 지웠어요."
        if act == "pause":
            self.set_status(sid, "paused")
            return name() + "을 멈춰 뒀어요. \"%d번 예약 다시 켜 줘\"라고 하면 이어 가요." % sid
        if act == "resume":
            r = self.set_status(sid, "on")
            return name() + "을 다시 켰어요." + (" 다음은 %s." % _is(when.say_time(datetime.fromtimestamp(r["next"]), self.now())) if r["next"] else "")
        if act == "run":
            self.fire(r, late=0, manual=True)
            if json.loads(r["rule"] or "{}").get("type") == "once":   # 한 번짜리는 지금 했으니 제때에 또 하지 않는다
                self.store.x("UPDATE sched SET status='done', next=NULL, updated=? WHERE id=?", (time.time(), sid))
                self.store.changed()
            return name() + "을 지금 시작했어요."
        return None

    # ------------------------------------------------------------ 때가 되면
    def start(self):
        threading.Thread(target=self._loop, daemon=True, name="schedule").start()

    def _loop(self):
        while True:
            try:
                self.once()
            except Exception as e:   # 예약 하나가 잘못돼도 시계는 멈추지 않는다 (글 내용은 적지 않음)
                sys.stderr.write("[plop] schedule: %s\n" % type(e).__name__)
            time.sleep(self.tick)

    def once(self):
        """한 번 살핀다: 때가 된 예약 돌리기, 예약한 물음의 답 전하기, 메신저로 온 말 받기, 오래된 줄 치우기."""
        self.store.agent_touch(AGENT, "플롭")
        now = time.time()
        # 줄 하나·단계 하나가 예외를 내도 뒤 예약·메신저 받기가 계속 돈다(12-17 점검 중간)
        for r in self.rows("status='on' AND next IS NOT NULL AND next<=?", (now,)):
            try:
                self._due(r, now)
            except Exception as e:
                sys.stderr.write("[plop] schedule row: %s\n" % type(e).__name__)
                with oops.quiet():   # 같은 줄이 다음 차례에도 맨 앞에서 막지 않게 멈춰 둔다
                    self.store.x("UPDATE sched SET status='paused', last_note=?, updated=? WHERE id=? AND status='on'",
                                 ("돌리다 오류가 나 멈춰 뒀어요(%s)" % type(e).__name__, now, r["id"]))
                    self.store.changed()
        for step in (self._forward, self._wrap_quiet, self._ask_timeout, self._inbox):   # sched2-1211(479·499)
            try:
                step()
            except Exception as e:
                sys.stderr.write("[plop] schedule %s: %s\n" % (step.__name__, type(e).__name__))
        self.store.x("DELETE FROM sched WHERE status IN ('done','cancelled','missed') AND updated<? AND (status='cancelled' OR rule NOT LIKE '%\"event\"%' OR updated<?)",
                     (now - KEEP_DAYS * 86400, now - 400 * 86400))   # 일정은 지난 뒤에도 달력에 남는다

    def _due(self, r, now):
        rule = json.loads(r["rule"] or "{}")
        once = rule.get("type") == "once"
        late = now - r["next"]
        if self._u(r) and now > self._u(r):   # auto2-1211(376) 언제까지가 지났으면 끝 · merge1-1211
            self.store.x("UPDATE sched SET status='done', next=NULL, last_note=?, updated=? WHERE id=?", ("정한 때가 지나 끝냈어요", now, r["id"]))
            self.store.changed()
            return
        nxt = None if once else when.next_after(rule, self.now())
        if nxt and self._u(r) and nxt.timestamp() > self._u(r):
            nxt = None   # 이번이 마지막 차례
        every = (nxt.timestamp() - now) if nxt else 0
        # 다음 차례를 먼저 적어 둔다 (돌리다 서버가 꺼져도 같은 차례가 두 번 돌지 않게)
        self.store.x("UPDATE sched SET next=?, status=?, updated=? WHERE id=?", (nxt.timestamp() if nxt else None, "on" if nxt else "done", now, r["id"]))
        if r["kind"] != "remind" and late > (LATE_OK if once else min(LATE_OK, every / 2 or LATE_OK)):
            if once:
                self._ask_missed(r, late)
            else:
                self._note(r["id"], "Mac 이 꺼져 있어 %s 차례를 건너뜀" % when.say_time(datetime.fromtimestamp(r["next"]), self.now()))
                self._log(r["id"], "Mac 이 꺼져 있어 건너뜀", skipped=True)   # sched2-1211
            self.store.changed()
            return
        if not once and self._still_running(r):
            self._note(r["id"], "앞 차례의 일이 아직 안 끝나 이번 차례를 건너뜀")
            self._log(r["id"], "앞 차례의 일이 아직 안 끝나 건너뜀", skipped=True)   # sched2-1211
            self.store.changed()
            return
        self.fire(r, late)

    def _note(self, sid, note, ref=None, ran=False):
        self.store.x("UPDATE sched SET last_note=?, last=CASE WHEN ? THEN ? ELSE last END, runs=runs+?, last_ref=COALESCE(?, last_ref), updated=? WHERE id=?",
                     (note, 1 if ran else 0, time.time(), 1 if ran else 0, json.dumps(ref) if ref is not None else None, time.time(), sid))

    def _still_running(self, r):
        try:
            jobs = (json.loads(r["last_ref"] or "{}") or {}).get("jobs") or []
        except ValueError:
            return False
        if not jobs:
            return False
        marks = ",".join("?" * len(jobs))
        return bool(self.store.q("SELECT id FROM jobs WHERE id IN (%s) AND status IN ('planning','queued','running')" % marks, tuple(jobs)))

    def fire(self, r, late=0, manual=False):
        """예약 하나를 지금 돌린다. 돌려주는 것: 적어 둔 말."""
        note = "직접 시작" if manual else ("%d분 늦게 시작" % (late // 60) if late >= 300 else "")
        ref = {}
        if r["kind"] == "remind":
            ev, text = _event(r), r["text"]
            if ev:   # 적은 날의 "내일 오후 3시"가 아니라 알리는 지금에서 본 때로
                text = keep.row_of(ev["title"], ev, self.now())[0]
            mid = self.store.msg_send(AGENT, "알림: %s%s" % (text, " (%d분 늦음)" % (late // 60) if late >= 300 else ""), kind="alert", label="플롭",
                                      level=2, open="talk")   # 플롭-246: 내가 정해 둔 때(등급 2)
            ref = {"msg": mid}
        elif r["kind"] in self.extra:
            got = self.extra[r["kind"]](r, late)
            note, ref = (got[0] or note), (got[1] or {})
        else:
            skip = None if manual else self._precheck(r)   # sched2-1211(483)
            if skip:
                self._note(r["id"], skip)   # 기록은 workmore 의 fire 감싸기가 적음
                self.store.changed()
                return skip
            out = self.capture(r["text"] + (QUIET_TAIL if r.get("quiet") else ""), "schedule", "auto", r["want"], att=r["att"] or "")
            if self._th(r):   # merge1-1211 정한 줄(또는 첫 차례 줄)에 붙임
                r = dict(r, thread=self._th(r))
            if not r.get("thread") and r.get("project"):   # sched2-1211(477) 고른 프로젝트에 새 줄로
                with oops.quiet():
                    import dispatch
                    r = dict(r, thread=dispatch.new_thread(self.store, rules.tidy(r["text"])[:60], r["project"]))
            if r.get("thread"):   # auto2-1211(376) 이 줄 이어 하기: 같은 줄에 붙인다
                with oops.quiet():
                    import dispatch
                    dispatch.bind_capture(self.store, r["thread"], out)
            ref = {"jobs": [p["id"] for p in out.get("parts") or [] if isinstance(p.get("id"), int)]}
            self._mark_jobs(r, ref["jobs"])   # sched2-1211(487·479·499)
            talk = out.get("talk") or {}
            if talk.get("reply_id"):
                ref["talk"] = talk["reply_id"]
                self.watch[talk["reply_id"]] = (r["id"], r["text"])
                if talk.get("id"):   # 대화에 내가 쓴 말처럼 남는 줄에 예약에서 온 것임을 적는다
                    self.store.x("UPDATE talk SET text=? WHERE id=?", ("(예약) " + r["text"], talk["id"]))
        self._note(r["id"], note, ref, ran=True)
        self.store.changed()
        return note

    # ------------------------------------------------------------ sched2-1211 더 다듬기
    def _extras(self, line):
        """예약 글에서 '언제까지·몇 번'은 떼고, '바뀌었으면·조용히·프로젝트'는 남긴 채 읽는다. (글, {칸})"""
        t, got = " ".join(str(line).split()), {}
        now = self.now()
        m = _P_TIMES.search(t)
        if m:
            n = when._KNUM.get(m.group(1)) or _int0(m.group(1))
            if 1 <= n <= 999:
                got["max_runs"], t = n, _cut(t, m)
        m = _P_UNTIL.search(t)
        if m:
            u = _until_of(m.group(1), now)
            if u:
                got["until"], t = u.timestamp(), _cut(t, m)
        else:
            m = _P_FOR.search(t)
            if m:
                n = when._KNUM.get(m.group(1)) or _int0(m.group(1))
                days = n * {"일": 1, "주": 7, "달": 30, "개월": 30}[m.group(2)]
                if 1 <= days <= 366:
                    got["until"], t = (now + timedelta(days=days)).timestamp(), _cut(t, m)
        if _P_QUIET.search(t):
            got["quiet"] = True
        ck = {}
        m = _P_CK_URL.search(t)
        if m:
            ck["url"] = m.group(1)
        m = _P_CK_FILE.search(t)
        if m and not ck.get("url"):
            ck["file"] = m.group(1)
        if _P_CK_MAIL.search(t):
            ck["mail"] = True
        if ck:
            got["checks"] = ck
        m = _P_PROJ.search(t)
        if m:
            with oops.quiet():
                import dispatch
                if dispatch.project_row(self.store, m.group(1)):
                    got["project"] = m.group(1)
        return t.strip(" ,"), got

    def extend(self, sid, **kw):
        """quiet·checks·project·until·max_runs 를 적는다. None 이면 뗌. 횟수(max_runs)는 workmore 와 같은 칸(sched_more)."""
        if "max_runs" in kw:
            self._more(sid, {"max_runs": kw["max_runs"]})
        sets, args = [], []
        for k in ("quiet", "checks", "project"):
            if k in kw:
                v = kw[k]
                if k == "checks":
                    v = json.dumps(v, ensure_ascii=False) if v else None
                elif k == "quiet":
                    v = 1 if v else None
                sets.append("%s=?" % k)
                args.append(v)
        if sets:
            self.store.x("UPDATE sched SET %s, updated=? WHERE id=?" % ", ".join(sets), tuple(args) + (time.time(), int(sid)))
        if "until" in kw:
            self.bind(sid, until=kw["until"])
        self._tcache = None
        self.store.changed()
        return self.row(sid)

    def _extra_say(self, r):
        bits = []
        if self._u(r):   # merge1-1211
            bits.append(when.say_time(datetime.fromtimestamp(self._u(r)), self.now()) + "까지")
        if self._more(r["id"]).get("max_runs"):
            bits.append("%d번만" % self._more(r["id"])["max_runs"])
        ck = _ck(r)
        if ck.get("file") or ck.get("url"):
            bits.append("%s이 바뀌었을 때만" % ("파일" if ck.get("file") else "페이지"))
        if ck.get("mail"):
            bits.append("새 메일이 있을 때만")
        if r.get("quiet"):
            bits.append("달라진 게 없으면 알리지 않고 같은 줄에 이어서")
        if r.get("project"):
            bits.append("%s 프로젝트에서" % r["project"])
        return (" " + ", ".join(bits) + " 할게요.") if bits else ""

    def _u(self, r):
        """merge1-1211 언제까지(epoch). workmore kv 가 원본, 옛 칸은 읽기만."""
        return r.get("until") or self._more(r["id"]).get("until")

    def _th(self, r):
        """merge1-1211 이어 붙일 줄 번호: 정한 줄, 또는 '첫 차례의 줄로'(thread true)가 이미 정해졌으면 그 줄."""
        if r.get("thread"):
            return r["thread"]
        mo = self._more(r["id"])
        t = mo.get("thread_id") if mo.get("thread") is True else mo.get("thread")
        return t if isinstance(t, int) and not isinstance(t, bool) else None

    def _more(self, sid, patch=None):
        """workmore(b3b-1211)의 예약 덧칸 sched_more:<id> {max_runs, until, thread, thread_id} 를 같이 쓴다."""
        key = "sched_more:%d" % int(sid)
        cur = dict(self.store.get(key, None) or {})
        if patch:
            try:
                import workmore
                return workmore.save_more(self.store, sid, patch)
            except Exception:
                for k, v in patch.items():
                    if v is None:
                        cur.pop(k, None)
                    else:
                        cur[k] = v
                self.store.set(key, cur)
        return cur

    def _precheck(self, r):
        """483 돌리기 전 살피기. 할 때면 None, 건너뛸 때면 적어 둘 말."""
        ck = _ck(r)
        if not ck:
            return None
        key = "sched:ck:%d" % r["id"]
        old = self.store.get(key, None) or {}
        new = {}
        if ck.get("file"):
            p = os.path.expanduser(ck["file"])
            try:
                s = os.stat(p)
                sig = s.st_mtime
                if os.path.isdir(p):
                    for f in os.listdir(p)[:2000]:
                        if not f.startswith("."):
                            with suppress(OSError):
                                sig = max(sig, os.stat(os.path.join(p, f)).st_mtime)
                new["file"] = "%s:%s" % (sig, s.st_size)
            except OSError:
                new["file"] = "none"
        if ck.get("url"):
            try:
                import hashlib, urllib.request
                req = urllib.request.Request(ck["url"], headers={"User-Agent": "plop"})
                new["url"] = hashlib.sha1(urllib.request.urlopen(req, timeout=15).read(2000000)).hexdigest()
            except Exception:
                new["url"] = old.get("url")   # 못 읽으면 바뀌지 않은 것으로
        if ck.get("mail"):
            try:
                import signals
                ids = (self.store.get(signals.SEEN_KEY % "mail", None) or {}).get("ids") or []
                new["mail"] = ",".join(sorted(str(i) for i in ids)[-50:]) if ids else None
            except Exception:
                new["mail"] = None
        self.store.set(key, new)
        if not old:
            return None   # 처음은 견줄 것이 없으니 한다
        if ck.get("mail") and new.get("mail") is None:
            return None   # 메일 살피기가 꺼져 있으면 그냥 한다
        if any(new.get(k) != old.get(k) for k in new):
            return None
        return "바뀐 것이 없어 이번 차례를 건너뜀"

    def _log(self, sid, note, ref=None, skipped=False):
        """차례 기록은 workmore 와 같은 sched_runs:<id> 하나에(돌린 차례는 workmore 가 적고, 여기선 fire 밖에서 건너뛴 차례만)."""
        key = "sched_runs:%d" % int(sid)
        items = self.store.get(key, None) or []
        it = {"at": int(time.time()), "jobs": (ref or {}).get("jobs") or [], "note": note or "", "manual": False}
        if skipped:
            it["skipped"] = True
        self.store.set(key, (items + [it])[-50:])

    def runs(self, sid):
        """486 차례마다 한 일·결과 (최근 것 먼저)."""
        out = []
        for it in reversed(self.store.get("sched_runs:%d" % int(sid), None) or []):
            d = dict(it, at=_iso(it["at"]))
            if "건너" in str(it.get("note") or ""):   # 건너뛴 차례(workmore 는 앞 차례 일을 함께 적어 둠)
                d["skipped"] = it["skipped"] = True
                it["jobs"] = []
            js = []
            for jid in it.get("jobs") or []:
                j = self.store.q("SELECT id, status, title FROM jobs WHERE id=?", (int(jid),))
                if j:
                    js.append({"id": j[0]["id"], "status": j[0]["status"], "title": j[0]["title"]})
            d["jobs"] = js
            d["ok"] = (not it.get("skipped")) and bool(js) and all(x["status"] == "done" for x in js)
            d["failed"] = any(x["status"] in ("failed", "cancelled") for x in js)
            out.append(d)
        return out

    def _jmap(self):
        m = getattr(self, "_jm", None)
        if m is None:
            m = self._jm = dict(self.store.get("sched:jobs", None) or {})
        return m

    def sid_of_job(self, jid):
        return self._jmap().get(str(jid)) if jid else None

    def _mark_jobs(self, r, jobs):
        if not jobs:
            return
        m = self._jmap()
        for j in jobs:
            m[str(j)] = r["id"]
        if len(m) > 500:
            for k in list(m)[:-500]:
                m.pop(k, None)
        self.store.set("sched:jobs", m)
        if r.get("quiet") and not r.get("thread") and not self._more(r["id"]).get("thread"):
            with oops.quiet():   # 479 조용한 예약은 첫 차례의 줄에 이어 감(workmore 의 thread=true 와 같은 칸)
                import dispatch
                tid = dispatch.mapped(self.store, "job", int(jobs[0])) or dispatch.new_thread(self.store, rules.tidy(r["text"])[:60])
                for j in jobs:
                    dispatch.attach(self.store, "job", int(j), tid)
                self._more(r["id"], {"thread": True})
                self._more(r["id"], {"thread_id": tid})
                self._tcache = None

    def by_thread(self):
        c = getattr(self, "_tcache", None)
        if c and time.time() - c[0] < 10:
            return c[1]
        rows = self.store.q("""SELECT s.id, s.say, s.thread, kv.v AS more
                               FROM sched AS s LEFT JOIN kv ON kv.k = 'sched_more:' || s.id
                               WHERE s.status IN ('on','paused') ORDER BY s.id""")
        m = {}
        # 예전 예약에 직접 저장한 대화 번호가 덧칸보다 먼저다. 같은 번호에서는 앞선 예약을 쓴다.
        for r in rows:
            if r["thread"] is not None:
                m.setdefault(r["thread"], {"id": r["id"], "say": "%d번 예약 · %s" % (r["id"], r["say"])})
        for r in rows:
            mo = dict(json.loads(r["more"]) or {}) if r["more"] is not None else {}
            tid = mo.get("thread_id") if mo.get("thread") is True else mo.get("thread")
            if isinstance(tid, int):
                m.setdefault(tid, {"id": r["id"], "say": "%d번 예약 · %s" % (r["id"], r["say"])})
        self._tcache = (time.time(), m)
        return m

    def _wrap_quiet(self):
        st = self.store
        if getattr(st, "_sched_quiet", None) is self:
            return
        raw = st.notify

        def notify(kind, title, text, extra=None, *a, **k):
            with oops.quiet():
                jid = (extra or {}).get("id") if isinstance(extra, dict) else None
                sid = self.sid_of_job(jid) if kind == "done" and jid else None
                r = self.row(sid) if sid else None
                if r and r.get("quiet"):
                    summ = self.store.q("SELECT summary FROM done WHERE job_id=? ORDER BY rowid DESC LIMIT 1", (int(jid),))
                    if _unchanged(text) or (summ and _unchanged(summ[0]["summary"])):
                        self._note(sid, "달라진 것이 없어 알리지 않음")
                        return None
            return raw(kind, title, text, extra, *a, **k)
        st.notify = notify
        st._sched_quiet = self

    def _ask_timeout(self):
        """499 사람 없이 도는 되풀이 차례가 물음에 오래 답을 못 받으면 그 차례만 건너뛴다."""
        m = self._jmap()
        if not m:
            return
        ids = [int(k) for k in list(m)[-100:]]
        marks = ",".join("?" * len(ids))
        rows = self.store.q("SELECT a.id aid, a.job_id jid, j.parent parent FROM asks a JOIN jobs j ON j.id=a.job_id "
                            "WHERE a.status='pending' AND a.created<? AND (a.job_id IN (%s) OR j.parent IN (%s)) "
                            "AND j.status IN ('planning','queued','running')" % (marks, marks),
                            (time.time() - ASK_SKIP,) + tuple(ids) + tuple(ids))
        for x in rows:
            top = x["jid"] if str(x["jid"]) in m else x["parent"]
            sid = m.get(str(top))
            r = self.row(sid) if sid else None
            if not r or json.loads(r["rule"] or "{}").get("type") == "once":
                continue
            with oops.quiet():
                self.store.decide(x["aid"], False, note="예약한 일이라 답을 기다리지 않고 이번 차례를 건너뜀")
            with oops.quiet():
                if hasattr(self.worker, "cancel"):
                    self.worker.cancel(int(top))
            note = "물음에 %d분 동안 답이 없어 이번 차례를 건너뜀" % max(1, ASK_SKIP // 60)
            self._note(sid, note)
            self._log(sid, note, {"jobs": [top]}, skipped=True)
            self.store.changed()

    def cost_of(self, sid):
        """use2-1211(409) 자동화 건강·한 번에 드는 양(최근 다섯 차례 평균, 5분 기억)."""
        c = getattr(self, "_costc", None)
        if c is None:
            c = self._costc = {}
        hit = c.get(sid)
        if hit and time.time() - hit[0] < 300:
            return hit[1]
        items = self.store.get("sched_runs:%d" % int(sid), None) or []   # workmore·sched2 의 차례 기록
        for it in items:
            if "건너" in str(it.get("note") or ""):   # 건너뛴 차례
                it["skipped"], it["jobs"] = True, []
        out = {}
        last = items[-1] if items else None
        if last:
            if last.get("skipped"):
                out["health"] = "skipped"
            elif last.get("jobs"):
                sts = [x["status"] for x in self.store.q("SELECT status FROM jobs WHERE id IN (%s)" % ",".join("?" * len(last["jobs"])),
                                                           tuple(int(j) for j in last["jobs"]))]
                out["health"] = ("failed" if any(s in ("failed", "cancelled") for s in sts) else
                                 "ok" if sts and all(s == "done" for s in sts) else "running")
        costs, toks = [], []
        for it in [x for x in items if x.get("jobs") and not x.get("skipped")][-5:]:
            ids = tuple(int(j) for j in it["jobs"])
            mk = ",".join("?" * len(ids))
            r = self.store.q("SELECT COALESCE(SUM(cost),0) c, COALESCE(SUM(input_tokens+output_tokens),0) t FROM runs "
                             "WHERE job_id IN (%s) OR job_id IN (SELECT id FROM jobs WHERE parent IN (%s))" % (mk, mk), ids + ids)[0]
            if r["t"] or r["c"]:
                costs.append(float(r["c"] or 0))
                toks.append(int(r["t"] or 0))
        if toks:
            avg_c, avg_t = sum(costs) / len(costs), sum(toks) / len(toks)
            cost = {"tokens": int(avg_t), "runs": len(toks)}
            with oops.quiet():
                import estimate
                cal = estimate.calib(self.store, "week")
                if cal and cal.get("k") and avg_c:
                    cost["pct"] = round(avg_c * float(cal["k"]), 1)
            if cost.get("pct") is not None:
                cost["say"] = ("한 번에 이번 주 한도 약 %s%% 써요" % cost["pct"]) if cost["pct"] >= 0.1 else "한 번에 이번 주 한도 0.1%도 안 써요"
            else:
                cost["say"] = "한 번에 약 %s 토큰 써요" % (("%.1f만" % (avg_t / 10000)).replace(".0만", "만") if avg_t >= 10000 else "{:,}".format(int(avg_t)))
            out["cost"] = cost
        c[sid] = (time.time(), out)
        return out

    def why_not(self, sid):
        """488 이 예약이 왜 안 도는지(또는 잘 도는지) 쉬운 말로."""
        r = self.row(sid)
        if not r:
            return {"say": "%d번 예약은 없어요." % int(sid), "reasons": []}
        now, rs = time.time(), []
        rule = json.loads(r["rule"] or "{}")
        st = r["status"]
        if st == "paused":
            rs.append("멈춰 둔 예약이에요. 다시 켜면 이어 가요.")
        elif st == "cancelled":
            rs.append("지운 예약이에요.")
        elif st == "missed":
            rs.append("Mac 이 꺼져 있어 때를 놓쳐서 '지금 할까요?'라고 물어 둔 채예요.")
        elif st == "done":
            if r.get("until") and now > r["until"]:
                rs.append("정한 때가 지나 끝났어요.")
            elif self._more(sid).get("max_runs") and (r["runs"] or 0) >= int(self._more(sid)["max_runs"]):
                rs.append("정한 %d번을 다 해서 끝났어요." % int(self._more(sid)["max_runs"]))
            elif self._more(sid).get("until") and now > self._more(sid)["until"]:
                rs.append("정한 때가 지나 끝났어요.")
            else:
                rs.append("한 번짜리라 이미 했어요." if rule.get("type") == "once" else "끝난 예약이에요.")
        if self.store.get("paused"):
            rs.append("plop 일꾼이 멈춰 있어 일이 시작되지 않아요.")
        if self._still_running(r):
            rs.append("앞 차례의 일이 아직 안 끝났어요.")
            with oops.quiet():
                jobs = (json.loads(r["last_ref"] or "{}") or {}).get("jobs") or []
                mk = ",".join("?" * len(jobs))
                if jobs and self.store.q("SELECT a.id FROM asks a JOIN jobs j ON j.id=a.job_id WHERE a.status='pending' AND (a.job_id IN (%s) OR j.parent IN (%s))"
                                         % (mk, mk), tuple(jobs) * 2):
                    rs.append("그 일이 물음에 답을 기다리고 있어요.")
        if r.get("last_note") and ("건너" in r["last_note"] or "알리지 않음" in r["last_note"]):
            rs.append("지난 차례: %s." % r["last_note"])
        if st == "on" and r["next"]:
            rs.append(("잘 켜져 있어요. " if not rs else "") + "다음 차례는 %s." % _ieyo(when.say_time(datetime.fromtimestamp(r["next"]), self.now())))
        return {"say": " ".join(rs), "reasons": rs, "item": self.public(r)}


    def _ask_missed(self, r, late):
        """때를 놓친 한 번짜리 예약: 그냥 버리지도, 뒤늦게 멋대로 하지도 않고 묻는다."""
        was = when.say_time(datetime.fromtimestamp(r["next"]), self.now())
        mid = self.store.msg_send(AGENT, "%s에 하기로 한 \"%s\"을 Mac 이 꺼져 있어 못 했어요. 지금 할까요?" % (was, rules.tidy(r["text"])),
                                  kind="ask", options=["지금 하기", "넘어가기"], wait=True, ttl=ASK_TTL, label="플롭")
        self.store.x("UPDATE sched SET status='missed', last_note=?, last_ref=?, updated=? WHERE id=?",
                     ("때를 놓쳐 물어봄", json.dumps({"ask": mid}), time.time(), r["id"]))

    def _forward(self):
        """예약한 물음의 답이 대화에 다 쓰이면 메신저로도 보낸다 (그래야 휴대폰에 알림이 간다)."""
        for tid, (sid, text) in list(self.watch.items()):
            r = self.store.q("SELECT text, done, failed FROM talk WHERE id=?", (tid,))
            if r and not r[0]["done"]:
                continue
            self.watch.pop(tid, None)
            if r and r[0]["text"]:
                self.store.msg_send(AGENT, "예약한 것: %s\n\n%s" % (text, r[0]["text"][:6000]), kind="alert" if r[0]["failed"] else "report", label="플롭")

    def _reply_hook(self, m):
        for fn in list(getattr(self, "reply_hooks", None) or []):
            try:
                if fn(m):
                    return True
            except Exception as e:
                sys.stderr.write("[plop] reply hook: %s\n" % type(e).__name__)
        return False

    def _inbox(self):
        """메신저에서 플롭에게 쓴 말과 누른 보기를 받는다."""
        after = self.store.get("sched_inbox", 0) or 0
        for m in self.store.q("SELECT * FROM msgs WHERE agent=? AND dir='out' AND id>? ORDER BY id LIMIT 20", (AGENT, after)):
            self.store.set("sched_inbox", m["id"])   # 위치는 먼저 올린다(같은 말이 두 번 일이 되지 않게). 대신 실패하면 알린다
            try:
                self._inbox_one(m)
            except Exception as e:   # 처리 중 예외로 말이 조용히 사라지던 것(12-17 점검 중간)
                sys.stderr.write("[plop] schedule inbox: %s\n" % type(e).__name__)
                with oops.quiet():
                    self.store.msg_send(AGENT, "방금 보낸 말을 받지 못했어요. 한 번 더 보내 주세요.", label="플롭", level=4)

    def _inbox_one(self, m):
        text = (m["text"] or "").strip()
        hit = None
        if m["reply_to"]:
            hit = next((r for r in self.rows("status='missed'") if (json.loads(r["last_ref"] or "{}") or {}).get("ask") == m["reply_to"]), None)
        if hit:
            if text.startswith("지금"):
                self.fire(hit, manual=True)
                self.store.x("UPDATE sched SET status='done', updated=? WHERE id=?", (time.time(), hit["id"]))
                self.store.msg_send(AGENT, "\"%s\"을 지금 시작했어요." % rules.tidy(hit["text"]), label="플롭", level=5)   # 내 답에 대한 대답: 울리지 않음 (플롭-246)
            else:
                self.store.x("UPDATE sched SET status='cancelled', last_note='놓친 뒤 넘어감', updated=? WHERE id=?", (time.time(), hit["id"]))
                self.store.msg_send(AGENT, "넘어갔어요.", label="플롭", level=5)
            self.store.changed()
            return
        if m["reply_to"] and self._reply_hook(m):   # 다른 조각이 낸 물음(제안의 '적용할까요?' 등)의 답은 그 조각이 받는다
            return
        if not text:
            return
        got = self.handle(text, "hub")
        rest = got["rest"] if got else text
        if got:
            self.store.msg_send(AGENT, got["say"], label="플롭", level=5)
        if rest:   # 예약 말이 아닌 것은 보통 부탁으로 넣는다 (예약은 위에서 이미 적었으니 원래 문으로)
            self.capture(rest, "hub", "auto", None, att="")
            self.store.msg_send(AGENT, "받았어요. 대화와 일 목록에서 이어 갈게요.", label="플롭", level=5)


# ------------------------------------------------------------ 서버에 붙이기
def install(store, worker, routes, bad, tick=None):
    """서버가 켜질 때 한 번 부른다. 받은 글을 먼저 보게 worker.capture 를 감싸고, state.schedule 과 주소를 붙이고, 시계를 돌린다."""
    sch = Scheduler(store, worker, tick=float(tick or os.environ.get("PLOP_SCHED_TICK") or 20))
    global SCH
    SCH = sch   # auto2-1211: 다른 조각(aiflow)이 예약을 만들 때
    inner = worker.capture

    def capture(text, src, mode="auto", want=None, att="", **kw):
        """kw: 다른 조각이 더한 이름 붙은 값(같이 묻기의 many 등). 손대지 않고 그대로 넘긴다."""
        got = None
        if src not in ("schedule", "signal") and not kw.get("many"):   # 여러 AI 에게 같이 묻는 말은 예약으로 읽지 않는다
            # 바깥 글(메일·웹훅)에 든 줄이 사람 없이 돌 예약이 되지 않게: 신호로 온 일과 바깥 글 구분선 안은 예약으로 읽지 않는다(12-17 점검 높음 16)
            mine = str(text).split("\n----- 바깥 글 -----\n")[0]
            try:
                if plain.read_by_ai(worker, mine, src, mode, want):   # 때가 든 말은 대화 AI 가 읽고 `[예약]` 줄로 맡긴다(book)
                    one = mine.strip()
                    say = sch.command(one) if one and "\n" not in one and sch.plainly(one) else None
                    got = {"say": say, "schedule": [], "rest": ""} if say is not None else None
                else:
                    got = sch.handle(mine, src, want, att)
                if got and mine != str(text):
                    got["rest"] = "\n".join(x for x in (got["rest"], str(text)[len(mine):].strip()) if x)
            except Exception as e:    # 예약 읽기가 잘못돼도 부탁은 그대로 받는다
                sys.stderr.write("[plop] schedule handle: %s\n" % type(e).__name__)
        if not got:
            return inner(text, src, mode, want, att=att, **kw)
        out = inner(got["rest"], src, mode, want, att=att, **kw) if got["rest"] else {"parts": []}
        me = store.add_talk("me", str(text).strip()) if not got["rest"] else None
        reply = store.add_talk("hub", got["say"])
        if not out.get("talk"):
            out["talk"] = {"id": me or reply, "reply_id": reply}
        if got["schedule"]:
            out["schedule"] = got["schedule"]
        store.changed()
        return out

    worker.capture = capture
    extra = lambda: {"schedule": sch.listing()}
    if hasattr(store, "state_fns"):
        store.state_fns.append(extra)
    else:                           # 저장소에 덧붙이는 자리가 없는 판: state() 를 감싼다
        def state_plus(out):
            with oops.quiet():
                out.update(extra())
        hooks.post(store, "state", state_plus, by="schedule")

    def body_when(d):
        """{"text", "when"} 또는 때가 든 {"text"} → 읽은 예약. 못 읽으면 400."""
        text = d.get("text")
        if not isinstance(text, str) or len(text.strip()) < 2:
            raise bad(400, "무엇을 할지(text)가 비어 있어요.")
        if len(text) > MAX_TEXT:
            raise bad(413, "글이 너무 길어요. %d자까지 받아요." % MAX_TEXT)
        if isinstance(d.get("when"), str) and d["when"].strip():
            got = sch.read_when(d["when"].strip()[:200], text)
            if not got:
                raise bad(400, "언제인지(when) 알아듣지 못했어요. \"내일 아침 8시\", \"매주 월요일 8시\", \"2026-12-01T08:00\"처럼 적어 주세요.")
            remind = _remind_text(text)
            return dict(got, text=remind or text.strip(), kind="remind" if remind else "run")
        hit = sch.read_line(text.strip(), lenient=True)
        if not hit:
            raise bad(400, "글에서 때를 찾지 못했어요. when 을 따로 보내거나 \"내일 아침 8시에 …\"처럼 적어 주세요.")
        return hit

    def _thread_until(d):
        """auto2-1211(376) {thread: 줄 번호, until: \"다음 주 금요일\"|ISO|epoch} → (줄, epoch)"""
        th = d.get("thread")
        th = int(th) if isinstance(th, int) and not isinstance(th, bool) and th > 0 else None
        until = read_until(d.get("until"), sch.now())
        if until is None and isinstance(d.get("until"), str) and d["until"].strip():
            raise bad(400, "언제까지(until)를 알아듣지 못했어요. \"다음 주 금요일\", \"12월 31일\"처럼 적어 주세요.")
        return th, until if until and until > time.time() else None

    def r_list(h, qs):
        return {"schedule": sch.listing()}

    def r_templates(h, qs):   # auto2-1211(380·381) 자동화 예시 꾸러미
        return {"groups": TEMPLATES}

    def r_preview(h, qs):   # auto2-1211(381) 만들기 전에 네 가지를 채워 보여 주기
        d = h.body()
        hit = body_when(d)
        th, until = _thread_until(d)
        until = until or hit["ext"].get("until")
        t = hit["text"]
        ask = "하기 전에 물어봐요" if re.search(r"(물어|확인\s*받|허락)", t) else "묻지 않고 해요(되돌릴 수 없는 일만 물어요)"
        return {"when": hit["say"], "what": rules.tidy(t), "kind": hit["kind"],
                "tell": ("이 줄에 이어 붙여요" if th else ("알림으로 보내요" if hit["kind"] == "remind" else "끝나면 plop 알림으로 알려요")),
                "ask": ask, "until": (when.say_time(datetime.fromtimestamp(until), sch.now()) + "까지") if until else None}

    def r_import(h, qs):   # auto2-1211(382) 다른 비서 앱의 일정·규칙 가져오기: 계획 보이고, apply 면 꺼 둔 채로 만들기
        d = h.body()
        raw = d.get("text")
        if not isinstance(raw, str) or not raw.strip():
            raise bad(400, "가져올 글(text)이 비어 있어요. 다른 앱의 예약·규칙 목록을 붙여 넣어 주세요.")
        lines = [re.sub(r"^\s*(?:[-*•]|\d+[.)])\s*", "", x).strip() for x in raw.splitlines()]
        lines = [x for x in lines if len(x) > 3][:40]
        items, made = [], []
        for ln in lines:
            hit = sch.read_line(ln[:MAX_TEXT], lenient=True)
            if not hit:
                items.append({"line": ln[:120], "ok": False, "say": "때를 못 찾아 건너뛰어요"})
                continue
            it = {"line": ln[:120], "ok": True, "what": rules.tidy(hit["text"]), "when": hit["say"]}
            if d.get("apply") is True:
                try:
                    r = sch.add(hit["text"], hit["rule"], hit["next"], hit["say"], hit["kind"], "import", None)
                    sch.extend(r["id"], **hit["ext"])
                    r = sch.set_status(r["id"], "paused", "가져온 예약이라 꺼 둔 채로 시작해요. 예약 목록에서 켜 주세요.") or r
                    it["id"] = r["id"]
                    made.append(r["id"])
                except ValueError as e:
                    it.update(ok=False, say=str(e))
            items.append(it)
        n = sum(1 for x in items if x["ok"])
        say = ("%d개를 꺼 둔 채로 가져왔어요. 예약 목록에서 켜 주세요." % len(made)) if made else ("%d개를 이렇게 옮길게요. 가져오기를 누르면 꺼 둔 채로 만들어요." % n if n else "때가 적힌 줄을 찾지 못했어요.")
        return {"items": items, "made": made, "say": say}

    def r_new(h, qs):
        d = h.body()
        hit = body_when(d)
        want = d.get("engine") if isinstance(d.get("engine"), str) and re.match(r"^[A-Za-z0-9_-]{1,40}$", d["engine"]) else None
        th, until = _thread_until(d)
        try:
            r = sch.add(hit["text"], hit["rule"], hit["next"], hit["say"], hit["kind"], "hub", want)
        except ValueError as e:
            raise bad(409, str(e))
        r = sch.extend(r["id"], **hit["ext"])
        if th or until:
            r = sch.bind(r["id"], thread=th or None, until=until or None)
        r = _ext_body(r["id"], d) or r   # sched2-1211
        return {"item": sch.public(r), "say": sch._made_text(r)}

    def r_act(h, qs, sid, act):
        h.body()
        r = sch.row(sid)
        if not r or r["status"] not in ("on", "paused", "missed") + (("cancelled",) if act == "resume" else ()):   # 지운 것 되돌리기
            raise bad(404, "그 예약은 없어요.")
        say = sch._do(int(sid), act)
        r = sch.row(sid)
        return {"ok": True, "say": say, "item": sch.public(r)}

    def r_edit(h, qs, sid):
        d = h.body()
        r = sch.row(sid)
        if not r or r["status"] not in ("on", "paused"):
            raise bad(404, "그 예약은 없어요.")
        at, text = (" ".join(d[k].split()) if isinstance(d.get(k), str) else "" for k in ("when", "text"))
        try:
            sch.change(r, at[:200], text)
        except ValueError as e:
            raise bad(400, str(e))
        _ext_body(int(sid), d)   # sched2-1211
        if "thread" in d or "until" in d:   # auto2-1211(376) null 이면 뗌
            th, until = _thread_until(d)
            sch.bind(int(sid), **({"thread": th} if "thread" in d else {}), **({"until": until} if "until" in d else {}))
        store.changed()
        return {"ok": True, "item": sch.public(sch.row(sid))}

    routes += [(r"/schedule/templates", "GET", r_templates), (r"/schedule/preview", "POST", r_preview),
               (r"/schedule/import", "POST", r_import)]   # auto2-1211
    def _ext_body(sid, d):   # sched2-1211 quiet·checks·project (null 이면 뗌). 횟수·끝·같은 줄은 workmore 가 받음(max_runs·until·thread)
        kw = {}
        if "quiet" in d:
            kw["quiet"] = bool(d["quiet"])
        if "checks" in d:
            c = d["checks"] if isinstance(d["checks"], dict) else None
            c = {k: v for k, v in (c or {}).items() if (k in ("file", "url") and isinstance(v, str) and 0 < len(v) < 500) or (k == "mail" and v is True)}
            if c.get("url") and not re.match(r"^https?://", c["url"]):
                raise bad(400, "주소(url)는 http 로 시작해야 해요.")
            kw["checks"] = c or None
        if "project" in d:
            p = d["project"] if isinstance(d["project"], str) and d["project"].strip() else None
            if p:
                import dispatch
                if not dispatch.project_row(store, p.strip()):
                    raise bad(404, "그 프로젝트는 없어요.")
            kw["project"] = p.strip() if p else None
        return sch.extend(sid, **kw) if kw else None

    def r_runs(h, qs, sid):   # 486
        if not sch.row(sid):
            raise bad(404, "그 예약은 없어요.")
        items = sch.runs(int(sid))   # workmore 의 GET /schedule/:id/runs 꼴(id·runs·count·max_runs…)에 일 상태·됐음/안 됨을 더함
        out = {"id": int(sid), "runs": items, "items": items, "count": len(items), "retry": "POST /schedule/%d/run" % int(sid)}
        with oops.quiet():
            import workmore
            workmore.decor(out, sch._more(sid))
        return out

    def r_why(h, qs, sid):   # 488
        if not sch.row(sid):
            raise bad(404, "그 예약은 없어요.")
        return sch.why_not(int(sid))

    def r_mac(h, qs):   # 491
        return {"items": mac_list()}

    def r_mac_act(h, qs):
        d = h.body()
        try:
            return mac_act(str(d.get("label") or ""), str(d.get("action") or ""))
        except ValueError as e:
            raise bad(400, str(e))
        except LookupError as e:
            raise bad(404, str(e))
        except PermissionError as e:
            raise bad(403, str(e))

    def _why_cmd(t):
        m = _C_WHY.match(t)
        return sch.why_not(int(m.group(1)))["say"] if m else None
    sch.commands.append(_why_cmd)

    def _job_pub(out, j, *a, **k):   # 487 일 머리 "3번 예약 · 매일 오전 7시"
        if isinstance(out, dict) and isinstance(j, dict):
            sid = sch.sid_of_job(j.get("id")) or sch.sid_of_job(j.get("parent"))
            r = sch.row(sid) if sid else None
            if r:
                out["sched"] = {"id": sid, "say": "%d번 예약 · %s" % (sid, r["say"])}
        return out
    hooks.post(store, "job_public", _job_pub, by="schedule")
    with oops.quiet():

        import dispatch
        def _thr_pub(out, _st, t=None, *a, **k):   # 487 줄 머리 (dispatch.thread_public(store, t))
            got = sch.by_thread().get((t or {}).get("id")) if isinstance(out, dict) else None
            if got:
                out["sched"] = got
            return out
        hooks.post(dispatch, "thread_public", _thr_pub, by="schedule")
    routes += [(r"/schedule/mac", "GET", r_mac), (r"/schedule/mac", "POST", r_mac_act),
               (r"/schedule/(\d+)/runs", "GET", r_runs), (r"/schedule/(\d+)/why", "GET", r_why)]   # sched2-1211
    routes += [(r"/schedule", "GET", r_list), (r"/schedule", "POST", r_new),
               (r"/schedule/(\d+)/(cancel|pause|resume|run)", "POST", r_act), (r"/schedule/(\d+)", "POST", r_edit)]
    with oops.quiet():
        store.agent_set(AGENT, label="플롭", commands=[{"cmd": "예약 목록", "desc": "예약해 둔 것 보기"}, {"cmd": "하루 정리", "desc": "오늘 정리를 지금 보기"}])
    sch.start()
    return sch
