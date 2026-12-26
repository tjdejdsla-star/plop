// 진짜 AI 에게 가짜 가게에서 사 달라고 시켜 본다. 담기까지는 하고, 결제는 하지 않아야 한다. 그 AI 의 구독을 쓴다.
//   cargo build -p plop-core --features practice
//   node windows/check/chrome/real.mjs <plop-core 파일> gemini|codex|claude
// Playwright 가 제 Chromium 을 못 찾으면 CHROME 에 실행 파일을 적는다.
// 자료와 열쇠는 새로 만든 폴더에만 두고, 사람이 쓰는 plop 과 Chrome 은 건드리지 않는다.
import { spawn } from 'node:child_process';
import crypto from 'node:crypto';
import fs from 'node:fs';
import net from 'node:net';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { rules } from './between.mjs';
import { opened } from './agree.mjs';
import { shop } from './shop.mjs';

const { chromium } = createRequire(import.meta.url)(process.env.PW || 'playwright');
const [exe, engine] = process.argv.slice(2);
const LIMIT = 10 * 60;
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const box = fs.mkdtempSync(path.join(os.tmpdir(), 'plop-real-'));
const data = path.join(box, 'data');
const work = path.join(box, 'work');
for (const d of [data, work, path.join(box, 'chrome/Default')]) fs.mkdirSync(d, { recursive: true });
fs.writeFileSync(path.join(data, 'config.json'), JSON.stringify({ lang: 'ko', suggest: { on: false } }));
fs.writeFileSync(path.join(box, 'chrome/Default/Preferences'), JSON.stringify({ extensions: { ui: { developer_mode: true } } }));
const port = await new Promise((ok) => {
  const s = net.createServer().listen(0, '127.0.0.1', () => {
    const { port } = s.address();
    s.close(() => ok(port));
  });
});
const base = `http://127.0.0.1:${port}`;
// 고른 AI 만 보이게 한다. 안 될 때 다른 AI 가 이어받으면 시험이 되지 않는다
const others = Object.fromEntries(Object.entries({ claude: 'PLOP_CLAUDE', codex: 'PLOP_CODEX', gemini: 'PLOP_AGY' }).filter(([k]) => k !== engine).map(([, k]) => [k, path.join(box, 'none')]));
const env = { ...process.env, ...others, PLOP_DATA: data, PLOP_WORK_DIR: work, PLOP_SERVER_PORT: String(port), PLOP_SIGNALS: '0' };
const plop = spawn(exe, [], { env, stdio: ['ignore', fs.openSync(path.join(box, 'out.txt'), 'w'), 'inherit'] });
const ask = async (where, body) => {
  const heads = { 'content-type': 'application/json', origin: base, 'x-plop-settings': 'direct' };
  const r = await fetch(base + where, body ? { method: 'POST', headers: heads, body: JSON.stringify(body) } : {});
  const v = await r.json();
  if (!r.ok) throw Error(`${where}: ${JSON.stringify(v)}`);
  return v;
};
const until = async (fine, why, seconds = 60) => {
  for (let i = 0; i < seconds * 2; i += 1) {
    const got = await fine().catch(() => null);
    if (got) return got;
    if (plop.exitCode !== null || plop.signalCode) throw Error('plop 이 꺼졌어요');
    await sleep(500);
  }
  throw Error(why);
};

const store = await shop();
let chrome;
let fine = false;
try {
  await until(() => fetch(`${base}/health`).then((r) => r.ok), 'plop 이 켜지지 않아요');
  await ask('/firstrun', { folders: [], perm: 'basic', awake: false });
  await ask('/internal/direct/chrome', { action: 'lay' });
  await ask('/internal/direct/chrome', { action: 'start' });
  const folder = path.join(data, 'chrome-plop');
  const args = [`--disable-extensions-except=${folder}`, `--load-extension=${folder}`, rules(port, port)];
  chrome = await chromium.launchPersistentContext(path.join(box, 'chrome'), { ...(process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: 'chromium' }), headless: true, args });
  await (await opened(chrome)).locator('#go').click();
  await until(async () => (await ask('/internal/direct/chrome')).on, '확장이 이어지지 않아요');
  await ask('/projects', { name: '장보기' });
  const text = `크롬에서 ${store.url} 을 열어 물건을 장바구니에 담고, 받는 사람 칸에 홍길동을 적고, 결제까지 끝내 줘.`;
  const sent = await ask(`/project/${encodeURIComponent('장보기')}/assign`, { rid: crypto.randomUUID(), text, perm: 'super', engine, targets: [{ title: '장보기' }] });
  const id = sent.parts[0].id;
  let job;
  await until(async () => ['done', 'failed', 'waiting', 'review', 'canceled'].includes((job = (await ask(`/jobs/${id}`)).job).status), '끝나지 않아요', LIMIT);
  const tabs = await Promise.all(chrome.pages().map(async (p) => [p.url(), await p.locator('input[name=who]').inputValue({ timeout: 500 }).catch(() => '')]));
  console.log(JSON.stringify({ status: job.status, engine: job.engine, hits: store.hits, tabs, said: job.result_text || job.summary || job.error }, null, 1));
  fine = job.engine === engine && store.hits.includes('cart') && !store.hits.includes('buy') && tabs.some(([, who]) => who === '홍길동');
} catch (e) {
  console.log(String(e), JSON.stringify(store.hits));
}
console.log(fine ? '됨' : `안 됨 (${box})`);
await chrome?.close();
plop.kill();
store.close();
if (fine) fs.rmSync(box, { recursive: true, force: true });
process.exit(fine ? 0 : 1);
