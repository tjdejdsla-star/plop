/* 도표 (graph-1226, 서버 graph.py). 값을 읽고 모양을 고르고 자리(0~1)를 정하는 것은 서버가 하고, 여기서는 받은 자리에 놓기만 한다.
   이름이 서로 겹치면 덜 중요한 것을 숨기고, 짚으면 그 값을 도표 위에 적는다. 받은 것은 모두 글로만 넣는다. */
const GR={rows:grRows,columns:grColumns,line:grLine,scatter:grScatter,grid:grGrid,share:grShare,multi:grMulti};
const grPct=v=>(Math.round(v*1e4)/100)+'%';
const grTone=(n,t)=>{ n.classList.add('t'+Math.max(0,Math.min(5,t|0))); return n };
function grAt(n,at){ for(const k in at) n.style[k]=grPct(at[k]); return n }

/* 도표 하나. 표로도 볼 수 있어야 하는 것은 아래에 바꾸는 글이 붙는다 */
function grChart(g,rows){
  const box=h('div','rt-ch gr'), body=h('div','gr-b');
  box.append(body); grFill(body,g);
  if(!g.table||!rows||!rows.length) return box;
  const b=h('button','gr-sw','표로 보기'); let paper=null; b.type='button'; b.setAttribute('aria-pressed','false');
  b.addEventListener('pointerdown',mediaStop);
  b.onclick=e=>{
    e.stopPropagation(); const on=!paper||paper.hidden;
    if(!paper){ paper=h('div','gr-tb'); blocksInto(paper,[{t:'table',rows}]); paper.querySelectorAll('.md-tw').forEach(rtSwipe); if(g.note) paper.append(h('p','gr-note',g.note)); body.after(paper) }
    paper.hidden=!on; body.hidden=on; b.textContent=on?'도표로 보기':'표로 보기'; b.setAttribute('aria-pressed',on); mirSoon(200);
  };
  box.append(b); return box;
}
function grFill(body,g){
  if(g.title||g.unit&&g.kind==='columns'&&!g.joined){ const cap=h('div','rt-cap'); cap.append(h('span',null,g.title||'')); if(g.unit&&g.kind==='columns'&&!g.joined) cap.append(h('b',null,g.unit)); body.append(cap) }
  body.append(GR[g.kind](g));
  if(g.legend||g.limit) body.append(grLegend(g,body));
}
function grLegend(g,body){
  const row=h('div','gr-lg'), line=g.kind==='line';
  (g.legend||[]).forEach((x,i)=>{
    const it=h(line?'button':'span',null,x.name); grTone(it,x.tone); row.append(it);
    if(!line) return;
    it.type='button'; it.classList.add('ln'); it.setAttribute('aria-pressed','false'); it.addEventListener('pointerdown',mediaStop);
    it.onclick=e=>{ e.stopPropagation(); const on=it.getAttribute('aria-pressed')!=='true'; row.querySelectorAll('button').forEach(b=>b.setAttribute('aria-pressed',on&&b===it)); body.classList.toggle('gr-one',on); body.querySelectorAll('[data-line]').forEach(n=>n.classList.toggle('on',on&&+n.dataset.line===i)); mirSoon(200) };
  });
  if(g.limit) row.append(h('span','lm',g.limit.text));
  return row;
}

/* 이름과 값이 서로 겹치지 않게. 앞에 온 것이 먼저 자리를 갖고, 못 앉은 것은 숨긴다 */
function grWatch(el,fit){ let was=''; new ResizeObserver(()=>{ const now=el.clientWidth+'x'+el.clientHeight; if(!el.clientWidth||now===was) return; was=now; fit() }).observe(el); document.fonts?.ready?.then(()=>{ if(el.clientWidth) fit() }); return el }
function grAxis(row){   // 가로 눈금: 고르게 놓인 이름은 몇 칸마다 하나씩, 아니면 앞에서부터 들어가는 만큼
  const all=[...row.children], W=row.clientWidth, box=all.map(n=>{ const w=n.offsetWidth, c=n._p*W; return [Math.max(0,Math.min(W-w,c-w/2)),w] });
  const even=!row._loose; let step=1;
  const clash=k=>{ let end=-9; for(let i=0;i<all.length;i+=k){ if(box[i][0]<end+7) return true; end=box[i][0]+box[i][1] } return false };
  if(even) while(step<all.length&&clash(step)) step++;
  let end=-9;
  all.forEach((n,i)=>{ const on=even?i%step===0:box[i][0]>=end+7; if(on) end=box[i][0]+box[i][1]; n.style.left=box[i][0]+'px'; n.style.visibility=on?'':'hidden' });
}
function grSeat(plot,labels,dots){   // 값 글: [글, 가로, 세로, 위로?]
  const W=plot.clientWidth, H=plot.clientHeight, taken=[];
  const size=labels.map(([n])=>[n.offsetWidth,n.offsetHeight]);
  labels.forEach(([n,x,y,up],i)=>{
    const [w,t]=size[i], px=x*W, py=(1-y)*H, L=Math.max(0,Math.min(W-w,px-w/2));
    let seat=null;
    for(const side of [up,!up]){
      const T=side?py-t-7:py+7, r=[L,T,L+w,T+t];
      if(T<-26||T+t>H+4||taken.some(o=>r[0]<o[2]+4&&o[0]<r[2]+4&&r[1]<o[3]&&o[1]<r[3])||dots&&dots.some(([a,b],k)=>k!==n._i&&a*W>r[0]-4&&a*W<r[2]+4&&(1-b)*H>r[1]-3&&(1-b)*H<r[3]+3)) continue;
      seat=r; break;
    }
    if(seat){ taken.push(seat); n.style.left=seat[0]+'px'; n.style.top=seat[1]+'px' }
    n.style.visibility=seat?'':'hidden';
  });
}
/* 짚기. 손가락은 떼어도 남고 다른 데를 누르면 사라진다 */
function grPick(area,frame,find,show){
  const tip=h('div','gr-say'); tip.setAttribute('aria-hidden','true'); frame.append(tip); let was=-1;
  const go=i=>{ if(i===was) return; was=i; const t=show(i); tip.textContent=t||''; tip.classList.toggle('on',!!t); mirSoon(200) };
  const at=e=>{ const r=area.getBoundingClientRect(); if(r.width) go(find((e.clientX-r.left)/r.width,(e.clientY-r.top)/r.height,r)) };
  const away=e=>{ if(!frame.isConnected||!e.composedPath().includes(area)){ go(-1); document.removeEventListener('pointerdown',away,true) } };
  area.addEventListener('pointermove',at);
  area.addEventListener('pointerdown',e=>{ e.stopPropagation(); at(e); if(e.pointerType!=='mouse') document.addEventListener('pointerdown',away,true) });
  area.addEventListener('pointerleave',e=>{ if(e.pointerType==='mouse') go(-1) });
}

/* 눈금이 있는 자리: 왼쪽 눈금 글, 그림, 아래 이름 */
function grFrame(g,names,cls){
  const f=h('div','gr-f'+(cls?' '+cls:'')), y=h('div','gr-y'), plot=h('div','gr-p'), x=h('div','gr-x');
  f.setAttribute('role','img'); f.setAttribute('aria-label',g.alt||g.title||'도표');
  for(const t of g.ticks||[]){ y.append(grAt(h('span',null,t.text),{bottom:t.p})); plot.append(grAt(h('i','gr-g'),{bottom:t.p})) }
  y.append(...(g.ticks||[]).map(t=>h('u',null,t.text)));   // 칸의 너비를 재는 글(보이지 않음)
  if(g.zero!=null) plot.append(grAt(h('i','gr-g zero'),{bottom:g.zero}));
  for(const [p,t] of names){ const n=h('span',null,t); n._p=p; x.append(n) }
  f.append(y,plot,x); return {f,plot,x};
}
function grLimit(plot,g){ if(g.limit) plot.append(grAt(h('i','gr-g limit'),{bottom:g.limit.p})) }
function grColumns(g){
  const n=g.cols.length, names=g.cols.map((c,i)=>[g.joined?i/n:(i+.5)/n,c.name]); if(g.end!=null) names.push([1,g.end]);
  const {f,plot,x}=grFrame(g,names,g.joined?'gr-hist':''), row=h('div','gr-cs'), labels=[];
  const cols=g.cols.map((c,i)=>{
    const one=h('div','gr-c'); let top=0, low=1;
    c.bars.forEach(([a,b,t],k)=>{ one.append(grTone(grAt(h('i',k===c.bars.length-1?'end':''),{bottom:a,height:b-a}),t)); top=Math.max(top,b); low=Math.min(low,a) });
    if(c.text){ const down=g.zero!=null&&top<=g.zero&&low<g.zero, v=h('span','gr-v',c.text); plot.append(v); labels.push([v,(i+.5)/n,down?low:top,!down]) }
    row.append(one); return one;
  });
  labels.sort((a,b)=>b[2]-a[2]); plot.prepend(row); grLimit(plot,g);
  grPick(plot,f,p=>Math.max(0,Math.min(n-1,Math.floor(p*n))),i=>{ row.classList.toggle('pick',i>=0); cols.forEach((c,k)=>c.classList.toggle('on',k===i)); return g.say[i] });
  return grWatch(f,()=>{ grAxis(x); grSeat(plot,labels) });
}
function grLine(g,small){
  const n=g.x.length, at=i=>g.xs?g.xs[i]:n>1?i/(n-1):.5, {f,plot,x}=grFrame(g,g.x.map((t,i)=>[at(i),t]),small?'gr-small':''); x._loose=!!g.xs;
  const s=rtSvg('svg',{viewBox:'0 0 100 100',preserveAspectRatio:'none','aria-hidden':'true'}), labels=[], dots=[];
  const dot=(i,k,cls)=>{ const p=g.lines[k].pts[i], d=grTone(grAt(h('i','gr-d'+(cls||'')),{left:at(i),bottom:p}),g.lines[k].tone); d.dataset.line=k; return d };
  g.lines.forEach((l,k)=>{
    let d='', open=false;
    l.pts.forEach((p,i)=>{ if(p==null){ open=false; return }
      const lone=!open&&l.pts[i+1]==null; d+=(open?'L':'M')+(at(i)*100).toFixed(2)+' '+((1-p)*100).toFixed(2); open=true; if(lone) dots.push(dot(i,k,' lone')) });
    const path=grTone(rtSvg('path',{d,'vector-effect':'non-scaling-stroke'}),l.tone); path.dataset.line=k; s.prepend(path);
  });
  plot.append(s,...dots);
  for(const o of g.notes){ const v=h('span','gr-v',o.text); plot.append(dot(o.i,o.line),v); labels.push([v,at(o.i),g.lines[o.line].pts[o.i],o.up]) }
  grLimit(plot,g);
  const rule=h('i','gr-at'), marks=h('div','gr-ms'); plot.append(rule,marks);
  const spots=g.x.map((_,i)=>at(i));
  grPick(plot,f,p=>spots.reduce((b,v,i)=>Math.abs(v-p)<Math.abs(spots[b]-p)?i:b,0),i=>{
    rule.classList.toggle('on',i>=0); marks.textContent=''; if(i<0) return '';
    grAt(rule,{left:at(i)}); g.lines.forEach((l,k)=>{ if(l.pts[i]!=null) marks.append(dot(i,k)) }); return g.say[i];
  });
  return grWatch(f,()=>{ grAxis(x); grSeat(plot,labels) });
}
function grScatter(g){
  const {f,plot,x}=grFrame(g,g.xticks.map(t=>[t.p,t.text]),'gr-pts'), dots=g.pts.map(([a,b,,t])=>grTone(grAt(h('i','gr-d'),{left:a,bottom:b}),t));
  const labels=g.show.map(i=>{ const [a,b,name]=g.pts[i], v=h('span','gr-v name',name); v._i=i; return name?[v,a,b,true]:null }).filter(Boolean);
  if(dots.length>60) plot.classList.add('gr-lots');
  for(const t of g.xticks) plot.prepend(grAt(h('i','gr-g up'),{left:t.p}));
  plot.append(...dots,...labels.map(l=>l[0]));
  grPick(plot,f,(p,q,r)=>{ let best=-1, near=28*28; g.pts.forEach(([a,b],i)=>{ const d=((a-p)*r.width)**2+((1-b-q)*r.height)**2; if(d<near){ near=d; best=i } }); return best },i=>{ dots.forEach((d,k)=>d.classList.toggle('on',k===i)); return g.say[i] });
  const box=h('div'); box.append(h('div','gr-yn',g.yname),grWatch(f,()=>{ grAxis(x); grSeat(plot,labels,g.pts) }),h('div','gr-xn',g.xname));
  return box;
}

/* 가로로 눕는 막대: 이름, 막대, 값. 좁으면 이름과 값이 막대 위로 올라간다 */
function grRows(g){
  const box=h('div','gr-r'+(g.rows.some(r=>r.lanes.length>1)?' gr-two':'')); box.setAttribute('role','list');
  const track=(l)=>{
    const t=h('span','gr-t');
    if(g.zero!=null) t.append(grAt(h('i','gr-z'),{left:g.zero}));
    l.bars.forEach(([a,b,tone],k)=>t.append(grTone(grAt(h('i','gr-bar'+(k===l.bars.length-1?' end':'')),{left:a,width:b-a}),tone)));
    (l.dots||[]).forEach(([p,tone])=>t.append(grTone(grAt(h('i','gr-d'),{left:p}),tone)));
    if(g.limit) t.append(grAt(h('i','gr-z limit'),{left:g.limit.p}));
    return t;
  };
  const rows=g.rows.map(r=>{
    const it=h('div','gr-row'), nm=h('span','gr-n',r.name); it.setAttribute('role','listitem'); if(r.sub) nm.append(h('small',null,r.sub));
    it.append(nm); r.lanes.forEach(l=>{ const one=h('div','gr-l'); one.append(track(l),h('span','gr-w',l.text)); it.append(one) }); return it;
  });
  const put=k=>box.append(...rows.slice(box.querySelectorAll('.gr-row').length,k));
  put(g.fold||rows.length);
  if(g.marks){
    const x=h('div','gr-x'), line=h('div','gr-ax');
    for(const m of g.marks){ const n=h('span',null,m.text); n._p=m.p; x.append(n) }
    x._loose=true; line.append(x); box.append(line); grWatch(x,()=>grAxis(x));
  }
  if(g.fold&&rows.length>g.fold){
    const b=h('button','gr-more'), say=()=>{ b.textContent=(rows.length-shown)+'개 더 보기' }; let shown=g.fold; b.type='button'; say();
    b.addEventListener('pointerdown',mediaStop);
    b.onclick=e=>{ e.stopPropagation(); const from=shown; shown=Math.min(rows.length,shown+50); rows[from-1].after(...rows.slice(from,shown)); shown<rows.length?say():b.remove(); mirSoon(200) };
    box.append(b);
  }
  return box;
}
function grShare(g){
  const box=h('div','gr-s'), bar=h('div','gr-sb'), list=h('div','gr-sl'); bar.setAttribute('role','img'); bar.setAttribute('aria-label',g.alt||'');
  const segs=g.parts.map(p=>{ const i=grTone(h('i'),p.tone); i.style.flexGrow=Math.max(p.f,.004); bar.append(i); return i });
  g.parts.forEach((p,k)=>{ const it=grTone(h('div','gr-si'),p.tone); it.append(h('span',null,p.name),h('b',null,p.text)); list.append(it);
    const on=v=>()=>{ bar.classList.toggle('pick',v); segs.forEach((s,i)=>s.classList.toggle('on',v&&i===k)) }; it.addEventListener('pointerenter',on(true)); it.addEventListener('pointerleave',on(false)) });
  box.append(bar,list); return box;
}
function grGrid(g){
  const wrap=h('div','gr-f gr-gw'), sc=h('div','gr-gs'), box=h('div','gr-gd'+(g.words?' gr-words':'')), n=g.cols.length, cells=[];
  wrap.setAttribute('role','img'); wrap.setAttribute('aria-label',g.alt||'');
  box.style.gridTemplateColumns='auto repeat('+n+',minmax('+(g.words?34:n>16?11:16)+'px,1fr))';
  const x=h('div','gr-x'); g.cols.forEach((t,i)=>{ const s=h('span',null,t); s._p=(i+.5)/n; x.append(s) });
  g.rows.forEach((r,i)=>{ box.append(h('span','gr-n',r.name)); r.cells.forEach(([v,t],k)=>{ const c=h('i','gr-q'+(v==null?' none':v>.575?' deep':v>.395?' mid':'')); if(v!=null) c.style.setProperty('--v',grPct(.07+v*.86)); if(g.words) c.textContent=t; c._at=[i,k]; cells.push(c); box.append(c) }) });
  box.append(h('span'),x); sc.append(box); wrap.append(sc); rtSwipe(sc);
  const pick=e=>{ const c=e.composedPath()[0]; return c&&c._at?cells.indexOf(c):-1 };
  const tip=h('div','gr-say'); wrap.append(tip); let was=-1;
  const go=i=>{ if(i===was) return; cells[was]?.classList.remove('on'); was=i; cells[i]?.classList.add('on'); const a=cells[i]?._at; tip.textContent=a?g.say[a[0]][a[1]]:''; tip.classList.toggle('on',!!a); mirSoon(200) };
  const away=e=>{ if(!wrap.isConnected||!e.composedPath().includes(box)){ go(-1); document.removeEventListener('pointerdown',away,true) } };
  box.addEventListener('pointermove',e=>{ if(e.pointerType==='mouse') go(pick(e)) });
  box.addEventListener('pointerdown',e=>{ e.stopPropagation(); go(pick(e)); if(e.pointerType!=='mouse') document.addEventListener('pointerdown',away,true) });
  box.addEventListener('pointerleave',e=>{ if(e.pointerType==='mouse') go(-1) });
  grWatch(x,()=>grAxis(x)); return wrap;
}
function grMulti(g){
  const box=h('div','gr-m');
  for(const c of g.charts){ const one=h('div'); one.append(h('div','gr-mt',c.title||''),grLine(c,true)); box.append(one) }
  return box;
}
