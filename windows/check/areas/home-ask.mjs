// 홈에서 답하기: 허용 카드, 고르는 카드, 스레드 밖에서 온 확인. AI 가 받은 답까지 본다.
import { does } from '../hand.mjs';

export const title = '홈에서 답하기';
const CARD = '#side-body .ask', DONE = '도구를 깔았어요', REFUSED = '허락이 없어 깔지 않았어요';
const end = said => `다 했어요.\n\n요약: ${said}.\n파일: 없음`;

export async function run(t) {
  await t.start();
  t.acts([
    { when: /설치/, plan: { title: '사진 도구 설치하기' }, do: [{ ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이는 도구를 깔려고' }, { end: end(DONE), refused: end(REFUSED) }] },
    { when: /표지/, plan: { title: '표지 만들기' }, do: [{ choose: { q: '표지를 어떤 색으로 할까요?', options: [{ label: '파랑' }, { label: '초록' }], rec: 0 } }, { end: end('표지를 만들었어요') }] },
  ]);
  await allow(t);
  await choose(t);
  await outside(t);
}

/// 홈으로 가서 카드가 뜰 때까지 기다린다.
async function atHome(t, what = CARD) {
  await t.press('#rail ' + does('home'));
  await t.sees(what);
}

const summary = async (t, id) => (await t.threads()).find(l => l.id === id).sub;

async function allow(t) {
  for (const [name, answer, said] of [['허용', /^이번만 허용/, DONE], ['거절', /^거절/, REFUSED]]) {
    await t.check(`허용 카드 › 확인하기 › ${name}: AI 가 그 답을 받아 일을 마치고, 카드가 홈에서 사라짐`, async () => {
      const line = await t.give('사진 정리 도구 설치해 줘', { want: 'me' });
      await atHome(t);
      await t.press(`${CARD} ${does('decision-details')}`);
      await t.button(answer);
      await t.phase(line.id, 'new');
      const got = await summary(t, line.id);
      if (!got.includes(said)) throw Error(`AI 가 다른 답을 받았어요: ${got}`);
      await t.press(does('aux-close'));
      await t.press('#rail ' + does('home'));
      await t.gone(CARD);
    });
  }
  await t.check('허용 카드의 스레드 이름: 그 스레드가 열리고 거기서도 물음이 보임', async () => {
    const line = await t.give('사진 정리 도구 다시 설치해 줘', { want: 'me' });
    await atHome(t);
    await t.press(`${CARD} ${does('thread', { id: line.id })}`);
    await t.same(() => t.text('#messages h1'), line.title, '다른 스레드가 열렸어요');
    await t.sees('#decision .question');
    await t.post('/ask/' + line.need.ref.split(':')[1], { allow: false });
    await t.gone('#decision .question');
  });
}

async function choose(t) {
  for (const [i, name] of ['파랑', '초록'].entries()) {
    await t.check(`고르는 카드 › ${name}: 홈에서 바로 고르면 AI 가 그 답대로 이어 하고, 카드가 사라짐`, async () => {
      const line = await t.give('표지 하나 만들어 줘', { want: 'me' });
      await atHome(t);
      await t.press(`${CARD} ${does('decide', { i })}`);
      await t.sees('#toast >> text=답을 보냈어요');
      await t.gone(CARD);
      await t.phase(line.id, 'new');
      const { items } = await t.get('/threads/' + line.id);
      if (!JSON.stringify(items).includes(name)) throw Error('고른 것이 대화에 남지 않았어요');
    });
  }
}

/// 이어 둔 다른 AI 처럼, 맡긴 일이 아닌 곳에서 온 확인.
async function outside(t) {
  await t.check('왼쪽 메뉴의 수가 보이는 줄보다 많을 때: 나머지를 여는 줄이 나오고, 누르면 내 차례가 열림', async () => {
    const LIST = /\/desktop(\?|$)/;
    await t.page.route(LIST, async r => { const got = await r.fetch(), data = await got.json(); await r.fulfill({ response: got, json: { ...data, turnCount: (data.turnCount || 0) + 2 } }); });
    try {
      await t.reload();
      await t.press('#side-body ' + does('other', { k: 'all' }));
      await t.sees('#aux-bar >> text=내 차례');
    } finally {
      await t.page.unroute(LIST);
      await t.reload();
    }
  });
  await t.check('스레드 밖에서 온 확인: 홈에 줄이 생기고, 누르면 내 차례에서 답할 수 있고, 답하면 사라짐', async () => {
    const ask = await t.post('/internal/asks', { tool_name: 'Bash', tool_input: { command: 'winget install --id Git.Git', description: '깃을 깔려고' } });
    await atHome(t, '#side-body ' + does('other', { k: 'ask' }));
    await t.press('#side-body ' + does('other', { k: 'ask', id: ask.id }));
    await t.sees(/깃을 깔려고/);
    await t.button(/^이번만/);
    await t.until(async () => (await t.get('/internal/asks/' + ask.id)).status === 'allowed', '허용했는데 아직 기다리고 있어요');
    await t.press('#rail ' + does('home'));
    await t.gone('#side-body ' + does('other'));
  });
}
