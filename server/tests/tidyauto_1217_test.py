#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""tidyauto-1217: 내 기능 모두 지우기·되살리기, 말로 고치기·되돌리기, 지켜보기(옛 바깥 신호) 이름·한 문장.
임시 폴더·가짜 AI 만 쓴다:  python3 tests/tidyauto_1217_test.py"""
from __future__ import annotations
import json, os, sys, tempfile

os.environ.setdefault("HUB_RAM_GATE", "0")
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
ok_n = 0


def check(name, cond, info=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        print("        ", str(info)[:700])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="tidyauto1217-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_ADDONS="0")
os.makedirs(T + "/data/secrets")
os.makedirs(T + "/Work/drafts")
FAKE = {"name": "아침 소식", "about": "평일 아침 8시에 일정을 알려 줘요.", "prompt": "캘린더에서 오늘 일정을 골라 짧게 알려 줘요.",
        "when": {"at": ["08:00"], "days": "1-5"}, "links": ["calendar"], "ask": ["아침 소식"], "did": "평일 아침 8시로 바꿨어요.", "mac": ""}
json.dump({"report_gate": {"off": True}, "next_actions": {"off": True}, "addonplan": {"fake_edit": FAKE}}, open(T + "/data/config.json", "w"),
          ensure_ascii=False)
import config  # noqa: E402
config.reload()
import addons, addonplan, store, signals  # noqa: E402

st = store.Store(T + "/data/hub.db")
addons._S["store"] = st
A = T + "/data/addons"


def make(aid, conf, prompt="지시를 따라요"):
    d = os.path.join(A, aid)
    os.makedirs(d, exist_ok=True)
    json.dump(conf, open(os.path.join(d, "addon.json"), "w"), ensure_ascii=False)
    if prompt is not None:
        open(os.path.join(d, "prompt.md"), "w").write(prompt)
    return d


print("1. 딸린 기능도 지우기·되살리기")
ids = lambda: {a["id"] for a in addons.load()}
check("처음엔 딸린 새 앱 만들기 도구가 있음", "newapp" in ids())
check("모든 기능이 지울 수 있음으로 보임", all(a["removable"] for a in addons.listing(st)["addons"]))
r = addons.delete(st, "newapp")
check("딸린 것 지우기 됨", r["ok"] and "newapp" not in ids(), r)
check("코드 폴더는 그대로", os.path.isdir(os.path.join(addons.builtin_root(), "newapp")))
check("지운 뒤 일 지시문 도구에서도 빠짐", "새 앱 만들기" not in addons.tools_note(st, "앱 만들어줘"))
tr = addons.listing(st)["trash"]
check("최근 삭제된 항목에 보임", any(x["id"] == "newapp" and x["left_days"] == 30 for x in tr), tr)
addons.restore(st, "newapp")
check("되살리면 다시 목록에", "newapp" in ids() and not any(x["id"] == "newapp" for x in addons.listing(st)["trash"]))

print("2. 내 기능 지우기·되살리기·완전히 지우기")
make("u1", {"name": "아침 소식", "when": {"at": ["07:30"]}, "made": "app", "ai": {"links": ["calendar"]}})
make("cmd1", {"name": "회의 정리", "when": {"every": 1200}, "fetch": {"cmd": ["true"]}, "apply": {"cmd": ["true"]}})
addons.set_on(st, "u1", False)
addons.delete(st, "u1")
check("지우면 목록에서 빠짐", "u1" not in ids())
check("되살릴 것에 이름과 함께", any(x["id"] == "u1" and x["name"] == "아침 소식" for x in addons.trash_list(st)))
addons.restore(st, "u1")
check("되살리면 꺼 둔 상태도 그대로", "u1" in ids() and addons.is_on(st, addons.get("u1")) is False)
addons.delete(st, "cmd1")
check("명령 있는 기능도 화면에서 지울 수 있음", "cmd1" not in ids())
make("cmd1", {"name": "새 회의 정리", "when": {"every": 1200}})
try:
    addons.restore(st, "cmd1")
    check("같은 이름이 다시 생겼으면 되살리기 막음", False)
except RuntimeError:
    check("같은 이름이 다시 생겼으면 되살리기 막음", True)
addons.purge(st, "cmd1")
check("완전히 지우면 폴더도 없어짐", not any(x["id"] == "cmd1" for x in addons.trash_list(st))
      and not [n for n in os.listdir(os.path.join(A, ".trash")) if n.startswith("cmd1-")])
try:
    addons.restore(st, "nope")
    check("없는 것 되살리기는 LookupError", False)
except LookupError:
    check("없는 것 되살리기는 LookupError", True)

print("3. 말로 고치기·되돌리기")
make("u2", {"name": "일정 알림", "when": {"at": ["07:30"], "days": "1-7"}, "made": "me", "ai": {"links": ["calendar"]}},
     "캘린더에서 일정을 알려 줘요." + addonplan.OUT_TAIL)
before = addons.public(st, addons.get("u2"))
check("언제 한 줄(when_label)", before["when_label"] == "매일 07:30", before["when_label"])
r = addonplan.edit(st, "u2", "평일 아침 8시로 바꿔 줘")
a2 = r["addon"]
check("바로 고침·무엇을 바꿨는지 한 줄", r["undo"] and r["note"] == "평일 아침 8시로 바꿨어요." and a2["when_label"] == "평일 08:00", r)
check("이름·한 줄 설명도 고침", a2["name"] == "아침 소식" and a2["about"].startswith("평일 아침"), a2)
p2 = open(os.path.join(A, "u2", "prompt.md"), encoding="utf-8").read()
check("결과 꼴 꼬리는 지켜 붙음", p2.rstrip().endswith(addonplan.OUT_TAIL.strip()) and p2.count("결과는 JSON") == 1, p2)
u = addonplan.edit_undo(st, "u2")
check("되돌리면 처음 그대로", u["addon"]["when_label"] == "매일 07:30" and u["addon"]["name"] == "일정 알림", u)
try:
    addonplan.edit_undo(st, "u2")
    check("두 번 되돌리기는 LookupError", False)
except LookupError:
    check("두 번 되돌리기는 LookupError", True)
for bad, exc in ((("nope", "바꿔"), LookupError), (("u2", " "), ValueError)):
    try:
        addonplan.edit(st, *bad)
        check("틀린 고치기 막음 %s" % exc.__name__, False)
    except exc:
        check("틀린 고치기 막음 %s" % exc.__name__, True)


class W:   # 가짜 일꾼: 보통 부탁으로 넘긴 말만 적어 둔다
    store = st
    said = []

    def capture(self, text, src, mode):
        W.said.append(text)
        return {"parts": [{"job": 77}]}


addonplan._S["worker"] = W()
make("cmd2", {"name": "주간 정리", "when": {"every": 1200}, "fetch": {"cmd": ["true"]}})
r = addonplan.edit(st, "cmd2", "금요일에만 돌게 해 줘")
check("명령 있는 기능은 Mac 에서 고치는 일로", r.get("sent") and r["job"] == 77 and "cmd2" in W.said[-1] and "금요일" in W.said[-1], r)
check("그때 기능 자체는 그대로", addons.get("cmd2").get("when") == {"every": 1200})
config.get()["addonplan"]["fake_edit"] = dict(FAKE, mac="받은 메일에 답장을 보내요")
r = addonplan.edit(st, "u2", "메일에 답장도 보내 줘")
check("읽기만으로 안 되는 바람도 Mac 일로", r.get("sent") and "답장" in W.said[-1], r)

print("4. 지켜보기(옛 바깥 신호)")
signals.ensure(st)
L = signals.listing(st)["sources"]
by = {x["id"]: x for x in L}
check("줄 이름만 봐도 무엇을 지켜보는지", by["server"]["label"] == "서버가 멈추면" and by["github"]["label"] == "GitHub 에 일이 생기면"
      and by["hook"]["label"] == "다른 앱이 알리면", [x["label"] for x in L])
check("줄마다 한 문장", all(x["about"].endswith(("요.", "아요.")) for x in L) and "먼저 물어봐요" in by["mail"]["about"], [x["about"] for x in L])
check("바로 맡기면 문장도 바뀜", "바로 맡겨요" in signals.about_of("github", "run"))
check("서버 이름이 들어감", "SEAC·새김 서버" in signals.about_of("server", "ask", [{"label": "SEAC"}, {"label": "새김"}]))
check("짧은 이름(카드 머리)은 그대로", by["server"]["short"] == "서버" and by["hook"]["short"] == "바깥 알림")
check("따로 두던 GitHub 이슈 줄 없음", "github_issues" not in by)

print("\n모두 통과: %d" % ok_n)
