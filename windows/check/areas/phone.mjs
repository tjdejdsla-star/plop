// 설정 › PC › 기기(폰 연결)와 보낸 링크. 중계와 폰은 흉내다(phone.py). 진짜 아이폰의 카메라와 앱은 볼 수 없다.
import { fakes } from '../fakes.mjs';
import { WIN } from '../hand.mjs';
import { copied, open, s3, said } from '../settings.mjs';

export const title = '폰 연결과 보낸 링크';
const PHONE = '내 시험 폰', PC = '시험 PC';

export async function run(t) {
  const port = t.plop.port + 3, far = fakes(port);
  try {
    await far.up;
    await t.start({ config: { link: { relay: `http://127.0.0.1:${port}`, lan_port: port + 1, bonjour: false, name: PC } } });
    await qr(t);
    await pair(t, far);
    if (WIN) await wall(t);
    await relay(t, far);
    await forget(t, far);
    await stranger(t, far);
    await shares(t, far);
    t.cannot('아이폰으로 QR 찍기', '진짜 아이폰과 카메라가 있어야 해요. 여기서는 QR 에 담긴 글로 흉내 낸 폰이 들어와 봐요');
  } finally {
    far.stop();
  }
}

const link = t => t.get('/internal/link');
const names = async t => (await link(t)).devices.map(d => d.name);

async function page(t) {
  await open(t, 'mac');
  await t.press(s3('hpdev'));
  await t.sees('#wdS .s3h:text-is("기기")');
}

async function qr(t) {
  const code = () => t.page.evaluate(() => document.querySelector('#wdS .s3qrc svg')?.innerHTML.length > 500 && document.querySelector('#wdS .s3qrc svg').innerHTML);
  await t.check('기기: 이 PC 의 이름이 보이고, 뒤로 누르면 PC 로 돌아옴', async () => {
    await page(t);
    await t.until(async () => (await t.text('#wdS')).includes(PC), '이 PC 의 이름이 보이지 않아요');
    await t.press(s3('hpback'));
    await t.sees('#wdS .s3h:text-is("PC")');
  });
  await t.check('새 기기 연결: QR 과 남은 시간, 조심할 것이 보이고, 닫으면 걷힘. 다시 만들면 새 QR', async () => {
    await page(t);
    await t.press(s3('lkpair'));
    const first = await t.until(code, 'QR 이 그려지지 않아요');
    const says = await t.text('#wdS .s3qr');
    for (const want of [/\d+분 남았어요/, /다른 사람에게 보여 주지 마세요/, /다른 컴퓨터와 잇던 iPhone 이면 그 연결은 끊겨요/]) if (!want.test(says)) throw Error(`이 말이 없어요: ${want}`);
    await t.press(s3('lkpx'));
    await t.sees(s3('lkpair'));
    await t.until(async () => !(await link(t)).pairing, '닫았는데 QR 이 아직 살아 있어요');
    await t.press(s3('lkpair'));
    const second = await t.until(code, '다시 그려지지 않아요');
    if (first === second) throw Error('닫았다 다시 만들었는데 같은 QR 이에요');
    await t.press(s3('lkpx'));
  });
}

async function pair(t, far) {
  await t.check('새 기기 연결: 폰이 QR 로 들어오면 목록에 이름이 보이고 QR 이 걷힘. 폰에서 plop 이 보임', async () => {
    await page(t);
    await t.press(s3('lkpair'));
    const { pairing } = await t.until(async () => { const l = await link(t); return l.pairing && l.relay_online && l; }, '중계에 붙지 않아요', 15);
    const got = await far.say({ do: 'pair', name: PHONE, qr: pairing.qr });
    if (!got.ok) throw Error(`폰이 들어오지 못했어요: ${got.why}`);
    await t.until(async () => (await t.text('#wdS')).includes(PHONE), '목록에 이름이 보이지 않아요', 20);
    await t.gone('#wdS .s3qr', 10);
    const seen = await far.say({ do: 'ask', name: PHONE, path: '/state' });
    if (seen.status !== 200) throw Error(`폰에서 plop 이 보이지 않아요: ${JSON.stringify(seen)}`);
    await t.press(s3('hpback'));
    await t.until(async () => /1대/.test(await t.text(s3('hpdev'))), 'PC 의 줄이 한 대라고 말하지 않아요');
  }, { seconds: 60 });
}

/// 이 창은 화면 전체를 어둡게 덮어, 남겨 두면 뒤의 점검이 바탕 화면을 제대로 보지 못한다.
async function wall(t) {
  await t.check('폰을 처음 이으면: 윈도우 방화벽이 plop 을 허용할지 묻고, 허용을 누르면 걷힘', async () => {
    const now = t.plop.allowed();
    if (now !== 'Allow') throw Error(`묻지 않았거나 허용되지 않았어요: ${now}`);
  });
}

async function relay(t, far) {
  await t.check('집 밖에서도 잇기: 끄면 중계로 온 폰이 끊기고, 켜면 다시 들어옴. 다시 읽어도 그대로', async () => {
    const sw = s3('lkrelay'), lit = () => t.attr(sw, 'aria-checked');
    await page(t);
    await t.press(sw);
    await t.same(lit, 'false', '스위치가 꺼지지 않아요');
    await t.until(async () => !(await link(t)).relay_online, '껐는데 중계에 붙어 있어요', 15);
    await t.until(async () => !(await far.say({ do: 'ask', name: PHONE, path: '/state' })).ok, '껐는데 폰이 중계로 닿아요', 20);
    await t.reload();
    await page(t);
    await t.same(lit, 'false', '다시 읽으면 켜져 보여요');
    await t.press(sw);
    await t.same(lit, 'true', '스위치가 켜지지 않아요');
    await t.until(async () => (await link(t)).relay_online, '켰는데 중계에 붙지 않아요', 20);
    await t.until(async () => (await far.say({ do: 'back', name: PHONE })).ok, '켰는데 폰이 다시 들어오지 못해요', 20);
  }, { seconds: 120 });
}

async function forget(t, far) {
  await t.check('연결 끊기: 한 번 묻고, 취소하면 그대로, 끊으면 목록에서 사라지고 그 폰은 더 보지 못함', async () => {
    await page(t);
    await t.press(s3('lkask'));
    await t.sees(/끊으면 그 기기에서 plop 을 볼 수 없어요/);
    await t.press(s3('lkno'));
    await t.sees(s3('lkask'));
    if (!(await names(t)).includes(PHONE)) throw Error('취소했는데 끊어졌어요');
    const still = await far.say({ do: 'ask', name: PHONE, path: '/state' });
    if (!still.ok) throw Error(`취소했는데 그 폰에서 보이지 않아요: ${still.why}`);
    await t.press(s3('lkask'));
    await t.press(s3('lkgo'));
    await said(t, /연결을 끊었어요/);
    await t.gone(s3('lkask'));
    await t.same(async () => (await names(t)).length, 0, '몸통에 아직 남아 있어요');
    await t.until(async () => !(await far.say({ do: 'ask', name: PHONE, path: '/state' })).ok, '끊은 폰이 아직 볼 수 있어요', 10);
    if ((await far.say({ do: 'back', name: PHONE })).ok) throw Error('끊은 폰이 다시 들어왔어요');
  }, { seconds: 60 });
}

async function stranger(t, far) {
  await t.check('이 화면에서 부르지 않은 기기가 들어오면: 알리고, 내 기기가 아니면 끊기를 누르면 바로 끊김', async () => {
    const { pairing } = await t.post('/internal/link/pair', {});
    // 바쁜 기계에서는 PC 가 중계에 이어지기 전에 폰이 먼저 닿을 수 있다. 그때만 다시 들어온다
    let got;
    await t.until(async () => (got = await far.say({ do: 'pair', name: '모르는 폰', qr: pairing.qr })).ok || !/offline/.test(got.why), 'PC 가 중계에 이어지지 않아요', 15);
    if (!got.ok) throw Error(`폰이 들어오지 못했어요: ${got.why}`);
    await page(t);   // 기기 화면을 열 때 목록을 다시 읽는다
    await t.press('#toast button:text-is("내 기기가 아니면 끊기")', { timeout: 20000 });
    await said(t, /연결을 끊었어요/);
    await t.same(async () => (await names(t)).length, 0, '몸통에 아직 남아 있어요');
    await t.until(async () => !(await far.say({ do: 'ask', name: '모르는 폰', path: '/state' })).ok, '끊은 폰이 아직 볼 수 있어요', 10);
  }, { seconds: 60 });
}

async function shares(t, far) {
  const shared = async () => (await far.say({ do: 'shared' })).ids;
  await t.check('보낸 링크: 열려 있는 링크가 보이고, 복사하면 여는 열쇠까지 담기고, 닫으면 중계에서도 사라짐', async () => {
    const line = await t.give('링크로 보낼 일'), job = (await t.get('/desktop')).items.find(d => d.id === line.id).job;
    const made = [await t.post('/share', { job, days: 7 }), await t.post('/share', { job, days: 1 })];
    if ((await shared()).length !== 2) throw Error('중계에 닿지 않았어요');
    await t.reload();
    await open(t, 'mac', true);
    await t.press(s3('shares'));
    for (const [i, x] of made.entries()) {
      await t.press(s3('shcopy', { v: x.id }));
      await t.until(async () => (await copied(t)) === x.url, '복사한 링크가 달라요');
      await t.press(s3('shmenu', { v: x.id }));
      await t.press('#ctx button:text-is("닫기")');
      await said(t, /링크를 닫았어요/);
      await t.gone(s3('shcopy', { v: x.id }));
      await t.same(async () => (await shared()).length, 1 - i, '닫았는데 중계에 남아 있어요');
    }
    await t.gone(s3('shares'));
  }, { seconds: 90 });
}
