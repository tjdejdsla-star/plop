// 설정 창과 설정 › 권한의 고르는 것: 열고 닫기, 찾기, 단계, 종류마다, AI 마다. 고른 것이 일에 먹는지는 settings-permission-work.mjs 가 본다.
import { does } from '../hand.mjs';
import { open, PAGES, PANE, permit as set, row } from '../settings.mjs';

export const title = '설정 › 권한';
const LEVELS = '#pmBox [role=radio]';
const level = name => `${LEVELS}:has(b:text-is("${name}"))`;
const WARN = '#pmBox .s3w';

export async function run(t) {
  await t.start();
  await pane(t);
  await find(t);
  await levels(t);
  await kinds(t);
  await engines(t);
}

const value = t => t.get('/permissions');
const levelIs = (t, want) => t.same(async () => (await value(t)).level, want, '몸통의 단계가 달라요');
const checked = (t, name) => t.same(() => t.page.locator(`${LEVELS}[aria-checked=true] b`).allInnerTexts().then(l => l.map(s => s.trim()).join()), name, '고른 단계의 표시가 달라요');

// ---------------------------------------------------------------- 창
async function pane(t) {
  await t.check('왼쪽 아래 설정: 누르면 설정이 AI 부터 열림', async () => {
    await t.press('#rail ' + does('preferences'));
    await t.sees(PANE);
    await t.sees('#wdS h1:text-is("AI")');
  });
  await t.check('설정의 왼쪽 줄 여덟: 누르면 그 장으로 바뀜', async () => {
    for (const [key, name] of Object.entries(PAGES)) {
      await open(t, key);
      await t.same(() => t.page.locator('[data-act=gs][aria-current=page]').allInnerTexts().then(l => l.join().trim()), name, '고른 줄의 표시가 달라요');
    }
  });
  await t.check('설정 닫기: ×, Esc, 창 밖을 누르면 닫히고 Ctrl+, 로 다시 열림', async () => {
    const closes = [() => t.press('.settings-rail [data-act=setback]'), () => t.keys('Escape'), () => t.page.mouse.click(20, 400)];
    for (const close of closes) {
      if (!await t.count(PANE)) await t.keys('Control+,');
      await t.sees(PANE);
      await close();
      await t.gone(PANE);
    }
  });
}

async function find(t) {
  await t.check('설정 찾기: 쓰면 맞는 것만 나오고, 누르면 그 장으로 감', async () => {
    await open(t, 'perm');
    await t.keys('Control+k');
    await t.page.keyboard.type('조용한');
    await t.sees('.settings-rail .s3fr button:has-text("조용한 시간")');
    await t.same(() => t.count('.settings-rail .s3fr button'), 1, '맞지 않는 것도 나와요');
    await t.press('.settings-rail .s3fr button');
    await t.sees('#wdS h1:text-is("알림")');
    await t.sees(row('조용한 시간'));
  });
  await t.check('설정 찾기: 없는 것을 쓰면 없다고 하고, 지우면 목록이 돌아옴', async () => {
    await open(t, 'perm').catch(() => {});
    await t.write('.settings-rail .s3find', '코끼리');
    await t.gone('[data-act=gs]');
    await t.sees('.settings-rail .s3fr >> text=/없/');
    await t.write('.settings-rail .s3find', '');
    await t.sees('[data-act=gs][data-v=perm]');
  });
  await t.check('설정 찾기: 나오는 것은 모두 그 장에 정말 있음', async () => {
    const lost = [];
    for (const [key, { page, label }] of await everySetting(t)) {
      await t.write(FIND, label);
      await t.press(`${HITS}[data-l="${label}"]`);
      await t.sees(`#wdS h1:text-is("${PAGES[page]}")`);
      const there = `#wdS :text("${label}"), #wdS [aria-label="${label}"]`;
      if (!await t.until(() => t.count(there), '', 2).catch(() => 0)) lost.push(key);
    }
    if (lost.length) throw Error(`찾기에는 나오는데 그 장에 없어요: ${lost.join(', ')}`);
  }, { seconds: 90 });
}

const FIND = '.settings-rail .s3find', HITS = '.settings-rail .s3fi';
/// 찾기가 내놓는 것을 모두 모은다. 한 번에 여덟까지만 보여서 여러 말로 찾는다.
async function everySetting(t) {
  const all = new Map();
  for (const word of ['권한', '접근', '화면', '자동', '파일', 'ai', '계정', 'google', '사용량', '보기', '결과', '소리', '밤', '일', '소식', '알림', '잠', '기기', '멈추', '키', '할', '안내', '의견']) {
    await t.write(FIND, word);
    for (const b of await t.find(HITS).all()) {
      const page = await b.getAttribute('data-v'), label = await b.getAttribute('data-l');
      all.set(`${PAGES[page]} › ${label}`, { page, label });
    }
  }
  return all;
}

// ---------------------------------------------------------------- 단계
async function levels(t) {
  await t.check('권한 단계 Manual: 누르면 바로 바뀌고, 다시 열어도 그대로', async () => {
    await set(t, { level: 'basic' });
    await open(t, 'perm');
    await checked(t, 'Basic');
    await t.press(level('Manual'));
    await checked(t, 'Manual');
    await levelIs(t, 'manual');
    await t.reload();
    await open(t, 'perm');
    await checked(t, 'Manual');
  });
  for (const [name, id] of [['Auto', 'auto'], ['Super', 'super']]) {
    await t.check(`권한 단계 ${name}: 한 번 더 묻고, 취소하면 그대로, 켜기를 누르면 바뀜`, async () => {
      await set(t, { level: 'basic' });
      await open(t, 'perm');
      await t.press(level(name));
      await t.sees(`${WARN} >> text=${name} 를 켤까요?`);
      await t.press(`${WARN} button:text-is("취소")`);
      await t.gone(WARN);
      await levelIs(t, 'basic');
      await t.press(level(name));
      await t.press(`${WARN} button:text-is("켜기")`);
      await t.gone(WARN);
      await checked(t, name);
      await levelIs(t, id);
      await t.reload();
      await open(t, 'perm');
      await checked(t, name);
    });
  }
  await t.check('권한 단계 Basic: Super 에서 누르면 묻지 않고 바로 내려옴', async () => {
    await set(t, { level: 'super' });
    await open(t, 'perm');
    await t.press(level('Basic'));
    await checked(t, 'Basic');
    await levelIs(t, 'basic');
  });
}

// ---------------------------------------------------------------- 종류마다(Manual)
async function kinds(t) {
  await t.check('Manual 의 종류마다 정하는 칸: 모든 칸의 모든 보기가 그대로 저장됨', async () => {
    await set(t, { level: 'manual' });
    await open(t, 'perm');
    const names = await t.page.locator('#pmBox select').evaluateAll(l => l.map(s => s.getAttribute('aria-label')));
    if (names.length !== (await value(t)).items.length) throw Error(`칸이 ${names.length} 개뿐이에요`);
    for (const name of names) {
      const box = `#pmBox select[aria-label="${name}"]`;
      for (const [want] of await options(t, box)) {
        await t.page.selectOption(box, want);
        await t.same(async () => (await value(t)).items.find(i => i.label === name).mode, want, `${name} 이(가) 저장되지 않아요`);
        await t.same(() => t.page.inputValue(box), want, `${name} 칸의 보기가 되돌아갔어요`);
      }
    }
  }, { seconds: 110 });
  await t.check('Manual 의 모두 plop 기본값으로: 누르면 모두 처음 값이 되고 단추가 사라짐', async () => {
    await set(t, { level: 'manual', modes: { command: 'block', web: 'ask' } });
    await open(t, 'perm');
    await t.press('#pmBox button:has-text("모두 plop 기본값으로")');
    await t.gone('#pmBox button:has-text("모두 plop 기본값으로")');
    await t.until(async () => (await value(t)).items.every(i => i.mode === i.default), '기본값이 되지 않은 것이 있어요');
  });
}

const options = (t, box) => t.page.locator(`${box} option:not([disabled])`).evaluateAll(l => l.map(o => [o.value, o.textContent.trim()]));

// ---------------------------------------------------------------- AI 마다
async function engines(t) {
  const box = '#pmBox select[aria-label="Claude 권한"]';
  const own = async () => (await value(t)).level_engines.claude || 'base';
  const openMore = async () => {
    await open(t, 'perm');
    if (!await t.count(box)) await t.press('#pmBox .s3mo');
    await t.sees(box);
  };
  await t.check('AI 마다: 펼치면 AI 가 나오고, 다시 누르면 접힘', async () => {
    await set(t, { level: 'basic' });
    await openMore();
    await t.press('#pmBox .s3mo');
    await t.gone(box);
  });
  await t.check('AI 마다의 권한: 모든 보기를 골라 저장되고, Auto 와 Super 는 한 번 더 물음', async () => {
    await openMore();
    for (const [want, name] of (await options(t, box)).reverse()) {
      await t.page.selectOption(box, want);
      if (['auto', 'super'].includes(want)) {
        await t.sees(`${WARN} >> text=${name} 를 켤까요?`);
        await t.press(`${WARN} button:text-is("켜기")`);
      }
      await t.same(own, want, `Claude 의 권한이 ${name} 으로 저장되지 않아요`);
      await t.same(() => t.page.inputValue(box), want, `${name} 을 골랐는데 칸이 달라요`);
    }
  });
  await t.check('AI 마다에서 Super 를 고르다 취소: 고르기 앞의 것으로 돌아감', async () => {
    await openMore();
    await t.page.selectOption(box, 'super');
    await t.press(`${WARN} button:text-is("취소")`);
    await t.gone(WARN);
    await t.same(() => t.page.inputValue(box), 'base', '취소했는데 칸이 Super 로 남아 있어요');
    await t.same(own, 'base', '취소했는데 저장됐어요');
  });
}
