// Exercise the actual navigation and state stream. Routes are local, with no live permissions or jobs.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-live-');
console.log('Screenshots',out);
(async()=>{
 const engine=process.env.WK?webkit:chromium;
 const browser=await engine.launch({executablePath:process.env.WK||process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{for(const width of (process.env.SAMPLE?[1440]:[1440,980,768,390,320])){
  const page=await browser.newPage({viewport:{width,height:850},serviceWorkers:'block',colorScheme:width===768?'dark':'light'});
  page.setDefaultTimeout(4700);
  let errors=[],loads=0,expanded=0,deskLoads=0;
  page.on('pageerror',err=>errors.push(String(err)));
  const row=(id,phase,extra)=>({id,title:'사진 노출 조정',phase,project:'사진',updated:1754000000+id,...extra});
  const old=row(13,'run',{now:'이전 요청 확인 중'}), live=row(23,'run',{now:'밝기를 맞추고 있어요.'}), next=row(47,'run',{title:'관찰 일지에 사진 넣기',now:'사진을 고르고 있어요.'});
  const pins=Array.from({length:5},(_,i)=>row(i+1,'done',{pinned:true,title:'사진 기록 '+(i+1)}));
  const state={jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],inbox:{pending:[],count:0,new:0}};
  let cards=[old,...pins.slice(0,4)];
  await page.addInitScript(()=>{window.PLOP_API='';window.EventSource=class extends EventTarget{
   constructor(){super();window.stream=this;queueMicrotask(()=>{this.onopen?.({});this.dispatchEvent(new Event('open'))})}
   close(){}
  }});
  await page.route('**/*',r=>{
    const u=new URL(r.request().url()), k=u.pathname;
    if(u.origin!=='http://plop.test')return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
    let json={ok:true};
    if(k==='/projects/cards'){loads++;json={projects:[{name:'사진',state:'on',threads:cards}]}}
    if(k==='/inbox')json={me:[],new:[],count:0};
    if(k==='/state')json=state;
    if(k==='/threads'){
      const more=u.searchParams.get('project')==='사진';if(more)expanded++;
      json={threads:more?[old,...pins,row(18,'done',{title:'오래된 대화'})]:[]};
    }
    if(k==='/workbench')deskLoads++;
    if(k==='/workbench')json={version:1,items:[...(state.inbox.running||[]),...pins].map(r=>({...r,sub:r.now||'',model:'',engine:'',rev:0,draft:''}))};
    return r.fulfill({json});
  });
  try{
   const wd=page.locator('#wd'),ui=wd.locator('.app'),wait=ms=>page.waitForTimeout(ms);
   async function active(){
     return page.evaluate(()=>[13,23,47].filter(id=>window.plopWide.findT(id)[1]?.s==='run'));
   }
   async function snapshot(running,msgs=[]){
     state.inbox.running=running;state.msgs=msgs;
     await page.evaluate(value=>window.stream.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(value)})),state);
     await wait(1150);
   }
   await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
   await wd.locator('.home').first().waitFor();
   await wait(620);
   assert.deepEqual(await active(),[13]);
   if(width===1440){
     await wd.locator('.dr [data-pj="사진"]').click();
     await wait(450);
     assert.ok(expanded);
     const n=loads;
     cards=[row(13,'done',{pending_app:true}),...pins.slice(0,4)];
     await page.evaluate(()=>window.dispatchEvent(new Event("plop-reconnected")));
     await wait(1480);
     assert.ok(loads>n);
     console.log('expanded + refreshed',await active());
     if(!process.env.SAMPLE)assert.deepEqual(await active(),[]);
     await page.evaluate(()=>window.plopWide.go('plop'));
   }
   cards=pins;
   await snapshot([live]);
   console.log('outside first five',await active());
   await page.screenshot({path:out+'/live-'+width+'.png'});
   if(!process.env.SAMPLE)assert.deepEqual(await active(),[23]);
   await snapshot([]);
   await page.evaluate(()=>window.dispatchEvent(new Event("plop-reconnected")));
   await wait(1250);
   console.log('finished + late response',await active());
   await page.screenshot({path:out+'/end-'+width+'.png'});
   if(process.env.SAMPLE) continue;
   assert.deepEqual(await active(),[]);
   await snapshot([live,next]);
   assert.deepEqual(await active(),[23,47]);
   if(width===1440){
     assert.equal(await wd.locator('.rail [data-act="thread"]:visible').count(),2);
     assert.match(await wd.locator('.rail').innerText(),/밝기를 맞추고/);
   }else{
     await page.evaluate(()=>window.plopWide.go('workbench'));
     if(width<=900) await wd.locator('.work-desk .phone-find [data-in=wbQuery]').waitFor();
     await wd.locator('.work-desk [data-in=wbQuery]').fill('기록 3');
     await page.evaluate(()=>window.plopWide.go('plop'));
     await wait(650);
     // 824: 좁은 첫 화면은 아이폰처럼 점 하나. 작업실은 서랍에서 열어 '하는 중'을 고른다.
     if(width<=900){
       assert.equal(await wd.locator('.home-dot').evaluate(n=>n.classList.contains('on')),true);
       await page.evaluate(()=>window.plopWide.go('workbench'));
       await wd.locator('.work-desk [data-in=wbQuery]').fill('');
       await wd.locator('.wb-tabs [data-v="run"]').click();
     }else{
       const quick=wd.locator('.home-quick:visible'), b=await quick.boundingBox();
       assert.ok(b && b.x>=0 && b.x+b.width<=width);
       await quick.click();
     }
     await wd.locator('.wb-tabs [data-v="run"][aria-pressed="true"]').waitFor({state:'attached'});
     await wd.locator('.wb-open').first().waitFor();
     assert.equal(await wd.locator('.wb-open').count(),2);
     assert.equal(await page.evaluate(()=>window.plopWide.state().page),'workbench');
     const reads=deskLoads;
     await snapshot([{...live,now:'명암 확인 중'},next]);
     assert.equal(deskLoads,reads);
     await snapshot([live]);
     await wd.locator('.wb-open[data-id="47"]').waitFor({state:'detached'});
     assert.equal(await wd.locator('.wb-open').count(),1);
     await page.evaluate(()=>window.plopWide.go('plop'));
     await wait(550);
     await page.evaluate(()=>window.plopWide.go('workbench'));
     const q=wd.locator('.work-desk [data-in=wbQuery]');
     await q.waitFor();
     if(width>900){
       assert.equal(await q.inputValue(),'기록 3');
       assert.equal(await wd.locator('.wb-tabs [data-v="all"]').getAttribute('aria-pressed'),'true');
     }
     await page.evaluate(()=>window.plopWide.go('plop'));
     await wait(550);
   }
   await snapshot([], [{id:93,agent:'review',kind:'ask',waiting:true,unread:true,text:'확인 후 이어갈까요?',options:['네','아니요']}]);
   await page.screenshot({path:out+'/ask-'+width+'.png'});
   const mine=ui.locator('.home [data-act="page"][data-v="inbox"]:visible');
   assert.equal(await mine.count(),1);
   await mine.click();
   await wd.locator('.inbox').first().waitFor();
   assert.equal(await page.evaluate(()=>window.plopWide.state().page),'inbox');
   assert.deepEqual(errors,[]);
   console.log('OK',width);
  }catch(e){
   console.log('FAIL',width,errors.slice(0,2),await page.evaluate(()=>document.querySelector('#wd')?.shadowRoot?.querySelector('.app')?.innerText?.slice(-255)),String(e).slice(0,340));
   await page.screenshot({path:out+'/failed-'+width+'.png'});process.exitCode=1;
  }finally{await page.close()}
 }}finally{await browser.close()}
})().catch(e=>{console.log(String(e));process.exitCode=1});
