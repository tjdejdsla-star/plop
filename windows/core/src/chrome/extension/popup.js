// 위쪽의 plop 단추를 누르면 나오는 창. 지금 보던 페이지를 한 줄과 함께 plop 에 맡긴다.
import { korean, t } from './words.js';

const $ = (id) => document.getElementById(id);
let tab = null;

// 아직 잇지 않았거나, plop 이 꺼져 있거나, plop 에서 연결을 해제했다
function away(how) {
  for (const id of ['head', 'say', 'link']) $(id).hidden = false;
  $('head').textContent = t('plop 과 이어져 있지 않아요', 'Not connected to plop');
  $('say').textContent = how === 'new' ? t('연결하면 보던 페이지를 맡길 수 있어요.', 'Connect to hand over the page you’re on.') : t('plop 이 꺼져 있으면 켜 주세요. 켜져 있으면 다시 연결해 주세요.', 'Open plop if it’s closed. If it’s open, connect again.');
  $('link').textContent = how === 'new' ? t('연결하기', 'Connect') : t('다시 연결', 'Connect again');
}

// 읽을 수 있는 웹 페이지만 함께 보낸다. 이 컴퓨터의 plop 화면은 아니다
const web = (url) => /^https?:\/\//i.test(url || '') && !/^https?:\/\/(127\.|localhost|\[::1\])/i.test(url);

async function start() {
  const how = await chrome.runtime.sendMessage({ do: 'state' });
  if (how !== 'on') return away(how);
  const [now] = await chrome.tabs.query({ active: true, currentWindow: true });
  tab = now && web(now.url) ? now : null;
  $('page').textContent = tab ? tab.title || tab.url : t('이 페이지는 함께 보낼 수 없어요', 'This page can’t be sent along');
  $('text').placeholder = tab ? t('이 페이지로 무엇을 할까요?', 'What should plop do with this page?') : t('plop 에 맡길 말', 'Ask plop');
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
  $('told').textContent = out?.say || t('plop 에 보내지 못했어요. 다시 해 주세요.', 'Couldn’t send it to plop. Please try again.');
  if (out?.ok) $('text').value = '';
  fit();
}

$('form').addEventListener('submit', send);
$('text').addEventListener('input', fit);
$('text').addEventListener('keydown', (e) => e.key === 'Enter' && !e.shiftKey && !e.isComposing && send(e));
$('link').addEventListener('click', () => chrome.tabs.create({ url: 'connect.html' }).then(() => window.close()));
document.documentElement.lang = korean ? 'ko' : 'en';
$('send').setAttribute('aria-label', t('보내기', 'Send'));
$('ring').setAttribute('aria-label', t('기다리는 중', 'Waiting'));
start();
