// 작업실의 결과 화면: 검토 창의 세부 내용에서 들어가, 이어서 말하기와 AI 바꿔 다시 하기.
import { does } from '../hand.mjs';
import { beside } from '../panel.mjs';

export const title = '작업실: 결과 화면';

const ROOM = '제주 여행', JOB = '제주 2박 3일 여행 일정 짜기';
const text = words => new RegExp(words);
const named = (t, name) => t.page.getByRole('button', { name });

async function open(t, name) {
  if (await t.count('#shB')) await t.keys('Escape');
  if (await t.count('#aux-bar ' + does('aux-close'))) await t.press('#aux-bar ' + does('aux-close'));
  if (!await t.count('#tree')) await t.press('#rail ' + does('main'));
  await t.press(`#tree .leaf:has-text("${name}")`);
}
/// 검토 창의 세부 내용에서 결과 화면까지 들어간다.
async function result(t, says = '아이와 걷기 좋은 곳만 골라') {
  await open(t, JOB);
  await beside(t);
  await t.press('#inspect-footer ' + does('details'));
  await t.press('.sheet >> text=결과와 다음 작업 보기');
  await t.sees(text(says));
}
async function more(t, name) {
  await t.press('[data-card^="page:"] [data-rc=more]');
  await t.press(named(t, name).or(t.page.getByRole('menuitem', { name })));
}
const redo = t => more(t, 'AI 바꿔 다시 하기');

export async function run(t) {
  await t.start();
  t.acts([{ when: /더 천천히/, do: [{ end: '요약: 하루 두 곳으로 줄였어요.\n파일: 없음' }] }]);
  await t.post('/projects', { name: ROOM });
  const { steps: [{ job }] } = await t.give('제주 2박 3일 일정 짜 줘', { room: ROOM });
  await t.page.evaluate(() => localStorage.setItem('plopView', 'expert'));   // 글 결과의 세부 내용은 자세히 보기에만 있고, 첫 인사가 언제 끝났느냐에 따라 간단히로 시작한다
  await t.reload();
  await telling(t);
  await again(t, job);
}

async function telling(t) {
  await t.check('결과 화면 › 이 결과에 이어서 말하기: AI 가 그 말을 받고, 새 결과가 그 스레드에 이어짐', async () => {
    await result(t);
    await t.write('#mn textarea', '더 천천히 다니게 줄여 줘');
    await t.press('#mn [data-act="send"]');
    await t.heard('더 천천히');
    await open(t, JOB);
    await t.sees(text('하루 두 곳으로 줄였어요'), 30);
  });
  await t.check('결과 화면의 더 보기 › 작업 기록: 한 단계로 끝난 일의 기록이 창에 열려 저장되고, 닫으면 결과로 돌아옴', async () => {
    await result(t, '하루 두 곳으로 줄였어요');
    await more(t, '작업 기록');
    const log = t.page.frameLocator('.vw.on iframe').getByText('하루 두 곳으로 줄였어요');
    await t.until(async () => await log.count() > 0, '기록이 보이지 않아요');
    const got = await t.download(() => t.press('.vw.on button:text-is("저장")'));
    if (!got.endsWith('작업 기록.html')) throw Error('저장한 이름이 달라요: ' + got);
    await t.press('.vw.on button:text-is("닫기")');
    await t.gone('.vw.on');
  });
}

async function again(t, job) {
  const slide = name => `#layer [role=slider][aria-label="${name}"]`, value = what => t.attr(slide(what), 'aria-valuetext');
  const to = async (what, name) => {   // 맨 왼쪽에서 한 칸씩, 그 이름이 나올 때까지
    await t.find(slide(what)).focus();
    await t.keys('Home');
    for (let n = 0; n < 9 && !(await value(what)).startsWith(name); n++) await t.keys('ArrowRight');
    await t.until(async () => (await value(what)).startsWith(name), `${what} 를 ${name} 로 옮기지 못했어요`);
  };
  const box = '#layer .recast';
  await t.check('AI 바꿔 다시 하기: 작성 칸과 같은 창이 그 일을 했던 AI 로 열리고, 닫으면 그대로임', async () => {
    const runs = t.told('work').length;
    await result(t);
    await redo(t);
    await t.same(() => t.attr(`${box} ${does('set-engine', { name: 'claude' })}`, 'aria-pressed'), 'true', '그 일을 한 AI 에서 시작하지 않아요');
    await t.press(`${box} ${does('set-engine', { name: '' })}`);
    await t.same(() => t.attr(slide('모델'), 'tabindex'), '-1', '알아서인데 모델을 고르게 해요');
    await t.keys('Escape');
    await t.gone(box);
    if (t.told('work').length !== runs) throw Error('닫았는데 다시 했어요');
  });
  /// 모델 목록이 오기 전에 before 를 하고, 온 뒤에 창이 무엇을 가리키는지 본다.
  const early = async before => {
    let arrive;
    const late = new Promise(done => { arrive = done; }), list = url => url.pathname.endsWith('/engines') && url.search.includes('models=1');
    await t.page.route(list, async r => { await late; await r.continue(); });
    await result(t);
    await redo(t);
    await before();
    const came = t.page.waitForResponse(r => list(new URL(r.url())));
    arrive();
    await came;
    await t.page.unroute(list);
    await to('노력 정도', '낮음');
    const at = await value('모델');
    await t.keys('Escape');
    await t.gone(box);
    return at;
  };
  await t.check('AI 바꿔 다시 하기: 모델 목록이 늦게 와도 먼저 고른 것은 그대로이고, 고르지 않은 것은 그 일을 했던 것으로 채움', async () => {
    const was = await early(() => {});
    for (const names of [['Sonnet'], ['Sonnet', '알아서']]) {
      const at = await early(async () => { for (const n of names) await to('모델', n); });
      if (!at.startsWith(names.at(-1))) throw Error(`${names.at(-1)} 를 골랐는데 ${at} 로 돌아가요`);
    }
    await t.same(() => early(() => to('노력 정도', '높음')), was, '노력만 골랐는데 모델이 달라져요');
  });
  await t.check('AI 바꿔 다시 하기: 모델과 노력을 골라 다시 하면 그것으로 처음부터 다시 함', async () => {
    const runs = () => t.told('work').length, had = runs();
    await result(t);
    await redo(t);
    await t.until(async () => !(await value('모델')).startsWith('알아서'), '그 일을 했던 모델에서 시작하지 않아요');
    await to('모델', 'Haiku');
    await t.same(() => t.attr(slide('노력 정도'), 'tabindex'), '-1', '노력이 없는 모델인데 노력을 고르게 해요');
    await to('모델', 'Sonnet');
    await to('노력 정도', '낮음');
    await t.press(`${box} ${does('recast-go')}`);
    await t.gone(box);
    await t.until(() => runs() > had, '다시 하지 않아요', 30);
    const args = t.told('work').at(-1).args.join(' ');
    if (!/--model \S*sonnet/.test(args) || !/--effort low\b/.test(args)) throw Error('고른 것으로 하지 않아요: ' + args.slice(-200));
    await t.until(async () => (await t.get('/jobs/' + job)).job.status === 'done', '다시 한 일이 끝나지 않아요', 30);
  });
}
