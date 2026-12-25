"""책방 자료로 서버 하나를 띄우는 도우미. 지어낸 부탁을 맡기고(put) 카드에 실린 단추를 그대로 누른다(press). AI 는 fake_shop.py.

with Shop() as s:
    s.repo(); j = s.put("찬자리"); s.finished(j); s.me(s.thread(j))
"""
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request

import _kit
import oops
from _tools import caller, wait_for

HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
SAY = {"찬자리": "예약 화면에서 이미 찬 자리를 누르면 알려 주게 고쳐줘", "글씨": "예약 화면 자리 글씨 크기를 키워줘", "매출": "10월 매출을 그래프로 만들어줘",
       "색": "책방 첫 화면에 어울리는 색을 골라줘", "올리기": "예약 사이트를 GitHub에 올려줘", "재고": "재고 목록을 정리해줘", "소개": "새 책 소개 글 세 편 써줘",
       "설치": "사진 줄이는 도구 설치해줘", "배치": "책방 첫 화면 배치를 바꿔줘", "출석부": "책 모임 출석부를 만들어줘. 이름을 누르면 출석이 표시되게",
       "학년": "이름 옆에 학년도 보여줘", "명찰": "책 모임 이름표를 만들어줘"}
OFF = ("PLOP_PROBE", "PLOP_SELF_RESTART", "PLOP_SIGNALS", "PLOP_MEMO", "PLOP_AWAKE", "PLOP_RAM_GATE", "PLOP_MACASK", "PLOP_UPDATE_NET", "PLOP_DIAG_NET", "PLOP_JOB_SANDBOX",
       "PLOP_BACKUP_DAILY", "PLOP_SUGGEST_CLOCK", "PLOP_DIAG_LOOP", "PLOP_EXTEND_LOOP", "PLOP_PEERS_LOOP", "PLOP_TALK_FRONT")


class Shop:
    def __init__(self, **env):
        self.port, self.dir = _kit.free_port(), os.path.realpath(_kit.temp_data("shop-"))
        self.shop, self.remote = self.dir + "/Work/bookshop", self.dir + "/bookshop.git"
        for d in ("data", "Work", "home", "ghdata", "sites"):
            os.makedirs(self.dir + "/" + d)
        json.dump({"notify": {"quiet": ""}, "engines": {"claude": {"roles": ["plan", "work", "talk", "review"]}}, "perm_level": "basic"}, open(self.dir + "/data/config.json", "w"))
        json.dump({"checks": []}, open(self.dir + "/ghdata/state.json", "w"))
        for name in ("claude", "gh"):
            with open(self.dir + "/" + name, "w") as f:
                f.write('#!/bin/sh\nexec "%s" "%s/fake_%s.py" "$@"\n' % (sys.executable, HERE, "shop" if name == "claude" else name))
            os.chmod(self.dir + "/" + name, 0o755)
        none = self.dir + "/none"
        self.env = dict(PATH=os.environ["PATH"], LANG="C.UTF-8", TZ="Asia/Seoul", HOME=self.dir + "/home", PLOP_DATA=self.dir + "/data", PLOP_CONFIG=self.dir + "/data/config.json",
                        PLOP_WORK_DIR=self.dir + "/Work", PLOP_SITE_ROOT=self.dir + "/sites", PLOP_SERVER_PORT=str(self.port), PLOP_CLAUDE=self.dir + "/claude", PLOP_CODEX=none, PLOP_AGY=none,
                        PLOP_GH=self.dir + "/gh", FAKE_GH_DIR=self.dir + "/ghdata", SHOP=self.dir, PLOP_BROWSER_DRY="1", PLOP_LINK_OFF="1", PLOP_LINK_OFFLINE="1", PLOP_LANG="ko",
                        PYTHONDONTWRITEBYTECODE="1", GIT_AUTHOR_NAME="t", GIT_AUTHOR_EMAIL="t@t", GIT_COMMITTER_NAME="t", GIT_COMMITTER_EMAIL="t@t", **dict.fromkeys(OFF, "0"))
        self.env.update(env)
        self.call = caller("http://127.0.0.1:%d" % self.port)
        self.server = None

    def __enter__(self):
        self.server = subprocess.Popen([sys.executable, PLOP + "/server.py"], cwd=PLOP, env=self.env, stdout=open(self.dir + "/log", "w"), stderr=subprocess.STDOUT)
        if not wait_for(self._up, 120):
            self.server.terminate()
            raise SystemExit(open(self.dir + "/log").read()[-3000:])
        return self

    def _up(self):
        with oops.quiet():
            return urllib.request.urlopen("http://127.0.0.1:%d/health" % self.port, timeout=3).read()

    def __exit__(self, *a):
        self.server.terminate()
        with oops.quiet():
            self.server.wait(8)
        shutil.rmtree(self.dir, ignore_errors=True)

    # ---- 원본 폴더
    def git(self, *c):
        r = subprocess.run(["git", *c], cwd=self.shop, capture_output=True, text=True, env=self.env)
        if r.returncode:
            raise SystemExit("git %s\n%s" % (" ".join(c), r.stderr))
        return r.stdout.strip()

    def repo(self):
        os.makedirs(self.shop)
        url = "https://github.com/me/bookshop"
        subprocess.run(["git", "init", "-q", "--bare", "-b", "main", self.remote], check=True)
        self.git("init", "-q", "-b", "main")
        self.write("reserve.js", "export function reserve(day, seat) {\n  const open = seats[day];\n  if (!open) return null;\n  return save(day, seat);\n}\n")
        self.write("style.css", ".seat {\n  width: 32px;\n  height: 32px;\n}\n")
        self.git("add", "-A"), self.git("commit", "-q", "-m", "처음"), self.git("remote", "add", "origin", url)
        self.git("config", "url.%s.pushInsteadOf" % self.remote, url), self.git("push", "-q", "origin", "main")

    def read(self, name):
        return open(self.shop + "/" + name).read()

    def write(self, name, text):
        with open(self.shop + "/" + name, "w") as f:
            f.write(text)

    def swap(self, name, old, new):
        self.write(name, self.read(name).replace(old, new, 1))

    # ---- 일과 카드
    def put(self, name, **more):
        return self.call("/capture", dict({"text": SAY.get(name, name), "mode": "task"}, **more))[1]["parts"][0]["id"]

    def job(self, j, more=""):
        return self.call("/jobs/%d%s" % (j, more))[1]["job"]

    def running(self, j):
        return wait_for(lambda: self.job(j)["status"] == "running" and self.thread(j), 20)

    def finished(self, j):
        return wait_for(lambda: self.job(j)["status"] in ("done", "failed"), 40)

    def db(self, sql, *a):
        c = sqlite3.connect(self.dir + "/data/plop.db", timeout=10)
        with c:
            rows = c.execute(sql, a).fetchall()
        c.close()
        return rows

    def thread(self, j):
        r = self.db("SELECT thread FROM thread_items WHERE kind='job' AND ref=?", j)
        return r and r[0][0]

    def items(self, tid):
        return self.call("/threads/%d?steps=3&cards=3" % tid)[1]["items"]

    def inbox(self):
        return self.call("/inbox")[1]

    def me(self, tid):
        return next((t for t in self.inbox()["me"] if t["id"] == tid), None)

    def turn(self, tid, sec=12):
        """내 차례 카드가 뜰 때까지 기다려 그 카드를 준다."""
        t = wait_for(lambda: self.me(tid), sec)
        return t and t["need"]

    def press(self, act):
        act = act.get("call") or act
        return self.call(act["path"], act.get("body") or {})

    def ask(self, j, tool, given):
        """일하는 AI 가 허락을 구하는 자리."""
        return self.call("/internal/asks", {"tool_name": tool, "tool_input": given, "job_id": j, "cwd": self.dir + "/Work"})[1]

    def asked(self, n):
        return self.call("/internal/asks/%d" % n)[1].get("status")

    def card(self, n):
        return next((a.get("card") for a in self.call("/state")[1]["asks"] if a["id"] == n), None)


def act(card, name):
    """카드의 단추 하나. 없으면 None."""
    return next((a for a in (card or {}).get("acts") or [] if a["id"] == name), None)
