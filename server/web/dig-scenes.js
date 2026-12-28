/* 네 겹에 각각 기준점, 주기, 경로, 찾은 뒤의 자세를 둔다.
   경로의 순서는 가로, 세로, 회전각, 가로 배율, 세로 배율, 불투명도다. */
const digEase=(from,to,u)=>{const v=Math.min(1,Math.max(0,(u-from)/(to-from)));return v*v*(3-2*v);};
const unwind=Array.from({length:181},(_,j)=>{
  const t=j/180;
  return [0,0,360*(digEase(.06,.39,t)-.02*digEase(0,.06,t)+.02*digEase(.06,.15,t))];
});
const echo=hit=>Array.from({length:16},(_,i)=>{
  const n=(i+16-hit)%16, r=[.86,1.1,1,.87,.76,.7][n]||.66;
  return [0,0,0,r,r,[.94,1,.8,.61,.46,.29,.18,.08][n]||0];
});
const digMotion = {
 scope: [
  null,
  [168,180,1, [[0,0,-16],[0,0,-36],[0,0,-44],[0,0,-26],[0,0,-9],[0,0,-6]], [0,0,-31]],
  [312,94,1, [[0,-6,-3],[4,0,1],[0,7,4],[-5,1,0]], [0,0,0,1.1,1.1]],
  [192,150,2, [[0,0,0,1,1,.9],[0,0,0,.97,.97,.25]], [0,0,0,1,1,1]]
 ],
 sub: [
  null,
  [175,199,1, [[-9,-7,-4],[2,-20,-2],[9,-15,4],[5,-4,4],[-3,2,0],[-14,-1,-4]], [5,-7,-1]],
  [322,197,1, [[5,-4,5],[10,-30,14],[13,-44,-8],[6,-19,-13],[1,7,-3],[2,15,8]], [0,-9,0,1.05,1.05]],
  [240,113,3, [[-3,15,2,.53,.53,0],[2,0,-3,.8,.8,.88],[10,-18,5,1,1,1],[14,-39,9,1.08,1.08,0],[0,-6,0,.6,.6,0]], [0,0,0,1,1,0]]
 ],
 compass: [
  null,
  [200,217,1, [[0,0,-51],[0,0,-8],[0,0,84],[0,0,71],[0,0,19],[0,0,-63],[0,0,-110],[0,0,-91]], [0,0,45]],
  null,
  [307,106,2, [[0,0,0,.94,.94,.67],[0,0,0,.79,.79,.18]], [0,0,0,1.14,1.14]]
 ],
 capsule: [
  null,
  [139,270,1,unwind,[0,0,360]],
  [214,298,1, [[0,-40,0,.55,.55,0],[0,-40,0,.55,.55,0],[0,-40,0,.55,.55,0],[0,-40,0,.55,.55,0],[0,-40,0,.55,.55,0],[0,-40,0,.55,.55,0],[0,-32,0,.6,.6,0],[0,-26,0,.68,.68,1],[0,0,9,.91,.91,1],[1,-5,15],[1,0,21],[14,2,49],[50,18,125],[89,20,215],[106,20,255],[106,20,255],[106,20,255],[106,20,255],[106,20,255,.98,.98,.85],[106,20,255,.3,.3,0],[0,-40,0,.55,.55,0]], [103,20,247]],
  null
 ],
 chart: [
  null, null, null,
  [105,235,1, [[0,0],[15,-1],[30,-5],[42,-13],[50,-26],[59,-38],[72,-44],[87,-45],[101,-40],[115,-36],[130,-38],[139,-50],[139,-65],[134,-78],[137,-91],[148,-99],[157,-100],[166,-100,0,.55,.55,0],[166,-100,0,.5,.5,0],[166,-100,0,.5,.5,0],[0,0,0,.5,.5,0],[0,0,0,.5,.5,0],[0,0,0,.5,.5,0],[0,0,0,.5,.5,0]], [162,-99,0,.55,.55,0]]
 ],
 radar: [
  null,
  [159,198,2, [[0,0,0],[0,0,360]], [0,0,51]],
  [208,159,2, echo(2), [0,0,0,1.23,1.23,1]],
  [121,225,2, echo(10), [0,0,0,.8,.8,.18]]
 ]
};
const digSeekNames=['clover'];
const digRestNames=['crescent','end','parcel'];
const digPool=end=>end?digRestNames:digSeekNames;
const digSpin=keys=>keys.length===2 && keys[1][2]-keys[0][2]===360;
const digPose=([x=0,y=0,a=0,w=1,h=1,o=1]=[])=>[x,y,a,w,h,o];
function digCycle(keys){return digSpin(keys)||keys===unwind;}
function digFrame(track,t){
  if(!track) return digPose();
  const [, ,n,keys]=track, u=(t*n)%1;
  if(keys===unwind){
    const k=u*(keys.length-1),i=Math.floor(k);
    return digPose([0,0,keys[i][2]+(k-i)*(keys[i+1][2]-keys[i][2])]);
  }
  if(digSpin(keys)) return digPose([0,0,keys[0][2]+u*360]);
  const m=keys.length, k=u*m, i=Math.floor(k), f=k-i;
  const [a,b,c,d]=[-1,0,1,2].map(j=>digPose(keys[(i+j+m)%m]));
  return b.map((v,j)=>v+.5*f*(c[j]-a[j]+f*(2*a[j]-5*v+4*c[j]-d[j]+f*(3*(v-c[j])+d[j]-a[j]))));
}
const digLayerPose=([x,y,a,w,h,o])=>({transform:`translate(${x/4}%,${y/4}%) rotate(${a}deg) scale(${w},${h})`,opacity:Math.min(1,Math.max(0,o))});
/* 한 번 등장하면 다시 그려도 그 자리에 둔다. */
class DigScene {
  constructor(name){
    this.name=name;
    this.el=document.createElement('span');this.el.className='dig-scene';this.el.setAttribute('aria-hidden','true');
    this.layers=[];this.mode='';this.src='';
    digMotion[name].forEach((track,i)=>{
      const e=document.createElement('span'); e.className='dig-part';
      if(track) e.style.transformOrigin=track[0]/4+'% '+track[1]/4+'%';
      e.style.backgroundPosition=(i%2*100)+'% '+(i>>1)*100+'%';
      this.el.append(e); this.layers.push(e);
    });
  }
  dress(src,fail){
    if(src===this.src) return;
    this.src=src;
    const im=new Image();
    im.onload=()=>{ if(src===this.src) this.el.style.setProperty('--dig-image',`url("${src}")`); };
    im.onerror=()=>{ if(src===this.src) fail?.(); }; im.src=src;
  }
  play(mode,still){
    if(this.mode===mode&&this.still===still) return;
    const settle=!still&&this.mode==='run'&&mode!=='run';
    this.mode=mode;this.still=still;
    this.layers.forEach((e,i)=>{
      const track=digMotion[this.name][i];if(!track)return;
      const last=e.getAnimations()[0];
      const prior=settle&&last?digFrame(track,Number(last.currentTime||0)/6000):null;
      const start=prior?digLayerPose(prior):null;
      last?.cancel();
      if(still||mode!=='run'){
        const pose=mode==='got'&&track[4]?digPose(track[4]):digFrame(track,0);
        const stop=digLayerPose(pose);
        Object.assign(e.style,stop);
        if(prior&&digCycle(track[3])){
          const delta=((pose[2]-prior[2])%360+360)%360;
          // 끝 각도만 바꾸고 배율과 투명도는 그대로 둔다.
          pose[2]=prior[2]+(delta>359.9999?0:delta);
          stop.transform=digLayerPose(pose).transform;
        }
        if(start)e.animate([start,stop],{duration:950,easing:'cubic-bezier(.3,0,.15,1)'});
      }else{
        const n=track[2],steps=Math.max(24,Math.ceil(180/n));
        const frames=Array.from({length:steps+1},(_,k)=>digLayerPose(digFrame(track,k/(steps*n))));
        if(digCycle(track[3]))frames[steps]=digLayerPose(digPose(track[3].at(-1)));
        e.animate(frames,{duration:6000/n,iterations:Infinity});
      }
    });
  }
  stop(){for(const e of this.layers)for(const a of e.getAnimations())a.cancel();this.el.remove();}
}

/* 한 종류를 모두 본 뒤 다시 섞는다. 창을 닫아도 다음 순서를 잇는다. */
function digChoose(end){
  const key=end?'plop.dig.end.3':'plop.dig.seek.3';
  const pool=digPool(end);
  let state=digChoose[key];
  if(!state)try{state=JSON.parse(localStorage.getItem(key));}catch{}
  const last=state?.last;
  let bag=Array.isArray(state?.bag)?pool.filter(n=>state.bag.includes(n)&&n!==last):[];
  if(!bag.length)bag=pool;
  const choices=bag.filter(n=>n!==last), name=choices[Math.floor(Math.random()*choices.length)];
  digChoose[key]={last:name,bag:bag.filter(k=>k!==name)};
  try{localStorage.setItem(key,JSON.stringify(digChoose[key]));}catch{}
  return name;
}
const digMotionPref=matchMedia('(prefers-reduced-motion:reduce)');
let digRest=null;
function digAsset(name,dark){
  return API+'/dig/pic/'+name+'-'+(S.dig?.art==='line'?'line':'solid')+'-'+(dark?'d':'l');
}
function digNextHunt(still){
  // 지난 버전의 추첨 기록과 관계없이 찾기는 네잎클로버만 쓴다.
  return new PlopHunt(still);
}
function digDressScene(scene,dark,mode,still){
  const asset=n=>digAsset(n,dark);
  scene.dress(asset(scene.name),()=>{
    if(digFind.hunt!==scene)return;
    const old=digFind.hunt=new PlopHunt(still);
    scene.el.replaceWith(old.el);scene.stop();old.dress(asset);old.mood(scene.mode);
  });
  scene.play(mode,still());
}
// 끝 장은 애니메이션 없이 한 장만 올린다. 같은 화면의 갱신에는 선택을 유지한다.
function digShowEnd(slot,dark){
  if(slot&&typeof digDraws==='function'&&!digDraws())slot=null;
  if(!slot){digRest?.img.remove();digRest=null;return;}
  if(!digRest){
    const img=new Image();img.alt='';img.draggable=false;
    digRest={img,name:digChoose(true)};
  }
  const {name,img}=digRest, src=digAsset(name,dark)+(name==='crescent'?'?v=2':'');
  if(img.parentNode!==slot)slot.replaceChildren(img);
  if(img.getAttribute('src')===src)return;
  img.onerror=()=>{img.onerror=null;if(name!=='end')img.src=digAsset('end',dark);};
  img.src=src;
}
digMotionPref.addEventListener('change',()=>{
  const h=digFind.hunt;
  if(h instanceof DigScene)h.play(h.mode,digMotionPref.matches);
  else if(h instanceof PlopHunt){const mode=h.mode;h.mode='';h.mood(mode);}
});
function digStopHunt(){
  const h=digFind.hunt;
  if(h instanceof PlopHunt){
    h.mode='';
    for(const a of h.el.getAnimations({subtree:true}))a.cancel();
    h.el.remove();
  }else h?.stop();
  digFind.hunt=null;
}
