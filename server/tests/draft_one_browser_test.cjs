// 하나뿐인 시안은 그림과 단추 하나로 묻는다. 고른 뒤에도 스레드에는 고른 기록과 앞 시안이 그대로 있어야 한다.
const assert=require('node:assert/strict'),path=require('node:path');
const sample=require('./draft_skip_browser_test.cjs'),web=path.resolve(__dirname,'../web'),origin='https://plop.test';
async function check(browser,width){
 const wide=width>900,{data,state,ask,docs,drafts}=sample();
 for(const a of drafts.items)a.thumb=a.file.url+'/thumb';
 const {need}=data['/threads/3'],one=need.picks[0];
 Object.assign(need,{grouped:false,text:'이 시안이 마음에 들면 골라 주세요',line:one.label,picks:[one],show:[one.pic],
  acts:[{id:one.id,label:'이걸로 하기',call:one.call}]});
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
  if(p.endsWith('/thumb'))return r.fulfill({contentType:'image/svg+xml',body:'<svg xmlns="http://www.w3.org/2000/svg" width="200" height="120"><rect width="200" height="120" fill="white"/></svg>'});
  if(p===one.call.path){
   sent.push(req.postDataJSON());ask(null);
   data['/threads/3'].items.push({kind:'answer',t:'시안 고르기 · '+one.label,q:'시안 고르기',chose:one.label,at:Date.now()/1000,ref:need.ref});
   return r.fulfill({json:{ok:true,job:103,say:'이 시안으로 마무리할게요.'}});
  }
  return r.fulfill({json:data[p]||{ok:true}});
 });
 const card=page.locator('.tc[data-ref="job:103"]:visible').last(),past=page.locator('.rc:visible .rc-draft-card');
 try{
  await page.goto(origin);
  await page.waitForFunction(()=>window.plopWide?.state().on);
  await page.evaluate(()=>window.plopWide.go('inbox'));
  await card.locator('.tc-review img').waitFor();
  assert.equal(await card.getByRole('radio').count(),0,'하나뿐이면 번호를 고르게 하지 않는다');
  if(wide){await page.locator('#studio #rail [data-do=main]').click();await page.locator('#studio .leaf[data-id="3"]').click()}
  else await page.waitForFunction(()=>window.plopWide.openJob(103));
  await past.first().waitFor();
  assert.equal(await past.count(),drafts.items.length);
  assert.equal(await card.locator('.tc-shots').count(),0,'바로 위 결과에 있는 그림을 되풀이하지 않는다');
  const go=card.locator('.tc-main');
  assert.deepEqual(await go.allInnerTexts(),['이걸로 하기']);
  await Promise.all([page.waitForResponse(r=>r.url()===origin+one.call.path),wide?go.press('Enter'):go.tap()]);
  assert.deepEqual(sent,[{key:'A'}]);
  await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state);
  await page.locator('.tc-chose:visible').filter({hasText:one.label}).waitFor();
  assert.equal(await past.count(),drafts.items.length);
  assert.deepEqual(errors,[]);
  console.log(width,'하나뿐인 시안 고르기, 고른 기록과 앞 시안 확인');
 }catch(e){if(process.env.SHOTS)await page.screenshot({path:path.join(process.env.SHOTS,'failed-'+width+'.png')});if(errors.length)console.error(width,errors);throw e}
 finally{await page.close()}
}
(async()=>{
 const {chromium}=require(process.env.PW||'playwright'),browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{await Promise.all([390,1440].map(width=>check(browser,width)))}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
