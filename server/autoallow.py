# -*- coding: utf-8 -*-
"""허락 카드 없이 통과시켜도 되는 터미널 명령을 가려낸다. 조금이라도 애매하면 False(카드로 묻기).

통과시키는 것 (사용자 결정 2026-11-26):
  1) 아무것도 바꾸지 않는 명령: 목록 보기, 파일 읽기, 찾기 등. 대상은 ~/Work 안(실제 위치 기준)만.
  2) _AI작업실 안에서 파일을 만들고 옮기는 명령: mkdir, touch, cp, mv, 그리고 > 로 쓰기.
언제나 카드로 묻는 것: 비밀 파일 이름이 보이는 명령, 운영 서버 폴더, ~/Work 밖, 변수·명령 치환이 섞인 명령.
지우기(rm)와 sudo 는 여기까지 오지 않고 settings.json 의 금지 규칙에서 막힌다.

수준은 data/auto-allow.txt 한 줄로 바꾼다: off(모두 묻기) / read(1만) / workshop(1과 2, 기본).
"""
from __future__ import annotations
import os, re, shlex

import config

LIST_CMDS = {"ls", "pwd", "date", "echo", "printf", "stat", "file", "du", "df", "basename", "dirname", "realpath",
             "which", "true", "test", "[", "cd", "tree", "wc", "find", "whoami", "uname"}
CONTENT_CMDS = {"cat", "head", "tail", "grep", "egrep", "fgrep", "sort", "uniq", "cut", "tr", "diff", "cmp", "md5", "shasum", "nl"}
WRITE_CMDS = {"mkdir", "touch", "cp", "mv"}
NO_PATH_ARGS = {"echo", "printf", "date", "pwd", "true", "whoami", "uname", "which", "tr"}
SECRET = re.compile(r"\.env|secret|credential|telegram\.json|\.key\b|\.pem\b|oauth|token|id_rsa|id_ed25519|\.ssh|keychain|password|passwd|\.netrc|\.aws|\.gnupg|\.cloudflared|\.gemini", re.I)
FIND_BAD = {"-delete", "-exec", "-execdir", "-ok", "-okdir", "-fls", "-fprint", "-fprint0", "-fprintf"}
OPS = {"&&", "||", ";", "|"}


def _inside(path, root):
    path, root = os.path.realpath(path), os.path.realpath(root)
    return path == root or path.startswith(root + os.sep)


def _resolve(arg, cwd):
    return os.path.normpath(os.path.join(cwd, os.path.expanduser(arg)))


def level(data_dir):
    if config.broken():  # 설정 파일이 깨져 있으면 금지 폴더를 알 수 없으니 모두 묻는다
        return "off"
    try:
        with open(os.path.join(data_dir, "auto-allow.txt"), encoding="utf-8") as f:
            v = f.read().strip().lower()
            return v if v in ("off", "read", "workshop") else "workshop"
    except OSError:
        return "workshop"


READ_MORE = {"sw_vers", "id", "hostname", "env", "printenv", "ps", "pgrep", "lsof", "mdls", "mdfind", "xxd", "strings", "jq", "sed"}


def readonly(command):
    """아무것도 바꾸지 않는 명령인가 (어디를 읽는지는 따지지 않는다). 허락을 기억할 때 "읽기만 하는 명령" 한 종류로 묶는 데 쓴다.
    조금이라도 애매하면 False. 비밀 파일 이름이나 금지 폴더가 보이면 False."""
    if not isinstance(command, str) or not command.strip() or len(command) > 4000:
        return False
    if re.search(r"[$`]|<<|\beval\b|\bexec\b|\bsource\b", command) or SECRET.search(command):
        return False
    if any(b and str(b) in command for b in config.get().get("blocked_dirs") or []):
        return False
    try:
        lex = shlex.shlex(command.replace("\n", " ; "), posix=True, punctuation_chars=True)
        lex.whitespace_split = True
        tokens = list(lex)
    except ValueError:
        return False
    seg, segs = [], []
    for t in tokens:
        if t in OPS:
            segs.append(seg)
            seg = []
        elif t and all(c in "();<>|&" for c in t) and t not in (">", ">>", "<"):
            return False
        else:
            seg.append(t)
    segs.append(seg)
    seen = False
    for seg in segs:
        words, i = [], 0
        while i < len(seg):
            t = seg[i]
            if t in (">", ">>"):
                if i + 1 >= len(seg) or seg[i + 1] != "/dev/null":
                    return False  # 파일로 쓰는 것은 읽기가 아니다
                if words and words[-1] in ("1", "2"):
                    words.pop()
                i += 2
                continue
            if t == "<":
                i += 2
                continue
            words.append(t)
            i += 1
        if not words:
            continue
        cmd, args = os.path.basename(words[0]), words[1:]
        if "=" in words[0]:
            return False
        if cmd not in LIST_CMDS and cmd not in CONTENT_CMDS and cmd not in READ_MORE:
            return False
        if cmd == "find" and any(a in FIND_BAD for a in args):
            return False
        if cmd == "sed" and not (len(args) >= 2 and args[0] == "-n" and re.match(r"^\d+(,\d+)?p$", args[1])):
            return False  # sed 는 줄 범위 보기(sed -n 1,20p)만
        if cmd in ("env", "printenv") and args:
            return False  # env 뒤에 명령을 붙여 실행할 수 있다
        if cmd == "sort" and any(a in ("-o", "--output") or a.startswith("--output=") or a.startswith("-o") for a in args):
            return False
        seen = True
    return seen


def check(command, work_dir, lvl="workshop"):
    """통과시켜도 되면 True."""
    if lvl == "off" or not isinstance(command, str) or not command.strip() or len(command) > 2000:
        return False
    if re.search(r"[$`\\]|<<|\beval\b|\bexec\b|\bsource\b", command) or SECRET.search(command):
        return False
    if any(b and str(b) in command for b in config.get().get("blocked_dirs") or []):
        return False
    try:
        lex = shlex.shlex(command.replace("\n", " ; "), posix=True, punctuation_chars=True)
        lex.whitespace_split = True
        tokens = list(lex)
    except ValueError:
        return False
    work_dir = os.path.realpath(work_dir)
    shop = os.path.join(work_dir, config.workshop())
    cwd = work_dir
    seg, segs = [], []
    for t in tokens:
        if t in OPS:
            segs.append(seg)
            seg = []
        elif t and all(c in "();<>|&" for c in t) and t not in (">", ">>", "<"):
            return False  # 괄호, 백그라운드(&), 그 밖의 연산자
        else:
            seg.append(t)
    segs.append(seg)
    for seg in segs:
        if not seg:
            continue
        # 방향 바꾸기(> 파일)를 떼어 낸다
        words, i = [], 0
        while i < len(seg):
            t = seg[i]
            if t in (">", ">>", "<"):
                if i + 1 >= len(seg):
                    return False
                target = seg[i + 1]
                if words and words[-1] in ("1", "2") and t != "<":
                    words.pop()  # 2> 의 숫자
                if t == "<":
                    p = _resolve(target, cwd)
                    if not (_inside(p, work_dir) and os.path.isfile(p)):
                        return False
                elif target != "/dev/null":
                    if lvl != "workshop" or not _inside(_resolve(target, cwd), shop):
                        return False
                i += 2
                continue
            words.append(t)
            i += 1
        if not words:
            continue
        cmd, args = words[0], words[1:]
        if "=" in cmd or "/" in cmd:
            return False
        paths = [a for a in args if not a.startswith("-")]
        if cmd == "cd":
            if len(paths) != 1:
                return False
            cwd = _resolve(paths[0], cwd)
            if not _inside(cwd, work_dir):
                return False
        elif cmd in WRITE_CMDS:
            if lvl != "workshop" or not paths:
                return False
            if any(a.startswith("-") and a not in ("-p", "-n", "-v", "-r", "-R", "-a", "-pv", "-np") for a in args):
                return False
            if not all(_inside(_resolve(p, cwd), shop) for p in paths):
                return False
        elif cmd in LIST_CMDS:
            if cmd == "find" and any(a in FIND_BAD for a in args):
                return False
            if cmd not in NO_PATH_ARGS:
                for p in paths:
                    if cmd in ("find", "test", "[") and not ("/" in p or os.path.exists(_resolve(p, cwd))):
                        continue  # find 의 이름 패턴, test 의 비교값
                    if not _inside(_resolve(p.rstrip("*?").rstrip("/") or ".", cwd) if any(c in p for c in "*?") else _resolve(p, cwd), work_dir):
                        return False
        elif cmd in CONTENT_CMDS:
            if any(re.match(r"^-[a-zA-Z]*[rR]", a) or a in ("--recursive", "-d", "--directories") for a in args):
                return False
            paths = [a for n, a in enumerate(args) if not a.startswith("-")
                     and not (a.isdigit() and n > 0 and re.match(r"^-[a-zA-Z]$", args[n - 1]))]  # head -c 5000 의 숫자는 파일이 아니다
            files = paths[1:] if cmd in ("grep", "egrep", "fgrep") else paths
            for p in files:
                full = _resolve(p, cwd)
                if any(c in p for c in "*?[") or not os.path.isfile(full) or not _inside(full, work_dir):
                    return False
        else:
            return False
    return True
