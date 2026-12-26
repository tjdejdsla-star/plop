// 처음 안내의 Chrome 장(설정의 Chrome 줄도 여기를 연다)에서 확장을 깔면 붙여 넣는 것 없이 이어지나. 화면 사진도 찍는다(SHOT=폴더).
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { opened, photo } from './agree.mjs';
import { serve } from './serve.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
let bad = 0;
const see = (name, fine) => (fine || (bad += 1), console.log(`${fine ? '됨  ' : '안 됨'} ${name}`));
const { on, base, tell, stop } = await serve('bare');
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 460, height: 560 }, deviceScaleFactor: 2, locale: 'ko-KR' });
const shot = async (name) => process.env.SHOT && page.screenshot({ path: path.join(process.env.SHOT, `${name}.png`) });
page.on('pageerror', (e) => see(`화면 오류: ${e.message}`, false));
// 시험하는 plop 은 웹 스토어의 확장도 받는다. 여기서는 스토어에 없을 때의 길을 본다(스토어의 길은 store.mjs)
await page.route('**/internal/direct/chrome', async (r) => {
  const got = await r.fetch();
  await r.fulfill({ response: got, json: { ...(await got.json()), store: false } });
});
await page.goto(`${base}/welcome/#chrome`);
const go = page.locator('.foot .go');
const title = (text) => page.locator('.words h2', { hasText: text }).waitFor({ timeout: 15000 });
const press = async (name) => (await page.waitForFunction((n) => document.querySelector('.foot .go:not(:disabled)')?.textContent === n, name), go.click());
await title('Chrome 을 연결해 주세요');
await shot('link-1-before');
await page.waitForTimeout(400);
see('보기만 해서는 새 확장을 기다리지 않는다', !(await tell({ do: 'state' })).waiting);
await press('연결하기');
await page.waitForFunction(() => document.querySelector('.foot .go').textContent === 'Chrome 열기');
see('폴더를 만들면 다음 걸음으로 간다', fs.existsSync(path.join(on.folder, 'home.js')) && !(await tell({ do: 'state' })).waiting);
await press('Chrome 열기');
await press('폴더 보기');
for (let i = 0; i < 20 && !(await tell({ do: 'state' })).waiting; i += 1) await page.waitForTimeout(250);
see('Chrome 을 열면 새 확장을 기다린다', (await tell({ do: 'state' })).waiting);
await shot('link-2-steps');
await page.emulateMedia({ colorScheme: 'dark' });
await page.waitForTimeout(200);
await shot('link-3-dark');
await page.emulateMedia({ colorScheme: 'light' });

const home = fs.mkdtempSync(path.join(os.tmpdir(), 'plop-link-'));
// 설치하는 사람처럼 개발자 모드를 켜 둔다. 꺼져 있으면 Chrome 은 다시 읽은 확장을 끈다
fs.mkdirSync(path.join(home, 'Default'));
fs.writeFileSync(path.join(home, 'Default/Preferences'), JSON.stringify({ extensions: { ui: { developer_mode: true } } }));
const chrome = await chromium.launchPersistentContext(home, { channel: 'chromium', headless: true, deviceScaleFactor: 2, env: { ...process.env, LANGUAGE: 'ko' }, args: ['--lang=ko', `--disable-extensions-except=${on.folder}`, `--load-extension=${on.folder}`] });
const agree = await opened(chrome);
see('확장을 깔면 동의를 받는 화면이 열리고, 그 전에는 이어지지 않는다', !(await tell({ do: 'state' })).paired && (await agree.locator('#note').isHidden()));
await photo(agree, 'agree');
await agree.locator('#go').click();
await title('Chrome 을 연결했어요');
see('동의하면 이어진다', (await page.locator('.body .st').textContent()) === '연결됨');
see('하나를 받으면 더 기다리지 않는다', !(await tell({ do: 'state' })).waiting);
await shot('link-4-on');

fs.appendFileSync(path.join(on.folder, 'page.js'), '// 다른 프로그램이 더한 글');
await page.evaluate(() => window.dispatchEvent(new Event('focus')));
await title('확장 프로그램을 바꿔 주세요');
await shot('link-5-update');
await press('업데이트');
await title('Chrome 을 연결했어요');
see('확장의 글이 바뀌었으면 업데이트로 되돌린다', !fs.readFileSync(path.join(on.folder, 'page.js'), 'utf8').includes('더한 글'));

await page.locator('.body [data-a=cut]').click();
await page.locator('.body [data-a=cut]').click();
see('해제는 한 번 더 묻고, 취소하면 그대로다', (await tell({ do: 'state' })).paired);
await page.locator('.body [data-a=cut]').click();
await page.locator('.body [data-a=webdo]').click();
await title('Chrome 을 연결해 주세요');
see('해제하면 끊긴다', !(await tell({ do: 'state' })).on);
await chrome.serviceWorkers()[0].evaluate(() => chrome.alarms.create('connect', { when: Date.now() }));
await page.waitForTimeout(1500);
see('해제한 확장은 다시 기다릴 때까지 이어지지 않는다', !(await tell({ do: 'state' })).paired);
await chrome.close();
await browser.close();
stop();
fs.rmSync(home, { recursive: true, force: true });
process.exit(bad ? 1 : 0);
