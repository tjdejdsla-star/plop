// 허용 묻기: 글이 알아들을 만한지, 답이 AI 에게 가는지, 기억한 것을 다시 묻지 않는지, 답한 카드가 모든 자리에서 사라지는지.
import { does } from '../hand.mjs';

export const title = '허용 묻기';

export const INSTALL = { ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이는 도구 깔기' };
export const PUSH = { ask: 'git push origin main', why: '깃허브에 올리기' };
/// 허락받으면 앞의 말로, 막히면 뒤의 말로 끝나는 일. 막힌 일은 AI 가 들은 말까지 결과에 적는다
export const YES = '허락받아 했어요', NO = '막혀서 못 했어요';
export const work = (name, ...steps) => ({ when: name, plan: { title: name }, do: [...steps, { end: `요약: ${YES}.\n파일: 없음`, refused: `요약: ${NO}: {told}\n파일: 없음` }] });

export const HOME = '#side-body .ask', BADGE = '#rail [data-do=inbox] em';
export const need = name => `button[data-act=need]:has-text("${name}")`;

export async function run(t) {
  await t.start();
  await thread(t);
  await memory(t);
}

/// 그 스레드가 끝나고, AI 가 결과에 적은 말(허락과 거절 가운데 무엇을 들었는지)에 want 가 있다.
export const ended = async (t, id, want) => {
  const { sub } = await t.phase(id, 'new');
  if (!JSON.stringify(await t.get('/threads/' + id)).includes(want)) throw Error(`AI 가 들은 답이 달라요: ${sub} (바라는 것: ${want})`);
};
export const home = t => t.press('#rail ' + does('home'));
export const nothingLeft = async t => {
  await t.gone('#decision .question');
  await home(t);
  await t.gone(HOME);
  await t.gone(BADGE);
};

async function thread(t) {
  let row;
  await t.check('AI 가 허용을 물으면: 홈에 무엇을 하려는지 나오고 왼쪽 메뉴에 1이 붙음', async () => {
    t.acts([work('사진 줄이기', INSTALL)]);
    row = await t.give('사진 줄이기 해 줘', { want: 'me' });
    await t.sees(HOME + ' >> text=사진 크기를 줄이는 도구 깔기');
    await t.sees(HOME + ' >> text=설치: ImageMagick.ImageMagick (winget)');
    await t.same(() => t.text(BADGE), '1', '왼쪽 메뉴의 수가 달라요');
  });
  await t.check('확인하기: 자세히 창에 하려는 일, 까닭, 두 단추가 나옴', async () => {
    await t.press(HOME + ' ' + does('decision-details'));
    await t.sees('.mine >> text=설치: ImageMagick.ImageMagick (winget)');
    await t.sees('.mine >> text=종류는 매번 묻게 되어 있어요');
    await t.sees(need('거절'));
    await t.sees(need('허용'));
  });
  await t.check('거절: AI 가 거절을 듣고, 카드가 모든 자리에서 사라짐', async () => {
    await t.press(need('거절'));
    await ended(t, row.id, NO);
    await t.gone('.mine');
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
  await t.check('작업실에서 허용: 쓰는 칸 위의 물음에서 허용하면 이어서 끝나고 물음이 걷힘', async () => {
    row = await t.give('사진 줄이기 다시 해 줘', { want: 'me' });
    await t.press(`#home-flow [data-do=thread][data-id="${row.id}"]`);
    await t.sees('#decision >> text=설치: ImageMagick.ImageMagick (winget)');
    await t.press('#decision ' + does('decision-details'));
    await t.press(need('허용'));
    await ended(t, row.id, YES);
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
  await t.check('번호 키: 자세히 창에서 1 은 거절', async () => {
    row = await t.give('사진 줄이기 또 해 줘', { want: 'me' });
    await t.press(HOME + ' ' + does('decision-details'));
    await t.sees(need('거절'));
    await t.keys('1');
    await ended(t, row.id, NO);
    await t.press(does('aux-close'));
    await nothingLeft(t);
  });
}

async function memory(t) {
  const ask = async () => (await t.give('깃허브에 올리기 해 줘', { want: 'me' })).id;
  await t.check('한 번 허용한 종류: 다음부터는 묻지 않고 바로 함', async () => {
    t.acts([work('깃허브에 올리기', PUSH)]);
    const id = await ask();
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('허용'));
    await ended(t, id, YES);
    await t.press(does('aux-close'));
    await ended(t, (await t.give('깃허브에 올리기 한 번 더 해 줘')).id, YES);
  });
  await t.check('기억한 것이 설정의 권한에 적히고, 지우면 다시 물음', async () => {
    await t.press('#rail ' + does('preferences'));
    await t.press(/^허용한 항목/);
    await t.press('button[aria-label="git push origin 보내기 지우기"]');
    await t.until(async () => !(await t.get('/remembered')).items.length, '기억이 지워지지 않아요');
    await t.sees(/허용한 항목이 없어요/);
    await t.keys('Escape', 'Escape');
    const id = await ask();
    await t.press(HOME + ' ' + does('decision-details'));
    await t.press(need('거절'));
    await ended(t, id, NO);
    await t.press(does('aux-close'));
  });
}
