"""화면 조작 허용 여부와 Codex의 실제 실행 인자, 기록 범위를 함께 검사한다."""
import json
import os
import sys
from unittest.mock import patch

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
import preview
from engines.base import Req
from engines.codex import Codex


def launch(prompt="화면 읽기", role="work", tools="full", job_id=1, resume=None, **conf):
    req = Req(role, prompt, tools=tools, job_id=job_id, resume=resume, model="test")
    return Codex("codex", dict(conf, bin=sys.executable)).start(req)


def catalog(*ids):
    return json.dumps({"installed": [{"pluginId": k, "installed": True, "enabled": True} for k in ids]})


cu = "computer-use@openai-bundled"
unified = "unified-computer-use@openai-bundled"
history = "computer-history@openai-bundled"
with patch("preview.mac_ok", return_value=True) as allow, patch(
        "engines.codex.subprocess.check_output", return_value=catalog(cu, unified, history, "extra@test")) as plugins:
    for run in (launch("글 요약\n\n[꾸러미 스킬]\ncomputer-use"), launch(tools="read"),
                launch(tools="none"), launch(role="review"), launch(job_id=None)):
        assert "plugins" in run.cmd and "computer_use" in run.cmd
    assert not allow.called and not plugins.called
    print("통과 일반·검토·읽기·도구 금지·번호 없는 실행에서 카드와 연결 없음")
    for prompt in ("화면을 읽어 줘", "앱 전환", "브라우저에서 로그인", "버튼을 눌러", "앱스토어 한국어 검색 정보 등록", "Codex 브라우저 연결 서비스 복구"):
        run = launch("[맡은 일] 확인\n\n[사용자가 쓴 원문 - 이것이 기준이다]\n" + prompt)
        allow.assert_called_with(1, ["computer_use"])
        assert "cua_repl.js" in run.stdin_text and "workspace-write" in run.cmd
        assert "chronicle" in run.cmd and "notify=[]" in run.cmd and "mcp_servers.node_repl.enabled=false" in run.cmd
        assert not {"plugins", "computer_use", "browser_use"}.intersection(run.cmd)
        off = next(a for a in run.cmd if a.startswith("plugins="))
        assert history in off and "extra@test" in off and unified not in off and cu not in off
    print("통과 허용된 새 작업은 공식 연결만 유지하고 기록과 알림은 끔")
    with patch("preview._grants", return_value={"1": "allow"}):
        resumed = launch("계속", resume="abc")
        assert "cua_repl.js" in resumed.stdin_text and 'sandbox_mode="workspace-write"' in resumed.cmd
        assert "plugins" in launch("계속", job_id=2, resume="def").cmd
    print("통과 이어서 하는 같은 일만 허용 유지")
    plugins.return_value = catalog(cu)
    assert "plugins" in launch().cmd
    plugins.side_effect = OSError()
    assert "plugins" in launch().cmd
    print("통과 공식 연결 미설치나 탐색 실패 시 닫힘")
    plugins.reset_mock()
    allow.return_value = False
    assert "plugins" in launch().cmd
    assert unified in str(launch(lean=False).cmd) and not plugins.called
    print("통과 거절하면 실행 설정과 무관하게 화면 연결 차단")

item = dict(type="mcp_tool_call", server="cua_repl", tool="js", arguments={"code": "입력예시"},
            result={"content": "화면예시", "isError": True})
for event in ("item.started", "item.completed"):
    events = list(run.engine.parse(dict(type=event, item=item), {}, run.req))
    assert "입력예시" not in str(events) and "화면예시" not in str(events)
assert events[-1]["is_error"]
print("통과 화면 조작의 입력과 응답은 작업 기록에서 제외하고 오류 상태만 보존")

from engines import codex
from engines.base import empty_usage
import nextact
import outgate

drive_plugin = "google-drive@openai-curated-remote"
mail_plugin = "gmail@openai-curated-remote"
with patch("preview.codex_keep_computer", return_value=False), patch("connectors.paused", return_value=False) as paused, patch(
        "permissions.mode", return_value="ask") as permission, patch(
        "engines.codex._enabled_plugins", return_value={drive_plugin, mail_plugin, unified}):
    for raw, keep in (("메일 보내 줘", mail_plugin), ("메일 첨부 파일 받아 줘", mail_plugin),
                      ("구글 드라이브 폴더에 올려 줘", drive_plugin)):
        req = Req("work", raw, tools="full", job_id=7, model="test")
        req.job = {"raw": raw}
        run = Codex("codex", {"bin": sys.executable}).start(req)
        disabled = next(arg for arg in run.cmd if arg.startswith("plugins="))
        assert keep not in disabled and unified in disabled and "plugins" not in run.cmd
        assert "computer_use" in run.cmd and "workspace-write" in run.cmd
        assert 'apps._default.default_tools_approval_mode="prompt"' in run.cmd
    permission.return_value = "allow"
    assert not any("approval_mode" in arg for arg in Codex("codex", {"bin":sys.executable}).start(req).cmd)
    permission.return_value = "block"
    assert "plugins" in Codex("codex", {"bin":sys.executable}).start(req).cmd
    permission.return_value = "ask"
    paused.return_value = True
    assert "plugins" in Codex("codex", {"bin":sys.executable}).start(req).cmd
print("통과 메일 발송·첨부 수신·드라이브 업로드는 요청 서비스만 열고 꺼 둔 연결과 차단 설정을 지킴")

item_transfer = {"type":"mcp_tool_call", "server":"codex_apps", "tool":"gmail_send_email",
                 "arguments":{"body":"시험 본문"}, "result":{"isError":True,"content":"approval unavailable"}}
state_transfer = {"text":"요약: 전송 보류\n못 한 것: 메일을 보내지 못했어요.", "usage":empty_usage()}
for kind in ("item.started","item.completed","turn.completed"):
    events = list(run.engine.parse({"type":kind,"item":item_transfer}, state_transfer, run.req))
    assert "시험 본문" not in str(events)
    if kind == "item.completed":
        assert events[-1]["is_error"]
assert "승인 창" in state_transfer["result"]["text"]
print("통과 연결 도구의 승인 창 오류는 본문 없이 결과에 원인과 조치를 표시")

missing = "The browser access host is unavailable"
report = "요약: 화면 연결을 확인했어요.\n못 한 것: 브라우저 연결이 끊겼어요.\n다음: 없음"


def finish(error, answer=report, allowed=True, failed=True):
    state = {"usage": empty_usage(), "text": answer}
    req = Req("work", "브라우저 연결 복구", tools="full", job_id=1)
    req.codex_desktop = allowed
    call = dict(item, result={"content": [{"text": error}], "isError": failed})
    events = list(run.engine.parse(dict(type="item.completed", item=call), state, req))
    assert error not in str(events)
    list(run.engine.parse(dict(type="turn.completed"), state, req))
    return state["result"]["text"]


result = finish(missing)
assert codex.desktop_result(result) == result
assert nextact.clean_next(outgate.parse(result)["next"]) == [
    {"label": "맥에서 이어 열기", "text": codex.DESKTOP_ACTION}]
assert finish("Permission denied") == report and finish(missing, allowed=False) == report
assert finish(missing, failed=False) == report and finish(missing, "요약: 성공") == "요약: 성공"
assert codex.DESKTOP_LINE not in finish(missing, report + "\n로그인: https://example.org")
print("통과 실제 연결 실패에만 이어 열기 한 번, 권한 거절·일반 문구·로그인과 구분")

sid = "018fbc64-19ea-7db3-b958-0123456789ab"
job = dict(status="done", id=1, engine="codex", session_id=sid, result_text=result)
with patch("preview._grants", return_value={"1": "allow"}) as grant, \
        patch("codex_display.session_model", return_value="example") as model, \
        patch("engines.codex.subprocess.run") as opened, \
        patch.dict(os.environ, PLOP_MACASK="1"):
    for fields in ({"status":"running"}, {"id":2}, {"engine":"other"}, {"result_text":"없음"},
                   {"session_id":sid + "?prompt=hello"}, {"session_id":"file://example"}):
        assert not codex.open_desktop_thread(dict(job, **fields))
    grant.return_value = {"1": "deny"}
    assert not codex.open_desktop_thread(job)
    grant.return_value = {"1": "super"}
    with patch("preview._super", return_value=False):
        assert not codex.open_desktop_thread(job)
    grant.return_value = {"1": "allow"}
    model.return_value = None
    assert not codex.open_desktop_thread(job) and not opened.called
    print("통과 다른 일·진행 중·변조된 링크·거절·권한 해제·사라진 대화 차단")
    model.return_value = "example"
    opened.return_value.returncode = 0
    assert codex.open_desktop_thread(job)
    assert opened.call_args.args[0] == ["/usr/bin/open", "-b", "com.openai.codex", "codex://threads/" + sid]
    opened.return_value.returncode = 1
    assert not codex.open_desktop_thread(job)
    print("통과 번호만 사용해 동일 대화 열기 요청 구성, 앱 실행 실패 구분")
