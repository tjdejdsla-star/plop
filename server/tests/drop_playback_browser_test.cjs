// 첫 동작이 호출 기록에만 남는 경우를 잡는다. 브라우저는 무음으로 띄우고 리미터 뒤의 파형을 읽는다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web';
const html=fs.readFileSync(process.env.PLOP_HTML||web+'/index.html','utf8');
const ladder=[{id:'opus',name:'Opus',efforts:['low','medium','high','xhigh','max'],finish:true}];
const engines=[{name:'claude',label:'Claude',ok:true,ladder,choices:ladder}];
const state={jobs:[],worker:'idle',asks:[],done:[],msgs:[],talk:[],mine:[],agents:[],today:[],
 inbox:{count:0,pending:[]},engines,firstrun:{show:false,todo:[{id:'send',done:true}]}};
async function check(browser,width,dark,muted=false){
 const mobile=width<=900,errors=[];
 const page=await browser.newPage({viewport:{width,height:864},isMobile:mobile,hasTouch:mobile,
  colorScheme:dark?'dark':'light',serviceWorkers:'block',locale:'ko-KR'});
 try{
  page.setDefaultTimeout(12000);
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.addInitScript(({dark,muted,mobile})=>{
   localStorage.plop4c=dark?'k':'w';
   if(muted)localStorage.plop9snd=JSON.stringify({s:'off',h:'off'});
   if(mobile&&navigator.mediaDevices)navigator.mediaDevices.enumerateDevices=()=>new Promise(()=>{});
   window.peak=0;
   const connect=AudioNode.prototype.connect;
   AudioNode.prototype.connect=function(out,...args){
    const result=connect.call(this,out,...args);
    if(out instanceof AudioDestinationNode){
     const meter=this.context.createAnalyser();
     meter.fftSize=4096;
     connect.call(this,meter);
     const data=new Float32Array(meter.fftSize);
     setInterval(()=>{
      meter.getFloatTimeDomainData(data);
      for(const x of data)window.peak=Math.max(window.peak,Math.abs(x))
     },16)
    }
    return result
   }
  },{dark,muted,mobile});
  let banks=0;
  await page.route('**/*',async r=>{
   const {origin,pathname:k}=new URL(r.request().url());
   if(origin!=='http://localhost')return r.abort();
   if(k==='/')return r.fulfill({contentType:'text/html',body:html.replace('window.__plop={',
    'window.dropPoint=()=>{const r=view.getBoundingClientRect();return {x:r.left+main.x*r.width/W,y:r.top+main.y*r.height/H,r:main.r}};window.__plop={')});
   if(k.startsWith('/sounds/')){banks++;if(mobile)await new Promise(resolve=>setTimeout(resolve,135))}
   if(/^\/(sounds\/|fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(web+k))return r.fulfill({path:web+k});
   if(k==='/engines')return r.fulfill({json:{engines}});
   if(k==='/desktop')return r.fulfill({json:{version:1,permission:{level:'basic',level_threads:{}},items:[],assignmentLimit:12,projects:[]}});
   return r.fulfill({json:k==='/state'?state:k==='/threads'?{threads:[]}:k==='/projects/cards'?{projects:[]}:{}})
  });
  await page.goto('http://localhost/',{waitUntil:'domcontentloaded'});
  const drop=page.locator('#home-drop');
  if(mobile)await page.waitForFunction(()=>window.dropPoint?.().r>8);
  else await drop.waitFor();
  await page.waitForTimeout(520);
  assert.equal(await page.evaluate(()=>peak),0);
  if(mobile){
   const {x,y}=await page.evaluate(()=>dropPoint());
   await page.touchscreen.tap(x,y)
  }else{
   // 가벼운 렌더러에서도 방울이 계속 호흡하므로, 이 순간에 보이는 가운데를 누른다.
   const box=await drop.boundingBox();
   await page.mouse.click(box.x+box.width/2,box.y+box.height/2)
  }
  if(muted)await page.waitForTimeout(580);
  else await page.waitForFunction(()=>peak>.001);
  assert.equal(banks,muted?0:1);
  const measured=await page.evaluate(()=>({peak,names:__plop.snd().log.map(x=>x[1])}));
  assert.equal(measured.peak===0,muted);
  if(!mobile&&!muted){
   assert.equal(measured.names.filter(n=>n==='burst').length,1);
   // 모델을 고르기 전에 노력만 정한 경우와 모델명이 붙은 경우를 모두 확인한다.
   const menu=page.locator('#layer .sheet');
   for(const auto of [true,false]){
    await page.locator('#engine button').click();
    if(!auto)await menu.getByRole('button',{name:'Claude',exact:true}).click();
    await menu.getByRole('slider',{name:'노력 정도'}).and(page.locator('[aria-valuemax="5"]')).press('End');
    await menu.locator('.slideName.top').waitFor();
    await page.keyboard.press('Escape');
    const chip=page.locator('#engine small.top');
    const style=await chip.evaluate(el=>{
     const cs=getComputedStyle(el);
     return [el.previousElementSibling.textContent==='',cs.color,cs.backgroundColor]
    });
    assert.deepEqual(style,[auto,'rgb(29, 25, 9)',dark?'rgb(255, 214, 10)':'rgb(255, 218, 66)'])
   }
  }
  assert.deepEqual(errors,[]);
  console.log('PASS',width,dark?'dark':'light',muted?'mute':'first tap',measured)
 }finally{await page.close()}
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--mute-audio',process.env.FALLBACK?'--disable-webgl':'--enable-unsafe-swiftshader']});
 try{
  await check(browser,1440,true);
  await check(browser,1180,false);
  await check(browser,390,true);
  await check(browser,1280,false,true)
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
