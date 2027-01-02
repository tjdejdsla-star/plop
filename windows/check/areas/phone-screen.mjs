// 설정 › PC › 기기의 "화면 보기"와, 폰의 브라우저에서 이 PC 의 화면을 여는 것. 폰은 흉내지만 잠긴 길과 화면은 진짜다.
import { fakes } from '../fakes.mjs';
import { writeFileSync } from 'node:fs';
import { WIN } from '../hand.mjs';
import { lit, open, row, s3, said, toggle } from '../settings.mjs';

export const title = '폰에서 PC 화면 보기';
const PHONE = '내 시험 폰', SHOW = '폰에서 이 PC 화면 보기', FAR = '외부에서도 화면 보기';

export async function run(t) {
  const port = t.plop.port + 3, far = fakes(port);
  try {
    await far.up;
    await t.start({ config: { link: { relay: `http://127.0.0.1:${port}`, lan_port: port + 1, bonjour: false, name: '시험 PC' } } });
    await turn(t);
    await renew(t);
    const phone = await join(t, far, port + 2);
    await refused(t, phone);
    await watch(t, phone);
    await cut(t, phone);
    await off(t, phone);
    t.cannot('아이폰 앱으로 PC 화면 보기', '진짜 아이폰이 있어야 해요. 같은 길과 같은 약속(RFB)으로 폰의 브라우저가 들어와 봐요');
  } finally {
    far.stop();
  }
}

const screen = t => t.get('/internal/macview');

async function page(t) {
  await open(t, 'mac');
  await t.press(s3('hpdev'));
  await t.sees(toggle(SHOW));
}

async function turn(t) {
  await t.check('화면 보기: 처음에는 꺼져 있고 암호도 없음. 켜면 숫자 여덟 자리가 보이고 다시 읽어도 그대로', async () => {
    await page(t);
    await t.same(() => lit(t, SHOW), false, '켠 적이 없는데 켜져 있어요');
    if (await t.count(s3('swnew'))) throw Error('꺼져 있는데 암호가 보여요');
    await t.press(toggle(SHOW));
    await t.same(() => lit(t, SHOW), true, '스위치가 켜지지 않아요');
    await t.until(async () => /^\d{4} \d{4}$/.test(await t.text('#wdS .swpw')), '암호가 보이지 않아요');
    await t.reload();
    await page(t);
    await t.same(() => lit(t, SHOW), true, '다시 읽으면 꺼져 보여요');
  });
}

async function renew(t) {
  await t.check('화면 보기 암호 바꾸기: 새 숫자로 바뀜', async () => {
    const before = await t.text('#wdS .swpw');
    await t.press(s3('swnew'));
    await said(t, /암호를 바꿨어요/);
    await t.until(async () => (await t.text('#wdS .swpw')) !== before, '암호가 그대로예요');
    await t.same(async () => (await t.text('#wdS .swpw')).replace(' ', ''), (await screen(t)).password, '보이는 암호가 몸통의 것과 달라요');
  });
}

/// 폰을 잇고, 그 폰의 브라우저를 하나 연다.
async function join(t, far, port) {
  const qr = (await t.post('/internal/link/pair', {}), await t.until(async () => { const l = await t.get('/internal/link'); return l.relay_online && l.pairing?.qr; }, '중계에 붙지 않아요', 15));
  const got = await far.say({ do: 'pair', name: PHONE, qr });
  if (!got.ok) throw Error(`폰이 들어오지 못했어요: ${got.why}`);
  if (WIN) t.plop.allowed();   // 폰을 처음 이으면 방화벽이 묻는 창이 바탕 화면을 덮는다
  await far.say({ do: 'browse', name: PHONE, port });
  const phone = await t.plop.phone();
  phone.open = () => phone.goto(`http://127.0.0.1:${port}/macview/index.html`);
  phone.says = words => t.until(async () => words.test(await phone.locator('body').innerText()), `폰에 이 말이 없어요: ${words}`, 15);
  return phone;
}

async function refused(t, phone) {
  await t.check('집 밖의 폰: 밖에서도 보기를 켜기 전에는 열리지 않고, 어디서 켜는지 말해 줌', async () => {
    await phone.open();
    await phone.says(/설정 › PC › 기기를 열고 ‘외부에서도 화면 보기’를 켜 주세요/);
    await page(t);
    await t.press(toggle(FAR));
    await t.same(() => lit(t, FAR), true, '스위치가 켜지지 않아요');
  });
}

const login = async (phone, password) => {
  await phone.locator('#pass').fill(password);
  await phone.locator('#login button').click();
};
const lively = phone => phone.evaluate(() => {
  const c = document.querySelector('#screen canvas');
  if (!c || !c.width) return 0;
  const dots = c.getContext('2d').getImageData(0, 0, c.width, c.height).data, seen = new Set();
  for (let i = 0; i < dots.length; i += 4 * 97) seen.add(dots[i] << 16 | dots[i + 1] << 8 | dots[i + 2]);
  return seen.size;
});

async function watch(t, phone) {
  await t.check('폰에서 열기: 틀린 암호는 다시 묻고, 맞으면 PC 의 화면이 보이고, PC 에는 누가 보는지 뜸', async () => {
    await phone.open();
    await phone.says(/숫자 여덟 자리/);
    await login(phone, '00000000');
    await phone.says(/암호가 맞지 않아요/);
    await login(phone, (await screen(t)).password);
    await t.until(async () => (await lively(phone)) > 3, '폰에 그림이 오지 않아요', 20);
    await page(t);
    await t.sees(`${row('지금 보는 중')}:has-text("${PHONE}")`);
  });
  await t.shot('pc');
  await phone.screenshot({ path: `${t.ledger.out}/shots/phone-screen-phone.png` });
  const got = await phone.evaluate(() => document.querySelector('#screen canvas').toDataURL('image/png').split(',')[1]);
  writeFileSync(`${t.ledger.out}/shots/phone-screen-got.png`, got, 'base64');   // 폰이 받은 그대로
}

async function cut(t, phone) {
  const closed = async () => {
    await t.gone(s3('swcut'));
    await phone.says(/PC 에서 화면 보기를 끊었어요/);
    await t.same(async () => (await screen(t)).watching.length, 0, '아직 보고 있어요');
  };
  await t.check('끊기: 설정에서 누르면 폰의 화면이 바로 닫힘', async () => {
    await t.press(s3('swcut'));
    await closed();
  });
  await t.check('끊은 뒤: 곧바로는 다시 열리지 않고, 조금 뒤에는 암호를 넣어 다시 볼 수 있음', async () => {
    await phone.open();
    await phone.says(/PC 에서 화면 보기를 끊었어요/);
    await phone.waitForTimeout(10500);   // sight.rs 의 SHUT_OUT
    await phone.open();
    await login(phone, (await screen(t)).password);
    await t.sees(s3('swcut'), 20);
  });
  if (WIN) await t.check('끊기: PC 에 떠 있는 표시에는 누가 보는지 적혀 있고, 거기서 눌러도 폰의 화면이 바로 닫히고 표시가 걷힘', async () => {
    if (!t.plop.cut().includes(PHONE)) throw Error('표시에 누가 보는지 적혀 있지 않아요');
    await closed();
  });
}

async function off(t, phone) {
  await t.check('끄기: 끄면 폰에서 더 열리지 않고, 암호가 가려짐', async () => {
    await page(t);
    await t.press(toggle(SHOW));
    await t.same(() => lit(t, SHOW), false, '스위치가 꺼지지 않아요');
    await t.gone('#wdS .swpw');
    await phone.open();
    await phone.says(/PC 의 화면 보기가 꺼져 있어요/);
  });
}
