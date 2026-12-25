// 답하기와 결과 보기의 어긋난 자리: 결과에서 바로 이어 말하기, 결과 글의 표와 코드, 고르기에 다르게 쓰기. 지어낸 자료만 쓰고 plop 을 켜지 않는다.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(process.env.PLOP_WEB||__dirname+'/../web'),origin='http://plop.test',ts=Date.now()/1000;
const threads=[{id:1,job:101,project:'여행',title:'숙소 고르기',phase:'me',sub:'골라 주세요',pinned:false,updated:ts,
  need:{kind:'ask',form:'choose',ref:'ask:42',job:101,step:'고르기',text:'어느 숙소로 할까요?',
   acts:[{id:'o0',label:'바닷가',sub:'걸어서 3분',rec:true,call:{path:'/ask/42',body:{pick:0}}},{id:'o1',label:'시내',sub:'역 바로 앞',call:{path:'/ask/42',body:{pick:1}}}],
   write:{path:'/ask/42',body:{},key:'text',hint:'다르게 쓰기'}}},
 {id:2,job:102,project:'여행',title:'경비 정리',phase:'done',sub:'끝남',pinned:false,updated:ts-60,end:{job:102}}];
const jobs={101:{id:101,status:'running',title:'숙소 고르기'},
 102:{id:102,status:'done',title:'경비 정리',result_text:'표로 적었어요.',report:{head:'경비를 정리했어요.',said:'항목 금액 숙소 80000 합계 = 숙소 + 교통',
  said_blocks:[{t:'table',head:true,rows:[['항목','금액'],['숙소','80000']]},{t:'code',text:'합계 = 숙소 + 교통\n남음 = 예산 - 합계'}]}}};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 const page=await browser.newPage({viewport:{width:1440,height:900},serviceWorkers:'block',reducedMotion:'reduce',colorScheme:process.env.THEME||'light',deviceScaleFactor:2}),errors=[],writes=[];
 const shot=async n=>process.env.SHOTS&&page.screenshot({path:process.env.SHOTS+'/'+n+'.png'});
 page.setDefaultTimeout(6000);page.on('pageerror',e=>errors.push(e.stack||String(e)));
 await page.addInitScript(()=>{window.PLOP_API='';window.EventSource=class extends EventTarget{constructor(){super();queueMicrotask(()=>this.onopen?.({}))}close(){}}});
 await page.route('**/*',r=>{
  const q=r.request(),u=new URL(q.url()),p=decodeURIComponent(u.pathname);
  if(u.origin!==origin)return r.abort();
  if(p==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
  if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
  if(q.method()==='POST')writes.push([p,q.postData()?q.postDataJSON():null]);
  const id=+p.split('/').pop();
  return r.fulfill({json:p==='/desktop'?{version:1,workfolders:1,permission:{level:'basic',level_threads:{}},items:threads,assignmentLimit:12,projects:[{name:'여행'}]}:
   p==='/projects/cards'?{projects:[{name:'여행',state:'on',threads}]}:p==='/threads'?{threads}:p==='/inbox'?{me:[threads[0]],new:[],count:1}:
   p==='/health'?{ok:true,features:{lineopt:1,workfolders:1}}:p==='/workbench'?{version:1,items:threads}:
   p==='/state'?{jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[]}:p==='/capture'?{parts:[{id:103,raw:'x'}]}:p==='/workfolders'?{state:'none',items:[]}:
   /^\/threads\/\d+$/.test(p)?{...threads[id-1],items:[]}:/^\/jobs\/\d+$/.test(p)?{job:jobs[id]}:{ok:true}});
 });
 try{
  await page.goto(origin,{waitUntil:'domcontentloaded'});
  const l=s=>page.locator('#studio '+s);
  /* 1. 다르게 쓴 답은 그 물음으로만 간다: 물은 일이 아직 돌고 있어도 새 일이 생기지 않는다 */
  await l('#home-drop').waitFor();
  const card=l('.tc[data-ref="ask:42"]').first();
  await card.waitFor();await shot('before');
  await card.locator('[data-tc="write-there"]').click();
  await card.locator('input').fill('둘 다 말고 산속으로');await shot('writing');
  await card.locator('input').press('Enter');
  await page.waitForTimeout(500);
  assert.deepEqual(writes.filter(([p])=>p==='/capture'||p.startsWith('/ask/')),[['/ask/42',{text:'둘 다 말고 산속으로'}]]);
  console.log('PASS 다르게 쓰기는 물음에 바로 답한다');
  /* 2. 결과 글의 표와 코드는 표와 코드로 */
  await l('[data-do=main]').first().click();
  const leaf=l('.leaf[data-id="2"]');
  if(!await leaf.isVisible())await l('[data-do=fold]').first().click();
  await leaf.click();
  if(!await l('#report').isVisible().catch(()=>false))await l('[data-do=inspector]').first().click();
  await l('#report table, #report .md-tbl, #report [class*=tb]').first().waitFor();
  const text=await l('#report').innerText();
  assert.match(text,/경비를 정리했어요/);assert.match(text,/합계 = 숙소 \+ 교통\n+남음/);assert.doesNotMatch(text,/항목 금액 숙소/);
  console.log('PASS 결과 글의 표와 코드');
  /* 3. 대화를 연 적 없는 결과에서 바로 이어 말하기 */
  writes.length=0;
  await l('[data-do=details]:visible').first().click();
  await l('[data-do=full-result]').click();
  const box=page.locator('[data-in="th:2"]:visible').last();
  await box.fill('교통비도 넣어 줘');await box.press('Enter');await page.waitForTimeout(900);
  const sent=writes.filter(([p])=>p==='/capture');
  assert.equal(sent.length,1);assert.equal(sent[0][1].thread,2);
  console.log('PASS 결과에서 바로 이어 말하기');
  assert.deepEqual(errors,[]);
 }catch(e){ console.log('FAIL',e.stack,errors,JSON.stringify(writes));await page.screenshot({path:'/tmp/av-fail.png'});process.exitCode=1 }
 await browser.close();
})();
