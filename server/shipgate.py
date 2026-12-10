# -*- coding: utf-8 -*-
"""올리기까지 끝내기 (shipgate, 2026-12-01).

사용자 2026-12-01: "플롭이 왜 올리라고 했는데 안 올리는지, 이런 것들도 살펴봐 줘."

실제 기록에서 본 까닭 (일 #277 "도화지 보정 기능 고치기", 12-01 09:47~09:53)
1. 일 지시문(prompts/work.md)이 "git push·바깥으로 보내기는 지시문이 분명히 요구할 때만", "실제로 올리는 일은 내 할 일"이라고 한다.
   그래서 AI 는 고친 코드를 작업 폴더에만 두고 "시키지 않아서 안 올렸다"로 끝냈다. 나누기 AI 도 끝 조건을 "확인하면 끝"으로 적었다.
2. 모두 맡기기(전부)의 안전선은 운영 서버 일을 "묻지 말고 결과 글에 적어 두고 이어 가라"고 AI 에게 돌려준다(permissions.EVERY_SERVERS).
   그래서 올리기는 카드로도 묻지 않고 '못 한 것' 한 줄로만 남았다. 사람에게는 누를 단추가 없었다.
3. 안전선은 운영 서버 폴더를 "읽기만" 하게 한다고 했지만, 읽기만 하는 명령도 모두 거절했다(autoallow.readonly 가 운영 폴더 이름이
   보이면 무조건 False). 그래서 지금 운영 판도, 실제 사진도 보지 못했다(일 #277 확인 4724·4729).
같은 꼴: #230(MyGarden 새 화면, "'올려 줘'라고 하면 그다음에 진행할게"), #213·#197(앱 새로 설치해야 보임), #229(MyGarden 누끼 커밋 안 함).

고친 것 (worker·server·permissions 는 고치지 않고 바깥에서 감싼다. server.py 끝에서 install(server 모듈))
- 일을 시작할 때 지시문에 [올리기까지] 안내를 붙인다. 고친 것은 실제로 쓰는 곳에 들어가야 끝이다. 할 수 있는 올리기는 끝까지,
  운영 서버처럼 이 차례에 못 하는 것은 모두 준비하고 끝맺는 줄에 "올리기: 무엇을 어디에 | 어떻게"를 적는다.
  부탁에 "올려·배포·푸시" 같은 말이 있거나, 운영 중인 서비스(MySite 등)를 고치는 부탁이면 그 점을 더 분명히 적는다.
- 일이 끝났을 때 "올리기:" 줄이 있거나, 올려 달라는 부탁인데 결과가 "올리지 않음"이면 '올릴까요' 확인 카드를 띄운다(아이폰 알림).
  카드는 일주일 동안 기다린다. 같은 일에 새 카드가 뜨면 앞 카드는 거둔다.
- 카드에서 허용하면 그 일에 이어서(하던 대화를 이어) 올리기를 시킨다. 그 한 차례에서만 운영 서버 폴더를 다루는 것을 허용한다
  (지우기·비밀 파일·Claude 끄기는 그대로 막힘). 거절하면 작업 폴더에 그대로 두고, 나중에 그 일에 "올려"라고 하면 이어서 한다.
- 모두 맡기기에서 운영 서버 폴더를 읽기만 하는 명령은 지나가게 한다(쓰기·다시 켜기는 그대로 거절).
"""
from __future__ import annotations
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json, re, sys, threading, time
import config

KIND = "올리기"
SHIP_OK = "ship_ok:%d"       # 일 번호 → {"at", "aid", "what"}: 카드에서 허락받은 한 차례 동안만 운영 서버 폴더를 다룬다
SHIP_CARD = "ship_card:%d"   # 일 번호 → {"aid", "at"}: 지금 떠 있는 올리기 카드
SHIP_RUN = "ship_run:%d"     # 일 번호 → 허락받고 이어 하는 차례가 시작된 시각
OK_FOR = 24 * 3600           # 허락은 하루 안에 시작한 차례에만
CARD_WAIT = 7 * 24 * 3600
SHIP_QUIET = "ship_quiet:%d"   # 일 번호 → {"what","how","at"}: 사람이 이어서 고치는 중이라 카드 대신 결과 화면 '올리기' 단추로 둔다 (askship-1203)

# 부탁에 올리라는 말이 있나. "일로 올려", "플롭 고치기로 올려"처럼 일 목록에 올리라는 말은 뺀다.
SAID = re.compile(r"올려|올리자|올리고|올릴래|올리기|배포|푸시|\bpush\b|(운영|서버|사이트|실서버|라이브|앱|테스트\s*플라이트|testflight)\S{0,4}\s*(반영|적용|넣어|올)", re.I)
NOT_SAID = re.compile(r"(일로|할\s*일로|목록에|플롭\s*고치기로|대화로|여기|채팅에|카톡에|인스타에?|사진(을|도)?)\s*(바로\s*)?올려")
LIVE_BASE = r"운영\s*중|운영\s*서버|사이트|홈페이지"   # 실제로 쓰는 서비스를 고친다는 말 (사람마다 더할 말은 config live_words)


class _Live:
    """LIVE.search(t): 기본 말 + config live_words. 설정이 바뀌면 다시 짓는다."""
    _key, _rx = None, None

    def search(self, t):
        try:
            words = [str(w) for w in (config.get().get("live_words") or []) if str(w).strip()]
        except Exception:
            words = []
        key = tuple(words)
        if key != self._key:
            parts = [w for w in words if _ok_rx(w)] + [LIVE_BASE]
            self._key, self._rx = key, re.compile("|".join(parts), re.I)
        return self._rx.search(t)


def _ok_rx(w):
    try:
        re.compile(w)
        return True
    except re.error:
        return False


LIVE = _Live()
FIX = re.compile(r"고쳐|고치|수정|바꿔|바꾸|개선|오류|버그|안\s*돼|안\s*되|날아|깨[져지졌]|사라|이상해|느려")
LINE = re.compile(r"^\s*올리기\s*[:：]\s*(.+)$", re.M)
NONE = re.compile(r"^(없음|없어요|없습니다|다 올림|올렸음|올렸어요|끝)")
# 올리기 줄이 없을 때: 올려 달라는 부탁이었는데 결과가 올리지 않았다고 하는가
UNSHIPPED = re.compile(r"(올리지|배포하지|반영하지|푸시하지|넣지)\s*(는\s*)?않|올리지는|작업\s*폴더에만|"
                       r"(운영|테스트\s*플라이트|앱\s*스토어|기기)\S{0,6}\s*(아직\s*)?(안|못)\s*(올|넣|반영)|"
                       r"(운영에|운영\s*서버에)\S{0,4}\s*(는\s*)?(아직\s*)?(손대지|올리지)")

_tl = threading.local()

# 이어 시킨 말이 하는 일을 바꾸면 일 이름도 바꾼다 (2026-12-01 사용자: "보정 대비 시안 만들기 > 실전 적용하기 했는데 아직도 이름은 시안 만들기")
RESUME = ("멈췄던 일이다", "서버가 다시 켜져서", "사용 한도 때문에", "방금 멈췄다")   # 하던 것을 잇기만 하는 말: 이름은 그대로
TITLE = re.compile(r"^\s*제목\s*[:：]\s*(.+)$", re.M)


def user_followup(j):
    fu = str((j or {}).get("followup") or "").lstrip()
    return bool(fu) and not fu.startswith(RESUME)


def title_guide(j):
    return ("\n\n[일 이름]\n- 지금 일 이름은 '%s'이다. 이번에 이어 시킨 말로 하는 일이 달라졌으면(예: 시안 만들기 → 고른 시안을 실제로 넣기), "
            "끝맺는 줄에 '제목: (새 일 이름, 15자 안팎, \"~하기\" 꼴)' 한 줄을 넣는다. 하는 일이 같으면 쓰지 않는다." % ((j or {}).get("title") or ""))


def new_title(text, old):
    found = [m.strip().strip("`\"'「」 ") for m in TITLE.findall(text or "")]
    t = found[-1][:40] if found else ""
    if not t or t == (old or "") or re.match(r"^(없음|그대로|같음)", t):
        return None
    return t


def intent(raw):
    """부탁의 올리기 뜻: "said"(올려 달라고 함) | "live"(운영 중인 서비스를 고쳐 달라고 함) | None"""
    t = " ".join(str(raw or "").split())
    if SAID.search(NOT_SAID.sub(" ", t)):
        return "said"
    if LIVE.search(t) and FIX.search(t):
        return "live"
    return None


def _live_dirs():
    """운영 중인 서버 이름(config live_services)을 넣은 첫머리."""
    try:
        names = [str(x) for x in (config.get().get("live_services") or []) if str(x).strip()]
    except Exception:
        names = []
    return "- 운영 중인 서버(%s)" % ", ".join(names) if names else "- 운영 중인 서버"


def guide(j, owner="사용자"):
    """일을 시작할 때 지시문 끝에 붙이는 안내."""
    how = intent((j or {}).get("raw"))
    lines = ["", "", "[올리기까지]"]
    if how == "said":
        lines.append("- %s이(가) 이 부탁에서 올려 달라고 했다. 실제로 쓰는 곳에 들어가 확인까지 되는 것이 이 일의 끝이다." % owner)
    elif how == "live":
        lines.append("- 지금 실제로 쓰고 있는 서비스를 고치는 부탁이다. '올려'라고 쓰지 않았어도 %s이(가) 바라는 것은 그 서비스에서 고쳐진 것을 보는 것이다." % owner)
    lines += [
        "- 고친 것을 작업 폴더에만 두고 끝내지 않는다. 그 프로젝트 규칙대로 기록(커밋)하고 시험을 돌린다.",
        "- 올려 달라는 말이 있으면 네가 할 수 있는 올리기(가지 올리기, 앱 새 판 넣기 등)는 끝까지 한다. 그 말이 없으면 바깥으로 올리는 것은 하지 않고 아래 '올리기:' 줄로 묻는다.",
        _live_dirs() + "에 넣는 것은 이 차례에서 하지 않는다. 대신 그 프로젝트의 운영 반영 절차(AGENTS.md 등)를 읽고 바로 올릴 수 있게 모두 준비한다(올릴 커밋, 지금 운영 판이 그 조상인지, 차례).",
        "- 아직 올리지 않은 것이 남으면 끝맺는 줄에 아래 한 줄을 꼭 넣는다. plop 이 이 줄을 보고 %s에게 '올릴까요' 카드를 띄우고, 허락하면 이 일에 이어서 너에게 올리기를 맡긴다. \"시키지 않아서 안 올렸다\"로만 끝내지 않고, 이 줄을 '내가 할 일'로 넘기지도 않는다." % owner,
        "올리기: (무엇을 어디에, 20자 안팎) | (어떻게 올리고 무엇으로 확인하는지, 되돌리는 법 한두 문장, 쉬운 말)",
        "- 다 올렸거나 올릴 것이 없는 일(조사, 답하기, 문서)이면 이 줄을 쓰지 않는다.",
    ]
    return "\n".join(lines)


def ship_text(owner, what, when):
    return ("[올리기 허락] %s이(가) %s에 plop 카드에서 '%s' 올리기를 허락했다. 이 일에서 준비한 것을 지금 올린다.\n"
            "- 그 프로젝트의 운영 반영 절차(AGENTS.md 등)를 처음부터 끝까지 그대로 따른다. 지금 운영 판 확인, 자료 백업, 새 판 풀기, 바꾸기, 다시 켜기, 상태와 첫 화면 확인까지.\n"
            "- 이 차례에 한해 이 일이 올릴 운영 서버 폴더를 다루는 것이 허락됐다. 다른 운영 서버는 건드리지 않는다. 지우기와 비밀 파일은 여전히 안 된다.\n"
            "- 확인에서 문제가 보이면 바로 앞 판으로 되돌리고 그렇게 했다고 적는다.\n"
            "- 끝나면 올린 판, 되돌릴 판, 확인한 것을 결과에 적는다. 다 올렸으면 '올리기:' 줄은 쓰지 않는다. 못 올렸으면 왜 못 했는지 '못 한 것:'에 적고 '올리기:' 줄을 다시 쓴다."
            % (owner, when, what))


def parse(text):
    """결과 글에서 올리기 줄을 꺼낸다 → (무엇, 어떻게) 또는 None"""
    found = [m.strip() for m in LINE.findall(text or "") if m.strip() and not NONE.match(m.strip())]
    if not found:
        return None
    what, _, how = found[-1].partition("|")
    return what.strip(" `\"'")[:80] or "고친 것", how.strip()[:400]


def install(srv):
    """server 모듈을 받아 일꾼·창고·허락 판단을 감싼다."""
    import config, permissions
    store, worker = srv.STORE, srv.WORKER
    import worker as worker_mod
    fix_tag = getattr(worker_mod, "PLOPFIX_TAG", "[플롭 고치기] ")

    def owner():
        try:
            return config.owner_name()
        except Exception:
            return "사용자"

    READ_NEEDS = ("think", "research", "write", "files")   # polish-1210 알아보기만 한 일

    def skip(j):
        return (not j or j.get("kind") in ("review", "quick") or str(j.get("body") or "").startswith(fix_tag)
                or str(j.get("raw") or "").startswith(fix_tag)
                or (j.get("need") in READ_NEEDS and not user_followup(j) and not intent(j.get("raw"))))

    def ok_for(jid):
        try:
            g = store.get(SHIP_OK % int(jid)) if jid else None
        except Exception:
            g = None
        return bool(g and time.time() - float(g.get("at") or 0) < OK_FOR)

    # ---- 1. 일을 시작할 때 지시문에 [올리기까지]
    def read_prompt(base, name):
        try:
            j = getattr(_tl, "job", None)
            if name == "work.md" and j:
                if user_followup(j) and j.get("kind") not in ("review", "quick"):
                    base += title_guide(j)
                if not skip(j):
                    return base + guide(j, owner())
        except Exception as e:
            sys.stderr.write("[hub] shipgate 안내: %s\n" % type(e).__name__)
        return base

    hooks.post(worker_mod, "read_prompt", read_prompt, by="shipgate")

    # ---- 2. 일이 끝나면 올리기 카드, 허락받은 차례가 끝나면 허락을 거둔다
    def run_one(raw_run_one, jid, *a, **k):   # c2-1210 끼울 자리 worker._run_one (모든 인자 그대로)
        j0 = store.job(jid) or {}
        _tl.job = j0
        _tl.retitle = j0.get("title") if user_followup(j0) and j0.get("kind") not in ("review", "quick") else None
        shipping = ok_for(jid) and str(j0.get("followup") or "").startswith("[올리기 허락]")
        if shipping:
            store.set(SHIP_RUN % jid, time.time())
        try:
            out = raw_run_one(jid, *a, **k)
        finally:
            _tl.job = None
            _tl.retitle = None
        if out == "next":
            return out
        try:
            j = store.job(jid) or {}
            if shipping and j.get("status") in ("done", "failed", "canceled"):
                store.set(SHIP_OK % jid, None)
                store.set(SHIP_RUN % jid, None)
            if j.get("status") == "done" and not skip(j):
                after_done(j, shipping)
            t = store.get("ship_after:%d" % jid)   # 하는 중에 허락받은 것: 끝나자마자 이어서 올린다
            if t and j.get("status") in ("done", "failed", "canceled"):
                store.set("ship_after:%d" % jid, None)
                store.update_job(jid, status="queued", step=1, error=None, followup=t)
                worker.wake.set()
        except Exception as e:
            sys.stderr.write("[hub] shipgate 끝: %s\n" % type(e).__name__)
        return out

    hooks.around(worker, "_run_one", run_one, by="shipgate")

    def after_done(j, shipping):
        text = j.get("result_text") or ""
        last = text[-6000:]
        got = parse(last)
        how = intent(j.get("raw"))
        if not got and how and UNSHIPPED.search(last):
            got = ("고친 것을 실제로 쓰는 곳에", "")
        if not got:
            return
        target = j["parent"] if j.get("parent") else j["id"]
        if j.get("parent"):   # 미션: 큰 일이 다 끝났을 때 한 번만 묻는다
            store.set("ship_want:%d" % target, {"what": got[0], "how": got[1], "from": j["id"]})
            return
        card(target, got[0], got[1], said=(how == "said"), again=shipping)

    raw_step = getattr(worker, "_project_step", None)
    if raw_step:
        def project_step(pid):
            out = raw_step(pid)
            try:
                p = store.job(pid) or {}
                w = store.get("ship_want:%d" % pid)
                if w and p.get("status") == "done":
                    store.set("ship_want:%d" % pid, None)
                    card(pid, w.get("what") or "고친 것", w.get("how") or "", said=(intent(p.get("raw")) == "said"))
            except Exception as e:
                sys.stderr.write("[hub] shipgate 큰 일: %s\n" % type(e).__name__)
            return out
        worker._project_step = project_step

    def card(jid, what, how, said=False, again=False):
        j = store.job(jid) or {}
        if store.get(SHIP_QUIET % jid) and not said and not again:
            # 2026-12-03 사용자: "피드백 주는데 왜 계속 허용하라고 뜨는거야". 이어서 고치는 동안은 확인 카드를 다시 띄우지 않고
            # 결과 화면에 '올리기' 단추로만 둔다. 사람이 그 단추를 누르거나 '올려'라고 하면 그때 올린다.
            store.set(SHIP_QUIET % jid, {"what": what, "how": how, "at": time.time()})
            store.note(jid, "올릴 것이 남았어요: %s. 결과 화면의 '올리기'로 올릴 수 있어요." % what, quiet=True)
            return
        old = store.get(SHIP_CARD % jid) or {}
        if old.get("aid"):
            a = store.ask(int(old["aid"]))
            if a and a.get("status") == "pending":
                if float(old.get("at") or 0) >= float(j.get("finished") or 0) - 1:
                    return   # 이번에 끝난 것으로 이미 여쭘 (모델을 바꿔 이어 한 차례가 겹칠 때)
                raw_decide(int(old["aid"]), False, note="새 올리기 카드로 바뀜", status="expired")
        title = (j.get("title") or "맡긴 일")[:40]
        head = "올려 달라고 하셨던 일이에요. " if said else ""
        if again:
            head = "올리다가 멈췄어요. "
        say = how or "AI 가 올릴 준비를 마쳤어요."
        live = bool(LIVE.search(what + " " + how))
        more = {"say": say, "does": [what],
                "if_yes": ("이 일에 이어서 운영 서버에 넣고 잘 도는지 확인해요. 문제가 있으면 앞 판으로 되돌려요." if live else
                           "이 일에 이어서 바로 올리고 잘 됐는지 확인해요."),
                "if_no": "고친 것은 그대로 남아 있어요. 결과 화면의 '올리기'를 누르거나 '올려'라고 하면 그때 올려요.",
                "later": True, "ship": True}
        aid = store.add_ask(KIND, "'%s' 올릴까요" % title, head + what + (" · " + how if how else ""), title,
                            job_id=jid, blocking=False, timeout=CARD_WAIT, cat="servers",
                            why=("고친 것이 아직 운영 서버에 들어가지 않았어요. 올리기를 고르면 이 한 번만 운영 서버를 다뤄요." if live else
                                 "고친 것은 작업 폴더에 저장돼 있고, 아직 '%s'만 하지 않았어요. 미뤄도 잃는 것은 없어요." % what), more=more)
        store.set(SHIP_CARD % jid, {"aid": aid, "at": time.time(), "what": what})
        store.note(jid, "올리기를 여쭤봤어요: " + what, quiet=True)

    def finish_job(jid, summary, path, result_text=None, *a, **k):
        try:
            old = getattr(_tl, "retitle", None)
            j = getattr(_tl, "job", None) or {}
            t = new_title(result_text, old) if old is not None and j.get("id") == jid else None
            if t:
                store.update_job(jid, quiet=True, title=t)
                store.note(jid, "이어 시킨 일에 맞춰 이름을 바꿨어요: %s → %s" % (old, t), quiet=True)
        except Exception as e:
            sys.stderr.write("[hub] shipgate 이름: %s\n" % type(e).__name__)

    hooks.pre(store, "finish_job", finish_job, by="shipgate")

    # ---- 3. 카드에 답하면: 허락은 이어서 올리기, 거절은 그대로 두기
    raw_decide = store.decide

    def decide(aid, allow, note=None, status=None):
        ok = raw_decide(aid, allow, note=note, status=status)
        if not ok:
            return ok
        try:
            a = store.ask(int(aid)) or {}
            if a.get("kind") == KIND and a.get("job_id"):
                answered(int(a["job_id"]), a, allow and (status in (None, "allowed")))
        except Exception as e:
            sys.stderr.write("[hub] shipgate 답: %s\n" % type(e).__name__)
        return ok

    store.decide = decide

    # 일이 끝나면 일꾼이 그 일의 카드를 모두 거두는데(worker._slot), 올리기 카드는 일이 끝난 뒤에 답하는 것이라 남겨 둔다
    def cancel_asks_of(jid):
        for r in store.q("SELECT id FROM asks WHERE status='pending' AND job_id=? AND IFNULL(kind,'')!=?", (jid, KIND)):
            store.decide(r["id"], False, status="expired")

    store.cancel_asks_of = cancel_asks_of

    # 사람이 그 일에 이어서 말하면(피드백·고쳐 달라는 말) 떠 있는 올리기 카드는 거둔다. 고친 뒤 결과가 바뀌니 그 카드는 낡은 것이다.
    # 다음 차례가 끝나도 카드를 다시 띄우지 않고 결과 화면 '올리기' 단추로 둔다 (askship-1203, 모든 일 공통)
    raw_update = store.update_job

    def drop_card(jid, why):
        c = store.get(SHIP_CARD % jid) or {}
        if not c.get("aid"):
            return False
        a = store.ask(int(c["aid"]))
        store.set(SHIP_CARD % jid, None)
        if a and a.get("status") == "pending":
            raw_decide(int(c["aid"]), False, note=why, status="expired")
            store.set(SHIP_QUIET % jid, {"what": c.get("what") or "고친 것", "how": "", "at": time.time()})
            return True
        return False

    def update_job(jid, quiet=False, **f):
        out = raw_update(jid, quiet=quiet, **f)
        try:
            fu = str(f.get("followup") or "").lstrip()
            if fu and not fu.startswith(RESUME) and not fu.startswith("[올리기 허락]"):
                j = store.job(int(jid)) or {}
                ids = [int(jid)] + ([int(j["parent"])] if j.get("parent") else [])   # 미션에 말해도 큰 일의 카드를 거둔다
                if any([drop_card(i, "이어서 말씀하신 것을 먼저 해요") for i in ids]):
                    store.changed()
                if SAID.search(NOT_SAID.sub(" ", " ".join(fu.split()))):
                    for i in ids:
                        store.set(SHIP_QUIET % i, None)   # '올려'라고 했으니 이번 차례 끝에 못 올린 것은 다시 묻는다
                elif j.get("parent"):
                    store.set(SHIP_QUIET % int(j["parent"]), store.get(SHIP_QUIET % int(j["parent"])) or {"what": "고친 것", "how": "", "at": time.time()})
        except Exception as e:
            sys.stderr.write("[hub] shipgate 이어 말하기: %s\n" % type(e).__name__)
        return out

    store.update_job = update_job

    try:
        import nextact
        def for_done(items, done, rep, ctx):
            try:
                jid = int(done.get("id"))
                q = store.get(SHIP_QUIET % jid)
                # 2026-12-04 사용자 "결과 나왔는데 왜 올리는 건 바로 요청할 수 없는지": 올릴 것이 남아 있으면
                # (확인 카드가 떠 있든, 이어 고치는 중이라 카드를 접었든) 결과 화면 맨 앞 단추로 '올리기'를 둔다.
                c = store.get(SHIP_CARD % jid) or {}
                if not q and c.get("aid"):
                    a = store.ask(int(c["aid"]))
                    if a and a.get("status") == "pending":
                        q = {"what": c.get("what") or "고친 것"}
                if q and not any(b.get("id") == "ship" for b in items):
                    what = q.get("what") or "고친 것"
                    b = {"id": "ship", "label": "올리기", "do": "follow", "place": "dock", "primary": True,
                         "text": "올려 줘. 이 일에서 준비해 둔 것(%s)을 올리고 잘 됐는지 확인까지 해 줘." % what}
                    items = [dict(x, primary=False) for x in items]
                    items.insert(0, b)
            except Exception as _oops_e:
                oops.note(_oops_e)
            return items

        hooks.post(nextact, "for_done", for_done, by="shipgate")
    except Exception as e:
        sys.stderr.write("[hub] shipgate 단추: %s\n" % type(e).__name__)

    def answered(jid, a, allow):
        c = store.get(SHIP_CARD % jid) or {}
        if c.get("aid") == a.get("id"):
            store.set(SHIP_CARD % jid, None)
        if not allow:
            if a.get("status") != "expired":   # 사람이 '나중에'를 고름: 이어서 고치는 동안 다시 묻지 않는다
                store.set(SHIP_QUIET % jid, {"what": c.get("what") or "고친 것", "how": "", "at": time.time()})
            store.note(jid, "올리기는 미뤘어요. 고친 것은 작업 폴더에 그대로 있어요.", quiet=True)
            store.changed()
            return
        what = c.get("what") or "고친 것"
        store.set(SHIP_QUIET % jid, None)
        store.set(SHIP_OK % jid, {"at": time.time(), "aid": a.get("id"), "what": what})
        text = ship_text(owner(), what, time.strftime("%H:%M"))
        j = store.job(jid) or {}
        if j.get("status") in ("done", "canceled", "failed"):
            m = store.q("SELECT MIN(pos) m FROM jobs WHERE status IN ('planning','queued')")[0]["m"]
            pos = (m if m is not None else (j.get("pos") or 0)) - 1
            store.update_job(jid, status="queued", step=1, error=None, followup=text, pos=pos)
        elif j.get("status") == "queued" and j.get("followup"):
            store.update_job(jid, followup=text + "\n\n" + j["followup"])
        else:
            store.set("ship_after:%d" % jid, text)   # 지금 하는 중: 끝나면 이어서
        store.note(jid, "올리기를 허락받아 이어서 올려요.", quiet=True)
        try:
            worker.wake.set()
        except Exception as _oops_e:
            oops.note(_oops_e)
        store.changed()

    # ---- 4. 허락 판단: 허락받은 차례는 운영 서버 폴더를 다룬다, 모두 맡기기에서 읽기만 하는 것은 지나간다
    H = srv.H
    raw_tool_ask = H._tool_ask

    def tool_ask(self, d, job_id, j):
        _tl.ask_job = job_id
        try:
            return raw_tool_ask(self, d, job_id, j)
        finally:
            _tl.ask_job = None

    H._tool_ask = tool_ask

    raw_mode = permissions.mode

    def mode(cat, *a, **k):
        if cat == "servers" and ok_for(getattr(_tl, "ask_job", None)):
            return "allow"
        return raw_mode(cat, *a, **k)

    permissions.mode = mode

    raw_stop = permissions.every_stop

    def every_stop(cat, tool_name, tool_input, *a, **k):
        if cat == "servers":
            if ok_for(getattr(_tl, "ask_job", None)):
                return None
            ti = tool_input if isinstance(tool_input, dict) else {}
            if tool_name == "Bash":
                try:
                    if permissions.readonly(str(ti.get("command") or "")):
                        return None   # 운영 폴더를 읽기만 함 (안전선이 원래 말한 대로)
                except Exception as _oops_e:
                    oops.note(_oops_e)
        return raw_stop(cat, tool_name, tool_input, *a, **k)

    permissions.every_stop = every_stop
    return True
