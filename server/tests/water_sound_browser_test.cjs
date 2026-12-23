// Exercise real motion callbacks against a synthetic plop, intercepting audio before playback.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const root=process.env.PLOP_ROOT||__dirname+'/..';
const html=fs.readFileSync(process.env.PLOP_HTML||root+'/web/index.html','utf8');
const state={jobs:[],worker:'idle',asks:[],done:[],msgs:[],talk:[],mine:[],agents:[],today:[],inbox:{count:0,pending:[]}};
(async()=>{
 for (const fallback of [false,true]){
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    args:['--disable-background-networking',fallback?'--disable-webgl':'--enable-unsafe-swiftshader']});
  try {
   const page=await browser.newPage({viewport:{width:390,height:860},serviceWorkers:'block'});
   const errors=[];
   page.on('pageerror',e=>errors.push(e.message));
   page.setDefaultTimeout(14000);
   await page.addInitScript(require(root+'/tests/stream_fixture.cjs'),state);
   await page.addInitScript(()=>{
    localStorage.plop9snd=JSON.stringify({pk:'acorn',s:'low',h:'off'});
    window.played=[];
    AudioBufferSourceNode.prototype.start=function(){if(this.buffer) played.push(this.buffer.duration)};
   });
   await page.route('**/*',r=>{
    const u=new URL(r.request().url()), k=u.pathname;
    if(u.origin!=='http://plop.test')return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:html.replace('window.__plop={',`window.__demo={
       info:()=>({busy,phase,gl:!!gl&&!fastGL,flowOn,talkOn,talk:D.talk.map(m=>[m.id,m.done,m.text.length]),rows:Array.from(tkLog.children).map(n=>[n._j?.st,n._shown,n._j?.q]),played,events:sLog.map(x=>x[1])}),
       send:()=>capture('우천 시에는 어디에서 하나요?'),
       reply(){ const m=D.talk.find(m=>m.id=='902');m.text='체육관에서 진행해요.';m.done=true;talkRender() },
       close:()=>talkOpen(false)
     };window.__plop={`)});
    if(/^\/(sounds\/|fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(root+'/web'+k))return r.fulfill({path:root+'/web'+k});
    return r.fulfill({json:k==='/state'?state:k==='/capture'?{talk:{id:901,reply_id:902},parts:[]}:k==='/threads'?{threads:[]}:k==='/projects/cards'?{projects:[]}:{}});
   });
   await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
   const info=()=>page.evaluate(()=>__demo.info());
   const until=name=>page.waitForFunction(name=>__demo.info().events.includes(name),name);
   try {
    await page.waitForFunction(()=>window.__demo?.info().flowOn);
    await page.keyboard.press('Shift'); // unlock audio
    await page.waitForTimeout(1050);
    assert.deepEqual((await info()).events,[]);
    assert.equal(await page.evaluate(()=>__demo.send()),true);
    await until('bloom');
    await page.evaluate(()=>__demo.reply());
    await until('answer');
    await page.waitForTimeout(720);
    await page.evaluate(()=>__demo.close());
    await until('join');
    const {gl,events,played}=await info();
    for (const name of ['send','rise','gulp','bloom','gather','answer','soak','join']){
      assert.equal(events.filter(x=>x===name).length,1,name);
    }
    assert.equal(gl,!fallback);
    if(gl) assert.ok(events.includes('pinch'));
    assert(events.filter(x=>x==='think').length<=3);
    assert.equal(events.length,played.length);
    assert.deepEqual(errors,[]);
    console.log('PASS',fallback?'fallback':'WebGL',events.join(' '),played.length,'audio buffers');
   } catch(e){ console.error({errors,...await info()}); throw e }
  } finally { await browser.close() }
 }
})().catch(e=>{console.error(e);process.exitCode=1});
