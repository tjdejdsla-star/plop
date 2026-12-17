function inboxItems(){
  const pending=pendingRows(), row=r=>{const t=tMap(r);return {p:{n:t.p},t}};
  return {mine:pending.map(row),asks:looseAsks(pending),cards:inboxMessages()};
}
function inboxReset(){
  S.inboxUI={open:new Set(),position:null,back:null,focus:null};
}
function inboxHTML(m){
  if(!S.inboxUI)inboxReset();
  const top=S.stack[0]||((!narOn()||S.narBase)&&S.sel.inbox?decodeSel(S.sel.inbox):null);
  const sel=top?.t==='done'?doneOf(top.id).t:top;
  const {mine,asks,cards}=inboxItems();
  const {byRef}=turnResults(mine.map(x=>x.t.raw));
  let rows='';
  const by=new Map();
  for(const x of mine){
    if(!by.has(x.p.n))by.set(x.p.n,[]);
    by.get(x.p.n).push(x.t);
  }
  for(const [project,items] of by){
    rows+=sl(PN(project));
    for(const t of items){
      const result=byRef.get(t.need?.ref);
      rows+=result?turnRow(result,'ib:'+t.id,t.t,t.ask,sel?.id===t.id,t.id):
        inboxRow('ib:'+t.id,sel&&sel.t!=='ask'&&sel.id===t.id,t.t,t.ask,workMeta(t).model,t.id);
    }
  }
  if(asks.length){
    rows+=sl(mine.length?'그 밖의 확인':'확인 요청').replace('</p>',askAllB(asks)+'</p>');
    for(const a of asks){
      const key='ask:'+a.id, current=sel?.t==='ask'&&String(sel.id)===String(a.id), result=byRef.get(key);
      rows+=result?turnRow(result,key,a.job?.title,a.title,current):
        inboxRow(key,current,a.title||'확인',a.say||a.why||'');
    }
  }
  if(cards.length)rows+=sl('메시지')+cards.map(inboxMessageHTML).join('');
  rows+=mcRows('mine');
  if(!rows)rows='<div class="inbox-empty"><span aria-hidden="true">'+ic('check')+'</span><b>지금 내 차례인 일이 없어요</b><p>확인이 필요한 요청이 오면 여기에 표시돼요</p></div>';
  const row=mine[0], ask=row?null:asks[0], message=cards[0];
  const linked=byRef.get(row?.t.need?.ref||(ask&&'ask:'+ask.id));
  const preview=linked?{title:linked.title||row?.t.t||'결과',detail:esc(linked.summary)+'<strong>내 차례</strong>'+esc(turnPrompt(linked,row?.t.ask||ask?.title))}:
    row?{title:row.t.t,detail:esc(row.t.ask||'')}:
    ask?{title:ask.title||'확인',detail:esc(ask.say||ask.why||'')}:message?inboxCopy(message.m):null;
  const jump=row?'data-act="pick" data-v="ib:'+esc(row.t.id)+'"':
    ask?'data-act="pick" data-v="ask:'+esc(ask.id)+'"':message?'data-act="ib:preview" data-id="'+esc(message.m.id)+'"':'';
  const resultButton=linked?'<button data-act="dopen" data-id="'+linked.id+'">결과 보기</button> ':'';
  const reader=preview?'<aside class="ib-preview"><small>내 차례</small><h2>'+esc(preview.title)+'</h2><div class="ib-body">'+preview.detail+'</div>'+resultButton+'<button '+jump+'>'+(row?'대화 열기':ask?'요청 열기':'메시지 열기')+'</button></aside>':'';
  return '<div class="pg inbox'+(reader?' ib-split':'')+'"><header class="ib-head"><h1>내 차례</h1></header>'+
    '<div class="bd"><div class="lpad">'+rows+'</div></div>'+reader+'</div>';
}

function turnPrompt(result,text){
  const a=result.ask;
  if(!text||text==='올리기'||text==='올릴까요?'){
    return [a?.say,a?.what,a?.does?.[0]].find(s=>s&&s!==result.summary&&s!==text)||text||'요청 확인하기';
  }
  return text;
}
function turnRow(result,value,fallback,action,active,tid){
  const title=result.title||fallback||'결과', summary=result.summary;
  const prompt=turnPrompt(result,action);
  return '<article class="ib-turn">'+
    '<button class="ib-result" data-act="dopen" data-id="'+result.id+'" aria-label="'+esc(title)+' 결과 보기">'+
    '<span class="ib-label"><b>'+esc(title)+'</b>'+(summary&&summary!==title?'<span>'+esc(summary)+'</span>':'')+'</span><span class="ib-more">결과 보기</span></button>'+
    inboxRow(value,active,'내 차례',prompt,'',tid)+'</article>';
}
function inboxRow(value,active,title,desc,model='',tid){
  return '<button class="row ib-pick'+(active?' cur':'')+'" data-act="pick" data-v="'+esc(value)+'"'+
    (tid?' data-tid="'+tid+'"':'')+(active?' aria-current="true"':'')+'>'+
    '<span class="ib-mark m-full" aria-hidden="true"></span><span class="ib-label"><b>'+esc(title)+'</b>'+
    (desc&&desc!==title?'<span>'+esc(desc)+'</span>':'')+model+'</span>'+ic('chev')+'</button>';
}

// Text from a card is never treated as HTML, a command or an arbitrary destination.
function inboxCopy(m){
  const c=m.card||{}, list=v=>Array.isArray(v)?v:[], text=v=>['string','number'].includes(typeof v)?String(v).trim():'';
  const lines=text(m.text).split(/\r?\n/);
  const title=text(c.title)||lines[0]||'메시지';
  if(lines[0].trim()===title)lines.shift();
  const sections=list(c.sections).filter(s=>list(s?.lines).length||list(s?.rows).length);
  const pieces=[];
  function add(s,tag='p'){
    s=text(s);
    if(!s||s===title)return;
    const value='<'+tag+'>'+esc(s)+'</'+tag+'>';
    if(!pieces.includes(value))pieces.push(value);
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
  return {title,detail:pieces.join('')};
}

const inboxSending=new Set();
const inboxFrom=m=>(D.agents||[]).find(a=>a.id===m.agent)?.label||m.agent||'plop';
function inboxMessageHTML({m,key,stamp}){
  const id=+m.id, {title,detail}=inboxCopy(m), busy=inboxSending.has(id);
  const actions=(m.options||[]).map((opt,i)=>
    '<button data-act="ib:reply" data-id="'+id+'" data-i="'+i+'" data-option="'+esc(opt)+'">'+esc(opt)+'</button>');
  actions.push('<div class="ib-input"><input type="text" autocomplete="off" data-in="inbox:'+id+'" placeholder="답장 쓰기" aria-label="'+esc(title)+' 답장"><button data-act="ib:reply" data-id="'+id+'">보내기</button></div>');
  return '<article class="ib-message" data-key="'+esc(key)+'">'+
    '<button class="ib-toggle" data-act="ib:open" data-id="'+id+'" aria-controls="ib-detail-'+id+'" aria-expanded="false"><span class="ib-mark m-full" aria-hidden="true"></span>'+
    '<span class="ib-label"><span class="ib-meta"><span>'+esc(inboxFrom(m))+'</span><time>'+esc(stamp.slice(5,16))+'</time></span><b>'+esc(title)+'</b></span>'+ic('chev')+'</button>'+
    '<div class="ib-reveal" id="ib-detail-'+id+'" inert><div><div class="ib-body" data-title="'+esc(title)+'">'+detail+
    '<fieldset aria-label="응답"'+(busy?' disabled':'')+'>'+actions.join('')+'</fieldset>'+
    (busy?'<span role="status">전송 중…</span>':'')+'</div></div></div></article>';
}

async function inboxReply(id,choice){
  id=+id;
  const m=inboxMessages().find(x=>+x.m.id===id)?.m, key='inbox:'+id;
  if(!m||inboxSending.has(id)||composerOffline())return;
  const text=(DRAFT[key]||'').trim();
  if(choice==null&&!text)return;
  if(choice!=null && m.options[choice.i]!==choice.option)return;
  inboxSending.add(id);renderMain();
  try{
    const ok=await msgReply(m,choice==null?null:+choice.i,text,false);
    if(ok)delete DRAFT[key];
  }finally{inboxSending.delete(id);render(false)}
}
function inboxAction(button){
  const id=+button.dataset.id;
  if(!inboxMessages().some(x=>+x.m.id===id))return;
  switch(button.dataset.act){
    case 'ib:preview':{
      const target=button.closest('.inbox').querySelector('.ib-toggle[data-id="'+id+'"]');
      if(target){target.focus({preventScroll:true});target.click()}
      break;
    }
    case 'ib:open':{
      const detail=button.nextElementSibling, expanded=S.inboxUI.open;
      if(expanded.delete(id)){
        button.setAttribute('aria-expanded','false');detail.inert=true;
        break;
      }
      const list=button.closest('.inbox');
      if(list.clientWidth>=804){
        for(const el of list.querySelectorAll('.ib-toggle[aria-expanded=true]')){
          expanded.delete(+el.dataset.id);
          el.setAttribute('aria-expanded','false');
          el.nextElementSibling.inert=true;
        }
      }
      expanded.add(id);button.setAttribute('aria-expanded','true');detail.inert=false;
      break;
    }
    case 'ib:reply':inboxReply(id,button.dataset.i==null?null:button.dataset);break;
  }
}

// Compact detail views temporarily remove the list. Keep the reading position
// even when other devices add messages at the top of the list.
function inboxCapture(pane){
  const list=pane.querySelector('.inbox'), ui=S.inboxUI;
  if(!list||!ui)return;
  const bd=list.querySelector('.bd'), y=bd.scrollTop;
  const bounds=bd.getBoundingClientRect();
  const anchor=y>0&&[...list.querySelectorAll('.ib-message,.ib-pick')].find(el=>el.getBoundingClientRect().bottom>bounds.top);
  ui.position={y,key:anchor&&(anchor.dataset.key||anchor.dataset.v),dy:anchor&&anchor.getBoundingClientRect().top-bounds.top};
  const el=SR.activeElement;
  if(list.contains(el)&&el.matches('button[data-act]'))ui.focus=[el.dataset.act,el.dataset.v,el.dataset.id,el.dataset.i];
}
function inboxRestore(pane){
  const list=pane.querySelector('.inbox'), ui=S.inboxUI;
  if(!list||!ui)return;
  const pos=ui.position, bd=list.querySelector('.bd');
  const anchor=pos?.key&&[...list.querySelectorAll('.ib-message,.ib-pick')].find(el=>(el.dataset.key||el.dataset.v)===pos.key);
  bd.scrollTop=anchor?bd.scrollTop+anchor.getBoundingClientRect().top-bd.getBoundingClientRect().top-pos.dy:pos?.y||0;
  const returning=ui.back&&!S.stack.length;
  const target=returning?['pick',ui.back]:ui.focus;
  if(returning)ui.back=null;
  ui.focus=null;
  if(!target||SR.activeElement)return;
  const [act,v,id,i]=target;
  [...list.querySelectorAll('button[data-act]')].find(b=>b.dataset.act===act&&b.dataset.v===v&&b.dataset.id===id&&b.dataset.i===i)?.focus({preventScroll:true});
}
function inboxKey(e,el){
  if(S.page!=='inbox'||e.metaKey||e.ctrlKey||e.altKey||e.shiftKey||typing()||$('#ctx'))return false;
  const list=$('#mn .pane:not([data-gone]) .inbox');
  if(!list || (!list.contains(el) && (el||S.stack.length)))return false;
  const key=e.key;
  if(key==='Escape'&&el?.closest('.ib-message')){
    const toggle=el.closest('.ib-message').querySelector('[aria-expanded=true]');
    if(toggle){toggle.click();toggle.focus();return true}
  }
  if(!['ArrowDown','ArrowUp','j','k'].includes(key))return false;
  const rows=[...list.querySelectorAll('.ib-result,.ib-pick,.ib-toggle')];
  const cur=el?.closest('.ib-message')?.querySelector('.ib-toggle')||el;
  const next=rows[rows.indexOf(cur)+(['ArrowDown','j'].includes(key)?1:-1)];
  if(!next)return rows.length>0;
  next.focus({preventScroll:true});next.scrollIntoView({block:'nearest'});
  return true;
}

// Expansion must not replace the node during a transition
// or interrupt the Korean input method while a reply is being composed.
function inboxDecorate(){
  if(S.page!=='inbox')return;
  const list=$('#mn .pane:not([data-gone]) .inbox');
  if(!list)return;
  const wide=list.clientWidth>=804;
  const latest=wide?[...S.inboxUI.open].reverse().find(id=>list.querySelector('.ib-toggle[data-id="'+id+'"]')):null;
  for(const button of list.querySelectorAll('.ib-toggle')){
    const id=+button.dataset.id, open=wide?latest===id:S.inboxUI.open.has(id), detail=button.nextElementSibling;
    if(button.getAttribute('aria-expanded')!==String(open))button.setAttribute('aria-expanded',open);
    if(detail.inert===open)detail.inert=!open;
  }
}
// 답을 기다리면 그 자리를 펼치고, 아니면 plop 이 말해 둔 대화 기록으로 간다.
function inboxVisit(id){
  if(!inboxMessages().some(x=>+x.m.id===+id))return openKey('talk');
  go('inbox');
  const el=$('#mn .pane:not([data-gone]) .inbox .ib-toggle[data-id="'+Number(id)+'"]');
  if(!el)return;
  el.focus({preventScroll:true});
  el.scrollIntoView({block:'center'});
  if(el.getAttribute('aria-expanded')!=='true')el.click();
}
