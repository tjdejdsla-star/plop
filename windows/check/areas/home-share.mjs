// 나눠 맡기기: 새 스레드 만들기, 여러 스레드에 저마다 다른 일과 AI 를 정해 한 번에 보내기, 고르다 무르기.
import { does } from '../hand.mjs';

export const title = '나눠 맡기기';
const SHEET = '#layer .sheet', TOAST = '#toast', ENTRY = '#entry';
const PLACE = '가게', GATHERED = '셋 다 끝났고 남은 것은 없어요.';

export async function run(t) {
  await t.start();
  t.acts([
    { when: /결과를 모아/, talk: GATHERED },
    { when: /간판/, plan: { title: '간판 글' }, do: [{ end: '요약: 간판 글을 썼어요.\n파일: 없음' }] },
    { when: /장부/, plan: { title: '장부' }, do: [{ end: '요약: 장부를 정리했어요.\n파일: 없음' }] },
    { when: /사진/, plan: { title: '사진' }, do: [{ end: '요약: 사진을 골랐어요.\n파일: 없음' }] },
  ]);
  await t.post('/projects', { name: PLACE, about: '' });
  await t.give('장부 정리해 줘', { room: PLACE });
  await t.give('사진 골라 줘', { room: PLACE });
  await t.reload();
  await t.sees('#home-drop', 40);
  await fresh(t);
  await share(t);
  await pick(t);
}

const layer = (name, more) => `#layer ${does(name, more)}`;
const line = async (t, name) => (await t.threads()).find(l => l.title === name);

async function room(t) {
  await t.press('#rail ' + does('main'));
  await t.press('#crumb ' + does('project-menu'));
  await t.press(layer('project', { p: PLACE }));
  await t.gone(SHEET);
}

/// 홈에서 새 스레드: 프로젝트를 고르고, 이름과 할 일을 적는다.
async function fresh(t) {
  await t.check('새 스레드: 프로젝트를 고르고, 이름이나 할 일이 비면 만들지 않고 빈 칸을 알려 줌', async () => {
    await t.keys('Alt+n');
    await t.press(layer('choose-project', { p: PLACE }));
    await t.same(() => t.text('#dialog-title'), '새 스레드', '다른 창이 열렸어요');
    const had = (await t.threads()).length;
    await t.press(layer('set-scope'));
    await t.sees(`${TOAST} >> text=새 스레드 이름을 적어 주세요`);
    await t.write('[data-title="0"]', '간판 새로 하기');
    await t.press(layer('set-scope'));
    await t.sees(`${TOAST} >> text=맡길 일을 적어 주세요`);
    if ((await t.threads()).length !== had) throw Error('비었는데 만들어졌어요');
  });
  await t.check('새 스레드 › 시작하기: 적은 이름의 스레드가 그 프로젝트에 생기고 바로 일을 시작함', async () => {
    await t.write('[data-instruction="0"]', '간판 글 세 줄로 써 줘');
    await t.press(layer('set-scope'));
    await t.gone(SHEET);
    await t.until(() => line(t, '간판 새로 하기'), '그 이름의 스레드가 생기지 않아요', 20);
    const made = await line(t, '간판 새로 하기');
    if (made.project !== PLACE) throw Error('다른 프로젝트에 생겼어요: ' + made.project);
    await t.phase(made.id, 'new');
    if (!t.told('work').at(-1).text.includes('간판 글 세 줄로 써 줘')) throw Error('AI 가 적은 일을 받지 못했어요');
  });
}

/// 프로젝트에서 여러 스레드에 한 번에.
async function share(t) {
  await t.check('보낼 곳: 스레드 둘과 새 스레드를 골라 저마다 다른 일을 정하고, 한 번에 보내면 저마다 제 일을 받음', async () => {
    await room(t);
    const [book, photo] = [await line(t, '장부'), await line(t, '사진')];
    await t.more('scope');
    await t.press(layer('target', { id: book.id }));
    await t.press(layer('target', { id: photo.id }));
    await t.press(layer('add-target'));
    await t.write('[data-instruction="0"]', '장부는 이번 달만');
    await t.write('[data-instruction="1"]', '사진은 열 장만');
    await t.write('[data-title="2"]', '간판 고치기');
    await t.write('[data-instruction="2"]', '간판은 한 줄로');
    await t.page.locator('[data-engine="0"]').selectOption('claude');
    await t.press(layer('set-scope'));
    await t.gone(SHEET);
    const heard = t.told('work').length;
    await t.write(ENTRY, '모두 짧게 해 줘');
    await t.keys('Enter');
    await t.sees(`${TOAST} >> text=3개 스레드에 보냈어요`, 15);
    await t.until(() => t.told('work').length >= heard + 3, 'AI 셋이 받지 않았어요', 40);
    const said = t.told('work').slice(heard).map(l => l.text);
    for (const [mine, others] of [['장부는 이번 달만', ['사진은 열 장만', '간판은 한 줄로']], ['사진은 열 장만', ['장부는 이번 달만', '간판은 한 줄로']], ['간판은 한 줄로', ['장부는 이번 달만', '사진은 열 장만']]]) {
      const got = said.find(s => s.includes(mine));
      if (!got) throw Error('이 일을 받은 AI 가 없어요: ' + mine);
      if (!got.includes('모두 짧게 해 줘')) throw Error('함께 적은 말이 빠졌어요: ' + mine);
      if (others.some(o => got.includes(o))) throw Error('다른 스레드의 일까지 받았어요: ' + mine);
    }
    await t.until(() => line(t, '간판 고치기'), '새 스레드가 생기지 않아요', 10);
    for (const name of ['장부', '사진', '간판 고치기']) await t.until(async () => (await line(t, name)).phase !== 'run', name + ' 이 끝나지 않아요', 40);
  });
  await t.check('여러 곳에 보낸 뒤: 요청의 세부 내용에 셋의 결과가 보이고, 결과 모아 묻기를 보내면 AI 가 셋의 결과를 받음', async () => {
    await room(t);
    await t.press(t.page.locator('#messages ' + does('receipt')).last());   // 방금 보낸 것
    await t.same(() => t.count(`${SHEET} section.block`), 3, '셋의 결과가 아니에요');
    await t.press(layer('combine'));
    await t.gone(SHEET);
    await t.until(async () => /결과를 모아/.test(await t.page.inputValue(ENTRY)), '모아 달라는 글이 채워지지 않아요');
    await t.keys('Enter');
    await t.sees('#messages >> text=' + GATHERED, 30);
    const got = JSON.stringify(t.told('chat').at(-1));
    for (const said of ['장부를 정리했어요', '사진을 골랐어요', '간판 글을 썼어요']) if (!got.includes(said)) throw Error('AI 가 받은 글에 이 결과가 없어요: ' + said);
  });
}

/// 고르다 무르기.
async function pick(t) {
  const label = async () => await t.count(does('scope')) ? t.text(does('scope')) : '이 스레드';
  await t.check('보낼 곳: 고른 것을 다시 누르거나 X 를 누르면 빠지고, 프로젝트 전체로 되돌릴 수 있음', async () => {
    await room(t);
    await t.more('scope');
    const chosen = () => t.count(`${SHEET} .per-thread`);
    for (const name of ['장부', '사진', '간판 고치기']) await t.press(layer('target', { id: (await line(t, name)).id }));
    await t.same(chosen, 3, '고른 셋이 보이지 않아요');
    await t.press(layer('remove-target', { i: 0 }));
    await t.same(chosen, 2, 'X 를 눌러도 빠지지 않아요');
    await t.press(`${SHEET} ${does('target')}[aria-pressed=true]`);
    await t.same(chosen, 1, '다시 눌러도 빠지지 않아요');
    await t.press(layer('all-targets'));
    await t.same(chosen, 0, '프로젝트 전체로 되돌아가지 않아요');
    await t.press(layer('set-scope'));
    await t.gone(SHEET);
  });
  await t.check('보낼 곳 › 취소: 고르던 것을 버림', async () => {
    const was = await label();
    await t.more('scope');
    await t.press(layer('target', { id: (await line(t, '장부')).id }));
    await t.press(`${SHEET} #dialog-actions ${does('dismiss')}`);
    await t.gone(SHEET);
    await t.same(label, was, '취소했는데 골라졌어요');
  });
  await t.check('보낼 곳: 스레드가 일곱이 넘으면 찾는 칸이 나오고, 쓴 이름만 남음', async () => {
    while ((await t.threads()).filter(l => l.project === PLACE).length < 7) await t.give('사진 더 골라 줘', { room: PLACE });
    await room(t);
    await t.more('scope');
    await t.write('#scope-filter', '장부');
    await t.same(() => t.page.locator(`${SHEET} ${does('target')}:visible`).count(), 1, '쓴 이름만 남지 않아요');
    await t.keys('Escape');
    await t.gone(SHEET);
  });
}
