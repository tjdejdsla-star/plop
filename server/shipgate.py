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
같은 꼴: #230(숲 새 화면, "'올려 줘'라고 하면 그다음에 진행할게"), #213·#197(앱 새로 설치해야 보임), #229(숲 누끼 커밋 안 함).

고친 것 (worker·server·permissions 는 고치지 않고 바깥에서 감싼다. server.py 끝에서 install(server 모듈))
- 일을 시작할 때 지시문에 [올리기까지] 안내를 붙인다. 고친 것은 실제로 쓰는 곳에 들어가야 끝이다. 할 수 있는 올리기는 끝까지,
  운영 서버처럼 이 차례에 못 하는 것은 모두 준비하고 끝맺는 줄에 "올리기: 무엇을 어디에 | 어떻게"를 적는다.
  부탁에 "올려·배포·푸시" 같은 말이 있거나, 운영 중인 서비스(SHOP 등)를 고치는 부탁이면 그 점을 더 분명히 적는다.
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
import os
import connectors, permissions

KIND = "올리기"
SHIP_OK = "ship_ok:%d"       # 일 번호 → {"at", "aid", "what"}: 카드에서 허락받은 한 차례 동안만 운영 서버 폴더를 다룬다
SHIP_CARD = "ship_card:%d"   # 일 번호 → {"aid", "at"}: 지금 떠 있는 올리기 카드
SHIP_RUN = "ship_run:%d"     # 일 번호 → 허락받고 이어 하는 차례가 시작된 시각
OK_FOR = 24 * 3600           # 허락은 하루 안에 시작한 차례에만
CARD_WAIT = 7 * 24 * 3600
SHIP_QUIET = "ship_quiet:%d"   # 일 번호 → {"what","how","at"}: 사람이 이어서 고치는 중이라 카드 대신 결과 화면 '올리기' 단추로 둔다 (askship-1203)
SHIP_HOLD = "ship_hold:%d"     # 일 번호 → 시각: 이어서 고치는 중. 이번 차례에 올릴 것이 나오면 카드 대신 단추로 둔다. 이것만으로는 단추를 붙이지 않는다
SHIP_DONE = "ship_done:%d"     # 일 번호 → {"at", "finished"}: 허락받은 올리기 차례가 잘 끝남. 그 차례 결과에는 '올리기'를 다시 붙이지 않는다 (플롭-600)
# 플롭-600 사용자 "올렸는데 자꾸 올리기 뜨는 문제": 다시 누른 차례가 "이미 올라가 있어 새로 올리지 않았어요"라고 하면 UNSHIPPED 가 걸려 카드가 또 떴다
ALREADY = re.compile(r"이미[^.\n,]{0,20}?(올라가|올라와|올렸|반영돼|반영되어|반영했|반영됨|적용돼|적용되어|적용했|처리돼|처리되어|들어가\s*있|넣었|배포했|배포돼)")
NO_CHANGE = re.compile(r"^\s*바뀐\s*것\s*[:：]\s*(없음|없어요|없습니다)\s*$", re.M)
# "올리기 전 상태는 백업했어요", "근거: 올리기 전 자료 백업이 있고"처럼 올리는 절차를 말한 것은 안 올림이 아니다 (플롭-600 일 #564)
BEFORE_SHIP = re.compile(r"(올리기|배포|반영|업로드|설치|바꾸기|넣기)\s*전[^.\n,]{0,24}?(백업|상태|판|자료|기록|사본|모습|화면)")
FAILED = re.compile(r"(올리기|배포|반영|업로드|설치)\s*(는|은)?\s*(아직\s*)?(전이|하지\s*않(?!은|는|도록|게|으면|을|아도|았거나|았는데|았을)|안\s*했|못\s*했)|"
                    r"아직\s*(안|못)\s*(올|넣|반영|배포|풀)|(못|안)\s*올렸|"
                    r"(올리|넣|반영하|배포하|풀)지\s*(는\s*)?(?:않(?!은|는|도록|게|으면|을|아도|았거나|았는데|았을)|못(?!한|하는|하도록|하게|하면|할|했거나|했는데|했을))|올리기\s*전이")
SHIP_NOTES = ("결과 화면에서 '올리기'를 눌러", "올리기를 허락받아", "맞춰 올리기:")   # 이 쪽지 뒤에 돈 차례 = 올리기 차례


def strip_done(text):
    """플롭-600: 올리는 절차를 말한 마디와 '이미 올렸다'는 마디만 빼고 남은 글. 같은 글의 다른 마디의 '못 올림'은 그대로 남는다."""
    parts = re.split(r"[.\n!?;,]", BEFORE_SHIP.sub(" ", str(text or "")))
    return " ".join(p for p in parts if not ALREADY.search(p))


def ship_failed(text):
    """올리기 차례 결과 글이 못 올렸다고 하나 (올리기 줄·못 올림·안 올림, 일부만 올린 것도)."""
    t = str(text or "")
    if parse(t) or re.search(r"^\s*못 한 것\s*[:：]\s*(?!없(?:음|어요|습니다)\s*[.。]?\s*$)\S", t, re.M):
        return True
    rest = " ".join(strip_done(t).split())
    return bool(UNSHIPPED.search(rest) or FAILED.search(rest))

# 부탁에 올리라는 말이 있나. "일로 올려", "플롭 고치기로 올려"처럼 일 목록에 올리라는 말과 기능 이름으로서의 '올리기'는 뺀다.
# 플롭-816: '배포판 전체 화면 캡처해 보여주기', '지금 배포된 버전에서 데모'처럼 배포를 이름으로 쓴 말은 올려 달라는 말이 아니다.
SAID = re.compile(r"올려|올리자|올리고|올릴래|올리기|배포(?!\s*(?:판|본|된|되어|돼\s*있|중인|버전|용\s*(?:앱|판)))|푸시|\bpush\b|(운영|서버|사이트|실서버|라이브|앱|테스트\s*플라이트|testflight)\S{0,4}\s*(반영|적용|넣어|올)", re.I)
NOT_SAID = re.compile(
    r"(일로|할\s*일로|목록에|플롭\s*고치기로|대화로|여기|채팅에|카톡에|인스타에?|사진(을|도)?)\s*(바로\s*)?올려|"
    r"올리기\s*(?:가|는|도|만|와|과|랑|이랑|뜨는|버튼|단추|카드|알고리즘|로직|규칙|조건|문제|오류|버그|기능|화면|표시|안내|문구|쪽|부분)"
)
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


@oops.give(False, re.error)
def _ok_rx(w):
    re.compile(w)
    return True


LIVE = _Live()
FIX = re.compile(r"고쳐|고치|수정|바꿔|바꾸|개선|오류|버그|안\s*돼|안\s*되|날아|깨[져지졌]|사라|이상해|느려")
LINE = re.compile(r"^\s*올리기\s*[:：]\s*(.+)$", re.M)
NONE = re.compile(r"^(없음|없어요|없습니다|다 올림|올렸음|올렸어요|끝)")
# 올리기 줄이 없을 때: 올려 달라는 부탁이었는데 결과가 올리지 않았다고 하는가 (조건·수식 표현 '올리지 않은 상태' 등은 제외)
UNSHIPPED = re.compile(r"(올리지|배포하지|반영하지|푸시하지|넣지)\s*(는\s*)?않(?!은|는|도록|게|으면|을|아도|았거나|았는데|았을)|올리지는|작업\s*폴더에만|"
                       r"(운영|테스트\s*플라이트|앱\s*스토어|기기)\S{0,6}\s*(아직\s*)?(안|못)\s*(올|넣|반영)|"
                       r"(운영에|운영\s*서버에)\S{0,4}\s*(는\s*)?(아직\s*)?(손대지|올리지)")
_STAGE_MARK = re.compile(r"^\s*\[(?:검토|단계\s*\d+)\]\s*$", re.M)


def final_section(text):
    """중간 진행 안내([단계 N])를 빼고 마지막 결론 부분만 돌려준다."""
    t = str(text or "")
    marks = list(_STAGE_MARK.finditer(t))
    if marks:
        tail = t[marks[-1].end():].strip()
        if len(tail) >= 20:
            return tail
    return t

_tl = threading.local()

# 이어 시킨 말이 하는 일을 바꾸면 일 이름도 바꾼다 (2026-12-01 사용자: "보정 대비 시안 만들기 > 실전 적용하기 했는데 아직도 이름은 시안 만들기")
RESUME = ("멈췄던 일이다", "서버가 다시 켜져서", "사용 한도 때문에", "방금 멈췄다")   # 하던 것을 잇기만 하는 말: 이름은 그대로
# 사람이 아니라 plop 이 스스로 이어 시킨 말: 검토에서 나온 지적 고치기, 합칠 때 겹친 것 풀기, 사본 다시 확인하기.
# 사람이 이어 말한 것으로 보면 부탁하지도 않은 '올리기'가 붙고 이름이 바뀐다.
AUTO = re.compile(r"다른 AI\(.{0,40}?\)가 네 결과를 검토하고|고친 것을 plop 에 합치려는데|\[각자 자리\]|사본을 다시 확인하고 바뀐 결과를|\[마지막 확인\]")
TITLE = re.compile(r"^\s*제목\s*[:：]\s*(.+)$", re.M)


def user_followup(j):
    fu = str((j or {}).get("followup") or "").lstrip()
    return bool(fu) and not fu.startswith(RESUME) and not AUTO.match(fu)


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


# ---- 플롭-816 변경 기록: 화면 찍기·조사만 한 일(#801)에 '올리기'를 붙이지 않으려고 본다.
# 임시·결과 자리(작업 기록, 화면 사진, 시험용 사본)에 쓴 것은 올릴 변경이 아니다.
SCRATCH = ("drafts", "tmp", "reports", "notes")   # 작업실 안
SCRATCH_OUT = ("~/.cache", "~/Library/Caches", "/tmp", "/private/tmp", "/var/folders", "/dev")
_GIT_CHANGE = re.compile(r"\bgit\b[^;&|\n]*\b(commit|push|apply|am|merge|rebase|cherry-pick|reset|checkout|restore|revert|pull|stash|switch)\b")
_DEPLOY = re.compile(r"install-mac\.sh|testflight\.sh|아이폰에-설치|맥앱-설치|\bdeploy\b|\bwrangler\b|\bvercel\b|\bfly\s+deploy|launchctl\s+(kickstart|load|bootstrap)")
_COPY = {"cp", "mv", "rsync", "ditto", "ln", "install", "tee", "touch", "mkdir", "rm", "rmdir", "truncate", "unzip", "tar", "patch"}


def _scratch(p, cwd=None):
    home = os.path.expanduser("~")

    def full(x):
        x = str(x or "").strip("\"'")
        if x.startswith("~"):
            x = home + x[1:]
        return x.replace("${HOME}", home).replace("$HOME", home)
    p = full(p)
    if p.startswith(("$TMPDIR", "${TMPDIR}")):
        return True
    if not p.startswith("/"):
        cwd = full(cwd)
        if cwd.startswith(("$TMPDIR", "${TMPDIR}")):
            return True
        if not cwd.startswith("/"):
            return False
        p = os.path.join(cwd, p)
    p = os.path.normpath(p)
    c = config.get()
    roots = [os.path.join(config.workshop_dir(), r) for r in SCRATCH] + [os.path.join(config.work_dir(), str(c.get("trash") or "_정리대기"))]
    roots.append(os.path.join(config.DATA, "verify"))   # 검토하는 AI 가 확인하려고 쓰는 자리
    roots = [os.path.normpath(os.path.expanduser(r)) for r in roots + list(SCRATCH_OUT)]
    tmp = os.environ.get("TMPDIR")
    if tmp:
        roots.append(os.path.normpath(tmp))
    return any(p == r or p.startswith(r + "/") for r in roots)


def _cmd_changes(cmd):
    """셸 명령 하나가 임시 자리 밖을 바꾸었나. 모르면 True."""
    import appupdate
    c = str(cmd or "")
    if appupdate._read_only_cmd(c):
        return False
    if _DEPLOY.search(c):
        return True
    segs = appupdate._segments(c, keep=True)
    if segs is None:   # 따옴표가 깨진 명령: 바꾸는 말이 있으면 바뀐 것으로 본다
        return bool(_GIT_CHANGE.search(c) or re.search(r"sed\s+(-\S+\s+)*-i|>", c))
    cwd, var = None, {}
    for w in segs:
        w = [re.sub(r"\$\{?([A-Za-z_]\w*)\}?", lambda m: var.get(m.group(1), m.group(0)), x) for x in w]
        while w and re.match(r"^[A-Za-z_]\w*=", w[0]):
            k, v = w[0].split("=", 1)
            var[k] = v
            w = w[1:]
        outs = [x[1:] for x in w if x.startswith(">")]
        w = [x for x in w if not x.startswith(">")]
        if outs and not all(_scratch(x, cwd) for x in outs):
            return True
        if not w:
            continue
        name = w[0].rsplit("/", 1)[-1]
        if name == "cd":
            x = w[1] if len(w) > 1 else "~"
            if x.startswith(("/", "~", "$")):
                cwd = x
            elif cwd and cwd.startswith(("/", "~")):   # cd .. 처럼 앞 자리에서 옮김
                cwd = os.path.normpath(os.path.join(os.path.expanduser(cwd), x))
            else:
                cwd = ""
            continue
        line = " ".join(w)
        if _DEPLOY.search(line):
            return True
        if name == "git" and _GIT_CHANGE.search(line):
            if not (cwd and _scratch(cwd)):
                return True
            continue
        if name == "sed" and any(x.startswith("-i") for x in w[1:]):
            rest, files, script = w[1:], [], any(x in ("-e", "-f") for x in w[1:])
            k = 0
            while k < len(rest):
                x = rest[k]
                if x in ("-e", "-f"):
                    k += 2
                    continue
                if x.startswith("-i") and x == "-i" and k + 1 < len(rest) and rest[k + 1] == "":
                    k += 2   # macOS sed -i '' (빈 꼬리)
                    continue
                if not x.startswith("-") and x:
                    if script:
                        files.append(x)
                    else:
                        script = True   # 첫 낱말은 고칠 규칙
                k += 1
            if not files or not all(_scratch(x, cwd) for x in files):
                return True
            continue
        if name in _COPY:
            args = [x for x in w[1:] if not x.startswith("-")]
            dest = args[-1:] if name in ("cp", "mv", "rsync", "ditto", "ln", "install") else args
            if not dest or not all(_scratch(x, cwd) for x in dest):
                return True
    return False


def changed_anything(store, j):
    """일이 올릴 만한 것을 바꾼 기록: True(바꿈) | False(임시·결과 자리만 씀) | None(기록 없음, 다른 AI 등).
    파일 고치기 도구(Edit·Write·MultiEdit·NotebookEdit)와 바꾸는 셸 명령만 보고, 읽은 것과 결과 글의 경로는 세지 않는다."""
    import appupdate
    key = (j.get("id"), j.get("status"), j.get("finished"), j.get("session_id"))
    if key in _CHANGED and j.get("status") not in ("running", "planning"):
        return _CHANGED[key]
    try:
        tr = appupdate.job_traces(store, j)
    except Exception as _oops_e:
        oops.note(_oops_e)
        return None
    out = _changed_in(tr)
    if len(_CHANGED) > 300:
        _CHANGED.clear()
    _CHANGED[key] = out
    return out


_CHANGED = {}   # (일 번호, 상태, 끝난 때, 세션) → changed_anything 결과 (결과 화면마다 대화 기록을 다시 읽지 않게)


def _changed_in(tr):
    if not tr.strip():
        return None
    for line in tr.splitlines():
        try:
            d = json.loads(line)
        except ValueError:
            continue
        if not isinstance(d, dict):
            continue
        fp = d.get("file_path") or d.get("notebook_path")
        if fp and any(k in d for k in ("old_string", "content", "edits", "new_source")) and not _scratch(fp):
            return True
        if isinstance(d.get("command"), str) and _cmd_changes(d["command"]):
            return True
    return False


def nothing_to_ship(store, j):
    """올려 달라는 부탁도 아니고, 바꾼 기록도 없는 일(화면 찍기·조사). 이런 결과에는 '올리기' 단추·카드를 두지 않는다."""
    if not j or intent(j.get("raw")) or parse(final_section((j.get("result_text") or "")[-6000:])):
        return False   # 올려 달라고 했거나, 결과에 올릴 것을 적어 둔 일
    did = changed_anything(store, j)
    return did is False or (did is None and only_made(store, j))


MADE_NEEDS = ("think", "research", "write", "files", "media")   # 무엇을 고치는 일이 아니라 새로 만들거나 알아보는 일


def only_made(store, j):
    """바꾼 기록을 남기지 않는 AI 가 한 일: 새로 만든 결과(영상·그림·글)만 결과 자리에 있나.
    예: 홍보 영상을 만들고 "외부에 올리지 않았어요"라고 적은 결과. 올릴 곳이 없는데 '올리기'가 붙었다."""
    jobs = [j]
    if j.get("kind") == "project":
        jobs += [k for k in (dict(x) for x in store.children(j["id"])) if k.get("kind") != "review"]
    base = config.work_dir()
    return bool(j.get("path")) and all(k.get("need") in MADE_NEEDS and (not k.get("path") or _scratch(k["path"], base)) for k in jobs)


def service_transfer(job):
    return connectors.is_transfer(connectors.for_job(job or {}))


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
            "- 이 차례에는 올리기 승인을 이미 받았다. 결과에는 '올리기:'를 다시 쓰지 않는다. 막히면 확인한 원인과 필요한 조치를 '못 한 것:'에 적는다. 일시적인 오류이고 중복 실행 위험 없이 재시도할 수 있을 때만 '다음: 다시 시도하기 | 앞선 실행 결과를 확인하고 남은 작업만 다시 시도해 줘'를 적는다."
            % (owner, when, what))


@oops.give(None)
def last_outcome(store, jid, job=None):
    """마지막 승인 차례의 완료와 막힘을 구분한다. 예전 결과도 당시 쪽지로 판정한다."""
    j = (store.job(int(jid)) if job is None else job) or {}
    if j.get("status") not in ("done", "failed", "canceled"):
        return None
    fin = float(j.get("finished") or 0)
    d = store.get(SHIP_DONE % int(jid)) or {}
    if d:
        if d.get("finished") != fin:
            return None
        return d.get("outcome") or ("blocked" if j.get("status") != "done" or ship_failed(_round_text(j)) else "done")
    if ship_round_by_notes(store, j):
        return "blocked" if j.get("status") != "done" or ship_failed(_round_text(j)) else "done"


def shipped_last(store, jid):
    return last_outcome(store, jid) == "done"


def _round_text(j):
    try:
        rep = json.loads(j.get("report") or "{}") if isinstance(j.get("report"), str) else (j.get("report") or {})
    except (TypeError, ValueError):
        rep = {}
    return "\n".join([str(rep.get("head") or ""), str(rep.get("missed") or ""), str(rep.get("said") or "")[-3000:],
                      str(j.get("result_text") or "")[-6000:]])


def ship_round_by_notes(store, j):
    """플롭-600: 표시(ship_done)가 없는 지난 일. 마지막 차례 바로 앞에 올리기 쪽지(단추·카드 허락)가 있으면 올리기 차례였다."""
    fin = float(j.get("finished") or 0)
    r = store.q("SELECT MAX(at) m FROM done WHERE job_id=? AND at < ?", (int(j["id"]), fin - 1))
    prev = float((r[0]["m"] if r else None) or 0)
    notes = j.get("notes") or []
    if isinstance(notes, str):
        try:
            notes = json.loads(notes)
        except ValueError:
            notes = []
    return any(isinstance(n, dict) and prev < float(n.get("at") or 0) <= fin and str(n.get("t") or "").startswith(SHIP_NOTES)
               for n in notes)


# 플롭-840: '올리기'만으로는 어디로 가는지 몰랐다. 무엇을 올리는지 적은 말에서 갈 곳을 찾아 단추 이름으로 쓴다.
_WHERE = [(re.compile(r"앱\s*스토어|app\s*store", re.I), "App Store 에 올리기"),
          (re.compile(r"드라이브|drive", re.I), "드라이브에 저장"),
          (re.compile(r"github|깃허브|\bpush\b|\bPR\b|풀\s*리퀘", re.I), "GitHub 에 올리기"),
          (re.compile(r"서버|운영|사이트|홈페이지", re.I), "서버에 반영")]
_IOS = re.compile(r"아이폰|iphone|\bios\b|테스트\s*플라이트|testflight", re.I)
_MAC = re.compile(r"맥(?!락|박|주)|\bmac\b", re.I)


def where(*texts):
    """올릴 것을 적은 말 → 갈 곳이 드러난 단추 이름. 모르면 '올리기'."""
    t = " ".join(str(x or "") for x in texts)
    ios, mac = _IOS.search(t), _MAC.search(t)
    if ios or mac:
        return "아이폰·Mac 에 넣기" if ios and mac else "아이폰에 넣기" if ios else "Mac 에 넣기"
    return next((name for rx, name in _WHERE if rx.search(t)), "올리기")


def please(label):
    """단추 이름 → 고른 뒤 말풍선에 남는 부탁 말. '아이폰에 넣기' → '아이폰에 넣어 주세요'."""
    if label.endswith("넣기"):
        return label[:-2] + "넣어 주세요"
    if label.endswith("올리기"):
        return label[:-3] + "올려 주세요"
    return label + "해 주세요"


def parse(text):
    """결과 글에서 올리기 줄을 꺼낸다 → (무엇, 어떻게) 또는 None"""
    found = [m.strip() for m in LINE.findall(text or "") if m.strip() and not NONE.match(m.strip())]
    if not found:
        return None
    what, _, how = found[-1].partition("|")
    return what.strip(" `\"'")[:80] or "고친 것", how.strip()[:400]


def install(srv):
    """server 모듈을 받아 일꾼·창고·허락 판단을 감싼다."""
    store, worker = srv.STORE, srv.WORKER
    import worker as worker_mod
    fix_tag = getattr(worker_mod, "PLOPFIX_TAG", "[플롭 고치기] ")

    @oops.give('사용자')
    def owner():
        return config.owner_name()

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
                    if str(j.get("followup") or "").startswith("[올리기 허락]") or service_transfer(j):
                        return base
                    import lastask
                    return base + guide(j, owner()) + (lastask.SHIP_NOTE if lastask.on(store, j.get("id"), j) else "")
        except Exception as e:
            sys.stderr.write("[plop] shipgate 안내: %s\n" % type(e).__name__)
        return base

    hooks.post(worker_mod, "read_prompt", read_prompt, by="shipgate")

    # ---- 2. 일이 끝나면 올리기 카드, 허락받은 차례가 끝나면 허락을 거둔다
    def run_one(raw_run_one, jid, *a, **k):   # c2-1210 끼울 자리 worker._run_one (모든 인자 그대로)
        j0 = store.job(jid) or {}
        _tl.job = j0
        _tl.retitle = j0.get("title") if user_followup(j0) and j0.get("kind") not in ("review", "quick") else None
        # 실행 권한의 만료와 이미 받은 결정은 별개다. 만료돼도 재승인 카드를 되살리지 않는다.
        shipping = bool(store.get(SHIP_OK % jid)) and str(j0.get("followup") or "").startswith("[올리기 허락]")
        grant = store.get(SHIP_OK % jid) if shipping else None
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
                outcome = "blocked" if j.get("status") != "done" or ship_failed(final_section(j.get("result_text") or "")) else "done"
                store.set(SHIP_DONE % jid, {"at": time.time(), "finished": j.get("finished"), "outcome": outcome, "grant": grant})
                store.set(SHIP_OK % jid, None)
                store.set(SHIP_RUN % jid, None)
            if j.get("status") == "done":
                import execution
                if (shipping or service_transfer(j)) and ship_failed(final_section(j.get("result_text") or "")):
                    execution.record_blocked(store, j, _round_text(j), approved=shipping)
                else:
                    store.set(execution.KEY % jid, None)
            if j.get("status") == "done" and not skip(j):
                after_done(j, shipping)
            t = store.get("ship_after:%d" % jid)   # 하는 중에 허락받은 것: 끝나자마자 이어서 올린다
            if t and j.get("status") in ("done", "failed", "canceled"):
                store.set("ship_after:%d" % jid, None)
                store.update_job(jid, status="queued", step=1, error=None, followup=t)
                worker.wake.set()
        except Exception as e:
            sys.stderr.write("[plop] shipgate 끝: %s\n" % type(e).__name__)
        return out

    hooks.around(worker, "_run_one", run_one, by="shipgate")

    def after_done(j, shipping):
        text = j.get("result_text") or ""
        last = text[-6000:]
        body = final_section(last)
        got = parse(last)
        how = intent(j.get("raw"))
        if shipping:
            outcome = "blocked" if ship_failed(body) else "done"
            old = store.get(SHIP_DONE % int(j["id"])) or {}
            store.set(SHIP_DONE % int(j["id"]), dict(old, at=time.time(), finished=j.get("finished"), outcome=outcome))
            return
        elif service_transfer(j):
            return  # 전송은 해당 서비스의 권한으로 처리하며 운영 배포 승인을 만들지 않는다.
        elif not got and how and not NO_CHANGE.search(last) and UNSHIPPED.search(" ".join(strip_done(body).split())):
            got = ("고친 것을 실제로 쓰는 곳에", "")
        if not got:
            return
        target = j["parent"] if j.get("parent") else j["id"]
        if j.get("parent"):   # 미션: 큰 일이 다 끝났을 때 한 번만 묻는다
            store.set("ship_want:%d" % target, {"what": got[0], "how": got[1], "from": j["id"]})
            return
        card(target, got[0], got[1], said=(how == "said"))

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
                sys.stderr.write("[plop] shipgate 큰 일: %s\n" % type(e).__name__)
            return out
        worker._project_step = project_step

    def card(jid, what, how, said=False):
        j = store.job(jid) or {}
        if last_outcome(store, jid, j):
            return
        import lastask
        if lastask.ship(store, worker, jid, what, how):   # super-end-1225 Super 는 마지막 카드 한 장에 함께
            return
        if (store.get(SHIP_QUIET % jid) or store.get(SHIP_HOLD % jid)) and not said:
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
            sys.stderr.write("[plop] shipgate 이름: %s\n" % type(e).__name__)

    hooks.pre(store, "finish_job", finish_job, by="shipgate")

    def fix_card(_out, jid, summary, path, result_text=None):
        if store.get("fixrelease:%d" % jid):
            import fixrelease
            fixrelease.ask(store, jid, summary, result_text or "")

    hooks.post(store, "finish_job", fix_card, by="shipgate")

    # ---- 3. 카드에 답하면: 허락은 이어서 올리기, 거절은 그대로 두기
    raw_decide = store.decide

    # 이전 판이 승인 차례 직후 자동 생성한 재승인 카드만 거둔다.
    for old in store.q("SELECT id, job_id FROM asks WHERE kind=? AND status='pending'", (KIND,)):
        jid = old["job_id"]
        if jid and last_outcome(store, jid) and raw_decide(old["id"], False, note="이미 승인한 차례", status="expired"):
            if (store.get(SHIP_CARD % jid) or {}).get("aid") == old["id"]:
                store.set(SHIP_CARD % jid, None)

    # 예전 판이 카드 없이 붙여 둔 '올리기'를 거둔다: 여쭤본 적도, 올릴 것이 남았다고 적은 적도 없는 큰 일
    for r in store.q("SELECT k, v FROM kv WHERE k LIKE 'ship_quiet:%' AND v LIKE '%고친 것%'"):
        with oops.quiet():
            jid = int(r["k"].split(":")[1])
            if (json.loads(r["v"]) or {}).get("what") != "고친 것" or store.q("SELECT 1 FROM asks WHERE job_id=? AND kind=? LIMIT 1", (jid, KIND)):
                continue
            store.set(SHIP_QUIET % jid, None)
            store.set(SHIP_HOLD % jid, time.time())

    def decide(aid, allow, note=None, status=None):
        ok = raw_decide(aid, allow, note=note, status=status)
        if not ok:
            return ok
        try:
            a = store.ask(int(aid)) or {}
            if a.get("kind") == KIND and a.get("job_id"):
                answered(int(a["job_id"]), a, allow and (status in (None, "allowed")))
        except Exception as e:
            sys.stderr.write("[plop] shipgate 답: %s\n" % type(e).__name__)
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
            if user_followup({"followup": fu}) and not fu.startswith("[올리기 허락]"):
                import execution
                store.set(execution.KEY % int(jid), None)
                j = store.job(int(jid)) or {}
                ids = [int(jid)] + ([int(j["parent"])] if j.get("parent") else [])   # 미션에 말해도 큰 일의 카드를 거둔다
                if any([drop_card(i, "이어서 말씀하신 것을 먼저 해요") for i in ids]):
                    store.changed()
                if SAID.search(NOT_SAID.sub(" ", " ".join(fu.split()))):
                    for i in ids:
                        store.set(SHIP_HOLD % i, None)
                        store.set(SHIP_QUIET % i, None)   # '올려'라고 했으니 이번 차례 끝에 못 올린 것은 다시 묻는다
                elif j.get("parent"):
                    store.set(SHIP_HOLD % int(j["parent"]), time.time())
        except Exception as e:
            sys.stderr.write("[plop] shipgate 이어 말하기: %s\n" % type(e).__name__)
        return out

    store.update_job = update_job

    try:
        import nextact
        def for_done(items, done, rep, ctx):
            with oops.quiet():
                jid = int(done.get("id"))
                # 상세 결과 단추가 바뀔 수 있는 행만 확인한다. 실제 승인·실행은 항상 원래 경로에서 다시 본다.
                import thread_read
                page = thread_read.current(store)
                if (page and not any(b.get("id") == "ship" for b in items)
                        and not page.has_metadata(jid, ("fixrelease:%d", SHIP_QUIET, SHIP_CARD, SHIP_DONE, "execution:%d"))):
                    return items
                rec = store.get("fixrelease:%d" % jid)
                if rec:
                    import fixrelease
                    items = [b for b in items if b.get("id") not in ("ship", "install")]
                    if (rec["phase"] == "review" and rec.get("aid") and
                            (store.job(jid) or {}).get("status") == "done" and
                            (not done.get("summary") or done["summary"] == rec.get("summary"))):
                        items = [{"id": "ship", "label": where(rec.get("summary")), "do": "follow", "place": "dock", "primary": True,
                                  "text": fixrelease.BUTTON + str(rec["aid"])}] + [dict(b, primary=False) for b in items]
                    import execution
                    return execution.actions(store, store.job(jid) or {}, items)
                j = store.job(jid) or {}
                if last_outcome(store, jid, j) or service_transfer(j):
                    import execution
                    return execution.actions(store, j, [b for b in items if b.get("id") != "ship"])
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
                    b = {"id": "ship", "label": where(what, q.get("how")), "do": "follow", "place": "dock", "primary": True,
                         "text": "올려 줘. 이 일에서 준비해 둔 것(%s)을 올리고 잘 됐는지 확인까지 해 줘." % what}
                    items = [dict(x, primary=False) for x in items]
                    items.insert(0, b)
            return items

        hooks.post(nextact, "for_done", for_done, by="shipgate")
    except Exception as e:
        sys.stderr.write("[plop] shipgate 단추: %s\n" % type(e).__name__)

    def answered(jid, a, allow):
        c = store.get(SHIP_CARD % jid) or {}
        if c.get("aid") == a.get("id"):
            store.set(SHIP_CARD % jid, None)
        if (json.loads(a.get("more") or "{}") or {}).get("fix"):
            import fixrelease
            if allow:
                fixrelease.approve(worker, jid, a["id"])
            else:
                store.note(jid, "올리지 않고 사본으로 남겼어요.")
            return
        if not allow:
            if a.get("status") != "expired":   # 사람이 '나중에'를 고름: 이어서 고치는 동안 다시 묻지 않는다
                store.set(SHIP_QUIET % jid, {"what": c.get("what") or "고친 것", "how": "", "at": time.time()})
            store.note(jid, "올리기는 미뤘어요. 고친 것은 작업 폴더에 그대로 있어요.", quiet=True)
            store.changed()
            return
        what = c.get("what") or "고친 것"
        store.set(SHIP_HOLD % jid, None)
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
        with oops.quiet():
            worker.wake.set()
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
                with oops.quiet():
                    if permissions.readonly(str(ti.get("command") or "")):
                        return None   # 운영 폴더를 읽기만 함 (안전선이 원래 말한 대로)
        return raw_stop(cat, tool_name, tool_input, *a, **k)

    permissions.every_stop = every_stop
    return True
