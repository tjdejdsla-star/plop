/* 홈: 어디서 할지 고르지 않고 맡기는 곳. 큰 물방울이 일을 나눠 보내고, 오른쪽에는 내가 볼 것만 모인다.
   프로젝트와 스레드를 고르지 않은 plop 대화가 곧 홈이라, 보내는 길과 초안은 작업실과 같은 것을 쓴다. */
const isHome=()=>!X.project&&!X.thread&&!X.tool;
const FRESH=new Set();
let homeSide='todo',sayTimer=0;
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
 const rows=flowRows(),work=rows.some(t=>t.phase==='run');
 setHtml('#home-flow',rows.map(t=>btn('thread',t.title+' 열기',
  `<i class="bead" data-drop="${t.id}" data-r="11" data-st="${t.phase}"></i><span class="what"><b class="truncate">${displayName(t)}</b><span class="truncate muted">${esc(t.sub||'')}</span></span>
  <span class="where truncate">${esc(t.project||'')}</span>${agent(t.engine)}${mark(t.phase)}`,'flow',{id:t.id,focus:'flow'+t.id})).join(''));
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
function sayAtHome(text,ms=5200){
 const el=q('#home-say');clearTimeout(sayTimer);
 el.textContent=text;el.hidden=!text;
 if(text&&ms)sayTimer=setTimeout(()=>{el.hidden=true},ms)
}
/* 큰 물방울을 누르면 마지막 답을 내쉬고, 다시 누르면 삼킨다 */
function tapDrop(){
 sea.poke(1);
 if(!q('#home-say').hidden){sayAtHome('');return}
 const last=asList(D.talk).filter(t=>t.role!=='me'&&t.text).at(-1);
 if(last)sayAtHome(last.text,0)
}
/* 보낸 뒤: 새로 생긴 스레드마다 제 줄에 방울이 맺힌다 */
function splitAtHome(parts,seen){
 const fresh=asList(parts).map(p=>p.thread).filter(id=>id&&item(id));
 if(!isHome())return;
 if(fresh.length){const where=item(fresh[0]).project;sayAtHome(where+(fresh.length>1?'에서 '+fresh.length+'개로 나눠 시작했어요':'에서 시작했어요'))}
 else setTimeout(()=>{const last=asList(D.talk).filter(t=>t.role!=='me'&&t.text&&t.done!==false).at(-1);if(last&&last.id!==seen)sayAtHome(last.text,9000)},700)
}
/* 물방울 엔진: 소개 사이트·아이폰과 같은 셰이더(#fs). 방울은 자리마다 하나, 옆으로 밀리지 않고 제자리에서 줄었다가 맺힌다.
   가만히 있을 때는 그리지 않고, 끌거나 줄이 바뀔 때만 움직인다 */
let sea={sync(){},poke(){}};
function openSea(){
 const cv=q('#sea'),box=q('#chat'),gl=cv.getContext('webgl',{premultipliedAlpha:true,alpha:true,antialias:false});if(!gl)return;
 const prog=gl.createProgram();
 for(const [type,source] of [[gl.VERTEX_SHADER,'attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}'],[gl.FRAGMENT_SHADER,doc.getElementById('fs').textContent]]){
  const s=gl.createShader(type);gl.shaderSource(s,source);gl.compileShader(s);if(!gl.getShaderParameter(s,gl.COMPILE_STATUS))return;gl.attachShader(prog,s)
 }
 gl.bindAttribLocation(prog,0,'a');gl.linkProgram(prog);if(!gl.getProgramParameter(prog,gl.LINK_STATUS))return;gl.useProgram(prog);
 gl.bindBuffer(gl.ARRAY_BUFFER,gl.createBuffer());gl.bufferData(gl.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),gl.STATIC_DRAW);gl.enableVertexAttribArray(0);gl.vertexAttribPointer(0,2,gl.FLOAT,false,0,0);
 gl.bindTexture(gl.TEXTURE_2D,gl.createTexture());gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,1,1,0,gl.RGBA,gl.UNSIGNED_BYTE,null);
 const at=new Map(),L=k=>{if(!at.has(k))at.set(k,gl.getUniformLocation(prog,k));return at.get(k)},f=(k,...v)=>gl['uniform'+v.length+'f'](L(k),...v);
 const DPR=Math.min(2,devicePixelRatio||1),B=new Map(),MAX=20,ab=new Float32Array(MAX*4),av=new Float32Array(MAX*3),as=new Float32Array(MAX),ac=new Float32Array(MAX);
 let W=0,H=0,t=0,last=0,py=0,pv=0,raf=0,dirty=2,dx=0,dy=0,ux=0,uy=0,grab=null,trail=0;
 const hash=s=>[...String(s)].reduce((a,c)=>(a*31+c.charCodeAt(0))%97,7);
 const spot=el=>{const o=box.getBoundingClientRect(),z=o.width/box.offsetWidth||1,r=el.getBoundingClientRect();return{x:(r.left+r.width/2-o.left)/z,y:(r.top+r.height/2-o.top)/z}};
 function size(){const w=box.offsetWidth,h=box.offsetHeight;if(!w||w===W&&h===H)return;W=w;H=h;cv.width=Math.round(w*DPR);cv.height=Math.round(h*DPR);gl.viewport(0,0,cv.width,cv.height);dirty=2}
 function sync(){
  if(!isHome()){B.clear();return}
  size();const seen=new Set();
  for(const el of qa('#home [data-drop]')){
   const id=el.dataset.drop;seen.add(id);
   const p=spot(el),R=id==='main'?el.offsetWidth*.42:+el.dataset.r;let b=B.get(id);
   if(!b)B.set(id,b={x:p.x,y:p.y,r:0,R,s:hash(id)});
   else if(Math.hypot(b.x-p.x,b.y-p.y)>(id==='main'?60:16))b.next={...p,R}
   else{b.x=p.x;b.y=p.y;b.R=R}
   b.gone=0;b.st=el.dataset.st
  }
  for(const [id,b] of B)if(!seen.has(id)&&!b.bead)b.gone=1;
  dirty=2;wake()
 }
 function frame(now){
  raf=0;if(!X.on||doc.hidden||!isHome())return;
  const dt=last?Math.min(.05,(now-last)/1000||.016):.016;last=now;t+=reduce.matches?0:dt;size();
  for(let n=0;n<2;n++){const h=dt/2;pv+=(-150*py-9*pv)*h;py+=pv*h;if(!grab){ux+=(-120*dx-15*ux)*h;uy+=(-120*dy-15*uy)*h;dx+=ux*h;dy+=uy*h}}
  for(const [id,b] of B){
   const k=1-Math.exp(-dt*(b.gone||b.next?22:14));
   if(b.bead){b.r-=dt*4;if(b.r<.4)B.delete(id);continue}
   if(b.gone){b.r-=b.r*k;if(b.r<.6)B.delete(id);continue}
   if(b.next){b.r-=b.r*k;if(b.r<1){Object.assign(b,b.next);b.next=null}continue}
   b.r+=(b.R-b.r)*k
  }
  let i=0,x0=1e9,y0=1e9,x1=0,y1=0;
  for(const [id,b] of B){
   if(i>=MAX||b.r<.4)continue;
   const main=id==='main';let r=b.r,x=b.x,y=b.y,sx=0,sy=0,wob=.012;
   if(main){x+=dx;y+=dy+py*r*.3;sx=clamp(-.4,ux*.0006,.4);sy=py*.7+clamp(-.4,uy*.0006,.4);wob+=Math.min(.05,Math.abs(py)*.06)}
   ab.set([x,y,main?1:.55,r],i*4);av.set([sx,sy,wob],i*3);as[i]=main?0:b.s;ac[i]=!main&&b.st==='run'?.45:0;i++;
   const far=r*2.3+22;x0=Math.min(x0,x-far);y0=Math.min(y0,y-far);x1=Math.max(x1,x+far);y1=Math.max(y1,y+far)
  }
  const night=node.dataset.theme==='dark',c=night?29/255:1,ink=night?.96:.04;
  gl.disable(gl.SCISSOR_TEST);gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT);
  if(i){const X0=Math.max(0,x0*DPR|0),Y0=Math.max(0,(H-y1)*DPR|0);gl.enable(gl.SCISSOR_TEST);gl.scissor(X0,Y0,Math.max(0,Math.min(cv.width,x1*DPR|0)-X0),Math.max(0,Math.min(cv.height,(H-y0)*DPR|0)-Y0))}
  f('uRes',W,H);f('uDpr',DPR);f('uT',t);f('uK',18);f('uDark',+night);f('uPaper',c,c,c);f('uInk',ink,ink,ink);f('uFast',0);f('uPress',0);f('uTouch',0,0,0,0);f('uRip',0,0,9,0);f('uSw',1,0,0);
  gl.uniform1i(L('uN'),i);gl.uniform4fv(L('uB'),ab);gl.uniform3fv(L('uV'),av);gl.uniform1fv(L('uS'),as);gl.uniform1fv(L('uC'),ac);
  gl.drawArrays(gl.TRIANGLES,0,3);
  const moving=grab?.go||Math.hypot(dx,dy)>.2||Math.hypot(ux,uy)>2||Math.abs(py)>.002||Math.abs(pv)>.02||[...B.values()].some(b=>b.bead||b.gone||b.next||Math.abs(b.R-b.r)>.15);
  if(moving||dirty-->0)raf=requestAnimationFrame(frame);else last=0
 }
 const wake=()=>{if(!raf)raf=requestAnimationFrame(frame)};
 const drop=q('#home-drop');
 drop.addEventListener('pointerdown',e=>{if(e.button)return;grab={x:e.clientX,y:e.clientY,go:0};drop.setPointerCapture(e.pointerId)});
 drop.addEventListener('pointermove',e=>{if(!grab)return;const nx=e.clientX-grab.x,ny=e.clientY-grab.y,m=B.get('main');if(Math.hypot(nx,ny)>5)grab.go=1;if(!grab.go||!m)return;
  const far=Math.hypot(nx,ny),pull=1/(1+far/420),ox=dx,oy=dy;dx=nx*pull;dy=ny*pull;ux=(dx-ox)*30;uy=(dy-oy)*30;trail+=Math.hypot(dx-ox,dy-oy);
  if(trail>34&&B.size<MAX-1){trail=0;B.set('d'+now(),{x:m.x+ox-Math.sign(dx-ox)*m.r*.7,y:m.y+oy-Math.sign(dy-oy)*m.r*.7,r:6,R:0,s:3,bead:1})}wake()});
 const now=()=>performance.now().toFixed(2);
 const free=e=>{if(!grab)return;const g=grab;grab=null;if(g.go){drop.dataset.moved='1';setTimeout(()=>delete drop.dataset.moved,60)}};
 drop.addEventListener('pointerup',free);drop.addEventListener('pointercancel',free);
 q('#home-main').addEventListener('scroll',sync,{passive:true});
 new ResizeObserver(sync).observe(box);
 cv.addEventListener('webglcontextlost',()=>{cancelAnimationFrame(raf);q('#home').classList.remove('wet')});
 q('#home').classList.add('wet');sea={sync,poke(v){pv+=v*2;wake()}};sync()
}
