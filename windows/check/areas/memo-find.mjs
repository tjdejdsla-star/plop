// 메모의 찾아 오기: 관심사를 모를 때, 찾는 중, 담기, 관심 없음, 되돌리기, 원본 열기.
import { does } from '../hand.mjs';
import { memoOf, rowOf, standIn, toMemos } from './memo.mjs';

export const title = '메모 찾아 오기';

const FOUND = [
  { kind: '글', topic: '캠핑', title: '비 오는 날 텐트 치기', url: 'https://example.com/tent', why: '주말 캠핑에 바로 쓸 수 있어요', apply: '비 올 때 챙길 것을 목록으로 만들기' },
  { kind: '도구', topic: '캠핑', title: '짐 목록 만드는 표', url: 'https://example.org/list', why: '빠뜨린 짐이 없는지 볼 수 있어요', apply: '우리 가족 짐 목록을 표로 만들기' },
  { kind: '영상', topic: '요리', title: '코펠로 밥 짓기', url: 'https://example.net/rice', why: '캠핑에서 밥 지을 때 좋아요', apply: '밥 짓는 차례를 한 장으로 정리하기' },
];
const found = async (t, kind) => (await t.get('/suggest'))[kind].map(i => i.title);
const pick = (t, words) => t.press(rowOf(t, words));
const shown = (t, words) => t.sees(t.page.locator('#library h1', { hasText: words }));

export async function run(t) {
  await t.start();
  await standIn(t);
  await t.check('찾아 오기: 아직 관심사를 모르면 왜 찾지 않았는지 말해 줌', async () => {
    await toMemos(t);
    await t.press(does('me-find'));
    await t.sees(/아직 관심사를 몰라 찾지 않았어요/, 15);
    await t.sees(does('me-find') + ' >> text=plop 이 찾아 오기');
  });
  await t.check('찾아 오기: 찾는 중이 보이다가 찾은 자료가 목록에 생김', async () => {
    t.acts([{ when: '제안 찾기', talk: JSON.stringify({ items: FOUND }), wait: 1 }]);
    await t.give('주말 캠핑 준비물 정리해 줘');
    await toMemos(t);
    await t.press(does('me-find'));
    await t.sees(does('me-find') + ' >> text=찾는 중', 3);
    for (const f of FOUND) await t.sees(rowOf(t, f.title), 20);
    await t.sees(/새 자료를 찾아 뒀어요/);
  });
  await t.check('찾아 온 것 고르기: 왜 찾아 왔는지와 해 볼 일이 보임', async () => {
    await toMemos(t);
    for (const f of FOUND) {
      await pick(t, f.title);
      await shown(t, f.title);
      await t.sees('#library >> text=' + f.why);
      await t.sees('#library >> text=' + f.apply);
    }
  });
  await t.check('찾기: 찾아 온 것도 나오고, 누르면 그것이 열림', async () => {
    await t.press(does('search'));
    await t.write('#query', '텐트');
    await t.press(t.page.locator('#matches ' + does('memo-one', { key: 'sug' }), { hasText: FOUND[0].title }));
    await shown(t, FOUND[0].title);
  });
  await t.check('원본 열기: 쓰던 브라우저로 그 자료가 열림', async () => {
    await toMemos(t);
    await pick(t, FOUND[0].title);
    await shown(t, FOUND[0].title);
    await t.outside(() => t.press('#library ' + does('me-url')), /example\.com\/tent/);
  });
  await t.check('담기: 내 메모로 옮겨 감', async () => {
    await toMemos(t);
    await pick(t, FOUND[1].title);
    await shown(t, FOUND[1].title);
    await t.press(does('me-sug', { k: 'keep' }));
    await t.sees(/메모에 담았어요/);
    await t.until(async () => (await memoOf(t, FOUND[1].title))?.url === FOUND[1].url, '메모가 생기지 않았어요');
    await t.sees(t.page.locator(does('memo-one', { key: 'memo' }), { hasText: FOUND[1].title }));
    await t.gone(t.page.locator(does('memo-one', { key: 'sug' }), { hasText: FOUND[1].title }));
  });
  await t.check('관심 없음: 목록에서 빠지고, 되돌리기를 누르면 돌아옴', async () => {
    await toMemos(t);
    await pick(t, FOUND[2].title);
    await shown(t, FOUND[2].title);
    await t.press(does('me-sug', { k: 'hide' }));
    await t.sees(/덜 찾아올게요/);
    await t.gone(rowOf(t, FOUND[2].title));
    await t.until(async () => (await found(t, 'hidden')).includes(FOUND[2].title), '관심 없음으로 남지 않았어요');
    await t.press('#toast ' + does('undo'));
    await shown(t, FOUND[2].title);
    await t.until(async () => (await found(t, 'new')).includes(FOUND[2].title), '되돌려지지 않았어요');
  });
  await t.check('관심 없음을 누르는 사이 앞서 묻던 답이 늦게 와도: 치운 것이 되살아나지 않음', async () => {
    const LIST = '**/suggest';
    await t.page.route(LIST, async r => {
      const old = await r.fetch();
      await t.page.waitForTimeout(900);
      await r.fulfill({ response: old }).catch(() => {});   // 점검이 끝난 뒤에 온 것은 보낼 곳이 없다
    });
    try {
      await toMemos(t);
      await pick(t, FOUND[2].title);
      await t.press(does('me-sug', { k: 'hide' }));
      await t.gone(rowOf(t, FOUND[2].title));
      await t.never(() => t.count(rowOf(t, FOUND[2].title)), '치운 것이 되살아났어요', 3);
    } finally {
      await t.page.unroute(LIST);
    }
    await t.press('#toast ' + does('undo'));
    await shown(t, FOUND[2].title);
  });
  await t.check('보관에서 되돌리기: 관심 없던 것이 찾아 온 것으로 돌아옴', async () => {
    await toMemos(t);
    await pick(t, FOUND[2].title);
    await shown(t, FOUND[2].title);
    await t.press(does('me-sug', { k: 'hide' }));
    await t.gone(rowOf(t, FOUND[2].title));
    await t.press(does('me-old'));
    await pick(t, FOUND[2].title);
    await t.press(does('me-sug', { k: 'unhide' }));
    await t.sees(t.page.locator(does('memo-one', { key: 'sug' }), { hasText: FOUND[2].title }));
    await t.until(async () => (await found(t, 'new')).includes(FOUND[2].title), '되돌려지지 않았어요');
  });
}
