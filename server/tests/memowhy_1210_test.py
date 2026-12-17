#!/usr/bin/env python3
"""memowhy-1210: 공유 창에서 링크 + '왜 담는지' → 일로 나누지 않고 메모로, 보낸 이유(reason). 임시 폴더만 쓴다."""
import json, os, sys, tempfile
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
sys.dont_write_bytecode = True
T = os.path.realpath(tempfile.mkdtemp(prefix="memowhy-"))
os.environ.update(HUB_DATA=T + "/data", HUB_CONFIG=T + "/data/config.json", HUB_WORK_DIR=T + "/Work", HUB_PROBE="0",
                  HUB_SELF_RESTART="0", HUB_SIGNALS="0", HUB_MEMO="0")
os.makedirs(T + "/data")
os.makedirs(T + "/Work")
json.dump({"memo": {"rest_hours": 0}}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import dispatch, flow, linkmemo, memo, store  # noqa: E402

bad = []


def check(name, ok, info=None):
    print(("  통과  " if ok else "  실패  ") + name + ("" if ok else "  " + str(info)[:400]))
    if not ok:
        bad.append(name)


st = store.Store(T + "/data/hub.db")
dispatch.ensure(st)
flow.ensure(st)
linkmemo.ensure(st)
linkmemo._FETCH_FN = lambda u: {"title": "", "excerpt": "", "source": ""}
linkmemo._YT_META_FN = lambda v: None
memo.ensure(st)

r = memo.take_shared(st, "https://example.com/plant-cards Take a look!", {"why": "가계북 카드 뒷면 참고하려고"})
check("메모로 담고 일로 나누지 않는다", r["memo"] == "keep" and r["parts"] == [] and r["memo_id"], r)
m = memo.public(st, memo.row(st, r["memo_id"]))
check("보낸 이유가 reason 과 말(say)에", m["reason"] == "가계북 카드 뒷면 참고하려고" and m["say"] == "가계북 카드 뒷면 참고하려고", m)
check("내 말 풍선에 링크와 이유", "가계북 카드 뒷면" in (st.q("SELECT text FROM talk WHERE id=?", (r["talk"]["id"],))[0]["text"] or ""))

r2 = memo.take_shared(st, "https://example.com/plant-cards", {"why": "색도 볼 것"})
m2 = memo.public(st, memo.row(st, r2["memo_id"]))
check("같은 링크를 다시: 같은 메모에 덧붙임", r2["memo_id"] == r["memo_id"] and "색도 볼 것" in m2["say"] and m2["reason"] == "색도 볼 것", m2)

r3 = memo.take_shared(st, "https://example.org/x", {"why": ""})
m3 = memo.public(st, memo.row(st, r3["memo_id"]))
check("이유가 비면 링크만 담는다", r3["memo"] == "keep" and m3["reason"] == "", m3)

src = open(os.path.join(HERE, "server.py"), encoding="utf-8").read()
check("POST /capture 가 memo 를 받는다", 'if isinstance(d.get("memo"), dict):' in src and "memo_why=1" in src)

print("\n%d 실패" % len(bad) if bad else "\n모두 통과")
sys.exit(1 if bad else 0)
