# -*- coding: utf-8 -*-
"""결과 화면의 단추를 결과에 맞게 고르기 (1.16.16, next-1203).

끝난 일 창(아이폰·맥 앱, 웹)의 단추가 늘 [열어 보기 | 이어서 말하기] 로 같았다(2026-12-03 사용자 "결과 나온 것에서의
버튼들도 상황에 따라 능동적으로"). 특정 경우를 하나하나 적지 않고, 두 갈래를 합쳐 점수로 고른다.

  1) 결과의 모양에서 바로 아는 것
     - 열 수 있는 결과 파일이 있나(그림·화면·문서), 결과 말 속에 열 링크가 하나뿐인가
     - 새 판을 넣을지 묻는 카드(appupdate)가 이 일 때문에 떠 있나
     - 결과가 비었거나 한도·오류 글뿐인가(그러면 '다시 하기'가 맨 앞), 사람이 '별로'를 눌렀나
     - 기획·설계를 끝낸 일인가(만들기로 이어 감)
  2) 그 결과를 받은 사람이 곧바로 이어 맡길 만한 다음 걸음: 일을 한 AI 가 끝에 적은 '다음:' 줄.
     그 줄이 아예 없으면(옛 지시문·지시를 안 따른 AI) 가벼운 모델이 보고를 읽고 한 번 정해 jobs.report.next 에 둔다.

state.done[].next, GET /jobs/:id 의 job.next (끝난 일·멈춘 일), state.jobs[] 의 멈춘 일 next
  = [{"id", "label", "do", "primary"?, "place": "dock"|"row", ...}]   앞에서부터 중요한 순서.
  do  open   결과 파일 열기(done.file)            share  결과 파일을 다른 앱으로 보내기
      link   url 열기                              follow text 를 이 일에 이어서 맡김 (POST /jobs/:id/followup {text})
      write  이어서 말하기 작성칸 열기(text 가 있으면 채워 둠)
      reply  묻는 카드에 답 (POST /msg/:msg/reply {option})   rerun  알아서 고른 AI 로 다시 (POST /jobs/:id/config {rerun:true})
      retry  멈춘 일 다시 (POST /jobs/:id/retry)      cancel 그만두기 (POST /jobs/:id/cancel)
      redo   AI 바꿔 다시 하기 창              talk   이 결과로 대화 (POST /talk/new {job})
      mine   이 일이 남긴 확인할 것 열기 (mine: state.mine[].id)
  place dock 은 아래 단추 자리(최대 둘, primary 가 오른쪽 진한 단추), row 는 몸 아래 한 줄 단추.
  화면은 모르는 do 를 건너뛴다(앞으로 늘어나도 옛 앱이 깨지지 않게).
"""
import oops  # c1-1210
import json
import re
import threading
import time

import hooks

HOOKS = hooks.known("nextact", hooks.table(("for_done",)))   # hooks.post(nextact, "for_done", fn(items, done, rep, ctx))

V = 1
DOCK = 2              # 아래 단추 자리 수
NEXT_MAX = 2          # AI 가 고른 다음 걸음 수
LABEL_MAX = 14
TEXT_MAX = 300
FILL_TIMEOUT = 60
FILL_RECENT = 30      # 켤 때 '다음' 이 비어 있는 최근 끝난 일을 이만큼까지 채운다
FILL_V = 2            # 채우는 지시문 판. 모델이 채운 옛 판(next_v 가 낮음)은 다시 채운다
FILL_MODEL = "sonnet" # 단추 하나를 고르는 판단이라 haiku 보다 한 칸 위 (설정 next_actions.model)

PLAN_RX = re.compile(r"(설계|기획|계획|구상|방안|전략|로드맵|청사진|개편안|개선안|제안)(안|서)?\s*(짜기|세우기|잡기|하기|정리|작성|만들기)?$")   # 웹 PLAN_RX·앱 DoneSheet.planRx 와 같은 식
PLAN_BUILD = "위에서 정리한 기획·설계 그대로 이제 실제로 만들어 줘. 다 만들면 무엇을 만들었는지 알려 줘."
# plopfix-487: 제목이 '…기획하기'여도 이미 실제로 넣고 끝낸 일(#481, 이대로 만들기를 눌러 이어 한 일)은 기획이 아니다.
# 요약 한 줄이 실제로 손댄 말이고 기획안·설계 같은 말이 없으면 만든 일로 본다
BUILT_RX = re.compile(r"(넣었|넣고|적용했|적용됐|고쳤|올렸|반영했|붙였|바꿨|바꾸었|구현했|설치했|들어갔|되게 했|있게 했)")
PLAN_WORD_RX = re.compile(r"(기획|설계|계획|구상|방안|초안|시안|청사진|로드맵)")
LIMIT_RX = re.compile(r"quota|rate.?limit|usage limit|limit|한도|사용량", re.I)
URL_RX = re.compile(r"https?://[^\s<>()\[\]\"'`]+")
URL_SKIP = re.compile(r"^https?://(localhost|127\.|0\.0\.0\.0|\[?::1)", re.I)

OPEN_LABEL = {"image": "크게 보기", "html": "화면 열기", "pdf": "문서 열기", "text": "문서 열기", "video": "영상 보기"}


def _cut(s, n):
    s = " ".join(str(s or "").split())
    return s if len(s) <= n else s[:n - 1].rstrip() + "…"


def clean_next(items):
    """AI·모델이 고른 다음 걸음을 받아들일 수 있는 모양으로. [{label, text}]"""
    out, seen = [], set()
    for it in items or []:
        if isinstance(it, str):
            label, _, text = it.partition("|")
        elif isinstance(it, dict):
            label, text = it.get("label") or "", it.get("text") or ""
        else:
            continue
        label = _cut(label.strip(" -·\"'"), LABEL_MAX)
        text = _cut(text.strip(" \"'") or label, TEXT_MAX)
        if not label or label in seen or re.match(r"^(없음|없어요|해당 없음|-)$", label):
            continue
        seen.add(label)
        out.append({"label": label, "text": text})
        if len(out) >= NEXT_MAX:
            break
    return out


def broken(done, rep, result_text=None):
    """결과가 비었거나 한도·오류 글뿐인지. 문지기(outgate.broken_text)와 같은 기준: 요약이 그 글이거나, 요약이 비고 AI 의 말 전체가 짧은 안내 글이면.
    (한도를 다루는 일의 보고 "한도에 닿으면 알림" 같은 것은 걸리지 않는다)"""
    import outgate
    rep = rep or {}
    if rep.get("broken"):
        return True
    head = " ".join(str(rep.get("head") or done.get("summary") or "").split())
    if head in outgate.BROKEN_HEAD.values() or outgate.broken_text(head) or outgate.broken_text(done.get("summary")):
        return True
    if len(head) > 8 and head not in ("끝났어요.", "끝났어요"):
        return False
    body = str(rep.get("said") or result_text or "").strip()
    if body and outgate.broken_text(body):
        return True
    return not body and not done.get("file") and not head


def is_plan(done, rep):
    """기획·설계를 끝내고 아직 만들기 전인 일인지(이대로 만들기 단추를 붙일지). state.done[].plan 으로도 내려 웹·앱이 같은 판정을 쓴다."""
    if not PLAN_RX.search(str((done or {}).get("title") or "").strip()):
        return False
    head = " ".join(str((rep or {}).get("head") or (done or {}).get("summary") or "").split())
    return not (BUILT_RX.search(head) and not PLAN_WORD_RX.search(head))


def one_link(rep, result_text=None):
    """결과 말 속에 열어 볼 링크가 뚜렷하게 하나면 그것."""
    text = " ".join(str(x or "") for x in ((rep or {}).get("said"), result_text if not (rep or {}).get("said") else None))
    urls = []
    for u in URL_RX.findall(text):
        u = u.rstrip(".,;:!?)」』")
        if not URL_SKIP.match(u) and u not in urls:
            urls.append(u)
    return urls[0] if len(urls) == 1 else None


def _update_label(keys):
    keys = set(keys or [])
    if keys == {"plop-iphone"}:
        return "아이폰에 넣기"
    if keys == {"plop-mac"}:
        return "맥에 넣기"
    if keys == {"plop-iphone", "plop-mac"}:
        return "아이폰·맥에 넣기"
    return "새 판 넣기"


def update_cards(store):
    """이 일 때문에 떠 있는 '새 판 넣기' 카드: {일 제목: (카드 번호, 앱 열쇠들)}"""
    try:
        s = store.get("appupdate", None) or {}
        asks = {int(k): v for k, v in (s.get("asks") or {}).items()}
        asks.update({int(k): v for k, v in (s.get("retry") or {}).items()})
        if not asks:
            return {}
        rows = store.q("SELECT id, text FROM msgs WHERE status='waiting' AND id IN (%s)" % ",".join("?" * len(asks)), tuple(asks))
    except Exception:
        return {}
    out = {}
    for r in rows:
        for t in re.findall(r"「([^」]+)」", r["text"] or ""):
            out.setdefault(t, (r["id"], asks.get(r["id"]) or []))
    return out


def open_mine(store, ids):
    """끝난 일이 남긴, 아직 열린 확인할 것: {일 번호: [번호, ...]}"""
    ids = [i for i in ids if isinstance(i, int)]
    if not ids:
        return {}
    out = {}
    try:
        for r in store.q("SELECT id, job_id FROM mine WHERE status='open' AND (kind='check' OR title='시안 고르기') AND job_id IN (%s) ORDER BY id" % ",".join("?" * len(ids)), tuple(ids)):
            out.setdefault(r["job_id"], []).append(r["id"])
    except Exception:
        return {}
    return out


def for_done(done, rep, ctx):
    """끝난 일 하나의 단추들(조각이 붙인 다듬기까지)."""
    items = _for_done_core(done, rep, ctx)
    if HOOKS["for_done"]["post"]:
        items = hooks.run_post(HOOKS, "for_done", items, done, rep, ctx)
    return items


def _for_done_core(done, rep, ctx):
    """끝난 일 하나의 단추들. done: state.done[] 한 칸(file 이 붙은 것), rep: jobs.report 전체(dict 또는 None).
    ctx: {"cards": update_cards(), "talk_about": bool, "result_text": str|None}"""
    jid = done.get("id")
    if jid is None:
        return []
    rep = rep or {}
    cand = []   # (점수, 단추)

    def add(score, b):
        cand.append((score, b))

    title = str(done.get("title") or "").strip()
    plan = is_plan(done, rep)
    bad = broken(done, rep, ctx.get("result_text")) or done.get("rate") == -1
    f = done.get("file") or {}
    card = (ctx.get("cards") or {}).get(title)
    nxt = clean_next(rep.get("next"))

    if card:
        add(100, {"id": "install", "label": _update_label(card[1]), "do": "reply", "msg": card[0], "option": 0})
    if bad:
        lim = LIMIT_RX.search(" ".join(str(x or "")[:400] for x in (rep.get("head"), done.get("summary"), rep.get("said"), ctx.get("result_text"))))
        add(95, {"id": "rerun", "label": "다른 AI로 다시 하기" if lim else "다시 하기", "do": "rerun"})
    if plan and not any(PLAN_RX.search(n["label"]) or "만들" in n["label"] for n in nxt):
        add(85, {"id": "build", "label": "이대로 만들기", "do": "follow", "text": PLAN_BUILD})
    for i, n in enumerate(nxt):
        add(80 - 18 * i, {"id": "next%d" % (i + 1), "label": n["label"], "do": "follow", "text": n["text"]})
    mine = (ctx.get("mine") or {}).get(jid)
    if mine:   # 이 일이 사람에게 남긴 확인 부탁·고르기가 아직 열려 있다
        add(72, {"id": "mine", "label": "확인할 것 보기", "do": "mine", "mine": "m%d" % mine[0]})   # state.mine[].id 모양
    if f.get("url") and not bad:
        add(66, {"id": "open", "label": OPEN_LABEL.get(f.get("kind"), "열어 보기"), "do": "open"})
        # 결과물 자체(그림·문서)는 보내기도. 무엇을 고쳤는지 적은 보고 글(바뀐 것이 있는 일의 글)은 보낼 거리가 아니다
        if f.get("kind") in ("image", "pdf", "html", "video") or (f.get("kind") == "text" and not rep.get("changes")):
            add(18, {"id": "share", "label": "다른 앱으로 보내기", "do": "share"})
    else:
        url = None if bad else one_link(rep, ctx.get("result_text"))
        if url:
            add(64, {"id": "link", "label": "링크 열기", "do": "link", "url": url})
    add(40, {"id": "write", "label": "묻거나 고치기" if plan else "이어서 말하기", "do": "write"})
    # '이 결과로 이야기하기'(talk)는 따로 두지 않는다: 이어서 말하기 작성칸이 대화와 이어 맡기기를 함께 받는다(plopfix-312)
    if not bad:
        add(12, {"id": "redo", "label": "AI 바꿔 다시 하기", "do": "redo"})
    return _place(cand)


def for_failed(job):
    """멈춘 일(jobs.status failed)의 단추들."""
    err = str(job.get("error") or "")
    lim = bool(LIMIT_RX.search(err))
    cand = [(90, {"id": "rerun" if lim else "retry", "label": "다른 AI로 다시 하기" if lim else "다시 하기", "do": "rerun" if lim else "retry"}),
            (50, {"id": "cancel", "label": "그만두기", "do": "cancel"}),
            (12, {"id": "redo", "label": "AI 바꿔 다시 하기", "do": "redo"})]
    return _place(cand)


def _place(cand):
    """점수 순으로 줄 세우고 아래 자리(dock) 둘·나머지 한 줄(row)로. 아래 단추가 하나뿐이면 작성칸 단추로 채운다."""
    cand.sort(key=lambda x: -x[0])
    rowonly = {"share", "talk", "redo"}
    dock = [b for _, b in cand if b["do"] not in rowonly][:DOCK]
    out = []
    for b in dock:
        out.append(dict(b, place="dock"))
    for _, b in cand:
        if b not in dock:
            out.append(dict(b, place="row"))
    if out:
        out[0]["primary"] = True
    # 화면은 아래 단추를 왼쪽부터 놓고 주된 것을 오른쪽에 두니, 순서는 중요한 순서 그대로 준다
    return out


# ---- 일을 한 AI 가 '다음:' 줄을 안 썼을 때 가벼운 모델로 한 번 채우기

FILL_PROMPT = """아래는 plop(사람 대신 일을 하는 앱)이 끝낸 일의 보고다. 이 결과를 받은 사람이 곧바로 plop 에게 이어서 맡길 만한 다음 걸음을 0~2개 고른다. 설명 없이 JSON 하나만 답한다.

고르는 법
- plop 이 이어서 그대로 할 수 있는 일만 고른다. 예: 기획·설계면 그대로 만들기, 초안이면 다듬기, 날짜가 있는 일이면 캘린더에 넣기, 못 한 것 가운데 plop 이 할 수 있는 것 마저 하기, 조사면 더 깊게 보기나 정리해서 보내기 직전까지 만들기.
- 결과 파일 열기·보내기, 앱 새 판 넣기, 다시 하기는 화면이 따로 붙이니 고르지 않는다.
- 사람만 할 수 있는 일(로그인·결제·몸으로 하기·마지막 고르기), 맡긴 말에서 벗어나는 큰일, 이미 한 일, 다른 담당이 맡아 plop 이 손대지 못한다고 적힌 일은 고르지 않는다.
- 검토하기·확인하기·읽어 보기·정리 문서 보기처럼 이미 나온 결과를 다시 들여다보는 일, 설명만 더 하는 일은 고르지 않는다. 누르면 새로 무언가가 만들어지거나 바뀌는 일만 고른다.
- 뚜렷한 것이 없으면 빈 목록으로 답한다. 억지로 만들지 않는다.
- label: 단추 이름. 8자 안팎 쉬운 한국어, 동사로 끝남(예: 이대로 만들기, 캘린더에 넣기, 짧게 다듬기, 마저 고치기). text: 누르면 plop 에게 보낼 말 한 문장.

답 모양: {"next": [{"label": "", "text": ""}]}

[맡긴 일] %(title)s
[한 일] %(head)s
[바뀐 것] %(changes)s
[못 한 것] %(missed)s
[AI 가 마지막에 한 말 끝부분]
%(said)s"""


def fill_prompt(title, rep):
    ch = "; ".join(("%s → %s" % (c.get("before"), c.get("after")) if c.get("before") else str(c.get("after"))) for c in rep.get("changes") or []) or "없음"
    return FILL_PROMPT % {"title": title or "", "head": rep.get("head") or "", "changes": ch,
                          "missed": rep.get("missed") or "없음", "said": str(rep.get("said") or "")[-1500:] or "없음"}


def parse_fill(ans):
    s = re.sub(r"^```(?:json)?\s*|\s*```$", "", str(ans or "").strip())
    a, b = s.find("{"), s.rfind("}")
    if a < 0 or b <= a:
        return None
    try:
        got = json.loads(s[a:b + 1])
    except ValueError:
        return None
    if not isinstance(got, dict) or not isinstance(got.get("next"), list):
        return None
    return clean_next(got["next"])


def needs_fill(rep):
    """'다음' 을 모델로 채워야 하는지: 줄이 아예 없었거나, 옛 판 지시문으로 모델이 채운 것."""
    if "next" not in rep:
        return True
    return rep.get("next_by") in ("model", "none") and int(rep.get("next_v") or 1) < FILL_V


class Filler:
    """'다음' 이 없는 보고를 뒤에서 하나씩 채운다. ask(jid, prompt) -> str|None 은 부르는 쪽(worker 의 가벼운 모델)이 준다."""

    def __init__(self, store, ask):
        self.store, self.ask = store, ask
        self.q, self.cv, self.busy = [], threading.Condition(), set()
        threading.Thread(target=self._loop, daemon=True).start()

    def push(self, jid):
        with self.cv:
            if jid not in self.q and jid not in self.busy:
                self.q.append(jid)
                self.cv.notify()

    def _loop(self):
        while True:
            with self.cv:
                while not self.q:
                    self.cv.wait()
                jid = self.q.pop(0)
                self.busy.add(jid)
            try:
                self.fill(jid)
            except Exception as _oops_e:
                oops.note(_oops_e)
            finally:
                with self.cv:
                    self.busy.discard(jid)

    def fill(self, jid):
        j = self.store.job(jid) or {}
        if j.get("status") != "done":
            return
        try:
            rep = json.loads(j.get("report") or "null")
        except (ValueError, TypeError):
            return
        if not isinstance(rep, dict) or not needs_fill(rep):
            return
        got = None
        if self.ask and not broken({}, rep, j.get("result_text")):
            got = parse_fill(self.ask(jid, fill_prompt(j.get("title"), rep)))
        # 다시 읽어 그사이 바뀐 보고 위에 얹는다(이어서 맡긴 일이 끝나 보고가 새로 쓰였으면 그것은 두고 다시 줄에)
        j2 = self.store.job(jid) or {}
        if (j2.get("report") or "") != (j.get("report") or ""):
            return
        rep["next"] = got or []
        rep["next_by"] = "model" if got is not None else "none"
        rep["next_v"] = FILL_V
        self.store.update_job(jid, quiet=True, report=json.dumps(rep, ensure_ascii=False))
        self.store.changed()


KO_PROMPT = """아래는 일을 마친 AI 가 남긴 요약 한 줄이다. 뜻은 그대로 두고 쉬운 한국어 한 문장(70자 안팎)으로 옮긴다. Claude·Gemini·Mac 같은 이름은 그대로 둔다. 이 앱의 이름은 'plop'이다. 옮긴 문장 하나만 답한다.

%s"""


def plain_fix(store, ask=None, limit=400):
    """plain-1203: 남아 있는 옛 요약을 쉬운 우리말로. 한도·오류 글만 온 결과는 규칙으로 우리말 한 줄, 그 밖에 영어로 남은 요약은 (ask 가 있으면) 한 번 옮긴다.
    → 고친 일 번호 목록"""
    import outgate
    fixed = []
    for r in store.q("SELECT id, report, result_text FROM jobs WHERE report IS NOT NULL ORDER BY id DESC LIMIT ?", (limit,)):
        try:
            rep = json.loads(r["report"])
        except (ValueError, TypeError):
            continue
        if not isinstance(rep, dict) or rep.get("broken"):
            continue
        head = str(rep.get("head") or "")
        body = str(rep.get("said") or r["result_text"] or "")
        no_sum = not re.search(r"^\s*요약\s*[:：]", r["result_text"] or "", re.M)
        new = None
        if no_sum and (outgate.broken_text(head) or (head in ("", "끝났어요.") and outgate.broken_text(body))):
            new = outgate.broken_head(head if outgate.broken_text(head) else body)
            rep.update(head=new, said=new, changes=[], evidence=[], missed="", broken=True, next=[], next_by="none", next_v=FILL_V)
        elif ask and head and outgate.not_korean(head, short=True):
            got = " ".join(str(ask(r["id"], KO_PROMPT % head) or "").split()).strip("\"' ")
            if got and not outgate.not_korean(got, short=True) and len(got) <= outgate.HEAD_MAX + 40:
                new = outgate.fix_brand(got)
                rep["head"] = new
        if new is None:
            continue
        store.update_job(r["id"], quiet=True, report=json.dumps(rep, ensure_ascii=False), summary=outgate.legacy_summary(rep))
        for d in store.q("SELECT id, summary FROM done WHERE job_id=?", (r["id"],)):   # 다른 손이 우리말로 적어 둔 끝남 줄(멈춘 까닭 등)은 그대로
            if not d["summary"] or outgate.broken_text(d["summary"]) or outgate.not_korean(d["summary"], short=True):
                store.x("UPDATE done SET summary=? WHERE id=?", (outgate.legacy_summary(rep), d["id"]))
        fixed.append(r["id"])
    # 보고 없이 끝난 일의 요약 줄(done.summary)에 남은 한도·오류 글
    for r in store.q("SELECT id, summary FROM done ORDER BY at DESC LIMIT ?", (limit,)):
        if outgate.broken_text(r["summary"]) and outgate.broken_head(r["summary"]) != r["summary"]:
            store.x("UPDATE done SET summary=? WHERE id=?", (outgate.broken_head(r["summary"]), r["id"]))
            fixed.append(-r["id"])
    if fixed:
        store.changed()
    return fixed


def install(srv):
    """srv: server 모듈. full_state·GET /jobs/:id 에 next 를 싣고, '다음' 이 없는 끝난 일을 뒤에서 채운다."""
    store, worker, H = srv.STORE, srv.WORKER, srv.H
    import os
    import config

    def reports(ids):
        ids = [i for i in ids if isinstance(i, int)]
        if not ids:
            return {}
        out = {}
        for r in store.q("SELECT id, report, result_text FROM jobs WHERE id IN (%s)" % ",".join("?" * len(ids)), tuple(ids)):
            try:
                rep = json.loads(r["report"]) if r["report"] else None
            except (ValueError, TypeError):
                rep = None
            out[r["id"]] = (rep if isinstance(rep, dict) else None, r["result_text"])
        return out

    conf = lambda: (config.get().get("next_actions") or {})

    def execution_state(state):
        import execution, shipgate
        for item in (state.get("done") or []) + (state.get("jobs") or []):
            if item.get("id") is not None:
                execution.decorate(store, store.job(item["id"]) or item, item)
        state["asks"] = [a for a in state.get("asks", []) if not (
            a.get("kind") == shipgate.KIND and (a.get("job") or {}).get("id")
            and shipgate.last_outcome(store, a["job"]["id"]))]
        return state

    def decorate(state):
        if conf().get("off"):
            return execution_state(state)
        cards = update_cards(store)
        ta = state.get("talk_about") is True
        done = state.get("done") or []
        ids = [d.get("id") for d in done]
        reps, mine = reports(ids), open_mine(store, ids)
        for d in done:
            if d.get("id") is None:
                continue
            rep, rt = reps.get(d["id"], (None, None))
            d["next"] = for_done(d, rep, {"cards": cards, "talk_about": ta, "result_text": rt, "mine": mine})
            d["plan"] = is_plan(d, rep)   # plopfix-487: 앱·웹이 제목만 보고 이대로 만들기를 띄우지 않게
        for j in state.get("jobs") or []:
            if j.get("status") == "failed" or j.get("failed"):
                j["next"] = for_failed(j)
        return execution_state(state)

    def full_state(out):
        try:
            decorate(out)
        except Exception as e:
            srv.sys.stderr.write("[hub] nextact: %s %s\n" % (type(e).__name__, str(e)[:120]))
    hooks.post(srv, "full_state", full_state, by="nextact")

    orig_job = H.r_job

    def r_job(self, qs, jid):
        out = orig_job(self, qs, jid)
        try:
            d = out.get("job") or {}
            if conf().get("off"):
                import execution
                if d.get("id") is not None:
                    execution.decorate(store, store.job(d["id"]) or d, d)
                return out
            if d.get("status") == "done":
                rep, rt = reports([d["id"]]).get(d["id"], (None, None))
                one = {"id": d["id"], "title": d.get("title")}
                row = store.q("SELECT path, summary FROM done WHERE job_id=? ORDER BY at DESC LIMIT 1", (d["id"],))
                if row:
                    one["summary"] = row[0]["summary"]
                    f = H._result_file(row[0]["path"]) if row[0]["path"] else None
                    if f:
                        one["file"] = {"url": "/jobs/%s/file" % d["id"], "kind": f[1], "name": os.path.basename(f[0])}
                rate = store.q("SELECT rate FROM jobs WHERE id=?", (d["id"],))
                if rate and rate[0]["rate"]:
                    one["rate"] = rate[0]["rate"]
                d["next"] = for_done(one, rep, {"cards": update_cards(store), "result_text": rt, "mine": open_mine(store, [d["id"]])})
                # polish-1210 여기서 d["plan"] 을 참·거짓으로 덮으면 GET /jobs/:id 의 단계 목록 job.plan [{t, who, s}](API.md)이 사라졌다.
                # 기획 판정은 위 next 에 이미 들어가고, 웹·앱은 state.done[].plan 만 읽으므로 단계 목록은 그대로 둔다.
            elif d.get("status") == "failed":
                d["next"] = for_failed(d)
            import execution
            execution.decorate(store, store.job(d["id"]) or d, d)
        except Exception as e:
            srv.sys.stderr.write("[hub] nextact job: %s %s\n" % (type(e).__name__, str(e)[:120]))
        return out
    H.r_job = r_job
    for i, r in enumerate(srv.ROUTES):
        if len(r) >= 3 and r[2] is orig_job:
            srv.ROUTES[i] = (r[0], r[1], r_job) + tuple(r[3:])

    # '다음' 채우기: 일 보고가 쓰인 뒤(끝남) 그 보고에 next 가 아예 없으면 가벼운 모델로 한 번
    filler = None
    if not conf().get("fill_off"):
        rw = None
        try:
            rw = worker._gate_rewrite
        except AttributeError:
            pass

        def ask(jid, prompt):
            if not rw:
                return None
            cat = (store.job(jid) or {}).get("cat")
            c = dict(config.get().get("report_gate") or {}, timeout=FILL_TIMEOUT, model=conf().get("model") or FILL_MODEL)
            return rw(jid, c, cat=cat)(prompt)
        filler = Filler(store, ask)
        def finish_job(_out, jid, *a, **kw):
            try:
                threading.Timer(3, filler.push, args=(jid,)).start()   # 보고가 쓰인 뒤에
            except Exception as _oops_e:
                oops.note(_oops_e)
        hooks.post(store, "finish_job", finish_job, by="nextact")

        def backfill():
            time.sleep(20)
            try:   # plain-1203: 옛 요약을 쉬운 우리말로 먼저
                if not conf().get("plain_off"):
                    got = plain_fix(store, ask=ask)
                    if got:
                        srv.sys.stderr.write("[hub] nextact: 옛 요약 %d개를 우리말로 고침\n" % len(got))
            except Exception as e:
                srv.sys.stderr.write("[hub] nextact plain: %s %s\n" % (type(e).__name__, str(e)[:120]))
            try:
                rows = store.q("SELECT DISTINCT d.job_id id FROM done d JOIN jobs j ON j.id=d.job_id WHERE j.status='done' AND j.report IS NOT NULL "
                               "ORDER BY d.at DESC LIMIT ?", (FILL_RECENT,))
                for r in rows:
                    rep = store.job(r["id"]) or {}
                    try:
                        rep = json.loads(rep.get("report") or "null")
                    except (ValueError, TypeError):
                        rep = None
                    if isinstance(rep, dict) and needs_fill(rep):
                        filler.push(r["id"])
            except Exception as _oops_e:
                oops.note(_oops_e)
        if not conf().get("backfill_off"):
            threading.Thread(target=backfill, daemon=True).start()
    return filler
