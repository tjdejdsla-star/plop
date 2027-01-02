// 스레드 본문은 그대로인 채 시안 질문만 바뀐다. 넘어가기 직후에도 모든 안을 열 수 있어야 한다.
const assert=require('node:assert/strict'),path=require('node:path');
const web=path.resolve(__dirname,'../web'),origin='https://plop.test';
function sample(){
 const project='여름 음악회',job=103;
 const drafts={state:'open',items:['가운데','왼쪽','오른쪽','날짜순','제목순','종류별'].map((name,i)=>{
  const key='ABCDEF'[i];
  return {key,name,group:i<3?'잠금 화면':'모아보기',file:{name:name+'.txt',kind:'text',url:'/jobs/103/draft/'+key}};
 })};
 const file={name:'전체 비교.txt',kind:'text',url:'/jobs/103/file'};
 const result={kind:'result',job,latest:true,head:'두 주제의 시안을 세 가지씩 만들었어요.',drafts,blocks:[],
  files:[file,...drafts.items.map(a=>({...a.file,draft_key:a.key}))]};
 const row={id:3,job,project,title:'공연 안내 화면',updated:Date.now()/1000};
 const state={asks:[],jobs:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],engines:[]};
 const data={'/state':state,'/workbench':{version:1,items:[row]},'/threads':{threads:[row]},
  '/desktop':{version:1,assignmentLimit:12,workfolders:1,permission:{level:'basic'},projects:[{name:project}],items:[row]},
  '/projects/cards':{projects:[{name:project,state:'on',threads:[row]}]},
  '/jobs/103':{job:{id:job,title:row.title,status:'done',file,drafts,report:{head:result.head}}},
  '/jobs/103/diff':{files:[],sites:[]}};
 const docs={[file.url]:'두 주제의 차이'};
 for(const a of drafts.items)docs[a.file.url]=a.key+' · '+a.name;
 function ask(start){
  row.phase=start==null?'done':'me';
  const path='/threads/3/need/close',ref='job:103';
  row.need=start==null?null:{kind:'pick',ref,open:'drafts',acts:[],grouped:true,
   text:drafts.items[start].group+' 시안을 골라 주세요.',close:{path,body:{ref},undo:{path,body:{ref,undo:true}}},
   picks:drafts.items.slice(start,start+3).map(a=>({id:a.key,label:a.name,
    pic:{kind:'page',url:a.file.url,thumb:a.file.url+'/thumb'},call:{path:'/jobs/103/pick',body:{key:a.key}}}))};
  const me=row.need?[row]:[];
  state.inbox={count:me.length,pending:me};
  data['/inbox']={me,new:[],count:me.length};
  data['/threads/3']={...row,items:[result]};
 }
 ask(0);
 data['/project/'+project+'/room']={name:project,items:[
  {k:'done',job,line:row.id,at:row.updated,title:row.title,ok:true,card:result}
 ]};
 return {data,state,ask,docs,drafts,file};
}
async function check(browser,width,room){
 const wide=width>900,{data,state,ask,docs,drafts,file}=sample();
 const page=await browser.newPage({viewport:{width,height:844},hasTouch:!wide,serviceWorkers:'block',reducedMotion:'reduce'});
 const errors=[],close=data['/threads/3'].need.close;
 let failOnce=true,retry=true,canOpen=false;
 const result=data['/threads/3'].items[0],opened=[];
 function available(on){
  drafts.round=1;drafts.resume=on;drafts.state=on?'closed':'open';
  result.next=on?[{id:'resume_drafts',label:'시안 다시 고르기',do:'post',place:'dock',primary:true,
   url:'/jobs/103/pick',body:{skip:false,round:1,shown:drafts.items.map(a=>a.key)}}]:[];
 }
 page.setDefaultTimeout(5000);
 page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
  const req=r.request(),url=new URL(req.url()),p=decodeURIComponent(url.pathname);
  if(url.origin!==origin)return r.abort();
  if(p==='/')return r.fulfill({path:web+'/index.html'});
  if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
  if(docs[p])return r.fulfill({contentType:'text/plain; charset=utf-8',body:docs[p]});
  if(p.endsWith('/thumb'))return r.fulfill({contentType:'image/svg+xml',body:'<svg xmlns="http://www.w3.org/2000/svg" width="200" height="120"><text x="20" y="60">'+docs[p.slice(0,-6)]+'</text></svg>'});
  if(p==='/jobs/103/pick'){
   const body=req.postDataJSON();
   if(body.skip===false){
    opened.push(body);
    if(retry){retry=false;return r.fulfill({json:{ok:false,say:'다시 열지 못했어요.'}})}
    available(false);ask(0);canOpen=false;
    return r.fulfill({json:{ok:true}});
   }
   ask(3);
   return r.fulfill({json:{ok:true,pending:true,say:'다음 주제의 시안을 골라 주세요.'}});
  }
  if(p===close.path){
   if(failOnce){
    failOnce=false;
    return r.fulfill({json:{ok:false,say:'다시 눌러 주세요.'}});
   }
   if(canOpen)available(true);
   ask(req.postDataJSON().undo?0:null);
  }
  return r.fulfill({json:data[p]||{ok:true}});
 });
 const groups=page.locator('.rc:visible .rc-drafts button');
 const button=name=>page.getByRole('button',{name,exact:true});
 const sync=()=>page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state);
 try{
  await page.goto(origin);
  if(wide){
   await page.locator('#studio #rail [data-do=main]').click();
   if(!room)await page.locator('#studio .leaf[data-id="3"]').click();
  }else if(room){
   await page.evaluate(()=>window.plopWide.go('projects'));
   await page.locator('#wd .pjgo[data-act=pjroom][data-v="여름 음악회"]').click();
  }
  else await page.waitForFunction(()=>window.plopWide?.openJob(103));
  await groups.first().waitFor();
  assert.deepEqual(await groups.allTextContents(),['모아보기']);
  const picker=page.locator('[data-ref="job:103"]:visible [role=radio]');
  assert.equal(await picker.count(),3,'결과에서 빠진 잠금 화면 시안 세 개가 선택 카드에 보여야 한다');
  await page.locator('.rc:visible').getByRole('button',{name:file.name,exact:true}).waitFor();
  // 실패한 답은 선택을 닫지 않는다.
  await button('넘어가기').click();
  await page.getByText('다시 눌러 주세요.',{exact:true}).waitFor();
  assert.deepEqual(await groups.allTextContents(),['모아보기']);
  async function skip(){
   await button('넘어가기').click();
   await button('되돌리기').waitFor();
   assert.deepEqual(await groups.allTextContents(),['잠금 화면','모아보기']);
  }
  await skip();
  await sync();
  await Promise.all([page.waitForResponse(r=>r.url()===origin+close.path),button('되돌리기').click()]);
  await sync();
  await button('넘어가기').waitFor();
  assert.deepEqual(await groups.allTextContents(),['모아보기']);
  await picker.nth(1).click();
  // 선택한 채 넘어갔다가 곧바로 다시 열기. 실패해도 되돌리기는 남고, 성공하면 8초를 기다리지 않는다.
  canOpen=true;
  await skip();
  await sync();
  const again=button('시안 다시 고르기');
  await again.click({timeout:3500});
  await page.getByText('다시 열지 못했어요.',{exact:true}).first().waitFor();
  await button('되돌리기').waitFor();
  assert.equal(await picker.count(),0);
  await Promise.all([page.waitForResponse(r=>r.url()===origin+'/jobs/103/pick'),again.click()]);
  await sync();
  await picker.first().waitFor({timeout:3500});
  await button('되돌리기').waitFor({state:'hidden',timeout:2000});
  assert.equal(await picker.count(),3);
  assert.equal(await page.locator('[data-ref="job:103"]:visible [role=radio][aria-checked=true]').count(),0);
  assert.equal(opened.length,2);
  for(const body of opened){assert.equal(body.round,1);assert.equal(body.skip,false);assert.deepEqual(body.shown,drafts.items.map(a=>a.key))}
  await picker.nth(1).click();
  const [picked]=await Promise.all([page.waitForResponse(r=>r.url()===origin+'/jobs/103/pick'),button('2번으로 하기').click()]);
  assert.equal(picked.request().postDataJSON().key,'B');
  await sync();
  await picker.filter({hasText:'날짜순'}).waitFor();
  await groups.filter({hasText:'잠금 화면'}).waitFor();
  assert.deepEqual(await groups.allTextContents(),['잠금 화면']);
  assert.equal(await picker.count(),3);
  assert.match((await picker.first().innerText()),/날짜순/);
  await skip();
  await sync();
  for(const a of [...drafts.items,{name:file.name,file}]){
   const open=page.locator('.rc:visible').getByRole('button',{name:a.group||a.name,exact:true});
   if(wide)await open.click();
   else await open.tap();
   if(a.group){
    const option=page.getByRole('menuitem',{name:docs[a.file.url],exact:true});
    await option.waitFor();
    assert.equal(await page.getByRole('menuitem').count(),3);
    if(wide&&a.key==='B')await option.press('Space');
    else await option.click();
    await option.waitFor({state:'hidden'});
   }
   const doc=page.locator('.vw-tx:visible');
   await doc.filter({hasText:docs[a.file.url]}).waitFor();
   assert.equal((await doc.innerText()).trim(),docs[a.file.url]);
   await page.locator('.vw-bar').getByRole('button',{name:'닫기',exact:true}).click();
   await doc.waitFor({state:'hidden'});
  }
  assert.deepEqual(errors,[]);
  console.log(width,room?'프로젝트':'스레드','넘어가기, 되돌리기, 다시 고르기, 다음 주제, 시안 여섯 개와 비교 문서 확인');
 }finally{await page.close()}
}
module.exports=sample;
if(require.main===module)(async()=>{
 const {chromium}=require(process.env.PW||'playwright');
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{
  for(const room of [true,false])await Promise.all([390,1440].map(width=>check(browser,width,room)));
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
