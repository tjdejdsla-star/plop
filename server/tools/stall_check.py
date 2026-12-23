#!/usr/bin/env python3
"""플롭이 답은 하지만 일이 멈췄을 때 실행하는 읽기 전용 점검.

python3 -B tools/stall_check.py [--live | --data 경로]
종료값 0은 조사 범위에서 이상 징후 없음, 1은 확인 필요, 2는 자료 부족.
작업 내용, 사용자 입력, 오류 원문은 출력하지 않는다.
"""
import argparse
import http.client
import json
import os
import re
import shutil
import sqlite3
import sys
from contextlib import closing
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import oldnames
import runlive

BOOT = "plop 서버가 켜졌어요:"
LIMIT = 4 * 1024 * 1024


def queue_log(path):
    # 새 프로세스가 켜지기 전의 예외를 현재 장애로 해석하지 않는다.
    with path.open("rb") as f:
        f.seek(max(0, os.fstat(f.fileno()).st_size - LIMIT))
        tail = f.read(LIMIT).decode("utf-8", "replace")
    _, boot, recent = tail.rpartition(BOOT)
    errors = re.split(r"(?m)^Exception in thread ", recent)[1:]
    stopped = any(re.search(r'worker\.py", line \d+, in _work_loop\b', e)
                  and "sqlite3.OperationalError: database or disk is full" in e for e in errors)
    return bool(boot), stopped


def inspect(data):
    result = {"free_gb": round(shutil.disk_usage(data).free / 1e9, 2)}
    unknown = []
    recovery = data / "run" / "result-recovery"
    for key, suffix in (("save_checkpoints", "json"), ("needs_review", "review")):
        result[key] = sorted({int(p.name.split("_")[0]) for p in recovery.glob("*." + suffix)
                              if p.name.split("_")[0].isdigit()})
    try:
        known, stopped = queue_log(data / "server.log")
        result["queue_disk_crash"] = stopped if known else None
        if not known:
            unknown.append("최근 로그에서 서버 시작 위치를 확인하지 못함")
    except OSError:
        unknown.append("서버 로그 읽기 실패")
    try:
        uri = Path(oldnames.db(str(data))).resolve().as_uri() + "?mode=ro"
        with closing(sqlite3.connect(uri, uri=True, timeout=2)) as db:
            db.execute("BEGIN")
            pause = db.execute("SELECT v FROM kv WHERE k='paused'").fetchone()
            result["paused"] = bool(pause and pause[0] in ("true", "1", 1))
            rows = db.execute("""SELECT id, status, kind, followup IS NULL FROM jobs
                WHERE status IN ('running', 'queued') ORDER BY id""").fetchall()
    except sqlite3.Error as e:
        unknown.append("작업 DB 조회 실패 " + type(e).__name__)
        rows = None
    if rows is not None:
        result.update(queued=[], queued_unfinished=[], parents=[], missing_runner=[], pending_result=[], unverified=[])
        for jid, status, kind, no_followup in rows:
            if status == "queued":
                result["queued"].append(jid)
                folder = Path(runlive.dir_for(str(data), jid))
                if (folder / "meta.json").is_file() and not (folder / "consumed").exists():
                    result["queued_unfinished"].append(jid)
                continue
            if kind == "project" and no_followup:
                result["parents"].append(jid)
                continue
            # 실행 기록이 없는 엔진과 결과 처리 중인 상태를 유실로 단정하지 않는다.
            folder = Path(runlive.dir_for(str(data), jid))
            try:
                meta = json.loads((folder / "meta.json").read_text(encoding="utf-8"))
                if not isinstance(meta, dict) or not isinstance(meta.get("pid"), int) or meta["pid"] <= 0:
                    raise ValueError()
                if (folder / "consumed").exists():
                    result["unverified"].append(jid)
                elif (folder / "rc").exists():
                    result["pending_result"].append(jid)
                elif not runlive.alive(meta):
                    result["missing_runner"].append(jid)
            except (OSError, ValueError, OverflowError):
                result["unverified"].append(jid)
    result["unknown"] = unknown
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--live", action="store_true", help="기본 운영 DB와 로컬 8787번 서버를 함께 점검")
    mode.add_argument("--data", type=Path)
    args = parser.parse_args()
    data = ROOT / "data" if args.live else (args.data or Path(os.getenv("PLOP_DATA") or ROOT / "data")).expanduser().resolve()
    try:
        result = inspect(data)
    except OSError as e:
        print("저장 위치 확인 실패", type(e).__name__)
        return 2
    if args.live:
        conn = http.client.HTTPConnection("127.0.0.1", 8787, timeout=3)
        try:
            conn.request("GET", "/health")
            response = conn.getresponse()
            h = json.loads(response.read(128 * 1024))
            if response.status != 200 or not isinstance(h, dict) or h.get("ok") is not True:
                raise ValueError()
            result["dispatcher_alive"] = h.get("dispatcher_alive")
            for key in ("storage_waiting", "builds_on_hold"):
                if key in h:
                    result[key] = h[key]
            if not isinstance(result["dispatcher_alive"], bool):
                result["unknown"].append("실행본에서 대기열 스레드 상태를 제공하지 않음")
        except (OSError, ValueError, http.client.HTTPException):
            result["unknown"].append("로컬 서버 상태 응답 실패")
        finally:
            conn.close()
    print(json.dumps(result, ensure_ascii=False, indent=None))
    if (result["free_gb"] < 30 or result.get("dispatcher_alive") is False
            or any(result.get(k) for k in ("queue_disk_crash", "missing_runner", "pending_result", "queued_unfinished",
                                          "storage_waiting", "builds_on_hold", "save_checkpoints", "needs_review"))):
        return 1
    return 2 if result["unknown"] or result["unverified"] else 0


if __name__ == "__main__":
    sys.exit(main())
