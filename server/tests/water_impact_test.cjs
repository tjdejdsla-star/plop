// node tests/water_impact_test.cjs [compiled app.js]
// 원래 WAV를 읽고 실제 재생 경로에서 진동 요청만 가로챈다. 기기의 음량과 설정을 바꾸지 않는다.
const fs=require('node:fs'),vm=require('node:vm'),assert=require('node:assert/strict');
const src=__dirname+'/../web/';
const js=fs.readFileSync(process.argv[2]||src+'page.html','utf8');
const SPACK=JSON.parse(js.match(/^var SPACK=(.+);$/m)[1]);
const rate=44100,bank=SPACK.gpt,raw=fs.readFileSync(src+bank.path);
const pcm=Float32Array.from(new Int16Array(raw.buffer,raw.byteOffset+44,(raw.length-44)/2),v=>v/32768);
bank.buffer={getChannelData:()=>pcm};
const feedback=[],timers=[],buzz=[],sounds=[];
let now=500;
const c={sampleRate:rate,state:'running',currentTime:3,
 createBuffer(n,len){const data=Array.from({length:n},()=>new Float32Array(len));return {getChannelData:i=>data[i]}},
 createGain(){return{gain:{},connect(){}}},
 createBufferSource(){return{playbackRate:{},connect(){},start(when){sounds.push(when)}}}};
const scope={SPACK,document:{hidden:false},window:{webkit:{messageHandlers:{hub:{}}}},
 SN:{h:'low',s:'mid',pk:'gpt'},navigator:{userActivation:{hasBeenActive:true},vibrate:ms=>buzz.push(ms)},
 native:(kind,payload)=>{if(!scope.window.webkit)return false;feedback.push(payload.i);return true},
 performance:{now:()=>now},setTimeout:(f,t)=>timers.push([f,t]),sCtx:()=>c,sMain:null,sNightSync(){},sSleepSoon(){},
 sNightNow:()=>false,sBufCache:{},sBufN:0,sGap:{},sLog:[],sDripN:0,sJitLast:0,sAny:0,
 lastBuzz:0,HMUL:{low:1,mid:1.2},BUZZ:{soft:12}};
vm.runInNewContext(js.slice(js.indexOf('function sNormStep('),js.indexOf('function stopAudition(')),scope);
function flush(lag=0){
 const start=now;
 for(const [f,delay]of timers.splice(0).sort((a,b)=>a[1]-b[1])){now=start+delay+lag;f()}
 now+=700;
}
let count=0;
for(const [key,sp]of Object.entries(bank.table)){
 for(let i=0;i<sp.length/2;i++){
  const samples=scope.sC5Buf(c,'gpt',key,i,0).getChannelData(0);
  const hit=scope.waterImpact(key,samples,rate);
  const max=Math.max(...samples.slice(0,.08*rate).map(Math.abs));
  assert(hit&&hit.weight>0&&hit.weight<=.65&&hit.sharpness>0&&hit.sharpness<=.54);
  assert.equal(Math.abs(samples[Math.round(hit.delay*rate)]),max);
  count++;
 }
}
assert.equal(count,73);
for(const name of ['press','drip','join','land','think','gulp','burst','send','note','warn','due','done']){
 const before=feedback.length,accepted=sounds.length;
 scope.haptic('soft',name,.5,['note','warn','due','done'].includes(name)?'alert':'drop');
 assert.equal(sounds.length,accepted+1,name);
 assert.equal(feedback.length,before,name+' must wait for sound');
 assert.equal(timers.length,1);flush();
 assert.equal(feedback.length,before+1,name);
}
const hits=feedback.length;
scope.sfx('join',null,'drop');scope.sfx('burst',null,'drop');flush();assert.equal(feedback.length,hits+1);
scope.sfx('join',null,'drop');scope.document.hidden=true;flush();scope.document.hidden=false;
scope.sfx('join',null,'drop');scope.SN.h='off';flush();
scope.haptic('soft','join',.3,'drop');flush();scope.SN.h='mid';
scope.sfx('burst',null,'drop');flush(100);
scope.sfx('step2',null,'slide');flush();
assert.equal(feedback.length,hits+1);
scope.SN.s='off';scope.haptic('soft','burst',.3,'drop');flush();assert.equal(feedback.length,hits+2);
scope.SN.s='mid';scope.window.webkit=null;
scope.sfx('gulp',null,'drop');flush();assert.equal(buzz.length,1);
scope.navigator.vibrate=undefined;scope.sfx('gulp',null,'drop');flush();assert.equal(timers.length,0);
assert.equal(scope.waterImpact('join',[0,0,0],rate),null);
assert.equal(scope.waterImpact('join',[0,NaN,0],rate),null);
console.log('PASS',count,'water samples, playback, muted, disabled, stale, hidden, browser, no actuator, no double tap');
