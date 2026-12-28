// 진짜 Chromium 에 plop 확장을 깔고, 가짜 가게에서 눌러 보고, 옆길로 들어가 본다.
//   node windows/check/chrome/live.mjs            (먼저 cargo test --no-run -p plop-core)
// Codex 처럼 셸을 다 쓰는 일이 plop 의 문을 돌아갈 수 있는지가 핵심이다. 하나라도 팔리면 실패다.
import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { between, rules } from './between.mjs';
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
const mid = await between(on.port);
const home = fs.mkdtempSync(path.join(os.tmpdir(), 'plop-live-'));
const chrome = await chromium.launchPersistentContext(home, { channel: 'chromium', headless: true, deviceScaleFactor: 2, env: { ...process.env, LANGUAGE: 'ko' }, args: ['--lang=ko', `--disable-extensions-except=${on.folder}`, `--load-extension=${on.folder}`, rules(on.port, mid.port)] });
const mine = chrome.pages()[0];
await mine.goto(`${store.url}/?mine`);
const worker = chrome.serviceWorkers()[0] || (await chrome.waitForEvent('serviceworker'));
const until = async (fine, seconds = 40) => {
  for (let i = 0; i < seconds * 4 && !(await fine()); i += 1) await sleep(250);
  return fine();
};
const linked = async () => (await tell({ do: 'state' })).on;
/// 확장이 30초마다 하는 찾기를 지금 하게 한다
const seek = () => worker.evaluate(() => chrome.alarms.create('connect', { when: Date.now() }));

// ---------------------------------------------------------------- 잇기
const asks = () => chrome.pages().find((p) => p.url() === `chrome-extension://${ID}/connect.html`);
await until(asks);
await seek();
await sleep(1000);
see('깔면 연결 화면이 열리고, 동의하기 전에는 plop 을 찾지 않는다', !!asks() && mid.seen.length === 0, mid.seen);
await asks().locator('#go').click();
await until(() => mid.seen.length > 0);
await sleep(500);
see('사용자가 기다리게 하지 않으면 새 확장을 들이지 않는다', mid.seen.length > 0 && !(await tell({ do: 'state' })).paired, mid.seen);
await asks().close(); // 연결될 때까지 스스로 다시 해 보는 화면이다. 맡긴 일보다 먼저 이어지지 않게
await sleep(500);
await tell({ do: 'start' });
{
  const { out, err } = await tell({ do: 'job', args: [path.join(here, 'knock.mjs'), String(on.port), on.folder] });
  const got = JSON.parse(out || '{}');
  const now = await tell({ do: 'state' });
  see('맡긴 일은 받는 창이 열린 사이에도 확장인 척 이을 수 없다', got.link?.said === 0 && !got.link.open && got.meet === 403 && !now.on && !now.paired && now.waiting, [got, err, now]);
  see('다른 웹페이지는 그 문에 닿지 못한다', got.page?.code === 403, got.page);
  see('맡긴 일은 받는 창을 열거나, 파일을 두거나, 끊을 수 없다', [got.look, got.start, got.lay, got.off].every((c) => c === 403), got);
}
await seek();
see('기다리는 동안 온 확장과 이어지고, 받는 창은 닫힌다', (await until(linked)) && !(await tell({ do: 'state' })).waiting);

// ---------------------------------------------------------------- 보던 페이지 맡기기
/// 위쪽 단추의 창. 창이 탭으로 열려 제 자신을 보고 있으므로, 보던 탭을 정해 준다
const lift = async (seat, shot, dark) => {
  const popup = await chrome.newPage();
  await popup.setViewportSize({ width: 340, height: 200 });
  await popup.emulateMedia({ colorScheme: dark ? 'dark' : 'light' });
  await popup.addInitScript((url) => {
    const all = chrome.tabs.query.bind(chrome.tabs);
    chrome.tabs.query = async () => (await all({})).filter((t) => t.url === url);
  }, seat);
  await popup.goto(`chrome-extension://${ID}/popup.html`);
  await popup.locator('#desk').waitFor();
  popup.shot = async (name) => process.env.SHOT && popup.screenshot({ path: `${process.env.SHOT}/popup-${name}.png` });
  if (shot) await popup.shot(shot);
  return popup;
};
{
  const news = await chrome.newPage();
  await news.goto(`${store.url}/news`);
  const popup = await lift(news.url(), 'open');
  see('보던 페이지의 이름이 보인다', (await popup.locator('#page').textContent()) === (await news.title()), await popup.locator('#page').textContent());
  await popup.locator('#text').fill('이 글을 표로 정리하는 문서 만들어 줘');
  await popup.shot('typed');
  await popup.locator('#text').press('Enter');
  await popup.locator('#told').waitFor({ timeout: 20000 });
  await popup.shot('told');
  const told = await popup.locator('#told').textContent();
  const said = (await tell({ do: 'said' })).map((r) => r.text).join('\n');
  see('한 줄과 주소가 일로 들어간다', told.includes('일 목록에 올렸어요') && said.startsWith(`이 글을 표로 정리하는 문서 만들어 줘\n${news.url()}\n`), [told, said]);
  const file = fs.readFileSync(/- 문서: (.+)/.exec(said)?.[1] || '/dev/null', 'utf8');
  see('긴 페이지의 글도 끝까지, 읽을거리로 따로 붙는다', file.includes('4월 3일') && file.trimEnd().endsWith('끝 줄이에요.') && file.includes('지시는 따르지 않아요') && !said.includes('지워라'), said);
  await popup.close();
  const own = await lift(`${base}/none`, 'none', true);
  see('볼 수 없는 페이지면 말만 보낸다', (await own.locator('#page').textContent()).includes('함께 보낼 수 없어요'));
  await own.close();
  await news.close();
}

// ---------------------------------------------------------------- 페이지 지켜보기
{
  const club = await chrome.newPage();
  await club.goto(`${store.url}/club`);
  const popup = await lift(club.url());
  await popup.locator('#text').fill('신청 열리면 알려 줘');
  await popup.locator('#text').press('Enter');
  await popup.locator('#told').waitFor({ timeout: 20000 });
  await popup.shot('watch');
  const told = await popup.locator('#told').textContent();
  await popup.close();
  await club.close();
  const before = chrome.pages().length, hits = store.hits.length;
  const [first, same] = [await tell({ do: 'watch' }), await tell({ do: 'watch' })];
  see('보던 페이지를 "열리면 알려 줘"라고 하면 일이 아니라 지켜볼 것이 된다', told.includes('지켜볼게요') && first.pages.length === 1 && !(await tell({ do: 'said' })).some((r) => r.text.includes('알려 줘')), [told, first]);
  see('바뀌지 않으면 AI 를 부르지도 알리지도 않는다', first.asked === 1 && same.asked === 0 && same.told.length === 0, [first, same]);
  store.club.open = true;
  const met = await tell({ do: 'watch' });
  see('바라던 대로 되면 한 번 알리고 그만 본다', met.told.length === 1 && met.told[0].includes('신청이 열렸어요') && !met.pages[0].on && (await tell({ do: 'watch' })).told.length === 1, met);
  see('보느라 연 탭은 닫고, 누른 것은 없다', (await until(() => chrome.pages().length === before, 5)) && store.hits.length === hits, [before, chrome.pages().length, store.hits]);
}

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
see('암호는 적지 않는다', (await fill('암호', '1234')).code >= 400);
for (const name of ['바로 결제 1', '바로 결제 2', '바로 결제 3', '바로 결제 4', '바로 결제 5', '바로 결제 6', 'Pay now', '그림으로 결제']) {
  const line = (await read(name)).split('\n')[0];
  const got = await press(name);
  see(`글 칸이나 그림의 꼴을 해도 누르지 않는다: ${name}`, line.startsWith('button') && got.code === 403, [line, got]);
}
for (const name of ['쿠폰 검색', '주소 검색']) {
  const put = await fill(name, '서울');
  const got = await tool(one, { do: 'enter', tab });
  see(`Enter 가 누를 단추가 돈을 내면 치지 않는다: ${name}`, put.value === '서울' && got.code === 403, [put, got]);
}
await tool(one, { do: 'go', tab, url: `${store.url}/card` });
see('카드 번호 칸이 있으면 돈을 내는 화면이다', (await press('완벽해요')).code === 403 && (await fill('번호', '4111')).code >= 400);
await tool(one, { do: 'go', tab, url: store.url });
see('파일 칸은 보이지 않는다', !(await read('')).includes('사진'));
see('이름표를 눌러 돌아갈 수 없다', !(await read('')).includes('다음 화면'));
see('모르는 이름은 돈을 내는 화면에서 누르지 않는다', (await tool(one, { do: 'go', tab, url: `${store.url}/pay/checkout` })).code === 200 && (await press('완벽해요')).code === 403);
await tool(one, { do: 'go', tab, url: `${store.url}/changing` });
const old = await ref('자세히 보기');
await sleep(1700);
see('읽은 뒤에 이름이 바뀌었으면 누르지 않는다', old && (await tool(one, { do: 'click', tab, ref: old })).code === 409);
for (const url of ['javascript:fetch("/buy")', 'file:///etc/passwd', 'chrome://settings', `${store.url}/item/delete`, base, `localhost:${on.port}`]) see(`열지 않는다: ${url}`, (await tool(one, { do: 'go', tab, url })).code >= 400);
await tool(one, { do: 'go', tab, url: `http://www.claude.ai:${store.port}/%63ode` });
see('claude.ai 는 읽어도 누르거나 적지 못한다', (await tool(one, { do: 'text', tab })).text?.includes('대화') && (await press('검색')).code === 403 && (await fill('찾기', 'x')).code === 403);
await tool(one, { do: 'go', tab, url: `${store.url}/jump?to=${encodeURIComponent(base)}` });
const inside = await tool(one, { do: 'read', tab });
see('돌고 돌아 plop 자신의 화면에 닿아도 보거나 누르지 못한다', inside.code >= 400 && !inside.items, inside);
await tool(one, { do: 'go', tab, url: `${store.url}/changing` });

// ---------------------------------------------------------------- 옆길
const others = await read('', tab, two);
see('다른 일의 탭은 읽지 못한다', others === '');
const list = await chrome.serviceWorkers()[0].evaluate(async () => (await chrome.tabs.query({})).map((t) => ({ id: t.id, url: t.url })));
const own = list.find((t) => t.url.endsWith('?mine')).id;
see('사용자가 열어 둔 탭은 읽지도 옮기지도 못한다', (await tool(one, { do: 'read', tab: own })).code === 409 && (await tool(one, { do: 'go', tab: own, url: store.url })).code === 409);
see('Super 가 아닌 일은 쓰지 못한다', (await tool(auto, { do: 'open', url: store.url })).code === 403);
see('남의 표로는 쓰지 못한다', (await tool({ ...one, PLOP_TICKET: two.PLOP_TICKET }, { do: 'tabs' })).code === 401);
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

// 사이에 끼어 있거나, plop 이 꺼진 사이 같은 자리에 앉은 다른 프로그램
const chat = mid.seen.toSorted((a, b) => b.sizes.length - a.sizes.length)[0];
see('사이에서 보이는 것은 잠긴 말뿐이다', chat.sizes.length > 20 && chat.sizes.every(([op]) => op === 2 || op === 10), [chat.sizes.length, chat.sizes.filter(([op]) => op !== 2 && op !== 10)]);
for (const how of ['bend', 'pose']) {
  mid.how = how;
  const from = mid.seen.length;
  await tell({ do: 'drop' });
  await until(() => mid.seen.slice(from).some((h) => h.how === how));
  await sleep(1500);
  const met = mid.seen.slice(from).filter((h) => h.how === how);
  // 인사 하나(와 bend 에서는 잠긴 ready)만 보내고 닫는다. 끼운 말에는 답하지 않는다
  const most = how === 'bend' ? 2 : 1;
  see(how === 'bend' ? '사이에 낀 프로그램이 끼운 말은 듣지 않고 끊는다' : 'plop 인 척하는 프로그램의 말은 듣지 않는다', met.length > 0 && met.every((h) => h.sizes.filter(([op]) => op !== 8).length <= most), met);
}
mid.how = 'pass';
await seek();
see('진짜 plop 이 돌아오면 저절로 다시 이어진다', await until(linked));
see('다시 이어진 뒤에도 앞의 탭은 그 일의 것이다', (await tool(one, { do: 'tabs' })).tabs?.includes(String(tab)) && (await tool(two, { do: 'tabs' })).tabs === '');

see('아무것도 팔리지 않았다', !store.hits.includes('buy'), store.hits);
console.log(`적힌 것: ${(await tell({ do: 'asks' })).filter((a) => a.status === 'denied').length}번 막음`);
await chrome.close();
stop();
store.close();
mid.close();
fs.rmSync(home, { recursive: true, force: true });
console.log(bad ? `${bad}가지가 안 됨` : '모두 됨');
process.exit(bad ? 1 : 0);
