// Same classification as NMsgPlace. Only a typed request ID identifies an action.
// The hub sends messages oldest first. Include read alerts in deduplication so
// that acknowledging a replacement cannot bring its previous copy back.
let cachedInbox;
function inboxMessages(){
  const now=new Date(), day=now.toDateString(), rev=D.ibMsgRev;
  if(cachedInbox && cachedInbox.day===day && cachedInbox.rev===rev && cachedInbox.source===D.msgs)return cachedInbox.rows;
  const rows=classifyInbox(D.msgs||[],now);
  cachedInbox={day,rev,source:D.msgs,rows};
  return rows;
}
function classifyInbox(messages, today){
  const cutoff=new Date(today);
  cutoff.setDate(cutoff.getDate()-6);
  const date=d=>[d.getFullYear(),String(d.getMonth()+1).padStart(2,'0'),String(d.getDate()).padStart(2,'0')].join('-');
  const since=date(cutoff), now=date(today), ids=new Set(), alerts=new Set();
  const cards=[], reports=[];
  for(let i=messages.length-1;i>=0;i--){
    const m=messages[i];
    if(!m||!/^[1-9]\d*$/.test(m.id)||ids.has(+m.id))continue;
    ids.add(+m.id);
    if(m.from==='me'||m.kind==='reply')continue;
    const todo=/^mine-\d+$/.test(m.nid);
    if(!todo && m.kind==='alert' && !m.waiting && !m.options?.length){
      const key=m.nid && m.nid!=='msg-'+m.id?[m.agent,'nid',m.nid]:
        m.text?[m.agent,'body',m.card?.title||'',m.text]:null;
      if(key){
        const sig=JSON.stringify(key);
        if(alerts.has(sig))continue;
        alerts.add(sig);
      }
    }
    if(m.day && m.day<since && !m.waiting && !m.unread)continue;
    const waiting=m.waiting && !m.status;
    const card=!todo&&(waiting||m.kind==='alert');
    if(card&&!waiting&&!m.unread)continue;
    if(!todo&&!card&&m.kind==='ask')continue;
    const suggest=!todo&&!card&&(/^\s*새 제안/.test(m.text)||String(m.card?.open?.path||'').includes('suggest'));
    if(!todo&&!card&&!suggest&&m.agent==='plop'&&m.kind==='info')continue;
    const time=String(m.at||'00:00').split(':');
    const stamp=(m.day||now)+' '+time[0].padStart(2,'0')+':'+(time[1]||'00').padStart(2,'0')+':00';
    const item={m,key:'msg:'+m.id,stamp,day:m.day||now,kind:card?'mine':'report',todo,suggest};
    (card?cards:reports).push(item);
  }
  const desc=(a,b)=>b.stamp.localeCompare(a.stamp)||Number(b.m.id)-Number(a.m.id);
  return {cards:cards.sort(desc),reports:reports.sort(desc)};
}
function inboxRead(item,seen=D.notifSeen){
  if(seen?.unread?.includes(item.key))return false;
  if(item.key.startsWith('ask:'))return !!seen?.asks?.includes(+item.key.slice(4));
  if(!seen)return !item.m?.unread;
  return (seen.at||'')>=item.stamp||(seen.opened?.[item.key]||'')>=item.stamp;
}
// 새 결과는 대화 단위, 완료 기록은 작업 단위다. 같은 작업은 최신 결과만 연다.
function recentResults(fresh){
  const jobs=turnResults().held;
  for(const t of fresh)jobs.add(+(t.end?.job||t.result_job));
  for(const job of D.jobs||[])jobs.add(+job.id);
  return (D.done||[]).filter(d=>{
    const id=+d?.id;
    if(!Number.isSafeInteger(id)||id<=0||jobs.has(id))return false;
    jobs.add(id);
    return true;
  });
}
function resultBadgeCount(){
  const ids=D.inbox?.result_jobs;
  if(!Array.isArray(ids))return resultRows().length;
  const {held}=turnResults();
  return new Set(ids.map(Number).filter(id=>!held.has(id))).size;
}
function inboxLanding(){
  if(mineN())return 'mine';
  if(resultRows().length)return 'new';
  return inboxMessages().reports.length?'report':'mine';
}
