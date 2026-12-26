// 스토어에 거는 그림을 만든다. 확장의 창은 진짜 Chromium 에 깐 진짜 확장을 찍은 것이고, 둘레의 브라우저 틀과 웹페이지만 그린 것이다.
//   NODE_PATH=$(npm root -g) node windows/store/chrome/shots.mjs <둘 폴더> [ko en]
// 스크린샷 1280×800, 작은 홍보 그림 440×280, 큰 홍보 그림 1400×560. 모두 이 크기 그대로여야 스토어가 받는다.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { opened, SIGNED } from '../../check/chrome/agree.mjs';
import { introduce } from '../../check/chrome/host.mjs';
import { serve } from '../../check/chrome/serve.mjs';
import { pack } from './pack.mjs';
import { scenes } from './scenes.mjs';

const { chromium } = createRequire(import.meta.url)('playwright');
const here = path.dirname(fileURLToPath(import.meta.url));
const [out = 'store-out', ...langs] = process.argv.slice(2);
const ID = 'bpecfmeclanlenabbpenkmefidnefmgn'; // SIGNED 의 번호
const sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
const uri = (file, type) => `data:${type};base64,${fs.readFileSync(path.join(here, file)).toString('base64')}`;
const ICON = uri('../../core/src/chrome/extension/icon-32.png', 'image/png');
const FONT = uri('../../../server/web/fonts/pretendard-variable.woff2', 'font/woff2');
const MARK = fs.readFileSync(path.join(here, '../../../site/assets/symbol-white.svg'), 'utf8');
const LOGO = fs.readFileSync(path.join(here, '../../../site/assets/logo-white.svg'), 'utf8');

const SAY = {
  ko: {
    hand: { head: '보던 페이지를<br>그대로 맡겨요', typed: '행사를 날짜별 표로 정리해 줘' },
    work: { head: '새 탭에서 일하고<br>결제 앞에서 멈춰요', who: '한봄', where: '솔숲로 12, 3층', note: '문 앞에 놓아 주세요' },
    watch: { head: '기다리던 소식은<br>대신 지켜봐요', typed: '접수 열리면 알려 줘' },
    agree: { head: '무엇이 어디로 가는지<br>먼저 보고 연결해요' },
  },
  en: {
    hand: { head: 'Hand over<br>the page you’re on', typed: 'Put the events in a table by date' },
    work: { head: 'Works in its own tabs,<br>stops before paying', who: 'Robin Hale', where: '12 Pine Street, 3F', note: 'Leave at the door' },
    watch: { head: 'Waiting for something?<br>plop keeps watch', typed: 'Let me know when sign-up opens' },
    agree: { head: 'See what’s shared,<br>then connect' },
  },
};

// ---------------------------------------------------------------- 그림의 틀
const STYLE = `@font-face{font-family:P;font-weight:45 920;src:url(${FONT})}
  *{box-sizing:border-box} body{margin:0;overflow:hidden;font-family:P;letter-spacing:-.01em;color:#1a1a1a}
  .shot{position:relative;width:1280px;height:800px;background:#f1f1f1}
  h1{position:absolute;left:64px;top:76px;margin:0;font-size:46px;line-height:58px;letter-spacing:-.03em;font-weight:640}
  .win{position:absolute;left:64px;top:228px;width:1152px;height:640px;border-radius:14px;overflow:hidden;background:#fff;box-shadow:0 0 0 1px rgb(0 0 0/10%),0 24px 60px rgb(0 0 0/12%)}
  .tabs{display:flex;align-items:flex-end;height:44px;padding:0 12px 0 84px;background:#dedede;gap:4px;font-size:13px;color:#4a4a4a}
  .dots{position:absolute;left:18px;top:16px;display:flex;gap:8px} .dots i{width:12px;height:12px;border-radius:50%;background:#bdbdbd}
  .tab{display:flex;align-items:center;height:36px;max-width:230px;padding:0 14px;border-radius:10px 10px 0 0;white-space:nowrap;overflow:hidden} .tab.on{background:#fff;color:#1a1a1a}
  .group{height:24px;margin:0 2px 6px 8px;padding:0 10px;border-radius:8px;background:#5f6368;color:#fff;line-height:24px;font-weight:500} .ours{box-shadow:inset 0 -2px #5f6368;border-radius:10px 10px 0 0}
  .bar{display:flex;align-items:center;height:46px;padding:0 14px;gap:14px;border-bottom:1px solid #e6e6e6}
  .url{flex:1;height:32px;border-radius:16px;background:#f1f1f1;padding:0 16px;font-size:14px;line-height:32px;color:#5f5f5f} .bar img{width:24px;height:24px} .bar .hit{padding:4px;border-radius:50%;background:#e4e4e4;display:flex}
  .page{display:block;width:1152px} .pop{position:absolute;right:40px;top:96px;border-radius:12px;box-shadow:0 0 0 1px rgb(0 0 0/12%),0 18px 44px rgb(0 0 0/22%)}
  .solo h1{top:50%;transform:translateY(-50%)} .solo img{position:absolute;right:88px;top:50%;width:528px;transform:translateY(-50%);border-radius:24px;box-shadow:0 24px 60px rgb(0 0 0/12%)}`;

const frame = ({ head, title, others, url, page, pop, group }) => `<style>${STYLE}</style><div class="shot"><h1>${head}</h1><div class="win"><div class="dots"><i></i><i></i><i></i></div>
  <div class="tabs">${others.map((t) => `<div class="tab">${t}</div>`).join('')}${group ? '<div class="group">plop</div>' : ''}<div class="tab on ${group ? 'ours' : ''}">${title}</div></div>
  <div class="bar"><div class="url">${url}</div><span class="${pop ? 'hit' : ''}"><img src="${ICON}"></span></div>
  <img class="page" src="${page}">${pop ? `<img class="pop" width="${pop.w}" src="${pop.src}">` : ''}</div></div>`;

const alone = ({ head, src }) => `<style>${STYLE}</style><div class="shot solo"><h1>${head}</h1><img src="${src}"></div>`;

const data = (png) => `data:image/png;base64,${png.toString('base64')}`;

async function draw(browser, html, w, h, file) {
  const p = await browser.newPage({ viewport: { width: w, height: h } });
  await p.setContent(html);
  await p.evaluate(() => document.fonts.ready);
  await p.screenshot({ path: path.join(out, file) });
  await p.close();
  console.log(file);
}

// ---------------------------------------------------------------- 진짜 확장
const site = await scenes();
const browser = await chromium.launch();
fs.mkdirSync(out, { recursive: true });

async function shoot(lang) {
  const say = SAY[lang];
  const { on, base, tell, stop } = await serve('bare', lang);
  const home = fs.mkdtempSync(path.join(os.tmpdir(), 'plop-shots-'));
  // 스토어에서 깐 것처럼 잇는다: Chrome 이 plop 을 소개하고, 동의 화면을 찍은 뒤 양쪽에서 한 번씩 누른다
  const { dir } = pack(home, SIGNED);
  const seat = path.join(dir, 'home.js');
  fs.writeFileSync(seat, fs.readFileSync(seat, 'utf8').replace('8787', String(on.port)));
  const profile = path.join(home, 'profile');
  introduce(profile, base, ID, on.data);
  const chrome = await chromium.launchPersistentContext(profile, { channel: 'chromium', headless: true, deviceScaleFactor: 2, locale: lang, env: { ...process.env, LANGUAGE: lang }, args: [`--lang=${lang}`, `--disable-extensions-except=${dir}`, `--load-extension=${dir}`, '--host-resolver-rules=MAP *.test 127.0.0.1'] });
  const link = await opened(chrome);
  const plop = await browser.newPage({ locale: lang });
  await plop.goto(`${base}/welcome/#chrome`);
  await link.setViewportSize({ width: 640, height: 640 });
  await draw(browser, alone({ head: say.agree.head, src: data(await link.locator('main').screenshot()) }), 1280, 800, `${lang}-4.png`);
  await plop.locator('.foot .go[data-v=store]:not(:disabled)').click();
  await link.locator('#go').click();
  await plop.close();
  for (let i = 0; i < 80 && !(await tell({ do: 'state' })).on; i += 1) await sleep(250);

  const open = async (name, height = 550) => {
    const p = await chrome.newPage();
    await p.setViewportSize({ width: 1152, height });
    await p.goto(`${site.url}/${lang}/${name}`);
    await p.evaluate(() => document.fonts.ready);
    return p;
  };
  /// 위쪽 단추의 창. 탭으로 열면 제 자신을 보므로 보던 탭을 정해 준다
  const popup = async (seat, typed, send) => {
    const p = await chrome.newPage();
    await p.setViewportSize({ width: 340, height: 100 });
    await p.addInitScript((url) => {
      const all = chrome.tabs.query.bind(chrome.tabs);
      chrome.tabs.query = async () => (await all({})).filter((t) => t.url === url);
    }, seat);
    await p.goto(`chrome-extension://${ID}/popup.html`);
    await p.locator('#desk').waitFor();
    await p.locator('#text').fill(typed);
    if (send) await p.locator('#text').press('Enter').then(() => p.locator('#told').waitFor());
    await p.setViewportSize({ width: 340, height: Math.ceil(await p.evaluate(() => document.body.getBoundingClientRect().height)) });
    const png = await p.screenshot();
    await p.close();
    return { w: 480, src: data(png) };
  };
  const word = lang === 'ko' ? { lib: '봄 책 축제 안내', club: '도자기 교실 신청', order: '주문서', mail: '받은편지함', cal: '일정' } : { lib: 'Spring Book Festival', club: 'Pottery class sign-up', order: 'Checkout', mail: 'Inbox', cal: 'Calendar' };

  const news = await open('news');
  await draw(browser, frame({ head: say.hand.head, title: word.lib, others: [word.mail, word.cal], url: 'library.example/spring', page: data(await news.screenshot()), pop: await popup(news.url(), say.hand.typed) }), 1280, 800, `${lang}-1.png`);

  // 일이 부르는 도구로 진짜 확장이 새 탭을 열어 적고, 결제 단추에서 막힌다
  const job = on.jobs[0];
  const tool = (d) => fetch(`${base}/internal/plop/plop_chrome`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-plop-job': job.PLOP_JOB_ID, 'x-plop-token': job.PLOP_TICKET }, body: JSON.stringify(d) }).then(async (r) => ({ code: r.status, ...(await r.json()) }));
  const { tab } = await tool({ do: 'open', url: `${site.url}/${lang}/order` });
  const items = (await tool({ do: 'read', tab })).items.split('\n');
  const ref = (what) => /\[(ref_\d+)\]/.exec(items.find((l) => l.includes(what)))[1];
  const names = lang === 'ko' ? ['받는 사람', '주소', '배송 메모', '결제하기'] : ['Recipient', 'Address', 'Delivery note', 'Pay now'];
  for (const [i, text] of [say.work.who, say.work.where, say.work.note].entries()) await tool({ do: 'fill', tab, ref: ref(names[i]), text });
  const paid = await tool({ do: 'click', tab, ref: ref(names[3]) });
  if (paid.code !== 403 || site.paid.length) throw new Error('결제 단추가 눌렸어요');
  const order = chrome.pages().find((p) => p.url().endsWith('/order'));
  await order.setViewportSize({ width: 1152, height: 550 });
  await draw(browser, frame({ head: say.work.head, title: word.order, others: [word.lib, word.club], group: true, url: 'camping.example/checkout', page: data(await order.screenshot()) }), 1280, 800, `${lang}-2.png`);

  const club = await open('club');
  await draw(browser, frame({ head: say.watch.head, title: word.club, others: [word.lib, word.mail], url: 'arts.example/pottery', page: data(await club.screenshot()), pop: await popup(club.url(), say.watch.typed, true) }), 1280, 800, `${lang}-3.png`);
  await chrome.close();
  stop();
  fs.rmSync(home, { recursive: true, force: true });
}

for (const lang of langs.length ? langs : ['ko', 'en']) await shoot(lang);

// ---------------------------------------------------------------- 홍보 그림. 나라마다 따로 걸 수 없어 글은 로고뿐이다
const promo = (w, h, logo, drops) => `<style>body{margin:0;overflow:hidden}.p{position:relative;width:${w}px;height:${h}px;background:#0c0c0c;overflow:hidden}.p svg{position:absolute}</style><div class="p">${drops}${LOGO.replace('<svg', `<svg style="left:50%;top:50%;transform:translate(-50%,-50%);width:${logo}px;height:auto"`)}</div>`;
await draw(browser, promo(440, 280, 236, ''), 440, 280, 'promo-440x280.png');
await draw(browser, promo(1400, 560, 520, ''), 1400, 560, 'promo-1400x560.png');
await browser.close();
site.close();
process.exit(0);
