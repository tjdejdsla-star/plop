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
const D={asks:[]}, S={ib:{me:[]}}, calls=[], toasts=[];
let result, thread;
const act=async (url,body)=>{calls.push({url,body}); return result();};
const DRAFT={};
const ctx=vm.createContext({D,S,DRAFT,act,post:act,SW:{},sfx(){},render(){},ibLoad(){},cardsLoad(){},
  freshFor(){},findT(){return [null,thread]}, wToast(t){toasts.push(t)}});
const api=vm.runInContext([
  slice('// start decision-receipts.js','// end decision-receipts.js'),
  slice('const esc=s=>String(s==null?', '\n'),
  slice('function looseAsks(', 'const memoBy='),
  slice('const needKey=', 'function mineCard('),
  slice('const batchAsk=', 'const denyBox='),
  slice('function askBtns(a)', '/* 312 번호'),
  'let denyFor=null,fixFor=null;',
  slice('const askPending=', '/* 7. 슈퍼모드'),
  slice('const needPending=', 'function sendToPlop'),
  '({askSend,askAll,askAllB,askBtns,looseAsks,mineN,needKey,needDo,needActs})'
].join('\n'),ctx);
const ship={id:42,kind:'올리기',title:'같은 일',job:{id:7}};
D.asks=[ship,ship,{...ship,id:43}];
S.ib.me=[{id:7,need:{ref:'ask:42',kind:'ship'}}];
assert.equal(api.mineN(),2);
assert.equal(api.looseAsks()[0].id,43);
assert.equal(api.looseAsks([{need:{ref:'job:42'}}]).length,2);
assert.match(api.askBtns(ship),/나중에.*올리기/);
assert.doesNotMatch(api.askBtns(ship),/이 일 동안/);
assert.match(api.askBtns({...ship,yesL:'<제목>'}),/&lt;제목&gt;/);
assert.match(api.askBtns({id:10,kind:'시작 전',fix_label:'고치기'}),/askfix/);
S.ib.me=[];
D.asks=[{id:1},{id:2},ship,{id:3,mac:true},{id:4,kind:'고르기'},{id:5,kind:'시작 전'},{id:6,kind:'키'}];
const raw=api.askAllB(D.asks).match(/data-ids="([^"]+)"/)[1];
assert.equal(raw,'1,2');
D.asks.push({id:7});
result=()=>({decided:[1,7]});
await Promise.all([api.askAll('allow',raw),api.askAll('allow',raw),api.askSend(1,'0')]);
assert.equal(calls.length,1);
assert.equal(calls[0].url,'/asks/selected');
assert.equal(JSON.stringify(calls[0].body),'{"ids":[1,2],"allow":true}');
assert.equal(toasts.at(-1),'1개 허용했어요');
const ids=()=>D.asks.map(a=>a.id).join(',');
assert.equal(ids(),'2,42,3,4,5,6,7');
result=()=>{throw Error('offline')};
await api.askAll('deny',raw);
await api.askSend(2,'once');
assert.equal(ids(),'2,42,3,4,5,6,7');
result=()=>({ok:true});
await Promise.all([api.askSend(2,'once'),api.askSend(2,'0')]);
assert.equal(calls.length,4);
assert.equal(ids(),'42,3,4,5,6,7');
const action={id:'yes',label:'올리기',call:{path:'/ask/42',body:{allow:true}}};
thread={id:7,s:'mine',need:{ref:'ask:42',kind:'ship',acts:[action]}};
const key=api.needKey(thread.need,action);
assert.match(api.needActs(thread),/data-key=/);
await api.needDo(7,0,'outdated');
assert.equal(calls.length,4);
result=()=>{throw Error('offline')};
await api.needDo(7,0,key);
assert.equal(thread.s,'mine');
result=()=>({ok:true});
await Promise.all([api.needDo(7,0,key),api.needDo(7,0,key),api.askSend(42,'once')]);
assert.equal(calls.length,6);
assert.equal(ids(),'3,4,5,6,7');
console.log('inbox_web OK, scripts parsed',scripts);

D.done=[{id:7,report:{execution:{approved:true}}}];
D.asks=[ship,{...ship,id:48,job:{id:8}}];
S.ib.me=[];
assert.equal(api.looseAsks().map(a=>a.id).join(','),'48');
D.done=[];

D.asks=[{id:91,kind:'시작 전',fix_label:'고쳐서 시작'},{id:92,kind:'올리기'}];
S.stack=[{t:'thread',id:91},{t:'ask',id:91}];
S.sel={inbox:'ask:91'};
S.page='inbox';
DRAFT['fix:91']='순서대로';
let wake;
result=()=>new Promise(resolve=>{wake=resolve});
const outgoing=api.askSend(91,'once',null,'순서대로');
assert.match(api.askBtns(D.asks[0]),/aria-busy="true"/);
assert.equal(DRAFT['fix:91'],'순서대로');
wake({ok:true}); await outgoing;
assert.deepEqual(S.stack,[{t:'thread',id:91}]);
assert.equal(S.sel.inbox,undefined);
assert.equal(ids(),'92');
assert.equal(DRAFT['fix:91'],undefined);
result=()=>{throw Object.assign(new Error('conflict'),{status:409})};
await api.askSend(92,'0');
assert.equal(ids(),'');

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
