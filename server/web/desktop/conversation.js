const roomEvents=()=>asList(X.room?.items);
const timeline=()=>asList(X.log?.items);
async function readConversation(fresh=false){
 const key=currentKey(),seq=++X.contentSeq;
 contentRequest?.abort();contentRequest=new AbortController();
 try{
  const data=X.thread?await jget('/threads/'+X.thread+'?steps=3&cards=3',contentRequest.signal):
   X.project?await jget(roomPath(X.project)+'/room?desktop=1&cards=1&names=1&limit='+X.limit,contentRequest.signal):null;
  if(key!==currentKey()||seq!==X.contentSeq||!X.on)return;
  if(data&&!Array.isArray(data.items))throw Error('room');
  if(X.thread)X.log=data;else X.room=data;
  X.readSeq=seq;X.loadError=''
 }catch(e){
  if(e.name==='AbortError'||seq!==X.contentSeq)return;
  X.loadError='대화를 불러오지 못했어요'
 }
 if(seq===X.contentSeq){X.loading=false; renderConversation(fresh);readBeside()}
}
/* ref: 이 말을 가리키는 것({talk|ask: 번호}). 있으면 그 말에서 다시 하거나 갈라 볼 수 있다 */
function myLine(text,at,ref,marks,kept,pending=false){
 if(!text && !kept?.pics?.length && !kept?.videos?.length && !kept?.att)return '';
 const identity=kept?.talk??kept?.id??'',job=kept?.from_job??kept?.job??'';
 const source=pending?' data-sending="1"':kept?` data-talk="${esc(String(identity))}" data-job="${esc(String(job))}" data-entry="${esc(String(kept.entry??''))}" data-at="${esc(String(at??''))}"`:'';
 const again=ref?`<span class="again">${icon('redo','고쳐서 다시 하기','pen',ref)}</span>`:'';
 return `<div class="message user">${again}<div${source} title="${hm(at)}">${marks?.length?plopMark.line(marks):kept?.parts||kept?.pics||kept?.videos||kept?.att?tkMineHtml({...kept,text}):esc(text)}</div></div>`
}
/* 전송 확인 직후에도 이전 목록이 올 수 있어 새 말이 기록에 들어오면 임시 말풍선을 거둔다.
   고쳐서 다시 하는 말(ref)이면 그 말부터 뒤를 가린다. */
const sayings=new Map();
function observeSend(pane,key,s,beside=false){
 if(!pane||!s)return;
 const identify=n=>[n.dataset.talk,n.dataset.job,n.dataset.entry,n.dataset.at].join('/');
 const known=new Set(qa('.message.user>[data-talk]',pane).map(identify));
 const current=()=>X.on && (beside ? inRoom() && !X.deep && 't'+X.beside===key : key===currentKey()&&!isHome());
 sendTok.begin(pane,s,s.text,{
  source:q(beside?'#beside-dock [data-do=beside-send]':'#composer [data-do=send]'),
  current, jump:beside?null:q('#reading .jump'),dock:q(beside?'#beside-dock':'#dock'),
  visit:()=>{if(!beside){X.ended=false;X.positions.delete(key)}},
  find:()=>{
   const pending=q('.message.user>[data-sending]',pane);
   const list=qa('.message.user>[data-talk]',pane);
   const hit=list.findLast(n=>s.mid!=null&&n.dataset.talk===String(s.mid)) ||
    list.findLast(n=>n.dataset.job && s.jobs?.includes(+n.dataset.job)) ||
    list.findLast(n=>s.entry!=null && n.dataset.entry===String(s.entry));
   if(hit||s.mid!=null)return hit||pending;
   return pending||list.findLast(n=>!known.has(identify(n)) && n.textContent.trim()===s.text.trim());
  }
 });
 s.pane=pane;
}
function recordSend(s,reply,seq){
 if(!s)return;
 s.got=seq;
 // 직접 쓴 답(picked=null)도 답 카드로 표시되므로 별도 말풍선을 기다리지 않는다.
 s.until=reply&&!s.ref&&reply.picked===undefined?Date.now()+20000:0;
 s.mid=reply?.talk?.id??reply?.route?.me_id;
 s.entry=reply?.entry;
 s.jobs=asList(reply?.parts).map(p=>p?.id).filter(Number.isSafeInteger);
 if(s.pane)sendTok.confirm(s.pane,s);
}
const saidTimes=text=>(X.thread?timeline().filter(r=>r.who==='me'):roomEvents().filter(e=>e.k==='me')).filter(r=>r.text===text).length;
function sayNow(d,key,text,{ref=null,to='',show=true,marks=null}={}){
 const typed=marks?'':d.text;if(!marks)d.text='';   // 적어 둔 글(keepText)은 받았다는 답이 온 다음에 지운다
 if(show&&!isHome())sayings.set(key,{text,to,ref,marks,at:Date.now()/1000,n:ref?Infinity:saidTimes(text),got:Infinity});
 if(key===currentKey()){
  loadDraft();renderConversation(false,true);q('#log').scrollTop=q('#log').scrollHeight;followEnd();
  if(show&&!isHome())observeSend(q('#log'),key,sayings.get(key));
 }
 return ()=>{
  const s=sayings.get(key);if(s?.pane)sendTok.cancel(s.pane,s);
  sayings.delete(key);d.text=[typed,d.text].filter(Boolean).join('\n');keepText(key);
  if(key===currentKey()){loadDraft();renderConversation(false,true)}
 }
}
const received=(key,reply)=>recordSend(sayings.get(key),reply,X.contentSeq);
function sayingHere(){
 return sayingFor(currentKey(),X.thread?timeline():roomEvents(),X.readSeq)
}
/* 본문과 옆 창에서 같은 기준으로 보낸 말을 찾는다. */
function sayingFor(key,rows,read=0){
 const s=sayings.get(key);
 if(!s)return;
 const mine=rows.filter(r=>r.who==='me'||r.k==='me');
 const listed=mine.some(r=>s.mid!=null&&(r.talk??r.id)===s.mid ||
   s.entry!=null&&r.entry===s.entry ||
   s.jobs?.some(id=>id===r.from_job||id===r.job||r.jobs?.includes(id))) ||
   mine.filter(r=>r.text===s.text).length>s.n;
 if(read>s.got&&(listed||Date.now()>=s.until))sayings.delete(key);
 else if(listed)return;
 return sayings.get(key)
}
const sayingLine=s=>s?(s.to?`<p class="asked">${rtReplyTo(s.to)}</p>`:'')+myLine(s.text,s.at,null,s.marks,null,true):'';
/* 고른 내 말을 작성칸에 놓는다. 보낼 때 비로소 되돌리거나(edit) 새 스레드로 간다(fork). 그만두면 쓰던 글로 돌아온다 */
const lineRef=r=>r.from_job?{ask:r.from_job}:r.id?{talk:r.id}:null;
const sameLine=(r,ref)=>{const at=r.who==='me'&&lineRef(r);return !!at&&Object.entries(at).every(([a,v])=>v===ref[a])};
function redo(ref){
 const d=draft(),items=timeline(),n=items.findIndex(r=>sameLine(r,ref)),r=items[n];if(!r)return;
 /* 이 말로 고친 앞 일의 결과는 이 말 아래에 있어도 되돌리지 않는다. 일은 그 일을 맡긴 말과 몇 초 사이에 생긴다(born) */
 const before=new Set(items.slice(0,n).map(x=>x.job||x.from_job)),after=items.slice(n+1).filter(x=>(x.kind==='result'||x.kind==='step')&&!before.has(x.job)&&!(x.born<r.at-5));
 d.redo={k:'edit',ref,job:r.from_job||after[0]?.job||0,n:new Set(after.map(x=>x.job)).size,was:d.redo?d.redo.was:d.text};
 d.text=r.text;loadDraft();const el=q('#entry');el.focus();el.setSelectionRange(el.value.length,el.value.length)
}
function redoOff(){const d=draft();if(!d.redo)return;d.text=d.redo.was;d.redo=null;loadDraft();q('#entry').focus()}
const redoSay=v=>v.k==='fork'?'새 스레드에서 해 봐요':v.n?'여기부터 다시 해요. 뒤의 결과는 되돌려요':'여기부터 다시 해요';
function plopLine(text,at,waiting=false,a='',model='',media=[],blocks=null,lead=null){
 media=richRest(media,blocks);
 if(!text&&!waiting&&!media.length)return '';
 const detail=[a&&(AIN[aiK(a)]||a),model,hm(at)].filter(Boolean).join(' · ');
 const answer=(text?`<div class="answer${lead?' has-lead':''}"${blocks?` data-rich="${esc(JSON.stringify(blocks))}"`:''}>${esc(text)}</div>`:'')+(media.length?`<div class="with-answer" data-k="${esc(JSON.stringify(media))}"></div>`:'');
 const state=waiting?mark(typeof waiting==='string'?waiting:'run'):'';
 return `<div class="message response"${detail?` title="${esc(detail)}"`:''}>${answer}${state}</div>`
}
/* 답의 글을 꾸미고, 딸린 사진과 파일을 그 아래에 놓는다. _said 는 꾸미기 전의 글: 그대로면 다시 만들지 않는다(core.js 의 morph) */
function dressAnswers(root){
 for(const a of qa('.answer',root)){const rich=a.dataset.rich||'';if(a._said!=null&&(a._rich||'')===rich)continue;const v=a._said??a.textContent;a._said=v;a._rich=rich;try{rich?dressRich(a,JSON.parse(rich)):wordsInto(a,v)}catch{a.textContent=v}}
 for(const a of qa('.with-answer,.sent-with',root)){if(a._said!=null)continue;a._said='';const kept=JSON.parse(a.dataset.k);mediaLook();if(a.matches('.sent-with'))a.append(tkStrip(kept));else putMedia(a,kept)}
}
const mediaLook=()=>{const look=q('#media-style');if(!look.textContent)look.textContent=doc.getElementById('mediaout-css').textContent};   // 이 모양은 쪽의 맨 끝에 있어, 틀을 지을 때는 아직 없기도 하다
const dressRich=(el,blocks)=>{mediaLook();richInto(el,blocks)};
const wordsInto=(el,text)=>{mediaLook();mdInto(el,text)};
const putMedia=(el,list)=>{
 const box=mediaListEl(list,{compact:true});if(!box)return;
 mediaLook();
 el.append(box)
};
function workRows(lines,entry=0,results=[],total=lines.length){
 const mapped=lines.map((l,i)=>{
  const r=results.find(r=>r.line===l.id)||{}, t=item(l.id),title=t?.title||l.title;
  const phase=t&&(!r.job||r.job===t.job)?t.phase:statusOf(r.status||l.state);
  const hint=r.text||(r.status==='failed'?'실패':r.status==='canceled'?'취소됨':t?.sub)||r.request||'';
  return `<div class="work-row">${btn('thread',title+' 대화 열기',`<span class="grow"><b class="truncate">${t?displayName(t):esc(title)}</b>${hint?`<span class="truncate muted">${esc(hint)}</span>`:''}</span>${sign(phase)}`,'work'+tone(phase), {id:l.id,focus:'work'+entry+'-'+i})}
    ${icon('look',title+' 옆에서 보기','side',{id:l.id,job:r.job||t?.job||0},X.job&&(r.job||t?.job)===X.job?'chosen':'')}</div>`
 }).join('');
 const {summary,combine}=resultCounts(results);
 const head=entry&&total>1&&results.length>0?`<div class="receipt">${btn('receipt','요청 #'+entry+' 세부 내용, '+summary,`<span>${esc(summary)}</span>${ic('fwd')}`,'text',{entry})}
  <div class="grow"></div>${combine?btn('combine','결과 모아 묻기',ic('gather')+'결과 모아 묻기','text',{entry}):''}</div>`:'';
 return mapped||head?`<div class="worklist">${head}${mapped}</div>`:''
}
/* 프로젝트 대화. 스레드가 끝나거나 막히거나 물으면 plop 이 여기서 말로 전한다. 맡긴 줄에는 아직 전하지 않은 스레드만 남는다 */
const BUNCH=600;   // 이만큼(초) 사이에 끝난 것은 한 번에 전한다
const reportHead=(e,reply=true,state='')=>`<div class="heard-from">${btn('thread',(e.title||'스레드')+' 열기',ic('room')+`<span class="truncate">${esc(e.title)}</span>`,'',{id:e.line})}${state||`<time>${hm(e.at)}</time>`}<span class="grow"></span>${reply?icon('answer-to',(e.title||'스레드')+'에 답장','answer',{id:e.line}):''}${icon('look',(e.title||'스레드')+' 옆에서 보기','side',{id:e.line,job:e.job},(inRoom()?X.beside===e.line:X.job===e.job)?'chosen':'')}</div>`;
const doneCard=e=>({kind:'result',...e.card,round:e.round||1,job:e.job,line:e.line,failed:!e.ok,head:e.card?.head||e.text||(e.ok?'끝났어요':'멈췄어요')});
function reported(list,turns){
 const many=list.length>1,bad=list.filter(e=>!e.ok).length;
 const lead=many?`<p class="heard-lead">${bad===list.length?`스레드 ${bad}개가 멈췄어요`:`스레드 ${list.length-bad}개가 끝났어요`}${bad&&bad<list.length?`. ${bad}개는 멈췄어요`:''}</p>`:'';
 return `<section class="heard" data-focus="report:${list[0].job}:${list[0].round||1}">${lead}${list.map(e=>`<article>${reportHead(e)}${resultCard.report(doneCard(e),turns)}</article>`).join('')}</section>`
}
const askedIn=(x,e)=>`<section class="heard" id="turn-${esc(x.card.ref)}" data-turn data-focus="report:${esc(x.card.ref)}"><article>${x.id?reportHead(e,false):''}${turnCard.told(x)}</article></section>`;
/* 이 프로젝트에서 답을 기다리는 카드. 물은 자리에 놓이고, 대화에 없는 것은 맨 아래에 */
const roomTurns=()=>X.project&&!X.thread?turnsHere():[];
function roomBody(){
 const events=roomEvents(),turns=roomTurns(),told=(id,at)=>events.some(e=>e.k==='done'&&e.line===id&&e.at>=at),asking=new Set(turns.map(x=>x.id)),put=new Set();
 /* 답하거나 답장한 스레드가 하는 중이면 그 아래에 이름과 고리만 */
 const doing=(id,title,at)=>statusOf(item(id)?.phase||'')==='run'&&!told(id,at)?`<div class="heard">${reportHead({line:id,title,job:item(id).job},false,mark('run'))}</div>`:'';
 let body='',bunch=[];
 const flush=()=>{if(bunch.length)body+=reported(bunch,turns);bunch=[]};
 for(const e of events){
  if(e.k==='done'){
   if(bunch.length&&(e.at-bunch.at(-1).at>BUNCH||bunch.some(b=>b.line===e.line)))flush();
   /* 고르는 중인 시안은 결과 카드에서 주소로 구분한다. 함께 만든 파일은 그대로 전한다. */
   bunch.push(e);continue
  }
  if(e.k==='start'||e.k==='step')continue;
  flush();
  if(e.k==='me')body+=(e.to?.title?`<p class="asked">${rtReplyTo(e.to.title)}</p>`:'')+myLine(e.text,e.at,null,e.marks,e)+(e.to?doing(e.to.id,e.to.title,e.at):'');
  if(e.k==='reply'){const line=plopLine(richText(e),e.at,e.wait,'','',normMedia(e.media),e.wait?null:richBlocks(e),e.lead)+(e.failed?'<p class="error">답을 마치지 못했어요</p>':'');body+=e.to&&line?`<section class="heard">${reportHead({line:e.to.id,title:e.to.title,at:e.at})}${line}</section>`:line}
  if(e.k==='sent'){
   const all=asList(e.results),wait=asList(e.lines).filter(l=>!asking.has(l.id)&&!told(l.id,e.at));
   body+=workRows(wait,e.entry,all,asList(e.lines).length)
  }
  if(e.k==='ask'){
   const x=turns.find(x=>x.card.ref==='ask:'+e.id);
   if(x){put.add(x.card.ref);body+=askedIn(x,e)}
   else if(e.state==='answered'&&e.chose){const run=statusOf(item(e.line)?.phase||'')==='run'&&!told(e.line,e.at);body+=`<section class="heard"><article>${reportHead(e,false,run?mark('run'):'')}${turnCard.chosen(e.what,e.pick,e.draft_choice)}</article></section>`}
   else if(e.state==='answered'&&e.pick)body+=`<p class="asked">${esc(e.what)}</p>`+myLine(e.pick,e.at)+doing(e.line,e.title,e.at)
  }
 }
 flush();
 for(const x of turns)if(!put.has(x.card.ref))body+=askedIn(x,{line:x.id,title:x.title,job:x.card.job||0,at:item(x.id)?.updated});
 return (X.room?.more&&X.limit<200?textBtn('earlier','이전 내용 보기','earlier'):'')+body+sayingLine(sayingHere())
}
function generalBody(){
 return asList(D.talk).map(m=>{
  if(m.role==='me')return myLine(m.text||m.att,m.at,null,null,m);
  return plopLine(richText(m),m.at,m.done===false&&!m.failed,m.ai,m.model,normMedia(m.media,m.extra),m.lead?null:m.blocks,m.lead)+(m.failed?'<p class="error">답을 마치지 못했어요</p>':'')
 }).join('')+sayingLine(sayingHere())
}
/* 스레드에는 내 말과 그 아래 결과 카드 하나(onecard.py 가 다시 놓은 차례 그대로) */
function threadBody(id=X.thread,rows=timeline(),now=sayingHere()){
 const asked=item(id)?.need?.text;   // 지금 묻고 있는 카드의 말은 대화에 또 적지 않는다
 const all=rows,cut=now?.ref?all.findIndex(r=>sameLine(r,now.ref)):-1;
 return (cut<0?all:all.slice(0,cut)).map((r,i,all)=>{
  if(asked&&r.text===asked&&r.who!=='me'&&i===all.length-1)return '';
  if(r.relocated?.thread){const to=r.relocated.thread,next=all[i+1];   // 바로 뒤의 줄이 왜, 어디로 갔는지 말하면 그 줄만 둔다
   return next?.kind==='moved'&&next.to?.id===to?'':btn('thread',(r.relocated.title||'이동한 스레드')+' 열기',rtSay(r.lead?.say||`[${r.relocated.title||'이동한 스레드'}](plop:thread/0)`),'relay',{id:to})}
  if(r.kind==='moved'){const said=r.text||`'${r.to?.title||'다른'}' 스레드로 옮겼어요`;   // 왜 옮겼는지와 누르면 될 일
   return r.to?.id?btn('moved',said,r.lead?rtSay(r.lead.say):esc(said),'relay',{id:r.to.id}):''}
  if(r.kind==='step')return resultCard.step(r);
  if(r.kind==='result')return resultCard.html(r);
  if(r.kind==='answer'&&r.chose)return `<div class="heard">${turnCard.chosen(r.q,r.chose,r.draft_choice)}</div>`;
  if(r.kind==='answer')return r.pick?(r.q?`<p class="asked">${esc(r.q)}</p>`:'')+myLine(r.pick,r.at):'';
  if(r.who==='me')return myLine(r.text,r.at,r.marks||id!==X.thread?null:lineRef(r),r.marks,r);
  return plopLine(richText(r),r.at,r.done===false&&!r.failed,r.ai,r.model,normMedia(r.media),richBlocks(r),r.lead)+(r.failed?'<p class="error">답을 마치지 못했어요</p>':'')
 }).join('')+sayingLine(now)
}
/* keep: 카드 안을 펼친 것뿐이라 보던 자리를 그대로 둔다 */
function renderConversation(fresh=false,keep=false){
 const container=q('#log'),inner=q('#messages'),k=currentKey(),r=rowsHere(),t=item(X.thread);
 const opened=!X.loading&&!X.shown;X.shown=!X.loading;   // 막 연 대화가 처음 그려지는 때
 if(fresh||opened){X.held=null;foldRoom.drop(inner)}
 const anchor=!fresh&&!opened&&saveAnchor();
 if(keep&&anchor)anchor.bottom=false;
 if(X.thread&&!X.loading)news.read(timeline(),opened,opened&&X.positions.get(k)?.half);
 const head=`<div class="chathead${t?' told':''}"><div class="grow">
   <div class="headline"><h1>${esc(currentTitle())}</h1></div>
   ${t?'':`<div class="headsub">${summary(r)}</div>`}</div>
   ${X.project&&!t?btn('project-note','프로젝트 메모',ic('note')+'<span>프로젝트 메모</span>','text'):''}</div>`;
 let body=X.thread?threadBody(X.thread,timeline().filter(r=>r.kind!=='step'||r.s==='d')):X.project?roomBody():generalBody();
 if(X.loadError)body+=empty(X.loadError,'',textBtn('reload','다시 불러오기'));
 else if(X.loading)body=loadable();
 else if(!X.project&&!X.thread&&!body){
  body=`<h2>${r.some(t=>t.phase==='me')?'내 차례':'최근 대화'}</h2>`+workRows((r.some(t=>t.phase==='me')?r.filter(t=>t.phase==='me'):r).slice(0,10));
  if(!r.length)body=textBtn('new-project','새 프로젝트','primary')
 }else if(!body){
  body=!t&&r.length?workRows(r.slice(0,12)):t?'':textBtn('new','새 스레드','primary')
 }
 if(t&&!X.loading)body+=turnCard.cards(turnsHere().filter(x=>turnCard.comparing(x.card)),{here:true,keys:true});
 if(setHtml(inner,head+body)){
  dressAnswers(inner);
  restoreAnchor(anchor||X.positions.get(k),opened);towardTurn();followEnd()
 }
 tellSeen(opened);
 if(!X.loading&&!!X.quiet!==nothingYet()){X.quiet=!X.quiet;layout();q('#tabs .chosen')?.scrollIntoView({block:'nearest',inline:'nearest'});if(seesPanel()&&!guiding())loadPanel()}
 renderBeside();renderDecision();renderActivity();renderControls();holdEnd();sendTok.refresh(container)
}
const belowEnd=()=>{const el=q('#log');return el.scrollHeight-el.scrollTop-el.clientHeight};   // 아래로 더 남은 길이
/* 창이 막 낮아졌으면 끝에서 멀어 보여도, 낮아지기 전에 끝을 보고 있었으면 끝이다 */
function saveAnchor(){
 const scroll=q('#log'), top=scroll.getBoundingClientRect().top;
 const nodes=[...q('#messages').children],idx=nodes.findIndex(el=>!el.matches('.told')&&el.getBoundingClientRect().bottom>top);   // 숨긴 제목은 늘 같은 자리에 있어 가늠이 되지 않는다
 return {bottom:belowEnd()<56||X.ended&&scroll.clientHeight!==X.tall,held:placeHeld(),y:scroll.scrollTop,
  len: nodes.length,idx,dy:idx<0?0:nodes[idx].getBoundingClientRect().top-top,half:news.half}
}
function rememberPosition(){if(!X.loading&&!X.loadError)X.positions.set(currentKey(),saveAnchor())}
/* 스레드를 열면 아직 보지 않은 결과의 처음부터, 읽다 만 결과면 읽던 자리부터, 다 보았으면 맨 아래부터 보인다.
   맨 아래를 보는 동안 막 온 결과와 물음도 그 처음부터: 화면보다 길면 결론이 위로 지나가 버린다. 위를 읽고 있거나 물음을 골라 들어왔으면 움직이지 않는다 */
const news=resultCard.unread();
const taskLine=threadLine({log:()=>q('#messages'),pause:pauseWork,resize:holdEnd,move:el=>{
 const scroll=q('#log');scroll.scrollTop=resultCard.landing(scroll,el);followEnd()
}});
function restoreAnchor(pos,opened){
 const scroll=q('#log'),inner=q('#messages'),nodes=inner.children,to=el=>{scroll.scrollTop=resultCard.landing(scroll,el)};
 const notified=opened&&X.thread&&taskLine.latest(X.resultJob);
 if(opened)X.resultJob=0;
 const first=!X.thread?null:!opened?pos?.bottom&&news.came(inner):notified||(!taskLine.asking(X.thread)&&news.first(inner));
 const ask=X.thread?resultCard.asked(inner):null,key=ask?currentKey()+ask.key:'';
 const asked=(opened||key!==X.landed)&&ask?.el;
 X.landed=key;
 if(first){news.met(first.dataset.card);taskLine.draw();to(first);return}
 if(opened&&X.thread){if(pos?.half)news.resume(pos.half);else pos=null}
 if(!pos||pos.bottom&&!(pos.held&&pos.len===nodes.length))to(asked);   // 펼쳐 둔 자리는 새 말이 올 때만 따라 내려간다
 else if(nodes[pos.idx]&&pos.len===nodes.length)scroll.scrollTop+=nodes[pos.idx].getBoundingClientRect().top-scroll.getBoundingClientRect().top-pos.dy;
 else scroll.scrollTop=pos.y
}
/* 새 결과가 화면에 들어온 뒤에야 본 것으로 적는다. 보고 있는 동안 온 결과도 본 것이다 */
function tellSeen(opened=false){
 const d=X.log,id=X.thread;
 if(!id||!d||X.loading||X.aux)return;
 if(news.look(q('#log'),q('#messages')))taskLine.draw();
 if(news.waiting||d.told||doc.hidden||!opened&&!doc.hasFocus()||!(d.phase==='new'||timeline().some(r=>r.fresh)))return;
 d.told=true;
 nbPost('/threads/'+id+'/seen').then(r=>{if(r?.ok)schedule()})
}
/* 아래에 아직 보지 않은 결과가 있으면 그 처음으로, 없으면 맨 아래로 */
function toLatest(){
 const scroll=q('#log'),el=X.thread?news.first(q('#messages')):null;
 if(el){news.met(el.dataset.card);taskLine.draw()}
 scroll.scrollTo({top:resultCard.landing(scroll,el),behavior:'instant'});
 followEnd()   // scroll 이벤트보다 먼저 창이 낮아져도 방금 이동한 자리를 기준으로 삼는다
}
/* 작성칸의 말을 이 스레드에 보내게 한다. 프로젝트 대화를 떠나지 않는다 */
function answerTo(id){const t=item(id);if(!t)return;draft().reply={id,title:t.title};renderControls();q('#entry').focus()}
/* 답할 것으로 부드럽게 가는 길. 가는 사이에 다시 그리면 멈추므로 이어서 가고, 사람이 손대면 그만둔다 */
function towardTurn(){if(X.going?.key===currentKey()&&Date.now()<X.going.till)q('#messages [data-turn]')?.scrollIntoView({block:'center',behavior:reduce.matches?'auto':'smooth'})}
/* 다시 그리는 사이 창이 낮아졌거나 작성칸이 커졌으면 보던 끝으로 */
function holdEnd(){const el=q('#log');if(X.ended&&el.clientHeight!==X.tall&&!foldRoom.folding(el))el.scrollTop=el.scrollHeight;followEnd()}
// 늦게 온 사진이 위에서 커질 때도 같은 말을 같은 높이에 둔다.
let readingRow=null;
/* 끝을 보며 무언가를 펼치면 펼친 만큼 따라 내려가지 않는다: 누른 줄이 그 자리에 남는다.
   손으로 스크롤하면 풀리고, 눌러도 길어지지 않았으면(메뉴 따위) 잠깐 뒤 잊는다 */
function holdPlace(){const el=q('#log');X.held={y:el.scrollTop,h:el.scrollHeight,till:Date.now()+1000,grown:false}}
function placeHeld(){
 const el=q('#log'),p=X.held;
 if(!p)return false;
 if(Math.abs(el.scrollTop-p.y)>1||!p.grown&&Date.now()>p.till){X.held=null;return false}
 const longer=el.scrollHeight>p.h;
 if(longer)p.grown=true;
 return longer
}
function followEnd(){
 const log=q('#log'),held=placeHeld(),left=belowEnd();X.ended=left<56&&!held;X.tall=log.clientHeight;q('.jump').hidden=left<72;
 readingRow=null;
 if(X.thread&&!X.ended&&!X.loading){
  const top=log.getBoundingClientRect().top,rows=q('#messages').children;
  let lo=0,hi=rows.length;
  while(lo<hi){
   const mid=(lo+hi)>>1;
   if(rows[mid].getBoundingClientRect().bottom<=top)lo=mid+1;else hi=mid
  }
  const row=rows[lo];
  if(row)readingRow={row,dy:row.getBoundingClientRect().top-top,y:log.scrollTop}
 }
 if(X.project&&!X.thread)turnBar();
 tellSeen()
}
function messageHeightChanged(){
 const log=q('#log'),held=readingRow;
 if(!X.thread||!X.on||X.loading||!log.clientHeight)return;
 if(X.ended&&!placeHeld()&&!foldRoom.folding(log))log.scrollTop=log.scrollHeight;
 else if(held?.row.isConnected&&log.scrollTop===held.y)
  log.scrollTop+=held.row.getBoundingClientRect().top-log.getBoundingClientRect().top-held.dy;
 followEnd()
}
function renderActivity(){
 const events=X.thread?timeline().map(r=>({id:X.thread,title:currentTitle(),at:r.at,text:r.head||r.text||r.pick||r.now||r.t||r.to?.title||'',job:r.job||0})):
  roomEvents().filter(r=>['step','done','start','ask'].includes(r.k)).map(r=>({id:r.line,title:r.title,at:r.at,text:r.text||r.what||(r.k==='start'?'시작':''),job:r.job}));
 const data=(events.length?events:rowsHere().map(t=>({id:t.id,job:t.job,at:t.updated,title:t.title,text:t.sub||t.model})).sort((a,b)=>a.at-b.at)).slice(-3).reverse();
 setHtml('#activity',`<div class="mini-tabs">${textBtn('history','최근 활동')}${textBtn('terminal','터미널')}<div class="grow"></div>${icon('activity','최근 활동 닫기','x')}</div>${data.map(e=>btn('look',e.title||'자세히 보기',
  `<time>${hm(e.at)}</time>`+(X.thread?`<span class="truncate grow">${esc(e.text)}</span>`:`<span class="truncate">${esc(e.title)}</span><span class="truncate muted">${esc(e.text)}</span>`),'activity-row'+(X.thread?' own':''),{id:e.id,job:e.job||0})).join('')||'<p class="muted">아직 활동이 없어요</p>'}`)
}
/* 이 스레드나 프로젝트의 내 차례. 스레드에서는 대화의 맨 끝, 하는 중과 결과가 놓이는 그 자리에. 프로젝트에서는 작성칸 위에.
   내 차례 목록이 열려 있으면 거기서 답하므로 되풀이하지 않는다 */
function turnsHere(){
 if(isHome())return[];
 const here=new Set(rowsHere().map(t=>t.id));return turnCard.list().filter(x=>here.has(x.id)&&(X.tool!=='inbox'||turnCard.comparing(x.card)))
}
function renderDecision(){
 renderHome();
 if(X.thread&&!X.loading&&!X.loadError){
  setHtml('#decision','<div class="thread-line"></div>');
  taskLine.sync(ui,X.thread,timeline(),turnsHere(),news);return
 }
 taskLine.sync(ui,0,[],[],news);
 if(X.project&&!X.thread){turnBar();return}   // 물음은 대화 안에 있다
 const xs=X.thread?[]:turnsHere();
 setHtml('#decision',(xs.length>1?`<div class="turn-head">${mark('me')}<b>내 차례 ${xs.length}</b><span class="grow"></span>${textBtn('inbox','모두 보기')}</div>`:'')+
  turnCard.cards(turnCard.next(xs),{here:false,keys:true}))
}
/* 답할 것이 대화의 다른 데 있어 보이지 않을 때만, 작성칸 위에 그리로 가는 한 줄 */
function turnBar(){
 const all=qa('#messages [data-turn]'),box=q('#log').getBoundingClientRect(),off=all.filter(el=>{const r=el.getBoundingClientRect();return r.bottom<box.top+48||r.top>box.bottom-48});
 setHtml('#decision',off.length&&off.length===all.length?btn('to-turn','답할 것으로 가기',mark('me')+`<b>내 차례 ${all.length}</b><span class="grow"></span>`+ic(off[0].getBoundingClientRect().top<box.top?'up':'down'),'turn-bar'):'')
}
/* 쓰던 글은 이 컴퓨터에서 연 창에만 남긴다. 윈도우에서는 창을 닫으면 화면이 통째로 사라져, 남기지 않으면 글을 잃는다. 보낼 곳은 남기지 않는다 */
const keptTexts=()=>macHere()?read('drafts',{}):{};
function keepText(key=currentKey()){
 if(!macHere())return;
 const {[key]:was='',...rest}=keptTexts(),text=X.drafts.get(key)?.text||'';
 if(text!==was)write('drafts',Object.fromEntries(Object.entries(text.trim()?{...rest,[key]:text}:rest).slice(-20)))
}
/* 붙인 파일은 글보다 커서 브라우저의 큰 자리(IndexedDB)에 둔다. 못 두면 창을 닫을 때 빠질 뿐이다 */
const fileShelf=job=>new Promise((done,fail)=>{
 const open=indexedDB.open('plop.drafts',1);
 open.onupgradeneeded=()=>open.result.createObjectStore('files');
 open.onerror=()=>fail(open.error);
 open.onsuccess=()=>{const db=open.result,t=db.transaction('files','readwrite'),got=job(t.objectStore('files'));t.oncomplete=()=>{db.close();done(got?.result)};t.onabort=()=>{db.close();fail(t.error)}}
});
const keepFiles=(key=currentKey())=>{if(macHere()){const files=X.drafts.get(key)?.files||[];fileShelf(s=>files.length?s.put(files.slice(),key):s.delete(key)).catch(()=>{})}};
async function putFiles(){
 if(!macHere())return;
 const key=currentKey(),d=draft(),files=await fileShelf(s=>s.get(key)).catch(()=>null);
 if(d.shelved)return;
 d.shelved=true;
 if(asList(files).length&&!d.files.length){d.files=files;if(key===currentKey())renderControls()}
}
function loadDraft(){
 putFiles();
 const d=draft(),el=q('#entry');el.value=d.text;
 fitInput();renderControls()
}
function fitInput(){
 const el=q('#entry');el.style.height='auto';el.style.height=el.scrollHeight+'px';   // 어디까지 커지는지는 #entry 의 max-height 가 정한다
 q('#composer .widen').hidden=el.scrollHeight<=el.clientHeight+2   // 칸에 다 보이지 않을 만큼 길 때만 크게 쓰기를 준다
}
function promptFor(){return noAI()?'AI 를 연결하면 쓸 수 있어요':draft().effort==='finish'?'끝까지 해낼게요':X.thread&&!draft().whole&&!draft().targets.length?'답장':draft().targets.length?'공통 요청':draft().reply?'답장':X.project||X.thread?tl('{1}에 메시지',X.project||tl('프로젝트')):draft().room?tl('{1}에 요청',draft().room):'메시지 입력'}
/* 보고 있는 스레드에서 하는 중인 일. 빈 칸이면 보내기 자리가 멈추기(멈춰 두었으면 이어 하기)가 되고,
   글을 쓰면 보내기가 된다.
   보낸 말은 대화 AI 가 바로 읽는다(물음이면 답하고, 하는 일을 바꾸는 말이면 그 일에 바로 넣는다). 멈춰 둔 일에는 그 말대로 이어 하게 한다 */
const isPaused=j=>HP7.paused.has(+j);
function doing(){
 const d=draft();if(!X.thread||d.whole||d.targets.length)return 0;
 return timeline().filter(r=>r.job&&(r.checking||r.kind==='step'&&['r','m'].includes(r.s)||isPaused(r.job))).at(-1)?.job||0
}
async function pauseWork(j,on){
 HP7.paused[on?'add':'delete'](j);renderControls();renderConversation(false,true);
 try{await post('/jobs/'+j+(on?'/pause':'/resume'),{})}
 catch(e){HP7.paused[on?'delete':'add'](j);renderControls();renderConversation(false,true);message(failure(e))}
}
async function goOn(j,d){
 const key=currentKey(),text=d.text;
 X.pending.add(key);deskDropSound('send');pond.send();
 const takeBack=sayNow(d,key,text.trim());let got=false;
 try{
  await post('/jobs/'+j+'/change',{text:text.trim()},26000);HP7.paused.delete(j);
  got=true;received(key);keepText(key);
  if(key===currentKey()){q('#entry').focus();X.positions.delete(key)}
  await refresh(true)
 }catch(e){if(!got)takeBack();message(failure(e,'보내지 못했어요. 다시 눌러 주세요'))}
 finally{X.pending.delete(key);renderControls()}
}
/* 말로 쓰기: 브라우저의 받아쓰기로 칸을 채운다. 3초 말이 없거나 다시 누르거나 글을 치면 멈추고, 보내기는 사람이 누른다 */
const Ear=isSecureContext&&!window.chrome?.webview&&(window.SpeechRecognition||window.webkitSpeechRecognition);   // 윈도우 앱의 창(WebView2)에서는 되는 것을 보지 못해 두지 않는다. 거기서는 윈도우의 받아쓰기(Win+H)를 쓴다
let ear=null,earTimer=0;
function hush(){if(!ear)return;clearTimeout(earTimer);const r=ear;ear=null;r.onresult=r.onend=r.onerror=null;r.abort();renderControls()}
function listen(){
 if(ear){hush();return}
 const d=draft(),key=currentKey(),base=d.text?d.text.replace(/\s*$/,' '):'',r=ear=new Ear();
 const wait=()=>{clearTimeout(earTimer);earTimer=setTimeout(hush,3000)};
 r.lang=/^en/.test(doc.documentElement.lang)?'en-US':'ko-KR';r.interimResults=r.continuous=true;
 r.onresult=e=>{
  if(key!==currentKey()){hush();return}
  d.text=base+[...e.results].map(v=>v[0].transcript).join('').trim();keepText();
  const el=q('#entry');el.value=d.text;fitInput();renderControls();wait()
 };
 r.onerror=e=>{hush();if(e.error!=='no-speech')message(e.error==='not-allowed'?'마이크를 쓸 수 없어요. 브라우저에서 마이크를 허용해 주세요':'지금은 받아쓰기를 할 수 없어요')};
 r.onend=hush;
 try{r.start();renderControls();q('#entry').focus()}catch{hush()}
}
function desktopReply(){
 const d=draft(),field=q('#entry');
 if(!field||field.disabled||field.value||d.many||d.text||d.files.length||d.targets.length||d.reply||d.redo||d.whole||d.room||d.folder||d.perm||d.site||
    X.busy||X.loading||X.loadError||X.tool||X.pending.has(currentKey())||ear||doing()||sayingHere()||
    (X.thread?turnsHere().length:q('#decision')?.childElementCount))return null;
 if(X.thread)return +X.log?.id===+X.thread?followUp.thread(X.log):null;
 if(X.project)return followUp.room(X.room?.items,X.project);
 return isHome()&&sayId&&+sayId===+D.talk?.at(-1)?.id&&!q('#home-say')?.hidden?followUp.talk(D.talk):null
}
function renderNextReply(){
 const el=q('#entry'),send=q('#composer .send'),next=desktopReply();
 if(!el||!send)return;
 if(next&&send.dataset.do==='send'){send.disabled=false;followUp.show(el,send,next,promptFor())}
 else if(send.dataset.phrase){followUp.show(el,send,null,promptFor())}
}
function insertDesktopReply(b){
 const next=desktopReply();
 if(!followUp.take(next,b))return false;
 const el=q('#entry');
 draft().text=el.value=next.text;keepText();fitInput();renderControls();
 el.focus({preventScroll:true});el.setSelectionRange(el.value.length,el.value.length);return true
}
function renderControls(){
 const lock=noAI(),field=q('#entry');field.disabled=lock;field.placeholder=promptFor();q('#composer').classList.toggle('locked',lock);
 for(const b of qa('#composer .inputActions button'))b.disabled=lock;
 const d=draft(),key=currentKey(),busy=X.pending.has(key),n=d.targets.length;if(d.room&&!projectExists(d.room))d.room='';
 let label=X.thread&&!d.whole?'이 스레드':X.project?'프로젝트 전체':d.room||'프로젝트';
 if(n)label=n===1?item(d.targets[0].id)?.title||d.targets[0].title||'스레드 1개':n+'개 스레드';
 setHtml('#scope',isHome()||X.project||n||d.room?btn('scope',label+' · 보낼 곳',`<span class="truncate">${esc(label)}</span>`+ic('chev'),'tool named'+(n||d.room||X.thread&&d.whole?' chosen':'')):'');
 const mine=asList(D.engines),ai=mine.find(e=>e.name===d.engine);
 if(d.engine&&mine.length&&!ai){pickAI();return}   // 고른 AI 의 연결이 끊겼다
 const who=ai?.label||AIN[aiK(d.engine)]||d.engine,hard=hardName(d.effort);
 setHtml('#engine',btn('engine','맡길 AI · '+[d.engine?who:'알아서',d.modelName,hard].filter(Boolean).join(' · '),
  (d.engine?agent(d.engine,true):'<i class="ring"></i>')+`<span class="truncate">${esc(d.modelName||who||'')}</span>`+(hard?`<small${d.effort==='finish'?' class="top"':''}>${esc(hard)}</small>`:''),'tool named'));
 const loc=d.folder;
 const mode=requestLevel(d),strong=mode==='super'||mode==='mixed-super';
 setHtml('#request-mode',X.index.permission?btn('request-mode','권한 · '+modeName(mode)+(d.perm?' · 이번 요청만':' · 기본값'),
  ic('shield')+(d.perm?'<span>'+esc(modeName(mode))+'</span>':''),
  'tool'+(d.perm?' named chosen':'')+(strong?' strong':''),{},busy?' disabled':''):'');
 setHtml('#working-folder',X.index.workfolders?btn('work-folders',loc?plopFolders.short(loc)+(loc.refs?.length?' · 참고 '+loc.refs.length+'개':''):'작업 폴더 · 자동 찾기',ic('deskFolder'),'tool'+(loc?' chosen':'')):'');
 setHtml('#attached',(d.reply?`<span class="redo">${ic('room')}<span class="truncate">${esc(d.reply.title)}에 답장</span>${icon('answer-off','그만두기','x')}</span>`:'')+(d.redo?`<span class="redo">${ic(d.redo.k==='fork'?'branch':'pen')}<span class="truncate">${redoSay(d.redo)}</span>${textBtn('redo-where',d.redo.k==='fork'?'여기서':'새 스레드에서')}${icon('redo-off','그만두기','x')}</span>`:'')+proChips(d)+d.files.map((f,i)=>`<span>${ic('doc')}<span class="truncate">${esc(f.file.name)}</span>${icon('remove-file',f.file.name+' 첨부 해제','x',{i})}</span>`).join(''));
 const send=q('.send'),j=d.redo?0:doing(),held=isPaused(j),idle=j&&!busy&&(held||!turnCard.asks(j))&&!d.text.trim()&&!d.files.length;
 setHtml('#mic',Ear?icon('listen',ear?'받아쓰기 멈추기':'말로 쓰기','mic',{},ear?'hearing':''):'');
 send.dataset.do=idle?held?'work-on':'work-stop':'send';
 send.disabled=lock||busy||!(idle||d.text.trim()||d.files.length||n&&d.targets.every(t=>t.instruction?.trim()));
 send.title=send.ariaLabel=idle?timeline().filter(r=>r.kind==='step'&&r.s!=='d'&&r.job).length>1?'일 고르기':held?'이어 하기':'멈추기 (Esc)':busy?'전송 중':n?n+'개 스레드에 보내기':'보내기';
 setHtml(send,busy?mark('run'):ic(idle?held?'go':'halt':'up'));
 renderNextReply();
 if(lock)for(const b of qa('#composer .inputActions button'))b.disabled=true
}
function addText(s,top=false){
 const d=draft(),el=q('#entry');d.text=(top?[s,d.text]:[d.text,s]).filter(Boolean).join('\n');keepText();
 el.value=d.text;fitInput();renderControls();el.focus();el.setSelectionRange(el.value.length,el.value.length)
}
function addFiles(list){
 const d=draft(),files=[...list];
 if(files.length+d.files.length>10){message('한 번에 10개까지 첨부할 수 있어요');return}
 if(files.some(f=>!f.size)){message('빈 파일과 폴더는 첨부할 수 없어요');return}
 if(files.some(f=>f.size>ATT_ONE)){message('파일 하나는 2GB까지 첨부할 수 있어요');return}
 d.files.push(...files.map(file=>({file,id:rid()})));d.shelved=true;keepFiles();renderControls()
}
async function serialized(f){
 if(f.size>ATT_PART){
  const wait=q('#attached .sending')||attWait(Object.assign(document.createElement('span'),{className:'sending'}));
  q('#attached').append(wait);
  try{return {up:await attUp(f)}}finally{if(!attUps.size)wait.remove()}
 }
 return {type:f.type,name:f.name,data:attB64(await attRead(f))}
}
/* 맡길 AI 와 노력은 자리(홈, 프로젝트, 스레드)마다 바꿀 때까지 이어지고, AI 마다 마지막에 고른 모델을 기억해 둔다.
   완주는 다음에 보내는 말 하나에만 붙으므로 적어 두지 않고, 보내거나 완주가 없는 모델로 옮기면 그 앞에 고른 노력(d.hard)으로 돌아간다.
   고른 노력이 그 모델에 없으면 바로 아래 것 */
function pickAI(engine='',more={}){
 const job=X.popup?.recast;if(job)return void aimAI(job,engine,more,job.last);   // 그 일에만 쓰고 작성칸에는 남기지 않는다
 const d=draft(),key=currentKey(),at=read('aiAt',{}),last=read('ai',{}),{now,fit}=aimAI(d,engine,more,last,at[key]?.effort);
 const kept={...now,effort:fit(d.hard)};
 if(engine||kept.effort)at[key]=kept;else delete at[key];
 write('ai',last);write('aiAt',at);renderControls()
}
function aimAI(d,engine,more,last,had=''){
 const {model='',modelName=''}=last[engine]||{},now={engine,model,modelName:asList(X.models).flatMap(e=>asList(e.ladder)).find(m=>m.id===model)?.name||modelName,effort:d.effort,...more},can=hardFor(now),steps=HARD.map(h=>h[0]);
 const fit=v=>!v||!X.models||can.includes(v)?v:steps.slice(0,steps.indexOf(v)).filter(s=>can.includes(s)).pop()||'';
 d.hard=more.effort!=null&&more.effort!=='finish'?more.effort:d.hard??had;
 if(now.effort!=='finish'||X.models&&!can.includes('finish'))now.effort=fit(d.hard);
 if(engine)last[engine]={model:now.model,modelName:now.modelName};
 Object.assign(d,now);return {now,fit}
}
function submissionData(d,p,id){
 const active=d.targets.length>0;
 const payload={text:d.text.trim()||(d.files.length?'첨부한 파일을 확인해 주세요.':'')};
 for(const k of ['engine','model','effort'])if(d[k])payload[k]=d[k];
 if(d.perm)payload.perm=d.perm;
 if(d.many)payload.many='all';
 if(d.site)payload.site=d.site.id;
 if(active)payload.targets=d.targets;
 else if(d.reply&&p){payload.thread=d.reply.id;payload.room=p}
 else if(id&&!d.whole)payload.thread=id;
 else if(p||d.room)payload.room=p||d.room;
 return {path:active?roomPath(p)+'/assign':'/capture',payload}
}
async function forkOff(d){
 const key=currentKey(),text=d.text.trim(),id=X.thread;if(!text){q('#entry').focus();return}
 X.pending.add(key);renderControls();deskDropSound('send');pond.send();
 try{
  const r=await post('/threads/'+id+'/fork',{text,job:d.redo.job||undefined},26000);
  d.text=d.redo.was;d.redo=null;keepText(key);await refresh(true);
  if(r?.thread&&key===currentKey())visit('',r.thread)
 }catch(e){message(failure(e,'보내지 못했어요. 다시 눌러 주세요'))}
 finally{X.pending.delete(key);renderControls()}
}
async function sendRequest(){
 const d=draft(),key=currentKey(),p=X.project,id=X.thread;
 if(X.pending.has(key))return;
 hush();
 if(d.redo?.k==='fork')return forkOff(d);
 const j=d.redo?0:doing();
 if(isPaused(j)&&timeline().filter(r=>r.kind==='step'&&r.s!=='d'&&r.job).length===1&&d.text.trim()&&!d.files.length&&!d.perm&&!d.folder)return goOn(j,d);
 if(!d.text.trim()&&!d.files.length&&(!d.targets.length||!d.targets.every(t=>t.instruction.trim()))){q('#entry').focus();return}
 if(d.targets.some(t=>t.id&&item(t.id)?.project!==p)){
  message('보낼 스레드가 바뀌었어요. 보낼 곳을 봐 주세요');return
 }
 const {path,payload}=submissionData(d,p,id),files=d.files.slice(),text=d.text,targets=d.targets;
 const folder=d.folder,mode=d.perm;
 if((mode&&!X.index.permission)||(folder&&!X.index.workfolders)){
  message('Mac 과 연결이 끊겼어요. 연결되면 다시 보내 주세요');return
 }
 const sig=JSON.stringify([path,payload,files.map(f=>f.id),plopFolders.encode(folder)]);
 if(d.retry?.sig!==sig)d.retry={sig,rid:rid()};
 payload.rid=d.retry.rid;
 const seenTalk=Math.max(0,...asList(D.talk).map(t=>+t.id||0));   // 끝난 일의 소식 줄은 번호가 음수다
 X.pending.add(key);sayAtHome('');deskDropSound('send');(isHome()?sea:pond).send();
 /* 다른 데(프로젝트 전체, 스레드 여럿)로 가는 말은 이 대화에 보이지 않는다 */
 const takeBack=sayNow(d,key,payload.text,{ref:d.redo?.ref,to:payload.thread!==id&&d.reply?.title,show:!!(text.trim()||files.length)&&!(id&&(payload.targets||payload.room))});
 let got=false;
 try{
  if(X.index.workfolders){
   const existing=d.retry.folder;
   const selected=existing||await plopFolders.request(plopFolders.where(p||d.room,payload.thread,payload.text),folder,()=>key===currentKey()&&!X.popup,q('#composer'));
   if(selected===undefined)return;
   if(sig!==JSON.stringify([path,submissionData({...d,text},p,id).payload,d.files.map(f=>f.id),plopFolders.encode(d.folder)])){
    if(key===currentKey())message('보낼 것이 바뀌었어요. 다시 보내 주세요');
    return
   }
   if(selected){
    d.retry.folder=selected;payload.folder=plopFolders.encode(selected);
    // Keep an automatic match only with this exact request. A changed draft resolves afresh.
   }
  }
  if(files.length)payload.files=await Promise.all(files.map(f=>serialized(f.file)));
  if(d.redo){   // 되돌린 다음에는 다시 보내도 새 말이 이어질 뿐이다
   await post('/threads/'+id+'/rewind',d.redo.ref,30000);d.redo=null
  }
  const reply=await post(path,payload,files.length?90000:26000);
  const ok=payload.targets?reply?.ok===true&&reply.entry&&reply.parts?.length===payload.targets.length:
   Array.isArray(reply?.parts)||reply?.talk?.id||reply?.ok===true;
  if(!ok||!sendTok.accepted(reply))throw Error('receipt');
  got=true;received(key,reply);keepText(key);
  d.files=d.files.filter(f=>!files.includes(f));keepFiles(key);
  if(d.targets===targets){d.targets=[];d.whole=false}
  if(d.folder===folder)d.folder=null;
  d.reply=null;
  X.near=null;   // 방금 쓴 폴더가 다음 메뉴에 나오게
  if(!p&&!id)d.room='';
  if(d.perm===mode)delete d.perm;
  d.many=false;d.site=null;
  if(d.effort==='finish')d.effort=read('aiAt',{})[key]?.effort||'';
  d.retry=null;
  const parts=asList(reply.parts);
  if(reply.folder?.path||payload.targets)message((reply.folder?.path?reply.folder.path.split('/').pop()+' · ':'')+(payload.targets?parts.length+'개 스레드에 보냈어요':'보냈어요'));
  if(key===currentKey()){
   // 작성칸을 다시 재는 동안 줄어든 스크롤 범위는 다음 응답을 기다리기 전에 맞춘다.
   const atEnd=!isHome()&&belowEnd()<=1;
   loadDraft();q('#entry').focus({preventScroll:true});X.positions.delete(key);
   if(atEnd)q('#log').scrollTop=q('#log').scrollHeight
  }
  const atHome=isHome()&&key===currentKey(),at=Date.now();
  if(atHome)for(const part of parts)if(part.thread)FRESH.set(part.thread,at);
  await refresh(true);
  if(atHome)splitAtHome(parts,seenTalk);
  if(key===currentKey()&&!atHome){
   if(id&&(payload.targets||payload.room)&&!d.text&&!d.files.length&&!d.targets.length)visit(p);
   if(payload.targets&&parts.length){
    for(const part of parts)if(part.thread&&!X.tabs.includes(part.thread))X.tabs.push(part.thread);
    write('tabs',X.tabs.slice(-48));renderTabs();
    if(!X.pin)chooseJob(parts[0].id,true,parts[0].thread)
   }
   q('#log').scrollTop=q('#log').scrollHeight
  }
 }catch(e){
  message(failure(e,'보냈는지 확인하지 못했어요. 다시 보내도 한 번만 가요'));
  schedule()
 }finally{X.pending.delete(key);if(!got)takeBack();else if(key===currentKey())renderControls()}
}
function combine(entry){
 if(!X.project||X.thread)return;
 if(draft().targets.length){
  message('적던 글이 있어요. 보낼 곳을 봐 주세요');return
 }
 addText('요청 #'+entry+' 결과를 모아 완료한 내용과 남은 쟁점을 정리해 줘.')
}
