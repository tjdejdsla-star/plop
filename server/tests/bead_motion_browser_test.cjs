// 실제 화면과 물방울 물리를 함께 검사한다. 모든 요청은 이 탭 안에서만 처리한다.
const fs = require('node:fs'), assert = require('node:assert/strict');
const { chromium } = require(process.env.PW || 'playwright-core');
const root = __dirname + '/../web';
const html = fs.readFileSync(root + '/index.html', 'utf8')
  .replace('window.__plop={', `window.firstRows = state => {
    syncFlowRows(flowJobs(state), {quiet:true});
    return D.jobs.map(j=>[j.ly,j._ball.y])
  }; window.__plop={`)
  .replace('window.__plop={', `window.probe = () => {
    const rect = view.getBoundingClientRect(), first = D.jobs[0]?._lab?.querySelector('.t')?.getBoundingClientRect();
    return {
      gap: first && first.top - rect.top - main.y - main.r * (1 + life.rr),
      hero: {x:rect.left+main.x,y:rect.top+main.y,r:main.r*(1+life.rr)},
      paused: [...D.pausedJobs||[]], held: allJobs.filter(j=>j.held).map(j=>j.id),
      rows: D.jobs.map(j => {
        const b = j._ball, p = b?.bead;
        return b && p && [b.x-b.bx, b.y+p.y, b.r, Math.hypot(b.sx,b.sy), Math.hypot(p.u,p.v), p.mode]
      })
    }
  }; window.__plop={`)
  .replace('function openSea(){', `function openSea(){
    window.seaRows=()=>[...rows.values()].map(r=>[r.id,r.b?.lift,r.b?.r,
      r.b?.y*unit+box.getBoundingClientRect().top,r.b?.r*unit]);`)
  .replace('if(paint(water,{unit',`if(((w,o)=>{
    const m=w.drops()[0];window.drawn={y:m.y*unit+box.getBoundingClientRect().top,r:m.r*unit};
    const r=paint(w,o);window.painted?.();return r
  })(water,{unit`);
const jobs = Array.from({length: 7}, (_, i) => ({
  id: 101+i, topic:'묶음 '+i, title:'가정통신문 안내문 문구와 긴 제목을 함께 점검할 일 '+(i+1), step:2, status:'running'
}));
const state = {jobs: jobs.slice(0,4), worker:'busy', asks:[], done:[], msgs:[], talk:[], mine:[], agents:[], today:[], paused_jobs:[101]};
const items = jobs.slice(0,6).map((j,i)=>({id:i+1,job:j.id,project:'자료',phase:'run',title:j.title,sub:i?'진행 중':'잠시 멈췄어요'}));
const desktop = {version:1,assignmentLimit:12,workfolders:1,permission:{level:'super'},projects:[{name:'자료'}],items};
const answers = {'/state':state,'/desktop':desktop,'/threads':{threads:items},'/projects/cards':{projects:[]},'/inbox':{me:[],new:[],count:0}};
const errors = [], failures = [];
function check(ok, why){ if(!ok) failures.push(why) }
async function open(browser,width,height=844,snapshot=state,board=desktop){
  const page = await browser.newPage({viewport:{width,height}, serviceWorkers:'block'});
  page.setDefaultTimeout(7000);
  page.on('pageerror',e=>errors.push(e.stack?.slice(0,300)));
  await page.addInitScript(require('./stream_fixture.cjs'),snapshot);
  await page.route('**/*',r=>{
    const u = new URL(r.request().url()), k = u.pathname;
    if(u.origin!=='http://plop.test') return r.abort();
    if(k==='/')return r.fulfill({contentType:'text/html',body:html});
    if(/^\/(fonts\/|[\w-]+\.(css|js)$)/.test(k)&&fs.existsSync(root+k)) return r.fulfill({path:root+k});
    return r.fulfill({json:k==='/state'?snapshot:k==='/desktop'?board:answers[k]||{}});
  });
  await page.goto('http://plop.test/');
  return page;
}
async function sample(page,ms){
  return page.evaluate(ms=>new Promise(resolve=>{
    const samples=[],start=performance.now();
    function frame(){samples.push(probe());if(performance.now()-start<ms)requestAnimationFrame(frame);else resolve(samples)}
    requestAnimationFrame(frame)
  }),ms);
}
async function phone(browser,width){
  const page=await open(browser,width);
  await page.waitForFunction(()=>window.probe?.().rows[0]?.[2]>5);
  for(const count of (width===375?[3,4,7]:[4,7])){
    await page.evaluate(s=>__plop.apply(s),{...state,jobs:jobs.slice(0,count),paused_jobs:[]});
    await page.waitForTimeout(1800);
    const frames=await sample(page,1400), rows=frames.flatMap(s=>s.rows);
    check(frames.every(f=>f.rows.length===count&&f.rows.every(Boolean)),width+' 표시된 줄 수 '+count);
    const dx=Math.max(...rows.map(r=>Math.abs(r[0]))), stretch=Math.max(...rows.map(r=>r[3]+r[4]));
    console.log(width,count,'가로 이동',dx,'늘어남',stretch);
    check(dx<.05&&stretch<.001,width+' 첫 줄 끌림 '+count);
    check(rows.every(r=>r[2]>1.2),width+' 목록 누락');
  }
  await page.evaluate(s=>__plop.apply(s),state);
  await page.waitForTimeout(1600);
  await page.locator('#ta').focus();
  for(const overlay of [true,false]){
    if(!overlay)await page.setViewportSize({width,height:844-310});
    const track=sample(page,1900);
    if(overlay)await page.evaluate(()=>{
      Object.defineProperty(visualViewport,'height',{value:innerHeight-310,configurable:true});
      visualViewport.dispatchEvent(new Event('resize'))
    });
    await page.keyboard.insertText('안내 자료를 함께 확인해 주세요.');
    const frames=await track, gap=Math.min(...frames.map(f=>f.gap)), row=frames.at(-1).rows[0];
    console.log(width,overlay?'덮는 키보드':'줄어드는 화면','제목 여백',gap,'박자',row?.[5]);
    check(gap>=0,width+' 제목 겹침 '+overlay);
    check(row?.[5]==='queued',width+' 개별 정지');
    const ys=frames.slice(-15).map(f=>f.rows[0][1]);
    check(Math.max(...ys)-Math.min(...ys)>.001,width+' 입력 중 멈춤');
    if(overlay){
      await page.evaluate(()=>{delete visualViewport.height;visualViewport.dispatchEvent(new Event('resize'))});
      await page.waitForTimeout(1200);
    }
  }
  const many=Array.from({length:12},(_,i)=>({...jobs[0],id:101+i,topic:'자료 '+i}));
  await page.evaluate(s=>__plop.apply(s),{...state,jobs:many});
  await page.waitForTimeout(1300);
  const more=page.getByRole('button',{name:/개 더 보기/});
  const box=await more.boundingBox({timeout:2500});
  console.log(width,'더보기 위치',box);
  await more.click({timeout:2500});
  await page.locator('#sheet.on .wq-j').first().waitFor();
  const head=page.locator('#sheet.on .wq-g i').first();
  const ys=await head.evaluate(async el=>{
    const samples=[];
    for(let i=0;i<16;i++){await new Promise(requestAnimationFrame);samples.push(el.getBoundingClientRect().y)}
    return samples
  });
  check(Math.max(...ys)-Math.min(...ys)>.001,width+' 펼친 목록 움직임');
  await page.close()
}
async function firstLayout(browser){
  const width=390, page=await open(browser,width,844,{...state,asks:[{id:22,title:'사진 처리',kind:'시작 전',what:'사진 확인'}]});
  await page.waitForFunction(()=>window.probe?.().rows[0]?.[2]>5);
  await page.locator('#wd .home-turn').waitFor();
  await page.waitForTimeout(350);
  const initial=await page.evaluate(s=>firstRows(s),{...state,jobs:jobs.map(j=>({...j,id:j.id+500})),paused_jobs:[]});
  check(initial.length===7&&initial.slice(1).every(([title,drop],i)=>
    title-initial[i][0]>=44&&drop-initial[i][1]>=44),width+' 여러 줄을 처음 표시할 때 겹침 '+JSON.stringify(initial));
  const gap=await page.locator('#wd .home-turn').evaluate(async turn=>{
    let min=Infinity;
    const t=performance.now();
    do{
      await new Promise(requestAnimationFrame);
      const top=document.querySelector('.lab .t').getBoundingClientRect().top;
      min=Math.min(min,top-turn.getBoundingClientRect().bottom);
    }while(performance.now()-t<360);
    return min
  });
  check(gap>=0,'내 차례와 첫 제목 겹침 '+gap);
  await page.close()
}
async function keyboardRoom(browser,width,height,cover){
  const page=await open(browser,width,height);
  const many=Array.from({length:11},(_,i)=>({...jobs[0],id:101+i,topic:'자료 '+i}));
  await page.waitForFunction(()=>window.probe?.().rows[0]?.[2]>5);
  await page.evaluate(s=>__plop.apply(s),{...state,jobs:many,paused_jobs:[]});
  await page.waitForTimeout(1500);
  await page.locator('#ta').fill('안내문 문구와 연주 순서 확인');
  const frames=await page.evaluate(async cover=>{
    const hint=document.querySelector('#hint'), composer=document.querySelector('.composer');
    Object.defineProperty(visualViewport,'height',{value:innerHeight-cover,configurable:true});
    visualViewport.dispatchEvent(new Event('resize'));
    const a=[],t=performance.now();
    while(performance.now()-t<1900){
      await new Promise(requestAnimationFrame);
      if(!document.documentElement.classList.contains('wd-typing'))continue;
      const box=hint.getBoundingClientRect(), top=composer.getBoundingClientRect().top;
      const {rows,hero:drop}=probe();
      const clear=rows.every(b=>b&&b[1]+b[2]<top);
      const beside=drop.x+drop.r<=box.left||drop.y+drop.r<=box.top||drop.y-drop.r>=box.bottom;
      a.push({clear,beside,rows:rows.length,top,more:box.bottom,shown:box.height>0})
    }
    return a
  },cover);
  const last=frames.at(-1);
  console.log(width,'입력 중',last);
  check(frames.length>2&&frames.every(f=>f.clear),width+' 키보드가 올라오는 중 입력창 겹침');
  check(frames.every(f=>f.beside&&f.shown&&f.more<=f.top&&f.more<=height-cover),width+' 더보기 가림');
  if(width===768)check(last?.rows===8,'태블릿에 들어가는 줄 수');
  await page.getByRole('button',{name:/개 더 보기/}).click();
  await page.locator('#sheet.on .wq-j').first().waitFor();
  await page.close()
}
const lines=n=>Array.from({length:n},(_,i)=>'안내문 '+(i+1)).join('\n');
// 가로로 눕힌 폰: 여러 줄을 써도 '더보기'가 대화 단추 밑으로 들어가지 않는다.
async function lowPhone(browser,width,height,cover){
  const many=Array.from({length:12},(_,i)=>({...jobs[0],id:101+i,topic:'자료 '+i}));
  const page=await open(browser,width,height,{...state,jobs:many,paused_jobs:[]});
  await page.waitForFunction(()=>window.probe?.().rows[0]?.[2]>5);
  await page.locator('#ta').focus();
  await page.evaluate(c=>{
    Object.defineProperty(visualViewport,'height',{value:innerHeight-c,configurable:true});
    visualViewport.dispatchEvent(new Event('resize'))
  },cover);
  for(const n of [2,5,9]){
    await page.locator('#ta').fill(lines(n));
    await page.waitForTimeout(1000);
    const free=await page.locator('#hint').evaluate(el=>{
      const r=el.getBoundingClientRect();let ok=0,all=0;
      for(let x=1;x<r.width;x+=3)for(let y=1;y<r.height;y+=3){
        all++;if(el.contains(document.elementFromPoint(r.left+x,r.top+y)))ok++
      }
      return ok/all
    });
    check(free>.9,`${width}x${height} ${n}줄 더보기 눌림 ${free}`)
  }
  await page.close()
}
// 낮은 창: 몇 줄을 쓰든 큰 방울과 마지막 줄 방울이 온전히 보인다.
async function lowWide(browser,width,height){
  const page=await open(browser,width,height), rows=page.locator('#home-flow .bead');
  await rows.first().waitFor();
  await page.waitForTimeout(1300);
  for(const n of [1,5,9]){
    await page.locator('#entry').fill(lines(n));
    await page.waitForTimeout(900);
    const pane=await page.locator('#home-main').boundingBox(), dock=await page.locator('#chat #dock').boundingBox();
    const floor=Math.min(dock.y,pane.y+pane.height)+.5, name=`${width}x${height} ${n}줄 `;
    for(const [what,el] of [['큰 방울',page.locator('#home-drop')],['마지막 줄',rows.last()]]){
      const b=await el.boundingBox();
      check(b.y>=pane.y-.5&&b.y+b.height<=floor,name+what+' 가림 '+JSON.stringify([b,floor]))
    }
    const ys=await rows.evaluateAll(els=>els.map(e=>e.getBoundingClientRect().y));
    check(ys.length===6&&ys.slice(1).every((y,i)=>y-ys[i]>=32),name+'방울끼리 겹침')
  }
  await page.close()
}
// 큰 폰을 눕히거나 태블릿에서 자판을 올린 넓은 화면: 쓰는 내내 물방울과 그림자가 입력칸에 닿지 않는다.
async function coveredWide(browser,width,height,cover,count){
  const page=await open(browser,width,height,state,{...desktop,items:items.slice(0,count)}), entry=page.locator('#entry');
  await page.locator('#home.wet').waitFor({state:'attached'});
  await page.waitForTimeout(1200);
  await entry.focus();
  await page.evaluate(c=>{
    Object.defineProperty(visualViewport,'height',{value:innerHeight-c,configurable:true});
    visualViewport.dispatchEvent(new Event('resize'))
  },cover);
  await page.waitForTimeout(900);
  for(const n of [1,2,5,9]){
    const name=`${width}x${height} 자판 ${cover} 일 ${count} 글 ${n}줄 `;
    await entry.evaluate(el=>{
      const root=el.getRootNode(),box=s=>root.querySelector(s).getBoundingClientRect(),near=window.near={hit:-99,cut:-99,typed:0,on:true};
      el.addEventListener('input',()=>near.typed++);
      // 그 장면의 배치가 끝난 뒤에 잰다. 그 사이 글이 또 바뀌었으면 다음 장면에서 잰다
      const look=()=>{const was=near.typed;setTimeout(()=>{
        if(!near.on)return;
        if(was===near.typed&&drawn.r>1){near.hit=Math.max(near.hit,drawn.y+drawn.r-box('#composer').top);near.cut=Math.max(near.cut,box('#chat').top-drawn.y+drawn.r)}
        requestAnimationFrame(look)
      })};
      requestAnimationFrame(()=>requestAnimationFrame(look))
    });
    await entry.fill(lines(n));
    await page.waitForTimeout(900);
    const seen=await entry.evaluate(async (el,floor)=>{
      const root=el.getRootNode(),sea=root.querySelector('#sea'),c=root.querySelector('#composer').getBoundingClientRect(),o=sea.getBoundingClientRect();
      near.on=false;
      const send=root.querySelector('#composer .send').getBoundingClientRect(),copy=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
      copy.canvas.width=sea.width;copy.canvas.height=sea.height;
      await new Promise(done=>{window.painted=()=>{window.painted=null;copy.drawImage(sea,0,0);done()}});   // 그리자마자 베껴야 그림이 남아 있다
      const k=sea.width/o.width,y=Math.round((c.top-o.top)*k),most=(t,b)=>{let m=0;if(b>t){const d=copy.getImageData(0,t,sea.width,b-t).data;for(let j=3;j<d.length;j+=4)m=Math.max(m,d[j])}return m};
      return{drop:most(0,y),hit:near.hit,cut:near.cut,spill:most(y+1,Math.min(sea.height,Math.round((c.bottom-o.top)*k))),send:floor-send.bottom,line:el.clientHeight}
    },height-cover);
    check(seen.drop>40&&seen.hit<=0&&seen.cut<=0&&seen.spill<=2,name+'입력칸·판 밖으로 넘침 '+JSON.stringify(seen));
    check(seen.send>=0&&seen.line>=24,name+'입력창 잘림 '+JSON.stringify(seen))
  }
  await page.close()
}
async function wide(browser){
  const page=await open(browser,1280,768), rows=page.locator('#home-flow .bead'), entry=page.locator('#entry');
  await rows.first().waitFor();
  await page.waitForTimeout(1300);
  const phase=await rows.first().getAttribute('data-st');
  console.log('넓은 화면',phase,await page.evaluate(()=>[probe().held,probe().paused,window.seaRows?.().length]));
  check(phase==='paused','넓은 화면 개별 정지');
  for (const paused of [false,true]){
    await page.evaluate(s=>__plop.apply(s),{...state,paused_jobs:paused?[101]:[]});
    await page.waitForTimeout(240);
    check(await rows.first().getAttribute('data-st')===(paused?'paused':'run'),'정지와 재개 '+paused)
  }
  await entry.fill(Array.from({length:9},(_,i)=>'안내문 '+(i+1)).join('\n'));
  await page.waitForTimeout(500);
  const lifts=await page.evaluate(async()=>{
    const ys=Array.from({length:6},()=>[]);
    for(let n=0;n<16;n++){
      await new Promise(requestAnimationFrame);
      for(const [id,y,r] of seaRows())if(r>1)ys[id-1].push(y)
    }
    return ys.map(a=>Math.max(...a)-Math.min(...a))
  });
  check(lifts.every(v=>v>.001),'넓은 화면 입력 중 줄 누락 또는 정지');
  const pane=await page.locator('#home-main').boundingBox(), hero=await page.locator('#home-drop').boundingBox();
  const bottom=await rows.last().boundingBox(), dock=await page.locator('#chat #dock').boundingBox();
  check(hero.y>=pane.y&&bottom.y+bottom.height<=Math.min(dock.y,pane.y+pane.height),'여러 줄 입력 시 위아래 방울 가림');
  await entry.fill('');
  await page.setViewportSize({width:1440,height:900});
  await page.waitForTimeout(800);
  // 목록이 짧아질 때와 같은 여백 변화. 창과 목록 칸 자체의 높이는 그대로다.
  await page.locator('#home-flow').evaluate(el=>el.style.setProperty('--gap','56px'));
  await page.waitForTimeout(650);
  const aligned=await rows.evaluateAll(els=>seaRows().every(([id,,,y,r])=>{
    const box=els[id-1].getBoundingClientRect();
    return Math.abs(y-box.top-box.height/2)<5&&Math.abs(r-11)<.2
  }));
  check(aligned,'목록 여백이 바뀐 뒤 방울 위치와 크기');
  const lost=await page.locator('#sea').evaluate(el=>{
    const ext=el.getContext('webgl2')?.getExtension('WEBGL_lose_context');
    ext?.loseContext();return !!ext
  });
  check(lost,'그래픽 중단 시험 불가');
  await page.waitForTimeout(400);
  await page.route('**/desktop*',r=>r.abort());
  for(const width of [390,1280]){
    await page.setViewportSize({width,height:844});
    await page.waitForTimeout(1200)
  }
  const visible=await entry.isVisible(), count=await rows.count();
  console.log('그래픽 중단',lost,'복귀',visible,count,await page.evaluate(()=>document.documentElement.className));
  check(visible&&count===6&&await rows.last().isVisible(),'화면 복귀');
  if(visible){
    const y=()=>rows.evaluateAll(els=>els.map(el=>el.getBoundingClientRect().y));
    const a=await y();await page.waitForTimeout(600);const b=await y();
    check(a.every((v,i)=>Math.abs(b[i]-v)>.001),'복귀 후 움직임');
  }
  await page.close()
}
async function studio(browser){
  const page=await open(browser,1280,800);
  await page.locator('#studio [aria-label="작업실"]').click();
  const water=page.locator('.heart .water');
  await page.locator('.heart .water.painted').waitFor();
  await page.locator('#glass').evaluate(c=>c.getContext('webgl2').getExtension('WEBGL_lose_context').loseContext());
  await page.locator('.heart .water:not(.painted)').waitFor();
  const size=await water.evaluate(el=>{
    const s=getComputedStyle(el,'::before');
    return [parseFloat(s.width),parseFloat(s.height)]
  });
  check(size.every(x=>Math.abs(x*.54-2*62*.54)<1),'작업실 그래픽 중단 뒤 방울 크기');
  const y=async()=> (await water.boundingBox()).y;
  const a=await y();await page.waitForTimeout(600);
  check(Math.abs(await y()-a)>.001,'작업실 대체 방울 멈춤');
  await page.close()
}
(async()=>{
  const browser=await chromium.launch({executablePath:process.env.CHROME||'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',args:['--disable-background-networking']});
  try{
    await firstLayout(browser);
    await Promise.all([wide(browser),phone(browser,390),phone(browser,375)]);
    await Promise.all([keyboardRoom(browser,768,1024,340),keyboardRoom(browser,844,390,184),studio(browser)]);
    await Promise.all([[844,390,184],[740,360,170],[667,375,178],[667,375,230]].map(a=>lowPhone(browser,...a)));
    await Promise.all([[1280,600],[1024,600],[1280,640],[1100,520]].map(a=>lowWide(browser,...a)));
    await Promise.all([[932,430,200,1],[932,430,220,6],[956,440,215,1],[1180,820,410,6]].map(a=>coveredWide(browser,...a)));
    assert.deepEqual([...new Set([...errors,...failures])],[])
  }finally{await browser.close()}
})().catch(e=>{console.error(e,errors.slice(0,2));process.exitCode=1});
