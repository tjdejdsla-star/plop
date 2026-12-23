// 설정 창에서 여러 점검이 함께 쓰는 것: 한 장 열기, 줄 찾기, 고르는 칸과 스위치 다루기.
import { does } from './hand.mjs';

export const PAGES = { perm: '권한', eng: 'AI', use: '사용량', look: '화면 및 소리', noti: '알림', mac: 'PC', help: '도움말' };
export const PANE = '.settings-pane';

/// 설정을 열어 그 장으로 간다. 이미 열려 있으면 장만 바꾼다.
export async function open(t, page) {
  if (!await t.count(PANE)) await t.press('#rail ' + does('preferences'));
  await t.press(`[data-act=gs][data-v=${page}]`);
  await t.sees(`#wdS h1:text-is("${PAGES[page]}")`);
}

/// 이름이 그것인 줄.
export const row = name => `#wdS .s3r:has(.s3n b:text-is("${name}"))`;
/// 그 줄의 여럿 중 하나.
export const pick = (name, label) => `${row(name)} .s3g button:text-is("${label}")`;
export const toggle = name => `${row(name)} [role=switch]`;

/// 더 보기를 펼친다. 이미 펼쳐져 있으면 그대로 둔다.
export async function more(t) {
  if (await t.count('#wdS [data-s3=more][aria-expanded=false]')) await t.press('#wdS [data-s3=more]');
  await t.sees('#wdS [data-s3=more][aria-expanded=true]');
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

/// 스위치를 두 번 눌러 켜고 끄며, 저마다 몸통의 값(ask)과 다시 읽은 뒤의 꼴을 본다.
export async function flip(t, page, name, ask, prepare = () => {}) {
  for (let n = 0; n < 2; n++) {
    const want = await t.attr(toggle(name), 'aria-checked') !== 'true';
    await t.press(toggle(name));
    await t.same(() => t.attr(toggle(name), 'aria-checked'), String(want), `${name} 스위치가 바뀌지 않아요`);
    await t.same(ask, want, `${name} 의 값이 몸통에 닿지 않았어요`);
    await t.reload();
    await open(t, page);
    await prepare();
    await t.same(() => t.attr(toggle(name), 'aria-checked'), String(want), `다시 읽으니 ${name} 스위치가 되돌아갔어요`);
  }
}

/// 권한을 화면을 거치지 않고 정한다. 점검이 앞의 것에 기대지 않게.
export async function permit(t, body) {
  await t.post('/permissions', body);
  await t.reload();
}
