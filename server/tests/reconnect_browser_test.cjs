// Real EventSource and HTTP, isolated on loopback. No live hub requests or real files.
const http=require('node:http'),fs=require('node:fs'),os=require('node:os'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const web=process.env.PLOP_WEB||__dirname+'/../web';
const shots=fs.mkdtempSync(os.tmpdir()+'/plop-reconnect-');
const threads=[7,42].map(id=>({id,project:'모임',title:id===7?'실험 기록':'자료 정리',phase:'done',updated:Date.now()/1000}));
const items=threads.map(t=>({...t,rev:0,draft:'',model:'테스트',engine:'local',sub:'',pinned:false}));
const job={id:9,kind:'job',status:'done',at:Date.now()/1000-300,ask:'기존 요청',title:'이전 결과',summary:'검토 완료'};
const state={webver:1,asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:0,pending:[]}};
const streams=new Set(), received=new Map(), posts=[], saves=[], errors=[];
let holdHome=null, memoPending=null, memoPosts=0;
let rejectStream=false,roots=0,events=0,failures=0,health=0,rejectCapture=0,race=false,held=null,blockRead=false,reply='최신 응답';
const broadcast=()=>{for(const stream of streams) stream.write('event: workbench\ndata: {"id":7}\n\n')};
function otherDraft(text){items[0].draft=text; items[0].rev++;broadcast();}
const server=http.createServer(async(req,res)=>{
 const url=new URL(req.url,'http://localhost');
 const path=url.pathname;
 const json=(out,status=200)=>{res.writeHead(status,{'Content-Type':'application/json'});res.end(JSON.stringify(out))};
 if(path==='/'){roots++;res.writeHead(200,{'Content-Type':'text/html; charset=utf-8'});res.end(html.replace('<head>','<head><script>window.HUB_API=""</script>'));return}
 if(path==='/fonts/pretendard-variable.woff2'||path==='/i18n.js'){
   res.writeHead(200,{'Content-Type':path.endsWith('js')?'application/javascript':'font/woff2'});
   res.end(fs.readFileSync(web+path));return;
 }
 if(path==='/events'){
   events++;
   if(rejectStream){ failures++;json({},502);return; }
   res.writeHead(200,{'Content-Type':'text/event-stream','Cache-Control':'no-cache'});
   res.write('event: state\ndata: '+JSON.stringify(state)+'\n\n');
   streams.add(res); res.on('close',()=>streams.delete(res));return;
 }
 if(path==='/state')return json(state);
 if(path==='/health'){health++;return json({ok:true,worker:'idle'});}
 if(path==='/inbox')return json({me:[],new:[],count:0});
 if(path==='/projects/cards')return json({projects:[{name:'모임',state:'on',threads}]});
 if(path==='/threads')return json({threads:threads.filter(t=>t.project===url.searchParams.get('project'))});
 if(path==='/threads/7'||path==='/threads/42'){
   const thread=threads.find(t=>path==='/threads/'+t.id);
   const data={...thread,items:thread.id===7?[{...job,summary:reply}]:[]};
   if(blockRead&&thread.id===7){blockRead=false;held=()=>json(data);return;}
   return json(data);
 }
 if(path==='/workbench')return json({version:1,items});
 if(req.method==='POST'){
   let raw='';for await(const part of req)raw+=part;
   const body=JSON.parse(raw);
   if(path==='/workbench/7/draft'){
     saves.push(body);
     if(race){race=false;items[0].rev++;items[0].draft='직전의 새 편집';}
     if(body.rev!==items[0].rev)return json({error:'다른 기기에서 수정했어요'},409);
     otherDraft(body.text);return json({text:body.text,rev:items[0].rev});
   }
   if(path==='/memos'){
     memoPosts++;
     if(memoPosts===1) return json({error:'임시 오류'},400);
     memoPending=()=>json({id:44,text:body.text});return;
   }
   if(path==='/capture'){
     posts.push(body);
     if(holdHome===true){holdHome=()=>json({error:'시험용 오류'},400);return;}
     if(!received.has(body.rid))received.set(body.rid,body);
     if(rejectCapture>0){rejectCapture--;
       res.writeHead(200,{'Content-Type':'application/json'});
       res.end('{"parts":[');return;}
     return json({parts:[{id:17,raw:'확인'}]});
   }
 }
 json({ok:true});
});
async function wait(predicate,label,ms=10000){
 const deadline=Date.now()+ms;
 while(!predicate()){
   if(Date.now()>deadline)throw Error('Timed out: '+label);
   await new Promise(resolve=>setTimeout(resolve,65));
 }
}
const field=(p,selector)=>p.locator('#wd '+selector+':visible').first();
const button=(p,act,id)=>field(p,'[data-act="'+act+'"]'+(id?'[data-id="'+id+'"]':''));
async function open(browser,width){
 const p=await browser.newPage({viewport:{width,height:810},colorScheme:width<600?'dark':'light',serviceWorkers:'block'});
 p.setDefaultTimeout(6500);p.on('pageerror',e=>errors.push(e.message.slice(0,120)));
 const origin='http://127.0.0.1:'+server.address().port;
 await p.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
 await p.goto(origin+'/',{waitUntil:'domcontentloaded'});
 await p.waitForFunction(()=>!!window.plopWide);
 await p.evaluate(()=>window.plopWide.go('workbench'));
 await button(p,width<600?'wbActions':'wbEdit',7).waitFor();
 return p;
}
(async()=>{
 console.log('Screenshots',shots);
 await new Promise(ok=>server.listen(0,'127.0.0.1',ok));
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
 const pages=[];
 try{
   const a=await open(browser,1440);pages.push(a);
   const b=await open(browser,320);pages.push(b);
   await wait(()=>streams.size===2,'both live streams');
   const edit=p=>field(p,'#wb-dialog textarea');
   const saved=p=>field(p,'#wb-dialog .wb-remote p');
   await button(a,'wbEdit',7).click();
   await button(b,'wbActions',7).click();
   await b.locator('#wd #ctx.wb-menu button:visible').filter({hasText:'초안'}).click();
   await edit(a).fill('맥에서 작성한 첫 문단');
   await edit(b).fill('이어서 작성한 내용');
   await field(a,'#wb-save').click();
   await saved(b).waitFor();
   assert.equal(await saved(b).textContent(),'맥에서 작성한 첫 문단');
   assert.equal(await edit(b).inputValue(),'이어서 작성한 내용');
   const fit=await field(b,'#wb-dialog').evaluate(d=>[d.scrollWidth<=d.clientWidth+1,d.getBoundingClientRect().width<=innerWidth]);
   assert.deepEqual(fit,[true,true]);
   await b.screenshot({path:shots+'/compare-320.png'});
   await field(b,'#wb-join').click();
   const joined='맥에서 작성한 첫 문단\n\n이어서 작성한 내용';
   assert.equal(await edit(b).inputValue(),joined);
   race=true;
   await field(b,'#wb-save').click();
   await saved(b).waitFor();
   assert.equal(await saved(b).textContent(),'직전의 새 편집');
   assert.equal(await edit(b).inputValue(),joined);
   assert.equal(saves.length,2);
   b.once('dialog',d=>d.dismiss());
   await field(b,'#wb-save').click();
   assert.equal(saves.length,2);
   await field(b,'#wb-join').click();
   await field(b,'#wb-save').click();
   await edit(b).waitFor({state:'hidden'});
   assert.equal(items[0].draft,'직전의 새 편집\n\n'+joined);
   assert.deepEqual(saves.map(s=>s.rev),[0,1,2]);
   console.log('OK two editors, 409, merge, cancel overwrite, save with current revision');
   await button(b,'wbActions',7).click();
   await b.locator('#wd #ctx.wb-menu button:visible').filter({hasText:'초안'}).click();
   await edit(b).fill('저장하지 않은 내 글');
   await button(a,'wbOpen',7).click();
   const composer=field(a,'[data-in="th:7"]');
   await composer.fill('첨부와 쓸 초안');
   await field(a,'.comp .add-media').click();
   const [picker]=await Promise.all([a.waitForEvent('filechooser'),field(a,'[data-media=clip]').click()]);
   await picker.setFiles({name:'보고서.pdf',mimeType:'application/pdf',buffer:Buffer.from('fixture')});
   await field(a,'.draft-media .remove-picked').waitFor();
   const session=p=>field(p,'.session-link');
   const panel=p=>field(p,'#composer-dialog');
   const apply=p=>field(p,'.apply-web');
   const resume=(p,key)=>field(p,'[data-resume="'+key+'"]');
   const guarded=p=>p.evaluate(()=>!window.dispatchEvent(new Event('beforeunload',{cancelable:true})));
   assert.equal(await guarded(a),true);
   assert.equal(await guarded(b),true);
   await session(a).waitFor();
   assert.equal(await session(a).textContent(),'작성 중 1');
   await button(a,'wbOpen',42).click();
   const other=field(a,'[data-in="th:42"]');
   await other.fill('다른 글');
   await a.screenshot({path:shots+'/drawer-1440.png'});
   await session(a).click();
   assert.equal(await panel(a).locator('[data-resume]').count(),2);
   await resume(a,'th:7').click();
   assert.equal(await composer.inputValue(),'첨부와 쓸 초안');
   assert.equal(await field(a,'.draft-media .remove-picked').count(),1);
   const emitState=()=>{for(const stream of streams)stream.write('event: state\ndata: '+JSON.stringify(state)+'\n\n')};
   state.webver=2;
   emitState();emitState();
   await a.waitForTimeout(3100);
   assert.equal(roots,2,'version change must not reload open pages');
   assert.equal(await session(a).textContent(),'새 버전');
   assert.equal(await edit(b).inputValue(),'저장하지 않은 내 글');
   assert.equal(await composer.inputValue(),'첨부와 쓸 초안');
   assert.equal(await a.locator('#wd .draft-media .remove-picked:visible').count(),1);
   await session(a).click();
   assert.match(await resume(a,'th:7').textContent(),/첨부 1개/);
   assert.doesNotMatch(await panel(a).textContent(),/첨부와 쓸 초안|보고서.pdf/);
   await a.waitForTimeout(270);
   await a.screenshot({path:shots+'/drafts-1440.png'});
   let confirmSeen=false;
   a.once('dialog',d=>{confirmSeen=d.type()==='confirm';return d.dismiss()});
   await apply(a).click();
   assert.equal(confirmSeen,true);
   assert.equal(roots,2);
   await resume(a,'th:42').click();
   assert.equal(await other.inputValue(),'다른 글');
   await other.fill('');
   await session(a).click();
   await resume(a,'th:7').click();
   assert.equal(posts.length,0);
   assert.equal(await a.evaluate(()=>JSON.stringify([localStorage,sessionStorage]).includes('첨부와 쓸 초안')),false);
   console.log('OK update signal, two hidden drafts, manual cancel, no storage or submission');
   const initialHealth=health;
   rejectStream=true;
   for(const s of streams)s.end();
   await wait(()=>failures>=4,'proxy returned terminal 502 twice per window');
   await wait(()=>health>=initialHealth+2,'health checked during stream loss');
   await new Promise(r=>setTimeout(r,5800));
   assert.equal(roots,2,'no reload on successful health probe');
   assert.equal(await composer.inputValue(),'첨부와 쓸 초안');
   assert.equal(await edit(b).inputValue(),'저장하지 않은 내 글');
   otherDraft('끊긴 동안 새 기기에서 저장');
   blockRead=true;reply='뒤늦은 이전 응답';
   rejectStream=false;
   for(const page of pages)await page.evaluate(()=>window.dispatchEvent(new Event('online')));
   await wait(()=>streams.size===2 && held,'two new streams and refreshed thread');
   await saved(b).waitFor();
   assert.equal(await saved(b).textContent(),'끊긴 동안 새 기기에서 저장');
   assert.equal(await edit(b).inputValue(),'저장하지 않은 내 글');
   assert.equal(await composer.inputValue(),'첨부와 쓸 초안');
   assert.equal(await a.locator('#wd .draft-media .remove-picked:visible').count(),1);
   assert.equal(posts.length,0,'no automatic submissions');
   reply='다시 연결된 뒤 최신 결과';
   await a.evaluate(()=>window.dispatchEvent(new Event('plop-reconnected')));
   await a.getByText(reply,{exact:false}).first().waitFor();
   held();held=null;
   await a.waitForTimeout(500);
   assert.equal(await a.getByText('뒤늦은 이전 응답',{exact:false}).count(),0);
   assert.equal(roots,2);
   assert.equal(streams.size,2);
   console.log('OK real EventSource recovery, no page reload, no extra streams, retained draft and file, stale read ignored',events);
   rejectCapture=3;
   const send=field(a,'.comp .snd');
   await send.click();
   await wait(()=>posts.length===3,'three attempts');
   await a.waitForTimeout(300);
   assert.equal(await composer.inputValue(),'첨부와 쓸 초안');
   assert.equal(await a.locator('#wd .draft-media .remove-picked:visible').count(),1);
   await send.click();
   await wait(()=>posts.length===4,'manual retry');
   await field(a,'.draft-media .remove-picked').waitFor({state:'hidden'});
   assert.equal(received.size,1);assert(posts[0].rid);
   assert(posts.every(x=>JSON.stringify(x)===JSON.stringify(posts[0])));
   assert.equal(await composer.inputValue(),'');
   console.log('OK same request after response loss for file and text');
   rejectCapture=3;
   await composer.fill('한 번만 보내야 하는 글');
   await send.click();
   const retry=field(a,'.th-fail button');
   await retry.waitFor({timeout:11000});
   await button(a,'wbOpen',42).click();
   await field(a,'[data-in="th:42"]').waitFor();
   assert.equal(await a.locator('#wd .th-fail button:visible').count(),0);
   assert.equal(await guarded(a),true);
   await session(a).click();
   assert.match(await resume(a,'th:7').textContent(),/전송 실패/);
   await resume(a,'th:7').click();
   await retry.click();
   await wait(()=>posts.length===8,'retry after navigation');
   assert.equal(received.size,2);
   assert(posts.slice(4).every(x=>JSON.stringify(x)===JSON.stringify(posts[4])));
   assert.equal(posts[4].thread,7);
   assert.deepEqual(errors,[]);
   console.log('OK thread retry after navigation, no duplicate work');
   await a.evaluate(()=>window.plopWide.go('memo'));
   await button(a,'quick').click();
   const memo=field(a,'[data-in="memo"]');
   await memo.fill('저장할 글');
   await memo.press('Enter');
   await wait(()=>memoPosts===1,'failed memo');
   await a.waitForTimeout(350);
   assert.equal(await memo.inputValue(),'저장할 글');
   await memo.press('Enter');
   await wait(()=>memoPending,'waiting for response');
   await memo.fill('보내는 동안 쓴 다른 문구');
   await memo.press('Enter');
   await a.waitForTimeout(170);
   assert.equal(memoPosts,2);
   await session(a).click();
   assert.equal(await apply(a).isDisabled(),true);
   memoPending();memoPending=null;
   await a.waitForFunction(()=>!document.querySelector('#wd').shadowRoot.querySelector('.apply-web').disabled);
   await resume(a,'memo').click();
   await a.waitForTimeout(450);
   assert.equal(await memo.inputValue(),'보내는 동안 쓴 다른 문구');
   assert.equal(await a.locator('#wd .qadd .add-media:visible').count(),1);
   assert.deepEqual(errors,[]);
   console.log('OK memo error, repeated Enter, and new input while saving');
   await memo.fill('');
   assert.equal(await guarded(a),false);
   await field(b,'#wb-cancel').click();
   await button(b,'wbOpen',42).click();
   await field(b,'[data-in="th:42"]').fill('모바일 초안');
   await b.evaluate(()=>window.plopWide.go('plop'));
   await field(b,'.drshow').click();
   await b.waitForTimeout(390);
   await b.screenshot({path:shots+'/drawer-320.png'});
   await session(b).click();
   const box=await panel(b).evaluate(e=>[e.scrollWidth<=e.clientWidth+1,e.getBoundingClientRect().right<=innerWidth]);
   assert.deepEqual(box,[true,true]);
   await b.waitForTimeout(330);
   await b.screenshot({path:shots+'/drafts-320.png'});
   await b.keyboard.press('Escape');
   await panel(b).waitFor({state:'hidden'});
   await session(b).click();
   await resume(b,'th:42').click();
   const mobile=field(b,'[data-in="th:42"]');
   assert.equal(await mobile.inputValue(),'모바일 초안');
   assert.equal(await guarded(b),true);
   await mobile.fill('');
   assert.equal(await guarded(b),false);
   await a.evaluate(()=>window.plopWide.go('plop'));
   const home=a.locator('#ta');
   await home.waitFor();
   await home.fill('먼저 작성한 글');
   await a.locator('#attBtn').click();
   const [firstFile]=await Promise.all([a.waitForEvent('filechooser'),field(a,'[data-media=clip]').click()]);
   await firstFile.setFiles({name:'점검.pdf',mimeType:'application/pdf',buffer:Buffer.from('home')});
   await a.locator('#attRow .att-x').first().waitFor();
   holdHome=true;
   const sent=posts.length;
   await a.locator('#send').click();
   await wait(()=>typeof holdHome==='function','pending home request');
   await home.fill('나중에 쓴 글');
   holdHome();holdHome=null;
   await session(a).click();
   await a.waitForFunction(()=>!!document.querySelector('#wd').shadowRoot.querySelector('[data-resume=home]')?.textContent.includes('전송 실패'));
   assert.match(await resume(a,'home').textContent(),/첨부 1개/);
   await resume(a,'home').click();
   assert.equal(await home.inputValue(),'나중에 쓴 글');
   const restore=a.locator('.tk-me-err button.rm:visible').first();
   await restore.click();
   assert.equal(await home.inputValue(),'나중에 쓴 글');
   assert.equal(await restore.count(),1);
   // A second failure must retry the same payload, even with another message in the composer.
   holdHome=true;
   await a.locator('.tk-me-err button:not(.rm):visible').first().click();
   await wait(()=>typeof holdHome==='function','explicit retry');
   assert.deepEqual(posts[sent+1],posts[sent]);
   holdHome();holdHome=null;
   await restore.waitFor();
   assert.equal(await home.inputValue(),'나중에 쓴 글');
   await home.fill('');
   await restore.click();
   assert.equal(await home.inputValue(),'먼저 작성한 글');
   await a.locator('#attRow .att-x').first().waitFor();
   assert.equal(posts.length,sent+2);
   assert.equal(await guarded(a),true);
   console.log('OK home failure isolated from later text, file restored only on explicit action');
   await home.fill('');
   await a.locator('#attRow .att-x').first().click();
   await a.evaluate(()=>window.plopWide.go('workbench'));
   const search=field(a,'[data-in=wbQuery]');
   await search.fill('자료');
   assert.equal(await guarded(a),false,'search text should never block an update');
   await session(a).click();
   await Promise.all([a.waitForEvent('domcontentloaded'),apply(a).click()]);
   assert.equal(roots,3);
   assert.equal(posts.length,10);
   assert.deepEqual(errors,[]);
   console.log('OK keyboard dismissal and resume at 320px, in-flight guard, search excluded, voluntary update once');
 }catch(e){
   console.log(String(e),{roots,events,failures,health,errors,posts:posts.length,saves:saves.length});
   for(const [i,page] of pages.entries())await page.screenshot({path:shots+'/failed-'+i+'.png'}).catch(()=>{});
   throw e;
 }finally{
   for(const s of streams)s.end();
   for(const page of pages) await page.close();
   await browser.close();
 }
})().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>{server.close();server.closeAllConnections()});
