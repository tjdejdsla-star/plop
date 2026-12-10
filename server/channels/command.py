# -*- coding: utf-8 -*-
"""명령 통로 (선택). 알림이 올 때 이 Mac 의 명령 하나를 실행한다(셸을 거치지 않음). {title} {text} {kind} 자리가 채워진다.
예: Mac 알림 센터에 띄우기, 소리 내기, 직접 만든 스크립트 부르기."""
from __future__ import annotations
import os, subprocess

from . import Channel


class Command(Channel):
    type = "command"

    def send(self, kind, title, text, extra):
        clean = lambda s: str(s).replace('"', "'").replace("\\", "/")[:300]
        argv = [os.path.expanduser(str(a)).replace("{title}", clean(title)).replace("{text}", clean(text)).replace("{kind}", kind)
                for a in self.conf.get("argv") or []]
        if argv:
            subprocess.run(argv, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=20)
