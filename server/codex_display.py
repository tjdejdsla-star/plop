"""작업에 연결된 Codex 세션의 모델만 읽는다. 실행 설정과 과거 기록은 바꾸지 않는다."""
from contextlib import closing
from functools import lru_cache
import json
import os
from pathlib import Path
import re
import sqlite3
import time


def label(model):
    name = str(model or "").strip()
    if not name or name.lower() == "codex":
        return "모델 미확인"
    return re.sub(r"^gpt-", "GPT-", name, flags=re.I)


def valid_model(name):
    return (isinstance(name, str) and name.lower() not in ("auto", "default", "codex")
            and bool(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._:/+-]{0,119}", name)))


@lru_cache(maxsize=512)
def _lookup(home, sid, interval, started, finished):
    # 상태 화면을 자주 그려도 같은 세션을 매번 열지 않는다.
    try:
        db = Path(home).expanduser().resolve() / "state_5.sqlite"
        with closing(sqlite3.connect(db.as_uri() + "?mode=ro", uri=True, timeout=0.02)) as conn:
            if started:
                # 이어하기 직후에는 같은 세션에 아직 앞 차례 모델이 남아 있을 수 있다.
                row = conn.execute("SELECT model FROM threads WHERE id=? AND updated_at>=? "
                                   "AND (? IS NULL OR updated_at<=?)",
                                   (sid, int(started), finished, finished + 5 if finished else None)).fetchone()
            else:
                row = conn.execute("SELECT model FROM threads WHERE id=?", (sid,)).fetchone()
    except (sqlite3.Error, OSError, RuntimeError, TypeError, ValueError):
        return None
    if row and valid_model(row[0]):
        return row[0]
    return None


def session_model(sid, fresh=False, *, started=None, finished=None):
    if not sid:
        return None
    home = os.getenv("CODEX_SQLITE_HOME") or os.getenv("CODEX_HOME") or "~/.codex"
    # 시작 직후에는 아직 기록이 안 됐을 수 있어 끝날 때는 다시 읽는다.
    return _lookup(home, str(sid), time.monotonic_ns() if fresh else int(time.monotonic() // 5), started, finished)


def display_pick(job):
    """선택 값과 실행 값을 구별하고, 다른 AI가 이어받은 일에는 전 모델을 붙이지 않는다."""
    pick = job.get("pick") or {}
    if isinstance(pick, str):
        try:
            pick = json.loads(pick)
        except ValueError:
            pick = {}
    if not isinstance(pick, dict):
        pick = {}
    engine = job.get("engine") or pick.get("engine") or ""
    if "codex" not in str(engine).lower():
        if "codex" in str(pick.get("engine")).lower():
            return {"engine": engine}
        return pick
    if pick.get("engine") and pick["engine"] != engine:
        pick = {}
    model = job.get("model")
    if not valid_model(model) and job.get("status") not in ("queued", "planning"):
        # 이어서 하는 동안 finished는 앞 회차가 끝난 시각일 수 있다.
        end = None if job.get("status") == "running" else job.get("finished")
        model = session_model(job.get("session_id"), started=job.get("started"), finished=end)
    if not valid_model(model):
        model = pick.get("model") if valid_model(pick.get("model")) else None
    out = dict(pick, engine=engine, label=pick.get("label") or "Codex")
    if model:
        out.update(model=model, model_label=label(model))
    elif not pick.get("model_label") or pick["model_label"] == "Codex":
        out["model_label"] = "모델 미확인"
    return out


def progress(name, text):
    return " · ".join(filter(None, ("Codex", name, text)))


def annotate(step, job, detail=False):
    """기존 앱의 진행·결과 한 줄에도 표시한다. 제목과 원래 설명은 보존한다."""
    pick = display_pick(job)
    if "codex" not in str(pick.get("engine") or "").lower():
        return
    name = pick["model_label"]
    step.update(ai="codex", model=name)
    if detail and step["s"] in ("r", "d"):
        key = "now" if step["s"] == "r" else "sum"
        step[key] = progress(name, step.get(key))
