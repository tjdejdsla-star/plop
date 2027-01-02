// 스크롤은 탐색만 한다. 직접 누른 시안과 메모, 다른 주제의 원본, 별도 문서를 함께 확인한다.
const assert=require('node:assert/strict'),path=require('node:path');
const sample=require('./draft_skip_browser_test.cjs'),web=path.resolve(__dirname,'../web'),origin='https://plop.test';
async function check(browser,width){
 const wide=width>900,{data,state,ask,docs,drafts}=sample();
 for(const a of drafts.items){a.thumb=a.file.url+'/thumb';a.desc='화면에서 직접 확인해요';}
 const page=await browser.newPage({viewport:{width,height:844},hasTouch:!wide,serviceWorkers:'block',reducedMotion:'reduce'});
 const errors=[],sent=[];
 page.setDefaultTimeout(8000);
 page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
  const req=r.request(),url=new URL(req.url()),p=decodeURIComponent(url.pathname);
  if(url.origin!==origin)return r.abort();
  if(p==='/')return r.fulfill({path:web+'/index.html'});
  if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
  if(docs[p])return r.fulfill({contentType:'text/plain; charset=utf-8',body:docs[p]});
  if(p.endsWith('/thumb')){
   if(p.endsWith('F/thumb'))return r.fulfill({status:404,body:''});
   return r.fulfill({contentType:'image/svg+xml',body:'<svg xmlns="http://www.w3.org/2000/svg" width="200" height="120"><rect width="200" height="120" fill="white"/><text x="20" y="60">'+docs[p.slice(0,-6)]+'</text></svg>'});
  }
  if(p==='/jobs/103/pick'){
   sent.push(req.postDataJSON());ask(3);
   return r.fulfill({json:{ok:true,pending:true,job:103,say:'다음 주제의 시안을 골라 주세요.'}});
  }
  return r.fulfill({json:data[p]||{ok:true}});
 });
 try {
  await page.goto(origin);
  if(wide){await page.locator('#studio #rail [data-do=main]').click();await page.locator('#studio .leaf[data-id="3"]').click()}
  else await page.waitForFunction(()=>window.plopWide?.openJob(103));
  const group=page.locator('.tc-drafts:visible').last(),rail=group.locator('[role=radiogroup]');
  const selected=rail.locator('[aria-checked=true]'),tiles=rail.getByRole('radio');
  const action=page.locator('.tc-draft-actions:visible .tc-main').last();
  const thumbs=page.locator('.rc:visible .rc-draft-card');
  await rail.waitFor();
  assert.equal(await tiles.count(),3);assert.equal(await selected.count(),0);assert.ok(await action.isDisabled());
  assert.equal(await thumbs.count(),3);
  for(const n of [2,0]){
   const a=drafts.items[3+n],card=thumbs.nth(n);
   await card.scrollIntoViewIfNeeded();
   if(n===2)await card.getByText('원본 열기',{exact:true}).waitFor();
   else await card.locator('img').waitFor();
   if(wide)await card.click();else await card.tap();
   const doc=page.locator('.vw-tx:visible');
   await doc.filter({hasText:docs[a.file.url]}).waitFor();
   assert.equal((await doc.innerText()).trim(),docs[a.file.url]);
   await page.locator('.vw-bar').getByRole('button',{name:'닫기',exact:true}).click();
   await doc.waitFor({state:'hidden'});
   assert.equal(await selected.count(),0);assert.deepEqual(sent,[]);
  }
  const shift=async end=>{await rail.evaluate((n,tail)=>n.scrollTo({left:tail?n.scrollWidth:0,behavior:'instant'}),end);await page.waitForTimeout(330)};
  await shift(true);
  if(!wide)assert.ok(await rail.evaluate(n=>n.scrollLeft>0));
  assert.equal(await selected.count(),0);
  await tiles.nth(1).click();assert.equal(await action.textContent(),'2번으로 하기');
  await tiles.nth(1).click();
  assert.equal(await selected.count(),0);
  assert.ok(await action.isDisabled());
  assert.equal(await action.textContent(),'시안을 골라 주세요');
  assert.ok(await page.locator('.tc-draft-extras:visible [data-tc=note]').last().isDisabled());
  await tiles.nth(1).click();assert.equal(await action.textContent(),'2번으로 하기');
  await shift(false);assert.equal(await action.textContent(),'2번으로 하기');
  await tiles.first().focus();await page.keyboard.press('ArrowRight');await page.keyboard.press('ArrowRight');
  assert.equal(await action.textContent(),'2번으로 하기');
  await page.keyboard.press('Enter');assert.equal(await action.textContent(),'3번으로 하기');
  await page.keyboard.press('Enter');
  assert.equal(await selected.count(),0);assert.ok(await action.isDisabled());
  await page.keyboard.press('Enter');assert.equal(await action.textContent(),'3번으로 하기');
  await page.locator('.tc-draft-extras:visible [data-tc=note]').last().click();
  const field=page.locator('textarea[data-draft=note]:visible').last();
  await field.fill('고른 것만');await shift(false);assert.equal(await field.inputValue(),'고른 것만');
  assert.deepEqual(sent,[]);
  await tiles.nth(2).click();
  await field.waitFor({state:'hidden'});
  assert.equal(await selected.count(),0);assert.ok(await action.isDisabled());
  await tiles.nth(2).click();
  assert.equal(await page.locator('.tc-draft-extras:visible [data-tc=note]').last().innerText(),'이어서 쓰기');
  await tiles.first().click();assert.equal(await action.textContent(),'1번으로 하기');
  const [posted]=await Promise.all([page.waitForResponse(r=>r.url()===origin+'/jobs/103/pick'),action.click()]);
  assert.ok(posted.ok());
  assert.deepEqual(sent,[{key:'A'}]);
  await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state);
  await rail.getByText('날짜순',{exact:false}).first().waitFor();
  assert.equal(await selected.count(),0);
  assert.ok(await action.isDisabled());
  assert.equal(await thumbs.count(),3);
  assert.ok((await thumbs.first().innerText()).includes('가운데'));
  assert.ok(await page.evaluate(()=>document.body.scrollWidth<=window.innerWidth+1));
  assert.deepEqual(errors,[]);
  console.log(width,'직접 선택, 넘기기, 메모 보존, 다음 주제 확인');
 }catch(e){if(process.env.SHOTS)await page.screenshot({path:path.join(process.env.SHOTS,'failed-'+width+'.png')});throw e}
 finally{await page.close()}
}
(async()=>{
 const {chromium}=require(process.env.PW||'playwright'),browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{await Promise.all([390,1440].map(width=>check(browser,width)))}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
