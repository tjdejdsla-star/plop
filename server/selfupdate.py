# -*- coding: utf-8 -*-
"""plop 새 판 받기 (대조 937, 12-11): 새 판을 확인해 묻고, 받아 바꾼 뒤 스스로 다시 켜기(되돌리기 포함).

- 받은 판(dmg 로 깐 plop)만 한다: app/release.json {"repo": "주인/plop", "version", "team"} 이 있을 때.
  원본 폴더에서 바로 도는 plop(개발 판)은 확인만 하지 않고 '개발 판' 이라고만 알린다(덮어쓰면 안 되니).
- 하루 한 번 GitHub 최신 릴리스(api.github.com/repos/<repo>/releases/latest)를 본다. HUB_UPDATE_NET=0 이면 안 봄.
- 새 판이 있으면 state.problems 에 update 한 줄(진단 diag 와 같은 자리, action do "plop_update").
- 받기: plop-<판>.dmg 를 내려받아 sha256(릴리스 digest)·Apple 공증(spctl)·같은 팀 서명을 확인하고,
  지금 코드를 data/updates/app-<판>.tgz 로 남긴 뒤, 떨어진 스크립트가 dmg 의 설치하기를 돌린다(그 사이 plop 은 꺼졌다 켜짐).
  설치하기가 자료 통째 백업도 하나 남긴다. 실패하면 남긴 코드로 되돌리고 다시 켠다.
- 되돌리기: POST /update/undo → 바로 앞 판 코드로.

GET  /update            → {current, latest?, can, say, notes?, busy, undo?}
POST /update/check      → 같은 꼴(바로 다시 봄)
POST /update/apply      → {ok, started}
POST /update/undo       → {ok, started, to}
GET/POST /update/settings {check, auto: night|ask, channel: stable|beta, delay_days} (upd2-1211, 790)
  - check false: 하루 한 번 확인을 쉼(설정에서 '확인'을 누르면 봄)
  - auto night(기본): 받은 판이면 새 판이 나온 지 delay_days(기본 2)일 지난 뒤 새벽 2~5시, 도는 일이 없을 때 저절로 올림.
    한 판에 한 번만 해 봄(실패하면 문제 줄로 남고 사람이 누를 때까지 기다림). ask: 묻기만.
  - channel beta: 미리 보기 판(prerelease)도 받음. 지금 판이 미리 보기면 stable 이어도 다음 미리 보기를 알림
"""
from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import threading
import time
import urllib.request

import oops

HERE = os.path.dirname(os.path.abspath(__file__))
DAY = 86400
LABEL = os.environ.get("PLOP_LABEL") or "app.plop.server"
_S = {"store": None, "busy": None}


def _data():
    return os.environ.get("HUB_DATA") or os.path.join(HERE, "data")


def _dir():
    d = os.path.join(_data(), "updates")
    os.makedirs(d, exist_ok=True)
    return d


def release():
    try:
        with open(os.path.join(HERE, "release.json"), encoding="utf-8") as f:
            v = json.load(f)
        return v if isinstance(v, dict) else {}
    except (OSError, ValueError):
        return {}


def current():
    try:
        with open(os.path.join(HERE, "server.py"), encoding="utf-8") as f:
            for ln in f:
                m = re.match(r'^VERSION\s*=\s*"([^"]+)"', ln)
                if m:
                    base = m.group(1)
                    installed = release().get("version")
                    if isinstance(installed, str) and re.fullmatch(re.escape(base) + r"-preview\.\d+", installed):
                        return installed
                    return base
    except OSError:
        pass
    return "0"


def _v(s):
    """견줄 판 번호. 미리 보기(1.17.0-preview.10)는 같은 번호의 정식 판(1.17.0)보다 앞이다."""
    s = str(s or "").strip().lstrip("v")
    m = re.fullmatch(r"([\d.]+)-(?:preview|beta|rc)(?:\.?(\d+))?", s)
    base = tuple(int(x) for x in re.findall(r"\d+", m.group(1) if m else s)[:3])
    return (base + (0, 0, 0))[:3] + ((0, int(m.group(2) or 0)) if m else (1, 0))


def _installer(row):
    assets = row.get("assets")
    if not isinstance(assets, list):
        return None
    want = "plop-%s.dmg" % str(row.get("tag_name") or "").removeprefix("v")
    return next((a for a in assets if isinstance(a, dict) and a.get("name") == want
                 and a.get("browser_download_url") and a.get("state", "uploaded") == "uploaded"), None)


def _mac_release(rows):
    """Pick the highest published build with a Mac installer, independent of feed order."""
    choices = []
    for row in rows:
        if not isinstance(row, dict) or row.get("draft"):
            continue
        tag = str(row.get("tag_name") or "").removeprefix("v")
        if not re.fullmatch(r"\d{1,9}\.\d{1,9}\.\d{1,9}(?:-(?:preview|alpha|beta|rc)(?:\.\d{1,9})?)?", tag):
            continue
        if _installer(row):
            choices.append(row)
    return max(choices, key=lambda row: _v(row["tag_name"]), default={})


def _get_json(url):
    req = urllib.request.Request(url, headers={"Accept": "application/vnd.github+json", "User-Agent": "plop"})
    with urllib.request.urlopen(req, timeout=20) as r:
        return json.load(r)


def check(store=None, force=False, fetch=None):
    """최신 릴리스를 보고 kv selfupdate:last 에 남긴다. 돌려주는 것은 status()."""
    store = store or _S["store"]
    rel = release()
    repo = rel.get("repo")
    if not repo or not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", repo):
        return status(store)
    last = (store.get("selfupdate:last") if store else None) or {}
    if not force and time.time() - float(last.get("at") or 0) < DAY:
        return status(store)
    if fetch is None and os.environ.get("HUB_UPDATE_NET") == "0":
        return status(store)
    if not force and not prefs(store)["check"]:   # upd2-1211(790) 확인 쉼
        return status(store)
    try:
        # 미리 보기 판을 깐 사람에게는 채널과 상관없이 다음 미리 보기도 알린다: 정식 판이 아직 없으면 releases/latest 는 404 라
        # 새 판을 영영 모르던 것(firstuse-1222). 목록은 만든 차례가 아닐 때가 있어 판 번호가 가장 높은 것을 고른다.
        if prefs(store)["channel"] == "beta" or "-preview." in current():
            lst = (fetch or _get_json)("https://api.github.com/repos/%s/releases?per_page=30" % repo) or []
            d = _mac_release(lst)
        else:
            d = (fetch or _get_json)("https://api.github.com/repos/%s/releases/latest" % repo)
        tag = str(d.get("tag_name") or "").lstrip("v")
        a = _installer(d)
        rec = {"at": time.time(), "latest": tag, "notes": str(d.get("body") or "")[:1200],
               "url": (a or {}).get("browser_download_url"), "digest": str((a or {}).get("digest") or ""),
               "published": str(d.get("published_at") or ""), "pre": bool(d.get("prerelease"))}
    except Exception as e:
        rec = dict(last, at=time.time(), error=type(e).__name__)
    if store:
        store.set("selfupdate:last", rec)
    return status(store)


def status(store=None):
    store = store or _S["store"]
    cur = current()
    rel = release()
    out = {"current": cur, "can": False, "busy": _S["busy"]}
    undo = _backups()
    if undo:
        out["undo"] = undo[0]["ver"]
    out["prefs"] = prefs(store)   # upd2-1211
    if not rel.get("repo"):
        out["say"] = "원본에서 바로 도는 plop 이라 새 판 받기는 꺼져 있어요"
        return out
    last = (store.get("selfupdate:last") if store else None) or {}
    lat = last.get("latest")
    if lat:
        out["latest"] = lat
    if lat and _v(lat) > _v(cur) and last.get("url"):
        out.update(can=True, say="plop 새 판이 있어요", notes=last.get("notes") or "")
        plan = auto_plan(store, last)
        if plan:
            out["auto"] = plan
    elif last.get("error") and not lat:
        out["say"] = "새 판을 확인하지 못했어요"
    else:
        out["say"] = "지금이 새 판이에요"
    return out


def problem(store=None):
    """진단(diag)의 문제 줄 하나: 새 판이 있을 때만."""
    st = status(store)
    if not st.get("can"):
        return None
    p = {"id": "update:plop", "kind": "update", "name": "plop", "say": "plop 새 판이 있어요",
         "detail": "%s → %s" % (st["current"], st["latest"]), "action": {"do": "plop_update", "label": "업데이트"}}
    if _S["busy"]:
        p["busy"] = True
        p.pop("action")
    return p


def _backups():
    out = []
    try:
        for f in os.listdir(_dir()):
            m = re.fullmatch(r"app-(.+)\.tgz", f)
            if m:
                p = os.path.join(_dir(), f)
                out.append({"ver": m.group(1), "path": p, "at": os.path.getmtime(p)})
    except OSError:
        pass
    return sorted(out, key=lambda x: -x["at"])


def _sha256(p):
    h = hashlib.sha256()
    with open(p, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def _team(path):
    r = subprocess.run(["/usr/bin/codesign", "-dv", path], capture_output=True, text=True)
    m = re.search(r"TeamIdentifier=(\w+)", r.stderr or "")
    return m.group(1) if m else ""


def verify(dmg, digest="", team="", run=None):
    """받은 dmg 를 믿어도 되는지. (True, '') 또는 (False, 까닭).
    확인 값(digest)·서명 팀(team)이 없으면 받지 않는다: 아무 공증 dmg 나 받던 것(12-17 점검 중간)."""
    if not digest.startswith("sha256:"):
        return False, "릴리스에 파일 확인 값이 없어요"
    if not team:
        return False, "확인할 서명 팀이 정해져 있지 않아요"
    if _sha256(dmg) != digest.split(":", 1)[1]:
        return False, "받은 파일이 릴리스와 달라요"
    r = (run or subprocess.run)(["/usr/sbin/spctl", "-a", "-t", "open", "--context", "context:primary-signature", "-v", dmg],
                               capture_output=True, text=True)
    if r.returncode != 0:
        return False, "Apple 공증을 확인하지 못했어요"
    if team and _team(dmg) != team:
        return False, "서명한 팀이 지금 plop 과 달라요"
    return True, ""


def _keep(n=2):
    for b in _backups()[n:]:
        try:
            os.remove(b["path"])
        except OSError:
            pass


def _script(body):
    p = os.path.join(_dir(), "run.sh")
    with open(p, "w", encoding="utf-8") as f:
        f.write("#!/bin/bash\n# plop 새 판 받기·되돌리기 (selfupdate.py 가 만듦)\nset -u\n" + body)
    os.chmod(p, 0o700)
    return p


def _restart_line():
    return '/bin/launchctl kickstart -k "gui/$(id -u)/%s" >/dev/null 2>&1 || true\n' % LABEL


def _detach(script, popen=None):
    log = open(os.path.join(_dir(), "run.log"), "a")
    (popen or subprocess.Popen)(["/bin/bash", script], stdin=subprocess.DEVNULL, stdout=log, stderr=log, start_new_session=True)


# ------------------------------------------------------------ upd2-1211(790) 확인·저절로·채널·며칠 뒤
PREFS_KEY = "selfupdate:prefs"
NIGHT = (2, 5)   # 새벽 2시 ~ 5시 전


def prefs(store=None):
    store = store or _S["store"]
    v = (store.get(PREFS_KEY) if store else None) or {}
    try:
        delay = max(0, min(30, int(v.get("delay_days", 2))))
    except (TypeError, ValueError):
        delay = 2
    return {"check": v.get("check", True) is not False, "auto": "ask" if v.get("auto") == "ask" else "night",
            "channel": "beta" if v.get("channel") == "beta" else "stable", "delay_days": delay}


def set_prefs(store, d):
    cur = prefs(store)
    if "check" in d:
        if not isinstance(d["check"], bool):
            raise ValueError("check 는 true·false 예요")
        cur["check"] = d["check"]
    if "auto" in d:
        if d["auto"] not in ("night", "ask"):
            raise ValueError("auto 는 night·ask 예요")
        cur["auto"] = d["auto"]
    if "channel" in d:
        if d["channel"] not in ("stable", "beta"):
            raise ValueError("channel 은 stable·beta 예요")
        if d["channel"] != cur["channel"]:
            store.set("selfupdate:last", None)   # 채널을 바꾸면 다시 봄
        cur["channel"] = d["channel"]
    if "delay_days" in d:
        try:
            cur["delay_days"] = max(0, min(30, int(d["delay_days"])))
        except (TypeError, ValueError):
            raise ValueError("delay_days 는 0~30 이에요")
    store.set(PREFS_KEY, cur)
    return cur


def _published(last):
    import calendar
    try:
        return calendar.timegm(time.strptime(str(last.get("published") or "")[:19], "%Y-%m-%dT%H:%M:%S"))
    except ValueError:
        return 0.0


def _busy_jobs(store):
    try:
        r = store.q("SELECT COUNT(*) n FROM jobs WHERE status IN ('running','planning','queued')")
        return int(r[0]["n"] if r else 0)
    except Exception:
        return 0


def auto_plan(store, last, now=None):
    """저절로 올리기 계획 한 줄(없으면 None)."""
    pf = prefs(store)
    if pf["auto"] != "night" or not release().get("repo"):
        return None
    if (store.get("selfupdate:auto_tried") if store else None) == last.get("latest"):
        return None
    now = now or time.time()
    ready = (_published(last) or now) + pf["delay_days"] * DAY
    if ready <= now:
        return "오늘 밤 새벽에 저절로 올려요"
    days = int((ready - now) // DAY) + 1
    return "%d일 뒤 밤에 저절로 올려요" % days


def auto_tick(store=None, now=None, apply_fn=None):
    """한 시간마다: 저절로 올릴 때면 apply. 올렸으면 판 이름, 아니면 None."""
    store = store or _S["store"]
    now = now or time.time()
    if prefs(store)["auto"] != "night" or _S["busy"]:
        return None
    st = status(store)
    if not st.get("can"):
        return None
    last = store.get("selfupdate:last") or {}
    ver = st["latest"]
    if store.get("selfupdate:auto_tried") == ver:
        return None
    if (_published(last) or now) + prefs(store)["delay_days"] * DAY > now:
        return None
    hour = time.localtime(now).tm_hour
    if not (NIGHT[0] <= hour < NIGHT[1]) or _busy_jobs(store):
        return None
    store.set("selfupdate:auto_tried", ver)
    (apply_fn or apply)(store)
    return ver


def apply(store=None, fetch_file=None, run=None, popen=None):
    """사람이 '업데이트'를 눌렀을 때, 또는 저절로 올리기(upd2-1211, auto night)."""
    store = store or _S["store"]
    st = status(store)
    if not st.get("can"):
        raise ValueError(st.get("say") or "받을 새 판이 없어요")
    if _S["busy"]:
        raise ValueError("이미 받는 중이에요")
    last = store.get("selfupdate:last") or {}
    ver = st["latest"]
    _S["busy"] = "받는 중"

    def go():
        try:
            dmg = os.path.join(_dir(), "plop-%s.dmg" % ver)
            (fetch_file or urllib.request.urlretrieve)(last["url"], dmg)
            ok, why = verify(dmg, last.get("digest") or "", release().get("team") or "", run=run)
            if not ok:
                os.remove(dmg)
                raise RuntimeError(why)
            cur = current()
            tgz = os.path.join(_dir(), "app-%s.tgz" % cur)
            subprocess.run(["/usr/bin/tar", "czf", tgz, "--exclude", "data", "--exclude", "__pycache__",
                            "-C", os.path.dirname(HERE), os.path.basename(HERE)], check=True)
            _keep()
            q = lambda s: "'" + str(s).replace("'", "'\\''") + "'"
            body = ("M=$(/usr/bin/mktemp -d)\n"
                    "if /usr/bin/hdiutil attach -nobrowse -readonly -mountpoint \"$M\" %s; then\n"
                    "  PLOP_NO_OPEN=1 /bin/bash \"$M/plop 설치.app/Contents/Resources/install.command\"; RC=$?\n"
                    "  /usr/bin/hdiutil detach \"$M\" >/dev/null 2>&1\n"
                    "else RC=1; fi\n"
                    "if [ $RC -ne 0 ]; then\n"
                    "  echo '새 판 넣기 실패, 앞 판으로 되돌려요'\n"
                    "  /usr/bin/tar xzf %s -C %s\n"
                    "  %s"
                    "fi\n") % (q(dmg), q(tgz), q(os.path.dirname(HERE)), _restart_line())
            _S["busy"] = "바꾸는 중"
            if store:
                store.changed()
            _detach(_script(body), popen)
        except Exception as e:
            oops.note(e)
            _S["busy"] = None
            if store:
                store.set("selfupdate:fail", {"at": time.time(), "why": str(e)[:200]})
                store.changed()

    threading.Thread(target=go, daemon=True).start()
    return {"ok": True, "started": "update", "to": ver}


def undo(store=None, popen=None):
    b = _backups()
    if not b:
        raise ValueError("되돌릴 앞 판이 없어요")
    q = lambda s: "'" + str(s).replace("'", "'\\''") + "'"
    # 새 판과 함께 바뀐 Mac 앱도 앞 판으로(firstuse-1222). 앞 판 코드에는 이 도구가 없을 수 있어 서버보다 먼저 한다
    body = "/usr/bin/python3 %s --restore --keep %s --since %d || true\n" % (
        q(os.path.join(HERE, "tools", "install", "mac_app.py")), q(_dir()), int(b[0]["at"]))
    body += "/usr/bin/tar xzf %s -C %s\n%s" % (q(b[0]["path"]), q(os.path.dirname(HERE)), _restart_line())
    _detach(_script(body), popen)
    return {"ok": True, "started": "undo", "to": b[0]["ver"]}


def install(srv):
    Bad = srv.Bad
    _S["store"] = srv.STORE
    store = srv.STORE

    def r_get(h, qs):
        return status(store)

    def r_check(h, qs):
        h.body()
        return check(store, force=True)

    def r_apply(h, qs):
        h.body()
        try:
            return apply(store)
        except ValueError as e:
            raise Bad(409, str(e))

    def r_undo(h, qs):
        h.body()
        try:
            return undo(store)
        except ValueError as e:
            raise Bad(409, str(e))

    def r_prefs(h, qs):   # upd2-1211(790)
        if getattr(h, "command", "GET") == "POST":
            try:
                set_prefs(store, h.body() or {})
            except ValueError as e:
                raise Bad(400, str(e))
        return dict(status(store), prefs=prefs(store))

    srv.ROUTES += [(r"/update/settings", "GET", r_prefs), (r"/update/settings", "POST", r_prefs)]
    srv.ROUTES += [(r"/update", "GET", r_get), (r"/update/check", "POST", r_check),
                   (r"/update/apply", "POST", r_apply), (r"/update/undo", "POST", r_undo)]
    if os.environ.get("HUB_UPDATE_LOOP") != "0" and release().get("repo"):
        def loop():
            while True:
                try:
                    check(store)
                    auto_tick(store)   # upd2-1211
                except Exception as _oops_e:
                    oops.note(_oops_e)
                time.sleep(3600)
        threading.Thread(target=loop, daemon=True, name="selfupdate").start()
    return True
