// 단계 상세 창의 하는 중 글: 폭 600부터는 줄이지 않은 글, 폰은 줄인 글. 일 자신의 글, 단계에 따로 온 글, 지난 기록 줄을 모두 본다.
const fs=require('node:fs'),path=require('node:path'),assert=require('node:assert/strict');
const {chromium}=require(process.env.PW||'playwright');
const sample=require('./draft_skip_browser_test.cjs'),stream=require('./stream_fixture.cjs');
const origin='https://plop.test',src=path.resolve(__dirname,'../web'),web=path.resolve(process.argv[2]||src);
const full="계획을 함께 봤어요: 원문에 적힌 '기조' 자료가 빠져 있어 전체 지시문과 3번 미션, 통과 기준에 넣고 순서도 다시 맞췄어요",cut=full.slice(0,58)+'…';
async function check(browser,width,kind){
 const own=kind==='일',log=kind==='기록';
 const {data,state,ask}=sample();ask(null);
 const plan=[{t:'읽기',s:'d'},{t:'쓰기',s:'c'}],now=own?cut:'다른 말',now_full=own?full:undefined;
 const job={id:103,title:'소리 점검',status:'running',step:1,engine:'codex',plan,now:cut,now_full:full};
 const it={kind:'step',job:103,ai:'codex',s:'r',t:job.title,plan,at:Date.now()/1000-50,now:cut,now_full:full},row=data['/threads'].threads[0];
 Object.assign(row,{phase:'run',steps:[it],need:null,now:cut});data['/threads/3']={...row,items:[it]};
 state.jobs=[job];state.worker='running';state.inbox={count:0,pending:[],running:[row]};data['/inbox']={me:[],running:[row],new:[]};
 data['/jobs/103']={job:{...job,now,now_full,step_details:[{index:0,notes:[]},{index:1,notes:log?[{at:Date.now()/1000,t:cut,full,step:1},{at:Date.now()/1000,t:'짧은 기록',step:1}]:[],...(own?{}:{now:cut,now_full:full})}]}};
 const page=await browser.newPage({viewport:{width,height:865},serviceWorkers:'block'}),errors=[];
 page.setDefaultTimeout(10000);page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(stream,state);
 await page.route('**/*',r=>{
  const u=new URL(r.request().url()),p=decodeURIComponent(u.pathname);
  if(u.origin!==origin)return r.abort();
  const f=p==='/fonts/pretendard-variable.woff2'?src+p:web+(p==='/'?'/index.html':p);
  if(['/','/app.js','/i18n.js','/fonts/pretendard-variable.woff2'].includes(p)&&fs.existsSync(f))return r.fulfill({path:f});
  return r.fulfill({json:data[p]||{ok:true}});
 });
 try{
  await page.goto(origin);await page.waitForFunction(()=>window.plopWide?.openJob(103));
  await page.locator('[data-line="step:103:1"]:visible').click();   // 하는 일의 상세는 입력창 위 한 줄에서 연다
  await page.locator('.rc-step[data-card="step:103:1"]:visible').last().getByText('자세히 보기').click();
  const line=page.locator(log?'#sheet.on .sh-st-note .sh-st-txt':'#sheet.on .sh-st-det > .sh-st-txt'),shown=[width>=600?full:cut,...(log?['짧은 기록']:[])];
  await line.filter({hasText:shown[0]}).waitFor({state:'attached'});
  await page.waitForTimeout(400);   // 새로 받은 뒤에도 그대로
  assert.deepEqual(await line.allTextContents(),shown);
  assert.deepEqual(errors,[]);console.log(width,kind,'PASS');
 }finally{await page.close()}
}
(async()=>{const browser=await chromium.launch({headless:true,chromiumSandbox:true});
 try{await Promise.all([390,700,820].flatMap(w=>['일','단계','기록'].map(kind=>check(browser,w,kind))))}
 finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
