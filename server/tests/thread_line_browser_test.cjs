// 같은 일을 이어 시킨 두 차례와 새 결과, 물음이 섞여도 읽던 줄을 지킨다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const root=process.env.PLOP_ROOT||__dirname+'/..';
const html=fs.readFileSync(process.env.PLOP_HTML||root+'/web/index.html','utf8');
const photo=Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+a8WQAAAAASUVORK5CYII=','base64');
const said=i=>({kind:'talk',who:i%2?'me':'plop',id:i,done:true,at:1792039500+i,text:'일정 '+i+'번에 맞춰 사진과 안내 문구를 정리했어요.'});
/* 스레드 하나를 연 화면. more 에 넣고 sync 하면 새 소식이 온 것과 같다 */
async function stage(browser,width,{dark,asked=[],card,seen,height=844,steps=2,to='thread:7',lang='ko',hasTouch=false,waiting,now,tools=false,unlisted=false}){
 const page=await browser.newPage({viewport:{width,height},hasTouch,colorScheme:dark?'dark':'light',reducedMotion:dark?'reduce':'no-preference',serviceWorkers:'block'});
 page.setDefaultTimeout(6000);
 const errors=[],posts=[],sent={},wide=width>900;
 page.on('pageerror',e=>errors.push(e.message));
 const ref=i=>'ask:'+i;
 const ask=id=>({id,thread:7,title:'확인 '+id,job:{id:21},card:{kind:'ask',ref:ref(id),text:'확인 '+id,acts:[{id:'allow',label:'허용',call:{path:'/ask/'+id,body:{allow:true}}}],...card}});
 let asks=asked.map(ask);
 const more=[];
 const row=()=>({id:7,job:21,end:{job:20},title:'가을 여행',project:'모임',state:'',phase:asks.length?'me':'run',need:asks[0]?.card,updated:1792039574+more.length});
 const stopped=()=>posts.filter(k=>k.startsWith('/jobs/21/')).at(-1)==='/jobs/21/pause';
 const state=()=>({worker:'idle',jobs:[],asks,paused_jobs:stopped()?[21]:[],done:[{id:20,title:'가을 여행',status:'done',updated:more.length}],msgs:[],mine:[],today:[],agents:[],inbox:{count:asks.length,pending:asks.length?[row()]:[]},talk:[]});
 const result=(round,at)=>({kind:'result',job:20,latest:round===3,round,at:1792039500+at,t:'여행 '+round,head:'여행 '+round+'을 정리했어요.',fresh:round>1&&!seen,show:[{kind:'image',name:'사진'+round+'.png',url:'/done/20/round/'+round+'/image/0'}]});
 const rows=(lo,n)=>Array.from({length:n},(_,i)=>said(i+lo));
 const items=()=>[...rows(1,4),result(1,5),...rows(6,15),result(2,21),...rows(22,16),result(3,38),...rows(39,17),
  ...[21,22].map(job=>({kind:'step',s:'r',job,round:1,t:'일 '+job,ai:now?'codex':undefined,now:now||(more.length&&job===21?'교정 중':'준비 중 '+job),at:now?Date.now()/1000-480:1792039560+job,
   plan:steps===0?[]:[{t:'자료 확인',s:'d'},{t:'문구 교정',s:job===21?'c':'w'},...Array.from({length:steps-2},(_,i)=>({t:'남은 단계 '+(i+1),s:'w'}))],
   ...(steps>2&&job===21&&stopped()?{s:'w',lines:[{id:'hold',state:'off',text:'멈춰 뒀어요.',acts:[{id:'resume',label:'이어서 하기',main:true,call:{path:'/jobs/21/resume',body:{}}}]}]}:{})})),...more];
 await page.addInitScript(require(root+'/tests/stream_fixture.cjs'),state());
 await page.route('**/*',r=>{
   const u=new URL(r.request().url()),k=u.pathname;
   if(u.origin!=='http://plop.test')return r.abort();
   if(k==='/')return r.fulfill({contentType:'text/html',body:html});
   // 완료 소식이 먼저 오고 최근 목록에는 없는 대화. 일 번호로 찾을 때만 돌려준다.
   if(unlisted&&k==='/threads')return r.fulfill({json:{threads:u.searchParams.get('job')==='20'?[row()]:[]}});
   if(k==='/app.js'&&process.env.PLOP_JS)return r.fulfill({path:process.env.PLOP_JS,contentType:'text/javascript'});
   if(k==='/late.png')return setTimeout(()=>r.fulfill({contentType:'image/png',body:photo}).catch(()=>{}),1300);
   if(tools&&k==='/health')return r.fulfill({json:{features:{workfolders:1}}});
   if(tools&&k==='/permissions')return r.fulfill({json:{level:'basic',levels:[{id:'basic',label:'기본'}]}});
   if(k==='/i18n/en.json')return r.fulfill({path:root+'/locales/en.json'});
   if(k.startsWith('/done/20/round/'))return k.includes('/round/3/')?r.fulfill({status:404,body:''}):r.fulfill({contentType:'image/png',body:photo});
   if(/^\/(fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(root+'/web'+k))return r.fulfill({path:root+'/web'+k});
   if(r.request().method()==='POST'){
     posts.push(k);sent[k]=r.request().postDataJSON();
     if(k.startsWith('/ask/'))asks=asks.filter(a=>'/ask/'+a.id!==k);
     if(k==='/ask/42')more.push({kind:'answer',q:'확인 42',chose:'허용',ref:'ask:42',at:1792039600});
     return r.fulfill({json:{ok:true}});
   }
   const data={'/state':state(),'/threads':{threads:[row()]},'/threads/7':{...row(),cards:3,steps:[],links:[],items:waiting?[said(1),waiting]:items()},'/projects/cards':{projects:[]},'/inbox':{me:asks.length?[row()]:[],new:[],count:asks.length}};
   if(waiting)data['/jobs/21']={job:{id:21,title:waiting.t,status:'waiting'}};
   data['/desktop']={version:1,items:[row()],projects:[{name:'모임',count:1}],assignmentLimit:4};
   return r.fulfill({json:data[k]||{}});
 });
 const sync=()=>page.evaluate(s=>events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state());
 const visible=s=>page.locator(s+':visible').first();
 const line=visible('.thread-line'), log=visible(wide?'#log':'.th-bd'),history=visible('.thread-results button');
 const click=a=>visible('[data-line="'+a+'"]').click();
 const wait=ms=>page.waitForTimeout(ms);
 await page.goto('http://plop.test/?lang='+lang+'#open='+to,{waitUntil:'domcontentloaded'});
 await line.waitFor();await wait(650);
 const geometry=async()=>{
  // 펼치는 중에는 매 순간 높이가 다르므로 세 영역을 같은 프레임에서 잰다.
  const [a,b,c]=await line.evaluate((el,wide)=>{
    const root=wide?el.getRootNode():el.closest('.th-pg');
    return [root.querySelector(wide?'#log':'.th-bd'),el,root.querySelector(wide?'#composer':'.comp')]
      .map(n=>n.getBoundingClientRect().toJSON());
  },wide);
  assert(a.y+a.height<=b.y+1&&b.y+b.height<=c.y+1&&c.y+c.height<=page.viewportSize().height+1,JSON.stringify({a,b,c}));
  assert(await line.evaluate(n=>n.scrollWidth<=n.clientWidth+1));
 };
 const top=()=>log.evaluate(n=>n.scrollTop);
 const below=()=>log.evaluate(n=>n.scrollHeight-n.clientHeight-n.scrollTop);
 // 스크롤 이벤트와 그 다음 프레임의 읽던 줄 기록이 끝난 뒤 새 소식을 보낸다.
 const scrollLog=y=>log.evaluate(async(box,y)=>{
   box.scrollTop=y??box.scrollHeight;
   await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
 },y);
 const land=async(n,job=20)=>{
  const selector='[data-card="result:'+job+':'+n+'"]';
  const box=await log.elementHandle(),root=await visible(wide?'#messages':'.wd-th').elementHandle();
  // 알림에서 다시 들어오면 같은 카드가 이미 보인다. 이동한 뒤 같은 프레임에서 두 위치를 잰다.
  await page.waitForFunction(({root,box,selector})=>{
    const card=root.querySelector(selector);
    return card?.offsetHeight&&Math.abs(card.getBoundingClientRect().top-box.getBoundingClientRect().top-16)<3;
  },{root,box,selector});
  const diff=await visible(selector).evaluate((card,box)=>card.getBoundingClientRect().top-box.getBoundingClientRect().top,box);
  assert(Math.abs(diff-16)<3,'도착 '+job+' '+n+' '+diff);
 };
 const close=async()=>{assert.deepEqual(errors,[]);await page.close()};
 return {page,wide,posts,sent,more,sync,question:(id,body)=>asks.unshift({...ask(id),card:{...ask(id).card,...body}}),visible,line,log,history,click,wait,geometry,top,below,scrollLog,land,close};
}
const pdf={name:'꽃 시장 일정표.pdf',mimeType:'application/pdf',buffer:Buffer.from('%PDF-1.4\n%%EOF')};
async function attach(page,wide,files=pdf){
 if(wide){
   await page.locator('#upload').setInputFiles(files);
   await page.locator('#attached [data-do=remove-file]').first().waitFor();
 }else{
   await page.locator('.th-pg .add-media:visible').click();
   const [chooser]=await Promise.all([page.waitForEvent('filechooser'),page.locator('[data-media=clip]:visible').click()]);
   await chooser.setFiles(files);
   await page.locator('.th-pg .draft-media .inspect:enabled').last().waitFor();
 }
}
async function noticeAndPaste(browser,width){
 const at=await stage(browser,width,{seen:true,hasTouch:width<=900});
 const {page,wide,visible,more,sync,close}=at;
 const title='다음 달 전시 초대장 인쇄 일정과 작품 목록, 가족 초청 행사 안내';
 more.push({...said(80),lead:{say:'['+title+'](plop:thread/9) 스레드에서 열어요.',body:'안내문을 다듬었어요.'}});
 await sync();
 const chip=visible('.has-lead .rt-th');
 await chip.waitFor();
 const metrics=await chip.evaluate(el=>{
  const p=el.parentElement;
  return [el.textContent,Math.round(p.nextElementSibling.getBoundingClientRect().top-p.getBoundingClientRect().bottom),
    el.offsetWidth<=280, p.scrollWidth<=p.clientWidth+1];
 });
 assert.deepEqual(metrics,[title,8,true,true],'긴 스레드 이름과 본문 간격 '+width);
 const field=visible(wide?'#entry':'.th-pg .comp textarea');
 await field.focus();
 const took=await field.evaluate((el,img)=>{
  function paste(text,addImage=true,table=false){
   const data=new DataTransfer();
   if(addImage)data.items.add(new File([Uint8Array.from(atob(img),c=>c.charCodeAt(0))],'image.png',{type:'image/png'}));
   data.setData('text/plain',text);
   if(table)data.setData('text/html','<table><tr><td>표</td></tr></table>');
   const e=new ClipboardEvent('paste',{clipboardData:data,bubbles:true,composed:true,cancelable:true});
   el.dispatchEvent(e);
   return e.defaultPrevented;
  }
  const name='C:\\Users\\me\\사진 앨범\\전시.jpg';
  return [paste('사진을 올릴게요'),paste(name,false),paste(name,true,true),
      paste('위치는 '+name),paste('"'+name+'"'),paste('\\\\server\\photos\\전시 기념.png')];
 },photo.toString('base64'));
 assert.deepEqual(took,[false,false,false,false,true,true]);
 const files=page.locator(wide?'#attached [data-do=remove-file]':'.th-pg .draft-media .inspect:enabled');
 await files.nth(1).waitFor();
 assert.equal(await files.count(),2);
 assert.equal(await field.inputValue(),'');
 await close();
}
async function preparing(browser,width){
 const waiting={kind:'step',job:21,round:1,s:'w',t:'꽃 시장 가는 길',ai:'claude',now:'준비하는 중',plan:[]};
 const phone=width<=640;
 const {page,line,geometry,close,wait,wide,visible,log}=await stage(browser,width,{waiting,dark:width===320,hasTouch:phone});
 const main=line.locator('.line-main');
 if(phone)await main.tap();else await main.press('Enter');
 const job=line.locator('[data-rc=job]');
 await job.waitFor();
 await line.evaluate(el=>Promise.all(el.getAnimations().map(a=>a.finished)));
 await geometry();
 assert.equal(await line.locator('[data-rc=fold]').count(),0);
 const check=async()=>{
   const [box,lead,info,detail]=await Promise.all([line,line.locator('.rc-lead'),line.locator('.rc-top>:first-child'),job].map(n=>n.boundingBox()));
   const size=width+'x'+page.viewportSize().height;
   assert(Math.abs(box.y+box.height-1-lead.y-lead.height-16)<1,size+' 진행 글 아래 여백');
   assert(await line.locator('.line-body').evaluate(n=>n.scrollHeight<=n.clientHeight+1),size+' 진행 줄 잘림');
   assert(Math.abs(box.x+box.width-1-detail.x-detail.width-8)<1,'자세히 보기 오른쪽 여백');
   assert(info.x+info.width<=detail.x||info.y+info.height<=detail.y);
   assert(detail.height>=(phone?44:32)&&detail.y+detail.height<=lead.y);
   assert(await job.evaluate(n=>n.scrollWidth<=n.clientWidth+1));
   assert.equal(await line.locator('.tc-title').evaluate(n=>getComputedStyle(n).fontSize),phone?'16px':'15px');
 };
 await check();
 // 작성 중 높이가 줄어도 진행 줄을 굴리지 않고 본다. 다시 키우면 긴 답장도 그대로 남는다.
 const input=visible(wide?'#entry':'.th-pg [data-in="th:7"]');
 const reply=Array.from({length:6},(_,i)=>'답장 '+(i+1)).join('\n');
 const resize=async height=>{
   await page.setViewportSize({width,height});await wait(180);
   await geometry();await check();
   const field=await input.boundingBox(),box=await line.boundingBox();
   assert(field.y>=box.y+box.height&&field.y+field.height<=height&&field.height>=26);
   if(height>=430)assert((await log.boundingBox()).height>=79);
 };
 await resize(430);
 await resize(568);await input.fill(reply);await wait(120);await check();await geometry();
 for(const height of [430,390,320,430])await resize(height);
 const tray=page.locator(wide?'#attached':'.th-pg .draft-media').first();
 await attach(page,wide);
 await check();await geometry();
 const files=await tray.boundingBox(),field=await input.boundingBox();
 assert(files.height>=32&&files.y+files.height<=field.y&&field.height>=26);
 await tray.locator(wide?'[data-do=remove-file]':'.remove-picked').click();
 await resize(844);
 assert.equal(await input.inputValue(),reply);
 await input.fill('');
 await line.locator('.rc-still').evaluate(n=>n.lastElementChild.textContent='Waiting for another task to finish');
 await job.evaluate(n=>n.firstChild.textContent='View details');
 await check();
 const opened=page.waitForRequest(r=>new URL(r.url()).pathname==='/jobs/21');
 if(phone)await job.tap();else await job.click();
 await opened;await close();
 console.log('통과',width,'준비 문구와 자세히 보기');
}
// 다른 일로 가는 단추가 있을 때도 파일과 단계가 진행 문구를 덮지 않는다.
async function compact(browser,width,steps){
 const now=steps?'꽃 시장 근처에서 아침 일찍 문을 여는 가게를 찾고 있어요':'준비하는 중';
 const {page,wide,line,click,wait,geometry,close}=await stage(browser,width,{steps,now,seen:true,height:steps?844:390});
 await click('list');await click('step:21:1');await wait(350);
 const tray=page.locator(wide?'#attached':'.th-pg .draft-media').first();
 const input=page.locator(wide?'#entry':'.th-pg [data-in="th:7"]').first();
 const heights=steps?[844,568,640,320,390,320]:[390,320];
 for(const height of heights){
   if(height===390){
     await attach(page,wide);
     await input.fill(Array.from({length:6},(_,i)=>'답장 '+(i+1)).join('\n'));
   }
   await page.setViewportSize({width,height});await wait(150);await geometry();
   if(await tray.isVisible()){
     const [f,t,s,c]=await Promise.all([tray,input,page.locator(wide?'#composer .send:visible':'.th-pg .snd:visible'),line].map(x=>x.boundingBox()));
     const why=JSON.stringify({width,height,f,t,s,c});
     assert(f.height>=32&&t.height>=26&&t.width>=64&&(f.y+f.height<=t.y+1||f.x+f.width<=t.x+1),why);
     assert(c.x>=0&&c.x+c.width<=width&&s.x+s.width<=c.x+c.width&&s.y+s.height<=height,why);
   }
   const state=await line.evaluate(el=>{
     const body=el.querySelector('.line-body'),lead=el.querySelector('.rc-lead');
     const box=body.getBoundingClientRect(),r=lead.getBoundingClientRect();
     const size=getComputedStyle(lead.querySelector('.tc-title')||lead).fontSize;
     const hits=[...el.querySelectorAll('[data-rc=job],.line-acts button')].every(n=>{
       const b=n.getBoundingClientRect();
       return [b.top+2,b.bottom-2].every(y=>n.contains(n.getRootNode().elementFromPoint(b.left+b.width/2,y)));
     });
     const gap=box.bottom-r.bottom,over=body.scrollHeight-body.clientHeight;
     const list=el.querySelector('.rc-fold>div'),time=el.querySelector('[data-rc-since]');
     const dot=time.getBoundingClientRect().left+parseFloat(getComputedStyle(time,'::before').marginLeft)-r.left;
     let last=true,scroll=0;
     if(list){
       const way=el.querySelector('.rc-way');
       way.scrollTop=way.scrollHeight;
       list.scrollTop=list.scrollHeight;
       scroll=list.scrollTop;
       const row=list.querySelector('li:last-child').getBoundingClientRect();
       last=row.top>=Math.max(list.getBoundingClientRect().top,way.getBoundingClientRect().top)-1
         &&row.bottom<=Math.min(list.getBoundingClientRect().bottom,way.getBoundingClientRect().bottom)+1;
       way.scrollTop=0;
     }
     body.scrollTop=body.scrollHeight;
     return {size,hits,gap,over,dot,last,scroll,end:box.bottom-lead.getBoundingClientRect().bottom,wide:body.scrollWidth-body.clientWidth};
   });
   const why=width+'×'+height+' '+steps+'단계 '+JSON.stringify(state);
   assert.equal(state.size,'19px',why);
   assert(state.hits&&state.wide<=1&&Math.abs(state.end-16)<1,why);
   assert(state.over<=1&&Math.abs(state.gap-16)<1,why);
   if(steps){
     assert(state.last&&state.dot>=-0.5,why);
     if(width<=360&&height<844)assert(state.scroll>0&&state.dot<0.5,why);
   }
 }
 if(steps){
   const arrow=await line.locator('[data-rc=fold]').evaluate(n=>{
     const a=n.querySelector('svg').getBoundingClientRect(),b=n.getBoundingClientRect();
     return Math.abs(a.top+a.height/2-b.top-b.height/2);
   });
   assert(arrow<1,'접기 표시가 혼자 다음 줄로 내려갔어요');
   await click('list');await wait(300);
   assert.equal(await line.locator('.line-body').evaluate(n=>n.scrollTop),0);
   await click('step:22:1');await wait(300);
   assert.equal(await line.locator('.line-body').evaluate(n=>n.scrollTop),0);
 }
 await close();console.log('통과',width,steps?'여러 단계와 긴 문구':'답장 첨부와 준비 문구');
}
// 파일이 보이는 것만으로는 답장 칸이 16px로 줄거나 포커스 때 면 전체가 밀리는 문제를 못 잡는다.
async function fileReply(browser,tools){
 const now='꽃 시장 근처에서 아침 일찍 문을 여는 가게를 찾고 있어요';
 const {page,visible,click,line,wait,close,sent}=await stage(browser,390,{now,tools,hasTouch:true,height:390,steps:4,seen:true});
 await click('list');await click('step:21:1');await wait(350);
 const comp=visible('.th-pg .comp'),field=comp.locator('textarea');
 const check=async()=>{
   const errors=await comp.evaluate(el=>{
     const rect=n=>n.getBoundingClientRect(),box=rect(el),line=el.previousElementSibling;
     const l=rect(line),lead=rect(line.querySelector('.rc-lead')),body=rect(line.querySelector('.line-body'));
     const bad=[];
     if(l.left<0||l.right>innerWidth||Math.abs(l.left-box.left)>1||Math.abs(l.right-box.right)>1||
        box.bottom>innerHeight||Math.abs(body.bottom-lead.bottom-16)>1)bad.push({l,box,body,lead});
     for(const n of el.querySelectorAll('.draft-media,textarea,.snd,.add-media,.quick-folder,.lvb')){
       if(getComputedStyle(n).visibility==='hidden')continue;
       const b=rect(n);
       if(b.left<box.left-1||b.right>box.right+1||b.top<box.top-1||b.bottom>box.bottom+1||
          (n.matches('textarea')&&(b.width<64||b.height<26))||
          !n.contains(n.getRootNode().elementFromPoint(b.left+b.width/2,b.top+b.height/2)))bad.push([n.className||n.tagName,b]);
     }
     return bad;
   });
   assert.deepEqual(errors,[],JSON.stringify({tools,size:page.viewportSize(),errors}));
 };
 await attach(page,false);await wait(320);await check();
 const reply=Array.from({length:6},(_,i)=>'답장 '+(i+1)).join('\n');
 await field.tap();await field.fill(reply);
 if(tools)await comp.locator('.quick-folder').waitFor();
 for(const [width,height] of [[390,390],[320,320],[360,360],[568,320],[600,400],[640,360],[844,390],[900,400],[390,401],[390,481],[390,521],[320,568]]){
   await page.setViewportSize({width,height});await wait(320);await check();
 }
 await page.setViewportSize({width:390,height:390});await wait(320);
 await comp.locator('.remove-picked').tap();
 await attach(page,false,[pdf,{...pdf,name:'긴 이름의 자료'.repeat(20)+'.pdf'}]);
 await field.tap();await wait(320);await check();
 await Promise.all([page.waitForResponse(r=>r.url().endsWith('/capture')),comp.locator('.snd').tap()]);
 assert.equal(sent['/capture'].files.length,2);
 assert(sent['/capture'].text.startsWith(reply));
 await close();console.log('통과',tools?'폴더 단추 있음':'기본 입력창','낮은 화면의 파일 첨부와 여섯 줄 답장 보내기');
}
async function run(browser,width,asking){
 const at=await stage(browser,width,asking?{dark:true,asked:[41,42],to:'ask:42'}:{});
 const {page,wide,posts,more,sync,visible,line,history,click,wait,geometry,top,below,land}=at;
 assert.equal(await page.locator((wide?'#messages':'.wd-th')+' .rc-step').count(),0);
 assert.equal(await page.locator('.thread-line:visible').count(),1);
 await geometry();
 if(asking){
   assert.equal(await line.locator('[data-ref="ask:42"]').count(),1,await line.innerText());
   assert(await below()<3,'물음을 골라 들어왔는데 결과로 갔어요');
   assert.equal(await line.locator('[data-ref="ask:41"]').count(),0);
   await at.scrollLog(90);
   await line.locator('[data-tc^="act:"]').first().click();
   await page.locator('.tc-chose:visible').filter({hasText:'허용'}).waitFor();
   await wait(700);await sync();
   await line.locator('[data-ref="ask:41"]').waitFor();
   assert(posts.includes('/ask/42'));
   await click('list');await geometry();await click('question:ask:41');
   assert(Math.abs(await top()-90)<3);
 }else{
   await land(2);
   // 마우스를 올린 면은 큰 모서리와 가름줄에서 떨어져 있고, 누르는 자리는 줄 높이 그대로다.
   const head=line.locator('.line-main');
   await head.hover();
   assert.deepEqual(await head.evaluate(n=>{const f=getComputedStyle(n,'::before'),clear='rgba(0, 0, 0, 0)';return [f.top,f.bottom,getComputedStyle(n).backgroundColor===clear,f.backgroundColor!==clear]}),['4px','4px',true,true]);
   assert((await head.boundingBox()).height>=(wide?36:44));
   await click('result:20:3');await land(3);
   await visible('.rc-pics button:disabled').waitFor();
   assert.match(await visible('.rc-pics button:disabled').innerText(),/원본 사진이 없어요/);
   await history.click();await click('result:20:1');await land(1);
   assert(await visible('[data-card="result:20:1"] img').evaluate(n=>n.complete&&n.naturalWidth>0));
   const y=await top();
   const input=visible(wide?'#entry':'.th-pg [data-in="th:7"]');
   await input.fill('답장 쓰는 중');
   more.push({kind:'answer',q:'시안 고르기',chose:'가운데',t:'시안 고르기 · 가운데',at:1792039599},said(100));await sync();
   await line.getByText('교정 중').waitFor({timeout:12000});
   assert.equal(await visible('.tc-chose b').innerText(),'가운데');
   assert(Math.abs(await top()-y)<3,'읽던 줄이 움직였어요');
   await click('list');await geometry();
   assert.equal(await line.locator('[data-line="step:21:1"] small').innerText(),'2 / 2');
   assert.equal(await line.locator('[data-line="step:22:1"] small').innerText(),'하는 중');
   await click('step:21:1');await geometry();
   assert.equal(await input.inputValue(),'답장 쓰는 중');
   assert(Math.abs(await top()-y)<3);
   // 눌러 연 일은 단계까지 보이고, 직접 접은 뒤에는 새 소식이 와도, 다시 열어도 접혀 있다.
   const fold=line.locator('.rc-step [data-rc=fold]'),folded=async say=>assert.equal(await fold.getAttribute('aria-expanded'),'false',say);
   assert.equal(await fold.getAttribute('aria-expanded'),'true');
   await fold.click();await wait(320);await sync();await wait(320);await folded('새 소식에 다시 펼쳐졌어요');
   await click('list');await click('step:22:1');
   assert.equal(await fold.getAttribute('aria-expanded'),'true','다른 일은 처음 열 때 펼쳐져야 해요');
   await click('list');await click('step:21:1');await folded('접어 둔 일이 다시 펼쳐졌어요');
   await click('pause:21');await wait(400);
   assert.deepEqual(posts.filter(k=>k.endsWith('/pause')),['/jobs/21/pause']);
   await click('resume:21');await wait(350);
   assert.deepEqual(posts.filter(k=>k.endsWith('/resume')),['/jobs/21/resume']);
   await page.keyboard.press('Escape');
   await line.locator('[data-line="list"]').waitFor();
   assert.equal(await input.inputValue(),'답장 쓰는 중');
   await input.fill('');
   await at.scrollLog();
   if(wide){await visible('.send[data-do="work-stop"]').click();await line.locator('[data-line="step:22:1"]').waitFor()}
   else await click('list');
   await geometry();await wait(250);
   assert(await below()<3);
 }
 await at.close();
 console.log('통과',width,asking?'물음 알림과 다음 물음':'결과 이동, 사진, 읽던 줄, 답장, 멈추기와 이어 하기');
}
/* 긴 결과. 처음이 맨 위에 오고도 끝이 화면 아래로 남는다 */
const long=job=>({kind:'result',job,latest:true,round:1,at:1792039700+job,t:'긴 결과 '+job,head:'긴 결과 '+job+'을 정리했어요.',fresh:true,
 blocks:Array.from({length:30},(_,i)=>({t:'p',text:(i+1)+'일째는 바닷가를 걸어요.'}))});
/* 새 결과가 온 자리: 맨 아래를 보고 있으면 그 처음부터, 위를 읽고 있으면 그대로. 그 뒤로도 끌고 가지 않는다 */
async function arrive(browser,width){
 const at=await stage(browser,width,{seen:true}),{more,sync,line,wait,top,below,land}=at;
 assert(await below()<3,'다 본 대화는 맨 아래부터 보여야 해요');
 more.push(long(31));await sync();
 await at.visible('[data-card="result:31:1"]').waitFor();
 await land(1,31);
 assert.equal(await line.getByText('새 결과').count(),0,'보여 준 결과가 새 결과로 남았어요');
 await at.scrollLog(120);
 more.push(long(32));await sync();
 await line.getByText('새 결과 1개').waitFor();
 assert(Math.abs(await top()-120)<3,'위를 읽는데 화면이 움직였어요');
 await at.scrollLog();
 more.push(said(102));await sync();
 await at.visible(at.wide?'#messages':'.wd-th').getByText('일정 102번').waitFor();await wait(300);
 assert(await below()<3,'맨 아래로 내려왔는데 지난 결과로 끌려갔어요');
 await at.close();
 console.log('통과',width,'새 결과가 온 자리');
}
/* 물음이 기다려도 스레드를 그냥 열면 아직 보지 않은 결과부터. 물음은 한 줄에서 보인다 */
async function enter(browser,width){
 const at=await stage(browser,width,{asked:[41,42]});
 await at.land(2);
 assert.match(await at.line.innerText(),/내 차례 2/);
 await at.geometry();
 await at.close();
 console.log('통과',width,'물음이 있는 스레드 열기');
}
/* 완료 알림에는 일 번호만 온다. 그 일의 마지막 결과를 열고, 앞서 온 새 결과는 남겨 둔다. */
async function notified(browser,width,unlisted=false){
 const at=await stage(browser,width,{to:'done:20',unlisted});
 await at.land(3);
 await at.line.getByText('새 결과 1개').waitFor();
 await at.click('result:20:2');await at.land(2);
 // 같은 스레드의 다른 일에서 더 늦게 결과가 와도 알림이 가리킨 일로 간다.
 at.more.push(long(200));await at.sync();
 await at.visible('[data-card="result:200:1"]').waitFor();
 await at.page.evaluate(()=>location.hash='open=done:20');
 await at.land(3);
 await at.scrollLog(90);
 at.more.push(said(103));await at.sync();
 await at.visible(at.wide?'#messages':'.wd-th').getByText('일정 103번').waitFor();await at.wait(300);
 assert(Math.abs(await at.top()-90)<3,'알림을 본 뒤에도 결과로 끌려갔어요');
 await at.close();
 console.log('통과',width,unlisted?'최근 목록에 없는 완료 알림':'완료 알림과 남은 새 결과');
}
/* 보기가 여럿인 물음: 창이 낮거나 자판이 올라와도 정하는 단추는 칸 안에 다 보이고, 대화와 작성칸도 남는다 */
const pick={form:'choose',text:'어느 차로 예약할까요?',note:'부모님이 타고 내리기 가장 편해요',
 acts:['넓은 승용차','작은 SUV','승합차'].map((label,i)=>({id:'o'+i,label,sub:'짐 네 개가 다 들어가고 타는 자리가 조금 높아요',rec:!i,call:{path:'/ask/41',body:{pick:i}}}))};
async function mailFields(browser,width,height=844){
 const text='안녕하세요.\n\n이번 주 금요일에 학생들의 작품을 선보여요. 편하게 들러 작품도 보고 이야기도 나눠요.\n\n전시실에서 뵐게요.';
 const card={text:'전시 초대장을 메일로 보낼까요?',parts:[
   {as:'who',label:'받는 사람',tags:['gallery@example.org']},
   {as:'head',label:'제목',text:'겨울 전시에 초대합니다'},
   {as:'text',label:'본문',text:height<600?text.repeat(4):text,whole:true},
   {as:'attach',label:'첨부',tags:['전시 초대장.pdf']}
 ],acts:[{id:'allow',label:'보내기',call:{path:'/ask/41',body:{allow:true}}},
         {id:'cancel',label:'취소',call:{path:'/ask/41',body:{allow:false}}}]};
 const {line,geometry,wait,log,posts,close}=await stage(browser,width,{asked:[41],card,height,dark:width===320,hasTouch:width<800,to:'ask:41'});
 const mail=line.locator('.pt-mail'), body=line.locator('.line-body');
 assert.deepEqual(await mail.locator('dt').allTextContents(),['제목','받는 사람','본문','첨부']);
 assert(await mail.evaluate(e=>e.scrollWidth<=e.clientWidth+1));
 const actions=async()=>{
   await geometry();
   assert((await log.boundingBox()).height>=79);
   const a=await body.boundingBox(),b=await line.locator('.tc-main').boundingBox();
   assert(b.y>=a.y&&b.y+b.height<=a.y+a.height+1);
 };
 await actions();
 if(height<600){
   await body.evaluate(el=>el.scrollTop=el.scrollHeight);
   await wait(250);await actions();
 }
 const file=await mail.locator('dd').last().boundingBox(),buttons=await line.locator('.tc-acts').boundingBox();
 assert(file.y>=(await body.boundingBox()).y&&file.y+file.height<=buttons.y+1,'첨부가 단추에 가렸어요 '+width+'x'+height);
 assert(!posts.some(p=>p.startsWith('/ask/')));
 await close();
}
/* 스레드의 다른 답은 같은 질문으로 보낸다. 답이 필수일 때도 건너뛸 수 있을 때도 동일하다. */
async function otherChoice(browser,width,required){
 const card={...pick,required,acts:pick.acts.map(({sub,...a})=>a),
   write:{path:'/ask/41',body:{},key:'text',hint:'다르게 쓰기'},
   ...(!required?{close:{path:'/ask/41',body:{allow:false}}}:{})};
 const t=await stage(browser,width,{asked:[41],card,height:width===320?568:844,seen:true,hasTouch:width<900});
 const {line,posts,sent,wait,sync}=t;
 try{
   const options=line.getByRole('radio'),alt=line.locator('[data-tc="write-there"]'),field=line.locator('.tc-write input');
   assert.equal(await line.locator('[data-tc=close]').count(),required?0:1);
   assert.equal(await alt.count(),1,'카드 안에서 다른 답을 쓸 수 있어야 해요');
   await options.nth(1).click();
   await alt.click();
   await field.waitFor();
   assert.equal(await field.getAttribute('placeholder'),'다르게 쓰기');
   assert.equal(await options.nth(1).getAttribute('aria-checked'),'true');
   await field.fill('큰 차로 두 대 부탁해요');
   await sync();await wait(120);
   assert.equal(await field.inputValue(),'큰 차로 두 대 부탁해요');
   assert.equal(await options.nth(1).getAttribute('aria-checked'),'true');
   assert.deepEqual(posts.filter(k=>k.startsWith('/ask/')||k==='/capture'),[]);
   if(width>900)await field.press('Enter');
   else await line.locator('[data-tc="write"]').tap();
   await wait(380);
   assert.deepEqual(posts.filter(k=>k.startsWith('/ask/')||k==='/capture'),['/ask/41']);
   assert.deepEqual(sent['/ask/41'],{text:'큰 차로 두 대 부탁해요'});
   console.log('통과',width,required?'필수 선택':'일반 선택','고른 보기 유지와 다른 답 보내기');
 }finally{await t.close()}
}
async function choose(browser,width,height){
 const at=await stage(browser,width,{asked:[41],card:pick,height,seen:true}),{line,log,geometry,sent,sync,wait}=at;
 const go=line.locator('.tc-main'),body=line.locator('.line-body');
 const shown=async()=>{
   await geometry();
   const a=await body.boundingBox(),b=await go.boundingBox();
   assert(b.y>=a.y&&b.y+b.height<=a.y+a.height+1,'정하는 단추가 가렸어요 '+JSON.stringify({width,height,a,b}));
   assert((await log.boundingBox()).height>=79,'대화가 남지 않았어요 '+width+'x'+height);
 };
 await shown();
 assert.equal(await line.locator('.line-mark').evaluate(n=>getComputedStyle(n).backgroundColor),'rgb(248, 198, 0)');
 await line.getByRole('radio').nth(2).click();await shown();
 await go.click();await wait(500);await sync();
 assert.deepEqual(sent['/ask/41'],{pick:2});
 await at.close();
 console.log('통과',width+'x'+height,'보기가 여럿인 물음');
}
/* 단계가 많은 일: 단계를 넘겨 보아도 멈추기, 이어서 하기, 목록으로는 늘 누를 수 있는 자리에 있다 */
async function busy(browser,width,height){
 const at=await stage(browser,width,{height,steps:12,seen:true}),{line,log,click,geometry,posts,more,sync,wait}=at;
 const body=line.locator('.rc-fold>div');
 const shown=async(...acts)=>{
   await geometry();
   assert((await log.boundingBox()).height>=79,'대화가 남지 않았어요 '+width+'x'+height);
   for(const act of acts)for(const end of [0,1]){
     await body.evaluate((n,end)=>n.scrollTop=end*n.scrollHeight,end);
     assert(await line.locator(act).evaluate(n=>{
       const r=n.getBoundingClientRect();
       return [r.top+2,r.bottom-2].every(y=>n.contains(n.getRootNode().elementFromPoint(r.left+r.width/2,y)));
     }),act+' 단추가 가렸어요 '+width+'x'+height);
   }
 };
 await click('list');await click('step:21:1');
 await line.evaluate(el=>Promise.all(el.getAnimations().map(a=>a.finished)));
 const overflow=await body.evaluate(n=>n.scrollHeight-n.clientHeight);
 assert(overflow>20,width+'×'+height+' 단계 목록이 '+overflow+'px만 넘쳐요');
 assert(await line.locator('.line-body').evaluate(n=>n.scrollHeight<=n.clientHeight+1),'진행 문구가 목록과 함께 밀려요');
 await shown('[data-line="pause:21"]','[data-line="list"]');
 // 맨 끝에 자동으로 붙는 경우와 읽던 자리를 지킨 경우를 구분한다.
 const top=await body.evaluate(n=>{n.scrollTop=(n.scrollHeight-n.clientHeight)/2;return n.scrollTop});
 assert(top>0&&top<overflow,'단계 목록 중간으로 이동하지 못했어요');
 more.push(said(99));await sync();
 await line.getByText('교정 중',{exact:true}).last().waitFor();
 assert.equal(await body.evaluate(n=>n.scrollTop),top,'진행 소식이 오면 읽던 단계가 바뀌어요');
 await click('pause:21');await wait(400);more.push(said(100));await sync();
 await line.getByText('이어서 하기').waitFor();await wait(300);
 assert.equal(await line.locator('[data-line="resume:21"]').count(),0,'이어 하는 단추가 둘이에요');
 await shown('.tc-main','[data-line="list"]');
 await line.locator('.tc-main').click();await wait(400);more.push(said(102));await sync();
 await line.locator('[data-line="pause:21"]').waitFor();await wait(300);
 assert.deepEqual(posts,['/jobs/21/pause','/jobs/21/resume']);
 await shown('[data-line="pause:21"]','[data-line="list"]');
 await click('list');await geometry();
 assert.equal(await line.locator('.line-acts').count(),0);
 await at.close();
 console.log('통과',width+'x'+height,'12단계 목록',overflow+'px', '읽던 위치',top+'px');
}
// 재생 시간을 직접 옮겨서 느린 기기에서도 첫 장면, 중간, 끝과 방향 전환을 모두 본다.
async function folding(browser,width){
 const at=await stage(browser,width,{seen:true});
 const {line,log,top,below,geometry,page}=at;
 const scroller=await log.elementHandle();
 const trace=()=>line.evaluate(async (el,scroller)=>{
   const rect=()=>el.getBoundingClientRect();
   const frame=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
   const heights=[],angles=[],bottom=rect().bottom,start=scroller.scrollTop;
   const gap=()=>scroller.scrollHeight-scroller.clientHeight-scroller.scrollTop;
   const reading=gap()>2;
   const record=()=>{
     if(Math.abs(rect().bottom-bottom)>1)throw Error('입력창이 움직였어요');
     if(reading?scroller.scrollTop!==start:Math.abs(gap())>1)throw Error('읽던 자리가 바뀌었어요');
     heights.push(Math.round(rect().height));
     angles.push(parseFloat(getComputedStyle(el.querySelector('.line-top svg')).rotate));
   };
   const toggle=()=>{
     el.querySelector('.line-main').click();
     const motion=el.getAnimations().find(a=>a.effect.getKeyframes().some(k=>k.height));
     if(!motion)throw Error('중간 높이 없이 바뀌었어요');
     const turn=el.querySelector('.line-top svg').getAnimations()[0];
     if(!turn||turn.effect.getTiming().duration!==motion.effect.getTiming().duration)throw Error('꺾쇠와 높이가 따로 움직여요');
     motion.pause();turn.pause();
     return [motion,turn];
   };
   record();
   for(const stop of [.2,.15,1,1]){
     const [motion,turn]=toggle();
     for(const part of [0,stop/2,stop]){
       turn.currentTime=motion.currentTime=motion.effect.getTiming().duration*part;
       await frame();record();
     }
     if(stop===1){motion.finish();turn.finish();await frame();record()}
   }
   return [heights,angles];
 },scroller);
 const check=async()=>{
   for(const h of await trace()){
     for(const [i,j] of [[0,1],[3,4],[6,7],[9,10],[10,11],[13,14],[0,14]])assert(Math.abs(h[i]-h[j])<=1,'높이나 각도 끊김 '+h);
     for(const i of [1,4,7,11]){
       const d=i===1||i===7?1:-1;
       assert(d*(h[i+1]-h[i])>0&&d*(h[i+2]-h[i+1])>0,'방향이 바뀌었어요 '+h);
     }
   }
   assert.equal(await line.locator('.line-body,[inert]').count(),0);
   await geometry();
 };
 await check();assert(Math.abs(await below())<2,'대화 끝이 가렸어요');
 await at.scrollLog(120);
 await check();assert.equal(await top(),120);
 await at.click('list');
 await line.locator('.line-body button').first().focus();
 await page.keyboard.press('Escape');
 assert(await line.evaluate(el=>el.getRootNode().activeElement===el.querySelector('.line-main')));
 await line.locator('.line-body').waitFor({state:'detached'});
 await page.emulateMedia({reducedMotion:'reduce'});
 for(const open of [true,false]){
   await line.locator('.line-main').click();
   assert.equal(await line.evaluate(n=>n.getAnimations().length),0);
   assert.equal(await line.locator('.line-top svg').evaluate(n=>n.getAnimations().length),0);
   assert.equal(await line.locator('.line-body').count(),Number(open));
 }
 await at.close();
 console.log('통과',width,'펼치기와 접기, 연속 누름, 읽던 줄, 동작 줄이기');
}
async function design(browser,width,lang){
 const phone=width<=640,hasTouch=phone&&lang==='en';
 const text=lang==='en'?'Should we include the InternationalWorkshopRegistrationForm.pdf?':'어린이와보호자가함께참여하는주말체험프로그램안내문을 함께 보낼까요?';
 const at=await stage(browser,width,{lang,hasTouch,asked:[41,42],card:{text}});
 const {page,line,history,visible,geometry}=at;
 await geometry();
 const comp=visible(at.wide?'#composer':'.th-pg .comp');
 const [a,b]=await Promise.all([line.boundingBox(),comp.boundingBox()]);
 assert(Math.abs(a.x-b.x)<1&&Math.abs(a.width-b.width)<1);
 const corner=(el,prop)=>el.evaluate((n,p)=>{const s=getComputedStyle(n);return [s[p],s.cornerShape]},prop);
 const top=await corner(line,'borderTopLeftRadius');
 // 개인용 컴퓨터의 큰 창은 상자, 휴대폰·좁은 창은 아이폰 입력칸의 연속 곡선이다.
 assert.equal(top[0],at.wide?'20px':'24px');
 assert.deepEqual(top,await corner(comp,'borderBottomLeftRadius'));
 for(const side of ['Left','Right']){
   assert.equal((await corner(line,'borderBottom'+side+'Radius'))[0],'0px');
   assert.equal((await corner(comp,'borderTop'+side+'Radius'))[0],'0px');
 }
 if(await page.evaluate(()=>CSS.supports('corner-shape','squircle'))){
   if(at.wide)assert.equal(top[1],'superellipse(1.4)'); // Mac 연속 모서리에 맞춘 상자
   else assert.equal(top[1],'superellipse(1.3)');
 }
 const type=async selector=>line.locator(selector).first().evaluate(n=>getComputedStyle(n).fontSize);
 assert.equal(await type('.line-main'),phone?'15px':'14px');
 assert.equal(await type('.line-top small'),'12px');
 assert.equal(await type('.tc-q h4'),phone?'16px':'15px');
 assert.equal(await history.getAttribute('aria-label'),lang==='en'?'Results 3':'결과 3');
 if(phone){
   const hit=await history.boundingBox();
   assert(hit.width>=44&&hit.height>=44);
   assert.equal(a.x,12);
 }
 const fits=()=>line.evaluate(n=>[n,...n.querySelectorAll('.tc-q h4,.line-body,.line-acts,.line-body .line-words,.line-main')].every(x=>x.scrollWidth<=x.clientWidth+1));
 assert(await fits(),'질문이 잘려요');
 const main=line.locator('.line-main');
 if(hasTouch)await main.tap();else await main.click();
 await line.locator('.line-body [data-line^="question:"]').first().waitFor();
 assert(await fits(),'긴 작업 이름이 잘려요');
 await main.press('Space');
 await line.locator('.tc-q').waitFor();
 await at.close();
 console.log('통과',width,lang,'진행 줄과 입력창 모서리, 긴 질문, 결과 단추');
}
async function resizeThread(browser){
 const at=await stage(browser,390,{seen:true,asked:[41]});
 const {page,visible}=at;
 // 저장된 목록에 아직 없는 스레드를 좁은 화면에서 먼저 열었다.
 await page.evaluate(()=>localStorage.setItem('plop.desktop.1.index',JSON.stringify({
   at:Date.now(),data:{version:1,items:[],projects:[],assignmentLimit:4}
 })));
 for(const width of [920,390,1280]){
   const wide=width>900;
   await page.setViewportSize({width,height:844});
   const line=visible((wide?'#decision':'.th-pg[data-thread="7"]')+' .thread-line');
   await line.locator('[data-ref="ask:41"]').waitFor();
   assert.equal(await page.locator('.thread-line:visible').count(),1);
   assert.equal(await visible(wide?'#composer':'.th-pg .comp').isVisible(),true);
   assert.equal(await line.locator('.tc-main:visible').count(),1);
 }
 await at.close();
 console.log('통과','창을 넓히고 좁혀도 같은 질문과 답장 칸');
}
async function limitNotice(browser,width){
 const at=await stage(browser,width,{seen:true});
 const {page,visible,line,log,click,wait,top,below}=at;
 const limit={key:'claude:five',level:'warn',text:'Claude 5시간 한도를 88% 썼어요'};
 await page.evaluate(async limit=>{
   const state=await (await fetch('/state')).json();
   window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify({...state,limit})}));
 },limit);
 const notice=page.locator('#toast:visible').filter({hasText:limit.text});
 await notice.waitFor();
 const check=async()=>{
   await wait(240);
   const [n,c,b,l]=await Promise.all([notice,visible('#composer'),line,log].map(el=>el.boundingBox()));
   assert(Math.abs(n.x+n.width/2-c.x-c.width/2)<1,'알림과 작성칸의 중심');
   assert(Math.abs(b.y-n.y-n.height-12)<1,'작업 줄 위 알림 간격');
   assert(Math.abs(c.y-b.y-b.height)<1,'작업 줄과 작성칸 사이가 벌어져요');
   assert(l.y+l.height<=n.y+1,'알림이 대화 끝을 가려요');
 };
 await check();
 assert(await below()<3,'알림이 뜨면 마지막 대화가 밀려요');
 await at.scrollLog(120);
 await click('list');await check();
 assert.equal(await top(),120);
 await notice.getByRole('button',{name:'보기'}).press('Escape');
 await notice.waitFor({state:'hidden'});await wait(150);
 const [l,b]=await Promise.all([log.boundingBox(),line.boundingBox()]);
 assert(Math.abs(l.y+l.height-b.y)<1,'닫은 알림 자리가 남아요');
 assert.equal(await top(),120);
 await at.close();
 console.log('통과',width,'한도 알림과 작업 목록');
}
async function approvals(browser,width,dark){
 const {page,wide,posts,sync,question,visible,wait,geometry,line,log,scrollLog,top,close}=await stage(browser,width,{seen:true,dark,hasTouch:width<800});
 const field=visible(wide?'#entry':'.th-pg .comp textarea');
 const text='보내기 전에 한 번 더 확인해 줘';
 const name='기말전시_참가자별_자료와_작품_정보_발송_직전_확인본.pdf';
 const ask={text:'안내장 이름을 바꿀까요?',until:Date.now()/1000+300,
    impact:{target:'전시 안내 · main',before:'안내장.pdf',after:name,undo:'합친 뒤 결과에서 되돌릴 수 있어요.',unchecked:'iPhone에서 글씨가 잘리는지 확인해 주세요.'},
    detail:'git mv /진단전용/안내장.pdf 이름.pdf',detail_label:'명령',
    acts:[{id:'yes',label:'이름 바꾸기',call:{path:'/ask/41',body:{allow:true}}},{id:'no',label:'그대로 두기',call:{path:'/ask/41',body:{allow:false}}}]};
 await field.fill(text);await field.focus();
 await field.evaluate(e=>{e.setSelectionRange(5,5);e.dispatchEvent(new CompositionEvent('compositionstart',{bubbles:true,data:'기'}))});
 await scrollLog(140);const y=await top();
 question(41,ask);await sync();
 const card=line.locator('.tc[data-ref="ask:41"]');
 await card.waitFor();
 if(width<=360)await card.evaluate(c=>c.style.setProperty('font-size','21px'));
 await wait(350);
 assert.equal(await line.locator('.tc-impact:visible').count(),1);
 assert(await card.getByText(name,{exact:true}).isVisible());
 assert.equal(await card.getByText('진단전용',{exact:false}).count(),0);
 assert(await field.evaluate(e=>e===e.getRootNode().activeElement),'작성 초점');
 assert.equal(await field.inputValue(),text);assert.equal(await field.evaluate(e=>e.selectionStart),5);
 await field.evaluate(e=>{
   e.dispatchEvent(new KeyboardEvent('keydown',{bubbles:true,key:'Enter',keyCode:229,isComposing:true}));
   e.dispatchEvent(new CompositionEvent('compositionend',{bubbles:true,data:'기'}));
 });
 assert(!posts.includes('/ask/41')&&!posts.includes('/capture'));
 await geometry();
 assert(await card.evaluate(c=>Array.from(c.querySelectorAll('.tc-impact,.tc-impact dd')).every(el=>el.scrollWidth<=el.clientWidth+1)));
 const shot=async label=>{if(process.env.PLOP_SHOTS)await page.screenshot({path:process.env.PLOP_SHOTS+'/approval-'+width+'-'+(dark?'dark':'light')+'-'+label+'.png'})};
 await shot('change');
 await card.locator('[data-tc="detail"]').click();
 await card.getByText('진단전용',{exact:false}).waitFor();
 await card.locator('[data-tc="detail"]').click();
 await card.locator('.tc-no').click();await wait(400);await sync();await wait(800);
 assert.equal(posts.filter(p=>p==='/ask/41').length,1);
 assert.equal(await field.inputValue(),text);
 assert(Math.abs(await top()-y)<5,'답한 뒤 위치 '+y+' → '+await top());
 question(43,{...ask,text:'사진을 포함할까요?',show:[{kind:'image',url:'/late.png'}],impact:null,detail:null,
      acts:[{id:'no',label:'닫기',call:{path:'/ask/43',body:{allow:false}}}]});
 await sync();await line.locator('.tc[data-ref="ask:43"] img').waitFor();
 const at=await top();await wait(1650);
 assert(Math.abs(await top()-at)<5,'사진이 늦게 온 뒤에도 읽던 위치 유지');
 await geometry();await close();
 console.log('PASS approval',width,dark?'dark':'light','Korean composition, long filename, folded command, send once, reading position, delayed image');
}


async function finishRows(browser,width,dark){
 const at=await stage(browser,width,{dark,seen:true,hasTouch:width<900});
 const {more,sync,visible,wait,sent,posts}=at;
 const path='/jobs/31/finish',act=(no,id)=>({id,label:id==='fine'?'잘 돼요':'다시 고치기',call:{path,body:{act:id,ver:3,rev:27,no}}});
 const human=(text,no)=>({n:no,text,mark:'human',how:'휴대폰에서 저장을 한 번 눌러 확인해 주세요.',acts:[act(no,'fine'),act(no,'repair')]});
 const fin={say:'3개 중 1개 통과 · 2개는 직접 봐 주세요',state:'left',ver:3,round:2,
    rows:[{n:1,text:'두 번 눌러도 한 건만 저장돼요',mark:'pass',how:'저장 버튼을 두 번 눌러 목록에서 한 건을 확인했어요.'},
      human('저장할 때 소리가 한 번만 나요',2),human('손으로 짧은 진동이 느껴져요',3)]};
 const item={kind:'result',job:31,latest:true,round:1,at:1792039731,t:'저장 단추',head:'저장할 때 소리와 진동이 한 번씩 나게 고쳤어요.',fresh:true,fin};
 more.push(item);await sync();
 const card=visible('[data-card="result:31:1"]');
 await card.waitFor();
 await card.locator('[data-rc=fin]').click();
 await card.locator('[data-rc="row:0"]').click();
 await wait(400);
 const body=card.locator('.rc-fin');
 assert.equal(await body.locator('.rc-answers button').count(),4);
 assert.match(await body.innerText(),/결과 3판 · 2회 수정/);
 assert.match(await body.innerText(),/목록에서 한 건/);
 const answer=body.locator('[data-rc="check:1:0"]');
 await answer.scrollIntoViewIfNeeded();
 assert(await body.evaluate(el=>[el,...el.querySelectorAll('button')].every(b=>b.scrollWidth<=b.clientWidth+2)),'완주 기록과 단추가 가로로 넘치면 안 된다');
 if(process.env.PLOP_SHOTS)await body.screenshot({path:process.env.PLOP_SHOTS+'/finish-'+width+(dark?'-dark':'')+'.png'});
 await answer.click();
 await wait(150);
 assert.deepEqual(sent[path],{act:'fine',no:2,ver:3,rev:27});
 assert.equal(posts.filter(k=>k===path).length,1);
 await body.locator('[data-rc="check:2:1"]').click();await wait(150);
 assert.deepEqual(sent[path],{act:'repair',no:3,ver:3,rev:27});
 assert.equal(posts.filter(k=>k===path).length,2);
 await at.close();
 console.log('PASS finish',width,dark?'dark':'light','checks, evidence, version and targeted actions');
}

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{
   if(process.env.LINE_FINISH){
     for(const width of (process.env.LINE_WIDTH?[+process.env.LINE_WIDTH]:[320,390,1440])){
       await finishRows(browser,width,false);
       await finishRows(browser,width,true);
     }
     return;
   }
   if(process.env.LINE_APPROVAL){
     for(const width of (process.env.LINE_WIDTH?[+process.env.LINE_WIDTH]:[320,390,1440])){
       await approvals(browser,width,false);
       await approvals(browser,width,true);
       await mailFields(browser,width);
     }
     console.log('PASS mail attachments');
     return;
   }
   const widths=process.env.LINE_WIDTH?[+process.env.LINE_WIDTH]:[390,1280];
   for(const w of widths)for(const required of [false,true])await otherChoice(browser,w,required);
   await Promise.all(widths.map(w=>noticeAndPaste(browser,w)));
   await Promise.all(widths.map(w=>mailFields(browser,w)));
   if(!process.env.LINE_WIDTH)await Promise.all([mailFields(browser,320),mailFields(browser,390,460),mailFields(browser,1280,520)]);
   await Promise.all((process.env.LINE_WIDTH?widths:[320,390,1280,1440]).map(w=>preparing(browser,w)));
   await Promise.all((process.env.LINE_WIDTH?widths:[320,360,390,1280]).flatMap(w=>[compact(browser,w,0),compact(browser,w,4)]));
   await Promise.all([false,true].map(tools=>fileReply(browser,tools)));
   // 두 너비의 창을 한꺼번에 열어 스크롤과 화면 갱신이 늦어지지 않게 한다.
   for(const w of widths){
     const runs=await Promise.allSettled([
       run(browser,w,false),run(browser,w,true),arrive(browser,w),enter(browser,w),notified(browser,w),
       choose(browser,w,844),choose(browser,w,w>900?600:460),busy(browser,w,844),busy(browser,w,w>900?600:560)
     ]);
     for(const r of runs)if(r.status==='rejected'){console.error(w,r.reason);process.exitCode=1}
   }
   for(const w of widths)if(w<=900)await notified(browser,w,true);
   for(const w of widths)if(w>900)await limitNotice(browser,w);
   await Promise.all(widths.map(w=>folding(browser,w)));
   for(const w of [320,390,760,900,980,1440])await Promise.all(['ko','en'].map(lang=>design(browser,w,lang)));
   await resizeThread(browser);
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
