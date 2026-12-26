// 영어로 쓰는 사람의 화면: 홈, 화면마다, 설정 여덟 쪽. 사람이 쓴 글 말고는 한국어가 남아 있지 않아야 하고, 단추의 글이 잘리지 않아야 한다.
import { does, nap } from '../hand.mjs';
import { open } from '../settings.mjs';

export const title = '영어 화면';
const PAGES = ['eng', 'perm', 'noti', 'look', 'use', 'memo', 'mac', 'help'];

export async function run(t) {
  await t.start();
  t.acts([{ when: '', plan: { title: 'Trip plan for two days', body: 'Trip plan', plan: ['Read', 'Make', 'Check'] }, do: [{ end: 'Summary: made a two-day plan.\n\nFiles: none' }] }]);
  await t.give('Plan a two-day trip');
  await t.post('/memos', { text: 'Buy a power strip' });
  await toEnglish(t);
  for (const [name, visit] of screens(t)) await t.check(`${name}: 한국어가 남아 있지 않고 단추의 글이 잘리지 않음`, async () => {
    await visit();
    await clean(t, name);
  }, { seconds: 40 });
  t.leave('영어로 바꾼 뒤 다시 누르기', '같은 단추를 한국어 화면에서 눌러 봤어요. 영어에서는 이름이 옮겨졌는지만 봐요', /› (Acorn|Auto|Best AI for the job|Black|Cloud island|Dark|Drop|Large|Light|Medium|Off|Pause|Per AI|Progress #|Refresh usage|Search settings|Set order|Small|Smaller at night|Turn off|Turn on|Website|White)$/);
}

async function toEnglish(t) {
  await t.check('설정에서 English 를 고르면 바로 영어가 되고, 다시 읽어도 영어', async () => {
    await open(t, 'look');
    await t.page.locator('#wdS select[data-hp=lang]').selectOption('en');
    await t.until(async () => (await t.get('/i18n')).lang === 'en', '몸통이 한국어 그대로예요');
    const home = () => t.attr('#rail ' + does('home'), 'aria-label');   // 고르면 화면을 처음부터 다시 그린다
    await t.until(async () => (await home()) === 'Home', '화면이 바로 영어로 바뀌지 않아요', 15);
    await t.reload();
    await t.until(async () => (await home()) === 'Home', '다시 읽으면 영어가 아니에요', 15);
  }, { seconds: 60 });
}

function screens(t) {
  const rail = name => () => t.press('#rail ' + does(name));
  return [
    ['홈', rail('home')], ['작업실', rail('main')], ['내 차례', rail('inbox')], ['메모', rail('memo')], ['만든 것', rail('made')], ['자동화', rail('auto')], ['기록', rail('history')],
    ['단축키 안내', rail('keys')],
    ...PAGES.map(p => [`설정 ${p}`, async () => {
      await open(t, p);
      if (await t.count('#wdS [data-s3=more][aria-expanded=false]')) await t.press('#wdS [data-s3=more]');
    }]),
  ];
}

/// 보이는 글과 이름표(aria-label, title, placeholder)에서 한국어를 찾는다. 언어 이름 "한국어" 는 어느 말에서나 그대로다.
/// 아직 그려지는 중인 빈 화면을 됐다고 하지 않게, 화면의 글이 네 번 내리 같을 때까지 본다.
async function clean(t, name) {
  let now = { left: [], all: '' }, calm = 0;
  await t.until(async () => {
    const was = now.all;
    now = await t.page.evaluate(look);
    calm = !now.left.length && now.all && now.all === was ? calm + 1 : 0;
    await nap(300);
    return calm >= 3;
  }, () => `${name}: ${now.left.slice(0, 12).join(' / ') || '화면이 가만있지 않아요'}`, 12);
}

function look() {
  const out = new Set(), KO = /[가-힣]/, all = [];
  const seen = n => { const b = n.getBoundingClientRect(), s = getComputedStyle(n); return b.width > 1 && b.height > 1 && s.visibility !== 'hidden' && s.opacity !== '0'; };
  const walk = root => {
    for (const n of root.querySelectorAll('*')) {
      if (n.shadowRoot) walk(n.shadowRoot);
      if (/^(SCRIPT|STYLE|TEMPLATE|OPTION)$/.test(n.tagName) || !seen(n)) continue;
      for (const c of n.childNodes) if (c.nodeType === 3 && c.data.trim()) {
        all.push(c.data.trim());
        if (KO.test(c.data) && c.data.trim() !== '한국어') out.add(c.data.trim());
      }
      for (const a of ['aria-label', 'title', 'placeholder']) if (KO.test(n.getAttribute(a) || '')) out.add(`[${a}] ${n.getAttribute(a)}`);
      if (n.matches('button, .s3b') && n.scrollWidth > n.clientWidth + 1 && n.innerText?.trim() && getComputedStyle(n).overflow === 'hidden' && getComputedStyle(n).textOverflow !== 'ellipsis') out.add(`잘림: ${n.innerText.trim()}`);
    }
  };
  walk(document);
  return { left: [...out], all: all.join('|') };
}
