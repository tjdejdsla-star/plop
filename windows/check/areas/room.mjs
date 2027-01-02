// 프로젝트 대화: 빈 프로젝트에서 스레드 나눠 시작하기, 끝난 것 전해 듣기, 결과 모아 묻기, 최근 활동 칸, 대화 속의 내 차례, 이전 내용 보기.
import { does } from '../hand.mjs';
import { view } from '../panel.mjs';
import { HERE, answer, choose } from './asks.mjs';

export const title = '작업실: 프로젝트 대화';

const ROOM = '가게', LAYER = '#layer', BESIDE = '#beside-head b';
const layer = (name, more) => `${LAYER} ${does(name, more)}`;
const entry = t => t.find('#entry').first().inputValue();
const home = async t => {
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press('#tree ' + does('project', { p: ROOM }));
};

export async function run(t) {
  await t.start();
  t.acts([
    { when: /결과를 모아/, talk: '둘 다 끝났고 남은 쟁점은 없어요.' },
    { when: /어디까지/, talk: '하나씩 하고 있어요.\n\n- 간판: 다 고쳤어요.\n- 장부: 합계를 맞췄어요.' },
    { when: /문패/, plan: { title: '문패 고르기' }, do: [{ choose: { q: '어떤 문패로 할까요?', options: [{ label: '나무' }, { label: '놋쇠' }], rec: 0 } }, { end: '요약: 고르신 문패로 했어요.\n파일: 없음' }] },
    { when: /표 도구/, plan: { title: '표 만드는 도구 깔기' }, do: [{ ask: 'winget install --id Test.Table', why: '표를 만들려고' }, { end: '요약: 도구를 깔았어요.\n파일: 없음' }] },
    ...['그림', '소리'].map(k => ({ when: `${k} 도구`, plan: { title: `${k} 도구 깔기` }, do: [{ ask: `winget install --id Test.${k === '그림' ? 'Draw' : 'Sound'}`, why: `${k}을 다루려고` }, { end: '요약: 도구를 깔았어요.\n파일: 없음' }] })),
    { when: /더 크게/, do: [{ end: '요약: 간판 글을 두 배로 키웠어요.\n파일: 없음' }] },
    { when: /간판/, plan: { title: '간판 고치기' }, do: [{ end: '요약: 간판 글을 세 줄로 줄였어요.\n파일: 없음' }] },
    { when: /장부/, plan: { title: '장부 맞추기' }, do: [{ end: '요약: 이번 달 합계가 맞아요.\n파일: 없음' }] },
    { when: /\d번째 글/, plan: { title: '글 다듬기' }, do: [{ end: '요약: 다듬었어요.\n파일: 없음' }] },
  ]);
  await t.post('/projects', { name: ROOM });
  await t.press('#rail ' + does('main'));
  await view(t, 'expert');   // 활동 칸은 간단히 보기에서는 숨는다
  await starting(t);
  await telling(t);
  await naming(t);
  await gathering(t);
  await activity(t);
  await turn(t);
  await longer(t);
  await more(t);
  await t.check('옆 스레드에서 답장을 보내고 창을 닫아도 프로젝트 대화는 그대로 남음', async () => {
    await t.press('#beside-body ' + does('beside-ends'));
    await t.press('#beside-body .side-row:has-text("장부")');
    await t.same(() => t.text(BESIDE), '장부', '다른 스레드예요');
    await t.write('#beside-entry', '합계를 더 크게 해 줘');
    await t.press('#beside-dock ' + does('beside-send'));
    await t.sees('#beside-body >> text=두 배로 키웠어요', 30);
    await t.press('#beside-head ' + does('inspector'));
    await t.gone('#beside-head b');
    await t.same(() => t.text('#messages h1'), ROOM, '프로젝트 대화를 벗어났어요');
  });
}

async function starting(t) {
  await t.check('빈 프로젝트의 새 스레드: 맡길 일을 적지 않으면 시작하지 않고, 둘을 적으면 둘로 나뉘어 시작함', async () => {
    await home(t);
    await t.press('#messages ' + does('new'));
    await t.press(layer('add-target'));
    await t.write(`${LAYER} [data-title="0"]`, '간판');
    await t.write(`${LAYER} [data-instruction="0"]`, '간판 글 써 줘');
    await t.write(`${LAYER} [data-title="1"]`, '장부');
    await t.press(layer('set-scope'));
    await t.sees(/맡길 일을 적어 주세요/);
    await t.write(`${LAYER} [data-instruction="1"]`, '장부 맞춰 줘');
    await t.press(layer('set-scope'));
    await t.gone(layer('set-scope'));
    await t.heard('간판 글 써 줘');
    await t.heard('장부 맞춰 줘');
    const receipt = '#messages .receipt ' + does('receipt');
    await t.sees(receipt + ' >> text=완료 2', 30);
    await t.same(() => t.text(receipt), '완료 2', '두 작업 모두 끝나지 않았어요');
    await t.sees('#messages .receipt ' + does('combine'));
    await t.until(async () => (await t.count('#messages .heard article')) === 2, '완료한 두 결과가 각각 한 번씩 보이지 않아요');
  });
  await t.check('대화 맨 위의 새 스레드: 이름을 적는 창이 나오고, 취소하면 아무것도 생기지 않음', async () => {
    const had = (await t.threads()).length;
    await home(t);
    await t.press('#chat ' + does('new'));
    await t.sees(`${LAYER} [data-title="0"]`);
    await t.press(layer('dismiss'));
    await t.gone(`${LAYER} [data-title="0"]`);
    if ((await t.threads()).length !== had) throw Error('취소했는데 스레드가 생겼어요');
  });
}

async function naming(t) {
  await t.check('답에 적힌 스레드 이름: 이름표가 되고, 누르면 옆에 열림', async () => {
    await home(t);
    await t.post('/capture', { text: '어디까지 했어?', from: 'windows', room: ROOM });
    const tag = '#messages .answer .rt-th:has-text("장부")';
    await t.sees(tag, 20);
    await t.press(tag);
    await t.same(() => t.text(BESIDE), '장부', '옆에 열리지 않아요');
    await t.press(does('beside-back'));
  });
  await t.check('보기에서 고른 뒤: 물음과 고른 것만 카드로 남고, 스레드에서도 같음', async () => {
    const { id } = await t.give('문패 골라 줘', { want: 'me', room: ROOM });
    await t.press('#messages [id^="turn-ask:"] ' + does('thread', { id }));
    await t.same(() => t.text(BESIDE), '문패 고르기', '물음이 있는 스레드가 열리지 않아요');
    await t.press('#beside-head ' + does('beside-back'));
    const ends = '#beside-body ' + does('beside-ends');
    if (await t.count(ends + '[aria-expanded=true]')) await t.press(ends);
    for (const value of ['true', 'false']) {
      await t.press(ends);
      await t.same(() => t.attr(ends, 'aria-expanded'), value, '끝난 스레드를 접고 펼 수 없어요');
    }
    await choose(t, '#messages .tc-told', '놋쇠');
    await t.phase(id, 'new');
    const card = '#messages .tc-did:has-text("어떤 문패로 할까요?") .tc-chose >> text=놋쇠';
    await t.sees(card);
    await t.press('#tree ' + does('thread', { id }));
    await t.sees(card);
    await home(t);
  });
}

/// 끝난 스레드를 plop 이 프로젝트 대화에서 전하는 자리.
const heard = name => `#messages .heard article:has-text("${name}")`;
async function telling(t) {
  await t.check('끝난 스레드: 프로젝트 대화에서 이름과 결과를 전하고, 이름을 누르면 옆에 열리고, 크게 보기로 그 스레드로 감', async () => {
    await home(t);
    for (const [name, end] of [['간판', '간판 글을 세 줄로 줄였어요'], ['장부', '이번 달 합계가 맞아요']]) await t.sees(`${heard(name)} >> text=${end}`);
    await t.press(`${heard('장부')} .heard-from ${does('thread')}`);
    await t.same(() => t.text(BESIDE), '장부', '옆에 열리지 않아요');
    // 읽기 표시가 동기화되면 장부가 새 결과에서 끝난 것으로 옮겨간다.
    await t.until(async () => (await t.threads()).some(l => l.title === '장부' && l.phase === 'done'), '장부가 본 것으로 바뀌지 않아요');
    await t.press(does('beside-back'));
    await t.same(() => t.text(BESIDE), '스레드', '목록으로 돌아오지 않아요');
    const ends = '#beside-body ' + does('beside-ends');
    await t.until(async () => await t.count(ends) || await t.count('#beside-body .side-row:has-text("장부")'), '읽은 스레드가 목록에 반영되지 않아요');
    if (await t.count(ends + '[aria-expanded=false]')) await t.press(ends);
    await t.press('#beside-body ' + does('beside') + ' >> text=장부');
    await t.press(does('beside-big'));
    await t.same(() => t.text('#messages h1'), '장부', '그 스레드로 가지 않아요');
  });
  await t.check('전한 결과에 답장: 쓰는 칸에 어디에 보내는지 보이고, 그만두면 걷힘. 보내면 그 스레드가 이어서 하고 대화는 그대로임', async () => {
    const had = (await t.threads()).length, chip = '#attached >> text=간판에 답장', reply = `${heard('간판')} ${does('answer-to')}`;
    await home(t);
    await t.press(reply);
    await t.sees(chip);
    await t.press(does('answer-off'));
    await t.gone(chip);
    await t.press(reply);
    await t.write('#entry', '글씨를 더 크게 해 줘');
    await t.press('#composer ' + does('send'));
    await t.gone(chip);
    await t.sees(`${heard('간판')} >> text=두 배로 키웠어요`, 30);
    await t.same(() => t.text('#messages h1'), ROOM, '대화가 바뀌었어요');
    if ((await t.threads()).length !== had) throw Error('이어서 하지 않고 스레드를 새로 열었어요');
  });
}

async function gathering(t) {
  await t.check('결과 모아 묻기: 쓰는 칸에 물을 말이 적히고, 보내면 두 결과를 함께 받은 AI 가 답함', async () => {
    await home(t);
    await t.press('#messages ' + does('combine'));
    await t.until(async () => /결과를 모아/.test(await entry(t)), '물을 말이 적히지 않아요');
    await t.press('#composer ' + does('send'));
    await t.sees('#messages >> text=남은 쟁점은 없어요', 20);
    const asked = t.told('chat').find(l => /결과를 모아/.test(l.text));
    for (const part of ['두 배로 키웠어요', '합계가 맞아요']) if (!(asked.text + asked.told).includes(part)) throw Error('AI 가 받지 못한 결과: ' + part);
  });
  await t.check('나눈 요청의 줄: 누르면 스레드마다의 결과가 나오고, 대화 열기로 그 스레드로 감', async () => {
    await home(t);
    await t.press(t.page.locator('#messages ' + does('receipt')).first());
    await t.sees(`${LAYER} >> text=이번 달 합계가 맞아요`);
    await t.press(t.page.locator(layer('thread')).first());
    await t.gone(`${LAYER} >> text=이번 달 합계가 맞아요`);
    await t.sees('#messages >> text=간판 글을 세 줄로 줄였어요');
  });
}

async function activity(t) {
  const ready = async () => {
    await home(t);
    if (!await t.count('#activity')) await t.press('.panels ' + does('activity'));
  };
  await t.check('최근 활동의 줄: 누르면 그 스레드가 옆에 열림', async () => {
    await ready();
    const row = '#activity ' + does('look'), name = await t.attr(row, 'aria-label');
    await t.press(row);
    await t.same(() => t.text(BESIDE), name, '다른 스레드가 열렸어요');
  });
  await t.check('최근 활동 이름: 누르면 기록 화면으로 감', async () => {
    await ready();
    await t.press('#activity ' + does('history'));
    await t.same(() => t.attr('#rail ' + does('history'), 'aria-current'), 'page', '기록 화면이 아니에요');
    await t.press('#rail ' + does('main'));
  });
  await t.check('활동 칸의 터미널: 누르면 검토 창에 터미널이 열림', async () => {
    await ready();
    await t.press('#activity ' + does('terminal'));
    await t.same(() => t.attr('#inspect-tabs ' + does('inspect-tab', { tab: 'terminal' }), 'aria-pressed'), 'true', '터미널이 열리지 않아요');
  });
}

async function turn(t) {
  await t.check('대화 속의 내 차례: 이름을 누르면 옆에 열리고, 크게 보기로 가서 허용하면 이어서 끝남', async () => {
    const asked = await t.give('표 도구 깔아 줘', { room: ROOM, want: 'me' });
    await home(t);
    await t.sees(HERE);
    await t.press(`${heard('표 만드는 도구 깔기')} .heard-from ${does('look')}`);
    await t.same(() => t.text(BESIDE), '표 만드는 도구 깔기', '옆에 열리지 않아요');
    await t.press(does('beside-big'));
    await t.same(() => t.text('#messages h1'), '표 만드는 도구 깔기', '그 스레드로 가지 않아요');
    await t.press(`${HERE} ${answer('허용')}`);
    await t.phase(asked.id, 'new');
    await t.gone(HERE + ':not(.tc-held)');
  });
}

async function more(t) {
  await t.check('물음 둘: 저마다 대화 안에서 답하고, 위로 올려 보이지 않으면 쓰는 칸 위의 내 차례 2 가 그리로 데려감', async () => {
    for (const k of ['그림', '소리']) await t.give(`${k} 도구 깔아 줘`, { room: ROOM, want: 'me' });
    await home(t);
    await t.same(() => t.count(HERE), 2, '둘 다 보여야 해요');
    await t.page.locator('#log').hover();
    await t.until(async () => { await t.page.mouse.wheel(0, -2000); return t.count('#decision ' + does('to-turn')); }, '위로 올려도 내 차례 줄이 나오지 않아요');   // 새 소식이 와서 끝으로 돌아가면 사람처럼 또 굴린다
    await t.press('#decision ' + does('to-turn') + ' >> text=내 차례 2');
    await t.gone('#decision ' + does('to-turn'));
    await t.press(`${heard('그림 도구 깔기')} ${answer('거절')}`);
    await t.until(async () => (await t.count(HERE + ':not(.tc-held)')) === 1, '답한 물음이 그대로 있어요');
  });
}

async function longer(t) {
  await t.check('이전 내용 보기: 대화가 길면 맨 위에 나오고, 누르면 처음 한 말까지 보임', async () => {
    const first = '#messages >> text=스레드별로 맡긴 요청';
    for (let i = 1; i <= 6; i++) await Promise.all([1, 2, 3, 4, 5].map(k => t.post('/capture', { text: `${i * 10 + k}번째 글 다듬어 줘`, from: 'windows', room: ROOM })));
    await t.until(async () => (await t.threads()).filter(l => l.phase === 'run').length === 0 && t.told('work').filter(l => /번째 글/.test(l.text)).length >= 30, '맡긴 것이 끝나지 않아요', 80);
    await home(t);
    await t.sees('#messages ' + does('earlier'), 15);
    if (await t.count(first)) throw Error('줄이지 않고 모두 보여요');
    await t.press('#messages ' + does('earlier'));
    await t.sees(first, 10);
    await t.gone('#messages ' + does('earlier'));
  }, { seconds: 120 });
}
