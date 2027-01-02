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
 const sign=(k,on)=>k==='home'?symbol():ic(on&&(ICON[k+'F']||plopGlyphs[k+'F'])?k+'F':k);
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
// StudioMenuGlyph.home uses the small-size artwork, not a crop of the wordmark.
// HubMac/Assets.xcassets/PlopSymbolSmall.imageset/plop-symbol-small.svg
const PLOP_SMALL_D='M17.65 86.81C17.35 86.80 17.05 86.78 16.75 86.74C16.45 86.71 16.15 86.67 15.86 86.61C15.56 86.56 15.27 86.49 14.97 86.42C14.68 86.34 14.39 86.26 14.11 86.16C13.82 86.07 13.54 85.97 13.26 85.85C12.99 85.74 12.71 85.61 12.44 85.48C12.17 85.35 11.91 85.20 11.65 85.05C11.39 84.90 11.13 84.74 10.89 84.57C10.64 84.40 10.39 84.22 10.16 84.03C9.92 83.85 9.69 83.65 9.47 83.45C9.25 83.25 9.03 83.04 8.83 82.82C8.62 82.60 8.42 82.38 8.23 82.15C8.03 81.91 7.85 81.68 7.67 81.43C7.50 81.19 7.33 80.94 7.17 80.68C7.02 80.42 6.87 80.16 6.73 79.90C6.59 79.63 6.46 79.36 6.34 79.08C6.22 78.81 6.11 78.53 6.00 78.24C5.90 77.96 5.81 77.67 5.73 77.38C5.65 77.10 5.58 76.80 5.52 76.51C5.46 76.21 5.41 75.92 5.37 75.62C5.33 75.32 5.30 75.02 5.28 74.72C5.26 74.42 5.25 74.12 5.25 73.82C5.25 73.52 5.27 73.22 5.29 72.92C5.31 72.62 5.34 72.32 5.39 72.02C5.43 71.72 5.49 71.43 5.55 71.13C5.61 70.84 5.69 70.55 5.77 70.26C5.86 69.97 5.95 69.69 6.06 69.40C6.16 69.12 6.28 68.84 6.40 68.57C6.52 68.30 6.66 68.03 6.80 67.76C6.94 67.50 7.10 67.24 7.26 66.98C7.42 66.73 7.59 66.48 7.77 66.24C7.94 66.00 8.13 65.76 8.32 65.53C8.52 65.30 8.72 65.08 8.93 64.86C9.14 64.65 9.36 64.44 9.58 64.24C9.81 64.04 10.04 63.85 10.28 63.66C10.52 63.48 10.76 63.30 11.01 63.14C11.26 62.97 11.52 62.81 11.78 62.66C12.04 62.52 12.31 62.38 12.58 62.25C12.85 62.12 13.13 61.99 13.41 61.88C13.68 61.77 13.97 61.67 14.26 61.58C14.54 61.49 14.83 61.41 15.12 61.34C15.42 61.27 15.71 61.21 16.01 61.15C16.30 61.10 16.60 61.06 16.90 61.03C17.20 61.00 17.50 60.99 17.80 60.98C18.10 60.97 18.40 60.97 18.70 60.98C19.00 60.99 19.30 61.02 19.60 61.05C19.90 61.08 20.20 61.13 20.50 61.18C20.79 61.24 21.09 61.30 21.38 61.37C21.67 61.45 21.96 61.53 22.24 61.63C22.53 61.72 22.81 61.83 23.09 61.94C23.37 62.06 23.64 62.18 23.91 62.31C24.18 62.45 24.45 62.59 24.70 62.74C24.96 62.89 25.22 63.05 25.47 63.22C25.72 63.39 25.96 63.57 26.19 63.76C26.43 63.95 26.66 64.14 26.88 64.34C27.10 64.55 27.32 64.76 27.53 64.97C27.73 65.19 27.93 65.42 28.13 65.65C28.32 65.88 28.50 66.12 28.68 66.36C28.85 66.61 29.02 66.86 29.18 67.11C29.34 67.37 29.48 67.63 29.62 67.90C29.76 68.16 29.89 68.43 30.01 68.71C30.13 68.98 30.25 69.26 30.35 69.55C30.45 69.83 30.54 70.12 30.62 70.41C30.70 70.70 30.77 70.99 30.83 71.28C30.89 71.58 30.95 71.88 30.99 72.17C31.03 72.47 31.06 72.77 31.07 73.07C31.09 73.37 31.10 73.67 31.10 73.97C31.10 74.27 31.09 74.57 31.06 74.87C31.04 75.17 31.01 75.47 30.96 75.77C30.92 76.07 30.87 76.36 30.80 76.66C30.74 76.95 30.66 77.24 30.58 77.53C30.49 77.82 30.40 78.11 30.29 78.39C30.19 78.67 30.08 78.95 29.95 79.22C29.83 79.50 29.69 79.77 29.55 80.03C29.41 80.30 29.26 80.56 29.10 80.81C28.94 81.06 28.77 81.31 28.59 81.56C28.41 81.80 28.22 82.03 28.03 82.26C27.83 82.49 27.63 82.71 27.42 82.93C27.21 83.14 26.99 83.35 26.77 83.55C26.54 83.75 26.31 83.94 26.07 84.13C25.83 84.31 25.59 84.49 25.34 84.65C25.09 84.82 24.83 84.98 24.57 85.13C24.31 85.28 24.04 85.42 23.77 85.55C23.50 85.68 23.23 85.80 22.95 85.91C22.67 86.02 22.38 86.12 22.10 86.21C21.81 86.30 21.52 86.38 21.23 86.46C20.94 86.53 20.64 86.59 20.34 86.64C20.05 86.69 19.75 86.73 19.45 86.76C19.15 86.79 18.85 86.81 18.55 86.82C18.25 86.82 17.95 86.82 17.65 86.81ZM60.39 86.59C60.09 86.57 59.79 86.54 59.49 86.50C59.19 86.46 58.90 86.41 58.60 86.35C58.31 86.30 58.01 86.23 57.72 86.15C57.43 86.08 57.14 86.00 56.85 85.90C56.57 85.81 56.28 85.71 56.00 85.60C55.72 85.49 55.45 85.37 55.17 85.25C54.90 85.12 54.63 84.99 54.36 84.85C54.10 84.71 53.84 84.56 53.58 84.40C53.32 84.24 53.07 84.08 52.83 83.90C52.58 83.73 52.34 83.55 52.10 83.36C51.87 83.18 51.64 82.98 51.41 82.78C51.19 82.58 50.97 82.38 50.76 82.16C50.55 81.95 50.34 81.73 50.14 81.50C49.94 81.28 49.75 81.04 49.57 80.81C49.38 80.57 49.20 80.33 49.03 80.08C48.86 79.83 48.70 79.58 48.54 79.32C48.39 79.06 48.24 78.80 48.10 78.53C47.96 78.27 47.83 78.00 47.71 77.72C47.58 77.45 47.47 77.17 47.36 76.89C47.25 76.61 47.16 76.32 47.07 76.04C46.98 75.75 46.90 75.46 46.82 75.17C46.75 74.87 46.69 74.58 46.63 74.28C46.58 73.99 46.53 73.69 46.49 73.39C46.46 73.09 46.43 72.79 46.41 72.49C46.39 72.19 46.38 71.89 46.38 71.59C46.38 71.29 46.38 70.99 46.40 70.69C46.42 70.39 46.44 70.09 46.48 69.79C46.51 69.49 46.56 69.19 46.61 68.90C46.66 68.60 46.72 68.31 46.79 68.01C46.86 67.72 46.94 67.43 47.03 67.14C47.11 66.85 47.21 66.57 47.31 66.29C47.42 66.00 47.53 65.73 47.65 65.45C47.77 65.17 47.90 64.90 48.04 64.63C48.18 64.37 48.32 64.10 48.48 63.84C48.63 63.59 48.79 63.33 48.96 63.08C49.13 62.83 49.30 62.59 49.48 62.35C49.67 62.11 49.86 61.88 50.05 61.65C50.25 61.42 50.45 61.20 50.66 60.98C50.87 60.77 51.09 60.56 51.31 60.36C51.54 60.15 51.76 59.96 52.00 59.77C52.23 59.58 52.47 59.40 52.72 59.22C52.96 59.05 53.21 58.88 53.47 58.72C53.72 58.56 53.98 58.41 54.25 58.27C54.51 58.12 54.78 57.98 55.05 57.86C55.32 57.73 55.60 57.61 55.88 57.50C56.16 57.39 56.44 57.28 56.73 57.19C57.01 57.09 57.30 57.01 57.59 56.93C57.88 56.85 58.18 56.78 58.47 56.72C58.76 56.66 59.06 56.61 59.36 56.57C59.66 56.53 59.96 56.50 60.26 56.47C60.55 56.44 60.85 56.39 61.13 56.37C61.40 56.36 61.62 56.37 61.90 56.39C62.18 56.40 62.50 56.46 62.80 56.47C63.10 56.47 63.40 56.46 63.70 56.42C64.00 56.39 64.30 56.33 64.59 56.26C64.88 56.18 65.16 56.09 65.44 55.97C65.72 55.86 65.99 55.73 66.25 55.58C66.51 55.43 66.77 55.26 67.00 55.08C67.24 54.90 67.47 54.69 67.68 54.48C67.89 54.27 68.09 54.04 68.27 53.80C68.45 53.56 68.61 53.30 68.76 53.04C68.91 52.78 69.04 52.51 69.15 52.23C69.26 51.95 69.35 51.66 69.42 51.37C69.49 51.08 69.54 50.78 69.57 50.48C69.61 50.18 69.62 49.88 69.61 49.58C69.60 49.28 69.57 48.98 69.52 48.68C69.47 48.38 69.40 48.09 69.31 47.80C69.22 47.52 69.04 47.23 68.99 46.96C68.94 46.69 69.03 46.48 69.02 46.20C69.01 45.93 68.95 45.61 68.93 45.31C68.91 45.01 68.90 44.70 68.90 44.40C68.90 44.10 68.91 43.80 68.92 43.50C68.94 43.20 68.97 42.90 69.01 42.60C69.05 42.30 69.10 42.01 69.15 41.71C69.21 41.42 69.28 41.12 69.35 40.83C69.43 40.54 69.51 40.25 69.61 39.97C69.70 39.68 69.80 39.40 69.92 39.12C70.03 38.84 70.15 38.56 70.28 38.29C70.41 38.02 70.55 37.75 70.70 37.49C70.84 37.23 71.00 36.97 71.16 36.72C71.33 36.47 71.50 36.22 71.68 35.98C71.86 35.74 72.04 35.50 72.24 35.27C72.43 35.04 72.64 34.82 72.84 34.60C73.05 34.38 73.27 34.17 73.49 33.97C73.71 33.77 73.94 33.57 74.18 33.38C74.41 33.20 74.65 33.02 74.90 32.84C75.15 32.67 75.40 32.51 75.65 32.35C75.91 32.19 76.17 32.04 76.44 31.91C76.71 31.77 76.98 31.63 77.25 31.51C77.53 31.39 77.81 31.28 78.09 31.17C78.37 31.07 78.66 30.97 78.94 30.88C79.23 30.80 79.52 30.72 79.82 30.65C80.11 30.59 80.40 30.53 80.70 30.48C81.00 30.43 81.30 30.39 81.60 30.36C81.90 30.33 82.20 30.31 82.50 30.30C82.80 30.29 83.10 30.29 83.40 30.30C83.70 30.31 84.00 30.33 84.30 30.36C84.60 30.38 84.90 30.42 85.20 30.47C85.49 30.52 85.79 30.57 86.08 30.64C86.38 30.70 86.67 30.78 86.96 30.87C87.24 30.95 87.53 31.04 87.81 31.15C88.10 31.25 88.38 31.36 88.65 31.48C88.93 31.61 89.20 31.74 89.46 31.87C89.73 32.01 89.99 32.16 90.25 32.31C90.51 32.47 90.76 32.63 91.01 32.80C91.26 32.98 91.50 33.16 91.73 33.34C91.97 33.53 92.20 33.72 92.42 33.93C92.65 34.13 92.86 34.34 93.07 34.55C93.28 34.77 93.49 34.99 93.68 35.22C93.88 35.45 94.07 35.68 94.25 35.92C94.43 36.16 94.60 36.41 94.77 36.66C94.93 36.91 95.09 37.17 95.24 37.43C95.38 37.69 95.52 37.96 95.65 38.23C95.79 38.50 95.91 38.78 96.02 39.05C96.14 39.33 96.24 39.62 96.34 39.90C96.43 40.19 96.52 40.47 96.60 40.77C96.67 41.06 96.74 41.35 96.80 41.64C96.86 41.94 96.91 42.24 96.95 42.53C96.99 42.83 97.02 43.13 97.04 43.43C97.06 43.73 97.07 44.03 97.07 44.34C97.07 44.64 97.06 44.94 97.04 45.24C97.02 45.54 96.99 45.84 96.96 46.14C96.92 46.43 96.87 46.73 96.82 47.03C96.76 47.32 96.69 47.62 96.62 47.91C96.54 48.20 96.46 48.49 96.36 48.77C96.27 49.06 96.17 49.34 96.06 49.62C95.94 49.90 95.82 50.18 95.69 50.45C95.56 50.72 95.42 50.99 95.28 51.25C95.13 51.51 94.98 51.77 94.81 52.02C94.65 52.28 94.48 52.52 94.30 52.76C94.12 53.01 93.93 53.24 93.74 53.47C93.54 53.70 93.34 53.93 93.13 54.14C92.93 54.36 92.71 54.57 92.49 54.77C92.27 54.98 92.04 55.17 91.80 55.36C91.57 55.55 91.33 55.73 91.08 55.90C90.84 56.08 90.58 56.24 90.33 56.40C90.07 56.55 89.81 56.70 89.54 56.84C89.28 56.98 89.00 57.11 88.73 57.24C88.46 57.36 88.18 57.47 87.89 57.58C87.61 57.68 87.33 57.78 87.04 57.87C86.75 57.95 86.46 58.03 86.17 58.10C85.87 58.17 85.58 58.23 85.28 58.27C84.98 58.32 84.66 58.34 84.39 58.39C84.12 58.45 83.93 58.58 83.66 58.59C83.38 58.60 83.06 58.49 82.76 58.47C82.46 58.45 82.16 58.45 81.86 58.47C81.56 58.49 81.26 58.53 80.97 58.59C80.67 58.65 80.38 58.73 80.10 58.83C79.81 58.93 79.54 59.05 79.27 59.19C79.00 59.33 78.74 59.48 78.50 59.65C78.25 59.83 78.01 60.02 77.79 60.22C77.57 60.42 77.36 60.64 77.17 60.87C76.98 61.10 76.80 61.35 76.64 61.61C76.49 61.86 76.34 62.13 76.22 62.40C76.10 62.68 75.99 62.96 75.91 63.25C75.82 63.53 75.76 63.83 75.71 64.13C75.66 64.42 75.64 64.73 75.63 65.03C75.63 65.33 75.64 65.63 75.68 65.93C75.71 66.23 75.77 66.52 75.85 66.81C75.92 67.10 76.05 67.40 76.13 67.67C76.20 67.94 76.25 68.14 76.30 68.41C76.35 68.67 76.38 68.98 76.42 69.27C76.46 69.57 76.50 69.87 76.53 70.17C76.55 70.47 76.57 70.77 76.58 71.07C76.59 71.37 76.59 71.67 76.58 71.97C76.57 72.28 76.55 72.58 76.53 72.88C76.50 73.17 76.47 73.47 76.42 73.77C76.38 74.07 76.32 74.37 76.26 74.66C76.20 74.95 76.13 75.25 76.05 75.54C75.97 75.83 75.88 76.11 75.78 76.40C75.68 76.68 75.58 76.97 75.46 77.24C75.35 77.52 75.23 77.80 75.10 78.07C74.97 78.34 74.83 78.61 74.68 78.87C74.54 79.13 74.38 79.39 74.22 79.65C74.06 79.90 73.89 80.15 73.71 80.39C73.54 80.64 73.35 80.87 73.16 81.11C72.97 81.34 72.77 81.57 72.57 81.79C72.36 82.01 72.15 82.22 71.94 82.43C71.72 82.64 71.49 82.84 71.27 83.04C71.04 83.23 70.80 83.42 70.56 83.60C70.32 83.78 70.07 83.95 69.82 84.12C69.57 84.29 69.32 84.44 69.06 84.59C68.80 84.75 68.53 84.89 68.26 85.02C67.99 85.16 67.72 85.29 67.44 85.40C67.17 85.52 66.89 85.63 66.60 85.74C66.32 85.84 66.03 85.93 65.75 86.02C65.46 86.10 65.17 86.18 64.87 86.24C64.58 86.31 64.28 86.37 63.99 86.42C63.69 86.47 63.39 86.51 63.09 86.54C62.79 86.58 62.49 86.60 62.19 86.61C61.89 86.63 61.59 86.63 61.29 86.63C60.99 86.63 60.69 86.61 60.39 86.59ZM13.08 51.61C12.78 51.61 12.48 51.59 12.18 51.56C11.88 51.52 11.58 51.48 11.29 51.42C10.99 51.36 10.70 51.29 10.41 51.20C10.12 51.12 9.83 51.02 9.55 50.91C9.27 50.80 9.00 50.68 8.73 50.54C8.46 50.41 8.19 50.26 7.94 50.10C7.68 49.94 7.43 49.77 7.19 49.59C6.94 49.41 6.71 49.22 6.48 49.02C6.26 48.82 6.04 48.61 5.84 48.39C5.63 48.17 5.43 47.94 5.25 47.71C5.06 47.47 4.88 47.22 4.72 46.97C4.56 46.72 4.40 46.46 4.26 46.19C4.12 45.93 3.99 45.65 3.87 45.37C3.75 45.10 3.65 44.81 3.55 44.53C3.46 44.24 3.38 43.95 3.31 43.65C3.25 43.36 3.19 43.06 3.15 42.76C3.11 42.47 3.08 42.16 3.07 41.86C3.06 41.56 3.06 41.26 3.07 40.96C3.08 40.66 3.11 40.36 3.14 40.06C3.18 39.76 3.24 39.46 3.30 39.17C3.37 38.87 3.44 38.58 3.54 38.29C3.63 38.00 3.73 37.72 3.85 37.44C3.96 37.16 4.09 36.89 4.23 36.62C4.37 36.36 4.52 36.10 4.69 35.84C4.85 35.59 5.02 35.34 5.21 35.10C5.39 34.87 5.59 34.63 5.80 34.41C6.00 34.19 6.22 33.98 6.44 33.78C6.66 33.58 6.90 33.38 7.14 33.20C7.38 33.02 7.63 32.85 7.88 32.69C8.14 32.53 8.40 32.38 8.67 32.25C8.94 32.11 9.22 31.99 9.50 31.88C9.78 31.76 10.06 31.66 10.35 31.58C10.64 31.49 10.93 31.42 11.23 31.36C11.52 31.29 11.82 31.25 12.12 31.21C12.42 31.18 12.72 31.16 13.02 31.15C13.32 31.14 13.63 31.14 13.93 31.16C14.23 31.18 14.56 31.26 14.83 31.26C15.09 31.26 15.28 31.13 15.53 31.18C15.78 31.24 16.06 31.48 16.33 31.59C16.61 31.71 16.91 31.79 17.20 31.85C17.50 31.91 17.80 31.93 18.10 31.93C18.40 31.93 18.71 31.91 19.00 31.85C19.29 31.79 19.59 31.71 19.87 31.60C20.15 31.48 20.42 31.34 20.67 31.18C20.92 31.02 21.17 30.83 21.38 30.63C21.60 30.42 21.80 30.19 21.98 29.94C22.15 29.70 22.31 29.44 22.43 29.16C22.56 28.89 22.66 28.60 22.73 28.31C22.80 28.02 22.85 27.72 22.86 27.42C22.88 27.12 22.86 26.81 22.82 26.51C22.78 26.22 22.62 25.89 22.62 25.63C22.61 25.38 22.74 25.24 22.78 24.98C22.82 24.72 22.83 24.38 22.88 24.08C22.92 23.78 22.99 23.48 23.06 23.19C23.14 22.90 23.23 22.61 23.34 22.33C23.44 22.05 23.56 21.77 23.70 21.50C23.83 21.23 23.98 20.97 24.14 20.71C24.30 20.46 24.47 20.21 24.66 19.97C24.85 19.73 25.04 19.50 25.25 19.29C25.46 19.07 25.68 18.86 25.91 18.67C26.14 18.47 26.38 18.29 26.63 18.12C26.87 17.94 27.13 17.78 27.40 17.64C27.66 17.49 27.93 17.36 28.21 17.24C28.49 17.12 28.77 17.02 29.06 16.93C29.35 16.84 29.64 16.77 29.93 16.71C30.23 16.65 30.53 16.60 30.83 16.57C31.13 16.54 31.43 16.53 31.73 16.53C32.03 16.53 32.34 16.54 32.64 16.57C32.94 16.60 33.24 16.65 33.53 16.71C33.83 16.77 34.12 16.85 34.41 16.94C34.69 17.03 34.98 17.13 35.25 17.25C35.53 17.37 35.80 17.51 36.07 17.65C36.33 17.80 36.59 17.96 36.83 18.13C37.08 18.30 37.32 18.49 37.55 18.68C37.78 18.88 38.00 19.09 38.21 19.31C38.41 19.52 38.61 19.75 38.80 19.99C38.98 20.23 39.15 20.48 39.31 20.73C39.47 20.99 39.62 21.25 39.75 21.52C39.89 21.79 40.01 22.07 40.11 22.36C40.22 22.64 40.31 22.93 40.38 23.22C40.46 23.51 40.52 23.81 40.57 24.10C40.61 24.40 40.65 24.70 40.66 25.00C40.68 25.30 40.68 25.61 40.66 25.91C40.65 26.21 40.62 26.51 40.58 26.81C40.53 27.11 40.47 27.40 40.40 27.69C40.32 27.99 40.23 28.28 40.13 28.56C40.03 28.84 39.91 29.12 39.78 29.39C39.64 29.66 39.50 29.93 39.34 30.18C39.18 30.44 39.01 30.69 38.83 30.93C38.64 31.17 38.45 31.40 38.24 31.62C38.03 31.84 37.82 32.05 37.59 32.25C37.36 32.44 37.12 32.63 36.88 32.80C36.63 32.98 36.37 33.14 36.11 33.29C35.85 33.43 35.58 33.57 35.30 33.69C35.02 33.81 34.74 33.92 34.45 34.01C34.17 34.10 33.87 34.18 33.58 34.24C33.29 34.30 32.99 34.35 32.69 34.38C32.39 34.42 32.09 34.43 31.78 34.44C31.48 34.44 31.14 34.39 30.88 34.40C30.62 34.40 30.46 34.50 30.21 34.45C29.96 34.41 29.66 34.21 29.37 34.12C29.08 34.04 28.78 33.98 28.48 33.96C28.18 33.93 27.87 33.93 27.58 33.96C27.28 33.99 26.98 34.05 26.69 34.14C26.40 34.23 26.12 34.34 25.85 34.48C25.59 34.62 25.33 34.79 25.09 34.97C24.86 35.16 24.64 35.37 24.44 35.60C24.25 35.83 24.07 36.08 23.92 36.34C23.77 36.60 23.65 36.88 23.55 37.16C23.45 37.44 23.38 37.74 23.34 38.04C23.30 38.34 23.28 38.64 23.30 38.94C23.31 39.24 23.36 39.54 23.43 39.84C23.50 40.13 23.71 40.43 23.72 40.69C23.74 40.95 23.57 41.11 23.53 41.38C23.49 41.65 23.52 41.98 23.49 42.28C23.46 42.58 23.42 42.88 23.37 43.18C23.32 43.48 23.25 43.77 23.17 44.06C23.09 44.35 23.00 44.64 22.90 44.92C22.79 45.21 22.68 45.49 22.55 45.76C22.42 46.03 22.28 46.30 22.12 46.56C21.97 46.82 21.81 47.07 21.63 47.32C21.46 47.56 21.27 47.80 21.08 48.03C20.88 48.26 20.67 48.48 20.46 48.69C20.24 48.90 20.02 49.11 19.78 49.30C19.55 49.49 19.31 49.67 19.06 49.84C18.81 50.01 18.55 50.17 18.29 50.31C18.03 50.46 17.76 50.60 17.48 50.72C17.21 50.84 16.93 50.96 16.64 51.05C16.36 51.15 16.07 51.24 15.77 51.31C15.48 51.39 15.19 51.45 14.89 51.49C14.59 51.54 14.29 51.57 13.99 51.59C13.69 51.61 13.39 51.62 13.08 51.61ZM59.99 30.07C59.70 30.04 59.40 30.01 59.10 29.96C58.81 29.91 58.51 29.84 58.22 29.77C57.93 29.69 57.65 29.60 57.37 29.50C57.08 29.40 56.80 29.29 56.53 29.16C56.26 29.04 55.99 28.90 55.73 28.75C55.47 28.60 55.22 28.44 54.97 28.27C54.73 28.10 54.49 27.92 54.26 27.73C54.03 27.54 53.80 27.33 53.59 27.12C53.38 26.91 53.17 26.69 52.98 26.46C52.79 26.23 52.60 26.00 52.43 25.75C52.26 25.51 52.09 25.25 51.94 25.00C51.79 24.74 51.65 24.47 51.52 24.20C51.39 23.93 51.28 23.65 51.17 23.37C51.07 23.09 50.98 22.80 50.90 22.52C50.82 22.23 50.75 21.93 50.70 21.64C50.65 21.34 50.61 21.05 50.58 20.75C50.55 20.45 50.54 20.15 50.53 19.85C50.53 19.55 50.54 19.25 50.57 18.95C50.59 18.65 50.63 18.36 50.68 18.06C50.73 17.76 50.80 17.47 50.87 17.18C50.95 16.89 51.04 16.60 51.14 16.32C51.24 16.04 51.35 15.76 51.48 15.49C51.60 15.22 51.74 14.95 51.89 14.69C52.04 14.43 52.20 14.18 52.37 13.93C52.54 13.68 52.72 13.44 52.91 13.21C53.10 12.98 53.31 12.76 53.52 12.55C53.73 12.33 53.95 12.13 54.18 11.94C54.40 11.74 54.64 11.56 54.89 11.39C55.13 11.21 55.38 11.05 55.64 10.90C55.90 10.75 56.17 10.61 56.44 10.48C56.71 10.35 56.99 10.24 57.27 10.13C57.55 10.03 57.83 9.94 58.12 9.86C58.41 9.78 58.71 9.71 59.00 9.66C59.29 9.60 59.59 9.56 59.89 9.54C60.19 9.51 60.49 9.49 60.79 9.49C61.09 9.49 61.39 9.50 61.69 9.53C61.99 9.55 62.28 9.59 62.58 9.64C62.87 9.69 63.17 9.75 63.46 9.83C63.75 9.91 64.03 9.99 64.32 10.10C64.60 10.20 64.88 10.31 65.15 10.44C65.42 10.56 65.69 10.70 65.95 10.85C66.21 11.00 66.46 11.16 66.71 11.33C66.96 11.50 67.20 11.68 67.43 11.87C67.66 12.06 67.88 12.26 68.09 12.47C68.30 12.68 68.51 12.91 68.70 13.13C68.90 13.36 69.08 13.60 69.25 13.84C69.43 14.09 69.59 14.34 69.74 14.60C69.89 14.86 70.03 15.12 70.16 15.40C70.29 15.67 70.40 15.94 70.51 16.22C70.61 16.51 70.70 16.79 70.78 17.08C70.86 17.37 70.93 17.66 70.98 17.96C71.03 18.25 71.08 18.55 71.10 18.85C71.13 19.15 71.15 19.45 71.15 19.75C71.15 20.05 71.14 20.35 71.11 20.64C71.09 20.94 71.05 21.24 71.00 21.54C70.95 21.83 70.89 22.13 70.81 22.42C70.73 22.70 70.64 22.99 70.54 23.27C70.44 23.56 70.33 23.83 70.20 24.11C70.08 24.38 69.94 24.65 69.79 24.91C69.64 25.17 69.48 25.42 69.31 25.67C69.14 25.91 68.96 26.15 68.77 26.38C68.58 26.61 68.38 26.84 68.17 27.05C67.95 27.26 67.73 27.47 67.51 27.66C67.28 27.85 67.04 28.04 66.80 28.21C66.55 28.38 66.30 28.55 66.04 28.70C65.78 28.85 65.51 28.99 65.24 29.12C64.97 29.24 64.70 29.36 64.41 29.46C64.13 29.57 63.85 29.66 63.56 29.74C63.27 29.82 62.98 29.89 62.68 29.94C62.39 29.99 62.09 30.03 61.79 30.06C61.49 30.09 61.19 30.10 60.89 30.10C60.59 30.11 60.29 30.09 59.99 30.07Z';
const symbol=()=>'<svg class="sym" viewBox="0 0 100 100" aria-hidden="true"><path d="'+PLOP_SMALL_D+'"/></svg>';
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
