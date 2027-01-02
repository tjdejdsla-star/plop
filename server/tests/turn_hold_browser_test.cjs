// Local approval fixtures. Hold and short press must never substitute for each other.
'use strict';
const assert=require('node:assert/strict'),fs=require('node:fs');
const {chromium,webkit}=require(process.env.PW||'playwright-core');
const base=process.env.PLOP_WEB||__dirname+'/../web';
const stream=require('./stream_fixture.cjs');
const state={
  asks:[{id:22,title:'사진 확인',kind:'시작 전',what:'사진 순서 확인',card:{
    kind:'ask',ref:'ask:22',text:'사진 순서를 바꿀까요?',form:'allow',
    acts:[{id:'allow',label:'허용',call:{path:'/ask/22',body:{allow:true}}},
      {id:'deny',label:'거절',call:{path:'/ask/22',body:{allow:false}}}]
  }}],
  jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,new:0,pending:[]}
};
async function run(browser,width,mode){
  const page=await browser.newPage({viewport:{width,height:810},serviceWorkers:'block',
    colorScheme:width<480?'dark':'light',hasTouch:width<480,reducedMotion:'reduce'});
  page.setDefaultTimeout(6500);
  const writes=[],errors=[];
  page.on('pageerror',err=>errors.push(err.message));
  try{
    await page.addInitScript(stream,state);
    await page.route('**/*',r=>{
      const u=new URL(r.request().url()),p=u.pathname;
      if(u.origin!=='http://plop.test')return r.abort();
      if(p==='/')return r.fulfill({path:process.env.PLOP_HTML||base+'/index.html',contentType:'text/html'});
      if(['/app.js','/i18n.js','/fonts/pretendard-variable.woff2'].includes(p)&&fs.existsSync(base+p))
        return r.fulfill({path:base+p});
      if(r.request().method()==='POST'&&p.startsWith('/ask/'))writes.push([p,r.request().postDataJSON()]);
      const data={'/state':state,'/inbox':{me:[],new:[],count:0},'/projects/cards':{projects:[]},
        '/threads':{threads:[]},'/workbench':{version:1,items:[]}};
      return r.fulfill({json:data[p]||{ok:true}});
    });
    await page.goto('http://plop.test/',{waitUntil:'domcontentloaded'});
    await page.locator('#wd .home-turn:visible').first().click();
    const card=page.locator('#wd .tc[data-ref="ask:22"]:visible');
    const deny=card.getByRole('button',{name:'거절',exact:true}),field=card.locator('.tc-write input');
    await deny.hover();
    assert.equal(await field.count(),0);
    if(mode==='enter')await deny.press('Enter');
    else if(mode==='tap')await (width<480?deny.tap():deny.click());
    else{
      const box=await deny.boundingBox();
      await deny.evaluate(el=>{
        const other=document.createElement('div');
        other.id='other-pane';
        other.style.cssText='position:absolute;right:2px;top:2px;width:10px;height:10px;overflow:auto;pointer-events:none';
        other.innerHTML='<div style="height:300px"></div>';
        el.getRootNode().appendChild(other);
      });
      await page.mouse.down();
      try{
        if(mode==='leave'){
          await page.mouse.move(box.x-12,box.y+2);
          await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
        }else if(mode==='scroll'){
          await deny.evaluate(el=>new Promise(resolve=>{
            const other=el.getRootNode().getElementById('other-pane');
            other.addEventListener('scroll',()=>resolve(),{once:true});
            other.scrollTop=30;
          }));
        }
        if(mode==='leave')await page.waitForTimeout(650);
        else await field.waitFor();
      }finally{await page.mouse.up()}
      await page.waitForTimeout(150);
      assert.deepEqual(writes,[],'이유를 쓰거나 손을 뗀 것만으로 거절되면 안 됩니다');
      if(mode==='leave'){
        assert.equal(await field.count(),0);
        await deny.click(); // a new, deliberate tap still works
      }else{
        await field.fill('순서를 유지해 주세요');
        await field.press('Enter');
      }
    }
    await card.waitFor({state:'hidden'});
    const expected=mode==='scroll'||mode==='hold'?{allow:false,note:'순서를 유지해 주세요'}:{allow:false};
    assert.deepEqual(writes,[['/ask/22',expected]]);
    assert.deepEqual(errors,[]);
    console.log('OK',width,mode);
  }finally{await page.close()}
}
(async()=>{
  const browser=process.env.WK?await webkit.launch({executablePath:process.env.WK}):await chromium.launch({
    executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
    headless:true,args:['--no-first-run','--disable-background-networking']});
  try{
    for(const width of (process.env.WIDTHS||'390,480,1440').split(',').map(Number)){
      for(const mode of ['scroll','leave','hold','tap','enter'])await run(browser,width,mode);
    }
  }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
