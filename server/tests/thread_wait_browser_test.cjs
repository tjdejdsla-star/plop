// 앞 일을 기다리는 부탁의 까닭은 대화에 한 번만 보이고, 하는 중인 일은 입력창 위 한 줄에만 보인다.
const fs=require('node:fs'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright-core');
const root=process.env.PLOP_ROOT||__dirname+'/..';
const html=fs.readFileSync(process.env.PLOP_HTML||root+'/web/index.html','utf8');
const why="이 부탁은 '여행 지도'에서 앞 일이 끝나면 시작해요",went="이 부탁은 '여행 지도'에 이어지는 일이라 그 스레드로 옮겼어요";
const said=(id,who,text,more)=>({kind:'talk',id,who,text,done:true,at:1792039560+id,...more});
async function look(browser,width){
  const page=await browser.newPage({viewport:{width,height:844},serviceWorkers:'block'}),errors=[],wide=width>900;
  page.setDefaultTimeout(6000);
  page.on('pageerror',e=>errors.push(e.message));
  let waits=true;
  const row=id=>({id,job:id+14,title:id===7?'가을 여행':'여행 지도',project:'모임',state:'',phase:'run',updated:1792039574+(waits?0:1)});
  const moved=()=>[...(waits?[said(4,'plop',why+'.',{relay:true,relocated:{job:22,thread:8,title:'여행 지도',project:'모임',why:'waits',waits}})]:[]),{kind:'moved',to:{id:8,title:'여행 지도'},text:waits?why:went,at:1792039564}];
  const items=()=>[said(1,'me','일정을 짜 주고 지도도 마저 그려 줘'),said(2,'plop','바로 시작할게요.'),{kind:'step',s:'r',job:21,round:1,t:'일정 짜기',now:'기차 시간 보는 중',at:1792039563},...moved()];
  const state=()=>({worker:'idle',jobs:[],asks:[],done:[],msgs:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},talk:[]});
  await page.addInitScript(require(root+'/tests/stream_fixture.cjs'),state());
  await page.route('**/*',r=>{
    const u=new URL(r.request().url()),k=u.pathname,rows=[row(7),row(8)];
    if(u.origin!=='http://plop.test')return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(/^\/(fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(root+'/web'+k))return r.fulfill({path:root+'/web'+k});
    const data={'/state':state(),'/threads':{threads:rows},'/desktop':{version:1,items:rows,projects:[{name:'모임',count:2}],assignmentLimit:4},
      '/threads/7':{...row(7),cards:2,steps:[],links:[],items:items()},'/threads/8':{...row(8),cards:1,steps:[],links:[],items:[said(9,'me','지도를 그려 줘')]},
      '/projects/cards':{projects:[]},'/inbox':{me:[],new:[],count:0}};
    return r.fulfill({json:data[k]||{}});
  });
  await page.goto('http://plop.test/#open=thread:7',{waitUntil:'domcontentloaded'});
  const log=page.locator(wide?'#messages':'.wd-th'),line=page.locator('.thread-line:visible'),go=log.locator(wide?'.relay':'.th-moved');
  const times=async text=>(await log.innerText()).split(text).length-1;
  await go.filter({hasText:why}).waitFor();
  await line.getByText('기차 시간 보는 중').waitFor();
  assert.equal(await times(why),1,'까닭은 한 번만 보여요');
  assert.equal(await go.count(),1,'간 곳을 여는 줄은 하나여야 해요: '+await go.allInnerTexts());
  assert.equal(await log.locator('.rc-step').count(),0,'하는 중인 일이 대화에도 보여요');
  waits=false;
  await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state());
  await go.filter({hasText:went}).waitFor();
  assert.deepEqual([await go.count(),await times(why)],[1,0],'시작한 뒤에는 기다린다고 하지 않아요');
  await go.click();
  await page.getByText('지도를 그려 줘',{exact:true}).filter({visible:true}).waitFor();
  assert.deepEqual(errors,[]);
  await page.close();
  console.log('통과',width);
}
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
  try{await Promise.all([390,1440].map(width=>look(browser,width)))}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
