"""실제 계정이나 브라우저 없이 추가부터 다음 작업까지 검증한다."""
import os
import sys
import tempfile
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
tmp = tempfile.mkdtemp(prefix="account-switch-")
os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=tmp + "/config.json", PLOP_WORK_DIR=tmp, PLOP_PROBE="0")
import config
import engines
import aiaccounts as a

config.save({"engines": {}, "roles": {"work":["claude:m1","codex:m2","gemini:m3","local"],
                                     "talk":["codex","gemini","claude"],"plan":["local"]}})
seen = []
def launch(cmd, **kw):
    seen.append((cmd, kw["env"]))
    return SimpleNamespace(wait=lambda **kwargs: 0)

def probe(cmd, **kw):
    seen.append((cmd,kw["env"]))
    return SimpleNamespace(returncode=0,stdout='{"loggedIn":true}' if "auth" in cmd else "Logged in using ChatGPT",stderr="")

def reject(fn, *args):
    try:
        fn(*args)
    except (ValueError, KeyError):
        return
    raise AssertionError("거절하지 않음")

def work():
    return [(engine.name,model) for engine,model in engines.chain("work")]

keys = {"claude":"CLAUDE_CONFIG_DIR", "codex":"CODEX_HOME", "gemini":"HOME"}
with patch("engines.cli.CliEngine.bin",return_value="/test/tool"), patch("aiaccounts.subprocess.run",side_effect=probe):
    for index, (provider, key) in enumerate(keys.items()):
        initial = work()
        added = a.add("예시",launch,provider)
        name = added["name"]
        assert name==provider+"-2" and initial==work()
        assert name not in [x[0].name for x in engines.chain("work",want=name)]
        assert seen[-1][0][1:]==a.PROVIDERS[provider][2]
        folder=seen[-1][1][key]
        assert folder.endswith("/profiles/"+name) and os.stat(folder).st_mode&0o777==0o700
        assert engines.get(name).env(None)[key]==folder
        assert a._status(name)=="ready" and seen[-1][1][key]==folder
        with patch("aiaccounts._status",return_value="login"):
            reject(a.select,name)
            assert work()==initial
        a.select(name)
        expected=initial[:]
        expected[index]=(name,initial[index][1])
        assert work()==expected and engines.chain("plan")[0][0].name=="local"
        assert name in [e.name for e,_ in engines.chain("talk")]
        listed=a.listing(True,provider="all")["items"]
        assert next(i for i in listed if i["name"]==name)["preferred"]
        assert all("env" not in i and "profile" not in i for i in listed)
        a.select(provider)
        assert work()==initial
        reject(a.remove,provider)
        a.remove(name)
        reject(a.login,name,launch)
        assert Path(folder).exists() and work()==initial
        print("통과",provider,"추가 · 격리 · 인증 전 차단 · 역할과 모델 · 전환 · 복귀 · 빼기")
    reject(a.add,"잘못된 서비스",launch,"../local")
    reject(a.remove,"local")
    class Service:
        ROUTES=[]
        Bad=ValueError
    a.install(Service)
    assert len(Service.ROUTES)==6
    assert len(Service.ROUTES[0][2](None,{"provider":["all"]})["items"])==3
    print("통과 서비스 검증과 계정 요청 경로")
print("4개 모두 통과")
