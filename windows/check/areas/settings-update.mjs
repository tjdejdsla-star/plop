// 설정 › PC › 새 판과 plop 지우기. 새 판을 내주는 곳은 흉내이고(release.mjs), 리눅스에서는 지우는 프로그램도 흉내다(installed.mjs).
import { existsSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { join } from 'node:path';
import { WIN, does } from '../hand.mjs';
import { asInstalled } from '../installed.mjs';
import { releases } from '../release.mjs';
import { open, s3, said } from '../settings.mjs';

export const title = '설정 › 새 판과 지우기';
const NEW = '99.0.0';
const go = v => `[data-a=go][data-v=${v}]`;

export async function run(t) {
  const mark = asInstalled(t), site = await releases();
  try {
    await t.start({ env: { PLOP_UPDATE_API: site.api } });
    await switches(t);
    await days(t);
    await found(t, site.now);
    await broken(t, site.now);
    await removal(t, mark);
    t.cannot('새 판으로 정말 바뀌는 것', '점검하던 plop 이 바뀌어 버려요. 설치 점검(windows/installer)이 따로 봐요');
  } finally {
    site.close();
  }
}

const prefs = async t => (await t.get('/update/settings')).prefs;

async function page(t) {
  await open(t, 'mac', true);
  await t.press(s3('upsopen'));
  await t.sees('#wdS .s3h:text-is("업데이트")');
}

const sw = v => s3('upsset', { v });

/// 새 판 장의 스위치 하나를 눌러 그 꼴로. 몸통에 적히는 것까지.
async function turn(t, v, on, kept) {
  await t.press(sw(v));
  await t.same(() => t.attr(sw(v), 'aria-checked'), String(on), `스위치가 바뀌지 않아요: ${v}`);
  await t.same(async () => (await prefs(t))[v], kept, `몸통에 적히지 않았어요: ${v}`);
}

async function switches(t) {
  await t.check('새 판: 밤에 저절로 올리기와 미리 보기 판 받기를 켜고 끔. 다시 읽어도 그대로', async () => {
    await page(t);
    const was = await prefs(t), night = was.auto === 'night', beta = was.channel === 'beta';
    for (const flip of [true, false]) {
      await turn(t, 'auto', night !== flip, night !== flip ? 'night' : 'ask');
      await turn(t, 'channel', beta !== flip, beta !== flip ? 'beta' : 'stable');
      await t.reload();
      await page(t);
      await t.same(() => t.attr(sw('auto'), 'aria-checked'), String(night !== flip), '다시 읽으면 되돌아가요: 밤에 저절로');
      await t.same(() => t.attr(sw('channel'), 'aria-checked'), String(beta !== flip), '다시 읽으면 되돌아가요: 미리 보기');
    }
  }, { seconds: 120 });
  await t.check('새 판: 확인을 끄면 아래 셋이 눌리지 않고 줄에 "꺼 둠", 켜면 돌아옴', async () => {
    const off = () => t.count('#wdS [data-s3=upsset][disabled], #wdS select[data-hp=upsday][disabled]');
    await page(t);
    await turn(t, 'check', false, false);
    await t.same(off, 3, '끈 뒤에도 눌리는 것이 있어요');
    await t.reload();
    await open(t, 'mac', true);
    await t.until(async () => /꺼 둠/.test(await t.text(s3('upsopen'))), 'PC 의 줄이 꺼 두었다고 말하지 않아요');
    await page(t);
    await turn(t, 'check', true, true);
    await t.same(off, 0, '켠 뒤에도 눌리지 않아요');
  }, { seconds: 90 });
}

async function days(t) {
  await t.check('새 판: 나온 뒤 며칠 기다리기를 2일, 7일, 바로로 고르면 그대로 남음', async () => {
    const pick = '#wdS select[data-hp=upsday]';
    await page(t);
    for (const n of ['2', '7', '0']) {
      await t.page.locator(pick).selectOption(n);
      await t.same(async () => String((await prefs(t)).delay_days), n, '몸통에 적히지 않았어요');
      if (n === '2') continue;
      await t.reload();
      await page(t);
      await t.same(() => t.page.locator(pick).inputValue(), n, '다시 읽으면 되돌아가요');
    }
  }, { seconds: 90 });
}

async function found(t, now) {
  await t.check('새 판: 없으면 올리라는 줄이 없고, 나오면 PC 맨 위에 판 번호와 단추가 보임', async () => {
    now.latest = '';
    const none = await t.post('/update/check', {});
    if (!now.asked || none.can || none.latest) throw Error(`없는 새 판이 있다고 해요: ${JSON.stringify(none)}`);
    await t.reload();
    await open(t, 'mac');
    await new Promise(ok => setTimeout(ok, 1000));
    if (await t.count(s3('updgo'))) throw Error('새 판이 없는데 단추가 있어요');
    now.latest = NEW;
    await t.post('/update/check', {});
    await t.reload();
    await open(t, 'mac');
    await t.sees(s3('updgo'));
    await t.until(async () => (await t.text('#wdS')).includes(`plop 새 버전 ${NEW}`), '판 번호가 보이지 않아요');
  }, { seconds: 60 });
  await t.check('새 판: 설정의 첫 장에도 알림 줄이 있고, 업데이트를 누르면 거기서 바로 받기 시작함', async () => {
    await open(t, 'eng');
    await t.press(s3('pfix', { v: 'update:plop' }));
    await t.until(async () => (await t.get('/update')).fail, '받으려 하지 않아요', 20);   // 흉내 릴리스의 파일은 진짜가 아니라 받은 뒤 물러난다
    await t.sees(`${s3('pfix', { v: 'update:plop' })}:text-is("다시 하기")`);
  }, { seconds: 60 });
}

/// 받다가 막히면 기다리라는 말이 남지 않고, 까닭과 다시 하는 단추가 나온다.
async function broken(t, now) {
  const tries = [['other', '받은 파일이 확인 값과 다르면', /받은 파일이 릴리스와 달라요/], ['cut', '받다가 연결이 끊기면', /업데이트를 다운로드하다가 연결이 끊겼어요/], ['nosum', '확인 값이 없으면', /릴리스에 파일 확인 값이 없어요/]];
  for (const [how, when, why] of tries) await t.check(`새 판 올리기: ${when} 올리지 않고 까닭을 말함. 다시 할 수 있음`, async () => {
    const version = (await t.get('/update')).current;
    Object.assign(now, { latest: NEW, how });
    await t.post('/update/check', {});
    await open(t, 'mac');
    await t.press(s3('updgo'));
    await said(t, /업데이트를 다운로드하고 있어요/);
    await t.until(async () => why.test(await t.text('#wdS')), '까닭이 보이지 않아요', 20);
    await t.sees(s3('updgo'));
    const after = await t.get('/update'), shelf = join(t.plop.data, 'update');
    if (after.busy || after.current !== version) throw Error(`멈추지 않았어요: ${JSON.stringify(after)}`);
    const odd = existsSync(shelf) ? readdirSync(shelf).filter(n => /setup|part/.test(n)) : [];
    if (odd.length) throw Error(`버린 파일이 남아 있어요: ${odd}`);
  }, { seconds: 60 });
}

async function removal(t, mark) {
  const ask = async () => {
    await open(t, 'help');
    await t.press(s3('plopdel'));
    await t.sees(/plop 을 지울까요/);
  };
  const keep = () => t.attr('[data-a=keep]', 'aria-checked');
  await t.check('plop 지우기: 먼저 묻고, 내 자료 남겨 두기를 껐다 켤 수 있고, 취소하면 plop 으로 돌아옴', async () => {
    await ask();
    if (await keep() !== 'true') throw Error('내 자료를 지우는 쪽이 먼저 골라져 있어요');
    for (const want of ['false', 'true']) {
      await t.press('[data-a=keep]');
      await t.same(keep, want, '스위치가 바뀌지 않아요');
    }
    await t.press(go('later'));
    await t.sees('#rail ' + does('home'));
    if (mark && existsSync(mark)) throw Error('취소했는데 지우는 프로그램을 불렀어요');
  }, { seconds: 60 });
  if (WIN) return t.leave('plop 지우기의 마지막 단추', '정말 지워져요. 설치 점검(windows/installer)이 따로 봐요', /^su › go bye$/);
  for (const [want, args, name] of [['true', '/S', '내 자료를 남기고'], ['false', '/S /PURGE', '내 자료까지']]) await t.check(`plop 지우기: ${name} 지우기를 누르면 지우는 프로그램에 그대로 전함`, async () => {
    rmSync(mark, { force: true });
    await ask();
    if (want === 'false') await t.press('[data-a=keep]');
    await t.press(go('bye'));
    await t.until(() => existsSync(mark) && readFileSync(mark, 'utf8').trim() === args, () => `다르게 전했어요: ${existsSync(mark) && readFileSync(mark, 'utf8')}`, 20);
    await t.sees(/plop 을 지웠어요/);
    await t.stop();
    await t.start();   // 지워져 꺼졌으니 새로 켠다
  }, { seconds: 90, fine: /\/health/ });
}
