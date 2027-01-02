// 한 대화에 실행 중인 일과 대기 중인 일이 함께 있는 경우. 페이지 원본 또는 패키지에서 꺼낸 웹을 검사한다.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright');
const sample=require('./draft_skip_browser_test.cjs'),stream=require('./stream_fixture.cjs');
const origin='https://plop.test',src=path.resolve(__dirname,'../web'),web=path.resolve(process.argv[2]||src);
async function check(browser,width,reduce){
 const wide=width>900,{data,state,ask}=sample();ask(null);
 const page=await browser.newPage({viewport:{width,height:865},colorScheme:reduce?'dark':'light',
   hasTouch:!wide,serviceWorkers:'block',reducedMotion:reduce?'reduce':'no-preference'});
 const row=data['/threads'].threads[0],errors=[];
 const next=reduce?'물방울의 모든 소리에 맞춰 진동과 버튼 움직임을 확인하고 이전 설정 복원하기 '+'a'.repeat(96):'버튼마다 다른 진동 맞추기',now='소리별 재생과 설정을 확인하고 녹음에서 빠진 효과음 한 가지만 다시 재생하고 있어요';
 const plan=['시험 화면 정리','소리 모으기','효과음 찾기','재생과 설정 점검'].map((t,i)=>({t,s:['d','d','c','w'][i]}));
 const later=[{t:'이미 반영한 부분 확인',s:'w'},{t:'진동 맞추기',s:'w'}];
 const first={kind:'step',job:103,ai:'codex',s:'r',t:'소리 점검',plan,at:Date.now()/1000-507,now};
 const second={kind:'step',job:104,ai:'gemini',s:'w',t:next,plan:later,now:'같은 스레드 앞 일이 끝나면 시작'};
 Object.assign(row,{title:'버튼 소리와 진동',phase:'run',steps:[first,second],need:null,now});
 data['/threads/3']={...row,items:[first,second]};
 state.jobs=[{id:103,title:first.t,now,status:'running',step:2,engine:'codex',plan,next_count:1,thread_title:row.title},
   {id:104,title:next,status:'queued',wait_why:second.now,engine:'gemini',step:1,plan:later,after_job:103}];
 state.worker='running';state.inbox={count:0,pending:[],running:[row]};data['/inbox']={me:[],running:[row],new:[]};
 for(const job of state.jobs)data['/jobs/'+job.id]={job};
 page.setDefaultTimeout(8100);
 page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(stream,state);
 await page.route('**/*',r=>{
  const u=new URL(r.request().url()),p=decodeURIComponent(u.pathname);
  if(u.origin!==origin)return r.abort();
  if(['/','/app.js','/i18n.js'].includes(p)&&fs.existsSync(web+(p==='/'?'/index.html':p)))return r.fulfill({path:web+(p==='/'?'/index.html':p)});
  if(p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:src+p});
  return r.fulfill({json:data[p]||{ok:true}});
 });
 try{
  await page.goto(origin);
  if(wide){
   await page.locator('#studio #rail [data-do=main]').click();
   await page.locator('#studio .leaf[data-id="3"]').click();
  }else await page.waitForFunction(()=>window.plopWide?.openJob(103));
  const active=page.locator('.rc-step[data-card="step:103:1"]:visible').last();
  const wait=page.locator('.rc-step[data-card="step:104:1"]:visible').last();
  // 하는 일은 입력창 위 한 줄에서 하나씩 연다. 볼 때마다 그 일을 먼저 고른다.
  const see=async id=>{
   const line=page.locator('.thread-line:visible').last(),card=line.locator(`[data-card="step:${id}:1"]`);
   if(await card.count())return;
   await line.locator('[data-line=list]').last().click();
   await line.locator(`[data-line="step:${id}:1"]`).click();
   await card.waitFor();
  };
  const part=(id,el)=>Object.fromEntries(['getAttribute','innerText','evaluate','click','tap','press'].map(f=>[f,async(...a)=>{await see(id);return el[f](...a)}]));
  await page.locator('.thread-line:visible [data-line=list]').last().waitFor();await page.evaluate(()=>document.fonts.ready);
  const fold=part(103,active.locator('[data-rc=fold]')),waiting=part(104,wait.locator('[data-rc=fold]'));
  // 눌러 연 일은 단계까지 보인다. 직접 접으면 다른 일을 보고 와도 접혀 있다.
  assert.equal(await waiting.getAttribute('aria-expanded'),'true');await waiting.click();
  assert.equal(await fold.getAttribute('aria-expanded'),'true');
  assert.match(await fold.innerText(),/4단계 중 3단계/);
  assert.equal(await active.locator('li[aria-current=step] b').innerText(),plan[2].t);
  assert.equal(await active.locator('.rc-bar i').count(),4);
  // 멈추기 위의 작업 문장만 강조한다. 단계 이름을 눌러도 빛이 옮겨 가지 않는다.
  const status=active.locator(':scope > .rc-head > .rc-lead');
  const checkStatus=async()=>{
   const actual=await status.evaluate(el=>{
    const text=el.querySelector('.tc-title')||el,css=getComputedStyle(text);
    const light=text.getAnimations().find(a=>a.animationName==='rc-progress-light');
    const positions=light?[0,750,1510,2400].map(t=>{
     light.currentTime=t;return Math.round(parseFloat(css.backgroundPositionX));
    }):[];
    return [css.fontSize,css.fontWeight,positions,light?css.backgroundClip:null];
   });
   // 좁은 웹은 반짝임 없이 진행 문구가 그대로 보인다. 넓은 창에서만 빛이 흐른다.
   const glows=wide&&!reduce;
   assert.deepEqual(actual,['19px','640',glows?[100,50,0,0]:[],glows?'text':null]);
   if(!wide)assert.equal(await status.evaluate(el=>{
    const css=getComputedStyle(el.querySelector('.tc-title')||el);
    return css.backgroundImage==='none'&&css.webkitTextFillColor===css.color&&css.color!=='rgba(0, 0, 0, 0)';
   }),true);
  };
  await active.locator('li b').first().click();
  assert.equal(await status.textContent(),now);
  await checkStatus();
  // 폰에서 세 줄로 길어진 상태 문장 위로 마지막 단계가 잘리지 않는다.
  await active.locator('.rc-fold>div').evaluate(el=>Promise.all(el.parentElement.getAnimations().map(a=>a.finished)));
  assert(await active.locator('.rc-fold>div').evaluate(el=>el.scrollHeight<=el.clientHeight+1));
  assert.deepEqual(await active.locator('li b').evaluateAll(rows=>rows.map(el=>getComputedStyle(el).fontSize)),
    Array(4).fill(wide?'14px':'15px'));
  assert.equal(await active.locator('.rc-way [data-progress-light]').count(),0);
  await active.locator('li b').first().click();
  assert.equal(await waiting.getAttribute('aria-expanded'),'false');
  assert.equal(await wait.locator('.rc-next').innerText(),next);
  assert(!(await wait.innerText()).includes(second.now));
  const dot=active.locator('.rc-bar i.now.run');
  const read=()=>see(103).then(()=>dot.evaluate(el=>{
    const a=el.getBoundingClientRect(),b=el.parentElement.getBoundingClientRect(),s=getComputedStyle(el,'::after');
    return {distance:a.top-b.top,name:s.animationName,scale:s.scale,box:getComputedStyle(el).overflow};
  }));
  for(const size of [width,width-48,width]){
   await page.setViewportSize({width:size,height:862});
   const q=await waiting.evaluate(el=>{
     const line=el.closest('.thread-line'),title=line.querySelector('.rc-next'),row=el.closest('.rc-top');
     const more=row.querySelector('[data-rc=job]').getBoundingClientRect(),r=title.getBoundingClientRect();
     return {label:title.textContent,count:line.innerText.split(title.textContent).length-1,
       fits:[title,row,line].every(n=>n.scrollWidth<=n.clientWidth+1)&&title.scrollHeight<=title.clientHeight+1,
       below:r.top>=more.bottom&&r.right<=more.right+1,wrap:r.height>24};
   });
   assert.equal(q.label,next);assert(q.count===1&&q.below&&q.fits,JSON.stringify(q));
   if(reduce&&!wide)assert(q.wrap,'긴 이름이 한 줄에서 잘려요');
   const r=await read();assert(Math.abs(r.distance)<1);assert.equal(r.box,'hidden');
   assert.equal(r.name,reduce?'none':'rc-fill');
   // 회전하면 고리의 바깥 크기는 달라져도 중심은 단계 이름과 꺾쇠에 맞아야 한다.
   const marks=await active.evaluate(el=>{
     const rect=s=>el.querySelector(s).getBoundingClientRect();
     const mid=r=>r.left+r.width/2,center=r=>r.top+r.height/2;
     const ring=rect('[aria-current=step] .rc-ring'),name=rect('[aria-current=step] b');
     return {right:rect('.rc-lead').right-mid(ring),top:center(ring)-center(name),
       detail:mid(rect('[data-rc=job] svg'))-mid(ring),check:mid(rect('li small svg'))-mid(ring),
       indent:name.left-rect('.rc-lead').left,motion:getComputedStyle(el.querySelector('.rc-ring')).animationName};
   });
   for(const delta of [marks.right-8,marks.top,marks.detail,marks.check,marks.indent])
     assert(Math.abs(delta)<1,JSON.stringify({size,marks}));
   assert.equal(marks.motion,reduce?'none':'rc-turn');
  }
  if(process.env.SHOTS)await page.screenshot({path:path.join(process.env.SHOTS,'way-'+width+(reduce?'-dark':'')+'.png')});
  await waiting.click();await page.waitForTimeout(310);
  assert.equal(await waiting.getAttribute('aria-expanded'),'true');
  assert((await wait.innerText()).includes(later[0].t));
  assert.equal(await fold.getAttribute('aria-expanded'),'true');await fold.click();
  assert.equal(await fold.getAttribute('aria-expanded'),'false');
  await active.locator('.rc-current',{hasText:plan[2].t}).waitFor();
  await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state);
  await page.waitForTimeout(310);
  assert.equal(await fold.getAttribute('aria-expanded'),'false');
  assert.equal(await waiting.getAttribute('aria-expanded'),'true');await see(103);
  // 넓은 화면은 줄이지 않은 글을 "자세히 보기"의 오른쪽 끝까지, 폰은 줄인 글을 그대로 보인다.
  const full="Gemini가 계획을 함께 봤어요: 원문에 적힌 '기조' 자료가 빠져 있어 전체 지시문과 3번 미션, 통과 기준에 넣고 순서도 다시 맞췄어요";
  const cut=full.slice(0,58)+'…';
  for(const [text,whole] of [[cut,full],['글꼴과 여백을 모두 살피고 있어요. 이어서 화면마다 줄이 맞는지도 하나씩 견주고 있어요','']]){
   for(const it of [first,state.jobs[0]]){it.now=text;if(whole)it.now_full=whole;else delete it.now_full}
   row.now=text;state.jobs[0]={...state.jobs[0]};
   data['/threads/3'].items=[{...first},second];
   await page.evaluate(s=>{window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)}));window.dispatchEvent(new Event('plop-work-changed'))},state);
   const want=(wide&&whole||text).split('. ')[0];
   await active.locator('.rc-lead',{hasText:want}).waitFor();
   assert.equal((await active.locator('.rc-lead').textContent()).replace(/\s+/g,' ').trim(),want);
   await checkStatus();
   const lead=await active.evaluate(card=>{
     const el=card.querySelector('.rc-lead'),more=card.querySelector('[data-rc=job] svg');
     return {gap:el.getBoundingClientRect().right-more.getBoundingClientRect().right,over:el.scrollWidth-el.clientWidth,wrap:getComputedStyle(el.querySelector('.tc-title')||el).textWrapStyle};
   });
   assert(Math.abs(lead.gap)<1&&lead.over<=1,JSON.stringify(lead));if(!whole)assert.equal(lead.wrap,wide?'pretty':'balance');
  }
  // 새 수량은 남기고 단계와 말끝만 다른 안내는 접거나 펼쳐도 한 번만 읽힌다.
  for(const news of ['효과음 세 개를 찾는 중','효과음을 찾는 중이에요.']){
   first.now=row.now=state.jobs[0].now=news;
   data['/threads/3'].items=[{...first},second];
   await page.evaluate(s=>{window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)}));window.dispatchEvent(new Event('plop-work-changed'))},state);
   const want=news.includes('세 개')?news:plan[2].t;
   await active.locator('.rc-lead',{hasText:want}).waitFor();
   assert.equal(await fold.getAttribute('aria-expanded'),'false');
   assert.equal((await active.innerText()).split(plan[2].t).length,2);
  }
  if(wide)await fold.press('Enter');else await fold.tap();
  await page.waitForTimeout(310);
  assert.equal(await fold.getAttribute('aria-expanded'),'true');
  assert.equal(await active.locator('.rc-lead:visible').count(),0);
  assert.equal((await active.innerText()).split(plan[2].t).length,2);
  // 일 자체가 실행 중이어도 아직 시작하지 않은 단계에는 현재 표시가 없어야 한다.
  const show=async (steps,news)=>{
   first.plan=state.jobs[0].plan=steps;
   first.now=row.now=state.jobs[0].now=news;
   data['/threads/3'].items=[{...first},second];
   await page.evaluate(s=>{window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)}));window.dispatchEvent(new Event('plop-work-changed'))},state);
   await active.locator('.rc-way li b',{hasText:steps.at(-1).t}).waitFor();
  };
  let round=0;
  for(const [title,news,same] of [
   ['숙소 비교표 만들기','숙소 비교표를 만드는 중이에요.',true],
   ['파일 열기','파일을 여는 중',true],
   ['사진 고르기','사진을 고르고 있어요',true],
   ['문서 확인하기','문서 확인 중',true],
   ['문서 확인 중','문서를 확인하는 중',true],
   ['쪽지 달기','쪽지를 다는 중입니다.',true],
   ['창 열기','창을 열고 있습니다',true],
   ['파일 열기','파일 두 개를 여는 중',false],
   ['노을 그리기','노 그리는 중',false],
   ['집 살기','집 사기',false],
   ['파일 열기','파일을 닫는 중',false],
  ]){
   round++;
   await show([{s:'c',t:title},{s:'w',t:'다음 단계 '+round}],news);
   assert.equal(await active.locator('li[aria-current=step] b').innerText(),title);
   assert.equal((await active.innerText()).includes(news.replace(/\.$/,'')),!same,title+' / '+news);
  }
  // 대화를 연 뒤에는 시작 시각이 고정돼 있으므로 화면 시계만 움직인다.
  await page.clock.setFixedTime(new Date((first.at+12)*1000));
  await show([{s:'c',t:'가게 찾기'}],'아침을 먹을 곳을 찾고 있어요');
  assert.equal((await fold.innerText()).trim(),'하는 중');
  assert.equal(await active.locator('.rc-ring:visible').count(),1);
  await active.locator('[aria-current=step] .rc-ring:visible').waitFor();
  await fold.click();
  await active.locator('.rc-fold').waitFor({state:'hidden'});
  await active.locator('.rc-top .rc-ring:visible').waitFor();
  await fold.click();
  await page.clock.setFixedTime(new Date((first.at+68)*1000));
  await show([{s:'c',t:'가게 고르기'}],'아침을 먹을 곳을 고르고 있어요');
  assert.equal((await fold.innerText()).trim(),'1분째');
  for(const states of ['ww','dww','fw','dd','w']){
   const steps=[...states].map((s,i)=>({s,t:states+' 단계 '+(i+1)}));
   await show(steps,'답변을 기다리고 있어요');
   assert.doesNotMatch(await fold.innerText(),/단계 중/);
   assert.equal(await active.locator('li[aria-current],.rc-bar .now,.rc-current,.rc-ring').count(),0);
   assert.match(await active.innerText(),/답변을 기다리고 있어요/);
  }
  // 이전 차례나 끝난 줄의 수와 관계없이 이번 차례의 실제 위치만 센다.
  const follow=[{s:'c',t:'지난 차례'},{s:'w',t:'자료 받기',followup:1},{s:'w',t:'표 만들기',followup:1}];
  await show(follow,'답변을 기다리고 있어요');
  assert.equal(await active.locator('li[aria-current]').count(),0);
  const home=page.locator('#labels .lab .m');
  assert(!(await home.allTextContents()).join(' ').includes('지난 차례'));
  assert.doesNotMatch(await fold.innerText(),/단계 중/);
  await show([...follow.slice(0,2),{s:'c',t:'사진 열기',followup:1}],'사진을 여는 중');
  assert.match(await fold.innerText(),/2단계 중 2단계/);
  assert.equal(await active.locator('li[aria-current=step] b').innerText(),'사진 열기');
  assert.equal(await active.locator('.rc-lead:visible').count(),0);
  assert.match((await home.allTextContents()).join(' '),/사진 열기/);
  if(wide){
   if(reduce)await show(follow,'답변을 기다리고 있어요');
   await page.locator('#studio button.tab[data-do=project]').click();
   const side=await page.locator('#studio #beside-body [data-do=beside][data-id="3"]:visible').innerText();
   if(reduce)assert.doesNotMatch(side,/\d+\/\d+단계/);
   else assert.match(side,/2\/2단계/);
  }
  assert.deepEqual(errors,[]);
  console.log(width,reduce?'reduce':'motion','PASS');
 }catch(e){console.error(width,errors,(await page.locator('body').innerText()).slice(-440));throw e}
 finally{await page.close()}
}
(async()=>{const browser=await chromium.launch({headless:true,chromiumSandbox:true,executablePath:process.env.CHROME});
 try{for(const reduce of [false,true])await Promise.all([390,1440].map(w=>check(browser,w,reduce)))}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
