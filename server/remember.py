# -*- coding: utf-8 -*-
"""한 번 허락한 종류의 일을 기억해 다음부터 묻지 않게 한다 (2026-11-26 사용자 결정: "한 번 허락하면 기억").

signature() 는 허락 요청을 "같은 종류"로 묶는 이름표를 만든다. 이름표를 만들 수 없으면(None) 기억하지 않고 매번 묻는다.
- 지우기(rm), sudo, Mac 보안 창이 필요한 일은 기억하지 않는다. (rm·sudo·비밀 파일·운영 서버는 애초에 settings.json 금지 규칙에서 막힌다.)
- 설치는 무엇을 설치하는지까지, 바깥으로 보내기는 어디로 보내는지까지 같아야 같은 종류로 본다.
"""
from __future__ import annotations
import oops  # c1-1210
import os, re, shlex, threading, time
from urllib.parse import urlparse
import autoallow

SUBCMD = {"git", "npm", "npx", "pnpm", "yarn", "brew", "pip", "pip3", "uv", "gh", "docker", "cargo", "launchctl", "defaults", "open", "osascript"}
NEVER = re.compile(r"(^|[\s;&|('\"])(rm|rmdir|unlink|sudo|shred|dd|mkfs|diskutil|chmod|chown|killall|pkill|kill)\b|\$\(|`|>\s*/dev/|\beval\b")
SECRET = re.compile(r"secret|\.key\b|\.pem\b|\.env\b|credential|token|telegram\.json|oauth|\.ssh|\.cloudflared|password|passwd", re.I)
HOST = re.compile(r"https?://([A-Za-z0-9.-]+)|[\w.-]+@([A-Za-z0-9.-]+):")


def _segments(cmd):
    return [s.strip() for s in re.split(r"&&|\|\||;|\||\n", cmd) if s.strip()]


READ_TOOLS = ("Read", "Glob", "Grep", "LS", "NotebookRead")
READ_CMDS = "읽기:터미널에서 읽기만 하는 명령"


def _read_root(path):
    """읽으려는 자리를 "같은 종류"로 묶는 폴더. 임시 폴더는 통째로, 집 폴더 아래는 첫 폴더, 그 밖은 두 단계까지."""
    p = os.path.realpath(os.path.expanduser(str(path or "")))
    if not path or SECRET.search(p):
        return None
    for a, b in (("/private/tmp", "/tmp"), ("/private/var", "/var"), ("/private/etc", "/etc")):
        if p == a or p.startswith(a + os.sep):
            p = b + p[len(a):]
    for tmp in ("/tmp", "/var/folders"):
        if p == tmp or p.startswith(tmp + os.sep):
            return tmp
    home = os.path.realpath(os.path.expanduser("~"))
    if p.startswith(home + os.sep):
        parts = p[len(home) + 1:].split(os.sep)
        if len(parts) == 1:
            return "~ 바로 아래 파일"
        if parts[0] == "Library":
            return "~/" + "/".join(parts[:3]) if len(parts) > 3 else None
        return "~/" + parts[0]
    parts = [x for x in p.split(os.sep) if x]
    if len(parts) < 2:
        return None
    return "/" + "/".join(parts[:2]) if len(parts) > 2 else "/" + parts[0] + " 바로 아래 파일"


def hint(sig):
    """확인 카드 끝에 붙일 한마디."""
    if sig == READ_CMDS:
        return " · 허용하면 읽기만 하는 명령은 다음부터 묻지 않아요."
    if sig and sig.startswith("읽기:"):
        return " · 허용하면 %s 읽기는 다음부터 묻지 않아요." % sig[3:]
    return " · 허용하면 같은 종류는 다음부터 묻지 않아요."


def _bash(cmd, kind):
    if not cmd or NEVER.search(cmd) or SECRET.search(cmd):
        return None
    if kind == "명령":
        with oops.quiet():
            if autoallow.readonly(cmd):  # 아무것도 바꾸지 않는 명령은 한 종류로 묶는다 (2026-11-27: 읽기는 처음 한 번만 묻기)
                return READ_CMDS
    names = []
    for seg in _segments(cmd):
        try:
            words = shlex.split(seg)
        except ValueError:
            return None
        while words and re.match(r"^[A-Za-z_][A-Za-z0-9_]*=", words[0]):  # 앞에 붙은 환경 변수
            words = words[1:]
        if not words:
            continue
        prog = os.path.basename(words[0])
        if prog in ("cd", "echo", "true", "export"):
            continue
        name = prog
        rest = [w for w in words[1:] if not w.startswith("-")]
        if prog in SUBCMD and rest:
            name += " " + rest[0]
            if kind == "설치":
                name += " " + " ".join(sorted(rest[1:4]))
            elif prog == "git" and rest[0] == "push" and len(rest) > 1:
                name += " " + rest[1]
        elif kind == "설치" and rest:
            name += " " + " ".join(sorted(rest[:3]))
        names.append(name.strip())
    if not names:
        return None
    sig = kind + ":" + " + ".join(sorted(set(names)))
    if kind == "보내기":
        hosts = sorted(set(a or b for a, b in HOST.findall(cmd)))
        sig += " → " + (", ".join(hosts) if hosts else "?")
    return sig[:300]


# 1.7 옛 이름표가 이 프로그램 이름뿐이면 무엇이든 돌릴 수 있어 대신 통과시키지 않는다(12-17 점검 중간)
INTERP = {"python", "python3", "sh", "bash", "zsh", "node", "ruby", "perl", "osascript", "swift", "deno", "bun"}


def old_ok(sig):
    """옛 이름표(signature)로 기억한 허락을 아직 믿어도 되나: 인터프리터 하나만 가리키면 아니다."""
    if not sig or ":" not in sig:
        return bool(sig)
    names = [n.strip().split(" ")[0] for n in sig.split(":", 1)[1].split("→")[0].split("+")]
    # 보안 검토: 막을 이름을 세는 대신 믿을 이름만. 하위 명령이 있는 도구(git·npm 등, osascript 빼고)만 옛 이름표를 믿는다
    return all(n in SUBCMD and n not in INTERP for n in names)


def signature(tool_name, tool_input, kind, mac, work_dir):
    ti = tool_input if isinstance(tool_input, dict) else {}
    if mac or kind == "Mac에서 직접":
        return None
    if tool_name == "Bash":
        return _bash(str(ti.get("command") or ""), kind)
    if tool_name in READ_TOOLS:
        root = _read_root(ti.get("file_path") or ti.get("path") or ti.get("notebook_path"))
        return ("읽기:" + root) if root else None
    if tool_name in ("Edit", "MultiEdit", "NotebookEdit", "Write"):
        p = os.path.realpath(os.path.expanduser(str(ti.get("file_path") or ti.get("notebook_path") or "")))
        if not p or SECRET.search(p):
            return None
        wd = os.path.realpath(work_dir)
        if p.startswith(wd + os.sep):
            top = p[len(wd) + 1:].split(os.sep)[0]
            return "파일:Work/" + top
        return "파일:" + os.path.dirname(p).replace(os.path.expanduser("~"), "~", 1)
    if tool_name == "WebFetch":
        host = urlparse(str(ti.get("url") or "")).hostname
        return ("명령:웹 읽기 " + host) if host else None
    if tool_name == "WebSearch":
        return "명령:웹 찾기"
    if tool_name.startswith("mcp__"):
        return kind + ":" + tool_name
    return None


def known(store, sig):
    return bool(sig) and sig in (store.get("remembered") or {})


def split(sig):
    """카드에 적어 둔 이름표(여러 개면 줄바꿈으로 이어 둠) → 목록."""
    return [x for x in str(sig or "").split("\n") if x]


def known_all(store, sigs):
    """이름표가 모두 기억되어 있는가 (v1.8: 명령 하나에 프로그램이 여럿이면 이름표도 여럿)."""
    d = store.get("remembered") or {}
    return bool(sigs) and all(x in d for x in sigs)


def missing(store, sigs):
    d = store.get("remembered") or {}
    return [x for x in sigs or [] if x not in d]


_LOCK = threading.RLock()   # touch·add·forget 이 같은 kv 를 통째로 고쳐 써서, 지운 허락이 되살아나던 것(12-17 점검 중간)


def touch(store, sig):
    with _LOCK:
        _touch(store, sig)


def _touch(store, sig):
    d = store.get("remembered") or {}
    hit = False
    for x in split(sig) if isinstance(sig, str) else list(sig or []):
        if x in d:
            d[x]["count"] = d[x].get("count", 0) + 1
            d[x]["last"] = time.time()
            hit = True
    if hit:
        store.set("remembered", d)


def add(store, sig, title, what, cat=None, ask=None):
    """허락한 이름표를 기억한다. 이미 기억한 것은 그대로 둔다. ask 는 그 확인의 번호(unlearn). → 새로 기억했나"""
    new = False
    with _LOCK:
        d = store.get("remembered") or {}
        for x in split(sig) if isinstance(sig, str) else list(sig or []):
            if x not in d:
                d[x] = {"title": title, "what": what[:160], "at": time.time(), "count": 0}
                new = True
                if cat:
                    d[x]["cat"] = cat
                if ask:
                    d[x]["ask"] = ask
        store.set("remembered", d)
    return new


def unlearn(store, ask):
    """그 확인에 허용하며 새로 기억한 것을 지운다. → 지웠나"""
    with _LOCK:
        d = store.get("remembered") or {}
        left = {k: v for k, v in d.items() if v.get("ask") != ask}
        if len(left) == len(d):
            return False
        store.set("remembered", left)
        return True


def forget(store, sig=None):
    with _LOCK:
        d = {} if sig is None else (store.get("remembered") or {})
        if sig is not None:
            d.pop(sig, None)
        store.set("remembered", d)


def listing(store):
    d = store.get("remembered") or {}
    out = [{"sig": k, "title": v.get("title"), "what": v.get("what"), "count": v.get("count", 0), "cat": v.get("cat"),
            "day": time.strftime("%Y-%m-%d", time.localtime(v.get("at", 0)))} for k, v in d.items()]
    return sorted(out, key=lambda x: x["sig"])
