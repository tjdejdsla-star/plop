// 좁은 창(너비 900 아래)의 점검이 함께 쓰는 것. 이 화면의 단추는 하는 일의 이름을 data-act 에 적는다.
export const act = (name, v) => `[data-act="${name}"]` + (v === undefined ? '' : `[data-v="${v}"]`);
export const tab = page => '.wtabs ' + (page === 'plop' ? act('home') : act('page', page));
/// 지금 앞에 있는 장. 넘어가는 동안에는 물러나는 장이, 메모에서는 그 아래에 앞의 장이 함께 있다.
export const PANE = '#mn .pane:not([data-gone], .back)';
export const TOAST = '#toast.on';
/// 점검을 여는 창 크기. 노트북에서 창을 작게 둔 사람의 것이다.
export const SMALL = { width: 480, height: 800 };
/// 뒤로 가는 단추. 설정은 대화를 덮고, 대화는 목록을 덮으므로 위의 것부터 찾는다.
const BACKS = ['.settings-back', '.settings-rail ' + act('setback'), `${PANE} ${act('back')}`, '.drshow' + act('tabback'), '#talk.on #tkDrop'];

/// 아래 줄이 보일 때까지 뒤로 나온다: 열린 서랍, 대화, 결과, 설정에서.
export async function out(t) {
  if (await t.count('.app.drov')) await t.keys('Escape');
  const next = async () => {
    for (const at of [tab('plop'), ...BACKS]) if (await t.count(at)) return at;
  };
  for (let deep = 0; deep < 5; deep++) {
    const at = await t.until(next, '아래 줄도, 뒤로 가는 단추도 없어요');
    if (at === tab('plop')) return;
    await t.press(at);
  }
}

/// 아래 줄에서 화면을 고른다.
export async function goTab(t, page) {
  await out(t);
  await t.press(tab(page));
  await t.same(() => t.attr(tab(page), 'aria-current'), 'page', `아래 줄의 ${page} 칸이 켜지지 않아요`);
}

/// 서랍을 연다. more 면 "더 보기" 도 펼친다.
export async function drawer(t, more = false) {
  await out(t);
  await t.press('.drshow' + act('drhide'));
  await t.sees('.app.drov .dr .home-b');
  if (more && await t.attr('.dr ' + act('drmore'), 'aria-expanded') !== 'true') await t.press('.dr ' + act('drmore'));
}
export const shut = t => t.gone('.app.drov');

/// 작업실의 줄을 눌러 그 대화를 연다.
export async function openTalk(t, name, id) {
  await goTab(t, 'workbench');
  await t.press(`${PANE} .work-desk ` + (id ? `.wb-open[data-id="${id}"]` : `.wb-row:has-text("${name}") .wb-open`));
  await t.sees(`${PANE} .th-pg`);
}

/// where 안의 단추가 창 밖으로 나가거나, 글이 잘리거나 두 줄로 갈라지지 않는지 창 너비를 바꿔 가며 본다. 끝나면 처음 크기로 돌려놓는다.
export async function fits(t, where, widths) {
  const { width: was, height } = t.plop;
  let bad;
  try {
    for (const width of widths) {
      await t.size(width, height);
      await t.until(async () => !(bad = await spilt(t, where)).length, () => `너비 ${width} 에서 단추가 넘쳐요: ${bad.join(', ')}`);
    }
  } finally { await t.size(was, height); }
}
const spilt = (t, where) => t.find(`${where} button:visible`).evaluateAll(all => all.filter(b => {
  const { left, right } = b.getBoundingClientRect(), words = document.createRange();
  words.selectNodeContents(b);
  const lines = new Set([...words.getClientRects()].map(r => Math.round(r.top))).size;
  return left < -1 || right > innerWidth + 1 || b.scrollWidth > b.clientWidth + 1 || (!b.children.length && lines > 1);
}).map(b => b.innerText.trim() || b.ariaLabel || b.className));
