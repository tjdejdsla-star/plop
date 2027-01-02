// 완료 목록과 결과 본문이 서로 다른 순서로 도착해도 한 작업의 마지막 답으로 모인다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const root=process.env.PLOP_ROOT||__dirname+'/..';
const html=fs.readFileSync(process.env.PLOP_HTML||root+'/web/index.html','utf8');
const stream=require(root+'/tests/stream_fixture.cjs');
async function run(browser,width,mode){
 const page=await browser.newPage({viewport:{width,height:860},serviceWorkers:'block',reducedMotion:'reduce'});
 page.setDefaultTimeout(10000);
 const title='제주 일정', errors=[],posts=[], hits=[];
 const old='하루 세 곳으로 묶었어요.', fresh='하루 두 곳으로 줄였어요.';
 const item=(id,summary)=>({id,title,summary,status:'done',at:'14:01',day:'2027-01-02'});
 const state=summary=>({worker:'idle',jobs:[],asks:[],done:[item(7,summary),item(42,'다른 결과')],msgs:[],talk:[],mine:[],today:[],agents:[],notif_seen:{at:null,asks:[],unread:[]},inbox:{count:0,new:0,pending:[]}});
 let current=state(old);
 const sync=()=>page.evaluate(s=>events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),current);
 const open=id=>page.evaluate(id=>{location.hash='#open=done:'+id},id);
 let release,started;
 const gate=new Promise(r=>{release=r}),first=new Promise(r=>{started=r});
 const visible=s=>page.locator(s+':visible').first();
 const result=visible('.wd-dn .dn-card [data-card^="page:"]');
 const shows=async t=>await page.locator('.wd-dn .dn-card:visible').getByText(t.replace(/\.$/,''),{exact:false}).first().waitFor();
 page.on('pageerror',e=>errors.push(e.message.slice(0,120)));
 await page.addInitScript(stream,current);
 await page.route('**/*',async r=>{
   const u=new URL(r.request().url()),k=u.pathname;
   if(u.origin!=='http://plop.test')return r.abort();
   if(k==='/')return r.fulfill({contentType:'text/html',body:html});
   if(k==='/app.js'&&process.env.PLOP_JS)return r.fulfill({path:process.env.PLOP_JS,contentType:'text/javascript'});
   if(/^\/(fonts\/pretendard-variable.woff2|i18n.js)$/.test(k))return r.fulfill({path:root+'/web'+k});
   if(r.request().method()==='POST')posts.push(k);
   if(/^\/jobs\/(7|42)$/.test(k)){
     const id=+k.split('/').pop(),d=current.done.find(d=>d.id===id);
     if(u.searchParams.get("cards")!=="3")return r.fulfill({json:{job:d}});
     const stale=id===7&&hits.length===0;
     hits.push(id);
     if(stale){started();if(mode==='busy')await gate}
     const job=stale&&mode!=='reopen'?{id,title,status:'running',plan:[{s:'c',t:'일정 줄이기'}],report:{said:old}}:
       {...d,finished:d.id,card:{head:d.summary,next:[],show:[],more:[{do:"redo",label:"AI 바꿔 다시 하기"}]},report:{said:d.summary}};
     return r.fulfill({json:{job}}).catch(()=>{});
   }
   const data={'/threads':{threads:[]},'/state':current,'/inbox':{me:[],new:[],count:0},'/health':{ok:true},'/projects/cards':{projects:[]},'/desktop':{version:1,items:[],projects:[]}};
   return r.fulfill({json:data[k]||{}});
 });
 try{
   await page.goto('http://plop.test/#open=done:7',{waitUntil:'domcontentloaded'});
   let timer;
   try{await Promise.race([first,new Promise((_,bad)=>{timer=setTimeout(()=>bad(Error('결과 요청 없음')),12000)})])}finally{clearTimeout(timer)}
   if(mode==='reopen'){await shows(old);await open(42);await shows('다른 결과')}
   if(mode==='settled')await visible('.wd-dn .rc-step').waitFor();
   current=state(fresh);
   await sync();await sync();
   if(mode==='busy')await page.waitForTimeout(300);
   if(mode==='reopen')await open(7);
   release();
   await shows(fresh);
   await result.locator('[data-rc=more]').first().waitFor();
   await sync();await page.waitForTimeout(300);
   assert.equal(await page.locator('.wd-dn:visible .rc-step').count(),0);
   assert(!(await visible('.wd-dn').innerText()).includes(old.replace(/\.$/,'')),'이전 답이 남았어요');
   assert.equal(hits.filter(x=>x===7).length,2,'변화가 없는 동안 같은 결과를 다시 불렀어요');
   assert(!posts.some(k=>/capture|followup|redo|reply/.test(k)));
   assert.deepEqual(errors,[]);
   console.log('OK',width,mode,hits.join(','));
 }catch(e){
   console.error('FAIL',width,mode,hits,errors,await page.locator('.wd-dn').allTextContents().then(a=>a.join(' ').slice(0,160)));
   throw e;
 }finally{release();await page.close()}
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
 try{
  for(const width of [1280,390])for(const mode of ['busy','reopen','settled'])await run(browser,width,mode);
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
