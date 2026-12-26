// Marking spots on a result and asking right there, on a wide screen and on a phone. Real production HTML, no plop process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost',now=Date.now()/1000;
const FILES={
 2:{name:'site.html',kind:'html',type:'text/html',body:'<!doctype html><meta name="viewport" content="width=device-width"><style>body{margin:0;font:20px sans-serif}h1,button{display:block;margin:40px 40px 160px}</style><h1>겨울 책 장터</h1><button>미리 등록하기</button><script>fetch("http://outside.test/").catch(()=>{})</script>'},
 3:{name:'notice.md',kind:'text',type:'text/markdown',body:'# 초대합니다\n\n안녕하세요, 도서관입니다.\n\n## 언제\n\n토요일 오전 10시에 열어요.\n'}
};
const PLAIN="sandbox allow-scripts; default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'";
const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines:[{name:'claude',label:'Claude',ok:true}],firstrun:{show:false,todo:[{id:'send',done:true}]}};

/* 스레드 하나(id = 일 번호)를 연 화면. sent 에 보낸 말이, told 에 브라우저가 적은 글이 쌓인다 */
async function open(browser,id,view){
 const f=FILES[id],file={name:f.name,url:'/jobs/'+id+'/file',kind:f.kind},t={id,job:id,project:'장터',title:'안내 만들기',phase:'done',sub:'',engine:'claude',updated:now};
 const s={sent:[],told:[],errors:[],broken:false},items=[{kind:'talk',who:'me',id:1,text:t.title,at:now-90,done:true},{kind:'job',id,title:t.title,ask:t.title,status:'done',summary:'다 했어요.',file,at:now-60},{kind:'result',job:id,round:1,latest:true,t:t.title,head:'다 했어요',at:now-30,ai:'claude',show:[{kind:f.kind,...file}],blocks:[{t:'files',items:[file]}]}];
 const page=s.page=await (await browser.newContext({serviceWorkers:'block',locale:'ko-KR',reducedMotion:'reduce',...view})).newPage();page.setDefaultTimeout(9000);
 page.on('pageerror',e=>/context is sandboxed/.test(e)||s.errors.push(e.stack||String(e)));   // 시험 도구가 서비스 워커를 막는 글이 결과 틀 안에서도 돈다
 page.on('console',m=>s.told.push(m.text()));
 await page.addInitScript(require('./stream_fixture.cjs'),state);
 await page.route('**/*',r=>{
  const q=r.request(),u=new URL(q.url()),k=u.pathname;
  if(u.origin!==origin)return r.abort();
  if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
  if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
  if(k===file.url)return r.fulfill({contentType:f.type+'; charset=utf-8',headers:{'content-security-policy':PLAIN},body:f.body});
  if(k==='/capture'){
   if(s.broken)return r.fulfill({status:500,json:{error:'x'}});
   const b=q.postDataJSON();s.sent.push(b);items.push({kind:'talk',who:'me',id:items.length,text:b.text,marks:b.marks,at:Date.now()/1000});
   return r.fulfill({json:{parts:[],talk:{id:items.length-1},thread:id}})
  }
  return r.fulfill({json:{'/state':state,'/threads':{threads:[t]},'/workfolders':{state:'none'},'/health':{ok:true,features:{workfolders:1,lineopt:1}},
   '/desktop':{version:1,workfolders:1,permission:{level:'basic',level_threads:{}},items:[t],assignmentLimit:12,projects:[{name:'장터'}]},
   ['/threads/'+id]:{...t,items:items.slice()},['/jobs/'+id]:{job:{id,status:'done',title:t.title,result_text:'다 했어요.',file,files:[file]}}}[k]||{ok:true}})
 });
 await page.goto(origin+'/#open=thread:'+id);
 return s
}
const pins=p=>p.locator('.plop-mark .pin:not(.sent)');

async function wide(browser){
 const s=await open(browser,2,{viewport:{width:1280,height:800}}),{page}=s;
 await page.locator('.message.user').first().waitFor();
 await page.locator('.panels [data-do=inspector]').click();
 await page.locator('[data-do=locate]').click();
 const inside=page.frameLocator('#output iframe');
 /* 줄여 그린 틀 안은 직접 재서 누른다 */
 const press=async what=>{const box=await page.locator('#output iframe').boundingBox(),at=await inside.locator(what).evaluate(e=>{const r=e.getBoundingClientRect();return [(r.left+20)/innerWidth,(r.top+r.height/2)/innerHeight]});
  await page.mouse.click(box.x+box.width*at[0],box.y+box.height*at[1])};
 await press('h1');await press('button');
 await pins(page).nth(1).waitFor();
 assert.deepEqual(await page.locator('.plop-mark .pin b').allTextContents(),['1','2'],'every click adds a spot with its own number');
 await page.emulateMedia({reducedMotion:'no-preference'});
 const slid=await pins(page).nth(1).evaluate(e=>{const x=()=>{const r=e.getBoundingClientRect();return r.x+r.width/2},rest=x();e.classList.add('new');
  const a=e.getAnimations().find(a=>a.animationName==='drop');a.pause();a.currentTime=0;const first=x();a.cancel();e.classList.remove('new');return Math.abs(first-rest)});
 await page.emulateMedia({reducedMotion:'reduce'});
 assert(slid<1,'a spot grows where it was put, it does not fly there: '+slid);
 // 못 보내면 찍은 곳과 글이 그대로 남는다
 s.broken=true;await page.keyboard.type('색을 바꿔 줘');await page.keyboard.press('Enter');
 await page.waitForTimeout(400);await pins(page).nth(1).waitFor();
 assert.equal(await page.locator('.plop-mark textarea').inputValue(),'색을 바꿔 줘');
 s.broken=false;await page.locator('.plop-mark .send').click();
 const said=page.locator('.message.user .marked');await said.waitFor();
 assert.deepEqual(s.sent.map(b=>[b.thread,b.marks.map(m=>[m.n,m.kind,m.quote,m.text,m.file])]),
  [[2,[[1,'page','겨울 책 장터','색을 바꿔 줘','site.html'],[2,'page','미리 등록하기','색을 바꿔 줘','site.html']]]]);
 assert.match(await said.innerText(),/겨울 책 장터[\s\S]*미리 등록하기/,'the message shows the marked spots');
 assert(s.told.some(t=>t.includes('outside.test')&&/content security policy/i.test(t)),'a result still cannot reach the network');
 assert.deepEqual(s.errors,[])
}

async function phone(browser){
 const s=await open(browser,3,{viewport:{width:390,height:800},hasTouch:true,isMobile:true}),{page}=s;
 await page.getByText('notice.md').last().click();
 const pin=page.locator('.vw-pin');await pin.click();
 await page.getByText('토요일 오전 10시에').tap();await pins(page).first().waitFor();
 await page.keyboard.type('짧게 줄여 줘');await page.keyboard.press('Enter');
 await pin.waitFor({state:'detached'});
 const said=page.locator('.th-me .marked,.th-me.marked').last();await said.waitFor();
 assert.match(await said.innerText(),/토요일 오전 10시에 열어요/);
 assert.deepEqual(s.sent.map(b=>b.marks.map(m=>[m.n,m.kind,m.quote,m.text,m.file])),[[[1,'text','토요일 오전 10시에 열어요.','짧게 줄여 줘','notice.md']]]);
 assert.deepEqual(s.errors,[])
}

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 try{await Promise.all([wide(browser),phone(browser)]);console.log('mark_browser: ok')}finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
