const fs=require('node:fs'), assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const body=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=process.env.SHOTS||fs.mkdtempSync(require('node:os').tmpdir()+'/plop-calendar-');
const wk=process.env.WK, old=!!process.env.OLD;
const add=(day,n)=>new Date(Date.parse(day+'T12:00:00Z')+n*86400000).toISOString().slice(0,10);
const today=new Date(Date.now()+9*3600000).toISOString().slice(0,10);
const gradeFor=day=>day===today?'1팀':day===add(today,1)?'1·3팀':'전 팀';
const row=(day,kind='일정')=>({day,agents:[{agent:'calendar',label:'달력',
  line:[{title:kind+' '+day,time:'09:00',end:'09:45'},{title:'모둠 활동 계획과 참고 자료 점검',time:'10:00',end:'10:45'}],
  events:[{title:'학급 회의',grades:gradeFor(day),time:'16:00',end:'17:00'}],due:[{title:'안내문 준비',day}]}]});
const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:null,agents:[],inbox:{count:0,new:0,pending:[]}};
(async()=>{
 const browser=wk?await webkit.launch({executablePath:wk,headless:true}):await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
 for(const scenario of (process.env.SCENARIO||'full,partial,legacy,offline,late,focus').split(','))
 for(const width of (process.env.WIDTHS||'390,1440').split(',').map(Number)){
  const page=await browser.newPage({timezoneId:'Asia/Seoul',colorScheme:width===768?'dark':'light',viewport:{width,height:width===320?640:860}});
  page.setDefaultTimeout(5600);
  const errors=[], calls=[];
  let ok=false;
  const wait=ms=>page.waitForTimeout(ms);
  const shot=kind=>page.screenshot({path:out+'/'+scenario+'-'+kind+'-'+width+'.png'});
  const $=s=>page.locator('#wd '+s+':visible').first();
  page.on('pageerror',e=>errors.push(e.message.slice(0,130)));
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.route('**/*',async r=>{
    const u=new URL(r.request().url()); if(u.origin!=='http://plop.test') return r.abort();
    const k=u.pathname;
    if(k==='/')return r.fulfill({contentType:'text/html',body});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
    if(k==='/days'||k==='/today'){
      calls.push(k+u.search); const count=calls.length;
      if(count>8)return r.fulfill({status:503,json:{}});
      if(scenario==='offline'&&!ok)return r.fulfill({status:503,json:{}});
      if(k==='/today')return r.fulfill({json:row(u.searchParams.get('day'),'단일')});
      if(scenario==='legacy')return r.fulfill({status:404,json:{}});
      const start=u.searchParams.get('from');
      if(scenario==='late'&&count===1)await wait(1550);
      const days=Array.from({length:scenario==='partial'?1:35},(_,i)=>row(add(start,i),scenario==='late'&&count===1?'이전':'일정'));
      return r.fulfill({json:{days,filling:false}}).catch(()=>{});
    }
    const data={'/state':state,'/workbench':{version:1,items:[]},'/projects/cards':{projects:[]},'/threads':{threads:[]},'/inbox':{me:[],new:[],count:0}};
    return r.fulfill({json:data[k]||{ok:true}});
  });
  try{
   await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
   await $(width<=900?'.wtabs [data-v=today]':'[data-act=page][data-v=today]').waitFor(); await wait(540);
   if(!old)assert.equal(calls.length,0,'calendar fetched before opening');
   await $((width<=900?'.wtabs ':'')+'[data-act=page][data-v=today]').click();
   const agenda=$('.today .sched');
   await agenda.waitFor();
   if(scenario==='late'){
     await wait(110);
     await $('.today .wk [data-v="6"]').click();
     await $('.today [data-act=wkgo][data-v="1"]').click();
     await wait(1700);
   }
   await wait(670);
   console.log(scenario,width,'requests',calls.length,'agenda',(await agenda.innerText()).replace(/\n/g,' ').slice(0,62));
   await shot('first');
   if(old)continue;
   if(scenario==='offline'){
     assert((await agenda.innerText()).includes('받지 못'));
     ok=true; await $('[data-act=calRetry]').click(); await wait(390);
   }
   const target=scenario==='late'?add(today,7-(new Date(today).getUTCDay()+6)%7):today;
   const one=['legacy','partial'].includes(scenario);
   assert((await agenda.innerText()).includes((one?'단일 ':'일정 ')+target));
   const checkGrade=async day=>assert.deepEqual(await agenda.locator('.grade').allTextContents(),[gradeFor(day)]);
   await checkGrade(target);
   assert((await agenda.innerText()).includes('09:45'));
   assert.equal(calls.length,scenario==='offline'?3:scenario==='late'||one?2:1);
   const active=page.locator('#wd .today .wk button[aria-pressed=true]:visible');
   assert.equal(await active.count(),1);
   const header=await $('.today-h').evaluate(e=>[e.scrollWidth,e.clientWidth]);
   assert(header[0]<=header[1]+1,JSON.stringify(header));
   if(width<=900){
     const toggle=await $('.drshow').boundingBox();
     const title=await $('.today-h .dayb').boundingBox();
     assert(toggle.y+toggle.height<=title.y+1,'date overlaps drawer');
   }
   if(scenario==='focus'){
     const sel='.today .wk button[aria-pressed=true]';
     const focused=()=>$(sel).evaluate(e=>e===e.getRootNode().activeElement);
     const chosen=()=>$(sel).getAttribute('aria-label');
     await $(sel).focus();
     const oldDate=await chosen();
     await page.keyboard.press('ArrowRight');
     await wait(75);
     assert.notEqual(await chosen(),oldDate);
     assert(await focused(),'ArrowRight lost the keyboard focus');
     const trace=()=>$('.today').evaluate(e=>e.getAnimations({subtree:true}).map(a=>a.animationName).filter(n=>n&&n.startsWith('calendar-')));
     assert((await trace()).length,'no calendar transition');
     await page.keyboard.press('ArrowLeft');
     await wait(325);
     assert.equal(await chosen(),oldDate);
     assert(await focused(),'ArrowLeft lost the keyboard focus');
     await page.emulateMedia({reducedMotion:'reduce'});
     await page.keyboard.press('ArrowLeft');
     await wait(55);
     assert.equal((await trace()).length,0);
     await page.keyboard.press('t');
     await wait(240);
     assert(await focused(),'T lost the keyboard focus');
     const nextDay=$('.today [data-act=wkgo][data-v="1"]');
     await nextDay.focus();
     await page.keyboard.press('Enter');
     await wait(480);
     assert(await nextDay.evaluate(e=>e===e.getRootNode().activeElement),'day navigation lost focus after data refresh');
     assert((await agenda.innerText()).includes(add(today,1)));
     await page.keyboard.press('t');
     await wait(300);
     assert((await agenda.innerText()).includes(today));
     assert.equal(await active.count(),1);
     console.log('OK focus, motion, reduced motion and keyboard day navigation');
   }
   if(scenario==='full'){
     const step=async (delta,n)=>{
       await $('.today [data-act=wkgo][data-v="'+delta+'"]').click();
       assert.equal(await $('.today').getAttribute('data-day'),add(today,n));
       assert((await agenda.innerText()).includes(add(today,n)));
       await checkGrade(add(today,n));
       assert.equal(await active.count(),1);
     };
     await step(1,1); await step(1,2); await step(-1,1);
     await step(-1,0); await step(-1,-1); await step(1,0);
   }
   if(scenario==='full'||one){
     await page.keyboard.press('ArrowRight');await wait(480);
     assert((await agenda.innerText()).includes(add(today,1)));
     await shot('next');
     await checkGrade(add(today,1));
     if(one){
       await $('.today [aria-label="이전 날"]').click();
       assert.equal(await $('.today').getAttribute('data-day'),today);
       await checkGrade(today);
       await $('.today [aria-label="다음 날"]').click();
       assert.equal(await $('.today').getAttribute('data-day'),add(today,1));
       await checkGrade(add(today,1));
     }
     await page.keyboard.press('t');await wait(390);
     assert((await agenda.innerText()).includes(today));
   }
   assert.deepEqual(errors,[]);
   console.log('OK',scenario,width,calls.length);
  }catch(e){
   console.log('FAIL',scenario,width,e.message.slice(0,322),errors.slice(0,2),calls.slice(0,5));
   await shot('failure');throw e;
  }finally{await page.close()}
 }
 } finally{await browser.close()}
})().catch(()=>{process.exitCode=1});
