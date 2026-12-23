// Paired with inbox_sync_test.py. Use the isolated plop on the supplied random local port only.
const {chromium}=require(process.env.PW||'playwright-core'), assert=require('node:assert/strict');
const origin=process.argv[2];
assert(/^http:\/\/127\.0\.0\.1:\d+$/.test(origin));
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
  const errors=[];
  try{
    async function open(width){
      const page=await browser.newPage({viewport:{width,height:768},serviceWorkers:'block',hasTouch:width<500});
      page.setDefaultTimeout(8000);
      page.on('pageerror',e=>errors.push(e.message));
      await page.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
      await page.goto(origin,{waitUntil:'domcontentloaded'});
      await page.waitForFunction(()=>window.plopWide?.state().on);
      await page.evaluate(()=>window.plopWide.go('inbox'));
      const list=page.locator('#wd .inbox');
      const article=id=>list.locator('article[data-key="msg:'+id+'"]');
      const read=(id,value)=>list.locator('article[data-key="msg:'+id+'"][data-unread="'+!value+'"]').waitFor();
      const toggle=id=>article(id).locator('button.ib-toggle');
      await read(16,false);
      await page.waitForTimeout(700);
      return {page,list,article,read,toggle};
    }
    const [phone,desk]=await Promise.all([open(390),open(1440)]);
    const pos=async()=>desk.list.locator('.bd').evaluate(e=>e.scrollTop);
    await desk.toggle(16).evaluate(el=>el.scrollIntoView({block:'center'}));
    const start=await pos();
    assert(start>340);
    await phone.toggle(16).click();await desk.read(16,true);
    assert.equal(await desk.toggle(16).getAttribute('aria-expanded'),'false');
    assert.equal(await pos(),start);
    await desk.read(17,false);
    assert.equal(await desk.page.evaluate(async()=>(await fetch('/notif/unseen',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({key:'msg:16'})})).ok),true);
    await phone.read(16,false);
    assert.equal(await phone.toggle(16).getAttribute('aria-expanded'),'true');
    await desk.list.locator('[data-v=new]').click();
    await desk.list.locator('[data-v=report]').click();
    console.log('Scroll before / after',start,await pos());
    assert(Math.abs(await pos()-start)<2,'lost list scroll');
    await Promise.all([phone.toggle(35).click(),desk.toggle(34).click()]);
    await Promise.all([phone.read(34,true),desk.read(35,true),phone.read(16,false),desk.read(16,false)]);
    assert.deepEqual(errors,[]);
    console.log('PASS desktop and narrow lists, same-minute neighbors, scroll, remote unread, independent expansion');
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
