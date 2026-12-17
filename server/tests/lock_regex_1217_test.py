#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""12-17 점검 치명 1~3 이 다시 생기지 않게 막는 시험 (서버를 띄우지 않는다).
1) talkroute: 자기 lock 을 쥔 채 store 를 부르지 않는다(store.lock → changed() → _settle 과 엇갈려 교착).
2) route·askmany: 빈칸 없는 긴 덩어리에서 정규식이 1초 안에 끝난다(옛 식은 250자에 2분 넘게 안 끝남).
python3 tests/lock_regex_1217_test.py"""
import ast, os, re, sys, time

HUB = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
bad = []


def check(name, ok):
    print(("ok  " if ok else "FAIL") + " " + name)
    if not ok:
        bad.append(name)


# 1) talkroute.install 안 `with lock:` 몸통에 store.* 부름이 없어야 한다
tree = ast.parse(open(os.path.join(HUB, "talkroute.py"), encoding="utf-8").read())
inst = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == "install")
hits = []
for w in ast.walk(inst):
    if isinstance(w, ast.With) and any(isinstance(i.context_expr, ast.Name) and i.context_expr.id == "lock" for i in w.items):
        for n in ast.walk(w):
            if isinstance(n, ast.Attribute) and isinstance(n.value, ast.Name) and n.value.id == "store":
                hits.append(n.lineno)
check("talkroute lock 안에서 store 를 부르지 않음 %s" % hits, not hits)


# 2) 정규식 시간: 파일 맨 위 상수만 꺼내 컴파일한다(모듈을 불러오지 않음)
def consts(path, names):
    ns = {"re": re}
    for n in ast.parse(open(path, encoding="utf-8").read()).body:
        if isinstance(n, ast.Assign) and any(getattr(t, "id", None) in names for t in n.targets):
            exec(compile(ast.Module([n], []), path, "exec"), ns)
    return ns


r = consts(os.path.join(HUB, "route.py"), ["_P", "_TO"])
a = consts(os.path.join(HUB, "askmany.py"), ["_R", "_ASK", "_ANS", "_V", "_GAP", "_AI", "_BOTH_H", "_ALL_H", "_ALL_H2", "_BOTH", "_ALL"])
pats = [re.compile(v, re.I) for v in r["_P"].values()] + [re.compile("클로드" + r["_TO"], re.I), a["_BOTH"], a["_ALL"]]
for text in ["논문" + "가" * 3000, "그림" + "a" * 3000, "클로드로" + "x" * 3000, "둘 다한테" + "가" * 3000,
             "모든 AI 모두에게" + "나" * 3000, "https://" + "ab" * 2000, " " * 3000 + "논문" + " " * 3000]:
    t = time.time()
    for p in pats:
        p.search(text)
    check("정규식 %r… %d자 %.3f초" % (text[:6], len(text), time.time() - t), time.time() - t < 1.0)

# 3) 뜻은 그대로: 대표 글이 예전처럼 걸린다
kinds = lambda s: [k for k, v in r["_P"].items() if re.search(v, s, re.I)]
check("논문 요약 → longread", "longread" in kinds("이 논문 좀 요약해 줘"))
check("포스터 그려 → media", "media" in kinds("포스터 하나 크게 그려 줘"))
check("공문 초안 → write", "write" in kinds("공문 초안 좀 써 줘"))
check("폴더 정리 → files", "files" in kinds("다운로드 폴더 싹 정리해"))
check("클로드로 해 줘", bool(re.search("클로드" + r["_TO"], "클로드로 이거 좀 해 줘")))
check("둘 다한테 물어봐", bool(a["_BOTH"].search("둘 다한테 이거 물어봐")))

print("모두 통과" if not bad else "실패 %d" % len(bad))
sys.exit(1 if bad else 0)
