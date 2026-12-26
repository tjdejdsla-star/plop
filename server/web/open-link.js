// Incoming links wait for their own data. An empty job history is a valid
// state. A later click or link owns navigation even if older data arrives.
let hashRequest=0;
function openHash(first){
  if(first&&hashRequest)return;
  const hash=first&&OH0?OH0:String(location.hash||''), m=hash.match(/^#open=([^&]+)/);
  if(!m)return;
  const consume=()=>{if(location.hash===hash)history.replaceState(null,'',location.pathname+location.search)};
  if(first&&S.navRevision){consume();return}
  let key;
  try{key=decodeURIComponent(m[1])}catch(_){return}
  const serial=++hashRequest, revision=S.navRevision;
  let n=0, tries=0, busy=false;
  /* 목록에는 프로젝트마다 요즘 스레드 몇 개뿐이다. 거기 없으면 그 스레드 하나를 받아 둔다. 컴퓨터가 바빠 못 받으면 2초 뒤에 세 번까지 */
  const fetchOne=async(kind,id)=>{
    tries++;busy=true;
    try{ const r=await jget(kind==='thread'?'/threads/'+id:'/threads?job='+id);for(const t of kind==='thread'?[r]:r?.threads||[])if(+t?.id)TC[t.id]=t;tries=3 }catch(_){}
    busy=false;
  };
  const tryIt=()=>{
    if(serial!==hashRequest||(location.hash&&location.hash!==hash))return;
    if(revision!==S.navRevision){consume();return}
    const [kind,id]=key.split(':');
    const ready=S.on && (kind==='msg'?(D.msgs||[]).some(x=>x.id===id):
      kind==='ask'?(D.asks||[]).some(x=>String(x.id)===id)||pendingRows().some(x=>x.need?.ref===key):
      kind==='thread'?!!findT(+id)[1]:
      kind==='job'||kind==='done'?(D.done||[]).some(x=>String(x.id)===id)||!!threadOfJob(id):true);
    if(!ready&&S.on&&n%8===2&&!busy&&tries<3&&/^(thread|job|done)$/.test(kind)&&/^\d+$/.test(id))fetchOne(kind,id);
    const wide=ready&&deskOpen(kind,id);   // 넓은 화면이 열었으면 true, 목록이 아직이면 null, 좁은 화면의 일이면 false
    if((!ready||wide===null)&&++n<60){ setTimeout(tryIt,250);return }
    consume();
    if(S.on&&!wide)openKey(key);
  };
  tryIt();
}
addEventListener('hashchange',()=>openHash(false));
setTimeout(()=>openHash(true),600);
