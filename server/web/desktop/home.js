/* 홈: 어디서 할지 고르지 않고 맡기는 곳. 큰 물방울이 일을 나눠 보내고, 오른쪽에는 내가 볼 것만 모인다.
   프로젝트와 스레드를 고르지 않은 plop 대화가 곧 홈이라, 보내는 길과 초안은 작업실과 같은 것을 쓴다. */
const isHome=()=>!X.project&&!X.thread&&!X.tool;
const FRESH=new Map();   // 이번에 홈에서 맡긴 스레드와 보낸 때. 한 번에 나눈 것끼리는 때가 같다
let born=null;   // 어디로 갈지 나중에 정해지는 말을 보낸 때와 그때의 마지막 스레드. 그 뒤에 생긴 것이 그 말의 스레드다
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
/* 왼쪽 메뉴의 수에는 있는데 카드로 받지 못한 것(다른 화면이 먼저 안 것). 다음 새로 고침에 카드로 온다 */
const turnLeft=()=>Math.max(0,(X.index.turnCount||0)-turnCard.every().length);
const turnN=()=>turnCard.count()+turnLeft();
const freshRows=()=>ids().filter(t=>t.phase==='new');
/* 내 차례 카드와 맨 위 한 줄. 홈의 오른쪽, 내 차례 목록이 같은 것을 쓴다 */
function turnBody(){
 const xs=turnCard.list(),left=turnLeft();
 const first=xs.find(turnCard.waits);
 return xs.map(x=>{
  if(!x.id||!turnCard.comparing(x.card))return turnCard.cards([x],{keys:x===first});
  if(!turnCard.waits(x))return '';
  const t=item(x.id);
  return t?threadItem({...t,need:{text:`시안 ${x.card.picks.length}개 중 고르기`}}):turnCard.cards([x])
 }).join('')+(left?textBtn('reload','다른 요청 '+left+'개 불러오기'):'')
}
/* 하는 중인 일과 기다리는 일. 없으면 물방울과 작성칸만 남는다. 여섯을 넘으면 방금 맡긴 것, 하는 중인 것 차례로 남긴다 */
// /state의 일시정지가 /desktop 목록보다 먼저 도착할 수 있다.
function flowPhase(t){
 if(t.phase!=='run')return t.phase;
 return D.pausedJobs?.has(+t.job)?'paused':t.phase
}
function flowRows(){
 if(born&&Date.now()<born.until)for(const t of ids())if(t.id>born.last&&!FRESH.has(t.id))FRESH.set(t.id,born.at);
 const sent=t=>FRESH.get(t.id)||0,run=t=>t.phase==='run',rows=ids().filter(t=>FRESH.has(t.id)||MOVING.includes(t.phase)).map(t=>{
  const phase=flowPhase(t);return phase===t.phase?t:{...t,phase}
 }),many=rows.length>6;
 const kept=many?rows.sort((a,b)=>sent(b)-sent(a)||sent(a)&&b.id-a.id||run(b)-run(a)||a.id-b.id).slice(0,6):rows;
 return kept.sort((a,b)=>FRESH.has(b.id)-FRESH.has(a.id)||many&&run(b)-run(a)||a.id-b.id)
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
  <span class="where truncate">${esc(t.project||'')}</span>${prSign(t)}<span class="last">${sign(t.phase)}</span>`,'flow'+tone(t.phase)+(soon.has(t.id)?' soon':''),{id:t.id,focus:'flow'+t.id})).join(''));
 q('#home').classList.toggle('busy',work);
 const fresh=freshRows(),turn=turnBody();
 setHtml('#side-tabs',[['todo','내 차례',turnN()],['talk','지난 대화',0]].map(([k,l,n])=>btn('home-side',l,l+(n?' <small>'+n+'</small>':''),'tab '+(homeSide===k?'chosen':''),{k},'aria-pressed="'+(homeSide===k)+'"')).join('')+(homeSide==='todo'?'<span class="grow"></span>'+turnCard.allOnce(turnCard.list()):''));
 const talk=homeSide==='talk';
 if(setHtml('#side-body',talk?`<div class="past">${generalBody()||empty('지난 대화가 없어요')}</div>`:
  turn+
  (fresh.length?`<h3>새 결과 ${fresh.length}</h3>`+fresh.map(t=>btn('thread',t.title+' 결과 보기',`<span class="grow"><b class="truncate">${displayName(t)}</b><span class="truncate muted">${esc(t.sub||'')}</span></span><small>${age(t.updated)}</small>`,'got',{id:t.id})).join(''):'')||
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
 if(flow.style.marginTop!==to)flow.style.marginTop=to
}
/* 말풍선. id 는 plop 의 답일 때 그 번호, tap 은 물방울을 눌러 꺼낼 때 */
function sayAtHome(text,ms=5200,id=0,tap=false,media=[],blocks=null){
 const el=q('#home-say'),shown=!el.hidden,n=++sayTurn;clearTimeout(sayTimer);saying=!!text;sayId=id;
 if(!text){if(shown){sea.swallow();el.hidden=true;renderControls()}return}
 const show=()=>{
  if(n!==sayTurn)return false;
  fillSay(text,media,blocks);el.hidden=false;renderControls();if(id)noteAnswers();if(ms)sayTimer=setTimeout(()=>sayAtHome(''),ms);
  return true
 };
 if(shown)show();else{fillSay(text,media,blocks);sea.breathe(show,tap)}
}
function fillSay(text,media=[],blocks=null){
 const el=q('#home-say'),now=text+JSON.stringify([media,blocks]);if(now===sayText&&el.childNodes.length)return;
 sayText=now;el.classList.toggle('rt',!!blocks);el.classList.toggle('wide',!!blocks);try{blocks?dressRich(el,blocks):wordsInto(el,text)}catch{el.textContent=text}
 putMedia(el,richRest(media,blocks))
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
 if(here)fillSay(richText(a),mediaOf(a),a.blocks);
 if(done&&!doc.hidden&&(here||homeSide==='talk'&&q('#home-side').offsetWidth)&&id>seenUpTo())saw(id)
}
/* 보낸 말의 답이 다 오면(카드가 있으면 사진을 찾기 전에) 저절로 내쉬고, 쓰이는 중인 답을 보고 있으면 글을 이어 채운다 */
function followAnswer(){
 clearTimeout(answerTimer);if(!isHome()||Date.now()>answerUntil)answerAfter=-1;
 showDoing();
 const wait=answerAfter>=0,look=saying&&sayId>0;if(!wait&&!look)return;
 const a=lastAnswer();noteAnswers();
 if(wait&&a&&+a.id>answerAfter&&(complete(a)||a.blocks)&&!doc.hidden){answerAfter=-1;deskDropSound('answer');renderHome();sayAtHome(richText(a),mediaOf(a).length||a.blocks?30000:clamp(9000,3000+a.text.length*70,30000),+a.id,false,mediaOf(a),a.blocks);if(complete(a))return}
 if(wait||!a||!complete(a))answerTimer=setTimeout(followAnswer,300)
}
/* 큰 물방울을 누르면: 안 본 답이 있으면 말풍선만 나오고, 없으면 여러 갈래로 갈라졌다 모인다. 말풍선이 나와 있으면 삼키고, 오가는 중이면 출렁이기만 한다 */
// 좁은 창의 flowOn과 별개로, 지금 보이는 넓은 창에서만 같은 효과음을 쓴다.
function deskDropSound(name){if(X.on&&!doc.hidden)sfx(name,null,'drop')}
function tapDrop(){
 if(saying){
  if(q('#home-say').hidden){deskDropSound('poke');sea.sway()}
  else{deskDropSound('shut');sayAtHome('')}
  return
 }
 noteAnswers();
 const a=lastAnswer();
 if(!a||+a.id<=(seenUpTo()??Infinity)){deskDropSound('burst');sea.poke();return}
 deskDropSound('open');answerAfter=-1;sayAtHome(richText(a),0,+a.id,true,mediaOf(a),a.blocks);followAnswer()
}
/* 말풍선이 나와 있을 때 다른 곳을 누르면 큰 물방울이 도로 삼킨다. 쓰는 칸에서는 답을 보며 이어 쓸 수 있게 그대로 둔다 */
const sayOut=()=>isHome()&&saying&&!q('#home-say').hidden;
const besideSay=e=>!e.composedPath()[0]?.closest?.('#home-say,#home-drop,#dock,#layer');
/* 보낸 뒤: 새로 생긴 스레드마다 제 줄에 방울이 맺힌다 */
function splitAtHome(parts,seen){
 const fresh=asList(parts).map(p=>p.thread).filter(id=>id&&item(id));
 if(!isHome())return;
 if(fresh.length){const where=item(fresh[0]).project;sayAtHome(where+(fresh.length>1?'에서 '+fresh.length+'개로 나눠 시작했어요':'에서 시작했어요'))}
 else{answerAfter=+seen||0;answerUntil=Date.now()+ANSWER_WAIT;born={at:Date.now(),until:Date.now()+6e4,last:Math.max(0,...ids().map(t=>t.id))};followAnswer()}
}
/* 큰 물방울과 줄의 방울. 물은 liveWater 가 굴리고 waterGL 이 그린다. 여기서는 자리와 "무슨 일이 있었는지"만 알린다.
   안 보이거나 다른 화면이면 멈추고, 동작 줄이기면 가만한 물방울만 둔다 */
let sea={sync(){},poke(){},sway(){},meet(){},hear(){},send(){},breathe(show){show()},swallow(){}};
const MOVING=['run','paused','wait','apply','later'];
/* 평소에는 목록과 같은 박자로 떠 있다. 누르기와 전송 등은 물리 동작으로 처리한다. */
const restMood=()=>turnCard.count()?'ask':ids().some(t=>flowPhase(t)==='run')?'work':'idle';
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
 const cv=q('#sea'),box=q('#chat'),drop=q('#home-drop'),say=q('#home-say'),water=liveWater(name=>{if(isHome())deskDropSound(name)}),pill=waterPill(),load=waterLoad(),behind=seeThrough(box,[q('#home-flow'),q('#dock'),q('#home-doing')]),rows=new Map(),phase=new Map(),hid=new Set();
 let W=0,H=0,unit=0,raf=-1,rest=0,last=0,known=false,away=-1e6,mood='idle',talk=0,grab=null,at=[0,-.2],spare=0,old=false,wet=false,pouring=null,box0={x:0,y:0,w:0,h:0};
 new ResizeObserver(()=>{makeRoom();sea.sync()}).observe(say);
 const MODES={run:'running',me:'question',paused:'queued',wait:'queued',apply:'queued',later:'queued'};
 let clock=0,usingFallback=false,edges=[];
 const transform=p=>`translateY(${p.y}px)`,heroMotion={};
 const heroStep=(dt,state,hasRows)=>rowBeadStep(heroMotion,dt,clock,state==='ask'?'question':state==='work'||state==='think'?'running':hasRows?'queued':'rest',0,true);
 // WebGL 이 없거나 도중에 끊겨도 같은 자리에서 같은 박자로 움직인다.
 function fallback(){
  if(usingFallback)return;usingFallback=true;
  cancelAnimationFrame(raf);clearTimeout(rest);raf=-1;reveal();q('#home').classList.remove('wet');cv.hidden=true;
  let next=0,previous=0;
  function draw(now){
   next=0;
   if(!X.on||doc.hidden||!isHome()){previous=0;return}
   const list=qa('#home-flow .bead'),still=reduce.matches,dt=previous?Math.min(.05,(now-previous)/1000):0;
   clock+=dt;
   list.forEach((el,i)=>{
    if(still){el.style.transform='';return}
    const p=rowBeadStep(el.motion||={},dt,clock,MODES[el.dataset.st]||'rest',i,true);
    el.style.transform=transform(p)
   });
   drop.style.transform=still?'':transform(heroStep(dt,waterMood(),list.length));
   previous=still?0:now;
   if(previous)start()
  }
  function start(){if(!next)next=requestAnimationFrame(draw)}
  sea.sync=start;reduce.addEventListener('change',start);doc.addEventListener('visibilitychange',start);start()
 }
 const paint=waterGL(cv,fallback);if(!paint)return fallback();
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
  const w=box.offsetWidth,h=box.offsetHeight,u=drop.parentElement.offsetWidth*.42/62;if(!w||!u)return false;
  W=w;H=h;fill();
  const fresh=u!==unit;unit=u;const p=spot(drop);
  // 입력창이 커질 때 큰 방울만 남은 높이에 맞춘다. 진행 중인 동작과 줄 방울의 크기는 보존한다.
  // 그릴 자리가 거의 없으면 겹쳐 그리는 대신 잠깐 비운다.
  water.V.away=p.h*unit<28;water.resize(Math.max(p.h,12/unit)*.42);
  if(fresh){reveal();water.still(p.x,p.y,known?water.V.R:0);water.V.bead=11/u;for(const r of rows.values())r.b=null}else water.carry(p.x,p.y);
  const d=spot(q('#dock'));Object.assign(water.V.box,{l:0,r:w/u,t:0,b:d.y-d.h/2});
  return true
 }
 water.seat(r=>reveal(r.id));
 /* 줄의 방울이 목록 순서대로 숨 쉬고, 그 줄의 상태에 맞춰 뛴다 */
 const breatheRows=dt=>{
  clock+=dt;
  for(const r of rows.values()){
   if(!hid.has(r.id)&&!water.V.rows.includes(r))water.plant(r);
   if(!r.b)continue;
   const p=rowBeadStep(r.bead||={},dt,clock,MODES[phase.get(r.id)]||'rest',r.index,true);
   r.b.lift=p.y/unit
  }
  for(const [el,i] of edges){
   const p=rowBeadStep(el.motion||={},dt,clock,MODES[el.dataset.st]||'rest',i,true);
   el.style.setProperty('--edge-motion',transform(p))
  }
 };
 function sync(){
  if(raf<0||!X.on||!isHome()||!place())return;
  behind.moved();
  const back=!known||away>=0;
  if(back){   // 처음 열었거나 다른 화면에서 돌아왔다: 그 사이 일은 이미 끝난 것으로 본다
   phase.clear();rows.clear();const p=spot(drop);water.still(p.x,p.y,0);
   if(!known||reduce.matches)water.still(p.x,p.y,water.V.R);else water.play('born',performance.now()-away<30000?{tempo:4}:{});   // 처음에는 그림이 지키던 자리를 그대로 이어받는다
   if(say.hidden)pill.off();else pill.lay()
  }
  if(old)phase.clear();old=!!(X.waiting||X.offline);   // 지난 목록을 먼저 보이다가 진짜 목록이 왔다: 그 사이 바뀐 것은 방금 일어난 일이 아니다
  const came=[],seen=new Set(),was=new Map(phase);
  for(const t of ids())phase.set(t.id,flowPhase(t));
  const over=[...was].filter(([id,p])=>MOVING.includes(p)&&['new','done'].includes(phase.get(id))).map(([id])=>id);
  const shelf=spot(q('#home-main')),low=shelf.y+shelf.h/2;
  water.V.lane=null;water.V.floor=low;edges=[];
  let index=-1;
  for(const el of qa('#home-flow [data-drop]')){
   index++;
   const id=el.dataset.drop,p=spot(el);
   const edge=p.y+p.h/2>low||p.y-p.h/2<shelf.y-shelf.h/2;
   el.classList.toggle('edge',edge);
   if(edge){
    reveal(+id);
    if(p.y-p.h/2<low&&p.y+p.h/2>shelf.y-shelf.h/2)edges.push([el,index]);
    continue
   }
   water.V.lane??={x:p.x,top:p.y-28/unit};
   seen.add(id);let r=rows.get(id);
   if(r){water.moveRow(r,p.x,p.y);if(!hid.has(+id)&&!water.V.rows.includes(r))water.plant(r)}
   else{rows.set(id,r={id:+id,x:p.x,y:p.y,b:null});if(hid.has(+id))came.push(r);else water.plant(r)}
   r.index=index
  }
  let hug=false;
  for(const id of over.slice(0,3)){const r=rows.get(String(id));if(!r||!r.b||reduce.matches||doc.hidden)continue;hug=true;if(!seen.has(r.id+''))rows.delete(r.id+'');water.play('done',{done:seen.has(r.id+'')?r:{...r,gone:1}})}
  if(over.length&&!hug&&!doc.hidden)water.bow();
  for(const [id,r] of rows)if(!seen.has(id)){water.dropRow(r,!!q('#home-flow [data-drop="'+id+'"]'));rows.delete(id)}
  if([...phase].some(([id,p])=>p==='me'&&was.has(id)&&was.get(id)!=='me'))water.knock();
  if(came.length){water.play('split',{rows:came,then(){reveal()}});clearTimeout(spare);spare=setTimeout(()=>reveal(),8000)}
  if(back||reduce.matches)water.fix();
  known=true;away=-1;mood=restMood();wake()
 }
 function frame(now,must){
  raf=0;if(!X.on||doc.hidden){last=0;reveal();pouring?.end();return}
  if(!isHome()){away=performance.now();last=0;reveal();pouring?.end();return}
  if(pouring&&q('#entry').value)pouring.yield();
  if(!must&&load.early(now,last)){raf=requestAnimationFrame(frame);return}   // 초당 30번이면 되는 컴퓨터
  if(now<slide||flowMoving){sync();cancelAnimationFrame(raf);raf=0}   // 내려앉는 동안 줄의 방울도 함께. 다음 그리기는 아래에서 한 번만 잡는다
  const still=reduce.matches,ms=now-last,dt=last?Math.min(load.slow?.1:.05,ms/1000):0,calm=water.quiet();
  if(last&&(!calm||ms>70)&&load.tick(ms))fill();
  last=now;
  if(still){water.V.lift=0;water.fix()}
  else{const shown=!say.hidden||pill.on||talk>now;const state=shown?'idle':ponders()?'think':mood;
   water.mood(state,true);breatheRows(dt);
   water.V.lift=heroStep(dt,state,rows.size).y/unit;
   water.advance(dt,.1)}
  showDoing();
  const night=node.dataset.theme==='dark',ready=water.quiet()&&!pill.moving;
  if(paint(water,{unit,dpr:load.d,only:load.slow?{w:W,h:H}:null,dark:night,paper:night?29:255,say:bubble(still?0:dt,still?0:now/1000),warm:ready,see:behind,floor:water.V.box.b})===false)q('#home').classList.add('flat');
  if(!wet){wet=true;q('#home').classList.add('wet')}   // 진짜 물이 나온 바로 그때 그림을 걷는다
  if(still)last=0;else if(ready&&!rows.size&&!edges.length)rest=setTimeout(wake,IDLE);else raf=requestAnimationFrame(frame)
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
 /* 말풍선이 될 방울의 반지름(px): 답이 덮는 넓이를 따라 짧으면 작게 길면 크게(큰 물방울 62 에 6~22). 앱의 exhale 과 같은 식 */
 const sayDrop=()=>{const was=say.hidden;say.hidden=false;const w=say.offsetWidth,h=say.offsetHeight;say.hidden=was;return Math.min(clamp(6*unit,(6+(Math.sqrt(w*h)/unit-40)*.07)*unit,22*unit),h/2)};
 const wake=()=>{if(raf<0)return;clearTimeout(rest);if(!raf)raf=requestAnimationFrame(frame)};
 /* 보낸 글: 칸에 있던 그대로 놓은 낱말들이 칸 위에 맺히는 방울로 차례로 모여든다. 그동안 안내 글자는 비워 둔다.
    낱말은 물이 맺히기 시작할 때(start) 떠난다. 앞의 몸짓이 덜 끝났으면 제자리에서 기다린다 */
 function spill(){
  pouring?.end();
  const el=q('#entry'),cs=getComputedStyle(el),o=box.getBoundingClientRect(),z=o.width/box.offsetWidth||1,e=el.getBoundingClientRect();if(!el.value.trim())return null;
  const layer=doc.createElement('div'),twin=layer.appendChild(doc.createElement('div')),range=doc.createRange(),top=(e.top-o.top)/z,lh=parseFloat(cs.lineHeight)||24;
  layer.id='spill';layer.ariaHidden='true';
  for(const k of ['fontFamily','fontSize','fontWeight','fontStyle','fontFeatureSettings','letterSpacing','color'])layer.style[k]=cs[k];
  for(const k of ['padding','lineHeight','wordBreak','overflowWrap','tabSize'])twin.style[k]=cs[k];
  Object.assign(twin.style,{position:'absolute',visibility:'hidden',whiteSpace:'pre-wrap',left:(e.left-o.left)/z+'px',top:top-el.scrollTop+'px',width:el.clientWidth+'px'});
  twin.textContent=el.value.slice(0,6000);box.append(layer);
  // 글꼴이 그린 잉크의 중심과 입력칸의 줄 중심은 다를 수 있다. 원래 줄 상자에서 출발한다.
  const node=twin.firstChild,bits=[],first=top-el.scrollTop+parseFloat(cs.paddingTop)+lh/2;
  for(const m of node.data.matchAll(/\S{1,6}/gu)){
   range.setStart(node,m.index);range.setEnd(node,m.index+m[0].length);
   const rs=range.getClientRects(),b=rs[0];if(!b?.width)continue;
   const mid=(b.top+b.height/2-o.top)/z;
   const y=first+Math.round((mid-first)/lh)*lh;if(y<top+lh*.3||y>top+el.clientHeight-lh*.3)continue;   // 굴러가 안 보이던 줄
   bits.push({t:m[0],x:(b.left-o.left)/z,y,w:rs.length>1?0:b.width/z})
  }
  twin.remove();if(!bits.length){layer.remove();return null}
  for(const b of bits){const s=b.s=layer.appendChild(doc.createElement('span'));s.textContent=b.t;Object.assign(s.style,{left:b.x+'px',top:b.y-lh/2+'px',lineHeight:lh+'px'});b.w||=s.offsetWidth}
  const l=Math.min(...bits.map(b=>b.x)),r=Math.max(...bits.map(b=>b.x+b.w)),composer=q('#composer'),h0=composer.offsetHeight,timers=[],trip=340,step=Math.min(22,180/Math.max(1,bits.length-1)),all=trip+step*(bits.length-1);
  let moves=[],fold=null,gone=false,go=()=>{};
  composer.classList.add('pouring');
  const end=()=>{if(gone)return;gone=true;timers.forEach(clearTimeout);fold?.cancel();layer.remove();composer.classList.remove('pouring');if(pouring===me)pouring=null};
  const me=pouring={end,start:()=>go(),
   /* 그 사이 새로 쓰거나 글이 되돌아왔다: 아직 칸에 있던 낱말은 바로 비킨다 */
   yield(){moves.length?moves.forEach((m,i)=>{if(m.currentTime<m.effect.getTiming().delay+90)bits[i].s.remove()}):layer.replaceChildren();fold?.cancel();fold=null}};
  queueMicrotask(()=>{const h=composer.offsetHeight;if(gone||el.value||h0-h<2)return;fold=q('#composer .inputActions').animate({paddingTop:[h0-h+'px','0px']},{duration:250,delay:all-120,easing:'cubic-bezier(.2,.8,.2,1)',fill:'backwards'});if(!moves.length)fold.pause();slide=performance.now()+all+200});   // 여러 줄이던 칸은 글이 거의 다 떠난 뒤에 줄어든다
  return{x:(l+r)/2,gather(x,y,R){
   bits.sort((a,b)=>Math.abs(a.x+a.w/2-x)-Math.abs(b.x+b.w/2-x)+(a.y-b.y)*1.5);   // 가까운 낱말부터. 서로 앞지르지 않는다
   go=()=>{
    go=()=>{};if(gone)return;
    moves=bits.map((b,i)=>{
     const cx=b.x+b.w/2,tx=x+clamp(-R*.5,(cx-x)*.2,R*.5),ty=y+R*.3,mx=(cx+tx)/2,my=Math.min(b.y,ty)-R*.2,frames=[];
     for(let n=0;n<=12;n++){
      const u=n/12,e=u*u*(3-2*u),f=1-e,px=f*f*cx+2*f*e*mx+e*e*tx,py=f*f*b.y+2*f*e*my+e*e*ty,s=1-.6*e,far=(Math.hypot(px-x,py-y)-R*.6)/(R*.8);   // 겉면에 닿으며 녹는다
      frames.push({transform:`translate(${px-cx}px,${py-b.y}px) scale(${s})`,opacity:n?clamp(0,Math.max(far,1-e*2.2),1)*(1-.6*e*e):1})
     }
     frames[12].opacity=0;
     return b.s.animate(frames,{duration:trip,delay:i*step,fill:'both'})
    });
    if(fold){fold.play();slide=performance.now()+all+200}
    timers.push(setTimeout(end,all+220))
   };
   timers.push(setTimeout(()=>go(),900));   // 물이 오래 바쁘면 글이 먼저 떠난다
   return{pour:all/1000-.03,start:me.start}
  }}
 }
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
 const free=e=>{if(!grab)return;const g=grab;grab=null;water.release();if(g.go){if(e.type==='pointerup')deskDropSound('lift');drop.dataset.moved='1';setTimeout(()=>delete drop.dataset.moved,60)}};
 drop.addEventListener('pointerup',free);drop.addEventListener('pointercancel',free);
 // 줄 수와 입력창 높이에 따라 목록 위 여백만 바뀌면 ResizeObserver는 울리지 않는다.
 const flow=q('#home-flow');
 let flowMoving=false;
 for(const type of ['transitionrun','transitioncancel','transitionend'])flow.addEventListener(type,e=>{
  if(e.target!==flow||e.propertyName!=='margin-top')return;
  flowMoving=type==='transitionrun';sync()
 });
 // 입력창이 커져도 아래까지 내려 읽던 줄은 함께 올린다. 내린 적이 없으면 큰 물방울이 잘리지 않게 그대로 둔다.
 const pane=q('#home-main');
 let paneHeight=pane.clientHeight;
 new ResizeObserver(()=>{
  const h=pane.clientHeight;
  if(!h||!isHome()){paneHeight=0;return}
  if(paneHeight>h&&pane.scrollTop>0&&pane.scrollHeight-pane.scrollTop<=paneHeight+1)pane.scrollTop=pane.scrollHeight;
  paneHeight=h;sea.sync();
  // 입력창이 커진 바로 그 장면에 물방울도 옮겨 그린다. 다음 장면까지 미루면 한순간 글 위에 겹친다.
  if(raf>0){cancelAnimationFrame(raf);frame(performance.now(),true)}
 }).observe(pane);
 pane.addEventListener('scroll',sync,{passive:true});
 q('#home-main').addEventListener('click',e=>{if(live()&&!saying&&!pill.on&&!e.target.closest('button,a,input,textarea,#home-say')&&!String(doc.getSelection?.()||'')){water.toward(...hand(e));wake()}});
 new ResizeObserver(sync).observe(box);new ResizeObserver(()=>wake()).observe(say);   // 말풍선의 사진은 늦게 온다
 reduce.addEventListener('change',()=>{unit=0;sync()});
 /* 물이 준비될 때까지는 그림으로 된 물방울이 자리를 지킨다 */
 paint.ready.then(()=>{
 if(usingFallback)return;
 raf=0;
 sea={sync,
  poke(){if(live()){water[pill.on?'poke':'tap'](...at);at=[0,-.2];wake()}},
  sway(){if(live()){water.poke(...at);at=[0,-.2];wake()}},
  /* 그리기 전에: 새로 생긴 줄은 큰 물방울이 나눠 줄 때까지 글을 숨긴다 */
  meet(list){if(live()&&away<0&&!old)for(const t of list)if(!phase.has(t.id))hid.add(t.id);return hid},
  hear(space){if(live()){water.hear(space);wake()}},
  send(){
   if(!live())return;
   const c=spot(q('#composer')),r=water.V.R*Math.sqrt(.11),words=spill(),y=c.y-c.h/2-(words?r*.3:r+6/unit),left=c.x-c.w/2+r,from={x:left+Math.min(90/unit,c.w/4),y};
   if(words){from.x=clamp(left,words.x/unit,c.x+c.w/2-r);Object.assign(from,words.gather(from.x*unit,y*unit,r*unit))}
   water.unhear();water.play('send',{from});wake()
  },
  /* 말풍선: 몸에서 한 방울이 흘러나와 앉으면 옆으로 퍼지며 글이 되고, 거둘 때는 도로 한 방울로 모아 삼킨다 */
  breathe(show,tap){
   const lie=()=>{if(!show())return false;say.classList.remove('ink');if(live())pill.open(r);else pill.lay();wake();return true};
   const r=live()?sayDrop():0;
   if(!r){lie();return}
   const turn=sayTurn;let done=0;talk=performance.now()+4500;
   const once=back=>{if(done)return;done=1;talk=0;if(!lie()&&back===true&&live())water.take(water.V.home.x,mouth(),r/unit)};   // 그 사이 거두라 했으면 그대로 도로 삼킨다
   const mouth=()=>{const p=spot(q('#home-spot'));return p.y+p.h*.61+r/unit},out=()=>{if(turn!==sayTurn){talk=0;return}talk=performance.now()+1500;setTimeout(once,1500);water.speak(water.V.home.x,mouth(),r/unit,()=>once(true),tap)};
   if(tap&&!water.busy()&&!water.own().length&&water.M.r>43)out();else water.call(out);
   setTimeout(once,4500);wake()
  },
  swallow(){if(!live())pill.off();else pill.close();say.style.clipPath='';wake()}};
 sync()
 })
}
