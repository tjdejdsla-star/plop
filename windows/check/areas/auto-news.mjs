// 새 메일과 곧 있을 일정을 지켜보다 묻기. Claude 에 연결한 Gmail 과 캘린더를 보는 것은 흉내 AI 가 답한다(acted.py).
import { does } from '../hand.mjs';
import { answer, HOME } from './asks.mjs';
import { flip, open, source } from './auto-watch.mjs';

export const title = '새 메일과 다가오는 일정';
const LINKED = { mcp: ['claude.ai Gmail', 'claude.ai Google Calendar'] };
const LETTERS = '받은편지함에서', EVENTS = '안에 시작하는 일정';
const DRAFT = { when: '메일 초안함에', do: [{ end: '요약: 답장 초안을 썼어요.\n파일: 없음' }] };
const letter = (id, from, subject) => ({ id, from, addr: `${id}@example.com`, subject, gist: '답을 바라요' });

export async function run(t) {
  const often = { every: 20 };
  await t.start({ env: { PLOP_SIGNALS: '1' }, config: { notify: { quiet: '' }, signals: { mail: often, calendar: often } } });
  await letters(t);
  await events(t);
}

/// 켜고, 처음 볼 때까지 기다린다.
async function turnOn(t, id, name) {
  await open(t, name);
  await t.press(flip(t, name));
  await t.same(() => t.attr(flip(t, name), 'aria-checked'), 'true', '스위치가 켜지지 않아요');
  await t.until(async () => (await source(t, id)).last, '보러 가지 않아요', 40);
  const { error } = await source(t, id);
  if (error) throw Error(`보지 못했어요: ${error}`);
}
/// 그 물음이 내 차례에 뜬다.
async function asked(t, words) {
  await t.until(async () => (await t.threads()).some(l => l.phase === 'me' && l.sub.includes(words)), `묻지 않아요: ${words}`, 60);
  await t.press('#rail ' + does('home'));
  await t.sees(t.page.locator(HOME, { hasText: words }));
}

async function letters(t) {
  const name = '새 메일이 오면';
  await t.check(`${name}: Gmail 을 연결하면 켜지고, 켠 뒤에 온 것만 답장 초안을 쓸지 물음`, async () => {
    const box = [letter('old', '김선생', '지난주 회의')];
    const acts = () => t.acts([DRAFT, LINKED, { when: LETTERS, talk: JSON.stringify(box) }, { when: EVENTS, talk: '[]' }]);
    acts();
    await t.post('/connectors', { refresh: true });
    await t.until(async () => (await t.get('/connectors')).items.filter(i => ['mail', 'calendar'].includes(i.kind)).every(i => i.state === 'on'), 'Gmail 과 캘린더의 연결을 알아보지 못해요', 20);
    await turnOn(t, 'mail', name);
    await t.until(() => t.told().some(l => l.text.includes(LETTERS)), '메일을 읽어 달라고 하지 않아요', 20);
    await t.page.waitForTimeout(2000);   // 처음 볼 때 와 있던 것은 알리지 않으니, 그 답을 다 받은 뒤에 새 메일이 오게 한다
    box.push(letter('new', '박선생', '현장학습 날짜'));
    acts();
    await asked(t, "박선생 님에게서 '현장학습 날짜' 메일이 왔어요");
    if ((await t.threads()).some(l => l.sub.includes('지난주 회의'))) throw Error('켜기 앞에 온 메일까지 물었어요');
  }, { seconds: 150 });
  await t.check('항상 맡기기: 보낸 이를 믿는 곳에 넣고, 이번 것도 맡겨 끝까지 함. 새 메일을 끄면 더 묻지 않음', async () => {
    await t.press(`${HOME} ${answer('항상 맡기기')}`);
    await t.gone(HOME + ':not(.tc-held)');
    await t.heard('현장학습 날짜');
    await t.until(async () => (await t.threads()).some(l => l.sub.includes('답장 초안을 썼어요')), '맡긴 일이 끝나지 않아요', 30);
    if (!(await t.get('/signals')).allow.mail.includes('new@example.com')) throw Error('보낸 이가 믿는 곳에 없어요');
    await open(t, name);
    await t.press(flip(t, name));
    await t.same(async () => (await source(t, 'mail')).on, false, '꺼지지 않아요');
  }, { seconds: 150 });
}

async function events(t) {
  const name = '일정이 다가오면';
  await t.check(`${name}: 캘린더를 연결하면 켜지고, 곧 있을 일정을 준비할지 한 번만 물음. 넘어가기를 누르면 맡기지 않고 걷힘`, async () => {
    t.acts([LINKED, { when: EVENTS, talk: JSON.stringify([{ id: 'e1', title: '학부모 상담', start: '15:00', where: '상담실', organizer: 'me' }]) }]);
    await turnOn(t, 'calendar', name);
    await asked(t, '15:00 학부모 상담 일정이 곧 있어요');
    const first = (await source(t, 'calendar')).last;
    await t.until(async () => (await source(t, 'calendar')).last > first, '다시 보러 가지 않아요', 60);
    const times = (await t.threads()).filter(l => /학부모 상담/.test(l.sub)).length;
    if (times !== 1) throw Error(`같은 일정을 ${times}번 물었어요`);
    await t.press(`${HOME} ${answer('넘어가기')}`);
    await t.gone(HOME + ':not(.tc-held)');
    await open(t, name);
    await t.press(flip(t, name));
    await t.same(async () => (await source(t, 'calendar')).on, false, '꺼지지 않아요');
  }, { seconds: 150 });
}
