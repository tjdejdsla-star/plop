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
    {k:'done',job:5,line:31,title:'글자 크기 키우기',text:'두 곳을 키웠어요',ok:true,path:''}]};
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
  assert.match(await rm.innerText(),/새 줄을 열어 맡겼어요/);
  assert.equal(await rm.locator('.rm-pill[data-id="31"]').count(),2,'맡긴 줄과 끝난 줄 이름은 파란 알약');
  assert.equal(await rm.locator('.rm-tail[data-id="31"]').count(),1,'끝남 위 꼬리에 줄 이름');
  assert.deepEqual(await rm.locator('.rm-step').allInnerTexts(),['"글자 크기 키우기" 시작했어요','1/2 화면 읽기'],'단계마다 작은 줄');
  const input=wd.locator('[data-in="room:사진"]').last();
  await input.fill('사진도 같이');
  await input.press('Enter');
  await wait(400);
  assert.equal(sent.length,1);
  assert.equal(sent[0].room,'사진','대화방에서 보낸 말에 room');
  assert.match(sent[0].text,/사진도 같이/);
  assert.equal(await rm.locator('.rm-me').count(),2,'보낸 말은 바로 보임');
  await rm.locator('.rm-pill[data-id="31"]').first().click();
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
