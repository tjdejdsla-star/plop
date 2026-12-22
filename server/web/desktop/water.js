// A small still surface for the original plop glass shader. It is drawn once,
// and again only when the theme changes.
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
 let drawn='';
 wakeGlass=()=>{
  const key=node.dataset.theme||'light';if(!X.on||doc.hidden||!base.offsetWidth||drawn===key)return;
  drawn=key;
  const night=key==='dark',p=night?16/255:247/255,i=night?.96:.04,c=side*.5;
  f('uInk',i,i,i);f('uPaper',p,p,p);f('uDark',+night);
  f('uT',0);f('uSw',1,0,0);f('uB[0]',c,side*.48,1,46);f('uV[0]',0,0,0);
  f('uPress',0);f('uTouch',c,c,-66,23);f('uRip',c,c,9,0);
  g.clear(g.COLOR_BUFFER_BIT);g.drawArrays(g.TRIANGLES,0,3);
  base.classList.add('painted')
 };
 cv.addEventListener('webglcontextlost',()=>{base.classList.remove('painted');wakeGlass=()=>{}});
 wakeGlass()
}
