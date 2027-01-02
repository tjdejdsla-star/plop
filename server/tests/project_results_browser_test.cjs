// Real room views on desktop and phone. Only the server and project are fixtures.
const assert=require('node:assert/strict'), fs=require('node:fs'), path=require('node:path');
const {chromium}=require(process.env.PW||'playwright-core');
const web=path.resolve(__dirname,'../web'), origin='http://plop.test', project='사진';
const at=Date.now()/1000;
const lines=['Mac 확인','폰 확인','최종 검토'].map((title,i)=>({id:i+1,job:i+1,title,phase:['done','done','wait'][i],project,updated:at}));
const rows=lines.map(({id,title})=>({job:id,line:id,title,request:title+'해 줘',status:['done','failed','queued'][id-1],
 text:['Mac 확인 완료','기기 연결 실패',''][id-1],engine:'codex',at}));
const room={name:project,items:[{k:'me',entry:7,at,via:'room',text:'컴퓨터와 폰에서 확인해 줘',jobs:[1,2,3]},
 {k:'sent',entry:7,at,lines,results:rows}]};
async function test(browser,width,scheme){
 const page=await browser.newPage({viewport:{width,height:width>900?900:844},hasTouch:width<900,colorScheme:scheme,reducedMotion:'reduce',serviceWorkers:'block'});
 const errors=[];
 page.on('pageerror',e=>errors.push(e.message));page.setDefaultTimeout(6500);
 await page.addInitScript(()=>{window.PLOP_API='';window.EventSource=class extends EventTarget{
   constructor(){super();queueMicrotask(()=>{this.onopen?.({});this.dispatchEvent(new Event('open'))})}close(){}
 }});
 await page.route('**/*',async r=>{
   const url=new URL(r.request().url()),p=decodeURIComponent(url.pathname);
   if(url.origin!==origin)return r.abort();
   if(p==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(process.env.PLOP_HTML||web+'/index.html','utf8')});
   if(p==='/app.js'&&process.env.PLOP_JS)return r.fulfill({path:process.env.PLOP_JS,contentType:'text/javascript'});
   if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
   const fixtures={
    '/desktop':{version:1,items:lines,projects:[{name:project}],permission:{level:'basic'},assignmentLimit:12},
    '/projects/cards':{projects:[{name:project,state:'on',threads:lines}]},'/threads':{threads:lines},
    '/inbox':{me:[],new:[],count:0},'/health':{ok:true,features:{lineopt:1}},'/workbench':{version:1,items:lines},
    '/state':{jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],inbox:{pending:[],count:0,new:0}},
    '/project/사진/room':room,'/project/사진/requests/7':{entry:7,results:rows}
   };
   return r.fulfill({json:fixtures[p]||{ok:true}});
 });
 const snap=async label=>{if(process.env.PLOP_SHOTS)await page.screenshot({path:path.join(process.env.PLOP_SHOTS,'receipt-'+width+'-'+scheme+'-'+label+'.png')})};
 try {
  await page.goto(origin,{waitUntil:'domcontentloaded'});
  const wide=width>900, root=page.locator(wide?'#studio':'#wd');
  if(wide) await root.locator('#rail [data-do=main]').first().click();
  else{
   await root.locator('.home').first().waitFor();
   await root.locator('[data-act="page"][data-v="projects"]:visible').first().tap();
   await root.locator('.pjgo[data-v="사진"]').tap();
  }
  const link=root.locator(wide?'[data-do=receipt]':'.rm-receipt summary').first();
  await link.waitFor();
  assert.match(await link.innerText(),/완료 1 · 실패 1 · 대기 1/);
  assert.equal(await root.locator('[data-do=combine]').count(),0);
  await snap('count');
  if(wide)await link.press('Enter');else await link.tap();
  const detail=root.locator(wide?'#dialog-body':'.rm-receipt[open]').first();
  await detail.getByText("기기 연결 실패",{exact:false}).first().waitFor();
  assert.match(await detail.innerText(),/기기 연결 실패/);
  assert.equal(await root.locator('[data-do=combine]').count(),0);
  assert(await detail.evaluate(n=>n.scrollWidth<=n.clientWidth+1));
  assert.deepEqual(errors,[]);
  await snap('details');
  console.log('PASS',width,scheme,'mixed receipt incl. failure and pending');
 }catch(e){
  console.log(errors,(await page.locator('body').innerText()).slice(-300));
  await snap('error');throw e;
 }finally{await page.close()}
}
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--use-mock-keychain']});
 try{for(const width of [1440,390])for(const scheme of ['light','dark'])await test(browser,width,scheme)}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
