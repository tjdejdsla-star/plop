// 대화 번호와 스레드 번호는 별개다. 새 대화가 도착해도 이름표는 원래 말풍선에 남아야 한다.
const fs = require('node:fs');
const assert = require('node:assert/strict');
const { chromium } = require(process.env.PW || 'playwright-core');
const root = process.env.PLOP_ROOT || __dirname + '/..';
const html = fs.readFileSync(process.env.PLOP_HTML || root + '/web/index.html', 'utf8');

async function check(browser, id) {
  const page = await browser.newPage({viewport:{width:390,height:844}, serviceWorkers:'block', locale:'ko-KR'});
  page.setDefaultTimeout(6000);
  const errors = [];
  page.on('pageerror', e => errors.push(e.message));
  const thread = {id, title:'체육 모임', phase:'done', project:'모임', updated:1792039574};
  const notice = {id:12, role:'hub', text:'맡겼어요.', done:true,
    lead:{say:`[체육 모임](plop:thread/${id})에 맡겼어요.`, body:'준비물을 정리해요.'}};
  const state = {worker:'idle', jobs:[], asks:[], done:[], msgs:[], mine:[], today:[], agents:[],
    inbox:{count:0,pending:[]}, talk:[{id:11, role:'me', text:'준비물', done:true}, notice]};
  await page.addInitScript(require('./stream_fixture.cjs'), state);
  await page.route('**/*', route => {
    const u = new URL(route.request().url()), path = u.pathname;
    if (u.origin !== 'http://plop.test') return route.abort();
    if (path === '/') return route.fulfill({contentType:'text/html', body:html});
    if (/^\/(fonts\/|sounds\/|[\w-]+\.(css|js)$)/.test(path) && fs.existsSync(root+'/web'+path))
      return route.fulfill({path:root+'/web'+path});
    const data = {'/state':state, '/threads':{threads:[thread]}, ['/threads/'+id]:{...thread,cards:3,steps:[],links:[],items:[]},
      '/projects/cards':{projects:[]}, '/inbox':{me:[],new:[],count:0}};
    return route.fulfill({json:data[path] || {}});
  });
  await page.goto('http://plop.test/', {waitUntil:'domcontentloaded'});
  await page.locator('#wd [data-act="talk"]:visible').first().click();
  await page.locator('#talk.on #tkLog').waitFor();
  state.talk = [notice, {id:13, role:'me', text:'고마워요', done:true}];
  await page.evaluate(s => window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})), state);
  const rows = page.locator('#tkLog > [data-id]');
  assert.deepEqual(await rows.evaluateAll(nodes => nodes.map(n => [n.tagName, n.dataset.id])), [['DIV','12'],['DIV','13']]);
  const chip = rows.first().locator('button.rt-th');
  assert.deepEqual(await chip.allTextContents(), ['체육 모임']);
  await chip.click();
  await page.waitForFunction(id => Number(window.plopSide.state().th) === id, id);
  assert.deepEqual(errors, []);
  await page.close();
  console.log('PASS', '대화 12 → 스레드', id);
}

(async () => {
  const browser = await chromium.launch({executablePath:process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  try {
    for (const id of [48, 12, 11]) {
      try { await check(browser, id) }
      catch (e) { console.error('스레드', id, e); process.exitCode = 1 }
    }
  } finally { await browser.close() }
})();
