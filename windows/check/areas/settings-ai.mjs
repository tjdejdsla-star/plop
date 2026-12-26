// 설정 › AI 와 사용량: 쓸 AI, 계정 더하기·로그인·키 넣기·고르기·빼기, 더 보기의 고르는 법과 역할, 사용량 새로 고침.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { chosen, more, open, pick, row } from '../settings.mjs';

export const title = '설정 › AI 와 사용량';

export async function run(t) {
  await t.start();
  await missing(t);
  await sheet(t);
  await account(t);
  await keyed(t);
  await t.stop();
  await t.start({ env: { CLAUDE_CONFIG_DIR: join(t.plop.box, 'claude-home') } });   // 자료 폴더를 옮겨 로그인이 풀린 사람의 plop
  await signedOut(t);
  await t.stop();
  // Codex 와 Gemini 도 이 PC 에 있고 로그인한 사람의 plop. 셋 다 acted.py 가 로그인을 답하지만, 일은 Claude 노릇만 할 수 있어 여기서는 맡기지 않는다
  const actor = t.plop.own().PLOP_CLAUDE;
  await t.start({ env: { PLOP_CODEX: actor, PLOP_AGY: actor } });
  await engines(t);
  await deeper(t);
  await parts(t);
  await usage(t);
}

const show = async t => { await t.reload(); await open(t, 'eng'); };
const use = id => `#wdS [data-s3=use][data-v=${id}]`;
const act = (name, id = '') => `#wdS [data-account=${name}]` + (id && `[data-id="${id}"]`);
const SHEET = '#wdS .acct-sheet';
async function signedOut(t) {
  await t.check('로그인이 풀린 Claude: 계정에 로그인 단추가 있고, 누르면 로그인 창이 열리고 마치면 그 줄이 사라짐', async () => {
    await show(t);
    await more(t);
    await t.press(act('login', 'claude'));
    await t.until(async () => { await t.press(act('refresh')); return !await t.count(act('login', 'claude')); }, '로그인을 마쳤는데 단추가 남아 있어요', 30);
  });
}

/// 로그인 대신 Google AI Studio 의 키로 쓰는 Gemini. 키가 맞는지는 처음 일을 맡길 때 Google 이 답한다.
async function keyed(t) {
  const NAME = '키로 쓰는 것', KEY = 'AIza-check-key', mine = `#wdS .account-row:has-text("${NAME}")`;
  await t.check('Gemini 를 API 키로 더하기: 키를 넣어야 등록할 수 있고, 등록하면 목록과 역할에 들어감. 키는 설정에 남지 않음', async () => {
    await show(t);
    await t.press(act('add'));
    await t.press(`${SHEET} .acct-kind[data-id=gemini]`);
    await t.press(act('next'));
    await t.press(act('auth', 'api_key'));
    if (!await t.find(`${SHEET} [type=submit]`).isDisabled()) throw Error('키를 넣지 않았는데 등록할 수 있어요');
    await t.outside(() => t.press(`${SHEET} a:text-is("키 발급")`), /aistudio\.google\.com\/apikey/);
    await t.outside(() => t.press(`${SHEET} a:text-is("공식 요금표")`), /ai\.google\.dev\/gemini-api\/docs\/pricing/);
    await t.write(`${SHEET} input[name=label]`, NAME);
    await t.write(`${SHEET} input[name=api_key]`, KEY);
    await t.press(`${SHEET} [type=submit]`);
    await t.gone(SHEET, 20);
    await t.sees(`${mine} >> text=API 키 저장됨`, 20);
    if (!(await roles(t)).work.includes('gemini-api')) throw Error('맡을 일에 들어가지 않았어요');
    if (readFileSync(join(t.plop.data, 'config.json'), 'utf8').includes(KEY)) throw Error('설정 파일에 키가 그대로 적혔어요');
  }, { seconds: 90 });
  await t.check('키가 틀렸거나 Google 에 닿지 않을 때: 연결되지 않았다고만 하고, 눌러도 할 것이 없는 연결 단추는 없음', async () => {
    await show(t);
    await t.until(async () => /연결 안 됨/.test(await t.text(row(NAME))), '연결되지 않았다는 말이 없어요', 20);
    if (await t.count('#wdS [data-s3=conn][data-v=gemini-api]')) throw Error('로그인이 없는 계정에 연결 단추가 있어요');
  });
  await t.check('키로 더한 계정 빼기: 목록과 역할에서 사라짐', async () => {
    await show(t);
    await t.press(`${mine} [data-account=ask]`);
    await t.press(`${mine} [data-account=remove]`);
    await t.gone(mine, 20);
    if ((await roles(t)).work.includes('gemini-api')) throw Error('맡을 일에 남아 있어요');
  });
}

/// 역할마다 맡는 AI 의 이름: { work: ['claude', …], … }
const roles = async t => Object.fromEntries(Object.entries((await t.get('/engines')).roles).map(([k, l]) => [k, l.map(r => r.engine ?? String(r).split(':')[0])]));
async function missing(t) {
  await t.check('이 PC 에 없는 AI: Gemini 와 Codex 는 설치 단추가 있고, 하나뿐인 Claude 는 끌 수 없음', async () => {
    await show(t);
    for (const id of ['gemini', 'codex']) await t.sees(`#wdS [data-s3=conn][data-v=${id}][data-do=install]:text-is("설치")`, 20);
    await t.press(use('claude'));
    await t.sees(/역할마다 AI 가 하나는 있어야 해요/);
    await t.same(() => t.attr(use('claude'), 'aria-checked'), 'true', '하나뿐인 AI 가 꺼졌어요');
  });
  await t.check('없는 AI 는 계정 목록에 나오지 않음: 할 수 없는 로그인을 권하지 않음', async () => {
    await show(t);
    await t.sees(act('add'));
    if (await t.count(act('login', 'gemini'))) throw Error('깔지 않은 Gemini 에 로그인 단추가 있어요');
  });
  t.leave('AI 의 설치·로그인 단추', '누르면 그 회사의 설치 파일을 받아 이 PC 에 정말로 깔아요. 설치 순서는 windows/core 의 시험이 봐요', /› (install|login|ai) (claude|codex|gemini)$/);
  t.leave('GitHub 의 연결 단추', '누르면 진짜 GitHub 에 로그인 코드를 받으러 가요. 코드를 알아듣는지는 windows/core 의 시험이 봐요', /› linkgit$/);
}

async function engines(t) {
  for (const [id, name] of [['gemini', 'Gemini'], ['codex', 'Codex']]) {
    await t.check(`쓸 AI: ${name} 를 끄면 모든 역할에서 빠지고 켜면 다시 들어가며, 다시 읽어도 그대로`, async () => {
      await show(t);
      await t.sees(use(id), 20);
      for (let n = 0; n < 2; n++) {
        const want = await t.attr(use(id), 'aria-checked') !== 'true';
        await t.press(use(id));
        await t.same(async () => Object.values(await roles(t)).some(l => l.includes(id)), want, `${id} 를 ${want ? '켰는데 맡은 역할이 없어요' : '껐는데 역할에 남았어요'}`);
        await show(t);
        await t.same(() => t.attr(use(id), 'aria-checked'), String(want), `다시 읽으니 ${id} 스위치가 되돌아갔어요`);
      }
    });
  }
}

async function sheet(t) {
  const start = async () => { await t.press(act('add')); await t.sees(SHEET); };
  await t.check('계정 더하기 창: 고르기 전에는 다음을 누를 수 없고, 넷을 고르고, 이전으로 돌아오고, 취소·Esc·바깥 누르기로 닫힘', async () => {
    await show(t);
    await start();
    if (!await t.find(act('next')).isDisabled()) throw Error('고르지 않았는데 다음이 눌려요');
    for (const id of ['claude', 'codex', 'gemini', 'google']) {
      await t.press(`${SHEET} .acct-kind[data-id=${id}]`);
      await t.same(() => t.attr(`${SHEET} .acct-kind[data-id=${id}]`, 'aria-pressed'), 'true', `${id} 가 골라지지 않아요`);
      await t.press(act('next'));
      await t.sees(`${SHEET}[data-step="2"] input[name=label]`);
      await t.same(() => t.count(`${SHEET} .acct-auth`), id === 'gemini' ? 1 : 0, 'API 키로 더하는 칸은 Gemini 에만 있어요');
      await t.press(act('back'));
      await t.sees(`${SHEET}[data-step="1"]`);
    }
    for (const close of [() => t.press(`${SHEET} [data-account=cancel]`), () => t.keys('Escape'), () => t.press('#wdS .acct-scrim', { position: { x: 8, y: 8 } })]) {
      if (!await t.count(SHEET)) await start();
      await close();
      await t.gone(SHEET);
    }
  });
}

async function account(t) {
  const NAME = '업무용', mine = `#wdS .account-row:has-text("${NAME}")`;
  const add = async label => {
    await t.press(act('add'));
    await t.press(`${SHEET} .acct-kind[data-id=claude]`);
    await t.press(act('next'));
    await t.write(`${SHEET} input[name=label]`, label);
    await t.press(`${SHEET} [type=submit]`);
  };
  await t.check('계정 더하기: 별칭을 적고 추가하면 로그인 창을 열고, 로그인을 마치면 목록에서 고를 수 있음', async () => {
    await show(t);
    await add(NAME);
    await t.gone(SHEET, 20);
    await t.sees(mine, 20);
    await more(t);
    await t.until(async () => { await t.press(act('refresh')); return t.count(`${mine} [data-account=select]`); }, '로그인을 마쳤는데 고르는 단추가 없어요', 30);
  });
  await t.check('같은 별칭으로 또 더하기: 까닭을 알리고 창은 그대로', async () => {
    await show(t);
    await add(NAME);
    await t.sees(`${SHEET} >> text=같은 이름의 계정이 있어요`);
    await t.keys('Escape');
    await t.gone(SHEET);
  }, { fine: /engines\/accounts/ });
  await t.check('이걸로 쓰기: 다음 일부터 그 계정으로 일하고 다시 읽어도 쓰는 중', async () => {
    await show(t);
    await t.press(`${mine} [data-account=select]`);
    await t.sees(`${mine} >> text=쓰는 중`, 20);
    await show(t);
    await t.sees(`${mine} >> text=쓰는 중`, 20);
    await t.keys('Escape');
    await t.give('장보기 목록 만들어 줘');
    await t.same(() => t.told('work').at(-1).account, 'claude-2', '더한 계정이 아니라 다른 계정으로 일했어요');
  });
  await t.check('쓸 AI 의 더한 계정: 끄면 모든 역할에서 빠지고 켜면 다시 들어감', async () => {
    await show(t);
    await t.press(act('select', 'claude'));   // 하나뿐인 AI 는 끌 수 없어, 본래 계정도 쓰게 한 뒤에 본다
    await t.until(async () => Object.values(await roles(t)).every(l => l.includes('claude')), '본래 계정이 들어가지 않아요');
    await show(t);
    const was = await t.attr(use('claude-2'), 'aria-checked');
    for (const want of [String(was !== 'true'), was]) {
      await t.press(use('claude-2'));
      await t.same(() => t.attr(use('claude-2'), 'aria-checked'), want, '스위치가 바뀌지 않아요');
      await t.same(async () => String(Object.values(await roles(t)).some(l => l.includes('claude-2'))), want, '역할에 닿지 않아요');
    }
    await more(t);
    const part = '#wdS [role=switch][data-px][aria-label^="업무용"]', lit = () => t.attr(part, 'aria-checked'), had = await lit();
    for (const want of [String(had !== 'true'), had]) {
      await t.press(part);
      await t.same(lit, want, '역할 하나의 스위치가 바뀌지 않아요');
    }
    await t.press(act('select', 'claude-2'));
    await t.sees(`${mine} >> text=쓰는 중`, 20);
  });
  await t.check('쓰는 중인 계정 빼기: 맡을 계정이 없어진다고 알리고 그대로 둠', async () => {
    await show(t);
    await t.press(`${mine} [data-account=ask]`);
    await t.press(`${mine} [data-account=remove]`);
    await t.sees(/이 역할을 맡을 다른 계정으로 먼저 전환해 주세요/);
    await t.sees(mine);
  }, { fine: /engines\/accounts\/claude-2\/remove/ });
  await t.check('계정 빼기: 본래 계정으로 돌린 뒤, 되묻고, 취소하면 남고, 빼면 사라짐', async () => {
    await show(t);
    await t.press(act('select', 'claude'));
    await t.sees(`${mine} [data-account=select]`, 20);
    await t.press(`${mine} [data-account=ask]`);
    await t.press(`${mine} [data-account=cancel]`);
    await t.press(`${mine} [data-account=ask]`);
    await t.press(`${mine} [data-account=remove]`);
    await t.gone(mine, 20);
    await t.same(async () => { const r = Object.values(await roles(t)).flat(); return !r.includes('claude-2') && r.includes('claude'); }, true, '뺀 계정이 역할에 남았거나 본래 계정이 빠졌어요');
    await show(t);
    await t.gone(mine);
  });
}

async function deeper(t) {
  const route = key => async () => (await t.get('/engines')).route[key];
  const deep = async () => { await show(t); await more(t); };
  await t.check('지금 찾기: 이 PC 의 AI 를 다시 찾아 몇 개인지 알림', async () => {
    await deep();
    await t.press('#wdS [data-s3=scan]');
    await t.sees(/AI 3개를 찾았어요/, 30);
  });
  await t.check('고르는 법과 한도 아끼기: 고른 대로 저장되고 다시 읽어도 그대로', async () => {
    await deep();
    for (const [name, key, choices] of [
      ['한도 아끼기', 'save', [['끔', 'quality'], ['많이', 'save'], ['균형', 'balance']]],
      ['고르는 법', 'mode', [['가장 잘할 AI', 'best'], ['정한 순서', 'order']]],
    ]) for (const [label, want] of choices) {
      await t.press(pick(name, label));
      await t.same(route(key), want, `${name} 이(가) 저장되지 않아요`);
      await deep();
      await chosen(t, name, label);
    }
  });
  await t.check('역할마다의 순서: 위로를 누르면 순서가 바뀌고, 고르는 법을 되돌릴 수 있음', async () => {
    await show(t);
    if (await t.attr(use('codex'), 'aria-checked') !== 'true') await t.press(use('codex'));   // 둘째 줄이 있어야 위로가 있다
    await t.same(async () => Object.values(await roles(t)).every(l => l.includes('codex')), true, 'Codex 가 켜지지 않아요');
    await deep();
    const work = async () => (await roles(t)).worker ?? Object.values(await roles(t))[0];
    const before = await work();
    await t.press('#wdS button:text-is("위로")');
    await t.until(async () => (await work()).join() !== before.join() || JSON.stringify(await roles(t)) !== JSON.stringify(before), '순서가 바뀌지 않아요');
    await deep();
    await t.press(pick('고르는 법', '가장 잘할 AI'));
    await t.same(route('mode'), 'best', '되돌아오지 않아요');
  });
}

/// 더 보기의 역할마다의 스위치. 켠 것이 위로 올라와 차례가 바뀌고, 끄면 이름에서 모델이 빠지므로 칸의 이름과 AI 이름의 첫 낱말로 찾는다.
async function parts(t) {
  await t.check('역할마다의 AI 스위치: 하나씩 끄고 켜면 그 역할에만 닿고, 다시 읽어도 그대로', async () => {
    await show(t);
    await more(t);
    const list = await t.page.locator('#wdS [role=switch][data-px]').evaluateAll(all => all.map(e => [e.closest('.s3x').previousElementSibling.textContent, e.getAttribute('aria-label')]));
    if (list.length < 6) throw Error('역할마다의 스위치가 모자라요: ' + list);
    for (const [part, name] of list) {
      const one = `#wdS .s3t:text-is("${part}") + .s3x [role=switch][aria-label^="${name.split(' ')[0]}"]`, lit = () => t.attr(one, 'aria-checked');
      const was = await lit(), before = await roles(t);
      await t.press(one);
      await t.until(async () => await lit() !== was, `${part} 의 ${name} 스위치가 그대로예요`);
      const changed = async () => { const now = await roles(t); return Object.keys(now).filter(k => now[k].join() !== before[k].join()).length; };
      await t.same(changed, 1, `${part} 의 ${name} 을 눌렀는데 바뀐 역할의 수가 달라요`);
      await t.press(one);
      await t.until(async () => await lit() === was, `${part} 의 ${name} 스위치가 되돌아오지 않아요`);
      await t.sees(`#wdS .s3t:text-is("${part}") + .s3x [role=switch][aria-label="${name}"]`);   // 쓰던 모델 그대로
    }
  }, { seconds: 90 });
}

async function usage(t) {
  await t.check('사용량 새로 고침: 누르면 다시 받아 오고 화면이 그대로 읽힘', async () => {
    await t.reload();
    await open(t, 'use');
    const asked = t.page.waitForResponse(r => /usage/.test(r.url()) && r.request().method() === 'POST' || /usage/.test(r.url()), { timeout: 20000 });
    await t.press('#wdS [aria-label="사용량 새로 고침"]');
    if (!(await asked).ok()) throw Error('사용량을 다시 받지 못했어요');
    await t.sees('#wdS h1:text-is("사용량")');
  });
}
