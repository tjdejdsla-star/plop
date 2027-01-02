// 실제 화면 코드에 고정한 작업 하나만 넣어, 항목을 읽고 같은 문서를 여는지 본다.
const assert = require('node:assert/strict'), fs = require('node:fs'), path = require('node:path');
const {chromium} = require(process.env.PW || 'playwright');
const root = process.env.PLOP_WEB || path.resolve(__dirname, '../web');
const before = !!process.env.PLOP_BEFORE, dir = process.env.PLOP_SHOTS, origin = 'http://localhost';
async function run(browser, width, scheme) {
 const wide = width >= 900, now = Date.now()/1000;
 const title = '지금 하는 일 한눈에 보기', project = '플롭';
 const thread = {id:1,job:12,project,title,phase:'done',engine:'codex',updated:now};
 const file = {url:'/jobs/12/file',name:'플롭-12-진행줄-앱고칠거리.md',kind:'text'};
 // 검토 창의 첫 결과와 누른 문서가 다르고, 본체가 대표 문서의 읽기 주소를 보낸 경우까지 확인한다.
 const multi=wide&&scheme==='dark';
 const show=multi?[{kind:'text',url:'/jobs/12/extra',name:'다른 결과.txt'},{kind:'text',url:'/done/12/doc',name:file.name,main:true}]:[];
 const lines = [
  ['pass','작업을 시작하기 전에 먼저 답해요'],
  ['pass','지금 하는 단계를 더 진하게 표시해요'],
  ['fail','작은 화면에서도 단계 이름이 잘리지 않아요'],
  ['human','밝은 화면에서 진행 글씨가 잘 보여요'],
  ['unknown','[플롭 고치기] 진행 중인 화면 개선 작업에서 목록을 접어도 누른 줄이 제자리에 남는지 살펴 주세요. (원문: 펼치면 대화가 위로 갑자기 올라가요.)','목록을 접어도 누른 줄이 제자리에 남아요'],
  ['unknown','시안의 긴 제목을 단어 단위로 줄바꿈하고, 작은 글씨에서도 앞뒤 문장이 자연스럽게 읽히는지 봐 주세요.']
 ];
 const rows = lines.map(([mark,text,label],i)=>({n:i+1,mark,text,label,note:['','','안 됨','직접 보실 것','확인하는 중',''][i],
    how:i===4?'가장 아래에서 목록을 접고 새 답을 받았을 때의 위치를 비교해요.':i===5?'':'작업실과 휴대폰 화면을 함께 살펴봤어요.'}));
 const fin={id:12,state:'working',say:'진행 표시를 확인하고 있어요',sum:'6개 중 2개 통과',rows};
 const items=[{kind:'talk',who:'me',id:9,text:'지금 하는 일이 바로 눈에 들어오면 좋겠어.',done:true,at:now-180},
  {kind:'result',id:12,job:12,line:1,latest:true,round:1,head:'지금 하는 단계를 한 줄로 모았어요',at:now-90,files:[file],fin}];
 const state={jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],inbox:{pending:[],count:0,new:0},engines:[]};
 const page=await browser.newPage({locale:'ko-KR', viewport:{width,height:wide?920:852}, colorScheme:scheme,
  hasTouch:!wide, deviceScaleFactor:dir?2:1, serviceWorkers:'block', reducedMotion:'reduce'});
 const errors=[];page.on('pageerror',e=>errors.push(e.message));page.setDefaultTimeout(6500);
 const shot=async (n,view=page)=>{if(dir) await view.screenshot({path:path.join(dir,(before?'전':'후')+'-'+(wide?'넓게':'휴대폰')+'-'+(scheme==='dark'?'어둡게':'밝게')+'-'+n+'.png'),animations:'disabled'})};
 const data={'/state':state, '/threads':{threads:[thread]},'/threads/1':{...thread,items},'/jobs/12':{job:{id:12,title,status:'done',file,show}},
   '/projects/cards':{projects:[{name:project,state:'on',threads:[thread]}]}, '/jobs/12/diff':{files:[],sites:[]},
   '/desktop':{version:1,workfolders:wide?1:0,permission:{level:'basic',level_threads:{}},items:[thread],projects:[{name:project}],assignmentLimit:12},
   '/workbench':{version:1,items:[thread]},'/inbox':{me:[],new:[],count:0},'/health':{ok:true,features:{workfolders:1,lineopt:1}}};
 const text='화면을 펼쳐도 보던 줄에서 그대로 이어 읽어요.';
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
  const u=new URL(r.request().url()),k=decodeURIComponent(u.pathname);
  if(u.origin!==origin)return r.abort();
  if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(root+'/index.html','utf8')});
  if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:root+k});
  if(k==='/jobs/12/extra')return r.fulfill({contentType:'text/plain;charset=utf-8',body:'먼저 만든 다른 자료'});
  if(k===file.url||k==='/done/12/doc')return r.fulfill({contentType:'text/plain;charset=utf-8',body:text});
  return r.fulfill({json:data[k]||{ok:true}});
 });
 try{
  await page.goto(origin+'/#open=thread:1',{waitUntil:'domcontentloaded'});
  const log=page.locator(wide?'#studio #messages':'.th-log');
  const header=log.locator('.rc-fin>button'),open=log.locator('.rc-file'),list=log.locator('.rc-work');
  await header.waitFor();await page.evaluate(()=>document.fonts.ready);await page.waitForTimeout(550);
  if(wide && await page.locator('#inspect-bar').isVisible())await page.locator('.panels [data-do=inspector]').click();
  await header.click();await list.waitFor();await page.mouse.move(1,1);await page.waitForTimeout(400);
  await shot('확인목록');
  if(before)return;
  const fifth=list.locator('li').nth(4),last=list.locator('li').last();
  assert.equal(await list.locator('li').count(),6);
  assert.deepEqual(await list.locator('li small').allTextContents(),['통과','통과','안 됨','직접 확인','확인 중','대기']);
  assert.equal(await list.getByText(/원문:/).count(),0);
  assert.equal(await fifth.locator('b').textContent(),lines[4][2]);
  assert((await last.locator('b').textContent()).length<=34);
  await fifth.locator('button').click();await fifth.locator('.rc-original').waitFor();
  assert.equal(await fifth.locator('.rc-original').textContent(),lines[4][1]);
  await page.mouse.move(1,1);await page.waitForTimeout(150);await shot('펼친항목');
  await fifth.locator('button').click();await last.locator('button').click();
  assert.equal(await last.locator('.rc-original').textContent(),lines[5][1]);
  await last.locator('button').click();
  assert.equal(await open.getAttribute('data-hint'),'문서 열기');
  assert.equal(await open.getAttribute('title'),file.name);
  assert.equal(await open.textContent(),'진행 줄 앱 수정 안내');
  const [box,arrow,finbox]=await Promise.all([open.boundingBox(),open.locator('svg').last().boundingBox(),header.boundingBox()]);
  assert(Math.abs(box.x+box.width-finbox.x-finbox.width)<2,'문서 줄 끝 정렬');
  assert(box.x+box.width-arrow.x-arrow.width<18&&Math.abs(arrow.y+arrow.height/2-box.y-box.height/2)<1.5,'화살표 오른쪽 세로 가운데 정렬');
  if(!wide)await open.tap();
  else if(multi){await open.focus();await page.keyboard.press('Enter')}
  else await open.click();
  const view=page.locator(wide?'#output .plain-doc:visible':'.vw-tx:visible');
  await view.filter({hasText:text}).waitFor();
  assert((await view.innerText()).includes(text));
  await page.mouse.move(1,1);await page.waitForTimeout(420);await shot('문서열기');
  assert.deepEqual(errors,[]);
  console.log(width,scheme,'문서 열기 · 이름 · 상태 · 원문 접기 · 정렬 통과');
 }finally{if(errors.length)console.log(errors.slice(0,2));await page.close()}
}
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{for(const width of [1440,390])for(const scheme of ['light','dark'])await run(browser,width,scheme)}
 finally{await browser.close()}
})().catch(e=>{console.error(e.stack);process.exit(1)});
