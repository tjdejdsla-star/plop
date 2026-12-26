// 홈: 처음 안내, 처음 해 볼 것, 한 줄 맡기기, 물방울, 맡긴 일 줄, 오른쪽 칸.
import { does, nap } from '../hand.mjs';

export const title = '홈';
const LINE = '제주 2박 3일 가족 여행 일정 짜 줘';
const HELLO = '반가워요. 오늘은 무엇을 도와드릴까요?';
const AGAIN = '네, 다시 말해도 잘 들려요.';
const MORE = '그럼요, 하나 더 말해 주세요.';
const SPOT = '.plop-spot', SAY = '#home-say';

export async function run(t) {
  await t.start({ tour: true });
  t.acts([
    { when: /안녕/, talk: HELLO }, { when: /다시 들려/, talk: AGAIN }, { when: /하나 더/, talk: MORE },
    { when: /서울 날씨/, look: [{ use: 'WebSearch', with: { query: '내일 서울 날씨' }, wait: 4 }], wait: 2, talk: '맑아요.' },
    { when: /강릉/, plan: { title: '강릉 숙소 고르기' }, do: [{ say: '숙소를 찾고 있어요.' }, { wait: 8 }, { end: '바다가 보이는 두 곳을 골랐어요.\n\n요약: 숙소 두 곳을 골랐어요.\n파일: 없음' }] },
  ]);
  await tour(t);
  await steps(t);
  await opening(t);
  await sending(t);
  await drop(t);
  await side(t);
  await many(t);
}

const goHome = t => t.press('#rail ' + does('home'));
const entry = t => t.page.inputValue('#entry');

/// 처음 한 번 저절로 나오는 안내.
async function tour(t) {
  await t.check('처음 안내: 예시로 해 보기를 누르면 칸이 채워지고 보내기를 가리킴', async () => {
    await t.sees(SPOT, 30);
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

/// 새 결과를 모두 열어 봐서, 오른쪽 칸에 새 결과가 없게 한다.
async function seeAll(t) {
  await t.until(async () => !(await t.threads()).some(l => l.phase === 'run'), '아직 도는 일이 있어요', 30);   // 읽는 사이에 끝난 것이 남지 않게
  for (const line of (await t.threads()).filter(l => l.phase === 'new')) await t.post(`/threads/${line.id}/seen`);
  await t.gone('#side-body ' + does('thread')).catch(async e => { throw Error(`${e.message} ${(await t.threads()).map(l => `${l.title}: ${l.phase}`).join(', ')}`); });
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
    const line = await t.give('강릉 숙소 골라 줘', { want: 'run' });   // 끝난 일은 홈에 남지 않는다
    await t.press(`#home-flow ${does('thread', { id: line.id })}`);
    await t.same(() => t.text('#messages h1'), line.title, '다른 스레드가 열렸어요');
    await t.sees('#messages .answer', 20);
    await goHome(t);
  });
}

/// 화면이 뜰 때의 물방울.
async function opening(t) {
  await t.check('화면을 열 때: 처음부터 다 자란 물방울 하나가 그 자리에 있고, 진짜 물이 이어받아도 그대로', async () => {
    const wet = () => t.count('#home.wet'), home = t.find('#home-drop');
    await t.reload();
    const at = await home.boundingBox(), shots = [];
    for (let after = 0; after < 14;) {   // 물이 이어받은 뒤에도 몇 장 더 본다
      shots.push((await t.page.screenshot({ clip: at })).toString('base64'));
      if (await wet()) after++;
    }
    const far = await t.page.evaluate(unlike, shots);
    if (Math.max(...far) > .1) throw Error('물방울이 바뀌거나 비는 때가 있어요: ' + far.map(n => n.toFixed(2)).join(' '));
  });
}
/// 마지막 장과 눈에 띄게(밝기 10 넘게) 다른 점이 저마다 얼마나 되나(0~1)
async function unlike(shots) {
  const dots = await Promise.all(shots.map(async s => {
    const img = await createImageBitmap(await (await fetch('data:image/png;base64,' + s)).blob()), c = new OffscreenCanvas(img.width, img.height).getContext('2d');
    c.drawImage(img, 0, 0);
    return c.getImageData(0, 0, img.width, img.height).data;
  }));
  const last = dots.at(-1);
  return dots.map(d => d.filter((v, i) => Math.abs(v - last[i]) > 10).length / d.length * 4 / 3);
}

/// 큰 물방울: 답을 말풍선으로 내쉬고, 누르면 삼킨다.
async function drop(t) {
  const talk = async (said, answer) => {
    await t.write('#entry', said);
    await t.keys('Enter');
    await t.until(async () => (await t.state()).talk.some(m => m.text === answer && m.done), '답이 오지 않아요', 20);
  };
  await t.check('물방울에게 말 걸기: 일이 아니면 답이 말풍선으로 나오고, 물방울을 누르면 들어감. 끝난 일의 소식이 막 왔어도 그럼', async () => {
    const news = await t.until(async () => { const last = (await t.state()).talk.at(-1); return last?.kind === 'news' && last.text; }, '끝난 일의 소식이 대화에 오지 않아요', 30);
    await t.press('#side-tabs ' + does('home-side', { k: 'talk' }));
    await t.sees('#side-body >> text=' + news);
    await t.press('#side-tabs ' + does('home-side', { k: 'todo' }));
    await talk('안녕', HELLO);
    await t.sees(SAY, 40);   // 물방울이 모였다가 내쉰다. 바쁜 기계에서는 이 움직임이 길다
    await t.same(() => t.text(SAY), HELLO, '다른 말이 나왔어요');
    await t.press('#home-drop');
    await t.gone(SAY);
  });
  await t.check('답을 기다리는 동안: 물방울 위에 AI 가 하는 일이 한 줄로 바뀌어 나오고, 답이 나오면 사라짐', async () => {
    const DOING = '#home-doing.on';
    await t.write('#entry', '내일 서울 날씨 알려 줘');
    await t.keys('Enter');
    for (const say of ['‘내일 서울 날씨’ 검색 중', '내용 정리하는 중']) await t.sees(`${DOING} >> text=${say}`, 20);
    await t.sees(SAY, 40);
    await t.gone(DOING);
    await t.press('#home-drop');
    await t.gone(SAY);
  });
  await t.check('다 본 답은 물방울을 눌러도 다시 나오지 않음', async () => {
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
  await t.check('답이 나와 있을 때 다른 곳을 누르거나 Esc: 말풍선이 물방울로 들어감. 말풍선 안을 누르면 그대로 있음', async () => {
    await talk('하나 더', MORE);
    await t.sees(SAY, 40);
    await t.press(SAY);
    await nap(600);
    if (!(await t.count(SAY))) throw Error('말풍선 안을 눌렀는데 들어갔어요');
    await t.press('#home-main', { position: { x: 20, y: 20 } });
    await t.gone(SAY);
    await talk('하나 더 말할게', MORE);
    await t.sees(SAY, 40);
    await t.keys('Escape');   // 처음은 쓰는 칸에서 나온다
    await t.keys('Escape');
    await t.gone(SAY);
  });
  await t.check('물방울을 끌었다 놓기: 누른 것으로 치지 않음', async () => {
    await t.drag('#home-drop', [140, 60]);
    await nap(300);
    if (await t.count(SAY)) throw Error('끌었는데 눌린 것처럼 말풍선이 나왔어요');
  });
}

/// 오른쪽 칸의 두 갈래.
async function side(t) {
  const tab = k => '#side-tabs ' + does('home-side', { k });
  const NEWS = '#side-body h3';
  await t.check('지난 대화: 물방울과 나눈 말이 차례대로 보임', async () => {
    await t.press(tab('talk'));
    await t.same(() => t.attr(tab('talk'), 'aria-pressed'), 'true', '지난 대화가 골라지지 않아요');
    await t.sees('#side-body >> text=' + HELLO);
    const said = await t.text('#side-body');
    if (said.indexOf(HELLO) > said.indexOf(AGAIN) || !said.includes('안녕')) throw Error('차례가 다르거나 빠진 말이 있어요: ' + said.slice(0, 200));
  });
  await t.check('새 결과: 새로 끝난 일이 있으면 수가 붙고, 그 줄을 누르면 결과가 열리고 빠짐', async () => {
    await t.press(tab('todo'));
    await seeAll(t);
    const line = await t.give('강릉 당일치기 일정 짜 줘');
    await t.same(() => t.text(NEWS), '새 결과 1', '수가 맞지 않아요');
    await t.press('#side-body ' + does('thread', { id: line.id }));
    await t.sees('#messages .rc');
    await t.until(async () => (await t.threads()).find(l => l.id === line.id).phase === 'done', '봤는데도 새 결과로 남아 있어요');
    await goHome(t);
    await t.gone(NEWS);
  });
}

/// 홈의 줄은 하는 중이거나 기다리는 것만 여섯까지. 그보다 많아도 방금 맡긴 것이 밀려나면 안 된다.
async function many(t) {
  const shown = where => t.page.locator(`${where} ${does('thread')}`).evaluateAll(rows => rows.map(r => +r.dataset.id));
  const newest = async most => (await t.get('/desktop')).items.sort((a, b) => b.job - a.job).map(l => l.id).slice(0, most);   // 일의 번호가 맡긴 차례다
  await t.check('끝난 일은 홈의 줄에 남지 않고, 오른쪽 새 결과에 새것부터 보임', async () => {
    for (const place of ['경주', '속초']) await t.give(place + ' 일정 짜 줘');
    const [last] = await newest(1);
    await t.same(async () => (await shown('#side-body'))[0], last, '오른쪽 새 결과가 새것부터가 아니에요');
    await t.reload();
    await t.same(async () => (await shown('#side-body'))[0], last, '다시 읽으니 새것부터가 아니에요');
    await t.same(() => shown('#home-flow').then(l => l.length), 0, '끝난 일이 홈에 남아 있어요');
  }, { seconds: 90 });
  await t.check('하는 일이 여섯을 넘으면: 방금 맡긴 것은 밀려나지 않고, 다시 읽으면 먼저 맡긴 것부터 여섯이 보임', async () => {
    t.acts([{ when: '오래', plan: { title: '오래 걸리는 일' }, do: [{ wait: 60 }, { end: '요약: 끝.\n파일: 없음' }] }]);
    const had = (await t.threads()).length;
    for (let n = 1; n <= 7; n++) {
      await t.write('#entry', `오래 걸리는 일 ${n} 해 줘`);
      await t.keys('Enter');
      await t.until(async () => (await t.threads()).length === had + n, '스레드가 생기지 않아요', 20);
    }
    const seven = (await newest(7)).reverse();
    await t.same(async () => JSON.stringify(await shown('#home-flow')), JSON.stringify(seven.slice(1)), '방금 맡긴 여섯이 아니에요');
    await t.reload();
    const line = new Map((await t.threads()).map(l => [l.id, l.phase]));
    const want = seven.sort((a, b) => (line.get(b) === 'run') - (line.get(a) === 'run') || a - b).slice(0, 6);
    await t.same(async () => JSON.stringify(await shown('#home-flow')), JSON.stringify(want), '다시 읽은 뒤: 하는 중인 것, 먼저 맡긴 것 차례가 아니에요');
  }, { seconds: 90 });
}
