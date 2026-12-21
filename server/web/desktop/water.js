// A small independent surface for the original plop glass shader. Follow the
// pointer with a damped spring, and stop the render loop out of view.
let wakeGlass=()=>{};
function glass(){
 const cv=q('#glass'), base=q('.water'), g=cv.getContext('webgl',{alpha:true,antialias:false,premultipliedAlpha:true});
 if(!g)return;
 const program=g.createProgram();
 for(const [type,source] of [[g.VERTEX_SHADER,'attribute vec2 a;void main(){gl_Position=vec4(a,0.,1.);}'],[g.FRAGMENT_SHADER,doc.getElementById('fs').textContent]]){
  const sh=g.createShader(type);g.shaderSource(sh,source);g.compileShader(sh);
  if(!g.getShaderParameter(sh,g.COMPILE_STATUS))return;
  g.attachShader(program,sh);g.deleteShader(sh)
 }
 g.bindAttribLocation(program,0,'a');g.linkProgram(program);
 if(!g.getProgramParameter(program,g.LINK_STATUS))return;
 g.useProgram(program);
 const buf=g.createBuffer();g.bindBuffer(g.ARRAY_BUFFER,buf);g.bufferData(g.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),g.STATIC_DRAW);
 g.enableVertexAttribArray(0);g.vertexAttribPointer(0,2,g.FLOAT,false,0,0);
 g.bindTexture(g.TEXTURE_2D,g.createTexture());g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MIN_FILTER,g.LINEAR);
 g.texImage2D(g.TEXTURE_2D,0,g.RGBA,1,1,0,g.RGBA,g.UNSIGNED_BYTE,null);
 const u=new Map(),loc=k=>{if(!u.has(k))u.set(k,g.getUniformLocation(program,k));return u.get(k)};
 const f=(k,...v)=>g['uniform'+v.length+'f'](loc(k),...v);
 const side=132,res=Math.min(2,Math.max(1,devicePixelRatio));
 cv.width=cv.height=Math.round(side*res);g.viewport(0,0,cv.width,cv.height);
 f('uRes',side,side);f('uDpr',cv.width/side);f('uK',15);g.uniform1i(loc('uN'),1);
 let x=0,y=0,tx=0,ty=0,vx=0,vy=0,press=0,down=0,last=-1,frameID=0,ripple=-10;
 function draw(now){
  frameID=0;if(!X.on||doc.hidden||!base.offsetWidth)return;
  const motion=!reduce.matches, dt=clamp(.001,(now-last)/1000,.04);
  if(motion&&dt<(Math.hypot(tx-x,ty-y)>.02||now-ripple<1100?.012:.032)){
    frameID=requestAnimationFrame(draw);return
  }
  last=now;
  const t=motion?now/1000:0, tau=(now-ripple)/1000;
  vx+=(170*(tx-x)-18*vx)*dt;vy+=(170*(ty-y)-18*vy)*dt;
  x+=vx*dt;y+=vy*dt;press+=(down-press)*dt*13;
  const night=node.dataset.theme==='dark',p=night?16/255:247/255,i=night?.96:.04;
  f('uInk',i,i,i);f('uPaper',p,p,p);f('uDark',+night);
  f('uT',t);f('uSw',Math.cos(t*.64),Math.sin(t*.64),motion?.015*Math.sin(t*2):0);
  const cx=side*.5+(motion?x*5:0),cy=side*.48+(motion?y*5+1.8*Math.sin(t*2.1):0);
  f('uB[0]',cx,cy,1,46);
  f('uV[0]',motion?vx*.006:0,motion?vy*.006:0,motion?.022:0);
  f('uPress',motion?press*.22:0);f('uTouch',cx+tx*27,cy+ty*27,-66+press*13,23);
  f('uRip',cx+tx*22,cy+ty*22,tau,motion&&tau>=0&&tau<1.3?.22*Math.exp(-tau*3):0);
  g.clear(g.COLOR_BUFFER_BIT);g.drawArrays(g.TRIANGLES,0,3);
  base.classList.add('painted');if(motion)frameID=requestAnimationFrame(draw)
 }
 wakeGlass=()=>{if(!frameID)frameID=requestAnimationFrame(draw)};
 base.addEventListener('pointermove',e=>{
  const b=base.getBoundingClientRect();
  tx=clamp(-1,2*(e.clientX-b.left)/b.width-1,1);ty=clamp(-1,2*(e.clientY-b.top)/b.height-1,1)
 });
 base.addEventListener('pointerleave',()=>{tx=ty=down=0});
 base.addEventListener('pointerdown',()=>{down=1});
 base.addEventListener('pointerup',()=>{down=0;ripple=performance.now()});
 cv.addEventListener('webglcontextlost',()=>{cancelAnimationFrame(frameID);base.classList.remove('painted');wakeGlass=()=>{}});
 reduce.addEventListener('change',wakeGlass);
 wakeGlass()
}
