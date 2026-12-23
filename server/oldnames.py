# -*- coding: utf-8 -*-
"""먼저 깔린 plop 과 먼저 나간 앱이 쓰는 이름 알아듣기 (names-1222).

처음에 쓰던 이름이 남아 있는 곳: 늘 켜 두기 등록 파일(LaunchAgent)의 환경 변수, 자료 파일, 하던 고치기 일의 사본 폴더,
사용자가 만들어 둔 단축어의 열쇠 머리글, 먼저 나간 아이폰·Mac 앱이 스스로 부르는 이름과 보는 머리글.
새로 쓰는 이름은 아래 왼쪽 값이고, 옛 이름(OLD_*)은 이 파일에서만 알아듣는다. 둘 다 있으면 새 이름이 먼저다.
옛 이름을 나눠 적은 까닭: 공개판을 만들 때 이름을 한꺼번에 바꾸는데, 이 값만은 바뀌면 안 된다.
"""
from __future__ import annotations

import os
import re

ENV, OLD_ENV = "PLOP_", "HUB" + "_"
DB, OLD_DB = "plop.db", "hub" + ".db"
KEY, OLD_KEY = "X-Plop-Key", "X-Hub" + "-Key"
TAG, OLD_TAG = "[plop]", "[hub" + "]"
BOX, OLD_BOX = "plop", "hu" + "b"      # 고치기 일의 사본 안 plop 폴더 (fixws.py)
GATE, OLD_GATE = "plopgate", "hu" + "b"    # Claude 에 붙이는 허락 중계(approve.py)의 이름. "plop" 은 plop 도구(plop_mcp.py)가 쓴다
API = ("X-Plop-Api", "X-Hub" + "-Api")   # 답마다 붙이는 머리글. 뒤의 것은 먼저 나간 앱이 본다
MAC_APPS = ("plop/", "Hub" + "Mac/")     # Mac 앱이 스스로 부르는 이름 (User-Agent)
PHONE_APP = "Hu" + "b/"                  # 아이폰 앱
ENV_MOVED = {"PORT": "SERVER_PORT"}   # PLOP_PORT 는 맡긴 일에 나눠 주는 포트 이름이라 서버 포트는 따로 부른다
DBS = tuple(dict.fromkeys((DB, OLD_DB)))
TAGS = tuple(dict.fromkeys((TAG, OLD_TAG)))
DB_RE = "(?:%s)" % "|".join(re.escape(x) for x in DBS)          # 자료 파일을 지키는 규칙(permissions.py)이 두 이름을 모두 보게
BOX_RE = "(?:%s)" % "|".join(dict.fromkeys((BOX, OLD_BOX)))


def env(e=None):
    """옛 이름으로 켜진 plop 이면 환경 변수를 새 이름으로도 읽을 수 있게 한다. 원래 값은 지우지 않는다."""
    e = os.environ if e is None else e
    if ENV != OLD_ENV:
        for k in [k for k in e if k.startswith(OLD_ENV)]:
            name = k[len(OLD_ENV):]
            e.setdefault(ENV + ENV_MOVED.get(name, name), e[k])
    return e


def db(data):
    """대화·일·예약이 담긴 자료 파일의 자리. 이미 쓰던 파일이 있으면 이름을 바꾸지 않고 그대로 쓴다
    (이름을 바꾸면 앞 판으로 되돌렸을 때 기록이 비어 보인다)."""
    new, old = os.path.join(data, DB), os.path.join(data, OLD_DB)
    return old if not os.path.exists(new) and os.path.exists(old) else new


def box(folder):
    """고치기 사본 안 plop 폴더의 이름. 앞 판이 떠 둔 사본이면 그 이름 그대로(하던 일을 잃지 않게)."""
    old = os.path.isdir(os.path.join(folder, OLD_BOX)) and not os.path.isdir(os.path.join(folder, BOX))
    return OLD_BOX if old else BOX


def headers(h):
    """요청의 옛 열쇠 머리글을 새 이름으로. 새 머리글이 있으면 그대로 둔다."""
    if KEY != OLD_KEY and h.get(KEY) is None and h.get(OLD_KEY) is not None:
        h[KEY] = h[OLD_KEY]


env()
