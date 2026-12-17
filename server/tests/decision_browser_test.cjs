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
  const state={asks:[{id:22,title:'사진 처리',kind:'시작 전',what:'사진 확인',fix_label:'계획 수정'},
    {id:23,title:'다른 요청',kind:'올리기'}],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:0,pending:[]}};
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
    window.HUB_API='';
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
    if(width<=900) await el('.drshow').click();
    await el('[data-act="page"][data-v="inbox"]').click();
    await page.waitForTimeout(590);
    const row=id=>el('[data-v="ask:'+id+'"]');
    const fix=el('[data-act="askfix"][data-id="22"]');
    await row(22).waitFor();
    await row(22).click();
    await fix.click();
    const input=el('[data-in="fix:22"]'), send=el('[data-act="send"][data-v="fix:22"]');
    const text='선택한 사진 순서 유지';
    await input.fill(text);
    if(width===1440) assert.equal(await el('.row.cur[data-v="ask:22"]').count(),1);
    if(width<1000){
      const a=await input.boundingBox(), b=await send.boundingBox();
      assert.ok(a.height>=44&&b.height>=44&&b.y>=a.y+a.height);
    }
    for(let i=1;i<=3;i++){
      if(i===1) await send.evaluate(b=>{b.click();b.click()});
      else await send.click();
      await el('.answer-progress').waitFor({timeout:2300});
      if(i===1)await shot('sending');
      gates[i-1].release();
      await el('.answer-progress').waitFor({state:'hidden'});
      assert.equal(writes.length,i);
      assert.deepEqual(writes.at(-1),['/ask/22',{allow:true,fix:text}]);
      if(i<3){
        await input.waitFor();
        assert.equal(await input.inputValue(),text);
        assert.equal(await send.isEnabled(),true);
        if(i===1) await shot('recovered');
      }
    }
    await input.waitFor({state:'hidden'});
    const allow=el('[data-act="ask"][data-id="23"][data-a="once"]');
    if(await row(23).count()) await row(23).click();
    await allow.click();
    await allow.waitFor({state:'hidden'});
    await page.waitForTimeout(750);
    await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state);
    await page.waitForTimeout(700);
    assert.equal(await row(22).count()+await row(23).count()+await allow.count(),0);
    assert.equal(writes.length,4);
    assert.deepEqual(errors,[]);
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    await el('.inbox-empty').waitFor();
    const pane=await el('.inbox>.bd').boundingBox();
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
