#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""앞의 것이 남아 뒤를 막거나 되살리던 것들: 끝난 일의 램 몫, 취소한 일, 바꾸기 전 프로젝트 이름.
실행: python3 tests/leftover_1224_test.py"""
import json, os, sys, tempfile, time, types

T = tempfile.mkdtemp(prefix="plop-left-")
os.environ.update(PLOP_DATA=T + "/data", PLOP_WORK_DIR=T + "/Work", PLOP_RAM_FAKE=T + "/ram.json")
os.makedirs(T + "/data")
os.makedirs(T + "/Work")
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from _tools import check
import compose, config, extend, memsheet, projectname, ramgate, siteopts, store, worker

st = store.Store(T + "/data/plop.db")

print("1. 끝난 일은 잡아 둔 램을 바로 돌려준다")
with open(T + "/ram.json", "w") as f:
    json.dump({"level": 1, "avail_gb": 5}, f)
a, b = ramgate.note_start(), ramgate.note_start()
check("막 나간 일이 둘이면 기다림", ramgate.check(ttl=0)[0] == "warn")
ramgate.note_end(a)
ramgate.note_end(b)
ramgate.note_end(b)
check("둘 다 끝나면 바로 여유", ramgate.check(ttl=0)[0] == "ok" and not ramgate._starts)

print("2. 나누는 사이 취소한 일은 줄에 다시 서지 않는다")
eid = st.add_entry("보고서 정리", "web")
jid = st.add_job(eid, "보고서 정리", "보고서 정리", "작업실", [])
seen = st.job


def late(i):
    got = seen(i)
    st.update_job(i, status="canceled")   # 상태를 읽은 바로 뒤에 취소를 눌렀다
    return got


worker.Worker._queue_job(types.SimpleNamespace(store=types.SimpleNamespace(job=late, update_job=st.update_job)), jid)
check("취소한 그대로", seen(jid)["status"] == "canceled")
jid = st.add_job(eid, "표 만들기", "표 만들기", "작업실", [])
worker.Worker._queue_job(types.SimpleNamespace(store=st), jid)
check("그냥 두면 줄에 선다", st.job(jid)["status"] == "queued")

print("3. 프로젝트 이름을 바꾸면 이름으로 적어 둔 것도 함께")
st.db.execute("CREATE TABLE IF NOT EXISTS projects(name TEXT PRIMARY KEY)")
siteopts.save_rules("봄 가게", {"dir": T + "/Work"})
config.save({"perm_projects": {"봄 가게": "read"}, "notify": {"mute": {"projects": ["봄 가게", "다른 것"], "threads": [7]}}})
extend.set_pick("project:봄 가게", "figma", False)
compose.add_snippet(st, "재고 표 갱신해 줘", project="봄 가게")
memsheet.project_add("봄 가게", "글자는 먹색으로 한다")
projectname.rename(st, "봄 가게", "여름 가게")
c = config.get()
check("폴더", siteopts.all_rules() == {"여름 가게": {"dir": os.path.realpath(T + "/Work")}})
check("권한", c["perm_projects"] == {"여름 가게": "read"})
check("알림 끄기", c["notify"]["mute"] == {"projects": ["다른 것", "여름 가게"], "threads": [7]})
check("MCP", list(c["job_kit"]["mcp_pick"]) == ["project:여름 가게"])
check("저장한 부탁", [x["project"] for x in compose.snippets(st)] == ["여름 가게"])
text = memsheet.project_text("여름 가게")
check("기억", "먹색" in text and "봄 가게" not in text and not os.path.exists(memsheet.proj_path("봄 가게")))

print("4. 있는 이름으로 바꾸면(합치기) 그 이름의 것이 이기고, 권한은 좁은 쪽, 기억은 둘 다")
st.x("INSERT INTO projects(name) VALUES('가게')")
siteopts.save_rules("가게", {"color": "blue"})
siteopts.save_rules("여름 가게", {"color": "red"})
config.save({"perm_projects": {"여름 가게": "super", "가게": "basic"}})
memsheet.project_add("가게", "사진은 정사각형")
projectname.rename(st, "여름 가게", "가게")
check("규칙", siteopts.all_rules()["가게"]["color"] == "blue" and siteopts.all_rules()["가게"]["dir"])
check("권한이 넓어지지 않음", config.get()["perm_projects"] == {"가게": "basic"})
text = memsheet.project_text("가게")
check("기억 둘 다", "먹색" in text and "정사각형" in text)
config.save({"perm_level": "basic", "perm_projects": {"옛": "super"}})
projectname.rename(st, "옛", "가게")
check("정한 것이 없던 쪽도 넓어지지 않음", config.get()["perm_projects"] == {"가게": "basic"})

print("5. 대소문자만 바꿔도 기억이 남는다")
memsheet.project_add("shop", "배송은 금요일")
projectname.rename(st, "shop", "SHOP")
check("기억", "금요일" in memsheet.project_text("SHOP") and "SHOP.md" in os.listdir(os.path.dirname(memsheet.proj_path("SHOP"))))

print("\n모두 통과: %d개" % check.n)
