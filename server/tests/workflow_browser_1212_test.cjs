// Test the production HTML against an isolated in-memory plop. All browser requests are intercepted.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const pageHTML=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-browser-');
console.log('Screenshots',out);
const done=[{id:7,title:'7번 결과',summary:'사진 확인 완료',day:'2026-12-12',at:'12:30'}, {id:41,fresh:true,title:'41번 결과',summary:'모임 확인 완료',day:'2026-12-12',at:'12:15'}];
const threads=[{id:7,title:'모임 자료',project:'모임',phase:'new',end:{job:41,head:'모임 확인 완료'},updated:Date.now()/1000},{id:42,title:'사진 작업',project:'사진',phase:'done',end:{job:7},updated:Date.now()/1000}];
const state={asks:[],jobs:[],done,worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],notif_seen:{at:null,asks:[],unread:[]},inbox:{count:0,new:1,pending:[]}};
const answers={'/state':state,'/inbox':{me:[],new:threads.slice(0,1),count:0},'/projects/cards':{projects:threads.map(t=>({name:t.project,state:'on',threads:[t]}))},'/threads':{threads},'/jobs/41':{job:done[1]},'/jobs/7':{job:done[0]},'/health':{ok:true,worker:'idle'}};
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const width of [1440,980,768,390]){
 const page=await browser.newPage({viewport:{width,height:880},serviceWorkers:'block'}); page.setDefaultTimeout(6000);
 const errors=[], hits=[], read=[];
 page.on('pageerror',e=>errors.push(e.message.slice(0,120)));
 await page.addInitScript(()=>{window.PLOP_API='';});
 await page.route('**/*',r=>{
   const u=new URL(r.request().url()); if(u.origin!=='http://plop.test')return r.abort();
   const k=u.pathname;hits.push(k);
   if(k==='/notif/seen'){
     const body=r.request().postDataJSON();read.push(body);
     return r.fulfill({json:{ok:true,opened:body.opened,unread:[],asks:[]}});
   }
   if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
   if(k==='/threads')return r.fulfill({json:{threads:threads.filter(t=>t.project===u.searchParams.get("project"))}});
   if(k==='/')return r.fulfill({contentType:'text/html',body:pageHTML});
   if(k==='/events')return r.fulfill({contentType:'text/event-stream',body:'event: state\ndata: '+JSON.stringify(state)+'\n\n'});
   return r.fulfill({json:answers[k]||{ok:true}});
 });
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
 try{
 await page.locator('#wd .stg-tools [data-act="talk"]:visible').first().waitFor(); await page.waitForTimeout(900);
 await page.screenshot({path:out+'/home-'+width+'.png'});
 await page.evaluate(()=>window.plopWide.go('projects'));
 await page.waitForTimeout(720);
 const folder=page.locator('#wd .pjs[data-pjn="'+threads.find(t=>t.id===7).project+'"]');
 if(await folder.locator('.pjcv').getAttribute('aria-expanded')!=='true')await folder.locator('.pjcv').click();
 await page.waitForTimeout(400);
 assert.equal(hits.some(k=>k.endsWith('/seen')),false,'Opening projects marked a result as seen');
 await page.screenshot({path:out+'/projects-'+width+'.png'});
 await folder.locator('.pjl[data-tid="7"]').click();
 await page.waitForTimeout(550);
 console.log('detail',await page.evaluate(()=>window.plopWide?.state()),errors.slice(0,3));
 await page.screenshot({path:out+'/result-'+width+'.png'});
 await page.locator('#wd [data-in="th:7"]:visible').first().waitFor();
 assert.ok(hits.some(k=>k==='/threads/7/seen'),'missing selected thread read');
 await page.evaluate(()=>location.hash='#open=done:7');
 await page.locator('#wd [data-in="th:42"]:visible').first().waitFor();
 await page.waitForTimeout(950); assert.equal(await page.locator('#wd [data-in="th:7"]:visible').count(),0);
 await page.screenshot({path:out+'/direct-'+width+'.png'});
 assert.equal(errors.length,0);
 console.log(width,'OK');
 }catch(e){
 console.log('failure',String(e).slice(0,180),errors.slice(0,4),[...new Set(hits)].slice(0,32),await page.evaluate(()=>({wide:window.plopWide?.state(),wd:document.querySelector('#wd')?.shadowRoot?.querySelector('.app')?.innerText?.slice(-220)})));
 await page.screenshot({path:out+'/failed-'+width+'.png'});process.exitCode=1;
 }
 await page.close();
}
}finally{await browser.close()}
})().catch(e=>{console.log(String(e).slice(0,250));process.exitCode=1});
