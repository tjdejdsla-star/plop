// 답이 끝날 때 물 말풍선과 대화 끝 위치가 그대로인지 확인한다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const root=process.env.PLOP_ROOT||__dirname+'/..';
const html=fs.readFileSync(process.env.PLOP_HTML||root+'/web/index.html','utf8');
const said=(id,who,text,done)=>({kind:'talk',id,who,text,at:1792039560+id,done,ai:who==='plop'?'claude':undefined});
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  try{for(const colorScheme of ['light','dark'])for(const width of [390,1440]){
    const page=await browser.newPage({viewport:{width,height:844},colorScheme,serviceWorkers:'block'}),errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    let done=false;
    const live=()=>({role:'hub',id:14,text:'실내화와 물병을 챙기면 돼요.',done});
    const state=()=>({worker:'idle',jobs:[],asks:[],done:[],msgs:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},talk:[live()]});
    const history=Array.from({length:10},(_,i)=>said(i+1,i%2?'plop':'me','모임 장소와 시간을 확인해요. '.repeat(i+1),true));
    const items=()=>[...history,said(11,'me','어디에서 하나요?',true),said(12,'plop','체육관에서 해요.',true),said(13,'me','준비물은요?',true),said(14,'plop',live().text,done)];
    await page.addInitScript(require(root+'/tests/stream_fixture.cjs'),state());
    await page.route('**/*',r=>{
      const u=new URL(r.request().url()),k=u.pathname;
      if(u.origin!=='http://plop.test')return r.abort();
      if(k==='/')return r.fulfill({contentType:'text/html',body:html});
      if(/^\/(fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(root+'/web'+k))return r.fulfill({path:root+'/web'+k});
      const row={id:7,title:'체육 모임',project:'모임',state:'',phase:'done',updated:1792039574};
      const data={'/state':state(),'/threads':{threads:[row]},'/threads/7':{...row,cards:3,steps:[],links:[],items:items()},'/projects/cards':{projects:[]},'/inbox':{me:[],new:[],count:0}};
      return r.fulfill({json:data[k]||{}});
    });
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    await page.waitForTimeout(700);
    await page.evaluate(()=>plopSide.go({v:'th',id:7}));
    // 완료 시 말풍선이 교체된다. 같은 프레임에서 찾고 재야 이전 노드의 빈 스타일을 읽지 않는다.
    const bubble=id=>page.evaluate(selector=>{
      const nodes=document.querySelectorAll(selector);
      if(nodes.length!==1)throw Error(selector+' · '+nodes.length);
      const s=getComputedStyle(nodes[0]);
      return {shadow:s.boxShadow,radius:s.borderRadius,padding:s.padding};
    },`.th-pl[data-tid="${id}"] .th-reply-body`);
    await page.locator('.th-pl[data-tid="14"]').waitFor({state:'attached'});
    await page.waitForTimeout(500);
    const original=await bubble(12);
    if(width>900)assert.equal(original.shadow,'none');
    else{
      assert.match(original.shadow,/1\.5px/);
      assert.equal(original.radius,'20px');
      assert.equal(original.padding,'12px 18px');
    }
    assert.deepEqual(await bubble(14),original);
    const pane=page.locator('.th-pl[data-tid="14"]').locator('xpath=../..');
    const gap=()=>pane.evaluate(n=>n.scrollHeight-n.clientHeight-n.scrollTop);
    await pane.evaluate(n=>n.scrollTop=n.scrollHeight);
    done=true;
    await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state());
    await page.waitForTimeout(600);
    assert.deepEqual(await bubble(14),original);
    assert(Math.abs(await gap())<=1);
    for(const distance of [100,440,200]){
      await pane.evaluate((n,d)=>n.scrollBy(0,-d),distance);
      await page.waitForTimeout(120);
      assert(await gap()>=distance-1);
      await pane.evaluate(n=>n.scrollBy(0,n.scrollHeight));
      await page.waitForTimeout(120);
      assert(Math.abs(await gap())<=1);
    }
    // 같은 프레임에 다른 작업 소식이 오면 아직 scroll 이벤트가 오기 전이다.
    // 읽던 곳에서 위아래로 움직이다 맨 아래로 돌아가도, 직전 위치로 끌려가지 않는다.
    for(const [i,fromEnd] of [0,180,0,340].entries()){
      await pane.evaluate(n=>n.scrollTop=n.scrollHeight-n.clientHeight-280);
      await page.waitForTimeout(120);
      assert(Math.abs(await gap()-280)<=1);
      done=!done;
      const immediate=await pane.evaluate((n,{s,fromEnd})=>{
        n.scrollTop=n.scrollHeight-n.clientHeight-fromEnd;
        window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)}));
        return n.scrollHeight-n.clientHeight-n.scrollTop;
      },{s:{...state(),done:[{id:100+i,title:'새 소식',at:1792039574,ok:true}]},fromEnd});
      assert(Math.abs(immediate-fromEnd)<=1,`새 소식과 동시에 이동 ${fromEnd} → ${immediate}`);
      await pane.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(()=>r()))));
      assert(Math.abs(await gap()-fromEnd)<=1,`다시 그린 뒤 ${fromEnd} 유지`);
    }
    assert.deepEqual(errors,[]);
    console.log('OK',colorScheme,width);
    await page.close();
  }}finally{await browser.close();}
})().catch(e=>{console.error(e);process.exit(1)});
