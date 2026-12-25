# -*- coding: utf-8 -*-
"""일 AI 가 쓰는 plop 도구 (extend-1211 묶음 4: 879·882·885·1022·1023·891·859).

plop 이 맡긴 일 하나가 plop 에게 다시 부탁하는 좁은 문. 도구는 tools/plop_mcp.py(표준 라이브러리 stdio MCP)가 내고,
그 MCP 는 이 파일의 /internal/plop/<도구> 로만 말한다(Mac 안에서만, 일마다 그 일만 쓰는 짧은 키 X-Plop-Job·X-Plop-Token).
  plop_delegate {text, project?}   하위 일 맡기기. 부모 줄에 묶임. 깊이 2·일 하나에 5개까지
  plop_job {n}                     일 상태 보기(이 일·같은 줄·내가 맡긴 일만)
  plop_stop {n}                    내가 맡긴 하위 일 멈추기
  plop_later {text, when}          예약(schedule.py, /schedule 과 같은 길)
  plop_ask_thread {thread, question}  다른 줄 AI 에게 한 줄 묻고 답 받기(일 하나에 10번까지, 2분 기다림)
  plop_notify {text, speak?}       알림. speak 는 config "extend": {"speak": true} 일 때만 Mac say
Claude 일에는 kit.mcp_servers 에 "plop" 서버를 더하고(approve.py 가 mcp__plop__ 을 묻지 않음), Codex·Gemini 일에는
같은 일을 하는 명령줄 안내를 일 지시문에 붙인다(kit.notes). 끄기: config "extend": {"plop_tools": false}
"""
from __future__ import annotations
from contextlib import suppress

import devkit
import oops  # c1-1210
import hooks
import hmac, hashlib, json, os, re, secrets, subprocess, sys, threading, time
import urllib.error, urllib.request

import config
import io
import permmode

HERE = os.path.dirname(os.path.abspath(__file__))
MAX_DEPTH = 2
MAX_KIDS = 5
MAX_ASKS = 10
_S = {"srv": None, "store": None}
_lock = threading.Lock()


def conf():
    return config.part("extend")


def on():
    return conf().get("plop_tools", True) is not False and not conf().get("off")


def _key():
    p = os.path.join(config.DATA, "run", "plop-call.key")
    with _lock:
        with suppress(OSError):
            with open(p, "rb") as f:
                k = f.read()
            if len(k) >= 32:
                return k
        os.makedirs(os.path.dirname(p), exist_ok=True)
        k = secrets.token_bytes(32)
        fd = os.open(p, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
        with os.fdopen(fd, "wb") as f:
            f.write(k)
        return k


def token(jid):
    return hmac.new(_key(), ("plop-job:%d" % int(jid)).encode(), hashlib.sha256).hexdigest()[:32]


def plop_url():
    srv = _S["srv"]
    port = srv.current_port() if srv is not None and hasattr(srv, "current_port") else int(os.environ.get("PLOP_SERVER_PORT") or 8787)
    return "http://127.0.0.1:%d" % port


def server_entry(jid):
    return {"command": sys.executable or "python3", "args": [os.path.join(HERE, "tools", "plop_mcp.py")],
            "env": {"PLOP_URL": plop_url(), "PLOP_JOB": str(int(jid)), "PLOP_TOKEN": token(jid)}}


def _mcp_post(out, info, text="", c=None, user=None, cwd=None):
    with oops.quiet():
        jid = int((info or {}).get("job_id") or (info or {}).get("id") or 0) if isinstance(info, dict) else 0
        if jid and on():
            out = dict(out or {})
            out["plop"] = server_entry(jid)
    return out


def cli_note(info, engine=""):
    """Codex·Gemini 일: 같은 도구를 명령줄로."""
    if engine == "claude_code" or not on() or not isinstance(info, dict) or not info.get("id"):
        return ""
    jid = int(info["id"])
    # tools/plop(cli-1211)은 사람용 명령(넓은 권한)이라 쓰지 않음. 일 키·한도는 plop_mcp.py 쪽만 지킴
    tool = devkit.command(os.path.join(HERE, "tools", "plop_mcp.py"), "call")
    # Super 일에는 더 넓은 길을 적은 direct_mac.guide 가 따로 붙는다
    import direct_google
    extra = "" if permmode.ultra(jid) else ("\nMac 앱을 직접 조작할 때 plop_mac {action:status|open|inspect|press|set_text,app,control?,text?}. "
             "inspect에서 받은 control만 한 번 사용. set_text는 문서 전체 교체. 보안·승인 창 조작 금지.")
    if direct_google.ready("mail", "out") or direct_google.ready("drive", "upload"):
        extra += ("\nGoogle 전송 요청은 위 명령의 JSON 자리에 - 를 쓰고 표준 입력으로 전달한다. "
                  "거절·오류·응답 누락 시 다른 수단으로 재전송하지 않는다. 경로는 작업실 기준 첨부/, drafts/, reports/.")
        if direct_google.ready("mail", "out"):
            extra += " 명시한 발송은 plop_gmail_send {to,subject,body,files?,account?}. " + direct_google.accounts_line("mail")
        if direct_google.ready("drive", "upload"):
            extra += " 내 Drive 최상위에 새 파일 저장은 plop_drive_upload {file,account?}. " + direct_google.accounts_line("drive")
    return ("\n\n[plop 도구] 하위 일 맡기기·일 상태 보기·멈추기·예약·다른 줄에 묻기·알림이 필요하면 이 명령을 쓴다(이 일에서만 통하는 키):\n"
            "PLOP_URL=%s PLOP_JOB=%d PLOP_TOKEN=%s %s <도구> '<JSON>'\n"
            "도구: plop_delegate {\"text\",\"project\"?} · plop_job {\"n\"} · plop_stop {\"n\"} · plop_later {\"text\",\"when\"} · "
            "plop_ask_thread {\"thread\",\"question\"} · plop_notify {\"text\"}. 꼭 필요할 때만 쓰고, 맡긴 일은 끝나면 plop_job 으로 본다."
            % (plop_url(), jid, token(jid), tool)) + extra


# ------------------------------------------------------------ 서버 쪽
def _self(path, body, timeout=60):
    req = urllib.request.Request(plop_url() + path, data=json.dumps(body, ensure_ascii=False).encode("utf-8"), method="POST",
                                 headers={"Content-Type": "application/json", "Host": "127.0.0.1"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.loads(r.read().decode("utf-8") or "{}")


@oops.give(None)
def _thread_of(store, jid):
    import dispatch
    return dispatch.mapped(store, "job", int(jid))


def _job(store, n):
    r = store.q("SELECT id, title, status, summary, error, finished FROM jobs WHERE id=?", (int(n),))
    return dict(r[0]) if r else None


def delegate(store, jid, d):
    text = " ".join(str(d.get("text") or "").split())[:4000]
    if len(text) < 4:
        raise ValueError("맡길 일(text)을 적어 주세요.")
    depth = int(store.get("plop_depth:%d" % jid, 0) or 0)
    if depth >= MAX_DEPTH:
        raise PermissionError("하위 일은 %d단계까지만 맡길 수 있어요. 이 일 안에서 끝내 주세요." % MAX_DEPTH)
    kids = list(store.get("plop_kids:%d" % jid, None) or [])
    if len(kids) >= MAX_KIDS:
        raise PermissionError("일 하나에 하위 일은 %d개까지예요." % MAX_KIDS)
    tid = _thread_of(store, jid)
    proj = re.sub(r"[()\n]", " ", str(d.get("project") or "")).strip()[:40]
    body = {"text": text + ("\n(맡긴 곳: plop 일 #%d)" % jid) + (" (프로젝트: %s)" % proj if proj else ""), "mode": "task"}
    if tid:
        body.update(thread=tid, ai=True)   # 같은 줄이라 단계도 같다. 사용자가 한 말은 아니다
    else:
        body["capped"] = True   # 이 일이 고른 프로젝트의 더 넓은 단계를 물려받지 않게
    out = _self("/capture", body)
    jobs = [int(x.get("job") or x.get("id")) for x in (out.get("parts") or []) if isinstance(x, dict) and str(x.get("job") or x.get("id") or "").isdigit()]
    for c in jobs:
        store.set("plop_depth:%d" % c, depth + 1)
        store.set("plop_parent:%d" % c, jid)
        if tid:
            with oops.quiet():
                import dispatch
                dispatch.attach(store, "job", c, tid)
    store.set("plop_kids:%d" % jid, kids + jobs)
    return {"jobs": jobs, "thread": tid, "note": "맡겼어요. plop_job 으로 상태를 봐요." if jobs else "맡기지 못했어요(일로 나뉘지 않음)."}


def _may_see(store, jid, n):
    if n == jid or int(store.get("plop_parent:%d" % n, 0) or 0) == jid:
        return True
    t = _thread_of(store, jid)
    return bool(t) and _thread_of(store, n) == t


def job(store, jid, d):
    n = int(d.get("n") or 0)
    j = _job(store, n) if n else None
    if not j or not _may_see(store, jid, n):
        raise LookupError("볼 수 있는 일이 아니에요(이 일·같은 줄·내가 맡긴 일만).")
    return {"n": n, "title": j["title"], "status": j["status"], "summary": (j.get("summary") or "")[:800], "error": (j.get("error") or "")[:300],
            "done": j["status"] in ("done", "failed", "canceled")}


def stop(store, jid, d):
    n = int(d.get("n") or 0)
    if int(store.get("plop_parent:%d" % n, 0) or 0) != jid:
        raise PermissionError("내가 맡긴 하위 일만 멈출 수 있어요.")
    _self("/jobs/%d/cancel" % n, {})
    return {"n": n, "stopped": True}


def later(store, jid, d):
    text, when = str(d.get("text") or "").strip(), str(d.get("when") or "").strip()
    if len(text) < 2 or not when:
        raise ValueError("무엇을(text)·언제(when) 둘 다 적어 주세요.")
    out = _self("/schedule", {"text": text[:2000], "when": when[:200]})
    return {"item": out.get("item"), "say": out.get("say")}


def ask_thread(store, jid, d):
    tid = int(d.get("thread") or 0)
    q = " ".join(str(d.get("question") or "").split())[:1500]
    if not tid or len(q) < 2:
        raise ValueError("줄 번호(thread)와 물음(question)을 적어 주세요.")
    n = int(store.get("plop_asks:%d" % jid, 0) or 0)
    if n >= MAX_ASKS:
        raise PermissionError("다른 줄에는 일 하나에 %d번까지 물을 수 있어요." % MAX_ASKS)
    store.set("plop_asks:%d" % jid, n + 1)
    out = _self("/capture", {"text": "[plop 일 #%d 이 묻는 말] %s" % (jid, q), "thread": tid, "mode": "ask", "capped": True})
    rid = ((out.get("talk") or {}).get("reply_id"))
    if not rid:
        return {"answer": None, "note": "그 줄에서 답을 받지 못했어요."}
    end = time.time() + float(conf().get("ask_wait") or 120)
    while time.time() < end:
        r = store.q("SELECT text, done FROM talk WHERE id=?", (int(rid),))
        if r and r[0]["done"]:
            return {"answer": (r[0]["text"] or "")[:3000]}
        time.sleep(1)
    return {"answer": None, "note": "2분 안에 답이 오지 않았어요."}


def notify(store, jid, d):
    text = " ".join(str(d.get("text") or "").split())[:600]
    if not text:
        raise ValueError("알릴 글(text)이 비어 있어요.")
    tid = _thread_of(store, jid)
    import direct  # 플롭-798: 알림도 바깥 행동이라 보내는 중에 꺼지면 다시 켤 때 확인 카드로 멈춘다
    key = direct.outward_begin(jid, "notify")
    try:
        store.notify("msg", "plop 일 #%d" % jid, text, {"level": 6,   # 828: 하는 중에 알리는 말은 끝남이 아니라 소식
                                                        **({"open": "thread:%d" % tid} if tid else {})})
    except Exception:
        direct.outward_fail(key)
        raise
    direct.outward_done(key)
    spoke = False
    if d.get("speak") and conf().get("speak") is True and sys.platform == "darwin":
        with suppress(OSError):
            subprocess.Popen(["say", text[:200]], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            spoke = True
    return {"ok": True, "spoke": spoke}


def _direct(op):
    def call(store, jid, args):
        import direct
        return getattr(direct, op)(store, jid, args)
    return call


TOOLS = {"plop_delegate": delegate, "plop_job": job, "plop_stop": stop, "plop_later": later, "plop_ask_thread": ask_thread, "plop_notify": notify,
         "plop_mac": _direct("mac_control"), "plop_gmail_send": _direct("gmail_send"), "plop_drive_upload": _direct("drive_upload")}


# ------------------------------------------------------------ 바깥 AI 가 부르는 plop (extend3-1211, 1005)
# Claude Desktop 같은 다른 AI 가 tools/plop_mcp.py serve --outside 로 붙어 /plop/outside/<도구> 를 부른다.
# 키는 좁은 키(plp_, /keys/scoped)이고 도구마다 범위가 하나씩 있어야 한다. 이 Mac 안에서만, 그 키로 맡긴 일만 본다.
OUT_SCOPE = {"plop_capture": "capture", "plop_status": "status", "plop_result": "result", "plop_ask": "answer"}
OUT_PER_HOUR = 20
SCHEMA_MAX = 6000
SCHEMA_KEY = "answer_schema:%s:%d"   # job·entry 마다 답 꼴(JSON Schema)


def _mine(store, name):
    d = store.get("plop_out:%s" % name, None) or {}
    return {"jobs": list(d.get("jobs") or []), "entries": list(d.get("entries") or []), "times": list(d.get("times") or [])}


def _own(store, name, n):
    """그 키로 맡긴 일(나중에 나뉜 갈래·하위 일 포함)인가."""
    m = _mine(store, name)
    r = store.q("SELECT id, entry_id, parent FROM jobs WHERE id=?", (int(n),))
    if not r:
        return False
    j = dict(r[0])
    return j["id"] in m["jobs"] or (j.get("entry_id") in m["entries"]) or (j.get("parent") in m["jobs"])


def clean_schema(sch):
    """받은 답 꼴을 확인해 그대로 돌려준다. 없으면 None, 틀리면 ValueError."""
    if sch is None:
        return None
    if not isinstance(sch, dict) or sch.get("type") not in ("object", "array", "string", "number", "integer", "boolean"):
        raise ValueError("schema 는 type 이 있는 JSON Schema 객체여야 해요.")
    if len(json.dumps(sch, ensure_ascii=False)) > SCHEMA_MAX:
        raise ValueError("schema 가 너무 길어요(%d자까지)." % SCHEMA_MAX)
    return sch


def _capture_ids(store, out):
    jobs = [p["id"] for p in (out.get("parts") or []) if isinstance(p, dict) and isinstance(p.get("id"), int)]
    q = out.get("quick") if isinstance(out.get("quick"), dict) else {}
    if isinstance(q.get("job"), int):
        jobs.append(q["job"])
    ents = []
    for jid in jobs:
        r = store.q("SELECT entry_id FROM jobs WHERE id=?", (jid,))
        if r and r[0]["entry_id"] and int(r[0]["entry_id"]) not in ents:
            ents.append(int(r[0]["entry_id"]))
    return jobs, ents


def keep_schema(store, out, sch):
    """/capture 로 생긴 일과 그 묶음(나중에 나뉘는 갈래까지)에 답 꼴을 단다. 단 일 번호 목록."""
    jobs, ents = _capture_ids(store, out)
    for jid in jobs:
        store.set(SCHEMA_KEY % ("job", jid), sch)
    for e in ents:
        store.set(SCHEMA_KEY % ("entry", e), sch)
    return jobs


def schema_of(store, jid):
    if not store or not jid:
        return None
    s = store.get(SCHEMA_KEY % ("job", int(jid)), None)
    if s:
        return s
    r = store.q("SELECT entry_id, parent FROM jobs WHERE id=?", (int(jid),))
    if not r:
        return None
    if r[0]["entry_id"]:
        s = store.get(SCHEMA_KEY % ("entry", int(r[0]["entry_id"])), None)
    if not s and r[0]["parent"]:
        s = store.get(SCHEMA_KEY % ("job", int(r[0]["parent"])), None)
    return s or None


def schema_note(sch):
    return ("\n\n[답 꼴] 이 일을 맡긴 쪽이 결과를 아래 JSON Schema 꼴로 받기를 바란다. 결과 틀(StructuredOutput)이 있으면 answer 칸에 이 꼴로 채우고, "
            "틀이 없으면 마지막 답 맨 끝에 '답 꼴:' 줄을 쓰고 그 다음에 ```json 블록 하나로 적는다.\n" + json.dumps(sch, ensure_ascii=False))


def answer_from(text):
    """결과 글에서 '답 꼴:' 다음(없으면 마지막) ```json 블록을 꺼낸다."""
    t = str(text or "")
    i = t.rfind("답 꼴:")
    blocks = re.findall(r"```json\s*\n(.*?)\n```", t[i:] if i >= 0 else t, re.S)
    for b in blocks[::-1]:
        try:
            return json.loads(b)
        except ValueError:
            continue
    return None


def _notes_post(out, info, text="", engine=""):
    s = schema_of(_S["store"], (info or {}).get("id")) if isinstance(info, dict) else None
    return (out or "") + schema_note(s) if s else out


def _kit_post(out, eng, req):
    """Claude 일의 결과 틀(--json-schema)에 answer 칸으로 답 꼴을 잇는다."""
    if not isinstance(out, dict) or not out.get("schema") or out.get("verify") or getattr(req, "role", "") != "work":
        return out
    info = getattr(req, "job", None) or {}
    s = schema_of(_S["store"], info.get("id")) if isinstance(info, dict) else None
    if not s:
        return out
    full = json.loads(out["schema"])
    full.setdefault("properties", {})["answer"] = s
    full["required"] = list(full.get("required") or []) + ["answer"]
    out["schema"] = json.dumps(full, ensure_ascii=False)
    return out


def _rebuild_post(out, role, said, data):
    if isinstance(data, dict) and "answer" in data and "답 꼴:" not in (out or ""):
        return (out or "") + "\n\n답 꼴:\n```json\n" + json.dumps(data["answer"], ensure_ascii=False) + "\n```"
    return out


def out_capture(store, name, d):
    text = str(d.get("text") or "").strip()
    if len(text) < 2:
        raise ValueError("맡길 말(text)을 적어 주세요.")
    sch = clean_schema(d.get("schema"))
    m = _mine(store, name)
    now = time.time()
    m["times"] = [t for t in m["times"] if now - t < 3600]
    if len(m["times"]) >= OUT_PER_HOUR:
        raise PermissionError("이 키로는 한 시간에 %d번까지 맡길 수 있어요." % OUT_PER_HOUR)
    proj = re.sub(r"[()\n]", " ", str(d.get("project") or "")).strip()[:40]
    body = {"text": text[:7900] + (" (프로젝트: %s)" % proj if proj else ""), "mode": "task", "capped": True}   # 바깥 AI 가 고른 프로젝트의 더 넓은 단계를 물려받지 않게
    if sch:
        body["schema"] = sch
    out = _self("/capture", body)
    jobs, ents = _capture_ids(store, out)
    m["jobs"] = (m["jobs"] + jobs)[-300:]
    m["entries"] = (m["entries"] + ents)[-300:]
    m["times"].append(now)
    store.set("plop_out:%s" % name, m)
    return {"jobs": jobs, "schema": bool(sch),
            "note": "맡겼어요. plop_status 로 상태를, 끝나면 plop_result 로 결과를 봐요." if jobs else "일로 나뉘지 않았어요(바로 답한 말이면 plop 앱에 있어요)."}


def _out_job(store, name, d):
    n = int(d.get("n") or 0)
    j = _job(store, n) if n else None
    if not j or not _own(store, name, n):
        raise LookupError("이 키로 맡긴 일이 아니에요.")
    return n, j


def _kids(store, n):
    return [dict(r) for r in store.q("SELECT id, title, status FROM jobs WHERE parent=? ORDER BY id", (n,))]


def out_status(store, name, d):
    n, j = _out_job(store, name, d)
    asks = store.q("SELECT COUNT(*) c FROM asks WHERE job_id=? AND status='pending'", (n,))[0]["c"]
    return {"n": n, "title": j["title"], "status": j["status"], "done": j["status"] in ("done", "failed", "canceled"),
            "waiting_me": int(asks), "parts": [{"n": k["id"], "title": k["title"], "status": k["status"]} for k in _kids(store, n)][:10]}


def out_result(store, name, d):
    n, j = _out_job(store, name, d)
    done = j["status"] in ("done", "failed", "canceled")
    if not done:
        return {"n": n, "done": False, "status": j["status"], "note": "아직 하는 중이에요. 조금 뒤에 다시 봐요."}
    r = store.q("SELECT result_text, path FROM jobs WHERE id=?", (n,))
    text = (r[0]["result_text"] or "") if r else ""
    return {"n": n, "done": True, "status": j["status"], "summary": (j.get("summary") or "")[:800], "error": (j.get("error") or "")[:300],
            "file": (r[0]["path"] if r else None) or None, "answer": answer_from(text), "text": text[:6000]}


# 바깥 AI(좁은 키)가 스스로 답하면 안 되는 확인: 키 빌려주기·올리기·Mac 직접·보내기·설치·시스템·비밀·지우기 (12-17 점검 높음 14)
# 막을 것을 적는 대신 답해도 되는 종류만 적는다: 종류가 비었거나 새로 생긴 것은 사람에게 (12-18 보안 검토)
_OUT_NO_KIND = ("플롭 직접 전송", "플롭 본문 변경", "키", "올리기", "Mac에서 직접")
_OUT_OK_CAT = ("read_out", "read_work", "write_shop", "write_work", "write_out", "command", "unclear", "web", "tools", "tools_read", "apps")


def _out_answerable(a):
    return not a.get("mac") and a.get("kind") not in _OUT_NO_KIND and (a.get("cat") or "") in _OUT_OK_CAT


def out_ask(store, name, d):
    """내 차례 물음: 비우면 그 키로 맡긴 일의 기다리는 확인 목록, {id, allow, note?} 면 확인에 답, {n, text} 면 끝난 일에 이어 답."""
    if d.get("id") is not None:
        a = store.ask(int(d["id"]))
        if not a or not a.get("job_id") or not _own(store, name, a["job_id"]):
            raise LookupError("이 키로 맡긴 일의 확인이 아니에요.")
        if not _out_answerable(a):
            raise PermissionError("이 확인은 plop 에서 직접 답해 주세요.")
        if not isinstance(d.get("allow"), bool):
            raise ValueError("allow 는 true 또는 false 여야 해요.")
        body = {"allow": d["allow"], "scope": "once", "remember": False}   # 바깥 AI 의 답은 이번 한 번만(늘 허용으로 남기지 않음)
        if isinstance(d.get("note"), str) and d["note"].strip():
            body["note"] = d["note"].strip()[:500]
        _self("/ask/%d" % int(d["id"]), body)
        return {"id": int(d["id"]), "answered": True}
    if d.get("n") is not None and d.get("text"):
        n, j = _out_job(store, name, d)
        _self("/jobs/%d/followup" % n, {"text": str(d["text"]).strip()[:4000]})
        return {"n": n, "answered": True, "note": "끝난 일에 이어서 맡겼어요. plop_status 로 봐요."}
    m = _mine(store, name)
    rows = store.q("SELECT id, job_id, mac, kind, cat, title, what, why FROM asks WHERE status='pending' ORDER BY id DESC LIMIT 50")
    waiting = [{"id": r["id"], "n": r["job_id"], "kind": r["kind"], "title": r["title"], "what": (r["what"] or "")[:300], "why": r["why"] or ""}
                for r in rows if r["job_id"] and _out_answerable(dict(r)) and _own(store, name, r["job_id"])][:10]
    return {"waiting": waiting, "note": "답하려면 plop_ask 에 {id, allow} 를, 끝난 일에 이어 말하려면 {n, text} 를 줘요." if waiting or m["jobs"] else "이 키로 맡긴 일이 아직 없어요."}


OUT_TOOLS = {"plop_capture": out_capture, "plop_status": out_status, "plop_result": out_result, "plop_ask": out_ask}


def mcp_config(srv=None):
    """Claude Desktop 등에 붙일 조각. 키 자리는 비워 둔다(사용자 설정 파일은 쓰지 않음)."""
    return {"config": {"mcpServers": {"plop": {"command": sys.executable or "python3",
                                               "args": [os.path.join(HERE, "tools", "plop_mcp.py"), "serve", "--outside"],
                                               "env": {"PLOP_URL": plop_url(), "PLOP_KEY": ""}}}},
            "where": "~/Library/Application Support/Claude/claude_desktop_config.json",
            "scopes": list(OUT_SCOPE.values()),
            "steps": ["plop 설정 > 좁은 키에서 capture·status·result·answer 범위로 키를 하나 만들어요.",
                      "아래 조각을 Claude Desktop 설정 파일의 mcpServers 안에 붙여요.",
                      "PLOP_KEY 칸에 만든 키(plp_…)를 넣어요.",
                      "Claude Desktop 을 다시 켜면 plop_capture·plop_status·plop_result·plop_ask 도구가 보여요."],
            "tools": sorted(OUT_TOOLS),
            "skill": "plop-handoff 스킬은 같은 일(맡기기)을 MCP 없이 해요. 이 MCP 를 붙였으면 스킬은 없어도 돼요."}


def install(srv):
    _S.update(srv=srv, store=srv.STORE)
    store, Bad = srv.STORE, srv.Bad
    import kit
    hooks.post(kit, "mcp_servers", _mcp_post, by="plopcall")

    def r_tool(h, qs, name):
        if not on():
            raise Bad(403, "plop 도구가 꺼져 있어요.")
        try:
            jid = int(h.headers.get("X-Plop-Job") or 0)
        except ValueError:
            jid = 0
        tok = str(h.headers.get("X-Plop-Token") or "")
        if not jid or not hmac.compare_digest(tok.encode(), token(jid).encode()):
            raise Bad(401, "이 일의 키가 맞지 않아요.")
        j = _job(store, jid)
        if not j or j["status"] in ("done", "failed", "canceled"):
            raise Bad(409, "끝난 일에서는 plop 도구를 쓸 수 없어요.")
        d = h.body()
        try:
            return TOOLS[name](store, jid, d)
        except LookupError as e:
            raise Bad(404, str(e))
        except PermissionError as e:
            raise Bad(403, str(e))
        except (ValueError, TypeError) as e:
            raise Bad(400, str(e)[:200])
        except urllib.error.HTTPError as e:
            try:
                msg = json.loads(e.read().decode("utf-8")).get("error")
            except Exception:
                msg = None
            raise Bad(409, msg or "plop 이 받지 못했어요(%d)." % e.code)

    srv.ROUTES[:0] = [(r"/internal/plop/(%s)" % "|".join(TOOLS), "POST", r_tool)]

    # extend3-1211(1005) 바깥 AI 도구·/capture 의 답 꼴(schema)
    hooks.post(kit, "notes", _notes_post, by="plopcall")
    hooks.post(kit, "rebuild", _rebuild_post, by="plopcall")
    with oops.quiet():
        from engines import claude_code
        hooks.post(claude_code.ClaudeCode, "_kit", _kit_post, by="plopcall")

    def r_out(h, qs, name):
        if not on():
            raise Bad(403, "plop 도구가 꺼져 있어요.")
        if hasattr(h, "via_tunnel") and h.via_tunnel():
            raise Bad(403, "바깥 AI 도구는 이 Mac 안에서만 써요.")
        import bridges
        who = bridges.scoped_name(store, str(h.headers.get("X-Plop-Key") or ""), OUT_SCOPE[name])
        if not who:
            raise Bad(401, "키가 맞지 않거나 이 도구(%s 범위)에 쓸 수 없는 키예요." % OUT_SCOPE[name])
        d = h.body()
        try:
            return OUT_TOOLS[name](store, who, d)
        except LookupError as e:
            raise Bad(404, str(e))
        except PermissionError as e:
            raise Bad(429 if "한 시간" in str(e) else 403, str(e))
        except (ValueError, TypeError) as e:
            raise Bad(400, str(e)[:200])
        except urllib.error.HTTPError as e:
            try:
                msg = json.loads(e.read().decode("utf-8")).get("error")
            except Exception:
                msg = None
            raise Bad(409, msg or "plop 이 받지 못했어요(%d)." % e.code)

    def r_config(h, qs):
        return mcp_config(srv)

    srv.ROUTES[:0] = [(r"/plop/outside/(%s)" % "|".join(OUT_TOOLS), "POST", r_out), (r"/extend/plop-mcp/config", "GET", r_config)]

    for i, r in enumerate(list(srv.ROUTES)):   # /capture 가 답 꼴(schema)을 받아 생긴 일에 단다
        if r[0] == r"/capture" and r[1] == "POST":
            def cap(h, qs, *g, _raw=r[2]):
                n = int(h.headers.get("Content-Length") or 0)
                raw = h.rfile.read(n) if n else b""
                sch = None
                try:
                    d = json.loads(raw.decode("utf-8") or "{}")
                except ValueError:
                    d = None   # 틀린 JSON 은 원래 /capture 가 400 으로 답한다
                if isinstance(d, dict) and "schema" in d:
                    try:
                        sch = clean_schema(d.pop("schema"))
                    except ValueError as e:
                        raise Bad(400, str(e))
                    raw = json.dumps(d, ensure_ascii=False).encode("utf-8")
                h.rfile = io.BytesIO(raw)
                del h.headers["Content-Length"]
                h.headers["Content-Length"] = str(len(raw))
                out = _raw(h, qs, *g)
                if sch and isinstance(out, dict):
                    out["schema_jobs"] = keep_schema(store, out, sch)
                    srv.WORKER.after_hand(out, lambda got: keep_schema(store, got, sch))   # 대화 AI 가 읽고 나중에 넘기는 일에도
                return out
            srv.ROUTES[i] = (r[0], r[1], cap) + tuple(r[3:])
            break
