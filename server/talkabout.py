# -*- coding: utf-8 -*-
"""끝난 일로 대화 시작하기 (v1.15.2).

사용자 2026-11-30 02:19: "이 결과에 이어서 시킬 말이 아니고, 이 결과를 바탕으로 대화 시작하기를 할 수 있도록 해 줘."

- POST /talk/new {"job": 끝난 일 번호} → {"ok": true, "about": {"job", "title"}}
    새 대화를 열고, 대화 기록에 plop 말풍선 한 줄("'제목' 결과를 놓고 이야기해요.", extra.about = {job, title})을 올린다.
    body 가 없거나 job 이 없으면 예전처럼 새 대화만 연다(놓고 이야기하던 결과도 지운다).
- 그 뒤 대화 AI 는 그 일의 제목·맡긴 말·요약·보고·결과 파일·AI 가 남긴 말을 맥락으로 받는다.
- POST /capture 에 "about": 일 번호를 실어 보내면(대화 창에서 보낸 말) 그 말은 대화 AI 에게 가고,
  대화 AI 가 "이 결과를 고치거나 더하는 일"로 보면(`[일로 넘김]`) 새 일이 아니라 그 일에 이어서 시킨다(/jobs/:id/followup 과 같음).
  이어 시킬 글에는 AI 가 앞 대화까지 읽고 풀어 쓴 줄과 사용자가 쓴 그대로의 말, 붙인 것이 함께 간다.
  mode "task" 로 보내면 바로 그 일에 이어서 시킨다. 예약처럼 보이는 말은 예전 길로 간다.
  "about" 없이 온 말은 예전과 같다. 다만 결과를 놓고 하는 대화가 이어지는 중(30분)이면 대화 AI 가 맥락은 받고,
  일로 넘기면 새 일에 "어느 결과를 놓고 하던 대화에서 나왔는지" 쪽지를 붙인다.
- state.talk_about = true (이 기능이 있는 plop), state.talk_about_now = {job, title} | null (지금 놓고 이야기하는 결과).

worker·server 는 고치지 않고 바깥에서 감싼다. server 가 켜질 때 install 을 한 번 부른다(예약 조각보다 먼저, 즉 예약·말 나누기가 이것을 감싼다).
"""
from __future__ import annotations
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import contextlib, json, re, sys, threading, time

import rules
import carryon
import permmode
import request_scope
import workfolders
import workwhere

KEY = "talk_about"          # {"job", "title", "at"} 지금 놓고 이야기하는 결과
APART = "[따로]"             # relocate-1203: 이 결과·줄과 대상이 다른 부탁 (`[일로 넘김] [따로] …`)
SAID = "\n(원문: "            # 이어 시킬 글에서 사용자가 쓴 그대로의 말 앞 (store.followup_label 이 이 말을 단계 이름으로 쓴다)
RELOC = "relocate_from"     # relocate-1203: {"<일 번호>": 보낸 자리 줄 번호} 나누는 AI 가 옮기면 그 줄에 알림
APART_GUIDE = ("넘길 일의 대상이 {here}과 다르면(다른 앱·다른 프로젝트·다른 주제를 만들거나 고치는 일, 붙인 사진·글이 가리키는 대상이 "
               "{here}과 다른 경우도) 사용자가 보낼 자리를 잘못 골랐을 수 있다. 되묻거나 {here}에 끼워 맞추지 말고 "
               "`[일로 넘김] [따로]` 를 쓴다(맡길 내용은 그 뒤에 적는다). "
               "그러면 plop 이 맞는 프로젝트를 찾아 옮겨 처리한다. 가를 때는 낱말이 아니라 '무엇을 바꾸거나 만들어 달라는가'가 "
               "{here}의 대상과 같은지를 본다.")
KEEP = 30 * 60              # worker.TALK_KEEP 와 같음: 이 시간 안에 이어 말하면 같은 대화
_MISSING = object()


def _say(title):
    return "'%s' 결과를 놓고 이야기해요. 궁금한 것을 묻거나 고칠 것을 말해 주세요." % (title or "끝난 일")


def _report_lines(j):
    rep = j.get("report")
    if isinstance(rep, str):
        try:
            rep = json.loads(rep)
        except ValueError:
            rep = {"head": rep}
    if not isinstance(rep, dict):
        return []
    out = []
    if rep.get("head"):
        out.append("- 보고 한 줄: %s" % str(rep["head"])[:300])
    for key, name in (("changes", "바뀐 것"), ("missed", "못 한 것"), ("evidence", "근거")):
        v = rep.get(key)
        if not v:
            continue
        if isinstance(v, list):
            items = []
            for x in v[:5]:
                if isinstance(x, dict):
                    items.append(" → ".join(str(x.get(k)) for k in ("before", "after") if x.get(k)) or json.dumps(x, ensure_ascii=False)[:200])
                else:
                    items.append(str(x))
            v = "; ".join(i[:200] for i in items)
        out.append("- %s: %s" % (name, str(v)[:600]))
    return out


_PROJ_TAG = re.compile(r"\s*\(프로젝트:\s*[^)\n]{1,40}\)\s*$")


def _strip_proj(s):
    return _PROJ_TAG.sub("", str(s or "").rstrip()).strip()


def context_text(store, jid, explicit):
    j = store.job(int(jid))
    if not j:
        return ""
    lines = ["", "", "[이 대화가 놓고 이야기하는 결과]",
             "사용자가 끝난 일 하나를 열고 '이 결과로 대화 시작하기' 또는 결과 화면 입력창에서 말을 걸었다. 아래 결과를 바탕으로 답한다. 결과 파일은 읽어 봐도 된다(읽기만).",
             "- 일: #%d %s" % (j["id"], j.get("title") or ""),
             "- 맡긴 말: %s" % str(j.get("raw") or "")[:600]]
    if j.get("finished"):
        lines.append("- 끝낸 때: %s" % time.strftime("%m월 %d일 %H:%M", time.localtime(j["finished"])))
    if j.get("summary"):
        lines.append("- 요약: %s" % str(j["summary"])[:500])
    lines += _report_lines(j)
    if j.get("path"):
        lines.append("- 결과 파일: %s" % j["path"])
    said = str(j.get("result_text") or "").strip()
    if said:
        lines.append("- 일을 한 AI 가 남긴 말(끝부분):\n" + said[-2500:])
    if explicit:
        lines.append("이 결과에 대한 물음은 위 내용으로 바로 답하고, 이 결과와 상관없는 이야기에도 여느 때처럼 답한다. "
                     "이 결과를 고치거나 더하거나 다시 만들어 달라는 말이면(표로 바꿔 줘, 더 짧게, 영어로도) [가르기]대로 넘긴다. 그러면 이 일에 이어서 시킨다. "
                     "이미 그렇게 되어 있는 것이 분명하면 넘기지 않고 근거를 알려 준다. "
                     + APART_GUIDE.replace("{here}", "이 결과"))
    else:
        lines.append("받은 말이 이 결과와 상관없는 이야기면 이 맥락은 신경 쓰지 않는다. "
                     "이 결과와 상관없는 작업을 일로 넘길 때는 `[일로 넘김]` 대신 `[일로 넘김] [따로]` 를 쓴다.")
    return "\n".join(lines)


def install(store, worker, routes, bad, max_upload=None):
    import worker as worker_mod
    tl = threading.local()
    lock = threading.Lock()
    explicit = {}           # 대화 줄 번호(reply) → 일 번호 : 대화 창·결과 화면에서 "about" 을 실어 보낸 말
    explicit_thread = {}    # 대화 줄 번호(reply) → 스레드 번호 : 스레드·결과 화면 안에서 보낸 말
    explicit_me = {}        # 대화 줄 번호(reply) → 내 말 번호 : 스레드 맥락 중복 제외용

    def _trim(d):
        if len(d) > 300:
            for k in list(d)[:100]:
                d.pop(k, None)

    def talk_made(reply, me):   # 답하는 쪽이 이 말을 꺼내기 전에 적어 둔다 (받기가 끝난 뒤에 적으면 늦을 때가 있었다)
        tid, jid = getattr(tl, "receiving_thread", None), getattr(tl, "receiving_about", None)
        with lock:
            if jid is not None:
                explicit[reply] = jid
                _trim(explicit)
            if tid is not None:
                explicit_thread[reply], explicit_me[reply] = tid, me
                _trim(explicit_thread)
                _trim(explicit_me)
    worker.talk_made = talk_made

    @contextlib.contextmanager
    def receiving(thread=None, about=None):
        """이 안에서 만드는 대화 줄은 그 스레드·그 결과에서 한 말이다 (talk_made)."""
        tl.receiving_thread, tl.receiving_about = thread, about
        try:
            yield
        finally:
            tl.receiving_thread = tl.receiving_about = None

    def talk_place(reply):   # 말한 자리마다 대화를 따로 잇는다(worker._sess_key)
        if explicit_thread.get(reply) is not None:
            return "thread:%s" % explicit_thread[reply]
        return "job:%s" % explicit[reply] if explicit.get(reply) is not None else ""
    worker.talk_place = talk_place

    def now_about():
        # plopcheck-1201: 예전에는 대화가 오갈 때마다(talk_session.at) 다시 살아나, 30분 넘게 쉬었다가 다시 말해도
        # 하루 전 결과(일 215)를 놓고 이야기하는 것으로 보고 새 부탁을 그 옛 일에 이어 붙였다.
        # 이제는 그 결과를 놓고 연 뒤(at) 또는 그 이야기 안에서 마지막으로 말한 때(seen)에서 30분이 지나면 끝.
        a = store.get(KEY) or {}
        if not a.get("job"):
            return None
        last = max(a.get("at") or 0, a.get("seen") or 0)
        if time.time() - last >= KEEP:
            return None
        return a

    def touch_about():
        a = store.get(KEY) or {}
        if a.get("job") and now_about():
            a["seen"] = time.time()
            store.set(KEY, a)

    def apart(j):
        """이 말에서 고른 폴더나 권한이 그 일과 다른가. 이어 하는 일은 처음 부탁의 것을 그대로 쓰므로, 다르면 결과만 이어받는 새 일로 맡긴다."""
        level, capped = request_scope.limits()
        now = permmode.of_job(j["id"], j)[0]
        if level and level != now or capped and permmode.ORDER.index(now) > permmode.ORDER.index(permmode.stored()):
            return True
        want = workfolders.picked(request_scope.folder())
        if not want:
            return False
        at = (workfolders.for_job(store, j) or {}).get("path")
        return want["path"] not in ([at] if at else workfolders.own_dirs(store, j) + [p for i, p, _, _ in workwhere.origins() if i == j["id"]])

    # ---- 결과에 이어서 시키기 (server 의 /jobs/:id/followup 과 같은 일)
    def followup(jid, text, src, want=None):
        j = store.job(int(jid))
        if not j or apart(j):
            return None
        text = str(text).strip()
        want, _, effort = (want or "").partition("@")
        other = {"want": want, "effort": effort or None} if want else {"effort": effort} if effort else {}   # "이건 제미나이로 다시 해 줘"
        asked = ""
        with oops.quiet():   # 고르기 조각이 고장 나도 이어 시키기는 된다
            import choice
            asked = choice.asked_before(store, j["id"])
        # 상태가 그대로일 때만 바꾼다: 두 곳에서 같이 이어 시키면 앞 지시가 사라지던 것(12-17 점검 중간)
        if j["status"] == "done" or (carryon.has_result(j) and not j.get("followup")):   # 1.16.4: 이어 하다 멈춘 끝낸 일도
            if not store.requeue_followup(j, asked + text, label=store.followup_label(text), error=None, **other):
                return None
        elif j["status"] == "queued" and j.get("followup"):   # 아직 시작 전인 이어 시키기가 있으면 덧붙인다
            with store.lock:   # 그사이 일이 시작됐으면 덧붙이지 않는다(덧붙인 말이 읽히지 않던 것)
                hit = store.db.execute("UPDATE jobs SET followup=? WHERE id=? AND status='queued' AND followup=?",
                                       (j["followup"] + "\n" + asked + text, j["id"], j["followup"])).rowcount
            if not hit:
                return None
            store.changed()
        else:
            return None   # 하는 중이거나 멈춘 일: 새 일로 (쪽지를 붙여)
        store.note(j["id"], "결과를 놓고 한 대화에서 이어서 시켰어요: " + text.partition(SAID)[0].partition("\n\n[")[0][:200], quiet=True)
        with oops.quiet():
            import dispatch as _disp
            _disp.touch_job_thread(store, j["id"])
        with oops.quiet():
            worker.wake.set()
        store.changed()
        return {"id": j["id"], "raw": text, "title": j.get("title") or "", "cat": j.get("cat"), "followup": True}

    def follow_text(text, pieces, sense):
        """끝난 일에 이어 시킬 글: 대화 AI 가 앞 대화까지 읽고 풀어 쓴 줄, 사용자가 쓴 그대로의 말, 가리킨 자료와 붙인 것."""
        body, mark, files = str(text).partition(worker_mod.ATT_MARK)
        said, ref, refs = body.partition("\n\n[붙임")
        said = _strip_proj(said) or said.strip()
        lines = "\n".join(p for p in pieces if p)
        if sense and said and lines.split() != said.split():
            said = "%s%s%s)" % (lines, SAID, said)
        return (said or lines) + ref + refs + mark + files

    def link_note(jid):
        a = store.job(int(jid))
        return ("'%s'(일 #%s) 결과를 놓고 하던 대화에서 나온 일이에요." % ((a or {}).get("title") or "", jid)) if a else None

    # ---- 대화 AI 에게 맥락 주기: worker 가 쓰는 aboutme.context(st, q, "talk") 에 덧붙인다
    real_aboutme = worker_mod.aboutme

    class _AboutMe:
        def __getattr__(self, name):
            return getattr(real_aboutme, name)

        def context(self, st, text="", role="talk", *a, **k):
            if role == "talk" and not k.get("project") and getattr(tl, "reply", None) is not None:
                with oops.quiet():   # memsheet-1210 줄 대화면 그 줄의 프로젝트 기억 한 장도
                    _tid = explicit_thread.get(tl.reply)
                    if _tid is not None:
                        _r = store.q("SELECT project FROM threads WHERE id=?", (int(_tid),))
                        if _r and _r[0]["project"]:
                            k["project"] = _r[0]["project"]
            base = real_aboutme.context(st, text, role, *a, **k)
            if role != "talk" or getattr(tl, "reply", None) is None:
                return base
            try:
                tid = explicit_thread.get(tl.reply)
                jid = explicit.get(tl.reply)
                if jid is None:
                    if tid is not None:
                        ex = False   # plopfix-312: 스레드 대화에는 전역 talk_about_now 를 섞지 않는다
                    else:
                        cur = now_about()
                        jid = cur["job"] if cur else None
                        ex = False
                else:
                    ex = True
                extra = context_text(store, jid, ex) if jid else ""
                if tid is not None:
                    with oops.quiet():
                        import dispatch as _disp
                        extra += _disp.thread_context(store, tid, exclude_reply=tl.reply, exclude_me=explicit_me.get(tl.reply), guide=not jid)   # 결과 맥락에 이미 적었으면 줄 맥락에선 뺀다
                return base + extra
            except Exception as e:
                sys.stderr.write("[plop] talkabout context: %s\n" % type(e).__name__)
                return base

    worker_mod.aboutme = _AboutMe()

    # ---- relocate-1203: 대화 AI 의 넘김 줄에서 [따로] 를 읽어 두고 떼어 낸다
    raw_cut = worker_mod.cut_marks

    def cut_marks(text):
        """넘김 줄의 맡길 내용을 [따로](apart), 플롭 피드백(fb)으로 나누어 적어 둔다. 내용 없는 표시는 ""(받은 말 그대로)."""
        seen = {"all": set(), "apart": set(), "fb": set()}
        lines = worker_mod.unwrap_marks(text).split("\n")
        for i, line in enumerate(lines):
            s = line.strip()
            m = next((m for m in worker_mod.MARKS if s.startswith(m)), None)
            if not m:
                continue
            rest = s[len(m):].strip(" :·-")
            apart = rest.startswith(APART)
            if apart:
                rest = rest[len(APART):].strip(" :·-")
                lines[i] = (m + " " + rest).strip()
            for key, hit in (("all", True), ("apart", apart), ("fb", m == worker_mod.MARK_FB)):
                if hit:
                    seen[key].add(rest)
        ans, cuts = raw_cut("\n".join(ln for ln in lines if ln.strip() != APART))
        if cuts:
            tl.marks = seen
        return ans, cuts

    worker_mod.cut_marks = cut_marks

    raw_talk = worker._talk

    def talk(reply, *a, **k):
        tl.reply, tl.marks = reply, None
        with oops.quiet():
            if explicit.get(reply) is None:
                touch_about()   # plopcheck-1201: 이야기가 이어지는 동안만 살아 있게
        try:
            return raw_talk(reply, *a, **k)
        finally:
            tl.reply = tl.marks = None

    worker._talk = talk

    raw_tasks = worker._capture_tasks

    def _remember_from(parts, origin):
        if not origin:
            return
        with oops.quiet():
            d = dict(store.get(RELOC) or {})
            for p in parts or []:
                if isinstance(p, dict) and isinstance(p.get("id"), int) and not p.get("mine") and not p.get("followup"):
                    d[str(p["id"])] = int(origin)
            if len(d) > 200:
                d = dict(list(d.items())[-200:])
            store.set(RELOC, d)

    def capture_tasks(text, pieces, src, want=None, note=None, sense=False):
        """relocate-1203: 이 결과·줄과 대상이 다른 말([따로], 플롭 고치기가 아닌 결과에 온 [플롭 피드백])은
        이어 붙이지도 그 줄에 묶지도 않고 나누는 AI 가 프로젝트·줄을 고르게 둔다. 나머지는 예전 그대로."""
        reply = getattr(tl, "reply", None)
        if reply is None:
            return raw_tasks(text, pieces, src, want, note=note, **({"sense": True} if sense else {}))
        tid, jid = explicit_thread.get(reply), explicit.get(reply)
        cur = jid if jid is not None else ((now_about() or {}).get("job") if tid is None else None)
        if cur is None and tid is None:
            return related_tasks(text, pieces, src, want, note, sense)
        # 답할 AI 가 없어 규칙이 가른 말이면(worker._split_by_rules) 피드백인지도 규칙으로 본다
        marks = tl.marks or {"all": set(pieces), "apart": set(), "fb": {p for p in pieces if rules.is_feedback(p)}}
        try:
            import dispatch as _disp
        except Exception:
            _disp = None
        fix_here = False
        try:
            if cur is not None:
                fix_here = bool(worker.is_fix(store.job(int(cur))))
            elif tid is not None and _disp:
                trow = _disp.thread(store, tid) or {}
                here = trow.get("project") or trow.get("cand")
                fix_here = bool(here) and _disp.target_key(here) == _disp.target_key(getattr(worker_mod, "FIX_TOPIC", "플롭"))
        except Exception:
            fix_here = False

        def is_apart(p):
            key = p if p in marks["all"] else ""   # 내용 없는 표시의 맡길 내용은 받은 말로 채워져 온다
            return key in marks["apart"] or (key in marks["fb"] and not fix_here)

        apart_p = [p for p in pieces if p and is_apart(p)]
        if not apart_p:
            return related_tasks(text, pieces, src, want, note, sense)
        rel_p = [p for p in pieces if p not in apart_p]
        with workfolders.elsewhere(store):
            out = raw_tasks(text, apart_p, src, want, note=None, **({"sense": True} if sense else {}))
        origin = tid
        if origin is None and cur is not None and _disp:
            try:
                origin = _disp.thread_of(store, "job", int(cur))
            except Exception:
                origin = None
        for p in out or []:
            if isinstance(p, dict):
                p["apart"] = True
        _remember_from(out, origin)
        if rel_p:
            out = list(out or []) + list(related_tasks(text, rel_p, src, want, note, sense) or [])
        return out

    def related_tasks(text, pieces, src, want=None, note=None, sense=False):
        """대화 AI 가 일로 넘긴 말 가운데 이 결과·줄의 일: 끝난 일이면 그 일에 이어 시키고, 아니면 이 줄의 새 일로."""
        reply = tl.reply
        tid, jid = explicit_thread.get(reply), explicit.get(reply)
        if jid is not None:
            part = followup(jid, follow_text(text, pieces, sense), src, want)
            if part:
                return [part]
        cur = (now_about() if tid is None else None) if jid is None else {"job": jid}
        if cur and not note:
            note = link_note(cur["job"])
        parts = raw_tasks(text, pieces, src, want, note=note, **({"sense": True} if sense else {}))
        if cur:   # 1.16.4: 새 일로 넘어가도 그 결과를 받고 시작하게 (carryon)
            for p in parts or []:
                if isinstance(p, dict) and p.get("id") and not p.get("followup"):
                    carryon.mark(store, p["id"], cur["job"])
        if tid is not None:
            with oops.quiet():
                import dispatch as _disp
                trow = _disp.thread(store, tid)
                proj = (trow or {}).get("project") or None
                for p in parts or []:
                    if isinstance(p, dict) and isinstance(p.get("id"), int) and not p.get("mine"):
                        _disp.attach(store, "job", p["id"], tid)
                        if proj:
                            store.x("UPDATE jobs SET topic=? WHERE id=?", (proj, p["id"]))
        return parts

    worker._capture_tasks = capture_tasks

    # ---- 받은 말: 대화 창·끝난 일 결과 화면·스레드에서 보낸 말
    inner = worker.capture

    def capture(text, src, mode="auto", want=None, att="", **kw):
        jid = getattr(tl, "about", _MISSING)
        tid = getattr(tl, "thread", _MISSING)
        inline = bool(getattr(tl, "inline", False))
        tl.about = _MISSING
        tl.thread = _MISSING
        tl.inline = False
        parsed_tid = None
        if tid is not _MISSING and tid is not None and not isinstance(tid, bool):
            try:
                import dispatch as _disp
                cand_tid = int(tid)
                trow = _disp.thread(store, cand_tid)
                if trow and trow.get("state") != "hidden":
                    parsed_tid = cand_tid
            except Exception:
                parsed_tid = None
        # plopfix-312: 끝난 일이 있는 스레드 입력창("플롭 일을 이어서" 등)에서 about 없이 보내도
        # 최근 끝난 일을 자동으로 찾아 결과 질문·일반 대화·이어서 맡기기를 한 흐름으로 처리한다.
        if parsed_tid is not None and (jid is _MISSING or jid is None) and not kw.get("many"):
            with oops.quiet():
                import dispatch as _disp
                dj = _disp.latest_done_job(store, parsed_tid)
                if dj:
                    jid = dj["id"]
        if jid is _MISSING or jid is None or isinstance(jid, bool) or kw.get("many"):
            with receiving(thread=parsed_tid):
                out = inner(text, src, mode, want, att=att, **kw)
            if parsed_tid is not None and isinstance(out, dict):
                tk = out.get("talk") if isinstance(out.get("talk"), dict) else {}
                rid = tk.get("reply_id")
                if rid is not None:
                    with lock:
                        explicit_thread[rid] = parsed_tid
                        if tk.get("id") is not None:
                            explicit_me[rid] = tk["id"]
                        _trim(explicit_thread)
                        _trim(explicit_me)
            return out
        try:
            jid = int(jid)
        except (TypeError, ValueError):
            return inner(text, src, mode, want, att=att, **kw)
        j = store.job(jid)
        if not j:
            return inner(text, src, mode, want, att=att, **kw)
        t = str(text).strip()
        t_clean = _strip_proj(t) or t
        want = worker.with_named(want, t_clean)
        by_rules = mode == "auto" and not worker.front(src, want, t_clean)   # 쓸 AI 가 있으면 할 일인지 피드백인지도 대화 AI 가 읽고 정한다
        if by_rules and rules.is_mine(t_clean):
            return inner(text, src, mode, want, att=att, **kw)
        if by_rules and rules.is_feedback(t_clean):
            # 1.16.4: 결과를 보며 준 피드백. 플롭을 고친 일의 결과면 그 일에 이어서 고치고, 아니면 예전처럼 피드백 길로
            try:
                fix = bool(worker.is_fix(j))
            except Exception:
                fix = False
            if not fix:
                return inner(text, src, mode, want, att=att, **kw)
            mode, t_clean = "task", (rules.feedback_text(t_clean) or t_clean)
        about = {"job": j["id"], "title": j.get("title") or ""}
        if mode == "task":
            part = followup(j["id"], t_clean + (att or ""), src, want)
            if part:
                return {"parts": [part], "about": about}
            out = inner(text, src, mode, want, att=att, **kw)
            if apart(j) and isinstance(out, dict):
                for p in out.get("parts") or []:
                    if isinstance(p, dict) and isinstance(p.get("id"), int) and not p.get("followup") and not p.get("mine"):
                        carryon.mark(store, p["id"], j["id"])
            return out
        bind_tid = parsed_tid
        if bind_tid is None and inline:
            try:
                import dispatch as _disp
                bind_tid = _disp.thread_of(store, "job", j["id"])
            except Exception:
                bind_tid = None
        if parsed_tid is None and not inline:
            a = store.get(KEY) or {}
            if a.get("job") != j["id"]:   # 다른 기기에서 대화를 새로 열었어도 이 창은 이 결과를 놓고 말한다
                store.set(KEY, {"job": j["id"], "title": about["title"], "at": time.time()})
        with receiving(thread=bind_tid, about=j["id"]):
            talk = worker._to_talk(t + (att or ""), src, forced=mode == "ask", want=want)
        out = {"parts": [], "talk": talk, "about": about}
        if mode == "auto" and not by_rules:
            out["pending"] = True   # 답할지 이어 시킬지는 대화 AI 가 정한다 (worker.capture 와 같음)
        return out

    worker.capture = capture

    # ---- 주소
    def find(path, method):
        for i, r in enumerate(routes):
            if r[0] == path and r[1] == method:
                return i
        return None

    i = find(r"/capture", "POST")
    if i is not None:
        raw_capture = routes[i][2]

        def r_capture(h, qs, *g):
            d = type(h).body(h, max_upload) if max_upload else type(h).body(h)
            h.body = lambda *a, **k: d   # 원래 처리가 같은 글을 다시 읽게
            tl.about = d.get("about", _MISSING)
            tl.thread = d.get("thread", _MISSING)
            tl.inline = bool(d.get("inline"))
            try:
                return raw_capture(h, qs, *g)
            finally:
                tl.about = _MISSING
                tl.thread = _MISSING
                tl.inline = False

        routes[i] = (routes[i][0], routes[i][1], r_capture) + tuple(routes[i][3:])

    i = find(r"/talk/new", "POST")

    def r_talk_new(h, qs, *g):
        d = h.body()
        jid = d.get("job")
        if jid is None or isinstance(jid, bool):
            store.set("talk_session", {})
            store.set("talk_new_at", time.time())
            store.set(KEY, {})
            store.changed()
            return {"ok": True}
        try:
            jid = int(str(jid).lstrip("#"))
        except (TypeError, ValueError):
            raise bad(400, "job 은 끝난 일 번호예요.")
        j = store.job(jid)
        if not j:
            raise bad(404, "그 일을 찾지 못했어요.")
        if not carryon.has_result(j):
            raise bad(409, "끝난 일로만 대화를 시작할 수 있어요.")
        about = {"job": j["id"], "title": j.get("title") or ""}
        store.set("talk_session", {})
        store.set("talk_new_at", time.time())
        store.set(KEY, dict(about, at=time.time()))
        with oops.quiet():   # voice-1203: 같은 결과로 잇달아 열면(단추를 여러 번 누름) 안내 줄을 한 번만 남긴다
            last = store.q("SELECT id, role, at, extra FROM talk ORDER BY id DESC LIMIT 1")
            ab = (json.loads(last[0]["extra"] or "{}") or {}).get("about") or {} if last and last[0]["role"] == "hub" else {}
            if ab.get("job") == about["job"] and time.time() - float(last[0]["at"] or 0) < KEEP:
                store.changed()
                return {"ok": True, "about": about, "talk_id": last[0]["id"]}
        tid = store.add_talk("hub", _say(about["title"]), extra={"about": about})
        store.changed()
        return {"ok": True, "about": about, "talk_id": tid}

    if i is not None:
        routes[i] = (routes[i][0], routes[i][1], r_talk_new) + tuple(routes[i][3:])
    else:
        routes.append((r"/talk/new", "POST", r_talk_new))

    # ---- state
    def state(out):
        with oops.quiet():
            if isinstance(out, dict):
                out["talk_about"] = True
                cur = now_about()
                out["talk_about_now"] = {"job": cur["job"], "title": cur.get("title") or ""} if cur else None
    hooks.post(store, "state", state, by="talkabout")
    try:   # 1.16.4 끝낸 일에 이어서 고치기 (carryon.py): 앞 일 목록·멈춘 일 되살리기·앞 결과 붙이기
        carryon.install(store, worker, now_about)
    except Exception as e:
        sys.stderr.write("[plop] carryon 을 붙이지 못함: %s\n" % type(e).__name__)
    return True
