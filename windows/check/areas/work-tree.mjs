// 작업실의 왼쪽: 한 프로젝트에 스레드가 많을 때. 열 줄까지만 보이고 그 밑은 펼쳐서 본다.
import { does } from '../hand.mjs';

export const title = '작업실: 스레드가 많은 프로젝트';

const ROOM = '긴 여행', MORE = '#tree ' + does('more-threads', { p: ROOM });
const leaves = t => t.page.locator('#tree .leaf:not(.more)').evaluateAll(all => all.map(b => +b.dataset.id));
const count = (t, want, why) => t.same(async () => (await leaves(t)).length, want, why);

export async function run(t) {
  await t.start();
  await t.post('/projects', { name: ROOM });
  const all = [];
  for (let n = 1; n <= 13; n++) all.push((await t.give(`${n}일째 일정 짜 줘`, { room: ROOM })).id);
  await t.press('#rail ' + does('main'));
  await folded(t);
  await seats(t, all);
  await finding(t);
}

async function folded(t) {
  await t.check('스레드가 열셋이면: 열 줄과 "3개 더 보기"가 보이고, 가려진 새 결과의 수가 그 줄에 있음', async () => {
    await count(t, 10, '열 줄이 아니에요');
    await t.same(async () => (await t.text(MORE)).replace(/\s+/g, ' '), '3개 더 보기 3', '더 보기 줄이 달라요');
  });
  await t.check('더 보기와 접기: 누르면 모두 보이고, 접으면 열 줄로 돌아오며 그 줄이 화면에 남음', async () => {
    await t.size(1180, 480);   // 목록이 한 화면에 다 들어가지 않게
    await t.press(MORE);
    await count(t, 13, '다 보이지 않아요');
    await t.same(() => t.text(MORE), '접기', '접기로 바뀌지 않아요');
    await t.press(MORE);
    await count(t, 10, '접히지 않아요');
    await t.same(() => t.find(MORE).evaluate(e => { const a = e.getBoundingClientRect(), b = e.closest('#tree').getBoundingClientRect(); return a.top >= b.top - 1 && a.bottom <= b.bottom + 1; }), true, '접은 뒤 그 줄이 보이지 않아요');
    await t.size(1180, 780);
  });
}

async function seats(t, all) {
  await t.check('볼 것이 먼저: 지금 연 스레드와 새 결과는 밑에 있어도 열 줄 안에 보임', async () => {
    const first = await leaves(t), away = all.filter(id => !first.includes(id))[0];
    await t.press(MORE);
    await t.press('#tree ' + does('thread', { id: away }));
    await t.sees('#messages .rc');
    await t.press(MORE);
    await t.until(async () => (await leaves(t)).includes(away), '지금 연 스레드가 가려졌어요');
    for (const id of first.slice(0, 2)) {   // 본 것은 자리를 내주고, 안 본 결과가 남는다
      await t.press('#tree ' + does('thread', { id }));
      await t.until(async () => (await t.threads()).find(l => l.id === id).phase === 'done', '봤는데도 새 결과예요');
    }
    const fresh = new Set((await t.threads()).filter(l => l.phase === 'new').map(l => l.id));
    await t.same(async () => { const now = new Set(await leaves(t)); return [...fresh].filter(id => now.has(id)).length; }, Math.min(fresh.size, 9), '안 본 결과가 가려졌어요');
    await count(t, 10, '열 줄이 아니에요');
  });
}

async function finding(t) {
  await t.check('찾는 동안에는 줄이지 않고, 다시 읽으면 열 줄로 돌아옴', async () => {
    await t.press('#pj-head ' + does('tree-search'));
    await t.write('#find', '일정');
    await t.gone(MORE);
    await count(t, 13, '찾은 것이 다 보이지 않아요');
    await t.keys('Escape');
    await t.sees(MORE);
    await t.press(MORE);
    await t.reload();
    await t.press('#rail ' + does('main'));
    await count(t, 10, '다시 읽으니 펼쳐져 있어요');
  });
}
