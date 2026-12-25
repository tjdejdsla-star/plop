// 메모: 적기, plop 의 생각, 덧붙이기, 고치기, 알림, 맡기기, 보관과 지우기, 되돌리기.
import { does, WIN } from '../hand.mjs';

export const title = '메모';

/// AI 가 메모 하나를 읽고 적는 생각. words 는 메모의 첫머리.
export const thinks = (words, more = {}) => ({
  when: `(직접 적은 메모:\\n|주소: )${words}`,
  json: { gist: `${words}: 읽고 적은 생각이에요.`, line: `${words} 한 줄 생각`, where: '아직 없어요', cost: '10분쯤', block: '없어요', step: `${words} 자료 모으기`, act: '자료 모으기', read: 'all', ...more },
});
export const rowOf = (t, words) => t.page.locator('#tool-list ' + does('memo-one'), { hasText: words });
export const memoOf = async (t, words) => (await t.get('/memos?state=all')).items.find(m => m.title.includes(words));

export async function toMemos(t) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');   // 앞 점검이 열어 두고 멈춘 메뉴
  await t.press('#rail ' + does('memo'));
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

/// 그 메모를 골라 오른쪽에 펼친다.
export async function openMemo(t, words) {
  await toMemos(t);
  await t.press(rowOf(t, words));
  await t.sees(t.page.locator('#library h1', { hasText: words }));
}

/// 고른 메모의 … 에서 하나를 누른다.
export async function more(t, name) {
  await t.press('#library ' + does('me-more'));
  await t.press(t.page.locator('#layer .option', { hasText: name }));
}

const SCRIPT = ['우유', '벽지', '화분', '커튼', '책장'].map(w => thinks(w));

export async function run(t) {
  await t.start();
  t.acts(SCRIPT);
  await writing(t);
  await reading(t);
  await editing(t);
  await putting(t);
  await handing(t);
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
  await t.check('메모 적기: Enter 를 누르면 목록에 생기고 plop 의 생각이 적힘', async () => {
    await jot(t, '우유 사기');
    await t.same(() => t.page.inputValue('#memo-new'), '', '담은 뒤에도 글이 남아 있어요');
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
  await t.check('메모 고르기: 오른쪽에 펼쳐지고 새 표시가 사라짐', async () => {
    await openMemo(t, '벽지 고르기');
    await t.same(() => t.attr(rowOf(t, '벽지 고르기'), 'aria-current'), 'true', '고른 줄이 짙어지지 않아요');
    await t.gone(rowOf(t, '벽지 고르기').locator('[data-state=new]'));
    await t.until(async () => !(await memoOf(t, '벽지')).fresh, '본 것으로 남지 않았어요');
  });
  await t.check('화살표 ↑ ↓: 위아래 메모로 옮겨 가고 오른쪽도 바뀜', async () => {
    await openMemo(t, '벽지 고르기');
    await rowOf(t, '벽지 고르기').focus();
    await t.keys('ArrowDown');
    await t.sees(t.page.locator('#library h1', { hasText: '우유 사기' }));
    await t.keys('ArrowUp');
    await t.sees(t.page.locator('#library h1', { hasText: '벽지 고르기' }));
  });
  await t.check('생각 덧붙이기: 덧붙인 말 아래에 plop 의 답이 이어짐', async () => {
    t.acts([thinks('벽지', { reply: '흰색이면 작은 방도 넓어 보여요', line: '흰 벽지가 어울려요' }), ...SCRIPT]);
    await openMemo(t, '벽지 고르기');
    await t.write('#auto-ask', '작은 방이라 흰색이 좋겠어');
    await t.press(does('au-ask'));
    await t.sees(/작은 방이라 흰색이 좋겠어/);
    await t.sees(/흰색이면 작은 방도 넓어 보여요/, 20);
    await t.same(() => t.page.inputValue('#auto-ask'), '', '보낸 뒤에도 글이 남아 있어요');
    await t.same(async () => (await memoOf(t, '벽지')).line, '흰 벽지가 어울려요', '생각을 고치지 않았어요');
  });
  await t.check('더 보기: 메뉴가 뜨고 Esc 로 닫힘', async () => {
    await openMemo(t, '벽지 고르기');
    await t.press('#library ' + does('me-more'));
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
    await t.sees(t.page.locator('#library h1', { hasText: '우유 사기' }));
    await t.same(async () => (await memoOf(t, '우유'))?.title, '우유 사기', '취소했는데 바뀌었어요');
  });
  await t.check('고치기: 저장하면 제목과 글이 바뀌고 다시 켜도 그대로', async () => {
    await openMemo(t, '우유 사기');
    await more(t, '고치기');
    await t.write('#memo-title', '우유 두 통 사기');
    await t.write('#memo-text', '우유 두 통, 저지방으로');
    await t.press(does('me-edit-yes'));
    await t.sees(t.page.locator('#library h1', { hasText: '우유 두 통 사기' }));
    await t.sees(/우유 두 통, 저지방으로/);
    await t.reload();
    await openMemo(t, '우유 두 통 사기');
    await t.sees(/우유 두 통, 저지방으로/);
  });
}

async function putting(t) {
  await t.check('보관: 목록에서 빠지고, 되돌리기를 누르면 돌아옴', async () => {
    await jot(t, '화분 물 주기');
    await openMemo(t, '화분 물 주기');
    await more(t, '보관');
    await t.sees(/보관했어요/);
    await t.gone(rowOf(t, '화분 물 주기'));
    await t.same(async () => (await memoOf(t, '화분')).state, 'folded', '보관되지 않았어요');
    await t.press('#toast ' + does('undo'));
    await t.sees(rowOf(t, '화분 물 주기'));
    await t.same(async () => (await memoOf(t, '화분')).state, 'kept', '되돌려지지 않았어요');
  });
  await t.check('보관한 것 펼치고 접기: 다시 담기를 누르면 담아 둠으로 돌아옴', async () => {
    await openMemo(t, '화분 물 주기');
    await more(t, '보관');
    await t.gone(rowOf(t, '화분 물 주기'));
    await t.press(does('me-old'));
    await t.sees(rowOf(t, '화분 물 주기'));
    await t.press(does('me-old'));
    await t.gone(rowOf(t, '화분 물 주기'));
    await t.press(does('me-old'));
    await t.press(rowOf(t, '화분 물 주기'));
    await t.press(does('me-act', { k: 'unfold' }));
    await t.same(async () => (await memoOf(t, '화분')).state, 'kept', '다시 담기지 않았어요');
    await t.gone(does('me-old'));
  });
  await t.check('지우기: 바로 사라지고, 되돌리기를 누르면 그대로 돌아옴', async () => {
    await openMemo(t, '화분 물 주기');
    await more(t, '지우기');
    await t.sees(/지웠어요/);
    await t.gone(rowOf(t, '화분 물 주기'));
    await t.until(async () => !(await memoOf(t, '화분')), '지워지지 않았어요');
    await t.press('#toast ' + does('undo'));
    await t.sees(rowOf(t, '화분 물 주기'));
    await t.sees(t.page.locator('#library h1', { hasText: '화분 물 주기' }));
    await t.until(async () => (await memoOf(t, '화분'))?.line === '화분 한 줄 생각', 'plop 의 생각까지 돌아오지 않았어요');
  });
}

async function handing(t) {
  await t.check('내일 알려 주기: 내일 알림이 붙고, 바꾸면 그날로 옮겨지고, 취소하면 떨어짐', async () => {
    await jot(t, '커튼 빨기');
    await openMemo(t, '커튼 빨기');
    await t.press(does('me-act', { k: 'remind' }));
    await t.sees(rowOf(t, '커튼 빨기').getByText('내일 알림'));
    await t.until(async () => (await memoOf(t, '커튼')).remind?.sched, '알림이 걸리지 않았어요');
    const sched = async () => (await memoOf(t, '커튼')).remind?.sched;   // 옮기는 사이에 읽으면 잠깐 비어 있다
    const move = async (to, says) => {
      const was = await sched();
      await t.press(does('me-act', { k: 'when' }));
      await t.press(t.page.locator('#layer').getByText(to, { exact: true }));
      await t.until(async () => ![was, undefined].includes(await sched()), '알림이 옮겨지지 않았어요');
      await t.sees(rowOf(t, '커튼 빨기').getByText(says));
    };
    await move('다음 주 월요일', /일 알림/);
    if (await t.page.evaluate(() => new Date().getHours()) < 19) await move('오늘 저녁', '오늘 알림');   // 저녁이 지나면 나오지 않는다
    await move('내일 아침', '내일 알림');
    await t.press(does('me-act', { k: 'when' }));
    await t.press('#layer ' + does('me-act', { k: 'unremind' }));
    await t.gone(rowOf(t, '커튼 빨기').getByText('내일 알림'));
    await t.until(async () => !(await memoOf(t, '커튼')).remind, '알림이 거둬지지 않았어요');
    await t.sees(does('me-act', { k: 'remind' }));
  });
  await t.check('plop 이 지은 단추로 맡기기: 일이 되고 적용함으로 옮겨 감', async () => {
    await jot(t, '책장 정리');
    await openMemo(t, '책장 정리');
    t.acts([{ when: '책장 자료', plan: { title: '책장 자료 모으기' }, do: [{ wait: 8 }, { end: '요약: 책장 자료를 모았어요.\n파일: 없음' }] }, ...SCRIPT]);
    const applied = words => t.page.locator('#library .line', { hasText: '적용함' }).getByText(words);
    await t.press(does('me-act', { k: 'apply' }));
    await t.sees(/맡겼어요/);
    await t.sees(applied('하는 중'), 15);
    await t.until(async () => (await memoOf(t, '책장')).applied?.state === 'done', '맡긴 일이 끝나지 않아요', 40);
    await t.sees(applied('끝남'), 15);   // 보고만 있어도 바뀌어야 한다
  });
  await t.check('스레드 열기: 메모로 맡긴 일의 스레드가 열림', async () => {
    await openMemo(t, '책장 정리');
    const { thread_id } = await memoOf(t, '책장');
    await t.press('#library ' + does('thread', { id: thread_id }));
    await t.sees('#log');
    await t.sees(/책장 자료 모으기/);
  });
  await t.check('적용 되돌리기: 담아 둠으로 돌아옴', async () => {
    await openMemo(t, '책장 정리');
    await more(t, '적용 되돌리기');
    await t.same(async () => (await memoOf(t, '책장')).state, 'kept', '되돌려지지 않았어요');
    await t.sees(does('me-act', { k: 'apply' }));
  });
}
