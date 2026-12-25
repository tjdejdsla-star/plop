// Run headless with local fixtures only. No real answer leaves the browser.
const fs=require('node:fs'), assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const base=process.env.PLOP_WEB||__dirname+'/../web';
const html=fs.readFileSync(process.env.PLOP_HTML||base+'/index.html','utf8');
const shots=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-confirm-');
console.log('Screenshots',shots);
(async()=>{
const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK}):await chromium.launch({
  executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const width of (process.env.WIDTHS||'390,768,1440').split(',').map(Number)){
  const page=await browser.newPage({viewport:{width,height:850},reducedMotion:width===390?'reduce':'no-preference',
    colorScheme:width===768?'dark':'light',hasTouch:width<1000,serviceWorkers:'block'});
  page.setDefaultTimeout(6500);
  const call=(id,allow)=>({path:'/ask/'+id,body:{allow}});
  const state={asks:[{id:22,title:'사진 처리',kind:'시작 전',card:{kind:'ask',ref:'ask:22',text:'이대로 시작할까요?',line:'사진 확인',
      acts:[{id:'allow',label:'시작',call:call(22,true)},{id:'deny',label:'담아 두기',call:call(22,false)}],
      write:{...call(22,true),key:'fix',hint:'이렇게 고쳐서 시작'}}},
    {id:23,title:'다른 요청',kind:'올리기',card:{kind:'ship',ref:'ask:23',text:'올릴까요?',line:'다른 요청',
      acts:[{id:'yes',label:'올리기',call:call(23,true)},{id:'later',label:'나중에',call:call(23,false)}]}}],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:0,pending:[]}};
  const answers={'/state':state,'/inbox':{me:[],new:[],count:0},'/projects/cards':{projects:[]},'/threads':{threads:[]},'/workbench':{version:1,items:[]},'/health':{ok:true,worker:'idle'}};
  const errors=[], writes=[];
  // Hold each response until progress is observed. On a slow test host the
  // whole request could previously finish between the click and the first poll.
  const gates=Array.from({length:3},()=>{
    let release;
    const wait=new Promise(resolve=>{release=resolve});
    return {wait,release};
  });
  page.on('pageerror',e=>errors.push(e.message.slice(0,140)));
  await page.addInitScript(()=>{
    window.PLOP_API='';
    window.EventSource=class extends EventTarget {
      constructor(){super();window.events=this;queueMicrotask(()=>this.onopen?.())}
      close(){}
    };
  });
  await page.route('**/*',async r=>{
    const u=new URL(r.request().url());
    if(u.origin!=='http://plop.test')return r.abort();
    const k=u.pathname;
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:base+k});
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(k.startsWith('/ask/')){
      writes.push([k,r.request().postDataJSON()]);
      const n=writes.length;
      if(k==='/ask/22' && gates[n-1])await gates[n-1].wait;
      else await new Promise(res=>setTimeout(res,520));
      if(k==='/ask/23') return r.fulfill({status:409,json:{error:'이미 처리됨'}});
      if(n===1) return r.fulfill({json:{}});
      if(n===2) return r.fulfill({status:503,json:{error:'잠시 뒤 다시 시도'}});
      return r.fulfill({json:{ok:true}});
    }
    return r.fulfill({json:answers[k]||{ok:true}});
  });
  const el=s=>page.locator('#wd '+s+':visible').first();
  const shot=key=>page.screenshot({path:shots+'/'+key+'-'+width+'.png'});
  try{
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    // 첫 화면의 내 차례 단추로 연다(종은 없앴다).
    await el('.home-turn').click();
    await page.waitForTimeout(590);
    const card=id=>el('.tc[data-ref="ask:'+id+'"]');
    await card(22).waitFor();
    const input=card(22).locator('input'), send=card(22).getByLabel('보내기');
    const text='선택한 사진 순서 유지';
    assert.equal(await send.isEnabled(),false);   // 빈 글은 보내지 않는다
    await input.fill(text);
    if(width<1000){
      const a=await input.boundingBox(), b=await send.boundingBox();
      assert.ok(a.height>=44&&b.height>=44,JSON.stringify([a,b]));
    }
    for(let i=1;i<=3;i++){
      if(i===1) await send.evaluate(b=>{b.click();b.click()});
      else await send.click();
      await card(22).locator('input[readonly]').waitFor({timeout:2300});
      assert.equal(await card(22).locator('button:enabled').count(),0);   // 보내는 동안은 다른 단추도 눌리지 않는다
      if(i===1)await shot('sending');
      gates[i-1].release();
      await card(22).locator('input[readonly]').waitFor({state:'hidden'});
      assert.equal(writes.length,i);
      assert.deepEqual(writes.at(-1),['/ask/22',{allow:true,fix:text}]);
      if(i<3){
        await input.waitFor();
        assert.equal(await input.inputValue(),text);
        assert.equal(await send.isEnabled(),true);
        if(i===1) await shot('recovered');
      }
    }
    await card(22).waitFor({state:'hidden'});
    await card(23).getByRole('button',{name:'올리기',exact:true}).click();
    await card(23).waitFor({state:'hidden'});
    await page.waitForTimeout(750);
    await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state);
    await page.waitForTimeout(700);
    assert.equal(await card(22).count()+await card(23).count(),0);   // 늦게 온 옛 상태가 답한 카드를 되살리지 않는다
    assert.equal(writes.length,4);
    assert.deepEqual(errors,[]);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    await el('.inbox-empty').waitFor();
    const pane=await el('.inbox .lpad').boundingBox();
    assert.ok(pane.width<=820);
    await shot('finished');
    console.log('PASS',width,'empty, 503, preserved draft, double-click, accepted, 409, delayed event');
  }catch(e){
    await shot('failure');
    console.error('failed',width,errors,writes.length,await page.locator('#wd').evaluate(e=>e.shadowRoot?.textContent?.trim().slice(-280)));
    throw e;
  }finally{ for(const gate of gates)gate.release(); await page.close(); }
}
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
