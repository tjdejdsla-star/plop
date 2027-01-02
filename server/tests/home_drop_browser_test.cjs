// Use a synthetic stream and intercept Web Audio before it reaches the speakers.
const fs=require('node:fs'), assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const root=process.env.PLOP_ROOT||__dirname+'/..';
const html=fs.readFileSync(process.env.PLOP_HTML||root+'/web/index.html','utf8');
const job=(id,topic,model,title,engine='Codex')=>({id,topic,title,raw:title,status:'running',step:2,engine,
  pick:{label:engine,engine,model_label:model,effort:'high',effort_label:'높음'},
  plan:[{t:'자료 확인',s:'d'}, {t:'공통 주제 찾기 · '+engine+' · '+model+' · 높음',s:'c',who:engine,model_label:model}]});
const jobs=[job(1,'산책','GPT-6-luna','산책 코스 정리'),job(2,'전시','GPT-6-astra','안내문 정리'),
  job(3,'전시','Sonnet 5.5','사진 정리','Claude'), job(4,'전시','Neon','글 정리','Gemini'),job(5,'전시','GPT-6-astra','표 수정')];
const state={jobs,worker:'busy',asks:[],done:[],msgs:[],talk:[],mine:[],agents:[],today:[],inbox:{count:0,pending:[]}};
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--disable-background-networking']});
try{
for(const width of [390,1280]){
 const page=await browser.newPage({viewport:{width,height:920},serviceWorkers:'block'});
 const errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 page.setDefaultTimeout(16000);
 await page.addInitScript(require(root+'/tests/stream_fixture.cjs'),state);
 await page.addInitScript(()=>{
   localStorage.plop9snd=JSON.stringify({ui:1,pk:'gpt',s:'mid'});
   window.played=[];
   AudioBufferSourceNode.prototype.start=function(){if(this.buffer) played.push(this.buffer.duration)};
 });
 await page.route('**/*',r=>{
   const u=new URL(r.request().url()), k=u.pathname;
   if(u.origin!=='http://plop.test')return r.abort();
   if(k==='/')return r.fulfill({contentType:'text/html',body:html.replace('window.__plop={',`window.__testDrop=(id)=>{
     const j=D.jobs.find(x=>x.id===id),b=id===0?main:j?._ball, rect=view.getBoundingClientRect();
     if(!b)return null;
     const x=rect.left+b.x*rect.width/W,y=rect.top+b.y*rect.height/H;
     return {x,y,anchor:b.by,hit:document.elementFromPoint(x,y)?.id,meta:j?._lab?.querySelector('.m')?.textContent,r:b.r}
   };window.__plop={`)});
   if(/^\/(sounds\/|fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(root+'/web'+k))return r.fulfill({path:root+'/web'+k});
   return r.fulfill({json:k==='/state'?state:k==='/threads'?{threads:[]}:k==='/projects/cards'?{projects:[]}:{}});
 });
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
 const snap=id=>page.evaluate(id=>window.__testDrop(id),id);
 const meta=()=>page.locator('#labels .lab .m').allTextContents();
 const sound=()=>page.evaluate(()=>__plop.snd().log.map(x=>x[1]));
 const click=async (id,delay=650)=>{
   await page.waitForFunction(id=>window.__testDrop(id)?.r>3,id);
   const b=await snap(id);
   await page.mouse.click(b.x,b.y);
   await page.waitForTimeout(delay);
 };
 // 접었다가 방울이 돌아오는 도중 다시 연다. 글자가 보이는 모든 장면을 검사한다.
 const fold=async(longList=false)=>{
   await page.evaluate(()=>{
     window.framesSeen={count:0,overlap:0,top:[],ball:[]};
     const m=framesSeen;
     function frame(){
       const rows=[...document.querySelectorAll('#labels .lab:not([hidden]), #hint.wq-more:not(.off)')]
         .filter(el=>Number(getComputedStyle(el).opacity)>.03)
         .map(el=>el.getBoundingClientRect()).filter(r=>r.height).sort((a,b)=>a.top-b.top);
       if(rows.length){
         m.count++; m.top.push(rows[0].top); m.ball.push(__testDrop(0).anchor);
         rows.slice(1).forEach((r,i)=>{m.overlap=Math.max(m.overlap,rows[i].bottom-r.top)});
       }
       m.tick=requestAnimationFrame(frame);
     }
     frame();
   });
   for(const [delay,opened] of [[650,true],[90,false],[650,true],[650,false]]){
     await click('grp:전시',delay);
     if(opened){
       assert.equal(await page.locator('#labels .lab.child:visible').count(),4);
       if(longList){
         const more=page.locator('#labels .grpmore:visible');
         assert.match(await more.innerText(),/남은 9개/);
         const r=await more.boundingBox();
         await page.mouse.click(r.x+35,r.y+10);
         await page.waitForTimeout(650);
         await page.waitForSelector('#hint.wq-more:not(.off)');
         assert.ok(await page.locator('#labels .lab.child:visible').count()>4);
       }
     }
   }
   const m=await page.evaluate(()=>{cancelAnimationFrame(framesSeen.tick);return framesSeen});
   const range=a=>Math.max(...a)-Math.min(...a);
   assert.ok(m.count>10 && m.overlap<.5,'겹친 글자 높이 '+m.overlap);
   assert.ok(range(m.top)<1,'목록 시작점 이동 '+range(m.top));
   // 평소의 호흡과 포인터를 따라가는 움직임은 유지한다. 배치 기준점은 움직이지 않아야 한다.
   assert.equal(range(m.ball),0,'물방울 기준점 이동 '+range(m.ball));
   assert.equal(await page.locator('#labels .lab.child').count(),0);
 };
 try{
   await page.waitForFunction(()=>window.__testDrop?.(1)?.r>4);
   await page.waitForTimeout(1100);
   const shots=async name=>{if(process.env.SHOTS)await page.screenshot({path:process.env.SHOTS+'/'+name+'-'+width+'.png'})};
   await shots('home');
   const clean=async()=>assert.doesNotMatch((await meta()).join(' '),/Codex|Claude|Neon|Sonnet|GPT-|높음/);
   await clean();
   assert.deepEqual(await sound(),[]);
   await click(1);
   assert.match((await snap(1)).meta,/GPT-6-luna/);
   assert.deepEqual(await sound(),['open']);
   await click(1); await clean();
   await click('grp:전시'); await clean();
   await click(2);
   assert.match((await snap(2)).meta,/GPT-6-astra/);
   await shots('expanded');
   await click(3);
   assert.doesNotMatch((await snap(2)).meta,/GPT-/);
   assert.match((await snap(3)).meta,/Sonnet 5.5/);
   await click(3); await clean();
   await click('grp:전시'); await clean();
   await fold();
   const before=await sound();
   await click(0);
   assert.ok((await sound()).slice(before.length).includes('press'));
   await page.waitForTimeout(1050);
   await page.evaluate(st=>{
     st.msgs=[{id:408,agent:'codex',from:'agent',level:2,unread:true,text:'기한 도착'}];
     events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(st)}));
   },state);
   await page.waitForFunction(()=>__plop.snd().log.some(([,name])=>name==='due'));
   if(width===390){
     const moreJobs=Array.from({length:13},(_,i)=>job(20+i,'전시','GPT-6-astra','작품별 소개 글과 전시 안내문 다듬기 '+(i+1)));
     moreJobs.push(job(40,'여행','Neon','교통편'),job(41,'여행','Neon','숙소'),jobs[0]);
     await page.evaluate(st=>events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(st)})),{...state,jobs:moreJobs});
     await page.waitForTimeout(1600);
     await fold(true);
   }
   assert.deepEqual(errors,[]);
   console.log('PASS',width,await sound(),await page.evaluate(()=>played.length));
 }catch(e){console.error({width,errors,meta:await meta(),sound:await sound(),first:await snap(1),group:await snap('grp:전시')});throw e}
 await page.close()
}
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
