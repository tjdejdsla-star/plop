"""Run without a Google account, Keychain writes, real Mac actions or external services."""
import base64
import hashlib
import http.client
import json
import os
import sys
import tempfile
import threading
import time
import unittest
import urllib.parse as url
from contextlib import ExitStack, contextmanager, nullcontext
from email import policy
from email.parser import BytesParser
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sandbox = tempfile.TemporaryDirectory()
root = Path(sandbox.name)
os.environ.update(HUB_DATA=str(root), HUB_CONFIG=str(root / 'config.json'), HUB_KEYBOX_STORE=str(root / 'keys'),
                  HUB_WORK_DIR=str(root), HUB_MACASK='1', HUB_SUPER='1')
import config
import connectors
import direct as d
import direct_google as g
import direct_mac as mac
import keybox
import plopcall
from engines.base import Req
from engines import codex

DOC = {'installed': {'client_id': 'fixture-1.apps.googleusercontent.com', 'client_secret': 'fixture-secret',
                     'token_uri': 'https://example.invalid/token'}}
ACCOUNT = 'sender@example.invalid'
PAYLOAD = dict(to='recipient@example.invalid', subject='합성 문서', body='이 내용은 외부에 보내지 않습니다.', files=['drafts/검사.txt'])
FILE = Path(config.workshop_dir()) / PAYLOAD['files'][0]
FILE.parent.mkdir(parents=True, exist_ok=True)
FILE.write_bytes(b'synthetic')
fake = dict(version=1, id=DOC['installed']['client_id'], secret='fixture-secret', refresh='fake-refresh',
            email=ACCOUNT, uid='1', grant='fixture-grant', services=['mail', 'drive'])


def callback(query, host=None):
    p = url.urlsplit(query['redirect_uri'][0])
    c = http.client.HTTPConnection('127.0.0.1', p.port, timeout=3)
    try:
        c.request('GET', '/?' + url.urlencode(query, doseq=True), headers={'Host': host or p.netloc})
        r = c.getresponse()
        return r.status, r.read().decode()
    finally:
        c.close()


class Base(unittest.TestCase):
    def setUp(self):
        self.addCleanup(g.cancel)
        g._access = None
        g._services = frozenset()
        (root/'keys'/g.KEY).unlink(missing_ok=True)
        (root/'keys'/g.CLIENT).unlink(missing_ok=True)
        self.stack = ExitStack()
        self.addCleanup(self.stack.close)
        self.request = self.stack.enter_context(patch.object(g, '_request', side_effect=AssertionError('unexpected network')))
        self.stack.enter_context(patch('config.get', return_value=dict(work_dir=str(root), workshop='_AI작업실', perm_level='super')))
        self.stack.enter_context(patch('direct_google.paused', return_value=False))


class OAuth(Base):
    def start(self):
        u = g.begin(DOC, ['drive', 'mail'])
        self.assertNotIn('fixture-secret', u)
        self.assertEqual(url.urlsplit(u).hostname, 'accounts.google.com')
        q = url.parse_qs(url.urlsplit(u).query)
        self.assertEqual(q['code_challenge_method'], ['S256'])
        self.assertEqual(q['code_challenge'][0], g._b64(hashlib.sha256(g._pending['verifier'].encode()).digest()))
        self.assertEqual(set(q['scope'][0].split()), set(g.SCOPE.values()) | {g.EMAIL})
        self.assertTrue(q['redirect_uri'][0].startswith('http://127.0.0.1:'))
        return dict(state=q['state'], redirect_uri=q['redirect_uri'], code=['fixture-code'])

    def test_loopback_state_host_exchange_refresh_and_revoke(self):
        q = self.start()
        with self.assertRaises(g.Problem):
            g.begin(DOC, ['mail'])
        self.assertEqual(callback(dict(q, state=['bogus']))[0], 400)
        self.assertEqual(callback(dict(q, state=q['state'] * 2))[0], 400)
        self.assertEqual(callback(q, 'example.invalid')[0], 400)
        self.request.assert_not_called()
        self.request.side_effect = [
            {'access_token': 'synthetic-access', 'scope': ' '.join(g.SCOPE.values()), 'refresh_token': 'fixture-refresh'},
            {'id': '123', 'email': ACCOUNT, 'verified_email': True},
            {'access_token': 'fresh-access', 'expires_in': 3600}, {}]
        code, body = callback(q)
        self.assertEqual(code, 200)
        self.assertNotIn('fixture-', body)
        state = g.status()
        self.assertEqual(state['email'], ACCOUNT)
        self.assertNotIn('fixture-', str(state))
        self.assertTrue(g.ready('mail', 'out'))
        grant = g.identity('mail')[0]
        self.assertEqual(g._access_for('mail', grant), 'fresh-access')
        self.assertEqual(g._access_for('drive', grant), 'fresh-access')
        self.assertEqual(self.request.call_count, 3)
        g.disconnect()
        self.assertFalse(g.status()['connected'])
        self.assertEqual([v.args[0] for v in self.request.call_args_list], [g.TOKEN, g.PROFILE, g.TOKEN, g.REVOKE])
        self.assertIn('code_verifier=', self.request.call_args_list[0].args[1].decode())

    def test_decline_cancel_and_timeout(self):
        self.assertEqual(callback(dict(self.start(), error='access_denied'))[0], 400)
        self.assertFalse(g.status()['connected'])
        self.start()
        flow = g._pending
        g.cancel()
        self.assertTrue(flow['closed'].is_set())
        self.assertFalse(g.status()['pending'])
        with patch.object(g, 'TIMEOUT', .1):
            self.start()
            end = time.monotonic() + 2
            while g._pending and time.monotonic() < end:
                time.sleep(.03)
            self.assertFalse(g.status()['pending'])
        self.request.assert_not_called()

    def test_reject_wrong_type_scopes_and_missing_refresh(self):
        for bad in [None, {'web': {}}, {'installed': {'client_id': 'bad'}}]:
            with self.assertRaises(g.Problem):
                g.begin(bad, ['mail'])
        for scopes in ([], ['openid'], ['drive', {}], 'mail'):
            with self.assertRaises(g.Problem):
                g.begin(DOC, scopes)
        for scope in ([g.SCOPE['mail']], list(g.SCOPE.values())):
            self.request.side_effect = [{'access_token': 'synthetic-access', 'scope': ' '.join(scope)}]
            self.assertEqual(callback(self.start())[0], 400)
            self.assertFalse(g.status()['connected'])

    def test_registration_preserves_no_untrusted_urls_and_discloses_no_secret(self):
        g.register(DOC)
        self.assertNotIn('example.invalid',keybox._store_get(g.CLIENT))
        self.assertTrue(g.status()['registered'])
        self.assertFalse(g.status()['connected'])
        self.assertNotIn('fixture-',str(g.status()))
        self.assertIsNone(keybox.get(g.CLIENT))
        self.assertFalse(g.ready('mail','out'))
        with self.assertRaises(g.Problem):
            g.register(DOC)
        self.assertTrue(g.begin(None,['mail']).startswith(g.AUTH))
        with self.assertRaises(g.Problem):
            g.forget()
        g.cancel()
        g.forget()
        self.assertFalse(g.status()['registered'])
        self.request.assert_not_called()

    def test_no_keybox_loan(self):
        keybox._store_put(g.KEY, json.dumps(fake))
        self.assertIsNone(keybox.get(g.KEY))
        self.assertFalse(keybox.has(g.KEY))
        with self.assertRaises(keybox.KeyboxError):
            keybox.put(g.KEY.upper(), 'overwrite')
        self.assertEqual(g.identity('mail')[1], ACCOUNT)

    def test_no_redirect_or_retry(self):
        self.assertIsNone(g.NoRedirect().redirect_request(None))
        with patch('urllib.request.build_opener') as opener:
            opener.return_value.open.side_effect = TimeoutError()
            with self.assertRaises(g.Ambiguous):
                ORIGINAL_REQUEST(g.MAIL, b'{}', 'fake', writing=True)
            opener.return_value.open.assert_called_once()
        self.assertEqual(g._desktop(DOC)[0], fake['id'])


class Job(Base):
    def setUp(self):
        super().setUp()
        keybox._store_put(g.KEY, json.dumps(fake))
        self.jid = int(time.time_ns() % 10**15)
        self.store = Mock()
        self.store.job.return_value = {'id': self.jid, 'status': 'running', 'started': 1}
        self.store.add_ask.return_value = 20
        self.store.wait_ask.return_value = {'status': 'allowed'}
        g.status()
        self.token = self.stack.enter_context(patch.object(g, '_access_for', return_value='fake'))
        self.request.side_effect = None
        self.request.return_value = {'id': 'receipt-1'}

    def send(self, data=PAYLOAD):
        return d.gmail_send(self.store, self.jid, data)

    def test_mail_mime_approval_and_stable_replay(self):
        result = self.send()
        self.assertTrue(result['ok'])
        self.assertIn(PAYLOAD['to'], self.store.add_ask.call_args.args[2])
        self.assertEqual(self.request.call_args.args[0], g.MAIL)
        message = BytesParser(policy=policy.default).parsebytes(base64.urlsafe_b64decode(json.loads(self.request.call_args.args[1])['raw']))
        self.assertEqual(message['From'], ACCOUNT)
        self.assertEqual(message['To'], PAYLOAD['to'])
        self.assertEqual(message['Subject'], PAYLOAD['subject'])
        self.assertEqual(message.get_body().get_content().strip(), PAYLOAD['body'])
        self.assertEqual(next(message.iter_attachments()).get_payload(decode=True), FILE.read_bytes())
        self.assertTrue(self.send()['already_completed'])
        self.request.assert_called_once()
        self.store.add_ask.assert_called_once()
        self.assertNotIn(PAYLOAD['to'].encode(), (root/'direct-receipts.db').read_bytes())

    def test_blocked_without_approval_or_running_job(self):
        self.store.job.return_value.update(status='queued')
        with self.assertRaises(PermissionError):
            self.send()
        self.store.job.return_value.update(status='running')
        for target, value in [('direct_google.paused', True), ('permmode.of_job', ('read', 'base')),
                              ('permmode._facts', {'src': 'webhook'}), ('permissions.policy', {'outbox': 'block'})]:
            with patch(target, return_value=value), self.assertRaises(PermissionError):
                self.send()
        self.store.add_ask.assert_not_called()
        self.request.assert_not_called()

    def test_super_sends_without_card_only_to_named_people(self):
        store = SimpleNamespace(q=lambda *_: [{'text': 'kim@example.invalid 에게 자료 보내 줘'}])
        job = {'entry_id': 1, 'followup': ''}
        told = lambda lv, to, kind='mail': bool(patch_level(lv) and d._told(store, 7, job, kind, ACCOUNT, {'to': to}))
        def patch_level(lv):
            level.return_value = (lv, 'base')
            return True
        with patch('permmode.of_job') as level:
            self.assertTrue(told('super', 'Kim@example.invalid'))
            self.assertTrue(told('super', ACCOUNT))
            self.assertTrue(told('super', '', 'drive'))
            for lv, to in [('auto', 'kim@example.invalid'), ('super', 'im@example.invalid'), ('super', 'kim@example.invalid.evil.com'),
                           ('super', 'other@example.invalid')]:
                self.assertFalse(told(lv, to), (lv, to))
            store.q = lambda *_: [{'text': 'kim@example.invalid 과 lee@example.invalid 에게'}]
            self.assertFalse(told('super', 'kim@example.invalid'))

    def test_denial_cannot_be_replayed(self):
        self.store.wait_ask.return_value = {'status': 'denied'}
        for _ in range(2):
            with self.assertRaises(PermissionError):
                self.send()
        self.store.add_ask.assert_called_once()
        self.request.assert_not_called()

    def test_timeout_or_invalid_response_is_not_retried(self):
        self.request.side_effect = g.Ambiguous('uncertain')
        with self.assertRaises(g.Ambiguous):
            self.send()
        with self.assertRaisesRegex(ValueError, '중복'):
            self.send()
        self.request.assert_called_once()

    def test_simultaneous_send_suppression(self):
        enter, release = threading.Event(), threading.Event()
        def wait(*_):
            enter.set()
            release.wait(4)
            return {'status': 'allowed'}
        self.store.wait_ask.side_effect = wait
        out = []
        t = threading.Thread(target=lambda: out.append(self.send()))
        t.start()
        self.assertTrue(enter.wait(1))
        try:
            with self.assertRaisesRegex(ValueError, '중복'):
                self.send()
        finally:
            release.set()
            t.join(4)
        self.assertTrue(out[0]['ok'])
        self.request.assert_called_once()

    def test_changed_job_cannot_send(self):
        def wait(*_):
            self.store.job.return_value = {'status': 'running', 'started': 2}
            return {'status': 'allowed'}
        self.store.wait_ask.side_effect = wait
        with self.assertRaises(PermissionError):
            self.send()
        self.request.assert_not_called()

    def test_switched_account_invalidates_approval(self):
        self.token = None
        with patch.object(g, '_access_for', ORIGINAL_ACCESS):
            def wait(*_):
                keybox._store_put(g.KEY, json.dumps(dict(fake, grant='new-grant')))
                return {'status': 'allowed'}
            self.store.wait_ask.side_effect = wait
            with self.assertRaisesRegex(g.Problem, '달라졌'):
                self.send()
        self.request.assert_not_called()

    def test_bad_recipient_headers_and_attachments(self):
        for fields in [{'to': 'x@e.invalid,y@e.invalid'}, {'subject': 'Title\r\nBcc: z@e.invalid'},
                       {'to': 'test@e.invalid\nX'}, {'bcc': 'not-allowed'}, {'files': ['../test.pdf']}]:
            with self.assertRaises((ValueError, PermissionError)):
                self.send(dict(PAYLOAD, **fields))
        link = FILE.parent/'link.txt'
        link.symlink_to(FILE)
        for name in ('drafts/../no.txt','/etc/passwd','drafts/credentials.txt','drafts/a.pem','drafts/link.txt','drafts/.private/x.pdf'):
            with self.assertRaises((ValueError, PermissionError)):
                d._file(name, 2048)
        self.store.add_ask.assert_not_called()

    def test_drive_checksum_and_receipt(self):
        content = FILE.read_bytes()
        self.request.return_value = {'id': 'drive-file', 'name': FILE.name, 'size': str(len(content)),
                                     'md5Checksum': hashlib.md5(content).hexdigest()}
        self.assertTrue(d.drive_upload(self.store, self.jid, {'file': str(FILE)})['ok'])
        self.assertIn('uploadType=multipart', self.request.call_args.args[0])
        self.assertIn(content, self.request.call_args.args[1])
        self.assertNotIn(b'parents', self.request.call_args.args[1])
        self.assertIn('multipart/related', self.request.call_args.args[3])
        self.request.return_value['size'] = '1'
        with self.assertRaises(g.Ambiguous):
            d.drive_upload(self.store, self.jid + 10, {'file': str(FILE)})

    def test_mcp_and_cli_route(self):
        self.assertNotIn('plop_gmail_send', plopcall.OUT_TOOLS)
        self.assertIn('plop_gmail_send', plopcall.TOOLS)
        self.assertNotIn('plop_mac', plopcall.cli_note({'id':7}, 'codex'))   # Super: direct_mac.guide 가 더 넓게 안내
        with patch('permmode.ultra', return_value=False):
            note = plopcall.cli_note({'id':7}, 'codex')
        for name in ['plop_gmail_send','plop_drive_upload','plop_mac']:
            self.assertIn(name, note)
        self.assertNotIn(fake['refresh'], note)
        self.assertIn('plop_gmail_send', connectors.guide('mail','out'))
        self.assertIn('plop_drive_upload', connectors.guide('drive','upload'))

    @unittest.skipUnless(hasattr(codex,'_transfer_args'), 'Codex external transfer integration is optional')
    def test_codex_prefers_direct_transfer(self):
        req = Req('work', '메일 발송해 줘', job_id=7, tools='full', model='test')
        req.job = {'raw': '메일 발송해 줘'}
        with patch('engines.codex._enabled_plugins', side_effect=AssertionError('external plugin')):
            run = codex.Codex('codex', {'bin': sys.executable}).start(req)
        self.assertIn('plugins', run.cmd)
        self.assertFalse(req.gmail_send)
        self.assertIn('plop_gmail_send', run.stdin_text)
        self.assertNotIn(fake['refresh'], run.stdin_text)

    def test_mac_off_readonly_and_change_of_permission(self):
        a = dict(action='inspect', app='textedit')
        with patch.object(mac, 'execute') as execute, patch('preview.mac_ok', return_value=True), patch('preview._grants', return_value={str(self.jid):'deny'}):
            with self.assertRaises(PermissionError):
                d.mac_control(self.store, self.jid, a)
            execute.assert_not_called()
        with self.assertRaises(ValueError):
            d.mac_control(self.store, self.jid, dict(action='open', app='terminal'))

    def test_mac_control_bound_to_job_window_action_and_use(self):
        a = mac.Native.__new__(mac.Native)
        a.cache = {}
        a.front = lambda app: nullcontext((7,'window'))
        a.walk = lambda win,app: [('button',('press','새로 고침','AXButton'))]
        a.label = lambda win,key: '제목'
        a.retain, a.release = lambda p:p, Mock()
        a.equal, a.cfstr = lambda x,y:x==y, nullcontext
        a.press = Mock(return_value=0)
        get_id = lambda: a.inspect(7,'notes')['controls'][0]['control']
        token = get_id()
        with self.assertRaises(ValueError):
            a.perform(8,'notes','press',token,None)
        with self.assertRaises(ValueError):
            a.perform(7,'notes','set_text',token,'문서')
        token = get_id()
        a.cache[7]['until'] = 0
        with self.assertRaises(ValueError):
            a.perform(7,'notes','press',token,None)
        token = get_id()
        with patch.object(a,'label',return_value='다른 문서'), self.assertRaises(ValueError):
            a.perform(7,'notes','press',token,None)
        a.press.assert_not_called()
        token = get_id()
        self.assertTrue(a.perform(7,'notes','press',token,None)['ok'])
        with self.assertRaises(ValueError):
            a.perform(7,'notes','press',token,None)
        a.press.assert_called_once_with('button','AXPress')
        self.assertFalse(a.cache)

    def test_mac_body_change_requires_approval(self):
        payload = dict(app='notes', action='set_text', text='합성 문서', control='fixture')
        with patch.object(mac, 'execute') as execute, patch('preview.mac_ok', return_value=True), patch('preview._grants', return_value={str(self.jid):'allow'}):
            self.store.wait_ask.return_value = {'status':'denied'}
            with self.assertRaises(PermissionError):
                d.mac_control(self.store, self.jid, payload)
            execute.assert_not_called()
            self.assertEqual(self.store.add_ask.call_args.args[0],'플롭 본문 변경')
            self.store.wait_ask.return_value = {'status':'allowed'}
            d.mac_control(self.store, self.jid, payload)
            execute.assert_called_once_with(self.jid, payload)

    def test_page_requires_local_host_and_post_origin(self):
        h = Mock(headers={'Host':'127.0.0.1:8787'})
        bad = lambda code, message: ValueError(str(code))
        d._local(h, bad)
        with self.assertRaises(ValueError):
            d._local(h, bad, True)
        h.headers.update({'Origin':'http://127.0.0.1:8787', 'X-Plop-Settings':'direct'})
        d._local(h, bad, True)
        for name, value in [('Origin', 'https://example.invalid'), ('X-Forwarded-Host', 'evil.invalid'), ('Host', 'relay.invalid')]:
            with patch.dict(h.headers, {name:value}), self.assertRaises(ValueError):
                d._local(h, bad, True)


ORIGINAL_ACCESS = g._access_for
ORIGINAL_REQUEST = g._request
if __name__ == '__main__':
    unittest.main(verbosity=2)
