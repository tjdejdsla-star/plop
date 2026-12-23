// 내 기능: 켜고 끄기, 하는 일 고치기, 지금 하기, 말로 고치기, 지우기와 되돌리기.
import { does } from '../hand.mjs';

export const title = '내 기능';

const NAME = '아침 문장';
const row = t => t.page.locator('#tool-list .item-row', { hasText: NAME });
const flip = t => row(t).locator(does('flip'));
const feature = async t => (await t.get('/addons')).addons.find(a => a.name === NAME);

async function open(t) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');
  await t.press('#rail ' + does('auto'));
  await t.press(row(t).locator(does('manage-auto')));
  await t.sees(t.page.locator('#library h1', { hasText: NAME }));
}

export async function run(t) {
  await t.start();
  t.acts([
    { when: '평일 아침 8시로', json: { when: { at: ['08:00'], days: '1-5' }, did: '평일 아침 8시로 바꿨어요.' }, talk: '{"when": {"at": ["08:00"], "days": "1-5"}, "did": "평일 아침 8시로 바꿨어요."}' },
    { when: '좋은 문장', json: { say: '오늘의 문장이에요: 천천히 가도 괜찮아요.' }, talk: '{"say": "오늘의 문장이에요: 천천히 가도 괜찮아요."}' },
  ]);
  await t.post('/addons', { name: NAME, prompt: '좋은 문장 하나를 골라 알려 줘', when: { at: ['07:00'] }, on: true });
  await t.reload();

  await t.check('켜고 끄기: 스위치대로 바뀌고 다시 읽어도 그대로', async () => {
    await open(t);
    const was = (await feature(t)).on;
    for (const on of [!was, was]) {
      await t.press(flip(t));
      await t.same(async () => (await feature(t)).on, on, '켜고 끄기가 바뀌지 않았어요');
      await t.reload();
      await open(t);
      await t.same(() => t.attr(flip(t), 'aria-checked'), String(on), '스위치가 달라요');
    }
  });
  await t.check('하는 일 고치기: 취소하면 그대로, 저장하면 바뀜', async () => {
    await open(t);
    await t.press(does('au-text'));
    await t.write('#auto-text', '지우다 만 글');
    await t.press(does('au-text-no'));
    await t.sees('#library >> text=좋은 문장 하나를 골라 알려 줘');
    await t.press(does('au-text'));
    await t.write('#auto-text', '좋은 문장 하나를 골라 짧게 알려 줘');
    await t.press(does('au-text-yes'));
    await t.sees(/저장했어요/);
    await t.sees('#library >> text=좋은 문장 하나를 골라 짧게 알려 줘');
    await t.same(async () => (await feature(t)).prompt.trim(), '좋은 문장 하나를 골라 짧게 알려 줘', '하는 일이 바뀌지 않았어요');
  });
  await t.check('말로 고치기: "평일 아침 8시로 바꿔 줘" 하면 때가 바뀜', async () => {
    await open(t);
    await t.write('#auto-ask', '평일 아침 8시로 바꿔 줘');
    await t.press(does('au-ask'));
    await t.sees(/평일 아침 8시로 바꿨어요/, 15);
    await t.sees(t.page.locator('#library .line', { hasText: '언제' }).getByText(/평일.*8시/));
  });
  await t.check('지금 하기: 바로 한 번 하고 지난 기록과 알림에 남음', async () => {
    await open(t);
    if (!(await feature(t)).on) await t.press(flip(t));
    await t.press(does('au-run'));
    await t.sees(/지금 할게요/);
    await t.until(async () => (await t.get('/msgs')).msgs.some(m => /천천히 가도 괜찮아요/.test(m.text)), '한 것이 오지 않았어요', 25);
    await t.sees('#library >> text=지난 기록', 15);
  });
  await t.check('지우기: 목록에서 빠지고, 되돌리기를 누르면 그대로 돌아옴', async () => {
    await open(t);
    await t.press(does('au-more'));
    await t.press(does('au-delete'));
    await t.sees(/지웠어요/);
    await t.gone(row(t));
    if (await feature(t)) throw Error('지워지지 않았어요');
    await t.press('#toast ' + does('undo'));
    await t.sees(row(t));
    if ((await feature(t))?.prompt.trim() !== '좋은 문장 하나를 골라 짧게 알려 줘') throw Error('하는 일이 돌아오지 않았어요');
  });
}
