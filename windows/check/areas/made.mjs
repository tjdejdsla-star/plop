// 만든 것: 비었을 때, 목록, 종류로 거르기, 하나 열어 보고 이어서 부탁하기.
import { does } from '../hand.mjs';

export const title = '만든 것';

const DOT = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
const DOCS = ['월요일 메모', '화요일 메모', '수요일 메모', '목요일 메모', '금요일 메모', '토요일 메모', '일요일 메모'];
const ITEM = '#tool-list ' + does('made-one');
const kind = k => '#tool-list ' + does('kind', { k });
const end = { end: '요약: 만들었어요.\n파일: {file}' };

export async function run(t) {
  await t.start();
  await t.check('아직 없을 때: 없다고 하고, 맡기러 가기를 누르면 적는 칸으로 감', async () => {
    await t.press('#rail ' + does('made'));
    await t.sees(/아직 만든 것이 없어요/);
    await t.press('#library >> text=맡기러 가기');
    await t.same(() => t.page.evaluate(() => { let a = document.activeElement; while (a?.shadowRoot?.activeElement) a = a.shadowRoot.activeElement; return a?.id; }), 'entry', '적는 칸으로 가지 않아요');
  });
  await t.check('만든 문서가 목록에 나오고, 누르면 옆에 내용이 보임', async () => {
    t.acts([
      ...DOCS.map(name => ({ when: name, plan: { title: name }, do: [{ write: name.replace(' ', '-') + '.md', text: `# ${name}\n\n${name}의 첫 줄이에요.\n` }, end] })),
      { when: '점 그림', plan: { title: '점 그림' }, do: [{ write: '점.png', base64: DOT }, end] },
      { when: '시계 화면', plan: { title: '시계 화면' }, do: [{ write: '시계.html', text: '<!doctype html><title>시계</title><h1>지금 몇 시</h1>' }, end] },
    ]);
    await t.give(DOCS[0] + ' 써 줘');
    await t.press('#rail ' + does('made'));
    await t.press(ITEM + ` >> text=${DOCS[0]}`);
    await t.sees(t.page.frameLocator('#output iframe').getByText(DOCS[0] + '의 첫 줄이에요.'));
  });
  await t.check('여덟 개를 넘으면: 종류 단추가 나오고, 누르면 그 종류만 보임', async () => {
    for (const name of [...DOCS.slice(1), '점 그림', '시계 화면']) await t.post('/capture', { text: name + ' 만들어 줘', from: 'windows' });
    await t.until(async () => (await t.threads()).filter(row => ['new', 'done'].includes(row.phase)).length === 9, '맡긴 것이 모두 끝나지 않아요', 90);
    await t.same(() => t.count(ITEM), 9, '만든 것의 수가 달라요');
    for (const [k, n] of [['img', 1], ['app', 1], ['doc', 7], ['', 9]]) {
      await t.press(kind(k));
      await t.same(() => t.attr(kind(k), 'aria-pressed'), 'true', '고른 종류에 표시가 없어요');
      await t.same(() => t.count(ITEM), n, `종류 ${k || '모두'} 의 수가 달라요`);
    }
  }, { seconds: 100 });
  const TALK = t.page.locator('#messages').getByText('점 그림');
  await t.check('이어서 부탁하기: 창이 좁으면 그 대화로 감', async () => {
    await t.press(ITEM + ' >> text=점 그림');
    await t.press(does('made-talk'));
    await t.sees(TALK);
    await t.sees('#rail [data-do=main][aria-current=page]');
  });
  await t.check('이어서 부탁하기: 창이 넓으면 대화가 곁에 열리고, 대화 닫기로 닫힘', async () => {
    await t.size(1440, 900);
    await t.press('#rail ' + does('made'));
    await t.press(ITEM + ' >> text=점 그림');
    await t.button('이어서 부탁하기');
    await t.sees(TALK);
    await t.button('대화 닫기');
    await t.gone(TALK);
  });
}
