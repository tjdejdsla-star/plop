// Adding a Google account from both dialogs: waiting, reopening, failing, retrying, partial consent and linking again.
// Run by direct_http_test.py --browser. Google is stubbed and nothing leaves this computer.
'use strict';
const {chromium}=require(process.env.PW||'playwright-core');
const assert=require('node:assert/strict'),path=require('node:path'),fs=require('node:fs');
const [root,stale]=process.argv.slice(2);
if(!/^http:\/\/127\.0\.0\.1:\d+$/.test(root))throw Error('Use an isolated local server');
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking','--use-mock-keychain']});
 try{
  const ctx=await b.newContext({locale:'ko-KR',viewport:{width:1280,height:860},deviceScaleFactor:process.env.SHOTS?2:1,reducedMotion:'reduce'});
  const errors=[],shots=process.env.SHOTS;
  ctx.on('page',p=>p.on('pageerror',e=>errors.push(e.message)));
  const fixture={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],
    inbox:{count:0,pending:[]},report_level:'mid',notice:{sound:'all',done:'away',span:'22:00-07:00'}};
  await ctx.route('**/*',r=>{
    const u=new URL(r.request().url()),k=u.pathname;
    if(u.origin==='https://accounts.google.com')return r.fulfill({contentType:'text/html',body:'<title>Stub</title>'});
    if(u.origin!==root)return r.abort();
    if(k.startsWith('/internal/direct')||k==='/engines/accounts')return r.continue();
    if(k==='/'||k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')
      return r.fulfill({path:path.join(__dirname,'../web',k==='/'?'index.html':k)});
    return r.fulfill({json:k==='/state'?fixture:k==='/engines'?{engines:[{name:'codex',ok:true}]}:{ok:true}});
  });
  // Press a button that opens the Google window, then return its page.
  const opens=async(page,button)=>{
    const [tab]=await Promise.all([ctx.waitForEvent('page'),button.click()]);
    await tab.waitForURL(/accounts\.google\.com/);
    return tab;
  };
  const answer=async(tab,params)=>{
    const u=new URL(tab.url()).searchParams;
    await fetch(u.get('redirect_uri')+'?'+new URLSearchParams({state:u.get('state'),...params}));
    await tab.close();
  };
  const wake=page=>page.evaluate(()=>window.dispatchEvent(new Event('focus')));   // what returning to the window does
  const snap=async(page,name)=>{if(shots){await page.waitForTimeout(250);await page.screenshot({path:path.join(shots,name+'.png')});}};
  const see=(loc,text)=>loc.filter({hasText:text}).first().waitFor({timeout:6000});

  // 1. The account list in settings.
  const app=await ctx.newPage();
  app.setDefaultTimeout(6500);
  await app.addInitScript(require('./stream_fixture.cjs'),fixture);
  await app.addInitScript(()=>{localStorage.plopSetG='eng';localStorage.plop9snd=JSON.stringify({s:'off',pk:'gpt',ri:1,c5:1});});
  await app.goto(root+'/',{waitUntil:'domcontentloaded'});
  await app.waitForFunction(()=>window.plopWide?.state().on);
  await app.locator('#wd .dr [data-act=legacy][data-v=set]').click();
  const host=app.locator('#wdS'),sheet=host.locator('.acct-sheet'),say=sheet.locator('[data-gw=say]'),go=sheet.locator('[data-gw=go]');
  const form=async()=>{
    await host.locator('[data-account=add]').click();
    await sheet.locator('[data-account=kind][data-id=google]').click();
    if(await sheet.locator('[data-account=next]').isVisible())await sheet.locator('[data-account=next]').click();
    await sheet.locator('[type=submit]').waitFor();
  };
  await form();
  let tab=await opens(app,sheet.locator('[type=submit]'));
  await see(say,'브라우저에서 Google 로그인을 마쳐 주세요.');
  assert.equal(await go.textContent(),'다시 열기');
  await sheet.locator('[data-gw=help]').click();
  assert.equal(await sheet.locator('[data-gw=blocked] a').getAttribute('href'),'https://console.cloud.google.com/auth/audience');
  await snap(app,'1-waiting');
  await host.locator('.acct-scrim').click({position:{x:4,y:4}});
  assert(await sheet.isVisible(),'a click outside must not drop the sign-in');
  // Closing the Google window and opening it again keeps the same attempt.
  const first=tab.url(); await tab.close();
  tab=await opens(app,go);
  assert.equal(tab.url(),first);
  await answer(tab,{error:'access_denied'}); await wake(app);
  await see(say,'Google 연결을 취소했어요.');
  assert.equal(await go.textContent(),'다시 시도');
  tab=await opens(app,go);
  await see(say,'브라우저에서');
  await answer(tab,{code:'one-none'}); await wake(app);
  await see(say,'Google 화면에서 Gmail·Drive 항목에 체크해 주세요.');
  await snap(app,'2-failed');
  tab=await opens(app,go);
  await answer(tab,{code:'one-mail'});   // no wake: the regular check must notice
  await sheet.waitFor({state:'hidden'});
  await see(host.locator('.account-panel'),'Drive는 허용하지 않아 메일만 연결했어요.');
  await see(host.locator('.account-row'),'one@example.invalid');
  await form();
  tab=await opens(app,sheet.locator('[type=submit]'));
  await answer(tab,{code:'one-mail drive'}); await wake(app);
  await sheet.waitFor({state:'hidden'});
  await see(host.locator('.account-panel'),'이미 연결된 계정이라 새로 고쳤어요.');
  await form();
  tab=await opens(app,sheet.locator('[type=submit]'));
  await answer(tab,{code:'two-mail drive'}); await wake(app);
  await see(host.locator('.account-row'),'two@example.invalid');
  await snap(app,'3-list');
  // Escape drops the attempt and a later answer changes nothing.
  await form();
  tab=await opens(app,sheet.locator('[type=submit]'));
  await see(say,'브라우저에서');
  await app.keyboard.press('Escape');
  await sheet.waitFor({state:'hidden'});
  await app.waitForTimeout(200);
  assert.equal((await (await fetch(root+'/internal/direct/google')).json()).last.state,'cancelled');
  await tab.close();
  // Revoked account.
  fs.writeFileSync(stale,'');
  await host.locator('[data-s3=more]').click();   // the refresh button sits under More
  await host.locator('[data-account=refresh]').click();
  await see(host.locator('.account-row'),'다시 연결 필요');
  await snap(app,'4-stale');
  tab=await opens(app,host.locator('[data-account=glink]').first());
  assert.equal(await sheet.locator('h3').textContent(),'Google 계정 다시 연결');
  await answer(tab,{code:'one-mail drive'}); await wake(app);
  await sheet.waitFor({state:'hidden'});
  await see(host.locator('.account-panel'),'Google 계정을 다시 연결했어요.');
  for(const width of [390,320]){
    await app.setViewportSize({width,height:780});await app.waitForTimeout(240);
    if(await app.locator('.settings-rail').isVisible())await app.locator('.settings-rail [data-v=eng]').click();
    await form();
    tab=await opens(app,sheet.locator('[type=submit]'));
    await see(say,'브라우저에서');
    await sheet.locator('[data-gw=help]').click();
    assert(await sheet.evaluate(e=>e.scrollWidth<=e.clientWidth+1),'sheet overflow '+width);
    if(width===390)await snap(app,'5-phone');
    await sheet.locator('[data-gw=cancel]').click();await sheet.waitFor({state:'hidden'});await tab.close();
  }

  // 2. The local page for Mac control and Google uses the same waiting view.
  const page=await ctx.newPage();
  page.setDefaultTimeout(6500);
  await page.goto(root+'/internal/direct');
  await see(page.locator('#direct-list'),'다시 연결 필요');
  tab=await opens(page,page.locator('[data-g=relink]').first());
  assert.equal(await page.textContent('#direct-form-t'),'Google 계정 다시 연결');
  await answer(tab,{error:'server_error'}); await wake(page);
  await see(page.locator('[data-gw=say]'),'Google에서 연결을 마치지 못했어요.');
  await page.click('[data-gw=cancel]');
  await page.locator('#direct-form').waitFor({state:'hidden'});
  fs.unlinkSync(stale);
  await page.click('#direct-open');
  assert(await page.locator('#direct-label').isVisible());
  tab=await opens(page,page.locator('#direct-connect'));
  await see(page.locator('[data-gw=say]'),'브라우저에서');
  assert(!await page.locator('#direct-label').isVisible());
  await snap(page,'6-direct-waiting');
  await answer(tab,{code:'three-drive'}); await wake(page);
  await see(page.locator('#direct-list'),'three@example.invalid');
  await see(page.locator('#direct-status'),'메일은 허용하지 않아 Drive만 연결했어요.');
  await snap(page,'7-direct-list');
  assert.deepEqual(errors,[]);
  console.log('Google sign-in dialogs: waiting, reopen, cancel, retry, partial, repeated, stale and phone width passed');
 }finally{await b.close()}
})().catch(error=>{console.error(error);process.exit(1)});
