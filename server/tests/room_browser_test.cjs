// 프로젝트 대화방: 진행 카드와 완료 결과를 구분하고, 둘 다 해당 스레드를 연다.
// PW=<playwright-core 경로> CHROME=<크롬 경로> node tests/room_browser_test.cjs
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--use-mock-keychain']});
 try{for(const width of [1280,390]){
  const page=await browser.newPage({viewport:{width,height:820},serviceWorkers:'block'});
  page.setDefaultTimeout(4700);
  const errors=[],sent=[],roomRequests=[];
  page.on('pageerror',err=>errors.push(String(err)));
  const line={id:31,title:'글자 크기 키우기',phase:'run',project:'사진',updated:1754000000};
  const done={id:32,title:'안내문 만들기',phase:'done',project:'사진',updated:1754000720};
  const threads=[line,done];
  // cards=1 응답은 단계 대신 결과의 본문과 첨부를 보낸다. 한 요청에서 한 일만 끝난 경우.
  const room={name:'사진',more:false,items:[
    {k:'me',text:'글자 크기를 키우고 안내문도 만들어 줘',at:1754000000,via:'room',entry:9,jobs:[4,5]},
    {k:'sent',at:1754000000.001,entry:9,lines:threads.map(({id,title,phase,project})=>({id,title,phase,project,new:true}))},
    {k:'done',job:5,line:done.id,title:done.title,at:done.updated,text:'안내문을 만들었어요.',ok:true,
      card:{head:'안내문을 만들었어요.',files:[{name:'안내문.hwpx',url:'/jobs/5/file'}],missed:'사진은 아직 넣지 못했어요.'}}]};
  await page.addInitScript(()=>{window.PLOP_API='';window.EventSource=class extends EventTarget{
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
    if(k==='/projects/cards')json={projects:[{name:'사진',state:'on',threads}]};
    if(k==='/project/사진/room'){
      roomRequests.push(u.searchParams.get('cards'));
      json=room;
    }
    if(k==='/state')json={jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],inbox:{pending:[],count:0,new:0}};
    if(k==='/threads')json={threads};
    for(const t of threads)if(k==='/threads/'+t.id)json={...t,items:[]};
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
  assert.equal(roomRequests.at(-1),'1','대화방은 결과 카드가 포함된 자료를 요청함');
  assert.equal(await rm.locator('.rm-me').count(),1);
  const card=rm.locator('.rm-card');
  assert.equal(await card.count(),1,'끝난 일은 진행 카드로 중복 표시하지 않음');
  assert.equal(await card.getAttribute('data-id'),String(line.id));
  assert.equal(await card.getAttribute('data-s'),'run');
  assert.equal(await card.locator('b').innerText(),line.title);
  assert.equal(await rm.locator('.rm-pill').count(),0,'파란 알약 없음(12-18)');
  assert.equal(await rm.locator('.rm-step').count(),0,'단계는 줄을 세우지 않음(12-18)');
  assert.equal(await rm.locator('.rm-grp').count(),1,'진행 중인 일은 한 묶음');
  assert.equal(await rm.locator('.rm-say').count(),1,'끝난 일의 결과는 한 번만 표시');
  const from=rm.locator('.rm-say .rm-from');
  assert.equal(await from.getAttribute('data-id'),String(done.id));
  assert.equal(await from.locator('span').innerText(),done.title);
  const result=wd.locator('.wd-rm .rc-say:visible');
  await result.waitFor();
  assert.equal(await result.locator('.rc-told').innerText(),'안내문을 만들었어요');
  assert.equal(await result.locator('.rc-file').innerText(),'안내문.hwpx');
  assert.match(await result.innerText(),/사진은 아직 넣지 못했어요/);
  assert.equal(await rm.locator('.rm-tail').count(),0,'꼬리 없음');
  if(process.env.SHOT_DIR) await page.screenshot({path:process.env.SHOT_DIR+'/대화방-가짜자료-'+width+'.png'});
  if(width<700){   // 좁은 화면 머리줄: 오른쪽 유리 동그라미가 이 프로젝트의 스레드 목록을 연다
    await wd.locator('.rm-lsb').click();
    assert.deepEqual(await wd.locator('.rm-ls:popover-open button').allInnerTexts(),[done.title,line.title]);
    await wd.locator('.rm-lsb').click();   // 단추로도 닫힌다
  }
  const input=wd.locator('[data-in="room:사진"]').last();
  if(width===390){
    await input.focus();
    await wd.locator('.rm-pg .quick-folder').click();
    const folders=page.locator('dialog.folder-picker[open]');
    await folders.locator('[data-act=pick]').first().click();
    await input.focus();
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
  await wd.locator('#mn .pane:not([data-gone]) [data-in="th:31"]').waitFor();
  await page.evaluate(()=>window.plopWide.go('projects'));
  await wait(600);
  if(await wd.locator('.pjcv[data-v="사진"]').getAttribute('aria-expanded')!=='true')await wd.locator('.pjcv[data-v="사진"]').click();
  assert.equal(await wd.locator('.pjs[data-pjn="사진"] .pjf [data-act=pjask]').count(),0,'맡기기는 대화하기 하나로(12-18)');
  await wd.locator('.pjs[data-pjn="사진"] .pjf [data-act=pjroom]').click();
  await wd.locator('.rm').waitFor();
  await from.click();
  await wd.locator('#mn .pane:not([data-gone]) [data-in="th:32"]').waitFor();
  assert.deepEqual(errors,[]);
  console.log('OK',width);
  await page.close();
 }}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
