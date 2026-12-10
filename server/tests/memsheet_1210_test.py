#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""memsheet-1210: 기억 한 장(나.md·프로젝트 한 장)과 내 기능 표준 꼴·도구. 임시 폴더만 쓴다:  python3 tests/memsheet_1210_test.py"""
from __future__ import annotations
import json, os, sys, tempfile, time

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:900])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="memsheet1210-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_ADDONS="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import aboutme, memsheet, addons, store  # noqa: E402

st = store.Store(T + "/data/hub.db")
try:
    import dispatch
    dispatch.ensure(st)
except Exception:
    st.x("CREATE TABLE IF NOT EXISTS projects(name TEXT PRIMARY KEY, about TEXT, state TEXT DEFAULT 'on', created REAL, updated REAL, raw_name TEXT, raw_about TEXT, body TEXT)")
now = time.time()
for n, s_ in (("MySite", "on"), ("플롭", "on"), ("후보 하나", "maybe")):
    st.x("INSERT OR REPLACE INTO projects(name,about,state,created,updated) VALUES(?,?,?,?,?)", (n, "", s_, now, now))
ME = memsheet.me_path()
rd = lambda p: open(p, encoding="utf-8").read()

print("1. 나.md 가 원본")
r = aboutme.add(st, "날씨는 서울 기준", src="said")
check("말로 넣으면 기억이 생김", r["ok"])
check("나.md 가 생김", os.path.isfile(ME), ME)
txt = rd(ME)
check("칸 제목 다섯", all(("## " + v) in txt for v in aboutme.KINDS.values()), txt)
check("기준 칸 아래에 줄", txt.index("## 기준") < txt.index("- 날씨는 서울 기준") < txt.index("## 답하는 방식"), txt)
aboutme.add(st, "답은 짧게 해 줘", src="said")
r3 = aboutme.add(st, "나는 디자이너야", src="said")
aboutme.edit(st, r3["item"]["id"], pin=True)
check("고정은 줄 끝 (고정)", "- 나는 디자이너야 (고정)" in rd(ME), rd(ME))
ids = {i["text"]: i["id"] for i in aboutme.listing(st)["items"]}

print("2. 사람이 파일을 고침")
t = rd(ME).replace("- 날씨는 서울 기준", "- 날씨는 서울 기준으로")      # 고쳐 씀(번호 이음)
t = t.replace("- 답은 짧게 해 줘\n", "")                                 # 지움
t = t.replace("## 그 밖\n", "## 그 밖\n- 아침 회의는 8시 40분\n자차로 다녀요\n- 비밀번호는 abc123\n- 학교 일은 학교 업무 프로젝트로 (고정)\n")
open(ME, "w", encoding="utf-8").write(t)
L = aboutme.listing(st)
texts = {i["text"]: i for i in L["items"]}
check("고쳐 쓴 줄은 번호를 이음", texts.get("날씨는 서울 기준으로", {}).get("id") == ids["날씨는 서울 기준"], texts)
check("지운 줄은 빠짐", "답은 짧게 해 줘" not in texts)
check("새 줄은 새 기억(한 장에서 고침)", texts.get("아침 회의는 8시 40분", {}).get("src") == "sheet", texts)
check("- 없이 적은 줄도 기억", "자차로 다녀요" in texts, texts)
check("새 줄의 종류는 칸 제목", texts["아침 회의는 8시 40분"]["kind"] == "etc")
check("손으로 붙인 (고정)", texts.get("학교 일은 학교 업무 프로젝트로", {}).get("pin") is True, texts)
check("비밀번호 줄은 읽지 않음", not any("abc123" in k for k in texts), texts)
check("뺀 줄을 알림", L["sheet"]["skipped"] and "비밀" in L["sheet"]["skipped"][0]["why"], L["sheet"])
check("파일은 곧바로 다시 쓰지 않음(편집기 보호)", "abc123" in rd(ME))
back = aboutme.undo(st)
check("지운 줄은 '기억 되돌려 줘'로", any(b["text"] == "답은 짧게 해 줘" for b in back), back)
check("되돌리면 파일도 다시 씀", "- 답은 짧게 해 줘" in rd(ME) and "abc123" not in rd(ME), rd(ME))
c = aboutme.context(st, "내일 날씨 어때", "talk")
check("고친 기억이 AI 에게 감", "날씨는 서울 기준으로" in c, c)
check("말로 잊기도 파일에", aboutme.forget(st, query="자차로") and "자차로" not in rd(ME))

print("3. 한 장 통째로 저장(앱)")
one = memsheet.read(st, "me")
check("한 장 읽기", one["kind"] == "me" and one["text"] == rd(ME) and one["ver"] == memsheet.ver(rd(ME)), one)
new = one["text"].replace("## 기준\n", "## 기준\n- 돈은 원화 기준\n- 열쇠 sk-abcdefghijklmnopqrstuvwxyz0123456789\n")
out = memsheet.save(st, "me", new, one["ver"])
check("저장하면 바로 반영", any(i["text"] == "돈은 원화 기준" for i in aboutme.listing(st)["items"]))
check("저장 답에 뺀 줄", out["skipped"] and out["skipped"][0]["line"] == "(비밀처럼 보이는 줄)", out.get("skipped"))
check("저장 뒤 파일은 고른 모양(비밀 줄 없음)", "sk-abc" not in rd(ME))
try:
    memsheet.save(st, "me", new, one["ver"])
    check("옛 판으로 저장하면 막음", False)
except memsheet.Stale:
    check("옛 판으로 저장하면 막음", True)

print("4. 프로젝트 한 장")
L = memsheet.listing(st)
ids_ = {s["title"]: s["id"] for s in L["sheets"]}
check("목록: 나 + 켜진 프로젝트", list(ids_)[:1] == ["나"] and "MySite" in ids_ and "플롭" in ids_ and "후보 하나" not in ids_, L)
check("id 는 p-10자", ids_["MySite"].startswith("p-") and len(ids_["MySite"]) == 12)
e = memsheet.read(st, ids_["MySite"])
check("빈 프로젝트도 안내 글로 열림", e["text"].startswith("# MySite") and e["n"] == 0, e)
check("빈 한 장은 AI 에게 안 감", memsheet.project_note("MySite") == "")
out = memsheet.save(st, ids_["MySite"], e["text"] + "\n## 지킬 것\n- 운영 반영은 사용자가 허락한 뒤\n- 접속 암호 1234\n", e["ver"])
check("프로젝트 저장, 비밀 줄 뺌", "1234" not in rd(memsheet.proj_path("MySite")) and out["skipped"], out)
check("프로젝트 기억이 AI 에게", "운영 반영은 사용자가 허락한 뒤" in memsheet.project_note("MySite") and "<!--" not in memsheet.project_note("MySite"))
check("project_add", memsheet.project_add("MySite", "학생 이름은 결과에 쓰지 않는다") == "added")
check("같은 말은 한 번", memsheet.project_add("MySite", "학생 이름은 결과에 쓰지 않는다") == "same")
check("비밀은 안 붙임", memsheet.project_add("MySite", "관리자 비밀번호는 0000") not in ("added", "same"))
check("알아챈 칸 아래", "## plop 이 알아챈 것\n- 학생 이름은 결과에 쓰지 않는다" in rd(memsheet.proj_path("MySite")), rd(memsheet.proj_path("MySite")))
check("한 장 줄 수", memsheet.read(st, ids_["MySite"])["n"] == 2, memsheet.read(st, ids_["MySite"]))
check("이름 안전", os.path.basename(memsheet.proj_path("a/b:c")) == "a-b-c.md")

print("5. 대화·일에 건네기와 배우기")
c = aboutme.context(st, "이거 고쳐줘\n(프로젝트: MySite)", "talk")
check("말 끝 프로젝트 표시 → 프로젝트 기억", "[프로젝트 'MySite' 기억]" in c and "운영 반영은" in c, c)
check("프로젝트 대화엔 프로젝트 배우기 안내", "[기억 프로젝트]" in c)
c2 = aboutme.context(st, "그냥 물음", "talk")
check("프로젝트 없으면 안내 없음", "[기억 프로젝트]" not in c2 and "프로젝트 'MySite'" not in c2)
cw = aboutme.context(st, "고쳐", "work", learn=False, project="MySite")
check("일에는 topic 으로", "운영 반영은" in cw and "[기억 프로젝트]" not in cw, cw)
aboutme.context(st, "이거 고쳐줘\n(프로젝트: 플롭)", "talk")
shown, notes = aboutme.learn(st, "알겠어요.\n[기억 프로젝트] 앱 원본은 앱 담당 스레드만 고친다\n[기억] 아침에는 짧게 답한다")
check("프로젝트 기억 줄은 화면에 안 보임", "[기억" not in shown and shown == "알겠어요.", shown)
check("플롭 한 장에 붙음", "앱 원본은 앱 담당 스레드만 고친다" in memsheet.project_text("플롭"))
check("알림 두 줄(프로젝트·나)", len(notes) == 2 and notes[0].startswith("'플롭' 기억에 적어 둘게요") and notes[1].startswith("기억해 둘게요"), notes)
check("나 기억에도", any(i["text"] == "아침에는 짧게 답한다" for i in aboutme.listing(st)["items"]))
check("hide 도 프로젝트 줄을 가림", aboutme.hide("답이에요\n[기억 프로젝트] 무엇") == "답이에요")
aboutme._tl.project = None
shown, notes = aboutme.learn(st, "네.\n[기억 프로젝트] 어디에도 안 감")
check("프로젝트를 모르면 버림(보이지도 않음)", shown == "네." and not notes, (shown, notes))
cfg = json.load(open(T + "/data/config.json"))
cfg["me"] = {"learn": "ask"}
json.dump(cfg, open(T + "/data/config.json", "w"))
config.reload()
aboutme.context(st, "x\n(프로젝트: 플롭)", "talk")
shown, notes = aboutme.learn(st, "네.\n[기억 프로젝트] 묻기 모드에선 안 적음")
check("묻기 모드면 프로젝트 기억을 스스로 안 적음", "묻기 모드" not in memsheet.project_text("플롭") and not notes, notes)
cfg["me"] = {}
json.dump(cfg, open(T + "/data/config.json", "w"))
config.reload()

print("6. 내 기능 표준 꼴·딸린 도구")
A = addons.root()
os.makedirs(os.path.join(A, "school"), exist_ok=True)
json.dump({"name": "교무회의 정리", "when": {"every": 1200}, "fetch": {"cmd": ["true"]}, "apply": {"cmd": ["true"]},
           "say": {"agent": "classroom", "label": "학교"}}, open(os.path.join(A, "school", "addon.json"), "w"), ensure_ascii=False)
os.makedirs(os.path.join(A, "brief"), exist_ok=True)
json.dump({"name": "아침 소식", "made": "app", "ai": {"links": ["calendar"]}}, open(os.path.join(A, "brief", "addon.json"), "w"), ensure_ascii=False)
L = {a["id"]: a for a in addons.listing(st)["addons"]}
na = L.get("newapp")
check("plop 에 딸린 새 앱 만들기 도구", na and na["kind"] == "tool" and na["builtin"] and na["made"] == "plop" and not na["removable"], na)
check("도구 표준 꼴(받는 것·내놓는 것·권한)", na["input"] and na["output"] and {"apple", "iphone"} <= {p["id"] for p in na["perms"]}, na)
check("권한은 우리말", any(p["label"] == "아이폰에 앱 넣기" for p in na["perms"]))
check("도구는 고치기 칸 없음", na["editable"] is False)
sc = L["school"]
check("명령 있는 기능의 짐작한 권한", {"run", "plop.say"} <= {p["id"] for p in sc["perms"]} and sc["kind"] == "agent" and sc["made"] == "me", sc)
check("받는 것 짐작(가져오기)", "가져오기" in sc["input"] and sc["output"] == "plop 알림 카드", sc)
br = L["brief"]
check("연결 읽기 권한·받는 것", "calendar.read" in {p["id"] for p in br["perms"]} and "캘린더" in br["input"] and br["made"] == "app", br)
note = addons.tools_note(st, "물 마시기 아이폰 앱 만들어줘")
check("켜진 도구는 일 지시문에", "[붙여 둔 도구]" in note and "새 아이폰 앱 만들기" in note and "tools/newapp/newapp.sh" in note and "{plop}" not in note, note)
addons.set_on(st, "newapp", False)
check("끄면 일 지시문에서 빠짐", addons.tools_note(st, "앱 만들어줘") == "")
addons.set_on(st, "newapp", True)
for fn, args, exc, nm in ((addons.delete, (st, "newapp"), PermissionError, "딸린 도구는 뗄 수 없음"),
                          (addons.run, (st, "newapp"), ValueError, "도구는 '지금 한 번' 없음"),
                          (addons.update, (st, "newapp", {"name": "x"}), PermissionError, "도구 이름 고치기 막음")):
    try:
        fn(*args)
        check(nm, False)
    except exc:
        check(nm, True)
check("끄기는 됨", addons.update(st, "newapp", {"on": False})["on"] is False)
addons.update(st, "newapp", {"on": True})
addons.set_on(st, "school", False)
addons.set_on(st, "brief", False)
check("정한 때 돌기는 도구를 건너뜀", "newapp" not in addons.tick(st, now=time.time()))
check("부를 말은 도구를 안 봄", addons.match_ask("새 아이폰 앱 만들기") is None)

print("7. plop 이 새 도구 붙이기")
conf = addons.register_tool({"id": "pdf-merge", "name": "PDF 합치기", "when": "여러 PDF 를 한 파일로 합쳐 달라는 일", "cmd": "python3 {dir}/merge.py",
                             "doc": "README.md", "input": "PDF 파일들", "output": "합친 PDF 하나", "perms": ["files.read", "files.write"], "job": 512})
L = {a["id"]: a for a in addons.listing(st)["addons"]}
pm = L.get("pdf-merge")
check("붙인 도구가 목록에", pm and pm["kind"] == "tool" and pm["made"] == "plop" and pm["removable"] and pm["job"] == 512 and pm["on"], pm)
check("새 도구도 일 지시문에", "PDF 합치기" in addons.tools_note(st, "pdf 합쳐줘") and "merge.py" in addons.tools_note(st, ""))
check("쓰는 법 경로는 그 폴더 기준", "pdf-merge/README.md" in addons.tools_note(st, ""), addons.tools_note(st, ""))
for spec, exc, nm in (({"id": "x1", "name": "PDF 합치기", "when": "다른 일입니다", "cmd": "a"}, ValueError, "같은 이름 막음"),
                      ({"id": "school", "name": "다른 것", "when": "다른 일입니다", "cmd": "a"}, PermissionError, "사람이 붙인 것은 덮지 않음"),
                      ({"id": "x2", "name": "무엇", "when": "다른 일입니다", "cmd": "a", "perms": ["root"]}, ValueError, "모르는 권한 막음"),
                      ({"id": "../x", "name": "무엇", "when": "다른 일입니다", "cmd": "a"}, ValueError, "id 모양 막음")):
    try:
        addons.register_tool(spec)
        check(nm, False)
    except exc:
        check(nm, True)
addons.update(st, "pdf-merge", {"on": False})
conf2 = addons.register_tool({"id": "pdf-merge", "name": "PDF 합치기", "when": "여러 PDF 를 합치는 일", "cmd": "python3 {dir}/merge.py"})
check("다시 붙여도 사람이 끈 것은 그대로", addons.is_on(st, addons.get("pdf-merge")) is False)
check("plop 이 붙인 도구는 뗄 수 있음", addons.delete(st, "pdf-merge")["ok"] and os.path.isdir(os.path.join(A, ".trash")))
import subprocess  # noqa: E402
p = subprocess.run([sys.executable, os.path.join(HERE, "addons.py"), "tool", "--id", "clip", "--name", "클립 정리", "--when", "클립보드를 정리하는 일",
                    "--cmd", "bash {dir}/run.sh", "--perms", "files.read"], capture_output=True, text=True, env=dict(os.environ))
check("명령줄로 붙이기", p.returncode == 0 and json.loads(p.stdout)["ok"], p.stderr[-400:] + p.stdout)
p = subprocess.run([sys.executable, os.path.join(HERE, "addons.py"), "list"], capture_output=True, text=True, env=dict(os.environ))
check("명령줄 목록", "clip" in p.stdout and "newapp" in p.stdout and "기본" in p.stdout, p.stdout + p.stderr[-300:])

print("8. 주소")


class Bad(Exception):
    def __init__(self, code, msg):
        self.code, self.msg = code, msg


class Srv:
    STORE = st
    ROUTES = []


Srv.Bad = Bad
memsheet.install(Srv)
import re  # noqa: E402


def call(method, path, body=None):
    for pat, m, f in Srv.ROUTES:
        mt = re.match("^" + pat + "$", path)
        if mt and m == method:
            class H:
                def body(self):
                    return body
            try:
                return 200, f(H(), {}, *mt.groups())
            except Bad as e:
                return e.code, e.msg
    return 404, None


code, out = call("GET", "/memory")
check("GET /memory", code == 200 and out["sheets"][0]["id"] == "me", out)
sid_ = [s["id"] for s in out["sheets"] if s["title"] == "MySite"][0]
code, one = call("GET", "/memory/" + sid_)
check("GET /memory/<id>", code == 200 and one["title"] == "MySite", one)
code, out = call("POST", "/memory/" + sid_, {"text": one["text"] + "- 새 줄\n", "ver": "000000000000"})
check("옛 판 저장 409", code == 409, (code, out))
code, out = call("POST", "/memory/" + sid_, {"text": one["text"] + "- 새 줄\n", "ver": one["ver"]})
check("저장 200", code == 200 and "- 새 줄" in out["text"], (code, out))
check("없는 id 404", call("GET", "/memory/p-0000000000")[0] == 404)
check("이상한 id 는 주소 아님", call("GET", "/memory/../x")[0] == 404)

print("\n모두 통과: %d" % ok_n)
