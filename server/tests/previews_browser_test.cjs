// Test the production HTML against an isolated in-memory plop. All browser requests are intercepted.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const pageHTML=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8')
 .replace('<head>','<head><script>window.PLOP_API=""</script>')
 .replace('</nav>\n    </div>\n  </div>\n</div>', `$&<script>
  window.bootCheck=['.brief','.island','.status'].every(s=>getComputedStyle(document.querySelector(s)).display==='none')
    &&getComputedStyle(document.querySelector('body>.stage')).visibility==='hidden'
  </script>`);
const out=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-browser-');
console.log('Screenshots',out);
const done=[{id:7,title:'7번 결과',summary:'사진 확인 완료',day:'2026-12-12',at:'12:30'}, {id:41,fresh:true,title:'41번 결과',summary:'모임 확인 완료',day:'2026-12-12',at:'12:15'}];
const threads=[{id:7,title:'모임 자료',project:'모임',phase:'new',end:{job:41,head:'모임 확인 완료'},updated:Date.now()/1000},{id:42,title:'사진 작업',project:'사진',phase:'done',end:{job:7},updated:Date.now()/1000}];
const state={asks:[],jobs:[],done,worker:'idle',msgs:[],talk:[
 {id:80,role:'me',text:'이번 작업은 어디까지 됐어?',done:true},
 {id:81,role:'hub',text:'사진을 정리하고 각 장면에 설명을 붙였어요.',done:true},
 {id:82,role:'hub',text:'가로 사진 두 장을 나란히 두었습니다.',done:true},
 {id:83,role:'hub',text:'전시 소개글도 함께 확인할 수 있어요.',done:true},
 {id:84,role:'hub',text:'일로 맡겼어요',done:true,extra:{trace:{jobs:[625]}}},
 {id:85,role:'hub',text:'결과를 확인해 주세요.',done:true}
 ],mine:[],today:[],agents:[],inbox:{count:0,new:1,pending:[]}};
const answers={'/state':state,'/inbox':{me:[],new:threads.slice(0,1),count:0},'/projects/cards':{projects:threads.map(t=>({name:t.project,state:'on',threads:[t]}))},'/threads':{threads},'/jobs/41':{job:done[1]},'/jobs/7':{job:done[0]},'/health':{ok:true,worker:'idle'}};
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const width of (process.env.WIDTHS||"1440,390,980").split(",").map(Number)){
 const dark=width===980||width===768;
 const page=await browser.newPage({colorScheme:dark?'dark':'light',viewport:{width,height:880},serviceWorkers:'block'}); page.setDefaultTimeout(6000);
 const errors=[], hits=[], writes=[];let gone=false;
 const rows=threads.map((t,i)=>({...t,engine:i?'local':'codex',model:i?'Qwen':'GPT-5.4',rev:0,draft:'',pinned:false,sub:''}));
 const load=async()=>page.locator('#wd [data-act="wbOpen"]:visible').first().waitFor();
 page.on('pageerror',e=>errors.push(e.message.slice(0,120)));
 await page.addInitScript(()=>{
   window.EventSource=class extends EventTarget {
     constructor(){super();window.events=this;queueMicrotask(()=>this.onopen?.())}
     close(){}
   };
 });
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
   if(k==='/done/625/doc')return r.fulfill({json:{title:'밝기 비교',blocks:[
     {t:'h',text:'밝기 비교',level:1},{t:'p',text:'어두운 배경에서도 글자가 읽혀요.'}
   ]}});
   if(k==='/jobs/625')return r.fulfill({json:{job:{id:625,title:'플롭 방울 디자인 개선하기',status:gone?'canceled':'running',topic:'모임',step:4,plan:[],notes:[],now:'하는 중'}}});
   if(k==='/threads/7')return r.fulfill({json:{...threads[0],delivery:[{job:625,events:[
      {stage:'wait',text:'수정 요청을 저장했어요.',at:1764000000},
      {stage:'test',text:'기기별 동작을 확인하고 있어요.',at:1764000100}
    ]}],cards:3,items:[{kind:'step',job:625,round:1,t:'플롭 방울 디자인 개선하기',s:'r',now:'하는 중',ai:'codex',model:'gpt-5.4',plan:[]},{
     kind:'talk',who:'hub',id:85,done:true,text:'전시 사진 두 장과 웹 시안, 소개글입니다.',at:Date.now()/1000,
     media:[{kind:'image',url:'/samples/1',caption:'해안선'},{kind:'image',url:'/samples/2',caption:'저녁빛'},
       {kind:'page',url:'/sample-site',thumb:'/samples/0',caption:'사진전 웹 시안'},
       {kind:'doc',url:'/sample-doc',caption:'전시 소개글'}]}]}});
   if(k.startsWith('/samples/')) {
     const color=['#45676b','#6a8b96','#c17952'][Number(k.at(-1))];
     const svg='<svg xmlns="http://www.w3.org/2000/svg" width="900" height="480"><rect width="100%" height="100%" fill="'+color+'"/><circle cx="680" cy="175" r="65" fill="#ffdaad"/><path d="M0,370 L280,220 L640,380 L900,190 V480 H0" fill="#101d24"/><path d="M0,310 Q290,270 810,480 H0" fill="#233a43"/></svg>';
     return r.fulfill({contentType:'image/svg+xml',body:svg});
   }
   if(k==='/sample-doc'&&!u.search)return r.fulfill({json:{title:'해안에서 보낸 오후',blocks:[
     {t:'p',text:'빛이 바뀌는 저녁, 한 장소에서 찍은 두 장의 사진을 나란히 놓았습니다.'},
     {t:'li',text:'표지 사진과 전시 순서 검토'}]}});
   if(k==='/sample-doc'||k==='/sample-site')return r.fulfill({contentType:'text/html',body:'<!doctype html><meta charset="utf-8"><h1>해안에서 보낸 오후</h1>'});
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
 await page.waitForTimeout(680);
 assert.equal(await page.evaluate(()=>window.bootCheck),true,'live boot must hide mock controls before application code');
 assert.equal(await page.locator('body>.stage').isVisible(),true);
 await button('talk').click();
 await page.locator('#talk.on #tkLog .tk-plop').last().waitFor();
 await page.waitForTimeout(1800);
 const gaps=await page.locator('#tkLog [data-id]').evaluateAll(nodes=>nodes.map(n=>n.getBoundingClientRect()).slice(1).map((r,i)=>r.top-nodes[i].getBoundingClientRect().bottom));
 assert(gaps.length===5&&gaps[0]>=28&&gaps[1]>=(width>900?24:20)&&gaps[2]>=(width>900?24:20),JSON.stringify(gaps));
 if(width===980)assert((await page.locator('#tkLog').boundingBox()).width>540);
 assert.equal(await page.locator('#wd .stg-tools [data-act="talk"]:visible').count(),0);
 await page.screenshot({path:out+'/bubbles-'+width+'.png'});
 await page.locator('#tkDrop').click();
 await page.waitForTimeout(700);
 if(width<=900) await $('.drshow').click();
 const mode=await page.locator('#wd .dr').first().evaluate(el=>getComputedStyle(el).colorScheme);
 assert.equal(mode,dark?'dark':'light');
 if(width<=900){await $('.dr-more').click();await page.waitForTimeout(420)}
 if(width<=900){
 const fold=$('.dr .tw');
 await fold.waitFor();
 const bounds=await fold.evaluate(btn=>{
    const row=btn.closest('.li'), g=row.querySelector('.go').getBoundingClientRect();
    const a=btn.getBoundingClientRect(), r=row.getBoundingClientRect();
    return [g.right<=a.left+0.1,r.top<=a.top+0.1,r.bottom>=a.bottom-0.1];
 });
 assert(bounds.every(Boolean),JSON.stringify(bounds));
 }
 await $('.dr [data-act="page"][data-v="workbench"]').click();
 await load();
 await page.waitForTimeout(520);
 await button('wbOpen',7).click();
 const history=page.locator('.wd-th .app-history[data-job="625"]:visible').first();
 await history.waitFor();
 assert((await history.innerText()).includes('기기별 동작'));
 const disclosure=history.locator('button');
 await disclosure.evaluate(btn=>{btn.click();btn.click();btn.click()});
 await page.waitForTimeout(350);
 assert.equal(await disclosure.getAttribute('aria-expanded'),'true');
 assert(await history.locator('.fold-b').isVisible());
 await disclosure.click(); await page.waitForTimeout(320);
 assert(!(await history.locator('.fold-b').isVisible()));
 const img=page.locator('.wd-th .md-photo img:visible').first();
 await img.waitFor();
 await page.locator('.wd-th .md-excerpt:visible').first().waitFor();
 await page.waitForTimeout(780);
 await page.screenshot({path:out+'/media-'+width+'.png'});
 const card=page.locator('.wd-th .md-page:visible').first();
 const grid=page.locator('.wd-th .md-photos:visible').first();
 assert.equal(await grid.locator('img').count(),2);
 assert((await card.boundingBox()).width<=width);
 assert.equal(await page.locator('.md-excerpt script').count(),0);
 assert.equal(await page.locator('.wd-th .md-doc:visible').first().innerText().then(s=>s.includes('전시 순서')),true);
 const job=page.locator('.wd-th .rc-step [data-rc=job]:visible').first();
 const pane=page.locator('#wd #mn .pane:not([data-gone])').last();
 const boundsBefore=await pane.boundingBox();
 await job.focus();
 await job.click();
 await page.locator('#sheet.on').waitFor();
 await page.waitForTimeout(800);
 await page.evaluate(st=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(st)})),state);
 await page.waitForTimeout(500);
 assert(await page.locator('#sheet.on').isVisible());
 assert(await page.locator('#shT').innerText().then(t=>t.includes('방울 디자인')));
 await page.screenshot({path:out+'/job-'+width+'.png'});
 const inspect=await page.locator('#sheet.on').evaluate(el=>{
   const r=el.getBoundingClientRect(),css=getComputedStyle(el);
   return {x:r.left,w:r.width,h:r.height,radius:css.borderRadius,transform:css.transform};
 });
 if(width>900){
   const midpoint=boundsBefore.x+boundsBefore.width/2;
   assert(Math.abs(inspect.x+inspect.w/2-midpoint)<=1&&inspect.w<=680&&inspect.w<boundsBefore.width&&inspect.h<=680&&inspect.h>130,JSON.stringify({inspect,boundsBefore}));
   assert.equal(inspect.radius,'14px');
 }else{
 assert(Math.abs(inspect.x-boundsBefore.x)<=1&&Math.abs(inspect.w-boundsBefore.width)<=1&&inspect.h===880,JSON.stringify({inspect,boundsBefore}));
 assert.equal(inspect.radius,'0px');
 }
 assert.equal(inspect.transform,'none');
 assert.equal(await pane.evaluate(el=>el.inert),true);
 await page.keyboard.press('Escape');
 await page.locator('#sheet.on').waitFor({state:'hidden'});
 assert.equal(await pane.evaluate(el=>el.inert),false);
 assert(await job.isVisible());
 assert(await job.evaluate(el=>el===document.activeElement));
 gone=true;await job.click();
 await page.locator('#sheet.on #shK').filter({hasText:/그만둠/}).waitFor();
 assert.match(await page.locator('#shB').innerText(),/그만뒀어요/);
 gone=false;await page.locator('#sheet .sh-x').first().click();
 await page.locator('#sheet.on').waitFor({state:'hidden'});
 await job.click();
 await page.locator('#sheet.on').waitFor();
 const complete={...state,done:[{id:625,title:'플롭 방울 디자인 개선하기',summary:'시안을 정리했습니다.',file:{kind:'text',name:'결과',url:'/jobs/625/file'},
     next:[{do:'open',label:'문서 열기',place:'dock'}],at:'14:30',day:'2026-12-12'},...done]};
 await page.evaluate(st=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(st)})),complete);
 await page.locator('#sheet.on #shK').filter({hasText:/끝남/}).waitFor();
 assert.equal(await page.locator('#shT').innerText(),'플롭 방울 디자인 개선하기','the title stays when the work is done');
 const body=page.locator('#sheet.on .inline-report');
 await body.getByText('어두운 배경에서도 글자가 읽혀요.').waitFor();
 assert.equal(await body.getByText('밝기 비교',{exact:true}).count(),1);
 assert.equal(await page.locator('#sheet.on').getByText('문서 열기',{exact:true}).count(),0);
 await page.locator('#sheet .sh-x').first().click();
 await page.locator('#sheet.on').waitFor({state:'hidden'});
 await card.click();
 const viewer=page.locator('.vw.on:visible').first();
 await viewer.waitFor();
 const frame=viewer.locator('iframe').first();
 assert.equal(await frame.getAttribute('sandbox'),'allow-scripts');
 assert((await frame.boundingBox()).height>300);
 await page.waitForTimeout(380);
 await page.screenshot({path:out+'/html-'+width+'.png'});
 await viewer.locator('.vw-x').first().click();
 await viewer.waitFor({state:'hidden'});
 await page.locator('.wd-th .md-photo:visible').first().focus();
 await page.keyboard.press('Enter');
 await viewer.locator('.vw-z img').first().waitFor();
 const controls=viewer.locator('.vw-zoom-bar').first();
 await controls.getByText('확대',{exact:true}).click();
 assert(await viewer.locator('.vw-z.zoomed').count());
 await controls.getByText('화면 맞춤',{exact:true}).click();
 await viewer.locator('.vw-x').first().click();
 await viewer.waitFor({state:'hidden'});
 await page.locator('.wd-th .md-doc:visible').first().click();
 await viewer.locator('iframe').first().waitFor();
 assert(!writes.some(k=>k==='/capture'||k.startsWith('/ask/')));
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
