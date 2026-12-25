// 작성 칸의 맡길 AI: AI 를 고르고 점을 밀어 모델과 노력을 고른다. 고른 대로 AI 가 불렸는지까지 본다.
import { does } from '../hand.mjs';

export const title = '맡길 AI 고르기';
const LAYER = '#layer', BUTTON = does('engine'), slide = name => `${LAYER} [role=slider][aria-label="${name}"]`;
const MODEL = slide('모델'), EFFORT = slide('노력 정도');
const GEMINI = ['gemini-4-neon-low', 'gemini-4-neon-high', 'gemini-4-carbon-medium'];

export async function run(t) {
  // Gemini 도 이 PC 에 있는 사람의 plop. 일은 Claude 노릇만 할 수 있어 Gemini 는 고르는 데까지만 본다
  await t.start({ env: { PLOP_AGY: t.plop.own().PLOP_CLAUDE }, config: { engines: { gemini: { models: GEMINI } } } });
  t.acts([{ when: /고래/, talk: '숨을 쉬는 거예요.' }]);
  await effortOnly(t);
  await model(t);
  await strongest(t);
  await gemini(t);
  await rooms(t);
  await back(t);
}

const said = t => t.attr(BUTTON, 'aria-label');
/// 메뉴를 열고, 모델 목록이 와서 칸이 다 펼쳐질 때까지 기다린다.
async function open(t) {
  await t.press(BUTTON);
  let was = '';
  await t.until(async () => { const now = JSON.stringify(await t.find(`${LAYER} .aiset`).boundingBox()), still = now === was; was = now; return still && await t.count(`${LAYER} .fold:not(.none)`); }, '고르는 칸이 펼쳐지지 않아요');
}
const shut = async t => { await t.keys('Escape'); await t.gone(`${LAYER} .sheet`); };
const ai = (t, name) => t.press(`${LAYER} ${does('set-engine', { name })}`);
const value = (t, what) => t.attr(what, 'aria-valuetext');
/// 그 줄로 가서 열쇠로 옮긴다.
const keys = async (t, what, ...list) => { await t.find(what).focus(); await t.keys(...list); };

/// 한 줄을 보내고, 그 말을 받은 AI 가 어떤 모델과 노력으로 불렸는지 준다.
async function send(t, text, how = 'work') {
  await t.write('#entry', text);
  await t.keys('Enter');
  const got = await t.until(() => t.told(how).find(l => l.text.includes(text)), 'AI 가 받지 않았어요: ' + text, 30);
  const after = name => got.args.includes(name) ? got.args[got.args.indexOf(name) + 1] : '';
  return [after('--model'), after('--effort')];
}
/// 한 줄을 보내서 새로 생긴 스레드의 일과, 그 일을 맡은 AI 가 불린 모델과 노력.
async function hand(t, text) {
  const newest = async () => Math.max(0, ...(await t.threads()).map(l => l.id)), had = await newest();
  const how = await send(t, text);
  const id = await t.until(async () => { const now = await newest(); return now > had && now; }, '스레드가 생기지 않았어요', 20);
  const line = await t.phase(id, 'new'), { job } = await t.get('/jobs/' + line.steps[0].job);
  return { job, how };
}
const same = (got, want, why) => { if (JSON.stringify(got) !== JSON.stringify(want)) throw Error(`${why}: ${JSON.stringify(got)} (바라는 것 ${JSON.stringify(want)})`); };

async function effortOnly(t) {
  await t.check('AI 는 알아서 두고 노력만: 점을 끌면 옆 점에 붙고, 고른 노력으로 맡겨짐', async () => {
    await open(t);
    await t.same(() => value(t, EFFORT), '알아서', '처음부터 골라져 있어요');
    if (await t.attr(MODEL, 'tabindex') !== '-1') throw Error('AI 를 고르지 않았는데 모델을 고를 수 있어요');
    const box = await t.find(EFFORT).boundingBox(), last = Number(await t.attr(EFFORT, 'aria-valuemax'));
    const x = i => box.x + 13 + (box.width - 26) * i / last, y = box.y + box.height / 2;
    await t.page.mouse.move(x(0), y);
    await t.page.mouse.down();
    await t.page.mouse.move(x(1), y, { steps: 6 });
    await t.page.mouse.move(x(1.3), y, { steps: 3 });
    await t.page.mouse.up();
    await t.same(() => value(t, EFFORT), '낮음', '끈 자리의 점에 붙지 않아요');
    await t.same(() => said(t), '맡길 AI · 알아서 · 낮음', '단추에 고른 노력이 보이지 않아요');
    await shut(t);
    const { job, how } = await hand(t, '봄맞이 청소 순서 정리해 줘');
    same(how[1], 'low', '고른 노력으로 하지 않아요');
    if (job.want) throw Error('알아서인데 AI 를 정해 보냈어요: ' + job.want);
  });
}

async function model(t) {
  await t.check('AI 를 고르면 그 AI 의 모델이 판 번호와 함께 가벼운 것부터 나오고, 고른 모델과 노력으로 맡겨짐', async () => {
    await open(t);
    await ai(t, 'claude');
    const got = [];
    await t.same(() => t.attr(MODEL, 'aria-valuemax'), '4', '모델이 나오지 않아요');
    for (const key of ['Home', 'ArrowRight', 'ArrowRight', 'ArrowRight', 'ArrowRight']) { await keys(t, MODEL, key); got.push(await value(t, MODEL)); }
    same(got, ['알아서', 'Haiku 5.5', 'Sonnet 5.6', 'Opus 5.6', 'Fable 5.2'], '모델의 차례가 달라요');
    await keys(t, MODEL, 'ArrowLeft');
    await keys(t, EFFORT, 'Home', 'ArrowRight', 'ArrowRight', 'ArrowRight');
    await t.same(() => said(t), '맡길 AI · Claude · Opus 5.6 · 높음', '단추에 고른 것이 보이지 않아요');
    await shut(t);
    same(await send(t, '여름 휴가 준비물 정리해 줘'), ['opus', 'high'], '고른 모델과 노력으로 하지 않아요');
    await t.same(() => said(t), '맡길 AI · Claude · Opus 5.6 · 높음', '다음 말에도 쓰게 남아 있지 않아요');
  });
  await t.check('노력이 없는 가벼운 모델: 노력 칸이 닫히고, 센 모델로 돌아오면 고른 노력이 되살아남', async () => {
    await open(t);
    await keys(t, MODEL, 'Home', 'ArrowRight');
    await t.same(() => said(t), '맡길 AI · Claude · Haiku 5.5', '노력이 남아 있어요');
    await t.same(() => t.attr(EFFORT, 'tabindex'), '-1', '노력 칸이 닫히지 않아요');
    await keys(t, MODEL, 'End', 'ArrowLeft');
    await t.same(() => said(t), '맡길 AI · Claude · Opus 5.6 · 높음', '고른 노력이 되살아나지 않아요');
    await shut(t);
  });
}

async function strongest(t) {
  await t.check('완주는 센 모델에만 있고, 보낸 말 하나에만 쓰임', async () => {
    await open(t);
    await keys(t, EFFORT, 'End');
    await t.same(() => said(t), '맡길 AI · Claude · Opus 5.6 · 완주', '맨 끝이 완주가 아니에요');
    await keys(t, MODEL, 'ArrowLeft');
    await keys(t, EFFORT, 'End');
    await t.same(() => value(t, EFFORT), '아주 높음', '가벼운 모델에도 완주가 있어요');
    await keys(t, MODEL, 'ArrowRight');
    await keys(t, EFFORT, 'End');
    await shut(t);
    same(await send(t, '가을 나들이 계획 정리해 줘'), ['opus', 'high'], '깊이 생각하게 맡기지 않아요');
    const line = (await t.threads()).sort((a, b) => b.id - a.id)[0], { job } = await t.get('/jobs/' + line.steps[0].job);
    same(job.effort, 'finish', '완주로 맡겨지지 않았어요');
    await t.same(() => said(t), '맡길 AI · Claude · Opus 5.6 · 아주 높음', '보낸 뒤 앞의 노력으로 돌아오지 않아요');
  });
  await t.check('물음도 고른 모델과 노력으로 답함', async () => {
    await open(t);
    await keys(t, EFFORT, 'Home', 'ArrowRight', 'ArrowRight');
    await shut(t);
    same(await send(t, '고래는 왜 물을 뿜어?', 'chat'), ['opus', 'medium'], '고른 것으로 답하지 않아요');
  });
}

async function gemini(t) {
  await t.check('다른 AI 로 옮기면 그 AI 의 모델이 나오고, 돌아오면 앞에 고른 모델이 남아 있음', async () => {
    await open(t);
    await ai(t, 'gemini');
    await t.same(() => said(t), '맡길 AI · Gemini · 보통', '단추가 바뀌지 않아요');
    await keys(t, MODEL, 'End');
    await t.same(() => said(t), '맡길 AI · Gemini · Neon 4 · 낮음', '그 모델에 없는 노력이 바로 아래 것으로 내려가지 않아요');
    await keys(t, MODEL, 'ArrowLeft');
    await t.same(() => said(t), '맡길 AI · Gemini · Carbon 4 · 보통', '가진 모델로 오면 고른 노력이 되살아나지 않아요');
    await ai(t, 'claude');
    await t.same(() => said(t), '맡길 AI · Claude · Opus 5.6 · 보통', '앞에 고른 모델을 잊었어요');
    await shut(t);
  });
}

async function rooms(t) {
  await t.check('프로젝트에서 여러 스레드에 나눠 맡겨도 고른 모델과 노력으로 함', async () => {
    await t.post('/projects', { name: '가게' });
    const parts = await t.post('/project/' + encodeURIComponent('가게') + '/assign', {
      rid: 'pick-ai-check-1', text: '진열 방법 정리해 줘', engine: 'claude', model: 'opus', effort: 'low', targets: [{ title: '앞쪽' }, { title: '안쪽', engine: 'claude', model: 'sonnet' }],
    });
    const got = await Promise.all(parts.parts.map(p => t.get('/jobs/' + p.id)));
    same(got.map(d => d.job.want), ['claude:opus', 'claude:sonnet'], '스레드마다 고른 AI 로 가지 않아요');
    await t.until(() => t.told('work').filter(l => l.text.includes('진열 방법')).length === 2, '두 스레드가 모두 시작하지 않아요', 40);
    const how = t.told('work').filter(l => l.text.includes('진열 방법')).map(l => l.args[l.args.indexOf('--model') + 1]).sort();
    same(how, ['opus', 'sonnet'], '고른 모델로 하지 않아요');
  });
}

async function back(t) {
  await t.check('다시 열어도 고른 것이 남아 있고, 알아서로 돌리면 plop 이 고름', async () => {
    await t.reload();
    await t.same(() => said(t), '맡길 AI · Claude · Opus 5.6 · 보통', '다시 여니 잊었어요');
    await open(t);
    await ai(t, '');
    await keys(t, EFFORT, 'Home');
    await t.same(() => said(t), '맡길 AI · 알아서', '알아서로 돌아가지 않아요');
    await shut(t);
    const { job } = await hand(t, '겨울 옷 정리해 줘');
    if (job.want) throw Error('알아서로 바꿨는데 정해 보냈어요: ' + job.want);
  });
}
