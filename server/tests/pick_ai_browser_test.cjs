// The composer's AI button: automatic or one AI, with its model and effort on two sliders. Real production HTML, no plop process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost',all=['low','medium','high','xhigh','max'];
const engine=(name,label,ladder)=>{ladder=ladder.map(([id,name,efforts=all])=>({id,name,efforts,...['opus','fable','neon'].includes(id)&&{finish:true}}));return {name,label,ok:true,choices:[...ladder].reverse(),ladder:ladder.length>1?ladder:[]}};
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
 try{
  let engines=[engine('claude','Claude',[['haiku','Haiku',[]],['opus','Opus'],['fable','Fable']]),engine('gemini','Gemini',[['carbon','Carbon',all.slice(0,3)],['neon','Neon',all.slice(0,4)]]),engine('local','Gemma',[['gemma','Gemma',[]]])];
  const errors=[],sent=[],threads=[{id:7,job:70,project:'사진',title:'소풍 사진',phase:'run',sub:'',engine:'claude',updated:Date.now()/1000}];
  const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines,firstrun:{show:false,todo:[{id:'send',done:true}]}};
  const page=await browser.newPage({viewport:{width:1180,height:800},serviceWorkers:'block',locale:'ko-KR',reducedMotion:'reduce'});page.setDefaultTimeout(20000);
  page.on('pageerror',e=>errors.push(e.stack||String(e)));
  await page.addInitScript(require('./stream_fixture.cjs'),state);
  await page.route('**/*',r=>{
   const q=r.request(),u=new URL(q.url()),k=u.pathname;
   if(u.origin!==origin)return r.abort();
   if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
   if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
   if(k==='/capture'){sent.push(q.postDataJSON());return r.fulfill({json:{parts:[],talk:{id:5}}})}
   if(k==='/engines')return r.fulfill({json:{engines}});
   if(k==='/desktop')return r.fulfill({json:{version:1,permission:{level:'basic',level_threads:{}},items:threads,assignmentLimit:12,projects:[{name:'사진'}]}});
   return r.fulfill({json:k==='/state'?state:k==='/threads'?{threads}:{ok:true}});
  });
  const at=page.locator('#engine button'),menu=page.locator('#layer .sheet'),model=menu.getByRole('slider',{name:'모델'}),effort=menu.getByRole('slider',{name:'노력 정도'});
  const open=()=>page.goto(origin+'/').then(()=>at.waitFor()),pick=t=>menu.getByRole('button',{name:t,exact:true}).click();
  const now=s=>s.getAttribute('aria-valuetext'),press=async(s,...keys)=>{for(const k of keys)await s.press(k);return now(s)},shut=()=>page.keyboard.press('Escape').then(()=>menu.waitFor({state:'detached'}));
  const say=async()=>(await at.innerText()).split(/\s+/).filter(Boolean).join(' '),stops=async s=>{const got=[await press(s,'Home')];for(let i=+await s.getAttribute('aria-valuemax');i>0;i--)got.push(await press(s,'ArrowRight'));return got};
  const send=async t=>{const n=sent.length;await page.locator('#entry').fill(t);await page.keyboard.press('Enter');for(let i=0;i<100&&sent.length===n;i++)await page.waitForTimeout(50);for(let i=0;i<100&&await page.locator('#entry').inputValue();i++)await page.waitForTimeout(50);const {engine,model,effort}=sent.at(-1);return [engine,model,effort]};
  await open();assert.equal(await say(),'','all automatic: only the ring');const ring=await at.boundingBox();assert.deepEqual([ring.width,ring.height],[28,28]);
  assert.deepEqual(await send('하나'),[undefined,undefined,undefined],'automatic sends nothing');
  // 알아서 두고 노력만
  await at.click();await menu.locator('[aria-label="노력 정도"][aria-valuetext]').waitFor();
  assert.equal(await model.getAttribute('tabindex'),'-1','no model to choose until an AI is picked');
  assert.deepEqual(await stops(effort),['알아서','낮음','보통','높음','아주 높음','완주']);
  assert.equal(await press(effort,'ArrowLeft','ArrowLeft'),'높음');assert.equal(await say(),'높음');
  await shut();assert.deepEqual(await send('둘'),[undefined,undefined,'high']);
  // AI 를 고르면 그 모델들, 노력은 고른 그대로
  await at.click();await pick('Claude');
  assert.deepEqual([await stops(model),await now(effort)],[['알아서','Haiku','Opus','Fable'],'높음'],'the effort survives passing a model that has none');
  assert.equal(await press(model,'ArrowLeft','ArrowLeft'),'Haiku');assert.deepEqual([await effort.getAttribute('tabindex'),await say()],['-1','Haiku'],'a light model has no effort row');
  await press(model,'ArrowRight');await press(effort,'End','ArrowLeft');assert.equal(await say(),'Opus 아주 높음');
  await page.waitForTimeout(100);const box=await menu.boundingBox(),bar=await page.locator('#chat #composer').boundingBox();
  assert(box.y>=0&&box.y+box.height<=bar.y,'the menu stays above the composer');
  // 두 줄의 왼쪽 끝과 오른쪽 끝, 위아래 여백이 맞고, 이름은 "노력"과 첫 점의 한가운데
  const [near,far,top0,low,mid]=await menu.evaluate(s=>{const B=s.getBoundingClientRect(),f=s.querySelector('.fold[data-k=effort]'),at=e=>{const r=document.createRange();r.selectNodeContents(e);return r.getBoundingClientRect()},c=b=>(b.top+b.bottom)/2,dot=13-3.9;
   const S=f.querySelector('.slide').getBoundingClientRect(),b=at(f.querySelector('b')),n=at(f.querySelector('.slideName')),t=[...s.querySelectorAll('.ais button')],last=at(t.at(-1).querySelector('.truncate'));
   return [b.left-t[0].querySelector('i').getBoundingClientRect().left,last.right-(S.right-dot),c(last)-B.top,B.bottom-c(b),n.left-b.right-(S.left+dot-n.right)]});
  assert([near,far,top0-low,mid].every(v=>Math.abs(v)<=1.5),[near,far,top0,low,mid].join(' '));
  // 노란 반응은 노력의 완주에만
  const top=menu.locator('.slideName.top');assert.equal(await press(model,'End'),'Fable');assert.equal(await top.count(),0,'every model looks alike');await press(model,'ArrowLeft');
  // 손으로 밀기
  const b=await effort.boundingBox(),x=i=>b.x+13+(b.width-26)*i/5,y=b.y+b.height/2;
  await page.mouse.move(x(4),y);await page.mouse.down();await page.mouse.move(x(3.6),y);assert.equal(await now(effort),'아주 높음','it holds on a little');
  await page.mouse.move(x(3.2),y);assert.equal(await now(effort),'높음');await page.mouse.move(x(9),y,{steps:12});assert.equal(await now(effort),'완주');await page.mouse.up();
  assert.equal(await say(),'Opus 완주');assert.deepEqual(await top.allInnerTexts(),['완주']);
  await pick('Gemini');assert.deepEqual([await now(model),await now(effort)],['알아서','완주']);
  assert.equal(await press(model,'End'),'Neon');await press(effort,'ArrowLeft');assert.equal(await now(effort),'아주 높음');
  await press(model,'ArrowLeft');assert.equal(await now(effort),'높음','the highest this model has');assert.equal(await effort.getAttribute('aria-valuemax'),'3','only strong models see it through');
  await press(model,'ArrowRight');assert.equal(await now(effort),'아주 높음','and back');await press(effort,'End');assert.equal(await now(effort),'완주');
  await press(model,'ArrowLeft');assert.equal(await now(effort),'높음');await press(model,'ArrowRight');assert.equal(await now(effort),'아주 높음','it does not come back by itself');
  await press(model,'ArrowLeft');
  await pick('Gemma');assert.deepEqual([await model.getAttribute('tabindex'),await effort.getAttribute('tabindex'),await say()],['-1','-1','Gemma'],'nothing to choose on this computer');
  await pick('Claude');assert.equal(await say(),'Opus 아주 높음','each AI remembers its model');await press(effort,'End','ArrowLeft','ArrowLeft');await shut();
  const want=['claude','opus','high'];
  assert.deepEqual(await send('셋'),want);assert.deepEqual(await send('넷'),want,'it stays until changed');
  // 새 판이 나오면 골라 둔 이름의 번호도 따라 바뀐다
  const name=v=>{for(const m of ['ladder','choices'])engines[0][m].find(x=>x.id==='opus').name=v};
  name('Opus 5.6');await at.click();for(let i=0;i<60&&await say()!=='Opus 5.6 높음';i++)await page.waitForTimeout(50);
  assert.equal(await say(),'Opus 5.6 높음');await shut();name('Opus');await at.click();for(let i=0;i<60&&await say()!=='Opus 높음';i++)await page.waitForTimeout(50);await shut();
  // 완주는 보낸 말 하나에만
  const hint=()=>page.locator('#entry').getAttribute('placeholder'),plain=await hint();
  await at.click();await press(effort,'End');assert.equal(await say(),'Opus 완주');assert.equal(await hint(),'끝까지 해낼게요');await shut();
  assert.deepEqual(await send('다섯'),['claude','opus','finish']);
  assert.equal(await say(),'Opus 높음');assert.equal(await hint(),plain);assert.deepEqual(await send('여섯'),want);
  await open();assert.equal(await say(),'Opus 높음','and after a reload');
  await at.click();await pick('알아서');await press(effort,'Home');await shut();assert.deepEqual(await send('일곱'),[undefined,undefined,undefined]);
  await at.click();await pick('Gemini');await shut();
  engines=state.engines=engines.slice(0,1);await page.addInitScript(require('./stream_fixture.cjs'),state);await open();
  for(let i=0;i<60&&await say()!=='';i++)await page.waitForTimeout(50);
  assert.equal(await say(),'','an AI that is gone goes back to automatic');
  assert.deepEqual(errors,[]);console.log('pick_ai_browser: ok');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
