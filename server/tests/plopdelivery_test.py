"""실제 배포와 격리한 채 반영 대기, 승인, 재시작, 중복, 결과 연결을 확인한다."""
import json
import os
from pathlib import Path
import sys
import tempfile
import threading
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    (root / "data").mkdir()
    cfg = root / "data/config.json"
    cfg.write_text(json.dumps(dict(work_dir=tmp, drafts="drafts", app_src=tmp + "/projects/plop-ios")))
    os.environ.update(PLOP_WORK_DIR=tmp, PLOP_CONFIG=str(cfg), PLOP_DATA=str(cfg.parent), PLOP_RAM_GATE="0")
    import appupdate, fixrelease, flow, plopdelivery as ship, store
    db = store.Store(str(cfg.parent / "test.db"))
    worker = SimpleNamespace(store=db, wake=threading.Event())
    targets = [dict(key=k, name=k, dirs=[tmp]) for k in ship.NATIVE]
    up = worker.app_updater = appupdate.Updater(db, worker, targets)
    assert not ship.enabled()
    marker = root / "drafts/플롭-2.0/세곳배포.json"
    marker.parent.mkdir(parents=True)
    marker.write_text('{"enabled":true}')
    assert ship.enabled()
    assert not ship.uploaded()
    marker.write_text('{"enabled":true,"uploaded":"202612150943"}')
    assert ship.uploaded() == "202612150943"
    import appcopy
    os.environ["PLOP_FIXWS_ROOT"] = str(root / "boxes")
    (marker.parent / "설치본.txt").write_text("202612132259")
    older, newer = (appcopy._base(v) for v in ("202612132259", ship.uploaded()))
    for base in (older, newer):
        base.mkdir()
        (base / "Model.swift").write_text(base.name)
    first = appcopy.stage(tmp, 70)
    assert (first / "Model.swift").read_text() == older.name
    (newer / ".complete").touch()
    assert (appcopy.stage(tmp, 71) / "Model.swift").read_text() == newer.name
    assert appcopy.stage(tmp, 70) == first and (first / "Model.swift").read_text() == older.name
    assert not ship.applies({"keys":["other"]})
    assert ship.applies({"handoff":"요청서"})

    def source(phase, **extra):
        n = db.add_job(None, "고침", "고침", "작업실", [], status="done")
        rec = dict(phase=phase, keys=[], handoff=None, server=False, web=False)
        db.set(fixrelease.KEY % n, dict(rec, **extra))
        return n

    def jobs():
        return [db.job(r["id"]) for r in db.q("SELECT id FROM jobs WHERE kind=? ORDER BY id", (ship.KIND,))]

    old, other = source("released"), source("released")
    review, pick = source("review", server=True), source("pick")
    for jid in (old, other, review, pick):
        flow.appfix_mark(db, jid, at=jid)
    native = source("auto", keys=list(ship.NATIVE))
    up.reserve(native, list(ship.NATIVE))
    fixrelease.release(worker, db.job(native))
    assert not up.st()["queue"] and not up.st()["reserved"]
    web = source("auto", web=True)
    fixrelease.release(worker, db.job(web))
    up.busy = "plop-mac"
    ship.tick(up)
    assert not jobs()
    up.busy = None
    ship.tick(up)
    ship.tick(up)
    assert len(jobs()) == 1
    first = jobs()[0]
    assert f"{old}, {other}번" in first["raw"]
    assert not any("세 곳 배포" in str(db.job(n)["notes"]) for n in (review, pick))
    db.update_job(first["id"], status="done")
    ship.tick(up)
    second = jobs()[-1]
    assert f"{native}번" in second["raw"]
    # 배포 작업을 만든 직후 중단되어 원래 차례에 배포 번호가 남지 않은 경우.
    rec = fixrelease.state(db, native)
    rec.pop("delivery_job")
    db.set(fixrelease.KEY % native, rec)
    db.update_job(second["id"], status="done", result_text="근거: 웹 긴 글 확인\n근거: 아이폰 전송 대기\n근거: 맥 실행 확인")
    ship.tick(up)
    assert len(jobs()) == 2 and fixrelease.state(db, native)["delivery_job"] == second["id"]
    ship.report(db, db.job(second["id"]))
    assert "아이폰 전송 대기" in str(db.job(native)["notes"])
    ship.tick(up)
    assert len(jobs()) == 3 and f"{web}번" in jobs()[-1]["raw"]
    db.update_job(jobs()[-1]["id"], status="done")
    ship.tick(up)
    assert len(jobs()) == 3 and flow.appfix_all(db)[str(old)]["state"] == "wait"
    fixrelease.release(worker, db.job(review), approved=True)
    ship.tick(up)
    assert len(jobs()) == 4 and f"{review}번" in jobs()[-1]["raw"]
    assert all(all(x in j["raw"] for x in ["TestFlight", "웹", "맥"]) for j in jobs())

    # 누가 넣었든 설치된 원본에 고친 줄이 있으면 대기가 풀리고, 없거나 설치 전이면 남는다.
    app, line = root / "app", "let settledByInstalledSource = true"
    app.mkdir()
    (app / "A.swift").write_text(line + "\n")
    mark = root / "mark"
    mark.touch()
    for t in up.targets.values():
        t.update(dirs=[str(app)], mark=str(mark))
    inside, outside, later = source("released"), source("released"), source("released")
    for n, text in ((inside, line), (outside, "let neverMergedAnywhere = true"), (later, line)):
        (root / "drafts" / f"플롭-{n}-앱-202612150943-x.patch").write_text(
            f"+++ b/A.swift\n+{text}\n+++ b/PlopCore/.build/x.swift\n+let generatedByTheCompiler = 1\n")
    now = mark.stat().st_mtime
    os.utime(app / "A.swift", (now - 60, now - 60))
    for n, at in ((inside, now - 30), (outside, now - 30), (later, now + 30)):
        flow.appfix_mark(db, n, at=at)
    ship.settle(up)
    states = [flow.appfix_all(db)[str(n)]["state"] for n in (inside, outside, later)]
    assert states == ["in", "wait", "wait"], states
    # 아이폰은 직접 넣지 않았어도 TestFlight 로 보낸 판에 있으면 된다. 맥은 설치돼 있어야 한다.
    phone = root / "mark-phone"
    phone.touch()
    os.utime(phone, (now - 90, now - 90))
    up.targets["plop-iphone"]["mark"] = str(phone)
    os.utime(mark, (now + 60, now + 60))
    ship.settle(up)
    assert flow.appfix_all(db)[str(later)]["state"] == "wait"
    marker.write_text('{"enabled":true,"uploaded":"209912310000"}')
    kept = appcopy._base("209912310000")
    kept.mkdir()
    (kept / "A.swift").write_text(line)
    (kept / ".complete").touch()
    ship.settle(up)
    states = [flow.appfix_all(db)[str(n)]["state"] for n in (inside, outside, later)]
    assert states == ["in", "wait", "in"], states
    print("기존 대기와 시안 분리, 승인, 세 곳 순차 배포, 중단 복구, 중복 방지, 결과 연결 통과")
