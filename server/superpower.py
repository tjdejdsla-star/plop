# -*- coding: utf-8 -*-
"""Automatic routine actions, with a per-job log and best-effort backup.
See super_check for important actions, and lastask for asking about them once at the end.
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import once
import json
import os
import re
import shlex
import shutil
import time
import config, permmode, super_check

HOME = os.path.expanduser("~")

KEEPS = ["원본 삭제·인증 정보", "운영 서버·보안 설정 변경", "결제·외부 전송", "Mac 접근 권한"]
NOTE = "Super"
WHY = {"sandbox": "샌드박스 밖에서 실행", "line": "안전선 넘기", "block": "금지로 둔 동작", "ask": "묻지 않고 바로", "ultra": "Auto 였으면 막혔을 것"}
LABEL = "Super"
DESC = "하는 동안 묻지 않고 끝까지 해요. 원본에 넣기, 원본 삭제, 외부 전송은 다 한 뒤 한 번에 여쭤봐요."
WARN = "다른 폴더의 파일도 수정하고 프로그램을 실행할 수 있어요. 모든 변경을 되돌릴 수 있는 건 아니에요."
MAX_LINES = 400   # 한 일에 남길 줄의 끝 (같은 곳은 한 줄로 묶어 보인다)


@oops.give(False)
def on(c=None, job=None):
    """슈퍼모드(옛 슈퍼권한·울트라)가 켜져 있나. job 을 주면 그 일의 단계로 본다. 환경 변수 PLOP_SUPER=0 이면 늘 꺼짐. (perm-1210 permmode)"""
    return permmode.ultra(job, c)


def covers(cat, tool_name="", tool_input=None, cwd=None):
    return super_check.check(cat, tool_name, tool_input, cwd)[0] == "allow"


def _data(data_dir=None):
    if data_dir:
        return data_dir
    try:
        return config.DATA
    except Exception:
        return os.environ.get("PLOP_DATA") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")


def _file(jid, data_dir=None):
    return os.path.join(_data(data_dir), "super", "%d.jsonl" % int(jid))


def _short(p):
    p = str(p or "")
    return ("~" + p[len(HOME):]) if HOME and p.startswith(HOME + "/") else p


_WRITE_TO = re.compile(r"(?:\d*>>?|&>>?)\s*([^\s;|&<>]+)")
_FILE_CMDS = ("cp", "mv", "touch", "tee", "mkdir", "ln", "rsync", "install", "ditto", "patch", "sed", "perl", "chmod", "unzip", "tar")


def places(tool_name, tool_input):
    """이 동작이 닿는 곳 (보여 줄 경로 목록). 모르면 []."""
    ti = tool_input if isinstance(tool_input, dict) else {}
    p = ti.get("file_path") or ti.get("notebook_path") or ti.get("path")
    if p and tool_name != "Bash":
        return [_short(os.path.expanduser(str(p)))]
    cmd = str(ti.get("command") or "")
    if not cmd:
        return []
    out = []
    for m in _WRITE_TO.finditer(cmd):
        t = m.group(1).strip("'\"")
        if t.startswith("&") or t == "/dev/null":
            continue
        out.append(t)
    try:
        words = shlex.split(cmd, posix=True)
    except ValueError:
        words = cmd.split()
    for i, w in enumerate(words):
        b = os.path.basename(w)
        if b in _FILE_CMDS or b in ("python3", "python", "bash", "sh", "node", "swift", "xcodebuild"):
            for x in words[i + 1:i + 8]:
                if x in ("|", "&&", ";", "||"):
                    break
                if x.startswith(("/", "~/", "./", "../")) and not x.startswith("-"):
                    out.append(x)
    seen = []
    for x in out:
        x = _short(os.path.expanduser(x))
        if x and x not in seen:
            seen.append(x)
    return seen[:6]


def note(jid, tool_name, tool_input, cat, reason, data_dir=None, label="", cwd=None):
    """슈퍼권한이 풀어 준 동작 한 줄을 남긴다. reason: sandbox | line | block | ask"""
    if not jid:
        return
    ti = tool_input if isinstance(tool_input, dict) else {}
    row = {"at": round(time.time(), 1), "tool": str(tool_name or "")[:60], "cat": str(cat or ""), "label": str(label or "")[:40],
           "why": reason if reason in WHY else "ask", "places": places(tool_name, ti)}
    with oops.quiet():   # perm-1210 고치거나 지우기 전 사본 (막지는 않고 남기기만)
        saved = backup(jid, tool_name, ti, data_dir=data_dir, cwd=cwd)
        if saved:
            row["saved"] = saved
    cmd = ti.get("command")
    if cmd:
        row["command"] = " ".join(str(cmd).split())[:240]
    f = _file(jid, data_dir)
    with suppress(OSError):
        os.makedirs(os.path.dirname(f), exist_ok=True)
        with suppress(OSError):
            with open(f, encoding="utf-8") as fh:
                if sum(1 for _ in fh) >= MAX_LINES:
                    return
        with open(f, "a", encoding="utf-8") as fh:
            fh.write(json.dumps(row, ensure_ascii=False) + "\n")


@oops.give(0, OSError, ValueError, TypeError)
def used(jid, data_dir=None):
    """이 일이 슈퍼권한을 쓴 횟수 (끝난 일 목록에 붙일 가벼운 표시). 안 썼으면 0."""
    f = _file(jid, data_dir)
    st = os.stat(f)   # fast5-1223 파일이 그대로면 다시 열어 세지 않는다
    return _USED((f, st.st_mtime_ns, st.st_size), lambda: _count(f))


def _count(f):
    with open(f, encoding="utf-8") as fh:
        return sum(1 for line in fh if line.strip())


_USED = once.Once(400)


def summary(jids, data_dir=None):
    """끝난 일 화면에 보일 것. 여러 일(큰 일과 딸린 미션)을 한데 모은다. 안 썼으면 None.
    → {"count", "line", "places": [{"where", "why", "n", "tool", "label"}]}"""
    rows = []
    for jid in jids if isinstance(jids, (list, tuple)) else [jids]:
        try:
            with open(_file(jid, data_dir), encoding="utf-8") as fh:
                for line in fh:
                    try:
                        r = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(r, dict):
                        rows.append(r)
        except (OSError, TypeError, ValueError):
            continue
    if not rows:
        return None
    groups = {}
    order = []
    for r in rows:
        ps = r.get("places") or []
        where = ps[0] if ps else (r.get("command") or r.get("tool") or "")[:120]
        why = r.get("why") if r.get("why") in WHY else "ask"
        key = (where, why)
        if key not in groups:
            groups[key] = {"where": where, "why": WHY[why], "n": 0, "tool": r.get("tool") or "", "label": r.get("label") or ""}
            if len(ps) > 1:
                groups[key]["more"] = ps[1:4]
            order.append(key)
        groups[key]["n"] += 1
    items = [groups[k] for k in order]
    return {"count": len(rows), "line": "Super 로 %d번 지나갔어요 · %d곳" % (len(rows), len(items)), "places": items[:30],
            "cut": max(0, len(items) - 30), "saved": sum(len(r.get("saved") or []) for r in rows),
            "backup": "data/super/backup/<일 번호>"}


BACKUP_MAX = 300 * 1024 * 1024   # 한 번에 남길 사본 크기의 끝. 넘으면 기록만
_RM = {"rm", "rmdir", "unlink", "shred", "srm", "truncate", "mv"}


def _targets(tool_name, ti):
    p = ti.get("file_path") or ti.get("notebook_path")
    if p and tool_name in ("Edit", "MultiEdit", "Write", "NotebookEdit"):
        return [os.path.expanduser(str(p))]
    cmd = str(ti.get("command") or "")
    if not cmd:
        return []
    out = [m.group(1).strip("'\"") for m in _WRITE_TO.finditer(cmd) if not m.group(0).startswith("&")]
    try:   # newapp-1217 '...'; ls 폴더 처럼 붙은 ; 도 끊는다 (안 끊으면 뒤 명령의 폴더까지 통째로 복사했음)
        lex = shlex.shlex(cmd, posix=True, punctuation_chars=";|&")
        lex.whitespace_split, lex.commenters = True, ""
        words = list(lex)
    except ValueError:
        words = cmd.split()
    for i, w in enumerate(words):
        b = os.path.basename(w)
        if b in _RM or b == "sed" or b == "perl":
            args, opts = [], []
            for x in words[i + 1:]:
                if x and not x.strip(";|&"):
                    break
                (opts if x.startswith("-") else args).append(x)
            if b in ("sed", "perl") and not any(re.match(r"-[a-zA-Z]*i|--in-place", o) for o in opts):
                continue   # 읽기만 하는 sed·perl
            out += args[:-1] if b == "mv" else args   # mv 는 옮길 것들(마지막은 갈 곳)
    return [os.path.expanduser(x) for x in out if x and x != "/dev/null"][:12]


def rubs(tool_name, ti, cwd=None):
    """지우는 명령이고, 임시 자리 밖에 지금 있는 것을 지우는가(그러면 묻지 않더라도 지우기 전 사본을 남긴다)"""
    cmd = str((ti if isinstance(ti, dict) else {}).get("command") or "")
    if tool_name != "Bash" or not re.search(r"\b(?:rm|rmdir|unlink|shred|srm)\b", cmd):
        return False
    here = [os.path.realpath(os.path.join(cwd or "/", p)) for p in _targets(tool_name, ti) if os.path.isabs(p) or cwd]
    return any(os.path.exists(p) and not re.match(r"/private/(?:tmp|var/tmp|var/folders)/", p) for p in here)


def _size(p):
    if os.path.isfile(p):
        return os.path.getsize(p)
    n = 0
    for root, _, files in os.walk(p):
        for f in files:
            with suppress(OSError):
                n += os.path.getsize(os.path.join(root, f))
            if n > BACKUP_MAX:
                return n
    return n


def backup(jid, tool_name, tool_input, data_dir=None, cwd=None):
    """슈퍼모드로 지나가는 고치기·지우기 앞에, 닿는 파일·폴더를 data/super/backup/<일>/<시각>/<원래 경로> 로 복사한다. → 남긴 경로 목록"""
    ti = tool_input if isinstance(tool_input, dict) else {}
    saved = []
    stamp = time.strftime("%m%d-%H%M%S")
    for p in _targets(tool_name, ti):
        # A relative path belongs to the agent's working directory. Never
        # back up an unrelated file with that name in the running server.
        if not os.path.isabs(p):
            if not isinstance(cwd, str) or not os.path.isabs(cwd):
                continue
            p = os.path.join(cwd, p)
        p = os.path.realpath(p)
        if not os.path.exists(p) or p in ("/", HOME) or _size(p) > BACKUP_MAX:
            continue
        root = os.path.realpath(os.path.join(_data(data_dir), "super", "backup"))
        dst = os.path.join(root, str(int(jid)), stamp, p.lstrip("/"))
        try:
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            if os.path.isdir(p):
                shutil.copytree(p, dst, symlinks=True, dirs_exist_ok=True,   # 사본 자리를 품은 폴더면 사본이 사본을 끝없이 품는다
                                ignore=lambda d, names: [n for n in names if os.path.realpath(os.path.join(d, n)) == root])
            else:
                shutil.copy2(p, dst)
            saved.append(_short(p))
        except (OSError, shutil.Error):
            continue
    return saved


def job_note(job=None):
    """고치기 일 지시문에 덧붙일 말 (켜져 있을 때만)."""
    if not on(job=job):
        return ""
    return ("\n[Super] 사용자에게 묻지 않고 끝까지 한다. 파일 편집·화면 확인·빌드·테스트·일반 설치는 바로 한다. "
            "원본 삭제, 결제, 외부 전송, 인증 정보 접근, 운영 환경과 보안 설정 변경이 꼭 필요하면 그냥 한 번 시도한다. "
            "plop 이 실행하지 않고 적어 두었다가, 일이 다 끝난 뒤 고친 것을 원본에 넣을지와 함께 사용자에게 한 번에 여쭌다. "
            "막힌 동작은 돌아가지 말고 바로 앞까지 준비한 뒤 나머지를 끝까지 한다. 적어 둔 동작은 '못 한 것'이나 '내가 할 일'에 적지 않는다. "
            "올리기(git push 등)도 그 명령을 한 번 시도해 둔다. 원본에 넣은 뒤 그대로 실행되니, 각자 자리가 아니라 원본 폴더로 cd 하는 명령으로 적는다. 올리는 방법이 다른 안내와 다르면 이 안내를 따른다. "
            "그런 명령은 `cd /절대/경로 && ` 로 시작해 어느 폴더에서 하는지 보이게 한다. Mac 접근 권한은 사용자가 직접 켠다.")
