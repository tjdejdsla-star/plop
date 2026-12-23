#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""한 줄 나누기 시험용 가짜 Claude: fake_claude.py 를 그대로 부르고, 나누기 답에 주제=·줄=·목적= 표시를 얹는다.
대화를 줄로 묶는 물음("갈래별로 묶는 역할")에는 직접 답한다."""
import json, os, re, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
data = sys.stdin.read()
a = sys.argv[1:]
prompt = data if data.strip() else (a[a.index("-p") + 1] if "-p" in a else "")
if "갈래별로 묶는 역할" in prompt:
    items = []
    for m in re.finditer(r"^  (\d+): (.*?) / ", prompt, re.M):
        tid, me = int(m.group(1)), m.group(2)
        k = re.search(r"묶음=(\w+)", me)
        if k and k.group(1) == "new":
            items.append({"id": tid, "line": "new", "title": "날씨 이야기", "project": ""})
        elif k and k.group(1).isdigit():
            items.append({"id": tid, "line": int(k.group(1))})
        else:
            items.append({"id": tid, "line": None})
    U = {"input_tokens": 10, "output_tokens": 5}
    print(json.dumps({"type": "result", "subtype": "success", "is_error": False, "result": json.dumps({"items": items}, ensure_ascii=False), "usage": U, "total_cost_usd": 0.001, "duration_ms": 100, "num_turns": 1}, ensure_ascii=False))
    sys.exit(0)
p = subprocess.run([sys.executable, os.path.join(HERE, "fake_claude.py")] + a, input=data, capture_output=True, text=True)
out = p.stdout
if "열린 줄:" in prompt and "items" in out:
    lines = []
    handed = re.findall(r"^- (.+)$", prompt.split("맡기기로 한 일]\n")[1].split("\n(")[0], re.M) if "맡기기로 한 일]\n" in prompt else []   # 대화 AI 가 풀어 쓴 줄도 읽는다
    for ln in out.splitlines():
        try:
            ev = json.loads(ln)
        except ValueError:
            lines.append(ln); continue
        if ev.get("type") == "result" and "items" in str(ev.get("result")):
            body = re.sub(r"^```json\n|\n```$", "", ev["result"])
            d = json.loads(body)
            for n, it in enumerate(d["items"]):
                raw = it.get("raw", "") + (" " + handed[n] if n < len(handed) else "")
                for key, field in (("주제", "topic"), ("목적", "topic_about")):
                    m = re.search(key + r"=(\S+)", raw)
                    if m:
                        it[field] = m.group(1)
                if "바로잡음" in raw and it.get("amends"):
                    it["correct"] = True   # 1.16.12 바로잡는 말
                m = re.search(r"줄=(\d+)", raw)
                if m and re.search(r"L%s \[" % m.group(1), prompt):
                    it["line"] = int(m.group(1))
            ev["result"] = "```json\n" + json.dumps(d, ensure_ascii=False) + "\n```"
            ln = json.dumps(ev, ensure_ascii=False)
        lines.append(ln)
    out = "\n".join(lines) + "\n"
sys.stdout.write(out)
sys.stderr.write(p.stderr)
sys.exit(p.returncode)
