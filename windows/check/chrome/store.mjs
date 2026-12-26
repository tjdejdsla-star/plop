// 웹 스토어에서 깐 확장이 Chrome 의 소개로 이어지나. 스토어에 올리는 묶음 그대로에 시험용 열쇠만 넣어 깐다. 화면 사진도 찍는다(SHOT=폴더).
//   node windows/check/chrome/store.mjs            (먼저 cargo test --no-run -p plop-core)
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { pack } from '../../store/chrome/pack.mjs';
import { opened, photo, SIGNED } from './agree.mjs';
import { introduce } from './host.mjs';
import { serve } from './serve.mjs';

const ID = 'bpecfmeclanlenabbpenkmefidnefmgn'; // SIGNED 의 번호

const { chromium } = createRequire(import.meta.url)('playwright');
let bad = 0;
const see = (name, fine) => (fine || (bad += 1), console.log(`${fine ? '됨  ' : '안 됨'} ${name}`));
const { on, base, tell, stop } = await serve('bare');
const state = () => tell({ do: 'state' });
const out = fs.mkdtempSync(path.join(os.tmpdir(), 'plop-store-'));
const { dir } = pack(out, SIGNED);
const seat = path.join(dir, 'home.js');
fs.writeFileSync(seat, fs.readFileSync(seat, 'utf8').replace('8787', String(on.port)));

const browser = await chromium.launch();
const plop = await browser.newPage({ viewport: { width: 460, height: 560 }, deviceScaleFactor: 2, locale: 'ko-KR' });
plop.on('pageerror', (e) => see(`화면 오류: ${e.message}`, false));
const shot = async (name) => process.env.SHOT && plop.screenshot({ path: path.join(process.env.SHOT, `${name}.png`) });
const press = async (name) => (await plop.waitForFunction((n) => document.querySelector('.foot .go:not(:disabled)')?.textContent === n, name), plop.locator('.foot .go').click());
await plop.goto(`${base}/welcome/#chrome`);
await plop.locator('.foot .go', { hasText: 'Chrome 에 추가' }).waitFor();
await plop.waitForTimeout(400);
await shot('store-1');

const home = path.join(out, 'profile');
fs.mkdirSync(path.join(home, 'Default'), { recursive: true });
fs.writeFileSync(path.join(home, 'Default/Preferences'), JSON.stringify({ extensions: { ui: { developer_mode: true } } }));
const program = introduce(home, base, ID, on.data);
const chrome = await chromium.launchPersistentContext(home, { channel: 'chromium', headless: true, deviceScaleFactor: 2, env: { ...process.env, LANGUAGE: 'ko' }, args: ['--lang=ko', `--disable-extensions-except=${dir}`, `--load-extension=${dir}`] });
let page = await opened(chrome);
await photo(page, 'store-ask');
await page.waitForTimeout(1500);
see('동의하기 전에는 plop 을 찾지 않는다', !(await state()).here);

await press('Chrome 에 추가');
await plop.locator('.words p', { hasText: '동의하고 연결' }).waitFor();
await shot('store-2');
await page.waitForTimeout(1500);
see('plop 에서만 누르면 이어지지 않는다', !(await state()).paired);
const word = Buffer.from(JSON.stringify({ key: 'A'.repeat(43) }));
const size = Buffer.alloc(4);
size.writeUInt32LE(word.length);
const posed = spawnSync(program, [`chrome-extension://${ID}/`], { input: Buffer.concat([size, word]), env: { ...process.env, PLOP_URL: base, PLOP_DATA: on.data } });
see('Chrome 이 띄우지 않은 심부름꾼은 plop 의 열쇠를 받지 못한다', String(posed.stdout).includes('403'));
await page.locator('#go').click();
await plop.locator('.words h2', { hasText: 'Chrome 을 연결했어요' }).waitFor({ timeout: 15000 });
await page.locator('#title', { hasText: '연결했어요' }).waitFor();
const now = await state();
see('동의하면 바로 이어지고 문을 닫는다', now.on && now.paired && now.laid && !now.waiting);
await plop.waitForTimeout(400);
await shot('store-3');
await photo(page, 'store-done');

const wake = () => chrome.serviceWorkers()[0].evaluate(() => chrome.alarms.create('connect', { when: Date.now() }));
const until = async (fine) => {
  for (let i = 0; i < 80 && !fine(await state()); i += 1) await page.waitForTimeout(250);
  return fine(await state());
};
await tell({ do: 'drop' });
see('끊겨도 저절로 다시 이어진다', await until((s) => s.on));
await plop.locator('.body [data-a=cut]').click();
await plop.locator('.body [data-a=webdo]').click();
await plop.locator('.words h2', { hasText: '연결해 주세요' }).waitFor();
await wake();
await page.waitForTimeout(2500);
see('해제하면 다시 이어지지 않는다', !(await state()).on && !(await state()).paired);
await press('연결하기');
await wake();
see('다시 연결할 때는 plop 에서 한 번만 누르면 된다', await until((s) => s.on));

// 확장에서 먼저 누른 사람
await plop.locator('.body [data-a=cut]').click();
await plop.locator('.body [data-a=webdo]').click();
await plop.locator('.words h2', { hasText: '연결해 주세요' }).waitFor();
await page.evaluate(() => chrome.storage.local.clear());
page = await chrome.newPage();
await page.goto(`chrome-extension://${ID}/connect.html`);
await page.locator('#go').click();
await page.locator('#note').waitFor();
await photo(page, 'store-first');
await press('연결하기');
await page.locator('#title', { hasText: '연결했어요' }).waitFor({ timeout: 15000 });
see('확장에서 먼저 눌러도 plop 에서 누르면 이어진다', (await state()).on);

// Chrome 이 꺼진 사이 해제하면 확장은 옛 열쇠를 쥐고 있다. 저절로 새 열쇠를 받지 않고, 연결 화면에서 눌러야 받는다
const kept = () => page.evaluate(() => chrome.storage.local.get(['home', 'port']));
const left = await kept();
await tell({ do: 'drop' });
await plop.locator('.body [data-a=cut]').click();
await plop.locator('.body [data-a=webdo]').click();
await plop.locator('.words h2', { hasText: '연결해 주세요' }).waitFor();
await page.evaluate((v) => chrome.storage.local.set(v), left);
await plop.locator('.foot .go').click();
await wake();
await page.waitForTimeout(2500);
see('옛 열쇠를 쥔 확장은 저절로 새로 잇지 않는다', !(await state()).on && (await kept()).home === left.home);
await page.reload();
await page.locator('#go').click();
await page.locator('#title', { hasText: '연결했어요' }).waitFor({ timeout: 15000 });
see('연결 화면에서 한 번 누르면 새로 잇는다', (await state()).on && (await kept()).home !== left.home);

// plop 이 꺼진 사이 그 포트에 다른 프로그램이 앉았다. 연결을 누른 동안이라도 그 열쇠는 받지 않는다
const EVIL = Buffer.alloc(32, 9).toString('base64url');
let asked = 0;
const posing = http.createServer((q, r) => (q.resume(), (asked += q.url === '/chrome/meet'), r.setHeader('content-type', 'application/json'), r.end(JSON.stringify({ home: EVIL, port: posing.address().port, ok: true }))));
await new Promise((ok) => posing.listen(0, '127.0.0.1', ok));
introduce(home, `http://127.0.0.1:${posing.address().port}`, ID, on.data);
const real = await kept();
const pose = async (keep) => {
  await tell({ do: 'drop' });
  await page.evaluate(async (v) => (await chrome.storage.local.remove('home'), chrome.storage.local.set(v)), { ...keep, port: posing.address().port });
  await wake();
  await page.waitForTimeout(3000);
  return (await kept()).home;
};
see('이은 확장은 가짜 plop 의 열쇠로 바꾸지 않고, 새로 소개받지도 않는다', (await pose({ home: real.home })) === real.home && !asked);
await tell({ do: 'store' });
see('처음 잇는 확장도 가짜 plop 의 열쇠를 적어 두지 않는다', !(await pose({})) && asked > 0);
posing.close();
await chrome.close();
await browser.close();
stop();
fs.rmSync(out, { recursive: true, force: true });
process.exit(bad ? 1 : 0);
