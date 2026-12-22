/* 홈: 어디서 할지 고르지 않고 맡기는 곳. 큰 물방울이 일을 나눠 보내고, 오른쪽에는 내가 볼 것만 모인다.
   프로젝트와 스레드를 고르지 않은 plop 대화가 곧 홈이라, 보내는 길과 초안은 작업실과 같은 것을 쓴다. */
const isHome=()=>!X.project&&!X.thread&&!X.tool;
const FRESH=new Set();
let homeSide='todo',sayTimer=0,sayTurn=0,saying=false;
function goHome(focus=true){
 visit('');
 if(focus)q('#entry').focus({preventScroll:true})
}
function goWork(){
 const last=X.last||read('route',{})||{};let t=item(last.id);
 const p=t?.project||(projectExists(last.p)?last.p:names()[0]||'');
 if(!t&&!p)t=historyRows()[0];   // 프로젝트가 없으면 가장 최근 스레드
 visit(p,t?.id||0)
}
/* 스레드 밖에서 온 내 차례: 확인 카드와 답을 기다리는 글. 왼쪽 메뉴의 수(turnCount)에 드는 것은 여기에 모두 보인다 */
function others(){
 const rows=[...looseAsks().map(a=>({k:'ask',id:a.id,t:a.title||'확인',s:a.say&&a.say!==a.title?a.say:a.job?.title||''})),...inboxMessages().map(({m})=>({k:'msg',id:m.id,t:inboxCopy(m).title,s:inboxFrom(m)}))];
 const left=(X.index.turnCount||0)-ids().filter(t=>t.phase==='me').length-rows.length;
 return left>0?[...rows,{k:'all',id:0,t:'다른 요청 '+left+'개',s:'',n:left}]:rows
}
function openOther(k,id){
 auxiliary('inbox',()=>{
  if(k==='ask'){push({t:'ask',id:String(id)});return}
  if(k==='msg')S.inboxUI.open.add(+id);else return;
  render(true);
  setTimeout(()=>SR.querySelector('.ib-toggle[data-id="'+(+id)+'"]')?.scrollIntoView({block:'nearest'}),60)
 },{title:'내 차례'})
}
/* 물어볼 것에 답하는 단추. 작업실의 작성칸 위와 홈의 오른쪽이 같은 것을 쓴다 */
function choicesFor(t){
 const n=t.need||{},acts=asList(n.acts),compact=acts.length&&acts.length<=3&&!n.clash&&!asList(n.show).length&&!n.where&&!n.note&&!acts.some(a=>a.phone||a.place==='more'||a.sub||a.open&&a.open!=='compose');
 return compact?acts.map((a,i)=>btn('decide',a.label,esc(a.label),'text '+(!i?'primary':'soft'),
  {key:decisionKey(t,a),i,id:t.id},X.decisions.has(t.id)?'disabled':'')).join(''):textBtn('decision-details','확인하기','primary',{id:t.id})
}
const askCard=t=>`<section class="ask"><div class="ask-from">${btn('thread',t.title+' 열기',agent(t.engine,true)+`<span class="truncate">${displayName(t)}</span>`,'text',{id:t.id})}<small>${esc(t.project)}</small></div><p>${esc(t.need?.text||t.sub||'확인 필요')}</p><div class="answers">${choicesFor(t)}</div></section>`;
function flowRows(){
 const rows=ids(),live=rows.filter(t=>FRESH.has(t.id)||t.phase==='run'||['wait','apply','later'].includes(t.phase));
 return (live.length?live:rows).sort((a,b)=>(FRESH.has(b.id)-FRESH.has(a.id))||(b.entry||0)-(a.entry||0)||a.id-b.id).slice(0,6)
}
const STEPS={send:['한 줄 맡겨 보기','pencil'],phone:['아이폰 연결하기','phone'],schedule:['예약 하나 만들기','loop']};
function firstSteps(){
 const list=asList(D.firstrun?.todo).filter(t=>STEPS[t.id]);if(!list.length||list.every(t=>t.done))return '';
 return `<h3>처음 해 볼 것</h3>`+list.map(t=>btn('first-step',STEPS[t.id][0],ic(STEPS[t.id][1])+`<b class="grow">${STEPS[t.id][0]}</b>`+(t.done?ic('check'):ic('fwd')),'got step'+(t.done?' did':''),{k:t.id},t.done||t.id!=='phone'&&noAI()?'disabled':'')).join('')+textBtn('steps-off','그만 보기')
}
function renderHome(){
 if(!isHome()||!X.index)return;
 const rows=flowRows(),work=rows.some(t=>t.phase==='run'),soon=sea.meet(rows)||new Set();
 setHtml('#home-flow',rows.map(t=>btn('thread',t.title+' 열기',
  `<i class="bead" data-drop="${t.id}" data-r="11" data-st="${t.phase}"></i><span class="what"><b class="truncate">${displayName(t)}</b><span class="truncate muted">${esc(t.sub||'')}</span></span>
  <span class="where truncate">${esc(t.project||'')}</span>${agent(t.engine)}${mark(t.phase)}`,'flow'+(soon.has(t.id)?' soon':''),{id:t.id,focus:'flow'+t.id})).join(''));
 q('#home').classList.toggle('busy',work);
 const me=ids().filter(t=>t.phase==='me'),fresh=ids().filter(t=>t.phase==='new'),more=others();
 setHtml('#side-tabs',[['todo','확인할 것',me.length+more.reduce((n,o)=>n+(o.n||1),0)+fresh.length],['talk','지난 대화',0]].map(([k,l,n])=>btn('home-side',l,l+(n?' <small>'+n+'</small>':''),'tab '+(homeSide===k?'chosen':''),{k},'aria-pressed="'+(homeSide===k)+'"')).join(''));
 const talk=homeSide==='talk';
 if(setHtml('#side-body',talk?`<div class="past">${generalBody()||empty('지난 대화가 없어요')}</div>`:
  (me.length||more.length?`<h3>내 차례</h3>`+me.map(askCard).join('')+more.map(o=>btn('other',o.t+' 열기',`<i class="hollow"></i><span class="grow"><b class="truncate">${esc(o.t)}</b>${o.s?`<span class="truncate muted">${esc(o.s)}</span>`:''}</span>${mark('me')}`,'got',{k:o.k,id:o.id})).join(''):'')+
  (fresh.length?`<h3>새 결과</h3>`+fresh.map(t=>btn('thread',t.title+' 결과 보기',`${agent(t.engine,true)}<span class="grow"><b class="truncate">${displayName(t)}</b><span class="truncate muted">${esc(t.sub||'')}</span></span><small>${age(t.updated)}</small>`,'got',{id:t.id})).join(''):'')||
  (firstSteps()||empty('다 확인했어요')))&&talk){
  for(const a of qa('#side-body .answer')){const v=a.textContent;try{mdInto(a,v)}catch{a.textContent=v}}
  q('#side-body').scrollTop=1e6
 }
 sea.sync()
}
function sayAtHome(text,ms=5200,how=''){   // later: 하던 몸짓(나누기)이 끝난 뒤에, tap: 물방울을 눌러 꺼낼 때
 const el=q('#home-say'),shown=!el.hidden,n=++sayTurn;clearTimeout(sayTimer);saying=!!text;
 if(!text){if(shown){sea.swallow();el.hidden=true}return}
 const show=()=>{if(n!==sayTurn)return;el.textContent=text;el.hidden=false;if(ms)sayTimer=setTimeout(()=>sayAtHome(''),ms)};
 if(shown)show();else sea.breathe(show,how)
}
/* 큰 물방울을 누르면 갈라지며 마지막 답을 내쉬고, 다시 누르면 삼킨다 */
function tapDrop(){
 if(saying){sayAtHome('');return}
 const last=asList(D.talk).filter(t=>t.role!=='me'&&t.text).at(-1);
 if(last)sayAtHome(last.text,0,'tap');else sea.poke()
}
/* 보낸 뒤: 새로 생긴 스레드마다 제 줄에 방울이 맺힌다 */
function splitAtHome(parts,seen){
 const fresh=asList(parts).map(p=>p.thread).filter(id=>id&&item(id));
 if(!isHome())return;
 if(fresh.length){const where=item(fresh[0]).project;sayAtHome(where+(fresh.length>1?'에서 '+fresh.length+'개로 나눠 시작했어요':'에서 시작했어요'),5200,'later')}
 else setTimeout(()=>{const last=asList(D.talk).filter(t=>t.role!=='me'&&t.text&&t.done!==false).at(-1);if(last&&last.id!==seen)sayAtHome(last.text,9000)},700)
}
/* 큰 물방울과 줄의 방울. 물은 liveWater 가 굴리고 waterGL 이 그린다. 여기서는 자리와 "무슨 일이 있었는지"만 알린다.
   안 보이거나 다른 화면이면 멈추고, 동작 줄이기면 가만한 물방울만 둔다 */
let sea={sync(){},poke(){},meet(){},hear(){},send(){},breathe(show){show()},swallow(){}};
const MOVING=['run','wait','apply','later'];
/* 지금 바탕: 답을 기다리면 일하는 중, 내 차례가 있으면 부르기, 하는 일이 있으면 꼬리물기 */
const waterMood=()=>X.pending.has(currentKey())?'work':ids().some(t=>t.phase==='me')||looseAsks().length?'ask':ids().some(t=>t.phase==='run')?'work':'idle';
function openSea(){
 const cv=q('#sea'),box=q('#chat'),drop=q('#home-drop'),say=q('#home-say'),water=liveWater(),rows=new Map(),phase=new Map(),hid=new Set();
 let DPR=Math.min(2,devicePixelRatio||1),W=0,H=0,unit=0,raf=0,rest=0,last=0,avg=16,heavy=0,known=false,away=-1e6,mood='idle',talk=0,grab=null,at=[0,-.2],spare=0,old=false;
 const paint=waterGL(cv,()=>{cancelAnimationFrame(raf);clearTimeout(rest);raf=-1;reveal();q('#home').classList.remove('wet')});if(!paint)return;
 const live=()=>known&&raf>=0&&!reduce.matches&&!doc.hidden&&isHome();
 const spot=el=>{const o=box.getBoundingClientRect(),z=o.width/box.offsetWidth||1,r=el.getBoundingClientRect();return{x:(r.left+r.width/2-o.left)/z/unit,y:(r.top+r.height/2-o.top)/z/unit,h:r.height/z/unit,w:r.width/z/unit}};
 /* 방울이 앉을 때까지 숨겨 둔 새 줄의 글을 보인다 */
 function reveal(id){
  for(const k of id?[id]:[...hid]){hid.delete(k);q('#home-flow [data-id="'+k+'"]')?.classList.remove('soon')}
 }
 function place(){
  const w=box.offsetWidth,h=box.offsetHeight,u=drop.offsetWidth*.42/62;if(!w||!u)return false;
  if(w!==W||h!==H||cv.width!==Math.round(w*DPR)){W=w;H=h;cv.width=Math.round(w*DPR);cv.height=Math.round(h*DPR)}
  const fresh=u!==unit;unit=u;const p=spot(drop);
  if(fresh){reveal();water.still(p.x,p.y,known?62:0);water.V.bead=11/u;water.V.top=-20;for(const r of rows.values())r.b=null}else water.carry(p.x,p.y);
  const d=spot(q('#dock'));Object.assign(water.V.box,{l:0,r:w/u,t:0,b:d.y-d.h/2});
  return true
 }
 water.seat(r=>{reveal(r.id);busy()});
 const busy=()=>{for(const [id,r] of rows)if(r.b)r.b.busy=phase.get(+id)==='run'?1+id%6:0};
 function sync(){
  if(raf<0||!X.on||!isHome()||!place())return;
  const back=!known||away>=0;
  if(back){   // 처음 열었거나 다른 화면에서 돌아왔다: 그 사이 일은 이미 끝난 것으로 본다
   phase.clear();rows.clear();const p=spot(drop);water.still(p.x,p.y,0);
   if(reduce.matches)water.still(p.x,p.y,62);else water.play('born',known&&performance.now()-away<30000?{only:0,tempo:4}:{})
  }
  if(old)phase.clear();old=!!(X.waiting||X.offline);   // 지난 목록을 먼저 보이다가 진짜 목록이 왔다: 그 사이 바뀐 것은 방금 일어난 일이 아니다
  const came=[],seen=new Set(),was=new Map(phase);
  for(const t of ids())phase.set(t.id,t.phase);
  const over=[...was].filter(([id,p])=>MOVING.includes(p)&&['new','done'].includes(phase.get(id))).map(([id])=>id);
  for(const el of qa('#home-flow [data-drop]')){
   const id=el.dataset.drop,p=spot(el);seen.add(id);let r=rows.get(id);
   if(r){water.moveRow(r,p.x,p.y);if(!hid.has(+id))water.plant(r)}
   else{rows.set(id,r={id:+id,x:p.x,y:p.y,b:null});if(hid.has(+id))came.push(r);else water.plant(r)}
  }
  let hug=false;
  for(const id of over.slice(0,3)){const r=rows.get(String(id));if(!r||!r.b||reduce.matches||doc.hidden)continue;hug=true;if(!seen.has(r.id+''))rows.delete(r.id+'');water.play('done',{done:seen.has(r.id+'')?r:{...r,gone:1},then:busy})}
  if(over.length&&!hug&&!doc.hidden)water.bow();
  for(const [id,r] of rows)if(!seen.has(id)){water.dropRow(r);rows.delete(id)}
  if([...phase].some(([id,p])=>p==='me'&&was.has(id)&&was.get(id)!=='me'))water.knock();
  if(came.length){water.play('split',{rows:came,then(){reveal();busy()}});clearTimeout(spare);spare=setTimeout(()=>reveal(),8000)}
  busy();if(back||reduce.matches)water.fix();
  known=true;away=-1;mood=waterMood();wake()
 }
 function frame(now){
  raf=0;if(!X.on||doc.hidden){last=0;reveal();return}
  if(!isHome()){away=performance.now();last=0;reveal();return}
  const still=reduce.matches,dt=last?Math.min(.05,(now-last)/1000||.016):.016,calm=water.quiet();
  if(last&&!calm){avg+=(dt*1000-avg)*.04;if(avg>24&&DPR>1.1&&++heavy>70){DPR=DPR>1.6?1.5:1;heavy=0;avg=16;place()}}   // 버거운 컴퓨터에서는 조금 거칠게
  last=now;
  if(still)water.fix();
  else{const wait=X.pending.has(currentKey()),shown=!say.hidden||talk>now;water.mood(wait?'work':shown?'idle':mood,!wait&&shown);water.advance(dt)}
  const night=node.dataset.theme==='dark';paint(water,{unit,dpr:DPR,dark:night,paper:night?29:255});
  if(still)last=0;else if(water.quiet())rest=setTimeout(wake,IDLE);else raf=requestAnimationFrame(frame)
 }
 const wake=()=>{if(raf<0)return;clearTimeout(rest);if(!raf)raf=requestAnimationFrame(frame)};
 /* 손: 누른 자리가 눌리고, 끌면 물이 따라온다. 지나간 자리에는 많아야 둘이 남는다 */
 const hand=e=>{const o=box.getBoundingClientRect(),z=o.width/box.offsetWidth||1;return[(e.clientX-o.left)/z/unit,(e.clientY-o.top)/z/unit]};
 drop.addEventListener('pointerdown',e=>{
  if(e.button)return;const [x,y]=hand(e),r=Math.max(water.M.r,20);grab={x,y,go:0};drop.setPointerCapture(e.pointerId);
  at=[clamp(-.9,(x-water.M.x)/r,.9),clamp(-.9,(y-water.M.y)/r,.9)];if(!reduce.matches){water.press(...at);wake()}
 });
 drop.addEventListener('pointermove',e=>{
  if(!grab)return;const [x,y]=hand(e);if(Math.hypot(x-grab.x,y-grab.y)*unit>5)grab.go=1;if(!grab.go||reduce.matches)return;
  const h=water.V.home,edge=50;water.drag(clamp(edge,h.x+x-grab.x,W/unit-edge)-h.x,clamp(edge,h.y+y-grab.y,spot(q('#dock')).y-spot(q('#dock')).h/2-edge*.6)-h.y);wake()
 });
 const free=()=>{if(!grab)return;const g=grab;grab=null;water.release();if(g.go){drop.dataset.moved='1';setTimeout(()=>delete drop.dataset.moved,60)}};
 drop.addEventListener('pointerup',free);drop.addEventListener('pointercancel',free);
 q('#home-main').addEventListener('scroll',sync,{passive:true});
 q('#home-main').addEventListener('click',e=>{if(live()&&!e.target.closest('button,a,input,textarea,#home-say')&&!String(doc.getSelection?.()||'')){water.toward(...hand(e));wake()}});
 new ResizeObserver(sync).observe(box);reduce.addEventListener('change',()=>{unit=0;sync()});
 q('#home').classList.add('wet');
 sea={sync,
  poke(){if(live()){water.tap(...at);at=[0,-.2];wake()}},
  /* 그리기 전에: 새로 생긴 줄은 큰 물방울이 나눠 줄 때까지 글을 숨긴다 */
  meet(list){if(live()&&away<0&&!old)for(const t of list)if(!phase.has(t.id))hid.add(t.id);return hid},
  hear(space){if(live()){water.hear(space);wake()}},
  send(){if(!live())return;const c=spot(q('#composer'));water.unhear();water.V.from={x:c.x-c.w/2+Math.min(90/unit,c.w/4),y:c.y-c.h/2+14};water.play('send');wake()},
  /* 말풍선: 몸에서 한 방울이 흘러나와 앉으면 글로 펴지고, 거둘 때는 도로 삼킨다 */
  breathe(show,how){
   const tap=how==='tap';
   if(!live()||(water.busy()?how!=='later':water.own().length||water.M.r<43)){if(tap)sea.poke();show();return}
   talk=performance.now()+4500;let done=0;const once=()=>{if(done)return;done=1;talk=0;show()};
   const out=()=>{const p=spot(q('#home-spot'));talk=performance.now()+1300;setTimeout(once,1300);water.speak(water.V.home.x,p.y+p.h/2+20/unit,15/unit,once,tap)};
   if(tap)out();else water.call(out);
   setTimeout(once,4500);wake()
  },
  swallow(){if(!live())return;const p=spot(say);water.take(p.x,p.y,13/unit);wake()}};
 sync()
}
