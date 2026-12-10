"""tidyweek-1210 시험 (AI 안 부름, 진짜 plop 안 건드림). plop 폴더에서: python3 tests/tidyweek_1210_test.py"""
import json, os, sys, tempfile, datetime
HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, HERE)
TMP = tempfile.mkdtemp()
os.environ["HUB_DATA"] = os.path.join(TMP, "data")
os.makedirs(os.environ["HUB_DATA"])
import tidyweek

ok = fail = 0
def check(name, cond):
    global ok, fail
    if cond: ok += 1
    else:
        fail += 1; print("실패:", name)

# 가짜 plop 폴더
root = os.path.join(TMP, "plop")
app = os.path.join(TMP, "plop-ios")
os.makedirs(os.path.join(root, "web")); os.makedirs(os.path.join(app, "App"))
body = "def load(p):\n    x = 1\n    y = x + 2\n    z = y * 3\n    return z\n"
for n in ("a", "b", "c"):
    open(os.path.join(root, n + ".py"), "w").write(body + "import store\n")
open(os.path.join(root, "d.py"), "w").write("import store\nstore.finish_job = 1\n")
for n in ("e", "f", "g"):
    open(os.path.join(root, n + ".py"), "w").write("def install(srv):\n    S = srv.STORE\n    S.finish_job = lambda: 0\n")
open(os.path.join(root, "x.py.bak-1"), "w").write("old")
for i in range(3):
    open(os.path.join(root, "web", "index-%d판-보관.html" % i), "w").write("<p>old</p>")
open(os.path.join(root, "web", "index.html"), "w").write("<button>다시 켜기</button><p>plop 에게 맡기기</p>")
open(os.path.join(app, "App", "V.swift"), "w").write('Text("다시켜기")\nText("plop에게 맡기기")\nText("연결하지 못했습니다")\nText("끝났어요 ·")\nText("끝났어요")\n')
open(os.path.join(app, "App", "V.swift.bak-2"), "w").write('Text("옛날 글입니다")')

conf = {"tidyweek": {"app_dirs": [app]}, "memo": {"on": False}, "judge": {"off": False}}
rep = tidyweek.scan(root, routes=None, full_conf=conf)
by = {}
for i in rep["items"]:
    by.setdefault(i["area"], []).append(i)
txt = json.dumps(rep, ensure_ascii=False)
check("띄어쓰기만 다른 말", any("다시 켜기" in json.dumps(i, ensure_ascii=False) and "다시켜기" in json.dumps(i, ensure_ascii=False) for i in by.get("겹치는 문구", [])))
check("이음표 조각은 같은 말로 안 셈", "끝났어요 ·" not in txt)
check("해요체 아닌 말", "연결하지 못했습니다" in txt)
check("백업 파일 문구는 안 셈", "옛날 글입니다" not in txt)
check("같은 함수 셋", any("load" in i["text"] for i in by.get("합칠 코드", [])))
chains = tidyweek.wrap_chains(root, min_mods=3)
check("감싸기 셈(srv.STORE 별명)", any(c["target"] == "STORE.finish_job" and len(c["mods"]) == 3 for c in chains))
check("꺼 둔 기능", "memo" in rep["facts"]["switched_off"] and "judge" not in rep["facts"]["switched_off"])
check("보관 화면", rep["facts"]["web_kept"] == 3)
check("백업 수", rep["facts"]["bak_n"] == 2)
check("서버 밖이면 안 쓰는 기능 칸 없음", "안 쓰는 기능" not in by or all("모으는" not in i["text"] for i in by["안 쓰는 기능"]))

# 주소 세기
class H: pass
def r_a(h, qs): return {"a": 1}
def r_b(h, qs): return {"b": 1}
def r_state(h, qs): return {}
class Srv:
    ROUTES = [(r"/memos", "GET", r_a), (r"/playground", "GET", r_b), (r"/state", "GET", r_state)]
    H = H
    class Bad(Exception): pass
srv = Srv()
tidyweek.install(srv)
tidyweek.install(srv)   # 두 번 붙여도 한 겹
check("한 겹만 감쌈", getattr(srv.ROUTES[0][2], "_tidy_fn", None) is r_a)
check("늘 불리는 주소는 안 감쌈", srv.ROUTES[2][2] is r_state)
check("감싼 뒤에도 같은 답", srv.ROUTES[0][2](None, {}) == {"a": 1})
tidyweek.flush()
d = json.load(open(os.path.join(os.environ["HUB_DATA"], "route_hits.json")))
today = datetime.date.today().isoformat()
check("하루 횟수 저장", d["days"][today].get("GET /memos") == 1)
n, unused = tidyweek.unused_features(srv.ROUTES)
check("하루치면 판단 안 함(날 수)", n == 1)
# 20일 치를 꾸며 넣기
days = {}
for k in range(20):
    days[(datetime.date.today() - datetime.timedelta(days=k)).isoformat()] = {"GET /memos": 3}
json.dump({"days": days, "since": min(days)}, open(os.path.join(os.environ["HUB_DATA"], "route_hits.json"), "w"))
n, unused = tidyweek.unused_features(srv.ROUTES)
check("4주 안 쓴 기능 찾음", n == 20 and [u["routes"] for u in unused] == [["GET /playground"]])
rep2 = tidyweek.scan(root, routes=srv.ROUTES, full_conf=conf)
check("보고에 안 쓰는 기능", any(i["area"] == "안 쓰는 기능" and i["level"] == "look" and "4주" in i["text"] for i in rep2["items"]))
check("요약", tidyweek.summary(rep2).startswith("정리할 거리"))

print("tidyweek-1210: %d 통과, %d 실패" % (ok, fail))
sys.exit(1 if fail else 0)
