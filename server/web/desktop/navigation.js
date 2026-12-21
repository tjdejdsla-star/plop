const navActions=[
 ['main','작업실','columns'],['inbox','내 차례와 새 결과','room'],['memo','메모장','note'],
 ['made','만든 것','box'],['auto','자동화','loop'],['history','활동 기록','hist']
];
function buildFrame(){
 ui.innerHTML=`<style>${doc.getElementById('desktop-style').textContent}</style>
 <div id="shell">
  <header id="bar">
   <div class="controls">${btn('home','plop 작업실',logo(),'brand')}
    <span class="divider"></span>${icon('sidebar','프로젝트 목록 접기 또는 펼치기','panel')}
    ${icon('back','뒤로','back')}${icon('forward','앞으로','fwd')}
    <span id="crumb"></span>
   </div>
   ${btn('search','프로젝트, 스레드, 파일 찾기',ic('search')+'<span>프로젝트, 스레드, 파일 찾기</span><kbd>'+MOD+' K</kbd>','search')}
   <div class="controls end"><div id="connection"></div><span class="divider"></span>
    ${icon('layout','화면 구성','tune')}${icon('activity','최근 활동 열기 또는 닫기','grid')}
    ${icon('inspector','검토 창 열기 또는 닫기','side')}${icon('pop','새 창으로 열기','ext')}
   </div>
  </header>
  <div id="panes">
   <nav id="rail" aria-label="주 메뉴"></nav>
   <aside id="projects" aria-label="프로젝트와 스레드">
    <div class="heart">
     <button class="water" title="내 차례와 새 결과" aria-label="내 차례와 새 결과" data-do="inbox"><canvas id="glass" aria-hidden="true"></canvas></button>
     <div id="pulse"></div>
    </div>
    <div id="pj-head"><b>프로젝트</b><div class="grow"></div><span id="filter"></span>
     ${icon('tree-search','목록에서 찾기','search')}${icon('new-project','새 프로젝트','plus')}</div>
    <label id="pj-search" hidden>${ic('search')}<input id="find" placeholder="목록에서 찾기" aria-label="목록에서 찾기">${icon('tree-search','검색 닫기','x')}</label>
    <div id="tree"></div>
    ${btn('new','새 스레드',ic('pencil')+'새 스레드<span class="grow"></span><kbd>'+MOD+' N</kbd>','new-thread')}
   </aside>
   <div id="west" class="grip" role="separator" tabindex="0" aria-label="프로젝트 목록 너비" aria-orientation="vertical"></div>
   <main id="chat" class="pane">
    <div class="strip"><div id="tabs" aria-label="열린 대화"></div>${icon('new','새 스레드','plus')}<div class="grow"></div>${icon('options','대화 메뉴','more')}</div>
    <div id="reading"><div id="log"><div id="messages"></div></div>
     ${icon('bottom','최신 대화로 이동','down',{},'jump','hidden')}
    </div>
    <div id="dock"><div id="decision"></div>
     <div id="composer">
      <div id="attached"></div><textarea id="entry" rows="1" spellcheck="true" aria-label="요청 입력"></textarea>
      <div class="inputActions">
       ${icon('attach','파일 첨부','plus')}<div id="scope"></div><div id="engine"></div><div id="working-folder"></div><div id="request-mode"></div><div class="grow"></div>
       ${icon('review-request','보낼 내용 확인','checked')}${icon('expand-entry','크게 쓰기','pencil')}
       ${icon('send','보내기','up',{},'send','disabled')}
      </div><input type="file" id="upload" multiple hidden>
     </div>
    </div>
    <section id="activity"></section>
    <section id="library" hidden></section>
   </main>
   <div id="east" class="grip" role="separator" tabindex="0" aria-label="검토 창 너비" aria-orientation="vertical"></div>
   <aside id="inspect" class="pane" aria-label="검토 창">
    <div id="inspect-tabs" class="strip"></div><div id="inspect-bar"></div>
    <div id="evidence"><div id="output"></div><div id="meta"></div></div>
    <div id="inspect-footer"></div>
   </aside>
  </div>
  <footer id="statusbar"></footer>
 </div>
 <div id="layer" hidden></div><div id="toast" hidden role="status"></div>
 <div id="announce" aria-live="polite" class="sr"></div>`
}
function layout(){
 if(!ui)return;
 const w=node.clientWidth||innerWidth,h=node.clientHeight||innerHeight;
 const full=X.inspect&&!X.subtle, side=!X.hidden&&!X.subtle&&(!full||w>=1120);
 const west=clamp(224,X.side,Math.min(410,w-918)), avail=w-64-(side?west+6:0);
 const east=full?Math.round(clamp(335,avail*X.split,avail-445)):0;
 const box=q('#shell');
 box.style.setProperty('--west',(side?west:0)+'px');
 box.style.setProperty('--east',east+'px');
 box.classList.toggle('no-tree',!side);box.classList.toggle('no-inspector',!full);
 box.classList.toggle('no-activity',!X.activity||X.subtle||h<585);
 box.classList.toggle('no-meta',!X.meta||east<636||X.compare||X.device==='desktop'&&east<780);
 box.classList.toggle('compact',w<1230);box.classList.toggle('small',h<750);
 q('#west').setAttribute('aria-valuenow',west);q('#east').setAttribute('aria-valuenow',east);
 q('[data-do=activity]').setAttribute('aria-pressed',String(!box.classList.contains('no-activity')));
 q('[data-do=inspector]').setAttribute('aria-pressed',String(full));q('[data-do=sidebar]').setAttribute('aria-pressed',String(side));
 wakeGlass();fitDevices()
}
function resizeGrip(grip,x){
 const area=q('#panes').getBoundingClientRect();
 if(grip==='west')X.side=clamp(224,x-q('#rail').offsetWidth-area.left,410);
 else X.split=clamp(.27,(area.right-x)/(area.right-q('#chat').getBoundingClientRect().left),.72);
 layout()
}
function setupGrips(){
 for(const g of qa('.grip')){
  g.onpointerdown=e=>{if(e.button===0){g.setPointerCapture(e.pointerId);g.classList.add('held')}};
  g.onpointermove=e=>{if(g.hasPointerCapture(e.pointerId))resizeGrip(g.id,e.clientX)};
  g.onlostpointercapture=()=>{g.classList.remove('held');saveWidths()};
  g.onkeydown=e=>{if(e.key==='ArrowLeft'||e.key==='ArrowRight'){
   e.preventDefault();resizeGrip(g.id,g.getBoundingClientRect().x+(e.key==='ArrowRight'?15:-15));saveWidths()
  }};
  g.ondblclick=()=>{if(g.id==='west')X.side=280;else X.split=.5;layout();saveWidths()}
 }
 function saveWidths(){write('width',X.side);write('split',X.split)}
}
function sidebar(){
 const rows=ids(),active=X.tool||'main',me=X.index.turnCount??rows.filter(r=>r.phase==='me').length;
 setHtml('#rail',navActions.map(([a,l,i])=>icon(a,l,i,{},active===a?'chosen':'',active===a?'aria-current="page"':'')).join('')+
  '<div class="grow"></div>'+icon('keys','단축키와 상태 안내','grid')+icon('settings','설정','settings'));
 setHtml('#pulse',btn('inbox','내 차례 '+me+'개',`내 차례 <b>${me}</b>${ic('fwd')}`,'mine')+
  `<div class="pulses">${summary(rows,'me')||'<span class="muted">확인할 일 없음</span>'}</div>`);
 setHtml('#filter',btn('filter','표시할 스레드',X.filter?mark(X.filter):'모두','filter'));
 setHtml('#crumb',btn('project-menu','프로젝트 선택',ic('deskFolder')+`<span class="truncate">${esc(X.project||'작업실')}</span>`+ic('chev'),'crumb'));
 q('[data-do=back]').disabled=X.at<=0;q('[data-do=forward]').disabled=X.at>=X.trail.length-1;
 const conn=X.offline?'연결 확인':/^(?:127\.0\.0\.1|localhost|\[::1\])$/.test(location.hostname)?'이 Mac':location.hostname||'연결됨';
 setHtml('#connection',btn('device','연결 상태 보기',`<span class="pin ${X.offline?'off':''}"></span><span class="truncate">${esc(conn)}</span>${ic('chev')}`,'connection'));
 setHtml('#statusbar',`${btn('project-menu','프로젝트 선택',ic('deskFolder')+esc(X.project||'작업실'),'path')}
  <span>/</span> <span class="truncate">${esc(X.tool?navActions.find(r=>r[0]===X.tool)?.[1]:X.thread?currentTitle():'프로젝트 대화')}</span>
  ${btn('history','활동 기록',ic('doc')+'활동 기록','path')}<span class="grow"></span>
  <span class="pin ${X.offline?'off':''}"></span>${X.offline?'연결 끊김':'연결됨'}${textBtn('usage','사용량')}`);
 renderTree();renderTabs()
}
function names(){
 const names=[...new Set([...projectList().map(p=>p.name),...ids().map(t=>t.project)])].filter(Boolean);
 if(ids().some(t=>!t.project))names.push('');return names
}
function displayName(t){
 const duplicate=ids().some(v=>v.id!==t.id&&v.title===t.title&&v.project===t.project);
 return esc(t.title)+(duplicate?' <small>#'+t.id+'</small>':'')
}
function renderTree(){
 const match=X.find.trim().toLowerCase(),dict=new Map();
 for(const t of ids()){if(!dict.has(t.project))dict.set(t.project,[]);dict.get(t.project).push(t)}
 const tree=names().map(p=>{
  const children=(dict.get(p)||[]).filter(t=>(!X.filter||t.phase===X.filter||(X.filter==='wait'&&['apply','later'].includes(t.phase)))&&
   (!match||[t.title,t.project,t.engine].join(' ').toLowerCase().includes(match)));
  if(!children.length&&(X.filter||match&&!p.toLowerCase().includes(match)))return '';
  const open=!X.folded.has(p)||!!match,selected=!X.tool&&X.project===p;
  return `<div class="branch"><div class="folder ${selected?'selected':''}">
   ${icon('fold',(p||'그 밖의 일')+(open?' 접기':' 펼치기'),'chev',{p,focus:'fold'+p},open?'':'shut','aria-expanded="'+open+'"')}
   ${btn('project',p||'그 밖의 일',ic('deskFolder')+`<b class="truncate">${esc(p||'그 밖의 일')}</b><small>${children.length}</small>`,'pj',{p,focus:'p'+p})}
   </div>${open?`<div class="leaves">${children.map(t=>btn('thread',t.title+' · '+(phases[t.phase]||'완료'),
     `<span class="grow"><span class="truncate">${displayName(t)}</span><small>${t.engine?agent(t.engine):''}${age(t.updated)}</small></span>${mark(t.phase)}`,
     'leaf '+(selected&&t.id===X.thread?'chosen':''),{id:t.id,focus:'t'+t.id},selected&&t.id===X.thread?'aria-current="page"':'')).join('')}</div>`:''}</div>`
 }).join('');
 setHtml('#tree',tree||empty(X.filter||match?'검색 결과 없음':'프로젝트 없음','',X.filter||match?textBtn('clear-filter','모두 보기'):textBtn('new-project','새 프로젝트')))
}
function renderTabs(){
 const list=X.tabs.map(item).filter(t=>t&&t.project===X.project);
 const project=btn('project','프로젝트 대화',ic('room')+(X.project?'프로젝트 대화':'작업실'),'tab '+(!X.thread?'chosen':''),{p:X.project});
 const tabs=list.map(t=>`<div class="thread-tab ${X.thread===t.id?'chosen':''}">${btn('thread',t.title,agent(t.engine,true)+`<span class="truncate">${displayName(t)}</span>`,'tab',{id:t.id})}${icon('close-tab',t.title+' 탭 닫기','x',{id:t.id})}</div>`);
 if(setHtml('#tabs',project+tabs.join('')))q('#tabs .chosen')?.scrollIntoView({block:'nearest',inline:'nearest'})
}
function visit(p='',id=0,mode='push'){
 const t=item(id);if(id&&!t){message('새로고침 필요');return}
 if(t)p=t.project;
 if(p&&!projectExists(p)){message('프로젝트 다시 선택');return}
 if(mode==='push'&&(p!==X.project||id!==X.thread||X.at<0)){
  X.trail=X.trail.slice(0,X.at+1).concat({p,id}).slice(-60);X.at=X.trail.length-1
 }
 X.tool='';q('#library').hidden=true;
 rememberPosition();
 X.project=p;X.thread=id;X.limit=80;X.room=X.log=null;X.loading=true;X.loadError='';
 if(id&&!X.tabs.includes(id))X.tabs.push(id);
 if(p||id)X.folded.delete(p);
 if(!id&&p&&!X.tabs.some(n=>item(n)?.project===p))X.tabs.push(...group(p).slice(0,3).map(r=>r.id));
 write('folded',[...X.folded]);write('tabs',X.tabs.slice(-48));write('route',{p,id});
 sidebar();loadDraft();renderConversation(true);
 if(!X.pin)chooseJob(t?.job||rowsHere().find(r=>r.job)?.job||0,true);
 readConversation(true);
 q('#announce').textContent=currentTitle()+' 대화'
}
function move(delta){
 if(X.tool){closeTool();return}
 let i=X.at+delta;
 while(X.trail[i]){
  const {p,id}=X.trail[i];
  if((id&&item(id))||(!id&&(!p||projectExists(p)))){X.at=i;visit(p,id,'pop');return}
  i+=delta
 }
}
