// 끝난 일을 전하는 글: 결론 한 줄, 글 속의 그림, 복사해 쓸 글, 긴 글 이어서 보기. 그림이 딸린 고르기, 프로젝트 대화에서 말로 답하기.
import { does } from '../hand.mjs';
import { BLUE, RED } from '../panel.mjs';
import { copied } from '../settings.mjs';
import { HERE, choose, ended } from './asks.mjs';

export const title = '결과를 전하는 글';

const ROOM = '빵집', RC = '#messages .rc', VIEW = '.vw.on';
const at = name => `작업실/drafts/${name}.png`;
const draw = (name, base64) => ({ write: name, at: at(name), base64 });
const NOTE = ['어서 오세요.', '오늘은 여섯 시까지예요.'];
const LONG = Array.from({ length: 30 }, (_, i) => `${i + 1}번째 손님은 문 앞에서 잠깐 멈췄다가, 갓 구운 빵 냄새에 이끌려 안으로 들어왔어요.`);
const SIGN = `[보고]
간판을 두 가지로 그렸어요. 문 앞에 붙일 글도 적었어요.

![낮 간판 | 햇빛에도 잘 보여요](${at('낮')})
![밤 간판 | 불을 켜면 보여요](${at('밤')})

${NOTE.map(l => '> ' + l).join('\n')}

요약: 간판을 그렸어요.
파일: 없음
보여 줄 것: ${at('낮')} | 낮 간판
보여 줄 것: ${at('밤')} | 밤 간판`;
const PICK = { q: '어느 간판으로 할까요', rec: 0, options: [{ label: '낮 간판', does: '밝아요', pic: at('낮') }, { label: '밤 간판', does: '또렷해요', pic: at('밤') }] };

async function open(t, name) {
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press(`#tree .leaf:has-text("${name}")`);
  await t.same(() => t.text('#messages h1'), name, '그 스레드가 열리지 않아요');
}

export async function run(t) {
  await t.start();
  t.acts([
    { when: /간판 그려/, plan: { title: '간판 그리기' }, do: [draw('낮', RED), draw('밤', BLUE), { end: SIGN }] },
    { when: /손님 적어/, plan: { title: '손님 적기' }, do: [{ end: `[보고]\n손님 서른 명을 적었어요.\n\n${LONG.join('\n\n')}\n\n요약: 손님을 적었어요.\n파일: 없음` }] },
    { when: /간판 골라/, plan: { title: '간판 고르기' }, do: [{ choose: PICK, wait: 60 }, { end: '요약: {told}.\n파일: 없음' }] },
  ]);
  await t.post('/projects', { name: ROOM });
  await t.give('간판 그려 줘', { room: ROOM });
  await t.give('손님 적어 줘', { room: ROOM });
  await words(t);
  await picking(t);
}

async function words(t) {
  await t.check('결과의 글: 첫 문장이 결론으로 크게 보이고, 그림 둘이 저마다의 이름과 설명으로 글 속에 놓임', async () => {
    await open(t, '간판 그리기');
    await t.same(() => t.text(RC + ' .rc-lead'), '간판을 두 가지로 그렸어요', '결론이 달라요');
    await t.sees(RC + ' .rc-body >> text=문 앞에 붙일 글도 적었어요');
    for (const [name, say] of [['낮 간판', '햇빛에도 잘 보여요'], ['밤 간판', '불을 켜면 보여요']]) await t.sees(`${RC} .rt-pics .rt-it:has-text("${name}") >> text=${say}`);
    await t.until(() => t.page.locator(RC + ' .rt-pics img').evaluateAll(l => l.length === 2 && l.every(i => i.naturalWidth === 39)), '그림이 그려지지 않아요');
    if (/[>|]|\[보고\]|drafts/.test(await t.text(RC))) throw Error('기호나 파일 자리가 보여요');
  });
  await t.check('글 속의 그림: 누르면 크게 보이고 Esc 로 닫힘', async () => {
    await t.press(RC + ' .rt-it:has-text("밤 간판")');
    await t.until(() => t.page.locator(VIEW + ' img').evaluateAll(l => l.some(i => i.naturalWidth === 39)), '크게 보이지 않아요');
    await t.keys('Escape');
    await t.gone(VIEW + ' img');
  });
  await t.check('그대로 쓸 글: 복사를 누르면 그 글만 복사되고, 복사했다고 알려 줌', async () => {
    await t.press(RC + ' .rt-copy');
    await t.sees(RC + ' .rt-copy:text-is("복사됨")');
    await t.same(async () => (await copied(t)).trim().split(/\r?\n/).join('/'), NOTE.join('/'), '복사한 글이 달라요');
  });
  await t.check('긴 결과: 앞부분만 보이고, 이어서 보기를 누르면 끝까지 펴짐', async () => {
    const last = `${RC} >> text=30번째 손님`;
    await open(t, '손님 적기');
    await t.sees(RC + ' >> text=1번째 손님');
    if (await t.count(last)) throw Error('처음부터 모두 보여요');
    await t.press(RC + ' [data-rc=all]');
    await t.sees(last);
    await t.gone(RC + ' [data-rc=all]');
  });
}

async function picking(t) {
  let id;
  await t.check('그림이 딸린 고르기: 보기마다 그림이 있고, 크게 보기로 그 그림이 커지며 고른 것은 그대로임', async () => {
    id = (await t.give('간판 골라 줘', { room: ROOM, want: 'me' })).id;
    await open(t, '간판 고르기');
    await t.until(() => t.page.locator(HERE + ' .tc-opt img').evaluateAll(l => l.length === 2 && l.every(i => i.naturalWidth === 39)), '보기의 그림이 보이지 않아요');
    // 이 질문은 추천이 있는 일반 고르기다. 시안의 미선택 상태는 compare.mjs에서 따로 확인한다.
    await t.sees(HERE + ' [aria-checked=true]:has-text("낮 간판")');
    await t.press(HERE + ' [aria-label="밤 간판 크게 보기"]');
    await t.sees(VIEW + ' img');
    await t.keys('Escape');
    await t.gone(VIEW + ' img');
    await t.sees(HERE + ' [aria-checked=true]:has-text("낮 간판")');
  });
  await t.check('프로젝트 대화의 고르기: 다르게 말하기를 누르면 쓰는 칸으로 가고, 거기서 다른 보기로 정하면 AI 에게 감', async () => {
    await t.press('#tree ' + does('project', { p: ROOM }));
    await t.press(HERE + ' [data-tc=say]');
    await t.same(() => t.find('#entry').first().evaluate(el => el.getRootNode().activeElement === el), true, '쓰는 칸으로 가지 않아요');
    await t.sees('#attached >> text=간판 고르기에 답장');
    await t.press('#attached ' + does('answer-off'));
    await choose(t, HERE, '밤 간판');
    await ended(t, id, '고르신 대로 할게요: 밤 간판');
  });
}
