// Incoming links wait for their own data. An empty job history is a valid
// state. A later click or link owns navigation even if older data arrives.
let hashRequest=0;
// 알림 주소는 연 뒤 지워진다. 같은 탭을 새로고침할 때만 보던 스레드를 다시 연다.
// 질문과 답은 저장하지 않고 최신 대화에서 다시 받는다.
let deskThread=()=>null;
// 좁은 화면은 대화를 열며 #th를 쓰고, 넓은 화면은 시작할 때 #flow를 쓴다.
const threadRoute=hash=>!hash||hash==='#th'||hash==='#flow';
const reloadThread=(()=>{
  try{
    const slot='plopReloadThread',saved=sessionStorage.getItem(slot);
    sessionStorage.removeItem(slot);
    addEventListener('pagehide',()=>{
      const top=S.stack.at(-1)||(S.page==='projects'&&(!narOn()||S.narBase)&&selOf('projects'));
      const id=deskThread()??(top?.t==='thread'?top.id:0);
      if(id&&!S.settingsOpen&&threadRoute(location.hash))sessionStorage.setItem(slot,String(id));
      else sessionStorage.removeItem(slot);
    });
    if(performance.getEntriesByType('navigation')[0]?.type==='reload'&&/^[1-9]\d*$/.test(saved))return saved;
  }catch(_){}
})();
function openHash(first){
  if(first&&hashRequest)return;
  const hash=first&&OH0?OH0:String(location.hash||''), m=hash.match(/^#open=([^&]+)/);
  const restore=first&&threadRoute(hash)&&reloadThread;
  if(!m&&!restore)return;
  const consume=()=>{if(m&&location.hash===hash)history.replaceState(null,'',location.pathname+location.search)};
  if(first&&S.navRevision){consume();return}
  let key;
  try{key=restore?'thread:'+restore:decodeURIComponent(m[1])}catch(_){return}
  const serial=++hashRequest, revision=S.navRevision;
  let n=0, tries=0, busy=false;
  const since=Date.now();
  if(key.startsWith('memo'))digLoad(true);   // 막 찾아온 것이라 앞서 받아 둔 목록에는 없다
  /* 목록에는 프로젝트마다 요즘 스레드 몇 개뿐이다. 거기 없으면 그 스레드 하나를 받아 둔다. 컴퓨터가 바빠 못 받으면 2초 뒤에 세 번까지 */
  const fetchOne=async(kind,id)=>{
    tries++;busy=true;
    try{
      const r=await jget(kind==='thread'?'/threads/'+id:'/threads?job='+id);
      if(serial===hashRequest&&revision===S.navRevision){
        for(const t of kind==='thread'?[r]:r?.threads||[])if(+t?.id)TC[t.id]=t;
        tries=3;
      }
    }catch(_){}
    busy=false;
  };
  const tryIt=()=>{
    if(serial!==hashRequest||(location.hash&&location.hash!==hash&&!(restore&&threadRoute(location.hash))))return;
    if(revision!==S.navRevision){consume();return}
    const [kind,id]=key.split(':');
    // 완료 목록이 대화 목록보다 먼저 올 수 있다. 연결한 대화가 없다고
    // 확인되기 전에는 단독 결과 화면으로 넘어가지 않는다.
    const byJob=kind==='job'||kind==='done';
    const finished=byJob&&S.on&&(D.done||[]).some(x=>String(x.id)===id);
    const ready=S.on && (kind==='msg'?(D.msgs||[]).some(x=>x.id===id)||n>8:   // 목록에는 요즘 글뿐이다. 거기 없으면 그 글만 받는다
      kind==='memo'?S.digAt>=since||n>20:
      kind==='ask'?(D.asks||[]).some(x=>String(x.id)===id)||pendingRows().some(x=>x.need?.ref===key)||n>8:   // 벌써 답한 것이면 목록에 없다
      kind==='thread'?!!findT(+id)[1]:
      byJob?!!threadOfJob(id)||(finished&&tries===3&&!busy):true);
    if(!ready&&S.on&&(n%8===2||finished&&!tries)&&!busy&&tries<3&&/^(thread|job|done)$/.test(kind)&&/^\d+$/.test(id))fetchOne(kind,id);
    const wide=ready&&deskOpen(kind,id);   // 넓은 화면이 열었으면 true, 목록이 아직이면 null, 좁은 화면의 일이면 false
    if((!ready||wide===null)&&++n<60){ setTimeout(tryIt,250);return }
    consume();
    if(S.on&&!wide)openKey(key);
  };
  tryIt();
}
addEventListener('hashchange',()=>openHash(false));
setTimeout(()=>openHash(true),600);
