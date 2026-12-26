// 허용 묻기 둘째: 여럿을 한꺼번에 물을 때(카드마다 답하기, 까닭 적어 거절, 모두 이번만), 두 창에서 함께 볼 때.
import { does } from '../hand.mjs';
import { nap } from '../plop.mjs';
import { BADGE, HERE, HOME, INSTALL, NO, PUSH, YES, answer, card, ended, home, nothingLeft, work } from './asks.mjs';

export const title = '허용 묻기: 한꺼번에, 두 창에서';

const SCRIPT = { ask: 'python 정리.py', why: '표 정리하기' };
/// 무엇을 묻는 카드인지로 하나를 고른다
const about = word => `${HOME}:has-text("${word}")`;
const TOOL = about('프로그램을 설치해도 될까요'), SHIP = about('GitHub에 올릴까요'), RUN = about('스크립트를 돌려도 될까요');
/// 허용한 카드가 있던 자리에 몇 초 남는 한 줄
const HELD = HOME + '.tc-held';

export async function run(t) {
  await t.start();
  await several(t);
  await together(t);
}

/// AI 가 도구 여럿을 한꺼번에 쓰려 하면 물음도 여럿이다. 물음마다 카드가 하나다.
async function several(t) {
  const ask = async (name, ...steps) => {
    await t.post('/remembered/forget', { all: true }); // 앞에서 늘 허용한 것이 있으면 묻지 않는다
    t.acts([work(name, { asks: steps })]);
    const row = await t.give(name + ' 해 줘', { want: 'me' });
    await home(t);
    await t.same(() => t.text(BADGE), String(steps.length), '왼쪽 메뉴의 수가 물은 수와 달라요');
    await t.gone(HELD);
    await t.same(() => t.count(HOME), steps.length, '카드의 수가 물은 수와 달라요');
    return row.id;
  };
  const left = n => t.until(async () => (await t.state()).asks.length === n, `물음이 ${n}개가 되지 않아요`);
  const forgot = async () => { if ((await t.get('/remembered')).items.length) throw Error('이번만이라고 했는데 기억했어요'); };
  let id;
  await t.check('여럿을 한꺼번에 물으면: 물음마다 카드가 하나씩 나오고, Enter 로 누를 단추는 맨 앞 카드에만 있음', async () => {
    id = await ask('셋을 한꺼번에', INSTALL, PUSH, SCRIPT);
    for (const [card, names] of [[TOOL, ['거절', '허용']], [SHIP, ['그만두기', '올리기']]]) for (const name of names) await t.sees(`${card} ${answer(name)}`);
    await t.same(() => t.count(HOME + ':has([data-tc-top])'), 1, 'Enter 로 누를 단추가 여러 카드에 있어요');
  });
  await t.check('허용한 뒤의 이번만으로: 기억한 것을 지우고, 남은 카드는 그대로임', async () => {
    await t.press(`${RUN} ${answer('허용')}`);
    await left(2);
    await t.sees(HELD + ' >> text=다음부터 묻지 않아요');
    if (!(await t.get('/remembered')).items.length) throw Error('허용했는데 기억하지 않았어요');
    await t.press(HELD + ' >> text=이번만으로');
    await t.until(async () => !(await t.get('/remembered')).items.length, '이번만이라고 했는데 기억이 남았어요');
    await t.gone(HELD);
    await t.same(() => t.count(HOME), 2, '남은 카드의 수가 달라요');
  });
  await t.check('마지막 하나까지 허용하면: 일이 이어져 끝남', async () => {
    await t.press(`${TOOL} ${answer('허용')}`);
    await t.press(`${SHIP} ${answer('올리기')}`);
    await ended(t, id, YES);
    await nothingLeft(t);
  });
  await t.check('거절을 길게 누르면: 까닭을 적을 수 있고 그 말이 AI 에게 감', async () => {
    id = await ask('둘을 한꺼번에', INSTALL, PUSH);
    await t.press(`${SHIP} ${answer('그만두기')}`, { delay: 900 });
    await t.write(SHIP + ' .tc-write input', '금요일에 올려 줘');
    await t.press(`${SHIP} ${card('write')}`);
    await left(1);
    await t.press(`${TOOL} ${answer('허용')}`);
    await ended(t, id, '금요일에 올려 줘');
    await nothingLeft(t);
  });
  await t.check('화면이 바쁠 때 거절을 길게 눌러도: 거절되지 않고 까닭을 물음', async () => {
    id = await ask('셋을 다시 한꺼번에', INSTALL, PUSH, SCRIPT);
    await t.find(`${SHIP} ${answer('그만두기')}`).first().hover();
    // 누른 것을 화면이 0.8초 늦게 알아챈다
    await t.page.evaluate(() => window.addEventListener('pointerdown', () => { const end = performance.now() + 800; while (performance.now() < end); }, { once: true, capture: true }));
    const down = t.page.mouse.down();
    await nap(700);
    await Promise.all([down, t.page.mouse.up()]);
    await t.sees(SHIP + ' .tc-write input');
    await left(3);
  });
  await t.check('작업실의 모두 이번만: 밖으로 보내는 것은 남겨 두고 나머지를 한 번에 허용하며, 기억하지 않음', async () => {
    await t.press(`${TOOL} ${card('open')}`);
    await t.press('#messages ' + card('all'));
    await t.sees('#toast >> text=2개를 이번만 허용했어요');
    await left(1);
    await forgot();
    await t.press(`${HERE} ${answer('그만두기')}`);
    await ended(t, id, NO);
    await nothingLeft(t);
  });
}

async function together(t) {
  await t.check('두 창에서 같은 물음을 볼 때: 한쪽에서 답하면 다른 쪽에서도 걷힘', async () => {
    t.acts([work('두 창에서 보기', INSTALL)]);
    const { id } = await t.give('두 창에서 보기 해 줘', { want: 'me' });
    const other = await t.page.context().newPage();
    await other.goto(t.plop.url);
    const seen = other.locator(HOME + ':not(.tc-held)').filter({ visible: true });
    await seen.first().waitFor({ timeout: 15000 });
    await home(t);
    await t.press(`${HOME} ${answer('거절')}`);
    await ended(t, id, NO);
    await t.until(async () => !(await seen.count()), '다른 창에 답한 물음이 남아 있어요', 10);
    await other.close();
  });
}
