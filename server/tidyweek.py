"""tidyweek-1210 plop 대청소 점검: plop 이 자기 코드·화면·기능을 훑어 정리할 거리를 찾는다(읽기만, 고치기·지우기 없음).

찾는 것
1. 안 쓰는 기능: 주소(ROUTES)마다 불린 횟수를 하루 단위로 세어(data/route_hits.json) 4주 동안 한 번도 안 불린 기능 묶음.
   모은 날이 14일이 안 되면 "모으는 중"으로만 적는다. 꺼 둔 설정(off/on false)도 함께.
2. 겹치는 문구: 앱(Swift)·웹 화면의 한글 문구 가운데 띄어쓰기·문장부호만 다른 같은 말, 해요체가 아닌 말(~습니다·~십시오).
3. 합칠 코드: 여러 파일에 똑같이 들어 있는 함수, 한 함수를 여러 조각이 겹겹이 감싼 것.
4. 쌓인 찌꺼기: 고치기 전 백업(*.bak*), 보관 화면, 낡은 사본 폴더.
5. 일하는 법: 일 종류마다 못 한 것·다시 한 일·실패한 명령(evolve.facts, 관리자 plop 만). 월요일 검토가 여기서 바꿔 볼 것을 고르고 evolve 가 시험한다.

쓰는 곳: 월요일 점검(harness-check check.py)이 scan() 을 불러 같은 보고서에 '대청소' 칸으로 싣고, 같은 AI 검토가 정리 제안을 고른다.
혼자 돌리기: python3 tidyweek.py [--json]
끄기: config "tidyweek": {"off": true} (세기도 멈춤). 앱 원본 자리: config tidyweek.app_dirs (기본 ../hub-ios 가 있으면 그것)
"""
import oops  # c1-1210
import safefile  # a1-1210
import ast
import datetime
import hashlib
import json
import os
import re
import sys
import threading
import time

try:   # 설정 한 칸 읽기는 config.section 하나로 (모듈마다 같은 _conf 를 따로 두지 않음)
    from config import section as _section
except Exception:
    def _section(name):
        return {}

HERE = os.path.dirname(os.path.abspath(__file__))
V = 1
WINDOW_DAYS = 28
MIN_DAYS = 14
SKIP_DIRS = {"__pycache__", "data", "build", ".build", "DerivedData", "node_modules", ".git", "old", "tests", "fonts"}
SKIP_NAME = re.compile(r"\.bak|보관|backup|\.orig\b|-old\b", re.I)
# 세지 않는 주소(늘 불리거나 사람이 쓰는 기능이 아닌 것)
QUIET_ROUTES = re.compile(r"^/(internal|health|state|events|status|fonts|index|tidyweek|$)")


def _data_dir():
    return os.environ.get("HUB_DATA") or os.path.join(HERE, "data")


def _conf():
    return _section("tidyweek")


# ------------------------------------------------------------------ 1. 주소 세기
_hits = {}
_lock = threading.Lock()
_started = [False]


def _hits_path():
    return os.path.join(_data_dir(), "route_hits.json")


def _load_hits():
    try:
        with open(_hits_path(), encoding="utf-8") as f:
            d = json.load(f)
        return d if isinstance(d, dict) else {}
    except (OSError, ValueError):
        return {}


def flush():
    with _lock:
        if not _hits:
            return
        add = dict(_hits)
        _hits.clear()
    d = _load_hits()
    day = datetime.date.today().isoformat()
    days = d.setdefault("days", {})
    today = days.setdefault(day, {})
    for k, n in add.items():
        today[k] = today.get(k, 0) + n
    keep = sorted(days)[-(WINDOW_DAYS + 7):]
    d["days"] = {k: days[k] for k in keep}
    d.setdefault("since", day)
    try:
        safefile.write_json(_hits_path(), d)
    except OSError:
        pass


def _count(key):
    with _lock:
        _hits[key] = _hits.get(key, 0) + 1


def _wrap(key, fn):
    def counted(*a, **kw):
        _count(key)
        return fn(*a, **kw)
    counted._tidy = True
    counted._tidy_fn = fn
    return counted


def install(srv):
    """맨 끝(memo·judge 뒤)에서 부른다. 그때까지 붙은 주소마다 세기를 감싼다."""
    if _conf().get("off"):
        return
    routes = srv.ROUTES
    for i, item in enumerate(list(routes)):
        try:
            pat, m, fn = item
        except ValueError:
            continue
        if getattr(fn, "_tidy", False) or QUIET_ROUTES.match(pat.replace("\\", "")):
            continue
        routes[i] = (pat, m, _wrap("%s %s" % (m, pat), fn))
    if not _started[0]:
        _started[0] = True

        def loop():
            while True:
                time.sleep(600)
                try:
                    flush()
                except Exception as _oops_e:
                    oops.note(_oops_e)
        threading.Thread(target=loop, daemon=True).start()
        import atexit
        atexit.register(flush)


def _route_owner(fn):
    f = getattr(fn, "_tidy_fn", fn)
    mod = getattr(f, "__module__", "") or ""
    if mod in ("__main__", "server"):
        name = getattr(f, "__name__", "")
        return "server:" + re.sub(r"^(r|i)_", "", name).split("_")[0]
    return mod


def unused_features(routes=None):
    """→ (모은 날 수, [{"owner","routes":[...]}]) 4주 동안 한 번도 안 불린 기능 묶음."""
    d = _load_hits()
    days = d.get("days") or {}
    n_days = len(days)
    seen = set()
    for day in sorted(days)[-WINDOW_DAYS:]:
        seen.update(k for k, v in (days[day] or {}).items() if v)
    if routes is None:
        return n_days, []
    groups = {}
    for item in routes:
        try:
            pat, m, fn = item
        except ValueError:
            continue
        if QUIET_ROUTES.match(pat.replace("\\", "")) or not getattr(fn, "_tidy", False):
            continue
        g = groups.setdefault(_route_owner(fn), {"all": [], "used": 0})
        key = "%s %s" % (m, pat)
        g["all"].append(key)
        if key in seen:
            g["used"] += 1
    out = [{"owner": k, "routes": v["all"]} for k, v in groups.items() if v["all"] and not v["used"]]
    return n_days, sorted(out, key=lambda x: -len(x["routes"]))


def switched_off(conf):
    """config 에서 꺼 둔 기능 이름들."""
    out = []
    for k, v in (conf or {}).items():
        if isinstance(v, dict) and (v.get("off") is True or v.get("on") is False):
            out.append(k)
    return sorted(out)


# ------------------------------------------------------------------ 2. 겹치는 문구
_KO = re.compile(r"[가-힣]")
_STR = re.compile(r'"((?:[^"\\\n]|\\.){2,80})"')
_EDGE = re.compile(r"^[\s.,·!?~…:;\-()\[\]'\"]+|[\s.,·!?~…:;\-()\[\]'\"]+$")
_FORMAL = re.compile(r"(습니다|십시오|하시오|합니까|입니까)[.!?]?$")


def _files(root, exts):
    for dp, dns, fns in os.walk(root):
        dns[:] = [d for d in dns if d not in SKIP_DIRS and not SKIP_NAME.search(d) and not d.endswith((".xcodeproj", ".xcassets"))]
        for fn in fns:
            if fn.endswith(exts) and not SKIP_NAME.search(fn):
                yield os.path.join(dp, fn)


def _read(p, limit=2_000_000):
    try:
        with open(p, encoding="utf-8", errors="replace") as f:
            return f.read(limit)
    except OSError:
        return ""


def _norm_words(s):
    return re.sub(r"[\s.,·!?~…'\"()\[\]:-]+", "", s)


def ui_strings(app_dirs, web_files):
    """→ {"variants": [[모양, ...], ...], "formal": [문구...], "n": 문구 수}"""
    found = {}
    for root in app_dirs:
        for p in _files(root, (".swift",)):
            for m in _STR.finditer(_read(p)):
                s = m.group(1)
                if _KO.search(s) and "\\(" not in s:
                    found.setdefault(s.strip(), set()).add(os.path.relpath(p, root))
    for p in web_files:
        t = _read(p)
        for m in re.finditer(r">([^<>{}\n]{2,80})<|['\"]([^'\"\n]{2,80})['\"]", t):
            s = (m.group(1) or m.group(2) or "").strip()
            if _KO.search(s) and "${" not in s and "%" not in s:
                found.setdefault(s, set()).add(os.path.basename(p))
    groups = {}
    for s in found:
        core = _EDGE.sub("", s)   # 앞뒤 기호·이음표는 이어 붙이는 조각이라 같은 말로 본다
        k = re.sub(r"\s+", "", core)
        if len(k) >= 2 and _KO.search(core):
            groups.setdefault(k, set()).add(core)
    variants = sorted([sorted(v) for v in groups.values() if len(v) > 1], key=lambda v: -len(v))
    formal = sorted({s for s in found if _FORMAL.search(s)})
    return {"variants": variants, "formal": formal, "n": len(found)}


# ------------------------------------------------------------------ 3. 합칠 코드
class _Anon(ast.NodeTransformer):
    """함수 몸통 비교용: 지역 이름·글자를 지워 모양만 남긴다."""
    def visit_Name(self, node):
        return ast.copy_location(ast.Name(id="_", ctx=node.ctx), node)

    def visit_arg(self, node):
        node.arg = "_"
        node.annotation = None
        return node

    def visit_Constant(self, node):
        return ast.copy_location(ast.Constant(value=type(node.value).__name__), node)


def py_dupes(root, min_files=3, min_lines=4):
    """여러 파일에 같은 모양으로 있는 함수 → [{"name","files":[..],"lines":n}]"""
    seen = {}
    for p in _files(root, (".py",)):
        if os.path.dirname(p) != root:
            continue
        try:
            tree = ast.parse(_read(p))
        except (SyntaxError, ValueError):
            continue
        for node in tree.body:
            if not isinstance(node, ast.FunctionDef):
                continue
            lines = (getattr(node, "end_lineno", node.lineno) or node.lineno) - node.lineno + 1
            if lines < min_lines:
                continue
            body = node.body[1:] if (node.body and isinstance(node.body[0], ast.Expr) and isinstance(getattr(node.body[0], "value", None), ast.Constant)) else node.body
            if not body:
                continue
            shape = ast.dump(_Anon().visit(ast.Module(body=[ast.parse(ast.unparse(b)).body[0] for b in body], type_ignores=[])))
            h = hashlib.sha1(shape.encode()).hexdigest()[:12]
            seen.setdefault(h, {"names": set(), "files": set(), "lines": lines})
            seen[h]["names"].add(node.name)
            seen[h]["files"].add(os.path.basename(p))
    out = [{"name": "/".join(sorted(v["names"])), "files": sorted(v["files"]), "lines": v["lines"]}
           for v in seen.values() if len(v["files"]) >= min_files]
    return sorted(out, key=lambda x: (-len(x["files"]), -x["lines"]))


def wrap_chains(root, min_mods=3):
    """다른 모듈의 함수를 바꿔 끼우는 곳(감싸기) → [{"target","mods":[..]}] 한 대상을 여러 조각이 감싼 것."""
    hits = {}
    for p in _files(root, (".py",)):
        if os.path.dirname(p) != root:
            continue
        me = os.path.splitext(os.path.basename(p))[0]
        try:
            tree = ast.parse(_read(p))
        except (SyntaxError, ValueError):
            continue
        alias = {}
        for node in ast.walk(tree):
            if isinstance(node, ast.Import):
                for a in node.names:
                    alias[a.asname or a.name] = a.name
            elif isinstance(node, ast.Assign) and isinstance(node.value, ast.Attribute) and isinstance(node.value.value, ast.Name) \
                    and node.value.value.id in ("srv", "server"):
                for t in node.targets:
                    if isinstance(t, ast.Name):
                        alias[t.id] = "server." + node.value.attr
            elif isinstance(node, ast.Assign) and isinstance(node.value, ast.Tuple):
                for t in node.targets:
                    if isinstance(t, ast.Tuple):
                        for tt, vv in zip(t.elts, node.value.elts):
                            if isinstance(tt, ast.Name) and isinstance(vv, ast.Attribute) and isinstance(vv.value, ast.Name) and vv.value.id in ("srv", "server"):
                                alias[tt.id] = "server." + vv.attr
        for node in ast.walk(tree):
            if not isinstance(node, ast.Assign):
                continue
            targets = []
            for t in node.targets:
                targets += list(t.elts) if isinstance(t, ast.Tuple) else [t]
            for t in targets:
                if isinstance(t, ast.Attribute) and isinstance(t.value, ast.Name):
                    base = alias.get(t.value.id)
                    if not base or base.split(".")[0] == me:
                        continue
                    if t.attr.isupper() or t.attr.startswith("__"):
                        continue   # 설정 값·상수 바꾸기는 감싸기가 아님
                    hits.setdefault("%s.%s" % (base.replace("server.", ""), t.attr), set()).add(me)
    out = [{"target": k, "mods": sorted(v)} for k, v in hits.items() if len(v) >= min_mods]
    return sorted(out, key=lambda x: -len(x["mods"]))


# ------------------------------------------------------------------ 4. 쌓인 찌꺼기
def leftovers(root, app_dirs):
    bak_n, bak_bytes = 0, 0
    for base in [root] + list(app_dirs):
        for dp, dns, fns in os.walk(base):
            dns[:] = [d for d in dns if d not in ("node_modules", ".git", "DerivedData", "build", ".build", "data")]
            for fn in fns:
                if ".bak" in fn or fn.endswith(".orig"):
                    bak_n += 1
                    try:
                        bak_bytes += os.path.getsize(os.path.join(dp, fn))
                    except OSError:
                        pass
    kept = [f for f in os.listdir(os.path.join(root, "web")) if "보관" in f] if os.path.isdir(os.path.join(root, "web")) else []
    parent, name = os.path.dirname(root), os.path.basename(root)
    old = []
    week = time.time() - 7 * 86400
    try:
        for d in os.listdir(parent):
            p = os.path.join(parent, d)
            if d == name or not os.path.isdir(p) or not d.startswith(name + "-"):
                continue
            if not re.search(r"-(v\d|patch|backup|bak|old|copy|사본)", d, re.I):
                continue
            try:
                if os.path.getmtime(p) < week:
                    old.append(d)
            except OSError:
                pass
    except OSError:
        pass
    return {"bak_n": bak_n, "bak_mb": round(bak_bytes / 1048576, 1), "web_kept": len(kept), "old_dirs": sorted(old)}


# ------------------------------------------------------------------ 모아서
def _app_dirs(conf, root=HERE):
    dirs = conf.get("app_dirs")
    if isinstance(dirs, list):
        return [os.path.expanduser(d) for d in dirs if isinstance(d, str) and os.path.isdir(os.path.expanduser(d))]
    if root == HERE:
        try:
            import config
            d = config.app_src_path()
        except Exception:
            d = os.path.normpath(os.path.join(root, "..", "hub-ios"))
    else:
        d = os.path.normpath(os.path.join(root, "..", "hub-ios"))
    return [d] if os.path.isdir(d) else []


def _route_list():
    """서버 안에서 부르면 진짜 ROUTES, 밖에서 부르면 None(안 쓰는 기능은 서버에 물어 받음)."""
    m = sys.modules.get("server") or sys.modules.get("__main__")
    r = getattr(m, "ROUTES", None)
    return r if isinstance(r, list) and r and isinstance(r[0], tuple) else None


def scan(root=HERE, routes=None, full_conf=None):
    """→ {"v","items":[{area, level, text, suggest, detail?}], "facts":{...}}"""
    try:
        import config
        full = full_conf if full_conf is not None else config.get()
    except Exception:
        full = full_conf or {}
    conf = full.get("tidyweek") if isinstance(full.get("tidyweek"), dict) else {}
    apps = _app_dirs(conf, root)
    items, facts = [], {}

    def add(area, level, text, suggest="", detail=None):
        it = {"area": area, "level": level, "text": text, "suggest": suggest}
        if detail:
            it["detail"] = detail[:12]
        items.append(it)

    # 1. 안 쓰는 기능
    routes = routes if routes is not None else _route_list()
    n_days, unused = unused_features(routes)
    facts["hit_days"] = n_days
    if routes is None:
        pass
    elif n_days < MIN_DAYS:
        add("안 쓰는 기능", "ok", "기능마다 쓰인 횟수를 모으는 중이에요(%d일째, %d일부터 판단해요)." % (n_days, MIN_DAYS))
    elif unused:
        names = [u["owner"] for u in unused]
        add("안 쓰는 기능", "look", "%d주 동안 한 번도 안 쓰인 기능이 %d개예요: %s." % (WINDOW_DAYS // 7, len(unused), ", ".join(names[:6])),
            "정말 필요 없는지 보고, 필요 없으면 꺼 두거나 비슷한 기능에 합쳐요.", [u["owner"] + " " + " · ".join(u["routes"][:3]) for u in unused])
    else:
        add("안 쓰는 기능", "ok", "최근 %d주 동안 모든 기능이 한 번 이상 쓰였어요." % (WINDOW_DAYS // 7))
    off = switched_off(full)
    facts["switched_off"] = off
    if off:
        add("안 쓰는 기능", "look", "꺼 둔 기능 %d개: %s." % (len(off), ", ".join(off[:8])),
            "다시 켤 일이 없으면 코드에서 떼어 낼 후보예요.")

    # 2. 겹치는 문구
    web = [p for p in [os.path.join(root, "web", "index.html")] if os.path.isfile(p)]
    ui = ui_strings(apps, web)
    facts["ui_strings"] = ui["n"]
    if ui["variants"]:
        ex = ["  /  ".join("'%s'" % x for x in v[:3]) for v in ui["variants"][:8]]
        add("겹치는 문구", "look", "띄어쓰기만 다른 같은 말이 %d묶음 있어요. 예: %s" % (len(ui["variants"]), ex[0]),
            "한 모양으로 맞추면 화면 말투가 고르게 보여요.", ex)
    if ui["formal"]:
        add("겹치는 문구", "look", "해요체가 아닌 화면 문구가 %d개 있어요. 예: '%s'" % (len(ui["formal"]), ui["formal"][0]),
            "plop 말투(해요체)로 맞춰요.", ui["formal"][:8])

    # 3. 합칠 코드
    dup = py_dupes(root)
    facts["py_dupes"] = len(dup)
    if dup:
        add("합칠 코드", "look", "똑같은 함수가 여러 파일에 따로 들어 있어요: %s." % ", ".join("%s(%d곳)" % (d["name"], len(d["files"])) for d in dup[:4]),
            "공용 도구 한 곳에 두고 불러 쓰면 한 곳만 고치면 돼요.", ["%s: %s" % (d["name"], ", ".join(d["files"][:6])) for d in dup])
    chains = wrap_chains(root)
    facts["wrap_chains"] = len(chains)
    deep = [c for c in chains if len(c["mods"]) >= 4]
    if deep:
        add("합칠 코드", "look", "한 기능을 여러 조각이 겹겹이 감싸고 있어요: %s." % ", ".join("%s(%d겹)" % (c["target"], len(c["mods"])) for c in deep[:4]),
            "겹이 많으면 붙는 순서에 따라 결과가 달라질 수 있어요. 자주 감싸는 곳은 원래 함수에 끼울 자리를 만들어 합쳐요.",
            ["%s: %s" % (c["target"], ", ".join(c["mods"])) for c in deep])

    # 4. 쌓인 찌꺼기
    lo = leftovers(root, apps)
    facts.update(lo)
    if lo["bak_n"] >= 50:
        add("쌓인 찌꺼기", "look", "고치기 전 백업 파일이 %d개(%.0fMB) 쌓여 있어요." % (lo["bak_n"], lo["bak_mb"]),
            "2주 넘은 것은 정리 대기 폴더로 옮겨요(지우지 않음).")
    if lo["web_kept"] >= 3:
        add("쌓인 찌꺼기", "look", "웹 화면 폴더에 예전 판 보관 파일이 %d개 있어요." % lo["web_kept"], "보관 폴더 하나로 모아요.")
    if lo["old_dirs"]:
        add("쌓인 찌꺼기", "look", "일주일 넘게 손대지 않은 예전 사본 폴더가 %d개 있어요: %s." % (len(lo["old_dirs"]), ", ".join(lo["old_dirs"][:5])),
            "정리 대기 폴더로 옮겨요(지우지 않음).", lo["old_dirs"])
    return {"v": V, "items": items, "facts": facts}


def summary(rep):
    look = [i for i in rep["items"] if i["level"] != "ok"]
    return "정리할 거리 %d가지" % len(look) if look else "정리할 거리가 없어요"


def install_routes(srv):
    """GET /tidyweek → scan() (월요일 점검이 서버 밖에서 진짜 ROUTES 로 안 쓰는 기능을 보려고). 안쪽에서만."""
    H, Bad = srv.H, srv.Bad

    def r_scan(h, qs):
        if h.via_tunnel() or h.client_address[0] not in ("127.0.0.1", "::1"):
            raise Bad(403, "이 Mac 안에서만 볼 수 있어요.")
        flush()
        rep = scan(HERE, srv.ROUTES)
        try:   # evolve-1217 일 종류별 기록과 지금 해 보는 것도 같은 점검에
            evolve = sys.modules.get("evolve")   # 관리자 plop 에만 붙어 있다
            if evolve and evolve.STORE:
                rep["work"] = {"facts": evolve.facts(), "trials": evolve.listing()}
        except Exception as e:
            oops.note(e)
        return rep
    srv.ROUTES[:0] = [(r"/tidyweek", "GET", r_scan)]


if __name__ == "__main__":
    sys.path.insert(0, HERE)
    root = sys.argv[sys.argv.index("--root") + 1] if "--root" in sys.argv else HERE
    rep = scan(os.path.abspath(os.path.expanduser(root)), routes=None)
    if "--json" in sys.argv:
        print(json.dumps(rep, ensure_ascii=False, indent=1))
    else:
        print(summary(rep))
        for i in rep["items"]:
            print("- [%s] %s" % (i["area"], i["text"]))
