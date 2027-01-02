// node server/tests/follow_up_test.cjs
const assert=require('node:assert/strict'),vm=require('node:vm'),fs=require('node:fs');
const hooks={},doc={addEventListener:(name,cb)=>hooks[name]=cb};
const src=fs.readFileSync(require('node:path').join(__dirname,'../web/follow-up.js'),'utf8');
const f=vm.runInNewContext(src+'\nfollowUp',{doc});
const text='두 가지 방법의 차이를 정리했어요.', me={kind:'talk',who:'me',text:'어떻게 달라?'};
const end={kind:'talk',who:'plop',id:9,done:true,text};
const t={phase:'done',id:1,items:[me,end]};
const next=f.thread(t);
assert.equal(next.text,'뭐가 다른지 표로 보여줘');
assert.equal(f.thread({...t,items:[{...me,text:'비포 애프터로 봐야겠어'},{...end,text:'답장칸 화면을 수정했어요.'}]}).text,'비포 애프터로 보여줘');
assert.equal(f.thread({...t,items:[me,{...end,text:'미술 PDF의 목차와 예시를 수정했어요.'}]}).text,'PDF에서 바뀐 부분 보여줘');
for(const state of [{phase:'busy'},{need:true},{items:[{...end,done:false}]},
  {items:[{...end,failed:true}]},{items:[{...end,relay:true}]},{items:[end,me]},
  {items:[{...me,text:next.text},end]},{items:[{...end,text:'비밀번호가 든 파일의 차이를 비교했어요.'}]},
  {items:[{...end,text:'두 가지 방법을 비교할까요?'}]},{items:[{kind:'result',text,next:['주의']}]}])
  assert.equal(f.thread({...t,...state}),null);
assert.equal(f.room([{k:'reply',text,wait:true}],'room'),null);
assert.equal(f.room([{k:'reply',text}],'room').text,next.text);
assert.equal(f.talk([{role:'hub',text,done:true}]).text,next.text);
const target={value:''}, e={key:'Tab',target};
assert.ok(f.shortcut(e,target)&&!f.shortcut({...e,key:' '},target));
const phone=vm.runInNewContext(src+'\nfollowUp',{doc:{addEventListener(){}},navigator:{userAgent:'iPhone'}});
assert.ok(!phone.shortcut(e,target)&&phone.shortcut({...e,key:' '},target));
for (const k of ['repeat','isComposing','defaultPrevented','ctrlKey','metaKey','altKey','shiftKey'])
  assert.ok(!f.shortcut({...e,[k]:true},target));
for(const evt of [{keyCode:229},{key:'Enter'},{key:'ArrowRight'},{target:{value:''}}])
  assert.ok(!f.shortcut({...e,...evt},target));
hooks.compositionstart(e);assert.ok(!f.shortcut(e,target));hooks.compositionend(e);
target.value='가';assert.ok(!f.shortcut(e,target));target.value='';
const b={dataset:{phrase:next.key,offer:next.text},isConnected:true,getClientRects:()=>[{}]};
assert.ok(!f.take({...next,text:'다른 문구'},b));
assert.ok(!f.take(next,{...b,isConnected:false})&&!f.take(next,{...b,getClientRects:()=>[]}));
assert.ok(!f.take(f.thread({...t,id:2}),b));
assert.ok(f.take(next,b)&&!f.take(next,b)&&!f.thread(t));
console.log('follow-up OK');
