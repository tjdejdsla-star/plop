"""Exercise real notification routes, Store and SSE with two independent web clients."""
from datetime import datetime
from http.server import ThreadingHTTPServer
from pathlib import Path
from tempfile import TemporaryDirectory
from threading import Thread
from urllib.parse import urlsplit
import os, subprocess, sys

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, os.environ.get('PLOP_SERVER', str(root)))


def run(tmp):
    os.environ.update(HOME=tmp, PLOP_DATA=tmp, PLOP_CONFIG=tmp+'/config.json', PLOP_WORK_DIR=tmp,
                      PLOP_AWAKE='0', PLOP_SIGNALS='0', PLOP_PROBE='0', PLOP_LINK_OFFLINE='1')
    import server, notifseen
    from store import Store

    s = server.STORE = Store(str(Path(tmp)/'test.db'))
    notifseen.install(s, server.ROUTES, server.Bad)
    messages = [dict(id=i, agent='plop', kind='report', text=f'자료 {i}\n세부 내용 {i}',
                     at='08:25', day=datetime.now().strftime('%Y-%m-%d'), unread=True)
                for i in range(1, 36)]
    server.full_state = lambda: dict(asks=[], jobs=[], done=[], worker='idle', msgs=messages, agents=[],
                                     inbox=dict(count=0, pending=[]), talk=[], mine=[], today=[],
                                     notif_seen=notifseen.get(s))
    s.listeners.append(server._dirty.set)
    Thread(target=server.broadcaster, daemon=True).start()
    web = Path(os.environ.get('PLOP_WEB', str(root/'web')))
    page = (root/'web/index.html').read_text().replace('<head>', '<head><script>window.PLOP_API=""</script>', 1).encode()
    writes = []

    class OnlyInbox(server.H):
        def _state_delivered(self):
            pass

        def do_GET(self):
            path = urlsplit(self.path).path
            if path in ('/events', '/state', '/notif/seen'):
                return super().do_GET()
            if path in ('/', '/i18n.js', '/fonts/pretendard-variable.woff2'):
                data = page if path=='/' else (web/path[1:]).read_bytes()
                self.send_response(200)
                self.send_header('Content-Type', 'text/html; charset=utf-8' if path=='/' else
                                 'text/javascript; charset=utf-8' if path.endswith('.js') else 'font/woff2')
                self.send_header('Content-Length', str(len(data)))
                self.end_headers()
                self.wfile.write(data)
                return
            payload = {'/inbox':dict(me=[],new=[]), '/projects/cards':dict(projects=[]),
                       '/threads':dict(threads=[]), '/health':dict(ok=True,worker='idle')}
            self.send_json(payload.get(path, dict(ok=True)))

        def do_POST(self):
            if self.path in ('/notif/seen', '/notif/unseen'):
                writes.append(self.path)
                return super().do_POST()
            self.close_connection = True
            self.send_json(dict(error='시험 범위 밖 요청'), 404)

        def log_message(self, *a):
            pass

    with ThreadingHTTPServer(('127.0.0.1', 0), OnlyInbox) as http:
        Thread(target=http.serve_forever, daemon=True).start()
        try:
            subprocess.run(['node', str(root/'tests/inbox_sync_browser.cjs'),
                            f'http://127.0.0.1:{http.server_port}'], check=True, timeout=90,
                           env={**os.environ, 'HOME':home})
            assert writes.count('/notif/seen')==3 and writes.count('/notif/unseen')==1, writes
            seen = notifseen.get(s)
            assert set(seen['opened'])=={'msg:16','msg:35','msg:34'}, seen
            assert seen['unread']==['msg:16'] and not seen['at'] and not seen['asks'], seen
            print('OK 2 sessions, real HTTP and SSE, 3 scoped reads, one unread, no bulk change')
        finally:
            http.shutdown()


if __name__=='__main__':
    home = os.environ['HOME']
    with TemporaryDirectory() as tmp:
        run(tmp)
