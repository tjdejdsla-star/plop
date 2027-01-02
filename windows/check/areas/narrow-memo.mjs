// 좁은 창의 메모: 적기, 세 칸, 읽어 보기, 덧붙이기, 고치기, 맡기기, 지난 것과 휴지통, 찾아온 카드 넘기기.
import { readFileSync } from 'node:fs';
import { act, fits, goTab, PANE, SMALL, TOAST } from '../narrow.mjs';
import { hour } from '../plop.mjs';
import { asks } from './memo.mjs';

export const title = '좁은 창: 메모';
export const size = SMALL;
const FIELD = `${PANE} [data-in=memo]`;
const row = words => `${PANE} :is(.dg-tile, .dg-row):has-text("${words}")`;
const seg = v => `${PANE} ${act('mseg', v)}`;
const dig = (k, more = '') => `${PANE} [data-act=dig][data-k="${k}"]${more}`;
const TITLE = words => `${PANE} .dg-one h2:has-text("${words}")`;
const CARD = `${PANE} .dg-card:not([inert])`;
/// AI 가 메모 하나를 읽고 적는 생각.
const thinks = (words, more = {}) => {
  const json = { gist: `${words}: 읽고 적은 생각이에요.`, line: `${words} 한 줄 생각`, where: '아직 없어요', cost: '10분쯤', block: '없어요', step: `${words} 자료 모으기`, act: '자료 모으기', read: 'all', ...more };
  return { when: `(직접 적은 메모:\\n|주소: )${words}`, json, talk: JSON.stringify(json) };   // 파일이 붙은 메모는 짧은 물음이 아니라 대화로 묻는다
};
const PAPER = { name: '치수.txt', mimeType: 'text/plain', buffer: Buffer.from('가로 120') };
const FOUND = [
  { kind: '글', topic: '캠핑', title: '비 오는 날 텐트 치기', url: 'https://example.com/tent', sum: '비가 올 때 텐트를 치는 차례예요', why: '주말 캠핑에 바로 쓸 수 있어요', apply: '비 올 때 챙길 것 적기' },
  { kind: '도구', topic: '캠핑', title: '짐 목록 만드는 표', url: 'https://example.org/list', sum: '짐을 적어 두는 표예요', why: '빠뜨린 짐이 없는지 볼 수 있어요', apply: '짐 목록 표로 만들기' },
];
/// plop 이 뒤에서 자료를 읽고 내 일에 대어 본 답.
const fitted = f => {
  const points = [{ t: '지금은', d: '짐을 머리로만 챙겨요' }, { t: '써 보면', d: '적어 둔 것을 보며 챙겨요' }];
  const more = ['바람이 불면 어떻게 하나요', '몇 명까지 되나요'];
  return { when: `자료 대어 보기\\][\\s\\S]*제목: ${f.title}`, talk: JSON.stringify({ ...f, one: `${f.title} 한 줄 이야기`, points, act: '만들어 보기', gets: '적어 둔 목록이 생겨요', more, fit: 60 }) };
};
const SCRIPT = [
  asks('작은 방이라', '흰색이면 작은 방도 넓어 보여요.'), asks('비싸?', '한 롤에 만 원쯤이에요.' + '\n방마다 창과 문을 빼고 벽지를 재 보세요.'.repeat(14)), thinks('벽지'), thinks('우유'), thinks('화분'), thinks('책장'), thinks('커튼'), thinks('치수'),
  ...FOUND.map(fitted),
  { when: '자료 이어 보기', talk: JSON.stringify({ sum: '바람을 등지고 치면 돼요', points: [], why: '', url: '', source: '' }) },
  { when: '제안 찾기', talk: JSON.stringify({ items: FOUND }) },
  { when: /책장|캠핑|커튼/, plan: { title: '자료 모으기' }, do: [{ end: '요약: 모아 뒀어요.\n파일: 없음' }] },
];
const memoOf = async (t, words) => (await t.get('/memos?state=all')).items.find(m => m.title.includes(words));

export async function run(t) {
  await t.start({ config: { suggest: { on: true, at: '23:59' } } });   // 찾아온 것 칸은 찾아오기를 켜 두었을 때만 있다
  await t.post('/dig/settings', { art: 'solid' });   // 이 차례에서는 그림을 켠 메모도 눌러 본다.
  t.acts(SCRIPT);
  await writing(t);
  await reading(t);
  await editing(t);
  await putting(t);
  await handing(t);
  await finding(t);
}

async function jot(t, words) {
  await goTab(t, 'memo');
  await t.press(seg('kept'));
  if (!(await t.count(FIELD))) await t.press(`${PANE} ${act('quick')}`);
  await t.write(FIELD, words);
  await t.keys('Enter');
  await t.until(async () => { const m = await memoOf(t, words); return m?.line && m.state !== 'reading' && m; }, `plop 이 생각을 적지 않아요: ${words}`, 25);
  await t.gone(`${row(words)} .dg-ring`, 15);   // 화면은 읽는 중인 메모를 9초마다 다시 묻는다
  await t.sees(row(words));
}
async function attach(t, to) {
  await t.press(`${PANE} [data-act=attachment][data-v^="${to}"]`);
  const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.press('.media-menu button >> text=파일 선택')]);
  await chooser.setFiles(PAPER);
  await t.sees(`${PANE} .picked`);
}
async function open(t, words) {
  await goTab(t, 'memo');
  await t.press(row(words));
  await t.sees(TITLE(words));
}
async function more(t, name) {
  await t.press(dig('menu'));
  await t.press(`#ctx button >> text=${name}`);
}

async function writing(t) {
  await t.check('메모의 +: 적는 칸이 나오고, 다시 누르면 들어감', async () => {
    await goTab(t, 'memo');
    await t.press(`${PANE} ${act('quick')}`);
    await t.sees(FIELD);
    await t.press(`${PANE} ${act('quick')}`);
    await t.gone(FIELD);
  });
  await t.check('메모 적기: 저장한 것에 생기고, plop 이 읽는 동안의 표시가 걷힘', async () => {
    await jot(t, '우유 사기');
    await jot(t, '벽지 고르기');
  });
  await t.check('저장한 것의 카드와 목록에 같은 자료가 보이고 원래 보기로 돌아옴', async () => {
    const switcher = dig('kept-view');
    const list = PANE + ' .dg-row:has-text("벽지 고르기")', grid = PANE + ' .dg-tile:has-text("벽지 고르기")';
    await t.sees(row('벽지 고르기'));
    const fromList = await t.count(list);
    await t.press(switcher);
    await t.sees(fromList ? grid : list);
    await t.press(switcher);
    await t.sees(fromList ? list : grid);
  });
  await t.check('메모에 붙이기: + 로 파일을 붙이고 ↑ 단추로 적으면 그 파일이 메모에 남고, 누르면 열림', async () => {
    await goTab(t, 'memo');
    await t.press(`${PANE} ${act('quick')}`);
    await attach(t, 'memo');
    await t.write(FIELD, '치수 적은 종이');
    await t.press(`${PANE} ${act('send', 'memo')}`);
    await t.until(async () => JSON.stringify(await memoOf(t, '치수 적은 종이') ?? '').includes(PAPER.name), '붙인 파일이 메모에 없어요', 20);
    await open(t, '치수 적은 종이');
    const { url } = (await t.get('/dig')).kept.find(d => d.title.includes('치수')).files[0];
    await t.outside(() => t.press(`${PANE} ${act('url')}`), new RegExp(url.replace(/[.?*+()[\]]/g, '\\$&')));
  });
  await t.check('메모의 세 칸: 누른 칸이 켜지고, 빈 칸에는 무엇이 모이는지 적혀 있음', async () => {
    await goTab(t, 'memo');
    for (const [v, words] of [['found', /아직 찾아온 것이 없어요/], ['installed', /아직 적용한 것이 없어요/]]) {
      await t.press(seg(v));
      await t.sees(words);
      await t.gone(row('우유 사기'));
    }
    await t.press(seg('kept'));
    await t.sees(row('우유 사기'));
  });
}

async function reading(t) {
  await t.check('메모 누르기: plop 의 생각이 보이고, 뒤로 누르면 목록으로 돌아옴', async () => {
    await open(t, '우유 사기');
    await t.sees(/우유: 읽고 적은 생각이에요/);
    await t.sees(/우유 자료 모으기/);
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(row('우유 사기'));
  });
  await t.check('이 자료에 대해 묻거나 시키기: 물은 말 아래에 plop 의 답이 물방울 말풍선으로 이어짐', async () => {
    await open(t, '벽지 고르기');
    await attach(t, 'note');
    await t.write(`${PANE} [data-in^="note:"]`, '작은 방이라 흰색이 좋겠어');
    await t.press(`${PANE} .dg-one .snd`);
    await t.sees(`${PANE} .dig-chat .dig-me >> text=작은 방이라 흰색이 좋겠어`);
    await t.sees(`${PANE} .dig-chat .dig-re >> text=흰색이면 작은 방도 넓어 보여요`, 20);
    const at = t.told('chat').findLast(l => l.text.includes('흰색이 좋겠어')).text.match(/붙인 것.*?문서 ([^,\n]+)/)?.[1];
    if (!at || readFileSync(at, 'utf8') !== String(PAPER.buffer)) throw Error('AI 가 받은 파일이 붙인 것과 달라요: ' + at);
  });
  await t.check('나눈 대화: 다시 열면 접혀 있고, 버튼으로 펴고 접으며, 위와 아래로 가는 버튼이 그 끝으로 데려감', async () => {
    await open(t, '벽지 고르기');
    await t.gone(`${PANE} .dig-chat`);
    await t.press(dig('talk'));
    await t.write(`${PANE} [data-in^="note:"]`, '비싸?');
    await t.press(`${PANE} .dg-one .snd`);
    await t.sees(`${PANE} .dig-re >> text=한 롤에 만 원쯤이에요`, 20);
    const box = t.page.locator(`${PANE} .dg-one .bd`);
    await t.press(dig('up'));
    await t.same(() => box.evaluate(b => b.scrollTop), 0, '맨 위로 가지 않아요');
    await t.press(dig('down'));
    await t.until(() => box.evaluate(b => b.scrollHeight - b.clientHeight - b.scrollTop < 2), '맨 아래로 가지 않아요');
    await t.press(dig('talk'));
    await t.gone(`${PANE} .dig-chat`);
  });
}

async function editing(t) {
  await t.check('메모 고치기: 취소하면 그대로, 저장하거나 제목에서 Enter 를 누르면 바뀜', async () => {
    const field = kind => `${PANE} [data-ed^="${kind}:"]`;
    await open(t, '우유 사기');
    await more(t, '고치기');
    await t.write(field('met'), '두유 사기');
    await t.press(dig('edit-no'));
    await t.sees(TITLE('우유 사기'));
    await more(t, '고치기');
    await t.write(field('met'), '우유 두 통 사기');
    await t.write(field('meb'), '우유 두 통, 저지방으로');
    await t.press(dig('edit-yes'));
    await t.sees(TITLE('우유 두 통 사기'));
    await t.sees(`${PANE} .dg-mine >> text=우유 두 통, 저지방으로`);
    await t.until(async () => JSON.stringify(await memoOf(t, '우유 두 통')).includes('저지방으로'), '고친 글이 남지 않았어요');
    await more(t, '고치기');
    await t.write(field('met'), '우유 세 통 사기');
    await t.keys('Enter');
    await t.sees(TITLE('우유 세 통 사기'));
  });
}

async function putting(t) {
  await t.check('지난 자료로 옮기기: 목록으로 돌아와 그 메모가 빠지고, 알림의 되돌리기로 다시 나옴', async () => {
    await jot(t, '화분 물 주기');
    await open(t, '화분 물 주기');
    await more(t, '지난 자료로 옮기기');
    await t.gone(row('화분 물 주기'));
    await t.sees(row('벽지 고르기'));
    await t.press(`${TOAST}[data-note=undo] button[aria-label="되돌리기"]`);
    await t.sees(row('화분 물 주기'), 12);
  });
  await t.check('지난 자료 보기: 넘긴 메모가 있고, 다시 꺼내기를 누르면 저장한 것으로 돌아옴', async () => {
    await open(t, '화분 물 주기');
    await more(t, '지난 자료로 옮기기');
    await t.gone(row('화분 물 주기'));
    await t.press(dig('past'));
    await t.press(row('화분 물 주기'));
    await t.press(dig('front'));
    await goTab(t, 'memo');
    await t.sees(row('화분 물 주기'), 12);
  });
  await t.check('버리기: 목록에서 빠져 휴지통에 들어가고, 복구를 누르면 돌아옴', async () => {
    await open(t, '화분 물 주기');
    await more(t, '버리기');
    await t.gone(row('화분 물 주기'));
    await t.press(dig('bin'));
    await t.sees(row('화분 물 주기'));
    await t.press(`${row('화분 물 주기')} [data-k=back]`);
    await t.gone(row('화분 물 주기'));
    await goTab(t, 'memo');
    await t.sees(row('화분 물 주기'), 12);
  });
}

async function handing(t) {
  await t.check('메모 오른쪽 클릭: 열기, 내일 알려 주기, 알릴 때 바꾸기, 알리지 않기, 버리기가 그 메모에 되고, 버린 것은 되돌릴 수 있음', async () => {
    const choose = async name => {
      await goTab(t, 'memo');
      await t.press(row('커튼 재기'), { button: 'right' });
      await t.press(`#ctx button >> text=${name}`);
    };
    const now = () => memoOf(t, '커튼 재기');
    await jot(t, '커튼 재기');
    await choose('열기');
    await t.sees(TITLE('커튼 재기'));
    await choose('내일 알려 주기');
    await t.until(async () => (await now()).remind, '알림이 붙지 않아요');
    const sched = async () => (await now()).remind?.sched;   // 옮기는 사이에 읽으면 잠깐 비어 있다
    for (const when of [...(hour() < 19 ? ['오늘 저녁'] : []), '다음 주 월요일', '내일 아침']) {
      const was = await sched();
      await choose('알림 바꾸기');
      await t.press(`#ctx button >> text=${when}`);
      await t.until(async () => ![was, undefined].includes(await sched()), `${when} 로 옮겨지지 않았어요`);
    }
    await choose('알림 바꾸기');
    await t.press('#ctx button >> text=알리지 않기');
    await t.until(async () => !(await now()).remind, '알림이 떨어지지 않아요');
    await choose('버리기');
    await t.gone(row('커튼 재기'));
    await t.press(`${TOAST}[data-note=undo] button[aria-label="되돌리기"]`);
    await t.until(now, '되살아나지 않아요');
  });
  await t.check('plop 이 지은 단추로 맡기기: 스레드 보기로 그 대화가 열리고, 되돌릴 수 있음', async () => {
    await jot(t, '책장 정리');
    await open(t, '책장 정리');
    await t.press(dig('do'));
    await t.until(async () => (await memoOf(t, '책장')).state === 'applied', '맡겨지지 않았어요');
    await t.sees(`${PANE} ${act('thread')}`, 15);
    await t.sees(TITLE('책장 정리'));
    await t.press(`${PANE} ${act('thread')}`);
    await t.sees(`${PANE} .th-pg`);
    await t.press(`${PANE} ${act('back')}`);
    await more(t, '맡기기 취소');
    await t.until(async () => (await memoOf(t, '책장')).state === 'kept', '되돌려지지 않았어요');
  });
}

async function finding(t) {
  const found = async () => (await t.get('/dig')).found;
  await t.check('찾아온 것의 새로 찾기: 찾는 중과 몇 개를 찾았는지가 보이고, 찾은 자료가 카드로 나옴', async () => {
    await t.give('주말 캠핑 준비물 정리해 줘');
    await goTab(t, 'memo');
    await t.press(seg('found'));
    await t.press(dig('find'));
    await t.sees(`${PANE} .hunt-lens`, 3);
    await t.sees(/새 자료 \d+개를 찾았어요/, 25);
    await t.sees(CARD);
    await t.same(async () => (await found()).length, FOUND.length, '찾은 자료의 수가 달라요');
  });
  await t.check('메모의 단추: 창을 좁히고 넓혀도 넘치거나 두 줄로 갈라지지 않음', async () => {
    await fits(t, CARD, [390, 768]);
    await t.press(`${CARD} .dg-art`);
    await fits(t, `${PANE} .dg-one`, [390, 768]);
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(CARD);
  });
  await t.check('찾아온 카드: 누르면 자세히 열리고, 더 알아볼 수 있음. 담으면 메모가 되며 다음 장이 나오고, 버리면 휴지통에 들어가고 되돌릴 수 있음', async () => {
    await t.until(async () => (await found()).every(f => JSON.stringify(f).includes('바람이 불면')), '찾은 자료를 미리 읽지 않았어요', 20);
    const [a, b] = await found();
    await t.sees(`${CARD}:has-text("${a.title}")`);
    await t.press(`${CARD} .dg-art`);
    await t.sees(TITLE(a.title));
    await t.sees(`${PANE} .dg-one >> text=${a.one}`);
    await t.gone(dig('ask'));
    await t.press(dig('deep'));
    await t.press(dig('ask'));
    await t.sees(`${PANE} .dg-more >> text=바람을 등지고 치면 돼요`, 20);
    await t.outside(() => t.press(`${PANE} .dg-links [data-k=url]`), new RegExp(new URL(a.url).host));
    await t.press(`${PANE} ${act('back')}`);
    await t.press(`${CARD} [data-k=keep]`);
    await t.until(async () => (await memoOf(t, a.title))?.url === a.url, '메모가 되지 않았어요');
    await t.sees(`${CARD}:has-text("${b.title}")`);
    await t.press(`${CARD} [data-k=drop]`);
    await t.until(async () => (await t.get('/dig')).bin.some(d => d.title === b.title), '휴지통에 없어요');
    await t.press(`${TOAST}[data-note=undo] button[aria-label="되돌리기"]`);
    await t.sees(`${CARD}:has-text("${b.title}")`);
    await t.until(async () => (await found()).some(d => d.title === b.title), '되돌려지지 않았어요');
    await t.press(`${CARD} .dg-art`);
    await t.sees(TITLE(b.title));
    await t.press(`${PANE} ${act('back')}`);
  });
  const left = async () => (await found()).filter(d => !d.kept).map(d => d.title);
  await t.check('찾아온 카드 안에서 저장: 보던 글은 그대로 있고, 되돌리면 다시 정할 수 있으며, 돌아가면 그 카드는 없음', async () => {
    const [, b] = await found();
    await t.press(`${CARD}:has-text("${b.title}") .dg-art`);
    await t.press(dig('keep'));
    await t.sees(`${PANE} .dg-gave >> text=저장했어요`);
    await t.until(() => memoOf(t, b.title), '저장되지 않았어요');
    await t.sees(TITLE(b.title));
    await t.press(dig('unkeep'));
    await t.until(async () => !(await memoOf(t, b.title)), '되돌려지지 않았어요');
    await t.press(dig('keep'));
    await t.sees(dig('next'));
    await t.sees(`${PANE} .dg-one >> text=마치기`);   // 남은 카드가 없다
    await t.press(dig('next'));
    await t.sees(/오늘은 여기까지예요/);
    await t.gone(CARD);
    await t.gone(dig('last'));
    await t.sees(dig('find'));
  });
  await t.check('저장한 것의 저장 취소: 찾아온 카드로 돌아오고, 카드 안에서 맡기면 다음 자료로 이어짐', async () => {
    for (const { title } of await found()) {
      await goTab(t, 'memo');
      await t.press(seg('kept'));
      await t.press(row(title), { button: 'right' });
      await t.outside(() => t.press('#ctx button:text-is("원본 열기")'), /example\.(?:org|com)\/(?:tent|list)/);
      await open(t, title);
      await more(t, '저장 취소');
      await t.until(async () => (await left()).includes(title), '찾아온 것으로 돌아오지 않았어요');
    }
    await goTab(t, 'memo');
    await t.press(seg('found'));
    const [a, b] = await left();
    await t.press(`${CARD}:has-text("${a}") .dg-art`);
    await t.press(dig('do'));
    await t.sees(`${PANE} .dg-gave >> text=맡겼어요`);
    await t.sees(TITLE(a));
    await t.sees(`${PANE} ${act('thread')}`, 15);
    await t.press(dig('next'));
    await t.sees(TITLE(b));
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(`${CARD}:has-text("${b}")`);
    await t.gone(`${CARD}:has-text("${a}")`);
  });
}
