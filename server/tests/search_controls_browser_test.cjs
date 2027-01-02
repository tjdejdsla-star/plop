// 실제 웹 조각을 띄운다. 합성 대화만 쓰고 요청은 메모리에서 받는다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const shotDir=process.env.SHOTS;
const project='여름 음악회', title='지금 하는 일 한눈에 보기';
const stem='여름 음악회 관람 신청 안내문 1학년 학부모용 ';
const filenames=[stem+'초안.md',stem+'최종본.md','시간표.txt',stem+'수정본 📚.hwpx',stem+'수정본 📚.hwpx'];
async function check(browser,width,dark){
  const page=await browser.newPage({viewport:{width,height:868},isMobile:width<900,hasTouch:width<900,
    serviceWorkers:'block',colorScheme:dark?'light':'dark',reducedMotion:width===320?'reduce':'no-preference'});
  const errors=[],writes=[],now=Math.floor(Date.now()/1000);
  const items=[title,'신청 페이지','초청 명단','공연 포스터','리허설 일정','안내 문구'].map((name,i)=>({
    id:i+1,job:i+12,title:name,project,updated:now-i*60,engine:'codex',phase:['done','me','run','new','later','done'][i],
    sub:['수정 완료','내 차례','중복 확인 중','시안 2개','일정 확정 대기','수정 완료'][i]}));
  items[1].need={kind:'missed',ref:'ask:23',text:'내 차례'};
  const files=filenames.map((name,i)=>({kind:'text',name,url:'/jobs/12/file'+i}));
  items[3].end={job:15,head:'두 가지 시안',show:[{kind:'doc',url:'/mock/poster-v1'},{kind:'doc',url:'/mock/poster-v2'}]};
  items[0].end={job:12,head:'두 가지 시안',show:[{kind:'doc',url:'/mock/poster-v1'},{kind:'doc',url:'/mock/poster-v2'}]};
  const result={kind:'result',id:12,job:12,line:1,latest:true,round:1,head:'안내문을 확인해 주세요',at:now-90,files,
    fin:{id:12,state:'working',say:'전달할 내용을 확인하고 있어요',sum:'2개 중 1개 통과',rows:[
      {n:1,mark:'pass',text:'날짜를 확인했어요',note:''},{n:2,mark:'human',text:'보낼 파일을 골라 주세요',note:'직접 보실 것'}]}};
  const state={jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],inbox:{pending:[items[1]],count:1,new:1},engines:[]};
  const data={'/state':state,'/inbox':{me:[items[1]],new:[items[3]],count:1},'/workbench':{version:1,items},
    '/projects/cards':{projects:[{name:project,state:'on',threads:items}]},'/threads':{threads:items},'/health':{ok:true},
    '/desktop':{version:1,items,projects:[{name:project}],permission:{level:'basic',level_threads:{}}},
    '/jobs/12':{job:{id:12,title,status:'done',file:files[0],show:[]}},'/jobs/12/diff':{files:[],sites:[]}};
  for(const t of items)data['/threads/'+t.id]={...t,items:t.id===1?[result]:[]};
  page.setDefaultTimeout(5500);
  page.on('pageerror',e=>errors.push(e.message.slice(0,160)));
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.addInitScript(x=>localStorage.setItem('plop4c',x),dark?'k':'w');
  await page.route('**/*',r=>{
    const req=r.request(),{origin,pathname:k}=new URL(req.url());
    if(origin!=='http://plop.test')return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:(process.env.PLOP_WEB||__dirname+'/../web')+k});
    if(k==='/capture')writes.push([k,req.postData()]);
    if(k==='/threads'&&new URL(req.url()).searchParams.get('project')==='-')return r.fulfill({json:{threads:[]}});
    if(req.method()==='POST'&&k.endsWith('/pin')){
      writes.push([k,req.postDataJSON().on]);
      items.find(t=>k==='/threads/'+t.id+'/pin').pinned=req.postDataJSON().on;
    }
    return r.fulfill({json:data[k]||{ok:true}});
  });
  const $=s=>page.locator(s+':visible').first(),wait=ms=>page.waitForTimeout(ms);
  const shot=async n=>{if(shotDir)await page.screenshot({path:shotDir+'/'+width+(dark?'-dark-':'-light-')+n+'.png'})};
  const drawer=async()=>{await $('.drshow').click();await wait(440)};
  const palette=async()=>{await drawer();await $('.dr-tools [data-act=pal]').click();await $('#palq').waitFor()};
  try{
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});await wait(580);
    const draft='공연 순서는 그대로 두고',term='AI Music_Poster.PDF';
    const text=$('#ta');await text.fill(draft);await wait(310);
    await drawer();await shot('more-drawer');
    const arrows=page.locator('.dr-result-row .dr-res:visible');
    const boxes=await arrows.evaluateAll(a=>a.map(b=>{
      const r=b.getBoundingClientRect(), target=b.getRootNode().getElementById(b.getAttribute('aria-controls'));
      const chat=b.previousElementSibling;
      return {left:r.left,ok:b.tagName==='BUTTON'&&b.tabIndex===0&&r.width>=44&&r.height>=44&&
        chat.matches('button[data-act="thread"]')&&chat.getBoundingClientRect().right<=r.left&&target?.inert};
    }));
    assert.equal(boxes.length,2);assert.ok(boxes.every(s=>s.ok&&s.left===boxes[0].left),JSON.stringify(boxes));
    const arrow=arrows.last(),fold=$('.dr-shots.open');
    await arrow.focus();await arrow.press('Enter');await wait(325);
    assert.equal(await arrow.getAttribute('aria-expanded'),'true');
    assert.equal(await fold.count(),1);assert.equal(await $('.th-pg').count(),0);
    assert.equal(await arrow.evaluate(b=>b===b.getRootNode().activeElement),true);
    await shot('drawer-open');await arrow.press('Space');await wait(335);
    assert.equal(await arrow.getAttribute('aria-expanded'),'false');assert.equal(await fold.count(),0);
    await arrow.tap();await wait(320);assert.equal(await fold.count(),1);
    await $('.dr-tools [data-act=pal]').click();
    const input=$('#palq'),add=$('#pal-draft');
    await input.fill(term);await wait(360);await shot('search');
    assert.equal(await $('#pall').innerText(),'검색 결과 없음');
    assert.equal(await add.innerText(),'초안 끝에 추가');
    await input.press('ArrowDown');await input.press('Enter');await wait(510);
    assert.equal(await text.inputValue(),draft);assert.ok(await input.isVisible());
    await shot('search-result');
    await add.focus();await add.press('Enter');await wait(520);
    assert.equal(await text.inputValue(),draft+' '+term);await shot('added');
    assert.equal(await $('#pal').count(),0);
    await text.fill('');await palette();await input.fill(term);
    assert.equal(await add.innerText(),'입력칸에 넣기');
    await add.tap();await wait(510);
    assert.equal(await text.inputValue(),term);
    await text.fill(draft+'\n');await palette();await input.fill('  PlOp  ');
    assert.ok(await $('#pall .pi').count());await add.click();await wait(500);
    assert.equal(await text.inputValue(),draft+'\nPlOp');
    assert.deepEqual(writes,[]);

    await drawer();await $('.dr [data-act=legacy][data-v=set]').click();await wait(470);
    const category=page.locator('#wd .settings-picker select');
    if(await category.isVisible())await category.selectOption('look');
    else if(await $('#wd .settings-rail [data-v=look]').count())await $('#wd .settings-rail [data-v=look]').click();
    await wait(510);await shot('settings');
    const groups=page.locator('#wdS[data-g=look] .s3g:visible');
    const widths=await groups.evaluateAll(a=>a.map(r=>[...r.children].map(b=>{
      const on=b.getAttribute('aria-pressed')==='true';
      return [b.offsetWidth,b.offsetHeight,b.scrollWidth<=b.clientWidth+1,b.scrollHeight<=b.clientHeight+1,
        on&&getComputedStyle(b,'::before').content!=='none'];
    })));
    assert.ok(widths.length>=3);
    for(const g of widths){
      assert.ok(g.every(([w,h,x,y])=>Math.abs(w-g[0][0])<=1&&h>=44&&x&&y),JSON.stringify(g));
      assert.equal(g.filter(r=>r.at(-1)).length,1);
    }
    await page.goto('http://plop.test/?lang=ko&view=thread:1#open=thread:1',{waitUntil:'domcontentloaded'});
    await $('.th-pg .add-media').click();
    const [chooser]=await Promise.all([page.waitForEvent('filechooser'),$('[data-media=clip]').click()]);
    await chooser.setFiles(['여름 음악회 안내문.pdf','무대 배치도.pdf'].map(name=>({name,mimeType:'application/pdf',buffer:Buffer.from('%PDF-1.4\n%%EOF')})));
    const preview=$('.draft-media .inspect:enabled'),remove=$('.draft-media .remove-picked');
    await preview.waitFor();await wait(420);await shot('attach');
    assert.ok(await $('.draft-media .picked').evaluate(e=>{
      const inspect=e.querySelector('.inspect'),p=inspect.getBoundingClientRect(),remove=e.querySelector('.remove-picked'),r=remove.getBoundingClientRect();
      return r.width>=44&&r.height>=44&&p.width>=44&&p.height>=44&&p.right<=r.left&&getComputedStyle(remove,'::after').content==='none';
    }));
    await preview.tap();await $('.attachment-review').waitFor();await $('.review-close').click();
    await wait(320);assert.equal(await page.locator('.draft-media .picked:visible').count(),2);
    await remove.tap();assert.equal(await page.locator('.draft-media .picked:visible').count(),1);
    assert.match(await preview.innerText(),/무대 배치도/);assert.equal(await $('.attachment-review').count(),0);
    assert.deepEqual(errors,[]);assert.deepEqual(writes,[]);
    console.log('PASS',width,dark?'dark':'light','draft, keyboard, disclosure, segments and attachment');
  }catch(e){await shot('failed');console.error(errors);throw e}finally{await page.close()}
}
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
  try{
    for(const width of (process.env.WIDTHS||'390,320').split(',').map(Number)){
      for(const dark of [false,true])await check(browser,width,dark);
    }
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
