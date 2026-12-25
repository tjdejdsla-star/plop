/* 홈: 어디서 할지 고르지 않고 맡기는 곳. 큰 물방울이 일을 나눠 보내고, 오른쪽에는 내가 볼 것만 모인다.
   프로젝트와 스레드를 고르지 않은 plop 대화가 곧 홈이라, 보내는 길과 초안은 작업실과 같은 것을 쓴다. */
const isHome=()=>!X.project&&!X.thread&&!X.tool;
const FRESH=new Map();   // 이번에 홈에서 맡긴 스레드와 보낸 때. 한 번에 나눈 것끼리는 때가 같다
let homeSide='todo',sayTimer=0,sayTurn=0,saying=false,sayId=0,sayText='';
const ANSWER_WAIT=6e5;   // 보낸 말의 답을 기다리는 가장 긴 시간
let seenAnswer=null,answerAfter=-1,answerUntil=0,answerTimer=0;
function goHome(focus=true){
 visit('');
 if(focus)q('#entry').focus({preventScroll:true})
}
function goWork(mode){
 const last=X.last||read('route',{})||{};let t=item(last.id);
 const p=t?.project||(projectExists(last.p)?last.p:names()[0]||'');
 if(!t&&!p)t=historyRows()[0];   // 프로젝트가 없으면 가장 최근 스레드
 const shut=X.folded.has(p);visit(p,t?.id||0,mode);
 if(shut){X.folded.add(p);write('folded',[...X.folded]);renderTree()}   // 새로 연 것이 아니라 돌아온 것이라, 접어 둔 그대로
}
/* 스레드 밖에서 온 내 차례: 확인 카드와 답을 기다리는 글. 왼쪽 메뉴의 수(turnCount)에 드는 것은 여기에 모두 보인다 */
function others(){
 const rows=[...looseAsks().map(a=>({k:'ask',id:a.id,t:a.title||'확인',s:a.say&&a.say!==a.title?a.say:a.job?.title||''})),...inboxMessages().map(({m})=>({k:'msg',id:m.id,t:inboxCopy(m).title,s:inboxFrom(m)}))];
 const left=(X.index.turnCount||0)-ids().filter(t=>t.phase==='me').length-rows.length;
 return left>0?[...rows,{k:'all',id:0,t:'다른 요청 '+left+'개',s:'',n:left}]:rows
}
/* 내가 답할 것의 수. 한 스레드가 여럿을 물으면 그 수만큼. 왼쪽 메뉴와 홈이 같은 수를 보인다 */
const turns=()=>ids().filter(t=>t.phase==='me').length+others().reduce((n,o)=>n+(o.n||1),0);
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
const doesFor=t=>askDoes(t.need).slice(0,3).map(s=>`<small class="does">${esc(s)}</small>`).join('');
const askCard=t=>`<section class="ask"><div class="ask-from">${btn('thread',t.title+' 열기',agent(t.engine,true)+`<span class="truncate">${displayName(t)}</span>`,'text',{id:t.id})}<small>${esc(t.project)}</small></div><p>${esc(t.need?.text||t.sub||'확인 필요')}</p>${doesFor(t)}<div class="answers">${choicesFor(t)}</div></section>`;
/* 하는 중이거나 기다리는 것만. 끝난 것으로 채우지 않는다. 방금 맡긴 것, 그다음은 새로 맡긴 것부터 */
function flowRows(){
 const sent=t=>FRESH.get(t.id)||0;
 return ids().filter(t=>FRESH.has(t.id)||MOVING.includes(t.phase)).sort((a,b)=>sent(b)-sent(a)||(sent(a)?a.id-b.id:(b.job||0)-(a.job||0)||b.id-a.id)).slice(0,6)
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
 setHtml('#side-tabs',[['todo','확인할 것',turns()+fresh.length],['talk','지난 대화',0]].map(([k,l,n])=>btn('home-side',l,l+(n?' <small>'+n+'</small>':''),'tab '+(homeSide===k?'chosen':''),{k},'aria-pressed="'+(homeSide===k)+'"')).join(''));
 const talk=homeSide==='talk';
 if(setHtml('#side-body',talk?`<div class="past">${generalBody()||empty('지난 대화가 없어요')}</div>`:
  (me.length||more.length?`<h3>내 차례</h3>`+me.map(askCard).join('')+more.map(o=>btn('other',o.t+' 열기',`<i class="hollow"></i><span class="grow"><b class="truncate">${esc(o.t)}</b>${o.s?`<span class="truncate muted">${esc(o.s)}</span>`:''}</span>${mark('me')}`,'got',{k:o.k,id:o.id})).join(''):'')+
  (fresh.length?`<h3>새 결과</h3>`+fresh.map(t=>btn('thread',t.title+' 결과 보기',`${agent(t.engine,true)}<span class="grow"><b class="truncate">${displayName(t)}</b><span class="truncate muted">${esc(t.sub||'')}</span></span><small>${age(t.updated)}</small>`,'got',{id:t.id})).join(''):'')||
  (firstSteps()||empty('다 확인했어요')))&&talk){
  dressAnswers(q('#side-body'));
  q('#side-body').scrollTop=1e6
 }
 makeRoom();noteAnswers();sea.sync()
}
/* 말풍선이 나와 있으면 아래의 일 목록이 그만큼 내려앉는다. slide: 다 내려앉는 때 */
let slide=0;
function makeRoom(){
 const say=q('#home-say'),flow=q('#home-flow'),need=say.hidden||!flow.childElementCount?0:say.offsetTop+say.offsetHeight-q('#home-spot').offsetHeight+12,to=need>parseFloat(getComputedStyle(flow).getPropertyValue('--gap'))?need+'px':'';
 if(flow.style.marginTop!==to){flow.style.marginTop=to;slide=performance.now()+500}
}
/* 말풍선. id 는 plop 의 답일 때 그 번호, tap 은 물방울을 눌러 꺼낼 때 */
function sayAtHome(text,ms=5200,id=0,tap=false,media=[]){
 const el=q('#home-say'),shown=!el.hidden,n=++sayTurn;clearTimeout(sayTimer);saying=!!text;sayId=id;
 if(!text){if(shown){sea.swallow();el.hidden=true}return}
 const show=()=>{
  if(n!==sayTurn)return false;
  fillSay(text,media);el.hidden=false;if(id)noteAnswers();if(ms)sayTimer=setTimeout(()=>sayAtHome(''),ms);
  return true
 };
 if(shown)show();else sea.breathe(show,tap)
}
function fillSay(text,media=[]){
 const el=q('#home-say'),now=text+JSON.stringify(media);if(now===sayText&&el.childNodes.length)return;
 sayText=now;try{mdInto(el,text)}catch{el.textContent=text}
 putMedia(el,media)
}
const mediaOf=a=>normMedia(a.media,a.extra);
/* 마지막 답과 어디까지 봤는지. 아직 안 본 답이 있을 때만 물방울이 말풍선을 내쉰다 */
const lastAnswer=()=>asList(D.talk).filter(t=>t.role!=='me'&&t.text&&+t.id>0).at(-1);
const complete=t=>t.done!==false||!!t.failed;
const seenUpTo=()=>read('answer',seenAnswer);
const saw=id=>{if(seenUpTo()!==id)write('answer',id);seenAnswer=id};
function noteAnswers(){
 const a=lastAnswer();if(!a||X.waiting)return;
 const id=+a.id,seen=seenUpTo(),done=complete(a),here=saying&&sayId===id&&!q('#home-say').hidden;
 if(seen===null)saw(done?id:id-1);   // 처음 여는 기기: 이미 있던 답은 모두 본 것으로
 else if(id<seen)saw(id);
 if(here)fillSay(a.text,mediaOf(a));
 if(done&&!doc.hidden&&(here||homeSide==='talk'&&q('#home-side').offsetWidth)&&id>seenUpTo())saw(id)
}
/* 보낸 말의 답이 다 오면 저절로 내쉬고, 쓰이는 중인 답을 보고 있으면 글을 이어 채운다 */
function followAnswer(){
 clearTimeout(answerTimer);if(!isHome()||Date.now()>answerUntil)answerAfter=-1;
 showDoing();
 const wait=answerAfter>=0,look=saying&&sayId>0;if(!wait&&!look)return;
 const a=lastAnswer();noteAnswers();
 if(wait&&a&&+a.id>answerAfter&&complete(a)&&!doc.hidden){answerAfter=-1;renderHome();sayAtHome(a.text,mediaOf(a).length?30000:clamp(9000,3000+a.text.length*70,30000),+a.id,false,mediaOf(a));return}
 if(wait||!a||!complete(a))answerTimer=setTimeout(followAnswer,300)
}
/* 큰 물방울을 누르면: 안 본 답이 있으면 말풍선만 나오고, 없으면 여러 갈래로 갈라졌다 모인다. 말풍선이 나와 있으면 삼키고, 오가는 중이면 출렁이기만 한다 */
function tapDrop(){
 if(saying){if(q('#home-say').hidden)sea.sway();else sayAtHome('');return}
 noteAnswers();
 const a=lastAnswer();
 if(!a||+a.id<=(seenUpTo()??Infinity)){sea.poke();return}
 answerAfter=-1;sayAtHome(a.text,0,+a.id,true,mediaOf(a));followAnswer()
}
/* 말풍선이 나와 있을 때 다른 곳을 누르면 큰 물방울이 도로 삼킨다. 쓰는 칸에서는 답을 보며 이어 쓸 수 있게 그대로 둔다 */
const sayOut=()=>isHome()&&saying&&!q('#home-say').hidden;
const besideSay=e=>!e.composedPath()[0]?.closest?.('#home-say,#home-drop,#dock,#layer');
/* 보낸 뒤: 새로 생긴 스레드마다 제 줄에 방울이 맺힌다 */
function splitAtHome(parts,seen){
 const fresh=asList(parts).map(p=>p.thread).filter(id=>id&&item(id));
 if(!isHome())return;
 if(fresh.length){const where=item(fresh[0]).project;sayAtHome(where+(fresh.length>1?'에서 '+fresh.length+'개로 나눠 시작했어요':'에서 시작했어요'))}
 else{answerAfter=+seen||0;answerUntil=Date.now()+ANSWER_WAIT;followAnswer()}
}
/* 큰 물방울과 줄의 방울. 물은 liveWater 가 굴리고 waterGL 이 그린다. 여기서는 자리와 "무슨 일이 있었는지"만 알린다.
   안 보이거나 다른 화면이면 멈추고, 동작 줄이기면 가만한 물방울만 둔다 */
let sea={sync(){},poke(){},sway(){},meet(){},hear(){},send(){},breathe(show){show()},swallow(){}};
const MOVING=['run','wait','apply','later'];
/* 지금 바탕: 내 차례가 있으면 부르기, 하는 일이 있으면 꼬리물기. 보내는 중이면 그보다 먼저 고민하는 고리 */
const restMood=()=>ids().some(t=>t.phase==='me')||looseAsks().length?'ask':ids().some(t=>t.phase==='run')?'work':'idle';
const waterMood=()=>X.pending.has(currentKey())?'think':restMood();
/* 홈에서 맡긴 말이 어디로 갈지, 무슨 답이 올지 아직 모르는가. 답 자리는 보낸 뒤 조금 늦게 생기기도 한다 */
function ponders(){
 if(X.pending.has(currentKey()))return true;
 if(answerAfter<0)return false;
 const came=asList(D.talk).filter(t=>t.role!=='me'&&+t.id>answerAfter);
 return came.length?came.some(t=>!complete(t)||t.text):Date.now()<answerUntil-ANSWER_WAIT+3000   // 다 온 답은 곧 말풍선이 되니 그때까지는 돌던 대로
}
/* 그동안 물방울 위에 지금 하는 일을 한 줄로 적는다. 서버가 알려 준 일(D.doing)이 있으면 그 말로. 답이나 말풍선이 나오면 사라진다 */
let doingNow='',doingTimer=0;
function showDoing(){
 const el=q('#home-doing'),d=D.doing,told=answerAfter>=0&&+d?.reply_id>answerAfter,text=isHome()&&q('#home-say').hidden&&ponders()?told?d.say:'생각하는 중':'';
 if(text===doingNow)return;
 const swap=()=>{el.textContent=text;el.classList.toggle('on',!!text)},was=doingNow;
 doingNow=text;clearTimeout(doingTimer);el.classList.remove('on');
 if(was)doingTimer=setTimeout(swap,110);else swap()   // 앞 글이 다 사라진 뒤에 새 글이 뜬다
}
function openSea(){
 const cv=q('#sea'),box=q('#chat'),drop=q('#home-drop'),say=q('#home-say'),water=liveWater(),pill=waterPill(),load=waterLoad(),behind=seeThrough(box,[q('#home-flow'),q('#dock'),q('#home-doing')]),rows=new Map(),phase=new Map(),hid=new Set();
 let W=0,H=0,unit=0,raf=-1,rest=0,last=0,known=false,away=-1e6,mood='idle',talk=0,grab=null,at=[0,-.2],spare=0,old=false,box0={x:0,y:0,w:0,h:0};
 new ResizeObserver(()=>{makeRoom();sea.sync()}).observe(say);
 const paint=waterGL(cv,()=>{cancelAnimationFrame(raf);clearTimeout(rest);raf=-1;reveal();q('#home').classList.remove('wet')});if(!paint)return;
 if(paint.soft)load.soft();
 const live=()=>known&&raf>=0&&!reduce.matches&&!doc.hidden&&isHome();
 const spot=el=>{const o=box.getBoundingClientRect(),z=o.width/box.offsetWidth||1,r=el.getBoundingClientRect();return{x:(r.left+r.width/2-o.left)/z/unit,y:(r.top+r.height/2-o.top)/z/unit,h:r.height/z/unit,w:r.width/z/unit}};
 /* 방울이 앉을 때까지 숨겨 둔 새 줄의 글을 보인다 */
 function reveal(id){
  for(const k of id?[id]:[...hid]){hid.delete(k);q('#home-flow [data-id="'+k+'"]')?.classList.remove('soon')}
 }
 /* 버거운 컴퓨터(load.slow)에서는 canvas 크기를 그릴 때 물에 맞춘다 */
 const fill=()=>{const a=Math.round(W*load.d),b=Math.round(H*load.d);if(!load.slow&&(cv.width!==a||cv.height!==b)){cv.width=a;cv.height=b}};
 function place(){
  const w=box.offsetWidth,h=box.offsetHeight,u=drop.offsetWidth*.42/62;if(!w||!u)return false;
  W=w;H=h;fill();
  const fresh=u!==unit;unit=u;const p=spot(drop);
  if(fresh){reveal();water.still(p.x,p.y,known?62:0);water.V.bead=11/u;for(const r of rows.values())r.b=null}else water.carry(p.x,p.y);
  const d=spot(q('#dock'));Object.assign(water.V.box,{l:0,r:w/u,t:0,b:d.y-d.h/2});
  return true
 }
 water.seat(r=>{reveal(r.id);busy()});
 const busy=()=>{for(const [id,r] of rows)if(r.b)r.b.busy=phase.get(+id)==='run'?1+id%6:0};
 function sync(){
  if(raf<0||!X.on||!isHome()||!place())return;
  behind.moved();
  const back=!known||away>=0;
  if(back){   // 처음 열었거나 다른 화면에서 돌아왔다: 그 사이 일은 이미 끝난 것으로 본다
   phase.clear();rows.clear();const p=spot(drop);water.still(p.x,p.y,0);
   if(reduce.matches)water.still(p.x,p.y,62);else water.play('born',known&&performance.now()-away<30000?{tempo:4}:{});
   if(say.hidden)pill.off();else pill.lay()
  }
  if(old)phase.clear();old=!!(X.waiting||X.offline);   // 지난 목록을 먼저 보이다가 진짜 목록이 왔다: 그 사이 바뀐 것은 방금 일어난 일이 아니다
  const came=[],seen=new Set(),was=new Map(phase);
  for(const t of ids())phase.set(t.id,t.phase);
  const over=[...was].filter(([id,p])=>MOVING.includes(p)&&['new','done'].includes(phase.get(id))).map(([id])=>id);
  const shelf=spot(q('#home-main')),low=shelf.y+shelf.h/2;
  for(const el of qa('#home-flow [data-drop]')){
   const id=el.dataset.drop,p=spot(el);
   if(p.y+p.h/2>low){reveal(+id);continue}   // 작성칸 뒤로 굴러 들어간 줄. 물은 맨 위에 그려져, 맺어 두면 작성칸을 덮는다
   seen.add(id);let r=rows.get(id);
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
  known=true;away=-1;mood=restMood();wake()
 }
 function frame(now){
  raf=0;if(!X.on||doc.hidden){last=0;reveal();return}
  if(!isHome()){away=performance.now();last=0;reveal();return}
  if(load.early(now,last)){raf=requestAnimationFrame(frame);return}   // 초당 30번이면 되는 컴퓨터
  if(now<slide)sync();   // 내려앉는 동안 줄의 방울도 함께
  const still=reduce.matches,ms=now-last,dt=last?Math.min(load.slow?.1:.05,ms/1000||.016):.016,calm=water.quiet();
  if(last&&(!calm||ms>70)&&load.tick(ms))fill();
  last=now;
  if(still)water.fix();
  else{const shown=!say.hidden||pill.on||talk>now;water.mood(shown?'idle':ponders()?'think':mood,shown);water.advance(dt,.1)}
  showDoing();
  const night=node.dataset.theme==='dark',ready=water.quiet()&&!pill.moving;
  if(paint(water,{unit,dpr:load.d,only:load.slow?{w:W,h:H}:null,dark:night,paper:night?29:255,say:bubble(still?0:dt,still?0:now/1000),warm:ready,see:behind})===false)q('#home').classList.add('flat');
  if(still)last=0;else if(ready)rest=setTimeout(wake,IDLE);else raf=requestAnimationFrame(frame)
 }
 /* 말풍선의 물. 글 자리를 따라 눕고, 거두면 한 방울로 모여 큰 물방울이 이어받는다 */
 function bubble(dt,t){
  if(!pill.on){water.V.low=1e4;return null}
  if(!dt)pill.lay();
  if(!say.hidden){const o=box.getBoundingClientRect(),z=o.width/box.offsetWidth||1,r=say.getBoundingClientRect();box0={x:(r.left+r.width/2-o.left)/z,y:(r.top-o.top)/z,w:r.width/z,h:r.height/z}}
  water.V.low=say.hidden?1e4:box0.y/unit;
  const b=box0,ball=pill.step(dt,b.w,b.h,{x:water.M.x*unit-b.x,y:(water.M.y+water.M.r*.8)*unit-b.y}),s=pill.shape();
  if(ball){water.take((b.x+ball.x)/unit,(b.y+ball.y)/unit,ball.r/unit,ball.vx/unit,ball.vy/unit);return null}
  if(!pill.on)return null;
  say.classList.toggle('ink',pill.ink);
  const[cx,cy]=pill.clip(b.w,b.h);say.style.clipPath=pill.moving&&cx+cy>.5?`inset(0 ${cx/2}px ${cy}px round 19px)`:'';
  return{x:b.x+s.x,y:b.y+s.y+s.h/2,w:s.w,h:s.h,fr:s.fr,age:s.age,amp:s.amp,t:t%4000,floor:water.V.box.b*unit}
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
  const h=water.V.home,edge=50,d=spot(q('#dock'));water.drag(clamp(edge,h.x+x-grab.x,W/unit-edge)-h.x,clamp(edge,h.y+y-grab.y,Math.min(d.y-d.h/2-edge*.6,water.V.low-water.V.R-6))-h.y);wake()
 });
 const free=()=>{if(!grab)return;const g=grab;grab=null;water.release();if(g.go){drop.dataset.moved='1';setTimeout(()=>delete drop.dataset.moved,60)}};
 drop.addEventListener('pointerup',free);drop.addEventListener('pointercancel',free);
 q('#home-main').addEventListener('scroll',sync,{passive:true});
 q('#home-main').addEventListener('click',e=>{if(live()&&!saying&&!pill.on&&!e.target.closest('button,a,input,textarea,#home-say')&&!String(doc.getSelection?.()||'')){water.toward(...hand(e));wake()}});
 new ResizeObserver(sync).observe(box);new ResizeObserver(()=>wake()).observe(say);   // 말풍선의 사진은 늦게 온다
 reduce.addEventListener('change',()=>{unit=0;sync()});
 /* 물이 준비될 때까지는 그림으로 된 물방울이 자리를 지킨다 */
 paint.ready.then(()=>{
 raf=0;q('#home').classList.add('wet');
 sea={sync,
  poke(){if(live()){water[pill.on?'poke':'tap'](...at);at=[0,-.2];wake()}},
  sway(){if(live()){water.poke(...at);at=[0,-.2];wake()}},
  /* 그리기 전에: 새로 생긴 줄은 큰 물방울이 나눠 줄 때까지 글을 숨긴다 */
  meet(list){if(live()&&away<0&&!old)for(const t of list)if(!phase.has(t.id))hid.add(t.id);return hid},
  hear(space){if(live()){water.hear(space);wake()}},
  send(){if(!live())return;const c=spot(q('#composer'));water.unhear();water.V.from={x:c.x-c.w/2+Math.min(90/unit,c.w/4),y:c.y-c.h/2+14};water.play('send');wake()},
  /* 말풍선: 몸에서 한 방울이 흘러나와 앉으면 옆으로 퍼지며 글이 되고, 거둘 때는 도로 한 방울로 모아 삼킨다 */
  breathe(show,tap){
   const lie=()=>{if(!show())return false;say.classList.remove('ink');if(live())pill.open(15);else pill.lay();wake();return true};
   if(!live()){lie();return}
   const turn=sayTurn;let done=0;talk=performance.now()+4500;
   const once=back=>{if(done)return;done=1;talk=0;if(!lie()&&back===true&&live())water.take(water.V.home.x,mouth(),15/unit)};   // 그 사이 거두라 했으면 그대로 도로 삼킨다
   const mouth=()=>{const p=spot(q('#home-spot'));return p.y+p.h*.61+15/unit},out=()=>{if(turn!==sayTurn){talk=0;return}talk=performance.now()+1500;setTimeout(once,1500);water.speak(water.V.home.x,mouth(),15/unit,()=>once(true),tap)};
   if(tap&&!water.busy()&&!water.own().length&&water.M.r>43)out();else water.call(out);
   setTimeout(once,4500);wake()
  },
  swallow(){if(!live())pill.off();else pill.close();say.style.clipPath='';wake()}};
 sync()
 })
}
