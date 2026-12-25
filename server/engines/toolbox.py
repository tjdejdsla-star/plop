# -*- coding: utf-8 -*-
"""플롭 내장 도구. 스스로 도구를 갖지 못한 모델(로컬 모델, API 로 부르는 모델)이 일할 때 쓴다.

Claude Code 에서는 ~/Work/.claude/settings.json 이 하던 안전 규칙을 여기서는 플롭이 직접 지킨다.
  - 읽기: 작업 폴더 안은 그대로. 비밀 파일 이름(.env, *.key, credentials, token ...)은 읽지 않는다. 밖은 카드로 묻는다.
  - 쓰기: 작업실(workshop) 안은 그대로. 그 밖은 카드로 묻는다. 금지 폴더(blocked_dirs)는 쓰지 않는다.
  - 명령: deny_commands(rm, sudo ...)는 실행하지 않는다. 읽기만 하는 명령은 그대로(autoallow). 나머지는 카드로 묻는다.
허락 카드는 Claude Code 와 같은 이름(Write, Bash, Read)으로 올려서 화면에는 똑같이 보인다.
"""
from __future__ import annotations
import oops  # c1-1210
import os, re, subprocess, time

import autoallow, config
from .base import ask_plop
import permissions

MAX_READ = 60000
MAX_OUT = 12000


def specs(level):
    """level: "read" | "full". OpenAI 함수 호출 형식의 도구 목록."""
    def fn(name, desc, props, req):
        return {"type": "function", "function": {"name": name, "description": desc,
                                                 "parameters": {"type": "object", "properties": props, "required": req}}}
    out = [
        fn("list_dir", "폴더 안의 파일과 폴더 이름을 본다.", {"path": {"type": "string", "description": "작업 폴더 기준 경로. 비우면 작업 폴더"}}, []),
        fn("read_file", "글 파일을 읽는다.", {"path": {"type": "string"}, "offset": {"type": "integer", "description": "시작 줄(0부터)"},
                                          "limit": {"type": "integer", "description": "읽을 줄 수"}}, ["path"]),
        fn("search_text", "폴더 안의 글 파일에서 낱말(정규식)을 찾는다.", {"pattern": {"type": "string"}, "path": {"type": "string"}}, ["pattern"]),
    ]
    if level == "full":
        out += [
            fn("write_file", "파일을 새로 쓰거나 덮어쓴다. 폴더가 없으면 만든다.", {"path": {"type": "string"}, "content": {"type": "string"}}, ["path", "content"]),
            fn("run_command", "터미널 명령을 실행한다. 지우는 명령과 sudo 는 쓸 수 없다.",
               {"command": {"type": "string"}, "description": {"type": "string", "description": "무엇을 하는 명령인지 쉬운 말로"}}, ["command"]),
        ]
    return out


class Toolbox:
    def __init__(self, cwd, level, plop_url=None, job_id=None):
        self.cwd = os.path.abspath(cwd)
        self.here = self.cwd   # 명령이 도는 자리. 명령을 에이전트가 따로 돌리면(acp) None
        self.waited = 0.0      # 허락의 답을 기다린 초
        self.level = level
        self.plop_url, self.job_id = plop_url, job_id

    # ---- 규칙
    def _path(self, p):
        return os.path.normpath(os.path.join(self.cwd, os.path.expanduser(str(p or "."))))

    def _in(self, path, root):
        return path == root or path.startswith(root + os.sep)

    def _ask(self, tool_name, tool_input):
        if not self.plop_url:
            return "deny", "권한을 확인할 길이 없어 하지 않았습니다."
        began = time.time()
        try:
            return ask_plop(self.plop_url, self.job_id, tool_name, tool_input, cwd=self.here)
        finally:
            self.waited += time.time() - began

    def _blocked(self, text):
        return any(b and b in text for b in config.get().get("blocked_dirs") or [])

    def _read_ok(self, path):
        if autoallow.SECRET.search(path):
            return False, "비밀 파일로 보여서 읽지 않습니다."
        with oops.quiet():   # 플롭의 저장소(data: 설정, 기록, 열쇠)는 작업 폴더 안이어도 그냥 읽지 않고 플롭에 묻는다
            if permissions._plop_path(os.path.realpath(path)) and os.sep + "data" in os.path.realpath(path):
                verdict, msg = self._ask("Read", {"file_path": path})
                return verdict == "allow", msg
        if self._in(path, self.cwd) or self._in(os.path.realpath(path), os.path.realpath(self.cwd)):
            return True, ""  # 작업 폴더 안(바로가기로 이어진 폴더 포함). macOS 의 /tmp → /private/tmp 처럼 진짜 경로로 와도 같은 곳으로 본다
        verdict, msg = self._ask("Read", {"file_path": path})
        return verdict == "allow", msg

    def write_ok(self, path):
        """이 자리에 써도 되는가 → (됨, 안 될 때 할 말)"""
        real = os.path.realpath(path)
        if autoallow.SECRET.search(path) or self._blocked(path) or self._blocked(real):
            return False, "이 자리는 쓸 수 없습니다."
        shop = os.path.join(self.cwd, config.workshop())
        try:   # 플롭 자신의 폴더(코드·설정·지시문)와 Mac 설정 자리는 작업실 안이어도 플롭의 허락 규칙에 맡긴다 (Claude 와 같은 규칙)
            guarded = permissions._plop_path(real) or permissions._sys_path(real)
        except Exception:
            guarded = True
        if not guarded and self._in(real, os.path.realpath(shop)):  # 바로가기를 다 풀어 본 진짜 자리가 작업실 안일 때만
            return True, ""
        verdict, msg = self._ask("Write", {"file_path": path})
        return verdict == "allow", msg

    def command_ok(self, command, description=None):
        """이 명령을 실행해도 되는가 → (됨, 안 될 때 할 말)"""
        for pat in config.get().get("deny_commands") or []:
            try:
                if re.search(pat, command):
                    return False, "이 명령은 쓸 수 없습니다(지우기·관리자 권한 금지). 다른 방법으로 하거나 못 한 부분을 요약에 적으세요."
            except re.error:
                continue
        # 카드 없이 통과시킬지는 플롭이 정한다(autoallow). 아니면 플롭이 카드를 올리고 답을 기다린다.
        verdict, msg = self._ask("Bash", {"command": command, "description": str(description or "")})
        return verdict == "allow", msg

    # ---- 도구
    def call(self, name, args):
        try:
            if name == "list_dir":
                return self.list_dir(args.get("path"))
            if name == "read_file":
                return self.read_file(args.get("path"), args.get("offset"), args.get("limit"))
            if name == "search_text":
                return self.search_text(args.get("pattern"), args.get("path"))
            if self.level == "full" and name == "write_file":
                return self.write_file(args.get("path"), args.get("content"))
            if self.level == "full" and name == "run_command":
                return self.run_command(args.get("command"), args.get("description"))
            return "그런 도구는 없습니다: %s" % name
        except Exception as e:
            return "도구를 쓰다가 문제가 생겼습니다: %s: %s" % (type(e).__name__, str(e)[:200])

    def list_dir(self, p):
        path = self._path(p)
        ok, msg = self._read_ok(path)
        if not ok:
            return msg
        names = sorted(os.listdir(path))[:400]
        return "\n".join(n + ("/" if os.path.isdir(os.path.join(path, n)) else "") for n in names) or "(비어 있음)"

    def read_file(self, p, offset=None, limit=None):
        path = self._path(p)
        ok, msg = self._read_ok(path)
        if not ok:
            return msg
        with open(path, "rb") as f:
            raw = f.read(4 * 1024 * 1024)
        if b"\0" in raw[:4096]:
            return "글 파일이 아니라서 읽지 않았습니다."
        lines = raw.decode("utf-8", "replace").splitlines()
        a = max(0, int(offset or 0))
        b = a + (int(limit) if limit else len(lines))
        text = "\n".join(lines[a:b])
        return text[:MAX_READ] + ("\n...(뒤는 잘림. offset 으로 이어 읽기)" if len(text) > MAX_READ else "")

    def search_text(self, pattern, p=None):
        root = self._path(p)
        ok, msg = self._read_ok(root)
        if not ok:
            return msg
        rx = re.compile(str(pattern), re.I)
        hits = []
        files = [root] if os.path.isfile(root) else None
        walker = [(os.path.dirname(root), [], [os.path.basename(root)])] if files else os.walk(root)
        for d, dirs, names in walker:
            dirs[:] = [x for x in dirs if not x.startswith(".") and x not in ("node_modules", "__pycache__", ".venv")]
            for n in names:
                full = os.path.join(d, n)
                if autoallow.SECRET.search(full):
                    continue
                try:
                    if os.path.getsize(full) > 2 * 1024 * 1024:
                        continue
                    with open(full, encoding="utf-8") as f:
                        for i, line in enumerate(f):
                            if rx.search(line):
                                hits.append("%s:%d: %s" % (os.path.relpath(full, self.cwd), i + 1, line.strip()[:200]))
                                if len(hits) >= 80:
                                    return "\n".join(hits) + "\n...(더 있음)"
                except (OSError, UnicodeDecodeError):
                    continue
        return "\n".join(hits) or "찾지 못했습니다."

    def write_file(self, p, content):
        path = self._path(p)
        ok, msg = self.write_ok(path)
        if not ok:
            return msg
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(str(content or ""))
        return "저장했습니다: %s" % os.path.relpath(path, self.cwd)

    def run_command(self, command, description=None):
        command = str(command or "").strip()
        if not command:
            return "명령이 비어 있습니다."
        ok, msg = self.command_ok(command, description)
        if not ok:
            return msg
        try:
            p = subprocess.run(["/bin/sh", "-c", command], cwd=self.cwd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                               stderr=subprocess.STDOUT, timeout=int(config.get().get("command_timeout", 600)))
            out = p.stdout.decode("utf-8", "replace")
            return ("(끝남, 코드 %d)\n" % p.returncode) + out[-MAX_OUT:]
        except subprocess.TimeoutExpired:
            return "명령이 너무 오래 걸려 멈췄습니다."
