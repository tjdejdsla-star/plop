"""plop 화면 찍기 영상을 결과에 저절로 붙이기 (capture-1210).

일하는 AI 가 `tools/appshot.mjs <drafts>/플롭-<번호> 영상 "<장면 이름>" …` 으로 찍으면 drafts 에
`플롭-<번호>-영상-<장면 이름>.mp4` 가 생긴다. 전후 사진(plopfix-341, server._shots)처럼 AI 가 '보여 줄 것:' 줄에
따로 적지 않아도, 일이 끝나 보고를 만들 때 그 영상을 보고의 보여 줄 것(report.show_files) 맨 앞에 넣는다.
그러면 결과 창(readable.show_for)·내 차례 카드(flow)·아이폰 RRShow 가 이미 아는 길(/done/<일>/show/<n>, kind video)로 보인다.
프로젝트 일이면 딸린 미션이 찍은 영상도 든다. 올리기 카드(flow 의 ship)에는 전후 사진과 함께 영상도 붙는다.

끄기: config "capture": {"off": true} 또는 HUB_CAPTURE=0.
"""
from __future__ import annotations

import oops  # c1-1210
import json
import os
import re
import sys
import unicodedata

CLIP_RX = re.compile(r"^플롭-(\d+)-영상(?:-(.+))?\.(?:mp4|mov|m4v)$", re.I)
CLIP_MAX = 3          # 일 하나에 붙이는 영상 수(찍은 차례대로 앞의 것)
SHOW_FILES = 6        # readable.SHOW_FILES 와 같게(보여 줄 것 최대)


def off():
    try:
        import config
        if (config.get().get("capture") or {}).get("off"):
            return True
    except Exception as _oops_e:
        oops.note(_oops_e)
    return os.environ.get("HUB_CAPTURE") == "0"


def clips(store, jid, work_dir, drafts_rel):
    """일 jid(와 딸린 미션)가 찍은 영상 → [{"path": Work 기준 상대 경로, "caption": 장면 이름}] 찍은 차례대로."""
    try:
        jid = int(jid)
    except (TypeError, ValueError):
        return []
    try:
        owners = {jid} | {int(r["id"]) for r in store.q("SELECT id FROM jobs WHERE parent=?", (jid,))}
    except Exception:
        owners = {jid}
    folder = os.path.join(work_dir, drafts_rel)
    try:
        names = os.listdir(folder)
    except OSError:
        return []
    got = []
    for fn in names:
        m = CLIP_RX.match(unicodedata.normalize("NFC", fn))
        if not m or int(m[1]) not in owners:
            continue
        p = os.path.join(folder, fn)
        try:
            if os.path.getsize(p) <= 0:
                continue
            got.append((os.path.getmtime(p), os.path.join(drafts_rel, unicodedata.normalize("NFC", fn)), (m[2] or "").strip()))
        except OSError:
            continue
    got.sort()
    return [{"path": rel, "caption": name[:40]} for _, rel, name in got[:CLIP_MAX]]


def add_clips(rep, found):
    """보고(dict)의 show_files 맨 앞에 영상을 넣는다(이미 적힌 것은 그 자리 그대로 두고 빼지 않음). 바뀌었으면 True."""
    if not isinstance(rep, dict) or not found:
        return False
    have = list(rep.get("show_files") or [])
    norm = lambda p: unicodedata.normalize("NFC", str(p or "")).lstrip("./")
    listed = {norm(f.get("path")) for f in have if isinstance(f, dict)}
    new = [c for c in found if norm(c["path"]) not in listed and not any(norm(c["path"]).endswith("/" + x) or x.endswith("/" + norm(c["path"])) for x in listed)]
    if not new:
        return False
    rep["show_files"] = (new + have)[:SHOW_FILES]
    return True


def install(srv):
    """srv: server 모듈. worker 의 보고 만들기(_report)와 readable.show_for 를 감싼다."""
    import config
    worker_mod = srv.worker_mod
    W = worker_mod.Worker
    raw_report = W._report

    def _report(self, jid, j, text, summary=None):
        rep = raw_report(self, jid, j, text, summary)
        if rep is None or off():
            return rep
        try:
            if add_clips(rep, clips(self.store, jid, worker_mod.WORK_DIR, config.drafts())):
                self.store.update_job(jid, quiet=True, report=json.dumps(rep, ensure_ascii=False))
        except Exception as e:
            sys.stderr.write("[hub] capture: %s %s\n" % (type(e).__name__, str(e)[:160]))
        return rep

    W._report = _report

    try:   # 영상 칸에 clip 표시: flow 의 올리기 카드가 전후 사진과 함께 영상도 붙이게
        import readable
        raw_show = readable.show_for

        def show_for(d, rep, H):
            show, log = raw_show(d, rep, H)
            for s in show:
                if s.get("kind") == "video" and CLIP_RX.match(unicodedata.normalize("NFC", str(s.get("name") or ""))):
                    s["clip"] = True
                    s.setdefault("caption", "움직임")
            return show, log

        readable.show_for = show_for
    except Exception as e:
        sys.stderr.write("[hub] capture show_for: %s %s\n" % (type(e).__name__, str(e)[:160]))
