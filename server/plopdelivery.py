"""plop 자체 수정의 배포 차례. 한 번에 한 판만 다루며 완료 보고와 설치 확인을 구분한다."""
from contextlib import suppress
import json
from pathlib import Path
import threading
import time

import config

NATIVE = ("plop-iphone", "plop-mac")
KIND = "plop_delivery"
_lock = threading.Lock()


import notifkey
import app_receipts
notifkey.aftercare(KIND)   # notif-1217: 세 곳 배포 확인은 뒤처리 일 — 결과 칸·푸시에 안 뜨고, 멈추면 내 차례로


def _settings():
    # 개인 배포를 설정한 작업실에서만 켠다. 공개판이나 테스트 서버는 기본으로 끈다.
    path = Path(config.work_dir()) / config.drafts() / "플롭-2.0" / "세곳배포.json"
    with suppress(OSError, ValueError, AttributeError, RuntimeError):
        data = {} if path.is_symlink() else json.loads(path.read_text())
        if data.get("enabled") is True and Path(config.app_src_path()).resolve() == path.parents[2] / "projects" / "plop-ios":
            return data
    return {}


def enabled():
    return bool(_settings())


def uploaded():
    """올릴 예정인 번호와 실제로 전송된 번호를 혼동하지 않는다."""
    value = str(_settings().get("uploaded", ""))
    return value if len(value) == 12 and value.isascii() and value.isdecimal() else ""


def applies(rec):
    return bool(rec.get("server") or rec.get("web") or rec.get("handoff")
                or set(rec.get("keys") or ()).intersection(NATIVE))


def _pending(store):
    """승인 뒤 합친 차례만 대상으로 삼는다. 도입 전의 앱 대기는 한 번에 대조한다."""
    waiting = {int(k): v["at"] for k, v in app_receipts.records(store).items()
               if k.isdecimal() and v.get("state") == "wait" and v.get("at")}
    old, new = [], []
    for row in store.q("SELECT k,v FROM kv WHERE k GLOB 'fixrelease:[0-9]*'"):
        suffix = row["k"].split(":", 1)[1]
        if not suffix.isdecimal():
            continue
        jid = int(suffix)
        rec = json.loads(row["v"] or "null") or {}
        at = waiting.pop(jid, None)
        if rec.get("phase", "released") != "released":
            continue
        if rec.get("dispatch_at"):
            if not rec.get("delivery_job"):
                new.append((rec["dispatch_at"], jid))
        elif at:
            old.append((at, jid))
    old.extend((at, jid) for jid, at in waiting.items())
    prior = store.get("plop_delivery_seen") or {}
    backlog = [(at, jid) for at, jid in sorted(old) if prior.get(str(jid)) != at]
    if backlog:
        yield backlog, True
    for item in sorted(new):
        yield [item], False


def _added(jid):
    """그 일의 마지막 앱 수정본에서 새로 넣은 줄. 괄호 같은 짧은 줄과 빌드 산출물은 뺀다."""
    drafts = Path(config.work_dir()) / config.drafts()
    patches = sorted(drafts.glob("플롭-%d-앱-*.patch" % jid), key=lambda p: p.stat().st_mtime)
    out, skip = [], False
    for line in patches[-1].read_text(errors="ignore").splitlines() if patches else ():
        if line.startswith("+++ "):
            skip = "/.build/" in line
        elif line.startswith("+") and not skip and len(line.strip()) > 25:
            out.append(line[1:].strip())
    return out


def _lines(dirs):
    import appcopy
    return {s.strip() for d in map(Path, dirs) for n in appcopy._files(d)
            for s in (d / n).read_text(errors="ignore").splitlines()}


_checked = None


def settle(up):
    """앱에 이미 들어간 고침은 누가 넣었든 대기에서 뺀다. 배포 일이 취소되거나 다른 담당이 설치하면 아무도 완료로 바꾸지 않아 쌓였다."""
    global _checked
    if not enabled() or any(up.owner_busy(k) for k in NATIVE):
        return
    import flow
    waiting = {int(k): v["at"] for k, v in app_receipts.records(up.store).items()
               if k.isdecimal() and v.get("state") == "wait" and v.get("at")}
    if not waiting:
        return
    build = uploaded()
    kept = Path(config.work_dir()) / config.drafts() / "플롭-2.0" / ("Apple-" + build)
    sent = time.mktime(time.strptime(build, "%Y%m%d%H%M")) if build and (kept / ".complete").is_file() else 0
    # 맥은 지금 원본으로 설치돼 있어야 하고, 아이폰은 직접 설치나 TestFlight 판 가운데 하나면 된다.
    phone = {n: up.installed_after("plop-iphone", at) for n, at in waiting.items()}
    ready = {n for n, at in waiting.items() if up.installed_after("plop-mac", at) and (phone[n] or at < sent)}
    key = (sorted(waiting.items()), sent, sorted(ready), sorted(phone.items()))
    if key == _checked:
        return
    source = _lines(d for k in NATIVE for d in up.targets[k]["dirs"]) if ready else set()
    shipped = _lines([kept]) if any(not phone[n] for n in ready) else set()
    for n in ready:
        added = _added(n)
        # shortcut: 줄 열에 여덟이 같으면 들어간 것으로 본다. 새로 짜서 넣은 고침은 못 알아보니 /appfix 로 직접 완료한다.
        if added and all(sum(s in have for s in added) >= 0.8 * len(added)
                         for have in ((source,) if phone[n] else (source, shipped))):
            flow.appfix_in(up.store, n, "" if phone[n] else build, waiting[n], "아이폰·맥 앱에 들어갔어요.", notify=False)
    _checked = key


def _request(ids):
    return (f"plop 수정 {ids}번의 반영 확정분을 아이폰 TestFlight 내부 테스트·웹·맥 앱에 배포하고 "
            "각각 바뀐 기능을 실행해 확인하세요. 작업실 drafts/플롭-2.0/세곳배포.json의 기준판과 "
            "그 뒤 성공한 배포 이력, 해당 번호의 fixrelease와 앱 수정본을 먼저 대조하세요. "
            "보류·거절·다른 차례의 변경은 제외하고 이미 들어간 판은 다시 올리지 마세요. "
            "기존 통합판 사본에서 해당 수정만 합치고, 잠긴 원본과 설치 제한을 지키세요. "
            "앱 자체가 같으면 기존 판에서 변경된 서버 동작을 시험하세요. "
            "새 앱이면 공통 시험, 화면 비교, 서명과 비밀 파일 제외를 확인하고 TestFlight에 올리세요. "
            "전송 성공 뒤에만 플롭-2.0/Apple-판번호에 통합판의 Swift·Metal 원본만 보관하고, "
            "모든 소스가 일치하면 .complete 표식을 남기고 세곳배포.json의 uploaded와 source를 최신 번호와 통합 사본 경로로 갱신하세요. "
            "실행 중인 plop과 서버를 끄지 마세요. 기존 설치와 충돌하면 대기 상태를 유지하세요. "
            "웹·아이폰·맥 각각 판 번호와 실제 실행한 동작, 결과와 남은 부분을 근거에 나눠 남기세요. "
            "업로드와 아이폰 실행, 설치와 기능 시험을 구분하고 세 곳 모두 확인된 차례만 "
            "기존 /appfix에서 요청 시각을 대조한 뒤 알림 없이 완료 처리하세요. "
            "세 곳의 결과를 각각 '근거: 웹', '근거: 아이폰', '근거: 맥'으로 시작하는 한 줄씩 남기세요. "
            "새 수정이나 별도 배포 일을 만들지 마세요.")


def tick(up):
    """배포 중 종료돼도 같은 차례를 다시 만들지 않는다. 기존 일 목록이 실행과 결과를 보관한다."""
    if not enabled() or up.busy or any(up.owner_busy(k) for k in NATIVE):
        return
    store = up.store
    with _lock:
        if store.q("SELECT id FROM jobs WHERE kind=? AND status NOT IN ('done','failed','canceled') LIMIT 1", (KIND,)):
            return
        for batch, legacy in _pending(store):
            batch = [(at, n) for at, n in batch if (store.job(n) or {}).get("status") == "done"]
            if not batch:
                continue
            ids = ", ".join(str(n) for _, n in batch)
            title = f"plop {ids}번 세 곳 배포 확인" if len(batch) == 1 else "plop 기존 대기분 세 곳 배포 확인"
            # add_job 직후 중단된 경우에도 본문에 저장한 차례와 연결한다.
            tag = json.dumps(batch, separators=(",", ":"))
            raw = _request(ids)
            body = raw + "\n[배포 차례] " + tag
            found = store.q("SELECT id FROM jobs WHERE kind=? AND body=? LIMIT 1", (KIND, body))
            if found:
                job = found[0]["id"]
            else:
                steps = ["기존 판 대조", "누락분 반영", "세 곳 배포", "변경 기능 실행 확인"]
                plan = [dict(t=t, who="plop", s="w" if i else "c") for i, t in enumerate(steps)]
                job = store.add_job(None, raw, title, "작업실", plan,
                                    status="queued", kind=KIND, body=body, need="code")
            seen = store.get("plop_delivery_seen") or {}
            for at, n in batch:
                if legacy:
                    seen[str(n)] = at
                else:
                    key = "fixrelease:%d" % n
                    rec = store.get(key) or {}
                    if rec.get("dispatch_at") != at or rec.get("phase") != "released":
                        continue
                    store.set(key, dict(rec, delivery_job=job))
                store.note(n, f"세 곳 배포와 기능 확인을 {job}번 일에 연결했어요.", quiet=True)
            if legacy:
                store.set("plop_delivery_seen", seen)
            store.changed()
            up.worker.wake.set()
            return


def report(store, j):
    """확인한 범위를 원래 수정 차례에만 남긴다. 보고만으로 설치 영수증을 만들지 않는다."""
    lines = (j.get("result_text") or "").splitlines()
    evidence = [next((s[4:184] for s in lines if s.startswith("근거: " + name)),
                     name + " 실행 근거가 없어요.") for name in ("웹", "아이폰", "맥")]
    pending = app_receipts.records(store)
    for at, n in json.loads(j["body"].rsplit("[배포 차례] ", 1)[1]):
        rec = store.get("fixrelease:%d" % n) or {}
        if rec.get("phase", "released") != "released":
            continue
        if rec.get("dispatch_at"):
            if rec["dispatch_at"] != at or rec.get("delivery_job") != j["id"]:
                continue
        elif (pending.get(str(n)) or {}).get("at") != at:
            continue
        for line in evidence:
            store.note(n, line, quiet=True)
