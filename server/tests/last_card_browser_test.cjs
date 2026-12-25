// 마지막 확인 카드(form "last"): 지어낸 자료로 화면만. 서버와 AI 는 켜지 않는다.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://plop.test',ts=Date.now()/1000,shots=process.env.SHOTS;
const call=body=>({path:'/ask/41',body}),go={allow:true,seen:true,after:5};
const many={kind:'ask',form:'last',ref:'ask:41',job:101,step:'마지막 확인',text:'고친 책방을 GitHub에 올릴까요?',line:'파일 1개를 원본에 넣고, GitHub 두 곳에 올려요.',
 detail:'넣기\n올리기',detail_label:'명령',chose:["첫 화면 색은 '종이색'으로 정했어요."],self:['developer.apple.com 에 로그인하기'],
 items:[{id:'m',group:'원본에 넣기',text:'원본에 넣기',line:'파일 1개',detail:'style.css',needs:[],skip:true},
  {id:'a1',group:'허락이 필요한 동작',text:'GitHub에 올리기',line:'책방의 one 가지에 올려요.',detail:'cd /…/bookshop && git push origin main:one',needs:['m'],skip:true},
  {id:'a2',group:'허락이 필요한 동작',text:'GitHub에 올리기',line:'책방의 two 가지에 올려요.',detail:'cd /…/bookshop && git push origin main:two',needs:[],skip:true}],
 acts:[{id:'apply',label:'올리기',call:call(go)},{id:'fix',label:'고칠 곳 말하기',write:true,call:call({text:''})},
  {id:'merge',label:'원본에만 넣기',place:'more',call:call({allow:true,seen:true,only:'merge'})},{id:'drop',label:'고친 것 버리기',place:'more',call:call({allow:false})}],
 write:{path:'/ask/41',body:{},key:'text',hint:'고칠 곳 말하기'}};
const one={...many,text:'고친 책방을 원본에 넣을까요?',line:'파일 1개가 바뀌어요.',detail:'',chose:[],self:[],items:[{...many.items[0],detail:''}],
 acts:[{id:'apply',label:'넣기',call:call({allow:true,seen:true})},many.acts[1],many.acts[3]]};
(async()=>{
 const browser=await chromium.launch({headless:true,executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome'});
 const open=async(card,answer,size={width:1200,height:860})=>{
  const page=await browser.newPage({viewport:size,deviceScaleFactor:shots?2:1,serviceWorkers:'block',reducedMotion:'reduce'}),sent=[],errors=[];
  page.on('pageerror',e=>errors.push(String(e)));
  await page.addInitScript(()=>{window.PLOP_API='';window.EventSource=class extends EventTarget{constructor(){super();queueMicrotask(()=>{this.onopen?.({});this.dispatchEvent(new Event('open'))})}close(){}}});
  const thread={id:1,job:101,project:'책방',title:'책방 첫 화면',phase:'me',sub:card.text,engine:'claude',updated:ts,need:card};
  await page.route('**/*',r=>{
   const q=r.request(),url=new URL(q.url()),p=decodeURIComponent(url.pathname);
   if(url.origin!==origin)return r.abort();
   if(p==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
   if(p==='/i18n.js'||p.startsWith('/fonts/'))return r.fulfill({path:web+p});
   if(q.method()==='POST'&&p.startsWith('/ask/')){sent.push(q.postDataJSON());return r.fulfill({status:answer.status||200,contentType:'application/json',body:JSON.stringify(answer)})}
   const json={'/desktop':{version:1,workfolders:1,permission:{level:'basic'},items:[thread],projects:[{name:'책방'}]},'/threads':{threads:[thread]},'/inbox':{me:[thread],new:[],count:1},'/health':{ok:true,features:{}},
    '/workbench':{version:1,items:[thread]},'/state':{jobs:[],asks:[{id:41,card,thread:1,title:card.text}],worker:'idle',done:[],mine:[],today:[],talk:[]},
    '/threads/1':{...thread,items:[{kind:'talk',who:'me',text:'첫 화면을 종이색으로 바꿔 줘',at:ts,done:true}]}}[p]||{ok:true};
   return r.fulfill({contentType:'application/json',body:JSON.stringify(json)});
  });
  await page.goto(origin+'/');
  const seen=page.locator('.tc[data-ref="ask:41"]:visible').first();
  await page.getByText('내 차례',{exact:true}).locator('visible=true').first().click();
  await seen.waitFor();
  return {page,card:seen,sent,errors};
 };
 const snap=async(v,name)=>shots&&v.card.screenshot({path:shots+'/'+name+'.png'});
 try{
  let v=await open(many,{ok:true,say:'올렸어요'});
  const main=v.card.locator('.tc-main'),fold=v.card.getByRole('button',{name:'명령 보기'});
  assert.equal(await main.innerText(),'올리기');
  assert(!/git push|허락이 필요한/.test(await v.card.innerText()),'명령은 접혀 있다');
  assert.equal(await v.card.locator('input').count(),0);
  await snap(v,'last-1');await fold.click();
  assert.deepEqual(await v.card.locator('code').allInnerTexts(),many.items.map(i=>i.detail));
  await snap(v,'last-2');
  const flip=n=>v.card.getByRole('switch').nth(n);
  await flip(0).click();                          // 원본에 넣지 않으면 거기 기대는 올리기도 빠진다
  assert.equal(await flip(1).getAttribute('aria-checked'),'false');
  assert.equal(await flip(2).getAttribute('aria-checked'),'true');
  await snap(v,'last-3');
  await flip(2).click();assert(await main.isDisabled(),'다 빼면 할 것이 없다');
  await flip(1).click();assert.equal(await flip(0).getAttribute('aria-checked'),'true');   // 올리기를 되살리면 넣기도
  await main.click();await v.page.getByText('올렸어요').first().waitFor();
  assert.deepEqual(v.sent,[{...go,skip:['a2']}]);assert.deepEqual(v.errors,[]);await v.page.close();

  v=await open(one,{ok:false,say:'그 사이 원본이 바뀌었어요'});
  await snap(v,'last-4');
  assert.equal(await v.card.getByRole('button',{name:'명령 보기'}).count(),0);
  await v.card.getByRole('button',{name:'넣기',exact:true}).click();
  await v.page.getByText('그 사이 원본이 바뀌었어요').first().waitFor();
  assert.deepEqual(v.sent,[{allow:true,seen:true,skip:[]}]);assert(await v.card.isVisible());
  await v.card.getByRole('button',{name:'고칠 곳 말하기'}).click();
  await v.card.locator('input').fill('글씨를 더 크게');await snap(v,'last-5');await v.page.keyboard.press('Enter');
  await v.page.waitForTimeout(200);assert.deepEqual(v.sent[1],{text:'글씨를 더 크게'});
  assert.deepEqual(v.errors,[]);await v.page.close();

  const next={...many,open:true};
  v=await open(next,{status:409,ok:false});      // 한 줄에 다 말하지 못한 카드는 펼친 채로 온다
  await v.card.getByRole('switch').nth(2).click();
  next.text='그 사이 바뀐 것까지 올릴까요?';                // 다시 읽으면 뺀 표시 없이 새로 고른다
  await v.card.locator('.tc-main').click();await v.page.getByText(next.text).first().waitFor();
  assert.deepEqual(v.sent[0].skip,['a2']);
  assert.deepEqual(await v.card.getByRole('switch').evaluateAll(b=>b.map(e=>e.getAttribute('aria-checked'))),['true','true','true']);
  assert.deepEqual(v.errors,[]);await v.page.close();

  v=await open(many,{ok:true},{width:390,height:844});await fold0(v);assert(await v.page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));await snap(v,'last-6');
  console.log('PASS last card');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
async function fold0(v){await v.card.getByRole('button',{name:'명령 보기'}).click()}
