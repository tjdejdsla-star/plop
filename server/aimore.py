# -*- coding: utf-8 -*-
"""AI 더 붙이기 (ai3-1211, 대조 2차 03: 254·256·257·258·251).

이미 있던 것과 합친 모양:
  - 찾기는 detect.find_bin 하나로(흔한 자리·PATH), 붙이기는 이미 있는 ACP 엔진(engines/acp.py)으로 한다.
    새 엔진 종류를 만들지 않는다. 붙이면 설정 engines.<id> = {"type": "acp", "cmd": [...], "label"} 과
    맡을 일(work) 줄 맨 뒤 한 자리. 허락은 ACP 엔진이 Claude 때와 같은 규칙으로 묻는다.
  - 깔기는 하지 않는다(설치는 사용자 허락 뒤): 목록에는 이 Mac 에 이미 깔린 것만 보인다.
  - 붙이기 전에 시험 한 번: ACP initialize 만 보내 답이 오는지 본다(AI 에게 일을 시키지 않아 쓴 양 없음).
  - ACP 를 말하지 않는 도구(Aider 등)는 '깔려 있어요'로 보이기만 한다.
  - 251 보내기 전 막힘: 맡을 AI 가 하나도 바로 쓸 수 없으면 state.compose_block {say, action} — 작성칸 위 한 줄.

API
  GET  /engines/more                  → {"items": [{id, name, state: can|attached|found, say}], "at"}
  POST /engines/more/scan             다시 찾기
  POST /engines/attach {id}           시험 → 붙이기 → {"ok", "item", "say"} (시험이 안 되면 400 과 까닭)
  POST /engines/detach {id}           떼기(설정은 off, 맡을 일 줄에서 뺌)
"""
from __future__ import annotations

import oops  # c1-1210
import copy, json, os, signal, subprocess, threading, time

# acp-cli 레지스트리(2026-11)와 각 도구 문서의 ACP 켜는 법. 깔린 실행 파일로만 띄운다(npx 로 받지 않음).
CATALOG = [
    {"id": "gemini_cli", "name": "Gemini CLI", "bins": ("gemini",), "acp": ["--acp"]},
    {"id": "opencode", "name": "OpenCode", "bins": ("opencode",), "acp": ["acp"]},
    {"id": "copilot", "name": "GitHub Copilot", "bins": ("copilot",), "acp": ["--acp", "--stdio"]},
    {"id": "cursor", "name": "Cursor", "bins": ("cursor-agent",), "acp": ["acp"]},
    {"id": "goose", "name": "goose", "bins": ("goose",), "acp": ["acp"]},
    {"id": "qwen", "name": "Qwen Code", "bins": ("qwen",), "acp": ["--acp"]},
    {"id": "kimi", "name": "Kimi", "bins": ("kimi",), "acp": ["acp"]},
    {"id": "kiro", "name": "Kiro", "bins": ("kiro-cli-chat",), "acp": ["acp"]},
    {"id": "droid", "name": "Droid", "bins": ("droid",), "acp": ["exec", "--output-format", "acp"]},
    {"id": "kilocode", "name": "Kilo Code", "bins": ("kilocode",), "acp": ["acp"]},
    {"id": "qoder", "name": "Qoder", "bins": ("qodercli",), "acp": ["--acp"]},
    {"id": "iflow", "name": "iFlow", "bins": ("iflow",), "acp": ["--experimental-acp"]},
    {"id": "trae", "name": "Trae", "bins": ("traecli",), "acp": ["acp", "serve"]},
    {"id": "openclaw", "name": "OpenClaw", "bins": ("openclaw",), "acp": ["acp"]},
    {"id": "claude_acp", "name": "Claude(ACP 어댑터)", "bins": ("claude-agent-acp", "claude-code-acp"), "acp": []},
    {"id": "codex_acp", "name": "Codex(ACP 어댑터)", "bins": ("codex-acp",), "acp": []},
    # ACP 를 말하지 않는 도구: 깔려 있으면 보이기만
    {"id": "aider", "name": "Aider", "bins": ("aider",)},
    {"id": "cline", "name": "Cline", "bins": ("cline",)},
    {"id": "amp", "name": "Amp", "bins": ("amp",)},
    {"id": "crush", "name": "Crush", "bins": ("crush",)},
    {"id": "auggie", "name": "Auggie", "bins": ("auggie",)},
    {"id": "plandex", "name": "Plandex", "bins": ("plandex",)},
]
BY_ID = {c["id"]: c for c in CATALOG}
_lock = threading.RLock()
_last = {"at": 0.0, "items": []}


def _engines_conf():
    import config
    return copy.deepcopy(config.get().get("engines") or {})


def _find(c):
    import detect
    return detect.find_bin(c["bins"], "HUB_" + c["id"].upper())


def scan(find=None):
    find = find or _find
    engs = _engines_conf()
    items = []
    for c in CATALOG:
        try:
            b = find(c)
        except Exception:
            b = None
        e = engs.get(c["id"]) or {}
        if not b and not e:
            continue
        if e and e.get("type") == "acp" and not e.get("off"):
            st, say = "attached", "붙어 있어요. 맡을 일에 써요."
        elif not b:
            continue
        elif "acp" in c:
            st, say = "can", "깔려 있어요. 붙이면 plop 이 일을 맡길 수 있어요."
        else:
            st, say = "found", "깔려 있어요. 아직 plop 이 직접 일을 맡기지는 못해요."
        items.append({"id": c["id"], "name": c["name"], "state": st, "say": say, "_bin": b})
    with _lock:
        _last.update(at=time.time(), items=items)
    return listing()


def listing():
    with _lock:
        return {"at": _last["at"], "items": [{k: v for k, v in it.items() if not k.startswith("_")} for it in _last["items"]]}


def _item(id_):
    with _lock:
        for it in _last["items"]:
            if it["id"] == id_:
                return it
    return None


def probe(cmd, timeout=20, popen=None):
    """ACP initialize 한 번. 답이 오면 (True, 이름), 아니면 (False, 까닭). 일은 시키지 않는다."""
    try:
        p = (popen or subprocess.Popen)(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                         cwd=os.path.expanduser("~"), start_new_session=True)
    except OSError as e:
        return False, "띄우지 못했어요(%s)" % type(e).__name__
    got = {}

    def read():
        try:
            for line in p.stdout:
                try:
                    m = json.loads(line.decode("utf-8", "replace"))
                except ValueError:
                    continue
                if m.get("id") == 1:
                    got["m"] = m
                    return
        except Exception as _oops_e:
            oops.note(_oops_e)

    t = threading.Thread(target=read, daemon=True)
    t.start()
    try:
        msg = {"jsonrpc": "2.0", "id": 1, "method": "initialize",
               "params": {"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": False, "writeTextFile": False}}}}
        p.stdin.write((json.dumps(msg) + "\n").encode())
        p.stdin.flush()
    except Exception:
        pass
    t.join(timeout)
    try:   # 무리째 끄고 거둔다: 맨 앞만 끄면 CLI 가 띄운 node 등이 남고 좀비가 쌓였다(12-17 점검 중간)
        os.killpg(p.pid, signal.SIGKILL)
    except (OSError, AttributeError):
        try:
            p.kill()
        except Exception as _oops_e:
            oops.note(_oops_e)
    try:
        p.wait(timeout=3)
    except Exception as _oops_e:
        oops.note(_oops_e)
    m = got.get("m")
    if not m:
        return False, "%d초 안에 답이 없었어요" % timeout
    if m.get("error"):
        return False, "거절했어요(%s)" % str((m["error"] or {}).get("message") or "")[:80]
    info = ((m.get("result") or {}).get("agentInfo") or {})
    return True, str(info.get("title") or info.get("name") or "")


def _roles_with(name, add=True):
    import config
    roles = {k: list(v) for k, v in config.get()["roles"].items()}
    work = [x for x in roles.get("work") or [] if config._ref(x)["engine"] != name]
    if add:
        work.append(name)
    roles["work"] = work
    for k in list(roles):
        if k != "work" and not add:
            roles[k] = [x for x in roles[k] if config._ref(x)["engine"] != name] or roles[k]
    return roles


def attach(id_, probe_fn=None):
    import config
    c = BY_ID.get(id_)
    if not c or "acp" not in c:
        raise ValueError("붙일 수 없는 AI 예요.")
    it = _item(id_) or {}
    b = it.get("_bin") or _find(c)
    if not b:
        raise ValueError("이 Mac 에 깔려 있지 않아요.")
    cmd = [b] + list(c["acp"])
    ok, why = (probe_fn or probe)(cmd)
    if not ok:
        raise ValueError("%s 시험에서 %s. 그 AI 에 먼저 로그인했는지 봐 주세요." % (c["name"], why))
    engs = _engines_conf()
    engs[id_] = {"type": "acp", "cmd": cmd, "label": c["name"], "added": time.strftime("%Y-%m-%d")}
    config.save({"engines": engs})
    config.save({"roles": _roles_with(id_, True)})
    scan()
    return {"ok": True, "item": dict((_item(id_) or {}), _bin=None), "say": "%s 를 붙였어요. 맡을 일 맨 뒤에 넣었어요." % c["name"]}


def detach(id_):
    import config
    engs = _engines_conf()
    if id_ not in engs or id_ not in BY_ID:
        raise KeyError(id_)
    engs[id_]["off"] = True
    config.save({"roles": _roles_with(id_, False)})
    config.save({"engines": engs})
    scan()
    return {"ok": True, "id": id_}


# ------------------------------------------------------------ 251 보내기 전 막힘
def compose_block():
    """맡을 일(work)·대화(talk) 줄의 AI 가 하나도 바로 쓸 수 없으면 한 줄과 단추. 쓸 수 있으면 None."""
    try:
        import config, detect, engines
        names = {config._ref(x)["engine"] for r in ("work", "talk") for x in (config.get()["roles"].get(r) or [])}
        if not names:
            return {"say": "맡을 AI 가 정해지지 않았어요", "action": {"do": "settings", "label": "AI 고르기"}}
        tools = {detect._engine_name(t["id"]): t for t in detect._last.get("tools") or []}
        if not tools:
            return None   # 아직 찾기 전: 막지 않는다
        bad = []
        for n in names:
            e = engines.get(n)
            if e is None:
                continue
            t = tools.get(n)
            if t is None or t.get("state") == "ready":   # detect 가 모르는 AI(로컬·ACP·키)는 쓸 수 있다고 본다
                return None
            bad.append(t)
        if not bad:
            return None
        t = sorted(bad, key=lambda x: {"login": 0, "install": 1}.get(x.get("state"), 2))[0]
        if t.get("state") == "login":
            return {"say": "지금 쓸 수 있는 AI 가 없어요 · %s 로그인이 풀렸어요" % t.get("name"),
                    "action": {"do": "login", "id": t["id"], "label": "로그인하기"}}
        return {"say": "지금 쓸 수 있는 AI 가 없어요", "action": {"do": "install", "id": t["id"], "label": "AI 연결하기"}}
    except Exception as _oops_e:
        oops.note(_oops_e)
        return None


def install(srv):
    import hooks
    Bad = srv.Bad

    def state(out):
        b = compose_block()
        if b:
            out["compose_block"] = b
        return out
    hooks.post(srv.STORE, "state", state, by="aimore")

    def r_list(h, qs, *g):
        return listing() if _last["at"] else scan()

    def r_scan(h, qs, *g):
        return scan()

    def r_attach(h, qs, *g):
        try:
            return attach(str((h.body() or {}).get("id") or ""))
        except ValueError as e:
            raise Bad(400, str(e))

    def r_detach(h, qs, *g):
        try:
            return detach(str((h.body() or {}).get("id") or ""))
        except KeyError:
            raise Bad(404, "붙어 있지 않아요.")

    srv.ROUTES += [(r"/engines/more", "GET", r_list), (r"/engines/more/scan", "POST", r_scan),
                   (r"/engines/attach", "POST", r_attach), (r"/engines/detach", "POST", r_detach)]

    def later():
        time.sleep(40)
        try:
            scan()
        except Exception as _oops_e:
            oops.note(_oops_e)
    threading.Thread(target=later, daemon=True, name="aimore").start()
    return True
