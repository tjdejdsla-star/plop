// 작업실의 왼쪽: 프로젝트와 스레드 목록, 찾기, 거르기, 접기, 새 프로젝트, 칸 너비.
import { does } from '../hand.mjs';
import { beside } from '../panel.mjs';

export const title = '작업실: 프로젝트 목록';

const project = p => '#tree ' + does('project', { p });
const fold = p => '#tree ' + does('fold', { p });
const names = t => t.page.locator('#tree .pj').evaluateAll(all => all.map(b => b.getAttribute('aria-label')));
const leaves = t => t.page.locator('#tree .leaf .grow').evaluateAll(all => all.map(b => b.textContent));
const same = (t, ask, want, why) => t.same(async () => (await ask(t)).join(' | '), want.join(' | '), why);
const cards = async t => (await t.get('/projects/cards')).projects;
/// 작업실의 목록에서 점검 하나를 시작한다. 앞의 것이 틀려 창이 열려 있어도 뒤의 것이 볼 만하게 닫고 간다.
const check = (t, what, how, more) => t.check(what, async () => {
  if (await t.count('#layer .sheet')) await t.keys('Escape');
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await how();
}, more);

export async function run(t) {
  await t.start();
  await empty(t);
  await making(t);
  await states(t);
  await finding(t);
  await filtering(t);
  await folding(t);
  await opening(t);
  await widths(t);
}

/// 아직 아무것도 맡기지 않았을 때.
async function empty(t) {
  await t.check('빈 작업실: 맡기러 가기를 누르면 홈의 쓰는 칸으로 감', async () => {
    await t.press('#rail ' + does('main'));
    await t.sees(/아직 프로젝트가 없어요/);
    await t.press('#library ' + does('home'));
    await t.sees('#home-main');
    await t.sees('#entry:focus');
  });
  await t.check('빈 작업실을 열어 둔 채 첫 일이 생기면: 누르지 않아도 목록에 나타남', async () => {
    await t.press('#rail ' + does('main'));
    await t.sees(/아직 프로젝트가 없어요/);
    t.acts([{ when: /강릉/, plan: { title: '강릉 숙소 찾기' }, do: [{ end: '요약: 바다가 보이는 숙소 셋을 골랐어요.\n파일: 없음' }] }]);
    await t.give('강릉 숙소 찾아 줘');
    await t.sees('#tree .leaf', 12);
    await t.gone(/아직 프로젝트가 없어요/);
  });
}

async function making(t) {
  const open = () => t.press('#pj-head ' + does('new-project'));
  for (const [how, leave] of [['취소를 누르면', () => t.button('취소')], ['Esc 를 누르면', () => t.keys('Escape')], ['창 바깥을 누르면', () => t.page.mouse.click(700, 740)]]) {
    await check(t, `새 프로젝트: ${how} 만들지 않고 닫힘`, async () => {
      await open();
      await t.write('#project-name', '안 만들 것');
      await leave();
      await t.gone('#project-name');
      if ((await cards(t)).some(p => p.name === '안 만들 것')) throw Error('닫았는데 프로젝트가 생겼어요');
    });
  }
  await check(t, '새 프로젝트: 이름을 비우고 만들기를 누르면 만들지 않고 이름 칸으로 돌아감', async () => {
    await open();
    await t.write('#project-about', '설명만 적음');
    await t.button('만들기');
    await t.sees('#project-name:focus');
    await t.keys('Escape');
    if ((await cards(t)).length) throw Error('이름이 없는데 만들어졌어요');
  });
  await check(t, '새 프로젝트: 이름과 설명을 쓰고 만들기를 누르면 목록에 생기고 그 프로젝트가 열림', async () => {
    await open();
    await t.write('#project-name', '여행');
    await t.write('#project-about', '여름에 가족과 갈 곳');
    await t.button('만들기');
    await t.sees(project('여행'));
    await t.same(() => t.text('#messages h1'), '여행', '새 프로젝트가 열리지 않아요');
    const made = (await cards(t)).find(p => p.name === '여행');
    if (!made) throw Error('몸통에 프로젝트가 없어요');
    await t.press('#messages ' + does('project-note'));
    await t.sees(/여름에 가족과 갈 곳/);
    await t.keys('Escape');
  });
  await check(t, '볼 결과가 없는 프로젝트의 만든 것 보기: 누르면 만든 것 화면으로 감', async () => {
    await t.press(project('여행'));
    await beside(t);
    await t.press('#output ' + does('made'));
    await t.same(() => t.attr('#rail ' + does('made'), 'aria-current'), 'page', '만든 것 화면이 아니에요');
    await t.press('#rail ' + does('main'));
  });
  await check(t, '새 프로젝트: 이름을 쓰고 Enter 를 눌러도 만들어짐', async () => {
    await open();
    await t.write('#project-name', '집 고치는 곳');
    await t.keys('Enter');
    await t.sees(project('집 고치는 곳'));
    await t.until(async () => (await cards(t)).some(p => p.name === '집 고치는 곳'), '몸통에 프로젝트가 없어요');
  });
  await check(t, '새 프로젝트: 있는 이름이면 만들지 않고 알려 줌', async () => {
    const had = (await cards(t)).length;
    await open();
    await t.write('#project-name', '여행');
    await t.button('만들기');
    await t.sees(/같은 이름의 프로젝트가 있어요/);
    await t.keys('Escape');
    if ((await cards(t)).length !== had) throw Error('프로젝트 수가 바뀌었어요');
  });
}

/// 상태마다 스레드 하나씩. 목록의 뒤 점검이 이것을 쓴다.
async function states(t) {
  await check(t, '여러 상태의 스레드: 상태마다 제 표시로 목록에 나옴', async () => {
    t.acts([
      { when: /허락/, plan: { title: '표 만드는 도구 깔기' }, do: [{ ask: 'winget install Foo', why: '표를 만들려고' }, { end: '요약: 깔았어요.\n파일: 없음' }] },
      { when: /나중/, plan: { title: '커튼 고르기' }, do: [{ ask: 'winget install Bar', why: '치수를 재려고' }, { end: '요약: 골랐어요.\n파일: 없음' }] },
      { when: /오래/, plan: { title: '벽지 값 견주기' }, do: [{ say: '값을 모으고 있어요.' }, { wait: 600 }] },
      { when: /본 것/, plan: { title: '전등 고르기' }, do: [{ end: '요약: 전등 셋을 골랐어요.\n파일: 없음' }] },
      { when: /새 것/, plan: { title: '문고리 바꾸기' }, do: [{ end: '요약: 문고리를 골랐어요.\n파일: 없음' }] },
    ]);
    const home = { room: '집 고치는 곳' };
    await t.give('허락 받아 표 도구 깔아 줘', { want: 'me', ...home });
    const later = await t.give('나중에 할 커튼 골라 줘', { want: 'me', ...home });
    await t.post(`/threads/${later.id}/later`, { until: Date.now() / 1000 + 7200 });
    await t.give('오래 걸리는 벽지 값 견줘 줘', { want: 'run', ...home });
    const old = await t.give('본 것이 될 전등 골라 줘', home);
    await t.post(`/threads/${old.id}/seen`);
    await t.give('새 것으로 남을 문고리 골라 줘', home);
    const sign = name => t.page.locator('#tree .leaf', { hasText: name }).locator('.state').getAttribute('data-state');
    for (const [name, want] of [['표 만드는 도구 깔기', 'me'], ['벽지 값 견주기', 'run'], ['문고리 바꾸기', 'new'], ['커튼 고르기', 'wait']]) {
      await t.same(() => sign(name), want, `${name} 의 표시가 달라요`);
    }
    await t.sees('#tree .leaf:has-text("전등 고르기"):not(:has(.state))');   // 다 본 것에는 표시가 없다
  }, { seconds: 90 });
}

async function finding(t) {
  const start = () => t.press('#pj-head ' + does('tree-search'));
  await check(t, '목록에서 찾기: 쓰는 대로 이름이 맞는 스레드만 남음', async () => {
    await start();
    await t.sees('#find:focus');
    await t.page.keyboard.type('벽지');
    await same(t, leaves, ['벽지 값 견주기'], '찾은 것이 달라요');
    await t.write('#find', '여행');
    await same(t, names, ['여행'], '이름이 맞는 프로젝트만 나와야 해요');
  });
  await check(t, '목록에서 찾기: 없는 말이면 없다고 하고, 모두 보기로 돌아옴', async () => {
    if (!await t.count('#find')) await start();
    await t.write('#find', '없는말');
    await t.sees(/찾은 것이 없어요/);
    await t.press('#tree ' + does('clear-filter'));
    await t.until(async () => (await leaves(t)).length > 4, '목록이 돌아오지 않아요');
    await t.same(() => t.page.inputValue('#find'), '', '찾는 말이 남아 있어요');
  });
  for (const [how, leave] of [['Esc', () => t.keys('Escape')], ['x', () => t.press('#pj-search ' + does('tree-search'))]]) {
    await check(t, `목록에서 찾기: ${how} 로 닫으면 목록이 다 돌아옴`, async () => {
      if (!await t.count('#find')) await start();
      await t.write('#find', '벽지');
      await same(t, leaves, ['벽지 값 견주기'], '찾은 것이 달라요');
      await leave();
      await t.gone('#find');
      await t.until(async () => (await leaves(t)).length > 4, '목록이 돌아오지 않아요');
    });
  }
}

async function filtering(t) {
  const pick = async k => { await t.press('#filter ' + does('filter')); await t.press('#layer ' + does('by-state', { k })); };
  for (const [k, name, want] of [
    ['me', '내 차례', ['표 만드는 도구 깔기']], ['run', '하는 중', ['벽지 값 견주기']], ['new', '새 결과', ['문고리 바꾸기']],
    ['wait', '기다림', ['커튼 고르기']], ['done', '완료', ['전등 고르기']],
  ]) {
    await check(t, `상태로 거르기: ${name} 만 남음`, async () => {
      await pick(k);
      await t.until(async () => (await leaves(t)).join() && (await leaves(t)).every(n => want.includes(n) || k === 'new' || k === 'done'), `${name} 이 아닌 것이 있어요`);
      if (!(await leaves(t)).includes(want[0])) throw Error(`${want[0]} 이 없어요: ${await leaves(t)}`);
      const signs = await t.page.locator('#tree .leaf .state').evaluateAll(all => all.map(e => e.dataset.state));
      if (signs.some(s => s !== k)) throw Error(`다른 상태가 섞였어요: ${signs}`);
    });
  }
  await check(t, '상태로 거르기: 모두를 고르면 다 돌아옴', async () => {
    await pick('');
    await t.until(async () => (await leaves(t)).length > 5, '목록이 돌아오지 않아요');
    await t.same(() => t.text('#filter'), '모두', '거르기 단추가 모두가 아니에요');
  });
  await check(t, '상태로 거르기: 맞는 스레드가 없으면 모두 보기로 돌아올 수 있음', async () => {
    await pick('me');
    await t.press('#pj-head ' + does('tree-search'));
    await t.write('#find', '벽지');
    await t.sees(/찾은 것이 없어요/);
    await t.press('#tree ' + does('clear-filter'));
    await t.until(async () => (await leaves(t)).length > 5, '목록이 돌아오지 않아요');
    await t.keys('Escape');
    await t.press('#pj-search ' + does('tree-search'));
  });
}

async function folding(t) {
  await check(t, '프로젝트 접기: 스레드가 가려지고 상태 수가 나오며, 다시 읽어도 접혀 있음', async () => {
    await t.press(fold('집 고치는 곳'));
    await t.gone('#tree .leaf >> text=벽지 값 견주기');
    await t.sees('#tree .pj[data-p="집 고치는 곳"] .state');
    await t.reload();
    await t.press('#rail ' + does('main'));
    await t.sees(fold('여행'));
    await t.same(() => t.attr(fold('집 고치는 곳'), 'aria-expanded'), 'false', '다시 읽으니 펼쳐져 있어요');
  });
  await check(t, '프로젝트 펼치기: 스레드가 다시 보임', async () => {
    if (await t.attr(fold('집 고치는 곳'), 'aria-expanded') === 'true') await t.press(fold('집 고치는 곳'));
    await t.press(fold('집 고치는 곳'));
    await t.sees('#tree .leaf >> text=벽지 값 견주기');
  });
  await check(t, '프로젝트 모두 접기, 모두 펼치기', async () => {
    const all = () => t.page.locator('#tree ' + does('fold')).evaluateAll(l => l.map(b => b.getAttribute('aria-expanded')).join());
    await t.press('#filter ' + does('filter'));
    await t.press(/^프로젝트 모두 접기$/);
    await t.same(all, 'false,false,false', '다 접히지 않았어요');
    await t.press('#filter ' + does('filter'));
    await t.press(/^프로젝트 모두 펼치기$/);
    await t.same(all, 'true,true,true', '다 펼쳐지지 않았어요');
  });
  await check(t, '그 밖의 일을 누르면: 접히고 다시 펼쳐짐', async () => {
    await t.press(project(''));
    await t.gone('#tree .leaf >> text=강릉 숙소 찾기');
    await t.press(project(''));
    await t.sees('#tree .leaf >> text=강릉 숙소 찾기');
  });
}

async function opening(t) {
  await check(t, '프로젝트를 누르면: 그 프로젝트의 대화가 열림', async () => {
    await t.press(project('집 고치는 곳'));
    await t.same(() => t.text('#messages h1'), '집 고치는 곳', '다른 것이 열렸어요');
    await t.sees('#messages >> text=벽지 값 견주기');
  });
  await check(t, '스레드를 누르면: 그 스레드의 대화가 열리고 목록에 골라져 보임', async () => {
    await t.press('#tree .leaf >> text=문고리 바꾸기');
    await t.same(() => t.text('#messages h1'), '문고리 바꾸기', '다른 것이 열렸어요');
    await t.sees('#messages >> text=문고리를 골랐어요');
    await t.same(() => t.page.locator('#tree .leaf[aria-current=page] .grow').textContent(), '문고리 바꾸기', '골라져 보이지 않아요');
  });
  await check(t, '목록에서 위아래 화살표와 Enter 로: 다른 스레드로 옮겨 감', async () => {
    await t.page.locator('#tree .leaf', { hasText: '문고리 바꾸기' }).focus();
    await t.keys('ArrowDown', 'Enter');
    await t.until(async () => (await t.text('#messages h1')) !== '문고리 바꾸기', '옮겨 가지 않아요');
    await t.keys('ArrowUp', 'Enter');
    await t.same(() => t.text('#messages h1'), '문고리 바꾸기', '돌아오지 않아요');
  });
  await check(t, '위 줄의 프로젝트 이름을 누르면: 고르는 창이 나오고 고른 프로젝트로 감', async () => {
    await t.press('#crumb ' + does('project-menu'));
    await t.press('#layer ' + does('project', { p: '여행' }));
    await t.same(() => t.text('#messages h1'), '여행', '고른 프로젝트가 열리지 않아요');
  });
  await check(t, '뒤로와 앞으로: 보던 자리를 차례로 오감', async () => {
    await t.press(project('집 고치는 곳'));
    await t.press('#bar ' + does('back'));
    await t.same(() => t.text('#messages h1'), '여행', '뒤로 가지 않아요');
    await t.press('#bar ' + does('forward'));
    await t.same(() => t.text('#messages h1'), '집 고치는 곳', '앞으로 가지 않아요');
  });
  await check(t, '목록 위의 물방울을 누르면: 홈으로 감', async () => {
    await t.press('#projects .water');
    await t.sees('#home-main');
  });
}

/// 첫 창(1180)에서는 두 칸이 이미 가장 넓어 좁히는 쪽으로 해 본다.
async function widths(t) {
  const wide = id => t.page.locator(id).evaluate(e => Math.round(e.getBoundingClientRect().width));
  const near = (id, want, why) => t.until(async () => Math.abs(await wide(id) - want) < 3, why, 6);
  for (const [grip, pane, name, less, more] of [['#west', '#projects', '목록', 'ArrowLeft', 'ArrowRight'], ['#east', '#inspect', '검토 창', 'ArrowRight', 'ArrowLeft']]) {
    const go = async () => { await t.press('#tree .leaf >> text=문고리 바꾸기'); if (pane === '#inspect') await beside(t); await t.sees(grip); };
    await check(t, `${name} 너비 손잡이: 끌면 끈 만큼 바뀌고, 다시 읽어도 그대로`, async () => {
      await go();
      const from = await wide(pane);
      await t.drag(grip, [less === 'ArrowLeft' ? -24 : 24, 0]);
      await near(pane, from - 24, `끈 만큼 바뀌지 않아요(처음 ${from})`);
      await t.reload();
      await t.press('#rail ' + does('main'));
      await go();
      await near(pane, from - 24, '다시 읽으니 너비가 달라요');
    });
    await check(t, `${name} 너비 손잡이: 화살표로 조금씩 바뀌고, 두 번 누르면 처음 너비로`, async () => {
      await go();
      await t.find(grip).dblclick();
      const from = await wide(pane);
      await t.page.locator(grip).focus();
      await t.keys(less);
      await near(pane, from - 15, `화살표로 좁아지지 않아요(처음 ${from})`);
      await t.keys(more);
      await near(pane, from, '반대 화살표로 돌아오지 않아요');
      await t.keys(less, less);
      await t.find(grip).dblclick();
      await near(pane, from, '두 번 눌러도 처음 너비가 아니에요');
    });
  }
}
