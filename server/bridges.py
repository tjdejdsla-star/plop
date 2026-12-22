# -*- coding: utf-8 -*-
"""바깥 통로·출처·가져오기 (extend-1211 묶음 5: 905·900·1017·899·1015·1016·906·1020·902).

텔레그램 잇기(905)  POST /channels/telegram/link {"token"} → getMe 확인 → 키 보관소(telegram-bot) → 사용자가 봇에 아무 말이나 보내면
                     getUpdates 로 chat_id 를 저절로 찾아 config channels.telegram 에 저장. GET 은 지금 상태와 봇 만드는 걸음.
Slack 잇기(900·1017) POST /channels/slack/link {"token", "user"?} → auth.test 확인 → 키 보관소(slack-bot) → config channels.slack 을
                     꺼진 채로("off": true). POST /channels/slack {"on"} 로 켜고 끈다. 통로 몸통은 channels/slack.py.
이슈 출처(899·1015·1016) 내장 내 기능 issues-linear·issues-jira(addons_builtin, 꺼진 채). 내 기능이 읽을 수 있는 연결에
                     linear·jira 를 더한다(이어진 커넥터의 읽기 도구만). plop 은 연결 여부만 보고 이슈 다루기는 커넥터에 맡긴다.
가져오기(906·1020)   POST /import {"text"} 또는 {"scan": true}(~/.claude/CLAUDE.md·~/.codex/AGENTS.md·~/.gemini/GEMINI.md·crontab·
                     LaunchAgents 를 읽기만) → 나를 기억하기·기억 한 장·예약으로 옮길 안을 카드 한 장 → POST /import/<번호>/apply {"pick": [..]}
                     고른 것만 넣는다. 비밀처럼 보이는 줄은 빼고 몇 줄 뺐는지만 알린다. 옮긴 예약은 멈춘 채(원래 것과 겹치지 않게).
좁은 키(902)         POST /keys/scoped {"name", "scope": ["capture"|"signal"]} → 키를 한 번만 보여 준다(plop 은 해시만 둠).
                     GET /keys/scoped · POST /keys/scoped/<이름>/delete. 그 키는 X-Hub-Key 로 그 주소에서만 통한다.
"""
from __future__ import annotations

import oops  # c1-1210
import hooks
import hashlib, hmac, json, os, plistlib, re, secrets, subprocess, sys, threading, time
import urllib.error, urllib.request

import config

HERE = os.path.dirname(os.path.abspath(__file__))
_S = {"srv": None, "store": None, "tg": {"state": "none"}}
_lock = threading.RLock()
TG_TOKEN = re.compile(r"^\d{5,12}:[A-Za-z0-9_-]{30,60}$")
SECRET_LINE = re.compile(r"(api[_-]?key|secret|token|password|passwd|비밀번호|비번|토큰|키\s*[:=]|sk-[A-Za-z0-9]{10,}|ghp_[A-Za-z0-9]{10,}|"
                         r"xox[abp]-|AKIA[0-9A-Z]{12,}|-----BEGIN|@[a-z0-9.-]+\.[a-z]{2,}\b.*(pw|비번))", re.I)


def conf():
    return config.part("extend")


def _one(s, n=200):
    return " ".join(str(s or "").split())[:n]


def _channels():
    return dict(config.get().get("channels") or {})


def _save_channel(name, ch):
    cur = _channels()
    cur[name] = ch
    config.save({"channels": cur})


# ------------------------------------------------------------ 텔레그램 잇기 (905)
TG_STEPS = ["텔레그램에서 @BotFather 를 찾아 /newbot 을 보내요.", "봇 이름과 아이디(끝이 bot)를 정하면 키(숫자:글자)를 줘요.",
            "그 키를 여기 붙여 넣어요. plop 은 키를 키 보관소에만 둬요.", "만든 봇과의 대화를 열고 아무 말이나 한 번 보내요. plop 이 대화 번호를 저절로 찾아요."]


def _tg_api(token, method, timeout=30, **params):
    base = str(conf().get("telegram_api") or "https://api.telegram.org").rstrip("/")
    req = urllib.request.Request("%s/bot%s/%s" % (base, token, method), data=json.dumps(params).encode("utf-8"),
                                 headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        body = json.load(r)
    if not body.get("ok"):
        raise RuntimeError("텔레그램이 거절했어요")
    return body["result"]


def tg_status():
    st = dict(_S["tg"])
    for name, c in _channels().items():
        if isinstance(c, dict) and c.get("type") == "telegram" and c.get("chat_id"):
            st.setdefault("linked", name)
            if st.get("state") in ("none", None):
                st["state"] = "linked"
    st["steps"] = TG_STEPS
    return st


def tg_link(token):
    token = str(token or "").strip()
    if not TG_TOKEN.match(token):
        raise ValueError("텔레그램 봇 키 모양이 아니에요(숫자:글자).")
    try:
        me = _tg_api(token, "getMe", timeout=15)
    except urllib.error.HTTPError as e:
        raise ValueError("키가 맞지 않아요(%d)." % e.code)
    except Exception as e:
        raise RuntimeError("텔레그램에 닿지 못했어요(%s)." % type(e).__name__)
    import keybox
    keybox.put("telegram-bot", token, hosts=["api.telegram.org"], src="telegram-link")
    with _lock:
        _S["tg"] = {"state": "waiting", "bot": me.get("username"), "at": time.time()}
    threading.Thread(target=_tg_wait, args=(token, me.get("username")), daemon=True, name="tg-link").start()
    return tg_status()


def _tg_wait(token, bot):
    end = time.time() + float(conf().get("telegram_wait") or 600)
    offset = 0
    while time.time() < end:
        try:
            for u in _tg_api(token, "getUpdates", timeout=40, offset=offset, allowed_updates=["message"]):
                offset = u["update_id"] + 1
                chat = (u.get("message") or {}).get("chat") or {}
                if chat.get("type") == "private" and chat.get("id"):
                    name = next((n for n, c in _channels().items() if isinstance(c, dict) and c.get("type") == "telegram"), "telegram")
                    old = _channels().get(name) or {}
                    ch = {"type": "telegram", "key": "telegram-bot", "chat_id": chat["id"], "events": old.get("events") or ["ask", "failed", "msg"],
                          "inbound": True}
                    if conf().get("telegram_api"):
                        ch["api"] = conf()["telegram_api"]
                    _save_channel(name, ch)
                    try:
                        _tg_api(token, "getUpdates", timeout=5, offset=offset)   # 읽은 것 넘기기(통로가 같은 글을 다시 받지 않게)
                        _tg_api(token, "sendMessage", chat_id=chat["id"], text="plop 과 이어졌어요. 여기서 보낸 말은 plop 에 맡겨지고, 확인할 일은 여기로 알려 줄게요.")
                    except Exception as _oops_e:
                        oops.note(_oops_e)
                    with _lock:
                        _S["tg"] = {"state": "linked", "bot": bot, "linked": name, "at": time.time()}
                    _changed()
                    return
        except urllib.error.HTTPError as e:
            if e.code == 409:
                with _lock:
                    _S["tg"] = {"state": "busy", "bot": bot, "why": "이 봇을 다른 프로그램이 이미 읽고 있어요. plop 전용 봇을 따로 만들어 주세요."}
                return
            time.sleep(5)
        except Exception:
            time.sleep(5)
    with _lock:
        if _S["tg"].get("state") == "waiting":
            _S["tg"] = {"state": "timeout", "bot": bot, "why": "10분 안에 봇에게 온 말이 없어요. 봇에게 말을 보낸 뒤 다시 이어 주세요."}


# ------------------------------------------------------------ Slack 잇기 (900·1017)
def slack_link(token, user=None):
    token = str(token or "").strip()
    if not re.match(r"^xoxb-[A-Za-z0-9-]{10,200}$", token):
        raise ValueError("Slack 봇 키 모양이 아니에요(xoxb- 로 시작).")
    base = str(conf().get("slack_api") or "https://slack.com/api").rstrip("/")
    req = urllib.request.Request(base + "/auth.test", data=b"", headers={"Authorization": "Bearer " + token})
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            body = json.load(r)
    except Exception as e:
        raise RuntimeError("Slack 에 닿지 못했어요(%s)." % type(e).__name__)
    if not body.get("ok"):
        raise ValueError("키가 맞지 않아요(%s)." % _one(body.get("error"), 40))
    user = str(user or "").strip()
    if user and not re.match(r"^[UW][A-Z0-9]{6,20}$", user):
        raise ValueError("user 는 Slack 사용자 아이디(U로 시작)예요.")
    import keybox
    keybox.put("slack-bot", token, hosts=["slack.com"], src="slack-link")
    old = _channels().get("slack") or {}
    ch = {"type": "slack", "key": "slack-bot", "user": user or old.get("user") or "", "events": old.get("events") or ["ask", "failed", "msg"],
          "inbound": True, "off": old.get("off", True) if old else True}
    if conf().get("slack_api"):
        ch["api"] = conf()["slack_api"]
    _save_channel("slack", ch)
    return {"ok": True, "team": _one(body.get("team"), 60), "bot": _one(body.get("user"), 60), "on": not ch["off"],
            "note": "꺼진 채로 넣었어요. 켜면 %s DM 과 멘션을 몇 초마다 읽어요." % ("내" if ch["user"] else "(user 를 정하면)")}


def slack_on(on):
    ch = _channels().get("slack")
    if not isinstance(ch, dict):
        raise LookupError("먼저 Slack 봇을 이어 주세요.")
    if on and not ch.get("user"):
        raise ValueError("받을 사람(user)을 먼저 정해 주세요.")
    ch = dict(ch, off=not on)
    _save_channel("slack", ch)
    return {"on": on}


# ------------------------------------------------------------ 이슈 출처 (899·1015·1016)
ISSUE = {"linear": {"label": "Linear", "svc": "linear", "read": ["list_issues", "get_issue", "list_my_issues", "list_comments", "list_teams",
                                                                   "list_projects", "list_issue_statuses", "get_user", "search_issues"]},
         "jira": {"label": "Jira", "svc": "atlassian", "read": ["searchJiraIssuesUsingJql", "getJiraIssue", "getAccessibleAtlassianResources",
                                                                "atlassianUserInfo", "lookupJiraAccountId", "getVisibleJiraProjects"]}}


def _issue_server(kind):
    """이어진 커넥터의 서버 이름(도구 이름에 들어가는 꼴). 이어지지 않았으면 None."""
    try:
        import extend
        st, name = extend.service_state(ISSUE[kind]["svc"])
        if st != "ready" or not name or name.startswith("plugin:"):
            return None
        import connectors
        return connectors.server_id(name)
    except Exception:
        return None


def patch_links():
    import addons, connectors
    for k, v in ISSUE.items():
        if k not in addons.LINKS:
            addons.LINKS = tuple(addons.LINKS) + (k,)
        addons.PERMS.setdefault("%s.read" % k, "%s 읽기" % v["label"])
    raw_for, raw_tools = connectors.engines_for, connectors.tools

    def engines_for(kind):
        if kind in ISSUE:
            return ["claude"] if _issue_server(kind) else []
        return raw_for(kind)

    def tools(kind, engine, levels=("read",)):
        if kind in ISSUE:
            sid = _issue_server(kind) if engine == "claude" else None
            return ["mcp__%s__%s" % (sid, t) for t in ISSUE[kind]["read"]] if sid and "read" in levels else []
        return raw_tools(kind, engine, levels)
    connectors.engines_for, connectors.tools = engines_for, tools
    try:
        import addonplan
        addonplan.LINK_LABEL.update({k: v["label"] for k, v in ISSUE.items()})
    except Exception as _oops_e:
        oops.note(_oops_e)


# ------------------------------------------------------------ 가져오기 (906·1020)
PREF = re.compile(r"(해\s*줘|해\s*주세요|하지\s*마|하지\s*않|말\s*것|금지|항상|늘\s|언제나|먼저|선호|좋아해|싫어|원해|바라|쓰지\s*마|"
                  r"\balways\b|\bnever\b|\bprefer|\bdon'?t\b|\bdo not\b|\bavoid\b|\bplease\b)", re.I)
SOURCES = [("~/.claude/CLAUDE.md", "Claude 지시문"), ("~/.codex/AGENTS.md", "Codex 지시문"), ("~/.gemini/GEMINI.md", "Gemini 지시문")]
KEEP = 14 * 86400


def _cands_from_text(text, src):
    out, skipped, head, code = [], 0, "", False
    projects = set()
    try:
        import memsheet
        projects = {p for p in memsheet._projects(_S["store"])} if _S["store"] is not None else set()
    except Exception:
        projects = set()
    for raw in str(text or "").splitlines():
        line = raw.strip()
        if line.startswith("```"):
            code = not code
            continue
        if code or not line:
            continue
        if line.startswith("#"):
            head = line.strip("# ").strip()[:40]
            continue
        l = re.sub(r"^([-*•>]|\d+[.)])\s*", "", line).strip()
        if len(l) < 6 or len(l) > 300 or l.startswith("|"):
            continue
        if SECRET_LINE.search(l):
            skipped += 1
            continue
        if head in projects:
            out.append({"kind": "memsheet", "text": l, "project": head, "from": src})
        elif PREF.search(l):
            out.append({"kind": "aboutme", "text": l, "from": src})
    return out, skipped


_CRON = re.compile(r"^\s*(\d{1,2})\s+(\d{1,2})\s+\*\s+\*\s+([\d,\-*]+)\s+(.+)$")
DAYS = {"*": "매일", "1-5": "평일", "0,6": "주말", "6,0": "주말"}


def _cron_cands():
    out = []
    try:
        r = subprocess.run(["crontab", "-l"], capture_output=True, text=True, timeout=10)
        lines = r.stdout.splitlines() if r.returncode == 0 else []
    except (OSError, subprocess.SubprocessError):
        lines = []
    for ln in lines:
        m = _CRON.match(ln)
        if not m or ln.strip().startswith("#") or SECRET_LINE.search(ln):
            continue
        mi, hh, dw, cmd = m.groups()
        day = DAYS.get(dw)
        if not day:
            continue
        out.append({"kind": "schedule", "when": "%s %02d:%02d" % (day, int(hh), int(mi)), "text": "`%s` 돌려 줘" % _one(cmd, 160), "from": "crontab"})
    return out


def _own_agent(f):
    """plop 자신과 설정 live_words(운영 중인 서비스)의 것은 가져올 것으로 보이지 않는다."""
    if f.startswith(config.launch_labels()) or re.search(r"plop", f, re.I):
        return True
    try:
        return any(re.search(str(w), f, re.I) for w in (config.get().get("live_words") or []) if str(w).strip())
    except re.error:
        return False


def _launchd_cands():
    out = []
    d = os.path.expanduser("~/Library/LaunchAgents")
    if not os.path.isdir(d):
        return out
    for f in sorted(os.listdir(d))[:80]:
        if not f.endswith(".plist") or re.match(r"^(com\.apple|com\.google|com\.microsoft|homebrew)\.", f) or _own_agent(f):
            continue
        try:
            with open(os.path.join(d, f), "rb") as fh:
                p = plistlib.load(fh)
        except Exception:
            continue
        cal = p.get("StartCalendarInterval")
        cal = cal[0] if isinstance(cal, list) and cal else cal
        if not isinstance(cal, dict) or "Hour" not in cal:
            continue
        args = p.get("ProgramArguments") or [p.get("Program") or ""]
        cmd = " ".join(str(a) for a in args)[:160]
        if SECRET_LINE.search(cmd):
            continue
        day = "매주 %s요일" % "일월화수목금토"[int(cal["Weekday"]) % 7] if "Weekday" in cal else "매일"
        out.append({"kind": "schedule", "when": "%s %02d:%02d" % (day, int(cal["Hour"]), int(cal.get("Minute") or 0)),
                    "text": "`%s` 돌려 줘" % cmd, "from": "launchd %s" % f[:-6][:40]})
    return out


def scan(d):
    cands, skipped, read = [], 0, []
    if d.get("text"):
        c, s = _cands_from_text(str(d["text"])[:200000], "붙여 넣은 글")
        cands += c
        skipped += s
        read.append("붙여 넣은 글")
    if d.get("scan"):
        for path, label in SOURCES:
            p = os.path.expanduser(path)
            if os.path.isfile(p):
                try:
                    c, s = _cands_from_text(open(p, encoding="utf-8", errors="replace").read(200000), label)
                except OSError:
                    continue
                cands += c
                skipped += s
                read.append(label)
        for c in _cron_cands() + _launchd_cands():
            cands.append(c)
        read += ["crontab", "LaunchAgents"]
    seen, uniq = set(), []
    for c in cands:
        k = (c["kind"], re.sub(r"\s+", "", c["text"]))
        if k not in seen:
            seen.add(k)
            uniq.append(c)
    return uniq[:60], skipped, read


def import_start(store, d):
    if not (d.get("text") or d.get("scan")):
        raise ValueError("text 나 scan 을 주세요.")
    cands, skipped, read = scan(d)
    with _lock:
        iid = "i%s" % format(int(time.time() * 1000), "x")[-9:]
    rec = {"id": iid, "items": cands, "skipped": skipped, "read": read, "state": "draft", "at": time.time()}
    allp = {k: v for k, v in (store.get("extend_import", None) or {}).items() if time.time() - float(v.get("at") or 0) < KEEP}
    allp[iid] = rec
    store.set("extend_import", allp)
    n = {k: sum(1 for c in cands if c["kind"] == k) for k in ("aboutme", "memsheet", "schedule")}
    if cands:
        import extend
        text = "다른 곳에서 옮길 것을 찾았어요: 나를 기억하기 %d줄, 기억 한 장 %d줄, 예약 %d개. 고른 것만 넣을게요." % (n["aboutme"], n["memsheet"], n["schedule"])
        acts = [{"id": "all", "label": "모두 넣기", "call": {"path": "/import/%s/apply" % iid, "body": {"pick": "all"}}},
                {"id": "pick", "label": "골라 넣기", "open": "import:%s" % iid},
                {"id": "drop", "label": "그만두기", "call": {"path": "/import/%s/apply" % iid, "body": {"pick": []}}}]
        extend.open_card(store, "import", "가져오기", text, acts, "import:%s" % iid,
                         sub=("비밀처럼 보이는 %d줄은 뺐어요. " % skipped if skipped else "") + "옮긴 예약은 멈춘 채로 넣어요(원래 것과 겹치지 않게).",
                         line=text + "\n" + "\n".join("- %s: %s" % ({"aboutme": "기억", "memsheet": "기억 한 장", "schedule": "예약"}[c["kind"]],
                                                                   _one(c.get("when", "") + " " + c["text"], 80)) for c in cands[:12]))
    return import_public(rec)


def import_public(rec):
    return {"id": rec["id"], "state": rec["state"], "skipped": rec["skipped"], "read": rec["read"],
            "items": [dict(c, i=i) for i, c in enumerate(rec["items"])], "done": rec.get("done")}


def import_apply(store, iid, pick):
    allp = dict(store.get("extend_import", None) or {})
    rec = allp.get(iid)
    if not rec:
        raise LookupError("그 가져오기는 없어요.")
    if rec["state"] != "draft":
        raise RuntimeError("이미 정했어요.")
    idx = range(len(rec["items"])) if pick == "all" else [int(i) for i in (pick or []) if str(i).isdigit() and int(i) < len(rec["items"])]
    done = {"aboutme": 0, "memsheet": 0, "schedule": 0, "failed": 0}
    for i in idx:
        c = rec["items"][i]
        try:
            if c["kind"] == "aboutme":
                import aboutme
                aboutme.add(store, c["text"], src="import")
            elif c["kind"] == "memsheet":
                import memsheet
                memsheet.project_add(c["project"], c["text"])
            elif c["kind"] == "schedule":
                import plopcall
                out = plopcall._self("/schedule", {"text": c["text"], "when": c["when"]})
                sid = (out.get("item") or {}).get("id")
                if sid:
                    plopcall._self("/schedule/%d/pause" % int(sid), {})
            done[c["kind"]] += 1
        except Exception as e:
            done["failed"] += 1
            sys.stderr.write("[hub] import %s: %s\n" % (c["kind"], type(e).__name__))
    rec.update(state="applied" if idx else "dropped", done=done)
    allp[iid] = rec
    store.set("extend_import", allp)
    import extend
    c = next((c for c in extend._cards(store).values() if c.get("ref") == "import:%s" % iid and c.get("state") == "open"), None)
    if c:
        extend.close_card(store, c["id"], ("넣었어요: 기억 %d줄, 기억 한 장 %d줄, 예약 %d개(멈춘 채)%s." %
                                          (done["aboutme"], done["memsheet"], done["schedule"], ", %d개는 못 넣음" % done["failed"] if done["failed"] else ""))
                          if idx else "넣지 않았어요.", state="done" if idx else "dropped")
    return import_public(rec)


# ------------------------------------------------------------ 좁은 키 (902)
KEYS = "extend_keys"
SCOPES = {"capture": r"/capture", "signal": r"/signal",
          "status": None, "result": None, "answer": None}   # extend3-1211(1005) 바깥 AI 용 plop MCP 만 쓰는 범위(plopcall /plop/outside/*)


def _h(tok):
    return hashlib.sha256(("plop-scoped:" + tok).encode()).hexdigest()


def keys_list(store):
    d = dict(store.get(KEYS, None) or {})
    return {"keys": [{"name": n, "scope": v.get("scope"), "at": v.get("at"), "used": v.get("used")} for n, v in sorted(d.items())],
            "scopes": list(SCOPES)}


def key_new(store, name, scope):
    name = str(name or "").strip()
    if not re.match(r"^[A-Za-z0-9가-힣_.\- ]{2,30}$", name):
        raise ValueError("이름은 2~30자로 적어 주세요.")
    scope = [s for s in (scope or []) if s in SCOPES]
    if not scope:
        raise ValueError("scope 는 %s 가운데 하나 넘게예요." % "·".join(SCOPES))
    d = dict(store.get(KEYS, None) or {})
    if name in d:
        raise RuntimeError("같은 이름의 키가 있어요.")
    if len(d) >= 20:
        raise RuntimeError("키는 20개까지 만들 수 있어요.")
    tok = "plp_" + secrets.token_urlsafe(24)
    d[name] = {"hash": _h(tok), "scope": scope, "at": int(time.time())}
    store.set(KEYS, d)
    return {"name": name, "scope": scope, "key": tok, "note": "이 키는 지금 한 번만 보여요. 바깥 프로그램의 X-Hub-Key 에 넣어요."}


def key_del(store, name):
    d = dict(store.get(KEYS, None) or {})
    if d.pop(str(name), None) is None:
        raise LookupError("그런 키가 없어요.")
    store.set(KEYS, d)
    return {"ok": True}


def scoped_name(store, tok, scope):
    """맞는 좁은 키의 이름(그 범위가 있을 때만) 또는 None."""
    if not tok or not tok.startswith("plp_"):
        return None
    d = dict(store.get(KEYS, None) or {})
    h = _h(tok)
    for n, v in d.items():
        if hmac.compare_digest(str(v.get("hash")), h) and scope in (v.get("scope") or []):
            v["used"] = int(time.time())
            store.set(KEYS, d)
            return n
    return None


def _scoped_ok(store, tok, scope):
    return scoped_name(store, tok, scope) is not None


def wrap_key_routes(srv):
    """좁은 키가 맞으면 그 주소에서만 plop 의 단축어 키로 바꿔 끼워 원래 확인을 지나가게 한다."""
    store = srv.STORE
    real = getattr(srv, "shortcut_key", None)
    for i, r in enumerate(list(srv.ROUTES)):
        for scope, pat in SCOPES.items():
            if r[0] == pat and r[1] == "POST":
                raw = r[2]

                def fn(h, qs, *g, _raw=raw, _scope=scope):
                    k = h.headers.get("X-Hub-Key")
                    h.scoped_key = bool(k and k.startswith("plp_"))   # 바깥 프로그램이 보낸 것: 권한 단계와 폴더는 못 고른다(r_capture). 연결이 이어지므로 요청마다 다시 적는다
                    if h.scoped_key:
                        if not _scoped_ok(store, k, _scope):
                            raise srv.Bad(401, "키가 맞지 않거나 이 주소에 쓸 수 없는 키예요.")
                        sk = real() if real else None
                        if not sk:
                            raise srv.Bad(409, "plop 단축어 키가 아직 없어요. 설정에서 한 번 만들어 주세요.")
                        del h.headers["X-Hub-Key"]
                        h.headers["X-Hub-Key"] = sk
                    return _raw(h, qs, *g)
                srv.ROUTES[i] = (r[0], r[1], fn) + tuple(r[3:])


def _changed():
    try:
        _S["store"].changed()
    except Exception as _oops_e:
        oops.note(_oops_e)


def install(srv):
    _S.update(srv=srv, store=srv.STORE)
    store, Bad = srv.STORE, srv.Bad
    try:
        import channels
        from channels.slack import Slack
        channels.TYPES.setdefault("slack", Slack)
    except Exception as e:
        sys.stderr.write("[hub] slack 통로: %s\n" % type(e).__name__)
    try:
        patch_links()
    except Exception as e:
        sys.stderr.write("[hub] 이슈 연결: %s\n" % type(e).__name__)

    def _call(fn, *a, **k):
        try:
            return fn(*a, **k)
        except LookupError as e:
            raise Bad(404, str(e))
        except PermissionError as e:
            raise Bad(403, str(e))
        except (ValueError, TypeError) as e:
            raise Bad(400, _one(e))
        except RuntimeError as e:
            raise Bad(409, str(e))

    def r_tg_get(h, qs):
        return tg_status()

    def r_tg(h, qs):
        d = h.body()
        return _call(tg_link, d.get("token"))

    def r_slack_link(h, qs):
        d = h.body()
        return _call(slack_link, d.get("token"), d.get("user"))

    def r_slack(h, qs):
        d = h.body()
        if not isinstance(d.get("on"), bool):
            raise Bad(400, "on 은 true·false 예요.")
        return _call(slack_on, d["on"])

    def r_import(h, qs):
        d = h.body(4 * 1024 * 1024)
        return {"import": _call(import_start, store, d)}

    def r_import_one(h, qs, iid):
        rec = (store.get("extend_import", None) or {}).get(iid)
        if not rec:
            raise Bad(404, "그 가져오기는 없어요.")
        return {"import": import_public(rec)}

    def r_import_apply(h, qs, iid):
        d = h.body()
        return {"import": _call(import_apply, store, iid, d.get("pick"))}

    def r_keys(h, qs):
        return keys_list(store)

    def r_key_new(h, qs):
        d = h.body()
        return _call(key_new, store, d.get("name"), d.get("scope"))

    def r_key_del(h, qs, name):
        h.body()
        import urllib.parse
        return _call(key_del, store, urllib.parse.unquote(name))

    srv.ROUTES[:0] = [(r"/channels/telegram/link", "GET", r_tg_get), (r"/channels/telegram/link", "POST", r_tg),
                      (r"/channels/slack/link", "POST", r_slack_link), (r"/channels/slack", "POST", r_slack),
                      (r"/import", "POST", r_import), (r"/import/(i[a-z0-9]{2,12})", "GET", r_import_one),
                      (r"/import/(i[a-z0-9]{2,12})/apply", "POST", r_import_apply),
                      (r"/keys/scoped", "GET", r_keys), (r"/keys/scoped", "POST", r_key_new), (r"/keys/scoped/([^/]{1,90})/delete", "POST", r_key_del)]
    wrap_key_routes(srv)
