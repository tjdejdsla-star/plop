/* 카드 더미 한 벌(좁은 화면의 찾아 온 것). 위아래로 넘기고, 오른쪽으로 밀면 담고, 왼쪽으로 밀면 버린다.
   카드는 손가락이 간 만큼만, 민 쪽으로만 간다. 손을 떼면 그 빠르기로 이어지고 튕기지 않고 선다. 가는 중에도 다시 잡을 수 있다 */

/* 튕기지 않고 서는 용수철. w 는 빠르기이고, 어떤 화면 주사율에서도 같은 길을 간다. 답은 [자리, 빠르기] */
function deckEase(x,v,to,w,dt){
  const d=x-to, c=v+w*d, e=Math.exp(-w*dt);
  return [to+(d+c*dt)*e,(v-w*c*dt)*e];
}
/* o: card(이름) 카드 하나를 만든다, fill(카드,이름,몇 번째,모두) 글과 그림을 채운다, load(카드) 그림을 부른다,
      tap(이름) 눌렀다, keep(이름,빠르기) drop(이름,빠르기) 옆으로 밀어냈다, stand(이름) 섰다, on(자리,더미) 움직인다, calm() 움직임을 줄인다 */
class PlopDeck{
  constructor(host,o){
    Object.assign(this,{host,o,cs:[],p:0,to:null,v:0,at:-1,due:false,g:null,ghosts:[],raf:0,last:0,endGap:0,endV:0,endAt:0,W:1,H:1});
    this.box=doc.createElement('div'); this.box.className='dg-pile'; host.append(this.box);
    new ResizeObserver(()=>{ const r=this.box; if(!r.clientWidth) return; this.W=r.clientWidth; this.H=r.clientHeight; this.lay(); }).observe(this.box);
    this.bind();
  }
  get n(){ return this.cs.length; }
  get now(){ return clamp(0,Math.round(this.p),this.n); }
  get top(){ return this.cs[this.now]; }
  /* 한 장이 탭 줄 아래로 다 들어가는 거리. 손가락이 이만큼 가면 한 장이다 */
  get T(){ return this.H+28; }
  make(id){
    const d=this.o.card(id), lift=doc.createElement('div'); lift.className='dg-lift';
    d.insertAdjacentHTML('beforeend','<span class="dg-sign yes" aria-hidden="true">담기</span><span class="dg-sign no" aria-hidden="true">버리기</span>');
    this.box.append(lift,d);
    return {id,d,lift,yes:d.querySelector('.yes'),no:d.querySelector('.no'),x:0,vx:0,gap:0,vg:0,side:1,far:null};
  }
  gone(k){ k.d.remove(); k.lift.remove(); }
  /* 자료가 바뀌었다. 있던 카드는 그대로 두고 글만 채우며, 보던 카드를 계속 본다 */
  fit(ids,first){
    if(ids.join()!==this.cs.map(k=>k.id).join()){
      const old=new Map(this.cs.map(k=>[k.id,k])), seen=this.n?this.now===this.n?'':this.top.id:first, was=this.now;
      this.cs=ids.map(id=>{ const k=old.get(id); old.delete(id); return k||this.make(id); });
      old.forEach(k=>this.gone(k));
      const i=ids.indexOf(seen); this.p=i>=0?i:seen===''?this.n:clamp(0,was,Math.max(0,this.n-1)); this.to=null; this.v=0; this.at=-1;
    }
    this.fill(); this.arrive(); this.lay(); if(!this.raf) this.stand();
  }
  fill(){ this.cs.forEach((k,i)=>this.o.fill(k.d,k.id,i,this.n)); }
  /* 옆으로 민 만큼 0~1. 뒷장은 이만큼 앞으로 나온다 */
  pull(k){ return k?clamp(0,Math.abs(k.x)/(this.W*.9),1):0; }
  tilt(k){ return k.x/this.W*4*k.side; }
  lay(){
    const {p,now,T,n}=this, q=this.pull(this.cs[now]);
    this.cs.forEach((k,i)=>{
      const z=i-p+k.gap-(i>now?q:0), far=z<=-.999&&!k.x||z>4;
      if(far!==k.far){ k.far=far; k.d.style.display=k.lift.style.display=far?'none':''; if(!far) this.o.load(k.d); }
      k.d.inert=i!==now; if(far) return;
      let move, show=1, veil=0, shade;
      if(z>=0||i===now&&k.x){
        const e=clamp(0,z,3);
        move=`translate3d(${k.x.toFixed(2)}px,${(e*10+Math.min(0,z)*T).toFixed(2)}px,0) rotate(${this.tilt(k).toFixed(3)}deg) scale(${(1-e*.052).toFixed(4)})`;
        veil=Math.min(.4,e*.14); show=clamp(0,3-e,1); shade=clamp(0,Math.abs(k.x)/80,1);
      }else{ move=`translate3d(0,${(z*T).toFixed(2)}px,0)`; shade=clamp(0,Math.min(-z*4,(1+z)*5),1); }
      k.d.style.transform=k.lift.style.transform=move; k.d.style.zIndex=2*(n-i)+1; k.lift.style.zIndex=2*(n-i);
      k.d.style.opacity=show; k.lift.style.opacity=shade; k.d.style.setProperty('--veil',veil.toFixed(3));
      this.sign(k,this.g?.k===k?k.x:0);
    });
    this.o.on(p,this);
  }
  sign(k,x){
    const a=clamp(0,(Math.abs(x)-14)/(this.W*.16),1);
    k.yes.style.opacity=x>0?a:0; k.no.style.opacity=x<0?a:0; (x>0?k.yes:k.no).classList.toggle('far',Math.abs(x)>this.W*.3);
  }
  arrive(){
    if(this.now===this.at) return;
    const was=this.at; this.at=this.now; this.due=true;
    if(this.at===this.n) this.endAt=performance.now();
    if(was>=0) haptic('select');
  }
  stand(){ if(this.due){ this.due=false; this.o.stand(this.top?.id); } }
  /* 한 걸음. 멎었으면 멈춘다 */
  tick(t){
    const dt=Math.min(.034,this.last?(t-this.last)/1000:1/120), g=this.g; this.last=t;
    let rest=true;
    if(g?.to!=null) this.p=g.to;
    else if(this.to!=null){
      [this.p,this.v]=deckEase(this.p,this.v,this.to,14.5,dt);
      if(Math.abs(this.to-this.p)<.0006&&Math.abs(this.v)<.02){ this.p=this.to; this.to=null; this.v=0; }else rest=false;
    }
    for(const k of this.cs){
      if(g?.k===k&&g.x!=null) k.x=g.x;
      else if(k.x||k.vx){ [k.x,k.vx]=deckEase(k.x,k.vx,0,15,dt); if(Math.abs(k.x)<.2&&Math.abs(k.vx)<4) k.x=k.vx=0; else rest=false; }
      if(k.gap||k.vg){ [k.gap,k.vg]=deckEase(k.gap,k.vg,0,13,dt); if(Math.abs(k.gap)<.002) k.gap=k.vg=0; else rest=false; }
    }
    if(this.endGap){ [this.endGap,this.endV]=deckEase(this.endGap,this.endV,0,13,dt); if(this.endGap<.004) this.endGap=this.endV=0; else rest=false; }
    this.ghosts=this.ghosts.filter(q=>this.fly(q,dt)); if(this.ghosts.length) rest=false;
    this.arrive(); this.lay();
    if(rest&&!g){ this.raf=0; this.stand(); }else this.raf=requestAnimationFrame(n=>this.tick(n));
  }
  /* 밀려난 카드는 민 쪽으로 끝까지 나간다. 버린 것은 조금 가라앉는다 */
  fly(q,dt){
    [q.x,q.v]=deckEase(q.x,q.v,q.to,9.5,dt);
    const f=clamp(0,(q.x-q.x0)/(q.to-q.x0),1);
    q.k.d.style.transform=q.k.lift.style.transform=`translate3d(${q.x.toFixed(2)}px,${(q.sink*f*f).toFixed(2)}px,0) rotate(${(q.r+(q.r1-q.r)*f).toFixed(3)}deg)`;
    if(Math.abs(q.x)<this.W*1.12) return true;
    this.gone(q.k); return false;
  }
  run(){ if(!this.raf){ this.last=0; this.raf=requestAnimationFrame(t=>this.tick(t)); } }
  settle(){ this.arrive(); this.lay(); this.stand(); }
  /* 던진 빠르기는 이어 주되, 지나쳤다가 돌아오지 않을 만큼만 */
  go(to,v){
    to=clamp(0,to,this.n);
    if(v!=null){ const m=13.5*Math.abs(to-this.p); this.v=(to-this.p)*v>0?clamp(-m,v,m):v; }
    if(this.o.calm()){ this.p=to; this.to=null; this.v=0; this.settle(); return; }
    this.to=to; this.run();
  }
  step(by){ this.go((this.to??this.now)+by); }
  /* 훑을 때는 움직임 없이 바로 그 장으로 */
  jump(i){ this.p=i; this.to=null; this.v=0; this.arrive(); this.lay(); clearTimeout(this.wait); this.wait=setTimeout(()=>this.stand(),220); }
  /* 맨 앞 장을 내보낸다. side 1 담기, -1 버리기. 담은 장은 그 자리에 다시 서고, 버린 장은 빠져 뒷장이 온다 */
  out(id,side,v=0){
    const i=this.cs.findIndex(k=>k.id===id); if(i<0) return;
    const k=this.cs[i], q=this.pull(k); this.cs.splice(i,1); k.d.inert=true; k.d.style.pointerEvents='none';
    if(this.o.calm()) this.gone(k);
    else{
      k.d.style.display=k.lift.style.display=''; k.d.style.opacity=k.lift.style.opacity=1; k.d.style.zIndex=2*this.n+9; k.lift.style.zIndex=2*this.n+8;
      this.ghosts.push({id,k,x0:k.x,x:k.x,v:side*Math.min(Math.max(0,v*side),2600),to:side*this.W*1.5,sink:side<0?46:0,r:this.tilt(k),r1:side*(side<0?7:4)});
      this.cs.forEach((c,j)=>{ if(j>=i) c.gap+=1-q; }); if(i>=this.cs.length) this.endGap=1-q;
    }
    if(side>0) this.cs.splice(i,0,this.make(id));
    this.fresh(side>0?i+1:i);
  }
  /* 되돌리면 나간 쪽에서 돌아와 맨 앞에 선다 */
  put(id,i,side){
    const q=this.ghosts.find(g=>g.id===id); if(q){ this.gone(q.k); this.ghosts=this.ghosts.filter(g=>g!==q); }
    const at=this.cs.findIndex(c=>c.id===id); if(at>=0) this.gone(this.cs.splice(at,1)[0]);
    const k=this.make(id); this.cs.splice(i,0,k); this.endGap=0;
    k.x=this.o.calm()?0:q?q.x:side*this.W*1.15;
    this.fresh(i);
  }
  fresh(p){ this.g=null; this.p=p; this.to=null; this.v=0; this.at=-1; this.fill(); this.o.calm()?this.settle():this.run(); }

  bind(){
    const on=(name,fn,o)=>this.box.addEventListener(name,fn,o);
    on('pointerdown',e=>this.down(e)); on('pointermove',e=>this.move(e)); on('pointerup',e=>this.up(e)); on('pointercancel',e=>this.up(e));
    on('wheel',e=>this.wheel(e),{passive:false}); on('dragstart',e=>e.preventDefault());
  }
  down(e){
    if(e.button||!e.isPrimary) return;
    const r=this.box.getBoundingClientRect(), k=this.top; if(k) k.side=e.clientY-r.top<r.height*.62?1:-1;
    this.g={id:e.pointerId,x1:e.clientX,y1:e.clientY,p:this.p,from:this.now,k,way:'',s:[],zoom:r.width/this.W||1,x0:k?.x||0,moving:this.to!=null,on:e.target.closest('button')?'':e.target.closest('.dg-card')?'card':''};
    if(this.g.moving) this.g.to=this.p;
    this.to=null; this.v=0; this.run();
  }
  move(e){
    const g=this.g; if(!g||g.id!==e.pointerId) return;
    const dx=(e.clientX-g.x1)/g.zoom, dy=(e.clientY-g.y1)/g.zoom, t=e.timeStamp;
    if(!g.way){
      if(Math.hypot(dx,dy)<8) return;
      g.way=g.k&&!g.moving&&Math.abs(dx)>Math.abs(dy)*1.15?'side':'flip'; g.x1=e.clientX; g.y1=e.clientY; this.box.setPointerCapture(g.id); return;
    }
    if(g.way==='side'){
      g.x=g.x0+dx; const far=Math.abs(g.x)>this.W*.3; if(far!==!!g.far){ g.far=far; haptic(far?'light':'select'); }
      g.s.push([t,g.x]);
    }else{
      let p=g.p-dy/this.T; const over=p<0?p:p>this.n?p-this.n:0;
      if(over) p=(p<0?0:this.n)+over*.5/(1+Math.abs(over)*3);
      g.to=p; g.s.push([t,p]);
    }
    while(g.s.length>2&&t-g.s[0][0]>70) g.s.shift();
  }
  up(e){
    const g=this.g; if(!g||g.id!==e.pointerId) return; this.g=null;
    const a=g.s[0], b=g.s.at(-1), v=b&&b[0]>a[0]&&e.timeStamp-b[0]<90?(b[1]-a[1])/(b[0]-a[0])*1000:0;
    if(!g.way){ this.go(g.from); if(e.type==='pointerup'&&!g.moving&&g.on) this.o.tap(g.k.id); return; }
    if(g.way==='side') return this.free(g.k,v,e.type==='pointercancel');
    const way=this.p+v*.2-g.from;
    if(g.from===this.n&&this.n&&Math.abs(way)>.05) return this.go(way>0&&this.late()?this.n:this.n-1,way>0?0:v);
    this.go(g.from+(Math.abs(way)>.2?Math.sign(way):0),v);
  }
  /* 끝에서는 어느 쪽으로 밀어도 앞 장이 나온다. 다만 빠르게 넘기다 막 닿아 한 번 더 민 것은 되돌아가자는 뜻이 아니다 */
  late(){ const t=performance.now(), yes=t-this.endAt<700; if(yes) this.endAt=t; return yes; }
  /* 옆으로 밀다 놓았다. 멀리 갔거나 던졌으면 내보내고, 아니면 제자리 */
  free(k,v,no){
    const s=Math.sign(k.x), far=Math.abs(k.x)>this.W*.3?v*s>-250:Math.abs(k.x)>24&&(k.x+v*.16)*s>this.W*.42;
    if(!no&&far) return (s>0?this.o.keep:this.o.drop)(k.id,v);
    k.vx=v; this.go(this.now);
  }
  /* 트랙패드: 손가락을 따라오다가 넘어갈 만큼 밀리면 한 장만 넘어간다. 관성으로 여러 장이 지나가지 않는다 */
  wheel(e){
    e.preventDefault();
    const u=e.deltaMode===1?16:1, dx=e.deltaX*u, dy=e.deltaY*u, m=Math.hypot(dx,dy), t=e.timeStamp; let w=this.w;
    if(!w||t-w.t>(w.done?190:140)||w.done&&m>w.m*1.6+8&&t-w.end>260){ w=this.w={x:0,y:0,m,end:t,done:false,way:'',from:this.to??this.now,p:this.p}; if(this.top) this.top.side=1; }
    w.t=t; w.m=w.done?Math.min(w.m,m):m; clearTimeout(this.idle); if(w.done) return;
    w.x+=dx; w.y+=dy; w.way||=Math.abs(w.x)>Math.abs(w.y)*1.2&&this.top?'x':Math.abs(w.y)>3?'y':'';
    const k=this.cs[w.from], end=()=>{ w.done=true; w.end=t; this.g=null; }, rest=(ms,fn)=>{ this.idle=setTimeout(()=>{ this.g=null; this.w=null; fn(); },ms); };
    if(w.way==='x'&&k){
      const x=clamp(-this.W,-w.x,this.W); this.g={k,x,way:'side'}; this.run();
      if(Math.abs(x)>this.W*.34){ end(); k.x=x; (x>0?this.o.keep:this.o.drop)(k.id,Math.sign(x)*clamp(500,Math.abs(dx)*60,2400)); }
      else rest(110,()=>this.run());
    }else if(w.way==='y'){
      const q=w.y/this.T, over=w.from+q<0||w.from+q>this.n;
      if(Math.abs(q)>=.13){ end(); this.go(w.from===this.n?(q>0&&this.late()?this.n:this.n-1):w.from+Math.sign(q),Math.sign(q)*clamp(.6,Math.abs(dy)*60/this.T,6)); }
      else{ this.to=null; this.v=0; this.g={to:clamp(-.1,w.p+q*(over?.3:1),this.n+.1),way:'flip'}; this.run(); rest(130,()=>this.go(w.from)); }
    }
  }
}
