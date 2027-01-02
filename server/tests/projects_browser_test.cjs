// 프로젝트 화면: 누른 자리에서 펼치고, 여러 개를 함께 두고, 다시 그려도 그대로인지 본다. 진짜 자료는 쓰지 않는다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=process.env.SHOTS||fs.mkdtempSync(require('node:os').tmpdir()+'/projects-test-');
const now=Math.floor(Date.now()/1000), LOOSE='그 밖의 일';
const T=(id,title,project,phase,x={})=>({id,title,project,phase,updated:now-id*60,state:phase==='done'?'어제':'',...x});
const shot=n=>({kind:'image',url:'/done/'+n+'/show/1',thumb:'/done/'+n+'/show/1/thumb',name:'그림 '+n});
const data=[
  T(1,'표지 배치 고르기','소식지','me',{need:{ref:'ask:a1',kind:'ask',text:'시안을 골라 주세요',acts:[]}}),
  T(2,'알림 소리 줄이기','소식지','run',{now:'시험하는 중',ai:['claude']}),
  T(3,'첫 화면 다듬기','소식지','new',{state:'10분 전',end:{job:31,head:'세 가지를 만들었어요',show:[shot(31),shot(32),shot(33)]}}),
  ...[4,5,6,7,8].map(n=>T(n,'지난 일 '+n,'소식지','done',{end:{job:30+n,head:'했어요'}})),
  T(21,'숙소 세 곳 견주기','겨울 여행','done',{end:{job:61,head:'골랐어요',show:[{kind:'audio',url:'/done/61/show/1'}]}}),
  T(22,'아주 긴 제목이 두 줄을 넘어가도 오른쪽 상태 표시를 밀어내지 않고 줄 안에서 끝나는지 확인하기 위한 긴 줄','겨울 여행','run'),
  T(51,'세탁기 설명서 찾기',LOOSE,'done')
];
const state={usage:{plans:[]},asks:[{id:'a9',kind:'확인',title:'캘린더에 적을까요?',say:'캘린더에 적을까요?'}],jobs:[],worker:'idle',talk:[],today:[],agents:[],
  msgs:[{id:9,from:'agent',agent:'helper',day:'2026-12-17',at:'10:00',text:'자리를 골라 주세요',options:['앞','뒤'],waiting:true}],
  schedule:[{id:5,text:'책 반납',title:'책 반납',status:'on',next:'2027-01-04 15:00',next_say:'1월 4일 15:00',event:{title:'책 반납',day:'2027-01-04',time:'15:00'}}],
  mine:[{id:'m4',title:'동의서 양식 확인',done:false}],inbox:{count:1,new:1,pending:[data[0]]},
  done:[{id:31,title:'첫 화면 다듬기',cat:'소식지',summary:'세 가지',day:'2026-12-17',at:'12:15',thumb:'/done/31/thumb'},{id:61,title:'숙소',cat:'겨울 여행',day:'2026-12-16',at:'12:15',file:{kind:'audio',url:'/x'}}]};
const cards=['소식지','겨울 여행'].map(name=>({name,about:'최근: '+name+' 이야기',state:'on',threads:data.filter(t=>t.project===name).slice(0,5)}));
const loose=data.filter(t=>t.project===LOOSE);
const list=n=>data.filter(t=>t.project===(n==='-'?LOOSE:n));
const answers={'/state':state,'/inbox':{me:[data[0]],new:[data[2]],count:1},'/projects/cards':{projects:cards,loose},'/health':{ok:true,worker:'idle'}};
const svg='<svg xmlns="http://www.w3.org/2000/svg" width="132" height="88"><rect width="132" height="88" fill="#dce6e0"/><circle cx="66" cy="44" r="22" fill="#7a9"/></svg>';
(async()=>{
const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
try{
 for(const [width,height,dark] of [[390,844,false],[390,844,true],[1440,900,false],[1440,900,true],[320,568,false]]){
  const narrow=width<=900, tag=width+(dark?'d':'');
  const page=await browser.newPage({viewport:{width,height},hasTouch:narrow,isMobile:narrow,deviceScaleFactor:+process.env.SCALE||1,serviceWorkers:'block',colorScheme:dark?'dark':'light',reducedMotion:width===320?'reduce':'no-preference'});
  const errors=[],posts=[];
  page.on('pageerror',e=>errors.push(e.message.slice(0,200)));
  page.setDefaultTimeout(5000);
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.route('**/*',r=>{
    const q=r.request(),u=new URL(q.url()),k=u.pathname;
    if(u.origin!=='http://plop.test')return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
    if(k==='/events')return r.fulfill({contentType:'text/event-stream',body:'event: state\ndata: '+JSON.stringify(state)+'\n\n'});
    if(k.startsWith('/done/')&&k.endsWith('/thumb'))return r.fulfill({contentType:'image/svg+xml',body:svg});
    if(q.method()==='POST')posts.push(k);
    if(k==='/msg/9/reply'&&q.method()==='POST')return r.fulfill({json:{id:10}});
    if(k==='/threads')return r.fulfill({json:{threads:list(u.searchParams.get('project'))}});
    const one=data.find(t=>k==='/threads/'+t.id);
    return r.fulfill({json:one?{...one,items:[]}:answers[k]||{ok:true}});
  });
  const $=s=>page.locator('#wd #mn .pane:not([data-gone]) '+s), wait=n=>page.waitForTimeout(n);
  const snap=async n=>{ if(process.env.SHOTS) await page.screenshot({path:out+'/'+n+'-'+tag+'.png'}) };
  const sec=n=>$(`.pjs[data-pjn="${n}"]`), head=n=>sec(n).locator('.pjcv');   // 펼치기는 오른쪽 꺾쇠(이름 자리는 들어가기)
  try{
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    // 오늘과 종은 어디에도 없다
    if(narrow){
      const tabs=page.locator('#wd .wtabs button'); await tabs.first().waitFor();
      assert.deepEqual(await tabs.evaluateAll(b=>b.map(x=>x.getAttribute('aria-label'))),['plop','메모','작업실','프로젝트']);
      await tabs.nth(3).click();
    }else{
      await page.locator('#wd .dr .slab button').click();
      assert.deepEqual(await page.locator('#wd .dr .fix [data-act=page] .t').allTextContents(),['작업실','메모','만든 것','자동화']);
      assert.equal(await page.locator('#wd .dr .sub,#wd .dr .tw').count(),0);   // 왼쪽 목록은 이름만
    }
    assert.equal(await page.locator('#wd [data-v=today],#wd .bell,#wd .tb-bell').count(),0);
    await head('소식지').waitFor(); await wait(700); await snap('closed');
    assert.deepEqual(await $('.pjs').evaluateAll(a=>a.map(x=>x.dataset.pjn)),['소식지','겨울 여행',LOOSE]);
    assert.equal(await head('소식지').getAttribute('aria-expanded'),'false');
    assert.equal(await sec('소식지').locator('.pjx').evaluate(n=>n.inert),true);
    // 두 개를 함께 펼친다
    await head('소식지').click(); await head(LOOSE).click(); await wait(450); await snap('open');
    assert.equal(await $('.pjs.on').count(),2);
    assert.deepEqual(await sec('소식지').locator('.pjl .tt').allTextContents(),['표지 배치 고르기','알림 소리 줄이기','첫 화면 다듬기','지난 일 4','지난 일 5']);
    assert.equal(await sec('소식지').locator('.pjr button').count(),2);
    assert.equal(await sec('소식지').locator('.pjr small').innerText(),'+1');
    assert.equal(await sec('겨울 여행').locator('.pjr').count(),0);   // 소리만 있는 결과는 그림이 없다
    // 딸린 줄이 없는 확인은 그 밖의 일에
    assert.deepEqual(await sec(LOOSE).locator('.pjl .tt').allTextContents(),['캘린더에 적을까요?','동의서 양식 확인','자리를 골라 주세요','세탁기 설명서 찾기']);
    assert.equal(await sec(LOOSE).locator('.pjf [data-act=more]').count(),0);
    // 더 보기, 다시 그려도 펼친 채로
    await sec('소식지').locator('.pjm').click(); await wait(60);
    assert.equal(await sec('소식지').locator('.pjl').count(),8);
    assert.equal(await $('.pjs.on').count(),2);
    assert.equal(await sec('소식지').locator('.pjx').evaluate(n=>n.offsetHeight>300),true);
    // 머리는 위에 붙고, 거기서 접으면 제자리에 남는다
    const bd=$('.projs .bd'), top=()=>head('소식지').evaluate(n=>Math.round(n.getBoundingClientRect().top-n.closest('.bd').getBoundingClientRect().top));
    await bd.evaluate(n=>n.scrollTop=330); await wait(80); const stuck=await top(); await snap('stuck');
    await head('소식지').click(); await wait(420);
    assert.ok(Math.abs(await top()-stuck)<=1||await bd.evaluate(n=>n.scrollTop<2||n.scrollTop+n.clientHeight>=n.scrollHeight-1),'접은 머리가 제자리에');
    assert.equal(await $('.pjs.on').count(),1);
    await head('소식지').click(); await wait(420);
    // 맡기기: 대화방이 있는 프로젝트는 대화하기 하나, 그 밖의 일만 맡기기(12-18)
    assert.equal(await sec('소식지').locator('[data-act=pjask]').count(),0);
    assert.equal(await sec('소식지').locator('.pjf [data-act=pjroom]').count(),1);
    await sec(LOOSE).locator('[data-act=pjask]').click(); await wait(200); await snap('ask');
    const box=$(`.projs [data-in="pj:${LOOSE}"]`);
    assert.equal(await box.evaluate(n=>n===n.getRootNode().activeElement),true);
    assert.match(await $('.pjto').innerText(),/맡기기|물어보세요/);
    await page.keyboard.press('Escape'); await wait(100);
    assert.equal(await $('.pjto').count(),0);
    // 줄 열기
    await sec('소식지').locator('[data-tid="2"]').click(); await wait(650); await snap('thread');
    assert.equal(await $('.th-pg').count(),1);
    if(narrow){ await page.locator('#wd #mn [data-act=back]:visible').click(); await wait(600); }
    else assert.equal(await sec('소식지').locator('.pjl.cur').getAttribute('data-tid'),'2');
    assert.equal(await $('.pjs.on').count(),2);
    // 만든 것은 그 프로젝트 것만
    await sec('소식지').locator('[data-act=pjmade]').click(); await wait(400);
    assert.deepEqual(await $('.made .row .tt').allTextContents(),['첫 화면 다듬기']); await snap('made');
    // 다시 열어도 그대로
    await page.reload({waitUntil:'domcontentloaded'}); await wait(500);
    await page.evaluate(()=>{ location.hash='#open=today'; }); await wait(500);
    if(narrow) await page.locator('#wd .wtabs button').nth(3).click(); else await page.locator('#wd .dr .slab button').click();
    await wait(500); assert.equal(await $('.pjs.on').count(),2);
    // 이름으로 가면 그 프로젝트가 펼쳐진다
    if(!narrow){
      await page.locator('#wd .dr [data-v="proj:겨울 여행"]').click(); await wait(700);
      assert.equal(await $('.pjs.on').count(),3); await snap('jump');
      assert.equal(await page.locator('#wd .dr .li.on .t').innerText(),'겨울 여행');
    }
    // 메시지는 답하는 화면으로
    await sec(LOOSE).locator('[data-act=pjmsg]').click(); await wait(500); await snap('turn');
    assert.equal((await $('.inbox h1').innerText()).replace(/\s+/g,' '),'내 차례 3');
    assert.equal(await $('.inbox .tc[data-ref="msg:9"]').count(),1);
    assert.equal(await $('.inbox [role=tab]').count(),0);
    const card=$('.inbox .tc[data-ref="msg:9"]');
    assert.equal(await card.locator('[role=radio]').count(),2);
    await card.locator('[role=radio]').filter({hasText:'앞'}).click();
    assert.equal(posts.filter(p=>p==='/msg/9/reply').length,0);
    const [receipt]=await Promise.all([
      page.waitForResponse(r=>r.request().method()==='POST'&&new URL(r.url()).pathname==='/msg/9/reply'),
      card.locator('[data-tc="act:0"]').click(),
    ]);
    assert.equal(receipt.request().postDataJSON().option,0);
    assert.equal(posts.filter(p=>p==='/msg/9/reply').length,1);
    // 부탁한 일정은 자동화의 예약에서 고친다
    if(narrow){ await page.locator('#wd [data-act=tabback]:visible').click(); await wait(300); }
    await page.evaluate(()=>{ location.hash='#open=auto'; }); await wait(700);
    await $('.auto .row.ar').first().click(); await wait(500);
    await $('[data-act=evpick]').first().click(); await wait(100);
    assert.equal(await $('[data-ed="evw:5"]').inputValue(),'1월 4일 15:00'); await snap('event');
    await $('[data-ed="evw:5"]').fill('1월 5일 15:00'); await $('[data-act=evact][data-v=save]').click(); await wait(200);
    assert.ok(posts.includes('/schedule/5'));
    assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),true);
    assert.deepEqual(errors,[]);
    console.log('ok',tag);
  }catch(e){ await page.screenshot({path:out+'/fail-'+tag+'.png'}); console.error(tag,errors,out); throw e; }
  await page.close();
 }
}finally{ await browser.close(); }
})().catch(e=>{ console.error(e); process.exit(1); });
