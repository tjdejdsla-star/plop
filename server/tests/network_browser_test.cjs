// Real SSE on loopback only. No plop data, AI calls or user files.
const http=require('node:http'),fs=require('node:fs'),os=require('node:os'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web';
const html=fs.readFileSync(process.env.PLOP_HTML||web+'/index.html','utf8');
const out=process.env.SHOTS||fs.mkdtempSync(os.tmpdir()+'/plop-stream-');
const data={jobs:[],done:[],asks:[],msgs:[],agents:[],mine:[],talk:[],worker:'idle',today:[],inbox:{count:0,pending:[],new:0}};
const held=new Set(), freshReads=new Set();
let listMode='start';
const streams=new Set(),errors=[],writes=[];
let mode='live',opens=0,roots=0,reads=0;
const emit=(stream,name,value)=>stream.write('event: '+name+'\ndata: '+JSON.stringify(value)+'\n\n');
const keepalive=setInterval(()=>{
 if(mode==='live')for(const s of streams)if(s.pulse)emit(s,'pulse',5);
},2500);
keepalive.unref();
const server=http.createServer(async(req,res)=>{
 const u=new URL(req.url,'http://localhost'),k=u.pathname;
 const json=(obj,status=200)=>{res.writeHead(status,{'Content-Type':'application/json'});res.end(JSON.stringify(obj))};
 if(k==='/'){roots++;res.writeHead(200,{'Content-Type':'text/html; charset=utf-8'});res.end(html.replace('<head>','<head><script>window.PLOP_API=""</script>'));return}
 if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2'){
  res.writeHead(200,{'Content-Type':k.endsWith('.js')?'application/javascript':'font/woff2'});
  return res.end(fs.readFileSync(web+k));
 }
 if(k==='/events'){
  opens++;
  if(mode==='fail')return json({},502);
  res.writeHead(200,{'Content-Type':'text/event-stream','Cache-Control':'no-store'});
  res.write(': transport only\n\n');
  streams.add(res);res.on('close',()=>streams.delete(res));
  if(mode==='live'){emit(res,'state',data);res.pulse=u.searchParams.get('pulse')==='1';if(res.pulse)emit(res,'pulse',5)}
  return;
 }
 if(k==='/projects/cards'||k==='/inbox'){
  if(listMode==='hold'){
   res.writeHead(200,{'Content-Type':'application/json'});
   res.write('{');
   held.add(res);
   res.on('close',()=>held.delete(res));
   return;
  }
  if(listMode==='fresh'){
   freshReads.add(k);
   if(k==='/projects/cards')return json({projects:[{name:'다시 받은 목록',state:'on',threads:[]}]});
  }
 }
 if(k==='/state'){ reads++;return json(data) }
 if(k==='/health')return json({ok:true,worker:'idle'});
 if(k==='/inbox')return json({me:[],new:[],count:0});
 if(k==='/workbench')return json({version:1,items:[]});
 if(req.method==='POST'&&k!=='/presence')writes.push(k);
 json({ok:true,projects:[],threads:[]});
});
const wait=async(cond,label,ms=6500)=>{
 const start=Date.now();
 while(!await cond()){if(Date.now()-start>ms)throw Error('Timeout '+label);await new Promise(r=>setTimeout(r,90))}
};
(async()=>{
 await new Promise(ok=>server.listen(0,'127.0.0.1',ok));
 const origin='http://127.0.0.1:'+server.address().port;
 const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK}):await chromium.launch({
  executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
 const pages=[];
 try{
  for(const width of [320,768,1440]){
   const p=await browser.newPage({viewport:{width,height:width===320?628:810},colorScheme:width===768?'dark':'light',serviceWorkers:'block'});
   pages.push(p);
   p.on('pageerror',e=>errors.push(e.message.slice(0,150)));
   p.setDefaultTimeout(6500);
   await p.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
   await p.goto(origin+'/',{waitUntil:'domcontentloaded'});
   await p.waitForFunction(()=>window.plopWide&&window.hubApp.state().online);
   await p.locator('#ta').fill('연결되면 확인할 메모');
  }
  const count=pages.length;
  await wait(()=>streams.size===count,'initial streams');
  mode='fail';
  for(const s of streams)s.end();
  await wait(()=>Promise.all(pages.map(p=>p.evaluate(()=>document.documentElement.classList.contains('wd-off')))).then(b=>b.every(Boolean)),'offline banner',10500);
  const connected=p=>p.evaluate(()=>window.hubApp.state().online);
  for(const p of pages){
   const width=p.viewportSize().width, input=p.locator('#ta');
   const bounds=await p.evaluate(()=>{
     const bar=document.getElementById('offp'),wd=document.getElementById('wd');
     return [bar.getBoundingClientRect().bottom,wd.getBoundingClientRect().top,bar.scrollWidth,bar.clientWidth];
   });
   assert(bounds[0]<=bounds[1]+1&&bounds[2]<=bounds[3]+1,JSON.stringify(bounds));
   assert(await p.locator('#offp').isVisible());
   assert(await input.isEditable());
   assert.equal(await input.inputValue(),'연결되면 확인할 메모');
   await input.fill('작성 중 · '+width);
   await input.press('Enter');
   assert.equal(await input.inputValue(),'작성 중 · '+width);
   assert(await p.locator('#send').isDisabled());
   await p.screenshot({path:out+'/lost-'+width+'.png'});
   await p.locator('[data-off=why]').click();
   const d=p.locator('#off-info[open]');
   await d.waitFor();
   assert(await d.evaluate(d=>d.scrollWidth<=d.clientWidth+1&&d.getBoundingClientRect().bottom<=innerHeight));
   await p.screenshot({path:out+'/detail-'+width+'.png'});
   await p.keyboard.press('Escape');
   await d.waitFor({state:'detached'});
   assert(await p.locator('[data-off=why]').evaluate(el=>el===document.activeElement));
  }
  console.log('OK 320, 768, 1440 offline, editable, send guarded, keyboard return');
  const small=pages[0];
  await small.locator('#attBtn').click();
  const [picker]=await Promise.all([small.waitForEvent('filechooser'),small.locator('#wd [data-media="clip"]').first().click()]);
  const png=await small.evaluate(()=>{
   const c=document.createElement('canvas');c.width=420;c.height=300;
   const ctx=c.getContext('2d');ctx.fillStyle='#80bcb3';ctx.fillRect(0,0,c.width,c.height);
   return c.toDataURL('image/png').split(',')[1];
  });
  await picker.setFiles({name:'오프라인 사진.png',mimeType:'image/png',buffer:Buffer.from(png,'base64')});
  await small.locator('#attRow .inspect:enabled').waitFor();
  await small.screenshot({path:out+'/draft-photo.png'});
  assert(await small.locator('#send').isDisabled());
  mode='hold';
  for(const p of pages) await p.evaluate(()=>window.dispatchEvent(new Event('online')));
  await wait(()=>streams.size===count,'open with no state');
  const opened=opens;
  for(const s of streams)emit(s,'state',{error:'unavailable',jobs:[]});
  await Promise.all(pages.map(p=>p.evaluate(()=>{
    window.addEventListener('plop-reconnected',()=>window.restored=(window.restored||0)+1);
    for(let n=0;n<5;n++)window.dispatchEvent(new Event('online'));
  })));
  await pages[0].waitForTimeout(1250);
  for(const p of pages){
   assert.equal(await connected(p),false,'headers and invalid state are not proof of recovery');
   assert(await p.locator('#offp').isVisible());
  }
  assert.equal(opens,opened);
  mode='live';
  await pages[0].locator('[data-off=retry]').click();
  await wait(()=>connected(pages[0]),'manual reconnect');
  await wait(()=>Promise.all(pages.map(connected)).then(states=>states.every(Boolean)),'automatic timeout on half-open stream',49000);
  await wait(()=>streams.size===count,'one stream per window');
  for(const p of pages){
   assert.equal(await p.locator('#ta').inputValue(),'작성 중 · '+p.viewportSize().width);
   assert.equal(await p.evaluate(()=>window.restored),1);
   assert(!await p.locator('#offp').count());
   assert(await p.locator('#send').isEnabled());
  }
  assert.equal(await small.locator('#attRow .inspect').count(),1);
  assert.equal(roots,count);
  assert.deepEqual(writes,[]);
  await small.screenshot({path:out+'/restored-photo.png'});
  console.log('OK half-open stream recovered once, no reload, no submission, photo retained');
  // The test server advertises a five-second pulse period. Send traffic to
  // two windows and let only the remaining stream silently stall.
  clearInterval(keepalive);
  const stale=[...streams][0];
  for(const s of streams){assert(s.pulse);emit(s,'pulse',5)}
  const prior=opens;
  const active=[...streams].slice(1);
  const ping=setInterval(()=>{for(const s of active)if(!s.destroyed)emit(s,'pulse',5)},2500);
  try{
   await wait(()=>opens>prior,'missed two pulses on one connection',22000);
   await wait(()=>streams.size===count,'single connection replacement');
   await small.waitForTimeout(750);
   assert.equal(opens,prior+1);
   assert(!streams.has(stale)&&active.every(s=>streams.has(s)));
   assert.equal((await Promise.all(pages.map(p=>p.evaluate(()=>window.restored)))).reduce((a,b)=>a+b),count+1);
   assert.deepEqual(writes,[]);
   assert.equal(roots,count);
   assert.equal(await small.locator('#attRow .inspect').count(),1);
  }finally{clearInterval(ping)}
  console.log('OK only silent stream replaced', {roots,opens,reads});
  // An earlier read is still waiting for the JSON body. On reconnect
  // immediately reissue both reads instead of waiting for the next poll.
  const wide=pages.at(-1);
  listMode='hold';
  await wide.evaluate(()=>document.dispatchEvent(new Event('visibilitychange')));
  await wait(()=>held.size>=2,'blocked sidebar reads');
  listMode='fresh';
  await wide.evaluate(()=>{
    window.dispatchEvent(new Event('offline'));
    window.dispatchEvent(new Event('online'));
  });
  await wait(()=>freshReads.size===2,'new sidebar requests',4000);
  await wait(()=>wide.locator('#wd .dr').evaluate(d=>d.textContent.includes('다시 받은 목록')),'fresh project in drawer',4500);
  assert.equal(await wide.locator('#ta').inputValue(),'작성 중 · 1440');
  assert.deepEqual(errors,[]);
  assert.deepEqual(writes,[]);
  assert.equal(roots,count);
  console.log('OK stalled inbox and project reads superseded on reconnect');
 }catch(e){
   console.error(e,{errors,opens,roots,writes});
   for(const p of pages)await p.screenshot({path:out+'/failed-'+p.viewportSize().width+'.png'}).catch(()=>{});
   throw e;
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>{clearInterval(keepalive);for(const s of held)s.end('}');for(const s of streams)s.end();server.close();server.closeAllConnections()});
