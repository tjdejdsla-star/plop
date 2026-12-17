# -*- coding: utf-8 -*-
"""조작판: 설정에 적어 둔 프로그램(로컬 모델 서버, Claude 원격 제어, 다른 서비스)을 보고, 켜고, 끈다.

설정 보기 (data/config.json 의 "controls"):
  {"id": "lmstudio", "label": "LM Studio",
   "check": {"http": "http://127.0.0.1:1234/v1/models"},
   "actions": {"start": {"label": "켜기", "steps": [["~/.lmstudio/bin/lms", "server", "start"]]},
               "stop":  {"label": "끄기", "steps": [["~/.lmstudio/bin/lms", "server", "stop"]], "confirm": true}}}

check 는 하나만:  {"http": 주소} 200 이면 켜짐 / {"port": 번호} 열려 있으면 켜짐 /
                  {"process": "명령줄에 든 글"} 그런 프로세스가 있으면 켜짐 / {"command": [..]} 끝난 코드 0 이면 켜짐
actions 의 steps 는 차례로 실행하는 명령(셸을 거치지 않음). "detach": true 면 띄워 놓고 기다리지 않는다(계속 도는 프로그램).
무엇을 실행할지는 이 Mac 의 설정 파일만 정한다. 화면이나 바깥에서는 이름(id, action)만 고를 수 있다.
"""
from __future__ import annotations
import oops  # c1-1210
import json, os, re, socket, subprocess, threading, time, urllib.request

import config

DATA = config.DATA
_state = {}   # id → {"busy": action, "last": {"at", "ok", "text", "action"}}
_lock = threading.Lock()
_cache = {}   # id → (시각, 상태)


def _items():
    out = []
    for c in config.get().get("controls") or []:
        if isinstance(c, dict) and re.match(r"^[A-Za-z0-9_-]{1,40}$", str(c.get("id") or "")):
            out.append(c)
    return out


def _find(cid):
    for c in _items():
        if c["id"] == cid:
            return c
    return None


def _argv(step):
    return [os.path.expanduser(str(a)) for a in step]


def _plain(text):
    """터미널 꾸밈 글자와 진행 표시 줄을 걷어 낸다."""
    text = re.sub(r"\x1b\[[0-9;?]*[A-Za-z]", "", text)
    return "\n".join(l.split("\r")[-1].strip() for l in text.splitlines() if l.strip()).strip()


def check(c):
    """"on" | "off" | "unknown" """
    ck = c.get("check") or {}
    try:
        if ck.get("http"):
            try:
                with urllib.request.urlopen(str(ck["http"]), timeout=2.5) as r:
                    return "on" if r.status == 200 else "off"
            except Exception:
                return "off"
        if ck.get("port"):
            s = socket.socket()
            s.settimeout(1.5)
            try:
                s.connect((str(ck.get("host") or "127.0.0.1"), int(ck["port"])))
                return "on"
            except OSError:
                return "off"
            finally:
                s.close()
        if ck.get("process"):
            out = subprocess.run(["ps", "-axo", "pid=,command="], stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=10).stdout.decode("utf-8", "replace")
            me = str(os.getpid())
            return "on" if any(str(ck["process"]) in l and l.split(None, 1)[0] != me for l in out.splitlines()) else "off"
        if ck.get("command"):
            p = subprocess.run(_argv(ck["command"]), stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=15)
            return "on" if p.returncode == 0 else "off"
    except Exception as _oops_e:
        oops.note(_oops_e)
    return "unknown"


def _status(c, fresh=False):
    hit = _cache.get(c["id"])
    if hit and not fresh and time.time() - hit[0] < 10:
        return hit[1]
    st = check(c)
    _cache[c["id"]] = (time.time(), st)
    return st


def listing(fresh=False):
    out = []
    for c in _items():
        s = _state.get(c["id"]) or {}
        d = {"id": c["id"], "label": str(c.get("label") or c["id"]), "state": _status(c, fresh),
             "actions": [{"id": k, "label": str(v.get("label") or k), "confirm": bool(v.get("confirm"))}
                         for k, v in (c.get("actions") or {}).items() if isinstance(v, dict)]}
        if c.get("note"):
            d["note"] = str(c["note"])
        if s.get("busy"):
            d["busy"] = s["busy"]
        if s.get("last"):
            d["last"] = s["last"]
        w = _watch.get(c["id"])
        if w is not None:
            d["watch"] = True
            if w.get("down"):
                d["down_since"] = time.strftime("%H:%M", time.localtime(w["down"]))
        out.append(d)
    return out


# ---- 꺼지면 알림 (plopfix-151). 사용자가 고른 것만 1분마다 보고, 두 번 잇달아 꺼져 있으면 한 번 알린다. 아무것도 켜거나 끄지 않는다.
_watch = {}   # id → {"miss": 잇달아 꺼진 수, "down": 꺼진 것을 처음 본 시각(알린 뒤) 또는 0}


def watch_load(ids):
    for i in ids or []:
        _watch.setdefault(str(i), {"miss": 0, "down": 0})


def watch_set(cid, on):
    """감시를 켜거나 끈다. 지금 감시 중인 id 목록을 돌려준다(저장용). 없는 id 면 None."""
    if not _find(cid):
        return None
    if on:
        _watch.setdefault(cid, {"miss": 0, "down": 0})
    else:
        _watch.pop(cid, None)
    return sorted(_watch)


def watch_tick(alert):
    """한 번 둘러본다. 바뀐 것이 있으면 alert(kind, text, level=, nid=, open=) 를 부르고 True.
    플롭-246: 꺼짐과 다시 켜짐은 같은 알림 이름(nid)을 써서, 다시 켜지면 앞의 '꺼졌어요' 알림을 소리 없이 바꿔 쓴다."""
    moved = False
    for cid, w in list(_watch.items()):
        c = _find(cid)
        if not c:
            continue
        st = _status(c, fresh=True)
        s = _state.get(cid) or {}
        last = s.get("last") or {}
        # 플롭에서 직접 끈 것(끄는 중이거나 마지막으로 성공한 동작이 '꺼짐'을 기대하는 것)은 장애가 아니다
        mine = s.get("busy") or (last.get("ok") and ((c.get("actions") or {}).get(last.get("action")) or {}).get("expect") == "off")
        name = str(c.get("label") or cid)
        if st == "off" and not mine:
            w["miss"] += 1
            if w["miss"] == 2 and not w["down"]:
                w["down"] = time.time() - 60
                alert("alert", "%s · 꺼졌어요 (%s쯤부터). plop 설정의 '켜고 끄기'에서 다시 켤 수 있어요." % (name, time.strftime("%H:%M", time.localtime(w["down"]))),
                      level=3, nid="srv-%s" % cid, open="set")
                moved = True
        elif st == "on":
            if w["down"]:
                alert("info", "%s · 다시 켜졌어요 (꺼져 있던 시간 약 %d분)." % (name, max(1, round((time.time() - w["down"]) / 60))),
                      level=5, nid="srv-%s" % cid, open="set")
                moved = True
            w.update(miss=0, down=0)
    return moved


def run(cid, action, done=None):
    """동작을 뒤에서 실행한다. 바로 (True, "") 또는 (False, 이유). 끝나면 done() 을 부른다."""
    c = _find(cid)
    act = ((c or {}).get("actions") or {}).get(action)
    if not c or not isinstance(act, dict):
        return False, "그런 동작은 없어요."
    with _lock:
        s = _state.setdefault(cid, {})
        if s.get("busy"):
            return False, "지금 다른 동작을 하는 중이에요."
        s["busy"] = action

    def work():
        ok, text = True, ""
        try:
            for step in act.get("steps") or []:
                optional = False
                if isinstance(step, dict):  # {"run": [...], "unless": {확인}, "optional": true}
                    if step.get("unless") and check({"check": step["unless"]}) == "on":
                        continue            # 이미 되어 있으면 건너뛴다 (예: 모델이 벌써 올라와 있음)
                    optional = bool(step.get("optional"))
                    step = step.get("run") or []
                argv = _argv(step)
                if act.get("detach"):
                    os.makedirs(os.path.join(DATA, "run"), exist_ok=True)
                    log = open(os.path.join(DATA, "run", "control-%s.log" % cid), "ab")
                    subprocess.Popen(argv, cwd=os.path.expanduser(str(act.get("cwd") or "~")), stdin=subprocess.DEVNULL,
                                     stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
                    continue
                p = subprocess.run(argv, cwd=os.path.expanduser(str(act.get("cwd") or "~")), stdin=subprocess.DEVNULL,
                                   stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=int(act.get("timeout", 300)))
                text = _plain(p.stdout.decode("utf-8", "replace"))[-300:]
                if p.returncode != 0 and not optional:
                    ok = False
                    break
            # 켜지거나 꺼질 때까지 잠깐 지켜본다
            want = act.get("expect")  # "on" | "off"
            if ok and want in ("on", "off"):
                end = time.time() + int(act.get("wait", 30))
                while time.time() < end and check(c) != want:
                    time.sleep(2)
                ok = check(c) == want
                if not ok and not text:
                    text = "명령은 실행했지만 아직 상태가 바뀌지 않았어요."
        except subprocess.TimeoutExpired:
            ok, text = False, "너무 오래 걸려 멈췄어요."
        except OSError as e:
            ok, text = False, "실행하지 못했어요: %s" % str(e)[:160]
        except Exception as e:   # 설정 값이 틀려도(timeout 이 글자 등) 스레드가 죽어 '바쁨'이 영영 남지 않게(12-17 점검 중간)
            oops.note(e)
            ok, text = False, "설정을 읽지 못해 멈췄어요(%s)." % type(e).__name__
        with _lock:
            _state[cid] = {"last": {"at": time.strftime("%Y-%m-%d %H:%M"), "ok": ok, "text": text, "action": action}}
        _cache.pop(cid, None)
        if done:
            try:
                done(cid, action, ok, text)
            except Exception as _oops_e:
                oops.note(_oops_e)
    threading.Thread(target=work, daemon=True).start()
    return True, ""


def llm_now(stale_after=3600):
    """지금 로컬 모델이 하는 일. 다른 프로그램들이 ~/.llm-status/*.json 에 적어 두는 약속을 읽는다."""
    folder = os.path.expanduser(str(config.get().get("llm_status_dir") or "~/.llm-status"))
    out, now = [], time.time()
    try:
        names = sorted(os.listdir(folder))
    except OSError:
        return out
    for name in names:
        if not name.endswith(".json") or name.startswith("."):
            continue
        try:
            with open(os.path.join(folder, name), encoding="utf-8") as f:
                row = json.load(f)
        except (OSError, ValueError):
            continue
        try:   # 다른 프로그램이 쓴 파일이라 꼴을 믿지 않는다(12-17 점검 중간)
            if not isinstance(row, dict) or now - float(row.get("updated", row.get("started", now))) > stale_after:
                continue
            started = float(row.get("started", now))
        except (TypeError, ValueError):
            continue
        if "pid" in row:
            try:
                os.kill(int(row["pid"]), 0)
            except (ProcessLookupError, ValueError, TypeError):
                continue
            except PermissionError:
                pass
        d = {k: row[k] for k in ("app", "kind", "task", "detail", "done", "total") if k in row}
        d["since"] = int(now - started)
        out.append(d)
    return out
