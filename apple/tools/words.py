#!/usr/bin/env python3
"""화면에 보이는 말을 모아 사전(String Catalog)을 짓는다. tools/build.sh 가 짓기 전에 부른다.

    tools/words.py          사전을 새로 짓고, 영어가 없는 말과 이제 쓰지 않는 말을 알려 준다
    tools/words.py check    짓지 않고 알려 주기만 한다. 빠진 것이 있으면 1 로 끝난다

코드에는 say("한국어") 로 적고, 영어는 Plop/Words/<기능>.json 에 {"한국어": "English"} 로 적는다.
말 속의 값은 사전에서 글이면 %@, 정수면 %lld 이다. say("\\(n)개") 의 이름은 "%lld개".
영어에서 값의 차례가 바뀌면 %2$lld, %1$@ 처럼 번호를 붙인다.
하나와 여럿이 다르면 {"%lld개": {"one": "%lld item", "other": "%lld items"}} 로 적는다.
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
# 사전 하나에 실리는 코드의 자리와, 영어를 적어 둔 파일
BOOKS = {
    "PlopData": (["Plop/Sources/PlopData"], ["PlopData"]),
    "PlopStore": (["Plop/Sources/PlopStore"], ["PlopStore"]),
    "PlopGlance": (["Plop/Sources/PlopGlance"], ["PlopGlance"]),
    "PlopScreens": (["Plop/Sources/PlopScreens", "Mac", "iPhone/App"], None),
}
VALUE = r"%(?:\d+\$)?(?:@|lld|lf|\.\df)"


def said(text):
    """say("…") 안의 말. 값이 끼어 있는 자리는 None 으로 가른다."""
    text = re.sub(r"^\s*//.*$", "", text, flags=re.M)
    for start in re.finditer(r'\bsay\(\s*"(?!"")', text):
        i, part, parts = start.end(), "", []
        while text[i] != '"':
            if text[i] != "\\":
                part += text[i]
                i += 1
            elif text[i + 1] == "(":
                depth, i = 1, i + 2
                while depth:
                    depth += {"(": 1, ")": -1}.get(text[i], 0)
                    i += 1
                parts += [part, None]
                part = ""
            else:
                part += {"n": "\n", "t": "\t"}.get(text[i + 1], text[i + 1])
                i += 2
        yield parts + [part]


def shape(parts):
    return re.compile("".join(VALUE if p is None else re.escape(p.replace("%", "%%")) if None in parts else re.escape(p) for p in parts) + r"\Z")


def unit(value):
    return {"stringUnit": {"state": "translated", "value": value}}


def entry(english):
    if isinstance(english, dict):
        return {"localizations": {"en": {"variations": {"plural": {k: unit(v) for k, v in english.items()}}}}}
    return {"localizations": {"en": unit(english)}}


def book(name, places, files, writes):
    known, missing = {}, []
    names = files or sorted(p.stem for p in (ROOT / "Plop/Words").glob("*.json") if p.stem not in BOOKS)
    for file in names:
        path = ROOT / f"Plop/Words/{file}.json"
        if path.exists():
            known |= json.loads(path.read_text("utf-8"))
    used = {}
    for place in places:
        for file in sorted((ROOT / place).rglob("*.swift")):
            for parts in said(file.read_text("utf-8")):
                pattern = shape(parts)
                found = [k for k in known if pattern.match(k)]
                if found:
                    used |= {k: known[k] for k in found}
                else:
                    missing.append(f"{file.relative_to(ROOT)}: {''.join('…' if p is None else p for p in parts)}")
    if writes:
        path = ROOT / f"Plop/Sources/{name}/Resources/Localizable.xcstrings"
        path.parent.mkdir(parents=True, exist_ok=True)
        strings = {k: entry(used[k]) for k in sorted(used)}
        new = json.dumps({"sourceLanguage": "ko", "strings": strings, "version": "1.0"}, ensure_ascii=False, indent=2) + "\n"
        if not path.exists() or path.read_text("utf-8") != new:
            path.write_text(new, "utf-8")
    for line in sorted(set(missing)):
        print(f"영어 없음  {line}")
    for key in sorted(set(known) - set(used)):
        print(f"안 쓰는 말  {name}: {key}")
    return not missing


if __name__ == "__main__":
    writes = sys.argv[1:] != ["check"]
    results = [book(name, places, files, writes) for name, (places, files) in BOOKS.items()]
    sys.exit(0 if writes or all(results) else 1)
