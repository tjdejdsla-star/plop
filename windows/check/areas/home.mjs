// 홈: 처음 안내, 처음 해 볼 것, 한 줄 맡기기, 물방울, 맡긴 일 줄, 오른쪽 칸.
import { does, nap } from '../hand.mjs';

export const title = '홈';
const LINE = '제주 2박 3일 가족 여행 일정 짜 줘';
const HELLO = '반가워요. 오늘은 무엇을 도와드릴까요?';
const AGAIN = '네, 다시 말해도 잘 들려요.';
const SPOT = '.plop-spot', SAY = '#home-say';

export async function run(t) {
  await t.start({ tour: true });
  t.acts([{ when: /안녕/, talk: HELLO }, { when: /다시 들려/, talk: AGAIN }]);
  await tour(t);
  await steps(t);
  await sending(t);
  await drop(t);
  await side(t);
}

const goHome = t => t.press('#rail ' + does('home'));
const entry = t => t.page.inputValue('#entry');

/// 처음 한 번 저절로 나오는 안내.
async function tour(t) {
  await t.check('처음 안내: 예시로 해 보기를 누르면 칸이 채워지고 보내기를 가리킴', async () => {
    await t.press(SPOT + ' [data-k=give]');
    await t.same(() => entry(t), '이번 주 소식 찾아서 정리해 줘', '예시가 채워지지 않아요');
    await t.sees(SPOT + ' >> text=보내요');
  });
  await t.check('처음 안내: Esc 로 걷힘', async () => {
    await t.keys('Escape');
    await t.gone(SPOT);
    await t.write('#entry', '');
  });
}

/// 오른쪽 칸의 처음 해 볼 것. 하나를 하면 그것만 끝난 표시가 붙는다.
async function steps(t) {
  const step = k => '#side-body ' + does('first-step', { k });
  await t.check('처음 해 볼 것 › 한 줄 맡겨 보기: 안내가 다시 나오고, 밝은 곳 밖을 누르면 안내만 걷힘', async () => {
    await t.press(step('send'));
    await t.sees(SPOT + ' >> text=시킬 일을 적어요');
    await t.press('#home-main', { position: { x: 20, y: 20 } });
    await t.gone(SPOT);
    await t.sees(step('send'));
  });
  await t.check('처음 해 볼 것 › 예약 하나 만들기: 자동화의 새로 만들기가 열림', async () => {
    await t.press(step('schedule'));
    await t.sees('#auto-new');
    await t.same(() => t.attr('#rail ' + does('auto'), 'aria-current'), 'page', '자동화 메뉴로 가지 않았어요');
    await goHome(t);
  });
  await t.check('처음 해 볼 것 › 아이폰 연결하기: 찍을 QR 이 바로 나오고, 닫으면 홈에 돌아옴', async () => {
    await t.press(step('phone'));
    await seesQr(t);
  });
  await t.check('처음 안내를 따라 보내기: 맡긴 일 줄을 밝히고, 알겠어요를 누르면 걷힘', async () => {
    await t.press(step('send'));
    await t.page.keyboard.type(LINE);
    await t.sees(SPOT + ' >> text=보내요');
    await t.press(does('send'));
    await t.sees(SPOT + ' >> text=맡긴 일은 여기서 진행돼요', 20);
    await t.press(SPOT + ' [data-k=ok]');
    await t.gone(SPOT);
    await t.phase((await t.threads())[0].id, 'new');
  });
  await t.check('첫 일이 끝나면: 아이폰에서도 볼 수 있다는 알림의 잇기를 누르면 QR 이 나옴', async () => {
    await t.press('#toast ' + does('undo'), { timeout: 15000 });
    await seesQr(t);
  });
  await t.check('한 줄을 맡긴 뒤: 처음 해 볼 것에서 그 줄이 끝난 것으로 바뀜', async () => {
    await seeAll(t);
    await t.same(() => t.page.locator(step('send')).isDisabled(), true, '끝난 표시가 없어요');
    await t.same(() => t.page.locator(step('phone')).isDisabled(), false, '하지 않은 것까지 끝났다고 해요');
  });
  await t.check('처음 해 볼 것 › 그만 보기: 사라지고, 다시 읽어도 나오지 않음', async () => {
    await t.press('#side-body ' + does('steps-off'));
    await t.gone('#side-body ' + does('first-step'));
    await t.reload();
    await t.sees(/다 확인했어요/);
    await t.same(async () => (await t.state()).firstrun.todo.length, 0, '몸통에는 아직 남아 있어요');
  });
}

/// 기기를 잇는 QR 이 정말 만들어졌는지 보고, 닫아 홈으로 돌아온다.
async function seesQr(t) {
  await t.sees('#wdS .s3qrc svg');
  await t.until(async () => (await t.get('/internal/link')).pairing?.qr, '몸통은 잇기를 시작하지 않았어요');
  await t.press('[data-act=setback]');
  await t.gone('#wdS');
  await t.sees('#home-drop');
}

/// 새 결과를 모두 열어 봐서, 오른쪽 칸에 확인할 것이 없게 한다.
async function seeAll(t) {
  for (const line of (await t.threads()).filter(l => l.phase === 'new')) await t.post(`/threads/${line.id}/seen`);
  await t.gone('#side-body ' + does('thread'));
}

async function sending(t) {
  await t.check('한 줄 쓰고 Enter: 일이 되고 홈에 줄이 생김', async () => {
    const had = (await t.threads()).length;
    await t.write('#entry', '이번에는 부산 1박 2일 일정 짜 줘');
    await t.keys('Enter');
    await t.until(async () => (await t.threads()).length === had + 1, '스레드가 생기지 않아요', 20);
    await t.sees(`#home-flow ${does('thread', { id: (await t.threads())[0].id })}`);
    await t.same(() => entry(t), '', '보낸 뒤에도 글이 남아 있어요');
    await t.phase((await t.threads())[0].id, 'new');
  });
  await t.check('맡긴 일 줄 누르기: 그 스레드의 대화와 결과가 열림', async () => {
    const line = (await t.threads())[0];
    await t.press(`#home-flow ${does('thread', { id: line.id })}`);
    await t.same(() => t.text('#messages h1'), line.title, '다른 스레드가 열렸어요');
    await t.sees('#messages .answer');
    await goHome(t);
  });
}

/// 큰 물방울: 답을 말풍선으로 내쉬고, 누르면 삼킨다.
async function drop(t) {
  const talk = async (said, answer) => {
    await t.write('#entry', said);
    await t.keys('Enter');
    await t.until(async () => (await t.state()).talk.some(m => m.text === answer && m.done), '답이 오지 않아요', 20);
  };
  await t.check('물방울에게 말 걸기: 일이 아니면 답이 말풍선으로 나오고, 물방울을 누르면 들어감', async () => {
    await talk('안녕', HELLO);
    await t.same(() => t.text(SAY), HELLO, '말풍선이 나오지 않아요');
    await t.press('#home-drop');
    await t.gone(SAY);
  });
  await t.check('다 본 답은 물방울을 눌러도 다시 나오지 않고, 물방울만 출렁임', async () => {
    await t.press('#home-drop');
    await nap(1200);
    if (await t.count(SAY)) throw Error('본 답이 또 나왔어요: ' + await t.text(SAY));
  });
  await t.check('다른 화면에 있을 때 온 답: 돌아와 물방울을 누르면 그 답이 나옴', async () => {
    await t.write('#entry', '다시 들려?');
    await t.keys('Enter');
    await t.same(() => entry(t), '', '보내지지 않았어요');
    await t.press('#rail ' + does('memo'));
    await t.until(async () => (await t.state()).talk.some(m => m.text === AGAIN && m.done), '답이 오지 않아요', 20);
    await goHome(t);
    if (!(await t.count(SAY))) await t.press('#home-drop');
    await t.same(() => t.text(SAY), AGAIN, '온 답이 나오지 않아요');
    await t.press('#home-drop');
    await t.gone(SAY);
  });
  await t.check('물방울 끌기: 따라오다가 놓으면 제자리로 돌아가고, 누른 것으로 치지 않음', async () => {
    const at = await t.page.locator('#home-drop').boundingBox();
    await t.drag('#home-drop', [140, 60]);
    await nap(300);
    if (await t.count(SAY)) throw Error('끌었는데 눌린 것처럼 말풍선이 나왔어요');
    const now = await t.page.locator('#home-drop').boundingBox();
    if (Math.abs(at.x - now.x) > 1 || Math.abs(at.y - now.y) > 1) throw Error('제자리로 돌아오지 않았어요');
  });
}

/// 오른쪽 칸의 두 갈래.
async function side(t) {
  const tab = k => '#side-tabs ' + does('home-side', { k });
  const todo = async () => (await t.text(tab('todo'))).replace(/\s+/g, ' ');
  await t.check('지난 대화: 물방울과 나눈 말이 차례대로 보임', async () => {
    await t.press(tab('talk'));
    await t.same(() => t.attr(tab('talk'), 'aria-pressed'), 'true', '지난 대화가 골라지지 않아요');
    await t.sees('#side-body >> text=' + HELLO);
    const said = await t.text('#side-body');
    if (said.indexOf(HELLO) > said.indexOf(AGAIN) || !said.includes('안녕')) throw Error('차례가 다르거나 빠진 말이 있어요: ' + said.slice(0, 200));
  });
  await t.check('확인할 것: 새로 끝난 일이 있으면 수가 붙고, 그 줄을 누르면 결과가 열리고 수가 줄어듦', async () => {
    await t.press(tab('todo'));
    await seeAll(t);
    const line = await t.give('강릉 당일치기 일정 짜 줘');
    await t.same(() => todo(), '확인할 것 1', '수가 맞지 않아요');
    await t.press('#side-body ' + does('thread', { id: line.id }));
    await t.sees('#messages .answer');
    await t.until(async () => (await t.threads()).find(l => l.id === line.id).phase === 'done', '봤는데도 새 결과로 남아 있어요');
    await goHome(t);
    await t.same(() => todo(), '확인할 것', '본 뒤에도 수가 남아 있어요');
  });
}
