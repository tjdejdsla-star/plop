// 작업실의 스레드 화면: 탭, 결과 카드의 과정과 세부 내용, 결과를 옆에 띄우기, 최신 대화로 가기, 활동 칸.
import { does } from '../hand.mjs';
import { beside } from '../panel.mjs';

export const title = '작업실: 스레드 화면';

const ROOM = '정원 가꾸기';
const leaf = name => `#tree .leaf:has-text("${name}")`;
const tab = name => `#tabs .thread-tab:has-text("${name}")`;
const LONG = Array.from({ length: 20 }, (_, i) => `${i + 1}번째 씨앗을 살폈어요.`).join('\n\n');

const FENCE = `요약: 울타리는 열두 자예요.
핵심: 어디에 | 남쪽 담 아래가 가장 길어요.
핵심: 조심할 것 | **모서리** 둘은 땅이 물러요.
못 한 것: 뒷문 쪽은 잠겨 있어 재지 못했어요. 열어 주시면 이어서 재요.
파일: 없음`;

async function open(t, name) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press(leaf(name));
  await t.same(() => t.text('#messages h1'), name, '그 스레드가 열리지 않아요');
}

/// 닫기는 탭 위에 올렸을 때만 나온다.
async function shut(t, name) {
  await t.find(tab(name)).hover();
  await t.press(tab(name) + ' ' + does('close-tab'));
}

export async function run(t) {
  await t.start();
  t.acts([
    { when: /하나하나/, do: [{ end: `[보고]\n${LONG}\n\n요약: 하나하나 적었어요.\n파일: 없음` }] },
    { when: /씨앗/, plan: { title: '씨앗 고르기', plan: ['씨앗 모으기', '철에 맞는 것 고르기'] }, do: [{ say: '[단계 1]\n씨앗을 모으고 있어요.' }, { say: '[단계 2]\n철에 맞는 것을 고르고 있어요.' }, { end: '요약: 씨앗 셋을 골랐어요.\n파일: 없음' }] },
    { when: /물길/, plan: { title: '물길 내기' }, do: [{ say: '[단계 1]\n물길을 그리고 있어요.' }, { wait: 12 }, { end: '요약: 물길을 냈어요.\n파일: 없음' }] },
    { when: /울타리/, plan: { title: '울타리 재기' }, do: [{ end: FENCE }] },
  ]);
  await t.post('/projects', { name: ROOM });
  const seed = await t.give('씨앗 골라 줘', { room: ROOM });
  await t.give('울타리 재 줘', { room: ROOM });
  await tabs(t);
  await reading(t, seed.id);
  await moves(t);
  await links(t, seed.steps[0].job);
}

async function tabs(t) {
  await t.check('스레드를 둘 열면: 탭이 둘 생기고, 탭을 누르면 그 스레드로 감', async () => {
    await open(t, '씨앗 고르기');
    await open(t, '울타리 재기');
    await t.same(() => t.count('#tabs .thread-tab'), 2, '탭이 둘이 아니에요');
    await t.press(tab('씨앗 고르기') + ' ' + does('thread'));
    await t.same(() => t.text('#messages h1'), '씨앗 고르기', '탭을 눌러도 옮겨 가지 않아요');
    await t.press('#tabs ' + does('project'));
    await t.same(() => t.text('#messages h1'), ROOM, '프로젝트 대화로 가지 않아요');
    await t.press('#messages ' + does('thread') + ':has-text("씨앗 고르기")');
    await t.same(() => t.text('#beside-head b'), '씨앗 고르기', '프로젝트 대화의 스레드 줄을 눌러도 옆에 열리지 않아요');
    await t.press(does('beside-big'));
    await t.same(() => t.text('#messages h1'), '씨앗 고르기', '크게 보기를 눌러도 옮겨 가지 않아요');
  });
  await t.check('탭 닫기: 다른 탭을 닫으면 보던 것이 그대로이고, 보던 탭을 닫으면 프로젝트 대화로 감', async () => {
    await open(t, '씨앗 고르기');
    await shut(t, '울타리 재기');
    await t.gone(tab('울타리 재기'));
    await t.same(() => t.text('#messages h1'), '씨앗 고르기', '보던 대화가 바뀌었어요');
    await shut(t, '씨앗 고르기');
    await t.same(() => t.text('#messages h1'), ROOM, '프로젝트 대화로 가지 않아요');
    await t.sees(leaf('씨앗 고르기'));
  });
}

async function reading(t, id) {
  await t.check('프로젝트 대화의 옆에서 보기: 그 결과가 검토 창에 뜨고 대화는 그대로임', async () => {
    await t.press('#tree ' + does('project', { p: ROOM }));
    await t.press(`#messages .heard-from ${does('look', { id })}`);
    await t.sees('#inspect >> text=씨앗 셋을 골랐어요');
    await t.same(() => t.text('#messages h1'), ROOM, '대화가 바뀌었어요');
  });
  await t.check('짧은 결과: 알아야 할 것이 이름과 내용의 표로 보이고, 못 한 것은 그 아래에 한 번만', async () => {
    await open(t, '울타리 재기');
    await t.sees('#messages .rc table');
    const row = '어디에/남쪽 담 아래가 가장 길어요./조심할 것/모서리 둘은 땅이 물러요.';
    await t.same(async () => (await t.page.locator('#messages .rc :is(th, td)').allInnerTexts()).join('/'), row, '표가 달라요');
    await t.same(async () => (await t.text('#messages .rc')).split('뒷문 쪽은 잠겨 있어').length, 2, '못 한 것이 한 번 보이지 않아요');
  });
  await t.check('결과 카드의 과정: 펴면 거친 단계가 차례로 보이고 다시 누르면 접힘', async () => {
    await open(t, '씨앗 고르기');
    const fold = '#messages .rc [data-rc=fold]', step = '#messages .rc-fold li';
    await t.press(fold);
    await t.sees(step + ' >> text=씨앗 모으기');
    await t.sees(step + ' >> text=철에 맞는 것 고르기');
    const one = step + ' button:has-text("씨앗 모으기")';
    await t.press(one);
    await t.same(() => t.attr(one, 'aria-pressed'), 'true', '누른 단계의 막대가 밝아지지 않아요');
    await t.press(fold);
    await t.gone(step);
  });
  await t.check('세부 내용: 요청과 결과가 나오고, 검토 창에서 보기와 닫기가 됨', async () => {
    await open(t, '씨앗 고르기');
    const more = '#inspect-footer ' + does('details');
    await beside(t);
    await t.press(more);
    await t.sees('#dialog-body >> text=씨앗 골라 줘');
    await t.sees('#dialog-body >> text=씨앗 셋을 골랐어요');
    await t.press('#layer ' + does('look'));
    await t.sees('#output >> text=따로 만든 파일은 없어요');
    await t.press('#output button:text-is("작업 설명 보기")');
    await t.sees('#inspect >> text=씨앗 셋을 골랐어요');
    await t.press(more);
    await t.keys('Escape');
    await t.gone('#layer .sheet');
  });
}

async function moves(t) {
  const atEnd = why => t.same(() => t.find('#log').evaluate(el => el.scrollHeight - el.scrollTop - el.clientHeight < 2), true, why);
  await t.check('활동과 터미널: 위의 단추로 칸이 열리고, 최근 활동이 보이고, 닫기로 닫힘', async () => {
    await open(t, '씨앗 고르기');
    if (!await t.count('#activity')) await t.press('.panels ' + does('activity'));
    await t.sees('#activity .activity-row');
    await t.press('#activity ' + does('activity'));
    await t.gone('#activity');
    await t.reload();
    await open(t, '씨앗 고르기');
    await t.same(() => t.count('#activity'), 0, '다시 읽으니 칸이 열려 있어요');
    await t.press('.panels ' + does('activity'));
    await t.sees('#activity');
    await t.press('#activity ' + does('activity'));
  });
  await t.check('긴 대화: 막 온 긴 결과는 처음부터 보이고, 최신 대화로 이동을 누르면 맨 아래로 가며, 창이 낮아져도 보던 끝이 보임', async () => {
    await open(t, '씨앗 고르기');
    await t.write('#entry', '이어서 하나하나 적어 줘');
    await t.press(does('send'));
    await t.sees('#messages >> text=20번째 씨앗', 40);
    await t.until(() => t.page.locator('#messages .rc-lead').last().evaluate(el => el.getBoundingClientRect().top >= el.closest('#log').getBoundingClientRect().top), '결론이 위로 지나가 버렸어요');
    await t.press('.jump');
    await atEnd('눌러도 맨 아래로 가지 않아요');
    await t.size(1180, 480);
    await atEnd('창이 낮아지니 끝이 가려졌어요');
    await t.page.locator('#log').hover();
    await t.page.mouse.wheel(0, -4000);
    await t.press('.jump');
    await atEnd('눌러도 맨 아래로 가지 않아요');
    await t.gone('.jump');
    await t.size(1180, 780);
  });
}

/// 알림이나 주소로 열 때.
async function links(t, seed) {
  const go = async (where, name) => {
    await t.press('#rail ' + does('home'));
    await t.page.evaluate(where => { location.hash = 'open=' + where; }, where);
    await t.same(() => t.text('#messages h1'), name, `${where} 이 그 스레드로 가지 않아요`);
  };
  await t.check('알림으로 일이나 결과를 열면: 끝난 것도 하는 중인 것도 그 스레드가 열림', async () => {
    await go('job:' + seed, '씨앗 고르기');
    await go('done:' + seed, '씨앗 고르기');
    await t.post('/capture', { text: '물길 내 줘', room: ROOM, from: 'windows' });
    const busy = await t.until(async () => (await t.threads()).find(l => l.title === '물길 내기' && l.phase === 'run'), '일이 시작되지 않아요', 20);
    await go('job:' + (busy.now?.job ?? busy.steps.at(-1).job), '물길 내기');
  });
}
