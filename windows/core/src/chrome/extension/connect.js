// 처음 이을 때의 화면. 무엇이 어디로 가는지 보이고, 사용자가 동의해야 이어진다. 그 전에는 확장이 어느 페이지도 읽지 않는다.
// 웹 스토어의 확장은 plop 의 열쇠를 여기서 받는다: plop 과 같은 숫자가 보이는지 사람이 보고 양쪽에서 누른다(chrome/meet.rs).
import { HOME, PORT } from './home.js';
import { near } from './near.js';
import { b64u, cat, unb64u } from './noise.js';
import { korean, t } from './words.js';

const $ = (id) => document.getElementById(id);
const text = new TextEncoder();
const ask = (what) => chrome.runtime.sendMessage(what);
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
let met = null;
let pressed = false;
let done = false;

// ---------------------------------------------------------------- 화면
function draw(note) {
  $('ring').hidden = !!met && !pressed;
  $('code').hidden = !met;
  $('code').textContent = met?.code || '';
  $('how').textContent = note || say();
  $('same').hidden = !!HOME && !pressed && !note;
  $('go').disabled = pressed || !(HOME || met);
}

function say() {
  if (pressed && met && !met.sure) return t('plop 에서도 ‘숫자가 같아요’를 눌러 주세요', 'Now press “The numbers match” in plop');
  if (pressed) return t('연결하고 있어요', 'Connecting');
  if (met) return t('plop 에도 같은 숫자가 보일 때만 눌러 주세요', 'Continue only if plop shows the same number');
  return t('plop 앱의 설정 › Mac › Chrome 에서 ‘연결하기’를 누르면 여기에 숫자가 나와요', 'In the plop app, open Settings › Mac › Chrome and press “Connect”. A number will appear here');
}

function end() {
  done = true;
  met?.ws.close();
  $('title').textContent = t('plop 과 연결했어요', 'Connected to plop');
  $('lead').textContent = t('Chrome 위쪽의 plop 단추를 누르면 보던 페이지를 맡길 수 있어요. 단추가 안 보이면 퍼즐 모양을 눌러 고정해 주세요', 'Press the plop button at the top of Chrome to hand over the page you’re on. If you don’t see it, click the puzzle icon and pin plop');
  $('what').hidden = $('same').hidden = $('more').hidden = true;
  $('go').disabled = false;
  $('go').textContent = t('닫기', 'Close');
}

// ---------------------------------------------------------------- plop 과 만나기
const mix = async (name, ...parts) => new Uint8Array(await crypto.subtle.digest('SHA-256', cat(text.encode(name), ...parts)));

// 두 화면에 함께 보일 숫자. meet.rs 의 digits 와 셈이 같다
async function digits(home, key, ours, theirs) {
  const sum = await mix('plop-chrome-code/1', home, key, ours, theirs);
  const n = String(sum.slice(0, 6).reduce((all, b) => all * 256 + b, 0) % 1000000).padStart(6, '0');
  return `${n.slice(0, 3)} ${n.slice(3)}`;
}

async function meet(port) {
  const ws = new WebSocket(`ws://127.0.0.1:${port}/chrome/meet`);
  ws.binaryType = 'arraybuffer';
  const said = [];
  let wake = () => {};
  ws.onmessage = (e) => (said.push(JSON.parse(new TextDecoder().decode(e.data))), wake());
  const next = async () => {
    if (!said.length) await new Promise((ok, no) => ((wake = ok), (ws.onclose = no), setTimeout(no, 10000)));
    return said.shift();
  };
  const tell = (v) => ws.send(text.encode(JSON.stringify(v)));
  try {
    await new Promise((ok, no) => ((ws.onopen = ok), (ws.onerror = ws.onclose = no)));
    const [key, ours] = [unb64u(await ask({ do: 'me' })), crypto.getRandomValues(new Uint8Array(32))];
    tell({ card: b64u(await mix('plop-chrome-card/1', key, ours)) });
    const got = await next();
    const [home, theirs] = [unb64u(got.home), unb64u(got.salt)];
    if (home.length !== 32 || theirs.length !== 32) throw new Error('bad');
    tell({ key: b64u(key), salt: b64u(ours) });
    return { ws, next, port, home: got.home, code: await digits(home, key, ours, theirs), sure: false };
  } catch (e) {
    ws.close();
    throw e;
  }
}

async function seek() {
  while (!met && !done) {
    for await (const port of near(PORT)) {
      met = await meet(port).catch(() => null);
      if (met) return hold(met);
    }
    await sleep(1500);
  }
}

// 숫자를 보이는 동안. plop 에서 누르면 sure 가 오고, 끊기면 그 숫자는 버린다
function hold(now) {
  draw();
  now.ws.onclose = () => {
    if (done || met !== now) return;
    met = null;
    pressed = false;
    draw();
    seek();
  };
  now.ws.onmessage = (e) => {
    now.sure ||= JSON.parse(new TextDecoder().decode(e.data)).sure === true;
    join();
  };
  if (now.ws.readyState !== 1) now.ws.onclose();
}

// 양쪽에서 눌렀으면 잇는다.
async function join() {
  draw();
  if (!pressed || done || !(HOME || met?.sure)) return;
  if (await ask(HOME ? { do: 'join' } : { do: 'join', home: met.home, port: met.port })) return end();
  pressed = false;
  draw(t('plop 과 연결하지 못했어요. plop 이 켜져 있는지 보고 다시 눌러 주세요', 'Couldn’t connect to plop. Check that plop is open, then try again'));
}

$('go').addEventListener('click', async () => {
  if (done) return chrome.tabs.remove((await chrome.tabs.getCurrent()).id);
  pressed = true;
  join();
});

document.documentElement.lang = korean ? 'ko' : 'en';
$('title').textContent = t('plop 과 연결할까요?', 'Connect to plop?');
$('lead').textContent = t('보던 페이지와 Chrome 에서 할 일을 내 컴퓨터의 plop 에 맡길 수 있어요', 'Hand the page you’re on, and jobs in Chrome, to plop on your computer');
$('sent').textContent = t('맡긴 페이지의 글과 주소를 AI 에 보내요', 'Pages you hand over are sent to your AI');
$('sentmore').textContent = t('맡기거나 지켜보게 한 페이지, 맡긴 일이 연 페이지의 글과 주소가 이 컴퓨터의 plop 을 거쳐 내가 고른 AI 서비스(Claude, Codex, Gemini)로 가요. 로그인해야 보이는 페이지도 같아요', 'The text and address of pages you hand over, ask plop to watch, or that a job opens go through plop on this computer to the AI service you chose (Claude, Codex or Gemini). This includes pages you can only see when signed in');
$('never').textContent = t('열어 둔 다른 탭은 읽지 않아요', 'Your other tabs aren’t read');
$('nevermore').textContent = t('결제와 제출은 하지 않고 그 앞에서 멈춰요', 'plop stops before paying or submitting');
$('more').textContent = t('개인정보처리방침', 'Privacy policy');
$('go').textContent = t('동의하고 연결', 'Agree and connect');
draw();
if ((await ask({ do: 'state' })) === 'on') end();
else if (!HOME) seek();
