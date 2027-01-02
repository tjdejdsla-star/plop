// 좁은 창의 대화 속 단추: 하는 중인 일의 카드와 창, 결과 카드의 과정과 작업 기록, 일 그만두기.
import { openTalk, SMALL } from '../narrow.mjs';
import { answer, ended, YES } from './asks.mjs';

export const title = '좁은 창: 대화 속의 과정';
export const size = SMALL;
const NAME = '표 정리하기', PLAN = ['자료 읽기', '표 만들기', '확인하기'];
const WHY = '표를 가지런히 하는 프로그램 돌리기';
const STEP = '.thread-line .rc-step', FOLD = STEP + ' [data-rc=fold]', JOB = STEP + ' [data-rc=job]';

export async function run(t) {
  await t.start();
  t.acts([{
    when: /표 정리/, plan: { title: NAME, plan: PLAN },
    do: [{ say: '[단계 1]\n자료를 읽고 있어요.' }, { ask: 'python 정리.py', why: WHY }, { say: '[단계 2]\n표를 만들고 있어요.' }, { wait: 40 }, { end: `요약: ${YES}.\n파일: 없음` }],
  }]);
  const row = await t.give('표 정리해 줘', { want: 'me' });
  await openTalk(t, NAME);
  await t.press('#mn ' + answer('허용'));
  await running(t);
  await ended(t, row.id, YES);
  await finished(t);
  await stopping(t);
}

/// 하는 중인 일의 카드에서 그 일의 창을 연다. 누를 단추가 따로 있는 카드는 자세히 보기가 접혀 있다.
async function openJob(t, id) {
  await openTalk(t, NAME, id);
  if (!await t.count(STEP)) await t.press('.thread-line .line-main');
  await t.sees(STEP);
  if (await t.count(FOLD) && await t.attr(FOLD, 'aria-expanded') !== 'true') await t.press(FOLD);
  await t.press(JOB);
  await t.sees('#shB >> text=표 만들기');
}

async function running(t) {
  await t.check('진행 한 줄을 누르면 단계가 펼쳐지고, 접었다 다시 펴도 지금 단계가 보임', async () => {
    await openTalk(t, NAME);
    await t.press('.thread-line .line-main');
    await t.sees(FOLD + ' >> text=3단계 중 2단계');
    await t.same(() => t.attr(FOLD, 'aria-expanded'), 'true', '하는 중인데 과정이 접혀 있어요');
    for (const name of PLAN) await t.sees(`${STEP} li >> text=${name}`);
    await t.press(FOLD);
    await t.same(() => t.attr(FOLD, 'aria-expanded'), 'false', '직접 접을 수 없어요');
    await t.press(FOLD);
    for (const name of PLAN) await t.sees(`${STEP} li >> text=${name}`);
    await t.same(() => t.text(STEP + ' li[aria-current=step] b'), '표 만들기', '지금 하는 단계가 달라요');
    await t.same(() => t.count(STEP + ' li button.no'), 1, '아직 하지 않은 단계가 흐리지 않아요');
    await t.press(STEP + ' li >> text=자료 읽기');
    await t.sees(STEP + ' li [aria-pressed=true] >> text=자료 읽기');
  });
  await t.check('하는 중인 일의 자세히 보기: 단계마다 어디까지 했는지 창에 나오고, 닫으면 대화로 돌아옴', async () => {
    await openJob(t);
    const step = '#shB .sh-st.tog:has-text("표 만들기")', shown = () => t.count('#shB .sh-st-det >> text=표를 만들고 있어요');
    for (const want of [await shown() ? 0 : 1, await shown() ? 1 : 0]) {
      await t.press(step + ' .sh-st-chev');
      await t.until(async () => Math.min(1, await shown()) === want, want ? '단계가 펼쳐지지 않아요' : '단계가 접히지 않아요');
    }
    await t.press(t.page.locator('#sheet').getByRole('button', { name: '닫기', exact: true }));
    await t.gone('#shB');
    await t.sees(STEP);
  });
}

async function finished(t) {
  await t.check('결과 카드의 과정: 거친 단계가 펼쳐지고, 다시 누르면 접힘', async () => {
    await openTalk(t, NAME);
    const fold = '.wd-th .rc [data-rc=fold]';
    await t.same(() => t.attr(fold, 'aria-expanded'), 'false', '결과가 왔는데 과정이 펼쳐져 있어요');
    await t.press(fold);
    for (const name of ['자료 읽기', '표 만들기']) await t.sees(`.wd-th .rc-fold li >> text=${name}`);
    await t.press(fold);
    await t.gone('.wd-th .rc-fold li');
  });
  await t.check('결과 카드의 과정 › 작업 기록: AI 가 적은 기록이 창에 열리고 닫힘', async () => {
    await openTalk(t, NAME);
    await t.press('.wd-th .rc [data-rc=fold]');
    await t.press(t.page.getByRole('button', { name: '작업 기록', exact: true }));
    const log = t.page.frameLocator('iframe').getByText(`요약: ${YES}`);
    await t.until(async () => await log.count() > 0, '기록이 보이지 않아요');
    await t.press(t.page.getByRole('button', { name: '데스크톱', exact: true }));
    await t.until(async () => await log.count() > 0, '넓게 보니 기록이 보이지 않아요');
    await t.press(t.page.getByRole('button', { name: '닫기', exact: true }));
    await t.gone('iframe');
  });
}

async function stopping(t) {
  await t.check('일을 연 창의 그만두기: 한 번 더 누르라고 묻고, 다시 누르면 정말로 멈춤', async () => {
    const row = await t.give('표 정리 하나 더 해 줘', { want: 'run' });
    await openJob(t, row.id);
    await t.press('#shF >> text=그만두기');
    await t.phase(row.id, 'run');
    await t.press('#shF >> text=한 번 더 누르면 그만둬요');
    await t.gone('#shB');
    await t.until(async () => (await t.threads()).find(l => l.id === row.id)?.phase !== 'run', '멈추지 않아요');
  });
  await t.check('일의 창을 열어 둔 채 다른 곳에서 그만두면: 창의 말도 그만둠으로 바뀜', async () => {
    const row = await t.give('표 정리 한 번만 더 해 줘', { want: 'run' });
    await openJob(t, row.id);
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
  });
}
