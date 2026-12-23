#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""plop 꾸러미 만들기·받기 (bundle-1210). 표준 라이브러리만 쓴다.

python3 bundle/pack.py list              꾸러미 목록과 이 Mac 에서의 상태
python3 bundle/pack.py get <이름>        '처음 쓸 때 받기' 항목을 data/bundle/<이름> 에 받는다
                                         (이 Mac 에 이미 깔린 것이 있으면 그것을 복사, 없으면 원래 만든 곳에서 git 으로 받음)
python3 bundle/pack.py mine <스킬 이름>…   사용자가 직접 만든 스킬(~/.claude/skills/<이름>)을 data/bundle/mine 에 묶어 plop 일에 늘 붙인다
python3 bundle/pack.py build [<이름>…]   (plop 을 고치는 사람용) '넣음' 항목을 bundle/plugins/<이름> 에 다시 만든다
python3 bundle/pack.py hash [<이름>…]    (plop 을 고치는 사람용) 지금 폴더들의 확인 값(sha256)을 bundle/hashes.json 에 적는다
받은 폴더의 확인 값은 .plop-source.json 의 sha256 에 남고, 목록(bundle.json 의 sha256 또는 hashes.json)에 값이 있으면
원래 만든 곳에서 받은 것이 그 값과 같아야 받는다(trust1-1211, 대조 963).

받은 것·만든 것은 Claude 플러그인 꼴(.claude-plugin/plugin.json + skills/ + agents/ + LICENSE + .plop-source.json)이라
kit.py 가 --plugin-dir 로 붙이고, Claude 밖 AI 에게는 skills/*/SKILL.md 경로를 알려 준다.
"""
import argparse
import datetime
import glob
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
SKIP = {".git", "node_modules", "__pycache__", ".DS_Store", ".trash", "tests"}
LIC = ("LICENSE", "LICENSE.txt", "LICENSE.md", "LICENSE-MIT", "COPYING", "NOTICE", "NOTICE.md", "THIRD_PARTY_NOTICES.md")


def data_dir():
    return os.environ.get("PLOP_DATA") or os.path.join(PLOP, "data")


def manifest():
    return json.load(open(os.path.join(HERE, "bundle.json"), encoding="utf-8"))


HASHES = os.path.join(HERE, "hashes.json")


def tree_sha(d):
    """폴더 통째의 확인 값. 경로·내용(링크는 가리키는 곳)을 차례대로. .plop-source.json·.DS_Store·.git 은 뺀다."""
    h = hashlib.sha256()
    for root, dirs, files in os.walk(d):
        dirs[:] = sorted(x for x in dirs if x not in (".git", "__pycache__"))
        for f in sorted(files):
            if f in (".plop-source.json", ".DS_Store"):
                continue
            p = os.path.join(root, f)
            h.update(os.path.relpath(p, d).encode("utf-8") + b"\0")
            if os.path.islink(p):
                h.update(b"L" + os.readlink(p).encode("utf-8"))
            else:
                with open(p, "rb") as fh:
                    for chunk in iter(lambda: fh.read(65536), b""):
                        h.update(chunk)
            h.update(b"\0")
    return h.hexdigest()


def known_sha(it):
    """목록이 아는 확인 값(없으면 None)."""
    if it.get("sha256"):
        return str(it["sha256"])
    try:
        v = json.load(open(HASHES, encoding="utf-8")).get(it["name"])
        return (v or {}).get("sha256") if isinstance(v, dict) else (v or None)
    except (OSError, ValueError):
        return None


def item(name):
    for it in manifest()["items"]:
        if it["name"] == name:
            return it
    raise SystemExit("꾸러미 목록에 없는 이름이에요: %s" % name)


def _ign(_, names):
    return [n for n in names if n in SKIP or n.endswith((".pyc", ".bak"))]


def _copy(src, dst):
    src = os.path.realpath(src)
    if os.path.isdir(src):
        shutil.copytree(src, dst, ignore=_ign, symlinks=False, dirs_exist_ok=True)
    else:
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        shutil.copy2(src, dst)


def _newest(pattern):
    hits = [p for p in glob.glob(os.path.expanduser(pattern)) if os.path.isdir(p)]
    if not hits:
        return None

    def key(p):
        parts = []
        for x in os.path.basename(p).replace("-", ".").split("."):
            parts.append((0, int(x), "") if x.isdigit() else (1, 0, x))
        return parts
    return sorted(hits, key=key)[-1]


def _has_license(d, real=True):
    """real 이면 라이선스 본문(LICENSE 류)만, 아니면 알림(NOTICE 류)까지."""
    return any(os.path.exists(os.path.join(d, n)) for n in (LIC[:5] if real else LIC))


def _git(url, paths, out):
    """원래 만든 곳에서 얕게 받는다. 받은 커밋을 돌려준다."""
    subprocess.run(["git", "clone", "--depth", "1", "--filter=blob:none", "--sparse" if paths else "--no-checkout", url, out],
                   check=True, capture_output=True, timeout=300)
    if paths:
        subprocess.run(["git", "-C", out, "sparse-checkout", "set"] + paths, check=True, capture_output=True, timeout=300)
    else:
        subprocess.run(["git", "-C", out, "checkout"], check=True, capture_output=True, timeout=300)
    return subprocess.run(["git", "-C", out, "rev-parse", "HEAD"], capture_output=True, text=True).stdout.strip()


def _find_skill(root, name):
    for p in sorted(glob.glob(os.path.join(root, "**", "SKILL.md"), recursive=True)):
        if os.path.basename(os.path.dirname(p)) == name:
            return os.path.dirname(p)
    return None


def _skill_names(it, root=None):
    out = []
    for s in it.get("skills") or []:
        if "*" in s:
            base = root or os.path.expanduser("~/.claude/skills")
            out += sorted(os.path.basename(p) for p in glob.glob(os.path.join(base, s)) if os.path.isfile(os.path.join(p, "SKILL.md")))
        else:
            out.append(s)
    return out


def _local_skill(it, name):
    for pat in it.get("local") or []:
        for p in glob.glob(os.path.expanduser(pat)):
            if os.path.basename(p.rstrip("/")) == name and os.path.isfile(os.path.join(p, "SKILL.md")):
                return p
    return None


def make(it, dst):
    """항목 하나를 dst 에 플러그인 꼴로 만든다. (출처 설명, 받은 판) 을 돌려준다."""
    tmp = dst + ".new"
    shutil.rmtree(tmp, ignore_errors=True)
    os.makedirs(tmp)
    how, ver = "", it.get("ver") or ""
    try:
        if it["kind"] == "plugin":
            src = None
            for pat in it.get("local") or []:
                src = _newest(pat)
                if src:
                    break
            if src:
                _copy(src, tmp)
                how, ver = "이 Mac 에 깔린 것(%s)" % src.replace(os.path.expanduser("~"), "~"), os.path.basename(src)
            elif it.get("git"):
                with tempfile.TemporaryDirectory() as td:
                    sha = _git(it["git"]["url"], it["git"].get("paths") or [], os.path.join(td, "r"))
                    _copy(os.path.join(td, "r", (it["git"].get("paths") or ["."])[0]), tmp)
                    how, ver = it["git"]["url"], sha[:12]
            else:
                raise RuntimeError("이 Mac 에 깔린 것이 없어요. Claude Code 에서 %s 를 설치하거나 %s 를 보세요." % (it["name"], it.get("source") or "원래 만든 곳"))
        elif it["kind"] == "skills":
            names = _skill_names(it)
            got, td = {}, None
            for n in names:
                p = _local_skill(it, n)
                if p:
                    got[n] = p
            if len(got) < len(names) or not names:
                url = (it.get("git") or {}).get("url") or (it.get("source") if str(it.get("source", "")).startswith("https://github.com/") else "")
                if not url:
                    raise RuntimeError("이 Mac 에 없고 받을 곳도 몰라요: %s" % it.get("source"))
                td = tempfile.mkdtemp(prefix="plop-pack-")
                sha = _git(url if url.endswith(".git") else url + ".git", (it.get("git") or {}).get("paths") or [], os.path.join(td, "r"))
                if not names:
                    names = _skill_names(it, os.path.join(td, "r"))
                for n in names:
                    if n not in got:
                        p = _find_skill(os.path.join(td, "r"), n)
                        if p:
                            got[n] = p
                lic = [os.path.join(td, "r", x) for x in LIC if os.path.exists(os.path.join(td, "r", x))]
                for l in lic:
                    _copy(l, os.path.join(tmp, os.path.basename(l)))
                how, ver = url, sha[:12]
            if not got:
                raise RuntimeError("스킬을 찾지 못했어요")
            for n, p in got.items():
                _copy(p, os.path.join(tmp, "skills", n))
            if not how:
                how = "이 Mac 에 깔린 것(~/.claude/skills 등)"
            ad = it.get("local_agents")
            for a in it.get("agents") or []:
                p = os.path.join(os.path.expanduser(ad), a) if ad else None
                if p and os.path.isfile(p):
                    _copy(p, os.path.join(tmp, "agents", a))
            if td:
                shutil.rmtree(td, ignore_errors=True)
            if not _has_license(tmp):   # 스킬 폴더 안의 라이선스를 위로도 하나 둔다
                for n in got:
                    for l in LIC:
                        f = os.path.join(tmp, "skills", n, l)
                        if os.path.exists(f):
                            _copy(f, os.path.join(tmp, l))
                            break
                    if _has_license(tmp):
                        break
            pj = os.path.join(tmp, ".claude-plugin", "plugin.json")
            os.makedirs(os.path.dirname(pj), exist_ok=True)
            json.dump({"name": it["name"], "version": ver or datetime.date.today().isoformat(),
                       "description": "plop 꾸러미: " + ", ".join(sorted(got)), "license": it.get("license") or "",
                       "homepage": it.get("source") or ""}, open(pj, "w", encoding="utf-8"), ensure_ascii=False, indent=2)
        else:
            raise RuntimeError("받을 것이 없는 종류예요(%s)" % it["kind"])
        for f in it.get("license_from") or []:
            f = os.path.expanduser(f)
            if os.path.isfile(f) and not os.path.exists(os.path.join(tmp, os.path.basename(f))):
                _copy(f, os.path.join(tmp, os.path.basename(f)))
        if it.get("ship") == "in" and not _has_license(tmp):
            raise RuntimeError("라이선스 파일을 찾지 못했어요(나눠 주려면 꼭 필요)")
        sha = tree_sha(tmp)   # trust1-1211(963)
        want = known_sha(it)
        if want and sha != want and str(how).startswith(("https://", "git@")):
            raise RuntimeError("받은 파일이 꾸러미 목록의 확인 값과 달라요(바뀌었거나 다른 판이에요). 받지 않았어요.")
        json.dump({"name": it["name"], "license": it.get("license"), "source": it.get("source"), "from": how, "ver": ver,
                   "sha256": sha, "at": datetime.datetime.now().isoformat(timespec="seconds")},
                  open(os.path.join(tmp, ".plop-source.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=2)
        old = dst + ".old"
        shutil.rmtree(old, ignore_errors=True)
        if os.path.exists(dst):
            os.rename(dst, old)
        os.rename(tmp, dst)
        shutil.rmtree(old, ignore_errors=True)
        return how, ver
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def notice():
    rows = ["# plop 꾸러미에 든 것", "", "plop 과 함께 나눠 주는 플러그인·스킬이에요. 저마다 폴더 안에 원래 라이선스 파일과 출처(.plop-source.json)가 있어요.", "",
            "| 이름 | 라이선스 | 출처 | 판 |", "|---|---|---|---|"]
    for it in manifest()["items"]:
        if it.get("ship") != "in" or it.get("kind") not in ("plugin", "skills"):
            continue
        src = {}
        try:
            src = json.load(open(os.path.join(HERE, "plugins", it["name"], ".plop-source.json"), encoding="utf-8"))
        except Exception:
            pass
        rows.append("| %s | %s | %s | %s |" % (it["name"], it.get("license"), it.get("source"), src.get("ver", "")))
    rows += ["", "처음 쓸 때 받는 것(라이선스 표시가 없거나 따로 깔 것이 있는 것)은 나눠 주지 않고, 쓰는 사람 Mac 에서 원래 만든 곳으로부터 받아요(`python3 bundle/pack.py get <이름>`)."]
    open(os.path.join(HERE, "NOTICE.md"), "w", encoding="utf-8").write("\n".join(rows) + "\n")


def status(it):
    if it["kind"] == "mcp":
        return "일에 맞을 때 연결"
    if it["kind"] == "tools":
        return "plop 안"
    for d, word in ((os.path.join(HERE, "plugins", it["name"]), "꾸러미에 있음"), (os.path.join(data_dir(), "bundle", it["name"]), "받아 둠")):
        if os.path.isfile(os.path.join(d, ".claude-plugin", "plugin.json")):
            return word
    return "아직 안 받음" if it.get("ship") == "get" else "없음(만들어야 함)"


def main(argv=None):
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="act", required=True)
    sub.add_parser("list")
    g = sub.add_parser("get")
    g.add_argument("name")
    mi = sub.add_parser("mine")
    mi.add_argument("names", nargs="+")
    b = sub.add_parser("build")
    b.add_argument("names", nargs="*")
    hs = sub.add_parser("hash")
    hs.add_argument("names", nargs="*")
    a = ap.parse_args(argv)
    if a.act == "hash":
        try:
            cur = json.load(open(HASHES, encoding="utf-8"))
        except (OSError, ValueError):
            cur = {}
        n = 0
        for it in manifest()["items"]:
            if a.names and it["name"] not in a.names:
                continue
            d = os.path.join(HERE, "plugins", it["name"])
            if it.get("ship") == "in" and os.path.isfile(os.path.join(d, ".claude-plugin", "plugin.json")):
                cur[it["name"]] = {"sha256": tree_sha(d), "ver": it.get("ver") or ""}
                n += 1
        with open(HASHES + ".tmp", "w", encoding="utf-8") as f:
            json.dump(dict(sorted(cur.items())), f, ensure_ascii=False, indent=1)
        os.replace(HASHES + ".tmp", HASHES)
        print("확인 값 %d개를 적었어요: %s" % (n, HASHES))
        return 0
    if a.act == "list":
        for it in manifest()["items"]:
            print("%-26s %-4s %-14s %s" % (it["name"], it.get("ship"), it.get("license") or "", status(it)))
        return 0
    if a.act == "get":
        it = item(a.name)
        if it.get("ship") != "get":
            print("%s 는 이미 plop 꾸러미에 들어 있어요." % it["name"])
            return 0
        if it["kind"] not in ("plugin", "skills"):
            print("%s 는 받을 파일이 없어요. 일에 맞으면 plop 이 연결해요." % it["name"])
            return 0
        dst = os.path.join(data_dir(), "bundle", it["name"])
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        how, ver = make(it, dst)
        print("받았어요: %s (%s, %s)\n자리: %s" % (it["name"], how, ver, dst))
        for f in sorted(glob.glob(os.path.join(dst, "skills", "*", "SKILL.md"))):
            print("쓰는 법: " + f)
        return 0
    if a.act == "mine":
        it = {"name": "mine", "kind": "skills", "ship": "get", "license": "사용자 것", "skills": a.names,
              "local": [os.path.join("~/.claude/skills", n) for n in a.names] + [os.path.join("~/.agents/skills", n) for n in a.names],
              "source": "사용자 Mac"}
        dst = os.path.join(data_dir(), "bundle", "mine")
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        make(it, dst)
        print("내 스킬 묶음: %s\n자리: %s" % (", ".join(sorted(os.listdir(os.path.join(dst, "skills")))), dst))
        return 0
    bad = 0
    for it in manifest()["items"]:
        if it.get("ship") != "in" or it.get("kind") not in ("plugin", "skills") or (a.names and it["name"] not in a.names):
            continue
        try:
            how, ver = make(it, os.path.join(HERE, "plugins", it["name"]))
            print("만듦  %-22s %s %s" % (it["name"], ver, how))
        except Exception as e:
            bad += 1
            print("못 만듦 %-20s %s" % (it["name"], e))
    notice()
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
