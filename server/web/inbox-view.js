function inboxItems(){
  const pending=pendingRows(), row=r=>{const t=tMap(r);return {p:{n:t.p},t}};
  return {mine:pending.map(row),news:resultRows(pending).map(row),asks:looseAsks(pending),...inboxMessages()};
}
function inboxReset(){
  S.inboxUI={open:new Set(),positions:{},back:null,focus:null};
}
function inboxHTML(m){
  if(!S.inboxUI)inboxReset();
  if(S.inboxAuto){
    S.inSeg=inboxLanding();
    if(mineN()||(!first && S.ibAt))S.inboxAuto=false;
  }
  const top=S.stack[0]||((!narOn()||S.narBase)&&S.sel.inbox?decodeSel(S.sel.inbox):null);
  const sel=top?.t==='done'?doneOf(top.id).t:top;
  const {mine,news,asks,cards,reports}=inboxItems(), seg=S.inSeg;
  const actions=mine.length+asks.length+cards.length;
  const history=seg==='new'?recentResults(news.map(x=>x.t.raw)):[];
  const {byRef,held}=turnResults(mine.map(x=>x.t.raw));
  const labels=[['mine','내 차례',actions||''],['new','결과',resultBadgeCount()||''],['report','소식','']];
  const head=tabs('iseg',seg,labels,'알림 종류');
  let rows='';
  if(seg==='report'){
    let prior='';
    for(const item of reports){
      if(item.day!==prior){
        prior=item.day;
        const yesterday=new Date();yesterday.setDate(yesterday.getDate()-1);
        rows+=sl(prior===dayKey(new Date())?'오늘':prior===dayKey(yesterday)?'어제':prior);
      }
      rows+=inboxMessageHTML(item);
    }
  }else{
    if(seg==='new'&&held.size){
      rows+='<button class="ib-held" data-act="page" data-v="inbox">답을 기다리는 결과 '+held.size+'건은 내 차례에 있어요 '+ic('chev')+'</button>';
    }
    const by=new Map();
    for(const x of seg==='mine'?mine:news){
      if(!by.has(x.p.n))by.set(x.p.n,[]);
      by.get(x.p.n).push(x.t);
    }
    for(const [project,items] of by){
      rows+=sl((seg==='new'?'새 결과 · ':'')+PN(project));
      for(const t of items){
        const desc=seg==='mine'?t.ask:t.raw?.end?.head||t.now||t.when;
        const result=seg==='mine'&&byRef.get(t.need?.ref);
        if(result){
          rows+=turnRow(result,'ib:'+t.id,t.t,desc,sel?.id===t.id,t.id);
          continue;
        }
        rows+=inboxRow('ib:'+t.id,sel&&sel.t!=='ask'&&sel.id===t.id,t.t,desc,
          workMeta(t).model,t.id);
      }
    }
    if(seg==='mine' && asks.length){
      rows+=sl(mine.length?'그 밖의 확인':'확인 요청').replace('</p>',askAllB(asks)+'</p>');
      for(const a of asks){
        const key='ask:'+a.id, current=sel?.t==='ask'&&String(sel.id)===String(a.id);
        const result=byRef.get(key);
        rows+=result?turnRow(result,key,a.job?.title,a.title,current):
          inboxRow(key,current,a.title||'확인',a.say||a.why||'');
      }
    }
    if(seg==='mine'&&cards.length)rows+=sl('메시지')+cards.map(inboxMessageHTML).join('');
    rows+=mcRows(seg);
    if(history.length){
      rows+=sl('최근 끝난 일');
      for(const d of history){
        const when=[d.day,d.at].filter(Boolean).join(' ');
        rows+=inboxRow('job:'+d.id,top?.t==='done'&&top.id==='job:'+d.id,
          d.title||'끝난 일',d.summary,'<span class="ib-meta">'+esc(when)+'</span>');
      }
    }
  }
  if(!rows){
    const [title,sub]=seg==='mine'?['지금 내 차례인 일이 없어요','확인이 필요한 요청이 오면 여기에 표시돼요']:
      seg==='new'?['아직 끝난 일이 없어요','작업이 끝나면 여기에서 결과를 볼 수 있어요']:
      ['새 소식이 없어요','보고와 일정 알림이 여기에 모여요'];
    rows='<div class="inbox-empty"><span aria-hidden="true">'+ic('bell')+'</span><b>'+title+'</b><p>'+sub+'</p></div>';
  }
  const action=seg==='new'?seenAllB(news.length):'';
  const firstMessage=seg==='report'?reports[0]:seg==='mine'?cards[0]:null;
  const row=(seg==='mine'?mine:seg==='new'?news:[])[0];
  const ask=seg==='mine'&&!row?asks[0]:null;
  const latest=!row&&history[0];
  const linked=seg==='mine'&&byRef.get(row?.t.need?.ref||(ask&&'ask:'+ask.id));
  const preview=linked?{title:linked.title||row?.t.t||'결과',detail:esc(linked.summary)+'<strong>내 차례</strong>'+esc(turnPrompt(linked,row?.t.ask||ask?.title))}:
    row?{title:row.t.t,detail:esc(row.t.ask||row.t.raw?.end?.head||row.t.now||'')}:
    latest?{title:latest.title||'끝난 일',detail:esc(latest.summary)}:
    ask?{title:ask.title||'확인',detail:esc(ask.say||ask.why||'')}:firstMessage?inboxCopy(firstMessage.m):null;
  const jump=row?'data-act="pick" data-v="ib:'+esc(row.t.id)+'"':
    latest?'data-act="dopen" data-id="'+esc(latest.id)+'"':
    ask?'data-act="pick" data-v="ask:'+esc(ask.id)+'"':firstMessage?'data-act="ib:preview" data-id="'+esc(firstMessage.m.id)+'"':'';
  const caption=latest?'최근 끝난 일':labels.find(x=>x[0]===seg)[1];
  const openLabel=seg==='new'?'결과 열기':row?'대화 열기':ask?'요청 열기':'알림 열기';
  const resultButton=linked?'<button data-act="dopen" data-id="'+linked.id+'">결과 보기</button> ':'';
  const reader=preview?'<aside class="ib-preview"><small>'+caption+'</small><h2>'+esc(preview.title)+'</h2><div class="ib-body">'+preview.detail+'</div>'+resultButton+'<button '+jump+'>'+openLabel+'</button></aside>':'';
  return '<div class="pg inbox'+(reader?' ib-split':'')+'" data-seg="'+seg+'"><div class="ib-toolbar">'+
    '<header class="ib-head"><h1>알림</h1>'+action+'</header>'+head+
    '</div><div class="bd"><div class="lpad" role="tabpanel" aria-label="'+labels.find(x=>x[0]===seg)[1]+'">'+rows+'</div></div>'+reader+'</div>';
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
  const target=value.startsWith('job:')?'data-act="dopen" data-id="'+esc(value.slice(4))+'"':'data-act="pick"';
  return '<button class="row ib-pick'+(active?' cur':'')+'" '+target+' data-v="'+esc(value)+'"'+
    (tid?' data-tid="'+tid+'"':'')+(active?' aria-current="true"':'')+'>'+
    '<span class="ib-mark" aria-hidden="true"></span><span class="ib-label"><b>'+esc(title)+'</b>'+
    (desc&&desc!==title?'<span>'+esc(desc)+'</span>':'')+model+'</span>'+ic('chev')+'</button>';
}

// Text from a card is never treated as HTML, a command or an arbitrary destination.
function inboxCopy(m){
  const c=m.card||{}, list=v=>Array.isArray(v)?v:[], text=v=>['string','number'].includes(typeof v)?String(v).trim():'';
  const lines=text(m.text).split(/\r?\n/);
  const title=text(c.title)||lines[0]||'알림';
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

const inboxSending=new Set(), inboxMarking=new Set();
function inboxMessageHTML(item){
  const {m,key,stamp,todo,suggest}=item, id=+m.id;
  const {title,detail}=inboxCopy(m);
  const name=todo?'확인할 것':suggest?'찾아 둔 것':(D.agents||[]).find(a=>a.id===m.agent)?.label||m.agent||'plop';
  const busy=inboxSending.has(id);
  const time=item.kind==='report'?stamp.slice(11,16):stamp.slice(5,16);
  const actions=[];
  if(m.waiting){
    for(const [i,opt] of m.options.entries()){
      actions.push('<button data-act="ib:reply" data-id="'+id+'" data-i="'+i+'" data-option="'+esc(opt)+'">'+esc(opt)+'</button>');
    }
    actions.push('<div class="ib-input"><input type="text" autocomplete="off" data-in="inbox:'+id+'" placeholder="답장 쓰기" aria-label="'+esc(title)+' 답장"><button data-act="ib:reply" data-id="'+id+'">보내기</button></div>');
  }else if(item.kind==='mine'){
    actions.push('<button data-act="ib:dismiss" data-id="'+id+'">확인했어요</button>');
  }else if(suggest||todo){
    actions.push('<button data-act="ib:visit" data-id="'+id+'">'+(suggest?'제안 보기':'오늘 열기')+'</button>');
  }
  const toggle=!!detail||!!actions.length;
  const label='<span class="ib-label"><span class="ib-meta"><span>'+esc(name)+'</span><time>'+esc(time)+'</time></span><b>'+esc(title)+'</b></span>';
  const data=' data-act="ib:open" data-id="'+id+'"';
  const readState='<span class="ib-sr">읽지 않음</span>';
  const inner='<span class="ib-mark" aria-hidden="true"></span>'+readState+label+(toggle?ic('chev'):'');
  return '<article class="ib-message" data-unread="false" data-key="'+esc(key)+'">'+
    '<button class="ib-toggle"'+data+(toggle?' aria-controls="ib-detail-'+id+'" aria-expanded="false"':'')+'>'+inner+'</button>'+
    (toggle?'<div class="ib-reveal" id="ib-detail-'+id+'" inert><div><div class="ib-body" data-title="'+esc(title)+'">'+detail+
      (actions.length?'<fieldset aria-label="응답"'+(busy?' disabled':'')+'>'+actions.join('')+'</fieldset>':'')+
      (busy?'<span role="status">전송 중…</span>':'')+'</div></div></div>':'')+'</article>';
}

// The read ledger is separate from replying, acknowledging an alert or opening
// the actual job. Apply only the keys we sent. An earlier HTTP response must
// never undo a newer read/unread event delivered to this tab over the stream.
async function inboxMark(item){
  if(!live||!D.notifSeen||!item||inboxRead(item)||inboxMarking.has(item.key))return;
  const key=item.key, ask=key.startsWith('ask:'), revision=D.ibStreamRevision||0;
  const body=ask?{keys:[key],asks:[+key.slice(4)]}:{keys:[key],opened:{[key]:item.stamp}};
  inboxMarking.add(key);
  try{
    const receipt=await post('/notif/seen',body);
    if(!receipt?.ok||!inboxRead(item,receipt))throw Error('read');
    // Merge simultaneous opens on other keys. A stream update invalidates
    // only the older in-flight receipts, never the visible selection.
    if(revision!==(D.ibStreamRevision||0))return;
    const current=D.notifSeen;
    const next={...current,unread:(current.unread||[]).filter(k=>k!==key)};
    if(ask)next.asks=[...new Set([...(current.asks||[]),+key.slice(4)])];
    else next.opened={...current.opened,[key]:receipt.opened?.[key]||item.stamp};
    D.notifSeen=next;
    D.notifSig=null;
    inboxDecorate();
  }catch(_){
    if(S.page==='inbox'&&!inboxRead(item))wToast('읽음 상태를 저장하지 못했어요', '다시 시도',()=>inboxMark(item));
  }finally{inboxMarking.delete(key)}
}
function inboxPicked(d,button){
  S.inboxAuto=false; S.inboxUI.back=button.dataset.v;
  if(d.t==='ask')return void inboxMark({key:'ask:'+d.id});
  const {t,d:job,jid}=doneOf(d.id);
  const ref=t?.raw?.need?.ref;
  if(/^ask:[1-9]\d*$/.test(ref))return void inboxMark({key:ref});
  if(d.t==='done'&&jid && job?.day && job.at){
    inboxMark({key:'done:'+jid,stamp:job.day+' '+job.at.slice(0,5)+':00'});
  }else if(t?.raw?.updated){
    const at=new Date(t.raw.updated*1000);
    if(Number.isFinite(at.getTime()))inboxMark({key:'thread:'+d.id,stamp:dayKey(at)+' '+at.toTimeString().slice(0,8)});
  }
}
function inboxCard(id){
  return inboxMessages().cards.find(x=>+x.m.id===+id)?.m;
}
async function inboxReply(id,choice){
  id=+id;
  const m=inboxCard(id), key='inbox:'+id;
  if(!m?.waiting||inboxSending.has(id)||composerOffline())return;
  const text=(DRAFT[key]||'').trim();
  if(choice==null&&!text)return;
  if(choice!=null && m.options[choice.i]!==choice.option)return;
  inboxSending.add(id);renderMain();
  try{
    const ok=await msgReply(m,choice==null?null:+choice.i,text,false);
    if(ok)delete DRAFT[key];
  }finally{inboxSending.delete(id);render(false)}
}
async function inboxDismiss(id){
  const m=inboxCard(id);
  if(!m||m.waiting||inboxSending.has(id)||composerOffline())return;
  inboxSending.add(id);renderMain();
  try{
    const r=await post('/msg/'+id+'/read',{});
    if(!r?.ok)throw Error('read');
    const cur=D.msgs.find(x=>+x.id===id);
    if(cur&&!cur.waiting){cur.unread=false;D.ibMsgRev=(D.ibMsgRev||0)+1}
  }catch(_){ wToast('확인하지 못했어요. 다시 시도해 주세요.') }
  finally{inboxSending.delete(id);render(false)}
}
function inboxAction(button){
  const id=+button.dataset.id, list=inboxMessages();
  const item=[...list.cards,...list.reports].find(x=>+x.m.id===id);
  if(!item||item.kind!==S.inSeg)return;
  S.inboxAuto=false;
  switch(button.dataset.act){
    case 'ib:preview':{
      const target=button.closest('.inbox').querySelector('.ib-toggle[data-id="'+id+'"]');
      if(target){target.focus({preventScroll:true});target.click()}
      break;
    }
    case 'ib:open':{
      const detail=button.nextElementSibling, expanded=S.inboxUI.open;
      if(detail && expanded.delete(id)){
        button.setAttribute('aria-expanded','false');detail.inert=true;
      }else{
        if(detail){
          const list=button.closest('.inbox');
          if(list.clientWidth>=804){
            for(const el of list.querySelectorAll('.ib-toggle[aria-expanded=true]')){
              expanded.delete(+el.dataset.id);
              el.setAttribute('aria-expanded','false');
              el.nextElementSibling.inert=true;
            }
          }
          expanded.add(id);button.setAttribute('aria-expanded','true');detail.inert=false}
        inboxMark(item);
      }
      break;
    }
    case 'ib:visit':
      if(item.todo)go('today');
      else if(item.suggest){S.memoSeg='sug';go('memo')}
      break;
    case 'ib:reply':inboxReply(id,button.dataset.i==null?null:button.dataset);break;
    case 'ib:dismiss':inboxDismiss(id);break;
  }
}

// Compact detail views temporarily remove the list. Keep one reading position
// per tab, even when other devices add messages at the top of the list.
function inboxCapture(pane){
  const list=pane.querySelector('.inbox'), ui=S.inboxUI;
  if(!list||!ui)return;
  const bd=list.querySelector('.bd'), y=bd.scrollTop;
  const bounds=bd.getBoundingClientRect();
  const anchor=y>0&&[...list.querySelectorAll('.ib-message,.ib-pick')].find(el=>el.getBoundingClientRect().bottom>bounds.top);
  ui.positions[list.dataset.seg]={y,key:anchor&&(anchor.dataset.key||anchor.dataset.v),dy:anchor&&anchor.getBoundingClientRect().top-bounds.top};
  const el=SR.activeElement;
  if(list.contains(el)&&el.matches('button[data-act]'))ui.focus=[el.dataset.act,el.dataset.v,el.dataset.id,el.dataset.i];
}
function inboxRestore(pane){
  const list=pane.querySelector('.inbox'), ui=S.inboxUI;
  if(!list||!ui)return;
  const pos=ui.positions[list.dataset.seg], bd=list.querySelector('.bd');
  const anchor=pos?.key&&[...list.querySelectorAll('.ib-message,.ib-pick')].find(el=>(el.dataset.key||el.dataset.v)===pos.key);
  bd.scrollTop=anchor?bd.scrollTop+anchor.getBoundingClientRect().top-bd.getBoundingClientRect().top-pos.dy:pos?.y||0;
  const returning=ui.back&&!S.stack.length;
  const target=returning?['pick',ui.back]:ui.focus;
  if(returning)ui.back=null;
  ui.focus=null;
  if(!target||SR.activeElement)return;
  const [act,v,id,i]=target;
  const hit=[...list.querySelectorAll('button[data-act]')].find(b=>b.dataset.act===act&&b.dataset.v===v&&b.dataset.id===id&&b.dataset.i===i);
  (hit||list.querySelector('.ut [aria-selected=true]'))?.focus({preventScroll:true});
}
function inboxSegment(seg){
  if(!['mine','new','report'].includes(seg))return;
  S.navRevision=(S.navRevision||0)+1;
  S.inboxAuto=false; S.inSeg=seg; S.sel.inbox=''; S.stack=[]; S.narBase=false; S.inboxUI.back=null;
  renderMain();lgFor();
  $('#mn .pane:not([data-gone]) .inbox .ut [aria-selected=true]')?.focus({preventScroll:true});
}
function inboxKey(e,el){
  if(S.page!=='inbox'||e.metaKey||e.ctrlKey||e.altKey||e.shiftKey||typing()||$('#ctx'))return false;
  const list=$('#mn .pane:not([data-gone]) .inbox');
  if(!list || (!list.contains(el) && (el||S.stack.length)))return false;
  const tab=el?.matches('[data-act=iseg]'), key=e.key;
  if(tab&&['ArrowRight','ArrowLeft','Home','End'].includes(key)){
    const tabs=[...list.querySelectorAll('[data-act=iseg]')];
    const index=key==='Home'?0:key==='End'?tabs.length-1:(tabs.indexOf(el)+(key==='ArrowRight'?1:-1)+tabs.length)%tabs.length;
    inboxSegment(tabs[index].dataset.v);
    return true;
  }
  if(key==='Escape'&&el?.closest('.ib-message')){
    const toggle=el.closest('.ib-message').querySelector('[aria-expanded=true]');
    if(toggle){toggle.click();toggle.focus();return true}
  }
  if(!['ArrowDown','ArrowUp','j','k'].includes(key))return false;
  const rows=[...list.querySelectorAll('.ib-result,.ib-pick,button.ib-toggle,.ib-held')];
  const cur=el?.closest('.ib-message')?.querySelector('.ib-toggle')||el;
  const next=rows[rows.indexOf(cur)+(['ArrowDown','j'].includes(key)?1:-1)]||list.querySelector('.ut [aria-selected=true]');
  next.focus({preventScroll:true});next.scrollIntoView({block:'nearest'});
  return true;
}

// Read changes and expansion must not replace the node during a transition
// or interrupt the Korean input method while a reply is being composed.
function inboxDecorate(){
  if(S.page!=='inbox')return;
  const list=$('#mn .pane:not([data-gone]) .inbox');
  if(!list)return;
  const {reports,cards}=inboxMessages();
  const byKey=new Map([...reports,...cards].map(item=>[item.key,item]));
  const count=reports.filter(item=>!inboxRead(item)).length;
  const tab=list.querySelector('[data-v=report]');
  if(!tab)return;
  if(!count)tab.querySelector('small')?.remove();
  else{
    let mark=tab.querySelector('small');
    if(!mark){mark=doc.createElement('small');tab.appendChild(mark)}
    if(mark.textContent!==String(count))mark.textContent=count;
  }
  const wide=list.clientWidth>=804;
  const latest=wide?[...S.inboxUI.open].reverse().find(id=>list.querySelector('.ib-toggle[data-id="'+id+'"]')):null;
  for(const article of list.querySelectorAll('.ib-message')){
    const item=byKey.get(article.dataset.key);
    if(!item)continue;
    const read=inboxRead(item), open=wide?latest===+item.m.id:S.inboxUI.open.has(+item.m.id);
    const button=article.querySelector('.ib-toggle'), detail=button.nextElementSibling;
    if(article.dataset.unread!==String(!read))article.dataset.unread=String(!read);
    if(detail){
      if(button.getAttribute('aria-expanded')!==String(open))button.setAttribute('aria-expanded',open);
      if(detail.inert===open)detail.inert=!open;
    }else if(button.disabled!==read)button.disabled=read;
  }
}
function inboxVisit(id){
  const {reports,cards}=inboxMessages();
  const item=[...reports,...cards].find(x=>x.m.id===String(id));
  go('inbox',item?.kind);
  if(!item){ wToast('이 알림은 목록에 없어요');return }
  const el=$('#mn .pane:not([data-gone]) .inbox .ib-toggle[data-id="'+Number(id)+'"]');
  if(!el)return;
  el.focus({preventScroll:true});
  el.scrollIntoView({block:'center'});
  if(el.getAttribute('aria-expanded')!=='true')el.click();
}
