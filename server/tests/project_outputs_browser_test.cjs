// 설명 없는 프로젝트 결과. 본문과 첨부가 섞이고 선택 질문이 남아 있어도 누른 문서를 연다.
const assert=require('node:assert/strict'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='https://plop.test';
const project='여름 음악회',job=105;
const docs=['안내.txt','안내.txt','일정.txt'].map((name,i)=>({name,kind:'text',url:i?'/done/105/show/'+(i-1):'/jobs/105/file'}));
const labels=['안내.txt (1)','안내.txt (2)','일정.txt'],contents=['오전 공연은 열 시에 시작해요.','오후 공연은 두 시에 시작해요.','공연은 7월 5일에 열려요.'];
const state={asks:[],jobs:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],engines:[],inbox:{count:0,pending:[]}};
async function check(browser,width){
 const wide=width>900,at=Date.now()/1000;
 const row={id:5,job,project,title:'안내 문구',phase:wide?'me':'done',updated:at};
 if(wide)row.need={kind:'pick',ref:'job:105',text:'먼저 볼 공연을 골라 주세요.',acts:[],
  picks:['오전','오후'].map((label,i)=>({id:String(i),label,call:{path:'/jobs/105/pick',body:{key:String(i)}}}))};
 const card={head:'안내문 두 편과 일정을 만들었어요.',files:docs.slice(0,2),show:docs.slice(1)};
 const data={
  '/desktop':{version:1,assignmentLimit:12,workfolders:1,permission:{level:'basic'},projects:[{name:project}],items:[row]},
  '/state':state,'/workbench':{version:1,items:[row]},'/threads':{threads:[row]},'/threads/5':{...row,items:[]},
  '/projects/cards':{projects:[{name:project,state:'on',threads:[row]}]},
  '/inbox':{me:wide?[row]:[],new:[],count:wide?1:0},
  ['/project/'+project+'/room']:{name:project,items:[{k:'done',job,line:row.id,title:row.title,ok:true,at,card}]},
  '/jobs/105':{job:{id:job,title:row.title,status:'done',file:docs[0],show:card.show,report:{head:card.head}}},
  '/jobs/105/diff':{files:[],sites:[]}
 };
 const page=await browser.newPage({viewport:{width,height:844},hasTouch:!wide,serviceWorkers:'block',reducedMotion:'reduce'});
 const errors=[];
 page.setDefaultTimeout(6000);
 page.on('pageerror',e=>errors.push(e.message));
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
  const url=new URL(r.request().url()),p=decodeURIComponent(url.pathname);
  if(url.origin!==origin)return r.abort();
  if(p==='/')return r.fulfill({path:web+'/index.html'});
  if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
  const i=docs.findIndex(f=>f.url===p);
  if(i>=0)return r.fulfill({contentType:'text/plain; charset=utf-8',body:contents[i]});
  return r.fulfill({json:data[p]||{ok:true}});
 });
 try{
  await page.goto(origin);
  if(wide)await page.locator('#studio #rail [data-do=main]').click();
  else{
   await page.evaluate(()=>window.plopWide.go('projects'));
   await page.locator('#wd .pjgo[data-act=pjroom][data-v="여름 음악회"]').click();
  }
  const report=page.locator('.rc-say:visible');
  await report.waitFor();
  if(wide)await page.locator('.heard [data-ref="job:105"]').waitFor();
  assert.deepEqual(await report.locator('.rc-file').allTextContents(),labels);
  for(const i of [1,2,0]){
   const button=report.getByRole('button',{name:labels[i],exact:true});
   if(!wide)await button.tap();
   else if(i===2)await button.press('Space');
   else await button.click();
   const side=wide&&i===0;
   const doc=page.locator(side?'.plain-doc:visible':'.vw-tx:visible');
   await doc.filter({hasText:contents[i]}).waitFor();
   assert.equal((await doc.innerText()).trim(),contents[i]);
   if(!side){
    await page.locator('.vw-bar').getByRole('button',{name:'닫기',exact:true}).click();
    await doc.waitFor({state:'hidden'});
   }
  }
  assert.deepEqual(errors,[]);
  console.log(width,'프로젝트 대화에서 문서 세 개 확인');
 } finally {await page.close()}
}
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{await Promise.all([390,1440].map(width=>check(browser,width)))}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
