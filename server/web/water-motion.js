// Same clock and curves as PlopCore.WaterPulse. No timer or new render loop.
var waterPulse={mode:'rest',time:0,value:0};
function waterBeat(t,width){
  if(t<=0||t>=width) return 0;
  var a=Math.sin(Math.PI*t/width);
  return a*a;
}
function waterStep(dt,mode,still){
  var p=waterPulse;
  if(still){ p.mode='rest'; p.value=p.time=0; return 0 }
  if(p.mode!==mode){ p.mode=mode; p.time=0 }
  p.time+=dt;
  var t, goal=0;
  if(mode==='running'){ t=p.time%2.65; goal=waterBeat(t,.72)-.32*waterBeat(t-.62,.68) }
  if(mode==='queued') goal=-.56*waterBeat(p.time%5.4,2.8);
  if(mode==='question'){ t=p.time%6.2; goal=waterBeat(t,.5)+.58*waterBeat(t-.52,.44) }
  p.value+=(goal-p.value)*(1-Math.exp(-dt*18));
  return p.value;
}
