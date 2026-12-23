#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plop 일에 붙는 PreToolUse 훅 (guard-1203). guard_hook.py <일 번호> <data 폴더>

- 강제 올리기(push --force 등)는 막는다: 다른 작업이 올린 것을 지울 수 있다.
- 처음 만지는 git 저장소는 그때 백업한다(가지 끝 기록 + 저장 안 한 바뀜 stash create). 지우는 git 명령 앞에서도 한 번 더.
- 이 줄이 다루지 않던 작업 폴더에 다른 작업의 저장 안 한 바뀜이 있거나 그 폴더에서 다른 AI 가 돌고 있으면
  처음 한 번은 멈추고 까닭을 알린다(같은 것을 다시 하면 허용).
무엇이 틀려도 막지 않고 지나간다(일을 멈추게 하지 않는다).
"""
import json, os, re, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
WRITE_TOOLS = ("Edit", "Write", "MultiEdit", "NotebookEdit")
FORCE = re.compile(r"\bgit\b[^;&|\n]*\bpush\b[^;&|\n]*(?:\s(?:--force|--force-with-lease|--force-if-includes|-f|-[a-z]*f[a-z]*)(?=\s|=|$)|\s\+[\w/.:-]+)")
MUTATE = re.compile(r"\bgit\b[^;&|\n]*\b(commit|push|reset|checkout|restore|clean|merge|rebase|cherry-pick|stash|am|apply|switch|pull|revert)\b"
                    r"|(^|[\s;&|(])(rm|mv|cp|rsync|tee|truncate|ditto)\s|sed\s+-i|\s>>?\s*[\w~/\"'.]")
DESTRUCT = re.compile(r"\bgit\b[^;&|\n]*\b(reset\s+[^;&|\n]*--hard|checkout\s+[^;&|\n]*--\s|checkout\s+\.|restore\b|clean\s+-[a-z]*f|stash\s+(drop|clear)|switch\s+[^;&|\n]*(-f|--discard-changes))")
PUSH_ONLY = re.compile(r"^\s*(cd\s+\S+\s*&&\s*)?git\s+(-C\s+\S+\s+)?(push|fetch|status|log|diff|show)\b[^;&|\n]*$")   # site-1210 원본에서 해도 되는 것
DIRS = re.compile(r"(?:^|[;&|(]\s*)cd\s+(\"[^\"]+\"|'[^']+'|[^\s;&|]+)|\bgit\s+-C\s+(\"[^\"]+\"|'[^']+'|[^\s;&|]+)")


def deny(reason):
    print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
                                             "permissionDecisionReason": reason}}, ensure_ascii=False))
    sys.exit(0)


def _unq(s):
    s = s.strip()
    if len(s) > 1 and s[0] == s[-1] and s[0] in "\"'":
        s = s[1:-1]
    return os.path.expanduser(s)


def _ship_turn(data, jid):
    try:
        import sqlite3
        import oldnames
        c = sqlite3.connect("file:%s?mode=ro" % oldnames.db(data), uri=True, timeout=2)
        row = c.execute("SELECT v FROM kv WHERE k=?", ("ship_run:%d" % jid,)).fetchone()
        c.close()
        return bool(row and row[0] and time.time() - float(json.loads(row[0])) < 6 * 3600)
    except Exception:
        return False


def site_check(jid, data, tool, ti, targets):
    """site-1210 각자 자리: git 저장소 원본 폴더에 바로 쓰려 하면 자리를 먼저 열라고 막는다.
    올리기 허락을 받은 차례, 결과물 자리·plop 코드·자리 안, push 처럼 파일을 안 바꾸는 git 은 지나간다. 같은 저장소는 두 번까지만 막는다(자리를 못 여는 저장소에서 멈추지 않게)."""
    try:
        sys.path.insert(0, HERE)
        import devkit
        import worksite
        if not worksite.on() or _ship_turn(data, jid):
            return
        if worksite._site_mode(jid, data) == "direct" if hasattr(worksite, "_site_mode") else False:   # site-1211(174)
            return
        if tool == "Bash" and PUSH_ONLY.match(str(ti.get("command") or "")):
            return
        sf = os.path.join(data, "site", "hook-%d.json" % jid)
        try:
            with open(sf, encoding="utf-8") as fh:
                st = json.load(fh)
        except Exception:
            st = {}
        for t in targets[:4]:
            top = worksite.top_of(t)
            if not top or worksite.exempt(top):
                continue
            n = int(st.get(top) or 0)
            if n >= 2:
                continue
            st[top] = n + 1
            os.makedirs(os.path.dirname(sf), exist_ok=True)
            with open(sf, "w", encoding="utf-8") as fh:
                json.dump(st, fh, ensure_ascii=False)
            deny("이 폴더(%s)는 원본이에요. plop 에서는 코드 일을 원본이 아닌 이 일만의 자리에서 고쳐요. 먼저 `%s` 를 돌려 자리를 받고, "
                 "같은 파일을 그 자리 경로에서 고쳐 주세요. 원본 가지에 합치기는 plop 이 검토 뒤에 해요. 자리를 열 수 없다는 답이 나오면 같은 것을 다시 하면 돼요."
                 % (top, devkit.command(os.path.join(HERE, "worksite.py"), "open", top, jid)))
    except SystemExit:
        raise
    except Exception:
        pass


def _super(jid):
    """macallow-1211-super 이 일이 Super 단계인가. 틀리면 아님."""
    try:
        sys.path.insert(0, HERE)
        import permmode
        return bool(permmode.ultra(jid))
    except Exception:
        return False


def main():
    jid = int(sys.argv[1])
    data = sys.argv[2]
    d = json.load(sys.stdin)
    tool = d.get("tool_name") or ""
    ti = d.get("tool_input") or {}
    cwd = d.get("cwd") or os.path.expanduser("~")
    targets, destructive = [], False
    if tool in WRITE_TOOLS:
        p = ti.get("file_path") or ti.get("notebook_path")
        if not p:
            return
        targets = [p if os.path.isabs(p) else os.path.join(cwd, p)]
    elif tool == "Bash":
        cmd = str(ti.get("command") or "")
        forced = bool(FORCE.search(cmd))
        if forced and _super(jid):   # macallow-1211-super Super 면 막지 않고 아래에서 저장소를 먼저 백업
            pass
        elif forced:
            deny("plop 에서는 강제 올리기(push --force 같은 것)를 막아 두었어요. 다른 작업이 같은 가지에 올린 것을 지울 수 있어서예요. "
                 "최신을 받아(git fetch 뒤 rebase 나 merge) 그 위에 맞춘 다음 보통으로 올려 주세요. 겹치면 양쪽 바뀜을 모두 살려요.")
        if not MUTATE.search(cmd):
            return
        destructive = bool(DESTRUCT.search(cmd)) or forced
        found = []
        for m in DIRS.finditer(cmd):
            x = m.group(1) or m.group(2)
            if x:
                x = _unq(x)
                found.append(x if os.path.isabs(x) else os.path.join(cwd, x))
        targets = found or [cwd]
    else:
        return

    sys.path.insert(0, HERE)
    import guard
    hd = os.path.join(data, "guard", "hook")
    os.makedirs(hd, exist_ok=True)
    sf = os.path.join(hd, "%d.json" % jid)
    try:
        with open(sf, encoding="utf-8") as fh:
            st = json.load(fh)
    except Exception:
        st = {}
    seen, warned = st.setdefault("seen", {}), st.setdefault("warned", {})
    run = {}
    try:
        with open(os.path.join(data, "guard", "run", str(jid)), encoding="utf-8") as fh:
            raw = fh.read().strip()
        run = json.loads(raw) if raw.startswith("{") else {"at": float(raw)}
    except Exception:
        run = {}
    start = float(run.get("at") or (time.time() - 3600))
    own = set(run.get("own") or [])
    changed = False
    msg = None
    for t in targets[:4]:
        r = guard.root_of(t)
        if not r:
            continue
        top = r[0]
        if top not in seen or destructive:
            try:
                guard.backup(top, jid, "지우는 명령 앞" if destructive and top in seen else "처음 만짐", data_dir=data)
            except Exception:
                pass
            seen[top] = time.time()
            changed = True
        if top in warned or top in own or msg:
            continue
        rd = os.path.realpath(top)
        dirty = [(p, mt) for p, mt in guard._dirty(top, time.time() - 6 * 3600) if mt < start - 5]
        live = [c for c in guard.ai_cwds() if c == rd or c.startswith(rd + "/")]
        if dirty or live:
            warned[top] = time.time()
            changed = True
            last = max([mt for _, mt in dirty] or [time.time()])
            name = os.path.basename(top)
            bits = []
            if dirty:
                bits.append("다른 작업이 저장하지 않은 바뀜 %d개(마지막 %s)" % (len(dirty), guard.ago(last)))
            if live:
                bits.append("지금 다른 AI 가 이 폴더에서 돌고 있어요")
            msg = ("이 폴더(%s)에는 %s. 덮어쓰지 않도록 이 폴더는 읽기만 하고, 고칠 것은 새 작업 폴더에서 해 주세요"
                   "(예: git -C %s worktree add ../%s-plop-%d -b feat/plop-%d). 꼭 이 폴더에서 해야 하면 남의 바뀜을 지우지 말고 이어서 하세요. "
                   "같은 것을 다시 하면 허용돼요. 이 폴더의 지금 상태는 백업해 뒀어요." % (top, ", ".join(bits), top, name, jid, jid))
    if changed:
        try:
            tmp_ = "%s.%d.tmp" % (sf, os.getpid())   # a1-1210: 두 훅이 동시에 써도 겹치지 않게
            with open(tmp_, "w", encoding="utf-8") as fh:
                json.dump(st, fh, ensure_ascii=False)
            os.replace(tmp_, sf)
        except Exception:
            pass
    site_check(jid, data, tool, ti, targets)   # site-1210 백업은 위에서 한 뒤에
    if msg:
        deny(msg)


if __name__ == "__main__":
    try:
        main()
    except SystemExit:
        raise
    except Exception:
        pass
    sys.exit(0)
