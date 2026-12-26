/* 한눈에 도식 (본체 rich/glance). AI 는 내용만 적고 생김새는 여기 하나뿐이다. 칸마다 옅은 면, 짚을 것 하나만 얇은 테두리.
   글은 HTML 로 놓아 고르고 읽을 수 있고, 면과 선과 화살표는 놓인 자리를 재어 뒤에 SVG 로 그린다. 받은 것은 모두 글로만 넣는다.
   결과를 문서로 열 때도 이 파일을 그대로 쓰므로(본체 result/page.rs) 다른 조각의 함수를 부르지 않는다. */
const glance=(()=>{
  const WIDE=480, SVG='http://www.w3.org/2000/svg';
  const names=c=>c.split(' ').filter(Boolean).map(x=>'gl-'+x).join(' ');
  const el=(c,...kids)=>{ const n=document.createElement('div'); n.className=names(c); for(const k of kids.flat()) if(k!=null&&k!=='') n.append(k); return n };
  const word=(c,text)=>{ if(text==null||text==='') return null; const n=document.createElement('span'); n.className=names(c); n.textContent=text; return n };
  const both=(name,sub)=>[word('n',name),word('s',sub)];
  const vars=(n,o)=>{ for(const k in o) n.style.setProperty(k,o[k]); return n };
  /* 칸 하나. tone: 보통 '', 더 진한 면 now, 짚을 것 key */
  const cell=(tone,c,...kids)=>{ const n=el('cell '+c+(tone==='key'?' key':''),...kids); n._tone=tone; return n };
  const tone=(x,rest='')=>x.key?'key':rest;
  const dot=(state,c='')=>{ const n=el('dot '+c); n._dot=state; return n };
  const panel=(c,...kids)=>el('panel '+c,...kids);
  const max=(list,f)=>Math.max(0,...list.map(f));

  /* ---- 종류마다 놓기. f 는 { wide, width, link: 이을 칸들 } */
  const DRAW={
    change(g,f){
      return el('change',head('전','후'),g.rows.map(r=>{
        const was=cell('','was',both(r.was,r.wasSub)), now=cell(tone(r,'now'),'now',both(r.now,r.nowSub));
        f.link.push([was,now,'right']); return el('row',word('cap',[r.of,r.ofSub].filter(Boolean).join(', ')),was,now);
      }));
    },
    compare(g,f){
      return el('compare',head(...g.cols),g.rows.map(r=>{
        const side=k=>[r[k],r[k+'Sub']];
        if(f.wide) return el('row',word('name',r.name),cell('','',both(...side('a'))),cell(tone(r,'now'),'',both(...side('b'))));
        const line=(k,i)=>el('side',word('cap',g.cols[i]),el('',both(...side(k))));
        return cell(tone(r),'',word('name',r.name),line('a',0),line('b',1));
      }));
    },
    can(g){
      const col=(mark,name,items)=>cell(mark==='yes'?'now':'','',word('name',name),items.map(t=>{ const i=el('mark'); i._mark=mark; return el('item',i,word('',t)) }));
      return el('can',col('yes','되는 것',g.yes),col('no','안 되는 것',g.no));
    },
    share(g){
      const sum=g.rows.reduce((n,r)=>n+r.value,0)||1, bar=el('bar'), list=el('list'); let step=0;
      for(const r of g.rows){
        const t=r.key?'t0':'t'+Math.min(4,++step), bit=vars(el('bit '+t),{'flex-grow':r.value});
        bar.append(bit); list.append(el('row'+(r.key?' key':''),el('chip '+t),el('',both(r.name,r.sub)),word('v',r.text),word('s',r.text.trim().endsWith('%')?'':Math.round(r.value/sum*100)+'%')||el('')));
      }
      return panel('share',bar,list);
    },
    number(g){
      return el('number',g.rows.map(r=>el('row'+(r.key?' key':''),el('label',both(r.name,r.sub)),word('v',r.text),vars(el('track',el('fill')),{'--v':r.value/g.max*100+'%'}))));
    },
    gain(g){
      const at=v=>v/g.max;
      return panel('gain',g.rows.map(r=>{
        const line=el('line',dot('was'),dot('end'),word('v0',r.wasText),word('v1',r.nowText)); line._gain=[at(r.was),at(r.now)];
        return el('row'+(r.key?' key':''),el('',both(r.name,r.sub)),line);
      }),el('legend',el('cap',dot('was'),g.names[0]),el('cap',dot('end'),g.names[1])));
    },
    split(g,f){
      return g.parts.map(p=>el('part',p.name||p.value?el('partname',word('cap',p.name),word('v',p.value)):null,way(p.steps,f)));
    },
    steps(g,f){ return f.wide&&g.steps.length<=5?chain(g.steps,f,true):stack(g.steps) },
    cycle(g,f){
      const back=el('back',word('cap',g.back||'처음부터 다시'));
      if(g.steps.length>(f.wide?5:3)){ const all=stack(g.steps); f.link.push([all.lastChild,all.firstChild,'up']); return [vars(all,{'padding-right':'32px'}),back] }
      const all=chain(g.steps,f); f.link.push([all.lastChild,all.firstChild,'back']); back._back=1; return [all,back];
    },
    progress(g,f){
      const across=f.wide&&g.steps.length<=6, box=panel('progress'+(across?' across':''),g.steps.map(x=>el(x.state==='now'?'key':x.state,dot(x.state,'big'),el('',both(x.name,x.sub)))));
      box._rail=across?'across':'down'; return vars(box,{'--n':g.steps.length});
    },
    story(g){
      const box=panel('story',g.rows.map(x=>el('row'+(x.key?' key':''),word('cap',x.at)||el(''),dot(x.key?'end':'was','mid'),el('',both(x.name,x.sub)))));
      box._rail='down'; return box;
    },
    decide(g,f){
      const kids=el('kids',g.rows.map(x=>cell(tone(x,'now'),'if',word('',x.when),word('n',x.then))));
      if(!g.from) return kids;
      const root=cell('','',both(g.from.name,g.from.sub)); under(root,kids,f); return el('decide',root,kids);
    },
    time(g,f){
      const sum=g.spans.reduce((n,x)=>n+(x.len||1),0), share=x=>(x.len||1)/sum;
      const least=Math.min(...g.spans.map(share))*f.width, words=max(g.spans,x=>x.at.length)*9, row=f.wide&&least>=68&&least>=words;
      const box=el('time'+(row?' across':''),g.spans.map(x=>vars(el('row',word('cap',x.at),cell(tone(x),'',both(x.name,x.sub))),{'--s':share(x),'--h':x.len?Math.round(share(x)*330)+'px':'0px'})));
      if(g.end) box.append(el('row end',word('cap',g.end)));
      return box;
    },
    hub(g,f){
      const mids=g.mid.map(x=>cell(x.key||g.mid.length===1?'key':'now','',both(x.name,x.sub))); mids.slice(1).forEach((n,i)=>f.link.push([mids[i],n,'down',n]));
      const row=(list,into)=>{
        if(!list.length) return null;
        const two=!f.wide&&list.length>3, box=vars(el('line3',list.map(x=>cell('','',both(x.name,x.sub)))),{'--n':two?2:list.length});
        for(const n of two?[box]:box.children) f.link.push(into?[n,mids[0],'down',n]:[mids.at(-1),n,'down',n]);
        return box;
      };
      return el('hub',row(g.from,true),mids,row(g.to,false));
    },
    talk(g){
      const box=vars(el('talk'),{'--n':g.who.length}), put=(n,from,to)=>{ n.style.gridColumn=`${from}/${to}`; box.append(n) };
      g.who.forEach((w,i)=>put(cell('','who',word('n',w)),2*i+1,2*i+3));
      for(const s of g.says){
        if(s.a===s.b){ put(cell(tone(s),'self',word('',s.name)),2*s.a+1,2*s.a+3); continue }
        const n=el('say'+(s.key?' key':''),word('n',s.name)); n._say=s.b>s.a?1:-1; put(n,2*Math.min(s.a,s.b)+2,2*Math.max(s.a,s.b)+2);
      }
      return box;
    },
    tree(g,f){
      const root=cell('','root',both(g.from.name,g.from.sub));
      const kids=g.to.map(x=>cell(tone(x,'now'),'',el('top',el('',both(x.name,x.sub)),word('v',x.value)),(x.items||[]).length?el('items',x.items.map(t=>word('',t))):null));
      if(kids.length>(f.wide?4:2)){ const list=el('kids',kids); under(root,list,f); return el('decide',root,list) }
      for(const n of kids) f.link.push([root,n,'fork']);
      return el('tree',root,vars(el('line3',kids),{'--n':kids.length}));
    },
  };
  const head=(a,b)=>el('row head',word('cap',a),word('cap',b));
  const numbered=(x,i)=>cell(tone(x),'step',word('cap',i+1),el('',both(x.name,x.sub)));
  const stack=steps=>el('stack',steps.map(numbered));
  function chain(steps,f,count){
    const box=vars(el('chain'+(count?' count':'')),{'--n':steps.length});
    steps.forEach((x,i)=>{ const n=count?numbered(x,i):cell(tone(x),'',both(x.name,x.sub)); if(i) f.link.push([box.lastChild,n,'right']); box.append(n) });
    return box;
  }
  const branches=(list,f)=>el('kids',list.map(x=>cell(tone(x,'now'),'branch',el('',both(x.name,x.sub)),word('v',x.value))));
  const under=(root,kids,f)=>[...kids.children].forEach((n,i,all)=>f.link.push([root,n,'under',i===all.length-1]));
  /* 단계와 갈래. 끝에서만 갈라지면 옆으로, 길거나 중간에서 갈라지면 아래로 */
  function way(steps,f){
    const last=steps.at(-1), mid=steps.slice(0,-1).some(x=>x.to);
    if(!mid&&!last.to&&steps.length<=(f.wide?5:3)) return chain(steps,f);
    if(!mid&&last.to&&steps.length<=(f.wide?3:1)){
      const box=vars(el('fan'),{'--n':steps.length}), kids=branches(last.to,f);
      steps.forEach((x,i)=>{ const n=cell(tone(x),'',both(x.name,x.sub)); if(i) f.link.push([box.lastChild,n,'right']); box.append(n) });
      for(const n of kids.children) f.link.push([box.lastChild,n,'fan']);
      box.append(kids); return box;
    }
    return el('stack',steps.flatMap((x,i)=>{ const n=numbered(x,i); if(!x.to) return n; const kids=branches(x.to,f); under(n,kids,f); return [n,kids] }));
  }

  /* ---- 하나를 만들기. 폭이 달라지면 다시 놓고, 자리가 달라지면 다시 그린다 */
  function make(g){
    const box=el('');
    box.className='gl-box'; box.setAttribute('role','group'); if(g.title) box.setAttribute('aria-label',g.title);
    const f={}; let was='';
    const fill=width=>{
      f.width=width; f.wide=width>=WIDE; f.link=[]; box.classList.toggle('gl-wide',f.wide);
      const ink=document.createElementNS(SVG,'svg'); ink.setAttribute('class','gl-ink'); ink.setAttribute('aria-hidden','true');
      const top=g.title||g.value||g.note?el('title',word('h',g.title),word('total',g.value),word('note',g.note)):null;
      box.replaceChildren(...[ink,top,DRAW[g.kind](g,f),word('foot',g.foot)].flat().filter(Boolean));
    };
    fill(innerWidth>=900?600:340);   // 아직 놓이지 않아 폭을 모른다. 놓이면 바로 맞춘다
    const fit=()=>{
      const w=box.clientWidth; if(!w) return;
      if(w>=WIDE!==f.wide||g.kind==='time'&&f.wide&&w!==f.width) fill(w);
      const now=w+'x'+box.clientHeight; if(now!==was||!box.querySelector('.gl-ink').childNodes.length){ was=now; draw(box,f) }
    };
    new ResizeObserver(fit).observe(box); document.fonts?.ready?.then(()=>{ was=''; fit() });
    return box;
  }

  /* ---- 면과 선 */
  function squircle(b,r,gap=0){   // plop 의 모서리(초타원 n=5)
    const x=b.x+gap, y=b.y+gap, w=b.w-2*gap, h=b.h-2*gap, p=[]; r=Math.min(r*1.25,w/2,h/2);
    const turn=(cx,cy,from)=>{ for(let i=0;i<=12;i++){ const a=from+i/12*Math.PI/2, c=Math.cos(a), s=Math.sin(a); p.push((cx+r*Math.sign(c)*Math.abs(c)**.4).toFixed(2)+' '+(cy+r*Math.sign(s)*Math.abs(s)**.4).toFixed(2)) } };
    turn(x+w-r,y+r,-Math.PI/2); turn(x+w-r,y+h-r,0); turn(x+r,y+h-r,Math.PI/2); turn(x+r,y+r,Math.PI);
    return 'M'+p.join('L')+'Z';
  }
  const GAP=6, TIP=4, BEND=10;
  function draw(box,f){
    const ink=box.querySelector('.gl-ink'); ink.textContent='';
    const all=c=>box.querySelectorAll('.gl-'+c), o=box.getBoundingClientRect(), z=o.width/box.offsetWidth||1, half=n=>Math.round(n/z*2)/2;
    const at=n=>{ const r=n.getBoundingClientRect(), b={x:half(r.x-o.x),y:half(r.y-o.y),w:half(r.width),h:half(r.height)}; b.cx=b.x+b.w/2; b.cy=b.y+b.h/2; b.r=b.x+b.w; b.b=b.y+b.h; return b };
    const add=(tag,c,o)=>{ const n=document.createElementNS(SVG,tag); n.setAttribute('class',names(c)); for(const k in o) n.setAttribute(k,o[k]); ink.append(n) };
    const path=(d,c='wire')=>add('path',c,{d}), ring=(b,r,c)=>add('circle',c,{cx:b.cx,cy:b.cy,r});
    const tip=(x,y,dx,dy,c)=>path(dx?`M${x-dx*TIP} ${y-TIP}L${x} ${y}L${x-dx*TIP} ${y+TIP}`:`M${x-TIP} ${y-dy*TIP}L${x} ${y}L${x+TIP} ${y-dy*TIP}`,c);

    for(const n of all('panel')) path(squircle(at(n),22),'face');
    const talk=all('talk')[0]; if(talk) for(const n of all('who')){ const b=at(n); path(`M${b.cx} ${b.b}V${at(talk).b}`,'edge') }
    for(const n of all('cell')) n._tone==='key'?path(squircle(at(n),18,.625),'key-face'):path(squircle(at(n),18),n._tone==='now'?'face2':'face');

    const LINK={
      right(a,b){ path(`M${a.r+GAP} ${a.cy}H${b.x-GAP}`); tip(b.x-GAP,a.cy,1,0) },
      down(a,b,n){ const x=at(n).cx; path(`M${x} ${a.b+GAP}V${b.y-GAP}`); tip(x,b.y-GAP,0,1) },
      under(a,b,end){ const x=a.x+20, y=b.cy-BEND; path(`M${x} ${end?a.b:y}V${y}Q${x} ${b.cy} ${x+BEND} ${b.cy}H${b.x-GAP}`); tip(b.x-GAP,b.cy,1,0) },
      fork(a,b){
        const y=(a.b+b.y)/2-3, k=Math.sign(b.cx-a.cx), r=Math.min(BEND,Math.abs(b.cx-a.cx)/2);
        path(r<1?`M${a.cx} ${a.b}V${b.y-GAP}`:`M${a.cx} ${a.b}V${y-r}Q${a.cx} ${y} ${a.cx+k*r} ${y}H${b.cx-k*r}Q${b.cx} ${y} ${b.cx} ${y+r}V${b.y-GAP}`); tip(b.cx,b.y-GAP,0,1);
      },
      fan(a,b){
        const x=Math.round((a.r+b.x)/2)-3, k=Math.sign(b.cy-a.cy), r=Math.min(BEND,Math.abs(b.cy-a.cy)/2);
        path(r<1?`M${a.r+GAP} ${a.cy}H${b.x-GAP}`:`M${a.r+GAP} ${a.cy}H${x-r}Q${x} ${a.cy} ${x} ${a.cy+k*r}V${b.cy-k*r}Q${x} ${b.cy} ${x+r} ${b.cy}H${b.x-GAP}`); tip(b.x-GAP,b.cy,1,0);
      },
      back(a,b){
        const l=at(all('back')[0].firstChild), y=l.cy, top=a.b+GAP;
        path(`M${a.cx} ${top}V${y-BEND}Q${a.cx} ${y} ${a.cx-BEND} ${y}H${l.r+10}`); path(`M${l.x-10} ${y}H${b.cx+BEND}Q${b.cx} ${y} ${b.cx} ${y-BEND}V${top}`); tip(b.cx,top,0,-1);
      },
      up(a,b){ const x=a.r+22; path(`M${a.r+GAP} ${a.cy}H${x-BEND}Q${x} ${a.cy} ${x} ${a.cy-BEND}V${b.cy+BEND}Q${x} ${b.cy} ${x-BEND} ${b.cy}H${b.r+GAP}`); tip(b.r+GAP,b.cy,-1,0) },
    };
    for(const [a,b,kind,more] of f.link) LINK[kind](at(a),at(b),more);

    for(const n of all('line')){   // 달라진 수: 값 글은 점 위에, 겹치면 서로 비켜 선다
      const t=at(n), [a,b]=n._gain.map(v=>5+v*(n.offsetWidth-10)), [d0,d1]=n.querySelectorAll('.gl-dot'), v0=n.querySelector('.gl-v0'), v1=n.querySelector('.gl-v1');
      d0.style.left=a+'px'; d1.style.left=b+'px';
      const w0=v0.offsetWidth, w1=v1.offsetWidth, W=n.offsetWidth, hold=(x,w)=>Math.max(0,Math.min(W-w,x)); let x0=hold(a-w0/2,w0), x1=hold(b-w1/2,w1);
      const near=a<=b?x0+w0+8-x1:x1+w1+8-x0;
      if(near>0){ if(a<=b){ x0=hold(x0-near,w0); x1=hold(Math.max(x1,x0+w0+8),w1) }else{ x1=hold(x1-near,w1); x0=hold(Math.max(x0,x1+w1+8),w0) } }
      v0.style.left=x0+'px'; v1.style.left=x1+'px';
      const y=at(d0).cy, k=Math.sign(b-a); path(`M${t.x} ${y}H${t.r}`,'edge'); if(Math.abs(b-a)>12) path(`M${t.x+a+k*5} ${y}H${t.x+b-k*5}`,'wire dark');
    }
    const dots=[...all('dot')].map(n=>({...at(n),n,state:n._dot})), rail=[...all('panel')][0]?._rail;
    if(rail) dots.slice(1).forEach((b,i)=>{ const a=dots[i], c=a.state==='done'?'wire':'edge thick', far=a.w/2+3; path(rail==='across'?`M${a.cx+far} ${a.cy}H${b.cx-far}`:`M${a.cx} ${a.cy+far}V${b.cy-far}`,c) });
    for(const d of dots){
      const r=d.w>16?9:5;
      if(d.state==='done'){ ring(d,r,'wire'); path(`M${d.cx-3.5} ${d.cy+.3}L${d.cx-1} ${d.cy+2.8}L${d.cx+3.7} ${d.cy-2.6}`) }
      else if(d.state==='now'){ ring(d,r,'wire dark'); ring(d,3.5,'full') }
      else ring(d,r,d.state==='end'?'full':'hole');
    }
    for(const n of all('mark')){ const {cx:x,cy:y}=at(n); n._mark==='yes'?path(`M${x-4.5} ${y+.3}L${x-1.3} ${y+3.6}L${x+4.7} ${y-3.4}`,'wire dark'):path(`M${x-3.5} ${y-3.5}L${x+3.5} ${y+3.5}M${x+3.5} ${y-3.5}L${x-3.5} ${y+3.5}`) }
    for(const n of all('say')){ const b=at(n), k=n._say, y=b.b-GAP, from=k>0?b.x+4:b.r-4, to=k>0?b.r-5:b.x+5, c=n.classList.contains('gl-key')?'wire dark':'wire'; path(`M${from} ${y}H${to}`,c); tip(to,y,k,0,c) }
  }

  /* 흐름 블록(```flow)의 단계를 같은 도식으로 */
  function flow(steps){
    const one=s=>({name:s.title||'',sub:String(s.sub||'').replace(/\*\*|`/g,'').replace(/\[([^\]]+)\]\([^)]*\)/g,'$1')}), forked=steps.some(s=>s.branch?.length);
    const all=steps.map(s=>({...one(s),...(s.branch?.length?{to:s.branch.map(one)}:{})}));
    return forked?{kind:'split',parts:[{steps:all}]}:{kind:'steps',steps:all};
  }
  return {make,flow,knows:g=>!!(g&&DRAW[g.kind])};
})();
