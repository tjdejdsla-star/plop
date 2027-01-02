const navActions=[
 ['home','홈','home'],['main','작업실','wb'],['inbox','내 차례','tray'],['memo','메모','note'],
 ['made','만든 것','box'],['auto','자동화','loop'],['history','기록','record']
];
/* 탭이 다 안 들어가면 넘치는 쪽 끝만 옅어진다 */
function tabEdges(){const t=q('#tabs');if(!t)return;const l=t.scrollLeft>2,r=t.scrollWidth-t.clientWidth-t.scrollLeft>2;t.dataset.edge=(l?'l':'')+(r?'r':'')}
function buildFrame(){
 ui.innerHTML=`<style id="media-style"></style><style>${doc.getElementById('desktop-style').textContent}</style>
 <div id="shell">
  <header id="bar">
   <div class="controls">${btn('home','plop 홈',logo(),'brand')}
    ${icon('back','뒤로','back')}${icon('forward','앞으로','fwd')}
    <span id="crumb"></span>
   </div>
   ${btn('search','찾기와 명령',ic('search')+'<span>찾기</span><kbd>'+MOD+'K</kbd>','search')}
   <div class="controls end"><div class="panels">${icon('sidebar','프로젝트 목록','panel')}${icon('activity','활동과 터미널','low')}${icon('inspector','검토 창','side')}</div>
    ${icon('layout','화면 구성','tune')}${icon('pop','새 창으로 열기','window')}
   </div>
  </header>
  <div id="panes">
   <nav id="rail" aria-label="주 메뉴"></nav>
   <aside id="projects" aria-label="프로젝트와 스레드">
    <div class="heart">
     <button class="water" title="홈으로" aria-label="홈으로" data-do="home"><canvas id="glass" aria-hidden="true"></canvas></button>
    </div>
    <div id="pj-head"><b>프로젝트</b><div class="grow"></div><span id="filter"></span>
     ${icon('tree-search','목록에서 찾기','search')}${icon('new-project','새 프로젝트','plus')}</div>
    <label id="pj-search" hidden>${ic('search')}<input id="find" placeholder="목록에서 찾기" aria-label="목록에서 찾기">${icon('tree-search','검색 닫기','x')}</label>
    <div id="tree"></div>
    ${btn('new','새 스레드',ic('pencil')+'새 스레드<span class="grow"></span><kbd>'+NEWK+'N</kbd>','new-thread')}
    <section id="tool-pane"><header id="tool-head"></header><div id="tool-list"></div></section>
   </aside>
   <div id="west" class="grip" role="separator" tabindex="0" aria-label="프로젝트 목록 너비" aria-orientation="vertical"></div>
   <main id="chat" class="pane">
    <div id="aux-bar" class="strip"></div>
    <section id="home" aria-label="홈"><canvas id="sea" aria-hidden="true"></canvas>
     <div id="home-main"><div id="home-spot"><button type="button" id="home-drop" data-do="drop" data-drop="main" data-r="104" aria-label="plop 물방울"></button>
      <div id="home-doing" role="status"></div>
      <div id="home-say" role="status" hidden></div></div><div id="home-flow"></div></div>
    </section>
    <div class="strip"><div id="tabs" aria-label="열린 대화"></div>${icon('new','새 스레드','plus')}<div class="grow"></div><span class="thread-results"></span>${icon('options','대화 메뉴','more')}</div>
    <div id="reading"><nav class="thread-strip"></nav><div id="log"><div id="messages"></div></div>
     ${icon('bottom','최신 대화로 이동','down',{},'jump','hidden')}
    </div>
    <div id="dock"><div id="decision"></div>
     <div id="composer">
      <div id="attached"></div><textarea id="entry" rows="1" spellcheck="true" aria-label="요청 입력"></textarea>
      <div class="inputActions">
       ${icon('attach','추가','plus')}<div id="engine"></div><div id="working-folder"></div><div id="scope"></div><div class="grow"></div>
       ${icon('expand-entry','크게 쓰기','widen',{},'widen','hidden')}<div id="request-mode"></div>
       <div id="mic"></div>${icon('send','보내기','up',{},'send','disabled')}
      </div><input type="file" id="upload" multiple hidden>
     </div>
    </div>
    <section id="activity"></section>
    <section id="library" hidden></section>
   </main>
   <aside id="home-side" class="pane" aria-label="내 차례와 지난 대화"><div id="side-tabs" class="strip"></div><div id="side-body"></div></aside>
   <div id="east" class="grip" role="separator" tabindex="0" aria-label="검토 창 너비" aria-orientation="vertical"></div>
   <aside id="inspect" class="pane" aria-label="검토 창">
    <div id="beside"><div id="beside-head" class="strip"></div><div id="beside-body"></div>
     <div id="beside-dock" hidden><textarea id="beside-entry" rows="1" placeholder="답장" aria-label="이 스레드에 답장"></textarea>${icon('beside-send','보내기','up',{},'send','disabled')}</div></div>
    <div id="inspect-tabs" class="strip"></div><div id="inspect-now" hidden></div><div id="inspect-bar"></div>
    <div id="evidence"><div id="output"></div></div>
    <div id="inspect-footer"></div>
   </aside>
  </div>
  <footer id="statusbar"></footer>
 </div>
 <div id="layer" hidden></div><div id="toast" hidden role="status"></div>
 <div id="announce" aria-live="polite" class="sr"></div>`
 window.plopI18n?.ready.then(c=>q('#shell').toggleAttribute('data-abroad',c!=='ko'));   // 긴 말도 메뉴에 들어가게
}
/* 창은 늘 세 자리다: 메뉴, 목록, 하던 일. 메뉴를 고르면 목록만 바뀐다 */
const paneOf=()=>X.aux?'aux':isHome()?'home':X.tool&&!X.thread&&!inRoom()&&!(X.tool==='made'&&X.job&&made().length)?'blank':'work';
const inWork=()=>paneOf()==='work';
/* 스레드의 결과는 대화 안에서 다 보인다. 옆의 검토 창은 무엇을 열어 볼 때만 편다. 프로젝트 대화 옆에는 스레드 목록이 늘 있다(beside.js) */
const here=()=>X.thread||X.project;
const nothingYet=()=>guiding()?!rowsHere().length&&X.peek!==here():X.tool!=='made'&&!X.pin&&X.tab==='preview'&&X.peek!==here()&&!X.loadError;
const seesPanel=()=>X.tool==='made'||X.inspect&&!X.subtle&&!X.quiet;
const TALK=960;   // 만든 것 옆에 대화까지 펴는 데 드는 너비. 모자라면 대화로 옮겨 간다
function layout(){
 if(!ui)return;
 const w=node.clientWidth||innerWidth,h=node.clientHeight||innerHeight;
 const pane=paneOf(),work=pane==='work',made=X.tool==='made',full=work&&(made||X.inspect&&!X.subtle&&!X.quiet&&(w>=1120||!X.tool&&!(guiding()&&X.peek!==here())));
 const side=pane!=='home'&&X.tool!=='memo'&&(!!X.tool||!X.hidden&&!X.subtle&&w>=(full?1120:935));
 const rail=68,grip=7;
 const west=clamp(224,X.side,Math.min(410,w-rail-(full?798:470))), avail=w-rail-9-(side?west+grip:0),simple=easy(),alone=made&&work&&(avail<TALK||!X.thread||!X.talk);
 X.avail=avail;
 const east=!full?0:made?Math.round(clamp(420,avail*.62,avail-400)):Math.round(clamp(inRoom()?335:330,avail*(inRoom()?X.aside:X.split),avail-445));
 const box=q('#shell');
 box.style.setProperty('--west',(side?west:0)+'px');
 box.style.setProperty('--east',east+'px');
 box.style.setProperty('--seen',h+'px');   // 화면 자판이 뜨면 그 위로 보이는 높이
 for(const [k,v] of Object.entries({'no-tree':!side||X.aux==='page'&&!host.hasAttribute('data-aux-one'),'no-inspector':!full,'is-easy':simple,'no-activity':simple||!work||X.tool||!X.activity||X.subtle||h<585,'is-home':pane==='home','is-tool':!!X.tool,'is-aux':pane==='aux','is-page':X.aux==='page','is-blank':pane==='blank','is-alone':alone,'is-made':made,
  compact:w<1230,small:h<750,low:h<420,slim:h<228}))box.classList.toggle(k,!!v);
 const show={sidebar:work&&!X.tool,activity:work&&!X.tool&&!simple,inspector:work&&!made};
 for(const k in show)q('[data-do='+k+']').hidden=!show[k];
 q('#west').setAttribute('aria-valuenow',west);q('#east').setAttribute('aria-valuenow',east);
 q('[data-do=activity]').setAttribute('aria-pressed',String(!box.classList.contains('no-activity')));
 q('[data-do=inspector]').setAttribute('aria-pressed',String(full));q('[data-do=sidebar]').setAttribute('aria-pressed',String(side));
 placeAux();wakeGlass();fitDevices();
 // 작성칸 너비가 그대로여도 홈에서 대화로 가거나 옆 칸을 접으면 중심이 바뀐다.
 noteSpot()
}
function resizeGrip(grip,x){
 const box=id=>q(id).getBoundingClientRect(),end=box('#inspect').right;
 if(grip==='west')X.side=clamp(224,x-q('#rail').offsetWidth-box('#panes').left,410);
 else X[inRoom()?'aside':'split']=clamp(.27,(end-x)/X.avail,.72);   // layout 이 곱하는 것과 같은 너비로 나눈다
 layout()
}
/* 손잡이가 옮기는 칸의 끝. 손잡이는 잡기 쉽게 그보다 넓어, 손잡이 자리로 재면 칸이 튄다 */
const gripEdge=g=>g.id==='west'?q('#projects').getBoundingClientRect().right:q('#inspect').getBoundingClientRect().left;
function saveWidths(){write('width',X.side);write('split',X.split);write('aside',X.aside)}
function setupGrips(){
 let off=0;
 for(const g of qa('.grip')){
  g.onpointerdown=e=>{if(e.button===0){g.setPointerCapture(e.pointerId);g.classList.add('held');off=e.clientX-gripEdge(g)}};
  g.onpointermove=e=>{if(g.hasPointerCapture(e.pointerId))resizeGrip(g.id,e.clientX-off)};
  g.onlostpointercapture=()=>{g.classList.remove('held');saveWidths()};
  g.onkeydown=e=>{if(e.key==='ArrowLeft'||e.key==='ArrowRight'){
   e.preventDefault();resizeGrip(g.id,gripEdge(g)+(e.key==='ArrowRight'?15:-15));saveWidths()
  }};
  g.ondblclick=()=>{if(g.id==='west')X.side=baseWidth();else if(inRoom())X.aside=ASIDE;else X.split=.5;layout();saveWidths()}
 }
}
function sidebar(){
 const rows=ids(),active=X.tool||(isHome()?'home':'main'),me=turnN();
 if(!X.tool&&(X.project||X.thread))X.last={p:X.project,id:X.thread};
 const sign=(k,on)=>k==='home'?symbol():ic(on&&ICON[k+'F']?k+'F':k);
 setHtml('#rail',navActions.map(([a,l,i])=>btn(a,l+(a==='inbox'&&me?' '+me+'개':''),sign(i,active===a)+`<span>${l}</span>`+(a==='inbox'&&me?`<em>${me}</em>`:''),'nav '+(active===a?'chosen':''),{},active===a?'aria-current="page"':'')).join('')+
  '<div class="grow"></div>'+btn('keys','단축키와 상태 안내',ic('keyb'),'nav bare')+btn('preferences','설정',ic('settings')+'<span>설정</span>','nav',{page:SG3[0][0]}));
 setHtml('#filter',btn('filter','표시할 스레드',X.filter?mark(X.filter):'모두','filter'));
 setHtml('#crumb',isHome()||X.tool&&!X.thread&&!inRoom()||X.tool==='made'?'':btn('project-menu','프로젝트 선택',`<span class="truncate">${esc(X.project||'그 밖의 일')}</span>`+ic('chev'),'crumb'));
 q('[data-do=back]').disabled=X.at<=0;q('[data-do=forward]').disabled=X.at>=X.trail.length-1;
 const conn=X.waiting?'불러오는 중':X.offline?'연결 끊김':placeName();
 setHtml('#statusbar',(rows.length&&!isHome()&&!X.tool?btn('inbox','내 차례와 새 결과',['me','run','new'].map(k=>[k,k==='me'?me:rows.filter(t=>t.phase===k).length]).filter(v=>v[1]).map(([k,v])=>`<span class="tally">${mark(k)}${phases[k]} ${v}</span>`).join(''),'path'):'')+
  `<span class="grow"></span>${btn('device','연결 상태 보기',`<span class="pin ${X.offline?'off':''}"></span><span class="truncate">${esc(conn)}</span>`,'path')}${btn('usage','AI 사용량',useLine(),'text')}`);
 renderTree();renderTabs();layout();renderHome()
}
/* 가장 많이 찬 한도 하나만. 자세한 것은 누르면 */
function useLine(){
 const full=asList(D.usage?.plans).filter(p=>p.state!=='off').flatMap(p=>asList(p.windows).filter(w=>!w.group).map(w=>({ai:p.ai,pct:Math.round(+w.pct||0)}))).sort((a,b)=>b.pct-a.pct)[0];
 return '사용량'+(full?` ${agent(full.ai,true)}<b>${full.pct}%</b>`:'')
}
const symbol=()=>`<svg class="sym" viewBox="0 4 82 78" aria-hidden="true"><path d="${LOGO_D}"/></svg>`;
function names(){
 const names=[...new Set([...projectList().map(p=>p.name),...ids().map(t=>t.project)])].filter(Boolean);
 if(ids().some(t=>!t.project))names.push('');return names
}
function displayName(t){
 const twins=ids().filter(v=>v.title===t.title&&v.project===t.project),when=v=>age(v.updated);
 return twins.length>1?`<span class="twin"><span>${esc(t.title)}</span><small>${twins.some(v=>v.id!==t.id&&when(v)===when(t))?hm(t.updated):when(t)}</small></span>`:esc(t.title)
}
/* 프로젝트마다 열 줄까지. 자리는 내 차례, 지금 연 것, 안 본 결과, 하는 중이 먼저 갖고 줄의 차례는 그대로 둔다 */
const TREE_ROWS=10;
function treeRows(p,rows,all){
 if(all||X.wide.has(p)||rows.length<=TREE_ROWS)return rows;
 const need=t=>t.phase==='me'?0:!X.tool&&t.id===X.thread?1:t.phase==='new'?2:t.phase==='run'?3:4;
 const seats=new Set([...rows].sort((a,b)=>need(a)-need(b)).slice(0,TREE_ROWS));
 return rows.filter(t=>seats.has(t))
}
function renderTree(){
 const match=X.find.trim().toLowerCase(),dict=new Map();
 for(const t of ids()){if(!dict.has(t.project))dict.set(t.project,[]);dict.get(t.project).push(t)}
 const tree=names().map(p=>{
  const children=(dict.get(p)||[]).filter(t=>(!X.filter||t.phase===X.filter||(X.filter==='wait'&&['apply','later'].includes(t.phase)))&&
   (!match||[t.title,t.project,t.engine].join(' ').toLowerCase().includes(match)));
  if(!children.length&&(X.filter||match&&!p.toLowerCase().includes(match)))return '';
  const open=!X.folded.has(p)||!!match,selected=!X.tool&&X.project===p;
  const shown=treeRows(p,children,!!match||!!X.filter),rest=children.filter(t=>!shown.includes(t)),wide=X.wide.has(p)&&!match&&!X.filter&&children.length>TREE_ROWS;
  const more=rest.length||wide?btn('more-threads',(p||'그 밖의 일')+' 스레드 '+(wide?'접기':rest.length+'개 더 보기'),`<span class="grow">${wide?'접기':rest.length+'개 더 보기'}</span>${summary(rest)}${ic('chev')}`,'leaf more',{p,focus:'more'+p},'aria-expanded="'+wide+'"'):'';
  return `<div class="branch"><div class="folder ${selected?X.thread?'here':'selected':''}">
   ${icon('fold',(p||'그 밖의 일')+(open?' 접기':' 펼치기'),'chev',{p,focus:'fold'+p},open?'':'shut','aria-expanded="'+open+'"')}
   ${btn('project',p||'그 밖의 일',ic('deskFolder')+`<b class="truncate">${esc(p||'그 밖의 일')}</b>${open?'':summary(children)}`,'pj',{p,focus:'p'+p})}
   </div>${open?`<div class="leaves">${shown.map(t=>btn('thread',[t.title,AIN[aiK(t.engine)]||t.engine,phases[t.phase]||'완료',age(t.updated)].filter(Boolean).join(' · '),
     `<span class="truncate grow">${displayName(t)}</span>${prSign(t)}${sign(t.phase)}`,
     'leaf'+tone(t.phase)+' '+(selected&&t.id===X.thread?'chosen':''),{id:t.id,focus:'t'+t.id},selected&&t.id===X.thread?'aria-current="page"':'')+pjBenchShots(t,true)).join('')}${more}</div>`:''}</div>`
 }).join('');
 if(setHtml('#tree',tree||empty(X.filter||match?'찾은 것이 없어요':'프로젝트가 없어요','',X.filter||match?textBtn('clear-filter','모두 보기'):textBtn('new-project','새 프로젝트'))))pjLoadShots(q('#tree'))
}
function renderTabs(){
 const other=X.tool&&X.tool!=='inbox';
 const list=(other?[X.thread]:X.tabs).map(item).filter(t=>t&&t.project===X.project);
 const project=X.project?btn('project','프로젝트 대화',ic('room')+'프로젝트 대화','tab '+(!X.thread?'chosen':''),{p:X.project}):'';
 const tabs=list.map(t=>`<div class="thread-tab ${X.thread===t.id?'chosen':''}">${btn('thread',t.title,`<span class="truncate">${displayName(t)}</span>`,'tab',{id:t.id})}${other?'':icon('close-tab',t.title+' 탭 닫기','x',{id:t.id})}</div>`);
 if(setHtml('#tabs',project+tabs.join('')))q('#tabs .chosen')?.scrollIntoView({block:'nearest',inline:'nearest'});
 tabEdges()
}
function step(to){
 const at=X.trail[X.at];
 // 처음 그린 홈은 알림과 새로고침 복원을 기다린다. 그 뒤 직접 연 곳은 뒤늦은 복원으로 덮지 않는다.
 if(at)S.navRevision=(S.navRevision||0)+1;
 if(at&&JSON.stringify(at)===JSON.stringify(to))return;
 X.trail=X.trail.slice(0,X.at+1).concat(to).slice(-60);X.at=X.trail.length-1
}
function visit(p='',id=0,mode='push',tool='',resultJob=0){
 const t=item(id);if(id&&!t){message('새로 고쳐 주세요');return}
 if(t)p=t.project;
 if(p&&!projectExists(p)){message('프로젝트를 다시 골라 주세요');return}
 if(X.aux)leaveAux();
 if(tool!=='made')X.of='';
 if(mode==='push')step({p,id,tool,of:X.of});
 rememberPosition();
 X.tool=tool;X.pick=null;X.beside=0;X.besideLog=null;X.deep=false;if(p||id)FRESH.clear();sayAtHome('');
 X.project=p;X.thread=id;X.resultJob=resultJob;X.limit=80;X.room=X.log=null;X.loading=true;X.loadError='';
 if(id&&(!tool||tool==='inbox')&&!X.tabs.includes(id))X.tabs.push(id);
 if(tool==='inbox'&&turnCard.comparing(t?.need)&&!X.pin&&X.tab==='preview')X.peek=null;
 if(!tool&&(p||id))X.folded.delete(p);
 if(!tool&&!id&&p&&!X.tabs.some(n=>item(n)?.project===p))X.tabs.push(...group(p).slice(0,3).map(r=>r.id));
 write('folded',[...X.folded]);write('tabs',X.tabs.slice(-48));if(!tool&&(p||id))write('route',{p,id});
 sidebar();renderTool();loadDraft();renderConversation(true);
 if(!X.pin)chooseJob(t?.job||(inRoom()?0:rowsHere().find(r=>r.job)?.job)||0,true);
 readConversation(true);
 q('#announce').textContent=currentTitle()+' 대화'
}
/* 이름이 바뀐 프로젝트: 열어 둔 화면, 쓰던 글, 지나온 자리가 모두 새 이름을 따라간다 */
function projectRenamed({from,to}){
 for(const at of [...X.trail,X.last])if(at?.p===from)at.p=to;
 for(const kept of [X.drafts,X.positions])if(kept.has('p'+from)){kept.set('p'+to,kept.get('p'+from));kept.delete('p'+from)}
 if(X.folded.delete(from)){X.folded.add(to);write('folded',[...X.folded])}
 if(X.wide.delete(from))X.wide.add(to);
 if(X.of===from)X.of=to;
 if(X.project!==from)return;
 X.project=to;if(!X.tool)write('route',{p:to,id:X.thread})
}
function move(delta){
 if(X.aux==='page'){stepAux();return}
 let i=X.at+delta;
 while(X.trail[i]){
  const {p,id,tool,pick,of=''}=X.trail[i];
  if(pick||tool&&!id&&!(tool==='inbox'&&p)){X.at=i;showTool(tool,pick,'pop',of);return}
  if((id&&item(id))||(!id&&(!p||projectExists(p)))){X.at=i;X.of=of;visit(p,id,'pop',tool);return}
  i+=delta
 }
}
/* 바깥에서 부른 자리(알림, 트레이, 이어 주는 주소)를 넓은 화면에서 연다. 여기서 열 것이 아니면 false, 목록이 아직 안 왔으면 null.
   막 시작한 일은 목록에 아직 없을 수 있어, 없으면 새 목록을 한 번 받아 보고 정한다 */
let sought='';
deskThread=()=>X.on?(!X.tool&&!X.aux?X.thread:0):null;
deskOpen=function(kind,id){
 if(root.hasAttribute('data-studio-wait'))return null;
 if(!X.on)return false;
 if(kind==='memo'){showTool('memo',id?{key:'memo',id}:nook('found'));return true}
 if(kind==='inbox'){
  const x=id&&turnCard.find(id);
  if(x?.id&&turnCard.comparing(x.card))visit('',x.id,'push','inbox');
  else{showTool(kind);if(id)turnCard.show(id,q('#tool-list'))}
  return true
 }
 if(kind==='made'||kind==='auto'){showTool(kind);return true}
 if(kind==='projects'){showTool('history');return true}   // 프로젝트는 늘 왼쪽에 있다. 무엇이 끝났는지는 기록에 새것부터 모인다
 if(kind==='set'||kind==='keys'){if(kind==='keys')s3More=true;preferences(kind==='keys'?'mac':id&&(SETG[id]||'mac'));return true}
 if(kind==='plop'||kind==='talk'){goHome(false);return true}
 if(!['thread','ask','job','done'].includes(kind))return false;
 const job=kind==='job'||kind==='done'?+id:0,t=job?ids().find(t=>t.job===job)||item(threadOfJob(job)?.id):kind==='ask'?ids().find(t=>t.need?.ref==='ask:'+id)||item(turnCard.find('ask:'+id)?.id):item(id);
 if(t){
  if(kind==='ask')taskLine.focus(t.id,'ask:'+id);
  visit(t.project,t.id,'push','',kind==='done'?job:0);if(job)chooseJob(job);
  if(kind==='ask'){X.going={key:currentKey(),till:Date.now()+2500};towardTurn()}   // 스레드의 끝이 아니라 묻는 그 자리로
  return true
 }
 if(X.waiting)return null;   // 지난번 목록을 보이는 중이다. 새 목록에는 있을 수 있다
 if(sought!==kind+id){sought=kind+id;refresh(true)}
 if(X.syncing)return null;
 sought='';
 if(kind==='ask')showTool('inbox');else if(job&&(D.done||[]).some(d=>+d.id===job))auxiliary('made',()=>openJobResult(job),{title:'결과',one:true});else goHome(false);   // 스레드가 없는 확인은 내 차례의 카드에서 답한다
 return true
};
/// 스레드도 메뉴도 아닌 한 장을 오른쪽 자리에 연다. 좁은 화면이면 false
deskShow=function(title,prepare){
 if(!X.on||root.hasAttribute('data-studio-wait'))return false;
 auxiliary('made',prepare,{title,one:true});return true
};
