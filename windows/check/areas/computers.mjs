// 다른 컴퓨터의 plop 을 이 컴퓨터에서 쓰기: 주소 내주기, 붙여 넣기, 그 화면에서 맡기고 답 받기, 꺼졌다 켜지기, 끊기, 처음 안내에서 바로 연결하기.
// 두 컴퓨터는 한 기계에 자료를 따로 두고 켠 plop 둘이고, 사이의 중계는 흉내다(phone.py).
import { join } from 'node:path';
import { fakes } from '../fakes.mjs';
import { does, until } from '../hand.mjs';
import { Plop } from '../plop.mjs';
import { copied, open, row, s3, said } from '../settings.mjs';

export const title = '다른 컴퓨터의 plop 쓰기';
const HERE = '학교 PC', HOME = '집 PC', AT_HOME = '집에서 하던 일';

export async function run(t) {
  const port = t.plop.port + 6, far = fakes(port);
  const config = name => ({ link: { relay: `http://127.0.0.1:${port}`, lan: false, bonjour: false, name } });   // 같은 와이파이로 닿는 길은 몸통의 시험이 본다
  const home = new Plop({ exe: t.plop.exe, port: port + 1, box: join(t.plop.box, '..', 'computers-home') });
  try {
    await far.up;
    await home.beside(config(HOME));
    await home.post('/capture', { text: AT_HOME, from: 'windows' });
    await t.start({ config: config(HERE) });
    await lend(t, home);
    await wrong(t);
    await join_(t, home);
    await work(t, home);
    await outage(t, home);
    await leave(t, home);
    await t.stop();
    await t.start({ guide: true, config: config(HERE) });
    await first(t, home);
  } finally {
    await home.stop().catch(() => {});
    far.stop();
  }
}

/// 다른 컴퓨터에서 찾아갈 단추. 여기가 PC 여도 Mac 의 이름까지 적는다
const WHERE = /다른 컴퓨터에서 이 Mac\(PC\) 쓰기/;
const WAITING = row('설정창을 닫아도 연결을 기다려요');
const peers = async plop => (await plop.get('/peers')).peers;
const page = async t => { await open(t, 'mac'); await t.press(s3('hpdev')); await t.sees('#wdS .s3h:text-is("기기")'); };
/// 집 컴퓨터가 내준 주소.
const address = async home => (await home.post('/internal/link/pair', { for: 'computer' })).pairing.qr;
const away = t => !t.page.url().startsWith(t.plop.url);
/// 이 PC 의 화면으로.
const back = t => t.page.goto(t.plop.url);

/// 이 PC 가 집 컴퓨터 노릇을 할 때.
async function lend(t, home) {
  await t.check('다른 컴퓨터에서 이 PC 쓰기: 누르면 하루짜리 주소가 복사되고, 다시 복사해도 같은 주소. 그만두면 못 씀', async () => {
    await page(t);
    await t.press(s3('lkfar'));
    await said(t, /주소를 복사했어요\. \d+월 \d+일 \d+:\d{2}까지 한 번/);
    const first = await copied(t);
    if (!first.startsWith('plop://pair#')) throw Error('연결 주소가 아니에요');
    const left = (await t.get('/internal/link')).pairing?.expires_in;
    if (!(left > 86340 && left <= 86400)) throw Error('새 주소의 기한이 하루가 아니에요');
    await t.sees(WAITING);
    // 첫 복사 때 남은 글을 읽지 않도록 다음 복사 완료를 기다린다.
    await t.gone('#toast.on');
    await t.press(s3('lkfar'));
    await t.sees('#toast.on:has-text("주소를 복사했어요")');
    await t.until(async () => await copied(t) === first, '다시 복사했는데 다른 주소예요');
    await t.press(s3('lkpx'));
    await t.gone(WAITING);
    const late = await home.post('/peers', { qr: first }).then(() => '', e => String(e));
    if (!late) throw Error('그만둔 주소로 들어왔어요');
  });
  await t.check('그 주소를 다른 컴퓨터의 plop 에 붙여 넣으면 그 이름이 여기 연결된 기기에 보임. 기기 화면을 나갔다 와도 주소는 그대로', async () => {
    await t.press(s3('lkfar'));
    await t.sees(WAITING);
    await t.press(s3('hpback'));
    await t.press(s3('hpdev'));
    await t.sees(WAITING);
    await t.until(async () => (await t.get('/internal/link')).relay_online, '중계에 붙지 않아요', 15);
    await home.post('/peers', { qr: await copied(t) });
    await t.sees(row(HOME), 15);
    await t.gone(WAITING);
    await t.press(s3('lkask'));
    await t.press(s3('lkgo'));
    await t.gone(row(HOME));
    await home.post(`/peers/${encodeURIComponent(HERE)}/forget`);
  });
}

async function wrong(t) {
  await t.check('엉뚱한 글이나 이 PC 의 주소를 붙여 넣으면 까닭을 말하고 연결하지 않음', async () => {
    const own = await address(t.plop);
    await t.press(s3('mcadd'));
    await t.sees(WHERE);
    for (const [text, why] of [['안녕하세요', /연결 주소가 아니에요/], [own, /이 컴퓨터의 연결 주소예요/]]) {
      if (!await t.count('#wdS form textarea')) await t.press(s3('mcadd'));
      await t.page.locator('#wdS form textarea').fill(text);
      await t.press('#wdS form button[type=submit]');
      await t.sees('#wdS [role=alert]');
      await t.sees(why);
    }
    await t.press(s3('mcx'));
    await t.sees(s3('mcadd'));
    if ((await peers(t.plop)).length) throw Error('연결된 것이 생겼어요');
  }, { fine: /POST \/peers$/ });
}

async function join_(t, home) {
  await t.check('이 PC 에서 다른 컴퓨터 쓰기: 주소를 붙여 넣으면 연결되고 이름과 열기가 보임. 다시 읽어도 그대로', async () => {
    await page(t);
    await t.press(s3('mcadd'));
    await t.page.locator('#wdS form textarea').fill(await address(home));
    await t.press('#wdS form button[type=submit]');
    await t.sees(row(HOME), 20);
    await t.reload();
    await page(t);
    await t.sees(s3('mcopen', { v: HOME }));
  });
}

async function work(t, home) {
  await t.check('화면: 연결한 컴퓨터를 새 창에서 보도록 요청하고 현재 작업실은 그대로 둠', async () => {
    const screen = s3('mcscreen', { v: HOME });
    await t.sees(screen, 20);
    // 창을 여는 지점만 대신 받아 실제 화면 공유는 시작하지 않는다. 입장 주소는 기록하지 않는다.
    await t.page.evaluate(() => {
      window.restoreOpen = window.open;
      window.open = (start, target) => ({
        location: { replace(value) {
          const u = new URL(value);
          window.askedForScreen = !start && target === '_blank' && u.hostname.endsWith('.localhost') &&
            u.pathname === '/.plop/enter' && !!u.searchParams.get('t') && u.searchParams.get('to') === '/macview/index.html';
        } },
        close() {},
      });
    });
    try {
      await t.press(screen);
      await t.until(() => t.page.evaluate(() => window.askedForScreen), '그 컴퓨터의 화면을 열지 않아요', 15);
      await t.sees(s3('mcopen', { v: HOME }));
    } finally {
      await t.page.evaluate(() => { window.open = window.restoreOpen; delete window.restoreOpen; delete window.askedForScreen; });
    }
  });
  await t.check('열기: 집 컴퓨터의 plop 이 그대로 열림. 거기 있던 스레드가 보이고, 아래에 집 컴퓨터의 이름이 보임', async () => {
    await t.press(s3('mcopen', { v: HOME }));
    await t.until(() => away(t), '집 컴퓨터의 화면으로 가지 않아요', 20);
    await t.sees(new RegExp(AT_HOME), 20);
    await t.until(async () => (await t.text('#statusbar')).includes(HOME), '아래에 이름이 보이지 않아요');
  });
  await t.check('거기서 맡기면 집 컴퓨터가 일하고, 답이 이 화면에 저절로 나타남. 이 PC 에는 아무것도 생기지 않음', async () => {
    const before = (await t.threads()).length, had = (await home.get('/threads')).threads.filter(l => l.phase === 'new').length;
    await t.write('#entry', '밖에서 맡긴 일');
    await t.keys('Enter');
    await until(async () => (await home.get('/threads')).threads.filter(l => l.phase === 'new').length > had, '집 컴퓨터가 끝내지 못했어요', 40);
    await t.until(async () => await t.count('#side-body [data-do=thread]') > had, '답이 이 화면에 나타나지 않아요', 15);
    if ((await t.threads()).length !== before) throw Error('이 PC 에도 스레드가 생겼어요');
  }, { seconds: 90 });
  await t.check('연결 상태에서도 열 수 있음: 이 PC 로 돌아와 아래 줄을 누르고 집 컴퓨터를 고름', async () => {
    await back(t);
    await t.press('#statusbar ' + does('device'));
    await t.press(does('open-place'));
    await t.until(() => away(t), '집 컴퓨터의 화면으로 가지 않아요', 20);
    await t.sees(new RegExp(AT_HOME), 20);
  });
}

async function outage(t, home) {
  await t.check('집 컴퓨터가 꺼지면 닿지 않는다고 말하고, 켜지면 저절로 그 화면으로 돌아옴', async () => {
    await home.rest();
    await t.page.reload();
    await t.sees(/켜지면 자동으로 연결돼요/, 40);
    await home.wake();
    await t.sees(new RegExp(AT_HOME), 60);
  }, { seconds: 150, fine: /안 된 요청: 502|닿지 않은 요청/ });
}

async function leave(t, home) {
  await t.check('끊기: 한 번 묻고, 취소하면 그대로. 끊으면 목록에서 사라지고 그 화면도 더 열리지 않음', async () => {
    const there = t.page.url();
    await back(t);
    await page(t);
    await t.press(s3('mcforget'));
    await t.press(s3('mcno'));
    await t.sees(s3('mcopen', { v: HOME }));
    await t.press(s3('mcforget'));
    await t.press(s3('mcgo'));
    await said(t, /연결을 끊었어요/);
    await t.gone(row(HOME));
    await t.page.goto(there).catch(e => { if (!/ERR_ABORTED/.test(e)) throw e; });   // 창은 연결하지 않은 곳으로 가지 않는다
    if (await t.count(new RegExp(AT_HOME))) throw Error('끊었는데 아직 보여요');
    await back(t);
    if ((await peers(t.plop)).length) throw Error('몸통에 아직 남아 있어요');
  }, { fine: /안 된 요청: 40\d/ });
}

async function first(t, home) {
  await t.check('처음 안내에서 바로: AI 를 연결하지 않아도 주소만 붙여 넣으면 집 컴퓨터의 plop 이 열림', async () => {
    await t.press('[data-a=go][data-v=join]');
    await t.sees('#addr');
    await t.sees(/설정 > Mac\(또는 PC\) > 기기/);
    await t.sees(WHERE);
    if (await t.count('.foot .go:not(:disabled)')) throw Error('비어 있는데 연결을 누를 수 있어요');
    await t.press('.foot [data-v=ai]');
    await t.press('[data-a=go][data-v=join]');
    await t.page.locator('#addr').fill('엉뚱한 글');
    await t.press('[data-a=join]');
    await t.sees(/연결 주소가 아니에요/);
    await t.page.locator('#addr').fill(await address(home));
    await t.press('[data-a=join]');
    await t.until(() => away(t), '집 컴퓨터의 화면으로 가지 않아요', 30);
    await t.sees(new RegExp(AT_HOME), 20);
    if (!(await t.get('/firstrun')).done_at) throw Error('안내가 끝난 것으로 남지 않았어요');
  }, { seconds: 90, fine: /POST \/peers$/ });
}
