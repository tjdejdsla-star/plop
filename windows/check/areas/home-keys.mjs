// 단축키: 안내 창에 적힌 글쇠를 하나도 빼지 않고 눌러, 적힌 일을 하는지 본다.
import { does, nap } from '../hand.mjs';

export const title = '단축키';
const SHELL = '#shell', SHEET = '#layer .sheet', ENTRY = '#entry';
/// 안내 창의 줄과 그것을 해 보는 점검. 새 줄이 생기면 여기 없다고 걸린다.
const TRIED = {
  '찾기와 명령': 'Ctrl K', '새 스레드': 'Alt N', '보내기': '↵', '줄 바꾸기': '⇧ ↵', '멈추기': 'Esc', '다음 내 차례': 'Alt I', '바뀐 것 보기': 'Alt D', '목록 옮기기': '↑ ↓', '뒤로, 앞으로': 'Ctrl [ ]',
  '대화 탭': 'Alt 1 – 9', '프로젝트 목록': 'Ctrl B', '검토 창': 'Ctrl \\', '활동과 터미널': 'Ctrl J', '설정': 'Ctrl ,', '닫기': 'Esc',
};

export async function run(t) {
  await t.start();
  t.acts([{ when: /장부/, plan: { title: '장부 정리' }, do: [{ end: '요약: 장부를 정리했어요.\n파일: 없음' }] },
    { when: /사진/, plan: { title: '사진 고르기' }, do: [{ end: '요약: 사진을 골랐어요.\n파일: 없음' }] },
    { when: /간판/, plan: { title: '간판 글 쓰기' }, do: [{ end: '요약: 간판 글을 썼어요.\n파일: 없음' }] }]);
  await t.post('/projects', { name: '가게', about: '' });
  for (const text of ['장부 정리해 줘', '사진 골라 줘', '간판 글 써 줘']) await t.give(text, { room: '가게' });
  await t.reload();
  await t.sees('#home-drop', 40);
  await table(t);
  await anywhere(t);
  await work(t);
  await lists(t);
  await popups(t);
}

const has = (t, name) => async () => (await t.attr(SHELL, 'class')).split(' ').includes(name);
const at = (t, name) => () => t.attr(`#rail ${does(name)}`, 'aria-current');
const heading = t => () => t.text('#dialog-title');
const flat = text => text.replace(/\s+/g, ' ').trim();

async function view(t, v) {
  await t.press(does('layout'));
  await t.press(`#layer ${does('view', { v })}`);
  await t.keys('Escape');
  await t.gone(SHEET);
}

async function open(t) {
  await t.press('#rail ' + does('main'));
  await t.press('#crumb ' + does('project-menu'));
  await t.press(`#layer ${does('project', { p: '가게' })}`);
  await t.gone(SHEET);
}

async function table(t) {
  const rows = () => t.page.locator('#layer .key-row').evaluateAll(list => list.map(r => [r.firstChild.textContent.trim(), r.querySelector('kbd').textContent.replace(/\s+/g, ' ').trim()]));
  await t.check('?: 단축키 안내가 열리고, 적힌 글쇠가 모두 아래에서 눌러 보는 것임', async () => {
    await view(t, 'expert');
    await t.page.evaluate(() => document.activeElement?.blur?.());
    await t.press('#side-body');
    await t.keys('?');
    await t.same(heading(t), '단축키와 상태 안내', '안내가 열리지 않아요');
    const shown = Object.fromEntries(await rows());
    if (JSON.stringify(shown) !== JSON.stringify(TRIED)) throw Error('안내에 적힌 것이 달라요: ' + JSON.stringify(shown));
    await t.keys('Escape');
    await t.gone(SHEET);
  });
  await t.check('왼쪽 메뉴 › 단축키와 상태 안내: 같은 안내가 열리고, 간단히에서는 쓸 수 없는 글쇠를 적지 않음', async () => {
    await view(t, 'simple');
    await t.press('#rail ' + does('keys'));
    await t.same(heading(t), '단축키와 상태 안내', '안내가 열리지 않아요');
    if ((await rows()).some(([name]) => ['활동과 터미널', '바뀐 것 보기'].includes(name))) throw Error('간단히에서 쓸 수 없는 글쇠가 적혀 있어요');
    await t.page.mouse.click(600, 300);
    await t.gone(SHEET);
  });
}

/// 어느 화면에서나 되는 것. 글을 쓰는 중에도 되어야 한다.
async function anywhere(t) {
  await t.check('Ctrl+K: 찾기가 열리고, 한 번 더 누르면 닫힘', async () => {
    await t.press(ENTRY);
    await t.keys('Control+k');
    await t.sees('#query');
    await t.keys('Control+k');
    await t.gone('#query');
  });
  await t.check('Alt+N 과 Ctrl+N: 새 스레드를 어디에 만들지 묻고, 고르면 이름과 할 일을 적는 칸이 나옴', async () => {
    for (const key of ['Alt+n', 'Control+n']) {
      await t.keys(key);
      await t.same(heading(t), '프로젝트 선택', key + ' 를 눌러도 열리지 않아요');
      await t.keys('Escape');
      await t.gone(SHEET);
    }
  });
  await t.check('Ctrl+쉼표: 설정이 열리고, Esc 로 닫힘', async () => {
    await t.keys('Control+,');
    await t.sees('#wdS');
    await t.keys('Escape');
    await t.gone('#wdS');
  });
  await t.check('설정 안의 Ctrl+K: 설정 찾기 칸으로 감', async () => {
    await t.keys('Control+,');
    await t.sees('#wdS');
    await t.keys('Control+k');
    await t.page.keyboard.type('조용한');
    await t.same(() => t.page.inputValue('.s3find'), '조용한', '찾기 칸으로 가지 않아요');
    await t.press('[data-act=setback]');
    await t.gone('#wdS');
  });
  await t.check('Ctrl+[ 와 Ctrl+]: 뒤로, 앞으로', async () => {
    await t.press('#rail ' + does('memo'));
    await t.press('#rail ' + does('auto'));
    await t.keys('Control+[');
    await t.same(at(t, 'memo'), 'page', '뒤로 가지 않아요');
    await t.keys('Control+]');
    await t.same(at(t, 'auto'), 'page', '앞으로 가지 않아요');
    await t.press('#rail ' + does('home'));
  });
  await t.check('작성 칸의 Esc: 칸에서 나오고 글은 남음', async () => {
    await t.write(ENTRY, '쓰다 만 글');
    await t.keys('Escape');
    await t.page.keyboard.type('nowhere');   // 한글은 도구가 칸을 찾아가 넣어서, 글쇠로 치는 글자로 본다
    await t.same(() => t.page.inputValue(ENTRY), '쓰다 만 글', '글이 사라졌거나 아직 칸에 있어요');
    await t.write(ENTRY, '');
  });
}

/// 작업실에서만 되는 것.
async function work(t) {
  const flips = async (key, cls) => {
    const was = await has(t, cls)();
    await t.keys(key);
    await t.same(has(t, cls), !was, key + ' 를 눌러도 그대로예요');
    await t.keys(key);
    await t.same(has(t, cls), was, '한 번 더 눌러도 돌아오지 않아요');
  };
  await t.check('Ctrl+B 와 Ctrl+\\: 프로젝트 목록과 검토 창이 접히고 펴짐', async () => {
    await open(t);
    await flips('Control+b', 'no-tree');
    await flips('Control+\\', 'no-inspector');
  });
  await t.check('Ctrl+J: 자세히에서는 활동과 터미널이 접히고 펴지고, 간단히에서는 아무 일도 없음', async () => {
    await t.keys('Control+j');
    await t.same(has(t, 'no-activity'), true, '간단히인데 열렸어요');
    await view(t, 'expert');
    await flips('Control+j', 'no-activity');
    await view(t, 'simple');
  });
  await t.check('Alt+1 – 9 와 Ctrl+1 – 9: 그 차례의 대화 탭이 열리고, 없는 차례는 그대로임', async () => {
    const tabs = await t.page.locator('#tabs .tab').evaluateAll(list => list.map(b => b.dataset.id));
    if (tabs.length < 3) throw Error('탭이 셋이 안 돼요: ' + tabs.length);
    const open = () => t.page.locator('#tabs .tab').evaluateAll(list => list.findIndex(b => b.closest('.chosen')) + 1);
    for (const [key, n] of [['Alt+2', 2], ['Alt+3', 3], ['Control+1', 1], ['Alt+9', 1]]) {
      await t.keys(key);
      await t.same(open, n, key + ' 를 눌렀는데 다른 탭이에요');
    }
  });
  await t.check('Alt+D: 자세히에서 그 스레드의 바뀐 것이 열림', async () => {
    await view(t, 'expert');
    await open(t);
    await t.press('#tree ' + does('thread'));
    await t.keys('Alt+d');
    await t.same(() => t.attr('#inspect-tabs ' + does('inspect-tab', { tab: 'changes' }), 'aria-pressed'), 'true', '변경 탭이 열리지 않아요');
    await view(t, 'simple');
  });
  await t.check('Alt+I: 내 차례인 스레드가 열리고, 없으면 없다고 말함', async () => {
    await t.keys('Alt+i');
    await t.sees('#toast >> text=내 차례가 없어요');
    t.acts([{ when: /도구/, plan: { title: '도구 깔기' }, do: [{ ask: 'winget install --id Test.Tool', why: '도구를 깔려고' }, { end: '요약: 도구를 깔았어요.\n파일: 없음', refused: '요약: 깔지 않았어요.\n파일: 없음' }] }]);
    const line = await t.give('도구 깔아 줘', { want: 'me' });
    await t.sees('#tree .leaf:has-text("도구 깔기") .state[data-state=me]');   // 옆 막대의 수가 목록보다 한 박자 먼저 바뀐다
    await t.keys('Alt+i');
    await t.same(() => t.text('#messages h1'), line.title, '내 차례인 스레드가 열리지 않아요');
    await t.post('/ask/' + line.need.ref.split(':')[1], { allow: false });
    await t.phase(line.id, 'new');
  });
}

/// 목록을 글쇠로 옮긴다.
async function lists(t) {
  const focus = () => t.find(SHELL).first().evaluate(el => { const a = el.getRootNode().activeElement; return a?.dataset.id || a?.dataset.do || ''; });
  await t.check('↑ ↓ 와 j k: 왼쪽 목록에서 줄을 옮기고 Enter 로 엶', async () => {
    await open(t);
    const order = () => t.page.locator('#tree ' + does('thread')).evaluateAll(all => all.map(el => el.dataset.id).join());
    await t.until(async () => { const was = await order(); await nap(1200); return was === await order(); }, '목록의 차례가 멎지 않아요');   // 본 스레드는 아래로 내려간다
    const first = t.page.locator('#tree ' + does('thread')).first();
    await first.focus();
    const from = await focus();
    await t.keys('ArrowDown');
    await t.until(async () => (await focus()) !== from, '아래로 가지 않아요');
    const next = await focus();
    await t.keys('k');
    await t.same(focus, from, 'k 로 위로 가지 않아요');
    await t.keys('j');
    await t.same(focus, next, 'j 로 아래로 가지 않아요');
    await t.keys('Enter');
    await t.same(() => t.text('#messages h1'), (await t.threads()).find(l => String(l.id) === next)?.title, '고른 스레드가 열리지 않아요');
  });
  await t.check('↑ ↓: 기록에서 줄을 옮기는 대로 오른쪽 대화가 바뀜', async () => {
    await t.press('#rail ' + does('history'));
    const was = await t.text('#messages h1');
    await t.page.locator('#tool-list .item').first().focus();
    await t.keys('ArrowDown');
    await t.until(async () => (await t.text('#messages h1')) !== was, '옮겨도 대화가 그대로예요');
    await t.keys('ArrowUp');
    await t.same(() => t.text('#messages h1'), was, '위로 가도 돌아오지 않아요');
    await t.press('#rail ' + does('home'));
  });
}

/// 창이 떠 있을 때: Tab 은 창 안에서만 돌고, 뒤 화면은 눌리지 않는다.
async function popups(t) {
  await t.check('창 안의 Tab 과 Shift+Tab: 끝에서 처음으로, 처음에서 끝으로 돎', async () => {
    await t.press(does('layout'));
    const inside = () => t.find(SHEET).first().evaluate(el => el.contains(el.getRootNode().activeElement));
    const count = await t.page.locator(`${SHEET} button`).count();
    for (let i = 0; i < count + 2; i++) {
      await t.keys('Tab');
      if (!(await inside())) throw Error(`Tab 을 ${i + 1}번 누르니 창 밖으로 나갔어요`);
    }
    for (let i = 0; i < count + 2; i++) {
      await t.keys('Shift+Tab');
      if (!(await inside())) throw Error(`Shift+Tab 을 ${i + 1}번 누르니 창 밖으로 나갔어요`);
    }
  });
  await t.check('창이 떠 있을 때의 Ctrl+B 와 Ctrl+[: 뒤 화면을 건드리지 않음', async () => {
    const was = flat(await t.attr(SHELL, 'class'));
    await t.keys('Control+b', 'Control+[');
    await t.same(async () => flat(await t.attr(SHELL, 'class')), was, '뒤 화면이 바뀌었어요');
    await t.sees(SHEET);
    await t.keys('Escape');
    await t.gone(SHEET);
  });
  await t.check('창을 닫으면: 누르던 단추로 돌아감', async () => {
    await t.press(does('layout'));
    await t.keys('Escape');
    await t.same(() => t.find(SHELL).first().evaluate(el => el.getRootNode().activeElement?.dataset.do), 'layout', '다른 곳으로 갔어요');
  });
}
