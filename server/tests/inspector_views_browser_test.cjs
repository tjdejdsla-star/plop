// 대화 옆 미리보기: 무엇이 보이는지 이름과 종류로 말하고, 만든 것만 놓고, 하나씩 넘긴다. Real production HTML, no plop process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost',now=Date.now()/1000;
const SAID='영수증 두 장은 글씨가 지워져 합계에서 뺐어요.';
const svg=(w,h)=>`<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}"><rect width="100%" height="100%" fill="#467"/></svg>`;
const shot=(job,n)=>({name:['메뉴','장바구니'][n],before:`/done/${job}/shot/${n}b?v=1`,after:`/done/${job}/shot/${n}a?v=1`});
const LONG='오른쪽 자세히와 미리보기 창의 내용 순서와 구성을 처음 보는 사람도 바로 알아보게 다시 놓고 화면으로 확인하기';
const JOBS={
 2:{file:{name:'플롭-2-9월-지출.xlsx',kind:'file',url:'/jobs/2/file'},show:[{kind:'image',url:'/done/2/show/0',name:'막대.svg',caption:'달마다 쓴 돈'},{kind:'doc',url:'/done/2/show/1/doc',name:'플롭-2-읽는-법.md'}]},
 3:{shots:[shot(3,0),shot(3,1)]},
 4:{},
 5:{status:'running'},
 6:{file:{name:'플롭-6-주문-흐름.md',kind:'text',url:'/jobs/6/file'},show:[{kind:'doc',url:'/done/6/doc'}]},
 7:{status:'failed'},
 8:{status:'running'},
 9:{status:'done'},
 11:{status:'running',plan:[['d','자료 모으기'],['c',LONG],['w','결과 합쳐 확인하기']].map(([s,t])=>({s,t}))},
 12:{plan:[{s:'d',t:'고치기'},{s:'c',t:'확인하기'}]}
};
const threads=Object.entries(JOBS).map(([id,j])=>({id:+id,job:+id,project:'가계부',title:'스레드 '+id,phase:j.status==='running'?'run':'done',sub:'',engine:'claude',updated:now-id}));
// 같이 맞추는 스레드: 앞선 일 10 의 결과가 있고, 지금 일 8 이 두 가지를 묻는다
Object.assign(threads.find(t=>t.id===8),{title:'여행 숙소 고르기',phase:'me',sub:'어느 숙소로 할까요? 1/2',need:{kind:'ask',ref:'job:8',text:'어느 숙소로 할까요?'}});
const LOOK=[{id:'look',text:'이름을 읽어 봐 주세요.',line:'고칠 것은 번호로'}];
// 12 는 막 끝났고, 목록은 아직 하는 중이라고 안다
const state={asks:[],jobs:[{id:12,status:'running',title:'스레드 12',plan:JOBS[12].plan}],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines:[{name:'claude',label:'Claude',ok:true}],firstrun:{show:false,todo:[{id:'send',done:true}]}};

async function open(browser,id,{view='expert',list=threads,...options}={}){
 const page=await (await browser.newContext({serviceWorkers:'block',locale:'ko-KR',reducedMotion:'reduce',viewport:{width:1440,height:900},...options})).newPage();page.setDefaultTimeout(9000);
 page.errors=[];page.on('pageerror',e=>/sandboxed/.test(e)||page.errors.push(e.stack||String(e)));
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.addInitScript(v=>localStorage.setItem('plopView',v),view);
 await page.route('**/*',r=>{
  const u=new URL(r.request().url()),k=u.pathname,j=/^\/jobs\/(\d+)$/.exec(k)?.[1],t=/^\/threads\/(\d+)$/.exec(k)?.[1];
  if(u.origin!==origin)return r.abort();
  if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
  if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
  if(k.startsWith('/locales/'))return r.fulfill({path:path.join(web,'..',k)});
  if(k.endsWith('/doc'))return r.fulfill({contentType:'text/html',body:'<h1>읽는 글</h1>'});
  if(/\/shot\/|\/show\/0$/.test(k))return r.fulfill({contentType:'image/svg+xml',body:k.includes('/shot/')?svg(390,844):svg(1600,400)});
  if(j)return r.fulfill({json:{job:{id:+j,status:'done',title:'스레드 '+j,report:{head:'다 했어요.',said:SAID},result_text:SAID,...JOBS[j]}}});
  if(t)return r.fulfill({json:{...list.find(x=>x.id===+t),items:[{kind:'talk',who:'me',id:1,text:'해 줘',at:now-90,done:true},...(+t>7?[{kind:'result',job:[9,12].includes(+t)?+t:10,id:2,at:now-60,head:'다 했어요',lines:LOOK}]:[])]}});
  return r.fulfill({json:{'/state':state,'/threads':{threads:list},'/health':{ok:true,features:{workfolders:1,lineopt:1}},
   '/desktop':{version:1,workfolders:1,permission:{level:'basic',level_threads:{}},items:list,assignmentLimit:12,projects:[{name:'가계부'}]}}[k]||{ok:true}})
 });
 await page.goto(origin+'/#open=thread:'+id);
 await page.locator('.message.user').first().waitFor();
 if(!await page.locator('#inspect-bar').isVisible())await page.locator('.panels [data-do=inspector]').click();
 return page
}
const flat=s=>s.replace(/\s+/g,' ').trim();
const says=(page,sel,want)=>page.waitForFunction(([sel,want])=>{
 const find=root=>{for(const e of root.querySelectorAll('*')){if(e.matches(sel))return e;const r=e.shadowRoot&&find(e.shadowRoot);if(r)return r}};
 return find(document)?.innerText.replace(/\s+/g,' ').trim()===want},[sel,want]).catch(async e=>{throw Error(sel+': '+flat(await page.locator(sel).innerText())+' ≠ '+want,{cause:e})});

async function outputs(browser){
 const page=await open(browser,2),next=page.getByRole('button',{name:'다음 결과물'}),back=page.getByRole('button',{name:'이전 결과물'});
 await says(page,'#inspect-bar','결과 9월 지출 엑셀 표 1 / 3');
 await says(page,'#output','여기서는 미리 볼 수 없어요 내려받기');
 assert.equal(await page.locator('#output a[download]').getAttribute('href'),'/jobs/2/file?v=0');
 assert.match(await page.locator('#inspect-footer').innerText(),/플롭-2-9월-지출\.xlsx/);
 assert.equal(await page.locator('[data-do=locate]').count(),0,'보이지 않는 것에는 자리를 찍지 못한다');
 assert(await back.isDisabled());
 await next.click();await says(page,'#inspect-bar','결과 달마다 쓴 돈 그림 2 / 3');
 const img=page.locator('#output .still img');await img.waitFor();
 await page.waitForFunction(()=>true);await page.waitForTimeout(100);
 const box=await img.boundingBox();
 assert(Math.abs(box.width/box.height-4)<.05,'그림은 제 비율이다: '+box.width+'×'+box.height);
 assert.equal(await page.locator('[data-do=device-size]').count(),0);
 await next.focus();await page.keyboard.press('Enter');await says(page,'#inspect-bar','결과 읽는 법 글 3 / 3');
 const [doc,room]=await Promise.all([page.locator('#output iframe.html-frame').boundingBox(),page.locator('#output').boundingBox()]);
 assert(Math.abs(doc.width-room.width)<2,'글은 휴대폰 틀에 가두지 않는다');
 await page.locator('[data-do=pick-job]').click();
 const sheet=page.getByRole('dialog');
 assert.deepEqual(await sheet.locator('h3').allInnerTexts(),['다른 결과']);
 assert.equal(await sheet.locator('[data-do=look][data-job="2"]').count(),0);
 await sheet.locator('[data-do=select-output]').first().click();
 await says(page,'#inspect-bar','결과 9월 지출 엑셀 표 1 / 3');
 assert.deepEqual(page.errors,[]);
 console.log('PASS each output says its name and kind, and steps by button, key and list')
}
async function shots(browser){
 const page=await open(browser,3);
 await says(page,'#inspect-bar','결과 메뉴 수정 후 1 / 2');
 await page.locator('[data-do=compare]').click();await says(page,'#inspect-bar','결과 메뉴 수정 전후 1 / 2');
 assert.deepEqual(await page.locator('#output .device-wrap b').allInnerTexts(),['수정 전','수정 후']);
 await page.getByRole('button',{name:'다음 결과물'}).click();await says(page,'#inspect-bar','결과 장바구니 수정 후 2 / 2');
 assert.match(await page.locator('#output img').getAttribute('src'),/shot\/1a/);
 await page.locator('[data-do=locate]').click();
 const at=await page.locator('#output img').boundingBox();await page.mouse.click(at.x+at.width/2,at.y+at.height/3);
 await page.locator('.plop-mark .pin').first().waitFor();
 assert.deepEqual(page.errors,[]);
 console.log('PASS changed screens are named and can be compared and marked')
}
async function words(browser){
 const page=await open(browser,4,{view:'simple'});
 await says(page,'#output','따로 만든 파일은 없어요 작업 설명 보기');
 await page.getByRole('button',{name:'작업 설명 보기'}).click();
 await page.locator('#report').filter({hasText:SAID}).waitFor();await says(page,'#inspect-bar','결과 작업 설명');
 const run=await open(browser,5);await says(run,'#output','결과 대기 중');
 const stopped=await open(browser,7);await says(stopped,'#output','아직 결과가 없어요 작업 설명 보기');
 const text=await open(browser,6);await text.locator('#inspect-bar').filter({hasText:'주문 흐름'}).waitFor();
 assert.equal(flat(await text.locator('#inspect-bar').innerText()),'결과 주문 흐름 글');
 for(const p of [page,run,stopped,text])assert.deepEqual(p.errors,[]);
 console.log('PASS the report beside its own talk is not repeated until asked')
}
async function standing(browser){
 const top='#inspect-now',at=async(id,want,o)=>{const p=await open(browser,id,o);await says(p,top,want);assert.deepEqual(p.errors,[]);return p};
 const list=structuredClone(threads),mine=list.find(t=>t.id===8);
 const [page]=await Promise.all([at(8,'여행 숙소 고르기 상태 내 차례 확인할 것 어느 숙소로 할까요? 1/2',{list}),
  at(4,'스레드 4 상태 완료'),at(12,'스레드 12 상태 완료 확인할 것 이름을 읽어 봐 주세요. 고칠 것은 번호로'),at(5,'스레드 5 상태 하는 중'),at(7,'스레드 7 상태 작업 중단'),
  at(9,'스레드 9 상태 완료 확인할 것 이름을 읽어 봐 주세요. 고칠 것은 번호로'),
  at(4,'스레드 4 상태 완료',{view:'simple'}).then(async p=>assert.equal(await p.locator('#inspect [data-do=inspector]:visible').count(),1,'닫기는 하나다'))]);
 const live=async(to,want)=>{Object.assign(mine,to);await page.evaluate(()=>events.dispatchEvent(new Event('workbench')));await says(page,top,want)};
 await live({sub:'언제 갈까요? 2/2',need:{...mine.need,text:'언제 갈까요?'}},'여행 숙소 고르기 상태 내 차례 확인할 것 언제 갈까요? 2/2');
 await live({phase:'run',need:null,sub:'예약하는 중'},'여행 숙소 고르기 상태 하는 중 지금 예약하는 중');
 await page.locator('[data-do=pick-job]').click();await page.getByRole('dialog').locator('[data-do=look][data-job="10"]').first().click();
 await says(page,top,'여행 숙소 고르기 상태 완료 확인할 것 이름을 읽어 봐 주세요. 고칠 것은 번호로');
 await page.getByRole('button',{name:'파일',exact:true}).click();await page.locator(top).waitFor({state:'hidden'});
 assert.deepEqual(page.errors,[]);
 console.log('PASS the top says which work, its state and what to check, and follows answers and earlier work')
}
async function steps(browser){
 const list=structuredClone(threads),t=list.find(t=>t.id===11),top='#inspect-now',row=top+' li';t.sub='사진에서 잘린 곳을 찾는 중';
 const page=await open(browser,11,{list}),all='단계 자료 모으기 '+LONG;
 const live=async(to,want)=>{Object.assign(t,to);await page.evaluate(()=>events.dispatchEvent(new Event('workbench')));await says(page,top,want)};
 await says(page,top,`스레드 11 상태 하는 중 3단계 중 2단계 ${all} 사진에서 잘린 곳을 찾는 중 결과 합쳐 확인하기`);
 await says(page,'#output','결과 대기 중');
 assert.equal(await page.locator(row+'[aria-current=step]').count(),1);
 assert.equal(await page.locator(top+' svg circle').count(),1,'도는 고리는 하나다');
 const cut=await page.locator(row+'>span:last-child').evaluateAll(list=>list.filter(e=>e.scrollWidth>e.clientWidth+1||getComputedStyle(e).textOverflow==='ellipsis').length);
 assert.equal(cut,0,'단계 이름은 잘리지 않고 줄을 바꾼다');
 assert((await page.locator(row).nth(1).boundingBox()).height>40);
 assert.equal(new Set(await page.locator(row+'>span:last-child').evaluateAll(list=>list.map(e=>Math.round(e.getBoundingClientRect().left)))).size,1,'단계 이름은 한 세로줄에서 시작한다');
 await live({sub:LONG.replace(/하기$/,'하는 중')},`스레드 11 상태 하는 중 3단계 중 2단계 ${all} 결과 합쳐 확인하기`);
 await live({phase:'wait',sub:'앞 일이 끝나면 시작해요'},`스레드 11 상태 기다림 앞 일이 끝나면 시작해요 ${all} 결과 합쳐 확인하기`);
 await live({phase:'done',sub:''},'스레드 11 상태 하는 중 3단계 중 2단계 '+all+' 결과 합쳐 확인하기');
 assert.deepEqual(page.errors,[]);
 console.log('PASS a going work shows every step in full, and what is being done under the current one')
}
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||undefined});
 try{await Promise.all([outputs(browser),shots(browser),words(browser),standing(browser),steps(browser)])}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
