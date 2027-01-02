// Test the production HTML against an isolated in-memory plop. All browser requests are intercepted.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const pageHTML=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=process.env.SHOTS||fs.mkdtempSync(require('node:os').tmpdir()+'/plop-browser-');
console.log('Screenshots',out);
const done=[{id:7,title:'7번 결과',summary:'사진 확인 완료',day:'2026-12-12',at:'12:30'}, {id:41,fresh:true,title:'41번 결과',summary:'모임 확인 완료',day:'2026-12-12',at:'12:15'}];
const threads=[{id:7,title:'모임 자료',project:'모임',phase:'new',end:{job:41,head:'모임 확인 완료'},updated:Date.now()/1000},{id:42,title:'사진 작업',project:'사진',phase:'done',end:{job:7},updated:Date.now()/1000}];
const duplicate={...threads[0],id:77,phase:'done',end:null};
const state={asks:[],jobs:[],done,worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:1,pending:[]}};
const answers={'/state':state,'/inbox':{me:[],new:threads.slice(0,1),count:0},'/projects/cards':{projects:threads.map(t=>({name:t.project,state:'on',threads:t.id===7?[t,duplicate]:[t]}))},'/threads':{threads},'/jobs/41':{job:done[1]},'/jobs/7':{job:done[0]},'/health':{ok:true,worker:'idle'}};
(async()=>{
const wk=process.env.WK;
const browser=wk?await webkit.launch({executablePath:wk,headless:true}):await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{

for(const width of (process.env.WIDTHS||'390,1440,768,320').split(',').map(Number)){
 const dark=width===980||width===768;
 const page=await browser.newPage({reducedMotion:width===320?'reduce':'no-preference',colorScheme:dark?'dark':'light',viewport:{width,height:width===320?568:width===768?550:width===844?390:860},hasTouch:width<901,isMobile:width<901,serviceWorkers:'block'}); page.setDefaultTimeout(9500);
 const errors=[], hits=[], writes=[];
 let extra=0,removed=0;
 const results=new Map();
 const arrive=id=>results.set(id,{kind:'result',job:id,round:1,latest:true,fresh:true,at:1700006000+id,
   t:'독서 모임',head:'다음 모임의 순서를 정리했어요.',
   blocks:Array.from({length:32},(_,i)=>({t:'p',text:(i+1)+'번째 모임에서 함께 읽을 책이에요.'}))});
 const series=id=>Array.from({length:84+extra},(_,j)=>{const i=j+1-extra;
   return {kind:'talk',who:i%3===0?'me':'plop',id:id*1000+i,text:id+' · 기록 '+String(i).padStart(3,'0')+'  '+('도서관 창을 열자 낮게 깔린 구름 사이로 한 줄기 빛이 들어왔어요. 주말에 읽을 책을 찾아 천천히 서가를 걸었습니다. '.repeat(1+Math.abs(i%3))),done:true,at:1700000000+i*60};
 }).filter(t=>t.id!==removed).concat(results.get(id)||[]);
 const rows=threads.map((t,i)=>({...t,engine:i?'local':'codex',model:i?'Qwen':'GPT-5.4',rev:0,draft:'',pinned:false,sub:''}));
 rows.push({...rows[0],id:77,phase:"done"});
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
   for(const [id,result] of results)if(k==='/threads/'+id+'/seen')result.fresh=false;
   if(k==='/workbench') return r.fulfill({json:{version:1,items:rows}});
   if(k==='/threads/7'||k==='/threads/42')return r.fulfill({json:{...threads[k==='/threads/7'?0:1],items:series(k==='/threads/7'?7:42)}});
   if(k==='/threads')return r.fulfill({json:{threads:threads.filter(t=>t.project===u.searchParams.get("project"))}});
   if(k==='/')return r.fulfill({contentType:'text/html',body:pageHTML});
   if(k==='/events')return r.fulfill({contentType:'text/event-stream',body:'event: state\ndata: '+JSON.stringify(state)+'\n\n'});
   return r.fulfill({json:answers[k]||{ok:true}});
 });
 page.setDefaultTimeout(4500);
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
 try{
 const $=selector=>page.locator('#wd '+selector+':visible').first();
 const button=(a,id)=>$('[data-act="'+a+'"]'+(id?'[data-id="'+id+'"]':''));

 await page.locator('#wd .stg-tools [data-act="talk"]:visible').first().waitFor();
 await page.waitForTimeout(520);
 const wait=n=>page.waitForTimeout(n);
 const shot=n=>page.screenshot({path:out+'/'+n+'-'+width+'.png'});
 const bd=$('.pane:not([data-gone]) .th-pg .th-bd');
 const pos=async()=>bd.evaluate(x=>{
   const r=x.getBoundingClientRect(),log=document.querySelector('.wd-th .th-log');
   const node=Array.from(log?.children||[]).find(n=>n.getBoundingClientRect().bottom>r.top+2 && /기록/.test(n.textContent));
   return {id:node?.textContent.match(/기록 (\d+)/)?.[1],y:Math.round((node?.getBoundingClientRect().top||0)-r.top),gap:Math.round(x.scrollHeight-x.scrollTop-x.clientHeight)};
 });
 const open=async id=>{
   const t=button('wbOpen',id);
   if(await $('.th-pg [data-act=back]').isVisible()){await $('.th-pg [data-act=back]').click();await wait(540)}
     if(!await t.isVisible()){
       if(width<=900 && await $('.drshow').isVisible())await $('.drshow').click();
       await $('.dr [data-act="page"][data-v="workbench"]').click();
     }
   await t.click();await $('[data-in="th:'+id+'"]').waitFor();
   await page.locator('.wd-th .th-log > *:visible').filter({hasText:id+' · 기록 084'}).first().waitFor();
   await wait(500);
 };
 await open(7);
 const first=await pos();
 assert(first.gap<=5,JSON.stringify(first));
 // 다 읽은 대화는 맨 아래부터, 새 결과를 읽다 나가면 그때 읽던 줄부터 연다.
 await bd.evaluate(x=>x.scrollTop=250);await wait(380);
 await open(42);assert((await pos()).gap<=5);
 // 이전 패널의 퇴장(520ms)이 끝난 뒤 WebKit에서 새 대화가 위로 튀지 않아야 한다.
 await wait(180);
 assert((await pos()).gap<=5);
 await open(7);assert((await pos()).gap<=5);
 await open(42);
 arrive(7);await open(7);
 assert((await pos()).gap>100,'읽다 나갈 긴 결과가 없어요');
 const draft=$('[data-in="th:7"]');
 await draft.fill('여기에 쓰고 있어요');
 await wait(350);
 await bd.evaluate(x=>x.scrollTop=(x.scrollHeight-x.clientHeight)*0.34);
 await wait(380);const before=await pos();await shot('middle');
 arrive(42);await open(42);const other=await pos();
 assert(other.gap>100,JSON.stringify(other));
 await bd.evaluate(x=>x.scrollTop=(x.scrollHeight-x.clientHeight)*0.68);
 await wait(350);const second=await pos();
 extra=4;await open(7);
 const returned=await pos();await shot('return');
 console.log('positions',width,JSON.stringify({first,before,other,returned}));
 assert.equal(await draft.inputValue(),'여기에 쓰고 있어요');
 assert.equal(returned.id,before.id);
 assert(Math.abs(returned.y-before.y)<5);
 await open(42);
 const again=await pos();
 assert.equal(again.id,second.id);
 assert(Math.abs(again.y-second.y)<5);
 await open(7);
 const viewport=page.viewportSize();
 await page.setViewportSize({...viewport,width:width>900?1180:Math.min(width+112,890)});
 await wait(750);
 const reflow=await pos();
 console.log('resize',width,reflow);
 assert.equal(reflow.id,before.id);
 await page.setViewportSize(viewport);await wait(500);
 const stash=await page.evaluate(()=>sessionStorage.getItem('plop.reading.v1'));
 assert(stash && !/기록|여기에/.test(stash));
 await page.reload({waitUntil:'domcontentloaded'});await wait(900);
 if(!await bd.isVisible())await open(7);
 const refresh=await pos();
 console.log('refresh',width,refresh);
 assert.equal(refresh.id,before.id);
 await open(42);
 removed=7000+Number(before.id);
 await open(7);
 const afterRemoval=await pos();
 console.log('removed',width,afterRemoval);
 assert(Math.abs(Number(before.id)-Number(afterRemoval.id))<=1);
 const latest=$('.pane:not([data-gone]) .thread-latest');
 await latest.click();await wait(400);
 assert(!await latest.isVisible());
 assert((await pos()).gap<=5);
 await open(42);await open(7);
 assert((await pos()).gap<=5);
 // 마지막 스크롤 이벤트가 오기 전에 뒤로 가도, 다 읽은 결과가 예전 중간 줄로 열리면 안 된다.
 await open(42);
 assert((await pos()).gap>100);
 await bd.evaluate(x=>{
   const leave=x.closest('.th-pg').querySelector('[data-act=back]') ||
     x.getRootNode().querySelector('.dr [data-act=page][data-v=workbench]');
   x.scrollTop=x.scrollHeight;
   leave.click();
 });
 await wait(570);
 await open(7);await open(42);
 const afterBack=await pos();
 assert(afterBack.gap<=5,JSON.stringify(afterBack));
 assert.deepEqual(errors,[]);
 console.log('OK',width);
 }catch(e){console.log('FAIL',width,e.message.slice(0,340),errors.slice(0,2),hits.slice(-12));await page.screenshot({path:out+'/failure-'+width+'.png'}); throw e}
 finally{await page.close()}
}
}finally{await browser.close()}
})().catch(()=>{process.exitCode=1});
