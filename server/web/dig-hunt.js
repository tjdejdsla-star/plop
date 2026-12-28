/* 새 자료를 찾는 동안의 그림: 클로버 밭을 돋보기가 훑고, 찾으면 네잎클로버 위에 선다.
   돋보기 속은 같은 밭을 키운 것이고, 돋보기가 간 만큼 거꾸로 밀려 언제나 바로 아래의 잎이 보인다. 움직이는 것은 transform 과 opacity 뿐이다 */
const HUNT={eye:[.5,.4471,.3388,.2945],zoom:1.22,lucky:[.608,.4691],rest:[.72,.64],go:1050,stay:560,land:1000,tell:1500,
  stops:[[.253,.6885],[.1595,.5105],[.2847,.309],[.3926,.4471],[.4933,.2803],[.7008,.3017],[.8336,.5008],[.7056,.7025],[.4864,.6889]]};
const huntSoft=u=>u<.5?4*u*u*u:1-(2-2*u)**3/2;
/* 두 자리 사이를 조금 휘어 간다. 늘 같은 쪽으로 휘어 손으로 훑는 것처럼 보인다 */
const huntWay=(a,b,u,bow=.16)=>{ const e=huntSoft(clamp(0,u,1)), k=Math.sin(Math.PI*e)*bow; return [a[0]+(b[0]-a[0])*e-(b[1]-a[1])*k,a[1]+(b[1]-a[1])*e+(b[0]-a[0])*k]; };
class PlopHunt{
  constructor(still){
    const [x,y,w,h]=HUNT.eye, pc=n=>(n*100).toFixed(2)+'%', two='<img class="hunt-was" alt="" draggable="false"><img class="hunt-got" alt="" draggable="false">';
    this.still=still; this.mode='';
    const el=this.el=doc.createElement('span'); el.className='hunt'; el.setAttribute('aria-hidden','true');
    el.innerHTML=`${two}<span class="hunt-lens"><span class="hunt-eye" style="left:${pc(x-w/2)};top:${pc(y-h/2)};width:${pc(w)};height:${pc(h)}"><span class="hunt-in" style="left:${pc(.5-x/w)};top:${pc(.5-y/h)};width:${pc(1/w)};height:${pc(1/h)};transform-origin:${pc(x)} ${pc(y)}">${two}</span></span><img class="hunt-glass" alt="" draggable="false"></span>`;
    this.lens=el.querySelector('.hunt-lens'); this.inner=el.querySelector('.hunt-in');
  }
  dress(url){
    for(const [cls,name] of [['was','clover'],['got','lucky'],['glass','lens']]) for(const m of this.el.querySelectorAll('.hunt-'+cls)) if(m.getAttribute('src')!==url(name)) m.src=url(name);
  }
  /* 돋보기 한가운데가 p 를 볼 때의 두 transform */
  at(p){
    const [x,y]=HUNT.eye, dx=(p[0]-x)*100, dy=(p[1]-y)*100, z=HUNT.zoom;
    return [`translate(${dx.toFixed(3)}%,${dy.toFixed(3)}%)`,`translate(${(-dx*z).toFixed(3)}%,${(-dy*z).toFixed(3)}%) scale(${z})`];
  }
  play(points,o){
    const two=points.map(p=>this.at(p)); this.runs?.forEach(a=>a.cancel());
    this.runs=[this.lens,this.inner].map((e,i)=>e.animate(two.map(t=>({transform:t[i]})),{fill:'both',...o}));
    this.points=points; this.long=o.duration;
  }
  /* 지금 보고 있는 자리 */
  get now(){
    const a=this.runs?.[0]; if(!a) return HUNT.rest;
    const u=clamp(0,a.effect.getComputedTiming().progress??1,1)*(this.points.length-1), i=Math.min(Math.floor(u),this.points.length-2), k=u-i, [p,q]=[this.points[i],this.points[i+1]];
    return [p[0]+(q[0]-p[0])*k,p[1]+(q[1]-p[1])*k];
  }
  /* 네잎클로버의 색. 화면을 새로 그리면 CSS 의 전환이 끊기므로 여기서 움직인다 */
  tint(on,o){ this.tints?.forEach(a=>a.cancel()); this.tints=[...this.el.querySelectorAll('.hunt-got')].map(e=>e.animate([{opacity:+!on},{opacity:+on}],{fill:'both',easing:'ease-out',...o})); }
  /* run 찾는 중, got 찾음, none 찾은 것이 없음, fail 찾지 못함 */
  mood(mode){
    if(mode===this.mode) return; const was=this.now, still=this.still(); this.mode=this.el.dataset.mood=mode; if(!mode) return;
    if(mode==='run'){
      this.tint(false,{duration:1}); if(!still) this.el.animate([{opacity:0,transform:'scale(.94)'},{opacity:1,transform:'none'}],{duration:420,easing:'cubic-bezier(.22,1,.36,1)'});
      const s=HUNT.stops; if(still) return this.play([s[4],s[4]],{duration:1});
      const step=30, a=Math.round(HUNT.go/step), b=Math.round(HUNT.stay/step), round=[], enter=[];
      s.forEach((p,i)=>{ const to=s[(i+1)%s.length]; for(let k=0;k<b;k++) round.push(p); for(let k=0;k<a;k++) round.push(huntWay(p,to,k/a)); });
      round.push(s[0]); for(let k=0;k<=a;k++) enter.push(huntWay(HUNT.rest,s[0],k/a));
      this.play(enter,{duration:a*step}); this.runs[0].onfinish=()=>{ if(this.mode==='run') this.play(round,{duration:(round.length-1)*step,iterations:Infinity}); };
      return;
    }
    const to=mode==='got'?HUNT.lucky:HUNT.rest, way=[]; for(let k=0;k<=40;k++) way.push(huntWay(was,to,k/40,.1));
    this.play(way,{duration:still?1:HUNT.land}); if(mode==='got') this.tint(true,still?{duration:1}:{duration:320,delay:HUNT.land-140});
  }
}
