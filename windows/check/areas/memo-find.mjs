// 메모의 찾아온 것: 찾기, 넘겨 보기, 더 알아보기, 담기, 버리기, 설치 맡기기, 자료마다 그리는 그림, 설정의 메모.
import { does } from '../hand.mjs';
import { fits } from '../narrow.mjs';
import { open, s3 } from '../settings.mjs';
import { act, binned, headOf, memoOf, more, openMemo, rowOf, standIn, toMemos } from './memo.mjs';

export const title = '메모 찾아온 것';

const FOUND = [
  { kind: '글', topic: '캠핑', title: '비 오는 날 텐트 치기', url: 'https://example.com/tent', one: '젖지 않게 치는 차례', sum: '바닥부터 깔면 젖지 않아요.', points: [{ t: '바닥 먼저', d: '방수포를 텐트보다 작게 깔아요.' }], why: '주말 캠핑에 바로 쓸 수 있어요', more: ['바람이 불면 어떻게 하나요?'], act: '목록 만들기', apply: '비 올 때 챙길 것을 목록으로 만들기' },
  { kind: '도구', topic: '캠핑', title: '짐 목록 만드는 표', url: 'https://example.org/list', why: '빠뜨린 짐이 없는지 볼 수 있어요', act: '설치하기', apply: '짐 목록 도구 설치하기', install: '짐 목록' },
  { kind: '영상', topic: '요리', title: '코펠로 밥 짓기', url: 'https://example.net/rice', why: '캠핑에서 밥 지을 때 좋아요', apply: '밥 짓는 차례를 한 장으로 정리하기' },
];
const [TENT, LIST, RICE] = FOUND.map(f => f.title);
const FINDS = { when: '제안 찾기', talk: JSON.stringify({ items: FOUND }), wait: 1 };
const CUP = { face: -20, above: 20, parts: [{ shape: 'cylinder', r: 0.6, h: 1.2, at: [0, 0, 0.6], color: 'white' }, { shape: 'ring', r: 0.35, w: 0.08, at: [0.75, 0, 0.6], turn: [90, 0, 0], color: 'ink' }] };
const DRAWS = { when: '너는 plop 의 그림 담당이다', json: CUP };
const line = (t, words) => t.page.locator('.dig-row', { hasText: words });
const stage = (t, words) => t.sees(headOf(t, words));
const inBin = async (t, words) => (await t.get('/dig')).bin.some(d => d.title === words);

/// 그 줄을 골라 앞에 꺼낸다.
async function pick(t, words) {
  await toMemos(t, 'found');
  await t.press(line(t, words));
  await stage(t, words);
}

export async function run(t) {
  await t.start();
  await standIn(t);
  await settings(t);
  await t.check('메모 그림은 처음에는 꺼져 있고, 켜면 입체로 찾아옴', async () => {
    const art = async () => (await t.get('/dig')).art;
    await t.same(art, 'none', '설치할 때 그림이 이미 켜져 있어요');
    await open(t, 'memo');
    await t.gone(s3('digart'));
    await t.press(s3('digdraw'));
    await t.same(art, 'solid', '그림이 켜지지 않았어요');
    await t.sees(s3('digart', { v: 'solid' }));
    await t.keys('Escape');
  });
  await finding(t);
  await looking(t);
  await drawing(t);
  await keeping(t);
  await dropping(t);
  await installing(t);
}

async function settings(t) {
  const on = () => t.get('/dig').then(d => d.on);
  await t.check('설정의 메모: 먼저 찾아오기를 켜면 메모에 찾아온 것 칸이 생기고, 끄면 없어짐', async () => {
    await toMemos(t);
    await t.gone(does('me-tab', { k: 'found' }));
    for (const want of [true, false, true]) {
      await open(t, 'memo');
      await t.press(s3('digon'));
      await t.same(on, want, '먼저 찾아오기가 바뀌지 않았어요');
      await t.keys('Escape');
      await toMemos(t);
      await (want ? t.sees(does('me-tab', { k: 'found' })) : t.gone(does('me-tab', { k: 'found' })));
    }
  });
}

async function finding(t) {
  await t.check('새로 찾기: 아직 관심사를 모르면 왜 찾지 않았는지 말해 줌', async () => {
    await toMemos(t, 'found');
    await t.sees(/아직 찾아온 것이 없어요/);
    await t.press(does('me-find'));
    await t.sees(/아직 관심사를 몰라 찾지 않았어요/, 15);
  });
  await t.check('새로 찾기: 돋보기가 밭을 훑다가 몇 개를 찾았는지 말하고, 찾은 자료가 날짜 아래 줄로 생김', async () => {
    t.acts([FINDS, DRAWS]);
    await t.give('주말 캠핑 준비물 정리해 줘');
    await toMemos(t, 'found');
    await t.press(does('me-find'));
    await t.sees(/새 자료를 찾고 있어요/, 3);
    const lens = () => t.page.locator('.dig-end .hunt-lens').evaluate(e => getComputedStyle(e).transform);
    const at = await lens();
    await t.until(async () => await lens() !== at, '찾는 동안 돋보기가 움직이지 않아요');
    await t.sees(/새 자료 \d+개를 찾았어요/, 20);
    for (const f of FOUND) await t.sees(line(t, f.title));
    await t.gone('.dig-end');
    await t.sees('.dig-side h3 >> text=오늘');
  });
}

async function looking(t) {
  await t.check('줄 고르기: 앞에 나온 자료에 한 문장, 꼭 알 것, 자세한 내용, 맡기면 할 일이 처음부터 보임', async () => {
    for (const f of FOUND) {
      await pick(t, f.title);
      for (const words of [f.sum, f.points?.[0].t, f.why].filter(Boolean)) await t.sees('.dig-text >> text=' + words);
      if (f.apply) await t.sees('.dig-note >> text=' + f.apply);
    }
    await t.gone(does('me-open', { k: 'deep' }));
  });
  await t.check('자세히: 자리가 좁으면 접혀 있다가 누르면 그 자리에서 펴지고, 다시 누르면 접힘', async () => {
    await t.size(1024, 768);
    await pick(t, TENT);
    await t.gone('.dig-deep');
    for (const seen of [true, false]) {
      await t.press(does('me-open', { k: 'deep' }));
      await (seen ? t.sees('.dig-deep >> text=' + FOUND[0].why) : t.gone('.dig-deep'));
    }
    await t.size(1440, 900);
  });
  await t.check('메모의 단추: 창을 좁히고 넓혀도 넘치거나 두 줄로 갈라지지 않음', async () => {
    for (const f of [TENT, LIST]) {
      await pick(t, f);
      await fits(t, '.dig-top', [960, 1440]);
      await fits(t, '.dig-stage', [960, 1440]);
    }
  });
  await t.check('화살표로 넘겨 보기: 끝까지 가면 오늘은 여기까지, 마지막 자료 다시 보기를 누르면 돌아옴', async () => {
    const all = await t.page.locator('.dig-row b').allTextContents();
    await pick(t, all[0]);
    for (const next of all.slice(1)) {
      await t.keys('ArrowDown');
      await stage(t, next);
    }
    await t.keys('ArrowDown');
    await t.sees(/오늘은 여기까지예요/);
    await t.press('.dig-end ' + does('memo-one'));
    await stage(t, all.at(-1));
    await t.keys('ArrowUp');
    await stage(t, all.at(-2));
  });
  await t.check('더 알아보기: 누른 자리에서 알아보고 그 자리에 답이 펼쳐짐', async () => {
    const said = { sum: '바람을 등지고 낮게 치면 돼요', points: [{ t: '낮게', d: '폴대를 한 칸 줄여요.' }], why: '', url: 'https://example.com/wind', source: '바람 안내' };
    t.acts([{ when: '자료 이어 보기', talk: JSON.stringify(said), wait: 2 }, DRAWS]);
    await pick(t, TENT);
    await t.press(does('me-ask'));
    await t.sees(/알아보고 있어요/, 3);
    await t.sees('.dig-more >> text=' + said.sum, 20);
    await t.sees('.dig-more >> text=' + said.points[0].d);
    await t.outside(() => t.press('.dig-more ' + does('me-url')), /example\.com\/wind/);
  });
  await t.check('원본 열기: 쓰던 브라우저로 그 자료가 열림', async () => {
    await pick(t, TENT);
    await t.outside(() => t.press('.dig-links ' + does('me-url')), /example\.com\/tent/);
  });
  await t.check('찾기: 찾아온 것도 나오고, 누르면 그것이 열림', async () => {
    await pick(t, RICE);
    await t.press(does('search'));
    await t.write('#query', '텐트');
    await t.press(t.page.locator('#matches ' + does('memo-one'), { hasText: TENT }));
    await stage(t, TENT);
  });
}

async function drawing(t) {
  const shown = (src, why) => t.until(() => t.page.locator('.dig-hero img').evaluate((i, src) => new RegExp(src).test(i.src) && i.complete && i.naturalWidth > 0, src), why, 10);
  await t.check('자료의 그림: AI 가 적은 모양대로 그려서 종류 그림 대신 보여 줌', async () => {
    const own = async () => (await t.get('/dig')).found.find(d => d.pic?.own)?.title;
    await t.until(own, '그림이 그려지지 않아요', 400);   // 다른 일을 느리게 하지 않게 조금씩 그려서 느린 기계에서는 한 장에 4분도 걸린다
    await pick(t, await own());
    await shown('/dig/pic/[0-9a-f]{16}-solid-', '그린 그림이 보이지 않아요');
  }, { seconds: 420 });
  await t.check('설정의 메모: 그림을 선이나 입체로 고르면 자료의 그림도 그 그림체로 바뀜', async () => {
    for (const art of ['line', 'solid']) {
      const one = s3('digart', { v: art });
      await open(t, 'memo');
      await t.press(one);
      await t.same(() => t.attr(one, 'aria-checked'), 'true', '고른 표시가 없어요');
      await t.same(async () => (await t.get('/dig')).art, art, '그림이 바뀌지 않았어요');
      await t.keys('Escape');
      await pick(t, TENT);
      await shown(`-${art}-`, '고른 그림체로 보이지 않아요');
    }
  });
}

async function keeping(t) {
  const gave = words => '.dig-acts .dig-gave >> text=' + words, next = '.dig-acts ' + does('me-next');
  await t.check('저장: 보던 글은 그대로 있고 버튼이 저장했어요로 바뀌며, 다음 자료를 누르면 찾아온 것에서 빠져 저장한 것에만 있음', async () => {
    await pick(t, TENT);
    await t.press('.dig-acts ' + act('keep'));
    await t.sees(gave('저장했어요'));
    await t.sees(line(t, TENT).locator('.dig-check'));
    await t.until(async () => (await memoOf(t, TENT))?.url === FOUND[0].url, '메모가 생기지 않았어요');
    await stage(t, TENT);
    await t.gone('.dig-acts ' + act('drop'));   // 정한 것을 여기서 버릴 수 없다
    await t.keys('Backspace');
    await t.press(next);
    await t.gone(headOf(t, TENT));
    await t.gone(line(t, TENT));
    await toMemos(t);
    await t.sees(rowOf(t, TENT));
    if (await inBin(t, TENT)) throw Error('저장한 것이 버려졌어요');
  });
  await t.check('저장 취소: 저장한 것에서 빠지고 찾아온 것으로 돌아옴', async () => {
    await openMemo(t, TENT);
    await t.outside(() => more(t, '원본 열기'), /example\.com\/tent/);
    await more(t, '저장 취소');
    await t.sees(/저장을 취소했어요/);
    await t.gone(rowOf(t, TENT));
    await toMemos(t, 'found');
    await t.sees(line(t, TENT));
  });
  await t.check('저장한 자리의 되돌리기와 Ctrl+Z: 보던 자료가 그대로 있고 다시 정할 수 있음', async () => {
    await pick(t, RICE);
    for (const undo of [() => t.press('.dig-acts ' + act('unkeep')), () => t.keys('Control+z')]) {
      await t.keys('Enter');
      await t.sees('.dig-acts ' + act('unkeep'));
      await t.until(() => memoOf(t, RICE), '담기지 않았어요');
      await undo();
      await t.until(async () => !(await memoOf(t, RICE)), '되돌려지지 않았어요');
      await stage(t, RICE);
      await t.sees('.dig-acts ' + act('keep'));
    }
  });
  await t.check('Enter 로 이어서 정하기: 한 번에 저장하고 한 번 더 누르면 다음 자료, 다 정하면 오늘은 여기까지와 새로 찾기가 나옴', async () => {
    await pick(t, RICE);
    const all = await t.page.locator('.dig-list > .dig-row b').allTextContents();
    for (const _ of all) {
      await t.keys('Enter');
      await t.sees('.dig-acts ' + act('unkeep'));
      await t.sees(next);
      await t.keys('Enter');
      await t.gone('.dig-acts ' + act('unkeep'));
    }
    await t.sees(/오늘은 여기까지예요/);
    await t.sees('.dig-end ' + does('me-find'));
    await t.gone('.dig-row');
    for (const words of all) {
      await openMemo(t, words);
      await more(t, '저장 취소');
      await t.gone(rowOf(t, words));
    }
  });
}

async function dropping(t) {
  await t.check('Backspace 로 버리고 Ctrl+Z 로 되돌리기: 있던 자리로 돌아옴', async () => {
    await pick(t, RICE);
    const names = () => t.page.locator('.dig-list > .dig-row b').allTextContents().then(l => l.join('|'));
    const before = await names();
    await t.keys('Backspace');
    await t.sees('#toast ' + does('undo'));
    await t.until(() => inBin(t, RICE), '버려지지 않았어요');
    await t.gone(headOf(t, RICE));
    await t.keys('Control+z');
    await stage(t, RICE);
    await t.same(names, before, '있던 자리로 돌아오지 않았어요');
    await t.until(async () => !(await inBin(t, RICE)), '되돌려지지 않았어요');
  });
  await t.check('버리는 사이 앞서 묻던 답이 늦게 와도: 버린 것이 되살아나지 않음', async () => {
    const PAGE = /\/dig$/;
    await t.page.route(PAGE, async r => {
      const old = await r.fetch();
      await t.page.waitForTimeout(900);
      await r.fulfill({ response: old }).catch(() => {});   // 점검이 끝난 뒤에 온 것은 보낼 곳이 없다
    });
    try {
      await pick(t, RICE);
      await t.press('.dig-acts ' + act('drop'));
      await t.gone(line(t, RICE));
      await t.never(() => t.count(line(t, RICE)), '버린 것이 되살아났어요', 3);
    } finally {
      await t.page.unroute(PAGE);
    }
  });
  await t.check('휴지통에서 복구: 찾아온 것으로 돌아옴', async () => {
    await toMemos(t, 'found');
    await t.press(does('me-sub', { k: 'bin' }));
    await t.press(binned(t, RICE).locator(act('back')));
    await t.sees(/찾아온 것으로 복구했어요/);
    await t.press(does('me-up'));
    await t.sees(line(t, RICE));
  });
}

async function installing(t) {
  await t.check('찾아온 도구 설치 맡기기: 보던 글은 그대로 있다가 다음 자료를 누르면 찾아온 것에서 빠지고, 적용한 것에 그 도구가 생기며, 다 되면 언제 썼는지 보임', async () => {
    t.acts([{ when: '짐 목록', plan: { title: '짐 목록 도구 설치' }, do: [{ wait: 3 }, { end: '요약: 짐 목록 도구를 설치했어요.\n파일: 없음' }] }, DRAWS]);
    await pick(t, LIST);
    await t.press('.dig-acts ' + act('do'));
    await t.sees('.dig-acts .dig-gave >> text=맡겼어요');
    await stage(t, LIST);
    await t.press('.dig-acts ' + does('me-next'));
    await t.gone(line(t, LIST));
    await toMemos(t, 'installed');
    await t.sees(/적용하고 있어요|적용$/);
    await t.sees(rowOf(t, '짐 목록').getByText(/^\d+월 \d+일 (적용|사용)$/), 40);
    await t.press(rowOf(t, '짐 목록'));
    await t.same(() => t.attr(does('me-tab', { k: 'installed' }), 'aria-selected'), 'true', '줄을 눌렀는데 다른 칸으로 갔어요');
    await t.sees('.dig-text >> text=짐 목록 도구를 설치했어요');
  });
}
