// 가짜 배포 서버: 새 판 하나가 나와 있는 GitHub 인 척한다(PLOP_UPDATE_API). 진짜 GitHub 은 부르지 않는다.
//   node release.mjs <포트> <설치 파일> <판 번호>
// 파일을 어떻게 줄지는 그때그때 바꾼다: GET /how/good | /how/cut(반만 주고 끊음) | /how/other(확인 값이 다름)
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';

const [port, file, version] = process.argv.slice(2);
const body = readFileSync(file), digest = 'sha256:' + createHash('sha256').update(body).digest('hex');
const at = `http://127.0.0.1:${port}`;
let how = 'good';
createServer((q, r) => {
  if (q.url.startsWith('/how/')) { how = q.url.slice(5); return r.end(how); }
  if (q.url.startsWith('/repos/')) {
    r.setHeader('Content-Type', 'application/json');
    return r.end(JSON.stringify([{
      tag_name: 'v' + version, prerelease: false, draft: false, body: '점검하려고 판 번호만 높인 것', published_at: new Date().toISOString(),
      assets: [{
        name: `plop-${version}-setup.exe`, state: 'uploaded', size: body.length, browser_download_url: `${at}/setup.exe`,
        digest: how === 'other' ? 'sha256:' + '0'.repeat(64) : digest,
      }],
    }]));
  }
  r.setHeader('Content-Length', body.length);
  if (how !== 'cut') return r.end(body);
  r.write(body.subarray(0, body.length >> 1), () => setTimeout(() => r.destroy(), 300));
}).listen(+port, '127.0.0.1', () => console.log(at));
