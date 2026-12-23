// 나를 기억하기: 나와 프로젝트마다의 한 장을 보고 고치고, 다음 일의 AI 에게 전해지는지.
import { readFileSync } from 'node:fs';
import { does } from '../hand.mjs';

export const title = '기억';

const box = '#auto-sheet', save = does('au-sheet-save');
const written = t => t.page.inputValue(box);
const sheet = (t, id) => t.get('/memory/' + encodeURIComponent(id));
/// AI 노릇이 받은 안내와 글을 이은 것(acted.py 의 told)
const told = t => { try { return readFileSync(t.plop.acts + '.told', 'utf8'); } catch { return ''; } };

const tab = (t, name) => t.page.locator(does('au-sheet'), { hasText: new RegExp(`^${name}$`) });

async function toMemory(t) {
  await t.press('#rail ' + does('auto'));
  await t.press('#tool-list ' + does('manage-auto', { id: '__mem' }));
  await t.sees(box);
  if (await t.count(tab(t, '나'))) await t.press(tab(t, '나'));   // 프로젝트가 있으면 앞에 보던 장이 열린다
  await t.until(async () => (await written(t)).startsWith('# 나'), '나의 장이 열리지 않아요');
}

/// 지금 글의 끝에 한 줄을 더 적고 저장한다.
async function addLine(t, line) {
  await t.press(box);
  await t.keys('Control+End', 'Enter');
  await t.page.keyboard.type(line);
  await t.press(save);
  await t.sees(/저장했어요/);
}

export async function run(t) {
  await t.start();
  t.acts([{ when: '포스터', plan: { title: '포스터 만들기' }, do: [{ end: '요약: 포스터를 만들었어요.\n파일: 없음' }] }]);
  await t.give('포스터 만들어 줘');
  await writing(t);
  await perProject(t);
  await givenToAi(t);
}

async function writing(t) {
  await t.check('열어 보기: 한 장이 열리고, 고치기 전에는 저장이 눌리지 않음', async () => {
    await toMemory(t);
    if (await written(t) !== (await sheet(t, 'me')).text) throw Error('적혀 있는 것과 다르게 보여요');
    if (!(await t.page.locator(save).isDisabled())) throw Error('고친 것이 없는데 저장이 눌려요');
  });
  await t.check('한 줄 더 적고 저장: 다시 읽어도 남고 저장은 다시 눌리지 않음', async () => {
    await toMemory(t);
    await addLine(t, '- 답은 짧게 해 주는 것을 좋아해요');
    await t.until(async () => /짧게 해 주는/.test((await sheet(t, 'me')).text), '적힌 것이 없어요');
    await t.reload();
    await toMemory(t);
    if (!/짧게 해 주는/.test(await written(t))) throw Error('다시 여니 없어졌어요');
    if (!(await t.page.locator(save).isDisabled())) throw Error('저장한 뒤인데 저장이 눌려요');
  });
  await t.check('비밀번호처럼 보이는 줄: 빼고 저장하고 그렇게 알려 줌', async () => {
    await toMemory(t);
    await addLine(t, '- 은행 비밀번호는 hunter2-9918');
    await t.sees(/비밀처럼 보이는 줄 1개는 빼고 저장했어요/);
    if (/hunter2/.test((await sheet(t, 'me')).text)) throw Error('비밀번호가 저장됐어요');
    if (/hunter2/.test(await written(t))) throw Error('비밀번호가 칸에 남아 있어요');
  });
  await t.check('다른 곳에서 먼저 바뀐 것: 덮어쓰지 않고 알려 주고, 다시 불러오면 그 글이 보임', async () => {
    await toMemory(t);
    const now = await sheet(t, 'me');
    await t.post('/memory/me', { text: now.text.trimEnd() + '\n- 폰에서 적은 줄이에요\n', ver: now.ver });
    await t.press(box);
    await t.keys('Control+End', 'Enter');
    await t.page.keyboard.type('- PC 에서 적은 줄이에요');
    await t.press(save);
    await t.sees(/다른 곳에서 먼저 바뀌었어요/);
    if (/PC 에서 적은/.test((await sheet(t, 'me')).text)) throw Error('덮어썼어요');
    await t.button('다시 불러오기');
    await t.until(async () => /폰에서 적은/.test(await written(t)), '바뀐 글이 보이지 않아요');
    await addLine(t, '- PC 에서 적은 줄이에요');
    const both = (await sheet(t, 'me')).text;
    if (!/폰에서 적은/.test(both) || !/PC 에서 적은/.test(both)) throw Error('둘 가운데 하나가 없어졌어요');
  }, { fine: /409 POST \/memory/ });
}

async function perProject(t) {
  await t.check('프로젝트마다 한 장: 눌러 오가고, 저장한 것이 서로 섞이지 않음', async () => {
    await t.post('/projects', { name: '전시회' });
    await t.reload();
    await toMemory(t);
    await t.press(tab(t, '전시회'));
    await t.same(() => t.attr(tab(t, '전시회'), 'aria-pressed'), 'true', '고른 장이 표시되지 않아요');
    await t.sees(box);
    await addLine(t, '포스터 색은 파란색으로 정했어요');
    await t.press(tab(t, '나'));
    await t.until(async () => /짧게 해 주는/.test(await written(t)), '나의 장으로 돌아오지 않아요');
    if (/파란색/.test(await written(t))) throw Error('프로젝트의 줄이 나에게 섞였어요');
    await t.press(tab(t, '전시회'));
    await t.until(async () => /파란색/.test(await written(t)), '프로젝트의 줄이 없어요');
  });
}

async function givenToAi(t) {
  await t.check('다음 일의 AI: 적어 둔 것을 함께 받음', async () => {
    await t.give('포스터 크기 정해 줘');
    await t.until(() => /짧게 해 주는/.test(told(t)), '나의 기억이 전해지지 않았어요', 20);
  }, { seconds: 70 });
  await t.check('프로젝트의 일을 하는 AI: 그 프로젝트의 기억도 받음', async () => {
    if (/파란색으로 정했어요/.test(told(t))) throw Error('다른 일에 이 프로젝트의 기억이 갔어요');
    await t.give('포스터 글씨 골라 줘', { room: '전시회' });
    await t.until(() => /파란색으로 정했어요/.test(told(t)), '프로젝트의 기억이 전해지지 않았어요', 20);
  }, { seconds: 70 });
  await t.check('지운 줄: 다음 일의 AI 가 더는 받지 않음', async () => {
    await toMemory(t);
    await t.write(box, '- 아침에는 전화하지 않기');
    await t.press(save);
    await t.sees(/저장했어요/);
    const before = told(t).length;
    await t.give('포스터 인쇄 맡길 곳 알아봐 줘');
    await t.until(() => /전화하지 않기/.test(told(t).slice(before)), '새로 적은 것이 전해지지 않았어요', 20);
    if (/짧게 해 주는/.test(told(t).slice(before))) throw Error('지운 줄이 아직 전해져요');
  }, { seconds: 70 });
}
