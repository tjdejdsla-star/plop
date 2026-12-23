// 좁은 창의 메모: 적기, 네 칸, 읽어 보기, 덧붙이기, 고치기, 맡기기, 보관과 삭제, plop 이 찾아 온 것.
import { readFileSync } from 'node:fs';
import { act, goTab, PANE, SMALL, TOAST } from '../narrow.mjs';

export const title = '좁은 창: 메모';
export const size = SMALL;
const FIELD = `${PANE} [data-in=memo]`;
const row = words => `${PANE} .memo .row:has-text("${words}")`;
const seg = v => `${PANE} ${act('mseg', v)}`;
const one = (a, id) => `${PANE} [data-act="mact"][data-a="${a}"]` + (id ? `[data-id="${id}"]` : '');
/// AI 가 메모 하나를 읽고 적는 생각.
const thinks = (words, more = {}) => {
  const json = { gist: `${words}: 읽고 적은 생각이에요.`, line: `${words} 한 줄 생각`, where: '아직 없어요', cost: '10분쯤', block: '없어요', step: `${words} 자료 모으기`, act: '자료 모으기', read: 'all', ...more };
  return { when: `(직접 적은 메모:\\n|주소: )${words}`, json, talk: JSON.stringify(json) };   // 파일이 붙은 메모는 짧은 물음이 아니라 대화로 묻는다
};
const PAPER = { name: '치수.txt', mimeType: 'text/plain', buffer: Buffer.from('가로 120') };
const FOUND = [
  { kind: '글', topic: '캠핑', title: '비 오는 날 텐트 치기', url: 'https://example.com/tent', why: '주말 캠핑에 바로 쓸 수 있어요', apply: '비 올 때 챙길 것 적기' },
  { kind: '도구', topic: '캠핑', title: '짐 목록 만드는 표', url: 'https://example.org/list', why: '빠뜨린 짐이 없는지 볼 수 있어요', apply: '짐 목록 표로 만들기' },
];
const SCRIPT = [
  thinks('벽지', { reply: '흰색이면 작은 방도 넓어 보여요', line: '흰 벽지가 어울려요' }), thinks('우유'), thinks('화분'), thinks('책장'), thinks('커튼'), thinks('치수'),
  { when: '제안 찾기', talk: JSON.stringify({ items: FOUND }) },
  { when: /책장|캠핑|커튼/, plan: { title: '자료 모으기' }, do: [{ end: '요약: 모아 뒀어요.\n파일: 없음' }] },
];
const memoOf = async (t, words) => (await t.get('/memos?state=all')).items.find(m => m.title.includes(words));

export async function run(t) {
  await t.start();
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
  const { line } = await t.until(async () => { const m = await memoOf(t, words); return m?.line && m.state !== 'reading' && m; }, `plop 이 생각을 적지 않아요: ${words}`, 25);
  await t.sees(`${row(words)} >> text=${line}`, 15);   // 화면은 읽는 중인 메모를 9초마다 다시 묻는다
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
  await t.sees(`${PANE} .mm h2:has-text("${words}")`);
}
async function more(t, name) {
  await t.press(`${PANE} ${act('more')}`);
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
  await t.check('메모 적기: 목록에 생기고, plop 이 읽은 한 줄이 그 아래에 적힘', async () => {
    await jot(t, '우유 사기');
    await jot(t, '벽지 고르기');
  });
  await t.check('메모에 붙이기: + 로 파일을 붙이고 ↑ 단추로 적으면 그 파일이 메모에 남음', async () => {
    await goTab(t, 'memo');
    await t.press(`${PANE} ${act('quick')}`);
    await attach(t, 'memo');
    await t.write(FIELD, '치수 적은 종이');
    await t.press(`${PANE} ${act('send', 'memo')}`);
    await t.until(async () => JSON.stringify(await memoOf(t, '치수 적은 종이') ?? '').includes(PAPER.name), '붙인 파일이 메모에 없어요', 20);
  });
  await t.check('메모의 네 칸: 누른 칸이 켜지고, 빈 칸에는 무엇이 모이는지 적혀 있음', async () => {
    await goTab(t, 'memo');
    for (const [v, words] of [['sug', /새로 찾아 온 것이 없어요/], ['applied', /아직 적용한 메모가 없어요/], ['folded', /보관한 메모가 없어요/]]) {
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
  await t.check('생각 덧붙이기: 덧붙인 말 아래에 plop 의 답이 이어짐', async () => {
    await open(t, '벽지 고르기');
    await attach(t, 'note');
    await t.write(`${PANE} [data-in^="note:"]`, '작은 방이라 흰색이 좋겠어');
    await t.press(`${PANE} .mm .snd`);
    await t.sees(`${PANE} .mt-me >> text=작은 방이라 흰색이 좋겠어`);
    await t.sees(`${PANE} .mt-re >> text=흰색이면 작은 방도 넓어 보여요`, 20);
    const at = t.told('chat').at(-1).told.match(/- 문서: (.+)/)?.[1];
    if (!at || readFileSync(at, 'utf8') !== String(PAPER.buffer)) throw Error('AI 가 받은 파일이 붙인 것과 달라요: ' + at);
  });
}

async function editing(t) {
  await t.check('메모 고치기: 취소하면 그대로, 저장하면 제목과 글이 바뀜', async () => {
    const field = kind => `${PANE} [data-ed^="${kind}:"]`;
    await open(t, '우유 사기');
    await more(t, '고치기');
    await t.write(field('met'), '두유 사기');
    await t.press(`${PANE} .medit ${act('medit')} >> text=취소`);
    await t.sees(`${PANE} .mm h2:has-text("우유 사기")`);
    await more(t, '고치기');
    await t.write(field('met'), '우유 두 통 사기');
    await t.write(field('meb'), '우유 두 통, 저지방으로');
    await t.press(`${PANE} .medit ${act('medit', 'ok')}`);
    await t.sees(`${PANE} .mm h2:has-text("우유 두 통 사기")`);
    await t.sees(`${PANE} .mm .say >> text=우유 두 통, 저지방으로`);
    await t.until(async () => JSON.stringify(await memoOf(t, '우유 두 통')).includes('저지방으로'), '고친 글이 남지 않았어요');
  });
}

async function putting(t) {
  await t.check('메모 보관: 목록으로 돌아와 그 줄이 빠지고, 알림의 되돌리기로 다시 나옴', async () => {
    await jot(t, '화분 물 주기');
    await open(t, '화분 물 주기');
    await more(t, '보관');
    await t.gone(row('화분 물 주기'));
    await t.sees(row('벽지 고르기'));
    await t.press(`${TOAST} >> text=되돌리기`);
    await t.until(async () => (await memoOf(t, '화분')).state === 'kept', '되돌려지지 않았어요');
    await t.sees(row('화분 물 주기'), 12);
  });
  await t.check('보관 칸: 보관한 메모가 있고, 다시 담기를 누르면 담아 둠으로 돌아옴', async () => {
    await open(t, '화분 물 주기');
    await more(t, '보관');
    await t.until(async () => (await memoOf(t, '화분')).state === 'folded', '보관되지 않았어요');
    await goTab(t, 'memo');
    await t.press(seg('folded'));
    await t.press(row('화분 물 주기'));
    await t.press(one('unfold'));
    await t.until(async () => (await memoOf(t, '화분')).state === 'kept', '다시 담기지 않았어요');
  });
  await t.check('보관 칸의 모두 지우기: 한 번 더 묻고, 지우면 비워짐', async () => {
    await goTab(t, 'memo');
    await t.press(seg('kept'));
    await open(t, '화분 물 주기');
    await more(t, '보관');
    await goTab(t, 'memo');
    await t.press(seg('folded'));
    await t.sees(row('화분 물 주기'));
    await t.press(`${PANE} .mfbar button`);
    await t.press(`${PANE} ${act('mclr', 'no')}`);
    await t.sees(row('화분 물 주기'));
    await t.press(`${PANE} .mfbar button`);
    await t.press(`${PANE} ${act('mclr', 'ok')}`);
    await t.gone(row('화분 물 주기'));
    await t.until(async () => !(await memoOf(t, '화분')), '지워지지 않았어요');
  });
}

async function handing(t) {
  await t.check('메모 줄 오른쪽 클릭: 내일 알려 주기와 알림 취소, 자료 모으기, 삭제가 그 메모에 되고, 삭제는 되돌릴 수 있음', async () => {
    const choose = async name => {
      await goTab(t, 'memo');
      await t.press(row('커튼 재기'), { button: 'right' });
      await t.press(`#ctx button >> text=${name}`);
    };
    const now = () => memoOf(t, '커튼 재기');
    await jot(t, '커튼 재기');
    await choose('내일 알려 주기');
    await t.until(async () => (await now()).remind, '알림이 붙지 않아요');
    await choose('알림 취소');
    await t.until(async () => !(await now()).remind, '알림이 떨어지지 않아요');
    await choose('자료 모으기');
    await t.until(async () => (await now()).state === 'applied', '맡겨지지 않아요');
    await goTab(t, 'memo');
    await t.press(seg('applied'));
    // 맡긴 스레드의 이름은 조금 뒤에 온다. 그 앞에 연 메뉴에는 "스레드 보기" 가 없어서 닫고 다시 연다
    const again = async name => {
      await t.until(async () => {
        await t.press(row('커튼 재기'), { button: 'right' });
        await t.sees('#ctx');
        return await t.count(`#ctx button >> text=${name}`) || void await t.keys('Escape');
      }, `메뉴에 없어요: ${name}`);
      await t.press(`#ctx button >> text=${name}`);
    };
    await again('스레드 보기');
    await t.sees(`${PANE} .th-pg`);
    await goTab(t, 'memo');
    await again('적용 되돌리기');
    await t.until(async () => (await now()).state === 'kept', '적용이 되돌려지지 않아요');
    await t.press(seg('kept'));
    await t.press(row('커튼 재기'), { button: 'right' });
    await t.press('#ctx button >> text=삭제');
    await t.gone(row('커튼 재기'));
    await t.press(`${TOAST} >> text=되돌리기`);
    await t.until(now, '되살아나지 않아요');
  });
  await t.check('내일 알려 주기: 알림이 붙고, 알림 취소를 누르면 떨어짐', async () => {
    await jot(t, '책장 정리');
    await open(t, '책장 정리');
    await t.press(one('remind'));
    await t.press(one('unremind'));
    await t.sees(one('remind'));
    await t.until(async () => !(await memoOf(t, '책장')).remind, '알림이 거둬지지 않았어요');
  });
  await t.check('plop 이 지은 단추로 맡기기: 읽던 메모가 그대로 있고, 스레드 보기로 그 대화가 열리고, 되돌릴 수 있음', async () => {
    await open(t, '책장 정리');
    await t.press(one('apply'));
    await t.until(async () => (await memoOf(t, '책장')).state === 'applied', '맡겨지지 않았어요');
    await t.sees(`${PANE} .mm h2:has-text("책장 정리")`);
    await t.press(one('open'), { timeout: 15000 });
    await t.sees(`${PANE} .th-pg`);
    await t.press(`${PANE} ${act('back')}`);
    await t.press(one('unapply'));
    await t.until(async () => (await memoOf(t, '책장')).state === 'kept', '적용이 되돌려지지 않았어요');
  });
}

async function finding(t) {
  await t.check('찾아 온 것의 지금 찾아보기: 찾은 자료가 목록에 생김', async () => {
    await t.give('주말 캠핑 준비물 정리해 줘');
    await goTab(t, 'memo');
    await t.press(seg('sug'));
    await t.press(`${PANE} ${act('sugrun')}`);
    for (const f of FOUND) await t.sees(row(f.title), 25);
  });
  await t.check('찾아 온 것: 담으면 메모가 되고, 관심 없음은 되돌릴 수 있음', async () => {
    await goTab(t, 'memo');
    await t.press(seg('sug'));
    await t.press(row(FOUND[0].title));
    await t.sees(`${PANE} >> text=${FOUND[0].why}`);
    await t.press(`${PANE} ${act('back')}`);
    await t.press(row(FOUND[0].title));
    await t.outside(() => t.press(`${PANE} ${act('url')}`), /example\.com\/tent/);
    await t.press(`${PANE} [data-act="sug"][data-a="keep"]`);
    await t.until(async () => (await memoOf(t, FOUND[0].title))?.url === FOUND[0].url, '메모가 되지 않았어요');
    await goTab(t, 'memo');
    await t.press(seg('sug'));
    await t.press(row(FOUND[1].title));
    await t.press(`${PANE} [data-act="sug"][data-a="hide"]`);
    await goTab(t, 'memo');
    await t.gone(row(FOUND[1].title));
    await t.press(`${PANE} ${act('sughid')}`);
    await t.press(`${PANE} .mhid .hrow button`);
    await t.sees(row(FOUND[1].title));
  });
}
