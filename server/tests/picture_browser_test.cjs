// 크게 보기: 창을 가득 채우고, 같은 결과의 그림을 옆으로 넘기고, 전후를 한 화면에서 견준다. 서버 없이 지은 화면만 연다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web',O='http://plop.test';
const html=fs.readFileSync(process.env.PLOP_HTML||web+'/index.html','utf8').replace('<head>','<head><script>window.PLOP_API=""</script>');
const svg=(w,h,c)=>`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect width="100%" height="100%" fill="${c}"/></svg>`;
const pics={'/p/one':svg(1200,800,'#246'),'/p/two':svg(1200,800,'#642'),'/p/long':svg(390,2400,'#264'),'/p/before':svg(1200,800,'#a33'),'/p/after':svg(1200,800,'#3a3')};
const pic=(name,title,extra)=>({kind:'image',url:'/p/'+name,name:title,ratio:name==='long'?.16:1.5,...extra});
const blocks=[{t:'pics',look:'wall',items:[pic('one','첫 그림'),pic('two','둘째 그림')]},{t:'p',text:'글'},
  {t:'pics',look:'one',items:[pic('long','긴 그림')]},{t:'pics',look:'pair',items:[pic('before','견줄 화면',{word:'전'}),pic('after','견줄 화면',{word:'후'})]}];
const thread={id:7,title:'그림 넘기기',project:'사진',phase:'done',state:'끝남',updated:1764000000,ai:['gemini'],last:'',sub:'',steps:[],links:[],need:null,items:[
  {kind:'talk',who:'me',text:'그림을 보여 줘',at:1764000000,done:true,from_job:70},
  {kind:'result',job:70,round:1,at:1764000100,latest:true,t:'그림 넘기기',head:'그림을 모아 두었어요.',points:[],process:{phases:[]},ai:'gemini',model:'Neon',effort:'보통',foot:'1분',lines:[],blocks,more:[],show:[],files:[]}]};
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const width of [1440,390]){
  const phone=width<600,height=phone?844:860;
  const page=await browser.newPage({viewport:{width,height},hasTouch:phone,isMobile:phone,serviceWorkers:'block'});page.setDefaultTimeout(6000);
  const errors=[];page.on('pageerror',e=>errors.push(e.message.slice(0,200)));
  await page.addInitScript(()=>{window.EventSource=class extends EventTarget{constructor(){super();queueMicrotask(()=>this.onopen?.())}close(){}}});
  await page.route('**/*',r=>{
    const u=new URL(r.request().url()),k=u.pathname;if(u.origin!==O)return r.abort();
    if(k==='/')return r.fulfill({body:html,contentType:'text/html'});
    if(pics[k])return r.fulfill({body:pics[k],contentType:'image/svg+xml'});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
    return r.fulfill({json:k==='/threads/7'?thread:k==='/firstrun'?{done_at:1}:{asks:[],jobs:[],done:[],talk:[],mine:[],today:[],agents:[],msgs:[],threads:[],projects:[],items:[]}});
  });
  await page.goto(O+'/#open=thread:7',{waitUntil:'domcontentloaded'});
  const full=page.locator('.vw.on').first(),count=()=>page.locator('.vw-ct').first().textContent(),name=()=>page.locator('.vw-t').first().textContent();
  const open=n=>page.locator('[aria-label="'+n+'"]:visible').first().click();
  const wait=t=>page.waitForFunction(t=>document.querySelector('.vw-ct').textContent===t,t);
  const swipe=async(x,y,x2)=>{const c=await page.context().newCDPSession(page),go=(type,x)=>c.send('Input.dispatchTouchEvent',{type,touchPoints:type==='touchEnd'?[]:[{x,y}]});
    await go('touchStart',x);for(let i=1;i<=8;i++){await go('touchMove',x+(x2-x)*i/8);await page.waitForTimeout(12)}await go('touchEnd')};
  await open('첫 그림 크게 보기');await full.waitFor();await wait('1 / 4');
  const box=await full.boundingBox();assert(box.width>=width-1&&box.height>=height-1,'창 가득: '+JSON.stringify(box));
  // 옆으로 넘기기
  if(phone)await swipe(320,430,60);else await page.keyboard.press('ArrowRight');
  await wait('2 / 4');assert.equal(await name(),'둘째 그림');
  if(phone)await swipe(60,430,330);else await page.locator('.pv-go:visible').first().click();
  await wait('1 / 4');
  // 처음과 끝에서는 더 가지 않는다
  if(phone)await swipe(60,430,330);else await page.keyboard.press('ArrowLeft');
  await page.waitForTimeout(450);assert.equal(await count(),'1 / 4');
  // 보는 동안 아래 화면이 바뀌어도, 닫으면 다음 그림이 눌린다
  await page.evaluate(()=>document.querySelector('.phone .views').classList.toggle('moved'));
  await page.locator('.vw-x:visible').first().click();await full.waitFor({state:'hidden'});
  // 긴 그림은 폭을 맞춰 위아래로 본다
  await open('긴 그림 크게 보기');await wait('3 / 4');await page.waitForTimeout(400);
  await page.locator('.vw-x:visible').first().click();await full.waitFor({state:'hidden'});
  // 전후 짝은 한 장이고 네 가지로 본다
  await open('후 크게 보기');await wait('4 / 4');
  const hand=page.locator('.pv-hand:visible').first();await hand.waitFor();const from=await hand.boundingBox(),y=from.y+from.height/2,x=from.x+from.width/2;
  if(phone)await swipe(x,y,x-90);else{await page.mouse.move(x,y);await page.mouse.down();await page.mouse.move(x-200,y,{steps:6});await page.mouse.up()}
  await page.waitForTimeout(350);
  assert((await hand.boundingBox()).x<from.x-60,'손잡이가 움직임');assert.equal(await count(),'4 / 4','손잡이를 미는 동안 넘어가지 않음');
  const shown=()=>page.evaluate(()=>[...document.querySelectorAll('.vw.on img')].filter(i=>i.offsetWidth).map(i=>i.src.split('/').pop()).sort().join());
  const mode=async n=>{await page.locator('.pv-seg:visible').getByRole('radio',{name:n,exact:true}).click();await page.waitForTimeout(300)};
  await mode('나란히');assert.equal(await shown(),'after,before');
  await mode('전');assert.equal(await shown(),'before');
  await mode('후');assert.equal(await shown(),'after');
  await page.keyboard.press('Escape');await full.waitFor({state:'hidden'});
  assert.deepEqual(errors,[]);console.log('PASS',width);await page.close();
}
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
