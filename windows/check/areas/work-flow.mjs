// 작업실에서 일이 흐르는 길: 이어서 말하기, 여럿이 함께 돌기, 실패했을 때, plop 을 껐다 켰을 때.
import { does } from '../hand.mjs';
import { beside, open as panel } from '../panel.mjs';

export const title = '작업실: 일의 흐름';

const ROOM = '이사 준비';
const leaf = name => `#tree .leaf:has-text("${name}")`;
const line = text => `#messages >> text=${text}`;
const mine = async (t, id) => (await t.threads()).find(l => l.id === id);

async function open(t, name) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press(leaf(name));
  await t.same(() => t.text('#messages h1'), name, '그 스레드가 열리지 않아요');
}
async function tell(t, text) {
  await t.write('#entry', text);
  await t.press(does('send'));
  await t.same(() => t.page.inputValue('#entry'), '', '보냈는데 적은 글이 남아 있어요');
}

const WORK = [
  { when: /책은 빼/, plan: { title: '짐 목록 만들기' }, do: [{ end: '요약: 책을 빼고 아홉 줄로 줄였어요.\n파일: 없음' }] },
  { when: /짐 목록/, plan: { title: '짐 목록 만들기' }, do: [{ end: '요약: 짐을 열 줄로 적었어요.\n파일: 없음' }] },
  { when: /전화번호도/, plan: { title: '이삿짐 회사 찾기' }, do: [{ end: '요약: 전화번호 셋을 붙였어요.\n파일: 없음' }] },
  { when: /이삿짐 회사/, plan: { title: '이삿짐 회사 찾기' }, do: [{ say: '회사를 모으고 있어요.' }, { wait: 12 }, { end: '요약: 회사 셋을 찾았어요.\n파일: 없음' }] },
  { when: /다시 재/, plan: { title: '방 크기 재기' }, do: [{ end: '요약: 방 셋을 다시 쟀어요.\n파일: 없음' }] },
  { when: /방 크기/, plan: { title: '방 크기 재기' }, do: [{ fail: '도면 파일을 읽지 못했어요' }] },
  { when: /치수 표/, plan: { title: '치수 표 만들기' }, do: [{ end: '| 방 | 너비 |\n|---|---|\n| 거실 | 4.2 |\n\n```sh\necho 거실 4.2\n```\n\n[치수 안내](https://example.com/chart)\n\n요약: 방의 치수를 표로 적었어요.\n파일: 없음' }] },
  { when: /함께 하나/, plan: { title: '가구 배치 그리기' }, do: [{ wait: 10 }, { end: '요약: 가구를 놓아 봤어요.\n파일: 없음' }] },
  { when: /함께 둘/, plan: { title: '버릴 것 고르기' }, do: [{ wait: 10 }, { end: '요약: 버릴 것 넷을 골랐어요.\n파일: 없음' }] },
  { when: /페인트/, plan: { title: '페인트 색 고르기' }, do: [{ wait: 12 }, { end: '요약: 흰색이에요.\n파일: 없음' }] },
  { when: /다시 켜져서 멈췄던 일/, do: [{ end: '요약: 주소 바꿀 곳 여섯이에요.\n파일: 없음' }] },
  { when: /밤새/, plan: { title: '주소 바꿀 곳 찾기' }, do: [{ say: '곳곳을 살피고 있어요.' }, { wait: 12 }, { end: '요약: 주소 바꿀 곳 여섯이에요.\n파일: 없음' }] },
];

export async function run(t) {
  await t.start();
  t.acts(WORK);
  await t.post('/projects', { name: ROOM, about: '봄 이사' });
  await following(t);
  await failing(t);
  await shapes(t);
  await together(t);
  await stopped(t);
  await waking(t);
}

async function following(t) {
  await t.check('끝난 스레드에 이어서 말하면: 같은 스레드에서 다시 하고, 앞의 답과 새 답이 함께 보임', async () => {
    const { id } = await t.give('짐 목록 만들어 줘', { room: ROOM });
    await open(t, '짐 목록 만들기');
    await t.sees(line('짐을 열 줄로 적었어요'));
    await tell(t, '책은 빼 줘');
    await t.sees(line('책을 빼고 아홉 줄로'), 40);
    await t.sees(line('책은 빼 줘'));
    await t.sees(line('짐을 열 줄로 적었어요'));
    if ((await t.threads()).length !== 1) throw Error('새 스레드가 생겼어요');
    await t.until(async () => (await mine(t, id)).phase === 'done', '보고 있는데 새 결과로 남아 있어요');
  });
  await t.check('도는 동안 이어서 말하면: 하던 것을 마친 뒤 이어서 하고, 답이 차례로 보임', async () => {
    const { id } = await t.give('이삿짐 회사 찾아 줘', { want: 'run', room: ROOM });
    await open(t, '이삿짐 회사 찾기');
    await tell(t, '전화번호도 붙여 줘');
    await t.sees(line('전화번호도 붙여 줘'));
    await t.sees(line('회사 셋을 찾았어요'), 40);
    await t.sees(line('전화번호 셋을 붙였어요'), 40);
    await t.until(async () => (await mine(t, id)).phase === 'done', '끝났는데 상태가 달라요');
    const words = await t.text('#messages');
    if (words.indexOf('회사 셋을') > words.indexOf('전화번호 셋을')) throw Error('답의 차례가 뒤바뀌었어요');
  });
}

async function failing(t) {
  await t.check('실패하면: 내 차례로 올라오고 까닭을 보여 주며, 이어서 말하거나 결과 카드의 다시 하기를 누르면 다시 함', async () => {
    const { id } = await t.give('방 크기 재 줘', { want: 'me', room: ROOM });
    if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
    await t.press('#tree ' + does('project', { p: ROOM }));
    await t.press('#messages [id^="turn-job:"] [data-do=look][aria-label="방 크기 재기 옆에서 보기"]');
    await t.same(() => t.text('#beside-head b'), '방 크기 재기', '실패한 스레드가 옆에 열리지 않아요');
    await t.same(() => t.text('#messages h1'), ROOM, '옆에서 보기가 프로젝트 대화를 닫았어요');
    await t.press('#beside-head ' + does('beside-back'));
    await t.press('#messages [id^="turn-job:"] [data-do=thread][aria-label="방 크기 재기 열기"]');
    await t.same(() => t.text('#beside-head b'), '방 크기 재기', '물어본 스레드가 열리지 않아요');
    await t.same(() => t.text('#messages h1'), ROOM, '프로젝트 대화를 벗어났어요');
    await t.press('#beside-head ' + does('beside-big'));
    await t.same(() => t.text('#messages h1'), '방 크기 재기', '물어본 스레드로 이동하지 않아요');
    await t.sees('#decision .tc[data-ref] >> text=끝내지 못했어요');
    await t.sees(/도면 파일을 읽지 못했어요/);
    await tell(t, '다시 재 줘');
    await t.sees(line('방 셋을 다시 쟀어요'), 40);
    await t.gone('#decision .tc[data-ref] >> text=끝내지 못했어요');
    await t.until(async () => (await mine(t, id)).phase === 'done', '다시 했는데 내 차례에 남아 있어요');
    t.acts([{ when: '방 크기', do: [{ end: '요약: 이번에는 도면도 읽었어요.\n파일: 없음' }] }, ...WORK]);
    await t.press('#messages .rc [data-rc^="next:"]:has-text("다시 하기")');
    await t.sees(line('이번에는 도면도 읽었어요'), 40);
  });
}

async function shapes(t) {
  await t.check('답에 표와 코드가 있으면: 표와 코드 칸으로 보이고, 코드 복사를 누르면 그 코드가 그대로 복사됨', async () => {
    await t.give('치수 표 보여 줘', { room: ROOM });
    await open(t, '치수 표 만들기');
    await t.outside(() => t.press('#messages .rc a:has-text("치수 안내")'), /example\.com\/chart/);
    await t.press('#messages .rc [aria-label="코드 복사"]');
    await t.sees('#messages .rc >> text=복사됨');
    await beside(t);
    await t.press('#output button:text-is("작업 설명 보기")');
    await t.sees('#inspect table >> text=거실');
    await t.sees('#inspect a[href="https://example.com/chart"]');
    await t.outside(() => t.press('#inspect a[href="https://example.com/chart"]'), /example\.com\/chart/);
    await t.press('#inspect [aria-label="코드 복사"]');
    await t.sees('#inspect >> text=복사됨');
    await t.same(() => t.page.evaluate(() => navigator.clipboard.readText()), 'echo 거실 4.2', '복사된 글이 코드와 달라요');
  });
}

async function together(t) {
  await t.check('둘을 잇달아 맡기면: 함께 돌고 저마다 끝남', async () => {
    const two = ['가구 배치 그리기', '버릴 것 고르기'];
    for (const text of ['함께 하나', '함께 둘']) await t.post('/capture', { text, room: ROOM, from: 'windows' });
    const phases = async () => two.map(name => names.find(l => l.title === name)?.phase);
    let names = [];
    await t.until(async () => (names = await t.threads(), (await phases()).every(p => p === 'run')), '함께 돌지 않아요', 30);
    await t.until(async () => (names = await t.threads(), (await phases()).every(p => p === 'new')), '둘 다 끝나지 않아요', 40);
    for (const name of two) await t.sees(leaf(name) + ' .state[data-state=new]');
  });
}

async function stopped(t) {
  await t.check('그만둔 일의 미리보기 › 세부 내용: 맡긴 말이 창에 나오고, Esc 로 닫힘', async () => {
    const words = '페인트 색 골라 줘', row = await t.give(words, { want: 'run', room: ROOM });
    await panel(t, row, 'preview', true);
    await t.sees('#output >> text=결과 대기 중');
    await t.post(`/jobs/${row.steps[0].job}/cancel`, {});
    await t.sees('#inspect-now >> text=취소됨');
    await t.sees('#output >> text=아직 결과가 없어요');
    await t.press('#output ' + does('details'));
    await t.sees(`#dialog-body >> text=${words}`);
    await t.keys('Escape');
    await t.gone('#layer .sheet');
  });
}

async function waking(t) {
  await t.check('일이 도는 동안 plop 을 껐다 켜면: 그 일이 이어져 끝나고 앞의 대화도 그대로 있음', async () => {
    const { id } = await t.give('밤새 주소 바꿀 곳 찾아 줘', { want: 'run', room: ROOM });
    const had = (await t.threads()).length;
    await t.restart();
    await t.press('#rail ' + does('main'));
    await t.sees(leaf('주소 바꿀 곳 찾기'));
    if ((await t.threads()).length !== had) throw Error('껐다 켜니 스레드 수가 달라졌어요');
    await t.phase(id, 'new', 50);
    await open(t, '주소 바꿀 곳 찾기');
    await t.sees(line('주소 바꿀 곳 여섯이에요'));
    await open(t, '짐 목록 만들기');
    await t.sees(line('책을 빼고 아홉 줄로'));
  }, { seconds: 120 });
}
