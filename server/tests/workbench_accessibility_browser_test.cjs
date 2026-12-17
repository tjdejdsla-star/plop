// Real bundled workbench with synthetic conversations. No live account or server writes.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-access-');
console.log('Screenshots',out);
const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:0,pending:[]}};
const phases=['run','apply','new','later'];
const rows=Array.from({length:107},(_,i)=>({id:i+1,title:i?'검토 자료 '+i:'모임에서 사용할 사진 모음',project:'모임',phase:phases[i]||'me',
 model:'GPT-5.4',sub:i?'':'공개 범위를 검토하고 있어요.',draft:'',rev:0,updated:Date.now()/1000-i}));
const wk=!!process.env.WK;
const failures=[];
function check(ok,description){console.log(ok?'PASS':'FAIL',description);if(!ok)failures.push(description)}
async function test(browser,width){
 const page=await browser.newPage({colorScheme:'light',hasTouch:true,isMobile:true,viewport:{width,height:744},serviceWorkers:'block'});
 const errors=[],writes=[];
 try{
 page.setDefaultTimeout(5000);
 page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
  const url=new URL(r.request().url()), k=url.pathname;
  if(url.origin!=='http://plop.test')return r.abort();
  if(r.request().method()==='POST')writes.push(k);
  if(k==='/')return r.fulfill({contentType:'text/html',body:html});
  if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
  return r.fulfill({json:({'/workbench':{version:1,items:rows},'/state':state,'/inbox':{me:[],new:[],count:0},'/threads':{threads:[]},'/projects/cards':{projects:[]}})[k]||{ok:true}});
 });
 const $=s=>page.locator('#wd '+s+':visible').first();
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
 await $('.drshow').waitFor();
 await page.waitForTimeout(700);
 await $('.drshow').click();
 await $('.dr [data-act=page][data-v=workbench]').click();
 await $('.wb-open').waitFor();
 await page.waitForTimeout(510);
 const more=$('.wb-more');
 const filter=async label=>{
   await more.click();
   await page.locator('#wd .wb-menu button').filter({hasText:label}).first().click();
   await page.waitForTimeout(230);
 };
 if(width===288){
   await $('.wb-tabs [data-v=run]').click();
   check(await page.locator('#wd .wb-tabs [aria-pressed=true]:visible').count()===1,'active running filter remains visible at 288');
   check(await page.locator('#wd .wb-open:visible').count()===1,'only the running conversation is shown');
 }
 if(width<=320){
   await filter('반영 대기');
   const chosen=$('.wb-tabs [aria-pressed=true]');
   check((await chosen.textContent()).includes('반영 대기'),'the chosen filter is shown by name at '+width);
   const right=await chosen.evaluate(el=>el.getBoundingClientRect().right);
   check(right<=width-12,'filter strip fits at '+width+' with a three-digit count, right='+right);
   await page.screenshot({path:out+'/selected-'+width+'.png'});
   await page.keyboard.press('Enter');
   check(await $('.wb-menu').count()===1,'keyboard reopens filter after selection at '+width);
   await page.keyboard.press('Escape');
   check(await more.evaluate(b=>b.matches(':focus')),'focus returns to filter at '+width);
 }else{
   const viewport=await page.locator('meta[name=viewport]').first().getAttribute('content');
   check(!/maximum-scale\s*=\s*1(?:,|$)|user-scalable\s*=\s*no/.test(viewport),'browser permits magnification');
   if(!wk){
     const client=await page.context().newCDPSession(page);
     const pinch=async scale=>{await client.send('Input.synthesizePinchGesture',{x:scale===2?300:83,y:120,scaleFactor:scale,gestureSourceType:'touch',relativeSpeed:750});await page.waitForTimeout(420)};
     await pinch(2);
     const scale=await page.evaluate(()=>visualViewport.scale);
     check(scale>1.7,'two-finger zoom on mobile, scale='+scale.toFixed(2));
     if(scale<1.7) await client.send('Emulation.setPageScaleFactor',{pageScaleFactor:2});
     await page.waitForTimeout(250);
     check(await page.evaluate(()=>!document.querySelector('.screen.typing,.wd-typing')),'magnification does not create a keyboard');
     await more.evaluate(el=>el.click());
     const menu=$('.wb-menu');
     await menu.waitFor();
     await page.waitForTimeout(280);
     const geom=await menu.evaluate(el=>{
       const r=el.getBoundingClientRect(),v=visualViewport;
       return [r.left-v.offsetLeft,r.top-v.offsetTop,v.offsetLeft+v.width-r.right,v.offsetTop+v.height-r.bottom].map(Math.round);
     });
     check(scale>1.7&&geom.every(n=>n>=6),'zoomed menu stays in visual viewport '+geom);
     await page.screenshot({path:out+'/zoom.png'});
     await pinch(1.5);
     await page.waitForTimeout(360);
     const narrow=await menu.evaluate(el=>{
       const r=el.getBoundingClientRect(),v=visualViewport;
       return {scale:v.scale,inside:r.left>=v.offsetLeft&&r.top>=v.offsetTop&&r.right<=v.offsetLeft+v.width&&r.bottom<=v.offsetTop+v.height,
         overflow:el.scrollWidth-el.clientWidth,height:r.height};
     });
     check(narrow.scale>2.8&&narrow.inside&&narrow.overflow<=1,'open menu follows 3x zoom '+JSON.stringify(narrow));
     await page.keyboard.press('End');
     await page.waitForTimeout(250);
     await page.screenshot({path:out+'/zoom3.png'});
     await page.keyboard.press('Escape');
     await pinch(.28);
     const restored=await page.evaluate(()=>visualViewport.scale);
     check(restored<1.1,'pinch returns to full layout, scale='+restored);
   }
 }
 check(!errors.length&&!writes.length,'no errors or writes at '+width+' '+JSON.stringify({errors,writes}));
 }finally{await page.close()}
}
(async()=>{
 const browser=wk?await webkit.launch({executablePath:process.env.WK,headless:true}):await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{for(const w of [390,288,320])await test(browser,w)}finally{await browser.close()}
 assert.deepEqual(failures,[]);
})().catch(e=>{console.error(e);process.exitCode=1});
