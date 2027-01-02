// 물방울의 리듬. 큰 물방울과 목록의 줄 방울이 같은 곡선을 쓴다. 앱의 PlopCore.WaterPulse 와 같은 값이다.
function waterBeat(t,width){
  if(t<=0||t>=width) return 0;
  var a=Math.sin(Math.PI*t/width);
  return a*a;
}
function waterRhythm(mode,time){
  var t;
  if(mode==='running'){ t=time%2.65; return waterBeat(t,.72)-.32*waterBeat(t-.62,.68) }
  if(mode==='queued') return -.56*waterBeat(time%5.4,2.8);
  if(mode==='question'){ t=time%6.2; return waterBeat(t,.5)+.58*waterBeat(t-.52,.44) }
  return 0;
}
/* 줄에 앉은 방울 하나의 한 장면. 모두 같은 시계(clock)를 보고 아랫줄일수록 조금 늦어, 목록을 따라 물결이 내려가는 것처럼 보인다.
   y: 제자리에서 내려온 만큼(px). 눌림과 늘어남은 충돌과 터치가 있을 때 물리 엔진이 맡는다.
   상태가 바뀌거나(mode) 자리를 뜨면(on=false) 하던 움직임이 천천히 옮겨 간다. */
function rowBeadStep(p,dt,clock,mode,row,on){
  var near=1-Math.exp(-dt*3.2), wave=clock*1.3-row*.75;
  p.on=(p.on||0)+((on?1:0)-(p.on||0))*near;
  p.beat=(p.beat||0)+(waterRhythm(mode,Math.max(0,clock-row*.16))-(p.beat||0))*(1-Math.exp(-dt*18));
  p.y=p.on*(1.5*Math.sin(wave)-2.4*p.beat);
  p.u=p.v=0;
  return p;
}
