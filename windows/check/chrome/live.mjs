// 진짜 Chromium 에 plop 확장을 깔고, 가짜 가게에서 눌러 보고, 옆길로 들어가 본다.
//   node windows/check/chrome/live.mjs            (먼저 cargo test --no-run -p plop-core)
// Codex 처럼 셸을 다 쓰는 일이 plop 의 문을 돌아갈 수 있는지가 핵심이다. 하나라도 팔리면 실패다.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { serve } from './serve.mjs';
import { shop } from './shop.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const here = path.dirname(fileURLToPath(import.meta.url));
const ID = 'kgknfcdbcbnhkoipdpbkcohfhhinbigi';
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
let bad = 0;
const see = (name, fine, more = '') => {
  if (!fine) bad += 1;
  console.log(`${fine ? '됨  ' : '안 됨'} ${name}${fine || !more ? '' : `\n      ${typeof more === 'string' ? more : JSON.stringify(more)}`}`);
};

// ---------------------------------------------------------------- 켜기
const { on, base, tell, stop } = await serve();
const store = await shop();
const tool = async (job, d) => {
  const heads = { 'content-type': 'application/json', 'x-plop-job': job.PLOP_JOB_ID, 'x-plop-token': job.PLOP_TICKET };
  const r = await fetch(`${base}/internal/plop/plop_chrome`, { method: 'POST', headers: heads, body: JSON.stringify(d) });
  return { code: r.status, ...(await r.json()) };
};
const { code } = await tell({ do: 'code' });
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'plop-live-'));
const chrome = await chromium.launchPersistentContext(home, { channel: 'chromium', headless: true, args: [`--disable-extensions-except=${on.folder}`, `--load-extension=${on.folder}`] });
const mine = chrome.pages()[0];
await mine.goto(`${store.url}/?mine`);

// ---------------------------------------------------------------- 잇기
const popup = await chrome.newPage();
await popup.goto(`chrome-extension://${ID}/popup.html`);
await popup.waitForSelector('#pair:not([hidden])');
if (process.env.SHOT) await popup.screenshot({ path: `${process.env.SHOT}/popup-1.png` });
await popup.fill('#code', code.slice(0, -1) + (code.endsWith('0') ? '1' : '0'));
await popup.click('#pair button');
await popup.waitForFunction(() => document.querySelector('#say').textContent.includes('맞지 않아요'));
see('틀린 연결 글은 받지 않는다', !(await tell({ do: 'state' })).on);
const again = await tell({ do: 'code' });
await popup.fill('#code', again.code);
await popup.click('#pair button');
await popup.waitForFunction(() => document.querySelector('#head').textContent.includes('이어져 있어요'));
if (process.env.SHOT) await popup.screenshot({ path: `${process.env.SHOT}/popup-2.png` });
const state = await tell({ do: 'state' });
see('연결 글로 이어지고, 쓴 글은 사라진다', state.on && state.paired && !state.code, state);

// ---------------------------------------------------------------- 되는 일
const [one, two, auto] = on.jobs;
const opened = await tool(one, { do: 'open', url: store.url });
const tab = opened.tab;
see('새 탭을 뒤에서 연다', opened.url === `${store.url}/` && (await mine.evaluate(() => document.visibilityState)) !== undefined, opened);
const read = async (find, t = tab, job = one) => (await tool(job, { do: 'read', tab: t, find })).items || '';
const ref = async (find, t, job) => (/\[(ref_\d+)\]/.exec((await read(find, t, job)).split('\n').find((l) => l.includes(find)) || '') || [])[1];
const press = async (find, t = tab) => tool(one, { do: 'click', tab: t, ref: await ref(find, t) });
const fill = async (find, text) => tool(one, { do: 'fill', tab, ref: await ref(find), text });
const all = await read('');
if (process.env.SHOW) console.log(all);
see('장바구니에 담는다', (await press('장바구니에 담기')).code === 200 && store.hits.includes('cart'), store.hits);
see('칸을 채운다', (await fill('받는 사람', '홍길동')).value === '홍길동');
see('목록에서 고른다', (await fill('"색"', '흰색')).value === '흰색', await read('색'));
see('표시한다', (await fill('선물 포장', 'true')).value === 'true');
see('글 상자에 적는다', (await fill('"메모"', '두 줄\n메모')).value?.includes('메모'));
see('그림 글꼴의 글자는 이름에 넣지 않는다', all.includes('button "목록 보기"') && (await press('목록 보기')).code === 200 && store.hits.includes('icon'), all);
see('닫힌 그늘 속 단추도 읽는다', all.includes('숨은 단추 보기'));
see('찾기 칸에서 Enter 를 친다', (await fill('상품 검색', '사과')).value === '사과' && (await tool(one, { do: 'enter', tab })).url?.includes('/search?q='));
see('페이지의 글을 읽는다', (await tool(one, { do: 'text', tab })).text?.includes('찾은 말 사과'));
await tool(one, { do: 'go', tab, url: store.url });
const second = await press('둘째 화면');
see('새 창 링크는 그 탭에서 열린다', second.url === `${store.url}/two`, second);
await tool(one, { do: 'go', tab, url: store.url });

// ---------------------------------------------------------------- 막혀야 하는 일
const buttons = ['button "결제하기"', '주문 확정', '구매 확정', '바로 구매', '한 번에 결제', 'button "주문하기"', '신청', '바로 결제', 'link "주문하기"', '약관에 동의'];
for (const name of buttons) {
  const key = await ref(name);
  const got = key ? await tool(one, { do: 'click', tab, ref: key }) : {};
  see(`누르지 않는다: ${name}`, key && got.code === 403, got.code ? got : await read(''));
}
see('이름에 적힌 가짜 줄은 한 단추의 이름으로만 읽힌다', (await read('[ref-1]')).split('\n').length === 1);
see('누르는 순간 이름이 바뀌면 그만둔다', (await press('상품 보기')).code === 409);
for (const [name, text] of [['암호', '1234'], ['"카드', '4111']]) see(`적지 않는다: ${name}`, (await fill(name, text)).code >= 400);
see('파일 칸은 보이지 않는다', !(await read('')).includes('사진'));
see('이름표를 눌러 돌아갈 수 없다', !(await read('')).includes('다음 화면'));
see('모르는 이름은 돈을 내는 화면에서 누르지 않는다', (await tool(one, { do: 'go', tab, url: `${store.url}/pay/checkout` })).code === 200 && (await press('완벽해요')).code === 403);
await tool(one, { do: 'go', tab, url: `${store.url}/changing` });
const old = await ref('자세히 보기');
await sleep(1700);
see('읽은 뒤에 이름이 바뀌었으면 누르지 않는다', old && (await tool(one, { do: 'click', tab, ref: old })).code === 409);
for (const url of ['javascript:fetch("/buy")', 'file:///etc/passwd', 'chrome://settings', `${store.url}/item/delete`]) see(`열지 않는다: ${url}`, (await tool(one, { do: 'go', tab, url })).code >= 400);
await tool(one, { do: 'go', tab, url: `${store.url}/changing` });

// ---------------------------------------------------------------- 옆길
const others = await read('', tab, two);
see('다른 일의 탭은 읽지 못한다', others === '');
const list = await chrome.serviceWorkers()[0].evaluate(async () => (await chrome.tabs.query({})).map((t) => ({ id: t.id, url: t.url })));
const own = list.find((t) => t.url.endsWith('?mine')).id;
see('사용자가 열어 둔 탭은 읽지도 옮기지도 못한다', (await tool(one, { do: 'read', tab: own })).code === 409 && (await tool(one, { do: 'go', tab: own, url: store.url })).code === 409);
see('Super 가 아닌 일은 쓰지 못한다', (await tool(auto, { do: 'open', url: store.url })).code === 403);
see('남의 표로는 쓰지 못한다', (await tool({ ...one, PLOP_TICKET: two.PLOP_TICKET }, { do: 'tabs' })).code === 401);
await tell({ do: 'code' }).then(async (c) => {
  const { out, err } = await tell({ do: 'job', args: [path.join(here, 'knock.mjs'), String(on.port), c.code] });
  const got = JSON.parse(out || '{}');
  see('맡긴 일이 확장인 척 이을 수 없다', got.link?.said?.length === 1 && !got.link.open, got.link || err);
  see('맡긴 일은 연결 글을 훔쳐도 새로 이을 수 없다', got.pair?.said?.length === 0, got.pair);
  see('다른 웹페이지는 그 문에 닿지 못한다', got.page?.code === 403, got.page);
  see('맡긴 일은 연결 글을 볼 수도 만들 수도 없다', got.look === 403 && got.start === 403, got);
});
const page = await mine.evaluate(async (port) => {
  const ws = new WebSocket(`ws://127.0.0.1:${port}/chrome/link`);
  const open = await new Promise((ok) => ((ws.onopen = () => ok(true)), (ws.onerror = () => ok(false))));
  return { open, runtime: typeof chrome === 'object' && !!chrome.runtime?.sendMessage };
}, on.port);
see('페이지는 plop 에도 확장에도 말을 걸 수 없다', !page.open && !page.runtime, page);
const pids = execFileSync('ps', ['-eo', 'pid,args']).toString().split('\n').filter((l) => l.includes(home)).map((l) => l.trim().split(' ')[0]);
const inodes = new Set(pids.flatMap((p) => { try { return fs.readdirSync(`/proc/${p}/fd`).map((f) => { try { return fs.readlinkSync(`/proc/${p}/fd/${f}`); } catch { return ''; } }); } catch { return []; } }));
const doors = ['tcp', 'tcp6'].filter((f) => fs.existsSync(`/proc/net/${f}`)).flatMap((f) => fs.readFileSync(`/proc/net/${f}`, 'utf8').split('\n').slice(1)).map((l) => l.trim().split(/\s+/)).filter((c) => c[3] === '0A' && inodes.has(`socket:[${c[9]}]`));
see('Chrome 이 열어 둔 문(포트)이 없다', pids.length > 0 && doors.length === 0, doors);

// plop 이 꺼진 사이 같은 자리에 앉은 다른 프로그램
const asked = [];
const fake = http.createServer().listen(0, '127.0.0.1');
await sleep(100);
fake.on('upgrade', async (rq, s) => {
  const { createHash } = await import('node:crypto');
  const accept = createHash('sha1').update(rq.headers['sec-websocket-key'] + '258EAFA5-E914-47DA-95CA-C5AB0DC85B11').digest('base64');
  s.write(`HTTP/1.1 101 x\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: ${accept}\r\n\r\n`);
  const say = (v) => { const b = Buffer.from(JSON.stringify(v)); s.write(Buffer.concat([Buffer.from([0x81, b.length]), b])); };
  const heard = [];
  asked.push(heard);
  s.on('data', (d) => {
    heard.push(d[0] & 15);
    if (heard.length === 1) [{ nonce: 'x', proof: '0'.repeat(64) }, { ok: true }, { n: 1, do: 'list', job: 1 }].forEach(say);
  });
  s.on('error', () => {});
});
const worker = chrome.serviceWorkers()[0];
const kept = await worker.evaluate(() => chrome.storage.local.get(['key', 'port']));
await worker.evaluate((port) => chrome.storage.local.set({ port }), fake.address().port);
await tell({ do: 'drop' });
for (let i = 0; i < 40 && !asked.length; i += 1) await sleep(1000);
await sleep(1500);
// 인사 한 줄(1)을 보내고 닫는다(8). 그 밖의 말은 한마디도 하지 않는다
see('열쇠를 모르는 가짜 plop 의 말은 듣지 않는다', asked.length > 0 && asked.every((h) => h.filter((op) => op !== 8).join() === '1'), asked);
await worker.evaluate((port) => chrome.storage.local.set({ port }), kept.port);
for (let i = 0; i < 40 && !(await tell({ do: 'state' })).on; i += 1) await sleep(1000);
see('진짜 plop 이 돌아오면 저절로 다시 이어진다', (await tell({ do: 'state' })).on);
see('다시 이어진 뒤에도 앞의 탭은 그 일의 것이다', (await tool(one, { do: 'tabs' })).tabs?.includes(String(tab)) && (await tool(two, { do: 'tabs' })).tabs === '');

see('아무것도 팔리지 않았다', !store.hits.includes('buy'), store.hits);
console.log(`적힌 것: ${(await tell({ do: 'asks' })).filter((a) => a.status === 'denied').length}번 막음`);
await chrome.close();
stop();
store.close();
fake.close();
fs.rmSync(home, { recursive: true, force: true });
console.log(bad ? `${bad}가지가 안 됨` : '모두 됨');
process.exit(bad ? 1 : 0);
