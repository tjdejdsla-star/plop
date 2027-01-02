// 좁은 창: 아래 줄 넷, 서랍과 그 안의 줄 모두, 찾기.
import { act, drawer, goTab, PANE, shut, SMALL, tab } from '../narrow.mjs';

export const title = '좁은 창: 아래 줄과 서랍';
export const size = SMALL;

export async function run(t) {
  await t.start();
  t.acts([{ when: /설치/, plan: { title: '사진 정리 도구 설치하기' }, do: [{ ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이는 도구를 깔려고' }, { end: '요약: 깔았어요.\n파일: 없음' }] }]);
  await t.give('제주 2박 3일 가족 여행 일정 짜 줘');
  await t.give('사진 도구 설치해 줘', { want: 'me' });
  await tabs(t);
  await opening(t);
  await rows(t);
  await firstThings(t);
  await finding(t);
}

const TITLES = { memo: '메모', workbench: '작업실', projects: '프로젝트' };

async function tabs(t) {
  for (const [page, name] of Object.entries(TITLES)) {
    await t.check(`아래 줄에서 ${name} 누르면: ${name} 화면이 열리고 그 칸이 켜짐`, async () => {
      await goTab(t, page);
      await t.sees(`${PANE} .lh-t >> text=${name}`);
      await t.reload();
      await t.sees(`${PANE} .lh-t >> text=${name}`);
    });
  }
  await t.check('아래 줄에서 plop 누르면: 물방울과 쓰는 칸이 있는 첫 화면이 열림', async () => {
    await goTab(t, 'plop');
    await t.sees('#ta');
    await t.sees(`${PANE} ${act('talk')}`);
  });
  await t.check('숫자 글쇠 0, 1, 4: 첫 화면, 메모, 프로젝트로 바로 감', async () => {
    for (const [key, page] of [['1', 'memo'], ['4', 'projects'], ['0', 'plop']]) {
      await t.keys(key);
      await t.same(() => t.attr(tab(page), 'aria-current'), 'page', `${key} 를 눌러도 ${page} 로 가지 않아요`);
    }
  });
}

async function opening(t) {
  await t.check('서랍 단추: 서랍이 열리고 × 로 닫힘', async () => {
    await drawer(t);
    await t.press('.drx');
    await shut(t);
  });
  await t.check('서랍 바깥을 누르면: 서랍이 닫힘', async () => {
    await t.size(683, 800);
    await drawer(t);
    await t.same(() => t.find('.dr').boundingBox().then(b => b.x), 0, '서랍이 다 나오지 않아요');
    await t.page.mouse.click((await t.find('.dr').boundingBox()).width + 20, 400);
    await shut(t);
    await t.size(480, 800);
  });
  await t.check('서랍에서 Esc: 닫힘', async () => {
    await drawer(t);
    await t.keys('Escape');
    await shut(t);
  });
}

/// 서랍을 열고 줄 하나를 누른 뒤, 서랍이 닫히고 그 화면이 나오는지 본다.
async function leads(t, row, to, { more = true } = {}) {
  await drawer(t, more);
  await t.press('.dr ' + row);
  await shut(t);
  await t.sees(to);
}

async function rows(t) {
  await t.check('만든 것의 줄: 누르면 무엇인지 나오고, 결과 보기로 파일이 열리고, 뒤로 누르면 돌아옴', async () => {
    await leads(t, act('page', 'made'), `${PANE} .pg.made`);
    await t.press(`${PANE} .pg.made [data-v^="made:"]:has-text("제주")`);
    await t.press(`${PANE} ${act('dopen')}`);   // 결과 보기
    await t.sees(/하루 세 곳|첫날/);
    await t.keys('Escape');
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(`${PANE} .pg.made`);
  });
  await t.check('서랍의 작업실: 작업실이 열림', () => leads(t, act('page', 'workbench'), `${PANE} .work-desk`));
  await t.check('서랍의 프로젝트: 프로젝트가 열림', () => leads(t, act('page', 'projects'), `${PANE} .projs`));
  await t.check('서랍의 더 보기: 메모·만든 것·자동화가 펼쳐지고, 다시 누르면 접힘', async () => {
    await drawer(t);
    const more = '.dr ' + act('drmore'), memo = '.dr ' + act('page', 'memo');
    if (await t.attr(more, 'aria-expanded') === 'true') await t.press(more);
    await t.same(() => t.page.locator('#dr-more-pages').evaluate(e => e.inert), true, '접히지 않았어요');
    await t.press(more);
    await t.same(() => t.attr(more, 'aria-expanded'), 'true', '펼쳐지지 않아요');
    await t.sees(memo);
    await t.keys('Escape');
  });
  await t.check('서랍의 메모: 메모가 열림', () => leads(t, act('page', 'memo'), `${PANE} .pg.dg`));
  await t.check('서랍의 만든 것: 만든 것이 열림', () => leads(t, act('page', 'made'), `${PANE} .pg.made`));
  await t.check('서랍의 자동화: 자동화가 열림', () => leads(t, act('page', 'auto'), `${PANE} .pg.auto`));
  await t.check('서랍의 AI 사용량: 펼치면 AI 이름이 나오고, 누르면 설정의 사용량이 열림', async () => {
    await drawer(t, true);
    const use = '.dr ' + act('use');
    if (await t.attr(use, 'aria-expanded') !== 'true') await t.press(use);
    await t.press(`#dr-usage ${act('legacy', 'use')}`);
    await t.sees('.settings-pane');
    await t.sees(/사용량/);
    await t.keys('Escape', 'Escape');
    await t.gone('.settings-pane');
  });
  await t.check('서랍의 프로젝트 줄 화살표: 그 안의 스레드가 펼쳐지고, 누르면 그 대화가 열림', async () => {
    await drawer(t, true);
    const open = '.dr ' + act('tw');
    if (await t.attr(open, 'aria-expanded') !== 'true') await t.press(open);
    await t.press('.dr .sub.open .sl ' + act('thread'));
    await shut(t);
    await t.sees(`${PANE} .th-pg`);
  });
  await t.check('서랍의 프로젝트 줄: 프로젝트 화면에서 그 프로젝트가 펼쳐짐', async () => {
    await leads(t, '[data-pj]', `${PANE} .projs`);
    await t.sees(`${PANE} .pjs.on`);
  });
  await t.check('서랍의 채팅 줄: 그 대화가 열림', async () => {
    await drawer(t);
    const row = '.dr .dr-chat', name = await t.text(row + ' .dr-name');
    await t.press(row);
    await shut(t);
    await t.sees(`${PANE} .th-pg .ph b >> text=${name}`);
  });
  await t.check('서랍의 결과 그림 화살표: 결과가 펼쳐지고, 다시 누르면 접힘', async () => {
    await drawer(t);
    const mark = '.dr ' + act('drres');
    await t.press(mark);
    await t.same(() => t.attr(mark, 'aria-expanded'), 'true', '펼쳐지지 않아요');
    await t.sees('.dr .dr-shots.open button');
    await t.press(mark);
    await t.same(() => t.attr(mark, 'aria-expanded'), 'false', '접히지 않아요');
    await t.press(mark);
    await t.press('.dr .dr-shots.open button');   // 그 결과가 든 스레드로 간다
    await t.sees(/제주 2박 3일 가족 여행 일정 짜 줘/);
    await t.sees('[data-rc=fold]');
  });
  await t.check('서랍의 대화 기록: 지난 대화 판이 열리고 닫기로 닫힘', async () => {
    await drawer(t);
    await t.press('.dr ' + act('history'));
    await t.sees('#talk.on');
    await t.press('#tkClose');
    await t.gone('#talk.on');
  });
  await t.check('서랍의 새 대화: 첫 화면으로 가서 쓰는 칸에 글을 바로 쓸 수 있음', async () => {
    await goTab(t, 'memo');
    await drawer(t);
    await t.press('.dr ' + act('newtalk'));
    await shut(t);
    await t.same(() => t.page.evaluate(() => document.activeElement?.id), 'ta', '쓰는 칸이 골라지지 않아요');
  });
  await t.check('서랍의 plop 글자: 첫 화면으로 감', async () => {
    await goTab(t, 'memo');
    await leads(t, act('home'), tab('plop'), { more: false });
    await t.same(() => t.attr(tab('plop'), 'aria-current'), 'page', '첫 화면이 아니에요');
  });
  await t.check('서랍의 설정: 설정이 열리고 ‹ 로 닫힘', async () => {
    await drawer(t);
    await t.press('.dr ' + act('legacy', 'set'));
    await t.press('.settings-rail ' + act('setback'));
    await t.gone('.settings-pane');
    await t.sees(tab('plop'));
  });
}

/// 처음 해 볼 것 상자. 닫으면 다시 나오지 않으니 닫기를 마지막에 본다.
async function firstThings(t) {
  await t.check('처음 해 볼 것의 한 줄 맡겨 보기: 첫 화면의 쓰는 칸에 바로 쓸 수 있거나, 이미 했으면 표시만 있음', async () => {
    await drawer(t);
    const line = '.dr ' + act('frtodo', 'send');
    if (await t.attr(line, 'aria-disabled') === 'true') return t.press(line, { force: true });
    await t.press(line);
    await t.same(() => t.page.evaluate(() => document.activeElement?.id), 'ta', '쓰는 칸이 골라지지 않아요');
  });
  await t.check('처음 해 볼 것의 아이폰 잇기: 폰을 잇는 창이 열림', async () => {
    await drawer(t);
    await t.press('.dr ' + act('frtodo', 'phone'));
    await t.sees(/아이폰/);
    await t.sees('.settings-pane, [role=dialog], dialog[open]');
    for (let i = 0; i < 3 && !(await t.count(tab('plop'))); i++) await t.keys('Escape');
    await t.sees(tab('plop'));
  });
  await t.check('처음 해 볼 것의 예약 하나 만들기: 첫 화면에 "매일 아침 7시에" 가 적힘', async () => {
    await drawer(t);
    await t.press('.dr ' + act('frtodo', 'schedule'));
    await t.same(() => t.page.inputValue('#ta'), '매일 아침 7시에 ', '예약 글이 적히지 않아요');
    await t.write('#ta', '');
  });
  await t.check('처음 해 볼 것 닫기: 상자가 사라지고 다시 읽어도 없음', async () => {
    await drawer(t);
    await t.press('.dr ' + act('frtodox'));
    await t.gone('.dr .ck3');
    await t.reload();
    await drawer(t);
    await t.gone('.dr .ck3');
    await t.keys('Escape');
  });
}

async function finding(t) {
  const open = async () => { await drawer(t); await t.press('.dr ' + act('pal')); await t.sees('#palq'); };
  await t.check('찾기: 글을 쓰면 대화가 나오고, 누르면 그 대화가 열림', async () => {
    await open();
    await t.page.keyboard.type('제주');
    await t.press('#pall .pi >> text=제주 2박 3일');
    await t.sees(`${PANE} .th-pg .ph b >> text=제주`);
  });
  await t.check('찾기: 결과가 없어도 입력칸에 넣고, 이미 쓰던 글은 남겨 두며 보내지 않음', async () => {
    const before = (await t.threads()).map(x => x.id).sort().join(',');
    const draft = '앞에서 쓴 말', file = 'Poster-Final.PDF';
    for (const [word, label, wanted] of [['없는말', '입력칸에 넣기', '없는말'], [file, '초안 끝에 추가', draft + ' ' + file]]) {
      await open();
      await t.page.keyboard.type(word);
      await t.sees('#pall >> text=검색 결과 없음');
      await t.same(() => t.text('#pal-draft'), label, '쓰던 글에 맞는 단추가 보이지 않아요');
      await t.press('#pal-draft');
      await t.gone('#pal');
      await t.same(() => t.page.inputValue('#ta'), wanted, '쓰던 말이나 검색어가 달라졌어요');
      if (word !== file) await t.write('#ta', draft);
    }
    await t.same(async () => (await t.threads()).map(x => x.id).sort().join(','), before, '보내기 전에 스레드가 생겼어요');
    await t.write('#ta', '');
  });
  await t.check('찾기: × 와 Esc 로 닫힘', async () => {
    await open();
    await t.press('#pal [data-close-search]');
    await t.gone('#pal');
    await open();
    await t.keys('Escape');
    await t.gone('#pal');
  });
  await t.check('찾기: Ctrl+K 로 열고 화살표와 Enter 로 화면을 고름', async () => {
    await t.keys('Control+k');
    await t.sees('#palq');
    await t.keys('ArrowDown', 'Enter');
    await t.sees(`${PANE} .pg.dg`);
  });
}
