// 답을 기다리는 메시지만. 같은 번호가 두 번 오면 뒤에 온 것을 쓴다(서버는 오래된 것부터 보낸다).
let cachedInbox;
function inboxMessages(){
  const rev=D.ibMsgRev;
  if(cachedInbox && cachedInbox.rev===rev && cachedInbox.source===D.msgs)return cachedInbox.rows;
  const rows=waitingMessages(D.msgs||[],new Date());
  cachedInbox={rev,source:D.msgs,rows};
  return rows;
}
function waitingMessages(messages, today){
  const pad=n=>String(n).padStart(2,'0'), now=[today.getFullYear(),pad(today.getMonth()+1),pad(today.getDate())].join('-');
  const ids=new Set(), rows=[];
  for(let i=messages.length-1;i>=0;i--){
    const m=messages[i];
    if(!m||!/^[1-9]\d*$/.test(m.id)||ids.has(+m.id))continue;
    ids.add(+m.id);
    if(m.from==='me'||m.kind==='reply'||!m.waiting||m.status||/^mine-\d+$/.test(m.nid))continue;
    const time=String(m.at||'00:00').split(':');
    rows.push({m,key:'msg:'+m.id,stamp:(m.day||now)+' '+time[0].padStart(2,'0')+':'+(time[1]||'00').padStart(2,'0')+':00'});
  }
  return rows.sort((a,b)=>b.stamp.localeCompare(a.stamp)||Number(b.m.id)-Number(a.m.id));
}
