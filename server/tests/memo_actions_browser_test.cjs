// Test the production HTML against an isolated in-memory plop. All browser requests are intercepted.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const pageHTML=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-browser-');
console.log('Screenshots',out);
const done=[{id:7,title:'7번 결과',summary:'사진 확인 완료',day:'2026-12-12',at:'12:30'}, {id:41,fresh:true,title:'41번 결과',summary:'모임 확인 완료',day:'2026-12-12',at:'12:15'}];
const threads=[{id:7,title:'모임 자료',project:'모임',phase:'new',end:{job:41,head:'모임 확인 완료'},updated:Date.now()/1000},{id:42,title:'사진 작업',project:'사진',phase:'done',end:{job:7},updated:Date.now()/1000}];
const state={asks:[],jobs:[],done,worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:1,pending:[]}};
const answers={'/state':state,'/inbox':{me:[],new:threads.slice(0,1),count:0},'/projects/cards':{projects:threads.map(t=>({name:t.project,state:'on',threads:[t]}))},'/threads':{threads},'/jobs/41':{job:done[1]},'/jobs/7':{job:done[0]},'/health':{ok:true,worker:'idle'}};
answers['/memos']={items:[{id:511,title:'활동 안내',state:'kept',step:'안내문 만들기',gist:'신청 방법 초안'}]};
answers['/suggest']={new:[{id:512,title:'견학 안내',why:'신청에 필요합니다',kind:'자료',apply:'견학 신청서'}]};
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const width of [1440,980,768,390]){
 const page=await browser.newPage({viewport:{width,height:880},serviceWorkers:'block'}); page.setDefaultTimeout(6000);
 const errors=[], hits=[];
 page.on('pageerror',e=>errors.push(e.message.slice(0,120)));
 await page.addInitScript(()=>{window.PLOP_API='';});
 await page.route('**/*',r=>{
   const u=new URL(r.request().url()); if(u.origin!=='http://plop.test')return r.abort();
   const k=u.pathname;hits.push(k);
   if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:__dirname+'/../web'+k});
   if(k==='/threads')return r.fulfill({json:{threads:threads.filter(t=>t.project===u.searchParams.get("project"))}});
   if(k==='/')return r.fulfill({contentType:'text/html',body:pageHTML});
   if(k==='/events')return r.fulfill({contentType:'text/event-stream',body:'event: state\ndata: '+JSON.stringify(state)+'\n\n'});
   return r.fulfill({json:answers[k]||{ok:true}});
 });
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
 try{
 await page.waitForFunction(()=>window.plopWide?.state().on);
 await page.evaluate(()=>window.plopWide.go('memo'));
 await page.locator('#wd [data-v="memo:511"]:visible').first().click();
 const pane=page.locator('#wd .pg.mm:visible').last();
 await pane.locator('.bd [data-a="apply"]').waitFor();
 assert.equal(await pane.locator('.ft .acts, .ft [data-a="fold"], .bd [data-a="fold"]').count(),0);
 assert.equal(await pane.locator('[data-act="more"]').count(),1);
 await page.screenshot({path:out+'/memo-'+width+'.png'});
 if(!(await page.locator('#wd [data-act=mseg][data-v=sug]:visible').count())){
   await pane.locator('[data-act="back"]').click();
 }
 await page.locator('#wd [data-act=mseg][data-v=sug]:visible').first().click();
 await page.locator('#wd [data-v="sug:512"]:visible').first().click();
 await pane.locator('.bd [data-a="keep"]').waitFor();
 await pane.locator('.bd [data-a="hide"]').waitFor();
 assert.equal(await pane.locator('.ft').count(),0);
 await page.waitForTimeout(350);
 const geom=await pane.locator('.memo-choices').evaluate(e=>[e.clientWidth,e.scrollWidth]);
 assert.ok(geom[0]>=geom[1]-1);
 assert.deepEqual(errors,[]);
 await page.screenshot({path:out+'/sug-'+width+'.png'});
 console.log(width,'OK');
 }catch(e){console.log('FAIL',width,errors,await page.evaluate(()=>window.plopWide?.state()));await page.screenshot({path:out+'/failure-'+width+'.png'});throw e}
 await page.close();
}
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
