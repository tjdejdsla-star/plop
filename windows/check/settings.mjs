// 설정 창에서 여러 점검이 함께 쓰는 것: 한 장 열기, 줄 찾기, 고르는 칸과 스위치 다루기, 잠깐 뜨는 알림 읽기.
import { execFileSync } from 'node:child_process';
import { does, WIN } from './hand.mjs';

export const PAGES = { perm: '권한', eng: 'AI', use: '사용량', look: '화면 및 소리', noti: '알림', memo: '메모', mac: 'PC', help: '도움말' };
export const PANE = '.settings-pane';

/// 설정 안의 단추: s3('tropen'), s3('trpurge', { k: 'thread' })
export const s3 = (name, more = {}) => `#wdS [data-s3="${name}"]` + Object.entries(more).map(([k, v]) => `[data-${k}="${v}"]`).join('');
/// 이름이 그것인 줄.
export const row = name => `#wdS .s3r:has(.s3n b:text-is("${name}"))`;
/// 그 줄의 여럿 중 하나.
export const pick = (name, label) => `${row(name)} .s3g button:text-is("${label}")`;
export const toggle = name => `${row(name)} [role=switch]`;

/// 설정을 열어 그 쪽의 첫 장으로 간다. 이미 열려 있으면 쪽만 바꾼다. deep 이면 "더 보기"까지 펼친다.
export async function open(t, page, deep = false) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');
  if (!await t.count(PANE)) await t.press('#rail ' + does('preferences'));
  await t.press(`[data-act=gs][data-v=${page}]`);
  await t.sees(`[data-act=gs][data-v=${page}][aria-current]`);   // 제목의 글은 언어마다 다르다
  await t.sees('#wdS h1');
  await t.gone('#wdS .s3bk');
  if (deep) await more(t);
}

/// 더 보기를 펼친다. 이미 펼쳐져 있으면 그대로 둔다.
export async function more(t) {
  if (await t.count(s3('more') + '[aria-expanded=false]')) await t.press(s3('more'));
  await t.sees(s3('more') + '[aria-expanded=true]');
}

/// 여럿 중 고르는 줄에서 보기를 차례로 모두 고르고, 저마다 그것만 켜졌는지와 몸통의 값(ask)을 본다. 처음 것은 끝에 다시 눌러 제자리로 온다.
export async function each(t, name, choices, ask) {
  for (const [label, want] of [...choices, choices[0]]) {
    await t.press(pick(name, label));
    await chosen(t, name, label);
    await t.same(ask, want, `${name} 을(를) ${label} 로 골랐는데 몸통의 값이 달라요`);
  }
}

/// 그 줄에서 고른 것이 그 하나뿐인가.
export async function chosen(t, name, label) {
  await t.same(() => t.page.locator(`${row(name)} .s3g button[aria-pressed=true]`).allInnerTexts().then(l => l.join()), label, `${name} 에서 고른 표시가 달라요`);
}

/// 스위치가 켜졌는지.
export const lit = (t, name) => t.attr(toggle(name), 'aria-checked').then(v => v === 'true');

/// 스위치를 눌러 그 꼴로 만들고, 몸통에 닿았는지(ask), 다시 읽어도 그대로인지 본다.
export async function flip(t, page, name, want, ask, deep = false) {
  await t.press(toggle(name));
  await t.same(() => lit(t, name), want, `${name} 스위치가 바뀌지 않아요`);
  await t.same(ask, want, `${name} 의 값이 몸통에 닿지 않았어요`);
  await t.reload();
  await open(t, page, deep);
  await t.same(() => lit(t, name), want, `다시 읽으니 ${name} 스위치가 되돌아갔어요`);
}

/// 스위치를 켜 보고 꺼 본다. 처음 꼴로 돌아온다.
export async function flips(t, page, name, ask, deep = false) {
  for (let n = 0; n < 2; n++) await flip(t, page, name, !await lit(t, name), ask, deep);
}

/// 잠깐 떴다 사라지는 한 줄 알림.
export const said = (t, what) => t.until(async () => what.test(await t.page.evaluate(() => {
  const all = [];
  (function walk(root) { for (const e of root.querySelectorAll('*')) { if (e.id === 'toast') all.push(e.textContent); if (e.shadowRoot) walk(e.shadowRoot); } })(document);
  return all.join('\n');
})), `알림이 뜨지 않아요: ${what}`);

/// 복사해 둔 글.
/// 복사된 글. 윈도우에서 페이지로 읽으면 창이 앞에 있지 않을 때 끝나지 않기도 해서 윈도우에게 묻는다.
export const copied = async t => WIN ? clipboard() : t.page.evaluate(() => navigator.clipboard.readText());
function clipboard(again = true) {
  try {
    return execFileSync('pwsh', ['-NoProfile', '-Command', '[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Clipboard -Raw'], { encoding: 'utf8' }).replace(/\r?\n$/, '');
  } catch (e) {
    if (again && /Internal CLR error/.test(e.message)) return clipboard(false);   // 읽어 주는 PowerShell 이 켜지다 죽는 때가 있다
    throw e;
  }
}

/// 권한을 화면을 거치지 않고 정한다. 점검이 앞의 것에 기대지 않게.
export async function permit(t, body) {
  await t.post('/permissions', body);
  await t.reload();
}
