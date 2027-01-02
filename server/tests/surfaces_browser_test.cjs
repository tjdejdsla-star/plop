// Test the production HTML against an isolated in-memory plop. All browser requests are intercepted.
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
const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK,headless:true}):await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true,args:['--no-first-run','--disable-background-networking']});
try{
for(const width of [390,768,1440,320,980,1920]){
 const dark=width===980||width===768;
 const page=await browser.newPage({reducedMotion:width===320?'reduce':'no-preference',colorScheme:dark?'dark':'light',viewport:{width,height:880},serviceWorkers:'block'}); page.setDefaultTimeout(6000);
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
 async function checkMenuKeys(target){
   await target.focus();await page.keyboard.press('Enter');await menu.waitFor();
   const items=menu.locator('button'), last=await items.count()-1;
   const focused=async i=>assert(await items.nth(i).evaluate(b=>b===b.getRootNode().activeElement));
   await page.keyboard.press('End');await focused(last);
   assert.notEqual(await items.nth(last).evaluate(b=>getComputedStyle(b).outlineStyle),'none');
   await page.keyboard.press('ArrowDown');await focused(0);
   await page.keyboard.press('ArrowUp');await focused(last);
   await page.keyboard.press('Home');await focused(0);
   await page.keyboard.press('ArrowDown');await focused(1);
   await page.keyboard.press('Control+[');await menu.waitFor({state:'hidden'});
   assert(await target.evaluate(b=>b===b.getRootNode().activeElement));
   assert.equal(await target.getAttribute('aria-expanded'),'false');
 }
 await checkMenuKeys(plus);
 await plus.click();await menu.waitFor();
 await page.waitForTimeout(250);await shot('attach');
 const box=await menu.boundingBox();
 assert(box.x>=10 && box.x+box.width<=width-10);
 const homeBox=await page.locator('#composer').boundingBox();
 assert(Math.abs(homeBox.y-box.y-box.height-10)<1.5);
 assert.equal(await menu.locator('button').first().evaluate(b=>getComputedStyle(b).outlineStyle),'none');
 await page.mouse.click(width-10,50);
 await menu.waitFor({state:'hidden'});
 if(width!==390) await plus.click();
 // Open and pause in a single task so that slow CI cannot miss the first animation.
 if(width===390) {
   const change=await plus.evaluate(button=>{
     button.click();
     const n=document.querySelector('#wd').shadowRoot.querySelector('.media-menu');
     const open=n.getAnimations()[0];open.pause();open.currentTime=22;
     const before=Number(getComputedStyle(n).opacity);
     n.dispatchEvent(new Event('cancel',{cancelable:true}));
     return [before,Number(getComputedStyle(n).opacity),n.getAnimations().length];
   });
   assert(change[0]>0 && change[0]<0.99 && Math.abs(change[1]-change[0])<0.05);
   assert.equal(change[2],1);
   await menu.waitFor({state:'hidden'});
   await plus.click();
 }
 await page.keyboard.press('Escape');
 await menu.waitFor({state:'hidden'});
 const pickFile=async(target,kind,payload)=>{
   await target.click();
   const [chooser]=await Promise.all([page.waitForEvent('filechooser'),$('[data-media='+kind+']').click()]);
   await chooser.setFiles(payload);
 };
 const pdf={name:'자료.pdf',mimeType:'application/pdf',buffer:Buffer.from('test-doc')};
 const photo={name:'picture.png',mimeType:'image/png',buffer:Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=','base64')};
 await pickFile(plus,'media',photo);
 await page.locator('#attRow img').first().waitFor();
 await page.locator('#attRow .att-x').first().click();
 if(width<=900) {
    await $('.drshow').click();await page.waitForTimeout(410);
    await shot('drawer');
    const rect=await $('.dr').boundingBox();assert(Math.abs(rect.x)<1); if(width<600) assert(Math.abs(rect.width-width)<1);
    if(width<=900){await $('.dr-more').click();await page.waitForTimeout(420)}
    const fold=$('.dr .tw');
    await fold.click();await page.waitForTimeout(470);
    assert.equal(await $('.app').evaluate(e=>e.classList.contains('drov')),true);
    assert.equal(await fold.getAttribute('aria-expanded'),'true');
    await shot('fold');
    const child=await $('.dr .sub .sub.open .go').boundingBox(),parent=await fold.boundingBox();
    assert(child.y>=parent.y+parent.height-1 && child.height>=44);
    const info=await page.locator('#wd .dr .sub.open .dr-stamp').allTextContents();
    assert.deepEqual(info,['#7','#77']);
    assert.equal(await $('.dr .drx').getAttribute('aria-label'),'사이드바 닫기');
    await page.keyboard.press('Escape');await page.waitForTimeout(410);
    assert.equal(await $('.app').evaluate(e=>e.classList.contains('drov')),false);
    await $('.drshow').click();
 }
 await $('.dr [data-act="page"][data-v="workbench"]').click();
 await load();await page.waitForTimeout(500);
 const checkFilters=async()=>{
   const bounds=await $('.wb-tabs').evaluate(row=>{
     const b=row.getBoundingClientRect();
     const shown=[...row.children].filter(x=>x.offsetWidth);
     return shown.length>=3 && shown.every(x=>{const r=x.getBoundingClientRect();return r.left>=b.left-1&&r.right<=b.right+1&&x.scrollWidth<=x.clientWidth+1});
   });
   assert(bounds,'작업실 필터의 글과 개수가 잘렸어요');
   const bar=$('.wb-tabs');
   const missing=await bar.evaluate(e=>[...e.querySelectorAll('[data-v]')].filter(b=>!b.offsetWidth&&b.querySelector('span').textContent).map(b=>b.firstChild.textContent));
   // 반영 대기를 포함한 여덟 가지를 각각 한 번씩 확인한다.
   const keys=await bar.locator('button[data-v]').evaluateAll(bs=>bs.map(b=>b.dataset.v).sort());
   assert.deepEqual(keys,['all','apply','done','later','me','new','paused','pin','run']);
   {
     await button('wbMore').click();
     const choices=page.locator('#wd #ctx.wb-menu button:visible');
     await $('#ctx.wb-menu').evaluate(menu=>Promise.all(menu.getAnimations().map(a=>a.finished)));
     assert.deepEqual(await choices.evaluateAll(nodes=>nodes.map(b=>b.firstChild.textContent.trim())),[...missing,...width>900?['최근 활동순','이름순','프로젝트순']:['새로고침']]);
     assert(await choices.evaluateAll(nodes=>nodes.every(b=>{const r=b.getBoundingClientRect();return r.left>=0 && r.right<=innerWidth+1 && r.bottom<=innerHeight+1 && r.height>=44})),'필터 선택 영역');
     await page.keyboard.press('Escape');
     assert(await button('wbMore').evaluate(el=>el===el.getRootNode().activeElement),'필터 초점 복원');
   }
 };
 await checkFilters();
 assert.equal(await button('wbOpen',7).locator('.wb-tag').textContent(),'#7');
 assert.equal(await button('wbOpen',77).locator('.wb-tag').textContent(),'#77');
 assert.notEqual(await button('wbOpen',77).locator('time').textContent(),'#77');
 await shot('workbench');
 await button('wbOpen',7).click();
 const composer=$('[data-in="th:7"]');
 await composer.waitFor();await page.waitForTimeout(500);await composer.fill('점검 초안');
 await checkMenuKeys($('.comp .add-media'));
 assert.equal(await composer.inputValue(),'점검 초안');
 await pickFile($('.comp .add-media'),'clip',[pdf,photo]);
 await $('.draft-media img').waitFor();
 assert.equal(await page.locator('#wd .draft-media .remove-picked:visible').count(),2);
 if(await page.locator('#wd #mn').evaluate(e=>e.clientWidth>=760) && width>900)await checkFilters();
 await shot('draft');
 await page.locator('#wd .draft-media .remove-picked:visible').first().click();
 assert.equal(await page.locator('#wd .draft-media .remove-picked:visible').count(),1);
 assert.equal(await composer.inputValue(),'점검 초안');
 assert(!writes.some(k=>k==='/capture'));
 await $('.comp .snd').click();
 await page.waitForTimeout(700);
 assert.equal(uploads.length,1);
 assert.equal(await composer.inputValue(),'점검 초안');
 assert.equal(await page.locator('#wd .draft-media .remove-picked:visible').count(),1);
 await $('.comp .snd').click();
 await page.waitForTimeout(560);
 assert.equal(uploads.length,2);
 assert.equal(await page.locator('#wd .draft-media .remove-picked:visible').count(),0);
 assert.equal(await composer.inputValue(),'');
 assert.equal(uploads[0].thread,7); assert.equal(uploads[0].files.length,1);
 assert.equal(uploads[0].files[0].type,photo.mimeType);
 assert.equal(uploads[0].files[0].data,photo.buffer.toString('base64'));
 assert.deepEqual(errors,[]);
 console.log(width,'OK');
 }catch(e){
   console.error('Failure',width,String(e).slice(0,1550),errors.slice(0,4),[...new Set(hits)].slice(0,16));
   await page.screenshot({path:out+'/failed-'+width+'.png'});process.exitCode=1;break;
 }finally{await page.close();}
}
}finally{await browser.close()}
})().catch(e=>{console.log(String(e).slice(0,250));process.exitCode=1});
