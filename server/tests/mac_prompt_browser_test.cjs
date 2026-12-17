// 일반 창의 글, 뒤늦게 나타난 단추, 중복 신호, 닫힌 창을 실제 확인 화면에서 재현한다.
const assert=require('node:assert/strict'),fs=require('node:fs');
const {chromium}=require(process.env.PW||'playwright-core');
const state={worker:'idle',asks:[{id:87,kind:'올리기',title:"'효과음 만들기' 올릴까요",from:'효과음 만들기'}],
 jobs:[],done:[],msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]}};
const html=fs.readFileSync(__dirname+'/../web/index.html','utf8')
 .replace('function mwGot(r)','window.askTest={open:()=>show("ask"),phase:()=>MW.phase,count:mwN,got:mwGot};function mwGot(r)');
const frame=`<body data-state="shown"><b>주요 언어를 정합니다.</b><div id="buttons"></div><button hidden id="live">열기</button>
<script>window.emit=(state='connected',keys=false)=>parent.postMessage({source:'plop-screen',kind:'ask',state,quick:true,keys,n:2,w:320,h:120},location.origin);setTimeout(emit,100)</script>`;
const list={can:true,frame:true,asks:[{id:23,owner:'예시'},{id:24,owner:'예시'}]};
(async()=>{
 const b=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{for(const width of [390,1440]){
  const p=await b.newPage({viewport:{width,height:850},serviceWorkers:'block'});
  const writes=[],errors=[];
  p.on('pageerror',e=>errors.push(e.message));
  await p.addInitScript(require('./stream_fixture.cjs'),state);
  await p.route('**/*',r=>{
   const u=new URL(r.request().url()),k=u.pathname;
   if(u.origin!=='http://plop.test')return r.abort();
   if(r.request().method()==='POST'&&/ask|decision/.test(k))writes.push(k);
   if(k==='/i18n.js')return r.fulfill({contentType:'application/javascript',body:fs.readFileSync(__dirname+'/../web/i18n.js')});
   if(k==='/'||k==='/screen/')return r.fulfill({contentType:'text/html; charset=utf-8',body:k==='/'?html:frame});
   return r.fulfill({json:k==='/screen/asks.json'?list:k==='/state'?state:{ok:true,items:[],threads:[],projects:[]}});
  });
  await p.goto('http://plop.test/');
  await p.evaluate(()=>askTest.open());
  await p.waitForFunction(()=>askTest.phase()==='info');
  const count=n=>p.waitForFunction(n=>askTest.count()===n&&document.querySelector('#askBig').textContent===String(1+n),n);
  await count(0);
  assert.equal((await p.locator('#asks').textContent()).split('효과음 만들기').length,2);
  const f=await p.locator('#macWin iframe').elementHandle(),w=await f.contentFrame();
  for(let i=0;i<2;i++){
   await w.evaluate(()=>{document.body.dataset.state='reading';emit()});
   await p.waitForFunction(()=>askTest.phase()==='reading');await count(0);
   await w.evaluate(()=>{document.body.dataset.state='shown';buttons.innerHTML='<button>허용</button>';emit();emit()});
   await count(1);
   await w.evaluate(()=>buttons.firstChild.className='on');
   await p.waitForFunction(()=>askTest.phase()==='sending');await count(1);
   await w.evaluate(()=>buttons.replaceChildren());await count(0);
  }
  await w.evaluate(()=>emit('connected',true));await count(1);
  await w.evaluate(()=>emit('idle'));await count(0);
  await w.evaluate(()=>emit('login'));await count(1);
  await p.evaluate(()=>document.querySelector('#macWin .bt button:last-child').click());
  await p.evaluate(r=>askTest.got(r),list);await count(0);
  assert.deepEqual(writes,[]);assert.deepEqual(errors,[]);
  console.log(width,'설명 제외 · 단추 지연 · 중복 신호 · 응답 완료 · 암호 · 닫기 통과');await p.close();
 }}finally{await b.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
