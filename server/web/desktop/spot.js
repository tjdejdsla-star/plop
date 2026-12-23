/* 밝혀 주기: 지금 할 곳만 밝게 두고 나머지는 어둡게. 하면 저절로 다음으로 가고, 밝은 곳 밖은 언제든 그냥 쓸 수 있다.
   steps 한 칸: at 밝힐 곳, say 한 줄, done 됐는지, ok 단추 이름(볼 것만 있을 때), give [이름, 할 일] */
const light=(()=>{
 let box=null,hole,tip,list=[],i=0,raf=0,seen='',after=null,lost=0,since=0,held=false;
 const step=()=>list[i];
 function show(steps,end){
  stop(false);list=steps.filter(Boolean);i=0;after=end||null;if(!list.length)return;
  box=doc.createElement('div');box.className='plop-spot';box.setAttribute('popover','manual');
  box.innerHTML='<div class="spot-hole"></div><div class="spot-tip" role="status"></div>';
  doc.body.appendChild(box);try{box.showPopover()}catch(_){}
  hole=box.firstChild;tip=box.lastChild;
  tip.addEventListener('click',e=>{const b=e.target.closest('button');if(!b)return;b.dataset.k==='give'?step()?.give[1]():next()});
  paint();loop()
 }
 function paint(){
  const s=step();lost=0;held=false;since=performance.now();seen='';
  tip.hidden=!s.say;tip.innerHTML=`<span>${esc(s.say)}</span>${s.give?`<button type="button" data-k="give">${esc(s.give[0])}</button>`:''}${s.ok?`<button type="button" class="dk" data-k="ok">${esc(s.ok)}</button>`:''}${list.length>1?`<small>${i+1}/${list.length}</small>`:''}`;
  s.start?.()
 }
 function next(){if(++i<list.length)paint();else stop(true)}
 function loop(){
  if(!box)return;raf=requestAnimationFrame(loop);
  const s=step();let el=null;try{if(s.done?.()){next();return}el=s.at()}catch(_){}
  const r=el?.isConnected&&el.getClientRects().length?el.getBoundingClientRect():null;
  if(!r){if(++lost>150)stop(false);return}
  /* 화면이 다시 그려져 밀려나면 다시 데려온다. 사람이 굴리기 시작하면 두고 */
  const c=!held&&scroller(el);
  if(c){const cr=c.getBoundingClientRect();if(r.bottom>cr.bottom-12||r.top<cr.top+12){const was=c.scrollTop;el.scrollIntoView({block:'center',behavior:'instant'});if(c.scrollTop!==was)return}}
  lost=0;if(s.life&&performance.now()-since>s.life){next();return}
  const p=s.pad??6,z=box.getBoundingClientRect().width/innerWidth||1;
  const x=Math.max(4,r.left/z-p),y=Math.max(4,r.top/z-p),w=Math.min(innerWidth/z-8,r.width/z+p*2),h=Math.min(innerHeight/z-8,r.height/z+p*2),sig=[x,y,w,h].map(Math.round).join();
  if(sig===seen)return;const first=!seen;seen=sig;
  if(first&&!box.dataset.on)hole.style.transition='none';
  Object.assign(hole.style,{left:x+'px',top:y+'px',width:w+'px',height:h+'px',borderRadius:(s.round??Math.min(14,(parseFloat(getComputedStyle(el).borderRadius)||8)+p))+'px'});
  const tw=tip.offsetWidth,th=tip.offsetHeight,W=innerWidth/z,H=innerHeight/z,mid=clamp(12,x+w/2-tw/2,W-tw-12);
  let tx=mid,ty=y+h+12;
  if(ty+th>H-12){ty=y-th-12;if(ty<12){ty=clamp(12,y+h/2-th/2,H-th-12);tx=x+w+12+tw<W-12?x+w+12:Math.max(12,x-tw-12)}}
  if(!box.dataset.on)tip.style.transition='none';
  tip.style.left=Math.round(tx)+'px';tip.style.top=Math.round(ty)+'px';
  if(!box.dataset.on){void tip.offsetWidth;hole.style.transition=tip.style.transition='';box.dataset.on='1'}
 }
 function stop(finished){
  if(!box)return;const old=box,cb=after;cancelAnimationFrame(raf);box=null;after=null;list=[];
  delete old.dataset.on;old.dataset.off='1';setTimeout(()=>old.remove(),220);cb?.(finished)
 }
 /* 밝은 곳 밖을 누르면 안내만 걷힌다. 누른 것은 그대로 눌린다 */
 addEventListener('pointerdown',e=>{
  if(!box||box.contains(e.target))return;const r=hole.getBoundingClientRect();
  if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)stop(false)
 },true);
 for(const k of ['wheel','touchmove'])addEventListener(k,()=>{held=true},{passive:true,capture:true});
 addEventListener('keydown',e=>{if(box&&e.key==='Escape'){e.preventDefault();e.stopImmediatePropagation();stop(false)}},true);
 return {show,stop,on:()=>!!box}
})();
const scroller=e=>{for(e=e.parentElement;e&&e!==doc.body;e=e.parentElement)if(e.scrollHeight>e.clientHeight+4&&/auto|scroll/.test(getComputedStyle(e).overflowY))return e;return null};
/* 설정의 한 줄: 이름으로 찾는다 */
const setRow=name=>{const w=doc.getElementById('wdS');if(!w||w.hidden)return null;const of=r=>(r.querySelector('.s3n b,.s3uhd b')||r).textContent.trim();
 if(name==='권한 단계')return w.querySelector('.s3lvs');if(name==='손쉬운 사용')name=macpName('accessibility');const rows=[...w.querySelectorAll('.s3r,.s3ux')];if(!rows.some(r=>of(r)===name))name=tl(name);return rows.find(r=>of(r)===name)||rows.find(r=>of(r).length>1&&(of(r).includes(name)||name.includes(of(r))))||[...w.querySelectorAll('.s3t,.s3th')].find(t=>t.textContent.trim().includes(name))?.nextElementSibling||null};
/* 설정 찾기에서 고른 것은 그 줄만 밝힌다 */
sfFlash=function(name){
 if(!name||SG3.some(g=>g[1]===name))return;let n=0;
 (function go(){const r=setRow(name);if(!r){if(++n<10){if(n===3&&!s3More){s3More=true;redrawSettings()}setTimeout(go,120)}return}
  r.scrollIntoView({block:'center',behavior:'instant'});light.show([{at:()=>setRow(name),say:'',pad:2,round:12,life:2200}])})()
};
/* 처음 한 번: 적기, 보내기. 보내는 순간 걷어서 물방울의 답이나 폴더 고르기를 가리지 않고, 일이 되어 제 줄이 생기면 그때 그 줄을 밝힌다 */
const lastSaid=()=>+asList(D.talk).filter(t=>t.role==='me').at(-1)?.id||0;
function firstTour(){
 if(!isHome())goHome(false);
 const before=new Set(ids().map(t=>t.id)),was=lastSaid(),fresh=()=>ids().find(t=>!before.has(t.id)),sent=()=>X.pending.size>0||lastSaid()!==was||!!fresh(),entry=q('#entry');
 const example=tl('이번 주 소식 찾아서 정리해 줘');
 const watch=(n=0)=>{const t=fresh();if(!t){if(n<200)setTimeout(watch,300,n+1);return}
  if(isHome())light.show([{at:()=>q(`#home-flow [data-focus="flow${t.id}"]`),say:'맡긴 일은 여기서 진행돼요. 누르면 열려요',ok:'알겠어요',done:()=>!isHome()}])};
 light.show([
  {at:()=>q('#composer'),say:'시킬 일을 적어요',pad:4,round:22,start:()=>entry.focus({preventScroll:true}),done:()=>entry.value.trim().length>3||sent(),
   give:['예시로 해 보기',()=>{entry.value=example;entry.dispatchEvent(new Event('input',{bubbles:true,composed:true}));entry.focus()}]},
  {at:()=>q('#composer .send'),say:'보내요',round:99,done:sent}
 ],done=>{if(done)watch()})
}
/* 첫 설정(web/welcome)을 마치고 아직 아무것도 안 맡긴 사람: 간단히 보기로 시작하고, 위의 안내를 한 번만 저절로 보여 준다 */
let greeted=false;
function greet(){
 const F=D.firstrun;if(greeted||!F||F.show||!X.on||X.waiting)return;
 greeted=true;if(ids().length||!asList(F.todo).some(t=>t.id==='send'&&!t.done))return;
 try{if(!localStorage.getItem('plopView'))setView('simple')}catch{}
 if(!F.no_ai&&!read('tour',0)){write('tour',1);setTimeout(()=>{if(!lastSaid())firstTour()},900)}
}
