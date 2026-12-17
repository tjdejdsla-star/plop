# -*- coding: utf-8 -*-
"""handoff-1203 넘김 파일: 일이 끝까지 못 가고 끊기면 다음 AI 가 이어받을 수 있게 적어 둔다 (AI 를 부르지 않고 기계적으로).

    data/handoff/<일번호>.md     차례 1, 2 … 로 이어 적는다
    data/handoff/<일번호>.json   마지막 차례의 요약 {n, from, model, fail, at, dead_sid, to}

끊긴 경우: 사용량 한도·rate_limit 거절·Gemini quota 안내·빈 결과(no_result·empty)·시간 초과·엔진 오류·다시 켜기 중 고아.
다음 AI 는 끊긴 세션을 --resume 하지 않고(같은 엔진·같은 모델이 한도가 풀린 뒤 잇는 때만 resume) 새 세션으로 시작하며,
prompt 앞에 preface() 글을 받는다.
"""
from __future__ import annotations
import safefile  # a1-1210
import json
import os
import re
import time

SKIP_DIRS = {".git", "node_modules", "build", "DerivedData", ".build", "__pycache__", "data", "tmp", ".venv", "venv", "Pods", "_정리대기"}
SECRET = re.compile(r"(sk-[A-Za-z0-9_\-]{12,}|sk-ant-[A-Za-z0-9_\-]{8,}|gh[pousr]_[A-Za-z0-9]{20,}|AIza[0-9A-Za-z_\-]{20,}|xox[abpr]-[A-Za-z0-9\-]{10,}"
                    r"|(?i:bearer)\s+[A-Za-z0-9._\-]{16,}|(?i:(?:api[_-]?key|token|secret|password|passwd)\s*[=:]\s*)\S{6,})")
FAIL_KO = {"limit": "사용량 한도에 닿아", "login": "로그인이 풀려", "timeout": "너무 오래 걸려", "down": "답 없이 멈춰",
           "empty": "빈 결과로 끝나", "orphan": "plop 이 다시 켜지는 사이 끊겨", "other": "오류로 멈춰",
           "billing": "충전 잔액이 없어"}
FAIL_WHY = {"limit": "사용량 한도에 닿았어요", "login": "로그인이 풀렸어요", "timeout": "너무 오래 걸렸어요", "down": "답 없이 멈췄어요",
            "empty": "빈 결과로 끝났어요", "orphan": "plop 이 다시 켜지는 사이 끊겼어요", "other": "오류로 멈췄어요",
            "billing": "충전 잔액이 없었어요"}   # credit-1210 "오류로 멈춰 멈췄어요" 겹말 고침


def scrub(s):
    return SECRET.sub("[가림]", str(s or ""))


def _dir(data_dir):
    d = os.path.join(data_dir, "handoff")
    os.makedirs(d, exist_ok=True)
    return d


def md_path(data_dir, jid):
    return os.path.join(_dir(data_dir), "%d.md" % int(jid))


def meta(data_dir, jid):
    try:
        with open(os.path.join(_dir(data_dir), "%d.json" % int(jid)), encoding="utf-8") as f:
            d = json.load(f)
            return d if isinstance(d, dict) else {}
    except (OSError, ValueError):
        return {}


def _save_meta(data_dir, jid, d):
    p = os.path.join(_dir(data_dir), "%d.json" % int(jid))
    safefile.write_json(p, d)


def _cut(s, n):
    s = str(s or "").strip()
    if len(s) <= n:
        return s
    h = n * 2 // 3
    return s[:h].rstrip() + "\n…(가운데 줄임)…\n" + s[-(n - h):].lstrip()


def _arg(name, inp):
    """도구 호출 한 줄: 무엇을 했는지만 짧게."""
    inp = inp if isinstance(inp, dict) else {}
    for k in ("file_path", "path", "notebook_path", "command", "pattern", "url", "query", "skill", "description"):
        if inp.get(k):
            return "%s %s" % (name, " ".join(str(inp[k]).split())[:140])
    return name


def progress(data_dir, jid, tail_text="", tool_rows=None):
    """어디까지 했는지: 파일로 받은 출력(data/run/live/<번호>/out.jsonl)의 마지막 글·생각·도구 호출.
    out.jsonl 이 없거나 도구 이력이 비어 있으면(Gemini ACP·Codex 등) 통합 도구 로그(tool_rows)에서 보충한다."""
    p = os.path.join(data_dir, "run", "live", str(int(jid)), "out.jsonl")
    texts, tools, thinks, wrote = [], [], [], []
    tool_of, failed = {}, []   # a4-1210: 도구 id → 부른 모습, 오류로 끝난 도구
    try:
        size = os.path.getsize(p)
        with open(p, "rb") as f:
            if size > 3_000_000:
                f.seek(size - 3_000_000)
                f.readline()
            raw = f.read().decode("utf-8", "replace")
        for line in raw.splitlines():
            try:
                m = json.loads(line)
            except ValueError:
                continue
            if isinstance(m, dict) and m.get("type") == "user":   # a4-1210: 도구 결과 가운데 오류
                for c in ((m.get("message") or {}).get("content") or []):
                    if isinstance(c, dict) and c.get("type") == "tool_result" and c.get("is_error"):
                        body = c.get("content")
                        if isinstance(body, list):
                            body = " ".join(str(x.get("text") or "") for x in body if isinstance(x, dict))
                        first = " ".join(str(body or "").split())[:160]
                        failed.append("%s → %s" % (tool_of.get(c.get("tool_use_id"), "도구"), first or "오류"))
                continue
            if not isinstance(m, dict) or m.get("type") != "assistant":
                continue
            for c in ((m.get("message") or {}).get("content") or []):
                if not isinstance(c, dict):
                    continue
                if c.get("type") == "text" and (c.get("text") or "").strip():
                    texts.append(c["text"])
                elif c.get("type") == "thinking" and (c.get("thinking") or "").strip():
                    thinks.append(c["thinking"])
                elif c.get("type") == "tool_use":
                    tools.append(_arg(str(c.get("name") or ""), c.get("input")))
                    if c.get("id"):
                        tool_of[c["id"]] = tools[-1]
                    inp = c.get("input") or {}
                    if c.get("name") in ("Write", "Edit", "MultiEdit", "NotebookEdit") and isinstance(inp, dict) and inp.get("file_path"):
                        wrote.append(str(inp["file_path"]))
    except OSError:
        pass
    if not tools and tool_rows:   # plopfix-659: out.jsonl 이 없는 엔진(Gemini ACP·Codex 등)은 통합 도구 로그로 채운다
        edit_names = ("write", "edit", "multiedit", "notebookedit", "write_file", "edit_file", "file_change")
        for r in tool_rows:
            if not isinstance(r, dict):
                continue
            tname = str(r.get("tool") or "도구")
            inp_s = " ".join(str(r.get("input") or "").split())[:140]
            label = ("%s %s" % (tname, inp_s)).strip()
            tools.append(label)
            fp = str(r.get("file_path") or "").strip()
            if fp and tname.lower() in edit_names:
                wrote.append(fp)
            if r.get("ok") is False:
                res_s = " ".join(str(r.get("result") or "").split())[:160]
                failed.append("%s → %s" % (label, res_s or "오류"))
    out = {"text": scrub(_cut(texts[-1] if texts else tail_text, 900)), "think": scrub(_cut(thinks[-1], 500)) if thinks else "",
           "tools": [scrub(t) for t in tools[-10:]], "wrote": list(dict.fromkeys(wrote))[-15:], "n_tools": len(tools),
           "failed": [scrub(t) for t in list(dict.fromkeys(failed))[-6:]]}
    marks = re.findall(r"^\s*\[단계\s*(\d+)\]\s*$", "\n".join(texts), re.M)
    out["step"] = int(marks[-1]) if marks else None
    return out


def changed_files(root, since, limit=30, budget=2.0):
    """since 뒤에 바뀐 파일(큰 폴더·자료 폴더는 건너뜀). 시간 budget 초 안에서만 본다."""
    if not root or not os.path.isdir(root) or not since:
        return []
    end = time.time() + budget
    out = []
    stack = [root]
    while stack and time.time() < end and len(out) < limit * 3:
        d = stack.pop()
        try:
            with os.scandir(d) as it:
                for e in it:
                    if e.name.startswith(".") and e.name not in (".claude",):
                        continue
                    try:
                        if e.is_dir(follow_symlinks=False):
                            if e.name not in SKIP_DIRS and not e.name.endswith((".bak", ".app", ".xcarchive")):
                                stack.append(e.path)
                        elif e.is_file(follow_symlinks=False) and e.stat().st_mtime >= since and ".bak-" not in e.name:
                            out.append((e.stat().st_mtime, e.path))
                    except OSError:
                        continue
        except OSError:
            continue
    out.sort(reverse=True)
    return [p for _, p in out[:limit]]


def _rel(p, root):
    try:
        return os.path.relpath(p, root) if root and p.startswith(root + os.sep) else p
    except ValueError:
        return p


def write(data_dir, jid, job, eng_label, model, fail, err="", started=None, work_dir=None, ws_dir=None, tail_text="", sid=None, tool_rows=None):
    """끊긴 차례 하나를 적는다. → (차례 번호, md 경로)"""
    job = job or {}
    m = meta(data_dir, jid)
    n = int(m.get("n") or 0) + 1
    pr = progress(data_dir, jid, tail_text, tool_rows=tool_rows)
    plan = job.get("plan") or []
    if isinstance(plan, str):
        try:
            plan = json.loads(plan)
        except ValueError:
            plan = []
    left = [p.get("t") for p in plan if isinstance(p, dict) and p.get("s") != "d" and p.get("t")]
    root = ws_dir if ws_dir and os.path.isdir(ws_dir) else work_dir
    files = changed_files(root, started) if started else []
    for w in pr["wrote"]:
        if w not in files and os.path.exists(w):
            files.append(w)
    who = "%s%s" % (eng_label or "AI", (" " + str(model)) if model else "")
    lines = []
    if n == 1:
        lines += ["# 넘김 파일 · 일 %d" % int(jid), "",
                  "이 파일은 결과물이 아니에요. 앞 AI 가 하다 끊긴 일을 이어받는 AI 가 읽는 기록이에요. 결과 파일(파일: 줄)로 적지 마세요.", "",
                  "## 부탁 원문", "", scrub(_cut(job.get("raw") or job.get("title") or "", 3000)), ""]
        if (job.get("followup") or "").strip():
            lines += ["## 이어서 시킨 말", "", scrub(_cut(job["followup"], 1200)), ""]
    lines += ["## 차례 %d · %s · %s" % (n, who, time.strftime("%m월 %d일 %H:%M")), "",
              "- 끊긴 까닭: %s%s" % (FAIL_WHY.get(fail or "other", FAIL_WHY["other"]), (" (" + scrub(" ".join(str(err).split()))[:160] + ")") if err else ""),
              "- 진행: 도구 %d번 씀%s" % (pr["n_tools"], (", [단계 %d] 까지 표시함" % pr["step"]) if pr["step"] else "")]
    if ws_dir and os.path.isdir(ws_dir):
        lines.append("- 고친 곳: plop 고치기 사본 %s (원본이 아니라 이 사본에서 이어 고친다)" % ws_dir)
    # a4-1210 (Paseo 넘김 여덟 칸 참고): 어디까지 하면 끝인지, 사람이 이미 정한 것, 해 봤는데 안 된 것
    lines += ["", "### 끝났다고 볼 모습", ""]
    if left:
        lines.append("- 계획의 마지막 단계 '%s' 까지 끝나면 끝이에요." % scrub(str(left[-1]))[:120])
    lines.append("- 부탁 원문이 바라는 만큼만 해요. 부탁보다 크게 벌이지 않아요.")
    dec = job.get("_decided") or []
    lines += ["", "### 이미 정한 것 (다시 묻지 말 것)", ""]
    if dec:
        word = {"allowed": "허용함", "denied": "거절함", "answered": "답함"}
        for a in dec[:8]:
            what = " ".join(str(a.get("title") or a.get("what") or "").split())[:100]
            note = " ".join(str(a.get("note") or "").split())[:80]
            lines.append("- [%s] %s%s" % (word.get(a.get("status"), a.get("status") or "답함"), scrub(what), (" · " + scrub(note)) if note else ""))
    else:
        lines.append("- 사람이 답한 확인 카드는 없어요.")
    lines += ["", "### 해 봤는데 안 된 것", ""]
    lines += (["- " + t for t in pr.get("failed") or []] or ["- 기록에서 찾지 못했어요."])
    lines += ["", "### 남은 것", ""]
    lines += (["- " + t for t in left] if left else ["- 알 수 없어요. 아래 바뀐 파일부터 확인하세요."])
    lines += ["", "### 바뀐 파일 (시작한 뒤 고친 것)", ""]
    lines += (["- " + _rel(f, root) for f in files] if files else ["- 찾지 못했어요(아직 고친 파일이 없을 수 있어요)."])
    if pr["tools"]:
        lines += ["", "### 마지막 도구 호출", ""] + ["- " + t for t in pr["tools"]]
    if pr["think"]:
        lines += ["", "### 마지막 생각 (줄임)", "", pr["think"]]
    if pr["text"]:
        lines += ["", "### 마지막으로 쓴 글 (줄임)", "", pr["text"]]
    lines.append("")
    p = md_path(data_dir, jid)
    with open(p, "a", encoding="utf-8") as f:
        if n > 1:
            f.write("\n")
        f.write("\n".join(lines))
    _save_meta(data_dir, jid, {"n": n, "from": eng_label, "model": model or "", "fail": fail or "other", "at": time.time(),
                               "dead_sid": sid or "", "to": "", "files": len(files)})
    return n, p


def taken(data_dir, jid, to_label):
    """다음 AI 가 받아 갔다고 적는다 (화면 표시용)."""
    m = meta(data_dir, jid)
    if m:
        m["to"] = to_label or ""
        m["taken_at"] = time.time()
        _save_meta(data_dir, jid, m)


def pending(data_dir, jid):
    """아직 아무도 받아 가지 않은 넘김이 있는가."""
    m = meta(data_dir, jid)
    return bool(m) and not m.get("to")


def dead_session(data_dir, jid, sid):
    """이 세션이 끊긴 세션인가 (그러면 --resume 하지 않는다)."""
    m = meta(data_dir, jid)
    return bool(sid) and bool(m.get("dead_sid")) and m.get("dead_sid") == sid


PREFACE = ("[넘겨받은 일] 앞 AI 가 하다 끊긴 일이에요. 아래 넘김 파일을 먼저 읽고, 바뀐 파일의 지금 상태를 확인한 뒤 남은 것부터 이어 하세요. "
           "이미 한 것은 다시 하지 마세요. 넘김 파일은 결과물이 아니니 '파일:' 줄에 적지 마세요.\n(넘김 파일: %s)\n\n%s\n[넘김 파일 끝]\n\n")


def preface(data_dir, jid, limit=9000):
    p = md_path(data_dir, jid)
    try:
        with open(p, encoding="utf-8") as f:
            body = f.read()
    except OSError:
        return ""
    return PREFACE % (p, _cut(body, limit))


def card(data_dir, jid):
    """화면용 {n, from, to, file, fail}. 없으면 None."""
    m = meta(data_dir, jid)
    if not m:
        return None
    return {"n": int(m.get("n") or 0), "from": m.get("from") or "", "to": m.get("to") or "", "fail": m.get("fail") or "",
            "file": "data/handoff/%d.md" % int(jid)}


def say(fail, frm, to):
    """일 기록 한 줄 (해요체)."""
    why = {"limit": "한도로 끊겨", "empty": "빈 결과로 끝나", "timeout": "시간이 다 돼 끊겨", "down": "답 없이 멈춰",
           "login": "로그인이 풀려", "orphan": "다시 켜지는 사이 끊겨", "billing": "충전 잔액이 없어"}.get(fail or "", "멈춰")
    if frm and to and frm == to:   # credit-1210 같은 AI 가 다시 맡을 때 "A 멈춰 A가 이어받았어요" 대신
        return "%s 넘김 파일을 보고 새로 이어서 해요." % _ga(to)
    return "%s %s %s 넘김 파일을 받아 이어받았어요." % (frm or "앞 AI", why, _ga(to or "다음 AI"))


# ------------------------------------------------------------ 플롭-480 3단계 바통
# 끊긴 일이 아니라 정상으로 끝난 차례(미션 하나, 이어서 시킨 말 하나)가 다음 차례에 넘기는 짧은 카드.
#     data/handoff/<일번호>-baton.md   결론·결과 파일·바꾼 것·고친 파일·근거·주의점 (BATON_MAX 자 안)
# 다음 미션은 앞 미션의 한 줄 요약 대신 이 카드를 받고, 이어서 시키기가 길게 쌓인 일은 앞 대화를 잇지 않고 이 카드만 들고 새로 시작한다.
BATON_MAX = 1200
_LINE = r"^\s*%s\s*[:：]\s*(.+)$"


def baton_path(data_dir, jid):
    return os.path.join(_dir(data_dir), "%d-baton.md" % int(jid))


def _lines(text, name, n=3):
    out = []
    for m in re.findall(_LINE % name, str(text or ""), re.M):
        m = " ".join(m.split())
        if m and not re.match(r"^(없음|없어요|없습니다)", m):
            out.append(m)
    return out[-n:]


def _change_text(c):
    if isinstance(c, dict):
        b, a = str(c.get("before") or "").strip(), str(c.get("after") or "").strip()
        return ("%s → %s" % (b, a)) if b and a else (a or b)
    return " ".join(str(c or "").split())


def write_baton(data_dir, jid, job, summary, path, text="", rep=None, work_dir=None):
    """정상으로 끝난 차례 하나의 바통을 적는다(덮어씀). → 바통 파일 경로. 결과 글과 보고(rep)에서 기계적으로 뽑는다."""
    job, rep = job or {}, rep if isinstance(rep, dict) else {}
    changes = [_change_text(c) for c in (rep.get("changes") or [])][:3] or _lines(text, "바뀐 것")
    evidence = [" ".join(str(e).split()) for e in (rep.get("evidence") or [])][:2] or _lines(text, "근거", 2)
    cautions = ([" ".join(str(rep["missed"]).split())] if rep.get("missed") else _lines(text, "못 한 것", 1)) + _lines(text, "더 알아둘 것", 2)
    files = []
    for f in progress(data_dir, jid)["wrote"]:
        if os.path.exists(f) and ".bak-" not in f:
            files.append(_rel(f, work_dir))
    lines = ["[바통] 일 %d · %s" % (int(jid), " ".join(str(job.get("title") or "").split())[:80]),
             "- 결론: " + " ".join(str(summary or "끝났어요.").split())[:300],
             "- 결과 파일: " + (str(path) if path else "없음")]
    if changes:
        lines.append("- 바꾼 것: " + " / ".join(c for c in changes if c)[:300])
    if files:
        lines.append("- 고친 파일: " + ", ".join(files[-8:])[:300])
    if evidence:
        lines.append("- 근거: " + " / ".join(evidence)[:250])
    if cautions:
        lines.append("- 주의점: " + " / ".join(cautions)[:250])
    lines.append("- 적은 때: " + time.strftime("%m월 %d일 %H:%M"))
    out = []
    for ln in lines:   # 줄 단위로 BATON_MAX 안에 (넘치면 뒤 줄을 뺀다, 결론·결과 파일은 늘 남는다)
        if len("\n".join(out + [ln])) > BATON_MAX and len(out) >= 3:
            continue
        out.append(ln)
    body = scrub("\n".join(out))[:BATON_MAX]
    p = baton_path(data_dir, jid)
    safefile.write_text(p, body + "\n")
    return p


def baton(data_dir, jid):
    """바통 글(없으면 빈 글)."""
    try:
        with open(baton_path(data_dir, jid), encoding="utf-8") as f:
            return f.read().strip()[:BATON_MAX]
    except (OSError, ValueError):
        return ""


BATON_PREFACE = ("[바통 받은 일] 같은 일의 앞 차례들이 남긴 바통이다. 이어서 시키기가 길게 쌓여, 앞 대화 기록(시행착오)은 일부러 잇지 않고 새로 시작했다. "
                 "바통의 결론·결과 파일·고친 파일·근거를 출발점으로 삼고, 고칠 파일은 지금 상태를 다시 읽은 뒤 시작한다. "
                 "더 자세한 것이 필요하면 결과 파일을 연다. 바통 파일은 결과물이 아니니 '파일:' 줄에 적지 않는다.\n(바통 파일: %s)\n\n%s\n[바통 끝]\n\n")


def baton_preface(data_dir, jid):
    b = baton(data_dir, jid)
    return (BATON_PREFACE % (baton_path(data_dir, jid), b)) if b else ""


def _ga(word):
    w = str(word or "")
    if not w:
        return w
    ch = w[-1]
    if "가" <= ch <= "힣":
        return w + ("이" if (ord(ch) - 0xAC00) % 28 else "가")
    return w + ("이" if w[-1].lower() in "lmnkpbt" else "가")   # credit-1210 Opus·Claude API→가, Sonnet→이 (읽는 소리 기준)
