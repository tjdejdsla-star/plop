# -*- coding: utf-8 -*-
"""마지막 확인 한 장 (super-end-1225): Super 로 맡긴 일은 하는 동안 묻지 않고, 다 한 뒤에 한 번만 여쭌다.

하는 동안
  - 카드로 물었을 동작은 하지 않고 적어 둔 뒤, AI 에게는 바로 거절로 답한다(defer). 무엇을 위험하다고 볼지는 바꾸지 않는다.
  - 고르는 물음은 추천대로 정하고 적어 둔다(choose). 되돌릴 수 없는 단계(hold)는 남겨 둔다.
  - 고친 것은 단계가 끝날 때마다 그 일의 가지에 저장하고, 원본에는 넣지 않는다(worksite.HOLD).
다 한 뒤 (settle)
  - 원본에 넣기, 올리기, 적어 둔 동작, 남겨 둔 단계를 카드 한 장에 모은다. 아무것도 없으면 카드도 없다.
답 (POST /ask/N. 맡긴 일은 이 주소를 부르지 못한다: localpeer)
  {"allow": true, "seen": true, "skip": ["a1", …]}   적용하기. skip 은 뺀 것. seen 은 적힌 것을 다 보여 준 카드만 보낸다
  {"allow": true, "seen": true, "only": true}        원본에만 넣기. skip 이 함께 와도 보지 않는다
  {"text": "…"}                        고칠 곳 말하기. 적어 둔 것은 거두고 이어서 고친다
  {"allow": false}                     버리기. 원본은 그대로. 고친 가지는 남아 결과 카드에서 되살릴 수 있다

허락은 도구 이름, 입력, 폴더, 그 명령이 여는 파일들의 내용이 모두 같을 때 한 번만 통하고 하루가 지나면 없어진다(take).
"""
import glob
import hashlib
import json
import os
import re
import shlex
import threading
import time
from contextlib import suppress

import hooks
import oops
import permmode
import lastwords
import worksite

KIND = "마지막 확인"
NOTE = "마지막에 여쭐 것"           # 권한 기록에 남는 말
KEY = "lastask:%d"                 # 큰 일 번호 → {"items", "ship", "holds", "chose", "card", "sites", "fix", "withdrawn", "back"(거둔 것 그대로), "seq", "told", "sent"(이번 차례에 허락해 시킨 것)}
OK = "lastask_ok:%d"               # 허락한 동작: {지문: {"until", "heads"}}
GO = "lastask_go:%d"               # 자리에서 먼저 할 동작이 있어 나눠 적용하는 중: 나머지
OK_FOR = 86400
MARK = "[마지막 확인]"
LOGIN_LINE = re.compile(r"^\s*로그인\s*:\s*([^|\n]+)", re.M)   # AI 가 결과 끝에 적는 줄(work.md)
SHIP_CMD = re.compile(r"^\s*(?:[-*]\s*)?올리기 명령\s*[:：]\s*(.+)$", re.M)
SHIP_HOW = ("올리기 명령: cd /절대/경로 && (실행할 명령 그대로, 줄임표나 빈칸 채우기 없이)\n"
            "plop 이 이 줄들을 마지막 카드에 보여 주고, 허락하면 글자 그대로 한 번씩 시킨다. 적힌 것과 한 글자라도 다른 명령은 다시 여쭤야 한다.")
SHIP_NOTE = ("\n- 이 일은 [Super] 다. 올리는 명령을 이미 시도해서 plop 이 적어 두었으면 '올리기:' 줄을 쓰지 않는다. 아직 시도하지 않은 올리기가 있을 때만 '올리기:' 줄을 쓰고, 바로 아래에 명령을 순서대로 한 줄에 하나씩 적는다(실행하지 않는다).\n" + SHIP_HOW)
TIP = "여기 적힌 것은 아직 하지 않았어요."
PUSH = re.compile(r"\bgit\b.*\bpush\b|\bgh\s+(?:pr|release)\b", re.S)
MAX_ITEMS, LONG, ALL_LONG = 30, 4000, 24000   # 카드에 다 보일 수 있는 만큼만 적는다. 넘으면 자르지 않고 적지 않는다
LOCK = threading.RLock()


class Closed(ValueError):
    """이미 답했거나 없어진 카드."""


_tl = threading.local()

SAID = ("이 동작은 지금 하지 않는다. plop 이 적어 두었고, 일이 다 끝난 뒤 사용자에게 다른 것과 함께 한 번에 여쭌다. "
        "다른 명령이나 다른 길로 돌아가서 하지 않는다. 이 동작 바로 앞까지 준비해 두고 나머지 일을 끝까지 한다. "
        "허락을 받으면 이 대화에 이어서 똑같은 동작을 다시 시킨다. 그때까지 이 동작이 여는 파일은 바꾸지 않는다.")
FOLDER = ("어느 폴더에서 하는지 알 수 없어 적어 두지 못했다. 명령 맨 앞에 `cd /절대/경로 && ` 를 붙여 같은 명령을 한 번 다시 시도하면, "
          "실행하지 않고 적어 두었다가 일이 끝난 뒤 사용자에게 한 번에 여쭌다.")
LITERAL = ("이 동작은 지금 하지 않는다. 파일 자리에 변수가 있어 무엇을 여는지 견줄 수 없어 적어 두지 못했다. 변수 대신 전체 경로를 글자 그대로 적어 한 번 다시 시도하면, "
           "실행하지 않고 적어 두었다가 일이 끝난 뒤 사용자에게 한 번에 여쭌다. 그렇게 적을 수 없으면 결과의 '못 한 것:' 에 적는다.")
TOO_LONG = ("이 동작은 지금 하지 않는다. 너무 길어서 사용자에게 다 보여 줄 수 없어 적어 두지도 못했다. 같은 일을 짧은 동작 여러 개로 나눠 하나씩 다시 시도한다. "
            "나눌 수 없으면 결과의 '못 한 것:' 에 적는다.")
SPLIT = ("이 동작은 지금 하지 않았다. 위험한 것이 보여서가 아니라 plop 이 이 명령 속을 다 읽지 못해서다. 명령을 하나씩 나누고 변수나 $( ) 대신 실제 값과 전체 경로를 적어 "
         "속이 보이게 다시 내면 똑같은 검사를 다시 받는다. 나눠도 막히는데 꼭 필요하면 같은 명령을 글자 그대로 한 번 더 낸다. 그러면 적어 두었다가 일이 끝난 뒤 사용자에게 여쭌다. "
         "보내기, 지우기, 비밀 파일로 막힌 동작은 나눠서 다시 내지 않는다.")
CHECKING = lambda jid: False       # install 이 worker.checking 으로 바꾼다
CHECKER = "검토하는 중에는 하지 않는 동작이다. 하지 않은 것으로 보고 나머지를 검토한다."


# ------------------------------------------------------------ 어느 일인가
def _rec(store, root):
    r = store.get(KEY % int(root))
    return dict(r) if isinstance(r, dict) else {}


def _save(store, root, rec):
    store.set(KEY % int(root), {k: v for k, v in rec.items() if v} or None)


def root_of(store, jid, j=None):
    """나눠 시킨 일이면 큰 일. 적어 둔 것과 카드는 큰 일에 하나다."""
    j = j or store.job(int(jid)) or {}
    return int(j.get("parent") or jid)


@oops.give(False)
def on(store, jid, j=None):
    """이 일을 마지막에 한 번만 묻나: Super 로 맡긴 일(바로 답하는 가벼운 부탁은 대화라서 그대로)."""
    j = j or (store.job(int(jid)) if jid else None)
    return bool(j) and j.get("kind") != "quick" and permmode.of_job(int(jid), j)[0] == "super"


# ------------------------------------------------------------ 같은 동작인가 (지문)
_TOKEN = re.compile(r"[^\s'\"`|;&<>()\[\]{},=@]+")
_CODE = (".py", ".sh", ".bash", ".zsh", ".js", ".mjs", ".cjs", ".ts", ".rb", ".pl", ".applescript", ".scpt", ".swift", ".command")
_BUILD = re.compile(r"(?:^|[\s;&|/])(?:npm|npx|pnpm|yarn|bun|make|fastlane)(?:\s|$)")
_MOD = re.compile(r"\s-m\s+([\w.]+)")   # python3 -m 모듈
MAX_FILES = 1500
MAX_SEC = 8   # 견주는 데 쓰는 시간. 넘으면 다 보지 못한 것으로 친다


def _dirs(cmd, cwd):
    """명령이 도는 폴더들: 시작한 곳, cd 로 옮긴 곳, git -C 로 가리킨 곳."""
    out, here = [os.path.realpath(cwd or "/")], os.path.realpath(cwd or "/")
    try:
        lex = shlex.shlex(cmd, posix=True, punctuation_chars=";|&()")
        lex.whitespace_split, lex.commenters = True, ""
        words = list(lex)
    except ValueError:
        words = cmd.split()
    for w, x in zip(words, words[1:]):
        if w in ("cd", "pushd", "-C", "--prefix", "--cwd"):
            p = os.path.realpath(os.path.join(here, os.path.expanduser(x)))
            if w in ("cd", "pushd"):
                here = p
            if p not in out:
                out.append(p)
    return out


def _digest(p):
    st = os.stat(p)
    if st.st_size > 64 * 1024 * 1024:   # shortcut: 아주 큰 파일은 크기와 고친 때로 견준다. 큰 파일을 바꿔치기할 걱정이 생기면 모두 읽는다
        return "%d/%d" % (st.st_size, st.st_mtime_ns)
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for part in iter(lambda: f.read(1 << 20), b""):
            h.update(part)
    return h.hexdigest()


def _is_code(p):
    if p.endswith(_CODE) or os.path.basename(p) in ("Makefile", "package.json", "Fastfile"):
        return True
    with open(p, "rb") as f:
        return f.read(2) == b"#!"


def _known(w):
    """$HOME 과 $PWD 는 아는 자리로 바꾼다."""
    return re.sub(r"^\$(?:PWD\b|\{PWD\})/", "./", re.sub(r"^\$(?:HOME\b|\{HOME\})(?=/|$)", "~", w))


def _hidden(cmd):
    """명령에 그대로 적힌 파일 자리 가운데 변수나 $( ) 가 들어 무엇인지 알 수 없는 것이 있는가. 작은따옴표 안과 주소는 뺀다."""
    cmd = re.sub(r"<<-?\s*(['\"])(\w+)\1.*?^\s*\2$", "", cmd, flags=re.S | re.M)
    cmd = re.sub(r"'[^']*'", "''", cmd)
    return any(re.search(r"[$`]", w) and re.search(r"[/.]", w) and "://" not in w and " " not in w for w in map(_known, _quoted(cmd)))


def _shell(text):
    return bool(re.match(r"#!.*\b(?:ba|z|da|k)?sh\b", text))


def _found(words, dirs, code_only, stars=2):
    """stars: 셸이 펼칠 이름(*)을 펴 볼지. 2 모두, 1 은 ** 빼고, 0 은 안 봄(셸이 아닌 코드의 * 는 이름이 아니라 글이다)."""
    words = [_known(w) for w in words]
    for w in words:
        if len(w) > 400 or "$" in w:
            continue
        for d in dirs:
            p = os.path.realpath(os.path.join(d, os.path.expanduser(w)))
            hit = next((x for x in [p] + ([p + e for e in (".js", ".mjs", ".ts", ".py")] if code_only else []) if os.path.isfile(x)), None)
            if hit and (not code_only or _is_code(hit)):
                yield hit
    for w in () if code_only else words:   # 셸이 펼칠 이름들. 다 적힌 이름을 먼저 본다
        for d in dirs if len(w) <= 400 and "$" not in w and re.search(r"[*?\[]", w) and stars > ("**" in w) else ():
            yield from [os.path.realpath(p) for p in sorted(glob.glob(os.path.join(d, os.path.expanduser(w)), recursive=True)) if os.path.isfile(p)][:MAX_FILES + 1]


def _quoted(cmd):
    """따옴표 안에 빈칸이나 기호가 든 파일 이름. -T파일, --data=@파일, file=@파일;type=… 처럼 붙여 쓴 것도."""
    out = []
    with suppress(ValueError):
        for w in shlex.split(cmd):
            w = w.split(";type=")[0]
            out += [w] + [w[m.end():] for m in re.finditer(r"[=@<]", w)] + ([w[2:]] if re.match(r"-[A-Za-z].", w) else [])
    return out


def files_of(tool, ti, cwd):
    """이 동작이 여는 파일들 → {길: 내용 지문}. 스크립트가 부르는 스크립트까지 따라간다.
    shortcut: 폴더를 통째로 가리키는 동작은 폴더 속까지 견주지 않는다. 그런 동작이 문제가 되면 목록의 지문을 더한다."""
    cmd = str(ti.get("command") or "") if tool == "Bash" else ""
    dirs = _dirs(cmd, cwd) if cmd else [os.path.realpath(cwd or "/")]
    words = _TOKEN.findall(cmd) + _quoted(cmd) if cmd else [w for w in _TOKEN.findall(json.dumps(ti, ensure_ascii=False)) if w.startswith(("/", "~/"))]
    for m in _MOD.findall(cmd):
        words += [m.replace(".", "/") + x for x in (".py", "/__init__.py", "/__main__.py")]
    if _BUILD.search(cmd):
        words += ["package.json", "Makefile", "fastlane/Fastfile"]
    import permissions
    got, todo = {}, []
    with oops.quiet():
        todo = [(p, 0) for p in _found(words, dirs, False)]
    end = time.time() + MAX_SEC
    while todo and len(got) < MAX_FILES and time.time() < end:
        p, depth = todo.pop(0)
        if p in got:
            continue
        try:
            got[p] = _digest(p)
            if depth < 4 and os.path.getsize(p) <= 512 * 1024 and _is_code(p) and not permissions._inside(p, permissions.SELF_DIR):   # plop 이 준 도구는 그 파일만 견준다
                with open(p, encoding="utf-8", errors="replace") as f:
                    text = f.read()
                near = [os.path.dirname(p)] + dirs
                more = _TOKEN.findall(text) + re.findall(r"\$(?:\w+|\{\w+\})/([\w./-]+)", text)   # "$DIR/a.sh" 는 곁에서 찾는다
                if p.endswith(".py"):
                    more += [m.replace(".", "/") + ".py" for m in re.findall(r"^\s*(?:from|import)\s+([\w.]+)", text, re.M)]
                named = {w for w in more if "/" in w or re.search(r"\w\.\w+$", w)}
                todo += [(x, depth + 1) for code in (True, False) for x in _found(named, near, code, p.endswith((".sh", ".bash", ".zsh", ".command")) or _shell(text))]   # 부르는 스크립트도, 여는 자료 파일도
        except OSError:
            got[p] = "?"
    if todo:
        got["다 보지 못함"] = str(time.time())   # 어느 허락과도 같지 않게: 견주지 못한 파일이 있으면 다시 여쭌다
    return got


def _input(tool, ti):
    """견줄 입력. 명령에 붙는 설명과 기다리는 시간은 하는 일이 아니라서 뺀다."""
    return {k: v for k, v in ti.items() if not (tool == "Bash" and k in ("description", "timeout"))}


def fingerprint(tool, ti, cwd):
    ti = ti if isinstance(ti, dict) else {}
    dirs = _dirs(str(ti.get("command") or ""), cwd) if tool == "Bash" else [os.path.realpath(cwd or "/")]
    raw = json.dumps([tool, _input(tool, ti), dirs, sorted(files_of(tool, ti, cwd).items())], ensure_ascii=False, sort_keys=True)
    return hashlib.sha256(raw.encode("utf-8", "replace")).hexdigest()


def heads(tool, ti, cwd):
    """git 으로 내보내는 동작이면 지금 커밋들. 허락한 뒤에 커밋이 더 붙으면 다른 동작이다."""
    cmd = str(ti.get("command") or "")
    if tool != "Bash" or not re.search(r"(?:^|[\s;&|/])(?:git|gh)\s", cmd):
        return {}
    out, named = {}, _pushed(cmd)
    for d in _dirs(cmd, cwd):
        if os.path.isdir(d):
            tips = [worksite._out(d, "rev-parse", "--verify", "--quiet", x) for x in named or ()]
            if not named or not all(tips):   # 무엇이 나가는지 다 알 수 없으면 가지와 꼬리표 모두
                tips = (worksite._out(d, "for-each-ref", "--format=%(refname) %(objectname)", "refs/heads", "refs/tags") or "").splitlines()
            now = [worksite._out(d, "rev-parse", "HEAD") or "", worksite._out(d, "remote", "-v") or "", worksite._out(d, "config", "--get-regexp", r"^(push\.|remote\.pushdefault$|remote\..*\.(push|mirror)$|branch\..*\.(remote|pushremote|merge)$)") or "", *tips]   # 올라가는 곳이 바뀌어도 다른 동작이다
            out[d] = hashlib.sha256(json.dumps(now).encode("utf-8", "replace")).hexdigest()   # 주소에 열쇠가 든 저장소도 있어 그대로 적지 않는다
    return out


_ONE = re.compile(r"\s*(?:cd [^\s'\"$`*?;&|<>()]+|git(?: -C [\w./~-]+)? push((?: (?:-u|--set-upstream|-f|--force|--force-with-lease|-q|--quiet))*) (?!-)[\w./-]+((?: \+?(?!-)[\w./-]+(?::[\w./-]+)?)+)(?: 2>&1)?)\s*")


def _pushed(cmd):
    """git push 가 내보내는 것들의 이름. cd 와 다 적힌 push 만 있을 때만 안다. 다른 것이 섞였으면 None."""
    out = []
    for part in cmd.split("&&"):
        m = _ONE.fullmatch(part)
        if not m or " -" in (m[2] or ""):
            return None
        out += [x.lstrip("+").split(":")[0] for x in (m[2] or "").split()]
    return out or None


# ------------------------------------------------------------ 하는 동안: 적어 두기, 허락 쓰기
def take(store, jid, tool, ti, cwd):
    """마지막 카드에서 허락한 바로 그 동작인가. 맞으면 허락을 쓰고 지운다."""
    ti, root = ti if isinstance(ti, dict) else {}, root_of(store, jid)
    if not store.get(OK % root):
        return False
    fp = fingerprint(tool, ti, cwd)
    with LOCK:
        d = dict(store.get(OK % root) or {})
        got = d.pop(fp, None)
        if not got:
            return False
        store.set(OK % root, d or None)
    return float(got.get("until") or 0) > time.time() and (got.get("heads") or {}) == heads(tool, ti, cwd)


def _named(title):
    import plainask
    import turncard
    return plainask.noun(turncard._question(title)).rstrip("?")


def _shown(tool, ti, detail, redo):
    """카드에 보일 전부. 설명 글은 줄인 것일 수 있어 입력을 그대로 덧붙인다. 허락할 것을 다 볼 수 있어야 한다."""
    out = str(detail or "")
    raw = "" if redo else str(ti.get("command") or "") if tool == "Bash" else json.dumps(ti, ensure_ascii=False, indent=1)
    return out if raw.strip() in out else (out + "\n" + raw).strip()


def defer(store, jid, tool, ti, cwd, title="", line="", detail="", out=False, checking=False, blind=False, redo="", grave=False, dim=False):
    """동작을 하지 않고 적어 둔다. → AI 에게 줄 말.
    redo: 허락한 뒤 AI 에게 어떻게 다시 하라고 할지(도구 입력을 그대로 보여 줄 수 없을 때).
    grave: 잃는 것이 있다. dim: 위험한 것이 보인 것은 아니고 속을 다 읽지 못했다.
    blind: 명령이 실제로 도는 폴더를 모르는 AI(Claude 는 cd 로 옮긴 자리를 알려 주지 않는다)."""
    ti = ti if isinstance(ti, dict) else {}
    j = store.job(int(jid)) or {}
    if checking or j.get("kind") == "review" or CHECKING(int(jid)):
        return CHECKER
    cmd = str(ti.get("command") or "")
    if blind and tool == "Bash" and not re.match(r"\s*\(?\s*cd\s+[\"']?[/~]", cmd):
        return FOLDER
    if tool == "Bash" and _hidden(cmd):
        return LITERAL
    root, fp, shown = root_of(store, jid, j), fingerprint(tool, ti, cwd), _shown(tool, ti, detail, redo)
    with LOCK:
        rec = _rec(store, root)
        if dim and fp not in (rec.get("dim") or []):   # 나눠서 보이게 다시 낼 기회를 한 번 준다. 똑같이 또 오면 적어 둔다
            rec["dim"] = ((rec.get("dim") or []) + [fp])[-40:]
            _save(store, root, rec)
            return SPLIT
        items = list(rec.get("items") or [])
        if any(x["fp"] == fp for x in items):
            return SAID
        if len(items) >= MAX_ITEMS:
            return SAID + " 적어 둔 것이 너무 많아 이 동작은 적지 못했다. 결과의 '못 한 것:' 에 적는다."
        if len(shown) > LONG or sum(len(x["detail"]) for x in items) + len(shown) > ALL_LONG:
            return TOO_LONG
        rec["seq"] = int(rec.get("seq") or 0) + 1
        items.append({"id": "a%d" % rec["seq"], "fp": fp, "tool": tool, "input": ti, "cwd": cwd, "job": int(jid), "out": bool(out), "redo": redo, "grave": bool(grave),
                      "title": _named(title)[:80], "line": " ".join(str(line or "").split())[:200],
                      "detail": shown, "at": time.time()})
        rec["items"] = items
        _save(store, root, rec)
    store.note(int(jid), "%s: %s" % (NOTE, _named(title)[:100]), quiet=True)
    return SAID


def choose(store, jid, c, hold):
    """고르는 물음을 추천대로 정하고 적어 둔다. c: choice.clean 이 다듬은 것."""
    root, rec_ = root_of(store, jid), c["options"][c["rec"]]
    with LOCK:
        rec = _rec(store, root)
        if hold:
            rec["seq"] = int(rec.get("seq") or 0) + 1
            rec["holds"] = [x for x in rec.get("holds") or [] if x["q"] != c["q"]] + [
                {"id": "h%d" % rec["seq"], "q": c["q"], "pick": rec_["label"], "does": rec_.get("does") or ""}]
        else:
            rec["chose"] = ([x for x in rec.get("chose") or [] if x["q"] != c["q"]] + [{"q": c["q"], "pick": rec_["label"]}])[-10:]
        _save(store, root, rec)
    store.note(int(jid), ("'%s' 는 마지막에 여쭐게요." % c["q"]) if hold else "'%s' 는 추천대로 '%s' 쪽으로 정했어요." % (c["q"], rec_["label"]), quiet=True)


def by_hand(store, jid, what):
    """plop 이 하지 않는 것(다른 계정 고르기, 은행 로그인 등): 마지막 카드에 '직접 할 것' 한 줄."""
    root = root_of(store, jid)
    with LOCK:
        rec = _rec(store, root)
        rec["self"] = list(dict.fromkeys((rec.get("self") or []) + [" ".join(what.split())[:160]]))[-6:]
        _save(store, root, rec)
    store.note(int(jid), "직접 해 주셔야 해요: " + what[:120], quiet=True)


def ship(store, worker, jid, what, how):
    """'올릴까요' 카드 대신 마지막 카드에 넣는다. → 넣었나
    올리는 명령까지 적혀 있으면 그 명령을 적는다. 그래야 허락한 그대로 한 번에 끝난다. 없으면 한 번만 명령을 적어 달라고 하고,
    그래도 없으면 '올리기' 로만 적는다(그때는 올리는 동안 막힌 동작을 다시 여쭐 수 있다)."""
    if not on(store, jid):
        return False
    import shipgate
    root = root_of(store, jid)
    to = shipgate.where(what, how)
    live = bool(shipgate.LIVE.search(what + " " + how))   # 운영 반영은 명령 말고도 '올리기 허락' 차례가 있어야 한다
    cmds = [m.strip().strip("`") for x in dict.fromkeys([int(jid)] + _pieces(store, root)) for m in SHIP_CMD.findall((store.job(x) or {}).get("result_text") or "")]
    sent = _rec(store, root).get("sent") or {}   # 방금 허락받아 한 올리기를 결과에 또 적은 것: 같은 것으로 카드를 다시 내지 않는다
    fresh = [c for c in cmds if fingerprint("Bash", {"command": c}, _work_dir()) not in sent.get("fp", [])]
    if (cmds and not fresh) or (not cmds and to in sent.get("to", [])):
        store.note(int(jid), "허락하신 올리기는 한 번 시켰어요: " + what)
        return True
    cmds = fresh
    said = [defer(store, jid, "Bash", {"command": c}, _work_dir(), title=to if to != "올리기" else what, line=what, out=True, blind=True) for c in cmds]
    with LOCK:
        rec = _rec(store, root)
        same = to != "올리기" and any(to == shipgate.where(x["title"], x["input"].get("command")) for x in rec.get("items") or [])
        if not live and (same or cmds and all(x == SAID for x in said)):
            rec.pop("ship", None)
            _save(store, root, rec)
            return True
        rec["ship"] = {"what": what, "how": how}
        ask, rec["told"] = not cmds and not rec.get("told"), True
        _save(store, root, rec)
    if ask and (store.job(root) or {}).get("status") == "done":
        _follow(store, worker, root, "%s 아직 허락받은 것은 없다. 앞 결과에 '올리기: %s' 라고 적었는데 어떤 명령으로 하는지가 없다. 아무것도 실행하거나 고치지 말고, 앞의 결과를 같은 형식으로 다시 적으면서 "
                "'올리기:' 줄 아래에 올리는 명령을 실행할 순서대로 한 줄에 하나씩 적는다.\n%s" % (MARK, what, SHIP_HOW), "올릴 명령 적기")
    return True


def _work_dir():
    import worker
    return worker.WORK_DIR


# ------------------------------------------------------------ 다 한 뒤: 카드 한 장
def _pieces(store, root):
    import landed
    return landed.pieces(store, store.job(root) or {"id": root})


def _rehold(store, jid):
    """이어 고치던 것을 그만둔 자리는 열린 채로 남는다. 고치던 것까지 담아 다시 넣기를 기다리게 한다."""
    if (store.job(jid) or {}).get("status") != "done":
        return
    with worksite._flock():
        rec = worksite.load(jid)
        left = [s for s in rec["sites"] if s.get("state") == "open" and s.get("code") == "last" and os.path.isdir(s.get("dir") or "")]
        for s in left:
            worksite._commit_site(s, jid, "그만둔 고침")
            s.update(state="held", why=worksite.HELD["last"], held_at=time.time())
        if left:
            worksite.save(rec)


def _sites(store, root, was=None):
    """원본에 넣기를 기다리는 자리들. 보여 준 뒤에 바뀌었는지 보려고 가지 끝을 함께 적는다. was: 그만둔 고침 앞의 가지 끝."""
    import landed
    out = []
    for jid in _pieces(store, root):
        _rehold(store, jid)
        for s in worksite.load(jid)["sites"]:
            if s.get("state") != "held" or s.get("code") != "last":
                continue
            o, br = s["origin"], s["branch"]
            base = s.get("base_branch") or s.get("base") or "HEAD"
            files = worksite._names(o, "diff", "--name-only", "%s...%s" % (base, br))
            out.append({"job": jid, "name": s["name"], "origin": o, "dir": s.get("dir") or "", "branch": br, "base": s.get("base_branch") or "",
                        "tip": worksite._out(o, "rev-parse", "--verify", "--quiet", "refs/heads/" + br) or "",
                        "files": files[:60], "n": len(files), "bad": landed._review_line(jid) if worksite.verify_state(jid, 0) is False else ""})
            if (was or {}).get(br, out[-1]["tip"]) != out[-1]["tip"]:
                out[-1]["bad"] = " · ".join(x for x in (out[-1]["bad"], "그만두신 고침이 섞여 있어요") if x)
    for n, s in enumerate(out):   # 다른 일의 고친 것을 이미 담은 가지: 그 일을 빼면 이것도 넣을 수 없다
        s["needs"] = ["m:%d:%s" % (b["job"], b["name"]) for m, b in enumerate(out) if m != n and b["origin"] == s["origin"] and b["tip"]
                      and (b["tip"] != s["tip"] or m < n) and worksite._inside(s["origin"], s["branch"], b["branch"])]
    return out


def _plop_fix(store, root):
    """plop 자기 코드를 고친 일의 사본이 승인을 기다리나."""
    import fixrelease
    return fixrelease.state(store, root).get("phase") == "review"


def pending(store, root):
    a = store.ask(int(_rec(store, root).get("card") or 0))
    return a if a and a["status"] == "pending" else None


def settle(store, worker, root):
    """일이 끝났을 때 부른다. 여쭐 것이 있으면 카드 한 장을 낸다. 이미 떠 있으면 그대로."""
    root = int(root)
    with LOCK:
        j = store.job(root) or {}
        if j.get("status") != "done" or pending(store, root):
            return None
        go = store.get(GO % root)
        if go:   # 자리에서 먼저 할 동작이 끝났다: 이어서 원본에 넣는다
            store.set(GO % root, None)
            store.set(OK % root, None)
            return _finish_apply(store, worker, root, go)
        if store.get(OK % root):
            store.set(OK % root, None)   # 허락받은 차례가 끝났다. 쓰지 않은 허락도 거둔다
        rec = _rec(store, root)
        for k in ("withdrawn", "back", "sent", "dim"):
            rec.pop(k, None)
        rec["sites"] = _sites(store, root, rec.pop("was", None))
        rec["fix"] = {"say": " ".join(str(j.get("summary") or "").split())[:120]} if _plop_fix(store, root) else None
        items = lastwords.rows(rec)
        if not items:
            _save(store, root, {})
            return None
        chose = ["%s '%s' 쪽으로 정했어요." % (x["q"], x["pick"]) for x in rec.get("chose") or []]
        hand = list(dict.fromkeys((rec.get("self") or []) + [m.group(1).strip()[:160] + " 에 로그인하기" for m in LOGIN_LINE.finditer(j.get("result_text") or "")]))
        c = lastwords.card(rec, items, chose, hand)
        aid = store.add_ask(KIND, c["ask"], c["detail"], (j.get("title") or "맡긴 일")[:40], job_id=root, blocking=False, timeout=0, tell=False,   # 알림에는 메일 글이나 명령을 싣지 않는다
                            why=TIP,
                            more={"say": c["say"], "line": c["line"], "whole": c["full"], "last": items, "chose": chose, "self": hand, "out": bool(rec.get("ship") or any(x["out"] for x in rec.get("items") or [])),
                                  "yes_label": c["yes"], "no_label": c["no"], "only": c["only"], "fold": c["label"]})
        import store as store_mod
        a = store.ask(aid)
        ex = store_mod.ask_extra(a, a["more"])
        store.notify("ask", a["title"], "'%s' 일에서 · %s" % (a["frm"], ex["say"]), ex)
        rec["card"] = aid
        _save(store, root, rec)
        if rec.get("fix"):   # 이 카드의 번호로만 합쳐진다(fixrelease.approve)
            import fixrelease
            store.set(fixrelease.KEY % root, dict(fixrelease.state(store, root), aid=aid, summary=j.get("summary")))
    store.note(root, "다 하고 마지막 확인을 여쭤봤어요.", quiet=True)
    return aid


def need_of(a, m):
    """내 차례 카드 모양(turncard 와 같은 꼴에 items·chose 를 더함)."""
    body = {"allow": True, "seen": True, **({"after": 5} if m.get("out") else {})}
    path = "/ask/%d" % a["id"]
    return {"kind": "ask", "form": "last", "text": a["title"], "note": m.get("line") or None, "line": m.get("line") or None, "detail": a["what"], "detail_label": m.get("fold") or "명령", "step": "마지막 확인",
            "items": m.get("last") or [], "chose": m.get("chose") or [], "self": [], "ref": "ask:%d" % a["id"], "job": a.get("job_id"),
            **({} if m.get("whole") else {"open": True}),   # 한 줄에 다 적지 못했으면 처음부터 펼친다
            **({"grave": True} if any(r.get("grave") for r in m.get("last") or []) else {}),
            "acts": [{"id": "apply", "label": m["yes_label"], "call": {"path": path, "body": body}},
                     {"id": "fix", "label": "고칠 곳 말하기", "write": True, "call": {"path": path, "body": {"text": ""}}},
                     *([{"id": "only", "label": "원본에만 넣기", "place": "more", "call": {"path": path, "body": {"allow": True, "seen": True, "only": True}}}] if m.get("only") else []),
                     {"id": "drop", "label": m["no_label"], "place": "more", "call": {"path": path, "body": {"allow": False}}}],
            "write": {"path": path, "body": {}, "key": "text", "hint": "고칠 곳 말하기"}}


# ------------------------------------------------------------ 답
def _close(store, aid, allow, note, status=None):
    _tl.mine = True
    try:
        return store.decide(int(aid), allow, note=note, status=status)
    finally:
        _tl.mine = False


def _command(x):
    return x.get("redo") or (x["input"].get("command") if x["tool"] == "Bash" else json.dumps(x["input"], ensure_ascii=False))


def _grant(store, root, items):
    """고른 동작만 한 번씩. 적어 둔 뒤 파일이 바뀌었으면 옛 지문이라 통하지 않고, 다시 마지막 카드로 간다."""
    until = time.time() + OK_FOR
    store.set(OK % root, {x["fp"]: {"until": until, "heads": heads(x["tool"], x["input"], x["cwd"]), "x": x} for x in items} or None)
    import shipgate
    rec = _rec(store, root)
    old = rec.get("sent") or {}
    to = {shipgate.where(x["title"], x["input"].get("command")) for x in items} - {"올리기"}
    rec["sent"] = {"fp": old.get("fp", []) + [x["fp"] for x in items], "to": sorted(to.union(old.get("to", [])))}
    _save(store, root, rec)


def _left_out(skipped):
    return "사용자가 뺀 것(하지 않는다): " + ", ".join(skipped) if skipped else ""


def _text(items, holds, skipped):
    out = ["%s 사용자가 마지막 카드에서 아래를 허락했다. 적힌 것만 한 번씩 하고, 다른 것은 바꾸지 않는다." % MARK]
    for n, x in enumerate(items, 1):
        out.append("%d. %s. 글자 하나 바꾸지 말고 그대로 한 번 한다(이미 됐으면 하지 않는다). 도구: %s\n%s" % (n, x["title"], x["tool"], str(_command(x))[:8000]))
    for x in holds:
        out.append("- 남겨 둔 단계 '%s' 는 '%s'(으)로 한다. %s" % (x["q"], x["pick"], x["does"]))
    if skipped:
        out.append(_left_out(skipped))
    out.append("끝나면 무엇이 됐는지 확인하고, 앞의 결과까지 합쳐 같은 형식(요약: / 파일:)으로 끝맺는다.")
    return "\n".join(out)


def _follow(store, worker, root, text, label):
    import turncard
    return turncard.follow(store, worker, store.job(root), text, label)


def apply(store, worker, aid, skip=(), old=False, only=False):
    """적용하기. → 화면에 보일 답. 할 수 없으면 ValueError.
    old: 목록을 그리지 않는 화면에서 왔다(skip 칸이 없다). 한 줄에 동작이 다 적히지 않았으면 원본에 넣기만 하고 나머지는 새 카드로 다시 여쭌다.
    only: '원본에만 넣기'. 뺄 것은 카드를 낼 때 서버가 정해 둔 것이라 함께 온 skip 은 보지 않는다."""
    with LOCK:
        a = store.ask(int(aid)) or {}
        root = int(a.get("job_id") or 0)
        rec = _rec(store, root)
        if a.get("status") != "pending" or rec.get("card") != a.get("id"):
            raise Closed("이미 답한 확인이에요.")
        if (store.job(root) or {}).get("status") != "done":
            raise ValueError("이 일을 지금 하고 있어요. 끝난 뒤에 다시 눌러 주세요.")
        items = lastwords.rows(rec)
        if items != (json.loads(a.get("more") or "{}") or {}).get("last"):   # 카드가 뜬 뒤에 적힌 것은 본 적이 없다: 새 카드로 다시 여쭌다
            _close(store, aid, False, "적힌 것이 바뀌어 새로 여쭸어요", status="expired")
            settle(store, worker, root)
            raise Closed("그사이 적힌 것이 바뀌어서 새로 여쭤봤어요. 다시 봐 주세요.")
        skip, later = {str(x) for x in skip or ()}, []
        if only:
            skip = set(json.loads(a["more"]).get("only") or ())
            if not skip:
                raise ValueError("원본에만 넣을 것이 없어요. 카드를 다시 열어 주세요.")
        elif old and not json.loads(a["more"]).get("whole"):
            later = [r["id"] for r in items if not r["id"].startswith("m:")]
            dirs = [s["dir"] for s in rec.get("sites") or [] if s["dir"]]
            if len(later) == len(items) or any(d in str(_command(x)) + str(x["cwd"]) for d in dirs for x in rec.get("items") or []):
                raise ValueError("이 화면에서는 내용을 다 볼 수 없어요. 웹의 plop 에서 카드를 펼쳐 보고 눌러 주세요.")
            skip = set(later)
        if skip - {r["id"] for r in items}:
            raise ValueError("카드에 없는 것을 뺐어요. 카드를 다시 열어 주세요.")
        skip |= {r["id"] for r in items if skip.intersection(r.get("needs") or ())}
        if skip == {r["id"] for r in items}:
            raise ValueError("적용할 것을 하나는 남겨 주세요.")
        keep = [r["id"] for r in items if r["id"] not in skip]
        yes = json.loads(a["more"])["yes_label"]
        _close(store, aid, True, yes + (" · %d개 뺌" % len(skip) if skip else ""))
        go = {"aid": int(aid), "yes": yes, "sites": [s for s in rec.get("sites") or [] if "m:%d:%s" % (s["job"], s["name"]) in keep], "fix": "fix" in keep,
              "ship": rec.get("ship") if "ship" in keep else None, "items": [x for x in rec.get("items") or [] if x["id"] in keep],
              "holds": [x for x in rec.get("holds") or [] if x["id"] in keep], "skipped": [r["text"] for r in items if r["id"] in skip and r["id"] not in later]}
        for s in rec.get("sites") or []:
            if s not in go["sites"]:
                _set_code(s["job"], "kept", s["name"])
        _save(store, root, dict({k: rec.get(k) for k in ("items", "holds", "ship", "chose", "self")} if later else {}, seq=rec.get("seq")))   # 번호는 이어 간다. 뒤에 적힌 것과 겹치지 않게
        dirs = [s["dir"] for s in go["sites"] if s["dir"]]
        first = [x for x in go["items"] if dirs and any(d in str(_command(x)) + str(x["cwd"]) for d in dirs)]
        if first:   # 넣고 나면 치워질 자리에서 하는 동작: 그것부터 하고 이어서 넣는다
            go["items"] = [x for x in go["items"] if x not in first]
            store.set(GO % root, go)
            _grant(store, root, first)
            _follow(store, worker, root, _text(first, [], go["skipped"]), yes)
            return "시작했어요"
        said = _finish_apply(store, worker, root, go)
        if later:
            settle(store, worker, root)
        return said


def _changed(store, sites):
    """카드에 보인 뒤에 달라진 자리의 이름들."""
    out = []
    for s in sites:
        tip = worksite._out(s["origin"], "rev-parse", "--verify", "--quiet", "refs/heads/" + s["branch"]) or ""
        dirty = os.path.isdir(s["dir"]) and worksite._out(s["dir"], "status", "--porcelain")
        if tip != s["tip"] or dirty:
            out.append(s["name"])
    return out


def _again(store, root, go):
    """못 넣었으니 올리기와 남은 동작은 다음 카드로 되돌려 놓는다."""
    rec = _rec(store, root)
    rec.update(items=(rec.get("items") or []) + go["items"], holds=(rec.get("holds") or []) + go["holds"], ship=go["ship"] or rec.get("ship"))
    _save(store, root, rec)


def _finish_apply(store, worker, root, go):
    """원본에 넣고, 올리기와 허락한 동작을 같은 대화에 이어서 시킨다."""
    import landed
    moved = _changed(store, go["sites"])
    if moved:
        _again(store, root, go)
        store.note(root, "%s 는 보여 드린 뒤에 바뀌어서 넣지 않았어요. 바뀐 것으로 다시 여쭤볼게요." % ", ".join(moved))
        for s in go["sites"]:   # 저장 안 한 바뀜까지 담아 다시 보여 준다
            worksite._commit_site(dict(s), s["job"], s["name"])
        settle(store, worker, root)
        return "바뀐 것이 있어 다시 여쭤볼게요"
    for jid in dict.fromkeys(s["job"] for s in go["sites"]):
        j = store.job(jid) or {}
        try:
            landed.both(store, worker, jid, j, only=[s["name"] for s in go["sites"] if s["job"] == jid])
            why = "" if (store.job(jid) or {}).get("status") == "done" else "겹친 곳을 풀고 있어요"
        except ValueError as e:
            why = str(e)
        if why:
            _again(store, root, go)
            store.note(root, "원본에 바로 넣지 못했어요: %s" % why)
            if (store.job(root) or {}).get("status") == "done" and (store.job(jid) or {}).get("status") == "done":
                _again_card(store, worker, root)
            return why
    if go["fix"]:
        import fixrelease
        if not fixrelease.approve(worker, root, go["aid"]):
            _again(store, root, go)
            return "바뀐 것이 있어 다시 확인하고 있어요"
    if not (go["ship"] or go["items"] or go["holds"]):
        store.changed()
        return "적용했어요"
    _grant(store, root, go["items"])
    text = _text(go["items"], go["holds"], go["skipped"]) if go["items"] or go["holds"] else _left_out(go["skipped"])
    if go["ship"]:
        text = _ship_ok(store, root, go["ship"], go["aid"]) + ("\n\n" + text if text else "")
    _follow(store, worker, root, text, go.get("yes") or "진행하기")
    return "시작했어요"


def _again_card(store, worker, root):
    """합칠 수 없는 자리는 landed 가 까닭과 단추를 보여 준다. 남은 동작이 있으면 카드를 다시 낸다."""
    if rows(_rec(store, root)):
        settle(store, worker, root)


def _ship_ok(store, root, sh, aid):
    import config
    import shipgate
    owner = "사용자"
    with oops.quiet():
        owner = config.owner_name() or owner
    store.set(shipgate.SHIP_HOLD % root, None)
    store.set(shipgate.SHIP_QUIET % root, None)
    store.set(shipgate.SHIP_OK % root, {"at": time.time(), "aid": aid, "what": sh["what"]})
    return shipgate.ship_text(owner, sh["what"], time.strftime("%H:%M"))


def _set_code(jid, code, name=None):
    with worksite._flock():
        rec = worksite.load(jid)
        for s in rec["sites"]:
            if s.get("code") == "last" and (name is None or s["name"] == name):
                s["code"] = code
        worksite.save(rec)


def discard(store, aid):
    """버리기. 원본은 그대로 두고 적어 둔 것을 모두 거둔다. 고친 가지는 남아 결과 카드에서 되살릴 수 있다."""
    with LOCK:
        a = store.ask(int(aid)) or {}
        root = int(a.get("job_id") or 0)
        if a.get("status") != "pending":
            raise Closed("이미 답한 확인이에요.")
        rec = _rec(store, root)
        _close(store, aid, False, "버리기")
        for jid in dict.fromkeys(s["job"] for s in rec.get("sites") or []):
            _set_code(jid, "kept")
            worksite.drop(jid)
        if rec.get("fix"):
            import fixrelease
            store.set(fixrelease.KEY % root, dict(fixrelease.state(store, root), phase="dropped"))
        clear(store, root)
    store.note(root, "버렸어요. 원본은 그대로이고, 적어 둔 동작은 하지 않았어요.", quiet=True)
    return "버렸어요. 원본은 그대로예요"


def clear(store, root):
    for k in (KEY, OK, GO):
        store.set(k % int(root), None)


def forget(store, root, note):
    """그만두거나 지운 일: 카드와 적어 둔 것을 모두 거둔다. 고친 가지는 남겨 둔다(결과 카드에서 원본에 넣을 수 있다)."""
    with LOCK:
        a = pending(store, root)
        if a:
            _close(store, a["id"], False, note, status="expired")
        clear(store, root)
        for jid in _pieces(store, root):
            if any(s.get("code") == "last" for s in worksite.load(jid)["sites"]):
                _set_code(jid, "kept")


def withdraw(store, root, note):
    """사용자가 고칠 곳을 말했거나 이어서 시켰다: 떠 있던 카드는 낡은 것이다. 적어 둔 동작은 거두고, 아직 필요하면 AI 가 다시 시도한다."""
    with LOCK:
        a = pending(store, root)
        if not a:
            return False
        rec = _rec(store, root)
        _close(store, a["id"], False, note, status="expired")
        _save(store, root, {"seq": rec.get("seq"), "back": dict({k: rec.get(k) for k in ("items", "holds", "ship", "chose", "self")},
                                                                was={s["branch"]: s["tip"] for s in rec.get("sites") or []}), "withdrawn": [x["title"] for x in rec.get("items") or []] + [x["q"] for x in rec.get("holds") or []]})
    return True


def unsay(store, root, back=True):
    """이어 시킨 것을 그만두거나 다른 말을 했다: 허락하고 아직 안 한 것과 거뒀던 것을 도로 적어 둔다. 허락은 없어지고, 끝난 뒤 새 카드로 다시 여쭌다."""
    with LOCK:
        rec, go = _rec(store, root), store.get(GO % root) or {}
        left = [v["x"] for v in (store.get(OK % root) or {}).values() if v.get("x")]
        old = (rec.pop("back", None) if back else None) or {}
        if not (go or left or old):
            return
        rec.pop("withdrawn", None)
        for k, key in (("items", "fp"), ("holds", "q"), ("chose", "q")):
            seen = {}
            for x in (rec.get(k) or []) + (left if k == "items" else []) + (go.get(k) or []) + (old.get(k) or []):
                seen.setdefault(x[key], x)
            rec[k] = list(seen.values())
        rec.update(ship=rec.get("ship") or go.get("ship") or old.get("ship"), self=list(dict.fromkeys((rec.get("self") or []) + (old.get("self") or []))), was=old.get("was"))
        store.set(GO % root, None)
        store.set(OK % root, None)
        _save(store, root, rec)


# ------------------------------------------------------------ 붙이기
def hold_why(store, jid):
    return (worksite.HELD["last"], "last") if on(store, jid) else None


def save_point(j, title):
    """단계가 끝날 때: 자리에서 고친 것을 그 일의 가지에 저장한다. 완주는 제 판을 스스로 담아 두고 거기서 되돌리고 이어 하니 그것을 쓴다."""
    import finish
    if finish.on(j):
        return
    jid = j["id"]
    for s in worksite.open_sites(jid):
        if not os.path.exists(os.path.join(s["dir"], ".git")) or worksite._mid(s["dir"]):
            continue
        lock = worksite._out(s["dir"], "rev-parse", "--git-path", "index.lock")
        if lock and os.path.exists(os.path.join(s["dir"], lock)):
            continue   # AI 가 git 을 쓰는 중이다. 다음 단계에서 저장한다
        worksite._commit_site(s, jid, "중간 저장: " + title)


def install(srv):
    import flow
    import worker as worker_mod
    global CHECKING
    store, worker, Bad = srv.STORE, srv.WORKER, srv.Bad
    CHECKING = worker.checking

    raw_hold = worksite.HOLD
    worksite.HOLD = lambda jid: (raw_hold(jid) if raw_hold else None) or hold_why(store, jid)

    # 1. 일이 끝나면 카드 한 장. 나눠 시킨 일은 큰 일이 다 끝났을 때
    def run_one(raw, jid, *a, **k):
        j0 = store.job(jid) or {}
        root = root_of(store, jid, j0)
        _tl.job = j0
        if j0.get("parent") and on(store, jid, j0):   # 앞서 나눠 한 일이 아직 원본에 없으니 그 위에서 시작한다
            with oops.quiet():
                worksite.stack(jid, [x for x in _pieces(store, root) if x not in (jid, root)])
        try:
            out = raw(jid, *a, **k)
        finally:
            _tl.job = None
        if out not in ("next", "next_model") and not j0.get("parent"):
            with oops.quiet():
                settle(store, worker, jid)
        return out
    hooks.around(worker, "_run_one", run_one, by="lastask")

    raw_step = worker._project_step

    def project_step(pid):
        out = raw_step(pid)
        with oops.quiet():
            settle(store, worker, pid)
        return out
    worker._project_step = project_step

    raw_worker_cancel = worker.cancel

    def cancel(jid):
        if (store.job(jid) or {}).get("status") in ("planning", "queued", "running"):
            with oops.quiet():   # 그만두라고 했으니 앞서 받은 허락으로 더 하지 않는다
                unsay(store, root_of(store, jid))
        out = raw_worker_cancel(jid)
        with oops.quiet():   # 이어 시키던 것만 그만뒀으면 앞 결과의 확인은 아직 남아 있다
            settle(store, worker, root_of(store, jid))
        return out
    worker.cancel = cancel

    # 2. 지시문: 앞서 거둔 동작
    def read_prompt(base, name):
        j = getattr(_tl, "job", None)
        gone = _rec(store, root_of(store, j["id"], j)).get("withdrawn") if name == "work.md" and j else None
        if gone:
            base += ("\n\n[거둔 동작] 앞서 적어 두었던 이 동작들은 사용자가 고칠 곳을 말해서 거뒀다: %s. "
                     "고친 뒤에도 필요하면 같은 방법으로 한 번 다시 시도해 둔다(하지 않고 다시 적어 둔다)." % ", ".join(gone[:12]))
        return base
    hooks.post(worker_mod, "read_prompt", read_prompt, by="lastask")

    # 3. 결과에 "이렇게 정했어요"
    def finish_job(jid, summary, path, result_text=None, *a, **k):
        rec = _rec(store, root_of(store, jid))
        more = ""
        for head, rows_ in (("이렇게 정했어요", ["- %s '%s'" % (x["q"], x["pick"]) for x in rec.get("chose") or []]),
                            ("직접 해 주셔야 하는 것", ["- " + x for x in rec.get("self") or []])):
            if rows_ and head not in (result_text or ""):
                more += "\n\n%s\n%s" % (head, "\n".join(rows_))
        if more and result_text:
            return {"result_text": result_text.rstrip() + more}
    hooks.pre(store, "finish_job", finish_job, by="lastask")

    # 4. 단계가 끝날 때마다 저장, 이어서 말하면 떠 있던 카드는 거둔다
    raw_update, steps = store.update_job, {}

    def update_job(jid, quiet=False, **f):
        out = raw_update(jid, quiet=quiet, **f)
        with oops.quiet():
            if isinstance(f.get("plan"), list):
                n = sum(1 for p in f["plan"] if isinstance(p, dict) and p.get("s") == "d")
                was, steps[int(jid)] = steps.get(int(jid), n), n
                if n > was and on(store, jid):
                    name = next((str(p.get("t") or "") for p in reversed(f["plan"]) if isinstance(p, dict) and p.get("s") == "d"), "")
                    save_point(store.job(int(jid)), name[:60])
            fu = str(f.get("followup") or "").lstrip()
            if fu and not fu.startswith((MARK, "[올리기 허락]")):
                unsay(store, root_of(store, jid), back=False)
                withdraw(store, root_of(store, jid), "이어서 말씀하신 것을 먼저 해요")
        return out
    store.update_job = update_job

    # 5. 카드는 일이 끝난 뒤에 답한다: 일꾼이 거두지 않게 하고, 그만두거나 지우면 적어 둔 것까지 거둔다
    raw_cancel, keep = store.cancel_asks_of, threading.local()

    def cancel_asks_of(jid):
        j = store.job(jid) or {}
        root = root_of(store, jid, j)
        if j.get("status") in ("done", "failed", "running", "queued", "planning") or j.get("summary") or j.get("path"):   # 앞 결과가 있으면 이어 하기만 그만둔 것이라 곧 '끝남'으로 돌아간다(carryon)
            keep.on = True
            try:
                return raw_cancel(jid)
            finally:
                keep.on = False
        if root == int(jid) and (on(store, root, j) or _rec(store, root)):
            forget(store, root, "일을 그만둬서 내렸어요")
        return raw_cancel(jid)
    store.cancel_asks_of = cancel_asks_of

    import trash
    raw_delete, raw_purge = trash.delete_thread, trash._purge_thread_rows

    def gone(tid):
        for j in trash._jobs_of(store, tid, active_only=False):
            if on(store, j["id"]) or _rec(store, j["id"]):
                forget(store, j["id"], "일을 지워서 내렸어요")

    def delete_thread(st, w, tid, *a, **k):
        out = raw_delete(st, w, tid, *a, **k)
        with oops.quiet():
            gone(tid)
        return out
    trash.delete_thread = delete_thread

    def purge_rows(st, tid):
        with oops.quiet():
            gone(tid)
        return raw_purge(st, tid)
    trash._purge_thread_rows = purge_rows

    raw_decide = store.decide

    def decide(aid, allow, note=None, status=None):
        a = store.ask(aid) or {}
        if a.get("kind") != KIND or getattr(_tl, "mine", False):
            return raw_decide(aid, allow, note=note, status=status)
        if status == "expired" or getattr(keep, "on", False) or str(note or "").startswith("모두 "):   # 한꺼번에 답하기에는 들지 않는다
            return False
        try:
            if allow:   # 잠금 화면이나 메신저의 단추: 무엇을 하는지 다 보이지 않으니 카드를 열어서 답한다
                return False
            discard(store, aid)
            return True
        except ValueError:
            return False
    store.decide = decide

    # 6. 내 차례 카드
    raw_need = flow._need

    def _need(st, jobs, fam):
        n = raw_need(st, jobs, fam)
        if n and n.get("kind") in ("ask", "pick"):
            return n
        with oops.quiet():
            for jid in list(fam or []) or [j["id"] for j in jobs or []]:
                a = pending(st, jid)
                if a:
                    return need_of(a, flow._more(a))
        return n
    flow._need = _need

    # 7. 답하는 주소
    def wrap(orig):
        def r_ask(h, qs, aid):
            if (store.ask(int(aid)) or {}).get("kind") != KIND:
                return orig(h, qs, aid)
            d = h.body()
            words, skip = d.get("text"), d.get("skip") or []
            if not isinstance(skip, list) or len(skip) > 200:
                raise Bad(400, "skip 은 뺄 것의 목록이에요.")
            try:
                if isinstance(words, str) and words.strip():
                    a = store.ask(int(aid))
                    root = int(a["job_id"])
                    if a["status"] != "pending" or (store.job(root) or {}).get("status") != "done":
                        raise Closed("이미 답한 확인이에요.")
                    if not _follow(store, worker, root, words.strip()[:20000], "고칠 곳"):
                        raise ValueError("이 일을 지금 하고 있어요. 끝난 뒤에 다시 말해 주세요.")
                    return {"ok": True, "say": "이어서 고치고 있어요"}
                if isinstance(words, str) and "allow" not in d:   # 옛 화면이 '고칠 곳 말하기' 를 그냥 단추로 눌렀다
                    raise ValueError("고칠 곳을 적어 주세요.")
                if not isinstance(d.get("allow"), bool):
                    raise Bad(400, "allow 나 text 가 필요해요.")
                if d["allow"] and d.get("seen") is not True:   # 적힌 것이 다 보이는 카드에서만 온다(need_of)
                    raise ValueError("카드를 열어 적힌 것을 보고 눌러 주세요.")
                return {"ok": True, "say": apply(store, worker, aid, skip, old="skip" not in d, only=d.get("only") is True) if d["allow"] else discard(store, aid)}
            except Closed as e:
                raise Bad(409, str(e))
            except ValueError as e:   # 카드는 그대로 두고 까닭만 보인다
                return {"ok": False, "say": str(e)}
        return r_ask
    for i, r in enumerate(srv.ROUTES):
        if r[0] == r"/ask/(\d+)" and r[1] == "POST":
            srv.ROUTES[i] = (r[0], r[1], wrap(r[2]))

    # 8. 카드를 내기 전에 꺼졌던 일
    import landed
    roots = {int(r["k"].split(":")[1]) for r in store.q("SELECT k FROM kv WHERE (k LIKE 'lastask:%' OR k LIKE 'lastask_go:%') AND v!='null'")}
    with oops.quiet():
        roots |= {root_of(store, x) for x in landed.held_jobs()}
    for root in roots:
        with oops.quiet():
            settle(store, worker, root)
