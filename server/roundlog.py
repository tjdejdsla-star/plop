# -*- coding: utf-8 -*-
"""결과 기록·바로 올리기·결과 글 정돈 (resultlog-1204, 2026-12-04 사용자).

계기
  "이 화면에서 뭐하기 전엔 결과가 나오는데 내가 시안 고르거나 하면 없어짐. 기록에 남아야 나중에 다시 확인하지"
  "결과 나왔는데 왜 올리는 건 바로 요청할 수 없는지, 채팅 쳐야 하는지"
  "이런 부분도 정돈되게 고치고 양식이나 말투나 길이나 내용" (표가 '·' 한 덩어리로, 경로·검토 줄이 결과 글에 샘)
  "문서 이런 식으로 나오는 것도 처리" (문서 보기에 #, |---|, 백틱, 줄 번호가 그대로)

하는 일 (남의 파일은 고치지 않고 install 에서 감싼다. server.py 맨 뒤 talkreply 다음에 붙인다)
  1. 줄 화면 차례별 결과 카드: GET /threads/:id?steps=3 이면 일이 한 차례 끝날 때마다(done 표의 한 줄)
     {"kind": "result", "job", "round", "done", "at", "t", "head", "changes"[≤4], "show"[≤1], "took"?, "ai"?, "latest", "next"?}
     를 그 차례의 끝난 걸음 줄 자리에 둔다(걸음 줄 대신). 다음 차례가 돌아도, 시안을 골라도 앞 차례 결과는 그대로 남는다.
     맨 끝 맺음 카드(end)가 마지막 결과 카드와 같으면 end.inline = true (새 앱은 맺음 카드를 따로 그리지 않음).
     옛 앱(steps 없음·2)은 그대로.
     기록: 일이 다시 돌기 전(끝난 일을 queued 로 돌릴 때) 그때의 보고를 kv roundlog:<done 번호> 에 남긴다.
           기록이 없는 옛 차례는 done.summary 로 보인다.
  2. 바로 올리기: 결과가 '아직 올리기 전'이면 결과 화면·결과 카드 맨 앞에 '올리기' 단추(do follow, text SHIP_SAY).
     그 단추로 온 말은 올리기 카드에서 '올리기'를 고른 것과 같게 친다(ship_ok + [올리기 허락] 지시, 한 번 더 묻지 않음).
     판단: 떠 있는 올리기 카드·ship_quiet(shipgate) 또는 결과 글이 올리지 않았다고 말함(shipgate.UNSHIPPED·NOT_YET).
  3. 결과 글 정돈: report.said 에서 기계 줄(시안:·검토:·검토 확인:·올리기: 등)을 빼고, 마크다운 그대로의 said 를
     report.said_blocks(문서 보기와 같은 글 덩이: h·p·li·table·quote·code)로도 싣는다. 옛 결과는 result_text 에서 그 자리에서 만든다.
  4. 문서 보기 정돈(readable.doc_blocks·inline 감쌈): 괄호 안 코드 이름만 있는 것은 괄호째, '코드 199~201' 같은 줄 번호 뺌,
     표에서 칸이 모두 코드 자리(파일·함수 이름)인 열은 뺌, '## 기술 메모' 같은 머리 아래는 fold(접어 보이기) 표시.

끄기: config roundlog {"off": true} 또는 부분 {"results": false, "ship": false, "said": false, "doc": false}.
"""
from __future__ import annotations

import app_receipts
from timeline_read import history_for
from thread_read import detail_for
import oops  # c1-1210
import hooks   # 본체에 끼어드는 자리 (hooks.py)
import json
import os
import re
import sys
import threading
import time

V = 1
SNAP = "roundlog:%d"          # done 번호 → {"at", "head", "changes", "show", "job"}
SHIP_SAY = "올려 줘. 이 일에서 준비해 둔 것을 올리고 잘 됐는지 확인까지 해 줘."
CHANGES_MAX = 4
MACHINE = re.compile(r"^\s*(?:시안|검토(?:\s*확인)?|올리기|제목|확인할\s*것|판정|할\s*일\s*적기|이어\s*계획|다시\s*켜기)\s*[:：].*$", re.M)
NOT_YET = re.compile(r"(올리기|배포|반영|업로드|설치|운영\s*반영)\s*(는|은)?\s*(아직\s*)?(전이|전에|하지\s*않|안\s*했|못\s*했)|"
                     r"아직\s*(안|못)\s*올|올리지\s*않|올리기\s*전")
FOLD_HEAD = re.compile(r"(기술|개발|코드|자세한)\s*(메모|기록|설명|내용|노트)|바꾼\s*(코드|파일)|고친\s*(코드|파일)|^\s*(코드|파일)\s*(목록|자리)\s*$")
_CODE_PAREN = re.compile(r"\s*[(（]\s*`[^`\n]{1,48}`(?:\s*[,·/와과및]\s*`[^`\n]{1,48}`)*\s*(?:등)?\s*[)）]")
_LINE_NO = re.compile(r"((?:코드|설정|글|화면))\s+\d{1,6}(?:\s*[~\-–,]\s*\d{1,6})*(?:\s*번?\s*줄)?(?![\d가-힣])")
_WORDISH = re.compile(r"코드|설정|글|화면|폴더|파일|없음|그대로|[\s,·/()\-–~=+*:;.]+")
_tl = threading.local()


def _conf():   # 설정 칸 읽기는 config.part 하나로
    import config
    return config.part("roundlog")


def on(part=None):
    import config
    return config.switch(_conf(), part)


def _err(where, e):
    sys.stderr.write("[hub] roundlog %s: %s %s\n" % (where, type(e).__name__, str(e)[:160]))


def _now():
    return time.time()


# ------------------------------------------------------------------ 3. 결과 글
def clean_said(text):
    """사람에게 한 말에서 plop 이 읽는 기계 줄을 뺀다."""
    t = MACHINE.sub("", str(text or ""))
    return re.sub(r"\n{3,}", "\n\n", t).strip()


def said_blocks(md, keep_paths=False):
    try:
        import readable
        return readable.doc_blocks(clean_said(md), keep_paths)[:120]
    except Exception as e:
        _err("blocks", e)
        return []


def blocks_from_result(result_text, keep_paths=False):
    try:
        import outgate
        return said_blocks(outgate.last_words(result_text or ""), keep_paths)
    except Exception as e:
        _err("from_result", e)
        return []


# ------------------------------------------------------------------ 4. 문서 보기 정돈
def _codeish(cell):
    s = str(cell or "").strip()
    if not s:
        return True
    rest = _WORDISH.sub("", s)
    return not re.search(r"[가-힣]", rest) and (bool(rest) or bool(re.search(r"코드|설정|파일|폴더", s)) or s in ("없음", "-", "—"))


def tidy_blocks(blocks):
    """doc_blocks 뒤: 코드 자리뿐인 표 열 빼기, 기술 메모 머리 아래 접기 표시."""
    out, fold_lv = [], None
    for b in blocks or []:
        b = dict(b)
        if b.get("t") == "h":
            lv = int(b.get("level") or 1)
            if fold_lv is not None and lv <= fold_lv:
                fold_lv = None
            if fold_lv is None and FOLD_HEAD.search(b.get("text") or ""):
                b["fold"] = True
                fold_lv = lv
                out.append(b)
                continue
        if b.get("t") == "table":
            rows = [list(r) for r in b.get("rows") or []]
            body = rows[1:] if b.get("head") else rows
            if rows and len(body) >= 2:
                n = max(len(r) for r in rows)
                drop = [k for k in range(1, n) if all(_codeish(r[k] if k < len(r) else "") for r in body)]
                if drop and len(drop) < n - 1:
                    rows = [[c for k, c in enumerate(r) if k not in drop] for r in rows]
                    b["rows"] = rows
        if fold_lv is not None:
            b["in_fold"] = True
        out.append(b)
    return out


def _install_doc():
    import readable
    if getattr(readable, "_roundlog_doc", False):
        return
    raw_inline, raw_blocks = readable.inline, readable.doc_blocks

    def inline(t, keep_paths=False, rich=False):
        if not keep_paths and on("doc"):
            t = _CODE_PAREN.sub("", str(t or ""))
            # '시안.md에' 처럼 확장자 바로 뒤에 조사가 붙으면 hide_paths 가 못 알아본다(\b): 띄워 주면 조사까지 맞춰 바뀐다
            t = re.sub(r"(\.(?:%s))(`?)(?=[가-힣])" % readable._EXTS, r"\1\2 ", t, flags=re.I)
        out = raw_inline(t, keep_paths, rich=rich)
        if not keep_paths and on("doc"):
            out = _LINE_NO.sub(r"\1", out)
            out = re.sub(r"(코드|설정)(\s*[,·]\s*\1)+", r"\1", out)
        return out

    def doc_blocks(md, keep_paths=False, img=None):
        bl = raw_blocks(md, keep_paths, img)
        if keep_paths or not on("doc"):
            return bl
        try:
            return tidy_blocks(bl)
        except Exception as e:
            _err("tidy", e)
            return bl

    readable.inline, readable.doc_blocks = inline, doc_blocks
    readable._roundlog_doc = True


# ------------------------------------------------------------------ 2. 바로 올리기
NOTHING_TO_SHIP = re.compile(r"않아도\s*(돼|되|괜찮)|필요\s*(가|는)?\s*없|(넣|올리)지\s*않(는|기로)")   # macallow-1211-cards
SHIPPED_ALREADY = re.compile(r"올렸|올리고|넣었|넣고\s*다시|(?:반영|배포)(?:했|됐|돼|되었)|깔렸|올라가\s*있|들어가\s*있")
REVIEW_LINE = re.compile(r"^\s*검토(?:\s*확인)?\s*[:：].*$", re.M)
STILL_TO_SHIP = re.compile(r"아직\s*(안|못)|올리기\s*전|(못|안)\s*(올|넣|반영)|하지\s*못|설치해야")


def unshipped_text(rep, result_text=None):
    rep = rep or {}
    import shipgate
    final = shipgate.final_section((result_text or "")[-6000:])
    if shipgate.parse(final):
        return True
    if shipgate.NO_CHANGE.search(final):
        return False
    head = str(rep.get("head") or "")
    if NOTHING_TO_SHIP.search(head) or (SHIPPED_ALREADY.search(head) and not STILL_TO_SHIP.search(head)):
        return False   # macallow-1211-cards 이미 올렸거나 올릴 것이 없다고 한 결과에는 '올리기' 단추를 붙이지 않는다
    # 검토 줄('검토 확인: 통과 · 설치 전에 이미 깔려 있었는지 …')은 검토 기준을 옮긴 말이지 못 올렸다는 말이 아니다 (플롭-840)
    body = REVIEW_LINE.sub("", result_text or "")
    parts = [rep.get("head") or "", rep.get("missed") or "", (rep.get("said") or "")[-1500:], body[-1500:]]
    t = "\n".join(" ".join(str(p).split()) for p in parts)
    try:
        t = " ".join(shipgate.strip_done(t).split())   # 플롭-600 '올리기 전 … 백업', '이미 올렸고' 마디는 안 올림으로 읽지 않는다
        if shipgate.UNSHIPPED.search(t):
            return True
    except Exception as _oops_e:
        oops.note(_oops_e)
    return bool(NOT_YET.search(t))


def ship_button(label="올리기"):
    return {"id": "ship", "label": label, "do": "follow", "place": "dock", "primary": True, "text": SHIP_SAY}


# ------------------------------------------------------------------ 1. 차례별 결과
def _rep_of(store, jid):
    r = store.q("SELECT report, result_text, title, path FROM jobs WHERE id=?", (int(jid),))
    if not r:
        return {}, None
    try:
        rep = json.loads(r[0]["report"]) if r[0]["report"] else {}
    except (TypeError, ValueError):
        rep = {}
    return (rep if isinstance(rep, dict) else {}), r[0]["result_text"]


def _pairs(s):
    s = re.sub(r"[^\w가-힣]", "", str(s or ""))
    return {s[i:i + 2] for i in range(len(s) - 1)}


def _repeats(text, head, cut=0.55):
    """12-17 결과 카드: 바뀐 것 한 줄이 요약(head)과 같은 말이면 True(두 글자 묶음이 cut 넘게 겹침)."""
    a = _pairs(text)
    return bool(a) and len(a & _pairs(head)) / len(a) >= cut


def _changes(rep, head=""):
    return [{"before": c.get("before") or "", "after": c.get("after") or ""}
            for c in (rep.get("changes") or []) if isinstance(c, dict) and c.get("after")
            and not _repeats(c["after"], head)][:CHANGES_MAX]


def _card_show(show):
    if any(s.get("kind") in ("file", "pdf") for s in (show or []) if isinstance(s, dict)):
        return [s for s in show if isinstance(s, dict) and s.get("kind") in ("file", "pdf", "image", "video", "audio", "page", "doc")][:6]
    media = [s for s in (show or []) if isinstance(s, dict) and s.get("kind") in ("audio", "video", "image")]
    return media[:4] if len(media) > 1 else list(show or [])[:1]


def snapshot(store, jid, force=False):
    """이 일의 마지막 끝냄(done 한 줄)에 지금 보고를 붙여 둔다(다음 차례가 보고를 덮기 전에)."""
    row = store.q("SELECT id, at, summary FROM done WHERE job_id=? ORDER BY at DESC, id DESC LIMIT 1", (int(jid),))
    if not row:
        return None
    key = SNAP % int(row[0]["id"])
    if not force and store.get(key):
        return None
    rep, _ = _rep_of(store, jid)
    show = []
    try:
        import flow
        show, _r = flow.job_show(store, int(jid))
    except Exception as _oops_e:
        oops.note(_oops_e)
    rec = app_receipts.confirmed(app_receipts.records(store), jid, row[0]["at"], row[0]["id"])
    head = (rec or {}).get("summary") or rep.get("head") or (row[0]["summary"] or "").split(" · ")[0]
    snap = {"at": _now(), "job": int(jid), "head": head, "changes": _changes(rep, head), "show": _card_show(show)}
    store.set(key, snap)
    return snap


def _plain(s, n=None):
    try:
        import flow
        return flow.plain(s, n)
    except Exception:
        s = " ".join(str(s or "").split())
        return s[:n] if n else s


def _round_of(rs, at):
    for r in rs or []:
        if r.get("end") is not None and abs(float(r["end"]) - float(at)) < 2:
            return r
    return None


def result_items(store, tid, H=None):
    import flow
    try:
        import talkreply
    except Exception:
        talkreply = None
    jobs = [j for j in flow._jobs(store, tid) if not j.get("parent")]
    if not jobs:
        return []
    history = history_for(store, tid, jobs, talkreply.ROUNDS if talkreply else "talkreply_rounds")
    page = detail_for(store, tid)
    receipts = page.receipts if page else app_receipts.records(store)
    actions = None
    out = []
    for j in jobs:
        rows = history.done[j["id"]]
        if not rows:
            continue
        rs = []
        if talkreply:
            try:
                rs = talkreply.rounds(store, j, history)
            except Exception:
                rs = []
        title = _plain(j.get("title"), 30) or "일"
        for k, row in enumerate(rows):
            latest = k == len(rows) - 1
            r = _round_of(rs, row["at"])
            item = {"kind": "result", "job": j["id"], "done": row["id"], "at": float(row["at"]), "latest": latest,
                    "round": (r or {}).get("i") or (k + 1)}
            name = title
            if r and r.get("i", 1) > 1:
                try:
                    name = r.get("title") or talkreply.short_title(r.get("text")) or title
                except Exception as _oops_e:
                    oops.note(_oops_e)
            item["t"] = name
            if r and talkreply:
                try:
                    item["took"] = history.took(j["id"], r["start"], r["end"])
                except Exception as _oops_e:
                    oops.note(_oops_e)
            if latest:
                show, rep = flow.job_show(store, j["id"])
                rep = rep or {}
                installed = app_receipts.confirmed(receipts, j["id"], row["at"], row["id"])
                item["head"] = _plain((installed or {}).get("summary") or rep.get("head") or (row["summary"] or "").split(" · ")[0], 200)
                item["changes"] = _changes(rep, item["head"])
                item["show"] = _card_show(show)
                if j["status"] in ("queued", "planning", "running", "waiting"):
                    try:   # 다음 차례가 돌고 있으면 이 차례 보고를 남겨 둔다(끝나면 덮이므로)
                        snapshot(store, j["id"])
                    except Exception as _oops_e:
                        oops.note(_oops_e)
                elif on("ship"):
                    if actions is None:
                        actions = _next_context(store, [job["id"] for job in jobs])
                    nx = next_for(store, j, dict(row), H, actions)
                    if nx:
                        item["next"] = nx
            else:
                snap = store.get(SNAP % int(row["id"])) or {}
                item["head"] = _plain(snap.get("head") or (row["summary"] or "").split(" · ")[0], 200)
                if snap.get("changes"):
                    item["changes"] = [c for c in snap["changes"] if not _repeats(c.get("after"), item["head"])][:CHANGES_MAX]
                if snap.get("show"):
                    item["show"] = _card_show(snap["show"])
            try:
                import dispatch
                meta = dispatch.job_model_meta(j)
                if meta.get("ai"):
                    item["ai"] = meta["ai"]
                if latest:
                    if meta.get("model"):
                        item["model"] = meta["model"]
                    if meta.get("effort"):
                        item["effort"] = meta["effort"]
            except Exception as _oops_e:
                oops.note(_oops_e)
            if item.get("head") or item.get("show"):
                out.append(item)
    return out


def _next_context(store, ids):
    try:
        import nextact
        return {"cards": nextact.update_cards(store), "mine": nextact.open_mine(store, ids)}
    except Exception as e:
        _err("next", e)
        return {"cards": {}, "mine": {}}


def next_for(store, j, row, H=None, actions=None):
    """맨 마지막 결과 카드 단추: 결과 화면(GET /jobs/:id job.next)과 같은 길. 줄 화면은 작성칸이 늘 있어 write 는 뺀다."""
    try:
        import nextact
        if actions is None:
            actions = _next_context(store, [j["id"]])
            rep, rt = _rep_of(store, j["id"])
        else:
            import dispatch
            rep, rt = dispatch._report(j), j.get("result_text")
        one = {"id": j["id"], "title": j.get("title"), "summary": row.get("summary")}
        if H is not None and row.get("path"):
            f = H._result_file(row["path"])
            if f:
                one["file"] = {"url": "/jobs/%s/file" % j["id"], "kind": f[1], "name": os.path.basename(f[0])}
        jid = j["id"]
        mine = actions["mine"]
        nx = nextact.for_done(one, rep, {"cards": actions["cards"], "talk_about": False, "result_text": rt,
                                         "mine": {jid: mine[jid]} if jid in mine else {}})
        return [b for b in nx if b.get("do") not in ("write",)][:3]
    except Exception as e:
        _err("next", e)
        return []


def place(items, results):
    """끝난 걸음 줄(같은 일·같은 차례)을 결과 카드로 바꾼다. 짝이 없으면 때 자리에 끼운다."""
    used, out = set(), []
    byk = {(r["job"], r["round"]): r for r in results}
    for it in items:
        if it.get("kind") == "step" and it.get("s") == "d" and it.get("job") is not None:
            key = (it["job"], it.get("round") or 1)
            r = byk.get(key)
            if r is None and it.get("round") is None:   # 차례가 없는 옛 걸음 줄: 같은 일의 같은 때
                r = next((x for x in results if x["job"] == it["job"] and abs(float(x["at"]) - float(it.get("at") or 0)) < 2), None)
            if r is not None and id(r) not in used:
                used.add(id(r))
                rr = dict(r)
                for k in ("took", "ai", "model", "effort", "failed"):
                    if it.get(k) is not None and rr.get(k) is None:
                        rr[k] = it[k]
                out.append(rr)
                continue
        out.append(it)
    for r in sorted((x for x in results if id(x) not in used), key=lambda x: x["at"]):
        pos = len(out)
        for k in range(len(out)):
            a = out[k].get("at")
            try:
                if a is not None and float(a) > float(r["at"]):
                    pos = k
                    break
            except (TypeError, ValueError):
                pass
        out.insert(pos, r)
    return out


# ------------------------------------------------------------------ 붙이기
def install(srv):
    store, H = srv.STORE, srv.H
    _install_doc()

    # 3. 결과 글: said 의 기계 줄, said_blocks
    try:
        import readable
        raw_tidy = readable.tidy_report

        def tidy_report(rep, lv="easy"):
            try:
                if on("said") and isinstance(rep, dict) and rep.get("said"):
                    s = clean_said(rep["said"])
                    rep["said"] = s
                    rep["said_blocks"] = said_blocks(s, lv == "pro")
            except Exception as e:
                _err("tidy_report", e)
            return raw_tidy(rep, lv)
        readable.tidy_report = tidy_report
    except Exception as e:
        _err("readable", e)

    # 길 표에 든 함수(앞 조각들이 감싼 것)를 감싼다. H.r_job 만 바꾸면 길 표는 옛 함수를 부른다.
    ri = next((i for i, r in enumerate(srv.ROUTES) if r[0] == r"/jobs/(\d+)" and r[1] == "GET"), None)
    orig_job = srv.ROUTES[ri][2] if ri is not None else H.r_job

    def r_job(self, qs, jid):
        out = orig_job(self, qs, jid)
        try:
            d = (out or {}).get("job") or {}
            rep = d.get("report")
            if on("said") and isinstance(rep, dict):
                if rep.get("said"):
                    rep["said"] = clean_said(rep["said"])
                if not rep.get("said_blocks"):
                    rt = d.get("result_text")
                    if rt is None:
                        rt = _rep_of(store, int(jid))[1]
                    bl = blocks_from_result(rt, rep.get("level") == "pro") if rt else []
                    if bl:
                        rep["said_blocks"] = bl
            if d.get("app_delivery") and isinstance(rep, dict):
                if not rep.get("said") and d.get("result_text"):
                    import outgate
                    rep["said"] = clean_said(outgate.last_words(d["result_text"]))
                app_receipts.label_history(rep, d["app_delivery"])
        except Exception as e:
            _err("r_job", e)
        return out
    H.r_job = r_job
    if ri is not None:
        srv.ROUTES[ri] = (srv.ROUTES[ri][0], srv.ROUTES[ri][1], r_job) + tuple(srv.ROUTES[ri][3:])

    # 2. 바로 올리기: 결과 단추
    try:
        import nextact
        def for_done(items, done, rep, ctx):
            if not on("ship"):
                return items
            try:
                jid = int(done.get("id"))
                has_button = any(b.get("id") == "ship" for b in items)
                # 단추도 없고 올릴 내용도 없으면, 승인·설치 기록을 확인할 이유가 없다.
                if not has_button and not unshipped_text(rep, (ctx or {}).get("result_text")):
                    return items
                if store.get("fixrelease:%d" % jid):
                    return items   # 사본 승인 번호를 그대로 둔다. 운영 서버 허락과 별개다.
                import shipgate
                j = store.job(jid) or {}
                if shipgate.last_outcome(store, jid, j) or shipgate.service_transfer(j):
                    return [b for b in items if b.get("id") != "ship"]
                if has_button:
                    return [dict(b, text=SHIP_SAY) if b.get("id") == "ship" else b for b in items]
                if j.get("kind") in ("review", "quick") or str(j.get("raw") or "").startswith("[플롭 고치기]"):
                    return items
                if j.get("status") != "done":
                    return items
                if shipgate.nothing_to_ship(store, j):
                    return items   # 플롭-816 화면 찍기·조사만 한 일: 글에 '안 올림'이 있어도 올릴 것이 없다
                ok = store.get("ship_ok:%d" % jid)
                if ok and float(ok.get("at") or 0) >= float(j.get("finished") or 0) - 1:
                    return items   # 끝난 뒤 '올리기'를 눌러 곧 이어 올린다
                items = [dict(x, primary=False) for x in items]
                fin = shipgate.final_section(REVIEW_LINE.sub("", j.get("result_text") or "")[-3000:])
                items.insert(0, ship_button(shipgate.where((shipgate.parse(fin) or ("",))[0], j.get("title"), j.get("raw"), fin)))
            except Exception as e:
                _err("ship", e)
            return items
        hooks.post(nextact, "for_done", for_done, by="roundlog")
    except Exception as e:
        _err("nextact", e)

    # 단추로 온 말 = 올리기 카드에서 '올리기'를 고른 것. 다음 차례 시작 전 지금 보고를 남긴다.
    raw_update = store.update_job

    def update_job(jid, quiet=False, **f):
        try:
            j0 = store.job(int(jid)) or {}
            if f.get("status") in ("queued", "planning") and j0.get("status") in ("done", "canceled", "failed") and on("results"):
                snapshot(store, int(jid))
            fu = str(f.get("followup") or "")
            if on("ship") and fu.strip().startswith(SHIP_SAY) and not store.get("fixrelease:%d" % int(jid)):
                import shipgate
                c = store.get(shipgate.SHIP_CARD % int(jid)) or {}
                q = store.get(shipgate.SHIP_QUIET % int(jid)) or {}
                what = c.get("what") or q.get("what") or "고친 것"
                if c.get("aid"):
                    a = store.ask(int(c["aid"]))
                    if a and a.get("status") == "pending":   # 카드는 답한 것으로 거둔다(shipgate 의 '미뤘어요' 쪽지 없이)
                        store.x("UPDATE asks SET status='expired', decided=? WHERE id=? AND status='pending'", (_now(), int(c["aid"])))
                    store.set(shipgate.SHIP_CARD % int(jid), None)
                store.set(shipgate.SHIP_QUIET % int(jid), None)
                store.set(shipgate.SHIP_OK % int(jid), {"at": _now(), "aid": None, "what": what, "by": "button"})
                try:
                    import config
                    who = config.owner_name()
                except Exception:
                    who = "사용자"
                f["followup"] = shipgate.ship_text(who, what, time.strftime("%H:%M")).replace("plop 카드에서", "결과 화면 '올리기' 단추로") \
                    + ("\n\n" + fu.strip()[len(SHIP_SAY):].strip() if fu.strip()[len(SHIP_SAY):].strip() else "")
                store.note(int(jid), "결과 화면에서 '올리기'를 눌러 이어서 올려요.", quiet=True)
        except Exception as e:
            _err("update_job", e)
        return raw_update(jid, quiet=quiet, **f)
    store.update_job = update_job

    # 1. 줄 화면 차례별 결과 카드 (steps=3)
    try:
        import flow
        raw_items = flow.flow_items

        def flow_items(st, tid, items):
            out = raw_items(st, tid, items)
            if not getattr(_tl, "v3", False) or not on("results"):
                return out
            try:
                res = result_items(st, int(tid), H)
                return place(out, res) if res else out
            except Exception as e:
                _err("items", e)
                return out
        flow.flow_items = flow_items
    except Exception as e:
        _err("flow", e)

    def wrap_one(raw):
        def r_one(h, qs, tid):
            v = (qs.get("steps") or [""])[0] if isinstance(qs, dict) else ""
            _tl.v3 = str(v) == "3"
            try:
                out = raw(h, qs, tid)
                if _tl.v3 and isinstance(out, dict) and isinstance(out.get("end"), dict) and isinstance(out.get("items"), list):
                    e = out["end"]
                    if any(i.get("kind") == "result" and i.get("latest") and i.get("job") == e.get("job") for i in out["items"]):
                        e["inline"] = True
                return out
            finally:
                _tl.v3 = False
        return r_one

    for i, r in enumerate(srv.ROUTES):
        if r[0] == r"/threads/(\d+)" and r[1] == "GET":
            srv.ROUTES[i] = (r[0], r[1], wrap_one(r[2])) + tuple(r[3:])
    return True
