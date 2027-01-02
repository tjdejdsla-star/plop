const WB={sort:'priority', direction:1, items:null, seq:0, failed:false, filter:'all', query:'', finding:false, pins:new Set()};
const wbDate=new Intl.DateTimeFormat('ko-KR',{month:'short',day:'numeric'});
const wbTime=new Intl.DateTimeFormat('ko-KR',{hour:'2-digit',minute:'2-digit',hourCycle:'h23'});
const wbFilters={all:'전체',me:'내 차례',run:'하는 중',paused:'멈춤',apply:'반영 대기',new:'새 결과',done:'지난 대화',pin:'고정',later:'나중에'};
const wbMain=['all','me','run'];
const wbMatch=(r,k)=>k==='all'||(k==='pin'?r.pinned:r.phase===k);
const wbItem=id=>(WB.items||[]).find(t=>t.id===+id);
// The event stream carries only an invalidation, never any text.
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
      const mark='';   // 12-17 사용자 요청: 시간 표시 없앰: 같은 이름은 #번호로만 가른다(앱과 같게)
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
    const all=[t.title,t.project,PN(t.project),t.engine,t.model,t.sub].join(' ').normalize().toLowerCase();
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
  const terms=WB.query.trim().toLowerCase().split(/\s+/).filter(Boolean);
  const allRows=wbSorted((WB.items||[]).filter(r=>!terms.length||terms.every(q=>[r.title,r.project,r.engine,r.model,r.sub].join(' ').toLowerCase().includes(q))));
  const groups=new Map();
  if(!WB.query||WB.project!=null) for(const r of allRows) if(r.project) groups.set(r.project,[...(groups.get(r.project)||[]),r]);
  const names=[...groups.keys()].sort((a,b)=>a.localeCompare(b,'ko')).slice(0,8);
  if(WB.project!=null&&!names.includes(WB.project)){ names.unshift(WB.project); if(names.length>8) names.pop(); }
  const count=list=>{ const me=list.filter(r=>r.phase==='me').length, run=list.filter(r=>r.phase==='run').length; return me?'내 차례 '+me:run?'하는 중 '+run:list.length+'개'; };
  const projBlock=(names.length&&(!WB.query||WB.project!=null))?`<div class="wbp-p"><div class="wbp-ph"><b>프로젝트별 보기</b>${WB.project!=null?`<button data-act="wbProject">전체 보기</button>`:''}</div>${names.map(name=>{ const list=groups.get(name)||[], on=WB.project===name; return `<button class="${on?'on':''}" data-act="wbProject" data-v="${esc(name)}" aria-pressed="${on}" title="${on?'누르면 필터 해제':esc(PN(name))+' 프로젝트만 보기'}">${ic('deskFolder')}<span>${esc(PN(name))}</span><small>${count(list)}</small>${ic(on?'x':'chev')}</button>`; }).join('')}</div>`:'';
  if(!t) return projBlock?`<div class="pg wbprev"><div class="bd"><p class="wb-msg" role="status">대화 없음</p>${projBlock}</div></div>`:'<div class="pg wbprev"></div>';
  const step=(n,label)=>`<button class="ib${n>0?' fl':''}" data-act="wbStep" data-v="${rows[i+n]?.id||''}" aria-label="${label}" title="${label}"${rows[i+n]?'':' disabled'}>${ic('back')}</button>`;
  const meta=[wbFilters[t.phase],PN(t.project),t.model||t.engine].filter(Boolean);
  const sub=(t.sub||'').trim();
  return `<div class="pg wbprev"><div class="bd">
    <div class="wbp-h"><span>미리보기</span><span class="sp"></span>${rows.length>1?`<small aria-label="${rows.length}개 중 ${i+1}번째">${i+1} / ${rows.length}</small>${step(-1,'이전 미리보기')}${step(1,'다음 미리보기')}`:''}</div>
    <h2>${esc(t.title)}</h2><p class="wbp-m">${meta.map(x=>`<span>${esc(x)}</span>`).join('')}</p>
    ${sub&&![t.title,t.project,wbFilters[t.phase]].includes(sub)?`<p class="wbp-s">${esc(sub)}</p>`:''}
    <div class="wbp-a"><button class="btn k" data-act="wbOpen" data-id="${t.id}">대화 열기</button></div>
    ${projBlock}
  </div></div>`;
}
// The server already orders the rows. Only a title is added where the group changes.
const wbGroup=t=>t.pinned?'고정됨':wbFilters[t.phase]||wbFilters.done;
function wbEmpty(){
  if(WB.failed) return '<button data-act="wbReload">다시 불러오기</button>';
  if(!WB.items) return '불러오는 중…';
  const q=WB.query.trim(), all=' <button data-act="wbReset">전체 보기</button>';
  if(q) return `“${esc(q)}” 검색 결과 없음`+all;
  if(WB.filter==='me') return '내 차례 없음'+all;
  if(WB.filter==='run') return '진행 중인 작업 없음'+all;
  return WB.filter!=='all'||WB.project!=null?'일치하는 대화 없음'+all:'대화 없음';
}
function wbRows(){
  const hits=wbHits();
  const tabs=Object.entries(wbFilters).map(([k,v])=>{
    const n=hits.filter(r=>wbMatch(r,k)).length;
    return `<button data-act="wbFilter" data-v="${k}" aria-pressed="${WB.filter===k}"${wbMain.includes(k)?'':' class="wb-extra"'}>${v}<span>${k!=='all'&&n||''}</span></button>`;
  }).join('');
  const list=wbSorted(hits), marks=conversationStamps(list);
  const titled=WB.filter==='all'&&WB.sort==='priority';
  // 12-18 Claude 스레드 목록 결: 묶음 머리 "내 차례 · 2 ⌄", 좁은 화면에서 눌러 접고 편다.
  const counts={}, shut=WB.folded||=new Set;
  if(titled) list.forEach(t=>{ const g=wbGroup(t); if(g) counts[g]=(counts[g]||0)+1; });
  let group;
  const body=list.map(t=>{
    const hint=marks.get(+t.id), tag=hint?.startsWith('#')?hint:'';
    const status=t.queued?'기다림':wbFilters[t.phase]||'대화', phase=t.queued?'wait':t.phase;
    const note=[t.title,status,t.project].includes(t.sub?.trim())?'':t.sub;
    /* 한 마디가 없는 지난 스레드는 한 줄로: 프로젝트는 오른쪽 끝에 옅게 */
    const where=WB.project==null&&t.project?PN(t.project):'', short=phase==='done'&&!note&&!tag;
    const sub=[where&&!short?`<span class="wb-project">${esc(where)}</span>`:'',
      tag?`<span class="wb-tag">${esc(tag)}</span>`:'', note?`<span class="wb-note">${esc(note)}</span>`:''].join('');
    const name=titled?wbGroup(t):'', fold=name&&shut.has(name);
    const cap=name&&name!==group?`<h2 class="wb-cap"><button data-act="wbFold" data-v="${esc(name)}" aria-expanded="${!fold}">${name}<span> · ${counts[name]}</span>${ic('chev')}</button></h2>`:'';
    group=name;
    if(fold) return cap;
    return `${cap}<div class="wb-row is-${esc(phase)}">
      <button class="wb-open" data-act="wbOpen" data-id="${t.id}" aria-current="false">
        <span class="wb-name"><b>${esc(t.title)}</b>${sub?`<small>${sub}</small>`:''}</span>
        ${t.pinned?'<span class="wb-sr wb-pin">고정됨</span>':''}
        <time>${esc([!tag&&hint,short&&where].filter(Boolean).join(' · '))}</time>
        <span class="wb-status" data-phase="${esc(phase)}"><i aria-hidden="true"></i><span class="wb-sr">${esc(status)}</span></span>
        ${ic('chev','wb-go')}
      </button>
      <button type="button" class="wb-slide" data-act="wbPin" data-id="${t.id}" hidden${WB.pins.has(+t.id)?' disabled':''}>${t.pinned?'고정 해제':'고정'}</button>
      <button class="wb-actions" data-act="wbActions" data-id="${t.id}" aria-label="${esc(t.title)} 동작" aria-haspopup="menu">${ic('more')}</button>
      ${pjBenchShots(t)}
    </div>`;
  }).join('');
  return {controls:`${WB.project==null?'':`<button class="wb-proj" data-act="wbProject" aria-label="${esc(PN(WB.project))}만 보는 중. 모두 보기">${ic('deskFolder')}${esc(PN(WB.project))}${ic('x')}</button>`}
    <div class="wb-tabs" role="group" aria-label="작업실 필터">${tabs}</div>`,
    rows:body&&!WB.failed?body:`<p class="wb-msg" role="status">${wbEmpty()}</p>${body}`};
}
const wbFinding=()=>WB.finding||=!!WB.query;
function wbHTML(){
  const tools=`<button class="ib wb-more" data-act="wbMore" aria-label="골라 보기" title="골라 보기" aria-haspopup="menu">${ic('more')}</button>
    <button class="ib wb-reload" data-act="wbReload" title="새로고침" aria-label="작업실 새로고침">${ic('wbRefresh')}</button>
    <button class="ib wb-find" data-act="wbFind" aria-label="작업실에서 찾기">${ic('search','wb-lens')}${ic('x','wb-close')}</button>`;
  return `<div class="pg work-desk">${LH('작업실','',tools,true)}
    <div class="wb-field"><label>${ic('search')}<input type="search" data-in="wbQuery" aria-label="작업실 찾기" placeholder="대화, 프로젝트 찾기" autocomplete="off"></label>
      <button type="button" class="wb-clear" data-act="wbClear" aria-label="검색어 지우기">${ic('x')}</button></div>
    <div id="wb-tools"></div><div class="bd work-scroll wb-items" id="wb-list"></div></div>`;
}
// A phone shows the search line only on request. Wider pages always show it.
function wbFindSync(desk){
  const on=wbFinding(), b=$('.wb-find',desk);
  desk.classList.toggle('finding',on);
  b.setAttribute('aria-label',on?'찾기 닫기':'작업실에서 찾기');
  b.setAttribute('aria-expanded',on);
}
function wbFind(on){
  WB.finding=on;
  if(!on){WB.query='';delete DRAFT.wbQuery}
  renderMain();
  $(on?'[data-in=wbQuery]':'.wb-find')?.focus({preventScroll:true});
}
// 검색창을 닫거나 범위를 바꾸지 않고, 키보드와 지우기 버튼에 같은 경로를 쓴다.
function wbClear(field){
  if(!field)return;
  field.value='';
  field.focus({preventScroll:true});
  field.dispatchEvent(new Event('input',{bubbles:true}));
}
// The search line, or the chosen filter while a phone keeps the line closed.
const wbTop=()=>$$('.work-desk [data-in=wbQuery],.wb-tabs [aria-pressed=true]').find(b=>b.offsetWidth);
// Rendering replaces the list. Keep keyboard navigation on the same control.
function wbReorder(action,value) {
  const trigger=SR.activeElement;
  const keyboard=action==='wbMore'||(trigger?.matches(':focus-visible') && trigger.closest('.work-desk'));
  renderMain();
  if(!keyboard || S.page!=='workbench') return;
  const target=$$('.work-desk [data-act]').find(b=>b.dataset.act===action&&b.dataset.v===value&&b.offsetWidth);
  (target||wbTop())?.focus({preventScroll:true});
}
// Reuse the app menu and keep the list visible. Only the chosen action mutates data.
function wbMenu(action,id,t,at){
  const trigger=$$('.work-desk [data-act]').find(b=>b.dataset.act===action&&(!id||+b.dataset.id===id)&&b.offsetWidth);
  if(!trigger) return;
  const filter=action==='wbMore';
  const sort=(label,key)=>[label,()=>{WB.sort=WB.sort===key?'priority':key;WB.direction=key==='updated'?-1:1;wbReorder(action)},WB.sort===key?'on':'',''];
  const items=filter?$$('.wb-tabs .wb-extra').map(b=>{
    const key=b.dataset.v;
    return [wbFilters[key],()=>{WB.filter=key;wbReorder(action)},WB.filter===key?'on':'',b.querySelector('span').textContent];
  }).filter(x=>x[2]||x[3]).concat(narOn()?[['새로고침',wbLoad,'','']]:[sort('최근 활동순','updated'),sort('이름순','title'),sort('프로젝트순','project')]):[
    [t.pinned?'고정 해제':'고정',()=>wbAction('wbPin',id),WB.pins.has(id)?'off':'']
  ];
  if(!items.length)return;
  const r=trigger.getBoundingClientRect();
  ctxAt(items,at?.x??r.left,at?.y??r.bottom);
  const menu=$('#ctx');
  menu.classList.add('wb-menu');
  menu.setAttribute('aria-label',trigger.getAttribute('aria-label'));
  const keys=menu.querySelectorAll('button');
  if(filter) keys.forEach((b,i)=>{
    const count=doc.createElement('span');
    count.textContent=items[i][3];
    b.append(count);
  });
  else keys.forEach(b=>b.insertAdjacentHTML('afterbegin',ic('wbPin')));
  menu._wbTrigger=trigger;
  placeContextMenu(menu);
}
function wbAction(a,id,v,keys=false){
  wbCloseSlide();
  const t=wbItem(id);
  if(a==='wbMore'||(a==='wbActions'&&t))return wbMenu(a,id,t);
  if(a==='wbReload') return wbLoad();
  if(a==='wbFind') return wbFind(!wbFinding());
  if(a==='wbClear') return wbClear($('#mn .pane:not([data-gone]) [data-in=wbQuery]'));
  if(a==='wbFilter'){ WB.filter=v; wbReorder(a,v); return; }
  if(a==='wbFold'){ const f=WB.folded||=new Set; f.has(v)?f.delete(v):f.add(v); wbReorder(a,v); return; }
  if(a==='wbProject'){ WB.project=(v&&WB.project!==v)?v:null; WB.preview=null; wbReorder(a,v); return; }
  if(a==='wbStep'){ WB.preview=+v; renderMain(); return; }
  if(a==='wbReset'){ WB.query=''; WB.filter='all'; WB.project=null; delete DRAFT.wbQuery; wbReorder(a,v); return; }
  if(!t) return;
  if(a==='wbOpen'){
    wbView.open(id,keys);
    if(!findT(id)[1]) TC[id]={id,title:t.title,project:t.project,phase:t.phase==='later'?'me':t.phase,updated:t.updated,pinned:t.pinned};
    if(S.stack.length>1) S.stack.length=1;
    wbRoute.open(id);
    openThread(id,false);
  }else if(a==='wbPin'&&!WB.pins.has(id)){
    WB.pins.add(id); renderMain();
    post('/threads/'+id+'/pin',{on:!t.pinned}).then(()=>{SW.cardsAt=0; cardsLoad(true)},()=>wToast('고정 변경 실패')).finally(()=>{ WB.pins.delete(id); wbLoad() });
  }
}
// 밀기는 단추만 드러낸다. 손을 뗄 때는 대화를 열지도, 고정을 바꾸지도 않는다.
let wbSlideOff;
function wbCloseSlide(){ wbSlideOff?.(); }
function wbSlideStart(e,b){
  if(!e.isPrimary||(narOn()&&e.clientX<=30)||$('#ctx'))return;  // 왼쪽 가장자리는 서랍
  const row=b.parentElement, action=$('.wb-slide',row);
  if(!action||action.disabled)return;
  const wasOpen=!action.hidden, height=b.offsetHeight;
  wbCloseSlide();
  if(wasOpen){row.classList.add('slid');action.hidden=false}
  const ctl=new AbortController(), opts={signal:ctl.signal,capture:true};
  let dragging=false, offset=0;
  const close=wbSlideOff=()=>{
    ctl.abort();
    row.classList.remove('sliding','slid');
    row.style.removeProperty('--wb-slide');
    row.style.removeProperty('--wb-height');
    action.hidden=true;
    wbSlideOff=null;
  };
  const move=m=>{
    if(m.pointerId!==e.pointerId)return;
    const dx=e.clientX-m.clientX, dy=Math.abs(e.clientY-m.clientY);
    if(!dragging){
      if(Math.max(Math.abs(dx),dy)<10)return;
      if(Math.abs(dx)<1.4*dy||(!wasOpen&&dx<0)||$('#ctx')||!row.isConnected)return close();
      dragging=true;
      row.style.setProperty('--wb-height',height+'px');
      row.classList.add('sliding');
      action.hidden=false;
    }
    const width=action.offsetWidth;
    offset=Math.max(0,Math.min(width,(wasOpen?width:0)+dx));
    row.style.setProperty('--wb-slide',offset+'px');
  };
  const up=m=>{
    if(m.pointerId!==e.pointerId)return;
    if(!dragging&&!wasOpen)return close();
    // 터치 종료 뒤 따라오는 합성 클릭만 막는다. 다음 탭이나 키보드 클릭은 통과한다.
    const stop=c=>{if(c.detail){c.preventDefault();c.stopImmediatePropagation()}};
    b.addEventListener('click',stop,{capture:true,once:true});
    const clear=()=>b.removeEventListener('click',stop,true);
    b.addEventListener('pointerdown',clear,{once:true});
    setTimeout(()=>{clear();b.removeEventListener('pointerdown',clear)},400);
    if(!dragging||offset<action.offsetWidth*.45)return close();
    row.classList.remove('sliding');
    row.classList.add('slid');
    row.style.removeProperty('--wb-slide');
    window.removeEventListener('pointermove',move,true);
    window.removeEventListener('pointerup',up,true);
  };
  window.addEventListener('pointermove',move,opts);
  window.addEventListener('pointerup',up,opts);
  window.addEventListener('pointercancel',close,opts);
  window.addEventListener('blur',close,opts);
  SR.addEventListener('pointerdown',p=>{if(!row.contains(p.target)||!p.isPrimary)close()},opts);
  window.addEventListener('keydown',k=>{
    if(k.key==='Escape'){k.preventDefault();k.stopPropagation();close();b.focus({preventScroll:true})}
  },opts);
}
function wbHold(e){
  const b=e.target.closest?.('.wb-open');
  if(!b)return;
  if(e.type==='pointerdown'&&e.pointerType==='touch')wbSlideStart(e,b);
  holdMenu(e,at=>{
    wbCloseSlide();
    if(b.isConnected)wbMenu('wbActions',+b.dataset.id,wbItem(b.dataset.id),at);
  });
}
// Right click, or a long press where the browser sends no contextmenu event (iOS Safari).
function holdMenu(e,menu){
  if(e.type==='contextmenu'){e.preventDefault();if(!$('#ctx'))menu({x:e.clientX,y:e.clientY});return}
  if(e.pointerType!=='touch') return;
  const at={x:e.clientX,y:e.clientY}, off=new AbortController(), end=()=>{clearTimeout(clock);off.abort()};
  const clock=setTimeout(()=>{
    off.abort();
    if($('#ctx')) return;
    // The finger is still down: its release must not open the conversation or close the menu.
    const stop=c=>{c.preventDefault();c.stopImmediatePropagation()};
    window.addEventListener('click',stop,{capture:true,once:true});
    window.addEventListener('pointerup',()=>setTimeout(()=>window.removeEventListener('click',stop,true),60),{once:true});
    menu(at);
  },480);
  window.addEventListener('pointermove',m=>{if(Math.hypot(m.clientX-at.x,m.clientY-at.y)>9)end()},{signal:off.signal});
  for(const k of ['pointerup','pointercancel']) window.addEventListener(k,end,{signal:off.signal});
}
window.addEventListener('focus',wbChanged);
window.addEventListener('plop-work-changed',wbChanged);
doc.addEventListener('visibilitychange',wbChanged);
function wbKeys(e,el){
  if(e.isComposing||S.page!=='workbench'||!el) return false;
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
    if(!field.offsetWidth) wbFind(true); field.focus(); field.select(); return true;
  }
  if(e.metaKey||e.ctrlKey||e.altKey||e.shiftKey) return false;
  if(e.key==='Escape'){
    if(el.closest('.wb-row')){wbTop()?.focus(); return true}
    if(query&&field.value){
      wbClear(field);
      return true;
    }
    if(query&&narOn()){wbFind(false); return true}
    return false;
  }
  if(el.dataset.act==='wbFilter'){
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
  if(e.key==='ArrowUp'&&i>=0){(rows[i-1]||wbTop())?.focus();return true}
  return false;
}
