// 위쪽의 plop 단추를 누르면 나오는 창. 지금 보던 페이지를 한 줄과 함께 plop 에 맡긴다.
const $ = (id) => document.getElementById(id);
let tab = null;

function away() {
  $('head').hidden = $('say').hidden = false;
  $('head').textContent = 'plop 과 이어져 있지 않아요';
  $('say').textContent = 'plop 을 켜고 설정 › Mac › Mac 제어와 Google 의 Chrome 에서 연결해 주세요.';
}

// 읽을 수 있는 웹 페이지만 함께 보낸다. 이 컴퓨터의 plop 화면은 아니다
const web = (url) => /^https?:\/\//i.test(url || '') && !/^https?:\/\/(127\.|localhost|\[::1\])/i.test(url);

async function start() {
  if (!(await chrome.runtime.sendMessage({ do: 'state' }))) return away();
  const [t] = await chrome.tabs.query({ active: true, currentWindow: true });
  tab = t && web(t.url) ? t : null;
  $('page').textContent = tab ? tab.title || tab.url : '이 페이지는 함께 보낼 수 없어요';
  $('text').placeholder = tab ? '이 페이지로 무엇을 할까요?' : 'plop 에 맡길 말';
  $('text').setAttribute('aria-label', $('text').placeholder);
  $('desk').hidden = false;
  $('text').focus();
}

function fit() {
  const box = $('text');
  box.style.height = '28px';
  box.style.height = `${box.scrollHeight}px`;
  $('send').disabled = !box.value.trim() || !$('ring').hidden;
}

async function send(e) {
  e?.preventDefault();
  const say = $('text').value.trim();
  if (!say || !$('ring').hidden) return;
  $('ring').hidden = false;
  $('told').hidden = true;
  fit();
  const out = await chrome.runtime.sendMessage({ do: 'hand', say, tab: tab?.id }).catch(() => null);
  $('ring').hidden = true;
  $('told').hidden = false;
  $('told').textContent = out?.say || 'plop 에 보내지 못했어요. 다시 해 주세요.';
  if (out?.ok) $('text').value = '';
  fit();
}

$('form').addEventListener('submit', send);
$('text').addEventListener('input', fit);
$('text').addEventListener('keydown', (e) => e.key === 'Enter' && !e.shiftKey && !e.isComposing && send(e));
start();
