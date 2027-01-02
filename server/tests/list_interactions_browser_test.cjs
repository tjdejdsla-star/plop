// 실제 웹 조각을 띄운다. 합성 대화만 쓰고 요청은 메모리에서 받는다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const html=fs.readFileSync(process.env.PLOP_HTML||__dirname+'/../web/index.html','utf8');
const shotDir=process.env.SHOTS;
const project='여름 음악회', title='지금 하는 일 한눈에 보기';
const stem='여름 음악회 관람 신청 안내문 1학년 학부모용 ';
const filenames=[stem+'초안.md',stem+'최종본.md','시간표.txt',stem+'수정본 📚.hwpx',stem+'수정본 📚.hwpx'];
async function check(browser,width,dark){
  const page=await browser.newPage({viewport:{width,height:868},isMobile:width<=900,hasTouch:width<=900,
    serviceWorkers:'block',colorScheme:dark?'light':'dark',reducedMotion:width===320?'reduce':'no-preference'});
  const errors=[],writes=[],now=Math.floor(Date.now()/1000);
  const items=[title,'신청 페이지','초청 명단','공연 포스터','리허설 일정','안내 문구'].map((name,i)=>({
    id:i+1,job:i+12,title:name,project,updated:now-i*60,engine:'codex',phase:['done','me','run','new','later','done'][i],
    sub:['수정 완료','내 차례','중복 확인 중','시안 2개','일정 확정 대기','수정 완료'][i]}));
  items[1].need={kind:'missed',ref:'ask:23',text:'내 차례'};
  const files=filenames.map((name,i)=>({kind:'text',name,url:'/jobs/12/file'+i}));
  const result={kind:'result',id:12,job:12,line:1,latest:true,round:1,head:'안내문을 확인해 주세요',at:now-90,files,
    fin:{id:12,state:'working',say:'전달할 내용을 확인하고 있어요',sum:'2개 중 1개 통과',rows:[
      {n:1,mark:'pass',text:'날짜를 확인했어요',note:''},{n:2,mark:'human',text:'보낼 파일을 골라 주세요',note:'직접 보실 것'}]}};
  const state={jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],inbox:{pending:[items[1]],count:1,new:1},engines:[]};
  const data={'/state':state,'/inbox':{me:[items[1]],new:[items[3]],count:1},'/workbench':{version:1,items:[...items.slice(1),items[0]]},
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
    if(k==='/threads'&&new URL(req.url()).searchParams.get('project')==='-')return r.fulfill({json:{threads:[]}});
    if(req.method()==='POST'&&k.endsWith('/pin')){
      writes.push([k,req.postDataJSON().on]);
      items.find(t=>k==='/threads/'+t.id+'/pin').pinned=req.postDataJSON().on;
    }
    return r.fulfill({json:data[k]||{ok:true}});
  });
  const $=s=>page.locator(s+':visible').first(),wait=ms=>page.waitForTimeout(ms);
  const shot=async n=>{if(shotDir)await page.screenshot({path:shotDir+'/'+width+(dark?'-dark-':'-light-')+n+'.png'})};
  async function visit(route,selector){
    const viaDrawer=['workbench','memo'].includes(route);
    await page.goto('http://plop.test/?lang=ko&view='+route+(viaDrawer?'':'#open='+route),{waitUntil:'domcontentloaded'});
    if(viaDrawer){
      await $('.drshow').click();await wait(420);
      if(route==='workbench'){
        await shot('drawer');
        const me=$('.dr-chat[data-id="2"] .dr-phase');
        assert.equal(await me.getAttribute('aria-label'),'내 차례');
        assert.equal(await me.innerText(),'');
        assert.ok(await me.locator('.m-full').isVisible());
        const ring=$('.dr-chat[data-id="3"] .m-turn');
        assert.equal(await ring.evaluate(i=>getComputedStyle(i).animationName),width===320?'none':'wb-turn');
      }
      if(route==='memo'){await $('.dr-more').click();await wait(350)}
      await $('.dr [data-act="page"][data-v="'+route+'"]').click();
    }
    await $(selector).waitFor();await wait(500);
  }
  try{
    if(width<=900){
      await visit('workbench','.wb-open');
      const bar=selector=>$(selector).evaluate(b=>{
        const item=s=>b.querySelector(s), geom=x=>{const r=x.getBoundingClientRect();return [r.height,r.top+r.height/2]};
        const tab=item('[data-act=wbFilter],[role=tab]');
        return [geom(item('.lh-t')),geom(item('.lt2 .ib')),geom(tab),getComputedStyle(tab).fontSize];
      });
      const geometry=await bar('.work-desk');
      const open=$('.wb-open[data-id="2"]'),pin=$('.wb-slide[data-id="2"]');
      assert.equal(await pin.count(),0);
      assert.equal(await open.locator('.wb-note').count(),0);
      await shot('workbench');
      const client=await page.context().newCDPSession(page);
      const touch=(type,x=0,y=0)=>client.send('Input.dispatchTouchEvent',{type,touchPoints:['touchCancel','touchEnd'].includes(type)?[]:[{x,y}]});
      // The tab keeps its own original PlopBrand symbol. Dragging only previews a page until release.
      const hash=async el=>require('node:crypto').createHash('sha256').update(await el.getAttribute('d')).digest('hex');
      const mark=$('.tb-t .tb-mark');
      assert.equal(await hash(mark.locator('path')),'de852e1a2cb886bb3394e4b33f48b965d1ccf287f08919c09bfd3b77d2671534');
      assert.equal((await mark.boundingBox()).height,24);
      const active=$('.tb-t[aria-current=page]');
      assert.equal(await hash(active.locator('path')),'8125c731ad815abe702ecaaddc6eae05faf6912a7d08dfc049cda464ba1cf74e');
      const pos=await active.boundingBox(),x=pos.x+pos.width/2,y=pos.y+pos.height/2;
      await touch('touchStart',x,y);
      await touch('touchMove',x-20,y);await touch('touchMove',x-pos.width,y);
      await $('.tb-t.near[data-v=memo]').waitFor();
      assert.equal(await active.getAttribute('data-v'),'workbench');
      assert.equal(await hash($('.tb-t.near path')),'d565a2aa966277f2ab6c34bdc8225d082af34ba4218de8cca86b93b5954b055a');
      await touch('touchCancel');
      await $('.tb-t.near[data-v=workbench]').waitFor();
      assert.equal(await active.getAttribute('data-v'),'workbench');
      const swipe=async (dx,dy=0,cancel=false)=>{
        const r=await open.boundingBox(), x=r.x+r.width*(dx>0?.30:.73), y=r.y+r.height/2;
        await touch('touchStart',x,y);
        for(let i=1;i<=5;i++)await touch('touchMove',x+dx*i/5,y+dy*i/5);
        await touch(cancel?'touchCancel':'touchEnd');await wait(260);
      };
      await swipe(-18,-48);await swipe(-20);await swipe(-86,0,true);
      assert.equal(await pin.count(),0);
      await swipe(-104);
      assert.deepEqual(await page.locator('.dig-rail button:visible').evaluateAll(bs=>bs.map(b=>b.getAttribute('aria-label'))),['고정','보관','삭제']);
      const del=$('.dig-rail [data-command="trash"]'),archive=$('.dig-rail [data-command="archive"]');
      for(const btn of [del,archive]){
        const hit=await btn.boundingBox();
        assert.ok(hit.width>=44&&hit.height>=44);
        assert.equal(await btn.innerText(),'');
      }
      assert.equal(await pin.innerText(),'');
      assert.equal(await pin.getAttribute('aria-label'),'고정');
      const symbol=await pin.locator('svg[aria-hidden=true]').innerHTML();
      const hit=await pin.boundingBox();
      assert.ok(hit.width>=44&&hit.height>=44);
      assert.equal(await $('.th-pg').count(),0);
      assert.deepEqual(writes,[]);
      await shot('swipe');
      await del.tap();
      await $('.wb-line-prompt .wb-do:enabled').waitFor();
      await shot('confirm');
      assert.deepEqual(writes,[]);
      await $('.wb-line-prompt .wb-cancel').tap();
      assert.equal(await $('.wb-line-prompt').count(),0);
      await swipe(-104);
      await swipe(95);
      assert.equal(await pin.count(),0);
      await swipe(-106);await page.keyboard.press('Escape');
      assert.equal(await pin.count(),0);
      await swipe(-92);await $('.work-desk .lh-bar').tap({position:{x:118,y:25}});
      assert.equal(await pin.count(),0);
      assert.deepEqual(writes,[]);
      await swipe(-100);await open.tap({position:{x:22,y:20}});await wait(150);
      assert.equal(await $('.th-pg').count(),0);
      assert.equal(await pin.count(),0);
      await swipe(-98);await pin.tap();
      await page.locator('.wb-row:has(.wb-open[data-id="2"]) .wb-pin').first().waitFor({state:'attached'});
      await wait(150);await swipe(-100);
      assert.equal(await pin.innerText(),'');
      assert.equal(await pin.getAttribute('aria-label'),'고정 해제');
      assert.notEqual(await pin.locator('svg[aria-hidden=true]').innerHTML(),symbol);
      await shot('unpin');
      await pin.tap();await wait(350);
      assert.deepEqual(writes,[['/threads/2/pin',true],['/threads/2/pin',false]]);
      const r=await open.boundingBox();
      await touch('touchStart',r.x+r.width/2,r.y+r.height/2);await wait(570);
      await touch('touchEnd');
      assert.deepEqual(await page.locator('#ctx.wb-menu button:visible').allTextContents(),['고정','보관','삭제']);
      await shot('press');await page.keyboard.press('Escape');
      assert.equal(await $('.th-pg').count(),0);
      await visit('memo','.dg-head .ut');
      const memo=await bar('.dg');
      await shot('memo');
      assert.deepEqual(memo,geometry);
      assert.deepEqual(memo.map(row=>Array.isArray(row)?row[0]:row),[62,44,44,'15px']);
    }
    await visit('thread:1','.rc-file[data-hint]');
    await shot('files');
    if(width<=900){
      const levels=await $('.th-pg .ph .mid').evaluate(m=>[...m.children].map(c=>[c.localName,c.innerText.trim(),c.getBoundingClientRect().top]));
      assert.deepEqual(levels.map(x=>x.slice(0,2)),[['b',title],['small',project]]);
      assert.ok(levels[0][2]<levels[1][2]);
    }
    const file=$('.rc-file[data-hint]'),name=file.locator('span').first();
    assert.equal(await file.getAttribute('title'),filenames[0]);
    assert.equal(await file.getAttribute('aria-label'),filenames[0]);
    assert.equal(await name.textContent(),filenames[0]);
    assert.ok((await name.locator('bdi').last().textContent()).endsWith('초안.md'));
    const labels=await page.locator('.rc-file[data-hint]:visible > span').allTextContents();
    assert.deepEqual(labels,[...filenames.slice(0,3),filenames[3]+' (1)',filenames[4]+' (2)']);
    const last=$('.rc-file[data-hint] span').locator('bdi').last();
    assert.ok(await last.evaluate(el=>el.clientWidth>0&&el.scrollWidth<=el.clientWidth+1));
    const contrast=await file.evaluate(b=>{
      const ctx=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
      const paint=color=>{ctx.fillStyle=color;ctx.fillRect(0,0,1,1)};
      const pixel=()=>Array.from(ctx.getImageData(0,0,1,1).data).slice(0,3);
      const measure=rgb=>{
        const [r,g,b]=rgb.map(n=>n/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4);
        return r*.2126+g*.7152+b*.0722;
      };
      const stack=[];
      for(let el=b;el;el=el.assignedSlot||el.parentElement||el.getRootNode().host)stack.unshift(el);
      stack.forEach(el=>paint(getComputedStyle(el).backgroundColor));
      const fill=pixel(),bg=measure(fill);
      paint(getComputedStyle(b,'::after').color);
      const hint=pixel(),fg=measure(hint);
      return {ratio:(.05+Math.max(fg,bg))/(.05+Math.min(fg,bg)),hint,fill};
    });
    assert.equal(contrast.fill[0]<128,dark);
    assert.ok(contrast.ratio>=4.5,JSON.stringify(contrast));
    assert.deepEqual(errors,[]);
    console.log('PASS',width,dark?'dark':'light',contrast);
  }catch(e){
    console.error('FAIL',width,dark,errors);await shot('failed');throw e;
  }finally{await page.close()}
}
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
  try{
    for(const width of (process.env.WIDTHS||'390,320,1440').split(',').map(Number)){
      for(const dark of [false,true])await check(browser,width,dark);
    }
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
