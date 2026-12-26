/* 점을 밀어 고르는 자리: 물방울이 떡처럼 붙어 있다 늘어나 따라붙고, 점에 가까워지면 서로 끌어당겨 한 몸이 되며, crown 으로 놓은 칸만 맨 끝에서 노랗게 차오른다.
   아이폰·Mac 앱의 PlopSlide.swift 와 같은 값이다. slider(칸, 고름(몇 번째, 방향), 소리(이름), 가리킴(몇 번째, 떠나면 -1)) → {set(이름들, 자리, 바로, 맨 끝이 완주인가, 자리마다의 소리 번호)} */
const slider=(()=>{
 const HEAD=6.6,DOT=3.9,PAD=13,EDGE=24,LIFT=14,REACH=12;   // 물방울과 점의 반지름, 트랙 안쪽 여백, 그림이 트랙 밖으로 나가는 만큼, 서로 끌어당기는 거리
 const {PI,abs,sign,sqrt,hypot,cos,sin,exp,min,max,round,ceil}=Math;
 const mixed=(a,b,t)=>a+(b-a)*t,ease=t=>{t=clamp(0,t,1);return t*t*(3-2*t)},rubber=x=>sign(x)*(1-1/(abs(x)*.02+1))*26;
 const rgb=hex=>[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)),blend=(a,b,t,o=1)=>{t=clamp(0,t,1);return `rgba(${a.map((v,i)=>round(mixed(v,b[i],t)))},${o})`};
 class Spring{
  constructor(x,k,c){this.x=this.t=x;this.v=0;this.k=k;this.c=c}
  to(t,k,c){this.t=t;this.k=k;this.c=c}
  set(x){this.x=this.t=x;this.v=0}
  step(d){if(reduce.matches)return this.set(this.t);this.v+=((this.t-this.x)*this.k-this.v*this.c)*d;this.x+=this.v*d}
  get live(){return abs(this.v)>.02||abs(this.t-this.x)>.002}
 }
 const buzz=end=>{if(SN.h!=='off')try{navigator.vibrate?.(end?[45,35,90]:18)}catch{}};
 const SOFT=.07;   // 끌 때 이보다(초) 잦으면 짧은 소리로
 const awake=new Set();let frame=0,last=0,clock=0;
 function tick(now){
  const d=min(.033,(now-last)/1000||.016);last=now;clock+=d;
  for(const s of awake){
   if(!s.el.isConnected){awake.delete(s);s.seen.disconnect();continue}
   if(s.w){for(let i=0;i<4;i++)s.step(d/4);s.draw()}
   if(s.live)s.idle=0;else if(++s.idle>8)awake.delete(s)
  }
  frame=awake.size?requestAnimationFrame(tick):0
 }
 // 물의 겉면. 몸(꼬리에서 머리까지 한 덩어리, 아무리 멀어도 가늘어지지 않는다)과 둘레의 점을 표면 장력으로 잇는다:
 // 가까워지면 서로 불룩해지며 마중 나오고, 닿으면 목이 생겨 한 몸이 된다. 덩어리마다 {l,r,pts(위쪽 가장자리),body(물방울이 든 것인가)}
 function water(tx,rear,hx,front,dots){
  const way=hx<tx?-1:1,h=abs(hx-tx),b=(rear-front)/(h||1),a=sqrt(max(0,1-b*b)),dip=1.3*ease((h-8)/18),lo=min(hx,tx),hi=max(hx,tx);
  const near=dots.map(({x,r})=>{const c=clamp(lo,x,hi),R=c===hx?front:c===tx?rear:min(front,rear);return [x,r,REACH*ease((abs(x-c)-R*.45)/(R*.75))]});   // 덮인 점은 끌어당기지 않는다
  const depth=(x,y)=>{
   const u=(x-tx)*way,k=a*u-b*y;
   let m=h<=abs(b*h)+.01?min(hypot(u,y)-rear,hypot(u-h,y)-front):k<0?hypot(u,y)-rear:k>a*h?hypot(u-h,y)-front:a*y+b*u-rear;
   if(u>0&&u<h)m+=dip*4*u*(h-u)/(h*h);
   for(const [at,r,pull] of near){const e=hypot(x-at,y)-r,q=pull?max(0,pull-abs(m-e))/pull:0;m=min(m,e)-q*q*pull/4}
   return m
  };
  const root=(f,i,o)=>{for(let n=0;n<11;n++){const c=(i+o)/2;if(f(c)<0)i=c;else o=c}return (i+o)/2},along=x=>depth(x,0);
  const from=min(lo-rear-front,...dots.map(d=>d.x-9)),to=max(hi+rear+front,...dots.map(d=>d.x+9)),parts=[];
  for(let x=from,was=false,l=0;x<=to+1;x+=.8){
   const now=along(x)<0;
   if(now&&!was)l=root(along,x,x-.8);
   if(was&&!now){
    const r=root(along,x-.8,x),n=ceil(16+(r-l)*.7),pts=[];
    for(let i=0;i<=n;i++){const c=(l+r)/2-(r-l)/2*cos(PI*i/n);pts.push([c,i%n?root(y=>depth(c,y),0,16):0])}
    parts.push({l,r,pts,body:l<=hx&&r>=hx})
   }
   was=now
  }
  return parts
 }
 const trace=(g,pts)=>{g.beginPath();pts.forEach(([x,y],i)=>i?g.lineTo(x,-y):g.moveTo(x,-y));for(let i=pts.length-2;i>0;i--)g.lineTo(...pts[i]);g.closePath();g.fill()};
 const disc=(g,x,y,r)=>{g.beginPath();g.arc(x,y,max(0,r),0,2*PI)};
 // 완주에 닿은 순간 물방울에서 떨어져 나오는 고리 하나. 바깥이 먼저 튀어 나가 살짝 넘쳤다 돌아오고 안쪽이 늦게 따라붙어서, 벌어질 때 도톰하고 멎을 때 가늘어진다.
 // 선 하나로 그으니 둘레의 두께는 언제나 어디나 똑같다. far 는 퍼지는 거리, lean 은 몸이 눌린 만큼(떠나는 동안만 같은 꼴). 1px 아래로는 가늘어지는 대신 옅어진다
 function halo(g,t,far,lean){
  if(t<0||t>1)return;
  const out=9+far*(1-exp(-9*t)*(cos(15*t)+.6*sin(15*t))),u=17*max(0,t-.02),inn=6.5+(far+2.9)*(1-exp(-u)*(1+u)),w=out-inn;if(t>.12&&w<.1)return;
  const r=(out+inn)/2,k=lean*clamp(0,1-t/.3,1);
  g.globalAlpha=min(1,w);g.lineWidth=max(1,w);g.beginPath();g.ellipse(0,0,max(0,r-k),max(0,r+k),0,0,2*PI);g.stroke()
 }
 class Slider{
  constructor(el,change,sound,peek){
   Object.assign(this,{el,change,sound,peek,tones:[],sungAt:-9,stops:[],dots:[],i:0,over:-1,grip:-1,felt:-1,wave:-9,hitAt:-9,idle:0});
   this.names=el.appendChild(document.createElement('span'));this.names.className='stops';this.names.ariaHidden='true';   // 읽어 주는 말은 aria-valuetext
   this.cv=el.appendChild(document.createElement('canvas'));this.g=this.cv.getContext('2d');
   this.head=new Spring(0,1100,58);this.tail=new Spring(0,520,32);this.press=new Spring(0,420,22);this.pull=new Spring(0,300,20);
   this.end=new Spring(0,190,20);this.wobble=new Spring(0,240,12.5);this.swell=new Spring(0,160,13);
   const at=e=>{const b=el.getBoundingClientRect();return (e.clientX-b.left)*(this.w/b.width)};
   el.addEventListener('pointerdown',e=>{
    if(e.button||!this.w)return;
    el.setPointerCapture(e.pointerId);this.drag=true;
    const x=at(e),off=x-this.dots[this.i].x.x;this.off=abs(off)<this.gap*.5?off:0;this.press.t=1;this.lifted=false;this.move(x)
   });
   el.addEventListener('pointermove',e=>{const x=at(e);if(this.drag)this.move(x);else this.hover(round((x-PAD)/this.gap))});
   el.addEventListener('pointerleave',()=>this.hover(-1));
   for(const n of ['pointerup','pointercancel','lostpointercapture'])el.addEventListener(n,()=>this.drop());
   el.addEventListener('keydown',e=>{
    const by={ArrowRight:1,ArrowUp:1,ArrowLeft:-1,ArrowDown:-1,Home:-99,End:99}[e.key];
    if(by){e.preventDefault();e.stopPropagation();this.go(this.i+by)}
   });
   let sum=0,rest;
   el.addEventListener('wheel',e=>{   // 두 손가락으로 옆으로 밀기
    if(abs(e.deltaX)<=abs(e.deltaY))return;
    e.preventDefault();sum+=e.deltaX;clearTimeout(rest);rest=setTimeout(()=>{sum=0},160);
    if(abs(sum)>34){const by=sign(sum);sum=0;this.go(this.i+by)}
   },{passive:false});
   this.seen=new ResizeObserver(()=>this.size());this.seen.observe(el)
  }
  get springs(){return [this.head,this.tail,this.press,this.pull,this.end,this.wobble,this.swell,...this.dots.flatMap(d=>[d.x,d.r,d.gold])]}
  get live(){return this.drag||clock-this.wave<.9||clock-this.hitAt<1.2||this.springs.some(s=>s.live)}
  get top(){return this.stops.length-1}
  get crowned(){return !!this.crown&&this.i===this.top}
  wake(){this.idle=0;awake.add(this);if(!frame){last=performance.now();frame=requestAnimationFrame(tick)}}
  size(){
   const w=this.el.clientWidth,h=this.el.clientHeight,p=min(3,devicePixelRatio||1),first=!this.w;
   if(!w||!h){this.w=0;return}
   Object.assign(this,{w,h,p});this.cv.width=(w+EDGE*2)*p;this.cv.height=(h+LIFT*2)*p;this.lay(first);this.wake()
  }
  lay(now){
   const n=this.stops.length;if(!this.w||!n)return;
   this.gap=(this.w-PAD*2)/max(1,n-1);this.dots.length=min(n,this.dots.length);
   for(let i=0;i<n;i++){
    const x=PAD+this.gap*i,d=this.dots[i]||={x:new Spring(now?x:this.w-PAD,240,30),r:new Spring(+!!now,260,30),gold:new Spring(0,150,24)};
    if(now)d.x.set(x);else d.x.t=x
   }
   this.cover();if(now)for(const d of this.dots)d.r.set(d.r.t)
  }
  // 점은 가만히 있고, 물방울이 덮고 지나간다
  cover(){this.dots.forEach((d,i)=>{d.r.t=i===this.over&&!this.drag?1.25:1});this.mark()}
  /* 점마다의 이름. 고르기 전에도 무엇인지 보인다 */
  label(){
   const n=this.top;
   this.names.replaceChildren(...this.stops.map((s,i)=>{const e=document.createElement('span');e.textContent=tl(s);e.style.left=`calc(${PAD}px + (100% - ${PAD*2}px)*${n?i/n:0})`;return e}));
   this.names.style.setProperty('--n',n||1)
  }
  mark(){[...this.names.children].forEach((e,i)=>{e.classList.toggle('on',i===this.i);e.classList.toggle('top',i===this.top&&!!this.crown);e.classList.toggle('over',i===this.over&&!this.drag)})}
  hover(i){if(i===this.over)return;this.over=i;this.cover();this.peek?.(i);this.wake()}
  // pass 는 멀리 가며 지나는 점
  sing(i,pass){const n=this.tones[i];if(!this.sound||n==null)return;this.sound((pass||this.drag&&clock-this.sungAt<SOFT?'fast':'step')+n);this.sungAt=clock}
  stretch(){if(!reduce.matches)this.sound?.('stretch')}
  set(stops,i,now,crown,tones=[]){
   const n=stops.length-1,stay=!now&&this.i===this.top&&i===n,x=this.w&&this.dots.length>1?this.X(this.head.x):null;
   const same=this.stops.join('|')===stops.join('|');
   this.mine=false;this.crown=crown;this.tones=tones;this.stops=stops;this.i=clamp(0,i,this.top);if(!same)this.label();this.lay(now);
   if(stay){   // 맨 끝에 둔 채 옆 칸만 바뀌었다: 물방울은 그대로 두고 점의 수만 맞춘다
    this.head.set(i);this.tail.set(i);this.fly=false;
    if(this.end.t)for(const d of this.dots)d.gold.set(1);
    if(this.w)this.dots[i].x.set(this.w-PAD)
   }else if(now){this.head.set(this.i);this.tail.set(this.i)}else{
    if(x!=null){   // 칸 수가 바뀌어도 물방울은 보이던 자리에서 떠난다
     let k=0;while(k<n-1&&x>this.dots[k+1].x.x)k++;
     const a=this.dots[k].x.x;this.head.x=this.tail.x=k+(x-a)/(this.dots[k+1].x.x-a||1)
    }
    this.leap()
   }
   this.edge(now);this.say();this.wake()
  }
  say(){this.mark();const e=this.el;e.setAttribute('aria-valuemax',this.top);e.setAttribute('aria-valuenow',this.i);e.setAttribute('aria-valuetext',tl(this.stops[this.i]))}
  X(at){if(this.dots.length<2)return PAD;const i=clamp(0,Math.floor(at),this.dots.length-2),a=this.dots[i].x.x;return a+(this.dots[i+1].x.x-a)*(at-i)}
  // 머리가 먼저 떠나고, 꼬리는 제자리에 붙어 있다가 머리가 반쯤 가면 떨어져 따라붙는다
  leap(){this.head.to(this.i,420,33);this.grip=abs(this.i-this.head.x)*.5;this.tail.t=this.tail.x;this.fly=true;this.out=0}
  // 머리는 손가락을, 꼬리는 자리를 지킨다. 처음엔 살짝 끈적이다가 따라오고, 2/3 를 넘으면 꼬리가 놓이며 탁 붙는다
  move(x){
   x-=this.off;const n=this.top,raw=(x-PAD)/this.gap,to=clamp(0,raw,n);
   this.pull.t=raw<0?rubber(x-PAD):raw>n?rubber(x-PAD-this.gap*n):0;
   if(this.px!=null&&abs(x-this.px)>.3){if(sign(x-this.px)===-this.from){if((this.back+=abs(x-this.px))>5)this.from=0}else this.back=0}
   this.px=x;
   let away=to-this.i;
   if(!this.lifted&&abs(away)>.06){this.lifted=true;if(abs(away)<1.3)this.stretch()}   // 멀리 누른 것은 첫 점을 곧바로 지나므로 떠나는 소리가 없다
   if(abs(away)>.64){
    const way=sign(away),i=clamp(0,round(to-way*.14),n),far=abs(i-this.i)>1;
    this.land(i);this.grip=-1;this.tail.to(i,far?380:520,far?31:32);this.from=way;this.back=0;away=to-i;this.off*=.4
   }
   if(sign(away)!==-this.from)this.from=0;
   this.head.to(this.i+away*(this.from?.1:mixed(.5,1,ease(abs(away)/.5))),1100,58);this.grip=-1;this.tail.t=this.i;this.wake()
  }
  drop(){
   if(!this.drag)return;
   this.drag=false;this.px=null;this.from=0;this.press.t=0;this.pull.t=0;this.head.to(this.i,420,30);this.tail.t=this.i;this.cover();this.wake()
  }
  go(i){
   i=clamp(0,i,this.top);
   if(i===this.i){this.pull.v+=(i?1:-1)*150;return this.wake()}
   if(abs(i-this.i)===1)this.stretch();
   this.land(i);this.leap();this.wake()
  }
  land(i){const way=sign(i-this.i);this.i=i;this.mine=this.fly=true;this.out=0;this.cover();if(reduce.matches){buzz(this.crowned);if(this.crowned)this.sound?.('finish');else this.sing(i);this.felt=i}this.edge();this.say();this.change(i,way)}
  // 완주에 다 닿은 순간: 노랑이 안에서 차오르며 한 번 깊게 부풀고, 고리 하나가 떨어져 나오고, 노랑이 점들로 번진다.
  // 손으로 옮긴 완주는 닿을 때 물들고, 옆 칸 때문에 바뀌면 색만 스민다
  edge(now){
   const on=+this.crowned,own=this.mine&&!now&&!reduce.matches;if(on===this.end.t||on&&own&&this.fly)return;
   this.end.to(on,on?620:900,on?46:60);this.wave=this.mine?clock:-9;
   if(on&&own){this.hitAt=clock;this.swell.v+=7;buzz(true);this.sound?.('finish')}
   if(now){this.end.set(on);for(const d of this.dots)d.gold.set(on);this.wave=-9}
  }
  step(d){
   const n=this.dots.length,on=this.end.t,side=sign(this.head.x-this.tail.x);
   this.dots.forEach((s,i)=>{if(clock-this.wave>on*(n-1-i)*.06)s.gold.t=on});
   if(this.grip>=0&&abs(this.i-this.head.x)<=this.grip+.01){this.grip=-1;this.tail.to(this.i,380,31)}
   this.wobble.t=-min(1,abs(this.head.x-this.tail.x))*.6;   // 늘어난 만큼 힘이 실렸다가, 다 모이면 그 힘으로 한 번 눌린다
   for(const s of this.springs)s.step(d);
   const at=round(this.head.x);   // 지나는 점마다 한 번씩 울린다. 완주는 닿는 순간의 큰 진동 하나로
   if(!this.mine)this.felt=at;else if(at!==this.felt&&abs(this.head.x-at)<.3){this.felt=at;if(!(this.crowned&&at===this.i)){buzz();this.sing(at,at!==this.i)}}
   const apart=this.head.x-this.tail.x;this.out=max(this.out,abs(apart));
   if(this.fly&&this.out>.08&&(sign(apart)!==side||abs(apart)<min(.25,this.out*.5))){this.fly=false;this.edge()}
  }
  draw(){
   const g=this.g,css=getComputedStyle(this.el),[ink,paper,gold]=['--ink','--paper','--turn'].map(k=>rgb(css.getPropertyValue(k).trim().replace(/^#(.)(.)(.)$/,'#$1$1$2$2$3$3'))),dim=ink.map((v,i)=>mixed(v,paper[i],.75));
   g.setTransform(this.p,0,0,this.p,EDGE*this.p,(LIFT+this.h/2)*this.p);g.clearRect(-EDGE,-this.h,this.w+EDGE*2,this.h*2);
   const e=this.end.x,pull=this.pull.x,hx=this.X(this.head.x)+pull,tx=this.X(this.tail.x)+pull*.35,far=ease(abs(hx-tx)/this.gap),body=HEAD*(1+.16*this.press.x+.36*e+this.swell.x);
   const front=body*(1-.05*far),rear=body*(1-.28*far),lo=min(hx,tx),hi=max(hx,tx),[left,right]=hx<tx?[front,rear]:[rear,front];
   const dot=({i,x,r,m})=>{disc(g,x,0,i?r:r-.75);g.fillStyle=g.strokeStyle=blend(dim,gold,m);g.lineWidth=1.5;if(i)g.fill();else g.stroke()},near=[];   // 첫 자리(알아서)는 빈 고리
   this.dots.forEach((d,i)=>{
    const m=clamp(0,d.gold.x,1),r=DOT*d.r.x*(1+1.9*this.end.t*m*(1-m)),x=d.x.x+pull*.1,off=max(lo-x-left,x-hi-right)-r;if(r<.3)return;
    if(off<REACH)near.push({i,x,r,m,off});else dot({i,x,r,m})
   });
   const parts=water(tx,rear,hx,front,near),me=parts.find(p=>p.body);
   for(const p of parts)if(p!==me){const d=near.find(d=>d.x>p.l&&d.x<p.r);if(!d)continue;if(!d.i)dot(d);else{g.fillStyle=blend(dim,gold,d.m);trace(g,p.pts)}}
   if(!me)return;
   const tone=e>.8?gold:ink;
   const w=clamp(-.1*(1-far),this.wobble.x,.18)-.07*this.press.x;
   g.save();g.translate(hx,0);g.scale(1-w,1+w);g.translate(-hx,0);
   if(this.end.t){g.save();g.translate(hx,0);g.scale(1/(1-w),1/(1+w));g.strokeStyle=blend(gold,gold,0);halo(g,(clock-this.hitAt)*.78-.045,max(7,min(this.h*.31,(this.gap-17)/1.1)),front*w);g.restore()}   // 몸이 다 모인 뒤에 나와, 옆 점에 닿지 않을 만큼만 퍼진다
   g.fillStyle=blend(tone,tone,0);trace(g,me.pts);
   if(e>.02&&e<=.8){g.fillStyle=blend(gold,gold,0);disc(g,(hx+tx)/2,0,front*sqrt(e/.8));g.fill()}   // 노랑은 섞이지 않고 안에서 차오른다
   if(!this.i&&e<.1){g.fillStyle=blend(paper,paper,0);disc(g,hx,0,2.5*clamp(0,1-abs(hx-tx)/this.gap*2.4,1));g.fill()}
   g.restore()
  }
 }
 return (...parts)=>new Slider(...parts)
})();
