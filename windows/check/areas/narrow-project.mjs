// 좁은 창의 프로젝트: 펼치고 접기, 줄 열기, 더 보기, 결과 그림, 대화방, 맡기기, 만든 것, … 메뉴.
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';
import { does, WIN } from '../hand.mjs';
import { act, goTab, PANE, SMALL, TOAST } from '../narrow.mjs';
import { relay } from './review-share.mjs';

export const title = '좁은 창: 프로젝트';
export const size = SMALL;
const NAME = '가족 여행', LOOSE = '그 밖의 일';
const part = n => `${PANE} .pjs[data-pjn="${n}"]`;
const row = words => `${PANE} .pjl:has-text("${words}")`;
const ROOM = `${PANE} .rm-pg`;
const SAID = '.wd-rm';   // plop 의 말과 붙여 보낸 것은 문서 쪽에 놓고 대화에 꽂는다
const PIC = 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
const PLACES = ['제주', '부산', '강릉', '여수', '속초', '경주'];

export async function run(t) {
  const far = await relay();
  try { await all(t, far); } finally { far.server.close(); }
}

async function all(t, far) {
  await t.start({ config: { link: { relay: far.url } } });
  t.acts([
    { when: /\[이 방\]|몇 곳/, talk: '여섯 곳을 살펴보고 있어요.' },
    ...PLACES.map(p => ({ when: p, plan: { title: `${p} 숙소 찾기` }, do: [{ write: `${p}.md`, text: `# ${p} 숙소\n\n- 바다 앞 집\n` }, { end: `요약: ${p} 숙소를 찾았어요.\n파일: {file}` }] })),
    { when: /견줘/, talk: '**제주**가 나아요. 「제주 숙소 찾기」에 적어 뒀어요.\n\n| 곳 | 값 |\n|---|---|\n| 제주 | 9만 원 |\n| 부산 | 12만 원 |\n\n- [x] 제주 확인\n- [ ] 부산 확인\n\n```한눈에 진행\n숙소\n제주 | 마침\n부산 | 지금\n```' },
    { when: /우유/, plan: { title: '우유 값 알아보기' }, do: [{ end: '요약: 한 병에 3,000원이에요.\n파일: 없음' }] },
  ]);
  await t.post('/projects', { name: NAME });
  for (const p of PLACES) await t.post('/capture', { text: `${p} 숙소 찾아 줘\n(프로젝트: ${NAME})`, from: 'windows' });
  await t.until(async () => (await t.threads()).filter(l => l.phase === 'new').length === PLACES.length, '여섯 일이 끝나지 않아요', 120);
  await folding(t);
  await opening(t, far);
  await room(t);
  await shapes(t);
  await asking(t);
  await menu(t);
}

/// 그 프로젝트가 펼쳐진 채로 프로젝트 화면을 연다.
async function spread(t, name = NAME) {
  await goTab(t, 'projects');
  const fold = `${part(name)} ${act('pjfold')}.pjcv`;
  if (await t.attr(fold, 'aria-expanded') !== 'true') await t.press(fold);
  await t.same(() => t.attr(fold, 'aria-expanded'), 'true', '펼쳐지지 않아요');
}

async function folding(t) {
  await t.check('프로젝트의 ⌄: 펼치면 그 일들이 나오고, 접으면 들어가고, 새로고침해도 그대로', async () => {
    const lines = () => t.count(`${part(NAME)} .pjl`);
    await spread(t);
    await t.same(lines, 5, '먼저 보일 다섯 줄이 나오지 않아요');
    await t.reload();
    await t.same(lines, 5, '새로고침하니 접혀 있어요');
    await t.press(`${part(NAME)} .pjcv`);
    await t.same(() => t.attr(`${part(NAME)} .pjcv`, 'aria-expanded'), 'false', '접히지 않아요');
  });
  await t.check('프로젝트의 1개 더 보기: 누르면 남은 일까지 나옴', async () => {
    await spread(t);
    const rest = `${part(NAME)} ${act('pjmore')}`;
    await t.sees(rest + ' >> text=1개 더 보기');
    await t.press(rest);
    await t.gone(rest);
    await t.same(() => t.count(`${part(NAME)} .pjl`), PLACES.length, '일이 모두 나오지 않아요');
  });
}

async function opening(t, far) {
  await t.check('프로젝트의 줄: 새 결과가 있으면 그 결과가 열리고, 뒤로 누르면 프로젝트로 돌아옴', async () => {
    await spread(t);
    await t.press(row('경주 숙소 찾기'));
    await t.sees(`${PANE} .dn`);
    await t.sees(/경주 숙소를 찾았어요/);
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(row('경주 숙소 찾기'));
  });
  await t.check('프로젝트에서 연 결과의 메뉴: 링크로 보내기는 기간을, AI 바꿔 다시 하기는 고르는 칸을 엶', async () => {
    await spread(t);
    await t.press(row('경주 숙소 찾기'));
    const pick = async name => { await t.press('[data-card^="page:"] [data-rc=more]'); await t.press(`#ctx button >> text=${name}`); };
    for (const [name, days] of [['하루', 1], ['7일', 7]]) {
      await pick('링크로 보내기');
      await t.press(`#ctx button >> text=${name}`);
      await t.until(() => far.heard.at(-1)?.body.days === days, `${name} 동안 열리는 링크가 만들어지지 않아요`);
      await t.gone('#ctx.on');
    }
    await pick('AI 바꿔 다시 하기');
    await t.sees('#layer .recast ' + does('recast-go'));
    await t.keys('Escape');
    await t.gone('#layer .recast');
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(row('경주 숙소 찾기'));
  });
  await t.check('프로젝트의 결과 그림: 누르면 그 결과가 든 스레드가 열림', async () => {
    await spread(t);
    const first = `${part(NAME)} .pjr ${act('done')}`, [town] = (await t.attr(first, 'aria-label')).split(' ');   // 느린 기계에서는 맨 앞의 일이 다를 수 있다
    await t.press(first);
    await t.sees(RegExp(`${town} 숙소를 찾았어요`), 12);
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(part(NAME));
  });
}

const enter = async t => { if (!(await t.count(ROOM))) { await spread(t); await t.press(`${part(NAME)} .pl${act('pjroom')}`); await t.sees(ROOM); } };

async function room(t) {
  await t.check('프로젝트의 대화하기: 대화방이 열리고, 물으면 그 방에 답이 적힘', async () => {
    await spread(t);
    await t.press(`${part(NAME)} .pl${act('pjroom')}`);
    await t.sees(ROOM);
    await t.write(`${ROOM} [data-in^="room:"]`, '지금 몇 곳 보고 있어?');
    await t.press(`${ROOM} .snd`);
    await t.sees(`${SAID} .answer >> text=여섯 곳을 살펴보고 있어요.`, 20);
  });
  await t.check('대화방의 스레드 목록: 누르면 이 방에서 맡긴 일이 펼쳐지고, Esc 로 닫힘', async () => {
    if (!(await t.count(ROOM))) { await spread(t); await t.press(`${part(NAME)} .pl${act('pjroom')}`); }
    await t.press(`${ROOM} .rm-lsb`);
    await t.sees('#rm-ls');
    await t.keys('Escape');
    await t.gone('#rm-ls');
    await t.sees(ROOM);
    await t.press(`${ROOM} .rm-lsb`);
    await t.size(SMALL.width, SMALL.height - 40);   // 새 답이 와서 화면을 다시 그려도 펼친 목록은 그대로여야 한다
    await t.size(SMALL.width, SMALL.height);
    await t.press('#rm-ls ' + act('thread') + ' >> text=부산 숙소 찾기');
    await t.sees(`${PANE} .ph b >> text=부산 숙소 찾기`);
  });
  await t.check('대화방에 나온 스레드의 줄: 누르면 그 대화가 열림', async () => {
    await enter(t);
    await t.press(`${ROOM} ${act('thread')}`);
    await t.sees(`${PANE} .th-pg, ${PANE} .dn`);
  });
  await t.check('대화방의 쓰는 칸: 권한과 작업 폴더를 고르면 단추에 적히고 되돌릴 수 있고, + 로 붙인 파일은 뺄 수 있음', async () => {
    const name = '여행 자료', shield = `${ROOM} ${act('lvpick')}`, folder = `${ROOM} .quick-folder`;
    mkdirSync(join(WIN ? t.plop.work : join(t.plop.box, 'home', 'Documents'), name), { recursive: true });
    await enter(t);
    await t.press(`${ROOM} [data-in^="room:"]`);
    for (const [pick, says] of [['Manual', 'Manual'], ['/^기본값/', 'Basic']]) {
      await t.press(shield);
      await t.press(`#ctx button >> text=${pick}`);
      await t.until(async () => (await t.attr(shield, 'aria-label')).includes(says), `${says} 이 골라지지 않아요`);
    }
    await t.press(folder);
    await t.write('.folder-picker input', '여행 자료');
    await t.press(`.folder-picker [data-act=pick]:has-text("${name}")`);
    await t.until(async () => (await t.attr(folder, 'aria-label')).includes(name), '고른 폴더가 적히지 않아요');
    await t.press(folder);
    await t.press('.folder-picker [data-act=reset]');
    await t.gone('.folder-picker');
    await t.press(`${ROOM} ${act('attachment')}`);
    const [chooser] = await Promise.all([t.page.waitForEvent('filechooser'), t.press('.media-menu button >> text=파일 선택')]);
    await chooser.setFiles({ name: '표.txt', mimeType: 'text/plain', buffer: Buffer.from('표') });
    await t.press(`${ROOM} .picked .remove-picked`);
    await t.gone(`${ROOM} .picked`);
  });
  await t.check('대화방에서 고르는 사이 화면이 다시 그려져도: 첨부 메뉴가 닫히지 않고, 고른 폴더가 남음', async () => {
    const redraw = () => t.page.locator(PANE).first().evaluate(pane => { pane.innerHTML = pane.innerHTML; });   // 새 답이 와서 다시 그리는 것과 같다
    const plus = `${ROOM} ${act('attachment')}`;
    await enter(t);
    await t.press(`${ROOM} [data-in^="room:"]`);
    await t.press(plus);
    await t.sees('.media-menu');
    await redraw();
    await t.press('.media-menu button >> text=' + (process.platform === 'darwin' ? 'Mac' : 'PC') + ' 폴더 찾기');
    await t.write('.folder-picker input', '여행 자료');
    await t.sees('.folder-picker [data-act=pick]:has-text("여행 자료")');
    await redraw();
    await t.press('.folder-picker [data-act=pick]:has-text("여행 자료")');
    await t.until(async () => (await t.attr(plus, 'title')).includes('여행 자료'), '고른 폴더가 남지 않아요');
    await t.sees(`${ROOM} .quick-folder`);   // 고른 뒤에도 쓰는 칸이 펼쳐져 있어 이어서 고르거나 쓸 수 있다
  });
  await t.check('대화방의 권한 단추에 초점이 있을 때 새 답이 와도: 초점과 단추들이 그대로 있음', async () => {
    const shield = `${ROOM} ${act('lvpick')}`;
    await enter(t);
    await t.press(`${ROOM} [data-in^="room:"]`);
    await t.find(shield).first().focus();
    await t.give(`우유 값 알아봐 줘\n(프로젝트: ${NAME})`);
    await t.sees('.wd-rm >> text=한 병에 3,000원이에요', 20);   // 대화방은 여섯 초에 한 번 새로 읽는다
    await t.same(() => t.count(shield + ':focus'), 1, '초점을 잃었어요');
    await t.sees(shield);
  });
}

async function shapes(t) {
  await t.check('프로젝트 대화의 답: 표와 할 일 칸, 도식이 첫 화면의 답처럼 그려지고, 기호는 보이지 않음. 붙여 보낸 사진은 내 말풍선에 보임', async () => {
    await t.post('/capture', { text: '이 사진 보고 견줘 볼까?', from: 'windows', room: NAME, files: [{ name: '집.png', type: 'image/png', data: PIC }] });
    await t.sees(`${SAID} .md-tbl td >> text=9만 원`, 20);
    await t.same(() => t.count(`${SAID} .md-li .did`), 1, '할 일 칸이 보이지 않아요');
    await t.sees(`${SAID} .gl-box >> text=부산`);
    // 실제 첨부와 같은 type 으로 보내고, 내 말풍선의 사진이 열리는지도 확인한다.
    const mine = t.find(`${SAID}[slot^="rm-me-"]`).filter({ hasText: '이 사진 보고 견줘 볼까?' }).last();
    const pic = mine.locator('.tk-pics img').first();
    await t.sees(pic);
    await pic.scrollIntoViewIfNeeded();
    await t.until(() => pic.evaluate(im => im.complete && im.naturalWidth > 0), '보낸 사진이 열리지 않아요');
    await t.press(mine.locator('[aria-label="보낸 사진 크게 보기"]'));
    await t.sees('.vw.on img');
    await t.keys('Escape');
    await t.gone('.vw.on');
    const words = await t.text(`${SAID}:has(.md-tbl)`);
    if (/[|`*]|\[x\]|한눈에/.test(words)) throw Error('기호가 보여요: ' + words);
  });
  await t.check('답에 적힌 스레드 이름: 이름표를 누르면 그 스레드가 열리고, 뒤로 가면 대화로 돌아옴', async () => {
    await t.press(`${SAID} .rt-th`);
    await t.sees('.wd-th >> text=제주 숙소를 찾았어요');
    await t.press(PANE + ' ' + act('back'));
    await t.sees(ROOM);
  });
}

async function asking(t) {
  await t.check('그 밖의 일의 맡기기: 쓰는 칸 위에 어디에 맡기는지 적히고, x 로 거둠', async () => {
    await t.give('우유 가게 어디인지 알아봐 줘');
    await spread(t, LOOSE);
    await t.press(`${part(LOOSE)} ${act('pjask')}`);
    await t.sees(`${PANE} .pjto >> text=plop 에 맡기기`);
    await t.press(`${PANE} .pjto ${act('pjask')}`);
    await t.gone(`${PANE} .pjto`);
  });
  await t.check('프로젝트의 아래 쓰는 칸: 보내면 일이 생기고 그 밖의 일에 나옴', async () => {
    await goTab(t, 'projects');
    await t.sees(`${PANE} .projs [data-find=projects]`);
    await spread(t, LOOSE);
    await t.press(`${part(LOOSE)} ${act('pjask')}`);
    await t.write(`${PANE} .projs [data-in^="pj:"]`, '우유 값 알아봐 줘');
    await t.press(`${PANE} .projs .snd`);
    const line = await t.until(async () => (await t.threads()).find(l => l.title === '우유 값 알아보기'), '일이 생기지 않아요', 20);
    await t.phase(line.id, 'new');
    await spread(t, LOOSE);
    await t.sees(row('우유 값 알아보기'));
  });
}

async function menu(t) {
  await t.check('프로젝트의 … 메뉴 › 고정: 고정되고, 다시 풀 수 있음', async () => {
    const pinned = async () => !!(await t.get('/projects/cards')).projects.find(p => p.name === NAME).pinned;
    for (const [name, want] of [['고정', true], ['고정 해제', false]]) {
      await spread(t);
      await t.press(`${part(NAME)} ${act('more')}`);
      await t.press(`.sb-menu.on >> text="${name}"`);
      await t.until(async () => await pinned() === want, `${name} 이 되지 않아요`);
    }
  });
  await t.check('프로젝트의 … 메뉴 › 이름 바꾸기: 새 이름으로 나옴', async () => {
    await spread(t);
    await t.press(`${part(NAME)} ${act('more')}`);
    await t.press('.sb-menu.on >> text=이름 바꾸기');
    await t.page.keyboard.press('ControlOrMeta+a');
    await t.page.keyboard.type('겨울 여행');
    await t.keys('Enter');
    await t.sees(part('겨울 여행'), 15);
    await t.gone(part(NAME));
  });
}
