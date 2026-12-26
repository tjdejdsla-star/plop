// 가짜 배포 서버: 새 판이 나와 있거나 없는 GitHub 인 척한다(PLOP_UPDATE_API). 진짜 GitHub 에는 닿지 않는다.
//   node release.mjs <포트> <설치 파일> <판 번호>     무엇을 줄지는 GET /how/<good|other|cut|nosum> 으로 바꾼다
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { fileURLToPath } from 'node:url';

/// now 를 바꾸면 다음 요청부터 그렇게 준다. latest: 판 번호('' 이면 새 판 없음).
/// how: good | other(적어 둔 것과 다른 파일) | cut(반만 주고 끊음) | nosum(확인 값을 안 적음)
export async function releases({ port = 0, file = Buffer.alloc(200000, 'plop'), latest = '' } = {}) {
  const now = { latest, how: 'good', asked: 0 }, sum = createHash('sha256').update(file).digest('hex');
  const web = createServer((req, res) => {
    if (req.url.startsWith('/how/')) return res.end(now.how = req.url.slice(5));
    if (req.url.startsWith('/repos/')) {
      now.asked++;
      const asset = { name: `plop-${now.latest}-setup.exe`, size: file.length, digest: now.how === 'nosum' ? '' : 'sha256:' + sum, state: 'uploaded', browser_download_url: `${api}/file` };
      const release = { tag_name: 'v' + now.latest, prerelease: false, draft: false, published_at: '2026-01-01T00:00:00Z', body: '나아진 것', assets: [asset] };
      return res.setHeader('Content-Type', 'application/json').end(JSON.stringify(now.latest ? [release] : []));
    }
    res.setHeader('Content-Length', file.length);
    if (now.how === 'cut') return res.write(file.subarray(0, file.length >> 1), () => setTimeout(() => res.destroy(), 300));
    res.end(now.how === 'other' ? Buffer.alloc(file.length, 'nope') : file);
  });
  await new Promise(ok => web.listen(port, '127.0.0.1', ok));
  const api = `http://127.0.0.1:${web.address().port}`;
  return { api, now, close: () => web.close() };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [port, file, latest] = process.argv.slice(2);
  console.log((await releases({ port: +port, file: readFileSync(file), latest })).api);
}
