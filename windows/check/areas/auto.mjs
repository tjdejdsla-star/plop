// 자동화의 예약: 새로 만들기, 켜고 끄기, 언제, 하는 일, 지금 하기, 말로 고치기, 지우기.
import { does } from '../hand.mjs';

export const title = '자동화';

const rowOf = (t, words) => t.page.locator('#tool-list ' + does('manage-auto'), { hasText: words });
const heading = (t, words) => t.page.locator('#library h1', { hasText: words });
const all = async t => (await t.get('/schedule')).schedule;
const one = async (t, words) => (await all(t)).find(s => `${s.title} ${s.text}`.includes(words));
const flipOf = (t, words) => t.page.locator('#tool-list .item-row', { hasText: words }).locator(does('flip'));

async function toAuto(t) {
  if (await t.count('#layer .sheet')) await t.keys('Escape');   // 앞 점검이 열어 두고 멈춘 창
  await t.press('#rail ' + does('auto'));
}

/// 하는 동안 새로 생긴 예약 하나를 돌려준다.
async function born(t, how) {
  const had = new Set((await all(t)).map(s => s.id));
  await how();
  return t.until(async () => (await all(t)).find(s => !had.has(s.id)), '예약이 생기지 않았어요');
}

/// 새 자동화 화면을 연다.
async function toNew(t) {
  await toAuto(t);
  await t.press('#tool-head ' + does('new-auto'));
  await t.sees(heading(t, '새 자동화'));
}

/// 말 한 줄로 예약을 만든다.
const make = (t, words) => born(t, async () => {
  await toNew(t);
  await t.write('#auto-new', words);
  await t.press(does('au-make'));
});

/// 간단히 보기와 자세히 보기. 고르는 단추는 설정에 있다(settings 의 점검이 누른다).
async function seen(t, view) {
  await t.page.evaluate(v => localStorage.setItem('plopView', v), view);
  await t.reload();
}

async function openAuto(t, words) {
  await toAuto(t);
  await t.press(rowOf(t, words));
  await t.sees(heading(t, words));
}

export async function run(t) {
  await t.start();
  await making(t);
  await switching(t);
  await timing(t);
  await working(t);
  await saying(t);
  await removing(t);
}

async function making(t) {
  const idea = (name, say) => t.check(`예시 "${name}": 누르면 칸이 채워지고 만들기를 누르면 그때로 예약됨`, async () => {
    const made = await born(t, async () => {
      await toNew(t);
      await t.press(t.page.locator(does('au-idea'), { hasText: name }));
      await t.until(async () => (await t.page.inputValue('#auto-new')).length > 5, '칸이 채워지지 않아요');
      await t.press(does('au-make'));
    });
    if (!say.test(made.say)) throw Error('때를 다르게 읽었어요: ' + made.say);
    await t.sees(t.page.locator('#library .line', { hasText: '언제' }).getByText(say));
  });
  await t.check('새 자동화: 빈 칸에서는 만들기가 눌리지 않고 Enter 를 쳐도 아무 일도 없음', async () => {
    await toNew(t);
    const pressed = () => t.page.locator(does('au-make')).evaluate(b => getComputedStyle(b).pointerEvents);
    if (await pressed() !== 'none') throw Error('빈 칸인데 만들기가 눌려요');
    const before = (await all(t)).length;
    await t.press('#auto-new');
    await t.keys('Enter');
    await t.sees(heading(t, '새 자동화'));
    if ((await all(t)).length !== before) throw Error('빈 예약이 생겼어요');
    await t.write('#auto-new', '글');
    if (await pressed() === 'none') throw Error('글을 적었는데 만들기가 눌리지 않아요');
    await t.keys('Backspace');
  });
  await idea('아침 브리핑', /^매일 오전 8시/);
  await idea('메일 요약', /^평일 오후 5시/);
  await idea('주간 돌아보기', /^매주 일요일 오후 8시/);
  await idea('구독 점검', /^매달 1일 오전 9시/);
  await seen(t, 'expert');   // 이 둘은 간단히 보기에서는 숨는다
  await idea('실패한 테스트 확인하기', /^평일 오전 9시/);
  await idea('변경 기록', /^매주 금요일 오후 5시/);
  await seen(t, 'simple');
  await t.check('말 한 줄로 만들기: 적은 때와 하는 일로 예약됨', async () => {
    const s = await make(t, '매일 아침 7시 30분에 부산 날씨 알려 줘');
    if (!/매일 오전 7시 30분/.test(s.say)) throw Error('때를 다르게 읽었어요: ' + s.say);
    await t.sees(heading(t, '부산 날씨'));
    await t.sees(rowOf(t, '부산 날씨').getByText('매일 오전 7시 30분'));
  });
  await t.check('때가 없는 말로 만들기: 홈에서 맡긴 것처럼 일이 됨', async () => {
    const before = (await t.threads()).length;
    await toNew(t);
    await t.write('#auto-new', '우리 집 전기 요금 줄이는 법 정리해 줘');
    await t.press(does('au-make'));
    await t.until(async () => (await t.threads()).length > before, '맡겨지지 않았어요', 20);
    await t.sees('#entry');
  }, { fine: /400 POST \/schedule/ });
}

async function switching(t) {
  await t.check('끄고 켜기: 아이폰 안내가 뜰 차례여도 방금 누른 것의 대답을 덮지 않음', async () => {
    await openAuto(t, '부산 날씨');
    for (const [now, said] of [['false', '껐어요'], ['true', '켰어요']]) {
      await t.page.evaluate(() => localStorage.removeItem('plopFrPhoneSaid'));   // 안내는 처음 한 번만 뜬다. 다시 뜰 차례로 되돌린다
      await t.press(flipOf(t, '부산 날씨'));
      await t.same(() => t.attr(flipOf(t, '부산 날씨'), 'aria-checked'), now, '스위치가 바뀌지 않아요');
      await t.sees(`#toast >> text=${said}`, 2);
      await t.never(async () => !(await t.count(`#toast >> text=${said}`)), '대답이 곧바로 덮였어요', 1.5);
    }
  });
  await t.check('끄고 켜기: 스위치대로 멈추고 다시 읽어도 그대로, 다시 켜짐', async () => {
    await openAuto(t, '부산 날씨');
    const look = () => t.attr(flipOf(t, '부산 날씨'), 'aria-checked');
    await t.press(flipOf(t, '부산 날씨'));
    await t.same(look, 'false', '스위치가 꺼지지 않아요');
    await t.sees(/껐어요/);
    await t.same(async () => (await one(t, '부산 날씨')).status, 'paused', '예약이 멈추지 않았어요');
    await t.sees('#library >> text=꺼 둠');
    await t.reload();
    await openAuto(t, '부산 날씨');
    await t.same(look, 'false', '다시 읽으니 켜져 있어요');
    await t.press(flipOf(t, '부산 날씨'));
    await t.same(look, 'true', '스위치가 켜지지 않아요');
    await t.same(async () => (await one(t, '부산 날씨')).status, 'on', '예약이 다시 켜지지 않았어요');
    await t.gone('#library >> text=꺼 둠');
  });
}

/// 언제 창에서 되풀이를 고르고, 더 고른 뒤 저장한다. 저장된 말이 say 인지 본다.
async function when(t, k, more, say, words = '부산 날씨') {
  await openAuto(t, words);
  await t.press(does('au-when'));
  await t.press(does('au-w', { f: 'k', k }));
  await more?.();
  await t.press(does('au-when-save'));
  await t.sees(/바꿨어요/);
  await t.gone('#layer .sheet');
  await t.same(async () => (await one(t, words)).say, say, '고른 때로 바뀌지 않았어요');
  await t.sees(rowOf(t, words).getByText(say, { exact: true }));
}

async function timing(t) {
  const choose = (id, v) => t.page.locator(id).selectOption(v);
  const half = k => t.press(does('au-w', { f: 'half', k }));
  const day = n => t.press(does('au-w', { f: 'days', n }));
  await t.check('언제: 취소를 누르면 그대로', async () => {
    const before = (await one(t, '부산 날씨')).say;
    await openAuto(t, '부산 날씨');
    await t.press(does('au-when'));
    await t.press(does('au-w', { f: 'k', k: 'month' }));
    await t.press('#layer ' + does('dismiss'));
    await t.gone('#layer .sheet');
    await t.same(async () => (await one(t, '부산 날씨')).say, before, '취소했는데 바뀌었어요');
  });
  await t.check('언제: 평일과 오후 시각을 골라 저장', () => when(t, 'week', async () => {
    await half('pm');
    await choose('#w-h', '6');
    await choose('#w-m', '15');
  }, '평일 오후 6시 15분'));
  await t.check('언제: 요일을 여럿 골라 저장(마지막 하나는 빠지지 않음)', () => when(t, 'days', async () => {
    for (const n of [0, 1, 2, 3, 4]) await day(n);   // 평일 다섯을 하나씩 뗀다. 끝의 하나는 남는다
    await t.same(() => t.count(does('au-w', { f: 'days' }) + '[aria-pressed=true]'), 1, '요일이 하나도 없어요');
    await day(0);
    await day(2);
  }, '매주 월·수·금요일 오후 6시 15분'));
  await t.check('언제: 매달 며칠을 골라 저장', () => when(t, 'month', () => choose('#w-day', '25'), '매달 25일 오후 6시 15분'));
  await t.check('언제: 몇 시간마다를 골라 저장', () => when(t, 'every', () => choose('#w-gap', '6'), '6시간마다'));
  await t.check('언제: 매일과 오전을 골라 저장', () => when(t, 'day', async () => {
    await half('am');
    await choose('#w-h', '9');
    await choose('#w-m', '0');
  }, '매일 오전 9시'));
  await t.check('언제: 한 번, 날짜를 골라 저장', async () => {
    const near = new Date((await one(t, '부산 날씨')).next.slice(0, 10) + 'T00:00Z');   // 몸통이 보는 날짜에서 센다
    const at = new Date(+near + 9 * 864e5), date = at.toISOString().slice(0, 10), day = '일월화수목금토'[at.getUTCDay()];
    const year = at.getUTCFullYear() > near.getUTCFullYear() ? at.getUTCFullYear() + '년 ' : '';
    await when(t, 'once', () => t.page.locator('#w-date').fill(date), `${year}${at.getUTCMonth() + 1}월 ${at.getUTCDate()}일 ${day}요일 오전 9시`);
    await t.same(async () => (await one(t, '부산 날씨')).next.slice(0, 16), date + 'T09:00', '다음 차례가 그날이 아니에요');
  });
  await t.check('언제: 이미 지난 때를 고르면 알려 주고 창이 남음', async () => {
    await openAuto(t, '부산 날씨');
    await t.press(does('au-when'));
    await t.press(does('au-w', { f: 'k', k: 'once' }));
    await t.page.locator('#w-date').fill('2024-01-01');
    await t.press(does('au-when-save'));
    await t.sees(/이미 지난 때예요/);
    await t.sees('#layer .sheet');
    await t.keys('Escape');
    await t.gone('#layer .sheet');
  }, { fine: /400 POST \/schedule/ });
}

async function working(t) {
  await t.check('하는 일 고치기: 취소하면 그대로, 저장하면 바뀜', async () => {
    await openAuto(t, '부산 날씨');
    await t.press(does('au-text'));
    await t.write('#auto-text', '지우다 만 글');
    await t.press(does('au-text-no'));
    await t.sees('#library >> text=부산 날씨 알려 줘');
    await t.press(does('au-text'));
    await t.write('#auto-text', '부산 날씨와 미세먼지 알려 줘');
    await t.press(does('au-text-yes'));
    await t.sees(/저장했어요/);
    await t.same(async () => (await one(t, '부산')).text, '부산 날씨와 미세먼지 알려 줘', '하는 일이 바뀌지 않았어요');
    await t.sees(heading(t, '미세먼지'));
  });
  await t.check('지금 하기: 바로 한 번 하고 지난 기록에 남음', async () => {
    t.acts([{ when: '미세먼지', plan: { title: '부산 날씨 보기' }, do: [{ end: '요약: 오늘 부산은 맑아요.\n파일: 없음' }] }]);
    await when(t, 'day', null, '매일 오전 9시', '미세먼지');
    const before = (await t.threads()).length;
    await openAuto(t, '미세먼지');
    await t.press(does('au-run'));
    await t.sees(/지금 할게요/);
    await t.until(async () => (await t.threads()).length > before, '스레드가 생기지 않았어요', 20);
    await t.sees('#library ' + does('au-open'), 15);
  });
  await t.check('한 번짜리를 지금 하기: 하고 나면 목록에서 빠지고, 지웠다고 하지 않음', async () => {
    const s = await make(t, '내일 오전 9시에 화분에 물 주는 순서 써 줘');
    await openAuto(t, '화분');
    await t.press(does('au-run'));
    await t.sees(/지금 할게요/);
    await t.gone(rowOf(t, '화분'));
    await t.sees(/끝났거나 지운 자동화예요/);
    await t.until(async () => (await t.get(`/schedule/${s.id}/runs`)).runs[0]?.jobs.length, '맡긴 일이 없어요', 20);
  });
  await t.check('지난 기록 열기: 그때 한 일의 스레드가 열림', async () => {
    await openAuto(t, '미세먼지');
    await t.press('#library ' + does('au-open'));
    await t.sees('#log');
    await t.sees(/오늘 부산은 맑아요/, 20);
  });
}

async function saying(t) {
  const ask = async words => { await t.write('#auto-ask', words); await t.press(does('au-ask')); };
  await t.check('말로 고치기: "저녁 7시 반으로 바꿔 줘" 하면 시각만 바뀜', async () => {
    await openAuto(t, '미세먼지');
    await ask('저녁 7시 반으로 바꿔 줘');
    await t.same(async () => (await one(t, '미세먼지')).say, '매일 오후 7시 30분', '시각이 바뀌지 않았어요');
    await t.sees(rowOf(t, '미세먼지').getByText('매일 오후 7시 30분'));
    await t.same(() => t.page.inputValue('#auto-ask'), '', '보낸 뒤에도 글이 남아 있어요');
  });
}

async function removing(t) {
  await t.check('지우기: 목록에서 빠지고, 되돌리기를 누르면 그대로 돌아옴', async () => {
    const before = await one(t, '미세먼지');
    await openAuto(t, '미세먼지');
    await t.press(does('au-more'));
    await t.press(does('au-delete'));
    await t.sees(/지웠어요/);
    await t.gone(rowOf(t, '미세먼지'));
    await t.until(async () => !(await one(t, '미세먼지')), '지워지지 않았어요');
    await t.press('#toast ' + does('undo'));
    await t.sees(rowOf(t, '미세먼지'));
    await t.sees(heading(t, '미세먼지'));
    await t.same(async () => (await one(t, '미세먼지'))?.say, before.say, '때가 달라졌어요');
  });
  await t.check('꺼 둔 것 지우고 되돌리기: 꺼진 채로 돌아옴', async () => {
    await openAuto(t, '미세먼지');
    await t.press(flipOf(t, '미세먼지'));
    await t.same(async () => (await one(t, '미세먼지')).status, 'paused', '꺼지지 않았어요');
    await t.press(does('au-more'));
    await t.press(does('au-delete'));
    await t.gone(rowOf(t, '미세먼지'));
    await t.press('#toast ' + does('undo'));
    await t.sees(rowOf(t, '미세먼지'));
    await t.same(async () => (await one(t, '미세먼지'))?.status, 'paused', '켜진 채로 돌아왔어요');
    await t.same(() => t.attr(flipOf(t, '미세먼지'), 'aria-checked'), 'false', '스위치가 켜져 있어요');
  });
}
