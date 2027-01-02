// Same clock and curves as PlopCore.WaterPulse. No timer or new render loop.
var waterPulse={mode:'rest',time:0,value:0};
function waterStep(dt,mode,still){
  var p=waterPulse;
  if(still){ p.mode='rest'; p.value=p.time=0; return 0 }
  if(p.mode!==mode){ p.mode=mode; p.time=0 }
  p.time+=dt;
  p.value+=(waterRhythm(mode,p.time)-p.value)*(1-Math.exp(-dt*18));
  return p.value;
}
