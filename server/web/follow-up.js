/* 다음 말은 완성된 마지막 답에서만 고른다. 전송 전에는 기기 밖으로 나가지 않는다. */
const followUp=(()=>{
 const accepted=new Set(),composing=new WeakSet();
 const target=e=>e.composedPath?.()[0]||e.target;
 for(const type of ['compositionstart','compositionend'])doc.addEventListener(type,e=>{
  const el=target(e);if(!el)return;
  if(type==='compositionstart')composing.add(el);else composing.delete(el)
 },true);
 const translate=s=>globalThis.plopT?.(s)||s;
 const phoneSpace=()=>/iPhone|iPod/.test(globalThis.navigator?.userAgent||'');
 function words(source,previous){
  const s=String(source||'').slice(0,2200).trim().toLowerCase();
  if(s.length<12||/[?？]$/.test(s)||/비밀번호|인증 ?번호|비밀 파일|허용할까요|승인이 필요|골라 주세요|선택해 주세요|결제|password|api key/.test(s))return '';
  const prev=String(previous||'').slice(-240), visual=/화면|디자인|비포|전후|시각적|미리보기/.test(s+' '+prev);
  if(/오류|문제가|실패|동작하지|안 돼|에러|error/.test(s))return '왜 그런지 다시 확인해줘';
  if(/pdf/.test(s)&&/수정|변경|고쳤|반영|바꿨|바뀐/.test(s))return 'PDF에서 바뀐 부분 보여줘';
  if(visual&&/수정|고쳤|바꿨|반영했|업데이트|바뀌|바꾼|시안/.test(s))return /비포/.test(prev)?'비포 애프터로 보여줘':'전후 화면 보여줘';
  if(/비교|차이|후보|두 가지|세 가지|시안|장단점|대안|방법이|옵션/.test(s))return /\||표로/.test(s)?'넌 어떤 게 제일 나아 보여?':'뭐가 다른지 표로 보여줘';
  if(/수정|고쳤|바꿨|반영했|업데이트|바뀌|바꾼/.test(s))return '뭐가 바뀌었는지 보여줘';
  if(/설정|사용법|설치|순서|절차|사용할 수/.test(s))return '어디서 어떻게 쓰는지 보여줘';
  if(/자료|원문|조사|출처/.test(s))return '원문도 같이 보여줘';
  if(/문서|보고서|계획|초안|작성|목록/.test(s))return '빠진 거 있는지 확인해줘';
  return s.length>=100?'핵심만 정리해줘':''
 }
 function offer(key,source,previous){
  const text=translate(words(source,previous));
  if(!text||text.replace(/\s/g,'')===String(previous||'').replace(/\s/g,'')||accepted.has(key))return null;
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
 // 회색 글자는 초안이 아니다. 수락 시점에도 같은 답과 같은 제안인지 확인한다.
 function show(el,b,next,normal){
  if(!b||!el)return;
  if(!next&&!b.dataset.phrase)return;
  const fallback=normal??el.dataset.idleHint??el.placeholder;
  if(next){
   el.dataset.idleHint=fallback;
   el.placeholder=next.text;
   b.dataset.phrase=next.key;
   b.dataset.offer=next.text;
   b.dataset.accept=phoneSpace()||globalThis.matchMedia?.('(pointer:coarse)').matches?translate('넣기'):'Tab';
   b.setAttribute('aria-label',translate('추천 문구 넣기')+', '+next.text);
   b.title=translate(phoneSpace()?'스페이스로 추천 문구 넣기':'Tab으로 추천 문구 넣기');
   el.setAttribute('aria-keyshortcuts',phoneSpace()?'Space':'Tab');
  }else{
   el.placeholder=fallback;
   delete el.dataset.idleHint;
   delete b.dataset.phrase;
   delete b.dataset.offer;
   delete b.dataset.accept;
   el.removeAttribute('aria-keyshortcuts');
   if(normal===undefined){b.setAttribute('aria-label','보내기');b.title='보내기 (⏎)'}
  }
  b.classList.toggle('follow-up',!!next)
 }
 function shortcut(e,el){
  return !!el&&el===target(e)&&!el.value&&!composing.has(el)&&!e.defaultPrevented&&!e.repeat&&!e.isComposing&&e.keyCode!==229
    &&!e.ctrlKey&&!e.metaKey&&!e.altKey&&!e.shiftKey&&(phoneSpace()?e.key===' ':e.key==='Tab')
 }
 function take(next,b){
  if(!next||next.key!==b?.dataset.phrase||next.text!==b.dataset.offer||!b.isConnected||!b.getClientRects().length||b.disabled||accepted.has(next.key))return false;
  accepted.add(next.key);if(accepted.size>96)accepted.delete(accepted.values().next().value);
  return true
 }
 // iPhone의 화면 키보드는 keydown 대신 beforeinput만 알리는 경우도 있다.
 doc.addEventListener('beforeinput',e=>{
  if(!phoneSpace()||e.defaultPrevented||!e.cancelable||e.isComposing||e.inputType!=='insertText'||e.data!==' ')return;
  const field=target(e);
  if(!field||field.value||field.disabled||field.readOnly||composing.has(field)||field.dataset?.idleHint==null)return;
  const b=field.closest?.('.comp,#composer')?.querySelector('.follow-up');
  if(!b||b.disabled||!b.isConnected||!b.getClientRects().length)return;
  e.preventDefault();b.click()
 },true);
 return {thread,room,talk,show,shortcut,take}
})();
