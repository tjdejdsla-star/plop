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
  const send=async t=>{const n=sent.length;await page.locator('#entry').fill(t);await page.keyboard.press('Enter');for(let i=0;i<100&&sent.length===n;i++)await page.waitForTimeout(50);for(let i=0;i<100&&!await page.locator('#composer .send.icon[title="보내기"]').count();i++)await page.waitForTimeout(50);const {engine,model,effort}=sent.at(-1);return [engine,model,effort]};
  await open();assert.equal(await say(),'','only the ring while plop chooses');assert.match(await at.getAttribute('aria-label'),/알아서/);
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
  // 완주는 보낸 말 하나에만
  await at.click();await press(effort,'End');assert.equal(await say(),'Opus 완주');await shut();
  assert.deepEqual(await send('다섯'),['claude','opus','finish']);
  assert.equal(await say(),'Opus 높음');assert.deepEqual(await send('여섯'),want);
  await open();assert.equal(await say(),'Opus 높음','and after a reload');
  await at.click();await pick('알아서');await press(effort,'Home');await shut();assert.deepEqual(await send('일곱'),[undefined,undefined,undefined]);
  // iPhone 첫 입력은 좁은 창 전용. 이미 맡긴 일의 설정을 바꾸거나 넓은 화면의 선택을 덮지 않는다.
  await page.setViewportSize({width:402,height:874});
  const face=page.locator('#composer .phone-ask'),field=page.locator('#ta');
  const reopenPhone=async()=>{
   await page.goto(origin+'/');await page.locator('.tb-t[data-v=plop]').click();await face.waitFor();await page.evaluate(()=>document.fonts.ready)
  };
  await reopenPhone();
  const panel=page.locator('#layer .home-picker');
  assert.equal(await face.innerText(),'');
  assert.equal(Math.round((await face.boundingBox()).width),38);
  await face.click();await panel.waitFor();
  await pick('Claude');await press(model,'Home','ArrowRight','ArrowRight');
  await press(effort,'Home','ArrowRight','ArrowRight','ArrowRight','End');
  assert.equal(await now(effort),'완주');
  await page.waitForTimeout(450);
  const sheetBox=await panel.boundingBox(),composeBox=await field.evaluate(el=>el.parentElement.getBoundingClientRect().toJSON());
  assert(Math.abs(sheetBox.x-composeBox.x)<1&&Math.abs(sheetBox.y+sheetBox.height+7-composeBox.y)<1,'picker follows composer');
  await shut();
  assert.equal(await field.getAttribute('placeholder'),'끝까지 해낼게요');
  assert.equal(await face.locator('small.finish').evaluate(el=>getComputedStyle(el).color),'rgb(29, 25, 9)');
  const base=sent.length;
  await field.fill('좁은 화면에서만');await page.locator('#send').click();
  for(let i=0;i<100&&sent.length===base;i++)await page.waitForTimeout(50);
  assert.equal(sent.length,base+1);
  const {engine:kind,model:which,effort:level}=sent[base];
  assert.deepEqual([kind,which,level],['claude','opus','finish']);
  await page.waitForFunction(()=>!document.querySelector('.phone-ask .finish'));
  await reopenPhone();
  assert.deepEqual((await face.innerText()).split(/\s+/).filter(Boolean),['Opus','높음']);
  await page.setViewportSize({width:320,height:568});await face.click();await panel.waitFor();
  await pick('알아서');await press(effort,'Home');await shut();
  assert.equal(await face.innerText(),'');
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth),320);
  await page.setViewportSize({width:1180,height:800});await open();
  assert.equal(await say(),'','narrow and wide keep separate drafts');
  await at.click();await pick('Gemini');await shut();
  engines=state.engines=engines.slice(0,1);await page.addInitScript(require('./stream_fixture.cjs'),state);await open();
  for(let i=0;i<60&&await say();i++)await page.waitForTimeout(50);
  assert.equal(await say(),'','an AI that is gone goes back to automatic');
  assert.deepEqual(errors,[]);console.log('pick_ai_browser: ok');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exit(1)});
