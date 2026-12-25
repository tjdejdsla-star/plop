const roomEvents=()=>asList(X.room?.items);
const timeline=()=>asList(X.log?.items);
async function readConversation(fresh=false){
 const key=currentKey(),seq=++X.contentSeq;
 contentRequest?.abort();contentRequest=new AbortController();
 try{
  const data=X.thread?await jget('/threads/'+X.thread+'?steps=2',contentRequest.signal):
   X.project?await jget(roomPath(X.project)+'/room?desktop=1&limit='+X.limit,contentRequest.signal):null;
  if(key!==currentKey()||seq!==X.contentSeq||!X.on)return;
  if(data&&!Array.isArray(data.items))throw Error('room');
  if(X.thread){
   X.log=data;
   if((fresh||doc.hasFocus())&&item(X.thread)?.phase==='new'&&!doc.hidden){   // 보고 있는 동안 온 결과도 본 것이다
    const id=X.thread;
    nbPost('/threads/'+id+'/seen').then(r=>{if(r?.ok)schedule()})
   }
  }else X.room=data;
  X.loadError=''
 }catch(e){
  if(e.name==='AbortError'||seq!==X.contentSeq)return;
  X.loadError='대화를 불러오지 못했어요'
 }
 if(seq===X.contentSeq){X.loading=false; renderConversation(fresh)}
}
function myLine(text,at){
 if(!text)return '';
 return `<div class="message user"><div title="${hm(at)}">${esc(text)}</div></div>`
}
function plopLine(text,at,waiting=false,a='',model='',media=[]){
 if(!text&&!waiting&&!media.length)return '';
 const detail=[a&&(AIN[aiK(a)]||a),model,hm(at)].filter(Boolean).join(' · ');
 const answer=(text?`<div class="answer">${esc(text)}</div>`:'')+(media.length?`<div class="with-answer" data-media="${esc(JSON.stringify(media))}"></div>`:'');
 const state=waiting?mark(typeof waiting==='string'?waiting:'run'):'';
 return `<div class="message response"${detail?` title="${esc(detail)}"`:''}>${answer}${state}</div>`
}
/* 답의 글을 꾸미고, 딸린 사진과 파일을 그 아래에 놓는다 */
function dressAnswers(root){
 for(const a of qa('.answer,.with-answer',root)){
  if(a._said!==undefined)continue;
  const v=a._said=saidIn(a);
  if(a.dataset.media)putMedia(a,JSON.parse(v));
  else try{mdInto(a,v)}catch{a.textContent=v}
 }
}
const putMedia=(el,list)=>{
 const box=mediaListEl(list,{compact:true}),look=q('#media-style');if(!box)return;
 if(!look.textContent)look.textContent=doc.getElementById('mediaout-css').textContent;   // 이 모양은 쪽의 맨 끝에 있어, 틀을 지을 때는 아직 없기도 하다
 el.append(box)
};
function workRows(lines,entry=0,results=[]){
 const mapped=lines.map((l,i)=>{
  const r=results.find(r=>r.line===l.id)||{}, t=item(l.id),title=t?.title||l.title;
  const phase=t&&(!r.job||r.job===t.job)?t.phase:statusOf(r.status||l.state);
  const hint=r.text||(r.status==='failed'?'실패':r.status==='canceled'?'취소됨':t?.sub)||r.request||'';
  return `<div class="work-row">${btn('thread',title+' 대화 열기',`${agent(r.engine||t?.engine)}<span class="grow"><b class="truncate">${t?displayName(t):esc(title)}</b>${hint?`<span class="truncate muted">${esc(hint)}</span>`:''}</span>${mark(phase)}`,'work', {id:l.id,focus:'work'+entry+'-'+i})}
    ${icon('look',title+' 옆에서 보기','side',{id:l.id,job:r.job||t?.job||0},X.job&&(r.job||t?.job)===X.job?'chosen':'')}</div>`
 }).join('');
 const back=results.filter(r=>r.text).length;
 const head=entry&&results.length>0?`<div class="receipt">${btn('receipt','요청 #'+entry+' 세부 내용',`<b>${lines.length>1?lines.length+'개 스레드로 나눔':'스레드 1개'}</b>${lines.length>1?`<span class="meter" aria-hidden="true">${lines.map((l,i)=>`<i class="${i<back?'full':''}"></i>`).join('')}</span><span>${back} / ${lines.length}</span>`:''}${ic('fwd')}`,'text',{entry})}
  <div class="grow"></div>${back>1?btn('combine','결과 모아 묻기',ic('gather')+'결과 모아 묻기','text',{entry}):''}</div>`:'';
 return mapped?`<div class="worklist">${head}${mapped}</div>`:''
}
function roomBody(){
 const events=roomEvents(),inGroups=new Set(events.filter(v=>v.k==='sent').flatMap(v=>asList(v.results).map(r=>r.job)));
 let body='',cards=new Set();   // 바로 위의 스레드 줄에 이미 보이는 결과는 되풀이하지 않는다
 for(const e of events){
  if(e.k==='me'||e.k==='reply')cards=new Set();
  if(e.k==='me')body+=myLine(e.text,e.at);
  if(e.k==='reply')body+=plopLine(e.text,e.at,e.wait);
  if(e.k==='sent'){body+=workRows(asList(e.lines),e.entry,asList(e.results));for(const l of asList(e.lines))cards.add(l.id)}
  if(e.k==='done'&&!inGroups.has(e.job)&&!(cards.has(e.line)&&item(e.line)?.job===e.job)){
   body+=btn('look',(e.title||'결과')+' 옆에서 보기',`${mark(e.ok?'done':'wait')}<span class="grow"><b>${esc(e.title)}</b> <time>${hm(e.at)}</time><span>${esc(e.text||(!e.ok?'작업 중단':'완료'))}</span></span>${ic('side')}`,'event-result',{job:e.job,id:e.line})
  }
 }
 return (X.room?.more&&X.limit<200?textBtn('earlier','이전 내용 보기','earlier'):'')+body
}
function generalBody(){
 return asList(D.talk).map(m=>{
  if(m.role==='me')return myLine(m.text||m.att,m.at);
  return plopLine(m.text,m.at,m.done===false&&!m.failed,m.ai,m.model,normMedia(m.media,m.extra))+(m.failed?'<p class="error">답을 마치지 못했어요</p>':'')
 }).join('')
}
/* 말 한 줄이 일이 되면 서버는 그 일을 말보다 먼저 준다. 말과 그 답 뒤로 일을 옮기고, 이미 보이는 말을 일이 또 되풀이하지 않게 한다. 중계 말(relay)은 일 줄이 대신한다 */
function threadLines(){
 const lines=timeline().filter(r=>!r.relay),asked=new Map();
 for(const job of lines.filter(r=>r.kind==='job'&&r.ask)){
  const me=lines.find(r=>r.who==='me'&&r.text&&Math.abs(r.at-job.at)<30&&(r.text.includes(job.ask)||job.ask.includes(r.text)));
  if(me)asked.set(job,me)
 }
 for(const [job,me] of asked){
  const at=lines.indexOf(job);if(at>lines.indexOf(me))continue;
  lines.splice(at,1);let to=lines.indexOf(me)+1;
  while(lines[to]&&(asked.get(lines[to])===me||lines[to].kind==='talk'&&lines[to].who!=='me'))to++;
  lines.splice(to,0,job)
 }
 return {lines,asked}
}
/* 끝난 일에 이어서 시키면 같은 일이 다시 돌아, 일에는 지금 답만 남는다. 앞 차례의 답(sum)은 그때 자리에 두고, 지금 답은 마지막으로 시킨 말 아래에 둔다 */
function turnsOf(lines){
 const turns=new Map();
 for(const r of lines)if(r.kind==='step')turns.set(r.job,[...(turns.get(r.job)||[]),r]);
 return turns
}
const UNDONE={failed:'실행을 마치지 못했어요.',canceled:'취소됨'};
/* 지금 차례에 보일 말. 이어서 시킨 것이 끝나기 전에는 일에 앞 차례의 답이 남아 있으니 쓰지 않는다 */
function jobText(r,turn){
 const old=turn?.round>1&&r.status!=='done';
 return !old&&r.summary||turn?.now||r.now||UNDONE[r.status]||(old?'':r.title)
}
function jobCard(r,turn){
 const busy=['planning','running'].includes(r.status),steps=asList(r.plan).length?asList(r.plan):asList(r.steps);
 return plopLine(jobText(r,turn),turn?.at||r.at,busy?'run':r.status==='queued'?'wait':'',r.ai,r.model)+
  `<div class="job-steps">${steps.length?`<details data-detail="job${r.id}"><summary>${ic('fwd')}진행 기록 <small>${steps.length}</small></summary>
    ${steps.map(v=>`<p>${mark(v.s==='doing'?'run':v.s)}${esc(v.t||v.text||v.title||(typeof v==='string'?v:''))}</p>`).join('')}</details>`:''}
    ${btn('look','검토 창에서 보기',ic('side')+(busy?'진행 보기':'결과 보기'),'text',{job:r.id,id:X.thread})}
    ${textBtn('details','세부 내용','',{job:r.id})}</div>`
}
function threadBody(){
 const {lines,asked}=threadLines(),turns=turnsOf(lines),jobs=new Map(lines.filter(r=>r.kind==='job').map(r=>[r.id,r]));let prior='',body='';
 const turn=(job,at)=>{
  const all=turns.get(job.id)||[],r=all[at];
  return at<all.length-1?plopLine(r.sum||'완료',r.at,'',r.ai,r.model):jobCard(job,r)
 };
 for(const r of lines){
  if(r.relocated?.thread){
   body+=textBtn('thread',(r.relocated.title||'이동한 스레드')+' 열기','relay',{id:r.relocated.thread});
   continue
  }
  if(r.kind==='talk'){
   if(r.who==='me'){body+=myLine(r.text,r.at);prior=r.text}
   else{body+=plopLine(r.text,r.at,r.done===false&&!r.failed,r.ai,r.model,normMedia(r.media));prior=''}
   if(r.failed)body+='<p class="error">답을 마치지 못했어요</p>'
  }
  if(r.kind==='job'){
   if(r.ask&&r.ask!==prior&&!asked.has(r))body+=myLine(r.ask,r.at);prior='';
   body+=turn(r,0)
  }
  if(r.kind==='step'&&r.round>1&&jobs.has(r.job))body+=turn(jobs.get(r.job),turns.get(r.job).indexOf(r))
 }
 return body
}
function renderConversation(fresh=false){
 const container=q('#log'),inner=q('#messages'),k=currentKey(),r=rowsHere(),t=item(X.thread);
 const anchor=!fresh&&saveAnchor(),fold=qa('details[open]',inner).map(el=>el.dataset.detail);
 const head=`<div class="chathead"><div class="grow">
   <div class="headline">${t?agent(t.engine,true):''}<h1>${esc(currentTitle())}</h1></div>
   ${t?'':`<div class="headsub">${summary(r)}</div>`}</div>
   ${X.project&&!t?btn('project-note','프로젝트 메모',ic('note')+'<span>프로젝트 메모</span>','text'):''}</div>`;
 let body=X.thread?threadBody():X.project?roomBody():generalBody();
 if(X.loadError)body+=empty(X.loadError,'',textBtn('reload','다시 불러오기'));
 else if(X.loading)body=loadable();
 else if(!X.project&&!X.thread&&!body){
  body=`<h2>${r.some(t=>t.phase==='me')?'확인할 일':'최근 대화'}</h2>`+workRows((r.some(t=>t.phase==='me')?r.filter(t=>t.phase==='me'):r).slice(0,10));
  if(!r.length)body=textBtn('new-project','새 프로젝트','primary')
 }else if(!body){
  body=!t&&r.length?workRows(r.slice(0,12)):t?'':textBtn('new','새 스레드','primary')
 }
 if(setHtml(inner,head+body)){
  dressAnswers(inner);
  for(const el of qa('details',inner))if(fold.includes(el.dataset.detail))el.open=true;
  restoreAnchor(anchor||X.positions.get(k));
 }
 renderDecision();renderActivity();followEnd()
}
const belowEnd=()=>{const el=q('#log');return el.scrollHeight-el.scrollTop-el.clientHeight};   // 아래로 더 남은 길이
function saveAnchor(){
 const scroll=q('#log'), top=scroll.getBoundingClientRect().top;
 const nodes=[...q('#messages').children],idx=nodes.findIndex(el=>el.getBoundingClientRect().bottom>top);
 return {bottom:belowEnd()<56,y:scroll.scrollTop,
  len: nodes.length,idx,dy:idx<0?0:nodes[idx].getBoundingClientRect().top-top}
}
function rememberPosition(){if(!X.loading&&!X.loadError)X.positions.set(currentKey(),saveAnchor())}
function restoreAnchor(pos){
 const scroll=q('#log'),nodes=q('#messages').children;
 if(!pos||pos.bottom)scroll.scrollTop=scroll.scrollHeight;
 else if(nodes[pos.idx]&&pos.len===nodes.length)scroll.scrollTop+=nodes[pos.idx].getBoundingClientRect().top-scroll.getBoundingClientRect().top-pos.dy;
 else scroll.scrollTop=pos.y
}
function followEnd(){const left=belowEnd();X.ended=left<56;q('.jump').hidden=left<72}
/* 스레드의 최근 활동: 주고받은 말과 차례마다의 답 */
function threadEvents(){
 const lines=timeline(),turns=turnsOf(lines),jobs=new Map(lines.filter(r=>r.kind==='job').map(r=>[r.id,r])),name={id:X.thread,title:currentTitle()};
 return lines.flatMap(r=>{
  if(r.kind==='talk')return {...name,at:r.at,text:r.text,job:0};
  if(r.kind==='step'&&jobs.has(r.job))return {...name,at:r.at,text:r===turns.get(r.job).at(-1)?jobText(jobs.get(r.job),r):r.sum||r.t,job:r.job};
  return r.kind==='job'&&!turns.has(r.id)?{...name,at:r.at,text:jobText(r),job:r.id}:[]
 })
}
function renderActivity(){
 const events=X.thread?threadEvents():
  roomEvents().filter(r=>['step','done','start','ask'].includes(r.k)).map(r=>({id:r.line,title:r.title,at:r.at,text:r.text||r.what||(r.k==='start'?'시작':''),job:r.job}));
 const data=(events.length?events:rowsHere().map(t=>({id:t.id,job:t.job,at:t.updated,title:t.title,text:t.sub||t.model})).sort((a,b)=>a.at-b.at)).slice(-3).reverse();
 setHtml('#activity',`<div class="mini-tabs">${textBtn('history','최근 활동')}${textBtn('terminal','터미널')}<div class="grow"></div>${icon('activity','최근 활동 닫기','x')}</div>${data.map(e=>btn('look',e.title||'자세히 보기',
  `<time>${hm(e.at)}</time>`+(X.thread?`<span class="truncate grow">${esc(e.text)}</span>`:`${agent(item(e.id)?.engine,true)}<span class="truncate">${esc(e.title)}</span><span class="truncate muted">${esc(e.text)}</span>`),'activity-row'+(X.thread?' own':''),{id:e.id,job:e.job||0})).join('')||'<p class="muted">아직 활동이 없어요</p>'}`)
}
const decisionKey=(t,a)=>JSON.stringify([t.id,t.need?.ref,t.need?.text,a]);
function renderDecision(){
 const active=rowsHere().filter(r=>r.phase==='me'),t=active.find(t=>t.job===X.job)||active[0];
 renderHome();
 if(!t||isHome()){setHtml('#decision','');return}
 const n=t.need||{},choices=choicesFor(t);
 setHtml('#decision',`<div class="question-title">${mark('me')}내 차례 ${t.id===X.thread?'':btn('thread',t.title,agent(t.engine,true)+`<span class="truncate">${displayName(t)}</span>`+ic('fwd'),'text',{id:t.id})}
 <div class="grow"></div>${active.length>1?textBtn('inbox','+'+(active.length-1)+'개'):''}</div>
 <div class="question"><b>${esc(n.text||t.sub||'확인 필요')}${doesFor(t)}</b><div class="answers">${choices}</div></div>`)
}
async function decide(d){
 const t=item(d.id),a=t?.need?.acts?.[+d.i];
 if(!a||decisionKey(t,a)!==d.key){message('물어본 내용이 바뀌었어요. 다시 봐 주세요');schedule();return}
 if(a.open==='compose'){visit(t.project,t.id);q('#entry').focus();return}
 if(!a.call?.path?.startsWith('/')||a.call.path.startsWith('//')){detailThread(t.id);return}
 if(X.decisions.has(t.id))return;
 const key=t.need.ref||'',id=Number(/^ask:(\d+)$/.exec(key)?.[1]);
 if(id&&(askPending.has(id)||decisionReceipts.has(id))){message('하는 중이에요');schedule();return}
 X.decisions.add(t.id);if(id)askPending.add(id);
 renderDecision();
 try{
  await post(a.call.path,a.call.body||{},18000);
  if(id)finishAsks([id]);message('답을 보냈어요')
 }catch(e){
  if(e.status===409&&id)finishAsks([id]);
  message(e.status===409?'이미 답한 일이에요':failure(e,'답이 갔는지 확인하지 못했어요. 다시 눌러 주세요'))
 }finally{
  X.decisions.delete(t.id);if(id)askPending.delete(id);
  ibLoad(true);cardsLoad(true);await refresh();renderDecision()
 }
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
 const el=q('#entry');el.style.height='auto';el.style.height=Math.min(innerHeight*.24,el.scrollHeight+1)+'px'
}
function promptFor(){return noAI()?'AI 를 연결하면 쓸 수 있어요':X.thread&&!draft().whole&&!draft().targets.length?'답장':draft().targets.length?'공통 요청':X.project||X.thread?tl('{1}에 메시지',X.project||tl('프로젝트')):draft().room?tl('{1}에 요청',draft().room):'메시지 입력'}
function renderControls(){
 const lock=noAI(),field=q('#entry');field.disabled=lock;field.placeholder=promptFor();q('#composer').classList.toggle('locked',lock);
 for(const b of qa('#composer .inputActions button'))b.disabled=lock;
 const d=draft(),key=currentKey(),busy=X.pending.has(key),n=d.targets.length;if(d.room&&!projectExists(d.room))d.room='';
 let label=X.thread&&!d.whole?'이 스레드':X.project?'프로젝트 전체':d.room||'프로젝트';
 if(n)label=n===1?item(d.targets[0].id)?.title||d.targets[0].title||'스레드 1개':n+'개 스레드';
 setHtml('#scope',btn('scope',label+' · 보낼 곳',`<span class="truncate">${esc(label)}</span>`+ic('chev'),'tool named'+(n||d.room||X.thread&&d.whole?' chosen':'')));
 const mine=asList(D.engines),ai=mine.find(e=>e.name===d.engine);
 if(d.engine&&mine.length&&!ai){pickAI();return}   // 고른 AI 의 연결이 끊겼다
 const who=ai?.label||AIN[aiK(d.engine)]||d.engine,hard=hardName(d.effort);
 setHtml('#engine',btn('engine','맡길 AI · '+[d.engine?who:'알아서',d.modelName,hard].filter(Boolean).join(' · '),
  (d.engine?agent(d.engine,true):'<i class="ring"></i>')+`<span class="truncate">${esc(d.modelName||who||'알아서')}</span>`+(hard?`<small${d.effort==='finish'?' class="top"':''}>${esc(hard)}</small>`:''),'tool named'));
 const loc=d.folder;
 const mode=requestLevel(d),strong=mode==='super'||mode==='mixed-super';
 setHtml('#request-mode',X.index.permission?btn('request-mode','권한 · '+modeName(mode)+(d.perm?' · 이번 요청만':' · 기본값'),
  ic('shield')+(d.perm?'<span>'+esc(modeName(mode))+'</span>':''),
  'tool'+(d.perm?' named chosen':'')+(strong?' strong':''),{},busy?' disabled':''):'');
 setHtml('#working-folder',X.index.workfolders?btn('work-folders',loc?plopFolders.short(loc)+(loc.refs?.length?' · 참고 '+loc.refs.length+'개':''):'작업 폴더 · 자동 찾기',ic('deskFolder'),'tool'+(loc?' chosen':'')):'');
 setHtml('#attached',d.files.map((f,i)=>`<span>${ic('doc')}<span class="truncate">${esc(f.file.name)}</span>${icon('remove-file',f.file.name+' 첨부 해제','x',{i})}</span>`).join(''));
 const send=q('.send');
 send.disabled=lock||busy||!(d.text.trim()||d.files.length||n&&d.targets.every(t=>t.instruction?.trim()));
 send.title=send.ariaLabel=busy?'전송 중':n?n+'개 스레드에 보내기':'보내기';
 setHtml(send,busy?mark('run'):ic('up'));
 if(lock)for(const b of qa('#composer .inputActions button'))b.disabled=true
}
function addText(s,top=false){
 const d=draft(),el=q('#entry');d.text=(top?[s,d.text]:[d.text,s]).filter(Boolean).join('\n');keepText();
 el.value=d.text;fitInput();renderControls();el.focus();el.setSelectionRange(el.value.length,el.value.length)
}
function addFiles(list){
 const d=draft(),files=[...list],bytes=files.concat(d.files.map(x=>x.file)).reduce((n,f)=>n+f.size,0);
 if(files.length+d.files.length>10||bytes>72*1024*1024){message('한 번에 10개, 모두 72MB 까지 붙일 수 있어요');return}
 if(files.some(f=>!f.size)){message('빈 파일과 폴더는 붙일 수 없어요');return}
 if(files.some(f=>f.size>(/^video\//.test(f.type)?70:20)*1024*1024)){message('파일은 20MB, 영상은 70MB 까지 붙일 수 있어요');return}
 d.files.push(...files.map(file=>({file,id:rid()})));d.shelved=true;keepFiles();renderControls()
}
async function serialized(f){
 const data=await new Promise((resolve,reject)=>{const reader=new FileReader();reader.onerror=()=>reject(reader.error);
  reader.onload=()=>resolve(String(reader.result).split(',')[1]);reader.readAsDataURL(f)});
 return {type:f.type,name:f.name,data}
}
/* 맡길 AI 와 노력은 자리(홈, 프로젝트, 스레드)마다 바꿀 때까지 이어지고, AI 마다 마지막에 고른 모델을 기억해 둔다.
   완주는 다음에 보내는 말 하나에만 붙으므로 적어 두지 않고, 보내거나 완주가 없는 모델로 옮기면 그 앞에 고른 노력(d.hard)으로 돌아간다.
   고른 노력이 그 모델에 없으면 바로 아래 것 */
function pickAI(engine='',more={}){
 const d=draft(),key=currentKey(),at=read('aiAt',{}),last=read('ai',{}),had=at[key]?.effort||'';
 const {model='',modelName=''}=last[engine]||{},now={engine,model,modelName,effort:d.effort,...more},can=hardFor(now),steps=HARD.map(h=>h[0]);
 const fit=v=>!v||!X.models||can.includes(v)?v:steps.slice(0,steps.indexOf(v)).filter(s=>can.includes(s)).pop()||'';
 d.hard=more.effort!=null&&more.effort!=='finish'?more.effort:d.hard??had;
 if(now.effort!=='finish'||X.models&&!can.includes('finish'))now.effort=fit(d.hard);
 Object.assign(d,now);
 const kept={...now,effort:fit(d.hard)};
 if(engine)last[engine]={model:now.model,modelName:now.modelName};
 if(engine||kept.effort)at[key]=kept;else delete at[key];
 write('ai',last);write('aiAt',at);renderControls()
}
function submissionData(d,p,id){
 const active=d.targets.length>0;
 const payload={text:d.text.trim()||(d.files.length?'붙인 파일을 확인해 주세요.':'')};
 const effort=d.effort==='finish'?hardFor(d).filter(v=>v!=='finish').pop():d.effort;   // 서버가 완주를 알 때까지는 그 모델의 가장 높은 노력으로
 for(const [k,v] of Object.entries({engine:d.engine,model:d.model,effort}))if(v)payload[k]=v;
 if(d.perm)payload.perm=d.perm;
 if(active)payload.targets=d.targets;
 else if(id&&!d.whole)payload.thread=id;
 else if(p||d.room)payload.room=p||d.room;
 return {path:active?roomPath(p)+'/assign':'/capture',payload}
}
async function sendRequest(){
 const d=draft(),key=currentKey(),p=X.project,id=X.thread;
 if(X.pending.has(key))return;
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
 const seenTalk=Math.max(0,...asList(D.talk).map(t=>+t.id||0));   // 사이에 끼는 소식 줄의 번호는 음수다
 X.pending.add(key);renderControls();sayAtHome('');(isHome()?sea:pond).send();
 try{
  if(X.index.workfolders){
   const existing=d.retry.folder;
   const selected=existing||await plopFolders.request(plopFolders.where(p||d.room,payload.thread,payload.text),folder,()=>key===currentKey()&&!X.popup,q('#composer'));
   if(selected===undefined)return;
   if(sig!==JSON.stringify([path,submissionData(d,p,id).payload,d.files.map(f=>f.id),plopFolders.encode(d.folder)])){
    if(key===currentKey())message('적은 글이 바뀌었어요. 다시 보내 주세요');
    return
   }
   if(selected){
    d.retry.folder=selected;payload.folder=plopFolders.encode(selected);
    // Keep an automatic match only with this exact request. A changed draft resolves afresh.
   }
  }
  if(files.length)payload.files=await Promise.all(files.map(f=>serialized(f.file)));
  const reply=await post(path,payload,files.length?90000:26000);
  const ok=payload.targets?reply?.ok===true&&reply.entry&&reply.parts?.length===payload.targets.length:
   Array.isArray(reply?.parts)||reply?.talk?.id||reply?.ok===true;
  if(!ok)throw Error('receipt');
  if(d.text===text){d.text='';keepText(key)}
  d.files=d.files.filter(f=>!files.includes(f));keepFiles(key);
  if(d.targets===targets){d.targets=[];d.whole=false}
  if(d.folder===folder)d.folder=null;
  X.near=null;   // 방금 쓴 폴더가 다음 메뉴에 나오게
  if(!p&&!id)d.room='';
  if(d.perm===mode)delete d.perm;
  if(d.effort==='finish')d.effort=read('aiAt',{})[key]?.effort||'';
  d.retry=null;
  const parts=asList(reply.parts);
  if(reply.folder?.path||payload.targets)message((reply.folder?.path?reply.folder.path.split('/').pop()+' · ':'')+(payload.targets?parts.length+'개 스레드에 보냈어요':'보냈어요'));
  if(key===currentKey()){loadDraft();q('#entry').focus();X.positions.delete(key)}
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
 }finally{X.pending.delete(key);if(key===currentKey())renderControls()}
}
function combine(entry){
 if(!X.project||X.thread)return;
 if(draft().targets.length){
  message('적던 글이 있어요. 보낼 곳을 봐 주세요');return
 }
 addText('요청 #'+entry+' 결과를 모아 완료한 내용과 남은 쟁점을 정리해 줘.')
}
