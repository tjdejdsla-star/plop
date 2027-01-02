// 첫 배치부터 선택 표시가 버튼 너비에 끼어들지 않아야 한다.
const assert = require('node:assert/strict');
const {chromium} = require(process.env.PW || 'playwright-core');
const web = process.env.PLOP_WEB || __dirname + '/../web';
const state = {asks:[], jobs:[], done:[], worker:'idle', msgs:[], talk:[], mine:[], today:[], agents:[],
  inbox:{count:0, pending:[]}};

(async () => {
  const browser = await chromium.launch({executablePath:process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  try {
    const page = await browser.newPage({viewport:{width:390, height:844}, serviceWorkers:'block'});
    await page.addInitScript(require('./stream_fixture.cjs'), state);
    await page.addInitScript(() => {
      // 브라우저가 직접 알리는 크기 오류는 pageerror에 잡히지 않을 수 있다.
      window.layoutErrors = [];
      window.addEventListener('error', e => window.layoutErrors.push(e.message));
    });
    await page.route('**/*', route => {
      const {origin, pathname} = new URL(route.request().url());
      if (origin !== 'http://plop.test') return route.abort();
      if (pathname === '/') return route.fulfill({path:web + '/index.html'});
      if (['/i18n.js','/fonts/pretendard-variable.woff2'].includes(pathname)) return route.fulfill({path:web + pathname});
      return route.fulfill({json:pathname === '/state' ? state : {ok:true}});
    });
    await page.goto('http://plop.test/');
    await page.evaluate(() => document.fonts.ready);
    for (const width of [390, 320, 1440, 390]) {
      await page.setViewportSize({width, height:844});
      await page.waitForFunction(() => {
        const groups = [...document.querySelectorAll('.tog')].filter(t => t.offsetWidth && t.querySelector('button[aria-pressed=true]'));
        return groups.length && groups.every(t => {
          const mark = t.querySelector(':scope > .hl');
          if (!mark || getComputedStyle(mark).backgroundColor === 'rgba(0, 0, 0, 0)') return false;
          const a = mark.getBoundingClientRect(), b = t.querySelector('button[aria-pressed=true]').getBoundingClientRect();
          return ['x','y','width','height'].every(k => Math.abs(a[k] - b[k]) <= 1);
        });
      }, null, {timeout:4000});
      await page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(() => done()))));
      assert.deepEqual(await page.evaluate(() => window.layoutErrors), [], 'width ' + width);
    }
    console.log('선택 표시 위치와 화면 크기 알림 확인 완료');
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
