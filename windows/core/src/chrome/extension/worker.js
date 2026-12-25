// plop 과 이어져 있다가, plop 이 맡은 일을 plop 이 연 탭에서만 한다.
// 이 컴퓨터의 plop 에 이쪽에서 먼저 잇는다. 기다리는 문을 열지 않으므로 다른 프로그램이 들어올 자리가 없다.
import { page } from './page.js';

const VERSION = chrome.runtime.getManifest().version;
const text = new TextEncoder();
let line = null;
let owned = null;

const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const nonce = () => btoa(String.fromCharCode(...crypto.getRandomValues(new Uint8Array(24))));

async function proof(key, ...parts) {
  const k = await crypto.subtle.importKey('raw', text.encode(key), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']);
  const raw = await crypto.subtle.sign('HMAC', k, text.encode(parts.join('|')));
  return [...new Uint8Array(raw)].map((b) => b.toString(16).padStart(2, '0')).join('');
}

function same(a, b) {
  if (typeof a !== 'string' || a.length !== b.length) return false;
  let d = 0;
  for (let i = 0; i < a.length; i += 1) d |= a.charCodeAt(i) ^ b.charCodeAt(i);
  return d === 0;
}

// ---------------------------------------------------------------- 잇기
function hear(ws) {
  return new Promise((ok, no) => {
    const late = setTimeout(() => no(new Error('late')), 10000);
    ws.onmessage = (e) => (clearTimeout(late), ok(JSON.parse(e.data)));
    ws.onclose = ws.onerror = () => (clearTimeout(late), no(new Error('closed')));
  });
}

// 서로 같은 열쇠를 아는지 보인다. plop 이 먼저 보여야 이쪽도 보인다: plop 이 꺼진 사이 그 자리에 앉은 다른 프로그램의 말을 듣지 않게
async function greet(port, key, pair) {
  const ws = new WebSocket(`ws://127.0.0.1:${port}/chrome/link`);
  try {
    await new Promise((ok, no) => ((ws.onopen = ok), (ws.onerror = ws.onclose = () => no(new Error('away')))));
    const mine = nonce();
    const how = pair ? 'pair' : 'link';
    ws.send(JSON.stringify({ how, nonce: mine, version: VERSION }));
    const a = await hear(ws);
    if (!same(a.proof, await proof(key, 'plop', how, mine, a.nonce))) throw new Error('stranger');
    ws.send(JSON.stringify({ proof: await proof(key, 'chrome', how, mine, a.nonce) }));
    const b = await hear(ws);
    if (!b.ok) throw new Error('refused');
    return { ws, got: b };
  } catch (e) {
    ws.onclose = ws.onerror = null;
    ws.close();
    throw e;
  }
}

function keep(ws) {
  if (line) line.close();
  line = ws;
  ws.onmessage = async (e) => {
    const m = JSON.parse(e.data);
    if (m.ping) return ws.send('{"pong":true}');
    if (m.reload) return chrome.runtime.reload();
    let out;
    try {
      out = { ok: true, ...(await act(m)) };
    } catch (err) {
      out = { ok: false, no: String(err?.message || err).slice(0, 200) };
    }
    if (ws.readyState === 1) ws.send(JSON.stringify({ n: m.n, ...out }));
  };
  ws.onclose = ws.onerror = () => {
    if (line !== ws) return;
    line = null;
    setTimeout(connect, 2000);
  };
}

let trying = null;
function connect() {
  if (line) return Promise.resolve(true);
  trying ||= (async () => {
    const { key, port } = await chrome.storage.local.get(['key', 'port']);
    if (!key) return false;
    keep((await greet(port, key, false)).ws);
    return true;
  })()
    .catch(() => false)
    .finally(() => (trying = null));
  return trying;
}

async function pair(code) {
  const m = /^\s*(\d{2,5})-([A-Za-z0-9]{16,})\s*$/.exec(code);
  if (!m) return 'code';
  try {
    const { ws, got } = await greet(+m[1], m[2], true);
    ws.onclose = ws.onerror = null;
    ws.close();
    await chrome.storage.local.set({ key: got.key, port: +m[1] });
  } catch (e) {
    return e.message;
  }
  line?.close();
  line = null;
  return (await connect()) ? 'on' : 'away';
}

chrome.runtime.onMessage.addListener((m, from, reply) => {
  if (from.origin !== self.location.origin) return false; // 페이지 안에서 온 말은 듣지 않는다
  if (m.do === 'pair') pair(String(m.code)).then(reply);
  else if (m.do === 'state') connect().then(async (on) => reply({ on, key: !!(await chrome.storage.local.get('key')).key }));
  else if (m.do === 'forget') chrome.storage.local.remove(['key', 'port']).then(() => (line?.close(), (line = null), reply(true)));
  return true;
});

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
  try {
    return await chrome.tabs.get(m.tab);
  } catch {
    throw new Error('closed');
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
  const was = (await chrome.tabs.get(m.tab)).url;
  await chrome.tabs.update(m.tab, { url: m.url });
  for (let i = 0; i < 20 && (await chrome.tabs.get(m.tab)).status === 'complete' && (await chrome.tabs.get(m.tab)).url === was; i += 1) await sleep(50);
  return seat(await settled(m.tab, 20000));
}

async function inPage(m) {
  const t = await mine(m);
  if (!web(t.url)) throw new Error('page');
  const [got] = await chrome.scripting.executeScript({ target: { tabId: m.tab, frameIds: [0] }, func: page, args: [m] });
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
chrome.alarms.onAlarm.addListener(connect);
chrome.runtime.onStartup.addListener(connect);
// 처음 깔렸을 때만 plop 이 폴더에 둔 연결 글로 저절로 잇는다. 그 뒤로는 사람이 붙여 넣은 글만 받는다
chrome.runtime.onInstalled.addListener(async ({ reason }) => {
  if (reason !== 'install' || (await chrome.storage.local.get('key')).key) return;
  const left = await fetch(chrome.runtime.getURL('code.txt')).then((r) => r.text(), () => '');
  if (left) await pair(left);
});
connect();
