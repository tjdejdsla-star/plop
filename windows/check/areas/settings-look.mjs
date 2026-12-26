// 설정 › 화면 및 소리: 보기 방식, 화면 스타일, 언어, 설명 수준, 소리와 소리 종류.
import { does } from '../hand.mjs';
import { beside } from '../panel.mjs';
import { chosen, each, flips, open, pick, row, toggle } from '../settings.mjs';

export const title = '설정 › 화면 및 소리';

export async function run(t) {
  await t.start();
  await view(t);
  await style(t);
  await report(t);
  await sound(t);
  await language(t);
}

const show = async t => { await t.reload(); await open(t, 'look'); };
/// 여럿 중 하나를 고르고, 다시 읽어도 그것이 골라져 있는지 본다.
async function keeps(t, name, label) {
  await t.press(pick(name, label));
  await chosen(t, name, label);
  await show(t);
  await chosen(t, name, label);
}

async function view(t) {
  await t.check('보기 방식: 간단히는 작업실에 결과만, 자세히는 바뀐 것·파일·터미널까지 보이고 다시 읽어도 그대로', async () => {
    await t.give('제주 여행 일정 짜 줘');
    for (const [label, tabs] of [['간단히', []], ['자세히', ['changes', 'files', 'terminal']]]) {
      await open(t, 'look');
      await keeps(t, '보기 방식', label);
      await t.keys('Escape');
      await t.press('#rail ' + does('main'));
      await t.press('#tree ' + does('thread'));
      await t.sees('#messages .rc');
      await beside(t);
      if (!tabs.length) await t.gone(does('inspect-tab'));
      for (const tab of tabs) await t.sees(does('inspect-tab', { tab }));
    }
  });
}

/// 설정 창 바탕의 밝기. 0 은 검정, 255 는 하양.
const light = t => t.page.locator('.settings-pane').evaluate(e => {
  const c = document.createElement('canvas').getContext('2d');
  c.fillStyle = getComputedStyle(e).backgroundColor;
  c.fillRect(0, 0, 1, 1);
  return c.getImageData(0, 0, 1, 1).data.slice(0, 3).reduce((a, b) => a + b) / 3;
});
const bright = (t, want) => t.same(async () => await light(t) > 128, want, want ? '화면이 밝아지지 않아요' : '화면이 어두워지지 않아요');

async function style(t) {
  await t.check('화면 스타일 라이트와 다크: 누르면 바로 바뀌고 다시 읽어도 그대로', async () => {
    await show(t);
    for (const [label, want] of [['다크', false], ['라이트', true]]) {
      await t.press(pick('화면 스타일', label));
      await bright(t, want);
      await keeps(t, '화면 스타일', label);
      await bright(t, want);
    }
  });
  await t.check('화면 스타일 자동: PC 의 밝기를 따라 바뀜', async () => {
    await show(t);
    await t.press(pick('화면 스타일', '자동'));
    for (const scheme of ['dark', 'light']) {
      await t.page.emulateMedia({ colorScheme: scheme });
      await bright(t, scheme === 'light');
    }
    await t.page.emulateMedia({ colorScheme: null });
  });
}

/// 영어로 바꾼 설정에서도 단추가 그대로 듣는지 본다. 모두 처음 값으로 돌려 놓는다.
async function english(t) {
  const names = await t.page.locator('#wdS .s3g').evaluateAll(l => l.map(g => [g.closest('.s3r').querySelector('.s3n b').innerText, [...g.children].map(b => b.innerText)]));
  const group = label => names.find(([, labels]) => labels.includes(label))[0];
  for (const label of ['Dark', 'Light', 'Auto', 'Off', 'Medium']) {
    await t.press(pick(group(label), label));
    await chosen(t, group(label), label);
  }
  for (const on of ['true', 'false']) {
    await t.press(toggle('Smaller at night'));
    await t.same(() => t.attr(toggle('Smaller at night'), 'aria-checked'), on, '밤에는 작게 스위치가 바뀌지 않아요');
  }
}

async function report(t) {
  const PLACE = '작업실/여행/비용.csv';
  t.acts([{ when: '정리해 줘', do: [{ end: `정리했어요.\n\n요약: 정리했어요.\n더 알아둘 것: 표는 ${PLACE} 에 있어요.\n파일: 없음` }] }]);
  await t.check('설명 수준 셋: 고른 대로 저장되고, 더 알아둘 것에 파일 이름만·위치까지·쉬운 말로 나옴', async () => {
    for (const [label, id, want] of [['파일 이름 포함', 'mid', '비용.csv 에'], ['전체 정보', 'pro', `${PLACE} 에`], ['요약', 'easy', '표에']]) {
      await show(t);
      await keeps(t, '설명 수준', label);
      await t.same(async () => (await t.get('/report/level')).report_level, id, '몸통의 값이 달라요');
      await t.give(`${label} 로 정리해 줘`);
      await t.same(async () => (await t.get('/state')).done[0].report.more[0], `표는 ${want} 있어요.`, `${label} 의 글이 달라요`);
    }
  });
}

// ---------------------------------------------------------------- 소리
const SOUND = (t, key) => t.page.evaluate(k => JSON.parse(localStorage.getItem('plop9snd') || '{}')[k], key);
/// 이제부터 난 소리의 수를 센다.
const listen = t => t.page.evaluate(() => {
  window.heard = 0;
  const start = AudioBufferSourceNode.prototype.start;
  AudioBufferSourceNode.prototype.start = function (...a) { heard++; return start.apply(this, a); };
});
const heard = t => t.page.evaluate(() => heard);

async function sound(t) {
  await t.check('소리 크기 넷: 고른 것이 남고 다시 읽어도 그대로', async () => {
    await show(t);
    await each(t, '소리', [['보통', 'mid'], ['끔', 'off'], ['작게', 'low'], ['크게', 'high']], () => SOUND(t, 's'));
    await keeps(t, '소리', '크게');
    await keeps(t, '소리', '보통');
  });
  await t.check('소리 종류 셋: 누를 때마다 그 소리가 나고, 고른 것이 남음', async () => {
    await show(t);
    await listen(t);
    for (const label of ['도토리', '구름섬', '물방울']) {
      const before = await heard(t);
      await t.press(pick('소리 종류', label));
      await chosen(t, '소리 종류', label);
      await t.until(async () => await heard(t) > before, `${label} 소리가 나지 않아요`);
    }
    await keeps(t, '소리 종류', '구름섬');
    await keeps(t, '소리 종류', '물방울');
  });
  await t.check('소리를 끄면 소리 종류를 골라도 나지 않음', async () => {
    await show(t);
    await t.press(pick('소리', '끔'));
    await listen(t);
    await t.press(pick('소리 종류', '도토리'));
    await chosen(t, '소리 종류', '도토리');
    await t.page.waitForTimeout(1200);   // 나지 않는 것은 기다려야만 안다
    if (await heard(t)) throw Error('껐는데 소리가 났어요');
    await t.press(pick('소리 종류', '물방울'));
    await t.press(pick('소리', '보통'));
  });
  await t.check('밤에는 작게: 켜고 끄면 남고 다시 읽어도 그대로', async () => {
    await show(t);
    await flips(t, 'look', '밤에는 작게', async () => !!await SOUND(t, 'night'));
  });
}

// ---------------------------------------------------------------- 언어
async function language(t) {
  const box = name => `#wdS select[aria-label="${name}"]`;
  const lang = async () => (await t.get('/i18n')).lang;
  await t.check('언어에서 다른 언어 부탁하기: 브라우저로 부탁하는 곳이 열리고 언어는 그대로', async () => {
    await show(t);
    await t.sees(row('언어'));
    await t.outside(() => t.page.selectOption(box('언어'), '@ask'), /github\.com\/.*issues(\/|%2F)new/);
    await t.same(() => t.page.inputValue(box('언어')), 'ko', '언어가 바뀌었어요');
  });
  await t.check('언어 English 와 한국어: 고르면 화면이 그 말로 바뀌고 되돌아옴', async () => {
    await show(t);
    await t.page.selectOption(box('언어'), 'en');
    await t.until(async () => await lang() === 'en', '몸통의 언어가 그대로예요');
    await t.sees(box('Language'), 20);   // 화면을 새로 읽어도 보던 설정이 그대로 열려 있다
    await english(t);
    await t.page.selectOption(box('Language'), 'ko');
    await t.until(async () => await lang() === 'ko', '몸통의 언어가 돌아오지 않아요');
    await t.sees(box('언어'), 20);
  });
}
