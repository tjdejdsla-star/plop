// 허용 묻기: 글이 알아들을 만한지, 답이 AI 에게 가는지, 기억한 것을 다시 묻지 않는지, 답한 카드가 모든 자리에서 사라지는지.
import { does } from '../hand.mjs';
import { open as settings } from '../settings.mjs';

export const title = '허용 묻기';

export const INSTALL = { ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이는 도구 깔기' };
export const PUSH = { ask: 'git push origin main', why: '깃허브에 올리기' };
/// 허락받으면 앞의 말로, 막히면 뒤의 말로 끝나는 일. 막힌 일은 AI 가 들은 말까지 결과에 적는다
export const YES = '허락받아 했어요', NO = '막혀서 못 했어요';
export const work = (name, ...steps) => ({ when: name, plan: { title: name }, do: [...steps, { end: `요약: ${YES}.\n파일: 없음`, refused: `요약: ${NO}: {told}\n파일: 없음` }] });

/// 내 차례 카드. 홈의 오른쪽, 대화의 물은 자리, 내 차례 목록이 같은 카드를 보이고 그 자리에서 답한다.
export const HOME = '#side-body .tc', HERE = ':is(#decision, #messages) .tc[data-ref]', BADGE = '#rail [data-do=inbox] em';
export const answer = name => `[data-tc^="act:"]:has-text("${name}")`;
/// 카드의 다른 단추: open 스레드 이름, detail 명령 보기, close 내 차례에서 빼기, undo 취소, write 보내기
export const card = name => `[data-tc="${name}"]`;

/// 고르는 카드: 보기를 고르고, 밝은 단추로 정한다.
export async function choose(t, where, name) {
  const one = `${where} [data-tc^="pick:"]:has-text("${name}")`;
  await t.press(one);
  await t.same(() => t.attr(one, 'aria-checked'), 'true', '누른 보기가 골라지지 않아요');
  await t.press(`${where} .tc-main`);
}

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
  await t.gone(HERE + ':not(.tc-held)');
  await home(t);
  await t.gone(HOME + ':not(.tc-held)');   // 답했다는 한 줄은 몇 초 더 남는다
  await t.gone(BADGE);
};

async function thread(t) {
  let row;
  await t.check('AI 가 허용을 물으면: 홈에 무엇을 하려는지 쉬운 말로 나오고 왼쪽 메뉴에 1이 붙음', async () => {
    t.acts([work('사진 줄이기', INSTALL)]);
    row = await t.give('사진 줄이기 해 줘', { want: 'me' });
    await t.sees(HOME + ' >> text=프로그램을 설치해도 될까요?');
    for (const word of ['설치할 프로그램', 'ImageMagick.ImageMagick', '나중에 지울 수 있어요.']) await t.sees(HOME + ' >> text=' + word);
    for (const name of ['거절', '허용']) await t.sees(`${HOME} ${answer(name)}`);
    await t.same(() => t.text(BADGE), '1', '왼쪽 메뉴의 수가 달라요');
  });
  await t.check('명령 보기: 정확한 명령이 펼쳐지고, 다시 누르면 접힘', async () => {
    const detail = `${HOME} ${card('detail')}`;
    await t.press(detail);
    await t.sees(`${HOME} .tc-more >> text=${INSTALL.ask}`);
    await t.press(detail);
    await t.gone(HOME + ' .tc-more');
  });
  await t.check('거절: AI 가 거절을 듣고, 카드가 모든 자리에서 사라짐', async () => {
    await t.press(`${HOME} ${answer('거절')}`);
    await ended(t, row.id, NO);
    await nothingLeft(t);
  });
  await t.check('작업실에서 허용: 대화 끝의 카드에서 허용하면 이어서 끝나고 카드가 걷힘', async () => {
    row = await t.give('사진 줄이기 다시 해 줘', { want: 'me' });
    await t.press(`${HOME} ${card('open')}`);
    await t.sees(HERE + ' >> text=프로그램을 설치해도 될까요?');
    await t.press(`${HERE} ${answer('허용')}`);
    await ended(t, row.id, YES);
    await nothingLeft(t);
  });
  await t.check('Enter 키: 쓰는 칸 밖에서 누르면 맨 앞 카드의 검은 단추를 누른 것과 같음', async () => {
    row = await t.give('사진 줄이기 또 해 줘', { want: 'me' });
    await t.sees(HOME + ' [data-tc-top]');
    await t.press('#side-body', { position: { x: 8, y: 600 } });   // 쓰는 칸이나 단추에 있으면 Enter 는 그 자리의 것이다
    await t.keys('Enter');
    await ended(t, row.id, YES);
    await nothingLeft(t);
  });
}

async function memory(t) {
  const ask = async () => (await t.give('깃허브에 올리기 해 줘', { want: 'me' })).id;
  const held = HOME + '.tc-held';
  await t.check('밖으로 보내는 것: 허용해도 몇 초 기다리고, 그 안에 취소하면 다시 묻고 기억하지 않음', async () => {
    t.acts([work('깃허브에 올리기', PUSH)]);
    await ask();
    await t.press(`${HOME} ${answer('올리기')}`);
    await t.sees(held + ' >> text=초 뒤');
    await t.press(`${HOME} ${card('undo')}`);
    await t.sees(`${HOME} ${answer('올리기')}`);
    if ((await t.get('/remembered')).items.length) throw Error('취소했는데 기억했어요');
  });
  await t.check('한 번 허용한 종류: 다음부터는 묻지 않고 바로 함', async () => {
    const [{ id }] = (await t.threads()).filter(l => l.phase === 'me');
    await t.press(`${HOME} ${answer('올리기')}`);
    await ended(t, id, YES);
    await nothingLeft(t);
    await ended(t, (await t.give('깃허브에 올리기 한 번 더 해 줘')).id, YES);
  });
  await t.check('기억한 것이 설정의 권한에 적히고, 지우면 다시 물음', async () => {
    await settings(t, 'perm');
    await t.press(/^허용한 항목/);
    await t.press('button[aria-label="git push origin 보내기 지우기"]');
    await t.until(async () => !(await t.get('/remembered')).items.length, '기억이 지워지지 않아요');
    await t.sees(/허용한 항목이 없어요/);
    await t.keys('Escape', 'Escape');
    const id = await ask();
    await t.press(`${HOME} ${answer('그만두기')}`);
    await ended(t, id, NO);
  });
}
