// 설정에서 '연결하기'를 누르고 확장을 깔면 붙여 넣는 것 없이 이어지나. 화면 사진도 찍는다(SHOT=폴더).
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { serve } from './serve.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
let bad = 0;
const see = (name, fine) => (fine || (bad += 1), console.log(`${fine ? '됨  ' : '안 됨'} ${name}`));
const { on, base, tell, stop } = await serve('bare');
const browser = await chromium.launch();
const page = await browser.newPage({ viewport: { width: 1100, height: 900 }, deviceScaleFactor: 2 });
const shot = async (name) => process.env.SHOT && page.screenshot({ path: path.join(process.env.SHOT, `${name}.png`) });
page.on('pageerror', (e) => see(`화면 오류: ${e.message}`, false));
await page.goto(`${base}/internal/direct`);
// 이 칸은 Mac 화면에만 있다(core/build/fit.rs). 다른 컴퓨터에서 볼 때는 화면이 하던 대로 붙인다
if (process.platform !== 'darwin') await page.evaluate(() => import('/internal/direct/chrome.js').then((m) => void m.mount(document.querySelector('#direct-chrome'))));
const open = page.locator('[data-c=open]');
await open.waitFor();
await shot('link-1-before');
await open.click();
await page.locator('[data-c=form]').waitFor();
await page.waitForTimeout(400);
see('폴더를 만들기 전에는 다음 것을 누르지 못한다', (await page.locator('[data-c=show]').isDisabled()) && !(await tell({ do: 'state' })).waiting);
await shot('link-2-steps');
await page.locator('[data-c=lay]').click();
await page.locator('[data-c=made]').waitFor();
see('폴더를 만들면 새 확장을 기다린다', fs.existsSync(path.join(on.folder, 'home.js')) && (await page.waitForTimeout(500), (await tell({ do: 'state' })).waiting));
await shot('link-3-made');
await page.emulateMedia({ colorScheme: 'dark' });
await page.setViewportSize({ width: 390, height: 844 });
await page.waitForTimeout(200);
await shot('link-4-narrow');
await page.setViewportSize({ width: 1100, height: 900 });

const home = fs.mkdtempSync(path.join(os.tmpdir(), 'plop-link-'));
// 설치하는 사람처럼 개발자 모드를 켜 둔다. 꺼져 있으면 Chrome 은 다시 읽은 확장을 끈다
fs.mkdirSync(path.join(home, 'Default'));
fs.writeFileSync(path.join(home, 'Default/Preferences'), JSON.stringify({ extensions: { ui: { developer_mode: true } } }));
const chrome = await chromium.launchPersistentContext(home, { channel: 'chromium', headless: true, args: [`--disable-extensions-except=${on.folder}`, `--load-extension=${on.folder}`] });
await page.locator('[data-c=form]').waitFor({ state: 'hidden', timeout: 15000 });
see('확장을 깔면 저절로 이어지고 창이 닫힌다', (await page.locator('[data-c=state]').textContent()) === '연결됨');
see('하나를 받으면 더 기다리지 않는다', !(await tell({ do: 'state' })).waiting);
await shot('link-5-on');

fs.appendFileSync(path.join(on.folder, 'page.js'), '// 다른 프로그램이 더한 글');
await page.evaluate(() => window.dispatchEvent(new Event('focus')));
await page.waitForFunction(() => document.querySelector('[data-c=open]').textContent === '업데이트');
await shot('link-6-update');
await open.click();
await page.waitForFunction(() => document.querySelector('[data-c=state]').textContent === '연결됨');
see('확장의 글이 바뀌었으면 업데이트로 되돌린다', !fs.readFileSync(path.join(on.folder, 'page.js'), 'utf8').includes('더한 글'));

page.once('dialog', (d) => d.accept());
await page.locator('[data-c=off]').click();
await open.waitFor();
see('해제하면 끊긴다', !(await tell({ do: 'state' })).on);
await chrome.serviceWorkers()[0].evaluate(() => chrome.alarms.create('connect', { when: Date.now() }));
await page.waitForTimeout(1500);
see('해제한 확장은 다시 기다릴 때까지 이어지지 않는다', !(await tell({ do: 'state' })).paired);
await chrome.close();
await browser.close();
stop();
fs.rmSync(home, { recursive: true, force: true });
process.exit(bad ? 1 : 0);
