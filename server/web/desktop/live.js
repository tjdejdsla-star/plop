/* 물방울: 아이폰·Mac 앱과 같은 식과 같은 값(PlopLiveWater·PlopLiveMotions). 몸짓은 물에 힘만 주고, 늘어나고 끊기고 출렁이는 것은 식이 만든다.
   liveWater() 하나가 물 한 덩어리다. 길이는 큰 물방울 반지름이 62 인 단위, 그리는 것은 waterGL 이 맡는다. */
function liveWater(cue){
/* 물방울 엔진
   움직임을 그림으로 그려 넣지 않는다. 몸짓은 물에 "힘"과 "바라는 모양"만 주고, 나머지(출렁임·뒤따름·가라앉음)는 아래 식이 만든다.
   - 겉면 떨림: 레일리의 물방울 진동. n차 떨림 빠르기 ∝ sqrt(n(n-1)(n+2)/r^3). 작은 방울은 빨리, 큰 방울은 느리게 떤다.
   - 겉면 물결: 72x72 격자에서 파동 방정식을 풀고, 가장자리에서 되돌아온다.
   - 갈라짐·합쳐짐: 두 겉면을 물처럼 잇는 섞임 + 닿는 순간의 운동량. */
const DT=1/240,TAU=Math.PI*2,rnd=(a,b)=>a+Math.random()*(b-a),cl=(v,a=0,b=1)=>v<a?a:v>b?b:v,ss=u=>{u=cl(u);return u*u*(3-2*u)},
  bell=u=>Math.sin(Math.PI*cl(u)),mix=(a,b,t)=>a+(b-a)*t,sin=Math.sin,cos=Math.cos;
const V={R:62,home:{x:0,y:0},rows:[],box:{l:-1e4,r:1e4,t:-1e4,b:1e4},low:1e4,away:false,bead:7.6,from:{x:0,y:300},tempo:1};         // 화면 짜임: 큰 물방울 자리, 새 일 줄, 갈라진 방울이 넘지 않는 자리, 몸이 닿지 않을 아래 끝(말풍선), 줄 방울 반지름, 말이 올라오는 자리
const C={x:0,y:0};                                                                         // 지금 물방울이 있을 자리(끌면 따라 움직임)
const M={x:0,y:0,z:0,vx:0,vy:0,vz:0,r:0,vr:0,q:new Float64Array(12),v:new Float64Array(12),hide:false};
let I,T=0,gx=0,gy=0;const sats=[];
function neutral(){I={x:0,y:0,z:0,rs:1,core:1,q:new Float64Array(12),gx:0,gy:0,k:70,c:11.5,damp:1}}neutral();
/* 바라는 모양 */
const axis=(o,a,x,y,z)=>{const s=1.5*a;o[0]+=s*(x*x-y*y)/2;o[1]+=s*x*y;o[2]+=a*(z*z-(x*x+y*y)/2);o[3]+=s*x*z;o[4]+=s*y*z};
const st=(a,g=Math.PI/2)=>axis(I.q,a,cos(g),sin(g),0);                    // 늘어남(+)·눌림(-). g: 방향, 기본은 위아래
const disc=(a,x,y,z)=>axis(I.q,a,x,y,z);
const pr=(o,a,g)=>{o[5]+=.625*a*cos(3*g);o[6]+=.625*a*sin(3*g);o[8]-=.375*a*cos(g);o[7]-=.375*a*sin(g)};
const pear=(a,g=Math.PI/2)=>pr(I.q,a,g);                                   // 한쪽이 무거운 모양. 기본은 아래쪽
const lobes=(n,a,g)=>{if(n===2){I.q[0]+=a*cos(2*g);I.q[1]+=a*sin(2*g)}if(n===3){I.q[5]+=a*cos(3*g);I.q[6]+=a*sin(3*g)}if(n===4){I.q[9]+=a*cos(4*g);I.q[10]+=a*sin(4*g)}};
/* 순간의 힘 */
// 힘은 한순간에 튀지 않고 0.1초쯤에 걸쳐 스며든다
const KB=new Float64Array(12),PB=[0,0,0];
const kick=(a,g=Math.PI/2)=>axis(KB,a,cos(g),sin(g),0),kick3=(a,g=Math.PI/2)=>pr(KB,a,g),kickZ=a=>axis(KB,a,0,0,1);
const push=(x,y,z=0)=>{PB[0]+=x;PB[1]+=y;PB[2]+=z};
function soak(){const f=DT/.034,k=DT/.028;M.vx+=PB[0]*f;M.vy+=PB[1]*f;M.vz+=PB[2]*f;for(let i=0;i<3;i++)PB[i]*=1-f;for(let i=0;i<12;i++){M.v[i]+=KB[i]*k;KB[i]*=1-k}}
/* 겉면 물결 */
const G=72,H0=new Float32Array(G*G),HV=new Float32Array(G*G),MK=new Uint8Array(G*G),GR=new Float32Array(G*G*2);let wE=0;
for(let j=0;j<G;j++)for(let i=0;i<G;i++){const x=(i+.5)/G*2.4-1.2,y=(j+.5)/G*2.4-1.2;MK[j*G+i]=x*x+y*y<1.05?1:0}
// 이미 일렁이는 겉면에는 덜 얹는다. 물결이 겹쳐 떨려 보이지 않게
function drip(u,v,a=1,w=.13){w=Math.max(w,.15);a*=.80/(1+1.3*Math.sqrt(wE));const ci=(u+1.2)/2.4*G,cj=(v+1.2)/2.4*G,s=w/2.4*G,n=Math.ceil(s*3);wE=Math.max(wE,1e-4);
  for(let j=Math.max(1,Math.floor(cj-n));j<Math.min(G-1,cj+n);j++)for(let i=Math.max(1,Math.floor(ci-n));i<Math.min(G-1,ci+n);i++){const d=((i+.5-ci)**2+(j+.5-cj)**2)/(s*s);HV[j*G+i]-=a*(1-d*.5)*Math.exp(-d*.5)}}
const calm=k=>{for(let i=0;i<G*G;i++){H0[i]*=k;HV[i]*=k}};   // 겉면을 가라앉힌다
function waveStep(){if(wE<1e-5)return;const c=(3.1/2.4*G)**2*DT,dm=1-2.9*DT,vis=.022;let e=0;
  for(let j=1;j<G-1;j++)for(let i=1;i<G-1;i++){const k=j*G+i;if(!MK[k])continue;const h=H0[k];
    const l=(MK[k-1]?H0[k-1]:h)+(MK[k+1]?H0[k+1]:h)+(MK[k-G]?H0[k-G]:h)+(MK[k+G]?H0[k+G]:h)-4*h;
    HV[k]=(HV[k]+c*l)*dm;}
  for(let k=G;k<G*G-G;k++)if(MK[k]){const l=(MK[k-1]?HV[k-1]:HV[k])+(MK[k+1]?HV[k+1]:HV[k])+(MK[k-G]?HV[k-G]:HV[k])+(MK[k+G]?HV[k+G]:HV[k])-4*HV[k];
    H0[k]=(H0[k]+HV[k]*DT+l*vis*DT)*.9994;e+=HV[k]*HV[k]}
  wE=e/(G*G)}
function waveGrad(){for(let j=1;j<G-1;j++)for(let i=1;i<G-1;i++){const k=j*G+i,h=H0[k];
  GR[k*2]=((MK[k+1]?H0[k+1]:h)-(MK[k-1]?H0[k-1]:h))*G/4.8;GR[k*2+1]=((MK[k+G]?H0[k+G]:h)-(MK[k-G]?H0[k-G]:h))*G/4.8}}
/* 떨어져 나온 방울 */
class Sat{constructor(a,x=M.x,y=M.y,o={}){Object.assign(this,{x,y,z:0,vx:M.vx*.5,vy:M.vy*.5,vz:0,a:o.a0??0,at:a,r:0,tx:x,ty:y,tz:0,k:150,c:19,q:[0,0,0],v:[0,0,0],own:true,ret:false,hit:0,ga:9,jolt:1,go1:1},o);this.r=V.R*Math.sqrt(this.a)}
  go(x,y,z=0,k,c){this.tx=x;this.ty=y;this.tz=z;if(k){this.k=k;this.c=c??2*.82*Math.sqrt(k)}return this}
  at0(x,y,z=0){this.x=this.tx=x;this.y=this.ty=y;this.z=this.tz=z;return this}
  home(f=1){this.ret=true;this.go1=f;this.pin=false;return this}
  kick(a,g=Math.PI/2){axis3(this.v,a,cos(g),sin(g),0);return this}}
const axis3=(o,a,x,y,z)=>{const s=1.5*a;o[0]+=s*(x*x-y*y)/2;o[1]+=s*x*y;o[2]+=a*(z*z-(x*x+y*y)/2)};
const add=(a,x,y,o)=>{
 const s=new Sat(a,x,y,o);
 // 손에 반응해 갈라진 방울만 소리를 낸다. 가만히 있거나 다른 일을 하는 동안은 조용하다.
 if(reaction)s.byHand=true;
 // 줄은 효과용 파편 때문에 등록이 빠지지 않게 한다. 그림 한도의 우선순위는 drops에서 정한다.
 if(sats.length<17||o?.seat)sats.push(s);
 return s
};
const drop=s=>{const i=sats.indexOf(s);if(i>=0)sats.splice(i,1)};
const own=()=>sats.filter(s=>s.own);
/* 작은 방울이 들어온 순간: 들어온 쪽으로 밀리고 눌렸다가, 물결이 반대편까지 건너간다 */
let JB=0;   // 방금 받은 충격. 여럿이 잇달아 들어오면 뒤엣것은 살살 받는다
function jolt(dx,dy,s=1){s/=1+1.6*JB;JB+=s;const d=Math.hypot(dx,dy)||1,ux=dx/d,uy=dy/d,g=Math.atan2(uy,ux);kick(-4.7*s,g);kick3(-1.5*s,g);push(ux*74*s,uy*74*s);plip(-ux*.70,-uy*.70,Math.min(8.5,6.6*s),.235)}
/* 퐁: 눌린 자리가 되솟는다 */
function plip(u,v,a=8,w=.13){drip(u,v,a,w);hooks.push((function*(){yield*wait(.10);drip(u,v,-.42*a,w*.85);yield*wait(.11);drip(u,v,.16*a,w)})())}
/* 점성: 크게 늘어날수록 되돌리는 힘이 물러지고(쭈욱), 작아질수록 팽팽해져 착 붙는다. 큰 출렁임은 금세 죽고 잔떨림은 오래 남는다 */
const lim=(o,i0,i1,a,b)=>{let m=0;for(let i=i0;i<i1;i++)m+=o[i]*o[i];m=Math.sqrt(m);if(m>a){const f=(a+(b-a)*(1-Math.exp(-(m-a)/(b-a))))/m;for(let i=i0;i<i1;i++)o[i]*=f}};
const soft=a=>1-.40*Math.min(1,a/.28);
/* 속에서 쏠리는 물: 몸이 서면 속은 더 가고, 몸이 가면 속은 남는다. 빛과 무게가 한 박자 늦게 따라온다 */
const SL={x:0,y:0,vx:0,vy:0};
/* 당기는 힘: 목으로 이어졌거나 곧 닿을 방울 쪽으로 겉면이 따라 늘어난다 */
const TG={x:0,y:0};
const OM=[15.5,15.5,15.5,15.5,15.5,30,30,30,30,46,46,46],ZE=[.225,.225,.225,.225,.225,.30,.30,.30,.30,.36,.36,.36];
let pace=1;const nz=(t,s)=>.5*sin(t*.73+s*1.7)+.3*sin(t*1.37+s*4.1)+.2*sin(t*2.3+s*2.9);   // 같은 몸짓도 할 때마다 조금씩 다르게, 가만있어도 겉면이 살아 있게
const RX=new Float64Array(9);                              // 이어지고 있는 모양(이만큼은 풀린다)
let fence=1;                                             // 손에서 놓이면 다시 판 안에 머문다
let CR=1;                                                // 큰 몸에 남은 몫(I.core 를 뒤따름)
let hooks=[];                                            // 매 걸음 불리는 몸짓들
function step(){
  T+=DT;neutral();
  // 평소에는 원형 그대로 떠 있고 힘을 받을 때에만 변형된다.
  pace=(1+.09*nz(T*.9,7))*V.tempo;
  I.gx+=.05*nz(T*.6,5);I.gy+=.03*nz(T*.6,6);
  drive();for(const h of hooks.slice())if(h.next().done)hooks.splice(hooks.indexOf(h),1);
  // 아래에 말풍선이 있으면 숙이는 몸짓도 그 앞에서 멎는다
  if(V.low<1e4&&I.y>0){const room=Math.max(2,V.low-V.home.y-V.R-8);I.y=room*(1-Math.exp(-I.y/room))}
  // 큰 물방울
  soak();JB*=1-2.2*DT;fence=D.on?0:fence+(1-fence)*DT*7;
  let left=1,far=0,out=0;for(const s of sats)if(s.own&&!s.free){left-=s.a;out+=s.a;far+=s.a*ss((Math.hypot(s.x-M.x,s.y-M.y)/V.R-.05)/.55)}
  // 다 나누어 준 몸은 방울이 돌아온 만큼만 다시 차오른다
  const ct=I.core<CR?I.core:Math.max(CR,Math.min(I.core,out?1-far/out:1));CR+=(ct-CR)*DT*(I.core<CR?22:10);
  const tr=M.hide||V.away?0:V.R*I.rs*CR*Math.sqrt(Math.max(0,left));
  M.vr+=(135*(tr-M.r)-16*M.vr)*DT;M.r=Math.max(0,M.r+M.vr*DT);if(M.r===0&&M.vr<0)M.vr=0;
  const ax=I.k*(C.x+I.x-M.x)-I.c*M.vx,ay=I.k*(C.y+I.y-M.y)-I.c*M.vy,az=I.k*(I.z-M.z)-I.c*M.vz;
  M.vx+=ax*DT;M.vy+=ay*DT;M.vz+=az*DT;M.x+=M.vx*DT;M.y+=M.vy*DT;M.z+=M.vz*DT;
  const sp=Math.hypot(M.vx,M.vy);if(sp>4)axis(I.q,Math.min(.08,sp/3000),M.vx/sp,M.vy/sp,0);          // 달리면 달리는 쪽으로 길어짐
  SL.vx+=(-ax*.030-150*SL.x-5.4*SL.vx)*DT;SL.vy+=(-ay*.030-150*SL.y-5.4*SL.vy)*DT;SL.x+=SL.vx*DT;SL.y+=SL.vy*DT;
  const sl=Math.min(.55,Math.hypot(SL.x,SL.y));if(sl>.004){const g=Math.atan2(SL.y,SL.x);pr(I.q,.10*sl,g);I.gx+=.55*sl*cos(g);I.gy+=.55*sl*sin(g)}
  const tg=Math.min(1,Math.hypot(TG.x,TG.y));if(tg>.004){const g=Math.atan2(TG.y,TG.x);pr(I.q,.028*tg,g);axis(I.q,.060*tg,cos(g),sin(g),0)}TG.x=TG.y=0;
  const w=Math.min(2.4,Math.pow(62/Math.max(M.r,14),1.5)*(V.R/62));
  // 물은 늘어나거나 눌린 채로 머물지 않는다: 바라는 모양이 이어지면 금세 풀려 동그래진다(움직이는 순간에만 늘어난다)
  for(let i=0;i<9;i++){RX[i]+=(I.q[i]-RX[i])*DT/.20;I.q[i]-=.92*RX[i]}
  lim(I.q,0,5,.12,.19);lim(I.q,5,9,.020,.042);
  const Q=M.q,a2=Math.hypot(Q[0],Q[1],Q[2],Q[3],Q[4]),a3=Math.hypot(Q[5],Q[6],Q[7],Q[8]),s2=soft(a2),s3=soft(a3*1.8);
  for(let i=0;i<12;i++){const o=OM[i]*w,z=(ZE[i]+(i<5?.55*a2:i<9?.5*a3:0))*I.damp,q=Q[i];M.v[i]+=(o*o*(i<5?s2:i<9?s3:1)*(I.q[i]-q)-2*z*o*M.v[i])*DT;M.q[i]=q+M.v[i]*DT}
  lim(Q,0,5,.15,.21);lim(Q,5,9,.035,.06);lim(Q,9,12,.03,.05);
  // 작은 방울들
  for(const s of sats.slice()){
    if(s.cap){sip(s);continue}
    s.a+=(s.at-s.a)*Math.min(1,DT*s.ga);if(s.dry&&s.a<4e-4){drop(s);continue}
    if(s.ret){const X=s.x-M.x,Y=s.y-M.y,l=Math.hypot(X,Y)||1,c=X/l,n=Y/l,g=l-reachTo(s,c,n);if(catching(s,g,c,n)){sip(s);continue}s.reel?reel(s,g,c,n):homing(s,g,c,n)}
    else{const mx=s.k*(s.tx-s.x)-s.c*s.vx,my=s.k*(s.ty+(s.lift||0)-s.y)-s.c*s.vy,mz=s.k*(s.tz-s.z)-s.c*s.vz;s.vx+=mx*DT;s.vy+=my*DT;s.vz+=mz*DT;s.x+=s.vx*DT;s.y+=s.vy*DT;s.z+=s.vz*DT}
    s.r=V.R*Math.sqrt(Math.max(0,s.a))*(s.near?1-s.z/440:1);   // near: 앞으로 올수록 크게
    const v=Math.hypot(s.vx,s.vy),t=[0,0,0];if(v>4&&!s.seat)axis3(t,Math.min(.30,v/1700),s.vx/v,s.vy/v,0);
    if(s.st)axis3(t,s.st,0,1,0);
    if(s.tg>.01){axis3(t,.20*s.tg,s.tx0,s.ty0,0)}s.tg=0;lim(t,0,3,.17,.28);
    const o=Math.min(60,15.5*Math.pow(62/Math.max(s.r,8),.9));
    for(let i=0;i<3;i++){s.v[i]+=(o*o*(t[i]-s.q[i])-2*.2*o*s.v[i])*DT;s.q[i]+=s.v[i]*DT}lim(s.q,0,3,.24,.33);
    if(s.ret){const dx=M.x-s.x,dy=M.y-s.y,d=Math.hypot(dx,dy,M.z-s.z);
      if(!s.hit&&M.r>10&&d<M.r*.98){s.hit=1;if(s.byHand)cue?.('join');jolt(s.vx||dx,s.vy||dy,cl(Math.sqrt(s.a)*2.1,.12,1)*s.jolt)}
      if((d+s.r*.9<M.r*.9||d<3)&&!(s.reel&&s.a>.0015)){if(!s.own)M.vr+=30*s.a;if(s.own){M.r=Math.max(M.r,Math.min(V.R*I.rs,Math.hypot(M.r,s.r)));M.vr=Math.max(M.vr,0);CR=Math.max(CR,Math.min(1,M.r/V.R))}drop(s)}}
  }
  gx+=(I.gx-gx)*DT*14;gy+=(I.gy-gy)*DT*14;
  necks();waveStep();
}
/* 돌아오는 방울의 길은 처음부터 끝까지 한 흐름이다. 천천히 떠나 빨라졌다가 가까울수록 느긋해지고(homing), 큰 몸 가까이에서는 그 빠르기를 그대로 이어받아 들어간다(sip).
   도중에 멈추거나 뚝 느려지는 곳이 없다.
   떨어져 있을 때는 이어지지 않는다. 서로 끌려 조금 빨라지고 살짝 길어질 뿐이고, 거의 닿을 만큼 와서야 두 겉면이 마중 나가 가는 목이 생긴다.
   이어지는 때만 늦을 뿐 물은 묽다: 이어지면 목이 금세 벌어지고 느려지지 않은 채 한 덩어리로 빨려 든다. 잇는 폭 kk 가 틈 g 보다 크면 마중 나가고, 2g 를 넘으면 이어진다 */
const reachTo=(s,c,n)=>ext(M,c,n)+ext(s,-c,-n);
const zone=s=>R0()*.62*cl(s.r/17,.66,1);   // 서로 당기기 시작하는 틈
/* 틈이 g 일 때 다가오는 빠르기(초당 px). 여럿이면 가까운 것부터 차례로 닿게 뒤엣것을 조금씩 늦춘다 */
/* up: 보낸 말. 기다리는 길이라 멀수록 훨씬 빨리 오르고, 몸 가까이에서는 다른 방울과 같은 흐름으로 들어간다. 몸이 아직 모이는 중이면 다 모일 무렵에 닿게 조금 늦춘다 */
const UP=.7;   // 보낸 말의 빠르기: 떠나서 이어지고 몸이 꿀렁 받기까지 고르게 이 배로 흐른다
function pacing(s,g){let k=0;for(const o of sats)if(o!==s&&o.ret&&(o.cap||Math.hypot(o.x-M.x,o.y-M.y)-o.r<Math.hypot(s.x-M.x,s.y-M.y)-s.r))k++;
  return Math.min(s.up?1300:470,R0()*(2.9+(s.up?7.5:3.1)*Math.max(0,g-zone(s))/R0()))*s.go1*(s.hy?1.35:1)*(s.up?mix(.40,1,ss((M.r/V.R-.35)/.50)):1/(1+.34*Math.min(k,3)))}
function homing(s,g,c,n){s.rt=(s.rt||0)+DT;const vx=s.vx-M.vx,vy=s.vy-M.vy,v=-(vx*c+vy*n),want=pacing(s,g),e=(want-v)*(v<want?(s.up?20*UP*ss(s.rt*UP/.12):9*ss(s.rt/.30)):13)*DT,f=1-Math.min(1,(3+5*ss(1-g/(R0()*1.6)))*DT);
  const lx=(vx+v*c)*f,ly=(vy+v*n)*f;s.vx=M.vx-c*(v+e)+lx;s.vy=M.vy-n*(v+e)+ly;s.x+=s.vx*DT;s.y+=s.vy*DT;s.vz+=(90*(M.z-s.z)-17*s.vz)*DT;s.z+=s.vz*DT}
/* 바닥에 남은 방울이 당겨져 온다. 붙어 있던 자리에서 먼저 몸 쪽으로 기울고, 떨어지면 미끄러지며 빨라져 몸이 지금 있는 쪽으로 곧장 온다.
   바닥에 있던 물이라 몸이 달린다고 함께 달리지 않는다. 거의 다 와서야 몸의 빠르기에 맞춘다. reel 은 저마다 조금씩 다른 빠르기. 이미 몸 밑에 깔린 것은 그 자리에서 몸에 천천히 섞인다 */
function reel(s,g,c,n){s.rt=(s.rt||0)+DT;if(g<-s.r*.8){s.at=0;s.ga=22}const R=R0(),m=1-ss(g/(R*1.1)),w=Math.min(R*12.5,R*6.8+2.7*Math.max(0,g-zone(s)))*s.reel,f=Math.min(1,16*ss((s.rt-.02)/.17)*DT);
  s.tg=.85*ss(s.rt/.05)*(1-ss((s.rt-.07)/.12));s.tx0=c;s.ty0=n;
  s.vx+=(-c*w+M.vx*m-s.vx)*f;s.vy+=(-n*w+M.vy*m-s.vy)*f;s.x+=s.vx*DT;s.y+=s.vy*DT;s.z+=(M.z-s.z)*DT*6;s.vz=0}
function catching(s,g,c,n){if(s.att||s.kk==null||s.nk===1||s.r<2.5||M.hide||M.r<s.r*1.15||g>zone(s)||g<-s.r*.8)return false;
  const vx=s.vx-M.vx,vy=s.vy-M.vy,l=Math.hypot(s.x+M.vx*DT-M.x,s.y+M.vy*DT-M.y),f=s.up?UP:1,v=Math.max(0,-(vx*c+vy*n))/f,b=R0()*s.go1/f*(s.hy?1.35:1),gL=Math.max(.4,Math.min(g*.62,.32*s.r+.6));
  s.cap={t:0,f,D:l,v,v0:v,b:cl(v,b*2.4,b*3.0),w:cl((-vx*n+vy*c)/l/f,-6,6),th:Math.atan2(n,c),k:0,l:0,r0:s.r,a0:s.a,g0:g,k0:s.kk,gL,gB:Math.min(g,gL+.26*s.r+1.5)};return true}   // gL: 이어지는 틈, gB: 겉면이 마중 나가기 시작하는 틈, f: 때가 흐르는 빠르기
/* 이어져 한 덩어리가 되기까지: 닿을 듯할 때 가는 목이 생기고, 목이 굵어지는 동안(l 0→1) 방울은 목에 매달린 채 천천히 끌려오다가, 다 굵어진 목으로 쑥 빨려 든다.
   목의 굵기는 방울 반지름의 몫으로 정하고, 그 굵기가 나오는 섞임 폭 kk 를 거꾸로 셈한다 */
function sip(s){const p=s.cap,r0=p.r0,ar=cl(Math.sqrt(p.a0)*2.4),dt=DT*pace*p.f;p.t+=dt;p.th+=p.w*dt;p.w*=1-7*dt;
  const c=cos(p.th),n=sin(p.th),R=reachTo(s,c,n),near=ss((p.g0-(p.D-R))/Math.max(1,p.g0-p.gL)),left=cl((p.D-R-p.gL)/Math.max(1,p.g0-p.gL));
  const on=p.l>0||p.D-R<=p.gL;if(on)p.l+=dt/((s.up?.10:.12)*(.75+.25*r0/14));   // 천천히 오는 보낸 말은 목에 매달려 멈칫해 보이지 않게 조금 일찍 굵어진다
  const slow=R0()*(s.up?1.15:.85),suck=ss((p.l-.45)/.75),top=Math.max(p.v0,p.b),brake=Math.sqrt(slow*slow*1.5+Math.max(0,top*top-slow*slow*1.5)*left);
  if(on){const want=mix(slow,p.b*1.12,suck)*mix(1,.55,ss((p.k-.70)/.30));p.v+=(want-p.v)*(want>p.v?24:34)*dt}else p.v=Math.min(p.v+(p.b*1.1-p.v)*9*dt+(p.v>p.b*1.1?1e9:0),brake);   // 다가온 빠르기가 어떻든 고르게 늦춰져, 이어지는 틈에서는 늘 같은 빠르기다
  p.D-=p.v*dt;
  if(on&&p.l<.9)p.D=Math.max(p.D,R+p.gL*(1-p.l*1.15));   // 목이 다 굵어지기 전에 겉면이 밀고 나와도 겹치지 않는다: 그만큼 함께 밀려난다
  const D=p.D,g=D-R;p.k=Math.max(p.k,cl((p.gL-g)/(p.gL+1.9*r0)));   // 이어진 뒤 들어간 만큼
  const k=ss((p.k-.30)/.70);s.at=s.a=p.a0*(1-.80*k);s.r=V.R*Math.sqrt(s.a);
  const y=r0*(.12+.74*ss(p.l*1.05)),neck=2*g+y*y*(1/r0+1/Math.max(M.r,r0));
  s.kk=Math.max(.7,on?mix(Math.max(neck,r0*.60*ss((p.l-.35)/.80)),1.5,ss((p.k-.72)/.28)):mix(Math.min(p.k0,g),neck,ss((p.gB-g)/Math.max(.5,p.gB-p.gL))));
  const pull=near*(1-ss((p.k-.05)/.80));I.rs+=.050*ar*bell(p.k*.92);
  if(!s.hit&&p.k>.24){s.hit=1;if(s.byHand)cue?.('join');jolt(-c,-n,cl(Math.sqrt(p.a0)*2.1,.12,1)*s.jolt*.42)}
  if(p.k>=1||D<M.r*.5||p.t>2.5){if(!s.own)M.vr+=30*s.a;else{M.r=Math.max(M.r,Math.min(V.R*I.rs,Math.hypot(M.r,s.r)));M.vr=Math.max(M.vr,0);CR=Math.max(CR,Math.min(1,M.r/V.R))}drop(s);return}
  TG.x+=c*pull*ar;TG.y+=n*pull*ar;I.x+=c*5*pull*ar;I.y+=n*5*pull*ar;
  const o=15.5*Math.pow(62/Math.max(r0,8),.9)*.8,z=[0,0,0];axis3(z,.20*pull-.24*ss((p.k-.34)/.5),c,n,0);for(let i=0;i<3;i++){s.v[i]+=(o*o*(z[i]-s.q[i])-2*.75*o*s.v[i])*DT;s.q[i]+=s.v[i]*DT}lim(s.q,0,3,.24,.33);
  const X=M.x+c*D,Y=M.y+n*D;s.vx=(X-s.x)/DT;s.vy=(Y-s.y)/DT;s.x=s.tx=X;s.y=s.ty=Y;s.z+=(M.z-s.z)*DT*14;s.vz=0}
/* 시간 도우미 */
function* dur(d,fn){for(let t=0;t<d;t+=DT*pace){fn(t/d,t);yield}}
function* wait(d){for(let t=0;t<d;t+=DT*pace)yield}
function* gather(f=1){for(const s of own())if(!s.ret){s.hy=f>1;s.home()}let t=0;while(own().length&&t<3){t+=DT;yield}for(const s of own())drop(s)}
/* 물의 양 지키기: 타원체로 늘거나 눌려도 부피가 그대로이게 반지름을 맞춘다 */
const vol=(a,b,c,e=0,f=0)=>{const x=1-1.6*(a-.5*c),y=1-1.6*(-a-.5*c),z=1-1.6*c,p=-1.6*b,q=-1.6*e,r=-1.6*f;return Math.pow(cl(x*(y*z-r*r)-p*(p*z-r*q)+q*(p*r-y*q),.12,3),1/6)};
/* 갓 갈라져 겹쳐 있는 방울끼리는 겹친 만큼 부풀려, 갈라지는 순간 물이 줄어 보이지 않게 한다 */
const pack=s=>{if(!s.own||s.r<3)return 1;let k=1;for(const o of sats)if(o!==s&&o.own&&o.r>3){const v=1-Math.hypot(o.x-s.x,o.y-s.y,o.z-s.z)/(s.r+o.r);if(v>0)k+=ss(v)*(o.a/s.a)}return Math.min(2.2,Math.sqrt(k))};
/* 떨어질 때는 목이 가늘어지다 끊기고 끊긴 자리가 되튄다. 닿을 때는 좁게 붙었다가 다리가 넓어진다 */
const R0=()=>V.R;
/* 그쪽 겉면까지의 거리(셰이더의 body 와 같은 식). x,y,z 는 단위 방향 */
const ext=(b,x,y,z=0)=>{const q=b.q,B=b===M;let d=q[0]*(x*x-y*y)+q[1]*2*x*y+q[2]*1.5*(z*z-.3333)+(B?2*z*(q[3]*x+q[4]*y):0);d=1/Math.sqrt(Math.max(1-1.6*d,.2));
  if(B)d+=q[5]*x*(x*x-3*y*y)+q[6]*y*(3*x*x-y*y)+(q[7]*y+q[8]*x)*(5*z*z-1);return b.r*d*(B?vol(q[0],q[1],q[2],q[3],q[4]):vol(q[0],q[1],q[2]))};
function necks(){for(const s of sats){if(s.cap)continue;let g=1e9,n=null;for(const b of[M,...sats])if(b!==s&&b.r>2&&!(s.kin&&s.kin===b.kin)){const X=b.x-s.x,Y=b.y-s.y,Z=b.z-s.z,l=Math.hypot(X,Y,Z)||1,x=X/l,y=Y/l,z=Z/l,d=l-ext(b,-x,-y,-z)-ext(s,x,y,z);if(d<g){g=d;n=b}}
  const base=cl(s.r*.55,1.2,15);if(s.kk==null){s.kk=base;s.att=g<0;s.tt=0}
  if(!n){s.kk=base;continue}
  const m=Math.min(s.r,n.r),gm=(.62*m+4)*(s.pin?1.1:1),tm=.17+.0045*m;const ga=Math.atan2(n.y-s.y,n.x-s.x),cx=cos(ga),cy=sin(ga),ar=Math.sqrt(cl(s.a/(n===M?1:n.a||1)));
  // 목이 이어진 동안 서로 당긴다. 가늘어질수록 힘이 풀리고, 그러다 툭 끊긴다
  if(s.own&&s.nk!==1){let f=0;
    if(s.att&&g>0)f=1-cl(g/gm);else if(!s.att&&s.ret&&g>0&&g<R0()*.42)f=.75*(1-g/(R0()*.42))**2;
    if(f>0){const F=(s.ret?760:s.pin?300:1150)*f*(s.calm??1);s.vx+=cx*F*DT;s.vy+=cy*F*DT;s.tg=f;s.tx0=cx;s.ty0=cy;if(n===M){TG.x-=cx*f*cl(ar*2.4);TG.y-=cy*f*cl(ar*2.4);M.vx-=cx*F*s.a*DT;M.vy-=cy*F*s.a*DT}else{n.vx-=cx*F*ar*.5*DT;n.vy-=cy*F*ar*.5*DT}}}
  if(s.nk===1){s.att=false;s.kk+=(.7-s.kk)*Math.min(1,DT*60);continue}   // 살갗끼리 맞닿은 채 아직 섞이지 않음
  if(g<0){if(!s.att&&s.own&&s.ld==null&&!s.ret)s.kick(1.2*(s.calm??1),ga);s.att=true;s.tt=0}
  else if(s.att){s.tt+=DT*ss(g/(.35*gm));if(g>gm||s.tt>tm){s.att=false;if(s.own){const a=Math.atan2(n.y-s.y,n.x-s.x),f=cl(g/gm);s.kick(-3.4*f*(s.calm??1),a);if(n===M){kick(-3.2*f*ar,a);kick3(1.8*f*ar,a);push(cos(a)*60*f*ar,sin(a)*60*f*ar);drip(-cos(a)*.75,-sin(a)*.75,5*f,.16);}
   else n.kick(-1.6*f*ar*(s.calm??1),a)}}}
  const w=!s.att?base*.5:g<0?base*(s.pin?1.9:1):2*g+.62*m*(1-cl(g/gm))*(1-.9*ss(s.tt/tm))+.6;s.kk+=(Math.min(44,w)-s.kk)*Math.min(1,DT*(s.att?s.pin?170:g<0?12:45:26))}}
/* 고른 몸짓. 몸짓은 물에 주는 힘과 바라는 모양의 차례일 뿐, 늘어나고 끊기고 출렁이는 것은 engine.js 가 만든다.
   박자의 뼈대는 늘 같다: 모으기(조금 반대로) → 버티며 늘어나기 → 툭 놓기 → 크게 한 번, 작게 한두 번 → 잔떨림.
   */
let working=false,onSeat=null;                                                                    // 일하는 중인지, 방울이 줄에 앉았을 때 부를 것
const R=()=>V.R,sgn=()=>Math.random()<.5?-1:1;
const cr=u=>{u=cl(u);return ss(u*2.2)*.28+(1-Math.pow(1-u,2.4))*.72};                               // 버티며 늘어나기: 처음엔 쑥, 갈수록 더디게
const hold=(u,a=.25,b=.75)=>ss(u/a)*(1-ss((u-b)/(1-b)));                                       // 들어가서 머물다 돌아온다
const lean=(a,g)=>{pear(a*.42,g);st(a*1.25,g)};                                                    // 그쪽으로 몸이 쏠린다
/* 끄덕: 무겁게 숙였다가 툭 일어난다 */
const nod=function*(d=1,s=1){yield*dur(.44*s,u=>{const b=ss(u)**1.25;st(-.10*b*d);I.y+=17*b*d;I.z-=14*b*d});push(0,-74*d);kick(2.2*d);yield*wait(.36*s)};
const beat=function*(a=.07,d=.3){kickZ(-.7);yield*dur(d,u=>{const b=bell(Math.pow(u,.75));I.rs+=a*b;I.z-=18*b})};
/* 다른 몸짓과 나란히 도는 자세. 돌려준 함수를 부르면 스르르 풀린다 */
const along=(fn,f=1)=>{let on=true,b=0,v=0;const t0=T;hooks.push((function*(){while(on||Math.abs(b)>.004||Math.abs(v)>.02){v+=(70*f*f*((on?1:0)-b)-11*f*v)*DT;b+=v*DT;fn(b,T-t0);yield}})());return()=>{on=false}};
/* 몸에서 한 방울 따르기: 늘어난 끝이 그대로 방울이 된다 */
const pour=function*(a,d,s,x,y,k=105,c=15){const g=Math.atan2(y-M.y,x-M.x);yield*dur(d,u=>{const e=cr(u);st(.72*s*e,g);pear(.026*e,g);I.x-=cos(g)*6*e;I.y-=sin(g)*6*e});
  const o=ext(M,cos(g),sin(g))-V.R*Math.sqrt(a*.5)*.92,q=add(a,M.x+cos(g)*o,M.y+sin(g)*o,{a0:a*.5,ga:13,vx:cos(g)*70,vy:sin(g)*70});q.go(x,y,0,k,c);
  hooks.push((function*(){yield*dur(.34,u=>{const e=1-ss(u);st(.72*s*e,g);pear(.026*e,g);I.x-=cos(g)*6*e;I.y-=sin(g)*6*e})})());return q};

/* 보는 각도: 정면, 비스듬히, 위에서, 바퀴처럼, 천천히 돌아가며. 바로 앞에 나온 각도는 다시 나오지 않는다 */

const A={};
/* 1. 일하는 중 */
/* 고리와 꼬리물기
   고민하는 동안은 고리: 방울 일곱이 이어졌다 떨어졌다 하며 돈다. 크기·간격·빠르기·흔들림은 이전 아이폰 앱의 고리 값이다.
   일하는 동안은 꼬리물기: 앞이 크고 뒤로 갈수록 작은 여섯이 앞에서부터 한 쌍씩 붙었다 떨어진다.
   넘어갈 때는 모였다 다시 펴지 않는다. 돌던 그대로 앞머리가 고리의 끝 방울을 물어 삼키고, 벌어진 자리가 앞뒤가 된다. 거꾸로도 같은 길을 되짚는다. */
const TAIL=[.345,.27,.315,.215,.255,.165],LAG=[0];for(let i=1;i<6;i++)LAG[i]=LAG[i-1]+(TAIL[i-1]+TAIL[i])/.88+.23;
const RING=[.33,.25,.3,.21,.31,.23,.27],STEP=TAU*.84/6,GAP=TAU-STEP*6,AHEAD=-.62;   // GAP: 앞머리와 끝 방울 사이의 틈. AHEAD: 넘어가며 앞머리가 나아가는 만큼
/* 보는 각도. 다섯 갈래를 한 바퀴 다 돌기 전에는 되풀이하지 않고, 고리와 꼬리물기가 한 주머니를 나눠 써서 고민과 그다음 일도 늘 다른 각도다.
   각도는 고리가 놓인 면의 수직 방향 하나로 둔다. 그래야 도는 도중에 각도가 바뀌어도 방울이 헛돌지 않는다 */
let bag=[],lastLook=-1;
const pickLook=()=>{if(!bag.length){bag=[0,1,2,3,4];for(let i=4;i>0;i--){const j=Math.random()*(i+1)|0;[bag[i],bag[j]]=[bag[j],bag[i]]}if(bag[4]===lastLook)[bag[4],bag[0]]=[bag[0],bag[4]]}return lastLook=bag.pop()};
const seen=[],far=(a,b)=>Math.acos(cl(a[0]*b[0]+a[1]*b[1]+a[2]*b[2],-1,1));   // 바로 앞의 두 각도
const look=(ring,dir,now=0)=>{const v=pickLook();let best=null,most=-1;
  // 같은 갈래라도 자리를 여러 번 뽑아, 앞의 두 각도와 가장 다른 것을 고른다
  for(let k=0;k<10;k++){const o=aim(v,ring,dir),n=o.n(now),d=Math.min(1,...seen.map((q,i)=>far(n,q)/(i?.45:.75)));if(d>most){most=d;best=o}if(d>=1)break}
  seen.unshift(best.n(now));seen.length=Math.min(2,seen.length);return best};
const aim=(v,ring,dir)=>{const m=sgn(),up=Math.random()<.72?1:-1,j=rnd(-.32,.32),f=rnd(.92,1.06),p0=rnd(0,TAU),s=rnd(0,9);   // m: 왼쪽·오른쪽, up: 위에서·아래에서, j·f: 할 때마다 조금씩
  const at=[
    t=>[.35,p0],
    t=>[ring?.66:.60,m*(-.40+j)],
    t=>ring?[1.04+.07*sin(t*1.3),m*(-.16+j*.6+.15*sin(t*.9))]:[.92+.03*sin(t*.6+s),m*(-.14+j)],
    t=>[ring?1.10:.94,m*(1.79+j*.8)],
    t=>ring?[.78+.42*sin(t*.8),p0+dir*.5*t]:[.70+.12*sin(t*.4+s),p0+dir*.10*t]][v];
  const sp=ring?[()=>.85,()=>.85,()=>1.55,()=>1.35,t=>1.15+.5*cos(at(t)[0])][v]:()=>.80;
  return{v,sp,kr:ring?[1,1,1.12,1.06,1][v]:1,ks:ring?[1,1,.86,.86,.92][v]:1,n:t=>{const[a,p]=at(t),q=a*(v===2||v===3?1:f)*up;return[-sin(p)*sin(q),cos(p)*sin(q),cos(q)]}}};
const slerp=(a,b,u)=>{const d=cl(a[0]*b[0]+a[1]*b[1]+a[2]*b[2],-1,1),w=Math.acos(d);if(w<1e-3)return b;const p=sin((1-u)*w)/sin(w),q=sin(u*w)/sin(w);return[0,1,2].map(i=>a[i]*p+b[i]*q)};
/* want() 는 'ring' | 'tail' | 'end' 를 돌려준다. rush: 서둘러 모은다 */
const turn=function*(want,rush=()=>false){
  const first=want()==='tail',dir=sgn(),OPEN=first?1.15:.55;
  let L=look(!first,dir),N=L.n,turned=1,held=0,stay=rnd(11,15),n=N(0),U=Math.abs(n[0])<.9?[1,0,0]:[0,1,0];
  let psi=rnd(0,TAU),t=0,top=0,E1=0,tm=first?1.9:0,bt=first?0:-1.05,spd=L.sp(0),kr=L.kr,ks=L.ks,tail=first;
  const b=(first?TAIL:RING).map(r=>add(r*r*.09,M.x,M.y,{ga:first?8:30,near:1,calm:.3}));
  // 다른 각도로 sec 초에 걸쳐 천천히 돌아간다
  const swing=sec=>{const A=N,B=(L=look(!tail,dir,t)).n,t0=t;turned=0;held=0;stay=rnd(11,15);N=q=>{const u=(q-t0)/sec;turned=Math.min(1,u);return u<1?slerp(A(q),B(q),ss(u)):B(q)}};
  const put=eu=>{
    const w=want();if(w==='tail'&&!tail&&t>.95){tail=true;swing(2.6)}else if(w==='ring'&&tail&&t>1.3){tail=false;swing(2.2)}
    if(w!=='end'){tm=cl(tm+(tail?DT:-DT),0,1.9);if(tail&&tm>1.75)bt+=DT/1.30;if(!tail&&tm<=0)bt=-1.05;held+=DT;if(held>stay&&turned>=1)swing(5.5)}
    spd+=(L.sp(t)-spd)*DT/.55;kr+=(L.kr-kr)*DT/.8;ks+=(L.ks-ks)*DT/.8;psi+=dir*spd*DT;
    n=N(t);const d=U[0]*n[0]+U[1]*n[1]+U[2]*n[2];U=U.map((v,i)=>v-d*n[i]);const l=Math.hypot(...U);U=U.map(v=>v/l);const W=[n[1]*U[2]-n[2]*U[1],n[2]*U[0]-n[0]*U[2],n[0]*U[1]-n[1]*U[0]];
    const join=ss(tm/1.55),k=ss((tm-.80)/.70),e=ss(eu);
    if(k>=1&&b[6]){if(b[6].a<.0015){drop(b[6]);b.length=6}}else if(k<1&&!b[6])b.push(add(.0001,b[0].x,b[0].y,{ga:30,near:1,calm:.3,vx:b[0].vx,vy:b[0].vy,z:b[0].z}));
    // 벌어지기 전에 가운데가 모두 방울로 나뉜다. 한가운데 작은 점이 남았다 제자리에서 사라지지 않게
    I.core=first?1-ss((eu-.10)/.60):Math.max(0,1-1.05*e)*(1-ss((e-.22)/.38));if(eu>=E1&&top<1)M.r*=1-(first?40*ss((eu-.52)/.14):46*ss((e-.60)/.25))*DT;
    const beat=bt>0?bt%6.4:bt,grow=eu>=E1;if(grow)E1=eu;let prev=0;
    b.forEach((s,i)=>{const m=first&&tm>=1.9?1:i===6?join:ss((tm-.07*i)/1.7),g=1-m,q=Math.abs(beat-i),pull=i<5?m*.19*(.5+.5*cos(Math.PI*Math.min(1,Math.min(q,Math.abs(6.4-q))/1.05))):0;
      const open=first?ss((eu-.035*Math.min(i,5))/.79):e,off=i===6?mix(-GAP,AHEAD,join):mix(i*STEP,AHEAD+LAG[i],m);
      const a=psi+dir*(-off+prev-pull+m*.03*sin(1.05*t+i*1.9)+g*.14*sin(1.6*t+i*2.1)*e);prev=pull;
      const rho=(m*(.90+.03*sin(.8*t+i*1.3))+g*kr*(.8+.07*sin(1.1*t+i*1.3)))*R()*open,c=cos(a)*rho,v=sin(a)*rho,z=c*U[2]+v*W[2],f=1-z/440;
      const r0=(RING[i]*ks*(.3+.7*e))**2,sz=i===6?r0*(1-k):i?mix(r0,(TAIL[i]*(first?open:1))**2,m):mix(r0+k*(RING[6]*ks)**2,(TAIL[0]*(first?open:1))**2,ss((tm-1.1)/.8));
      if(grow)s.at=sz;s.ga=first?8:mix(8,30,g);   // 모일 때는 크기를 줄이지 않는다
      s.go(C.x+(c*U[0]+v*W[0])*f,C.y+(c*U[1]+v*W[1])*f,z,mix(110,170,g),mix(18,19,g))})};
  while(t<.6||want()!=='end'){t+=DT;top=Math.min(1,t/OPEN);put(top);yield}
  yield*dur((rush()?.55:.95)*(.35+.65*top),u=>{t+=DT;put(top*(1-.999*u))});
  b.forEach((s,i)=>{s.hit=i>0;s.jolt=.35;if(sats.includes(s))s.home(1.15)});yield*gather();yield*wait(.35)};
/* 2. 쉬는 중 */
A.idle=[
/* 꾸벅 */ function*(){for(const d of[.6,1]){yield*dur(1.75*d,u=>{const b=ss(u)**1.5;I.y+=24*b*d;I.z-=10*b*d;I.rs+=.03*b*d;I.gy+=.22*b*d});push(0,-96*d);kick(1.9*d);if(d===1)plip(0,-.45,5,.18);yield*wait(d<1?.55:.2)}yield*wait(1.5)},
/* 혼자 잔물결 */ function*(){for(const[u,v]of[[-.3,-.25],[.35,.2],[.0,.45]]){plip(u,v,10,.12);kick(-.55,Math.atan2(v,u));push(u*10,v*10);yield*wait(rnd(.6,.95))}yield*wait(1)},
/* 부르르 털기 */ function*(){yield*dur(.38,u=>{const b=cr(u);st(-.06*b);I.y+=7*b;I.rs-=.03*b});push(0,-30);yield*dur(1.05,(u,t)=>{const b=ss(u/.14)*Math.pow(1-u,1.1),w=sin(TAU*(3.3*t+.5*t*t));st(.13*b*w,Math.PI/4);pear(.012*b*sin(TAU*(3.3*t+.5*t*t)-1.1),-.6);I.x+=2.2*b*w});kick(1.2);yield*wait(1.4)},
/* 골골 */ function*(){yield*dur(3.4,(u,t)=>{const b=hold(u,.18,.80)*(.62+.38*sin(t*3.7-1));drip(0,.55,.30*b*sin(t*TAU*4.5),.30);I.rs+=.062*b;I.y+=7*b;I.gy+=.12*b});kick(.9);yield*wait(1.1)},
/* 잠꼬대 */ function*(){const end=along(b=>{I.y+=8*b;I.gy+=.12*b});yield*wait(.75);for(const[a,w]of[[1,.75],[.55,.17],[.95,1.15]]){const g=rnd(0,TAU);kick(1.8*a,g);kick3(.8*a,g);push(cos(g)*34*a,sin(g)*34*a);plip(cos(g)*.5,sin(g)*.5,4.6*a,.16);yield*wait(w)}end();yield*wait(1.5)},
];
/* 3. 내 차례 */
A.ask=[
/* 똑똑 */ function*(){for(const f of[.8,1.12]){yield*dur(.12,u=>{const b=ss(u);I.rs-=.035*b*f;I.z+=12*b*f});kickZ(2.1*f);plip(0,.18,4.6*f,.3);yield*dur(.25,u=>{const b=bell(Math.pow(u,.62));I.rs+=.19*b*f;I.z-=36*b*f;I.y-=3*b})}yield*wait(1.8)},
/* 물결로 부르기 */ function*(){for(let i=0;i<3;i++){const f=1+.32*i;yield*dur(.14,u=>{const b=ss(u);st(-.05*b*f);I.y+=4*b*f});plip(0,.62,3.7*f,.24);push(0,-26*f);kick(-1.0*f);yield*dur(.44,u=>{const b=bell(Math.pow(u,.7));I.rs+=.024*f*b;I.z-=9*f*b})}yield*wait(1.6)},
];
/* 4. 듣는 중: 글자 하나가 들어올 때마다 답한다. h.in 은 쓰기 시작할 때, h.key(칸 띄움) 은 글자마다, h.out 은 다 썼을 때 */
A.hear=[
/* 귀 기울이기 */ ()=>{let end;return{in(){end=along(b=>{I.y+=14*b;I.rs+=.065*b;I.z-=18*b;I.gy-=.18*b})},key(){drip(rnd(-.15,.15),.72,2.9,.17);push(0,10);kick(-.18)},out(){end()}}},
/* 글자마다 톡 */ ()=>({key(){const g=rnd(0,TAU),r=rnd(.1,.7);drip(cos(g)*r,sin(g)*r,5,.16);kick(-.42,g);push(cos(g)*r*9,sin(g)*r*9)},out(){kick(1.1)}}),
/* 가까이 듣기 */ ()=>{let k=0,v=0,w=0,end;return{in(){end=along(b=>{w+=(60*(k-v)-9.5*w)*DT;v+=w*DT;I.rs+=.055*v*b;I.z-=17*v*b;I.y+=3.5*v*b})},key(sp){if(sp){k=Math.min(3,k+1);kickZ(.7);plip(0,.5,3.6,.2)}else drip(rnd(-.12,.12),.7,1.7,.13)},out(){end();kick(1.3)}}},
/* 맞장구 */ ()=>{let k=0;return{key(sp){if(!sp)drip(rnd(-.2,.2),.6,1.9,.14);else hooks.push(k++%2?beat(.065,.30):nod(.55,.55))},out(){hooks.push(nod(.85,.8))},tail:1.6}},
/* 가만히 듣기 */ ()=>{let end;return{in(){end=along(b=>{I.damp=1+3*b;I.rs+=.055*b;I.y+=6*b;I.gy-=.14*b})},key(){drip(0,.8,1.1,.1)},out(){end();hooks.push((function*(){yield*wait(.10);kick(1.9);push(0,-20);plip(0,.2,6,.28)})())},tail:1.8}},
/* 쫑긋 */ ()=>{let n=0,end,left=false;return{lead:.35,in(){hooks.push((function*(){
  yield*dur(.13,u=>{st(-.06*ss(u));I.y+=5*ss(u)});
  if(left)return;
  push(0,-80);kick(2.0);yield*wait(.22);
  if(left)return; // 입력이 끝난 뒤에는 자세를 붙드는 힘을 새로 걸지 않는다.
  end=along((b,t)=>{I.y-=11*b;I.rs+=.03*b;I.gy+=.08*b;I.gx+=.12*b*sin(t*2.2)})
 })())},key(sp){if(sp||n++%4===0){kick(.8);push(0,-9);drip(0,.62,3.6,.16)}},out(){left=true;end&&end()},tail:1.3}},
];
/* 5. 맡길 때: 쓴 말이 한 방울로 맺혀 올라온다.
   웅크렸다 튀어 오르고(lift), 슈웅 휘어 날아와(fly), 숑 빨려 들고, 몸이 꿀렁 받는다(gulp). 몸 앞에서 밀고 당기는 것(near)은 몇 가지에만 있다.
   서두르는 곳은 나는 길과 빨려 드는 순간이다. 웅크림과 휘는 길, 받은 뒤의 출렁임까지 줄이면 그냥 꽂히는 것처럼 보인다 */
let word=null;   // 몸으로 가고 있는 그 말
const GULP=.28/UP,QT=Math.PI/2;
/* 말이 오는 쪽으로 맞는다: 겉면의 어디쯤에 닿을지 */
const dir=()=>QT-cl((V.from.x-M.x)/V.R*.17,-.6,.6);
/* 앞 말풍선의 방울처럼 먼저 들어가는 것이 있으면 가장 가까운 것의 옆으로 비켜 들어간다. 같은 자리로 들어가면 둘이 뭉쳐 울퉁불퉁한 덩어리가 된다. crowd: 그 방울이 있는 쪽, shy: 비켜서 닿을 쪽. 비키는 쪽은 한 번 정하면 바꾸지 않는다 */
const crowd=(s,g=QT)=>{const at=o=>Math.atan2(o.y-M.y,o.x-M.x),far=o=>{const d=at(o)-g;return Math.abs(Math.atan2(sin(d),cos(d)))};
  if(!s.by)s.by=sats.filter(o=>o!==s&&o.ret&&!o.near&&o.r>5&&far(o)<1.7).sort((a,b)=>far(a)-far(b))[0];return s.by&&sats.includes(s.by)?at(s.by):null};
const shy=(s,g)=>{const b=crowd(s,g);s.dg=s.dg||0;if(b!=null){const d=Math.atan2(sin(g-b),cos(g-b));
  s.sd=s.sd||(Math.abs(d)<.85&&Math.abs(b-QT)>.15?Math.sign(QT-b):Math.sign(d)||1);s.dg+=(Math.max(0,.85-d*s.sd)*s.sd-s.dg)*Math.min(1,DT/.05)}return g+s.dg};
const lift=function*(a=.10){const p=V.from,s=word=add(a,p.x,p.y,{a0:.004,ga:26,free:1,up:1,nk:1,vx:0,vy:0});
  p.start?.();if(p.pour)yield*dur(p.pour,u=>{s.at=a*(.03+.97*ss(u));s.go(p.x,p.y,0,620,36)});   // 글이 모여드는 만큼씩 커진다
  yield*dur(.14/UP,u=>{const d=ss((u-.45)/.5);s.st=.12*bell(u*1.6)-.24*d;s.go(p.x,p.y-34+8*d,0,620*UP*UP,36*UP)});return s};
const gone=function*(s,m=2.5){let t=0;while(sats.includes(s)&&t<m){t+=DT;yield}};
/* 몸의 g 쪽, 겉면에서 gap 만큼 떨어진 자리. 몸이 아직 모이는 중이어도 다 모인 크기로 셈한다 */
const beside=(s,g,gap)=>{const d=Math.max(M.r,V.R*.92)+s.r+gap;return[M.x+cos(g)*d,M.y+sin(g)*d]};
const bez=(a,b,c,d,e)=>{const f=1-e;return f*f*f*a+3*f*f*e*b+3*f*e*e*c+e*e*e*d};
/* 슈웅: 처음에 확 치고 나가 몸의 g 쪽으로 휘어 온다. out: 떠날 때, near: 닿을 때 옆으로 부푸는 만큼(몸 반지름의 몫), cut: 다 느려지기 전에 넘겨주는 때 */
const fly=function*(s,g,gap,{out=0,side=0,v=1,cut=.80}={}){
  const g0=g;s.o=[s.x,s.y];   // 떠난 자리. 쉬는 자리가 옮겨지면(carry) 함께 옮긴다
  const at=()=>{const[x0,y0]=s.o,[x,y]=beside(s,g,gap),h=(y0-y)*.42,lo=V.box.l+s.r+6,hi=V.box.r-s.r-6;return[x0,y0,cl(x0+out*V.R,lo,hi),y0-(y0-y)*.40,cl(x+cos(g)*h*.5+side*V.R,lo,hi),y+Math.max(sin(g),.10)*h,x,y]};
  // 휜 길에서도 빠르기가 고르게, 지나온 길이로 셈한다
  const P=at(),W=[0];let ox=s.x,oy=s.y;for(let i=1;i<=20;i++){const e=i/20,x=bez(P[0],P[2],P[4],P[6],e),y=bez(P[1],P[3],P[5],P[7],e);W.push(W[i-1]+Math.hypot(x-ox,y-oy));ox=x;oy=y}
  const L=W[20],d=cl(.17+L/1650,.24,.44)/v/UP,on=e=>{const w=e*L;let i=1;while(i<20&&W[i]<w)i++;return(i-1+(w-W[i-1])/Math.max(1e-6,W[i]-W[i-1]))/20};
  let px=s.x,py=s.y;s.k=s.c=0;s.st=0;
  // 고리나 꼬리물기에서 몸이 아직 모이는 중이면, 다 모일 무렵에 닿게 조금 늦춘다
  for(let t=0;t<d*cut;yield){g=shy(s,g0);t+=DT*V.tempo*mix(.45,1,ss((M.r/V.R-.35)/.45));const u=t/d,e=1-Math.pow(1-Math.pow(u,1.4),2.0),p=on(e);const q=at();
    const x=bez(q[0],q[2],q[4],q[6],p),y=bez(q[1],q[3],q[5],q[7],p);
    s.vx=(x-px)/DT;s.vy=(y-py)/DT;s.x=s.tx=px=x;s.y=s.ty=py=y}s.o=null};
/* 밀고 당기기: 날아온 기세 그대로 몸 앞에서 다가갔다 물러났다 한다. 몸도 그쪽으로 마중 나간다. want: 때마다의 [방향, 틈] */
const near=function*(s,d,want,k=430,c=13,come=1){yield*dur(d/UP,u=>{const[g1,gap]=want(u),g=shy(s,g1),b=come*ss(u/.45);s.go(...beside(s,g,gap),0,k*UP*UP,c*UP);s.tg=.45*b;s.tx0=cos(g);s.ty0=sin(g);
    lean(.045*b,g);I.x+=cos(g)*8*b;I.y+=sin(g)*8*b})};
/* 숑. f 는 빠르기, j 는 몸이 받는 세기 */
const slurp=(s,f,j)=>{s.nk=0;s.jolt=j;s.home(f*UP)};
/* 꿀렁: 받은 쪽으로 눌렸다가 불룩 되솟는다 */
const gulp=function*(s,g,a=1){yield*gone(s);yield*dur(.34/UP,u=>{const b=bell(Math.pow(u,.8));I.rs+=.045*a*b;I.x-=cos(g)*7*a*b;I.y-=sin(g)*7*a*b;I.z-=10*a*b});yield*wait(.4)};
/* 돌아오는 길을 옆으로 부드럽게 휜다: 모두 더해 초당 w 만큼 민다 */
const sway=(s,w,d=.42)=>hooks.push(dur(d,u=>{if(s.ret&&!s.cap)s.vx+=w*Math.PI/2/d*bell(u)*DT}));
/* 늘 한 덩이로 간다. 가지마다 다른 것은 은은하게: 옆으로는 몸 반지름의 절반 안에서만 휘고, 받은 몸은 한 번만 꿀렁한다 */
A.send=[
/* 곧장 쏙 */ function*(){const s=yield*lift(),q=sgn(),g=dir()+q*rnd(.05,.20);yield*fly(s,g,0,{out:q*.28,side:-q*.10,cut:.70});slurp(s,2.0,1.4);yield*gulp(s,g,.7)},
/* 들어갈락 말락 */ function*(){const s=yield*lift(),q=sgn(),g=dir()+q*.08;yield*fly(s,g,11,{out:-q*.28});yield*near(s,.26,u=>[g-q*.14*ss(u),u<.30?9:u<.62?16:8],480,19);slurp(s,2.3,1.3);yield*gulp(s,g-q*.14,.7)},
/* 마중 나가기 */ function*(){const s=yield*lift(),q=sgn(),g=dir()+q*.08;const end=along(v=>{lean(.045*v,g);I.y+=14*v;I.x+=cos(g)*8*v},UP);yield*fly(s,g,6,{out:q*.22,cut:.74});slurp(s,2.1,1.5);yield*gone(s);end();push(0,-26);yield*gulp(s,g,.7)},
/* 쭈욱 빨려들기 */ function*(){const s=yield*lift(.11),q=sgn(),g=dir()+q*.10;yield*fly(s,g,20,{out:q*.25});yield*near(s,.15,u=>[g,mix(19,24,u)],420,25,1.2);slurp(s,2.8,1.2);yield*gulp(s,g,.8)},
/* 꿀꺽 꾸벅 */ function*(){const s=yield*lift(),q=sgn(),g=dir()+q*.15;yield*fly(s,g,0,{out:-q*.35,side:q*.10,v:1.1,cut:.72});slurp(s,2.2,1.3);yield*gone(s);yield*nod(.45,.9/UP);yield*wait(.3)},
];
for(const i of[1,3])A.send[i].lingers=true;   // 몸 앞에서 밀고 당기는 둘
/* 6. 나눌 때: 큰 물방울에서 갈라져 일 줄로 */
const ROWA=()=>(V.bead/V.R)**2,sit=i=>onSeat&&onSeat(V.rows[i]);
const seat=(s,i)=>{const r=V.rows[i];s.own=true;s.go(r.x,r.y,0,88,13.5);s.row=i;s.at=Math.min(s.at,(12/V.R)**2);s.ga=5};
const landed=function*(){const w=sats.filter(s=>s.row!=null&&s!==V.rows[s.row].b);let t=0;while(w.some(s=>!s.ld)&&t<1.8){t+=DT;for(const s of w)if(!s.ld&&Math.hypot(s.x-s.tx,s.y-s.ty)<5){s.ld=1;sit(s.row);s.kick(-4.5)}yield}
  for(const s of w){const r=V.rows[s.row];if(r.out){drop(s);continue}sit(s.row);if(r.b)drop(r.b);r.b=s;s.own=false;s.ga=5;s.at=ROWA();s.row=null}};
A.split=[
/* 쑥 갈라지기 */ function*(){const n=V.rows.length;for(let i=n-1;i>=0;i--){const s=yield*pour(.12,.38,.27,C.x-rnd(-12,14),C.y+R()*1.75);yield*wait(.36);seat(s,i);yield*wait(.10)}yield*landed();yield*wait(.4)},
/* 디딤돌 */ function*(){const n=V.rows.length,r0=V.rows[0],s=yield*pour(.10,.36,.26,mix(C.x,r0.x,.35),C.y+R()*1.35,120,15);yield*wait(.26);
  for(let i=0;i<n;i++){const r=V.rows[i],x0=s.x,y0=s.y;yield*dur(i?.40:.38,u=>{const h=(i?21:-4)*bell(u);s.st=(i?.14:0)*bell(u);s.go(mix(x0,r.x+(i<n-1?1:0),u),mix(y0,r.y,u*u*(i?1:.4)+u*(i?0:.6))-h,0,1400,70)});s.st=0;s.kick(-8);sit(i);if(i<n-1){const k=add(ROWA(),s.x,s.y,{a0:.004,ga:12,vx:0,vy:0});k.go(r.x,r.y,0,200,22);k.row=i;k.ld=1;s.at-=.03;yield*wait(.12)}else{s.row=i;s.ld=1;s.go(r.x,r.y,0,120,15)}}yield*landed();yield*wait(.4)},
/* 빗방울처럼 흐르기 */ function*(){const n=V.rows.length,r0=V.rows[0],s=yield*pour(.085,.40,.22,r0.x,r0.y-4,46,10.5);let t=0;while(Math.hypot(s.x-r0.x,s.y-r0.y+4)>6&&t<1.4){t+=DT;yield}
  for(let i=0;i<n;i++){const r=V.rows[i],y0=s.y;if(i)yield*dur(.66,u=>{const e=u-.152*sin(TAU*u);s.st=.16*bell(cl((u-.25)/.6));s.go(r.x+1.5*sin(u*7),mix(y0,r.y,e),0,900,56)});s.st=0;sit(i);if(i<n-1){const k=add(ROWA(),r.x,r.y,{a0:.006,ga:10,vx:0,vy:0});k.go(r.x,r.y,0,200,22);k.row=i;k.ld=1;s.at-=.022}else{s.row=i;s.ld=1;s.go(r.x,r.y,0,120,14);s.kick(-4)}yield*wait(.07)}yield*landed();yield*wait(.4)},
/* 내려가서 셋으로 */ function*(){const n=V.rows.length,m=(V.rows[0].y+V.rows[n-1].y)/2,x=V.rows[0].x+12,s=yield*pour(.19,.44,.27,x,m,44,10);yield*wait(.86);yield*dur(.20,u=>{s.st=.24*cr(u)});s.st=0;const a=.19/n;s.at=s.a=a;const b=[s];for(let i=1;i<n;i++)b.push(add(a,s.x,s.y+(i===1?8:-8),{a0:a,vx:0,vy:0}));
  if(n===3){seat(b[1],2);seat(b[2],0);seat(b[0],1)}else{seat(b[1],1);seat(b[0],0)}for(const q of b){q.k=75;q.c=11.5}yield*landed();yield*wait(.4)},
/* 하나씩 배웅 */ function*(){const n=V.rows.length;for(let i=n-1;i>=0;i--){const s=yield*pour(.085,.36,.20,C.x-R()*.35,C.y+R()*1.6,115,15);yield*wait(.34);seat(s,i);yield*dur(.44,u=>{const b=bell(u);I.y+=11*b;st(-.09*b);I.gx-=.2*b;I.gy+=.12*b})}yield*landed();yield*wait(.4)},
];
/* 7. 끝났을 때: 일 방울이 돌아와 안긴다 */
const back=function*(jo=1.3,via){const r=V.done,s=add(ROWA(),r.x,r.y,{a0:ROWA(),free:1,vx:0,vy:0,jolt:jo});if(r.b){r.b.at=r.b.a=0;if(r.gone){r.b.dry=1;r.b=null}}s.at=.05;s.ga=5;s.kick(4);yield*dur(.20,u=>{s.st=-.22*bell(u)});s.st=0;if(via)yield*via(s);else s.home(.9);yield*gone(s)};
const restore=()=>{const b=V.done.b;if(b&&!b.dry)b.at=ROWA()};
A.done=[
/* 안기기 */ function*(){yield*back(2);yield*dur(1.5,u=>{const b=bell(Math.pow(u,.75));I.rs+=.06*b;I.y-=7*b;I.z-=10*b});restore();yield*wait(.4)},
/* 안기고 꾸벅 */ function*(){yield*back(1.6);yield*wait(.34);yield*nod(1.05);restore();yield*wait(.4)},
/* 꼭 안아 주기 */ function*(){yield*back(1,function*(s){s.go(C.x-R()*.5,C.y+R()*1.5,0,46,9);yield*dur(.44,u=>{const e=cr(u);lean(.06*e,1.9);I.y+=17*e});s.home(.85)});yield*dur(1.8,(u,t)=>{const b=hold(u,.18,.66);I.rs+=.075*b;I.z-=20*b;I.damp=1+.6*b;drip(0,.2,.22*b*sin(t*TAU*4.5),.36)});kick(1.5);kickZ(.8);restore();yield*wait(.4)},
/* 콕 찍고 안기기 */ function*(){yield*back(1.7,function*(s){const p=q=>s.go(C.x-R()*.42,C.y+(M.r*.90+s.r)*q,0,95,14);s.nk=1;p(1.03);yield*wait(.46);plip(-.36,.72,5.5,.16);push(5,-24);kick(-.9,-1.1);s.kick(-4);p(1.46);yield*wait(.36);s.nk=0;s.home(.95)});yield*dur(1.1,u=>{const b=bell(Math.pow(u,.75));I.rs+=.055*b;I.y-=6*b});restore();yield*wait(.4)},
/* 말랑 박수 */ function*(){yield*back(1.3);yield*wait(.26);for(const a of[1,1,.7]){kick(2.7*a);push(0,-30*a);I.damp=1.2;yield*wait(.30)}restore();yield*wait(.4)},
];
/* 8. 만질 때 (손가락이 닿은 자리 u,v: 물방울 반지름 기준). 앞의 넷이 갈라지기, 뒤의 넷은 갈라진 방울이 돌아오는 동안 또 만졌을 때 */
/* 갈라지기: 누른 자리 반대쪽으로 작은 방울이 하나나 둘 떨어졌다가, 가까이 머물다 돌아와 당겨 붙는다. 셋 이상은 갈라지지 않는다.
   way 는 방향과 떠나는 때: 나란히 · 양옆 · 차례로 */
let KIN=0;   // 함께 갈라진 갈래의 번호. 갈래끼리는 서로 당겨 붙지 않는다
const BOX=()=>({l:V.box.l+6,r:V.box.r-6,t:V.box.t+10,b:V.box.b-10});
const splash=function*(n,tot,way,g0){const R=V.R,sd=sgn(),gap=rnd(.80,1.05),turn=sd*rnd(.16,.28),w=Array.from({length:n},()=>rnd(.55,1)),q=w.reduce((s,v)=>s+v*v,0),kin=++KIN,box=BOX();let live=n;
  const rem=R*Math.sqrt(1-tot);
  w.forEach((v,i)=>{const a=v*v/q*tot,r=R*Math.sqrt(a),[off,late]=way(i,n,sd,gap),g=g0+off+rnd(-.11,.11),c=cos(g),s=sin(g),stay=rnd(.32,.44)+i*rnd(.18,.26);
    let d=rem+r*1.6+5+R*(.15+.17*Math.random());
    if(c<0)d=Math.min(d,(C.x-box.l-r)/-c);if(c>0)d=Math.min(d,(box.r-r-C.x)/c);if(s<0)d=Math.min(d,(C.y-box.t-r)/-s);if(s>0)d=Math.min(d,(box.b-r-C.y)/s);
    hooks.push((function*(){yield*wait(late);const o=R*.50,p=add(a,M.x+c*o,M.y+s*o,{a0:a*.35,ga:20,vx:c*(d-o)*7.4,vy:s*(d-o)*7.4,k:62,c:14.5});p.kin=kin;p.jolt=.75;p.go(C.x+c*d,C.y+s*d);
      yield*dur(stay,u=>{if(!p.ret)p.go(C.x+cos(g+turn*u)*d,C.y+sin(g+turn*u)*d)});if(!p.ret)p.home(.9);yield*gone(p,3);live--})())});
  while(live>0)yield};
/* 갈라진 방울이 아직 나와 있을 때 또 만지면: 곧장 돌아온다. 큰 몸은 누른 자리에서 출렁인다 */
const regroup=()=>{for(const s of own()){s.hy=1;if(!s.ret)s.home()}};
/* 빈 곳을 톡: 그쪽으로 작은 방울 하나가 다녀온다 */
const flick=function*(x,y){const R=V.R,box=BOX(),g=Math.atan2(y-C.y,x-C.x),c=cos(g),s=sin(g),r=R*rnd(.12,.18),a=(r/R)**2,o=R*.72;
  const d=Math.max(R*1.35,Math.min(Math.hypot(x-C.x,y-C.y)*rnd(.85,1),R*1.9,c<0?(C.x-box.l-r)/-c:c>0?(box.r-r-C.x)/c:1e4,s<0?(C.y-box.t-r)/-s:s>0?(box.b-r-C.y)/s:1e4));
  kick(1.5,g);push(c*62,s*62);const p=add(a,M.x+c*o,M.y+s*o,{a0:a*.4,ga:18,vx:c*(d-o)*7,vy:s*(d-o)*7,k:52,c:13.5,jolt:.8});p.go(C.x+c*d,C.y+s*d);yield*wait(rnd(.40,.70));if(!p.ret)p.home(.95);yield*gone(p,3)};
const WAY=[(i,n,sd,gap)=>[sd*(i-(n-1)/2)*gap,0],(i,n,sd,gap)=>[sd*(i%2?1:-1)*(.55+gap),.03*i],(i,n,sd,gap)=>[sd*(i-(n-1)/2)*gap*1.15,.15*i]];
const burst=(k,n)=>function*(u,v){const h=Math.hypot(u,v),g=(h>.1?Math.atan2(-v,-u):rnd(0,TAU))+rnd(-.3,.3),kk=rnd(.85,1.2);
  plip(u*.8,v*.8,7*kk,.18);kick(-1.8*kk,g);push(cos(g)*28*kk,sin(g)*28*kk);yield*splash(n,rnd(.036,.050)*(n>1?1.75:1),WAY[k],g);yield*wait(1.1)};
A.touch=[
/* 나란히 둘 */ burst(0,2),
/* 양옆으로 둘 */ burst(1,2),
/* 차례로 둘 */ burst(2,2),
/* 하나만 톡 */ burst(0,1),
/* 물결 */ function*(u,v){const g=Math.atan2(v,u);plip(u*.8,v*.8,13,.17);kick(-1.5,g);kick3(.7,g);push(-u*16,-v*16);yield*wait(.4)},
/* 간지럼 */ function*(u,v){for(let i=0;i<4;i++){const f=1-i*.20;kick(2.8*f*(i%2?1:-1),Math.PI/4);kick3(.7*f*(i%2?-1:1),2.4);push(rnd(-8,8)*f,-26*f);if(i%2===0)drip(rnd(-.4,.4),rnd(-.4,.4),3*f,.2);yield*wait(.175)}yield*wait(.4)},
/* 말랑 튕기기 */ function*(u,v){const g=Math.atan2(v,u);kick(-5.2,g);kick3(-2.0,g);push(-u*96,-v*96);plip(u*.8,v*.8,8.5,.2);yield*wait(.4)},
/* 퍼지는 떨림 */ function*(u,v){kick(-.9,Math.atan2(v,u));yield*dur(1.35,(q,t)=>{const b=ss(q/.12)*Math.pow(1-q,.8);drip(u*.85*(1-q),v*.85*(1-q),.36*b*sin(t*TAU*5),.24+.10*q);st(.11*Math.min(1,q*2.4)*b*sin(t*TAU*3.1),.8)});kick(.7);yield*wait(.4)},
];

/* 10. 나타날 때 */
A.born=[
/* 맺혔다 차오름 */ function*(){M.x=C.x;M.y=C.y;M.hide=false;yield*dur(.72,u=>{I.rs*=.03+.97*ss(u)});kick(.7);yield*wait(.5)},
];
/* 손: 끌기·누르기·지나간 자리. D 는 손이 데려간 만큼, dent 는 눌린 깊이 */
const D={x:0,y:0,vx:0,vy:0,tx:0,ty:0,on:false};let dent=0,dentV=0,dentAt=[0,0],pressed=false,held=0;
/* 지나간 자리. 바닥에는 물이 걸리는 데가 드문드문 있어서, 몸이 지나가면 거기 걸린 물만 몇 방울 남는다. 그래서 줄지어 서지 않고
   지나간 너비 안에 흩어지고, 크기도 사이도 제각각이다. 뒤끝이 뿔처럼 길게 끌리지 않게, 몸 밑에 있던 것이 뒤 가장자리에서 드러나며 바로 떨어진다. 한 번에 많아야 넷이다.
   남은 것은 그 자리에 가만히 붙어 있다가 몸이 멈추면 당겨진다. 당기는 힘은 가까운 데부터 먼 데로 퍼지고, 저마다 몸이 있는 쪽으로 곧장 미끄러져 온다(reel). 지나온 길을 밟지 않는다.
   d 는 미끄러진 길, need 는 다음 자리까지의 길, r 은 거기 남을 방울의 반지름, b 는 가운데에서 비켜난 만큼(반지름에 대한 몫), slow 는 몸이 느려진 뒤 지난 시간, last 는 앞엣것이 떠난 때.
   out 은 나와 있는 것: t 는 떨어진 뒤, age 는 생긴 뒤 지난 시간, life 는 계속 끌고 다닐 때 남아 있을 시간, go 는 떠날 때 */
const TR={on:false,d:0,need:0,r:0,b:0,slow:0,last:0,out:[]};
const spot=f=>{const u=Math.random(),big=Math.random()<.38;TR.d=0;TR.r=big?rnd(8.4,12.4):2.8+4.2*u*u;TR.b=.36*(rnd(-1,1)+rnd(-1,1));TR.need=V.R*Math.min(2.6,.22-.92*Math.log(1-.95*Math.random()))*f};
function shed(r,x,y){
  if(TR.out.some(o=>Math.hypot(o.s.x-x,o.s.y-y)<V.R*Math.sqrt(o.s.at)+r+3))return false;   // 이미 남은 방울 위에는 겹쳐 남지 않는다
  const a=(r/V.R)**2,s=add(a,x,y,{a0:a*.5,ga:30,vx:M.vx*.10,vy:M.vy*.10,k:0,c:24,jolt:1.1,pin:true,kin:-1});
  if(!sats.includes(s))return false;
  s.byHand=true;cue?.('drip');TR.out.push({s,t:0,age:0,life:rnd(.9,1.7),go:0});return true}
function trailStep(){
  const R=V.R,on=D.on,sp=Math.hypot(M.vx,M.vy);
  if(TR.out.length)TR.out=TR.out.filter(o=>sats.includes(o.s));
  if(on&&!TR.on)spot(.8);TR.on=on;
  if(on&&!M.hide){const f=ss((sp/R-.7)/2.2);TR.d+=sp*f*DT/(1+sp/(R*16));   // 빨리 지날수록 얇게 스쳐 사이가 멀어진다
    if(TR.d>TR.need&&sp>R*1.4&&TR.out.length<4&&own().length===TR.out.length){const h=Math.atan2(-M.vy,-M.vx)+Math.asin(TR.b),q=M.r-TR.r*1.5;if(shed(TR.r,M.x+cos(h)*q,M.y+sin(h)*q))spot(1);else TR.d-=R*.2}}
  TR.slow=!on||sp<R*1.3?TR.slow+DT:0;
  for(const o of TR.out){const s=o.s;if(s.ret)continue;
    const X=s.x-M.x,Y=s.y-M.y,l=Math.hypot(X,Y)||1,c=X/l,n=Y/l,g=l-reachTo(s,c,n);o.age+=DT;if(!s.att)o.t+=DT;
    if(o.t>.10&&g<s.r*.4+3&&(M.vx-s.vx)*c+(M.vy-s.vy)*n>15||s.att&&o.age>.30){s.home(1.9);s.reel=1;continue}   // 몸이 되돌아와 닿거나 끝내 떨어지지 못한 것은 그대로 먹힌다
    if(!TR.slow&&o.t<o.life)o.go=0;
    else if(!o.go&&o.t>.14&&(TR.slow>.05||T-TR.last>.16))o.go=T+(TR.slow?.07+Math.max(0,g)/(R*26)*rnd(.75,1.25):0);
    if(o.go&&T>=o.go){s.home(2.25);s.reel=rnd(.90,1.14);TR.last=T}}}
/* 방울이 여럿 나와 있을 때 만지면: 누른 자리에서 퍼져 나갔다가 제 길로 돌아온다 */
const poke=(u,v)=>{const x=M.x+u*V.R,y=M.y+v*V.R;for(const s of own()){const dx=s.x-x,dy=s.y-y,d=Math.hypot(dx,dy)||1,f=210*Math.exp(-d/(V.R*2.2));s.vx+=dx/d*f;s.vy+=dy/d*f;s.kick(3.2*(Math.random()<.5?-1:1),Math.atan2(dy,dx))}kick(-1.6);drip(u,v,8)};
function handStep(on){
  const k=D.on?420:66,c=D.on?38:10.8;D.vx+=(k*(D.tx-D.x)-c*D.vx)*DT;D.vy+=(k*(D.ty-D.y)-c*D.vy)*DT;D.x+=D.vx*DT;D.y+=D.vy*DT;C.x=V.home.x+D.x;C.y=V.home.y+D.y;
  if(D.on){I.k=300;I.c=25;const x=C.x-M.x,y=C.y-M.y,d=Math.hypot(x,y);if(d>1){const f=Math.min(1,d/(M.r*.55+1));TG.x+=x/d*f;TG.y+=y/d*f}}   // 손끝에 붙어 끌려가고 뒤가 무겁게 남는다
  dentV+=(420*((on?1:0)-dent)-(on?34:26)*dentV)*DT;dent=Math.max(0,dent+dentV*DT);
  // 오래 누를수록 납작해지고, 떼면 손끝에 잠깐 붙었다 떨어진다
  if(on){held+=DT;const h=1-Math.exp(-held*3.2);I.rs+=.022*h-.03;disc(-.075*h,0,0,1)}
  else if(held){const h=.55+.45*Math.min(1,held*2.5),g=Math.atan2(dentAt[1],dentAt[0]),e=Math.min(1,Math.hypot(...dentAt)*1.6);held=0;hooks.push(dur(.11,u=>{const f=bell(u*.62+.2)*h;TG.x+=cos(g)*f*e;TG.y+=sin(g)*f*e;I.z-=16*f}))}
  trailStep()}
/* 고르기: 무슨 일이 있었는지를 받아 몸짓을 고른다. 한 벌을 다 돌기 전에는 같은 몸짓이 다시 나오지 않고, 벌이 바뀔 때도 잇달아 나오지 않는다 */
let act=null,reaction=null,playing='',base='idle',hush=false,nextAt=4,ear=null,keyAt=0,late=0;
const deck={},lastOf={},queue=[],BUSY=['send','split','done','born'];
A.part=A.touch.splice(0,4);A.speak=[0,1,2];A.take=[0,1,2,3];
const pick=(k,ok=()=>true)=>{
 let d=deck[k]||[];
 if(!d.some(ok)){d=A[k].map((_,i)=>i);for(let i=d.length-1;i>0;i--){const j=Math.random()*(i+1)|0;[d[i],d[j]]=[d[j],d[i]]}if(d.length>1&&d[0]===lastOf[k])d.push(d.shift())}
 const r=d.splice(Math.max(0,d.findIndex(ok)),1)[0];deck[k]=d;return lastOf[k]=r
};
function drive(){
 handStep(pressed);
 if(reaction){if(reaction.next().done)reaction=null}
 else if(act){const a=act;if(a.next().done&&act===a)act=null}
}
const plant=r=>{
 if(r.out)return;
 if(!r.b||!sats.includes(r.b)||r.b.dry)r.b=add(ROWA(),r.x,r.y,{own:false,seat:1,a0:0,ga:8,vx:0,vy:0,k:900,c:60})
};
/* 하던 나누기를 거둔다: 아직 못 앉은 줄에는 방울이 제자리에서 맺힌다 */
const settleRows=()=>{for(const r of V.rows){for(const s of sats)if(s.row!=null&&s!==r.b)s.row=null;plant(r);onSeat&&onSeat(r)}V.rows=[]};
function begin(m,make,o={}){
 settleRows();playing=m;reaction=null;V.tempo=o.tempo||1;working=m==='spin';if(o.rows)V.rows=o.rows;if(o.done)V.done=o.done;
 if(m!=='born')M.hide=false;
 act=(function*(){
  // 보낸 말은 기다리지 않는다: 나와 있던 방울이 돌아오는 동안 함께 오른다
  if(own().length){hooks.push(dur(.4,()=>calm(.965)));if(m==='send')regroup();else yield*gather(1.8)}
  if(m==='send')yield*sent(make());else if((yield*made(make()))&&m==='done')restore();
  if(m==='split'){for(const r of V.rows){if(r.out){dropRow(r);continue}plant(r);r.b.seat=1}V.rows=[]}
  if(m!=='hear')yield*gather();
  playing='';V.tempo=1;nextAt=T+rnd(3.5,8);o.then&&o.then()
 })()
}
/* 보낸 말이 몸에 들어왔고 이어서 돌 참이면, 한 번 꿀렁 받은 뒤 그 출렁임 그대로 돌기 시작한다 */
const sent=function*(it){word=null;let t=0;while((!word||(sats.includes(word)?1:(t+=DT)<GULP&&!hurry())||!spins(base)&&!hurry())&&!it.next().done)yield};
/* 다음 말이 기다리면, 방울이 모두 제자리에 든 뒤의 여운은 건너뛴다 */
const hurry=()=>queue[0]?.[0]==='send'&&!own().length;
const made=function*(it){while(!it.next().done){yield;if(hurry())return true}};
/* 한 번 나오고 바탕으로 돌아가는 몸짓. 앞의 것이 끝나야 다음 것이 나온다 */
function play(m,o={}){queue.push([m,o]);if(queue.length>4){const[k,x]=queue.shift();if(k==='split')for(const r of x.rows){plant(r);onSeat&&onSeat(r)}x.then&&x.then()}}
function next(){
 const[m,o]=queue.shift();if(m==='call'){o.then();return}
 const n=o.rows?.length;if(o.from)V.from=o.from;
 // "내려가서 셋으로"는 줄이 둘·셋일 때만, 줄을 차례로 밟는 둘은 줄이 둘~넷일 때만
 const i=o.only??pick(m,i=>m==='send'?!own().length||!A.send[i].lingers:m!=='split'||i===0||i===4||(i===3?n>1&&n<4:n>1&&n<5));
 begin(m,A[m][i],{tempo:m==='split'?1+.2*Math.max(0,n-3):1,...o})
}
const spins=m=>m==='think'||m==='work';   // think: 고민하는 고리, work: 일하는 꼬리물기. 둘 사이는 모이지 않고 이어진다
function mood(m,quiet){hush=quiet;if(m===base)return;const was=base;base=m;if(spins(was)){if(!spins(m))working=false}else if(m==='ask')nextAt=T+.3}
/* 가만히 숨만 쉬는 때인가. 참이면 초당 30번만 그려도 눈에 띄지 않는다 */
const quiet=()=>!act&&!reaction&&!hooks.length&&!D.on&&!pressed&&dent<.01&&!own().length&&wE<1e-3&&Math.hypot(M.vx,M.vy)<6;
/* 쓰는 동안 듣는다. 글자마다 답하고, 한동안 안 쓰면 거둔다 */
function listen(space){
 keyAt=T;
 if(!ear){if(D.on||BUSY.includes(playing))return;const e=A.hear[pick('hear')]();ear=e;begin('hear',function*(){});e.in&&e.in()}
 else ear.key(space)
}
function unhear(){if(!ear)return;const e=ear;ear=null;e.out&&e.out();nextAt=T+4}
function advance(sec,most=.05){
 late+=Math.min(sec,most);while(late>=DT){step();late-=DT}
 V.rows.forEach((r,i)=>{if(!r.in&&sats.some(s=>s.row===i&&Math.hypot(s.x-r.x,s.y-r.y)<7)){r.in=1;onSeat&&onSeat(r)}});   // 방울이 닿는 대로 그 줄의 글이 나온다
 if(ear&&T-keyAt>4)unhear();
 if(D.on||pressed)return;
 if(queue.length&&!BUSY.includes(playing)){
  unhear();working=false;
  if(queue[0][0]!=='call'||!act&&!own().length&&M.r>V.R*.7)next();else V.tempo=2.6;   // 말이 기다리면 하던 것을 서둘러 모은다
  return
 }
 if(playing||ear||hush||reaction)return;
 if(spins(base)){if(!own().length)begin('spin',()=>turn(()=>!working?'end':base==='think'?'ring':'tail',()=>queue.length>0))}
 else if(T>nextAt&&quiet())begin(base,A[base][pick(base)])
}
/* 손 */
/* 누르면 작은 방울이 하나나 둘 떨어졌다가 모인다. 갈라진 방울이 나와 있을 때 또 누르면 곧장 돌아오고 몸은 출렁인다.
   일하느라 돌고 있을 때는 누른 자리에서 퍼졌다가 제 길로 돌아온다 */
function tap(u,v){
 dentAt=[u,v];const whole=!own().length,k=whole?'part':'touch';
 if(!whole&&!reaction||M.r<V.R*.5){poke(u,v);return}
 regroup();reaction=A[k][pick(k)](u,v)
}
/* 빈 곳을 누르면 작은 방울 하나가 그쪽으로 다녀온다 */
const toward=(x,y)=>{if(!own().length&&!reaction&&!BUSY.includes(playing)&&M.r>V.R*.6)hooks.push(flick(x,y))};
const press=(u,v)=>{dentAt=[u,v];pressed=true;drip(u*.85,v*.85,5,.13)};
function drag(x,y){
 pressed=false;D.tx=x;D.ty=y;if(D.on)return;
 D.on=true;act=reaction=ear=null;playing='';working=false;V.tempo=1;hooks=[];M.hide=false;settleRows();for(const s of sats)if(!s.seat&&!s.dry){s.own=true;s.home(1.15)}
}
const release=()=>{pressed=false;if(!D.on)return;D.on=false;D.tx=D.ty=0;kick(1.4,Math.atan2(D.y,D.x));nextAt=T+3};
/* 말풍선이 될 방울: 몸에서 흘러나와 x,y 에 앉으면 landed 를 부른다. 곧장 흘러나오거나, 매달렸다 똑 떨어지거나, 옆으로 휘어 나온다.
   touched: 눌러서 꺼낼 때. 살짝 되튀며 나온다 */
function speak(x,y,r,landed,touched){
 if(touched){kick(1.6);push(0,-30)}
 const kind=pick('speak'),a=(r/V.R)**2,g=mix(Math.atan2(y-M.y,x-M.x),Math.PI/2,rnd(.35,.75)),cx=cos(g),cy=sin(g),near=(s,gap,k,c)=>s.go(M.x+cx*(M.r+r+gap),M.y+cy*(M.r+r+gap),0,k,c);
 hooks.push((function*(){
  if(touched)yield*wait(.05);
  const from=(d,st,gap,k,c)=>pour(a,d,st,M.x+cx*(M.r+r+gap),M.y+cy*(M.r+r+gap),k,c);let s;
  if(kind===1){s=yield*from(.36,.30,1,90,15);s.own=false;yield*dur(.20,u=>{s.st=.18*cr(u);near(s,1+7*u*u,90,15);lean(.07*(1-u),g)});s.st=0}
  else{s=yield*from(.25,.27,5,130,18);s.own=false;yield*wait(.07)}
  s.free=1;
  // 떨어져 나온 빠르기를 그대로 이어받아 빠르기 0 으로 앉는다. bend: 옆으로 휘는 만큼
  const x0=s.x,y0=s.y,vx=s.vx,vy=s.vy,d=cl(.2+Math.hypot(x-x0,y-y0)/800,.24,.4),bend=kind===2?sgn()*V.R*.34*16:0;s.k=s.c=0;
  yield*dur(d,u=>{const h=(1+2*u)*(1-u)**2,m=u*(1-u)**2*d,p=-6*u*(1-u)/d,q=(1-u)*(1-3*u),w=u*(1-u);
   s.x=s.tx=h*x0+m*vx+(1-h)*x+bend*w*w;s.y=s.ty=h*y0+m*vy+(1-h)*y;s.vx=p*(x0-x)+q*vx+bend*2*w*(1-2*u)/d;s.vy=p*(y0-y)+q*vy});
  drop(s);landed()
 })())
}
/* 말풍선이 모인 방울을 그 빠르기 그대로 이어받아 들인다. 곧장, 느긋이 흔들리며, 옆으로 휘어, 큰 몸이 마중 나가며 */
function take(x,y,r,vx=0,vy=-90){
 const a=(r/V.R)**2,kind=pick('take'),g=Math.atan2(y-C.y,x-C.x),cx=cos(g),cy=sin(g),s=add(a,x,y,{a0:a,free:1,vx,vy,jolt:.9}).home([1,.82,1.08,1][kind]);
 if(kind===1||kind===2)sway(s,sgn()*V.R*(kind===1?1.4:4.2),.36);
 if(kind===3)hooks.push(dur(.75,u=>{const e=bell(u);lean(.05*e,g);I.x+=cx*13*e;I.y+=cy*13*e}))
}
/* 자리: 쉬는 자리가 옮겨지면 물 전체를 그대로 나르고, 줄이 옮겨지면 그 줄의 방울만 나른다 */
const carry=(x,y)=>{const dx=x-V.home.x,dy=y-V.home.y;if(!dx&&!dy)return;V.home.x=x;V.home.y=y;C.x+=dx;C.y+=dy;M.x+=dx;M.y+=dy;for(const s of own())if(s.row==null){s.x+=dx;s.tx+=dx;s.y+=dy;s.ty+=dy;if(s.o){s.o[0]+=dx;s.o[1]+=dy}}};
const moveRow=(r,x,y)=>{const dx=x-r.x,dy=y-r.y;if(!dx&&!dy)return;r.x=x;r.y=y;const i=V.rows.indexOf(r);for(const s of sats)if(s===r.b||i>=0&&s.row===i){s.x+=dx;s.tx+=dx;s.y+=dy;s.ty+=dy}};
const dropRow=(r,edge=false)=>{
 r.out=true;
 const s=r.b;if(!s)return;
 if(edge)drop(s);
 else{s.own=false;s.at=0;s.ga=12;s.dry=1}
 r.b=null
};
function resize(r){
 if(!(r>0)||V.R===r)return;
 const scale=r/V.R;
 M.r*=scale;M.vr*=scale;V.R=r;
 // 갈라진 방울이 줄에 닿은 뒤에도 여운이 끝나야 seat가 된다. 그 사이에도 줄 크기를 유지한다.
 for(const s of sats)if(s.seat||V.rows.some(row=>row.b===s)){s.a/=scale*scale;s.at/=scale*scale}
}
/* 하던 것을 모두 거두고 가만히 놓는다. r 이 0 이면 없는 채로 */
function still(x,y,r){
 act=reaction=ear=null;hooks=[];sats.length=queue.length=0;V.rows=[];playing='';working=pressed=false;V.tempo=1;late=0;nextAt=T+4;
 V.home={x,y};C.x=M.x=x;C.y=M.y=y;Object.assign(M,{z:0,vx:0,vy:0,vz:0,r,vr:0,hide:!r});M.q.fill(0);M.v.fill(0);RX.fill(0);KB.fill(0);PB.fill(0);H0.fill(0);HV.fill(0);wE=JB=0;CR=1;
 Object.assign(D,{x:0,y:0,vx:0,vy:0,tx:0,ty:0,on:false});dent=dentV=held=0;Object.assign(TR,{on:false,d:0,need:0,slow:0,run:false,path:[],out:[]})
}
/* 동작 줄이기: 줄의 방울을 바로 제 크기로 */
const fix=()=>{if(V.away)M.r=0;else if(!M.r&&!M.hide)M.r=V.R;for(const s of sats){s.a=s.at;s.r=V.R*Math.sqrt(s.a)}};
/* 그릴 값: 방울마다 자리·반지름과 늘어남·섞임 폭. 맨 앞이 큰 물방울 */
const shape=(b,k)=>({b,x:b.x,y:b.y,z:b.z,r:b.r*(b===M?vol(b.q[0],b.q[1],b.q[2],b.q[3],b.q[4]):pack(b)*vol(...b.q)),q:b.q,k,own:b===M||b.own});
/* 몸짓이 커도 판 위 끝과 입력창(또는 말풍선)에 닿기 전에 부드럽게 멎는다. 자리가 넉넉하면 그대로 둔다. 손으로 끄는 동안은 손을 따른다 */
const edgeOff=(d,room)=>{const L=Math.max(3,room),a=.6*L;return d<=a?d:a+(L-a)*(1-Math.exp(-(d-a)/(L-a)))};
const keep=(y,r)=>{
 const free=y<0?V.home.y-V.box.t-r*1.05:Math.min(V.low,V.box.b)-V.home.y-r*1.05;
 return y+(Math.sign(y)*edgeOff(Math.abs(y),free-3)-y)*fence
};
function drops(){
 const priority=s=>s.dry?0:s.seat?3:s.row!=null?2:1;
 const list=sats.length>17?[...sats].sort((a,b)=>priority(b)-priority(a)).slice(0,17):sats;
 const main=shape(M,14);
 if(!D.on&&!pressed)main.y+=V.lift||0;
 main.y=V.home.y+keep(main.y-V.home.y,main.r);
 return [main,...list.map(s=>{
  const d=shape(s,s.kk??cl(s.r*.55,1.2,15));
  // 갈라진 방울은 첫 글줄 위에서 왼쪽 물방울 칸으로 휘어 내려간다.
  const lane=V.lane;
  if(s.row!=null&&V.rows[s.row]?.out)d.r=0;
  if(playing==='split'&&lane&&!s.seat){
   const bend=ss((d.y+1.4*d.r-lane.top+V.R*1.4)/(V.R*1.4));
   d.x=mix(d.x,Math.min(d.x,lane.x),bend);
   d.r=mix(d.r,Math.min(d.r,V.bead*1.22),bend)
  }
  if((s.seat||playing==='split')&&d.y+d.r>V.floor)d.r=0;
  return d
 })]
}
const touchAt=()=>{if(dent<.01)return[0,0,0,0];const[u,v]=dentAt,r=M.r,d=Math.min(.92,Math.hypot(u,v));return[M.x+u*r,M.y+v*r,M.z-Math.sqrt(1-d*d)*r-21+13*dent,20]};
return{V,M,get fence(){return fence},add,sats,own,advance,mood,play,hear:listen,unhear,tap,toward,poke,press,drag,release,speak,take,carry,moveRow,dropRow,plant,still,resize,fix,quiet,drops,touchAt,call:then=>play('call',{then}),bow:()=>{if(!own().length)hooks.push(nod(.8))},
 knock:()=>{if(base==='ask')nextAt=T+.2},seat:f=>{onSeat=f},slopes:()=>{if(wE<1e-5)return null;waveGrad();return GR},gloss:()=>[gx,gy],busy:()=>BUSY.includes(playing)||queue.length>0,now:()=>playing}
}
/* 말풍선 하나의 물. 길이는 화면 px. 방울 하나에서 옆으로 달리고 아래로 차오르며 납작하게 눕고, 거둘 때는 다시 방울로 모여 끌려간다.
   fr 은 1 이면 둥근 방울, 0 이면 가운데가 맑은 납작한 물. 위쪽 가운데가 붙은 채 커지고 준다 */
function waterPill(){
 const S=u=>{u=Math.max(0,Math.min(1,u));return u*u*(3-2*u)},SMALL=30;
 let on=0,w=0,h=0,vw=0,vh=0,r0=15,fr=0,amp=.18,age=0,x=0,y=0,vx=0,vy=0,fromW=0,fromH=0,ink=false,rest=true;
 const part=(W,H,s)=>Math.max(0,Math.min(1,(w*h-s*s)/Math.max(W*H-s*s,1)));
 return{
  open(r){
   if(!on){r0=r;w=h=2*r;vw=240;vh=70;fr=1;x=y=0}   // 모이던 중이면 그 크기에서 다시 퍼진다
   on=1;age=0;amp=.3;ink=rest=false
  },
  lay(){on=1;age=9;w=h=vw=vh=fr=x=y=0;ink=rest=true},
  /* 거두기: 이미 물이 되어 있을 때만 참 */
  close(){if(on!==1||w<8){on=0;return false}on=2;age=x=y=vx=vy=0;fromW=w;fromH=h;ink=false;return true},
  off(){on=0},
  /* W,H: 누웠을 때의 크기. to: 끌려갈 자리(위쪽 가운데에서 잰 px). 다 모이면 그 방울을 돌려준다 */
  step(dt,W,H,to){
   if(!on)return null;age+=dt;
   if(on===2){
    if(age>.04)for(let i=0;i<2;i++){const d=dt/2;vw+=(420*(SMALL-w)-34*vw)*d;w=Math.max(8,w+vw*d);vh+=(420*(SMALL-h)-34*vh)*d;h=Math.max(8,h+vh*d)}
    fr=Math.max(fr,(1-part(fromW,fromH,SMALL))**1.25);
    const e=S(Math.max(0,Math.min(1,(age-.04)/.46))**1.5),nx=to.x*e,ny=(to.y-h/2)*e;if(dt>0){vx=(nx-x)/dt;vy=(ny-y)/dt}x=nx;y=ny;
    if(age<.15||(Math.abs(w-h)>=5||Math.max(w,h)>=40)&&age<.28)return null;
    on=0;return{x,y:y+h/2,vx,vy,r:Math.max(9,Math.min(19,Math.min(w,h)/2))}
   }
   if(!fr&&!w){w=W;h=H}
   const soft=age<.9;
   for(let i=0;i<2;i++){const d=dt/2;vw+=((soft?150:300)*(W-w)-(soft?16.5:29)*vw)*d;w+=vw*d;vh+=((soft?112:300)*(H-h)-(soft?14.5:29)*vh)*d;h+=vh*d}
   if(fr>0){fr=Math.max(0,Math.min(fr,(1-part(W,H,2*r0))**1.25*(1-S((age-.5)/.45))));if(fr<.004)fr=0}
   if(fr<.2)ink=true;
   x*=Math.exp(-dt*14);y*=Math.exp(-dt*14);amp+=(.18-amp)*Math.min(1,dt*3);
   rest=!fr&&Math.abs(vw)+Math.abs(vh)<.5&&Math.abs(W-w)+Math.abs(H-h)<.2;
   return null
  },
  get on(){return on>0},get moving(){return on>0&&!rest},get ink(){return ink},
  shape:()=>({w,h,x,y,fr,amp,age}),clip:(W,H)=>[Math.max(0,W-w),Math.max(0,H-h)]
 }
}
/* 물 그리기: 이전 물방울의 빛깔을 조금 더 맑게(CLEAR). 줄에 앉은 작은 방울은 맑게 하면 흐려 보여 본래 진하기를 지킨다(clr). 방울 하나하나가 아니라 이어진 물의 겉면을 빛줄기로 찾는다.
   비치는 것은 둘 중 하나다. 글이나 줄을 덮지 않은 물은 종이 몫만 덜어 내 진짜 화면이 그대로 보이고, 덮은 물(uSee)은 seeThrough 가 본떠 둔 그림을 앱과 같은 식으로 휘어 보인다. */
const WATER=`#version 300 es
precision highp float;precision highp int;
uniform float uH,uPx,uDark,uWaveOn,uAA;uniform vec3 uPaper;uniform vec2 uGloss,uE;uniform int uN,uMain;
uniform vec4 uB[18],uS[18],uL3,uTouch,uAt;uniform vec3 uL4,uLow;uniform float uSee;uniform sampler2D uWave,uSeen;out vec4 o;
const vec2 L=vec2(-.552,-.834);const float CLEAR=.6;uint near;float clr;
float smin(float a,float b,float k){float h=clamp(.5+.5*(b-a)/k,0.,1.);return mix(b,a,h)-k*h*(1.-h);}
float fall(float a,float b,float x){return 1.-smoothstep(b,a,x);}
// 방울 하나. 겉면은 실제 물방울이 떠는 모양(구면 조화 2·3·4차)의 합이다
float body(int i,vec3 q){
 vec4 b=uB[i],s=uS[i];vec3 c=q-b.xyz;float l=length(c),r=b.w;
 if(l>r*1.9+6.+s.w*1.3)return l-r*1.5;
 vec3 n=c/max(l,1e-3),m=n*n;
 float d=s.x*(m.x-m.y)+s.y*2.*n.x*n.y+s.z*1.5*(m.z-.3333);
 if(i==uMain)d+=2.*n.z*(uE.x*n.x+uE.y*n.y);
 d=1./sqrt(max(1.-1.6*d,.2))-1.;
 if(i==uMain){
  d+=uL3.x*n.x*(m.x-3.*m.y)+uL3.y*n.y*(3.*m.x-m.y)+(uL3.z*n.y+uL3.w*n.x)*(5.*m.z-1.);
  d+=uL4.x*(m.x*m.x-6.*m.x*m.y+m.y*m.y)+uL4.y*4.*n.x*n.y*(m.x-m.y)+uL4.z*2.*(dot(m,m)-.6);
 }
 return(l-r*(1.+d))*.88;
}
float map(vec3 q){
 float d=1e4;
 for(int i=0;i<uN;i++)if((near>>uint(i)&1u)==1u)d=smin(d,body(i,q),uS[i].w);
 if(uTouch.w>0.)d=-smin(-d,length(q-uTouch.xyz)-uTouch.w,12.);
 return d;
}
// 옆에서 본 겉면이 동그라미보다 얼마나 나왔는지. body 와 같은 식(n.z=0)이라 그림자가 물의 모양을 그대로 따른다
float edge(int i,vec2 c){
 vec2 u=c/max(length(c),1e-3),m=u*u;vec4 s=uS[i];
 float d=1./sqrt(max(1.-1.6*(s.x*(m.x-m.y)+2.*s.y*u.x*u.y-.5*s.z),.2));
 if(i==uMain)d+=uL3.x*u.x*(m.x-3.*m.y)+uL3.y*u.y*(3.*m.x-m.y)-uL3.z*u.y-uL3.w*u.x+uL4.x*(m.x*m.x-6.*m.x*m.y+m.y*m.y)+uL4.y*4.*u.x*u.y*(m.x-m.y)+uL4.z*2.*(dot(m,m)-.6);
 return d;
}
// 종이에 지는 그림자. 방울마다 제 모양대로 지고, 겹치는 곳은 더 진한 쪽을 따라 매끈하게 이어진다(더하면 검게 맺히고, 섞어 나누면 이가 빠진다)
vec4 shade(vec2 p,float swell){
 float all=0.,ca=0.,d2=1e4;
 for(int i=0;i<uN;i++){
  vec4 b=uB[i];if(b.w<1.2)continue;
  vec2 c=p-b.xy;float r=b.w,h=max(-b.z,-r*.4),up=max(h,0.);vec4 e=abs(uS[i]);
  float most=r*(1./sqrt(max(1.-1.6*(e.x+e.y+.5*e.z),.2))+(i==uMain?swell:0.))+max(.97*r+.69*up,8.+1.25*max(e.w,1.5));if(dot(c,c)>most*most)continue;   // 그림자가 닿지 않는 방울
  float op=1./(1.+.012*up),Re=r+up*.5;
  vec2 f=vec2(.24,.46)*r+vec2(.22,.40)*h,c1=c-f,c2=c-vec2(.06,.18)*r,c3=c-f*1.5;
  float big=smoothstep(0.,7.,r)*op,s=fall(.45,-.75,(length(c1)-r*edge(i,c1))/Re)*(.35*op+.65*big)*.75+fall(.30,-.05,(length(c2)-r*edge(i,c2)+up*.35)/Re)*.588*big,g=fall(.55,0.,length(c3)/(r*edge(i,c3)))*big;
  if(i==uMain){
   float rt=r*.68,bt=smoothstep(4.,30.,rt)*op;vec2 k1=c-f*.68,k2=c-vec2(.06,.18)*rt,k3=c-f*1.02;
   s+=fall(1.45,.25,length(k1)/(rt*edge(i,k1)))*(.35*op+.65*bt)*.75+fall(1.30,.95,length(k2)/(rt*edge(i,k2)))*.588*bt;
   g+=fall(.55,0.,length(k3)/(rt*edge(i,k3)))*bt;
  }
  s=min(s,1.);s*=s;s*=s;all+=s*s;ca=max(ca,g);d2=smin(d2,length(c)-r*edge(i,c),max(uS[i].w,1.5));
 }
 float sh=min(sqrt(sqrt(sqrt(all))),1.),halo=uDark*fall(7.,0.,d2)*.13*(1.-.45*clr);ca=min(ca,1.);
 float a=mix(.17*sh*(1.-.22*clr)-.16*ca*sh,.03*sh+.14*ca*(1.-.3*clr)+halo,uDark);
 a*=1.-uLow.z*smoothstep(uLow.x-uLow.y,uLow.x,p.y);   // 입력창 앞에서 옅어져 쓰는 글에는 지지 않는다
 return vec4(vec3(uDark)*a,a);
}
// 물 너머의 화면. 그림이 없는 자리는 종이. 가장자리에서는 몇 배로 눌리므로 눌린 만큼 고르게 읽는다
vec3 under(vec2 p){vec2 u=(p-uAt.xy)/uAt.zw;if(any(lessThan(u,vec2(0.)))||any(greaterThan(u,vec2(1.))))return uPaper;vec2 g=2./uAt.zw,dx=clamp(dFdx(u),-g*8.,g*8.),dy=clamp(dFdy(u),-g*8.,g*8.);vec4 t=textureGrad(uSeen,u,dx,dy);return t.rgb+uPaper*(1.-t.a);}
void main(){
 vec2 p=vec2(gl_FragCoord.x,uH-gl_FragCoord.y)/uPx;near=0u;
 float z0=1e4,z1=-1e4,far=1e4,Rm=0.,cw=1e-6,cr=0.,swell=length(uE)+dot(abs(uL3),vec4(1.,1.,4.,4.))+dot(abs(uL4),vec3(1.,1.,.8));
 for(int i=0;i<uN;i++){
  vec4 b=uB[i],q=uS[i];if(b.w<1.2)continue;bool big=i==uMain;
  vec2 c=p-b.xy;float cg=1.+max(length(c)-b.w,0.);cg=1./(cg*cg);cw+=cg;cr+=cg*b.w;float st=abs(q.x)+abs(q.y)+abs(q.z),rr=dot(c,c);
  float R=b.w*(1./sqrt(max(1.-1.6*(st+(big?length(uE):0.)),.2))+(big?swell:0.))+q.w*.6+2.,reach=b.w*1.9+6.+q.w*1.3;
  if(rr<reach*reach)near|=1u<<uint(i);
  if(rr<R*R){float dz=sqrt(R*R-rr);z0=min(z0,b.z-dz);z1=max(z1,b.z+dz);}
  float h=max(-b.z,-b.w*.4);
  far=min(far,length(c-vec2(.20,.40)*b.w-vec2(.22,.40)*h)-b.w*(1.+st+(big?swell:0.))-q.w*.6-1.);Rm=max(Rm,b.w+max(h,0.)*.5);
 }
 clr=CLEAR*smoothstep(13.,30.,cr/cw);
 vec4 col=vec4(0.),water=vec4(0.);float a=0.,dm=1e4;
 if(z1>z0){
  float tt=0.,pd=1e4,lm=1e4,te=z1-z0;bool hit=false,up=false;vec3 q=vec3(p,z0),qm=q;
  for(int i=0;i<56;i++){
   q=vec3(p,z0+tt);float d=map(q);
   if(d<dm){dm=d;qm=q;}if(d<.16){hit=true;break;}
   if(d>pd&&!up)lm=min(lm,pd);up=d>pd;pd=d;tt+=max(d*.86,.12);if(tt>te)break;
  }
  a=hit?1.:clamp(1.-dm/uAA,0.,1.);
  if(a>0.){
   if(!hit)q=qm;
   vec2 e=vec2(.6,-.6);vec3 n=normalize(e.xyy*map(q+e.xyy)+e.yyx*map(q+e.yyx)+e.yxy*map(q+e.yxy)+e.xxx*map(q+e.xxx)),n0=n;
   if(uWaveOn>0.){
    vec2 g=(q.xy-uB[uMain].xy)/uB[uMain].w;float own=fall(1.02,.90,length(g));
    if(own>0.)own*=fall(5.,0.,abs(body(uMain,q)));
    if(own>0.)n=normalize(n+vec3(texture(uWave,g/2.4+.5).rg*uWaveOn*own,0.));
   }
   vec3 n1=normalize(mix(n,n0,.68));   // 창 모양 반짝임은 덜 흔들려 조각나지 않는다
   float nz=clamp(-n.z,0.,1.),rim=pow(1.-nz,2.2+.9*clr),thin=1.-clr,lf=dot(n.xy,L),pit=0.;
   vec3 rf=uSee>0.?under(p-n.xy*(1.5+.52*clamp(-q.z,0.,70.))*.74*smoothstep(0.,.45,nz)):uPaper,cl=rf*(1.-rim*(.20+.42*smoothstep(-.4,1.,lf)));
   cl*=1.-.07*thin*smoothstep(0.,.9,lf)*(1.-rim);cl+=.16*rim*smoothstep(.1,1.,-lf);
   vec3 cd=rf+rim*(.30+.55*smoothstep(-.3,1.,lf))+.22*rim*smoothstep(.2,1.,-lf)+thin*(.05+.12*smoothstep(-.1,1.,n.y)*(1.-rim*.6)*nz+.06*smoothstep(.3,1.,-lf)*nz);
   if(uTouch.w>0.){
    pit=fall(1.3,.35,length(p-uTouch.xy)/uTouch.w)*smoothstep(-6.,0.,uTouch.w-length(q-uTouch.xyz));
    cl*=1.-pit*(.04+.17*smoothstep(-.1,.6,-lf));cd+=pit*(.02+.18*smoothstep(-.1,.6,lf));
   }
   vec3 c=mix(cl,cd,uDark),r=reflect(vec3(0.,0.,1.),n);
   float env=-r.y>0.?mix(mix(.78,.22,uDark),mix(1.,.92,uDark),-r.y):mix(mix(.78,.22,uDark),mix(.42,.05,uDark),r.y);
   c=mix(c,vec3(env)*mix(uPaper,vec3(1.),uDark),(.02+.98*pow(1.-nz,4.5))*mix(.35,.5,uDark));
   c*=exp(-.048*thin*nz*mix(.65,.35,uDark));
   if(hit&&lm<1.4)c=mix(c,mix(c*.74,c+.34,uDark),clamp(1.-lm/1.4,0.,1.)*.85);
   vec2 g=reflect(vec3(0.,0.,1.),n1).xy-uGloss*.55;
   float box=fall(.21,.12,abs(g.x+.50))*fall(.27,.16,abs(g.y+.64)),dot2=fall(.10,.03,length(g-vec2(.56,.62))),glow=fall(.5,0.,length(g-vec2(-.5,-.64)));
   float gleam=clamp((box*.95+dot2*.5)*(1.-pit),0.,1.);
   c=mix(c,mix(c*.9,c+.06,uDark),glow*.6*mix(1.,thin,uDark)*(1.-box));c=clamp(mix(c,vec3(1.),gleam),0.,1.);
   vec3 lim=min((c+.00001)/(uPaper+.00001),(1.00001-c)/(1.00001-uPaper));
   float pass=min(.94*(1.-gleam)*(1.-.5*rim),min(lim.r,min(lim.g,lim.b)));
   water=uSee>0.?vec4(c,1.):vec4(max(c-uPaper*pass,0.),1.-pass);
  }
 }
 if(a<1.&&far<max(.62*Rm,14.))col=shade(p,swell);
 o=mix(col,water,a);
}`;
/* 말풍선의 물. 누워 있을 때는 가운데가 맑은 종이라 글이 또렷하고 테두리의 빛만 물이다. 서 있는 동안(fr)만 방울처럼 빛줄기로 찾는다 */
const PILL=`#version 300 es
precision highp float;
uniform float uH,uPx,uDark,uT;uniform vec3 uPaper;uniform vec4 uP,uQ;out vec4 o;
const vec2 L=vec2(-.552,-.834);
float fall(float a,float b,float x){return 1.-smoothstep(b,a,x);}
float slab(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return min(max(q.x,q.y),0.)+length(max(q,0.))-r;}
float ripple(vec2 c){return(sin(c.x*.028+uT*1.5)*sin(c.y*.08-uT*1.2)*1.4+sin(c.x*.05-uT*2.1)*.4+sin(c.y*.13+uT*2.4)*.3)*uQ.z*(1.-uQ.x);}
float map(vec3 q){
 vec2 c=q.xy-uP.xy,u=c/uP.zw;float fr=uQ.x,mn=min(uP.z,uP.w),run=0.;
 if(fr>.004&&fr<.996){float d=length(c+vec2(0.,uP.w-mn));run=12.*fr*(1.-fr)*sin(d*.034-uQ.y*8.)*smoothstep(0.,36.,d);}
 float s=slab(c,uP.zw,mix(min(19.,mn),mn,fr))-ripple(c)-run*.2,th=mix(min(13.,mn*.72)*(1.+.07*uQ.z*(1.-fr)*sin(uT*1.5)),min(mn,26.),fr);
 float fill=clamp(1.-u.x*u.x,0.,1.)*clamp(1.-u.y*u.y,0.,1.),dome=max(2.,th*(1.+(.45+.5*fr)*fill*fill)+run);
 vec2 w=vec2(s+dome,abs(q.z));return min(max(w.x,w.y),0.)+length(max(w,0.))-dome;
}
// 테두리의 빛(rgb)과 그것이 보이는 정도. 평평한 가운데는 0
vec4 look(vec3 n,float box,float dot2,float glow){
 float e=pow(1.-clamp(-n.z,0.,1.),1.25),lf=dot(n.xy,L),side=smoothstep(-.4,1.,lf),away=smoothstep(0.,1.,-lf),inner=smoothstep(.06,.4,e)*fall(.98,.55,e)*away,gleam=(box*.95+dot2*.5)*.8;
 vec3 c=mix(uPaper*(1.-e*(.115+.26*side))+.22*inner+.03*away*e,uPaper+e*(.145+.30*side)+.10*e*away+.075*inner,uDark);
 c=mix(c,mix(c*.9,c+.06,uDark),glow*.5*(1.-box));
 return vec4(mix(c,vec3(1.),gleam),clamp(e*1.7+inner*1.2+gleam*1.2+glow*.15,0.,1.));
}
void main(){
 vec2 p=vec2(gl_FragCoord.x,uH-gl_FragCoord.y)/uPx,c=p-uP.xy;float fr=uQ.x,mn=min(uP.z,uP.w),r=mix(min(19.,mn),mn,fr),s0=slab(c,uP.zw,r),d0=s0,a=0.,lm=1e4;
 vec3 n=vec3(0.,0.,-1.),clear=uPaper+uDark*.045*(1.-uPaper);bool hit=false;
 if(fr<.004){
  s0-=ripple(c);d0=s0;a=clamp(1.-max(s0,0.)/1.3,0.,1.);
  if(s0>-16.&&a>0.){
   vec2 q=abs(c)-uP.zw+r,u=c/uP.zw,g=(q.x>0.&&q.y>0.?normalize(q):q.x>q.y?vec2(1.,0.):vec2(0.,1.))*sign(c);
   float fill=clamp(1.-u.x*u.x,0.,1.)*clamp(1.-u.y*u.y,0.,1.),dome=max(2.,min(13.,mn*.72)*(1.+.07*uQ.z*sin(uT*1.5))*(1.+.45*fill*fill)),k=clamp((s0+dome)/dome,0.,1.);
   n=vec3(g*k,-sqrt(max(1.-k*k,0.)));
  }
 }else if(s0<9.){
  float tt=0.,dm=1e4,pd=1e4;bool up=false;vec3 q=vec3(p,-58.),qm=q;
  for(int i=0;i<48;i++){
   q=vec3(p,-58.+tt);float d=map(q);
   if(d<dm){dm=d;qm=q;}if(d<.35){hit=true;break;}
   if(d>pd&&!up)lm=min(lm,pd);up=d>pd;pd=d;tt+=d*.72;if(tt>116.)break;
  }
  d0=hit?-1.:dm;a=hit?1.:clamp(1.-dm/1.3,0.,1.);
  if(a>0.){if(!hit)q=qm;vec2 e=vec2(.9,-.9);n=normalize(e.xyy*map(q+e.xyy)+e.yyx*map(q+e.yyx)+e.yxy*map(q+e.yxy)+e.xxx*map(q+e.xxx));}
 }
 float sh=min(fall(9.,-5.,slab(c-vec2(2.,5.)*(1.+.8*fr),uP.zw-vec2(1.,2.),r))*smoothstep(-2.,3.,s0)*mix(.56,.8,fr),1.),sa=mix(.17*sh,.03*sh+fall(7.,0.,d0)*step(0.,d0)*.09,uDark);
 vec4 col=vec4(vec3(uDark)*sa,sa);
 if(a>0.){
  vec3 f=reflect(vec3(0.,0.,1.),n);float nz=clamp(-n.z,0.,1.),lf=dot(n.xy,L);
  float box=fall(.21,.12,abs(f.x+.50))*fall(.27,.16,abs(f.y+.64)),dot2=fall(.10,.03,length(f.xy-vec2(.56,.62))),glow=fall(.5,0.,length(f.xy-vec2(-.5,-.64)));
  vec4 m=look(n,box,dot2,glow);float g=smoothstep(0.,.42,fr);
  if(g>0.){   // 아직 서 있는 물은 방울과 같은 빛
   float rim=pow(1.-nz,2.2),flat2=smoothstep(.55,.9,nz)*2.4*fr*(1.-fr),tl=clamp(lf,-.5,.5);
   vec3 l=uPaper*(1.-rim*(.20+.42*smoothstep(-.4,1.,lf)));l*=1.-.07*smoothstep(0.,.9,lf)*(1.-rim);l+=.16*rim*smoothstep(.1,1.,-lf);
   vec3 k=uPaper+rim*(.30+.55*smoothstep(-.3,1.,lf))+.22*rim*smoothstep(.2,1.,-lf)+.4*(.05+.12*smoothstep(-.1,1.,n.y)*(1.-rim*.6)*nz+.06*smoothstep(.3,1.,-lf)*nz);
   vec3 w=mix(l,k,uDark);float env=-f.y>0.?mix(mix(.78,.22,uDark),mix(1.,.92,uDark),-f.y):mix(mix(.78,.22,uDark),mix(.42,.05,uDark),f.y);
   w=mix(w,vec3(env)*mix(uPaper,vec3(1.),uDark),(.02+.98*pow(1.-nz,4.5))*mix(.35,.5,uDark));
   if(hit&&lm<1.4)w=mix(w,mix(w*.74,w+.34,uDark),clamp(1.-lm/1.4,0.,1.)*.85);
   w=mix(w,mix(w*.9,w+.06,uDark),glow*.6*(1.-box));w=mix(w,vec3(1.),box*.95+dot2*.5);
   w=mix(w*(1.-flat2*(.62*max(tl,0.)+.10*max(-tl,0.))),w+flat2*(.50*max(-tl,0.)+.12*max(tl,0.)),uDark);
   m=vec4(mix(m.rgb,w,g),mix(m.a,1.,g));
  }
  col=mix(col,vec4(clamp(mix(clear,m.rgb,m.a),0.,1.),1.),a);
 }
 o=col;
}`;
/* 이 컴퓨터가 버거워하면 한 단계씩 가볍게, 다시 넉넉해지면 도로 곱게. d: 화면 1px 에 그리는 점, slow: 초당 30번만 그리고 물이 있는 자리만 canvas 로 덮는다.
   그래픽 카드를 못 쓰는 브라우저(soft)는 처음부터 slow 다 */
function waterLoad(){
 const top=Math.min(2,devicePixelRatio||1),steps=[top,...[1.5,1].filter(d=>d<top)].map(d=>({d})),slow=steps.length;
 for(const d of [1,.75])steps.push({d:Math.min(top,d),slow:true});
 let at=0,least=0,avg=16,bad=0,good=0,age=0,patience=3e4;
 const go=i=>{at=i;avg=steps[i].slow?33:16;bad=good=0;return true};
 return{
  get d(){return steps[at].d},get slow(){return !!steps[at].slow},
  soft(){least=slow;if(at<slow)go(slow)},
  early:(now,last)=>steps[at].slow&&last&&now-last<30,
  /* ms: 앞 그림과의 사이. 단계가 바뀌면 참 */
  tick(ms){
   if(ms>1000||(age+=ms)<2500)return false;   // 다른 창에 다녀왔거나, 화면을 여느라 바쁜 때
   avg+=(ms-avg)*(1-Math.exp(-ms/500));const s=steps[at].slow;
   if(avg>(s?42:24)){good=0;bad+=ms}else{bad=Math.max(0,bad-ms);good+=ms}
   if(bad>1500&&at<steps.length-1)return go(at+1);
   if(good>patience&&at>least){patience*=4;return go(at-1)}
   return false
  }
 }
}
/* canvas 하나에 물을 그린다. unit: 한 단위의 화면 길이, paper: 물이 놓인 바탕(0~255), say: 말풍선의 물(px), warm: 말풍선 준비 */
function waterGL(cv,lost){
 const gl=cv.getContext('webgl2',{alpha:true,antialias:false,premultipliedAlpha:true});if(!gl)return null;
 /* 그림 카드가 없는 컴퓨터는 그리는 법을 준비하는 데 몇 초가 걸리고, 그 사이 됐는지 묻거나 canvas 를 내보이면 화면이 통째로 멈춘다.
    그래서 화면이 한 번 나온 뒤에 준비하고, 다 될 때까지 canvas 를 숨긴 채 멈추지 않는 물음으로만 기다린다 */
 const calm=gl.getExtension('KHR_parallel_shader_compile');cv.hidden=true;
 const make=frag=>{
  const prog=gl.createProgram(),at=new Map(),both=[[gl.VERTEX_SHADER,'#version 300 es\nvoid main(){gl_Position=vec4(vec2((gl_VertexID<<1)&2,gl_VertexID&2)*2.-1.,0.,1.);}'],[gl.FRAGMENT_SHADER,frag]].map(([type,src])=>{const s=gl.createShader(type);gl.shaderSource(s,src);gl.compileShader(s);gl.attachShader(prog,s);return s});
  gl.linkProgram(prog);
  const me={prog,ok:null,L:k=>{if(!at.has(k))at.set(k,gl.getUniformLocation(prog,k));return at.get(k)},
   /* 쓸 수 있으면 true, 아직이면 null, 이 기기에서 안 되면 false */
   up(){
    if(me.ok!==null||calm&&!gl.isContextLost()&&!gl.getProgramParameter(prog,calm.COMPLETION_STATUS_KHR))return me.ok;
    me.ok=!!gl.getProgramParameter(prog,gl.LINK_STATUS);if(!me.ok&&!gl.isContextLost())console.warn('water',...both.map(s=>gl.getShaderInfoLog(s)),gl.getProgramInfoLog(prog));
    both.forEach(s=>gl.deleteShader(s));return me.ok
   }};
  return me
 };
 let body,bubble,hot=false;   // 물, 말풍선, 말풍선까지 준비됐는지
 const tex=gl.createTexture(),G=72;gl.bindTexture(gl.TEXTURE_2D,tex);gl.texStorage2D(gl.TEXTURE_2D,1,gl.RG16F,G,G);
 for(const[k,v]of[[gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE],[gl.TEXTURE_MIN_FILTER,gl.LINEAR],[gl.TEXTURE_MAG_FILTER,gl.LINEAR]])gl.texParameteri(gl.TEXTURE_2D,k,v);
 let seen;
 /* 물 너머의 그림을 싣는다. 바뀐 것만 */
 function carry(a){
  gl.activeTexture(gl.TEXTURE1);
  if(!seen){seen=gl.createTexture();gl.bindTexture(gl.TEXTURE_2D,seen);for(const[k,v]of[[gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE],[gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE],[gl.TEXTURE_MIN_FILTER,gl.LINEAR_MIPMAP_LINEAR],[gl.TEXTURE_MAG_FILTER,gl.LINEAR]])gl.texParameteri(gl.TEXTURE_2D,k,v);const x=gl.getExtension('EXT_texture_filter_anisotropic');if(x)gl.texParameterf(gl.TEXTURE_2D,x.TEXTURE_MAX_ANISOTROPY_EXT,8)}
  if(a.fresh){gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,true);gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,a.cv);gl.generateMipmap(gl.TEXTURE_2D);gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,false)}
  gl.activeTexture(gl.TEXTURE0)
 }
 const B=new Float32Array(72),S=new Float32Array(72);
 cv.addEventListener('webglcontextlost',lost);
 /* 말풍선은 물 위에 겹쳐 그린다. 그리지 못하는 기기면 false */
 /* floor: 말풍선의 물이 넘지 않는 아래 끝(작성칸) */
 function pill(p,H,dpr,dark,ink){
  p={...p,x:p.x-ox,y:p.y-oy,floor:(p.floor??1e5)-oy};
  bubble??=make(PILL);const up=bubble.up();if(up===null)return;hot=true;if(!up)return false;const L=bubble.L,s=v=>Math.round(v*dpr),x0=Math.max(0,s(p.x-p.w/2-16)),x1=Math.min(cv.width,s(p.x+p.w/2+16)),y0=Math.max(0,s(p.y-p.h/2-16)),y1=Math.min(H,s(p.y+p.h/2+26),s(p.floor));if(x1<=x0||y1<=y0)return;
  gl.useProgram(bubble.prog);gl.enable(gl.SCISSOR_TEST);gl.scissor(x0,H-y1,x1-x0,y1-y0);gl.enable(gl.BLEND);gl.blendFunc(gl.ONE,gl.ONE_MINUS_SRC_ALPHA);
  gl.uniform1f(L('uH'),H);gl.uniform1f(L('uPx'),dpr);gl.uniform1f(L('uDark'),+dark);gl.uniform1f(L('uT'),p.t);gl.uniform3f(L('uPaper'),ink,ink,ink);
  gl.uniform4f(L('uP'),p.x,p.y,p.w/2,p.h/2);gl.uniform4f(L('uQ'),p.fr,p.age,p.amp,0);gl.drawArrays(gl.TRIANGLES,0,3);gl.disable(gl.BLEND)
 }
 /* 물이 있는 자리만 canvas 로 덮는다. 화면을 CPU 로 합치는 컴퓨터는 빈 canvas 도 통째로 옮기기 때문이다. b: 덮을 네모(px), all: 화면 전체 */
 let ox=0,oy=0,fit=null;
 function wrap(b,all,dpr){
  const g=64,l=Math.max(0,Math.floor(b[0]/g)*g),t=Math.max(0,Math.floor(b[1]/g)*g),r=Math.min(all.w,Math.ceil(b[2]/g)*g),e=Math.min(all.h,Math.ceil(b[3]/g)*g);if(r<=l||e<=t)return;
  if(!fit||fit.dpr!==dpr||l<fit.l||t<fit.t||r>fit.r||e>fit.e||(r-l)*(e-t)<.5*(fit.r-fit.l)*(fit.e-fit.t)){
   fit={l,t,r,e,dpr};ox=l;oy=t;Object.assign(cv.style,{left:l+'px',top:t+'px',width:r-l+'px',height:e-t+'px'});cv.width=Math.round((r-l)*dpr);cv.height=Math.round((e-t)*dpr)
  }
 }
 /* only: 물이 있는 자리만 덮을 때의 화면 크기 {w,h}. floor: 그림자가 넘지 않을 아래 끝(입력창 위) */
 const paint=(water,{unit,dpr,dark,paper,say,warm,see,only,floor})=>{
  if(!body?.ok)return;const{prog,L}=body;
  if(!only&&fit){fit=null;ox=oy=0;for(const k of ['left','top','width','height'])cv.style[k]=''}
  const px=dpr*unit,M=water.M,all=water.drops().filter(d=>d.r>=1.2),ink=paper/255,discs=see?all.map(d=>({x:d.x*unit,y:d.y*unit,r:d.r*unit*1.15+3})):[],back=see&&discs.length?see.look(discs,dpr,!!dark):null;
  // 서로 닿지 않는 방울끼리는 따로, 그 둘레만 그린다
  const box=d=>{const f=d.r*(d.b===M?2.35:2.1)+8+Math.max(0,-d.z)*.5;return[d.x-f,d.y-f,d.x+f,d.y+f]},hits=(a,b)=>a[0]<b[2]&&b[0]<a[2]&&a[1]<b[3]&&b[1]<a[3],join=(a,b)=>[Math.min(a[0],b[0]),Math.min(a[1],b[1]),Math.max(a[2],b[2]),Math.max(a[3],b[3])],parts=[];
  for(const d of all){
   let p={b:box(d),d:[d]};
   for(let i=parts.length-1;i>=0;i--)if(hits(parts[i].b,p.b)){const q=parts.splice(i,1)[0];p={b:join(p.b,q.b),d:[...q.d,...p.d]};i=parts.length}
   parts.push(p)
  }
  if(only){const b=parts.map(p=>p.b.map(v=>v*unit));if(say)b.push([say.x-say.w/2-16,say.y-say.h/2-16,say.x+say.w/2+16,Math.min(say.y+say.h/2+26,say.floor??1e5)]);if(b.length)wrap(b.reduce(join),only,dpr)}
  const W=cv.width,H=cv.height,X=ox/unit,Y=oy/unit;
  gl.viewport(0,0,W,H);if(warm&&!hot)pill({x:ox+40,y:oy+40,w:40,h:30,t:0,fr:.5,age:0,amp:0},H,dpr,dark,ink);   // 한가할 때 미리 준비해 두어 처음 나올 때 멈칫하지 않는다. 바로 지운다
  gl.disable(gl.SCISSOR_TEST);gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT);if(!all.length)return say?pill(say,H,dpr,dark,ink):undefined;
  gl.useProgram(prog);gl.uniform1f(L('uH'),H);gl.uniform1f(L('uPx'),px);gl.uniform1f(L('uDark'),+dark);gl.uniform1f(L('uAA'),1.15/unit/Math.min(1,dpr));gl.uniform3f(L('uPaper'),ink,ink,ink);gl.uniform1i(L('uSeen'),1);
  gl.uniform3f(L('uLow'),floor==null?0:floor-Y,12/unit,floor==null?0:water.fence);
  if(back){all.forEach((d,i)=>{d.see=discs[i].see});carry(back);gl.uniform4f(L('uAt'),back.x/unit-X,back.y/unit-Y,back.w/unit,back.h/unit)}
  gl.enable(gl.SCISSOR_TEST);
  const slope=water.slopes(),q=M.q,[gx,gy]=water.gloss(),t=water.touchAt();
  if(slope)gl.texSubImage2D(gl.TEXTURE_2D,0,0,0,G,G,gl.RG,gl.FLOAT,slope);
  for(const p of parts){
   const x0=Math.max(0,Math.floor((p.b[0]-X)*px)),x1=Math.min(W,Math.ceil((p.b[2]-X)*px)),y0=Math.max(0,Math.floor((p.b[1]-Y)*px)),y1=Math.min(H,Math.ceil((p.b[3]-Y)*px));if(x1<=x0||y1<=y0)continue;
   gl.scissor(x0,H-y1,x1-x0,y1-y0);
   const main=p.d.findIndex(d=>d.b===M),on=main>=0;
   p.d.forEach((d,i)=>{B.set([d.x-X,d.y-Y,d.z,d.r],i*4);S.set([d.q[0],d.q[1],d.q[2],d.k],i*4)});
   gl.uniform1i(L('uN'),p.d.length);gl.uniform1f(L('uSee'),back&&p.d.some(d=>d.see)?1:0);gl.uniform1i(L('uMain'),main);gl.uniform4fv(L('uB'),B);gl.uniform4fv(L('uS'),S);
   gl.uniform2f(L('uE'),on?q[3]:0,on?q[4]:0);gl.uniform4f(L('uL3'),...on?[q[5],q[6],q[7],q[8]]:[0,0,0,0]);gl.uniform3f(L('uL4'),...on?[q[9],q[10],q[11]]:[0,0,0]);
   gl.uniform4f(L('uTouch'),...on?[t[0]-X,t[1]-Y,t[2],t[3]]:[0,0,0,0]);gl.uniform2f(L('uGloss'),on?gx:0,on?gy:0);gl.uniform1f(L('uWaveOn'),on&&slope&&M.r>6?.78:0);
   gl.drawArrays(gl.TRIANGLES,0,3)
  }
  return say?pill(say,H,dpr,dark,ink):undefined
 };
 /* 그래픽 카드 없이 CPU 로 그리는 브라우저인가(가속을 끈 크롬, 가상 컴퓨터) */
 const card=gl.getExtension('WEBGL_debug_renderer_info');paint.soft=/swiftshader|basic render|llvmpipe|softpipe|software/i.test(String(gl.getParameter(card?card.UNMASKED_RENDERER_WEBGL:gl.RENDERER)));
 /* 이제 그릴 수 있다. 끝내 안 되면 lost 를 부른다 */
 paint.ready=new Promise(ok=>{
  const look=()=>{const up=body.up();if(up===null)return setTimeout(look,30);cv.hidden=!up;up?ok():lost()};
  requestAnimationFrame(()=>requestAnimationFrame(()=>setTimeout(()=>{body=make(WATER);look()})))
 });
 return paint
}
/* 물 너머의 화면. 물이 지나가는 자리의 글, 둥근 바탕과 테두리, 선 그림을 같은 자리에 본떠 그려 두면 waterGL 이 물의 굽은 만큼 휘어 보인다.
   화면을 통째로 뜨는 길은 브라우저마다 막히거나 무거워서, 홈에 쓰는 것만 그린다. 바뀌었을 때와 물이 실제로 덮을 때만 일한다. */
function seeThrough(box,roots){
 const cv=document.createElement('canvas'),c=cv.getContext('2d'),range=document.createRange(),num=v=>parseFloat(v)||0;
 let list=[],stale=true,until=0,area=null,o,z=1;
 const rect=r=>({x:(r.left-o.left)/z,y:(r.top-o.top)/z,w:r.width/z,h:r.height/z});
 const cross=(a,b)=>{const x=Math.max(a.x,b.x),y=Math.max(a.y,b.y);return{x,y,w:Math.min(a.x+a.w,b.x+b.w)-x,h:Math.min(a.y+a.h,b.y+b.h)-y}};
 const clear=v=>!v||v==='transparent'||/^rgba\(.*, 0\)$/.test(v)||/\/ 0\)$/.test(v);
 /* 종이와 거의 같은 바탕(누르거나 가리킬 때의 옅은 빛)은 휘어도 그대로라 물이 하던 대로 비친다 */
 const plain=(v,a)=>{const m=v.match(/[\d.]+/g)||[],t=(m[3]??1)*a;return t<.2||Math.min(m[0],m[1],m[2])>232&&!paperDark||paperDark&&Math.max(m[0],m[1],m[2])<56};
 let paperDark=false;
 const round=(r,k)=>{const m=Math.min(k,r.w/2,r.h/2);c.beginPath();c.roundRect(r.x,r.y,r.w,r.h,Math.max(0,m))};
 const put=(r,clip,a,ink,draw,live)=>{const seen=clip?cross(r,clip):r;if(seen.w>0&&seen.h>0)list.push({r:seen,clip,a,ink,draw,live})};
 const type=cs=>`${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`;
 function letters(s,r,cs,color,fit=true){
  put(r,this.clip,this.a,true,()=>{
   c.font=type(cs);if('letterSpacing'in c)c.letterSpacing=cs.letterSpacing==='normal'?'0px':cs.letterSpacing;c.fillStyle=color;
   const m=c.measureText(s),up=m.fontBoundingBoxAscent,down=m.fontBoundingBoxDescent,y=r.y+(r.h-up-down)/2+up;
   if(!fit||!m.width){c.fillText(s,r.x,y);return}
   c.translate(r.x,y);c.scale(r.w/m.width,1);c.fillText(s,0,0)
  })
 }
 /* 글: 줄마다 그 줄이 놓인 자리 그대로. 다 안 들어가는 이름은 화면처럼 … 로 줄인다 */
 function words(node,el,cs,at){
  const s=node.data;if(!s.trim())return;
  range.selectNodeContents(node);const rs=[...range.getClientRects()].filter(r=>r.width>0);if(!rs.length)return;
  const flat=t=>t.replace(/\s+/g,' ').trim();
  if(rs.every(r=>Math.abs(r.top-rs[0].top)<2)){
   const r=rect(range.getBoundingClientRect()),room=el.clientWidth;
   if(cs.textOverflow==='ellipsis'&&el.scrollWidth>room+1){
    c.font=type(cs);let t=flat(s),lo=0,hi=t.length;while(lo<hi){const mid=lo+hi+1>>1;if(c.measureText(t.slice(0,mid)+'…').width<=room)lo=mid;else hi=mid-1}
    letters.call(at,t.slice(0,lo).trimEnd()+'…',{...r,w:room},cs,cs.color,false);return
   }
   letters.call(at,flat(s),r,cs,cs.color);return
  }
  let from=0,top=null,line=null;const end=i=>{if(line&&flat(s.slice(from,i)))letters.call(at,flat(s.slice(from,i)),rect(line),cs,cs.color)};
  for(let i=0;i<s.length;i++){
   range.setStart(node,i);range.setEnd(node,i+1);const r=range.getBoundingClientRect();if(!r.width)continue;
   if(top===null||Math.abs(r.top-top)>2){end(i);from=i;top=r.top;line={left:r.left,top:r.top,width:r.width,height:r.height}}
   else{const right=Math.max(line.left+line.width,r.right);line.left=Math.min(line.left,r.left);line.width=right-line.left}
  }
  end(s.length)
 }
 /* 글 쓰는 칸: 안의 글은 화면에서 읽을 수 없어 칸 너비에 맞춰 다시 줄을 나눈다 */
 function field(el,cs,r,at){
  const ghost=!el.value,s=el.value||el.placeholder||'';if(!s)return;const color=ghost?getComputedStyle(el,'::placeholder').color:cs.color;
  const x=r.x+num(cs.borderLeftWidth)+num(cs.paddingLeft),y=r.y+num(cs.borderTopWidth)+num(cs.paddingTop)-el.scrollTop,w=el.clientWidth-num(cs.paddingLeft)-num(cs.paddingRight),h=num(cs.lineHeight)||num(cs.fontSize)*1.5,rows=[];
  c.font=type(cs);if('letterSpacing'in c)c.letterSpacing=cs.letterSpacing==='normal'?'0px':cs.letterSpacing;
  for(const para of s.slice(0,4000).split('\n')){
   let line='';for(const bit of para.match(/[\u3000-\u9fff\uac00-\ud7af]|[^\s\u3000-\u9fff\uac00-\ud7af]+|\s+/g)||[]){if(line&&bit.trim()&&c.measureText(line+bit).width>w){rows.push(line);line=''}line+=bit}
   rows.push(line)
  }
  const clip=at.clip?cross(at.clip,r):r;rows.forEach((t,i)=>{if(t.trim())letters.call({a:at.a,clip},t,{x,y:y+i*h,w,h},cs,color,false)})
 }
 /* 선 그림. 도는 표시는 그릴 때마다 지금 각도로 */
 function picture(svg,cs,r,at){
  const v=svg.viewBox.baseVal,w=num(cs.width),h=num(cs.height);if(!w||!h)return;const vw=v&&v.width||w,vh=v&&v.height||h,k=Math.min(w/vw,h/vh),turns=cs.animationName!=='none',live=getComputedStyle(svg),shapes=[];
  for(const el of svg.querySelectorAll('path,circle,ellipse,rect,line,polyline,polygon')){
   const s=getComputedStyle(el),n=a=>el[a].baseVal.value,p=new Path2D(el.tagName==='path'?el.getAttribute('d')||'':undefined);if(s.display==='none'||s.visibility==='hidden')continue;
   if(el.tagName==='circle')p.arc(n('cx'),n('cy'),n('r'),0,7);else if(el.tagName==='ellipse')p.ellipse(n('cx'),n('cy'),n('rx'),n('ry'),0,0,7);else if(el.tagName==='rect')p.roundRect(n('x'),n('y'),n('width'),n('height'),n('rx'));
   else if(el.tagName==='line'){p.moveTo(n('x1'),n('y1'));p.lineTo(n('x2'),n('y2'))}else if(el.points)[...el.points].forEach((q,i)=>i?p.lineTo(q.x,q.y):p.moveTo(q.x,q.y));
   if(el.tagName==='polygon')p.closePath();
   const m=[];for(let e=el;e&&e!==svg;e=e.parentNode){const t=e.transform?.baseVal?.consolidate?.()?.matrix;if(t)m.unshift(t)}
   shapes.push({p,m,a:num(s.opacity),fill:s.fill==='none'||clear(s.fill)?'':s.fill,fa:num(s.fillOpacity),rule:s.fillRule,stroke:s.stroke==='none'||clear(s.stroke)?'':s.stroke,sa:num(s.strokeOpacity),w:num(s.strokeWidth)/(s.vectorEffect==='non-scaling-stroke'?k:1),cap:s.strokeLinecap,join:s.strokeLinejoin,dash:s.strokeDasharray==='none'?[]:s.strokeDasharray.split(/[, ]+/).map(num),off:num(s.strokeDashoffset)})
  }
  const cx=r.x+r.w/2,cy=r.y+r.h/2;
  put({x:cx-w*.75,y:cy-h*.75,w:w*1.5,h:h*1.5},at.clip,at.a,true,()=>{
   c.translate(cx,cy);if(live.transform!=='none'){const m=new DOMMatrix(live.transform);c.transform(m.a,m.b,m.c,m.d,0,0)}
   c.scale(k,k);c.translate(-(v&&v.x||0)-vw/2,-(v&&v.y||0)-vh/2);const a=c.globalAlpha;
   for(const s of shapes){
    c.save();for(const m of s.m)c.transform(m.a,m.b,m.c,m.d,m.e,m.f);
    if(s.fill){c.globalAlpha=a*s.a*s.fa;c.fillStyle=s.fill;c.fill(s.p,s.rule)}
    if(s.stroke&&s.w){c.globalAlpha=a*s.a*s.sa;c.strokeStyle=s.stroke;c.lineWidth=s.w;c.lineCap=s.cap;c.lineJoin=s.join;c.setLineDash(s.dash);c.lineDashOffset=s.off;c.stroke(s.p)}
    c.restore()
   }
  },turns)
 }
 function walk(el,a,clip){
  const cs=getComputedStyle(el);if(cs.display==='none'||el.tagName==='CANVAS')return;a*=num(cs.opacity);if(a<.01)return;
  const r=rect(el.getBoundingClientRect()),at={a,clip},shown=cs.visibility==='visible';
  if(el.tagName==='svg'){if(shown)picture(el,cs,r,at);return}
  if(shown){
   const k=num(cs.borderTopLeftRadius)*(cs.borderTopLeftRadius.endsWith('%')?r.w/100:1),b=num(cs.borderTopWidth),even=b&&cs.borderTopStyle!=='none'&&!clear(cs.borderTopColor)&&b===num(cs.borderBottomWidth);
   const ring=cs.boxShadow.match(/^(\w+\([^)]*\)) 0px 0px 0px ([\d.]+)px$/),e=ring&&num(ring[2]);   // 초점 테두리
   if(e)put({x:r.x-e,y:r.y-e,w:r.w+2*e,h:r.h+2*e},clip,a,true,()=>{round({x:r.x-e/2,y:r.y-e/2,w:r.w+e,h:r.h+e},k+e/2);c.strokeStyle=ring[1];c.lineWidth=e;c.stroke()});
   if(!clear(cs.backgroundColor))put(r,clip,a,!plain(cs.backgroundColor,a),()=>{round(r,k);c.fillStyle=cs.backgroundColor;c.fill()});
   if(even)put(r,clip,a,true,()=>{round({x:r.x+b/2,y:r.y+b/2,w:r.w-b,h:r.h-b},k-b/2);c.strokeStyle=cs.borderTopColor;c.lineWidth=b;c.stroke()});
   if(el.tagName==='TEXTAREA'||el.tagName==='INPUT'){if(el.type!=='file')field(el,cs,r,at);return}
   if(el.tagName==='IMG'&&el.complete&&el.naturalWidth&&/^(blob:|data:)/.test(el.currentSrc||el.src)){put(r,clip,a,true,()=>{round(r,k);c.clip();const s=Math.max(r.w/el.naturalWidth,r.h/el.naturalHeight);c.drawImage(el,r.x+(r.w-el.naturalWidth*s)/2,r.y+(r.h-el.naturalHeight*s)/2,el.naturalWidth*s,el.naturalHeight*s)});return}
  }
  if(cs.overflowX!=='visible'||cs.overflowY!=='visible'){const wide={x:r.x-1,y:r.y,w:r.w+2,h:r.h};at.clip=clip=clip?cross(clip,wide):wide}   // 끝 글자의 획이 반 픽셀에서 잘리지 않게
  for(const n of el.childNodes)if(n.nodeType===1)walk(n,a,clip);else if(n.nodeType===3&&shown)words(n,el,cs,at)
 }
 const soon=ms=>{stale=true;until=Math.max(until,performance.now()+ms)};
 for(const el of roots){
  new MutationObserver(()=>soon(0)).observe(el,{subtree:true,childList:true,characterData:true,attributes:true});
  for(const k of ['input','scroll','focusin','focusout'])el.addEventListener(k,()=>soon(60),{passive:true,capture:true});
  el.addEventListener('transitionrun',e=>soon(60+1000*Math.max(...getComputedStyle(e.target).transitionDuration.split(',').map(num))))
 }
 const near=(d,r)=>Math.hypot(d.x-Math.max(r.x,Math.min(d.x,r.x+r.w)),d.y-Math.max(r.y,Math.min(d.y,r.y+r.h)))<d.r;
 return{
  moved(){stale=true},
  /* discs: 물방울마다 자리와 반지름(px). 글이나 줄을 덮은 방울에는 see 를 적고, 그 둘레를 그린 그림을 돌려준다 */
  look(discs,dpr,dark){
   for(const d of discs)d.see=false;
   if(stale||paperDark!==dark){
    o=box.getBoundingClientRect();z=o.width/box.offsetWidth||1;paperDark=dark;const rs=roots.map(e=>rect(e.getBoundingClientRect()));
    list=[];area=null;if(!discs.some(d=>rs.some(r=>near(d,r))))return null;   // 물이 닿지 않는 동안에는 재지 않고 미룬다
    for(const el of roots){let clip=null;for(let p=el.parentElement;p&&p!==box;p=p.parentElement){const cs=getComputedStyle(p);if(cs.overflowY!=='visible'){const r=rect(p.getBoundingClientRect());clip=clip?cross(clip,r):r}}walk(el,1,clip)}
    stale=performance.now()<until
   }
   let any=false;for(const d of discs)if(list.some(i=>i.ink&&near(d,i.r)))any=d.see=true;
   if(!any){area=null;return null}
   let x0=1e9,y0=1e9,x1=-1e9,y1=-1e9;for(const d of discs)if(d.see){x0=Math.min(x0,d.x-d.r);y0=Math.min(y0,d.y-d.r);x1=Math.max(x1,d.x+d.r);y1=Math.max(y1,d.y+d.r)}
   const g=64,a={x:Math.floor(x0/g)*g,y:Math.floor(y0/g)*g};a.w=Math.ceil(x1/g)*g-a.x;a.h=Math.ceil(y1/g)*g-a.y;
   const within=list.filter(i=>{const r=cross(i.r,a);return r.w>0&&r.h>0});
   if(area&&area.x===a.x&&area.y===a.y&&area.w===a.w&&area.h===a.h&&area.dpr===dpr&&!within.some(i=>i.live)){area.fresh=false;return area}
   const W=Math.round(a.w*dpr),H=Math.round(a.h*dpr);if(cv.width!==W||cv.height!==H){cv.width=W;cv.height=H}else{c.setTransform(1,0,0,1,0,0);c.clearRect(0,0,W,H)}
   for(const i of within){
    c.save();c.setTransform(dpr,0,0,dpr,-a.x*dpr,-a.y*dpr);if(i.clip){c.beginPath();c.rect(i.clip.x,i.clip.y,i.clip.w,i.clip.h);c.clip()}
    c.globalAlpha=i.a;i.draw();c.restore()
   }
   return area={...a,dpr,cv,fresh:true}
  }
 }
}
