// 실제 작업실과 휴대폰 폭에서 고르기·책갈피·원본 체험을 각각 누른다. 외부 서비스에는 연결하지 않는다.
const assert=require('node:assert/strict'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright'),sample=require('./draft_skip_browser_test.cjs');
const web=path.resolve(__dirname,'../web'),origin='https://plop.test';
async function check(browser,width,dark=false){
 const wide=width>900,{data,state,ask,drafts}=sample();
 drafts.items=drafts.items.slice(0,2);
 for(const a of drafts.items)a.file.kind='html';
 ask(0);
 const row=data['/threads'].threads[0],opts=row.need.picks;
 row.need.text='시안 고르기';
 // 이 검사는 선택 카드만 연다. 결과물 목록에서 열어 둔 별도의 문서는 제외한다.
 data['/jobs/103'].job={id:103,status:'done',title:row.title,report:{head:row.title}};
 data['/project/'+row.project+'/room']={name:row.project,items:[]};
 for(const a of opts){Object.assign(a.pic,{focus:true,interaction:'try'});a.call.body.round=1}
 if(width<360)Object.assign(opts[0],{label:'시간과 장소를 더욱 크게 보여 주는 카드',sub:'첫 줄에 가장 중요한 문구와 행사 날짜를 두었어요.'});
 data['/threads/3'].items=[{kind:'talk',id:1,who:'me',text:'포스터 두 가지 보여줘',at:row.updated},{kind:'result',job:103,round:1,latest:true,head:row.title,blocks:[],at:row.updated}];
 const sent=[],opened=[],fail=[];
 const page=await browser.newPage({viewport:{width,height:900},hasTouch:!wide,reducedMotion:'reduce',colorScheme:dark?'dark':'light'});
 page.on('pageerror',e=>fail.push(e.message));
 page.setDefaultTimeout(24000);
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
   const req=r.request(),url=new URL(req.url()),p=url.pathname;
   if(url.origin!==origin)return r.abort();
   if(p==='/')return r.fulfill({path:web+'/index.html'});
   if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
   if(p.endsWith('/thumb')){
     const focus=url.searchParams.get('focus')==='1',whole=url.searchParams.get('whole')==='1';
     if(width<360&&focus)return r.fulfill({status:404,body:''});
     const h=focus?250:whole?680:600;
     return r.fulfill({contentType:'image/svg+xml',body:'<svg xmlns="http://www.w3.org/2000/svg" width="400" height="'+h+'"><rect width="100%" height="100%" fill="#243d69"/></svg>'});
   }
   if(p.startsWith('/jobs/103/draft/')){
     opened.push(p);
     return r.fulfill({contentType:'text/html; charset=utf-8',body:'<!doctype html><meta charset=utf-8><button onclick="this.textContent=123">체험</button>'});
   }
   if(p==='/jobs/103/pick'){
     sent.push(req.postDataJSON());
     return r.fulfill({json:{ok:true,job:103,pending:true,say:'골랐어요'}});
   }
   return r.fulfill({json:data[p]||{ok:true}});
 });
 try{
   await page.goto(origin);
   if(wide){await page.locator('#studio #rail [data-do=main]').click();await page.locator('#studio .leaf[data-id="3"]').click()}
   else await page.waitForFunction(()=>window.plopWide?.openJob(103));
   const card=page.locator('.tc:visible').filter({has:page.locator('.tc-drafts')}).last();
   const rail=card.locator('.tc-drafts'),choices=rail.getByRole('radio');
   const marked=rail.locator('.tc-bookmark').first(),preview=rail.locator('.tc-zoom').first();
   const action=card.locator('.tc-draft-actions .tc-main');
   const loaded=async h=>{
     const img=rail.locator('.tc-pic img').first();
     await img.waitFor({state:'attached'});
     await img.scrollIntoViewIfNeeded();
     await page.waitForFunction(({img,h})=>img.complete&&img.naturalHeight===h,{img:await img.elementHandle(),h});
   };
   await loaded(width<360?600:250);
   if(!wide){
     // A question already visible in the conversation occupies no space above the composer.
     const target='#wd .pane:not([data-gone]) .th-pg .thread-line.draft-in-view + .comp.ln1';
     const field=page.locator(target);
     await field.waitFor({state:'visible'});
     const text=field.locator('textarea');
     const pill=()=>field.evaluate(n=>{
       const r=getComputedStyle(n).borderTopLeftRadius.split(' ').map(parseFloat);
       return !n.hasAttribute('data-tall')&&Math.min(...r)>=n.offsetHeight/2-.5;
     });
     assert.ok(await pill(),'시안이 보이면 한 줄 답장칸은 독립된 알약이다');
     await text.fill('시안의 제목\n크기를 키워 줘');
     await page.locator(target+'[data-tall]').waitFor();
     assert.equal(await field.evaluate(n=>getComputedStyle(n).borderTopLeftRadius),'24px');
     await text.fill('');
     await page.locator(target+':not([data-tall])').waitFor();
     assert.ok(await pill(),'두 줄을 지우면 다시 알약으로 돌아온다');
     await text.blur();
     await loaded(width<360?600:250);
   }
   const [i,j,pin,button]=await Promise.all([choices.first(),choices.nth(1),marked,preview].map(el=>el.boundingBox()));
   assert.equal(await choices.count(),2);
   assert.ok(j.x>=i.x+i.width-1&&Math.abs(j.y-i.y)<2);
   const tray=rail.locator('.tc-strip'),slide=tray.getByRole('button'),group=rail.getByRole('radiogroup');
   assert.equal(await tray.isVisible(),!wide);
   if(!wide){
     const railBox=await group.boundingBox();
     assert.ok(j.x<railBox.x+railBox.width-7&&j.x+j.width>railBox.x+railBox.width,'옆 시안이 살짝 보인다');
   }
   assert.ok(button.x>i.x+i.width/2&&button.y<i.y+20);
   assert.ok(pin.width>=44&&pin.height>=44&&pin.y>button.y+button.height);
   assert.ok(Math.abs(pin.x+pin.width/2-button.x-button.width/2)<=3);
   const number=await choices.first().locator('.tc-number').boundingBox();
   assert.ok(Math.abs(pin.y+pin.height/2-number.y-number.height/2)<3,'설명이 길어도 책갈피는 제목 줄에 있어야 한다');
   const actions=card.locator('.tc-draft-actions'),row=await actions.boundingBox();
   const primary=await action.boundingBox();
   assert.ok(Math.abs(row.x+row.width-primary.x-primary.width)<3,'결정 단추는 오른쪽 끝에 있어야 한다');
   if(wide){
     const extras=await actions.locator('.tc-draft-extras').boundingBox(), main=await actions.locator('.tc-acts').boundingBox();
     assert.ok(main.x-extras.x-extras.width<=20,'보조 동작은 오른쪽 결정 단추 옆에 모인다');
   }
   assert.deepEqual(opened,[]);
   if(wide)await marked.click();else await marked.tap();
   assert.equal(await marked.getAttribute('aria-pressed'),'true');
   assert.ok(await action.isDisabled());
   if(wide){
     await choices.first().focus();await page.keyboard.press('ArrowRight');
     assert.ok(await action.isDisabled());await page.keyboard.press('Space');
   }else{
     const client=await page.context().newCDPSession(page);
     const touch=(type,x)=>client.send('Input.dispatchTouchEvent',{type,touchPoints:x==null?[]:[{x,y:i.y+i.height*.34}]});
     await touch('touchStart',i.x+i.width*.78);
     for(let n=1;n<=9;n++){
       await touch('touchMove',i.x+i.width*(.78-.065*n));
       // 책갈피가 달라진 상태에서 목록을 새로 읽어도 손 아래의 시안이 사라지지 않는다.
       if(n===3)await page.evaluate(()=>document.dispatchEvent(new Event('visibilitychange')));
       await page.waitForTimeout(21);
     }
     await touch('touchEnd');await page.waitForTimeout(700);
     assert.equal(await slide.nth(1).getAttribute('aria-current'),'true');
     // 첫 장과 마지막 장은 바로 아래 동작 버튼 줄의 양 끝에 맞춘다.
     assert.equal(i.x,row.x);
     const edge=await choices.last().evaluate(el=>{
       const actions=el.closest('.tc').querySelector('.tc-draft-actions');
       return el.getBoundingClientRect().right-actions.getBoundingClientRect().right;
     });
     assert.equal(edge,0,'마지막 사진과 단추 오른쪽이 일치해야 한다');
     assert.equal(await choices.nth(1).getAttribute('aria-checked'),'false');
     assert.equal(await marked.getAttribute('aria-pressed'),'true');
     assert.equal(await action.isDisabled(),true);
     assert.deepEqual(sent,[]);assert.deepEqual(opened,[]);
     await rail.locator('.tc-pic').nth(1).tap();
     await slide.first().tap();await page.waitForTimeout(280);
     assert.equal(await slide.first().getAttribute('aria-current'),'true');
     assert.equal(await action.textContent(),'2번으로 하기');
   }
   assert.equal(await choices.nth(1).getAttribute('aria-checked'),'true');
   assert.equal(await choices.nth(1).evaluate(el=>getComputedStyle(el,'::after').borderTopWidth),'2px');
   await card.locator('[data-tc="scope:1"]').click();await loaded(680);
   await card.locator('[data-tc="scope:0"]').click();await loaded(width<360?600:250);
   assert.deepEqual(opened,[]);assert.deepEqual(sent,[]);
   await preview.click();
   const layer=page.locator('iframe:visible').last().contentFrame();
   await layer.getByRole('button',{name:'체험'}).click();
   await layer.getByRole('button',{name:'123'}).waitFor();
   await page.locator('.vw-bar').getByRole('button',{name:'닫기',exact:true}).click();
   assert.equal(await choices.nth(1).getAttribute('aria-checked'),'true');
   assert.equal(await marked.getAttribute('aria-pressed'),'true');
   await marked.click();
   assert.equal(await marked.getAttribute('aria-pressed'),'false');
   assert.deepEqual(sent,[]);
   if(!wide){await slide.nth(1).tap();await page.waitForTimeout(280)}
   await choices.nth(1).click();assert.ok(await action.isDisabled());
   if(!wide){await slide.first().tap();await page.waitForTimeout(280)}
   await choices.first().click();await action.click();
   await page.waitForTimeout(350);
   assert.equal(sent.length,1);assert.equal(sent[0].key,'A');assert.equal(sent[0].round,1);
   assert.deepEqual(fail,[]);
   console.log(width,wide?'나란히':'손으로 넘기기·작은 그림으로 바로 가기','시안 범위 전환·책갈피·원본 체험·선택 취소·한 번만 전송 확인');
 }finally{await page.close()}
}
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{await check(browser,1440);await check(browser,390,true);await check(browser,320)}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
