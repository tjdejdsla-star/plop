// 허용 묻기 둘째: 여럿을 한꺼번에 물을 때(이번만, 이 일 동안, 까닭 적어 거절, 모두), 두 창에서 함께 볼 때.
import { does } from '../hand.mjs';
import { nap } from '../plop.mjs';
import { BADGE, HOME, INSTALL, NO, PUSH, YES, ended, home, need, nothingLeft, work } from './asks.mjs';

export const title = '허용 묻기: 한꺼번에, 두 창에서';

const SCRIPT = { ask: 'python 정리.py', why: '표 정리하기' };
const LINE = '#side-body ' + does('other', { k: 'ask' });
const one = a => `button[data-act=ask][data-a="${a}"]`;

export async function run(t) {
  await t.start();
  await several(t);
  await together(t);
}

/// AI 가 도구 여럿을 한꺼번에 쓰려 하면 물음도 여럿이다. 하나는 스레드에, 나머지는 따로 나온다.
async function several(t) {
  const ask = async (name, ...steps) => {
    await t.post('/remembered/forget', { all: true }); // 앞에서 늘 허용한 것이 있으면 묻지 않는다
    t.acts([work(name, { asks: steps })]);
    const row = await t.give(name + ' 해 줘', { want: 'me' });
    await home(t);
    await t.same(() => t.text(BADGE), String(steps.length), '왼쪽 메뉴의 수가 물은 수와 달라요');
    return row.id;
  };
  const left = n => t.until(async () => (await t.state()).asks.length === n, `물음이 ${n}개가 되지 않아요`);
  let id;
  await t.check('여럿을 한꺼번에 물으면: 모두 홈에 나오고, 누르면 하려는 일과 네 단추가 나옴', async () => {
    id = await ask('셋을 한꺼번에', INSTALL, PUSH, SCRIPT);
    await t.same(() => t.count(LINE), 2, '따로 나온 물음의 수가 달라요');
    await t.press(LINE + ' >> text=GitHub에 올려도 될까요');
    await t.sees(/허용하면 다음부터 묻지 않는 것: git push origin/);
    for (const a of ['0', 'once', 'job', 'always']) await t.sees(one(a));
  });
  await t.check('내 차례에서 하나를 열어 둔 화면의 크게 보기: 그것만 크게 보이고, 다시 누르면 나란히 돌아옴', async () => {
    const zoom = '#mn [data-act=zoomPane]', panes = () => t.count('#mn .pane:not([data-gone])'), had = await panes();
    await t.press(zoom);
    await t.same(() => t.attr(zoom, 'aria-pressed'), 'true', '크게 보이지 않아요');
    await t.same(panes, 1, '다른 칸이 남아 있어요');
    await t.press(zoom);
    await t.same(panes, had, '나란히 돌아오지 않아요');
    await t.sees(one('once'));
  });
  await t.check('이번만: 허용하되 기억하지 않음', async () => {
    await t.press(one('once'));
    await left(2);
    if ((await t.get('/remembered')).items.length) throw Error('이번만이라고 했는데 기억했어요');
  });
  await t.check('이 일 동안: 허용하고 남은 것은 하나', async () => {
    await home(t);
    await t.press(LINE);
    await t.press(one('job'));
    await left(1);
    if ((await t.get('/remembered')).items.length) throw Error('이 일 동안이라고 했는데 늘 기억했어요');
  });
  await t.check('마지막 하나까지 허용하면: 일이 이어져 끝남', async () => {
    await home(t);
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('허용'));
    await ended(t, id, YES);
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
  await t.check('거절을 길게 누르면: 까닭을 적을 수 있고 그 말이 AI 에게 감', async () => {
    id = await ask('둘을 한꺼번에', INSTALL, PUSH);
    await t.press(LINE);
    await t.press(one('0'), { delay: 900 });
    await t.write('input[data-in^="deny:"]', '금요일에 올려 줘');
    await t.press('.denyn [data-act=send]');
    await left(1);
    await home(t);
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('허용'));
    await ended(t, id, '금요일에 올려 줘');
    await t.press(does('aux-close'));
  });
  await t.check('화면이 바쁠 때 거절을 길게 누르고, 까닭 적기에서 그만두기: 답하지 않고 네 단추로 돌아옴', async () => {
    id = await ask('셋을 다시 한꺼번에', INSTALL, PUSH, SCRIPT);
    await t.press(LINE);
    await t.find(one('0')).first().hover();
    // 누른 것을 화면이 0.8초 늦게 알아챈다
    await t.page.evaluate(() => window.addEventListener('pointerdown', () => { const end = performance.now() + 800; while (performance.now() < end); }, { once: true, capture: true }));
    const down = t.page.mouse.down();
    await nap(700);
    await Promise.all([down, t.page.mouse.up()]);
    await t.press('.denyn [data-act=denyx]');
    await t.sees(one('once'));
    await left(3);
  });
  await t.check('모두 거절: 따로 나온 물음이 한 번에 걷힘', async () => {
    await t.press('[data-act=askall][data-v=deny]');
    await left(1);
    await home(t);
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('거절'));
    await ended(t, id, NO);
    await t.press(does('aux-close'));
  });
  await t.check('모두 허용: 따로 나온 물음이 한 번에 허용됨. 밖으로 보내는 것은 남겨 두고 그렇다고 말함', async () => {
    id = await ask('셋을 마지막으로 한꺼번에', INSTALL, PUSH, SCRIPT);
    await t.press(LINE);
    await t.press('[data-act=askall][data-v=allow]');
    await t.sees('#toast >> text=1개 허용했어요. 밖으로 보내는 것은 하나씩 봐 주세요');
    await left(2);
    await t.press('#mn >> text=GitHub에 올려도 될까요');
    await t.press(one('once'));
    await left(1);
    await home(t);
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('허용'));
    await ended(t, id, YES);
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
}

async function together(t) {
  await t.check('두 창에서 같은 물음을 볼 때: 한쪽에서 답하면 다른 쪽에서도 걷힘', async () => {
    t.acts([work('두 창에서 보기', INSTALL)]);
    const { id } = await t.give('두 창에서 보기 해 줘', { want: 'me' });
    const other = await t.page.context().newPage();
    await other.goto(t.plop.url);
    const card = other.locator(HOME).filter({ visible: true });
    await card.first().waitFor({ timeout: 15000 });
    await home(t);
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('거절'));
    await ended(t, id, NO);
    await t.until(async () => !(await card.count()), '다른 창에 답한 물음이 남아 있어요', 10);
    await other.close();
    await t.press(does('aux-close'));
  });
}
