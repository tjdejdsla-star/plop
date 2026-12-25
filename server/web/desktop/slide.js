/* 점을 밀어 고르는 자리: 물방울이 손가락 쪽으로 늘어났다가 다음 점에 탁 붙고, crown 으로 놓은 칸만 맨 끝에서 노랗게 차오른다.
   아이폰·Mac 앱의 PlopSlide.swift 와 같은 값이다. slider(칸, 고름(몇 번째, 방향), 끝맺음) → {set(이름들, 자리, 바로, 맨 끝이 완주인가)} */
const slider=(()=>{
 const HEAD=6.6,DOT=3.9,PAD=13,EDGE=24,LIFT=14;   // 물방울과 점의 반지름, 트랙 안쪽 여백, 그림이 트랙 밖으로 나가는 만큼
 const {PI,abs,sign,sqrt,hypot,acos,cos,sin,min,max,round}=Math;
 const mixed=(a,b,t)=>a+(b-a)*t,ease=t=>{t=clamp(0,t,1);return t*t*(3-2*t)},rubber=x=>sign(x)*(1-1/(abs(x)*.02+1))*26;
 const rgb=hex=>[1,3,5].map(i=>parseInt(hex.slice(i,i+2),16)),blend=(a,b,t,o=1)=>{t=clamp(0,t,1);return `rgba(${a.map((v,i)=>round(mixed(v,b[i],t)))},${o})`};
 class Spring{
  constructor(x,k,c){this.x=this.t=x;this.v=0;this.k=k;this.c=c}
  to(t,k,c){this.t=t;this.k=k;this.c=c}
  set(x){this.x=this.t=x;this.v=0}
  step(d){if(reduce.matches)return this.set(this.t);this.v+=((this.t-this.x)*this.k-this.v*this.c)*d;this.x+=this.v*d}
  get live(){return abs(this.v)>.02||abs(this.t-this.x)>.002}
 }
 const buzz=end=>{if(SN.h!=='off')try{navigator.vibrate?.(end?[24,50,40]:15)}catch{}};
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
 // 두 물방울 사이를 매끈하게 잇는 목
 function neck(g,x1,y1,r1,x2,y2,r2,v){
  const d=hypot(x2-x1,y2-y1);if(d<=abs(r1-r2)+.01)return;
  const way=Math.atan2(y2-y1,x2-x1),near=d<r1+r2,angle=(a,b)=>near?acos(clamp(-1,(a*a+d*d-b*b)/(2*a*d),1)):0;
  const u1=angle(r1,r2),u2=angle(r2,r1),side=acos(clamp(-1,(r1-r2)/d,1)),at=(x,y,a,r)=>[x+r*cos(a),y+r*sin(a)];
  const a1=way+u1+(side-u1)*v,a2=way-u1-(side-u1)*v,a3=way+PI-u2-(PI-u2-side)*v,a4=way-PI+u2+(PI-u2-side)*v;
  const p1=at(x1,y1,a1,r1),p2=at(x1,y1,a2,r1),p3=at(x2,y2,a3,r2),p4=at(x2,y2,a4,r2);
  const pull=min(v*2.4,hypot(p1[0]-p3[0],p1[1]-p3[1])/(r1+r2))*min(1,d*2/(r1+r2));
  g.beginPath();g.moveTo(...p1);g.bezierCurveTo(...at(...p1,a1-PI/2,r1*pull),...at(...p3,a3+PI/2,r2*pull),...p3);g.lineTo(x2,y2);
  g.lineTo(...p4);g.bezierCurveTo(...at(...p4,a4-PI/2,r2*pull),...at(...p2,a2+PI/2,r1*pull),...p2);g.lineTo(x1,y1);g.closePath();g.fill()
 }
 const disc=(g,x,y,r)=>{g.beginPath();g.arc(x,y,max(0,r),0,2*PI)};
 class Slider{
  constructor(el,change,finale){
   Object.assign(this,{el,change,finale,stops:[],dots:[],i:0,over:-1,wave:-9,hitAt:-9,idle:0});
   this.cv=el.appendChild(document.createElement('canvas'));this.g=this.cv.getContext('2d');
   this.head=new Spring(0,1500,62);this.tail=new Spring(0,1500,54);this.press=new Spring(0,520,24);this.pull=new Spring(0,620,22);
   this.end=new Spring(0,330,15);this.wobble=new Spring(0,640,19);this.jump=new Spring(0,520,17);
   const at=e=>{const b=el.getBoundingClientRect();return (e.clientX-b.left)*(this.w/b.width)};
   el.addEventListener('pointerdown',e=>{
    if(e.button||!this.w)return;
    el.setPointerCapture(e.pointerId);this.drag=true;
    const x=at(e),off=x-this.dots[this.i].x.x;this.off=abs(off)<this.gap*.5?off:0;this.press.t=1;this.move(x)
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
  get springs(){return [this.head,this.tail,this.press,this.pull,this.end,this.wobble,this.jump,...this.dots.flatMap(d=>[d.x,d.r,d.hop,d.push,d.gold])]}
  get live(){return this.drag||this.bead||clock-this.wave<.8||this.springs.some(s=>s.live)}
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
    const x=PAD+this.gap*i,d=this.dots[i]||={x:new Spring(now?x:this.w-PAD,300,23),r:new Spring(+!!now,460,19),hop:new Spring(0,460,15),push:new Spring(0,520,21),gold:new Spring(0,260,24)};
    if(now)d.x.set(x);else d.x.t=x
   }
   this.cover();if(now)for(const d of this.dots)d.r.set(d.r.t)
  }
  // 물방울이 앉은 자리의 점은 삼켜지고, 떠나면 다시 돋는다
  cover(){this.dots.forEach((d,i)=>{d.r.t=i===this.i?0:i===this.over&&!this.drag?1.35:1})}
  hover(i){if(i===this.over)return;this.over=i;this.cover();this.wake()}
  set(stops,i,now,crown){
   const n=stops.length-1,stay=!now&&this.i===this.top&&i===n,x=this.w&&this.dots.length>1?this.X(this.head.x):null;
   this.mine=false;this.crown=crown;this.stops=stops;this.i=clamp(0,i,this.top);this.lay(now);
   if(stay){   // 맨 끝에 둔 채 옆 칸만 바뀌었다: 물방울은 그대로 두고 점의 수만 맞춘다
    this.head.set(i);this.tail.set(i);this.fly=false;
    if(this.end.t)for(const d of this.dots)d.gold.set(1);
    if(this.w){this.dots[i].x.set(this.w-PAD);this.dots[i].r.set(0)}
   }else if(now){this.head.set(this.i);this.tail.set(this.i)}else{
    if(x!=null){   // 칸 수가 바뀌어도 물방울은 보이던 자리에서 떠난다
     let k=0;while(k<n-1&&x>this.dots[k+1].x.x)k++;
     const a=this.dots[k].x.x;this.head.x=this.tail.x=k+(x-a)/(this.dots[k+1].x.x-a||1)
    }
    this.leap(false)
   }
   this.edge(now);this.say();this.wake()
  }
  say(){const e=this.el;e.setAttribute('aria-valuemax',this.top);e.setAttribute('aria-valuenow',this.i);e.setAttribute('aria-valuetext',tl(this.stops[this.i]))}
  X(at){if(this.dots.length<2)return PAD;const i=clamp(0,Math.floor(at),this.dots.length-2),a=this.dots[i].x.x;return a+(this.dots[i+1].x.x-a)*(at-i)}
  leap(far){this.head.to(this.i,far?620:900,far?40:38);this.tail.to(this.i,far?260:420,far?26:28);this.fly=true;this.out=0}
  // 머리는 손가락을, 꼬리는 자리를 지킨다. 처음엔 살짝 끈적이다가 따라오고, 2/3 를 넘으면 꼬리가 놓이며 탁 붙는다
  move(x){
   x-=this.off;const n=this.top,raw=(x-PAD)/this.gap,to=clamp(0,raw,n);
   this.pull.t=raw<0?rubber(x-PAD):raw>n?rubber(x-PAD-this.gap*n):0;
   if(this.px!=null&&abs(x-this.px)>.3){if(sign(x-this.px)===-this.from){if((this.back+=abs(x-this.px))>5)this.from=0}else this.back=0}
   this.px=x;
   let away=to-this.i;
   if(abs(away)>.64){
    const way=sign(away),i=clamp(0,round(to-way*.14),n),far=abs(i-this.i)>1;
    this.land(i);this.tail.to(i,far?420:1700,far?30:58);this.from=way;this.back=0;away=to-i;this.off*=.4
   }
   if(sign(away)!==-this.from)this.from=0;
   this.head.to(this.i+away*(this.from?.1:mixed(.62,1,ease(abs(away)/.34))),1500,62);this.tail.t=this.i;this.wake()
  }
  drop(){
   if(!this.drag)return;
   this.drag=false;this.px=null;this.from=0;this.press.t=0;this.pull.t=0;this.head.to(this.i,620,23);this.tail.t=this.i;this.cover();this.wake()
  }
  go(i){
   i=clamp(0,i,this.top);
   if(i===this.i){this.pull.v+=(i?1:-1)*190;return this.wake()}
   const far=abs(i-this.i)>1;this.land(i);this.leap(far);this.wake()
  }
  land(i){this.dir=sign(i-this.i);this.i=i;this.mine=this.fly=true;this.out=0;this.cover();buzz(this.crowned);this.edge();this.say();this.change(i,this.dir)}
  // 꼬리가 머리에 부딪히는 순간: 납작해졌다 돌아오고, 이웃 점이 밀려난다
  hit(speed){
   const end=this.crowned&&this.mine,f=clamp(.35,abs(speed)/22,1)*(end?1.5:1);
   this.wobble.v-=7*f;
   for(const k of [-1,1])if(this.dots[this.i+k])this.dots[this.i+k].push.v+=k*(k===this.dir?100:40)*f;
   if(end&&!reduce.matches){this.jump.v+=11;this.hitAt=clock;this.bead={y:0,v:-255};this.finale()}
  }
  edge(now){
   const on=+this.crowned;if(on===this.end.t)return;
   this.end.to(on,330,on?15:36);this.wave=this.mine?clock:-9;if(!on)this.bead=null;   // 손으로 옮겼을 때만 물결이 번지고, 옆 칸 때문에 바뀌면 색만 스민다
   if(now){this.end.set(on);for(const d of this.dots)d.gold.set(on);this.wave=-9}
  }
  step(d){
   const n=this.dots.length,on=this.end.t,side=sign(this.head.x-this.tail.x);
   this.dots.forEach((s,i)=>{if(s.gold.t!==on&&clock-this.wave>(on?.05+(n-1-i)*.045:i*.022)){s.gold.t=on;if(on&&this.mine&&i<n-1)s.hop.v+=11}});
   for(const s of this.springs)s.step(d);
   const apart=this.head.x-this.tail.x;this.out=max(this.out,abs(apart));
   if(this.fly&&this.out>.08&&(sign(apart)!==side||abs(apart)<min(.12,this.out*.4))){this.fly=false;this.hit(this.tail.v)}
   const b=this.bead;
   if(b){b.v+=1350*d;b.y+=b.v*d;if(b.v>0&&b.y>-4){this.bead=null;this.wobble.v-=6;this.jump.v-=5;buzz()}}
  }
  draw(){
   const g=this.g,css=getComputedStyle(this.el),[ink,paper,gold]=['--ink','--paper','--turn'].map(k=>rgb(css.getPropertyValue(k).trim().replace(/^#(.)(.)(.)$/,'#$1$1$2$2$3$3'))),dim=ink.map((v,i)=>mixed(v,paper[i],.75));
   g.setTransform(this.p,0,0,this.p,EDGE*this.p,(LIFT+this.h/2)*this.p);g.clearRect(-EDGE,-this.h,this.w+EDGE*2,this.h*2);
   const e=this.end.x,pull=this.pull.x,hx=this.X(this.head.x)+pull,tx=this.X(this.tail.x)+pull*.12,far=clamp(0,abs(hx-tx)/this.gap,1.4),y=-this.jump.x*7;
   this.dots.forEach((d,i)=>{
    const near=clamp(0,1-abs(d.x.x-hx)/this.gap,1)*ease(far*2),r=DOT*d.r.x*(1+.28*near);if(r<.3)return;
    disc(g,d.x.x+d.push.x+(hx-d.x.x)*.16*near+pull*.1,-d.hop.x*8,i?r:r-.75);
    g.fillStyle=g.strokeStyle=blend(dim,gold,d.gold.x);g.lineWidth=1.5;if(i)g.fill();else g.stroke()   // 첫 자리(알아서)는 빈 고리
   });
   const ring=(clock-this.hitAt)/.5;
   if(this.end.t&&ring<1){g.strokeStyle=blend(gold,gold,0,(1-ring)*.9);g.lineWidth=3*(1-ring)+.3;disc(g,hx,0,HEAD+(1-(1-ring)**3)*15);g.stroke()}
   const body=HEAD*(1+.2*this.press.x+.38*e),front=body*(1-.07*ease(far)),rear=body*sqrt(1-.62*ease(far/.75)),w=clamp(-.34,this.wobble.x,.34);
   g.fillStyle=blend(ink,gold,+(e>.9));
   g.save();g.translate(hx,y);g.scale(1+w,1-w);g.translate(-hx,0);
   if(abs(hx-tx)>.4){neck(g,tx,0,rear,hx,0,front,mixed(.78,.52,ease(far/.7)));disc(g,tx,0,rear);g.fill()}
   disc(g,hx,0,front);g.fill();
   if(e>.02&&e<=.9){g.fillStyle=blend(gold,gold,0);disc(g,hx,0,front*sqrt(e/.9));g.fill()}   // 노랑은 섞이지 않고 안에서 차오른다
   if(!this.i&&e<.1){g.fillStyle=blend(paper,paper,0);disc(g,hx,0,2.5*clamp(0,1-far*2.4,1));g.fill()}
   g.restore();
   const b=this.bead;
   if(b){
    const r=2.7,by=b.y+y-front*.45,k=clamp(0,abs(b.v)/900,.3);
    g.fillStyle=blend(gold,gold,0);if(-b.y<11)neck(g,hx,by,r,hx,y,front,.62);
    g.beginPath();g.ellipse(hx,by,r*(1-k),r*(1+k),0,0,2*PI);g.fill()
   }
  }
 }
 return (el,change,finale)=>new Slider(el,change,finale)
})();
