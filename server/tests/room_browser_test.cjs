// 프로젝트 대화방(room-1217): 펼친 프로젝트 맨 위 '대화' 줄 → 대화방 장, 보내기는 /capture 에 room 을 붙이고, 줄 조각은 그 줄을 연다.
// PW=<playwright-core 경로> CHROME=<크롬 경로> node tests/room_browser_test.cjs
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--use-mock-keychain']});
 try{for(const width of [1280,390]){
  const page=await browser.newPage({viewport:{width,height:820},serviceWorkers:'block'});
  page.setDefaultTimeout(4700);
  const errors=[],sent=[];
  page.on('pageerror',err=>errors.push(String(err)));
  const line={id:31,title:'글자 크기 키우기',phase:'done',project:'사진',updated:1754000000};
  const room={name:'사진',more:false,items:[
    {k:'me',text:'글자 크기 키워 줘',at:1754000000,via:'room',jobs:[5]},
    {k:'sent',at:1754000001,entry:9,lines:[{id:31,title:'글자 크기 키우기',new:true,project:'사진'}]},
    {k:'start',job:5,line:31,title:'글자 크기 키우기'},
    {k:'step',job:5,line:31,title:'글자 크기 키우기',text:'화면 읽기',i:1,n:2,at:1754000001.5},
    {k:'done',job:5,line:31,title:'글자 크기 키우기',text:'두 곳을 키웠어요',ok:true,path:'',meta:{files:{n:1,kind:'한글 문서'},missed:true,time:'12분'}}]};
  await page.addInitScript(()=>{window.HUB_API='';window.EventSource=class extends EventTarget{
   constructor(){super();window.stream=this;queueMicrotask(()=>{this.onopen?.({});this.dispatchEvent(new Event('open'))})}
   close(){}
  }});
  await page.route('**/*',r=>{
    const u=new URL(r.request().url()), k=decodeURIComponent(u.pathname);
    if(u.origin!=='http://plop.test')return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
    let json={ok:true};
    if(width===390){
      if(k==='/health')json={features:{workfolders:1}};
      if(k==='/permissions')json={level:'basic',levels:['basic','auto','super','manual'].map(id=>({id,label:id}))};
      if(k==='/workfolders')json={state:'pick',alias:'사진',items:[{name:'원본 자료',path:'/home/example/Projects/원본 자료',stamp:'1-2',short:'~/Projects/원본 자료'}],home:{short:'~/plop'}};
    }
    if(k==='/projects/cards')json={projects:[{name:'사진',state:'on',threads:[line]}]};
    if(k==='/project/사진/room')json=room;
    if(k==='/state')json={jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],inbox:{pending:[],count:0,new:0}};
    if(k==='/threads')json={threads:[line]};
    if(k==='/inbox')json={me:[],new:[],count:0};
    if(k==='/workbench')json={version:1,items:[]};
    if(k==='/capture'){sent.push(r.request().postDataJSON());json={ok:true,mode:'job',id:6}}
    return r.fulfill({json});
  });
  await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
  const wd=page.locator('#wd'),wait=ms=>page.waitForTimeout(ms);
  await wd.locator('.home').first().waitFor();
  await wait(700);   // 첫 그림이 자리 잡을 때까지(좁은 화면은 아래 탭이 늦게 보임)
  for(let i=0;;i++){ try{ await wd.locator('[data-act="page"][data-v="projects"]:visible').first().click({timeout:1500}); break }catch(e){ if(i>3) throw e } }   // 첫 그림 중 다시 그려지면 한 번 더
  await wait(500);
  const go=wd.locator('.pjgo[data-v="사진"]');
  await go.waitFor({state:'visible'});
  assert.doesNotMatch(await wd.locator('.pjh[data-v="사진"]').innerText(),/끝났어요/,'이름 아래 소식 줄 없음');
  assert.equal(await wd.locator('.pjroom').count(),0,'대화 줄 없음');
  await go.click();   // 이름 자리를 누르면 대화방
  const rm=wd.locator('.rm');
  await rm.waitFor();
  assert.equal(await rm.locator('.rm-me').count(),1);
  const card=rm.locator('.rm-card[data-id="31"]');
  assert.equal(await card.count(),1,'맡긴 줄은 카드 한 장(12-18 앱 그림)');
  assert.match(await card.innerText(),/글자 크기 키우기[\s\S]*새 스레드 · 끝났어요/);
  assert.equal(await rm.locator('.rm-pill').count(),0,'파란 알약 없음(12-18)');
  assert.equal(await rm.locator('.rm-step').count(),0,'단계는 줄을 세우지 않음(12-18)');
  assert.equal(await rm.locator('.rm-grp').count(),1,'맡김과 끝남은 한 묶음');
  assert.equal(await rm.locator('.rm-grp .rm-pl').count(),1,'카드 아래 결과 말풍선 하나');
  assert.equal(await rm.locator('.rm-tail').count(),0,'꼬리 없음');
  assert.match(await card.innerText(),/끝났어요 · 12분/,'12-18 시안 A: 끝난 카드에 걸린 시간');
  assert.equal((await rm.locator('.rm-grp .rm-pl .rm-meta').innerText()).trim(),'한글 문서 1 · 못 한 것 1','12-18 시안 A: 접힌 결과 아래 작은 메타');
  if(process.env.SHOT_DIR) await page.screenshot({path:process.env.SHOT_DIR+'/대화방-가짜자료-'+width+'.png'});
  if(width<700){   // 좁은 화면 머리줄: 오른쪽 유리 동그라미가 이 프로젝트의 스레드 목록을 연다
    await wd.locator('.rm-lsb').click();
    assert.deepEqual(await wd.locator('.rm-ls:popover-open button').allInnerTexts(),['글자 크기 키우기']);
    await wd.locator('.rm-lsb').click();   // Esc 는 뒤로 가기라 단추로 닫는다
  }
  const input=wd.locator('[data-in="room:사진"]').last();
  if(width===390){
    await wd.locator('.rm-pg [data-act=attachment]').click();
    await wd.locator('[data-media=deskFolder]').click();
    const folders=page.locator('dialog.folder-picker[open]');
    await folders.locator('[data-act=pick]').first().click();
    await folders.locator('[data-act=ok]').click();
    await wd.locator('.rm-pg [data-act=lvpick]').click();
    await wd.locator('.ctx button').filter({hasText:/^auto$/i}).last().click();
  }
  await input.fill('사진도 같이');
  await input.press('Enter');
  await wait(400);
  assert.equal(sent.length,1);
  assert.equal(sent[0].room,'사진','대화방에서 보낸 말에 room');
  assert.match(sent[0].text,/사진도 같이/);
  if(width===390){
    assert.equal(sent[0].folder.stamp,'1-2');
    assert.equal(sent[0].perm,'auto');
    assert.equal(await wd.locator('.rm-pg [data-act=lvpick].on').count(),0);
  }
  assert.equal(await rm.locator('.rm-me').count(),2,'보낸 말은 바로 보임');
  await card.click();
  await wait(600);
  assert.equal(await wd.locator('#mn .pane:not([data-gone]) [data-in="th:31"]').count(),1,'조각은 그 줄을 오른쪽에서 연다');
  await page.evaluate(()=>window.plopWide.go('projects'));
  await wait(600);
  if(await wd.locator('.pjcv[data-v="사진"]').getAttribute('aria-expanded')!=='true')await wd.locator('.pjcv[data-v="사진"]').click();
  assert.equal(await wd.locator('.pjs[data-pjn="사진"] .pjf [data-act=pjask]').count(),0,'맡기기는 대화하기 하나로(12-18)');
  await wd.locator('.pjs[data-pjn="사진"] .pjf [data-act=pjroom]').click();
  await wd.locator('.rm').waitFor();
  assert.deepEqual(errors,[]);
  console.log('OK',width);
  await page.close();
 }}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
