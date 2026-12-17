#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""시안 고르기 시험용 가짜 claude (1.16). 시안 안내가 붙은 일은 시안 파일을 만들고, 나머지는 fake_claude.py 로 넘긴다."""
import json, os, re, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))
a = sys.argv[1:]
prompt = sys.stdin.read()
fmt = a[a.index("--output-format") + 1] if "--output-format" in a else ""
U = {"input_tokens": 10, "output_tokens": 200, "cache_read_input_tokens": 3000, "cache_creation_input_tokens": 400}


def out(o):
    sys.stdout.write(json.dumps(o, ensure_ascii=False) + "\n")
    sys.stdout.flush()


def delegate(post=None):
    p = subprocess.run([sys.executable, HERE + "/fake_claude.py"] + a, input=prompt, capture_output=True, text=True)
    lines = p.stdout.splitlines()
    for ln in lines:
        if post:
            ln = post(ln)
        sys.stdout.write(ln + "\n")
    sys.stdout.flush()
    sys.exit(p.returncode)


if fmt == "json" and "<<<PLAN" not in prompt:   # 나누기: "drafts=N" 이 원문에 있으면 나누기 AI 가 drafts 를 적은 것처럼
    def post(ln):
        o = json.loads(ln)
        if o.get("type") == "result":
            body = o["result"].strip().strip("`").replace("json\n", "", 1)
            d = json.loads(body)
            for it in d["items"]:
                m = re.search(r"drafts=(\d)", it["raw"])
                if m:
                    it["drafts"] = int(m.group(1))
            o["result"] = json.dumps(d, ensure_ascii=False)
        return json.dumps(o, ensure_ascii=False)
    delegate(post)
work = fmt == "stream-json" and "--include-partial-messages" not in a and "가벼운 부탁 안내" not in " ".join(a)
with open("drafts-prompts.log", "a") as f:
    if work:
        f.write(json.dumps({"guide": "[시안 " in prompt and "개로 만들기]" in prompt, "pick": "[시안 고름]" in prompt,
                            "again": "[시안 다시]" in prompt, "head": prompt[:80]}, ensure_ascii=False) + "\n")
m_id = re.search(r"플롭-(\d+)-시안", prompt) or re.search(r"플롭-(\d+)-최종", prompt)
if not work or not m_id or not re.search(r"\[시안 (고름|다시)\]|개로 만들기\]", prompt):
    delegate()
jid = m_id.group(1)
os.makedirs("_AI작업실/drafts", exist_ok=True)
out({"type": "system", "subtype": "init", "session_id": "sess-drafts-%s" % jid})
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[단계 1]"}]}})
time.sleep(0.2)
lines = []
if "[시안 고름]" in prompt:
    key = re.search(r"고른 시안: ([A-Z]) 「", prompt).group(1)
    fn = "_AI작업실/drafts/플롭-%s-최종-포스터.html" % jid
    open(fn, "w").write("<!doctype html><p>최종 %s</p>" % key)
    tail = "요약: %s안으로 마무리했어요.%s\n파일: %s" % (key, " (덧붙인 말 반영)" if "덧붙인 말:" in prompt else "", fn)
else:
    if "[시안 다시]" in prompt:
        keys = re.search(r"새 시안의 글자는 ([A-Z, ]+) 를", prompt).group(1).replace(" ", "").split(",")
    else:
        n = int(re.search(r"\[시안 (\d)개로 만들기\]", prompt).group(1))
        keys = "ABCDE"[:n]
    for k in keys:
        fn = "_AI작업실/drafts/플롭-%s-시안%s-안.html" % (jid, k)
        open(fn, "w").write("<!doctype html><h1>시안 %s</h1>" % k)
        lines.append("시안: %s | %s안 이름 | %s안은 이렇게 달라요 | %s" % (k, k, k, fn))
    if "빼먹기" in prompt:
        lines.append("시안: Z | 없는 파일 | 없음 | _AI작업실/drafts/없음.html")
    tail = "\n".join(lines) + "\n요약: 시안 %d개를 만들었어요.\n파일: %s\n내가 할 일: 시안 보고 하나 고르기 | 시안을 골라 주세요." % (len(keys), lines[0].split(" | ")[-1])
out({"type": "assistant", "message": {"content": [{"type": "text", "text": "[검토]"}]}})
out({"type": "result", "subtype": "success", "is_error": False, "session_id": "sess-drafts-%s" % jid,
     "result": "다 했습니다.\n\n" + tail, "usage": U, "total_cost_usd": 0.1, "duration_ms": 900, "num_turns": 2})
