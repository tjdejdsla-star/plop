// Real production HTML, synthetic projects only. No plop or agent process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web');
const project='사진',ts=Date.now()/1000;
const threads=['me','run','new','later','done'].map((phase,i)=>({
 id:i+1,job:101+i,project,title:i===4?'매우 긴 스레드 이름 '.repeat(10):i<2?'동일 이름':'다른 이름 '+i,
 phase,sub:'요청을 확인해 주세요',engine:['claude','codex','gemini','local',''][i],pinned:false,updated:ts-i*60
}));
threads[0].need={ref:'ask:42',text:'작업을 진행할까요?',acts:[{label:'확인',call:{path:'/ask/42',body:{allow:true}}}]};
const room={name:project,items:[{k:'me',text:'<img src=x onerror=alert(1)> 사진을 정리해 줘',entry:7,at:ts},
 {k:'reply',text:'두 곳을 확인할게요.',at:ts},{k:'sent',entry:7,lines:threads.slice(0,2),at:ts}]};
const job=id=>({job:{id,status:'done',title:'단계 '+id,result_text:'작업 '+id+'의 결과',file:{name:'test.html',url:'/jobs/'+id+'/file',kind:'html'}}});
const diff={files:[{site:'a',path:'one.html',add:1,del:1},{site:'a',path:'two.html',add:1,del:1}],
 sites:[{name:'a',range:'change',patch:['one.html','two.html'].map((p,i)=>'diff --git a/'+p+' b/'+p+'\n--- a/'+p+'\n+++ b/'+p+'\n@@ -14 +14 @@\n-기존 내용\n+바뀐 부분 '+i+'\n').join('')}]};
const origin='http://plop.test';
async function test(){
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 try{
  const page=await browser.newPage({viewport:{width:1440,height:900},serviceWorkers:'block',reducedMotion:'reduce'});
  const writes=[],errors=[];
  page.on('pageerror',e=>errors.push(e.stack||String(e)));
  page.on('console',m=>{if(m.type()==='warning'&&m.text().startsWith('plop'))errors.push(m.text())});
  await page.addInitScript(()=>{window.PLOP_API='';window.EventSource=class extends EventTarget{
   constructor(){super();window.events=this;queueMicrotask(()=>{this.onopen?.({});this.dispatchEvent(new Event('open'))})}
   close(){}
  }});
  let delayed=true,drop=true;
  await page.route('**/*',async r=>{
   const request=r.request(),url=new URL(request.url()),p=decodeURIComponent(url.pathname);
   if(url.origin!==origin)return r.abort();
   if(p==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
   if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
   let json={ok:true};
   if(request.method()==='POST')writes.push([p,request.postData()?request.postDataJSON():null]);
   if(p==='/workfolders'){
    const body=request.postDataJSON(),choose=body.browse||body.text==='프로젝트 초안'||body.text==='겹치는 이름';
    const items=['개발/별빛','문서/별빛','자료/공연'].map((path,i)=>({name:path.split('/')[1],path:'/Users/test/'+path,short:'~/'+path,stamp:'0-'+i,kind:i===0?'Git':'문서'}));
    if(body.query==='느린 검색')await wait(930);
    json={state:choose?'pick':'none',items:body.query==='공연'?items.slice(2):choose?items:[],reason:'어느 원본에서 일할까요?',alias:'별빛',remembered:false,home:{short:'~/plop/작업실'}};
   }
   if(p==='/desktop')json={version:1,workfolders:1,permission:{level:'basic',level_threads:{1:'auto'}},items:threads,assignmentLimit:12,projects:[{name:project},{name:'빈 프로젝트'}]};
   if(p==='/projects/cards')json={projects:[{name:project,state:'on',threads}]};
   if(p==='/threads')json={threads};
   if(p==='/inbox')json={me:[threads[0]],new:[threads[2]],count:1};
   if(p==='/health')json={ok:true,features:{lineopt:1}};
   if(p==='/workbench')json={version:1,items:threads};
   if(p==='/state')json={jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[{id:301,role:'me',at:'9:09',text:'테스트 질문',done:true},{id:302,role:'hub',at:'9:10',text:'작업실 답변',done:true}],agents:[],msgs:[],engines:[{name:'codex',ok:true}],inbox:{pending:[],count:0,new:0}};
   if(p==='/project/사진/room')json=room;
   if(p==='/project/빈 프로젝트/room')json={items:[]};
   if(p==='/project/사진/assign'){
    const body=request.postDataJSON();
    if(drop){drop=false;return r.fulfill({status:200,contentType:'application/json',body:'{}'})}
    json={ok:true,entry:21,parts:body.targets.map((t,i)=>({thread:t.id||99,id:120+i}))};
   }
   if(/^\/threads\/\d+$/.test(p)){
    const id=+p.split('/').pop();
    if(id===1&&delayed){delayed=false;await new Promise(resolve=>setTimeout(resolve,480))}
    // 본체가 대화와 결과를 시간순으로 합쳐 보낸다.
    json={...threads[id-1],items:id===4?[
     {kind:'talk',who:'me',text:'표로 정리해 줘',at:ts-1},{kind:'talk',who:'plop',text:'바로 시작할게요.',at:ts-1,done:true},
     {kind:'result',job:104,latest:true,round:1,head:'표 하나로 모았어요',at:ts}
    ]:[{kind:'talk',who:'plop',text:'스레드 '+id+'의 대화',done:true}]}
   }
   if(/^\/jobs\/\d+$/.test(p))json=job(+p.split('/').pop());
   if(p.endsWith('/diff'))json=diff;
   if(p.endsWith('/file'))return r.fulfill({contentType:'text/html',body:'<title>결과</title><input aria-label="입력">'});
   if(p==='/files')json={items:[{name:'보고서.md',dir:false,size:104}]};
   if(p==='/files/read')json={text:'문서 내용',path:'보고서.md',etag:'abc'};
   if(p==='/term')json={terms:[]};
   if(p.startsWith('/term/job/'))json={data:'출력 확인',next:11,alive:false,exit:0};
   return r.fulfill({json});
  });
  page.setDefaultTimeout(3500);
  await page.goto(origin,{waitUntil:'domcontentloaded'});
  const l=s=>page.locator('#studio '+s),doIt=(name,scope='')=>l(scope+' [data-do="'+name+'"]').first().click();
  const wait=ms=>page.waitForTimeout(ms),thread=n=>l('.leaf[data-id="'+n+'"]').click();
  await l('#shell').waitFor();
  await l('#home-drop').waitFor();   // 켜면 홈: 큰 물방울과 맡기는 칸
  const seen=v=>page.evaluate(v=>v?localStorage.setItem('plop.desktop.1.answer',v):localStorage.getItem('plop.desktop.1.answer'),v);
  await page.waitForFunction(()=>localStorage.getItem('plop.desktop.1.answer')==='302',null,{timeout:9000});   // 처음 여는 기기에서는 있던 답을 모두 본 것으로 친다(첫 상태가 온 뒤, 2.4초마다 도는 차례에 적힌다)
  await l('#home-drop').click();await wait(200);assert(await l('#home-say').isHidden());
  await seen('301');await l('#home-drop').click();await l('#home-say').waitFor();
  assert.equal(await l('#home-say').innerText(),'작업실 답변');assert.equal(await seen(),'302');
  await l('#home-drop').click();assert(await l('#home-say').isHidden());
  console.log('PASS the drop speaks only an answer that has not been read');
  assert.equal(await l('#rail .nav[aria-current=page],#rail .nav.on').first().innerText(),'홈');
  // StudioMenuGlyph.home is PlopSymbolSmall. Cropping the wordmark loses its small-size detail.
  const art=async p=>require('node:crypto').createHash('sha256').update(await p.getAttribute('d')).digest('hex');
  const logo=l('#rail [data-do=home] .sym');
  assert.equal(await logo.getAttribute('viewBox'),'0 0 100 100');
  const symbolSize=await logo.boundingBox();
  assert.deepEqual([symbolSize.width,symbolSize.height],[21,21]);
  assert.equal(await art(logo.locator('path')),'efb3fb60fecab82dd213ee41904e70f800b7ef7fd47b8997c78646d5e349838a');
  assert.equal(await art(l('#bar .brand .logo path').first()),'de852e1a2cb886bb3394e4b33f48b965d1ccf287f08919c09bfd3b77d2671534');
  assert.equal(await art(l('#rail [data-do=main] path')),'c7b082cea996a4c4867ea49b93e7d7256b66fe47504225d5748b36f7ff5f386b');
  // 홈에서 뜬 한도 알림이 사라지기 전에 대화로 옮겨도 작성칸을 따라간다.
  const limit={key:'claude:five',level:'warn',text:'Claude 5시간 한도를 88% 썼어요'};
  await page.evaluate(async limit=>{
   const state=await (await fetch('/state')).json();
   window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify({...state,limit})}));
  },limit);
  const notice=l('#toast').filter({hasText:limit.text});
  const checkNotice=async()=>{
   await notice.waitFor();
   // 새 창 크기가 반영된 첫 화면을 그린 다음 잰다.
   await page.evaluate(()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done))));
   const [n,c,log]=await Promise.all([notice.boundingBox(),l('#composer').boundingBox(),l('#log').boundingBox()]);
   const delta=n.x+n.width/2-(c.x+c.width/2);
   assert(Math.abs(delta)<1,'한도 알림과 작성칸의 중심 차이 '+delta);
   assert(Math.abs(c.y-n.y-n.height-12)<1,'한도 알림은 작성칸 바로 위에 둔다');
   if(log)assert(log.y+log.height<=n.y+1,'한도 알림이 대화 끝 단추를 가리지 않는다');
  };
  await checkNotice();
  await doIt('main','#rail');
  await l('#messages .work-row').first().waitFor();
  await checkNotice();
  await doIt('sidebar','#bar');await checkNotice();
  await doIt('sidebar','#bar');await checkNotice();
  await page.setViewportSize({width:1152,height:760});await checkNotice();
  await page.setViewportSize({width:1440,height:900});await checkNotice();
  await notice.getByRole('button',{name:'보기'}).click();
  await page.locator('#wd .settings-layer [data-act=setback]:visible').click();
  await notice.waitFor({state:'hidden'});
  assert.equal(await l('#decision').evaluate(e=>getComputedStyle(e).marginBottom),'0px');
  console.log('PASS limit notice follows the composer from home to work and across sidebar changes');
  assert.equal(await l('#messages img').count(),0);
  const rows=l('#tree .leaf[data-do=thread]');
  assert.deepEqual(await rows.evaluateAll(nodes=>nodes.map(n=>Number(n.dataset.id))),threads.map(t=>t.id));
  assert.deepEqual(await rows.locator('.state').evaluateAll(nodes=>nodes.map(n=>[Number(n.closest('.leaf').dataset.id),n.dataset.state])),
    [[1,'me'],[2,'run'],[3,'new'],[4,'wait']]);
  // 이미 본 일도 목록에 남고, 완료 상태는 읽어 주되 별도 표시는 붙이지 않는다.
  const done=l('#tree .leaf[data-id="5"]');
  assert(await done.isVisible());
  assert.match(await done.getAttribute('aria-label'),/ · 완료 · /);
  assert.equal(await done.locator('.state').count(),0);
  assert.equal(await l('.leaf .state svg').evaluate(n=>getComputedStyle(n).animationName),'none');
  assert.equal(await l('#tabs .chosen').innerText(),'프로젝트 대화');
  await doIt('fold');assert.equal(await l('.leaf').count(),0);
  // 같은 제목이어도 답을 기다리는 스레드는 질문 카드에만, 진행 중인 스레드는 작업 줄에만 남는다.
  assert.deepEqual(await l('#messages [data-do=thread]').evaluateAll(nodes=>nodes.map(n=>+n.dataset.id).sort()),[1,2]);
  assert(await l('#messages [data-turn] [data-do=thread][data-id="1"]').isVisible());
  assert(await l('#messages [data-ref="ask:42"]').getByText(threads[0].need.text,{exact:true}).isVisible());
  assert(await l('#messages .work-row [data-do=thread][data-id="2"]').isVisible());
  await doIt('fold');
  console.log('PASS phase priority and reduced motion, project toggle, duplicate names');
  const editor=l('#entry'),controls=l('#request-mode button');
  const compact=await l('#composer').boundingBox();
  assert(await controls.isVisible()&&await l('#working-folder button').isVisible());   // 12-22: 폴더와 권한은 늘 보인다
  await editor.click();
  const expanded=await l('#composer').boundingBox();
  assert.equal(expanded.height,compact.height);   // 눌러도 자리가 움직이지 않는다
  const folderControl=l('#working-folder button');
  assert.equal(await folderControl.textContent(),'');
  assert.match(await folderControl.getAttribute('aria-label'),/작업 폴더 · 자동 찾기/);
  assert(await l('#working-folder button svg').isVisible());
  assert.equal(await controls.innerText(),'');assert.match(await controls.getAttribute('aria-label'),/^권한 · Basic · 기본값$/);   // 기본값이면 방패만
  // StudioCompose에서 첨부와 전송은 32, 나머지 그림 단추는 28이다.
  for(const [buttons,size] of [['.inputActions :is(.send,[data-do="attach"])',32],['.inputActions :is(.icon,.tool):not(.send,.named,[data-do="attach"])',28]]){
    const hits=await l(buttons).evaluateAll(items=>items.filter(b=>b.offsetWidth).map(b=>[b.offsetWidth,b.offsetHeight]));
    assert(hits.length>0&&hits.every(([w,h])=>w===size&&h===size),JSON.stringify(hits))
  }
  assert.match(await l('.leaf .state[data-state=me]').first().evaluate(e=>[e,...e.querySelectorAll('*')].map(n=>getComputedStyle(n).backgroundColor).join(' ')+getComputedStyle(e,'::before').backgroundColor),/rgb\((248, 198, 0|255, 214, 10)\)/);
  await page.keyboard.press('Escape');
  assert(await folderControl.isVisible()&&await controls.isVisible());
  await editor.click();
  console.log('PASS gold My Turn, icon-only folder and permission that stay in place');
  await doIt('request-mode');
  const popup=await l('.sheet').boundingBox();
  assert(popup.y+popup.height<=expanded.y+1&&expanded.y-popup.y-popup.height<18);
  assert(await l('.sheet [data-level=manual]').isVisible());
  await page.keyboard.press('Escape');
  assert(await editor.evaluate(el=>el.getRootNode().activeElement===el));
  assert(!writes.some(([p])=>p==='/permissions'||p==='/capture'));
  console.log('PASS controls on focus, anchored menu, Escape returns to the input');
  await l('#entry').focus();await page.keyboard.type('왜? 1/2');assert.equal(await l('#entry').inputValue(),'왜? 1/2');   // 한 글자 단축키(?, /)가 치던 글을 가로채지 않는다
  await l('#entry').fill('프로젝트 초안');
  await thread(1);await l('#entry').fill('첫 초안');await thread(2);await wait(580);
  assert.match(await l('#messages').innerText(),/스레드 2의 대화/);
  assert.doesNotMatch(await l('#messages').innerText(),/스레드 1의 대화/);
  const detail=page.waitForRequest(r=>new URL(r.url()).pathname==='/threads/4');
  await thread(4);
  assert.equal(new URL((await detail).url()).searchParams.get('cards'),'3');
  await l('#messages .rc-lead').waitFor();
  assert.deepEqual(await l('#messages').locator('.message,.rc-lead').allInnerTexts(),['표로 정리해 줘','바로 시작할게요.','표 하나로 모았어요']);
  console.log('PASS a line that became work is shown once, above its work');
  await thread(1);assert.equal(await l('#entry').inputValue(),'첫 초안');
  await doIt('project','#tabs');assert.equal(await l('#entry').inputValue(),'프로젝트 초안');
  await l('#entry').focus();await l('#entry').dispatchEvent('keydown',{key:'Enter',code:'Enter',isComposing:true});
  assert(!writes.some(([p])=>p==='/capture'||p.endsWith('/assign')));
  console.log('PASS draft isolation, out-of-order replies and Korean composition');
  await doIt('request-mode');await l('[data-level=super]').click();
  assert.match(await l('.sheet').innerText(),/이번만 Super/);
  await doIt('mode-back');await l('[data-level=read]').click();
  assert.equal(await l('#request-mode').textContent(),'읽기 전용');
  await thread(1);assert.equal(await l('#request-mode').textContent(),'');assert.match(await controls.getAttribute('aria-label'),/Auto/);
  await doIt('project','#tabs');await doIt('send');
  const picker=page.locator('.folder-picker');
  await picker.locator('#fp-list button').first().waitFor();
  await page.keyboard.press('Escape');await wait(140);
  assert.equal(await picker.count(),0);assert.equal(await l('#entry').inputValue(),'프로젝트 초안');
  assert.equal(await l('#request-mode').textContent(),'읽기 전용');
  assert(!writes.some(([p])=>p==='/capture'||p.endsWith('/assign')));
  await doIt('work-folders');
  await l('[data-do=set-folder][data-i="0"]').waitFor();
  assert.match(await l('.sheet').innerText(),/^작업 폴더\s+자동 찾기/);
  await l('[data-do=find-folder]').click();
  const lookup=picker.locator('input[type=search]');
  const pendingSearch=page.waitForRequest(r=>r.url().endsWith('/workfolders')&&r.postDataJSON()?.query==='느린 검색');
  await lookup.fill('느린 검색');await pendingSearch;
  await lookup.fill('공연');
  await picker.locator('[data-act=pick]').filter({hasText:'공연'}).waitFor();
  await wait(1010);
  assert.equal(await picker.locator('[data-act=pick]').count(),1);
  assert.match(await picker.locator('#fp-list').innerText(),/공연/);
  await lookup.clear();await picker.locator('[data-act=pick]').nth(2).waitFor();
  assert.equal(await picker.locator('[data-act=ref]').count(),0);   // 작업 폴더를 고른 뒤에만 참고를 더한다
  await picker.locator('[data-act=pick]').first().click();
  assert.equal(await picker.count(),0);   // 한 번 누르면 고르고 닫힌다
  await doIt('work-folders');await l('[data-do=find-folder]').click();
  await picker.locator('[data-act=ref][data-i="2"]').click();
  assert(await picker.locator('[data-act=close]').isHidden());
  await picker.locator('[data-act=ok]').click();
  assert.match(await folderControl.getAttribute('aria-label'),/별빛 \+1/);
  console.log('PASS Super confirmation, permission isolation, cancel preserves draft and folder selection');
  const openScope=async()=>{await doIt('attach','#composer');await doIt('scope','#layer')};
  await openScope();
  await l('[data-do=target][data-id="1"]').click();await l('[data-instruction="0"]').fill('첫 작업');
  await l('[data-do=target][data-id="2"]').click();await l('[data-instruction="1"]').fill('다른 작업');
  await doIt('set-scope');
  assert.equal(await l('#scope').innerText(),'2개 스레드');
  await doIt('scope','#scope');
  assert.deepEqual(await l('#instructions textarea').evaluateAll(nodes=>nodes.map(n=>n.value)),['첫 작업','다른 작업']);
  await doIt('set-scope');await doIt('send','#composer');await wait(360);
  assert.equal(await l('#entry').inputValue(),'프로젝트 초안');
  await doIt('send');await wait(600);
  const parts=writes.filter(([p])=>p.endsWith('/assign')).map(([,b])=>b);
  assert.equal(parts[0].perm,'read');assert.equal(parts[1].perm,'read');
  assert.deepEqual(parts[0].folder,{path:'/Users/test/개발/별빛',stamp:'0-0',refs:[{path:'/Users/test/자료/공연',stamp:'0-2'}]});
  assert.deepEqual(parts[1].folder,parts[0].folder);
  assert.equal(await l('#request-mode').textContent(),'');
  assert.equal(await l('#working-folder').textContent(),'');
  assert.match(await folderControl.getAttribute("title"),/자동 찾기/);
  assert.equal(parts.length,2);assert.equal(parts[0].rid,parts[1].rid);
  assert.deepEqual(parts[0].targets.map(t=>[t.id,t.instruction]),[[1,'첫 작업'],[2,'다른 작업']]);
  assert.equal(await l('#entry').inputValue(),'');
  console.log('PASS separate instructions, review, ambiguous response and retry token');
  if(await l('#shell.no-inspector').count())await doIt('inspector','.panels');
  await doIt('beside-ends','#beside-body');
  const finished=l('#beside-body [data-do=beside][data-id="5"]');
  assert.equal(await finished.locator('.state').count(),0);
  await finished.click();await doIt('look','#beside-head');
  await l('[data-do=inspect-tab][data-tab=changes]').click();
  await l('[data-do=change][data-i="0"]').click();
  assert.match(await l('.code-line.add').innerText(),/부분 0/);
  await doIt('checked');await l('[data-do=change][data-i="1"]').click();await l('.code-line.add').click();
  await l('.line-note textarea').fill('문구 확인');
  const saved=page.waitForRequest(r=>r.method()==='POST'&&r.url().endsWith('/jobs/105/notes'));
  await doIt('note-keep');
  assert.deepEqual((await saved).postDataJSON(),{at:{kind:'line',path:'two.html',line:14,quote:'바뀐 부분 1',old:false},say:'문구 확인'});
  assert.match(await l('#inspect-footer').innerText(),/1 \/ 2/);
  await l('[data-do=inspect-tab][data-tab=files]').click();await doIt('read-file');await l('.source .code-line').first().click();
  const projectDraft=await editor.inputValue();
  assert.match(projectDraft,/보고서.md · 1행/);
  await l('[data-do=inspect-tab][data-tab=terminal]').click();
  await l('.terminal .cmds[data-job="105"]').waitFor();
  await l('.term-tabs').getByRole('button',{name:'나온 그대로'}).click();
  await l('.terminal pre').filter({hasText:'출력 확인'}).waitFor();
  assert(!writes.some(([p])=>p==='/term'||p.includes('/input')));
  await l('[data-do=inspect-tab][data-tab=preview]').click();
  await l('.device iframe').waitFor();
  assert.equal(await l('.device iframe').getAttribute('sandbox'),'allow-scripts');
  const field=page.frameLocator('#output iframe').getByRole('textbox',{name:'입력'});
  await field.waitFor();await doIt('locate');
  assert.match(await l('#metrics').innerText(),/390 × 844/);
  await field.click();await page.getByRole('button',{name:'1번 표시',exact:true}).waitFor();
  await doIt('locate');assert.equal(await editor.inputValue(),projectDraft);
  console.log('PASS review per file, line quotes, file view, read-only job log and preview coordinates');
  const searchTerm='AI Music_Poster.PDF',beforeSearch=await editor.inputValue();
  await page.keyboard.press('Control+k');await l('#query').fill(searchTerm);await wait(350);
  await l('#query').press('Enter');
  assert.equal(await editor.inputValue(),beforeSearch);
  const append=l('[data-do=append-query]');
  await append.focus();await append.press('Enter');
  assert.equal(await editor.inputValue(),beforeSearch+(beforeSearch&&!/\s$/.test(beforeSearch)?' ':'')+searchTerm);
  await editor.fill(beforeSearch);
  await page.keyboard.press('Control+k');await l('#query').fill('다른 이름 2');
  await l('#matches').getByRole('button',{name:'다른 이름 2 열기'}).click();await wait(350);
  assert.match(await l('#messages').innerText(),/스레드 3의 대화/);
  assert(writes.some(([p])=>p==='/threads/3/seen'));
  const menu=async name=>{await l('.leaf[data-id="5"]').click({button:'right'});await page.locator('.sb-menu button').filter({hasText:name}).click()};
  await menu('메모 남기기');await page.locator('#ctx-home input').fill('늘 짧게');await page.keyboard.press('Enter');
  await l('#toast').getByText('메모를 남겼어요').waitFor();
  await menu('보관');await l('#toast').getByText('보관했어요').waitFor();await l('#toast button').click();
  await l('#toast').getByText('되돌렸어요').waitFor();
  assert.deepEqual(writes.filter(([p])=>/^\/threads\/5\/(memo|archive)$/.test(p)).map(([,b])=>b),[{text:'늘 짧게'},{on:true},{on:false}]);
  console.log('PASS a thread menu shows its box and its undo above the new screen');
  await doIt('preferences','#rail');
  await page.locator('#wd .settings-rail [data-v=look]').click();await page.locator('#wdS [data-s3=view]').first().waitFor();
  await page.locator('#wd .settings-layer [data-act=setback]:visible').click();await wait(250);
  await doIt('memo','#rail');await l('#library').waitFor();await doIt('auto','#rail');await l('#library .doc').waitFor();
  await doIt('main','#rail');await l('#entry').waitFor();
  console.log('PASS search, seen on explicit navigation, preferences and return to workspace');
  for(const [width,height] of [[1920,1080],[1440,900],[1280,800],[1120,720],[1024,768],[901,620],[390,844],[1440,900]]){
   await page.setViewportSize({width,height});await wait(180);
   if(width<=900){assert(!(await l('#shell').isVisible()));continue}
   await l('#entry').waitFor();
   const bounds=await l('#shell').evaluate(shell=>['#entry','#panes','#bar','.send','#output','#dock'].map(s=>{
    const el=shell.querySelector(s),b=el.getBoundingClientRect();return[s,b.left,b.right,b.top,b.bottom,el.scrollWidth-el.clientWidth]
   }));
   for(const [s,x,y,top,bottom,over] of bounds){
    assert(x>=-1&&y<=width+1&&top>=-1&&bottom<=height+1&&over<=2,[width,s,x,y,top,bottom,over].join(' '));
   }
  }
  console.log('PASS resizing and phone switch');
  if(!(await l('.leaf[data-id="1"]').isVisible())){await doIt('main','#rail')}
  await thread(1);await l('#entry').fill('현재 스레드에서 공통 요청');
  await l('#upload').setInputFiles({name:'확인.txt',mimeType:'text/plain',buffer:Buffer.from('내용')});
  await openScope();await doIt('all-targets');await doIt('set-scope');
  assert.equal(await l('#entry').inputValue(),'현재 스레드에서 공통 요청');
  assert.match(await l('#attached').innerText(),/확인.txt/);
  assert.match(await l('#scope').innerText(),/프로젝트 전체/);
  await doIt('scope','#scope');await doIt('thread-only');await doIt('set-scope');
  assert.equal(await l('#scope button').innerText(),'이 스레드');
  await openScope();assert(await l('[data-do=thread-only][aria-pressed=true]').isVisible());
  await doIt('all-targets');await doIt('set-scope');await doIt('send','#composer');
  await wait(400);
  const request=writes.find(([p])=>p==='/capture')?.[1];
  assert(request&&request.room===project&&!request.thread&&request.files[0].name==='확인.txt');
  assert.equal(await editor.inputValue(),projectDraft);
  await doIt('project-menu');await doIt('general');await l('#home-drop').waitFor();
  await l('#side-tabs [data-k=talk]').click();
  await l('#side-body .answer').first().waitFor();
  const reply=l('#side-body .message.response').first();
  assert.equal((await reply.innerText()).trim(),'작업실 답변');
  assert.match(await reply.getAttribute('title'),/09:10/);
  assert.equal(await reply.locator('.logo,.byline,time,.aiName').count(),0);
  assert(await reply.evaluate(el=>{
   const answer=el.querySelector('.answer'), box=el.getBoundingClientRect(), body=answer.getBoundingClientRect();
   return Math.abs(body.left-box.left)<1 && Math.abs(body.top-box.top)<1 && getComputedStyle(answer).textAlign==='left';
  }));
  console.log('PASS changing recipients, attachments and project draft, general conversation');
  assert.deepEqual(errors,[]);
 }finally{await browser.close()}
}
test().catch(e=>{console.error(e);process.exitCode=1})
