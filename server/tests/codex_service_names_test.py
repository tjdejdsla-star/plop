"""Run against synthetic CLI events, without opening real connections."""
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
with tempfile.TemporaryDirectory() as tmp:
    os.environ.update(PLOP_DATA=tmp, PLOP_CONFIG=tmp + '/config.json')
    import connectors
    for sep in ('.', '_', '__'):
        for service, act, kind, level in [
            ('gmail','send_email','mail','out'),
            ('gmail','create_draft','mail','write'),
            ('gmail','search_email_ids','mail','read'),
            ('google_drive','get_file_metadata','drive','read'),
            ('google_drive','upload_file','drive','write'),
            ('google_drive','delete_file','drive','remove'),
            ('google_calendar','list_events','calendar','read'),
        ]:
            name = 'mcp__codex_apps__' + service + sep + act
            assert connectors._bits(name) == (service,act)
            assert connectors.service_of(name) == kind
            assert connectors.level_of(name) == level
    assert connectors._bits('mcp__codex_apps__gmailx.send_email')[0] == 'codex_apps'
    assert connectors.classify('mcp__codex_apps__gmail.send_email')[0] == 'outbox'
print('Verified 21 action classifications')
