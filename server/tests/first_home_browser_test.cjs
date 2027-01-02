// What someone sees on the main screen right after setup: a short tour, once, and Mac permissions that tell the truth.
// Real production HTML, no plop process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost';

const cases={
 async 'the tour starts by itself, once'(open){
  const t=await open({firstrun:{show:false,todo:[{id:'send',done:false}]}}),{page}=t;
  await page.locator('.spot-tip').getByText('시킬 일을 적어요').waitFor();
  assert.equal(await page.evaluate(()=>localStorage.getItem('plopView')),'simple');
  await page.locator('.spot-tip [data-k=give]').click();
  await page.locator('.spot-tip').getByText('보내요').waitFor();
  assert.equal(await page.locator('#studio #entry').inputValue(),'이번 주 소식 찾아서 정리해 줘');
  assert.deepEqual(t.sent.map(s=>s[0]).filter(k=>k!=='/workfolders'),[],'trying the example sends nothing by itself');   // it only looks up which folder that work would use
  await page.reload();await t.ready();await page.waitForTimeout(1600);
  assert.equal(await page.locator('.plop-spot').count(),0);
 },
 async 'the tour lets go once the line is sent, so the answer shows'(open){
  const {page}=await open({firstrun:{show:false,todo:[{id:'send',done:false}]}});
  await page.locator('.spot-tip').getByText('시킬 일을 적어요').waitFor();
  await page.locator('#studio #entry').fill('세탁소 몇 시까지 해?');
  await page.locator('.spot-tip').getByText('보내요').waitFor();
  await page.locator('#studio #composer .send').click();
  await page.locator('.plop-spot').waitFor({state:'detached'});
  await page.locator('#studio #home-say').getByText('밤 9시까지 해요').waitFor();
 },
 async 'no tour for someone who already uses plop, or without an AI'(open){
  for(const o of [{firstrun:{show:false,todo:[{id:'send',done:true}]}},{firstrun:{show:false,no_ai:true,todo:[{id:'send',done:false}]}}]){
   const {page}=await open(o);await page.waitForTimeout(1600);
   assert.equal(await page.locator('.plop-spot').count(),0);
  }
 },
 async 'turning on Mac permissions'(open){
  const mac={files:null,accessibility:false,screen:false,control:{name:'손쉬운 사용',quick:true},automation:[{id:'finder',name:'Finder',ok:null}]};
  const t=await open({mac}),{page}=t,row=await t.permissions();
  assert.deepEqual(await row.allInnerTexts().then(a=>a.map(x=>x.split('\n').map(s=>s.trim()).filter(Boolean))),
   [['파일 및 폴더','데스크탑, 문서, 다운로드를 읽어요','켜기'],['손쉬운 사용','앱을 대신 누르고 글자를 넣어요','켜기'],['화면 기록','화면을 보고 확인해요','켜기'],['자동화','Finder·메모·캘린더를 다뤄요','쓸 때 물어요']]);
  assert.equal(await page.locator('#wdS [data-s3=macopen].dk').count(),1,'one dark button: the next thing to do');
  for(const [i,pane] of [[0,'files'],[1,'accessibility'],[2,'screen']]){
   await row.nth(i).getByRole('button',{name:'켜기'}).click();
   await page.locator('.spot-tip').getByText('켜졌어요').waitFor();
   assert.match(await row.nth(i).innerText(),/켜짐/);
   assert.deepEqual(t.sent.at(-1),['/internal/direct','direct',{action:'settings',pane}]);
   await page.locator('.plop-spot').waitFor({state:'detached'});
  }
 },
 async 'macOS 27.3 calls it something else and has no one-click way'(open){
  const mac={files:true,accessibility:false,screen:true,control:{name:'시스템 및 앱 보호 기능 오버라이드',quick:false},automation:[{id:'finder',name:'Finder',ok:true},{id:'mail',name:'Mail',ok:null}]};
  const row=await (await open({mac})).permissions();
  assert.deepEqual((await row.nth(1).innerText()).split('\n').map(s=>s.trim()).filter(Boolean),['시스템 및 앱 보호 기능 오버라이드','시스템 설정에서 + 를 눌러 plop 을 추가하고, 조작할 앱을 선택해요','열기']);
  assert.match(await row.nth(3).innerText(),/켜짐/);
 }
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 const only=process.argv.slice(2).join(' ');let bad=0;
 async function run(name,test){
  const pages=[],errors=[];
  async function open(o){
   const context=await browser.newContext({viewport:{width:1280,height:800},serviceWorkers:'block',locale:'ko-KR',reducedMotion:'reduce'}),page=await context.newPage(),sent=[];
   pages.push(context);page.setDefaultTimeout(20000);
   page.on('pageerror',e=>errors.push(e.stack||String(e)));
   const mac=o.mac&&{...o.mac};
   const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines:[{name:'claude',ok:true}],firstrun:o.firstrun||{show:false,todo:[]}};
   await page.addInitScript(require('./stream_fixture.cjs'),state);
   await page.route('**/*',r=>{
    const q=r.request(),u=new URL(q.url()),k=u.pathname;
    if(u.origin!==origin)return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
    if(q.method()==='POST'&&k!=='/desktop/seen'){
     const body=q.postDataJSON();sent.push([k,q.headers()['x-plop-settings'],body]);
     if(k==='/internal/direct'&&mac)setTimeout(()=>{mac[body.pane]=true},400);   // turned on in System Settings a moment later
    }
    if(k==='/capture'){   // a question: answered in the drop, no thread of its own
     state.talk.push({id:1,role:'me',text:q.postDataJSON().text,ts:Date.now()/1000},{id:2,role:'plop',text:'밤 9시까지 해요',ts:Date.now()/1000});
     setTimeout(()=>page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state),300);
    }
    if(k==='/internal/direct/access')return mac?r.fulfill({json:mac}):r.fulfill({status:403,json:{}});
    if(k==='/desktop')return r.fulfill({json:{version:1,workfolders:1,permission:{level:'basic',level_threads:{}},items:[],assignmentLimit:12,projects:[]}});
    return r.fulfill({json:k==='/state'?state:{ok:true}});
   });
   const ready=()=>page.locator('#studio #home-drop').waitFor();
   await page.goto(origin+'/');await ready();
   return {page,sent,ready,async permissions(){
    await page.locator('#studio [data-do=preferences]').click();
    await page.locator('.settings-rail [data-v=mac]').click();
    const box=page.locator('#wdS .s3x').filter({hasText:'화면 기록'});await box.waitFor();
    return box.locator('.s3r');
   }};
  }
  try{await test(open);assert.deepEqual(errors,[]);console.log('ok  ',name)}
  catch(e){bad++;console.log('FAIL',name,'\n',e.stack||e,errors.join('\n'));if(process.env.SHOTS)for(const [i,c] of pages.entries())await c.pages()[0]?.screenshot({path:`${process.env.SHOTS}/first-home-${i}.png`})}
  for(const c of pages)await c.close();
 }
 for(const c of Object.entries(cases).filter(([n])=>n.includes(only)))await run(...c);   // one at a time: every page draws the drop
 await browser.close();process.exitCode=bad?1:0;
})();
