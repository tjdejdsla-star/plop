// Test the production HTML against an isolated in-memory hub. All browser requests are intercepted.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const pageHTML=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-browser-');
console.log('Screenshots',out);
const done=[{id:7,title:'7번 결과',summary:'사진 확인 완료',day:'2026-12-12',at:'12:30'}, {id:41,fresh:true,title:'41번 결과',summary:'모임 확인 완료',day:'2026-12-12',at:'12:15'}];
const threads=[{id:7,title:'모임 자료',project:'모임',phase:'new',end:{job:41,head:'모임 확인 완료'},updated:Date.now()/1000},{id:42,title:'사진 작업',project:'사진',phase:'done',end:{job:7},updated:Date.now()/1000}];
const state={asks:[],jobs:[],done,worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:1,pending:[]}};
const answers={'/state':state,'/inbox':{me:[],new:threads.slice(0,1),count:0},'/projects/cards':{projects:threads.map(t=>({name:t.project,state:'on',threads:[t]}))},'/threads':{threads},'/jobs/41':{job:done[1]},'/jobs/7':{job:done[0]},'/health':{ok:true,worker:'idle'}};
(async()=>{
const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK,headless:true}):await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const width of [320,390,720,768,900,980,1440,1920]){
 const dark=width===980||width===768;
 const page=await browser.newPage({colorScheme:dark?'dark':'light',viewport:{width,height:880},serviceWorkers:'block'}); page.setDefaultTimeout(6000);
 const errors=[], hits=[], writes=[];
 const rows=threads.map((t,i)=>({...t,engine:i?'local':'codex',model:i?'Qwen':'GPT-5.4',rev:0,draft:'',pinned:false,sub:''}));
 threads[1].pending_app=true;
 rows[1].phase='apply';
 rows[1].sub='아이폰·맥 앱에 넣기를 기다려요';
 const load=async()=>page.locator('#wd [data-act="wbOpen"]:visible').first().waitFor();
 page.on('pageerror',e=>errors.push(e.message.slice(0,120)));
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
   const u=new URL(r.request().url()); if(u.origin!=='http://plop.test')return r.abort();
   const k=u.pathname;hits.push(k);
   if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
   if(r.request().method()==='POST') writes.push(k);
   if(k==='/workbench') return r.fulfill({json:{version:1,items:rows}});
   if(k==='/workbench/7/draft'){
     const b=r.request().postDataJSON();
     if(rows[0].rev!==b.rev)return r.fulfill({status:409,json:{error:'다른 기기에서 수정했어요'}});
     rows[0].draft=b.text; rows[0].rev++;
     return r.fulfill({json:{text:b.text,rev:rows[0].rev}});
   }
   if(k==='/threads/7/pin'){ rows[0].pinned=r.request().postDataJSON().on;return r.fulfill({json:{ok:true}}); }
   if(k==='/threads/7')return r.fulfill({json:{...threads[0],items:[]}});
   if(k==='/threads')return r.fulfill({json:{threads:threads.filter(t=>t.project===u.searchParams.get("project"))}});
   if(k==='/')return r.fulfill({contentType:'text/html',body:pageHTML});
   if(k==='/events')return r.fulfill({contentType:'text/event-stream',body:'event: state\ndata: '+JSON.stringify(state)+'\n\n'});
   return r.fulfill({json:answers[k]||{ok:true}});
 });
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
 try{
 const $=selector=>page.locator('#wd '+selector+':visible').first();
 const button=(a,id)=>$('[data-act="'+a+'"]'+(id?'[data-id="'+id+'"]':''));
 await page.locator('#wd :is(.bell,.tb-bell) em:visible').first().waitFor();
 assert.equal(await page.locator('#wd .rail [data-act="results"]').count(),0);
 assert.equal(await page.locator('#wd .rail .wr[data-id="42"]').count(),0);
 await page.waitForTimeout(680);
 if(width<=900) await $('.drshow').click();
 const mode=await page.locator('#wd .dr').first().evaluate(el=>getComputedStyle(el).colorScheme);
 assert.equal(mode,dark?'dark':'light');
 await $('.dr [data-act="page"][data-v="workbench"]').click();
 await load();
 await page.waitForTimeout(520);
 await page.screenshot({path:out+'/list-'+width+'.png'});
 const compact=await button('wbMore').isVisible();
 const actions=()=>button('wbActions',7);
 const menu=text=>page.locator('#wd #ctx.wb-menu button:visible').filter({hasText:text}).first();
 if(compact){
   const filters=$('.wb-tabs');
   assert(await filters.evaluate(e=>e.scrollWidth<=e.clientWidth+1&&e.offsetHeight<64));
   assert.equal(await page.locator('#wd .wb-row [data-act=wbEdit]:visible').count(),0);
   await button('wbMore').click();
   await menu('반영 대기').click();
 }else await $('[data-act="wbFilter"][data-v="apply"]').click();
 assert.equal(await page.locator('#wd .wb-open:visible').count(),1);
 assert.equal(await $('.wb-open').getAttribute('data-id'),'42');
 assert.equal((await $('.wb-status').innerText()).trim(),'반영 대기');
 const run=$('[data-act="wbFilter"][data-v="run"]');
 await run.focus();
 await page.keyboard.press('Enter');
 assert(await run.evaluate(b=>b.getRootNode().activeElement===b));
 await page.keyboard.press('Home');
 assert(await $('[data-act="wbFilter"][data-v="all"]').evaluate(b=>b.getRootNode().activeElement===b));
 assert.equal(await page.locator('#wd .wb-open:visible').count(),0);
 await $('[data-act="wbFilter"][data-v="all"]').click();
 const q=$('[data-in="wbQuery"]');
 if(width<=900){
   const gap=await $('.work-desk h1').evaluate(h=>{
     const toggle=h.getRootNode().querySelector('.drshow').getBoundingClientRect();
     const text=document.createRange(); text.selectNodeContents(h); const title=text.getBoundingClientRect();
     return [title.left-toggle.right,Math.abs(title.top+title.height/2-toggle.top-toggle.height/2)];
   });
   assert(gap[0]>=8 && gap[1]<=3,'drawer and title '+width+' '+gap);
 }
 await q.fill('사진');
 assert.equal(await page.locator('#wd .wb-open:visible').count(),1);
 await q.evaluate(el=>el.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,composed:true,isComposing:true})));
 assert.equal(await q.inputValue(),'사진');
 assert(await q.evaluate(el=>el.getRootNode().activeElement===el));
 await q.press('ArrowDown');
 const focused=async el=>el.evaluate(b=>b.getRootNode().activeElement===b);
 assert(await focused(button('wbOpen',42)));
 // Refreshing from another device must not move the keyboard to an unrelated row.
 rows[1].sub='반영을 기다리는 중';
 const changed=page.waitForResponse(r=>new URL(r.url()).pathname==='/workbench');
 await page.evaluate(()=>window.dispatchEvent(new Event('plop-work-changed')));
 await changed;
 await page.locator('#wd .wb-name small').filter({hasText:rows[1].sub}).first().waitFor();
 assert(await focused(button('wbOpen',42)));
 await page.keyboard.press('Escape');
 assert(await focused(q));
 assert.equal(await q.inputValue(),'사진');
 await page.keyboard.press('Escape');
 assert(await focused(q));
 assert.equal(await q.inputValue(),'');
 assert.equal(await page.locator('#wd .wb-open:visible').count(),2);
 await q.press('ArrowDown');
 await page.keyboard.press('Control+f');
 assert(await focused(q));
 const full=await $('.work-desk').evaluate(el=>el.getBoundingClientRect().width);
 const pane=await $('.work-scroll').evaluate(el=>({w:el.clientWidth,sw:el.scrollWidth}));
 assert(pane.sw<=pane.w+1,JSON.stringify(pane));
 if(width>=1440){
   // 824: 넓은 작업실은 맥처럼 왼쪽 목록, 오른쪽 미리보기.
   assert(full<560);
   const title=()=>$('.wbprev h2').innerText(), first=await title();
   assert.match(await $('.wbp-h small').innerText(),/^1 \/ 2$/);
   await $('[data-act="wbStep"]:enabled').click();
   assert.notEqual(await title(),first);
   await $('[data-act="wbStep"]:enabled').click();
   assert.equal(await title(),first);
   await $('[data-act="wbProject"]').click();
   await $('.wb-proj').click();
   assert.equal(await page.locator('#wd .wb-open:visible').count(),2);
   assert.equal(await page.locator('#wd .wb-proj').count(),0);
 }
 const reads=hits.filter(x=>x==='/workbench').length;
 await q.fill('모임 gpt');
 await page.waitForTimeout(160);
 assert.equal(await page.locator('#wd .wb-open:visible').count(),1);
 assert.equal(hits.filter(x=>x==='/workbench').length,reads);
 await q.press('ArrowDown');
 assert(await button('wbOpen',7).evaluate(el=>el.matches(':focus')));
 await page.keyboard.press('ArrowUp');
 assert(await q.evaluate(el=>el.matches(':focus')));
 rows[0].sub='다른 기기에서 갱신';
 await page.evaluate(()=>{ for(let i=0;i<4;i++)window.events.dispatchEvent(new Event('workbench')) });
 await page.getByText(rows[0].sub,{exact:true}).first().waitFor();
 assert.equal(await q.inputValue(),'모임 gpt');
 assert.equal(hits.filter(x=>x==='/workbench').length,reads+1);
 if(compact){
   const rect=await actions().boundingBox();
   assert(rect.width>=44&&rect.height>=44);
   await actions().click();
   await menu('고정').waitFor();
   await page.keyboard.press('Escape');
   assert(await focused(actions()));
   await actions().click();
   await menu('고정').click();
   await button('wbOpen',7).locator('.wb-pin').waitFor();
   await actions().click();
   await menu('고정 해제').waitFor();
   await menu('초안 쓰기').click();
 }else{
   await button('wbPin',7).click();
   await $('[data-act="wbPin"][aria-pressed=true]').waitFor();
   await button('wbEdit',7).click();
 }
 const ta=$('#wb-dialog textarea');
 const msg='둘째 줄도 유지\n<작업> & 검토';
 await ta.fill(msg);
 await page.screenshot({path:out+'/editor-'+width+'.png'});
 await $('#wb-save').click();
 if(compact){
   await button('wbOpen',7).locator('.wb-sign:not(.wb-pin)').waitFor();
 }else await $('[data-act="wbEdit"][aria-label="초안 편집"]').waitFor();
 assert.equal(rows[0].draft,msg);
 if(compact){await actions().click();await menu('초안 편집').click()}else await button('wbEdit',7).click();
 rows[0].rev++;
 await ta.fill('아직 저장 안 함');
 rows[0].sub='다시 연결됨';
 await page.evaluate(()=>{
   window.events.onerror();
   window.dispatchEvent(new Event('online'));
 });
 await page.getByText(rows[0].sub,{exact:true}).first().waitFor();
 assert.equal(await ta.inputValue(),'아직 저장 안 함');
 // Another device advances the revision after the reconnect read, before Save.
 rows[0].rev++;
 await $('#wb-save').click();
 await page.getByText('다른 기기에서 수정했어요',{exact:true}).waitFor();
 assert.equal(await ta.inputValue(),'아직 저장 안 함');
 await $('#wb-cancel').click();
 await button('wbOpen',7).click();
 const el=$('[data-in="th:7"]');
 await el.waitFor();
 await el.fill('기존 입력');
 await button('wbInsert',7).click();
 assert.equal(await el.inputValue(),'기존 입력');
 await el.fill('');
 await button('wbInsert',7).click();
 assert.equal(await el.inputValue(),msg);
 assert(!writes.some(k=>k==='/capture'||k.startsWith('/ask/')));
 await page.screenshot({path:out+'/draft-'+width+'.png'});
 assert.deepEqual(errors,[]);
 console.log(width,'OK');
 }catch(e){
 console.log('failure',String(e).slice(0,180),errors.slice(0,4),[...new Set(hits)].slice(0,32),await page.evaluate(()=>({wide:window.plopWide?.state(),wd:document.querySelector('#wd')?.shadowRoot?.querySelector('.app')?.innerText?.slice(-220)})));
 await page.screenshot({path:out+'/failed-'+width+'.png'});process.exitCode=1;
 }
 await page.close();
}
}finally{await browser.close()}
})().catch(e=>{console.log(String(e).slice(0,250));process.exitCode=1});
