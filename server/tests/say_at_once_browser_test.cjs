// What you send shows in the conversation at once, even while plop is slow to answer, and comes back to the composer when it did not go. Real production HTML, no plop process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost',wait=ms=>new Promise(r=>setTimeout(r,ms));
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 try{
  const errors=[],now=Date.now()/1000,threads=[{id:7,job:0,project:'사진',title:'소풍 사진',phase:'idle',sub:'',engine:'claude',updated:now}];
  const talk=[{id:1,who:'me',kind:'talk',text:'네',at:now-60},{id:2,who:'plop',kind:'talk',text:'골라 두었어요',at:now-50}],room=[];
  const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines:[{name:'claude',label:'Claude',ok:true}],firstrun:{show:false,todo:[{id:'send',done:true}]}};
  let slow=0,broken=false,held=null;
  const page=await browser.newPage({viewport:{width:1024,height:576},serviceWorkers:'block',locale:'ko-KR',reducedMotion:'reduce'});page.setDefaultTimeout(20000);
  page.on('pageerror',e=>errors.push(e.stack||String(e)));
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.route('**/*',async r=>{
   const q=r.request(),u=new URL(q.url()),k=u.pathname;
   if(u.origin!==origin)return r.abort();
   if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
   if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
   if(k==='/capture'){
    const b=q.postDataJSON();await held;
    if(broken)return r.fulfill({status:500,json:{error:'x'}});
    if(b.thread)talk.push({id:talk.length+1,who:'me',kind:'talk',text:b.text,at:Date.now()/1000});else room.push({k:'me',text:b.text,at:Date.now()/1000});
    return r.fulfill({json:{parts:[],talk:{id:talk.length}}})
   }
   if(slow&&/desktop|threads|room/.test(k))await wait(slow);
   if(k==='/desktop')return r.fulfill({json:{version:1,permission:{level:'basic',level_threads:{}},items:threads,assignmentLimit:12,projects:[{name:'사진'}]}});
   if(k==='/threads/7')return r.fulfill({json:{items:talk.slice()}});
   if(/\/room$/.test(k))return r.fulfill({json:{items:room.slice()}});
   return r.fulfill({json:k==='/state'?state:k==='/threads'?{threads}:{ok:true}});
  });
  const entry=page.locator('#entry'),mine=page.locator('#messages .message.user'),said=()=>mine.allInnerTexts(),enter=async t=>{await entry.fill(t);await entry.press('Enter')};
  const settle=async()=>{for(let i=0;i<100&&!await page.locator('#composer .send.icon[title="보내기"]').count();i++)await wait(50)};
  const hold=()=>{let go;held=new Promise(r=>go=r);return ()=>{go();held=null}};
  await page.goto(origin+'/#open=thread:7');await mine.first().waitFor();
  // 받았다는 답도 새 대화도 오기 전에
  slow=700;let go=hold();await enter('네');
  assert.deepEqual([await said(),await entry.inputValue()],[['네','네'],''],'the same words as before still show a second time, at once');
  assert.equal(await page.locator('#composer .send.icon').getAttribute('title'),'전송 중');
  const end=()=>page.locator('#log').evaluate(l=>l.scrollHeight-l.scrollTop-l.clientHeight);assert(await end()<4,'and it is in view');
  await entry.fill('이어서 쓰는 글');go();
  for(let i=0;i<40;i++){assert.deepEqual(await said(),['네','네'],'never twice, never gone');await wait(50)}
  assert.equal(await entry.inputValue(),'이어서 쓰는 글','what you typed meanwhile stays');await settle();
  // 못 보냈으면 칸으로 돌아온다
  slow=0;broken=true;await enter('못 간 말');await page.waitForFunction(()=>true);await settle();
  assert.deepEqual([await said(),await entry.inputValue()],[['네','네'],'못 간 말']);
  go=hold();await entry.press('Enter');await entry.fill('새로 쓴 말');go();await settle();
  assert.equal(await entry.inputValue(),'못 간 말\n새로 쓴 말','both are kept');broken=false;
  // 프로젝트 대화에서도
  await page.getByRole('button',{name:'프로젝트 대화'}).first().click();await wait(300);
  slow=500;go=hold();await enter('모두에게');assert.deepEqual(await said(),['모두에게']);go();
  for(let i=0;i<30;i++){assert.deepEqual(await said(),['모두에게']);await wait(50)}
  assert.deepEqual(errors,[]);console.log('say_at_once_browser: ok');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
