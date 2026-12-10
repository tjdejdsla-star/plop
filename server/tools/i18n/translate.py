# -*- coding: utf-8 -*-
"""사전(locales/<언어>.json)의 빈 칸을 AI 로 채운다 (i18n-1210).

    python3 -I tools/i18n/translate.py en [--src locales/_source.json] [--api http://127.0.0.1:8787/v1] [--batch 120] [--miss]

- plop 의 OpenAI 호환 주소(/v1, brain.py)를 부른다. 다른 OpenAI 호환 주소도 된다(PLOP_I18N_KEY 로 열쇠).
- 이미 있는 옮김은 두고 빈 것만. 한 묶음 끝날 때마다 파일에 써서 끊겨도 이어 간다.
- --miss: 진짜 plop 이 못 옮긴 글(GET /internal/i18n)도 원문에 더해 채운다.
- 용어는 locales/_glossary.json(원문 → 옮김)을 따르게 한다.
"""
import json, os, re, sys, time, urllib.request

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
HOLE = re.compile(r"\{\d+\}")
NAMES = {"en": "English", "ja": "Japanese", "zh": "Simplified Chinese", "es": "Spanish", "de": "German", "fr": "French"}

GUIDE = """You translate the user interface text of plop, an app that lets one person hand off work in one line to AI agents
(Claude, Gemini, Codex, local models) running on their own Mac, and then just check the results from an iPhone, Mac or the web.
Translate each Korean string into {name}.

Rules
- Natural, concise app copy in the style of Apple's own apps: plain words, sentence case, no exclamation marks, no emoji.
- Korean UI text is polite (해요체). Use a friendly, calm, direct tone. Address the user as "you" only when needed.
- The app name is always lowercase "plop". Keep Claude, Gemini, Codex, Mac, iPhone, GitHub, TestFlight and other names as they are.
- Keep every placeholder like {{1}} {{2}} exactly, the same count, placed where the sentence needs it. Keep code, paths, file names,
  commands, URLs, JSON keys, markdown and HTML tags, line breaks and leading "- " bullets as they are.
- When a string counts something with a placeholder (e.g. "{{1}}개", "{{1}}분"), answer an object {{"one": "...", "other": "..."}}
  for singular/plural. Otherwise answer a plain string.
- Fragments (a single word, a phrase that ends mid-sentence, a label) stay fragments; translate them so they still work in that spot.
- Strings written in the plain "-다" style are instructions for an AI model. Translate them as clear instructions to an AI.
- Use these terms consistently: {glossary}

Answer with one JSON object only: {{"<id>": <translation>, ...}} using the ids given. No other text."""


def call(api, key, system, user, model):
    body = {"model": model, "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
            "temperature": 0.2, "response_format": {"type": "json_object"}}
    req = urllib.request.Request(api.rstrip("/") + "/chat/completions", data=json.dumps(body).encode("utf-8"),
                                 headers={"Content-Type": "application/json", "X-LLM-Client": "plop-i18n",
                                          **({"Authorization": "Bearer " + key} if key else {})})
    with urllib.request.urlopen(req, timeout=900) as r:
        d = json.loads(r.read().decode("utf-8"))
    txt = d["choices"][0]["message"]["content"]
    with open(os.path.join(HERE, "locales", "_last-answer.txt"), "w", encoding="utf-8") as f:
        f.write(txt)
    m = re.search(r"\{.*\}", txt, re.S)
    got = json.loads(m.group(0) if m else txt)
    if isinstance(got, dict) and len(got) == 1 and isinstance(next(iter(got.values())), dict) and not str(next(iter(got))).startswith("s"):
        got = next(iter(got.values()))   # {"translations": {...}} 처럼 한 겹 싼 답
    return got


def ok_value(k, v):
    if isinstance(v, dict):
        vals = [x for x in (v.get("one"), v.get("other")) if isinstance(x, str)]
        if not vals:
            return False
    elif isinstance(v, str):
        vals = [v]
    else:
        return False
    want = sorted(set(HOLE.findall(k)))
    return all(sorted(set(HOLE.findall(x))) == want and x.strip() and not re.search(r"[가-힣]{2,}", x) for x in vals)


def merge(code):
    """<언어>.part*.json 을 <언어>.json 에 합친다."""
    dst_p = os.path.join(HERE, "locales", code + ".json")
    dst = json.load(open(dst_p, encoding="utf-8"))
    n = 0
    for f in sorted(os.listdir(os.path.join(HERE, "locales"))):
        if f.startswith(code + ".part") and f.endswith(".json"):
            for k, v in json.load(open(os.path.join(HERE, "locales", f), encoding="utf-8")).get("strings", {}).items():
                if k not in dst["strings"]:
                    dst["strings"][k] = v
                    n += 1
    dst["strings"] = dict(sorted(dst["strings"].items()))
    json.dump(dst, open(dst_p, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("합침 %d → %s" % (n, dst_p))


def main():
    if "--merge" in sys.argv:
        return merge(sys.argv[1])
    code = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("--") else "en"
    arg = lambda n, d: sys.argv[sys.argv.index(n) + 1] if n in sys.argv else d
    src_p = arg("--src", os.path.join(HERE, "locales", "_source.json"))
    dst_p = os.path.join(HERE, "locales", code + ".json")
    api = arg("--api", os.environ.get("PLOP_I18N_API", "http://127.0.0.1:8787/v1"))
    model = arg("--model", "plop")
    batch = int(arg("--batch", "120"))
    limit = int(arg("--limit", "0"))
    src = json.load(open(src_p, encoding="utf-8"))
    if "--miss" in sys.argv:
        try:
            with urllib.request.urlopen(api.rsplit("/v1", 1)[0] + "/internal/i18n", timeout=20) as r:
                for k in json.loads(r.read().decode("utf-8")).get("miss", {}):
                    src.setdefault(k, {"where": ["miss"], "kind": "miss"})
        except Exception as e:
            print("못 옮긴 글 목록을 못 받았어요:", e)
    try:
        dst = json.load(open(dst_p, encoding="utf-8"))
    except Exception:
        dst = {"_meta": {"lang": code, "name": NAMES.get(code, code), "source": "ko"}, "strings": {}}
    strings = dst.setdefault("strings", {})
    try:
        gl = json.load(open(os.path.join(HERE, "locales", "_glossary.json"), encoding="utf-8")).get(code, {})
    except Exception:
        gl = {}
    system = GUIDE.format(name=NAMES.get(code, code), glossary="; ".join("%s = %s" % kv for kv in gl.items()) or "(none)")
    todo = [k for k in src if k not in strings]
    part = arg("--part", "")          # "0/2" 처럼 나눠 둘을 함께 돌릴 때. 결과는 <언어>.part0.json, 끝나면 --merge
    if part:
        i0, n0 = (int(x) for x in part.split("/"))
        todo = todo[i0::n0]
        dst_p = os.path.join(HERE, "locales", "%s.part%d.json" % (code, i0))
        try:
            strings.update(json.load(open(dst_p, encoding="utf-8")).get("strings", {}))
            todo = [k for k in todo if k not in strings]
        except Exception:
            pass
    if limit:
        todo = todo[:limit]
    print("채울 것 %d / 원문 %d" % (len(todo), len(src)))
    key = os.environ.get("PLOP_I18N_KEY", "")
    done = bad = 0
    for i in range(0, len(todo), batch):
        part = todo[i:i + batch]
        ids = {"s%d" % j: k for j, k in enumerate(part)}
        user = "Strings (id → Korean, with where it appears):\n" + json.dumps(
            {sid: {"ko": k, "at": (src[k].get("where") or [""])[0]} for sid, k in ids.items()}, ensure_ascii=False, indent=0)
        for attempt in range(3):
            try:
                got = call(api, key, system, user, model)
                break
            except Exception as e:
                print("  다시 시도 (%s)" % type(e).__name__)
                time.sleep(10 * (attempt + 1))
        else:
            print("  이 묶음은 건너뜀")
            continue
        for sid, k in ids.items():
            v = got.get(sid)
            if ok_value(k, v):
                strings[k] = v
                done += 1
            else:
                bad += 1
        dst["strings"] = dict(sorted(strings.items()))
        tmp = dst_p + ".tmp"
        json.dump(dst, open(tmp, "w", encoding="utf-8"), ensure_ascii=False, indent=1)
        os.replace(tmp, dst_p)
        print("  %d/%d 채움 (맞지 않아 뺀 것 %d)" % (min(i + batch, len(todo)), len(todo), bad), flush=True)
    print("끝: 채움 %d, 뺀 것 %d → %s" % (done, bad, dst_p))


if __name__ == "__main__":
    main()
