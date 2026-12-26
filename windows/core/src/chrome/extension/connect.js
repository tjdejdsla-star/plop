// 처음 이을 때의 화면. 무엇이 어디로 가는지 보이고, 사용자가 동의해야 이어진다. 그 전에는 확장이 어느 페이지도 읽지 않는다.
import { HOME } from './home.js';
import { korean, t } from './words.js';

const $ = (id) => document.getElementById(id);
const ask = (what) => chrome.runtime.sendMessage(what);
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
let done = false;

function end() {
  done = true;
  $('title').textContent = t('연결했어요', 'Connected');
  $('lead').textContent = t('Chrome 위쪽의 plop 단추로 보던 페이지를 맡길 수 있어요', 'Use the plop button at the top of Chrome to hand over the page you’re on');
  $('note').hidden = $('more').hidden = true;
  $('go').disabled = false;
  $('go').textContent = t('닫기', 'Close');
}

// 이어질 때까지 다시 해 본다. plop 에서 연결을 누르는 것이 나중이어도 된다
async function join() {
  $('go').disabled = true;
  $('go').textContent = t('연결하고 있어요', 'Connecting');
  while (!(await ask({ do: 'join' }))) {
    $('note').hidden = false;
    await sleep(1500);
  }
  end();
}

$('go').addEventListener('click', async () => {
  if (!done) return join();
  chrome.tabs.remove((await chrome.tabs.getCurrent()).id);
});

document.documentElement.lang = korean ? 'ko' : 'en';
$('title').textContent = t('plop 과 연결할까요?', 'Connect to plop?');
$('lead').textContent = t(
  '맡기거나 지켜보게 한 페이지와 plop 이 연 페이지의 글과 주소를 내가 고른 AI(Claude, Codex, Gemini)에 보내요. 로그인해야 보이는 페이지도 같아요',
  'The text and address of pages you hand over, pages you ask plop to watch, and pages plop opens are sent to the AI you chose (Claude, Codex or Gemini), including pages that need you to be signed in',
);
$('note').textContent = HOME ? t('plop 을 켜 주세요', 'Open plop') : t('plop 앱의 설정 › Mac › Chrome 에서 연결을 눌러 주세요', 'In the plop app, open Settings › Mac › Chrome and connect');
$('more').textContent = t('개인정보처리방침', 'Privacy policy');
$('go').textContent = t('동의하고 연결', 'Agree and connect');
$('go').disabled = false;
ask({ do: 'state' }).then((how) => how === 'on' && end());
