const PH={me:'mine',run:'run',new:'new',done:'end'};
function tMap(t){ const ph=t.pending_app?'end':PH[t.phase]||(/^하는 중|기다림/.test(String(t.state||''))?'run':'end'); const need=t.need||null;
  return {id:+t.id,t:t.title||'이름 없는 일',s:ph,ai:aiK(t.now_ai||(t.ai||[])[0]),now:String(t.now||t.sub||'').trim(),when:String(t.state||'').replace(/^끝남\s*/,''),ask:need?String(need.text||''):'',need,raw:t,p:t.project||LOOSE}; }
let PC=null, pcSig='', pcLists=[];
const TC={}; /* 한 번 본 줄은 기억: 열어 본 뒤 목록에서 빠져도 장이 이어지게 */
// A project page can have 40 rows while the fresh card has just five.
// Keep the extra rows, but never replace a newer snapshot based on length.
function mergedThreads(recent,expanded){
  if(!expanded?.length)return recent;
  const byId=new Map(expanded.map(t=>[+t.id,t]));
  const rows=recent.map(t=>{
    const prior=byId.get(+t.id);
    byId.delete(+t.id);
    return +prior?.updated>+t.updated ? prior : t;
  });
  return rows.concat([...byId.values()]);
}
function projects(){
  const version=[SW.cardsSig ? SW.cardsVersion??SW.cardsSig : SW.cardsSig,S.ibAt,D.ibGen||0,(D.asks||[]).map(a=>a.id).join(',')].join('|');
  if(PC&&version===pcSig&&pcLists.every(([key,list])=>SW.lists[key]===list)&&pcLists.length===Object.keys(SW.lists).length)return PC;
  pcSig=version;pcLists=Object.entries(SW.lists);
  const core=cardsAll();
  const cards=core.map(p=>({n:p.name,about:p.about||'',rows:mergedThreads(p.threads||[],SW.lists[p.name])}));
  const loose=mergedThreads(SW.loose||[],SW.lists[LOOSE]);
  if(loose.length)cards.push({n:LOOSE,rows:loose,loose:true});
  const pending=pendingRows(), running=D.inbox?.running;
  const live=Array.isArray(running);
  const overlays=new Map();
  for(const t of [...resultRows(pending),...(live?running:[]),...pending]){
    if(t?.id>0)overlays.set(+t.id,t);
  }
  // Keep a single owner if the conversation has moved to another project.
  const owners=new Map();
  for(const p of cards)for(const t of p.rows)owners.set(+t.id,p.n);
  for(const p of core)for(const t of p.threads||[])owners.set(+t.id,p.name);
  for(const t of SW.loose||[])owners.set(+t.id,LOOSE);
  for(const [id,row] of overlays)owners.set(id,row.project||LOOSE);
  const seen=new Set(),out=[];
  for(const {n,rows,...meta} of cards){
    const threads=[];
    for(const original of rows){
      const id=+original.id;
      if(owners.get(id)!==n||seen.has(id))continue;
      seen.add(id);
      const state=overlays.get(id);
      let row=original;
      if(state){
        row={...original,...state,pending_app:!!state.pending_app};
        if(state.phase!==original.phase){
          row.steps=state.steps;row.end=state.end;row.now=state.now||state.sub||'';
          row.need=state.need;row.state=state.state||'';
        }
      }else if((live&&tMap(original).s==='run')||(Array.isArray(D.inbox?.pending)&&original.phase==='me')){
        row={...original,phase:'done',now:'',sub:'',state:'',steps:[],need:null};
      }
      threads.push(tMap(row));
    }
    out.push({n,threads,...meta});
  }
  const byName=new Map(out.map(p=>[p.n,p]));
  for(const [id,t] of overlays){
    if(seen.has(id))continue;
    const n=owners.get(id);
    if(!byName.has(n)){const p={n,threads:[],loose:n===LOOSE};out.push(p);byName.set(n,p)}
    byName.get(n).threads.push(tMap(t));
  }
  if(typeof HP6!=='undefined'&&HP6.gone?.size){
    for(const p of out)p.threads=p.threads.filter(t=>!HP6.gone.has(t.id));
  }
  for(const p of out)for(const t of p.threads)TC[t.id]=t.raw;
  { const lo=out.findIndex(p=>p.n===LOOSE); if(lo>=0&&lo<out.length-1) out.push(out.splice(lo,1)[0]); }   /* 그 밖의 일은 언제나 맨 아래 */
  PC=out;
  return out;
}
const PN=n=>n==null?n:String(n).replace(/^플롭(?=$|[\s·(])/,'plop');
function findT(id){
  for(const p of projects()){
    const t=p.threads.find(x=>x.id===+id);
    if(t)return [p,t];
  }
  const raw=findThread(id)||TC[+id];
  if(!raw)return [null,null];
  const t=tMap(raw);
  // A stacked detail can remain open after its owner leaves the recent list.
  const retired=t.s==='run'&&Array.isArray(D.inbox?.running)||t.s==='mine'&&Array.isArray(D.inbox?.pending);
  const item=retired?tMap({...raw,phase:'done',now:'',sub:'',state:'',steps:[],need:null}):t;
  return [{n:raw.project||LOOSE,threads:[]},item];
}
const allT=()=>{ const out=[], seen={}; projects().forEach(p=>p.threads.forEach(t=>{ if(seen[t.id]) return; seen[t.id]=1; out.push({p,t}) })); return out; };
const runN=()=>allT().filter(x=>x.t.s==='run').length;
/* 허용 물음이 정확히 무엇을 하려는지(파일, 명령, 누구에게). 스레드의 카드에는 "저장해도 될까요"만 있어 함께 보인다 */
function askDoes(need){
  const a=(D.asks||[]).find(a=>'ask:'+a.id===need?.ref);
  if(!a||a.kind==='고르기')return [];
  return (a.does.length?a.does:[a.what]).filter(s=>s&&s!==need.text&&s!==need.note);
}
function looseAsks(threads=pendingRows()){
  const refs=new Set(threads.map(t=>t.need&&t.need.ref));
  const approved=new Set((D.done||[]).filter(d=>d.report?.execution?.approved).map(d=>+d.id));
  return (D.asks||[]).filter(a=>{
    if(a.kind==='올리기'&&approved.has(+a.job?.id))return false;
    const ref='ask:'+a.id;
    if(refs.has(ref)) return false;
    refs.add(ref); return true;
  });
}
// 한 요청을 한 번만 센다. 제목이나 숫자만 같은 대화와 작업은 별개다.
function pendingRows(){
  const full=S.ib.me||[], src=D.inbox?.pending??full;
  const byId=new Map(full.map(t=>[+t.id,t])), ids=new Set(), refs=new Set(), rows=[];
  const active=new Set((D.asks||[]).map(a=>'ask:'+a.id));
  for(const r of src){
    if(!r||!(+r.id>0)||ids.has(+r.id)) continue;
    const ref=r.need?.ref, prior=byId.get(+r.id);
    if(/^ask:[1-9]\d*$/.test(ref)){
      if(decisionReceipts.has(ref.slice(4))||refs.has(ref)||D.inbox?.pending&&!active.has(ref)) continue;
      refs.add(ref);
    }
    ids.add(+r.id);
    rows.push({...((prior&&prior.need?.ref===ref)?prior:{}),...r,phase:'me'});
  }
  return rows;
}
// 대화의 최근 결과가 이번 요청의 결과라는 보장은 없다. 명시된 일 번호만 연결한다.
function turnResults(pending=pendingRows()){
  const done=new Map(), byRef=new Map(), held=new Set();
  for(const d of D.done||[])if(d&&!done.has(+d.id))done.set(+d.id,d);
  function link(ref,id,a){
    if(!Number.isSafeInteger(id)||id<=0||byRef.has(ref))return;
    const d=done.get(id);
    if(!d&&a?.kind!=='올리기')return;
    byRef.set(ref,{id,title:d?.title||a?.job?.title,
      summary:d?.report?.head||d?.summary||a?.say||a?.what||'',ask:a});
    held.add(id);
  }
  for(const a of D.asks||[])link('ask:'+a.id,+a.job?.id,a);
  for(const t of pending){
    const ref=t.need?.ref;
    if(/^job:[1-9]\d*$/.test(ref))link(ref,+ref.slice(4));
    else if(/^mine:m[1-9]\d*$/.test(ref))link(ref,+(D.mine||[]).find(m=>!m.done&&'mine:'+m.id===ref)?.job);
  }
  return {byRef,held};
}
function resultRows(pending=pendingRows()){
  const {held}=turnResults(pending);
  const ids=new Set([...pending,...(Array.isArray(D.inbox?.running)?D.inbox.running:[])].map(t=>+t.id));
  return (S.ib.new||[]).filter(t=>{
    if(!(t&&+t.id>0)||ids.has(+t.id)||t.pending_app||held.has(+(t.end?.job||t.result_job))) return false;
    ids.add(+t.id); return true;
  });
}
