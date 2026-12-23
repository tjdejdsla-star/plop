# -*- coding: utf-8 -*-
"""웹훅 통로 (선택). 알림을 정해 둔 주소로 POST 한다. ntfy, Slack·Discord 호환 웹훅, 직접 만든 서버에 쓴다.
"format": "json"(기본) 이면 {kind, title, text, ...}, "text" 면 글만, "slack" 이면 {"text": ...}, "discord" 면 {"content": ...}."""
from __future__ import annotations
import json, urllib.request

import config
from . import Channel


class Webhook(Channel):
    type = "webhook"

    def send(self, kind, title, text, extra):
        fmt = self.conf.get("format", "json")
        line = title + (": " + text if text else "")
        headers = {}
        url = self.link(extra)   # 724-1211
        if url:
            line += "\nplop 에서 보기 " + url
            headers["Click"] = url   # ntfy: 알림을 누르면 그 주소로
        if fmt == "text":
            data, headers["Content-Type"] = line.encode("utf-8"), "text/plain; charset=utf-8"
            headers["Title"] = title.encode("utf-8").decode("latin-1", "ignore") or "plop"
        else:
            body = {"slack": {"text": line}, "discord": {"content": line[:1900]}}.get(fmt) or dict(extra, kind=kind, title=title, text=text, **({"link": url} if url else {}))
            data, headers["Content-Type"] = json.dumps(body, ensure_ascii=False).encode("utf-8"), "application/json"
        key = config.secret(self.conf)
        if key:
            headers["Authorization"] = "Bearer " + key
        for k, v in (self.conf.get("headers") or {}).items():
            headers[str(k)] = str(v)
        with urllib.request.urlopen(urllib.request.Request(str(self.conf["url"]), data=data, headers=headers), timeout=20) as r:
            r.read()
