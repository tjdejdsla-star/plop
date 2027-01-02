// Exercise the bundled drawer against in-memory responses. No real jobs or draft text.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=process.env.SHOTS||fs.mkdtempSync(require('node:os').tmpdir()+'/drawer-test-');
const now=Math.floor(Date.now()/1000);
const data=[
  {id:7,title:'사진 첨부 위치 확인',project:'plop',phase:'new',end:{job:41,head:'확인했어요'},updated:now},
  {id:42,title:'새 학기 모임 자료 준비',project:'모임',phase:'done',pinned:true,updated:now-9000},
  {id:77,title:'사진 첨부 위치 확인',project:'plop',phase:'done',updated:now},
  {id:82,title:'작업실 메뉴 간격 조정',project:'plop',phase:'done',pending_app:true,updated:now-400},
  {id:86,title:'기록을 읽고 정리하기',project:'모임',phase:'run',updated:now-800},
  {id:97,title:'대화 제목이 아주 길어졌을 때 <버튼>과 선택 영역이 서랍 오른쪽 밖으로 나가지 않게 표시하기',project:'모임',phase:'done',updated:now-600}
];
const state={usage:{reach:{say:'한도를 확인해 주세요.'},plans:['Claude','Gemini','Codex','Gemma'].map((name,i)=>({
  name,ai:i===3?'local':name.toLowerCase(),kind:i===3?'local':'plan',windows:i===3?[]:[{name:'이번 주',pct:20+i*9}]
}))},asks:[],jobs:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:1,pending:[]},
  done:[{id:41,title:'사진 첨부',summary:'확인했어요',day:'2026-12-12',at:'12:15'}]};
const cards=['plop','모임'].map(name=>({name,state:'on',threads:data.filter(t=>t.project===name)}));
const answers={'/state':state,'/inbox':{me:[],new:[data[0]],count:0},'/projects/cards':{projects:cards},'/health':{ok:true,worker:'idle'}};
(async()=>{
const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK,headless:true}):
 await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
try{
 for(const width of (process.env.WIDTHS||'390,768,1440,320,844').split(',').map(Number)){
  const narrow=width<=900;
  const height=width===844?390:width===320?568:860;
  const page=await browser.newPage({viewport:{width,height},hasTouch:narrow,isMobile:narrow,serviceWorkers:'block',
    reducedMotion:width===320?'reduce':'no-preference',colorScheme:width===768?'dark':'light'});
  const errors=[],seen=[];
  page.on('pageerror',e=>errors.push(e.message.slice(0,150)));
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.route('**/*',r=>{
    const u=new URL(r.request().url()),k=u.pathname;
    if(u.origin!=='http://plop.test')return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
    if(k==='/events')return r.fulfill({contentType:'text/event-stream',body:'event: state\ndata: '+JSON.stringify(state)+'\n\n'});
    if(k==='/threads')return r.fulfill({json:{threads:data.filter(t=>t.project===u.searchParams.get("project"))}});
    if(k.endsWith('/seen'))seen.push(k);
    const target=data.find(t=>k==='/threads/'+t.id);
    if(target)return r.fulfill({json:{...target,items:[]}});
    return r.fulfill({json:answers[k]||{ok:true}});
  });
  page.setDefaultTimeout(5000);
  try{
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    const $=s=>page.locator('#wd '+s+':visible').first();
    const wait=n=>page.waitForTimeout(n);
    const shot=n=>page.screenshot({path:out+'/'+n+'-'+width+'.png'});
    if(narrow)await $('.drshow').click();
    await $('.dr [data-act="page"]').waitFor();await wait(480);await shot('drawer');
    // 824: 대화 목록은 좁은 서랍(아이폰)에만. 넓은 서랍(맥)은 첫 화면 오른쪽과 작업실에 있다.
    assert.deepEqual(await page.locator('#wd .dr-chat').evaluateAll(a=>a.map(b=>+b.dataset.id)),narrow?[42,77,7,82,97,86]:[]);
    const rail=await $('.home .rail').isVisible();
    if(rail&&await $('.home-history:not([open]) summary').isVisible())await $('.home-history summary').click();
    const threadContext=rail?'.home .rail [data-id="7"] small':'.dr-chat[data-id="7"] .dr-context';
    const phase=rail?'.home .rail [data-act="pendingApps"] span':'.dr-chat[data-id="82"] .dr-phase';
    assert.equal(await $(threadContext).innerText(),rail?'plop · #7':'#7');
    if(rail)assert.equal(await $(phase).innerText(),'반영 대기 1건');
    else for(const [id,status,mark] of [[82,'반영 대기','m-rest'],[86,'하는 중','m-turn'],[7,'새 결과','m-ring']]){
      const icon=$(`.dr-chat[data-id="${id}"] .dr-phase`);
      assert.equal(await icon.getAttribute('aria-label'),status);
      assert.equal(await icon.innerText(),'');
      assert.ok(await icon.locator('.'+mark).isVisible());
    }
    assert.ok(await $('.dr').evaluate(n=>n.scrollWidth<=n.clientWidth+1));
    assert.equal(await $('.dr').evaluate(n=>n.querySelector('.dr-history').scrollWidth<=n.clientWidth),true);
    if(narrow){
      const foot=await $('.dr .foot').boundingBox();
      assert.ok(foot.y>=0&&foot.y+foot.height<=height+1);
      const toggle=$('.dr-more');
      const menu=page.locator('#wd #dr-more-pages');
      assert.equal(await menu.evaluate(n=>n.inert),true);
      await toggle.click();await wait(380);
      assert.equal(await menu.evaluate(n=>n.inert),false);
      assert.equal(await $('.app').evaluate(n=>n.classList.contains('drov')),true);
      await toggle.click();await wait(380);
      assert.equal(await menu.evaluate(n=>n.inert),true);
      assert.ok(await $('.dr-tools').evaluate(n=>[...n.children].every(c=>c.offsetWidth>=44&&c.offsetHeight>=44)));
      // 12-17 사용자: 새 대화는 글자 없이 물방울 하나(이름은 읽어 주는 말로만).
      assert.equal(await $('.dr .foot .plus').innerText(),'');
      assert.equal(await $('.dr .foot .plus').getAttribute('aria-label'),'새 대화');
    }else{
      // 824: 넓은 서랍의 새 대화는 머리에 하나만, 아래는 맥과 같게 설정 · 찾기.
      assert.equal(await page.locator('#wd .dr [data-act="newtalk"]').count(),1);
      assert.equal(await page.locator('#wd .dr .foot [data-act="pal"]').count(),1);
    }
    // 824: 아이폰 서랍처럼 사용량과 프로젝트별 보기는 '더 보기' 안에 있다.
    if(narrow){await $('.dr-more').click();await wait(400)}
    const usage=$('.dr .use-h');
    assert.ok(await page.locator('#wd #dr-usage').evaluate(n=>n.inert));
    await usage.click();await wait(400);
    assert.deepEqual(await page.locator('#wd #dr-usage .ur-name').allTextContents(),['Claude','Gemini','Codex','Gemma']);
    assert.deepEqual(await page.locator('#wd #dr-usage .ur-limit').allTextContents(),['이번 주 20%','이번 주 29%','이번 주 38%','한도 없음']);
    assert.equal(await page.locator('#wd #dr-usage').evaluate(n=>n.inert),false);
    const first=$('#dr-usage .ur');
    await first.waitFor();
    if(narrow)assert.ok((await first.boundingBox()).height>=44);
    assert.ok(await first.evaluate(b=>b.querySelector('.mbar').offsetWidth>10));
    await shot('usage');
    // Update before the next paint and close Usage in the same turn.
    // 20 -> 27 must not be lost even though the payload length is unchanged.
    const meter=page.locator('#wd #dr-usage .ur-limit').first();
    await usage.evaluate((button,snapshot)=>{
      snapshot.usage.plans[0].windows[0].pct=27;
      button.focus();
      window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(snapshot)}));
      button.click();
    },state);
    await wait(400);
    assert.equal(await meter.textContent(),'이번 주 27%');
    assert(await usage.evaluate(b=>b.getRootNode().activeElement===b));
    if(narrow){
      await $('.dr-more').evaluate((button,snapshot)=>{
        button.focus();
        window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(snapshot)}));
        button.click();
      },state);
      await wait(400);
      assert.equal(await meter.textContent(),'이번 주 20%');
      assert(await $('.dr-more').evaluate(b=>b.getRootNode().activeElement===b));
      await $('.dr-more').click();
      await wait(380);
    }
    assert.ok(await page.locator('#wd #dr-usage').evaluate(n=>n.inert));
    assert.equal(seen.length,0);
    // 넓은 서랍은 이름만 둔다. 펼치기는 본문의 프로젝트 화면에 하나만 있다.
    let selected;
    if(narrow){
      const pinProject=$('.dr .tw[data-v="모임"]');
      await pinProject.click();await wait(420);
      assert.equal(await page.locator('#wd .dr [data-act="thread"][data-id="42"]:visible').count(),2);
      assert.equal(await page.locator('#wd .dr-pins [data-id="42"]').count(),1);
      await pinProject.click();await wait(430);
      await $('.dr .tw[data-v="plop"]').click();await wait(500);
      assert.equal(await page.locator('#wd .dr-chat[data-id="7"]').count(),1);
      selected=$('.dr .sub.open [data-id="7"]');
    }else{
      assert.equal(await page.locator('#wd .dr .tw,#wd .dr .sub').count(),0);
      await $('.dr [data-pj="plop"]').click();await wait(500);
      selected=$('.pjl[data-tid="7"]');
    }
    if(width===320){await selected.focus();await page.keyboard.press('Enter')}else await selected.click();
    await $('[data-in="th:7"]').waitFor();await wait(490);await shot('thread');
    assert.equal(await $('.app').evaluate(e=>e.classList.contains('drov')),false);
    assert.deepEqual([...new Set(seen)],['/threads/7/seen']);
    assert.equal(await page.locator('#wd .dr #sel.show').count(),0);
    if(narrow)assert.equal(await page.locator('#wd .dr .list [aria-current="page"][data-id="7"]').count(),1);
    else {
      await $('.pjl[aria-current="true"][data-tid="7"]').waitFor();
    }
    assert.equal(await page.locator('#wd .dr .li.on:has([data-pj="plop"])').count(),1);
    if(narrow){
      await $('.th-pg [data-act="back"]').click();await wait(450);
      await $('.drshow').click();await wait(410);await $('.dr-tools [data-act="pal"]').click();
      const input=$('#palq');
      await input.waitFor();
      await wait(260);
      if(width===390){
        await $('[data-close-search]').click();await wait(300);
        assert.equal(await page.locator('#wd #pal').count(),0);
        await $('.drshow').click();await wait(410);await $('.dr-tools [data-act="pal"]').click();
      }
      await input.fill('새 학기');await wait(325);await shot('search');
      await page.keyboard.press('Enter');
    }else {
      await $('.dr [data-pj="모임"]').click();
      await $('.pjl[data-tid="42"]').click();
    }
    await $('[data-in="th:42"]').waitFor();await wait(330);
    if(narrow){
      await $('.th-pg [data-act="back"]').click();await wait(450);
      await $('.drshow').click();await wait(400);
      const target=$('.dr-chat[data-id="97"]');
      await target.scrollIntoViewIfNeeded();
      const box=await target.boundingBox();
      await target.click({position:{x:box.width-2,y:box.height/2}});
      await $('[data-in="th:97"]').waitFor();
      assert.equal(await $('.app').evaluate(a=>a.classList.contains('drov')),false);
    }
    assert.deepEqual(errors,[]);
    console.log('OK',width);
  }catch(e){
    console.log('FAIL',width,e.message.slice(0,280),errors.slice(0,3));await page.screenshot({path:out+'/failure-'+width+'.png'});throw e;
  }finally{await page.close()}
 }
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
