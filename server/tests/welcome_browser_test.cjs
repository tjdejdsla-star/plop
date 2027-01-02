// Walk through the page that meets a new user, with stand-ins for the Mac app and for the server.
'use strict';
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||path.join(process.env.PLOP_ROOT||path.join(__dirname,'..'),'web'),home='http://127.0.0.1:8787';
const delay=ms=>new Promise(r=>setTimeout(r,ms));
const TYPES={html:'text/html',css:'text/css',js:'text/javascript',woff2:'font/woff2',wav:'audio/wav'};
const tool=(id,state)=>({id,name:id,state,action:state==='ready'?null:{do:state,label:''},busy:'',note:'',hide:false});

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  args:['--use-gl=angle','--use-angle=swiftshader','--enable-unsafe-swiftshader','--ignore-gpu-blocklist','--disable-background-networking']});
 const failed=[],ran=[];

 // plop: what the server and the app are asked, and what they answer
 async function open(o={}){
  const P={asked:[],app:[],tools:o.tools||[tool('claude','ready'),tool('codex','login'),tool('gemini','install'),tool('local','install')],
   mac:{files:null,accessibility:false,screen:false,control:{name:'손쉬운 사용',quick:true},...o.mac},web:{have:false,on:false,paired:false,laid:false,waiting:false,...o.web},first:{perm:'basic',...o.first},devices:[],up:true,...o.plop};
  const ctx=await browser.newContext({viewport:{width:460,height:560},locale:o.locale||'ko-KR',reducedMotion:o.moving?'no-preference':'reduce',serviceWorkers:'block'});
  const page=await ctx.newPage(),errors=[];
  page.setDefaultTimeout(o.moving?25000:9000);   // without a graphics chip the moving drop is slow to draw
  page.on('pageerror',e=>errors.push(e.message));
  const answer=(url,body)=>{
   if(body)P.asked.push([url,body]);
   if(url==='/i18n')return{lang:body?.lang||(o.locale||'ko').slice(0,2)};
   if(url==='/engines'||url==='/engines/scan')return{connect:{at:1,tools:P.tools}};
   if(url==='/engines/connect'){Object.assign(P.tools.find(t=>t.id===body.id),{state:'ready',action:null});return{ok:true}}
   if(url==='/internal/direct/access')return o.far||P.noStatus?null:P.mac;
   if(url==='/internal/direct'){
    if(P.rejectPane===body.pane)return null;
    if(P.reply)return P.reply(body.pane,P.mac);
    if(!P.stuck)P.mac[body.pane]=true;
    return{ok:true}
   }
   if(url==='/internal/direct/chrome'){
    if(o.far||o.noweb)return null;
    if(body&&P.refuse){P.refuse=false;return null}
    if(body?.action==='lay')P.web.laid=true;if(body?.action==='start')P.web.waiting=true;if(body?.action==='off')P.web.on=P.web.paired=false;
    if(body?.action==='store')P.web.waiting=true;
    return P.web
   }
   if(url==='/internal/link')return{devices:P.devices,pairing:P.pairing,web:'https://link.example'};
   if(url==='/internal/link/pair')return{pairing:P.pairing={qr:'plop://pair#abcdefghijklmnop',expires_in:600}};
   if(url==='/permissions')return{level:body.level};
   if(url==='/remove'){if(P.keepsRunning)return null;setTimeout(()=>{P.up=false},500);return{ok:true}}
   if(url==='/firstrun')return body?(P.full?null:Object.assign(P.first,body,{done_at:1})):P.first;
   return url==='/health'?{ok:true}:null;
  };
  await page.route('**/*',r=>{
   const u=new URL(r.request().url()),k=u.pathname;
   if(u.origin!==home)return r.abort();
   if(k==='/')return r.fulfill({contentType:'text/html',body:'<title>home</title>'});
   const file=path.join(web,k==='/welcome/live.js'?'desktop/live.js':k==='/welcome/'?'welcome/index.html':k);
   if(/^\/(welcome|fonts|sounds)\//.test(k)&&fs.existsSync(file))return r.fulfill({path:file,contentType:TYPES[file.split('.').pop()]});
   if(!P.up)return r.abort();
   const body=r.request().postData(),said=answer(k,body?JSON.parse(body):undefined);
   return r.fulfill({status:said?200:403,json:said||{error:'no'}});
  });
  if(o.app){
   await page.exposeFunction('__app',async m=>{
    P.app.push(m);
    if(m.act==='env')return{mode:P.mode||o.app,lang:o.locale||'ko-KR',version:'9.9',news:['하나','둘']};
    if(m.act==='api'){const said=await answer(m.path,m.body?JSON.parse(m.body):undefined);return{status:said?200:403,text:JSON.stringify(said||{})}}
    if(m.act==='install'){
     for(const s of ['files','start'])await page.evaluate(x=>window.plopStep(x),s);
     return P.why?{ok:false,why:P.why,log:'기록 한 줄'}:{ok:true};
    }
    return m.act==='remove'?{ok:!P.keepsRunning}:null;
   });
   await page.addInitScript(()=>{window.webkit={messageHandlers:{plop:{postMessage:m=>window.__app(m)}}}});
  }
  await page.goto(home+'/welcome/'+(o.hash||''));
  const see=text=>page.waitForFunction(t=>document.querySelector('#su h2, #su p')&&document.querySelector('#su').textContent.includes(t),text);
  const tap=async(what,scope='#su')=>page.locator(`${scope} button:not([disabled])`).filter({hasText:what}).first().click();
  const left=()=>page.waitForFunction(()=>document.title==='home');
  const saved=url=>P.asked.filter(a=>a[0]===url).map(a=>a[1]);
  const times=async(act,n)=>{const count=()=>P.app.filter(m=>m.act===act).length;for(let i=0;i<80&&count()<n;i++)await delay(50);assert.equal(count(),n,act)};
  const drop=()=>page.evaluate(()=>+getComputedStyle(document.getElementById('flat')||document.getElementById('sea')).opacity);   // how much of the drop shows
  return{P,page,errors,see,tap,left,saved,times,drop,close:()=>ctx.close()};
 }
 const cases={
  async 'the first setup, from hello to home'(){
   const t=await open({app:'first'});
   await t.tap('시작하기');
   await t.see('AI를 연결해 주세요');
   await t.tap('로그인');
   await t.page.waitForFunction(()=>document.querySelector('[data-ai=codex]').textContent.includes('연결됨'));
   assert.deepEqual(t.saved('/engines/connect'),[{id:'codex',do:'login'}]);
   await t.tap('계속');
   await t.times('front',1);   // signing in happens in a browser, so the window comes back by itself
   await t.see('Mac 권한을 켜 주세요');
   await t.tap('켜기');
   await t.see('권한을 모두 켰어요');
   assert.deepEqual(t.saved('/internal/direct').map(b=>b.pane),['files','accessibility','screen']);
   await t.times('front',2);   // and from System Settings
   assert.deepEqual(t.P.app.filter(m=>m.act==='guide'&&m.pane).map(m=>m.pane),['accessibility','screen'],'macOS itself asks about folders, so nothing points at System Settings');
   await t.tap('계속');
   await t.see('얼마나 알아서 할까요?');
   const memoPick=t.page.locator('[data-a="suggest"]');
   assert.equal(await memoPick.getAttribute('aria-checked'),'false');
   await memoPick.click();
   await t.page.click('[data-v=auto]');
   assert.equal(await memoPick.getAttribute('aria-checked'),'true');
   await t.tap('계속');
   await t.see('iPhone 에서도 맡겨 보세요');
   t.P.devices=[{id:'a',name:'내 iPhone'}];
   await t.see('iPhone 이 연결됐어요');
   await t.tap('plop 시작하기');
   await t.page.waitForTimeout(300);
   assert.deepEqual(t.saved('/firstrun'),[{folders:[],perm:'auto',awake:true,suggest:true}]);
   assert.equal(t.P.app.at(-1).act,'home');
   return t;
  },
  async 'the drop is there only while there is something to wait for'(){
   const t=await open({app:'wait',moving:true});
   await t.see('plop 을 켜고 있어요');
   assert.equal(await t.page.evaluate(()=>!!document.getElementById('sea').getContext('webgl2')),true);
   assert.equal(await t.drop(),1);
   const flat=await t.page.evaluate(()=>new Promise(r=>{   // the graphics process can go away at any time: dots that chase each other take over, in its place and at its size
    new MutationObserver(()=>{const f=document.getElementById('flat');if(!f)return;const w=[f.offsetWidth];(function look(){w.push(f.offsetWidth);w.length<20?requestAnimationFrame(look):r([...new Set(w)])})()}).observe(document.body,{childList:true,subtree:true});
    document.getElementById('sea').getContext('webgl2').getExtension('WEBGL_lose_context').loseContext()
   }));
   assert.ok(flat[0]===0&&flat.length===2&&flat[1]>60&&flat[1]<200,flat.join(' '));
   assert.equal(await t.drop(),1);
   t.P.mode='resume';
   await t.page.evaluate(()=>window.plopStep('ready'));
   await t.see('AI를 연결해 주세요');
   await t.page.waitForTimeout(400);
   assert.equal(await t.drop(),0);
   return t;
  },
  async 'opened before plop itself is up, the drop waits and then goes on'(){
   const t=await open({app:'wait'});
   await t.see('plop 을 켜고 있어요');
   assert.equal(await t.page.locator('#su button').count(),0,'nothing to press yet');
   for(const [mode,text] of [['resume','AI를 연결해 주세요'],['repair','AI를 연결해 주세요']]){
    t.P.mode=mode;t.P.app.length=0;
    await t.page.evaluate(()=>window.plopStep('ready'));
    await t.see(text);
    assert.equal(t.P.app.some(m=>m.act==='install'),mode==='repair');
   }
   return t;
  },
  async 'setup that fails can be tried again'(){
   const t=await open({app:'first',plop:{why:'space'}});
   await t.tap('시작하기');
   await t.see('저장 공간이 부족해요');
   await t.tap('자세히');
   await t.see('기록 한 줄');
   t.P.why='';
   await t.tap('다시 하기');
   await t.see('AI를 연결해 주세요');
   return t;
  },
  async 'without any AI there is one thing to press'(){
   const t=await open({app:'resume',tools:['claude','codex','gemini','local'].map(id=>tool(id,'install'))});
   await t.see('AI 하나만 연결해 주세요');
   assert.equal(await t.page.locator('.foot .go').isDisabled(),true);
   assert.equal(await t.page.locator('.dk1').count(),1);
   assert.equal(await t.drop(),0);
   await t.tap('설치');
   await t.page.waitForSelector('.foot .go:not([disabled])');
   return t;
  },
  async 'Deny in the window of macOS counts as Skip'(){
   const t=await open({app:'resume',mac:{files:true},plop:{stuck:true}});
   await t.see('AI를 연결해 주세요');
   await t.tap('계속');
   await t.see('Mac 권한을 켜 주세요');
   await t.tap('켜기');
   for(const pane of ['accessibility','screen']){
    await t.page.waitForFunction(p=>document.querySelector(`[data-perm=${p}]`).textContent.includes('시스템 설정에서'),pane);
    await t.page.evaluate(()=>window.plopStep('denied'));
   }
   await t.see('나머지는 나중에 켜도 돼요');
   assert.deepEqual(t.saved('/internal/direct').map(b=>b.pane),['accessibility','screen']);
   return t;
  },
  async 'leaving the permissions half way puts System Settings away'(){
   const t=await open({app:'resume',mac:{files:true},plop:{stuck:true}});
   await t.see('AI를 연결해 주세요');
   await t.tap('계속');
   await t.see('Mac 권한을 켜 주세요');
   await t.tap('켜기');
   await t.see('시스템 설정에서 plop 을 켜 주세요');
   await t.page.click('[aria-label=뒤로]');
   await t.see('AI를 연결해 주세요');
   assert.deepEqual(t.P.app.filter(m=>m.act==='guide'),[{act:'guide',pane:'accessibility',label:'손쉬운 사용',name:'plop'}]);
   await t.times('front',1);
   return t;
  },
  async 'Mac permissions use all three folder results even before the summary arrives'(){
   const t=await open({app:'resume',mac:{accessibility:true,screen:true},plop:{reply(pane,m){
    m.folders=['desktop','documents','downloads'].map(id=>({id,ok:true}));m.asking=false;return{ok:true,prompt:true}
   }}});
   await t.tap('계속');await t.tap('켜기');await t.see('권한을 모두 켰어요');
   assert.deepEqual(t.saved('/internal/direct').map(b=>b.pane),['files']);
   assert.equal(await t.page.locator('[data-perm] .sp').count(),0);
   return t;
  },
  async 'Mac permissions stop for an unresolved folder and retry in Files and Folders'(){
   const t=await open({app:'resume',mac:{accessibility:true,screen:true,who:{name:'plop-core'}},plop:{reply(pane,m){
    m.folders=['desktop','documents','downloads'].map(id=>({id,ok:id==='documents'?null:true}));
    m.asking=false;m.filesAsked=true;return{ok:true,prompt:true}
   }}});
   await t.tap('계속');await t.tap('켜기');await t.see('권한을 확인하지 못했어요');
   await t.see('개인정보 보호 및 보안 → 파일 및 폴더');
   assert.equal(await t.page.locator('[data-perm] .sp').count(),0);
   t.P.reply=null;await t.tap('다시 시도');await t.see('권한을 모두 켰어요');
   assert.deepEqual(t.P.app.filter(m=>m.act==='guide'&&m.pane),[{act:'guide',pane:'files',label:'파일 및 폴더',name:'plop-core'}]);
   return t;
  },
  async 'Mac permissions stop on a failed screen request and notice a later grant'(){
   const t=await open({app:'resume',mac:{accessibility:true,files:true,who:{name:'plop-core'}},plop:{rejectPane:'screen'}});
   await t.tap('계속');await t.tap('켜기');await t.see('권한을 확인하지 못했어요');
   assert.equal(await t.page.locator('[data-perm] .sp').count(),0);
   assert.deepEqual(t.P.app.find(m=>m.act==='guide'&&m.pane),{act:'guide',pane:'screen',label:'화면 및 시스템 오디오 녹음',name:'plop-core'});
   await t.see('개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹음');
   t.P.mac.screen=true;await t.page.evaluate(()=>dispatchEvent(new Event('focus')));
   await t.see('권한을 모두 켰어요');await t.tap('계속');await t.see('얼마나 알아서 할까요?');
   assert.equal(t.saved('/internal/direct').length,1);
   return t;
  },
  async 'Mac permissions poll even while the screen request has not returned'(){
   let finish;
   const t=await open({app:'resume',mac:{accessibility:true,files:true},plop:{reply(pane,m){
    m.screen=true;return new Promise(r=>{finish=r})
   }}});
   await t.tap('계속');await t.tap('켜기');await t.see('시스템 설정에서 plop 을 켜 주세요');
   await t.page.evaluate(()=>window.plopStep('denied','files'));
   await t.see('권한을 모두 켰어요');finish({ok:true});
   assert.equal(t.saved('/internal/direct').length,1);
   return t;
  },
  async 'Mac permissions recover after a failed check and time out without a reply'(){
   const t=await open({app:'resume',mac:{accessibility:true,files:true,legacyScreen:true},plop:{noStatus:true,stuck:true}});
   await t.tap('계속');await t.see('권한을 확인하지 못했어요');t.P.noStatus=false;
   await t.tap('다시 확인');await t.tap('켜기');await t.see('시스템 설정에서 plop 을 켜 주세요');
   await t.page.evaluate(()=>{const start=Date.now();Date.now=()=>start+32000;dispatchEvent(new Event('focus'))});
   await t.see('개인정보 보호 및 보안 → 화면 기록');
   assert.equal(await t.page.locator('[data-perm] .sp').count(),0);
   await t.tap('계속');await t.see('얼마나 알아서 할까요?');
   return t;
  },
  async 'macOS 27.3 has no quick way to allow control of apps, so it is not asked here'(){
   const t=await open({app:'resume',mac:{control:{name:'시스템 및 앱 보호 기능 오버라이드',quick:false}}});
   await t.see('AI를 연결해 주세요');
   await t.tap('계속');
   await t.see('Mac 권한을 켜 주세요');
   assert.deepEqual(await t.page.locator('[data-perm]').evaluateAll(e=>e.map(x=>x.dataset.perm)),['files','screen']);
   await t.tap('켜기');
   await t.see('권한을 모두 켰어요');
   return t;
  },
  async 'another device can’t change this Mac or show its code'(){
   const t=await open({far:true});
   await t.see('AI를 연결해 주세요');
   await t.tap('계속');
   await t.see('얼마나 알아서 할까요?');
   await t.tap('plop 시작하기');
   await t.left();
   assert.equal(t.saved('/firstrun').length,1);
   return t;
  },
  async 'what could not be saved is said, and stays'(){
   const t=await open({far:true,plop:{full:true}});
   await t.see('AI를 연결해 주세요');
   await t.tap('계속');
   await t.see('얼마나 알아서 할까요?');
   await t.tap('plop 시작하기');
   await t.see('저장하지 못했어요');
   t.P.full=false;
   await t.tap('plop 시작하기');
   await t.left();
   return t;
  },
  async 'looking again changes nothing by itself'(){
   const t=await open({first:{done_at:1,perm:'manual'}});
   await t.see('AI를 연결해 주세요');
   await t.page.click('[data-a=leave]');
   await t.left();
   assert.deepEqual(t.P.asked,[]);
   return t;
  },
  async 'the picture of the level is the one that is picked'(){
   const t=await open({app:'resume',first:{done_at:1}}),said=()=>t.page.locator('.scene').textContent();
   await t.see('AI를 연결해 주세요');
   assert.equal(await t.page.locator('.scene circle[fill]').evaluateAll(all=>new Set(all.map(c=>c.getAttribute('fill'))).size),1,'the one AI that is linked does all of it');
   await t.tap('계속');
   await t.see('Mac 권한을 켜 주세요');
   assert.equal(await t.page.locator('.scene .hand').evaluateAll(all=>all.filter(h=>+getComputedStyle(h).opacity).length),0,'no hand is left behind where nothing moves');
   await t.tap('나중에');
   await t.see('얼마나 알아서 할까요?');
   assert.match(await said(),/메일 또 읽기/);
   await t.page.locator('[aria-checked=true]').focus();
   await t.page.keyboard.press('ArrowDown');
   await t.page.keyboard.press('ArrowDown');
   assert.match(await said(),/AI가 검토/);
   assert.equal(await t.page.evaluate(()=>document.activeElement.dataset.v),'auto');
   return t;
  },
  async 'looking again saves only a new level'(){
   const t=await open({far:true,first:{done_at:1,perm:'manual'}});
   await t.see('AI를 연결해 주세요');
   await t.tap('계속');
   await t.see('얼마나 알아서 할까요?');
   assert.equal(await t.page.getAttribute('[data-v=manual]','aria-checked'),'true');
   await t.page.click('[data-v=super]');
   await t.tap('시작하기');
   await t.left();
   assert.deepEqual(t.P.asked,[['/permissions',{level:'super'}]]);
   return t;
  },
  async 'Chrome is linked in three steps, one black button at a time'(){
   const t=await open({app:'resume',mac:{files:true,accessibility:true,screen:true},web:{have:true}}),go=t.page.locator('.foot .go');
   const acts=()=>t.saved('/internal/direct/chrome').map(b=>b.action),now=()=>t.page.locator('[aria-current=step] b').textContent();
   await t.see('AI를 연결해 주세요');
   assert.equal(await t.page.locator('.mk i').count(),5);
   await t.tap('계속');
   await t.see('권한을 모두 켰어요');
   await t.tap('계속');
   await t.see('Chrome 을 연결해 주세요');
   assert.equal(await t.page.locator('.scene').count(),1,'what it is for, before the steps');
   t.P.refuse=true;
   await t.tap('연결하기');   // the password window was closed
   await t.page.waitForFunction(()=>!document.querySelector('.foot .go').disabled);
   assert.equal(await t.page.locator('.body ol').count(),0);
   await t.tap('연결하기');
   await t.see('개발자 모드 켜기');
   assert.equal(await now(),'개발자 모드 켜기');
   await t.tap('Chrome 열기');
   assert.equal(await now(),'plop 폴더 끌어다 놓기');
   await t.tap('폴더 보기');
   for(let i=0;i<60&&!t.P.web.waiting;i++)await delay(50);
   assert.deepEqual(acts().slice(0,3),['lay','lay','page'],'nothing is let in before the page of Chrome is open');
   assert.deepEqual(acts().slice(3).sort(),['show','start']);
   Object.assign(t.P.web,{on:true,paired:true,waiting:false});
   await t.see('Chrome 을 연결했어요');
   await t.times('front',2);   // Chrome was in front (the first is from leaving the permissions)
   assert.equal(await t.page.locator('.body button').count(),0,'unlinking is not a thing to do in the first setup');
   assert.equal(await go.textContent(),'계속');
   await go.click();
   await t.see('얼마나 알아서 할까요?');
   return t;
  },
  async 'without Chrome, or on a computer that can’t keep the extension, there is no such step'(){
   for(const o of [{web:{have:false}},{noweb:true}]){
    const t=await open({app:'resume',mac:{files:true,accessibility:true,screen:true},...o});
    await t.see('AI를 연결해 주세요');
    assert.equal(await t.page.locator('.mk i').count(),4);
    await t.tap('계속');
    await t.see('권한을 모두 켰어요');
    await t.tap('계속');
    await t.see('얼마나 알아서 할까요?');
    await t.close();
   }
  },
  async 'only Chrome: update, unlink, and link again'(){
   const t=await open({hash:'#chrome',web:{have:true,paired:true,on:true}});
   await t.see('확장 프로그램을 바꿔 주세요');
   await t.tap('업데이트');
   await t.see('Chrome 을 연결했어요');
   await t.tap('해제');
   await t.see('Chrome 연결을 해제할까요?');
   await t.tap('취소');
   assert.deepEqual(t.saved('/internal/direct/chrome'),[{action:'lay'}]);
   await t.tap('해제');
   await t.page.click('[data-a=webdo]');
   await t.see('Chrome 을 연결해 주세요');
   await t.page.waitForTimeout(1800);
   assert.deepEqual(t.saved('/internal/direct/chrome'),[{action:'lay'},{action:'off'}],'nothing is let in until a step is taken again');
   t.P.web.paired=true;
   await t.see('Chrome 이 꺼져 있어요');
   await t.tap('다시 설치');
   await t.see('개발자 모드 켜기');
   await t.tap('나중에');
   await t.left();
   return t;
  },
  async 'from the store, Chrome is linked with one press here'(){
   const t=await open({hash:'#chrome',web:{have:true,laid:true,store:true}}),acts=()=>t.saved('/internal/direct/chrome');
   await t.tap('Chrome 에 추가');
   await t.see('‘동의하고 연결’을 눌러 주세요');
   assert.deepEqual(await t.page.locator('.foot button').allTextContents(),['나중에','다시 열기'],'the next press is in Chrome');
   Object.assign(t.P.web,{on:true,paired:true,waiting:false});
   await t.see('Chrome 을 연결했어요');
   assert.deepEqual(acts(),[{action:'store'}]);
   await t.close();
   const u=await open({hash:'#chrome',web:{have:true,store:true,here:true}});   // the extension is already there
   await u.tap('연결하기');
   await u.see('연결하고 있어요');
   assert.deepEqual(await u.page.locator('.foot button').allTextContents(),['나중에']);
   return u;
  },
  async 'the picture keeps playing while what is under it changes'(){
   const t=await open({hash:'#chrome',web:{have:true,laid:true,paired:true,on:true}});
   await t.see('Chrome 을 연결했어요');
   await t.page.evaluate(()=>{document.querySelector('.scene').dataset.same='1'});
   await t.tap('해제');
   await t.see('Chrome 연결을 해제할까요?');
   await t.page.waitForTimeout(1700);
   assert.equal(await t.page.locator('.scene[data-same]').count(),1);
   await t.tap('취소');
   return t;
  },
  async 'once linked, closing Chrome does not let another extension in'(){
   const t=await open({hash:'#chrome',web:{have:true,laid:true}});
   const starts=()=>t.saved('/internal/direct/chrome').filter(b=>b.action==='start').length;
   await t.tap('Chrome 열기');
   for(let i=0;i<60&&!t.P.web.waiting;i++)await delay(50);
   Object.assign(t.P.web,{on:true,paired:true,waiting:false});
   await t.see('Chrome 을 연결했어요');
   const n=starts();
   t.P.web.on=false;
   await t.see('Chrome 이 꺼져 있어요');
   await t.page.waitForTimeout(4600);
   assert.equal(starts(),n);
   return t;
  },
  async 'only the AIs'(){
   const t=await open({hash:'#ai'});
   await t.see('AI를 연결해 주세요');
   await t.tap('완료');
   await t.left();
   assert.deepEqual(t.P.asked,[]);
   return t;
  },
  async 'removing waits until plop is really gone'(){
   const t=await open({hash:'#remove'});
   await t.see('plop 을 지울까요?');
   assert.equal(await t.page.getAttribute('[role=switch]','aria-checked'),'true');
   await t.page.click('[role=switch]');
   await t.tap('지우기');
   await t.see('지우고 있어요');
   await t.see('plop 을 지웠어요');
   assert.equal(t.P.up,false);
   assert.deepEqual(t.saved('/remove'),[{keep:false}]);
   return t;
  },
  async 'a refused removal is said'(){
   const t=await open({hash:'#remove',plop:{keepsRunning:true}});
   await t.see('plop 을 지울까요?');
   await t.tap('지우기');
   await t.see('plop 을 지우지 못했어요');
   await t.tap('다시 하기');
   await t.see('plop 을 지울까요?');
   return t;
  },
  async 'a new version, in English'(){
   const t=await open({app:'update',locale:'en-US'});
   await t.see('plop 9.9 is here');
   await t.tap('Update');
   await t.times('home',1);   // nothing more to read: plop opens
   await t.see('Opening plop');
   assert.equal(/[가-힣]/.test(await t.page.evaluate(()=>[...document.querySelectorAll('h2,p,button')].map(e=>e.textContent).join())),false);
   return t;
  },
  // The main screen hands over to that page, once, and only while the first setup isn't finished.
  async 'the main screen'(){
   const html=fs.readFileSync(process.env.PLOP_HTML||path.join(web,'index.html'),'utf8');
   for(const [done,noAI,want] of [[false,false,'/welcome/'],[true,false,'/'],[true,true,'/']]){
    const ctx=await browser.newContext({viewport:{width:1280,height:860},locale:'ko-KR',serviceWorkers:'block'}),page=await ctx.newPage();
    page.setDefaultTimeout(12000);
    const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},firstrun:{show:!done,todo:[],...(noAI?{no_ai:true}:{})}};
    await page.addInitScript(require('./stream_fixture.cjs'),state);
    let asked=false;
    await page.route('**/*',r=>{
     const u=new URL(r.request().url()),k=u.pathname;
     if(u.origin!=='http://plop.test')return r.abort();
     if(k==='/')return r.fulfill({contentType:'text/html',body:html});
     if(k==='/welcome/')return r.fulfill({contentType:'text/html',body:'<title>welcome</title>'});
     if(/^\/(sounds\/|fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(web+k))return r.fulfill({path:web+k});
     if(k==='/firstrun'){asked=true;return r.fulfill({json:done?{done_at:1}:{}})}
     return r.fulfill({json:k==='/state'?state:k==='/threads'?{threads:[]}:k==='/projects/cards'?{projects:[]}:{}});
    });
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    if(want==='/')await page.waitForFunction(()=>document.getElementById('ta'));
    else await page.waitForURL('**/welcome/');
    if(noAI){
     await page.click('#noaip [data-na=open]');
     await page.waitForURL('**/welcome/#ai');
    }else{
     await page.waitForTimeout(400);
     assert.equal(new URL(page.url()).pathname,want);
    }
    assert.equal(asked,!done);
    await ctx.close();
   }
  },
 };
 const only=process.argv.slice(2),queue=Object.entries(cases).filter(([name])=>!only.length||only.some(w=>name.includes(w)));
 await Promise.all([0,1,2,3].map(async()=>{
  for(let next;(next=queue.shift());){
   const [name,run]=next;
   try{const t=await run();if(t){assert.deepEqual(t.errors,[]);await t.close();}ran.push(name);}
   catch(e){failed.push(name+': '+String(e.stack||e).split('\n').slice(0,4).join('\n  '));}
  }
 }));
 await browser.close();
 console.log(ran.length+' passed'+(failed.length?', '+failed.length+' failed\n'+failed.join('\n'):''));
 process.exitCode=failed.length?1:0;
})();
