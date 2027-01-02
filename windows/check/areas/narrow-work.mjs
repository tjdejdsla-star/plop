// 좁은 창: 작업실의 목록과 그 단추들, 열어 본 대화와 결과, 이어 말하기.
import { nap } from '../hand.mjs';
import { act, goTab, out, PANE, SMALL, tab, TOAST } from '../narrow.mjs';
import { answer } from './asks.mjs';

export const title = '좁은 창: 작업실과 대화';
export const size = SMALL;
const DESK = `${PANE} .work-desk`;
const TALK = `${PANE} .th-pg`;
const row = name => `${DESK} .wb-row:has-text("${name}")`;

export async function run(t) {
  await t.start();
  t.acts([
    { when: /오래/, plan: { title: '오래 걸리는 일' }, do: [{ say: '[단계 1]\n자료를 읽고 있어요.' }, { wait: 600 }] },
    { when: /설치/, plan: { title: '사진 도구 설치하기' }, do: [{ ask: 'winget install --id ImageMagick.ImageMagick', why: '사진 크기를 줄이는 도구를 깔려고' }, { end: '요약: 도구를 깔았어요.\n파일: 없음', refused: '요약: 깔지 않았어요.\n파일: 없음' }] },
    { when: /싸게/, do: [{ end: '요약: 값을 내렸어요.\n파일: 없음' }] },
    { when: /쉽게/, do: [{ end: '요약: 쉬운 말로 고쳤어요.\n파일: 없음' }] },
    { when: /메뉴/, plan: { title: '메뉴판 만들기' }, do: [{ write: '메뉴판.md', text: '# 메뉴판\n\n- 커피 4,000원\n- 차 5,000원\n' }, { end: '요약: 메뉴판을 만들었어요.\n파일: {file}' }] },
  ]);
  await t.give('메뉴판 만들어 줘');
  await t.give('사진 도구 설치해 줘', { want: 'me' });
  await t.give('오래 걸리는 일 해 줘', { want: 'run' });
  await listing(t);
  await searching(t);
  await menus(t);
  await talking(t);
  await result(t);
  await marking(t);
  await rewinding(t);
  await threadMenu(t);
}

async function listing(t) {
  await t.check('작업실의 전체·내 차례·하는 중: 고른 것만 남음', async () => {
    await goTab(t, 'workbench');
    for (const [key, name, others] of [['me', '사진 도구 설치하기', ['메뉴판 만들기', '오래 걸리는 일']], ['run', '오래 걸리는 일', ['메뉴판 만들기', '사진 도구 설치하기']], ['all', '메뉴판 만들기', []]]) {
      await t.press(DESK + ' ' + act('wbFilter', key));
      await t.same(() => t.attr(DESK + ' ' + act('wbFilter', key), 'aria-pressed'), 'true', '칸이 켜지지 않아요');
      await t.sees(row(name));
      for (const other of others) await t.gone(row(other));
    }
  });
  await t.check('작업실의 묶음 이름(내 차례 ⌄): 누르면 접히고 다시 누르면 펼쳐짐', async () => {
    await goTab(t, 'workbench');
    const cap = DESK + ' ' + act('wbFold', '내 차례');
    await t.press(cap);
    await t.gone(row('사진 도구 설치하기'));
    await t.same(() => t.attr(cap, 'aria-expanded'), 'false', '접힌 것으로 적히지 않아요');
    await t.press(cap);
    await t.sees(row('사진 도구 설치하기'));
  });
}

async function searching(t) {
  const field = DESK + ' .phone-find [data-in=wbQuery]';
  await t.check('작업실에서 찾기: 아래 칸에 쓰면 맞는 대화만 남고, 지우면 모두 나옴', async () => {
    await goTab(t, 'workbench');
    await t.press(field);
    await t.write(field, '메뉴');
    await t.gone(row('오래 걸리는 일'));
    await t.sees(row('메뉴판 만들기'));
    await t.press(DESK + ' ' + act('wbClear'));
    await t.same(() => t.find(field).first().inputValue(), '', '지운 검색어가 남았어요');
    await t.sees(row('오래 걸리는 일'));
  });
  await t.check('작업실에서 찾기: 없는 말이면 그렇다고 알리고, 전체 보기로 되돌아옴', async () => {
    await goTab(t, 'workbench');
    await t.press(field);
    await t.write(field, '없는말');
    await t.sees(/검색 결과 없음/);
    await t.press(DESK + ' ' + act('wbReset'));
    await t.sees(row('메뉴판 만들기'));
  });
  await t.check('작업실에서 찾기: Esc 를 누르면 글이 지워지고, 한 번 더 누르면 입력만 끝남', async () => {
    await goTab(t, 'workbench');
    await t.sees(field);
    await t.write(field, '메뉴');
    await t.keys('Escape');
    await t.same(() => t.page.locator(field).inputValue(), '', '글이 남아 있어요');
    await t.keys('Escape');
    await t.sees(field);
    await t.same(() => t.find(field).first().evaluate(el => el.getRootNode().activeElement === el), false, '찾기에 계속 입력 중이에요');
  });
}

async function menus(t) {
  await t.check('작업실 줄의 … : 오른쪽 클릭과 같은 메뉴가 나오고 Esc 로 닫힘', async () => {
    await goTab(t, 'workbench');
    await t.press(row('메뉴판 만들기') + ' ' + act('wbActions'));
    await t.sees('#ctx button >> text=고정');
    await t.keys('Escape');
    await t.gone('#ctx');
  });
  await t.check('작업실의 … 새 결과: 새로 나온 결과의 줄만 남고, 새로고침을 누르면 다시 읽음', async () => {
    await goTab(t, 'workbench');
    await t.press(DESK + ' ' + act('wbMore'));
    await t.press('#ctx button >> text=새 결과');
    await t.sees(row('메뉴판 만들기'));
    await t.gone(row('오래 걸리는 일'));
    await t.press(DESK + ' ' + act('wbFilter', 'new'));
    await t.same(() => t.attr(DESK + ' ' + act('wbFilter', 'new'), 'aria-pressed'), 'true', '새 결과 칸이 꺼졌어요');
    await t.press(DESK + ' ' + act('wbFilter', 'all'));
    await t.press(DESK + ' ' + act('wbMore'));
    await Promise.all([t.page.waitForResponse(r => r.url().endsWith('/workbench')), t.press('#ctx button >> text=새로고침')]);
    await t.sees(row('오래 걸리는 일'));
  });
  await t.check('작업실 줄 오른쪽 클릭: 고정이 나오고, 고정하면 위로 올라가고 다시 풀 수 있음', async () => {
    await goTab(t, 'workbench');
    const pin = async (label, on) => {
      await t.press(row('메뉴판 만들기') + ' .wb-open', { button: 'right' });
      await t.press(`#ctx button >> text=${label}`);
      await t.until(async () => !!(await t.threads()).find(l => l.title === '메뉴판 만들기').pinned === on, `${label} 이 몸통에 닿지 않아요`);
    };
    await pin('고정', true);
    await t.sees(DESK + ' .wb-cap >> text=고정됨');
    await pin('고정 해제', false);
    await t.gone(DESK + ' .wb-cap >> text=고정됨');
  });
  await t.check('작업실 줄 오른쪽 클릭: Esc 로 메뉴만 닫힘', async () => {
    await goTab(t, 'workbench');
    await t.press(row('메뉴판 만들기') + ' .wb-open', { button: 'right' });
    await t.keys('Escape');
    await t.gone('#ctx');
    await t.sees(DESK);
  });
}

const openTalk = async (t, name) => { await goTab(t, 'workbench'); await t.press(row(name) + ' .wb-open'); await t.sees(TALK); };

async function talking(t) {
  await t.check('작업실의 줄: 누르면 그 대화가 열리고 ‹ 로 목록에 돌아옴', async () => {
    await openTalk(t, '메뉴판 만들기');
    await t.sees(`${TALK} .ph b >> text=메뉴판 만들기`);
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(row('메뉴판 만들기'));
    await t.sees(tab('workbench'));
  });
  await t.check('대화에서 뒤로 가기(브라우저의 뒤로)와 Esc: 목록으로 돌아옴', async () => {
    await openTalk(t, '메뉴판 만들기');
    await t.page.goBack();
    await t.sees(row('메뉴판 만들기'));
    await openTalk(t, '메뉴판 만들기');
    await t.keys('Escape');
    await t.sees(row('메뉴판 만들기'));
  });
  await t.check('대화의 허용: 거절을 누르면 AI 가 멈추고 그렇게 끝냄', async () => {
    await openTalk(t, '사진 도구 설치하기');
    await t.press(`${TALK} ${answer('거절')}`);
    const id = (await t.threads()).find(l => l.title === '사진 도구 설치하기').id;
    await t.until(async () => ['new', 'done'].includes((await t.threads()).find(l => l.id === id).phase), '거절한 뒤에도 끝나지 않아요', 30);
    await t.gone(TALK + ' .tc-acts');
    await t.sees(/깔지 않았어요/);
  });
  await t.check('대화의 살펴보기 칸: 진행과 프로젝트가 나오고, 다시 누르면 들어감', async () => {
    await openTalk(t, '메뉴판 만들기');
    const look = `${PANE} ${act('insp')}`;
    await t.press(look);
    await t.sees(`${PANE} .di >> text=이 스레드`);
    await t.press(look);
    await t.gone(`${PANE} .di`);
  });
  await t.check('대화의 이어 말하기: 쓰고 Enter 하면 말풍선이 생기고 AI 가 이어서 함', async () => {
    await openTalk(t, '메뉴판 만들기');
    await t.write(`${TALK} textarea`, '더 쉽게 고쳐 줘');
    await t.keys('Enter');
    await t.sees(/더 쉽게 고쳐 줘/);
    await t.same(() => t.find(`${PANE} .comp textarea`).first().inputValue(), '', '보낸 글이 칸에 남아 있어요');
    await t.sees(/쉬운 말로 고쳤어요/, 30);
  });
  await t.check('대화의 쓰는 칸: Shift+Enter 는 줄만 바꾸고, ‹ 로 나갔다 와도 쓰던 글이 남음', async () => {
    await openTalk(t, '메뉴판 만들기');
    await t.write(`${TALK} textarea`, '첫 줄');
    await t.keys('Shift+Enter');
    await t.page.keyboard.type('둘째 줄');
    await openTalkAgain(t);
    await t.same(() => t.find(`${TALK} textarea`).first().inputValue(), '첫 줄\n둘째 줄', '쓰던 글이 없어졌어요');
    await t.write(`${TALK} textarea`, '');
  });
  await t.check('대화를 위로 올리면 나오는 최신 메시지로 이동: 누르면 맨 아래로 내려가고 단추가 걷힘', async () => {
    await openTalk(t, '메뉴판 만들기');
    const down = `${TALK} .thread-latest`;
    await t.size(480, 420);
    await t.page.mouse.move(240, 220);
    await t.page.mouse.wheel(0, -4000);
    await t.press(down);
    await t.gone(down);
    await t.size(480, 800);
  });
  await t.check('대화의 + : 사진·파일·폴더 고르기가 나오고 Esc 로 닫힘', async () => {
    await openTalk(t, '메뉴판 만들기');
    await t.press(`${TALK} .add-media`);
    for (const name of ['사진 및 동영상', '파일 선택', process.platform === 'darwin' ? 'Mac 폴더 찾기' : 'PC 폴더 찾기']) await t.sees(`.media-menu >> text=${name}`);
    await t.keys('Escape');
    await t.gone('.media-menu');
    await t.sees(TALK);
  });
  await t.check('대화의 권한 방패: 하나씩 고르면 그 이름이 단추에 적히고, Super 는 한 번 더 묻고, 기본값으로 되돌아옴', async () => {
    await openTalk(t, '메뉴판 만들기');
    await t.press(`${TALK} textarea`);
    const shield = `${TALK} ${act('lvpick')}`;
    for (const name of ['Manual', 'Auto', '읽기 전용']) {
      await t.press(shield);
      await t.press(`#ctx button >> text=${name}`);
      await t.until(async () => (await t.attr(shield, 'aria-label')).includes(name), `${name} 이 골라지지 않아요`);
    }
    const askSuper = async answer => { await t.press(shield); await t.press('#ctx button >> text=Super'); await t.press(`#ctx button >> text=${answer}`); };
    await askSuper('취소');
    await t.same(async () => (await t.attr(shield, 'aria-label')).includes('읽기 전용'), true, '취소했는데 고른 것이 바뀌었어요');
    await askSuper('이번 요청에 Super 사용');
    await t.same(async () => (await t.attr(shield, 'aria-label')).includes('Super'), true, 'Super 가 골라지지 않아요');
    await t.press(shield);
    await t.press('#ctx button >> text=/^기본값/');
    await t.until(async () => (await t.attr(shield, 'aria-label')).includes('Basic'), '기본값으로 돌아오지 않아요');
  });
}
const openTalkAgain = async t => { await t.press(`${PANE} ${act('back')}`); await openTalk(t, '메뉴판 만들기'); };

async function result(t) {
  await t.check('대화의 결과 카드: 누르면 결과가 열리고, 닫으면 대화로 돌아옴', async () => {
    await openTalk(t, '메뉴판 만들기');
    await t.press('.th-log .rc-file:has-text("메뉴판")');
    await t.sees(/커피 4,000원/, 12);
    await t.keys('Escape');
    await t.sees(TALK);
  });
}

async function marking(t) {
  await t.check('결과의 위치 표시: 잘못 찍은 곳은 지우고, 고칠 글을 눌러 적어 보내면 대화로 돌아오고, 그 글이 보낸 말에 남음', async () => {
    await openTalk(t, '메뉴판 만들기');
    await t.press('.th-log .rc-file:has-text("메뉴판")');
    await t.press('.vw.on .vw-pin');
    await t.press('.vw.on >> text=차 5,000원');
    await t.page.keyboard.type('잘못 눌렀어요');
    await t.press('.plop-mark .bin');
    await t.gone('.plop-mark .pin');
    await t.press('.vw.on >> text=커피 4,000원');
    await t.sees('.plop-mark textarea');
    await t.page.keyboard.type('더 싸게 해 줘');
    await t.press('.plop-mark .send');
    await t.heard('표시 1: 글', '“커피 4,000원”', '더 싸게 해 줘');
    await t.gone('.vw.on');
    await t.sees('.th-log .th-me .marked >> text=커피 4,000원');
    await t.sees('.th-log >> text=값을 내렸어요', 20);
  });
}

async function rewinding(t) {
  const words = '더 쉽게 고쳐 줘', said = `.wd-th .th-me:has-text("${words}")`;
  const menu = async (open, pick) => {
    await open();
    await t.press('#ctx button >> text=여기로 되돌리기');
    await t.press(`#ctx button >> text=${pick}`);
    await t.gone('#ctx');
  };
  const dots = async () => { await t.find(said).first().hover(); await t.press('#wdrw'); };
  await t.check('대화의 내 말에 손을 올리면 나오는 …: 그만두기는 그대로 두고, 되돌리기는 그 말부터 거두어 쓰는 칸에 돌려줌', async () => {
    await openTalk(t, '메뉴판 만들기');
    await menu(() => t.press(said, { button: 'right' }), '그만두기');
    await t.sees(said);
    await menu(dots, '되돌리기');
    await t.gone(said, 15);
    await t.same(() => t.find(`${TALK} textarea`).first().inputValue(), words, '거둔 말이 쓰는 칸에 돌아오지 않아요');
    await t.press(`${TOAST} button:text-is("옮긴 대화 보기")`);
    await t.sees('#wdS >> text=보관한 스레드');
    await t.sees('#wdS >> text=/되돌리기 전 · 메뉴판 만들기/');
    await openTalk(t, '메뉴판 만들기');
    await t.write(`${TALK} textarea`, '');
    await t.press('.wd-th button.th-moved:has-text("되돌리기 전")');
    await t.sees('#wdS >> text=보관한 스레드');
    await t.sees('#wdS >> text=/되돌리기 전 · 메뉴판 만들기/');
    await openTalk(t, '메뉴판 만들기');
  });
}

async function threadMenu(t) {
  const open = async () => { await openTalk(t, '메뉴판 만들기'); await t.press(`${PANE} ${act('more')}`); await t.sees('.sb-menu.on'); };
  await t.check('대화의 … 메뉴: Esc 로 메뉴만 닫히고 대화는 그대로 있음', async () => {
    await open();
    await t.keys('Escape');
    await t.gone('.sb-menu');
    await t.sees(TALK);
  });
  await t.check('대화의 … › 이름 바꾸기: 새 이름이 머리와 목록에 나오고 몸통에도 적힘', async () => {
    await open();
    await t.press('.sb-menu button >> text=이름 바꾸기');
    await t.write('.sb-menu input', '가게 메뉴판');
    await t.keys('Enter');
    await t.sees(`${TALK} .ph b >> text=가게 메뉴판`);
    await t.until(async () => (await t.threads()).some(l => l.title === '가게 메뉴판'), '몸통의 이름이 그대로예요');
    await out(t);
    await t.sees(row('가게 메뉴판'));
  });
  await t.check('돌아가는 일의 … › 멈추기와 이어서 하기: 몸통도 멈췄다 이어짐', async () => {
    await openTalk(t, '오래 걸리는 일');
    const id = (await t.threads()).find(l => l.title === '오래 걸리는 일').id;
    const paused = async () => !!(await t.state()).paused_jobs?.length;
    await t.press(`${PANE} ${act('more')}`);
    await t.press('.sb-menu button >> text=멈추기');
    await t.until(paused, '몸통이 멈추지 않았어요');
    const go = '.sb-menu button >> text=이어서 하기';
    await t.until(async () => {   // 메뉴의 글은 펼칠 때 정해진다. 멈췄다는 소식이 오기 앞서 펼쳤으면 닫고 다시 펼친다
      await t.press(`${PANE} ${act('more')}`);
      if (await t.count(go)) return true;
      await t.keys('Escape');
    }, '멈췄는데 메뉴에 이어서 하기가 없어요');
    await t.press(go);
    await t.until(async () => !(await paused()), '다시 이어지지 않아요');
    await t.phase(id, 'run');
  });
  await t.check('대화의 … › 보관: 목록에서 빠지고, 실행 취소로 돌아오고, 다시 보관하면 몸통에도 보관됨', async () => {
    const kept = want => t.until(async () => (await t.get('/threads/archived')).threads.some(l => l.title === '가게 메뉴판') === want, want ? '보관되지 않았어요' : '되돌아오지 않았어요');
    const put = async () => {
      await goTab(t, 'workbench');
      await t.press(row('가게 메뉴판') + ' .wb-open');
      await t.press(`${PANE} ${act('more')}`);
      await t.press('.sb-menu button >> text=/^보관/');
      await kept(true);
    };
    await put();
    await t.sees(`${TOAST}[data-note="undo"] button[aria-label="실행 취소"]`);
    await t.page.evaluate(() => {   // 그사이 다른 일이 끝나도 실행 취소가 덮이지 않는다
      window.plopWide.toast('끝났어요 · 다른 일', '결과 보기');
      window.plopWide.toast('끝난 일 2개가 있어요', '보기');
    });
    await nap(700);
    await t.press(`${TOAST}[data-note="undo"] button[aria-label="실행 취소"]`);
    await kept(false);
    await put();
    await goTab(t, 'workbench');
    await t.gone(row('가게 메뉴판'));
  });
}
