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
  go('inbox');
  turnCard.show(ref,$('#mn'));
  return true;
}
// 답을 기다리는 글이면 그 카드로, 아니면 plop 이 말해 둔 대화 기록으로 간다.
function inboxVisit(id){ if(!turnVisit('msg:'+Number(id)))openKey('talk') }
