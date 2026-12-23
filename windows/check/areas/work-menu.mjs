// 작업실의 메뉴: 스레드와 프로젝트를 오른쪽으로 누르거나 … 를 눌렀을 때 나오는 줄 모두.
import { does } from '../hand.mjs';

export const title = '작업실: 오른쪽 메뉴';

const HOME = '집 고치기 계획', TRIP = '여행';
const leaf = name => `#tree .leaf >> text=${name}`;
const project = p => '#tree ' + does('project', { p });
const row = (t, name) => t.page.locator('.sb-menu.on [role=menuitem]').filter({ hasText: name });
const titles = t => t.page.locator('#tree .leaf .grow').evaluateAll(all => all.map(b => b.textContent));
/// 초점이 간 것의 글. 화면이 겹겹의 그림자 안에 있어 끝까지 들어가 본다.
const focused = t => t.page.evaluate(() => {
  let at = document.activeElement;
  while (at?.shadowRoot?.activeElement) at = at.shadowRoot.activeElement;
  return at?.textContent;
});
const card = async (t, name) => (await t.get('/projects/cards')).projects.find(p => p.name === name);

/// 메뉴를 연다. 앞의 것이 틀려 창이 남아 있으면 닫고 간다.
async function open(t, what) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press(what, { button: 'right' });
  await t.sees('.sb-menu.on');
}
async function choose(t, what, name) {
  await open(t, what);
  await t.press(row(t, name));
}

export async function run(t) {
  await t.start();
  t.acts([
    { when: /커튼/, plan: { title: '커튼 고르기' }, do: [{ write: '커튼.md', text: '# 커튼\n\n흰 것' }, { end: '요약: 흰 커튼을 골랐어요.\n파일: {file}' }] },
    { when: /벽지/, plan: { title: '벽지 고르기' }, do: [{ end: '요약: 벽지를 골랐어요.\n파일: 없음' }] },
    { when: /바다/, plan: { title: '바다 여행지 찾기' }, do: [{ end: '요약: 바다 셋을 찾았어요.\n파일: 없음' }] },
    { when: /오래/, plan: { title: '값 견주기' }, do: [{ say: '값을 모으고 있어요.' }, { wait: 90 }, { end: '요약: 값을 모았어요.\n파일: 없음' }] },
  ]);
  for (const name of [HOME, TRIP]) await t.post('/projects', { name, about: name + '에 대한 것' });
  const curtain = await t.give('커튼 골라 줘', { room: HOME });
  const paper = await t.give('벽지 골라 줘', { room: HOME });
  await t.give('바다 찾아 줘', { room: TRIP });
  await t.press('#rail ' + does('main'));
  await ofThread(t, curtain.id, paper.id);
  await deleting(t);
  await running(t);
  await ofProject(t);
}

async function ofThread(t, id, other) {
  await t.check('스레드를 오른쪽으로 누르면: 메뉴가 나오고, 바깥을 누르거나 Esc 로 닫힘', async () => {
    await open(t, leaf('커튼 고르기'));
    await t.keys('Escape');
    await t.gone('.sb-menu');
    await open(t, leaf('커튼 고르기'));
    await t.page.mouse.click(700, 500);
    await t.gone('.sb-menu');
  });
  await t.check('스레드 메뉴를 자판으로: 위아래 화살표로 옮기고 Enter 로 고름', async () => {
    await open(t, leaf('커튼 고르기'));
    const at = () => focused(t);
    await t.same(at, '자세히 보기', '첫 줄에서 시작하지 않아요');
    await t.keys('ArrowDown');
    await t.same(at, '맨 위에 고정', '아래 화살표로 옮겨 가지 않아요');
    await t.keys('ArrowUp', 'ArrowUp');
    await t.same(at, '지우기', '위 화살표로 끝줄에 가지 않아요');
    await t.keys('Home', 'Enter');
    await t.sees('#aux-bar >> text=커튼 고르기');
    await t.press('#aux-bar ' + does('aux-close'));
  });
  await t.check('목록의 스레드에서 Shift+F10: 마우스 없이도 메뉴가 나오고, Esc 하면 그 줄로 돌아옴', async () => {
    await t.press(leaf('커튼 고르기'));
    await t.page.locator('#tree .leaf', { hasText: '커튼 고르기' }).first().focus();
    await t.keys('Shift+F10');
    await t.sees('.sb-menu.on');
    await t.keys('Escape');
    await t.gone('.sb-menu');
    await t.until(async () => (await focused(t)).includes('커튼 고르기'), '초점이 그 줄로 돌아오지 않아요');
  });
  await t.check('자세히 보기: 그 스레드의 자세한 화면이 열리고, 돌아가기로 돌아옴', async () => {
    await choose(t, leaf('커튼 고르기'), '자세히 보기');
    await t.sees('#aux-bar >> text=커튼 고르기');
    await t.press('#aux-bar ' + does('aux-close'));
    await t.gone('#aux-bar ' + does('aux-close'));
  });
  await t.check('맨 위에 고정, 고정 풀기: 목록 맨 앞으로 갔다가 제자리로', async () => {
    const two = async () => (await titles(t)).filter(n => /고르기/.test(n));
    const back = (await two()).at(-1);
    await choose(t, leaf(back), '맨 위에 고정');
    await t.until(async () => (await two())[0] === back, '맨 앞으로 오지 않아요');
    await t.until(async () => (await t.threads()).find(l => l.title === back).pinned, '몸통에 고정이 없어요');
    await t.reload();
    await t.press('#rail ' + does('main'));
    await t.until(async () => (await two())[0] === back, '다시 읽으니 고정이 풀렸어요');
    await choose(t, leaf(back), '고정 풀기');
    await t.until(async () => (await two()).at(-1) === back, '제자리로 돌아가지 않아요');
  });
  await t.check('안 읽음으로: 본 스레드가 다시 새 결과가 됨', async () => {
    await t.press(leaf('커튼 고르기'));
    await t.phase(id, 'done');
    await t.press(leaf('벽지 고르기'));
    await choose(t, leaf('커튼 고르기'), '안 읽음으로');
    await t.phase(id, 'new');
    await t.sees('#tree .leaf:has-text("커튼 고르기") .state[data-state=new]');
  });
  await t.check('알림 조용히, 알림 다시 받기: 이 스레드의 알림이 꺼졌다 켜짐', async () => {
    const muted = async () => (await t.state()).notice.mute.threads.map(Number).includes(id);
    await choose(t, leaf('커튼 고르기'), '알림 조용히');
    await t.until(muted, '꺼지지 않아요');
    await t.reload();
    await t.press('#rail ' + does('main'));
    await choose(t, leaf('커튼 고르기'), '알림 다시 받기');
    await t.until(async () => !await muted(), '다시 켜지지 않아요');
  });
  await t.check('이름 바꾸기: 쓰고 Enter 하면 목록과 대화의 이름이 바뀌고, Esc 는 그대로 둠', async () => {
    await t.press(leaf('커튼 고르기'));
    await choose(t, leaf('커튼 고르기'), '이름 바꾸기');
    await t.write('.sb-menu input', '');
    await t.page.locator('.sb-menu input').pressSequentially('jk? 안 바꿀 이름');
    await t.same(() => t.page.inputValue('.sb-menu input'), 'jk? 안 바꿀 이름', '이름 칸에 친 글쇠가 다른 데로 갔어요');
    await t.keys('Escape');
    await t.gone('.sb-menu');
    await t.sees(leaf('커튼 고르기'));
    await choose(t, leaf('커튼 고르기'), '이름 바꾸기');
    await t.write('.sb-menu input', '거실 커튼');
    await t.keys('Enter');
    await t.sees(leaf('거실 커튼'));
    await t.same(() => t.text('#messages h1'), '거실 커튼', '열린 대화의 이름이 그대로예요');
    await t.until(async () => (await t.threads()).find(l => l.id === id).title === '거실 커튼', '몸통의 이름이 그대로예요');
  });
  await t.check('메모 남기기: 쓰고 Enter 하면 남고, 비우면 지워지고, Esc 는 그대로 둠', async () => {
    const memo = async () => (await t.threads()).find(l => l.id === id).memo;
    await choose(t, leaf('거실 커튼'), '메모 남기기');
    await t.write('[data-memo]', '창은 두 개');
    await t.keys('Enter');
    await t.until(async () => await memo() === '창은 두 개', '메모가 남지 않아요');
    await choose(t, leaf('거실 커튼'), '메모 고치기');
    await t.same(() => t.page.inputValue('[data-memo]'), '창은 두 개', '적은 메모가 보이지 않아요');
    await t.write('[data-memo]', '버릴 것');
    await t.keys('Escape');
    await t.gone('[data-memo]');
    if (await memo() !== '창은 두 개') throw Error('Esc 를 눌렀는데 메모가 바뀌었어요');
    await choose(t, leaf('거실 커튼'), '메모 고치기');
    await t.write('[data-memo]', '');
    await t.keys('Enter');
    await t.until(async () => !await memo(), '비워도 지워지지 않아요');
  });
  await t.check('권한: 단계를 하나씩 고르면 이 스레드에만 적용되고, 기본값으로 돌아옴', async () => {
    const level = async () => (await t.get('/desktop')).permission.level_threads[id] ?? '기본값';
    const pick = async (name, sure) => {
      await choose(t, leaf('거실 커튼'), /^권한/);
      await t.press(t.page.locator('#ctx button').filter({ hasText: name }));
      if (sure) await t.press(t.page.locator('#ctx button').filter({ hasText: sure }));
    };
    for (const [name, want, sure] of [['Read only', 'read'], ['Basic', 'basic'], ['Manual', 'manual'], ['Auto', 'auto', '바꾸기'], ['Super', 'super', '바꾸기'], ['기본값', '기본값']]) {
      await pick(name, sure);
      await t.same(level, want, `${name} 로 바뀌지 않아요`);
    }
    await pick('Super', '그만두기');
    if (await level() !== '기본값') throw Error('그만두기를 눌렀는데 바뀌었어요');
  });
  await t.check('다른 프로젝트로: 고른 프로젝트로 옮겨지고, 그 밖의 일로도 뺄 수 있음', async () => {
    const where = async () => (await t.threads()).find(l => l.id === id).project;
    await choose(t, leaf('거실 커튼'), '다른 프로젝트로');
    await t.press(row(t, TRIP));
    await t.until(async () => await where() === TRIP, '옮겨지지 않아요');
    await t.sees(`.branch:has(${does('project', { p: TRIP })}) .leaf:has-text("거실 커튼")`);
    await choose(t, leaf('거실 커튼'), '다른 프로젝트로');
    await t.press(row(t, '그 밖의 일'));
    await t.until(async () => !await where(), '프로젝트에서 빠지지 않아요');
    await t.press('.sb-undo button');
    await t.until(async () => await where() === TRIP, '되돌리기를 눌렀는데 옮긴 채로 있어요');
    await choose(t, leaf('거실 커튼'), '다른 프로젝트로');
    await t.press(row(t, HOME));
    await t.until(async () => await where() === HOME, '되돌아오지 않아요');
  });
  await t.check('위 줄의 … 로도: 열어 둔 스레드의 메뉴가 나오고 프로젝트 메모를 봄', async () => {
    await t.press(leaf('거실 커튼'));
    await t.press('.strip ' + does('options'));
    await t.press(row(t, '프로젝트 메모'));
    await t.sees(new RegExp(HOME + '에 대한 것'));
    await t.keys('Escape');
  });
  await t.check('보관: 목록에서 빠지고, 실행 취소로 돌아오고, 보관한 것을 꺼내면 다시 나옴', async () => {
    await choose(t, leaf('벽지 고르기'), '보관');
    await t.gone(leaf('벽지 고르기'));
    await t.button('실행 취소');
    await t.sees(leaf('벽지 고르기'));
    await choose(t, leaf('벽지 고르기'), '보관');
    await t.gone(leaf('벽지 고르기'));
    await t.until(async () => (await t.get('/threads/archived')).threads.some(l => l.id === other), '보관한 스레드에 없어요');
    await t.post(`/threads/${other}/archive`, { on: false });
    await t.sees(leaf('벽지 고르기'));
  });
}

async function deleting(t) {
  await t.check('지우기: 목록에서 빠지고, 실행 취소로 돌아옴', async () => {
    await choose(t, leaf('벽지 고르기'), '지우기');
    await t.gone(leaf('벽지 고르기'));
    await t.button('실행 취소');
    await t.sees(leaf('벽지 고르기'));
  });
  await t.check('열어 둔 스레드를 지우면: 대화도 닫히고 최근 삭제에 남음', async () => {
    await t.press(leaf('벽지 고르기'));
    await t.same(() => t.text('#messages h1'), '벽지 고르기', '열리지 않아요');
    await choose(t, leaf('벽지 고르기'), '지우기');
    await t.gone(leaf('벽지 고르기'));
    await t.until(async () => (await t.text('#messages h1')) !== '벽지 고르기', '지운 대화가 열려 있어요');
    await t.until(async () => JSON.stringify(await t.get('/trash')).includes('벽지 고르기'), '최근 삭제에 없어요');
  });
}

async function running(t) {
  await t.check('하는 중인 스레드 메뉴: 잠시 멈추기를 누르면 멈추고 이어 하기로 이어 감', async () => {
    const l = await t.give('오래 걸리는 값 견줘 줘', { want: 'run', room: HOME });
    const paused = async () => (await t.state()).paused_jobs?.length ?? 0;
    await choose(t, leaf('값 견주기'), '잠시 멈추기');
    await t.until(paused, '멈추지 않아요');
    await choose(t, leaf('값 견주기'), '이어 하기');
    await t.until(async () => !await paused(), '이어 가지 않아요');
    await t.phase(l.id, 'run');
  });
  await t.check('하는 중인 스레드 지우기: 멈추고 지울지 물어보고, 그러라고 하면 지워짐', async () => {
    await choose(t, leaf('값 견주기'), '지우기');
    await t.sees(/AI 가 하는 일이 있어요/);
    await t.press(t.page.locator('#ctx button').filter({ hasText: '멈추고 지우기' }));
    await t.gone(leaf('값 견주기'));
  }, { fine: /409 POST/ });
}

async function ofProject(t) {
  await t.check('프로젝트 메뉴의 스레드에 나눠 맡기기: 보낼 곳을 고르는 창이 나옴', async () => {
    await t.press(project(HOME));
    await choose(t, project(HOME), '스레드에 나눠 맡기기');
    await t.sees('#choices ' + does('all-targets'));
    await t.button('취소');
  });
  await t.check('프로젝트 메뉴의 프로젝트 메모: 설명과 담아 둔 메모가 보임', async () => {
    await t.press(project(HOME));
    await choose(t, project(HOME), '프로젝트 메모');
    await t.sees(new RegExp(HOME + '에 대한 것'));
    await t.keys('Escape');
  });
  await t.check('프로젝트 메뉴의 만든 것: 그 프로젝트에서 만든 것만 나옴', async () => {
    await choose(t, project(HOME), /^만든 것 1$/);
    await t.sees('#tool-list .item');
    await t.same(() => t.count('#tool-list .item'), 1, '다른 프로젝트의 것이 섞였어요');
    await t.press('#rail ' + does('main'));
  });
  await t.check('프로젝트 맨 위에 고정, 고정 풀기', async () => {
    const order = () => t.page.locator('#tree .pj').evaluateAll(all => all.map(b => b.dataset.p).filter(Boolean).join());
    await choose(t, project(TRIP), '맨 위에 고정');
    await t.same(order, `${TRIP},${HOME}`, '맨 위로 오지 않아요');
    await t.until(async () => (await card(t, TRIP)).pinned, '몸통에 고정이 없어요');
    await choose(t, project(TRIP), '고정 풀기');
    await t.until(async () => !(await card(t, TRIP)).pinned, '고정이 풀리지 않아요');
  });
  await t.check('프로젝트 알림 조용히, 알림 다시 받기', async () => {
    const muted = async () => (await t.state()).notice.mute.projects.includes(TRIP);
    await choose(t, project(TRIP), '알림 조용히');
    await t.until(muted, '꺼지지 않아요');
    await choose(t, project(TRIP), '알림 다시 받기');
    await t.until(async () => !await muted(), '다시 켜지지 않아요');
  });
  await t.check('프로젝트 권한: 고른 단계가 이 프로젝트에 적용되고 기본값으로 돌아옴', async () => {
    const level = async () => (await t.get('/desktop')).permission.level_projects[TRIP] ?? '기본값';
    for (const [name, want] of [['Manual', 'manual'], ['Basic', 'basic'], ['기본값', '기본값']]) {
      await choose(t, project(TRIP), /^권한/);
      await t.press(t.page.locator('#ctx button').filter({ hasText: name }));
      await t.same(level, want, `${name} 로 바뀌지 않아요`);
    }
  });
  await t.check('프로젝트 이름 바꾸기: 열어 둔 화면과 스레드까지 새 이름을 따라감', async () => {
    await t.press(project(TRIP));
    await choose(t, project(TRIP), '이름 바꾸기');
    await t.write('.sb-menu input', '가족 여행');
    await t.keys('Enter');
    await t.sees(project('가족 여행'));
    await t.gone(project(TRIP));
    await t.same(() => t.text('#messages h1'), '가족 여행', '열린 화면의 이름이 그대로예요');
    await t.until(async () => (await t.threads()).some(l => l.title === '바다 여행지 찾기' && l.project === '가족 여행'), '스레드가 따라가지 않아요');
  });
  await t.check('권한을 정하고 조용히 둔 프로젝트의 이름을 바꾸면: 새 이름에도 그대로 남음', async () => {
    const now = async () => [(await t.get('/desktop')).permission.level_projects, (await t.state()).notice.mute.projects];
    await choose(t, project('가족 여행'), /^권한/);
    await t.press(t.page.locator('#ctx button').filter({ hasText: 'Manual' }));
    await t.until(async () => (await now())[0]['가족 여행'] === 'manual', '단계가 정해지지 않아요');
    await choose(t, project('가족 여행'), '알림 조용히');
    await t.until(async () => (await now())[1].includes('가족 여행'), '조용해지지 않아요');
    await choose(t, project('가족 여행'), '이름 바꾸기');
    await t.write('.sb-menu input', '겨울 여행');
    await t.keys('Enter');
    await t.sees(project('겨울 여행'));
    await t.until(async () => (await now())[0]['겨울 여행'] === 'manual', '권한이 새 이름을 따라오지 않아요');
    await t.until(async () => (await now())[1].join() === '겨울 여행', '알림 조용히가 새 이름을 따라오지 않아요');
    await choose(t, project('겨울 여행'), '이름 바꾸기');
    await t.write('.sb-menu input', '가족 여행');
    await t.keys('Enter');
    await t.sees(project('가족 여행'));
  });
  await t.check('프로젝트 지우기: 스레드와 함께 빠지고, 실행 취소로 함께 돌아옴', async () => {
    await choose(t, project('가족 여행'), '지우기');
    await t.gone(project('가족 여행'));
    await t.button('실행 취소');
    await t.sees(project('가족 여행'));
    await t.until(async () => (await t.threads()).some(l => l.title === '바다 여행지 찾기' && l.project === '가족 여행'), '스레드가 함께 돌아오지 않아요');
  });
}
