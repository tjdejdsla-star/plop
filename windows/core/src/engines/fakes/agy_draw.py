#!/usr/bin/env python3
"""그림 하나를 만드는 가짜 agy. 부를 때마다 $PLAN 의 첫 단계대로 한다: ok 면 그림을 만들고, no 면 도구 없이 거절하고, 아니면 그 글이 도구의 오류다."""
import json
import os
import sys
import time

if not sys.argv[1].startswith("--print="):
    sys.exit()
with open(os.environ["PLAN"]) as f:
    plan = json.load(f)
step = plan["steps"].pop(0)
plan["seen"].append(sys.argv[1:])
with open(os.environ["PLAN"], "w") as f:
    json.dump(plan, f)
room = "c%d" % os.getpid()


def say(event, **more):
    print(json.dumps({"event": event, **more}), flush=True)


def tool(state, **info):
    say("step_update", step_update={"step_type": "tool", "tool_name": "generate_image", "step_index": 1, "state": state, "tool_info": info})


say("init", conversation_id=room)
if step == "no":
    say("result", result={"status": "SUCCESS", "response": "This request goes against the safety policy."})
    sys.exit()
tool("ACTIVE", parameters={"ImageName": "a"})
if step == "ok":
    made = os.path.expanduser("~/.gemini/antigravity-cli/brain/" + room)
    os.makedirs(made)
    with open(made + "/a_1.jpg", "wb") as f:
        f.write(b"pic%d" % len(plan["seen"]))
    tool("DONE")
    time.sleep(30)
tool("ERROR", error={"message": step})
say("result", result={"status": "SUCCESS", "response": "끝"})
