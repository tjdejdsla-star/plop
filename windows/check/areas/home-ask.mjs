// 홈에서 답하기: 허용 카드, 고르는 카드, 스레드 밖에서 온 확인. AI 가 받은 답까지 본다.
import { does } from '../hand.mjs';
import { hour, sunday } from '../plop.mjs';
import { BADGE, HERE, HOME as CARD, answer, card, choose } from './asks.mjs';

export const title = '홈에서 답하기';
const DONE = '도구를 깔았어요', REFUSED = '허락이 없어 깔지 않았어요';
const end = said => `다 했어요.\n\n요약: ${said}.\n파일: 없음`;

export async function run(t) {
  await t.start();
  t.acts([
    { when: /설치/, plan: { title: '사진 도구 설치하기' }, do: [{ ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이는 도구를 깔려고' }, { end: end(DONE), refused: end(REFUSED) }] },
    { when: /표지/, plan: { title: '표지 만들기' }, do: [{ choose: { q: '표지를 어떤 색으로 할까요?', options: [{ label: '파랑' }, { label: '초록' }], rec: 0 } }, { end: end('표지를 만들었어요') }] },
  ]);
  await allow(t);
  await choosing(t);
  await outside(t);
}

/// 홈으로 가서 카드가 뜰 때까지 기다린다.
async function atHome(t, what = CARD) {
  await t.press('#rail ' + does('home'));
  await t.sees(what);
}

const summary = async (t, id) => (await t.threads()).find(l => l.id === id).sub;

async function allow(t) {
  for (const [name, said] of [['허용', DONE], ['거절', REFUSED]]) {
    await t.check(`허용 카드 › ${name}: AI 가 그 답을 받아 일을 마치고, 카드가 홈에서 사라짐`, async () => {
      const line = await t.give('사진 정리 도구 설치해 줘', { want: 'me' });
      await atHome(t);
      await t.press(`${CARD} ${answer(name)}`);
      await t.phase(line.id, 'new');
      const got = await summary(t, line.id);
      if (!got.includes(said)) throw Error(`AI 가 다른 답을 받았어요: ${got}`);
      await t.gone(CARD + ':not(.tc-held)');
    });
  }
  await t.check('작업 목록보다 허용 카드가 먼저 오면 본문을 한 번 눌러도 그 스레드가 열림', async () => {
    await t.press('#rail ' + does('home'));
    await t.gone(CARD + ':not(.tc-held)');
    const path = /\/desktop(?:\?|$)/;
    const snapshot = await t.get('/desktop');
    const delay = r => r.fulfill({ json: snapshot });
    await t.page.route(path, delay);
    let line;
    try {
      line = await t.give('사진 정리 도구 설치해 줘', { want: 'me' });
      await t.press(`#side-body .tc[data-ref="${line.need.ref}"] h4`);
      await t.page.waitForTimeout(110);
    } finally {
      await t.page.unroute(path, delay);
    }
    await t.sees(`#decision .tc[data-ref="${line.need.ref}"]`);
    await t.same(() => t.text('#messages h1'), line.title, '다른 대화가 열렸어요');
    await t.post('/ask/' + line.need.ref.split(':')[1], { allow: false });
    await t.gone(HERE + ':not(.tc-held)');
  });
  await t.check('허용 카드의 스레드 이름: 그 스레드가 열리고 거기서도 물음이 보임', async () => {
    const line = await t.give('사진 정리 도구 다시 설치해 줘', { want: 'me' });
    await atHome(t);
    await t.press(`${CARD} ${card('open')}`);
    await t.same(() => t.text('#messages h1'), line.title, '다른 스레드가 열렸어요');
    await t.sees(HERE);
    await t.post('/ask/' + line.need.ref.split(':')[1], { allow: false });
    await t.gone(HERE + ':not(.tc-held)');
  });
}

async function choosing(t) {
  for (const name of ['파랑', '초록']) {
    await t.check(`고르는 카드 › ${name}: 홈에서 바로 고르면 AI 가 그 답대로 이어 하고, 카드가 사라짐`, async () => {
      const line = await t.give('표지 하나 만들어 줘', { want: 'me' });
      await atHome(t);
      await choose(t, CARD, name);
      await t.sees('#side-body .tc-held');
      await t.gone(CARD + ':not(.tc-held)');
      await t.phase(line.id, 'new');
      const { items } = await t.get('/threads/' + line.id);
      if (!JSON.stringify(items).includes(name)) throw Error('고른 것이 대화에 남지 않았어요');
    });
  }
  await t.check('고르는 카드 › 내일 아침에 다시 보기: 카드가 걷히고, 바꾸기 › 미루기 취소로 돌아옴', async () => {
    const line = await t.give('표지 하나 더 만들어 줘', { want: 'me' });
    await atHome(t);
    await t.press(`${CARD} ${card('later')}`);
    await t.gone(CARD + ':not(.tc-held)');
    const other = async to => { await t.press('#side-body button:has-text("바꾸기")'); await t.press(t.page.getByText(to, { exact: true })); };
    const monday = !sunday(), evening = hour() < 19;
    if (monday) {   // 일요일에는 내일 아침과 같아 나오지 않는다
      await other('다음 주 월요일');
      await t.sees('#side-body >> text=/(월요일|다음 주|모레) .*다시/');   // 토요일에는 모레라고 한다
    }
    if (evening) {   // 저녁이 지나면 나오지 않는다
      await other('오늘 저녁');
      await t.sees('#side-body >> text=/오늘 .*다시/');
    }
    // 일요일 저녁에는 처음 고른 내일 아침 외에 다른 때가 없다. 같은 때는 바꾸기 목록에 없다.
    if (monday || evening) await other('내일 아침');
    await t.sees('#side-body >> text=/내일 .*다시/');
    await other('미루기 취소');
    await t.sees(CARD + ':not(.tc-held)');
    await choose(t, CARD, '파랑');
    await t.phase(line.id, 'new');
    await t.gone(CARD + ':not(.tc-held)');
  });
}

/// 이어 둔 다른 AI 처럼, 맡긴 일이 아닌 곳에서 온 확인.
async function outside(t) {
  for (const [label, host, entry] of [['홈', '#side-body', 'home'], ['내 차례 목록', '#tool-list', 'inbox']]) {
    await t.check(label + '에서 보이는 카드보다 요청이 많을 때: 나머지 수를 눌러 다시 읽기', async () => {
      const LIST = /\/desktop(\?|$)/, more = host + ' ' + does('reload');
      // 새로 고칠 때 직전 요청은 취소된다. 앞서 받은 자료를 바로 돌려줘야 취소된 요청에 또 답하지 않는다.
      const data = await t.get('/desktop');
      await t.page.route(LIST, r => r.fulfill({ json: { ...data, turnCount: (data.turnCount || 0) + 2 } }));
      try {
        await t.reload();
        await t.press('#rail ' + does(entry));
        await t.sees(more);
        await t.same(() => t.text(more), '다른 요청 2개 불러오기', '남은 수가 달라요');
      } finally {
        await t.page.unroute(LIST);
      }
      await t.press(more);
      await t.gone(more);
    });
  }
  await t.check('스레드 밖에서 온 확인: 홈에 카드가 생기고, 답하면 묻던 곳에 가고 사라짐', async () => {
    const ask = await t.post('/internal/asks', { tool_name: 'Bash', tool_input: { command: 'winget install --id Git.Git', description: '깃을 깔려고' } });
    await atHome(t);
    await t.sees(CARD + ' >> text=/Git\\.Git/');
    await t.press(`${CARD} ${answer('허용')}`);
    await t.until(async () => (await t.get('/internal/asks/' + ask.id)).status === 'allowed', '허용했는데 아직 기다리고 있어요');
    await t.gone(CARD + ':not(.tc-held)');
    await t.gone(BADGE);
  });
}
