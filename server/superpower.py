# -*- coding: utf-8 -*-
"""super-1210 슈퍼권한 모드 (2026-12-10 사용자 "플롭이 앱 수정하다보면 막힐때가 있는데 어떤 파일 수정도 가능한 권한을 줄 수 있는
슈퍼권한 모드가 있으면 좋겠어. 그리고 슈퍼권한을 사용한 경우는 사용자도 알 수 있게 완료된 페이지라던지 이런곳에 알게끔, 어떤 곳에 쓰였는지도").

켜기·끄기: 설정 화면의 '슈퍼권한 모드' 스위치 (data/config.json "super_mode": true). 기본은 꺼짐.

켜면 (plop 이 맡긴 일에만)
  - 파일 읽기·만들기·고치기와 프로그램 실행(COVER)은 허락 설정(매번 묻기·금지)과 모두 맡기기의 '운영 서버 고치기' 안전선에 상관없이 묻지 않고 통과
  - 고치기 일의 샌드박스: 사본 밖에 쓰려고 밖에서 다시 돌리기(dangerouslyDisableSandbox)를 해도 거절하지 않고 통과 (approve.py → server._tool_ask)
    쓰기 자리(allowWrite)는 넓히지 않는다: 사본 밖은 밖에서 다시 돌리기로만 지나가야 plop 이 보고 남길 수 있다.
그대로 막는 것 (KEEPS): 지우기(정리대기로 옮김), 비밀 파일, 키 보관소, Claude·plop·바깥 연결 끄기,
  plop 자신의 설정·기록·권한 코드와 Mac 시스템 파일(system 종류: 원래 허락 설정대로),
  바깥으로 보내기·설치·Mac 설정 바꾸기·화면 누르기(원래 허락 설정대로), Apple 보안 창이 뜨는 동작,
  고치기 일의 plop 원본 코드 Edit·Write(--settings deny. 원본은 사본을 거쳐 합친다)

쓰면 남긴다: 슈퍼권한이 없었으면 막히거나 카드로 물었을 동작만, 일마다 data/super/<일 번호>.jsonl 에 한 줄씩.
  → 끝난 일 화면에 '슈퍼권한을 썼어요' 표시와 쓰인 곳(파일·폴더, 무엇을 넘었는지) 목록 (GET /jobs/:id 의 job.super, 끝난 일 목록의 done[].super)
"""
from __future__ import annotations
import oops  # c1-1210
import json
import os
import re
import shlex
import shutil
import time

HOME = os.path.expanduser("~")

# 슈퍼권한이 풀어 주는 종류 (permissions.CATS 의 이름). 파일 읽기·고치기·프로그램 실행만.
# system(관리자 권한, 프로그램 끄기, Mac 을 켤 때 읽는 파일·자동 실행, AI 의 금지 규칙, plop 자신의 설정·기록·권한 코드)은 넣지 않는다:
# 슈퍼권한으로 슈퍼권한·허락 설정을 스스로 바꾸는 길을 막는다.
COVER = ("read_out", "write_shop", "write_work", "write_out", "command", "unclear", "hub", "servers")
KEEPS = ["Apple 보안 창(Mac 이 사람에게만 허락해요)"]
NOTE = "Super"
WHY = {"sandbox": "샌드박스 밖에서 실행", "line": "안전선 넘기", "block": "금지로 둔 동작", "ask": "묻지 않고 바로", "ultra": "Auto 였으면 막혔을 것"}
LABEL = "Super"
DESC = "무엇이든 묻지 않고 해요. 고치거나 지우기 전에 원래 파일을 사본으로 남기고, 쓴 곳은 끝난 일 화면에 보여요."
WARN = ("슈퍼권한을 켜면 plop 의 AI 가 작업 폴더 밖 파일과 운영 중인 서버 폴더까지 묻지 않고 고치고, "
        "plop 고치기 일의 샌드박스 밖에서도 프로그램을 돌려요. 지우기·비밀 파일·Claude 끄기·plop 자신의 설정과 권한·바깥으로 보내기·설치는 그대로 막아요. "
        "쓴 곳은 일마다 끝남 화면에 남아요. 막혀서 꼭 필요할 때만 켜고, 다 끝나면 꺼 주세요.")
MAX_LINES = 400   # 한 일에 남길 줄의 끝 (같은 곳은 한 줄로 묶어 보인다)


def on(c=None, job=None):
    """슈퍼모드(옛 슈퍼권한·울트라)가 켜져 있나. job 을 주면 그 일의 단계로 본다. 환경 변수 HUB_SUPER=0 이면 늘 꺼짐. (perm-1210 permmode)"""
    try:
        import permmode
        return permmode.ultra(job, c)
    except Exception:
        return False


def covers(cat, tool_name="", tool_input=None):
    """이 종류의 동작을 슈퍼모드가 풀어 주나: 무엇이든 (perm-1210 사용자 "그 어떤 것도 허락")."""
    return True


def _data(data_dir=None):
    if data_dir:
        return data_dir
    try:
        import config
        return config.DATA
    except Exception:
        return os.environ.get("HUB_DATA") or os.path.join(os.path.dirname(os.path.abspath(__file__)), "data")


def _file(jid, data_dir=None):
    return os.path.join(_data(data_dir), "super", "%d.jsonl" % int(jid))


def _short(p):
    p = str(p or "")
    return ("~" + p[len(HOME):]) if HOME and p.startswith(HOME + "/") else p


_WRITE_TO = re.compile(r"(?:\d*>>?|&>>?)\s*([^\s;|&<>]+)")
_FILE_CMDS = ("cp", "mv", "touch", "tee", "mkdir", "ln", "rsync", "install", "ditto", "patch", "sed", "perl", "chmod", "unzip", "tar")


def places(tool_name, tool_input):
    """이 동작이 닿는 곳 (보여 줄 경로 목록). 모르면 []."""
    ti = tool_input if isinstance(tool_input, dict) else {}
    p = ti.get("file_path") or ti.get("notebook_path") or ti.get("path")
    if p and tool_name != "Bash":
        return [_short(os.path.expanduser(str(p)))]
    cmd = str(ti.get("command") or "")
    if not cmd:
        return []
    out = []
    for m in _WRITE_TO.finditer(cmd):
        t = m.group(1).strip("'\"")
        if t.startswith("&") or t == "/dev/null":
            continue
        out.append(t)
    try:
        words = shlex.split(cmd, posix=True)
    except ValueError:
        words = cmd.split()
    for i, w in enumerate(words):
        b = os.path.basename(w)
        if b in _FILE_CMDS or b in ("python3", "python", "bash", "sh", "node", "swift", "xcodebuild"):
            for x in words[i + 1:i + 8]:
                if x in ("|", "&&", ";", "||"):
                    break
                if x.startswith(("/", "~/", "./", "../")) and not x.startswith("-"):
                    out.append(x)
    seen = []
    for x in out:
        x = _short(os.path.expanduser(x))
        if x and x not in seen:
            seen.append(x)
    return seen[:6]


def note(jid, tool_name, tool_input, cat, reason, data_dir=None, label=""):
    """슈퍼권한이 풀어 준 동작 한 줄을 남긴다. reason: sandbox | line | block | ask"""
    if not jid:
        return
    ti = tool_input if isinstance(tool_input, dict) else {}
    row = {"at": round(time.time(), 1), "tool": str(tool_name or "")[:60], "cat": str(cat or ""), "label": str(label or "")[:40],
           "why": reason if reason in WHY else "ask", "places": places(tool_name, ti)}
    try:   # perm-1210 고치거나 지우기 전 사본 (막지는 않고 남기기만)
        saved = backup(jid, tool_name, ti, data_dir=data_dir)
        if saved:
            row["saved"] = saved
    except Exception as _oops_e:
        oops.note(_oops_e)
    cmd = ti.get("command")
    if cmd:
        row["command"] = " ".join(str(cmd).split())[:240]
    f = _file(jid, data_dir)
    try:
        os.makedirs(os.path.dirname(f), exist_ok=True)
        try:
            with open(f, encoding="utf-8") as fh:
                if sum(1 for _ in fh) >= MAX_LINES:
                    return
        except OSError:
            pass
        with open(f, "a", encoding="utf-8") as fh:
            fh.write(json.dumps(row, ensure_ascii=False) + "\n")
    except OSError:
        pass


def used(jid, data_dir=None):
    """이 일이 슈퍼권한을 쓴 횟수 (끝난 일 목록에 붙일 가벼운 표시). 안 썼으면 0."""
    try:
        with open(_file(jid, data_dir), encoding="utf-8") as fh:
            return sum(1 for line in fh if line.strip())
    except (OSError, ValueError, TypeError):
        return 0


def summary(jids, data_dir=None):
    """끝난 일 화면에 보일 것. 여러 일(큰 일과 딸린 미션)을 한데 모은다. 안 썼으면 None.
    → {"count", "line", "places": [{"where", "why", "n", "tool", "label"}]}"""
    rows = []
    for jid in jids if isinstance(jids, (list, tuple)) else [jids]:
        try:
            with open(_file(jid, data_dir), encoding="utf-8") as fh:
                for line in fh:
                    try:
                        r = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(r, dict):
                        rows.append(r)
        except (OSError, TypeError, ValueError):
            continue
    if not rows:
        return None
    groups = {}
    order = []
    for r in rows:
        ps = r.get("places") or []
        where = ps[0] if ps else (r.get("command") or r.get("tool") or "")[:120]
        why = r.get("why") if r.get("why") in WHY else "ask"
        key = (where, why)
        if key not in groups:
            groups[key] = {"where": where, "why": WHY[why], "n": 0, "tool": r.get("tool") or "", "label": r.get("label") or ""}
            if len(ps) > 1:
                groups[key]["more"] = ps[1:4]
            order.append(key)
        groups[key]["n"] += 1
    items = [groups[k] for k in order]
    return {"count": len(rows), "line": "Super 로 %d번 지나갔어요 · %d곳" % (len(rows), len(items)), "places": items[:30],
            "cut": max(0, len(items) - 30), "saved": sum(len(r.get("saved") or []) for r in rows),
            "backup": "data/super/backup/<일 번호>"}


BACKUP_MAX = 300 * 1024 * 1024   # 한 번에 남길 사본 크기의 끝. 넘으면 기록만
_RM = {"rm", "rmdir", "unlink", "shred", "srm", "truncate", "mv"}


def _targets(tool_name, ti):
    p = ti.get("file_path") or ti.get("notebook_path")
    if p and tool_name in ("Edit", "MultiEdit", "Write", "NotebookEdit"):
        return [os.path.expanduser(str(p))]
    cmd = str(ti.get("command") or "")
    if not cmd:
        return []
    out = [m.group(1).strip("'\"") for m in _WRITE_TO.finditer(cmd) if not m.group(0).startswith("&")]
    try:   # newapp-1217 '...'; ls 폴더 처럼 붙은 ; 도 끊는다 (안 끊으면 뒤 명령의 폴더까지 통째로 복사했음)
        lex = shlex.shlex(cmd, posix=True, punctuation_chars=";|&")
        lex.whitespace_split, lex.commenters = True, ""
        words = list(lex)
    except ValueError:
        words = cmd.split()
    for i, w in enumerate(words):
        b = os.path.basename(w)
        if b in _RM or b == "sed" or b == "perl":
            args, opts = [], []
            for x in words[i + 1:]:
                if x and not x.strip(";|&"):
                    break
                (opts if x.startswith("-") else args).append(x)
            if b in ("sed", "perl") and not any(re.match(r"-[a-zA-Z]*i|--in-place", o) for o in opts):
                continue   # 읽기만 하는 sed·perl
            out += args[:-1] if b == "mv" else args   # mv 는 옮길 것들(마지막은 갈 곳)
    return [os.path.expanduser(x) for x in out if x and x != "/dev/null"][:12]


def _size(p):
    if os.path.isfile(p):
        return os.path.getsize(p)
    n = 0
    for root, _, files in os.walk(p):
        for f in files:
            try:
                n += os.path.getsize(os.path.join(root, f))
            except OSError:
                pass
            if n > BACKUP_MAX:
                return n
    return n


def backup(jid, tool_name, tool_input, data_dir=None):
    """슈퍼모드로 지나가는 고치기·지우기 앞에, 닿는 파일·폴더를 data/super/backup/<일>/<시각>/<원래 경로> 로 복사한다. → 남긴 경로 목록"""
    ti = tool_input if isinstance(tool_input, dict) else {}
    saved = []
    stamp = time.strftime("%m%d-%H%M%S")
    for p in _targets(tool_name, ti):
        p = os.path.realpath(p)
        if not os.path.exists(p) or p in ("/", HOME) or _size(p) > BACKUP_MAX:
            continue
        root = os.path.realpath(os.path.join(_data(data_dir), "super", "backup"))
        dst = os.path.join(root, str(int(jid)), stamp, p.lstrip("/"))
        try:
            os.makedirs(os.path.dirname(dst), exist_ok=True)
            if os.path.isdir(p):
                shutil.copytree(p, dst, symlinks=True, dirs_exist_ok=True,   # 사본 자리를 품은 폴더면 사본이 사본을 끝없이 품는다
                                ignore=lambda d, names: [n for n in names if os.path.realpath(os.path.join(d, n)) == root])
            else:
                shutil.copy2(p, dst)
            saved.append(_short(p))
        except (OSError, shutil.Error):
            continue
    return saved


def job_note():
    """고치기 일 지시문에 덧붙일 말 (켜져 있을 때만)."""
    if not on():
        return ""
    return ("\n[Super] 사용자가 Super 단계를 켜 두었다. 무엇이든 묻지 않고 지나간다(지우기·비밀 파일·운영 서버·plop 자신 포함). 사본 밖 파일을 꼭 고쳐야 하면 "
            "같은 명령을 dangerouslyDisableSandbox 로 다시 돌리면 통과된다. 그래도 일 흐름상 plop 원본 코드는 사본에서 고쳐 합치는 쪽이 낫다. "
            "Super 로 지나간 동작은 고치기 전 사본과 함께 사용자의 끝난 일 화면에 그대로 보인다.")
