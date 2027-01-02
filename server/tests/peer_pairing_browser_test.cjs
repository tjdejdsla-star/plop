// 설정창 안에서 다른 컴퓨터 연결. 실제 클립보드와 기기에는 닿지 않는다.
const assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web';
const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]}};
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  try{
    const page=await browser.newPage({viewport:{width:1440,height:900},serviceWorkers:'block'});
    page.setDefaultTimeout(5000);
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    await page.addInitScript(require('./stream_fixture.cjs'),state);
    await page.addInitScript(()=>{
      localStorage.plopSetG='mac';
      window.copies=[];
      navigator.clipboard.writeText=async text=>{window.copies.push(text)};
    });
    let pairing=null, issued=0, canceled=0, attempts=0, peers=[];
    const address='plop://pair#test&until='+Math.floor(Date.now()/1000+86400);
    await page.route('**/*',r=>{
      const u=new URL(r.request().url()), path=u.pathname;
      if(u.origin!=='http://127.0.0.1:8966')return r.abort();
      if(['/','/i18n.js','/fonts/pretendard-variable.woff2'].includes(path))
        return r.fulfill({path:web+(path==='/'?'/index.html':path)});
      const reply=(json,status=200)=>r.fulfill({json,status});
      if(path==='/state')return reply(state);
      if(path==='/health')return reply({features:{link:1,peers:1}});
      if(path==='/internal/link')return reply({ok:true,devices:[],lan:{on:true},pairing});
      if(path==='/internal/link/pair'){
        issued++;
        pairing={for:r.request().postDataJSON().for,qr:address,expires_in:86400};
        return reply({pairing});
      }
      if(path==='/internal/link/cancel'){canceled++;pairing=null;return reply({ok:true})}
      if(path==='/peers'&&r.request().method()==='POST'){
        attempts++;
        const qr=r.request().postDataJSON().qr;
        if(qr==='expired')return reply({error:'연결 주소가 만료됐어요'},410);
        if(qr!==address)return reply({error:'연결 대기를 확인해 주세요'},502);
        peers=[{name:'테스트 맥',online:true}];
        return reply({peer:peers[0]});
      }
      if(path==='/peers')return reply({peers});
      return reply({ok:true});
    });
    await page.goto('http://127.0.0.1:8966/');
    const button=name=>page.locator('#wdS [data-s3='+name+']');
    await page.locator('#wd .dr [data-act=legacy][data-v=set]').click();
    await button('hpdev').click();
    await button('lkfar').click();
    await page.waitForFunction(()=>window.copies.length===1);
    await button('hpback').click();
    await button('hpdev').click();
    await button('lkfar').click();
    await page.waitForFunction(()=>window.copies.length===2);
    assert.deepEqual(await page.evaluate(()=>window.copies),[address,address]);
    assert.deepEqual([issued,canceled],[1,0]);
    assert.match(await page.locator('#wdS').innerText(),/설정창을 닫아도.*\n.*까지 한 번/);
    pairing=null;
    await button('lkfar').click();
    await button('lkfar').filter({hasText:'다른 컴퓨터에서'}).waitFor();
    assert.equal(await page.evaluate(()=>window.copies.length),2);
    await button('mcadd').click();
    const submit=async text=>{
      await button('mcf').locator('textarea').fill(text);
      await button('mcf').locator('[type=submit]').press('Enter');
    };
    await submit('offline');
    const note=page.locator('#wdS [role=alert]');
    await note.filter({hasText:'연결 대기'}).waitFor();
    assert.equal(attempts,1);
    await submit('expired');
    await note.filter({hasText:'만료'}).waitFor();
    await submit('  '+address+'\n');
    await button('mcforget').waitFor();
    assert.equal(attempts,3);
    assert.equal(await note.count(),0);
    assert.deepEqual(errors,[]);
    console.log('다른 컴퓨터 설정에서 다시 복사, 만료, 실패 안내, 새 주소 연결 통과');
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
