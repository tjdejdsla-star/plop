// Keep the document, focus, and unsent files alive even when a proxy closes EventSource.
let streamSource=null, streamTimer=0, streamTimeout=0, streamFailures=0;
let streamStarted=false, streamOpened=false, streamHasState=false;
// A completed read supersedes earlier reads, even those still decoding.
// A failed read must not discard another valid response.
let startedSnapshot=0, appliedSnapshot=0;
function validSnapshot(state){
  return !!state && !state.error && Array.isArray(state.jobs);
}
async function refetch(){
  if(!live) return;
  const request=++startedSnapshot;
  try{
    const response=await fetch(API+'/state',{cache:'no-store'});
    if(!response.ok || request<=appliedSnapshot) return;
    const state=await response.json();
    if(request<=appliedSnapshot || !validSnapshot(state)) return;
    appliedSnapshot=request;
    applyState(state);
  }catch(_){}
}
let streamUntil=0, notifyOnReturn=false;
function copied(value){
  return window.structuredClone ? structuredClone(value) : JSON.parse(JSON.stringify(value));
}
function composerOffline(){
  return live && !online && (streamFailures>0 || navigator.onLine===false || document.documentElement.classList.contains('wd-off'));
}
function refreshAfterReconnect(){
  notifyOnReturn=document.hidden;
  if(notifyOnReturn) return;
  window.dispatchEvent(new Event('plop-work-changed'));
  window.dispatchEvent(new Event('plop-reconnected'));
}
function listen(){
  if(streamStarted) return;
  streamStarted=true;
  connectStream();
  window.addEventListener('offline',()=>{
    clearTimeout(streamTimer);
    clearTimeout(streamTimeout);
    const old=streamSource;
    streamSource=null;
    old?.close();
    setOnline(false);
  });
  window.addEventListener('online',resumeStream);
  window.addEventListener('pageshow',e=>{ if(e.persisted) connectStream(); });
  document.addEventListener('visibilitychange',()=>{
    if(!document.hidden){
      resumeStream();
      if(online&&notifyOnReturn) refreshAfterReconnect();
    }
  });
  setTimeout(()=>{ if(!streamHasState&&navigator.onLine!==false) refetch(); },2500);
}
function resumeStream(){
  if(!streamStarted || navigator.onLine===false) return;
  if(!streamSource || streamSource.readyState===2 || Date.now()>=streamUntil) connectStream();
}
function connectStream(){
  clearTimeout(streamTimer);
  clearTimeout(streamTimeout);
  if(streamSource){ const old=streamSource; streamSource=null; old.close(); setOnline(false); }
  if(navigator.onLine===false){setOnline(false);return}
  const es=new EventSource(API+'/events?pulse=1&part=1');
  streamSource=es;
  let confirmedAt=0, workSignature, idleLimit=0;
  let kept=null;   // The last whole snapshot. The screen may change what it is given, so it only ever gets a copy
  const invalidate=()=>window.dispatchEvent(new Event('plop-work-changed'));
  function disconnected(){
    if(streamSource!==es) return;
    streamSource=null;
    clearTimeout(streamTimeout);
    es.close();
    if(confirmedAt && Date.now()-confirmedAt>15000) streamFailures=0;
    const delay=Math.min(30000,1000*2**Math.min(streamFailures++,5));
    setOnline(false);
    if(!document.hidden && navigator.onLine!==false) streamTimer=setTimeout(connectStream,delay);
  }
  // One deadline per stream. Frequent token events only move the deadline.
  function checkDeadline(){
    if(streamSource!==es) return;
    const remaining=streamUntil-Date.now();
    if(remaining<=0) disconnected();
    else streamTimeout=setTimeout(checkDeadline,remaining);
  }
  streamUntil=Date.now()+15000;
  streamTimeout=setTimeout(checkDeadline,15000);
  function heard(){
    if(idleLimit && confirmedAt) streamUntil=Date.now()+idleLimit;
  }
  function receive(kind,fn){
    es.addEventListener(kind,e=>{
      if(streamSource!==es) return;
      let data;
      try{ data=JSON.parse(e.data); }catch(_){ return; }
      if(data && fn(data)!==false) heard();
    });
  }
  es.onerror=disconnected;
  receive('state',state=>{
    if(!validSnapshot(state)) return false;
    kept=state;
    return take(copied(state));
  });
  // Later changes arrive as only the fields that differ from the previous snapshot.
  receive('part',part=>{
    if(!kept || !part.set) return false;
    kept={...kept,...part.set};
    (part.gone||[]).forEach(name=>delete kept[name]);
    return take(copied(kept));
  });
  function take(state){
    const first=!confirmedAt;
    const reconnect=first && (streamOpened || streamFailures>0 || document.documentElement.classList.contains('wd-off'));
    if(first){
      confirmedAt=Date.now();
      streamOpened=true;
      // Older servers only send comments. Start the idle deadline once negotiated.
      clearTimeout(streamTimeout);
      streamUntil=Infinity;
      setOnline(true);
    }
    appliedSnapshot=++startedSnapshot;
    streamHasState=true;
    if(!document.hidden){
      // Refresh the workbench on a phase change even when the jobs array
      // is unchanged. Streaming progress text must not cause another fetch.
      const next=JSON.stringify([
        ...[state.jobs,state.done].map(list=>Array.isArray(list)?
          list.map(x=>[x.id,x.status,x.fresh,x.updated,x.model,x.title]):[]),
        // A card in my turn can change while its thread stays: another question, or an answer that is still being held.
        ...[state.inbox?.running,state.inbox?.pending].map(list=>Array.isArray(list)?
          list.map(x=>[x.id,x.need?.ref,x.need?.text,x.need?.hold?.until].join()).sort():null),
        (state.asks||[]).map(x=>[x.id,x.card?.hold?.until]),
        state.paused_jobs   // Held or let go while still in line: its status stays the same
      ]);
      if(workSignature!=null && workSignature!==next) invalidate();
      workSignature=next;
    }
    applyState(state);
    if(reconnect) refreshAfterReconnect();
  }
  receive('pulse',seconds=>{
    if(!confirmedAt||idleLimit||!Number.isFinite(seconds)||seconds<5||seconds>60) return;
    idleLimit=seconds*2000+5000;
    streamTimeout=setTimeout(checkDeadline,idleLimit);
  });
  receive('talk',talkEvent);
  receive('route',routeEvent);
  receive('doing',data=>{ if(data&&data.say) doingEvent(data) });
  receive('msg',data=>{ if(data.id!=null) msgApply(null,null,data); });
  es.addEventListener('controls',()=>{ if(streamSource===es){ heard();if(macOn && shOpen) macLoadCtl() } });
  es.addEventListener('workbench',()=>{ if(streamSource===es){ heard();invalidate() } });
}
