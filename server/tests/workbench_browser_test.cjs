// Test the production HTML against an isolated in-memory plop. All browser requests are intercepted.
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
 await page.locator('#wd .stg-tools [data-act="talk"]:visible').first().waitFor();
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
 const actions=()=>button('wbActions',7);
 const menu=text=>page.locator('#wd #ctx.wb-menu button:visible').filter({hasText:text}).first();
 assert(await $('.wb-tabs').evaluate(e=>e.scrollWidth<=e.clientWidth+1&&e.offsetHeight<64));
 assert.deepEqual((await page.locator('#wd .wb-cap:visible').allInnerTexts()).map(s=>s.replace(/\s*·\s*\d+$/,'').trim()),['새 결과','반영 대기']);
 if(await page.locator('#wd .wb-cap button[data-act=wbFold]:visible').first().evaluate(b=>getComputedStyle(b).pointerEvents!=='none')){
   // 12-18 좁은 화면: 묶음 머리를 눌러 접고 편다.
   const rows=await page.locator('#wd .wb-open:visible').count(), fold=page.locator('#wd .wb-cap button[data-v="새 결과"]');
   await fold.click(); assert.equal(await page.locator('#wd .wb-open:visible').count(),rows-1); assert.equal(await page.locator('#wd .wb-cap button[data-v="새 결과"]').getAttribute('aria-expanded'),'false');
   await page.locator('#wd .wb-cap button[data-v="새 결과"]').click(); assert.equal(await page.locator('#wd .wb-open:visible').count(),rows);
 }
 await button('wbMore').click();
 await menu('반영 대기').click();
 assert.equal(await page.locator('#wd .wb-cap:visible').count(),0);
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
   const clear=await $('.work-desk h1').evaluate(h=>{
     const toggle=h.getRootNode().querySelector('.drshow').getBoundingClientRect();
     const text=document.createRange(); text.selectNodeContents(h); const title=text.getBoundingClientRect();
     return title.left>=toggle.right+8||title.top>=toggle.bottom;
   });
   assert(clear,'drawer and title '+width);
   // 휴대폰과 작은 창의 찾기는 탭 바로 위에 한 번만, 닫았다 열 필요 없이 쓴다.
   assert.equal(await q.count(),1);
   assert.equal(await q.getAttribute('placeholder'),'스레드 찾기');
   assert.equal(await button('wbFind').count(),0);
   const field=await $('.phone-find').boundingBox(),tabs=await $('.wtabs').boundingBox();
   assert.equal(field.height,46);
   assert(Math.abs(field.y+field.height-tabs.y+6)<=1);
   await q.click();
   assert(await q.evaluate(el=>el.getRootNode().activeElement===el));
   await q.press('Escape');
   assert(await q.evaluate(el=>el.getRootNode().activeElement!==el));
   assert(await q.isVisible());
 }
 await q.fill('사진');
 const erase=button('wbClear');
 assert.equal(await erase.getAttribute('aria-label'),'검색어 지우기');
 assert(await erase.evaluate(b=>{
   const r=b.getBoundingClientRect(),c=getComputedStyle(b).color.match(/\d+/g).map(Number);
   return r.width>=44 && r.height>=44 && b.querySelector('svg') && Math.max(...c)-Math.min(...c)<20;
 }));
 await erase.click();
 assert.equal(await q.inputValue(),'');
 assert.equal(await erase.count(),0);
 assert(await q.evaluate(el=>el.getRootNode().activeElement===el));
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
 const hold=()=>button('wbOpen',7).click({button:'right'});
 await hold();
 await menu('고정').waitFor();
 await page.keyboard.press('Escape');
 assert(await focused(actions()));
 await page.keyboard.press('Enter');
 await menu('고정').click();
 await page.locator('#wd .wb-row:has([data-id="7"]) .wb-pin').waitFor({state:'attached'});
 await hold();
 await menu('고정 해제').waitFor();
 await page.keyboard.press('Escape');
 // A finger held on a row opens the same menu and does not open the conversation.
 await button('wbOpen',7).evaluate(async b=>{
   const r=b.getBoundingClientRect(), at={pointerType:'touch',bubbles:true,composed:true,clientX:r.left+20,clientY:r.top+20};
   b.dispatchEvent(new PointerEvent('pointerdown',at));
   await new Promise(done=>setTimeout(done,620));
   b.dispatchEvent(new PointerEvent('pointerup',at));
   b.click();
 });
 await menu('고정 해제').waitFor();
 assert.equal(await page.locator('#wd [data-in="th:7"]:visible').count(),0);
 await page.keyboard.press('Escape');
 rows[0].sub='다시 연결됨';
 await page.evaluate(()=>{
   window.events.onerror();
   window.dispatchEvent(new Event('online'));
 });
 await page.getByText(rows[0].sub,{exact:true}).first().waitFor();
 assert.equal(await page.locator('#wd .work-desk:visible').getByText('초안').count(),0);
 await button('wbOpen',7).click();
 await $('[data-in="th:7"]').waitFor();
 assert(!writes.some(k=>k==='/capture'||k.startsWith('/ask/')));
 await page.waitForTimeout(520);
 await page.screenshot({path:out+'/thread-'+width+'.png'});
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
