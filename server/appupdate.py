"""고친 뒤 새 판 넣기 (plopfix-199).

plop 사본은 fixrelease 결정에 따라 해당 앱을 함께 예약하고, 합친 뒤 한 번에 줄 세운다.
아래 시각 선택은 그 밖의 앱에만 적용한다.

일이 끝나면 그 일이 고친 앱(플롭 아이폰·맥 앱, 숲)을 찾아 메신저 '새 판' 에 카드를 띄운다.
  [지금 넣기] [폰 안 쓸 때] [오늘 밤] [늘 바로]   고르지 않으면 10분 뒤 지금 넣기.
같은 앱을 고치는 플롭 고치기 일이 아직 돌고 있으면 다 끝난 뒤 한 번만 묻는다.
  (plopfix-335) 줄 서서 기다리는 일은 세지 않고, 도는 일이 있어도 ASK_MAX 를 넘기면 묻는다.
  앱 설치 멈춤(.install-hold)이 걸려 있으면 그렇다고 적고, 사람이 고른 때에만 멈춤을 넘어 넣는다.
넣기는 있는 설치 파일(아이폰에-설치.command 등)을 하나씩 돌리고, 됐는지·못 했는지 꼭 알린다.
웹은 state.webver가 바뀌면 서랍에 새 버전을 알린다. 사용자가 새로고침할 때 미전송 항목을 확인한다.
상태는 kv 'appupdate' 에 두어 플롭이 다시 켜져도 이어 간다.
(12-03) 앱 담당(Claude)이 원본을 고치는 동안(plop-ios/build/.owner-editing, 45분 안에 새로 쓰임)에는 넣기를 시작하지 않고 줄에서 기다린다.
  코드 오류로 못 넣었거나 담당이 고치는 중에 못 넣었으면 '다시 해 보기' 단추 없이 알리고, 담당이 끝나고 원본이 다시 고쳐지면 저절로 넣는다.
  앱 담당이 직접 돌리는 설치(PLOP_OWNER=1)는 이 표시와 상관없다.
(12-03 사용자 "지금 넣기 하면 꼬일 때가 있다") 넣기는 한 번에 하나, 원본이 막 바뀌는 중(QUIET 초 안)이면 조용해질 때까지 기다린다.
  같은 원본이 이미 들어가 있으면 설치 파일이 다시 넣지 않고 "이미 최신 판"이라 적는다(쓰던 앱이 꺼졌다 켜지지 않게).
  넣는 동안 또 고친 것이 생기면 묻지 않고 한 번 더 넣는다. 그사이 다른 길로 이미 들어간 앱을 묻던 카드와, 같은 앱을 묻는 겹친 카드는 닫는다."""
from contextlib import suppress
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import glob, json, os, re, subprocess, sys, threading, time
import config
import oldnames
from datetime import datetime
import plistlib, shlex, tempfile

AGENT, LABEL = "update", "새 판"
ASK = ["지금 넣기", "폰 안 쓸 때", "오늘 밤", "늘 바로"]
WAIT = 600            # 안 고르면 이만큼 뒤 지금 넣기
NIGHT = 23            # '오늘 밤' 의 시
RUN_MAX = 1800        # 설치 하나가 이보다 길면 멈춘 것으로 본다
ASK_MAX = 900         # 다른 고치기 일이 돌아도 이만큼 지나면 묻는다 (12-02: 줄 선 일 때문에 1시간 반 동안 안 물음)
OWNER_STALE = 2700    # 앱 담당 표시(.owner-editing)가 이만큼 새로 쓰이지 않으면 낡은 표시로 본다 (12-03)
QUIET = 90            # 원본이 이 초 안에 바뀌었으면 넣기를 미룬다(고치는 도중의 반쪽 원본을 짓지 않게, 12-03)
AGAIN_MAX = 2         # 넣는 동안 또 고친 것을 이어 넣는 횟수(넣을 때마다 원본이 바뀌는 일이 있어도 끝없이 돌지 않게)
HERE = os.path.dirname(os.path.abspath(__file__))
IOS = config.app_src_path()   # 앱 원본 자리 (config app_src)
_ios = lambda *ds: [os.path.join(IOS, d) for d in ds]
TF_DONE = "10~20분 뒤 아이폰 TestFlight 앱에서 업데이트를 누르면 들어가요."
# 12-17 플롭-826: 옛 원본(0.6.2)이 2.0.1 맥 앱을 덮어쓰고 TestFlight 에서 거절됐다. 원본 판 번호와 이미 들어간 판을 견준다.
PBX = os.path.join(IOS, "Plop.xcodeproj", "project.pbxproj")
MAC_PLISTS = ["/Applications/plop.app/Contents/Info.plist", os.path.expanduser("~/Applications/plop.app/Contents/Info.plist")]
# plop 자기 앱(앱 원본이 있을 때만 쓰임) + config app_targets 에 적은 이 Mac 의 다른 앱
TARGETS = [
    {"key": "plop-iphone", "name": "plop 아이폰 앱", "phone": True,
     "dirs": _ios("Plop", "PlopCore/Sources", "AppShared", "Shared", "PlopWidgets", "PlopShare", "WidgetViews"),
     "cmd": ["/bin/bash", os.path.join(IOS, "아이폰에-설치.command"), "--now"],
     "result": os.path.join(IOS, "설치-결과.txt"), "ok": "4/4 아이폰에 넣었어요", "same": "이미 최신 판이 들어 있어요",
     "opened": "아이폰에서 plop 이 열렸어요",
     "mark": os.path.join(IOS, "build", ".installed-iphone"),   # 마지막으로 넣은 판(바뀐 시각 = 그 판을 짓기 시작한 때)
     "hold": os.path.join(IOS, "build", ".hold"),    # 묻는 동안 30분 자동 설치·TestFlight 가 먼저 넣지 않게
     "lock": os.path.join(IOS, ".install-hold"),     # 12-01 사용자가 걸어 둔 설치 멈춤 (있으면 설치 파일이 아무것도 안 하고 끝남)
     "owner": os.path.join(IOS, "build", ".owner-editing"),   # 12-03 앱 담당(Claude)이 원본을 고치는 중이면 plop 은 넣지 않고 기다린다
     "ver_src": PBX, "ver_app": MAC_PLISTS, "ver_group": "plop", "plop_keys": True,
     # 아이폰을 바로 못 찾으면(밖에 있거나 잠김) TestFlight 로 올린다
     "fallback": {"cmd": ["/bin/bash", os.path.join(IOS, "tools", "testflight.sh"), "--now"],
                  "result": os.path.join(IOS, "build", "tf", "testflight-결과.txt"), "ok": "올렸어요",
                  "done": "아이폰을 바로 찾지 못해 TestFlight 로 올렸어요. " + TF_DONE}},
    {"key": "plop-mac", "name": "plop 맥 앱",
     "dirs": _ios("PlopMac", "PlopCore/Sources", "AppShared", "Shared"),
     "cmd": ["/bin/bash", os.path.join(IOS, "맥앱-설치.command"), "--now"],
     "result": os.path.join(IOS, "맥앱-설치-결과.txt"), "ok": "넣었어요: ", "same": "이미 최신 판이 들어 있어요",
     "process": "plop",
     "ver_src": PBX, "ver_app": MAC_PLISTS, "ver_group": "plop", "ver_show": True,
     "mark": os.path.join(IOS, "build", ".installed-mac"),
     "lock": os.path.join(IOS, ".install-hold"),
     "owner": os.path.join(IOS, "build", ".owner-editing")},
]
SKIP_DIRS = {"build", ".git", "__pycache__", ".tools", ".claude", "data"}


def _extra_targets():
    """config app_targets: [{key, name, dir, dirs[], cmd[], result, ok, done}]. 글 속 {dir} 은 dir 로 바꾼다."""
    out = []
    try:
        items = config.get().get("app_targets") or []
    except Exception:
        items = []
    for t in items if isinstance(items, list) else []:
        if not (isinstance(t, dict) and t.get("key") and t.get("cmd")):
            continue
        base = os.path.expanduser(str(t.get("dir") or ""))
        fill = lambda v: os.path.expanduser(v.replace("{dir}", base)) if isinstance(v, str) else v
        one = {k: ([fill(x) for x in v] if isinstance(v, list) else fill(v)) for k, v in t.items() if k != "dir"}
        out.append(one)
    return out


TARGETS += _extra_targets()


def changed(paths, since):
    """paths 안에 since 뒤에 바뀐 파일이 하나라도 있으면 True (사본 *.bak* 과 열쇠 파일은 빼고)."""
    for p in paths:
        if os.path.isfile(p):
            if os.path.getmtime(p) > since:
                return True
            continue
        for root, dirs, files in os.walk(p):
            dirs[:] = [d for d in dirs if d not in SKIP_DIRS and not d.endswith(".xcodeproj")]
            for f in files:
                if ".bak" in f or "Secrets" in f:   # 설치 때마다 다시 써지는 열쇠 파일(HubSecrets.plist)은 고친 것이 아님
                    continue
                with suppress(OSError):
                    if os.path.getmtime(os.path.join(root, f)) > since:
                        return True
    return False


# 플롭-816 (일 #801 '배포판 전체 화면 캡처해 보여주기'): 화면만 찍은 일이 앱 폴더에서 `cd plop-ios && git log`,
# plop-ios/CLAUDE.md 읽기만 했는데, 같은 때 다른 일이 앱을 고치자 이 일도 앱을 고친 것으로 잡혀 결과에 '아이폰·맥에 넣기'가 떴다.
# 새 판을 넣을지 볼 때는 읽기만 한 기록(읽기 도구, 읽기만 하는 명령)을 세지 않는다. 애매한 명령은 예전처럼 센다.
READ_TOOLS = {"Read", "Grep", "Glob", "LS", "NotebookRead", "WebFetch", "WebSearch", "ToolSearch", "TodoWrite"}
_READ_CMDS = {"cd", "pushd", "popd", "ls", "cat", "head", "tail", "grep", "egrep", "fgrep", "rg", "find", "sed", "awk",
              "wc", "diff", "cmp", "stat", "file", "sort", "uniq", "cut", "tr", "echo", "printf", "pwd", "test", "[", "[[",
              "true", "false", "which", "type", "du", "df", "basename", "dirname", "realpath", "readlink", "md5", "shasum",
              "date", "sleep", "jq", "column", "nl", "tree", "xxd", "strings", "for", "done", "do", "fi", "then", "else",
              "while", "if", "!", "time", "]", "]]", "{", "}"}
_GIT_READ = {"log", "status", "diff", "show", "branch", "rev-parse", "ls-files", "blame", "describe", "remote", "shortlog",
             "rev-list", "cat-file", "grep"}
def _drop_subst(s):
    """작은따옴표 밖의 $( … ), `…` 를 '_' 로 바꾼다(안의 명령은 보지 않음)."""
    out, i, q = [], 0, False
    while i < len(s):
        ch = s[i]
        if ch == "'" :
            q = not q
        elif not q and (s.startswith("$(", i) or ch == "`"):
            if ch == "`":
                j = s.find("`", i + 1)
                i = (j if j >= 0 else len(s) - 1) + 1
            else:
                depth, j = 0, i + 1
                while j < len(s):
                    if s[j] == "(":
                        depth += 1
                    elif s[j] == ")":
                        depth -= 1
                        if depth == 0:
                            break
                    j += 1
                i = j + 1
            out.append("_")
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def _segments(cmd, keep=False):
    """셸 명령을 따옴표를 지켜 마디(명령 하나씩)로 나눈다. 파일로 쓰는 넘김(>)이 있으면 None.
    keep=True 면 넘김 자리를 '>' + 자리 낱말로 마디에 남긴다(shipgate 변경 기록, 플롭-816)."""
    s = str(cmd or "")
    if keep:
        s = re.sub(r"<<-?\s*['\"]?(\w+)['\"]?([^\n]*)\n.*?\n\s*\1\s*(?=\n|$)", r" \2", s, flags=re.S)   # 여기 문서 본문은 뺀다
        s = _drop_subst(s)
    elif "`" in s or "$(" in s or "<<" in s:
        return None
    try:
        lx = shlex.shlex(s.replace("\n", " ; "), posix=True, punctuation_chars=";&|()<>")
        lx.whitespace_split = True
        toks = list(lx)
    except ValueError:
        return None
    segs, cur, i = [], [], 0
    while i < len(toks):
        t = toks[i]
        if t and set(t) <= set(";&|()<>"):
            if ">" in t:
                nxt = toks[i + 1] if i + 1 < len(toks) else ""
                if cur and cur[-1].isdigit():
                    cur.pop()
                if not (nxt == "/dev/null" or (t.endswith("&") and nxt.isdigit())):
                    if not keep:
                        return None
                    cur.append(">" + nxt)
                i += 2
                continue
            if "<" in t:   # 파일에서 읽기만 함
                i += 2
                continue
            segs.append(cur)
            cur = []
        else:
            cur.append(t)
        i += 1
    segs.append(cur)
    return [w for w in segs if w]


def _read_only_cmd(cmd):
    """읽기만 하는 셸 명령이면 True. 쓰는지 모르겠으면 False(예전처럼 셈)."""
    segs = _segments(cmd)
    if segs is None:
        return False
    for w in segs:
        seg = " ".join(w)
        while w and re.match(r"^[A-Za-z_]\w*=", w[0]):   # S=~/x 같은 이름 붙이기
            w = w[1:]
        while w and w[0] in ("do", "then", "else", "!", "time", "if", "while"):
            w = w[1:]
        if not w:
            continue
        name = os.path.basename(w[0])
        if name == "PlistBuddy":   # -c "Print …" 만 읽기
            if not all(w[k + 1].startswith("Print") for k, x in enumerate(w[:-1]) if x == "-c") or "-c" not in w:
                return False
            continue
        if name not in _READ_CMDS and name != "git":
            return False
        if name == "find" and any(x in ("-delete", "-exec", "-execdir", "-ok", "-okdir", "-fprint", "-fprintf") for x in w):
            return False
        if name == "sed" and any(x.startswith("-i") or x.startswith("--in-place") for x in w[1:]):
            return False
        if name == "awk" and "system" in seg:
            return False
        if name == "git":
            rest = w[1:]
            while rest and rest[0].startswith("-"):
                rest = rest[2:] if rest[0] in ("-C", "-c") else rest[1:]
            if not rest or rest[0] not in _GIT_READ:
                return False
            if rest[0] in ("branch", "remote") and any(not x.startswith("-") or x in ("-d", "-D", "-m", "-M", "--delete") for x in rest[1:]):
                return False
    return True


def _writes(tool, inp):
    """이 도구 부름이 파일을 바꿀 수 있나 (새 판 넣기 판정용)."""
    if tool in READ_TOOLS:
        return False
    if isinstance(inp, dict) and "command" in inp and tool in (None, "", "Bash"):
        return not _read_only_cmd(inp.get("command"))
    return True


def _tool_inputs(path, writes=False):
    """Claude 대화 기록(jsonl)에서 도구를 부를 때 넘긴 값(파일 경로, 명령)만 모은다. writes=True 면 읽기만 한 것은 뺀다."""
    parts = []
    with suppress(OSError):
        with open(path, encoding="utf-8", errors="replace") as fh:
            for line in fh:
                if '"tool_use"' not in line:
                    continue
                try:
                    d = json.loads(line)
                except ValueError:
                    continue
                for c in ((d.get("message") or {}).get("content") or []):
                    if isinstance(c, dict) and c.get("type") == "tool_use":
                        if writes and not _writes(c.get("name"), c.get("input") or {}):
                            continue
                        parts.append(json.dumps(c.get("input") or {}, ensure_ascii=False))
    return "\n".join(parts)


def job_traces(store, j, writes=False):
    """그 일이 실제로 다룬 파일 경로와 명령 글 (2026-12-01 보강). writes=True 면 바꿀 수 있는 부름만 (플롭-816).
    예전에는 일이 도는 동안 앱 폴더에 바뀐 파일이 하나라도 있으면 그 일이 고친 것으로 봤다. 그런데 다른 세션이
    같은 때 플롭 앱을 고치고 있으면 SHOP 일(#283 도화지 보정)에도 '플롭 아이폰·맥 앱에 넣기'가 떴다.
    이제는 그 일(큰 일이면 딸린 미션까지)이 부른 도구의 기록(플롭 확인 기록 + Claude 대화 기록)에 앱 폴더가 나와야 한다."""
    ids = [j["id"]]
    with oops.quiet():
        if j.get("kind") == "project":
            ids += [k["id"] for k in store.children(j["id"])]
    out = []
    for jid in ids:
        for r in store.q("SELECT tool_name, tool_input FROM asks WHERE job_id=? AND tool_input IS NOT NULL", (jid,)):
            raw = str(r["tool_input"])
            if writes:
                try:
                    inp = json.loads(raw)
                except ValueError:
                    inp = None
                if not _writes(r["tool_name"] if "tool_name" in r.keys() else None, inp):
                    continue
            if "\\u" in raw:   # 한글 경로가 JSON 이스케이프로 저장된 기록도 실제 앱과 대조
                with suppress(ValueError):
                    raw = json.dumps(json.loads(raw), ensure_ascii=False)
            out.append(raw)
        sid = str((store.job(jid) or {}).get("session_id") or "")
        if sid and re.match(r"^[\w-]{8,}$", sid):
            for f in glob.glob(os.path.join(os.path.expanduser("~/.claude/projects"), "*", sid + ".jsonl")):
                out.append(_tool_inputs(f, writes))
    return "\n".join(out)


def touched(traces, t):
    """기록에 그 앱의 폴더가 나오는가: 앱만의 폴더(예: PlopMac)가 나오면 그 앱, 묶음 폴더(plop-ios)만 나오면 묶음 안의 앱 모두."""
    home = os.path.expanduser("~")

    def forms(path):
        out = set()
        for x in (path, os.path.realpath(path)):
            out.add(x)
            if x.startswith(home):
                out.add("~" + x[len(home):])
                out.add("$HOME" + x[len(home):])
        return out
    def hit(paths, sub=True):   # 경로 끝이 맞아야 한다 (plop-ios/Plop 가 plop-ios/PlopMac 에 걸리지 않게)
        end = r"(?=[/\"'\s;&|)]|$)" if sub else r"(?=[\"'\s;&|)]|$)"
        return any(re.search(re.escape(x) + end, traces) for x in paths)
    own = set()
    for d in t["dirs"]:
        own |= forms(d)
    if hit(own):
        return True
    # 묶음 폴더 자체로 들어가서(cd plop-ios) 상대 경로로 다룬 것: 묶음 안의 앱 모두. 묶음 안 다른 앱의 절대 경로는 세지 않는다.
    root = t.get("root") or os.path.commonpath([os.path.dirname(d) if os.path.isfile(d) or "." in os.path.basename(d) else d for d in t["dirs"]])
    return hit(forms(root), sub=False)


def tonight(now):
    t = datetime.fromtimestamp(now).replace(hour=NIGHT, minute=0, second=0, microsecond=0).timestamp()
    return t if t > now else now


# 12-17 플롭-826: 설치·올리기 기록에서 자주 나오는 실제 까닭을 짧은 말로. 코드 오류가 아닌 것을 '고친 코드' 탓으로 적지 않게.
KNOWN = [
    (re.compile(r"보다 낮아 넣지 않았어요"), lambda m: None),   # 아래 판 견주기가 적은 글은 그대로
    (re.compile(r"열쇠 파일이 없어요|열쇠를 넣지 못했어요"), lambda m: "plop 열쇠를 찾지 못했어요."),
    (re.compile(r"\[([0-9.]+)\] in the Info\.plist file must contain a higher version|train version '([0-9.]+)' is closed"),
     lambda m: "판 번호(%s)가 이미 올린 판보다 낮아 Apple 이 받지 않았어요." % (m.group(1) or m.group(2))),
    (re.compile(r"must contain a higher version|closed for new build submissions"), lambda m: "판 번호가 이미 올린 판보다 낮아 Apple 이 받지 않았어요."),
    (re.compile(r"supported by the previous app version"), lambda m: "이전 판과 지원 기기가 달라 Apple 이 받지 않았어요."),
    (re.compile(r"database is locked|concurrent builds"), lambda m: "다른 빌드와 겹쳐 멈췄어요."),
]


def known(text):
    """기록 속 알려진 까닭(최대 둘). 없으면 ""."""
    out = []
    for rx, say in KNOWN:
        m = rx.search(text or "")
        if not m:
            continue
        line = say(m)
        if line is None:
            return ""
        if line not in out and not (line.startswith("판 번호가") and any(x.startswith("판 번호(") for x in out)):
            out.append(line)
    return " ".join(out[:2])


def reason(text):
    """설치 결과 글에서 멈춘 까닭 한두 줄."""
    k = known(text)
    if k:
        return k
    if "올리기가 안 됐어요" in (text or ""):   # TestFlight 내보내기에서 Apple 이 거절: 코드 오류가 아니다
        m = re.search(r"error: (?:exportArchive )?(.+)", text)
        return ("Apple 이 받지 않았어요: " + m.group(1).strip()[:90]) if m else "Apple 이 받지 않았어요."
    lines = [l.strip() for l in text.splitlines() if l.strip()]
    for i, l in enumerate(lines):
        if "멈췄" in l or "못" in l:
            return " ".join(lines[i:i + 2])[:200]
    return (lines[-1] if lines else "까닭을 남기지 않았어요")[:200]


CODEY = re.compile(r"error:|warning:|\.swift|\.py\b|'[A-Za-z_][\w.]*'|\b(member|expected|cannot|undefined|declared|type|scope|argument)\b", re.I)


def plain(why):
    """못 넣은 까닭을 사람 말로(12-03 사용자: 카드에 컴파일러 글이 그대로 나옴). 코드 오류 글은 지우고 무슨 일인지만 남긴다.
    원래 글은 설치 결과 파일에 그대로 있다."""
    out = []
    for line in why.splitlines():
        head, sep, tail = line.partition("이유:")
        if sep and (CODEY.search(tail) or not tail.strip()):
            line = head.replace("앱을 만들다 멈췄어요.", "").rstrip() + (" " if head.strip() else "") + "고친 코드에 맞지 않는 곳이 있어 앱을 만들다 멈췄어요."
            line = line.strip()
        elif CODEY.search(line) and not re.search("[가-힣]", line):
            line = "고친 코드에 맞지 않는 곳이 있어 앱을 만들다 멈췄어요."
        if line and line not in out:
            out.append(line)
    return "\n".join(out) or "까닭을 남기지 않았어요"


def code_error(why):
    """못 넣은 까닭이 고친 코드가 맞지 않아서(컴파일 오류)인가. 다시 해 봐도 같은 데서 멈추니 '다시 해 보기'를 띄우지 않는다(12-03)."""
    return "고친 코드에 맞지 않는 곳" in plain(why or "")


def stale_src(why):
    """앱 원본이 이미 들어간 판보다 낮아 넣지 않았나(12-17). 원본이 최신으로 맞춰지면 저절로 넣는다."""
    return "보다 낮아 넣지 않았어요" in (why or "")


@oops.give(None, TypeError, ValueError)
def _ver(v):
    return tuple(int(x) for x in str(v).strip().split("."))


def src_version(t):
    """앱 원본의 판 번호(MARKETING_VERSION). 여러 개면 가장 낮은 것."""
    try:
        with open(t["ver_src"], encoding="utf-8", errors="replace") as f:
            vs = [v for v in re.findall(r"MARKETING_VERSION = \"?([0-9][0-9.]*)\"?;", f.read()) if _ver(v)]
    except (KeyError, OSError):
        return None
    return min(vs, key=_ver) if vs else None


def app_version(t):
    """이 Mac 에 들어 있는 앱의 (판, 빌드). 없으면 (None, None)."""
    for p in t.get("ver_app") or []:
        try:
            with open(p, "rb") as f:
                d = plistlib.load(f)
            return str(d.get("CFBundleShortVersionString") or "") or None, str(d.get("CFBundleVersion") or "") or None
        except (OSError, ValueError, plistlib.InvalidFileException):
            continue
    return None, None


def key_dir(data=None):
    """(12-17 플롭-826) 아이폰 바로 넣기의 make-secrets.sh 는 data/shortcut.key 파일을 읽는다.
    그 열쇠를 키 보관소(Mac 열쇠고리, vault-1210)로 옮기고 평문 파일을 치운 뒤로 바로 넣기가 '열쇠 파일이 없어요'에서 멈췄다.
    plop 서버 안에서만 보관소 값을 꺼낼 수 있으니, 본인만 여는 임시 폴더(700, 파일 600)에 두고 PLOP_DATA 로 넘긴다.
    넣기가 끝나면 drop_keys() 가 덮어쓰고 치운다. 값은 어디에도 적지 않는다. 옛 파일이 그대로 있으면 None(그 파일을 쓴다)."""
    data = data or config.DATA
    if os.path.isfile(os.path.join(data, "shortcut.key")):
        return None
    try:
        import keybox
        v = keybox.get("shortcut.key")
    except Exception:
        v = None
    if not v:
        return None
    run = os.path.join(data, "run")
    os.makedirs(run, exist_ok=True)
    d = tempfile.mkdtemp(prefix="appkeys-", dir=run)
    fd = os.open(os.path.join(d, "shortcut.key"), os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(fd, "w", encoding="utf-8") as f:
        f.write(v.strip())
    tok = os.path.join(data, "access-token.txt")
    if os.path.isfile(tok):
        os.symlink(tok, os.path.join(d, "access-token.txt"))
    return d


def drop_keys(d):
    if not d:
        return
    p = os.path.join(d, "shortcut.key")
    with suppress(OSError):
        n = os.path.getsize(p)
        with open(p, "r+b") as f:
            f.write(os.urandom(max(n, 1)))
            f.flush()
            os.fsync(f.fileno())
    for n in ("shortcut.key", "access-token.txt"):
        with suppress(OSError):
            os.unlink(os.path.join(d, n))
    with suppress(OSError):
        os.rmdir(d)


class Updater:
    def __init__(self, store, worker=None, targets=None, wait=WAIT):
        self.store, self.worker, self.wait = store, worker, wait
        self.targets = {t["key"]: t for t in (targets or TARGETS)}
        self.lock = threading.Lock()
        self.busy = None          # 지금 넣고 있는 앱 key (thread)
        self.phone_open = 0       # 아이폰 앱이 /events 에 붙어 있는 수
        self.phone_seen = 0.0

    # ---- 저장
    def st(self):
        s = self.store.get("appupdate", None) or {}
        for k, v in (("pending", {}), ("asks", {}), ("later", []), ("queue", []), ("always", []), ("undo", {}), ("retry", {}), ("what", {})):
            s.setdefault(k, v)
        return s

    def save(self, s):
        self.store.set("appupdate", s)

    def say(self, text, options=None, ttl=None, quiet=False):
        """quiet: 아이폰 푸시 없이 오늘 화면 '오늘 온 보고'에만 남긴다(12-01 사용자: 새 판 넣었다는 알림이 푸시로 와서
        헷갈림. TestFlight 가 따로 알려 주니, 넣었어요·넣을게요 같은 알림은 조용히. 묻기와 못 넣었어요만 푸시)."""
        return self.store.msg_send(AGENT, text, kind="ask" if options else "info", options=options,
                                   wait=bool(options), ttl=ttl, label=LABEL, quiet=quiet and not options)

    def name(self, keys):
        return ", ".join(self.targets[k]["name"] for k in keys if k in self.targets)

    # ---- 일이 끝났을 때
    def affected(self, j, plop=False, writes=False):
        since = j.get("started") or j.get("created")
        if not since:
            return []
        hit = [k for k, t in self.targets.items() if (not plop or k.startswith("plop-")) and changed(t["dirs"], since)]
        if not hit:
            return []
        # 같은 때 다른 세션이 고친 앱을 이 일 것으로 잡지 않는다. writes: 읽기만 한 기록은 빼고 본다 (플롭-816)
        traces = job_traces(self.store, j, writes)
        return [k for k in hit if touched(traces, self.targets[k])]

    def reserve(self, jid, keys):
        """미결정 원본이 '늘 바로', 예전 카드, 재시도나 예약 설치에 따라 들어가지 않게 한다."""
        with self.lock:
            s = self.st()
            s.setdefault("reserved", {})[str(jid)] = keys
            self._close_dupes(s, keys)
            for k in keys:
                s["pending"].pop(k, None)
            self._hold(s)
            self.save(s)

    def release(self, j, approved, triple=False):
        with self.lock:
            s = self.st()
            keys = s.get("reserved", {}).pop(str(j["id"]), [])
            if triple:
                # 세 곳 배포와 구형 아이폰 직접 설치가 서로 다른 판을 덮어쓰지 않게 한다.
                import plopdelivery
                keys = [k for k in keys if k not in plopdelivery.NATIVE]
            for k in keys:
                titles = s["what"].setdefault(k, [])
                if j.get("title") and j["title"] not in titles:
                    titles.append(j["title"])
                s.setdefault("automatic", {})[k] = not approved
            self._enqueue(s, keys)
            self.save(s)
            if not approved and self.held(keys):
                self.say("%s 설치가 잠겨 있어요. 잠금이 풀리면 자동으로 넣어요." % self.name(self.held(keys)), quiet=True)

    def job_done(self, jid):
        j = self.store.job(jid) or {}
        hit = self.affected(j, writes=True)   # 화면 찍기·조사처럼 앱 폴더를 읽기만 한 일에는 '넣기'를 묻지 않는다 (플롭-816)
        if not hit:
            return
        with self.lock:
            s = self.st()
            for k in hit:
                p = s["pending"].setdefault(k, {"jobs": [], "at": time.time()})
                if j.get("title") and j["title"] not in p["jobs"]:
                    p["jobs"].append(j["title"])
            self.save(s)

    def fixing(self):
        """플롭 고치기 일이 지금 돌고 있으면 True (끝나면 한 번에 묻는다).
        줄 서서 기다리는 일(queued·planning)은 세지 않는다: 몇 시간 줄 서 있으면 그동안 한 번도 안 물었다(plopfix-335)."""
        if not self.worker:
            return False
        for r in self.store.q("SELECT id FROM jobs WHERE status='running'"):
            if self.worker.is_fix(self.store.job(r["id"])):
                return True
        return False

    def owner_busy(self, key):
        """앱 담당이 그 앱 원본을 고치는 중인가(표시 파일이 OWNER_STALE 안에 새로 쓰였나). 12-03"""
        h = self.targets.get(key, {}).get("owner")
        try:
            return bool(h) and time.time() - os.path.getmtime(h) < OWNER_STALE
        except OSError:
            return False

    def _due(self, x, now):
        w = x.get("when")
        if w == "idle":
            return self.phone_idle()
        if w == "fixed":   # 코드 오류·앱 담당 작업으로 못 넣은 것: 담당이 끝났고, 그 뒤 원본이 다시 고쳐졌을 때만
            ks = [k for k in x["keys"] if k in self.targets]
            if not ks or any(self.owner_busy(k) for k in ks):
                return False
            return any(changed(self.targets[k]["dirs"], x.get("after") or 0) for k in ks)
        return isinstance(w, (int, float)) and w <= now

    def _drop_installed(self, s):
        """'fixed' 로 기다리던 앱이 다른 길(앱 담당이 손으로 넣음·30분 자동 설치)로 들어갔으면 그만 기다린다."""
        for x in list(s["later"]):
            if x.get("when") != "fixed":
                continue
            left = []
            for k in x["keys"]:
                t = self.targets.get(k)
                if not t:
                    continue
                ok = self._check(t, (x.get("after") or 0) + 2)[0] or (t.get("fallback") and self._check(t["fallback"], (x.get("after") or 0) + 2)[0])
                if not ok:
                    left.append(k)
            if not left:
                s["later"].remove(x)
            else:
                x["keys"] = left

    def installed_after(self, key, since):
        """since 뒤에 짓기 시작한 판이 들어갔고 그 뒤로 원본이 바뀌지 않았는가(같은 원본이 이미 들어 있음)."""
        t = self.targets.get(key, {})
        m = t.get("mark")
        try:
            at = os.path.getmtime(m) if m else 0
        except OSError:
            return False
        return at >= since and not changed(t["dirs"], at + 1)

    def quiet(self, key, now):
        """원본이 QUIET 초 동안 바뀌지 않았나."""
        t = self.targets.get(key)
        return not t or not changed(t["dirs"], now - QUIET)

    def _close_dupes(self, s, keys, keep=None):
        """keys 를 묻던 다른 카드에서 그 앱을 빼고, 남는 것이 없으면 카드를 닫는다."""
        for mid, ks in list(s["asks"].items()):
            if mid == keep:
                continue
            rest = [k for k in ks if k not in keys]
            if rest == ks:
                continue
            if rest:
                s["asks"][mid] = rest
            else:
                s["asks"].pop(mid)
                self._close(mid)

    def _drop_stale_asks(self, s):
        """묻는 동안 다른 길(앱 담당이 넣음 등)로 같은 원본이 이미 들어간 앱은 카드에서 뺀다. 다 빠지면 카드를 닫고 조용히 알린다."""
        for mid, ks in list(s["asks"].items()):
            r = self.store.q("SELECT at FROM msgs WHERE id=?", (int(mid),))
            if not r:
                continue
            done = [k for k in ks if self.installed_after(k, r[0]["at"])]
            if not done:
                continue
            rest = [k for k in ks if k not in done]
            if rest:
                s["asks"][mid] = rest
            else:
                s["asks"].pop(mid)
                self._close(mid)
            for k in done:
                s["what"].pop(k, None)
            self.say("%s 에는 그사이 새 판이 이미 들어가 있어요. 따로 넣지 않아도 돼요." % self.name(done), quiet=True)

    def held(self, keys):
        """설치 멈춤(.install-hold)이 걸린 앱만."""
        return [k for k in keys if k in self.targets and self.targets[k].get("lock") and os.path.exists(self.targets[k]["lock"])]

    def phone_idle(self):
        return self.phone_open <= 0 and time.time() - self.phone_seen > 120

    # ---- 시계
    def tick(self, now=None):
        now = now or time.time()
        with self.lock:
            s = self.st()
            self._ask(s, now)
            self._drop_stale_asks(s)
            self._installed_since(s)
            self._drop_installed(s)
            self._answers(s, now)
            due = [x for x in s["later"] if self._due(x, now)]
            for x in due:
                s["later"].remove(x)
                self._enqueue(s, x["keys"])
            self._hold(s)
            start = None
            if s["queue"] and not self.busy:
                # 12-03 앱 담당이 원본을 고치는 중인 앱은 넣지 않고 줄에서 기다린다(다 고치면 차례대로). 한 번만 조용히 알린다.
                # 원본이 막 바뀌는 중(QUIET 초 안)인 앱도 조용해질 때까지 기다린다(말 없이).
                blocked = {k for group in s.get("reserved", {}).values() for k in group}
                blocked.update(k for k in self.held(s["queue"]) if s.get("automatic", {}).get(k))
                free = [k for k in s["queue"] if k not in blocked and not self.owner_busy(k) and self.quiet(k, now)]
                waiting = [k for k in s["queue"] if k not in free]
                told = s.setdefault("owner_told", [])
                new = [k for k in waiting if k not in told and self.owner_busy(k)]
                if new:
                    self.say("앱 담당이 %s 원본을 고치는 중이라, 다 고치면 차례대로 넣을게요." % self.name(new), quiet=True)
                    told.extend(new)
                s["owner_told"] = [k for k in told if k in waiting]
                if free:
                    start = self.busy = free[0]
                    s["queue"].remove(start)
                    s["running"] = {"key": start, "at": now, "auto": s.get("automatic", {}).get(start, False)}
            self.save(s)
        if start:
            threading.Thread(target=self._run, args=(start, s["running"]["auto"]), daemon=True).start()

    def _ask(self, s, now):
        if not s["pending"]:
            return
        age = now - min(p["at"] for p in s["pending"].values())
        if age < 20 or (age < ASK_MAX and self.fixing()):
            return
        pend, s["pending"] = s["pending"], {}
        for k, p in pend.items():   # 넣은 뒤 "바뀐 것" 으로 알린다
            s["what"][k] = (s["what"].get(k, []) + [t for t in p["jobs"] if t not in s["what"].get(k, [])])[-5:]
        titles = []
        for p in pend.values():
            titles += [t for t in p["jobs"] if t not in titles]
        head = "「%s」 끝났어요." % "」「".join(titles[:3]) if titles else "고친 것이 끝났어요."
        # 지금 넣는 중이거나 넣을 차례에 든 앱은 다시 묻지 않는다: 줄에 든 것은 그때 원본을 짓고, 넣는 중인 것은 끝난 뒤 이어 넣는다.
        riding = [k for k in pend if k == self.busy or k in s["queue"]]
        if riding:
            for k in riding:
                pend.pop(k)
                if k == self.busy and k not in s.setdefault("again", []):
                    s["again"].append(k)
            if not pend:
                return
            titles = []
            for p in pend.values():
                titles += [t for t in p["jobs"] if t not in titles]
            head = "「%s」 끝났어요." % "」「".join(titles[:3]) if titles else "고친 것이 끝났어요."
        held = self.held(pend)   # 멈춤이 걸린 앱은 '늘 바로' 여도 묻는다
        always = [k for k in pend if k in s["always"] and k not in held]
        ask = [k for k in pend if k not in always]
        if always:
            self._enqueue(s, always)
            mid = self.say("%s\n%s 에는 '늘 바로' 라서 지금 넣어요." % (head, self.name(always)), ["다음부터 묻기"], ttl=7 * 86400)
            s["undo"][str(mid)] = always
        if ask:
            tail = ("지금은 앱 설치를 멈춰 두었어요. 고르면 멈춤을 넘어 넣고, 고르지 않으면 넣지 않아요."
                    if self.held(ask) else "고르지 않으면 %d분 뒤 바로 넣어요." % (self.wait // 60))
            mid = self.say("%s\n새로 넣을 곳: %s\n%s" % (head, self.name(ask), tail), ASK, ttl=self.wait)
            s["asks"][str(mid)] = ask

    def _answers(self, s, now):
        for mid, keys in list(s["asks"].items()):
            if mid not in s["asks"]:   # 앞 카드에 답하며 겹친 카드로 닫힘
                continue
            a = self.store.msg_answer(int(mid), 0)
            if a["status"] == "pending":
                continue
            s["asks"].pop(mid)
            held = self.held(keys) if a["status"] != "answered" else []
            if held:   # 멈춤 중에는 고르지 않은 카드로 저절로 넣지 않는다
                rid = self.say("%s 에 새 판을 넣을까요?\n앱 설치를 멈춰 둔 동안 고르지 않아서 아직 넣지 않았어요. 넣으려면 아래를 눌러 주세요." % self.name(held), ["지금 넣기"], ttl=86400)   # 12-03 첫 줄이 알림·위젯의 '답할 것' 제목이라 묻는 말로
                s["retry"][str(rid)] = held
                keys = [k for k in keys if k not in held]
                if not keys:
                    continue
            self._close_dupes(s, keys)
            pick = a.get("option") if a["status"] == "answered" else 0
            if not isinstance(pick, int):
                pick = next((i for i, o in enumerate(ASK) if (a.get("text") or "").startswith(o[:2])), 0)
            if pick == 1:
                if any(self.targets[k].get("phone") for k in keys if k in self.targets):
                    s["later"].append({"keys": keys, "when": "idle"})
                    self.say("폰에서 plop 을 닫으면 %s 에 넣을게요." % self.name(keys), quiet=True)
                else:
                    self._enqueue(s, keys)
            elif pick == 2:
                s["later"].append({"keys": keys, "when": tonight(now)})
                self.say("오늘 밤 %d시에 %s 에 넣을게요." % (NIGHT, self.name(keys)), quiet=True)
            else:
                if pick == 3:
                    s["always"] = sorted(set(s["always"]) | set(keys))
                    self.say("%s 은 앞으로 묻지 않고 바로 넣을게요. 지금 넣어요." % self.name(keys), quiet=True)
                self._enqueue(s, keys)
        for box in ("undo", "retry"):
            for mid, keys in list(s[box].items()):
                a = self.store.msg_answer(int(mid), 0)
                if a["status"] == "pending":
                    continue
                s[box].pop(mid)
                if a["status"] != "answered":
                    continue
                if box == "undo":
                    s["always"] = [k for k in s["always"] if k not in keys]
                    self.say("%s 은 다음부터 다시 물어볼게요." % self.name(keys), quiet=True)
                else:
                    self._enqueue(s, keys)

    def _close(self, mid):
        """답을 기다리던 카드를 닫는다(확인 목록·기기 알림에서 사라짐)."""
        self.store.x("UPDATE msgs SET status='expired', read=1 WHERE id=? AND status='waiting'", (int(mid),))
        self.store.notify("clear", "", "", {"nids": ["msg-%d" % int(mid)]})
        self.store.changed()

    def _settle(self, s, key):
        """key 에 새 판이 들어갔으니 그 앱의 '못 넣었어요·지금 넣기' 카드는 닫는다."""
        for mid, keys in list(s["retry"].items()):
            if key in keys:
                rest = [k for k in keys if k != key]
                if rest:
                    s["retry"][mid] = rest
                else:
                    s["retry"].pop(mid)
                    self._close(mid)

    def _installed_since(self, s):
        """다른 길(손으로 돌린 설치·30분 자동 설치)로 새 판이 들어갔으면 남은 실패 카드를 닫는다(12-03)."""
        for mid, keys in list(s["retry"].items()):
            r = self.store.q("SELECT at FROM msgs WHERE id=?", (int(mid),))
            if not r:
                continue
            for k in keys:
                t = self.targets.get(k)
                if not t or k == self.busy:
                    continue
                ok = self._check(t, r[0]["at"] + 2)[0] or (t.get("fallback") and self._check(t["fallback"], r[0]["at"] + 2)[0])
                if ok:
                    self._settle(s, k)

    def _enqueue(self, s, keys):
        for k in keys:
            if k in self.targets and k not in s["queue"] and k != self.busy:
                s["queue"].append(k)

    def _hold(self, s):
        """물어 두거나 미뤄 둔 앱은 30분 자동 설치가 먼저 넣지 않게 표시를 새로 해 둔다(2분 안 새로 하면 풀림)."""
        waiting = set(k for ks in s["asks"].values() for k in ks) | set(k for x in s["later"] if x.get("when") != "fixed" for k in x["keys"])
        waiting.update(k for group in s.get("reserved", {}).values() for k in group)
        for k in waiting:
            h = self.targets.get(k, {}).get("hold")
            if h:
                with suppress(OSError):
                    os.makedirs(os.path.dirname(h), exist_ok=True)
                    with open(h, "w") as f:
                        f.write(str(time.time()))

    # ---- 넣기
    @staticmethod
    def _exec(cmd, auto=False, extra=None):
        # 작은 수정의 자동 반영에는 사람이 고른 설치 권한을 넘기지 않는다.
        env = dict(os.environ, PLOP_OWNER="0" if auto else "1", PATH="/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:" + os.environ.get("PATH", ""))
        env.update(extra or {})
        try:
            p = subprocess.Popen(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                                 cwd=os.path.dirname(cmd[1]), env=env, start_new_session=True)
            try:
                p.wait(timeout=RUN_MAX)
            except subprocess.TimeoutExpired:
                try:   # 설치 파일이 띄운 xcodebuild 까지 함께(남으면 build 폴더 자물쇠를 쥐고 다음 넣기를 막았다)
                    os.killpg(p.pid, 9)
                except OSError:
                    p.kill()
        except OSError as e:
            sys.stderr.write("[plop] appupdate %s: %s\n" % (cmd[1], type(e).__name__))

    @staticmethod
    def _check(t, t0):
        """(됐나, 결과 글). t0 뒤에 다시 쓰인 결과 글만 본다."""
        try:
            with open(t["result"], encoding="utf-8") as f:
                text = f.read() if os.path.getmtime(t["result"]) >= t0 - 1 else ""
        except OSError:
            text = ""
        return t["ok"] in text or bool(t.get("same") and t["same"] in text), text

    @staticmethod
    def _opened(t, text):
        if t.get("opened"):
            return t["opened"] in text
        if t.get("process"):
            try:
                match = ["-x", t["process"]]
                if t.get("key") == "plop-mac":
                    # Match the installed GUI only, including older builds. The CLI is also named plop.
                    roots = "|".join(re.escape(os.path.dirname(p)) for p in MAC_PLISTS)
                    match = ["-f", "^(" + roots + ")/MacOS/(%s)([[:space:]]|$)" % "|".join(x.rstrip("/") for x in oldnames.MAC_APPS)]
                return subprocess.run(["/usr/bin/pgrep", *match], stdout=subprocess.DEVNULL,
                                      stderr=subprocess.DEVNULL, timeout=5).returncode == 0
            except (OSError, subprocess.TimeoutExpired):
                return False
        return None

    def _floor(self, t):
        """이미 들어간 판: 이 Mac 의 앱 판과 plop 이 넣거나 올린 가장 높은 판 가운데 높은 것."""
        vs = [app_version(t)[0], (self.st().get("ver_top") or {}).get(t.get("ver_group") or "")]
        vs = [v for v in vs if v and _ver(v)]
        return max(vs, key=_ver) if vs else None

    def _too_old(self, t):
        """(12-17) 앱 원본 판이 이미 들어간 판보다 낮으면 넣지 않는다(옛 0.6.2 원본이 2.0.1 맥 앱을 덮고 TestFlight 에서 거절됨)."""
        if not t.get("ver_src"):
            return ""
        src, top = src_version(t), self._floor(t)
        if src and top and _ver(src) < _ver(top):
            return "앱 원본 판(%s)이 이미 들어간 판(%s)보다 낮아 넣지 않았어요." % (src, top)
        return ""

    def _ver_note(self, t, text):
        """넣은 판 번호(실행 기록에 남게). 맥은 실제로 들어간 앱에서, 아이폰·TestFlight 는 원본과 빌드 번호에서."""
        if not t.get("ver_src"):
            return ""
        if t.get("ver_show"):
            v, b = app_version(t)
        else:
            v, m = src_version(t), re.search(r"빌드 (\d{12})", text or "")
            b = m.group(1) if m else None
        if not v:
            return ""
        return " [%s%s]" % (v, " · " + b if b and len(b) >= 8 else "")

    def _run(self, key, auto=False):
        t, t0 = self.targets[key], time.time()
        old = self._too_old(t)
        if old:
            self._report(key, t0, False, old)
            return
        kd = None
        try:
            kd = key_dir() if t.get("plop_keys") else None
        except Exception as e:   # 열쇠를 못 꺼내도 넣기는 돌려 본다(설치 기록에 까닭이 남음)
            sys.stderr.write("[plop] appupdate keys: %s\n" % type(e).__name__)
        try:
            self._exec(t["cmd"], auto, {"PLOP_DATA": kd} if kd else None)
        finally:
            drop_keys(kd)
        ok, text = self._check(t, t0)
        how, fb = t.get("done"), t.get("fallback")
        if not ok and fb:
            first = reason(text) if text else "설치 기록이 남지 않았어요."
            t1 = time.time()
            self._exec(fb["cmd"], auto)
            ok, text = self._check(fb, t1)
            if ok:
                how = fb["done"]
            else:
                text = "바로 넣기: %s\nTestFlight: %s" % (first, reason(text) if text else "기록이 남지 않았어요.")
        self._report(key, t0, ok, text, how)

    def _report(self, key, t0, ok, text, how=None):
        t = self.targets[key]
        if ok and not how and not (t.get("same") and t["same"] in text):
            opened = self._opened(t, text)
            if opened is not None:
                how = "새 판을 넣고 실행을 확인했어요." if opened else "새 판을 넣었지만 실행은 확인하지 못했어요."
        mins = max(1, round((time.time() - t0) / 60))
        with self.lock:
            s = self.st()
            what = s["what"].pop(key, [])
            if ok:
                same = bool(t.get("same") and t["same"] in (text or ""))
                if same:
                    self.say("%s 에는 이미 최신 판이 들어 있어서 다시 넣지 않았어요." % t["name"], quiet=True)
                else:
                    line = "%s: %s" % (t["name"], how) if how else "%s 에 새 판을 넣었어요." % t["name"]
                    note = self._ver_note(t, text)   # 12-17 넣은 판 번호를 함께 남긴다(옛 원본이 들어가면 바로 보이게)
                    self.say("%s%s (%d분 걸림)%s" % (line, note, mins, "\n바뀐 것: 「%s」" % "」「".join(what[:3]) if what else ""), quiet=True)
                    v = src_version(t) if t.get("ver_group") else None
                    top = s.setdefault("ver_top", {})
                    if v and (not _ver(top.get(t["ver_group"]) or "") or _ver(v) > _ver(top[t["ver_group"]])):
                        top[t["ver_group"]] = v
                self._settle(s, key)
                # 넣는 동안 또 고친 것: 묻지 않고 한 번 더(그 판을 짓기 시작한 뒤 바뀐 파일이 있을 때만, AGAIN_MAX 번까지).
                again = s.setdefault("again", [])
                n = s.setdefault("again_n", {}).get(key, 0)
                mark = t.get("mark")
                try:
                    built = os.path.getmtime(mark) if mark and not same else t0
                except OSError:
                    built = t0
                if changed(t["dirs"], built + 1) and n < AGAIN_MAX:
                    s["again_n"][key] = n + 1
                    if key not in s["queue"]:
                        s["queue"].append(key)
                else:
                    s["again_n"].pop(key, None)
                    if key not in s["queue"]:
                        s.get("automatic", {}).pop(key, None)
                s["again"] = [k for k in again if k != key]
            else:
                why = text if text.startswith("바로 넣기:") else (reason(text) if text else "설치 기록이 남지 않았어요.")
                owner = self.owner_busy(key)
                if owner or code_error(why) or stale_src(why):
                    # 12-03 사용자: '다시 해 보기'를 누르면 앱 담당 작업과 부딪친다. 다시 해도 같은 데서 멈추니 단추 없이 알리고,
                    # 담당이 끝나고 원본이 다시 고쳐지면 저절로 넣는다(다른 길로 들어가면 그만 기다림).
                    tail = ("앱 담당이 원본을 고치는 중이라 지금은 다시 넣지 않아요. 다 고치면 저절로 넣어요." if owner
                            else "원본이 최신 판으로 맞춰지면 저절로 넣어요." if stale_src(why)
                            else "코드가 다시 고쳐지면 그때 저절로 넣어요.")
                    self.say("%s 에 넣지 못했어요.\n%s\n%s" % (t["name"], plain(why), tail), quiet=True)
                    s["later"] = [x for x in s["later"] if not (x.get("when") == "fixed" and key in x["keys"])]
                    s["later"].append({"keys": [key], "when": "fixed", "after": time.time()})
                else:
                    mid = self.say("%s 에 넣지 못했어요.\n%s\n고친 판이 들어가면 이 카드는 저절로 닫혀요." % (t["name"], plain(why)), ["다시 해 보기"], ttl=86400)
                    s["retry"][str(mid)] = [key]
                if what:
                    s["what"][key] = what   # 다시 해 보기로 넣을 때 다시 알린다
            s.pop("running", None)
            self.busy = None
            self.save(s)

    def resume(self):
        """넣던 중에 플롭이 다시 켜졌으면: 끝까지 된 결과가 남았으면 알리고, 아니면 다시 넣는다."""
        s = self.st()
        r = s.get("running")
        if not r or r.get("key") not in self.targets:
            return
        t = self.targets[r["key"]]
        ok, text = self._check(t, r["at"])
        how = t.get("done")
        if not ok and t.get("fallback"):
            ok, text = self._check(t["fallback"], r["at"])
            how = t["fallback"]["done"]
        if ok:
            self.busy = r["key"]
            self._report(r["key"], r["at"], True, text, how)
        else:
            s.pop("running", None)
            self._enqueue(s, [r["key"]])
            self.save(s)

def install(srv):
    """srv: server 모듈. 일 끝남을 감싸고, state 에 webver 를 싣고, 아이폰 앱이 붙어 있는지 세고, 시계를 돌린다."""
    store, worker, H = srv.STORE, srv.WORKER, srv.H
    up = worker.app_updater = Updater(store, worker)
    web = os.path.join(HERE, "web", "index.html")

    def finish_job(_out, jid, *a, **kw):
        import plopdelivery
        job = store.job(jid) or {}
        if job.get("kind") == plopdelivery.KIND:
            _safe(plopdelivery.report, store, job)
            return
        if store.get("fixrelease:%d" % jid):
            return   # 사본 합치기와 함께 처리. 두 번째 설치 카드를 만들지 않는다.
        threading.Thread(target=lambda: _safe(up.job_done, jid), daemon=True).start()
    hooks.post(store, "finish_job", finish_job, by="appupdate")

    looked = [0.0]

    def state(out):
        if time.monotonic() - looked[0] > 2:   # 조각을 고치면 열린 화면도 곧 알게
            looked[0] = time.monotonic()
            with oops.quiet():
                import page
                page.build()
        with suppress(OSError):
            out["webver"] = int(os.path.getmtime(web))
    hooks.post(store, "state", state, by="appupdate")

    orig_route = H.route

    def route(self, method):
        phone = (self.headers.get("User-Agent") or "").startswith(oldnames.PHONE_APP)
        if not phone:
            return orig_route(self, method)
        up.phone_seen = time.time()
        stream = self.path.split("?")[0].rstrip("/").endswith("/events")
        up.phone_open += 1 if stream else 0
        try:
            return orig_route(self, method)
        finally:
            up.phone_open -= 1 if stream else 0
            up.phone_seen = time.time()
    H.route = route

    def loop():
        import plopdelivery
        _safe(up.resume)
        while True:
            time.sleep(15)
            _safe(up.tick)
            _safe(plopdelivery.settle, up)
            _safe(plopdelivery.tick, up)
    threading.Thread(target=loop, daemon=True).start()
    return up


def _safe(fn, *a):
    try:
        fn(*a)
    except Exception as e:
        sys.stderr.write("[plop] appupdate: %s %s\n" % (type(e).__name__, str(e)[:120]))
