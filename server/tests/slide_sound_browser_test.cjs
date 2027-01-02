// The model and effort sliders' sounds: one per dot reached, short ones when flying past, and the finish sound with the ring.
// The page's clock is stepped by hand, so what is heard does not depend on how fast this computer draws.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost',all=['low','medium','high','xhigh','max'];
const choice=(id,name,efforts=all,finish=true)=>({id,name,efforts,finish});
const ladder=[choice('opus','Opus'),choice('neon','Neon',all.slice(0,3),false)],engines=[{name:'claude',label:'Claude',ok:true,ladder,choices:ladder}];
const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines,firstrun:{show:false,todo:[{id:'send',done:true}]}};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 try{
  const errors=[];
  async function open(pack,calm){
   const page=await browser.newPage({viewport:{width:1180,height:800},serviceWorkers:'block',locale:'ko-KR',reducedMotion:calm?'reduce':'no-preference'});page.setDefaultTimeout(20000);
   page.on('pageerror',e=>errors.push(e.stack||String(e)));
   await page.addInitScript(require('./stream_fixture.cjs'),state);
   await page.addInitScript(pack=>{
    localStorage.plop9snd=JSON.stringify({pk:pack});
    const raf=window.requestAnimationFrame.bind(window),real=performance.now.bind(performance);
    window.T={on:false,now:0,q:[],played:0};
    performance.now=()=>T.on?T.now:real();
    // 실시간으로 이미 예약한 다음 프레임도 수동 시계가 이어받아야 첫 이동이 빠지지 않는다.
    window.requestAnimationFrame=f=>T.on?T.q.push(f):raf(t=>T.on?T.q.push(f):f(t));
    window.manualClock=()=>new Promise(resolve=>raf(now=>{T.now=now;T.on=true;raf(resolve)}));
    window.run=ms=>{for(let i=0;i<ms/8;i++){T.now+=8;const q=T.q;T.q=[];for(const f of q)f(T.now)}};
    Element.prototype.setPointerCapture=()=>{};
    AudioBufferSourceNode.prototype.start=function(){T.played++};
   },pack);
   await page.route('**/*',r=>{
    const u=new URL(r.request().url()),k=u.pathname;
    if(u.origin!==origin)return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
    if(k==='/i18n.js'||k.startsWith('/fonts/')||k.startsWith('/sounds/'))return r.fulfill({path:web+k});
    if(k==='/engines')return r.fulfill({json:{engines}});
    if(k==='/desktop')return r.fulfill({json:{version:1,permission:{level:'basic',level_threads:{}},items:[],assignmentLimit:12,projects:[]}});
    return r.fulfill({json:k==='/state'?state:{ok:true}})
   });
   const bank=page.waitForResponse(r=>r.url().includes('/sounds/'));
   await page.goto(origin+'/');await page.locator('#engine button').click();await bank;
   const menu=page.locator('#layer .sheet');await menu.getByRole('button',{name:'Claude',exact:true}).click();
   const at=name=>menu.getByRole('slider',{name}).elementHandle(),effort=await at('노력 정도'),model=await at('모델');
   await page.waitForFunction(()=>__plop.snd().state==='running');await page.waitForTimeout(900);
   await page.evaluate(()=>manualClock());
   // what one action is heard as
   const heard=async(act,...a)=>{
    const n=await page.evaluate(()=>{run(1500);T.played=0;return __plop.snd().log.length});await act(...a);
    return page.evaluate(n=>{run(1500);return [__plop.snd().log.slice(n).map(x=>x[1]).join(' '),T.played]},n)
   };
   const press=(el,key)=>el.evaluate((e,key)=>e.dispatchEvent(new KeyboardEvent('keydown',{key,bubbles:true})),key);
   const drag=(el,from,to,ms)=>el.evaluate((e,[from,to,ms])=>{
    const b=e.getBoundingClientRect(),n=+e.getAttribute('aria-valuemax'),send=(t,i)=>e.dispatchEvent(new PointerEvent(t,{pointerId:9,clientX:b.left+13+(b.width-26)*i/n,clientY:b.top+b.height/2,bubbles:true}));
    send('pointerdown',from);for(let t=0;t<=ms;t+=8){send('pointermove',from+(to-from)*t/ms);run(8)}run(200);send('pointerup',to)
   },[from,to,ms]);
   return {page,effort,model,heard,press,drag}
  }
  let {page,effort,model,heard,press,drag}=await open('gpt');
  assert.deepEqual(await heard(press,effort,'End'),['fast1 fast2 fast3 fast4 finish',5],'flying past');
  assert.deepEqual(await heard(press,effort,'ArrowLeft'),['stretch step4',2]);
  assert.deepEqual(await heard(press,effort,'ArrowRight'),['stretch finish',2]);
  assert.deepEqual(await heard(press,effort,'End'),['',0],'already there');
  assert.deepEqual(await heard(press,effort,'Home'),['fast4 fast3 fast2 fast1 step0',5]);
  assert.deepEqual(await heard(drag,effort,0,5,1800),['stretch step1 step2 step3 step4 finish',6],'by hand');
  assert.deepEqual(await heard(drag,effort,5,5,300),['',0],'holding still');
  assert.deepEqual(await heard(press,model,'End'),['fast2 step4',2],'the model row spreads the same sounds over its dots; the effort it changes stays silent');
  assert.deepEqual(await heard(press,model,'ArrowLeft'),['stretch step2',2]);
  assert.deepEqual(await heard(press,model,'Home'),['stretch step0',2]);
  assert.deepEqual(await heard(drag,model,0,2,1200),['stretch step2 step4',3],'by hand');
  assert.deepEqual(await heard(press,effort,'End'),['',0],'already at the highest this model has');
  assert.deepEqual(await heard(press,effort,'ArrowLeft'),['stretch step2',2],'by its name, not its place');
  await page.evaluate(()=>__plop.sndSet('s','off'));assert.deepEqual(await heard(press,effort,'Home'),['',0],'sound off');
  await page.close();
  ({page,effort,heard,press}=await open('acorn'));
  assert.deepEqual(await heard(press,effort,'End'),['done',1],'other themes have only their own ending');
  await page.close();
  ({page,effort,heard,press}=await open('gpt',true));
  assert.deepEqual(await heard(press,effort,'End'),['finish',1],'less motion');
  assert.deepEqual(await heard(press,effort,'ArrowLeft'),['step4',1]);
  assert.deepEqual(errors,[]);console.log('slide_sound_browser: ok');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
