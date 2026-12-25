# -*- coding: utf-8 -*-
"""마지막 카드(lastask)의 쉬운 말. 적어 둔 것을 읽어 물음, 한두 문장, 단추 이름, 펼친 글을 짓는다.

  rows(rec)        → 줄마다 {id, group, text, line, detail, needs, grave, skip}
  card(rec, items) → {ask, yes, no, line, full, say, detail, label, only}

- 말만 고른다. 무엇을 막고 무엇을 허락할지는 lastask 가 원래 명령 전체로 견준다.
- 정해진 꼴로 다 읽어 낸 명령만 풀어 쓴다. 조금이라도 모르는 것이 있으면 짐작하지 않고 '명령 1개를 실행해요'로 적어 명령을 보게 한다.
- full: 한 줄만 읽고도 무엇을 하는지 다 알 수 있나. 아니면 명령을 펼쳐 볼 수 있는 화면에서만 허락된다.
- 물음(ask)과 say 는 알림에도 나가므로 메일 제목, 받는 사람, 파일 이름을 넣지 않는다.
"""
import json
import os
import re
import shlex

import oops
import plainask
from addonplan import josa

LINE = 240                 # 옛 화면이 읽는 한 줄의 길이
GONE = "지우면 되돌릴 수 없어요."
LOGIN = " 에 로그인하기"
SEE = "명령 보기에서 확인해 주세요."
YES = {"지우기": "지워요", "보내기": "보내요", "올리기": "올려요", "실행하기": "실행해요", "넣기": "넣어요"}
_CD = re.compile(r"\s*cd\s+(?:'([^'$`]*)'|\"([^\"$`\\]*)\"|((?!-)(?:~/)?[^\s;&|'\"$`\\<>(){}*?\[\]#!~]+))\s*&&\s*(\S.*)$", re.S)
_ODD = re.compile(r"[$`|;<>(){}*?\[\]\\\n#!~]|&(?!&)(?<!&&)")   # 이 글자가 있으면 셸이 다르게 읽을 수 있다: 풀어 쓰지 않는다
_FORCE = ("-f", "--force", "--force-with-lease")


def _place(path):
    """폴더 → 프로젝트의 우리말 이름, 없으면 폴더 이름."""
    import siteopts
    name = None
    with oops.quiet():
        name = siteopts.project_of_dir(path)
    return name or os.path.basename(str(path or "").rstrip("/")) or "/"


def _fixed(name):
    """'고친 책방을'. 영어로 끝나는 이름은 받침을 알 수 없어 'PlantDeck 고친 것을'."""
    return "고친 %s%s" % (name, josa(name, "을/를")) if re.search(r"[가-힣]$", name) else "%s 고친 것을" % name


def _what(gone, cwd):
    """지우는 것들 → '파일 2개' '폴더 1개' '파일과 폴더 3개'."""
    n = sum(os.path.isdir(os.path.join(cwd or "/", p)) for p in gone)
    return "%s %d개" % ("폴더" if n == len(gone) else "파일과 폴더" if n else "파일", len(gone))


def split(x):
    """→ (도는 폴더, 옮겨 가는 cd 를 뺀 명령)."""
    cmd, cwd = str(x["input"].get("command") or "").strip(), x.get("cwd") or ""
    m = _CD.match(cmd)
    if not m:
        return cwd, cmd
    return os.path.normpath(os.path.join(cwd or "/", m[1] or m[2] or os.path.expanduser(m[3] or ""))), m[4].strip()


def _short(path):
    return str(path).replace(os.path.expanduser("~"), "~", 1)


def _remapped(remote, cwd):
    """git 설정이 적힌 것과 다른 가지로 올리거나 다른 것까지 함께 올리게 되어 있나."""
    for row in (plainask.git_out(["config", "--get-regexp", r"^(push\.|remote\..*\.(push|mirror)$)"], cwd) or "").splitlines():
        key, _, val = row.partition(" ")
        if key.startswith("remote.") and not key.startswith("remote.%s." % remote):
            continue
        if (key, val) not in {("push.default", v) for v in ("simple", "current", "nothing", "matching")} | {("push.autosetupremote", "true"), ("push.autosetupremote", "false"), ("push.followtags", "false")}:
            return True
    return False


def _known(cwd, job):
    """이름만 적어도 어디인지 알 수 있는 폴더: 프로젝트이거나 plop 이 이 일에 연 자리와 그 원본."""
    import siteopts
    import worksite
    with oops.quiet():
        rp = os.path.realpath(cwd)
        return bool(siteopts.project_of_dir(cwd)) or any(rp == os.path.realpath(d) for s in worksite.load(job)["sites"] for d in (s["origin"], s.get("dir")) if d)
    return False


def _step(words, cwd):
    """명령 하나 → (갈래, …). 모르면 None."""
    name, rest = words[0], words[1:]
    if name == "git" and rest[:1] == ["push"]:
        opts, plain = [w for w in rest[1:] if w.startswith("-")], [w for w in rest[1:] if not w.startswith("-")]
        if len(plain) < 2 or any(o not in ("-u", "--set-upstream", "-q", "--quiet", *_FORCE) for o in opts):
            return None
        if any(not re.fullmatch(r"\+?[\w./-]+(?::[\w./-]+)?", w) for w in plain):
            return None
        to = (plainask.git_out(["remote", "get-url", "--push", "--all", plain[0]], cwd) or "").split() if os.path.isdir(cwd) else []   # 받아 오는 곳과 올리는 곳이 다를 수 있다
        site, repo = plainask.slug(to[0]) if len(to) == 1 else ("", "")
        if len(to) == 1 and to[0].startswith("/") and not to[0].startswith("/Volumes/"):
            site, repo = "이 Mac", _short(to[0])
        if not repo or _remapped(plain[0], cwd) or "HEAD" in plain[1:]:
            return None
        refs = []
        for w in plain[1:]:
            a, _, b = w.lstrip("+").partition(":")
            a, b = a.replace("refs/heads/", ""), (b or a).replace("refs/heads/", "")
            refs.append((a, b))
        return "push", site, repo, refs, any(o in _FORCE for o in opts) or any(w.startswith("+") for w in plain[1:])
    if name == "rm":
        gone = [w for w in rest if not w.startswith("-")]
        return ("rm", gone) if gone and all(re.fullmatch(r"-[rRfv]+", w) for w in rest if w.startswith("-")) else None
    if name in ("sh", "bash", "zsh", "python3", "node") and rest and not rest[0].startswith("-"):
        return "run", rest[0], rest[1:]
    if name.startswith("./") and len(name) > 2:
        return "run", name[2:], rest
    return None


def read(x):
    """적어 둔 명령 → [(갈래, …)]. 하나라도 모르면 None."""
    if x["tool"] != "Bash" or x.get("redo"):
        return None
    cwd, cmd = split(x)
    cmd = re.sub(r"\s+2>&1\s*$", "", cmd)
    if _ODD.search(cmd) or not os.path.isdir(cwd or ""):
        return None
    try:
        out = [shlex.split(p) for p in cmd.split("&&")]   # 따옴표 속의 && 에서 나뉘면 따옴표가 안 맞아 모르는 명령이 된다
    except ValueError:
        return None
    steps = [_step(s, cwd) if s else None for s in out]
    return steps if all(steps) else None


def _mail(x):
    """메일이면 {to: [주소], subject, files}. 아니면 None."""
    ti = x["input"]
    if x["tool"] == "플롭 직접 전송":
        head = dict(r.split("  ", 1) for r in str(ti.get("what") or "").split("\n\n")[0].split("\n") if "  " in r)
        if not head.get("받는 사람"):
            return None
        return {"to": re.split(r"\s*,\s*", head["받는 사람"].strip()), "subject": head.get("제목") or "", "files": head.get("첨부") or ""}
    import connectors
    if connectors.service_of(x["tool"]) != "mail" or connectors.level_of(x["tool"], ti) != "out" or not ti.get("to"):
        return None
    who = []
    for k in ("to", "cc", "bcc"):
        v = ti.get(k) or []
        who += [str(p.get("email") or p.get("name") or "") if isinstance(p, dict) else str(p) for p in (v if isinstance(v, (list, tuple)) else re.split(r"\s*,\s*", str(v)))]
    return None if not all(who) else {"to": who, "subject": str(ti.get("subject") or ""), "files": "있어요" if any("attach" in k.lower() and ti[k] for k in ti) else ""}


def _names(names, most=4):
    return (", ".join(names), True) if len(names) <= most else ("%s 밖에 %d개" % (", ".join(names[:most]), len(names) - most), False)


def _fact(x):
    """적어 둔 동작 하나 → {kind, text, says: [문장], full, grave, push?, n?}."""
    mail, steps = None, read(x)
    if not steps and x["tool"] != "Bash":
        with oops.quiet():
            mail = _mail(x)
    if mail:
        who = _names(mail["to"], 5)[0]
        says = ["%s에게 '%s' 메일을 보내요." % (who, " ".join(mail["subject"].split())) if mail["subject"] else "%s에게 제목 없는 메일을 보내요." % who]
        if mail["files"]:
            says.append("첨부: %s." % mail["files"])
        return {"kind": "보내기", "text": "메일 보내기", "says": says, "full": False, "grave": False, "mail": True}   # 본문은 펼쳐야 보인다
    if not steps:
        title = str(x["title"])
        if x["tool"] != "Bash" or x.get("redo"):
            last = title.split(" ")[-1]
            return {"kind": last if last in YES else "실행하기", "text": title, "full": False, "grave": bool(x.get("grave")), "other": True,
                    "says": ["'%s'%s 해요." % (title, josa(title, "을/를"))] + ([x["line"].rstrip(". ") + "."] if x["line"] else [])}
        inside = [] if "명령" in title or "스크립트" in title else ["'%s'%s 들어 있어요." % (title, josa(title, "이/가"))]
        inside += [x["line"].rstrip(". ") + "."] if x["line"] else []   # 공개 저장소라는 말 같은 알림은 못 풀어도 남긴다
        return {"kind": "실행하기", "text": "명령 실행하기", "says": ["명령 1개를 실행해요."] + inside, "inside": inside, "full": False, "grave": bool(x.get("grave")), "blind": True}
    cwd = split(x)[0]
    where, says, full, main = _place(cwd), [], True, next((s for s in steps if s[0] != "run"), None)
    out = {"kind": {"push": "올리기", "rm": "지우기"}.get(main and main[0], "실행하기"), "grave": bool(x.get("grave")), "push": [], "gone": [], "cwd": cwd}
    done = False
    for s in steps:
        if s[0] == "push":
            out["push"].append(s[1:])
            out["grave"] = out["grave"] or s[4]
        elif s[0] == "rm":
            names, all_ = _names(s[1])
            full, out["grave"], out["gone"] = full and all_ and _known(cwd, x["job"]), True, out["gone"] + s[1]
            says.append("%s 폴더에서 %s%s 지워요." % (where, names, josa(names, "을/를")))
        else:
            # 스크립트 속은 펼친 글에도 없다. 폴더와 이름을 여기 다 적고, 내용은 lastask 의 지문이 붙든다(바뀌면 다시 여쭌다)
            full = full and _known(cwd, x["job"])
            when = "" if not main else "그다음 " if done else {"push": "올리기 전에 ", "rm": "지우기 전에 "}[main[0]]
            says.append("%s%s 폴더의 스크립트 %s를 돌려요%s." % (when, where, s[1], "(붙인 값: %s)" % " ".join(s[2]) if s[2] else ""))
        done = done or s is main
    if out["gone"]:
        says.append(GONE)
    if "공개 저장소라" in x["line"] and "비공개" not in x["line"]:
        out["open"] = True
    return dict(out, says=says, full=full, text="%s에 올리기" % out["push"][0][0] if out["push"] else "%s 지우기" % _what(out["gone"], cwd) if out["gone"] else "스크립트 돌리기")


def _pushes(facts):
    """같은 저장소로 가는 것은 한 문장으로."""
    got = {}
    for f in facts:
        for site, repo, refs, force in f.get("push") or []:
            g = got.setdefault((site, repo), {"refs": [], "force": [], "open": False})
            g["refs"] += [r for r in refs if r not in g["refs"]]
            g["force"] += [b for _, b in refs] if force else []
            g["open"] = g["open"] or bool(f.get("open"))
    out = []
    for (site, repo), g in got.items():
        same = [b for a, b in g["refs"] if a == b]
        out.append("%s의 %s 저장소에 올려요%s." % (site, repo, "(가지 %s)" % ", ".join(same) if same else ""))
        for src in dict.fromkeys(a for a, b in g["refs"] if a != b):
            out.append("%s의 내용이 가지 %s 쪽으로 가요." % (src, ", ".join(b for a, b in g["refs"] if a == src and a != b)))
        if g["force"]:
            out.append("가지 %s에 있던 기록은 덮어써서 사라져요." % ", ".join(dict.fromkeys(g["force"])))
        if g["open"]:
            out.append("공개 저장소라 누구나 볼 수 있어요.")
    return out


def _site(s):
    return " ".join(t for t in ("파일 %d개를 원본에 넣어요." % s["n"], s["bad"].rstrip(". ") + "." if s["bad"] else "") if t)


_MAIL = {"to": "받는 사람", "cc": "함께 받는 사람", "bcc": "숨은 받는 사람", "subject": "제목", "body": "본문"}


def _letter(ti):
    """메일을 사람이 읽는 꼴로. 이름을 모르는 칸도 빼지 않고 그대로 적는다."""
    one = lambda v: ", ".join(p if isinstance(p, str) else json.dumps(p, ensure_ascii=False) for p in v) if isinstance(v, (list, tuple)) else v if isinstance(v, str) else json.dumps(v, ensure_ascii=False)
    keys = [k for k in _MAIL if ti.get(k)] + [k for k in ti if k not in _MAIL]
    return "\n".join("%s:%s%s" % (_MAIL.get(k, k), "\n" if k == "body" else " ", one(ti[k])) for k in sorted(keys, key=lambda k: k == "body"))


def _block(x, says=True):
    """펼친 글의 한 덩이: 무엇을 하는지 한 줄(says), 어느 폴더인지, 그 아래 명령 그대로."""
    f = _fact(x)
    if x["tool"] != "Bash" or x.get("redo"):
        body = _letter(x["input"]) if f.get("mail") and x["tool"] != "플롭 직접 전송" else x["detail"]
        return "%s\n%s" % (x["title"], body) if says else body
    cwd, cmd = split(x)
    where = _place(cwd) + " 폴더"
    if not f["full"] or f["grave"] or any("스크립트" in s for s in f["says"]):   # 어느 폴더인지에 따라 뜻이 달라진다: 주소까지
        where = "%s(%s)" % (where, _short(cwd))
    if f.get("blind") and re.search(r"\bgit\b", cmd):   # 못 푼 명령도 어디로 올라갈 수 있는지는 보인다. 카드가 뜬 뒤에 바뀌면 줄이 달라져 새로 여쭌다
        import lastask
        for d in lastask._dirs(x["input"]["command"], x.get("cwd") or "/"):   # cd 와 -C 로 가는 곳까지
            to = dict.fromkeys(r.split("\t")[1].replace(" (push)", "") for r in ((plainask.git_out(["remote", "-v"], d) if os.path.isdir(d) else "") or "").splitlines() if r.endswith("(push)"))
            if to:
                where += "\n%s 에서 올리는 곳: %s" % (_short(d), ", ".join(re.sub(r"//[^/@]*@", "//", u) for u in to))
    if "&&" in cmd and not re.search(r"['\"\\\n]", cmd):
        cmd = re.sub(r"\s*&&\s*", " &&\n", cmd)
    return "\n".join(([" ".join(_pushes([f]) + f["says"])] if says else []) + [where, cmd])


def rows(rec):
    """카드에 보일 줄들. id 로 하나씩 뺀다."""
    out = []
    for s in rec.get("sites") or []:
        more = s["n"] - len(s["files"])
        out.append({"id": "m:%d:%s" % (s["job"], s["name"]), "group": "원본에 넣기", "text": _place(s["origin"]), "line": _site(s),
                    "detail": "\n".join(s["files"] + (["밖에 %d개" % more] if more > 0 else [])), "needs": s.get("needs") or []})
    if rec.get("fix"):
        out.append({"id": "fix", "group": "원본에 넣기", "text": "plop 고친 것", "line": rec["fix"].get("say") or "", "detail": ""})
    if rec.get("ship"):
        out.append({"id": "ship", "group": "올리기", "text": rec["ship"]["what"], "line": rec["ship"].get("how") or "", "detail": "",
                    "needs": [x["id"] for x in out]})   # 원본에 안 넣은 것을 올릴 수는 없다
    for x in rec.get("items") or []:
        f = _fact(x)
        out.append({"id": x["id"], "group": f["kind"], "text": f["text"], "line": "\n".join(_pushes([f]) + f["says"]),
                    "detail": _block(x, says=False), "grave": f["grave"]})
    for x in rec.get("holds") or []:
        out.append({"id": x["id"], "group": "정한 대로 하기", "text": x["q"], "line": " ".join(("'%s' 쪽으로 할게요. %s" % (x["pick"], x["does"])).split()), "detail": ""})
    for r in out:
        r.setdefault("needs", [])
        r["skip"] = True
    return out


def card(rec, items, chose=(), hand=()):
    sites, acts = rec.get("sites") or [], [(x, _fact(x)) for x in rec.get("items") or []]
    facts, says, full = [f for _, f in acts], [], all(f["full"] for _, f in acts)
    name = _place(sites[0]["origin"]) if sites else ""
    # 한두 문장
    if sites:
        says.append("%s를 원본에 넣어요." % ", ".join("%s 파일 %d개" % (_place(s["origin"]), s["n"]) for s in sites))
        says += [s["bad"].rstrip(". ") + "." for s in sites if s["bad"]]
    if rec.get("fix"):
        says.append("plop에서 고친 것을 원본에 넣어요.")
    if rec.get("ship"):
        says.append("%s: 올려요. %s" % (rec["ship"]["what"], rec["ship"].get("how") or ""))
    says += _pushes(facts)
    blind = [f for f in facts if f.get("blind")]
    for f in facts:
        says += [] if f in blind else [s for s in f["says"] if s not in says or s != GONE and f.get("gone")]   # 이름이 같은 다른 폴더에서 지우는 것은 따로 적는다
    if blind:
        says += ["명령 %d개를 실행해요." % len(blind)] + list(dict.fromkeys(s for f in blind for s in f["inside"]))
    says += ["%s '%s' 쪽으로 할게요. %s" % (x["q"], x["pick"], x["does"]) for x in rec.get("holds") or []]
    fold = "내용" if facts and all(f.get("mail") for f in facts) else "명령" if acts else "파일"
    see = SEE.replace("명령", fold)
    tail = [] if full else [see]
    line = "\n".join(" ".join(s.split()) for s in says)   # 문장마다 한 줄: 옮긴 말에서 앞 문장과 섞이지 않는다
    if len(line) + len(SEE) > LINE:
        full, line, tail = False, line[:LINE - len(SEE) - 2].rsplit(None, 1)[0] + "…", [see]
    line = "\n".join(([line] if line else []) + tail + ["%s 로그인은 직접 해 주세요." % h[:-len(LOGIN)] if h.endswith(LOGIN) else "직접 해 주실 것: %s." % h.rstrip(". ") for h in hand])
    # 물음과 단추: 가장 되돌리기 어렵거나 바깥으로 나가는 일의 이름으로
    kinds = [f["kind"] for f in facts] + (["올리기"] if rec.get("ship") else [])
    yes = next((k for k in ("지우기", "보내기", "올리기") if k in kinds), None)
    site = next((p[0] for f in facts for p in f.get("push") or []), "")
    gone = [os.path.join(f["cwd"], p) for f in facts for p in f.get("gone") or []]
    if yes == "지우기" and gone:
        ask = "%s를 지울까요?" % _what(gone, "/")
    elif yes == "보내기" and any(f["text"] == "메일 보내기" for f in facts):
        ask = "메일을 보낼까요?"
    elif yes == "올리기":
        repo = next((p[1].split("/")[-1] for f in facts for p in f.get("push") or []), "")
        ask = "%s %s올릴까요?" % (_fixed(name) if name else "%s 저장소를" % repo if repo else "고친 것을", site + "에 " if site else "")
    elif yes or any(f.get("other") for f in facts):
        yes, ask = yes or next(f["kind"] for f in facts if f.get("other")), "적어 둔 동작 %d개를 할까요?" % len(facts)   # 제목은 AI 가 쓴 글일 수 있어 알림에 싣지 않는다
    elif blind:
        yes, ask = "실행하기", "명령 %d개를 실행할까요?" % len(blind)
    elif facts:
        yes, ask = "실행하기", "스크립트를 돌릴까요?"
    elif rec.get("holds"):
        yes, ask = "진행하기", "정해 둔 대로 할까요?"
    else:
        n = len({s["origin"] for s in sites})
        yes, ask = "넣기", "%s 원본에 넣을까요?" % ("%d곳에서 고친 것을" % n if n > 1 else _fixed(name or "plop"))
    # 펼친 글
    mine = [r for r in items if r["group"] == "원본에 넣기"]
    blocks = ["%s: %s\n%s" % (r["text"], r["line"], r["detail"]) for r in mine] + [_block(x) for x, _ in acts]
    blocks += ["%s\n%s" % (r["text"], r["line"]) for r in items if r["id"] == "ship" or r["group"] == "정한 대로 하기"]
    blocks += ["대신 정한 것\n" + "\n".join(chose)] if chose else []
    blocks += ["직접 해 주실 것\n" + "\n".join(hand)] if hand else []
    groups = [r["group"] for r in items]
    return {"ask": ask, "yes": yes, "no": "고친 것 버리기" if mine else "하지 않기", "line": line, "full": full,
            "say": " · ".join("%s %d개" % (g, groups.count(g)) for g in dict.fromkeys(groups)),
            "detail": "\n\n".join(b.strip() for b in blocks), "label": fold,
            "only": [r["id"] for r in items if r not in mine] if mine and len(mine) < len(items) else []}
