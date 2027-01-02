// Open the actual conversation history with an isolated stream, then reflow the same messages.
const fs = require('node:fs');
const assert = require('node:assert/strict');
const { chromium } = require(process.env.PW || 'playwright-core');
const root = process.env.PLOP_ROOT || __dirname + '/..';
const html = fs.readFileSync(process.env.PLOP_HTML || root + '/web/index.html', 'utf8');
const talk = [
  ['me', '네'],
  ['hub', '준비됐어요.'],
  ['me', '내일 비가 오면 체육 모임은 어디에서 진행할까요? 준비물도 함께 알려 주세요.'],
  ['hub', '체육관으로 옮겨서 진행해요. 준비물은 실내화와 물병이에요.']
].map(([role, text], i) => ({role, text, id: i + 11, done: true}));
const state = {worker:'idle', jobs:[], asks:[], done:[], msgs:[], talk, mine:[], today:[], agents:[], inbox:{count:0,pending:[]}};
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    args: ['--disable-background-networking']
  });
  try {
    for (const colorScheme of ['light', 'dark']) {
      const page = await browser.newPage({colorScheme, viewport:{width:390,height:880}, serviceWorkers:'block'});
      const errors = [];
      page.setDefaultTimeout(9000);
      page.on('pageerror', e => errors.push(e.message));
      await page.addInitScript(require(root + '/tests/stream_fixture.cjs'), state);
      await page.route('**/*', route => {
        const u = new URL(route.request().url()), path = u.pathname;
        if (u.origin !== 'http://plop.test') return route.abort();
        if (path === '/') return route.fulfill({contentType:'text/html', body:html});
        if (/^\/(fonts\/|sounds\/|[\w-]+\.(css|js)$)/.test(path) && fs.existsSync(root+'/web'+path))
          return route.fulfill({path:root+'/web'+path});
        const data = {'/state':state, '/threads':{threads:[]}, '/projects/cards':{projects:[]}, '/inbox':{me:[],new:[],count:0}};
        return route.fulfill({json:data[path] || {}});
      });
      await page.goto('http://plop.test/', {waitUntil:'domcontentloaded'});
      await page.waitForTimeout(700); // initial app transition
      await page.locator('#wd [data-act="talk"]:visible').first().click();
      await page.locator('#talk.on #tkLog .tk-plop').last().waitFor();
      await page.evaluate(() => document.fonts.ready);
      let previous = 390;
      for (const width of [390, 320, 1280, 390]) {
        await page.setViewportSize({width, height:880});
        if (previous > 900 && width < 900) {
          // A desktop drawer must not squeeze outgoing text to one character per line on rotation.
          const frames = await page.evaluate(async () => {
            const log = document.querySelector('#tkLog');
            const sizes = [];
            for (let n = 0; n < 8; ++n) {
              await new Promise(requestAnimationFrame);
              sizes.push([log.offsetWidth, log.querySelector(':scope > [data-id="13"]').offsetHeight]);
            }
            return sizes;
          });
          console.log("Reflow", colorScheme, JSON.stringify(frames));
          assert(frames.every(([w,h]) => w >= 300 && h < 175), JSON.stringify(frames));
        }
        previous = width;
        await page.waitForTimeout(900); // measure the final shape after the 420ms sidebar transition
        await page.waitForFunction(() => {
          const els = [...document.querySelectorAll('#tkLog > [data-id]')];
          return els.length === 4 && els.every(el => {
            if (el.classList.contains("tk-me")) return getComputedStyle(el).borderBottomRightRadius === "5px";
            const expected = Math.min(24, .36 * Math.min(el.offsetWidth, el.offsetHeight));
            return Math.abs(parseFloat(getComputedStyle(el).getPropertyValue('--plop-corner')) - expected) < .25;
          });
        });
        const rows = await page.locator('#tkLog > [data-id]').evaluateAll(els => els.map(el => {
          const c = getComputedStyle(el);
          return {sent:el.classList.contains('tk-me'), x:c.paddingLeft, y:c.paddingTop,
            r:c.borderTopLeftRadius, br:c.borderBottomRightRadius, other:[c.borderTopRightRadius,c.borderBottomLeftRadius], gap:el.offsetTop-(el.previousElementSibling?.offsetTop||0)-(el.previousElementSibling?.offsetHeight||0),
            overflow:el.scrollWidth - el.clientWidth, height:el.offsetHeight};
        }));
        assert.deepEqual(rows.map(r=>r.sent),[true,false,true,false]);
        for (const [i,b] of rows.entries()) {
          assert.equal(b.x, b.sent?'22px':'18px');
          assert.equal(b.y, b.sent?'15px':'12px');
          if (b.sent) {
            assert.equal(b.r,width<=600?'22px':'18px');
            assert.deepEqual(b.other,[b.r,b.r]);
            assert.equal(b.br,'5px');
          } else assert.notEqual(b.br,'5px');
          if (i) assert(b.gap >= 26,JSON.stringify(rows));
          assert(b.height < 175 && b.overflow < 2,JSON.stringify(rows));
        }
        assert.deepEqual(errors,[]);
        console.log('PASS',colorScheme,width,rows.map(b=>b.height));
        if (process.env.PLOP_SHOTS)
          await page.screenshot({path:process.env.PLOP_SHOTS+'/history-'+colorScheme+'-'+width+'.png'});
      }
      await page.close();
    }
  } finally { await browser.close(); }
})().catch(e=>{console.error(e);process.exitCode=1});
