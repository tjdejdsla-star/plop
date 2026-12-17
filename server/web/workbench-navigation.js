// A list and its detail share one history step. Choosing a different row
// replaces the detail. Never put titles, drafts, or the search term in the URL.
const wbRoute=(()=>{
  const path=id=>id?'#workbench/thread/'+id:'#workbench';
  function read(){
    const match=location.hash.match(/^#workbench(?:\/thread\/([1-9]\d*))?$/);
    if(!match)return null;
    const id=Number(match[1]||0);
    return Number.isSafeInteger(id)?id:null;
  }
  let pending=null, closing=null, restoring=false;
  const enabled=()=>S.on&&!wdApp();
  function write(id,step=false,owned=false){
    try{
      history[step?'pushState':'replaceState']({plopDesk:1,fromList:step||owned},'',path(id));
    }catch(_){/* In-app Back still works if the host disallows history. */}
  }
  function open(id){
    if(!enabled()||S.page!=='workbench')return;
    pending=null;
    const previous=read();
    if(previous===id)return;
    if(!previous){
      write(0);
      write(id,true);
    }else write(id,false,history.state?.fromList);
  }
  function close(){
    if(!enabled()||S.page!=='workbench'||S.stack.length!==1||!read()||history.state?.vw)return;
    if(history.state?.fromList){
      closing=S.navRevision;
      try{history.back();return}catch(_){closing=null}
    }
    write(0);
  }
  function ready(){
    if(!pending||!enabled())return;
    const {id,revision}=pending;
    pending=null;
    if(S.page!=='workbench'||read()!==id)return;
    if(S.navRevision!==revision){write(0);return}
    if(!wbItem(id)){
      write(0);
      wToast('이 대화를 찾지 못했어요');
      return;
    }
    wbAction('wbOpen',id);
  }
  function route(){
    const id=read();
    if(!enabled()||id===null||history.state?.vw)return;
    if(id===0&&closing!=null){
      const newer=closing!==S.navRevision;
      closing=null;
      if(newer){
        if(S.page==='workbench')open(S.stack.find(d=>d.t==='thread')?.id||0);
        else leave();
        return;
      }
    }
    if(S.page==='workbench'&&((!id&&!S.stack.length)||(id&&S.stack[0]?.t==='thread'&&S.stack[0].id===id)))return;
    // Viewer close and browser history can both raise a navigation event.
    if(pending?.id===id&&pending.revision===S.navRevision)return;
    pending=null;
    restoring=true;
    try{go('workbench')}finally{restoring=false}
    if(id){
      pending={id,revision:S.navRevision};
      if(wbItem(id))ready();
    }
  }
  function leave(){
    pending=null;
    if(read()===null||!enabled())return;
    try{history.replaceState(null,'',location.pathname+location.search)}catch(_){}
  }
  addEventListener('popstate',route);
  addEventListener('hashchange',route);
  function cancel(){
    if(pending){pending=null;write(0)}
  }
  function list(){
    if(restoring||!enabled())return;
    cancel();
    if(read()!==0)write(0);
  }
  return {open,close,ready,leave,route,cancel,list};
})();
