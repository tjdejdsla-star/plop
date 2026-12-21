// Test the production HTML against an isolated in-memory hub. All browser requests are intercepted.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const pageHTML=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=process.env.SHOTS||fs.mkdtempSync(require('node:os').tmpdir()+'/plop-browser-');
console.log('Screenshots',out);
const done=[{id:7,title:'7번 결과',summary:'사진 확인 완료',day:'2026-12-12',at:'12:30'}, {id:41,fresh:true,title:'41번 결과',summary:'모임 확인 완료',day:'2026-12-12',at:'12:15'}];
const threads=[{id:7,title:'모임 자료',project:'모임',phase:'new',end:{job:41,head:'모임 확인 완료'},updated:Date.now()/1000},{id:42,title:'사진 작업',project:'사진',phase:'done',end:{job:7},updated:Date.now()/1000}];
const duplicate={...threads[0],id:77,phase:'done',end:null};
const state={asks:[],jobs:[],done,worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:1,pending:[]}};
const answers={'/state':state,'/inbox':{me:[],new:threads.slice(0,1),count:0},'/projects/cards':{projects:threads.map(t=>({name:t.project,state:'on',threads:t.id===7?[t,duplicate]:[t]}))},'/threads':{threads},'/jobs/41':{job:done[1]},'/jobs/7':{job:done[0]},'/health':{ok:true,worker:'idle'}};
(async()=>{
const wk=process.env.WK;
const browser=wk?await webkit.launch({executablePath:wk,headless:true}):await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const scenario of (process.env.SCENARIO||'drawer,files,folder').split(','))
for(const width of (process.env.WIDTHS||'390,768,1440,320,980,1920').split(',').map(Number)){
 if(scenario==='folder'&&width>900)continue;
 const dark=width===980||width===768;
 const page=await browser.newPage({reducedMotion:width===320?'reduce':'no-preference',colorScheme:dark?'dark':'light',viewport:{width,height:width===320?568:width===768?550:width===844?390:860},hasTouch:width<901,isMobile:width<901,serviceWorkers:'block'}); page.setDefaultTimeout(9500);
 const errors=[], hits=[], writes=[]; const uploads=[]; let rejectOnce=true;
 const rows=threads.map((t,i)=>({...t,engine:i?'local':'codex',model:i?'Qwen':'GPT-5.4',rev:0,draft:'',pinned:false,sub:''}));
 rows.push({...rows[0],id:77,phase:"done"});
 threads[1].pending_app=true;
 rows[1].phase='apply';
 rows[1].sub='아이폰·맥 앱에 넣기를 기다려요';
 const load=async()=>page.locator('#wd [data-act="wbOpen"]:visible').first().waitFor();
 page.on('pageerror',e=>errors.push(e.message.slice(0,120)));
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
   const u=new URL(r.request().url()); if(u.origin!=='http://plop.test')return r.abort();
   const k=u.pathname;hits.push(k);
   if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
   if(r.request().method()==='POST') writes.push(k);
   if(scenario==='folder'){
     if(k==='/health')return r.fulfill({json:{features:{workfolders:1}}});
     if(k==='/permissions')return r.fulfill({json:{level:'basic',levels:['basic','auto','super','manual'].map(id=>({id,label:id}))}});
     if(k==='/workfolders')return r.fulfill({json:{state:'pick',alias:'Apricot',items:[{name:'Apricot',path:'/home/example/Apricot',stamp:'1-2',short:'~/Apricot'}],home:{short:'~/plop'}}});
     rejectOnce=false;
   }
   if(k==='/capture'){uploads.push(r.request().postDataJSON());
     if(rejectOnce){rejectOnce=false;return r.fulfill({status:400,json:{error:'검증용 전송 오류'}});}
     return r.fulfill({json:{ok:true}})}
   if(k==='/workbench') return r.fulfill({json:{version:1,items:rows}});
   if(k==='/workbench/7/draft'){
     const b=r.request().postDataJSON();
     if(rows[0].rev!==b.rev)return r.fulfill({status:409,json:{error:'다른 기기에서 수정했어요'}});
     rows[0].draft=b.text; rows[0].rev++;
     return r.fulfill({json:{text:b.text,rev:rows[0].rev}});
   }
   if(k==='/threads/7/pin'){ rows[0].pinned=r.request().postDataJSON().on;return r.fulfill({json:{ok:true}}); }
   if(k==='/threads/7')return r.fulfill({json:{...threads[0],items:[]}});
   if(k==='/threads')return r.fulfill({json:{threads:threads.filter(t=>t.project===u.searchParams.get("project"))}});
   if(k==='/')return r.fulfill({contentType:'text/html',body:pageHTML});
   if(k==='/events')return r.fulfill({contentType:'text/event-stream',body:'event: state\ndata: '+JSON.stringify(state)+'\n\n'});
   return r.fulfill({json:answers[k]||{ok:true}});
 });
 await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
 try{
 const $=selector=>page.locator('#wd '+selector+':visible').first();
 const button=(a,id)=>$('[data-act="'+a+'"]'+(id?'[data-id="'+id+'"]':''));

 await page.locator('#wd .stg-tools [data-act="talk"]:visible').first().waitFor();
 await page.waitForTimeout(520);
 const menu=$('.media-menu'),plus=page.locator('#attBtn');
 const shot=async n=>page.screenshot({path:out+'/'+n+'-'+width+'.png'});
 const pickFile=async(target,kind,payload)=>{
   await target.click();
   const [chooser]=await Promise.all([page.waitForEvent('filechooser'),$('[data-media='+kind+']').click()]);
   await chooser.setFiles(payload);
 };
 const pdf={name:'자료.pdf',mimeType:'application/pdf',buffer:Buffer.from('test-doc')};
 const thread=async()=>{
   if(width<=900)await $('.drshow').click();
   await $('.dr [data-act="page"][data-v="workbench"]').click();
   await load(); await button('wbOpen',7).click();
   const composer=$('[data-in="th:7"]');
   await composer.waitFor();await page.waitForTimeout(410);await composer.fill('이 사진과 문서를 확인해 줘');
   return composer;
 };
 const waitFor=async n=>page.waitForTimeout(n);
 const keyboard=async n=>page.evaluate(n=>{
   const v=visualViewport;
   Object.defineProperty(v,'height',{value:innerHeight-n,configurable:true});
   v.dispatchEvent(new Event('resize'));
 },n);
 if(scenario==='folder'){
   const input=page.locator('#ta'),perm=page.locator('#wdLv'),picker=page.locator('dialog.folder-picker[open]');
   const msg='Apricot 첫 화면을 고쳐줘';
   const folder=page.locator('#composer .quick-folder'),dock=page.locator('#composer');
   await perm.waitFor({state:'attached'});
   const initial=await dock.boundingBox();
   assert(!await perm.isVisible()&&!await folder.isVisible());
   await input.fill(msg);await perm.waitFor();await waitFor(290);
   const active=await dock.boundingBox(),left=await folder.boundingBox(),right=await perm.boundingBox();
   assert(active.height>=initial.height+35&&left.x<active.x+68&&right.x>left.x+left.width);
   assert(Math.abs(left.y-right.y)<3);
   const kb=width===320?244:width===390?310:width===844?155:203;
   await keyboard(kb);
   const longer='가\n'.repeat(6)+msg;
   await input.fill(longer);
   await waitFor(520);
   const expanded=await dock.boundingBox(),end=page.viewportSize().height-kb;
   assert(expanded.y>=0&&expanded.y+expanded.height<=end+1);
   await folder.click();
   const row=picker.locator('#fp-list button').first();
   await row.waitFor();
   await waitFor(340);
   const panel=await picker.boundingBox(),option=await row.boundingBox(),footer=await picker.locator('footer').boundingBox();
   assert(panel.y>=0&&panel.y+panel.height<=end+1&&Math.abs(panel.x-expanded.x)<2);
   assert(option.y+Math.min(44,option.height)<=footer.y+1,JSON.stringify({width,option,footer}));
   await picker.locator('[data-act=close]').click();
   assert.equal(await input.inputValue(),longer);
   await input.fill(msg);
   await waitFor(300);
   await perm.click();
   await page.locator('#wd .ctx button').filter({hasText:/^Auto$/}).click();
   await page.locator('#send').click();
   await picker.waitFor();
   await shot('cancel');
   assert.equal(uploads.length,0);
   await picker.locator('[data-act=close]').click();
   assert.equal(await input.inputValue(),msg);
   assert(await input.evaluate(t=>t.ownerDocument.activeElement===t));
   assert.equal(await perm.innerText(),'Auto');
   await page.locator('#send').click();
   await picker.locator('[data-act=pick]').click();
   await picker.locator('[data-act=ok]').click();
   await waitFor(600);
   assert.equal(uploads.length,1);
   assert.equal(uploads[0].folder.stamp,'1-2');
   assert.equal(uploads[0].perm,'auto');
   assert.equal(writes.filter(k=>k==='/workfolders').length,3);
   await keyboard(0);
   assert.equal(await perm.textContent(),'Basic');
 }else if(scenario==='drawer'){
 const surface=$('.app');
 const shows=async(el,kb=0)=>{
   const r=await el.boundingBox(), bottom=page.viewportSize().height-kb;
   assert(r && r.x>=0 && r.y>=0 && r.x+r.width<=width+1 && r.y+r.height<=bottom+1,JSON.stringify({r,bottom}));
 };
 const focus=page.locator('#ta');await focus.focus();await shows(focus);
 await keyboard((width===844?155:248));await waitFor(560);
 await shows(focus,(width===844?155:248));await shows(page.locator('#send'),(width===844?155:248));
 await shot('home-keyboard'); await keyboard(0);await waitFor(550);
 if(width<=900){
  const button=$('.drshow');
  const state=()=>surface.evaluate(a=>[a.classList.contains('drov'),a.classList.contains('drag-nav')]);
  if(!wk){
   const cdp=await page.context().newCDPSession(page);
   const finger=(type,x,y=204)=>cdp.send('Input.dispatchTouchEvent',{type:'touch'+type,touchPoints:x===null?[]:[{x,y}]});
   await finger('Start',10); await finger('Move',15,138); await finger('End',null); await waitFor(380);
   assert.deepEqual(await state(),[false,false]);
   await finger('Start',10); await finger('Move',112);await waitFor(40);
   await finger('Cancel',null);await waitFor(390);
   assert.deepEqual(await state(),[false,false]);
   await finger('Start',10);
   for(const x of [32,76,135,207,268]){await finger('Move',x);await waitFor(22)}
   assert.deepEqual(await state(),[false,width!==320]);await shot('touch-during');
   await finger('End',null);await waitFor(400);
   assert.deepEqual(await state(),[true,false]);
   const start=Math.min(306,width-16);
   await finger('Start',start);await finger('Move',start-68);await finger('Move',start-146);
   await finger('Move',start-12);await waitFor(130);await finger('End',null);await waitFor(390);
   assert.deepEqual(await state(),[true,false]);
  }else{await button.tap();await waitFor(420)}
  await shot('touch-open');
  assert.equal(await $('.drx').evaluate(e=>getComputedStyle(e).opacity),'1');
  await shows($('.drx'));
  assert(await $('#mn').evaluate(e=>e.inert));
  assert(await page.locator('#ta').evaluate(e=>!!e.closest('[inert]')));
  if(width<600){
    await page.touchscreen.tap(width-2,178);
    assert.deepEqual(await state(),[true,false]);
  }
  await page.keyboard.press('Escape');await waitFor(390);
  assert.deepEqual(await state(),[false,false]);
  assert(!await $('#mn').evaluate(e=>e.inert));
  assert(await button.evaluate(e=>e.getRootNode().activeElement===e));
  await button.tap();await waitFor(425);
  if(width>=600)await page.touchscreen.tap(width-25,180);
  else await $('.drx').tap();
  await waitFor(390);
  assert.deepEqual(await state(),[false,false]);
 }
 const composer=await thread();
 await composer.focus();await keyboard((width===844?155:248));await waitFor(580);
 await shows(composer,(width===844?155:248));await shows($('.comp .snd'),(width===844?155:248));
 await shot('thread-keyboard');
 await $('.comp .add-media').click();await waitFor(265);await shows(menu,(width===844?155:248));await shot('keyboard-menu');
 await keyboard(0);await waitFor(550);await shows(menu);
 await page.keyboard.press('Escape');await menu.waitFor({state:'hidden'});
 assert.equal(await composer.inputValue(),'이 사진과 문서를 확인해 줘');
 }else{
 const photos=await page.evaluate(()=>['모임 기록','오전 일정','회의 메모'].map((title,n)=>{
   const c=document.createElement('canvas');c.width=840;c.height=560;
   const g=c.getContext('2d');
   g.fillStyle=['#d6e7ed','#f3ded0','#dbe7d4'][n];g.fillRect(0,0,840,560);
   g.fillStyle='#253033';g.font='600 54px system-ui';g.fillText(title,60,116);
   g.font='32px system-ui';g.fillText('0'+(n+1),726,114);
   for(let i=0;i<6;i++){g.fillStyle=i===n+2?'#235a55':'#ffffffa8';g.fillRect(64+i*121,452-(i+1)*42,90,(i+1)*42)}
   return c.toDataURL().split(',')[1];
 }));
 const samples=photos.map((raw,i)=>({name:'자료 '+(i+1)+'.png',mimeType:'image/png',buffer:Buffer.from(raw,'base64')}));
 const docs=Array.from({length:3},(_,i)=>({...pdf,name:'프로젝트 요구사항_'+i+'.pdf'}));
 const review=$('.attachment-review');
 const open=async row=>{
   await row.locator('.inspect').first().click();
   await review.waitFor();await waitFor(260);
   const r=await review.boundingBox();
   assert(r.x>0&&r.x+r.width<=width&&r.y>=0&&r.y+r.height<=page.viewportSize().height);
 };
 const media=page.locator('#attRow');
 await pickFile(plus,'clip',[samples[0],...docs,samples[1],samples[2],pdf]);
 await media.locator('.inspect:enabled').nth(5).waitFor();
 assert.equal(await media.locator('.inspect').count(),6);
 assert(await plus.isDisabled());
 const stripBox=await media.boundingBox();
 assert(stripBox.height<100);
 assert((await page.locator('#send').boundingBox()).y<page.viewportSize().height-32);
 await waitFor(350);await shot('home-files');
 const toastGap=await page.evaluate(()=>document.getElementById('composer').getBoundingClientRect().top-document.getElementById('toast').getBoundingClientRect().bottom);
 assert(toastGap>=8,'Notice touches composer '+toastGap);
 assert((await media.locator('.picked-meta').first().textContent()).includes('PDF'));
 const spill=await media.evaluate(el=>el.scrollWidth-el.clientWidth>2);
 assert.equal(await media.evaluate(el=>el.classList.contains('more-end')),spill);
 const all=media.locator('.inspect');
 await all.first().focus();
 for(let i=0;i<5;i++)await page.keyboard.press('ArrowRight');
 await waitFor(450);
 assert(await all.last().evaluate(e=>e===document.activeElement));
 assert(await media.evaluate(el=>{
   const end=el.querySelector('.picked:last-child .remove-picked').getBoundingClientRect();
   return end.right<=el.getBoundingClientRect().right+1&&!el.classList.contains('more-end');
 }));
 await shot('last-file');
 for(let i=0;i<5;i++)await page.keyboard.press('ArrowLeft');
 await waitFor(400);
 assert(await all.first().evaluate(e=>e===document.activeElement));
 assert(!await media.evaluate(el=>el.classList.contains('more-start')));
 await open(media);
 const over=await review.locator('.review-strip').evaluate(e=>e.scrollWidth-e.clientWidth);
 assert(over<2,'선택한 여섯 장이 한 줄에 맞지 않음 '+over);
 await shot('home-review');
 const current=review.locator('header strong');
 assert.equal(await current.innerText(),'자료 1.png');
 await review.locator('.review-zoom').click();
 assert(await review.locator('.review-body').evaluate(e=>e.scrollWidth>e.clientWidth));
 await review.locator('.review-zoom').click();
 await page.keyboard.press('ArrowRight');
 assert.equal(await current.innerText(),docs[0].name);
 await shot('document');
 await page.keyboard.press('Escape');
 await review.waitFor({state:'hidden'});
 assert.equal(await media.locator('.att-x').count(),6);
 await media.locator('.att-x').first().click();
 assert.equal(await media.locator('.inspect').count(),5);
 assert(!await plus.isDisabled());
 const composer=await thread();
 const tray=$('.draft-media');
 const attach=$('.comp .add-media');
 await pickFile(attach,'clip',[samples[0],docs[0],samples[1],samples[2]]);
 await tray.locator('.inspect:enabled').nth(3).waitFor();
 await waitFor(180);await shot('conversation-files');
 if(width===390)assert(await tray.evaluate(el=>el.scrollWidth<=el.clientWidth+1),'four mixed files should fit');
 await open(tray);
 const image=review.locator('.review-body img');
 const jpeg=()=>image.evaluate(e=>e.src.split(',')[1]);
 const first=await jpeg();
 assert((await image.evaluate(e=>e.naturalWidth))===840);
 const samePicture=await image.elementHandle();
 await review.locator('.toward-end').click();
 assert(await samePicture.evaluate(el=>el.isConnected));
 assert.equal(await current.innerText(),'자료 1.png');
 assert.equal(await jpeg(),first);
 await waitFor(190);await shot('photo-change');
 await page.keyboard.press('Alt+ArrowRight');
 assert.equal(await review.locator('.review-count').innerText(),'3 / 4');
 await review.locator('.review-strip button').last().click();
 assert.equal(await current.innerText(),'자료 3.png');
 await review.locator('.discard-picked').click();
 assert.equal(await current.innerText(),'자료 1.png');
 await review.locator('.review-close').click();await review.waitFor({state:'hidden'});
 assert.equal(await tray.locator('.inspect').count(),3);
 assert.equal(await composer.inputValue(),'이 사진과 문서를 확인해 줘');
 await pickFile(attach,'clip',docs[2]);
 await tray.locator('.inspect:enabled').nth(3).waitFor();
 assert.deepEqual(await tray.locator('.inspect').evaluateAll(els=>els.map(e=>e.title.split(', ')[1])),[docs[0].name,samples[1].name,samples[0].name,docs[2].name]);
 assert.equal(uploads.length,0);
 await $('.comp .snd').click();await waitFor(620);
 assert.equal(uploads.length,1);assert.equal(uploads[0].files.length,4);
 assert.equal(uploads[0].files[2].data,first);
 assert.equal(uploads[0].files[2].name,undefined);
 assert.equal(uploads[0].files[0].name,docs[0].name);
 assert.equal(uploads[0].files[3].name,docs[2].name);
 assert.equal(await tray.locator('.inspect').count(),4);
 await $('.comp .snd').click();await waitFor(640);
 assert.deepEqual(uploads[0],uploads[1]);
 assert.equal(await page.locator('#wd .draft-media .inspect:visible').count(),0);
 assert(!await page.evaluate(()=>JSON.stringify([sessionStorage,localStorage]).includes('프로젝트 요구사항')));
 if(width===390||width===320||width===1440){
   await pickFile(attach,'clip',[...samples,...samples]);
   await tray.locator('.inspect:enabled').nth(5).waitFor();
   await waitFor(300);await shot('six-photos');
   assert.equal(await page.locator('#wd #toast.on[data-receipt]').count(),0,'previous receipt covers new draft');
   if(width>=390)assert(await tray.evaluate(e=>e.scrollWidth<=e.clientWidth+1),'six images should fit');
   await tray.locator('.inspect').last().click();
   await review.waitFor();assert.equal(await review.locator('.review-count').innerText(),'6 / 6');
   await page.keyboard.press('Escape');
   await review.waitFor({state:'hidden'});
   assert.equal(uploads.length,2);
 }
 }
 assert.deepEqual(errors,[]);
 console.log(scenario,width,'OK');
 }catch(e){
   console.error('Failure',scenario,width,String(e).slice(0,1550),errors.slice(0,4),[...new Set(hits)].slice(0,16));
   await page.screenshot({path:out+'/failed-'+width+'.png'});process.exitCode=1;break;
 }finally{await page.close();}
}
}finally{await browser.close();console.log("browser closed")}
})().catch(e=>{console.log(String(e).slice(0,250));process.exitCode=1});
