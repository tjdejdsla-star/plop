/* 크게 보기에서 넘기고 견주기 (2026-12-26 "전 후 비교할 수 있게", "동일한 결과 리스트라면 옆으로 넘길 수 있게"). 앱 RViewerSet.swift 와 같은 규칙.
   viewOpen({…, set:[…]}) : set 은 같은 결과에 든 것들. 이어진 전·후는 넘길 때 한 장(kind 'pair')으로 친다. */
const PV={list:null,at:0,modes:new Map(),busy:false};
const PV_MODES=[['wipe','겹쳐 보기'],['side','나란히'],['before','전'],['after','후']];

/* 결과의 그림 칸(pics)과 카드의 사진 → 크게 보기에 넘길 것 */
function pvOne(x){
  if(x.photo) return {kind:'image',title:x.name,name:x.name+'.jpg',src:mediaSrc(x.photo),about:x};
  const name=x.word||x.name||'그림';
  if(x.kind==='page'&&/\.hwpx?$/i.test(x.save||'')&&/[?&]preview=html(&|$)/.test(x.url)){
    return {kind:'html',title:name,name:x.save,src:mediaSrc(x.url),thumb:mediaSrc(x.thumb),ratio:x.ratio,document:pvDocument(x.url,x.save)};
  }
  return {kind:{page:'html',video:'video'}[x.kind]||'image',title:x.name||name,name:(x.name||name)+(x.kind==='page'?'.html':''),src:mediaSrc(x.url),thumb:x.thumb?mediaSrc(x.thumb):'',word:x.word||'',ratio:x.ratio||0};
}
function pvSet(blocks){ return (blocks||[]).flatMap(b=>b.t==='pics'?(b.items||[]).filter(x=>x.url):(b.t==='cards'?b.items||[]:b.versus||[]).filter(x=>x.photo)).map(pvOne) }
/* 나란히 놓인 것들(보낸 사진, 답에 붙은 사진)은 놓인 자리에서 찾는다 */
const pvBeside=el=>[...el.parentNode.children].map(n=>n._view).filter(Boolean);
const pvName=o=>o.word?(o.title||'').replace(/(^|\s+)(전|후)$/,''):o.title||'';
function pvLeaves(set){
  const out=[];
  for(const o of set){
    const last=out[out.length-1];
    if(o.word==='후'&&o.kind==='image'&&last&&last.word==='전'&&last.kind==='image'&&pvName(last)===pvName(o))
      out[out.length-1]={kind:'pair',title:pvName(o)||'전후 비교',name:o.name,src:o.src,before:last,after:o};
    else out.push(o);
  }
  return out;
}
/* 열 것 하나를 받아 같은 결과의 줄에 세운다. 돌려주는 것이 처음 보일 장 */
function pvBegin(o){
  PV.list=null;PV.modes.clear();PV.busy=false;
  if(!o.set||o.set.length<2) return o;
  const list=pvLeaves(o.set.filter(x=>VK[x.kind]&&vwSafe(x)));
  // 같은 원본을 공유한 비교를 열어도 지금 본 화면에 맞춘다.
  const matches=x=>x&&x.src===o.src&&x.word===o.word&&x.title===o.title;
  let at=list.findIndex(x=>x.kind==='pair'?matches(x.before)||matches(x.after):matches(x));
  if(at<0)at=list.findIndex(x=>x.src===o.src||x.before&&x.before.src===o.src);
  if(at<0) return o;
  if(list.length>1) PV.list=list;
  PV.at=at;
  return list[at];
}
const pvFull=o=>['image','pair','video'].includes(o.kind)||!!PV.list;   // 그림은 옆 칸이 아니라 창 가득
const pvMode=o=>PV.modes.get(o)||(o.before.ratio&&o.after.ratio&&Math.abs(o.before.ratio/o.after.ratio-1)>=.08?'side':'wipe');
/* 저장할 때 쓸 하나: 전후에서는 지금 보는 쪽 */
// 한글 미리보기에서 저장할 때에도 작성한 문서를 받는다.
function pvDocument(url,name){
  const src=mediaSrc(url.replace(/([?&])preview=(1|html)(?=&|$)/,'$1download=1'));
  return vwPath(src)?{kind:'file',name,src}:null;
}
const pvNow=o=>o&&o.kind==='pair'?(pvMode(o)==='before'?o.before:o.after):o?.document||o;

/* 위 줄의 몇 번째, 전후 보는 법, 양옆 화살표 */
function pvDress(o){
  vwEl.querySelectorAll('.pv-seg,.pv-go,.pv-draft-pick').forEach(n=>n.remove());
  if(typeof o.pickDraft==='function'){
    const b=h('button','pv-draft-pick',`${o.draftIndex+1}번 고르기`);
    b.type='button';b.onclick=()=>{viewClose();o.pickDraft()};vwEl.append(b);
  }
  vwEl.querySelector('.vw-ct').textContent=PV.list?`${PV.at+1} / ${PV.list.length}`:'';
  vwEl.classList.toggle('dark',['image','pair','video'].includes(o.kind));
  if(o.kind==='pair'){
    const seg=h('div','pv-seg'); seg.setAttribute('role','radiogroup'); seg.setAttribute('aria-label','전후 보는 법');
    for(const [key,label] of PV_MODES){
      const b=h('button',null,label); b.type='button'; b.setAttribute('role','radio'); b.setAttribute('aria-checked',pvMode(o)===key);
      b.onclick=()=>{ haptic('select');PV.modes.set(o,key);vwFill(o) }; seg.append(b);
    }
    vwEl.append(seg);
  }
  if(PV.list) for(const [by,label,d] of [[-1,'앞의 것','M10 3.5 5.5 8 10 12.5'],[1,'다음 것','M6 3.5 10.5 8 6 12.5']]){
    const b=h('button','pv-go '+(by<0?'l':'r')); b.type='button'; b.setAttribute('aria-label',label); b.hidden=!PV.list[PV.at+by];
    b.append(rtIcon(d,18)); b.onclick=()=>pvStep(by); vwEl.append(b);
  }
}

/* 넘기기. 다음 장이 옆에서 따라 들어오고, 다 들어오면 그 장으로 바뀐다 */
function pvGhost(o){
  const g=h('div','pv-ghost'), add=(src,cls)=>{ const im=h('img',cls);im.alt='';im.src=src;g.append(im) };
  if(o.kind==='pair'){ g.classList.add('pair');add(o.after.src) } else if(o.kind==='image') add(o.src); else if(o.thumb) add(o.thumb);
  return g;
}
const PV_GAP=24;
function pvStep(by,from=0,ghost=null){
  const next=PV.list&&PV.list[PV.at+by], b=VW.body;
  if(!next||PV.busy) return false;
  const wide=b.clientWidth+PV_GAP, g=ghost||pvGhost(next), now=b.firstElementChild;
  if(!ghost) b.append(g);
  const land=()=>{ PV.at+=by;PV.busy=false;haptic('select');vwFill(next);if(next.kind==='image'||next.kind==='pair'){ b.append(g);g.style.transform='none';VW.came=()=>g.remove();setTimeout(()=>g.remove(),1500) } };
  if(reduce||!g.animate||!now){ land();return true }
  PV.busy=true;
  const how={duration:Math.max(140,280*(1-Math.abs(from)/wide)),easing:'cubic-bezier(.22,.8,.24,1)',fill:'forwards'};
  now.animate([{transform:`translateX(${from}px)`},{transform:`translateX(${-by*wide}px)`}],how);
  g.animate([{transform:`translateX(${from+by*wide}px)`},{transform:'none'}],how).finished.then(land,land);
  return true;
}
/* 손가락으로 옆으로 밀기. 키운 그림에서는 그림을 옮기는 손짓이라 여기까지 오지 않는다 */
function pvDrag(box){
  let dx=0, g=null, side=0;
  const back=()=>{ const gone=g;g=null;side=0;box.animate?.([{transform:`translateX(${dx}px)`},{transform:'none'}],{duration:200,easing:'ease-out'});box.style.transform='';gone?.remove();dx=0 };
  return {
    move(x){
      if(!PV.list||PV.busy) return;
      const by=x<0?1:-1, next=PV.list[PV.at+by];
      if(by!==side){ g?.remove();g=next?pvGhost(next):null;side=by;if(g) VW.body.append(g) }
      dx=next?x:x*.25;
      box.style.transform=`translateX(${dx}px)`;
      if(g) g.style.transform=`translateX(${dx+by*(VW.body.clientWidth+PV_GAP)}px)`;
    },
    end(speed){
      if(!side) return;
      if(g&&(Math.abs(dx)>Math.min(120,VW.body.clientWidth*.22)||Math.abs(speed)>.45&&Math.sign(speed)===Math.sign(dx))){ const held=g, by=side;g=null;side=0;pvStep(by,dx,held);dx=0 } else back();
    }
  };
}
/* 트랙패드로 옆으로 쓸기. 한 번 쓸면 한 장 */
let pvSum=0, pvRest=0;
function pvWheel(e){
  if(!PV.list||e.ctrlKey||Math.abs(e.deltaX)<=Math.abs(e.deltaY)) return false;
  const now=performance.now(); e.preventDefault();
  if(now<pvRest){ pvRest=Math.max(pvRest,now+90);return true }
  pvSum+=e.deltaX;
  if(Math.abs(pvSum)>60){ pvStep(pvSum>0?1:-1);pvSum=0;pvRest=now+420 }
  return true;
}
document.addEventListener('keydown',e=>{
  if(!vwOn||!PV.list||e.metaKey||e.ctrlKey||e.altKey||e.shiftKey||!/^Arrow(Left|Right)$/.test(e.key)||e.composedPath()[0].matches?.('.pv-hand')) return;
  e.preventDefault();e.stopImmediatePropagation();pvStep(e.key==='ArrowLeft'?-1:1);
},true);

/* 전후 한 장. 겹쳐 보기는 가운데 손잡이를 밀면 전과 후가 갈린다 */
VK.pair=function(o,b,tok){
  const mode=pvMode(o);
  if(mode==='before'||mode==='after') return VK.image(o[mode],b,tok);
  const box=h('div','pv-pair '+mode), pics=['before','after'].map(k=>{ const im=h('img');im.alt=o[k].word;im.draggable=false;return im });
  vwBusy(true); b.append(box);
  Promise.all(pics.map((im,i)=>new Promise((ok,no)=>{ im.onload=ok;im.onerror=no;im.src=[o.before,o.after][i].src }))).then(()=>{
    if(tok!==VW.tok) return;
    vwBusy(false);
    const lay=mode==='wipe'?pvWipe(box,pics):pvSide(box,pics,o);
    lay();VW.fit=lay;vwCame();
  },()=>vwFail(tok,'그림을 불러오지 못했어요'));
};
const pvRatio=im=>Math.min(8,Math.max(.12,im.naturalWidth/(im.naturalHeight||1)));
function pvWipe(box,[before,after]){
  const pic=h('div','pv-wipe'), cut=h('div','pv-cut'), hand=h('div','pv-hand'), names=h('div','pv-names');
  let at=.5;
  names.append(h('b',null,'전'),h('b',null,'후')); cut.append(before);
  hand.tabIndex=0; hand.setAttribute('role','slider'); hand.setAttribute('aria-label','전후 손잡이'); hand.setAttribute('aria-valuemin','0'); hand.setAttribute('aria-valuemax','100');
  hand.append(rtIcon('M5.5 4.5 2 8l3.5 3.5M10.5 4.5 14 8l-3.5 3.5',18));
  pic.append(after,cut,hand); box.append(names,pic);
  const put=v=>{ at=clamp(v,.03,.97);pic.style.setProperty('--at',at*100+'%');hand.setAttribute('aria-valuenow',Math.round(at*100)) };
  const follow=e=>{ const r=pic.getBoundingClientRect();put((e.clientX-r.left)/r.width) };
  /* 마우스는 그림 어디서나 끌고, 손가락은 손잡이만(나머지 자리는 넘기기) */
  let held=null, sx=0, st=0, drag=pvDrag(box);
  box.addEventListener('wheel',pvWheel,{passive:false});
  box.addEventListener('pointerdown',e=>{
    if(e.button||held!=null) return;
    const near=Math.abs(e.clientX-hand.getBoundingClientRect().left-hand.offsetWidth/2)<34;
    held=e.pointerId;sx=e.clientX;st=performance.now();box.dataset.on=near||e.pointerType==='mouse'||!PV.list?'cut':'page';
    try{ box.setPointerCapture(held) }catch(_){}
    if(box.dataset.on==='cut') follow(e);
  });
  box.addEventListener('pointermove',e=>{ if(e.pointerId!==held) return;if(box.dataset.on==='cut') follow(e);else drag.move(e.clientX-sx) });
  const up=e=>{ if(e.pointerId!==held) return;held=null;if(box.dataset.on==='page') drag.end((e.clientX-sx)/Math.max(1,performance.now()-st));delete box.dataset.on };
  box.addEventListener('pointerup',up);box.addEventListener('pointercancel',up);
  hand.addEventListener('keydown',e=>{ const by={ArrowLeft:-.05,ArrowRight:.05}[e.key];if(by){ e.preventDefault();e.stopPropagation();put(at+by) } });
  put(at);
  return ()=>{ const r=pvRatio(after), w=Math.min(box.clientWidth-2*parseFloat(getComputedStyle(box).paddingLeft),(box.clientHeight-parseFloat(getComputedStyle(box).paddingTop)-parseFloat(getComputedStyle(box).paddingBottom)-28)*r);
    pic.style.width=names.style.width=w+'px';pic.style.height=w/r+'px' };
}
/* 나란히와 위아래 가운데 그림이 더 크게 보이는 쪽 */
function pvSide(box,pics,o){
  const cells=pics.map((im,i)=>{ const c=h('button','pv-cell'), key=['before','after'][i];c.type='button';c.append(h('b',null,['전','후'][i]),im);
    c.setAttribute('aria-label',['전','후'][i]+' 크게 보기');c.onclick=()=>{ if(moved) return;haptic('light');PV.modes.set(o,key);vwFill(o) };return c });
  let sx=0, st=0, on=false, moved=false, drag=pvDrag(box);
  box.append(...cells);
  box.addEventListener('wheel',pvWheel,{passive:false});
  box.addEventListener('pointerdown',e=>{ if(e.button) return;on=true;moved=false;sx=e.clientX;st=performance.now() });
  box.addEventListener('pointermove',e=>{ if(!on||e.pointerType==='mouse') return;if(!moved&&Math.abs(e.clientX-sx)>10){ moved=true;try{ box.setPointerCapture(e.pointerId) }catch(_){} } if(moved) drag.move(e.clientX-sx) });
  const up=e=>{ if(!on) return;on=false;if(moved) drag.end((e.clientX-sx)/Math.max(1,performance.now()-st)) };
  box.addEventListener('pointerup',up);box.addEventListener('pointercancel',up);
  return ()=>{ const s=getComputedStyle(box), W=box.clientWidth-parseFloat(s.paddingLeft)*2, H=box.clientHeight-parseFloat(s.paddingTop)-parseFloat(s.paddingBottom), [a,z]=pics.map(pvRatio), gap=16, head=28;
    const high=Math.min(H-head,(W-gap)/(a+z)), broad=Math.min(W,(H-gap-head*2)/(1/a+1/z)), row=high*high*(a+z)>=broad*broad*(1/a+1/z);
    box.classList.toggle('col',!row);
    [a,z].forEach((r,i)=>{ pics[i].style.width=(row?high*r:broad)+'px';pics[i].style.height=(row?high:broad/r)+'px' }) };
}
