// 스레드가 없는 일도 홈에서 첨부 문서를 따로 열고 다음 주제까지 선택할 수 있어야 한다.
const assert=require('node:assert/strict'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const sample=require('./draft_skip_browser_test.cjs');
const web=path.resolve(__dirname,'../web'),origin='https://plop.test';

async function check(browser,width){
 const page=await browser.newPage({viewport:{width,height:844},hasTouch:width<900,reducedMotion:'reduce'});
 const {state,drafts,file,docs}=sample(), items=drafts.items;
 delete state.inbox;
 const title='공연 안내 화면',base={id:103,title,path:file.name};
 const show=[0,1].map(i=>({kind:'doc',url:'/done/103/show/'+i+'/doc',name:'안내문.txt'}));
 const main={kind:'doc',url:'/done/103/doc',name:file.name};
 const first={state:'open',items:items.slice(0,3),all_items:items,main_is_draft:false};
 let job={...base,show},fail=true,stale=false,waitForPick;
 const errors=[],picks=[],opened=[],requested=[];
 state.done=[job];
 page.setDefaultTimeout(5000);
 page.on('pageerror',e=>errors.push(e.message));
 // 별도 출처인 자료 창에서는 navigator.serviceWorker 접근 자체가 금지된다.
 // 시험용 페이지에서만 등록 기능을 끄고 아래에서 네트워크 요청을 전부 가로챈다.
 await page.addInitScript(()=>{ if(window===window.top)Object.defineProperty(navigator,'serviceWorker',{value:undefined}) });
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',async r=>{
  const req=r.request(),u=new URL(req.url()),p=u.pathname;
  if(u.origin!==origin)return r.abort();
  if(p==='/')return r.fulfill({path:web+'/index.html'});
  if(p==='/i18n/en.json')return r.fulfill({path:web+'/../locales/en.json'});
  if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
  if(p==='/state')return r.fulfill({json:state});
  if(p==='/jobs/103')return r.fulfill({json:{job}});
  if(docs[p])return r.fulfill({contentType:'text/plain; charset=utf-8',body:docs[p]});
  if(p.endsWith('/doc')){
   requested.push(p);
   const text=p===main.url?'대표 문서 본문':p===show[0].url?'오전 안내':'오후 안내';
   if(u.searchParams.has('html')){
    opened.push(p);
    return r.fulfill({contentType:'text/html; charset=utf-8',body:'<p>'+text+'</p>'});
   }
   return r.fulfill({json:{title:'안내문',blocks:[{t:'p',text}]}});
  }
  if(p==='/jobs/103/pick'){
   const body=req.postDataJSON();
   picks.push(body);
   if(fail){fail=false;return r.fulfill({json:{ok:false}})}
   if(waitForPick)await waitForPick;
   if(body.key==='B'){
    if(!stale)state.done=[{...job,drafts:{...first,choices:['B'],items:items.slice(3)}}];
    return r.fulfill({json:{ok:true,pending:true}});
   }
  }
  return r.fulfill({json:{ok:true}});
 });
 const find=s=>page.locator(s),click=async s=>width<900?find(s).tap():find(s).click();
 const open=async (d,full=d)=>{
  job=full;state.done=[d];
  await page.evaluate(s=>{window.__plop.apply(s);window.__plop.sheetDone(0)},state);
  await find('html.wd-task #sheet.on').waitFor();
 };
 const close=async()=>{await click('#sheet .sh-x');await find('#sheet.on').waitFor({state:'hidden'})};
 const closeView=async()=>{await click('.vw.on .vw-x');await find('.vw.on').waitFor({state:'hidden'})};
 const labels=()=>find('#shB .md-doc .md-name').allTextContents();
 const tabs=()=>find('#shB .dr-seg button').allTextContents();
 const checkLast=async()=>assert.ok(await find('#shB').evaluate(b=>{
  b.scrollTop=b.scrollHeight;
  return b.scrollWidth<=b.clientWidth+1&&b.lastElementChild.getBoundingClientRect().bottom<=document.querySelector('#shF').getBoundingClientRect().top+1;
 }));
 try{
  await page.goto(origin);
  await page.waitForFunction(()=>!!window.__plop);
  await open({...base,show:[show[0],...show]});
  await find('.md-excerpt').filter({hasText:'오후 안내'}).waitFor();
  assert.deepEqual(await labels(),['안내문.txt (1)','안내문.txt (2)']);
  assert.equal(requested.includes(main.url),false);
  for(let i=0;i<2;i++){
   await click('#shB .md-doc:nth-child('+(i+1)+')');
   const frame=find('.vw.on iframe[title="안내문.txt ('+(i+1)+')"]');
   await frame.waitFor();
   await frame.contentFrame().getByText(i?'오후 안내':'오전 안내').waitFor();
   assert.ok(await frame.evaluate(f=>{
    const r=f.getBoundingClientRect();
    return document.elementFromPoint(r.x+12,r.y+12)===f;
   }));
   // 오래 본 뒤 공유용 읽기까지 일어나도 한 번만 내려받아야 한다.
   if(i===0&&width<900)await page.waitForTimeout(880);
   await closeView();
  }
  assert.deepEqual(opened,show.map(m=>m.url));
  await close();
  // 상세 목록에만 있던 첨부도 대표 문서와 다른 주소면 남긴다.
  const part={...base,file,show:[main,show[0]]};
  await open(part,{...part,show:[main,...show]});
  await find('#shB .inline-report').filter({hasText:'대표 문서 본문'}).waitFor();
  await find('#shB .md-doc').nth(1).waitFor();
  assert.equal((await labels()).length,2);
  assert.equal(requested.filter(p=>p===main.url).length,1);
  await close();
  const choice={...base,file,show,drafts:first};
  await open(choice);
  assert.deepEqual(await tabs(),['A안','B안','C안']);
  assert.match(await find('#shK').innerText(),/잠금 화면/);
  const submit=find('#shF .inv'), grip=find('#shB .dr-grip');
  const swipe=async()=>{
   await grip.scrollIntoViewIfNeeded();
   const box=await grip.boundingBox();
   const y=box.y+Math.min(78,box.height*0.45);
   await page.mouse.move(box.x+box.width*.77,y);
   await page.mouse.down();
   await page.mouse.move(box.x+box.width*.24,y,{steps:8});
   await page.mouse.up();
  };
  assert.ok(await submit.isDisabled());
  await swipe();
  assert.equal(await grip.getAttribute('aria-label'),'B안 고르기');
  assert.equal(await grip.getAttribute('aria-pressed'),'false');
  assert.ok(await submit.isDisabled());
  assert.deepEqual(picks,[]);
  await click('#shB .dr-report');
  await find('.vw-tx:visible').filter({hasText:docs[file.url]}).waitFor();
  await closeView();
  await checkLast();
  await click('#shB .dr-grip');
  assert.equal(await grip.getAttribute('aria-pressed'),'true');
  assert.equal(await submit.innerText(),'B안 선택');
  await find('#shF textarea').fill('글자 크게');
  await swipe();
  assert.equal(await grip.getAttribute('aria-label'),'C안 고르기');
  assert.equal(await grip.getAttribute('aria-pressed'),'false');
  assert.equal(await submit.innerText(),'B안 선택');
  await click('#shB .dr-grip');
  assert.equal(await submit.innerText(),'C안 선택');
  assert.equal(await find('#shF textarea').inputValue(),'');
  await find('#shF textarea').fill('하단 여백');
  await click('#shB .dr-seg button:nth-child(2)');
  assert.equal(await find('#shF textarea').inputValue(),'글자 크게');
  assert.deepEqual(picks,[]);
  await click('#shF .inv');
  await find('#shF .inv:enabled').waitFor();
  assert.equal(await find('#shF textarea').inputValue(),'글자 크게');
  await click('#shF .inv');
  await find('#shK').filter({hasText:'모아보기'}).waitFor();
  assert.deepEqual(await tabs(),['D안','E안','F안']);
  assert.ok(await submit.isDisabled());
  assert.equal(await find('#shF textarea').inputValue(),'');
  await click('#shB .dr-seg button:nth-child(3)');
  await click('#shF .inv');
  await find('#sheet.on').waitFor({state:'hidden'});
  assert.deepEqual(picks,[{key:'B',note:'글자 크게'},{key:'B',note:'글자 크게'},{key:'F'}]);
  // 목록 갱신이 늦어도 크게 본 안을 고르면 다음 주제로 이어진다.
  stale=true;
  await open({...choice,drafts:{...first,main_is_draft:true}});
  assert.equal(await find('#shB .dr-report').count(),0);
  await click('#shB .dr-seg button:nth-child(2)');
  await click('#shB .dr-big');
  await click('.vw.on .dr-pk');
  assert.equal(picks.length,3);
  assert.equal(await submit.innerText(),'B안 선택');
  await click('#shF .inv');
  await find('#shK').filter({hasText:'모아보기'}).waitFor();
  assert.equal(await find('.vw.on').count(),0);
  await close();
  await open({...choice,drafts:{state:'closed',live:false,items}});
  await click('#shB .dr-see');
  assert.equal(await find('.vw.on .dr-seg button').count(),6);
  assert.equal(await find('.vw.on .dr-pk').count(),0);
  await click('.vw.on .dr-seg button:last-child');
  await find('.vw-tx:visible').filter({hasText:docs[items[5].file.url]}).waitFor();
  await closeView();await close();
  // 응답 전에 다른 일을 열었으면 새로 연 창을 덮지 않는다.
  await open(choice);
  let resolvePick;
  waitForPick=new Promise(resolve=>resolvePick=resolve);
  const sent=page.waitForRequest(r=>r.url().endsWith('/pick'));
  await grip.press('ArrowLeft');
  assert.ok(await submit.isDisabled());
  await grip.press('Enter');
  assert.ok(await submit.isEnabled());
  await click('#shF .inv');await sent;
  await close();
  await open({...base,show});
  const finished=page.waitForResponse(r=>r.url().endsWith('/pick'));
  resolvePick();await (await finished).finished();
  await find('.md-excerpt').filter({hasText:'오후 안내'}).waitFor();
  assert.equal(await find('#shB .md-doc').count(),2);
  await close();
  if(width!==390){
   const name='Comparison-with-a-very-long-name-'.repeat(3)+'.txt';
   await page.goto(origin+'/?lang=en');
   await page.waitForFunction(()=>!!window.__plop);
   await page.evaluate(()=>window.plopI18n.ready);
   await open({...choice,file:{...file,name},show:show.map(m=>({...m,name}))});
   await find('#shF .inv').filter({hasText:'Pick a draft'}).waitFor();
   assert.ok(await submit.isDisabled());
   await find('#shB .dr-seg button:first-child').press('Enter');
   await find('#shF .inv').filter({hasText:'Choose A'}).waitFor();
   await find('#shB .dr-report').press('Enter');
   await find('.vw-tx:visible').filter({hasText:docs[file.url]}).waitFor();
   await closeView();
   await find('#shB .dr-seg button:nth-child(2)').press('Space');
   await find('#shF .inv').filter({hasText:'Choose B'}).waitFor();
   await checkLast();
   assert.deepEqual(await labels(),[name+' (1)',name+' (2)']);
   assert.ok(await find('#shB .md-name').evaluateAll(nodes=>nodes.every(n=>n.scrollHeight<=n.clientHeight+1)));
   await close();
   await open(base);
   assert.equal(await find('#shB .md-doc,#shB .inline-report').count(),0);
  }
  assert.deepEqual(errors,[]);
  console.log(width,'첨부 문서 각각 열기, 뒤늦은 첨부, 두 주제 선택, 실패 및 늦은 응답 확인');
 }catch(error){
  console.error(width,{opened,errors},await page.evaluate(()=>[document.documentElement.className,document.querySelector('.vw.on .vw-t')?.textContent]));
  throw error;
 }finally{await page.close()}
}
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{for(const width of (process.env.WIDTH?[+process.env.WIDTH]:[320,390,1440]))await check(browser,width)}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
