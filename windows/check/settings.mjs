// 설정 창을 열고 그 쪽으로 가기. 설정을 보는 점검들이 함께 쓴다.
import { does } from './hand.mjs';

/// 설정 안의 단추: s3('tropen'), s3('trpurge', { k: 'thread' })
export const s3 = (name, more = {}) => `#wdS [data-s3="${name}"]` + Object.entries(more).map(([k, v]) => `[data-${k}="${v}"]`).join('');

/// 설정의 그 쪽(mac, help …)을 연다. 안쪽 장이 열려 있으면 거기서 나온다.
export async function settings(t, page) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');
  if (!(await t.count('.settings-pane'))) await t.press('#rail ' + does('preferences'));
  await t.press(`[data-act=gs][data-v=${page}]`);
  await t.sees(`#wdS[data-g=${page}] .s3h`);
  if (await t.count('#wdS .s3bk')) await t.press('#wdS .s3bk');
  await t.gone('#wdS .s3bk');
}

/// 그 쪽의 "더 보기" 까지 펼친다.
export async function opened(t, page) {
  await settings(t, page);
  if ((await t.attr(s3('more'), 'aria-expanded')) !== 'true') await t.press(s3('more'));
  await t.same(() => t.attr(s3('more'), 'aria-expanded'), 'true', '더 보기가 펼쳐지지 않아요');
}

/// 이름이 그 글인 줄(왼쪽 이름, 오른쪽 값).
export const row = name => `#wdS .s3r:has(.s3n b:text-is("${name}"))`;

/// 잠깐 떴다 사라지는 한 줄 알림.
export const said = (t, what) => t.until(async () => what.test(await t.page.evaluate(() => {
  const all = [];
  (function walk(root) { for (const e of root.querySelectorAll('*')) { if (e.id === 'toast') all.push(e.textContent); if (e.shadowRoot) walk(e.shadowRoot); } })(document);
  return all.join('\n');
})), `알림이 뜨지 않아요: ${what}`);

/// 복사해 둔 글.
export const copied = t => t.page.evaluate(() => navigator.clipboard.readText());

/// 스위치가 켜졌는지.
export const lit = (t, name) => t.attr(`${row(name)} .s3sw`, 'aria-checked').then(v => v === 'true');

/// 이름이 그 글인 줄의 스위치를 눌러 그 꼴로 만들고, 몸통에 닿았는지(ask), 다시 읽어도 그대로인지 본다.
export async function flip(t, page, name, want, ask) {
  await t.press(`${row(name)} .s3sw`);
  await t.same(() => lit(t, name), want, `"${name}" 스위치가 바뀌지 않아요`);
  await t.same(ask, want, `"${name}" 이 몸통에 닿지 않았어요`);
  await t.reload();
  await opened(t, page);
  await t.same(() => lit(t, name), want, `"${name}" 이 다시 읽으면 되돌아가요`);
}
