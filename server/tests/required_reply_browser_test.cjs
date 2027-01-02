// 필수 질문은 스레드를 다시 열어도 남고, 답한 뒤에는 고른 답만 한 번 남는다.
const assert=require('node:assert/strict'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright-core');
const sample=require('./draft_skip_browser_test.cjs');
const origin='https://plop.test',web=path.resolve(__dirname,'../web');
async function check(browser,width,picked){
 const wide=width>900,{data,state,ask}=sample();
 ask(null);
 data['/desktop'].workfolders=0;
 const d=data['/threads/3'],row=data['/threads'].threads[0],q='모임 장소는 어디인가요?';
 const text=picked===null?'장소는 학교 강당이에요':'2번 교실로 정할게요';
 const need={kind:'ask',ref:'ask:12',text:q,form:'choose',required:true,job:103,
  acts:['도서관','교실'].map((label,pick)=>({id:'o'+pick,label,call:{path:'/ask/12',body:{pick}}}))};
 for(const r of [row,d])Object.assign(r,{phase:'me',need});
 function refresh(){
  const me=row.need?[row]:[];
  state.inbox={count:me.length,pending:me};
  state.asks=me.map(r=>({id:12,thread:r.id,title:r.title,job:{id:r.job},card:r.need}));
  data['/inbox']={me,new:[],count:me.length};
 }
 refresh();
 d.items=[{kind:'talk',id:1,who:'me',text:'초대장을 써 줘',at:row.updated,done:true}];
 const page=await browser.newPage({viewport:{width,height:844},hasTouch:!wide,serviceWorkers:'block'});
 const errors=[],sent=[];
 page.setDefaultTimeout(6000);
 page.on('pageerror',e=>errors.push(e.message));
 const stream=require('./stream_fixture.cjs');
 const html=require('node:fs').readFileSync(web+'/index.html','utf8');
 await page.route('**/*',async r=>{
  const u=new URL(r.request().url()),p=decodeURIComponent(u.pathname);
  if(u.origin!==origin)return r.abort();
  if(p==='/'){
   return r.fulfill({contentType:'text/html',body:html.replace('<head>',`<head><script>(${stream})(${JSON.stringify(state)})</script>`)});
  }
  if(['/i18n.js','/fonts/pretendard-variable.woff2'].includes(p))return r.fulfill({path:web+p});
  if(p==='/capture'){
   sent.push(r.request().postDataJSON().thread);
   for(const r of [row,d])Object.assign(r,{phase:'run',need:null});
   refresh();
   d.items.push({kind:'answer',ref:'ask:12',q,pick:picked===null?text:'교실',chose:picked===null?null:'교실',at:row.updated+1});
   await r.fulfill({json:{thread:3,parts:[],picked}});
   return page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state);
  }
  return r.fulfill({json:data[p]||{ok:true}});
 });
 try{
  const open=()=>page.goto(origin+'/#open=thread:3',{waitUntil:'domcontentloaded'});
  const question=page.locator('.thread-line:visible .tc-q h4').filter({hasText:q}).first();
  await open();await question.waitFor();
  await page.goto('about:blank');await open();await question.waitFor();
  await page.reload({waitUntil:'domcontentloaded'});await question.waitFor();
  await page.locator(wide?'#studio #entry:visible':'.th-pg .comp [data-in]:visible').fill(text);
  const send=page.locator(wide?'#composer [data-do=send]:visible':'.th-pg .snd:visible');
  if(wide)await send.click();else await send.tap();
  const log=page.locator(wide?'#messages:visible':'.wd-th:visible');
  for(const reload of [false,true]){
   if(reload)await page.reload({waitUntil:'domcontentloaded'});
   await log.getByText(q,{exact:true}).first().waitFor();
   await question.waitFor({state:'hidden'});
   assert.equal(await log.getByText(text,{exact:true}).count(),picked===null?1:0);
   assert.equal(await log.locator('.tc-chose').count(),picked===null?0:1);
  }
  assert.deepEqual(sent,[3]);assert.deepEqual(errors,[]);
  console.log('통과',width,picked===null?'직접 입력':'보기 선택');
 }finally{await page.close()}
}
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{await Promise.all([390,1440].flatMap(w=>[1,null].map(i=>check(browser,w,i))))}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
