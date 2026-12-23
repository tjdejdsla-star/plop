// 작성 칸의 고르는 단추들: AI, 작업 폴더, 보낼 프로젝트, 권한. 고른 대로 AI 가 받았는지까지 본다.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { does, WIN } from '../hand.mjs';

export const title = '작성 칸 고르기';
const ENTRY = '#entry', LAYER = '#layer', PICKER = 'dialog.folder-picker';

export async function run(t) {
  await t.start();
  await t.post('/projects', { name: '가게', about: '' });
  await t.post('/projects', { name: '여행', about: '' });
  for (const name of ['가게 장부', '가게 사진', '가게 누리집']) {
    mkdirSync(join(land(t), name), { recursive: true });
    writeFileSync(join(land(t), name, 'README.md'), name);
  }
  await engine(t);
  await permission(t);
  await room(t);
  await folder(t);
}

/// 폴더 찾기가 보는 자리. 드라이브가 없는 리눅스에서는 홈 아래만 본다.
const land = t => WIN ? t.plop.work : join(t.plop.box, 'home', 'Projects');
const act = name => `[data-act="${name}"]`;

/// 한 줄을 보내고, 그 일(GET /jobs/N 의 job)과 AI 가 받은 것 모두를 준다.
async function send(t, text) {
  const times = t.told('work').length, had = (await t.threads()).length;
  await t.write(ENTRY, text);
  await t.keys('Enter');
  await t.until(async () => (await t.threads()).length > had, '스레드가 생기지 않아요', 20);
  const line = await t.phase((await t.threads())[0].id, 'new');
  await t.until(() => t.told('work').length > times, 'AI 가 일을 받지 않았어요');
  const { job } = await t.get('/jobs/' + line.steps[0].job);
  const last = t.told('work').at(-1);
  return { line, job, heard: last.args.join('\n') + last.text };   // 폴더는 지시문에, 부탁은 받은 말에 온다
}

async function engine(t) {
  const pick = async name => { await t.press(does('engine')); await t.press(`${LAYER} ${does('set-engine', { name })}`); await t.gone(LAYER + ' .sheet'); };
  await t.check('AI 고르기 › Claude: 단추에 고른 AI 가 보이고, 직접 고른 것으로 맡겨짐', async () => {
    await pick('claude');
    await t.same(() => t.attr(does('engine'), 'aria-label'), 'AI · Claude', '단추가 바뀌지 않아요');
    const { job } = await send(t, '봄맞이 청소 순서 정리해 줘');
    if (job.want !== 'claude' || job.pick.by !== 'user') throw Error('고른 AI 로 가지 않았어요: ' + JSON.stringify([job.want, job.pick.by]));
    await t.same(() => t.attr(does('engine'), 'aria-label'), 'AI · Claude', '다음 말에도 그 AI 를 쓰게 남아 있지 않아요');
  });
  await t.check('AI 고르기 › 알아서: plop 이 고르게 돌아감', async () => {
    await pick('');
    await t.same(() => t.attr(does('engine'), 'aria-label'), 'AI · 알아서', '단추가 바뀌지 않아요');
    const { job } = await send(t, '여름 휴가 준비물 정리해 줘');
    if (job.want) throw Error('알아서로 바꿨는데 AI 를 정해 보냈어요: ' + job.want);
  });
}

async function permission(t) {
  const now = () => t.attr(does('request-mode'), 'aria-label');
  const pick = async level => { await t.press(does('request-mode')); await t.press(`${LAYER} ${does('mode-choose', { level })}`); };
  for (const [level, name] of [['basic', 'Basic'], ['manual', 'Manual'], ['auto', 'Auto'], ['read', '읽기 전용']]) {
    await t.check(`권한 › ${name}: 이번 요청에만 그 단계로 맡겨지고, 보낸 뒤 기본값으로 돌아옴`, async () => {
      await pick(level);
      await t.same(now, `권한 · ${name} · 이번 요청만`, '단추가 바뀌지 않아요');
      const { job } = await send(t, `${name} 단계로 해 볼 일 하나`);
      if (job.requestContext?.permission !== level) throw Error('다른 단계로 맡겨졌어요: ' + JSON.stringify(job.requestContext));
      await t.same(now, '권한 · Basic · 기본값', '보낸 뒤에도 그 단계가 남아 있어요');
    });
  }
  await t.check('권한 › Super: 한 번 더 묻고, 뒤로를 누르면 켜지지 않음', async () => {
    await pick('super');
    await t.sees(/이번만 Super 를 켤까요/);
    await t.press(`${LAYER} ${does('mode-back')}`);
    await t.sees(`${LAYER} ${does('mode-choose', { level: 'super' })}`);
    await t.keys('Escape');
    await t.same(now, '권한 · Basic · 기본값', '켜지 않았는데 바뀌었어요');
  });
  await t.check('권한 › Super › 켜기: 이번 요청에만 Super 로 맡겨짐', async () => {
    await pick('super');
    await t.press(`${LAYER} ${does('mode-yes')}`);
    await t.same(now, '권한 · Super · 이번 요청만', '켜지지 않아요');
    const { job } = await send(t, '넓은 권한으로 해 볼 일');
    if (job.requestContext?.permission !== 'super') throw Error('다른 단계로 맡겨졌어요: ' + JSON.stringify(job.requestContext));
  });
  await t.check('권한 › 기본값: 골라 둔 것을 되돌림', async () => {
    await pick('auto');
    await t.same(now, '권한 · Auto · 이번 요청만', '단추가 바뀌지 않아요');
    await pick('base');
    await t.same(now, '권한 · Basic · 기본값', '기본값으로 돌아오지 않아요');
  });
  await t.check('권한 메뉴: 화살표로 오르내리고 Enter 로 고름', async () => {
    await t.press(does('request-mode'));
    await t.keys('ArrowDown', 'Enter');
    await t.same(now, '권한 · Manual · 이번 요청만', 'Basic 다음 줄이 골라지지 않아요');
    await pick('base');
  });
}

async function room(t) {
  const label = () => t.text(does('scope'));
  const pick = async p => { await t.press(does('scope')); await t.press(`${LAYER} ${does('set-room', { p })}`); };
  await t.check('보낼 곳 › 프로젝트: 고른 프로젝트에 일이 생기고, 보낸 뒤 자동으로 돌아옴', async () => {
    await pick('가게');
    await t.same(label, '가게', '단추가 바뀌지 않아요');
    await t.same(() => t.attr(ENTRY, 'placeholder'), '가게에 요청', '어디로 가는지 칸에 보이지 않아요');
    const { line } = await send(t, '오늘 매출 정리해 줘');
    if (line.project !== '가게') throw Error('다른 프로젝트에 생겼어요: ' + line.project);
    await t.same(label, '프로젝트', '보낸 뒤에도 남아 있어요');
  });
  await t.check('보낼 곳 › 자동: 골라 둔 프로젝트를 되돌림', async () => {
    await pick('여행');
    await t.same(label, '여행', '단추가 바뀌지 않아요');
    await pick('');
    await t.same(label, '프로젝트', '자동으로 돌아오지 않아요');
  });
}

async function folder(t) {
  const label = () => t.attr(does('work-folders'), 'aria-label');
  const find = async () => { await t.press(does('work-folders')); await t.press(`${LAYER} ${does('find-folder')}`); await t.sees(PICKER); };
  const search = async word => { await t.write(`${PICKER} input`, word); await t.sees(`${PICKER} ${act('pick')}`); };
  const row = name => t.page.locator(`${PICKER} #fp-list > div`).filter({ hasText: name });
  await t.check('폴더 찾기를 처음 열면: 폴더가 없다고 하지 않고 찾는 법을 말함', async () => {
    await find();
    await t.same(() => t.text(`${PICKER} #fp-reason`), 'PC의 폴더 이름이나 경로로 찾아보세요.', '처음 말이 달라요');
    await t.press(`${PICKER} ${act('close')}`);
    await t.gone(PICKER);
  });
  await t.check('작업 폴더 › 폴더 찾기: 이름으로 찾아 고르면 그 폴더에서 일함', async () => {
    await find();
    await search('가게');
    await t.same(() => t.count(`${PICKER} ${act('pick')}`), 3, '찾은 수가 달라요');
    await t.press(row('가게 장부').locator(act('pick')));
    await t.gone(PICKER);
    await t.same(label, '가게 장부', '단추에 고른 폴더가 보이지 않아요');
    const { heard } = await send(t, '여기 있는 것 정리해 줘');
    if (!heard.includes('가게 장부')) throw Error('AI 가 폴더를 받지 못했어요');
    await t.same(label, '작업 폴더 · 자동 찾기', '보낸 뒤에도 남아 있어요');
  });
  await t.check('작업 폴더 › 요즘 쓴 폴더: 방금 쓴 폴더가 메뉴에 바로 나오고, 고르면 붙음', async () => {
    await t.press(does('work-folders'));
    await t.press(t.page.locator(`${LAYER} ${does('set-folder')}`).filter({ hasText: '가게 장부' }));
    await t.same(label, '가게 장부', '단추에 고른 폴더가 보이지 않아요');
  });
  await t.check('작업 폴더 › 자동 찾기: 골라 둔 폴더를 되돌림', async () => {
    await t.press(does('work-folders'));
    await t.press(`${LAYER} ${does('set-folder', { i: -1 })}`);
    await t.same(label, '작업 폴더 · 자동 찾기', '되돌아가지 않아요');
  });
  await t.check('폴더 찾기 › 참고: 함께 볼 폴더를 더하고 완료하면 둘 다 AI 에게 감', async () => {
    await find();
    await search('가게');
    await t.press(row('가게 누리집').locator(act('pick')));
    await find();
    await search('가게');
    await t.press(row('가게 사진').locator(act('ref')));
    await t.press(`${PICKER} ${act('ok')}`);
    await t.gone(PICKER);
    await t.same(label, '가게 누리집 +1 · 참고 1개', '단추에 참고 폴더가 보이지 않아요');
    const { heard } = await send(t, '두 폴더를 견줘 줘');
    for (const name of ['가게 누리집', '가게 사진']) if (!heard.includes(name)) throw Error(`AI 가 ${name} 폴더를 받지 못했어요`);
  });
  await t.check('폴더 찾기: 없는 이름은 없다고 함', async () => {
    await find();
    await t.write(`${PICKER} input`, '없는폴더이름');
    await t.same(() => t.text(`${PICKER} #fp-reason`), '폴더 없음', '없다고 하지 않아요');
    await t.press(`${PICKER} ${act('close')}`);
    await t.gone(PICKER);
  });
  await t.check('폴더 찾기 › 더 보기: 저장 위치를 보이고, 다시 찾기로 새 폴더가 나옴', async () => {
    await find();
    await search('가게');
    mkdirSync(join(land(t), '가게 새 폴더'), { recursive: true });
    await t.press(`${PICKER} ${act('more')}`);
    await t.sees(`${PICKER} .fp-more >> text=plop 저장 위치`);
    await t.press(`${PICKER} ${act('lookup')}`);
    await t.sees(row('가게 새 폴더'));
    await t.keys('Escape');
    await t.gone(PICKER);
  });
  await t.check('폴더 찾기 › 자동 찾기로 두기와 바깥 누르기: 고르지 않은 채 닫힘', async () => {
    await find();
    await t.press(`${PICKER} ${act('reset')}`);
    await t.gone(PICKER);
    await find();
    await t.page.mouse.click(5, 5);
    await t.gone(PICKER);
    await t.same(label, '작업 폴더 · 자동 찾기', '고르지 않았는데 바뀌었어요');
  });
  await t.check('폴더 찾기 › 선택한 폴더 기억: 프로젝트에 기억해 두면 다음부터 그 폴더에서 하고, 지우면 잊음', async () => {
    await t.press(does('scope'));
    await t.press(`${LAYER} ${does('set-room', { p: '가게' })}`);
    await find();
    await search('가게 장부');
    await t.press(row('가게 장부').locator(act('pick')));
    await find();
    await remember('선택한 폴더 기억', '기억했어요');
    await t.press(`${PICKER} ${act('close')}`);
    await t.press(does('work-folders'));
    await t.press(`${LAYER} ${does('set-folder', { i: -1 })}`);
    const { heard } = await send(t, '이번 달 것만 정리해 줘');
    if (!heard.includes('가게 장부')) throw Error('기억한 폴더에서 하지 않아요');
    await t.press(does('scope'));
    await t.press(`${LAYER} ${does('set-room', { p: '가게' })}`);
    await find();
    await remember('기억한 폴더 지우기', '지웠어요');
    await t.press(`${PICKER} ${act('close')}`);
    async function remember(name, said) {
      await t.press(`${PICKER} ${act('more')}`);
      await t.same(() => t.text(`${PICKER} ${act('memory')}`), name, '단추의 말이 달라요');
      await t.press(`${PICKER} ${act('memory')}`);
      await t.same(() => t.text(`${PICKER} #fp-reason`), said, '되지 않았어요');
    }
  });
}
