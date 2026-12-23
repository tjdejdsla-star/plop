"""설치 확인은 완료된 한 차례에만 연결한다. 저장된 보고서와 원문은 유지한다."""
from contextlib import suppress
from datetime import datetime


def records(store):
    value = store.get("appfix", {})
    return value if isinstance(value, dict) else {}


def confirmed(receipts, jid, at, done_id=None):
    """예전 기록에는 done_id가 없어 마지막 차례의 시각으로 확인한다."""
    rec = receipts.get(str(jid))
    if not isinstance(rec, dict) or rec.get("state") != "in" or not rec.get("summary"):
        return None
    if done_id is not None and rec.get("done_id") not in (None, done_id):
        return None
    with suppress(KeyError, ValueError, TypeError, OverflowError):
        if 0 <= float(at) <= float(rec["in_at"]) and float(rec["in_at"]) > 0:
            return rec
    return None


def current(receipts, job):
    if job.get("status") == "done" and job.get("finished"):
        return confirmed(receipts, job["id"], job["finished"])


def project(report, rec, detail=False):
    out = dict(report or {}, head=rec["summary"])
    missed = out.pop("missed", None)
    if detail and missed:
        out["before_install"] = missed
    return out


def delivery(rec):
    return {"build": rec.get("build"), "in_at": rec["in_at"]}


def label_history(report, receipt):
    """설치 이전에 작성된 설명과 표는 원래 순서대로, 미확인 항목도 함께 보여 준다."""
    stamp = datetime.fromtimestamp(float(receipt["in_at"])).strftime("%Y.%m.%d %H:%M")
    build = receipt.get("build")
    prefix = [stamp + " 설치 확인" + (" · " + str(build) if build else "")]
    missed = report.get("before_install")
    if missed or report.get("said") or report.get("said_blocks"):
        prefix.append("설치 전 작업 기록")
    if missed:
        prefix.append("당시 남은 내용 · " + str(missed))
    blocks = report.get("said_blocks")
    if blocks:
        report["said_blocks"] = [{"t": "p", "text": s} for s in prefix] + blocks
    report["said"] = "\n\n".join(prefix + ([report["said"]] if report.get("said") else []))
