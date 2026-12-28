// 틀: 위 줄(뒤로, 앞으로, 프로젝트, 접고 펴기, 화면 구성, 새 창), 왼쪽 메뉴, 아래 줄, 끊겼을 때.
import { does, nap, WIN } from '../hand.mjs';

export const title = '틀';
const LAYER = '#layer', SHEET = '#layer .sheet', SHELL = '#shell', TOAST = '#toast';

export async function run(t) {
  await t.start();
  await t.post('/projects', { name: '가게', about: '' });
  await t.post('/projects', { name: '여행', about: '' });
  await t.give('오늘 매출 정리해 줘', { room: '가게' });
  await t.give('여름 휴가 갈 곳 알려 줘', { room: '여행' });
  await t.reload();
  await t.sees('#home-drop', 40);
  await rail(t);
  await trail(t);
  await projects(t);
  await layout(t);
  await panels(t);
  await status(t);
  await lost(t);
}

const rail1 = name => `#rail ${does(name)}`;
const has = (t, name) => async () => (await t.attr(SHELL, 'class')).split(' ').includes(name);
const chosen = (t, name) => () => t.attr(rail1(name), 'aria-current');
/// 열린 화면의 이름. 메모는 제목 자리에 칸 셋이 있어 그 줄의 이름을 읽는다.
const named = async t => await t.attr('#tool-head h1, .dig-tabs', 'aria-label') || t.text('#tool-head h1');

/// 왼쪽 메뉴: 누른 화면이 열리고, 그 자리에 있다고 보인다.
async function rail(t) {
  for (const [name, word] of [['memo', '메모'], ['made', '만든 것'], ['auto', '자동화'], ['history', '기록'], ['inbox', '내 차례']]) {
    await t.check(`왼쪽 메뉴 › ${word}: 그 화면이 열리고 그 줄이 골라진 것으로 보임`, async () => {
      await t.press(rail1(name));
      await t.same(chosen(t, name), 'page', '메뉴가 골라지지 않아요');
      await t.same(() => named(t), word, '다른 화면이 열렸어요');
      if (await t.attr(rail1('home'), 'aria-current')) throw Error('홈도 함께 골라져 있어요');
    });
  }
  await t.check('왼쪽 메뉴 › 작업실: 마지막에 보던 곳이나 첫 프로젝트가 열림', async () => {
    await t.press(rail1('main'));
    await t.same(chosen(t, 'main'), 'page', '메뉴가 골라지지 않아요');
    await t.same(has(t, 'is-home'), false, '홈에 그대로 있어요');
    await t.sees('#tree');
  });
  await t.check('왼쪽 메뉴 › 홈: 홈으로 돌아오고 바로 쓸 수 있게 칸에 들어가 있음', async () => {
    await t.press(rail1('home'));
    await t.same(has(t, 'is-home'), true, '홈이 열리지 않아요');
    await t.page.keyboard.type('바로 씀');
    await t.same(() => t.page.inputValue('#entry'), '바로 씀', '칸에 들어가 있지 않아요');
    await t.write('#entry', '');
  });
  await t.check('위 줄의 plop: 어디서든 누르면 홈으로 옴', async () => {
    await t.press(rail1('memo'));
    await t.press('#bar ' + does('home'));
    await t.same(has(t, 'is-home'), true, '홈이 열리지 않아요');
  });
  await t.check('왼쪽 메뉴 › 설정: 설정이 열리고, 닫으면 있던 곳에 돌아옴', async () => {
    await t.press(rail1('preferences'));
    await t.sees('#wdS');
    await t.press('[data-act=setback]');
    await t.gone('#wdS');
    await t.same(has(t, 'is-home'), true, '홈으로 돌아오지 않아요');
  });
}

/// 뒤로, 앞으로.
async function trail(t) {
  const off = name => () => t.page.locator(`[data-do=${name}]`).isDisabled();
  await t.check('뒤로, 앞으로: 온 길을 되짚고, 더 갈 곳이 없으면 꺼짐', async () => {
    await t.press(rail1('memo'));
    await t.press(rail1('history'));
    await t.same(off('forward'), true, '앞이 없는데 켜져 있어요');
    await t.press(does('back'));
    await t.same(() => named(t), '메모', '뒤로 가지 않아요');
    await t.press(does('back'));
    await t.same(has(t, 'is-home'), true, '홈까지 돌아오지 않아요');
    await t.press(does('forward'));
    await t.press(does('forward'));
    await t.same(() => named(t), '기록', '앞으로 가지 않아요');
    await t.same(off('forward'), true, '끝까지 왔는데 켜져 있어요');
    await t.press(rail1('home'));
  });
}

/// 위 줄의 프로젝트 이름. 작업실에서만 보인다.
async function projects(t) {
  const crumb = '#crumb ' + does('project-menu');
  const name = () => t.text(crumb);
  await t.check('프로젝트 메뉴 › 프로젝트: 고른 프로젝트로 옮겨 감', async () => {
    await t.press(rail1('main'));
    await t.press(crumb);
    await t.press(`${LAYER} ${does('project', { p: '여행' })}`);
    await t.gone(SHEET);
    await t.same(name, '여행', '옮겨 가지 않아요');
    await t.press(crumb);
    await t.press(`${LAYER} ${does('project', { p: '가게' })}`);
    await t.same(name, '가게', '옮겨 가지 않아요');
  });
  await t.check('프로젝트 메뉴 › 새 프로젝트: 이름이 없거나 같으면 만들지 않고, 새 이름이면 만들어 옮겨 감', async () => {
    await t.press(crumb);
    await t.press(`${LAYER} ${does('new-project')}`);
    await t.press(`${LAYER} ${does('create')}`);
    await t.sees('#project-name');
    await t.write('#project-name', '가게');
    await t.keys('Enter');
    await t.sees(`${TOAST} >> text=같은 이름의 프로젝트가 있어요`);
    await t.write('#project-name', '이사 준비');
    await t.write('#project-about', '9월에 이사해요');
    await t.press(`${LAYER} ${does('create')}`);
    await t.gone(SHEET);
    await t.same(name, '이사 준비', '새 프로젝트로 옮겨 가지 않아요');
    const made = (await t.get('/desktop')).projects.find(p => p.name === '이사 준비');
    if (made?.about !== '9월에 이사해요') throw Error('설명이 남지 않았어요: ' + JSON.stringify(made));
  });
  await t.check('새 프로젝트 › 취소: 만들지 않고 닫힘', async () => {
    await t.press(crumb);
    await t.press(`${LAYER} ${does('new-project')}`);
    await t.write('#project-name', '만들지 않을 것');
    await t.press(`${LAYER} ${does('dismiss')} >> text=취소`);
    await t.gone(SHEET);
    if ((await t.get('/desktop')).projects.some(p => p.name === '만들지 않을 것')) throw Error('취소했는데 만들어졌어요');
  });
  await t.check('프로젝트 메뉴 › 홈에서 맡기기: 홈으로 감', async () => {
    await t.press(crumb);
    await t.press(`${LAYER} ${does('general')}`);
    await t.same(has(t, 'is-home'), true, '홈이 열리지 않아요');
    if (await t.count('#crumb button')) throw Error('홈인데 프로젝트 이름이 남아 있어요');
  });
}

/// 화면 구성 창.
async function layout(t) {
  const open = async () => { await t.press(does('layout')); await t.sees(SHEET); };
  await t.check('화면 구성 › 화면 스타일: 다크와 라이트가 눈에 다르게 바뀌고, 다시 읽어도 남음', async () => {
    const ground = () => t.find('#statusbar').first().evaluate(el => el.getRootNode().host.dataset.theme + ' ' + getComputedStyle(el).color);
    await open();
    await t.press(`${LAYER} ${does('theme', { value: 'k' })}`);
    await t.same(() => t.attr(`${LAYER} ${does('theme', { value: 'k' })}`, 'aria-pressed'), 'true', '다크가 골라지지 않아요');
    await nap(500);
    const dark = await ground();
    await t.press(`${LAYER} ${does('theme', { value: 'w' })}`);
    await t.until(async () => (await ground()) !== dark, '라이트로 바꿔도 바탕이 그대로예요');
    const light = await ground();
    await t.keys('Escape');
    await t.reload();
    await t.sees('#home-drop');
    await t.same(ground, light, '다시 읽으니 라이트가 남아 있지 않아요');
    await open();
    await t.same(() => t.attr(`${LAYER} ${does('theme', { value: 'w' })}`, 'aria-pressed'), 'true', '고른 것이 남아 있지 않아요');
    await t.press(`${LAYER} ${does('theme', { value: 'a' })}`);
    await t.same(() => t.attr(`${LAYER} ${does('theme', { value: 'a' })}`, 'aria-pressed'), 'true', '자동이 골라지지 않아요');
    await t.keys('Escape');
  });
  await t.check('화면 구성 › 보기 방식: 자세히와 간단히가 바뀌고, 다시 읽어도 남음', async () => {
    await open();
    await t.press(`${LAYER} ${does('view', { v: 'expert' })}`);
    await t.same(has(t, 'is-easy'), false, '자세히로 바뀌지 않아요');
    await t.keys('Escape');
    await t.reload();
    await t.same(has(t, 'is-easy'), false, '다시 읽으니 자세히가 남아 있지 않아요');
    await open();
    await t.press(`${LAYER} ${does('view', { v: 'simple' })}`);
    await t.same(has(t, 'is-easy'), true, '간단히로 바뀌지 않아요');
    await t.keys('Escape');
  });
  await t.check('화면 구성: Esc 와 바깥 누르기로 닫힘', async () => {
    for (const how of [() => t.keys('Escape'), () => t.page.mouse.click(300, 700)]) {
      await open();
      await how();
      await t.gone(SHEET);
    }
  });
}

/// 작업실에서 접고 펴는 단추들과, 화면 구성의 크게 보기.
async function panels(t) {
  const toggle = (name, cls) => async () => {
    const was = await has(t, cls)();
    await t.press('.panels ' + does(name));
    await t.same(has(t, cls), !was, '한 번 눌러도 그대로예요');
    await t.press('.panels ' + does(name));
    await t.same(has(t, cls), was, '다시 눌러도 돌아오지 않아요');
  };
  await t.check('프로젝트 목록의 새 스레드: 보던 프로젝트에 새로 맡기는 창이 열림', async () => {
    await t.press(rail1('main'));
    await t.press('#projects .new-thread');
    await t.same(() => t.text('#dialog-title'), '새 스레드', '새로 맡기는 창이 열리지 않아요');
    await t.keys('Escape');
    await t.gone('.sheet');
    await t.press(rail1('home'));
  });
  await t.check('위 줄 › 프로젝트 목록 접기: 접히고 다시 펴짐', async () => {
    await t.press(rail1('main'));
    await t.press('#crumb ' + does('project-menu'));
    await t.press(`${LAYER} ${does('project', { p: '가게' })}`);
    await toggle('sidebar', 'no-tree')();
  });
  await t.check('위 줄 › 검토 창 접기: 접히고 다시 펴짐', toggle('inspector', 'no-inspector'));
  await t.check('위 줄 › 활동과 터미널: 자세히에서만 보이고, 접히고 다시 펴짐', async () => {
    if (await t.count('.panels ' + does('activity'))) throw Error('간단히인데 보여요');
    await view(t, 'expert');
    await toggle('activity', 'no-activity')();
    await view(t, 'simple');
  });
  await t.check('화면 구성 › 대화만 크게 보기: 양옆이 접히고, Esc 로 돌아옴', async () => {
    const was = [await has(t, 'no-tree')(), await has(t, 'no-inspector')()].join();
    await pick(t, 'focus');
    await t.same(async () => [await has(t, 'no-tree')(), await has(t, 'no-inspector')()].join(), 'true,true', '양옆이 남아 있어요');
    await t.press('#messages');
    await t.keys('Escape');
    await t.same(async () => [await has(t, 'no-tree')(), await has(t, 'no-inspector')()].join(), was, 'Esc 로 돌아오지 않아요');
  });
  await t.check('화면 구성 › 나란히 보기: 접어 둔 목록과 검토 창이 함께 펴짐', async () => {
    await pick(t, 'focus');
    await pick(t, 'spread');
    await t.same(async () => [await has(t, 'no-tree')(), await has(t, 'no-inspector')()].join(), 'false,false', '펴지지 않은 것이 있어요');
  });
  await t.check('화면 구성 › 기본 너비로 되돌리기: 끌어서 바꾼 너비가 돌아옴', async () => {
    const wide = () => t.attr('#west', 'aria-valuenow');
    const was = await wide();
    await t.drag('#west', [-30, 0]);
    await t.until(async () => (await wide()) !== was, '끌어도 너비가 바뀌지 않아요');
    await pick(t, 'reset');
    await t.same(wide, was, '너비가 돌아오지 않아요');
  });
  await t.check('위 줄 › 새 창으로 열기: 같은 plop 이 새 창으로 열림', async () => {
    await t.outside(() => t.press(does('pop')), new RegExp(`127\\.0\\.0\\.1:${t.plop.port}`));
  });
}

async function pick(t, name, more) {
  await t.press(does('layout'));
  await t.press(`${LAYER} ${does(name, more)}`);
  if (await t.count(SHEET)) await t.keys('Escape');
  await t.gone(SHEET);
}

const view = (t, v) => pick(t, 'view', { v });

/// 아래 줄.
async function status(t) {
  await t.check('아래 줄 › 내 차례와 새 결과: 새로 끝난 수가 보이고, 누르면 내 차례가 열림', async () => {
    const line = await t.give('추석 연휴 할 일 정리해 줘', { room: '가게' });
    await t.press(rail1('main'));
    await t.sees(`#statusbar ${does('inbox')}`);
    await t.press(`#statusbar ${does('inbox')}`);
    await t.same(chosen(t, 'inbox'), 'page', '내 차례가 열리지 않아요');
    await t.post(`/threads/${line.id}/seen`);
    await t.press(rail1('home'));
  });
  await t.check('아래 줄 › 연결 상태: 이 PC 에 이어져 있다고 말하고, 다시 연결을 누르면 그대로 이어져 있음', async () => {
    await t.press(`#statusbar ${does('device')}`);
    await t.sees(`${LAYER} >> text=이 PC · 연결됨`);
    await t.press(`${LAYER} ${does('reload')}`);
    await nap(500);
    if (await t.count(SHEET)) await t.keys('Escape');
    await t.same(() => t.text(`#statusbar ${does('device')}`), '이 PC', '연결 표시가 바뀌었어요');
  });
  await t.check('아래 줄 › 연결 상태 › PC와 기기 설정: 설정의 PC 가 열림', async () => {
    await t.press(`#statusbar ${does('device')}`);
    await t.press(`${LAYER} ${does('mac-settings')}`);
    await t.sees('#wdS');
    await t.sees('#wdS >> text=내 PC');
    await t.press('[data-act=setback]');
    await t.gone('#wdS');
  });
  await t.check('아래 줄 › 사용량: 설정의 사용량이 열림', async () => {
    await t.press(`#statusbar ${does('usage')}`);
    await t.sees('#wdS');
    await t.sees('#wdS >> text=사용량');
    await t.press('[data-act=setback]');
    await t.gone('#wdS');
  });
}

/// 몸통이 잠깐 꺼졌을 때. 닿지 않는 요청은 이 동안에는 그럴 만하다.
async function lost(t) {
  if (WIN) return t.cannot('몸통이 잠깐 꺼졌을 때의 화면', '윈도우에서는 몸통을 끄면 창도 함께 닫혀요');
  await t.check('몸통이 꺼지면: 연결 끊김으로 보이고 쓰던 글은 남으며, 다시 켜지면 저절로 이어짐', async () => {
    await t.write('#entry', '끊겨도 남아야 하는 글');
    await t.plop.rest();
    await t.same(() => t.text(`#statusbar ${does('device')}`), '연결 끊김', '끊긴 것을 말하지 않아요');
    await t.keys('Enter');
    await t.sees(TOAST);
    await t.same(() => t.page.inputValue('#entry'), '끊겨도 남아야 하는 글', '보내지 못했는데 글이 사라졌어요');
    await t.plop.wake();
    await t.until(async () => (await t.text(`#statusbar ${does('device')}`)) === '이 PC', '다시 켜져도 이어지지 않아요', 40);
    await t.write('#entry', '');
  }, { fine: /./, seconds: 90 });
}
