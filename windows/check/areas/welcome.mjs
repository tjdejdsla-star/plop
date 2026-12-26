// 처음 안내: AI → 얼마나 알아서 → iPhone → 홈. 앞뒤로 다니기, 네 단계가 남는 것, 폰 연결과 나중에, 중간에 닫기, AI 없는 PC, 영어.
import { join } from 'node:path';
import { does } from '../hand.mjs';
import { fakes } from '../fakes.mjs';

export const title = '처음 안내';
const on = step => `#su[data-step=${step}]`;
const go = v => `.foot [data-a=go][data-v=${v}]`;
const back = v => `.top [data-a=go][data-v=${v}]`;
const level = v => `[data-a=pick][data-v=${v}]`;
const PHONE = '안내에서 이은 폰';

export async function run(t) {
  const port = t.plop.port + 4, far = fakes(port), none = join(t.plop.box, 'none');
  const link = { relay: `http://127.0.0.1:${port}`, lan_port: port + 1, bonjour: false, name: '시험 PC' };
  try {
    await far.up;
    await t.start({ guide: true, config: { link } });
    await steps(t);
    await halfway(t);
    await finish(t);
    await again(t);
    await phone(t, far);
    await english(t);
    await t.stop();
    await t.start({ guide: true, env: { PLOP_CLAUDE: none } });
    await noAI(t);
  } finally {
    far.stop();
  }
  t.cannot('AI 의 설치·로그인 단추', '누르면 진짜 AI 를 이 PC 에 깔거나 진짜 계정으로 들어가요');
  t.cannot('설치 파일의 첫 창', '설치 점검(windows/installer)이 따로 봐요');
}

/// 안내를 다시 연다. 설정 › 도움말의 "처음 안내 다시 보기" 와 같은 자리.
async function open(t) {
  await t.page.goto(t.plop.url + '/welcome/');
  await t.sees(on('ai'));
}

async function steps(t) {
  await t.check('처음 켜면 안내가 열리고, 이 PC 에 있는 AI 가 연결된 것으로 보여 바로 계속할 수 있음', async () => {
    await t.sees(on('ai'));
    await t.until(async () => /연결됨/.test(await t.text('[data-ai=claude]')), 'Claude 가 연결된 것으로 보이지 않아요', 15);
    await t.sees(go('level'));
    if (await t.count('.top button')) throw Error('첫 장인데 뒤로나 닫기가 있어요');
  });
  await t.check('뒤로 가도 고른 단계가 남아 있음. 방향키로 고르고 Enter 로 계속', async () => {
    await t.press('[data-a=go][data-v=join]');   // 맞는 주소로 연결하는 것은 computers.mjs 가 본다
    await t.page.locator('#addr').fill('아직 없음');
    await t.press('[data-a=join]');
    await t.sees(/연결 주소가 아니에요/);
    await t.press('.foot [data-v=ai]');
    await t.press(go('level'));
    await t.sees(on('level'));
    await t.press(level('auto'));
    await t.press(go('phone'));
    await t.sees(on('phone'));
    await t.press(back('level'));
    await t.same(() => t.attr(level('auto'), 'aria-checked'), 'true', '고른 단계가 되돌아갔어요');
    await t.press(back('ai'));
    await t.sees(on('ai'));
    await t.press(go('level'));
    await t.press(level('auto'));
    await t.keys('ArrowDown');
    await t.same(() => t.attr(level('super'), 'aria-checked'), 'true', '아래 방향키로 옮겨 가지 않아요');
    await t.keys('ArrowUp');
    await t.same(() => t.attr(level('auto'), 'aria-checked'), 'true', '위 방향키로 옮겨 가지 않아요');
    await t.keys('Enter');
    await t.sees(on('phone'));
  }, { fine: /POST \/peers$/ });
}

async function halfway(t) {
  await t.check('안내를 끝내지 않고 닫으면, 다음에 켤 때 안내가 다시 나옴', async () => {
    if ((await t.get('/firstrun')).done_at) throw Error('끝내지 않았는데 끝낸 것으로 적혔어요');
    await t.page.goto(t.plop.url);
    await t.sees(on('ai'), 15);
  });
}

const kept = async t => (await t.get('/desktop')).permission.level;

/// 안내를 끝까지. 고른 단계가 몸통과 홈의 입력칸 아래에 그대로인지까지.
async function through(t, id, name) {
  await t.press(go('level'));
  await t.press(level(id));
  await t.press(go('phone'));
  await t.press(go('home'));
  await t.sees('#rail ' + does('home'), 20);
  await t.same(() => kept(t), id, '고른 단계가 적히지 않았어요');
  const chip = t.page.locator(does('request-mode')).first();
  await t.sees(does('request-mode'), 20);
  await t.until(async () => (await chip.evaluate(n => [n.innerText, n.title, n.getAttribute('aria-label')].join(' '))).includes(name), `입력칸에 ${name} 이 보이지 않아요`);
}

async function finish(t) {
  await t.check('iPhone 연결을 나중에로 넘기면 홈으로 가고, 고른 Auto 가 그대로 남음', async () => {
    await through(t, 'auto', 'Auto');
    if (!(await t.get('/firstrun')).done_at) throw Error('끝낸 것으로 적히지 않았어요');
    await t.page.goto(t.plop.url);
    await t.sees('#rail ' + does('home'), 20);
    if (/welcome/.test(t.page.url())) throw Error('끝냈는데 안내가 또 나와요');
  }, { seconds: 60 });
}

async function again(t) {
  await t.check('다시 볼 때 단계를 바꾸면 그것만 바뀜: Manual, Super, Basic. 닫기(X)로 나가면 그대로', async () => {
    for (const [id, name] of [['manual', 'Manual'], ['super', 'Super'], ['basic', 'Basic']]) {
      await open(t);
      await through(t, id, name);
    }
    await open(t);
    await t.press(go('level'));
    await t.press(level('super'));
    await t.press('.top [data-a=leave]');
    await t.sees('#rail ' + does('home'), 20);
    if (await kept(t) !== 'basic') throw Error('닫고 나왔는데 바뀌었어요');
  }, { seconds: 150 });
}

async function phone(t, far) {
  await t.check('iPhone 연결: QR 이 보이고, 폰이 들어오면 연결됐다고 말함. plop 시작하기를 누르면 홈', async () => {
    await open(t);
    await t.press(go('level'));
    await t.press(go('phone'));
    await t.sees('.qr svg');
    const { pairing } = await t.until(async () => { const l = await t.get('/internal/link'); return l.pairing && l.relay_online && l; }, '중계에 붙지 않아요', 20);
    const got = await far.say({ do: 'pair', name: PHONE, qr: pairing.qr });
    if (!got.ok) throw Error(`폰이 들어오지 못했어요: ${got.why}`);
    await t.sees(/iPhone 이 연결됐어요/, 15);
    await t.sees(new RegExp(PHONE));
    await t.press(go('home'));
    await t.sees('#rail ' + does('home'), 20);
  }, { seconds: 90 });
}

async function noAI(t) {
  await t.check('AI 가 하나도 없는 PC: 하나만 연결해 달라고 하고, 계속은 눌리지 않고, 나중에로 넘어갈 수 있음', async () => {
    await t.sees(/AI 하나만 연결해 주세요/, 20);
    if (await t.page.locator('.foot .go').isEnabled()) throw Error('AI 가 없는데 계속이 눌려요');
    const local = '[data-ai=local]';
    if (/Mac/.test(await t.text('#su'))) throw Error(`윈도우에 없는 말이 있어요: ${await t.text('#su')}`);
    await t.outside(() => t.press(`${local} [data-a=ai]`), /lmstudio\.ai/);
    await t.press('.foot .tx');
    await t.sees(on('level'));
  }, { seconds: 60 });
}

async function english(t) {
  await t.check('영어: 안내의 모든 장에 한국어가 남아 있지 않음', async () => {
    const korean = async () => (await t.text('#su')).replace(PHONE, '').match(/[^\n]*[가-힣][^\n]*/g);
    await t.post('/i18n', { lang: 'en' });
    try {
      await t.page.goto(t.plop.url + '/welcome/');
      for (const [step, next] of [['ai', go('level')], ['level', go('phone')], ['phone', null]]) {
        await t.sees(on(step), 15);
        const left = await korean();
        if (left) throw Error(`${step} 장에 한국어가 남아 있어요: ${left.join(' / ')}`);
        if (next) await t.press(next);
      }
    } finally {
      await t.post('/i18n', { lang: 'ko' });
    }
  }, { seconds: 60 });
}
