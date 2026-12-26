// 좁은 창의 자동화: 예약·지켜보기·내 기능의 세 칸, 켜고 끄기, 열어 보기, + 로 말해서 만들기.
import { act, goTab, PANE, drawer, SMALL } from '../narrow.mjs';

export const title = '좁은 창: 자동화';
export const size = SMALL;
const NAME = '하루 정리';
const row = `${PANE} [data-act=pick][data-v^="auto:sched"]:has-text("${NAME}")`;
const seg = v => `${PANE} ${act('aseg', v)}`;
const SWITCH = `${PANE} ${act('sw')}`;

const SIGNALS = { mail: '새 메일이 오면', calendar: '일정이 다가오면', github: 'GitHub 에 일이 생기면', hook: '다른 앱이 알리면' };

export async function run(t) {
  await t.start();
  await segments(t);
  await memory(t);
  await booking(t);
  await watching(t);
}

async function auto(t) {
  await goTab(t, 'plop');   // 열어 둔 줄에서도 아래 줄은 보여서, 먼저 처음으로 돌아온다
  await drawer(t, true);
  await t.press('.dr ' + act('page', 'auto'));
  await t.sees(`${PANE} .pg.auto`);
}

async function segments(t) {
  await t.check('자동화의 세 칸: 누른 칸이 켜지고 그 안의 것이 나옴', async () => {
    await auto(t);
    for (const [v, words] of [['signal', /지켜보기|서버/], ['addon', /기능/], ['sched', new RegExp(NAME)]]) {
      await t.press(seg(v));
      await t.same(() => t.attr(seg(v), 'aria-selected'), 'true', `${v} 칸이 켜지지 않아요`);
      await t.sees(words);
    }
  });
}

async function memory(t) {
  await t.check('내 기능의 나를 기억하기: 누르면 기억이 나오고, 그 안의 나에 적어 저장하고, 뒤로 두 번이면 돌아옴', async () => {
    const mine = `${PANE} ${act('pick', 'auto:addon:__mem')}`;
    await auto(t);
    await t.press(seg('addon'));
    await t.press(mine);
    await t.press(`${PANE} ${act('memopen', 'me')}`);
    await t.write(`${PANE} .memta`, '커피는 연하게 마셔요');
    await t.press(`${PANE} ${act('memsave')}`);
    await t.until(async () => (await t.get('/memory/me')).text.includes('연하게'), '적은 것이 저장되지 않아요');
    await t.press(`${PANE} ${act('memhome')}`);
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(mine);
  });
}

async function booking(t) {
  const daily = async () => (await t.get('/schedule')).schedule.find(s => (s.title || s.text) === NAME);
  await t.check('예약의 스위치: 끄고 켜면 몸통에도 그렇게 적힘', async () => {
    await auto(t);
    await t.press(seg('sched'));
    const was = await t.attr(SWITCH, 'aria-checked');
    for (const want of [String(was !== 'true'), was]) {
      await t.press(SWITCH);
      await t.same(() => t.attr(SWITCH, 'aria-checked'), want, '스위치가 바뀌지 않아요');
      await t.same(async () => String((await daily())?.status === 'on'), want, '몸통에 적히지 않아요');
    }
  });
  await t.check('예약의 줄: 누르면 언제 무엇을 하는지 나오고, 뒤로 누르면 목록으로 돌아옴', async () => {
    await auto(t);
    await t.press(row);
    await t.sees(`${PANE} >> text=/매일/`);
    await t.press(`${PANE} ${act('back')}`);
    await t.sees(row);
  });
  await t.check('예약의 말로 고치기: "저녁 8시로 바꿔 줘" 라고 보내면 그때로 바뀜', async () => {
    await auto(t);
    await t.press(row);
    await t.write(`${PANE} [data-in^="autofix:"]`, '저녁 8시로 바꿔 줘');
    await t.press(`${PANE} .snd`);
    await t.until(async () => (await daily())?.next.slice(11, 16) === '20:00', '때가 바뀌지 않아요', 20);
    if (!(await daily()).repeat) throw Error('시각만 말했는데 매일 하던 것이 한 번으로 바뀌었어요');
    await t.sees(`${PANE} .bigtm >> text=20:00`);
  });
  await t.check('예약의 말로 고치기: 때가 없는 말은 하는 일에 덧붙고, 하루 정리처럼 덧붙일 수 없는 것은 적은 말을 돌려줌', async () => {
    const news = (await t.post('/schedule', { text: '평일 아침 9시에 뉴스 정리해 줘' })).item.id;
    const text = async () => (await t.get('/schedule')).schedule.find(s => s.id === news).text;
    const tell = async (at, words) => {
      await auto(t);
      await t.press(at);
      await t.write(`${PANE} [data-in^="autofix:"]`, words);
      await t.press(`${PANE} .snd`);
    };
    await t.sees(`${PANE} >> text=/뉴스/`, 15).catch(() => {});
    await tell(`${PANE} ${act('pick', 'auto:sched:' + news)}`, '날씨도 한 줄 넣어 줘');
    await t.until(async () => (await text()).includes('날씨도 한 줄'), '덧붙지 않아요');
    await tell(row, '날씨도 한 줄 넣어 줘');
    await t.sees(/언제로 바꿀지 알아듣지 못했어요/);
    await t.same(() => t.page.inputValue(`${PANE} [data-in^="autofix:"]`), '날씨도 한 줄 넣어 줘', '적은 말이 없어졌어요');
  }, { fine: /400 POST \/schedule/ });
  await t.check('자동화의 +: 첫 화면의 쓰는 칸에 "매일 아침 7시에" 가 적힘', async () => {
    await auto(t);
    await t.press(seg('sched'));
    await t.press(`${PANE} ${act('autoadd')}`);
    await t.same(() => t.page.inputValue('#ta'), '매일 아침 7시에 ', '예약 글이 적히지 않아요');
    await goTab(t, 'memo');
    await drawer(t);
    const drafts = '.dr ' + act('composers');   // 쓰다 만 글이 어디 있는지
    await t.press(drafts);
    await t.press('#composer-dialog >> text=닫기');
    await t.gone('#composer-dialog');
    await t.press(drafts);
    await t.press('#composer-dialog [data-resume=home]');
    await t.same(() => t.page.inputValue('#ta'), '매일 아침 7시에 ', '쓰다 만 글로 가지 않아요');
    await t.write('#ta', '');
    await goTab(t, 'plop');
  });
}

async function watching(t) {
  const on = async id => (await t.get('/signals')).sources.find(s => s.id === id).on;
  for (const [id, name] of Object.entries(SIGNALS)) {
    await t.check(`지켜보기의 ${name}: 줄을 누르면 설명이 나오고, 스위치는 켜지고 연결하지 않은 것은 까닭을 말함`, async () => {
      await auto(t);
      await t.press(seg('signal'));
      await t.press(`${PANE} ${act('pick', 'auto:signal:' + id)}`);
      await t.sees(`${PANE} .au1 >> text=${name}`);
      await t.press(`${PANE} ${act('back')}`);
      const lamp = `${PANE} ${act('sw', id)}`;
      const was = await on(id);
      await t.press(lamp);
      if (id === 'mail' || id === 'calendar') { await t.sees(/연결을 아직 알아보지|아직 연결되지 않았어요/); return t.same(() => on(id), was, '연결하지 않은 것이 켜졌어요'); }
      await t.same(() => on(id), !was, '스위치가 몸통에 닿지 않아요');
      await t.press(lamp);
      await t.same(() => on(id), was, '되돌아가지 않아요');
    }, { fine: /409 POST/ });
  }
  await t.check('지켜보기의 +: 지켜볼 서버를 말로 더하는 화면이 열림', async () => {
    await auto(t);
    await t.press(seg('signal'));
    await t.press(`${PANE} [aria-label="지켜볼 서버 더하기"]`);
    await t.sees(`${PANE} .au1`);
  });
}
