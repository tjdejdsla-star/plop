// The isolated test page exposes only the existing state refresh and conversation entry points.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const base=process.env.PLOP_WEB||__dirname+'/../web';
const html=fs.readFileSync(process.env.PLOP_HTML||base+'/index.html','utf8')
  .replace('function applyState(st){','window.testPlop={refetch,sheetAgent,seen:[],messages:()=>D.msgs};function applyState(st){ if(st?.sample) testPlop.seen.push(st.sample);');
const state={jobs:[],done:[],msgs:[],asks:[],agents:[{id:'review',label:'검토'}],talk:[],mine:[],today:[],inbox:{count:0,new:0,pending:[]}};
(async()=>{
const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK}):await chromium.launch({
 executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
 for(const width of (process.env.WIDTHS||'390,768,1440').split(',').map(Number)){
  const p=await browser.newPage({viewport:{width,height:828},serviceWorkers:'block',colorScheme:width===768?'dark':'light'});
  const errors=[], pending=[], posts=[];
  p.on('pageerror',e=>errors.push(e.message.slice(0,130)));
  p.setDefaultTimeout(6000);
  await p.addInitScript(()=>{
   window.PLOP_API='';
   window.EventSource=class extends EventTarget {
    constructor(){super();window.stream=this;queueMicrotask(()=>this.onopen?.())}
    close(){}
   };
  });
  let active=false;
  await p.route('**/*',r=>{
   const u=new URL(r.request().url());
   if(u.origin!=='http://plop.test')return r.abort();
   const k=u.pathname;
   if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:base+k});
   if(k==='/')return r.fulfill({contentType:'text/html',body:html});
   if(k==='/state'&&active){pending.push(r);return}
   if(k==='/msg'){
    posts.push(r.request().postDataJSON());
    return r.fulfill({json:posts.length===1?{}:{id:61}});
   }
   const data={'/state':state,'/projects/cards':{projects:[]},'/threads':{threads:[]},'/workbench':{version:1,items:[]},'/inbox':{me:[],new:[],count:0}};
   return r.fulfill({json:data[k]||{ok:true}});
  });
  await p.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
  await p.waitForFunction(()=>!!window.stream&&!!window.testPlop);
  const push=sample=>p.evaluate(s=>stream.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),{...state,sample});
  await push('initial');
  active=true;
  async function request(){
   await p.evaluate(()=>{testPlop.refetch()});
   for(let i=0;i<150&&!pending.length;i++)await p.waitForTimeout(20);
   assert.ok(pending.length,'no snapshot request');
   const r=pending.shift();
   return async(sample,status=200)=>{
    const received=p.waitForResponse(res=>res.request()===r.request());
    await r.fulfill({json:{...state,sample},status});
    await (await received).finished();
    await p.waitForTimeout(90);
   }
  }
  const a=await request(),b=await request();
  await b('latest'); await a('old');
  const c=await request();await push('stream');await c('stale');
  const d=await request(),e=await request();await e('bad',503);await d('valid');
  active=false;
  assert.deepEqual(await p.evaluate(()=>testPlop.seen),['initial','latest','stream','valid']);
  console.log('snapshots',width,'OK');
  await p.evaluate(()=>testPlop.sheetAgent('review',false));
  const input=p.locator('#shF .sh-more input');
  await input.evaluate(x=>{x.value='남길 초안'; x.dispatchEvent(new Event('input'));x.form.requestSubmit();x.form.requestSubmit()});
  await p.waitForFunction(()=>!document.querySelector('#shF .sh-more input').readOnly);
  assert.equal(await input.inputValue(),'남길 초안');
  assert.equal(posts.length,1);
  assert.equal(await p.evaluate(()=>testPlop.messages().some(x=>x.text==='남길 초안')),false);
  await input.evaluate(x=>x.form.requestSubmit());
  await p.waitForFunction(()=>document.querySelector('#shF .sh-more input').value==='');
  assert.equal(posts.length,2);
  assert.deepEqual(errors,[]);
  console.log('message',width,'OK');
  await p.close();
 }
}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
