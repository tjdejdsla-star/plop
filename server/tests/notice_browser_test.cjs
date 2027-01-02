// Exercise the embedded production bundle without contacting the real server or sending a push.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const out=fs.mkdtempSync(require('node:os').tmpdir()+'/plop-notice-');
console.log('screens',out);
const delay=ms=>new Promise(resolve=>setTimeout(resolve,ms));
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
 try{
  for(const width of [1440,390,320,768,980,1920]){
   const narrow=width<=900;
   const page=await browser.newPage({viewport:{width,height:860},serviceWorkers:'block',colorScheme:[768,980].includes(width)?'dark':'light',reducedMotion:width===320?'reduce':'no-preference'});
   const errors=[],writes=[];
   page.setDefaultTimeout(4800);
   page.on('pageerror',e=>{errors.push(e.message);console.log('error',e.message.slice(0,200))});
   const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},
                report_level:'mid',notice:{done:'away',problem:'away',news:'away',sound:'all',outside:false,span:'23:00-07:00',hide:false,ai_hook:{claude:{name:'Claude Code',on:true},codex:{name:'Codex',on:false},
                agy:{name:'Antigravity CLI',on:false},future:{on:true}},push:{can_test:true}}};
   const send=()=>page.evaluate(st=>window.stream.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(st)})),state);
   await page.addInitScript(()=>{window.PLOP_API='';localStorage.setItem('plopSetG','look');
     window.EventSource=class extends EventTarget{
       constructor(){super();window.stream=this;queueMicrotask(()=>this.onopen?.())}
       close(){}
     };
   });
   await page.route('**/*',async r=>{
     const u=new URL(r.request().url());
     if(u.origin!=='http://plop.test')return r.abort();
     const k=u.pathname;
     if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
     if(k==='/')return r.fulfill({contentType:'text/html',body:html});
     if(k==='/state')return r.fulfill({json:state});
     if(k==='/permissions')return r.fulfill({json:{
       level:'basic',levels:['basic','manual','auto','super'].map(id=>({id,label:id})),
       modes:[{id:'ask',label:'항상 묻기'}],mode_labels:{ask:'항상 묻기'},
       items:[{id:'files',label:'파일',modes:['ask'],mode:'ask'}]
     }});
     if(k==='/report/level'){
       if(r.request().method()==='POST'){
         const level=r.request().postDataJSON().report_level;
         writes.push('report');
         if(level==='easy')return r.fulfill({status:400,json:{error:'실패'}});
         state.report_level=level;
       }
       return r.fulfill({json:{report_level:state.report_level}});
     }
     if(k==='/notify/ai_hook'){
       const {app,on}=r.request().postDataJSON();
       writes.push(app);
       await delay(350);
       if(app==='agy')return r.fulfill({json:{ok:true}});
       state.notice.ai_hook[app].on=on;
       return r.fulfill({json:state.notice});
     }
     if(k==='/notify/settings'){
       const body=r.request().postDataJSON(), [key]=Object.keys(body);
       writes.push(key);
       if(key==='quiet')return r.fulfill({status:400,json:{error:'시험 실패'}});
       if(key==='outside')return r.fulfill({json:{ok:true}});
       state.notice[key]=body[key];
       const snapshot={...state.notice};
       if(key==='done') await delay(520);
       return r.fulfill({json:snapshot});
     }
     if(k==='/push/test'){writes.push('push');await delay(360);return r.fulfill({json:{ok:true,sent:0}})}
     return r.fulfill({json:k==='/health'?{ok:true,worker:'idle'}:{ok:true}});
   });
   const drawer=s=>page.locator('#wd '+s+':visible').first();
   const choose=async s=>{
     if(narrow){await drawer('.drshow').click(); await page.waitForTimeout(420)}
     await drawer('.dr '+s).click(); await page.waitForTimeout(430);
   };
   const shot=n=>page.screenshot({path:out+'/'+n+'-'+width+'.png'});
   const pick=(key,v)=>page.locator('#wdS [data-k="'+key+'"]'+(v==null?'':'[data-v="'+v+'"]'));
   const check=async s=>page.locator('#wdS '+s).first().waitFor();
   try{
     await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
     await page.waitForFunction(()=>window.stream && document.querySelector("#wd")?.shadowRoot);
     await send();
     await page.waitForTimeout(520);
     await choose('[data-act="legacy"][data-v="set"]');
     if(narrow) await page.locator('#wd .settings-rail [data-v="look"]').click();
     await check('.s3h');await shot('look');
     const report=v=>page.locator('#wdS [data-s3="report"][data-v="'+v+'"]');
     await page.locator('#wdS [data-s3="view"][data-v="expert"]').click();
     await check('[data-s3="view"][data-v="expert"][aria-pressed="true"]');
     assert.equal(await report('mid').getAttribute('aria-pressed'),'true');
     assert.equal(writes.length,0);
     await report('pro').click();
     await check('[data-s3="report"][data-v="pro"][aria-pressed="true"]');
     await report('easy').click();
     await check('.s3n small:has-text("설명 수준을 저장하지 못했어요. 다시 골라 주세요")');
     assert.equal(await report('easy').getAttribute('aria-pressed'),'false');
     assert.equal(await report('pro').getAttribute('aria-pressed'),'true');
     assert.deepEqual(writes.splice(0),['report','report']);
     const category=page.locator('#wd .settings-picker select');
     const settings=async key=>{
       const back=page.locator('#wd .settings-back');
       if(await back.isVisible())await back.click();
       if(await category.isVisible())await category.selectOption(key);
       else await page.locator('#wd .settings-rail [data-v="'+key+'"]').click();
       await page.locator('#wdS[data-g="'+key+'"]').waitFor();
     };
     await settings('noti');
     await check('[data-k="done"][data-v="always"]');await shot('notice');await check('[data-k="news"][data-v="off"]');   // 828: 소식은 끝남과 따로 고른다
     const fits=await page.locator('#wdS').evaluate(w=>[...w.querySelectorAll('button,.s3r,.s3n b')].every(x=>{
       const r=x.getBoundingClientRect();return r.left>=0&&r.right<=innerWidth+1&&x.scrollWidth<=x.clientWidth+1;
     }));
     if(!fits) console.log(await page.locator('#wdS').evaluate(w=>[...w.querySelectorAll('button,.s3r,.s3n b')].filter(x=>{
       const r=x.getBoundingClientRect();return r.left<0||r.right>innerWidth+1||x.scrollWidth>x.clientWidth+1;
     }).map(x=>[x.outerHTML.slice(0,65),x.scrollWidth,x.clientWidth])));
     assert(fits,'overflow');
     const link=k=>'[data-s3=nthook][data-v="'+k+'"]';
     await settings('perm');await check('[data-s3=nthook]');   // 터미널에서 묻는 것은 권한 화면에 있다.
     assert.equal(await page.locator('#wdS [data-s3=nthook]').count(),3);
     await page.locator('#wdS '+link('codex')).evaluate(b=>{const root=b.getRootNode();b.click();root.querySelector('#wdS [data-s3=nthook][data-v=codex]').click()});
     await check(link('codex')+'[aria-disabled=true][aria-checked=false]');
     await check(link('codex')+'[aria-disabled=false][aria-checked=true]');
     await page.locator('#wdS '+link('agy')).click();
     await check(link('agy')+'[aria-disabled=true]');
     await check(link('agy')+'[aria-disabled=false][aria-checked=false]');
     assert.deepEqual(writes.splice(0),['codex','agy']);
     await settings('noti');
     await pick('done','always').click();
     await check('[data-k="done"][aria-disabled="true"][data-v="always"]');
     await pick('done','always').click();
     await pick('sound','ask').click();
     await check('[data-k="sound"][data-v="ask"][aria-pressed="true"]');
     await check('[data-k="done"][aria-disabled="false"][data-v="always"][aria-pressed="true"]');
     assert.equal(await pick('sound','ask').getAttribute('aria-pressed'),'true');
     assert.equal(await page.evaluate(()=>document.activeElement?.dataset.k),'sound');
     state.notice.problem='off';
     await send();
     await check('[data-k="problem"][data-v="off"][aria-pressed="true"]');
     await pick('quiet','00:00-08:00').click();
     await check('.s3n small:has-text("저장을 확인하지")');
     assert.equal(await pick('quiet','23:00-07:00').getAttribute('aria-pressed'),'true');
     await pick('outside').click();
     await page.waitForTimeout(180);
     assert.equal(await pick('outside').getAttribute('aria-checked'),'false');
     const test=page.locator('#wdS [data-s3=testPush]');
     await test.click();await test.click();
     await check('.nt-test:has-text("발송된 알림이 없어요")');
     await shot('failure');
     assert.deepEqual(writes,['done','sound','quiet','outside','push']);
     assert.deepEqual(errors,[]);
     console.log(width,'OK');
   } catch(e) {
     await shot('fail');
     console.log(width,'failed',await page.locator('#wdS').innerText({timeout:500}).catch(()=>''));throw e;
   } finally {await page.close()}
  }
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
