"""예시 키와 격리 보관소로 화면 요청 → 터미널 공통 등록 → 목록을 검증한다."""
import copy
import json
import os
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
tmp = tempfile.mkdtemp(prefix="gemini-key-")
os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=tmp + "/config.json", PLOP_KEYBOX_STORE=tmp + "/vault", PLOP_PROBE="0")
import config
import engines
import keybox
import aiaccounts as a
from tools import account_mgr as cli

class Bad(Exception):
    def __init__(self, status, message): self.status, self.message = status, message
srv = SimpleNamespace(Bad=Bad, ROUTES=[])
a.install(srv)
create = next(fn for path, verb, fn in srv.ROUTES if path == "/engines/accounts" and verb == "POST")

def request(body, allowed=True):
    return create(SimpleNamespace(body=lambda: body, keybox_can_write=lambda: allowed), {})

def reject(body, status=400, allowed=True):
    before = Path(config.PATH).read_text()
    try: request(body, allowed)
    except Bad as e: assert e.status == status
    else: raise AssertionError("거절해야 하는 요청이 통과함")
    assert Path(config.PATH).read_text() == before

config.save({"engines": {}, "roles": {"work":["gemini"], "talk":["gemini"], "plan":["gemini"]}})
names = []
with patch.object(cli, "_save_key", wraps=cli._save_key) as saved:
    for client in ("웹", "아이폰", "맥"):
        key = "example-only-" + str(len(names))
        out = request({"provider":"gemini", "auth":"api_key", "api_key":key, "label":client})
        name = out["name"]; names.append(name)
        conf = engines.confs()[name]
        assert out["ok"] and conf["key"] == name and "key_file" not in conf
        assert keybox.get(name) == key and config.secret(conf) == key
        assert key not in Path(config.PATH).read_text() and key not in json.dumps(out)
        with patch.object(a, "_status", side_effect=lambda n, run=None: "ready"):
            items = a.listing(True, provider="all")["items"]
        assert any(i["name"] == name and i["auth"] == "api_key" for i in items)
        assert key not in json.dumps(items)
        assert any(config._ref(r)["engine"] == name for r in config.get()["roles"]["work"])
        assert saved.call_args.kwargs["in_server"] is True
        print("통과", client, "요청·공통 등록·보관·목록·역할 연결")

for value in (None, "", "a b", "a\nb", "x" * 4097, 123):
    reject({"provider":"gemini", "auth":"api_key", "api_key":value})
reject({"provider":"codex", "auth":"api_key", "api_key":"example"})
reject({"provider":"gemini", "auth":"api_key", "api_key":"example"}, 403, False)
print("통과 잘못된 입력과 보관소 권한 차단")
with patch.object(keybox, "put", side_effect=keybox.KeyboxLocked("키 보관소 잠김")):
    reject({"provider":"gemini", "auth":"api_key", "api_key":"example"})
assert not (Path(tmp)/"secrets").exists()
print("통과 보관소 실패 때 등록과 파일 우회 차단")

config.save({"roles": {"work":["gemini:cli-model", names[0]], "talk":["gemini:cli-model"], "plan":["gemini"]}})
a.select(names[0])
assert all(config._ref(r)["model"] == "" for r in config.get()["roles"]["work"])
assert len(config.get()["roles"]["work"]) == 1
print("통과 API 계정 전환 시 로그인 전용 모델 제외")
before = config.get()["roles"]
with patch.object(a, "login", return_value={"say":"로그인 안내"}) as login:
    out = request({"provider":"gemini", "auth":"login", "label":"로그인 예시"})
    assert login.called and config.get()["roles"] == before
print("통과 기존 로그인 방식 보존")
with patch("builtins.input", side_effect=["terminal_example", "터미널", "terminal-example-key", ""]), patch.object(cli, "register_gemini", return_value={"say":"등록됨"}) as common:
    cli.add_gemini()
    assert common.call_args.args == ("terminal-example-key", "터미널", "terminal_example", "gemini-2.5-flash")
print("통과 터미널도 같은 등록 함수 호출")
cases = [
    ("역할 항목 생략", {}),
    ("빈 역할 묶음", {"roles": {}}),
    ("일부 역할만 지정", {"roles": {"work": ["claude:sonnet", "codex", "gemini", "local"]}}),
    ("빈 역할 목록", {"roles": {"work": [], "talk": [], "plan": []}}),
    ("계정과 모델을 직접 지정", {"roles": {"work": [{"engine":"codex","model":"custom"}, {"engine":"claude","model":"sonnet"}], "talk":["claude:sonnet","codex"], "plan":["codex:custom"]}}),
]
for title, raw in cases:
    raw["unrelated_setting"] = {"keep": True}
    Path(config.PATH).write_text(json.dumps(raw))
    config.reload()
    before = copy.deepcopy(config.get()["roles"])
    out = request({"provider":"gemini", "auth":"api_key", "api_key":"example-only-role-regression"})
    for role, refs in before.items():
        after = [config._ref(r) for r in config.get()["roles"][role]]
        expected = [config._ref(r) for r in refs]
        assert [r for r in after if r["engine"] != out["name"]] == expected, title
        assert sum(r["engine"] == out["name"] for r in after) == 1, title
    assert json.loads(Path(config.PATH).read_text())["unrelated_setting"] == {"keep": True}
    print("통과", title, "기존 계정·모델·순서 보존")
print("13개 모두 통과")
