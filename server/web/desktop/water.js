/* 작업실 왼쪽 위의 작은 물방울. 홈의 큰 물방울과 같은 물이고, 자리만 작다. 안 보이면 멈춘다 */
const IDLE=24;
let wakeGlass=()=>{},pond={hear(){},send(){}};
function glass(){
 wakeGlass=()=>{if(X.on&&q('.water').offsetWidth)pourGlass()}   // 처음 보일 때 붓는다
}
function pourGlass(){
 wakeGlass=()=>{};
 const cv=q('#glass'),base=q('.water'),water=liveWater(),side=156,unit=.54,mid=side/unit/2,load=waterLoad();
 const motion={};let clock=0;
 let raf=-1,rest=0,last=0,mood='idle',moodAt=0,runs=new Set(),asks=0,open=false;
 function fallback(){
  paint=null;cv.hidden=true;base.classList.remove('painted');raf=Math.max(0,raf);wakeGlass()
 }
 let paint=waterGL(cv,fallback);
 if(paint?.soft)load.soft();const size=()=>{cv.width=cv.height=Math.round(side*load.d)};if(paint)size();
 function look(now){   // 하던 일이 끝나면 끄덕이고, 새로 물을 것이 생기면 바로 부른다
  if(now-moodAt<600)return;moodAt=now;if(X.index)mood=waterMood();
  const list=ids(),me=list.filter(t=>t.phase==='me').length;
  if(list.some(t=>runs.has(t.id)&&['new','done'].includes(t.phase)))water.bow();if(me>asks)water.knock();
  runs=new Set(list.filter(t=>flowPhase(t)==='run').map(t=>t.id));asks=me
 }
 function draw(now){
  raf=0;if(!X.on||doc.hidden||!base.offsetWidth){last=0;open=open&&doc.hidden;return}
  if(load.early(now,last)){raf=requestAnimationFrame(draw);return}
  if(!open||reduce.matches){open=true;water.still(mid,mid-6,62);water.V.box={l:8,r:2*mid-8,t:8,b:2*mid-20}}
  const night=node.dataset.theme==='dark',ms=now-last,dt=last?Math.min(load.slow?.1:.05,ms/1000||.016):.016;if(last&&(!water.quiet()||ms>70)&&load.tick(ms))size();last=now;
  if(!reduce.matches){
   look(now);clock+=dt;
   const state=X.pending.has(currentKey())?'think':mood;
   const mode=state==='ask'?'question':state==='work'||state==='think'?'running':ids().some(t=>MOVING.includes(t.phase))?'queued':'rest';
   water.mood(state,true);water.V.lift=rowBeadStep(motion,dt,clock,mode,0,true).y/unit;water.advance(dt,.1)
  }else water.V.lift=0
  if(paint){
   paint(water,{unit,dpr:load.d,dark:night,paper:night?16:247});base.classList.add('painted')
  }else base.style.translate=reduce.matches?'':`0 ${motion.y}px`;
  if(reduce.matches)last=0;else if(water.quiet())rest=setTimeout(wakeGlass,IDLE);else raf=requestAnimationFrame(draw)
 }
 wakeGlass=()=>{clearTimeout(rest);if(!raf)raf=requestAnimationFrame(draw)};
 const on=()=>open&&!reduce.matches;
 pond={hear(space){if(on()){water.hear(space);wakeGlass()}},send(){if(on()){water.unhear();water.bow();wakeGlass()}}};
 base.addEventListener('pointerdown',e=>{if(!on())return;const r=base.getBoundingClientRect();water.press(clamp(-.8,(e.clientX-r.left-r.width/2)/34,.8),clamp(-.8,(e.clientY-r.top-r.height/2)/34,.8));wakeGlass()});
 for(const k of ['pointerup','pointerleave','pointercancel'])base.addEventListener(k,()=>water.release());
 reduce.addEventListener('change',()=>{open=false;wakeGlass()});
 if(paint)paint.ready.then(()=>{if(paint){raf=0;wakeGlass()}});else fallback()
}
