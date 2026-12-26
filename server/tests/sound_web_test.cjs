const assert=require('node:assert/strict'), fs=require('node:fs'), crypto=require('node:crypto');
const web=__dirname+'/../web';
const html=fs.readFileSync(process.env.PLOP_HTML||web+'/index.html','utf8');
// Keep the boost upstream of the limiter. Keep mute, low, medium and high distinct.
const volumes=html.match(/^var SVOL=\{off:([.\d]+),low:([.\d]+),mid:([.\d]+),high:([.\d]+)\}/m);
assert.deepEqual(volumes.slice(1).map(Number),[0,0.45,1,1.5]);
assert(html.includes("sMain.connect(sHP); sHP.connect(sShelf); sShelf.connect(sLim); sLim.connect(AC.destination)"));
const registry=JSON.parse(html.match(/^var SPACK=(.+);$/m)[1]);
assert.deepEqual(Object.keys(registry),['gpt','acorn','island']);
assert.deepEqual(Object.values(registry).map(b=>b.label),['물방울','도토리','구름섬']);
// The water bank is a mastered set at 44.1 kHz: its levels are in the file, and its movements have their own number of takes.
const takes={gpt:{burst:4,join:3,drip:4,sip:3,pick:3,gulp:4,think:4,pinch:3,land:3,soak:2,done:2}};
const slide=/^(finish|(step|fast)[0-4]|stretch)$/;   // the model and effort sliders: only the water bank has these
const others={join:3,drip:4,sip:13,think:8,pinch:6,land:6};
for(const [id,{label,path,scale,table}] of Object.entries(registry)){
 const wav=fs.readFileSync(web+'/'+path);
 assert.equal(path,'sounds/sc5.'+crypto.createHash('sha256').update(wav).digest('hex').slice(0,16)+'.wav');
 assert.equal(wav.toString('ascii',8,12),'WAVE');
 const rate=wav.readUInt32LE(24), per=rate/22050, count=takes[id]||others;
 assert.equal(rate,id==='gpt'?44100:22050);
 assert.equal(wav.readUInt16LE(22),1);
 assert.equal(wav.readUInt16LE(34),16);
 assert.equal(scale,id==='gpt'?1:.34);
 const cues=Object.keys(table).filter(k=>!slide.test(k));
 assert.deepEqual(cues,Object.keys(registry.gpt.table).filter(k=>!slide.test(k)));
 assert.equal(cues.length,37);
 assert.equal(Object.keys(table).length,id==='gpt'?49:37);
 const ranges=Object.values(table).flat().length/2;
 assert.equal(ranges,id==='gpt'?73:71);
 for(const [cue,pairs] of Object.entries(table)){
  assert.equal(pairs.length,2*(count[cue]||1));
  for(let i=0;i<pairs.length;i+=2){
   const l=44+2*per*pairs[i],r=l+2*per*pairs[i+1];
   assert(l>=44&&r<=wav.length&&r-l>2);
   assert.equal(wav.readInt16LE(l),0);
   assert.equal(wav.readInt16LE(r-2),0);
   let pk=0;
   for(let j=l;j<r;j+=2)pk=Math.max(pk,Math.abs(wav.readInt16LE(j)));
   assert(pk>50&&pk<32767);
  }
 }
 console.log(label,path,'37 cues,',ranges,'ranges checked');
}

// 선택한 테마의 실제 원음으로 변주와 알림을 끝까지 렌더링한다.
const ctx = {SPACK:registry};
require('node:vm').runInNewContext(html.slice(html.indexOf('var sPhrases='),html.indexOf('function sC5Play(')),ctx);
assert.deepEqual(Object.keys(ctx.sPhrases),Object.keys(registry));
for (const sampleRate of [22050,44100,48000]) {
 const c={sampleRate, createBuffer(n,size){
   const data=Array.from({length:n},()=>new Float32Array(size));
   return {getChannelData:i=>data[i]};
 }};
 const alerts=new Set();
 for (const [id,bank] of Object.entries(registry)) {
   const seen=new Set(), wav=fs.readFileSync(web+'/'+bank.path);
   const x0=new Int16Array(wav.buffer,wav.byteOffset+44,(wav.length-44)/2), wavRate=wav.readUInt32LE(24);
   const pcm=new Float32Array(Math.ceil(x0.length*sampleRate/wavRate));
   for(let i=0;i<pcm.length;i++){
     const at=i*wavRate/sampleRate, j=Math.floor(at);
     pcm[i]=(x0[j]+((x0[j+1]??0)-x0[j])*(at-j))/32768;
   }
   bank.buffer={getChannelData:()=>pcm};
   const mix=new Float32Array(sampleRate);
   assert.deepEqual(Object.keys(ctx.sPhrases[id]),['audition','note','due','warn','done']);
   for(const name of [...Object.keys(bank.table),'due','audition']){
     const count=(bank.table[name]?.length || 2)/2;
     for(let i=0;i<count;i++){
       const x=ctx.sC5Buf(c,id,name,i,0).getChannelData(0);
       const peak=x.reduce((p,v)=>Math.max(p,Math.abs(v)),0);
       assert(peak>.004 && peak<.4 && x[0]===0 && x[x.length-1]===0,id+' '+name);
       const hash=crypto.createHash('sha256').update(x).digest('hex');
       if(name==='audition'){
         assert(x.length>sampleRate*.42 && x.length<sampleRate*.57);
         assert(peak>.13&&peak<.163);
       } else if(ctx.sPhrases[id][name]){
         assert(peak<.163 && x.slice(0,sampleRate*.002).every(v=>Math.abs(v)<.012),id+' '+name);
         assert(x.length<mix.length);
         x.forEach((v,j)=>{ mix[j]+=v });
         alerts.add(hash);
       }
       seen.add(hash);
     }
   }
   assert.equal(seen.size,id==='gpt'?61:73,id);   // water movements that share a sound (shut and back) count once
   assert(mix.every(v=>Math.abs(v)*1.5*1.123<1),id);
 }
 assert.equal(alerts.size,13);   // the water done chime has two takes
 console.log(sampleRate,'세 테마의 동작과 알림, 대표음 3개, 네 알림 동시 재생 확인');
}
