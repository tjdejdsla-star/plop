const WB={sort:'priority', direction:1, items:null, seq:0, failed:false, filter:'all', query:'', pins:new Set(), used:new Map()};
const wbDate=new Intl.DateTimeFormat('ko-KR',{month:'short',day:'numeric'});
const wbTime=new Intl.DateTimeFormat('ko-KR',{hour:'2-digit',minute:'2-digit',hourCycle:'h23'});
function wbStamp(seconds){
  if(!seconds) return '';
  const d=new Date(seconds*1000);
  return d.toDateString()===new Date().toDateString()?wbTime.format(d):wbDate.format(d);
}
const wbFilters={all:'전체',me:'내 차례',run:'진행 중',apply:'반영 대기',new:'새 결과',done:'끝남',pin:'고정',draft:'초안',later:'나중에'};
const wbMatch=(r,k)=>k==='all'||(k==='pin'?r.pinned:k==='draft'?!!r.draft:r.phase===k);
const wbItem=id=>(WB.items||[]).find(t=>t.id===+id);
// The event stream carries only an invalidation, never the text of a draft.
let wbPending;
function wbChanged(){
  if(!S.on||S.page!=='workbench'||doc.hidden) return;
  clearTimeout(wbPending);
  wbPending=setTimeout(()=>{if(S.on&&S.page==='workbench'&&!doc.hidden) wbLoad()},240);
}
async function wbLoad(){
  clearTimeout(wbPending);
  const n=++WB.seq;
  try{
    const timeout=new AbortController();
    const clock=setTimeout(()=>timeout.abort(),12000);
    let data;
    try{data=await jget('/workbench',timeout.signal)}finally{clearTimeout(clock)}
    if(n!==WB.seq) return;
    if(data.version!==1||!Array.isArray(data.items)) throw Error();
    WB.items=data.items; WB.failed=false;
    const editor=SR&&$('#wb-dialog');
    if(editor) editor.onWorkbenchChange?.(wbItem(editor.dataset.thread));
  }catch(e){ if(n!==WB.seq) return; WB.failed=true; }
  if(S.page==='workbench'&&SR){renderMain();if(!WB.failed)wbRoute.ready()}
}
// No message content in the sidebar. Only show the time for collisions in a project.
function conversationStamps(rows){
  const groups=new Map(),result=new Map();
  for(const t of rows){
    const key=JSON.stringify([String(t.project||'').trim(), String(t.title||'이름 없는 일').normalize().trim().replace(/\s+/g,' ')]);
    if(!groups.has(key))groups.set(key,[]);
    groups.get(key).push(t);
  }
  for(const group of groups.values()){
    if(group.length<2)continue;
    const times=new Map();
    for(const t of group){
      const d=new Date(t.updated*1000);
      const mark=t.updated>0&&Number.isFinite(+d)?(d.getMonth()+1)+'/'+d.getDate()+' '+wbTime.format(d):'';
      if(!times.has(mark))times.set(mark,[]);
      times.get(mark).push(t.id);
    }
    for(const [mark,ids] of times){
      for(const id of ids) result.set(+id,mark&&ids.length===1?mark:'#'+Number(id));
    }
  }
  return result;
}
function wbHits(){
  const words=WB.query.trim().normalize().toLowerCase().split(/\s+/).filter(Boolean);
  return (WB.items||[]).filter(t=>{
    if(WB.project!=null&&t.project!==WB.project) return false;
    if(!words.length) return true;
    const all=[t.title,t.project,PN(t.project),t.engine,t.model,t.sub,t.draft].join(' ').normalize().toLowerCase();
    return words.every(s=>all.includes(s));
  });
}
function wbSorted(hits){
  const list=hits.filter(r=>wbMatch(r,WB.filter)), by=WB.sort;
  if(by!=='priority') list.sort((a,b)=>WB.direction*(by==='updated'?a.updated-b.updated:
    String(a[by]||'').localeCompare(String(b[by]||''),'ko',{numeric:true})));
  return list;
}
/* 824: 맥 작업실처럼 아무 대화도 안 열었을 때 오른쪽은 미리보기 */
function wbPreviewHTML(){
  const rows=wbSorted(wbHits()), i=Math.max(0,rows.findIndex(t=>t.id===WB.preview)), t=rows[i];
  if(!t) return '<div class="pg wbprev"></div>';
  const step=(n,label)=>`<button class="ib${n>0?' fl':''}" data-act="wbStep" data-v="${rows[i+n]?.id||''}" aria-label="${label}" title="${label}"${rows[i+n]?'':' disabled'}>${ic('back')}</button>`;
  const groups=new Map();
  if(!WB.query&&WB.project==null) for(const r of rows) if(r.project) groups.set(r.project,[...(groups.get(r.project)||[]),r]);
  const count=list=>{ const me=list.filter(r=>r.phase==='me').length, run=list.filter(r=>r.phase==='run').length; return me?'내 차례 '+me:run?'진행 중 '+run:list.length+'개'; };
  const meta=[wbFilters[t.phase],PN(t.project),t.model||t.engine].filter(Boolean);
  const sub=(t.sub||'').trim();
  return `<div class="pg wbprev"><div class="bd">
    <div class="wbp-h"><span>미리보기</span><span class="sp"></span>${rows.length>1?`<small aria-label="${rows.length}개 중 ${i+1}번째">${i+1} / ${rows.length}</small>${step(-1,'이전 미리보기')}${step(1,'다음 미리보기')}`:''}</div>
    <h2>${esc(t.title)}</h2><p class="wbp-m">${meta.map(x=>`<span>${esc(x)}</span>`).join('')}</p>
    ${sub&&![t.title,t.project,wbFilters[t.phase]].includes(sub)?`<p class="wbp-s">${esc(sub)}</p>`:''}
    <div class="wbp-a"><button class="btn k" data-act="wbOpen" data-id="${t.id}">대화 열기</button><button class="btn" data-act="wbEdit" data-id="${t.id}">${t.draft?'초안 편집':'초안 쓰기'}</button></div>
    ${groups.size?`<div class="wbp-p"><b>프로젝트별 보기</b>${[...groups].sort((a,b)=>a[0].localeCompare(b[0],'ko')).slice(0,8).map(([name,list])=>`<button data-act="wbProject" data-v="${esc(name)}">${ic('deskFolder')}<span>${esc(PN(name))}</span><small>${count(list)}</small>${ic('chev')}</button>`).join('')}</div>`:''}
  </div></div>`;
}
function wbRows(){
  const hits=wbHits();
  const tabs=Object.entries(wbFilters).map(([k,v])=>{
    const n=hits.filter(r=>wbMatch(r,k)).length;
    return `<button data-act="wbFilter" data-v="${k}" aria-pressed="${WB.filter===k}">${v}<span>${n}</span></button>`;
  }).join('');
  const extra=!['all','me','run'].includes(WB.filter);
  const more=`<button class="wb-more" data-act="wbMore" aria-label="${extra?wbFilters[WB.filter]+', ':''}작업실 필터 더 보기" aria-haspopup="menu" aria-pressed="${extra}">${extra?wbFilters[WB.filter]:'더 보기'}${ic('chev')}</button>`;
  const list=wbSorted(hits), by=WB.sort;
  const col=(k,v)=>`<button data-act="wbSort" data-v="${k}" aria-pressed="${by===k}">${v}${by!==k?'':WB.direction===1?' ↑':' ↓'}</button>`;
  const head=`<div class="wb-head"><div>${col('title','대화')}${col('project','프로젝트')}<span>상태</span>
    <span class="wb-model">모델</span>${col('updated','최근 활동')}</div><span></span></div>`;
  const marks=conversationStamps(list);
  const body=list.map(t=>{
    const hint=marks.get(+t.id);
    const tag=hint?.startsWith('#')?hint:'';
    const status=wbFilters[t.phase]||'대화', model=t.model||t.engine;
    const note=WB.filter==='draft'?t.draft:[t.title,status,t.project].includes(t.sub?.trim())?'':t.sub;
    const pin=t.pinned?'고정 해제':'고정', edit=t.draft?'초안 편집':'초안 쓰기';
    return `<div class="wb-row">
      <button class="wb-open" data-act="wbOpen" data-id="${t.id}" aria-current="false">
        <span class="wb-name"><b><span>${esc(t.title)}</span>${tag?'<span class="wb-tag">'+esc(tag)+'</span>':''}${t.pinned?ic('wbPin','wb-sign wb-pin'):''}${t.draft?ic('doc','wb-sign'):''}</b>${note?'<small>'+esc(note)+'</small>':''}</span>
        <span class="wb-project" title="${esc(PN(t.project))}">${esc(PN(t.project))||'개인'}</span>
        <span class="wb-status" data-phase="${esc(t.phase)}"><i aria-hidden="true"></i>${esc(status)}</span>
        <span class="wb-model" title="${esc(model)}">${esc(model)||'—'}</span>
        <time>${esc(!tag&&hint||wbStamp(t.updated))}</time>
      </button>
      <button class="wb-tool wb-actions" data-act="wbActions" data-id="${t.id}" aria-label="${esc(t.title)} 동작" aria-haspopup="menu">${ic('more')}</button>
      <button class="wb-tool${t.draft?' marked':''}" data-act="wbEdit" data-id="${t.id}" aria-label="${edit}" title="${edit}">${ic(t.draft?'doc':'wbEdit')}</button>
      <button class="wb-tool${t.pinned?' marked':''}" data-act="wbPin" data-id="${t.id}" aria-label="${pin}" title="${pin}" aria-pressed="${t.pinned}" ${WB.pins.has(t.id)?'disabled':''}>${ic('wbPin')}</button>
    </div>`;
  }).join('');
  const msg=WB.failed?'<button data-act="wbReload">불러오지 못했어요. 다시 시도</button>':!WB.items?'불러오는 중…':!body?
    (WB.filter==='draft'&&!WB.query?'대화 메뉴에서 다음에 보낼 초안을 저장할 수 있어요.':'해당하는 대화가 없어요.')+' <button data-act="wbReset">전체 보기</button>':'';
  return {controls:`<div class="wb-controls"><div class="wb-tabs" role="group" aria-label="작업실 필터">${tabs}${more}</div>
    ${by==='priority'?'':'<button class="wb-reset" data-act="wbSort" data-v="priority">기본 순서</button>'}</div>${WB.project==null?'':`<button class="wb-proj" data-act="wbProject" aria-label="${esc(PN(WB.project))}만 보는 중. 모두 보기">${esc(PN(WB.project))}${ic('x')}</button>`}${body?head:''}`,
    rows:`${msg?'<p class="wb-msg" role="status">'+msg+'</p>':''}${body}`};
}
function wbHTML(){
  return `<div class="pg work-desk">
    <header><h1>작업실</h1>
      <label>${ic('search')}<input type="search" data-in="wbQuery" aria-label="작업실 찾기" placeholder="대화, 프로젝트, 모델, 초안 검색" autocomplete="off"></label>
      <button data-act="wbReload" title="새로고침" aria-label="작업실 새로고침">${ic('wbRefresh')}</button>
    </header>
    <div id="wb-tools"></div><div class="bd work-scroll wb-items" id="wb-list"></div></div>`;
}
function wbImportBar(id){
  const t=S.page==='workbench'&&wbItem(id);
  if(!t||!t.draft||WB.used.get(t.id)===t.rev) return '';
  return `<button class="wb-bring" data-act="wbInsert" data-id="${t.id}">${ic('doc')}저장한 초안 불러오기</button>`;
}
// Rendering replaces the list. Keep keyboard navigation on the same control.
function wbReorder(action,value) {
  const trigger=SR.activeElement;
  const keyboard=action==='wbMore'||(trigger?.matches(':focus-visible') && trigger.closest('.work-desk'));
  renderMain();
  if(!keyboard || S.page!=='workbench') return;
  const target=$$('.work-desk [data-act]').find(b=>b.dataset.act===action&&b.dataset.v===value&&b.offsetWidth);
  (target||$('[data-in=wbQuery]'))?.focus({preventScroll:true});
}
// Reuse the app menu and keep the list visible. Only the chosen action mutates data.
function wbMenu(action,id,t){
  const trigger=$$('.work-desk [data-act]').find(b=>b.dataset.act===action&&(!id||+b.dataset.id===id)&&b.offsetWidth);
  if(!trigger) return;
  const filter=action==='wbMore';
  const items=filter?$$('.wb-tabs [data-act=wbFilter]').filter(b=>!b.offsetWidth).map(b=>{
    const key=b.dataset.v, count=b.querySelector('span').textContent;
    return [wbFilters[key],()=>{WB.filter=key;wbReorder(action)},WB.filter===key?'on':'',count];
  }).concat(narOn()?[]:[['최근 활동순',()=>{WB.sort=WB.sort==='updated'?'priority':'updated';WB.direction=-1;wbReorder(action)},WB.sort==='updated'?'on':'','']]):[
    [t.draft?'초안 편집':'초안 쓰기',()=>wbAction('wbEdit',id)],
    [t.pinned?'고정 해제':'고정',()=>wbAction('wbPin',id),WB.pins.has(id)?'off':'']
  ];
  if(!items.length)return;
  const r=trigger.getBoundingClientRect();
  ctxAt(items,r.left,r.bottom);
  const menu=$('#ctx');
  menu.classList.add('wb-menu');
  menu.setAttribute('aria-label',trigger.getAttribute('aria-label'));
  const keys=menu.querySelectorAll('button');
  if(filter) keys.forEach((b,i)=>{
    const count=doc.createElement('span');
    count.textContent=items[i][3];
    b.append(count);
  });
  else keys.forEach((b,i)=>b.insertAdjacentHTML('afterbegin',ic(i?'wbPin':'wbEdit')));
  menu._wbTrigger=trigger;
  placeContextMenu(menu);
}
function wbAction(a,id,v,keys=false){
  const t=wbItem(id);
  if(a==='wbMore'||(a==='wbActions'&&t))return wbMenu(a,id,t);
  if(a==='wbReload') return wbLoad();
  if(a==='wbSort'){
    WB.direction=WB.sort===v?-WB.direction:v==='updated'?-1:1;
    WB.sort=v; wbReorder(a,v); return;
  }
  if(a==='wbFilter'){ WB.filter=v; wbReorder(a,v); return; }
  if(a==='wbProject'){ WB.project=v??null; WB.preview=null; wbReorder(a,v); return; }
  if(a==='wbStep'){ WB.preview=+v; renderMain(); return; }
  if(a==='wbReset'){ WB.query=''; WB.filter='all'; WB.project=null; delete DRAFT.wbQuery; wbReorder(a,v); return; }
  if(!t) return;
  if(a==='wbOpen'){
    wbView.open(id,keys);
    if(!findT(id)[1]) TC[id]={id,title:t.title,project:t.project,phase:t.phase==='later'?'me':t.phase,updated:t.updated,pinned:t.pinned};
    if(S.stack.length>1) S.stack.length=1;
    wbRoute.open(id);
    openThread(id,false);
  }else if(a==='wbEdit') wbEdit(t);
  else if(a==='wbPin'&&!WB.pins.has(id)){
    WB.pins.add(id); renderMain();
    post('/threads/'+id+'/pin',{on:!t.pinned}).then(()=>{SW.cardsAt=0; cardsLoad(true)},()=>wToast('고정을 바꾸지 못했어요')).finally(()=>{ WB.pins.delete(id); wbLoad() });
  }else if(a==='wbInsert'){
    const el=$('#mn .pane:not([data-gone]) [data-in="th:'+id+'"]');
    if(!el||!t.draft) return;
    if(el.value||DRAFT['th:'+id]) return wToast('입력창이 비면 초안을 불러올 수 있어요');
    WB.used.set(id,t.rev); el.value=t.draft; el.dispatchEvent(new Event('input',{bubbles:true})); el.focus(); renderMain();
  }
}
window.addEventListener('focus',wbChanged);
window.addEventListener('plop-work-changed',wbChanged);
doc.addEventListener('visibilitychange',wbChanged);
function wbKeys(e,el){
  if(e.isComposing||S.page!=='workbench'||$('#wb-dialog')||!el) return false;
  const menu=$('#ctx.wb-menu');
  if(menu && e.key==='Escape'){ctxClose();menu._wbTrigger?.focus({preventScroll:true});return true}
  if(menu && ['ArrowDown','ArrowUp','Home','End'].includes(e.key)){
    const items=[...menu.querySelectorAll('button:enabled')],i=items.indexOf(el);
    const n=e.key==='Home'?0:e.key==='End'?items.length-1:i+(e.key==='ArrowDown'?1:-1);
    items[(n+items.length)%items.length]?.focus();return true;
  }
  if($('#ctx')||!el.closest('.work-desk')) return false;
  const query=el.dataset?.in==='wbQuery', field=el.closest('.work-desk').querySelector('[data-in=wbQuery]');
  if(!field) return false;
  if((e.metaKey||e.ctrlKey)&&!e.shiftKey&&!e.altKey&&(e.code==='KeyF'||e.key.toLowerCase()==='f')){
    field.focus(); field.select(); return true;
  }
  if(e.metaKey||e.ctrlKey||e.altKey||e.shiftKey) return false;
  if(e.key==='Escape'){
    if(el.closest('.wb-row')){field.focus(); return true}
    if(query&&field.value){
      field.value='';
      field.dispatchEvent(new Event('input',{bubbles:true}));
      return true;
    }
    return false;
  }
  if(['wbFilter','wbMore'].includes(el.dataset.act)){
    const tabs=$$('.wb-tabs button').filter(b=>b.offsetWidth), index=tabs.indexOf(el);
    if(e.key==='ArrowDown'){
      ($$('.wb-open').find(b=>b.offsetWidth)||field).focus(); return true;
    }
    const next={ArrowRight:index+1,ArrowLeft:index-1,Home:0,End:tabs.length-1}[e.key];
    if(Number.isInteger(next)){tabs[(next+tabs.length)%tabs.length]?.focus();return true}
  }
  if(!query&&!el.classList.contains('wb-open')) return false;
  const rows=$$('.wb-open').filter(b=>b.offsetWidth>0);
  if(query&&e.key==='Enter'){ if(rows.length===1) rows[0].click(); return true }
  const i=rows.indexOf(el);
  if(e.key==='ArrowDown'&&i<rows.length-1){rows[i+1].focus(); return true}
  if(e.key==='ArrowUp'&&i>=0){(rows[i-1]||$('[data-in=wbQuery]')).focus();return true}
  return false;
}
