"""격리된 합성 이벤트만 사용한다. 계정, CLI 실행, 열린 앱, 실 DB가 필요 없다."""
import ast
import _kit  # noqa: F401  진짜 AI·gh 대신 빈 도구 (12-17 점검 높음 25)
from contextlib import ExitStack
from pathlib import Path
from types import SimpleNamespace
import sys
import time
import unittest
from unittest.mock import Mock, patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
import connectors
import nextact
import outgate
import permmode
from engines import codex
from engines.base import Req, empty_usage

SID = "00000000-0000-4000-8000-000000000000"
GMAIL = "gmail@openai-curated-remote"
DRIVE = "google-drive@openai-curated-remote"
FAIL = "approval unavailable"
BAD_REPORT = "요약: 끝났어요.\n못 한 것: 없음\n올리기: 다시\n다음: 재전송 | 다시 보내 줘"
SEND = "gmail_send_email"


def handler(store, worker):
    # server를 import하면 전역 DB가 연결된다. 실제 요청 처리 메서드만 가짜 저장소에 붙인다.
    tree = ast.parse((ROOT / "server.py").read_text(encoding="utf-8"))
    cls = next(n for n in tree.body if isinstance(n, ast.ClassDef) and n.name == "H")
    method = next(n for n in cls.body if isinstance(n, ast.FunctionDef) and n.name == "r_job_act")
    env = dict(STORE=store, WORKER=worker, MAX_BODY=1, MAX_UPLOAD=1, Bad=ValueError)
    exec(compile(ast.Module(body=[method], type_ignores=[]), "server.py", "exec"), env)
    return env["r_job_act"]


class Mail(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)
        def mock(name, value):
            return stack.enter_context(patch(name, return_value=value))
        self.settings = {"perm_level": "basic"}
        mock("config.get", self.settings)
        mock("config.profile_dir", None)
        self.screen = mock("preview.codex_keep_computer", False)
        self.grant = mock("preview._grants", {"7": "allow"})
        self.super = mock("preview._super", False)
        self.plugins = mock("engines.codex._enabled_plugins", {GMAIL, DRIVE, codex._CUA})
        self.paused = mock("connectors.paused", False)
        self.saw = mock("connectors.saw", None)
        self.lookup = mock("codex_display.session_model", "mock")
        self.open = mock("engines.codex.subprocess.run", SimpleNamespace(returncode=0))
        stack.enter_context(patch.dict("os.environ", PLOP_MACASK="1", PLOP_SUPER="1"))
        self.run_cli()

    def run_cli(self, raw="메일 보내 줘", **conf):
        req = Req("work", raw, job_id=7, resume=SID, tools="full", model="test")
        req.job = {"raw": raw}
        self.run_ = codex.Codex("codex", dict(conf, bin=sys.executable)).start(req)
        self.state = {"text": "", "usage": empty_usage(), "plain": [], "result": None}
        self.event("thread.started", thread_id=SID)
        return self.run_.cmd

    def event(self, event, **fields):
        run = self.run_
        events = list(run.engine.parse(dict(type=event, **fields), self.state, run.req))
        self.assertNotIn("PRIVATE_FIXTURE", str(events))
        return events

    def tool(self, error=FAIL, name=SEND, status="completed", start_only=False):
        item = dict(type="mcp_tool_call", server="codex_apps", tool=name, id="fake",
                    arguments={"marker": "PRIVATE_FIXTURE"})
        self.event("item.started", item=item)
        if not start_only:
            item.update(status=status, result={"isError": bool(error), "content": [{"text": error + " PRIVATE_FIXTURE"}]})
            return self.event("item.completed", item=item)[-1]

    def finish(self, text=BAD_REPORT, end="turn.completed"):
        self.state["text"] = text
        if end:
            self.event(end, error={"message": "synthetic failure"})
        events = list(self.run_._finish(self.state, 0 if end == "turn.completed" else 1,
                                       ["non-interactive; rejects approval requests"], time.time(), False))
        res = events[-1]
        self.assertNotIn("PRIVATE_FIXTURE", str(events))
        return res

    def test_transfer_before_old_screen_consent(self):
        self.screen.return_value = True
        for raw, plugin in (("메일 발송해 줘", GMAIL), ("메일 첨부파일 받아 줘", GMAIL),
                            ("드라이브에 올려 줘", DRIVE)):
            for lean in (True, False):
                cmd = self.run_cli(raw, lean=lean)
                disabled = next(a for a in cmd if a.startswith("plugins="))
                self.assertNotIn(plugin, disabled)
                self.assertIn(codex._CUA, disabled)
                if self.run_.req.gmail_send:
                    self.assertIn('apps._default.default_tools_approval_mode="prompt"', cmd)
                self.assertFalse(any("auto_review" in x or "never" in x for x in cmd))
        self.screen.assert_not_called()

    def test_disabled_read_only_and_absent_fail_closed(self):
        self.settings.update(perm_level="super", perm_jobs={"7": "read"})
        for lean in (False, True):
            self.assertIn("plugins", self.run_cli(lean=lean))
            self.assertEqual(permmode.effective(), "super")
        self.settings.update(perm_jobs={}, permissions={"send": "block"})
        self.assertIn("plugins", self.run_cli())
        self.settings.clear()
        self.paused.return_value = True
        self.assertIn("plugins", self.run_cli(lean=False))
        self.paused.return_value = False
        self.plugins.return_value = {DRIVE}
        self.assertIn("plugins", self.run_cli())
        self.plugins.side_effect = OSError()
        self.assertIn("plugins", self.run_cli(lean=False))

    def test_super_confirms_external_delivery_and_honors_outside_cap(self):
        self.settings.update(perm_level="super")
        self.assertIn('apps._default.default_tools_approval_mode="prompt"', self.run_cli())
        self.assertEqual(codex._transfer_mode(7, "outbox"), "ask")
        self.assertEqual(codex._transfer_mode(7, "send"), "ask")
        self.assertEqual(codex._transfer_mode(7, "tools"), "allow")
        with patch("permmode.LOOKUP", return_value={"src": "webhook"}):
            self.assertIn('apps._default.default_tools_approval_mode="prompt"', self.run_cli())

    def test_negated_send_and_read_do_not_route_as_outbox(self):
        for raw in ("메일 보내지 말고 초안만 작성해 줘", "메일 발송하지 마", "메일 전송하지 말고 확인해 줘",
                    "지메일 초안만 작성해 줘", "메일 발송 오류 고치기", "메일 확인해 줘"):
            self.assertNotEqual(connectors.detect(raw)["act"], "out", raw)

    def test_approval_card_and_no_retry(self):
        for error in (FAIL, "elicitation not supported", "non-interactive client cannot request approval",
                      "approval prompt is not available", "승인 창을 열 수 없어요"):
            self.run_cli()
            self.assertTrue(self.tool(error)["is_error"])
            result = self.finish()
            self.assertEqual(result["subtype"], "mail_pending")
            self.assertNotIn("올리기:", result["text"])
            self.assertNotIn("재전송", result["text"])
            rewrite = Mock(return_value=None)
            report = outgate.gate(result["text"], rewrite=rewrite, lv="easy")
            rewrite.assert_not_called()
            self.assertIn("승인 창", report["missed"])
            self.assertIn("직접 승인", report["missed"])
            self.assertFalse(nextact.needs_fill(report))
            buttons = nextact.for_done({"id": 7}, report, {"result_text": result["text"]})
            self.assertEqual([(b["do"], b["text"]) for b in buttons if b.get("do") == "follow"],
                             [("follow", codex.DESKTOP_ACTION)])
            self.assertTrue(buttons[0]["primary"])
        self.open.assert_not_called()
        self.saw.assert_not_called()

    def test_exec_cancellation_and_user_refusal_are_distinct(self):
        reason = "MCP tool call cancelled: interactive approval is unavailable in exec mode"
        self.grant.return_value = {}
        self.super.return_value = True
        for name in ("gmail.send_email", "gmail__send_email", "gmail_send_email", "gmail.send_draft"):
            self.run_cli()
            self.tool(reason, name=name, status="failed")
            self.assertIn(codex.MAIL_LINE, self.finish()["text"])
            self.run_cli()
            self.tool("user rejected; " + reason, name=name, status="failed")
            self.assertNotIn(codex.MAIL_LINE, self.finish()["text"])
        self.open.assert_not_called()

    def test_refusal_auth_and_ambiguous_results(self):
        for error, status, hint in (("User cancelled MCP tool call", "failed", "취소"),
                                    ("approval denied", "failed", "거절"),
                                    (FAIL, "cancelled", "취소"),
                                    ("invalid_grant", "failed", "인증"),
                                    ("permission denied", "failed", "접근"),
                                    ("network timeout", "failed", "보낸편지함")):
            self.run_cli()
            self.tool(error, status=status)
            result = self.finish()
            self.assertIn(hint, result["text"])
            self.assertNotIn("재전송", result["text"])
            self.assertEqual(outgate.parse(result["text"])["next"], [])
        self.open.assert_not_called()

    def test_failure_after_send_or_unexpected_exit(self):
        for end in ("turn.failed", "error", None):
            self.run_cli()
            self.tool()
            result = self.finish("", end)
            self.assertEqual(result["subtype"], "mail_pending")
            self.assertIn(codex.MAIL_LINE, result["text"])
            self.run_cli()
            self.tool(start_only=True)
            result = self.finish("", end)
            self.assertIn("보낸편지함", result["text"])
            self.assertNotIn(codex.MAIL_LINE, result["text"])
        self.open.assert_not_called()

    def test_timeout_prevents_automatic_handoff_but_respects_cancel(self):
        for timeout in (True, False):
            self.run_cli()
            self.tool(start_only=True)
            self.run_.killed = True  # CLI 시간 제한도 kill 상태가 된다. 프로세스는 실행하지 않는다.
            events = list(self.run_._finish(self.state, 1, ["PRIVATE_FIXTURE"], time.time(), timeout))
            self.assertNotIn("PRIVATE_FIXTURE", str(events))
            self.assertEqual(events[-1]["ok"], timeout)
            if timeout:
                self.assertEqual(events[-1]["subtype"], "mail_pending")
                self.assertIn("보낸편지함", events[-1]["text"])
        self.open.assert_not_called()

    def test_followup_with_no_mail_keyword_watches_events_without_enabling_plugins(self):
        cmd = self.run_cli("첨부파일로 전달하기")
        self.assertFalse(self.run_.req.gmail_send)
        self.assertIn("plugins", cmd)
        self.tool("MCP tool call cancelled: interactive approval is unavailable in exec mode",
                  name="gmail.send_email", status="failed")
        result = self.finish()
        self.assertIn(codex.MAIL_LINE, result["text"])
        self.assertEqual(result["subtype"], "mail_pending")
        self.run_cli("이전 일 이어가기")
        self.tool(start_only=True)
        self.assertEqual(self.finish(end="turn.failed")["subtype"], "mail_pending")
        self.paused.return_value = True
        self.run_cli("이전 일 이어가기")
        self.tool()
        self.assertNotIn(codex.MAIL_LINE, self.finish()["text"])
        self.open.assert_not_called()

    def test_warning_alone_and_other_tools_are_not_send_failures(self):
        plain = "요약: 상태만 확인했어요.\n못 한 것: 없음"
        self.assertEqual(self.finish(plain)["text"], plain)
        for tool in ("gmail_read_email", "gmail_create_draft", "google_drive_upload_file"):
            self.run_cli()
            self.tool(name=tool)
            self.assertNotIn(codex.MAIL_LINE, self.finish()["text"])

    def test_success_clears_previous_error(self):
        self.tool()
        self.tool("", name="gmail_send_draft")
        report = "요약: 확인을 마쳤어요.\n못 한 것: 없음"
        self.assertEqual(self.finish(report)["text"], report)
        self.saw.assert_called_once()

    def test_manual_path_for_missing_permission_or_other_profile(self):
        for grant, profile in (({}, ""), ({"7": "deny"}, ""), ({"7": "allow"}, "other")):
            self.grant.return_value = grant
            self.run_cli(profile=profile)
            self.tool()
            text = self.finish()["text"]
            self.assertNotIn(codex.MAIL_LINE, text)
            self.assertIn("같은 계정", text)
        self.open.assert_not_called()

    def test_stale_session_profile_or_permission(self):
        self.tool()
        job = dict(id=7, engine="codex", session_id=SID, status="done", result_text=self.finish()["text"])
        for fields in ({"id": 8}, {"status": "running"}, {"engine": "other"}, {"session_id": SID + "?prompt=x"},
                       {"session_id": 123}, {"result_text": "없음"}, {"result_text": codex.MAIL_LINE}):
            self.assertFalse(codex.open_desktop_thread(dict(job, **fields)))
        self.settings["engines"] = {"codex": {"profile": "other"}}
        self.assertFalse(codex.open_desktop_thread(job))
        self.settings.clear()
        self.paused.return_value = True
        self.assertFalse(codex.open_desktop_thread(job))
        self.paused.return_value = False
        self.settings.update(perm_level="read")
        self.assertFalse(codex.open_desktop_thread(job))
        self.settings.clear()
        self.grant.return_value = {"7": "super"}
        self.super.return_value = False
        self.assertFalse(codex.open_desktop_thread(job))
        self.super.return_value = True
        self.lookup.return_value = None
        self.assertFalse(codex.open_desktop_thread(job))
        self.open.assert_not_called()

    def test_click_only_opens_stored_thread(self):
        self.tool()
        job = dict(id=7, engine="codex", session_id=SID, status="done", result_text=self.finish()["text"])
        store, worker = Mock(), Mock()
        post = handler(store, worker)
        data = {"text": codex.DESKTOP_ACTION, "url": "https://invalid.invalid", "session_id": "foreign"}
        client = SimpleNamespace(_job=lambda _: job, body=lambda _: data)
        self.open.assert_not_called()
        self.assertEqual(post(client, {}, "7", "followup"), {"ok": True, "opened": True})
        self.open.assert_called_once()
        self.assertEqual(self.open.call_args.args[0], ["/usr/bin/open", "-b", "com.openai.codex", "codex://threads/" + SID])
        data.update(files=["fake"])
        with self.assertRaises(ValueError):
            post(client, {}, "7", "followup")
        self.open.assert_called_once()
        data.pop("files")
        self.open.return_value.returncode = 1
        with self.assertRaises(ValueError):
            post(client, {}, "7", "followup")
        store.update_job.assert_not_called()
        worker.wake.set.assert_not_called()


if __name__ == "__main__":
    unittest.main(argv=[__file__], verbosity=2)
