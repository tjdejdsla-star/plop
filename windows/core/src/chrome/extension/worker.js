// plop 과 이어져 있다가, plop 이 맡은 일을 plop 이 연 탭에서만 한다.
// 사용자의 탭은 위쪽 단추로 맡겼을 때만 그 글을 한 번 읽는다.
// 이 컴퓨터의 plop 에 이쪽에서 먼저 잇는다. 기다리는 문을 열지 않으므로 다른 프로그램이 들어올 자리가 없다.
// plop 의 공개 열쇠는 관리자만 고칠 수 있는 이 폴더에 함께 있거나(home.js), Chrome 이 띄운 plop 에게서 받은 것이다(meet).
// 그래서 plop 인 척하는 프로그램의 말은 풀리지 않는다. 연결 화면에서 동의하기 전에는 잇지도, 페이지를 읽지도 않는다.
import { HOME, MARK, PORT } from './home.js';
import { Initiator, b64u, rawStatic, unb64u, x25519 } from './noise.js';
import { near } from './near.js';
import { page } from './page.js';
import { t } from './words.js';

// plop 과 주고받는 말의 판(chrome/line.rs 의 TALK)
const TALK = 1;

const text = new TextEncoder();
const none = new Uint8Array(0);
let line = null;
let owned = null;
let speak = null;

const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
// ---------------------------------------------------------------- 잇기
function hear(ws) {
  return new Promise((ok, no) => {
    const late = setTimeout(() => no(new Error('late')), 10000);
    ws.onmessage = (e) => (clearTimeout(late), ok(new Uint8Array(e.data)));
    ws.onclose = ws.onerror = () => (clearTimeout(late), no(new Error('closed')));
  });
}

async function me() {
  let { key } = await chrome.storage.local.get('key');
  if (!key) await chrome.storage.local.set({ key: (key = b64u(x25519.utils.randomSecretKey())) });
  return rawStatic(unb64u(key));
}

// 이을 plop 의 열쇠와 마지막에 이은 자리
async function door() {
  const kept = await chrome.storage.local.get(['agreed', 'home', 'port']);
  return { agreed: !!kept.agreed, home: HOME || kept.home || '', port: kept.port || PORT };
}

// 스토어의 확장이 plop 의 열쇠와 자리를 받는다. Chrome 이 이 컴퓨터에 깔린 plop 을 직접 띄워 주므로 다른 프로그램이 낄 수 없다.
// plop 은 사용자가 plop 에서 연결을 누른 동안에만 답한다(chrome/meet.rs)
async function meet() {
  const key = b64u((await me()).pub);
  const got = await chrome.runtime.sendNativeMessage('app.plop.chrome', { key }).catch(() => null);
  return got?.home ? got : null;
}

// 폰이 plop 에 잇는 것과 같은 악수(link/web/src/noise.js). 답이 풀리면 그 열쇠의 plop 이다
async function greet(home, port) {
  const ws = new WebSocket(`ws://127.0.0.1:${port}/chrome/link`);
  ws.binaryType = 'arraybuffer';
  try {
    await new Promise((ok, no) => ((ws.onopen = ok), (ws.onerror = ws.onclose = () => no(new Error('away')))));
    const hello = new Initiator(await me(), unb64u(home));
    ws.send(await hello.write1(text.encode(JSON.stringify({ mark: MARK, talk: TALK }))));
    const { tx, rx } = await hello.read2(await hear(ws));
    const say = (v) => ws.readyState === 1 && ws.send(tx.encrypt(none, text.encode(JSON.stringify(v))));
    keep(ws, home, port, say, (b) => JSON.parse(new TextDecoder().decode(rx.decrypt(none, new Uint8Array(b)))));
    say({ ready: true });
  } catch (e) {
    ws.onclose = ws.onerror = null;
    ws.close();
    throw e;
  }
}

function keep(ws, home, port, say, open) {
  line = ws;
  speak = say;
  let known = !!HOME;
  ws.onmessage = async (e) => {
    let m;
    try {
      m = open(e.data);
    } catch {
      return ws.close(); // 고쳤거나 차례가 어긋난 말
    }
    // 이어진 뒤에야 온 첫 말이다. 열쇠는 이제 적어 둔다
    if (!known) known = await chrome.storage.local.set({ home, port }).then(() => true);
    if (m.forget) return chrome.storage.local.remove('home');
    if (m.ping) return say({ pong: true });
    if (m.hand) return told(m);
    let out;
    try {
      out = { ok: true, ...(await act(m)) };
    } catch (err) {
      out = { ok: false, no: String(err?.message || err).slice(0, 200) };
    }
    say({ n: m.n, ...out });
  };
  ws.onclose = ws.onerror = () => {
    if (line !== ws) return;
    line = null;
    told(CUT);
    setTimeout(connect, 2000);
  };
}

// plop 이 폴더에 새 판을 두었나(스토어의 것은 Chrome 이 바꾼다). 열쇠도 그때마다 바뀌므로 새로 읽어야 다시 이어진다
async function stale() {
  if (!HOME) return false;
  const now = await fetch(chrome.runtime.getURL('home.js'), { cache: 'no-store' }).then((r) => r.text(), () => '');
  return now.includes('PORT') && !(now.includes(`'${HOME}'`) && now.includes(`'${MARK}'`));
}

// 이은 적이 있으면 그 plop 만 찾는다. 처음이거나, 사용자가 연결 화면에서 눌렀을 때(pressed)만 새로 소개받는다
let trying = null;
function connect(pressed) {
  if (line) return Promise.resolve(true);
  trying ||= (async () => {
    const { agreed, home, port } = await door();
    if (!agreed) return false;
    if (await stale()) return chrome.runtime.reload();
    const fine = (key, p) => greet(key, p).then(() => true, () => false);
    for await (const p of home ? near(port) : []) if (await fine(home, p)) return true;
    const plop = !HOME && (!home || pressed === true) && (await meet());
    return !!plop && fine(plop.home, plop.port);
  })().finally(() => (trying = null));
  return trying;
}

chrome.runtime.onMessage.addListener((m, from, reply) => {
  if (from.origin !== self.location.origin) return false; // 페이지 안에서 온 말은 듣지 않는다
  if (m.do === 'state') connect().then(async (on) => reply(on ? 'on' : (await door()).agreed ? 'off' : 'new'));
  else if (m.do === 'join') join().then(reply);
  else if (m.do === 'hand') hand(m).then(reply, () => reply({ ok: false, say: t('plop 에 보내지 못했어요. 다시 해 주세요.', 'Couldn’t send it to plop. Please try again.') }));
  else return false;
  return true;
});

// 사용자가 연결 화면에서 동의했다
async function join() {
  await trying;
  await chrome.storage.local.set({ agreed: true });
  return connect(true);
}

// ---------------------------------------------------------------- 보던 페이지 맡기기
// 사용자가 위쪽의 plop 단추를 누르고 한 줄을 적었을 때만, 그 탭을 한 번 읽어 plop 에 넘긴다
const PIECE = 10000; // 잠긴 말 하나는 64KB 까지다. 글자 하나가 길어도 6바이트다
const CUT = { ok: false, say: t('plop 과 연결이 끊겼어요. plop 에 들어왔는지 보고 다시 보내 주세요.', 'The connection to plop was lost. Check whether plop got it, then send it again.') };
let hands = 0;
let waits = null;

async function hand({ say, tab }) {
  if (!(await connect())) return { ok: false, say: t('plop 과 이어져 있지 않아요.', 'Not connected to plop.') };
  const { text: all = '', ...seat } = tab ? await look(tab) : {};
  const k = (hands += 1);
  for (let i = 0; i < all.length; i += PIECE) speak({ hand: k, page: all.slice(i, i + PIECE) });
  speak({ hand: k, say, ...seat });
  return new Promise((ok) => {
    waits = ok;
    if (!line) told(CUT);
  });
}

async function look(id) {
  const t = await chrome.tabs.get(id);
  const seat = { url: t.url, title: (t.title || '').slice(0, 200) };
  const ask = { do: 'text', from: 0, most: 200000, picked: 6000, at: new URL(t.url).origin };
  // 글을 읽을 수 없는 페이지(PDF 처럼)는 주소만 넘긴다
  const [got] = await chrome.scripting.executeScript({ target: { tabId: id, frameIds: [0] }, func: page, args: [ask] }).catch(() => []);
  return got?.result?.text === undefined ? seat : { ...seat, text: got.result.text, picked: got.result.picked };
}

// 일로 맡겼다는 말이나 대화의 답. 그 사이 창을 닫았으면 plop 에서 본다
function told(m) {
  if (!waits || (m.hand && m.hand !== hands)) return;
  waits({ ok: m.ok, say: m.say });
  waits = null;
}

// ---------------------------------------------------------------- 내가 연 탭
async function tabs() {
  owned ||= (await chrome.storage.session.get('tabs')).tabs || {};
  return owned;
}

async function own(id, job) {
  const all = await tabs();
  if (job) all[id] = job;
  else delete all[id];
  await chrome.storage.session.set({ tabs: all });
}

chrome.tabs.onRemoved.addListener((id) => own(id, null));
chrome.tabs.onReplaced.addListener(async (now, was) => {
  const job = (await tabs())[was];
  if (job) await own(now, job).then(() => own(was, null));
});
// 내 탭의 페이지가 연 탭도 그 일의 것이다
chrome.webNavigation.onCreatedNavigationTarget.addListener(async (e) => {
  const job = (await tabs())[e.sourceTabId];
  if (job) await own(e.tabId, job).then(() => gather(e.tabId));
});

async function gather(id) {
  try {
    const t = await chrome.tabs.get(id);
    const [g] = await chrome.tabGroups.query({ title: 'plop', windowId: t.windowId });
    const groupId = await chrome.tabs.group(g ? { tabIds: id, groupId: g.id } : { tabIds: id, createProperties: { windowId: t.windowId } });
    if (!g) await chrome.tabGroups.update(groupId, { title: 'plop', color: 'grey' });
  } catch {
    // 묶이지 않아도 일은 된다
  }
}

async function mine(m) {
  if ((await tabs())[m.tab] !== m.job) throw new Error('notmine');
  return chrome.tabs.get(m.tab).catch(() => {
    throw new Error('closed');
  });
}

// plop 자신의 화면. 여기서 누르면 사람이 누른 것으로 보인다(chrome/bar.rs 와 같은 셈)
function barred(url, hosts) {
  const host = name(url);
  return !host || /^(127\..*|0\.0\.0\.0|localhost|.*\.localhost|\[::1?\]|\[::ffff:.*\])$/.test(host) || hosts.includes(host);
}

// AI 를 돌리는 Claude 의 화면은 읽기만 한다
const handsoff = (url) => `.${name(url)}`.endsWith('.claude.ai');

function name(url) {
  try {
    return new URL(url).hostname.replace(/\.$/, '');
  } catch {
    return '';
  }
}

async function settled(id, ms) {
  const end = Date.now() + ms;
  let t = await chrome.tabs.get(id);
  while (t.status !== 'complete' && Date.now() < end) {
    await sleep(150);
    t = await chrome.tabs.get(id);
  }
  return t;
}

const web = (url) => /^https?:\/\//i.test(url || '');
const seat = (t) => ({ tab: t.id, url: t.url || t.pendingUrl || 'about:blank', title: t.title || '' });

// ---------------------------------------------------------------- 하는 일
async function open(m) {
  const wins = (await chrome.windows.getAll({ windowTypes: ['normal'] })).filter((w) => !w.incognito);
  const win = wins.find((w) => w.focused) || wins[0] || (await chrome.windows.create({ focused: false, url: 'about:blank' }));
  const t = await chrome.tabs.create({ windowId: win.id, url: 'about:blank', active: false });
  await own(t.id, m.job);
  await gather(t.id);
  return seat(t);
}

async function go(m) {
  await mine(m);
  if (!web(m.url)) throw new Error('page');
  if (barred(m.url, m.bar)) throw new Error('own');
  const was = (await chrome.tabs.get(m.tab)).url;
  await chrome.tabs.update(m.tab, { url: m.url });
  for (let i = 0; i < 20 && (await chrome.tabs.get(m.tab)).status === 'complete' && (await chrome.tabs.get(m.tab)).url === was; i += 1) await sleep(50);
  return seat(await settled(m.tab, 20000));
}

async function inPage(m) {
  const t = await mine(m);
  if (!web(t.url)) throw new Error('page');
  if (barred(t.url, m.bar)) throw new Error('own');
  if (['click', 'fill', 'enter'].includes(m.do) && handsoff(t.url)) throw new Error('handsoff');
  const [got] = await chrome.scripting.executeScript({ target: { tabId: m.tab, frameIds: [0] }, func: page, args: [{ ...m, at: new URL(t.url).origin }] });
  if (!got?.result) throw new Error('unsure');
  if (got.result.no) throw new Error(got.result.no);
  if (!['click', 'enter'].includes(m.do)) return { ...got.result, tab: m.tab };
  await sleep(500);
  const many = (await list(m)).tabs;
  return { ...got.result, ...seat(await settled(m.tab, 10000)), tabs: many };
}

async function list(m) {
  const all = await tabs();
  const own = Object.keys(all).filter((id) => all[id] === m.job);
  const got = await Promise.all(own.map((id) => chrome.tabs.get(+id).catch(() => null)));
  return { tabs: got.filter(Boolean).map(seat) };
}

async function close(m) {
  await mine(m);
  await chrome.tabs.remove(m.tab);
  return list(m);
}

// 끝난 일의 탭은 사용자의 것이 된다
async function release(m) {
  const all = await tabs();
  for (const id of Object.keys(all).filter((k) => all[k] === m.job)) await own(id, null);
  return {};
}

const DOES = { open, go, list, close, release, read: inPage, text: inPage, click: inPage, fill: inPage, enter: inPage, scroll: inPage };

function act(m) {
  if (!Object.hasOwn(DOES, m.do) || !m.job) throw new Error('unknown');
  return DOES[m.do](m);
}

// ---------------------------------------------------------------- 켜져 있기
chrome.storage.local.setAccessLevel({ accessLevel: 'TRUSTED_CONTEXTS' });
chrome.alarms.create('connect', { periodInMinutes: 0.5 });
chrome.alarms.onAlarm.addListener(() => connect());
chrome.runtime.onStartup.addListener(() => connect());
// 막 깔았거나, 동의를 받기 전의 판에서 올라왔다
chrome.runtime.onInstalled.addListener(async ({ reason }) => {
  if (reason !== 'chrome_update' && !(await chrome.storage.local.get('agreed')).agreed) await chrome.tabs.create({ url: 'connect.html' });
});
connect();
