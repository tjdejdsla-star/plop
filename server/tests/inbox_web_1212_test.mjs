// node tests/inbox_web_1212_test.mjs — production functions, no real network or permissions.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const html=readFileSync(new URL('../web/index.html',import.meta.url),'utf8');
let scripts=0;
for(const [,attrs,js] of html.matchAll(/<script\b([^>]*)>([\s\S]*?)<\/script>/gi)){
  if(/type\s*=/.test(attrs)&&!/javascript/.test(attrs)) continue;
  new vm.Script(js);
  scripts++;
}
assert.ok(scripts);
const slice=(a,b)=>{
  const i=html.indexOf(a), j=html.indexOf(b,i);
  assert.ok(i>=0 && j>i,a);
  return html.slice(i,j);
};
/* 내 차례 카드(turncard.js)를 가짜 화면에 얹어 누른다: 무엇을 보내고, 언제 카드가 남고 사라지는지 */
const D={asks:[],msgs:[]}, S={ib:{me:[]},stack:[],on:true}, calls=[], toasts=[], on={}, keep=new Map();
let result, clock=Date.now(), drawn=0;
const act=async (url,body)=>{calls.push({url,body}); return result();};
const ctx=vm.createContext({D,S,post:act,API:'',AIC:{},SW:{},aiK:x=>x,ic:()=>'',$:()=>null,findT:()=>[null,null],
  render(){drawn++},ibLoad(){},cardsLoad(){},wToast(t,label,fn){toasts.push(t);ctx.back=fn},
  localStorage:{getItem:k=>keep.get(k)??null,setItem:(k,v)=>keep.set(k,v)},setInterval(){},setTimeout(fn){if(fn.name==="beat")ctx.beat=fn},clearTimeout(){},
  Date:class extends Date{static now(){return clock}}});
const api=vm.runInContext([
  slice('// start decision-receipts.js','// end decision-receipts.js'),
  slice('const esc=s=>String(s==null?', '\n'),
  slice('function looseAsks(','// 대화의 최근 결과가 이번 요청의'),
  slice('const askPending=','/* 7. 슈퍼모드'),
  ...['inbox-data.js','inbox-view.js','turncard.js'].map(f=>readFileSync(new URL('../web/'+f,import.meta.url),'utf8')),
  '({...turnCard,looseAsks})'
].join('\n'),ctx);
api.listen({addEventListener:(type,f)=>{on[type]=f},querySelectorAll:()=>[]});
const calm=async ()=>{ for(let i=0;i<6;i++)await new Promise(setImmediate) };
const press=(ref,tc,ids)=>{ const el={dataset:{tc,ids},closest:s=>s==='.tc'?{dataset:{ref}}:el}; on.click({target:el,preventDefault(){},stopImmediatePropagation(){}}) };
const type=(ref,value)=>on.input({target:{dataset:{in:'turn:'+ref},value,parentElement:{querySelector:()=>null}}});
const card=(id,more={})=>({id,title:'물음 '+id,card:{kind:'ask',ref:'ask:'+id,text:'물음 '+id,batch:true,acts:[
  {id:'allow',label:'허용',call:{path:'/ask/'+id,body:{allow:true}}},{id:'deny',label:'거절',call:{path:'/ask/'+id,body:{allow:false}}},
  {id:'once',label:'이번만',call:{path:'/ask/'+id,body:{allow:true,scope:'once'}}}],...more}});
const ship={id:42,kind:'올리기',title:'같은 일',job:{id:7},card:{kind:'ship',ref:'ask:42',text:'올릴까요?',acts:[
  {id:'yes',label:'올리기',call:{path:'/ask/42',body:{allow:true,after:5}}},{id:'later',label:'나중에',call:{path:'/ask/42',body:{allow:false}}}],
  close:{path:'/threads/7/need/close',body:{ref:'ask:42'},undo:{path:'/threads/7/need/close',body:{ref:'ask:42',undo:true}}}}};
const ids=()=>api.list().map(x=>x.card.ref.slice(4)).join(',');
const drawing=()=>api.cards(api.list());

// 같은 물음은 스레드에서 오든 물음 목록에서 오든 한 장이다
D.asks=[ship,ship,{...ship,id:43,card:{...ship.card,ref:'ask:43'}}];
S.ib.me=[{id:7,title:'스레드',need:ship.card}];
assert.equal(api.count(),2);
assert.equal(api.looseAsks()[0].id,43);
assert.equal(api.looseAsks([{need:{ref:'job:42'}}]).length,2);
D.done=[{id:7,report:{execution:{approved:true}}}];
D.asks=[ship,{...ship,id:48,job:{id:8}}];
assert.equal(api.looseAsks([]).map(a=>a.id).join(','),'48');   // 이미 올린 일의 올리기 물음은 묻지 않는다
D.done=[];S.ib.me=[];

// 첫 줄은 거절과 허용, 이번만은 아래 보조 단추. 화면 순서가 달라도 원래 동작 번호를 보낸다.
D.asks=[ship];
assert.match(drawing(),/나중에[\s\S]*올리기/);
assert.doesNotMatch(drawing(),/이번만/);
D.asks=[card(1)];
assert.match(drawing(),/class="tc-acts"[^]*data-tc="act:1"[^>]*>거절<[^]*data-tc="act:0"[^>]*>허용<[^]*class="tc-small"[^]*data-tc="act:2"[^>]*>이번만</);
D.asks=[card(1,{text:'<제목>',line:'<img src=x>'})];
assert.match(drawing(),/&lt;제목&gt;/);assert.doesNotMatch(drawing(),/<img/);
D.asks=[{id:9,title:'옛 서버의 물음'}];
assert.match(drawing(),/거절[\s\S]*허용/);   // card 가 없는 옛 서버

// 모두 이번만: 서버가 묶어도 된다고 한 것만, 두 번 눌러도 한 번만 보낸다
D.asks=[card(1),card(2),ship,card(3,{batch:false})];
const raw=api.allOnce(api.list()).match(/data-ids="([^"]+)"/)[1];
assert.equal(raw,'1,2');
D.asks.push(card(7));
result=()=>({decided:[1,7]});
press('','all',raw);press('','all',raw);press('ask:1','act:0');await calm();
assert.equal(calls.length,1);
assert.equal(calls[0].url,'/asks/selected');
assert.equal(JSON.stringify(calls[0].body),'{"ids":[1,2],"allow":true}');
assert.equal(toasts.at(-1),'1개를 이번만 허용했어요');
assert.equal(ids(),'2,42,3,7');

// 답이 닿지 않았거나 안 됐다고 오면 카드는 그대로 있다
result=()=>{throw Error('offline')};
press('','all','2,7');await calm();
press('ask:2','act:2');await calm();
assert.equal(ids(),'2,42,3,7');
result=()=>({ok:false,say:'지금은 할 수 없어요'});
press('ask:2','act:0');await calm();
assert.equal(toasts.at(-1),'지금은 할 수 없어요');
assert.equal(ids(),'2,42,3,7');
result=()=>({ok:true});
calls.length=0;
press('ask:2','act:2');press('ask:2','act:1');await calm();
assert.equal(JSON.stringify(calls),'[{"url":"/ask/2","body":{"allow":true,"scope":"once"}}]');
assert.equal(api.count(),3); // 확인 문구가 잠시 남아도 답할 카드에서는 빠진다
assert.equal(ids(),'2,42,3,7');
clock+=2700;ctx.beat();
assert.equal(ids(),'42,3,7');
result=()=>{throw Object.assign(new Error('conflict'),{status:409})};
press('ask:3','act:1');await calm();
assert.equal(ids(),'42,7');
assert.equal(toasts.at(-1),'이미 답한 일이에요');
press('ask:3','act:0');await calm();   // 이미 없는 카드의 단추
assert.equal(calls.length,2);

// 밖으로 보내는 일: 5초 동안 취소할 수 있고, 그동안은 내 차례로 세지 않는다
calls.length=0;
result=()=>({ok:true,hold:{left:5,until:clock/1000+5,text:'허용했어요. {n}초 뒤 올려요',undo:{path:'/ask/42/undo',body:{}}}});
press('ask:42','act:0');await calm();
assert.equal(calls[0].body.after,5);
assert.equal(api.count(),1);assert.equal(ids(),'42,7');
assert.match(drawing(),/5초 뒤 올려요[\s\S]*취소/);
result=()=>({ok:true,say:'취소했어요. 올리지 않았어요'});
press('ask:42','undo');await calm();
assert.equal(calls.at(-1).url,'/ask/42/undo');
assert.equal(api.count(),2);
assert.match(drawing(),/나중에[\s\S]*올리기/);

// X 는 서버의 내 차례에서 뺀다. 되돌리면 다시 나온다
result=()=>({ok:true});
press('ask:42','close');await calm();
assert.equal(JSON.stringify(calls.at(-1)),'{"url":"/threads/7/need/close","body":{"ref":"ask:42"}}');
assert.equal(ids(),'7');
await ctx.back();await calm();
assert.equal(calls.at(-1).body.undo,true);
assert.equal(ids(),'42,7');
// 답이 닿지 않아 같은 카드가 계속 오면 조금 뒤 다시 보인다
press('ask:42','close');await calm();
assert.equal(ids(),'7');
clock+=13000;
assert.equal(ids(),'42,7');

// 고쳐서 시작: 쓰던 글은 보내는 동안에도 남고, 보낸 뒤 사라진다
D.asks=[card(91,{kind:'start',acts:[{id:'yes',label:'시작',call:{path:'/ask/91',body:{allow:true}}}],
  write:{path:'/ask/91',body:{allow:true},key:'fix',hint:'이렇게 고쳐서 시작'}})];
type('ask:91','순서대로');
let wake;
calls.length=0;
result=()=>new Promise(resolve=>{wake=resolve});
press('ask:91','write');await calm();
assert.equal(JSON.stringify(calls[0]),'{"url":"/ask/91","body":{"allow":true,"fix":"순서대로"}}');
assert.match(drawing(),/value="순서대로"[^>]*readonly/);
wake({ok:true});await calm();
assert.equal(api.count(),0);
clock+=2700;ctx.beat();
assert.equal(ids(),'');
assert.ok(drawn);
console.log('inbox_web OK, scripts parsed',scripts);

const receipts=vm.runInNewContext(slice('// start decision-receipts.js','// end decision-receipts.js')+';decisionReceipts');
for(const path of ['/ask/1','/msg/2/read','/msg/2/reply','/msg','/asks/selected']){
  for(const bad of [null,{},true,{error:'no',ok:true,id:2},{ok:1,id:-1},{id:true},{decided:[false]},{ok:false,id:4}])
    assert.throws(()=>receipts.check(path,bad));
}
assert.equal(receipts.check('/ask/1',{ok:true}).ok,true);
assert.equal(receipts.check('/msg/1/read',{ok:true}).ok,true);
assert.equal(receipts.check('/msg',{id:7}).id,7);
assert.equal(receipts.check('/msg/1/reply',{id:7}).id,7);
assert.deepEqual(receipts.check('/asks/selected',{decided:[]}).decided,[]);
assert.deepEqual(receipts.check('/other',{}),{});
receipts.finish([10,11]);
assert.deepEqual(receipts.active([{id:10},{id:12},{id:11}]),[{id:12}]);
receipts.finish(Array.from({length:128},(_,i)=>i+13));
assert.equal(receipts.has(10),false);
assert.equal(receipts.has(140),true);

const m={id:'20',waiting:true,agent:'test',unread:true,options:['첫째','둘째']};
const state={msgs:[m],asks:[{id:9}]};
const effects=[];
const small=vm.runInNewContext([
  slice('const smallSending=', '/* 13th pass:'),
  slice('const pendingReplies=', 'async function msgSay('),
  '({askSend,msgReply})'
].join('\n'), {live:true,D:state,post:act,decisionReceipts:receipts,
   haptic:v=>effects.push(v),pmFree:()=>effects.push('free'),msgPush:()=>effects.push('reply'),
   msgRender(){},msgFail(){},refetch(){},toast(){}});
result=()=>{throw Error('offline')};
assert.equal(await small.askSend(state.asks[0],true,false,true),false);
assert.equal(await small.msgReply(m,0),false);
assert.equal(m.waiting,true);
assert.deepEqual(effects,[]);
result=()=>({id:10});
const both=await Promise.all([small.msgReply(m,0),small.msgReply(m,1)]);
assert.deepEqual(both,[true,false]);
assert.deepEqual(effects,['success','reply']);
result=()=>{throw Object.assign(new Error('conflict'),{status:409})};
assert.equal(await small.askSend(state.asks[0],true,false,true),'closed');
assert.deepEqual(effects,['success','reply']);
console.log('decisions OK · receipts, late events, retry and scoped dismissal');
