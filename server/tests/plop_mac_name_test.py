"""맥 클라이언트의 새 이름과 기존 설치본을 구별해 업데이트 상태를 확인한다."""
import os
import sys
import tempfile
from pathlib import Path
from unittest.mock import Mock, patch
import subprocess

with tempfile.TemporaryDirectory() as d:
    os.environ['PLOP_DATA'] = d
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    import appupdate, fixrelease, oldnames

    target = next(t for t in appupdate.TARGETS if t['key'] == 'plop-mac')
    assert target['process'] == 'plop'
    with patch.object(appupdate.subprocess, 'run', return_value=Mock(returncode=0)) as proc:
        assert appupdate.Updater._opened(target, '')
        args = proc.call_args.args[0]
    assert args[:2] == ['/usr/bin/pgrep', '-f']
    def matches(command):
        # pgrep and grep -E use POSIX extended regular expressions.
        return subprocess.run(['grep', '-Eq', args[2]], text=True, input=command).returncode == 0
    for root in ('/Applications', os.path.expanduser('~/Applications')):
        for name in [x.rstrip('/') for x in oldnames.MAC_APPS]:   # 지금 이름과 먼저 나간 이름
            path = f'{root}/plop.app/Contents/MacOS/{name}'
            assert matches(path) and matches(path+' -AppleLanguages (ko)')
            assert not matches(path+'-helper')
    for path in ('plop open', '/usr/local/bin/plop', '/tmp/plop.app/Contents/MacOS/plop',
                 '/Applications/plop.app/Contents/MacOS/plop-server'):
        assert not matches(path)

    for agent, client in [('plop/20261221 CFNetwork/1 Darwin/25', '맥'), ('HubMac/123', '맥'), ('Hub/123', '아이폰')]:
        store = Mock()
        pending = ['맥', '아이폰', '웹']
        store.get.return_value = {'42': dict(restart=False, waiting=pending)}
        fixrelease.delivered(store, agent)
        assert client not in pending and len(pending) == 2
        store.note.assert_called_once()
print('PASS Mac app name, process paths and legacy clients')
