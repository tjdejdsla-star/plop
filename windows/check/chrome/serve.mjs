// 진짜 plop 서버를 시험 자료로 켠다(core/src/chrome/live.rs). 한 줄씩 시키고 한 줄씩 듣는다.
import { spawn } from 'node:child_process';
import path from 'node:path';
import readline from 'node:readline';
import { fileURLToPath } from 'node:url';

/// bare 면 확장 폴더를 아직 만들지 않은 채로 켠다. lang 은 plop 이 하는 말의 언어.
export async function serve(bare = '', lang = 'ko') {
  const args = ['test', '-q', '-p', 'plop-core', '--lib', 'chrome::live::serve_for_the_browser', '--', '--ignored', '--nocapture'];
  const plop = spawn('cargo', args, { cwd: path.join(path.dirname(fileURLToPath(import.meta.url)), '../../core'), env: { ...process.env, PLOP_LIVE_BARE: bare, PLOP_LIVE_LANG: lang }, stdio: ['pipe', 'pipe', 'inherit'] });
  const heard = [];
  const waits = [];
  readline.createInterface({ input: plop.stdout }).on('line', (l) => {
    if (!l.startsWith('LIVE ')) return;
    const v = JSON.parse(l.slice(5));
    waits.length ? waits.shift()(v) : heard.push(v);
  });
  const next = () => (heard.length ? Promise.resolve(heard.shift()) : new Promise((ok) => waits.push(ok)));
  const on = await next();
  return { on, base: `http://127.0.0.1:${on.port}`, tell: (v) => (plop.stdin.write(JSON.stringify(v) + '\n'), next()), stop: () => plop.stdin.end() };
}
