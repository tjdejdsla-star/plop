function syncTheme(){
 if(!node)return;
 const mode=root.dataset.pc==='k'?'dark':'light';
 if(node.dataset.theme!==mode){node.dataset.theme=mode;host?.toggleAttribute('data-studio-dark',mode==='dark');wakeGlass();sea.sync();if(X.tool==='memo')renderTool()}
 const settings=S.settingsOpen||root.classList.contains('wd-settings');
 if(!X.on&&node.className)return;   // 좁은 화면 위에 AI 창만 떠 있다
 host.toggleAttribute('data-studio-settings',!!settings&&X.on);
 node.inert=!X.on||!!settings;
 q('.frame',SR).inert=X.on&&!X.aux&&!settings
}
function mountStudio(){
 const style=doc.createElement('style');
 style.textContent=`
 :host([data-studio]) .frame.web{position:absolute;inset:0;visibility:hidden;overflow:hidden}
 /* 자리를 내준 동안(data-aux)은 누를 수 있는 것을 원래 규칙에 맡긴다. 모두 켜면 안 보이는 알림이 답장 칸 가운데를 덮는다 */
 :host([data-studio]:not([data-aux])) .frame.web,:host([data-studio]:not([data-aux])) .frame.web *{pointer-events:none!important}
 :host([data-studio][data-aux]) .frame.web{inset:auto!important;left:var(--ax)!important;top:var(--ay)!important;width:var(--aw)!important;height:var(--ah)!important;border-radius:14px;z-index:0;visibility:visible;background:var(--bg);box-shadow:0 0 0 .5px #8884,0 0 0 100vmax var(--back-desk,#f7f7f7)}
 :host([data-studio][data-aux=page]) .frame.web{border-radius:0 0 14px 14px}
 :host([data-studio-dark]){--back-desk:#101010}
 :host([data-studio][data-aux]) .dr,:host([data-studio][data-aux]) .drshow{display:none!important}
 :host([data-studio][data-aux]) .frame.web>.app{height:100%!important}
 :host([data-studio][data-aux]) #mn{width:100%;flex:1;min-width:0}
 :host([data-studio-settings]) .frame.web{z-index:7!important;inset:0!important;width:auto!important;height:auto!important;visibility:hidden!important;box-shadow:none!important;background:none!important}
 :host([data-studio-settings]) .settings-layer{inset:0!important}
 :host([data-studio-settings]) .frame.web .settings-layer:not([hidden]),:host([data-studio-settings]) .frame.web .settings-layer:not([hidden]) *{visibility:visible;pointer-events:auto!important}
 :host([data-studio-settings]) .frame.web .settings-layer:not([hidden]) [hidden]{display:none!important}
 /* 설정에서 누른 것의 알림(찾았어요, 저장하지 못했어요 …). 덮인 화면과 함께 가려지지 않게 설정 위에 띄운다 */
 :host([data-studio-settings]) .frame.web .toast.on,:host([data-studio-settings]) .frame.web .toast.on *{visibility:visible;pointer-events:auto!important}
 :host([data-studio-settings]) .frame.web .toast{z-index:200}
 :host([data-aux=page]) .dw.one .dm{width:100%;max-width:760px;margin-inline:auto}:host([data-aux=page]) .dw:not(.one),:host([data-aux=page]) .bd:has(.dw:not(.one))~.ft{width:100%;max-width:1180px;margin-inline:auto;box-sizing:border-box}
 :host([data-aux=page]) .bd:has(.dw.one)~.ft .comp{max-width:792px;margin-inline:auto!important}:host([data-aux=page]) .bd:has(.dw.one)~.ft{padding-inline:16px!important}
 :host([data-aux=page]) #mn:has(>.pane.edge>.pg-none)>.pane.edge{display:none!important}:host([data-aux=page]) #mn:has(>.pane.edge>.pg-none)>.pane.back{width:100%!important;background:var(--paper)!important}:host([data-aux=page]) .ib-head{display:none}:host([data-aux=page]) .t-dark #mn:has(>.pane.edge>.pg-none)>.pane.back{background:#161616!important}
 :host([data-aux=page]) #mn:has(>.pane.edge>.pg-none) .rz{display:none}
 :host([data-studio][data-aux]) .settings-layer{position:fixed!important;inset:0!important}
 :host([data-studio]) .settings-rail{--top:#1a1a1a;--side:#5f5f5f;--ink3:#707070}:host([data-studio]) .t-dark .settings-rail{--top:#ececec;--side:#a0a0a0;--ink3:#8a8a8a}
 :host([data-studio]) .settings-rail h2,:host([data-studio]) .settings-rail :is(.s3li.on,.s3li:hover){color:var(--top)}:host([data-studio]) .settings-rail .s3li:not(.on,:hover){color:var(--side)}:host([data-studio]) .settings-rail .s3li.on{font-weight:600}
 :host([data-studio][data-aux]) #mn{--top:#1a1a1a;--ink:#3c3c3c;--ink2:#5f5f5f;--ink3:#707070;color:var(--ink)}:host([data-studio][data-aux]) .t-dark #mn{--top:#ececec;--ink:#c4c4c4;--ink2:#a0a0a0;--ink3:#8a8a8a}
 :host([data-studio][data-aux]) #mn :is(h1,h2,h3,.ib-toggle[aria-expanded=true] b,.ib-pick[aria-current=true] b){color:var(--top)}:host([data-studio][data-aux]) #mn :is(.primary,.btn.k,.snd){background:var(--top)}
 :host([data-aux-one]) #mn>.pane.back{display:none!important}:host([data-aux-one]) #mn>.pane.edge{left:0!important;width:100%!important}
 :host([data-aux=side]) :is(.desk-zoom-btn,.crumb2){display:none!important}:host([data-aux=side]) .ph .mid{visibility:hidden}:host([data-aux=side]) .ph{border-color:transparent!important}:host([data-aux=side]) .dw .dm{width:100%;max-width:640px;margin-inline:auto}:host([data-aux=side]) #mn .ft .comp{max-width:688px;margin-inline:auto!important}:host([data-aux=side]) #mn .ft{padding-inline:16px!important}
 :host([data-aux=page][data-aux-one]) .pane.edge .ph{display:none!important}
 :host([data-aux]) .ib-head{padding-inline:24px!important}
 #studio[hidden]{display:none!important}
 #studio{display:block;position:absolute;inset:0;overflow:hidden;pointer-events:auto;z-index:1}
 #studio.lone{position:fixed;background:none;z-index:2147483600}
 :host([data-aux]:not([data-studio-settings])) #studio{background:none;pointer-events:none}
 `;
 node=doc.createElement('div');node.id='studio';node.hidden=true;
 (SR||doc.body).append(style,node);ui=node.attachShadow({mode:'open'});buildFrame();setupEvents();turnCard.listen(ui);resultCard.listen(ui);byHand.listen(ui);
 turnCard.join({
  on:()=>X.on,threads:()=>ids().filter(t=>t.phase==='me'),thread:item,
  redraw(){X.thread||X.project?renderConversation(false,true):renderDecision();renderTool();sidebar();if(pickSet()&&seesPanel())renderInspector();if(X.aux)render(false)},
  /* 같은 시안 그림이 옆에 열려 있는지. room 은 프로젝트 대화에 놓인 물음 */
  showsPick:(x,room=false)=>seesPanel()&&(guiding()?room&&X.beside===x.id:pickSet()?.ref===x.card.ref),
  tell:message,after(){if(X.project&&!X.thread&&belowEnd()<240)q('#log').scrollTop=q('#log').scrollHeight;ibLoad(true);cardsLoad(true);refresh()},
  readThreads:()=>refresh(true),
  open:x=>visit(x.project||'',x.id),
  look:(x,job,all)=>all?auxiliary('made',()=>openJobResult(job),{title:x.title,one:true}):look({id:x.id,job}),
  compose(x){
   if(inRoom()&&X.beside===x.id&&guiding())return q('#beside-entry').focus();
   if(X.project&&!X.thread&&x.id)return answerTo(x.id);visit(x.project||'',x.id);q('#entry').focus()},
  log(){renderConversation(false,true);if(X.aux){thRender(false,true);if(DN.id!=null)doneFill(DN.id)}},
  reload(){ibLoad(true);cardsLoad(true);refresh(true);if(X.aux)doneAgain()},
  own(job,line,url){
   // 닫힌 검토 창은 아직 자료를 받지 않았다. 빈 목록을 '없는 문서'로 판단하지 않는다.
   if(url&&X.job===+job&&X.panel&&indexOfOutput(url)<0)return false;
   look({id:X.thread||line,job,url});return true
  },
  job:it=>X.aux?turnCard.narrow.job(it):look({id:X.thread||X.beside,job:it.job}),   // 자세한 화면에서는 그 일의 창이 열린다(그만두기가 거기 있다)
  changes(id){chooseJob(id,false,X.thread||X.beside,false);showPanel('changes')},
  pr(id){chooseJob(id,false,X.thread||X.beside,false);careLoad(id,true);X.file='';showPanel('changes')},
  menu(el,rows){
   const r=el.getBoundingClientRect();
   popAt(Math.max(r.right-210,turnCard.edge(el)),r.bottom+4,m=>{
    m.dataset.gi='1';
    for(const [label,go,on] of rows){
     const b=doc.createElement(go?'button':'div');b.textContent=label;m.append(b);
     if(!go){b.className='cap';continue}
     b.type='button';b.setAttribute('role',on?'menuitemcheckbox':'menuitem');if(on){b.setAttribute('aria-checked','true');b.insertAdjacentHTML('beforeend',ic('check'))}b.onclick=()=>{popClose();go()}
    }
   })
  }
 });
 new MutationObserver(syncTheme).observe(root,{attributes:true,attributeFilter:['class','data-pc']});
 new ResizeObserver(()=>{if(X.on){layout();fitInput()}}).observe(node);
 new ResizeObserver(()=>fitDevices()).observe(q('#output'));
 const followNote=new ResizeObserver(()=>{if(X.on)noteSpot()});
 for(const el of qa('#composer,#layer,#toast'))followNote.observe(el);
 glass()
}
function eligible(){return live&&S.on&&mq.matches&&!wdApp()&&host&&SR}
function schedule(ms=320){
 if(!eligible()||doc.hidden)return;
 if(paintTimer)return;
 paintTimer=setTimeout(()=>{paintTimer=0;refresh()},ms)
}
/* 지난번 목록을 이 기기에 두었다가, 다음에 열 때 Mac 의 답을 기다리지 않고 먼저 그린다 */
const usable=d=>d?.version===1&&Array.isArray(d.items)&&Array.isArray(d.projects)&&!!d.assignmentLimit;
let keptAt=0;
function keep(data){
 if(Date.now()-keptAt<20000)return;
 keptAt=Date.now();const text=JSON.stringify(data);
 if(text.length<600000)write('index',{at:keptAt,data})
}
function begin(){
 if(!node)mountStudio();
 if(node.classList.contains('lone'))dismiss(false);
 X.on=true;root.removeAttribute('data-studio-wait');root.setAttribute('data-studio','');host.dataset.studio='';node.hidden=false;syncTheme();layout();
 const prev=read('route',{}),t=prev?.id&&item(prev.id);
 const first=projectExists(prev?.p)?prev.p:(prev?.p===''?'':names()[0]||'');
 X.tabs=asList(read('tabs',[])).filter(item);
 X.last={p:t?.project||first,id:t?.id||0};
 const back=X.back;X.back=null;   // 창을 줄였다 넓히면 보던 자리로
 if(back?.id&&item(back.id))visit(item(back.id).project,back.id);else if(back?.p&&projectExists(back.p))visit(back.p);else visit('');
 const at=sessionStorage.getItem('plopSettingsAt');sessionStorage.removeItem('plopSettingsAt');   // 언어를 바꾸면 화면을 새로 연다. 보던 설정으로 돌아간다
 if(at)preferences(at);
 else if(matchMedia('(pointer:fine)').matches)q('#entry').focus({preventScroll:true})   // 열자마자 쓴다
}
function beginKept(){
 const kept=X.index?null:read('index',null);
 if(!kept||!usable(kept.data)||Date.now()-kept.at>7*864e5)return;
 // 방금 연 스레드가 어제 목록에 없으면 최신 목록으로 한 번만 연다.
 if(X.back?.id&&!kept.data.items.some(t=>+t.id===+X.back.id))return;
 X.index=kept.data;X.waiting=true;begin()
}
async function refresh(force=false){
 if(!eligible())return;
 if(X.syncing){X.again=true;await X.syncing;return X.syncing||undefined}
 async function load(){
  const ctrl=new AbortController(),tid=setTimeout(()=>ctrl.abort(),30000);
  try{
   const data=await jget('/desktop',ctrl.signal);
   if(!usable(data))throw Error('desktop');
   if(!eligible())return;
   const prior=X.index,back=X.offline||X.waiting;X.offline=X.waiting=false;X.index=data;keep(data);
   if(!X.on){begin();return}
   const changed=force||JSON.stringify(data)!==JSON.stringify(prior);
   if(X.thread&&!item(X.thread)||X.project&&!projectExists(X.project)||X.thread&&item(X.thread)?.project!==X.project){
    if(X.tool){if(!X.pending.size&&!X.popup){X.thread=0;X.job=0;showTool(X.tool,null,'pop',X.of)}return}
    if(!X.pending.size&&!X.popup){visit(item(X.thread)?.project||(projectExists(X.project)?X.project:names()[0]||''),item(X.thread)?.id||0);if(!undoing)message('목록이 바뀌었어요')}   // 방금 내가 지웠으면 되돌리기를 덮지 않는다
    return
   }
   sidebar();renderTool();wakeTool();renderControls();
   const latest=item(X.thread)?.job;
   const was=prior?.items.find(t=>t.id===X.thread);
   if(X.thread&&latest&&latest!==X.job&&!X.pin&&(latest!==was?.job||was.phase==='run'&&item(X.thread).phase!=='run'))chooseJob(latest);
   if((changed||back||!X.loading)&&!X.aux)await readConversation();
   if(seesPanel()&&X.job&&(changed||back)&&!X.aux&&X.tab!=='terminal'&&X.tab!=='files')await loadPanel(true)
  }catch(e){
   root.removeAttribute('data-studio-wait');
   if(X.on){X.offline=true;X.waiting=false;sidebar()}
   if(/^40[13]$/.test(e.message))write('index',null);
   if(e.name!=='AbortError'&&!/^\d+$|desktop|fetch|load failed/i.test(e.message))console.warn('plop desktop',e)
  }finally{clearTimeout(tid)}
 }
 X.syncing=load();
 try{await X.syncing}finally{
  X.syncing=false;greet();if(X.again){X.again=false;refresh(true)}
 }
}
function activate(){
 clearInterval(liveFeedTimer);
 if(!eligible()){
  root.removeAttribute('data-studio-wait');
  if(X.on){
   rememberPosition();X.back={p:X.project,id:X.thread};X.on=false;dismiss(false);node.hidden=true;cancelTerm();contentRequest?.abort();inspectorRequest?.abort();
   leaveAux();delete host.dataset.studio;root.removeAttribute('data-studio');syncTheme();
   if(narOn()&&S.on){if(X.thread&&findT(X.thread)?.[1])openThread(X.thread,true);else if(X.project)go('proj:'+X.project)}
  }
  return
 }
 // 좁은 화면을 거쳐 돌아오면 이미 받은 목록과 작성칸부터 복원한다.
 if(!X.on){if(usable(X.index))begin();else beginKept()}
 root.toggleAttribute('data-studio-wait',!X.on&&!X.index);   // 처음 여는 기기에서 좁은 화면용 그림이 잠깐 비치지 않게
 refresh();
 liveFeedTimer=setInterval(()=>{
  if(doc.hidden)return;
  if(!X.on||X.offline||X.aux==='page')return schedule(500);
  isHome()?renderHome():noteAnswers();greet();   // 말은 목록과 따로 온다. 지난 대화가 새 답을 기다리지 않게
  if(X.tool==='auto')autoLoad();
  const writing=!X.project&&!X.thread&&asList(D.talk).some(t=>t.done===false&&!t.failed)||roomEvents().some(t=>t.wait)||timeline().some(t=>t.kind==='talk'&&t.done===false);
  if(!X.syncing&&(writing||Date.now()-(X.lastPoll||0)>14000)){X.lastPoll=Date.now();refresh()}
  renderTool();wakeTool()
 },2400)
}
const _openJob=window.plopWide?.openJob;
if(window.plopWide)window.plopWide.openJob=id=>{
 if(X.on){
  const t=ids().find(x=>+x.job===+id||x.need?.ref==='job:'+id);
  if(t){visit(t.project||'',t.id);return true}
 }
 return _openJob?_openJob(id):false
};
window.addEventListener('plop-connection',()=>{if(X.on&&composerOffline()){X.offline=true;sidebar()}});   // 끊긴 것은 다음 물음을 기다리지 않고 바로 안다
window.addEventListener('plop-reconnected',()=>schedule(1));
window.addEventListener('plop-work-changed',()=>schedule());
window.addEventListener('plop-paused-jobs',()=>{if(X.on&&isHome())renderHome()});
window.addEventListener('plop-project-renamed',e=>{projectRenamed(e.detail);schedule(1)});
window.addEventListener('focus',()=>schedule(200));
doc.addEventListener('visibilitychange',()=>{if(!doc.hidden){schedule(1);wakeGlass();sea.sync()}});
mq.addEventListener('change',e=>{
 // 좁은 창에서 처음 열었거나 다른 대화를 골랐을 때도 지금 보는 스레드로 이어 간다.
 // 넓은 틀의 자동 선택이나 설정 뒤에 가려진 대화는 가져오지 않는다.
 if(e.matches&&eligible()&&!X.on&&!S.settingsOpen&&(S.stack.length||S.narBase)){
  const id=drawerSelectedThread();
  if(id)X.back={id};
 }
 queueMicrotask(activate)
});
activate()
})();
