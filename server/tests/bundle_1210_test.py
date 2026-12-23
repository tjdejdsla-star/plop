#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""bundle-1210 시험: plop 꾸러미 목록·폴더·라이선스, 일에 맞는 것만 고르기, 사용자 설정 빼기와 막기 규칙 옮기기,
사용자 MCP 고르기, 처음 쓸 때 받기, Claude 밖 AI 안내, claude 명령 줄 모양. AI 를 부르지 않는다.
python3 tests/bundle_1210_test.py"""
import glob, json, os, sys, tempfile

os.environ.setdefault("PLOP_RAM_GATE", "0")
HERE = os.path.dirname(os.path.abspath(__file__))
PLOP = os.path.dirname(HERE)
sys.path.insert(0, PLOP)
ok_n = 0


def check(name, cond, show=None):
    global ok_n
    print(("  통과  " if cond else "  실패  ") + name, flush=True)
    if not cond:
        if show is not None:
            print(json.dumps(show, ensure_ascii=False, default=str)[:2000] if not isinstance(show, str) else show[:2000])
        raise SystemExit(1)
    ok_n += 1


T = os.path.realpath(tempfile.mkdtemp(prefix="bundle1210-"))
os.environ["PLOP_DATA"] = T + "/data"
os.environ["PLOP_CONFIG"] = T + "/data/config.json"
os.environ["PLOP_WORK_DIR"] = T + "/Work"
os.makedirs(T + "/data")
os.makedirs(T + "/Work")
json.dump({"ram_gate": False}, open(T + "/data/config.json", "w"))
import config  # noqa: E402
config.reload()
import kit  # noqa: E402
from engines import claude_code  # noqa: E402

LIC = ("LICENSE", "LICENSE.txt", "LICENSE.md", "LICENSE-MIT", "COPYING")

print("1. 꾸러미 목록과 폴더")
mf = kit.manifest()
names = [it["name"] for it in mf["items"]]
check("목록이 읽힌다(27가지)", len(names) == 27 and len(set(names)) == len(names), names)
check("죽은 xcode 줄이 없다", "xcode" not in names and "xcode" not in kit.rules({}), names)
for it in mf["items"]:
    if it.get("rule"):
        import re
        re.compile(it["rule"])
check("규칙 정규식이 모두 맞는 꼴", True)
ins = [it for it in mf["items"] if it.get("ship") == "in" and it["kind"] in ("plugin", "skills")]
check("함께 나눠 주는 플러그인·스킬은 9가지(+plop 도구)", len(ins) == 11, [i["name"] for i in ins])
for it in ins:
    d = os.path.join(kit.BUNDLE, "plugins", it["name"])
    check("%s: 플러그인 꼴·라이선스·출처" % it["name"],
          os.path.isfile(os.path.join(d, ".claude-plugin", "plugin.json")) and any(os.path.exists(os.path.join(d, l)) for l in LIC)
          and os.path.isfile(os.path.join(d, ".plop-source.json")), os.listdir(d) if os.path.isdir(d) else d)
check("docs 에 문서 스킬 넷", sorted(os.path.basename(os.path.dirname(p)) for p in glob.glob(os.path.join(kit.BUNDLE, "plugins", "docs", "skills", "*", "SKILL.md"))) == ["docx", "pdf", "pptx", "xlsx"])
check("archify 에 구조도 스킬 둘", len(glob.glob(os.path.join(kit.BUNDLE, "plugins", "archify", "skills", "*", "SKILL.md"))) == 2)
check("NOTICE.md 가 있다", os.path.isfile(os.path.join(kit.BUNDLE, "NOTICE.md")))
check("받기 항목은 꾸러미에 넣지 않았다(라이선스 표시 없음 등)", not any(os.path.isdir(os.path.join(kit.BUNDLE, "plugins", it["name"])) for it in mf["items"] if it.get("ship") == "get"))

print("2. 일에 맞는 것만 고르기")


def picked(title, need="", c=None):
    return sorted(os.path.basename(d) for d in kit.plugin_dirs({"title": title, "need": need}, "", c if c is not None else {})[0])


app = picked("아이폰 앱 서랍 고치기", "code")
check("앱 코드 일: 보안 + Swift 둘(Xcode 가 있으면)", "security-guidance" in app and "swiftui-pro" in app and ("swift-lsp" in app) == kit._bin("xcrun"), app)
check("조사 일은 아무것도 안 붙임", picked("요즘 AI 뉴스 조사", "research") == [])
check("구조도 일 → archify", picked("plop 구조도 그려 줘") == ["archify"])
check("웹 긁기 일 → scrapling", "scrapling" in picked("이 사이트에서 공지 글 긁어 와 줘"))
check("발표 자료 일 → 문서 스킬", picked("발표 자료 pptx 로 만들어 줘") == ["docs"])
check("안내문 hwp → kordoc", picked("안내문 hwp 정리") == ["kordoc"])
check("디자인 일 → impeccable", "impeccable" in picked("랜딩 페이지 디자인 시안"))
check("always 로 늘 켜기", "docs" in picked("아무 일", c={"always": ["docs"]}))
check("설정 plugins 로 규칙 덮어쓰기", picked("아무 일", c={"plugins": {"docs": "아무"}}) == ["docs"])

print("3. 사용자 설정 빼기와 막기 규칙")
args = kit.run_args({"title": "구조도 그리기"}, "", {})
check("사용자 설정을 빼고 꾸러미 폴더를 붙인다", args[:2] == ["--setting-sources", "project,local"] and "--plugin-dir" in args
      and args[args.index("--plugin-dir") + 1].endswith("/bundle/plugins/archify"), args)
check("예전 방식(user_plugins)이면 사용자 설정을 그대로", "--setting-sources" not in kit.run_args({"title": "구조도"}, "", {"user_plugins": True}))
check("끄기면 아무것도 안 더함", kit.run_args({"title": "구조도"}, "", {"off": True}) == [])
fake_us = T + "/settings.json"
json.dump({"permissions": {"deny": ["Read(//secret/**)", "Read(//**/.env)"]}, "enabledPlugins": {"a@x": True, "b@y": True}}, open(fake_us, "w"))
kit._US.clear()
real_us = kit._user_settings
kit._user_settings = lambda path=None: real_us(fake_us)
s = json.loads(kit.plugin_settings({"title": "x"}, "", None, {}))
deny = s["permissions"]["deny"]
check("막기 규칙: 기본 + 사용자 것(겹치면 한 번)", "Read(//secret/**)" in deny and deny.count("Read(//**/.env)") == 1 and "Read(//**/*.pem)" in deny, s)
check("꾸러미 방식에선 enabledPlugins 를 안 건드림", "enabledPlugins" not in s)
s2 = json.loads(kit.plugin_settings({"title": "구조도"}, "", None, {"user_plugins": True}))
check("예전 방식은 켜 둔 플러그인 고르기", set(s2["enabledPlugins"]) == {"a@x", "b@y"}, s2)
kit._user_settings = real_us

print("4. 사용자 MCP 고르기")
user = {"schoolinfo": {"type": "http", "url": "https://s"}, "firecrawl": {"type": "http", "url": "https://f/KEY"},
        "chrome-devtools": {"type": "stdio", "command": "npx", "args": []}, "mine": {"type": "stdio", "command": "x"}}
m = kit.mcp_servers({"title": "내일 날씨 알려 줘"}, "", {}, user)
check("회사 일 → schoolinfo + 목록에 없는 사용자 MCP", set(m) == {"schoolinfo", "mine"}, m)
m = kit.mcp_servers({"title": "웹 페이지 콘솔 오류 고치기"}, "", {}, user)
check("보통 웹 일 → chrome-devtools 안 붙임(cli-1217 appshot 보기)", "chrome-devtools" not in m and "schoolinfo" not in m, m)
m = kit.mcp_servers({"title": "웹 페이지 성능 추적해서 느린 곳 찾기"}, "", {}, user)
check("성능 추적 일 → chrome-devtools", "chrome-devtools" in m, m)
m = kit.mcp_servers({"title": "사이트 전체 긁어 와 줘"}, "", {}, user)
check("긁기 일 → 사용자 firecrawl(열쇠 든 주소 그대로)", m.get("firecrawl", {}).get("url") == "https://f/KEY", m)
check("user_mcp all 이면 다", set(kit.mcp_servers({"title": "x"}, "", {"user_mcp": "all"}, user)) == set(user))
check("user_mcp known 이면 목록에 없는 건 뺌", "mine" not in kit.mcp_servers({"title": "x"}, "", {"user_mcp": "known"}, user))
m = kit.mcp_servers({"title": "내일 날씨"}, "", {}, {})
check("사용자에게 없으면 꾸러미 기본 연결(schoolinfo)", m.get("schoolinfo", {}).get("url", "").startswith("https://mcp.gomdori.app"), m)
check("열쇠가 사람마다 필요한 firecrawl 은 사용자 것이 없으면 안 붙임", "firecrawl" not in kit.mcp_servers({"title": "사이트 긁어"}, "", {}, {}))
check("예전 방식이면 {}", kit.mcp_servers({"title": "날씨"}, "", {"user_plugins": True}, user) == {})

print("5. 처음 쓸 때 받기")
dirs, miss = kit.plugin_dirs({"title": "로고 만들어 줘"}, "", {})
check("안 받은 로고 스킬은 받을 것으로", [i["name"] for i in miss] == ["logo-design"] and dirs == [], (dirs, [i["name"] for i in miss]))
n = kit.notes({"title": "로고 만들어 줘"}, "", "claude_code")
check("안내 글에 받는 명령", "[꾸러미에서 받을 것]" in n and "pack.py get logo-design" in n, n)
import preview  # noqa: E402  shot-1211(560) Mac 앱 조작 도구는 그 일에 허락이 있어야 붙는다. 여기선 허락된 일로 본다
real_mac_ok, preview.mac_ok = preview.mac_ok, lambda jid, names: True
n = kit.notes({"title": "화면을 눌러서 설정 바꿔 줘"}, "", "claude_code")
check("화면 누르기 도구는 권한 카드를 거친다고 알림", "agent-desktop" in n and "권한 카드" in n, n)
preview.mac_ok = real_mac_ok
got = os.path.join(T, "data", "bundle", "logo-design")
os.makedirs(os.path.join(got, ".claude-plugin"))
os.makedirs(os.path.join(got, "skills", "logo-design"))
open(os.path.join(got, ".claude-plugin", "plugin.json"), "w").write("{}")
open(os.path.join(got, "skills", "logo-design", "SKILL.md"), "w").write("x")
dirs, miss = kit.plugin_dirs({"title": "로고 만들어 줘"}, "", {})
check("받아 두면 다음부터 저절로 붙음", dirs == [got] and miss == [], (dirs, miss))
check("받은 뒤엔 받을 것 안내 없음", "[꾸러미에서 받을 것]" not in kit.notes({"title": "로고 만들어 줘"}, "", "claude_code"))

print("6. Claude 밖 AI")
n = kit.notes({"title": "구조도 그려 줘"}, "", "codex")
check("Codex 에겐 고른 스킬의 쓰는 법 파일 경로", "[꾸러미 스킬]" in n and "/bundle/plugins/archify/skills/" in n and n.count("SKILL.md") == 2, n)
check("Claude 에겐 스킬 경로를 따로 안 씀(플러그인으로 붙음)", "[꾸러미 스킬]" not in kit.notes({"title": "구조도 그려 줘"}, "", "claude_code"))
import subprocess
r = subprocess.run([sys.executable, os.path.join(kit.BUNDLE, "pack.py"), "list"], capture_output=True, text=True, env=dict(os.environ))
check("pack.py list 가 돈다", r.returncode == 0 and "logo-design" in r.stdout and "받아 둠" in r.stdout, r.stdout + r.stderr)

print("7. claude 명령 줄 모양")
seen = {}


class FakeRun:
    def __init__(self, eng, req, cmd, **kw):
        seen["cmd"] = cmd
        seen["env"] = kw.get("env")


claude_code.CliRun = FakeRun
eng = claude_code.ClaudeCode("claude", {})
eng.bin = lambda: "/bin/echo"


class Q:
    pass


def req(title, light=False):
    q = Q()
    q.prompt, q.tools, q.role, q.system = title, "full", "work", "sys"
    q.job = {"id": 0, "title": title, "need": "code"}
    q.data_dir, q.job_id, q.here, q.plop_url = T + "/data", 7, PLOP, "http://127.0.0.1:1"
    q.model, q.resume, q.allow, q.light, q.verify = "sonnet", None, None, light, False
    return q


kit_user = kit.user_mcp
kit.user_mcp = lambda path=None: {"chrome-devtools": {"type": "stdio", "command": "npx", "args": ["-y", "x"]}, "schoolinfo": {"type": "http", "url": "https://s"}}
eng.start(req("웹 페이지 index.html 성능 추적"))
cmd = seen["cmd"]
check("명령에 --setting-sources·--plugin-dir", "--setting-sources" in cmd and cmd[cmd.index("--setting-sources") + 1] == "project,local" and cmd.count("--plugin-dir") >= 2, cmd)
check("--settings 에 막기 규칙", any('"deny"' in str(a) for a in cmd), cmd)
cfg = cmd[cmd.index("--mcp-config") + 1]
mc = json.load(open(cfg))["mcpServers"]
check("이 일의 MCP 설정: plop 허락 중계 + 맞는 사용자 MCP 만", set(mc) == {"plopgate", "chrome-devtools"}, mc)
check("MCP 설정 파일은 나만 읽기(600)", oct(os.stat(cfg).st_mode & 0o777) == "0o600", oct(os.stat(cfg).st_mode))
eng.start(req("웹 페이지 index.html 고치기", light=True))
mc = json.load(open(seen["cmd"][seen["cmd"].index("--mcp-config") + 1]))["mcpServers"]
check("가벼운 일은 허락 중계만", set(mc) == {"plopgate"}, mc)
kit.user_mcp = kit_user
json.dump({"ram_gate": False, "job_kit": {"off": True}}, open(T + "/data/config.json", "w"))
config.reload()
eng.start(req("웹 페이지 index.html 고치기"))
check("job_kit off 면 예전 명령 그대로(사용자 설정 그대로)", "--setting-sources" not in seen["cmd"] and "--plugin-dir" not in seen["cmd"], seen["cmd"])

print("\n%d개 모두 통과" % ok_n)
