// 같은 좁은 창에서 작업실·프로젝트·메모·대화를 오간다. 연습 자료를 사용하고 외부 연결은 막는다.
const assert=require('node:assert/strict');
const pw=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web',origin='https://plop.test';
const sample=require('./draft_skip_browser_test.cjs');
async function check(browser,width,dark){
  const {data,state,docs}=sample(),first=data['/threads'].threads[0];
  const now=first.updated, project='학교 소식';
  const other=['책 읽는 시간','가을 책장터'].map((title,i)=>({
    id:4+i,job:104+i,title,project,phase:i?'done':'run',updated:now-i,engine:'codex'}));
  const extra={name:project,state:'on',threads:other};
  data['/projects/cards'].projects.push(extra);
  data['/desktop'].projects.push({name:project});
  for(const list of [data['/threads'].threads,data['/workbench'].items,data['/desktop'].items])
    if(!list.includes(other[0]))list.push(...other);
  const all=data['/workbench'].items;
  all.splice(all.findIndex(r=>r.id===4)+1,0,
    {...other[0],id:10,job:110,title:'출석부',phase:'paused'},
    {...other[0],id:11,job:111,title:'식순',phase:'run'});
  const notes=['책방 그림','우리 학교','가을 소식'].map((title,i)=>({
    key:'n'+i,title,say:i?'':'웃음꽃',at:now-i,saved:now-i,applied:now-i,state:'done'}));
  data['/dig']={on:true,art:'none',found:[],kept:notes,installed:notes.map(n=>({...n,key:n.key+'a'})),past:{kept:[],installed:[]},bin:[]};
  data['/health']={features:{jobctl:1}};
  const step=job=>({kind:'step',job,round:1,t:job===104?'행사 사진 고르기':'글자 간격 조정',s:'r',ai:'codex',
    now:'사진 크기를 확인하고 있어요',plan:[{s:'d',t:'사진 찾기'},{s:'c',t:'사진 크기 확인'},{s:'w',t:'카드에 배치'}],at:now});
  data['/threads/4']={...other[0],items:[step(104)]};
  data['/threads/5']={...other[1],phase:'run',items:[step(105),step(106)]};
  const page=await browser.newPage({viewport:{width,height:844},isMobile:true,hasTouch:true,
    colorScheme:dark?'dark':'light',reducedMotion:'reduce',serviceWorkers:'block'});
  const errors=[],writes=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.setDefaultTimeout(8000);
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  // 모의 받아쓰기만 사용한다. 시작·취소·지연된 인식 결과를 확인하고 실제 음성은 읽지 않는다.
  await page.addInitScript(()=>{
    window.mics=[];
    window.SpeechRecognition=class {
      start(){window.mics.push(this);this.report=this.onresult}
      abort(){this.aborted=true}
      say(transcript){this.report({results:[[{transcript}]]})}
    };
  });
  await page.route('**/*',r=>{
    const req=r.request(),u=new URL(req.url()),p=decodeURIComponent(u.pathname);
    if(u.origin!==origin)return r.abort();
    if(p==='/')return r.fulfill({path:web+'/index.html'});
    if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
    if(req.method()==='POST')writes.push(p);
    if(p==='/threads'&&u.searchParams.has('project')){
      const project=u.searchParams.get('project');
      return r.fulfill({json:{threads:data[p].threads.filter(t=>t.project===project)}});
    }
    if(docs[p])return r.fulfill({contentType:'text/plain; charset=utf-8',body:docs[p]});
    return r.fulfill({json:data[p]||{ok:true}});
  });
  const vis=s=>page.locator(s+':visible'),one=s=>vis(s).first();
  const tap=s=>one(s).tap(),tab=k=>tap('.tb-t[data-v='+k+']');
  const bar='.pane:not([data-gone]) .phone-find';
  const q=one(bar+' input'),clear=one(bar+' .find-clear');
  async function layout(label){
    await one(bar+' input[placeholder="'+label+'"]').waitFor();
    assert.equal(await q.getAttribute('placeholder'),label);
    await page.evaluate(()=>document.fonts.ready);
    const metrics=await q.evaluate(el=>{
      const root=el.getRootNode(),pg=el.closest('.pg'),box=n=>n.getBoundingClientRect();
      const title=box(pg.querySelector('.lh-t')), search=box(el.closest('.phone-find'));
      const left=box(root.querySelector('.drshow')),tabs=box(root.querySelector('.wtabs'));
      const useful=[...pg.querySelectorAll('.lt2 .ib')].filter(n=>n.offsetWidth);
      const right=useful.length?box(useful.at(-1)):null;
      return {
        head:Math.round(title.x+title.width/2-innerWidth/2),
        edge:[left.x,left.width,left.height],right:right&&[innerWidth-right.right,right.width,right.height],
        field:[search.x,search.height,innerWidth-search.right],gap:tabs.top-search.bottom,
        overflow:pg.scrollWidth>pg.clientWidth+1,
        blur:[el.parentNode.parentNode,...useful,root.querySelector('.drshow')].some(n=>{
          const css=getComputedStyle(n);return (css.backdropFilter||css.webkitBackdropFilter||'none')!=='none';
        })
      };
    });
    assert.ok(Math.abs(metrics.head)<=1,label+' title');
    assert.deepEqual(metrics.edge,[12,44,44]);
    if(metrics.right)assert.deepEqual(metrics.right,[12,44,44]);
    const inset=Math.max(12,(width-760)/2);
    assert.deepEqual(metrics.field,[inset,46,inset]);
    assert.ok(metrics.gap>=4&&metrics.gap<=7,JSON.stringify(metrics));
    assert.equal(metrics.overflow||metrics.blur,false);
  }
  async function typeHangul(s){
    await q.focus();
    const field=await q.elementHandle();
    await field.evaluate((n,s)=>{
      n.dispatchEvent(new CompositionEvent('compositionstart',{bubbles:true}));
      for(const v of ['ㅎ',s]){
        n.value=v;n.dispatchEvent(new InputEvent('input',{bubbles:true,isComposing:true,data:v}));
      }
      n.dispatchEvent(new CompositionEvent('compositionend',{bubbles:true,data:s}));
      n.dispatchEvent(new InputEvent('input',{bubbles:true,data:s}));
    },s);
    assert.equal(await field.evaluate(n=>n.isConnected&&n.getRootNode().activeElement===n),true);
    assert.equal(await q.inputValue(),s);
    await field.dispose();
  }
  try{
    await page.goto(origin);
    assert.equal(await page.evaluate(()=>window.mics.length),0);
    const home=one('#composer .phone-go[data-control=mic]'),ta=one('#ta');
    await home.tap();await one('#composer [data-control=finish]').waitFor();
    await page.evaluate(()=>window.mics.at(-1).say('가을 행사'));
    await tap('#composer [data-control=finish]');
    await one('#send').waitFor();assert.equal(await ta.inputValue(),'가을 행사');
    await ta.fill('');await home.waitFor();
    await home.tap();
    await tab('workbench');await one('.wb-open').waitFor();
    await page.evaluate(()=>window.mics.at(-1).say('도착이 늦은 결과'));
    assert.ok(await page.evaluate(()=>window.mics.at(-1).aborted));
    assert.equal(await q.inputValue(),'');
    await layout('스레드 찾기');
    const running=vis('.wb-cap [data-v="하는 중"]');
    assert.equal(await running.count(),1);
    assert.deepEqual(await vis('.wb-open').evaluateAll(rows=>rows.map(n=>+n.dataset.id).filter(i=>[4,10,11].includes(i))),[4,11,10]);
    await running.tap();await one('.wb-open[data-id="11"]').waitFor({state:'hidden'});
    assert.ok(await one('.wb-open[data-id="10"]').isVisible());
    await running.tap();await one('.wb-open[data-id="11"]').waitFor();
    await typeHangul('책장터');await one('.wb-open[data-id="5"]').waitFor();
    assert.equal(await vis('.wb-open').count(),1);
    await clear.tap();await one('.wb-open[data-id="4"]').waitFor();
    await tab('projects');await one('.pjgo').waitFor();await layout('프로젝트와 일 찾기');
    const before=await vis('.projs .pjl').count();
    await typeHangul('학교');
    await one('.pjl[data-tid="4"]').waitFor();
    assert.equal(await vis('.projs .pjs').count(),1);
    await q.fill('책장터');await one('.pjl[data-tid="5"]').waitFor();
    assert.equal(await vis('.projs .pjl').count(),1);
    await q.fill('없는 <b>이름</b>');await one('.find-empty').waitFor();
    assert.equal(await vis('.find-empty b').count(),0);
    await page.keyboard.press('Escape');
    await one('.pjs').waitFor();assert.equal(await q.inputValue(),'');
    assert.equal(await vis('.projs .pjl').count(),before);
    await tab('memo');await one('.dg-none').waitFor();await layout('메모 찾기');
    assert.ok(await one('.dg-none').evaluate(n=>{
      const r=n.getBoundingClientRect(),b=n.parentNode.getBoundingClientRect();
      return Math.abs(r.top+r.height/2-b.top-b.height/2)<2;
    }));
    await tap('[data-act=mseg][data-v=kept]');await one('.dg-row').waitFor();
    await tap('.dg-head [data-k="kept-view"]');await one('.dg-tile').waitFor();
    await typeHangul('웃음꽃');assert.equal(await vis('.dg-tile').count(),1);
    await clear.tap();assert.equal(await vis('.dg-tile').count(),3);
    await tap('[data-act=mseg][data-v=installed]');await one('.dg-row').waitFor();
    await q.fill('학교');assert.equal(await vis('.dg-row').count(),1);
    await tap('[data-act=quick]');await one('.qadd input').waitFor();
    assert.equal(await one('.qadd input').inputValue(),'');
    await tap('[data-act=quick]');assert.equal(await q.inputValue(),'학교');
    await clear.tap();
    await page.waitForFunction(()=>window.plopWide?.openJob(103));
    await one('.th-pg .ph .mid[data-act=insp]').waitFor();
    assert.equal(await vis('.th-pg .ph [data-act=insp]').count(),1);
    const field=one('.th-pg .ft textarea'),voice=one('.th-pg .phone-go[data-control=mic]');
    await voice.tap();await one('.th-pg [data-control=finish]').waitFor();
    await page.evaluate(()=>window.mics.at(-1).say('가을'));
    assert.equal(await field.inputValue(),'가을');
    await field.fill('직접 고친 글');
    await page.evaluate(()=>window.mics.at(-1).say('예전 받아쓰기'));
    assert.equal(await field.inputValue(),'직접 고친 글');
    await one('.th-pg .snd').waitFor();
    await field.fill('');await voice.waitFor();
    assert.equal(await page.evaluate(()=>window.mics.length),3);
    const top=()=>one('.th-pg .th-bd').evaluate(n=>n.scrollTop);
    const y=await top();
    const head='.th-pg .ph .mid';
    await tap(head);
    const details=one('.th-pg .di');await details.waitFor();
    assert.ok(await details.evaluate(n=>{
      const r=n.getBoundingClientRect();
      return r.top>=44&&r.left>=10&&r.right<=innerWidth-10&&r.bottom<=innerHeight&&n.innerText.includes('이 스레드');
    }));
    await tap(head);await details.waitFor({state:'hidden'});
    await tap(head);await details.waitFor();
    await page.keyboard.press('Escape');await details.waitFor({state:'hidden'});
    assert.ok(Math.abs(await top()-y)<=1);
    assert.deepEqual(errors,[]);assert.deepEqual(writes,[]);
    await page.goto(origin+'/?single#open=thread:4');
    const idle=one('.th-pg [data-control="pause:104"]');
    await idle.waitFor();
    await field.fill('일정은 하루 뒤로');await one('.th-pg .snd').waitFor();
    assert.equal(await idle.count(),0);
    await field.fill('');await idle.tap();
    await one('.th-pg [data-control="resume:104"]').waitFor();
    assert.deepEqual(writes,['/jobs/104/pause']);
    await tap('.th-pg [data-control="resume:104"]');
    await idle.waitFor();
    await page.goto(origin+'/?several#open=thread:5');
    await tap('.th-pg [data-control=list]');
    await one('.thread-line [data-line="step:105:1"]').waitFor();
    assert.deepEqual(writes,['/jobs/104/pause','/jobs/104/resume']);
    assert.deepEqual(errors,[]);
    console.log('PASS',width,dark?'dark':'light','alignment IME filter restore empty memo details mic pause resume list');
  }catch(e){
    console.error(width,page.url(),errors,writes);
    if(process.env.SHOTS)await page.screenshot({path:process.env.SHOTS+'/'+width+'-list-fail.png'});
    throw e;
  }finally{await page.close()}
}
(async()=>{
  const browser=process.env.WK?await pw.webkit.launch({executablePath:process.env.WK}):
    await pw.chromium.launch(process.env.CHROME?{executablePath:process.env.CHROME}:{channel:process.env.PW_CHANNEL});
  try{
    for(const w of (process.env.WIDTHS||'320,390,760,900').split(',').map(Number))
      for(const dark of [false,true])await check(browser,w,dark);
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
