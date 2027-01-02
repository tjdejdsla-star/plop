// 메모의 저장한 것: 적기, plop 의 생각, 덧붙이기, 고치기, 알림, 맡기기, 지난 자료로 옮기기, 버리기와 복구.
import { does, WIN } from '../hand.mjs';
import { hour } from '../plop.mjs';

export const title = '메모';

/// AI 가 메모 하나를 읽고 적는 생각. words 는 메모의 첫머리.
export const thinks = (words, more = {}) => ({
  when: `(직접 적은 메모:\\n|주소: )${words}`,
  json: { gist: `${words}: 읽고 적은 생각이에요.`, line: `${words} 한 줄 생각`, where: '아직 없어요', cost: '10분쯤', block: '없어요', step: `${words} 자료 모으기`, act: '자료 모으기', read: 'all', ...more },
});
/// 목록의 한 줄. 찾아온 것은 줄, 저장한 것은 그림 칸, 적용한 것은 이름 줄이지만 단추 이름은 같다.
export const rowOf = (t, words) => t.page.locator('#library ' + does('memo-one'), { hasText: words });
export const headOf = (t, words) => t.page.locator('.dig-stage h1', { hasText: words });
export const memoOf = async (t, words) => (await t.get('/memos?state=all')).items.find(m => m.title.includes(words));
export const act = k => does('me-act', { k });
/// 메모에 물은 말 하나에 AI 가 하는 답. wait 는 답하기까지 걸리는 초.
export const asks = (words, talk, wait = 0) => ({ when: `\\[이번 말\\]\\n${words.replace('?', '\\?')}`, talk, wait });
const chat = k => does('me-open', { k });
/// 휴지통의 줄. 여기서는 줄이 아니라 복구 단추를 누른다.
export const binned = (t, words) => t.page.locator('.dig-page .dig-tool', { hasText: words });

export async function toMemos(t, tab = 'kept') {
  if (await t.count('#layer .sheet')) await t.keys('Escape');   // 앞 점검이 열어 두고 멈춘 메뉴
  await t.press('#rail ' + does('memo'));
  await t.press(does('me-tab', { k: tab }));
  await t.same(() => t.attr(does('me-tab', { k: tab }), 'aria-selected'), 'true', '칸이 바뀌지 않아요');
}

/// 바깥 사이트가 없는 자리에서 example.com 들을 대신한다. 윈도우에서는 쓰던 브라우저가 진짜를 연다.
export const standIn = t => WIN || t.plop.context.route(/^https:\/\/example\./, r => r.fulfill({ contentType: 'text/html', body: '<title>Example Domain</title>' }));

/// 메모 화면에서 적고, plop 이 생각을 적을 때까지 기다린다.
export async function jot(t, words) {
  await toMemos(t);
  await t.write('#memo-new', words);
  await t.keys('Enter');
  await t.until(async () => { const m = await memoOf(t, words); return m && m.state !== 'reading' && m.line; }, `plop 이 생각을 적지 않아요: ${words}`, 20);
  await t.sees(rowOf(t, words));
}

/// 그 메모를 골라 펼친다.
export async function openMemo(t, words, tab = 'kept') {
  await toMemos(t, tab);
  await t.press(rowOf(t, words));
  await t.sees(headOf(t, words));
}

/// 펼친 메모의 … 에서 하나를 누른다.
export async function more(t, name) {
  await t.press('.dig-stage ' + does('me-more'));
  await t.press(t.page.locator('#layer .option', { hasText: name }));
}

const SCRIPT = ['우유', '벽지', '화분', '커튼', '책장', '번역기'].map(w => thinks(w));

export async function run(t) {
  await t.start();
  t.acts(SCRIPT);
  await standIn(t);
  await writing(t);
  await reading(t);
  await editing(t);
  await putting(t);
  await handing(t);
  await tools(t);
  await t.check('직접 하는 일은 본문의 내일 알려 주기로 알림을 정함', async () => {
    t.acts([thinks('산책', { step: '공원에 가기', act: '산책하기' })]);
    await jot(t, '산책 다녀오기');
    await openMemo(t, '산책 다녀오기');
    await t.press('.dig-acts ' + act('remind'));
    await t.until(async () => (await memoOf(t, '산책'))?.remind?.sched, '내일 알림이 없어요');
    await t.sees('.dig-bell >> text=내일');
  });
}

async function writing(t) {
  await t.check('메모가 없을 때: 메모 쓰기를 누르면 적는 칸에 커서가 감', async () => {
    await toMemos(t);
    await t.sees(/아직 메모가 없어요/);
    await t.press(does('manage-memo'));
    await t.page.keyboard.type('우유 사기');
    await t.same(() => t.page.inputValue('#memo-new'), '우유 사기', '적는 칸에 써지지 않아요');
  });
  await t.check('쓰던 메모: 다른 화면에 다녀와도 그대로 남음', async () => {
    await t.press('#rail ' + does('auto'));
    await t.press('#rail ' + does('memo'));
    await t.same(() => t.page.inputValue('#memo-new'), '우유 사기', '쓰던 메모가 사라졌어요');
  });
  await t.check('메모 적기: Enter 를 누르면 저장한 것에 생기고, 펼치면 plop 의 생각이 있음', async () => {
    await jot(t, '우유 사기');
    await t.same(() => t.page.inputValue('#memo-new'), '', '담은 뒤에도 글이 남아 있어요');
    await openMemo(t, '우유 사기');
    await t.sees(/우유: 읽고 적은 생각이에요/);
    await t.sees(/우유 자료 모으기/);
  });
  await t.check('빈칸만 적고 Enter: 메모가 생기지 않음', async () => {
    const before = (await t.get('/memos?state=all')).items.length;
    await toMemos(t);
    await t.write('#memo-new', '   ');
    await t.keys('Enter');
    await jot(t, '벽지 고르기');
    await t.same(async () => (await t.get('/memos?state=all')).items.length, before + 1, '빈 메모가 생겼어요');
  });
}

async function reading(t) {
  await t.check('메모 펼치기: 새 표시가 사라지고, 목록으로를 누르면 목록으로 돌아감', async () => {
    await openMemo(t, '벽지 고르기');
    await t.until(async () => !(await memoOf(t, '벽지')).fresh, '본 것으로 남지 않았어요');
    await t.press(does('me-up'));
    await t.sees(rowOf(t, '우유 사기'));
    await t.gone(rowOf(t, '벽지 고르기').locator('[data-state=new]'));
  });
  await t.check('저장한 것에서 카드와 목록을 바꿔도 같은 자료가 보이고 원래 보기로 돌아감', async () => {
    const layout = does('me-layout'), list = '.dig-cards.is-list .memo-line', grid = '.dig-cards:not(.is-list) .dig-card';
    const fromList = await t.count(list);
    await t.sees(fromList ? list : grid);
    await t.press(layout);
    await t.sees(fromList ? grid : list);
    await t.sees(rowOf(t, '우유 사기'));
    await t.press(layout);
    await t.sees(fromList ? list : grid);
  });
  await t.check('Esc: 펼친 메모에서 목록으로 돌아감', async () => {
    await openMemo(t, '벽지 고르기');
    await t.keys('Escape');
    await t.gone('.dig-stage');
    await t.sees(rowOf(t, '벽지 고르기'));
  });
  await t.check('이 자료에 대해 묻거나 시키기: 물은 말 아래에 plop 의 답이 이어지고, 두 번째를 보내도 위로 튀지 않음', async () => {
    t.acts([asks('작은 방이라', '흰색이 가장 넓어 보여요.\n[근거] 벽지 고르는 법 | https://example.com/paper'), asks('비싸?', '한 롤에 만 원쯤이에요.' + '\n방마다 창과 문을 빼고 벽지를 재 보세요.'.repeat(14), 1), ...SCRIPT]);
    await openMemo(t, '벽지 고르기');
    await t.write('#auto-ask', '작은 방이라 흰색이 좋겠어');
    await t.keys('Enter');
    await t.sees('.dig-chat .dig-me >> text=작은 방이라 흰색이 좋겠어');
    await t.same(() => t.page.inputValue('#auto-ask'), '', '보낸 뒤에도 글이 남아 있어요');
    await t.sees('.dig-re >> text=흰색이 가장 넓어 보여요', 20);
    await t.sees(chat('talk') + ' >> text=1');
    const box = t.page.locator('.dig-text'), from = await box.evaluate(b => { const root = b.getRootNode(); window.lowest = b.scrollTop; const see = () => { window.lowest = Math.min(window.lowest, root.querySelector('.dig-text')?.scrollTop ?? 0); window.seeing = requestAnimationFrame(see); }; see(); return b.scrollTop; });
    await t.write('#auto-ask', '비싸?');
    await t.keys('Enter');
    await t.sees('.dig-re >> text=찾아보고 있어요');
    await t.sees('.dig-re >> text=한 롤에 만 원쯤이에요', 20);
    const lowest = await t.page.evaluate(() => { cancelAnimationFrame(window.seeing); return window.lowest; });
    if (lowest < from - 1) throw Error(`보낸 뒤 위로 튀었어요: ${from} 에서 ${lowest}`);
  });
  await t.check('나눈 대화: 다시 열면 접혀 있고, 버튼으로 펴고 접으며, 답의 바탕이 된 곳이 열림', async () => {
    await openMemo(t, '우유');
    await openMemo(t, '벽지 고르기');
    await t.gone('.dig-chat');
    await t.press(chat('talk'));
    await t.sees('.dig-re >> text=흰색이 가장 넓어 보여요');
    await t.outside(() => t.press(t.page.locator('.dig-from button', { hasText: '벽지 고르는 법' })), /example\.com\/paper/);
    await t.press(chat('talk'));
    await t.gone('.dig-chat');
  });
  await t.check('위로 가기와 아래로 가기: 글이 자리보다 길 때만 나오고, 누르면 그 끝으로 감', async () => {
    await t.size(1100, 620);
    await openMemo(t, '벽지 고르기');
    await t.press(chat('talk'));
    const top = () => t.page.locator('.dig-text').evaluate(b => b.scrollTop), end = () => t.page.locator('.dig-text').evaluate(b => Math.round(b.scrollHeight - b.clientHeight - b.scrollTop));
    await t.press(does('me-run', { k: 'up' }));
    await t.same(top, 0, '맨 위로 가지 않아요');
    await t.press(does('me-run', { k: 'down' }));
    await t.until(async () => await end() < 2, '맨 아래로 가지 않아요');
    await t.press(does('me-run', { k: 'up' }));
    await t.same(top, 0, '맨 위로 가지 않아요');
    // 글이 다 보이게 되면 다음 때를 기다리지 않고 바로 들어간다. 앞뒤 두 장면 사이에 다시 그려지지 않게 한자리에서 본다
    const left = await t.page.locator('.dig-text').evaluate(async b => {
      const rest = [...b.children].slice(1), ends = b.nextElementSibling, frame = () => new Promise(requestAnimationFrame);
      await frame(); await frame();   // 올라가던 스크롤이 다 멎은 뒤에
      const was = ends.className;
      for (const e of rest) e.style.display = 'none';
      await frame(); await frame(); await frame();
      const now = ends.className;
      for (const e of rest) e.style.display = '';
      return { was, now };
    });
    if (!left.was.includes('is-down')) throw Error('글이 긴데 아래로 가는 버튼이 없어요');
    if (left.now.includes('is-')) throw Error('글이 다 보이는데 버튼이 남아 있어요');
    await t.size(1440, 900);
  });
  await t.check('더 보기: 메뉴가 뜨고 Esc 로 닫힘', async () => {
    await openMemo(t, '벽지 고르기');
    await t.press('.dig-stage ' + does('me-more'));
    await t.sees('#layer .option');
    await t.keys('Escape');
    await t.gone('#layer .option');
  });
  await t.check('오른쪽 누르기: 그 메모의 메뉴가 뜨고 바깥을 누르면 닫힘', async () => {
    await toMemos(t);
    await t.press(rowOf(t, '우유 사기'), { button: 'right' });
    await t.sees(t.page.locator('#layer h2', { hasText: '우유 사기' }));
    await t.page.mouse.click(900, 600);
    await t.gone('#layer .option');
  });
}

async function editing(t) {
  await t.check('고치기: 취소하면 아무것도 바뀌지 않음', async () => {
    await openMemo(t, '우유 사기');
    await more(t, '고치기');
    await t.write('#memo-title', '두유 사기');
    await t.press(does('me-edit-no'));
    await t.sees(headOf(t, '우유 사기'));
    await t.same(async () => (await memoOf(t, '우유'))?.title, '우유 사기', '취소했는데 바뀌었어요');
  });
  await t.check('고치기: 저장하면 제목과 글이 바뀌고 다시 켜도 그대로', async () => {
    await openMemo(t, '우유 사기');
    await more(t, '고치기');
    await t.write('#memo-title', '우유 두 통 사기');
    await t.write('#memo-text', '우유 두 통, 저지방으로');
    await t.press(does('me-edit-yes'));
    await t.sees(headOf(t, '우유 두 통 사기'));
    await t.sees(/우유 두 통, 저지방으로/);
    await t.reload();
    await openMemo(t, '우유 두 통 사기');
    await t.sees(/우유 두 통, 저지방으로/);
  });
}

async function putting(t) {
  await t.check('지난 자료로 옮기기: 목록에서 빠지고, 되돌리기를 누르면 돌아옴', async () => {
    await jot(t, '화분 물 주기');
    await openMemo(t, '화분 물 주기');
    await more(t, '지난 자료로 옮기기');
    await t.sees(/지난 자료로 옮겼어요/);
    await t.gone(rowOf(t, '화분 물 주기'));
    await t.same(async () => (await memoOf(t, '화분')).state, 'folded', '넘겨지지 않았어요');
    await t.press('#toast ' + does('undo'));
    await t.sees(rowOf(t, '화분 물 주기'));
    await t.same(async () => (await memoOf(t, '화분')).state, 'kept', '되돌려지지 않았어요');
  });
  await t.check('지난 자료 보기: 펼쳐서 다시 꺼내기를 누르면 저장한 것으로 돌아옴', async () => {
    await openMemo(t, '화분 물 주기');
    await more(t, '지난 자료로 옮기기');
    await t.press('#toast:not([hidden])[data-note=undo] > span[role=button]');
    await t.gone('#toast[data-note=undo]:not([hidden])');
    await t.same(async () => (await memoOf(t, '화분')).state, 'folded', '알림만 닫았는데 되돌려졌어요');
    await t.press(does('me-sub', { k: 'past' }));
    await t.press(rowOf(t, '화분 물 주기'));
    await t.sees(headOf(t, '화분 물 주기'));
    await t.press('.dig-acts ' + act('front'));
    await t.same(async () => (await memoOf(t, '화분')).state, 'kept', '다시 꺼내지지 않았어요');
    await toMemos(t);
    await t.sees(rowOf(t, '화분 물 주기'));
    await t.gone(does('me-sub', { k: 'past' }));
  });
  await t.check('지난 자료의 더 보기 › 다시 꺼내기: 저장한 것으로 돌아옴', async () => {
    await openMemo(t, '화분 물 주기');
    await more(t, '지난 자료로 옮기기');
    await t.press('#toast:not([hidden])[data-note=undo] > span[role=button]');
    await t.gone('#toast[data-note=undo]:not([hidden])');
    await t.same(async () => (await memoOf(t, '화분')).state, 'folded', '알림만 닫았는데 되돌려졌어요');
    await t.press(does('me-sub', { k: 'past' }));
    await t.press(rowOf(t, '화분 물 주기'));
    await more(t, '다시 꺼내기');
    await t.same(async () => (await memoOf(t, '화분')).state, 'kept', '다시 꺼내지지 않았어요');
    await toMemos(t);
    await t.sees(rowOf(t, '화분 물 주기'));
  });
  await t.check('버리기: 바로 사라지고, 되돌리기를 누르면 그대로 돌아옴', async () => {
    await openMemo(t, '화분 물 주기');
    await t.press('.dig-acts ' + act('drop'));
    await t.sees(/버렸어요/);
    await t.gone(rowOf(t, '화분 물 주기'));
    await t.until(async () => !(await memoOf(t, '화분')), '버려지지 않았어요');
    await t.press('#toast ' + does('undo'));
    await t.until(async () => (await memoOf(t, '화분'))?.line === '화분 한 줄 생각', 'plop 의 생각까지 돌아오지 않았어요');
    await toMemos(t);
    await t.sees(rowOf(t, '화분 물 주기'));
  });
  await t.check('휴지통: 버린 것이 며칠 남았는지 보이고, 복구를 누르면 저장한 것으로 돌아옴', async () => {
    await openMemo(t, '화분 물 주기');
    await more(t, '버리기');
    await t.until(async () => !(await memoOf(t, '화분')), '버려지지 않았어요');
    await t.press(does('me-sub', { k: 'bin' }));
    await t.sees(binned(t, '화분 물 주기').getByText('30일 남음'));
    await t.press(binned(t, '화분 물 주기').locator(act('back')));
    await t.sees(/저장한 것으로 복구했어요/);
    await t.gone(binned(t, '화분 물 주기'));
    await t.press(does('me-up'));
    await t.sees(rowOf(t, '화분 물 주기'));
    await t.gone(does('me-sub', { k: 'bin' }));
  });
}

async function handing(t) {
  await t.check('내일 알려 주기: 내일 알림이 붙고, 바꾸면 그날로 옮겨지고, 취소하면 떨어짐', async () => {
    await jot(t, '커튼 빨기');
    await openMemo(t, '커튼 빨기');
    await more(t, '내일 알려 주기');
    const line = says => t.page.locator('.dig-line').getByText(says);
    await t.sees(line(/^내일/));
    await t.until(async () => (await memoOf(t, '커튼')).remind?.sched, '알림이 걸리지 않았어요');
    const sched = async () => (await memoOf(t, '커튼')).remind?.sched;   // 옮기는 사이에 읽으면 잠깐 비어 있다
    const move = async (to, says) => {
      const was = await sched();
      await t.press('.dig-line ' + act('when'));
      await t.press(t.page.locator('#layer').getByText(to, { exact: true }));
      await t.until(async () => ![was, undefined].includes(await sched()), '알림이 옮겨지지 않았어요');
      await t.sees(line(says));
    };
    await move('다음 주 월요일', /일/);
    if (hour() < 19) await move('오늘 저녁', /^오늘/);   // 저녁이 지나면 나오지 않는다
    await move('내일 아침', /^내일/);
    await toMemos(t);
    await t.sees(rowOf(t, '커튼 빨기').getByText(/내일/));
    await openMemo(t, '커튼 빨기');
    await more(t, '알림 바꾸기');
    await t.press('#layer ' + act('unremind'));
    await t.gone('.dig-line ' + act('when'));
    await t.until(async () => !(await memoOf(t, '커튼')).remind, '알림이 거둬지지 않았어요');
  });
  await t.check('plop 이 지은 단추로 맡기기: 보던 자리에 그대로 있고, 어디로 옮겼는지 보이다가 저절로 끝남으로 바뀜', async () => {
    await jot(t, '책장 정리');
    await openMemo(t, '책장 정리');
    t.acts([{ when: '책장 자료', plan: { title: '책장 자료 모으기' }, do: [{ wait: 8 }, { end: '요약: 책장 자료를 모았어요.\n파일: 없음' }] }, ...SCRIPT]);
    const now = words => t.page.locator('.dig-note', { hasText: words });
    await t.press('.dig-acts ' + act('do'));
    await t.sees(/맡겼어요/);
    await t.sees(now('적용한 것으로 옮겼어요'));
    await t.sees('.dig-acts ' + does('thread'), 15);
    await t.until(async () => (await memoOf(t, '책장')).applied?.state === 'done', '맡긴 일이 끝나지 않아요', 40);
    await t.sees(now('끝났어요'), 15);   // 보고만 있어도 바뀌어야 한다
    await t.sees('.dig-text >> text=책장 자료를 모았어요');
  });
  await t.check('스레드 보기: 메모로 맡긴 일의 스레드가 열림', async () => {
    await openMemo(t, '책장 정리', 'installed');
    const { thread_id } = await memoOf(t, '책장');
    await t.press('.dig-acts ' + does('thread', { id: thread_id }));
    await t.sees('#log');
    await t.sees(/책장 자료 모으기/);
  });
  await t.check('맡기기 취소: 다시 맡길 수 있게 돌아옴', async () => {
    await openMemo(t, '책장 정리', 'installed');
    await more(t, '맡기기 취소');
    await t.until(async () => (await memoOf(t, '책장')).state === 'kept', '되돌려지지 않았어요');
    await t.sees('.dig-acts ' + act('do'));
  });
}

async function tools(t) {
  await t.check('적용한 것: 도구를 붙이는 메모를 맡기면 저장한 것에서 빠져 그 칸에 있고, 지난 것과 휴지통을 거쳐 돌아옴', async () => {
    t.acts([{ when: '번역기 도구 설치', plan: { title: '번역기 도구 설치' }, do: [{ wait: 3 }, { end: '요약: 번역기 도구를 설치했어요.\n파일: 없음' }] },
      thinks('번역기', { step: '번역기 도구 설치하기', act: '설치하기', install: '번역기 도구' })]);
    await toMemos(t, 'installed');
    await t.sees(/아직 적용한 것이 없어요/);
    await jot(t, '번역기 붙이기');
    await openMemo(t, '번역기 붙이기');
    await t.press('.dig-acts ' + act('do'));
    await t.sees('.dig-acts ' + does('thread'), 15);
    await t.sees(headOf(t, '번역기 붙이기'));
    await toMemos(t);
    await t.gone(rowOf(t, '번역기'));
    await toMemos(t, 'installed');
    await t.sees(rowOf(t, '번역기 도구').getByText(/적용/), 20);
    await t.until(async () => (await memoOf(t, '번역기')).applied?.state === 'done', '맡긴 일이 끝나지 않아요', 30);
    await openMemo(t, '번역기 도구', 'installed').catch(() => t.sees(headOf(t, '번역기 붙이기')));   // 줄에는 도구 이름, 펼치면 메모 제목
    await more(t, '지난 자료로 옮기기');
    await t.gone(rowOf(t, '번역기 도구'));
    await t.press(does('me-sub', { k: 'past' }));
    await t.press(rowOf(t, '번역기 도구'));
    await more(t, '버리기');
    await t.until(async () => !(await memoOf(t, '번역기')), '버려지지 않았어요');
    await toMemos(t);
    await t.press(does('me-sub', { k: 'bin' }));
    await t.press(binned(t, '번역기').locator(act('back')));
    await t.sees(/복구했어요/);
    await t.until(async () => !!(await memoOf(t, '번역기')), '돌아오지 않았어요');
  });
}
