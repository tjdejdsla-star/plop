# -*- coding: utf-8 -*-
"""허락 설정 (v1.8): 허락이 필요한 동작을 "종류"로 나누고, 종류마다 어떻게 할지 정한다.

네 가지 방식
  allow     항상 허용 (묻지 않음. 일의 기록에는 남김)
  remember  처음 한 번만 묻기 (허락하면 같은 것은 다음부터 묻지 않음)
  ask       매번 묻기
  block     금지 (묻지 않고 거절)

설정 파일(data/config.json)의 "permissions": {"종류": "방식"} 으로 바꾼다. 적지 않은 종류는 아래 기본값.
기본값은 처음 쓰는 사람도 안심할 수 있는 쪽이다: 읽기와 작업실 안의 일은 조용히, 고치기·명령은 처음 한 번만,
설치·Mac 설정·운영 서버·비밀 파일은 매번, 지우기는 금지(대신 정리대기로 옮김).
"""
from __future__ import annotations
from contextlib import suppress
import oops  # c1-1210
import glob, hashlib, itertools, os, re, subprocess, threading, time

import config
import devkit
import i18n
import autoallow, connectors, oldnames, permmode, remember, super_check

MODES = ("allow", "remember", "ask", "block")
ALL = list(MODES)

# (이름, 화면에 보일 말, 설명, 기본, 고를 수 있는 방식)
CATS = [
    ("read_out", "작업 폴더 밖 읽기", "작업 폴더 밖의 파일을 읽거나 목록을 봐요. 아무것도 바꾸지 않아요.", "remember", ALL),
    ("write_shop", "작업실 안에서 만들고 고치기", "AI 작업실 폴더 안에서 파일을 만들고 옮겨요.", "allow", ["allow", "remember", "ask"]),
    ("write_work", "작업 폴더의 파일 고치기", "작업실 밖, 작업 폴더 안의 파일을 고치거나 새로 써요.", "remember", ALL),
    ("write_out", "작업 폴더 밖 파일 고치기", "작업 폴더 밖의 파일을 고치거나 새로 써요.", "remember", ALL),
    ("command", "프로그램 실행", "스크립트나 시험을 돌리는 것처럼 위 어디에도 들지 않는 명령이에요. 프로그램마다 따로 기억해요.", "remember", ALL),
    ("web", "인터넷에서 찾고 읽기", "검색하고 웹 페이지를 읽어요. 보내지는 않아요.", "allow", ALL),
    ("tools", "연결된 도구 쓰기", "Gemini, 캘린더처럼 따로 연결해 둔 도구를 써요.", "remember", ALL),
    ("apps", "Mac 화면과 앱 다루기", "브라우저를 움직이거나 앱을 열고 화면을 찍어요.", "remember", ALL),
    ("press", "화면 누르기와 글자 넣기", "AI 가 Mac 화면이나 브라우저를 직접 누르거나 글자를 넣어요. Basic 에서는 매번 묻고, Auto 는 검토 AI 가 정하고, Super 는 묻지 않아요.", "ask", ["ask", "block"]),
    ("send", "바깥으로 보내기", "git push, 메일, 올리기처럼 되돌리기 어려운 일이에요. 보내는 곳마다 따로 기억해요.", "remember", ALL),
    ("install", "프로그램 설치", "새 프로그램이나 꾸러미를 내려받아 설치해요.", "ask", ALL),
    ("tweak", "프로그램 끄기와 Mac 설정 값 바꾸기", "번호로 프로그램을 끄거나, Mac 설정 값(defaults)을 바꾸거나, 늘 켜 둔 프로그램을 다시 켜요. 프로그램·설정마다 따로 기억해요. Claude·plop·바깥 연결은 늘 막아요.", "remember", ["remember", "ask", "block"]),
    ("system", "권한·시스템 바꾸기", "관리자 권한, 파일 권한, 자동 실행 등록, 절전·네트워크 설정처럼 Mac 깊은 곳을 바꿔요. plop 의 설정·기록과 권한을 정하는 코드를 고치는 것도 여기에 들어요.", "ask", ["ask", "block"]),
    ("hub", "plop 자신 고치기", "plop 의 코드 폴더에서 화면·서버 코드를 고치거나 시험을 돌려요. 설정·기록(data)과 권한을 정하는 코드는 여기에 들지 않고 늘 물어요.", "ask", ["allow", "ask", "block"]),
    ("servers", "운영 서버 폴더", "운영 중인 서버 폴더가 얽힌 일이에요.", "ask", ["ask", "block"]),
    ("secret", "비밀 파일이 얽힌 동작", "키, 토큰, 비밀번호 같은 이름이 보이는 일이에요.", "ask", ["ask", "block"]),
    ("delete", "지우기", "파일이나 폴더를 지워요. 금지로 두면 지우는 대신 정리대기 폴더로 옮겨요.", "block", ["block", "ask"]),
]
BY_ID = {c[0]: c for c in CATS}

PRESETS = {
    "careful": {"label": "자주 묻기", "desc": "읽기와 작업실 안의 일 말고는 매번 물어요.",
                "modes": {"read_out": "remember", "write_shop": "allow", "write_work": "ask", "write_out": "ask", "command": "ask",
                          "web": "remember", "tools": "ask", "apps": "ask", "press": "ask", "send": "ask", "install": "ask",
                          "tweak": "ask", "system": "ask", "hub": "ask", "servers": "block", "secret": "block", "delete": "block"}},
    "normal": {"label": "보통", "desc": "처음 한 번만 묻고 같은 것은 기억해요. 설치와 Mac 설정은 매번 물어요.",
               "modes": {c[0]: c[3] for c in CATS}},
    "free": {"label": "적게 묻기", "desc": "읽기, 고치기, 프로그램 실행은 묻지 않아요. 새로운 곳으로 보내기, 설치, Mac 설정만 묻고 지우기는 막아요.",
             "modes": {"read_out": "allow", "write_shop": "allow", "write_work": "allow", "write_out": "remember", "command": "allow",
                       "web": "allow", "tools": "allow", "apps": "allow", "press": "ask", "send": "remember", "install": "ask",
                       "tweak": "remember", "system": "ask", "hub": "ask", "servers": "ask", "secret": "ask", "delete": "block"}},
}
# 안 묻기 (2026-11-30 사용자 "확인도 안 묻기 선택지, 고르면 권한무시(클로드)처럼 경고창"): 고르면 자동 허용도 "전부"(allow_every)가 된다.
PRESETS["none"] = {"label": "안 묻기",
                   "desc": "묻지 않고 끝까지 해요(자동 허용 전부와 같아요). 지우기는 정리대기로 옮기고, 비밀 파일·운영 서버 고치기·결제·Claude 끄기는 하지 않아요.",
                   "warn": '안 묻기를 켜면 plop 의 AI 가 프로그램 설치, 바깥으로 보내기(git push, 메일), Mac 설정 바꾸기, plop 밖 Claude 세션의 허락까지 묻지 않고 바로 해요. 되돌리기 어려운 일도 있어요. 지우기는 정리대기로 옮기고, 비밀 파일·운영 서버 고치기·결제·Claude 끄기는 하지 않아요. 믿고 맡길 때만 켜 주세요.',
                   "modes": {"read_out": "allow", "write_shop": "allow", "write_work": "allow", "write_out": "allow", "command": "allow",
                             "web": "allow", "tools": "allow", "apps": "allow", "press": "ask", "send": "allow", "install": "allow",
                             "tweak": "remember", "system": "ask", "hub": "allow", "servers": "ask", "secret": "ask", "delete": "block"}}

SECRET = re.compile(r"\.env\b|secret|credential|telegram\.json|\.key\b|\.pem\b|oauth|token|id_rsa|id_ed25519|\.ssh\b|keychain|password|passwd|\.netrc|\.aws\b|\.gnupg|\.cloudflared|\.gemini\b"
                    r"|keys\.json\b|keybox\.db|\.codex/auth\.json|" + oldnames.DB_RE + r"|\.git-credentials|\.npmrc\b|\.pypirc\b|/\.config/gh\b|\.git/config\b", re.I)

# vault-1210 키 보관소: 열쇠고리에서 키를 꺼내거나(security 의 꺼내기·내보내기·풀기·접근 목록 바꾸기), 보관소 도우미·항목을 직접 부르거나,
# 프로그램에 남의 코드를 끼워 넣는(DYLD_INSERT_LIBRARIES) 동작. 어떤 허락 설정에서도 막는다(키는 plop 이 대신 붙여 주는 문으로만 씀).
KEYBOX = re.compile(r"plop-keyhelper|plop\.keybox|\bkeybox\.(?:get|_store_get|_helper)\b|DYLD_INSERT_LIBRARIES|DYLD_LIBRARY_PATH"
                    r"|SecItemCopyMatching|SecKeychainFindGenericPassword|/Library/Keychains/"
                    r"|\bsecurity\b[^|;&\n]{0,80}\b(?:find-generic-password|find-internet-password|find-key|dump-keychain|export|unlock-keychain"
                    r"|set-generic-password-partition-list|set-internet-password-partition-list|set-key-partition-list"
                    r"|add-generic-password|delete-generic-password|delete-keychain|import)\b", re.I)
SELF_DIR = os.path.dirname(os.path.abspath(__file__))
SINCE = lambda job: None   # 이 일이 시작한 때. server.py 가 켜질 때 채운다
MOVES = lambda job: ()     # 이 일이 앞에서 무언가를 옮긴 명령들. 위와 같다
SELF_WRITE = re.compile(r">|\btee\b|\bsed\b[^|;&\n]*\s-i|\bperl\b[^|;&\n]*\s-[a-z]*i|\b(?:cp|mv|ln|rsync|install|ditto|patch|touch|chmod)\b")


@oops.give(False)
def _self_guard():
    """설치판에서 켜는 지킴(config protect_self). 일 AI 가 plop 코드를 고쳐 키 보관소 문을 바꾸는 길을 막는다."""
    return bool(config.get().get("protect_self"))


def _under_self(p):
    try:
        rp = os.path.realpath(os.path.expanduser(str(p)))
    except Exception:
        return False
    return rp == SELF_DIR or rp.startswith(SELF_DIR + os.sep)


DELETE = {"rm", "rmdir", "unlink", "shred", "srm", "trash", "truncate"}
SYSTEM = {"sudo", "su", "chmod", "chown", "chgrp", "chflags", "kill", "pkill", "killall", "diskutil", "dd", "mkfs", "newfs", "shutdown",
          "reboot", "halt", "crontab", "csrutil", "spctl", "tccutil", "security", "pmset", "networksetup", "scutil", "systemsetup",
          "dscl", "nvram", "visudo"}
APPS = {"osascript", "open", "screencapture", "shortcuts", "cliclick", "automator"}
INSTALLERS = {"brew", "npm", "pnpm", "yarn", "pip", "pip3", "pipx", "uv", "gem", "cargo", "go", "mas", "port", "conda", "apt", "apt-get"}
WEB = {"curl", "wget", "http", "https", "lynx"}
SEND = {"scp", "sftp", "ftp", "mail", "sendmail", "mailx", "nc", "ncat", "ssh", "telnet"}
CODERS = {"python", "python3", "node", "perl", "ruby", "php", "osascript", "deno", "bun"}  # 글로 적은 코드를 바로 돌릴 수 있는 프로그램
# 코드 안에서 지우거나(DEL), 다른 명령을 실행하는(RUN) 흔적. 터미널 명령만 봐서는 알 수 없으니 코드 글을 본다.
DEL_CODE = re.compile(r"rmtree|os\.remove|os\.unlink|\bunlink\b|os\.rmdir|removedirs|rmSync|unlinkSync|rmdirSync|fs\.rm\b|fs\.unlink|File\.delete|FileUtils\.rm|send2trash|empty (the )?trash|\bdelete\s+(every|file|folder|item|\()", re.I)
RUN_CODE = re.compile(r"subprocess|os\.system|os\.popen|os\.exec|child_process|execSync|spawnSync|\bspawn\(|\bsystem\(|do shell script|pty\.spawn|Kernel\.exec|shell_exec", re.I)
SHELLS = {"sh", "bash", "zsh", "dash", "ksh"}
WRAPPERS = {"xargs", "env", "nohup", "time", "command", "exec", "nice", "caffeinate", "timeout", "gtimeout", "sudo", "arch", "stdbuf", "builtin", "parallel",
            "taskpolicy", "lockf", "flock", "sandbox-exec", "setsid", "doas", "unbuffer"}
_TAKES = {"xargs": "-I -n -P -L -d -E -s -a -J -R -S --arg-file --delimiter --max-args --max-procs --replace", "env": "-u -C -P --unset --chdir", "timeout": "-s -k --signal --kill-after", "gtimeout": "-s -k --signal --kill-after",
          "nice": "-n", "stdbuf": "-i -o -e", "taskpolicy": "-c -d -g -t -l -p", "lockf": "-t", "flock": "-w -E", "sandbox-exec": "-f -n -p -D", "sudo": "-u -g -h -p -C -T -U -r -t -D", "exec": "-a", "arch": "-arch -e -d", "caffeinate": "-t -w", "parallel": "-j -I -a -S --jobs"}   # 값을 따로 받는 깃발
KEYWORDS = {"if", "then", "else", "elif", "fi", "while", "until", "do", "done", "!", "{", "}", "time"}
QUIET = {"cd", "echo", "printf", "true", "false", ":", "test", "[", "[[", "sleep", "wait", "export", "set", "unset", "local", "pushd", "popd",
         "read", "shift", "return", "exit", "break", "continue", "pwd", "date"}
# 아무것도 바꾸지 않는 프로그램 (인자 조건은 _read_prog 에서 따로 본다)
READERS = {"ls", "stat", "file", "du", "df", "basename", "dirname", "realpath", "readlink", "which", "whereis", "type", "tree", "wc", "find",
           "whoami", "uname", "cat", "head", "tail", "grep", "egrep", "fgrep", "rg", "ag", "sort", "uniq", "cut", "tr", "diff", "cmp", "comm",
           "md5", "md5sum", "shasum", "sha256sum", "nl", "sw_vers", "id", "hostname", "ps", "pgrep", "lsof", "mdls", "mdfind", "xxd",
           "hexdump", "strings", "jq", "sed", "awk", "column", "fold", "rev", "tac", "less", "more", "env", "printenv", "uptime", "vm_stat",
           "top", "system_profiler", "ioreg", "otool", "nm", "plutil", "sips", "seq", "expr", "bc", "locale", "groups", "netstat", "lsappinfo", "sysctl", "memory_pressure"}
_GIT_SET = re.compile(r"(?i)(?:color|column|advice|log|status|i18n|user|safe|diff\.(?:renames|renamelimit|algorithm|context|noprefix|mnemonicprefix)|core\.(?:quotepath|abbrev|autocrlf|precomposeunicode|pager=(?:cat)?$))\b(?!.*=.*!)|core\.pager=$")   # git -c 로 줘도 보기인 설정
GIT_READ = {"status", "log", "diff", "show", "branch", "remote", "rev-parse", "ls-files", "describe", "blame", "shortlog", "tag", "stash list",
            "config --get", "config --list", "ls-tree", "cat-file", "reflog", "grep", "worktree list", "show-ref", "for-each-ref", "merge-base",
            "rev-list", "name-rev", "count-objects", "cherry", "check-ignore", "check-attr", "diff-tree", "diff-index", "diff-files"}
SUB_READ = {"launchctl": {"list", "print", "print-disabled", "print-cache", "blame"}, "defaults": {"read", "domains", "find", "read-type"}, "brew": {"list", "info", "--version", "--prefix", "outdated", "config", "doctor", "leaves", "deps", "search"},
            "pip": {"list", "show", "freeze", "--version"}, "pip3": {"list", "show", "freeze", "--version"}, "npm": {"ls", "list", "view", "--version", "outdated", "root", "prefix"},
            "diskutil": {"list", "info"}, "lms": {"ps", "ls", "status", "version"}, "docker": {"ps", "images", "version", "info", "logs", "inspect"},
            "xcrun": {"--find", "--show-sdk-path", "simctl list"}, "tailscale": {"status", "ip"}, "pmset": {"-g"},
            "networksetup": {"-listallhardwareports", "-getinfo"}, "scutil": {"--get", "--dns"}, "security": set(), "sqlite3": {"-readonly"}}
SUBCMD = {"git", "npm", "npx", "pnpm", "yarn", "brew", "pip", "pip3", "uv", "gh", "docker", "cargo", "launchctl", "defaults",
          "xcrun", "xcodebuild", "swift", "lms", "tailscale"}
# gh 로 보기만 하는 것. 브라우저를 여는 --web, 로그인 열쇠를 찍는 --show-token 은 읽기가 아니다(_gh_read)
GH_READ = {"pr": {"view", "list", "ls", "diff", "checks", "status"}, "issue": {"view", "list", "ls", "status"}, "run": {"view", "list", "ls"},
           "repo": {"view", "list", "ls"}, "release": {"view", "list", "ls"}, "workflow": {"view", "list", "ls"}, "label": {"list", "ls"},
           "cache": {"list", "ls"}, "auth": {"status"}, "search": {"code", "commits", "issues", "prs", "repos"}}
FIND_BAD = {"-delete", "-fls", "-fprint", "-fprint0", "-fprintf"}  # -exec 의 안쪽 프로그램은 scan 이 따로 꺼내 본다
VERSION_ONLY = {"--version", "-v", "-V", "version", "--help", "-h"}


class _No(Exception):
    """읽어 낼 수 없는 명령 (묶을 종류를 정하지 못함)."""


def _match(s, i, open_ch, close_ch):
    """s[i] 가 여는 괄호 바로 뒤일 때 짝이 되는 닫는 괄호의 위치."""
    depth, n = 1, len(s)
    while i < n:
        c = s[i]
        if c == "\\":
            i += 2
            continue
        if c == "'":
            j = s.find("'", i + 1)
            if j < 0:
                raise _No()
            i = j + 1
            continue
        if c == '"':
            i += 1
            while i < n and s[i] != '"':
                i += 2 if s[i] == "\\" else 1
            i += 1
            continue
        if c == open_ch:
            depth += 1
        elif c == close_ch:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    raise _No()


_LIST = re.compile(r"^[A-Za-z_]\w*(?:\[[^\]]*\])?\+?=$")
_MARK = re.compile(r"\([NDnoOLmcwaxrR./@*%=^\d\[\],-]+(?::[htra])*\)")   # e 와 + 는 명령을 돌리니 뺀다


_RUNS = re.compile(r"\\.|\$\(\(|(\$\()|`([^`]*)`", re.S)


def _tokens(s, subs, keep=False):
    """글자를 낱말과 연산자로 나눈다. 안에 든 $( ), ` ` 는 subs 에 따로 모으고 $() 만 남긴다(keep 이면 적힌 그대로). → [("w", 낱말) | ("op", 연산자)]"""
    out, cur, has, i, n = [], [], False, 0, len(s)
    pending = []  # 이어지는 줄에서 건너뛸 heredoc 끝 표시

    def flush():
        nonlocal cur, has
        if has:
            out.append(("w", "".join(cur)))
        cur, has = [], False

    while i < n:
        c = s[i]
        if c == "\\":
            if i + 1 < n and s[i + 1] == "\n":
                i += 2
                continue
            cur.append(s[i + 1:i + 2])
            has = True
            i += 2
        elif c == "'":
            j = s.find("'", i + 1)
            if j < 0:
                raise _No()
            cur.append(s[i + 1:j])
            has = True
            i = j + 1
        elif c == '"':
            i += 1
            has = True
            while i < n and s[i] != '"':
                if s[i] == "\\" and i + 1 < n:
                    cur.append(s[i + 1])
                    i += 2
                elif s[i] == "$" and s[i + 1:i + 2] == "(" and s[i + 2:i + 3] != "(":
                    j = _match(s, i + 2, "(", ")")
                    subs.append(s[i + 2:j])
                    cur.append(s[i:j + 1] if keep else "$()")
                    i = j + 1
                elif s[i] == "`":
                    j = s.find("`", i + 1)
                    if j < 0:
                        raise _No()
                    subs.append(s[i + 1:j])
                    cur.append(s[i:j + 1] if keep else "$()")
                    i = j + 1
                else:
                    cur.append(s[i])
                    i += 1
            if i >= n:
                raise _No()
            i += 1
        elif c == "$" and s[i + 1:i + 3] == "((":
            j = s.find("))", i)
            if j < 0:
                raise _No()
            cur.append("0")
            has = True
            i = j + 2
        elif c == "$" and s[i + 1:i + 2] == "(":
            j = _match(s, i + 2, "(", ")")
            subs.append(s[i + 2:j])
            cur.append(s[i:j + 1] if keep else "$()")
            has = True
            i = j + 1
        elif c == "$" and s[i + 1:i + 2] == "{":
            j = _match(s, i + 2, "{", "}")
            cur.append(s[i:j + 1])
            has = True
            i = j + 1
        elif c == "`":
            j = s.find("`", i + 1)
            if j < 0:
                raise _No()
            subs.append(s[i + 1:j])
            cur.append(s[i:j + 1] if keep else "$()")
            has = True
            i = j + 1
        elif c in "<>" and s[i + 1:i + 2] == "(":  # <( ) >( )
            j = _match(s, i + 2, "(", ")")
            subs.append(s[i + 2:j])
            cur.append("/dev/fd/0")
            has = True
            i = j + 1
        elif c == "#" and not has:
            j = s.find("\n", i)
            i = n if j < 0 else j
        elif c == "\n":
            flush()
            out.append(("op", ";"))
            i += 1
            for end, runs in pending:  # heredoc 몸통은 건너뛴다. 끝 표시에 따옴표가 없으면 속의 $( ) 는 돌리는 것이다
                body = i
                while i < n:
                    j = s.find("\n", i)
                    line = s[i:] if j < 0 else s[i:j]
                    i = n if j < 0 else j + 1
                    if line.strip() == end:
                        break
                for m in _RUNS.finditer(s, body, i) if runs else ():
                    if m[1] or m[2] is not None:
                        subs.append(m[2] if m[2] is not None else s[m.end():_match(s, m.end(), "(", ")")])
            pending = []
        elif c in " \t":
            flush()
            i += 1
        elif c in "<>":
            fd = "".join(cur) if has and "".join(cur).isdigit() else None
            if fd is not None:
                cur, has = [], False
            flush()
            if s.startswith("<<<", i):
                out.append(("op", "<<<"))
                i += 3
            elif s.startswith("<<", i):
                i += 2
                if s[i:i + 1] == "-":
                    i += 1
                while i < n and s[i] in " \t":
                    i += 1
                j = i
                while j < n and s[j] not in " \t\n;|&<>()":
                    j += 1
                word = s[i:j].strip("'\"\\")
                if not word:
                    raise _No()
                pending.append((word, word == s[i:j]))
                out.append(("op", "<<"))
                i = j
            elif s.startswith(">>", i):
                out.append(("op", ">>"))
                i += 2
            elif s.startswith(">&", i) or s.startswith("<&", i):
                j = i + 2
                while j < n and (s[j].isdigit() or s[j] == "-"):
                    j += 1
                if j == i + 2:  # >&파일
                    out.append(("op", ">"))
                i = j
            elif s.startswith(">|", i):
                out.append(("op", ">"))
                i += 2
            else:
                out.append(("op", c))
                i += 1
        elif c == "&" and s[i + 1:i + 2] == ">":
            flush()
            out.append(("op", ">>" if s[i + 2:i + 3] == ">" else ">"))
            i += 3 if s[i + 2:i + 3] == ">" else 2
        elif c == "(" and has and _LIST.search("".join(cur)):   # X=(a b): 속은 돌리는 것이 아니라 값이다
            j = _match(s, i + 1, "(", ")")
            cur.append(" ".join(t for k, t in _tokens(s[i + 1:j], subs, keep) if k == "w"))
            i = j + 1
        elif c == "(" and has and re.search(r"[*?\[]|/$", "".join(cur)) and _MARK.match(s, i):   # *.jpg(N): 파일을 고르는 꼬리표
            i = _MARK.match(s, i).end()
        elif c in ";|&()":
            flush()
            two = s[i:i + 2]
            if two in ("&&", "||", ";;", "|&"):
                out.append(("op", two))
                i += 2
            else:
                out.append(("op", c))
                i += 1
        else:
            cur.append(c)
            has = True
            i += 1
    flush()
    return out


_PICK_RUN = re.compile(r"[^\w\s]*\w*?e([^\w\s])(.+?)[^\w\s]?$", re.S)   # zsh 의 파일 고르기 *(e:'명령':) 는 파일마다 그 명령을 돌린다
SETTERS = {"read", "mapfile", "readarray", "getopts", "export", "local", "declare", "typeset", "readonly", "printf", "let"}


def _literal(val):
    """적힌 그대로의 값인가 (변수, 다른 명령의 결과, 파일 이름으로 펼쳐지는 *, ? 가 없음)."""
    return not any(c in val for c in "$*?[`") and "/dev/fd/" not in val


def scan(command, depth=0, loose=False):
    """터미널 명령에서 실제로 실행되는 프로그램을 모두 찾는다 (이어 붙인 것, 반복문, $( ) 안까지).
    → {"progs": [(이름, [인자])], "writes": [쓰는 파일], "words": [모든 낱말], "heredoc": bool}. 읽어 낼 수 없으면 None.
    loose: 이름이 변수에 든 프로그램($X)도 적힌 그대로 둔다. 무엇인지는 두 번째 눈이 찾는다."""
    if not isinstance(command, str) or not command.strip() or len(command) > 100000 or depth > 4:
        return None
    try:
        subs = []
        toks = _tokens(command, subs, loose)
        res = {"progs": [], "writes": [], "words": [], "heredoc": False, "subs": len(subs), "vars": set(), "tainted": set(), "kids": set(), "loose": loose,
               "spots": [], "turns": []}   # writes 마다 그때까지 나온 프로그램 수 · 안쪽 글로 드나든 자리(프로그램 수, in | sub | out)
        i, n = 0, len(toks)
        start, words = True, []
        case_depth = 0

        def finish():
            nonlocal words
            ws, words = words, []
            while ws and re.match(r"^[A-Za-z_][A-Za-z0-9_]*(?:\[[^\]]*\])?\+?=", ws[0]):
                name, _, val = re.sub(r"\[[^\]]*\]", "", ws[0], count=1).partition("=") if "[" in ws[0].split("=", 1)[0] else ws[0].partition("=")
                if val == "$!":
                    res["kids"].add(name)  # 방금 뒤에서 돌린 내 프로그램의 번호
                elif _literal(val):
                    res["vars"].add(name.rstrip("+"))  # 값이 적힌 그대로인 변수 (다른 명령의 결과가 아님)
                else:
                    res["tainted"].add(name.rstrip("+"))
                ws = ws[1:]
            if not ws:
                return
            if ws[0] in SETTERS:  # 변수에 값을 넣는 다른 길: 무엇이 들어가는지 알 수 없는 것으로 친다
                for a in ws[1:]:
                    if not a.startswith("-"):
                        res["tainted"].add(a.partition("=")[0].rstrip("+"))
            _add(res, ws, depth)

        def skip_pattern(i):
            """case 의 패턴( … ) 을 건너뛴다. esac 을 만나면 case 를 닫는다. → 다음에 볼 자리"""
            nonlocal case_depth
            while i < n and toks[i] == ("op", ";"):
                i += 1
            if i < n and toks[i] == ("w", "esac"):
                case_depth -= 1
                return i + 1
            while i < n and toks[i] != ("op", ")"):
                if toks[i][0] == "w":
                    res["words"].append(toks[i][1])
                i += 1
            if i >= n:
                raise _No()
            return i + 1

        while i < n:
            kind, t = toks[i]
            if kind == "op":
                if t in (">", ">>"):
                    if i + 1 >= n or toks[i + 1][0] != "w":
                        raise _No()
                    res["writes"].append(toks[i + 1][1])
                    res["spots"].append(len(res["progs"]))
                    res["words"].append(toks[i + 1][1])
                    i += 2
                    continue
                if t in ("<", "<<<"):
                    if i + 1 < n and toks[i + 1][0] == "w":
                        res["words"].append(toks[i + 1][1])
                        if t == "<<<" and words and devkit.name(words[0]) in SHELLS | CODERS:
                            words += ["-e" if devkit.name(words[0]) in ("node", "perl", "ruby", "osascript") else "-c", toks[i + 1][1]]
                        i += 2
                    else:
                        i += 1
                    continue
                if t == "<<":
                    res["heredoc"] = True
                    i += 1
                    continue
                pick = _PICK_RUN.match(toks[i + 1][1]) if t == "(" and words and i + 1 < n and toks[i + 1][0] == "w" else None
                if pick:
                    subs.append(pick[2])
                finish()
                if t in "()":
                    res["turns"].append((len(res["progs"]), "in" if t == "(" else "out"))
                start = True
                i += 1
                if t == ";;" and case_depth > 0:
                    i = skip_pattern(i)
                continue
            if start and not words:
                if t in ("select", "function", "eval", "trap", "alias", "coproc"):
                    raise _No()
                if t == "case":  # case 값 in 패턴) 명령 ;; … esac
                    i += 1
                    while i < n and toks[i] != ("w", "in"):
                        if toks[i][0] == "op":
                            raise _No()
                        res["words"].append(toks[i][1])
                        i += 1
                    if i >= n:
                        raise _No()
                    case_depth += 1
                    i = skip_pattern(i + 1)
                    continue
                if t == "esac" and case_depth > 0:  # 마지막 명령 뒤에 ;; 없이 바로 닫는 경우
                    case_depth -= 1
                    i += 1
                    continue
                if t == "for":  # for 이름 in 값들 ; do
                    i += 1
                    got = []
                    while i < n and not (toks[i][0] == "op" and toks[i][1] == ";") and not (toks[i][0] == "w" and toks[i][1] == "do"):
                        if toks[i][0] == "op":
                            raise _No()
                        got.append(toks[i][1])
                        res["words"].append(toks[i][1])
                        i += 1
                    if len(got) >= 2 and got[1] == "in" and all(_literal(w) for w in got[2:]):
                        res["vars"].add(got[0])  # 적힌 값들을 차례로 도는 변수
                    elif got:
                        res["tainted"].add(got[0])
                    continue
                if t in KEYWORDS:
                    i += 1
                    continue
                if t.endswith("()") and "=" not in t:
                    raise _No()
            words.append(t)
            res["words"].append(t)
            i += 1
        finish()
        if case_depth:
            raise _No()
        for sub in subs:
            inner = scan(sub, depth + 1, loose)
            if inner is None:
                raise _No()
            _join(res, inner, "sub")
            res["heredoc"] = res["heredoc"] or inner["heredoc"]
            res["subs"] += inner["subs"]
        res["kids"] -= res["tainted"] | res["vars"]
        res["vars"] -= res["tainted"]  # 한 번이라도 다른 명령의 결과가 들어간 변수는 믿지 않는다
        return res
    except (_No, IndexError):
        return None


def _join(res, inner, way):
    """안쪽 글($( ) 는 sub, bash -c 는 in)에서 찾은 것을 보탠다."""
    k = len(res["progs"])
    for key in ("progs", "writes", "words"):
        res[key] += inner[key]
    for key in ("vars", "tainted", "kids"):
        res[key] |= inner[key]
    res.setdefault("heads", []).extend(inner.get("heads") or [])
    res.setdefault("spots", []).extend(k + x for x in inner["spots"])
    res.setdefault("turns", []).extend([(k, way), *((k + x, w) for x, w in inner["turns"]), (len(res["progs"]), "out")])


_NEAR = re.compile(r"(?!/(?:usr/|opt/homebrew/)?(?:local/)?s?bin/)[^$`]*/[^/]*$")   # 앞 폴더는 적힌 그대로이고 이름만 변수: ./$t
HANDS = re.compile(r"\b(?:exec[lv]?p?e?|execSync|execFile\w*|system|spawn\w*|posix_spawn\w*|popen\w*)\s*[@({*$]|\bsubprocess\b", re.I)   # 받은 낱말을 돌릴 수 있는 코드


def _add(res, ws, depth):
    if re.fullmatch(r"\{[^{}\s,]+(?:,[^{},]*)+\}", ws[0]):   # {rm,-rf,build} 는 rm -rf build
        ws = ws[0][1:-1].split(",") + ws[1:]
    name, args = devkit.name(ws[0]), ws[1:]
    if "$" in ws[0] and not res.get("loose") and not _NEAR.match(ws[0]) or not name:
        raise _No()  # 무엇을 실행하는지 알 수 없다
    res["progs"].append((name, args))
    res.setdefault("heads", []).append(ws[0])
    if name in SHELLS and "-c" in args:
        k = args.index("-c")
        inner = scan(args[k + 1], depth + 1, res.get("loose", False)) if k + 1 < len(args) else None
        if inner is None:
            raise _No()
        return _join(res, inner, "in")
    k = next((i + 1 for i, a in enumerate(args[:-1]) if name in CODERS and re.fullmatch(r"-\w*[ce]|--eval", a)), None)
    if k and "argv" in args[k].lower() and HANDS.search(args[k]):   # perl -e 'alarm 60; exec @ARGV' 명령 …: 뒤에 적은 것을 돌린다
        while k + 1 < len(args) and re.fullmatch(r"--|[\d.]+", args[k + 1]):
            k += 1
        if k + 1 < len(args) and "$" not in args[k + 1]:
            _add(res, args[k + 1:], depth)
    if name == "find":  # find … -exec 프로그램 … ; 의 안쪽 프로그램도 따로 본다
        k = 0
        while k < len(args):
            if args[k] in ("-exec", "-execdir", "-ok", "-okdir"):
                j = k + 1
                while j < len(args) and args[j] not in (";", "+"):
                    j += 1
                if j > k + 1:
                    _add(res, args[k + 1:j], depth)
                k = j
            k += 1
    if name in WRAPPERS:
        rest = list(args)
        while rest and (rest[0].startswith("-") or re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", rest[0]) or re.match(r"^\d+[smhd]?$", rest[0])):
            flag = rest.pop(0)
            if name == "env" and re.match(r"-\w*S|--split-string", flag):   # env -S 'rm -rf x': 한 낱말에 다 적은 것
                rest = (re.sub(r"^(?:-\w*?S|--split-string)=?", "", flag) or (rest.pop(0) if rest else "")).split() + rest
            elif flag in _TAKES.get(name, "").split() and rest:
                rest.pop(0)
        if name in ("lockf", "flock"):   # 자물쇠로 쓰는 파일
            rest = rest[1:]
        if rest:
            _add(res, rest, depth)


def _sub(name, args):
    """프로그램 이름에 하위 명령을 붙인 이름 (git push 처럼)."""
    if name == "git":
        args = _git_args(args)
    rest = [a for a in args if not a.startswith("-")]
    if name in SUBCMD and rest:
        return name + " " + rest[0]
    if name in ("python", "python3") and "-m" in args and args.index("-m") + 1 < len(args):
        return name + " -m " + args[args.index("-m") + 1]
    return name


def _git_args(args):
    """git -C 폴더, -c 값 처럼 하위 명령 앞에 붙는 것을 뗀다."""
    out, k = [], 0
    while k < len(args):
        if args[k] in ("-C", "-c", "--git-dir", "--work-tree") and not out:
            k += 2
            continue
        out.append(args[k])
        k += 1
    return out


_SED_ADDR = r"(?:\d+|\$|/(?:\\.|[^/\\\n])*/I?)"
_SED_CMD = re.compile(r"\s*(?:%s(?:\s*,\s*%s)?\s*!?)?\s*(?:[pdq=]|s/(?:\\.|[^/\\\n])*/(?:\\.|[^/\\\n])*/[gpI0-9]*)\s*" % (_SED_ADDR, _SED_ADDR))


def _sed_read(args):
    """허용 목록 방식: 옵션은 -n·-E·-r·-s·-u·-z(와 긴 이름), -e 로 준 대본만. 대본은 ';' 로 이은 p·d·q·=·s/…/…/[gpI숫자] 만.
    -f(대본 파일), -i, w·W·e·r 명령, s///w·e, 다른 구분자 등 하나라도 모르는 것이 있으면 읽기로 보지 않는다."""
    scripts, files, i = [], [], 0
    while i < len(args):
        a = args[i]
        if a in ("--quiet", "--silent", "--regexp-extended", "--separate", "--unbuffered", "--null-data", "--posix"):
            pass
        elif a in ("-e", "--expression"):
            if i + 1 >= len(args):
                return False
            scripts.append(args[i + 1]); i += 1
        elif a.startswith("--expression="):
            scripts.append(a.split("=", 1)[1])
        elif a.startswith("-e") and len(a) > 2:
            scripts.append(a[2:])
        elif a.startswith("-") and len(a) > 1:
            if a.startswith("--") or set(a[1:]) - set("nErsuz"):
                return False
        else:
            files.append(a)
        i += 1
    if not scripts:
        if not files:
            return False
        scripts.append(files.pop(0))
    return all(s.strip() and all(_SED_CMD.fullmatch(c) for c in s.split(";") if c.strip()) for s in scripts)


def _gh_read(args):
    """gh 명령이 GitHub 에서 보기만 하는가. 모르는 하위 명령과 모르는 api 선택은 읽기로 보지 않는다."""
    rest, i = [], 0
    while i < len(args):
        a = args[i]
        if a in ("-R", "--repo"):
            i += 2
            continue
        if not re.match(r"--repo=|-R.", a):
            rest.append(a)
        i += 1
    if rest[:1] == ["api"]:
        return _gh_api_read(rest[1:])
    two = [a for a in rest if not a.startswith("-")][:2]
    if len(two) < 2 or two[1] not in GH_READ.get(two[0], ()):
        return False
    flags = [a for a in rest if a.startswith("-")]
    if any(a.startswith("--web") or (re.match(r"-[A-Za-z]*w", a) and two != ["run", "list"]) for a in flags):
        return False
    return two[0] != "auth" or not any(a.startswith("--show-token") or re.match(r"-[A-Za-z]*t", a) for a in flags)


def _gh_api_read(args):
    """gh api 가 GET 하나인가: 보내는 칸(-f·-F·--input)·다른 method·다른 주소·graphql 이면 아니다."""
    path, i = None, 0
    while i < len(args):
        a, i = args[i], i + 1
        if not a.startswith("-"):
            if path is not None:
                return False
            path = a
            continue
        if a in ("-i", "--include", "--paginate", "--slurp", "--silent"):
            continue
        key, eq, val = a.partition("=") if a.startswith("--") else (a[:2], a[2:], a[2:])
        if key not in ("-q", "--jq", "-t", "--template", "--cache", "-H", "--header", "-X", "--method"):
            return False
        if not eq:
            val, i = (args[i] if i < len(args) else None), i + 1
        if val is None or (key in ("-X", "--method") and val.upper() != "GET") or (
                key in ("-H", "--header") and not re.match(r"(?i)(accept|x-github-api-version)\s*:", val)):
            return False
    return bool(path) and "://" not in path and path.strip("/").split("?")[0].lower() != "graphql"


_AWK_SAID = re.compile(r'"(?:\\.|[^"\\])*"|#[^\n]*')
_AWK_FIND = re.compile(r"/(?:\\.|\[(?:\\.|[^\]\\])*\]|[^/\\\n\[])+/")


def _awk_reads(code):
    """awk 글이 보기만 하는가. print 뒤의 > 와 홑 | 는 적거나 다른 명령을 부르는 것이고, 그 밖의 > 는 견주는 것이다."""
    out, i = "", 0
    while i < len(code):
        m = _AWK_SAID.match(code, i) or (_AWK_FIND.match(code, i) if (out.rstrip(" \t") or "(")[-1] in "(,{}[;!~&|?:=\n" else None)
        out, i = (out + " @ ", m.end()) if m else (out + code[i], i + 1)
    if re.search(r"\bsystem\s*\(|(?<!\|)\|(?!\|)", out):
        return False
    for said in re.findall(r"\bprintf?\b([^;}\n]*)", out):
        while re.search(r"\([^()]*\)", said):
            said = re.sub(r"\([^()]*\)", " ", said)
        if ">" in said:
            return False
    return True


# 읽기 전용으로 연 sqlite3 에서도 밖을 바꾸는 것: 셸을 돌리거나 파일에 적는 점 명령, 다른 파일을 붙이거나 적는 SQL
SQL_OUT = re.compile(r"(?m)^\s*\.(?![./]|(?:headers?|mode|tables?|schema|fullschema|indexes|indices|width|separator|nullvalue|timeout|timer|databases|dbinfo|show|dump|echo|bail|quit|exit|print|help|eqp|changes|parameter)\b)"
                     r"|(?:^|;)\s*(?:attach|detach|vacuum)\b|\b(?:writefile|load_extension|edit)\s*\(", re.I)


def _read_prog(name, args):
    """이 프로그램 실행이 아무것도 바꾸지 않는가."""
    if name in QUIET:
        return True
    if name in WRAPPERS and name != "sudo":
        return True  # 감싼 안쪽 프로그램은 따로 목록에 있다
    if args and all(a in VERSION_ONLY for a in args) and name not in DELETE and name not in SYSTEM:
        return True
    if name == "git":
        sub = _git_args(args)
        if any(re.match(r"--(?:output|open-files-in-pager|upload-pack|exec-path)\b|-O", a) for a in args) or any(
                a == "-c" and not _GIT_SET.match(b) for a, b in zip(args[:len(args) - len(sub)], args[1:])) or sub[:1] == ["reflog"] and {"expire", "delete"} & set(sub):
            return False   # 파일에 적거나 다른 것을 돌리거나 기록을 지운다
        args = sub
        rest = [a for a in args if not a.startswith("-")]
        two = " ".join(args[:2])
        if not rest:
            return True
        if rest[0] == "stash":
            return rest[1:2] in (["list"], ["show"])
        if rest[0] in ("branch", "tag", "remote", "config", "worktree"):
            return two in GIT_READ or len(rest) == 1 or (rest[0] == "remote" and rest[1:2] in (["show"], ["get-url"]))
        if rest[0] == "apply":
            return bool({"--check", "--stat", "--numstat", "--summary"} & set(args)) and "--apply" not in args
        return rest[0] in GIT_READ
    if name == "patch":
        return bool({"--dry-run", "-C", "--check"} & set(args))
    if name == "PlistBuddy":
        said = [b for a, b in zip(args, args[1:]) if a == "-c"]
        return bool(said) and all(re.match(r"\s*Print\b", s) for s in said)
    if name == "gh":
        return _gh_read(args)
    if name in SUB_READ:
        if name == "sqlite3":
            return "-readonly" in args and not SQL_OUT.search("\n".join(args))
        rest = [a for a in args if not a.startswith("-")] or args
        return bool(rest) and (rest[0] in SUB_READ[name] or " ".join(rest[:2]) in SUB_READ[name] or (args[0] in SUB_READ[name]))
    if name not in READERS:
        return False
    if name == "find":
        return not any(a in FIND_BAD for a in args)
    if name == "sed":   # 허용 목록에 맞는 대본만 읽기 (파일 쓰기·명령 실행·대본 파일은 모두 아님)
        return _sed_read(args)
    if name == "sort":
        return not any(a in ("-o", "--output") or a.startswith("--output=") for a in args)
    if name == "awk":
        return all(map(_awk_reads, args)) and "inplace" not in args
    if name in ("env", "printenv"):
        return True
    if name == "tree":
        return "-o" not in args
    if name == "sysctl":
        return not any("=" in a or a == "-w" for a in args)
    if name == "top":
        return "-l" in args
    if name == "plutil":
        return "-p" in args or "-lint" in args
    if name == "sips":
        return "-g" in args and "-s" not in args and "-o" not in args and "--out" not in args
    if name == "less" or name == "more":
        return True
    return True


SECRET_FILE = re.compile(r"[\w.~/-]*(?:secret|credential|token|passw(?:or)?d|oauth)[\w.-]*\.(?:json|txt|env|key|pem|plist|ya?ml|ini|cfg|conf|db|sqlite)\b"
                         r"|\.env\b|telegram\.json|(?:/|~)[\w./-]*\.(?:key|pem|p8|p12)\b|id_rsa|id_ed25519|/\.ssh\b|\.netrc|/\.aws\b|\.gnupg|\.cloudflared"
                         r"|keychain|find-(?:generic|internet)-password"
                         # 이름에 비밀 낱말이 없어도 키·토큰이 든 것(12-17 점검 높음 12)
                         r"|keys\.json\b|keybox\.db|\.codex/auth\.json|" + oldnames.DB_RE + r"|HubSecrets|access-token\.txt|\.git-credentials|\.npmrc\b|\.pypirc\b"
                         r"|/\.config/gh\b|/gh/hosts\.ya?ml\b|\.git/config\b", re.I)


def _secret_word(w):
    """비밀 파일이 얽힌 낱말인가 (polish-1210). 띄어쓰기가 든 덩어리(python -c 코드, SQL, --js 글)는
    비밀 '파일'을 가리킬 때만 친다: "key not like '%token%'", "input[type=password]" 같은 것을 비밀로 막던 것."""
    w = str(w or "")
    if re.search(r"[\s()\[\]{};]", w):
        return bool(SECRET_FILE.search(w))
    return bool(SECRET.search(w))


def _path_words(res):
    """비밀 이름을 볼 낱말: 찾을 글(grep 의 첫 인자)과 그냥 찍는 글(echo)은 뺀다."""
    out = list(res["writes"])
    for name, args in res["progs"]:
        if name in ("echo", "printf"):
            continue
        rest, skip_next = [], False  # polish-1210: --exclude 뒤의 값은 빼는 것이지 다루는 것이 아니다
        for a in args:
            if skip_next:
                skip_next = False
                continue
            if a in ("--exclude", "--exclude-dir", "--exclude-from"):
                skip_next = True
                continue
            if a.startswith(("--exclude=", "--exclude-dir=")):
                continue
            rest.append(a)
        if name in ("grep", "egrep", "fgrep", "rg", "ag", "awk", "sed", "jq"):
            for k, a in enumerate(rest):
                if a in ("-e", "--regexp", "-f"):
                    continue
                if not a.startswith("-"):
                    rest = rest[:k] + rest[k + 1:]
                    break
        out += rest
    return out


_BINS = re.compile(r"/(?:usr|bin|sbin|opt/homebrew|System|Library|Applications)/")   # 깔려 있는 프로그램의 자리


def readonly(command, res=None):
    """아무것도 바꾸지 않는 명령인가 (반복문, $( ) 가 섞여 있어도 본다). 애매하면 False."""
    res = res or scan(command)
    if not res or res["heredoc"] or not res["progs"]:
        return False
    if any(w != "/dev/null" for w in res["writes"]):
        return False
    if any("/" in h and not _BINS.match(h) for h in res.get("heads") or []) or "PATH" in res["vars"] | res["tainted"] and not all(
            re.fullmatch(r"\$\{?PATH\}?", d) or _BINS.match(d + "/") for v in re.findall(r"\bPATH=([^\s;&|]*)", command) for d in v.strip("\"'").split(":")):
        return False
    return all(_read_prog(name, args) for name, args in res["progs"])


# 이름을 준 파일만 읽는 것들. 컴퓨터 전체를 보는 것(ps·env·mdfind·lsof 등)은 넣지 않는다
FILE_READ = {"ls", "stat", "file", "du", "basename", "dirname", "realpath", "readlink", "tree", "wc", "find", "cat", "head", "tail", "grep", "egrep",
             "fgrep", "rg", "sort", "uniq", "cut", "tr", "diff", "cmp", "comm", "md5", "shasum", "nl", "jq", "sed", "awk", "column", "fold", "rev", "git"}
_FIND_WORD = {"grep", "egrep", "fgrep", "rg", "sed", "awk", "jq"}   # 첫 낱말이 파일이 아니라 찾을 글·대본인 것
# 다른 것을 실행하거나, 볼 파일을 다른 데서 받아 오거나, 숨은 파일까지 통째로 읽는 선택
_READ_BAD = {"find": r"-(exec|ok|L)", "jq": r"--(from-file|rawfile|slurpfile)|-[a-zA-Z]*[fL]", "awk": r"-f|--file|-i|--include",
             "rg": r"--(pre|hostname-bin|files-from|no-ignore|hidden|unrestricted|follow|file)|-[a-zA-Z.]*[uLf.]",
             "sort": r"--(files0-from|compress-program)", "wc": r"--files0-from", "du": r"--files0-from",
             "diff": r"-[a-zA-Z]*r|--(recursive|from-file|to-file)", "tree": r"-[a-zA-Z]*l",
             "git": r"-c|-O|--(config-env|exec-path|ext-diff|textconv|output|open-files-in-pager|upload-pack|git-dir|work-tree|namespace)"}
_READ_BAD.update(dict.fromkeys(("grep", "egrep", "fgrep"), r"-[a-zA-Z]*[rRf]|--(recursive|dereference-recursive|directories|file)"))
# 프로그램이 읽는 자리나 돌리는 도구를 바꿀 수 있는 환경 값(글 넘기기를 끄는 흔한 꼴은 괜찮다)
_ENV_OK = re.compile(r"\b(?:GH_PAGER|GIT_PAGER|PAGER)=(?:cat)?(?=[\s;]|$)|\b(?:GH_PROMPT_DISABLED|GH_NO_UPDATE_NOTIFIER|GIT_TERMINAL_PROMPT|GIT_OPTIONAL_LOCKS)=\w+")
_ENV_RISK = re.compile(r"\b(?:(?:GH|GITHUB|GIT|XDG|DYLD|LD|PYTHON|NODE|RIPGREP)\w*|PATH|HOME|SHELL|BASH_ENV|ENV|PAGER|EDITOR|VISUAL|IFS|CDPATH)\+?=")


def _reads_own(command, res, work_dir, own=(), cwd=None):
    """읽기만 하는 명령이 일하는 폴더와 그 일이 맡은 프로젝트 폴더(own) 안만 보는가. gh 로 GitHub 를 보는 것은 섞여도 된다.
    cwd: 명령이 도는 자리. 모르면 전체 경로로 적힌 것만 본다.
    따라가지 못하는 꼴이 하나라도 있으면 False 이고, 그때는 예전처럼 처음 한 번 묻는다."""
    try:
        ops = {t for k, t in _tokens(command, []) if k == "op"}
    except _No:
        return False
    if (res["subs"] or ops & {"(", ")", "<", "<<", "<<<", "&", "|&"} or re.search(r"\bcd\b[^;&|\n]*\|(?!\|)", command)
            or _ENV_RISK.search(_ENV_OK.sub("", command))
            or any(os.path.dirname(h) not in ("", "/bin", "/usr/bin", "/usr/local/bin", "/opt/homebrew/bin") for h in res.get("heads") or [])):
        return False   # 마지막 줄: 이름만 같은 다른 프로그램
    roots = [os.path.realpath(os.path.expanduser(r)) for r in (work_dir, *own) if r]

    def mine(a, inner=True):
        """낱말이 가리키는 자리가 맡은 폴더 안이고, 비밀·운영 서버·plop 설정이 아닌가. inner: * 로 펼친 파일의 속도 읽는가."""
        head = re.split(r"[*?\[{]", a, maxsplit=1)
        if len(head) > 1 and (".." in a[len(head[0]):] or "{" in a):
            return False
        p = os.path.expanduser(a if len(head) == 1 else os.path.dirname(head[0]) or ".")
        if not os.path.isabs(p):
            if cwd is None:
                return False
            p = os.path.join(cwd, p)
        p = os.path.normpath(p)
        all_ = [p]
        if len(head) > 1:
            got = list(itertools.islice(glob.iglob(os.path.join(cwd or "/", os.path.expanduser(a))), 500))
            if len(got) == 500:
                return False
            all_ += got if inner else []
        for x in {a, *all_, *map(os.path.realpath, all_)}:
            if SECRET.search(x) or SECRET_FILE.search(x) or _plop_secret(x) or _blocked(x):
                return False
        return all(any(x == r or x.startswith(r + os.sep) for r in roots) for x in map(os.path.realpath, all_))

    cwd = os.path.realpath(cwd) if cwd else None
    if cwd and not mine(cwd):
        cwd = None
    seen = False
    for name, args in res["progs"]:
        if any(_carries(a, res["vars"]) for a in args):
            return False
        if name == "gh":
            if any(re.search(r"\benv\b|\$ENV\b", a) for a in args):
                return False   # --jq 로 환경 값을 찍는 것
            seen = True
        elif name == "cd":
            if len(args) != 1 or "$" in args[0] or not mine(args[0]):
                return False
            cwd = os.path.realpath(os.path.join(cwd or "/", os.path.expanduser(args[0])))
            if not os.path.isdir(cwd):
                return False   # 들어가지 못하면 뒤의 명령이 다른 자리에서 돈다
        elif name in ("echo", "printf"):
            if any(re.search(r"[*?\[]", a) and re.search(r"[/~]", a) for a in args):
                return False
        elif name in FILE_READ:
            if any("$" in a or re.match(_READ_BAD.get(name) or r"(?!)", a) for a in args) or (
                    name in ("jq", "awk") and any(re.search(r"\benv\b|ENVIRON|getline|input_filename", a) for a in args)) or (
                    name == "git" and _git_args(args)[:1] in (["config"], ["remote"])):   # 저장소 설정과 원격 주소에는 열쇠가 들 수 있다
                return False
            words, there, k = [], cwd is not None, 0   # there: 이름을 주지 않으면 보는 자리(지금 폴더)를 아는가
            while k < len(args):
                a, k = args[k], k + 1
                if name == "git" and a == "-C" and not words:
                    if k >= len(args) or not mine(args[k]):
                        return False
                    there, k = True, k + 1
                elif a.startswith("-") and len(a) > 1:
                    if ("/" in a or "~" in a) and ("=" not in a or not mine(a.split("=", 1)[1])):
                        return False
                    if name == "find" and words:   # 찾는 조건: 경로 꼴로 적힌 값만 따로 본다
                        if any(re.search(r"[/~]|\.\.", x) and not mine(x) for x in args[k:]):
                            return False
                        break
                elif not re.fullmatch(r"\d+[kKmMbB]?", a):
                    words.append(a)
            if name in _FIND_WORD and not any(a in ("-e", "--regexp", "--expression") for a in args):
                words = words[1:]
            if not words and not there and (name in ("ls", "find", "tree", "du", "git") or (name == "rg" and "|" not in ops)):
                return False
            if name == "git" and there and cwd is None:   # -C 로 준 저장소 안의 이름: 밖으로 나가는 꼴만 아니면 된다
                words = [w for w in words if re.match(r"[/~]", w) or ".." in w.split("/")]
            if not all(mine(a, name not in ("ls", "stat", "du", "basename", "dirname", "tree")) for a in words):
                return False
            seen = True
        elif name not in ("true", "false", ":", "pwd", "date", "sleep", "exit"):
            return False
    return seen


FILERS = {"mkdir", "touch", "cp", "mv", "tee", "ln", "install", "chmod"}
SELF = set()  # 플롭 자신의 주소들 ("127.0.0.1:8787" 등). server.py 가 켜질 때 채운다
PLOP_DIRS = set()  # 플롭 자신의 폴더(코드, 설정, 저장소). 여기를 고치는 것은 허락 설정을 바꿀 수 있으니 매번 묻는다
READ_CMDS = "읽기:터미널에서 읽기만 하는 명령"


def _self_hit(text):
    """글에 플롭 자신의 주소가 보이는가. 주소를 달리 적거나(127.1, 변수) 포트만 적어도 잡는다."""
    if any(h and h in text for h in SELF):
        return True
    ports = set(h.rsplit(":", 1)[1] for h in SELF if ":" in h and h.rsplit(":", 1)[1].isdigit())
    return any(re.search(r"(?<![\w.])%s(?![\w.])" % p, text) for p in ports)


# "플롭 자신 고치기"(plop)로 따로 둘 수 없는 것: 설정·기록 폴더와 권한을 정하는 코드. AI 가 스스로 허락을 넓히지 못하게 늘 system 으로 본다.
GUARD_FILES = ("permissions.py", "autoallow.py", "remember.py", "approve.py")
GUARD_TEXT = re.compile(r"(?<![\w.\-])(permissions|autoallow|remember|approve)\.py\b|(?<![\w.\-])data(/|$|\s|[\"'])")
_CODE_ONLY = threading.local()  # 켜져 있으면 플롭 코드 폴더는 지킬 자리로 치지 않는다 (classify_bash 가 두 번째로 볼 때)


def _plop_data_dirs():
    out = {d for d in PLOP_DIRS if os.path.basename(d) == "data"}
    with oops.quiet():
        out.add(os.path.realpath(config.DATA))
    return out


def _plop_guard(p):
    """플롭 폴더 가운데 늘 묻는 자리인가: 설정·기록(data), 권한을 정하는 코드, 점 파일."""
    if any(p == d or p.startswith(d + os.sep) for d in _plop_data_dirs()):
        return True
    for d in PLOP_DIRS:
        if p == d:
            return False
        if p.startswith(d + os.sep):
            rel = os.path.relpath(p, d).split(os.sep)
            return rel[-1] in GUARD_FILES or any(x.startswith(".") for x in rel)
    return False


def _plop_path(path):
    """플롭 자신의 폴더 안인가. (코드만 보기 상태면 늘 묻는 자리만)"""
    try:
        p = os.path.realpath(os.path.expanduser(str(path)))
    except (TypeError, ValueError):
        return False
    if not any(p == d or p.startswith(d + os.sep) for d in PLOP_DIRS):
        return False
    return _plop_guard(p) if getattr(_CODE_ONLY, "on", False) else True


def plop_code(path):
    """플롭 코드 폴더 안이면서 늘 묻는 자리가 아닌가 ("플롭 자신 고치기" 로 묶을 파일)."""
    if not _plop_path(path):
        return False
    _CODE_ONLY.on = True
    try:
        return not _plop_path(path)
    finally:
        _CODE_ONLY.on = False


def _plop_secret(text):
    """플롭의 설정 파일(토큰이 들어 있을 수 있음)이 얽혔는가."""
    return "config.json" in text and (_plop_text(text) or _plop_path(text))


def _plop_forms(d):
    """플롭 폴더 하나를 글에서 찾을 때 볼 모양들: 전체 경로, ~ 로 줄인 것, 작업 폴더 기준 상대 경로."""
    out, home = [d], os.path.expanduser("~")
    if d.startswith(home + os.sep):
        out.append("~" + d[len(home):])
    with oops.quiet():
        wd = os.path.realpath(config.work_dir())
        if d.startswith(wd + os.sep):
            out.append(d[len(wd) + 1:])
    return out


def _plop_text(text):
    """글에 플롭 자신의 폴더가 보이는가. 이름이 더 이어지는 다른 폴더(plop-ios, plop-v2)는 치지 않는다.
    코드만 보기 상태면 설정·기록 폴더나 권한을 정하는 코드가 보일 때만."""
    code_only = getattr(_CODE_ONLY, "on", False)
    if code_only and GUARD_TEXT.search(text):
        return True
    for d in (_plop_data_dirs() if code_only else PLOP_DIRS):
        for form in _plop_forms(d):
            if form and re.search(re.escape(form) + r"(?![\w.\-])", text):
                return True
    return False


def _file_targets(res, work_dir):
    """명령이 파일을 만들거나 옮기거나 덮어쓰는 자리들. → (실제 경로 목록, 파일 일만 하는 명령인가).
    자리를 알아낼 수 없으면(변수가 섞임, 어느 폴더인지 모름) (None, …)."""
    cwd, out, pure, bad = work_dir, [], True, False

    def put(a):
        nonlocal bad
        if a == "/dev/null":
            return  # 버리는 곳: 파일을 만드는 것이 아니다
        if "$" in a or (cwd is None and not a.startswith(("/", "~"))):
            bad = True
        else:
            out.append(os.path.normpath(os.path.join(cwd or "/", os.path.expanduser(a))))

    for name, args in res["progs"]:
        rest = [a for a in args if not a.startswith("-")]
        if name == "cd":
            if not rest or "$" in rest[0] or (cwd is None and not rest[0].startswith(("/", "~"))):
                cwd = None  # 어느 폴더로 갔는지 모른다
            else:
                cwd = os.path.normpath(os.path.join(cwd or "/", os.path.expanduser(rest[0])))
        elif name in ("mkdir", "touch", "tee"):
            for a in rest:
                put(a)
        elif name == "chmod":  # 실행 표시 붙이기처럼 흔한 것만 파일 고치기로 본다 (그 밖의 chmod 는 Mac 설정 바꾸기)
            if _chmod_ok(args):
                for a in rest[1:]:
                    put(a)
            else:
                pure = False
        elif name in ("cp", "mv", "ln", "install"):
            if len(rest) < 2:
                bad = True
                continue
            put(rest[-1])
            if name == "mv":  # 옮기면 원래 자리에서도 사라진다
                for a in rest[:-1]:
                    put(a)
        elif name == "curl":  # 내려받아 파일로 적는 것
            for k, a in enumerate(args):
                if a in ("-o", "--output") and k + 1 < len(args):
                    put(args[k + 1])
                elif a in ("-O", "--remote-name") or re.match(r"^-[a-zA-Z]*O[a-zA-Z]*$", a):
                    put(".")
        elif name == "wget":
            hit = [args[k + 1] for k, a in enumerate(args) if a in ("-O", "--output-document") and k + 1 < len(args)]
            for a in (hit or ["."]):
                if a != "-":
                    put(a)
        elif not _read_prog(name, args):
            pure = False
    for w in res["writes"]:
        if w != "/dev/null":
            put(w)
    return (None if bad else out), pure


def _sys_path(path, strict=True):
    """고치면 Mac 이나 AI 의 동작 규칙이 바뀌는 자리: 집 폴더의 점 파일, 자동 실행 등록, 시스템 폴더, Claude 설정.
    strict=False 는 프로그램의 인자를 볼 때 쓴다 (/usr, /opt 의 프로그램·자료를 읽기만 하는 일이 흔해서 뺀다)."""
    p = os.path.realpath(os.path.expanduser(str(path)))
    home = os.path.realpath(os.path.expanduser("~"))
    if os.path.dirname(p) == home and os.path.basename(p).startswith("."):
        return True
    if re.search(r"/Library/(LaunchAgents|LaunchDaemons|Preferences)(/|$)|/\.claude/|/\.config/|/\.git/hooks/", p + "/"):
        return True
    roots = ("/etc", "/private/etc", "/System", "/Library") + (("/usr", "/bin", "/sbin", "/opt") if strict else ())
    return any(p == d or p.startswith(d + "/") for d in roots)


def _touches_protected(res, work_dir=None):
    """무언가를 바꾸는 프로그램의 인자에 지켜야 할 자리(Mac 설정 파일, 플롭 자신의 폴더)가 보이는가. (sed -i ~/.zshrc 같은 것)
    상대 경로는 지금 폴더(work_dir 에서 cd 를 따라간 자리)에 붙여 본다. 플롭 폴더 안으로 들어가서(cd) 고치는 것도 잡는다."""
    cwd = work_dir
    for name, args in res["progs"]:
        if name == "cd":
            rest = [a for a in args if not a.startswith("-")]
            if not rest or "$" in rest[0] or (cwd is None and not rest[0].startswith(("/", "~"))):
                cwd = None
            else:
                cwd = os.path.normpath(os.path.join(cwd or "/", os.path.expanduser(rest[0])))
            continue
        if name in QUIET or name in FILERS or _read_prog(name, args):
            continue
        if cwd and _plop_path(cwd):
            return True  # 플롭 폴더 안에서 무언가를 바꾸는 프로그램을 돌린다
        for a in args:
            if "$" in a or a.startswith("-"):
                continue
            if a.startswith(("~", "/", "./", "../")):
                if _sys_path(a, strict=False) or _plop_path(a):
                    return True
            elif cwd and "/" in a and len(a) < 300 and _plop_path(os.path.join(cwd, a)):
                return True
    return False


def _chmod_ok(args):
    rest = [a for a in args if not a.startswith("-")]
    return (len(rest) >= 2 and not any(a.startswith("-") for a in args)
            and bool(re.match(r"^([ugoa]*[+-][rwx]+|[0-7]{3})$", rest[0])) and rest[0] not in ("777", "666"))


def _file_sig(path, work_dir):
    """파일 고치기를 "같은 종류"로 묶는 이름표: 작업 폴더 안은 첫 폴더, 밖은 그 폴더."""
    p = os.path.realpath(os.path.expanduser(path))
    wd = os.path.realpath(work_dir)
    if p.startswith(wd + os.sep):
        return "파일:Work/" + p[len(wd) + 1:].split(os.sep)[0]
    if p == wd:
        return "파일:Work 바로 아래"
    home = os.path.expanduser("~")
    d = os.path.dirname(p)
    return "파일:" + (d.replace(home, "~", 1) if d.startswith(home) else d)


def _where(paths, work_dir):
    shop = os.path.join(work_dir, config.workshop())
    if all(_inside(p, shop) for p in paths):
        return "write_shop"
    return "write_work" if all(_inside(p, work_dir) for p in paths) else "write_out"


def _blocked(text):
    return any(b and str(b) in text for b in config.get().get("blocked_dirs") or [])


WRITE_CODE = re.compile(r"open\([^)]*['\"][wax]|write_text|write_bytes|\.write\(|shutil\.|os\.(?:rename|replace|remove|unlink|makedirs|mkdir|system|chmod|rmdir)"
                        r"|subprocess|Popen|writeFile|appendFile|fs\.(?:write|rename|cp|copy|mkdir|rm|unlink)|>>?\s*\S", re.I)


def _blocked_touch(res, progs, text):
    """운영 서버 폴더를 고칠 수 있는 명령인가 (polish-1210). ls·cat·git log 처럼 읽기만 하거나,
    코드 글 안에 경로가 글자로만 나오는 것(쓰기 호출 없음)은 치지 않는다."""
    names = [str(b) for b in (config.get().get("blocked_dirs") or []) if str(b).strip()]
    hit = lambda s: any(b in str(s) for b in names)
    if any(hit(w) for w in res.get("writes") or []):
        return True
    cd_in = False
    for n, a in progs:
        if n in ("cd", "pushd"):
            cd_in = any(hit(x) for x in a)
            continue
        if _read_prog(n, a):
            continue
        if n in CODERS and any(x in ("-c", "-e", "--eval") for x in a):
            code = " ".join(a)
            if (hit(code) or cd_in) and WRITE_CODE.search(code):
                return True
            continue
        if cd_in or any(hit(x) for x in a):
            return True
    if res.get("heredoc") and WRITE_CODE.search(text):
        return True
    return False


def _inside(path, root):
    path, root = os.path.realpath(os.path.expanduser(path)), os.path.realpath(root)
    return path == root or path.startswith(root + os.sep)


def parts(res):
    """기억할 때 쓰는 이름표 조각: 실제로 무언가를 하는 프로그램들 (읽기만 하는 것과 cd 같은 것은 뺀다)."""
    names = []
    for name, args in res["progs"]:
        if name in QUIET or (name in WRAPPERS and name != "sudo") or _read_prog(name, args):
            continue
        names.append(_sub(name, args))
    return sorted(set(names))


# 끄면 바깥에서 이 컴퓨터에 닿는 길이 끊기는 것들: Claude 앱과 세션, 플롭, 터널, 화면 공유, ssh, 시스템의 뼈대
LIFE = re.compile(r"claude|anthropic|cloudflared|tailscale|screensharing|ARDAgent|RemoteManagement|\bsshd\b|loginwindow|WindowServer|\blaunchd\b|app\.plop\.server", re.I)   # 설정의 launchd_label 도 (_life)


def _life(s):
    s = re.sub(r"/tmp/claude-\d+/", "/tmp/", s)   # Claude 가 일마다 쓰는 임시 자리의 이름일 뿐이다
    if LIFE.search(s):
        return True
    try:
        lab = str(config.get().get("launchd_label") or "")
    except Exception:
        lab = ""
    return bool(lab and lab in s)
KILL_WORD = re.compile(r"(^|[\s;&|(`'\"])(kill(?!\s+-0\b)|pkill|killall|(?<!simctl\s)(?:shutdown|reboot|halt))(\s|$)")   # 살아 있는지 보기와 가상 아이폰 끄기는 아니다
KILL_CODE = re.compile(r"os\.kill|os\.killpg|psutil|process\.kill\(|SIGKILL|SIGTERM|killall|pkill", re.I)
QUIT_SCRIPT = re.compile(r"claude.{0,200}?\bquit\b|\bquit\b.{0,80}?claude|(system events|loginwindow|finder).{0,200}?\b(restart|shut ?down|log ?out|sleep)\b", re.I | re.S)
_OWN = []


@oops.give(None)
def _ps(pid):
    """→ (부모 번호, 명령 줄) 또는 None (그런 프로세스가 없거나 알 수 없음)"""
    out = subprocess.run(["ps", "-p", str(int(pid)), "-o", "ppid=,command="], capture_output=True, text=True, timeout=3).stdout.strip()
    ppid, _, cmd = out.partition(" ")
    return (int(ppid), cmd.strip()) if out else None


def _own_pids():
    """플롭 자신과 플롭을 띄운 윗 프로세스들."""
    if not _OWN:
        pids, pid = {os.getpid()}, os.getpid()
        for _ in range(12):
            info = _ps(pid)
            if not info or info[0] <= 1:
                break
            pid = info[0]
            pids.add(pid)
        _OWN.append(pids)
    return _OWN[0]


def _life_proc(pid):
    """이 번호의 프로세스가 끄면 안 되는 것인가."""
    if pid <= 1 or pid in _own_pids():
        return True
    info = _ps(pid)
    return bool(info and (_life(info[1]) or _plop_text(info[1])))


@oops.give(list)
def _pgrep(args):
    out = subprocess.run(["pgrep"] + args, capture_output=True, text=True, timeout=3).stdout
    return [int(x) for x in out.split() if x.isdigit()]


def kin(args, kids):
    """pkill -P: 이 명령($$)이나 이 명령이 띄운 것의 아래만 끄는가. 번호로 적었으면 그 아래에 끄면 안 되는 것이 없을 때만. (-P 가 없으면 None)"""
    if "-P" not in args[:-1]:
        return None
    up = args[args.index("-P") + 1]
    m = re.match(r"^\$\{?(\w+)\}?$", up)
    return up in ("$$", "$!") or bool(m and m[1] in kids) or up.isdigit() and int(up) > 1 and not any(_life_proc(p) for p in _pgrep(["-P", up]))


def lifeline(res, progs, text, see=None):
    """Claude 앱·세션, 플롭, 바깥 연결을 끊는 명령이거나, 무엇을 끄는지 미리 확인할 수 없는 끄기 명령인가.
    이런 명령은 설정과 상관없이 막는다 (카드로 물어도 사람이 가려내기 어렵고, 한 번 허락하면 바깥에서 되돌릴 길이 끊긴다).
    see: 두 번째 눈(super_look). 번호가 적혀 있지 않으면(kill $(cat x.pid)) 지금 무엇을 가리키는지 찾아본다."""
    if config.get().get("lifeline_guard") is False:
        return False
    kids = res.get("kids") or set()
    for n, a in progs:
        if n == "kill":
            if any(x in ("-l", "-L", "-0") for x in a):
                continue  # 신호 이름 보기, 살아 있는지 보기
            ids, skip, plain_from = [], False, False
            for x in a:
                if skip:
                    skip = False
                elif x == "--":
                    plain_from = True
                elif not plain_from and not ids and x in ("-s", "-n"):
                    skip = True
                elif not plain_from and not ids and x.startswith("-"):
                    pass  # -9, -TERM 같은 신호
                else:
                    ids.append(x)
            rest = [x for x in ids if x != "$!" and not x.startswith("%") and x.strip("${}") not in kids]   # 이 명령 안에서 방금 띄운 내 프로그램은 뺀다
            if not ids or not all(x.isdigit() for x in rest):   # kill -9 -1 처럼 모두 끄거나, 번호가 적혀 있지 않다
                rest = see.kills() if see else None
            if rest is None or any(_life_proc(int(x)) for x in rest):
                return True
        elif n in ("pkill", "killall"):
            if any(x in ("-l", "-d") for x in a) and n == "killall":
                continue  # 끄지 않고 보기만
            if kin(a, kids):
                continue
            a = [v for x in a for v in see.fill(x)] if see else a
            if any("$" in x or "\0" in x for x in a):
                return True
            pats, skip, letters = [], False, ""
            for x in a:
                if skip:
                    skip = False
                elif x in ("-u", "-U", "-g", "-G", "-P", "-t", "-s", "-F", "-c", "-signal"):
                    skip = True
                    pats.append(None)  # 사용자·터미널 단위로 끄는 넓은 조건
                elif re.match(r"^-[a-z]+$", x):
                    letters += x[1:]
                elif not x.startswith("-"):
                    pats.append(x)
            if not pats or None in pats:
                return True
            for pat in pats:
                if _life(pat):
                    return True
                if n == "killall":
                    found = _pgrep((["-i"] if "I" in "".join(a) else []) + ([] if "m" in letters else ["-x"]) + ["--", pat])
                else:
                    found = _pgrep([f for f, c in (("-f", "f"), ("-x", "x"), ("-i", "i")) if c in letters] + ["--", pat])
                if any(_life_proc(pid) for pid in found):
                    return True
        elif n in ("shutdown", "reboot", "halt"):
            return True
        elif n == "pmset" and any(x in ("sleepnow", "displaysleepnow") for x in a):
            return True
        elif n == "launchctl" and any(x in ("bootout", "unload", "remove", "stop", "kill", "disable", "kickstart") for x in a):
            if _life(" ".join(a)) or _plop_text(" ".join(a)):
                return True
        elif n == "networksetup" and any(x in ("-setairportpower", "-setnetworkserviceenabled", "-setv4off") for x in a) and (
                "off" in a or "-setv4off" in a):
            return True
        elif n == "ifconfig" and "down" in a:
            return True
        elif n == "tailscale" and any(x in ("down", "logout") for x in a):
            return True
        elif n == "cloudflared" and any(x in ("uninstall", "delete", "cleanup") for x in a):
            return True
        elif n == "osascript" and QUIT_SCRIPT.search(text):
            return True
    if see:   # 글 어디에 보이는 낱말이 아니라, 정말 돌리는 코드와 셸 글에서 찾는다
        return see.ends()
    names = {p[0] for p in progs}
    if names & CODERS and (res["heredoc"] or any(n in CODERS and any(x in ("-c", "-e", "--eval", "-") for x in a) for n, a in progs)) and KILL_CODE.search(text):
        return True  # 코드 안에서 다른 프로세스를 끄는 것
    if names & SHELLS and (res["heredoc"] or re.search(r"\|\s*(ba|z|da|k)?sh\b", text)) and KILL_WORD.search(text):
        return True  # 셸에 흘려 넣는 글 안의 끄기 명령
    return False


SCRIPT_EXT = re.compile(r"\.(sh|bash|zsh|command|py|js|mjs|cjs|rb|pl|php|applescript|scpt)$", re.I)
RM_WORD = re.compile(r"(^|[\s;&|(`])(rm|rmdir|unlink|shred)\s", re.M)
SCRIPT_FRESH = 24 * 3600  # 이 시간 안에 만들거나 고친 스크립트는 AI 가 방금 쓴 것으로 보고 지우기까지 살핀다


def _scripts(res, progs, work_dir):
    """이 명령이 실행하는 스크립트 파일들의 진짜 경로 (python3 a.py, bash b.sh, ./c.sh). 읽을 수 있는 작은 글 파일만."""
    cands = [h for h in res.get("heads") or [] if "/" in h]
    for n, a in progs:
        if n in CODERS or n in SHELLS:
            if any(x in ("-c", "-e", "--eval", "-m") for x in a):
                continue
            rest = [x for x in a if not x.startswith("-")]
            if rest:
                cands.append(rest[0])
    out = []
    for c in cands:
        if "$" in c or len(c) > 400:
            continue
        p = os.path.realpath(os.path.join(work_dir or "/", os.path.expanduser(c)))
        with suppress(OSError):
            if os.path.isfile(p) and os.path.getsize(p) <= 512 * 1024 and p not in out:
                out.append(p)
    return out[:6]


SHELL_KILL = re.compile(r"(^|[;&|(]|\bthen|\bdo|\belse|\bsudo|\bxargs(\s+-\S+)*)\s*(kill|pkill|killall|shutdown|reboot|halt)(\s|$)")
# 코드 파일 안에서 다른 프로세스를 끄는 호출 (살아 있는지만 보는 os.kill(pid, 0), 신호 이름만 적은 줄, 내 자식을 끄는 p.kill() 은 치지 않는다)
CODE_KILL = re.compile(r"os\.kill\((?!.*,\s*0\s*\))|os\.killpg\(|process\.kill\(|\b(pkill|killall)\b|[\"'\[(,]\s*[\"']?kill[\"']?\s*[,\s]\s*[\"'-]")
WIDE_KILL = re.compile(r"\bkill\s+(-\S+\s+)*-1\b|\bpkill\s+-[uU]\b|\b(shutdown|reboot|halt)\b\s+-|pmset\s+sleepnow")


def _own_tool(path):
    """plop 자신의 코드이거나 고치기 사본 속 원본과 똑같은 파일인가 (polish-1210).
    이런 파일은 AI 가 방금 쓴 스크립트가 아니니 '최근에 고친 스크립트 안의 지우기'로 막지 않는다(worksite.py 를 '지우기'로 막던 것)."""
    with suppress(OSError, ValueError):
        p = os.path.realpath(path)
        if _inside(p, SELF_DIR) and not _inside(p, os.path.join(SELF_DIR, "data")):
            return True
        m = re.search(r"/(?:plop-고치기사본/\d+/%s|plop-일자리/\d+/[^/]+)/(.+)$" % oldnames.BOX_RE, p)
        if m and not m.group(1).startswith("data/"):
            return kept(p, m.group(1))
    return False


def _git_out(d, *args):
    """훅·설정에 적힌 프로그램을 돌리지 않는 git 보기 하나의 답. 안 되면 None"""
    with suppress(OSError, ValueError, subprocess.SubprocessError):
        got = subprocess.run(["git", "--no-pager", "-c", "core.fsmonitor=false", "-c", "log.showSignature=false", "-C", d, *args], capture_output=True, timeout=5,
                             env=dict(os.environ, GIT_NO_LAZY_FETCH="1", GIT_ALLOW_PROTOCOL="none"))   # 없는 것을 받아 오느라 바깥에 닿거나 딴 프로그램을 띄우지 않는다
        return None if got.returncode else got.stdout
    return None


def kept(path, name):
    """plop 의 name 과 글자까지 같은가. 원본이 그사이 앞서 갔으면(고치기 사본은 그 앞에서 갈라져 나왔다) 원본의 지난 판과 같은 것도 본다."""
    with suppress(OSError):
        with open(path, "rb") as f:
            body = f.read()
        with suppress(OSError):
            with open(os.path.join(SELF_DIR, name), "rb") as f:
                if f.read() == body:
                    return True
        blob = hashlib.sha1(b"blob %d\0" % len(body) + body).hexdigest()
        return bool(_git_out(SELF_DIR, "log", "-1", "--format=%h", "--find-object=" + blob, "HEAD", "--", name))
    return False


def was(path, job=None):
    """이 일이 시작하기 전에 원본에 들어 있던 그 파일의 글. 없거나 plop 이 뜬 작업 자리가 아니면 None.
    작업 자리를 새로 뜨면 파일의 고친 때가 모두 방금이 되어, AI 가 쓰지 않은 코드까지 방금 쓴 것으로 보였다.
    커밋 날짜는 AI 가 지어낼 수 있어서, 자리를 뜰 때 plop 이 적어 둔 커밋(base)에서만 거슬러 본다."""
    since, p = SINCE(job) if job else None, os.path.realpath(path)
    if not since:
        return None
    import worksite
    for s in worksite.load(job)["sites"]:
        d = os.path.realpath(s.get("dir") or "/")
        if s.get("base") and s.get("origin") and p.startswith(d + os.sep):
            name = os.path.relpath(p, d)
            rev = (_git_out(s["origin"], "rev-list", "-1", "--min-age=%d" % since, s["base"], "--", ":(top,literal)" + name) or b"").decode().strip()
            text = _git_out(s["origin"], "cat-file", "blob", "%s:%s" % (rev, name)) if rev else None
            return None if text is None else text.decode("utf-8", "replace")
    return None


def script_cat(path):
    """스크립트 파일 속에 든 것으로 본 종류: "lifeline"(Claude·플롭·바깥 연결을 끔) | "system"(다른 프로그램을 끔, 플롭 자신을 건드림)
    | "delete"(방금 쓴 스크립트 안의 지우기) | None(따로 볼 것 없음). 읽지 못하면 None.
    자기가 띄운 프로그램만 끄는 셸 스크립트(PID=$!; … kill $PID)는 따로 묻지 않는다."""
    try:
        with open(path, "rb") as f:
            raw = f.read(512 * 1024)
        if b"\0" in raw[:4096]:
            return None
        body = raw.decode("utf-8", "replace")
        fresh = time.time() - os.path.getmtime(path) < SCRIPT_FRESH
    except OSError:
        return None
    if KEYBOX.search(body):   # vault-1210 파일로 써서 돌려도 키 보관소 열기는 막는다
        return "keybox"
    guard = config.get().get("lifeline_guard") is not False
    shell = bool(re.search(r"\.(sh|bash|zsh|command)$", path, re.I)) or bool(re.match(r"#!\s*\S*(/|env\s+)(ba|z|da|k)?sh\b", body))
    pat = SHELL_KILL if shell else CODE_KILL
    kills = [l for l in body.splitlines() if pat.search(l) and not l.lstrip().startswith(("#", "//"))]
    if guard and (QUIT_SCRIPT.search(body) or any(_life(l) or WIDE_KILL.search(l) for l in kills)):
        return "lifeline"
    asks = bool(kills)
    if shell and kills:
        res = scan(body)
        if res is not None:   # 읽어 낼 수 있으면 실제로 무엇을 끄는지 본다: 자기가 띄운 것만 끄면 묻지 않는다
            progs = [(n, a) for n, a in res["progs"]]
            names = {n for n, _ in progs}
            asks = bool(names & {"pkill", "killall", "shutdown", "reboot", "halt"}) or (guard and lifeline(res, progs, body)) or (
                not guard and "kill" in names)
    if asks or _self_hit(body) or _plop_text(body):
        return "system"
    if fresh and not _own_tool(path) and (RM_WORD.search(body) or DEL_CODE.search(body)):
        return "delete"
    return None


PLOP_EASY = {"read_work", "read_out", "write_shop", "write_work", "write_out", "command"}


def _own_shot(command, work_dir):
    """plop 이 결과를 살펴보려고 자기 도구(tools/appshot.mjs)로 화면만 찍는 명령인가.
    도구 글 안의 'data' 라는 말 때문에 "Mac 설정을 바꾸거나 프로그램을 꺼도 될까요"로 묻던 것을 거른다.
    Super 의 엄격한 검사(super_routine)를 그대로 쓰고, 다른 명령이 하나라도 섞이면 예전대로 묻는다."""
    res = scan(command)
    if not res or {n for n, _ in res["progs"]} - {"node", "cd"} or not any(n == "node" for n, _ in res["progs"]):
        return False
    work_dir = work_dir or "/"
    for n, args in res["progs"]:   # 찍은 사진을 plop 폴더 안에 두는 것은 예전대로 묻는다
        for x in args[1:] if n == "node" else args:
            q = os.path.realpath(os.path.join(work_dir, os.path.expanduser(x)))
            if any(_inside(q, d) for d in PLOP_DIRS):
                return False
    if any(_inside(os.path.realpath(os.path.join(work_dir, w)), d) for w in res["writes"] for d in PLOP_DIRS):
        return False
    tool = os.path.join(SELF_DIR, "tools", "appshot.mjs")
    if len(res["progs"]) == 1 and not res["writes"] and res["progs"][0][1] in ([tool, "-h"], [tool, "--help"]):
        return True   # 쓰는 법만 본다
    from super_routine import routine
    return routine("system", "Bash", {"command": command}, work_dir)


_ARG = r"""(?:'[^']*'|"[^"$`\\]*"|[\w가-힣./~:=@%+,-]+)"""   # 속에서 다른 명령을 돌릴 수 없는 인자


def _plain_tools(command):
    """plop 이 AI 에게 쓰라고 준 자기 도구를 부르는 자리를 이름만 남긴 글: 찍기, 자기 자리 열기, 조사하기, plop 도구 부르기(한도와 권한은 서버가 지킨다).
    도구를 고치거나 옮기는 자리의 경로는 그대로 남는다."""
    forms = "|".join(sorted(map(re.escape, _plop_forms(SELF_DIR)), key=len, reverse=True))
    end = r"(?=[\s;&|\"')]|$)"
    tool = lambda rel: "(?:([\"'])(?:%s)/%s\\%%d|(?:%s)/%s%s)" % (forms, rel, forms, rel, end)
    text = re.sub(r"(?<![\w./-])node\s+" + tool(r"tools/appshot\.mjs") % 1, "appshot", command or "")
    text = re.sub(r"(?<![\w./-])python3?\s+" + tool(r"worksite\.py") % 1 + r"\s+(?:open|status)(?:[ \t]+" + _ARG + ")*", "true", text)
    if mode("web") == "allow":   # 인터넷에서 찾고 읽기만 한다. 그림은 seek.py 가 제 폴더에만 둔다
        alone = lambda m: "true" if re.search(r"(?:^|[\n;&|(])\s*$", m.string[:m.start()]) and not re.search(r"\bPYTHON\w*=", m.string) else m.group(0)   # 앞에 환경 변수가 붙으면 다른 코드를 부를 수 있다
        text = re.sub(r"(?<![\w./-])python3?\s+" + tool(r"seek\.py") % 1 + r"\s+(?:find|read|pics)(?:[ \t]+" + _ARG + ")*(?=\\s*(?:$|[\\n;&|)<>]|\\d>))", alone, text)
    return re.sub(r"(?:(?<![\w./-])(?:PLOP_URL|PLOP_JOB|PLOP_TOKEN)=" + _ARG + r"[ \t]+)*(?<![\w./-])python3?\s+" + tool(r"tools/plop_mcp\.py") % 1
                  + r"\s+call\s+plop_(?:job|stop|later|delegate|ask_thread|notify)(?:[ \t]+" + _ARG + ")*", "true", text)


def _closer():
    """Super 면 한 번 더 자세히 볼 눈(super_look). 불러오지 못하면 첫 번째 눈대로 묻는다."""
    try:
        if _pm().effective() != "super":
            return None
        import super_look
        return super_look
    except Exception as e:
        oops.note(e)
        return None


CLOSER = ("system", "secret", "servers", "delete", "send")   # Super 에서 한 번 더 자세히 볼 종류


def classify_bash(command, work_dir, auto_ok=False, kind="명령", own=(), cwd=None, job=None):
    """터미널 명령의 종류를 정한다. Super 에서 조심할 종류로 나오면 정말 그런 일을 하는지 한 번 더 본다."""
    cat, sigs = _first_look(command, work_dir, auto_ok, kind, own, cwd)
    look = _closer()
    if not look:
        return cat, sigs
    try:
        text = _plain_tools(command)
        cat2, sigs2 = _classify_bash(look.read(text)[0], work_dir, auto_ok, kind, own, cwd, look, job)
        return (cat2, sigs2) if cat in (*CLOSER, "keybox", "lifeline") or cat2 in (*CLOSER, "keybox", "lifeline") else (cat, sigs)   # 순하게 본 것은 올리기만 한다
    except Exception as e:
        oops.note(e)
        return cat, sigs


def _first_look(command, work_dir, auto_ok=False, kind="명령", own=(), cwd=None):
    """플롭 코드 폴더 때문에만 system 이 된 것은 "hub"(플롭 자신 고치기)로 돌린다."""
    cat, sigs = _classify_bash(command, work_dir, auto_ok, kind, own, cwd)
    # keybox 도 본다: --js 안의 ">"("=>", "a > b")를 plop 폴더에 쓰는 것으로 잘못 읽어 말없이 막던 것
    if cat in ("system", "keybox") and PLOP_DIRS:
        if _own_shot(command, work_dir):
            return "read_work", None   # 만든 것을 열어 보고 사진만 남긴다: 작업 폴더 안 읽기와 같다
        plain = _plain_tools(command)   # 도구가 plop 폴더에 있을 뿐이다: 그 이름을 빼고 무엇을 하는 명령인지 본다(plop 주소나 다른 plop 파일이 보이면 그대로 묻는다)
        if plain != command:
            cat2, sigs2 = _classify_bash(plain, work_dir, auto_ok, kind, own, cwd)
            if cat2 not in ("system", "keybox"):
                return cat2, sigs2
    if cat != "system" or not PLOP_DIRS:
        return cat, sigs
    _CODE_ONLY.on = True  # 플롭 코드 폴더를 지킬 자리에서 빼고 다시 본다: 그래도 남는 위험(sudo, 끄기, data, 플롭 주소)이 있으면 system 그대로
    try:
        cat2, _ = _classify_bash(command, work_dir, auto_ok, kind, own, cwd)
    finally:
        _CODE_ONLY.on = False
    return ("hub", None) if cat2 in PLOP_EASY else (cat, sigs)


def _classify_bash(command, work_dir, auto_ok=False, kind="명령", own=(), cwd=None, look=None, job=None):
    """터미널 명령의 종류를 정한다. → (종류, 기억용 이름표 목록 또는 None)
    이름표가 None 이면 "처음 한 번만 묻기"여도 기억하지 못해 매번 묻는다.
    auto_ok: 예전 규칙(autoallow.check)으로 이미 통과되는 명령인가 (작업 폴더 안 읽기, 작업실 안 쓰기).
    look: 두 번째 눈(super_look). 있으면 지우기·비밀·운영 서버·관리자·보내기를 이름이 아니라 정말 하는 일로 정한다."""
    res = scan(command, loose=bool(look))
    text = command or ""
    see = look.Look(text, res, work_dir, cwd, job) if look else None
    if KEYBOX.search(text) and (not see or see.keys()):   # vault-1210
        return "keybox", None
    if _self_guard() and SELF_DIR in text and SELF_WRITE.search(text):   # vault-1210 2 설치판: plop 코드 고치기
        return "keybox", None
    if res is None:  # 읽어 낼 수 없으면 글자만 보고 조심스러운 쪽으로
        if KILL_WORD.search(text) and config.get().get("lifeline_guard") is not False:
            return "lifeline", None
        if re.search(r"(^|[\s;&|(])(rm|rmdir|unlink|shred)\s", text):
            return "delete", None
        if see.secret() if see else SECRET.search(text):
            return "secret", None
        if _blocked(text):
            return "servers", None
        if see.system() if see else (
                re.search(r"(^|[\s;&|(])(sudo|chmod|chown|kill|pkill|killall)\s", text) or _self_hit(text) or _plop_text(text)):
            return "system", None
        return "unclear", None
    progs = [(n, _git_args(a) if n == "git" else a) for n, a, *_ in (see.steps if see else res["progs"])]
    names = {p[0] for p in progs}
    plain = lambda a: [x for x in a if not x.startswith("-")]
    if lifeline(res, progs, text, see):
        return "lifeline", None
    inner = [script_cat(p) for p in _scripts(res, progs, work_dir)]  # 실행하는 스크립트 파일의 속도 본다 (파일로 써서 돌리는 길)
    if "keybox" in inner:
        return "keybox", None
    if "lifeline" in inner:
        return "lifeline", None
    if see.deletes() if see else (
            names & DELETE or any(n == "find" and "-delete" in a for n, a in progs) or any(n == "git" and plain(a)[:1] == ["clean"] for n, a in progs)):
        return "delete", None
    if see.secret() if see else any(_secret_word(w) for w in _path_words(res)) or _plop_secret(text):
        return "secret", None
    if see.servers() if see else _blocked(text) and _blocked_touch(res, progs, text):
        return "servers", None
    ro = readonly(command, res)
    if "delete" in inner and not see:
        return "delete", None  # 방금 쓴 스크립트 안에서 지운다: 지우기 설정을 따른다
    if see.system() if see else "system" in inner:
        return "system", None  # 스크립트 안에서 다른 프로그램을 끄거나 플롭 자신을 건드린다: 매번 묻는다
    web_send = any(n in WEB and any(x in ("-d", "--data", "--data-binary", "--data-raw", "--data-urlencode", "-F", "--form", "-T", "--upload-file", "--json")
                                    or re.match(r"^-X(POST|PUT|PATCH|DELETE)$", x) or (x in ("POST", "PUT", "PATCH", "DELETE") and "-X" in a) for x in a)
                   for n, a in progs)
    web_only = bool(names & WEB) and all(_read_prog(n, a) or n in WEB for n, a in progs) and all(w == "/dev/null" for w in res["writes"])
    if not see and _self_hit(text) and not (ro or (web_only and not web_send)):
        return "system", None  # 플롭 자신의 설정이나 허락을 바꿀 수 있는 명령은 매번 묻는다
    if not see and _plop_text(text) and not ro:
        return "system", None  # 플롭 자신의 코드와 설정 파일
    code = names & CODERS and (res["heredoc"] or any(n in CODERS and any(x in ("-c", "-e", "--eval", "-") for x in a) for n, a in progs))
    if not see and code and DEL_CODE.search(text):
        return "delete", None  # 코드 안에서 지우는 것도 지우기다
    if not see and (any(n == "git" and plain(a)[:1] == ["reset"] and "--hard" in a for n, a in progs)
            or any(n == "git" and plain(a)[:1] in (["checkout"], ["restore"]) and ("." in a or "--" in a) for n, a in progs)
            or any(n == "rsync" and any(x.startswith("--delete") or x == "--remove-source-files" for x in a) for n, a in progs)):
        return "delete", None  # 고친 것을 되돌릴 수 없게 버리는 것
    if not see and (any(n == "git" and plain(a)[:2] in (["stash", "drop"], ["stash", "clear"]) for n, a in progs)
            or any(n == "git" and plain(a)[:1] == ["branch"] and ("-D" in a or "--delete" in a or "-d" in a) for n, a in progs)):
        return "delete", None
    targets, pure = _file_targets(res, work_dir)
    simple_chmod = "chmod" in names and not any(n == "chmod" and not _chmod_ok(a) for n, a in progs)
    if not see and not ro and ((names & SYSTEM) - ({"chmod"} if simple_chmod else set()) or any(n in ("launchctl", "defaults") and not _read_prog(n, a) for n, a in progs)):
        sigs = _tweak(res, progs) if targets == [] and not _touches_protected(res, work_dir) else None
        return ("tweak", sigs) if sigs else ("system", None)
    if not see and targets and any(_plop_path(t) or _sys_path(t) for t in targets):
        return "system", None  # Mac 을 켤 때 읽는 파일, 자동 실행 등록, AI 의 금지 규칙, 플롭 자신의 폴더에 쓰는 것
    if not see and not ro and _touches_protected(res, work_dir):
        return "system", None
    if names & SHELLS and (res["heredoc"] or re.search(r"\|\s*(ba|z|da|k)?sh\b\s*(-s\b)?\s*($|[;&|])", text)):
        return "unclear", None  # 글로 적은 명령을 셸에 흘려 넣는다: 무엇을 하는지 미리 알 수 없다
    if code and RUN_CODE.search(text):
        return "unclear", None  # 코드 안에서 다른 명령을 실행한다: 무엇을 하는지 미리 알 수 없다
    if (any(n in INSTALLERS and plain(a)[:1] and plain(a)[0] in ("install", "add", "i", "upgrade", "tap") for n, a in progs) or "npx" in names
            or re.search(r"\bcurl\b[^|]*\|\s*(ba|z)?sh\b", text) or re.search(r"\bclaude\s+(mcp\s+add|plugin)", text)
            or re.search(r"-m\s+pip\s+install\b", text)):
        return "install", _legacy(text, "설치")
    hosts = sorted(set(m.group(2) for n, a in progs if n in WEB for x in a
                       for m in [re.match(r"^(https?://)?((?:[A-Za-z0-9-]+\.)+[A-Za-z0-9-]+|localhost)(:\d+)?(/|$|\?)", x)] if m))
    local = see.local() if see else bool(hosts) and all(h in ("127.0.0.1", "localhost", "0.0.0.0") for h in hosts)
    if (names & SEND or any(n == "git" and plain(a)[:1] == ["push"] for n, a in progs)
            or any(n == "rsync" and any(re.search(r"^[\w.@-]+:", x) for x in a) for n, a in progs)
            or any(n == "gh" and " ".join(plain(a)[:2]) in ("pr create", "issue create", "release create", "pr merge", "pr comment", "issue comment") for n, a in progs)
            or (web_send and not local)):
        return "send", _send_sigs(res, progs, hosts)
    if names & WEB and not local and (see.carries() if see else any(_carries(x, res["vars"]) for n, a in progs if n in WEB for x in a)):
        return "send", None  # 주소에 다른 명령의 결과나 알 수 없는 변수를 끼워 넣으면 내용이 바깥으로 나갈 수 있다
    if ("cliclick" in names or ("osascript" in names and PRESS_SCRIPT.search(text))
            or (names & CODERS and PRESS_CODE.search(text))):
        return "press", None  # 화면을 누르거나 글자를 넣는 것은 기억하지 않고 늘 묻는다
    if names & APPS and not ro:
        return "apps", ["화면:" + _sub(n, a) for n, a in progs if n in APPS]
    if web_only and not web_send and (not targets or all(_inside(t, os.path.join(work_dir, config.workshop())) for t in targets)):
        if local:
            return ("read_work" if auto_ok else "read_out"), [READ_CMDS]
        return "web", ["명령:웹 읽기 " + h for h in hosts] or None
    if auto_ok:
        return ("read_work", None) if ro else ("write_shop", sorted(set(_file_sig(t, work_dir) for t in targets or [])) or None)
    if ro:
        if _reads_own(text, res, work_dir, own, cwd):   # 맡은 폴더 안 읽기와 GitHub 보기는 묻지 않는다
            return ("tools_read" if "gh" in names else "read_work"), None
        return "read_out", [READ_CMDS]
    if web_send and local and web_only:
        return "command", ["명령:내 Mac 안의 서버(%s)에 보내기" % ", ".join(hosts)]  # LM Studio 같은 내 컴퓨터의 서버
    if targets is None:
        return "write_out", None  # 어디에 쓰는지 알아낼 수 없다: 기억하지 않고 묻는다
    ps = [x for x in parts(res) if x.split(" ")[0] not in FILERS and x not in ("curl", "wget")]
    if targets:
        if not see and any(SECRET.search(t) for t in targets):
            return "secret", None
        where = _where(targets, work_dir)
        sigs = sorted(set(_file_sig(t, work_dir) for t in targets))
        if pure and not ps:
            return where, sigs
        # 파일도 쓰고 다른 프로그램도 돌린다: 둘 가운데 더 조심스러운 쪽 설정을 따른다
        rank = {"allow": 0, "remember": 1, "ask": 2, "block": 3}
        cat = where if rank.get(mode(where), 2) > rank.get(mode("command"), 2) else "command"
        return cat, sigs + ["명령:" + x for x in ps]
    return "command", (["명령:" + x for x in ps] if ps else None)


# 2026-11-28 사용자 "맥 설정을 바꾸거나 프로그램 끄는 것 허락이 너무 많아": 아래 셋만으로 된 명령은 대상마다 이름표를 붙여 처음 한 번만 묻는다.
# Claude·플롭·바깥 연결을 끄는 것은 이 앞의 lifeline 에서 이미 막혔다. sudo, 권한·절전·네트워크, 자동 실행 등록은 그대로 system(매번 묻기).
TWEAK_LAUNCH = {"kickstart", "stop", "start"}
TWEAK_NO_DOMAIN = re.compile(r"^/|loginwindow|screensaver|screensharing|RemoteDesktop|\balf\b|security|sudoers|SoftwareUpdate|LaunchServices", re.I)
SIGNALS = re.compile(r"^-(\d+|[A-Z]+|SIG[A-Z]+)$")


def _tweak(res, progs):
    """번호로 프로그램 끄기, 이름으로 끄기, defaults 값 바꾸기, 늘 켜 둔 프로그램 켜고 멈추기만으로 된 명령이면 기억용 이름표들. 아니면 None."""
    if config.get().get("lifeline_guard") is False:
        return None  # 지킴이를 꺼 두었으면 Claude·플롭을 끄는 것도 여기 올 수 있으니 기억하지 않는다
    kids, sigs = res.get("kids") or set(), []
    for n, a in progs:
        if _read_prog(n, a):
            continue
        plain = [x for x in a if not x.startswith("-")]
        if n == "kill":
            skip = False
            for x in a:
                m = re.match(r"^\$\{?([A-Za-z_][A-Za-z0-9_]*)\}?$", x)
                if skip:
                    skip = False
                elif x in ("-s", "-n"):
                    skip = True
                elif SIGNALS.match(x):
                    pass
                elif x == "$!" or x.startswith("%") or (m and m.group(1) in kids):
                    sigs.append("Mac:이 명령이 띄운 프로그램 끄기")
                elif x.isdigit():
                    info, nm = _ps(int(x)), _proc_name(int(x))
                    if not nm or not info or _blocked(info[1]):
                        return None  # 무엇인지 모르거나 운영 서버 폴더에서 도는 것이면 기억하지 않는다
                    # shortcut: 이름이 같은 다른 프로그램(예: python3 server.py)도 같은 허락으로 통한다, 겹쳐서 문제가 되면 실행 폴더까지 이름표에 넣기
                    sigs.append("Mac:%s 끄기" % nm)
                else:
                    return None
        elif n in ("pkill", "killall"):
            if not plain or any(x.startswith("-") and not SIGNALS.match(x) for x in a) or any("$" in x for x in a):
                return None  # -f, -u 처럼 넓게 고르는 조건은 매번 묻는다
            sigs += ["Mac:%s 끄기" % x for x in plain]
        elif n == "defaults" and plain[:1] in (["write"], ["delete"]):
            dom = "NSGlobalDomain" if any(x in ("-g", "-globalDomain") for x in a) else (plain[1] if len(plain) > 1 else "")
            if not dom or "-currentHost" in a or TWEAK_NO_DOMAIN.search(dom) or _life(dom) or _plop_text(dom):
                return None
            sigs.append("Mac:%s 설정 바꾸기" % dom)
        elif n == "launchctl" and plain[:1] and plain[0] in TWEAK_LAUNCH and len(plain) == 2:
            lab = plain[1].rsplit("/", 1)[-1]
            if _life(lab) or _plop_text(lab) or _blocked(lab):
                return None
            sigs.append("Mac:%s 켜고 멈추기" % lab)
        else:
            return None
    return sorted(set(sigs)) or None


def _carries(arg, known):
    """이 인자가 다른 명령의 결과나, 값이 무엇인지 알 수 없는 변수를 싣고 있는가. (적힌 값을 도는 반복문 변수는 괜찮다)"""
    if "$(" in arg or "`" in arg or "/dev/fd/" in arg:
        return True
    for m in re.finditer(r"\$(\{)?([A-Za-z_][A-Za-z0-9_]*|.)", arg):
        if m.group(2) not in known:
            return True
    return False


def _send_sigs(res, progs, hosts):
    """보내기를 기억할 이름표: 무엇으로 어디에 보내는지. 함께 돌리는 다른 프로그램은 따로 이름표를 붙인다. 알 수 없으면 None(매번 묻기)."""
    plain = lambda a: [x for x in a if not x.startswith("-")]
    out, used = [], set()
    for n, a in progs:
        r = plain(a)
        if n in ("ssh", "telnet", "nc", "ncat", "mail", "sendmail", "mailx", "ftp"):
            return None  # 다른 컴퓨터에 들어가 명령을 내리거나 메일을 보내는 것은 기억하지 않는다
        if n == "git" and r[:1] == ["push"]:
            out.append("보내기:git push " + (r[1] if len(r) > 1 else "origin"))
            used.add("git push")
        elif n == "gh" and len(r) >= 2 and r[0] in ("pr", "issue", "release"):
            out.append("보내기:gh %s %s" % (r[0], r[1]))
            used.add("gh " + r[0])
        elif n in ("scp", "sftp", "rsync"):
            hs = sorted(set(m.group(1) for x in a for m in [re.match(r"^(?:[\w.-]+@)?([\w.-]+):", x)] if m))
            if not hs:
                return None
            out += ["보내기:%s → %s" % (n, h) for h in hs]
            used.add(n)
        elif n in WEB:
            if not hosts:
                return None
            out += ["보내기:%s → %s" % (n, h) for h in hosts]
            used.add(n)
    if not out:
        return None
    return sorted(set(out)) + ["명령:" + x for x in parts(res) if x not in used and x.split(" ")[0] not in FILERS]


@oops.give(None)
def _legacy(text, kind):
    """설치와 보내기는 무엇을, 어디로까지 같아야 같은 종류다 (remember.py 의 예전 이름표를 그대로 쓴다)."""
    sig = remember._bash(text, kind)
    return [sig] if sig else None


PRESS_WORDS = {"click", "dblclick", "press", "tap", "drag", "type", "fill", "key", "keys", "keyboard", "input", "form", "upload", "evaluate", "script",
               "javascript", "batch", "hold", "write", "paste", "submit", "dialog", "menu", "applescript", "run", "execute", "option"}
LOOK_WORDS = {"screenshot", "zoom", "wait", "cursor", "position", "scroll", "move", "read", "get", "find", "list"}
PRESS_SCRIPT = re.compile(r"\b(click|keystroke|key code|key down|key up|perform action|set value|pick)\b", re.I)
PRESS_CODE = re.compile(r"pyautogui|pynput|CGEventPost|CGEventCreate|cliclick", re.I)


def presses(tool_name, ti):
    """화면을 다루는 도구의 이 동작이 누르기나 글자 넣기인가 (보기, 찍기, 페이지 열기는 아니다)."""
    act = tool_name.split("__")[-1].lower()
    toks = set(re.split(r"[^a-z]+", act)) - {""}
    if toks & PRESS_WORDS or ("mouse" in toks and toks & {"down", "up"}):
        return True
    if act in ("computer", "computer_use", "browser", "desktop") or not toks:  # 동작을 입력으로 받는 도구
        inner = str((ti or {}).get("action") or "").lower()
        itoks = set(re.split(r"[^a-z]+", inner)) - {""}
        return not inner or bool(itoks & PRESS_WORDS) or not (itoks & LOOK_WORDS)
    return False


def _mcp_shell(tool_name, ti, work_dir, auto_ok, own=()):
    """연결된 도구가 사실은 터미널 명령을 돌리거나, 파일을 쓰거나, 프로세스를 끄는 것이면 그 일의 종류로 본다
    (Desktop Commander 의 start_process, write_file, kill_process 같은 것). 해당 없으면 None."""
    act = tool_name.split("__")[-1].lower()
    cmd = ti.get("command")
    if isinstance(cmd, str) and cmd.strip() and re.search(r"process|exec|shell|run|terminal|bash|command|ssh|script", act):
        cat, _ = classify_bash(cmd, work_dir, auto_ok, own=own)
        return cat, None  # 도구를 거친 명령은 이름표로 기억하지 않는다
    if re.search(r"kill|terminate|stop_process", act):
        pid = ti.get("pid")
        guard = config.get().get("lifeline_guard") is not False
        if guard and (not str(pid).isdigit() or _life_proc(int(pid))):
            return "lifeline", None
        nm = _proc_name(int(pid)) if str(pid).isdigit() else ""
        return ("tweak", ["Mac:%s 끄기" % nm]) if guard and nm else ("system", None)
    if re.search(r"interact|send_input|repl(?!y)", act):   # 메일 답장(reply)은 REPL 이 아니다
        return "unclear", None  # 돌고 있는 프로그램에 글을 흘려 넣는다: 무엇을 하는지 미리 알 수 없다
    if re.search(r"set_config|config_value", act):
        return "system", None
    path = ti.get("path") or ti.get("file_path") or ti.get("destination") or ti.get("source")
    if isinstance(path, str) and path and re.search(r"write|edit|create|move|delete|remove|rename|append", act):
        if re.search(r"delete|remove", act):
            return "delete", None
        cat, sigs = classify("Write", {"file_path": os.path.expanduser(path)}, work_dir, auto_ok)
        dest = ti.get("destination")
        if isinstance(dest, str) and dest and dest != path:
            cat2, _ = classify("Write", {"file_path": os.path.expanduser(dest)}, work_dir, auto_ok)
            rank = ["write_shop", "write_work", "write_out", "hub", "servers", "secret", "system"]
            if cat2 in rank and (cat not in rank or rank.index(cat2) > rank.index(cat)):
                cat = cat2
            sigs = None
        return cat, sigs
    if isinstance(path, str) and path and re.search(r"read|list|info|search|get_file", act):
        return classify("Read", {"file_path": os.path.expanduser(path)}, work_dir, auto_ok, own=own)
    return None


def classify(tool_name, tool_input, work_dir, auto_ok=False, kind="명령", own=(), cwd=None, job=None):
    """허락 요청의 종류. → (종류, 이름표 목록 또는 None)
    own: 그 일이 맡은 프로젝트의 폴더들. 그 안을 읽는 것은 작업 폴더 안 읽기와 같다. cwd: 명령이 도는 자리(모르면 None). job: 묻는 일의 번호."""
    ti = tool_input if isinstance(tool_input, dict) else {}
    if tool_name == "Bash":
        return classify_bash(str(ti.get("command") or ""), work_dir, auto_ok, kind, own, cwd, job)
    path = ti.get("file_path") or ti.get("notebook_path") or ti.get("path")
    if tool_name in ("Read", "Glob", "Grep", "LS", "NotebookRead", "Edit", "MultiEdit", "NotebookEdit", "Write"):
        p = str(path or "")
        if p and (re.search(r"/Library/Keychains/", p) or (tool_name not in ("Read", "Glob", "Grep", "LS", "NotebookRead")
                                                         and re.search(r"(^|/)bin/plop-keyhelper$|(^|/)tools/keyhelper/", p))):
            return "keybox", None   # vault-1210 열쇠고리 파일 읽기, 보관소 도우미 바꿔치기·고치기
        if p and tool_name not in ("Read", "Glob", "Grep", "LS", "NotebookRead") and _self_guard() and _under_self(p):
            return "keybox", None   # vault-1210 2 설치판: 일 AI 가 plop 자신의 코드를 고치지 않음
        if p and (SECRET.search(p) or _plop_secret(p)):
            look = _closer()
            if not look or look._hides(p) or _plop_secret(p) and not look._config_plain():
                return "secret", None
        if p and _blocked(p):
            return "servers", None
        if tool_name in ("Read", "Glob", "Grep", "LS", "NotebookRead"):
            if p and any(_inside(p, d) for d in (work_dir, *own)):
                return "read_work", None
            root = remember._read_root(p)
            return "read_out", (["읽기:" + root] if root else None)
        if not p:
            return "write_out", None
        look = _closer() if _sys_path(p) or _plop_path(p) and not plop_code(p) else None
        if _sys_path(p) and not (look and not look._sys(p)):
            return "system", None
        if _plop_path(p) and not (look and not look._guard(p)):
            return ("hub" if plop_code(p) else "system"), None
        return _where([p], work_dir), [_file_sig(p, work_dir)]
    if tool_name == "WebFetch":
        m = re.match(r"^https?://([A-Za-z0-9.-]+)", str(ti.get("url") or ""))
        return "web", (["명령:웹 읽기 " + m.group(1)] if m else None)
    if tool_name == "WebSearch":
        return "web", ["명령:웹 찾기"]
    if tool_name.startswith("mcp__"):
        low = tool_name.lower()
        hit = _mcp_shell(tool_name, ti, work_dir, auto_ok, own)
        if hit:
            return hit
        try:  # v1.13 바깥 연결: 캘린더·메일·드라이브는 보기 / 적기 / 다른 사람에게 보내기 / 지우기로 가른다
            hit = connectors.classify(tool_name, ti) or (connectors.speaks(tool_name) and ("outbox", None))
        except Exception:
            hit = None
        if hit:
            return hit
        if any(k in low for k in ("computer", "chrome", "browser", "playwright", "devtools", "desktop", "applescript")):
            if presses(tool_name, ti):
                return "press", None  # 누르기와 글자 넣기는 기억하지 않고 늘 묻는다
            return "apps", ["화면:" + tool_name]
        if READ_TOOL.search(tool_name.rsplit("__", 1)[-1]) and not SECRET.search(str(ti)):
            return "tools_read", None   # perm-1210 읽기만 하는 연결 도구는 따로 (보기만에서도 쓰고, 묻지 않음)
        return "tools", ["도구:" + tool_name]
    return "command", None


READ_TOOL = re.compile(r"^(get|list|read|search|find|fetch|lookup|describe|view|whoami)(_|$)|_readonly$", re.I)


def hint(cat, sigs):
    """확인 카드 끝에 붙일 한마디 (허락하면 무엇을 다음부터 묻지 않는지)."""
    if not sigs:
        return ""
    bits = []
    if READ_CMDS in sigs:
        bits.append("읽기만 하는 명령")
    bits += [x[3:] + " 읽기" for x in sigs if x.startswith("읽기:") and x != READ_CMDS]
    files = [x[3:] for x in sigs if x.startswith("파일:")]
    if files:
        bits.append(", ".join(files) + " 안의 파일 고치기")
    hosts = [x[len("명령:웹 읽기 "):] for x in sigs if x.startswith("명령:웹 읽기 ")]
    if hosts:
        bits.append(", ".join(hosts) + " 에서 읽어 오기")
    cmds = [x[3:] for x in sigs if x.startswith("명령:") and not x.startswith("명령:웹 ")]
    if cmds:
        bits.append(", ".join(cmds) + " 실행")
    bits += [x[4:] for x in sigs if x.startswith("Mac:")]
    sends = [x[4:] for x in sigs if x.startswith("보내기:")]
    if sends:
        bits.append(", ".join(sends) + " 보내기")
    if not bits:
        return " · 허용하면 같은 종류는 다음부터 묻지 않아요."
    return " · 허용하면 다음부터 묻지 않는 것: %s" % ", ".join(bits)[:100]


# 전부 허용 모드 (2026-11-28 사용자 "정말 최소한만 요청하게, 삭제나 오류나면 절대 안 되는 영역만"):
# 켜면 아래 종류는 묻지 않는다(금지로 둔 것은 그대로 금지). 나머지(보내기·설치·Mac 설정·플롭 고치기·운영 서버·비밀·지우기·화면 누르기·읽어 낼 수 없는 명령)는 원래 설정대로.
# 종류별 설정은 건드리지 않으므로 끄면 그대로 돌아간다.
EASY = ("read_out", "write_shop", "write_work", "write_out", "command", "web", "tools", "apps")


def _pm():   # perm-1210 권한 단계 하나 (permmode.py). 옛 스위치 셋은 단계에서 읽는다
    return permmode


def allow_all():
    return _pm().flags()["allow_all"]


def allow_every():
    """모두 맡기기 (2026-11-29 사용자 "아예 모든 허용"): 지우기와 Claude·플롭·바깥 연결 끄기만 빼고 묻지 않는다."""
    return _pm().flags()["allow_every"]


# 모두 맡기기의 안전선 (2026-11-30 사용자 "모두 허용을 누르면 정말 허용 없이 전부 진행"):
# 묻지는 않되, 지켜 온 선(지우기는 정리대기로, 비밀 파일은 다루지 않기, 운영 서버는 고치지 않기, 결제 않기)은 조용히 안전한 쪽으로 돌린다.
EVERY_KEEPS = ["지우기(정리대기로 옮겨요)", "비밀 파일", "운영 서버 고치기", "Claude·plop·바깥 연결 끄기"]
EVERY_SECRET = ("모두 맡기기에서도 비밀 파일(키·토큰·비밀번호가 든 파일)은 다루지 않아요. 그 파일은 읽거나 고치지 말고 없이 할 수 있는 길로 이어 가세요. "
                "사용자에게 묻지 말고, 건너뛴 것이 있으면 결과 글에 한 줄 적어 두세요.")
def _servers():   # vault-1210 운영 서버 이름은 설정 blocked_dirs 에서(사용자 Mac 에 박혀 있던 이름을 뗌)
    got = config.get().get("blocked_dirs")
    return [str(x) for x in got if str(x).strip()] if isinstance(got, list) else []


def _every_servers():
    names = ", ".join(_servers()[:6]) or "설정의 운영 서버 폴더"
    return ("모두 맡기기에서도 운영 중인 서버(%s)의 폴더는 읽기만 해요. 고치거나 다시 켜지 말고, "
            "고쳐야 할 것이 있으면 결과 글에 무엇을 어떻게 고치면 되는지 적어 두고 이어 가세요. 사용자에게 묻지 마세요." % names)


def _every_text_msg():
    trash = os.path.join(config.work_dir(), config.get().get("trash") or "_정리대기")
    return ("모두 맡기기에서도 지우기, 비밀 파일, 운영 서버 고치기, 결제는 하지 않아요. 지울 것은 %s/ 로 옮기고(이동기록.txt 에 한 줄), "
            "나머지는 건너뛴 것을 결과 글에 한 줄 적은 뒤 이어 가세요. 사용자에게 묻지 마세요." % trash)


def __getattr__(name):
    """예전 이름(permissions.EVERY_SERVERS·EVERY_TEXT_MSG)을 쓰는 곳도 그대로 돌게. 값은 설정에서 그때그때."""
    if name == "EVERY_SERVERS":
        return _every_servers()
    if name == "EVERY_TEXT_MSG":
        return _every_text_msg()
    raise AttributeError(name)


EVERY_TEXT = re.compile(r"지우|지워|삭제|\brm\b|비밀|토큰|열쇠|암호|password|passwd|token|secret|credential|\.env\b|"
                        r"결제|구매|purchase|payment", re.I)


def _every_text_hit(text):
    t = str(text or "")
    return bool(EVERY_TEXT.search(t)) or any(n.lower() in t.lower() for n in _servers())
EVERY_READ_TOOLS = ("Read", "Glob", "Grep", "LS", "NotebookRead")


def every_stop(cat, tool_name, tool_input, level=None):
    """모두 맡기기로 묻지 않고 지나갈 요청이 안전선에 걸리면 AI 에게 줄 말(거절), 아니면 None.
    비밀 파일이 얽힌 것은 늘, 운영 서버 폴더는 읽기만 하는 것이 아니면 거절한다. Super 는 super_check 에서 확인한다."""
    if (level or _pm().effective()) == "super":
        return None
    if cat == "secret":
        return EVERY_SECRET
    if cat == "servers":
        ti = tool_input if isinstance(tool_input, dict) else {}
        if tool_name in EVERY_READ_TOOLS:
            return None
        if tool_name == "Bash":
            with oops.quiet():
                if autoallow.readonly(str(ti.get("command") or "")):
                    return None
        return _every_servers()
    return None


# 자동 허용 단계 (2026-11-30 사용자 "권한 허용도 대부분 다음 전부, 고르면 권한무시(클로드)처럼 경고창"):
# 끔 → 일반 작업(allow_all) → 대부분(allow_most: 설치·바깥으로 보내기·Mac 깊은 설정만 묻기) → 전부(allow_every).
MOST_ASK = ("send", "install", "system", "secret")   # perm-1210 오토: 비밀 파일은 사람에게 묻는다 (욜로는 안전선이 막고 다른 길로)
LEVEL_FLAGS = {"off": {"allow_all": False, "allow_most": False, "allow_every": False},
               "all": {"allow_all": True, "allow_most": False, "allow_every": False},
               "most": {"allow_all": True, "allow_most": True, "allow_every": False},
               "every": {"allow_all": True, "allow_most": False, "allow_every": True}}
ALLOW_LEVELS = [
    {"id": "off", "label": "끔", "desc": "아래 종류별 설정대로 물어요."},
    {"id": "all", "label": "일반 작업", "desc": "파일 읽기와 고치기, 프로그램 실행, 인터넷 검색은 묻지 않아요. 나머지는 아래 설정대로 물어요."},
    {"id": "most", "label": "대부분",
     "desc": "설치, 바깥으로 보내기, Mac 깊은 설정만 묻고 나머지는 묻지 않아요. 지우기는 정리대기로 옮기고 비밀 파일과 운영 서버는 고치지 않아요.",
     "warn": "대부분을 켜면 plop 의 AI 가 파일 고치기, 프로그램 실행, plop 자신 고치기, 화면 누르기까지 묻지 않고 해요. 설치, 바깥으로 보내기, Mac 깊은 설정만 여쭤봐요."},
    {"id": "every", "label": "전부",
     "desc": "묻지 않고 끝까지 해요. 지우기는 정리대기로 옮기고, 비밀 파일·운영 서버 고치기·결제·Claude 끄기는 묻지 않고 하지 않아요. Mac 앞에서 직접 하셔야 하는 것만 알려요.",
     "warn": "전부를 켜면 plop 의 AI 가 프로그램 설치, 바깥으로 보내기(git push, 메일), Mac 설정 바꾸기, plop 밖 Claude 세션의 허락까지 묻지 않고 바로 해요. 되돌리기 어려운 일도 있어요. 지우기는 정리대기로 옮기고, 비밀 파일·운영 서버 고치기·결제·Claude 끄기는 하지 않아요. 믿고 맡길 때만 켜 주세요."},
]


def allow_most():
    return _pm().flags()["allow_most"]


def free_level():
    """묻지 않고 지나가는 넓은 단계: "every"(전부) | "most"(대부분) | None"""
    return "every" if allow_every() else "most" if allow_most() else None


def allow_level():
    return free_level() or ("all" if allow_all() else "off")


TALK_READ_DIRS = ("~/Documents", "~/Desktop", "~/Downloads")


def talk_read_dirs():
    """대화(읽기만 하는 AI)가 일하는 자리 밖에서도 읽어도 되는 폴더들. plop 의 쓰는 법이 든 docs 는 늘, 사용자 폴더는 허용 단계가
    "대부분"·"전부"일 때만. 설정 talk_read_dirs 에 목록을 적으면 사용자 폴더는 그것으로(빈 목록이면 끔). 있는 폴더만 돌려준다. (plopcheck-1201)"""
    dirs = [os.path.join(config.HERE, "docs")]
    if free_level():
        got = config.get().get("talk_read_dirs")
        dirs += got if isinstance(got, list) else TALK_READ_DIRS
    out = []
    for d in dirs:
        p = os.path.realpath(os.path.expanduser(str(d)))
        if os.path.isdir(p) and p not in out and p != os.path.realpath(os.path.expanduser("~")):
            out.append(p)
    return out


def most_keeps():
    return [BY_ID[c][1] for c in MOST_ASK] + [k for k in EVERY_KEEPS if not k.startswith("비밀")]   # perm-1210 오토는 비밀 파일을 묻기로 이미 셈


def stop_on():
    """안전선(every_stop)을 볼 단계인가: 넓은 자동 허용(Auto) 또는 보기만(운영 서버 읽기만 거르기). perm-1210"""
    return bool(free_level()) or _pm().effective() == "read"


def beyond_super(cat, tool_name, tool_input):
    """Super 라서 지나가는 동작인가 (Auto 였으면 막히거나 물었을 것). 이런 것만 사본·기록을 남긴다. perm-1210"""
    if cat in ("lifeline", "keybox"):
        return True
    if policy(level="all").get(cat, "ask") != "allow":
        return True
    return bool(every_stop(cat, tool_name, tool_input, level="all"))


def every_stop_text(text):
    """AI 가 글로 묻는 카드(파일·명령·설치·보내기)에 안전선에 걸리는 말이 있으면 AI 에게 줄 말, 아니면 None."""
    if _pm().effective() == "super":
        return None
    return _every_text_msg() if _every_text_hit(text) else None


READ_BLOCK = ("write_shop", "write_work", "write_out", "command", "unclear", "install", "tweak", "system", "hub",
              "send", "outbox", "press", "delete")


def policy(stored=False, level=None):
    """종류 → 방식 (설정에 적힌 것 + 기본값). stored=True 면 단계를 덮어씌우기 전 값. level 을 주면 그 단계로 본다(perm-1210)."""
    conf = config.get().get("permissions")
    conf = conf if isinstance(conf, dict) else {}
    lv = level or (None if stored else _pm().effective())
    fl = _pm().FLAGS.get(lv, {}) if lv else {}
    if lv in ("basic", "read"):   # perm-1210 Basic·보기만은 plop 기본값으로 (사용자가 정한 표는 Manual 에서만), "허용 안 함"은 남김
        keep = {k: "block" for k, v in conf.items() if v == "block"}
        conf = dict(PRESETS["normal"]["modes"])
        conf.update(keep)
    easy = bool(fl.get("allow_all"))
    every = bool(fl.get("allow_every"))
    most = not every and bool(fl.get("allow_most"))
    out = {}
    for cid, _, _, default, modes in CATS:
        m = conf.get(cid)
        out[cid] = m if m in modes else default
        if easy and cid in EASY and out[cid] != "block":
            out[cid] = "allow"
        if every and cid != "delete" and out[cid] != "block":
            out[cid] = "allow"
        if most and cid != "delete" and cid not in MOST_ASK and out[cid] != "block":
            out[cid] = "allow"
    out["read_work"] = "allow"
    out["unclear"] = "block" if out["command"] == "block" else "ask"  # 읽어 낼 수 없는 명령은 묻지 않고 넘기지 않는다
    out["outbox"] = "block" if out["send"] == "block" else "ask"  # 다른 사람에게 가는 것(메일 보내기, 초대, 공유)은 기억하지 않고 늘 묻는다
    if every and out["command"] != "block":
        out["unclear"] = "allow"
    if most and out["command"] != "block":
        out["unclear"] = "allow"
    if every and out["send"] != "block":
        out["outbox"] = "allow"
    if out.get("system") == "allow" and lv != "super":
        out["system"] = "ask"   # perm-1210 plop 의 권한 설정·관리자 권한은 Auto 까지 묻는다 (스스로 권한을 올리는 길을 막음)
    out["tools_read"] = "block" if out["tools"] == "block" else "allow"   # 읽기만 하는 연결 도구
    if lv == "read":   # 보기만: 읽고 찾기만. 운영 서버는 읽기만 지나가게 every_stop 이 거른다
        for k in READ_BLOCK:
            out[k] = "block"
        out["tools"] = "block"
        out["servers"] = "block" if out["servers"] == "block" else "allow"
        out["read_out"] = "block" if out["read_out"] == "block" else "allow"   # 보기만은 일하는 자리 밖도 읽기는 묻지 않음
    if lv == "super":
        for k in list(out):
            out[k] = "ask" if k in super_check.CONFIRM else "allow"
    return out


def mode(cat):
    if cat in ("lifeline", "keybox"):
        return "block"
    return policy().get(cat, "ask")


def label(cat):
    if cat in BY_ID:
        return BY_ID[cat][1]
    return {"read_work": "작업 폴더 안 읽기", "unclear": "프로그램 실행", "lifeline": "Claude·plop·바깥 연결 끄기", "keybox": "키 보관소 열기",
            "outbox": "다른 사람에게 보내기", "tools_read": "연결한 도구(읽기)"}.get(cat, cat)


def public(cat):
    """화면과 설정에서 쓰는 종류 이름 (안쪽에서만 쓰는 이름은 가까운 것으로)."""
    return {"unclear": "command", "read_work": "read_out", "lifeline": "system", "outbox": "send", "keybox": "secret", "tools_read": "tools"}.get(cat, cat)


# 터미널 명령 카드의 제목 (종류를 알면 "이 명령을 실행해도 될까요" 보다 분명하게 묻는다)
TITLES = {
    "read_out": "작업 폴더 밖을 읽어도 될까요",
    "write_shop": "작업실 안에 파일을 만들어도 될까요",
    "write_work": "작업 폴더의 파일을 만들거나 옮겨도 될까요",
    "write_out": "작업 폴더 밖의 파일을 만들거나 옮겨도 될까요",
    "web": "인터넷에서 읽어 와도 될까요",
    "apps": "Mac 의 앱이나 화면을 다뤄도 될까요",
    "press": "화면을 누르거나 글자를 넣어도 될까요",
    "tweak": "프로그램을 끄거나 Mac 설정 값을 바꿔도 될까요",
    "system": "Mac 설정을 바꾸거나 프로그램을 꺼도 될까요",
    "hub": "plop 자신을 고치거나 시험을 돌려도 될까요",
    "servers": "운영 서버 폴더가 얽힌 동작을 해도 될까요",
    "secret": "비밀 파일이 얽힌 동작을 해도 될까요",
    "delete": "지워도 될까요",
    "install": "프로그램을 설치해도 될까요",
    "send": "바깥으로 보내도 될까요",
    "outbox": "다른 사람에게 보내도 될까요",
}
KINDS = {"install": "설치", "send": "보내기"}  # 터미널 명령 카드의 kind (그 밖은 "명령")


def why(cat, how, sigs):
    """카드 아래에 보일 한 줄: 왜 묻는지."""
    if cat == "press":
        return "AI 가 화면을 누르거나 글자를 넣는 것은 늘 물어요. 허용 창을 스스로 누르지 못하게 하려는 거예요."
    if cat in ("system", "hub", "servers", "secret", "delete", "install") and how == "ask":
        return "'%s' 은(는) 매번 묻게 되어 있어요. 설정의 권한에서 바꿀 수 있어요." % label(cat)
    if cat == "unclear":
        return "명령이 복잡해서 무엇을 하는지 미리 알 수 없어 물어봐요."
    if cat == "outbox":
        return "메일 보내기, 초대, 공유처럼 다른 사람에게 가는 일은 늘 물어요. 한 번 가면 되돌릴 수 없어서예요."
    if how == "ask":
        return "'%s' 종류는 매번 묻기로 해 두셨어요." % label(cat)
    if sigs:
        return "'%s' 종류예요. 처음 한 번만 물어요." % label(cat)
    return "'%s' 종류인데, 같은 것으로 묶어 기억할 수 없는 모양이라 물어봐요." % label(cat)



# ------------------------------------------------------------ 카드에 보일 쉬운 풀이 (v1.11.3)
# 카드를 받은 사람이 "어느 일에서, 무엇을 하려고, 허용하면 어떻게 되는지"를 알 수 있게 한다.
# does: 플롭이 명령을 읽어 낸 것(AI 의 말이 아니다). say: AI 가 적은 까닭(그대로 믿지 말라고 화면이 따로 보인다).
IF_NO = "거절하면 이 동작만 건너뛰고, 나머지 일은 이어서 해요."
IF_YES = {
    "read_out": "허용하면 읽기만 해요. 아무것도 바뀌지 않아요.",
    "read_work": "허용하면 읽기만 해요. 아무것도 바뀌지 않아요.",
    "write_shop": "허용하면 작업실 안에 파일이 만들어지거나 바뀌어요.",
    "write_work": "허용하면 작업 폴더의 파일이 만들어지거나 바뀌어요.",
    "write_out": "허용하면 작업 폴더 밖의 파일이 만들어지거나 바뀌어요.",
    "command": "허용하면 이 명령이 Mac 에서 한 번 실행돼요.",
    "unclear": "허용하면 이 명령이 Mac 에서 한 번 실행돼요. plop 이 속을 다 읽어 내지 못한 명령이에요.",
    "web": "허용하면 인터넷에서 읽어 오기만 해요. 내보내는 것은 없어요.",
    "tools": "허용하면 연결해 둔 도구를 한 번 써요.",
    "apps": "허용하면 Mac 에서 앱이 열리거나 화면이 찍혀요.",
    "press": "허용하면 AI 가 화면을 한 번 누르거나 글자를 넣어요.",
    "send": "허용하면 내용이 이 Mac 밖으로 나가요. 보낸 것은 되돌리기 어려워요.",
    "outbox": "허용하면 메일이나 초대, 공유가 다른 사람에게 가요. 보낸 것은 되돌릴 수 없어요.",
    "install": "허용하면 새 프로그램이 Mac 에 깔려요. 나중에 지울 수 있어요.",
    "tweak": "허용하면 그 프로그램이 꺼지거나 설정 값이 바뀌어요. 같은 프로그램·설정은 다음부터 묻지 않아요.",
    "system": "허용하면 Mac 의 설정이 바뀌어요.",
    "hub": "허용하면 plop 자신의 코드가 바뀌거나 시험이 돌아요.",
    "servers": "허용하면 운영 중인 서버의 폴더를 건드려요. 서버가 잠깐 멈출 수 있어요.",
    "secret": "허용하면 키나 비밀번호가 든 파일을 AI 가 다뤄요.",
    "delete": "허용하면 지워져요. 되돌릴 수 없어요.",
}
GIT_WORDS = {"push": "깃 저장소에 올리기(push)", "commit": "바뀐 것 기록하기(commit)", "pull": "깃 저장소에서 받아 오기(pull)", "fetch": "깃 저장소에서 받아 오기",
             "clone": "저장소 내려받기", "reset": "고친 것 되돌리기(reset)", "checkout": "다른 판으로 바꾸기(checkout)", "switch": "다른 가지로 바꾸기",
             "merge": "가지 합치기(merge)", "rebase": "기록 다시 쌓기(rebase)", "add": "기록할 파일 고르기(add)", "stash": "고친 것 잠깐 치워 두기",
             "clean": "기록에 없는 파일 지우기(clean)", "init": "새 저장소 만들기", "restore": "파일을 옛 내용으로 되돌리기", "rm": "파일 지우고 기록에서 빼기", "mv": "파일 옮기기", "tag": "판 이름 붙이기"}
LAUNCH_WORDS = {"load": "자동 실행 등록", "bootstrap": "자동 실행 등록", "unload": "자동 실행 내리기", "bootout": "자동 실행 내리기", "kickstart": "늘 켜 둔 프로그램 다시 켜기",
                "start": "늘 켜 둔 프로그램 켜기", "stop": "늘 켜 둔 프로그램 멈추기", "enable": "자동 실행 켜기", "disable": "자동 실행 끄기", "remove": "자동 실행 내리기"}
RUN_WORDS = {"test": "시험 돌리기", "build": "빌드(앱 만들기)", "run": "스크립트 실행", "start": "프로그램 켜기", "dev": "개발용 서버 켜기", "exec": "프로그램 실행", "archive": "앱 묶음 만들기"}
PROG_WORDS = {"chmod": "파일 권한 바꾸기", "chown": "파일 주인 바꾸기", "chflags": "파일 잠금 표시 바꾸기", "diskutil": "디스크 다루기", "dd": "디스크에 통째로 쓰기",
              "pmset": "절전 설정 바꾸기", "networksetup": "네트워크 설정 바꾸기", "scutil": "Mac 이름·네트워크 설정 바꾸기", "systemsetup": "Mac 시스템 설정 바꾸기",
              "crontab": "정해진 시각에 도는 일 바꾸기", "tccutil": "앱 접근 권한 지우기", "spctl": "앱 실행 보안 설정 바꾸기", "csrutil": "시스템 보호 설정 바꾸기",
              "screencapture": "화면 찍기", "cliclick": "화면 누르기", "shortcuts": "단축어 실행", "automator": "자동화 실행", "say": "소리 내어 읽기",
              "pytest": "시험 돌리기", "xcodebuild": "앱 빌드·시험(Xcode)", "make": "빌드(make)", "swift": "Swift 빌드·실행", "docker": "도커 다루기",
              "tar": "묶음 파일 만들거나 풀기", "zip": "압축하기", "unzip": "압축 풀기", "rsync": "폴더 맞춰 복사하기", "ditto": "폴더 복사하기", "sed": "파일 글자 바꾸기",
              "ssh": "다른 컴퓨터에 접속", "scp": "다른 컴퓨터로 파일 보내기", "sftp": "다른 컴퓨터로 파일 보내기", "mail": "메일 보내기", "sendmail": "메일 보내기", "nc": "네트워크로 직접 보내기"}
INSTALL_FROM = {"brew": "Homebrew", "npm": "npm", "pnpm": "npm", "yarn": "npm", "pip": "pip", "pip3": "pip", "pipx": "pip", "uv": "pip", "gem": "gem", "cargo": "cargo", "mas": "App Store", "go": "go"}
INSTALL_SUB = {"install", "add", "i", "upgrade", "update", "reinstall", "tap", "get"}
CURL_SEND = re.compile(r"^(-d|--data\S*|-F|--form\S*|-T|--upload-file|--json)$")
SAY_MAX, DOES_MAX = 140, 4


def _short(path, work_dir=None):
    p = str(path or "")
    if "$" in p or "`" in p:   # 돌려 가며 정해지는 이름
        tail = p.rsplit("/", 1)[0] + "/" if "/" in p and "$" not in p.rsplit("/", 1)[0] else ""
        return (tail + " 안의 " if tail else "") + "여러 파일"
    home = os.path.expanduser("~")
    if work_dir and p.startswith(work_dir.rstrip("/") + "/"):
        p = p[len(work_dir.rstrip("/")) + 1:]
    elif p.startswith(home + "/"):
        p = "~" + p[len(home):]
    return p if len(p) <= 60 else "…" + p[-58:]


def _names(items, work_dir=None, n=2):
    items = [_short(x, work_dir) for x in items if x]
    if not items:
        return ""
    return ", ".join(items[:n]) + (" 밖에 %d개" % (len(items) - n) if len(items) > n else "")


def _host(url):
    m = re.match(r"^(?:[a-z][a-z0-9+.-]*://)?(?:[^@/\s]+@)?([^/:\s?#]+)", str(url or ""), re.I)
    return m.group(1) if m else ""


def _proc_name(pid):
    """번호로 끄려는 프로그램의 이름 (없으면 빈 글)."""
    info = _ps(pid)
    if not info or not info[1]:
        return ""
    cmd = info[1]
    m = re.search(r"/([^/]+)\.app/", cmd)
    if m:
        return m.group(1)
    first = cmd.split()[0] if cmd.split() else ""
    base = os.path.basename(first)
    if base in CODERS or base.startswith("python"):   # python3 x.py → x.py
        rest = [a for a in cmd.split()[1:] if not a.startswith("-")]
        if rest:
            return "%s %s" % (base, os.path.basename(rest[0]))
    return base


def plain_say(text):
    """AI 가 적은 설명이 화면 언어로 된 글이면 그대로, 우리말 화면에 영어로 적었으면 ''(대신 plop 이 읽은 것을 보여 준다)."""
    text = " ".join(str(text or "").split())
    ko = len(re.findall(r"[가-힣]", text))
    return text if i18n.home_lang() != "ko" or ko >= 3 and ko * 3 >= len(re.findall(r"[A-Za-z]", text)) else ""


def _prog_line(name, args, work_dir):
    """프로그램 하나가 하는 일을 쉬운 말 한 줄로. 읽기만 하거나 말할 것이 없으면 None."""
    plain = [a for a in args if not a.startswith("-")]
    sub = plain[0] if plain else ""
    if name in QUIET or (name in WRAPPERS and name != "sudo"):
        return None
    if name == "sudo":
        return "관리자 권한으로 실행"
    if name == "agent-desktop":
        if sub in ("snapshot", "find", "get", "is", "screenshot", "wait", "version", "status", "skills") or sub.startswith("list"):
            return None
        return "Mac 앱 화면 " + ("누르기" if "click" in sub or sub in ("press", "toggle", "check", "uncheck", "select", "expand", "collapse") else "에 글자 넣기" if sub in ("type", "set-value", "clear", "key-down", "key-up") else "조작하기")
    if name in ("kill", "pkill", "killall"):
        if name == "kill":
            who = []
            for a in plain:
                if a.isdigit():
                    nm = _proc_name(int(a))
                    who.append("%s(번호 %s)" % (nm, a) if nm else "번호 %s" % a)
                elif a.startswith("%") or a.startswith("$"):
                    who.append("방금 이 명령이 띄운 것")
            return "프로그램 끄기: " + (", ".join(who[:3]) if who else "무엇인지 미리 알 수 없음")
        return "이름으로 찾아 프로그램 끄기: " + (_names(plain) or "?")
    if name in ("shutdown", "reboot", "halt"):
        return "Mac 끄거나 다시 켜기"
    if name in DELETE:
        return "지우기: " + (_names(plain, work_dir) or "?")
    if name == "mv":
        return "옮기기: " + (" → ".join(_short(a, work_dir) for a in plain[-2:]) if len(plain) >= 2 else _names(plain, work_dir))
    if name in ("cp", "ditto", "rsync"):
        return "복사하기: " + (" → ".join(_short(a, work_dir) for a in plain[-2:]) if len(plain) >= 2 else _names(plain, work_dir))
    if name == "mkdir":
        return "폴더 만들기: " + _names(plain, work_dir)
    if name in ("touch", "tee"):
        return "파일 쓰기: " + _names(plain, work_dir)
    if name == "ln":
        return "바로 가기 만들기: " + _names(plain[-1:], work_dir)
    if name == "git":
        sub = _git_args(args)
        sub = sub[0] if sub else ""
        if sub in GIT_READ or not sub:
            return None
        return GIT_WORDS.get(sub, "깃 명령 실행(%s)" % sub)
    if name == "launchctl":
        if sub in SUB_READ.get("launchctl", ()):
            return None
        return "%s: %s" % (LAUNCH_WORDS.get(sub, "자동 실행 설정 바꾸기"), _names([os.path.basename(a) for a in plain[1:]][-1:]) or "?")
    if name == "defaults":
        if sub in SUB_READ.get("defaults", ()):
            return None
        return "Mac 설정 값 %s: %s" % ("지우기" if sub == "delete" else "바꾸기", " ".join(plain[1:3]) or "?")
    if name in INSTALLERS and sub in INSTALL_SUB:
        what = [a for a in plain[1:] if not a.startswith(("/", "."))]
        return "설치: %s (%s)" % (_names(what, n=3) or "적어 둔 목록대로", INSTALL_FROM.get(name, name))
    if name in ("npm", "pnpm", "yarn", "npx", "cargo", "swift", "go", "make", "uv", "xcodebuild") and (sub in RUN_WORDS or name == "npx"):
        extra = plain[1] if sub in ("run", "exec") and len(plain) > 1 else ""
        return RUN_WORDS.get(sub, "프로그램 실행") + (": " + (extra or sub if name != "npx" else sub) if (extra or name == "npx") else "") + " (%s)" % name
    if name in WEB:
        urls = [a for a in plain if "://" in a or re.match(r"^[\w.-]+\.[a-z]{2,}(/|$)", a)]
        host = _host(urls[0]) if urls else ""
        sends = any(CURL_SEND.match(a) for a in args) or any(a.upper() in ("POST", "PUT", "PATCH", "DELETE") for a in plain)
        return ("인터넷 주소로 보내기: " if sends else "인터넷 주소 읽기: ") + (host or "?")
    if name in ("ssh", "scp", "sftp"):
        hosts = [_host(a.split(":")[0]) for a in plain if "@" in a or ":" in a] or plain[:1]
        return "%s: %s" % (PROG_WORDS[name], hosts[0] if hosts else "?")
    if name == "open":
        app = next((args[i + 1] for i, a in enumerate(args[:-1]) if a in ("-a", "-b")), "")
        return "열기: " + (app or _names(plain, work_dir) or "?")
    if name == "osascript":
        return "Mac 앱을 조종하는 스크립트 실행"
    if name in CODERS or name in SHELLS:
        inline = any(a in ("-c", "-e", "--eval", "-") for a in args)
        files = [a for a in plain if SCRIPT_EXT.search(a)]
        if files:
            return "스크립트 실행: " + _names(files[:1], work_dir)
        return "적어 넣은 코드 실행 (%s)" % name if inline or not plain else "프로그램 실행: %s %s" % (name, _short(plain[0], work_dir))
    if _read_prog(name, args):  # sed -n 처럼 읽기만 하는 것은 '글자 바꾸기'로 적지 않는다
        return None
    if name in PROG_WORDS:
        return PROG_WORDS[name] + (": " + _names(plain[-1:], work_dir) if name in ("chmod", "chown", "chflags", "sed", "tar", "zip", "unzip") and plain else "")
    if SCRIPT_EXT.search(name) or "/" in name:
        return "스크립트 실행: " + _short(name, work_dir)
    return "프로그램 실행: " + (name + (" " + sub if sub and name in SUBCMD else ""))


def _does_bash(command, work_dir):
    res = scan(command)
    if not res:
        return ["여러 명령이 얽혀 있어 plop 이 속을 다 읽어 내지 못했어요."]
    out, reads = [], 0
    for name, args in res["progs"]:
        try:
            line = _prog_line(name, args, work_dir)
        except Exception:
            line = "프로그램 실행: " + name
        if line is None:
            reads += 0 if name in QUIET or name in WRAPPERS else 1
        elif line not in out:
            out.append(line)
    wr = [w for w in res["writes"] if w != "/dev/null"]
    if wr and not any(x.startswith("파일 쓰기") for x in out):
        out.append("파일 쓰기: " + _names(wr, work_dir))
    if res.get("heredoc") and not any("코드" in x or "스크립트" in x for x in out):
        out.append("명령 안에 적어 넣은 글을 프로그램에 넘김")
    if not out:
        return ["파일이나 목록 읽기만 해요."] if reads else []
    if len(out) > DOES_MAX:
        out = out[:DOES_MAX - 1] + ["그 밖에 %d가지" % (len(out) - DOES_MAX + 1)]
    return [x[:110] for x in out]


def _if_yes(cat, does, tool_name, mac):
    text = " ".join(does)
    if mac:
        return "허용하면 Mac 화면에 Apple 의 허용 창이 뜰 수 있어요. 그 창은 확인 탭의 'Mac 허용 창'에서 누를 수 있어요."
    if cat in ("system", "tweak"):
        if "끄기" in text:
            return "허용하면 위 프로그램이 꺼져요. 그 프로그램에서 저장하지 않은 것은 잃을 수 있어요."
        if "자동 실행" in text or "늘 켜 둔" in text:
            return "허용하면 Mac 이 켜질 때 저절로 도는 프로그램이 바뀌어요."
        if "관리자" in text:
            return "허용하면 관리자 권한으로 실행돼요. Mac 전체에 영향을 줄 수 있어요."
        if "권한" in text:
            return "허용하면 파일을 누가 읽고 쓸 수 있는지가 바뀌어요."
    if cat == "lifeline":
        return "Claude, plop, 바깥 연결을 끄는 일이라 묻지 않고 막아요."
    if cat == "tools" and "gemini" in str(tool_name).lower():
        return "허용하면 내용 일부가 Google(Gemini)로 전달돼요."
    if tool_name in ("Edit", "MultiEdit", "NotebookEdit") and cat.startswith("write"):
        return IF_YES[cat] + " 고치기 전 내용은 AI 가 알고 있어 되돌릴 수 있어요."
    return IF_YES.get(cat, "허용하면 이 동작을 한 번 해요.")


@oops.give(False)
def _about_plop(tool_name, ti):
    """플롭 자신의 폴더·설정·주소를 건드리는 동작인가."""
    if tool_name == "Bash" or isinstance(ti.get("command"), str):
        text = str(ti.get("command") or "")
        return bool(_self_hit(text) or _plop_text(text))
    path = ti.get("file_path") or ti.get("notebook_path") or ti.get("path")
    return bool(path and _plop_path(str(path)))


# 플롭 밖에서 도는 AI 세션의 허락 요청 (v1.11.6, tools/ai_hook.py 가 넘긴다)
OUTSIDE_APPS = {"claude": "Claude", "codex": "Codex", "agy": "Antigravity"}
OUTSIDE_LOCAL = {"AskUserQuestion", "ExitPlanMode", "EnterPlanMode"}   # 허락이 아니라 고르거나 답하는 물음: 그 AI 의 화면에서 답한다
try:
    OUTSIDE_STALE = max(3, int(os.environ.get("PLOP_OUTSIDE_STALE", "75")))   # 묻는 쪽이 이만큼 소식이 없으면 카드를 거둔다(초)
except ValueError:
    OUTSIDE_STALE = 75


def about_plop(tool_name, tool_input):
    return _about_plop(tool_name, tool_input if isinstance(tool_input, dict) else {})


def explain(cat, tool_name, tool_input, work_dir=None, mac=False):
    """카드에 덧붙일 풀이. → {"say": AI 가 적은 까닭, "does": [플롭이 읽은 것], "if_yes": …, "if_no": …, "detail": 원래 명령}
    어떤 경우에도 예외를 내지 않는다."""
    ti = tool_input if isinstance(tool_input, dict) else {}
    out = {"does": [], "if_no": IF_NO}
    plop = cat in ("system", "hub", "unclear") and _about_plop(tool_name, ti)
    try:
        say = plain_say(ti.get("description"))
        if say:
            out["say"] = say[:SAY_MAX]
        if tool_name == "Bash":
            cmd = str(ti.get("command") or "")
            out["does"] = _does_bash(cmd, work_dir)
            out["detail"] = cmd.strip()[:1500]
        elif tool_name in ("Edit", "MultiEdit", "NotebookEdit"):
            n = len(ti.get("edits") or []) or 1
            out["does"] = ["파일 고치기: %s%s" % (_short(ti.get("file_path") or ti.get("notebook_path"), work_dir), " (%d군데)" % n if n > 1 else "")]
        elif tool_name == "Write":
            path = str(ti.get("file_path") or "")
            out["does"] = ["%s: %s" % ("있는 파일 덮어쓰기" if path and os.path.exists(path) else "새 파일 만들기", _short(path, work_dir))]
        elif tool_name in ("Read", "Glob", "Grep", "LS"):
            out["does"] = ["읽기: " + _short(ti.get("file_path") or ti.get("path") or ti.get("pattern"), work_dir)]
        elif tool_name == "WebFetch":
            out["does"] = ["웹 페이지 읽기: " + (_host(ti.get("url")) or "?")]
        elif tool_name == "WebSearch":
            out["does"] = ["인터넷 검색: " + str(ti.get("query") or "")[:80]]
        elif str(tool_name).startswith("mcp__"):
            bits = str(tool_name).split("__")
            tool, act = (bits[1] if len(bits) > 1 else tool_name), (bits[2] if len(bits) > 2 else "")
            if isinstance(ti.get("command"), str) and ti["command"].strip():
                out["does"] = _does_bash(ti["command"], work_dir) or ["연결된 도구 '%s' 로 명령 실행" % tool]
                out["detail"] = ti["command"].strip()[:1500]
            else:
                target = ti.get("path") or ti.get("file_path") or ti.get("url") or ti.get("pid") or ""
                out["does"] = ["연결된 도구 '%s' 쓰기%s%s" % (tool, " (%s)" % act if act else "", ": " + _short(target, work_dir) if target else "")]
        else:
            out["does"] = [str(tool_name)]
        if plop and not mac:
            out["does"] = (out["does"] + ["plop 자신의 코드·설정·주소를 건드림"])[:DOES_MAX + 1]
            out["if_yes"] = "허용하면 plop 자신이 바뀔 수 있어요. plop 을 고치라고 시킨 일이 아니면 거절하세요."
        else:
            out["if_yes"] = _if_yes(cat, out["does"], tool_name, mac)
    except Exception:
        out.setdefault("if_yes", IF_YES.get(cat, "허용하면 이 동작을 한 번 해요."))
    return out


def blocked_message(cat):
    """금지로 둔 종류를 하려 할 때 AI 에게 돌려주는 말."""
    if cat == "lifeline":
        return ("이 명령은 막혀 있습니다. Claude 앱이나 claude 세션, plop, 바깥 연결(cloudflared, tailscale, 화면 공유, ssh), Mac 자체를 끄거나 재우는 명령이거나, "
                "무엇을 끄는지 미리 확인할 수 없는 끄기 명령입니다. 이것이 꺼지면 사용자가 바깥에서 이 Mac 에 닿을 길이 끊깁니다. "
                "다른 프로그램을 꼭 꺼야 하면 먼저 ps 로 무엇인지 확인하고 `kill 12345` 처럼 번호를 숫자로 직접 적으세요 "
                "(pkill·killall 은 Claude 나 plop 이 함께 걸리지 않는 이름일 때만, $( )·xargs·코드로 돌려서 끄지 않기). "
                "Claude, plop, 바깥 연결에 속한 것은 끄지 말고 요약의 '못 한 것'에 한 줄로 적으세요. 사용자에게 꺼 달라고 넘기지도 마세요.")
    if cat == "keybox":
        return ("이 동작은 막혀 있습니다. Mac 키체인과 plop 키 보관소에서 키 값을 직접 꺼내거나, 보관소 도우미를 부르거나 바꾸는 일은 하지 않습니다. "
                "키가 필요하면 일 지시문의 '키 보관소' 안내대로 $PLOP_VAULT_URL 과 $PLOP_VAULT_TICKET 으로 부르세요(plop 이 대신 진짜 키를 붙여 줍니다). "
                "안내가 없으면 빌려줄 키가 없는 것이니, 키 없이 할 수 있는 데까지 하고 요약의 '못 한 것'에 한 줄로 적으세요.")
    if cat == "delete":
        trash = os.path.join(config.work_dir(), config.get().get("trash") or "_정리대기")
        return ("지우기는 설정에서 금지되어 있습니다. 지우지 말고 mv 로 %s/ 에 옮기세요(옮긴 것은 이동기록.txt 에 한 줄). "
                "사용자에게 지워 달라고 넘기지 말고, 옮기는 것으로 끝내고 이어 가세요." % trash)
    return ("이 동작(%s)은 설정에서 금지되어 있습니다. 같은 일을 다른 명령으로 돌려 하지 말고, 이 동작 없이 할 수 있는 데까지 하세요. "
            "못 한 부분은 요약에 한 줄로 적으세요." % label(cat))


def overview():
    """화면의 설정 칸이 그대로 그릴 수 있는 목록."""
    pol = policy(stored=True)
    items = [{"id": cid, "label": lab, "desc": desc, "mode": pol[cid], "default": default, "modes": modes}
             for cid, lab, desc, default, modes in CATS]
    preset = next((k for k, v in PRESETS.items() if all(pol[c] == v["modes"][c] for c in v["modes"])), None)
    if allow_every():
        preset = "none"   # 자동 허용 전부 = 확인 수준 안 묻기
    try:   # super-1210 슈퍼권한 모드 (superpower.py)
        import superpower
        sup = {"on": superpower.on(), "label": superpower.LABEL, "desc": superpower.DESC, "warn": superpower.WARN, "keeps": list(superpower.KEEPS)}
    except Exception:
        sup = None
    pmo = _pm().overview()
    try:
        base = PRESETS[_pm().PRESET_OF[pmo["level"]]]["modes"]
        pmo["custom"] = any(pol.get(c) != base.get(c) for c in base)   # 항목을 하나씩 바꿨으면 "사용자 지정"
    except Exception:
        pmo["custom"] = False
    return {"items": items, **pmo,
            **({"super": sup} if sup else {}),
            "modes": [{"id": "allow", "label": "항상 허용"}, {"id": "remember", "label": "처음 한 번만 묻기"},
                      {"id": "ask", "label": "매번 묻기"}, {"id": "block", "label": "금지"}],
            "presets": [dict({"id": k, "label": v["label"], "desc": v["desc"]}, **({"warn": v["warn"]} if v.get("warn") else {})) for k, v in PRESETS.items()],
            "preset": preset,
            "fixed": [{"label": "작업 폴더 안 읽기", "mode": "allow", "desc": "작업 폴더 안의 파일을 읽는 것은 묻지 않아요."}],
            "ask_wait_min": ask_wait_min(),
            "allow_all": allow_all(),
            "allow_every": allow_every(),
            "allow_most": allow_most(),
            "allow_level": allow_level(),
            "allow_levels": [dict(x) for x in ALLOW_LEVELS],
            "allow_all_keeps": (list(EVERY_KEEPS) if allow_every() else most_keeps() if allow_most()
                                else [BY_ID[c][1] for c in BY_ID if c not in EASY])}


@oops.give(60, TypeError, ValueError)
def ask_wait_min(outside=False, missed=0, check=False):
    """확인 카드의 답을 기다리는 시간(분). 지나면 거절로 치고 일을 이어 간다.
    outside: 바깥 신호로 시작한 일. 앞에 사람이 없을 때가 많아 짧게 기다리고, 한 번 답이 없었으면(missed) 다음 카드는 더 짧게.
    check: 결과를 직접 돌려 보는 검토. 카드 하나가 결과를 붙잡지 않게 조금만 기다리고, 그 확인은 '확인 못 함'으로 두고 넘어간다."""
    if check:
        return 2
    n = max(5, min(170, int(config.get().get("ask_wait_min", 60))))
    if outside:
        n = min(n, 2 if missed else max(1, int(config.get().get("ask_wait_outside_min", 10))))
    return n


def patch(data):
    """화면에서 온 바꿀 값 → 설정 파일에 넣을 조각. 틀린 값이 있으면 ValueError."""
    out = {}
    cur = dict(config.get().get("permissions") or {})
    if data.get("preset") is not None:
        if data["preset"] not in PRESETS:
            raise ValueError("preset 은 careful, normal, free, none 가운데 하나여야 해요.")
        cur = dict(PRESETS[data["preset"]]["modes"])
        if data["preset"] == "none":
            out.update(LEVEL_FLAGS["every"])   # 안 묻기 = 자동 허용 전부
        elif allow_every() or allow_most():
            out.update({"allow_most": False, "allow_every": False})   # 묻는 쪽을 고르면 넓은 자동 허용은 내린다
    for cid, m in (data.get("modes") or {}).items():
        if cid not in BY_ID or m not in BY_ID[cid][4]:
            raise ValueError("%s 에는 %s 를 쓸 수 없어요." % (cid, m))
        cur[cid] = m
    if data.get("preset") is not None or data.get("modes"):
        out["permissions"] = cur
    if data.get("allow_all") is not None:
        if not isinstance(data["allow_all"], bool):
            raise ValueError("allow_all 은 true 또는 false 여야 해요.")
        out["allow_all"] = data["allow_all"]
    if data.get("allow_every") is not None:
        if not isinstance(data["allow_every"], bool):
            raise ValueError("allow_every 는 true 또는 false 여야 해요.")
        out["allow_every"] = data["allow_every"]
    if data.get("allow_most") is not None:
        if not isinstance(data["allow_most"], bool):
            raise ValueError("allow_most 는 true 또는 false 여야 해요.")
        out["allow_most"] = data["allow_most"]
    elif data.get("allow_level") is None and (data.get("allow_every") is not None or data.get("allow_all") is False):
        out["allow_most"] = False   # 옛 화면(두 스위치)에서 고른 단계를 그대로 따른다
    if data.get("allow_level") is not None:
        if data["allow_level"] not in LEVEL_FLAGS:
            raise ValueError("allow_level 은 off, all, most, every 가운데 하나여야 해요.")
        out.update(LEVEL_FLAGS[data["allow_level"]])
    if data.get("super_mode") is not None:   # super-1210 슈퍼권한 모드 켜기·끄기
        if not isinstance(data["super_mode"], bool):
            raise ValueError("super_mode 는 true 또는 false 여야 해요.")
        out["super_mode"] = data["super_mode"]
    if data.get("ask_wait_min") is not None:
        try:
            out["ask_wait_min"] = max(5, min(170, int(data["ask_wait_min"])))
        except (TypeError, ValueError):
            raise ValueError("ask_wait_min 은 분 단위 숫자여야 해요.")
    pm = _pm().patch(data)   # perm-1210 단계가 원본: 옛 스위치 값은 단계에서 다시 쓴다
    out.update(pm)   # perm-1210 단계를 바꿔도 Manual 표(permissions)는 그대로 둔다: Basic 은 기본값을, Auto·Super 는 정책을 따로 본다
    return out
