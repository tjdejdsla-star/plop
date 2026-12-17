# -*- coding: utf-8 -*-
"""diag (diag-1211, 대조 1차 916·919·920·924·927·936): 문제 한 줄과 진단 묶음.

막힌 것을 plop 이 먼저 알아채 쉬운 말 한 줄로 보이고(state.problems), 물어볼 때 붙일 진단 글을 만든다.
- 920 자료·설정 파일이 깨짐: config.json(이미 config_error), data 의 다른 JSON, hub.db 온전함(한 시간에 한 번 quick_check)
- 924 알림 통로·연결 실패: 아이폰 푸시 마지막 실패, 텔레그램 같은 통로 실패(channels.LAST_ERR), 바깥 신호 확인 실패
- 919 GitHub 로그인 풀림: gh 로 한 번이라도 로그인한 Mac 이면 한 시간에 한 번 gh auth status. AI 로그인과 같은 꼴(kind login)
- 936 AI 프로그램 새 판: 하루 한 번 Claude(·npm 으로 깐 Codex) 판을 공식 배포처(npm 레지스트리)와 견줌. kind update
- 916 은 그 자리에서: 준비 명령(plop.json setup)은 입력을 기다리지 않게 하고 시간 제한 뒤 건너뛰며, gh 가 늦으면 이번 차례만 건너뜀
문제 꼴: {"id", "kind": data|link|login|update, "name", "say", "action"?: {"do", "label"}}  (state.problems, 없으면 빈 목록)

API
  GET  /diag                → {"text": 진단 글(비밀·집 경로 뺌), "problems": [...]}   설정 '진단 묶음 만들기'가 복사
  POST /diag/check          → 지금 다시 살펴보기 → {"problems"}
  POST /diag/fix {"id"}     → action 이 있는 문제 고치기(update: 공식 업데이트 명령을 뒤에서, login: 터미널에 로그인 명령) → {"ok", "started"}
끄기: config "diag": {"off": true}. 바깥 확인(npm 레지스트리)만 끄기: HUB_DIAG_NET=0.
"""
from __future__ import annotations

import json, os, platform, re, shutil, sqlite3, subprocess, sys, threading, time, urllib.request

import oops

EVERY = 600            # 가벼운 살핌
GH_EVERY = 3600
DB_EVERY = 3600
UPD_EVERY = 86400
DATA_JSONS = ("connectors.json", "detect.json", "i18n.json", "push-devices.json", "keybox.json", "live-activities.json")
NPM = {"claude": "@anthropic-ai/claude-code", "codex": "@openai/codex"}
_lock = threading.Lock()
_S = {"at": 0.0, "problems": [], "gh": (0.0, None), "db": (0.0, None), "fix": {}}
HOME = os.path.expanduser("~")


def _conf():
    try:
        import config
        c = config.get().get("diag")
        return c if isinstance(c, dict) else {}
    except Exception:
        return {}


def _data():
    import config
    return config.DATA


# ------------------------------------------------------------------ 살피기
def _p(id_, kind, name, say, action=None):
    d = {"id": id_, "kind": kind, "name": name, "say": say}
    if action:
        d["action"] = action
    return d


def check_files(data=None):
    """920: 설정·자료 파일이 깨졌나. 내용은 보지 않고 읽히는지만 본다."""
    out = []
    try:
        import config
        if config.error():
            out.append(_p("data:config.json", "data", "설정", "설정 파일(config.json)을 읽지 못해 앞의 설정으로 돌고 있어요. 백업에서 되살리거나 plop 에 고쳐 달라고 해 주세요."))
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:   # trust1-1211(963): 받은 때와 달라져 붙이지 않은 꾸러미
        import kit
        for name, why in sorted((getattr(kit, "BAD", {}) or {}).items()):
            out.append(_p("data:bundle:" + name, "data", "꾸러미", "꾸러미 '%s' 가 %s. 일에 붙이지 않고 있어요. 다시 받으면 돼요(bundle/pack.py get %s)." % (name, why, name)))
    except Exception as _oops_e:
        oops.note(_oops_e)
    data = data or _data()
    for f in DATA_JSONS:
        p = os.path.join(data, f)
        if not os.path.isfile(p):
            continue
        try:
            with open(p, encoding="utf-8") as fh:
                json.load(fh)
        except (OSError, ValueError, UnicodeDecodeError):
            out.append(_p("data:" + f, "data", "자료", "자료 파일 %s 이 깨져 있어요. plop 은 그 파일 없이 돌고 있어요. 백업에서 되살릴 수 있어요." % f))
    return out


def check_db(data=None, now=None, force=False):
    now = now or time.time()
    at, bad = _S["db"]
    if not force and now - at < DB_EVERY:
        return bad
    bad = None
    p = os.path.join(data or _data(), "hub.db")
    if os.path.isfile(p):
        try:
            c = sqlite3.connect("file:%s?mode=ro" % p, uri=True, timeout=10)
            r = c.execute("PRAGMA quick_check").fetchone()
            c.close()
            if not r or r[0] != "ok":
                bad = _p("data:hub.db", "data", "기록", "기록 파일(hub.db)에 깨진 곳이 있어요. 지금은 돌지만, 백업을 하나 만들어 두고 plop 에 고쳐 달라고 해 주세요.",
                         {"do": "backup", "label": "백업 만들기"})
        except sqlite3.Error as e:
            bad = _p("data:hub.db", "data", "기록", "기록 파일(hub.db)을 살피지 못했어요(%s)." % type(e).__name__)
    _S["db"] = (now, bad)
    return bad


def _friendly_signal(sid, text):
    t = str(text or "")
    if re.search(r"auth login|401|Bad credentials|authenticat|not logged", t, re.I):
        return None   # GitHub 로그인 문제는 login 카드 하나로
    if re.search(r"timed? ?out|시간|늦어", t, re.I):
        return "%s 확인이 늦어 이번엔 건너뛰었어요. 다음 차례에 다시 봐요." % sid
    return "%s 확인이 안 돼요: %s" % (sid, t[:80])


def check_links():
    """924: 알림 통로·연결 실패를 한 줄씩."""
    out = []
    try:
        from channels import apns
        last = apns.PUSH.last
        if last.get("ok") is False and time.time() - float(last.get("at") or 0) < 86400:
            out.append(_p("link:push", "link", "아이폰 푸시", "아이폰 푸시를 보내지 못했어요(%s). 앱을 한 번 열면 기기 번호가 새로 와요." % (last.get("why") or "?")))
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        import channels
        for name, e in sorted((getattr(channels, "LAST_ERR", {}) or {}).items()):
            out.append(_p("link:ch:" + name, "link", name, "알림 통로 '%s' 로 보내지 못했어요(%s). 설정의 그 통로 값을 확인해 주세요." % (name, e.get("why") or "?")))
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        import link
        if link.LINK:
            s = link.LINK.status()
            if s.get("devices") and s.get("relay") and not s.get("relay_online") and s.get("relay_error"):
                out.append(_p("link:relay", "link", "폰 연결", "밖에서 폰으로 닿는 연결(중계)이 끊겨 있어요(%s). 같은 Wi-Fi 에서는 그대로 써요." % str(s["relay_error"])[:60]))
    except Exception as _oops_e:
        oops.note(_oops_e)
    try:
        import signals
        labels = getattr(signals, "LABEL", {}) or {}
        for sid, e in sorted((signals._S.get("err") or {}).items()):
            say = _friendly_signal(labels.get(sid, sid), e.get("text"))
            if say:
                out.append(_p("link:signal:" + sid, "link", labels.get(sid, sid), say))
    except Exception as _oops_e:
        oops.note(_oops_e)
    return out


def _gh_bin():
    return shutil.which("gh") or next((p for p in ("/opt/homebrew/bin/gh", "/usr/local/bin/gh") if os.path.exists(p)), None)


def check_gh(now=None, force=False, run=None):
    """919: gh 로 로그인한 적 있는 Mac 이면 풀렸는지 본다(한 시간에 한 번)."""
    now = now or time.time()
    at, bad = _S["gh"]
    if not force and now - at < GH_EVERY:
        return bad
    bad = None
    gh = _gh_bin()
    hosts = os.path.join(HOME, ".config", "gh", "hosts.yml")
    if gh and os.path.exists(hosts):
        try:
            r = (run or subprocess.run)([gh, "auth", "status", "--hostname", "github.com"], stdin=subprocess.DEVNULL,
                                        capture_output=True, text=True, timeout=15)
            if r.returncode != 0:
                bad = _p("login:gh", "login", "GitHub", "GitHub 로그인이 풀렸어요. PR 만들기와 빌드 실패 알림이 멈춰 있어요.",
                         {"do": "login", "label": "로그인"})
        except subprocess.TimeoutExpired:
            pass   # 916: 늦으면 이번엔 건너뜀
        except OSError as _oops_e:
            oops.note(_oops_e)
    _S["gh"] = (now, bad)
    return bad


def _ver(s):
    m = re.search(r"(\d+)\.(\d+)\.(\d+)", str(s or ""))
    return tuple(int(x) for x in m.groups()) if m else None


def _latest(pkg, fetch=None):
    if fetch:   # 시험에서 바꿔 끼움
        try:
            return fetch(pkg)
        except Exception:
            return None
    if os.environ.get("HUB_DIAG_NET") == "0":
        return None
    try:
        req = urllib.request.Request("https://registry.npmjs.org/%s/latest" % pkg, headers={"User-Agent": "plop-diag"})
        with urllib.request.urlopen(req, timeout=10) as r:
            return json.loads(r.read().decode("utf-8")).get("version")
    except Exception:
        return None


def _how(id_, b):
    """그 AI 를 무엇으로 바꿀지. 앱 안에 든 것은 앱이 스스로 바꾸므로 None."""
    if not b or ".app/" in b:
        return None
    if id_ == "claude":
        return [b, "update"]
    rb = os.path.realpath(b)
    if "/Cellar/" in rb or "/homebrew/" in rb.lower():
        brew = shutil.which("brew") or "/opt/homebrew/bin/brew"
        return [brew, "upgrade", "codex"] if os.path.exists(brew) else None
    npm = shutil.which("npm") or os.path.join(os.path.dirname(rb), "npm")
    return [npm, "install", "-g", NPM[id_] + "@latest"] if os.path.exists(npm) else None


def check_updates(store=None, now=None, force=False, fetch=None, run=None):
    """936: 하루 한 번 AI 프로그램 판을 공식 배포처와 견준다. 기억은 kv diag:upd(다시 켜도 하루 한 번)."""
    now = now or time.time()
    memo = (store.get("diag:upd", None) if store else None) or {}
    if not force and now - float(memo.get("at") or 0) < UPD_EVERY:
        return memo.get("items") or []
    items = []
    try:
        import detect
        for id_ in ("claude", "codex"):
            b = detect.find_bin(detect.BINS[id_], detect.ENVS[id_])
            how = _how(id_, b)
            if not how:
                continue
            try:
                r = (run or subprocess.run)([b, "--version"], stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=15)
                cur = _ver(r.stdout or r.stderr)
            except (OSError, subprocess.TimeoutExpired):
                cur = None
            new = _ver(_latest(NPM[id_], fetch))
            if cur and new and new > cur:
                it = _p("update:" + id_, "update", detect.NAMES[id_], "%s 새 판이 있어요" % detect.NAMES[id_],
                        {"do": "update", "label": "업데이트"})
                it["detail"] = "%s → %s" % (".".join(map(str, cur)), ".".join(map(str, new)))   # words3-1211 판 번호는 따로
                items.append(it)
    except Exception as _oops_e:
        oops.note(_oops_e)
    if store:
        store.set("diag:upd", {"at": now, "items": items})
    return items


EXTRA = []   # site-1211 다른 조각이 더하는 문제 () -> [problem] (siteopts: 깨진 plop.json)


def refresh(store=None, force=False):
    if _conf().get("off"):
        with _lock:
            _S["problems"], _S["at"] = [], time.time()
        return []
    ps = check_files() + [x for x in [check_db(force=force)] if x] + check_links() + [x for x in [check_gh(force=force)] if x]
    ps += check_updates(store, force=force)
    try:   # 937-1211 plop 자신의 새 판
        import plugins
        if "selfupdate" in plugins.LOADED:
            import selfupdate
            p = selfupdate.problem(store)
            if p:
                ps.append(p)
    except Exception as _oops_e:
        oops.note(_oops_e)
    for _fn in EXTRA:   # site-1211
        try:
            ps += list(_fn() or [])
        except Exception as _oops_e:
            oops.note(_oops_e)
    for k, f in list(_S["fix"].items()):   # 고치는 중이면 단추 대신 '하는 중'
        for p in ps:
            if p["id"] == k and not f.get("done"):
                p["busy"] = True
                p.pop("action", None)
    with _lock:
        _S["problems"], _S["at"] = ps, time.time()
    return ps


def problems():
    with _lock:
        return [dict(x) for x in _S["problems"]]


# ------------------------------------------------------------------ 고치기
def _open_terminal(cmd):
    """사람이 눌렀을 때만: 터미널 창에 공식 로그인 명령을 띄운다(입력은 사람이 함)."""
    d = os.path.join(_data(), "run")
    os.makedirs(d, exist_ok=True)
    p = os.path.join(d, "plop-로그인.command")
    with open(p, "w", encoding="utf-8") as f:
        f.write("#!/bin/bash\n# plop 이 띄운 로그인 창이에요. 끝나면 닫아도 돼요.\n%s\n" % " ".join(cmd))
    os.chmod(p, 0o700)
    subprocess.Popen(["/usr/bin/open", "-a", "Terminal", p], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def fix(store, id_, popen=None):
    ps = {p["id"]: p for p in problems()}
    p = ps.get(id_)
    if not p or not p.get("action"):
        raise KeyError(id_)
    do = p["action"]["do"]
    if do == "login" and id_ == "login:gh":
        gh = _gh_bin()
        if not gh:
            raise KeyError(id_)
        (popen or _open_terminal)([gh, "auth", "login", "--hostname", "github.com", "--web"])
        _S["gh"] = (0.0, None)   # 다음 살핌에서 다시 봄
        return {"ok": True, "started": "login"}
    if do == "update" and id_.startswith("update:"):
        import detect
        ai = id_.split(":", 1)[1]
        how = _how(ai, detect.find_bin(detect.BINS[ai], detect.ENVS[ai]))
        if not how:
            raise KeyError(id_)
        _S["fix"][id_] = {"at": time.time(), "done": False}

        def go():
            ok = False
            try:
                r = subprocess.run(how, stdin=subprocess.DEVNULL, capture_output=True, text=True, timeout=900)
                ok = r.returncode == 0
            except (OSError, subprocess.TimeoutExpired) as _oops_e:
                oops.note(_oops_e)
            _S["fix"][id_] = {"at": time.time(), "done": True, "ok": ok}
            check_updates(store, force=True)
            refresh(store)
            try:
                store.changed()
            except Exception:
                pass
        (popen or (lambda f: threading.Thread(target=f, daemon=True).start()))(go)
        refresh(store)
        return {"ok": True, "started": "update"}
    if do == "plop_update":   # 937-1211
        import selfupdate
        try:
            return selfupdate.apply(store)
        except ValueError:
            raise KeyError(id_)
    if do == "backup":
        import backup
        return dict(backup.make("기록 파일 살핀 뒤"), started="backup")
    raise KeyError(id_)


# ------------------------------------------------------------------ 진단 글 (927)
def plop_version():
    """server.py 의 VERSION 한 줄을 읽는다(서버를 불러오지 않고)."""
    try:
        with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "server.py"), encoding="utf-8") as f:
            for ln in f:
                m = re.match(r'^VERSION\s*=\s*"([^"]+)"', ln)
                if m:
                    return m.group(1)
    except OSError:
        pass
    return "?"


_KEYISH = re.compile(r"(sk-[A-Za-z0-9_-]{8,}|gh[pousr]_[A-Za-z0-9]{20,}|xox[abp]-[A-Za-z0-9-]{10,}|AIza[A-Za-z0-9_-]{20,}|eyJ[A-Za-z0-9_-]{20,}|\b[A-Fa-f0-9]{40,}\b)")


def scrub(text):
    t = _KEYISH.sub("(뺌)", str(text or ""))
    try:   # 일 넘기기와 같은 가림 규칙도 건다(bearer·password= 꼴 등)
        import handoff
        t = handoff.SECRET.sub("(뺌)", t)
    except Exception as _oops_e:
        oops.note(_oops_e)
    return t.replace(HOME, "~")


def report(srv=None, store=None):
    lines = []
    add = lines.append
    ver = plop_version()
    add("plop 진단 묶음 · %s" % time.strftime("%Y-%m-%d %H:%M"))
    add("판 %s · macOS %s · 파이썬 %s · %s" % (ver, platform.mac_ver()[0] or platform.platform(), platform.python_version(), platform.machine()))
    try:
        import detect
        st = detect.state()
        for a in st.get("tools") or st.get("ai") or []:
            if isinstance(a, dict):
                add("AI %s: %s%s" % (a.get("name") or a.get("id"), a.get("state"), (" · " + a["via"]) if a.get("via") else ""))
    except Exception as e:
        add("AI 상태를 읽지 못했어요(%s)" % type(e).__name__)
    if srv is not None:
        try:
            w = getattr(srv, "WORKER", None)
            add("일꾼: %s · 도는 일 %d" % ("멈춤" if getattr(w, "paused", False) else "돎", len(getattr(w, "active", {}) or {})))
        except Exception:
            pass
    try:
        import plugins
        loaded = getattr(plugins, "LOADED", {}) or {}
        add("붙은 기능 %d개" % len(loaded))
        failed = getattr(plugins, "FAILED", None)
        if failed:
            add("못 붙은 기능: " + ", ".join(sorted(failed)[:20]))
    except Exception:
        pass
    try:
        from channels import apns
        add("아이폰 푸시: " + apns.PUSH.status().get("say", ""))
    except Exception:
        pass
    try:
        import link
        if link.LINK:
            s = link.LINK.status()
            add("폰 연결: 짝지은 기기 %d · 중계 %s · 같은 Wi-Fi %s" % (len(s.get("devices") or []), "닿음" if s.get("relay_online") else "안 닿음",
                                                          "켬" if (s.get("lan") or {}).get("on") else "끔"))
    except Exception:
        pass
    try:
        du = shutil.disk_usage(HOME)
        add("저장 공간: 남은 %.0fGB / %.0fGB" % (du.free / 1e9, du.total / 1e9))
    except OSError:
        pass
    if store is not None:
        try:
            r = store.q("SELECT status, COUNT(*) n FROM jobs WHERE created>? GROUP BY status", (time.time() - 7 * 86400,))
            add("이번 주 일: " + ", ".join("%s %d" % (x["status"], x["n"]) for x in r))
        except Exception:
            pass
    ps = problems()
    add("")
    add("지금 문제 %d개" % len(ps))
    for p in ps:
        add("- [%s] %s" % (p["kind"], p["say"]))
    try:
        o = oops.listing(15)
        add("")
        add("넘긴 오류 %d번 (자주 난 자리)" % o["total"])
        for s in o["sites"]:
            add("- %s %s %d번 (마지막 %s)" % (s["where"], s["kind"], s["n"], s["last"]))
    except Exception:
        pass
    try:
        p = os.path.join(_data(), "server.log")
        tail = []
        with open(p, "rb") as fh:
            fh.seek(max(0, os.path.getsize(p) - 60000))
            for ln in fh.read().decode("utf-8", "replace").splitlines():
                if "[hub] error" in ln or "넘긴 오류" in ln:
                    ln = re.sub(r"(['\"]).*?\1", "'…'", ln)   # 따옴표 속 글(사용자 글·이름이 섞일 수 있음)은 뺀다(12-17 점검 중간)
                    tail.append(re.sub(r" · \d+번째$", "", ln[:160]).replace("[hub]", "[plop]"))   # diagtag-1211 보내는 글에 옛 꼬리표 이름이 새지 않게(로그 자체는 그대로)
        if tail:
            seen = {}
            for ln in tail:   # 같은 줄은 한 번만, 몇 번인지 함께
                seen[ln] = seen.get(ln, 0) + 1
            add("")
            add("최근 서버 오류 줄")
            for ln, n in list(seen.items())[-15:]:
                add("- " + ln + (" (%d번)" % n if n > 1 else ""))
    except OSError:
        pass
    return scrub("\n".join(lines))


REPO = "tjdejdsla-star/plop"


def send_preview(text, skip=(), repo=None):
    """set2-1211(791) 문제 알리기: 무엇을 보낼지 덩어리로 보여 주고, 사람이 고른 것만 담은 GitHub 새 이슈 주소를 만든다.
    plop 은 아무것도 보내지 않는다(사람이 주소를 열고 눌러야 올라감). 키·집 경로는 report 가 이미 뺌."""
    import urllib.parse
    blocks = [b.strip() for b in re.split(r"\n\s*\n", str(text or "")) if b.strip()]
    skip = set(skip or ())
    parts = [{"id": "p%d" % i, "title": b.splitlines()[0][:40], "text": b, "send": ("p%d" % i) not in skip}
             for i, b in enumerate(blocks)]
    body = "\n\n".join(p["text"] for p in parts if p["send"])
    repo = str(repo or _conf().get("repo") or REPO)
    if not re.match(r"^[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+$", repo):
        repo = REPO
    shown = body if len(body) <= 6000 else body[:6000] + "\n…(길어서 줄였어요)"
    url = "https://github.com/%s/issues/new?%s" % (repo, urllib.parse.urlencode(
        {"title": "문제 알리기 (plop %s)" % plop_version(), "body": "무슨 일이 있었는지:\n\n\n```\n%s\n```" % shown}))
    return {"parts": parts, "text": body, "url": url, "repo": repo,
            "say": "보낼 내용을 확인하고 '보내기'를 누르면 GitHub 새 이슈 화면이 열려요. 거기서 고치고 올리면 돼요."}


# ------------------------------------------------------------------ 붙이기
def install(srv):
    import hooks
    store, Bad = srv.STORE, srv.Bad

    def state(out):
        if isinstance(out, dict):
            out["problems"] = problems()
        return out
    hooks.post(store, "state", state, by="diag")

    def r_get(h, qs):
        refresh(store)
        return {"text": report(srv, store), "problems": problems()}

    def r_check(h, qs):
        refresh(store, force=True)
        store.changed()
        return {"problems": problems()}

    def r_fix(h, qs):
        d = h.body() or {}
        try:
            out = fix(store, str(d.get("id") or ""))
        except KeyError:
            raise Bad(404, "고칠 수 있는 문제가 아니에요.")
        store.changed()
        return out

    def r_send(h, qs):   # set2-1211(791) GET /diag/send?skip=p1,p3
        skip = [x for x in ",".join(qs.get("skip") or []).split(",") if x]
        return send_preview(report(srv, store), skip)

    srv.ROUTES += [(r"/diag", "GET", r_get), (r"/diag/check", "POST", r_check), (r"/diag/fix", "POST", r_fix),
                   (r"/diag/send", "GET", r_send)]

    def loop():
        time.sleep(20)
        while True:
            try:
                before = problems()
                refresh(store)
                if problems() != before:
                    store.changed()
            except Exception as _oops_e:
                oops.note(_oops_e)
            time.sleep(EVERY)
    if os.environ.get("HUB_DIAG_LOOP", "1") != "0":
        threading.Thread(target=loop, daemon=True, name="diag").start()
    return True
