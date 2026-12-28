// 좁은 창: 내 차례. 허용과 고르는 카드, 스레드 밖에서 온 확인에 답하고 AI 가 받은 답까지 본다.
import { act, goTab, out, PANE, SMALL } from '../narrow.mjs';
import { nap } from '../hand.mjs';
import { answer, card, choose } from './asks.mjs';

export const title = '좁은 창: 내 차례';
export const size = SMALL;
const INBOX = `${PANE} .pg.inbox`, CARD = INBOX + ' .tc', TALK = `${PANE} .th-pg`;
const end = said => `다 했어요.\n\n요약: ${said}.\n파일: 없음`;

export async function run(t) {
  await t.start();
  t.acts([
    { when: /설치/, plan: { title: '사진 도구 설치하기' }, do: [{ ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이는 도구를 깔려고' }, { end: end('도구를 깔았어요'), refused: end('허락이 없어 깔지 않았어요') }] },
    { when: /표지/, plan: { title: '표지 만들기' }, do: [{ choose: { q: '표지를 어떤 색으로 할까요?', options: [{ label: '파랑' }, { label: '초록' }], rec: 0 } }, { end: end('표지를 만들었어요') }] },
  ]);
  await opening(t);
  await allowing(t);
  await choosing(t);
  await outside(t);
}

const inbox = async t => { await goTab(t, 'plop'); await t.press(`${PANE} ${act('page', 'inbox')}`); await t.sees(INBOX); };
const said = async (t, id) => (await t.threads()).find(l => l.id === id).sub;

async function opening(t) {
  await t.check('첫 화면의 노란 내 차례: 누르면 내 차례가 열리고 ‹ 로 돌아옴', async () => {
    await t.give('사진 정리 도구 설치해 줘', { want: 'me' });
    await inbox(t);
    await t.sees(`${INBOX} >> text=사진 도구 설치하기`);
    await t.press(act('tabback'));
    await t.gone(INBOX);
    await t.sees('#ta');
  });
  await t.check('내 차례가 하나도 없으면: 지금 내 차례인 일이 없다고 알림', async () => {
    const line = (await t.threads()).find(l => l.phase === 'me');
    await inbox(t);
    await t.post('/ask/' + line.need.ref.split(':')[1], { allow: false });
    await t.sees(/지금 내 차례인 일이 없어요/);
    await t.phase(line.id, 'new');
  });
}

async function allowing(t) {
  const pressed = name => () => t.press(`${CARD} ${answer(name)}`);
  for (const [how, press, want] of [['허용', pressed('허용'), '도구를 깔았어요'], ['거절', pressed('거절'), '깔지 않았어요'], ['Enter 글쇠', () => t.keys('Enter'), '도구를 깔았어요']]) {
    await t.check(`내 차례의 카드 › ${how}: AI 가 그 답을 받아 일을 마치고 내 차례에서 빠짐`, async () => {
      const line = await t.give('사진 정리 도구 설치해 줘', { want: 'me' });
      await inbox(t);
      await t.sees(CARD);
      // 직전 카드의 거절 뒤 600ms 동안은 연달아 답하지 못하게 글쇠를 막는다.
      if (how === 'Enter 글쇠') await nap(650);
      await press();
      await t.phase(line.id, 'new');
      const got = await said(t, line.id);
      if (!got.includes(want)) throw Error(`AI 가 다른 답을 받았어요: ${got}`);
      await t.gone(CARD + ':not(.tc-held)');
    });
  }
  await t.check('카드의 스레드 이름: 누르면 그 대화가 열리고 거기서도 답할 수 있음', async () => {
    const line = await t.give('사진 정리 도구 설치해 줘', { want: 'me' });
    await inbox(t);
    await t.press(`${CARD} ${card('open')}`);
    await t.press(`${TALK} ${answer('거절')}`);
    await t.phase(line.id, 'new');
    await t.gone(TALK + ' .tc-acts');
    await t.press(`${PANE} ${act('back')}`);
    await t.gone(CARD + ':not(.tc-held)');
  });
}

async function choosing(t) {
  for (const name of ['파랑', '초록']) {
    await t.check(`고르는 카드 › ${name}: AI 가 그 답대로 이어 함`, async () => {
      const line = await t.give('표지 하나 만들어 줘', { want: 'me' });
      await inbox(t);
      await choose(t, CARD, name);
      await t.phase(line.id, 'new');
      const { items } = await t.get('/threads/' + line.id);
      if (!JSON.stringify(items).includes(name)) throw Error('고른 것이 대화에 남지 않았어요');
    });
  }
}

/// 이어 둔 다른 AI 처럼, 맡긴 일이 아닌 곳에서 온 확인.
const knock = (t, name) => t.post('/internal/asks', { tool_name: 'Bash', tool_input: { command: `winget install --id ${name}`, description: `${name} 를 깔려고` } });
const status = async (t, ask) => (await t.get('/internal/asks/' + ask.id)).status;

async function outside(t) {
  for (const [name, want] of [['거절', 'denied'], ['허용', 'allowed']]) {
    await t.check(`스레드 밖에서 온 확인 › ${name}: 물은 쪽에 그 답이 가고 내 차례에서 빠짐`, async () => {
      const ask = await knock(t, 'Git');
      await inbox(t);
      await t.press(`${CARD} ${answer(name)}`);
      await t.until(async () => await status(t, ask) === want, '물은 쪽에 답이 가지 않았어요');
      await t.gone(CARD + ':not(.tc-held)');
    });
  }
  await t.check('보고 있는 확인에 다른 데서 먼저 답하면: 카드가 걷힘', async () => {
    const ask = await knock(t, 'Git');
    await inbox(t);
    await t.sees(CARD);
    await t.post('/ask/' + ask.id, { allow: false });
    await t.gone(CARD + ':not(.tc-held)');
  });
  await t.check('거절을 길게 누르면: 까닭 적는 칸이 나오고, 적어 보내면 까닭이 전해짐', async () => {
    const ask = await knock(t, 'Git'), why = CARD + ' .tc-write input';
    await inbox(t);
    await t.find(`${CARD} ${answer('거절')}`).first().hover();
    await t.page.mouse.down();
    await t.sees(why);
    await t.page.mouse.up();
    if (await status(t, ask) !== 'pending') throw Error('까닭을 적기 전에 답이 갔어요');
    await t.write(why, '지금은 깔지 마');
    await t.keys('Enter');
    await t.until(async () => await status(t, ask) === 'denied', '거절이 가지 않았어요');
    const got = JSON.stringify(await t.get('/internal/asks/' + ask.id));
    if (!got.includes('지금은 깔지 마')) throw Error(`까닭이 가지 않았어요: ${got}`);
  });
  await t.check('확인이 둘일 때 › 모두 이번만: 두 곳 모두에 답이 가고 내 차례에서 빠짐', async () => {
    const asks = [await knock(t, 'Git'), await knock(t, 'Node')];
    await inbox(t);
    await t.press(`${INBOX} ${card('all')}`);
    for (const ask of asks) await t.until(async () => await status(t, ask) === 'allowed', '답이 가지 않은 것이 있어요');
    await t.gone(CARD + ':not(.tc-held)');
  });
  await out(t);
}
