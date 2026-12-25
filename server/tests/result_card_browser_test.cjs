// 결과 카드의 과정, 홈에서 하는 중인 일 누르기: 지어낸 자료로 화면만. 서버와 AI 는 켜지 않는다.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(process.env.WEB||path.join(__dirname,'../web')),origin='http://plop.test',ts=Date.now()/1000,shots=process.env.SHOTS;
const process3={phases:[{name:'로그인 상태 확인',done:true,desc:'저장된 로그인은 없었어요.',sec:8},
  {name:'로그인 창 열기',done:true,desc:'창이 뜬 것까지 확인했어요.',sec:20},{name:'로그인 기다리기',done:true,time:'9분',sec:540,desc:'로그인이 없어 창을 닫았어요.'}],
 used:{tokens:75000,week:6,who:[{name:'claude',model:'Sonnet',effort:'보통'}]},log:{title:'작업 기록',url:'/done/7/log'}};
const past={kind:'result',job:7,round:1,latest:true,at:ts,head:'로그인 창을 열었지만 로그인이 없어 약 9분 뒤 닫혔어요.',missed:'창이 지금은 닫혀 있어요. 다시 열어 달라고 해 주세요.',foot:'10분 · Claude',process:process.env.CARD?JSON.parse(fs.readFileSync(process.env.CARD)):process3};
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 const open=async(size,phase='done',wait=0,touch=false,theme=process.env.THEME||'dark',over={})=>{
  const page=await browser.newPage({viewport:size,deviceScaleFactor:shots?2:1,hasTouch:touch,isMobile:touch,serviceWorkers:'block',reducedMotion:'reduce',colorScheme:theme}),errors=[];
  page.on('pageerror',e=>errors.push(String(e)));
  await page.addInitScript(()=>{window.PLOP_API='';window.EventSource=class extends EventTarget{constructor(){super();queueMicrotask(()=>{this.onopen?.({});this.dispatchEvent(new Event('open'))})}close(){}}});
  const thread={id:1,job:7,project:'자료 모으기',title:'로그인 창 열기',phase,sub:'창을 여는 중',engine:'claude',updated:ts};
  await page.route('**/*',async r=>{
   const url=new URL(r.request().url()),p=decodeURIComponent(url.pathname);
   if(url.origin!==origin)return r.abort();
   if(p==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
   if(p==='/i18n.js'||p.startsWith('/fonts/'))return r.fulfill({path:web+p});
   if(p==='/threads/1'&&wait)await new Promise(f=>setTimeout(f,wait));
   const json={'/desktop':{version:1,assignmentLimit:8,workfolders:1,permission:{level:'basic'},items:[thread],projects:[{name:'자료 모으기'}]},'/threads':{threads:[thread]},'/inbox':{me:[],new:[],count:0},'/health':{ok:true,features:{}},
    '/workbench':{version:1,items:[thread]},'/state':{jobs:phase==='run'?[{id:7,status:'running',title:thread.title,topic:thread.project,step:1}]:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[]},
    '/threads/1':{...thread,cards:3,items:[{kind:'talk',who:'me',text:'로그인 창 열어 줘',at:ts,done:true},phase==='run'?{kind:'step',job:7,s:'r',t:'창 열기',now:'창을 여는 중',ai:'claude',plan:[{t:'로그인 상태 확인',s:'d'},{t:'로그인 창 열기',s:'c'},{t:'로그인 기다리기',s:'w'}],at:ts-240,...over}:{...past,...over},{kind:'moved',at:ts,to:{id:99,title:'되돌리기 전 · 로그인'}}]},'/threads/archived':{threads:[{id:99,title:'되돌리기 전 · 로그인',project:'자료 모으기'}]}}[p]||{ok:true};
   return r.fulfill({contentType:'application/json',body:JSON.stringify(json)}).catch(()=>{});
  });
  await page.goto(origin+'/');
  return {page,errors};
 };
 try{
  for(const [name,size,width] of [['wide',0],['narrow',366],['broad',0,1500]]){
   const v=await open({width:width||1300,height:900},'new',0,name==='narrow');
   await v.page.locator('[data-do="thread"]:visible').first().click();
   const card=v.page.locator('.rc:visible').first();await card.waitFor();
   await card.locator('[data-rc="fold"]').click();await v.page.mouse.move(0,0);if(size)await card.evaluate((e,w)=>{e.style.width=w+'px'},size);
   if(shots)await card.screenshot({path:shots+'/'+name+'.png'});
   if(!process.env.CARD){
    const text=await card.innerText();
    assert.match(text,/저장된 로그인은 없었어요/);assert.match(text,/과정 3단계/);assert.match(text,/Sonnet 보통 · 이번 주 한도 6%/);
    assert.equal(await card.locator('ol li').count(),3);assert.equal(await card.locator('.rc-steps .on b').innerText(),'로그인 기다리기');
    const sizes=await card.evaluate(e=>{const w=document.createTreeWalker(e,4),o=new Set();while(w.nextNode())if(w.currentNode.data.trim()){const c=getComputedStyle(w.currentNode.parentElement);o.add(parseFloat(c.fontSize)+'/'+c.fontWeight)}return [...o].sort()});
    assert.deepEqual(sizes,name==='narrow'?['12/400','12/500','13/400','15/400','15/500','16/640']:['12/400','12/500','13/400','14/400','14/500','15/640'],'디자인 언어의 크기만');
    assert(await card.evaluate(e=>e.scrollWidth<=e.clientWidth),'옆으로 넘치지 않는다');
   }
   assert.deepEqual(v.errors,[]);await v.page.close();
  }
  const v=await open({width:1300,height:900},'run',700),row=v.page.locator('#home-flow [data-do="thread"]');
  await row.waitFor();await row.click();
  for(let n=0;n<12;n++){assert(await v.page.evaluate(()=>(h=>h&&!('aux' in h.dataset))(document.querySelector('[data-studio]:not(html)'))),'옛 화면이 비치지 않는다');if(shots)await v.page.screenshot({path:shots+'/run'+n+'.png'});await v.page.waitForTimeout(100)}
  const card=v.page.locator('.rc-step:visible').first();await card.waitFor();
  // 하는 중에도 끝난 과정과 같은 표: 지금 단계만 밝고 표시는 줄마다 하나, 색 점과 막대는 없다
  const li=card.locator('.rc-steps li');assert.equal(await li.count(),3);
  assert.equal(await card.locator('.rc-steps [aria-current=step] b').innerText(),'로그인 창 열기');assert.equal(await card.locator('.rc-steps .on p').innerText(),'창을 여는 중');
  assert.deepEqual(await li.evaluateAll(a=>a.map(e=>e.querySelectorAll('small>*').length)),[1,1,0]);assert.equal(await card.locator('.rc-ring').count(),1);
  assert.match(await card.locator('.rc-foot').innerText(),/과정 3단계\s*4분째\s*Claude/);if(shots)await card.screenshot({path:shots+'/step.png'});
  assert.deepEqual(v.errors,[]);
  // 옮긴 차례가 보관돼 있으면 보관한 스레드로 간다
  await v.page.getByText('되돌리기 전 · 로그인 열기').click();await v.page.getByRole('heading',{name:'보관한 스레드'}).waitFor({timeout:5000});if(shots)await v.page.screenshot({path:shots+'/arc.png'});
  const draw=async over=>{const w=await open({width:1300,height:900},'run',0,false,undefined,over);await w.page.locator('#home-flow [data-do="thread"]').click();const c=w.page.locator('.rc-step:visible').first();await c.waitFor();
   const n=s=>c.locator(s).count(),r={text:await c.innerText(),rows:await n('.rc-steps li'),rings:await n('.rc-ring'),dots:await n('.rc-dot'),fold:await n('.rc-foot [data-rc=fold]')};assert.deepEqual(w.errors,[]);await w.page.close();return r};
  const [bare,asks,held,acts]=await Promise.all([draw({plan:[],now:'자료를 모으는 중'}),draw({waits:true,now:'답을 기다리고 있어요'}),
   draw({plan:[],lines:[{id:'hold',state:'held',text:'멈췄어요',acts:[{id:'go',label:'이어서 하기',call:{path:'/x'}}]}]}),draw({acts:[{label:'멈추기',call:{path:'/x'}}]})]);
  assert.deepEqual([bare.rows,bare.rings],[1,1],'단계가 없으면 지금 하는 것 한 줄');assert.match(bare.text,/자료를 모으는 중/);
  assert.deepEqual([asks.rings,asks.dots],[0,1],'답을 기다리면 돌지 않는다');
  assert.equal(held.rows,0);assert.match(held.text,/멈췄어요/);assert.equal(acts.fold,1,'멈추기는 아랫줄 뒤에');
  // 끝난 카드: 글과 결과물, 과정, 맨 아래 단추 둘. 밝은 단추는 오른쪽에 하나
  const next=[{id:'a',label:'카드 문구 다듬기',do:'follow'},{id:'b',label:'안내 문구 통일하기',do:'follow'},{id:'c',label:'점검표 보내기',do:'follow'}];
  const files=[{name:'점검표.md',kind:'글',url:'/jobs/7/file'}],merge={id:'merge',state:'held',text:'원본에 넣을까요',acts:[{id:'go',label:'넣기',main:true,call:{path:'/x'}}]};
  for(const [name,over,want] of [['둘과 나머지',{next,files,missed:''},[1,3]],['하나',{next:next.slice(0,1),missed:''},[1,1]],['못 한 것',{next:next.slice(0,2),files},[1,2]],['위에 밝은 단추',{next:next.slice(0,2),lines:[merge]},[1,2]],['할 일 없음',{files},[0,0]]])for(const touch of shots?[false,true]:[true]){
   const w=await open({width:1300,height:900},'new',0,touch,undefined,over);await w.page.locator('[data-do="thread"]:visible').first().click();const c=w.page.locator('.rc:visible').first();await c.waitFor();if(touch)await c.evaluate(e=>{e.style.width='378px'});
   if(shots)await c.screenshot({path:`${shots}/${name}-${touch?'phone':'wide'}.png`});
   assert.deepEqual([await c.locator('.tc-main').count(),await c.locator('[data-rc^="next:"]').count()],want,name);
   if(want[1]>1&&!over.lines){const [no,go,foot]=await Promise.all(['.tc-no','.tc-main','.rc-foot'].map(s=>c.locator(s).boundingBox()));assert(no.x<go.x&&Math.abs(no.width-go.width)<1&&no.y===go.y&&no.y>=foot.y+foot.height,name+': 같은 크기로 맨 아래에')}
   assert.deepEqual(w.errors,[]);await w.page.close();
  }
 }finally{await browser.close()}
 console.log('PASS');
})().catch(e=>{console.error(e);process.exit(1)});
