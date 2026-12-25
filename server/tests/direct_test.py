"""Run without a Google account, Keychain writes, real Mac actions or external services."""
import base64
import hashlib
import http.client
import io
import json
import os
import sys
import tempfile
import threading
import time
import unittest
import urllib.error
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
os.environ.update(PLOP_DATA=str(root), PLOP_CONFIG=str(root / 'config.json'), PLOP_KEYBOX_STORE=str(root / 'keys'),
                  PLOP_WORK_DIR=str(root), PLOP_MACASK='1', PLOP_SUPER='1')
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
        g._access = {}
        g._services = frozenset()
        (root/'keys'/g.KEY).unlink(missing_ok=True)
        (root/'keys'/g.KEY2).unlink(missing_ok=True)
        (root/'keys'/g.CLIENT).unlink(missing_ok=True)
        self.stack = ExitStack()
        self.addCleanup(self.stack.close)
        self.request = self.stack.enter_context(patch.object(g, '_request', side_effect=AssertionError('unexpected network')))
        self.stack.enter_context(patch('config.get', return_value=dict(work_dir=str(root), workshop='_AI작업실', perm_level='auto')))
        self.stack.enter_context(patch('direct_google.paused', return_value=False))


class OAuth(Base):
    def start(self):
        u = g.begin(DOC, ['drive', 'mail'])['url']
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
        for scope in ([], list(g.SCOPE.values())):   # nothing allowed / no refresh token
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
        self.assertTrue(g.begin(None,['mail'])['url'].startswith(g.AUTH))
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
        self.assertIsNone(keybox.get(g.KEY2))
        self.assertFalse(keybox.has(g.KEY2))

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

    def test_super_defers_instead_of_asking(self):
        with patch('lastask.on', return_value=True), patch('lastask.take', return_value=False) as take, patch('lastask.defer', return_value='마지막에') as defer:
            with self.assertRaises(d.Later):
                self.send()
            self.store.add_ask.assert_not_called()
            self.request.assert_not_called()
            defer.assert_called_once()
            take.return_value = True   # 마지막 카드에서 허락받은 똑같은 것
            self.assertEqual(self.send()['id'], 'receipt-1')
            self.store.add_ask.assert_not_called()

    def test_super_sends_without_card_only_to_named_people(self):
        store = SimpleNamespace(get=lambda *_: None, q=lambda *_: [{'text': 'kim@example.invalid 에게 자료 보내 줘'}])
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
                keybox._store_put(g.KEY2, json.dumps({'version': 2, 'default': '1', 'accounts': [dict(fake, grant='new-grant')]}))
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
        with patch('permmode.ultra', return_value=True):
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

    def test_folder_access_is_read_quietly_and_asked_once(self):
        said = {'Desktop': 0, 'Documents': 1, 'Downloads': 2}   # what TCCAccessPreflight answers: allowed, denied, never asked
        preflight = lambda service, _: said[service.replace('kTCCServiceSystemPolicy', '').replace('Folder', '')]
        opened = []
        with patch.object(mac, '_native', return_value=Mock(cfstr=nullcontext)), patch.object(mac, '_bind', return_value=preflight), \
                patch.object(mac.c, 'CDLL'), patch.object(mac, 'disk', return_value=False), patch.object(mac, '_open', opened.append), \
                patch.object(mac, '_ask', lambda work: work()), patch.object(mac.os, 'scandir') as scan:
            self.assertEqual([f['ok'] for f in mac.folders()], [True, False, None])
            scan.assert_not_called()
            mac.settings('files')   # a program macOS has never asked about isn't in the list yet, so macOS asks right away
            self.assertEqual([call.args[0].rsplit('/', 1)[1] for call in scan.call_args_list], ['Downloads'])
            self.assertEqual(opened, [])
            said['Downloads'] = 0
            mac.settings('files')
            self.assertEqual(len(opened), 1)
            self.assertIn(mac.PANES['files'], opened[0])
        with patch.object(mac, 'disk', return_value=True):
            self.assertEqual({f['ok'] for f in mac.folders()}, {True})
        with patch.object(mac, 'disk', return_value=False), patch.object(mac.c, 'CDLL', side_effect=OSError):   # a macOS without that function
            self.assertEqual({f['ok'] for f in mac.folders()}, {None})

    def test_screen_recording_is_noticed_without_a_restart(self):
        with patch.object(mac, '_native', return_value=Mock(record=lambda: 0)), patch.object(mac.subprocess, 'run') as child, \
                patch.object(mac, '_asked', side_effect=lambda request: request()), patch.object(mac, 'ask_screen', return_value=False) as ask, \
                patch.object(mac, '_open') as opened:   # a running program keeps the answer it started with
            child.return_value.returncode = 1
            self.assertFalse(mac.screen())
            mac.settings('screen')      # a program that never asked isn't in the list
            ask.assert_called_once()
            child.return_value.returncode = 0
            self.assertTrue(mac.screen())
            mac.settings('screen')
            ask.assert_called_once()
            self.assertEqual(opened.call_count, 2)

    def test_accessibility_is_noticed_without_a_restart(self):
        with patch.object(mac, '_native', return_value=Mock(trusted=lambda: 0)), patch.object(mac.subprocess, 'run') as child:
            child.return_value.returncode = 1
            self.assertFalse(mac.trusted())
            child.return_value.returncode = 0
            self.assertTrue(mac.trusted())
            self.assertIn('AXIsProcessTrusted', child.call_args.args[0][-1])

    def test_the_accessibility_list_goes_by_the_name_of_this_macos(self):
        for said, name, quick in (('15.6', '손쉬운 사용', True), ('26.1', '손쉬운 사용', True), ('27.2.1', '기기 제어 및 데이터 접근', True),
                                  ('27.3', '시스템 및 앱 보호 기능 오버라이드', False), ('28.0', '시스템 및 앱 보호 기능 오버라이드', False), ('', '손쉬운 사용', True)):
            with patch.object(mac, '_os', []), patch.object(mac.subprocess, 'run') as tool:
                tool.return_value.stdout = said + '\n'
                self.assertEqual(mac.control(), dict(name=name, quick=quick))
                mac.control()
                self.assertEqual(tool.call_count, 1 if said else 2)

    def test_the_permission_window_of_macos_comes_first(self):
        api = Mock()
        api.askers.return_value = {7}       # still running from an earlier question, with no window
        with patch.object(mac, '_native', return_value=api), patch.object(mac, '_open') as opened, patch.object(mac.time, 'sleep') as slept, \
                patch.object(mac.threading, 'Thread') as late, patch.object(mac, '_os', [26, 0]), \
                patch.object(mac, 'trusted', return_value=False), patch.object(mac, 'screen', return_value=False), patch.object(mac, 'ask_screen') as ask:
            for pane, request in (('accessibility', api.request), ('screen', ask)):
                api.asking.side_effect = [set(), {7}]   # it appears a moment after the request
                mac.settings(pane)
                request.assert_called_once()
                opened.assert_not_called()      # its button leads to the right list, and opening Settings as well would leave it behind
                late.assert_not_called()
                with patch.object(api, 'askers', side_effect=[{7}] + [{7, 8}] * 80):       # a busy Mac: it has started, its window takes seconds
                    api.asking.side_effect = [set()] * 40 + [{8}]
                    mac.settings(pane)
                    opened.assert_not_called()
                slept.reset_mock()
                api.asking.side_effect = lambda: set()      # macOS doesn't ask twice about some of them
                mac.settings(pane)
                self.assertIn(mac.PANES[pane], opened.call_args.args[0])
                self.assertLess(slept.call_count, 20)       # so Settings opens after a moment
                watch = late.call_args.kwargs['target']
                api.withdraw.reset_mock()
                api.withdraw.side_effect = [False, False, True]     # or its window comes even later, behind Settings
                watch()
                self.assertEqual(api.withdraw.call_count, 3)
                api.withdraw.side_effect = None
                api.asking.side_effect = [{8}]      # pressed again: a new question, which the watch for the old one leaves alone
                mac.settings(pane)
                api.withdraw.reset_mock()
                watch()
                api.withdraw.assert_not_called()
                opened.reset_mock()
                late.reset_mock()

    def test_everything_is_asked_one_after_another(self):
        done, on, api = [], {'accessibility': False, 'screen': False}, Mock()
        api.request = lambda: done.append('accessibility')

        def second(_):
            seconds.append(1)
            if len(seconds) == 50:      # answered after a while, and turned on in System Settings
                self.assertEqual(done, ['accessibility'])
                on['accessibility'] = True
        seconds = []
        api.asking = lambda: {8} if len(seconds) < 45 else set()
        with patch.object(mac, '_native', return_value=api), patch.object(mac, 'trusted', lambda: on['accessibility']), patch.object(mac, 'screen', lambda: on['screen']), \
                patch.object(mac, 'ask_screen', lambda: done.append('screen')), patch.object(mac, 'ask_folders', lambda: done.append('folders')), \
                patch.object(mac, 'ask_apps', lambda: done.append('apps')), patch.object(mac, '_ask', lambda work: work()), patch.object(mac.time, 'sleep', second):
            mac.ask_all()
        self.assertEqual(done, ['accessibility', 'screen', 'folders', 'apps'])
        self.assertEqual(len(seconds), 50 + 30)     # screen recording was left off: it waits a little and goes on

    def test_a_question_left_unanswered_is_withdrawn_before_a_new_one(self):
        a = mac.Native.__new__(mac.Native)
        with patch.object(a, 'asking', create=True, side_effect=[{8}, {8}, set()]), patch.object(mac.os, 'kill') as kill, patch.object(mac.time, 'sleep'):
            self.assertTrue(a.withdraw())
        kill.assert_called_once_with(8, mac.signal.SIGTERM)
        with patch.object(a, 'asking', create=True, return_value=set()), patch.object(mac.os, 'kill') as kill:
            self.assertFalse(a.withdraw())
        kill.assert_not_called()
        done, api = [], Mock()
        api.withdraw.side_effect, api.askers.return_value = lambda: done.append('withdrawn'), set()
        api.asking.side_effect = lambda: {8} if 'asked' in done else set()
        with patch.object(mac, '_native', return_value=api), patch.object(mac.time, 'sleep'):
            self.assertTrue(mac._asked(lambda: done.append('asked')))
        self.assertEqual(done, ['withdrawn', 'asked'])

    def test_the_old_link_is_not_used_where_macos_gave_that_list_another_meaning(self):
        for said, link in (('27.2', '?Privacy_Accessibility'), ('27.3', '?Privacy')):
            with patch.object(mac, '_os', []), patch.object(mac.subprocess, 'run') as tool, patch.object(mac, '_open') as opened, \
                    patch.object(mac, 'trusted', return_value=False), patch.object(mac, '_native'), patch.object(mac, '_asked', return_value=False):
                tool.return_value.stdout = said + '\n'
                mac.settings('accessibility')
                self.assertTrue(opened.call_args.args[0].endswith(link))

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


SECOND = 'second@example.invalid'


class MultiAccount(Base):
    """Several Google accounts: migrate, add, pick per job, default, rename, disconnect one."""
    def connect(self, uid, email, services, label='', want=200):
        u = g.begin(None if g.status()['registered'] or g.status()['accounts'] else DOC, services, label)['url']
        q = url.parse_qs(url.urlsplit(u).query)
        self.request.side_effect = [
            {'access_token': 'synthetic-access', 'scope': ' '.join(g.SCOPE[k] for k in services), 'refresh_token': 'refresh-' + uid},
            {'id': uid, 'email': email, 'verified_email': True}]
        code, body = callback(dict(state=q['state'], redirect_uri=q['redirect_uri'], code=['fixture-code']))
        self.assertEqual(code, want)
        self.request.side_effect = AssertionError('unexpected network')
        return body

    def test_migrate_add_pick_default_and_disconnect_one(self):
        keybox._store_put(g.KEY, json.dumps(fake))
        self.assertEqual([a['email'] for a in g.status()['accounts']], [ACCOUNT])
        self.assertFalse((root/'keys'/g.KEY).exists())
        self.assertEqual(g.accounts_line('mail'), '')
        self.connect('2', SECOND, ['mail'], '학교')
        st = g.status()
        self.assertEqual([(a['email'], a['label'], a['default']) for a in st['accounts']],
                         [(ACCOUNT, '', True), (SECOND, '학교', False)])
        self.assertNotIn('refresh', str(st))
        self.assertEqual(g.identity('mail')[1], ACCOUNT)
        self.assertEqual(g.identity('mail', '학교')[1], SECOND)
        self.assertEqual(g.identity('mail', SECOND.upper())[1], SECOND)
        self.assertEqual(g.identity('drive')[1], ACCOUNT)
        with self.assertRaisesRegex(g.Problem, '켜지 않았'):
            g.identity('drive', '학교')
        with self.assertRaisesRegex(g.Problem, '없거나'):
            g.identity('mail', 'nobody@example.invalid')
        self.assertIn('학교 ' + SECOND, g.accounts_line('mail'))
        self.assertEqual(g.accounts_line('drive'), '')
        g.set_default('2')
        self.assertEqual(g.identity('mail')[1], SECOND)
        self.assertEqual(g.identity('drive')[1], ACCOUNT)  # default lacks Drive; the only Drive account is used
        g.rename('1', '개인')
        self.assertEqual(g.identity('mail', '개인')[1], ACCOUNT)
        with self.assertRaises(g.Problem):
            g.rename('1', 'x' * 21)
        # Same Google account again keeps its label and place.
        self.connect('2', SECOND, ['mail', 'drive'])
        self.assertEqual([(a['label'], a['services']) for a in g.status()['accounts']],
                         [('개인', ['mail', 'drive']), ('학교', ['drive', 'mail'])])
        g.set_default('1')
        with self.assertRaises(g.Problem):
            g.disconnect()  # two accounts: must name one
        self.request.side_effect = [{}]
        g.disconnect('1')
        self.assertEqual(self.request.call_args.args[1], g._form({'token': 'fake-refresh'}))
        st = g.status()
        self.assertEqual([(a['email'], a['default']) for a in st['accounts']], [(SECOND, True)])
        self.assertEqual(st['email'], SECOND)

    def test_two_without_default_service_must_choose(self):
        self.connect('1', ACCOUNT, ['drive'])
        self.connect('2', SECOND, ['mail'])
        self.connect('3', 'third@example.invalid', ['mail'])
        with self.assertRaisesRegex(g.Problem, '정해 주세요'):
            g.identity('mail')
        with patch.object(g, 'MAX_ACCOUNTS', 3):
            self.assertIn('3개까지', self.connect('4', 'fourth@example.invalid', ['mail'], want=400))
        self.assertEqual(len(g.status()['accounts']), 3)

    def test_job_sends_from_named_account(self):
        keybox._store_put(g.KEY, json.dumps(fake))
        self.connect('2', SECOND, ['mail'], '학교')
        jid = int(time.time_ns() % 10**15)
        store = Mock()
        store.job.return_value = {'id': jid, 'status': 'running', 'started': 1}
        store.add_ask.return_value = 20
        store.wait_ask.return_value = {'status': 'allowed'}
        self.stack.enter_context(patch.object(g, '_access_for', return_value='fake'))
        self.request.side_effect = None
        self.request.return_value = {'id': 'receipt-2'}
        self.assertTrue(d.gmail_send(store, jid, dict(PAYLOAD, account='학교'))['ok'])
        message = BytesParser(policy=policy.default).parsebytes(base64.urlsafe_b64decode(json.loads(self.request.call_args.args[1])['raw']))
        self.assertEqual(message['From'], SECOND)
        self.assertIn(SECOND, store.add_ask.call_args.args[2])
        with self.assertRaises(ValueError):
            d.gmail_send(store, jid + 1, dict(PAYLOAD, account=['학교']))

    def test_super_named_account_needs_users_words(self):
        store = SimpleNamespace(get=lambda *_: None, q=lambda *_: [{'text': '보고서 드라이브에 올려 줘'}])
        job = {'entry_id': 1, 'followup': ''}
        with patch('permmode.of_job', return_value=('super', 'base')):
            self.assertTrue(d._told(store, 7, job, 'drive', ACCOUNT, {}))
            self.assertFalse(d._told(store, 7, job, 'drive', SECOND, {}, '학교'))
            store.q = lambda *_: [{'text': '보고서 학교 드라이브에 올려 줘'}]
            self.assertTrue(d._told(store, 7, job, 'drive', SECOND, {}, '학교'))


class SignIn(Base):
    """Retry, partial consent, repeated account, expiry and revoked access. Logs and replies carry no secrets."""
    def setUp(self):
        super().setUp()
        g._last = None
        g._stale.clear()
        self.err = self.stack.enter_context(patch('sys.stderr', new_callable=io.StringIO))
        self.seen = []

    def begin(self, services=('mail', 'drive')):
        out = g.begin(None if g.status()['accounts'] else DOC, list(services))
        q = url.parse_qs(url.urlsplit(out['url']).query)
        self.assertNotIn(out['id'], out['url'])
        self.assertEqual(g.status()['last'], {'id': out['id'], 'state': 'waiting', 'message': g.status()['message']})
        self.seen += [q['state'][0], g._pending['verifier']]
        return out['id'], dict(state=q['state'], redirect_uri=q['redirect_uri'], code=['fixture-code'])

    def google(self, *allowed, uid='1', email=ACCOUNT):
        self.request.side_effect = [
            {'access_token': 'fixture-access', 'scope': ' '.join(g.SCOPE[k] for k in allowed), 'refresh_token': 'fixture-refresh'},
            {'id': uid, 'email': email, 'verified_email': True}]

    def ends(self, mine, state, text):
        last = g.status()['last']
        self.assertEqual((last['id'], last['state']), (mine, state))
        self.assertIn(text, last['message'])
        self.assertFalse(g.status()['pending'])
        self.quiet(json.dumps(g.status()))

    def quiet(self, text):
        for secret in ['fixture-', ACCOUNT.split('@')[0]] + self.seen:
            self.assertNotIn(secret, self.err.getvalue())
        for secret in ['fixture-'] + self.seen:
            self.assertNotIn(secret, text)

    def test_new_attempt_replaces_waiting_one(self):
        old, q1 = self.begin()
        flow = g._pending
        mine, q2 = self.begin()
        self.assertNotEqual(old, mine)
        self.assertTrue(flow['closed'].is_set())
        try:
            self.assertEqual(callback(q1)[0], 410)
        except OSError:
            pass   # the old listener has already gone
        self.request.assert_not_called()
        self.assertEqual(g.status()['last'], {'id': mine, 'state': 'waiting', 'message': g.status()['message']})
        self.google('mail', 'drive')
        self.assertEqual(callback(q2)[0], 200)
        self.ends(mine, 'done', '연결했어요')

    def test_replaced_attempt_in_exchange_is_not_saved(self):
        entered, release, out = threading.Event(), threading.Event(), []
        old, q1 = self.begin()
        def slow(endpoint, *args, **kwargs):
            if endpoint == g.TOKEN:
                entered.set()
                release.wait(4)
                return {'access_token': 'fixture-access', 'scope': g.SCOPE['mail'], 'refresh_token': 'fixture-refresh'}
            return {'id': '1', 'email': ACCOUNT, 'verified_email': True}
        self.request.side_effect = slow
        t = threading.Thread(target=lambda: out.append(callback(q1)))
        t.start()
        self.assertTrue(entered.wait(2))
        mine, _ = self.begin()
        release.set()
        t.join(4)
        self.assertEqual(out[0][0], 400)
        self.assertEqual(g.status()['accounts'], [])
        self.assertEqual((g.status()['last']['id'], g.status()['last']['state']), (mine, 'waiting'))
        self.assertTrue(g.status()['pending'])

    def test_partial_consent_keeps_what_was_allowed(self):
        for allowed, text in (('mail', '메일만'), ('drive', 'Drive만')):
            mine, q = self.begin()
            self.google(allowed)
            self.assertEqual(callback(q)[0], 200)
            self.ends(mine, 'partial', text)
            self.assertEqual([a['services'] for a in g.status()['accounts']], [[allowed]])   # also when linked again

    def test_no_service_allowed_fails(self):
        for services, text in ((('mail', 'drive'), 'Gmail·Drive 항목'), (('drive',), '에서 Drive 항목')):
            mine, q = self.begin(services)
            self.google()
            self.assertEqual(callback(q)[0], 400)
            self.ends(mine, 'failed', text)
        self.assertEqual(g.status()['accounts'], [])

    def test_same_account_again(self):
        for state, text in (('done', '연결했어요'), ('again', '이미 연결된 계정')):
            mine, q = self.begin()
            self.google('mail', 'drive')
            self.assertEqual(callback(q)[0], 200)
            self.ends(mine, state, text)
        self.assertEqual(len(g.status()['accounts']), 1)
        self.assertIn('[plop] google again %s***\n' % ACCOUNT[:2], self.err.getvalue())

    def test_cancel_error_and_expiry(self):
        mine, q = self.begin()
        callback(dict(q, error='access_denied'))
        self.ends(mine, 'cancelled', '취소')
        mine, q = self.begin()
        callback(dict(q, error='server_error'))
        self.ends(mine, 'failed', '마치지 못했어요')
        self.assertIn('google failed server_error\n', self.err.getvalue())
        mine, q = self.begin()
        callback(dict(q, error='fixture-<b>\nx'))   # arbitrary text never reaches the log
        self.ends(mine, 'failed', '마치지 못했어요')
        mine, _ = self.begin()
        g.cancel()
        self.ends(mine, 'cancelled', '취소')
        with patch.object(g, 'TIMEOUT', .1):
            mine, _ = self.begin()
            end = time.monotonic() + 2
            while g._pending and time.monotonic() < end:
                time.sleep(.03)
        self.ends(mine, 'expired', '시간이 지났어요')
        self.assertIn('google expired\n', self.err.getvalue())

    def test_revoked_access_is_stale_until_linked_again(self):
        keybox._store_put(g.KEY, json.dumps(fake))
        grant = g.identity('mail')[0]
        for body, stale in ((b'{"error":"invalid_client","error_description":"fixture-x"}', False), (b'not json', False),
                            (b'{"error":"invalid_grant","error_description":"fixture-x"}', True)):
            refused = urllib.error.HTTPError(g.TOKEN, 400, 'x', {}, io.BytesIO(body))
            with patch.object(g, '_request', ORIGINAL_REQUEST), patch('urllib.request.build_opener') as opener:
                opener.return_value.open.side_effect = refused
                with self.assertRaisesRegex(g.Problem, '다시 연결'):
                    g._access_for('mail', grant)
            self.assertEqual([a['stale'] for a in g.status()['accounts']], [stale])
        self.quiet(json.dumps(g.status()))
        mine, q = self.begin()
        self.google('mail', 'drive')
        callback(q)
        self.ends(mine, 'done', '다시 연결했어요')
        self.assertEqual([a['stale'] for a in g.status()['accounts']], [False])


class Listing(Base):
    def test_accounts_listing_hides_addresses_off_mac(self):
        import aiaccounts
        keybox._store_put(g.KEY, json.dumps(fake))
        last = {'id': 'attempt', 'state': 'done', 'message': ACCOUNT}
        self.stack.enter_context(patch.multiple(g, _last=last, _notice=ACCOUNT))
        srv = SimpleNamespace(Bad=type('Bad', (Exception,), {'__init__': lambda self, c, m: Exception.__init__(self, m)}), ROUTES=[])
        aiaccounts.install(srv)
        route = next(fn for pat, method, fn in srv.ROUTES if pat == r"/engines/accounts" and method == 'GET')
        def h(host, inside=True):
            def guard():
                if not inside:
                    raise srv.Bad(403, 'outside')
            return SimpleNamespace(headers={'Host': host}, guard_internal=guard)
        with patch.object(aiaccounts, 'listing', return_value={'items': []}):
            near = route(h('127.0.0.1:8787'), {'provider': ['all']})['google']
            far = route(h('127.0.0.1:8787', inside=False), {'provider': ['all']})['google']
            proxied = route(h('plop.example.invalid'), {'provider': ['all']})['google']
        self.assertEqual(near['accounts'][0]['email'], ACCOUNT)
        self.assertTrue(near['local'])
        self.assertEqual((near['last'], near['message'], near['accounts'][0]['stale']), (last, ACCOUNT, False))
        for out in (far, proxied):
            self.assertFalse(out['local'])
            self.assertNotIn(ACCOUNT, json.dumps(out))
            self.assertNotIn('uid', out['accounts'][0])
            self.assertIs(out['accounts'][0]['stale'], False)
            self.assertEqual(out['last'], {'state': 'done'})
            self.assertNotIn('message', out)


ORIGINAL_ACCESS = g._access_for
ORIGINAL_REQUEST = g._request
if __name__ == '__main__':
    unittest.main(verbosity=2)
