// Run headless with local fixtures only. No real answer leaves the browser.
const fs=require('node:fs'), assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const base=process.env.PLOP_WEB||__dirname+'/../web';
const html=fs.readFileSync(process.env.PLOP_HTML||base+'/index.html','utf8');
const shots=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-ib-');
console.log('Screenshots',shots);
(async()=>{
const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK}):await chromium.launch({
  executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const width of (process.env.WIDTHS||'320,390,768,980,1440').split(',').map(Number)){
  const page=await browser.newPage({viewport:{width,height:850},reducedMotion:width===390?'reduce':'no-preference',
    colorScheme:width===768?'dark':'light',hasTouch:width<1000,serviceWorkers:'block'});
  page.setDefaultTimeout(4300);
  const today=new Date().toLocaleDateString('sv-SE');
  const msg=(id,text,more={})=>({id,text,at:'09:42',day:today,from:'agent',kind:'report',agent:'plop',unread:true,...more});
  const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[{id:'plop',label:'plop'}],inbox:{count:0,new:0,pending:[]}};
  state.msgs=[
    msg(1,'내가 쓴 글',{from:'me'}),msg(2,'이미 보낸 답',{kind:'reply'}),msg(3,'받았어요',{kind:'info'}),msg(4,'만료',{kind:'ask',status:'expired'}),
    msg(5,'조용한 오늘 아침\n다음 문단입니다.'),msg(6,'한 주 보고\n새로 정리한 폴더는 다섯 개예요.'),
    msg(7,'관찰 기록 마감',{nid:'mine-3'}),msg(8,'새 제안이 도착했어요.\n내일 쓸 사진을 준비할까요?'),
    msg(9,'오늘의 정리\n대체 텍스트',{kind:'ask',waiting:true,card:{title:'오늘의 정리',sub:'모아 둔 모임 자료를 정리했어요.',sections:[{title:'과학 모임',lines:['실험 기록 12개를 한 폴더에 넣었어요.']},{title:'음악 모임',rows:[{title:'합주 연습',time:'10:45'}]}],note:'문서함에서 다시 확인할 수 있어요.'}}),
    msg(10,'같은 시각에 도착한 소식\n보관함 정리를 마쳤어요. <img src=x onerror=alert(3)>',{kind:'ask',waiting:true}),
    msg(11,'오래된 안내',{kind:'alert',nid:'sync'}),msg(12,'새 안내',{kind:'alert',nid:'sync',unread:false})];
  const answers={'/state':state,'/inbox':{me:[],new:[],count:0},'/projects/cards':{projects:[]},'/threads':{threads:[]},'/workbench':{version:1,items:[]},'/health':{ok:true,worker:'idle'}};
  const errors=[], writes=[];
  page.on('pageerror',e=>{errors.push(e.message.slice(0,140));console.log('page error',errors.at(-1))});
  page.on('console',x=>{if(x.type()==='warning'&&x.text().includes('plop 장'))console.log('render',x.text())});
  await page.addInitScript(()=>{
    window.PLOP_API='';
    window.EventSource=class extends EventTarget {
      constructor(){super();window.events=this;queueMicrotask(()=>this.onopen?.())}
      close(){}
    };
  });
  let replies=0;
  const delay=t=>new Promise(r=>setTimeout(r,t));
  await page.route('**/*',async r=>{
    const u=new URL(r.request().url());
    if(u.origin!=='http://plop.test')return r.abort();
    const k=u.pathname;
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:base+k});
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(r.request().method()==='POST'){
      const data=r.request().postDataJSON();
      writes.push([k,data]);
      if(k.endsWith('/reply')){
        replies++;await delay(210);
        if(replies===1)return r.fulfill({status:400,json:{error:'실패'}});
        return r.fulfill({json:{id:300+replies}});
      }
    }
    return r.fulfill({json:answers[k]||{ok:true}});
  });
  const el=s=>page.locator('#wd .pane:not([data-gone]) '+s+':visible').first();
  const item=id=>el('article[data-key="msg:'+id+'"]');
  const title=id=>item(id).locator('button.ib-toggle');
  const send=()=>page.evaluate(st=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(st)})),state);
  const shot=key=>page.screenshot({path:shots+'/'+key+'-'+width+'.png'});
  const fits=async()=>{
    const overflow=await el('.inbox').evaluate(n=>[...n.querySelectorAll('button,.ib-label,.ib-body,.ut,.bd,.ib-input,input')].filter(x=>x.offsetWidth && x.tagName!=='INPUT' && x.clientWidth+1<x.scrollWidth).map(x=>[x.className,x.clientWidth,x.scrollWidth]));
    assert.deepEqual(overflow,[]);
  };
  try{
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    await page.waitForFunction(()=>window.events&&document.querySelector('#wd')?.shadowRoot);
    await send();
    await page.waitForTimeout(480);
    await page.evaluate(()=>window.plopWide.go('inbox'));
    await title(9).waitFor();
    await page.waitForTimeout(560);
    assert.equal(await el('.inbox').locator('.ib-message').count(),2);   // 소식은 빼고 답을 기다리는 것만
    await fits();await shot('messages');
    const node=await title(9).elementHandle();
    const panel=item(9).locator('.ib-reveal');
    assert.equal(await panel.evaluate(x=>x.offsetHeight),0);
    const animation=await panel.evaluate(x=>getComputedStyle(x).transitionDuration);
    assert.equal(animation,width===390?'0s':'0.26s');
    await title(9).click();
    await page.waitForTimeout(300);
    assert(await node.evaluate(x=>x.isConnected),'expansion replaced the row');
    assert(await panel.evaluate(x=>x.offsetHeight>=90));
    const copy=await item(9).innerText();
    assert.match(copy,/실험 기록/);assert.doesNotMatch(copy,/대체 텍스트/);
    assert.equal((copy.match(/오늘의 정리/g)||[]).length,1);
    assert.equal(await item(9).locator('img').count(),0);
    assert.equal(writes.length,0);   // 펼쳐 보기는 아무것도 쓰지 않는다
    await fits();await shot('expanded');
    await title(9).click();await title(9).click();
    await page.waitForTimeout(340);
    assert.equal(await title(9).getAttribute('aria-expanded'),'true');
    await title(9).focus();await page.keyboard.press('Escape');
    assert.equal(await title(9).getAttribute('aria-expanded'),'false');
    await title(10).click();
    await item(10).locator('.ib-reveal:not([inert])').waitFor({state:'visible'});
    await item(10).locator('.ib-reveal').evaluate(x=>Promise.all(x.getAnimations().map(a=>a.finished.catch(()=>{}))));
    assert.equal(await item(10).locator('img').count(),0);
    assert.match(await item(10).innerText(),/<img/);
    state.msgs.push(msg(20,'어떤 사진을 남길까요?',{kind:'ask',waiting:true,options:['첫 번째','두 번째','세 번째','네 번째','다섯 번째']}),
      msg(21,'어떤 사진을 남길까요?',{kind:'ask',waiting:true}));
    await send();await title(21).waitFor();
    await title(21).focus();
    const before=writes.length;
    await page.keyboard.press('ArrowDown');assert.equal(writes.length,before);
    assert.equal(await title(20).evaluate(x=>x.matches(':focus')),true);
    await title(20).click();
    await page.waitForTimeout(420);
    const fifth=item(20).getByText('다섯 번째',{exact:true});
    await fifth.waitFor();await fits();await shot('choices');
    const input=item(20).locator('input');
    await input.fill('촬영한 순서로 정리해 주세요');
    const composing=await input.elementHandle();
    await input.evaluate(x=>x.dispatchEvent(new CompositionEvent('compositionstart',{bubbles:true,data:'요'})));
    state.msgs.push(msg(23,'다른 기기에서 온 물음',{kind:'ask',waiting:true}));
    await send();await page.waitForTimeout(1100);
    assert(await composing.evaluate(x=>x.isConnected),'IME detached');
    await input.evaluate(x=>x.dispatchEvent(new CompositionEvent('compositionend',{bubbles:true,data:'요'})));
    await title(23).waitFor();
    assert.equal(await input.inputValue(),'촬영한 순서로 정리해 주세요');
    await page.evaluate(()=>window.plopWide.go('memo'));await page.waitForTimeout(500);
    await page.evaluate(()=>window.plopWide.go('inbox'));await item(20).waitFor();
    if(await title(20).getAttribute('aria-expanded')!=='true')await title(20).click();
    assert.equal(await input.inputValue(),'촬영한 순서로 정리해 주세요');
    await input.press('Enter');await page.waitForTimeout(520);
    assert.equal(replies,1);assert.equal(await input.inputValue(),'촬영한 순서로 정리해 주세요');
    await input.press('Enter');await item(20).waitFor({state:'hidden'});
    const replyWrites=()=>writes.filter(([p])=>p.endsWith('/reply'));
    assert.deepEqual(replyWrites(),Array(2).fill(['/msg/20/reply',{text:'촬영한 순서로 정리해 주세요'}]));
    await title(21).click();await item(21).locator('input').fill('보류');
    await item(21).getByText('보내기').evaluate(b=>{b.click();b.click()});
    await item(21).waitFor({state:'hidden'});
    assert.equal(replies,3);
    state.msgs=state.msgs.filter(m=>!m.waiting);await send();
    await el('.inbox-empty').waitFor();
    assert.equal(writes.some(([k])=>/\/(ask|jobs|threads)\//.test(k)),false);
    // 답을 기다리는 메시지 주소는 그 자리를 펼치고, 그냥 소식 주소는 대화 기록을 연다.
    state.msgs.push(msg(40,'링크로 여는 물음',{kind:'ask',waiting:true}));
    await send();await page.waitForTimeout(700);
    await page.evaluate(()=>window.plopWide.go('memo'));await page.waitForTimeout(400);
    await page.evaluate(()=>location.hash='#open=msg:40');
    await title(40).waitFor({timeout:2400});
    assert.equal(await title(40).getAttribute('aria-expanded'),'true');
    await page.evaluate(()=>location.hash='#open=msg:6');
    await page.locator('#talk.on').waitFor({timeout:2400});
    assert.deepEqual(errors,[]);
    console.log(width,'OK');
  }catch(e){
    console.log('writes',writes.map(x=>x[0]),'body',await el('.inbox').innerText({timeout:500}).catch(()=>''));
    await shot('fail');throw e;
  }finally{await page.close()}
}
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
