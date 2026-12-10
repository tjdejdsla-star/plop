# -*- coding: utf-8 -*-
"""앱(아이폰·맥) String Catalog(.xcstrings)의 영어 칸을 plop 공용 사전으로 채운다 (i18n-1210).

    python3 -I tools/i18n/xcstrings.py <Localizable.xcstrings> [en] [--dry]

- 원문(한국어 열쇠)의 %@ %lld %d %.1f 같은 자리를 {1} {2} 로 바꿔 locales/<언어>.json 에서 찾고, 찾으면 원래 자리 표시로 되돌려 넣는다.
- 사전에 {"one","other"} 로 있으면 xcstrings 의 plural 갈래로 넣는다.
- 이미 사람이 채운 칸(state translated)은 두고, 빈 칸만. 못 찾은 열쇠는 locales/_app-miss.json 에 적어
  translate.py --src locales/_app-miss.json 으로 채운 뒤 다시 돌리면 된다.
"""
import json, os, re, sys

HERE = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SPEC = re.compile(r"%(?:\d+\$)?[-+ #0]*\d*(?:\.\d+)?(?:ll|l|h)?[@dDuUxXoOfFeEgGcsS]")


def to_canon(key):
    specs = []

    def rep(m):
        specs.append(m.group(0))
        return "{%d}" % len(specs)
    return SPEC.sub(rep, key.replace("%%", "\x01")).replace("\x01", "%"), specs


def from_canon(text, specs):
    text = text.replace("%", "%%")
    return re.sub(r"\{(\d+)\}", lambda m: (re.sub(r"^%", "%%%s$" % m.group(1), specs[int(m.group(1)) - 1])
                                            if len(specs) > 1 else specs[0]) if int(m.group(1)) <= len(specs) else m.group(0), text)


def main():
    path = sys.argv[1]
    code = sys.argv[2] if len(sys.argv) > 2 and not sys.argv[2].startswith("--") else "en"
    cat = json.load(open(os.path.join(HERE, "locales", code + ".json"), encoding="utf-8"))["strings"]
    xc = json.load(open(path, encoding="utf-8"))
    filled, miss = 0, {}
    for key, ent in xc.get("strings", {}).items():
        if not re.search(r"[가-힣]", key):
            continue
        loc = ent.setdefault("localizations", {})
        cur = loc.get(code, {})
        if (cur.get("stringUnit") or {}).get("state") == "translated" or cur.get("variations"):
            continue
        canon, specs = to_canon(key)
        v = cat.get(canon)
        if v is None:
            miss[canon] = {"where": ["app:" + os.path.basename(path)], "kind": "app"}
            continue
        if isinstance(v, dict) and specs:
            loc[code] = {"variations": {"plural": {k: {"stringUnit": {"state": "translated", "value": from_canon(v[k], specs)}}
                                                   for k in ("one", "other") if v.get(k)}}}
        else:
            val = v.get("other") if isinstance(v, dict) else v
            loc[code] = {"stringUnit": {"state": "translated", "value": from_canon(val, specs)}}
        filled += 1
    if "--dry" not in sys.argv:
        json.dump(xc, open(path, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
        json.dump(miss, open(os.path.join(HERE, "locales", "_app-miss.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    print("채움 %d, 사전에 없음 %d (locales/_app-miss.json)" % (filled, len(miss)))


if __name__ == "__main__":
    main()
