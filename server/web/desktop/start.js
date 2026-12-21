function syncTheme(){
 if(!node)return;
 const mode=root.dataset.pc==='k'?'dark':'light';
 if(node.dataset.theme!==mode){node.dataset.theme=mode;wakeGlass()}
 const settings=S.settingsOpen||root.classList.contains('wd-settings');
 host.toggleAttribute('data-studio-settings',!!settings&&X.on);
 node.inert=!X.on||X.aux||!!settings;
 q('.frame',SR).inert=X.on&&!X.aux&&!settings
}
function mountStudio(){
 const style=doc.createElement('style');
 style.textContent=`
 :host([data-studio]) .frame.web{position:absolute;inset:0;visibility:hidden;pointer-events:none;overflow:hidden}
 :host([data-studio]) .frame.web *{pointer-events:none!important}
 :host([data-studio][data-aux]) .frame.web{inset:46px 10px 10px;border-radius:15px;z-index:4;visibility:visible;background:var(--bg);box-shadow:0 0 0 100vmax var(--dr)}
 :host([data-studio][data-aux]) .frame.web,:host([data-studio][data-aux]) .frame.web *{pointer-events:revert!important}
 :host([data-studio][data-aux]) .dr,:host([data-studio][data-aux]) .drshow{display:none!important}
 :host([data-studio][data-aux]) #mn{width:100%;flex:1;min-width:0}
 #return-desktop{display:none}
 :host([data-aux]) #return-desktop{display:flex;align-items:center;gap:8px;position:absolute;top:7px;left:14px;z-index:5;height:32px;padding:0 10px;border:0;color:white;font:inherit;font-size:13px;border-radius:8px;background:#303030;cursor:pointer}
 :host([data-studio-settings]) .frame.web{z-index:7}
 :host([data-studio-settings]) .settings-layer{inset:0!important}
 :host([data-studio-settings]) .frame.web .settings-layer:not([hidden]),:host([data-studio-settings]) .frame.web .settings-layer:not([hidden]) *{visibility:visible;pointer-events:auto!important}
 :host([data-studio-settings]) .frame.web .settings-layer:not([hidden]) [hidden]{display:none!important}
 #studio[hidden]{display:none!important}
 #studio{display:block;position:absolute;inset:0;overflow:hidden;pointer-events:auto}
 `;
 bridge=doc.createElement('button');bridge.id='return-desktop';bridge.type='button';
 bridge.textContent='‹　작업실로 돌아가기';bridge.onclick=endAux;
 node=doc.createElement('div');node.id='studio';node.hidden=true;
 SR.append(style,bridge,node);ui=node.attachShadow({mode:'open'});buildFrame();setupEvents();
 new MutationObserver(syncTheme).observe(root,{attributes:true,attributeFilter:['class','data-pc']});
 new ResizeObserver(()=>{if(X.on){layout();fitInput()}}).observe(node);
 new ResizeObserver(()=>fitDevices()).observe(q('#output'));
 glass()
}
function eligible(){return live&&S.on&&mq.matches&&!wdApp()&&host&&SR}
function schedule(ms=320){
 if(!eligible()||doc.hidden)return;
 if(paintTimer)return;
 paintTimer=setTimeout(()=>{paintTimer=0;refresh()},ms)
}
async function refresh(force=false){
 if(!eligible())return;
 if(X.syncing){X.again=true;await X.syncing;return X.syncing||undefined}
 async function load(){
  const ctrl=new AbortController(),tid=setTimeout(()=>ctrl.abort(),13000);
  try{
   const data=await jget('/desktop',ctrl.signal);
   if(data?.version!==1||!Array.isArray(data.items)||!Array.isArray(data.projects)||!data.assignmentLimit)throw Error('desktop');
   if(!eligible())return;
   const prior=X.index;X.offline=false;X.index=data;
   if(!node)mountStudio();
   if(!X.on){
    X.on=true;root.setAttribute('data-studio','');host.dataset.studio='';node.hidden=false;syncTheme();layout();
    const prev=read('route',{}),t=prev?.id&&item(prev.id);
    const first=projectExists(prev?.p)?prev.p:(prev?.p===''?'':names()[0]||'');
    X.tabs=asList(read('tabs',[])).filter(item);
    visit(t?.project||first,t?.id||0);
    return
   }
   const changed=force||JSON.stringify(data)!==JSON.stringify(prior);
   if(X.thread&&!item(X.thread)||X.project&&!projectExists(X.project)||X.thread&&item(X.thread)?.project!==X.project){
    if(!X.pending.size&&!X.popup){visit(item(X.thread)?.project||(projectExists(X.project)?X.project:names()[0]||''),item(X.thread)?.id||0);message('대화 목록 갱신됨')}
    return
   }
   sidebar();renderLibrary();renderControls();
   const latest=item(X.thread)?.job;
   if(X.thread&&latest&&latest!==X.job&&!X.pin&&latest!==prior?.items.find(t=>t.id===X.thread)?.job)chooseJob(latest);
   if((changed||!X.loading)&&!X.aux)await readConversation();
   if(X.inspect&&!X.subtle&&X.job&&changed&&!X.aux&&X.tab!=='terminal'&&X.tab!=='files')await loadPanel(true)
  }catch(e){
   if(X.on){X.offline=true;sidebar()}
   if(e.name!=='AbortError'&&!/^\d+$|desktop|fetch|load failed/i.test(e.message))console.warn('plop desktop',e)
  }finally{clearTimeout(tid)}
 }
 X.syncing=load();
 try{await X.syncing}finally{
  X.syncing=false;if(X.again){X.again=false;refresh(true)}
 }
}
function activate(){
 clearInterval(liveFeedTimer);
 if(!eligible()){
  if(X.on){
   rememberPosition();X.on=false;dismiss(false);node.hidden=true;cancelTerm();contentRequest?.abort();inspectorRequest?.abort();
   X.aux=false;delete host.dataset.aux;delete host.dataset.studio;root.removeAttribute('data-studio');syncTheme();
   if(narOn()&&S.on){if(X.thread&&findT(X.thread)?.[1])openThread(X.thread,true);else if(X.project)go('proj:'+X.project)}
  }
  return
 }
 refresh();
 liveFeedTimer=setInterval(()=>{
  if(doc.hidden)return;
  if(!X.on||X.offline||X.aux)return schedule(500);
  const writing=!X.project&&!X.thread&&asList(D.talk).some(t=>t.done===false&&!t.failed)||roomEvents().some(t=>t.wait)||timeline().some(t=>t.kind==='talk'&&t.done===false);
  if(!X.syncing&&(writing||Date.now()-(X.lastPoll||0)>14000)){X.lastPoll=Date.now();refresh()}
  renderLibrary()
 },2400)
}
window.addEventListener('plop-reconnected',()=>schedule(1));
window.addEventListener('plop-work-changed',()=>schedule());
window.addEventListener('focus',()=>schedule(200));
doc.addEventListener('visibilitychange',()=>{if(!doc.hidden){schedule(1);wakeGlass()}});
mq.addEventListener('change',()=>queueMicrotask(activate));
activate()
})();
