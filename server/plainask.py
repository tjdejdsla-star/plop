# -*- coding: utf-8 -*-
"""허용 카드의 쉬운 말 (turn-1223). 동작 하나를 읽어 "무엇을 해도 될까요?" 한 문장과 "누르면 생기는 일" 한 줄로 바꾼다.

  make(tool, input, cat, …) → {"text": 물음 한 문장, "line": 생기는 일 한 줄, "label": 접어 둔 것의 이름(명령·주소·파일·내용),
                               "out": 이 Mac 밖으로 나가 되돌리기 어려운 일인가, "shut"?: 받는 사람·제목이 든 줄이라 잠금 화면에 쓰지 않는가}

- 여기는 말만 고른다. 물을지 말지, 기억할지는 permissions·super_check 가 정한 그대로다.
- 명령에서 가장 무거운 것 하나를 물음으로 삼고, 함께 도는 다른 일이 있으면 한마디 덧붙인다.
- AI 가 적은 설명은 plop 이 읽어 내지 못한 명령에서만 쓴다(읽어 낸 것이 있으면 그것이 먼저).
어떤 입력이 와도 예외를 내지 않는다. 모르면 None(부르는 쪽이 원래 제목을 쓴다).
"""
import json
import os
import re
import subprocess
import time

import i18n
import oops
import permissions

GIT_WAIT = 1.5       # 깃에 묻는 시간 한도(초). 넘으면 몇 개인지는 빼고 말한다
BACK = "되돌리기 어려워요."
HOSTS = {"github.com": "GitHub", "gitlab.com": "GitLab", "bitbucket.org": "Bitbucket"}
SITES = {"vercel": "Vercel", "vc": "Vercel", "netlify": "Netlify", "netlify-cli": "Netlify", "firebase": "Firebase", "wrangler": "Cloudflare",
         "fly": "Fly.io", "flyctl": "Fly.io", "sls": "서버", "serverless": "서버", "gcloud": "Google Cloud", "supabase": "Supabase"}
STORES = {"npm": "npm", "pnpm": "npm", "yarn": "npm", "bun": "npm", "cargo": "crates.io", "twine": "PyPI"}
_DEPLOY = re.compile(r"^(?:deploy|publish|release)(?:[:-]\w+)?$", re.I)
_SECRET = re.compile(r"(?:^|/)(\.env[\w.-]*|\.netrc|\.npmrc|\.pgpass|id_[a-z0-9]+|[\w.-]*(?:secret|credential|token|password|passwd)[\w.-]*|[\w.-]+\.(?:pem|p12|p8|key|keychain(?:-db)?))$", re.I)


def make(tool, ti, cat, cwd=None, say="", mac=False, visibility=None):
    """동작 하나 → 카드에 쓸 말. visibility(owner/repo) 는 "public"·"private"·None 을 준다(없으면 공개 여부를 말하지 않는다)."""
    ti = ti if isinstance(ti, dict) else {}
    try:
        got = _read(str(tool or ""), ti, str(cat or ""), cwd, " ".join(str(say or "").split()), visibility)
    except Exception as e:
        oops.note(e)
        got = None
    if got and mac:
        got = dict(got, line=(got["line"] + " Mac에 허용 창이 뜨면 Mac에서 눌러야 해요.").strip())
    return got


def open_page():
    """만든 것을 누구나 여는 주소로 올리는 동작(sendgate.posts)."""
    return _q("누구나 여는 주소로 올려도 될까요?", "주소를 아는 사람은 누구나 볼 수 있어요.", out=True)


_NOUN = (("되돌려", "되돌리"), ("물어봐", "물어보"), ("건드려", "건드리"), ("다뤄", "다루"), ("올려", "올리"), ("보내", "보내"), ("만들어", "만들"),
         ("지워", "지우"), ("돌려", "돌리"), ("바꿔", "바꾸"), ("합쳐", "합치"), ("고쳐", "고치"), ("읽어", "읽"), ("열어", "열"), ("넣어", "넣"),
         ("남겨", "남기"), ("옮겨", "옮기"), ("맡겨", "맡기"), ("적어", "적"), ("꺼내", "꺼내"), ("와", "오"), ("해", "하"), ("써", "쓰"),
         ("꺼", "끄"), ("켜", "켜"), ("봐", "보"), ("둬", "두"))


def stem(question):
    """'파일을 지워도 될까요?' → '파일을 지우'. 모르면 None"""
    s = re.sub(r"도 될까요\??$", "", str(question or ""))
    return next((s[:-len(a)] + b for a, b in _NOUN if s.endswith(a)), None)


def noun(question):
    """'파일을 지워도 될까요?' → '파일 지우기'"""
    base = stem(question)
    return re.sub(r"(?<=[가-힣A-Za-z0-9])[을를] (?=\S+$)", " ", base + "기") if base else re.sub(r"도 될까요\??$", "", str(question or ""))


def shall(stem):
    """'파일을 지우' → '파일을 지울까요?'"""
    end = (ord(stem[-1]) - 0xAC00) % 28
    return stem + ("까요?" if end == 8 else "을까요?") if end else stem[:-1] + chr(ord(stem[-1]) + 8) + "까요?"


def will(question):
    """'파일을 지워도 될까요?' → ('파일을 지울까요?', '지우기'). 한 가지 일이 아니거나 모르면 None"""
    base = stem(question)
    if not base or "거나 " in base:
        return None
    act = re.search(r"(?:(?:켜지게|만들어|바꿔|받아|읽어|써) )?\S+$", base).group() + "기"   # 단추만 읽어도 무슨 일인지 알게: 받아 오기, 켜지게 하기
    return None if act == "하기" else (shall(base), re.sub(r"(?<=[가-힣]{2})하기$", "", act))


_vis = {}            # 저장소 → (이때까지, "public"·"private"·None)


def visibility(repo):
    """GitHub 저장소가 공개인가. 하루 동안 기억한다. 물어볼 수 없으면 None(공개 여부를 말하지 않는다)."""
    until, got = _vis.get(repo, (0, None))
    if until > time.time():
        return got
    got = None
    with oops.quiet():
        import gitpr
        rc, out, _ = gitpr.gh(["api", "repos/" + repo, "--jq", ".visibility"], timeout=3)
        got = {"public": "public", "private": "private", "internal": "private"}.get(out.strip()) if rc == 0 else None
    _vis[repo] = (time.time() + (86400 if got else 600), got)
    return got


def _stmt(say):
    """AI 설명을 한 줄로. 마침표가 없으면 그대로(이름 꼴). 한국어 화면에 영어 설명은 싣지 않는다."""
    s = " ".join(str(say or "").split())
    if i18n.is_ko(i18n.home_lang()) and not re.search("[가-힣]", s):
        return ""
    return s[:120] + ("." if s and s[-1:] in "요다" else "")


def _q(text, line="", label="명령", out=False, rank=0):
    return {"text": text, "line": line, "label": label, "out": out, "rank": rank}


def _read(tool, ti, cat, cwd, say, visibility):
    if tool in ("Edit", "MultiEdit", "NotebookEdit", "Write"):
        return _file(tool, ti, cat, cwd)
    if tool in ("Read", "Glob", "Grep", "LS"):
        path = ti.get("file_path") or ti.get("path") or ti.get("pattern")
        if cat == "secret":
            return _q("비밀번호가 든 파일을 봐도 될까요?", "%s. 키나 비밀번호가 AI에게 보여요." % _name(path), "파일")
        return _q("작업 폴더 밖의 파일을 읽어도 될까요?", "%s. 읽기만 해요." % _short(path, cwd), "파일")
    if tool == "WebFetch":
        return _q("인터넷에서 읽어 와도 될까요?", "%s. 나가는 것은 없어요." % (permissions._host(ti.get("url")) or "웹 페이지"), "주소")
    if tool == "WebSearch":
        return _q("인터넷에서 찾아봐도 될까요?", "찾는 말: %s" % str(ti.get("query") or "")[:80], "내용")
    if tool.startswith("mcp__") and not isinstance(ti.get("command"), str):
        return _linked(tool, ti, cat)
    if tool == "Bash" or isinstance(ti.get("command"), str):
        return _command(str(ti.get("command") or ""), cat, cwd, say, visibility)
    return None


# ------------------------------------------------------------ 파일
def _short(path, cwd=None):
    return permissions._short(path, cwd) or "파일"


def _name(path):
    return os.path.basename(str(path or "").rstrip("/")) or "파일"


def _file(tool, ti, cat, cwd):
    path = str(ti.get("file_path") or ti.get("notebook_path") or "")
    there = os.path.exists(path) if path else True
    where = {"write_out": " 작업 폴더 밖에 있어요.", "hub": " plop의 파일이에요.", "system": " Mac 설정 파일이에요."}.get(cat, "")
    if cat == "secret":
        return _q("비밀번호가 든 파일을 고쳐도 될까요?", "%s. 키나 비밀번호가 바뀔 수 있어요." % _name(path), "파일")
    if tool == "Write" and not there:
        return _q("파일을 새로 만들어도 될까요?", "%s.%s" % (_short(path, cwd), where), "파일")
    if tool == "Write":
        return _q("파일을 통째로 바꿔 써도 될까요?", "%s.%s 지금 내용은 사라져요." % (_short(path, cwd), where), "파일")
    return _q("파일을 고쳐도 될까요?", "%s.%s" % (_short(path, cwd), where), "파일")


# ------------------------------------------------------------ 연결한 서비스
def _people(ti):
    who = ti.get("to") or ti.get("attendees") or ti.get("emails") or ti.get("recipients") or ti.get("emailAddress") or ti.get("email") or ""
    if isinstance(who, (list, tuple)):
        who = [str((x.get("email") or x.get("name") or "") if isinstance(x, dict) else x) for x in who]
        who = ", ".join(w for w in who[:3] if w) + (" 밖에 %d명" % (len(who) - 3) if len(who) > 3 else "")
    return str(who)[:120]


def _linked(tool, ti, cat):
    import connectors
    kind = connectors.service_of(tool)
    what = " ".join(str(ti.get("summary") or ti.get("subject") or ti.get("title") or ti.get("name") or ti.get("query") or "").split())[:60]
    who = _people(ti)
    if kind:
        lv, label = connectors.level_of(tool, ti), connectors.KINDS[kind]["label"]
        if lv == "out":
            text = {"mail": "메일을 보내도 될까요?", "calendar": "초대를 보내도 될까요?", "drive": "드라이브 파일을 공유해도 될까요?"}[kind]
            line = " ".join(x for x in ("받는 사람: %s." % who if who else "", "제목: %s." % what if what else "", "보낸 것은 되돌릴 수 없어요.") if x)
            return dict(_q(text, line, "내용", True), shut=True)
        if lv == "remove":
            return _q({"mail": "메일을 지워도 될까요?", "calendar": "일정을 지워도 될까요?", "drive": "드라이브 파일을 지워도 될까요?"}[kind], what, "내용")
        if lv == "read":
            return _q({"mail": "메일을 읽어도 될까요?", "calendar": "일정을 봐도 될까요?", "drive": "드라이브 파일을 읽어도 될까요?"}[kind], what or "읽기만 해요.", "내용")
        return _q({"mail": "메일 초안을 써 둬도 될까요?", "calendar": "일정을 적어도 될까요?", "drive": "드라이브에 파일을 넣어도 될까요?"}[kind],
                  what or ("보내지는 않아요." if kind == "mail" else ""), "내용")
    bits = tool.split("__")
    low, act = (bits[1] if len(bits) > 1 else tool).lower(), (bits[2] if len(bits) > 2 else "")
    if "gemini" in low:
        return _q("Gemini에게 물어봐도 될까요?", "내용 일부가 Google로 가요.", "내용")
    if any(k in low for k in ("chrome", "browser", "playwright", "devtools")):
        return _q("브라우저를 다뤄도 될까요?", permissions._host(ti.get("url")) or "AI가 화면을 누르거나 글자를 넣어요.", "내용")
    if "computer" in low or "desktop" in low:
        return _q("Mac 화면을 다뤄도 될까요?", "AI가 화면을 누르거나 글자를 넣어요.", "내용")
    if connectors.speaks(tool):
        return dict(_q("메시지를 보내도 될까요?", " ".join(x for x in ("받는 사람: %s." % who if who else "", "보낸 것은 되돌릴 수 없어요.") if x), "내용", True), shut=True)
    return _q("연결한 도구를 써도 될까요?", "%s." % (bits[1] if len(bits) > 1 else tool).replace("_", " "), "내용")


# ------------------------------------------------------------ 터미널 명령
def _command(cmd, cat, cwd, say, visibility):
    res = permissions.scan(cmd)
    got, extra = [], []
    if res:
        here = cwd
        for name, args in res["progs"]:
            if name == "cd" and args:
                here = os.path.join(here or "", os.path.expanduser(args[0])) if "$" not in args[0] else here
                continue
            one = _prog(name, args, here, visibility)
            if one:
                got.append(one)
            elif permissions._prog_line(name, args, cwd):
                extra.append(name)
    secret = _secret_of(res, cmd) if cat == "secret" else ""
    top = max(got, key=lambda x: x["rank"], default=None)
    if cat == "secret" and not (top and top["out"]):
        return _q("비밀번호가 든 파일을 다뤄도 될까요?", " ".join(x for x in ("%s." % secret if secret else "", "키나 비밀번호가 AI에게 보일 수 있어요.") if x))
    if cat == "servers" and not (top and top["rank"] >= 90):
        return _q("운영 중인 서버를 건드려도 될까요?", (_stmt(say) + " " if _stmt(say) else "") + "서버가 잠깐 멈출 수 있어요.")
    if cat == "hub" and not (top and top["rank"] >= 60):
        return _q("plop을 고쳐도 될까요?", _stmt(say) or "plop의 코드나 설정이 바뀔 수 있어요.")
    if cat in ("send", "outbox") and not (top and top["out"]):
        return _q("이 Mac 밖으로 보내도 될까요?" if cat == "send" else "다른 사람에게 보내도 될까요?", (_stmt(say) + " " if _stmt(say) else "") + "보낸 것은 되돌리기 어려워요.", out=True)
    if top is None:
        if cat == "press":
            return _q("화면을 누르거나 글자를 넣어도 될까요?", _stmt(say) or "AI가 한 번 눌러요.")
        if cat == "web":
            return _q("인터넷에서 읽어 와도 될까요?", _stmt(say) or "나가는 것은 없어요.")
        if res is None or cat == "unclear":
            return _q("이 명령을 실행해도 될까요?", (_stmt(say) + " " if _stmt(say) else "") + "plop이 속을 다 읽지 못한 명령이에요.")
        return _q("이 명령을 실행해도 될까요?", _stmt(say) or "Mac에서 한 번 실행돼요.")
    line = top["line"]
    if top["rank"] < 40 and say:       # 스크립트 하나 돌리기 같은 것은 AI 가 적은 설명이 더 알기 쉽다
        line = _stmt(say) or line
    if secret:
        line += " 비밀번호가 든 %s 파일도 함께 다뤄요." % secret
    rest = [x for x in got if x is not top and x["text"] != top["text"]]
    if rest and rest[0]["rank"] >= 60:
        line += " %s" % ALSO.get(rest[0]["text"], "다른 일도 함께 해요.")
    return dict(top, line=line.strip())


ALSO = {
    "파일을 지워도 될까요?": "파일 지우기도 함께 해요.",
    "프로그램을 설치해도 될까요?": "프로그램 설치도 함께 해요.",
    "GitHub에 올려도 될까요?": "GitHub에 올리기도 함께 해요.",
    "프로그램을 꺼도 될까요?": "프로그램 끄기도 함께 해요.",
}


def _secret_of(res, cmd):
    words = list((res or {}).get("words") or []) or re.findall(r"[^\s'\"=:]+", cmd)
    for w in words:
        m = _SECRET.search(str(w))
        if m:
            return m.group(1)
    return ""


def _host_name(url):
    return permissions._host(url)


def _prog(name, args, cwd, visibility):
    """프로그램 하나 → 물음. 말할 것이 없으면 None. rank 가 클수록 무거운 일."""
    plain = [a for a in args if not a.startswith("-")]
    sub = plain[0] if plain else ""
    if name in ("npx", "pnpm", "bunx", "yarn", "bun") and plain:   # npx vercel deploy → vercel deploy
        k = 1 if plain[0] in ("dlx", "exec", "x") and len(plain) > 1 else 0
        inner = plain[k].split("@")[0] if not plain[k].startswith("@") else plain[k]
        if inner in SITES or inner == "clasp":
            return _prog(inner, args[args.index(plain[k]) + 1:], cwd, visibility)
    if name == "sudo":
        return _q("관리자 권한으로 실행해도 될까요?", "Mac 전체에 영향을 줄 수 있어요.", rank=100)
    if name in ("shutdown", "reboot", "halt"):
        return _q("Mac을 끄거나 다시 켜도 될까요?", "저장하지 않은 것은 사라질 수 있어요.", rank=100)
    if name == "diskutil" and re.match(r"(?i)erase|partition", sub):
        return _q("디스크를 지워도 될까요?", "안에 있는 것이 모두 사라져요.", rank=100)
    if name == "git":
        return _git(permissions._git_args(args), args, cwd, visibility)
    if name == "gh":
        return _gh(plain, args, visibility)
    if name in permissions.DELETE:
        names = [_name(a) for a in plain]
        if not names:
            return _q("파일을 지워도 될까요?", "지운 것은 되돌릴 수 없어요.", rank=95)
        return _q("파일을 지워도 될까요?", "%s. 지운 것은 되돌릴 수 없어요." % _list(names), rank=95)
    if name in SITES and (name in ("vercel", "vc") or any(a in ("deploy", "publish") for a in plain)):
        if name in ("vercel", "vc") and sub in ("build", "dev", "pull", "inspect", "logs", "ls", "list", "whoami", "help", "link", "open", "env"):
            return None
        live = "--prod" in args or "--production" in args or name not in ("vercel", "vc", "netlify", "netlify-cli")
        return _q("인터넷에 새 판을 올려도 될까요?", "%s에 올라가요. %s" % (SITES[name], "쓰는 사람에게 바로 보여요." if live else "주소를 아는 사람만 보는 미리보기예요."), out=True, rank=90)
    if name == "clasp" and sub in ("push", "deploy", "redeploy", "undeploy", "version", "create-version", "create-deployment", "update-deployment", "delete-deployment"):
        return _q("Apps Script에 올려도 될까요?", "올리면 쓰는 사람에게 바로 반영돼요." if sub != "push" else "Google에 있는 코드가 바뀌어요.", out=True, rank=90)
    if name in STORES and "publish" in plain or name == "twine" and sub == "upload":
        return _q("누구나 받을 수 있게 공개해도 될까요?", "%s에 올라가요. 올린 판은 지우기 어려워요." % STORES[name], out=True, rank=92)
    if name in ("npm", "pnpm", "yarn", "bun", "make") and any(_DEPLOY.match(a) for a in plain):
        return _q("인터넷에 새 판을 올려도 될까요?", "이 프로젝트의 올리기 명령을 돌려요.", out=True, rank=90)
    if name == "docker" and "push" in plain[:3]:
        return _q("도커 이미지를 올려도 될까요?", "%s. %s" % (plain[-1][:60], BACK), out=True, rank=90)
    if name in ("altool", "fastlane") or name == "xcrun" and "altool" in plain or name == "xcodebuild" and any(a in ("-exportArchive", "-uploadToAppStore") for a in args):
        if name == "xcodebuild" and "-uploadToAppStore" not in args:
            return _q("앱 파일을 만들어도 될까요?", "설정에 따라 App Store Connect로 바로 올라갈 수 있어요.", out=True, rank=90)
        return _q("App Store Connect에 앱을 올려도 될까요?", "올리면 TestFlight에서 받을 수 있어요.", out=True, rank=90)
    if name == "notarytool" or name == "xcrun" and "notarytool" in plain:
        return _q("Apple에 앱 확인을 맡겨도 될까요?", "앱 파일이 Apple로 가요.", out=True, rank=88)
    if name in ("terraform", "tofu", "kubectl", "aws") and any(re.match(r"(?i)(?:apply|destroy|replace|delete|patch|scale|rm|rb|mv|terminate)", a) for a in plain):
        return _q("운영 중인 서비스를 바꿔도 될까요?", BACK, out=True, rank=92)
    if name in ("scp", "rsync", "sftp") and any(re.match(r"^[^/]+:", a) for a in plain):
        return _q("다른 컴퓨터로 보내도 될까요?", "받는 곳: %s." % _host_name(next(a for a in plain if re.match(r"^[^/]+:", a)).split(":")[0]), out=True, rank=88)
    if name == "ssh":
        host = next((a for a in plain if "@" in a), sub)
        return _q("다른 컴퓨터에서 명령을 실행해도 될까요?", "접속하는 곳: %s." % (_host_name(host) or host)[:60], rank=80)
    if name in permissions.WEB:
        urls = [a for a in plain if "://" in a or re.match(r"^[\w.-]+\.[a-z]{2,}(/|$)", a)]
        host = _host_name(urls[0]) if urls else ""
        if any(permissions.CURL_SEND.match(a) for a in args) or any(a.upper() in ("POST", "PUT", "PATCH", "DELETE") for a in plain):
            if host in ("localhost", "127.0.0.1", "0.0.0.0", "::1"):
                return None
            return _q("인터넷으로 내용을 보내도 될까요?", "%s%s" % ("받는 곳: %s. " % host if host else "", BACK), out=True, rank=85)
        return _q("인터넷에서 읽어 와도 될까요?", "%s나가는 것은 없어요." % ("%s. " % host if host else ""), "명령", rank=10)
    if name in ("kill", "pkill", "killall"):
        who = [permissions._proc_name(int(a)) for a in plain if a.isdigit()] if name == "kill" else plain[:2]
        who = [w for w in who if w]
        return _q("프로그램을 꺼도 될까요?", "%s저장하지 않은 것은 사라질 수 있어요." % ("%s. " % _list(who) if who else ""), rank=70)
    if name == "launchctl" and sub not in permissions.SUB_READ.get("launchctl", ()):
        what = os.path.basename(plain[-1]).replace(".plist", "") if len(plain) > 1 else ""
        off = sub in ("unload", "bootout", "disable", "remove", "stop")
        again = sub in ("kickstart", "start")
        return _q("늘 켜 두는 프로그램을 꺼도 될까요?" if off else "늘 켜 두는 프로그램을 다시 켜도 될까요?" if again else "Mac이 켜질 때 저절로 켜지게 해도 될까요?",
                  what[:60] + ("." if what else ""), rank=70)
    if name == "defaults" and sub not in permissions.SUB_READ.get("defaults", ()):
        return _q("Mac 설정 값을 바꿔도 될까요?", "Mac의 모양이나 움직임이 바뀔 수 있어요.", rank=70)
    if name == "security" and sub not in ("list-keychains", "default-keychain", "find-identity", "cms", "error"):
        if re.match(r"add|delete|set|import", sub):
            return _q("Mac에 저장된 비밀번호를 바꿔도 될까요?", "열쇠고리의 값이 바뀌어요.", rank=86)
        return _q("Mac에 저장된 비밀번호를 꺼내도 될까요?", "열쇠고리의 값이 AI에게 보일 수 있어요.", rank=86)
    if name == "tccutil":
        return _q("앱에 준 허용을 지워도 될까요?", "%s 다음에 쓸 때 다시 물어요." % ("%s." % plain[-1][:60] if len(plain) > 2 else ""), rank=70)
    if name in ("chmod", "chown", "chflags"):
        return _q("파일을 볼 수 있는 사람을 바꿔도 될까요?", "%s." % _name(plain[-1]) if plain else "", rank=65)
    if name in permissions.INSTALLERS and sub in permissions.INSTALL_SUB:
        what = [a for a in plain[1:] if not a.startswith(("/", "."))]
        if not what:
            return _q("필요한 프로그램을 설치해도 될까요?", "이 프로젝트가 적어 둔 것들이에요.", rank=60)
        return _q("프로그램을 설치해도 될까요?", "%s. 나중에 지울 수 있어요." % _list(what), rank=60)
    if name == "agent-desktop":
        app = next((args[i + 1] for i, a in enumerate(args[:-1]) if a == "--app"), "")
        if not permissions._prog_line(name, args, cwd):
            return None
        return _q("앱 화면을 누르거나 글자를 넣어도 될까요?", "%sAI가 대신 눌러요." % ("%s. " % app if app else ""), rank=50)
    if name == "osascript":
        apps = re.findall(r"application\s+(?:id\s+)?\\?[\"']([^\"'\\]{2,40})", " ".join(args))
        apps = [a for a in dict.fromkeys(apps) if a != "System Events"]
        return _q("Mac 앱을 대신 다뤄도 될까요?", ("%s." % _list(apps)) if apps else "앱을 조종하는 스크립트를 돌려요.", rank=50)
    if name == "open":
        app = next((args[i + 1] for i, a in enumerate(args[:-1]) if a in ("-a", "-b")), "") or (_name(plain[0]) if plain else "")
        return _q("Mac에서 열어도 될까요?", "%s." % app[:60] if app else "", rank=45)
    if name in ("mv", "cp", "ditto", "rsync") and len(plain) > 1:
        return _q("파일을 옮겨도 될까요?" if name == "mv" else "파일을 복사해도 될까요?",
                  "%s → %s" % (_list([_name(a) for a in plain[:-1]]), _short(plain[-1], cwd)), rank=42)
    if name in permissions.CODERS or name in permissions.SHELLS or permissions.SCRIPT_EXT.search(name):
        files = [a for a in [name] + plain if permissions.SCRIPT_EXT.search(a)]
        if files:
            return _q("스크립트를 돌려도 될까요?", "%s." % _name(files[0]), rank=30)
        return _q("이 명령을 실행해도 될까요?", "적어 넣은 코드를 Mac에서 한 번 돌려요.", rank=25)
    if name in ("npm", "pnpm", "yarn", "bun", "cargo", "swift", "go", "make", "uv", "xcodebuild", "pytest", "npx") and (sub or name in ("xcodebuild", "make", "pytest")):
        if name == "pytest" or re.match(r"test", sub) or "test" in args:
            return _q("시험을 돌려도 될까요?", "이 프로젝트의 시험이에요.", rank=30)
        if name == "xcodebuild" or re.match(r"build|archive", sub) or "build" in plain[:2]:
            return _q("앱을 만들어 봐도 될까요?", "Mac이 잠깐 바빠질 수 있어요.", rank=30)
        return _q("프로그램을 돌려도 될까요?", "Mac에서 한 번 돌아가요.", rank=28)
    return None


def _list(names, n=3):
    names = [str(x)[:60] for x in names if x]
    return ", ".join(names[:n]) + (" 밖에 %d개" % (len(names) - n) if len(names) > n else "")


# ------------------------------------------------------------ 깃과 GitHub
def git_out(args, cwd):
    try:
        p = subprocess.run(["git"] + args, cwd=cwd or None, capture_output=True, text=True, timeout=GIT_WAIT,
                           env=dict(os.environ, GIT_OPTIONAL_LOCKS="0", GIT_TERMINAL_PROMPT="0"))
        return p.stdout.strip() if p.returncode == 0 else None
    except (OSError, ValueError, subprocess.SubprocessError):
        return None


def slug(url):
    """원격 주소 → (사이트 이름, "주인/저장소"). 모르는 곳이면 (호스트, "")."""
    m = re.match(r"^(?:[a-z+]+://)?(?:[^@/]+@)?([\w.-]+)(?::\d+)?[:/]+([\w.-]+/[\w.-]+?)(?:\.git)?/?$", str(url or "").strip())
    if not m:
        return "", ""
    host = m.group(1).lower()
    return HOSTS.get(host, m.group(1)), m.group(2)


def _git(sub_args, args, cwd, visibility):
    sub = sub_args[0] if sub_args else ""
    if "-C" in args and args.index("-C") + 1 < len(args) and "$" not in args[args.index("-C") + 1]:
        cwd = os.path.join(cwd or "", os.path.expanduser(args[args.index("-C") + 1]))
    if sub == "clean":
        return _q("저장하지 않은 파일을 지워도 될까요?", "기록에 없는 파일이 사라져요. 되돌릴 수 없어요.", rank=95)
    if sub == "push":
        return _push(sub_args[1:], cwd, visibility)
    if sub in ("reset", "restore") or sub == "checkout" and ("--" in sub_args or "." in sub_args):
        if sub == "reset" and "--hard" not in sub_args:
            return None
        return _q("고친 것을 되돌려도 될까요?", "저장하지 않은 바뀜이 사라져요.", rank=75)
    if sub == "commit":
        return _q("바뀐 것을 기록해도 될까요?", "이 Mac 안에만 남아요.", rank=20)
    if sub == "clone":
        url = next((a for a in sub_args[1:] if not a.startswith("-")), "")
        return _q("저장소를 받아 와도 될까요?", "%s." % (slug(url)[1] or permissions._host(url) or url)[:60], rank=20)
    if sub in ("pull", "fetch"):
        return _q("저장소의 새 내용을 받아 와도 될까요?", "나가는 것은 없어요.", rank=15)
    if sub in ("merge", "rebase", "cherry-pick"):
        return _q("가지를 합쳐도 될까요?", "%s." % " ".join(a for a in sub_args[1:3] if not a.startswith("-"))[:60], rank=40)
    return None


def _push(rest, cwd, visibility):
    plain = [a for a in rest if not a.startswith("-")]
    flags = {a.split("=")[0] for a in rest if a.startswith("-")}
    where, repo, n = "GitHub", "", None
    top = git_out(["rev-parse", "--show-toplevel"], cwd) if cwd and os.path.isdir(cwd) else None
    remote = plain[0] if plain else "origin"
    ref = plain[1] if len(plain) > 1 else ""
    url = remote if "://" in remote or "@" in remote else (git_out(["remote", "get-url", remote], cwd) if top else None)
    if url:
        site, repo = slug(url)
        where = site or ("이 Mac의 다른 폴더" if os.path.exists(os.path.expanduser(url)) else "저장소")
    if "--delete" in flags or "-d" in flags or ref.startswith(":"):
        return _q("%s의 가지를 지워도 될까요?" % where, "%s." % (ref.lstrip(":") or "고른 가지"), out=True, rank=94)
    if top and "--all" not in flags and "--mirror" not in flags and "--tags" not in flags:
        src, _, dst = (ref or "HEAD").lstrip("+").partition(":")
        dst = dst or (src if src != "HEAD" else git_out(["rev-parse", "--abbrev-ref", "HEAD"], cwd) or "")
        base = "%s/%s" % (remote, dst.replace("refs/heads/", ""))
        if git_out(["rev-parse", "--verify", "--quiet", base], cwd):
            files = git_out(["diff", "--name-only", "%s...%s" % (base, src or "HEAD")], cwd)
        else:   # 처음 올리는 가지: 이 원격에 없는 커밋이 바꾼 파일
            files = git_out(["log", "--name-only", "--format=", src or "HEAD", "--not", "--remotes=" + remote], cwd)
        if files is not None:
            n = len({x for x in files.splitlines() if x.strip()})
    line = "바뀐 파일 %d개가 나가요." % n if n else "이 폴더에서 고친 것이 나가요."
    with oops.quiet():
        vis = visibility(repo) if visibility and repo and where == "GitHub" else None
        if vis == "public":
            line += " 공개 저장소라 누구나 볼 수 있어요."
        elif vis == "private":
            line += " 비공개 저장소예요."
    if {"--force", "-f", "--force-with-lease", "--mirror"} & flags or ref.startswith("+"):
        return _q("%s 기록을 덮어써도 될까요?" % where, "거기 있던 기록이 사라지고, 되돌릴 수 없어요.", out=True, rank=93)
    return _q("%s에 올려도 될까요?" % where, line, out=True, rank=93)


def _flag(args, *names):
    for i, a in enumerate(args):
        if a in names and i + 1 < len(args):
            return args[i + 1]
        for n in names:
            if a.startswith(n + "="):
                return a.split("=", 1)[1]
    return ""


def _gh(plain, args, visibility):
    a, b = (plain + ["", ""])[:2]
    title = " ".join(_flag(args, "--title", "-t").split())[:60]
    num = next((x for x in plain[2:] if re.fullmatch(r"#?\d+", x)), "").lstrip("#")
    if a == "pr" and b == "create":
        return _q("GitHub에 PR을 만들어도 될까요?", "%s저장소를 보는 사람이 모두 볼 수 있어요." % ("제목: %s. " % title if title else ""), out=True, rank=91)
    if a == "pr" and b == "merge":
        return _q("PR을 합쳐도 될까요?", "%s원본 가지에 들어가요." % ("PR #%s. " % num if num else ""), out=True, rank=92)
    if a == "pr" and b in ("close", "reopen", "edit", "ready"):
        return _q("GitHub의 PR을 바꿔도 될까요?", "PR #%s." % num if num else "", out=True, rank=88)
    if a in ("pr", "issue") and b in ("comment", "review", "create"):
        return _q("GitHub에 글을 남겨도 될까요?", "%s저장소를 보는 사람이 모두 볼 수 있어요." % ("제목: %s. " % title if title else ""), out=True, rank=88)
    if a == "issue" and b in ("close", "reopen", "edit", "delete"):
        return _q("GitHub의 이슈를 바꿔도 될까요?", "이슈 #%s." % num if num else "", out=True, rank=88)
    if a == "release" and b in ("create", "upload", "delete", "edit"):
        return _q("GitHub에 새 판을 공개해도 될까요?" if b != "delete" else "GitHub의 판을 지워도 될까요?", " ".join(x for x in plain[2:3])[:40], out=True, rank=92)
    if a == "repo" and b == "delete":
        return _q("GitHub 저장소를 지워도 될까요?", "%s. 되돌릴 수 없어요." % (plain[2] if len(plain) > 2 else "이 저장소")[:60], out=True, rank=99)
    if a == "repo" and b == "create":
        return _q("GitHub에 저장소를 만들어도 될까요?", "%s%s" % ("%s. " % plain[2][:60] if len(plain) > 2 else "", "누구나 볼 수 있는 공개 저장소예요." if "--public" in args else "비공개예요." if "--private" in args else ""), out=True, rank=90)
    if a == "repo" and b in ("edit", "rename", "transfer", "archive"):
        if _flag(args, "--visibility") == "public":
            return _q("GitHub 저장소를 공개해도 될까요?", "누구나 볼 수 있게 돼요.", out=True, rank=96)
        return _q("GitHub 저장소 설정을 바꿔도 될까요?", "%s." % plain[2][:60] if len(plain) > 2 else "", out=True, rank=88)
    if a == "gist" and b == "create":
        return _q("GitHub에 글을 올려도 될까요?", "주소를 아는 사람은 볼 수 있어요.", out=True, rank=88)
    if a in ("secret", "variable") and b in ("set", "delete"):
        return _q("GitHub에 비밀 값을 넣어도 될까요?" if b == "set" else "GitHub의 비밀 값을 지워도 될까요?", "%s." % plain[2][:40] if len(plain) > 2 else "", out=True, rank=88)
    if a == "workflow" and b in ("run", "enable", "disable") or a == "run" and b in ("rerun", "cancel", "delete"):
        return _q("GitHub의 자동 실행을 돌려도 될까요?", "%s." % plain[2][:40] if len(plain) > 2 else "", out=True, rank=85)
    if a == "api":
        how = (_flag(args, "--method", "-X") or ("POST" if any(x in ("-f", "-F", "--field", "--raw-field", "--input") for x in args) else "GET")).upper()
        if how == "GET":
            return None
        return _q("GitHub의 내용을 바꿔도 될까요?", BACK, out=True, rank=88)
    return None


def of_row(a, more, visibility=None):
    """저장된 확인 한 줄(asks) → 카드 말. 만들 때 적어 둔 것(more.plain)이 있으면 그것."""
    p = more.get("plain") if isinstance(more, dict) else None
    if isinstance(p, dict) and p.get("text"):
        return p
    if not a.get("tool_name"):
        return None
    try:
        ti = json.loads(a["tool_input"]) if isinstance(a.get("tool_input"), str) else (a.get("tool_input") or {})
    except ValueError:
        ti = {}
    return make(a["tool_name"], ti, a.get("cat"), None, (more or {}).get("say") or "", bool(a.get("mac")), visibility)
