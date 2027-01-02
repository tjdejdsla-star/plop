// 휴대폰의 작업실·프로젝트·서랍, 넓은 작업실 트리에서 같은 작은 그림과 실제 목적지를 검사한다.
const assert=require('node:assert/strict'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://plop.test';
async function check(browser,width,where){
  const project='동네 책방',now=Date.now()/1000,phone=width<900;
  const image=i=>({kind:'page',name:i?'정보형':'포스터형',url:'/done/34/show/'+i,thumb:'/done/34/show/'+i+'/thumb?v=7'});
  const thread=(id,job,title,show,phase)=>({id,job,title,project,phase,updated:now-id,engine:'codex',model:'',pinned:false,sub:'',end:{job,head:title,show}});
  const pair=thread(4,34,'책장터 홍보물',[image(0),image(1)],'new');
  const music=thread(5,35,'시작 알림음',[{kind:'audio',url:'/done/35/show/0'}],'done');
  const list=[pair,music],index=list.map(({end,...row})=>row);
  const done=list.map(r=>({id:r.job,thread:r.id,title:r.title,cat:project,show:r.end.show}));
  const state={usage:{plans:[]},asks:[],jobs:[],worker:'idle',talk:[],today:[],agents:[],msgs:[],mine:[],inbox:{count:0,pending:[]},engines:[],done};
  const paths={'/state':state,'/inbox':{me:[],new:[pair],count:0},'/health':{ok:true,worker:'idle'},
    '/workbench':{version:1,items:index},'/desktop':{version:1,workfolders:1,assignmentLimit:12,items:index,projects:[{name:project}],permission:{level:'basic'}},
    '/projects/cards':{projects:[{name:project,state:'on',threads:list}],loose:[]},'/threads':{threads:list},
    '/threads/4':{...pair,cards:3,links:[],steps:[],items:[{kind:'result',job:34,round:1,latest:true,head:pair.title,show:pair.end.show,blocks:[],at:now}]},
    '/jobs/34':{job:{id:34,title:pair.title,status:'done',show:pair.end.show}},'/jobs/34/diff':{files:[],sites:[]}};
  const page=await browser.newPage({viewport:{width,height:844},hasTouch:phone,serviceWorkers:'block',colorScheme:where==='drawer'?'dark':'light',reducedMotion:'reduce'});
  const errors=[],requests=[];
  page.setDefaultTimeout(20000);
  // 404 뒤 원본을 다시 불러오거나 대화가 갱신될 때 교체된 노드를 따라간다.
  async function ready(images,visible=-1){
    const deadline=Date.now()+25000;
    let state;
    do{
      state=await images.evaluateAll(list=>list.map(image=>{
        const rect=image.getBoundingClientRect();
        return {loaded:image.complete&&image.naturalWidth>0,visible:rect.width>0&&rect.left>=-1&&rect.right<=innerWidth+1,x:rect.x,width:rect.width};
      }));
      if(state.length===2&&state.every(s=>s.loaded)&&(visible<0||state[visible].visible))return;
      await page.waitForTimeout(90);
    }while(Date.now()<deadline);
    assert.fail(where+' '+width+' 그림 '+(visible+1)+'의 표시 범위 '+JSON.stringify(state));
  }
  page.on('pageerror',e=>errors.push(e.message));
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.route('**/*',r=>{
    const u=new URL(r.request().url()),k=u.pathname;
    if(u.origin!==origin)return r.abort();
    if(k==='/')return r.fulfill({path:web+'/index.html'});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
    requests.push(k+u.search);
    if(k==='/threads'&&u.searchParams.get('project')==='-')return r.fulfill({json:{threads:[]}});
    if(k.endsWith('/thumb')){
      const small=u.searchParams.has('strip'),focus=u.searchParams.has('focus');
      if(width===320&&k.includes('/show/0/')&&(small||focus))return r.fulfill({status:404,body:''});
      const size=small?'width="198" height="132"':focus?'width="672" height="404"':'width="390" height="844"';
      const color=k.includes('/show/0/')?'darkorange':'navy';
      return r.fulfill({contentType:'image/svg+xml',body:'<svg xmlns="http://www.w3.org/2000/svg" '+size+'><rect width="100%" height="100%" fill="'+color+'"/></svg>'});
    }
    return r.fulfill({json:paths[k]||{ok:true}});
  });
  try{
    await page.goto(origin);
    let host;
    if(where==='tree'){
      await page.locator('#studio #rail [data-do=main]').click();
      host=page.locator('#studio #tree .branch').filter({hasText:project}).first();
      const fold=host.locator('[data-do=fold]');
      if(await fold.getAttribute('aria-expanded')==='false')await fold.click();
    }else if(where==='drawer'){
      await page.locator('.drshow:visible').first().click();
      await page.locator('[data-act=drres][data-id="4"]:visible').first().click();
      host=page.locator('#dr-result-4.open:visible').last();
    }else{
      await page.locator('#wd .wtabs button').nth(where==='work'?2:3).click();
      host=page.locator('#wd #mn .pane:not([data-gone]) '+(where==='work'?'#wb-list':'.pjs[data-pjn="'+project+'"]')).first();
      if(where==='project'&&await host.locator('.pjcv').getAttribute('aria-expanded')!=='true')await host.locator('.pjcv').click();
    }
    const images=host.locator('.pjr img'),btn=host.locator('.pjr button');
    await images.nth(1).waitFor();
    await ready(images);
    assert.equal(await btn.count(),2);
    const sizes=await images.evaluateAll(a=>a.map(t=>[t.naturalWidth,t.width,t.height]));
    assert.deepEqual(sizes,[[width===320?390:198,phone?52:66,phone?36:44],[198,phone?52:66,phone?36:44]]);
    assert(requests.includes('/done/34/show/1/thumb?v=7&strip=1'));
    assert(!requests.some(s=>s.startsWith('/done/35/')));
    await btn.last().click();
    const opened=page.locator('.rc-pics.pages:visible').last(),second=opened.locator('img').last();
    await second.waitFor();
    await ready(opened.locator('img'),1);
    // 대화 기록을 뒤늦게 덧붙인 뒤에도 두 번째 결과가 그대로 보여야 한다.
    await page.waitForTimeout(520);
    assert(requests.some(s=>s.split('?')[0]==='/threads/4'));
    assert(requests.includes('/done/34/show/1/thumb?v=7&focus=1'));
    const boxes=await opened.locator('img').evaluateAll(list=>list.map(i=>{const b=i.getBoundingClientRect();return [b.x,b.y,b.width,i.naturalWidth]}));
    assert.equal(boxes.length,2);
    assert(Math.abs(boxes[0][1]-boxes[1][1])<2);
    assert.equal(boxes[1][3],672);
    if(phone){
      assert(boxes[0][0]<0&&boxes[1][0]>0&&boxes[1][2]>width*.62&&boxes[1][0]+boxes[1][2]<=width+1,JSON.stringify(boxes));
      await opened.evaluate(el=>el.scrollTo({left:0,behavior:'instant'}));
      await ready(opened.locator('img'),0);
    }else assert(boxes[0][0]>0&&boxes[0][0]+boxes[0][2]<boxes[1][0]);
    assert.deepEqual(errors,[]);
    console.log(width,where,'작은 그림 두 장, 두 번째 결과의 첫 위치, 소리 제외, 원본 대화 확인');
  }finally{await page.close()}
}
(async()=>{
  const b=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  try{for(const [w,s] of [[390,'work'],[320,'project'],[390,'drawer'],[1440,'tree']])await check(b,w,s)}finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
