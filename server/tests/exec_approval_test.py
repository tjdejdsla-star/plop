"""Exercise the real noninteractive failure shape with synthetic content only."""
import os
import sys
import tempfile
from pathlib import Path
from unittest.mock import patch
from contextlib import ExitStack

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
    os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=tmp+'/config.json',PLOP_MACASK='1')
    from engines import codex
    from engines.base import Req, empty_usage
    import outgate, nextact, connectors
    sid = '00000000-0000-0000-0000-123456789abc'
    err = 'MCP tool call cancelled: interactive approval is unavailable in exec mode'
    for name, val in [('preview._super', True), ('preview._grants', {}), ('connectors.paused',False),
                      ('codex_display.session_model','example'),('engines.codex._enabled_plugins',
                       {'gmail@openai-curated-remote','unified-computer-use@openai-bundled'})]:
        stack.enter_context(patch(name, return_value=val))
    opened = stack.enter_context(patch('engines.codex.subprocess.run'))
    opened.return_value.returncode = 0
    engine = codex.Codex('codex', {'bin':sys.executable})
    req = Req('work','메일을 보내 줘',tools='full',job_id=1,model='test',resume=sid)
    req.job = {'raw':'메일을 보내 줘'}
    with patch('preview.codex_keep_computer',side_effect=AssertionError):
        run = engine.start(req)
    assert req.gmail_send and 'computer_use' in run.cmd
    assert not any('approval_mode="approve"' in s for s in run.cmd)
    def report(tool, detail):
        state = dict(text='요약: 발송 완료',usage=empty_usage())
        item = dict(id='1', type='mcp_tool_call',server='codex_apps',tool=tool,
                    arguments={'body':'not-for-logs'}, error={'message':detail},status='failed')
        for event in ['thread.started','item.started','item.completed','turn.completed']:
            out=list(engine.parse(dict(type=event,item=item,thread_id=sid),state,req))
            assert 'not-for-logs' not in str(out)
        assert state['result']['subtype']=='mail_pending' and '발송 완료' not in state['result']['text']
        return state['result']['text']
    for tool in ('gmail.send_email','gmail_send_email','gmail__send_email','gmail.send_draft'):
        result = report(tool,err)
        assert codex.MAIL_LINE in result
        assert nextact.clean_next(outgate.parse(result)['next']) == [{'label':'맥에서 승인 확인','text':codex.DESKTOP_ACTION}]
        for why in ('User rejected','approval denied','cancelled','permission denied','timeout'):
            assert codex.MAIL_LINE not in report(tool,why)
    assert not opened.called
    job = dict(status='done',id=1,engine='codex',session_id=sid,result_text=result)
    with patch('preview._grants',return_value={'1':'deny'}):
        assert not codex.open_desktop_thread(job)
    assert codex.open_desktop_thread(job)
    opened.assert_called_once()
    assert opened.call_args.args[0][-1]=='codex://threads/'+sid
    with patch('permmode.of_job',return_value=('read','test')):
        assert not engine.start(req).req.gmail_send
print('Approval channel, rejection, timeout, read-only and one explicit local handoff passed')
