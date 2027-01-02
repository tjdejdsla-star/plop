// Validate the first painted surface, settings overflow, live updates and navigation.
const fs = require('node:fs'), assert = require('node:assert/strict');
const {chromium,webkit} = require(process.env.PW||'playwright-core');
const html = fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const old = !!process.env.BASELINE;
const state = {asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],
  inbox:{count:0,pending:[]},usage:{days:[1,0,2,0,1,3,0],plans:[
    {name:'Codex',ai:'codex',plan:'팀 구독 플랜 공용 한도와 개인 한도를 함께 사용 중',windows:[
      {name:'이번 주',pct:100,group:'긴 사용량 이름과 매주 달라지는 추가 사용량 한도가 포함된 안내',reset:'2030-03-02T22:01:03Z'}]},
    {name:'Claude',ai:'claude',windows:[{name:'5시간',pct:14}]}]},
  limit:{key:'cool:codex',text:'사용량이 다 찼어요. 기다려 주세요.',until:1923430000,by_label:'다른 엔진이 프로젝트 확인을 계속 진행하고 있는 동안'}};
(async()=>{
 const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK}):await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{
  for(const [width,saved,system] of [[320,'k','light'],[390,'w','dark'],[768,'a','dark'],[900,'k','light'],[901,'a','dark'],[980,'a','light'],[1440,'k','light']]){
   const page=await browser.newPage({viewport:{width,height:860},colorScheme:system,serviceWorkers:'block'});
   page.setDefaultTimeout(5500);
   const errors=[];
   page.on('pageerror',e=>errors.push(e.message.slice(0,120)));
   await page.addInitScript(require('./stream_fixture.cjs'),state);
   await page.addInitScript(c=>{
     localStorage.setItem('plop4c',c);
     localStorage.setItem('plopSetG','use');
     const frames=window.surfaces=[];
     function sample(){
       const el=document.documentElement,app=document.querySelector('#wd')?.shadowRoot?.querySelector('.app');
       const bg=n=>n&&(n===el||n.checkVisibility({checkOpacity:true,checkVisibilityCSS:true}))?getComputedStyle(n).backgroundColor:'';
       const snapshot=[bg(el),bg(document.body),bg(document.querySelector('.screen')),bg(app),el.dataset.pc||'',el.hasAttribute('data-studio-wait'),document.querySelector('meta[name="theme-color"]')?.content];
       if(JSON.stringify(snapshot)!==JSON.stringify(frames.at(-1)))frames.push(snapshot);
       requestAnimationFrame(sample);
     }
     requestAnimationFrame(sample);
   },saved);
   await page.route('**/*',async r=>{
     const u=new URL(r.request().url()), k=u.pathname;
     if(u.origin!=='http://plop.test')return r.abort();
     if(k==='/')return r.fulfill({contentType:'text/html',body:html});
     if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2'){
       if(k==='/i18n.js')await new Promise(resolve=>setTimeout(resolve,170));
       return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
     }
     return r.fulfill({json:k==='/state'?state:{ok:true,worker:'idle'}});
   });
   const button=s=>page.locator('#wd '+s+':visible').first();
   async function go(s){
     if(width<=900){if(await page.locator('#wd [data-act="tabback"]').count()){await button('.drshow').click();await page.waitForTimeout(300)} await button('.drshow').click();await page.waitForTimeout(430)}
     await button('.dr '+s).click();await page.waitForTimeout(460);
   }
   await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
   await page.waitForFunction(()=>document.querySelector('#wd')?.shadowRoot);
   await page.waitForTimeout(350);
   await go('[data-act="page"][data-v="workbench"]');
   await go('[data-act="legacy"][data-v="set"]');
   const category=page.locator('#wd .settings-picker select');
   if(await category.isVisible()) await category.selectOption('use');
   else await page.locator('#wd .settings-rail [data-v="use"]').click();
   await page.locator('#wdS .s3ul').first().waitFor();
   for(let i=0;i<4;i++){
     await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state);
     await page.waitForTimeout(90);
   }
   const metrics=await page.locator('#wdS').evaluate(root=>{
     const bad=[...root.querySelectorAll('.s3ux,.s3uhd,.s3uh,.s3u,.s3ul,.s3chip,.s3ur,.s3hx')].filter(n=>{
       const r=n.getBoundingClientRect();
       return r.left<0||r.right>innerWidth+1||n.scrollWidth>n.clientWidth+1||n.scrollHeight>n.clientHeight+1;
     }).map(n=>[n.className,n.clientWidth,n.clientHeight,n.scrollHeight]);
     return {bad,frames:window.surfaces,notice:root.querySelector('.s3ul').clientWidth};
   });
   if(process.env.SHOTS)await page.screenshot({path:process.env.SHOTS+'/usage-'+width+'.png'});
   console.log(width,saved,JSON.stringify(metrics));
   if(!old){
     assert.deepEqual(metrics.bad,[]);assert.ok(metrics.notice>170);
     const dark=saved==='k'||(saved==='a'&&system==='dark');
     const color=dark?(width<=900?'rgb(0, 0, 0)':'rgb(14, 14, 14)'):'rgb(244, 244, 244)';
     const bar=(w,isDark)=>isDark?(w<=900?'#000000':'#0e0e0e'):'#f4f4f4';
     for(const [root,body,screen,app,theme,studioWait,tint] of metrics.frames){
       if(!theme&&!body)continue;
       assert.equal(theme,dark?'k':'w');
       assert.equal(tint,bar(width,dark));
       assert.equal(root,studioWait&&dark?'rgb(16, 16, 16)':color);
       for(const surface of [body,screen,app])if(surface&&surface!=='rgba(0, 0, 0, 0)')assert.equal(surface,color);
     }
     if(saved==='a'){
       await page.emulateMedia({colorScheme:dark?'light':'dark'});
       await page.waitForFunction(k=>document.documentElement.dataset.pc===k,dark?'w':'k');
       assert.equal(await page.locator('meta[name=theme-color]').getAttribute('content'),bar(width,!dark));
     }
     if(width===900)for(const w of [901,900]){
       await page.setViewportSize({width:w,height:860});
       await page.waitForFunction(c=>document.querySelector('meta[name=theme-color]').content===c,bar(w,true));
       await page.waitForFunction(c=>getComputedStyle(document.documentElement).backgroundColor===c,w>900?'rgb(14, 14, 14)':'rgb(0, 0, 0)');
     }
     assert.deepEqual(errors,[]);
   }
   await page.close();
  }
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
