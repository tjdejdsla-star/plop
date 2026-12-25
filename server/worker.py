# -*- coding: utf-8 -*-
"""받은 글을 AI 로 나누고, 일을 순서대로 AI 에게 맡겨 처리한다.

어느 AI(엔진)가 맡을 수 있는지는 설정(config.py)의 roles 가 정한다. 기본은 Claude Code 하나.
여러 엔진을 적으면 부탁마다 필요한 것과 엔진의 능력 카드를 맞춰 가장 잘할 엔진을 고른다(route.py, v1.10).
적힌 순서는 그 일을 똑같이 잘할 때 누구 먼저인지와, 고른 엔진이 없거나 한도에 닿았을 때 넘길 차례로 쓴다."""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import json, os, re, sys, threading, time, queue, unicodedata
import errno
from collections import deque
import sqlite3

import workfolders
import permmode
import request_scope
import config, doing, drawing, engines, permissions, route, rules, usage
import reallink, webphotos
import model_harness as harness
from queue_policy import Capacity, Reservations, preference, zones_clash
import codex_display
import finish, jobctl   # 완주, 멈추기와 이어 하기
import hooks   # 조각이 끼어드는 자리
try:   # handoff-1203 넘김 파일
    import handoff
except Exception:
    handoff = None
import alloc   # 12-03 분배표: 일의 모습·지난 결과·한도 빠르기로 모델과 노력 정하기
import aboutme, dropin   # 나를 기억하기, 링크·파일 던지면 알아서
try:   # plop-459 링크 분석·의도 파악·프로그램 적용·메모장
    import linkmemo
except Exception:
    linkmemo = None
try:   # 플롭-480 2단계 긴 자료는 바깥 자료함에 두고 목차만 먼저. 파일이 없으면 예전처럼 다 싣는다
    import extbox
except Exception:
    extbox = None
import offer   # 답한 뒤 '일로 맡기기'를 권할까
import talkretry   # 12-03 링크 대화 다시 답하기
import talkctx   # fast5-1223 이어 하는 대화에 아직 보내지 않은 것만
import connectors, cloud  # v1.13 바깥 연결
import keep   # 사람이 하는 일로 들리는 말은 일정이나 메모로
import schedule   # 때를 정해 둔 말은 예약으로
try:   # plop-475 대화·가벼운 부탁 소리·영상·그림 출력
    import mediaout
except Exception:
    mediaout = None
import chromegate   # super-end-1225 사용자의 Chrome 에서 결제·제출·올리기 앞에 서는 문
import outgate   # 1.15 끝난 일 보고 문지기
try:
    from voice import short as _short   # voice-1203: 목록 한 줄 제목을 낱말 경계에서 자르고 '…'
except Exception:
    def _short(s, n=30):
        return str(s or "")[:n]
from engines.base import Req, reset_in
try:
    import limitwatch   # plopfix-336 한도가 모자랄 때: 주의, 미리 다른 AI 로, 재작업 목록. 파일이 없으면 예전처럼 한다
except ImportError:
    limitwatch = None
try:
    import held as heldbox   # 플롭-481 한도·꺼짐 동안 온 말을 받아 두었다가 풀리면 정리해서 차례로. server 가 install 해야 켜진다
except ImportError:
    heldbox = None
try:
    import askmany   # 여러 AI 에게 같이 묻기. 파일이 없으면 예전처럼 한 AI 가 답한다
except ImportError:
    askmany = None
try:
    import estimate   # 시작 전에 걸릴 시간·사용 한도 어림. 파일이 없으면 어림 없이 간다
except ImportError:
    estimate = None
try:
    import brief   # brief-523 새로 만들기 일만 시작 전 다섯 줄 브리프·곁가지 거르기 카드. 파일이 없으면 예전처럼 바로 간다
except ImportError:
    brief = None
from store import FIX_TOPIC, RECOVER_AGAIN, UNSURE_KIND, tool_brief, topic_of  # plopfix-88: 주제 묶기
import py_compile, subprocess


def _uses_of(it):
    """나누는 AI 가 적은 것에서 jobs.uses 칸에 둘 글: 꼭 필요한 것(web·see·hear·long·hands)에 손맛(feel)·위험(risk) 표시를 덧붙인다 (12-03 분배표)."""
    out = [u for u in (it.get("uses") if isinstance(it.get("uses"), list) else []) if u in route.USES]
    if it.get("feel") is True:
        out.append("feel")
    if it.get("risk") in (True, "high"):
        out.append("risk")
    return ",".join(out) or None
try:
    import runlive, fixws   # 12-03 다시 켜도 돌던 AI 이어받기, 플롭 고치기 일마다 사본에서 고치고 합치기. 파일이 없으면 예전처럼
except Exception:
    runlive = fixws = None
try:
    import worksite   # site-1210 모든 코드 일 각자 자리(git worktree)·검토 통과 뒤 합치기·되돌리기. 파일이 없으면 예전처럼
except Exception:
    worksite = None
try:
    import jobsbox   # sandbox-1203 고치기 일을 macOS 샌드박스 안에서 (사본만 쓰기 허용). 파일이 없으면 예전처럼
except Exception:
    jobsbox = None
try:
    import verify   # verify-1203 검토 AI 가 직접 돌려 보고(시험·빌드·화면) 판정. 파일이 없으면 예전처럼 읽기만 하는 검토
except Exception:
    verify = None
try:
    import dispatch as _disp   # 한 줄 나누기: 프로젝트 카드와 줄 (없으면 예전 주제 이름표만)
except Exception:
    _disp = None
try:
    import ramgate   # 램 문지기 (v1.11.4). 파일이 없으면 램은 안 보고 예전처럼 한다
except ImportError:
    ramgate = None
try:
    import find, sessions   # 찾기와 세션 현황 (v1.12). 파일이 없으면 예전처럼 한다
except ImportError:
    find = sessions = None

HERE = os.path.dirname(os.path.abspath(__file__))
DATA = os.environ.get("PLOP_DATA") or os.path.join(HERE, "data")
WORK_DIR = config.work_dir()
TALK_STAY = 10 * 60  # 이 시간 안에 이어진 말은 방금 답한 AI 가 받는다. 찾아 둔 것과 말투가 이어진다
TALK_KEEP = 30 * 60  # 이 시간 안에 이어 물으면 같은 대화로 잇는다
# talkfast-1203 켜 둔 Claude 는 지시문을 바꿀 수 없어서, 현황과 이번 말에만 붙는 지시는 받은 말 앞에 붙인다
WARM_STATUS = "받은 말 바로 앞의 [지금 plop 현황]"
LIMIT_PAUSE = 15 * 60
try:   # credit-1210
    from engines.base import billing as _billing, BILLING_PAUSE as _BILLING_PAUSE
except Exception:
    _billing, _BILLING_PAUSE = (lambda _b: False), 6 * 3600


def _spent(sec):
    """5400 → "1시간 30분 안에" """
    m = max(1, int(sec) // 60)
    return " ".join(x for x in ("%d시간" % (m // 60) if m >= 60 else "", "%d분" % (m % 60) if m % 60 else "") if x) + " 안에"


OFFLINE_SEC = 10   # 대화 AI 가 이만큼 말이 없으면 인터넷이 끊겼는지 본다


def _offline(eng):
    with oops.quiet():
        return eng.offline()
    return False


def _unreached(eng, result):
    if result.get("offline"):
        return "인터넷에 연결되지 않아 %s 에 닿지 못했어요. 연결을 확인하고 다시 해 주세요." % eng.label
    return "%s 에 닿지 못했어요. 켜져 있는지 확인해 주세요." % eng.label


def _fail_tail(result, got):
    """credit-1210 실패 까닭 꼬리. 내부 이름(success·error_during_execution)은 숨기고, AI 가 남긴 짧은 오류 글이 있으면 그 첫 줄만."""
    if not got:
        return ""
    sub = str(result.get("subtype") or "")
    line = next((l.strip() for l in str(result.get("text") or "").splitlines() if l.strip()), "")
    if line and len(line) <= 160 and not re.match(r"\[(?:단계|검토)", line):   # 단계 표시로 시작하면 오류 글이 아니라 하던 말이다
        return " (" + line + ")"
    if sub == "error_max_turns":
        return " (주고받는 횟수 한도에 닿았어요)"
    return ""

# Apple 보안 창이 떠서 Mac 앞에서만 누를 수 있는 것. (v1.8: 앱 열기·화면 찍기·AppleScript 는 "Mac 화면과 앱 다루기" 종류로 옮겨 기억할 수 있게 함)
MAC_PAT = re.compile(r"\bsecurity\s+(find|add|delete|unlock)|\btccutil\b|System (Settings|Preferences)|keychain", re.I)
INSTALL_PAT = re.compile(r"\b(brew|npm|pnpm|yarn|pip3?|pipx|uv|gem|cargo|go)\s+(install|add|i)\b|\bnpx\b|\bclaude\s+(mcp\s+add|plugin)|\bcurl\b[^|]*\|\s*(ba)?sh|\bmas\s+install", re.I)
SEND_PAT = re.compile(r"\bgit\s+push\b|\bscp\b|\brsync\b.*:|\bcurl\b.*(-d|--data|-F|--form|-T|-X\s*(POST|PUT))|\bmail\b|\bsendmail\b|\bgh\s+(pr|issue|release)\s+create", re.I)
# 화면을 다루는 도구의 동작 이름 → 쉬운 말 (카드에 도구 이름 대신 보인다)
MCP_ACTS = [(r"screenshot|capture|snapshot|zoom", "화면을 찍어 보려고 해요"), (r"evaluate|script|javascript", "화면 안의 값을 읽거나 바꾸려고 해요"),
            (r"upload", "파일을 올리려고 해요"), (r"navigate|new_page|open|goto|tabs_create", "페이지를 열려고 해요"),
            (r"click|press|tap|hover|drag|scroll", "화면을 누르거나 움직이려고 해요"), (r"type|fill|input|key|form", "글자를 넣으려고 해요"),
            (r"close", "창을 닫으려고 해요"), (r"list|get|read|find|search|console|network|wait|context", "화면의 내용을 읽으려고 해요")]
TCC_PAT = re.compile(r"Operation not permitted|not authorized to send Apple events|not allowed assistive access|User interaction is not allowed", re.I)


MUTE_SEC = 300   # 플롭-363 넘길 AI 가 있는 Gemini 등이 이만큼 조용하면 넘긴다 (긴 글 220줄을 쓸 때 70초 조용한 것을 재고 정함)


def timeout(role):
    return int((config.get().get("timeouts") or {}).get(role) or {"plan": 90, "plan_local": 25, "talk": 180, "quick": 600}.get(role, 3 * 3600))


MARK_TASK, MARK_FB, MARK_KEEP, MARK_WHEN = "[일로 넘김]", "[플롭 피드백]", "[적어 두기]", "[예약]"
ATT_MARK = "\n\n[첨부]\n"  # server.save_files 가 받은 글 끝에 붙이는 첨부 덩어리의 표시


def room_of(hint):
    """room-1217 대화 차례의 hint "room:이름" → 이름 (아니면 "")."""
    return hint[5:].strip() if isinstance(hint, str) and hint.startswith("room:") else ""
MARKS = (MARK_TASK, MARK_FB, MARK_KEEP, MARK_WHEN)


_CHANGED = re.compile(r"예약을 바꿨어요\. \d+번\.")


# 플롭-512: 작은 AI(로컬 모델)가 넘김 줄을 지시문 꼴 그대로 `…` 로 감싸거나 **…**·"- " 를 붙여 쓰면 넘김 줄로 못 알아봐
# 말풍선에 그대로 남고 일로도 안 올라갔다. 줄 전체를 감싼 꾸밈만 벗긴다("`[일로 넘김]` 줄이 보여요"처럼 표시를 말하는 줄은 그대로).
_MARK_LEAD = re.compile(r"^(\s*)(?:[-*+•>]\s+)?(`+|\*\*|__)?\s*")
_EMPTY_FENCE = re.compile(r"(?m)^[ \t]*(```|~~~)[\w-]*[ \t]*\n[ \t]*\1[ \t]*$\n?")


def unwrap_marks(text, tail=False):
    """줄 전체를 감싼 넘김 줄(`[일로 넘김] …`·**[일로 넘김] …**·- [일로 넘김] …)을 맨 넘김 줄로 바꾼다.
    tail=True(글자가 늘어나는 중)면 마지막 줄은 닫는 꾸밈이 아직 안 왔거나 표시의 앞부분("`[일로")만 와도 벗긴다."""
    lines = str(text or "").split("\n")
    for i, line in enumerate(lines):
        m = _MARK_LEAD.match(line)
        rest, wrap, last = line[m.end():].rstrip(), m.group(2) or "", tail and i == len(lines) - 1
        if m.end() == len(m.group(1)) or not rest.startswith("["):
            continue   # 꾸밈이 없거나(cut_marks 가 그대로 알아봄) 표시로 시작하지 않는 줄
        bold = next((k for k in MARKS if wrap in ("**", "__") and rest.startswith(k + wrap)), None)
        if wrap and rest.endswith(wrap) and wrap not in rest[:-len(wrap)]:
            rest = rest[:-len(wrap)].rstrip()
        elif bold:   # **[일로 넘김]** 맡길 내용: 굵은 표시 머리
            rest = bold + rest[len(bold) + len(wrap):]
        elif wrap and not last:
            continue   # 닫는 꾸밈이 줄 끝에 없다: 표시를 말하는 줄
        if any(rest.startswith(k) for k in MARKS) or (last and any(k.startswith(rest) for k in MARKS)):
            lines[i] = rest
    return "\n".join(lines)


def cut_marks(text):
    """답에서 `[일로 넘김] 내용`·`[플롭 피드백] 내용`·`[적어 두기] 내용`·`[예약] 언제 | 할 일` 줄을 뗀다 → (보일 답, [(표시, 내용)]). 표시만 있는 줄의 내용은 ""(받은 말 그대로)."""
    keep, cuts = [], []
    for line in unwrap_marks(text).split("\n"):
        s = line.strip()
        m = next((m for m in MARKS if s.startswith(m)), None)
        if m:
            cuts.append((m, s[len(m):].strip(" :·-")))
        else:
            keep.append(line)
    ans = "\n".join(keep)
    if cuts:   # 넘김 줄만 들어 있던 코드 칸(```)은 빈 칸으로 남기지 않는다
        ans = _EMPTY_FENCE.sub("", ans)
    return ans.strip(), cuts


def first_mark(shown):
    """늘어나는 답이 넘김 줄로 시작했으면 그 표시."""
    head = unwrap_marks(str(shown or "").lstrip(), tail=True)
    return next((m for m in MARKS if head.startswith(m)), None)


def hide_marks(shown):
    """글자가 늘어나며 보이는 답에서 넘김 줄(다 온 뒤 cut_marks 가 뗀다)과 그 줄이 될 "[", "[일로" 를 가린다."""
    shown = unwrap_marks(str(shown or "").lstrip(), tail=True)
    while first_mark(shown):   # 맨 앞에 온 넘김 줄은 그 줄만 가리고, 뒤에 오는 답은 보인다
        shown = shown.partition("\n")[2].lstrip()
    shown0 = shown
    cut = min([i for i in (shown.find("\n" + m) for m in MARKS) if i >= 0] or [len(shown)])
    shown = shown[:cut]
    head, _, tail = shown.rpartition("\n")
    if tail.strip() and any(m.startswith(tail.strip()) for m in MARKS):
        shown = head
    last = shown.rsplit("\n", 1)[-1].strip()
    if len(shown) < len(shown0) and "\n" in shown and re.fullmatch(r"(```|~~~)[\w-]*", last) and shown.count(last[:3]) % 2:
        shown = shown.rsplit("\n", 1)[0]   # 넘김 줄을 감싸려고 연 코드 칸(```)도 함께 가린다
    return shown.rstrip()


RELAY = "일로 맡겼어요 · "   # 답할 것 없이 맡기기만 한 말의 답 자리에 적는 줄
_ACK = re.compile(r"(?:[^\n.!?]{0,20}[.!] ?)?[^\n.!?]{0,80}게요[.! ]*")   # 넘긴다고 받아 말하는 한 문장("표지를 다시 만들게요.", "네, 표지를 다시 만들게요.")




def _fell(eng, got):
    """앞 AI 가 답하지 못한 까닭 (답한 AI 옆에 적는 한 줄의 앞부분)."""
    if got == "next_login":
        return "%s 로그인이 풀려" % eng.label
    return "%s 한도에 닿아" % eng.label if got == "next_limit" else "%s 답하지 못해" % route._ga(eng.label)


_SHOWS = re.compile(r"[^\n]{0,60}(?:이에요|예요|찾았어요|보여\s*드릴게요|준비했어요|띄웠어요)[.! ]*")   # "네 곳의 사진이에요."
WEB_TOOLS = ("WebSearch", "WebFetch", "search_web", "web_search")   # AI 마다 인터넷에서 찾는 도구의 이름
_LOOK = re.compile(r"(?:찾아|검색|조사|알아)\s*(?:서\s*)?(?:좀\s*)?(?:봐|보[라고세]|볼래|해|줘|달라|주[세라])")   # 지금 찾아 달라고 시키는 말
_NAMES = re.compile(r"\*\*([^*\n]{1,40})\*\*|\[([^\]\n]{1,40})\]\(https?:")


def _acking(shown):
    """여기까지 온 글이 받아 말하는 한 문장이거나 그 앞부분인가."""
    return bool(_ACK.fullmatch(shown) or _ACK.fullmatch(shown + "게요"))


def _josa_fix(word, rest):
    """word 뒤에 붙은 rest 의 첫 조사(은/는·이/가·을/를·과/와)를 word 받침에 맞춘다."""
    last = word[-1:] if word else ""
    if not ("가" <= last <= "힣"):
        return rest
    has = (ord(last) - 0xAC00) % 28 != 0
    for a, b in (("은", "는"), ("이", "가"), ("을", "를"), ("과", "와")):
        if rest[:1] in (a, b) and rest[1:2] not in ("다", "며", "고", "라"):   # "이다"·"이며" 같은 말은 그대로 둔다
            return (a if has else b) + rest[1:]
    return rest


def marker_note(text, hit, names):
    """[단계 N] 표시 뒤 진행 안내. AI 가 표시를 문장 속 낱말로 쓰면("[단계 1]은 이미 …") 표시만 떼서
    "은 이미 …" 처럼 잘리던 것을, 표시 자리에 단계 이름을 넣어 그 줄을 살린다. names: {"1": "단계 이름"}."""
    after = text[hit.end():]
    start = text.rfind("\n", 0, hit.start()) + 1
    if not text[start:hit.start()].strip() and after[:1] in ("", "\n", "\r", " ", "\t"):
        return after.strip()   # 표시가 줄 머리에 따로 있다: 그 뒤 글이 안내
    end = text.find("\n", hit.end())
    line = text[start:] if end < 0 else text[start:end]
    out, pos = "", 0
    for m in re.finditer(r"\[단계\s*(\d+)\]", line):
        name = names.get(m.group(1)) or "%s단계" % m.group(1)
        out += line[pos:m.start()] + name
        pos = m.end()
        rest = _josa_fix(name, line[pos:])
        line, pos = line[:pos] + rest, pos
    return (out + line[pos:]).strip()


# 플롭 자체를 고쳐 달라는 부탁 (1.11.5): 적어만 두지 않고 바로 '플롭 고치기' 일로 돌린다
PLOPFIX_TAG = "[플롭 고치기] "
def _fix_prompt(name):
    """plop 고치기 안내 파일을 채우기 없이 읽는다(data/prompts 에 같은 이름이 있으면 그것). 첫 줄 <!-- --> 설명은 뺀다."""
    for d in (os.path.join(DATA, "prompts"), os.path.join(HERE, "prompts")):
        try:
            with open(os.path.join(d, name), encoding="utf-8") as f:
                t = f.read()
        except OSError:
            continue
        if t.startswith("<!--"):
            t = t.split("-->", 1)[-1].lstrip("\n")
        return t.rstrip("\n")
    return ""


def app_src():
    """앱 원본 자리(config app_src, 기본 plop 폴더 옆 plop-ios). 없으면 None."""
    p = config.app_src_path()
    return p if os.path.isdir(p) else None


def plopfix_guide():
    """[플롭 고치기 일] 안내: prompts/plopfix.md + 앱 원본이 있으면 prompts/plopfix_app.md."""
    g = "\n\n" + _fix_prompt("plopfix.md")
    app = app_src()
    if app:
        g += "\n" + _fix_prompt("plopfix_app.md").replace("{app}", app)
    return g.replace("{drafts}", config.drafts())

PLOPFIX_WS = """
- (12-03 사본에서 고치기) 이 일은 plop 원본({live})이 아니라 이 일만의 사본 {here} 에서 고친다. 위의 'plop 코드 자리'도 이 사본이다. 원본은 직접 고치지 않는다(다른 plop 고치기 일도 각자 사본에서 동시에 고치는 중이다).
- 반영할 때 plop 이 사본에서 바뀐 줄만 원본에 합치고(다른 일이 바꾼 줄은 그대로), 원본에 .bak 사본도 plop 이 만든다. 사본 안에 .bak 파일은 만들지 않는다. 파일을 통째로 새로 써도 되지만 고칠 곳만 고치면 합치기가 겹칠 일이 줄어든다.
- 시험은 사본에서 돌린다(cd {here} && PLOP_RAM_GATE=0 python3 tests/…). 시험 서버를 켤 때는 PLOP_DATA 를 임시 폴더로 준다. 실제 상태·작업·폴더 확인은 127.0.0.1:8787의 /state, /jobs/번호, /workfolders로 한다. 실제 DB에 Store를 만들면 작업 상태가 바뀔 수 있다.
- Mac·웹 작업실 화면은 별도 서버 없이 같은 예시 데이터로 비교한다. `node "{here}/tools/appshot.mjs" "{shots}" 전 "작업실" web "{live}/web/index.html" --fixture workbench --w 1440 --h 900`를 쓰고, 후는 '전'을 '후'로, 화면 경로를 "{here}/web/index.html"로 바꾼다. 예시 데이터로 확인한 화면이라고 표시한다.
- 화면(web)을 고쳤으면 전후 실제 화면을 찍는다(지시문 '앱 화면 전후'). 전은 원본 {live}/web/index.html, 후는 사본 {here}/web/index.html 을 같은 방법으로 찍는다. 예: `node {here}/tools/appshot.mjs {shots} 전 "홈" web "{live}/web/index.html#demo"` (html 을 #demo 로 열면 개인 자료 없는 예시 화면이다. 바뀐 곳이 보이게 --js 로 그 화면을 연다. 서버 자료가 있어야 보이는 것은 PLOP_DATA 임시 폴더로 켠 시험 서버 주소를 web 에 준다).
- 서버 코드를 고쳤으면 다시 켜기는 plop 이 합친 뒤 스스로 한다. 다시 켜도 돌던 다른 일은 끊기지 않는다."""
# plopfix-341: 앱·웹 화면을 고쳤는데 전후 사진이 없으면 같은 대화에서 한 번만 더 찍게 한다
UI_FILE = re.compile(r"\.(swift|storyboard|xib|metal|html?|css|scss|vue|svelte|jsx|tsx)$", re.I)
UI_SKIP = re.compile(r"/(drafts|_정리대기|tests?|reports|notes)/")
SHOT_ASK = ("[전후 화면] 앱이나 웹의 화면을 고쳤는데 고친 뒤 실제 화면 사진이 없다. 지시문의 '앱 화면 전후' 대로 지금 찍어라. "
            "전 사진이 없으면 고치기 전 코드(원본·사본·git 의 앞 판)로 다시 열어 찍고, 되돌릴 수 없으면 후만 찍는다. 코드는 더 고치지 않는다. "
            "찍은 사진을 Read 로 열어 바뀐 곳이 보이는지 확인한다. 끝맺는 줄(요약: 등)은 다시 쓰지 않는다. "
            "화면 모습이 바뀌지 않는 고침이었으면 '화면 바뀜 없음' 한 줄만 답한다. 찍을 수 없었으면 '못 한 것: 전후 화면 (까닭, 쉬운 말)' 한 줄만 답한다.")


def edits_ui(name, ti):
    """이 도구 부름이 앱·웹 화면 코드를 고치는 것인가 (새로 쓰는 Write 는 결과물일 때가 많아 세지 않는다)."""
    ti = ti or {}
    p = str(ti.get("file_path") or ti.get("path") or ti.get("TargetFile") or ti.get("absolute_path") or "")
    return bool(re.search(r"edit|replace|patch", str(name or ""), re.I) and UI_FILE.search(p) and not UI_SKIP.search(p))


FIX_REBASE = ("고친 것을 plop 에 합치려는데 {why}(겹친 파일: {files}). 앞서 네가 바꾼 줄은 {diff} 에 있다. "
              "새 사본 {here} 는 지금의 최신 plop 이다. 이 새 사본에 같은 뜻으로 다시 얹고(다른 일이 바꾼 줄은 살린다), 관련 시험을 다시 돌린 뒤 같은 형식(요약: / 파일:)으로 끝맺어라.")

# plopfix-334: 플롭 고치기 일이 손댈 곳을 제목과 원문에서 어림한다. 구역이 겹치는 일끼리만 차례를 기다리고 나머지는 동시에 돈다.
# 구역 이름은 ':' 로 이어 큰 구역이 작은 구역을 품는다(plop > plop:web > plop:web:list). 어림이 안 되면 전체(plop)를 잡는다.
# shortcut: 낱말 규칙이라 빗나갈 수 있다(그래서 위 안내로 찾아 바꾸기만 하게 한다). 자주 빗나가면 나누는 AI 가 구역을 적게 바꾸기
FIX_ZONES = (
    ("plop:web:drop", r"물방울|방울|셰이더|굴절|물결|떨림"),
    ("plop:web:list", r"목록|홈|첫 화면|할 일|폴더|진척|스크롤|사이드바"),
    ("plop:web:talk", r"대화|말풍선|글 칸|입력|채팅"),
    ("plop:web:job", r"상세|결과|끝남|끝난 일|열어 보기|보고"),
    ("plop:web:set", r"설정|사용량"),
    ("plop:server", r"서버|일꾼|동시|한도|사용량|엔진|모델|알림|예약|지시문|기능|합치|나누|분류|자동|기록|저장|다시 켜|재작업|시험|연결|권한|확인 카드|묻"),
)
FIX_WEB = r"화면|웹|표시|보이|단추|버튼|색|글자|글씨|애니메이션|잘림|창|아이콘|모양|디자인|앱"
APP_HOLD = os.path.join(config.app_src_path(), ".install-hold")   # 있는 동안 앱 원본은 고치지 않고 drafts 에 적기만 한다 (plop-ios/CLAUDE.md)


def fix_zones(text):
    zs = [z for z, pat in FIX_ZONES if re.search(pat, text)]
    if not any(z.startswith("plop:web") for z in zs) and re.search(FIX_WEB, text):
        zs.append("plop:web")
    if any(z.startswith("plop:web") for z in zs) and not os.path.exists(APP_HOLD):
        zs.append("plop:app")   # 앱 원본을 직접 고치는 때: 빌드가 부딪치지 않게 화면 일은 한 번에 하나
    return tuple(zs) or ("plop",)




HOOKS = hooks.known("worker", hooks.table(("read_prompt",)))   # hooks.post(worker, "read_prompt", fn(text, name))


def read_prompt(name):
    """지시문을 읽고, 조각이 붙인 덧붙임(hooks)까지 더한다."""
    text = _read_prompt_core(name)
    if HOOKS["read_prompt"]["post"]:
        text = hooks.run_post(HOOKS, "read_prompt", text, name)
    return text


def prompt_parts(name):
    """지시문 파일을 `<!-- 이름 -->` 줄마다 나눈다. → {이름: 글}"""
    parts = re.split(r"^<!-- (\w+) -->\n", read_prompt(name), flags=re.M)
    return {k: text.strip("\n") for k, text in zip(parts[1::2], parts[2::2])}


def model_note(eng, model):
    """일을 맡은 모델에 맞춰 지시문 끝에 덧붙이는 말(prompts/models.md): 거들어야 하는 만큼 한 덩이, 계열마다 한 덩이. 맞는 것이 없으면 ""."""
    parts = prompt_parts("models.md")
    keys = [("", "some", "more")[route.help_level(eng, model)]] + route.words_in(eng, model)
    got = [parts[k] for k in keys if k in parts]
    return "\n\n[이 일을 할 때]\n" + "\n".join(got) if got else ""


def talk_prompt(eng, model, more=""):
    """대화 지시문. 가벼운 모델과 가운데 모델에게는 답하기 전에 챙길 것을 더 일러 준다. 센 모델은 스스로 하니 얽매지 않는다.
    more: 지금 할 수 있는 것에 따라 붙는 글(그림 그리기)."""
    much = route.help_level(eng, model)
    aid = read_prompt("talk_light.md") if much else ""
    if much == 1:   # 가운데 모델은 스스로 넉넉히 찾는다. 더 찾으라고 하면 답만 늦어진다
        aid = aid.split("[더 찾아보기]")[0]
    return (read_prompt("talk.md") + more + aid).replace("{status}", WARM_STATUS)


def _read_prompt_core(name):
    """지시문을 읽는다. data/prompts/ 에 같은 이름이 있으면 그것을 먼저 쓴다(사람마다 다른 말투를 여기에 둠).
    {owner} 같은 자리는 설정값으로 채운다."""
    for d in (os.path.join(DATA, "prompts"), os.path.join(HERE, "prompts")):
        try:
            with open(os.path.join(d, name), encoding="utf-8") as f:
                text = f.read()
            break
        except OSError:
            continue
    else:
        raise OSError("지시문 %s 이 없어요" % name)
    wd = config.home_short(WORK_DIR)
    cats = config.get().get("cats") or []
    notes = ", ".join("%s=%s" % (c.get("name"), c.get("desc")) for c in cats if isinstance(c, dict) and c.get("desc"))
    fill = {"{owner}": config.owner_text(), "{owner_name}": config.owner_name(), "{work_dir}": wd,
            "{guide}": wd + "/" + str(config.get().get("guide_file") or "CLAUDE.md"),
            "{guide_file}": str(config.get().get("guide_file") or "CLAUDE.md"),
            "{help}": os.path.join(HERE, "docs", "쓰는-법.md"),   # plop 쓰는 법. 대화 AI 가 물을 때만 읽는다
            "{workshop}": config.workshop(), "{drafts}": config.drafts(),
            "{trash}": wd + "/" + str(config.get().get("trash") or "_정리대기"),
            "{cat_notes}": ("(%s, 그 밖은 %s)" % (notes, config.get().get("default_cat") or "작업실")) if notes else "",
            "{report_rule}": outgate.prompt_rule(),
            "{here}": config.home_short(HERE)}   # plop 코드 자리(tools/newapp 등)   # 1.15 보고 수준(초급자·중급자·고급자)
    for k, v in fill.items():
        text = text.replace(k, v)
    return text


def extract_json(text):
    text = text.strip()
    text = re.sub(r"^```(?:json)?\s*|\s*```$", "", text)
    a, b = text.find("{"), text.rfind("}")
    if a < 0 or b <= a:
        raise ValueError("no json")
    return json.loads(text[a:b + 1])


def describe_ask(tool_name, tool_input, work_dir=WORK_DIR):
    """Claude Code 의 허락 요청을 일상어 카드로 바꾼다. (kind, title, what, mac)"""
    ti = tool_input or {}

    def short(p):
        p = str(p or "")
        home = os.path.expanduser("~")
        if p.startswith(work_dir + "/"):
            return p[len(work_dir) + 1:]
        return p.replace(home, "~", 1) if p.startswith(home) else p

    if tool_name in ("Edit", "MultiEdit", "NotebookEdit"):
        return "파일", "파일을 고쳐도 될까요", short(ti.get("file_path") or ti.get("notebook_path")) + " · 고치기 전 내용은 AI 가 알고 있어 되돌릴 수 있어요.", False
    if tool_name == "Read":
        return "파일", "작업 폴더 밖의 파일을 읽어도 될까요", short(ti.get("file_path")), False
    if tool_name == "Write":
        return "파일", "파일을 새로 쓰거나 덮어써도 될까요", short(ti.get("file_path")) + " · 이미 있는 파일이면 내용이 바뀝니다.", False
    if tool_name == "Bash":
        cmd = str(ti.get("command") or "")
        # 명령 글자는 카드의 detail 로 따로 간다. 여기는 무엇을 하려는지 한 줄만
        what = permissions.plain_say(ti.get("description")) or " · ".join(permissions.explain("command", tool_name, ti, work_dir)["does"][:2]) or "Mac 에서 명령을 하나 실행해요."
        if MAC_PAT.search(cmd):
            return "Mac에서 직접", "Mac 화면에 허용 창이 뜰 수 있어요", what + " · Apple 보안 창은 Mac 앞에서만 누를 수 있어요.", True
        if INSTALL_PAT.search(cmd):
            return "설치", "프로그램을 설치해도 될까요", what, False
        if SEND_PAT.search(cmd):
            return "보내기", "바깥으로 보내도 될까요", what + " · 보낸 것은 되돌리기 어려워요.", False
        return "명령", "이 명령을 실행해도 될까요", what, False
    if tool_name in ("WebFetch", "WebSearch"):
        return "명령", "인터넷에서 찾아봐도 될까요", str(ti.get("url") or ti.get("query") or "")[:160], False
    if tool_name.startswith("mcp__"):
        parts = tool_name.split("__")
        name = parts[1] if len(parts) > 1 else tool_name
        act = parts[2] if len(parts) > 2 else ""
        low = name.lower()
        if "gemini" in low:
            return "보내기", "Gemini 에게 물어봐도 될까요", "내용 일부가 Google 로 전달됩니다.", False
        if any(k in low for k in ("computer", "chrome", "browser", "playwright", "devtools")):
            where = "크롬 창에서" if ("chrome" in low or "devtools" in low) else ("Mac 화면에서" if "computer" in low else "브라우저에서")
            did = next((w for pat, w in MCP_ACTS if re.search(pat, act, re.I)), "화면을 다루려고 해요")
            target = str(ti.get("url") or "")[:80]
            return "명령", "Mac 화면이나 브라우저를 다뤄도 될까요", "%s %s%s" % (where, did, (" · " + target) if target else ""), False
        return "명령", "연결된 도구를 써도 될까요", "연결해 둔 도구 '%s' 를 쓰려고 해요%s" % (name, (" (" + act + ")") if act else ""), False
    return "명령", "이 동작을 해도 될까요", tool_name, False



# 12-03 사용자 "결과 사진이 왜 안 보이냐"(일 353): AI 가 "파일: [이름](file:///Users/…)" 처럼 마크다운 링크·file:// 주소·%인코딩으로
# 적으면 경로를 못 찾아 결과 화면에 아무것도 안 떴다. 어떤 AI 가 어떤 꼴로 적든 진짜 경로로 풀어 읽는다.
def result_path_text(cand):
    """'파일:' 줄의 값에서 경로만 꺼낸다: 링크 [이름](주소)·<주소>·`주소`·file://·%XX·~ 를 푼다."""
    from urllib.parse import unquote
    s = str(cand or "").strip().strip("`\"' ")
    m = re.search(r"\]\(\s*<?([^)>]+?)>?\s*\)", s)   # [이름](주소)
    if m:
        s = m.group(1)
    s = s.strip().strip("<>").strip("`\"' ")
    if s.lower().startswith("file://"):
        s = s[7:]
        if s.lower().startswith("localhost/"):
            s = s[9:]
    if "%" in s:
        with oops.quiet():
            s = unquote(s)
    s = os.path.expanduser(s) if s.startswith("~") else s
    return unicodedata.normalize("NFC", s.rstrip(".,;:)"))


def result_path_find(cand):
    """풀어 낸 경로가 있으면 그 진짜 경로. 없으면 작업실·시안 폴더에서 같은 이름의 파일을 한 번 찾아본다(한 개일 때만)."""
    full = cand if os.path.isabs(cand) else os.path.join(WORK_DIR, cand)
    if os.path.exists(full):
        return full
    name = os.path.basename(cand)
    if not name or "." not in name:
        return None
    hits = []
    for rel in (config.drafts(), config.workshop()):
        p = os.path.join(WORK_DIR, rel, name)
        if os.path.isfile(p) and p not in hits:
            hits.append(p)
    return hits[0] if len(hits) == 1 else None


NO_AI = "아직 연결된 AI 가 없어요. 설정 > AI 에서 하나를 설치하고 로그인한 뒤 다시 보내 주세요."   # 처음 쓰는 사람이 AI 없이 보냈을 때
LACK = {"web": "인터넷을 찾아볼 수 있는 AI 가 없어서 하지 못했어요. 설정 > AI 에서 Claude 나 Gemini 를 연결한 뒤 다시 시켜 주세요.",   # 내 컴퓨터의 AI 만 쓰는 사람
        "see": "그림을 볼 수 있는 AI 가 없어서 하지 못했어요. 설정 > AI 에서 Claude 나 Gemini 를 연결한 뒤 다시 시켜 주세요."}


class Worker:
    def __init__(self, store, plop_url):
        self.store = store
        self.plop_url = plop_url
        self.hooks = hooks.known("worker", hooks.table(("_run_one", "first_note")))   # c2-1210 끼울 자리: hooks.around(<일꾼>, "_run_one", fn(다음, jid, ...))
        self.plan_q = queue.Queue()
        self.plan_runs = {}
        self.councils = set()    # 다른 큰 AI 와 계획을 함께 보고 있는 일. 다 보면 스스로 줄에 선다 (_council_run)
        self.council_room = threading.BoundedSemaphore(4)
        self.talk_q = queue.Queue()
        self.drops = {}          # 설명 없이 던진 주소·파일: 답 번호 → dropin.look() 의 결과
        self.web_seen = deque(maxlen=60)   # 대화 AI 가 방금 인터넷에서 찾은 글 (때, 글)
        self.handed, self.later = {}, {}   # 대화 AI 가 말에서 가른 일들(답 번호 → 일)과 그것이 정해지면 부를 것(after_hand)
        self._tlock, self._tbusy = threading.Lock(), {}   # talkfast-1203 지금 답하는 중인 대화(sid → 시작 시각)
        self.amends = {}         # 하는 중에 뒤 요청이 바꾼 일: 일 번호 → 고칠 말 (멈춘 뒤 다시 줄에 선다)
        self.pauses = set()      # 잠시 멈추라고 해서 끊고 있는 일 (멈춘 뒤 하던 데서 이을 수 있게 줄에 세워 둔다, jobctl)
        self.stopping = False    # plop 을 끄는 중: 끊긴 실행을 사용자가 그만둔 것으로 읽지 않게
        self.switches = {}       # cfgnow-1203 하는 중에 맡을 AI·모델·노력을 바꾼 일: 일 번호 → 바꾼 설정 (멈춘 뒤 바뀐 설정으로 이어 한다)
        self.active = {}         # 지금 하는 일들: 일 번호 → {"run": 마지막 실행, "runs": 지금 도는 실행들, "cancel": 그만두라 했는가, "engine": 엔진 이름, "quick": 가벼운 일, "thread": 스레드, "code": 코드 구역}
        self.wait_reasons = {}   # plopfix-313: 줄에서 기다리는 일 번호 → 왜 기다리는지 한 줄
        self.lock = threading.RLock()
        self.plock = threading.RLock()   # 프로젝트의 다음 걸음은 한 번에 하나씩 (v1.11)
        self._finishing = set()   # 마무리 보고를 쓰는 중인 프로젝트(plock 밖에서 쓴다)
        self.ram_hold = 0        # 램이 위험해 아무 일도 못 시작하고 기다리기 시작한 시각 (v1.11.4)
        self.ram_since = 0       # 램이 모자라기 시작한 시각 (화면에 "13:20 부터")
        self.ram_last = "ok"
        self.wake = threading.Event()
        self.paused_until = 0    # 일할 수 있는 AI 가 하나도 없어 모두 쉬는 때
        rest = store.get("limit_rest")
        self.resting = {int(k): v for k, v in rest.items()} if isinstance(rest, dict) else {}   # 한도에 걸려 혼자 쉬는 일: 일 번호 → {"until", "want", "followup"}
        self.cool = {}           # 엔진 이름 → 이 시각까지는 쉬게 둔다 (한도에 닿았을 때)
        self._restore_cool()     # plopfix-313: 서버 재시작 직후에도 이미 소진된 Claude 한도를 바로 반영한다
        mc = store.get("model_cool") or {}   # "엔진:모델" → 이 시각까지 그 모델만 쉬게 둔다 (Fable 한도처럼 모델마다 따로인 한도, 1.11.5)
        self.mcool = {k: float(v) for k, v in (mc.get("until") or {}).items()} if isinstance(mc, dict) else {}
        self.mdefault = dict(mc.get("default") or {}) if isinstance(mc, dict) else {}   # 엔진 이름 → 모델을 안 적었을 때 실제로 돈 모델
        self.restart_wanted = None   # 플롭 고치기 일이 서버 코드를 고쳐 다시 켜야 할 때 그 일 번호 (1.11.5)
        self.restart_since = 0       # 플롭-238: 그때부터 DRAIN 초 동안은 새 일을 꺼내지 않아 하던 일이 끝나게 한다
        self.restarting = 0          # plopfix-334: 다시 켜라고 시킨 시각. 꺼지기 전 몇 초 사이에 새 일이 출발해 바로 끊기지 않게 한다
        self.live_lock = threading.Lock()   # plopfix-334: _reclaim 과 엔진이 끝나는 순간이 엇갈리지 않게 (다른 곳에서는 잡지 않는다)
        self.passed_since = {}       # plopfix-334: 일 번호 → 구역·스레드 때문에 처음 못 나간 시각 (_dispatch 만 쓴다)
        self.adopting = {}           # 12-03 다시 켜지기 전부터 돌던 AI 를 이어받을 일: 일 번호 → (엔진, 모델)
        self._learn, self._learn_at, self._records = None, 0, {}   # 그동안의 결과로 낸 보정값 (v1.10)

    @property
    def claude(self):
        """Claude Code 실행 파일 위치 (없으면 None). /health 의 옛 항목용."""
        e = engines.get("claude")
        return e.where() if e and e.available() else None

    # ------------------------------------------------------------ 엔진 고르기
    def _candidates(self, role, size=None, want=None, cat=None):
        """(바로 쓸 수 있는 것, 한도 때문에 쉬는 것, 설정에 적힌 전체) 를 (엔진, 모델) 목록으로."""
        local_only = bool(cat) and cat in (config.get().get("local_only_cats") or [])
        ch = engines.chain(role, size=size, want=want, local_only=local_only)
        now, ready, cooled = time.time(), [], []
        for eng, model in ch:
            try:
                if not eng.available():
                    continue
            except Exception as exc:
                oops.note(exc)
                continue
            (cooled if self.cool.get(eng.name, 0) > now else ready).append((eng, model))
        return ready, cooled, ch

    def small(self, role="plan", cat=None):
        """한 줄 정리·보고 다듬기처럼 글 한 번으로 끝나는 작은 일을 맡길 (AI, 모델) 차례. 모델은 그 AI 의 가벼운 것, 한도로 쉬는 AI 는 뺀다.
        내 컴퓨터의 AI 는 몇 분씩 걸려 다른 AI 가 없을 때만 (설정 plan_local 이 true 면 적힌 차례 그대로)."""
        out = self._candidates(role, cat=cat)[0]
        if config.get().get("plan_local") is not True:
            out = [c for c in out if c[0].auth != "local"] or out
        return [(eng, route.small_model(eng, model)) for eng, model in out]

    def _once_req(self, eng, model, prompt, limit=None, jid=None, **kw):
        """도구 없이 글 한 번으로 끝나는 물음의 주문서. 미리 켜 두는 자리와 켜는 모양이 같아야 해서 한곳에서 만든다."""
        req = Req("plan", prompt, model=model, cwd=HERE, tools="none", timeout=limit or max(timeout("plan"), 150),
                  job_id=jid, plop_url=self.plop_url, data_dir=DATA, here=HERE, **kw)
        req.once = True
        return req

    def ask_once(self, eng, model, prompt, kind="plan", limit=None, jid=None, effort=""):
        """도구 없이 글 한 번으로 끝나는 일(계획 함께 보기, 보고 다듬기, 한 줄 정리)을 묻는다. 쓴 양을 적고, 한도에 닿았으면 그 AI 를 쉬게 한다. → 결과"""
        started, res = time.time(), None
        with oops.quiet():
            for ev in eng.start(self._once_req(eng, model, prompt, limit, jid, effort=effort)).events():
                if ev["t"] == "result":
                    res = ev
        res = res or {"ok": False, "text": "", "usage": {}, "fail": "other"}
        u = dict(res.get("usage") or {}, ok=bool(res.get("ok")))
        if jid:
            self._save_job_run(jid, kind, started, u, eng.name, model, res)
        else:
            self.store.add_run(None, kind, started, u, engine=eng.name, model=model)
        if not u["ok"] and res.get("fail") == "limit":
            self._cool(eng, res)
        return res

    def _used(self):
        """모든 계정의 최근 사용률과 개별 한도 창에서 더 높은 값을 쓴다."""
        now = time.time()
        out = harness.usage_windows(self.store.get("ai_usage"), now)
        for name, c in engines.confs().items():
            if c.get("type") != "claude_code":
                continue
            pct = None
            for kind in ("five", "week"):
                rec = self.store.get(usage.limit_key(kind, name)) or {}
                if rec.get("pct") is not None and (rec.get("reset") or 0) > now:
                    pct = max(pct or 0, rec["pct"])
            if pct is not None:
                out[name] = max(out.get(name, 0), pct)
        return out

    def _learned(self):
        """그동안의 결과에서 낸 보정값 {(엔진 이름, 일의 종류|None): 값}. 1분마다 다시 센다."""
        now = time.time()
        if self._learn is None or now - self._learn_at > 60:
            out, total = {}, {}
            try:
                for r in self.store.marks_sum():
                    out[(r["engine"], r["kind"])] = route.learn_adj(r["done"], r["failed"], r["up"], r["down"])
                    t = total.setdefault(r["engine"], {"done": 0, "failed": 0, "up": 0, "down": 0})
                    for k in t:
                        t[k] += r[k]
                for name, t in total.items():
                    out[(name, None)] = route.learn_adj(**t)
            except Exception:
                out = {}
            self._learn, self._learn_at, self._records = out, now, total
        return self._learn

    def forget_learned(self):
        self._learn = None

    def _load(self):
        """(12-03) 엔진마다 요즘 하루 동안 맡은 일의 몫 {이름: 0~1}. 4개보다 적으면 비워 둔다(몇 개로 치우침을 말하지 않게). 1분마다 다시 센다."""
        now = time.time()
        if getattr(self, "_load_c", None) is None or now - getattr(self, "_load_at", 0) > 60:
            out = {}
            try:
                rows = self.store.q("SELECT engine, COUNT(*) AS n FROM jobs WHERE started > ? AND engine IS NOT NULL AND engine != '' GROUP BY engine",
                                    (now - 86400,))
                tot = sum(r["n"] for r in rows)
                if tot >= 4:
                    out = {r["engine"]: r["n"] / float(tot) for r in rows}
            except Exception:
                out = {}
            self._load_c, self._load_at = out, now
        return self._load_c

    # ---- 12-03 분배표가 보는 것들 (alloc.py): 한도 빠르기, 지난 결과, 이 일을 다시 하는 횟수
    def _recent_rate(self, kind, reset, hours=6):
        """한도 창 하나의 최근 빠르기(%/시간). 그 창의 기록이 한 시간도 안 되면 None."""
        now = time.time()
        try:
            rows = self.store.q("SELECT at, pct FROM limit_log WHERE kind=? AND reset=? AND at>? ORDER BY at", (kind, reset, now - hours * 3600))
        except Exception:
            return None
        if len(rows) < 2 or now - rows[0]["at"] < 3600:
            return None
        return max(0.0, (rows[-1]["pct"] - rows[0]["pct"]) / ((now - rows[0]["at"]) / 3600.0))

    def _pace(self):
        """구독 AI 마다 한도를 쓰는 빠르기 {엔진 이름: alloc.pace()}. 각 AI 가 스스로 알려 준 값만 쓴다. 1분마다 다시 잰다."""
        now = time.time()
        if getattr(self, "_pace_c", None) is None or now - getattr(self, "_pace_at", 0) > 60:
            out = {}
            try:
                save = route.settings()["save"]
                if route.settings().get("pace") == "off":   # 사용자 선택(12-03): 한도를 보지 않고 늘 기준표대로. 다 쓰면 예전처럼 다른 AI 가 이어받는다
                    self._pace_c, self._pace_at = {name: {"state": "ok", "off": True} for name in engines.confs()}, now
                    return self._pace_c
                au = self.store.get("ai_usage") or {}
                for name, c in engines.confs().items():
                    if c.get("type") == "claude_code":
                        wins, rc = [], {}
                        for kind, label in (("five", "5시간"), ("week", "이번 주")):
                            rec = self.store.get(usage.limit_key(kind, name)) or {}
                            if rec.get("pct") is not None and (rec.get("reset") or 0) > now:
                                wins.append({"name": label, "pct": rec["pct"], "reset": rec["reset"]})
                                if kind == "week" and name == "claude":
                                    r = self._recent_rate(kind, rec["reset"])
                                    if r is not None:
                                        rc[label] = r
                    else:
                        wins = [w for w in ((au.get(name) or {}).get("windows") or []) if isinstance(w, dict) and not w.get("group") and (w.get("reset") or 0) > now]
                        rc = None
                    if wins:
                        out[name] = alloc.pace(wins, now, recent=rc, save=save)
            except Exception:
                out = {}
            self._pace_c, self._pace_at = out, now
        return self._pace_c

    def _alloc_hist(self):
        """지난 결과를 분배표의 단계별로 모은 것 (alloc.stats). 2분마다 다시 센다. 분배표를 넣은 뒤의 기록만 쓴다(그 전에는 '다시 시킴'을 적지 않았다)."""
        now = time.time()
        if getattr(self, "_ah_c", None) is None or now - getattr(self, "_ah_at", 0) > 120:
            out = {}
            try:
                kinds, tabs = {}, {}
                for name in engines.confs():
                    eng = engines.get(name)
                    if not eng:
                        continue
                    kinds[name] = route._kind(eng)
                    tab = route.alloc_table(eng)
                    if tab:
                        tabs[kinds[name]] = tab
                out = alloc.stats([dict(r, kind=kinds.get(r["engine"])) for r in self.store.alloc_rows()], tabs)
            except Exception:
                out = {}
            self._ah_c, self._ah_at = out, now
        return self._ah_c

    @oops.give(0)
    def _redo_n(self, j):
        """이 일의 결과가 모자라 다시 하게 된 횟수 (사람이 다시 시킴, 검토 지적, 별로)."""
        return int(self.store.q("SELECT COUNT(*) n FROM marks WHERE job_id=? AND what IN ('redo','fix','down')", (j["id"],))[0]["n"])

    def _mark(self, j, eng, what):
        """일의 결과를 기록에 남긴다: 맡은 AI, 일의 종류, 그리고 그 결과를 낸 모델·분배 단계."""
        try:
            cur = self.store.job(j["id"]) or j
            pick = cur.get("pick") if isinstance(cur.get("pick"), dict) else {}
            a = pick.get("alloc") if isinstance(pick.get("alloc"), dict) and pick.get("engine") == eng.name else {}
            req = self._job_req(cur, bare=True)
            self.store.mark(eng.name, req.get("kind") or cur.get("need"), what, job_id=j["id"], model=cur.get("model") or pick.get("model"),
                            step=a.get("step"), lv=req.get("lv"), feel=bool(req.get("feel")))
        except Exception:
            self.store.mark(eng.name, self.job_kind(j), what, job_id=j["id"])
        self._ah_c = None

    def note_redo(self, jid, what="redo"):
        """끝난 일의 결과가 모자라 다시 하게 됐다고 적는다 (다음에는 한 단계 올려 하고, 같은 모습의 일을 배울 때 쓴다)."""
        with oops.quiet():
            if self.store.mark_job(jid, what):
                self._ah_c = None
                self.forget_learned()

    FELL_BY = ("cool", "wait", "short", "handoff", "chosen_rest")

    def _fell_back(self, j):
        """(12-03) 앞서 이 일을 맡은 AI 가 한도·실패 때문에 넘겨받은 AI 였나 (고른 까닭으로 본다).
        cardinfo-1210: 한 번 이어 하면 까닭이 'resume' 으로 바뀌어 넘겨받은 사실이 사라지던 것(#480~#509 Claude API 에 계속 붙음)을
        pick.fell 로 이어 적는다. 사람이 고르지 않았는데 종량제 열쇠 AI 가 맡고 있으면 그것도 넘겨받은 것으로 본다."""
        p = j.get("pick") or {}
        if p.get("fell") or str(p.get("by") or "") in self.FELL_BY:
            return True
        try:
            e = engines.get(j.get("engine") or "")
            return bool(e is not None and e.auth == "key" and not j.get("want"))
        except Exception:
            return False

    @harness.decision
    def _choose(self, role, req=None, size=None, want=None, cat=None, how="user", free=False):
        """이 부탁을 맡길 (엔진, 모델) 을 잘할 차례로 세운다. → (차례, 설정에 적힌 전체, 고른 까닭)

        req 는 route.request() 가 낸 "부탁에 필요한 것".
        want 가 있으면(사람이 고름, 하던 대화 잇기) 그 엔진이 맨 앞이고, 나머지를 잘할 차례로 세워 넘길 곳으로 둔다.
        free 면 한도(쉬는 AI·모델, 쓴 비율)를 생각하지 않고 세운다: 한도가 넉넉했다면 누가 맡았을지 (plopfix-336 재작업 목록)."""
        ready, cooled, ch = self._candidates(role, size=size, want=want, cat=cat)
        if isinstance(req, dict) and "pace" not in req and not free:   # 12-03 대화도 쓴 비율이 아니라 빠르기로 (바로 답하는 자리는 거의 다 쓸 때까지 그대로)
            with oops.quiet():
                req["pace"] = self._pace()
        wname = config._ref(want)["engine"] if want else ""
        req = dict(req or {}, role=role, want=wname)
        if free:
            available = {e.name for e, _ in ready + cooled}
            ready, cooled = [c for c in ch if c[0].name in available], []
            req.pop("pace", None)
            req.pop("resting", None)
        ready, scores = harness.choose_models(ready, req, route, self, free=free)
        cands = ready
        if not ready and cooled:
            cands, scores = harness.choose_models(cooled, req, route, self)
        if not cands:
            return [], ch, None
        used, learned = ({} if free else self._used()), self._learned()
        if wname and cands[0][0].name == wname:
            rest, _ = route.rank(cands[1:], req, used=used, learned=learned, adjustments=scores)
            first = cands[0]
            pick = route.fixed(first[0], how)
            if first[1]:
                pick["model"] = first[1]
            return [first] + rest, ch, pick
        order, pick = route.rank(cands, req, used=used, learned=learned,
                                 alone=len(cands) == 1 and not cooled, load=None if free else self._load(),
                                 adjustments=scores)
        if pick and order and wname and how == "user" and order[0][0].name != wname and engines.get(wname):   # cfgnow-1203
            pick = route.fixed(order[0][0], "chosen_rest", extra=engines.get(wname).label)
            if order[0][1]:
                pick["model"] = order[0][1]
        elif pick and bool(cat) and cat in (config.get().get("local_only_cats") or []):
            pick = route.fixed(order[0][0], "local")
        elif pick and not ready:
            pick = route.fixed(order[0][0], "wait")
        elif pick and cooled and pick["by"] != "only":
            # 가장 맞는 AI 가 한도에 닿아 쉬는 중이면 그 사정을 까닭에 적는다
            rested = set(e.name for e, _ in cooled)
            resting, extra = harness.choose_models(cooled, req, route, self, free=True)
            _, best = route.rank(ready + resting, req, learned=learned, adjustments={**scores, **extra})
            if best and best["engine"] in rested and best["by"] not in ("order", "none", "only", "spread"):
                need = pick.get("need")
                pick = route.fixed(order[0][0], "cool", extra=best["label"])
                if need:
                    pick["need"] = need
        return order, ch, pick

    def _choose_talk(self, req, **kw):
        """대화에 답할 AI 의 차례 (차례표는 cards.json 의 talk, 줄 세우기는 route._talk_rank). 꼭 필요한 것을 할 AI 가 없어도 답이 끊기지 않게 한다:
        영상과 음성은 받아 적은 글로도 답할 수 있으니 들을 AI 다음에 다른 AI 도 세우고, 찾거나 볼 수 있는 AI 를 하나도 잇지 않았으면 있는 AI 가 아는 만큼 답한다."""
        def awake(got):
            return any(self.cool.get(e.name, 0) <= time.time() for e, _ in got[0])
        out = self._choose("talk", req=req, **kw)
        if req.get("hear"):
            read = self._choose("talk", req=dict(req, hear=False), **kw)
            if not out[0] or awake(read) and not awake(out):
                out = read
            else:
                out = (out[0] + harness.remaining(read[0], {e.name for e, _ in out[0]}),) + out[1:]
        return out if out[0] else self._choose("talk", req=dict(req, hear=False, web=False, see=False), **kw)

    def _job_req(self, j, bare=False):
        """일 하나에 필요한 것: 낱말 규칙 + 나누는 AI 가 적어 준 것(일의 종류, 크기, 난이도, 꼭 필요한 것).
        12-03 분배표가 볼 것도 싣는다: 다시 하는 횟수(redo), 가벼운 부탁(quick), 한도 빠르기(pace), 지난 결과(hist), 한도에 닿아 쉬는 모델(resting).
        bare 면 일의 모습만 (한도를 생각하지 않고 고를 때는 _choose 가 pace 를 뺀다)."""
        text = "%s\n%s" % (j.get("raw") or "", j.get("title") or "")
        ent = self.store.entry(j["entry_id"]) if j.get("entry_id") else None
        et = (ent or {}).get("text") or ""
        if ATT_MARK in et:
            text += et[et.index(ATT_MARK):]
        r = route.request(text, role="work", need=j.get("need"), size=j.get("size"), level=j.get("lvl"),
                          uses=[u for u in str(j.get("uses") or "").split(",") if u])
        fu = str(j.get("followup") or "")
        if fu and fu.startswith(self.FIX_TEXT.split("%s")[0]):   # 12-03 검토에서 모자랐던 결과를 다시 고치는 일
            r["stuck"] = True
        if not bare:
            with oops.quiet():
                r["redo"] = 0 if finish.on(j) else self._redo_n(j)   # 완주는 고친 횟수가 아니라 나아지지 않을 때만 스스로 올린다(finish.move)
                r["quick"] = j.get("kind") == "quick"
                r["hist"] = self._alloc_hist()
                r["pace"] = self._pace()
                r["resting"] = {k for k, until in self.mcool.items() if until > time.time()}
        return r

    def job_kind(self, j):
        """이 일의 종류 (기록을 남길 때 쓴다)."""
        try:
            return self._job_req(j, bare=True).get("kind")
        except Exception:
            return j.get("need")

    def efforts(self, eng, model):
        """이 모델이 받는 노력 (낮은 것부터)."""
        allowed = harness.profile(eng, model).get("efforts")
        if not isinstance(allowed, list):
            import modelchoice
            row = modelchoice.choices(eng.type, [model])
            allowed = row[0].get("efforts", []) if row else []
        return [e for e in route.EFFORTS if e in allowed]

    def _job_effort(self, j, eng, model=""):
        """plopfix-317: 사용자가 일·미션에 직접 지정한 노력이 있으면 우선 쓰고, 없으면 난이도별 기본 노력을 쓴다. 완주는 높음부터."""
        ov = str((j or {}).get("effort") or "").strip().lower()
        if ov in route.EFFORTS:
            fits = [e for e in self.efforts(eng, model) if route.EFFORTS.index(e) <= route.EFFORTS.index(ov)]   # 맡은 모델에 없는 노력이면 바로 아래 것
            if fits:
                return fits[-1]
        req = self._job_req(j)
        got = route.effort_for(eng, req.get("level"), model, req=req)
        if ov == route.FINISH and got in ("", "low", "medium"):
            fits = self.efforts(eng, model)
            return "high" if "high" in fits else fits[-1] if fits else ""
        return got

    def _choose_job(self, j, free=False):
        """검토자 선택과 명시적인 지정, 이전 세션 재개를 구분한다."""
        review = j.get("kind") == "review"
        if review and not j.get("want"):
            order, _ = self._reviewers(j)
            return order, order, (route.fixed(order[0][0], "review") if order else None)
        want, how = preference(j, config._ref, self._fell_back)
        out = self._choose("work", req=self._job_req(j), size=j.get("size"), want=want,
                           cat=j["cat"], how=how, free=free)
        if j.get("effort"):   # Gemini 는 노력이 모델 이름에 들어 있다
            out = ([(e, route.apply_effort_model(e, m, j["effort"]) if m else m) for e, m in out[0]],) + tuple(out[1:])
        out = out if want else self._link_first(j, out)
        return finish.choose(self, j, out) if finish.on(j) else out

    def _link_first(self, j, out):
        """캘린더·메일·드라이브 일은 그 연결을 가진 AI 를 맨 앞에 세운다 (v1.13 바깥 연결). 사람이 AI 를 고른 일은 그대로 둔다."""
        order, ch, pick = out
        try:
            hit = connectors.for_job(j)
            engs = connectors.transfer_engines(hit["kind"], hit["act"]) if hit else []
            if connectors.is_transfer(hit) and not connectors.paused(hit["kind"]) and not any(e.name in engs for e, _ in order):
                engs = [e.name for e, _ in order if hasattr(e, "has_transfer_plugin") and e.has_transfer_plugin(hit["kind"], WORK_DIR)]
            if not engs or not order or order[0][0].name in engs:
                return out
            front = [c for c in order if c[0].name in engs]
            if not front:
                return out
            label = connectors.KINDS[hit["kind"]]["label"]
            pick = dict(pick or {}, engine=front[0][0].name, label=front[0][0].label, by="link",
                        why="%s 연결을 가진 AI 라서 %s 에 맡겼어요." % (label, front[0][0].label))
            return front + [c for c in order if c[0].name not in engs], ch, pick
        except Exception:
            return out

    @staticmethod
    def _stamp_step_meta(step, pick):
        """plopfix-316: 단계 사전 하나에 맡은 AI·모델·노력 정보를 채워 돌려준다."""
        p = dict(step)
        if not isinstance(pick, dict):
            return p
        if pick.get("label"):
            p["who"] = pick["label"]
        for k in ("engine", "model", "model_label", "effort", "effort_label"):
            if pick.get(k):
                p[k] = pick[k]
            else:
                p.pop(k, None)
        return p

    def _record_codex_model(self, jid, engine, model, sid=None):
        """현재 차례에서만 실행 모델을 바꾼다. 이전 차례와 하위 일은 보존한다."""
        current = self.store.job(jid)
        if not current or current.get("engine") != engine or current.get("status") != "running":
            return
        fields = {"session_id": sid} if sid else {}
        if codex_display.valid_model(model):
            pick = dict(current.get("pick") or {}, engine=engine, model=model, model_label=codex_display.label(model))
            pick.setdefault("label", "Codex")
            steps = current["plan"]
            for i in range(self._active_plan_base(steps), len(steps)):
                if steps[i].get("job_id") is None:
                    steps[i] = dict(steps[i], engine=engine, model=model, model_label=pick["model_label"])
            fields.update(model=model, pick=pick, plan=steps)
        if fields:
            self.store.update_job(jid, **fields)

    def _prepick(self, jid):
        """줄에 서 있는 일에 "누가 맡을지와 그 까닭"을 미리 적어 둔다(화면에 바로 보이게). 실제로 시작할 때 다시 고른다."""
        j = self.store.job(jid)
        if not j or j.get("kind") == "project" or (j.get("kind") == "review" and not j.get("want")):   # 프로젝트는 미션마다 따로 고르고, 검토는 사람이 직접 고른 때만 미리 적는다
            return None
        try:
            order, _, pick = self._choose_job(j)
        except Exception:
            return None
        if pick and order:   # 1.16.3 쓸 모델과 노력도 함께 (pick.model_label·effort_step …)
            with oops.quiet():
                req = self._job_req(j)
                pick = route.detail(pick, order[0][0], order[0][1], req.get("level"),
                                    "work" if (j.get("kind") != "review" or j.get("effort")) else "review",
                                    effort_override=j.get("effort") or "", req=req)
        if pick and j.get("status") == "planning" and not j.get("want"):   # firstuse-1222: 아직 일을 살펴보기 전이라 뒤에 바뀔 수 있는데 "맡겼어요"라고 하던 것
            pick["why"] = "%s 맡길 예정이에요. 일을 살펴본 뒤 바뀔 수 있어요." % route._eul(pick.get("label") or "AI")
        if pick:
            raw_plan = list(j["plan"] or [])
            base = self._active_plan_base(raw_plan)
            plan = [dict(p) if (i < base or (isinstance(p, dict) and p.get("s") == "d")) else self._stamp_step_meta(p, pick)
                    for i, p in enumerate(raw_plan)]   # cfgnow-1203 끝난 걸음은 그대로
            self.store.update_job(jid, quiet=True, pick=pick, plan=plan)
        return pick

    def _chosen_busy(self, eng, model=""):
        """cfgnow-1203: 사람이 고른 AI·모델을 지금 쓸 수 없으면 그 까닭 한 줄(쓸 수 있으면 None)."""
        import modelchoice
        now = time.time()
        try:
            ok = eng.available()
        except Exception:
            ok = False
        if not ok:
            return "이 AI 는 지금 쓸 수 없어요. %s." % modelchoice.off_why(eng).replace("서 고를 수 없어요", "요").replace(" 고를 수 없어요", "요")
        until = self.cool.get(eng.name, 0)
        low = str(model or "").lower()
        for k, v in self.mcool.items():
            kn, _, km = k.partition(":")
            if kn == eng.name and km and low and km.lower() in low and v > until:
                until = v
        if until > now:
            return "%s 사용량을 다 써서 %s까지 쉬어요. 그 전에는 다른 AI 가 맡아요." % (
                route._ga(eng.label), modelchoice.when_ko(until, now))
        return None

    @staticmethod
    def _needs_switch(j, eng_name, mod_name, eff_val):
        """cfgnow-1203: 하는 중인 일을 멈추고 다시 띄워야 할 만큼 바뀌었는가. 자동으로 돌리거나 지금과 같으면 그대로 둔다."""
        if not eng_name and not eff_val:
            return False
        cur_eng = j.get("engine") or ((j.get("pick") or {}).get("engine")) or ""
        cur_mod = str(j.get("model") or (j.get("pick") or {}).get("model") or "").lower()
        cur_eff = str((j.get("pick") or {}).get("effort") or "").lower()
        if eng_name and eng_name != cur_eng:
            return True
        if mod_name and mod_name.lower() != cur_mod:
            return True
        return bool(eff_val) and eff_val != cur_eff

    def _requeue_switched(self, jid):
        """cfgnow-1203: 설정을 바꾸려고 멈춘 일을 바뀐 설정으로 하던 데서 이어 하게 줄 맨 앞에 세운다."""
        st = self.store
        j = st.job(jid)
        if not j or j["status"] == "done":
            return
        top = st.q("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')")[0]["m"]
        follow = j.get("followup") or ("멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘." if j.get("session_id") else None)
        st.update_job(jid, quiet=True, status="queued", step=1, error=None, finished=None, followup=follow,
                      pos=(top if top is not None else j["pos"]) - 1)
        if j.get("parent"):
            st.update_job(j["parent"], quiet=True, status="running", error=None, finished=None)
        self._prepick(jid)
        st.changed()
        self.wake.set()

    def chosen(self, engine, model="", effort=""):
        """사람이 고른 AI·모델·노력 → (엔진, 모델, 노력). 고를 수 없는 것이면 ValueError(까닭)."""
        name, model, effort = (str(x or "").strip() for x in (engine, model, effort))
        effort = effort.lower()
        if effort and effort not in route.PICKS:
            raise ValueError("공들이는 정도가 올바르지 않아요.")
        eng = engines.get(name) if name else None
        if not eng:
            raise ValueError("없는 AI예요." if name else "모델을 고르려면 AI도 함께 골라 주세요.")
        if eng.type == "agy" and effort:
            model = route.apply_effort_model(eng, model, effort)
        if model:
            have = harness.combined(harness.inventory(eng), harness.custom(self).get(name))
            if have is not None and model not in have and eng.type == "agy":
                base = model
                for x in route.EFFORTS:
                    if base.lower().endswith("-" + x):
                        base = base[:-(len(x) + 1)]
                        break
                model = next((base + "-" + x for x in ("medium", "high", "low", "xhigh", "max") if base + "-" + x in have), model)
            if (have is not None and model not in have) or not harness.permits(harness.profile(eng, model), "work"):
                raise ValueError("그 모델은 지금 고를 수 없어요.")
        if effort == route.FINISH and not (route.finishes(model) if model else finish.strong(eng)):
            raise ValueError("이 AI 에는 완주를 맡을 만큼 센 모델이 없어요." if not model else "완주는 센 모델만 맡아요. 모델을 바꾸거나 노력을 낮춰 주세요.")
        return eng, model, effort

    def want_of(self, d):
        """보낼 때 고른 {"engine", "model", "effort"} → want 글("claude:opus@high"). 노력만 골랐으면 "@high", 고르지 않았으면 None(알아서)."""
        if not d.get("engine"):
            effort = str(d.get("effort") or "").strip().lower()
            if effort and effort not in route.PICKS:
                raise ValueError("공들이는 정도가 올바르지 않아요.")
            return "@" + effort if effort else None
        eng, model, effort = self.chosen(d["engine"], d.get("model"), d.get("effort"))
        return eng.name + (":" + model if model else "") + ("@" + effort if effort else "")

    def configure_job(self, jid, engine=None, model=None, effort=None, rerun=False):
        """plopfix-317: 미션·검토(단계) 또는 보통 일의 모델·노력 정도를 바꾼다.
        → (성공인가, HTTP 코드, 오류 글 또는 공개용 일 사전)"""
        st = self.store
        j = st.job(jid)
        if not j:
            return False, 404, "그 일을 찾지 못했어요."
        target = j
        if j.get("kind") == "project":
            kids = [k for k in st.children(j["id"]) if k["kind"] != "review" and k["status"] != "canceled"]
            if len(kids) == 1:
                target = kids[0]
            else:
                return False, 409, "미션으로 나뉜 일은 각 단계를 눌러 바꿔 주세요."
        running = target["status"] == "running"   # cfgnow-1203 하는 중이면 멈추고 바뀐 설정으로 이어 한다
        if target["status"] not in ("planning", "queued", "running", "failed", "canceled", "done"):
            return False, 409, "지금은 모델과 노력을 바꿀 수 없어요."
        if target["status"] == "done" and not rerun:
            return False, 409, "끝난 일은 다시 하기로만 바꿀 수 있어요."
        if rerun:
            import execution
            if execution.guarded(execution.current(st, target, fresh=True)):
                return False, 409, "실행 상태를 확인하고 있어요. 가능한 경우에만 다시 시도 단추가 나타나요."

        eng, eng_name, mod_name, eff_val, want = None, "", "", str(effort or "").strip().lower(), None
        if engine or model or eff_val not in ("",) + route.PICKS:
            try:
                busy = engines.get(str(engine or "").strip())
                busy = busy and self._chosen_busy(busy, model)   # cfgnow-1203
                if busy:
                    return False, 409, busy
                eng, mod_name, eff_val = self.chosen(engine, model, effort)
            except ValueError as e:
                return False, 400, str(e)
            eng_name = eng.name
            want = "%s:%s" % (eng_name, mod_name) if mod_name else eng_name
        save_effort = eff_val or None

        switch = running and self._needs_switch(target, eng_name, mod_name, eff_val)   # cfgnow-1203
        st.update_job(target["id"], quiet=True, want=want, effort=save_effort)
        if switch:
            with self.lock:
                a = self.active.get(target["id"])
                if a is not None:
                    self.switches[target["id"]] = want or "auto"
                    a["cancel"] = True
            if a is None:
                switch = False
            else:
                self._kill(target["id"])
        if rerun and target["status"] in ("failed", "canceled", "done"):
            pos = (st.q("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')")[0]["m"] or target["pos"]) - 1
            if target["status"] == "done":
                self.note_redo(target["id"])   # 12-03 분배표: 끝난 일을 다시 시킴
                follow = "바뀐 모델과 노력으로 앞서 나온 결과를 다시 확인하고 더 완성도 있게 마무리해 줘."
                plan = st.append_followup_plan(target, label="바뀐 설정으로 다시 마무리")
                st.update_job(target["id"], quiet=True, status="queued", step=1, error=None, finished=None, followup=follow, pos=pos, plan=plan)
            else:
                same_eng = (not eng_name) or (eng_name == (target.get("engine") or "claude"))
                follow = "멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘." if (target.get("session_id") and same_eng) else None
                st.update_job(target["id"], quiet=True, status="queued", step=1, error=None, finished=None, followup=follow, pos=pos)
            if target.get("parent"):
                st.update_job(target["parent"], quiet=True, status="running", step=2, error=None, finished=None)
            with oops.quiet():
                if _disp and not target.get("parent"):
                    _disp.touch_job_thread(st, target["id"])

        if target.get("kind") == "review" and not want:
            st.update_job(target["id"], quiet=True, pick=None)
        self._prepick(target["id"])
        who_txt = eng.label if eng else "자동"
        mod_txt = route.model_label(mod_name) or mod_name
        eff_txt = route.EFFORT_LABEL.get(eff_val, "")
        label = " · ".join(x for x in (who_txt, mod_txt, ("공들이는 정도 " + eff_txt) if eff_txt else "") if x)
        st.note(target["id"], ("설정을 바꿨어요: %s. 하던 단계를 멈추고 바뀐 설정으로 이어서 해요." if switch else
                               "설정을 바꿨어요: %s. 지금 단계는 그대로 하고 다음에 시작할 때부터 써요." if running else
                               "설정을 바꿨어요: %s") % label, quiet=True)
        if target.get("parent") and target["parent"] != target["id"]:
            st.note(target["parent"], "「%s」 설정 변경: %s" % (target["title"], label), quiet=True)
        st.changed()
        self.wake.set()
        return True, 200, st.job_public(st.job(j["id"]))

    def _no_ai(self):
        """이 Mac 에 쓸 수 있는 AI 가 하나도 없는가(설치 전이거나 로그인 전)."""
        try:
            return not any(e.available() for e in map(engines.get, engines.confs()) if e)
        except Exception as _oops_e:
            oops.note(_oops_e)
            return False

    def _missing_text(self, ch, req=None):
        if self._no_ai():   # firstuse-1222: AI 를 하나도 잇지 않은 사람에게 "Claude 에서 모델을 찾지 못했어요"라고 하던 것
            return NO_AI
        if not ch:
            return "이 일을 맡길 AI 가 설정에 없어요."
        have = [(e, m) for e, m in ch if e.available()]
        for k, say in LACK.items():
            if have and (req or {}).get(k) and all(route.card(e, m).get(k) is False for e, m in have):
                return say
        if len(ch) == 1:
            return "%s에서 이 일에 쓸 수 있는 모델을 찾지 못했어요." % ch[0][0].label
        return "쓸 수 있는 AI 를 찾지 못했어요 (%s)." % ", ".join(e.label for e, _ in ch)

    def _restore_cool(self):
        """plopfix-313: 저장소에 이미 소진된 Claude 한도가 남아 있으면 재시작 직후에도 바로 쉬게 둔다."""
        now = time.time()
        with oops.quiet():   # plopfix-336: 한도에 닿아 쉬던 다른 AI(Gemini 등)도 다시 켠 뒤 이어서 쉬게 둔다
            self.cool.update({k: float(v) for k, v in (self.store.get("engine_cool") or {}).items() if float(v) > now})
        with oops.quiet():
            for name, c in engines.confs().items():
                if c.get("type") != "claude_code":
                    continue
                resets = [r["reset"] for r in (self.store.get(usage.limit_key(k, name)) for k in ("five", "week")) if usage.is_full(r, now)]
                if resets:
                    self.cool[name] = max(self.cool.get(name, 0), min(resets) + 60)
        with oops.quiet():   # 플롭-460: 한도 대기로 멈춰 있던 중 서버가 다시 켜졌고 줄 선 일이 남아 있으면 한도 대기 시각도 복원한다
            lw = self.store.get("limit_wait") or {}
            until = float(lw.get("until") or 0) if isinstance(lw, dict) else 0
            if until > now and self.store.queued_ids():
                work_engs = [e for e, _ in engines.chain("work") if e.available()]
                if work_engs and all(self.cool.get(e.name, 0) > now for e in work_engs):
                    self.paused_until = max(self.paused_until, until)

    def _cool(self, eng, said=""):
        """한도에 닿은 엔진을 풀릴 때까지 쉬게 한다. 풀리는 시각을 모르면 15분.
        plopfix-336: 받은 결과(said, 안내문 글이어도 됨)에 풀리는 때가 적혀 있으면("Resets in 1h13m29s") 그때까지 쉬고, 다시 켠 뒤에도 잊지 않게 적어 둔다."""
        blob = said if isinstance(said, str) else "%s %s" % ((said or {}).get("text") or "", (said or {}).get("stderr") or "")
        now = time.time()
        sec = reset_in(blob)
        until = now + (sec + 60 if sec else LIMIT_PAUSE)
        if _billing(blob):   # credit-1210 충전 잔액이 없으면 한도 시각과 상관없이 길게 쉰다
            until = now + _BILLING_PAUSE
        elif eng.type == "claude_code":
            resets = [r["reset"] for r in (self.store.get(usage.limit_key(k, eng.name)) for k in ("five", "week")) if usage.is_full(r, now)]
            if resets:
                until = min(resets) + 60
        if not sec and not _billing(blob) and eng.type != "claude_code":   # watch-1210: 풀리는 때를 모르는 안내가 앞서 알아 둔 더 긴 쉼(예: Gemini 60시간)을 15분으로 덮지 않게
            until = max(until, float(self.cool.get(eng.name) or 0))
        self.cool[eng.name] = until
        with oops.quiet():
            self.store.set("engine_cool", {k: v for k, v in self.cool.items() if v > now})
        return until

    def _rest(self, jid, until):
        """한도에 걸린 일을 쉬게 한다. 다른 AI 가 일할 수 있으면 이 일만 쉬고 나머지는 그 AI 가 한다.
        일할 AI 가 하나도 없을 때만 모두 쉰다 (일 하나 때문에 다른 AI 가 비어 있는데도 한 달에 90시간을 모두 쉬었다)."""
        now = time.time()
        if any(e.available() and self.cool.get(e.name, 0) <= now for e, _ in engines.chain("work")):
            j = self.store.job(jid) or {}
            with self.lock:
                self.resting[jid] = {"until": until, "want": j.get("want"), "followup": j.get("followup")}
            self._save_rest()
        else:
            self.paused_until = until
            self.store.set("limit_wait", {"until": until})

    def _save_rest(self):
        with self.lock:
            rows = {str(k): v for k, v in self.resting.items()}
        self.store.set("limit_rest", rows or None)

    def _rested(self, j):
        """이 일이 더 쉬어야 하면 그 시각, 아니면 0. 그사이 AI 를 바꾸거나 말을 보탠 일은 쉬지 않는다."""
        r = self.resting.get(j["id"])
        return r["until"] if r and r["until"] > time.time() and (r["want"], r["followup"]) == (j.get("want"), j.get("followup")) else 0

    def _rest_line(self, eng, result, names, until, quick=False):
        """왜 멈췄고 언제 이어서 하는지 한 줄."""
        when = time.strftime("%m월 %d일 %H:%M", time.localtime(until))
        if result.get("subtype") == "billing":
            return ("%s 충전 잔액이 없어 기다리는 중이에요. %s쯤 다시 해 볼게요." if quick else "%s 충전 잔액이 없어 멈췄어요. %s쯤 다시 해 봐요.") % (eng.label, when)
        if result.get("fail") == "limit":
            return ("%s 사용 한도에 닿아 기다리는 중이에요. %s쯤 풀리면 자동으로 이어서 할게요." if quick else
                    "%s 사용 한도에 닿아 멈췄어요. %s쯤 자동으로 이어서 합니다.") % (eng.label, when)
        # 앞 AI 가 한도라 이어받은 AI 가 다른 까닭으로 멈춘 것
        first = min(((self.cool[n], n) for n in names if self.cool.get(n, 0) > time.time()), default=(0, ""))[1]
        first = getattr(engines.get(first), "label", "") or "앞 AI"
        return ("%s에서 끝내지 못해 기다리는 중이에요. %s 한도가 풀리는 %s쯤 이어서 할게요." if quick else
                "%s에서 끝내지 못해 멈췄어요. %s 한도가 풀리는 %s쯤 자동으로 이어서 해요.") % (eng.label, first, when)

    def clear_cooldown(self, engine=None, keep=()):
        """쿨다운(엔진·모델 한도 대기)과 한도 일시정지를 푼다. engine 을 주면 그 엔진만(keep 에 적은 모델은 계속 쉼), None 이면 모두."""
        now = time.time()
        with self.lock:
            if engine:
                ec = [engine] if self.cool.pop(engine, 0) > now else []
                mc = []
                for k in [k for k in self.mcool if k.partition(":")[0] == engine and k.partition(":")[2] not in keep]:
                    if self.mcool.pop(k, 0) > now:
                        mc.append(k)
            else:
                ec = [k for k, v in self.cool.items() if v > now]
                mc = [k for k, v in self.mcool.items() if v > now]
                self.cool.clear()
                self.mcool.clear()
            was_paused = self.paused_until > now
            self.paused_until = 0
            self.resting.clear()
            rem_cool = {k: v for k, v in self.cool.items() if v > now}
            rem_mcool = {k: v for k, v in self.mcool.items() if v > now}
        with oops.quiet():
            self.store.set("engine_cool", rem_cool)
            self.store.set("model_cool", {"until": rem_mcool, "default": dict(self.mdefault)})
            self._save_rest()
            if self.store.get("limit_wait"):
                self.store.set("limit_wait", None)
        self.store.changed()
        self.wake.set()
        with oops.quiet():   # 플롭-460: 쿨다운이 풀리면 한도 때문에 못 답한 대화·링크도 기다리지 않고 바로 복구한다
            talkretry.wake(reset_gap=True)
        return {"engines": ec, "models": mc, "paused": was_paused}

    # ---- 모델마다 따로인 한도 (1.11.5): Fable 한도가 차도 Claude 전체를 쉬게 하지 않고 Opus 로 넘어간다
    def _mcooled(self, eng, model, now=None):
        return self.mcool.get("%s:%s" % (eng.name, model), 0) > (now or time.time())

    def _fit(self, eng, model, req=None):
        """모델 한도로 바꿀 때도 같은 계정의 현재 목록과 필요한 기능을 지킨다."""
        name = model or self.mdefault.get(eng.name)
        if not name or not self._mcooled(eng, name):
            return eng, model
        pairs, _ = harness.choose_models([(eng, "")], req or {"role": "work"}, route, self)
        return pairs[0] if pairs else (eng, None)

    def _model_limit(self, eng, model, since, blob):
        """방금 실패가 '이 모델만의 한도'(예: Fable 주간 한도)였으면 그 모델을 풀릴 때까지 쉬게 하고 이름을 돌려준다.
        Claude 전체 한도(5시간·이번 주)면 None (엔진 전체를 쉬게 하는 예전 길로)."""
        if eng.type != "claude_code":
            return None
        raw = self.store.get("limit_raw") or {}
        ev = raw.get("event") if (raw.get("at") or 0) >= since - 1 else None
        info = (ev or {}).get("rate_limit_info") or (ev or {}).get("rateLimitInfo") or {}
        typ, status = str(info.get("rateLimitType") or ""), str(info.get("status") or "")
        hit = re.search(r"hit your (\w+) limit", blob or "", re.I)
        name = hit.group(1).lower() if hit else ""
        lad = [x.lower() for x in (harness.inventory(eng) or route.ladder(eng))]
        if name not in lad:
            name = ""
        if not name and status == "rejected" and typ and typ not in ("five_hour", "seven_day"):
            name = (model or self.mdefault.get(eng.name) or "").lower()
        if not name:
            return None
        reset = info.get("resetsAt")
        try:
            reset = float(reset)
            reset = reset / 1000 if reset > 1e11 else reset
        except (TypeError, ValueError):
            reset = 0
        until = reset + 60 if reset > time.time() else time.time() + LIMIT_PAUSE
        self.mcool["%s:%s" % (eng.name, name)] = until
        if not model:
            self.mdefault[eng.name] = name
        self.store.set("model_cool", {"until": {k: v for k, v in self.mcool.items() if v > time.time()}, "default": self.mdefault})
        return name

    def _login_text(self, eng):
        name = "Claude Code" if eng.type == "claude_code" else eng.label
        return ("Mac 의 %s 로그인이 풀렸어요. %s" % (name, eng.login_hint)).strip()

    def engines_state(self):
        """화면용: 엔진마다 지금 쓸 수 있는지, 쉬는 중인지."""
        now = time.time()
        out = engines.overview()
        for d in out["engines"]:
            until = self.cool.get(d["name"], 0)
            if until > now:
                d["cool"] = time.strftime("%Y-%m-%dT%H:%M", time.localtime(until))
            mc = {k.partition(":")[2]: time.strftime("%Y-%m-%dT%H:%M", time.localtime(v)) for k, v in self.mcool.items()
                  if k.partition(":")[0] == d["name"] and v > now}
            if mc:
                d["models_cool"] = mc   # 한도가 차서 쉬는 모델과 풀리는 때 (1.11.5)
            eng = engines.get(d["name"])
            if eng:
                d["good"] = route.good_names(eng)   # 이 AI 가 잘하는 일 (v1.9, 설정 화면용)
                with oops.quiet():   # 능력 카드와 그동안의 기록 (v1.10)
                    d["card"] = route.card(eng)
                    d["card"]["good"] = route.goods(eng)
                self._learned()
                rec = self._records.get(d["name"])
                if rec:
                    d["record"] = dict(rec)
        out["route"] = route.settings()
        out["cards"] = {"names": route.NAMES, "updated": route.data().get("updated"), "status": route.data().get("status")}
        return out

    # ------------------------------------------------------------ 동시에 하는 일
    MAX_PARALLEL = 10   # plopfix-248: 한꺼번에 돌릴 수 있는 일의 끝 (예전 8)

    def parallel(self):
        """한꺼번에 처리할 일의 수 (설정 parallel, 기본 10). 1 이면 예전처럼 한 줄로.
        plopfix-313: Claude 한도 절약(parallel_save_at)은 전체가 아니라 Claude 엔진(_cap)에만 적용해,
        Claude 한도가 차도 Gemini 등 다른 AI 일은 동시에 돌아간다."""
        try:
            n = max(1, min(self.MAX_PARALLEL, int(config.get().get("parallel", self.MAX_PARALLEL))))
        except (TypeError, ValueError):
            n = self.MAX_PARALLEL
        return self._ram_limit(n)

    def _claude_saving(self, eng_name="claude"):
        """Claude 5시간(기본 85%)·이번 주(95%) 한도가 거의 찼으면 True. 해당 Claude 계정 동시 실행만 1개로 줄인다."""
        try:
            save_at = float(config.get().get("parallel_save_at", 85))
        except (TypeError, ValueError):
            save_at = 85
        now = time.time()
        for kind, at in (("five", save_at), ("week", max(save_at, 95))):
            rec = self.store.get(usage.limit_key(kind, eng_name)) or {}
            if (rec.get("pct") or 0) >= at and (rec.get("reset") or 0) > now:
                return True
        return False

    # ------------------------------------------------------------ 램 문지기 (v1.11.4)
    def _ram(self):
        """(상태, 수치). 상태는 'ok' | 'warn' | 'crit'. 꺼 두었거나(설정 ram_gate) 램을 못 읽으면 ok."""
        conf = config.get()
        if ramgate is None or not conf.get("ram_gate", True):
            return "ok", None
        try:
            need = conf.get("ram_need_gb")
            st, _ = ramgate.check(float(need) if need else None, ttl=float(conf.get("ram_check_sec", 10)))
            info = ramgate.last()
            # plopfix-248: macOS 압박 2단계만 떴고 남은 램(막 출발한 일 몫 1.5GB씩 뺀 값)이 기준 이상이면 늘리기를 막지 않는다
            if st == "warn" and info and info["avail_gb"] >= (float(need) if need else ramgate.need_for(info)[0]):
                st = "ok"
        except Exception:
            return "ok", None
        if st != self.ram_last:   # 바뀌면 화면에 알린다
            self.ram_since = time.time() if st != "ok" else 0
            self.ram_last = st
            threading.Timer(0.1, self.store.changed).start()
        return st, info

    def _ram_limit(self, n):
        """램이 모자라면(warn) 한 번에 하나씩, 위험하면(crit) 새 일을 시작하지 않는다. 하던 일은 그대로 둔다.
        위험한 채로 아무 일도 못 하고 ram_max_wait_min(기본 30분, 0 이면 끝까지 기다림)이 지나면 하나만 보낸다.
        다만 macOS 가 가장 높은 압박(4단계)이라고 할 때는 보내지 않는다."""
        st, info = self._ram()
        if st == "ok":
            self.ram_hold = 0
            return n
        if st == "warn":
            self.ram_hold = 0
            return min(n, 1)
        now = time.time()
        if self.active:
            self.ram_hold = 0
            return 0
        if not self.ram_hold:
            self.ram_hold = now
        try:
            limit = float(config.get().get("ram_max_wait_min", 30)) * 60
        except (TypeError, ValueError):
            limit = 1800
        if limit > 0 and now - self.ram_hold >= limit and (info or {}).get("level", 1) < 4:
            return 1
        return 0

    def ram_state(self):
        """화면용: 램 때문에 일을 늦추고 있으면 {"state","text","avail_gb","since"}, 아니면 None."""
        st, info = self._ram()
        if st == "ok":
            return None
        av = (info or {}).get("avail_gb")
        tail = " (남은 램 %.1fGB)" % max(0.0, av) if av is not None else ""
        text = ("램이 모자라 새 일을 한 번에 하나씩만 시작해요" if st == "warn"
                else "램이 거의 없어 새 일은 잠시 기다리게 하고 있어요") + tail + "."
        out = {"state": st, "text": text}
        if av is not None:
            out["avail_gb"] = round(max(0.0, av), 1)
        if self.ram_since:
            out["since"] = time.strftime("%H:%M", time.localtime(self.ram_since))
        return out

    def _cap(self, eng):
        """엔진 하나가 동시에 맡을 수 있는 일의 수. 내 컴퓨터에서 도는 모델은 기본 1 (설정 max_parallel 로 바꿈).
        plopfix-313: Claude 한도가 거의 찼을 때는 Claude 엔진만 한 번에 하나씩 실행한다."""
        try:
            cap = max(1, int(eng.conf.get("max_parallel", 1 if eng.auth == "local" else self.MAX_PARALLEL)))
        except (TypeError, ValueError):
            cap = 1
        if eng.type == "claude_code" and cap > 1 and self._claude_saving(eng.name):
            return 1
        return cap

    @property
    def current(self):
        """지금 하는 일 번호 가운데 하나 (없으면 None). 예전 코드용."""
        with self.lock:
            return next(iter(self.active), None)

    def _cancelled(self, jid):
        with self.lock:
            return bool((self.active.get(jid) or {}).get("cancel"))

    def _set_run(self, jid, run):
        with self.lock:
            a = self.active.get(jid)
            if a is not None:
                a["run"], a["runs"] = run, (a.get("runs") or []) + [run]   # 완주의 확인은 둘이 함께 돈다
                a["live"] = True   # 엔진이 도는 중 (_reclaim 이 본다)

    @staticmethod
    def _runs_of(a):
        return [r for r in a.get("runs") or [a.get("run")] if r is not None]

    def checking(self, jid):
        """이 일의 결과를 다른 AI 가 직접 돌려 보며 검토하는 중인가."""
        with self.lock:
            a = self.active.get(jid) or {}
            return bool(a.get("live") and any(getattr(getattr(r, "req", None), "verify", False) for r in self._runs_of(a)))

    def _run_ended(self, jid, run):
        with self.live_lock, self.lock:
            a = self.active.get(jid)
            if a is not None:
                a["runs"] = [r for r in a.get("runs") or [] if r is not run]
                a["live"] = bool(a["runs"])

    def _reclaim(self):
        """plopfix-334: 엔진이 돌고 있는 일의 상태가 바깥에서 '기다림'으로 바뀌었으면(다른 프로그램이 기록을 열며 되돌린 것) 하는 중으로 바로잡는다.
        일꾼이 스스로 줄에 다시 세우는 것은 모두 엔진이 끝난 뒤라 live 가 아니다."""
        with self.live_lock:
            with self.lock:
                live = [i for i, a in self.active.items() if a.get("live")]
            for jid in live:
                j = self.store.job(jid)
                if j and j["status"] == "queued":
                    back = {"status": "running"}
                    if j.get("followup") == RECOVER_AGAIN:
                        back["followup"] = None
                    self.store.update_job(jid, **back)

    @staticmethod
    def _flat(text):
        """견주려고 다듬은 글: 붙은 것과 끝의 프로젝트 표시를 떼고 빈칸을 하나로."""
        return " ".join(rules.strip_tag(str(text or "").partition(ATT_MARK)[0].strip())[0].split())

    def _talk_lines(self, made, said=(), n=6, within=90 * 60):
        """1.16.6 made(시각) 직전 within 초 안에 나눈 대화 n 줄. said(이 일을 맡긴 글)는 빼고, 그 글에 plop 이 한 답은 그렇다고 적는다."""
        try:
            rows = self.store.q("SELECT id, role, text, at, extra FROM talk WHERE at <= ? AND at >= ? ORDER BY id DESC LIMIT ?",
                                (float(made) + 5, float(made) - within, n + 4))
        except Exception:
            return []
        said = [x for x in map(self._flat, said) if x]
        own = lambda t: any(t == x or (len(t) > 20 and t in x) or (len(x) > 20 and x in t) for x in said)
        out, mine = [], set()
        for r in reversed(list(rows)):
            t, me, who = self._flat(r["text"]), r["role"] == "me", "사용자"
            if me and own(t):
                mine.add(r["id"])
                continue
            if not me:
                try:
                    answered = json.loads(r["extra"] or "{}").get("reply_to") in mine
                except (ValueError, TypeError, AttributeError):
                    answered = False
                if t.startswith(RELAY) or (answered and _ACK.fullmatch(t)):   # 접수했다는 말은 알려 주는 것이 없다
                    continue
                who = "플롭(이 글에 한 답)" if answered else "플롭"
            if t:
                out.append("%s %s: %s" % (time.strftime("%H:%M", time.localtime(r["at"])), who, t[:400]))
        return out[-n:]

    def _plan_talk_lines(self, entry):
        """나누기에 함께 보일 앞 대화. 가리키는 낱말이 있는지 따지지 않고 언제나 싣는다: 이어지는 말인지는 AI 가 읽고 안다."""
        entry = entry or {}
        return self._talk_lines(entry.get("created") or time.time(), [entry.get("text")], n=4)

    def _asked(self, j, entry, xb=None, jid=None):
        """이 일을 맡긴 사용자의 글. 한 글에서 여러 일이 나왔으면 이 일의 몫과 글 전체를 함께 보인다: 조건과 사정은 다른 문장에 있기도 하다."""
        cut = (lambda t, name: xb.message(jid or j["id"], t, name)) if xb else (lambda t, name: t)
        raw, whole = str(j.get("raw") or ""), str((entry or {}).get("text") or "").partition(ATT_MARK)[0].strip()
        part, all_ = self._flat(raw), self._flat(whole)
        if not all_ or part == all_ or (entry or {}).get("src") == "room":   # 대화방에서 스레드마다 따로 맡긴 글은 제 몫만 본다
            return cut(raw, "원문-전체")
        if part in all_:
            return "%s\n\n[이 말이 들어 있던 글 전체 - 사정과 조건을 읽는 데 쓴다. 여기 든 다른 부탁은 이 일이 아니다]\n%s" % (cut(raw, "원문-전체"), cut(whole, "접수-전체"))
        return "%s\n\n[이 글에서 이 일의 몫 - plop 이 앞 대화까지 읽고 풀어 쓴 말. 글의 다른 부탁은 이 일이 아니다]\n%s" % (cut(whole, "접수-전체"), cut(raw, "원문-전체"))

    def _talk_context(self, j, entry=None):
        lines = self._talk_lines(j.get("created") or time.time(), [(entry or {}).get("text"), j.get("raw")])
        if not lines:
            return ""
        return ("\n\n[이 일을 맡기기 전에 나눈 대화 - 원문이 무엇을 가리키는지 알아듣는 데 쓴다. 대화 속 다른 부탁을 새로 하지는 않는다]\n" + "\n".join(lines))

    def _others_text(self, jid):
        """함께 진행 중인 다른 일들을 지시문에 적어 서로의 파일을 건드리지 않게 한다."""
        with self.lock:
            ids = [i for i in self.active if i != jid]
        # A title for a targeted request can itself contain a private instruction.
        # Keep the warning about concurrent work without copying sibling requests.
        titles = []
        for i in ids:
            job = self.store.job(i) or {}
            source = self.store.entry(job["entry_id"]) if job.get("entry_id") else None
            titles.append("별도 작업 #%d" % i if (source or {}).get("src") == "room" else job.get("title"))
        titles = [t for t in titles if t]
        if not titles:
            return ""
        return ("\n\n[지금 함께 진행 중인 다른 일]\n" + "\n".join("- " + t for t in titles) +
                "\n(다른 일이 만들거나 고치는 파일은 건드리지 않는다. 같은 파일을 고쳐야 하면 고치기 직전에 다시 읽는다.)")

    def _adopt(self):
        """12-03 plop 이 다시 켜지기 전부터 돌던 AI(store._recover 가 '하는 중'으로 남긴 일)를 끊지 않고 이어받는다.
        같은 일을 처음부터 다시 돌리지 않으니 AI 가 둘 도는 일도, 한 일을 두 번 하는 일도 없다."""
        runs = self.store.get("adopt_runs") or {}
        self.store.set("adopt_runs", {})
        for k, meta in runs.items():
            jid = int(k)
            j = self.store.job(jid)
            if not j or j["status"] != "running":
                continue
            eng = engines.get((meta or {}).get("engine") or "")
            if not eng:   # 엔진 설정이 사라졌다: 예전처럼 줄에 다시 세운다
                self.store.update_job(jid, status="queued", step=1, quiet=True)
                continue
            self.adopting[jid] = (eng, (meta or {}).get("model") or None)
            scope = self._code_scope(j)
            with self.lock:
                self.active[jid] = {"run": None, "cancel": False, "engine": eng.name, "quick": j.get("kind") == "quick",
                                    "thread": self._job_thread(j), "code": self._clash_scope(j, scope)}
            self.store.note(jid, "plop 이 다시 켜졌지만 하던 %s 를 끊지 않고 그대로 이어받았어요." % eng.label, quiet=True)
            threading.Thread(target=self._slot, args=(jid,), daemon=True).start()
        if fixws:
            with oops.quiet():
                import fixrelease, worksite
                fixws.sweep(HERE, lambda i: (self.store.job(i) or {}).get("status") in (None, "done", "failed", "canceled")
                            and not fixrelease.pending(self.store, i) and not worksite.plop_waiting(i))

    def start(self):
        for _ in range(2):  # 나누기는 둘까지 동시에
            threading.Thread(target=self._plan_loop, daemon=True).start()
        try:
            self._adopt()
        except Exception as e:
            sys.stderr.write("[plop] 이어받기 실패: %s\n" % type(e).__name__)
        self.dispatch_thread = threading.Thread(target=self._work_loop, daemon=True, name="plop-dispatch")
        self.dispatch_thread.start()
        for _ in range(max(1, min(4, int(config.get().get("talk_parallel") or 3)))):   # talkfast-1203 대화도 동시에
            threading.Thread(target=self._talk_loop, daemon=True).start()
        threading.Thread(target=self._warm_keeper, daemon=True).start()   # talkfast-1203
        talkretry.start(self)   # 12-03 한도·재시작으로 못 답한 링크 대화는 AI 가 풀리면 저절로 다시
        for name in engines.confs():   # 엔진이 내놓는 모델 목록을 미리 알아 둔다 (일에 맞는 모델 고르기, v1.10)
            with oops.quiet():
                e = engines.get(name)
                if e and e.type != "openai":
                    e.models()
        # 서버가 꺼질 때 정리 중이던 글은 규칙으로 나눈 그대로 줄에 세운다
        for r in self.store.q("SELECT id FROM jobs WHERE status='planning'"):
            self._queue_job(r["id"])
        # 미션이 다 끝났는데 마무리하기 전에 서버가 꺼졌던 프로젝트를 마저 마무리한다 (v1.11)
        for r in self.store.q("SELECT id FROM jobs WHERE kind='project' AND status IN ('running','failed') AND followup IS NULL"):
            with oops.quiet():
                self._project_step(r["id"])

    def status(self):
        if self.store.get("paused"):
            return "paused"
        return "busy" if self.active else "idle"

    # ------------------------------------------------------------ 글 나누기
    def capture(self, text, src, mode="auto", want=None, att="", many=None):
        """받은 말을 가른다. 쓸 AI 가 있으면 대화 AI 가 앞 대화까지 읽고 답할지, 일로 맡길지, 적어 둘지를 정한다(_talk_split).
        없으면 낱말 규칙이 가른다(_capture_rules). 맡기기로 정해 보낸 글은 묻지 않고 그대로 일이 된다."""
        if askmany and mode != "task" and not config.who(want):   # "둘 다한테 물어봐": 여러 AI 가 따로 답하고 나란히 보인다
            try:
                out = askmany.capture(self, text, src, many, att)
            except Exception as e:
                sys.stderr.write("[plop] askmany error %s\n" % type(e).__name__)
                out = None
            if out is not None:
                return out
        if heldbox:   # 플롭-481: 받아 둔 말을 가리키는 뒤 말("이 영상", "아까 거" …)은 AI 가 비어 있어도 같은 묶음으로 기다린다
            out = heldbox.join(self, text, src, mode, want, att)
            if out is not None:
                return out
        want = self.with_named(want, text)
        bare, tag = rules.strip_tag(text)   # 1.16.9 "(프로젝트: 여행)" 표시는 가를 때 떼고, 일·대화에는 다시 붙인다
        tag_line = ("\n" + tag) if tag else ""
        early = self._capture_me_drop(bare if tag else text, src, mode, want, att)   # 기억을 다루는 말, 설명 없이 던진 주소·파일은 나누지 않고 바로
        if early is not None:
            return early
        if mode == "talk" and tag:   # room-1217 프로젝트 대화방(사용자 결정 12-18): 가르지 않고 대화로 답한다. 맡길 일은 답하는 AI 가 `[일로 넘김]` 줄로 그 프로젝트의 줄에 넘긴다
            return {"parts": [], "talk": self._to_talk(text.strip() + att, src, want=want, hint="room:" + rules.tag_name(tag))}
        if mode == "talk":
            mode = "auto"
        ai = self.front(src, want, bare)
        if ai and mode != "task":
            out = {"parts": [], "talk": self._to_talk(text.strip() + att, src, forced=mode == "ask", want=want)}
            if mode == "auto":
                out["pending"] = True   # 답할지 맡길지는 대화 AI 가 정한다. 정해지면 event: route 가 간다(talkroute)
            return out
        return self._capture_rules(text, src, mode, want, att, tag_line, whole=ai)

    @staticmethod
    def named(text):
        """"제미나이로 조사해 줘"처럼 글에서 AI 를 짚어 말했으면 그 AI 의 이름 (지금 쓸 수 있을 때만)."""
        try:
            hit = route.named(text, [e for e in (engines.get(n) for n in engines.confs()) if e])
            return hit if hit and engines.get(config._ref(hit)["engine"]).available() else None
        except Exception as _oops_e:
            oops.note(_oops_e)
            return None

    def with_named(self, want, text):
        """화면에서 AI 를 고르지 않았으면 글에서 짚어 말한 AI. 따로 고른 노력은 그대로 붙는다."""
        return want if config.who(want) else (self.named(text) or "") + (want or "") or None

    def front(self, src="", want=None, text=""):
        """받은 말을 AI 가 읽고 가를 수 있나. 한도로 모두 쉬거나 몇 분씩 걸리는 내 컴퓨터의 AI 뿐이면 규칙이 가른다."""
        if src in ("signal", "schedule") or config.get().get("talk_front") is False:   # 바깥 신호와 예약은 이미 맡기기로 정해진 글이다
            return False
        ready = self._candidates("talk", want=want, cat=rules.cat(text) if text else None)[0]
        return any(e.auth != "local" for e, _ in ready)

    def reads(self, text, src="", mode="auto", want=None):
        """이 말을 대화 AI 가 읽고 가르나. 낱말을 보고 먼저 처리하는 길들이 비켜설지 묻는다(plain.read_by_ai)."""
        return mode != "task" and self.front(src, self.with_named(want, text), text)

    def _to_talk(self, q, src, forced=False, want=None, hint=None, drop=None):
        """말을 대화 기록에 적고 답할 자리를 만들어 대화 AI 의 차례에 세운다 → {"id": 내 말, "reply_id": 답할 자리}"""
        me = self.store.add_talk("me", q)
        reply = self.store.add_talk("hub", "", done=False, extra={"reply_to": me})
        self._talk_made(reply, me)
        if drop:
            self.drops[reply] = drop
        self.store.changed()
        self.talk_q.put((reply, q, src, forced, want, hint))
        return {"id": me, "reply_id": reply}

    def _capture_rules(self, text, src, mode, want, att, tag_line="", whole=False):
        """AI 없이 낱말 규칙(rules)으로 가른다. 바로 나눠 돌려주고, 나누는 AI 가 다듬은 것은 뒤에 고쳐 넣는다.
        whole: 곧 나누는 AI 가 읽고 나눌 글이라 미리 쪼개지 않는다(미리 만든 카드가 생겼다 사라지지 않게)."""
        pieces = [text] if src == "signal" or (whole and mode == "task") else rules.split(text)[:8]   # polish4-1210: 바깥 신호 글(구분선으로 감싼 자료)은 줄마다 나누지 않는다
        kept = [p for p in pieces if (aboutme.command(p) or {}).get("op") == "add"] if mode == "auto" and len(pieces) > 1 else []
        if kept:   # 일 사이에 섞인 "앞으로 …는 …해 줘"는 일로 돌리지 않고 기억해 둔다
            pieces = [p for p in pieces if p not in kept]
            text = "\n".join(pieces) if pieces else text
            for p in kept:
                self.store.add_talk("hub", aboutme.handle(self.store, aboutme.command(p)))
        # 1.16.5 사진·문서가 붙은 말의 "할 일에 넣어"는 첨부 내용을 적으라는 뜻이다: 글자 그대로 적지 않고 일로 넘긴다
        mine = [p for p in pieces if rules.is_mine(p)] if mode == "auto" else []
        if mine and att:   # "사진 내용 할일에 등록해줘"를 "사진 내용 할일에"(사람 몫) + "등록해줘"(일)로 쪼개지 않는다
            pieces, mine, mode = [text.strip()], [], "task"   # 첨부를 읽어 적는 것은 AI 가 하는 일이다
        if mine and len(pieces) > 1 and any(rules.todo(p)[0] == "mine" for p in (pieces[0], pieces[-1])):
            mine = list(pieces)   # "할 일: 우유 사기, 서류 제출"은 늘어놓은 것 모두 사람 몫 (플롭-206)
        pieces = [p for p in pieces if p not in mine]
        # 플롭 자체에 대한 의견: 1.11.5 부터는 바로 '플롭 고치기' 일로 돌린다(feedback_mode=job). note 면 예전처럼 피드백으로만 모은다
        fb = [p for p in pieces if rules.is_feedback(p)] if mode == "auto" else []
        fix = fb if (fb and self.fix_mode()) else []
        if fix:
            fb = []
        pieces = [p for p in pieces if p not in fb]
        if (mine or fb) and len(pieces) > 0:
            text = "\n".join(pieces)
        # v1.12: 한 가지 부탁이면 먼저 "찾아 달라는 말"인지, "금방 끝나는 부탁"인지 본다 (맡기기로 정해 보낸 글은 그대로 일로)
        if find and len(pieces) == 1 and not mine and not fb and not fix and mode in ("auto", "ask"):
            try:
                out = self._capture_light(pieces[0], src, mode, want, att)
            except Exception as e:
                sys.stderr.write("[plop] light lane error %s\n" % type(e).__name__)
                out = None
            if out is not None:
                return out
        if mode == "ask":
            kinds = ["ask"] * len(pieces)
        elif mode == "task":
            kinds = ["task"] * len(pieces)
        else:
            kinds = ["task" if p in fix else rules.kind(p) for p in pieces]
            if "task" in kinds or (len(pieces) > 1 and "ask" not in kinds):
                # 할 일을 늘어놓는 글이면 애매한 조각도 일로 본다
                kinds = ["task" if k == "unsure" else k for k in kinds]
            kinds = ["ask" if k != "ask" and self._link_ask(p) else k for p, k in zip(pieces, kinds)]  # 보기만 하는 연결 부탁과 연결이 없다는 안내는 대화로
            if "task" in kinds:   # 1.16.9 시키는 말과 한 글에 온 "…도 같이 알려 줘"는 그 일의 보고 부탁이다: 대화로 떼지 않는다
                kinds = ["task" if k != "task" and rules.report_ask(p) else k for p, k in zip(pieces, kinds)]
            if len(pieces) > 1 and "task" not in kinds:  # 일이 하나도 없으면 한 덩어리 물음으로 본다
                pieces, kinds = [text.strip()], ["ask" if "ask" in kinds else "unsure"]
        out = {"parts": []}
        tasks = [p for p, k in zip(pieces, kinds) if k == "task"]
        asks = [p for p, k in zip(pieces, kinds) if k != "task"]
        if tasks:
            t_att, note = att, None
            if not att:   # "최근 스크린샷 5장 참고해서 …": 가리킨 그림을 찾아 붙인다 (v1.12)
                t_att, note = self._ref_att("\n".join(tasks))
            out["parts"] = self._capture_tasks((("\n".join(tasks) + tag_line) if asks else text) + t_att, tasks, src, want, note=note)  # 첨부는 entry 글 끝에 붙여 둔다 (_run_one 이 꺼내 씀)
            for part in out["parts"]:
                if part.get("raw") in fix or rules.tidy(part.get("raw") or "") in [rules.tidy(x) for x in fix]:
                    self._mark_fix(part["id"], src)
                    part["fix"] = True
        kept = keep.put_many(self.store, mine, src) if mine else None   # 사람이 하는 일은 일꾼에게 넘기지 않고 일정이나 메모로
        if kept:
            if kept["left"]:   # 담지 못한 말은 잃지 않게 일로 넘긴다
                out["parts"] += self._capture_tasks("\n".join(kept["left"]), kept["left"], src, want)
            if kept["schedule"]:
                out["schedule"] = kept["schedule"]
            if kept["memos"]:
                out["memo"] = "add"
            if kept["says"]:
                me = self.store.add_talk("me", "\n".join(mine))
                out["talk"] = {"id": me, "reply_id": self.store.add_talk("hub", "\n".join(kept["says"]))}
            self.store.changed()
        if fb:
            texts = [rules.feedback_text(p) for p in fb]
            if att and not tasks and not asks:  # 의견에만 붙은 첨부(화면 사진 등)는 피드백에 함께 적는다
                texts[-1] += att
            out["feedback"], out["talk"] = self._feedback(texts, src)
        if asks:
            out["talk"] = self._to_talk("\n".join(asks) + tag_line + att, src, forced=mode == "ask", want=want)
        return out

    # ------------------------------------------------------------ 찾기와 가벼운 부탁 (v1.12)
    def _light_conf(self, name):
        c = config.get().get(name)
        return c if isinstance(c, dict) else {}

    def _capture_light(self, text, src, mode, want, att):
        """찾아 달라는 말, 금방 끝나는 부탁이면 여기서 받아 처리하고 /capture 의 답을 돌려준다. 아니면 None (예전 길로)."""
        if self._link_plan(text):   # v1.13 바깥 연결: 연결 부탁은 찾기·가벼운 길로 보내지 않는다 ("드라이브에서 찾아 줘"는 인터넷 찾기가 아니다)
            return None
        f = rules.find(text) if not att and self._light_conf("find").get("lane", True) else None
        if f and not f["deep"]:
            if f["where"] in ("photo", "file"):
                msg, found = self._find_mac(f["q"], f["where"], text)
                return {"parts": [], "talk": self._say(text, msg, {"find": found}), "find": {k: found[k] for k in ("where", "q", "total")}}
            old = self._find_plop(f["q"]) if f["where"] == "plop" else None
            return {"parts": [], "talk": self._say(text, old[0], {"find": old[1]}), "find": {k: old[1][k] for k in ("where", "q", "total")}} if old else None
        if mode == "auto" and not f and config.get().get("quick", True) and rules.quick(text) and not str(want).endswith("@" + route.FINISH):
            return self._capture_quick(text, src, want, att)
        return None

    def _say(self, me_text, text, extra=None):
        me = self.store.add_talk("me", me_text)
        reply = self.store.add_talk("hub", text, extra=extra)
        self.store.changed()
        return {"id": me, "reply_id": reply}

    def _find_mac(self, q, where, said=""):
        """이 Mac 의 파일·사진에서 찾는다 (AI 를 쓰지 않는다) → (보일 글, talk.extra.find). 무엇인지 말이 없으면 최근 것부터 보여 주고 좁히는 단추를 단다."""
        photo = where == "photo"
        thing = "사진" if photo else "파일"
        res = find.mac(q, where, limit=int(find.conf().get("limit") or 12), mine=bool(re.search(r"내가\s*(찍|받|저장|캡처|캡쳐)", said or q)))
        places = [find.root_name(r) for r in res["roots"]]
        chips, words, vague = [], " ".join(res["words"]), not res["words"]
        if not res["items"]:
            msg = "%s%s 찾지 못했어요. 찾아본 곳은 %s예요." % ("최근 " if vague else "'%s'에 맞는 " % q, thing + "을", ", ".join(places))
            if words:
                chips.append({"label": "인터넷에서 찾기", "send": "%s 인터넷에서 검색해 줘" % q, "mode": "ask"})
            if photo and words:
                chips.append({"label": "사진을 열어 보며 찾기", "send": "Mac 에 있는 사진들을 직접 열어 보고 '%s'에 맞는 것을 찾아서 어디 있는지 알려 줘" % q, "mode": "task"})
        else:
            n, total = len(res["items"]), res["total"]
            if vague or res.get("days"):
                msg = "최근 %s부터 보여 줄게요." % thing
                msg += " %d개 가운데 최근 %d개예요." % (total, n) if total > n else " %d개예요." % n
            elif res["loose"]:
                msg = "'%s'에 꼭 맞는 이름은 없어서 비슷한 것 %d개를 찾았어요." % (words, total)
            else:
                msg = "%d개 찾았어요." % total if total <= n else "%d개 찾았어요. 최근 %d개부터 보여 줄게요." % (total, n)
            msg += "\n" + "\n".join("- %s · %s · %s" % (it["name"], it["where"], it["day"]) for it in res["items"])
            if vague or total > n:   # 좁히는 단추: 누르면 그 말로 다시 찾는다
                base = (words + " ") if words else ""
                if photo and res.get("kind") != "shot":
                    chips.append({"label": "스크린샷만", "send": "%s스크린샷 찾아줘" % base})
                if not res.get("when"):
                    chips.append({"label": "오늘 것만", "send": "오늘 %s%s 찾아줘" % (base, thing)})
                    chips.append({"label": "이번 주", "send": "이번 주 %s%s 찾아줘" % (base, thing)})
                if len(places) > 1:
                    chips.append({"label": "다운로드에서", "send": "다운로드 폴더에서 %s%s 찾아줘" % (base, thing)})
        out = {"where": where, "q": q, "total": res["total"], "items": res["items"], "places": places}
        return msg, dict(out, chips=chips) if chips else out

    def _find_plop(self, q):
        """플롭이 끝낸 일에서 찾는다 → (보일 글, talk.extra.find). 하나도 없으면 None (대화 AI 가 현황을 보고 답하게 둔다)."""
        res = find.plop(q, self.store, limit=6)
        if not res["items"] or (not res["words"] and not res["when"]):
            return None
        items = []
        for it in res["items"]:
            d = dict(it)
            if find.viewable(it.get("path")):   # 화면에서 바로 열 수 있는 결과
                d["url"] = "/jobs/%d/file" % it["id"]
            items.append(d)
        msg = "plop 이 한 일에서 %d개 찾았어요.\n" % res["total"] + "\n".join(
            "- %s · %s%s" % (it["title"], it["day"], (" · " + it["summary"][:80]) if it.get("summary") else "") for it in items)
        return msg, {"where": "plop", "q": q, "total": res["total"], "items": items}

    def _capture_quick(self, text, src, want, att):
        """금방 끝나는 부탁: 일 목록에 올리지 않고, 가볍게 시작해 답을 대화 말풍선에 적는다. 허락·동시 처리·램 문지기는 보통 일과 같은 길을 탄다."""
        st = self.store
        me = st.add_talk("me", text + att)
        reply = st.add_talk("hub", "", done=False, extra={"quick": {"state": "doing"}, "reply_to": me})
        eid = st.add_entry(text + att, src)
        jid = st.add_job(eid, text, rules.tidy(text), rules.cat(text), [], status="queued", body=text, front=True, size="light", want=want,
                         need="files", lvl="easy", kind="quick")
        st.update_job(jid, quiet=True, talk_id=reply)
        self._prepick(jid)
        st.set_talk(reply, "", done=False, extra={"quick": {"state": "doing", "job": jid}, "reply_to": me})
        st.changed()
        self.wake.set()
        return {"parts": [], "talk": {"id": me, "reply_id": reply}, "quick": {"job": jid}}

    def _quick_say(self, j, text, failed=False, state=None):
        """가벼운 부탁의 답을 그 말풍선에 적는다."""
        if j.get("talk_id"):
            ex = {"quick": {"state": state or ("failed" if failed else "done"), "job": j["id"]}}
            if mediaout and not failed:
                try:
                    text, mfiles = mediaout.extract(text)
                    if mfiles:
                        ex["media_files"] = mfiles
                except Exception:
                    text = mediaout.hide(text)
            self.store.set_talk(j["talk_id"], text, done=True, failed=failed, extra=ex)

    def _ref_att(self, text):
        """맡기는 말이 최근 스크린샷·사진을 가리키면 찾아서 작업실에 복사하고 (첨부 글 덩어리, 일에 남길 한 줄) 을 돌려준다. 아니면 ("", None)."""
        if not find or not self._light_conf("find").get("attach", True):
            return "", None
        try:
            w = find.wanted(text)
            if not w:
                return "", None
            got = find.shots(w["n"], w["kind"], w["since"])
            name = "스크린샷" if w["kind"] == "shot" else "사진"
            if not got:
                why = find.why_none()
                if find.photos_blocked():
                    self._photos_ask()
                note = "말씀하신 최근 %s을 Mac 에서 찾지 못했어요.%s" % (name, (" " + why) if why else "")
                return ATT_MARK + "(사용자가 말한 최근 %s을 plop 이 Mac 에서 찾아봤지만 없었다. 그 그림 없이 할 수 있는 데까지 하고, 결과의 '못 한 것'에 그림을 받지 못했다고 적는다.)" % name, note
            block = find.attach(got)
            if not block:
                return "", None
            return block, "최근 %s %d장을 찾아 붙였어요 (가장 최근: %s)." % (name, len(got), find.day_text(got[0][1]))
        except Exception as e:
            sys.stderr.write("[plop] ref attach error %s\n" % type(e).__name__)
            return "", None

    def _capture_me_drop(self, text, src, mode, want, att):
        """AI 가 나누기 전에 바로 처리할 것: 기억을 다루는 말(aboutme)과 설명 없이 던진 주소·파일(dropin). 해당 없으면 None."""
        if mode == "task":
            return None
        cmd = aboutme.command(text, has_maybe=bool(aboutme.brief(self.store)["maybe"])) if not att else None
        if cmd and self.reads(text, src, mode, want) and not aboutme.plainly(self.store, text, cmd):
            cmd = None
        if cmd:
            out = {"parts": [], "me": cmd["op"]}
            if cmd["op"] == "mine":   # "내일 3시 치과 기억해 줘"는 오래 둘 사정이 아니라 잊지 말아야 할 일
                got = keep.put(self.store, cmd["text"], src)
                say = got["say"]
                if got["to"] == "schedule":
                    out["schedule"] = [got["schedule"]]
                else:
                    out["memo"] = "add"
            else:
                say = aboutme.handle(self.store, cmd)
            me = self.store.add_talk("me", text)
            out["talk"] = {"id": me, "reply_id": self.store.add_talk("hub", say)}
            self.store.changed()
            return out
        lcmd = linkmemo.command(text) if (linkmemo and not att) else None
        if lcmd and self.reads(text, src, mode, want) and not linkmemo.plainly(self.store, lcmd):
            lcmd = None
        if lcmd:
            res = linkmemo.handle_command(self.store, self, lcmd)
            me = self.store.add_talk("me", text)
            rep = self.store.add_talk("hub", res["say"], extra=res.get("extra"))
            self.store.changed()
            if res.get("parts"):
                self.wake.set()
            return {"parts": res.get("parts") or [], "memo": lcmd["op"], "talk": {"id": me, "reply_id": rep}}
        d = dropin.thrown(text, att, by_ai=self.reads(text, src, mode, want))
        if d:
            return {"parts": [], "talk": self._to_talk(text + att, src, forced=True, want=want, hint="drop", drop=d),
                    "drop": [i["type"] for i in d["items"]]}
        return None

    FEEDBACK_NOTE = "plop 피드백으로 적어 뒀어요. plop 을 만드는 쪽에서 읽고 고칩니다."

    # ------------------------------------------------------------ v1.13 바깥 연결 (캘린더·메일·드라이브)
    def _link_plan(self, text, act=None):
        try:
            rest = [n for n, until in list(self.cool.items()) if until > time.time()] + [n for n, pct in self._used().items() if pct >= 100]
            return connectors.plan(str(text or "").split(ATT_MARK)[0], resting=rest, act=act)
        except Exception:
            return None

    def _link_ask(self, text):
        """일 목록이 아니라 대화로 가야 하는 연결 부탁: 보기만 하는 것, 연결이 없다는 안내."""
        p = self._link_plan(text)
        return bool(p and p["route"] in ("reply", "light"))

    def _link_look(self, q, ans, cuts):
        """답하는 AI 가 앞 대화를 읽고 넘긴 말("그 다음 날은?" → "내일 캘린더 일정이 몇 개인지 알려 주기")이 연결을 보기만 하면 되는 것이면 그 풀어 쓴 뜻.
        일로 만들면 몇 분이 걸리므로, 그 연결을 열어 이 자리에서 다시 답하게 한다."""
        own, line = self._link_plan(q), " ".join(p for _, p in cuts)
        if any(m != MARK_TASK or not p for m, p in cuts) or ans and not _ACK.fullmatch(ans) or own and own["route"] == "task":
            return None
        return line if self._link_ask(line) else None

    def _feedback(self, texts, src, reply=None, say=True):
        """플롭 자체에 대한 의견을 적어 두고, 대화에 받았다고 알린다."""
        items = [{"id": self.store.add_feedback(t, src, quiet=True), "text": t} for t in texts if t.strip()]
        talk = None
        if reply is not None:
            self.store.set_talk(reply, self.FEEDBACK_NOTE, done=True)
        elif say:
            me = self.store.add_talk("me", "\n".join(texts))
            talk = {"id": me, "reply_id": self.store.add_talk("hub", self.FEEDBACK_NOTE)}
        self.store.changed()
        return items, talk

    def fix_mode(self):
        return str(config.get().get("feedback_mode") or "job") != "note"

    def is_fix(self, j):
        return bool(j) and str(j.get("body") or "").startswith(PLOPFIX_TAG)

    def _mark_fix(self, jid, src, record=True):
        """이 일을 '플롭 고치기' 일로 표시하고, 피드백 목록에도 '바로 고치는 중'으로 남긴다 (1.11.5)."""
        j = self.store.job(jid)
        if not j:
            return
        if not self.is_fix(j):
            self.store.update_job(jid, quiet=True, body=PLOPFIX_TAG + str(j.get("body") or j.get("raw") or j["title"]))
        if not j.get("topic"):
            self.store.update_job(jid, quiet=True, topic=FIX_TOPIC)
        if record:
            fid = self.store.add_feedback(str(j.get("raw") or j["title"]), src, quiet=True)
            self.store.set_feedback(fid, "taken", "바로 고치는 중")  # split-1210 일 번호는 화면에 안 보임

    def _capture_tasks(self, text, pieces, src, want=None, note=None, sense=False):
        """글 하나(text)를 일들(pieces)로 올린다. sense: pieces 가 받은 글을 자른 것이 아니라 대화 AI 가 앞 대화까지 읽고 풀어 쓴 줄들이다."""
        places = [request_scope.place(raw) for raw in pieces]   # 이 일만의 작업 폴더. None 이면 글에 정해진 것을 따른다
        eid = self.store.add_entry(text, src, **({"sense": "\n".join(pieces)} if sense else {}))
        parts = []
        for raw, place in zip(pieces, places):
            jid = self.store.add_job(eid, raw, rules.tidy(raw), rules.cat(raw), rules.default_plan(), want=want)
            if place is not None:
                self.store.set("folder:job:%d" % jid, place)
            if note:
                self.store.note(jid, note, quiet=True)
            self.store.note(jid, "요청 접수 · 바로 준비 중", quiet=True)
            pick = self._prepick(jid)
            est = estimate.attach(self, jid) if estimate else None   # 규칙으로 본 첫 어림 (나누기가 끝나면 다시 어림한다)
            j = self.store.job(jid)
            part = {"id": jid, "raw": j["raw"], "title": j["title"], "cat": j["cat"]}
            if pick:
                part["pick"] = {k: pick[k] for k in ("engine", "label", "why", "by", "need", "model") if pick.get(k)}
            if est:
                part["estimate"] = {k: v for k, v in est.items() if k != "at" and v is not None}
            parts.append(part)
            if linkmemo and "[참고 메모 #" not in str(raw or "") and linkmemo.find_urls(raw):
                with oops.quiet():
                    linkmemo.record_applied_job(self.store, jid, raw)
        self.store.changed()
        self.plan_q.put(eid)
        return parts

    # ------------------------------------------------------------ 바로 답하기
    @staticmethod
    def _status_place(row):
        """현황 줄에 붙이는 프로젝트 이름. 제목에 이름이 없는 일도 "그 앱 어디까지 됐어?"에 답하게 한다."""
        name = str(row.get("topic") or "").strip()
        return " (프로젝트: %s)" % ("plop" if name in (FIX_TOPIC, "플롭") else name) if name else ""

    @classmethod
    def _status_job(cls, j):
        """현황의 일 한 줄. 어디까지 왔고 지금 무엇을 하는지까지 적어 "어디까지 됐어?"에 바로 답하게 한다 (fast5-1223)."""
        step, title = ["받음", "정리", "작업", "검토", "끝"][j["step"]], j["title"] + cls._status_place(j)
        if j.get("failed"):
            return "- 멈춤: %s [%s] (까닭: %s)" % (title, step, str(j.get("error") or "모름")[:200])
        if j.get("waiting"):
            return "- 사용자 답을 기다림: %s [%s]" % (title, step)
        if j.get("status") not in ("running", "planning"):
            return "- 차례를 기다림: %s [%s]" % (title, step)
        plan = [p for p in j.get("plan") or [] if isinstance(p, dict) and p.get("t")]
        cur = next((n for n, p in enumerate(plan) if p.get("s") == "c"), None)
        if cur is not None:
            step += ", %d단계 가운데 %d째: %s" % (len(plan), cur + 1, str(plan[cur]["t"])[:40])
        now = str(j.get("now") or "")
        return "- 하는 중: %s [%s]%s" % (title, step, " 지금: " + now[:80] if now else "")

    def _status_text(self):
        st = self.store.state()
        lines = [self._status_job(j) for j in st["jobs"][:12]]
        for a in st["asks"][:5]:
            lines.append("- 확인 기다리는 카드: %s / %s" % (a["title"], a["what"][:80]))
        for d in st["done"][:8]:
            lines.append("- 끝냄 %s %s: %s%s%s" % (d["day"], d["at"], d["title"], self._status_place(d), (" → " + d["summary"][:120]) if d.get("summary") else ""))
        if not st["jobs"]:
            lines.insert(0, "- 하는 중이거나 기다리는 일: 없음")
        for m in [m for m in st.get("mine", []) if not m["done"]][:8]:
            lines.append("- %s이(가) 확인할 것: %s" % (config.owner_name(), m["title"]))
        if schedule.SCH:
            lines += schedule.SCH.brief()
        with oops.quiet():
            names = _disp.names(self.store) if _disp else []
            if names:
                lines.append("- 사용자의 프로젝트: " + ", ".join(names))
        u = st["usage"]
        lines.append("- 사용량: 5시간 %s, 이번 주 %s" % ("%s%%" % u["five"] if u.get("five") is not None else "모름", "%s%%" % u["week"] if u.get("week") is not None else "모름"))
        with oops.quiet():   # v1.13 바깥 연결
            lines.append("- " + connectors.text())
            c = cloud.summary()
            if c["at"]:
                lines.append("- 클라우드 작업 %d개 (일하는 중 %d, 내 차례 %d, %s분 전 소식)" % (c["total"], c["busy"], c["wait"], c["age"] // 60))
        lines.append("- 지금 시각: " + time.strftime("%Y-%m-%d %H:%M"))
        if sessions:   # 이 컴퓨터에 열려 있는 AI 세션 (v1.12)
            with oops.quiet():
                lines.append("[이 Mac 에 열려 있는 AI 세션]\n" + sessions.text(limit=10))
        return "\n".join(lines)

    def _history_text(self, q):
        """물음에 나온 말로 플롭이 끝낸 일 전체에서 찾은 것 (현황 글의 최근 몇 개에 없을 수 있어서, v1.12)."""
        if not find:
            return ""
        try:
            res = find.plop(q.split(ATT_MARK)[0][:300], self.store, limit=5)
        except Exception:
            return ""
        if not res["items"] or not res["words"]:
            return ""
        return "[plop 이 예전에 끝낸 일 가운데 이 물음과 낱말이 겹치는 것]\n" + "\n".join(
            "- 일 %d · %s · %s%s%s" % (it["id"], it["day"], it["title"], (" → " + it["summary"][:120]) if it.get("summary") else "",
                                      (" (파일: %s)" % it["path"]) if it.get("path") else "") for it in res["items"]) + "\n\n"

    def _talk_warm_ok(self, eng, link=None):
        """talkfast-1203 이 대화를 켜 둔 Claude 로 답할 수 있나 (바깥 연결 도구를 쓰는 말은 예전 길)."""
        return eng.type == "claude_code" and not link and config.get().get("talk_warm", True) is not False

    def _warm_keeper(self):
        """talkfast-1203 새 대화가 오면 바로 받도록 대화 AI 하나를 미리 켜 둔다. 램이 모자라면 끈다."""
        rest = 5   # 다시 켠 뒤 첫 말도 기다리지 않게 처음은 곧바로
        tidied = 0
        while True:
            time.sleep(rest)
            rest = 60
            try:
                self._keep_warm()
                if time.time() - tidied > 3600:
                    tidied = time.time()
                    talkctx.tidy(self.store, TALK_KEEP)
            except Exception as e:
                sys.stderr.write("[plop] 대화 AI 미리 켜 두기: %s\n" % type(e).__name__)

    def _keep_warm(self):
        """지금 대화를 맡을 AI 의 새 자리를 켜 두고, 오래 쉰 자리는 닫는다 (engines/warm.py). 다시 켠 뒤 첫 말도 기다리지 않는다."""
        from engines import warm
        free = sessions.mem_free() if sessions else None
        if config.get().get("talk_warm", True) is False or (free is not None and free < 15):
            warm.close_all()
            return
        now = time.time()
        ready = {}
        for name in engines.confs():
            eng = engines.get(name)
            if not eng or not eng.keeps_warm or eng.conf.get("warm") is False:
                continue
            if eng.available() and self.cool.get(name, 0) <= now:
                ready[name] = eng
            else:
                warm.pool(name).close()   # 한도로 쉬는 AI 를 켜 둘 까닭이 없다
        if not ready:
            return
        plain, kept = route.request("", role="talk"), set()
        for req in [plain] + ([dict(plain, web=True)] if warm.room(free) > 2 else []):   # 램이 넉넉하면 인터넷을 찾는 말을 맡는 AI 도. 둘이 같은 AI 면 자리 하나로 충분하다
            pairs, _, _ = self._choose_talk(req)
            if not pairs or pairs[0][0].name in kept or pairs[0][0].name not in ready:
                continue
            kept.add(pairs[0][0].name)
            r0 = self._talk_req(pairs[0][0], pairs[0][1], "", talk_prompt(*pairs[0], drawing.aid(self.store, self.cool)))
            r0.warm = True
            w0 = pairs[0][0].start(r0)
            if isinstance(w0, warm.WarmRun):
                w0.learn()
        for name in ready:
            p = warm.pool(name)
            p.most = warm.room(free)
            p.keep(rest=TALK_KEEP)

    def _talk_req(self, eng, model, prompt, system, folder=None, resume=None, limit=None, allow=None, effort=""):
        """대화 한 차례의 주문서. 미리 켜 두는 자리와 켜는 모양이 같아야 해서 한곳에서 만든다."""
        return Req("talk", prompt, system=system, model=model, cwd=workfolders.start_folder(folder, WORK_DIR), resume=resume, tools="read",
                   stream=True, timeout=limit or timeout("talk"), plop_url=self.plop_url, data_dir=DATA, here=HERE,
                   effort=effort or str(config.get().get("talk_effort") or "medium"),   # 1.16.6 대화는 Opus 를 보통 노력으로: 빠르면서 덜 엉뚱하게
                   allow=allow)

    def _talk_loop(self):
        while True:
            reply, q, src, forced, want, hint = (tuple(self.talk_q.get()) + (None,))[:6]
            try:
                location = workfolders.of_talk(self.store, reply)
                if not workfolders.still_here(location):
                    self.store.set_talk(reply, "선택한 폴더가 이동했어요. ‘폴더 찾기’에서 다시 골라 주세요.", done=True, failed=True)
                else:
                    with request_scope.using(location, self.store.get("reqperm:talk:%d" % reply), self.store.get("reqcap:talk:%d" % reply)):
                        self._talk(reply, q, src, forced, want, hint)
            except Exception as e:
                oops.note(e)
                self.store.set_talk(reply, "답하다가 문제가 생겼어요 (%s). 다시 물어봐 주세요." % type(e).__name__, done=True, failed=True)
            self.drops.pop(reply, None)

    def _talk(self, reply, q, src, forced, want=None, hint=None, means=None):
        """means: 먼저 답하려던 AI 가 앞 대화까지 읽고 풀어 쓴 뜻 (_link_look)."""
        st = self.store
        hint = hint if room_of(hint) or hint == "drop" else None   # 예전 판이 받아 둔 말에는 지금 쓰지 않는 표시가 남아 있을 수 있다
        if self.drops.get(reply) or dropin.has_video(q) or dropin.has_pin(q) or dropin.pin_ref(q):   # 던진 것, 유튜브·핀터레스트가 든 말은 그것을 열어 볼 수 있는 AI 에게 (링크·파일 던지면 알아서)
            return self._talk_drop(reply, q, src, forced, want, hint)
        # 물음도 내용을 보고 고른다. 빨라야 하므로 낱말 규칙만 쓴다.
        link = self._link_plan(means or q)  # v1.13 바깥 연결. 낱말로는 어떤 연결 이야기인지만 알고, 그 연결을 보거나 바꿔야 하는 말인지는 답하는 AI 가 정한다
        if link and link.get("missing") and connectors.recheck():
            link = self._link_plan(means or q)
        if link and link["route"] == "task" and not forced and rules.kind(q.split(ATT_MARK)[0]) != "task":
            link = self._link_plan(means or q, "read")   # askfirst-1203 시키는 말이 아니라 물음이면 그 연결의 보기 도구를 열어 준다
        if link and link["route"] == "task":
            link = None
        holder = (link or {}).get("engine")   # 그 연결을 가진 AI 에게, 읽기 도구만 열어서
        kept = None if config.who(want) or holder else talkctx.chosen(st.get(self._sess_key(hint, reply)), TALK_KEEP)   # 사람이 고른 AI 와 하던 대화는 그 AI 가 잇는다
        front = config.who(want) and want or holder or kept   # 이 말에 답할 AI. 사용자가 고른 것(want)은 넘긴 일에도 이어진다
        req = route.request(q, role="talk")
        req["stay"] = talkctx.lately(st.get(self._sess_key(hint, reply)), TALK_STAY)
        category = rules.cat(q.split(ATT_MARK)[0])
        cands, ch, pick = self._choose_talk(req, cat=category, want=front, how="resume" if kept else "user")
        if holder:
            cands = [c for c in cands if c[0].name == holder] or cands
            if cands and cands[0][0].name != holder:
                link = dict(link, route="reply", text="%s 내용은 볼 수 있는 AI 가 쉬고 있어서 지금은 확인할 수 없어요.%s" % (link["label"], self._limit_hint(holder)))
                holder = None   # 그 AI 를 지금 쓸 수 없다: 보통 대화로 답하게 둔다 (연결 도구 없이)
        if not cands:
            if link and link["route"] == "reply":   # 답할 AI 가 없어도 연결 안내는 할 수 있다
                st.set_talk(reply, link["text"], done=True)
            elif forced or not self._split_by_rules(reply, q, src, hint, want):
                st.set_talk(reply, self._missing_text(ch), done=True, failed=True)
            return
        before = got = None
        limit_eng = next((e for e, _ in ch if e.auth != "local" and self.cool.get(e.name, 0) > time.time()), None)
        for n, (eng, model) in enumerate(cands):
            why = (pick or {}).get("why") if n == 0 else route.fixed(eng, "handoff", extra=_fell(before, got))["why"]
            got = self._talk_one(reply, q, src, forced, eng, model, more=n + 1 < len(cands), why=why, hint=hint, link=link, limit_eng=limit_eng, want=want, means=means)
            if got not in ("next", "next_limit", "next_login", "next_model"):
                return
            if got == "next_limit":
                limit_eng = eng
            fresh = self._choose_talk(req, cat=category, want=front)[0]
            self._handoff_order(cands, n, [c for c in fresh if not holder or c[0].name == holder], got == "next_model")
            if len(cands) == n + 1:
                if forced or not self._split_by_rules(reply, q, src, hint, want):
                    st.set_talk(reply, self._missing_text(ch), done=True, failed=True)
                return
            before = eng

    def _talk_drop(self, reply, q, src, forced, want=None, hint=None):
        """_talk 와 같되, 부탁에 필요한 것을 던진 것에 맞춘다: 유튜브·영상은 소리와 화면을 받을 수 있는 AI(능력 카드 hear), 주소는 인터넷."""
        st, drop = self.store, self.drops.get(reply)
        req = dropin.req(drop, q) if drop else dropin.need(q, route.request(q, role="talk"))
        category = rules.cat(q.split(ATT_MARK)[0])
        cands, ch, pick = self._choose_talk(req, cat=category, want=want)
        if not cands:
            st.set_talk(reply, self._missing_text(ch), done=True, failed=True)
            return
        before = got = None
        limit_eng = next((e for e, _ in ch if e.auth != "local" and self.cool.get(e.name, 0) > time.time()), None)
        if drop:   # split-1210 열어 볼 수 없는 AI(로컬 Gemma 등)는 넘길 곳에서 뺀다. 예전엔 앞 AI 가 한도면 Gemma 가 받아 앞 대화의 다른 링크 답을 베껴 냈다
            able = [c for c in cands if self._can_open(c, req)]
            if not able:
                le = limit_eng or next((e for e, _ in ch if e.auth != "local"), None)
                if le is not None and self.cool.get(le.name, 0) > time.time():
                    msg = "%s 사용 한도에 닿아서 지금은 답할 수 없어요." % le.label + (self._limit_hint(le.name) if le.type == "claude_code" else "") + talkretry.LIMIT_TAIL
                else:
                    msg = "답하지 못했어요. 잠시 뒤 다시 물어봐 주세요. (지금은 이 링크를 열어 볼 수 있는 AI 가 없어요)"
                self._route(reply, "talk")
                if not (heldbox and le is not None and heldbox.take(self, reply, q, src, forced, hint, le)):
                    st.set_talk(reply, msg, done=True, failed=True)
                return
            cands = able
        for n, (eng, model) in enumerate(cands):
            why = (pick or {}).get("why") if n == 0 else route.fixed(eng, "handoff", extra=_fell(before, got))["why"]
            got = self._talk_one(reply, q, src, forced, eng, model, more=n + 1 < len(cands), why=why, hint=hint, limit_eng=limit_eng, want=want)
            if got not in ("next", "next_limit", "next_login", "next_model"):
                return
            if got == "next_limit":
                limit_eng = eng
            fresh = self._choose_talk(req, cat=category, want=want)[0]
            self._handoff_order(cands, n, [c for c in fresh if not drop or self._can_open(c, req)], got == "next_model")
            if len(cands) == n + 1:
                st.set_talk(reply, self._missing_text(ch), done=True, failed=True)
                return
            before = eng

    @staticmethod
    def _can_open(pair, req):
        """split-1210 이 AI 가 던진 것을 직접 열어 볼 수 있나 (능력 카드의 web·see·hear 와 도구)."""
        try:
            card = route.card(pair[0], pair[1])
        except Exception:
            return True
        need = [u for u in ("web", "see") if (req or {}).get(u)]   # 소리(hear)는 다른 AI 가 보고 적은 내용으로 답할 수 있어 거르지 않는다
        if need and card.get("tools") is False:   # 주소를 열거나 받아 둔 그림을 Read 로 열 도구가 없다
            return False
        return all(card.get(u) is not False for u in need)

    @staticmethod
    def _handoff_order(cands, n, fresh, retry_model=False):
        """새 배정에서 이미 실패한 계정을 뺀다. 시작 전 거절만 같은 계정의 다른 모델을 허용한다."""
        tried = {e.name for e, _ in cands[:n + 1]}
        if retry_model:
            tried.discard(cands[n][0].name)
        attempted = {(e.name, m) for e, m in cands[:n + 1]}
        remaining = [c for c in harness.remaining(fresh, tried) if (c[0].name, c[1]) not in attempted]
        cands[n + 1:] = remaining[:max(0, 16 - n - 1)]

    def _rejected_model(self, eng, model, result):
        if not model or not harness.rejected(result):
            return False
        with self.lock:
            key = "%s:%s" % (eng.name, model)
            self.mcool[key] = max(self.mcool.get(key, 0), time.time() + 300)
        return True

    def _talk_made(self, reply, me):
        """답할 자리를 만들었다. 답하는 쪽이 읽기 전에 어느 스레드의 말인지 적어 둘 수 있게 알린다(talkabout)."""
        fn = getattr(self, "talk_made", None)
        if fn:
            with oops.quiet():
                fn(reply, me)

    def _talk_place(self, reply):
        """이 말을 어디서 보냈나: "thread:번호"(스레드 안), "job:번호"(결과 화면), 첫 화면이면 "" (talkabout)."""
        fn = getattr(self, "talk_place", None)
        try:
            return (fn(reply) or "") if fn and reply else ""
        except Exception as _oops_e:
            oops.note(_oops_e)
            return ""

    def _sess_key(self, hint, reply=None):
        """대화방·스레드·결과 화면마다 대화를 따로 잇는다(room-1217, fast5-1223). 다른 일 이야기가 섞이면 엉뚱하게 알아듣고 문맥도 커진다."""
        r = room_of(hint)
        if r:
            return "talk_session:room:" + re.sub(r"\s+", "", r).lower()
        at = self._talk_place(reply)
        return "talk_session:" + at if at else "talk_session"

    def _talk_inside(self):
        """스레드 안에서 한 말의 번호(room.note_sent 가 적은 것)와 그 답."""
        try:
            import room as _room
            mine = _room._marks(self.store)[1]
        except Exception as _oops_e:
            oops.note(_oops_e)
            return ()
        return mine | {i + 1 for i in mine}   # 답할 자리는 내 말 바로 다음 번호로 만든다

    @staticmethod
    def _fresh_seat(eng, sid):
        """문맥이 다 찬 대화의 자리를 닫고 새 자리를 켜 둔다."""
        with oops.quiet():
            from engines import warm
            warm.pool(eng.name).leave(sid)
            warm.pool(eng.name).keep(rest=TALK_KEEP)

    def _talk_one(self, reply, q, src, forced, eng, model, more, why=None, hint=None, link=None, limit_eng=None, want=None, means=None, again=False):
        st = self.store
        # fast5-1223 지시문은 늘 같은 글이고, 현황·기억·안내는 받은 말 앞에 붙는다. 이어 하는 대화에는 아직 보내지 않은 것만 간다(talkctx).
        base = talk_prompt(eng, model, drawing.aid(st, self.cool))
        key = self._sess_key(hint, reply)
        rec = st.get(key)
        ref = config._ref(want or "")
        picked = ref["engine"] or talkctx.chosen(rec, TALK_KEEP)
        hard = ref.get("effort", "") if ref["engine"] in ("", eng.name) else ""
        hard = "high" if hard == route.FINISH else hard   # 답 한 번으로 끝나는 말에는 완주할 것이 없다
        if hard and model:
            model = route.apply_effort_model(eng, model, hard)
        sess, resume = talkctx.begin(rec, eng.name, TALK_KEEP)
        if resume and talkctx.must_forget(sess, aboutme.alive(st)):
            sess, resume = talkctx.fresh(eng.name), None
        side = False   # talkfast-1203 같은 대화를 다른 차례가 답하는 중이면 이 말은 새 대화로 (앞 대화 몇 줄을 붙여서)
        folder = workfolders.picked(workfolders.current())
        if folder:   # 사용자가 고른 폴더에서 여는 대화는 다른 자리의 대화를 잇지도, 다음 말에 이어지지도 않는다. plop 이 찾은 폴더는 하던 대화에 알려만 준다
            sess, resume, side = talkctx.fresh(eng.name), None, True
        if resume:
            with self._tlock:
                if time.time() - self._tbusy.get(resume, 0) < timeout("talk") + 30:
                    sess, resume, side = talkctx.fresh(eng.name), None, True
                else:
                    self._tbusy[resume] = time.time()
        busy_sid = resume
        know = aboutme.context(st, q, "talk")   # 기억해 둔 것과, 새로 알게 된 사정을 적는 법. 한 대화에 한 번이면 되는 것들
        talkctx.told(sess, know)
        know += workfolders.note(workfolders.current())
        now_sys = ""                            # 이번 말에만 붙는 지시
        drop = self.drops.get(reply)
        if drop:
            now_sys += dropin.system(drop, read_prompt("drop.md"), route.card(eng, model), store=st)
        elif dropin.has_pin(q) or dropin.pin_ref(q):   # [pin] 핀터레스트: 미리 읽고 받아 둔 그림을 붙인다 (주소 없이 "보낸 핀"을 말해도)
            now_sys += dropin.pin_context(q, route.card(eng, model), store=st)
        else:   # "이 영상 요약해 줘 <주소>"처럼 시킨 말과 함께 온 영상도 던진 것처럼 내용을 붙인다
            now_sys += dropin.asked_video(q)
        if linkmemo:
            with oops.quiet():
                know += "\n\n" + (linkmemo.context(st, q) or "")   # 저장해 둔 링크·메모 중 관련 항목 자동 첨부
                urls = linkmemo.find_urls(q) if not drop else []
                if urls:
                    pt = linkmemo.programs_text(st)
                    if pt:
                        know += "\n\n" + pt
                    for u in urls[:2]:
                        if dropin.classify(u)["type"] in ("web", "gdoc"):
                            now_sys += linkmemo.web_preview_block(u)
                    now_sys += ("\n\n[링크 메모·적용 제안 남기기]\n링크가 담긴 대화다. 내용을 읽고 사용자가 보낸 의도를 파악한 뒤, "
                                "물은 것에만 답한다. 적용 방안이나 제안은 답에 늘어놓지 않는다(memo-1210). "
                                "답 맨 끝 줄에만 아래 형식으로 덧붙인다(화면에는 보이지 않고 메모에 조용히 남는다):\n"
                                "[링크메모] 적용 또는 메모 | 제목(40자 안) | 보낸 이유 한 줄 | 대표 프로그램(없으면 없음) | 대표 적용 제안 한 줄(없으면 없음) | 태그1, 태그2\n"
                                "[적용제안] 프로그램명 | 구체적인 적용 방안 한 줄 | 기대 효과나 이유\n"
                                "[적용제안] 줄은 지금 프로젝트나 열린 줄에 실제로 닿는 쓰임이 분명할 때만, 많아야 두 줄 적는다. "
                                "닿는 곳이 없거나 구상(때와 방법이 정해지지 않은 생각)이면 생략한다. 억지로 잇지 않는다.")
        if forced:
            now_sys += "\n(이번 말은 사용자가 '물어보기'로 정해서 보냈다. `[일로 넘김]` 을 쓰지 말고 답한다.)"
        if room_of(hint):   # room-1217 프로젝트 대화방: 그 프로젝트의 줄과 최근 흐름을 보고 대화로 답한다
            with oops.quiet():
                import room as _room
                know += "\n\n" + (_room.context(st, room_of(hint), reply) or "")
        rc = getattr(self, "route_context", None)   # v1.14 말 나누기: 사용자가 예전에 고친 나누기를 보기로
        if rc and not forced and not hint:
            with oops.quiet():
                know += "\n\n" + (rc(q) or "")
        started = time.time()
        limit = dropin.timeout(drop, timeout("talk"))   # 영상은 보는 데 오래 걸린다
        opened = None   # 이번 답에 열어 줄 바깥 연결
        if link:
            inside = "사용자의 %s 안을 봐야 답할 수 있는 말이면" % link["label"]
            if link["route"] == "reply":   # 이어져 있지 않거나 지금은 볼 수 없다
                now_sys += "\n\n(%s 이렇게 알린다: %s)" % (inside, link["text"])
            elif link["engine"] == eng.name:
                opened = link
                now_sys += "\n\n(%s 아래 연결을 쓴다. 그 안을 바꾸거나 보내는 일은 넘긴다. 다른 말이면 쓰지 않는다.)\n%s" % (inside, link["guide"])
        if again:   # 찾아 달라는 말에 찾지 않고 답했다 (아래)
            now_sys += "\n(찾아 달라는 말인데 방금은 찾지 않고 답했다. 사용자는 그 답을 보지 못했다. 앞 대화의 조건을 모두 담아 지금 인터넷에서 찾고, 찾은 것으로 처음부터 답한다.)"
        if means:
            now_sys += "\n(앞 대화까지 읽으면 '%s'라는 말이다. 위에 적힌 대로 답할 수 있으면 넘기지 말고 바로 답한다.)" % means
        asks = route.request(q, role="talk")
        lacks = [need for need in ("web", "see") if route.card(eng, model).get(need) is False]
        cannot = [say for need, say in (("web", "인터넷에서 찾아보는 것"), ("see", "사진을 보는 것")) if asks[need] and need in lacks]
        if cannot:   # 찾거나 볼 수 있는 AI 를 잇지 않았다. 지어내지 않게 한다
            now_sys += "\n(지금 너는 %s은 할 수 없다. 그래야만 아는 것을 물었으면 짐작해 말하지 말고 지금은 할 수 없다고 한 문장으로 말한다. 그러지 않아도 되는 말이면 그대로 답한다.)" % " 또는 ".join(cannot)
        if ATT_MARK in q:   # plopcheck-1201: 붙인 파일부터 바로 (Gemini 가 사진 하나에 다른 파일·웹까지 뒤져 2분 넘게 걸리던 것, 바로 열면 20초 안팎)
            now_sys += ("\n(이번 말에는 붙인 파일이 있다. [첨부]에 적힌 경로의 파일부터 곧바로 Read 로 열어 직접 보고 답한다. "
                        "다른 파일이나 인터넷은 꼭 필요할 때만 찾는다. Read 로 바로 열 수 없는 형식은 그 줄 아래의 뽑은 글·푼 자리·미리보기 그림을 본다. "
                        "파일을 바꾸거나 고치거나 새로 만들어야 하면, 또는 여기서 더 들여다볼 수 없으면 일로 넘긴다. 열지 못했으면 무엇이 막혔는지 짧게 말한다.)")
        para = lambda s: s.strip() + "\n\n" if s and s.strip() else ""
        note = para(talkctx.unsent(sess, know)) + talkctx.status(sess, self._status_text())
        if (not resume or sess.get("last")) and not room_of(hint) and not (drop and drop.get("bare")) and not self._talk_place(reply).startswith("thread:"):
            note += talkctx.recent(st, reply, inside=self._talk_inside(), after=sess["last"] if resume else None)   # split-1210 링크만 던진 말은 앞 대화를 붙이지 않는다(다른 링크 답을 베끼던 것). 줄과 대화방은 제 흐름을 받는다
        note += para(self._attached(reply))
        note += para(talkctx.unsent(sess, self._history_text(q)))
        if now_sys.strip():
            note += "[이번 말에 덧붙는 지시]\n" + para(now_sys)
        warm = not folder and self._talk_warm_ok(eng, opened)
        question = extbox.question(reply, q, eng) if extbox else q
        known = bool(resume) and getattr(eng, "system_sticks", False) and sess.get("base") == talkctx.mark(base)   # 이 대화를 열 때 같은 지시문을 이미 받았다
        sess["base"] = talkctx.mark(base)
        treq = self._talk_req(eng, model, note.lstrip() + "[받은 말]\n" + question, "" if known else base, folder, resume, limit,
                              opened["tools"] if opened else None, effort=hard)
        try:   # 1.16.8 인터넷이 필요한 대화인가 (Gemini 는 필요할 때만 도구를 쓴다)
            # plopfix-215: 링크·사진·파일이 든 말도 도구가 있어야 열어 본다 (없으면 "열어 볼 수 없어요")
            treq.web = question != q or bool(drop) or bool(dropin.look(q)) or bool(asks.get("web"))
        except Exception:
            treq.web = True
        treq.warm = warm
        if not forced:   # 이 말에서 넘길 일이 나올 수 있다
            ahead = threading.Timer(0.3, self._ready_plan)
            ahead.daemon = True
            ahead.start()
        run = eng.start(treq)
        st.set_talk_engine(reply, eng.name, why)
        text, last_push, result, sid, handoff = "", 0.0, None, None, False
        routed, used, asked, local = False, 0, set(), False   # asked: 부른 웹 도구, local: 이 Mac 의 것도 읽었다
        first = {"seen": False, "cut": False}   # 1.16.7 첫 글자 문지기
        wait = float(config.get().get("talk_first_wait") or 40)

        def _first_guard():
            if not first["seen"]:
                first["cut"] = True
                with oops.quiet():
                    run.kill()
        def _net_guard():   # 끊긴 것이면 더 기다려도 소용없다
            if not first["seen"] and _offline(eng):
                first["offline"] = True
                _first_guard()
        guard, net = threading.Timer(wait, _first_guard), threading.Timer(OFFLINE_SEC, _net_guard)
        guard.daemon = net.daemon = True
        if more and wait > 0:
            guard.start()
        net.start()
        now = doing.Doing(st, reply, doing.first(q, again))
        for ev in now.watch(run.events()):
            t = ev["t"]
            if t in ("delta", "text", "tool"):
                first["seen"] = first["seen"] or time.time()
            if t == "tool":
                used += 1
                local = local or ev.get("name") not in WEB_TOOLS
            self._saw_web(ev, asked)
            if t == "session":
                sid = ev["id"]
            elif t == "limit":
                usage.note_rate_limit(st, ev["raw"], engine=eng.name)
            elif t in ("delta", "gap"):
                if t == "delta":
                    text += ev["text"]
                elif text and not text.endswith("\n"):
                    text += "\n\n"  # 도구를 쓴 뒤 이어지는 말
                plain = (mediaout.hide if mediaout else lambda s: s)((linkmemo.hide if linkmemo else lambda s: s)(aboutme.hide(text.lstrip())))
                if not handoff:
                    handoff = first_mark(plain)
                    if handoff:
                        now.hand(handoff)
                shown = hide_marks(plain)   # 답 끝의 `[기억]`·`[링크메모]`·`[보여주기]`·넘김 줄은 화면에 보이지 않게
                if not shown or any(m.startswith(shown) for m in MARKS):
                    continue   # 아직 보일 글이 없거나, 넘김 표시의 앞부분일 수 있으니 조금 더 본다
                if handoff and _acking(shown):
                    continue   # 넘기고 나서 받아 말하는 한 문장까지는 말풍선을 열지 않는다. 일로만 가는 말이면 물방울이 바로 일로 간다
                if not routed:   # v1.14: 넘김 표시가 아니라 답이 시작됐다 → 화면은 이제 말풍선을 펼친다 (한 번만)
                    routed = True
                    now.write()
                    self._route(reply, "talk")
                if time.time() - last_push > 0.2:
                    last_push = time.time()
                    st.set_talk(reply, shown, done=False)
            elif t == "result":
                result = ev
        guard.cancel()
        net.cancel()
        if busy_sid:
            with self._tlock:
                self._tbusy.pop(busy_sid, None)
        if first["cut"]:   # talk_first_wait 초 동안 한 글자도 없었다: 다음 AI 가 답한다
            result = {"ok": False, "text": "", "usage": dict((result or {}).get("usage") or {}), "fail": "down", "stderr": "첫 글자가 늦어 넘김", "offline": first.get("offline")}
        result = result or {"ok": False, "text": "", "usage": {}, "fail": "other", "stderr": ""}
        if not result.get("ok") and not first["seen"] and not first["cut"] and result.get("fail") not in ("limit", "login") and _offline(eng):
            result = dict(result, fail="down", offline=True)
        if result.get("ok") and eng.nudge and not handoff and not (result.get("text") or text or "").strip():   # 플롭-363 말없이 끝남
            result = dict(result, ok=False, fail="other")
        u = talkctx.own_usage(st, sid, result.get("usage"), bool(resume))
        u["ok"] = bool(result.get("ok"))
        if resume and not u["ok"] and not first["seen"] and not first["cut"] and result.get("fail") in (None, "other", "down"):
            # 이어 갈 대화가 사라졌다(AI 가 지웠거나 다른 계정): 새 대화로 한 번 더. 앞서 나눈 말은 함께 건넨다
            st.set(key, dict(talkctx.drop(rec, eng.name), chosen=picked, at=time.time()))
            return self._talk_one(reply, q, src, forced, eng, model, more, why=why, hint=hint, link=link, limit_eng=limit_eng, want=want, means=means)
        st.add_run(None, "talk", started, u, engine=eng.name, model=model)
        final = unwrap_marks((result.get("text") or text or "").strip())   # 플롭-512: `…` 로 감싼 넘김 줄도 넘김 줄로
        if u["ok"] and sid and not side:
            talkctx.said(sess, q, final)
            sess = talkctx.end(sess, sid, u, calls=used + 1, last=reply)
            st.set(key, talkctx.put(st.get(key), sess, TALK_KEEP, picked))   # 답하는 동안 다른 AI 가 답했을 수 있어 다시 읽는다
            if getattr(eng, "keeps_warm", False) and talkctx.full(sess):   # 다음 말은 새 대화다: 답이 끝난 지금 미리 켜 둔다
                threading.Thread(target=self._fresh_seat, args=(eng, sid), daemon=True).start()
        if getattr(self, "route_moved", None) and self.route_moved(reply):
            return   # v1.14: 사람이 답을 기다리지 않고 이미 다른 쪽으로 옮긴 말: 넘기거나 적지 않는다
        if u["ok"] and asked and not local:
            self._saw_names(final, know + self._status_text(), q)
        if u["ok"]:
            ans, cuts = cut_marks(final)
            if handoff and not cuts:   # 도구를 쓴 답은 마지막 말만 결과로 오기도 한다. 앞서 쓴 넘김 줄을 잃지 않는다
                cuts = cut_marks(text)[1]
            if cuts and (not forced or not ans):   # '물어보기'로 보낸 말은 답만 남긴다
                look = None if link or means or drop or ATT_MARK in q else self._link_look(q, ans, cuts)
                if look:
                    return self._talk(reply, q, src, forced, want, hint, means=look)
                read = used > 0 or ATT_MARK in q or "://" in q   # 이번 차례에 남이 쓴 글을 읽었다
                return self._talk_split(reply, q, src, ans, cuts, routed, hint=hint, want=want, drop=drop, read=read)
            final = ans
            if not used and not again and not opened and not drop and ATT_MARK not in q and _LOOK.search(q) and asks["web"] and "web" not in lacks and "[보여주기]" not in ans:
                return self._talk_one(reply, q, src, forced, eng, model, more, why=why, hint=hint, link=link, limit_eng=limit_eng, want=want, means=means, again=True)
        if not u["ok"]:
            fail = result.get("fail")
            if fail == "limit":
                self._cool(eng, result)
            if not first["seen"] and self._rejected_model(eng, model, result):
                return "next_model"
            if more and (fail in ("limit", "login", "down") or eng.nudge):
                st.set_talk(reply, "", done=False)  # 다음 AI 에게 넘긴다
                return {"limit": "next_limit", "login": "next_login"}.get(fail, "next")
            if not forced and not text.strip() and self._split_by_rules(reply, q, src, hint, want):
                return
            if fail == "limit":
                msg = "%s 사용 한도에 닿아서 지금은 답할 수 없어요." % eng.label + (self._limit_hint(eng.name) if eng.type == "claude_code" else "")
                msg += talkretry.LIMIT_TAIL if talkretry.has_link(q) else talkretry.LIMIT_TAIL_PLAIN
            elif limit_eng is not None:
                # 플롭-460: 유료 AI 가 한도에 닿아 대신 시도한 마지막 AI(로컬 등)도 실패한 경우, 한도 복구 대상으로 남긴다
                msg = "%s 사용 한도에 닿아서 지금은 답할 수 없어요." % limit_eng.label + (self._limit_hint(limit_eng.name) if limit_eng.type == "claude_code" else "")
                msg += talkretry.LIMIT_TAIL if talkretry.has_link(q) else talkretry.LIMIT_TAIL_PLAIN
            elif fail == "login":
                msg = self._login_text(eng)
            elif fail == "down":
                msg = _unreached(eng, result)
            elif fail == "timeout" or time.time() - started >= limit - 2:
                msg = (text.strip() + "\n\n" if text.strip() else "") + "답이 너무 오래 걸려 멈췄어요."
            else:
                msg = "답하지 못했어요. 잠시 뒤 다시 물어봐 주세요."
            self._route(reply, "talk")   # v1.14: 못 답해도 화면이 기다리다 멈추지 않게 갈 곳은 꼭 알린다
            if heldbox and (fail == "limit" or limit_eng is not None) and heldbox.take(self, reply, q, src, forced, hint, limit_eng or eng):
                return   # 플롭-481: 실패 줄 대신 받아 둔 말로. 풀리면 모아서 정리한 뒤 차례로
            st.set_talk(reply, msg, done=True, failed=True)
            return
        final, extra = self._dress(reply, q, final, drop, key)
        if not routed:   # 보일 글이 없던 답이다. 사진을 찾는 동안은 하는 일을 보이고, 다 되면 말풍선을 연다
            self._route(reply, "talk")
        st.set_talk(reply, final or self._only_kept(extra) or "(빈 답)", done=True, extra=extra or None)
        more = [k for k in extra if k != "rich" and not (k == "media_files" and all(f.get("in") for f in extra[k]))]   # 카드에 저절로 붙은 사진은 보여 달라고 한 것이 아니다
        if final and not forced and not more and drop is None and ATT_MARK not in q:
            offer.after(self, reply, q, final)

    @staticmethod
    def _only_kept(extra):
        """링크를 담아 두기만 한 답."""
        return keep.noted(extra["link_memo"]["title"]) if extra.get("link_memo") else ""

    def _dress(self, reply, q, ans, drop=None, key=""):
        """답에 딸린 표시 줄을 떼어 처리한다: `[기억]` 은 적어 두고, `[링크메모]` 는 메모로, `[보여주기]` 는 파일·찾은 것·사진·그린 그림으로 → (보일 답, talk.extra)
        key: 이 말이 이어지는 대화(_sess_key). 고쳐 그릴 앞 그림을 여기서 찾는다."""
        extra, ans = {}, reallink.fix(ans)
        ans, learned = aboutme.learn(self.store, ans, said=q.split(ATT_MARK)[0])   # 적었다고 답 끝에 알린다
        if learned:
            ans = (ans + "\n\n" + "\n".join(learned)).strip()
        if linkmemo:
            try:
                ans, saved = linkmemo.learn(self.store, q, ans, drop=drop, talk_id=reply, want_action=(drop or {}).get("want_action"))
                if saved:
                    extra["link_memo"] = linkmemo.talk_extra(saved)
            except Exception:
                ans = linkmemo.hide(ans)
        if mediaout:
            try:
                wants = []
                ans, files = mediaout.extract(ans, wants=wants)
                shown = self._show_rich(q, ans, files, extra, reply)
                draw = next((w for w in wants if w[0] == "draw"), None)
                wants = [w for w in wants if w[0] != "draw" and (w[0] != "web" or w[1] not in shown)]
                if wants:
                    doing.tell(self.store, reply, *("photo", "사진 찾는 중") if any(w[0] == "web" for w in wants) else ("find", "파일 찾는 중"))
                ans = self._fetch(q, ans, wants, files, extra)
                if draw:
                    ans = self._draw(reply, ans, draw, files, key)
                if files:
                    extra["media_files"] = files
            except Exception as _oops_e:
                oops.note(_oops_e)
                ans = mediaout.hide(ans)
        return ans, extra

    def _draw(self, reply, ans, want, files, key):
        """그림 한 장을 그려 답에 붙인다(drawing.py) → 보일 답."""
        _, title, look, redo = want
        eng, until = drawing.who(self.store, self.cool)
        base = self._drawn(reply, key, redo) if redo else ""
        if not eng:
            pic, msg = None, drawing.full(until) if until else "지금은 그림을 그릴 수 없어요. 설정 > AI 연결에서 Gemini 를 확인해 주세요."
        elif redo and not base:
            pic, msg = None, "앞에 그린 그림을 찾지 못했어요. 어떤 그림인지 말하면 새로 그릴게요."
        else:
            self._route(reply, "talk")   # 그리기 전에 알린다. 한참 걸리는 사이 폰에서 다른 앱을 보면 나중에 온 알림은 놓친다
            with doing.keep(self.store, reply, "photo", "그림 고치는 중" if redo else "그림 그리는 중"):
                pic, msg = drawing.draw(self.store, eng, title, look, os.path.join(config.workshop_dir(), "첨부", "그림"), base)
        if pic:
            files.append(dict(pic, drawn=key or "talk"))
        if _ACK.fullmatch(ans) or not pic and _SHOWS.fullmatch(ans):
            ans = ""
        return "\n\n".join(x for x in (ans, msg) if x) or ("고쳤어요." if redo else "그렸어요.")

    def _drawn(self, reply, key, said):
        """이 대화에서 plop 이 그린 그림 가운데 said 가 가리킨 파일, 파일을 적지 않았으면 가장 나중 것. 없으면 "" (AI 가 적은 다른 파일은 내보내지 않는다)."""
        name = os.path.basename(said) if "/" in said else ""
        for r in self.store.q("SELECT extra FROM talk WHERE id<? AND role='hub' AND extra LIKE '%\"drawn\"%' ORDER BY id DESC LIMIT 20", (reply,)):
            for f in json.loads(r["extra"]).get("media_files") or []:
                if f.get("drawn") == (key or "talk") and (not name or unicodedata.normalize("NFC", name) == unicodedata.normalize("NFC", f["name"])) and os.path.isfile(f["path"]):
                    return f["path"]
        return ""

    def _show_rich(self, q, ans, files, extra, reply):
        """답에 적은 곳·작품 카드와 영상에 사진, 지도, 주소를 찾아 붙인다(richtalk.py) → 카드에 이미 나온 이름들."""
        try:
            import richtalk
            if richtalk.names(ans):
                doing.tell(self.store, reply, "photo", "사진 찾는 중")
            pics, got = richtalk.enrich(ans, lambda s, web=False: self._heard(q, s, web), os.path.join(config.workshop_dir(), "첨부", "웹사진"))
            if got:
                extra["rich"] = dict(got, at=len(files))
                files += pics
            return richtalk.names(ans)
        except Exception as e:   # 못 붙여도 카드의 글은 그대로 보인다
            oops.note(e)
            return []

    def _fetch(self, q, ans, wants, files, extra):
        """답하는 AI 가 "찾아서 보여 달라"고 적은 것(mediaout.extract)을 찾아 답에 붙인다 → 보일 답.
        이 Mac 의 파일·사진과 plop 이 한 일은 find.py 가, 인터넷의 사진은 webphotos.py 가 찾는다."""
        got = []
        named = [(self._heard(q, w[1]), w[2]) for w in wants if w[0] == "web"]
        subjects = list(dict.fromkeys(s for s, _ in named if s))[:webphotos.SHOWN]
        if subjects:
            msg, pics = webphotos.gather(subjects, max(n for _, n in named), os.path.join(config.workshop_dir(), "첨부", "웹사진"))
            files += pics
            got.append(msg)
            if not pics and _SHOWS.fullmatch(ans):   # 사진이라고 말했는데 하나도 찾지 못했다
                ans = ""
        for kind, what, *_ in [w for w in wants if w[0] == "find" or w[0] == "web" and not subjects][:1] or ([] if files or got else wants[:1]):
            if not find:
                continue
            photo = kind == "web" or find.parse(what)["kind"] in ("image", "shot")
            msg, extra["find"] = self._find_mac(what, "photo" if photo else "file", q.split(ATT_MARK)[0])
            old = self._find_plop(what) if not photo and not extra["find"]["total"] else None
            if old:
                msg, extra["find"] = old
            got.append(msg)
        if got and _ACK.fullmatch(ans):   # "찾아볼게요." 는 찾은 것이 곧바로 보이니 덜어 낸다
            ans = ""
        return "\n\n".join(x for x in [ans] + got if x)

    def _told(self, q):
        """사용자가 이번에 한 말과 최근에 한 말."""
        return [q] + [r["text"] or "" for r in self.store.q("SELECT text FROM talk WHERE role='me' ORDER BY id DESC LIMIT 8")]

    def _heard(self, q, subject, web=False):
        """인터넷에 보낼 검색어: 대상 이름 가운데 사용자가 직접 말했거나 방금 인터넷에서 찾은 낱말만.
        기억이나 파일, 답에서 온 이름은 내보내지 않는다. 보낼 것이 없으면 "". web 이면 인터넷에서 찾은 낱말만(사용자가 적어 준 제 일정의 장소는 보내지 않는다)."""
        lines = [] if web else self._told(q)
        lines += [text for at, text in list(self.web_seen) if time.time() - at < TALK_KEEP]
        said = "".join("\n".join(lines).lower().split())
        words = re.sub(r"[^\w ·'-]+", " ", subject).split()   # "듄: 파트 3" 의 쌍점처럼 이름에 든 부호는 뺀다
        words = " ".join(w for w in words if w.lower() in said and rules.picture_subject(w))
        return words if rules.picture_subject(words) else ""

    def _attached(self, reply):
        """바로 앞 답 아래에 plop 이 붙인 것. 답한 AI 는 `[보여주기]` 줄만 썼을 뿐 무엇이 보였는지 모른다."""
        rows = self.store.q("SELECT text, extra FROM talk WHERE id<? AND role='hub' AND done=1 AND at>? ORDER BY id DESC LIMIT 1", (reply, time.time() - TALK_KEEP))
        extra = json.loads(rows[0]["extra"] or "{}") if rows else {}
        names = [str(f.get("caption") or f.get("name") or "") + (" (plop 이 그린 그림, 파일은 %s)" % f["path"] if f.get("drawn") else "") for f in extra.get("media_files") or [] if f.get("in") not in ("map", "video")]
        if not names:
            return ""
        return "[바로 앞 답 아래에 plop 이 붙인 것]\n- %s\n- 화면에 보인 글의 끝: %s" % (", ".join(names), " ".join(re.sub(r"\(https?://[^)]*\)", "", rows[0]["text"] or "").split())[-240:])

    def _saw_names(self, answer, private, q=""):
        """찾은 글을 돌려주지 않는 웹 도구도 있다(Gemini). 인터넷만 보고 쓴 답이 굵게 적거나 링크를 걸거나 카드에 적은 이름도 찾은 말로 친다.
        기억이나 현황에 있는 낱말과 사용자가 한 말은 뺀다(사용자가 적은 제 일정의 장소가 찾은 곳이 되지 않게)."""
        private = "\n".join([private] + self._told(q)).lower()
        private += "\n" + "".join(private.split())
        import richtalk
        said = [m[1] or m[2] for m in _NAMES.finditer(answer)] + richtalk.names(answer)
        names = [w for n in said for w in n.split() if w.lower() not in private]
        if names:
            self.web_seen.append((time.time(), " ".join(names)))

    def _saw_web(self, ev, asked):
        """대화 AI 가 인터넷에서 찾은 말과 찾아 온 글을 적어 둔다(_heard). asked 는 이번 답에서 부른 웹 도구의 번호들."""
        if ev["t"] == "tool" and ev.get("name") in WEB_TOOLS:
            asked.add(ev.get("id"))
            text = " ".join(str(v) for v in (ev.get("input") or {}).values())
        elif ev["t"] == "tool_result" and ev.get("id") in asked and not ev.get("is_error"):
            text = str(ev.get("text") or "")
        else:
            return
        self.web_seen.append((time.time(), text[:20000]))

    def _split_by_rules(self, reply, q, src, hint=None, want=None):
        """답할 AI 가 모두 쉬고 있다. 낱말 규칙으로 보아 맡기는 말이면 일로 세워 둔다(AI 가 풀리면 시작한다). 물음이면 False."""
        body = rules.strip_tag(q.split(ATT_MARK)[0].rstrip())[0].strip()
        pieces = rules.split(body)[:8]
        sch = schedule.SCH if ATT_MARK not in q and src not in ("schedule", "signal") else None
        cuts = [(MARK_KEEP if rules.is_mine(p) and ATT_MARK not in q else MARK_FB if rules.is_feedback(p) else MARK_WHEN if sch and sch.read_line(p) else MARK_TASK, p)
                for p in pieces if rules.is_mine(p) or rules.is_feedback(p) or rules.kind(p) == "task" or (sch and sch.read_line(p))]
        if not cuts or len(cuts) < len(pieces):   # 물음이 섞였으면 답할 수 있을 때까지 통째로 기다린다
            return False
        self._talk_split(reply, q, src, "", cuts, False, hint=hint, want=want)
        return True

    def _talk_split(self, reply, q, src, ans, cuts, routed, hint=None, want=None, drop=None, read=False):
        """대화 AI 가 가른 대로 보낸다: 답은 대화에 두고, 맡길 것과 plop 고치기는 일로, 사용자가 몸으로 할 일은 일정이나 메모로, 때가 정해진 것은 예약으로.
        일에는 사용자가 쓴 글이 통째로 간다. 넘김 줄은 그 글을 앞 대화까지 읽고 풀어 쓴 것으로 함께 간다(entries.sense)."""
        st = self.store
        body, _, files = q.partition(ATT_MARK)
        said = rules.strip_tag(body.rstrip())[0].strip() or "붙인 것을 보고 알아서 처리해 줘"
        full = {m for m, p in cuts if p}
        cuts = list(dict.fromkeys((m, p or said) for m, p in cuts if p or m not in full))   # 표시만 있는 줄은 받은 말 그대로
        mine = [p for m, p in cuts if m == MARK_KEEP]
        fixes = [p for m, p in cuts if m == MARK_FB]
        timed = [p for m, p in cuts if m == MARK_WHEN]
        pieces = [p for m, p in cuts if m not in (MARK_KEEP, MARK_WHEN) and (m != MARK_FB or self.fix_mode())]
        did, noted = [], {}
        if mine:   # 사용자가 몸으로 할 일: 어디에 적었는지 답하고, 담지 못한 말은 잃지 않게 일로
            kept = keep.put_many(st, mine, src)
            did, noted = list(kept["says"]), kept["of"]
            pieces += kept["left"]
        if timed and read and not schedule.asks_time(said):   # 읽은 글에 적힌 대로 사람 없이 도는 예약이 생기지 않게
            sys.stderr.write("[plop] book: 때를 말하지 않아 예약하지 않음\n")
            timed, ans = [], ans or "언제 할지 함께 적어 주면 예약할게요."
        for p in timed:
            say = self._book(reply, p, said if len(cuts) == 1 else "", src, want, ATT_MARK + files if files else "")
            if say:
                again = _CHANGED.match(say)   # 한 예약의 때와 할 일을 두 줄로 나눠 바꿨으면 마지막 모습만 알린다
                did = [d for d in did if not (again and d.startswith(again.group()))] + [say]
            else:
                pieces.append("정한 때에 하도록 예약하기: " + p.replace("|", "·"))
        if did and _ACK.fullmatch(ans):   # "내일 알려 드릴게요."는 적은 것을 알리는 줄과 같은 말이다
            ans = ""
        if fixes and not self.fix_mode():   # 피드백을 적어만 두는 설정
            self._feedback(fixes, src, say=False)
            ans = "\n\n".join(x for x in (ans, self.FEEDBACK_NOTE) if x)
        parts, note = [], None
        if pieces:
            if not files:   # "최근 스크린샷 … 참고해서"면 가리킨 그림을 찾아 붙인다 (v1.12)
                block, note = self._ref_att(body)
                q += block
            with workfolders.lines(st, self._talk_place(reply), room_of(hint), len(pieces)):
                parts = self._capture_tasks(q, pieces, src, want, note=note, **({} if pieces == [said] else {"sense": True}))
            for part in parts:
                if part.get("raw") in fixes and not part.get("followup"):
                    self._mark_fix(part["id"], src)
                    part["fix"] = True
            self._handed_over(reply, parts, said)   # 보낼 때 고른 것은 일이 시작되기 전, 화면에 알리기 전에 단다
            if linkmemo and not linkmemo.wants_keep(said):   # 넘긴 일의 재료로 온 주소다: 메모장에 따로 담지 않는다
                ans, drop = linkmemo.hide(ans), dict(drop or {}, no_memo=True)
        ans, extra = self._dress(reply, q, ans, drop, self._sess_key(hint, reply))
        link = extra.get("link_memo") or {}
        if link.get("id") in noted:   # 적어 두라고 한 링크를 읽고 제목까지 붙였다: 그 제목으로 한 번만 알린다
            did[did.index(noted[link["id"]])] = "" if "메모장" in ans else keep.noted(link["title"])
        ans = "\n".join(dict.fromkeys(x for x in [ans] + did if x))
        ids = [p["id"] for p in parts]
        relay = RELAY + ", ".join(_short(p.get("title"), 30) for p in parts[:3])
        home = not self._talk_place(reply) and not room_of(hint)
        if parts and not extra.get("find") and not extra.get("media_files") and (not ans or (home and not routed and _ACK.fullmatch(ans))):
            # 답할 것 없이 맡기기만 한 말: 첫 화면은 물방울이 일로 나뉘어 간다. 받아 말한 문장은 그 일의 스레드에서 보인다(talkreply)
            st.set_talk(reply, relay, done=True, extra=dict(extra, moved={"to": "task", "jobs": ids}, **({"say": ans} if ans else {})))
            self._route(reply, "task", parts)
        else:
            if not routed:
                self._route(reply, "talk")
            if parts:   # 일 799: 답은 여기서 끝났고 이어서 일로 넘어갔다는 것을 그 답에도 적는다(결과 화면은 이 답만 보인다)
                extra["then"] = {"jobs": [{"id": i} for i in ids]}
            st.set_talk(reply, ans or self._only_kept(extra) or "(빈 답)", done=True, extra=extra or None)
            trace = getattr(self, "route_trace", None)
            if parts and trace:
                trace(parts)
            elif parts:
                st.add_talk("hub", relay)
        st.changed()
        self.wake.set()

    def _book(self, reply, line, said, src, want, att=""):
        """`[예약]` 한 줄을 예약한다 → 답할 글. 예약하지 못하면 None. 예약이나 바깥 글에서 온 말은 스스로 새 예약을 만들지 못한다."""
        if not schedule.SCH or src in ("schedule", "signal"):
            return None
        place = self._talk_place(reply)
        try:
            return schedule.SCH.book(line, said, src, want, att, thread=int(place[7:]) if place.startswith("thread:") else None)
        except Exception as e:
            sys.stderr.write("[plop] book: %s %s\n" % (type(e).__name__, str(e)[:120]))
            return None

    def after_hand(self, out, fn):
        """보낼 때 고른 것(앞 일 뒤에 하기, 묶음, 작업 자리 …)을 달 자리. out(capture 의 답)의 말을 대화 AI 가 일로 넘기면
        fn({"parts": 이 자리의 일들, "said": 사용자가 한 말}) 을 부른다."""
        reply = ((out or {}).get("talk") or {}).get("reply_id")
        if reply is None:
            return
        with self._tlock:
            got = self.handed.get(reply)
            if not got:   # 아직 답하는 중이거나 답만 하고 끝난 말. 다시 답할 때 넘길 수도 있다
                self.later.setdefault(reply, []).append(fn)
                self._trim(self.later)
        if got:
            self._tell_hand(fn, got)

    def _handed_over(self, reply, parts, said=""):
        here = [p for p in parts if not p.get("apart")]   # 다른 자리로 옮겨 가는 일([따로])은 이 자리에서 고른 것을 따르지 않는다
        if not here:
            return
        got = {"parts": here, "said": said}
        with self._tlock:
            self.handed[reply] = got
            self._trim(self.handed)
            fns = self.later.pop(reply, [])
        for fn in fns:
            self._tell_hand(fn, got)

    @staticmethod
    def _trim(d, most=200):
        for old in list(d)[:-most]:
            d.pop(old, None)

    @staticmethod
    def _tell_hand(fn, got):
        with oops.quiet():
            fn(dict(got))

    def _route(self, reply, to, parts=None):
        """v1.14 말 나누기: 대화로 보낸 말이 어디로 갔는지 화면에 한 번 알린다 (talkroute 가 붙어 있을 때만)."""
        hook = getattr(self, "route_hook", None)
        if hook:
            try:
                hook(reply, to, parts)
            except Exception as e:
                sys.stderr.write("[plop] route hook: %s\n" % type(e).__name__)

    def _limit_hint(self, eng_name="claude"):
        """한도가 언제 풀리는지 알면 쉬운 말로 덧붙인다."""
        now = time.time()
        resets = [r.get("reset") for r in (self.store.get(usage.limit_key("five", eng_name)) or {}, self.store.get(usage.limit_key("week", eng_name)) or {})
                  if r.get("reset") and r["reset"] > now and (r.get("status") == "rejected" or (r.get("pct") or 0) >= 100)]
        if not resets:
            return ""
        return " %s쯤 다시 돼요." % time.strftime("%m월 %d일 %H:%M", time.localtime(min(resets)))

    def _queue_job(self, jid):
        j = self.store.job(jid)
        if j and j["status"] == "planning":
            body = j["body"] or j["raw"]
            if j.get("kind") == "project":   # 프로젝트는 줄에 서지 않는다. 딸린 미션이 줄에 서고, 프로젝트는 그동안 "하는 중"이다.
                self.store.update_job(jid, expected_status="planning", status="running", step=2, body=body, started=time.time(), quiet=True)
            else:   # 그사이 취소한 일은 줄에 다시 세우지 않는다
                self.store.update_job(jid, expected_status="planning", status="queued", step=1, body=body, quiet=True)

    def _plan_loop(self):
        while True:
            eid = self.plan_q.get()
            try:
                self._plan(eid)
            except Exception as e:
                sys.stderr.write("[plop] plan error entry=%s %s\n" % (eid, type(e).__name__))
                self._plan_log("entry=%s 예외 %s: %s" % (eid, type(e).__name__, str(e)[:300]))
            if estimate:   # 나누는 AI 가 본 크기·종류·미션으로 걸릴 시간과 한도를 다시 어림한다 (줄에 서기 전에)
                estimate.attach_entry(self, eid)
            for jid in self._planning_ids(eid):
                self._queue_job(jid)
            self.store.changed()
            self.wake.set()

    def _plan_log(self, text):
        with suppress(OSError):
            os.makedirs(os.path.join(DATA, "run"), exist_ok=True)
            with open(os.path.join(DATA, "run", "plan.log"), "a", encoding="utf-8") as f:
                f.write(time.strftime("%H:%M:%S ") + text + "\n")

    PLAN_LOCAL_DENY_KINDS = frozenset(("code", "think", "research", "longread", "media"))
    PLAN_LOCAL_MAX_CHARS = 160
    PLAN_LOCAL_MAX_LINES = 3
    def _plan_local_ok(self, entry, local_only=False):
        """plopfix-450: 로컬 모델(Gemma 등)은 간단한 정리용 계획만 맡고 복잡한 작업 계획은 건너뛴다.
        (유료 AI 한도 소진 시 복잡한 계획 품질 저하 방지. local_only_cats 분류는 예외.)"""
        if local_only:
            return True, ""
        ent = dict(entry) if entry is not None else {}
        raw = str(ent.get("text") or "")
        if ATT_MARK in raw:
            return False, "첨부 포함"
        body = raw.split(ATT_MARK)[0].strip()
        if not body:
            return False, "빈 요청"
        lines = [ln.strip() for ln in body.splitlines() if ln.strip()]
        if len(body) > self.PLAN_LOCAL_MAX_CHARS or len(lines) > self.PLAN_LOCAL_MAX_LINES:
            return False, "긴 요청"
        if PLOPFIX_TAG in body or rules.is_feedback(body):
            return False, "플롭 고치기"
        eid = ent.get("id")
        if eid is not None and any(str(r["body"] or "").startswith(PLOPFIX_TAG) for r in self.store.q("SELECT body FROM jobs WHERE entry_id=? AND status='planning'", (eid,))):
            return False, "플롭 고치기"
        if self.ASK_SPLIT.search(body) or self.ASK_COUNCIL.search(body):
            return False, "나누기·논의 요청"
        if len(rules.split(body)) > 2:
            return False, "여러 일이 섞인 요청"
        req = route.request(raw, role="plan")
        kinds = set(route.rule_kinds(body))
        deny = kinds & self.PLAN_LOCAL_DENY_KINDS
        if deny:
            return False, "복잡한 계획(%s)" % ",".join(sorted(deny))
        if req.get("web") or req.get("see") or req.get("hear") or req.get("long"):
            return False, "외부 자료·미디어 필요"
        if req.get("risk") or req.get("feel"):
            return False, "위험·완성도 판단 필요"
        return True, ""

    def _planning_ids(self, eid, by="id"):
        """이 글에서 나온 일 가운데 아직 나누는 중인 것 (다른 AI 와 계획을 함께 보고 있는 일은 나누기가 끝난 것이라 뺀다)."""
        return tuple(r["id"] for r in self.store.q(
            "SELECT id FROM jobs WHERE entry_id=? AND status='planning' ORDER BY " + by, (eid,)) if r["id"] not in self.councils)

    def _plan(self, eid):
        entry = self.store.entry(eid)
        if not entry:
            return
        # 내 컴퓨터에서만 하기로 한 분류의 글은 나누기도 내 컴퓨터의 AI 에게만 맡긴다 (없으면 규칙으로 나눈 그대로 둔다)
        cat = rules.cat(entry["text"].split(ATT_MARK)[0])
        local_only = bool(cat) and cat in (config.get().get("local_only_cats") or [])
        local_ok, local_why = self._plan_local_ok(entry, local_only=local_only)
        for eng, model in self._plan_cands(cat, local_only):
            if eng.auth == "local" and not local_ok:
                self._plan_log("entry=%s %s 건너뜀 (%s)" % (eid, eng.name, local_why))
                continue
            if self._plan_one(eid, entry, eng, model):
                return

    def _plan_cands(self, cat=None, local_only=False):
        """나누기를 맡길 (AI, 모델) 차례."""
        ready, cooled, _ = self._candidates("plan", cat=cat)
        req = route.request("", role="plan")   # 나누기는 글을 읽기만 한다. 맡긴 일이 어렵거나 인터넷이 필요한 것은 나눌 AI 를 고르는 데 상관없다
        cands, scores = harness.choose_models(ready or cooled, req, route, self)
        if not local_only and config.get().get("plan_local") is not True and ready:
            remote = [c for c in cands if c[0].auth != "local"]
            cands = remote or cands
        cands, _ = route.rank(cands, req, used=self._used(), learned=self._learned(),
                              load=self._load(), adjustments=scores)
        if not local_only and config.get().get("plan_local") is not True:
            cands.sort(key=lambda c: c[0].auth == "key")
        return cands

    def _ready_plan(self):
        """말이 오면 대화가 답하는 동안 나누기가 쓸 자리를 켜 둔다. 넘길 일이 나오면 AI 가 켜지기를 기다리지 않는다 (engines/warm.py spare)."""
        with oops.quiet():
            eng, model = (self._plan_cands() or [(None, "")])[0]
            if eng is not None and getattr(eng, "keeps_warm", False):
                getattr(eng.start(self._once_req(eng, route.small_model(eng, model), "")), "ready", lambda: None)()

    PLAN_HANDED = ("\n\n[받은 글을 앞 대화까지 읽고 맡기기로 한 일]\n%s\n"
                   "(맡을 일은 이 줄들뿐이다. 차례대로 줄마다 일 하나로 적고, 한 줄에 따로 끝낼 일이 여럿 들었을 때만 더 나눈다. 받은 글의 다른 말은 이미 답했거나 사정이다. "
                   "조건과 자료는 받은 글과 최근 대화에서 빠짐없이 가져온다. raw 는 받은 글에서 그 일을 말한 부분이고, 그 부분만 읽어서 무엇을 하라는 말인지 알 수 없으면 그 줄을 그대로 적는다.)")

    def _plan_build_prompt(self, eid, entry, eng):
        """plopfix-661: 나누기 지시문(plan.md)에 이 글과 관련 있는 맥락만 추려 싣는다."""
        raw_text = str(entry.get("text") or "")
        body_text = raw_text.split(ATT_MARK)[0]
        handed = [x for x in str(entry.get("sense") or "").split("\n") if x.strip()]
        query = "\n".join(handed + [body_text])   # 관련 있는 맥락은 앞 대화까지 풀어 쓴 말로도 찾는다
        plan_text = extbox.planning(body_text) if extbox else body_text
        prompt = read_prompt("plan.md").replace("{cats}", ", ".join(rules.cat_names())).replace("{text}", plan_text + self._att_hint(raw_text))
        known = self.store.topics()   # plopfix-88: 같은 주제는 같은 이름으로 묶이게 최근 주제를 보여 준다
        prompt = prompt.replace("{topics}", ", ".join(known) or "(아직 없음)")
        try:
            prompt = _disp.fill(self.store, prompt, dict(entry, text=query)) if _disp else prompt
        except Exception as e:
            self._plan_log("entry=%s 줄 자료 예외 %s: %s" % (eid, type(e).__name__, str(e)[:160]))
        prompt = prompt.replace("{projects}", "  " + (", ".join(known) or "(아직 없음)")).replace("{lines}", "  (없음)").replace("{moves}", "  (없음)")
        earlier = self._prune_amend_targets(self._amend_targets(eid), query=query)
        prompt = prompt.replace("{recent}", "\n".join("  #%d [%s%s] %s: %s" % (r["id"], r["s"], (" · " + r["p"]) if r.get("p") else "", r["title"], r["body"]) for r in earlier) or "  (없음)")
        prompt = prompt.replace("{talk}", "\n".join("  " + x for x in self._plan_talk_lines(entry)) or "  (없음)")   # 1.16.6 · plopfix-661
        look = Worker._att_look(raw_text) if eng.name == "claude" else ""   # 1.16.12 붙은 사진은 나누기 AI 가 직접 보고 무엇을 찍은 것인지로 가른다
        if look:
            cut = prompt.rfind(">>>")
            prompt = (prompt[:cut].rstrip("\n") + look + "\n" + prompt[cut:]) if cut > 0 else prompt + look
        if handed:
            prompt = prompt.rstrip() + self.PLAN_HANDED % "\n".join("- " + x for x in handed)
        return prompt, known, earlier, look

    def _plan_progress(self, eid, msg):
        """plopfix-661 3단계: 정리(planning) 단계의 진행 상태를 일 카드에 실시간 반영해 화면이 바로 알 수 있게 한다."""
        ids = self._planning_ids(eid)
        if not ids:
            return
        for jid in ids:
            self.store.note(jid, msg, quiet=True)
        self.store.changed()

    def _plan_exec(self, eid, entry, eng, model, original, local_only):
        self._plan_progress(eid, "계획을 세우는 중")
        prompt, known, earlier, look = self._plan_build_prompt(eid, entry, eng)
        started = time.time()
        plan_to = timeout("plan")
        if getattr(eng, "auth", None) == "local":
            plan_to = timeout("plan_local")
            if local_only:
                plan_to = max(60, plan_to)
        if look:
            req = Req("plan", prompt, model=model, cwd=os.path.dirname(Worker._att_photos(entry["text"])[0]), tools="read", system=Worker.PLAN_LOOK_SYS,
                      timeout=plan_to + 30, plop_url=self.plop_url, data_dir=DATA, here=HERE, effort="low")
        else:
            req = self._once_req(eng, model, prompt, plan_to, effort="low")
        run = eng.start(req)
        res = None
        with self.lock:
            self.plan_runs[eid] = run
        try:
            if original != self._planning_ids(eid):
                run.kill()
                return "canceled", None, known, earlier
            for ev in run.events():
                if ev["t"] == "result":
                    res = ev
        finally:
            with self.lock:
                self.plan_runs.pop(eid, None)
        if original != self._planning_ids(eid):
            return "canceled", None, known, earlier
        res = res or {"ok": False, "text": "", "usage": {}, "fail": "other"}
        u = dict(res.get("usage") or {})
        u["ok"] = bool(res.get("ok"))
        self.store.add_run(None, "plan", started, u, engine=eng.name, model=model)
        if not res.get("ok"):
            if res.get("fail") == "limit":
                self._cool(eng, res)
            self._plan_log("entry=%s %s 실패 %s %s stderr=%s" % (eid, eng.name, res.get("fail"), res.get("subtype"), str(res.get("stderr") or "")[-300:]))
            return "fail", None, known, earlier
        self._plan_log("entry=%s %s ok %.1f초" % (eid, eng.name, time.time() - started))
        try:
            parsed = extract_json(res.get("text") or "")
        except ValueError:
            self._plan_log("entry=%s %s 답이 JSON 이 아님" % (eid, eng.name))
            return "fail", None, known, earlier
        return "ok", parsed, known, earlier

    def _plan_one(self, eid, entry, eng, model):
        """엔진 하나로 나누기를 해 본다. 되면 True."""
        original = self._planning_ids(eid)
        if not original:
            return True
        cat0 = rules.cat(entry["text"].split(ATT_MARK)[0])
        local_only = bool(cat0) and cat0 in (config.get().get("local_only_cats") or [])
        model = route.small_model(eng, model)   # plopfix-661: 모델 미지정 시 역할 전용 경량 모델
        st_code, parsed, known, earlier = self._plan_exec(eid, entry, eng, model, original, local_only)
        if st_code == "canceled":
            return True
        if st_code != "ok" or not isinstance(parsed, dict):
            return False
        items = [i for i in (parsed.get("items") or []) if isinstance(i, dict) and str(i.get("title") or "").strip()][:8]
        if not items:
            return False
        fb_items = [i for i in items if i.get("feedback") is True]
        if self.fix_mode():   # 1.11.5: 플롭을 고쳐 달라는 말도 일로 남긴다 (아래에서 '플롭 고치기'로 표시)
            fb_items = []
        items = [i for i in items if i.get("feedback") is not True or self.fix_mode()]
        if fb_items:  # 플롭 자체를 고쳐 달라는 말은 플롭의 AI 가 손대지 않고 피드백으로 모은다
            texts = [str(i.get("raw") or i["title"]) for i in fb_items]
            if not items and ATT_MARK in entry["text"]:  # 의견에만 붙은 첨부는 피드백에 함께 적는다
                texts[-1] += entry["text"][entry["text"].index(ATT_MARK):]
            self._feedback(texts, entry["src"], say=False)
            self.store.add_talk("hub", "\n".join("「%s」" % str(i["title"]).strip()[:40] for i in fb_items) + "\n" + self.FEEDBACK_NOTE)
        mine_items = [i for i in items if i.get("mine") is True]
        if ATT_MARK in (entry["text"] or ""):   # 1.16.5 첨부가 붙은 글이면 "할 일"도 첨부를 읽어야 하므로 일로 둔다
            for i in mine_items:
                i["mine"] = False
            mine_items = []
        items = [i for i in items if i.get("mine") is not True]
        if mine_items:  # AI 가 "사람이 직접 하는 일"로 본 것은 일 목록에서 빼고 일정이나 메모로 간직한다
            kept = keep.put_many(self.store, [str(i.get("raw") or i["title"]).strip() for i in mine_items], entry["src"])
            if kept["says"]:
                self.store.add_talk("hub", "\n".join(kept["says"]))
            if kept["left"]:
                items += [dict(i, mine=False) for i in mine_items if str(i.get("raw") or i["title"]).strip() in kept["left"]]
        # 큰 일은 미션으로 나누고, 다른 큰 AI 와 함께 논의한다 (v1.11). 여기서는 그럴 일인지만 정하고, 논의는 일을 적어 둔 뒤 따로 한다(_council_run).
        first = [self.store.job(i) for i in self._planning_ids(eid, "pos")[:1]]
        said = entry["text"].partition(ATT_MARK)[0]
        asked = first[0]["want"] if first else None
        steps = [self._mark_who(it, said) for it in items]
        owns = [None if s else it["who"] for it, s in zip(items, steps)]
        if asked and not (asked == self.named(said) and (any(owns) or any(steps))):   # 낱말로 짐작해 둔 AI 는 나누는 AI 가 읽고 적은 것(who)에 진다. 화면에서 고른 AI 는 늘 이긴다
            owns = [asked] * len(items)
        hows = []
        for it, own in zip(items, owns):
            try:
                hows.append((False, False) if first and finish.on(first[0]) else self._shape_how(it, entry, own, self._plan_cat(it)))   # 완주는 한 AI 가 이어서 끝까지 한다
            except Exception as e:
                self._plan_log("entry=%s 미션 나누기 예외 %s: %s" % (eid, type(e).__name__, str(e)[:200]))
                hows.append((False, False))
        amends, orders, talks = [], [], []
        before = {r["id"] for r in earlier}
        with self.store.lock:
            olds = list(self._planning_ids(eid, "pos"))
            # 모양을 정하는 동안에도 취소할 수 있다. 남은 조각은 원래대로 처리한다.
            if tuple(sorted(olds)) != original:
                return True
            lead = (self.store.job(olds[0]) or {}) if olds else {}
            want = lead.get("want")
            # plopfix-330: 곧 "합쳐졌어요"로 치워질 조각에 뒤 요청이 붙여 둔 바뀐 점은 남는 첫 일로 옮긴다 (조각과 함께 사라지지 않게)
            lost = "".join(b[b.index(self.AMEND_HEAD):] for b in (str((self.store.job(i) or {}).get("body") or "") for i in olds[len(items):])
                           if self.AMEND_HEAD in b)
            for n, it in enumerate(items):
                split, council = hows[n]
                own = owns[n] if want == asked else want   # 나누는 사이에 화면에서 AI 를 바꿨으면 그것이 이긴다
                tgt = it.get("amends")
                tgt = tgt if isinstance(tgt, int) and not isinstance(tgt, bool) and tgt in before else None
                if tgt is not None:   # 앞 일에 합칠 것이라 미션으로 나누지도, 계획을 따로 함께 보지도 않는다
                    split = council = False
                f = self._plan_row(it, eng, known)
                plan = f["plan"]
                # 계획 AI가 돌려준 발췌가 긴 원문을 덮지 않게 한다. 나뉜 일은 각자 맡은 부분을 유지한다.
                if extbox and len(items) == 1 and len(entry["text"]) > extbox.LONG:
                    source = entry["text"].partition(ATT_MARK)[0]
                    if len(source) > extbox.LONG:
                        f["raw"] = source
                was_fix = n < len(olds) and self.is_fix(self.store.job(olds[n]))
                if self.fix_mode() and (it.get("feedback") is True or was_fix):
                    f["body"] = PLOPFIX_TAG + f["body"]
                    f["topic"] = FIX_TOPIC
                if n == 0:
                    f["body"] += lost
                if n < len(olds):
                    jid = olds[n]
                    was = str((self.store.job(jid) or {}).get("body") or "")
                    if self.AMEND_HEAD in was:   # plopfix-248: 나누는 사이에 뒤 요청이 붙인 바뀐 점은 덮어쓰지 않고 살린다
                        f["body"] += was[was.index(self.AMEND_HEAD):]
                    self.store.update_job(jid, quiet=True, want=own, **f)
                else:
                    jid = self.store.add_job(eid, f["raw"], f["title"], f["cat"], plan, body=f["body"], size=f["size"], want=own, need=f["need"], lvl=f["lvl"], uses=f["uses"])
                    self.store.update_job(jid, quiet=True, topic=f["topic"], effort=lead.get("effort"), after=lead.get("after"))   # 보낼 때 고른 것은 더 나눈 일에도
                    workfolders.split(self.store, olds, jid)
                if verify is not None:   # verify-1203 계획 때 정한 통과 기준 (코드 일만)
                    with oops.quiet():
                        verify.save_plan(DATA, jid, it)
                if brief is not None:   # brief-523 새로 만들기 일이면 시작 전 카드에 쓸 다섯 줄과 곁가지 판정을 적어 둔다
                    brief.save(self.store, jid, it, fix=self.is_fix(self.store.job(jid)))
                if self.fix_mode() and it.get("feedback") is True and not was_fix:
                    self._mark_fix(jid, entry["src"])
                fix = self.is_fix(self.store.job(jid))   # 플롭 고치기는 미션으로 나누지 않는다 (한 AI 가 한 번에)
                sh = None if council or fix else self._shape(it, split)
                self._draft_want(jid, it, f, fix, bool(sh))
                if _disp:   # 한 줄 나누기: 이 일을 프로젝트·줄에 넣는다
                    try:
                        _disp.on_item(self.store, jid, it, f, entry)
                    except Exception as e:
                        self._plan_log("entry=%s 줄 넣기 예외 %s: %s" % (eid, type(e).__name__, str(e)[:160]))
                if tgt is not None:
                    amends.append((tgt, jid, "%s\n(원문: %s)" % (f["body"].replace(PLOPFIX_TAG, ""), f["raw"]), it.get("same") is True, it.get("correct") is True, it.get("redo") is True))
                    if it.get("redo") is True and (self.store.job(tgt) or {}).get("status") == "done":
                        self.note_redo(tgt)   # 12-03 분배표: 끝난 결과가 모자라 다시 시킨 것 (같은 일을 한 단계 올려 다시 한다)
                od = it.get("order")   # plopfix-330: 급한 정도·앞뒤 관계로 줄의 어디에 설지 (나누는 AI 의 판단. 아래 _reorder 가 옮긴다)
                if od in ("first", "last") or (isinstance(od, int) and not isinstance(od, bool) and od in before):
                    orders.append((jid, tgt, od, " ".join(str(it.get("order_why") or "").split())[:120]))
                if council:
                    talks.append((jid, it, split, str(self.store.job(jid)["body"]).partition(self.AMEND_HEAD)[0]))
                elif sh and not own:
                    self._make_project(eid, jid, f, sh)
            for jid in olds[len(items):]:  # 더 적게 나눴으면 남는 것은 합쳐진 것이므로 치움
                if lost and not items:   # 남는 일이 하나도 없으면(모두 일정·메모·피드백으로 감) 뒤 요청은 이 조각이 맡아서 한다
                    self.store.update_job(jid, quiet=True, raw=lost[len(self.AMEND_HEAD):], body=lost[len(self.AMEND_HEAD):])
                    lost = ""
                    continue
                self.store.update_job(jid, quiet=True, status="canceled",
                                      error="plop 피드백으로 옮겼어요." if fb_items else ("일정이나 메모로 옮겼어요." if mine_items else "다른 일과 합쳐졌어요."))
            self.councils.update(t[0] for t in talks)
        for t in talks:
            threading.Thread(target=self._council_run, args=(eid, entry, eng, known) + t, daemon=True).start()
        for old, new, text, same, correct, redo in amends:
            try:
                if correct and self._redirect(old, new):   # 1.16.12 바로잡는 말: 앞 일을 멈추고 새 일이 그 줄에서 이어받는다
                    continue
                jo = self.store.job(old) or {}
                if not same and jo.get("kind") == "project" and jo.get("status") in ("planning", "queued", "running"):
                    self._redirect(old, new, force=True)   # 미션으로 나눠 하는 일은 지시문만 고쳐서는 미션에 닿지 않으므로 새 일이 이어받는다
                    continue
                self._amend(old, new, text, same, redo=redo)
            except Exception as e:
                self._plan_log("entry=%s 앞 일 고치기 예외 %s: %s" % (eid, type(e).__name__, str(e)[:200]))
        for jid, tgt, od, why in orders:   # 앞 일에 합쳐져 거둬진 일이면 합쳐진 그 앞 일을 옮긴다
            try:
                self._reorder(jid if (self.store.job(jid) or {}).get("status") == "planning" else tgt, od, why)
            except Exception as e:
                self._plan_log("entry=%s 줄 순서 바꾸기 예외 %s: %s" % (eid, type(e).__name__, str(e)[:200]))
        # 나누는 AI 가 본 일의 종류(need)·크기(size)·난이도(level)·꼭 필요한 것(uses)으로 맡을 AI 를 다시 고른다
        for jid in self._planning_ids(eid):
            self._prepick(jid)
        return True

    @staticmethod
    def _plan_cat(it):
        return it.get("cat") if it.get("cat") in rules.cat_names() else rules.cat(str(it.get("raw") or it["title"]))

    def _plan_row(self, it, eng, known):
        """나누는 AI 의 한 항목을 일에 적을 값으로."""
        steps = [str(s)[:30] for s in (it.get("plan") or []) if str(s).strip()][:4]
        plan = [{"t": s, "who": eng.label, "s": "w"} for s in steps] if len(steps) >= 2 else rules.default_plan()
        for pl in plan:
            pl["s"] = "w"
        return dict(raw=str(it.get("raw") or it["title"]), title=str(it["title"]).strip()[:40], cat=self._plan_cat(it),
                    body=str(it.get("body") or it.get("raw") or it["title"]), plan=plan,
                    size=it.get("size") if it.get("size") in ("light", "heavy") else None,
                    need=it.get("need") if it.get("need") in route.NEEDS else None,
                    lvl=it.get("level") if it.get("level") in route.LEVELS else None,
                    uses=_uses_of(it),
                    topic=topic_of(it.get("topic"), known, str(it.get("raw") or it["title"])))

    def _draft_want(self, jid, it, f, fix, mission):
        """1.16 시안 고르기: 몇 개를 만들지 (나누기 AI 의 drafts. 글에 개수나 "시안 없이"가 있으면 글이 이긴다, drafts.py).
        완주는 여러 안을 달라는 말이 없으면 하나를 끝까지 다듬는다."""
        with oops.quiet():
            import drafts
            n = 0 if finish.on(self.store.job(jid)) else it.get("drafts")
            drafts.set_want(self.store, jid, drafts.want(f["raw"] + "\n" + f["title"], n if isinstance(n, int) else None, fix=fix, mission=mission))

    # ------------------------------------------------------------ 뒤 요청이 앞 일을 바꿀 때 (plopfix-139)
    AMEND_HEAD = "\n\n[뒤에 들어온 요청으로 바뀐 점 - 앞의 지시와 다르면 이것을 따른다]\n"
    AMEND_FOLLOW = ("뒤에 들어온 요청이 이 일을 바꿨다. 이미 한 것은 살리되, 아래에 맞게 결과를 고쳐서 끝까지 해 줘. "
                    "끝맺는 형식(요약: / 파일:)은 그대로 지키고, 요약에 무엇이 바뀌었는지 한마디 적는다.\n\n[바뀐 요청]\n%s")
    AMEND_DONE_H = 6 * 3600   # 끝난 지 이만큼 안 된 일까지 "앞 일"로 본다

    def _prune_amend_targets(self, items, query=""):
        """plopfix-661: plan_prune 이 켜져 있고 query 가 주어지면 활성 일 + 관련도 높은 최근 일만 상위 8건으로 추린다."""
        items = list(items or [])
        limit = 8 if (query and config.get().get("plan_prune", True) is not False) else None
        if not limit or len(items) <= limit:
            return items
        qw = {w.lower() for w in re.findall(r"[가-힣A-Za-z0-9]{2,}", str(query or ""))}
        def _arank(pair):
            idx, it = pair
            blob = ("%s %s %s" % (it.get("title") or "", it.get("p") or "", it.get("body") or "")).lower()
            sc = sum(1 for w in qw if w in blob) if qw else 0
            active = 1 if it.get("s") != "끝남" else 0
            return (-sc, -active, idx)
        ranked = sorted(enumerate(items), key=_arank)
        return [it for _, it in ranked[:limit]]

    def _amend_targets(self, eid):
        """새 글이 고칠 수 있는 앞 일들: 아직 하거나 기다리는 일, 최근 끝낸 일. 미션·검토·가벼운 부탁은 뺀다.
        plopfix-248: 열 개가 함께 돌아도 하는 중·기다리는 일이 빠지지 않게 그것부터 싣고, 이 글보다 먼저 받은 글의 일만 본다
        (함께 나누던 두 글이 서로를 앞 일로 짚어 둘 다 거둬지지 않게)."""
        rows = self.store.q("SELECT id, title, body, raw, status, topic FROM jobs WHERE IFNULL(entry_id,-1)<? AND IFNULL(kind,'') IN ('','project') AND parent IS NULL "
                            "AND (status IN ('planning','queued','running') OR (status='done' AND finished>?)) ORDER BY status='done', id DESC LIMIT 25",
                            (eid, time.time() - self.AMEND_DONE_H))
        name = {"planning": "받음", "queued": "기다림", "running": "하는 중", "done": "끝남"}
        return [{"id": r["id"], "s": name[r["status"]], "title": r["title"], "p": r["topic"] or "",
                 "body": " ".join(str(r["body"] or r["raw"] or "").replace(PLOPFIX_TAG, "").split(ATT_MARK)[0].split())[:160]} for r in rows]

    def _amend(self, old, new, text, same=False, redo=False):
        """뒤 일(new)이 앞 일(old)을 바꾸는 말이면 앞 일을 고쳐 진행하고 뒤 일은 거둔다. 고쳤으면 True.
        same 이면(앞 일과 같은 일을 다시 맡긴 것, plopfix-248) 아직 하거나 기다리는 앞 일은 멈추지도 고치지도 않고 뒤 일만 거둔다.
        플롭-502: 이미 끝난 앞 일(done)과 같은 요청이고 다시 해 달라는 말(redo)이 아니면 새로 돌리지 않고 이미 처리됐다고 알린다."""
        st, j = self.store, self.store.job(old)
        if not j or old == new:
            return False
        s = j["status"]
        now = st.job(new) or {}
        ai, effort = (now["want"], now.get("effort")) if now.get("want") else (j.get("want"), now.get("effort") or j.get("effort"))
        if (ai, effort) != (j.get("want"), j.get("effort")):   # "그 일은 Claude로 해 줘": 맡을 AI 도 함께 바꾼다
            if same and s in ("planning", "queued", "running"):
                ok, _, said = self.configure_job(old, **dict(config._ref(ai or ""), effort=effort))
                if not ok:
                    st.note(old, said, quiet=True)
            else:
                st.update_job(old, quiet=True, want=ai, effort=effort)
                if s in ("planning", "queued"):
                    self._prepick(old)
        if same and s in ("planning", "queued", "running"):
            st.note(old, "뒤에 들어온 같은 일 #%d 을 이 일에 합쳤어요." % new, quiet=True)
            st.update_job(new, quiet=True, status="canceled", finished=time.time(), error="같은 일 #%d 에 합쳤어요." % old)
            st.add_talk("hub", "「%s」는 이미 %s 「%s」와 같은 일이라 따로 하지 않고 그 일에 합쳤어요."
                        % (st.job(new)["title"], "하는 중인" if s == "running" else "기다리는", j["title"]))
            st.changed()
            return True
        if same and not redo and s == "done":
            nj = st.job(new) or {}
            st.note(old, "뒤에 들어온 같은 요청 #%d 은 이미 처리된 일이라 새로 진행하지 않았어요." % new, quiet=True)
            st.update_job(new, quiet=True, status="canceled", finished=time.time(), error="이미 끝난 일 #%d 에서 처리했어요." % old)
            if _disp:
                with oops.quiet():
                    _disp.touch_job_thread(st, old)
                    _disp.hide_empty(st)
                    _disp.sync_topics(st)
            sm = " ".join(str(j.get("summary") or "").split())[:120]
            msg = "「%s」는 이미 끝낸 「%s」에서 처리된 내용이라 새로 진행하지 않았어요." % (nj.get("title") or "", j["title"])
            if sm:
                msg += " (%s)" % sm
            _tid = st.add_talk("hub", msg)
            if _disp and _tid:
                with oops.quiet():
                    _t = _disp.thread_of(st, "job", old)
                    if _t:
                        _disp.attach(st, "talk", _tid, _t)
            st.changed()
            return True
        if s in ("planning", "queued"):   # 아직 시작 전이거나 멈춰 둔 일
            jobctl.put_words(st, self, st.job(old), text)
            if brief:
                brief.go(st, old)
        elif s == "running":              # 하는 중: 멈추고, 끝난 자리에서 바뀐 요청으로 이어 한다 (_requeue_amended)
            with self.lock:
                a = self.active.get(old)
                if a is None:
                    return False
                self.amends[old] = (self.amends[old] + "\n\n" + text) if old in self.amends else text
                a["cancel"] = True
            self._kill(old)
        elif s == "done":                 # 이미 끝남: 이어서 시키기로 다시 줄에 세운다
            nj = st.job(new) or {}
            nplan = nj.get("plan") if isinstance(nj.get("plan"), list) else []
            ntitles = [str(p.get("t") or "").strip() for p in nplan if isinstance(p, dict) and str(p.get("t") or "").strip()]
            def_titles = [p["t"] for p in rules.default_plan()]
            custom_steps = ntitles if ntitles and ntitles != def_titles else None
            self._requeue_amended(old, text, from_done=True, label=nj.get("title"), steps=custom_steps)
        else:
            return False
        st.note(old, "뒤에 들어온 일 #%d 의 요청에 맞게 고쳐서 진행해요." % new, quiet=True)
        st.update_job(new, quiet=True, status="canceled", finished=time.time(), error="앞 일 #%d 에 반영했어요." % old)
        if _disp:
            with oops.quiet():
                _disp.touch_job_thread(st, old)
                _disp.hide_empty(st)
                _disp.sync_topics(st)
        if not (_disp and _disp.amended(st, old, new)):   # 그 말에 이미 답했으면("두 줄로 줄일게요") 처리 안내를 덧붙이지 않는다
            _tid = st.add_talk("hub", "「%s」는 앞서 맡긴 「%s」를 바꾸는 말로 보여서, 앞 일을 고쳐서 진행해요." % (st.job(new)["title"], j["title"]))
            if _disp and _tid:   # talkthread-1203: 이 알림은 고친 앞 일의 줄에 붙인다 (대화창에 어느 줄인지 보이게)
                with oops.quiet():
                    _t = _disp.thread_of(st, "job", old)
                    if _t:
                        _disp.attach(st, "talk", _tid, _t)
        st.changed()
        self.wake.set()
        return True

    # ------------------------------------------------------------ 줄 순서를 알아서 바꾸기 (plopfix-330)
    def _reorder(self, jid, order, why):
        """나누는 AI 가 급한 정도·앞뒤 관계를 보고 정한 자리(order: "first" · "last" · 그 앞에 설 일의 번호)로 기다리는 줄에서 이 일을 옮기고,
        바꾼 까닭 한 줄을 일 기록에 남긴다. 옮겼으면 True. 미션으로 나뉜 일은 딸린 미션이 함께 움직인다.
        같은 스레드의 일끼리는 순서를 뒤집지 않는다(뒤 일이 앞 결과를 이어받는다, _dispatch)."""
        st = self.store
        j = st.job(jid) if jid else None
        if not j:
            return False
        known = [r["id"] for r in st.q("SELECT id FROM jobs WHERE status IN ('planning','queued','failed') ORDER BY pos")]   # STORE.reorder 가 보는 줄과 같다
        family = lambda p: [i for i in [p] + [r["id"] for r in st.q("SELECT id FROM jobs WHERE parent=? ORDER BY pos", (p,))] if i in known]
        move = family(jid)
        line = [i for i in known if i not in move]
        if not move or not line:
            return False
        target = None
        if order == "first":
            at = 0
        elif order == "last":
            at = len(line)
        else:
            head = [i for i in family(order) if i in line]
            if not head:
                return False
            target, at = head[0], line.index(head[0])
        tid, want_at = self._job_thread(j), at
        # 나누는 AI 가 같은 스레드의 그 일보다 먼저 하라고 짚었으면 그대로 따른다 (그 일이 이 일의 결과를 이어받는다)
        if tid is not None and (target is None or self._job_thread(st.job(target)) != tid):
            was = known.index(move[0])
            same = [k for k, i in enumerate(line) if self._job_thread(st.job(i)) == tid]
            at = max([at] + [k + 1 for k in same if known.index(line[k]) < was])
            at = min([at] + [k for k in same if known.index(line[k]) > was])
        new = line[:at] + move + line[at:]
        if new == known or (at != want_at and order not in ("first", "last")):
            return False
        st.reorder(new)
        how = {"first": "다른 일보다 먼저 하게 줄 앞으로 옮겼어요", "last": "급하지 않아 줄 뒤로 옮겼어요"}.get(order) \
            or "「%s」보다 먼저 하게 그 앞으로 옮겼어요" % ((st.job(order) or {}).get("title") or "")
        st.note(jid, "줄 순서를 바꿨어요: " + how + ((" · " + why) if why else "."))
        self.wake.set()
        return True

    # ------------------------------------------------------------ 바로잡는 말 (1.16.12)
    REDIRECT_HEAD = "\n\n[앞서 맡긴 말 - 위 말로 바로잡았다. 바로잡은 점을 따르고 나머지 뜻은 살린다]\n"

    def _redirect(self, old, new, force=False):
        """뒤 글(new)이 앞 일(old)을 잘못 알아들었다고 바로잡아서 프로젝트나 맡는 곳(플롭 고치기인지)이 달라졌으면,
        앞 일을 그 자리에서 고쳐 잇지 않고(엉뚱한 곳에서 이어 하게 되므로) 앞 일은 멈추고 새 일이 이어받는다.
        새 일의 원문에 앞서 맡긴 말과 붙은 것을 함께 두고, 두 일은 한 줄에 두어 그 줄을 바로잡은 프로젝트로 옮긴다. 했으면 True."""
        st = self.store
        jo, jn = st.job(old), st.job(new)
        if not jo or not jn or old == new:
            return False
        moved = bool(jn.get("topic")) and (jo.get("topic") or "") != (jn.get("topic") or "")
        if not force and not moved and self.is_fix(jo) == self.is_fix(jn):
            return False
        ent = st.entry(jo["entry_id"]) if jo.get("entry_id") else None
        et = (ent or {}).get("text") or ""
        prev = str(jo.get("raw") or jo.get("title") or "").split(ATT_MARK)[0].strip()
        raw = str(jn.get("raw") or "").strip()
        if self.REDIRECT_HEAD not in raw:
            raw += self.REDIRECT_HEAD + prev + (et[et.index(ATT_MARK):] if ATT_MARK in et else "")
        st.update_job(new, quiet=True, raw=raw)
        if jo["status"] in ("planning", "queued", "running", "failed"):
            self.cancel(old)
            st.update_job(old, quiet=True, error="바로잡은 말에 따라 #%d 이 이어서 해요." % new)
        st.note(new, "앞 일 #%d 「%s」을 바로잡은 말이라, 그 일 대신 이 일로 이어서 해요." % (old, jo["title"]), quiet=True)
        if _disp:
            try:
                _disp.redirect(st, old, new)
            except Exception as e:
                self._plan_log("바로잡기 줄 옮기기 예외 %s: %s" % (type(e).__name__, str(e)[:160]))
        jn = st.job(new) or jn
        where = jn.get("topic") or ""
        st.add_talk("hub", "「%s」는 앞서 맡긴 「%s」를 바로잡는 말로 알아들었어요. 그 일은 멈추고 %s이어서 해요."
                    % (jn["title"], jo["title"], ("%s 쪽에서 " % where) if where else ""))
        st.changed()
        self.wake.set()
        return True

    def _requeue_amended(self, jid, text, from_done=False, label=None, steps=None):
        top = self.store.q("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')")[0]["m"]
        j = self.store.job(jid)
        extra = {}
        if j and (from_done or (j.get("plan") and all(p.get("s") == "d" for p in j["plan"]))):
            extra["plan"] = self.store.append_followup_plan(j, text=text, label=label, steps=steps)
        self.store.update_job(jid, status="queued", step=1, error=None, followup=self.AMEND_FOLLOW % text,
                              pos=(top if top is not None else j["pos"]) - 1, **extra)
        self.wake.set()

    # ------------------------------------------------------------ 미션으로 나누기와 함께 논의 (v1.11)
    ASK_SPLIT = re.compile(r"나눠서\s*(해|진행|처리|맡)|미션으로|여러\s*AI")
    ASK_COUNCIL = re.compile(r"(같이|함께)\s*논의|서로\s*검토|교차\s*(검토|확인)|다른\s*AI\s*(도|가|한테|에게)?\s*(한\s*번\s*)?(더\s*)?(검토|확인)")
    FIX_TEXT = ("다른 AI(%s)가 네 결과를 검토하고 아래를 지적했다. 하나씩 확인해서 맞는 지적은 결과 파일에 반영하고, 틀린 지적은 반영하지 않는다. "
                "끝맺는 형식(요약: / 파일:)은 그대로 지키고, 요약에는 최종 결과와 함께 무엇을 고쳤는지 한마디 적는다.\n\n[검토에서 나온 지적]\n%s")
    # 플롭-522 일마다 다른 번호·단계 목록. 지시문(work.md)에 두면 지시문이 일마다 달라져 캐시를 못 나눠 쓰니 첫 일 글 맨 앞에 둔다.
    JOB_HEAD = ("[이 일의 번호와 진행 표시]\n- 이 일의 번호는 %d 이다. 지시문에서 `플롭-(일 번호)` 라고 적힌 자리에는 `플롭-%d` 를 쓴다.\n"
                "- 아래 처리 단계 가운데 N번째를 시작할 때, 그 줄만 따로 `[단계 N]` 이라고 출력한다(plop 화면의 단계 목록이 이것을 보고 바뀐다).\n%s\n"
                "- 결과를 다 만든 뒤 스스로 한 번 점검(빠진 것, 틀린 것, 저장 확인)을 시작할 때 `[검토]` 라고 출력한다.\n\n")

    @harness.decision
    def _large(self, roles=("work", "plan"), exclude=None, cat=None, strict=True, level="hard"):
        """함께 논의할 수 있는 큰 AI 들: 능력 카드의 등급이 4 이상이고 지금 쓸 수 있는 것. → (목록, 없을 때의 까닭)

        strict 면 구독 한도가 거의 찬(95% 이상) AI 는 뺀다(아끼기 설정이 "품질 먼저"면 빼지 않는다)."""
        used, quality = self._used(), route.settings().get("save") == "quality"
        out, scores, seen, why = [], {}, {exclude}, "함께 볼 다른 큰 AI 가 없어서"
        req = route.request("", role="review", need="think", level=level)
        for role in roles:
            ready, _, _ = self._candidates(role, size="heavy" if role == "work" else None, cat=cat)
            choices, delta = harness.choose_models(ready, req, route, self, exclude=seen, min_level=4)
            scores.update(delta)
            for eng, model in choices:
                if eng.name in seen:
                    continue
                seen.add(eng.name)
                if strict and not quality and used.get(eng.name, 0) >= 95:
                    why = "%s 사용량이 거의 차서" % eng.label
                    continue
                out.append((eng, model))
        order, _ = route.rank(out, req, used=used, learned=self._learned(), load=self._load(), adjustments=scores)
        return order, why

    def _missions_of(self, it):
        """나누는 AI 가 적어 준 미션 목록을 다듬는다. 쓸 수 없으면 []."""
        raw = it.get("missions") if isinstance(it.get("missions"), list) else []
        if not 2 <= len(raw) <= 5:
            return []
        out = []
        for n, m in enumerate(raw):
            if not isinstance(m, dict) or not str(m.get("title") or "").strip():
                return []
            after = [a for a in (m.get("after") if isinstance(m.get("after"), list) else [])
                     if isinstance(a, int) and not isinstance(a, bool) and 1 <= a <= n]   # 앞선 미션만 (돌고 도는 순서를 막는다)
            out.append({"title": str(m["title"]).strip()[:40], "body": str(m.get("body") or m["title"]),
                        "need": m.get("need") if m.get("need") in route.NEEDS else None,
                        "lvl": m.get("level") if m.get("level") in route.LEVELS else None,
                        "uses": _uses_of(m), "want": m.get("who") or None,
                        "after": sorted(set(after))})
        out[-1]["after"] = list(range(1, len(out)))   # 마지막 미션은 앞의 결과를 모두 모은다
        return out

    @staticmethod
    def _mark_who(it, text):
        """나누는 AI 가 적은 who(사람이 이름으로 정한 AI)를 맡길 AI 로 바꿔 적는다. → 미션마다 따로 정한 AI 들"""
        engs = [e for e in (engines.get(n) for n in engines.confs()) if e]
        steps = [m for m in (it.get("missions") if isinstance(it.get("missions"), list) else []) if isinstance(m, dict)]
        for r in [it] + steps:
            r["who"] = route.who(r.get("who"), text, engs)
        return {m["who"] for m in steps} - {None}

    def _shape_how(self, it, entry, want, cat):
        """일 하나를 어떻게 굴릴지 정한다. AI 를 부르지 않는다. → (미션으로 나눌 수 있나, 다른 큰 AI 와 계획을 함께 보고 결과도 검토받을까)

        설정 route.missions · route.council (off | big | always) 을 따른다. big 은 나누는 AI 가 큰 일(size heavy)로 본 것만.
        글에 "나눠서 해", "같이 논의해서" 같은 말이 있으면 크기와 상관없이 그렇게 한다.
        사람이 맡을 AI 를 직접 골랐거나, 내 컴퓨터에서만 하기로 한 분류면 하지 않는다."""
        if want or (bool(cat) and cat in (config.get().get("local_only_cats") or [])):
            return False, False
        rs = route.settings()
        text = entry["text"].split(ATT_MARK)[0]
        big = it.get("size") == "heavy"
        can_split = rs["missions"] != "off" and (big or rs["missions"] == "always" or bool(self.ASK_SPLIT.search(text))
                                                 or any(m["want"] for m in self._missions_of(it)))   # 걸음마다 AI 를 따로 정했다
        council = route.council_wanted(rs["council"], it, big=big,
                                       requested=bool(self.ASK_COUNCIL.search(text)))
        if council and len(self._large(cat=cat, strict=False)[0]) < 2:   # 큰 AI 가 둘은 있어야 서로 볼 수 있다
            council = False
        return can_split, council

    def _shape(self, it, split, council=False, seen=None):
        """일 하나를 굴릴 모양. → None(그냥 일 하나) 또는 {"missions": [...], "review": 결과 검토를 붙일까, "plan": 계획을 함께 본 기록}"""
        ms = self._missions_of(it) if split else []
        return {"missions": ms, "review": council, "plan": seen} if ms or council else None

    def _council_run(self, eid, entry, planner, known, jid, it, split, wrote):
        """일 하나의 계획을 다른 큰 AI 와 함께 보고 줄에 세운다. 그동안 같은 글의 다른 일은 먼저 시작한다.
        함께 보기가 안 되면 처음 계획대로 한다. 그사이 그만둔 일은 건드리지 않고, 사람이 글을 고친 일은 고친 글이 이긴다(wrote: 나누기가 적은 글)."""
        st, out, seen = self.store, it, None
        try:
            with self.council_room:
                if (st.job(jid) or {}).get("status") == "planning":
                    st.note(jid, "다른 AI와 계획을 함께 검토하는 중", quiet=True)
                    st.changed()
                    text = entry["text"].split(ATT_MARK)[0]
                    out, seen = self._plan_council(it, extbox.planning(text) if extbox else text, planner, self._plan_cat(it),
                                                   asked=bool(self.ASK_COUNCIL.search(text)))
                    if self._mark_who(out, text) != self._mark_who(it, text):
                        out = dict(out, missions=it.get("missions"))   # 사람이 정한 AI 를 빠뜨린 계획이면 걸음은 처음 나눈 대로
            with st.lock:
                j = st.job(jid) or {}
                body, mark, tail = str(j.get("body") or "").partition(self.AMEND_HEAD)   # 뒤에 붙은 바뀐 점은 그대로 살린다
                if j.get("status") == "planning" and body == wrote:
                    fix = self.is_fix(j)
                    f = self._plan_row(out, planner, known)
                    f.update(raw=j["raw"], body=(PLOPFIX_TAG if fix else "") + f["body"] + mark + tail)
                    st.update_job(jid, quiet=True, **{k: f[k] for k in ("title", "body", "plan", "size", "need", "lvl", "uses")})
                    if verify is not None:
                        with oops.quiet():
                            verify.save_plan(DATA, jid, out)
                    sh = None if fix or j.get("want") else self._shape(out, split, True, seen)
                    self._draft_want(jid, out, f, fix, bool(sh))
                    if sh:
                        self._make_project(eid, jid, f, sh)
            self._prepick(jid)
            if estimate:
                estimate.attach(self, jid)
        except Exception as e:
            self._plan_log("entry=%s 계획 함께 보기 예외 %s: %s" % (eid, type(e).__name__, str(e)[:200]))
        finally:
            try:
                for r in st.q("SELECT id FROM jobs WHERE (id=? OR parent=?) AND status='planning'", (jid, jid)):
                    self._queue_job(r["id"])
            finally:
                self.councils.discard(jid)
                st.changed()
                self.wake.set()

    def _council_threads(self):
        """계획을 함께 보고 있는 일들의 {스레드: 줄의 자리}. 같은 스레드의 뒤 일이 앞질러 시작하지 않게 한다."""
        out = {}
        for jid in list(self.councils):
            j = self.store.job(jid)
            tid = self._job_thread(j) if j and j["status"] == "planning" else None
            if tid is not None:
                out[tid] = min(j["pos"], out.get(tid, j["pos"]))
        return out

    def _plan_council(self, it, text, planner, cat, asked=False):
        """계획을 세운 AI 와 다른 큰 AI 가 계획을 한 번 보고 고친다. → (계획, {"by", "changes"} 또는 {"skipped"} 또는 None)
        글을 읽고 고치기만 하는 자리라 노력은 보통으로 충분하다. 사람이 함께 논의해 달라고 했을 때만 높게."""
        cands, why = self._large(("plan", "work"), exclude=planner.name, cat=cat, level="hard" if asked else "normal")
        if not cands:
            return it, {"skipped": why + " 계획은 혼자 세웠어요."}
        eng, model = cands[0]
        keep = {k: it[k] for k in ("title", "body", "plan", "size", "need", "level", "uses", "missions") if k in it}
        keep["checks"] = verify.clean(it.get("checks")) if verify is not None else (it.get("checks") or [])
        if route.settings().get("council_style") == "both":   # auto3-1211(368) 두 AI 가 따로 계획 → 나누는 AI 가 합침
            got = self._plan_council_both(it, text, planner, eng, model, keep)
            if got:
                return got
        prompt = (read_prompt("council_plan.md").replace("{planner}", planner.label)
                  .replace("{plan}", json.dumps(keep, ensure_ascii=False, indent=1)).replace("{text}", text))
        res = self.ask_once(eng, model, prompt, effort="high" if asked else "medium")
        if not res.get("ok"):
            self._plan_log("계획 함께 보기 %s 실패 %s" % (eng.name, res.get("fail")))
            return it, None
        try:
            d = extract_json(res.get("text") or "")
        except ValueError:
            self._plan_log("계획 함께 보기 %s 답이 JSON 이 아님" % eng.name)
            return it, None
        new = d.get("item") if isinstance(d, dict) else None
        if not isinstance(new, dict) or not str(new.get("title") or "").strip():
            return it, None
        out = dict(it)
        out.update({k: new[k] for k in keep if k in new})   # 원문(raw), 분류(cat) 같은 것은 처음 계획 그대로 둔다
        if "checks" in keep and verify is not None:
            out["checks"] = verify.clean(new.get("checks")) or verify.clean(it.get("checks"))
        if "missions" in keep and "missions" not in new:
            out["missions"] = it.get("missions")
        elif "missions" in new:
            out["missions"] = new["missions"]
        return out, {"by": eng.label, "changes": str(d.get("changes") or "").strip()[:300]}

    def _council_ask(self, eng, model, prompt):
        """auto3-1211 계획 함께 보기 한 번 묻기 → JSON dict 또는 None."""
        res = self.ask_once(eng, model, prompt)
        if not res.get("ok"):
            self._plan_log("계획 따로 세우기 %s 실패 %s" % (eng.name, res.get("fail")))
            return None
        try:
            d = extract_json(res.get("text") or "")
        except ValueError:
            self._plan_log("계획 따로 세우기 %s 답이 JSON 이 아님" % eng.name)
            return None
        return d if isinstance(d, dict) else None

    def _plan_council_both(self, it, text, planner, eng, model, keep):
        """auto3-1211(368) 다른 큰 AI 가 계획을 따로 세우고, 처음 계획한 AI 가 둘을 합친다. 실패하면 None(예전 검토 길로)."""
        solo = read_prompt("council_solo.md").replace("{keys}", ", ".join(keep)).replace("{text}", text)
        d = self._council_ask(eng, model, solo)
        other = d.get("item") if d else None
        if not isinstance(other, dict) or not str(other.get("title") or "").strip():
            return None
        mine = json.dumps(keep, ensure_ascii=False, indent=1)
        theirs = json.dumps({k: other[k] for k in list(keep) + ["missions"] if k in other}, ensure_ascii=False, indent=1)
        mp = (read_prompt("council_merge.md").replace("{a_name}", planner.label).replace("{b_name}", eng.label)
              .replace("{a}", mine).replace("{b}", theirs).replace("{text}", text))
        d2 = self._council_ask(planner, None, mp)
        new = d2.get("item") if d2 else None
        if not isinstance(new, dict) or not str(new.get("title") or "").strip():
            return None
        out = dict(it)
        out.update({k: new[k] for k in keep if k in new})
        if "checks" in keep and verify is not None:
            out["checks"] = verify.clean(new.get("checks")) or verify.clean(it.get("checks"))
        if "missions" in keep and "missions" not in new:
            out["missions"] = it.get("missions")
        elif "missions" in new:
            out["missions"] = new["missions"]
        return out, {"by": eng.label, "style": "both", "changes": str(d2.get("changes") or "").strip()[:300]}

    def _make_project(self, eid, pid, f, sh):
        """일 하나를 프로젝트로 만든다: 미션들(나누지 않았으면 그 일 하나)과, 함께 논의하기로 했으면 결과 검토를 딸려 둔다."""
        st = self.store
        ms, ids, cj = sh["missions"], [], {}
        if sh.get("plan"):
            cj["plan"] = sh["plan"]
        more = {"pick": None}   # 나누지 않은 일은 그 일 하나를 맡은 AI 를 그대로 보인다 (store.job_public)
        if ms:
            more["pick"] = {"engine": "", "label": "여러 AI", "by": "project",
                            "why": "미션 %d개로 나눠, 미션마다 가장 잘할 AI 에게 맡겼어요." % len(ms)}
        st.update_job(pid, quiet=True, kind="project", council=json.dumps(cj, ensure_ascii=False) if cj else None, **more)
        for m in ms:
            mid = st.add_job(eid, m["body"], m["title"], f["cat"], [dict(p, s="w") for p in rules.default_plan()], body=m["body"],
                             need=m["need"], lvl=m["lvl"], uses=m["uses"], want=m["want"], kind="mission", parent=pid,
                             after=[ids[a - 1] for a in m["after"]])
            ids.append(mid)
            self._prepick(mid)
        if not ms:
            mid = st.add_job(eid, f["raw"], f["title"], f["cat"], f["plan"], body=f["body"], size=f["size"],
                             need=f["need"], lvl=f["lvl"], uses=f["uses"], kind="mission", parent=pid)
            ids.append(mid)
            self._prepick(mid)
        if sh["review"]:
            st.add_job(eid, f["raw"], "다른 AI 의 검토", f["cat"],
                       [{"t": "결과 읽어 보기", "who": "다른 AI", "s": "w"}, {"t": "판정 정리", "who": "다른 AI", "s": "w"}],
                       body=f["body"], kind="review", parent=pid, after=[ids[-1]])
        seen = sh.get("plan") or {}
        if seen.get("by"):
            st.note(pid, "%s 계획을 함께 봤어요%s" % (route._ga(seen["by"]), (": " + seen["changes"]) if seen.get("changes") else " (고친 것 없음)."), quiet=True)
        elif seen.get("skipped"):
            st.note(pid, seen["skipped"], quiet=True)

    @staticmethod
    def _council(p):
        try:
            c = json.loads((p or {}).get("council") or "{}")
            return c if isinstance(c, dict) else {}
        except ValueError:
            return {}

    def _after_done(self, j):
        """먼저 끝나야 하는 미션이 모두 끝났는가 (그만둔 것은 끝난 것으로 친다)."""
        ids = [int(a) for a in str(j.get("after") or "").split(",") if a.strip().isdigit()]
        if not ids:
            return True
        rows = self.store.q("SELECT status FROM jobs WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids))
        return all(r["status"] in ("done", "canceled") for r in rows)

    def _author(self, pid):
        """프로젝트의 마지막 결과를 만든 미션 (없으면 None)."""
        kids = [k for k in self.store.children(pid) if k["kind"] != "review" and k["status"] != "canceled"]
        return kids[-1] if kids else None

    def _reviewers(self, j):
        """검토를 맡을 (엔진, 모델) 차례: 결과를 만든 AI 와 다른 큰 AI. → (차례, 없을 때의 까닭)"""
        a = self._author(j["parent"]) or {}
        return self._large(("work", "plan"), exclude=a.get("engine"), cat=j.get("cat"))

    def _skip_review(self, j, why):
        st = self.store
        st.update_job(j["id"], quiet=True, status="canceled", finished=time.time(), error="skip")
        p = st.job(j["parent"])
        if p:
            c = self._council(p)
            c["review"] = {"skipped": why + " 검토는 건너뛰었어요."}
            st.update_job(p["id"], quiet=True, council=json.dumps(c, ensure_ascii=False))
            st.note(p["id"], c["review"]["skipped"], quiet=True)
            self._project_step(p["id"])

    @staticmethod
    def _verdict(text, checks=None):
        """검토 결과에서 (통과인가, 고칠 것) 을 꺼낸다. 판정 줄이 없으면 (None, "")."""
        if verify is not None:
            v = verify.parse(text, checks)
            return v["ok"], v["notes"]
        text = text or ""
        vs = re.findall(r"^\s*판정\s*[:：]\s*(.+)$", text, re.M)
        if not vs:
            return None, ""
        ok = "통과" in vs[-1] and not re.search(r"고칠|불통과|아님|못", vs[-1])
        notes = ""
        for m in re.finditer(r"^\s*고칠 것\s*[:：][ \t]*(.*?)(?=^\s*(?:요약|파일|판정)\s*[:：]|\Z)", text, re.M | re.S):
            notes = m.group(1).strip()
        if re.match(r"^(없음|없어요|없습니다)", notes):
            notes = ""
        return ok, notes

    @staticmethod
    def _baton_on():
        try:
            return bool(config.get().get("baton", True))
        except Exception:
            return False

    @oops.give(False)
    def _baton_split(self, jid):
        """플롭-480 3단계: 같은 대화로 이어 한 차례(followup)가 baton_split_after 번 넘게 쌓였고 바통이 있으면 새로 시작한다."""
        c = config.get()
        if not (c.get("baton", True) and c.get("baton_split", True)) or handoff is None or not handoff.baton(DATA, jid):
            return False
        n = 0
        for r in self.store.q("SELECT kind FROM runs WHERE job_id=? AND kind IN ('work','followup') ORDER BY id DESC LIMIT 30", (jid,)):
            if r[0] != "followup":
                break
            n += 1
        return n >= max(1, int(c.get("baton_split_after") or 3))

    def _mission_text(self, j, xb=None):
        """미션 하나에 덧붙이는 말: 어떤 큰 일의 몇 번째 미션인지, 앞선 미션이 남긴 결과."""
        st = self.store
        p = st.job(j["parent"])
        kids = [k for k in st.children(j["parent"]) if k["kind"] != "review" and k["status"] != "canceled"]
        if not p or len(kids) < 2:
            return ""
        source = xb.message(j["id"], p["raw"], "큰일-원문") if xb else p["raw"]
        out = "\n\n[이 일은 큰 일의 한 부분(미션)이다]\n큰 일: %s\n사용자가 쓴 원문: %s\n미션 목록:" % (p["title"], source)
        for n, k in enumerate(kids):
            out += "\n  %d. %s%s" % (n + 1, k["title"], "  ← 네가 맡은 미션" if k["id"] == j["id"] else "")
        after = set(int(a) for a in str(j.get("after") or "").split(",") if a.strip().isdigit())
        prev = [k for k in kids if k["id"] in after and k["status"] == "done"]
        if prev:
            out += "\n\n[앞선 미션이 남긴 결과] (필요한 파일은 직접 읽는다)"
            for k in prev:
                b = handoff.baton(DATA, k["id"]) if (handoff is not None and self._baton_on()) else ""   # 플롭-480 3단계 바통
                out += ("\n" + b) if b else "\n- %s: %s (파일: %s)" % (k["title"], k["summary"] or "끝남", k["path"] or "없음")
        if kids[-1]["id"] == j["id"]:
            out += ("\n\n너는 마지막 미션이다. 앞선 미션의 결과 파일을 읽고, 사용자에게 줄 하나의 결과물로 모아 만든다. "
                    "끝맺는 \"요약:\" 은 큰 일 전체를 두고 쓰고, \"파일:\" 에는 그 하나의 결과물을 적는다.")
        else:
            out += "\n\n네 미션만 한다. 다른 미션의 몫은 하지 않는다. 결과는 다음 미션이 읽을 수 있게 파일로 남기고 \"파일:\" 줄에 적는다."
        return out

    def _review_prompt(self, j, xb=None):
        st = self.store
        p = st.job(j["parent"]) or j
        kids = [k for k in st.children(j["parent"]) if k["kind"] != "review" and k["status"] == "done"]
        last = kids[-1] if kids else {}
        e = engines.get(last.get("engine") or "")
        ent = st.entry(p["entry_id"]) if p.get("entry_id") else None
        source, details = self._asked(p, ent, xb, j["id"]), p["body"]
        if xb:
            details = xb.message(j["id"], details, "검토-지시")
        out = "[검토 맡은 일] %s\n다른 AI(%s)가 아래 부탁을 처리했다. 그 결과를 검토한다.\n\n[사용자가 쓴 원문]\n%s\n\n[자세한 지시]\n%s" % (
            p["title"], e.label if e else "다른 AI", source, details or source)
        checks = verify.checks_for(st, DATA, p) if verify is not None else []
        if checks:
            out += "\n\n[시작 전 통과 기준] (문구를 그대로 확인 항목에 옮기고 빠짐없이 근거와 함께 판정한다)\n" + "\n".join("%d. %s" % (n + 1, x) for n, x in enumerate(checks))
        if verify is not None:
            out += verify.calibration_note()
        if len(kids) > 1:
            out += "\n\n[이 일은 미션으로 나눠 처리했다]"
            for k in kids:
                out += "\n- %s: %s (파일: %s)" % (k["title"], k["summary"] or "끝남", k["path"] or "없음")
        out += "\n\n[검토할 결과]\n요약: %s\n파일: %s" % (last.get("summary") or "", last.get("path") or "없음")
        if last.get("path"):
            out += "\n(결과 파일을 직접 읽고 본다.)"
        elif last.get("result_text"):
            out += "\n\n[결과 글의 끝부분]\n" + last["result_text"][-4000:]
        et = (ent or {}).get("text") or ""
        if ATT_MARK in et:
            out += et[et.index(ATT_MARK):]
        return out

    def _project_step(self, pid):
        """프로젝트의 다음 걸음: 미션이 멈췄으면 프로젝트도 멈춤으로, 다 끝났으면 검토를 읽고(고칠 것이 있으면 한 번만 고치게 하고) 마무리한다."""
        st = self.store
        with self.plock:
            p = st.job(pid)
            if not p or p.get("kind") != "project" or p["status"] not in ("running", "failed") or p.get("followup"):
                return
            kids = [k for k in st.children(pid) if k["status"] != "canceled"]
            missions = [k for k in kids if k["kind"] != "review"]
            review = next((k for k in kids if k["kind"] == "review"), None)
            if not missions:   # 미션을 모두 그만뒀다
                st.update_job(pid, status="canceled", finished=time.time())
                return
            last, c = missions[-1], self._council(p)
            rv = c.get("review") or {}
            if rv.get("fix") == "w" and last["status"] == "failed":   # 고치다 멈췄으면 고치기 전 결과로 마무리한다
                st.update_job(last["id"], quiet=True, status="done", error=None)
                last["status"], rv["fix"] = "done", "f"
            failed = [k for k in missions if k["status"] == "failed"]
            if failed:
                if p["status"] != "failed":
                    st.update_job(pid, status="failed", error="미션 「%s」: %s" % (failed[0]["title"], failed[0]["error"] or "문제가 생겨 멈췄어요."))
                return
            if p["status"] == "failed":
                st.update_job(pid, status="running", error=None)
            if any(k["status"] != "done" for k in missions):
                return
            if review is not None:
                if review["status"] in ("planning", "queued", "running"):
                    if review["status"] == "running" and (p.get("step") or 0) < 3:
                        st.update_job(pid, step=3)
                    if '"early"' not in (p.get("report") or ""):
                        self._show_early(pid, p, last.get("result_text") or "", path=last.get("path"))
                    return
                e = engines.get(review.get("engine") or "")
                who = e.label if e else "다른 AI"
                if review["status"] == "failed":
                    rv = {"skipped": "검토하던 %s 멈춰서 검토 없이 마무리했어요." % route._ga(who)}
                    st.note(pid, rv["skipped"], quiet=True)
                elif not rv.get("by"):
                    checks = verify.checks_for(st, DATA, p) if verify is not None else []
                    ok, notes = self._verdict(review.get("result_text"), checks)
                    rv = {"by": who, "ok": ok, "notes": notes[:1500]}
                    if ok is False and notes:   # 고칠 것이 있으면 결과를 만든 AI 에게 한 번만 돌려보낸다
                        self.note_redo(last["id"], "fix")   # 12-03 분배표: 이 단계의 결과가 검토에서 모자랐다 (고칠 때 한 단계 올린다)
                        rv["fix"] = "w"
                        c["review"] = rv
                        st.update_job(pid, quiet=True, council=json.dumps(c, ensure_ascii=False))
                        self._early_mark(pid, "fix")
                        st.note(pid, "%s 검토에서 고칠 것을 찾아, 한 번 고치는 중이에요." % who, quiet=True)
                        st.update_job(last["id"], status="queued", step=1, error=None, followup=self.FIX_TEXT % (who, notes[:3000]))
                        self.wake.set()
                        return
                    st.note(pid, "%s 검토: %s" % (who, "통과" if ok else ("판정을 알 수 없어 그대로 마무리" if ok is None else "고칠 것 없음")), quiet=True)
                    if ok is not None:
                        self.note_redo(last["id"], "pass")
                if rv.get("fix") == "w":
                    rv["fix"] = "d"
                c["review"] = rv
            if pid in self._finishing:   # 다른 스레드가 이미 마무리 보고를 쓰고 있다
                return
            self._finishing.add(pid)
        # 보고 고쳐 쓰기는 AI 를 불러 90초까지 걸린다. plock 을 쥔 채 하면 그동안 다른 프로젝트 걸음·취소가 멈춘다(12-17 점검 높음 7).
        try:
            summary = last["summary"] or "끝났어요."
            rep = self._report(pid, dict(p, parent=None), last.get("result_text") or "") if last.get("result_text") else None
            if rep:   # 1.15: 큰 일의 보고는 마지막 미션의 답으로 한 번 거른다
                summary = outgate.legacy_summary(rep)
            if rv.get("fix") == "d":
                summary = summary[:250] + " · %s 검토를 반영함" % rv["by"]
            elif rv.get("by") and rv.get("ok"):
                summary = summary[:250] + " · %s 검토 통과" % rv["by"]
            with self.plock:
                now = st.job(pid)
                if not now or now["status"] != "running" or now.get("followup"):   # 그사이 취소·다시 하기가 들어왔다
                    return
                st.update_job(pid, quiet=True, engine=last.get("engine"), model=last.get("model"), session_id=last.get("session_id"),
                              council=json.dumps(c, ensure_ascii=False) if c else None)
                st.finish_job(pid, summary[:300], last.get("path"), last.get("result_text"))
        finally:
            with self.plock:
                self._finishing.discard(pid)

    def retry_project(self, pid):
        """멈추거나 그만둔 프로젝트를 다시: 끝나지 않은 미션만 다시 줄에 세운다. 다시 세울 것이 없으면 False."""
        st = self.store
        again = [k for k in st.children(pid) if k["status"] in ("failed", "canceled") and not (k["kind"] == "review" and k.get("error") == "skip")]
        if not again:
            return False
        for k in again:
            st.update_job(k["id"], quiet=True, status="queued", step=1, error=None, finished=None,
                          followup="멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘." if k["session_id"] and k["kind"] != "review" else None)
        self._early_mark(pid, None)
        st.update_job(pid, status="running", step=2, error=None, finished=None)
        self.wake.set()
        return True

    # ------------------------------------------------------------ 일 처리
    def _expire_cooldowns(self):
        """플롭-460: 쿨다운·한도 일시정지 시각이 지나면 정리하고 보류된 대화·링크 재시도를 즉시 깨운다."""
        now = time.time()
        recovered = False
        rem_cool, rem_mcool = None, None
        clear_lw = False
        with self.lock:
            if self.paused_until > 0 and now >= self.paused_until:
                self.paused_until = 0
                clear_lw = True
                recovered = True
            expired_e = [k for k, v in self.cool.items() if v <= now]
            if expired_e:
                for k in expired_e:
                    self.cool.pop(k, None)
                rem_cool = {k: v for k, v in self.cool.items() if v > now}
                recovered = True
            expired_m = [k for k, v in self.mcool.items() if v <= now]
            if expired_m:
                for k in expired_m:
                    self.mcool.pop(k, None)
                rem_mcool = {k: v for k, v in self.mcool.items() if v > now}
                recovered = True
        if not recovered:
            return
        with oops.quiet():
            if clear_lw and self.store.get("limit_wait"):
                self.store.set("limit_wait", None)
            if rem_cool is not None:
                self.store.set("engine_cool", rem_cool)
            if rem_mcool is not None:
                self.store.set("model_cool", {"until": rem_mcool, "default": dict(self.mdefault)})
        self.store.changed()
        with oops.quiet():
            talkretry.wake(reset_gap=True)

    def _work_loop(self):
        """줄에 선 일을 빈 자리만큼 꺼내 동시에 돌린다."""
        while True:
            try:
                self._work_tick()
            except (sqlite3.OperationalError, OSError) as exc:
                if not self._temporary_storage_error(exc):
                    oops.note(exc)   # 다른 DB·파일 오류도 스레드를 죽이지 않는다
                    time.sleep(5)
                    continue
                # An exhausted disk can also break logging. Do not write to the DB
                # here, and do not let repeated enqueue events create a busy loop.
                with suppress(OSError):
                    sys.stderr.write("[plop] 작업 저장 공간 또는 DB 잠금 문제로 15초 뒤 대기열을 다시 확인합니다.\n")
                time.sleep(15)
                continue
            except Exception as exc:
                # 예상 밖 예외 하나로 이 스레드가 죽으면 다시 켤 때까지 새 일이 안 시작된다(12-17 점검 높음 6). 남기고 계속 돈다.
                oops.note(exc)
                time.sleep(5)
                continue
            self.wake.wait(5)
            self.wake.clear()

    @staticmethod
    def _temporary_storage_error(exc):
        if isinstance(exc, sqlite3.OperationalError):
            code = getattr(exc, "sqlite_errorcode", None)
            if code is not None:
                return (code & 255) in (5, 6, 13)  # SQLITE_BUSY, SQLITE_LOCKED, SQLITE_FULL
            # macOS system Python 3.9 does not expose sqlite_errorcode.
            return str(exc).lower() in {"database or disk is full", "database is locked", "database table is locked"}
        return exc.errno in (errno.ENOSPC, errno.EDQUOT)

    def _work_tick(self):
        self.store.expire_asks()
        self._reclaim()
        self._expire_cooldowns()
        if not self.store.get("paused") and time.time() >= self.paused_until and not self.draining():
            import execution
            execution.tick(self)
            self._dispatch()
        if self.restart_wanted:
            self._maybe_restart()
        if limitwatch:
            with oops.quiet():
                limitwatch.tick(self)   # plopfix-336: 한도가 풀린 재작업을 한 번 알린다

    def _mark_running(self, jid):
        try:
            self.store.update_job(jid, status="running", step=1, started=time.time(), error=None)
        except Exception:
            # The slot thread has not started, so its finally cannot release the reservation.
            with self.lock:
                self.active.pop(jid, None)
            raise

    DRAIN = 20 * 60

    def draining(self):
        """플롭-238: 다시 켜기를 기다리는 동안(최대 DRAIN 초) 새 일을 시작하지 않는다. 일이 줄지어 있으면 '모두 끝난 때'가 오지 않아
        고친 서버 코드가 몇 시간째 안 들어갔다. 줄 선 일은 다시 켠 뒤 이어서 한다. 확인 카드 답을 기다리는 일 때문에 오래 멈추지 않게 시간은 묶는다."""
        if time.time() - self.restarting < 60:   # plopfix-334: 다시 켜라고 시킨 뒤 꺼지기까지는 새 일을 꺼내지 않는다 (1분 넘게 안 꺼지면 예전대로)
            return True
        return bool(self.restart_wanted) and time.time() - self.restart_since < self.DRAIN

    def request_restart(self):
        """plopfix-334: 바깥(다른 세션·스크립트)이 고친 서버 코드를 넣으려 할 때 부른다 (POST /worker {action: restart}).
        launchctl 로 바로 끄면 하던 일이 끊기니, 새 일을 멈추고 하던 일이 모두 끝난 뒤 스스로 다시 켠다."""
        if not self.restart_wanted:
            self.restart_wanted, self.restart_since = -1, time.time()   # -1: 일 번호가 없는 바깥 부탁
        self.wake.set()

    RESTART_GATHER = float(os.environ.get("PLOP_RESTART_GATHER") or 8)

    def _restart_ok(self):
        """12-03 지금 다시 켜도 되는가. 하는 일이 모두 '이어받을 수 있게 파일로 도는 AI 를 기다리는 중'이면 바로 켠다(끊기지 않는다).
        결과를 정리하는 중이거나 이어받을 수 없는 AI(대화형 Gemini 등)가 도는 일이 있으면 그 일이 끝날 때까지 기다린다(예전처럼 최대 DRAIN).
        나란히 끝난 고치기 일들을 한 번에 넣게 부탁 뒤 몇 초 모으고, 대화 답을 쓰는 중이면 끝날 때까지(최대 2분) 기다린다."""
        now = time.time()
        if now - self.restart_since < self.RESTART_GATHER:
            return False
        with self.lock:
            for a in self.active.values():
                if not (a.get("live") and all(getattr(r, "detached", False) for r in self._runs_of(a))):
                    return False
        if fixws and fixws.LOCK.locked():
            return False
        if now - self.restart_since < 120:
            with oops.quiet():
                if self.store.q("SELECT 1 FROM talk WHERE done=0 LIMIT 1"):
                    return False
        return True

    def _maybe_restart(self):
        """플롭 고치기 일이 서버 코드를 고쳤으면, 코드가 깨지지 않았는지 보고 스스로 다시 켠다 (1.11.5).
        12-03: 하던 일이 다 끝나기를 기다리지 않는다. 돌던 AI 는 새 plop 이 이어받는다(_restart_ok).
        voice-1203: 대화에는 사용자가 맡긴 고치기 일 때문에 다시 켤 때만 적고, 몇 분 안에 또 켜면 앞 줄에 일 이름만 더한다.
        바깥(다른 세션·스크립트)이 부탁한 다시 켜기(-1)는 대화에 적지 않는다(같은 시각에 '「플롭 고치기」 … 다시 켜요'가 두 번씩 쌓이던 것).
        이미 다시 켜라고 시킨 뒤(꺼지기 직전)에 또 온 부탁은 새 plop 이 그대로 받으니 두 번 켜지 않는다."""
        if not self._restart_ok():
            return
        jid, self.restart_wanted = self.restart_wanted, None
        if time.time() - self.restarting < 60:
            return
        j = self.store.job(jid) if isinstance(jid, int) and jid > 0 else None
        title = (j or {}).get("title") or ""
        if not config.get().get("self_restart", True) or sys.platform != "darwin":
            if j:
                self._restart_say(title, "고친 서버 코드는 plop 을 다시 켜야 들어가요.")
            return
        bad = []
        for root, dirs, files in os.walk(HERE):
            dirs[:] = [d for d in dirs if d not in ("data", "tests", "web", "__pycache__", ".git") and not d.startswith(".")
                       and not (d == "plugins" and os.path.basename(root) == "bundle")]   # bundle-1210 남이 만든 꾸러미 스크립트는 plop 이 돌리지 않음
            for fn in files:
                if fn.endswith(".py"):
                    try:
                        py_compile.compile(os.path.join(root, fn), doraise=True)
                    except Exception:
                        bad.append(os.path.relpath(os.path.join(root, fn), HERE))
        if bad:
            sys.stderr.write("[plop] 고친 코드에 문법 오류가 있어 다시 켜지 않음: %s\n" % ", ".join(bad[:5]))
            self.store.set("restart_blocked", {"at": time.time(), "files": bad[:10], "job": jid})
            if j:
                self._restart_say(title, "고친 코드에 오류가 있어 plop 을 다시 켜지 않았어요. 지금은 고치기 전 판으로 그대로 돌아요.")
                self.store.note(jid, "고친 코드에 문법 오류가 있어 plop 을 다시 켜지 않았어요: %s" % ", ".join(bad[:3]), quiet=True)
            self.store.changed()
            return
        if self.store.get("restart_blocked"):
            self.store.set("restart_blocked", None)
        if j:
            self.store.note(jid, "고친 것을 넣느라 plop 을 잠깐 다시 켰어요.", quiet=True)
            self._restart_say(title, "고친 것을 넣느라 plop 을 잠깐 다시 켜요.")
        else:
            sys.stderr.write("[plop] 바깥 부탁으로 다시 켬\n")
        self.restarting = time.time()
        self.store.changed()
        label = str(config.get().get("launchd_label") or "app.plop.server")
        subprocess.Popen(["/bin/sh", "-c", "sleep 2; launchctl kickstart -k gui/%d/%s" % (os.getuid(), label)],
                         start_new_session=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    RESTART_SAY_GAP = 10 * 60

    def _restart_say(self, title, line):
        """voice-1203: 다시 켜기 알림을 대화에 한 줄로. RESTART_SAY_GAP 안에 또 켜면 새 줄을 쌓지 않고 앞 줄에 일 이름을 더한다(다시 켜도 기억)."""
        st = self.store
        now = time.time()
        prev = st.get("restart_say") or {}
        if not isinstance(prev, dict) or now - float(prev.get("at") or 0) >= self.RESTART_SAY_GAP:
            prev = {}
        titles = [t for t in (prev.get("titles") or []) if t and t != title] + ([title] if title else [])
        titles = titles[-3:]
        text = "%s\n%s" % ("".join("「%s」" % t for t in titles), line) if titles else line
        tid = prev.get("tid")
        try:
            alive = bool(tid) and bool(st.q("SELECT 1 FROM talk WHERE id=?", (tid,)))
        except Exception:
            alive = False
        if alive:
            st.set_talk(tid, text, done=True, quiet=True)
        else:
            tid = st.add_talk("hub", text)
        st.set("restart_say", {"tid": tid, "at": now, "titles": titles})

    READONLY_NEEDS = ("think", "research", "write", "files")

    def _job_thread(self, j):
        """plopfix-313: 이 일이 속한 스레드(줄) 번호. 미션·검토·가벼운 부탁은 별도 순서(after)나 읽기 전용이라 제외."""
        if not j or j.get("parent") or j.get("kind") in ("mission", "review", "quick") or not _disp:
            return None
        try:
            return _disp.thread_of(self.store, "job", j["id"])
        except Exception:
            return None

    def _code_scope(self, j):
        """plopfix-313: 같은 코드 폴더를 직접 고쳐 서로 덮어쓰거나 빌드가 부딪칠 수 있는 작업 구역들(튜플).
        코드를 고치지 않는 일(생각·조사·글쓰기·파일 확인·가벼운 부탁)이나 서로 다른 프로젝트는 None 으로 동시에 돈다.
        plopfix-334: 플롭 고치기는 한 덩어리('plop')가 아니라 손댈 곳(화면의 어느 부분·서버)을 어림해, 겹칠 때만 기다린다."""
        if not j or j.get("parent") or j.get("kind") in ("mission", "review", "quick", "project"):
            return None
        need = j.get("need")
        if self.is_fix(j):
            if need in self.READONLY_NEEDS:
                return None
            return fix_zones("%s %s" % (j.get("title") or "", j.get("raw") or ""))
        if need == "code":
            proj = j.get("topic") or ""
            if not proj and _disp:
                try:
                    tid = _disp.thread_of(self.store, "job", j["id"])
                    t = _disp.thread(self.store, tid) if tid else None
                    proj = (t or {}).get("project") or ""
                except Exception:
                    proj = ""
            key = _disp.target_key(proj) if (_disp and proj) else re.sub(r"\s+", "", str(proj)).lower()
            if key in ("플롭", "plop"):
                return ("plop",)
            if key:
                return ("code:" + key,)
        return None

    @oops.give(None)
    def _sandbox(self, j, eng, sid, review, info):
        """sandbox-1203 이 실행을 샌드박스 안에서 돌릴까. → jobsbox.plan(...) 또는 None (예전처럼 ~/Work 에서, 샌드박스 없이)
        사본에서 고치는 플롭 고치기 일 + Claude Code + 설정 job_sandbox 가 켜짐. 샌드박스 전에 ~/Work 에서 시작한 대화를 잇는 때는
        작업 폴더가 달라지면 대화를 못 이으므로 예전대로 둔다(표시 파일 data/sandbox/<번호>.json 으로 가른다)."""
        if jobsbox is None or fixws is None or review or getattr(eng, "type", "") != "claude_code" or not jobsbox.on("fix"):
            return None
        if not self._ws_job(j):
            return None
        jid = int(j["id"])
        ws = fixws.work_dir(HERE, jid)
        if not os.path.isdir(ws):
            return None
        mark = os.path.join(DATA, "sandbox", "%d.json" % jid)
        if sid and not os.path.exists(mark):
            return None
        sb = jobsbox.plan(info, ws, jid, WORK_DIR, config.drafts(), config.get().get("trash") or "_정리대기", HERE)
        if not os.path.exists(mark):
            os.makedirs(os.path.dirname(mark), exist_ok=True)
            with open(mark, "w", encoding="utf-8") as f:
                json.dump({"cwd": sb["cwd"], "at": time.time(), "app": sb.get("app"), "roots": sb["roots"]}, f, ensure_ascii=False)
            self.store.note(jid, "샌드박스 안에서 돌아요: 사본과 사진 자리 말고는 쓰지 못해요.", quiet=True)
        return sb

    # ------------------------------------------------------------ verify-1203 직접 돌려 보는 검토
    def _verifier(self, j):
        """갇힌 채 직접 돌려 볼 수 있고 이 분류에 허용된 AI 가운데 이 코드를 가장 잘 볼 (엔진, 모델). 한도가 빠듯한 AI 는 다른 AI 가 있으면 양보한다."""
        ready, _, _ = self._candidates("work", size=j.get("size"), cat=j.get("cat"))
        model = str(verify.conf().get("model") or "")   # 설정의 검토 모델은 Claude 의 것. 다른 AI 는 제 분배표를 따른다
        pairs = [(e, (model if e.type == "claude_code" else "") or m) for e, m in ready if getattr(e, "isolated_verify", False)]
        req = route.request("", role="verify", need="code", level=j.get("lvl"))
        req.update(tools=True, pace=self._pace())
        pairs, scores = harness.choose_models(pairs, req, route, self)
        ranked, _ = route.rank(pairs, req, used=self._used(), learned=self._learned(), adjustments=scores)
        return ranked[0] if ranked else (None, None)

    def _light_run(self, eng, model):
        """last-1217 가벼운 모델(능력 카드 등급 3 이하: Haiku·Flash·mini 등)이 맡은 일이면 그 모델 이름, 아니면 ""."""
        with oops.quiet():
            if int(route.card(eng, model).get("level") or 5) <= 3:
                return route.model_label(model) or str(model or "") or "가벼운 모델"
        return ""

    def _verify_setup(self, j, project=False, text="", author="", light="", block="", tag=""):
        """검토 AI 의 (샌드박스, 지시문, 말). project 면 j 는 큰 일의 검토 일. block·tag 는 완주의 확인(verify.prompt, verify.sandbox)."""
        st = self.store
        key = (st.job(j["parent"]) or j) if project else j
        xb = extbox if extbox and extbox.on() else None
        ent = st.entry(key["entry_id"]) if key.get("entry_id") else None
        check_input = dict(key, raw=self._asked(key, ent, xb, j["id"]))
        if project:
            kids = [k for k in st.children(j["parent"]) if k["kind"] != "review" and k["status"] == "done"]
            last = kids[-1] if kids else {}
            e = engines.get(last.get("engine") or "")
            pr = verify.prompt(check_input, verify.checks_for(st, DATA, key), last.get("result_text") or "", e.label if e else "다른 AI",
                               None, parent=check_input, kids=kids, work_dir=WORK_DIR)
        else:
            ws = None
            if fixws and self._ws_job(j) and os.path.isdir(fixws.work_dir(HERE, j["id"])):
                ws = fixws.work_dir(HERE, j["id"])
            pr = verify.prompt(check_input, verify.checks_for(st, DATA, j), text, author, ws, work_dir=WORK_DIR, light=light, block=block)
        sb = verify.sandbox(j["id"], key, WORK_DIR, config.drafts(), config.get().get("trash") or "_정리대기", HERE, DATA, tag=tag)
        system = verify.system(read_prompt("verify.md"), sb["cwd"], sb["shots"])
        et = (ent or {}).get("text") or ""
        if ATT_MARK in et:
            att = et[et.index(ATT_MARK):]
            pr += xb.message(j["id"], att, "검토-첨부") if xb else att
        if xb and xb.used(pr):
            pr += xb.guide()
        return sb, system, pr

    def _check_run(self, jid, j, eng, model, sb, system, prompt, shut=True, tag="", most=0):
        """검토 AI 를 그 자리(sb)에서 한 번 돌린다. 가둘 수 없는 AI(shut 이 거짓)는 읽기만 한다. → (결과, 돌려 본 것들)"""
        st = self.store
        req = Req("review", prompt, system=system, model=model, cwd=sb["cwd"] if shut else WORK_DIR, tools="full" if shut else "read",
                  timeout=verify.timeout() * (2 if most else 1), job_id=jid, plop_url=self.plop_url, data_dir=DATA, here=HERE, effort=verify.effort())
        req.job = {"title": j.get("title"), "raw": j.get("raw"), "cat": j.get("cat"), "need": j.get("need"),
                   "uses": [x for x in str(j.get("uses") or "").split(",") if x]}
        req.waited = lambda since: st.asked_secs(jid, since)
        req.nolive, req.tag, req.most = True, tag, most   # 일의 실행 자리(run/live)를 쓰지 않는다: 다시 켜질 때 일 AI 로 잘못 이어받지 않게
        if shut:
            req.sbx, req.verify = sb, True
        started, res, did, bad = time.time(), None, {}, set()
        run = eng.start(req)
        self._set_run(jid, run)
        if self._cancelled(jid):
            run.kill()
        beat = {"at": started, "end": False}
        self._idle_guard(jid, run, beat)
        for ev in run.events():
            beat["at"], beat["tool"] = time.time(), ev["t"] == "tool"
            if ev["t"] == "tool":
                did[str(ev.get("id") or len(did))] = tool_brief(ev["name"], ev.get("input"), 200) or ev["name"]
            elif ev["t"] == "tool_result" and ev.get("is_error"):
                bad.add(str(ev.get("id")))
            elif ev["t"] == "result":
                res = ev
            elif ev["t"] == "limit":
                with oops.quiet():
                    usage.note_rate_limit(st, ev["raw"], engine=eng.name)
        beat["end"] = True
        self._run_ended(jid, run)
        res = res or {"ok": False, "text": "", "usage": {}, "fail": "other"}
        if beat.get("idle"):
            res = dict(res, ok=False, fail="down", idle=True)
        u = dict(res.get("usage") or {})
        u["ok"] = bool(res.get("ok"))
        if not u.get("duration_ms"):
            u["duration_ms"] = int((time.time() - started) * 1000)
        self._save_job_run(jid, "verify", started, u, eng.name, model, res)
        if not u["ok"] and res.get("fail") == "limit" and not self._model_limit(eng, model, started, "%s %s" % (res.get("text") or "", res.get("stderr") or "")):
            self._cool(eng, res)
        return res, [x for k, x in did.items() if k not in bad]

    def _verify_round(self, jid, j, text, author, light="", by=""):
        """한 번 직접 돌려 본다. by 는 일을 한 엔진 이름(처음 볼 때만: 누가 보는지 적는다). → (판정 dict 또는 None, 못 돌렸을 때의 말)"""
        st = self.store
        ve, vm = self._verifier(dict(j, lvl="hard") if light else j)   # last-1217 가벼운 모델이 한 일은 센 모델이 마지막에 확인한다
        if not ve:
            return None, "사본에서 시험할 수 있는 AI가 없어 직접 검토를 건너뛰었어요."
        if light and ve.type == "claude_code":
            vm = verify.strong(vm)
        vm = route.apply_effort_model(ve, vm, verify.effort())
        if by:
            who = ("다른 " if by == ve.name else "") + route._ga(ve.label)
            st.note(jid, ("%s 한 일이라, 마지막으로 %s 부탁대로 됐는지·다른 데 이상은 없는지 직접 돌려 보며 확인해요." % (route._ga(light), who)) if light
                    else "%s 결과를 직접 돌려 보며 검토해요(시험·빌드·화면)." % who, quiet=True)
        sb, system, pr = self._verify_setup(j, text=text, author=author, light=light)
        res, _did = self._check_run(jid, j, ve, vm, sb, system, pr)
        if not res.get("ok"):
            return None, "직접 돌려 보는 검토가 끝까지 가지 못해(%s) 건너뛰었어요." % (res.get("fail") or "오류")
        v = verify.parse(res.get("text") or "", verify.checks_for(st, DATA, j))
        v["who"] = ("%s %s" % (ve.label, route.model_label(vm))).strip()
        return v, ""

    @staticmethod
    def _result_of(text):
        """AI 의 마지막 답에서 (요약, 파일, 적혀 있지만 찾지 못한 파일 경로). 파일은 정말 있는 것만."""
        ms = re.findall(r"^\s*요약\s*[:：]\s*(.+)$", text, re.M)
        mp = re.findall(r"^\s*파일\s*[:：]\s*(.+)$", text, re.M)
        summary, path, lost = ms[-1].strip() if ms else "", None, ""
        cand = result_path_text(mp[-1].strip()) if mp else ""
        if cand and cand != "없음":
            full = result_path_find(cand)
            if full:
                path = os.path.relpath(full, WORK_DIR) if full.startswith(WORK_DIR + os.sep) else full
            else:
                lost = mp[-1].strip()
        if not summary:
            lines = [l.strip() for l in text.splitlines() if l.strip() and not l.strip().startswith("[")]
            summary = lines[-1] if lines else "끝났어요."
        return summary, path, lost

    def _show_early(self, jid, j, text, path=None):
        """마지막 확인(직접 돌려 보기·사진 찍기)을 기다리지 않고, 나온 결과를 먼저 보여 준다.
        일은 아직 하는 중이라 끝난 것으로 세지도 알리지도 않는다. 확인까지 끝나면 마지막 보고가 이것을 덮는다."""
        conf = config.get()
        if (conf.get("result_first") is False or not (text or "").strip()
                or (conf.get("report_gate") or {}).get("off") or os.environ.get("PLOP_REPORT_GATE") == "0"):   # 보고를 두지 않는 설정이면 먼저 보일 자리가 없다
            return
        with oops.quiet():
            summary, found, _lost = self._result_of(text)
            rep = outgate.gate(text, title=j.get("title") or "", summary=summary)
            if rep.get("broken"):
                return
            put = {"summary": outgate.legacy_summary(rep), "report": json.dumps(dict(rep, early="check"), ensure_ascii=False),
                   "result_text": text[-20000:]}
            if path or found:
                put["path"] = path or found
            self.store.update_job(jid, **put)

    def _early_mark(self, jid, state):
        """먼저 보인 결과의 상태를 바꾼다: "check" 마지막으로 확인하는 중 · "fix" 찾은 것을 고치는 중 · None 이제 먼저 보인 결과가 아님."""
        with oops.quiet():
            rep = json.loads((self.store.job(jid) or {}).get("report") or "null")
            if not isinstance(rep, dict) or rep.get("early") == state:
                return
            rep.pop("early", None)
            if state:
                rep["early"] = state
            self.store.update_job(jid, report=json.dumps(rep, ensure_ascii=False))

    def _verify_job(self, jid, j, eng, result, go, light=""):
        """끝난 코드 일을 다른 대화의 AI 가 직접 돌려 보고 판정한다. 안 되는 것이 있으면 같은 대화로 고치게 하고 다시 돌려 본다.
        light: 가벼운 모델이 한 일이면 그 모델 이름 (센 모델이 마지막에 확인). → (결과, 고친 횟수)"""
        st = self.store
        text = result.get("text") or ""
        want, _why = verify.wants(j, text, st, DATA, light=bool(light))
        if not want:
            return result, 0
        st.update_job(jid, step=3, quiet=True)
        self._show_early(jid, j, text)
        author = "%s %s" % (eng.label, light) if light else eng.label
        v, why = self._verify_round(jid, j, text, author, light, by=eng.name)
        if v is None:
            st.note(jid, why, quiet=True)
            verify.record(DATA, jid, last={"at": time.time(), "skipped": why})
            return result, 0
        fixed, hist = 0, [v]
        sid = (st.job(jid) or {}).get("session_id")
        # polish-1210: 기준을 다 넘었으면 끝. 고친 횟수는 사용자가 이어 시킨 차례마다 세고, plop 이 다시 켜져도 이어 센다
        v = verify.settle(v)
        turn = st.user_turn(st.job(jid) or j)
        rec0 = verify.load(DATA, jid)
        used = int(rec0.get("fix_n") or 0) if rec0.get("fix_turn") == turn else 0
        while v.get("ok") is False and v.get("notes") and fixed + used < verify.rounds() and sid and not self._cancelled(jid):
            fixed += 1
            verify.record(DATA, jid, fix_turn=turn, fix_n=used + fixed)
            self.note_redo(jid, "fix")   # 12-03 분배표: 이 결과가 검토에서 모자랐다
            self._early_mark(jid, "fix")
            st.note(jid, "직접 돌려 본 검토(%s)에서 고칠 것을 찾아, 한 번 고치는 중이에요." % v["who"], quiet=True)
            r2, _got, _st, u2 = go(verify.FIX % (v["who"], v["notes"][:3000]), sid, "followup")
            t2 = r2.get("text") or ""
            if not u2.get("ok") or not t2.strip():
                st.note(jid, "고치던 AI 가 끝까지 가지 못해 고치기 전 결과로 마무리해요.", quiet=True)
                break
            result = dict(r2, text=t2 if re.search(r"^\s*요약\s*[:：]", t2, re.M) else (text + "\n\n" + t2).strip())
            text = result["text"]
            self._show_early(jid, j, text)
            v2, why = self._verify_round(jid, j, text, author, light)
            if v2 is None:
                st.note(jid, why, quiet=True)
                v = dict(v, ok=None)
                break
            v = verify.settle(v2)
            hist.append(v)
        if v.get("ok"):
            self.note_redo(jid, "pass")
        p, b, n = verify.count(v)
        say = "통과" if v.get("ok") else ("고칠 것이 남았어요" if v.get("ok") is False else "판정을 알 수 없어 그대로 마무리")
        st.note(jid, "직접 돌려 본 검토(%s): %s%s" % (v["who"], say,
                                                (" (기준 %d개 중 통과 %d%s%s)" % (len(v["checks"]), p, (", 안 됨 %d" % b) if b else "", (", 확인 못 함 %d" % n) if n else "")) if v.get("checks") else ""),
                quiet=True)
        verify.record(DATA, jid, last={"at": time.time(), "ok": v.get("ok"), "who": v["who"], "fixed": fixed,
                                       "checks": v.get("checks"), "shot": v.get("shot"), "notes": (v.get("notes") or "")[:1500]},
                      rounds=[{"ok": h.get("ok"), "checks": h.get("checks")} for h in hist])
        with self.lock:
            self._vstamp = getattr(self, "_vstamp", {})
            self._vstamp[jid] = verify.stamp(v, fixed)
        result = dict(result, text=(result.get("text") or "") + verify.tail(v, v["who"], fixed))
        return result, fixed

    def _verify_stamp(self, jid, summary):
        with self.lock:
            add = (getattr(self, "_vstamp", None) or {}).pop(jid, "")
        if add and add.strip(" ·") not in (summary or ""):
            return (summary or "")[:250] + add
        return summary

    def _ws_job(self, j):
        """12-03 이 일을 사본에서 고치는가: 플롭 고치기이고, 고치는 일(읽기만 하는 일·검토가 아님)이고, 설정 fix_workspace 가 켜짐."""
        return bool(fixws and fixws.on() and j and self.is_fix(j) and j.get("need") not in self.READONLY_NEEDS
                    and j.get("kind") not in ("review", "project"))

    def _clash_scope(self, j, scope):
        """줄 세우기에서 견줄 구역. 사본에서 고치는 일은 파일이 부딪치지 않으니 앱 원본 빌드(plop:app)만 남긴다."""
        if scope and self._ws_job(j):
            return tuple(z for z in scope if z == "plop:app") or None
        return scope

    def _ws(self, j):
        """이 고치기 일의 사본 경로 (없으면 지금 원본에서 뜬다). 사본을 쓰지 않는 일이면 None."""
        if not self._ws_job(j):
            return None
        try:
            return fixws.prepare(HERE, j["id"])
        except Exception as e:
            # 이미 사본을 전제로 구역 잠금을 풀었으므로 원본에서 대신 실행할 수 없다.
            self.store.note(j["id"], "사본을 만들지 못해 원본을 보호하려고 작업을 멈췄어요 (%s)." % type(e).__name__, quiet=True)
            raise

    def _code_map(self, j, ws=None):
        """새 작업·이어하기 모두 이번 차례에서 실제로 읽을 코드만 안내한다."""
        if j.get("kind") in ("review", "project"):
            return ""
        text = " ".join(str(j.get(k) or "")[:600] for k in ("followup", "title", "raw"))
        if not self.is_fix(j) and j.get("topic") not in (FIX_TOPIC, "플롭", "plop"):
            return ""
        if re.search(r"plopnext", text, re.I):
            return ""
        if j.get("need") != "code" and not re.search(
                r"고쳐|고치|수정|구현|오류|버그|문제 해결|안 보여|안 나와|개발 작업 방식|코드 구조", text):
            return ""
        try:
            import plopmap   # 내 plop 에만 있는 코드 지도(mine/)
        except ImportError:
            return ""
        try:
            return plopmap.guide(ws or HERE, text, app_src())
        except Exception as exc:
            oops.note(exc)
            return ""

    def _fix_guide(self, j):
        jid = j["id"]
        g = plopfix_guide()
        ws = self._ws(j)
        g += self._code_map(j, ws)
        if ws and app_src() and os.path.exists(APP_HOLD):
            try:
                import appcopy
                app = appcopy.stage(HERE, jid)
                if app:
                    g += ("\n[설치한 앱의 작업용 사본] 아이폰·맥 동작이나 화면에 관한 요청이면 %s 안의 Swift·Metal을 실제로 수정한다. "
                          "원본과 서명·설치는 건드리지 않는다. 웹 전용이나 조사 요청이면 앱 파일을 바꾸지 않는다. "
                          "이 사본은 설치된 버전에서 가져왔다. 바뀐 줄은 서버가 자동으로 모아 반영 대기에 넣는다. "
                          "무엇을 바꿨는지, 어디까지 시험했고 왜 아직 설치되지 않았는지 구분해 알린다." % app)
            except (OSError, ValueError) as exc:
                self.store.note(jid, "앱 수정 사본을 준비하지 못했어요. 기기에는 설치되지 않았어요. (%s)" % type(exc).__name__, quiet=True)
        if not ws:
            return g.replace("{here}", HERE).replace("{id}", str(jid))
        old = ("- 고치기 전에 바꿀 파일마다", "- 고치는 곳이 겹치지 않는 다른 plop 고치기 일")   # 사본에서는 필요 없는 예전 규칙
        g = "\n".join(l for l in g.split("\n") if not l.startswith(old))
        return g.replace("{here}", ws).replace("{id}", str(jid)) + PLOPFIX_WS.replace("{here}", ws).replace("{live}", HERE).replace("{shots}", os.path.join(WORK_DIR, config.drafts(), "플롭-%d" % jid))

    def _shot_missing(self, jid, j, ui, since):
        """plopfix-341: 화면을 고친 일인데 이번 차례에 찍은 '후' 사진이 없는가."""
        if not ui and fixws and self.is_fix(j):   # 명령으로 고친 것은 사본에서 바뀐 파일로 안다
            with suppress(OSError):
                ui = any(r.startswith("web" + os.sep) and UI_FILE.search(r) for r in fixws.changes(HERE, jid)[0])
        if not ui:
            return False
        d, head = os.path.join(WORK_DIR, config.drafts()), "플롭-%d-후" % jid
        try:
            return not any(unicodedata.normalize("NFC", e.name).startswith(head) and e.stat().st_mtime >= since - 2 for e in os.scandir(d))
        except OSError:
            return True

    FIX_RETRY = 2

    def _fix_merge(self, jid, j, text):
        """12-03 사본에서 고친 것을 원본에 합친다. 합쳤으면 결과(dict), 겹쳐서 다시 얹으러 줄에 세웠거나 실패로 끝냈으면 None."""
        st = self.store
        try:
            res = fixws.merge(HERE, jid, DATA)
        except Exception as e:
            res = {"ok": False, "files": [], "conflicts": [], "broken": ["합치기 오류 %s" % type(e).__name__], "gone": [], "py": False}
        if res["ok"]:
            if res["files"]:
                st.note(jid, "이 일의 사본에서 고친 파일 %d개를 plop 에 합쳤어요: %s" % (len(res["files"]), ", ".join(res["files"][:6])), quiet=True)
            if res.get("gone"):
                st.note(jid, "사본에서 지운 파일은 plop 원본에서 지우지 않았어요: " + ", ".join(res["gone"][:6]), quiet=True)
            if res["py"]:   # 서버 코드가 바뀌었다: 다시 켜서 넣는다 (돌던 일은 이어받으니 기다리지 않는다)
                if not self.restart_wanted:
                    self.restart_wanted, self.restart_since = jid, time.time()
                self.wake.set()
            st.set("fixws_retry:%d" % jid, 0)
            fixws.drop(HERE, jid)
            return res
        what = res["conflicts"] or res["broken"]
        n = int(st.get("fixws_retry:%d" % jid) or 0)
        if n >= self.FIX_RETRY:
            st.update_job(jid, status="failed", finished=time.time(), result_text=text[-4000:] or None, followup=None,
                          error="고친 것을 plop 에 합치지 못했어요(%s). 고친 사본은 %s 에 그대로 있어요." % (", ".join(what[:4]), fixws.work_dir(HERE, jid)))
            return None
        st.set("fixws_retry:%d" % jid, n + 1)
        ws, diff = fixws.rebase(HERE, jid)
        why = "다른 일이 같은 곳을 먼저 고쳤다" if res["conflicts"] else "합친 서버 코드에 문법 오류가 생겼다"
        st.note(jid, "%s 최신 plop 위에 다시 얹어요 (%s)." % ("다른 일이 같은 곳을 먼저 고쳐서" if res["conflicts"] else "합친 코드가 깨져서",
                                                       ", ".join(what[:4])), quiet=True)
        st.update_job(jid, status="queued", step=1, error=None, result_text=text[-4000:] or None,
                      followup=FIX_REBASE.format(why=why, files=", ".join(what[:8]), here=ws, diff=diff))
        self.wake.set()
        return None

    def wait_reasons_map(self):
        """plopfix-313: 화면·현황용 — 줄에서 기다리는 일마다 왜 기다리는지 한 줄 ({일 번호: 까닭})."""
        if self.store.get("paused") or time.time() < self.paused_until:
            why = "멈춤이 풀리면 시작"
            if not self.store.get("paused"):   # plopfix-336: 한도 때문에 쉬는 중이면 언제 풀리는지
                why = "한도가 풀리면 시작 · %s쯤" % time.strftime("%H:%M", time.localtime(self.paused_until))
            return {jid: jobctl.why(self.store.job(jid)) or why for jid in self.store.queued_ids()}
        if self.draining():
            return {jid: "고친 plop 을 다시 켠 뒤 시작" for jid in self.store.queued_ids()}
        with self.lock:
            return dict(self.wait_reasons)

    BULKY = re.compile(r"Xcode|Swift|iOS|macOS|TestFlight|App ?Store|Android|안드로이드|시뮬레이터|가상 아이폰|(아이폰|아이패드|맥|Mac|네이티브) ?앱|앱스토어|빌드|Docker|도커|\bRust\b|plop-ios", re.I)

    def _bulky(self, j):
        """앱을 지어 저장 공간을 몇 GB 씩 쓰는 일인가: 부탁의 말이나 그 프로젝트 폴더에 든 것으로 본다."""
        if j.get("kind") == "plop_delivery" or self.BULKY.search("%s\n%s\n%s" % (j.get("title") or "", j.get("raw") or "", j.get("body") or "")):
            return True
        with oops.quiet():
            import glob
            import workwhere
            d = workwhere.project_dir(j["topic"]) if j.get("topic") else None
            return bool(d) and any(glob.glob(os.path.join(glob.escape(d), a, b)) for a in ("", "*") for b in ("*.xcodeproj", "*.xcworkspace", "Package.swift", "Cargo.toml", "build.gradle*"))
        return False

    def _dispatch(self):
        # 확인 카드의 답을 기다리는 일은 자리를 차지하지 않는다 (v1.8). 다만 답이 한꺼번에 와도 넘치지 않게 전체는 두 배까지만.
        asking = self.store.waiting_ids()
        ids = self.store.queued_ids()
        if not ids:
            self.ram_hold = 0   # 기다리는 일이 없으면 램 기다림 시계도 처음부터
        else:
            self._ram()         # 램은 자물쇠 밖에서 미리 재 둔다 (아래 parallel() 은 방금 잰 값을 다시 씀)
        guard = getattr(self.store, "result_guard", None)
        hold_builds = guard and (ids or guard.hold) and guard.build_hold(self.store)
        saving = guard and guard.waiting_count
        reasons = {}
        changed = False
        try:
            patience = float(config.get().get("fix_patience_min", 15)) * 60
        except (TypeError, ValueError):
            patience = 900
        reservations = Reservations(self.passed_since, patience)
        ahead = self._council_threads()

        def mark_wait(j_id, why):
            nonlocal changed
            reasons[j_id] = why
            with self.lock:
                if self.wait_reasons.get(j_id) != why:
                    self.wait_reasons[j_id] = why
                    changed = True

        gone = [k for k in list(self.resting) if k not in ids and k not in self.active]
        if gone:   # 취소했거나 다시 시작한 일
            with self.lock:
                for k in gone:
                    self.resting.pop(k, None)
            self._save_rest()
        for jid in ids:
            with self.lock:
                n = self.parallel()
                if jid in self.active:
                    continue
                slots = Capacity.capture(self.active, asking, n)
            j = self.store.job(jid)
            if not j or j["status"] != "queued":
                continue
            if self.store.q("SELECT 1 FROM asks WHERE job_id=? AND status='pending' AND kind=? LIMIT 1", (jid, UNSURE_KIND)):   # 플롭-798: 보냈는지 모르는 전송 확인 카드에 답하기 전에는 시작하지 않음
                mark_wait(jid, "확인 못 한 전송 카드의 답을 기다리는 중")
                continue
            if saving:
                mark_wait(jid, "앞선 작업 결과를 안전하게 저장한 뒤 시작")
                continue
            held = jobctl.held(self, j)
            if held:   # 멈춰 둔 일. 저절로 풀릴 것이면 같은 스레드의 뒤 일도 이 일 다음에
                if not jobctl.yours(j):
                    reservations.reserve(jid, self._job_thread(j), None, time.time())
                mark_wait(jid, held)
                continue
            if hold_builds and (j.get("kind") == "plop_delivery" or j.get("need") == "code"
                                or (self.is_fix(j) and j.get("need") not in self.READONLY_NEEDS)):
                if guard.low or self._bulky(j):   # 12-24 글자 하나 고치는 일까지 25GB 를 기다리던 것
                    mark_wait(jid, "Mac 저장 공간이 %dGB 이상 확보되면 시작" % (25 if self._bulky(j) else 8))
                    continue
            quick = j.get("kind") == "quick"
            wait = slots.wait(quick, self.ram_last)
            if wait:
                mark_wait(jid, wait)
                continue
            if brief and brief.hold(self, j):   # brief-523 새로 만들기 일은 시작 전 브리프 카드의 답을 기다린다 (설정 brief.on, 기본 켬)
                mark_wait(jid, "시작해도 될지 답을 기다리는 중")
                continue
            if estimate and estimate.hold(self, j):   # 어림이 커서 시작 전에 묻기로 한 일은 답을 기다린다 (설정 estimate.ask, 기본은 묻지 않음)
                mark_wait(jid, "시작 확인을 기다리는 중")
                continue
            tid = self._job_thread(j)
            if ahead.get(tid, j["pos"]) < j["pos"]:
                mark_wait(jid, "같은 스레드 앞 일이 끝나면 시작")
                continue
            rest = self._rested(j) or finish.asleep(self, j)
            if rest and finish.on(j) and finish.late(self, jid):   # "7시까지"처럼 말씀하신 때가 됐다: 지금 결과로 마친다
                continue
            if rest:
                reservations.reserve(jid, tid, None, time.time())   # 같은 스레드의 뒤 일은 이 일 다음에
                mark_wait(jid, "한도가 풀리면 시작 · %s쯤" % time.strftime("%H:%M", time.localtime(rest)))
                continue
            scope = self._code_scope(j)
            scope = self._clash_scope(j, scope)   # 12-03 사본에서 고치는 일은 앱 빌드 자리만 겹치지 않게

            conflict = reservations.conflict(slots, tid, scope)
            if conflict:
                reservations.reserve(jid, tid, scope, time.time())
                mark_wait(jid, conflict)
                continue
            if j.get("kind") == "project" and not j.get("followup"):   # 프로젝트는 스스로 돌지 않는다 (미션이 돈다)
                self.store.update_job(jid, status="running", step=2, quiet=True)
                self._project_step(jid)
                continue
            if j.get("after") and not self._after_done(j):   # 먼저 끝나야 하는 미션을 기다린다
                mark_wait(jid, "먼저 할 일이 끝나면 시작")
                continue
            if j.get("kind") == "review" and not j.get("followup") and not j.get("want"):
                order, why = self._reviewers(j)
                if not order:   # 검토를 맡길 다른 큰 AI 가 없으면 검토 없이 마무리한다
                    self._skip_review(j, why)
                    continue
            # 이 일을 맡을 첫 엔진이 꽉 찼으면 이 일은 조금 기다리고 다음 일을 본다
            try:
                first = (self._choose_job(j)[0] or [(None, "")])[0][0]
            except Exception:
                first = None
            if first is not None and slots.busy.get(first.name, 0) >= self._cap(first) + (1 if quick and first.auth != "local" else 0):
                reservations.reserve(jid, tid, scope, time.time())
                if first.type == "claude_code" and self._claude_saving(first.name):
                    mark_wait(jid, "Claude 한도를 아끼려 차례 대기")
                elif first.auth == "local":
                    mark_wait(jid, "내 Mac AI 앞 일이 끝나면 시작")
                else:
                    mark_wait(jid, "%s 앞 일이 끝나면 시작" % first.label)
                continue
            changed = jid in self.wait_reasons or changed
            self.launch(jid, first.name if first else None, quick, tid, scope)
            self.ram_hold = 0
        self.passed_since = {k: v for k, v in self.passed_since.items() if k in reasons}   # 나갔거나 줄에서 빠진 일은 잊는다
        with self.lock:
            if set(self.wait_reasons) != set(reasons):
                self.wait_reasons = reasons
                changed = True
        if changed:
            self.store.changed()

    def launch(self, jid, engine=None, quick=False, thread=None, code=None):
        """줄에 선 일 하나를 바로 시작한다."""
        with self.lock:
            if jid in self.active:
                return False
            self.active[jid] = {"run": None, "cancel": False, "engine": engine, "quick": quick, "thread": thread, "code": code}
            self.wait_reasons.pop(jid, None)
        if jobctl.yours(self.store.job(jid)):   # 시작하려는 사이에 멈추기를 눌렀다
            with self.lock:
                self.active.pop(jid, None)
            return False
        self._mark_running(jid)
        if ramgate:
            self.active[jid]["ram"] = ramgate.note_start()   # 막 출발한 일이 곧 잡을 램을 다음 판정에 미리 넣는다
        threading.Thread(target=self._slot, args=(jid,), daemon=True).start()
        return True

    def _slot(self, jid):
        try:
            self._run(jid)
        except Exception as e:
            # Retry only the status write. The task may already have sent or uploaded something.
            finished = time.time()
            error = "plop 안에서 문제가 생겼어요 (%s)." % type(e).__name__
            if isinstance(e, (sqlite3.OperationalError, OSError)) and self._temporary_storage_error(e):
                error = "저장 공간이나 DB 잠금 문제로 결과를 저장하지 못했어요. 다시 시도하기 전에 처리 여부를 확인해 주세요."
            with self.lock:
                attempt = (self.active.get(jid) or {}).get("attempt")
            while True:
                try:
                    if attempt is not None:
                        item = dict(kind="failure", id=jid, started=attempt, status="running",
                                    error=error, finished=finished)
                        self.store.result_guard.save(self.store, item, lambda: self.store.update_job(
                            jid, expected_status="running", expected_started=attempt,
                            status="failed", error=error, finished=finished))
                    else:
                        self.store.update_job(jid, expected_status="running", status="failed", error=error, finished=finished)
                    break
                except (sqlite3.OperationalError, OSError) as exc:
                    if not self._temporary_storage_error(exc):
                        raise
                    time.sleep(15)
        finally:
            with self.lock:
                hold = (self.active.pop(jid, None) or {}).get("ram")
                self.wait_reasons.pop(jid, None)
            if hold is not None:
                ramgate.note_end(hold)
            self.store.cancel_asks_of(jid)
            if jid in self.amends:   # 하는 중에 뒤 요청이 이 일을 바꿨다: 바뀐 요청으로 이어서 하게 다시 줄에 세운다
                self._requeue_amended(jid, self.amends.pop(jid))
                self.switches.pop(jid, None)
                self.pauses.discard(jid)
            elif jid in self.pauses:
                self.pauses.discard(jid)
                self.switches.pop(jid, None)
                with oops.quiet():
                    jobctl.parked(self.store, jid)
            elif self.switches.pop(jid, None):   # cfgnow-1203 맡을 AI·모델·노력을 바꾸려고 멈췄다
                with oops.quiet():
                    self._requeue_switched(jid)
            # plopfix-313: 같은 스레드에서 앞 일이 끝나길 기다리던 다음 일이 있으면 앞 결과를 이어받게 연결한다
            with oops.quiet():
                done_j = self.store.job(jid)
                if done_j and not done_j.get("parent") and done_j["status"] in ("done", "failed", "canceled") and (done_j.get("summary") or done_j.get("path")):
                    tid = self._job_thread(done_j)
                    if tid:
                        nxt = self.store.q(
                            "SELECT j.id FROM thread_items i JOIN jobs j ON j.id=i.ref "
                            "WHERE i.thread=? AND i.kind='job' AND j.status='queued' AND j.id!=? ORDER BY j.pos LIMIT 1",
                            (tid, jid))
                        if nxt:
                            import carryon
                            if not self.store.get(carryon.CARRY % nxt[0]["id"]):
                                carryon.mark(self.store, nxt[0]["id"], jid)
            try:   # 미션이나 검토가 끝났으면 그 프로젝트의 다음 걸음을 정한다 (v1.11)
                pid = (self.store.job(jid) or {}).get("parent")
                if pid:
                    self._project_step(pid)
            except Exception as e:
                sys.stderr.write("[plop] project step error job=%s %s\n" % (jid, type(e).__name__))
            self.store.changed()
            threading.Timer(9, self.store.changed).start()  # 끝난 일이 jobs 에서 빠지는 것을 화면에 알림
            self.wake.set()  # 빈 자리에 다음 일을 바로 넣는다

    def cancel(self, jid):
        j = self.store.job(jid)
        if not j or j["status"] not in ("planning", "queued", "running", "failed"):
            return False
        with self.lock:
            a = self.active.get(jid)
            if a is not None:
                a["cancel"] = True
                self.pauses.discard(jid)
        if a is not None:
            self._kill(jid)
        else:
            with self.store.lock:
                current = self.store.job(jid)
                if not current or current["status"] != j["status"]:
                    return False
                self.store.update_job(jid, status="canceled", finished=time.time(), hold=None)
            if j["status"] == "planning":
                with self.lock:
                    planner = self.plan_runs.get(j["entry_id"])
                if planner is not None:
                    with oops.quiet():
                        planner.kill()
            if j.get("kind") == "project":   # 프로젝트를 그만두면 딸린 미션도 모두 그만둔다
                for k in self.store.children(jid):
                    self.cancel(k["id"])
            elif j.get("parent"):
                self._project_step(j["parent"])
        return True

    def _kill_for_restart(self):
        """12-03 plop 이 꺼질 때(launchd SIGTERM): 파일로 도는 AI 는 남겨 두어 다시 켜진 plop 이 이어받게 하고(runlive),
        이어받을 수 없는 실행(통로로 받는 대화형 엔진 등)만 끈다. 그런 것이 남으면 같은 일이 두 번 돈다."""
        self.stopping = True
        with self.lock:
            runs = [r for a in self.active.values() for r in self._runs_of(a)]
            for jid in self.active:
                with oops.quiet():
                    finish.closing(self.store, jid)
        for r in runs:
            if not getattr(r, "detached", False):
                with oops.quiet():
                    r.kill()

    def _kill(self, jid=None):
        """jid 의 실행을 멈춘다. jid 가 없으면 지금 하는 일 모두."""
        with self.lock:
            runs = [r for k, a in self.active.items() if jid is None or k == jid for r in self._runs_of(a)]
        for r in runs:
            with oops.quiet():
                r.kill()

    def _run(self, jid):
        st = self.store
        j = st.job(jid)
        with self.lock:
            if j and jid in self.active:
                self.active[jid]["attempt"] = j.get("started")
        ad = self.adopting.pop(jid, None)
        if ad:   # 12-03 다시 켜지기 전부터 돌던 AI 를 그대로 이어받는다 (같은 엔진·모델, 새로 띄우지 않음)
            self._run_one(jid, ad[0], ad[1], more=False, adopt=True)
            return
        # 부탁의 내용을 보고 가장 잘할 엔진을 맨 앞에 세운다 (하던 대화가 있으면 그 대화를 가진 엔진, 사람이 골랐으면 그 엔진)
        cands, ch, pick = self._choose_job(j)
        if not cands:
            why = self._missing_text(ch, self._job_req(j))
            st.update_job(jid, status="failed", error=why, finished=time.time())
            if why == NO_AI:   # firstuse-1222: 대화에는 "일로 맡겼어요"만 남아, 처음 쓰는 사람은 일이 안 되는 까닭을 볼 곳이 없었다
                st.set_talk(st.add_talk("hub", why), why, done=True, failed=True)
            return
        cands, pick = self._limit_plan(jid, j, cands, pick)
        before = None
        for n, (eng, model) in enumerate(cands):
            if before is not None:  # 앞의 AI 가 못 해서 넘겨받음
                with self.lock:
                    fail = (self.active.get(jid) or {}).get("fail") or "멈춰서"
                pick = route.fixed(eng, "handoff", extra="%s %s" % (route._ga(before.label), fail))
            if pick:
                with oops.quiet():   # 1.16.3 쓸 모델과 노력도 함께 (plopfix-317: 직접 지정한 노력 반영)
                    cur_j = st.job(jid)
                    cur_req = self._job_req(cur_j)
                    pick = route.detail(pick, eng, model, cur_req.get("level"),
                                        "work" if (cur_j.get("kind") != "review" or cur_j.get("effort")) else "review",
                                        effort_override=(cur_j or {}).get("effort") or "", req=cur_req)
                prev = j.get("pick") or {}
                if str(pick.get("by") or "") in self.FELL_BY or (pick.get("by") == "resume" and pick.get("engine") == prev.get("engine")
                                                                  and (prev.get("fell") or str(prev.get("by") or "") in self.FELL_BY)):
                    pick["fell"] = True   # cardinfo-1210 넘겨받은 AI 라는 표시를 이어 하기에도 남긴다
                st.update_job(jid, quiet=True, pick=pick)
            if n == 0 and estimate:   # cardinfo-1210 실제로 맡을 AI 기준으로 어림을 다시 적는다
                estimate.refresh(self, jid)
            out = self._run_one(jid, eng, model, more=n + 1 < len(cands), before=before)
            if out not in ("next", "next_model"):
                return
            current = st.job(jid)
            if not current or self._cancelled(jid) or current.get("status") == "canceled":
                return
            fresh, chain, _ = self._choose_job(current)
            self._handoff_order(cands, n, fresh, out == "next_model")
            if len(cands) == n + 1:
                until = min((self.cool.get(e.name, 0) for e, _ in chain if e.available() and self.cool.get(e.name, 0) > time.time()), default=0)
                if until:   # 이어 할 AI 가 모두 쉬는 중이면 버리지 않고 먼저 풀리는 때에 잇는다 (12-22 "쓸 수 있는 AI 를 찾지 못했어요"로 멈춘 일)
                    st.note(jid, self._rest_line(eng, {}, [e.name for e, _ in chain if e.available()], until), quiet=True)
                    st.update_job(jid, status="queued", step=1, error=None)
                    self._rest(jid, until)
                    return
                st.update_job(jid, status="failed", error="%s 끝내지 못했고, 이어서 할 수 있는 다른 AI 가 없어요." % route._ga(eng.label), finished=time.time())
                return
            before = eng

    def _limit_plan(self, jid, j, cands, pick):
        """plopfix-336: 시작하기 전에 한도를 본다. → (맡을 차례, 고른 까닭)
        한도가 넉넉했다면 맡았을 AI 를 적어 두고(끝난 뒤 다른 AI 가 대신 했으면 재작업 목록에 올릴지 볼 때 쓴다),
        맡을 AI 의 남은 한도로는 끝까지 못 할 것 같으면 주의를 남기고 끝까지 할 수 있는 다음 AI 를 앞에 세운다.
        하던 대화를 잇는 일은 그 대화를 가진 AI 가 그대로 한다."""
        if not limitwatch:
            return cands, pick
        try:
            ideal = (self._choose_job(j, free=True)[0] or [None])[0]
            with self.lock:
                if jid in self.active:
                    self.active[jid]["ideal"] = ideal
            first = cands[0][0]
            why = "" if (j["followup"] and j["session_id"]) else limitwatch.short(self.store, j, first)
            if not why:
                return cands, pick
            alt = None if (pick or {}).get("by") == "link" else next(   # 캘린더·메일처럼 연결을 가진 AI 가 맡아야 하는 일은 넘기지 않고 주의만
                (c for c in cands[1:] if c[0].name != first.name and not limitwatch.short(self.store, j, c[0])), None)
            if not alt:
                self.store.note(jid, "주의: %s %s 끝까지 못 할 수 있어요. 한도에 닿으면 멈췄다가 풀리면 스스로 이어서 해요." % (first.label, why))
                return cands, pick
            self.store.note(jid, "주의: %s %s 끝까지 못 할 것 같아서 %s 맡겼어요." % (first.label, why, route._eul(alt[0].label)))
            return [alt] + [c for c in cands if c is not alt], route.fixed(alt[0], "short", extra=first.label)
        except Exception:
            return cands, pick

    @staticmethod
    def _idle_min():
        try:
            return max(3, int(config.get().get("idle_min") or 15))
        except (TypeError, ValueError):
            return 15

    def _idle_guard(self, jid, run, beat, soon=0):
        """1.16.5 엔진이 결과 줄 없이 멈추면(2026-12-01 일 287 Gemini 검토가 13:05 부터 소식 없이 'running' 으로 남음) 알아채 끊는다.
        새 줄이 idle_min 분(설정, 기본 15) 동안 없고, 이 일의 확인 카드도 기다리는 중이 아닐 때만. 카드 답을 기다리는 동안은 끊지 않는다.
        soon(초)이 있으면 명령이 도는 중이 아닐 때는 그만큼만 기다린다 (플롭-363 넘길 AI 가 있는 Gemini 등)."""
        limit = float(os.environ.get("PLOP_IDLE_SEC") or self._idle_min() * 60)   # PLOP_IDLE_SEC 는 시험용

        def watch():
            while not beat["end"]:
                time.sleep(min(10, min(limit, soon or limit) / 4))
                wait = min(limit, soon) if soon and not beat.get("tool") else limit
                if beat["end"] or time.time() - beat["at"] < wait:
                    continue
                with oops.quiet():
                    if self.store.q("SELECT 1 FROM asks WHERE job_id=? AND status='pending' AND IFNULL(kind,'')!='고르기' LIMIT 1", (jid,)):   # choice-1210
                        beat["at"] = time.time()   # 사람 답을 기다리는 시간은 멈춤이 아니다
                        continue
                beat["idle"] = True
                with oops.quiet():
                    self.store.note(jid, "%d분 동안 소식이 없어 실행을 끊었어요." % max(1, wait // 60), quiet=True)
                run.kill()
                return
        threading.Thread(target=watch, daemon=True).start()

    def _handoff_write(self, jid, j, eng, model, result, began, fail=None):
        """handoff-1203 끊긴 차례를 넘김 파일에 적는다. 실패해도 일은 막지 않는다."""
        if handoff is None:
            return None
        try:
            r = result or {}
            f = fail or r.get("fail") or "other"
            if r.get("subtype") in ("empty", "no_result") or (r.get("mute") and f == "down"):
                f = "empty"
            if r.get("orphan"):
                f = "orphan"
            if r.get("subtype") == "billing":   # credit-1210
                f = "billing"
            cur = self.store.job(jid) or j or {}
            with oops.quiet():   # a4-1210: 사람이 이미 답한 확인 카드를 넘김 파일의 '이미 정한 것' 칸에
                cur = dict(cur, _decided=[dict(x) for x in self.store.q(
                    "SELECT title, what, status, note FROM asks WHERE job_id=? AND status IN ('allowed','denied','answered') ORDER BY id DESC LIMIT 8", (jid,))])
            ws = None
            with oops.quiet():
                ws = self._ws(cur)
            t_rows = []
            with oops.quiet():   # plopfix-659: out.jsonl 이 없는 엔진(Gemini ACP 등)도 넘김 파일에 도구 호출 이력을 남긴다
                t_rows = self.store.tool_calls(jid, limit=100)
            n, path = handoff.write(DATA, jid, cur, eng.label, model, f, err=(r.get("stderr") or r.get("subtype") or ""),
                                    started=began, work_dir=WORK_DIR, ws_dir=ws, tail_text=r.get("text") or "",
                                    sid=None if f in ("limit", "billing") else cur.get("session_id"),
                                    tool_rows=t_rows)   # 한도는 풀린 뒤 같은 모델이면 이어도 된다
            self.store.update_job(jid, quiet=True, handoff=json.dumps(handoff.card(DATA, jid), ensure_ascii=False))
            self.store.note(jid, "다음 AI 가 이어받을 수 있게 넘김 파일을 남겼어요 (차례 %d)." % n, quiet=True)
            return path
        except Exception as e:
            sys.stderr.write("[plop] handoff write error job=%s %s\n" % (jid, type(e).__name__))
            return None

    def _save_job_run(self, jid, kind, started, usage, engine, model, result):
        """이미 끝난 엔진은 반복하지 않고 그 실행의 기록만 다시 저장한다."""
        st = self.store
        with self.lock:
            attempt = (self.active.get(jid) or {}).get("attempt")
        if attempt is None:
            attempt = (st.job(jid) or {}).get("started")
        run = dict(kind=kind, started=started, u=usage, engine=engine, model=model)
        item = dict(kind="usage", id=jid, status="running", started=attempt,
                    run=run, output=(result.get("text") or "")[-20000:])
        st.result_guard.save(st, item, lambda: st.add_run(jid, **run))

    def _run_one(self, jid, eng, model, more, before=None, adopt=False, _core=False):
        """엔진 하나로 일을 해 본다. 다음 엔진에게 넘겨야 하면 "next" 를 돌려준다."""
        reg = getattr(self, "hooks", None)
        if not _core:
            chosen = workfolders.for_job(self.store, self.store.job(jid))
            if not workfolders.still_here(chosen):
                self.store.update_job(jid, status="failed", error="작업 폴더가 이동했거나 바뀌었어요. ‘폴더 찾기’에서 다시 골라 주세요.", finished=time.time())
                return
        if not _core and reg and reg["_run_one"]["around"]:   # c2-1210 조각들(이어 하기·올리기·덮어쓰기 지킴·각자 자리)을 지나 본래 일로
            return hooks.run_around(reg, "_run_one", lambda *a, **k: self._run_one(*a, _core=True, **k),
                                    jid, eng, model, more, before=before, adopt=adopt)
        st = self.store
        j = st.job(jid)
        plan = j["plan"] or rules.default_plan()
        if j.get("followup") and plan and all(p.get("s") == "d" for p in plan):
            plan = st.append_followup_plan(j, text=j["followup"], who=eng.label)
        resume = bool(j["followup"] and j["session_id"]) and (j.get("engine") or "claude") == eng.name and not before
        folds = getattr(eng, "folds", False)
        if resume and handoff is not None and (handoff.dead_session(DATA, jid, j["session_id"])
                                               or (not folds and j.get("model") and model and str(j.get("model")).lower() != str(model).lower())):
            resume = False   # handoff-1203 끊긴 세션이거나 모델이 바뀌었으면 잇지 않고 넘김 파일과 함께 새 세션으로
        full = finish.on(j) and route.finishes(model)   # 완주
        if finish.on(j) and not full:
            st.note(jid, "지금 완주를 맡을 만큼 센 AI 가 없어서 보통 일로 해요.", quiet=True)
        kept, early = "", None
        if not adopt and not full and j.get("report"):
            with oops.quiet():
                early = (json.loads(j["report"]) or {}).get("early")
            if early:
                if early == "again" and not before and j.get("session_id") and (j.get("engine") or "claude") == eng.name:
                    kept = j.get("result_text") or ""
                self._early_mark(jid, "check" if kept else None)
        fresh = False
        if resume and not kept and not folds and j.get("kind") != "review" and self._baton_split(jid):
            resume, fresh = False, True   # 플롭-480 3단계 이어서 시키기가 길게 쌓였으면 앞 대화 대신 바통 한 장으로 새로 시작
        base = self._active_plan_base(plan)
        prev = [dict(p, s="d") for p in plan[:base]]
        active = [dict(p) for p in plan[base:]]
        if not resume:
            active = [dict(p, s="w") for p in active]
        step_pick = dict(j.get("pick") or {})
        if not step_pick or step_pick.get("engine") != eng.name or (model and step_pick.get("model") != model):
            try:
                step_req = self._job_req(j)
                step_pick = route.detail({"engine": eng.name, "label": eng.label}, eng, model, step_req.get("level"),
                                         "work" if (j.get("kind") != "review" or j.get("effort")) else "review",
                                         effort_override=j.get("effort") or "", req=step_req)
            except Exception:
                step_pick = {"engine": eng.name, "label": eng.label}
        active = [self._stamp_step_meta(p, step_pick) for p in active]
        now_step = time.time()
        if active and not any(p.get("s") == "c" for p in active):
            nxt = next((i for i, p in enumerate(active) if p.get("s") != "d"), 0)
            active[nxt]["s"] = "c"
        for p in active:
            if p.get("s") == "c":
                if not p.get("started"):
                    p["started"] = now_step
                p.pop("failed_at", None)
                p.pop("fail_reason", None)
        plan = prev + active
        attempt = j.get("started") if adopt else time.time()
        if adopt:   # 이어받는 일은 시작 시각을 그대로 둔다
            st.update_job(jid, status="running", step=2, plan=plan, error=None, engine=eng.name, model=model or None)
        else:
            st.update_job(jid, status="running", step=2, plan=plan, started=attempt, error=None, engine=eng.name, model=model or None)
        with self.lock:
            if jid in self.active:
                self.active[jid]["engine"] = eng.name
                self.active[jid]["attempt"] = attempt

        os.makedirs(os.path.join(DATA, "run"), exist_ok=True)
        plan_lines = "\n".join("  %d. %s" % (n + 1, p["t"]) for n, p in enumerate(active))
        review = j.get("kind") == "review"
        quick = j.get("kind") == "quick"   # 가벼운 부탁: 가볍게 시작하고 답을 대화 말풍선에 적는다 (v1.12)
        if quick and j.get("talk_id"):   # 모델은 1.11.5 의 등급 고르기를 따른다 (쉬운 일 = Sonnet)
            st.set_talk_engine(j["talk_id"], eng.name, (j.get("pick") or {}).get("why"))
        sys_raw = read_prompt("review.md" if review else ("quick.md" if quick else "work.md"))
        if not review and not quick:   # lean-1218 일에 맞는 안내 덩이만 끝에 붙이고, 나머지는 필요할 때 읽을 파일로
            with oops.quiet():
                import leanprompt
                sys_raw = leanprompt.split(sys_raw, j, DATA, plain=full)
            sys_raw += model_note(eng, model)
        # 플롭-522 일 번호·단계 목록은 지시문(시스템) 대신 첫 일 글 맨 앞에 둔다. 지시문이 일마다 같아야 새 일이 앞 일의 캐시를 읽는다
        # (지시문 끝으로만 옮기면 효과 없음, 첫 일 글로 옮기면 새로 쓰기 35.0k → 22.2k 로 잼). work.md 에 {plan} 이 남아 있으면 예전처럼.
        job_head = "" if (review or quick or "{plan}" in sys_raw) else self.JOB_HEAD % (jid, jid, plan_lines)
        system = sys_raw.replace("{cat}", j["cat"] or config.get().get("default_cat") or "작업실").replace("{id}", str(jid)).replace("{plan}", plan_lines)
        if not review and not quick:   # vault-1210 키 보관소에서 빌려 쓸 수 있는 키 안내(있을 때만)
            with oops.quiet():
                import keylend
                system += keylend.prompt_line()
        with oops.quiet():   # v1.13 바깥 연결: 캘린더·메일·드라이브 일이면 지킬 것을 덧붙인다
            hit = None if review else connectors.for_job(j)
            if hit and connectors.paused(hit["kind"]):
                system += "\n\n- 사용자가 %s 연결을 꺼 두었다. 이 연결을 사용하는 작업은 멈추고 설정에서 다시 켤 수 있다고 알린다." % connectors.KINDS[hit["kind"]]["label"]
            elif hit and (connectors.is_transfer(hit) or eng.name in connectors.engines_for(hit["kind"])):
                system += "\n\n" + connectors.guide(hit["kind"], hit["act"])
        xb = extbox if extbox and extbox.on(eng) else None
        follow_in = xb.message(jid, j["followup"], "이어서") if xb else j["followup"]
        ent = st.entry(j["entry_id"]) if j.get("entry_id") else None
        raw_in, body_in = j["raw"], j["body"]
        if not resume and not review:
            raw_in = self._asked(j, None if j.get("parent") else ent, xb)
            body_in = xb.message(jid, body_in, "정리한-지시") if xb else body_in
        if resume:
            prompt = "[이어서 시키는 말]\n" + follow_in
            ws = self._ws(j)
            if not review:
                prompt += self._code_map(j, ws)
            if ws:   # 12-03 고치기 일의 사본 자리를 다시 알려 준다 (예전 일을 이어 하면 새로 뜬 사본일 수 있다)
                prompt += ("\n\n[플롭 고치기 사본] 이번에 고칠 곳은 이 일의 사본 %s 이다. plop 원본(%s)은 직접 고치지 않는다. "
                           "반영할 때 plop 이 바뀐 줄만 원본에 합친다." % (ws, HERE))
            if len(active) >= 2:
                prompt += "\n\n진행 표시 (이어하기 단계 목록이 이것을 보고 바뀐다)\n- 아래 이어하기 단계 가운데 N번째를 시작할 때, 그 줄만 따로 `[단계 N]` 이라고 출력한다.\n" + plan_lines
            elif self._fu_needs_plan(active):
                prompt += self.FU_PLAN_ASK
            if job_head:   # 플롭-522 바꾸기 전에 시작한 일을 이어 해도 번호를 안다
                prompt += "\n\n(이 일의 번호는 %d 이다. 지시문의 `플롭-(일 번호)` 자리에는 `플롭-%d` 를 쓴다.)" % (jid, jid)
        elif review:
            prompt = self._review_prompt(j, xb)
            if before:
                prompt += "\n\n(앞서 %s 이(가) 검토하다가 멈췄다. 처음부터 다시 본다.)" % before.label
        else:
            if j.get("parent"):   # 미션은 나눠 받은 몫(body)이 기준이다
                prompt = "[맡은 일] %s\n\n[자세한 지시]\n%s\n\n[사용자가 쓴 원문]\n%s" % (j["title"], body_in or raw_in, raw_in)
            else:   # 1.16.6 사용자의 원문이 기준이다. 나누기 AI 가 정리한 지시는 참고로만 (붙은 것을 못 본 짐작이 일을 끌고 가지 않게)
                prompt = "[맡은 일] %s\n\n[사용자가 쓴 원문 - 이것이 기준이다]\n%s" % (j["title"], raw_in)
                if (j["body"] or "").strip() and " ".join((j["body"] or "").split()) != " ".join((j["raw"] or "").split()):
                    prompt += ("\n\n[plop 이 정리한 지시 - 참고용]\n%s\n(원문과 앞 대화를 읽고 정리한 것이고 붙은 것은 보지 못했다. 원문·붙은 것과 어긋나면 원문 쪽을 따른다. "
                               "되묻거나 확인받으라는 말이 들어 있어도 묻지 않고, 가장 그럴듯한 뜻으로 끝까지 한다.)" % body_in)
            prompt = job_head + prompt   # 플롭-522 일 번호·단계 목록 (미션도 같게)
            if j["followup"]:  # 하던 대화를 이을 수 없을 때(다른 엔진이 맡음)는 일 전체와 함께 넘긴다
                prompt += "\n\n[이어서 시키는 말]\n" + follow_in
                if self._fu_needs_plan(active):
                    prompt += self.FU_PLAN_ASK
                if j.get("result_text"):
                    prompt += "\n\n[앞서 나온 결과의 끝부분]\n" + j["result_text"][-3000:]
            et = (ent or {}).get("text") or ""
            if ATT_MARK in et:  # 사진·음성 첨부 (server.save_files 가 붙인 것)
                att = et[et.index(ATT_MARK):]
                if xb:   # 플롭-480 길거나 글 든 첨부가 많으면 목차로
                    with oops.quiet():
                        att = xb.attach(att, jid)
                prompt += att
            if (ent or {}).get("src") == "room":
                import room_work
                prompt += room_work.prior(st, j)
            else:
                prompt += self._talk_context(j, ent)
            if before:
                prompt += "\n\n(앞서 %s 이(가) 이 일을 하다가 멈췄다. 이미 만들어 둔 파일이 있으면 확인하고 이어서 한다.)" % before.label
            if j.get("parent"):
                prompt += self._mission_text(j, xb)
            if self.is_fix(j):
                prompt += self._fix_guide(j)
            else:
                prompt += self._code_map(j)
            if verify is not None and not full:   # verify-1203 통과 기준을 일 AI 에게도 (끝내기 전에 스스로 확인)
                with oops.quiet():
                    prompt += verify.work_note(verify.checks_for(st, DATA, j))
            prompt = hooks.run_post(self.hooks, "first_note", prompt, j)   # 첫 글 끝에 덧붙이는 자리(관리자 조각 evolve)
        if not review and self._ws_job(j):
            import fixrelease
            prompt += fixrelease.GUIDE
        if fresh:   # 플롭-480 3단계 바통 받고 새로 시작
            with oops.quiet():
                prompt = handoff.baton_preface(DATA, jid) + prompt
                st.note(jid, "이어서 시킨 말이 길게 쌓여서, 앞 대화 대신 바통 한 장만 들고 새로 시작해요.", quiet=True)
        if not review and handoff is not None and handoff.pending(DATA, jid):   # handoff-1203 넘겨받은 일
            with oops.quiet():
                prev = handoff.meta(DATA, jid)
                if resume:   # 같은 AI·같은 모델이 한도가 풀린 뒤 하던 대화를 잇는다
                    handoff.taken(DATA, jid, eng.label)
                    st.note(jid, "%s 하던 대화를 그대로 이어 해요." % route._ga(eng.label), quiet=True)
                else:
                    prompt = handoff.preface(DATA, jid) + prompt
                    same = prev.get("from") == eng.label
                    handoff.taken(DATA, jid, eng.label + ((" " + str(model).capitalize()) if model and same else ""))
                    st.note(jid, handoff.say(prev.get("fail"), same, bool(prev.get("model") and prev.get("model") != model)), quiet=True)
                st.update_job(jid, quiet=True, handoff=json.dumps(handoff.card(DATA, jid), ensure_ascii=False))
        if not review:
            prompt += aboutme.context(st, j["raw"], "work", learn=False, project=j.get("topic"))   # 기억해 둔 것 + 프로젝트 기억 한 장(memsheet-1210)
            with oops.quiet():   # lines2-1211(212) 줄 메모
                import lineopt as _lineopt
                prompt += _lineopt.job_note(st, jid)
            with oops.quiet():   # memsheet-1210 켜 둔 도구(내 기능의 도구)
                import addons as _addons
                prompt += _addons.tools_note(st, "%s\n%s" % (j.get("raw") or "", j.get("title") or ""))
            with oops.quiet():   # bundle-1210 꾸러미: 아직 안 받은 도구 안내, Claude 밖 AI 에겐 고른 스킬의 쓰는 법 파일
                import kit as _kit
                prompt += _kit.notes(j, "%s\n%s" % (j.get("raw") or "", j.get("title") or ""), getattr(eng, "type", ""))
            if linkmemo:
                with oops.quiet():
                    prompt += linkmemo.context(st, "%s\n%s" % (j.get("raw") or "", j.get("body") or ""))   # 저장해 둔 링크·메모 중 관련 항목
            if not resume:
                dn = dropin.notes(self, j, eng, model)   # 영상을 못 보는 AI 가 맡았으면 볼 수 있는 AI 가 먼저 보고 적은 것
                if xb:   # 플롭-480 긴 영상 내용·웹 미리 읽기는 자료함에, 목차만
                    with oops.quiet():
                        dn = xb.section(jid, "영상과-링크", dn)
                prompt += dn
            prompt += self._others_text(jid)
        if xb and xb.used(prompt):
            prompt += xb.guide()
            st.note(jid, "긴 자료를 바깥 자료함에 두고 목차만 먼저 넘겼어요.", quiet=True)
        limit = timeout("quick" if quick else "work") * (4 if full else 1)
        try:   # v1.15.1 일의 난이도에 맞춘 노력 (Claude --effort). plopfix-317: 사용자가 직접 지정한 노력이 앞선다
            effort = self._job_effort(j, eng, model)
        except Exception:
            effort = ""
        vsb = None
        if review and verify is not None:   # verify-1203 큰 일의 검토도 코드 일이면 직접 돌려 본다
            try:
                if verify.project_mode(j, st, DATA, eng):
                    vsb, system, prompt = self._verify_setup(j, project=True)
                    st.note(jid, "%s 결과를 직접 돌려 보며 검토해요(시험·빌드·화면)." % route._ga(eng.label), quiet=True)
            except Exception:
                vsb = None
        slog = open(os.path.join(DATA, "run", "stream-%d.log" % jid), "a", encoding="utf-8")  # 줄의 종류만 기록(내용 제외)
        seen = {"tcc": False, "ui": False}
        began = time.time()

        location = workfolders.for_job(st, j) if not review and not self.is_fix(j) else None
        if not review and not self.is_fix(j):
            system += workfolders.note(workfolders.of_job(st, j))

        def go(prompt, sid, kind, hard="", plain=False):
            """엔진을 한 번 돌리고 (결과, 끝 줄을 받았는가, 시작 시각, 쓴 양) 을 돌려준다. hard: 이번만 쓸 노력. plain: 끝맺는 꼴 없이 묻는다(완주의 중간 차례)."""
            started = time.time()
            req = Req("review" if review else "work", prompt, system=system, model=model, cwd=WORK_DIR, resume=sid,
                      tools=("full" if vsb else ("read" if review else "full")), timeout=limit, job_id=jid, plop_url=self.plop_url, data_dir=DATA, here=HERE, light=quick,
                      effort=hard or effort)
            req.plain = plain
            req.job = {"title": j.get("title"), "raw": j.get("raw"), "followup": j.get("followup"), "cat": j.get("cat"), "need": j.get("need"),
                       "uses": [u for u in str(j.get("uses") or "").split(",") if u]}   # harness-1203 엔진이 켤 플러그인을 고를 때 본다
            req.waited = lambda since: st.asked_secs(jid, since)
            if not review and not vsb:
                req.job["job_id"] = jid   # plop 도구(메일·Mac 조작·하위 일)를 붙일 일 번호. "id" 로 두면 kit 이 Super 의 막기 규칙까지 푼다
            if vsb:   # verify-1203 직접 돌려 보는 검토: 자기 상자에서, 샌드박스 안, 결과는 고치지 못하게
                req.cwd, req.sbx, req.verify = vsb["cwd"], vsb, True
            sb = self._sandbox(j, eng, sid, review, req.job)   # sandbox-1203 고치기 일은 사본을 작업 폴더로, 샌드박스 안에서
            if sb:
                req.cwd, req.sbx = sb["cwd"], sb
            elif location and not vsb:
                req.cwd = workfolders.start_folder(location, WORK_DIR, jid)
            if permmode.of_job(jid, j)[0] == "read":
                req.tools = "read"
            elif req.tools == "full" and not sb and not review:
                import superpower
                req.system += superpower.job_note(jid)
            if location and not workfolders.still_here(location):
                raise RuntimeError("작업 폴더가 바뀌었어요. 폴더 찾기에서 다시 선택해 주세요.")
            run = eng.start(req)
            run_model = getattr(req, "launch_model", None) or model
            codex = getattr(eng, "type", "") == "codex"
            run_sid = sid
            model_since = j.get("started") if adopt else started
            reported_model, check_at = None, 0
            self._set_run(jid, run)
            if self._cancelled(jid):  # 켜지는 사이에 그만두라는 말이 왔다
                run.kill()
            result, gemini = None, 0
            open_tools, open_stack = {}, []
            acted, last = False, ""
            beat = {"at": time.time(), "idle": False, "end": False, "tool": False}
            self._idle_guard(jid, run, beat, soon=MUTE_SEC if more and eng.nudge else 0)
            circle = finish.Circle() if plain else None
            for ev in run.events():
                beat["at"] = time.time()
                t = ev["t"]
                acted = acted or t in ("tool", "tool_result", "text", "delta")
                if circle and circle.see(ev):   # 같은 명령을 같은 결과로 되풀이한다
                    run.kill()
                if codex and t == "model":
                    reported_model = ev["model"]
                    if reported_model != run_model:
                        run_model = reported_model
                        self._record_codex_model(jid, eng.name, run_model)
                elif codex and run_sid and not reported_model and t != "session" and beat["at"] >= check_at:
                    check_at = beat["at"] + 2
                    actual = codex_display.session_model(run_sid, fresh=True, started=model_since)
                    if actual and actual != run_model:
                        run_model = actual
                        self._record_codex_model(jid, eng.name, actual)
                if t in ("tool", "tool_result", "text", "delta"):
                    beat["tool"] = t == "tool"
                if t == "log":
                    with oops.quiet():
                        slog.write(ev["line"] + "\n")
                        slog.flush()
                elif t == "session":
                    run_sid = ev["id"]
                    if codex:
                        check_at = beat["at"] + 2
                        run_model = reported_model or codex_display.session_model(run_sid, fresh=True, started=model_since) or run_model
                        self._record_codex_model(jid, eng.name, run_model, run_sid)
                    else:
                        st.update_job(jid, session_id=run_sid, quiet=True)
                elif t == "limit":
                    usage.note_rate_limit(st, ev["raw"], engine=eng.name)
                    st.changed()
                elif t == "text":
                    self._markers(jid, ev["text"])
                    last = ev["text"] if ev["text"].strip() else last
                elif t == "tool":
                    if "gemini" in ev["name"].lower():
                        gemini += 1
                    seen["ui"] = seen["ui"] or edits_ui(ev["name"], ev.get("input"))
                    with oops.quiet():   # plopfix-659: 모든 엔진 공통 도구 호출 로그(비밀값 가림 포함)
                        cid = str(ev.get("id") or "")
                        rid = st.start_tool_call(jid, engine=eng.name, model=run_model, tool=ev.get("name") or "",
                                                 tool_input=ev.get("input"), call_id=cid)
                        if cid:
                            open_tools[cid] = rid
                        open_stack.append(rid)
                    with oops.quiet():
                        chromegate.called(jid, str(ev.get("id") or ""), ev["name"], ev.get("input"))
                elif t == "tool_result":
                    with oops.quiet():   # 문은 AI 의 말이 아니라 여기서 받은 이름으로 무엇을 누르는지 안다
                        chromegate.result(jid, str(ev.get("id") or ""), ev.get("text"), bool(ev.get("is_error")))
                    with oops.quiet():   # plopfix-659: 도구 호출 결과·성공 여부·소요 시간 기록
                        cid = str(ev.get("id") or "")
                        rid = open_tools.pop(cid, None) if cid else None
                        if rid is not None:
                            with suppress(ValueError):
                                open_stack.remove(rid)
                        elif open_stack:
                            rid = open_stack.pop()
                        st.finish_tool_call(row_id=rid, job_id=jid, call_id=cid,
                                            ok=not bool(ev.get("is_error")), result=ev.get("text") or "")
                    if not seen["tcc"] and TCC_PAT.search(ev["text"] or ""):
                        seen["tcc"] = True   # macallow-1211-cards 짐작 카드는 내지 않는다(진짜 창은 mac-screen 이 알림·Super 면 누름). 기록만
                        with oops.quiet():
                            slog.write("tcc-hint macOS 가 막았다는 글이 도구 결과에 보임\n")
                elif t == "result":
                    result = ev
            if open_tools or open_stack:
                with oops.quiet():
                    st.close_open_tool_calls(jid)
            beat["end"] = True
            self._run_ended(jid, run)
            got = result is not None
            result = result or {"ok": False, "text": "", "usage": {}, "fail": "other", "stderr": ""}
            if circle and circle.hit:
                result = dict(result, ok=False, fail="down", circle=circle.hit)
            if beat["idle"]:   # 1.16.5 소식 없이 멈춘 엔진: 다른 AI 에게 넘기거나(있으면) 멈춤으로 알린다
                result = dict(result, ok=False, fail="down", idle=True)
            if not result.get("ok") and result.get("fail") not in ("limit", "login") and not self._cancelled(jid) and _offline(eng):
                result = dict(result, fail="down", offline=True, idle=False, mute=False)   # 다른 AI 에게 넘겨도 닿지 못한다. 연결되면 하던 데서 이어 한다
            result = dict(result, text=outgate.plain_ends(result.get("text")), last=outgate.plain_ends(last))      # last: 하면서 한 말을 뺀 마지막 말
            u = talkctx.own_usage(st, run_sid or sid, result.get("usage"), bool(sid))   # 이어 한 일의 값은 처음부터 더한 값으로 온다: 이번 몫만 적는다
            u["gemini"] = gemini
            u["ok"] = bool(result.get("ok"))
            if not got or not u.get("duration_ms"):
                u["duration_ms"] = int((time.time() - started) * 1000)
            if codex:
                actual = reported_model or codex_display.session_model(run_sid, fresh=True, started=model_since) or run_model
                if actual and actual != run_model:
                    self._record_codex_model(jid, eng.name, actual)
                run_model = actual
            result = dict(result, acted=bool(acted or result.get("acted")))
            self._save_job_run(jid, kind, started, u, eng.name, run_model, result)
            return result, got, started, u

        if full:
            ended, out = finish.drive(self, jid, eng, model, more, go, prompt, resume, adopt, began)
            if not ended:
                slog.close()
                return out
            result, got, started, u = out
        elif kept:
            st.note(jid, "나와 있던 결과는 그대로 두고, 마지막 확인부터 이어서 해요.", quiet=True)
            result, got, started, u = {"ok": True, "text": kept, "usage": {}}, True, time.time(), {"ok": True}
            began = j.get("started") or began
        else:
            result, got, started, u = go(prompt, j["session_id"] if resume else None, "followup" if resume else "work")
        # 끝맺는 말(요약:) 없이 멈춘 엔진에게는 같은 대화에서 한 번만 더 묻는다. (Claude Code 는 예전 그대로 두고 묻지 않는다)
        latest = st.job(jid) or {}
        if latest.get("started") != attempt or latest.get("status") != "running":
            return
        sid = latest.get("session_id")
        if (u["ok"] and not quick and not full and getattr(eng, "nudge", True) and sid and not self._cancelled(jid)
                and not re.search(r"^\s*요약\s*[:：]", result.get("text") or "", re.M)):
            st.note(jid, "%s 이(가) 끝맺는 말 없이 멈춰서 한 번 더 물었어요." % eng.label, quiet=True)
            r2, got2, _, u2 = go("방금 멈췄다. 맡은 일이 아직 남았으면 끝까지 하고, 다 했으면 지시문에 적힌 끝맺는 형식(요약: / 파일:)으로 답을 마쳐라. "
                                 "하지 못한 것이 있으면 무엇을 왜 못 했는지 요약에 적는다.", sid, "followup")
            if u2["ok"] and (r2.get("text") or "").strip():
                result = dict(r2, text=((result.get("text") or "") + "\n\n" + r2["text"]).strip())
            elif r2.get("fail") in ("limit", "login", "down"):
                result, got, u = r2, got2, u2
            else:   # 플롭-363 다시 물어도 답이 없다: 끝난 것으로 적지 않는다
                result, got, u = dict(result, ok=False, fail="down", mute=True), got2, dict(u2, ok=False)
        if u["ok"] and eng.nudge and not (result.get("text") or "").strip():
            result, u = dict(result, ok=False, fail="down", mute=True), dict(u, ok=False)
        if u["ok"] and not quick and not full and not review and sid and not self._cancelled(jid) and self._shot_missing(jid, j, seen["ui"], began):
            self._show_early(jid, j, result.get("text") or "")
            st.note(jid, "화면을 고쳤는데 전후 사진이 없어서 찍게 했어요.", quiet=True)
            r2 = go(SHOT_ASK, sid, "followup")[0]
            miss = re.findall(r"^\s*못 한 것\s*[:：].+$", r2.get("text") or "", re.M)
            if miss:   # 찍지 못한 까닭만 결과에 남긴다 (끝맺는 말은 앞서 받은 것 그대로)
                result = dict(result, text=(result.get("text") or "") + "\n" + miss[-1].strip())
        vfix = 0
        light = "" if review else self._light_run(eng, model)   # last-1217 가벼운 모델이 한 일
        if u["ok"] and (not quick or light) and not full and not review and not self._cancelled(jid) and verify is not None:   # verify-1203 다른 대화의 AI 가 직접 돌려 보고 판정
            try:
                result, vfix = self._verify_job(jid, j, eng, result, go, light)
            except Exception as e:
                st.note(jid, "직접 돌려 보는 검토를 하다 문제가 생겨 건너뛰었어요 (%s)." % type(e).__name__, quiet=True)
        with oops.quiet():
            slog.close()

        if self._cancelled(jid):
            if jid in self.amends or jid in self.switches or jid in self.pauses:   # 뒤 요청·바꾼 설정·잠시 멈추기로 멈춘 것: 끝난 뒤(_run 을 부른 곳) 다시 줄에 선다 (cfgnow-1203)
                return
            st.update_job(jid, status="canceled", finished=time.time(), followup=None, hold=None)
            if quick:
                self._quick_say(j, "그만뒀어요.", state="canceled")
            return
        text = result.get("text") or ""
        if not u["ok"] and result.get("fail") == "limit" and result.get("subtype") != "billing":
            # 이 모델만의 한도(예: Fable)면 Claude 전체를 쉬게 하지 않고 같은 Claude 의 다음 모델로 바로 이어 한다 (1.11.5)
            hit = self._model_limit(eng, model, started, text + " " + str(result.get("stderr") or ""))
            if hit:
                nxt = self._fit(eng, model, self._job_req(j))[1]
                if full:
                    nxt = finish.strong(eng, nxt, self._job_req(j))
                if nxt and nxt.lower() != hit:
                    st.note(jid, "%s %s 한도가 다 돼서 %s 로 이어 합니다." % (eng.label, hit.capitalize(), nxt.capitalize()), quiet=True)
                    self._handoff_write(jid, j, eng, model, result, began, fail="limit")   # handoff-1203 같은 Claude 의 다른 모델도 새 세션 + 넘김 파일
                    st.update_job(jid, quiet=True, session_id=None, followup=None if not resume else j["followup"])
                    return self._run_one(jid, eng, nxt, more, before=None)
        if not adopt and not resume and not result.get("acted") and self._rejected_model(eng, model, result):
            st.note(jid, "모델을 시작할 수 없어 지금 쓸 수 있는 모델을 다시 찾아요.", quiet=True)
            return "next_model"
        # 명시적인 실패 신호와 실행기의 인계 정책을 지킨다.
        hand = not u["ok"] and more and not result.get("offline") and (result.get("fail") in ("limit", "login", "down") or eng.nudge)
        if quick and not hand:
            return self._quick_end(j, eng, result, u, started, limit)
        if not u["ok"]:
            fail = result.get("fail")
            so_far = (st.job(jid) or {}).get("result_text") if full else text[-4000:] or None   # 완주는 먼저 보인 결과를 그대로 둔다
            if fail == "limit":
                until = self._cool(eng, text + " " + str(result.get("stderr") or ""))
            if hand:
                why, short = {"billing": ("충전 잔액이 없어요", "한도에 닿아"), "limit": ("사용 한도에 닿았어요", "한도에 닿아"), "login": ("로그인이 풀렸어요", "로그인이 풀려"),
                              "down": ("답 없이 멈췄어요", "답 없이 멈춰") if result.get("mute") else ("응답이 없어요", "응답이 없어")}.get(
                    "billing" if result.get("subtype") == "billing" else fail, ("끝까지 하지 못했어요", "끝까지 하지 못해"))
                if fail not in ("limit", "login", "down") and not review:
                    self._mark(j, eng, "failed")
                    self.forget_learned()
                st.note(jid, "%s: %s. 다음 AI 로 넘겨서 이어 합니다." % (eng.label, why), quiet=True)
                self._mark_step_failed(jid, "billing" if result.get("subtype") == "billing" else (fail or "other"))
                if not review:
                    self._handoff_write(jid, j, eng, model, result, began)   # handoff-1203
                with self.lock:
                    if jid in self.active:
                        self.active[jid]["fail"] = short
                st.update_job(jid, result_text=so_far, quiet=True)
                return "next"
            prev_limit = False
            with self.lock:
                prev_limit = (self.active.get(jid) or {}).get("fail") == "한도에 닿아"
            names = [e.name for e, _ in engines.chain("work", size=j.get("size"), want=j.get("want")) if e.available()]
            cooled_times = [self.cool[n] for n in names if self.cool.get(n, 0) > time.time()]
            if fail == "limit" or (prev_limit and cooled_times):
                # 넘길 곳이 더 없다(또는 앞선 AI 가 한도라 넘긴 뒤 마지막 폴백 AI 도 실패): 가장 먼저 풀리는 때까지 기다린다
                until = min(cooled_times or [until if fail == "limit" else time.time() + LIMIT_PAUSE])
                st.note(jid, self._rest_line(eng, result, names, until), quiet=True)
                sid = (st.job(jid) or {}).get("session_id")
                st.update_job(jid, status="queued", step=1, error=None, result_text=so_far,
                              followup="사용 한도 때문에 멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘." if sid else None)
                self._rest(jid, until)
                if not review:
                    self._handoff_write(jid, j, eng, model, result, began, fail="limit")   # handoff-1203 풀린 뒤 다른 모델·AI 가 맡아도 이어받게
                return
            elif fail == "login":
                error = self._login_text(eng)
                st.add_ask("Mac에서 직접", "Mac 에서 %s 로그인이 필요해요" % eng.label, eng.login_hint or "다시 로그인", j["title"], mac=True, job_id=jid, blocking=False, timeout=0)
            elif fail == "down" and result.get("mute"):
                error = "%s 답 없이 멈췄어요. '다시'를 누르면 이어서 해요." % route._ga(eng.label)
            elif fail == "down" and result.get("idle"):
                error = "%s 가 %d분 동안 아무 소식 없이 멈춰 있어서 끊었어요. '다시'를 누르면 이어서 해요." % (eng.label, self._idle_min())
            elif fail == "down":
                error = _unreached(eng, result)
            elif fail == "timeout" or time.time() - started >= limit - 5:
                error = "%s %s 끝내지 못해 멈췄어요." % (route._ga(eng.label), _spent(limit))
            else:
                error = "%s 일을 끝내지 못하고 멈췄어요." % route._ga(eng.label) + _fail_tail(result, got)   # credit-1210 예전엔 " (success)" 같은 내부 말이 보였다
            if fail not in ("login", "down") and not review:   # 이 AI 가 일을 끝까지 못 한 것만 기록에 남긴다 (로그인·연결 문제는 AI 탓이 아니다)
                self._mark(j, eng, "failed")
                self.forget_learned()
            if not review and fail in ("timeout", "down", "other", "limit"):
                self._handoff_write(jid, j, eng, model, result, began)   # handoff-1203 '다시'를 누르면 넘김 파일로 이어 한다
            self._mark_step_failed(jid, fail or "other")
            st.update_job(jid, status="failed", error=error, finished=time.time(), result_text=so_far, followup=None)
            import execution
            execution.record_failure(st, st.job(jid), result, resumed=bool(resume or adopt))
            return

        # 검토: 결과에서 요약과 파일을 꺼내고 파일이 정말 있는지 본다
        st.update_job(jid, step=3)
        summary, path, lost = self._result_of(text)
        if lost:
            st.note(jid, "결과 파일이라고 한 경로를 찾지 못했어요: " + lost, quiet=True)
        missed = [m.strip() for m in re.findall(r"^\s*못 한 것\s*[:：]\s*(.+)$", text, re.M) if m.strip() and not re.match(r"^(없음|없어요|없습니다)", m.strip())]
        if missed:  # 허락이 거절되거나 답이 없어 건너뛴 것 (v1.8): 내가 할 일로 넘기지 않는다.
            # cardrole-1218 요약에 이어 붙이지 않는다(같은 글이 결과 카드 두 곳에 나옴). 못 한 것은 보고(report.missed)에 따로 있다
            st.note(jid, "못 한 것: " + missed[-1][:200], quiet=True)
        st.update_job(jid, followup=None, quiet=True)
        if review:   # 검토는 판정만 남긴다 (프로젝트가 읽고 다음 걸음을 정한다)
            if verify is not None:
                text, summary = verify.finalize(text, verify.checks_for(st, DATA, j))
            st.finish_job(jid, summary[:300], None, text[-20000:])
            return
        waiting = False
        if fixws and self.is_fix(j) and os.path.isdir(fixws.work_dir(HERE, jid)):
            import fixrelease
            waiting = fixrelease.finish(self, j, text)
            if waiting is None:
                return   # 겹치거나 합치지 못하면 앱도 보류
        if worksite is not None and not self.is_fix(j):   # site-1210 각자 자리(git)에서 고친 것을 검토 통과 뒤 원본에 합친다
            try:
                got = worksite.after_job(self, jid, j, text, path=os.path.join(WORK_DIR, path) if path else None)
            except Exception as e:
                got = {"tail": ""}
                st.note(jid, "자리에서 고친 것을 합치다 문제가 생겼어요 (%s). 고친 것은 자리에 그대로 있어요." % type(e).__name__, quiet=True)
            if got is None:
                return   # 다른 작업과 겹쳐서 최신을 받아 다시 하게 줄에 세웠다
            if got.get("tail"):
                self._site_tail = getattr(self, "_site_tail", {})
                self._site_tail[jid] = got["tail"]
            if got.get("moved"):   # 자리는 치웠다: 결과에 적힌 길을 원본의 길로
                text, summary = worksite.at_home(text, got["moved"]), worksite.at_home(summary, got["moved"])
                path = worksite.path_home(path, got["moved"])
        rep = self._report(jid, j, text, summary.split(" · 못 한 것: ")[0])   # 1.15 보고 문지기: 한국어만, 세 문장 안, 전과 후
        if not rep:
            self._early_mark(jid, None)
        else:
            summary = outgate.legacy_summary(rep)
            if rep["dropped"]:
                st.note(jid, "AI 가 할 수 있는 일이라 직접 하실 것에서 뺐어요: " + ", ".join(m["title"] for m in rep["dropped"]), quiet=True)
        self._keep_asked(j, text)   # 사용자가 적어 달라고 한 것
        self._mark(j, eng, "done")
        self.forget_learned()
        if self.is_fix(j) and not waiting and re.search(r"^\s*다시\s*켜기\s*[:：]\s*필요", text, re.M):
            self.restart_wanted = jid   # 다른 일이 없을 때 플롭을 다시 켜서 고친 서버 코드를 넣는다 (1.11.5)
            self.restart_since = time.time()
            self.wake.set()
        if not path and resume and j.get("parent") and j.get("path") and os.path.exists(os.path.join(WORK_DIR, j["path"])):
            path = j["path"]   # 검토를 반영하면서 파일 줄을 빠뜨려도 앞서 만든 결과 파일을 잃지 않는다
        if limitwatch:   # plopfix-336: 한도 때문에 다른 AI·모델이 대신 했고 결과가 그만 못할 것 같으면 재작업 목록에 올린다
            limitwatch.done(self, j, eng, model)
        summary = self._verify_stamp(jid, summary)   # verify-1203 ' · 직접 돌려 본 검토 통과'
        if handoff is not None and self._baton_on():   # 플롭-480 3단계 다음 미션·다음 차례가 받을 바통
            with oops.quiet():
                handoff.write_baton(DATA, jid, j, summary, path, text, rep, WORK_DIR)
        st.finish_job(jid, summary[:300], path, text[-20000:])

    @staticmethod
    def _att_hint(text):
        """1.16.5 나누는 AI 는 첨부 경로를 보지 않지만, 무엇이 붙었는지는 알아야 "사진 내용"이 무엇인지 안다."""
        text = text or ""
        if ATT_MARK not in text:
            return ""
        body = text[text.index(ATT_MARK):]
        n = {k: len(re.findall(r"^- %s:" % k, body, re.M)) for k in ("사진", "음성", "문서")}
        got = ", ".join("%s %d개" % (k, v) for k, v in n.items() if v)
        named = re.findall(r"^  보낸 이름: (.+)$", body, re.M)
        if named:
            got += " (%s)" % ", ".join(named[:10])
        shots = sum(1 for p in re.findall(r"^- 사진: (.+)$", body, re.M) if Worker._is_screenshot(p.strip()))
        if shots:   # 1.16.12 화면을 찍은 것인지(세로로 긴 휴대폰 화면 비율): 무엇을 말하려고 붙였는지 가늠하게
            got += " (그중 %d개는 화면 캡처)" % shots if shots < n.get("사진", 0) else " (화면 캡처)"
        return "\n\n[붙은 것] " + (got or "파일")

    PLAN_LOOK_SYS = ("이번 글에는 사진이 붙어 있다. 아래 [사진] 에 적힌 경로의 사진만 Read 로 열어, 무엇을 찍은 것인지(실물인지, 어떤 앱·사이트의 어떤 화면인지) 보고 나눈다. "
                     "다른 파일·폴더·인터넷은 보지 않는다. 사진은 고칠 대상일 수도, 말하려는 것을 보여 주는 예시일 수도 있다. "
                     "plop(이 글을 받은 앱)의 화면은 무채색 바탕에 가운데 큰 물방울, 맨 아래 '맡기거나 물어보세요' 입력칸, 왼쪽 위 서랍 단추, 일 이름 옆 AI 색 점이 있다. "
                     "다 보았으면 설명 없이 JSON 하나만 답한다.")

    @staticmethod
    def _att_photos(text):
        body = (text or "")[(text or "").index(ATT_MARK):] if ATT_MARK in (text or "") else ""
        return [p.strip() for p in re.findall(r"^- 사진: (.+)$", body, re.M) if os.path.isfile(p.strip())][:4]

    @staticmethod
    def _att_look(text):
        ps = Worker._att_photos(text)
        return ("\n[사진]\n" + "\n".join("- " + p for p in ps)) if ps else ""

    @staticmethod
    def _is_screenshot(path):
        """PNG·JPEG 머리만 읽어 크기를 본다. 세로가 가로의 1.9배 넘으면 휴대폰 화면 캡처로 본다(사진기는 4:3·16:9)."""
        try:
            with open(path, "rb") as fh:
                head = fh.read(65536)
        except OSError:
            return False
        w = h = 0
        if head[:8] == b"\x89PNG\r\n\x1a\n" and len(head) >= 24:
            w, h = int.from_bytes(head[16:20], "big"), int.from_bytes(head[20:24], "big")
        elif head[:2] == b"\xff\xd8":
            i = 2
            while i + 9 < len(head):
                if head[i] != 0xFF:
                    i += 1
                    continue
                m = head[i + 1]
                if m in (0xC0, 0xC1, 0xC2):
                    h, w = int.from_bytes(head[i + 5:i + 7], "big"), int.from_bytes(head[i + 7:i + 9], "big")
                    break
                if m in (0xD8, 0x01) or 0xD0 <= m <= 0xD7:
                    i += 2
                    continue
                i += 2 + int.from_bytes(head[i + 2:i + 4], "big")
        return w > 0 and h > 0 and max(w, h) >= 1.9 * min(w, h)

    ASKED_TODO = re.compile(r"^\s*(?:일정|할 일) 적기\s*[:：]\s*(.+)$", re.M)

    def _keep_asked(self, j, text):
        """사용자가 "이 사진의 일정을 적어 줘"라고 한 것: AI 가 결과 끝에 "일정 적기: 무엇 | 설명 | 때" 줄로 적으면 일정이나 메모로 간직한다.
        맥 미리 알림 앱을 조작하지 않게 하려는 길이다."""
        for line in self.ASKED_TODO.findall(text or "")[:10]:
            what, note, at = (c.strip() for c in (line.split("|") + ["", ""])[:3])
            if not what or re.match(r"^(없음|없어요|없습니다)", what):
                continue
            try:
                keep.put(self.store, what[:200], "job", hint=at, note=note)
            except Exception as e:
                sys.stderr.write("[plop] keep asked: %s %s\n" % (type(e).__name__, str(e)[:120]))

    def _report(self, jid, j, text, summary=None):
        """1.15 끝난 일 보고를 사람에게 보이기 전에 거른다(outgate.py). 걸리면 가벼운 모델로 한 번만 고쳐 쓴다.
        보고는 jobs.report 에 두고, 끝남 카드(state.done[].report)와 일 자세히(/jobs/:id 의 report)가 읽는다. 실패해도 일은 막지 않는다."""
        conf = config.get().get("report_gate") or {}
        if conf.get("off") or os.environ.get("PLOP_REPORT_GATE") == "0":
            return None
        try:
            light = conf.get("rewrite") is False or bool(j.get("parent"))   # 미션의 보고는 다음 미션이 읽으므로 규칙만 (프로젝트가 끝날 때 한 번 고쳐 쓴다)
            rep = outgate.gate(text, title=j.get("title") or "", summary=summary,
                               rewrite=None if light else self._gate_rewrite(jid, conf, cat=j.get("cat")))
        except Exception as e:
            self.store.note(jid, "보고 다듬기를 건너뛰었어요: %s" % str(e)[:120], quiet=True)
            return None
        self.store.update_job(jid, quiet=True, report=json.dumps(rep, ensure_ascii=False))
        g = rep.get("gate") or {}
        if g.get("by") == "model":
            self.store.note(jid, "보고를 다듬었어요 (%s)" % ", ".join({"lang": "한국어로", "long": "짧게", "nochange": "바뀐 것 정리", "plain": "쉬운 말로"}.get(x, x) for x in g.get("fixed") or [] if x != "이름"), quiet=True)
        return rep

    def _gate_rewrite(self, jid, conf, cat=None):
        """보고 고쳐 쓰기에 쓸 가벼운 모델. 설정 report_gate {engine, model} (기본 Claude haiku), 안 되면 대화에 쓰는 AI 하나.
        내 컴퓨터에서만 하기로 한 분류(local_only_cats)의 일은 보고도 바깥 AI 에게 보내지 않는다 (그 분류에 맞는 AI 만)."""
        local_only = bool(cat) and cat in (config.get().get("local_only_cats") or [])

        def fn(prompt):
            name, model = conf.get("engine") or "claude", conf.get("model") or "haiku"
            cands = []
            e = engines.get(name)
            if not local_only and e and e.available() and self.cool.get(e.name, 0) <= time.time():
                cands.append((e, model))
            for eng, m in self.small("talk", cat=cat if local_only else None):
                if not cands or eng.name != cands[0][0].name:
                    cands.append((eng, m))
                    break
            for eng, m in cands[:2]:
                res = self.ask_once(eng, m, prompt, "gate", int(conf.get("timeout") or 90), jid=jid)
                if res.get("ok") and (res.get("text") or "").strip():
                    return res["text"]
            return None
        return fn

    def _photos_ask(self):
        """사진 보관함을 읽을 허락이 없으면 하루에 한 번 "Mac 에서 직접" 카드로 알린다 (일을 막지 않는다)."""
        if time.time() - float(self.store.get("photos_ask_at") or 0) < 86400:
            return
        self.store.set("photos_ask_at", time.time())
        self.store.add_ask("Mac에서 직접", "Mac 에서 사진 보관함 읽기를 허용해 주세요",
                           "최근 스크린샷을 찾아 붙이려면 plop 이 Mac 의 사진 보관함을 읽을 수 있어야 해요. Mac 의 시스템 설정 › 개인정보 보호 및 보안에서 허용해 주세요.",
                           "최근 스크린샷 찾기", mac=True, blocking=False, timeout=0)

    def _quick_end(self, j, eng, result, u, started, limit):
        """가벼운 부탁의 끝: 답을 말풍선에 적는다. 끝낸 일 목록에는 올리지 않는다."""
        st, jid = self.store, j["id"]
        text = unwrap_marks((result.get("text") or "").strip())   # 플롭-512: `[일로 넘김]` 처럼 감싸 써도
        if u["ok"] and text.startswith(MARK_TASK):   # 해 보니 금방 끝날 일이 아니다: 보통 일로 돌려 일 목록에 올린다
            st.update_job(jid, quiet=True, kind=None, status="planning", step=0, size=None, need=None, lvl=None, session_id=None, talk_id=None,
                          plan=rules.default_plan(), started=None, engine=None, model=None)
            self._quick_say(j, "금방 끝날 일이 아니어서 일 목록에 올렸어요.", state="moved")
            self._prepick(jid)
            st.changed()
            self.plan_q.put(j["entry_id"])
            return
        if not u["ok"]:
            fail = result.get("fail")
            with self.lock:
                prev_limit = (self.active.get(jid) or {}).get("fail") == "한도에 닿아"
            names = [e.name for e, _ in engines.chain("work", size=j.get("size"), want=j.get("want")) if e.available()]
            cooled_times = [self.cool[n] for n in names if self.cool.get(n, 0) > time.time()]
            if fail == "limit" or (prev_limit and cooled_times):
                # 플롭-460: 가벼운 일도 한도에 닿아 넘길 곳이 없으면(또는 앞 AI 한도 뒤 폴백도 실패) 실패로 버리지 않고 풀릴 때까지 기다려 자동으로 이어서 한다
                until = self._cool(eng, text + " " + str(result.get("stderr") or "")) if fail == "limit" else time.time() + LIMIT_PAUSE
                cooled_times = [self.cool[n] for n in names if self.cool.get(n, 0) > time.time()]
                until = min(cooled_times or [until])
                msg = self._rest_line(eng, result, names, until, quick=True)
                sid = (st.job(jid) or {}).get("session_id")
                st.update_job(jid, quiet=True, status="queued", step=1, error=None, result_text=text[-4000:] or None,
                              followup="사용 한도 때문에 멈췄던 일이다. 하던 데서 이어서 끝까지 해 줘." if sid else None)
                self._rest(jid, until)
                if j.get("talk_id"):
                    st.set_talk(j["talk_id"], msg, done=False, failed=False, extra={"quick": {"state": "doing", "job": jid}})
                st.changed()
                return
            elif fail == "login":
                msg = self._login_text(eng)
            elif fail == "down":
                msg = _unreached(eng, result)
            elif fail == "timeout" or time.time() - started >= limit - 5:
                msg = "금방 끝나지 않아서 멈췄어요. '맡기기'로 다시 보내면 일 목록에서 끝까지 합니다."
            else:
                msg = "하다가 멈췄어요. 잠시 뒤 다시 보내 주세요."
            if fail not in ("login", "down"):
                self._mark(j, eng, "failed")
                self.forget_learned()
            st.update_job(jid, quiet=True, status="failed", error=msg, finished=time.time(), result_text=text[-4000:] or None, followup=None)
            import execution
            execution.record_failure(st, st.job(jid), result, resumed=bool(j.get("session_id")))
            self._quick_say(j, (text + "\n\n" if text else "") + msg, failed=True)
            st.changed()
            return
        self._keep_asked(j, text)
        answer = re.sub(r"^\s*파일\s*[:：].*$", "", text, flags=re.M)   # 가벼운 부탁은 파일 없이 답만
        answer = self.ASKED_TODO.sub("", answer)
        answer = re.sub(r"^\s*요약\s*[:：]\s*", "", answer, flags=re.M).strip() or "했어요."
        st.update_job(jid, quiet=True, status="done", step=4, summary=" ".join(answer.split())[:300], result_text=text[-20000:], finished=time.time(), error=None, followup=None)
        self._mark(j, eng, "done")
        self.forget_learned()
        self._quick_say(j, answer)
        st.changed()
        with oops.quiet():
            st.notify("done", j["title"], " ".join(answer.split())[:160], {"quick": True, "id": jid})

    @staticmethod
    def _active_plan_base(plan):
        """이어하기 단계가 끝에 붙어 있으면 그 이어하기 차례가 시작하는 인덱스를 돌려준다. 아니면 0 (plopfix-315)."""
        max_fu = max((int(p.get("followup") or 0) for p in (plan or []) if isinstance(p, dict)), default=0)
        if max_fu <= 0:
            return 0
        for i, p in enumerate(plan):
            if isinstance(p, dict) and int(p.get("followup") or 0) == max_fu:
                return i
        return 0

    FU_PLAN_RE = re.compile(r"\[이어\s*계획\]\s*([^\n]+)")
    FU_PLAN_ASK = ("\n\n[이어하기 단계 짜기] 이번에 이어서 할 일을 시작하기 전에, 할 순서를 2~5단계로 나눠 그 줄만 따로 "
                   "`[이어 계획] 첫 단계 | 둘째 단계 | 셋째 단계` 처럼 한 번 출력한다(단계마다 15자 안팎의 쉬운 우리말, 파일 이름·명령은 쓰지 않는다). "
                   "그 뒤 각 단계를 시작할 때 그 줄만 따로 `[단계 N]` 이라고 출력한다(N 은 이 이어하기 단계의 번호).")

    @staticmethod
    def _fu_needs_plan(active):
        """flowcheck-1203: 이어하기 차례가 '이어서 시킨 말' 한 줄뿐이면 AI 가 이번 차례 단계를 먼저 짠다."""
        return len(active or []) == 1 and isinstance(active[0], dict) and int(active[0].get("followup") or 0) > 0

    def _fu_plan(self, jid, text):
        """AI 가 적은 `[이어 계획] a | b | c` 로 이어하기 차례(한 줄뿐인 것)를 단계 목록으로 바꾼다. 바꿨으면 True."""
        m = self.FU_PLAN_RE.search(text or "")
        if not m:
            return False
        titles = []
        for t in re.split(r"\s*[|｜]\s*", m.group(1)):
            t = t.strip(" `*-·.\t")
            if t and t not in titles:
                titles.append(t[:32])
        titles = titles[:5]
        if len(titles) < 2:
            return False
        j = self.store.job(jid)
        if not j:
            return False
        plan = [dict(p) for p in (j.get("plan") or []) if isinstance(p, dict)]
        base = self._active_plan_base(plan)
        active = plan[base:]
        if not self._fu_needs_plan(active):
            return False
        seed = active[0]
        now_fu = time.time()
        rows = []
        for i, t in enumerate(titles):
            r = {k: v for k, v in seed.items() if k not in ("t", "s", "job_id", "editable", "dim", "started", "finished", "dur_ms", "failed_at", "fail_reason")}
            r["t"] = t
            r["s"] = "c" if i == 0 else "w"
            if i == 0:
                r["started"] = now_fu
            rows.append(r)
        self.store.update_job(jid, plan=plan[:base] + rows)
        return True

    def _mark_step_failed(self, jid, fail_reason="other"):
        """plopfix-659: 실행이 멈추거나 실패했을 때 현재 진행 중이던 단계에 실패 시각·소요 시간·까닭을 남긴다."""
        with oops.quiet():
            j = self.store.job(jid)
            if not j:
                return
            plan = [dict(p) if isinstance(p, dict) else p for p in (j.get("plan") or [])]
            now = time.time()
            changed = False
            for p in plan:
                if isinstance(p, dict) and p.get("s") == "c":
                    p["failed_at"] = now
                    p["fail_reason"] = str(fail_reason or "other")[:40]
                    if isinstance(p.get("started"), (int, float)):
                        p["dur_ms"] = int(max(0.0, now - p["started"]) * 1000)
                    changed = True
                    break
            if changed:
                self.store.update_job(jid, plan=plan, quiet=True)

    def _markers(self, jid, text):
        try:
            self._fu_plan(jid, text)
        except Exception as e:
            self._plan_log("이어 계획 읽기 예외 %s: %s" % (type(e).__name__, str(e)[:160]))
        hits = list(re.finditer(r"\[(단계\s*(\d+)|검토)\]", text))
        if not hits:
            return
        j = self.store.job(jid)
        plan, step = j["plan"], j["step"]
        base = self._active_plan_base(plan)
        active = plan[base:]
        if any(p.get("fin") for p in active):   # 완주: 만들기가 끝난 뒤의 단계 줄은 finish.show 가 바꾼다
            return
        now = time.time()

        def _set_step_state(p, new_s):
            old_s = p.get("s")
            p["s"] = new_s
            if new_s == "d":
                if not p.get("finished"):
                    p["finished"] = now
                    if isinstance(p.get("started"), (int, float)):
                        p["dur_ms"] = int(max(0.0, now - p["started"]) * 1000)
            elif new_s == "c":
                if old_s != "c" or not p.get("started"):
                    p["started"] = now
                p.pop("failed_at", None)
                p.pop("fail_reason", None)

        for m in hits:
            num = m.group(2)
            if num:
                n = int(num) - 1
                if 0 <= n < len(active):
                    for i, p in enumerate(active):
                        _set_step_state(p, "d" if i < n else ("c" if i == n else "w"))
            else:
                step = 3
                for p in active[:-1]:
                    _set_step_state(p, "d")
                if active:
                    _set_step_state(active[-1], "c" if active[-1]["s"] != "d" else "d")
        self.store.update_job(jid, plan=plan, step=step)
        # plopfix-319: 단계 마커 바로 뒤에 AI 가 적은 짧은 진행 안내가 있으면 해당 단계 상세 기록으로 남긴다
        tail = marker_note(text, hits[-1], {str(i + 1): str(p.get("t") or "") for i, p in enumerate(active) if isinstance(p, dict)}) if hits[-1].group(2) else text[hits[-1].end():].strip()
        if tail:
            first_ln = next((ln.strip() for ln in tail.splitlines() if ln.strip()), "")
            if (8 <= len(first_ln) <= 140
                    and not first_ln.startswith(("```", "#", "[", "-", "*", "요약:", "바뀐 것:", "근거:", "파일:", "못 한 것:", "내가 할 일:", "할 일 적기:", "일정 적기:", "시안:", "다시 켜기:"))):
                last_note = (j.get("notes") or [])[-1:]
                if not last_note or str(last_note[0].get("t") or "").strip() != first_ln:
                    self.store.note(jid, first_ln, quiet=True)
