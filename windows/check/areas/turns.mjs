// 자세한 화면의 대화 속 단추: 하는 중인 일 열기, 위에 붙는 단계 줄, 허용한 것, 과정과 작업 기록.
import { does } from '../hand.mjs';
import { ended, need, YES } from './asks.mjs';

export const title = '작업실: 대화 속의 과정';
const NAME = '표 정리하기', PLAN = ['자료 읽기', '표 만들기', '확인하기'];
const WHY = '표를 가지런히 하는 프로그램 돌리기';
/// 하는 중인 일의 상자가 화면 밖으로 밀려날 만큼 긴 부탁.
const LONG = '표 정리해 줘. ' + PLAN.map(p => `${p}: ` + '빠진 줄이 없는지 하나씩 살펴보고, 같은 것이 두 번 적혔으면 하나만 남겨 줘. '.repeat(4)).join('\n\n');
const LIVE = '.th-flow.live', STEPS = '.th-sl-btn';

export async function run(t) {
  await t.start();
  t.acts([{
    when: /표 정리/, plan: { title: NAME, plan: PLAN },
    do: [{ say: '[단계 1]\n자료를 읽고 있어요.' }, { ask: 'python 정리.py', why: WHY }, { say: '[단계 2]\n표를 만들고 있어요.' }, { wait: 40 }, { end: `요약: ${YES}.\n파일: 없음` }],
  }]);
  const row = await t.give(LONG, { want: 'me' });
  await t.press(`#tree .leaf:has-text("${NAME}"), #side-body ${does('decision-details')}`);
  await t.page.waitForTimeout(1600);   // 1.5초가 안 되어 나온 답은 저절로 허용된 것으로 보고 대화에 적지 않는다
  await t.press(need('허용'));
  await running(t);
  await ended(t, row.id, YES);
  await finished(t);
  await stopping(t);
}

/// 그 스레드의 … 메뉴에서 자세히 보기로 들어간다.
async function detail(t, id) {
  if (await t.count('#aux-bar ' + does('aux-close'))) await t.press('#aux-bar ' + does('aux-close'));
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press(id ? '#tree ' + does('thread', { id }) : `#tree .leaf:has-text("${NAME}")`);
  await t.press('#chat ' + does('options'));
  await t.press(t.page.locator('.sb-menu.on [role=menuitem]').filter({ hasText: '자세히 보기' }));
  await t.sees(`#aux-bar >> text=${NAME}`);
}

async function running(t) {
  const job = '#shB >> text=표 만들기';
  await t.check('하는 중인 일의 상자: 누르면 단계마다 어디까지 했는지 열리고, 닫으면 대화로 돌아옴', async () => {
    await detail(t);
    await t.press(LIVE);
    await t.sees(job);
    const step = '#shB .sh-st.tog:has-text("표 만들기")', shown = () => t.count('#shB .sh-st-det >> text=표를 만들고 있어요');
    for (const want of [await shown() ? 0 : 1, await shown() ? 1 : 0]) {
      await t.press(step + ' .sh-st-chev');
      await t.until(async () => Math.min(1, await shown()) === want, want ? '단계가 펼쳐지지 않아요' : '단계가 접히지 않아요');
    }
    await t.press(t.page.locator('#sheet').getByRole('button', { name: '닫기', exact: true }));
    await t.gone('#shB');
    await t.sees(LIVE);
  });
  await t.check('위에 붙는 단계 줄: 위로 올리면 나오고, 누르면 단계가 펼쳐지고, 단계를 누르면 그 일이 열림', async () => {
    await t.size(1180, 480);
    await detail(t);
    await t.find('#mn textarea').hover();
    await t.page.mouse.move(700, 250);
    await t.page.mouse.wheel(0, -4000);
    await t.press(STEPS);
    await t.press('.th-sl-row >> text=표 만들기');
    await t.sees(job);
    await t.keys('Escape');
    await t.gone('#shB');
    await t.press(STEPS);
    await t.gone('.th-sl-row');
    await t.size(1180, 780);
  });
}

async function finished(t) {
  await t.check('해도 된다고 했어요: 누르면 무엇을 허용했는지 펼쳐지고, 다시 누르면 접힘', async () => {
    await detail(t);
    const line = '.th-allow-hd', said = '.th-allow-ls div';
    await t.press(line);
    await t.until(async () => (await t.text(said)).includes(WHY), '무엇을 허용했는지 보이지 않아요');
    await t.press(line);
    await t.gone(said);
  });
  await t.check('과정 보기: 단계마다 한 일이 펼쳐지고, 다시 누르면 접힘', async () => {
    await detail(t);
    const fold = '.th-proc-tg', open = () => t.attr(fold, 'aria-expanded'), was = await open();
    await t.press(fold);
    await t.until(async () => await open() !== was, '펼쳐지거나 접히지 않아요');
    await t.press(fold);
    await t.same(open, was, '되돌아오지 않아요');
  });
}

async function stopping(t) {
  await t.check('일을 연 창의 그만두기: 한 번 더 누르라고 묻고, 다시 누르면 정말로 멈춤', async () => {
    const row = await t.give('표 정리 하나 더 해 줘', { want: 'run' });
    await detail(t, row.id);
    await t.press(LIVE);
    await t.press('#shF >> text=그만두기');
    await t.phase(row.id, 'run');
    await t.press('#shF >> text=한 번 더 누르면 그만둬요');
    await t.gone('#shB');
    await t.until(async () => (await t.threads()).find(l => l.id === row.id)?.phase !== 'run', '멈추지 않아요');
  });
  await t.check('그만둔 일의 상자: 대화에 그만뒀다고 남고, 누르면 그 일이 열림', async () => {
    await t.press('.th-job >> text=그만뒀어요');
    await t.sees('#shB >> text=그만뒀어요');
    await t.sees(`#sheet >> text=${NAME}`);
    await t.gone('#sheet >> text=끝남');
    await t.keys('Escape');
    await t.gone('#shB');
  });
  await t.check('일의 창을 열어 둔 채 다른 곳에서 그만두면: 창의 말도 그만둠으로 바뀜', async () => {
    const row = await t.give('표 정리 한 번만 더 해 줘', { want: 'run' });
    await detail(t, row.id);
    await t.press(LIVE);
    await t.sees('#shF >> text=그만두기');
    const [job] = (await t.state()).jobs.filter(j => j.status === 'running');
    await t.post(`/jobs/${job.id}/cancel`, {});
    await t.sees('#sheet >> text=그만둠', 20);
    await t.sees(`#sheet >> text=${NAME}`);
  });
  await t.check('그 창에서 말 걸기: 내 말이 남고 plop 이 답함', async () => {
    await t.write('#shF textarea', '왜 그만뒀는지 알려 줘');
    await t.press('#shF .send');
    await t.sees('.sh-c-me >> text=왜 그만뒀는지 알려 줘');
    await t.until(async () => (await t.text('.sh-c-plop')).trim().length > 2 && !await t.count('.sh-c-wait'), '답이 나오지 않아요', 20);
    await t.keys('Escape');
    await t.gone('#shF');
    await t.press('#aux-bar ' + does('aux-close'));
  });
  await t.check('그만둔 일의 검토 창: 취소됨이라고 하고, 세부 내용과 결과 화면에 일의 제목이 보임', async () => {
    await t.page.locator('#messages ' + does('look')).nth(-2).click();
    await t.sees('#output >> text=취소됨');
    await t.press('#output ' + does('details'));
    await t.press('.sheet >> text=결과와 다음 작업 보기');
    await t.same(() => t.text('h2.dt').catch(() => ''), NAME, '결과 화면에 일의 제목이 없어요');
    await t.sees('text=그만뒀어요');
  });
}
