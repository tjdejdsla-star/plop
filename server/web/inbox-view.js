// 카드는 turncard.js 가 그리고 그 자리에서 답한다. 여기서는 모아 놓기만 한다.
function inboxHTML(){
  const cards=turnCard.list(), n=turnCard.count(), rows=turnCard.cards(cards,{keys:true})+mcRows('mine');
  return '<div class="pg inbox"><header class="ib-head"><h1>내 차례'+(n?' <small>'+n+'</small>':'')+'</h1>'+turnCard.allOnce(cards)+'</header><div class="bd"><div class="lpad">'+
    (rows||'<div class="inbox-empty"><span aria-hidden="true">'+ic('check')+'</span><b>지금 내 차례인 일이 없어요</b></div>')+'</div></div></div>';
}

// Text from a card is never treated as HTML, a command or an arbitrary destination.
function inboxCopy(m){
  const c=m.card||{}, list=v=>Array.isArray(v)?v:[], text=v=>['string','number'].includes(typeof v)?String(v).trim():'';
  const lines=text(m.text).split(/\r?\n/);
  const title=text(c.title)||lines[0]||'메시지';
  if(lines[0].trim()===title)lines.shift();
  const sections=list(c.sections).filter(s=>list(s?.lines).length||list(s?.rows).length);
  const pieces=new Map();
  function add(s,tag='p'){
    s=text(s);
    if(s&&s!==title&&!pieces.has(s))pieces.set(s,tag);
  }
  function rows(items){
    for(const r of list(items)){
      const time=[r?.time,r?.end].map(text).filter(Boolean).join('–');
      add([time,r?.title,r?.sub,r?.tag].map(text).filter(Boolean).join(' · '));
    }
  }
  add(c.sub);
  if(!sections.length)add(lines.join('\n'));
  for(const s of [c.big,...list(c.stats),c.meter]){
    if(!s)continue;
    add([text(s.label),text(s.value)+text(s.unit),text(s.note)].filter(Boolean).join(' · '));
  }
  rows(c.rows);
  for(const s of sections){
    add(s.title,'strong');add(s.sub);
    for(const line of list(s.lines))add(line);
    rows(s.rows);
  }
  add(c.note);
  return {title,text:[...pieces.keys()].join('\n'),detail:[...pieces].map(([s,tag])=>'<'+tag+'>'+esc(s)+'</'+tag+'>').join('')};
}
const inboxFrom=m=>(D.agents||[]).find(a=>a.id===m.agent)?.label||m.agent||'plop';

// 알림이나 링크로 온 카드를 내 차례에서 보여 준다. 이미 답했으면 거짓
function turnVisit(ref){
  if(!turnCard.find(ref))return false;
  if(!deskOpen?.('inbox',ref)){ go('inbox');turnCard.show(ref,$('#mn')) }
  return true;
}
/* 알림이 가리키는 글을 연다: 답할 것이면 그 카드로, 갈 자리가 적힌 글이면 그 자리로, 아니면 그 글 한 장으로 */
async function inboxVisit(id){
  id=String(+id);
  if(turnVisit('msg:'+id))return;
  const revision=S.navRevision, m=await noticeLoad(id);
  if(revision!==S.navRevision)return;   // 받는 사이 다른 데로 갔다
  if(m?.to&&m.to!=='msg:'+id){ history.replaceState(null,'','#open='+encodeURIComponent(m.to));openHash(false);return }
  const show=()=>push({t:'msg',id});
  if(!deskShow?.(m?inboxFrom(m):'알림',show)){ go('plop');show() }
}
const noticeKept=new Map();
const noticeOf=id=>(D.msgs||[]).find(m=>m.id===id)||noticeKept.get(id);
async function noticeLoad(id){
  if(!noticeOf(id)){ try{ noticeKept.set(id,msgNorm(await jget('/msg/'+id))) }catch(_){} }
  const m=noticeOf(id);
  if(m?.unread){ m.unread=false;post('/msg/'+id+'/read').catch(()=>{}) }
  return m;
}
/* 글 한 장. 바깥에서 온 글이라 글자 그대로 두고, 주소만 누를 수 있게 한다 */
function noticeHTML(id,m){
  const n=noticeOf(id), c=n&&inboxCopy(n), more=n?.page||n?.card?.open?.path||'';
  const link=(url,text)=>`<a href="${url}" target="_blank" rel="noopener noreferrer">${text}</a>`;
  const body=c?.detail.replace(/https?:\/\/[^\s<]+/g,url=>link(url,url));
  const main=n?`<h2 class="dt">${esc(c.title)}</h2><div class="nt-text">${body}</div>${/^\/(?![\\/])/.test(more)?`<p class="nt-more">${link(esc(API+more),esc(n.card?.open?.label||'자세히'))}</p>`:''}`:empty('이 알림을 찾지 못했어요');
  return `<div class="pg dn">${DH(n?inboxFrom(n):'','알림','',!m.deep)}<div class="bd">${body2(m,main,'',true)}</div></div>`;
}
