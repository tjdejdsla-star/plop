// Test the real panel against an isolated plop, including a responsive resize
// without replacing the conversation, settings controls or drawer.
const assert=require('node:assert/strict');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const web=process.env.PLOP_WEB||__dirname+'/../web';
const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],
  inbox:{count:0,pending:[]},report_level:'mid',notice:{sound:'all',done:'away',span:'22:00-07:00'}};
(async()=>{
  const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK}):
    await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  try{
    const page=await browser.newPage({viewport:{width:1440,height:900},serviceWorkers:'block',reducedMotion:'reduce'});
    page.setDefaultTimeout(5000);
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    await page.addInitScript(require('./stream_fixture.cjs'),state);
    await page.addInitScript(()=>{
      localStorage.plop9snd=JSON.stringify({s:'off',pk:'gpt',ri:1,c5:1});
      localStorage.plopSetG='look';
    });
    await page.route('**/*',r=>{
      const u=new URL(r.request().url()), k=u.pathname;
      if(u.origin!=='http://plop.test')return r.abort();
      if(k==='/permissions')return r.fulfill({json:{
        level:'manual',levels:['basic','manual','auto','super'].map(id=>({id,label:id})),
        modes:[{id:'ask',label:'항상 묻기'},{id:'remember',label:'처음만 묻기'}],mode_labels:{ask:'항상 묻기',remember:'처음만 묻기'},
        manual_groups:[{title:'파일 관리',items:['files']},{title:'외부 전송',items:['send']}],
        items:[{id:'files',label:'파일',modes:['ask'],mode:'ask'},
          {id:'send',label:'외부 전송',modes:['ask','remember'],mode:'remember',desc:'다른 사람에게 보내는 메일과 메시지는 매번 확인해요.'}]
      }});
      if(k==='/')return r.fulfill({path:web+'/index.html'});
      if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
      return r.fulfill({json:k==='/state'?state:k==='/engines'?{engines:[{name:'codex',label:'Codex',ok:true}]}:{ok:true}});
    });
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    await page.waitForFunction(()=>window.plopWide?.state().on);
    const panel=page.locator('#wd .settings-pane'),rail=panel.locator('.settings-rail');
    const main=page.locator('#wd .dr');
    const open=main.locator('[data-act=legacy][data-v=set]');
    const menu=panel.locator('select');
    const area=page.locator('#wdS');
    const mode=()=>page.evaluate(()=>window.plopWide.state().page);
    const choose=async key=>{
      if(await panel.locator('.settings-back').isVisible())await panel.locator('.settings-back').click();
      if(await menu.isVisible())await menu.selectOption(key);
      else await rail.locator('[data-v="'+key+'"]').click();
      await page.locator('#wdS[data-g="'+key+'"]').waitFor();
    };
    const shot=async name=>{if(process.env.SHOTS)await page.screenshot({path:process.env.SHOTS+'/pane-'+name+'.png'})};
    await open.click(); await panel.waitFor();
    assert(await main.isVisible());
    assert(await rail.isVisible());
    assert.deepEqual(await rail.locator('.s3li span').allTextContents(),['AI','사용량','권한','알림','화면 및 소리','메모','Mac','도움말']);
    await page.keyboard.press('ArrowUp');
    assert.equal(await area.getAttribute('data-g'),'noti');
    await page.keyboard.press('ArrowDown');
    assert.equal(await area.getAttribute('data-g'),'look');
    for(const width of [1440,1160,980,901,768,390,320]){
      const height=width===320?568:810;
      await page.setViewportSize({width,height});await page.waitForTimeout(300);
      const box=await panel.boundingBox();
      // 824: 좁은 창(900 이하)의 설정은 아이폰처럼 화면 한 장. 목록에서 고르면 그 항목으로 간다.
      const phone=width<=900;
      if(phone)assert.deepEqual([box.x,box.y,box.width,box.height],[0,0,width,height]);
      else assert(box.x>0&&box.y>0&&box.width+box.x<width&&box.height+box.y<height);
      assert.equal(await rail.isVisible(),width>=1160);
      assert.equal(await menu.isVisible(),!phone&&width<1160);
      if(width>900)assert((await main.boundingBox()).width<=box.x);
      for(const key of ['help','eng','mac','noti','use','perm','look']){
        await choose(key);
        await page.waitForTimeout(65);
        if(key==='perm'){
          await area.locator('#pmBox .s3lvs').waitFor();
          assert.equal(await area.getByText('외부 전송',{exact:true}).count(),1);
          assert(await area.getByText('파일 관리',{exact:true}).isVisible());
          const send=area.locator('select[aria-label="외부 전송"]');
          assert.equal(await send.locator('option:checked').innerText(),'처음만 묻기');
          assert.equal(await send.locator('option[value=ask]').innerText(),'항상 묻기');
          const rule=area.locator('#'+await send.getAttribute('aria-describedby'));
          assert(await rule.isVisible());
          assert.match(await rule.innerText(),/메일과 메시지는 매번 확인/);
          if(width===1440||width===320){
            await area.getByText('권한 기록',{exact:true}).first().click();
            await area.locator('.s3bk').waitFor();
            await page.keyboard.press('Escape');
            await area.locator('.s3lvs').waitFor();
          }
        }
        if(key==='look') await area.getByText('구름섬',{exact:true}).waitFor();
        const overflow=await panel.locator('.settings-scroll').evaluate(e=>e.scrollWidth-e.clientWidth);
        if(overflow>1) await shot(width+'-'+key+'-overflow');
        assert(overflow<=1,JSON.stringify({width,key,overflow}));
      }
      await shot(width);
      console.log('settings',width,'OK');
    }
    await page.keyboard.press('Escape');assert(await rail.isVisible());
    await page.keyboard.press('Escape');await panel.waitFor({state:'hidden'});
    assert.equal(await mode(),'plop');
    await page.locator('#wd .drshow').click();await open.click();
    assert(await rail.isVisible());
    await rail.locator('.s3back').click();
    await panel.waitFor({state:'hidden'});
    await page.setViewportSize({width:1000,height:810});await page.waitForTimeout(300);
    await page.keyboard.press('Control+Comma');
    await panel.waitFor();await panel.locator('.settings-close').click();await panel.waitFor({state:'hidden'});
    await page.keyboard.press('Control+Comma');
    await panel.waitFor();await page.mouse.click(292,3);await panel.waitFor({state:'hidden'});
    await page.setViewportSize({width:1440,height:900});
    await page.evaluate(()=>plopWide.go('use'));
    await page.locator('#wdS[data-g=use]').waitFor();
    await rail.locator('.s3back').click();
    assert.equal(await mode(),'plop');
    await open.click();await main.locator('[data-act=page][data-v=memo]').click();
    await panel.waitFor({state:'hidden'});
    assert.equal(await mode(),'memo');
    await main.locator('.drx').click();
    await page.waitForTimeout(500);
    await page.keyboard.press('Control+Comma');
    await panel.waitFor();
    const bounds=await panel.boundingBox();
    assert(Math.abs(bounds.x+bounds.width/2-720)<2);
    await page.keyboard.press('Escape');
    assert.equal(await mode(),'memo');
    assert.deepEqual(errors,[]);
    console.log('close, restore and navigate OK');
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
