# -*- coding: utf-8 -*-
"""ACP(Agent Client Protocol)로 말하는 엔진. 표준 입출력으로 JSON-RPC 를 주고받는다.

설정 보기:  "gemini": {"type": "acp", "cmd": ["agy", "acp"], "label": "Gemini"}
ACP 를 아는 프로그램이면 무엇이든 붙는다(Antigravity `agy acp`, Gemini CLI, Codex·Claude 의 ACP 어댑터 등).

이 길의 좋은 점은 허락이다. 에이전트가 명령 실행이나 파일 고치기를 하려 할 때 `session/request_permission` 으로 묻고,
플롭이 Claude Code 때와 같은 규칙으로 답한다.
  - 읽기: 작업 폴더 안은 그대로, 비밀 파일은 거절, 밖은 카드
  - 쓰기: 작업실 안은 그대로, 금지 폴더는 거절, 그 밖은 카드
  - 명령: deny_commands 는 거절, 읽기만 하는 명령은 그대로(autoallow), 나머지는 카드
plan/talk 역할에서는 읽기 말고는 모두 거절한다.

실측(agy 1.5.17 acp): initialize(protocolVersion 1) → session/new {cwd, mcpServers} → session/prompt {sessionId, prompt:[{type:text}]}
알림 session/update 의 sessionUpdate: agent_message_chunk, agent_thought_chunk, tool_call, tool_call_update, usage_update ...
"""
from __future__ import annotations
import oops  # c1-1210
import json, os, re, shutil, signal, subprocess, threading, time

from .base import Engine, Run, classify, empty_usage, settle
from .cli import find_bin, guard_orphans
from .toolbox import Toolbox

READ_KINDS = ("read", "search", "think", "fetch")
WRITE_KINDS = ("edit", "delete", "move")
# 플롭-363: agy 는 허락을 거절당하면 AI 에게 알리지도 않고 그 자리에서 차례를 말없이 끝낸다(end_turn). 같은 대화에서 까닭을 알려 주면 이어서 한다.
DENIED_MAX = 5
DENIED = ("방금 하려던 동작은 plop 이 허락하지 않았다. 까닭: %s\n같은 동작을 다른 방법으로 돌려 하지 말고, 그 동작 없이 할 수 있는 데까지 "
          "맡은 일을 이어서 끝까지 해라. 그래서 못 한 것은 끝맺는 말의 '못 한 것'에 적는다.")
PATH_KEYS = ("Path", "file_path", "path", "filePath", "AbsolutePath", "TargetFile", "target_file", "absolute_path", "DirectoryPath", "SearchPath")
CMD_KEYS = ("CommandLine", "command", "cmd", "commandLine")


def _first(d, keys):
    for k in keys:
        v = (d or {}).get(k)
        if isinstance(v, str) and v.strip():
            return v.strip()
        if isinstance(v, list) and v and all(isinstance(x, str) for x in v):
            return " ".join(v)
    return None


def _tool_path(tc):
    p = _first(tc.get("rawInput") if isinstance(tc.get("rawInput"), dict) else {}, PATH_KEYS)
    if p:
        return p
    for loc in tc.get("locations") or []:
        if isinstance(loc, dict) and loc.get("path"):
            return str(loc["path"])
    for c in tc.get("content") or []:
        if isinstance(c, dict) and c.get("path"):
            return str(c["path"])
    return None


def _out_text(v):
    if isinstance(v, str):
        return v
    if v is None:
        return ""
    try:
        return json.dumps(v, ensure_ascii=False)[:4000]
    except (TypeError, ValueError):
        return str(v)[:4000]


class AcpRun(Run):
    def __init__(self, engine, req, cmd, env=None):
        self.engine, self.req, self.cmd, self.env = engine, req, cmd, env
        try:   # vault-1210 키 보관소: 빌려줄 키가 있으면 그 일 전용 가짜 표(PLOP_VAULT_URL·PLOP_VAULT_TICKET)
            import keylend
            extra = keylend.env_for(req)
            if extra:
                self.env = dict(self.env if self.env is not None else os.environ, **extra)
        except Exception as _oops_e:
            oops.note(_oops_e)
        try:   # proj2-1211(219) 그 일 프로젝트의 환경 값(비밀 아닌 것)
            import projhome
            extra = projhome.env_for(req)
            if extra:
                self.env = dict(self.env if self.env is not None else os.environ, **extra)
        except Exception as _oops_e:
            oops.note(_oops_e)
        self.p = None
        self.killed = False
        self.sid = None
        self._wlock = threading.Lock()
        self._next = 0
        self._nos = []          # 거절한 까닭들 (에이전트가 그 뒤로 말을 하면 비운다)
        self.box = Toolbox(req.cwd or os.getcwd(), "full" if req.tools == "full" else "read", req.hub_url, req.job_id)

    # ---- 보내기
    def _send(self, obj):
        p = self.p
        if not p or p.poll() is not None:
            return
        data = (json.dumps(obj, ensure_ascii=False) + "\n").encode("utf-8")
        with self._wlock:
            try:
                p.stdin.write(data)
                p.stdin.flush()
            except (OSError, ValueError):
                pass

    def _call(self, method, params):
        self._next += 1
        self._send({"jsonrpc": "2.0", "id": self._next, "method": method, "params": params})
        return self._next

    def kill(self):
        self.killed = True
        p = self.p
        if p and p.poll() is None:
            if self.sid:
                self._send({"jsonrpc": "2.0", "method": "session/cancel", "params": {"sessionId": self.sid}})
            try:
                os.killpg(os.getpgid(p.pid), signal.SIGTERM)
            except Exception:
                try:
                    p.terminate()
                except Exception as _oops_e:
                    oops.note(_oops_e)
        elif p:   # 1.16.5 본체는 끝났는데 딸린 프로그램이 통로를 쥐고 있을 수 있다: 무리째 끈다
            try:
                os.killpg(p.pid, signal.SIGTERM)
            except Exception as _oops_e:
                oops.note(_oops_e)

    # ---- 허락
    def _decide(self, tc):
        """(허락인가, 거절이면 에이전트에게 줄 까닭)"""
        kind = str(tc.get("kind") or "other")
        raw = tc.get("rawInput") if isinstance(tc.get("rawInput"), dict) else {}
        title = str(tc.get("title") or tc.get("name") or kind)
        path = _tool_path(tc)
        if path:
            path = self.box._path(path)
        cmd = _first(raw, CMD_KEYS)
        if cmd and kind in READ_KINDS:
            return False, "명령과 읽기 요청이 섞여 있어요."
        if kind in READ_KINDS:
            if kind == "fetch" or not path:
                return True, ""
            return self.box._read_ok(path)
        if self.req.tools != "full":
            return False, "읽기와 찾기만 할 수 있는 자리다."
        if kind in WRITE_KINDS:
            if not path:
                v, why = self.box._ask("Write", {"file_path": title})
                return v == "allow", why
            return self.box.write_ok(path)
        if kind == "execute" or cmd:
            if not cmd:
                return False, "실행할 명령이 빠졌어요."
            return self.box.command_ok(cmd, raw.get("description") or "")
        if path:  # 종류를 모르지만 파일을 건드리는 도구: 쓰기로 본다
            return self.box.write_ok(path)
        v, why = self.box._ask(str(tc.get("name") or title)[:60], raw or {"what": title})
        return v == "allow", why

    def _answer(self, mid, params):
        tc = params.get("toolCall") if isinstance(params.get("toolCall"), dict) else {}
        try:
            allow, why = self._decide(tc)
        except Exception:
            allow, why = False, ""
        # A decision applies to this request only. Some providers offer a permanent grant first.
        opts = [o for o in params.get("options") or [] if isinstance(o, dict) and
                isinstance(o.get("optionId"), str) and o["optionId"].strip()]
        choices = ("allow_once", "allow") if allow else ("reject_once", "reject")
        pick = next((o for k in choices for o in opts if o.get("kind") == k), None)
        if pick and sum(o["optionId"] == pick["optionId"] for o in opts) == 1:
            out = {"outcome": "selected", "optionId": pick["optionId"]}
        else:
            out = {"outcome": "cancelled"}
            allow = False
            why = why or "이번에만 적용할 수 있는 선택지가 없어요."
        if not allow:
            self._nos.append(str(why or "") or "허락되지 않은 동작이다.")
        self._send({"jsonrpc": "2.0", "id": mid, "result": {"outcome": out}})

    # ---- 돌리기
    def events(self):
        req = self.req
        started = time.time()
        try:
            p = subprocess.Popen(self.cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                                 cwd=req.cwd, env=self.env, start_new_session=True)
        except OSError as e:
            yield {"t": "result", "ok": False, "text": "", "usage": empty_usage(), "fail": "down", "subtype": type(e).__name__, "stderr": str(e)[:300]}
            return
        self.p = p
        err_tail = []
        threading.Thread(target=lambda: err_tail.extend(p.stderr.read().decode("utf-8", "replace")[-2000:].splitlines()), daemon=True).start()
        timed = {"out": False}

        def _timeout():
            timed["out"] = True
            self.kill()
        killer = threading.Timer(req.timeout, _timeout)
        killer.daemon = True
        killer.start()

        text = req.prompt
        if req.system:
            text = "[지시문]\n%s\n\n[받은 글]\n%s" % (req.system, req.prompt)
        if req.tools == "none":
            text = "도구를 쓰지 말고 글로만 답한다.\n\n" + text
        elif req.tools == "read":
            text = "파일을 만들거나 고치지 말고, 읽기와 찾기만 해서 답한다.\n\n" + text

        usage = empty_usage()
        full, cur = [], []      # 답 전체, 지금 말 덩어리
        res = None
        step = "init"
        quiet = False           # 지난 대화를 되감는 동안에는 사건을 내지 않는다
        asked = 0               # 거절당한 뒤 말없이 끝나서 이어 하라고 한 횟수
        can_load = False
        wait_id = self._call("initialize", {"protocolVersion": 1, "clientCapabilities": {"fs": {"readTextFile": False, "writeTextFile": False}, "terminal": False},
                                            "clientInfo": {"name": "hub", "version": "1"}})

        def flush():
            if cur:
                t = "".join(cur)
                del cur[:]
                return [{"t": "log", "line": "assistant text"}, {"t": "text", "text": t}]
            return []

        def new_session():
            return self._call("session/new", {"cwd": req.cwd or os.getcwd(), "mcpServers": []})

        def prompt():
            return self._call("session/prompt", {"sessionId": self.sid, "prompt": [{"type": "text", "text": text}]})

        watch = {}
        guard_orphans(p, watch)   # 1.16.5 에이전트가 끝났는데 딸린 프로그램이 통로를 쥐고 있으면 끊는다
        for rawline in p.stdout:
            try:
                m = json.loads(rawline.decode("utf-8", "replace"))
            except ValueError:
                continue
            if not isinstance(m, dict):
                continue
            method = m.get("method")
            if method and "id" in m:           # 에이전트가 우리에게 묻는 것
                if method == "session/request_permission":
                    yield {"t": "log", "line": "permission %s" % str(((m.get("params") or {}).get("toolCall") or {}).get("kind"))}
                    threading.Thread(target=self._answer, args=(m["id"], m.get("params") or {}), daemon=True).start()
                else:
                    self._send({"jsonrpc": "2.0", "id": m["id"], "error": {"code": -32601, "message": "not supported"}})
                continue
            if method == "session/update":     # 알림
                if quiet:
                    continue
                up = (m.get("params") or {}).get("update") or {}
                kind = up.get("sessionUpdate")
                if kind == "agent_message_chunk":
                    c = up.get("content") or {}
                    piece = c.get("text") if isinstance(c, dict) else None
                    if piece:
                        self._nos.clear()
                        cur.append(piece)
                        full.append(piece)
                        yield {"t": "delta", "text": piece}
                elif kind == "tool_call":
                    for ev in flush():
                        yield ev
                    if full:
                        full.append("\n\n")
                        yield {"t": "gap"}
                    name = str(up.get("name") or up.get("title") or up.get("kind") or "tool")
                    cid = str(up.get("toolCallId") or up.get("id") or "")
                    yield {"t": "log", "line": "tool %s" % str(up.get("kind") or name)[:40]}
                    yield {"t": "tool", "id": cid, "name": name, "input": up.get("rawInput") if isinstance(up.get("rawInput"), dict) else {}}
                elif kind == "tool_call_update":
                    if up.get("status") in ("completed", "failed"):
                        cid = str(up.get("toolCallId") or up.get("id") or "")
                        yield {"t": "tool_result", "id": cid, "is_error": up.get("status") == "failed", "text": _out_text(up.get("rawOutput"))}
                else:
                    yield {"t": "beat"}
                continue
            if "id" not in m or m.get("id") != wait_id:
                continue
            # 우리가 보낸 것의 답
            err = m.get("error")
            r = m.get("result") if isinstance(m.get("result"), dict) else {}
            if step == "init":
                if err:
                    res = {"ok": False, "text": _out_text(err.get("message")), "subtype": "initialize"}
                    break
                can_load = bool((r.get("agentCapabilities") or {}).get("loadSession"))
                yield {"t": "log", "line": "init"}
                if req.resume and can_load:
                    step, quiet = "load", True
                    wait_id = self._call("session/load", {"sessionId": req.resume, "cwd": req.cwd or os.getcwd(), "mcpServers": []})
                else:
                    step, wait_id = "new", new_session()
            elif step == "load":
                quiet = False
                if err:                         # 지난 대화를 못 찾음: 새로 시작
                    step, wait_id = "new", new_session()
                else:
                    self.sid = req.resume
                    yield {"t": "session", "id": self.sid}
                    step, wait_id = "prompt", prompt()
            elif step == "new":
                if err or not r.get("sessionId"):
                    msg = _out_text((err or {}).get("message"))
                    res = {"ok": False, "text": msg, "subtype": "session/new",
                           "fail": "login" if (err or {}).get("code") == -32000 else None}
                    break
                self.sid = r["sessionId"]
                yield {"t": "session", "id": self.sid}
                model = req.model or self.engine.conf.get("model")
                if model:                       # 모델 고르기는 아직 표준이 굳지 않았다. 안 되면 그냥 기본 모델로 간다
                    self._send({"jsonrpc": "2.0", "id": 900000, "method": "session/set_model", "params": {"sessionId": self.sid, "modelId": str(model)}})
                step, wait_id = "prompt", prompt()
            elif step == "prompt":
                for ev in flush():
                    yield ev
                if err:
                    res = {"ok": False, "text": _out_text(err.get("message")), "subtype": "error"}
                else:
                    u = r.get("usage") or {}
                    for k, name in (("input_tokens", "inputTokens"), ("output_tokens", "outputTokens"), ("cache_read", "cachedReadTokens"), ("cache_write", "cachedWriteTokens")):
                        usage[k] += u.get(name, 0) or 0
                    stop = str(r.get("stopReason") or "")
                    if stop == "end_turn" and self._nos and asked < DENIED_MAX and not self.killed:   # 거절당한 뒤 말없이 끝냄
                        asked += 1
                        text = DENIED % " / ".join(dict.fromkeys(self._nos))[:1500]
                        self._nos.clear()
                        if full:
                            full.append("\n\n")
                            yield {"t": "gap"}
                        yield {"t": "log", "line": "denied, continue %d" % asked}
                        wait_id = prompt()
                        continue
                    res = {"ok": stop in ("end_turn", "max_tokens", "max_turn_requests"), "text": "".join(full).strip(), "subtype": stop}
                break

        watch["eof"] = True
        killer.cancel()
        try:
            p.stdin.close()
        except Exception as _oops_e:
            oops.note(_oops_e)
        if p.poll() is None:
            try:
                p.wait(timeout=3)
            except Exception:
                try:
                    os.killpg(os.getpgid(p.pid), signal.SIGTERM)
                except Exception as _oops_e:
                    oops.note(_oops_e)
                try:
                    p.wait(timeout=5)
                except Exception as _oops_e:
                    oops.note(_oops_e)
        time.sleep(0.05)
        stderr = " | ".join(err_tail[-5:])[:600]
        if res is None:  # 답을 받기 전에 프로그램이 끝남
            res = {"ok": False, "text": "".join(full).strip(), "subtype": "no_result"}
        res["usage"] = usage
        usage["duration_ms"] = int((time.time() - started) * 1000)
        settle(res)   # plopfix-336: 한도 안내만 답으로 온 것은 끝남이 아니다
        if res.get("ok") and not self.killed:
            res["fail"] = None
        else:
            res["ok"] = False
            if timed["out"]:
                res["fail"] = "timeout"
            elif not res.get("fail"):
                res["fail"] = classify(" ".join([res.get("text") or "", stderr]))
        res.update(t="result", stderr=stderr, exit=p.returncode)
        yield {"t": "log", "line": "exit %s %s" % (p.returncode, res.get("subtype"))}
        yield res


class Acp(Engine):
    type = "acp"
    label = "AI"
    auth = "subscription"
    login_hint = "Mac 에서 그 프로그램을 켜고 다시 로그인해 주세요."

    def __init__(self, name, conf):
        super().__init__(name, conf)
        if self.conf.get("auth") in ("subscription", "key", "local"):
            self.auth = self.conf["auth"]
        self._bin, self._bin_at = None, 0

    def _cmd(self):
        cmd = self.conf.get("cmd")
        if isinstance(cmd, str):
            cmd = cmd.split()
        return [str(c) for c in cmd or []]

    def bin(self):
        cmd = self._cmd()
        if not cmd:
            return None
        if self._bin is None or time.time() - self._bin_at > 60:
            first = os.path.expanduser(cmd[0])
            self._bin = find_bin([first]) or (first if shutil.which(first) else None)
            self._bin_at = time.time()
        return self._bin

    def available(self):
        return bool(self.bin())

    def where(self):
        return self.bin()

    def start(self, req):
        return AcpRun(self, req, [self.bin()] + self._cmd()[1:], env=dict(os.environ))
