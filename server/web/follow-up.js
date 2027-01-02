/* 다음 말은 완성된 마지막 답에서만 고른다. 전송 전에는 기기 밖으로 나가지 않는다. */
const followUp=(()=>{
 const accepted=new Set(),composing=new WeakSet();
 const target=e=>e.composedPath?.()[0]||e.target;
 for(const type of ['compositionstart','compositionend'])doc.addEventListener(type,e=>{
  const el=target(e);if(!el)return;
  if(type==='compositionstart')composing.add(el);else composing.delete(el)
 },true);
 function words(source){
  const s=String(source||'').slice(0,2200).trim().toLowerCase();
  if(s.length<12||/[?？]$/.test(s)||/비밀번호|인증 ?번호|비밀 파일|허용할까요|승인이 필요|골라 주세요|선택해 주세요|결제|password|api key/.test(s))return '';
  if(/오류|문제가|실패|동작하지|안 돼|에러|error/.test(s))return '원인과 해결 방법을 알려 줘';
  if(/비교|차이|후보|두 가지|세 가지|시안|장단점|대안|방법이|옵션/.test(s))return /\||표로/.test(s)?'어떤 걸 추천하는지 알려 줘':'표로 비교해 줘';
  if(/수정|고쳤|바꿨|반영했|업데이트|바뀌|바꾼/.test(s))return '바뀐 점만 정리해 줘';
  if(/설정|사용법|설치|순서|절차|사용할 수/.test(s))return '예시를 하나 보여 줘';
  if(/자료|원문|조사|출처/.test(s))return '참고한 자료를 정리해 줘';
  if(/문서|보고서|계획|초안|작성|목록/.test(s))return '빠진 내용이 있는지 확인해 줘';
  return s.length>=100?'핵심만 세 줄로 요약해 줘':''
 }
 function offer(key,source,previous){
  const text=words(source);
  if(!text||text===previous||accepted.has(key))return null;
  return {key,text}
 }
 function thread(d){
  if(!d||d.need||!['new','done'].includes(d.phase)||!Array.isArray(d.items))return null;
  const r=d.items.findLast(i=>i.kind!=='opened');if(!r||r.failed||r.checking)return null;
  let source='';
  if(r.kind==='talk'&&r.who==='plop'&&r.done===true&&!r.relay)source=r.text;
  if(r.kind==='result'&&r.latest!==false&&!r.next?.length&&!r.pass)source=[r.head,r.summary,r.text].filter(Boolean).join(' ');
  return offer(`t${d.id}-${r.kind}-${r.id||r.job||0}-${r.at||0}`,source,d.items.findLast(x=>x.who==='me')?.text)
 }
 function room(items,name){
  const r=items?.at(-1);if(r?.k!=='reply'||r.wait||r.failed)return null;
  return offer(`r${name}-${r.talk||r.rid||0}-${r.at||0}`,r.text,items.findLast(x=>x.k==='me')?.text)
 }
 function talk(items){
  const r=items?.at(-1);if(r?.role!=='hub'||r.done!==true||r.failed||r.line||r.thread)return null;
  return offer('h'+r.id,r.text,items.findLast(x=>x.role==='me')?.text)
 }
 // 실제 입력값과 초안은 건드리지 않는다. 전송 직전에 같은 답에 대한 문구인지 다시 확인한다.
 function show(el,b,next,normal){
  if(!b||!el)return;
  if(!next&&!b.dataset.phrase)return;
  const fallback=normal??el.dataset.idleHint??el.placeholder;
  if(next){
   el.dataset.idleHint=fallback;
   el.placeholder=next.text;
   b.dataset.phrase=next.key;
   b.setAttribute('aria-label','추천 문구 보내기, '+next.text);
   b.title='추천 문구 보내기 (Space 또는 Tab)';
  }else{
   el.placeholder=fallback;
   delete el.dataset.idleHint;
   delete b.dataset.phrase;
   if(normal===undefined){b.setAttribute('aria-label','보내기');b.title='보내기 (⏎)'}
  }
  b.classList.toggle('follow-up',!!next)
 }
 function shortcut(e,el){
  return !!el&&el===target(e)&&!el.value&&!composing.has(el)&&!e.defaultPrevented&&!e.repeat&&!e.isComposing&&e.keyCode!==229
    &&!e.ctrlKey&&!e.metaKey&&!e.altKey&&!e.shiftKey&&(e.key==='Tab'||e.key===' ')
 }
 function take(next,b){
  if(!next||next.key!==b?.dataset.phrase||!b.isConnected||!b.getClientRects().length||b.disabled||accepted.has(next.key))return false;
  accepted.add(next.key);if(accepted.size>96)accepted.delete(accepted.values().next().value);
  return true
 }
 return {thread,room,talk,show,shortcut,take}
})();
