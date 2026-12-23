# -*- coding: utf-8 -*-
"""주소 찾기 표(server.find_route)가 ROUTES 를 앞에서부터 하나씩 맞춰 보던 것과 늘 같은 곳을 고르는지."""
import os
import _tools
check = _tools.Check(stop=False)
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _kit

tmp = _kit.temp_data()
os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=os.path.join(tmp, "config.json"), PLOP_WORK_DIR=tmp, PLOP_PROBE="0", PLOP_LINK="0")
import server


def slow(method, path):
    for pat, m, f in ((r[0], r[1], r[2]) for r in server.ROUTES):
        mt = re.match("^" + pat + "$", path)
        if mt and (m == method or (method == "HEAD" and m == "GET")):
            return f, mt.groups()
    return None, ()


def sample(pat):
    """그 꼴에 맞을 만한 주소들."""
    out = []
    for num in ("7", "123", "me", "abc", "2026-12-22", "a.b", "p-0123456789"):
        p = re.sub(r"\((?:\?:)?[^()]*(?:\([^()]*\)[^()]*)*\)\??", num, pat)
        p = re.sub(r"\\(.)", r"\1", p)
        out += [p, p.replace("?", ""), p + "/x", p[:-1]]
    for one in re.findall(r"\(([a-z_|\-]+)\)", pat):
        for w in one.split("|"):
            out.append(re.sub(r"\\(.)", r"\1", pat.replace("(" + one + ")", w)))
    return out


extra = [(r"/x/?", "GET", lambda *a: 1), (r"/x/(\d+)|/y", "GET", lambda *a: 2), (r"/zz*", "GET", lambda *a: 3), (r"/a/(b|c)", "POST", lambda *a: 4)]
server.ROUTES += extra
paths = {"/", "", "/없는주소", "/x", "/x/", "/x/3", "/y", "/z", "/zzz", "/a/b", "/a/d"}
for r in server.ROUTES:
    paths.update(sample(r[0]))
bad = [(m, p) for p in paths for m in ("GET", "POST", "HEAD", "DELETE") if server.find_route(m, p) != slow(m, p)]
check("주소 %d개 × 방법 4가지가 앞의 방식과 같음" % len(paths), not bad, bad[:5])
found = sum(1 for p in paths if server.find_route("GET", p)[0])
check("실제로 찾아지는 주소가 넉넉함", found > 60, found)
fn = lambda *a: 9
server.ROUTES[:0] = [(r"/state", "GET", fn)]
check("ROUTES 를 바꾸면 바로 따라감", server.find_route("GET", "/state")[0] is fn)
server.ROUTES[0] = (r"/state", "GET", len)
check("한 칸만 갈아 끼워도 따라감", server.find_route("GET", "/state")[0] is len)
print("\n%s" % ("모두 통과" if not check.bad else "실패 %d개" % len(check.bad)))
sys.exit(1 if check.bad else 0)
