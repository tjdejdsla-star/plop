// node server/tests/bead_motion_test.cjs
const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const src=fs.readFileSync(__dirname+'/../web/bead-motion.js','utf8'),scope={};
vm.runInNewContext(src,scope);
const {rowBeadStep,waterRhythm}=scope;
// 한 줄을 36초 굴려, 자리 잡은 뒤의 자리와 늘어남을 모은다(가장 느린 박자 6.2초가 여러 번 든다)
function run(mode,row,{hz=60,on=()=>true}={}){
 const p={},out=[];
 for(let i=1;i<=36*hz;i++){const t=i/hz;rowBeadStep(p,1/hz,t,mode,row,on(t));if(t>5)out.push([t,p.y,p.u,p.v])}
 return out;
}
const span=(a,k)=>Math.max(...a.map(v=>v[k]))-Math.min(...a.map(v=>v[k]));
function wideWater(){
 const live=fs.readFileSync(__dirname+'/../web/desktop/live.js','utf8'),s={};
 vm.runInNewContext(live.slice(0,live.indexOf('function waterPill(')),s);
 return s.liveWater()
}
const tests={
 'planning and in-flight jobs keep their pulse when new work is paused'(){
  const page=fs.readFileSync(__dirname+'/../web/page.html','utf8'),s={paused:true,live:true,pickNorm:x=>x,nextNorm:x=>x};
  vm.runInNewContext(page.match(/function clamp\(v,a,b\).*\n/)[0]+page.slice(page.indexOf('function flowJobs('),page.indexOf('/* a job that came')),s);
  vm.runInNewContext(page.slice(page.indexOf('function isRunAt('),page.indexOf('function grpRows(')),s);
  const jobs=[{id:11,status:'planning'},{id:12,status:'running'}];
  const held=s.flowJobs({jobs,paused_jobs:['11']});
  assert(!s.isRunAt(held,held[0],0));assert(s.isRunAt(held,held[1],1));
  assert(s.isRunAt([],s.flowJobs({jobs})[0],0));
  for(const j of [{status:'planning'},{status:'running'},{plan:[{s:'c'}]},{now:'작성 중'}])assert(s.isRunAt([],j,0));
  for(const paused of [true,false]){
   s.paused=paused;
   for(const j of [{status:'queued',plan:[{s:'c'}]},{status:'queued',now:'이전 단계'},{status:'paused',now:'작성 중'},{status:'running',hold:{}},{status:'running',held:true}])assert(!s.isRunAt([],j,0))
  }
  for(const j of [{status:'queued'},{status:'failed',now:'작성 중'},{status:'running',waiting:true},{status:'planning',held:true},{status:'planning',wait_why:'대기'}])assert(!s.isRunAt([],j,0))
 },
 'short typing sessions do not stack a delayed listening pose'(){
  const w=wideWater();w.still(150,144,62);w.mood('idle',true);
  for(let i=0;i<36;i++){
   w.hear(false);
   for(let j=0;j<12;j++)w.advance(.01);
   w.unhear();w.bow();
   for(let j=0;j<20;j++)w.advance(.01)
  }
  for(let j=0;j<600;j++)w.advance(.01);
  assert.equal(w.sats.length,0);assert(Math.abs(w.M.y-144)<2);assert(Math.abs(w.M.r-62)<1)
 },
 'phone arrivals enter the bead column before reaching the first title'(){
  const page=fs.readFileSync(__dirname+'/../web/page.html','utf8'),s={};
  vm.runInNewContext(page.match(/function clamp\(v,a,b\).*\n/)[0]+page.match(/function ss\(u\).*\n/)[0]+
   page.slice(page.indexOf('function rowFlight('),page.indexOf('function stepBalls(')),s);
  for(const width of [320,375,390,520])for(const y of [290,350,630]){
   const b={tr:17},path={p0:[width/2,145],p3:[34,y]};
   for(let i=0;i<=120;i++){
    s.rowFlight(b,path,i/120,290);
    if(b.y+b.tr*1.4>=250)assert(b.x+b.tr*1.4<60);
    assert(b.x>b.tr*1.4)
   }
   assert.equal(b.x,34);assert.equal(b.y,y)
  }
 },
 'phone rows and the more button fit above the keyboard and multiline composer'(){
  const page=fs.readFileSync(__dirname+'/../web/page.html','utf8'),s={W:375,kbPx:290,talkOn:false,SEC_H:26};
  vm.runInNewContext(page.match(/function clamp\(v,a,b\).*\n/)[0]+
   page.slice(page.indexOf('function phoneWriting('),page.indexOf('function listMinTop('))+
   page.slice(page.indexOf('function maxRows('),page.indexOf('function gapOf(')),s);
  for(let top=120;top<=480;top++){
   s.composerNow=top;
   const n=s.maxRows(9);
   if(top>=160)assert(n>0);
   if(n)assert(s.writingTop()+26+(n-1)*44+30+s.writingMore()<=top)
  }
 },
 'a row scrolled out during splitting leaves no extra bead over the input'(){
  const w=wideWater(),rows=[{x:50,y:245},{x:50,y:290}];
  w.still(280,100,62);w.play('split',{rows,only:0});
  for(let i=0;i<600&&w.busy();i++){
   w.advance(1/60);
   if(i===45)w.dropRow(rows[1],true)
  }
  assert(!w.busy());assert.equal(w.sats.length,1);assert.equal(w.sats[0],rows[0].b)
 },
 'visible rows take priority over temporary drops'(){
  const w=wideWater();w.still(200,90,62);
  for(let i=0;i<17;i++)w.add(.01,50,50);
  const rows=Array.from({length:6},(_,i)=>({x:50,y:210+40*i}));
  rows.forEach(w.plant);w.fix();
  const drops=w.drops();assert.equal(drops.length,18);
  for(const row of rows)assert(drops.some(d=>d.b===row.b&&d.r>1))
 },
 'split drops pass existing titles on the left'(){
  for(const only of [0,1,2,3,4]){
   const w=wideWater();w.still(280,100,62);w.V.lane={x:50,top:205};
   const first={x:50,y:224};w.plant(first);w.fix();
   const rows=Array.from({length:only===0||only===4?5:3},(_,i)=>({x:50,y:260+i*36}));
   w.play('split',{rows,only});
   for(let i=0;i<720&&w.busy();i++){
    w.advance(1/60);
    for(const d of w.drops().slice(1)){
     if(d.y+1.4*d.r>=205)assert(d.x+1.4*d.r<67,'split '+only+' at '+i)
    }
   }
   assert(!w.busy());assert(rows.every(r=>w.sats.includes(r.b)))
  }
 },
 'every seated bead keeps moving'(){for(const m of ['rest','running','queued','question'])assert(span(run(m,0),1)>=2.9,m)},
 'movement stays inside the row'(){for(const m of ['rest','running','queued','question'])for(const [,y,u,v] of run(m,3)){assert(Math.abs(y)<4.2);assert(Math.hypot(u,v)<.22)}},
 'states move differently'(){
  const height=m=>span(run(m,0),1);
  assert(height('running')>height('queued')&&height('queued')>height('rest'));
  assert(height('question')>height('rest')+1)
 },
 'resting and working drops stay round between interactions'(){
  for(const m of ['rest','running','queued','question'])assert(run(m,0).every(([,,u,v])=>u===0&&v===0));
  const w=wideWater();w.still(150,144,62);w.mood('work',true);
  for(let i=0;i<3600;i++){
   w.advance(1/60);assert(!w.sats.length);assert(w.M.q.every(v=>Math.abs(v)<.001))
  }
  w.press(.6,.2);
  for(let i=0;i<18;i++)w.advance(1/60);
  assert(w.touchAt()[3]>0);w.release();
  for(let i=0;i<360;i++)w.advance(1/60);
  assert.equal(w.touchAt()[3],0);assert(w.M.q.every(v=>Math.abs(v)<.001))
 },
 'no frame jumps'(){for(const m of ['running','queued','question']){const a=run(m,1);for(let i=1;i<a.length;i++)assert(Math.abs(a[i][1]-a[i-1][1])<.3,m)}},
 'rows follow one after another'(){const at=r=>run('rest',r).filter(v=>v[0]>10-.1&&v[0]<15.5).reduce((a,b)=>b[1]>a[1]?b:a)[0];const gap=at(1)-at(0);assert(Math.abs(gap-.75/1.3)<.05,String(gap))},
 'sixty and one hundred twenty hertz agree'(){const a=run('running',2),b=run('running',2,{hz:120});assert(Math.abs(a.at(-1)[1]-b.at(-1)[1])<.08)},
 'a bead leaving its row settles smoothly'(){const a=run('running',0,{on:t=>t<6});assert(Math.abs(a.at(-1)[1])<.01);for(let i=1;i<a.length;i++)assert(Math.abs(a[i][1]-a[i-1][1])<.3)},
 'rest has no beat'(){assert.equal(waterRhythm('rest',1),0)},
 'sending a word and moving a row can run together'(){
  const page=fs.readFileSync(__dirname+'/../web/page.html','utf8');
  const b={},word={},s={balls:[b],D:{jobs:[{_ball:b,status:'running'}]},T:0,reduce:false,
    isRun:j=>j.status==='running',thr:{bead:word,go:0}};
  const block=(from,to)=>page.slice(page.indexOf(from),page.indexOf(to,page.indexOf(from)));
  vm.runInNewContext(block('function beadStep(dt)','function merge(')+src+block('function beadsStep(dt)','function lifeStep(dt)'),s);
  for(let i=0;i<100;i++){s.T+=1/60;s.beadStep(1/60);s.beadsStep(1/60)}
  assert.equal(b.bead.mode,'running');assert(Math.abs(b.bead.y)>.5);
  s.D.jobs[0].waiting=true;s.beadsStep(1/60);assert.equal(b.bead.mode,'question');
  s.reduce=true;s.beadsStep(1/60);assert.equal(b.bead,null)
 },
 'a row keeps its size when the composer grows just as it lands'(){
  for(const only of [0,1,2,4]){
   const w=wideWater(),row={x:50,y:270};
   w.still(280,100,62);w.V.bead=11;w.play('split',{rows:[row],only});
   for(let i=0;i<420&&!row.b;i++)w.advance(1/60);
   assert(row.b,'새 줄 도착 '+only);
   w.resize(20);
   for(let i=0;i<180;i++)w.advance(1/60);
   assert(Math.abs(row.b.r-11)<.1,'도착한 줄 반지름 '+row.b.r);
  }
 },
 'a growing composer resizes only the main drop'(){
  const w=wideWater(),row={x:50,y:270};w.still(150,90,62);w.plant(row);w.fix();
  const b=row.b;
  for(const r of [47,30,26,62]){
   w.resize(r);w.moveRow(row,50,150+r);
   for(let i=0;i<60;i++)w.advance(1/60);
   assert.equal(row.b,b);assert.equal(b.y,row.y);assert(Math.abs(b.r-w.V.bead)<.01);
   assert(Math.abs(w.M.r-r)<.05)
  }
 },
 'expanded group and item keep moving and respect a pause'(){
  const page=fs.readFileSync(__dirname+'/../web/page.html','utf8');
  const s={loadDropImages(){},flatDrops:[],dark:false,reduce:false,T:0,rowBeadStep};
  vm.runInNewContext(page.slice(page.indexOf('function restMotion('),page.indexOf('function restStatus(')),s);
  const samples=()=>({values:[],style:{setProperty(k,v){if(k==='--bead-y')this.out.push(parseFloat(v))},out:[]}});
  const head=samples(),el=samples(),row={head,el,mode:'running',motion:{}};
  head.parentNode={classList:{contains:()=>true}};
  const tick=s.restMotion([row],{});
  for(const mode of ['running','queued']){
   row.mode=mode;
   for(let i=0;i<1800;i++){s.T+=1/60;tick(1/60)}
   for(const e of [head,el]){
    const a=e.style.out.slice(120),d=Math.max(...a)-Math.min(...a);
    assert(mode==='running'?d>5:d>3&&d<4.5);e.style.out=[]
   }
  }
 },
 'wide rows move while the main drop rests'(){
  const water=wideWater(),row={x:150,y:280},p={},ys=[];
  water.still(150,90,62);water.plant(row);water.fix();
  for(let i=0;i<360;i++){
   rowBeadStep(p,1/60,i/60,'running',0,true);row.b.lift=p.y;
   assert(row.b.q.every(v=>Math.abs(v)<.001))
   water.advance(1/60);ys.push(row.b.y)
  }
  assert(Math.max(...ys)-Math.min(...ys)>3);
  assert(ys.every(y=>Math.abs(y-row.y)<4.2))
 },
};
for(const [name,f] of Object.entries(tests)){f();console.log('ok',name)}
