// What someone sees on the main screen right after setup: a short tour, once, and Mac permissions that tell the truth.
// Real production HTML, no plop process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost';

const cases={
 async 'the tour starts by itself, once'(open){
  const t=await open({firstrun:{show:false,todo:[{id:'send',done:false}]}}),{page}=t;
  await page.locator('.spot-tip').getByText('시킬 일을 적어요').waitFor();
  assert.equal(await page.evaluate(()=>localStorage.getItem('plopView')),'simple');
  await page.locator('.spot-tip [data-k=give]').click();
  await page.locator('.spot-tip').getByText('보내요').waitFor();
  assert.equal(await page.locator('#studio #entry').inputValue(),'이번 주 소식 찾아서 정리해 줘');
  assert.deepEqual(t.sent.map(s=>s[0]).filter(k=>k!=='/workfolders'),[],'trying the example sends nothing by itself');   // it only looks up which folder that work would use
  await page.reload();await t.ready();await page.waitForTimeout(1600);
  assert.equal(await page.locator('.plop-spot').count(),0);
 },
 async 'the tour lets go once the line is sent, so the answer shows'(open){
  const {page}=await open({firstrun:{show:false,todo:[{id:'send',done:false}]}});
  await page.locator('.spot-tip').getByText('시킬 일을 적어요').waitFor();
  await page.locator('#studio #entry').fill('세탁소 몇 시까지 해?');
  await page.locator('.spot-tip').getByText('보내요').waitFor();
  await page.locator('#studio #composer .send').click();
  await page.locator('.plop-spot').waitFor({state:'detached'});
  await page.locator('#studio #home-say').getByText('밤 9시까지 해요').waitFor();
 },
 async 'no tour for someone who already uses plop, or without an AI'(open){
  for(const o of [{firstrun:{show:false,todo:[{id:'send',done:true}]}},{firstrun:{show:false,no_ai:true,todo:[{id:'send',done:false}]}}]){
   const {page}=await open(o);await page.waitForTimeout(1600);
   assert.equal(await page.locator('.plop-spot').count(),0);
  }
 },
 async 'only work under way is listed below the drop, and what runs comes first'(open){
  const row=(id,phase)=>({id,title:'Thread '+id,project:'P',phase,sub:'',updated:id,pinned:false,engine:'claude',model:'',job:id,need:null}),many=(n,phase)=>Array.from({length:n},(_,i)=>row(i+1,phase));
  for(const [items,want] of [[many(9,'done'),[]],[[...many(3,'done'),row(4,'new'),row(5,'wait'),row(6,'run')],[5,6]],[[...many(7,'apply'),row(8,'run')],[8,1,2,3,4,5]]]){
   const {page}=await open({items});await page.waitForTimeout(900);
   assert.deepEqual(await page.locator('#studio #home-flow .flow').evaluateAll(a=>a.map(e=>+e.dataset.id)),want);
  }
 },
 async 'the answer keeps clear of the drop and of the list, however long it is'(open){
  const row=id=>({id,title:'Thread '+id,project:'P',phase:'run',sub:'',updated:id,pinned:false,engine:'claude',model:'',job:id,need:null});
  for(const text of ['네','밤 9시까지 해요. '.repeat(14),'밤 9시까지 해요. '.repeat(90)]){
   const {page}=await open({items:[row(1),row(2)],answer:text}),at=s=>page.locator('#studio '+s).evaluate(e=>{const r=e.getBoundingClientRect();return{top:r.top,bottom:r.bottom,h:r.height}});
   await page.locator('#studio #entry').fill('세탁소 몇 시까지 해?');await page.locator('#studio #composer .send').click();
   await page.locator('#studio #home-say').getByText(text.trim().slice(0,1)).waitFor();await page.waitForTimeout(700);
   const drop=await at('#home-drop'),say=await at('#home-say'),list=await at('#home-flow');
   assert(say.top-(drop.top+drop.h*.92)>=drop.h*.18,'room for the shadow of the drop');
   assert(list.top>=say.bottom+8,'the list moves down for the answer');
  }
 },
 async 'pressing anywhere else gives the answer back to the drop, writing on keeps it'(open){
  const {page}=await open({}),say=page.locator('#studio #home-say'),entry=page.locator('#studio #entry');
  await entry.fill('세탁소 몇 시까지 해?');await page.locator('#studio #composer .send').click();
  await say.getByText('밤 9시까지 해요').waitFor();
  await say.click();await entry.click();await page.keyboard.type('그럼 ');await page.waitForTimeout(300);assert(await say.isVisible());
  const at=await page.locator('#studio #home-main').boundingBox();await page.mouse.click(at.x+20,at.y+at.height-20);
  await say.waitFor({state:'hidden',timeout:2000});assert.equal(await entry.inputValue(),'그럼 ');
 },
 async 'what the AI is doing is told above the drop until the answer comes'(open){
  const {page,tell}=await open({slow:true}),line=page.locator('#studio #home-doing'),say=page.locator('#studio #home-say');
  assert.equal(await line.textContent(),'');
  await page.locator('#studio #entry').fill('내일 서울 날씨 어때?');await page.locator('#studio #composer .send').click();
  await line.getByText('생각하는 중').waitFor();
  await tell('doing',{reply_id:3,do:'web',say:'지난 말 검색 중'});   // told about an earlier line
  await tell('talk',{id:12,text:'',done:false});await page.waitForTimeout(400);assert.equal(await line.textContent(),'생각하는 중');
  await tell('doing',{reply_id:12,do:'web',say:'‘내일 서울 날씨’ 검색 중'});await line.getByText('검색 중').waitFor();
  const at=async s=>page.locator('#studio '+s).boundingBox(),drop=await at('#home-drop'),told=await at('#home-doing'),main=await at('#home-main');
  assert(told.y>=main.y+6&&told.y+told.height<=drop.y+1,'between the edge and the water');
  assert(Math.abs(told.x+told.width/2-drop.x-drop.width/2)<1,'over the middle of the drop');
  await tell('talk',{id:12,text:'맑고 추워요',rich:'맑고 **추워요**',done:true});await say.getByText('맑고 추워요').waitFor();
  assert.equal(await say.locator('b,strong').first().textContent(),'추워요','bold words stay bold');
  await page.waitForTimeout(300);assert.equal(await line.textContent(),'');
 },
 async 'work that is left is offered even when the answer overtakes the reply to sending'(open){
  const o={slow:true,width:390,at:'?narrow'},t=await open(o);
  o.before=async()=>{await t.tell('route',{reply_id:12,to:'talk'});await t.tell('talk',{id:12,text:'밝은 색이 좋아요',done:true,extra:{offer:'task'}})};
  await t.page.locator('#ta').fill('간판 색 뭐가 좋아?');await t.page.locator('#ta').press('Enter');
  await t.page.getByText('일로 맡기기').first().waitFor({timeout:8000});
 },
 async 'the line is up in a second whichever way it goes, and the drop goes straight to thinking'(){
  const make=new Function(fs.readFileSync(web+'/desktop/live.js','utf8')+';return liveWater()');
  for(let way=0;way<10;way++){
   const w=make(),run=sec=>{for(let i=0;i<sec*120;i++)w.advance(1/120)},flying=()=>w.sats.some(s=>s.free);
   w.still(150,120,62);w.V.from={x:150,y:420};w.mood('idle',true);w.play('send',{only:way});run(.35);w.mood('think',false);
   let t=0;while(flying()&&t<3){run(.05);t+=.05}
   assert(t<.8,'way '+way+' keeps one waiting on its way up');run(.35);assert.equal(w.now(),'spin','way '+way);
  }
 },
 async 'the next line does not wait for the water that is still out'(){
  const make=new Function(fs.readFileSync(web+'/desktop/live.js','utf8')+';return liveWater()');
  const quick=[0,2,4,6,8,9],rise=(before,most,ways=quick)=>{for(const way of ways){
   const w=make(),run=sec=>{for(let i=0;i<sec*120;i++)w.advance(1/120)};
   w.still(150,120,62);w.V.from={x:150,y:420};w.mood('idle',true);run(1);const flying=before(w,run),up=()=>w.sats.some(s=>s.up);
   w.play('send',{only:way});let t=0;while(!up()&&t<4){run(1/60);t+=1/60}
   assert(t<most,flying+' holds back way '+way);while(up()&&t<4){run(1/60);t+=1/60}assert(t<most+1.05,flying+' slows way '+way);assert(w.M.r>35,flying+': there is a drop to go into, way '+way);
  }};
  rise(w=>{w.take(150,235,15);return 'a bubble going in'},.05,[...Array(10).keys()]);
  for(const mood of['think','work'])rise((w,run)=>{w.mood(mood,false);run(4);return mood},.05);
  const rows=[0,1].map(i=>({x:40,y:260+38*i,b:null}));let then=0;
  rise((w,run)=>{rows.forEach(r=>{r.b=null;w.plant(r)});run(.5);w.play('done',{done:rows[0],then(){then++}});run(1.2);return 'a finished job'},1.2);
  assert.equal(then,quick.length,'what follows a finished job still runs');
  // While the ring is out the drop takes a moment to gather, so the ways that play in front of it are left for another time
  for(let n=0;n<12;n++){const w=make(),run=sec=>{for(let i=0;i<sec*120;i++)w.advance(1/120)},up=()=>w.sats.some(s=>s.up);
   w.still(150,120,62);w.V.from={x:150,y:420};w.mood('think',false);run(3);w.play('send');let t=0;while((t<.1||up())&&t<4){run(1/60);t+=1/60}assert(t<1.1,'in within a second while thinking')}
 },
 async 'a drop joins through a neck that thickens, and only then goes in'(){
  const make=new Function(fs.readFileSync(web+'/desktop/live.js','utf8')+';return liveWater()');
  for(let n=0;n<44;n++){
   const way=n%11,w=make(),run=sec=>{for(let i=0;i<sec*120;i++)w.advance(1/120)},seen=new Map();
   w.still(150,120,62);w.V.from={x:150,y:420};w.mood('idle',true);run(1);way<10?w.play('send',{only:way}):w.take(150,235,15);
   for(let i=0;i<200;i++){w.advance(1/120);for(const s of w.sats){const p=s.cap;if(!p)continue;assert(s.kk>0,'way '+way+': the water has no width to join with');
    if(p.l>0&&p.l<1)seen.set(s,(seen.get(s)||0)+1/120);
    if(p.l>0&&p.l<.6)assert(p.D-w.M.r-s.r>-s.r*.45,'way '+way+' is inside before the neck is there')}}
   assert(seen.size,'way '+way+' never joins');for(const t of seen.values())assert(t>.07&&t<.2,'way '+way+' shows its neck for '+t.toFixed(3)+'s')}
 },
 async 'the next line goes in beside the bubble, not into it'(){
  const make=new Function(fs.readFileSync(web+'/desktop/live.js','utf8')+';return liveWater()');
  for(let n=0;n<90;n++){
   const way=n%10,w=make(),near=()=>w.sats.filter(s=>!s.up&&s.ret&&s.r>6)[0];
   w.still(150,120,62);w.mood('idle',true);w.V.from={x:100+n%7*16,y:400};w.take([60,150,240][n%3],235,14);for(let i=0;i<n%5*5;i++)w.advance(1/120);w.play('send',{only:way});
   for(let i=0;i<150;i++){w.advance(1/120);const a=near();for(const s of w.sats)if(a&&s.up&&s.r>6)assert(Math.hypot(a.x-s.x,a.y-s.y)>(a.r+s.r)*1.05,'way '+way+' runs into the bubble');
    const[p,q]=w.sats.filter(s=>s.up&&s.ret);if(q)assert(Math.hypot(p.x-q.x,p.y-q.y)>(p.r+q.r)*1.05,'the two halves run into each other')}}
 },
 async 'a slow computer draws the water lighter, step by step, and gets it back'(){
  const src=fs.readFileSync(web+'/desktop/live.js','utf8'),at=src.indexOf('function waterLoad(){'),make=dpr=>new Function('devicePixelRatio',src.slice(at,src.indexOf('\n}\n',at)+2)+';return waterLoad()')(dpr);
  const run=(w,ms,sec)=>{for(let t=0;t<sec*1000;t+=ms)w.tick(ms)};
  const w=make(1);run(w,16.7,20);assert.deepEqual([w.d,w.slow],[1,false],'nothing changes where it runs well');
  run(w,60,2);assert.equal(w.slow,true,'30 a second first, just as sharp');assert.equal(w.d,1);
  run(w,60,4);assert.equal(w.d,.75);run(w,33.4,29);assert.equal(w.d,.75);run(w,33.4,4);assert.equal(w.d,1);run(w,33.4,100);assert.equal(w.slow,true,'waits longer before trying again');for(let n=0;w.slow&&n<900;n++)w.tick(33.4);run(w,16.7,20);assert.equal(w.slow,false);
  const hi=make(2);run(hi,40,5);assert.equal(hi.d,1.5);assert.equal(hi.slow,false);
  const soft=make(1.25);soft.soft();assert.deepEqual([soft.d,soft.slow],[1,true]);run(soft,33.4,600);assert.equal(soft.slow,true,'no graphics card: stays there');
  assert.equal(soft.early(116.7,100),true);assert.equal(soft.early(133.4,100),false);
 },
 async 'a hint never holds up the answer to what was just pressed'(open){
  const all=fs.readFileSync(web+'/page.html','utf8'),at=all.indexOf('let tT=0, tQ=[]'),src=all.slice(at,all.indexOf('function wToastAt(',at));
  const {page}=await open({});
  assert.deepEqual(await page.evaluate(async src=>{
   const el=document.createElement('div'),say=new Function('$','doc','wToastAt',src+';return wToast')(()=>el,document,()=>{}),seen=[];
   say('저장했어요');say('아이폰에서도 이어 볼 수 있어요','잇기',()=>{},9000);say('보관했어요');
   await new Promise(r=>setTimeout(r,400));seen.push(el.firstChild.textContent);
   await new Promise(r=>setTimeout(r,2400));seen.push(el.firstChild.textContent);
   say('끝났어요','결과 보기',()=>{});await new Promise(r=>setTimeout(r,400));seen.push(el.firstChild.textContent);   // shown only once, so it is not covered
   say('지웠어요');await new Promise(r=>setTimeout(r,400));seen.push(el.firstChild.textContent);
   return seen;
  },src),['보관했어요','아이폰에서도 이어 볼 수 있어요','아이폰에서도 이어 볼 수 있어요','지웠어요']);
 },
 async 'jobs that end right after something was put away do not take the way back'(open){
  const {page,tell}=await open({}),job=id=>({id,title:'다른 일 '+id,at:'9:00'}),state=done=>({asks:[],jobs:[],done,worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]}});
  const up=()=>page.evaluate(()=>[document,...[...document.querySelectorAll('*')].map(e=>e.shadowRoot).filter(Boolean)].flatMap(r=>[...r.querySelectorAll('#toast.on')]).map(e=>e.textContent));
  await page.setViewportSize({width:820,height:900});await tell('state',state([job(1)]));
  let done=[job(1)],n=1;
  for(const [where,many,news] of [['plop',1,/^끝났어요 · 다른 일/],['projects',1,/^끝났어요 · 다른 일/],['projects',2,/^끝난 일 2개/]]){
   await page.evaluate(v=>plopWide.go(v),where);await page.waitForTimeout(500);
   await page.evaluate(()=>plopWide.toast('보관했어요','실행 취소',1900));await page.waitForTimeout(300);
   for(let i=0;i<many;i++)done=[job(++n),...done];
   await tell('state',state(done));await page.waitForTimeout(700);
   assert.deepEqual(await up(),['보관했어요실행 취소'],where+' '+many);
   await page.waitForTimeout(1500);const after=await up();
   assert.equal(after.length,1);assert.match(after[0],news,'the news comes after it');
   await page.waitForTimeout(4600);
  }
 },
 async 'the hint shown only once is not covered on a narrow page either'(open){
  const all=fs.readFileSync(web+'/page.html','utf8'),at=all.indexOf('function toast(t,act,fn,ms,lv)'),src=all.slice(at,all.indexOf('function tellLimit(',at));
  const lv=re=>+all.match(re)[1],hint=lv(/'잇기',\(\)=>frTodoGo\('phone'\),9000,(\d)\)/),done=lv(/'결과 보기',function\(\)\{ sheetDone\(d\) \},0,(\d)\)/);
  const {page}=await open({});
  assert.deepEqual(await page.evaluate(([src,hint,done])=>{
   const el=document.createElement('div'),h=(t,c,x)=>Object.assign(document.createElement(t),{textContent:x}),say=new Function('toastEl','h','let toastLv=0,toastT=0;'+src+';return toast')(el,h),seen=()=>el.firstChild.textContent;
   say('이어 보기','잇기',()=>{},9000,hint);say('끝났어요','결과 보기',()=>{},0,done);const kept=seen();say('저장했어요');return [kept,seen()];
  },[src,hint,done]),['이어 보기','저장했어요']);
 },
 async 'what was being written is still there after looking elsewhere'(open){
  const {page,ready}=await open({}),go=v=>page.locator('#studio #rail [data-do='+v+']').click(),box=v=>page.locator('#studio #'+v);
  await go('memo');await box('memo-new').fill('화분 흙 사기');
  await go('auto');await box('auto-new').fill('매일 아침 8시에');
  await go('memo');assert.equal(await box('memo-new').inputValue(),'화분 흙 사기');
  await go('auto');assert.equal(await box('auto-new').inputValue(),'매일 아침 8시에');
  await page.goto(origin+'/');await page.reload();await ready();
  await page.locator('#studio #upload').setInputFiles({name:'표.txt',mimeType:'text/plain',buffer:Buffer.from('1')});
  await page.locator('#studio #attached').getByText('표.txt').waitFor();await page.waitForTimeout(300);
  await page.reload();await ready();await page.locator('#studio #attached').getByText('표.txt').waitFor();
  await page.evaluate(()=>sessionStorage.setItem('plopSettingsAt','look'));   // left there when the language changes
  await page.reload();await page.locator('.settings-rail [data-v=look][aria-current]').waitFor();
 },
 async 'work that was called off says so, by name, on its own page'(open){
  const job={id:913,title:'화분 물 주기 표',status:'canceled',plan:[]};
  const {page}=await open({width:390,at:'#open=done:913',more:{'/jobs/913':{job}}});
  await page.locator('.dn .dt').getByText(job.title).waitFor();
  await page.locator('.dn-card').getByText('그만뒀어요').waitFor();assert.equal(await page.locator('.dn-card .rc-step').count(),0);
  if(process.env.SHOTS)await page.screenshot({path:process.env.SHOTS+'/gone.png'});
 },
 async 'what plop remembers is one box for each heading, saved as the same sheet'(open){
  const head='# 나에 대해\n<!-- 안내 -->\n\n',text=head+'## 기준\n- 보고서는 한 장으로 (고정)\n\n## 자리\n\n## 그 밖\n- 아침 회의\n';
  const {page,sent}=await open({more:{'/memory':{sheets:[{id:'me',kind:'me'}]},'/memory/me':{text,ver:'1',hint:''}}}),box=page.locator('#studio #auto-sheet textarea');
  await page.locator('#studio #rail [data-do=auto]').click();await page.locator('#studio').getByText('나를 기억하기').first().click();await box.first().waitFor();
  assert.deepEqual(await box.evaluateAll(a=>a.map(e=>[e.getAttribute('aria-label'),e.value])),[['기준','보고서는 한 장으로 (고정)'],['자리',''],['그 밖','아침 회의']]);
  const save=page.locator('#studio [data-do=au-sheet-save]');assert(await save.isDisabled());
  await box.nth(1).fill('사진은 바탕 화면\n영수증은 문서');await save.click();
  await page.waitForFunction(()=>true);for(let n=0;n<40&&!sent.some(v=>v[0]==='/memory/me');n++)await page.waitForTimeout(50);
  assert.deepEqual(sent.find(v=>v[0]==='/memory/me')[2],{text:text.replace('## 자리\n','## 자리\n- 사진은 바탕 화면\n- 영수증은 문서\n'),ver:'1'});
  // a notice sits right above the message box, clear of the tabs
  await page.locator('#studio #rail [data-do=home]').click();await page.locator('#studio #upload').setInputFiles({name:'0.txt',mimeType:'text/plain',buffer:Buffer.alloc(0)});
  const note=page.locator('#studio #toast');await note.getByText('빈 파일').waitFor();
  const at=async l=>l.boundingBox(),n=await at(note),c=await at(page.locator('#studio #composer'));
  assert(Math.abs(c.y-n.y-n.height-12)<2,JSON.stringify([n,c]));assert(Math.abs(n.x+n.width/2-c.x-c.width/2)<2);
 },
 async 'turning on Mac permissions'(open){
  const mac={files:null,accessibility:false,screen:false,control:{name:'손쉬운 사용',quick:true},automation:[{id:'finder',name:'Finder',ok:null}]};
  const t=await open({mac}),{page}=t,row=await t.permissions();
  assert.deepEqual(await row.allInnerTexts().then(a=>a.map(x=>x.split('\n').map(s=>s.trim()).filter(Boolean))),
   [['파일 및 폴더','데스크탑, 문서, 다운로드를 읽어요','켜기'],['손쉬운 사용','앱을 대신 누르고 글자를 넣어요','켜기'],['화면 기록','화면을 보고 확인해요','켜기'],['자동화','Finder·메모·캘린더를 다뤄요','쓸 때 물어요']]);
  assert.equal(await page.locator('#wdS [data-s3=macopen].dk').count(),1,'one dark button: the next thing to do');
  for(const [i,pane] of [[0,'files'],[1,'accessibility'],[2,'screen']]){
   await row.nth(i).getByRole('button',{name:'켜기'}).click();
   await page.locator('.spot-tip').getByText('켜졌어요').waitFor();
   assert.match(await row.nth(i).innerText(),/켜짐/);
   assert.deepEqual(t.sent.at(-1),['/internal/direct','direct',{action:'settings',pane}]);
   await page.locator('.plop-spot').waitFor({state:'detached'});
  }
 },
 async 'macOS 27.3 calls it something else and has no one-click way'(open){
  const mac={files:true,accessibility:false,screen:true,control:{name:'시스템 및 앱 보호 기능 오버라이드',quick:false},automation:[{id:'finder',name:'Finder',ok:true},{id:'mail',name:'Mail',ok:null}]};
  const row=await (await open({mac})).permissions();
  assert.deepEqual((await row.nth(1).innerText()).split('\n').map(s=>s.trim()).filter(Boolean),['시스템 및 앱 보호 기능 오버라이드','시스템 설정에서 + 로 plop 을 더하고, 다룰 앱을 골라요','열기']);
  assert.match(await row.nth(3).innerText(),/켜짐/);
 }
};

(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 const only=process.argv.slice(2).join(' ');let bad=0;
 async function run(name,test){
  const pages=[],errors=[];
  async function open(o){
   const context=await browser.newContext({viewport:{width:o.width||1280,height:800},serviceWorkers:'block',locale:'ko-KR',reducedMotion:'reduce'}),page=await context.newPage(),sent=[];
   pages.push(context);page.setDefaultTimeout(20000);
   page.on('pageerror',e=>errors.push(e.stack||String(e)));
   const mac=o.mac&&{...o.mac};
   const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[{id:-801,role:'plop',kind:'done',text:'안내문 만들기를 마쳤어요',done:true}],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines:[{name:'claude',ok:true}],firstrun:o.firstrun||{show:false,todo:[]}};
   if(o.slow)state.talk.push({id:3,role:'plop',kind:'talk',text:'네',done:true});   // an earlier answer
   await page.addInitScript(require('./stream_fixture.cjs'),state);
   await page.route('**/*',async r=>{
    const q=r.request(),u=new URL(q.url()),k=u.pathname;
    if(u.origin!==origin)return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
    if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
    if(q.method()==='POST'&&k!=='/desktop/seen'){
     const body=q.postDataJSON();sent.push([k,q.headers()['x-plop-settings'],body]);
     if(k==='/internal/direct'&&mac)setTimeout(()=>{mac[body.pane]=true},400);   // turned on in System Settings a moment later
    }
    if(k==='/capture'&&o.before)await o.before();
    if(k==='/capture'&&o.slow)return r.fulfill({json:{ok:true,parts:[],talk:{id:11,reply_id:12},route:{to:'pending',reply_id:12}}});   // still being answered
    if(k==='/capture'){   // a question: answered in the drop, no thread of its own
     state.talk.push({id:1,role:'me',text:q.postDataJSON().text,ts:Date.now()/1000},{id:2,role:'plop',text:o.answer||'밤 9시까지 해요',ts:Date.now()/1000});
     setTimeout(()=>page.evaluate(s=>window.events.dispatchEvent(new MessageEvent('state',{data:JSON.stringify(s)})),state),300);
    }
    if(k==='/internal/direct/access')return mac?r.fulfill({json:mac}):r.fulfill({status:403,json:{}});
    if(o.more?.[k])return r.fulfill({json:o.more[k]});
    if(k==='/desktop')return r.fulfill({json:{version:1,workfolders:1,permission:{level:'basic',level_threads:{}},items:o.items||[],assignmentLimit:12,projects:[]}});
    return r.fulfill({json:k==='/state'?state:{ok:true}});
   });
   const ready=()=>page.locator('#studio #home-drop').waitFor();
   await page.goto(origin+'/'+(o.at||''));if(!o.at)await ready();
   const tell=(event,data)=>page.evaluate(([e,d])=>window.events.dispatchEvent(new MessageEvent(e,{data:JSON.stringify(d)})),[event,data]);
   return {page,sent,ready,tell,async permissions(){
    await page.locator('#studio [data-do=preferences]').click();
    await page.locator('.settings-rail [data-v=mac]').click();
    const box=page.locator('#wdS .s3x').filter({hasText:'화면 기록'});await box.waitFor();
    return box.locator('.s3r');
   }};
  }
  try{await test(open);assert.deepEqual(errors,[]);console.log('ok  ',name)}
  catch(e){bad++;console.log('FAIL',name,'\n',e.stack||e,errors.join('\n'));if(process.env.SHOTS)for(const [i,c] of pages.entries())await c.pages()[0]?.screenshot({path:`${process.env.SHOTS}/first-home-${i}.png`})}
  for(const c of pages)await c.close();
 }
 for(const c of Object.entries(cases).filter(([n])=>n.includes(only)))await run(...c);   // one at a time: every page draws the drop
 await browser.close();process.exitCode=bad?1:0;
})();
