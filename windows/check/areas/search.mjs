// 찾기와 명령: 나오는 것마다 눌러 그 자리가 열리는지, 명령 하나하나가 정말 그 일을 하는지.
import { does, WIN } from '../hand.mjs';

export const title = '찾기와 명령';
const SHELL = '#shell', SHEET = '#layer .sheet', QUERY = '#query';

export async function run(t) {
  await t.start();
  t.acts([
    { when: /포스터/, plan: { title: '봄 할인 포스터' }, do: [{ write: '봄-할인-포스터.md', text: '# 봄 할인\n\n모두 10% 싸게' }, { end: '다 했어요.\n\n요약: 글을 다 썼어요.\n파일: {file}' }] },
    { when: /냉장고/, plan: { title: '냉장고 정리표' }, do: [{ end: '다 했어요.\n\n요약: 칸마다 넣을 것을 정했어요.\n파일: 없음' }] },
  ]);
  await t.post('/projects', { name: '꽃가게', about: '' });
  await t.post('/memos', { text: '장미는 화요일에 들어온다' });
  await t.give('포스터 글 써 줘', { room: '꽃가게' });
  await t.give('냉장고 정리표 만들어 줘');
  await t.page.evaluate(() => localStorage.setItem('plopView', 'expert'));   // 맡기기 전에 첫 인사가 끝났으면 간단히로 시작한다
  await t.reload();
  await t.sees('#home-drop', 40);
  await window(t);
  await hits(t);
  await commands(t);
  await working(t);
}

const at = (t, name) => () => t.attr(`#rail ${does(name)}`, 'aria-current');
const has = (t, name) => async () => (await t.attr(SHELL, 'class')).split(' ').includes(name);
const row = (t, name) => t.page.locator('#matches button').filter({ hasText: name });
const home = async t => { await t.press('#rail ' + does('home')); await t.same(has(t, 'is-home'), true, '홈이 열리지 않아요'); };

async function look(t, word) {
  if (!(await t.count(QUERY))) await t.press(does('search'));
  await t.write(QUERY, word);
}

/// 창을 열고 닫고, 화살표로 옮기고, 없는 것을 찾는다.
async function window(t) {
  await t.check('위 줄 › 찾기: 쓰기 전에는 최근 스레드가 나오고, 바로 쓸 수 있음', async () => {
    await t.press(does('search'));
    await t.sees('#matches >> text=최근');
    await t.sees(row(t, '냉장고 정리표'));
    await t.page.keyboard.type('냉장고');
    await t.same(() => t.page.inputValue(QUERY), '냉장고', '칸에 들어가 있지 않아요');
    await t.keys('Escape');
    await t.gone(SHEET);
  });
  await t.check('찾기: 화살표로 다음 줄로 가고, Enter 는 그 줄을 엶', async () => {
    await look(t, '>메모');
    await look(t, '>');
    const now = () => t.text('#matches .at b');
    await t.same(now, '홈', '첫 줄이 골라져 있지 않아요');
    await t.keys('ArrowUp');
    await t.same(now, '설정 열기', '맨 위에서 위로 가면 끝으로 돌지 않아요');
    await t.keys('ArrowDown', 'ArrowDown', 'ArrowDown', 'ArrowDown');
    await t.same(now, '메모', '아래로 세 줄 가지 않아요');
    await t.keys('Enter');
    await t.gone(SHEET);
    await t.same(at(t, 'memo'), 'page', '고른 줄이 열리지 않아요');
    await home(t);
  });
  await t.check('찾던 파일명은 대소문자 그대로 넣고, 쓰던 초안이 있으면 끝에 붙이고 전송하지 않기', async () => {
    const add = '#layer ' + does('append-query'), before = (await t.threads()).length;
    for (const [draft, label] of [['', '입력칸에 넣기'], ['파일을 봐 줘', '초안 끝에 추가']]) {
      const query = 'Poster-Final.PDF';
      await t.write('#entry', draft);
      await look(t, query);
      await t.same(() => t.text(add), label, '초안에 맞는 단추가 보이지 않아요');
      await t.press(add);
      await t.gone(SHEET);
      await t.same(() => t.page.inputValue('#entry'), draft ? draft + ' ' + query : query, '초안이나 파일 이름이 달라졌어요');
      await t.same(async () => (await t.threads()).length, before, '전송하지 않았는데 스레드가 생겼어요');
    }
    await t.write('#entry', '');
  });
  await t.check('찾기: 없는 말은 없다고 하고, Enter 를 쳐도 그대로이며, 바깥을 누르면 닫힘', async () => {
    await look(t, '세상에없는말');
    await t.sees('#matches >> text=찾은 것이 없어요');
    await t.keys('Enter');
    await t.sees(QUERY);
    await t.page.mouse.click(8, await t.page.evaluate(() => innerHeight) - 10);
    await t.gone(SHEET);
  });
}

/// 나오는 것의 종류마다 하나씩.
async function hits(t) {
  await t.check('찾은 프로젝트를 누르면: 그 프로젝트로 감', async () => {
    await look(t, '꽃가게');
    await t.press('#matches ' + does('project', { p: '꽃가게' }));
    await t.same(() => t.text('#crumb'), '꽃가게', '그 프로젝트가 열리지 않아요');
    await home(t);
  });
  await t.check('찾은 스레드를 누르면: 그 스레드의 대화가 열림', async () => {
    await look(t, '냉장고');
    await t.press(row(t, '냉장고 정리표'));
    await t.same(() => t.text('#messages h1'), '냉장고 정리표', '다른 스레드가 열렸어요');
    await home(t);
  });
  await t.check('찾은 만든 것을 누르면: 홈에서 찾아도 그 결과가 열림', async () => {
    const line = (await t.threads()).find(l => l.title === '봄 할인 포스터');
    await t.post(`/threads/${line.id}/rename`, { title: '가게 앞에 붙일 종이' });   // 스레드 이름으로는 걸리지 않게
    await t.sees('#side-body >> text=가게 앞에 붙일 종이');
    await look(t, '포스터');
    await t.press('#matches ' + does('look'));
    await t.sees('#output >> text=모두 10% 싸게');
    await home(t);
  });
  await t.check('찾은 메모를 누르면: 메모에서 그 메모가 열림', async () => {
    await look(t, '장미');
    await t.press('#matches ' + does('memo-one'));
    await t.same(at(t, 'memo'), 'page', '메모가 열리지 않아요');
    await t.sees('#library >> text=장미는 화요일에 들어온다');
    await home(t);
  });
  await t.check('찾은 설정을 누르면: 설정에서 그 줄이 있는 곳이 열림', async () => {
    await look(t, '조용한 시간');
    await t.press('#matches ' + does('setting-row'));
    await t.sees('#wdS >> text=조용한 시간');
    await t.press('[data-act=setback]');
    await t.gone('#wdS');
  });
}

/// `>` 로 나오는 명령. 어디서나 되는 것.
async function commands(t) {
  const order = async (name, how) => {
    await t.check(`명령 › ${name}`, async () => {
      await look(t, '>' + name);
      await t.press(row(t, name));
      await t.gone(QUERY);
      await how();
    });
  };
  const heading = want => () => t.same(() => t.text('#dialog-title'), want, '다른 창이 열렸어요').then(() => t.keys('Escape')).then(() => t.gone(SHEET));
  const ground = () => t.find(SHELL).first().evaluate(el => el.getRootNode().host.dataset.theme || 'light');
  for (const [name, menu] of [['작업실', 'main'], ['내 차례', 'inbox'], ['메모', 'memo'], ['만든 것', 'made'], ['자동화', 'auto'], ['기록', 'history'], ['홈', 'home']])
    await order(name, () => t.same(at(t, menu), 'page', '그 화면이 열리지 않아요'));
  await order('새 스레드', heading('프로젝트 선택'));
  await order('새 프로젝트', heading('새 프로젝트'));
  await order('새 자동화', async () => { await t.sees('#auto-new'); await home(t); });
  await order('다크 화면', () => t.same(ground, 'dark', '어두워지지 않아요'));
  await order('라이트 화면', () => t.until(async () => (await ground()) !== 'dark', '밝아지지 않아요'));
  await order(WIN ? '화면은 PC 에 맞추기' : '화면은 Mac 에 맞추기', () => t.same(() => t.page.evaluate(() => Object.values(localStorage).includes('w')), false, '아직 라이트로 정해져 있어요'));
  await order('간단히 보기', () => t.same(has(t, 'is-easy'), true, '간단히로 바뀌지 않아요'));
  await order('자세히 보기', () => t.same(has(t, 'is-easy'), false, '자세히로 바뀌지 않아요'));
  await order('단축키 보기', heading('단축키와 상태 안내'));
  await order('설정 열기', async () => { await t.sees('#wdS'); await t.press('[data-act=setback]'); await t.gone('#wdS'); });
}

/// 작업실에서만 나오는 명령.
async function working(t) {
  const order = async (name, how) => {
    await look(t, '>' + name);
    await t.press(row(t, name));
    await t.gone(QUERY);
    await how();
  };
  const flips = (name, cls) => t.check(`명령 › ${name}: 접히고, 한 번 더 하면 펴짐`, async () => {
    const was = await has(t, cls)();
    await order(name, () => t.same(has(t, cls), !was, '바뀌지 않아요'));
    await order(name, () => t.same(has(t, cls), was, '돌아오지 않아요'));
  });
  await t.check('명령: 작업실에서만 되는 것은 홈에서 나오지 않음', async () => {
    await look(t, '>접기');
    await t.sees('#matches >> text=찾은 것이 없어요');
    await t.keys('Escape');
    await look(t, '꽃가게');
    await t.press('#matches ' + does('project', { p: '꽃가게' }));
    await t.same(() => t.text('#crumb'), '꽃가게', '작업실로 가지 않아요');
  });
  await flips('프로젝트 목록 접기, 펼치기', 'no-tree');
  await flips('검토 창 접기, 펼치기', 'no-inspector');
  await flips('활동과 터미널 접기, 펼치기', 'no-activity');
  await t.check('명령 › 대화만 크게 보기와 나란히 보기', async () => {
    await order('대화만 크게 보기', () => t.same(has(t, 'no-tree'), true, '목록이 접히지 않아요'));
    await order('나란히 보기', () => t.same(has(t, 'no-tree'), false, '목록이 펴지지 않아요'));
  });
  for (const [name, tab] of [['바뀐 것 보기', 'changes'], ['파일 보기', 'files'], ['터미널 열기', 'terminal']])
    await t.check(`명령 › ${name}: 검토 창의 그 갈래가 열림`, () => order(name, () => t.same(() => t.attr(`#inspect-tabs [data-tab=${tab}]`, 'aria-pressed').then(async v => v ?? await t.attr(`#inspect-tabs [data-tab=${tab}]`, 'aria-selected')), 'true', '그 갈래가 열리지 않아요')));
  await t.check('명령 › 파일 내용 찾기: 파일에서만 찾는 창이 열리고, 쓴 말이 든 줄이 나옴', async () => {
    await look(t, '>파일 내용 찾기');
    await t.press(row(t, '파일 내용 찾기'));
    await t.same(() => t.attr(QUERY, 'placeholder'), '현재 폴더에서 찾기', '다른 창이 열렸어요');
    await t.write(QUERY, '10% 싸게');
    await t.sees('#hits >> text=10% 싸게', 15);
    await t.keys('Escape');
    await t.gone(SHEET);
    await look(t, '>파일 내용 찾기');
    await t.press(row(t, '파일 내용 찾기'));
    await t.write(QUERY, '10% 싸게');
    await t.press('#hits ' + does('hit') + ':has-text("봄-할인-포스터.md")');
    await t.gone(SHEET);
    await t.sees('#output .source .chosen:has-text("10% 싸게")');
  });
}
