// 웹 스토어에서 깐 확장이 숫자를 견주고 이어지나. 스토어에 올리는 묶음 그대로에 시험용 열쇠만 넣어 깐다. 화면 사진도 찍는다(SHOT=폴더).
//   node windows/check/chrome/store.mjs            (먼저 cargo test --no-run -p plop-core)
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { pack } from '../../store/chrome/pack.mjs';
import { opened, photo } from './agree.mjs';
import { serve } from './serve.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
// 번호가 bpecfmeclanlenabbpenkmefidnefmgn 이 된다(chrome/mod.rs 의 STORE, 시험할 때)
const SIGNED = 'MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA+XRxxPfTRDslPMhsExtarhDDqkPIUrWRyu9epJ1ASFV5qzI+x7B1nOvu7t195EzPJpO3nBxyHNJJC9Sxw5F9XKlOz4T1A6WX4AqEUnKIAApjwiLxLuW/OtrySh6Zm++Bnqvv2HNiD4Qj7t9lqBKCl14ZBCOycTUq4ZDneIXsv4UA5TBcxTdN7wKIYrhJ692RCyDF0mf/sR9HlNsie/XV5qOXDqP9hytSrQb17obIYH90/3rqj7/Y2ImJb/jjTB8qMbRi8HXIz5mYAp2+gbTVh1x3iDL+VckwOlRPUWYKOEnG1AGh10pmftcbGobcM5vElsC8zdajrlMHd+zkpTRSzwIDAQAB';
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
const chrome = await chromium.launchPersistentContext(home, { channel: 'chromium', headless: true, deviceScaleFactor: 2, env: { ...process.env, LANGUAGE: 'ko' }, args: ['--lang=ko', `--disable-extensions-except=${dir}`, `--load-extension=${dir}`] });
const page = await opened(chrome);
page.on('console', (m) => process.env.LOUD && console.log(m.text()));
await page.waitForTimeout(2500);
see('plop 에서 누르기 전에는 숫자도 없고 누를 수도 없다', (await page.locator('#go').isDisabled()) && (await page.locator('#code').isHidden()) && !(await state()).code);
await photo(page, 'store-wait');

await plop.waitForFunction(() => document.querySelector('.foot .go')?.textContent === '연결하기');
see('이미 깐 확장이 있으면 스토어를 열지 않고 바로 연결한다', true);
await shot('store-here');
await press('연결하기');
await page.locator('#code').waitFor({ timeout: 20000 });
await plop.locator('.pin').waitFor();
const [here, there] = [await plop.locator('.pin b').textContent(), await page.locator('#code').textContent()];
see('두 화면에 같은 숫자가 나온다', /^\d{3} \d{3}$/.test(here) && here === there);
await shot('store-2');
await photo(page, 'store-number');

await page.locator('#go').click();
await page.waitForTimeout(1500);
see('확장에서만 누르면 이어지지 않는다', !(await state()).paired && (await page.locator('#how').textContent()).includes('숫자가 같아요'));
await photo(page, 'store-half');
await page.reload();
await plop.waitForFunction((old) => document.querySelector('.pin b') && document.querySelector('.pin b').textContent !== old, here, { timeout: 20000 });
see('확장의 화면을 다시 열면 새 숫자로 바뀐다', true);
await press('숫자가 같아요');
await plop.waitForTimeout(1200);
see('plop 에서만 눌러도 이어지지 않는다', !(await state()).paired && (await plop.locator('.pin').textContent()).includes('동의하고 연결'));
await page.locator('#go').click();
await plop.locator('.words h2', { hasText: 'Chrome 을 연결했어요' }).waitFor({ timeout: 15000 });
await page.locator('#title', { hasText: '연결했어요' }).waitFor();
const now = await state();
see('양쪽에서 누르면 이어지고 문을 닫는다', now.on && now.paired && now.laid && !now.waiting);
await photo(page, 'store-done');

await tell({ do: 'drop' });
await chrome.serviceWorkers()[0].evaluate(() => chrome.alarms.create('connect', { when: Date.now() }));
for (let i = 0; i < 160 && !(await state()).on; i += 1) await page.waitForTimeout(250);
see('끊겨도 숫자 없이 다시 이어진다', (await state()).on);
await plop.locator('.body [data-a=cut]').click();
await plop.locator('.body [data-a=webdo]').click();
await plop.locator('.words h2', { hasText: '연결해 주세요' }).waitFor();
await page.waitForTimeout(2500);
see('해제하면 다시 이어지지 않는다', !(await state()).on);
await chrome.close();
await browser.close();
stop();
fs.rmSync(out, { recursive: true, force: true });
process.exit(bad ? 1 : 0);
