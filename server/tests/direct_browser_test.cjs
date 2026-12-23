// Exercise the local settings page using a throwaway browser profile. Google is stubbed.
'use strict';
const {chromium}=require(process.env.PW||'playwright-core');
const assert=require('node:assert/strict'),path=require('node:path');
const root=process.argv[2];
if(!/^http:\/\/127\.0\.0\.1:\d+$/.test(root))throw Error('Use an isolated local server');
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
 try {
  const ctx=await b.newContext({locale:'ko-KR',viewport:{width:840,height:1000}});
  const errors=[];
  ctx.on('page',p=>{p.on('pageerror',e=>errors.push(e.message));p.on('console',m=>{if(m.type()==='error'&&/policy|unsafe/i.test(m.text())) errors.push(m.text());});});
  const page=await ctx.newPage();
  let opened=false,changed=false;
  await ctx.route('**/*',async route=>{
    const u=new URL(route.request().url());
    if(u.origin===root){
      if(u.pathname==='/internal/direct'&&route.request().method()==='POST'){
        const d=route.request().postDataJSON();
        if(d.action==='settings'){
          assert.equal(d.pane,'automation');changed=true;
          return route.fulfill({json:{ok:true}});
        }
      }
      return route.continue();
    }
    if(u.origin==='https://accounts.google.com'){
      assert.equal(u.searchParams.get('code_challenge_method'),'S256');
      assert.equal(u.searchParams.get('scope').includes('drive.file'),false);
      assert(!u.searchParams.has('client_secret'));
      opened=true;
      return route.fulfill({contentType:'text/html',body:'<title>Stub</title>'});
    }
    return route.abort();
  });
  const reply=await page.goto(root+'/internal/direct');
  assert.equal(reply.status(),200);
  assert(reply.headers()['content-security-policy'].includes("frame-ancestors 'none'"));
  assert.equal(reply.headers()['cache-control'],'no-store');
  await page.waitForFunction(()=>document.querySelector('#direct-list').textContent.includes('없어요'));
  assert(await page.isEnabled('#direct-refresh'));
  assert(await page.isDisabled('#direct-connect'));
  if(process.env.PLOP_CAPTURE)await page.screenshot({path:path.join(process.env.PLOP_CAPTURE,'desktop.png'),fullPage:true});
  await page.locator('[data-pane=automation]').click();
  await page.waitForFunction(()=>!document.querySelector('#direct-refresh').disabled);
  assert(changed);
  for (const width of [320,390,768,1000]){
    await page.setViewportSize({width,height:850});
    await page.emulateMedia({colorScheme:width<400?'dark':'light'});
    await page.locator('#direct-help').evaluate(e=>e.open=true);
    assert(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth),'overflow at '+width);
    if(width===390&&process.env.PLOP_CAPTURE)await page.screenshot({path:path.join(process.env.PLOP_CAPTURE,'mobile.png'),fullPage:true});
  }
  await page.locator('#direct-desktop').setInputFiles({name:'fixture.json',mimeType:'application/json',buffer:Buffer.from(JSON.stringify({installed:{client_id:'desktop-fixture.apps.googleusercontent.com',client_secret:'fixture-secret'}}))});
  await page.click('#direct-register');
  await page.waitForSelector('#direct-saved:not([hidden])',{state:'attached'});
  assert.equal(await page.locator('#direct-desktop').inputValue(),'');
  await page.reload();
  await page.waitForSelector('#direct-saved:not([hidden])',{state:'attached'});
  await page.click('#direct-open');
  await page.fill('#direct-label','시험');
  await page.click('#direct-drive');
  await page.click('#direct-connect');
  await page.waitForSelector('#direct-wait [data-gw=cancel]:visible',{timeout:6000});
  for(let i=0;!opened&&i<20;i++)await new Promise(r=>setTimeout(r,50));
  assert(opened);
  await page.click('#direct-wait [data-gw=cancel]');
  await page.waitForSelector('#direct-form',{state:'hidden'});
  await page.waitForFunction(()=>document.querySelector('#direct-status').textContent.includes('취소'));
  // Files and Folders: macOS itself asks the first time. After that the switches are in System Settings.
  const folder=await ctx.newPage(),asked=[];
  folder.setDefaultTimeout(6500);
  let oks=[null,null,null];
  await folder.route('**/internal/direct/state',async route=>{
    const state=await (await route.fetch()).json();
    state.mac.folders=['데스크탑','문서','다운로드'].map((name,i)=>({name,ok:oks[i]}));
    state.mac.files=oks.includes(null)?null:oks.every(Boolean);
    return route.fulfill({json:state});
  });
  await folder.route('**/internal/direct',route=>{
    if(route.request().method()!=='POST')return route.continue();
    asked.push(route.request().postDataJSON().pane);
    if(oks.includes(null))oks=[true,true,true];
    return route.fulfill({json:{ok:true}});
  });
  const row=async(tag,button,hint)=>{
    await folder.waitForFunction(want=>{
      const files=document.querySelector('[data-pane=files]');
      return JSON.stringify(want)===JSON.stringify([document.querySelector('#direct-files').textContent,files.textContent,document.querySelector('#direct-folders').textContent]);
    },[tag,button,hint]);
    if(process.env.PLOP_CAPTURE)await folder.screenshot({path:path.join(process.env.PLOP_CAPTURE,'folders-'+asked.length+'-'+button+'.png')});
  };
  await folder.goto(root+'/internal/direct');
  await row('허용 필요','허용하기','데스크탑 · 문서 · 다운로드');
  await folder.click('[data-pane=files]');
  await row('허용됨','설정 열기','데스크탑 · 문서 · 다운로드');
  assert(await folder.locator('#direct-guide').isHidden());
  oks=[true,false,true];
  await folder.click('#direct-refresh');
  await row('허용 필요','설정 열기','아직: 문서');
  await folder.click('[data-pane=files]');
  await folder.locator('#direct-guide').waitFor();
  assert.deepEqual(asked,['files','files']);
  await folder.close();
  // Keep the actual plop settings panel and navigation mounted. Use only synthetic state.
  const app=await ctx.newPage();
  app.setDefaultTimeout(6500);
  const fixture={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],
    inbox:{count:0,pending:[]},report_level:'mid',notice:{sound:'all',done:'away',span:'22:00-07:00'}};
  await app.addInitScript(require('./stream_fixture.cjs'),fixture);
  await app.addInitScript(()=>{localStorage.plopSetG='mac';localStorage.plop9snd=JSON.stringify({s:'off',pk:'gpt',ri:1,c5:1});});
  await app.route('**/*',route=>{
    const u=new URL(route.request().url()),k=u.pathname;
    if(u.origin!==root)return route.abort();
    if(k.startsWith('/internal/direct'))return route.continue();
    if(k==='/'||k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')
      return route.fulfill({path:path.join(__dirname,'../web',k==='/'?'index.html':k)});
    return route.fulfill({json:k==='/state'?fixture:k==='/engines'?{engines:[{name:'codex',ok:true}]}:{ok:true}});
  });
  await app.setViewportSize({width:1440,height:900});
  await app.goto(root+'/',{waitUntil:'domcontentloaded'});
  await app.waitForFunction(()=>window.plopWide?.state().on);
  await app.locator('#wd .dr [data-act=legacy][data-v=set]').click();
  const host=app.locator('#wdS');
  await host.locator('[data-s3=more]').click();   // the page sits under More
  await host.locator('[data-s3=directopen]').click();
  await host.locator('#direct-saved:not([hidden])').waitFor({state:'attached'});
  assert(await host.locator('#direct-connect').isEnabled());
  await host.locator('#direct-open').click();
  for(const width of [1440,768,390,320]){
    await app.setViewportSize({width,height:850});
    await app.waitForTimeout(240);
    assert(await host.evaluate(el=>el.scrollWidth-el.clientWidth<=1),'settings overflow '+width);
    assert(await host.locator('#direct-drive').evaluate(el=>getComputedStyle(el).width==='36px'));
    if(width===1440&&process.env.PLOP_CAPTURE)await app.screenshot({path:path.join(process.env.PLOP_CAPTURE,'plop-mac.png')});
  }
  await app.keyboard.press('Escape');
  await host.locator('#direct-form').waitFor({state:'hidden'});
  assert(await host.locator('[data-s3=directback]').isVisible());
  await host.locator('[data-s3=directback]').click();
  await host.locator('[data-s3=directopen]').waitFor();
  await host.locator('[data-s3=directopen]').click();
  await host.locator('#direct-saved:not([hidden])').waitFor({state:'attached'});
  await app.keyboard.press('Escape');
  await host.locator('[data-s3=directopen]').waitFor();
  console.log('Existing plop settings, native rows, 4 widths, back and Escape passed');
  assert.deepEqual(errors,[]);
  console.log('Desktop, mobile, dark mode, CSP, permission link, fake client, scoped consent and cancel passed');
 } finally {await b.close()}
})().catch(error=>{console.error(error);process.exit(1)});
