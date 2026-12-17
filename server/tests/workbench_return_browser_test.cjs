// The full web client, with a private fixture for all HTTP and stream events.
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const fs=require('node:fs'),assert=require('node:assert/strict');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-return-');
console.log('Screenshots',out);
const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:0,pending:[]}};
const titles=['주간 회의 발언별 요약','체험 학습 일정에서 변경된 장소와 시간을 다시 확인하기','우리 동네 지도 인쇄본','과학 모임 관찰 기록','안내장에 들어갈 사진 고르기','다음 달 전시 설명 자료','학급 회의록','계절별 별자리 관찰 일지'];
function entry(i){
  return {id:i,title:titles[i%titles.length]+' '+Math.ceil(i/8),project:'자료실',updated:Date.now()/1000-500*i,
    pinned:false,engine:'codex',model:'GPT-5.4',rev:0,draft:'',phase:i===1?'me':i===2?'run':'done',
    sub:i%3===0?'세 곳의 변경 내용을 확인했어요.':''};
}
(async()=>{
 const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK,headless:true}):
   await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
 for(const width of [390,1440,768,320,980]){
  const page=await browser.newPage({viewport:{width,height:780},serviceWorkers:'block',colorScheme:width===768||width===320?'dark':'light',reducedMotion:width===320?'reduce':'no-preference'});
  page.setDefaultTimeout(4700);
  const errors=[],writes=[],reads=[],rows=Array.from({length:56},(_,i)=>entry(i+1));
  page.on('pageerror',e=>errors.push(e.message.slice(0,180)));
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.route('**/*',r=>{
    const u=new URL(r.request().url()),k=u.pathname;
    if(u.origin!=='http://plop.test')return r.abort();
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
    if(r.request().method()==='POST')writes.push(k);
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(k==='/workbench')return r.fulfill({json:{version:1,items:rows}});
    if(k==='/projects/cards')return r.fulfill({json:{projects:[{name:'자료실',state:'on',threads:rows}]}});
    if(k==='/threads')return r.fulfill({json:{threads:rows}});
    if(k==='/state')return r.fulfill({json:state});
    if(k==='/inbox')return r.fulfill({json:{me:[],new:[],count:0}});
    if(/^\/threads\/\d+$/.test(k)){
      const id=+k.slice(9);reads.push(id);
      const at=Math.floor(Date.now()/1000)-400;
      const items=[
        {kind:'talk',who:'me',id:id*100+1,text:'사진을 세 장만 골라 줄래?',done:true,at},
        {kind:'talk',who:'plop',id:id*100+2,text:'전시장 입구와 체험 공간, 모이는 장소를 골랐어요. 안내장 순서에 맞게 정리했어요.',done:true,at:at+10},
      ];
      return r.fulfill({json:{...rows.find(t=>t.id===id),items}});
    }
    return r.fulfill({json:{ok:true}});
  });
  const $=sel=>page.locator('#wd .pane:not([data-gone]) '+sel+':visible').first();
  const q=$('[data-in=wbQuery]'),row=n=>$('.wb-open[data-id="'+n+'"]'), box=$('.work-scroll');
  const at=n=>row(n).evaluate(b=>Math.round(b.getBoundingClientRect().top));
  const live=async run=>{
    const changed=page.waitForResponse(r=>new URL(r.url()).pathname==='/workbench');
    run();await page.evaluate(()=>window.events.dispatchEvent(new Event('workbench')));await changed;
  };
  const settle=()=>page.waitForTimeout(580); // Include the desktop split and mobile slide animation.
  const shot=name=>page.screenshot({path:out+'/'+name+'-'+width+'.png'});
  const focused=el=>el.evaluate(b=>b.getRootNode().activeElement===b);
  const checks=[];
  function check(name,ok,detail){checks.push([name,ok,detail]);if(!ok)console.log('FAIL',width,name,detail)}
  try{
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    await page.waitForFunction(()=>window.plopWide?.state().on);
    await page.evaluate(()=>window.plopWide.go('workbench')); await row(28).waitFor(); await settle();
    if(await $('.wb-find').count()) await $('.wb-find').click();
    await q.fill('자료실');
    await q.evaluate(el=>{
      window.searchBox=el;
      el.setSelectionRange(1,2);
      el.dispatchEvent(new CompositionEvent('compositionstart',{bubbles:true,composed:true,data:'료'}));
    });
    await live(()=>rows[4].sub='다른 기기에서 보낸 답장');
    await row(5).getByText(rows[4].sub).waitFor();
    const input=await q.evaluate(el=>[el===window.searchBox,el===el.getRootNode().activeElement,el.selectionStart,el.selectionEnd]);
    check('ime',JSON.stringify(input)==='[true,true,1,2]',input);
    await q.evaluate(el=>el.dispatchEvent(new CompositionEvent('compositionend',{bubbles:true,composed:true,data:'료'})));
    await settle(); await shot('list');
    await row(28).evaluate(b=>{b.scrollIntoView({block:'center'});b.focus({preventScroll:true})});
    await settle();const top=await at(28);await shot('middle');
    const start=Date.now();
    await page.keyboard.press('Enter');
    await page.getByText('사진을 세 장만 골라 줄래?',{exact:true}).first().waitFor();
    const ms=Date.now()-start;
    check('first reply is rendered',reads.filter(x=>x===28).length===1,reads);
    console.log(width,'first message',ms,'ms / GET',reads.filter(x=>x===28).length);
    await $('[data-in="th:28"]').waitFor();await settle();
    if(await box.isVisible()){
      const y=await at(28);
      check('split',Math.abs(y-top)<=6,[top,y]);
    }
    if(width===1440){
      const zoom=$('.desk-zoom-btn'), before=await zoom.boundingBox();
      assert(before && before.x>width-80);
      await zoom.click();await settle();
      assert.equal(await zoom.getAttribute('aria-pressed'),'true');
      assert.equal((await $('.th-pg').boundingBox()).width,width);
      assert(Math.abs((await zoom.boundingBox()).x-before.x)<2);
      await page.keyboard.press('Escape');await settle();
      assert.equal(await zoom.getAttribute('aria-pressed'),'false');
      assert(Math.abs(await at(28)-top)<=6);
      assert.equal(reads.filter(x=>x===28).length,1);
    }
    await shot('open');
    await page.keyboard.press('Control+[');
    await row(28).waitFor();await settle();
    const after=await at(28);
    check('return',Math.abs(after-top)<=2,[top,after]);
    check('keyboard return',await focused(row(28)));
    check('background thread released',(await page.evaluate(()=>window.plopSide.state().cur.v))!=='th');
    check('query',await q.inputValue()==='자료실');
    await row(28).evaluate(b=>{b.scrollIntoView({block:'center'});b.focus({preventScroll:true})});
    await settle();const y=await at(28);
    await live(()=>rows.unshift({...entry(73),updated:Date.now()/1000}));
    await row(73).waitFor();await settle();
    check('insert',Math.abs((await at(28))-y)<=2,[y,await at(28)]);
    check('refresh focus',await focused(row(28)));
    await shot('returned');const inserted=await at(28);
    // Record visibility, not only DOM existence. An opaque selection layer
    // used to paint above the text of the active conversation.
    const root=()=>page.evaluate(()=>window.plopWide.state());
    const title=async n=>row(n).evaluate(b=>{
      const paint=getComputedStyle(b.parentElement,'::before');
      return b.getAttribute('aria-current')==='true'&&Number(paint.zIndex)<0&&getComputedStyle(b.parentElement).isolation==='isolate';
    });
    const listUrl='http://plop.test/#workbench', detailUrl=listUrl+'/thread/28';
    await page.waitForURL(listUrl);
    const depth=await page.evaluate(()=>history.length);
    await row(28).click();await $('[data-in="th:28"]').waitFor();await settle();
    await page.waitForURL(detailUrl);
    await $('[data-in="th:28"]').fill('이 위치에서 이어서 쓸 문장');
    assert(!(await page.evaluate(()=>JSON.stringify(history.state))).includes('자료실'));
    // Opening settings from a conversation preserves the composer and URL.
    const activeDraft=$('[data-in="th:28"]');
    await activeDraft.evaluate(el=>{window.activeDraft=el;el.focus();el.setSelectionRange(2,5)});
    const yBefore=await box.isVisible()?await at(28):null;
    await page.keyboard.press('Control+Comma');
    const panel=page.locator('#wd .settings-pane');
    await panel.waitFor();
    assert.equal(page.url(),detailUrl);
    assert.equal(await page.locator('#wd #mn').evaluate(e=>e.inert),true);
    await page.keyboard.press('Escape');
    await panel.waitFor({state:'hidden'});
    assert.equal(page.url(),detailUrl);
    assert.equal(await activeDraft.inputValue(),'이 위치에서 이어서 쓸 문장');
    assert.deepEqual(await activeDraft.evaluate(el=>[el===window.activeDraft,el===el.getRootNode().activeElement,el.selectionStart,el.selectionEnd]),[true,true,2,5]);
    if(yBefore!=null)assert(Math.abs(await at(28)-yBefore)<=2);
    if(width===1440){
      check('selected text above tint',await title(28));
      const anchor=await at(28);
      await page.setViewportSize({width:768,height:780});await settle();
      assert(!(await box.isVisible()));
      assert.equal(await $('[data-in="th:28"]').inputValue(),'이 위치에서 이어서 쓸 문장');
      await page.setViewportSize({width,height:780});await settle();
      check('resize',Math.abs((await at(28))-anchor)<=2,[anchor,await at(28)]);
      await row(29).click();await $('[data-in="th:29"]').waitFor();
      await page.waitForURL(listUrl+'/thread/29');
      check('message owner after switch',await page.evaluate(()=>
        document.querySelector('#wd>.wd-th')?.assignedSlot?.closest('.pane')?.dataset.key==='d:thread:29'));
      await row(28).click();await $('[data-in="th:28"]').waitFor();
      await page.waitForURL(detailUrl);
    }
    assert.equal(await page.evaluate(()=>history.length),depth,'reuse history after app back');
    await page.goBack();await page.waitForURL(listUrl);await settle();
    assert.equal((await root()).stack.length,0);
    assert.equal(await q.inputValue(),'자료실');
    check('browser back',Math.abs((await at(28))-y)<=2,[y,await at(28)]);
    await page.goForward();await page.waitForURL(detailUrl);
    await $('[data-in="th:28"]').waitFor();await settle();
    assert.equal(await $('[data-in="th:28"]').inputValue(),'이 위치에서 이어서 쓸 문장');
    await $('[data-in="th:28"]').fill('');
    // A cold start must not reset the active conversation when fonts become ready.
    await page.addInitScript(()=>{
      const loaded=document.fonts.ready;
      Object.defineProperty(document.fonts,'ready',{value:loaded.then(()=>new Promise(resolve=>{window.releaseFont=resolve}))});
    });
    await page.reload({waitUntil:'domcontentloaded'});await $('[data-in="th:28"]').waitFor();
    await page.waitForURL(detailUrl);
    await page.waitForFunction(()=>typeof window.releaseFont==='function');
    await page.evaluate(()=>window.releaseFont());await settle();
    await page.getByText('사진을 세 장만 골라 줄래?',{exact:true}).first().waitFor();
    check('late fonts preserve thread',await page.evaluate(()=>window.plopSide.state().cur.id===28));
    assert.equal((await root()).stack.length,1);
    if(width===1440)check('reloaded selection visible',await at(28)>155 && await at(28)<730,await at(28));
    await page.goBack();await page.waitForURL(listUrl);await row(28).waitFor();await settle();
    assert.equal((await root()).stack.length,0);
    if(await $('.wb-find').count()) await $('.wb-find').click();
    await q.fill('체험');
    check('new query starts at top',await box.evaluate(b=>b.scrollTop===0));
    await q.fill('');
    await page.evaluate(()=>location.hash='#workbench/thread/9999');
    await page.waitForURL(listUrl);await settle();
    assert.equal((await root()).stack.length,0);
    if(width===390){
      await page.setViewportSize({width:780,height:340});await settle();
      assert(await box.evaluate(b=>b.clientHeight>140&&b.clientWidth>=b.scrollWidth-1));
      await shot('short');
    }
    if(width===1440){
      await row(28).click();await $('[data-in="th:28"]').waitFor();
      await page.locator('#wd .dr [data-act=page][data-v=workbench]').click();
      await page.waitForURL(listUrl);await settle();
      assert.equal((await root()).stack.length,0);
    }
    assert.deepEqual(writes,[]);assert.deepEqual(errors,[]);
    assert.deepEqual(checks.filter(x=>!x[1]),[]);
    console.log(width,'positions',top,after,y,inserted,'checks',checks.length,'Back Forward reload IME OK');
  }catch(e){await shot('failed'); console.log('url',page.url(),'state',await page.evaluate(()=>window.plopWide?.state()),'errors',errors,'writes',writes);throw e}
  finally{await page.close()}
 }
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
