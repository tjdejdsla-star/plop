// 사진 크게 보기: 창을 가득 채우고, 같은 결과의 그림을 옆으로 넘기고, 고친 화면의 앞뒤를 한 화면에서 견준다.
import { readFileSync } from 'node:fs';
import { does } from '../hand.mjs';
import { BLUE, RED } from '../panel.mjs';

export const title = '사진 크게 보기';

const VIEW = '.vw.on', HAND = VIEW + ' .pv-hand', ROOM = '가게 앱';
const at = name => t => t.same(() => t.text(VIEW + ' .vw-ct'), name, '몇 번째인지가 달라요');
const look = name => `${VIEW} .pv-seg button:text-is("${name}")`;

/// 지금 그려진 그림이 앞(빨강)인지 뒤(파랑)인지. 넘어오는 동안 겹친 것은 세지 않는다.
const seen = t => t.page.locator(VIEW + ' .vw-b > :not(.pv-ghost) img').evaluateAll(all => Promise.all(all.filter(i => i.offsetWidth && i.naturalWidth).map(async i => {
  const c = document.createElement('canvas').getContext('2d');
  c.drawImage(i, 0, 0, 1, 1);
  const [r, , b] = c.getImageData(0, 0, 1, 1).data;
  return r > b ? '전' : '후';
})).then(l => l.join()));

export async function run(t) {
  await t.start();
  t.acts([{ when: /화면 고쳐/, plan: { title: '화면 고치기' }, do: [
    ...['목록', '설정'].flatMap(name => [{ write: `전-${name}.png`, base64: RED }, { write: `후-${name}.png`, base64: BLUE }]),
    { end: '요약: 두 화면을 고쳤어요.\n파일: 없음' }] }]);
  await t.post('/projects', { name: ROOM });
  const line = await t.give('화면 고쳐 줘', { room: ROOM });
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press('#tree ' + does('thread', { id: line.id }));
  await selection(t);
  await whole(t);
  await pages(t);
  await compare(t);
}

const open = t => t.press('#messages .rc .rt-it');

async function selection(t) {
  await t.check('여러 쌍은 제목으로 고르고, 한 쌍만 열리고, 확대해도 선택한 쌍으로 시작함', async () => {
    const gallery = '#messages .rc .rt-gallery';
    const count = gallery + ' .rt-count', title = gallery + ' .rt-pairname';
    await t.same(() => t.text(count), '1 / 2', '첫 비교가 달라요');
    await t.same(() => t.count(gallery + ' .rt-it'), 2, '한 쌍만 보여야 해요');
    const first = await t.text(title);
    await t.press(gallery + ' [aria-label="다음 비교"]');
    await t.same(() => t.text(count), '2 / 2', '다음 비교가 아니에요');
    if (first === await t.text(title)) throw Error('제목이 바뀌지 않았어요');
    await open(t);
    await at('2 / 2')(t);
    await t.keys('Escape');
    await t.gone(VIEW);
    await t.press(gallery + ' [aria-label="이전 비교"]');
    await t.same(() => t.text(title), first, '이전 비교로 가지 않아요');
    await t.press(gallery + ' [aria-label="다음 비교"]');
    await t.same(() => t.text(count), '2 / 2', '다시 앞으로 가지 않아요');
    await t.press(title);
    await t.press(gallery + ' .rt-pairlist .rt-action');
    await t.same(() => t.text(title), first, '고른 제목으로 돌아오지 않았어요');
    await t.same(() => t.text(count), '1 / 2', '첫 비교로 돌아오지 않았어요');
    // 시스템 공유 창 대신 이 시험의 파일만 받아서 앞뒤가 뒤바뀌지 않았는지 본다.
    await t.page.evaluate(() => {
      Object.defineProperties(navigator, {
        canShare: { configurable: true, value: data => data.files?.length === 1 },
        share: { configurable: true, value: async ({ files }) => {
          const bytes = new Uint8Array(await files[0].arrayBuffer());
          window.testSharedPhoto = btoa(String.fromCharCode(...bytes));
        } },
      });
    });
    const menu = gallery + ' .rt-actions[open]';
    for (const [index, data] of [RED, BLUE].entries()) {
      await t.press(gallery + ' button[aria-label="저장 및 공유"]');
      await t.press(menu + ' button:has-text("저장")');
      await t.same(() => t.count(menu + ' button'), 2, '두 사진을 따로 고를 수 없어요');
      const file = await t.download(() => t.press(menu + ' button', { nth: index }));
      if (readFileSync(file).toString('base64') !== data) throw Error('고른 사진과 저장한 사진이 달라요');
      await t.gone(menu);
    }
    await t.press(gallery + ' button[aria-label="저장 및 공유"]');
    await t.press(menu + ' button:has-text("공유")');
    await t.press(menu + ' button', { nth: 1 });
    await t.same(() => t.page.evaluate(() => window.testSharedPhoto), BLUE, '공유할 사진이 달라요');
    await t.gone(menu);
  });
}

async function whole(t) {
  await t.check('결과의 그림을 누르면: 옆 칸이 아니라 창을 가득 채우고, 닫기를 누르면 보던 자리로 돌아옴', async () => {
    await open(t);
    await at('1 / 2')(t);
    const { width, height } = await t.find(VIEW).first().boundingBox(), page = await t.page.evaluate(() => [innerWidth, innerHeight]);
    if (width < page[0] - 1 || height < page[1] - 1) throw Error(`창은 ${page}인데 그림은 ${[width, height]}예요`);
    await t.press(VIEW + ' button:text-is("닫기")');
    await t.gone(VIEW);
    await t.sees('#messages .rc');
  });
}

async function pages(t) {
  await t.check('옆으로 넘기기: 양옆의 단추와 화살표 글쇠로 넘어가고, 처음과 끝에서는 더 가지 않음', async () => {
    await open(t);
    await t.gone(VIEW + ' [aria-label="앞의 것"]');
    await t.press(VIEW + ' [aria-label="다음 것"]');
    await at('2 / 2')(t);
    await t.gone(VIEW + ' [aria-label="다음 것"]');
    await t.press(VIEW + ' [aria-label="앞의 것"]');
    await at('1 / 2')(t);
    await t.keys('ArrowRight');
    await at('2 / 2')(t);
    await t.keys('ArrowRight', 'ArrowLeft');
    await at('1 / 2')(t);
    await t.keys('Escape');
    await t.gone(VIEW);
  });
}

async function compare(t) {
  const reads = want => t.same(() => seen(t), want, '보이는 그림이 달라요');
  await t.check('전후 견주기: 겹쳐 보기, 나란히, 전, 후를 고르면 그대로 보이고, 나란히에서 하나를 누르면 그것만 커짐', async () => {
    await open(t);
    await reads('후,전');
    await t.press(look('나란히'));
    await reads('전,후');
    await t.press(look('전'));
    await reads('전');
    await t.press(look('후'));
    await reads('후');
    for (const side of ['전', '후']) {
      await t.press(look('나란히'));
      await t.press(`${VIEW} [aria-label="${side} 크게 보기"]`);
      await reads(side);
    }
    await t.press(look('겹쳐 보기'));
  });
  await t.check('겹쳐 보기의 손잡이: 끌거나 화살표 글쇠를 누르면 전과 후의 경계가 움직이고, 다음 그림으로 넘어가지 않음', async () => {
    const value = async () => Number(await t.find(HAND).first().getAttribute('aria-valuenow'));
    await t.same(value, 50, '가운데에서 시작하지 않아요');
    await t.drag(HAND, [-60, 0]);
    const left = await value();
    if (left >= 50) throw Error(`끌어도 움직이지 않아요: ${left}`);
    await t.find(HAND).first().focus();
    await t.keys('ArrowRight');
    await t.same(value, left + 5, '화살표로 움직이지 않아요');
    await at('1 / 2')(t);
    await t.keys('Escape');
    await t.gone(VIEW);
  });
}
