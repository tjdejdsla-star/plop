// Sending from the main screen: the words leave from exactly where they were typed and gather into the drop, and the hint stays out of the way until they are gone. Real production HTML, no plop process.
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path');
const {chromium}=require(process.env.PW||'playwright');
const web=path.resolve(__dirname,'../web'),origin='http://localhost';
const SHORT='이번 주 수업 준비물을 정리해 주세요',LONG='오늘 오후 수업에서 쓸 준비물을 모두 정리하고, 빠진 것이 있으면 어디서 살 수 있는지도 같이 찾아서 표로 만들어 주세요. 색연필은 이미 충분하고 도화지도 넉넉해요.\n둘째 줄\n셋째 줄\n넷째 줄';

/* 프레임마다: 낱말이 떠 있는가, 안내 글자가 얼마나 비치는가, 칸의 윗선은 어디인가 */
const watch=page=>page.evaluate(()=>{
 const root=window.drawn,q=s=>root.querySelector(s),el=q('#entry'),seen=window.seen=[];
 const alpha=c=>{const m=c.match(/[\d.]+/g).map(Number);return m.length>3?m[3]:1};
 (function f(){
  const say=[...root.querySelectorAll('#spill span')].filter(s=>s.textContent&&getComputedStyle(s).opacity>.02);
  seen.push({words:say.length,layer:!!q('#spill'),value:el.value,hint:el.value?0:alpha(getComputedStyle(el,'::placeholder').color),top:q('#composer').getBoundingClientRect().top,text:say.map(s=>s.textContent).join('')});
  requestAnimationFrame(f)
 })();
});
const seen=page=>page.evaluate(()=>window.seen);
const rest=page=>page.waitForFunction(()=>{const r=window.drawn;return !r.querySelector('#spill')&&window.seen.some(f=>f.layer)});
const clean=(frames,why)=>{const both=frames.filter(f=>f.words&&f.hint>.01);assert.equal(both.length,0,why+': the hint never shows while a word is on its way')};

/* 떠나기 바로 전과 떠나는 첫 장면의 글자가 같은가. 가장자리 번짐은 켜마다 조금 달라서, 한 픽셀 밀어 본 것들보다 제자리가 훨씬 잘 맞는지와 글자의 진하기로 본다 */
async function same(page,entry,top,leave){
 const clip=await entry.evaluate(e=>{e.style.caretColor='transparent';const b=e.getBoundingClientRect();return {x:b.x,y:b.y,width:b.width,height:Math.min(b.height,e.scrollHeight)}});
 const before=await page.screenshot({clip});await leave();
 const {off,ink}=await page.evaluate(async([a,b,top])=>{
  const px=async s=>{const i=new Image;i.src='data:image/png;base64,'+s;await i.decode();const c=document.createElement('canvas');c.width=i.width;c.height=i.height;const x=c.getContext('2d');x.drawImage(i,0,0);return x.getImageData(0,0,c.width,c.height)};
  const p=await px(a),q=await px(b),w=p.width,h=p.height,paper=p.data[((h-2)*w+w-2)*4],at=(m,x,y)=>{const d=Math.abs(paper-m.data[(y*w+x)*4]);return d>6?d:0};let P=0,Q=0;const off={};
  top=Math.max(1,top);for(let y=top;y<h-1;y++)for(let x=1;x<w-1;x++){P+=at(p,x,y);Q+=at(q,x,y)}
  for(const [dx,dy] of [[0,0],[1,0],[-1,0],[0,1],[0,-1]]){let t=0;for(let y=top;y<h-1;y++)for(let x=1;x<w-1;x++)t+=Math.abs(at(p,x,y)-at(q,x+dx,y+dy));off[dx+','+dy]=t/P}
  return {off,ink:Q/P}
 },[before.toString('base64'),(await page.screenshot({clip})).toString('base64'),top]);
 const {'0,0':here,...moved}=off;if(process.env.SHOW)console.log(JSON.stringify(off),ink);
 assert(here<Math.min(...Object.values(moved))*.55,'same place: '+JSON.stringify(off));
 assert(Math.abs(ink-1)<.05,'same size and weight: '+ink.toFixed(3))
}

const cases={
 async 'one line'(open){
  const {page,entry}=await open();await entry.fill(SHORT);await page.waitForTimeout(300);await watch(page);await entry.press('Enter');await rest(page);
  await page.waitForTimeout(400);const all=await seen(page),sent=all.slice(all.findIndex(f=>!f.value));
  clean(sent,'one line');assert(sent[0].words,'the words are there from the very first frame, so nothing blinks');
  assert.equal(all.find(f=>f.words).text.length,SHORT.replace(/\s/g,'').length,'every letter is carried');
  assert.equal(sent.at(-1).hint,1,'and the hint comes back');assert(!sent.at(-1).layer);
 },
 async 'the words start exactly where they were typed'(open){
  const {page,entry}=await open();await entry.fill(LONG);await page.waitForTimeout(300);
  await same(page,entry,26,async()=>{   // 막 생기는 방울이 비치는 첫 줄은 뺀다
   // 글자와 입력칸을 같은 첫 장면에 둔다. 입력칸이 나중에 play()를 받아도 테두리가 글 사이로 올라오지 않게 한다.
   await page.evaluate(()=>{
    const animate=Element.prototype.animate;
    Element.prototype.animate=function(...args){
     const motion=animate.apply(this,args);
     motion.pause();motion.currentTime=0;motion.playbackRate=0;
     return motion
    };
   });
   await entry.press('Enter');await page.waitForTimeout(250)
  })
 },
 async 'on a phone the letters in the water are drawn like the ones typed'(open){
  for(const dark of [false,true]){
   const {page,entry}=await open({phone:true,dark});await entry.fill(SHORT);await page.waitForTimeout(300);
   await same(page,entry,0,async()=>{
    await page.evaluate(()=>{const e=document.querySelector('.composer textarea');const go=()=>{if(e.value)return requestAnimationFrame(go);window.requestAnimationFrame=()=>0};go()});   // 글이 물로 옮겨 간 첫 장면에서 멈춘다
    await entry.press('Enter');await page.waitForTimeout(250);assert.equal(await entry.inputValue(),'')
   },dark)
  }
 },
 async 'several lines: the box waits for the words, then shrinks once'(open){
  const {page,entry}=await open();await entry.fill(LONG);await page.waitForTimeout(300);await watch(page);await page.waitForTimeout(60);await entry.press('Enter');await rest(page);
  await page.waitForTimeout(400);const all=await seen(page),sent=all.slice(all.findIndex(f=>!f.value));clean(sent,'several lines');
  const top=all[0].top;assert(Math.abs(sent[0].top-top)<1.5,'the edge does not jump: '+[top,sent[0].top]);
  for(let i=1;i<sent.length;i++)assert(sent[i].top>=sent[i-1].top-1,'the box never grows back');
  assert(sent.at(-1).top>top+40,'and it ends small');
 },
 async 'typing on while the words leave'(open){
  const {page,entry}=await open();await entry.fill(SHORT);await page.waitForTimeout(300);await watch(page);await entry.press('Enter');await entry.fill('이어서 쓰는 글');
  await rest(page);assert.equal(await entry.inputValue(),'이어서 쓰는 글');clean(await seen(page),'typing');
 },
 async 'two in a row'(open){
  const {page,entry,sent}=await open();await watch(page);for(const t of ['첫 번째 부탁','두 번째 부탁']){await entry.fill(t);await page.waitForTimeout(120);await entry.press('Enter');await page.waitForTimeout(260)}
  await page.waitForFunction(()=>{const r=window.drawn;return !r.querySelector('#spill')});clean(await seen(page),'two in a row');
  assert.equal(await page.locator('#spill').count(),0);await page.waitForTimeout(300);assert((await seen(page)).at(-1).hint===1);
 },
 async 'not sent: the words come back once'(open){
  const {page,entry}=await open({broken:true});await entry.fill(SHORT);await page.waitForTimeout(300);await watch(page);await entry.press('Enter');
  await page.waitForFunction(t=>{const r=window.drawn;return r.querySelector('#entry').value===t&&!r.querySelector('#spill')},SHORT);clean(await seen(page),'not sent');
 },
 async 'only a file: a drop rises and no words are made up'(open){
  const {page,entry,sent}=await open();await page.locator('#studio #upload').setInputFiles({name:'준비물.txt',mimeType:'text/plain',buffer:Buffer.from('내용')});await page.waitForTimeout(500);
  await watch(page);await entry.press('Enter');await page.waitForTimeout(1800);if(process.env.SHOW)await page.screenshot({path:process.env.SHOW});
  const all=await seen(page);assert.equal(sent.length,1,'it was sent');assert(!all.some(f=>f.layer));assert(all.every(f=>f.hint===1),'the hint has nothing to make way for');
 },
 async 'less motion: nothing flies'(open){
  const {page,entry}=await open({still:true});await entry.fill(SHORT);await page.waitForTimeout(300);await watch(page);await entry.press('Enter');await page.waitForTimeout(600);
  const all=await seen(page);assert(!all.some(f=>f.layer));assert.equal(all.at(-1).hint,1);
 }
};

(async()=>{
 const only=process.argv.slice(2).join(' ');let bad=0;
 await Promise.all([0,1].map(async lane=>{   // 두 줄로 나눠 돈다
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--enable-unsafe-swiftshader']});
  for(const [name,test] of Object.entries(cases).filter(([n],i)=>n.includes(only)&&i%2===lane)){
   const contexts=[],errors=[];
   const open=async(o={})=>{
    const context=await browser.newContext({viewport:o.phone?{width:390,height:844}:{width:1280,height:800},colorScheme:o.dark?'dark':'light',serviceWorkers:'block',locale:'ko-KR',reducedMotion:o.still?'reduce':'no-preference'}),page=await context.newPage(),sent=[];
    contexts.push(context);page.setDefaultTimeout(20000);page.on('pageerror',e=>errors.push(e.stack||String(e)));
    const state={asks:[],jobs:[],done:[],worker:'idle',msgs:[],talk:[],mine:[],today:[],agents:[],inbox:{count:0,pending:[]},engines:[{name:'claude',label:'Claude',ok:true}],firstrun:{show:false,todo:[{id:'send',done:true}]}};
    await page.addInitScript(require('./stream_fixture.cjs'),state);
    await page.route('**/*',r=>{
     const q=r.request(),u=new URL(q.url()),k=u.pathname;if(u.origin!==origin)return r.abort();
     if(k==='/')return r.fulfill({contentType:'text/html',body:fs.readFileSync(web+'/index.html','utf8')});
     if(k==='/i18n.js'||k==='/fonts/pretendard-variable.woff2')return r.fulfill({path:web+k});
     if(k==='/capture'){sent.push(q.postDataJSON().text);if(o.broken)return r.fulfill({status:500,json:{error:'x'}})}
     if(k==='/upload')return r.fulfill({json:{path:'/files/a.txt',id:'a',name:'준비물.txt'}});
     if(k==='/desktop')return r.fulfill({json:{version:1,workfolders:1,permission:{level:'basic',level_threads:{}},items:[],assignmentLimit:12,projects:[]}});
     return r.fulfill({json:k==='/state'?state:{ok:true}})
    });
    await page.goto(origin+'/');
    if(o.phone){const entry=page.locator('.composer textarea').first();await entry.waitFor();await page.waitForTimeout(2500);return {page,sent,entry}}
    await page.locator('#studio #home-drop').waitFor();await page.locator('#home.wet').waitFor();await page.waitForTimeout(1500);   // 물이 나와 자리 잡은 뒤
    const entry=page.locator('#studio #entry');await entry.evaluate(e=>window.drawn=e.getRootNode());return {page,sent,entry}
   };
   try{await test(open);assert.deepEqual(errors,[]);console.log('ok  ',name)}catch(e){bad++;console.log('FAIL',name,'\n',e.stack||e,errors.join('\n'))}
   for(const c of contexts)await c.close()
  }
  await browser.close()
 }));
 process.exitCode=bad?1:0
})();
