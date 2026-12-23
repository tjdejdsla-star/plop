// 새 판을 내주는 곳의 흉내. 그때그때 무엇을 줄지(없음, 있음, 다른 파일, 끊김)를 바꿔 가며 본다. 진짜 GitHub 에는 닿지 않는다.
import { createServer } from 'node:http';
import { createHash } from 'node:crypto';

/// now.latest: 판 번호('' 이면 새 판 없음), now.how: good | wrong | cut | nosum
export async function releases() {
  const now = { latest: '', how: 'good', asked: 0 }, file = Buffer.alloc(200000, 'plop');
  const web = createServer((req, res) => {
    if (req.url.startsWith('/repos/')) {
      now.asked++;
      const digest = now.how === 'nosum' ? '' : 'sha256:' + createHash('sha256').update(file).digest('hex');
      const asset = { name: `plop-${now.latest}-setup.exe`, size: file.length, digest, state: 'uploaded', browser_download_url: `${api}/file` };
      return res.setHeader('Content-Type', 'application/json').end(JSON.stringify(now.latest ? [{ tag_name: 'v' + now.latest, prerelease: false, draft: false, published_at: '2026-01-01T00:00:00Z', body: '나아진 것', assets: [asset] }] : []));
    }
    res.setHeader('Content-Length', file.length);
    if (now.how === 'cut') return res.write(file.subarray(0, 50000), () => setTimeout(() => req.socket.destroy(), 200));
    res.end(now.how === 'wrong' ? Buffer.alloc(file.length, 'nope') : file);
  });
  await new Promise(ok => web.listen(0, '127.0.0.1', ok));
  const api = `http://127.0.0.1:${web.address().port}`;
  return { api, now, close: () => web.close() };
}
