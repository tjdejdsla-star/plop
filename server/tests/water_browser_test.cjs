// Test the production HTML against an isolated in-memory plop. All browser requests are intercepted.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const pageHTML=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');

const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[{id:82,role:'me',text:'오늘은 뭐부터 할까?',done:true},{id:83,role:'hub',text:'오전에 잡힌 회의가 없어요. 먼저 발표 자료를 마무리할까요?',done:true,engine:'codex'}],mine:[],today:[],agents:[],inbox:{count:0,new:0,pending:[]}};
const answers={'/state':state,'/inbox':{me:[],new:[],count:0},'/projects/cards':{projects:[]},'/threads':{threads:[]},'/workbench':{version:1,items:[]}};
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const mode of ['normal','wide','reduce','fallback']){
 const width=mode==='wide'?1280:390;
 const dark=width>900;
 const page=await browser.newPage({reducedMotion:mode==='reduce'?'reduce':'no-preference',colorScheme:dark?'dark':'light',viewport:{width,height:880},serviceWorkers:'block'}); page.setDefaultTimeout(11000);
 const errors=[], writes=[];

 page.on('pageerror',e=>errors.push(e.message.slice(0,120)));
 // Keep the stream open throughout the animation. A closed SSE response triggers offline recovery.
 await page.addInitScript(state=>{
   window.PLOP_API='';
   window.played=[];
   AudioBufferSourceNode.prototype.start=function(){ if(this.buffer) played.push(this.buffer.duration) };
   window.EventSource=class extends EventTarget {
     constructor(){super(); this.id=setInterval(()=>this.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(state)})),1500)}
     close(){clearInterval(this.id)}
   };
 },state);
 if(mode==='fallback')await page.addInitScript(()=>{
   const original=HTMLCanvasElement.prototype.getContext;
   HTMLCanvasElement.prototype.getContext=function(type,...options){return /webgl/.test(type)?null:original.call(this,type,...options)};
 });
 await page.route('**/*',r=>{
   const u=new URL(r.request().url()); if(u.origin!=='http://plop.test')return r.abort();
   const k=u.pathname;
   if(k.startsWith('/sounds/')||k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:__dirname+'/../web'+k});
   if(r.request().method()==='POST') writes.push(k);
   if(k==='/')return r.fulfill({contentType:'text/html',body:pageHTML.replace('window.__plop={',`
 // Counts exist only inside this intercepted test response.
 let switches=[];
 const doFall=bubFall,doAbsorb=feint;
 bubFall=function(...args){const ok=doFall(...args);if(ok)switches.push('out');return ok};
 feint=function(b,kind,opts){switches.push(kind);return doAbsorb(b,kind,opts)};
 window.__waterTab=name=>show(name);
 window.__water=()=>{let r=view.getBoundingClientRect(), x=r.left+main.x*r.width/W,y=r.top+main.y*r.width/W;return {copies:mirStat.drawn,lens:gl?gl.getUniform(gl.getParameter(gl.CURRENT_PROGRAM),U.uTex):null,switches,x,y,r:main.r,hit:document.elementFromPoint(x,y)?.id,gl:!!gl,fastGL,talkOn,bubLive,flowOn,reduce,j:tkLog.querySelector('.tk-plop')?._j?.st,balls:balls.filter(b=>b.free).length,count:talkList().length}}; window.__plop={`)});
   return r.fulfill({json:answers[k]||{ok:true}});
 });
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});


 const snap=()=>page.evaluate(()=>window.__water());
 try {
   await page.waitForFunction(()=>window.__water&&window.__water().count===2&&window.__water().r>48);
   await page.waitForTimeout(1300);
   const start=await snap();
   const animated=mode==='normal'||mode==='wide';
   assert.equal(start.reduce,mode==='reduce');
   if(mode==='fallback')assert.equal(start.gl,false);
   if(animated)assert.ok(start.gl);
   const variants=mode==='normal' ? ['arc','twice','round','tap','bounce','glide'] : ['glide'];
   for(const [i,absorb] of variants.entries()){
     const pop=['glide','tear','spit','again','twin','drip'][i];
     await page.evaluate(fx=>window.plopFx=fx,{absorb,pop});
     const heard=()=>page.evaluate(()=>__plop.snd().log.map(row=>row[1]));
     const before=(await heard()).length;
     const here=await snap();await page.mouse.click(here.x,here.y);
     await page.waitForFunction(()=>window.__water().talkOn);
     await page.locator('#tkLog .tk-plop').last().waitFor();
     if(animated){
       await page.waitForFunction(()=>window.__water().j===3);
       await page.waitForTimeout(690);
     }
     const open=await snap();
     const rect=await page.locator('#tkDrop').boundingBox();
     await page.mouse.click(rect.x+rect.width/2,rect.y+rect.height/2);
     await page.waitForFunction(()=>!window.__water().talkOn);
     if(animated)await page.waitForFunction(n=>window.__water().j===0&&window.__water().balls===n,start.balls);
     await page.waitForTimeout(560);
     const end=await snap();
     if(animated){assert.equal(open.switches.at(-1),'out');assert.equal(end.switches.at(-1),absorb);assert.equal(end.switches.length,2*(i+1))}
     else assert.deepEqual(end.switches,[]);
     assert.equal(end.count,2);
     assert.deepEqual(errors,[]);
     assert.ok(!writes.some(k=>/talk|capture/.test(k)));
     const motion=(await heard()).slice(before);
     if(mode!=='reduce'){
       for(const cue of ['press','answer','soak','join']) assert(motion.includes(cue),mode+' '+pop+' '+motion);
       assert.equal(motion.filter(cue=>cue==='answer').length,1);
       if(animated) assert(motion.includes('pinch'));
     }
     console.log('OK',mode,pop,absorb,motion.join(' '));
   }
   if(mode==='normal'){
     await page.evaluate(()=>window.plopFx={pop:'tear'});
     const pos=await snap(); await page.mouse.click(pos.x,pos.y);
     await page.waitForFunction(()=>window.__water().j===1);
     await page.locator('#tkDrop').click();
     await page.waitForFunction(n=>{const w=window.__water(); return !w.talkOn&&w.j===0&&w.balls===n},start.balls);
     const final=await snap();
     assert.deepEqual(final.switches.slice(-2),['out','arc']);
     assert.deepEqual(errors,[]);
     console.log('OK close during separation');
     for(const tab of ['ask','use','flow']){
       await page.evaluate(name=>window.__waterTab(name),tab);
       await page.waitForFunction(home=>window.__water().flowOn===home,tab==='flow');
       const frames=await page.evaluate(async()=>{
         const values=[];
         for(let i=0;i<18;i++){
           await new Promise(requestAnimationFrame);
           const {lens,copies}=window.__water();
           values.push([lens,copies]);
         }
         return values;
       });
       if(tab==='flow'){
         assert.ok(frames.every(([lens,count])=>lens===0 && count>0),JSON.stringify(frames));
       }else{
         // Only the home tab uses the lens. The lifetime draw counter must stay unchanged elsewhere.
         assert.ok(frames.every(([lens,count])=>lens===2 && count===frames[0][1]),JSON.stringify(frames));
       }
     }
     assert.deepEqual(errors,[]);
     console.log('OK isolated tab texture');
   }
 }catch(e){console.error(mode,errors.slice(0,2),await snap().catch(()=>null));throw e}
 await page.close();
}
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
