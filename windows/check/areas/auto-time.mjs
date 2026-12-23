// 예약이 제때 도는지: 한 번짜리, 되풀이, 알림, 바뀌었을 때만 하는 것, 꺼 둔 사이 지나간 것.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { does, WIN } from '../hand.mjs';

export const title = '제때 도는 예약';

const all = async t => (await t.get('/schedule')).schedule;
const one = async (t, id) => (await all(t)).find(s => s.id === id);
const runs = async (t, id) => (await t.get(`/schedule/${id}/runs`)).runs;
const book = async (t, words) => (await t.post('/schedule', { text: words })).item;
const threadOf = async (t, name) => (await t.threads()).find(l => l.title.includes(name));

/// 그 예약의 다음 차례를 초만큼 뒤(앞이면 음수)로 옮긴다. 기다릴 수 없는 때를 만드는 데만 쓴다.
function due(t, id, seconds) {
  const db = new DatabaseSync(join(t.plop.data, 'plop.db'));
  db.exec('PRAGMA busy_timeout = 5000');
  db.prepare('UPDATE sched SET next=? WHERE id=?').run(Date.now() / 1000 + seconds, id);
  db.close();
}

const answers = (words, title, end) => ({ when: words, plan: { title }, do: [{ end: `요약: ${end}\n파일: 없음` }] });

export async function run(t) {
  await t.start();
  t.acts([
    answers('제주 날씨', '제주 날씨 보기', '제주는 맑아요.'),
    answers('책상 정리', '책상 정리 순서', '서랍부터 비워요.'),
    answers('받은 것', '받은 것 정리', '새 파일을 정리했어요.'),
    answers('화분 이름', '화분 이름 짓기', '초록이가 좋아요.'),
    answers('자전거', '자전거 점검', '바퀴에 바람을 넣어요.'),
  ]);
  await onTime(t);
  await onChange(t);
  await late(t);
}

async function onTime(t) {
  let once, daily, remind;
  await t.check('1분 뒤 한 번, 매일 그때, 1분 뒤 알림: 그때 저절로 시작해 스레드와 알림이 생김', async () => {
    once = await book(t, '1분 뒤에 제주 날씨 정리해 줘');
    const [h, m] = once.next.slice(11, 16).split(':').map(Number);
    daily = await book(t, `매일 ${h < 12 ? '오전' : '오후'} ${h % 12 || 12}시 ${m}분에 책상 정리 순서 써 줘`);
    remind = await book(t, '1분 뒤에 약 먹으라고 알려 줘');
    if (daily.next !== once.next) throw Error(`매일 예약의 첫 차례가 오늘이 아니에요: ${daily.next}`);
    const before = (await t.threads()).length;
    if (before) throw Error('때가 되기 전에 시작했어요');
    await t.until(() => threadOf(t, '제주 날씨'), '한 번짜리가 시작되지 않아요', 85);
    await t.until(() => threadOf(t, '책상 정리'), '매일 예약이 시작되지 않아요', 20);
    await t.until(async () => (await t.get('/msgs')).msgs.some(m => /^알림: .*약/.test(m.text)), '알림이 오지 않아요', 20);
  }, { seconds: 115 });
  await t.check('돈 뒤: 한 번짜리와 알림은 목록에서 빠지고, 매일은 내일로 넘어감', async () => {
    await t.until(async () => !(await one(t, once.id)) && !(await one(t, remind.id)), '끝난 예약이 남아 있어요');
    const s = await one(t, daily.id);
    if (s.runs !== 1 || s.next.slice(11) !== daily.next.slice(11) || s.next <= daily.next) throw Error(`다음 차례가 틀려요: ${s.next}`);
    await t.press('#rail ' + does('auto'));
    await t.press(t.page.locator('#tool-list ' + does('manage-auto'), { hasText: '책상 정리' }));
    await t.press('#library ' + does('au-open'));
    await t.sees(/서랍부터 비워요/, 20);
  });
}

async function onChange(t) {
  await t.check('폴더가 바뀌면: 처음 한 번 하고, 그대로면 건너뛰고, 파일이 들어오면 다시 함', async () => {
    const home = WIN ? process.env.USERPROFILE : join(t.plop.box, 'home'), folder = join(home, 'plop-check-inbox');
    mkdirSync(folder, { recursive: true });
    const s = await book(t, '매일 오전 9시에 ~/plop-check-inbox 폴더가 바뀌면 받은 것 정리해 줘');
    if (!s.checks?.file) throw Error('바뀌었을 때만 하는 예약으로 읽지 못했어요');
    const turn = async (n, skipped) => {
      due(t, s.id, -1);
      const got = await t.until(async () => { const r = await runs(t, s.id); return r.length === n && r[0]; }, `${n}번째 차례가 돌지 않아요`, 25);
      if (!!got.skipped !== skipped) throw Error(`${n}번째 차례: ${skipped ? '그대로인데 했어요' : '건너뛰었어요'}`);
    };
    await turn(1, false);
    await turn(2, true);
    writeFileSync(join(folder, '새 파일.txt'), '안녕');
    await turn(3, false);
  }, { seconds: 90 });
}

async function late(t) {
  let little, missed, daily, first;
  await t.check('꺼 둔 사이 10분 지난 것: 켜면 늦게라도 시작하고 그렇게 적힘', async () => {
    little = await book(t, '내일 오전 9시에 화분 이름 지어 줘');
    missed = await book(t, '내일 오전 10시에 자전거 점검 순서 써 줘');
    daily = await book(t, '매일 오전 11시에 뉴스 정리해 줘');
    first = (await book(t, '1분 뒤에 물 마시라고 알려 줘')).next;
    await t.restart(() => {
      due(t, little.id, -600);
      due(t, missed.id, -3 * 3600);
      due(t, daily.id, -3 * 3600);
    });
    await t.until(() => threadOf(t, '화분 이름'), '늦은 예약이 시작되지 않아요', 30);
    if (!/^1\d분 늦게 시작/.test((await runs(t, little.id))[0].note)) throw Error('늦게 시작했다고 적지 않았어요');
  }, { seconds: 90 });
  await t.check('꺼 둔 사이 오래 지난 되풀이: 그 차례는 건너뛰고 다음 차례로', async () => {
    const [r] = await t.until(async () => { const l = await runs(t, daily.id); return l.length && l; }, '지나간 차례를 적지 않았어요', 20);
    if (!r.skipped || !/꺼져 있어/.test(r.note)) throw Error('건너뛴 까닭을 적지 않았어요: ' + r.note);
    if ((await one(t, daily.id)).next <= first) throw Error('다음 차례가 지난 때예요');
  });
  await t.check('꺼 둔 사이 오래 지난 한 번짜리: 멋대로 하지 않고 "지금 할까요?"를 묻고, 누르면 함', async () => {
    const asked = async () => (await t.get('/msgs')).msgs.find(m => /자전거.*지금 할까요/.test(m.text));
    await t.until(asked, '묻지 않아요', 20);
    if (await threadOf(t, '자전거')) throw Error('묻지도 않고 시작했어요');
    await t.press('#rail ' + does('home'));
    await t.press(t.page.locator('#side-body ' + does('other', { k: 'msg' }), { hasText: '자전거' }));
    const fold = '#mn [data-act="ib:open"]', open = () => t.attr(fold, 'aria-expanded');
    await t.same(open, 'true', '홈에서 누른 글이 펼쳐진 채로 열리지 않아요');
    for (const [how, want] of [[fold, 'false'], [fold, 'true'], [fold, 'false'], ['#mn [data-act="ib:preview"]', 'true']]) {
      await t.press(how);
      await t.same(open, want, '받은 글이 접히거나 펼쳐지지 않아요');
    }
    await t.write('#mn [data-in^="inbox:"]', '조금 있다가');
    await t.write('#mn [data-in^="inbox:"]', '');
    await t.button('지금 하기', { nth: -1 });   // 왼쪽 목록에도 접힌 채로 같은 단추가 있다
    await t.until(() => threadOf(t, '자전거'), '눌렀는데 시작되지 않아요', 30);
  }, { seconds: 80, fine: /404 GET \/screen\/asks\.json/ });   // Mac 의 허용 창이 떠 있는지 묻는 것. 없는 것이 맞다
}
