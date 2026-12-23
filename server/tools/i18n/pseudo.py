# -*- coding: utf-8 -*-
"""가짜 언어 사전 만들기 (점검용, 608-1211).

    python3 -I tools/i18n/pseudo.py [plop 폴더]          # locales/xx.json 만들기
    python3 -I tools/i18n/pseudo.py [plop 폴더] --off    # 점검 끝나면 지우기

영어 사전(locales/en.json)의 모든 원문을 '［Ŧĥîš îš ~~~］' 처럼 꾸민 글로 옮긴 가짜 언어 xx 를 만든다.
- 화면에서 ［ ］ 없이 한국어가 그대로 보이면 사전을 거치지 않는 글(빠진 원문)이에요.
- 글이 30% 남짓 길어지니, 잘리거나 겹치는 자리(긴 언어에서 깨질 곳)가 보여요.
- {1} 같은 자리와 단수·복수({"one","other"}) 꼴은 그대로 둬요.
보는 법: 웹 http://127.0.0.1:8787/?lang=xx , 서버 답은 X-Plop-Lang: xx 머리(끝나면 ko 로 한 번 더 보내 기억을 되돌릴 것).
빠진 원문 목록: GET /internal/i18n. 파일이 있는 동안은 언어 목록에도 'xx' 가 보이니 점검이 끝나면 --off.
"""
import json
import os
import re
import sys

ACC = str.maketrans("aceinosuyACEINOSUYTth", "áçéîñöšüýÁÇÉÎÑÖŠÜÝŦŧĥ")
HOLE = re.compile(r"(\{\d+\})")


def fake(s):
    parts = HOLE.split(str(s))
    body = "".join(p if HOLE.fullmatch(p) else p.translate(ACC) for p in parts)
    pad = "~" * max(2, len(str(s)) * 3 // 10)
    return "［" + body + " " + pad + "］"


def main(argv):
    args = [a for a in argv if not a.startswith("--")]
    plop = os.path.abspath(args[0] if args else os.path.join(os.path.dirname(__file__), "..", ".."))
    out = os.path.join(plop, "locales", "xx.json")
    if "--off" in argv:
        if os.path.exists(out):
            os.remove(out)
            print("지웠어요:", out)
        else:
            print("없어요:", out)
        return 0
    with open(os.path.join(plop, "locales", "en.json"), encoding="utf-8") as f:
        en = json.load(f).get("strings") or {}
    strings = {}
    for k, v in en.items():
        strings[k] = {n: fake(x) for n, x in v.items()} if isinstance(v, dict) else fake(v)
    doc = {"_meta": {"lang": "xx", "name": "가짜(점검용)", "source": "ko", "pseudo": True}, "strings": strings}
    tmp = out + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(doc, f, ensure_ascii=False, indent=1)
    os.replace(tmp, out)
    print("만들었어요: %s (%d개). 점검이 끝나면 --off 로 지워 주세요." % (out, len(strings)))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
