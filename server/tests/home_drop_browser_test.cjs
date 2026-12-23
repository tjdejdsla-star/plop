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
     return {x,y,hit:document.elementFromPoint(x,y)?.id,meta:j?._lab?.querySelector('.m')?.textContent,r:b.r}
   };window.__plop={`)});
   if(/^\/(sounds\/|fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(root+'/web'+k))return r.fulfill({path:root+'/web'+k});
   return r.fulfill({json:k==='/state'?state:k==='/threads'?{threads:[]}:k==='/projects/cards'?{projects:[]}:{}});
 });
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
 const snap=id=>page.evaluate(id=>window.__testDrop(id),id);
 const meta=()=>page.locator('#labels .lab .m').allTextContents();
 const sound=()=>page.evaluate(()=>__plop.snd().log.map(x=>x[1]));
 const click=async id=>{
   await page.waitForFunction(id=>window.__testDrop(id)?.r>3,id);
   const b=await snap(id);
   await page.mouse.click(b.x,b.y);
   await page.waitForTimeout(650);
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
   const before=await sound();
   await click(0);
   assert.ok((await sound()).slice(before.length).includes('press'));
   await page.waitForTimeout(1050);
   await page.evaluate(st=>{
     st.msgs=[{id:408,agent:'codex',from:'agent',level:2,unread:true,text:'기한 도착'}];
     events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(st)}));
   },state);
   await page.waitForFunction(()=>__plop.snd().log.some(([,name])=>name==='due'));
   assert.deepEqual(errors,[]);
   console.log('PASS',width,await sound(),await page.evaluate(()=>played.length));
 }catch(e){console.error({width,errors,meta:await meta(),sound:await sound(),first:await snap(1),group:await snap('grp:전시')});throw e}
 await page.close()
}
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
