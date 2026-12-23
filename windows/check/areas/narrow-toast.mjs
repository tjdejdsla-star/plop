// 좁은 창의 알림 줄에 달린 단추: 대화로 바꾸기, 일로 맡기기, 아이폰 잇기, 결과 보기.
import { goTab, SMALL } from '../narrow.mjs';

export const title = '좁은 창: 알림 줄의 단추';
export const size = SMALL;

const BOX = '#ta', LINE = '#toast.on';
const said = (t, words) => t.until(async () => (await t.state()).talk.some(m => m.role !== 'me' && m.text?.includes(words)), `답이 오지 않아요: ${words}`, 30);
const ask = async (t, text) => {
  await goTab(t, 'plop');
  await t.write(BOX, text);
  await t.keys('Enter');
};
const press = async (t, name, seconds = 20) => {
  await t.sees(`${LINE} button:text-is("${name}")`, seconds);
  await t.press(`${LINE} button:text-is("${name}")`);
};

const MILK = { when: /우유/, plan: { title: '우유 값 알아보기' }, do: [{ wait: 20 }, { end: '요약: 우유는 삼천 원이에요.\n파일: 없음' }] };
const BREAD = { when: /빵집/, plan: { title: '빵집 찾아보기' }, do: [{ wait: 12 }, { end: '요약: 가까운 빵집은 둘이에요.\n파일: 없음' }] };
const TIME = { when: /몇 시/, talk: '낮 세 시쯤이에요.', plan: { title: '알맞은 때 알아보기' }, do: [{ wait: 2 }, { end: '요약: 세 시가 가장 한가해요.\n파일: 없음' }] };

export async function run(t) {
  await t.start();
  await t.check('대화로 바꾸기: 맡겨진 일을 거두고 말로 답함', async () => {
    t.acts([MILK]);
    await ask(t, '우유 값 알아봐 줘');
    await t.sees(`${LINE} button:text-is("대화로 바꾸기")`, 30);
    t.acts([{ ...MILK, talk: '한 병에 삼천 원쯤이에요.' }]);
    await press(t, '대화로 바꾸기');
    await said(t, '삼천 원쯤이에요');
    await t.until(async () => !(await t.threads()).some(l => l.phase === 'run'), '바꿨는데 일이 아직 돌아요', 15);
  });
  await t.check('일로 맡기기: 답만 하던 말이 스레드가 되어 끝까지 함', async () => {
    t.acts([TIME]);
    await ask(t, '몇 시에 가면 좋을까?');
    await press(t, '일로 맡기기');
    await t.until(async () => (await t.threads()).some(l => l.title === '알맞은 때 알아보기' && l.phase === 'new'), '일이 생기지 않아요', 40);
  });
  await t.check('첫 일이 끝난 뒤 한 번 나오는 아이폰 잇기: 누르면 폰을 잇는 창이 열림', async () => {
    await press(t, '잇기');
    await t.sees(/iPhone|아이폰/);
    await t.keys('Escape');
  });
  await t.check('결과 보기: 끝났다는 알림에서 누르면 그 결과가 열림', async () => {
    t.acts([BREAD]);
    await ask(t, '빵집 찾아 줘');
    await press(t, '결과 보기', 40);
    await t.sees(/가까운 빵집은 둘이에요/);
  }, { seconds: 90 });
}
