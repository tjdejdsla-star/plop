# -*- coding: utf-8 -*-
"""phone-1203 시험 (가짜 저장소, AI·서버 없이). python3 tests/phone_1203_test.py"""
import json, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
import phone

ok_n = bad_n = 0


def check(name, cond, info=""):
    global ok_n, bad_n
    if cond:
        ok_n += 1
        print("  통과  " + name)
    else:
        bad_n += 1
        print("  실패  " + name + ("  " + str(info)[:300] if info else ""))


class Store:
    def __init__(self):
        self.kv, self.notes, self.jobs, self.changed_n = {}, [], {}, 0
        self.listeners = []

    def get(self, k):
        return json.loads(json.dumps(self.kv.get(k))) if k in self.kv else None

    def set(self, k, v):
        self.kv[k] = json.loads(json.dumps(v))

    def note(self, jid, text, quiet=False):
        self.notes.append((jid, text))

    def job(self, jid):
        return self.jobs.get(int(jid))

    def changed(self):
        self.changed_n += 1

    def q(self, sql, args=()):
        return [{"m": None}]

    def append_followup_plan(self, j, text=""):
        return "[]"

    def update_job(self, jid, **kw):
        self.jobs[int(jid)].update(kw)

    def requeue_followup(self, j, text, label=None, **extra):   # store.Store 와 같은 이름(12-17 점검에서 한 곳으로 모음)
        if self.jobs[int(j["id"])]["status"] != j["status"]:
            return False
        self.update_job(j["id"], status="queued", step=1, followup=text, pos=0, plan="[]", **extra)
        return True

    def finish_job(self, jid, summary, path, result_text=None):
        self.jobs[int(jid)]["status"] = "done"


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class Worker:
    class W:
        def set(self):
            pass
    wake = W()


class H:
    def __init__(self, body):
        self._b = body

    def body(self):
        return self._b


print("1. 결과 글의 아이폰 줄 읽기")
txt = """요약: 반납 일정을 정리했어요.
아이폰: calendar.add | {"title": "도서관 책 반납", "start": "2026-12-05T15:00:00+09:00", "end": "2026-12-05T15:30:00+09:00"} | 금요일 3시 도서관 반납을 아이폰 캘린더에 넣을게요
아이폰: photos.find | {"kind": "screenshot", "limit": 500} | 최근 스크린샷을 찾아볼게요
아이폰: notes.read | {} | 메모를 읽을게요
아이폰: calendar.add | {"title": "빠진 시작"} | 시작 없음
아이폰: message.compose | {"to": "010-1234-5678", "body": "늦어요"} | 문자를 써 둘게요
iPhone: shortcut.run | {"name": "메모 만들기", "input": "우유"} | 단축어로 메모를 만들게요"""
got = phone.parse(txt)
check("맞는 줄만 4개", [g[0] for g in got] == ["calendar.add", "photos.find", "message.compose", "shortcut.run"], got)
check("사진 찾기 최대 50장으로", got[1][1]["limit"] == 50, got[1])
check("받는 사람 한 명도 목록으로", got[2][1]["to"] == ["010-1234-5678"], got[2])
check("문장이 남음", got[0][2].startswith("금요일 3시"), got[0])
check("JSON 안의 | 도 괜찮음", phone.parse('아이폰: mail.compose | {"to": ["a@b.c"], "subject": "a|b", "body": "x"} | 메일')[0][1]["subject"] == "a|b")

print("2. 일이 끝나면 내 차례로")
st = Store()
st.jobs[7] = {"id": 7, "status": "running", "kind": None, "pos": 1}
import types
flow = types.ModuleType("flow")
FIRST = {"v": None}
flow._need = lambda s, jobs, fam: FIRST["v"]
sys.modules["flow"] = flow
routes = []
srv = types.SimpleNamespace(STORE=st, Bad=Bad, ROUTES=routes, WORKER=Worker(), MAX_TEXT=20000)
phone.install(srv)
st.finish_job(7, "요약", None, txt)
check("부탁 4개 올라감", len(phone.pending_for(st, [7])) == 4, st.kv)
n = flow._need(st, [{"id": 7}], [7])
check("need kind phone", n and n["kind"] == "phone" and n["ref"] == "phone:1", n)
check("실행 단추에 phone 칸", n["acts"][0]["phone"]["op"] == "calendar.add" and n["acts"][0]["phone"]["back"]["path"] == "/phone/result", n)
check("하지 않기 단추", n["acts"][1]["call"]["path"] == "/phone/1/skip", n)
FIRST["v"] = {"kind": "ask", "text": "허용할까요"}
check("허용 카드 같은 다른 내 차례가 먼저", flow._need(st, [{"id": 7}], [7])["kind"] == "ask")
FIRST["v"] = None
st.jobs[7]["status"] = "done"
st.finish_job(7, "요약", None, txt)
check("같은 줄 되풀이는 다시 안 올림", len(phone.pending_for(st, [7])) == 4)

R = {pat: fn for pat, m, fn in routes}
print("3. 앱이 돌려준 결과")
out = R[r"/phone/result"](H({"ref": "phone:1", "op": "calendar.add", "ok": True, "data": {"id": "E1"}}), {})
check("쓰기 → 일 기록 한 줄, 이어서 시키지 않음", out == {"ok": True, "continued": False} and "캘린더에 넣기" in st.notes[-1][1], (out, st.notes))
out = R[r"/phone/result"](H({"ref": "phone:1", "ok": True}), {})
check("두 번 보내면 already", out.get("already") == "done", out)
out = R[r"/phone/result"](H({"ref": "phone:2", "op": "photos.find", "ok": True, "data": {"photos": [{"id": "P1", "kind": "screenshot"}]}}), {})
check("읽기 → 이어서 시킴", out["continued"] is True and st.jobs[7]["status"] == "queued" and "P1" in st.jobs[7]["followup"], (out, st.jobs[7]))
out = R[r"/phone/result"](H({"ref": "phone:3", "op": "message.compose", "ok": False, "error": "권한이 없어요"}), {})
check("실패 → 한 줄", "못 했어요: 권한이 없어요" in st.notes[-1][1], st.notes[-1])
out = R[r"/phone/(\d+)/skip"](H({}), {}, "4")
check("하지 않기", phone.get(st, 4)["status"] == "skipped" and not phone.pending_for(st, [7]))
try:
    R[r"/phone/result"](H({"ref": "phone:99", "ok": True}), {})
    check("없는 부탁은 404", False)
except Bad as e:
    check("없는 부탁은 404", e.code == 404)
lst = R[r"/phone"](H({}), {"all": ["1"]})
check("목록", len(lst["items"]) == 4 and "calendar.add" in lst["ops"], lst)

print("\n%s (%d)" % ("모두 통과" if not bad_n else "실패 %d" % bad_n, ok_n + bad_n))
sys.exit(1 if bad_n else 0)
