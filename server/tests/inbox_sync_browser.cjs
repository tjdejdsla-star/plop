// inbox_sync_test.py 가 부른다. 그 시험이 띄운 사본 서버에만 붙는다.
const {chromium}=require(process.env.PW||'playwright-core'), assert=require('node:assert/strict');
const [,,origin,raw]=process.argv, refs=JSON.parse(raw);
assert(/^http:\/\/127\.0\.0\.1:\d+$/.test(origin));
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',headless:true});
  const errors=[];
  try{
    async function open(width){
      const page=await browser.newPage({viewport:{width,height:900},locale:'ko-KR',serviceWorkers:'block',hasTouch:width<500});
      page.setDefaultTimeout(9000);
      page.on('pageerror',e=>{ if(!/serviceWorker/.test(e.message))errors.push(e.message) });   // 미리보기 칸(sandbox)에서 playwright 가 내는 것은 뺀다
      await page.route('**/*',r=>new URL(r.request().url()).origin===origin?r.continue():r.abort());
      await page.goto(origin,{waitUntil:'domcontentloaded'});
      await page.waitForFunction(()=>window.plopWide?.state().on);
      if(width<500)await page.evaluate(()=>window.plopWide.go('inbox'));   // 컴퓨터는 첫 화면에 내 차례가 있다
      const card=name=>page.locator('.tc[data-ref="'+refs[name]+'"]:visible').first();
      return {page,card,gone:name=>card(name).waitFor({state:'hidden'}),there:name=>card(name).waitFor()};
    }
    const [phone,desk]=await Promise.all([open(390),open(1440)]);
    for(const x of [phone,desk])for(const name of Object.keys(refs))await x.there(name);
    /* X: 누른 화면에서도 다른 화면에서도 빠진다. 되돌리면 두 화면에 다시 나온다 */
    await phone.card('see').getByLabel('내 차례에서 빼기').click();
    await Promise.all([phone.gone('see'),desk.gone('see')]);
    await phone.page.locator('#wd').getByText('되돌리기').first().click();
    await Promise.all([phone.there('see'),desk.there('see')]);
    for(const x of [phone,desk])assert.equal(await x.page.getByText('내 차례가 생겼어요').count(),0,'되돌린 카드를 새로 생겼다고 알림');
    await desk.card('see').getByLabel('내 차례에서 빼기').click();
    await Promise.all([phone.gone('see'),desk.gone('see')]);
    console.log('X, 되돌리기, 다시 X');
    /* 답: 한쪽에서 답하면 다른 쪽의 카드도 사라진다 */
    await desk.card('read').getByRole('button',{name:'허용',exact:true}).click();
    await phone.gone('read');
    await desk.card('read').getByRole('button',{name:'이번만으로',exact:true}).click();
    await desk.card('read').getByText('이번만 허용했어요').waitFor();
    await desk.gone('read');
    console.log('허용, 이번만으로');
    /* 5초 안에 취소: 폰에서 허용하고 컴퓨터에서 취소한다 */
    await phone.card('push').getByRole('button',{name:'올리기',exact:true}).click();
    await desk.card('push').getByRole('button',{name:'취소',exact:true}).click();
    for(const x of [phone,desk])await x.card('push').getByRole('button',{name:'그만두기',exact:true}).waitFor();
    console.log('폰에서 허용, 컴퓨터에서 취소');
    /* 새로 열어도 닫은 카드는 나오지 않는다 */
    await Promise.all([phone,desk].map(x=>x.page.reload({waitUntil:'domcontentloaded'})));
    await phone.page.waitForFunction(()=>window.plopWide?.state().on);
    await phone.page.evaluate(()=>window.plopWide.go('inbox'));
    for(const x of [phone,desk]){
      await x.there('push');
      assert.equal(await x.card('see').count()+await x.card('read').count(),0);
    }
    assert.deepEqual(errors,[]);
    console.log('새로 연 뒤에도 그대로');
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
