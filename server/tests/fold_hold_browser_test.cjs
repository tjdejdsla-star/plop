// 대화 끝을 보며 진행 목록을 펼치거나 접어도 누른 줄이 그 자리에 남는다. 넓은 화면과 폰 화면 모두.
// Real production HTML, synthetic thread only. No plop or agent process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://plop.test',ts=Date.now()/1000;
const screens=[[1280,800,'넓은 화면'],[390,760,'폰 화면']];
async function run(browser,[width,height,name]){
 const thread={id:1,job:101,project:'사진',title:'메뉴 사진',phase:'run',engine:'claude',pinned:false,updated:ts};
 const rows=Array.from({length:6},(_,i)=>({n:i+1,text:'확인할 일 '+(i+1),mark:'open',note:'',how:'화면에서 확인해요.',by:'',shot:''}));
 const fin={id:1,state:'run',say:'안 되는 것을 고치고 있어요',sum:'6개 중 0개 통과',ok:0,all:6,rows,acts:[{id:'stop',label:'멈추기'}]};
 const talk=Array.from({length:30},(_,i)=>({kind:'talk',who:i%2?'plop':'me',id:i+1,text:'이야기 '+(i+1),done:true,at:ts-600+i}));
 const items=[...talk,{kind:'result',job:101,latest:true,round:1,head:'사진을 맞췄어요',at:ts,fin}];
 const wide=width>900;
 const page=await browser.newPage({viewport:{width,height},serviceWorkers:'block',reducedMotion:'reduce',hasTouch:!wide});
 const errors=[];page.on('pageerror',e=>errors.push(e.stack||e.message));
 try{
  await page.addInitScript(()=>{window.PLOP_API='';window.EventSource=class extends EventTarget{
   constructor(){super();window.events=this;queueMicrotask(()=>{this.onopen?.({});this.dispatchEvent(new Event('open'))})}
   close(){}
  }});
  const state={jobs:[],asks:[],worker:'idle',done:[],mine:[],today:[],talk:[],agents:[],msgs:[],inbox:{pending:[],count:0,new:0}};
  await page.route('**/*',r=>{
   const u=new URL(r.request().url()),p=decodeURIComponent(u.pathname);
   if(u.origin!==origin)return r.abort();
   if(p==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
   if(p==='/i18n.js'||p==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+p});
   let json={ok:true};
   if(p==='/desktop')json={version:1,workfolders:wide?1:0,permission:{level:'basic',level_threads:{}},assignmentLimit:12,items:[thread],projects:[{name:'사진'}]};
   if(p==='/health')json={ok:true,features:{lineopt:1}};
   if(p==='/projects/cards')json={projects:[{name:'사진',state:'on',threads:[thread]}]};
   if(p==='/threads')json={threads:[thread]};
   if(p==='/workbench')json={version:1,items:[thread]};
   if(p==='/inbox')json={me:[],new:[],count:0};
   if(p==='/state')json=state;
   if(p==='/threads/1')json={...thread,items};
   return r.fulfill({json});
  });
  page.setDefaultTimeout(6000);
  await page.goto(origin+(wide?'':'/#open=thread:1'),{waitUntil:'domcontentloaded'});
  const wait=ms=>page.waitForTimeout(ms);
  const l=s=>page.locator(s);
  let talkBox,log;
  if(wide){
   await l('#studio #shell').waitFor();await l('#studio #home-drop').waitFor();
   await l('#studio .leaf[data-id="1"]').dispatchEvent('click');
   talkBox=l('#studio #messages');log=l('#studio #log');
  }else{talkBox=l('.th-log');log=l('.th-bd').filter({has:page.locator('slot')}).last()}
  const head=talkBox.locator('.rc-fin>button'),row=talkBox.locator('.rc-work li:last-child>button');
  await head.waitFor();await wait(900);
  const end=()=>log.evaluate(n=>{n.scrollTop=n.scrollHeight});
  const left=()=>log.evaluate(n=>Math.round(n.scrollHeight-n.scrollTop-n.clientHeight));
  const top=async el=>Math.round((await el.boundingBox()).y);
  const room=()=>log.evaluate(n=>n.querySelector(':scope>[data-fold-room]')?.offsetHeight||0);
  const stays=async(el,what)=>{
   const before=await top(el);await el.click();await wait(500);
   assert.equal(await top(el),before,name+' '+what+': 누른 줄이 움직였어요');
  };
  const push=async(id,text)=>{
   talk.push({kind:'talk',who:'plop',id,text,done:true,at:ts+id});items.push(talk.at(-1));
   await page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),{...state,nonce:id});
   await talkBox.getByText(text.split('\n')[0]).waitFor({timeout:16000});await wait(300);
  };
  await end();await wait(200);assert((await left())<1);
  await stays(head,'목록 펼치기');
  await end();await wait(200);
  // 한 줄 설명은 56px 보다 작게 늘어난다. 예전에는 이만큼 맨 아래로 따라 내려갔다.
  const before=await top(head);
  await row.click();await wait(500);
  assert.equal(await top(head),before,name+' 줄 펼치기: 대화가 위로 밀렸어요');
  assert((await left())>0,'펼친 설명이 아래에 있어야 해요');
  // 펼쳐 둔 채 맨 끝까지 내리고 접으면 아래에 남는 내용이 없다. 줄어든 만큼 빈 칸을 남겨 누른 줄을 붙든다.
  await end();await wait(200);
  await stays(row,'끝에서 줄 접기');
  const blank=await room();
  assert(blank>0&&(await left())<1,name+': 줄어든 만큼만 빈 칸이 남아야 해요 '+blank);
  // 손으로 올리면 올린 만큼만 걷히고 튀지 않는다.
  let y=await top(row);
  await log.evaluate(n=>{n.scrollTop-=10});await wait(200);
  assert.equal(await top(row),y+10,name+': 손으로 올린 만큼만 움직여야 해요');
  assert.equal(await room(),Math.max(0,blank-10),name+': 올린 만큼 빈 칸이 걷혀야 해요');
  await end();await wait(200);
  assert.equal(await top(row),y+10,name+': 걷힌 빈 칸은 다시 생기지 않아요');
  await log.evaluate(n=>{n.scrollTop-=200});await wait(200);
  assert.equal(await room(),0,name+': 빈 칸이 남았어요');
  // 펼친 채 끝에서 목록 전체를 접기
  await end();await wait(200);
  await stays(head,'끝에서 목록 접기');
  assert((await room())>0,name+': 목록을 접은 빈 칸이 있어야 해요');
  await stays(head,'빈 칸을 둔 채 다시 펼치기');
  await end();await wait(200);
  await stays(head,'다시 끝에서 목록 접기');
  // 새 말은 빈 칸부터 채우고, 넘치면 끝을 따라간다.
  const held=await top(head),was=await room();
  await push(91,'짧은 새 소식이에요');
  assert.equal(await top(head),held,name+': 빈 칸을 채우는 새 말에 밀렸어요');
  assert((await room())<was,name+': 새 말이 빈 칸을 채워야 해요');
  await push(92,'긴 새 소식이에요\n'+Array.from({length:24},(_,i)=>(i+1)+'번째 줄').join('\n\n'));
  assert.equal(await room(),0,name+': 채워진 뒤에는 빈 칸이 없어요');
  // 손으로 끝까지 내리면 다시 끝을 따라간다.
  await end();await wait(300);
  await push(99,'마지막 말이에요\n둘째 줄\n셋째 줄');
  assert((await left())<1,name+': 끝까지 내린 뒤에는 새 말을 따라가야 해요');
  assert.deepEqual(errors,[]);
 }finally{if(errors.length)console.error(errors.slice(0,3).join('\n'));await page.close()}
}
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 try{
  for(const screen of screens)await run(browser,screen);
  console.log('ok fold hold');
 }finally{await browser.close()}
})().catch(e=>{console.error(e.message);process.exit(1)});
