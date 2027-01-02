/* 자동화: 고른 것 하나를 한 단으로. 언제와 하는 일을 그 자리에서 고치고, 지난 기록은 눌러서 연다 */
const AU={runs:new Map(),text:null,sheets:null,sheet:null,open:'me',busy:''};
const WEEK='월화수목금토일';
/* 고친 뒤에는 반드시 고친 다음의 자료를 다시 받는다. 받는 중이면 끝나기를 기다렸다가 */
const settle=(busy,then,n=0)=>busy()&&n<200?setTimeout(()=>settle(busy,then,n+1),60):then();
/* 받자마자 그린다. 다음 차례의 새로 그리기(2초마다)를 기다리면 방금 한 일이 늦게 보인다 */
const reload=(busy,load)=>settle(busy,()=>{load(true);settle(busy,()=>{if(X.tool)renderTool()})});
const autoAgain=()=>reload(autoRead.busy,autoLoad);
const dropSched=id=>{const l=schedList(),i=l.findIndex(s=>s.id===id);if(i>=0)l.splice(i,1)};
/* 지운 것의 다음 것. 끝을 지웠으면 남은 마지막 */
const nextOf=(rows,left)=>{const i=rows.findIndex(r=>r.key===X.pick?.key&&r.id===X.pick.id),l=left();return i<0?null:l[Math.min(i,l.length-1)]||null};
const putSched=row=>{const l=schedList(),old=l.find(s=>s.id===row.id);if(old)Object.assign(old,row);else{l.push(row);l.sort((a,b)=>a.id-b.id)}};
const clock=at=>{const [h,m]=at.split(':').map(Number);return (h<12?'오전 ':'오후 ')+(h%12||12)+'시'+(m?' '+m+'분':'')};
/* 보이는 시각. clock 은 서버에도 보내는 한국어 그대로 */
const showClock=at=>{const [h,m]=at.split(':').map(Number);return ko()?clock(at):(h%12||12)+(m?':'+('0'+m).slice(-2):'')+(h<12?' AM':' PM')};
const softTime=s=>String(s||'').replace(/\b(?:[01]\d|2[0-3]):[0-5]\d\b/g,showClock);
const whenDay=v=>{const d=stamp(v);return d?dayName(v)+' '+showClock(hm(v)):''};
const line=(name,value,to='',data={})=>to
 ?btn(to,name+' 바꾸기',`<b>${name}</b><span class="grow"></span><span class="truncate">${value}</span>${ic('chev')}`,'line',data)
 :`<div class="line"><b>${name}</b><span class="grow"></span><span class="truncate">${value}</span></div>`;
const card=rows=>`<div class="card">${rows.join('')}</div>`;
const docHead=(title,acts='')=>`<header><h1>${esc(title)}</h1><span class="grow"></span>${acts}</header>`;
const askBar=(hint,label)=>`<form class="askbar" data-form="ask"><input id="auto-ask" data-id="${esc(X.pick.key+X.pick.id)}" placeholder="${esc(hint)}" aria-label="${label}" maxlength="400" autocomplete="off">${icon('au-ask','보내기','up',{},'send')}</form>`;
const chosenAuto=()=>X.tool==='auto'&&X.pick?(autos()[X.pick.key]||[]).find(t=>String(t.id)===X.pick.id):null;
const pastRow=r=>{
 const j=asList(r.jobs)[0],text=r.skipped?'건너뛰었어요':r.failed?'끝내지 못했어요':r.note||j?.title||r.title||'했어요',body=`<time>${esc(whenDay(r.at))}</time><span class="grow truncate">${esc(text)}</span>`;
 return j||r.thread?btn('au-open',text+' 열기',body+ic('fwd'),'line',{job:j?.id||0,id:r.thread||0}):`<div class="line">${body}</div>`
};
function autoDoc(){
 const {key,id}=X.pick||{key:'new'};
 if(key==='new')return newAuto();
 if(id==='__mem')return memoryDoc();
 const it=chosenAuto();if(!it)return empty('끝났거나 지운 자동화예요');
 const r=it.raw||{},open=AU.text&&AU.text.of===key+id;
 const more=key==='signal'?'':icon('au-more','더 보기','more');
 const run=key==='signal'||!it.on||r.kind==='tool'||r.event?'':btn('au-run','지금 하기',r.busy?'하는 중':'지금 하기','text soft',{},r.busy||AU.busy===key+id?'disabled':'');
 const facts=[],says=String(it.s||''),cut=says.replace(/\s*(미리 )?(?:줄을|스레드를) 열고.*$/,''),what=key==='signal'?cut===says?says:cut+' 스레드를 열어요':r.prompt||(key==='sched'?r.text||'':it.s);
 if(key==='sched'){
  loadRuns(r);
  facts.push(line('언제',esc(r.say||it.rp),'au-when'));
  facts.push(line('다음',it.on?esc(r.next_say||whenDay(r.next)):'꺼 둠'));
  if(r.project)facts.push(line('프로젝트',esc(r.project)));
  if(r.engine)facts.push(line('맡는 AI',agent(r.engine)))
 }
 if(key==='addon'){if(it.w)facts.push(line('언제',esc(softTime(it.w))));if(!it.on)facts.push(line('상태','꺼 둠'));if(r.error)facts.push(line('문제',esc(r.error)))}
 if(key==='signal'){
  if(id!=='page')facts.push(`<div class="line"><b>생기면</b><span class="grow"></span><span class="picks" role="group" aria-label="생기면">${[['ask','먼저 묻기'],['run','바로 맡기기']].map(([k,l])=>btn('au-do',l,l,r.do===k?'chosen':'',{k},`aria-pressed="${r.do===k}"`)).join('')}</span></div>`);
  if(r.error)facts.push(line('문제',esc(r.error)))
 }
 const can=key==='sched'||r.editable&&r.prompt;
 const past=key==='sched'?AU.runs.get(id)||(r.last?[{at:r.last.at||r.last,note:r.last.note||r.last.text}]:[]):key==='addon'?(r.last?.at?[{at:r.last.at,note:r.last.note,failed:r.last.ok===false}]:[]):asList(S.sigX?.recent).filter(v=>v.source===id);
 return `<div class="doc">${docHead(it.t,run+more)}${facts.length?card(facts):''}
  ${id==='server'?watchDoc():id==='page'?pagesDoc():what?`<h3>하는 일</h3>`+(open?`<div class="card"><textarea id="auto-text" data-id="${key+id}" rows="3" maxlength="2000" aria-label="하는 일">${esc(AU.text.was)}</textarea><div class="acts">${textBtn('au-text-no','취소','soft')}${textBtn('au-text-yes','저장','primary')}</div></div>`
   :card([can?btn('au-text','하는 일 고치기',`<span class="grow">${esc(what)}</span>${ic('pencil')}`,'line long'):`<div class="line long"><span class="grow">${esc(what)}</span></div>`])):''}
  ${past.length?`<h3>지난 기록</h3>`+card(past.slice(0,8).map(pastRow)):''}</div>
  ${key==='sched'?askBar('7시 반으로 바꿔 줘','말로 고치기'):key==='addon'?askBar('평일 아침 8시로 바꿔 줘','말로 고치기'):id==='server'?askBar('블로그 멈추면 알려 줘','지켜볼 서버 추가'):''}`
}
function watchDoc(){
 const x=S.sigX||{},host=u=>String(u||'').replace(/^https?:\/\//,'').replace(/^(127\.0\.0\.1|localhost):/,'포트 ').replace(/\/$/,'');
 const row=(name,sub,act)=>`<div class="line"><b class="truncate">${esc(name)}</b><small class="truncate">${esc(sub)}</small><span class="grow"></span>${act}</div>`;
 const now=asList(x.servers),found=asList(x.found);
 return (now.length?`<h3>지켜보는 서버</h3>`+card(now.map(w=>row(w.label,w.down?'꺼짐 '+(w.since||''):w.url?host(w.url):'',textBtn('au-unwatch','빼기','soft',{id:w.id})))):'')+
  (found.length?`<h3>이 Mac 에서 켜져 있는 것</h3>`+card(found.map(f=>row(f.label,host(f.url),textBtn('au-watch','지켜보기','soft',{port:f.port})))):'')
}
function pagesDoc(){
 const all=asList(S.sigX?.pages),part=(name,list,sub)=>list.length?`<h3>${name}</h3>`+card(list.map(p=>`<div class="line"><b class="truncate">${esc(p.label)}</b><small class="truncate">${esc(sub(p))}</small><span class="grow"></span>${textBtn('au-unpage','빼기','soft',{id:p.id})}</div>`)):'';
 return part('지켜보는 페이지',all.filter(p=>p.on),p=>p.lost?'읽지 못하고 있어요. 로그인이 풀렸는지 봐 주세요':p.want)+part('알려 드린 페이지',all.filter(p=>!p.on),p=>p.said||p.want)
}
/* 새 자동화: 한 줄로 말하거나, 예시를 눌러 고쳐 쓴다 */
const IDEAS=[
 ['아침 브리핑','매일 아침 8시에 오늘 일정과 날씨 정리해 줘'],['메일 요약','평일 오후 5시에 오늘 온 메일 중 답해야 할 것만 추려 줘'],
 ['주간 돌아보기','매주 일요일 저녁 8시에 이번 주 한 일과 다음 주 할 일 정리해 줘'],['구독 점검','매월 1일 아침 9시에 이번 달 나갈 구독과 결제 정리해 줘'],
 ['실패한 테스트 확인하기','평일 아침 9시에 실패한 테스트가 있으면 원인을 찾아서 고쳐 줘',1],['변경 기록','매주 금요일 오후 5시에 이번 주 바뀐 것을 변경 기록으로 써 줘',1]];
function newAuto(){
 return `<div class="doc">${docHead('새 자동화')}
  <form class="card write" data-form="new"><textarea id="auto-new" rows="2" maxlength="2000" placeholder="매일 아침 8시에 오늘 일정 정리해 줘" aria-label="새 자동화"></textarea><div class="acts">${icon('au-make','만들기','up',{},'send')}</div></form>
  <h3>예시</h3>${card(IDEAS.filter(v=>!v[2]||!easy()).map(([n,t])=>btn('au-idea',n,`<b>${n}</b><span class="grow truncate">${t}</span>`,'line idea',{t:tl(t)})))}</div>`
}
/* 나를 기억하기: 나와 프로젝트마다 한 장. 고친 만큼만 저장한다 */
function memoryDoc(){
 const list=asList(AU.sheets),s=AU.sheet,name=v=>v.kind==='project'?v.title:'나';
 if(!AU.sheets&&!AU.asked){AU.asked=true;loadSheets()}
 const note=!s?'':s.clash?'다른 곳에서 먼저 바뀌었어요':s.skip?'비밀처럼 보이는 줄 '+s.skip+'개는 빼고 저장했어요':'';
 return `<div class="doc">${docHead('나를 기억하기')}
  ${list.length>1?`<div class="tabsrow">${list.map(v=>btn('au-sheet',name(v),esc(name(v)),'tab '+(AU.open===v.id?'chosen':''),{k:v.id},`aria-pressed="${AU.open===v.id}"`)).join('')}</div>`:''}
  ${s?.error?empty('불러오지 못했어요','',textBtn('au-sheet','다시 불러오기','',{k:AU.open})):!s?loadable():
   `<p class="note muted">한 줄에 하나씩 적으면 다음 대화부터 반영돼요. 줄 끝에 (고정)을 붙이면 항상 반영돼요.</p>
   <div id="auto-sheet" class="sheets">${sheetParts(s.text).parts.map((p,i)=>`${p.name?`<h3>${esc(p.name)}</h3>`:''}<textarea data-id="${esc(AU.open+s.turn+'-'+i)}" rows="${Math.max(1,p.text.split('\n').length)}" spellcheck="false" aria-label="${esc(p.name||'기억')}" placeholder="${esc(SHEET_HINT[p.name]||'')}">${esc(p.text)}</textarea>`).join('')}</div>
   <div class="sheet-end"><span class="muted grow">${esc(note)}</span>${s.clash?textBtn('au-sheet','다시 불러오기','soft',{k:AU.open}):btn('au-sheet-save','저장','저장','text primary',{},'disabled')}</div>`}</div>`
}
const SHEET_HINT={'기준':'예: 보고서는 한 장으로','답하는 방식':'예: 짧게, 해요체로','자리':'예: 사진은 바탕 화면의 사진 폴더','나에 대해':'예: 부르는 이름, 하는 일'};
/* <! 를 그대로 적으면 브라우저가 화면 글의 주석으로 읽는다. 파일은 마크다운 한 장이다. 제목과 안내는 감춰 두고 칸마다 줄만 보였다가, 저장할 때 도로 붙인다 */
function sheetParts(text){
 const head=/^\s*(?:# .*\n+)?(?:<[!]--[\s\S]*?-->\s*)?/.exec(text)[0],parts=[{name:'',mark:'',lines:[]}];
 for(const l of text.slice(head.length).split('\n')){
  const m=/^#{2,6}\s*(.+?)\s*#*$/.exec(l);
  if(m)parts.push({name:m[1],mark:l,lines:[]});else parts.at(-1).lines.push(l.replace(/^- /,''))
 }
 if(parts.length>1&&!parts[0].lines.join('').trim())parts.shift();
 return {head,parts:parts.map(p=>({name:p.name,mark:p.mark,text:p.lines.join('\n').trim()}))}
}
/* 칸에 적힌 것으로 다시 한 장을 짓는다 */
function sheetText(){
 const {head,parts}=sheetParts(AU.sheet.text),boxes=qa('#auto-sheet textarea');
 const lines=v=>v.split('\n').filter(l=>l.trim()).map(l=>/^(\s*[-*+•]\s|\s*\d{1,3}[.)]\s|#)/.test(l)?l:'- '+l).join('\n');
 return head+parts.map((p,i)=>[p.mark,lines(boxes[i]?.value??p.text)].filter(Boolean).join('\n')).join('\n\n')+'\n'
}
async function loadSheets(){
 try{const r=await jget('/memory');AU.sheets=asList(r.sheets).length?r.sheets:[{id:'me',kind:'me'}]}catch{AU.sheets=[{id:'me',kind:'me'}]}
 if(!AU.sheets.some(v=>v.id===AU.open))AU.open=AU.sheets[0].id;
 loadSheet(AU.open)
}
/* 새로 받은 글은 적던 칸을 덮는다. 뺀 줄만 있었으면 판이 그대로라, 판으로는 새로 받은 줄 모른다 */
const page=s=>({...s,turn:AU.turn=(AU.turn||0)+1});
async function loadSheet(id){
 AU.open=id;AU.sheet=null;renderTool();
 try{const r=await jget('/memory/'+encodeURIComponent(id));if(AU.open===id)AU.sheet=page({text:String(r.text||''),ver:r.ver,hint:r.hint})}catch{if(AU.open===id)AU.sheet={error:true}}
 renderTool()
}
async function saveSheet(){
 const s=AU.sheet,box=q('#auto-sheet');if(!s||!box||s.saving)return;
 const text=sheetText();s.saving=true;q('[data-do=au-sheet-save]').disabled=true;
 try{const r=await post('/memory/'+encodeURIComponent(AU.open),{text,ver:s.ver});if(AU.sheet!==s)return;AU.sheet=page({text:r.text??text,ver:r.ver,hint:s.hint,skip:asList(r.skipped).length});message('저장했어요')}
 catch(e){s.saving=false;if(e.status===409)s.clash=true;else{message(failure(e,'저장하지 못했어요'));sheetDirty()}}
 renderTool()
}
function sheetDirty(){const b=q('[data-do=au-sheet-save]'),t=qa('#auto-sheet textarea');if(b&&t.length)b.disabled=t.every(el=>el.value===el.defaultValue)}
/* 지난 기록은 한 번 더 돌거나 그 일이 끝났을 때만 다시 받는다 */
async function loadRuns(r){
 const mark=[r.id,r.runs,r.health,r.last?.at,r.last?.note].join();if(AU.ran===mark)return;AU.ran=mark;
 try{const got=await jget('/schedule/'+r.id+'/runs');AU.runs.set(String(r.id),asList(got.runs||got.items));renderTool()}catch{if(AU.ran===mark)AU.ran=''}
}
/* 언제: 되풀이를 고르고 시각을 적는다. 서버에는 읽는 말 그대로 보낸다. 날짜는 해까지 보내야 지난 날을 내년으로 읽지 않는다 */
const REPEAT=()=>[['day','매일'],['week','평일'],['days',ko()?'요일':'Days'],['month','매달'],['every','간격'],['once','한 번']];
const unit=(n,u)=>ko()?n+u:n;   // 다른 언어에서는 고르는 칸에 숫자만
/* 고르기로 다 나타낼 수 없는 되풀이(격주, 30분마다, 다른 나라 시간)는 k 를 비워 둔다. 짐작해서 채우면 저장할 때 바뀌어 버린다 */
function readWhen(it){
 const r=it.raw?.rule||{},next=String(it.raw?.next||''),w={k:'',at:r.at||(next.match(/(\d\d:\d\d)/)||[])[1]||'08:00',days:[0],day:1,gap:3,date:next.slice(0,10)},days=asList(r.days);
 if(r.tz||r.win||r.nth||r.every>1||r.event)return w;
 if(r.type==='daily')w.k='day';
 if(r.type==='weekly'&&days.length){w.k=days.join('')==='01234'?'week':'days';w.days=[...days]}
 if(r.type==='monthly'&&r.day>0){w.k='month';w.day=r.day}
 if(r.type==='every'&&!days.length&&r.min%60===0){w.k='every';w.gap=r.min/60}
 if(r.type==='once')w.k='once';
 return w
}
const sayWhen=w=>({day:'매일 '+clock(w.at),week:'평일 '+clock(w.at),days:'매주 '+[...w.days].sort().map(n=>WEEK[n]).join('·')+'요일 '+clock(w.at),
 month:'매월 '+w.day+'일 '+clock(w.at),every:w.gap+'시간마다',once:w.date.split('-').map((n,i)=>+n+'년월일'[i]).join(' ')+' '+clock(w.at)})[w.k];
const timeRow=at=>{
 const [h,m]=at.split(':').map(Number),opt=(v,l,on)=>`<option value="${v}" ${on?'selected':''}>${l}</option>`;
 return `<div class="line"><b>시각</b><span class="grow"></span><span class="picks" role="group" aria-label="오전 오후">${[['am','오전'],['pm','오후']].map(([k,l])=>btn('au-w',l,l,(h<12)===(k==='am')?'chosen':'',{k,f:'half'},`aria-pressed="${(h<12)===(k==='am')}"`)).join('')}</span>
  <select id="w-h" aria-label="시">${Array.from({length:12},(_,n)=>opt(n+1,unit(n+1,'시'),(h%12||12)===n+1)).join('')}</select><select id="w-m" aria-label="분">${[...new Set([...Array(12).keys()].map(n=>n*5).concat(m))].sort((a,b)=>a-b).map(n=>opt(n,unit(('0'+n).slice(-2),'분'),m===n)).join('')}</select></div>`
};
const setClock=(w,pm,h12,m)=>{w.at=('0'+(h12%12+(pm?12:0))).slice(-2)+':'+('0'+m).slice(-2)};
function whenBody(w){
 const more={days:`<div class="week" role="group" aria-label="요일">${[...WEEK].map((c,n)=>btn('au-w',c+'요일',ko()?c:tl(c+'요일').slice(0,3),w.days.includes(n)?'chosen':'',{n,f:'days'},`aria-pressed="${w.days.includes(n)}"`)).join('')}</div>`,
  month:`<label class="line"><b>날</b><span class="grow"></span><select id="w-day" aria-label="날">${Array.from({length:31},(_,n)=>`<option value="${n+1}" ${w.day===n+1?'selected':''}>${unit(n+1,'일')}</option>`).join('')}</select></label>`,
  every:`<label class="line"><b>간격</b><span class="grow"></span><select id="w-gap" aria-label="간격">${[...new Set([1,2,3,4,6,8,12,w.gap])].sort((a,b)=>a-b).map(n=>`<option value="${n}" ${w.gap===n?'selected':''}>${n}시간마다</option>`).join('')}</select></label>`,
  once:`<label class="line"><b>날짜</b><span class="grow"></span><input type="date" id="w-date" aria-label="날짜" value="${esc(w.date)}"></label>`}[w.k]||'';
 return `<div class="picks wide" role="group" aria-label="반복">${REPEAT().map(([k,l])=>btn('au-w',l,l,w.k===k?'chosen':'',{k,f:'k'},`aria-pressed="${w.k===k}"`)).join('')}</div>${more}
  ${!w.k||w.k==='every'?'':timeRow(w.at)}`
}
function openWhen(){
 const it=chosenAuto();if(!it)return;
 const p=popup('when','언제',whenBody(readWhen(it)),dialogActions('au-when-save','저장'));p.when=readWhen(it);p.it=it
}
function setWhen(d){
 const p=X.popup,w=p?.when;if(!w)return;
 const [h,m]=w.at.split(':').map(Number);
 if(d.f==='k')w.k=d.k;
 if(d.f==='half')setClock(w,d.k==='pm',h%12||12,m);
 if(d.f==='days'){const n=+d.n;w.days=w.days.includes(n)?w.days.filter(v=>v!==n):w.days.concat(n);if(!w.days.length)w.days=[n]}
 setHtml('#dialog-body',whenBody(w));q(d.f!=='days'?`[data-do=au-w][data-k=${d.k}]`:`[data-do=au-w][data-n="${d.n}"]`)?.focus()
}
function whenInput(e){
 const w=X.popup?.when,t=e.target;if(!w)return;
 const [h,m]=w.at.split(':').map(Number);
 if(t.id==='w-h')setClock(w,h>=12,+t.value,m);if(t.id==='w-m')setClock(w,h>=12,h%12||12,+t.value);if(t.id==='w-day')w.day=+t.value;if(t.id==='w-gap')w.gap=+t.value;if(t.id==='w-date'&&t.value)w.date=t.value
}
/* "7시 반으로 바꿔 줘"처럼 때만 말하면 되풀이는 그대로 두고 시각만 옮긴다 */
function spokenWhen(text,it){
 const t=text.replace(/(으로|로)?\s*(바꿔|고쳐|옮겨|해)?\s*(줘|주세요)?[.!]?$/,'').trim(),w=readWhen(it);
 const en=text.replace(/^(change|move|switch|set|make|push)\s+(it\s+)?(to\s+)?/i,'').match(/^(?:at\s+)?(\d{1,2})(?::(\d\d))?\s*(am|pm)[.!]?$/i);
 if(en&&+en[1]<=12&&w.k&&w.k!=='every'){setClock(w,/pm/i.test(en[3]),+en[1],+en[2]||0);return sayWhen(w)}
 if(/^(매일|평일|주말|매주|매달|매월|\d+시간마다)/.test(t))return /\d\s*시/.test(t)?t:w.k==='every'?'':t+' '+clock(w.at);
 const m=t.match(/^(오전|오후|아침|저녁|밤|낮|새벽)?\s*(\d{1,2})시\s*(반|(\d{1,2})분)?$/);if(!m||+m[2]>24||!w.k||w.k==='every')return '';
 let h=+m[2]%24;const late=/오후|저녁|밤|낮/.test(m[1]||'')||!m[1]&&+w.at.slice(0,2)>=12;
 if(h<12&&late)h+=12;else if(h===12&&/오전|새벽|밤/.test(m[1]||''))h=0;
 w.at=('0'+h).slice(-2)+':'+('0'+(m[3]==='반'?30:+m[4]||0)).slice(-2);return sayWhen(w)
}
const sayAgain=w=>w+(/[일분]$/.test(w)?'으로':'로');
const editAuto=async(id,body)=>{const r=await post('/schedule/'+id,body),it=r?.item;if(it){const old=schedList().find(s=>s.id===it.id);if(old)Object.assign(old,it)}refresh();renderTool()};
async function autoAct(a,d){
 const it=chosenAuto(),{key,id}=X.pick||{};
 if(a==='when')openWhen();
 if(a==='w')setWhen(d);
 if(a==='when-save'){
  const p=X.popup;if(!p?.when||p.saving)return;if(!p.when.k){dismiss();return}p.saving=true;
  try{await editAuto(p.it.id,{when:sayWhen(p.when)});if(X.popup===p)dismiss();message('바꿨어요')}
  catch(e){p.saving=false;message(e.status===400?'이미 지난 때예요. 다른 때를 골라 주세요':failure(e,'바꾸지 못했어요'))}
 }
 if(a==='text'){AU.text={of:key+id,was:it.raw.prompt||it.raw.text||''};renderTool();const t=q('#auto-text');t.focus();t.setSelectionRange(t.value.length,t.value.length)}
 if(a==='text-no'){AU.text=null;renderTool();q('[data-do=au-text]')?.focus()}
 if(a==='text-yes'){
  const text=q('#auto-text').value.trim(),was=AU.text;if(text.length<2){message('하는 일을 적어 주세요');return}
  try{if(key==='sched')await editAuto(it.id,{text});else{await post('/addons/'+encodeURIComponent(it.id),{prompt:text});autoAgain()}if(AU.text===was)AU.text=null;message('저장했어요');renderTool()}
  catch(e){message(failure(e,'저장하지 못했어요'))}
 }
 if(a==='run'){
  AU.busy=key+id;renderTool();
  try{await post(key==='sched'?'/schedule/'+it.id+'/run':'/addons/'+encodeURIComponent(it.id)+'/run',{});message('지금 할게요');refresh();if(key!=='sched')autoAgain()}
  catch(e){message(failure(e,'시작하지 못했어요'))}
  setTimeout(()=>{AU.busy='';renderTool()},900)
 }
 if(a==='more')popup('auto-more',it.t,option('au-delete','지우기','trash'));
 if(a==='delete'){
  const path=key==='sched'?'/schedule/'+it.id:'/addons/'+encodeURIComponent(it.id),rows=autoRows();
  try{
   const r=await post(path+(key==='sched'?'/cancel':'/delete'),{});
   if(key==='sched')dropSched(it.id);else S.addons=asList(r?.addons).length?r.addons:S.addons.filter(v=>v.id!==it.id);
   showTool('auto',nextOf(rows,autoRows),'pop');refresh();
   message('지웠어요',async()=>{
    if(key==='addon'){const b=await post(path+'/restore',{});if(b?.addons)S.addons=b.addons;autoAgain()}
    else{
     // 삭제 직전 상태는 본체가 보관한다. 이전 목록의 스위치로 켰다가 다시 끄지 않는다.
     const b=await post(path+'/resume',{undo:true});
     if(b?.item)putSched(b.item);
     refresh()
    }
    showTool('auto',{key,id},'pop')
   })
  }catch(e){message(e.status===409?'지금 하고 있어요. 끝난 뒤 지워 주세요':failure(e,'지우지 못했어요'))}
 }
 if(a==='do'){const was=it.raw.do;it.raw.do=d.k;renderTool();try{sigUse(await post('/signals/source/'+encodeURIComponent(id),{do:d.k}))}catch(e){it.raw.do=was;message(failure(e,'바꾸지 못했어요'))}renderTool()}
 const signal=async(path,body)=>{const r=await post('/signals/server/'+path,body,15000);sigUse(r);renderTool();return r};
 if(a==='watch'){
  const f=asList(S.sigX?.found).find(v=>String(v.port)===d.port);if(!f)return;
  try{await signal('add',{label:f.label,url:f.url});message('지켜볼게요')}catch(e){message(failure(e,'추가하지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 }
 if(a==='unwatch'){
  try{const g=(await signal(encodeURIComponent(d.id)+'/remove',{}))?.removed;message('뺐어요',g?.url?()=>signal('add',{label:g.label,url:g.url}):null)}
  catch(e){message(failure(e,'빼지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 }
 if(a==='unpage'){
  const send=async(path,body)=>{const r=await post('/signals/page'+path,body,15000);sigUse(r);renderTool();return r};
  try{const g=(await send('/'+d.id+'/remove',{}))?.removed;message('뺐어요',g?.on?()=>send('',{url:g.url,title:g.title,want:g.want,every:g.every}):null)}
  catch(e){message(failure(e,'빼지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 }
 if(a==='open'){
  const t=+d.id?item(+d.id):madeOwner(d.job);
  if(t)visit(t.project,t.id);else if(+d.job)auxiliary('made',()=>openJobResult(+d.job),{title:'결과',one:true});else message('이 기록의 스레드는 지워졌어요')
 }
 if(a==='idea'){const t=q('#auto-new');t.value=d.t;t.focus();t.setSelectionRange(t.value.length,t.value.length)}
 if(a==='make')makeAuto();
 if(a==='ask')sendAsk();
 if(a==='sheet')loadSheet(d.k);
 if(a==='sheet-save')saveSheet()
}
/* 때가 든 말은 바로 예약으로, 아니면 홈에서 맡긴 것처럼 plop 이 알아서 만든다 */
async function makeAuto(){
 const box=q('#auto-new'),text=box?.value.trim();if(!text||box.disabled)return;
 box.disabled=true;
 try{
  const r=await post('/schedule',{text});box.value='';
  if(r?.item){putSched(r.item);showTool('auto',{key:'sched',id:r.item.id})}
  refresh();message('만들었어요')
 }catch(e){
  if(e.status===400){goHome();const t=q('#entry');t.value=text;t.dispatchEvent(new Event('input',{bubbles:true}));sendRequest()}
  else message(failure(e,'만들지 못했어요'))
 }finally{box.disabled=false}
}
/* 아래 적는 칸은 메모와 자동화가 함께 쓴다. 단추로 보내든 Enter 로 보내든 같은 곳으로 간다 */
const sendAsk=()=>X.tool==='memo'?memoSay():askAuto();
async function askAuto(){
 const box=q('#auto-ask'),text=box?.value.trim(),it=chosenAuto(),{key,id}=X.pick||{};if(!text||!it||box.disabled)return;
 box.disabled=true;
 try{
  if(id==='server'){const r=await post('/signals/server/say',{text});sigUse(r);message(r?.say||'지켜볼게요')}
  else if(key==='addon'){const r=await post('/addons/'+encodeURIComponent(id)+'/edit',{text});addonUse(r);message(r?.note||'고쳤어요')}
  else{
   /* 때만 말했으면 그대로 바꾸고, 아니면 plop 이 읽고 고친다 */
   const when=spokenWhen(text,it);
   if(when){await editAuto(it.id,{when});message(sayAgain(when)+' 바꿨어요')}
   else{const r=await post('/capture',{text:it.id+'번 예약 '+text,from:'hub',rid:rid()});message(r?.say||'말씀대로 고칠게요');refresh()}
  }
  box.value=''
 }catch(e){message(e.plop?e.message:failure(e,'고치지 못했어요. 조금 다르게 말해 주세요'))}
 finally{box.disabled=false;box.focus();renderTool()}
}
