"""Loopback route + real plop CLI client + optional browser with synthetic server and fake Google."""
import json
import os
import subprocess
import sys
import tempfile
import threading
import urllib.request
import urllib.error
import urllib.parse
from pathlib import Path
from unittest.mock import patch, Mock

here = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(here))
with tempfile.TemporaryDirectory() as tmp:
    os.environ.update(HUB_WORK_DIR=tmp, HUB_DATA=tmp, HUB_CONFIG=tmp+'/config.json', HUB_PROBE='0',
                      HUB_SELF_RESTART='0', HUB_SIGNALS='0', HUB_KEYBOX_STORE=tmp + '/fake')
    Path(tmp, 'config.json').write_text('{"perm_level":"super"}')
    import server, direct, plopcall, keybox, direct_google
    srv = server.ThreadingHTTPServer(('127.0.0.1', 0), server.H)
    srv_addr = 'http://127.0.0.1:%d' % srv.server_port
    server.STORE = store = Mock()
    job = dict(id=10, status='running', started=1)
    store.job.return_value = job
    store.q.return_value = [job]
    store.add_ask.return_value = 44
    store.wait_ask.return_value = {'status':'allowed'}
    server.current_port = lambda: srv.server_port
    tools = here/'tools'/'plop_mcp.py'
    direct.install(server)
    plopcall.install(server)
    server.permmode.LOOKUP = lambda jid: {'src':'web'}
    fake_mac = dict(accessibility=False, screen=True, apps=list(direct.mac.APPS))
    with patch('direct_mac.status', return_value=fake_mac), patch('direct_mac.settings') as settings, \
            patch('direct_google._request', side_effect=AssertionError('unexpected external request')) as google:
        threading.Thread(target=srv.serve_forever, daemon=True).start()
        try:
            def check(path, data=None, headers=None, code=200):
                body = None if data is None else json.dumps(data).encode()
                req = urllib.request.Request(srv_addr+path, data=body, headers=dict({'Content-Type':'application/json'}, **(headers or {})))
                try:
                    with urllib.request.urlopen(req, timeout=5) as r:
                        actual, result = r.status, r.read().decode()
                except urllib.error.HTTPError as err:
                    actual, result = err.code, err.read().decode()
                assert actual == code, (actual,path,result[:50])
                return result
            rows = [dict(id=i,mac=False,kind=k,job_id=10) for i,k in enumerate(['플롭 직접 전송','플롭 본문 변경','일반'],1)]
            h = Mock()
            h.body.return_value = {'ids':[1,2,3],'allow':True}
            with patch.object(store, 'q', return_value=rows), patch.object(server,'WORKER',Mock()):
                assert server.H.r_asks_selected(h,{})['decided']==[3]
                assert server.H.r_asks_allow(h,{})['allowed']==[3]
            panel = '/internal/direct'
            assert '__NONCE__' not in check(panel)
            assert json.loads(check(panel+'/state'))['mac'] == fake_mac
            assert json.loads(check(panel+'/access')) == dict(fake_mac, pid=os.getpid())
            check(panel+'/access', headers={'X-Forwarded-For':'plop-link'}, code=403)
            check(panel+'/access', headers={'Host':'somewhere.invalid:8787'}, code=403)
            check(panel+'/state', headers={'X-Forwarded-For':'plop-link'}, code=403)
            with patch('direct_mac.status', side_effect=AssertionError('polling must not check Mac permissions')):
                assert json.loads(check(panel+'/google'))['last'] is None
            check(panel+'/google', headers={'X-Forwarded-For':'plop-link'}, code=403)
            check(panel+'/google', headers={'Host':'somewhere.invalid:8787'}, code=403)
            check(panel, {'action':'settings'}, code=403)
            check(panel, {'action':'connect'}, {'Origin':srv_addr,'X-Plop-Settings':'direct'}, code=400)
            check('/internal/plop/plop_gmail_send', {}, code=401)
            settings.assert_not_called()
            if '--browser' in sys.argv:
                subprocess.run(['node', str(here/'tests'/'direct_browser_test.cjs'), srv_addr], check=True, timeout=50)
            google.assert_not_called()
            keybox._store_put(direct_google.KEY, json.dumps(dict(version=1, id='test', secret='fake-secret', refresh='fake-refresh',
                                     grant='g', uid='test', email='sender@example.invalid', services=['mail'])))
            google.side_effect = [dict(access_token='synthetic',expires_in=3600), dict(id='fake_receipt')]
            def call():
                r=subprocess.run([sys.executable,str(tools),'call','plop_gmail_send','-'],env=dict(os.environ,**plopcall.server_entry(10)['env']),
                  input=json.dumps(dict(to='test@example.invalid',subject='sample',body='not a real message')),capture_output=True,text=True,timeout=8)
                assert r.returncode==0 and 'fake-secret' not in r.stdout, r.stdout
                return json.loads(r.stdout)
            assert call()['id']=='fake_receipt' and call()['already_completed'] is True
            assert google.call_count==2 and store.add_ask.call_count==1
            assert 'fake-refresh' not in check(panel+'/state')
            if '--browser' in sys.argv:   # sign-in dialogs. The OAuth code names what the fake account allows.
                import aiaccounts
                keybox._store_del(direct_google.KEY2)
                direct_google._last = None
                aiaccounts.install(server)
                def fake(endpoint, data=None, **_):
                    if endpoint == direct_google.PROFILE:
                        return dict(id=fake.uid, email=fake.uid + '@example.invalid', verified_email=True)
                    fake.uid, allowed = dict(urllib.parse.parse_qsl(data.decode()))['code'].split('-')
                    return dict(access_token='synthetic', refresh_token='fake-refresh',
                                scope=' '.join(v for k, v in direct_google.SCOPE.items() if k in allowed))
                google.side_effect = fake
                stale = patch.object(direct_google, '_stale', type('S', (set,), {'__contains__': lambda self, g: Path(tmp, 'stale').exists()})())
                with stale, patch.object(aiaccounts, 'listing', return_value={'items': []}) as listing:
                    subprocess.run(['node', str(here/'tests'/'google_add_browser_test.cjs'), srv_addr, tmp+'/stale'], check=True, timeout=55)
                    # The refresh button was pressed once. Waiting itself must not probe the AI accounts again.
                    assert sum(bool(c.kwargs.get('fresh')) for c in listing.call_args_list) == 1
            print('HTTP, browser origin, relay restrictions, job key, stdin, fake send, and retry suppression passed')
        finally:
            direct_google.cancel()
            srv.shutdown()
            srv.server_close()
