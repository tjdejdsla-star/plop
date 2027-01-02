// Dialogs are local to the active workspace. Typing in a filter never redraws
// its parent, and a late response cannot replace a newer dialog.
function popup(type,title,content,footer='',wide=false){
 if(light.on())light.stop(false);
 const layer=q('#layer'),quick=['mode','super','engine','folder','room','attach','issues','site'].includes(type);
 if(layer.hidden)X.focused=quick?q('#entry'):ui.activeElement;
 X.popup?.release?.();
 X.popup={type,key:currentKey()};
 layer.hidden=false;q('#shell').inert=true;
 layer.innerHTML=`<section class="sheet ${wide?'wide':''}" role="dialog" aria-modal="true" aria-labelledby="dialog-title">
  <header ${title?'':'hidden'}><h2 id="dialog-title">${esc(title||'고르기')}</h2><div class="grow"></div>${icon('dismiss','닫기','x')}</header>
  <div id="dialog-body">${content}</div>${footer?'<div id="dialog-actions">'+footer+'</div>':''}</section>`;
 X.popup.release=anchorSheet(type,layer);
 (q('[autofocus]',layer)||q('input,textarea',layer)||q('button',layer))?.focus({preventScroll:true});
 return X.popup
}
function dismiss(focus=true){
 if(!X.popup)return;
 X.popup.release?.();X.popup.controller?.abort();clearTimeout(X.popup.searchTimer);X.popup=null;
 const layer=q('#layer');layer.hidden=true;delete layer.dataset.at;delete layer.dataset.find;layer.replaceChildren();q('#shell').inert=false;
 if(focus&&X.focused?.isConnected)X.focused.focus({preventScroll:true});
 X.focused=null
}
function option(a,label,n='',data={},extra='',right=''){
 return btn(a,label,`${!n?'':n.charAt(0)==='<'?n:ic(n)}<span class="grow"><b class="truncate">${esc(label)}</b>${extra?'<small>'+esc(extra)+'</small>':''}</span>${right}`,'option',data)
}
function dialogActions(a,title){return textBtn('dismiss','취소','soft')+textBtn(a,title,'primary')}
function projectMenu(){
 popup('projects','프로젝트',option('general','홈에서 맡기기',symbol(),{},'',!X.project&&!X.thread?ic('check'):'')+names().filter(Boolean).map(p=>option('project',p||'그 밖의 일','deskFolder',{p},'',p===X.project?ic('check'):summary(group(p)))).join('')+
  option('new-project','새 프로젝트','plus'))
}
function projectForm(){
 popup('create','새 프로젝트',`<label class="field">이름<input maxlength="40" id="project-name" autofocus placeholder="프로젝트 이름"></label>
 <label class="field">설명<textarea id="project-about" rows="4" placeholder="선택 사항"></textarea></label>`,dialogActions('create','만들기'))
}
async function createProject(){
 const p=q('#project-name').value.trim(),about=q('#project-about').value.trim();
 if(!p){q('#project-name').focus();return}
 if(projectExists(p)){message('같은 이름의 프로젝트가 있어요');return}
 const sheet=X.popup;
 const data=await post('/projects',{name:p,about});
 await refresh();
 if(sheet!==X.popup)return;
 if(!data.ok){message('만들었는지 확인하지 못했어요. 목록을 봐 주세요');return}
 dismiss(false);visit(data.project?.name||p)
}
function scopePicker(newThread=false){
 if(newThread&&!X.from?.isConnected)X.from=qa('[data-do=new]').find(b=>b.getClientRects().length)||null;
 if(!X.project&&!newThread){
  const d=draft();
  popup('room','보낼 프로젝트',option('set-room','자동','',{p:''},'',!d.room?ic('check'):'')+names().filter(Boolean).map(p=>option('set-room',p,'',{p},'',p===d.room?ic('check'):'')).join(''));
  return
 }
 if(!X.project){
  popup('choose','프로젝트 선택',names().filter(Boolean).map(p=>option('choose-project',p,'deskFolder',{p,create:+newThread})).join('')+
   option('new-project','새 프로젝트','plus')+option('general','홈에서 맡기기',symbol()));
  return
 }
 const d=draft(),targets=newThread?[{title:'',instruction:'',engine:''}]:d.targets.map(t=>({...t}));
 const sheet=popup('scope',newThread?'새 스레드':'보낼 곳',
  `${!newThread&&group(X.project).length>6?'<label class="searchbox">'+ic('search')+'<input id="scope-filter" placeholder="스레드 찾기" aria-label="스레드 찾기"></label>':''}<div id="choices"></div><div id="instructions"></div>`,
  dialogActions('set-scope',newThread?'시작하기':'선택 완료'),true);
 sheet.targets=targets;sheet.create=newThread;sheet.whole=!X.thread||d.whole;
 drawScope();if(newThread)q('[data-title]')?.focus()
}
function engineOptions(selected){
 return '<option value="">알아서</option>'+asList(D.engines).filter(e=>e.ok!==false).map(e=>`<option value="${esc(e.name)}" ${e.name===selected?'selected':''}>${esc(e.label||e.name)}</option>`).join('')
}
function filterChoices(){
 const query=q('#scope-filter')?.value.normalize().toLowerCase().trim();
 for(const b of qa('#choices [data-do=target]'))b.hidden=!!query&&!b.textContent.normalize().toLowerCase().includes(query)
}
function drawScope(){
 const oldScroll=q('.choice-list')?.scrollTop||0;
 const targets=X.popup.targets,rows=group(X.project),has=id=>targets.some(t=>t.id===id),whole=!targets.length&&X.popup.whole,here=!targets.length&&!X.popup.whole;
 if(X.popup.create)setHtml('#choices','');
 else setHtml('#choices',`<div class="choice-list">
  ${X.thread?btn('thread-only','이 스레드만',ic('room')+'이 스레드만<span class="grow"></span>'+(here?ic('check'):''),'option '+(here?'chosen':''),{},'aria-pressed="'+here+'"'):''}
  ${btn('all-targets','프로젝트 전체',ic('deskFolder')+'프로젝트 전체<span class="grow"></span>'+(whole?ic('check'):''),'option '+(whole?'chosen':''),{},'aria-pressed="'+whole+'"')}
  ${rows.map(t=>btn('target',t.title,`<span class="check">${has(t.id)?ic('check'):''}</span><span class="truncate grow">${displayName(t)}</span>${sign(t.phase)}`,'option '+(has(t.id)?'chosen':''),{id:t.id,focus:'target'+t.id},'aria-pressed="'+has(t.id)+'"')).join('')}
  ${option('add-target','새 스레드','plus')}</div>`);
 filterChoices();if(q('.choice-list'))q('.choice-list').scrollTop=oldScroll;
 setHtml('#instructions',targets.map((t,i)=>`<div class="per-thread"><div class="row">
  ${t.id?`<b class="truncate grow">${item(t.id)?displayName(item(t.id)):'스레드를 봐 주세요'}</b>`:`<input data-title="${i}" class="grow" placeholder="새 스레드 이름" maxlength="40" aria-label="새 스레드 이름" value="${esc(t.title)}">`}
  <select data-engine="${i}" aria-label="스레드에 맡길 AI">${engineOptions(t.engine)}</select>
  ${icon('remove-target','선택 해제','x',{i})}</div>
  <textarea rows="2" data-instruction="${i}" maxlength="8000" aria-label="${esc(item(t.id)?.title||'새 스레드')} 개별 요청" placeholder="${X.popup.create?'맡길 일':'개별 요청'}">${esc(t.instruction)}</textarea></div>`).join('')+(X.popup.create?option('add-target','하나 더','plus'):''))
}
function changeTarget(d,mode){
 const s=X.popup,idx=s.targets.findIndex(t=>t.id===+d.id);
 if(mode==='all-targets'||mode==='thread-only'){s.targets=[];s.whole=mode==='all-targets'}
 else if(mode==='remove-target')s.targets.splice(+d.i,1);
 else if(idx>=0&&mode==='target')s.targets.splice(idx,1);
 else{
  if(s.targets.length>=X.index.assignmentLimit){message('한 번에 '+X.index.assignmentLimit+'개까지 나눌 수 있어요');return}
  s.targets.push({...(mode==='add-target'?{title:''}:{id:+d.id}),instruction:'',engine:''})
 }
 drawScope();
 if(mode==='add-target')qa('[data-title]').at(-1)?.focus()
}
function commitScope(){
 const targets=X.popup.targets;
 for(const [i,t] of targets.entries()){
  if(!t.id&&!t.title.trim()){q('[data-title="'+i+'"]').focus();message('새 스레드 이름을 적어 주세요');return}
  if(t.id&&item(t.id)?.project!==X.project){message('스레드를 옮겼어요');return}
 }
 const go=X.popup.create;
 if(go){const i=targets.findIndex(t=>!t.instruction.trim());if(!targets.length||i>=0){q('[data-instruction="'+i+'"]')?.focus();message('맡길 일을 적어 주세요');return}}
 if(currentKey()!==X.popup.key){dismiss();message('대화가 바뀌었어요. 다시 골라 주세요');return}
 draft().whole=!!X.thread&&!targets.length&&X.popup.whole;dismiss(false);
 draft().targets=targets.map(t=>t.id?t:{...t,title:t.title.trim()});renderControls();q('#entry').focus();if(go)return sendRequest()
}
const SMALL=['attach','issues','site','mode','super','folder','room','layout','filter','keys','options','device','device-size','engine','pick-job','projects','choose','scope','note','meta','create','when','auto-more'];
function anchorSheet(type,layer){
 let from=X.from;const sheet=q('.sheet',layer);X.from=null;X.anchor=from;delete layer.dataset.at;
 if(!SMALL.includes(type)||!from?.isConnected||!from.getClientRects().length||layer.contains(from))return null;
 layer.dataset.at=type;
 const box=from.parentElement.id;
 const put=()=>{
  if(!from.isConnected)from=box&&q('#'+box+' button')||from;   // 고른 것이 보이게 단추를 새로 그렸다
  if(!from.isConnected||!sheet.isConnected)return;
  const o=layer.getBoundingClientRect(),z=o.width/layer.offsetWidth||1,b=from.getBoundingClientRect(),c=from.closest('#composer')?.getBoundingClientRect();
  const W=layer.offsetWidth,H=layer.offsetHeight,x=(b.left-o.left)/z,w=b.width/z,top=((c||b).top-o.top)/z,end=((c||b).bottom-o.top)/z;
  const up=c||top>H*.6,room=up?top-16:H-end-16;
  sheet.style.maxHeight=Math.min(560,room)+'px';
  /* 입력창의 메뉴는 입력창 너비 안에서, 나머지는 누른 단추 쪽 끝에 맞춘다 */
  const S=sheet.offsetWidth,far=c?(c.right-o.left)/z-S:W-S-8;
  sheet.style.left=clamp(8,c?Math.min(x,Math.max(far,(c.left-o.left)/z)):x+w/2>W*.55?x+w-S:x,W-S-8)+'px';
  sheet.style.top=(up?top-sheet.offsetHeight-8:end+6)+'px'
 };
 put();const seen=new ResizeObserver(put);seen.observe(sheet);seen.observe(layer);
 return ()=>seen.disconnect()
}
async function receipt(entry){
 const p=X.project,sheet=popup('receipt','요청과 결과',loadable(),' ',true);
 try{
  const data=await jget(roomPath(p)+'/requests/'+entry);
  if(X.popup!==sheet)return;
  setHtml('#dialog-body',requestContext(data.requestContext)+data.results.map(r=>`<section class="block">
   <h3>${agent(r.engine)}${esc(r.title)}${mark(r.status)}</h3><p>${esc(resultProgress(r))}</p><p>${esc(r.request)}</p>
   ${r.text||['failed','canceled'].includes(r.status)?`<b>${r.status==='failed'?'중단 사유':r.status==='canceled'?'취소됨':'결과'}</b><p>${esc(r.text||'')}</p>`:''}
   ${textBtn('look','옆에서 보기','soft',{id:r.line,job:r.job})} ${textBtn('thread','대화 열기','',{id:r.line})}</section>`).join(''));
  setHtml('#dialog-actions',resultCounts(data.results).combine?textBtn('combine','결과 모아 묻기','primary',{entry}):textBtn('dismiss','닫기','primary'))
 }catch{if(X.popup===sheet)setHtml('#dialog-body',empty('보낸 말이 없어요'))}
}
function searchDialog(files=false){
 const s=popup('search',files?'파일 내용 검색':'찾기',
  `<label class="searchbox">${ic('search')}<input id="query" placeholder="${files?'현재 폴더에서 찾기':'이름이나 할 일로 찾기'}" autocomplete="off" autofocus></label>
  <div id="matches"></div><div id="chats"></div><div id="hits"></div>
  <button type="button" class="option" data-do="append-query" hidden>${ic('plus')}<b></b></button>`,'',true);
 s.onlyFiles=files;q('#layer').dataset.find='1';if(!files)digLoad();search('')
}
function search(value){
 const only=/^\s*>/.test(value),word=value.replace(/^\s*>/,'').trim().toLowerCase(),s=X.popup;
 s.controller?.abort();s.controller=new AbortController();clearTimeout(s.searchTimer);
 const add=q('[data-do="append-query"]'),entry=q('#entry');
 add.hidden=!word||only||s.onlyFiles||s.key!==currentKey()||!entry?.getClientRects().length||entry.disabled||entry.readOnly;
 if(!add.hidden)add.querySelector('b').textContent=entry.value.trim()?'초안 끝에 추가':'입력칸에 넣기';
 const match=(...arr)=>arr.join(' ').toLowerCase().includes(word);
 const projects=names().filter(p=>p&&word&&match(p)).slice(0,5),threads=ids().filter(t=>match(t.title,t.project,t.engine,t.sub)).slice(0,word?10:7),
 results=!word?[]:made().filter(f=>match(f.t,f.p)&&!threads.some(t=>t.job===+f.id)).slice(0,5);
 const memos=!word?[]:digAll().filter(({tab,sub,d})=>!(tab==='found'&&d.kept)&&match(d.title,d.name,d.src,d.say,d.one,d.sum,d.why)).slice(0,8),autosHit=!word?[]:autoRows().map(r=>({...r,t:(autos()[r.key]||[]).find(v=>String(v.id)===r.id)})).filter(r=>r.t&&match(r.t.t)).slice(0,5);
 const common=projects.map(p=>option('project',p,'deskFolder',{p})).join('')+threads.map(threadOption).join('');
 const files=results.map(r=>option('look',r.t,'doc',{job:r.id},r.p)).join('');
 const notes=memos.map(({tab,sub,d})=>option('memo-one',d.title,'note',{key:'memo',id:d.key},sub==='bin'?'휴지통':digTab(tab))).join('')+autosHit.map(r=>option('manage-auto',r.t.t,'loop',{key:r.key,id:r.id},r.key==='sched'?r.t.raw?.say:'')).join('');
 const cmds=CMDS().filter(c=>!word||[c[0],tl(c[0])].some(v=>flat(v).includes(flat(word)))),sets=only?[]:findSettings(word).slice(0,6),show=only?cmds:word?cmds.slice(0,5):common?[]:cmds.slice(0,10);
 const part=(name,html)=>html?`<h3>${name}</h3>`+html:'';
 setHtml('#matches',s.onlyFiles?'':(only?'':word?part('프로젝트와 스레드',common)+part('만든 것',files)+part('메모와 자동화',notes):part('최근',common))+part('명령',show.map(cmdRow).join(''))+part('설정',sets.map(setRowHit).join(''))||'<p class="muted">찾은 것이 없어요</p>');
 q('#matches button,#hits button')?.classList.add('at');setHtml('#hits','');
 clearTimeout(s.chatTimer);setHtml('#chats','');
 if(word.length>1&&!only&&!s.onlyFiles)s.chatTimer=setTimeout(()=>jget('/chats?'+new URLSearchParams({q:word}),s.controller.signal).then(v=>{
  const rows=asList(v?.items).slice(0,5);if(X.popup!==s||!rows.length)return;
  setHtml('#chats','<h3>다른 앱에서 하던 대화</h3>'+rows.map(chatRow).join(''));if(!q('#matches button'))setHtml('#matches','')
 }).catch(()=>{}),260);
 if(!outputPlace()||!word||only||!s.onlyFiles&&(easy()||!inWork()))return;
 const query=new URLSearchParams({where:outputPlace(),path:s.onlyFiles?X.folder:'',q:value.trim(),max:'30'});
 s.searchTimer=setTimeout(async()=>{
  const c=s.controller;
  try{
   const v=await jget('/files/search?'+query,c.signal);if(X.popup!==s||c.signal.aborted)return;
   const rows=asList(v.hits).map(h=>option('hit',h.path+' · '+h.line,'doc',{path:h.path,line:h.line},String(h.text).slice(0,150))).join('');
   if(rows&&!q('#matches button'))setHtml('#matches','');
   setHtml('#hits',`<h3>현재 작업의 파일</h3>${rows||'<p class="muted">찾은 것이 없어요</p>'}`)
  }catch{if(!c.signal.aborted&&X.popup===s)setHtml('#hits','<p class="muted">파일에서 찾지 못했어요</p>')}
 },260)
}
/* 스레드·프로젝트·메모의 … 과 오른쪽 누르기: 아이폰과 같은 메뉴를 그림과 함께 */
const MENUIC=[[/고정/,'tack'],[/안 읽음/,'ring'],[/조용히/,'bellOff'],[/다시 받기/,'bell'],[/프로젝트로/,'turn'],[/이름|고치기/,'pen'],[/메모/,'note'],[/권한/,'shield'],[/보관/,'arch'],[/지우기|삭제/,'trash'],[/멈추기/,'stop'],[/이어/,'arrow'],[/담기/,'note'],[/원본/,'window']];
function dress(m,x,y){
 if(!m||m.dataset.gi)return;m.dataset.gi='1';
 for(const b of m.querySelectorAll('button')){const n=MENUIC.find(([k])=>k.test(b.textContent))?.[1];if(n&&!b.querySelector('svg'))b.insertAdjacentHTML('afterbegin',ic(n));else if(!b.querySelector('svg'))b.insertAdjacentHTML('afterbegin','<i class="nogi"></i>')}
 if(y+m.offsetHeight>innerHeight-8)m.style.top=Math.max(8,innerHeight-m.offsetHeight-8)+'px'
}
const menuRow=(m,n,label,run)=>{const b=doc.createElement('button');b.type='button';b.setAttribute('role','menuitem');b.innerHTML=ic(n)+label;b.onclick=()=>{m.remove();X.from=q('.strip [data-do=options]');run()};return b};
function moreMenu(kind,id,x,y){
 const old=doc.querySelectorAll('.sb-menu'),back=ui.activeElement;ctxFor(kind,id,x,y);
 const m=[...doc.querySelectorAll('.sb-menu')].filter(e=>![...old].includes(e)).pop();if(!m)return false;
 if(kind==='thread'&&id===X.thread)m.prepend(menuRow(m,'note','프로젝트 메모',projectNote));
 if(kind==='proj'&&id===X.project)m.prepend(menuRow(m,'branch','스레드에 나눠 맡기기',()=>scopePicker()),menuRow(m,'note','프로젝트 메모',projectNote),...(easy()?[]:[menuRow(m,'tune','프로젝트 규칙',rulesOpen)]));
 if(kind==='proj'){const n=madeIn(id).length;if(id&&n)(m.children[id===X.project?1:0]||m.firstChild).after(menuRow(m,'box','만든 것 '+n,()=>showTool('made',null,'push',id)))}
 dress(m,x,y);m.querySelector('button').focus({preventScroll:true});
 m.addEventListener('keydown',e=>{   // 메뉴가 떠 있는 동안 목록이 다시 그려지면 같은 줄의 새 단추로
  if(e.key==='Escape')(back?.isConnected?back:qa('[data-focus]').find(b=>b.dataset.focus===back?.dataset.focus))?.focus({preventScroll:true})
 });return true
}
/* 맡길 AI: 위에서 AI 를 고르고, 그 모델과 노력은 점을 밀어 고른다. AI 는 알아서로 두고 노력만 골라도 된다 */
const TONES={'':0,low:1,medium:2,high:3,xhigh:4};   // 노력마다의 소리 번호. 모델은 막대를 고르게 나눈 자리로 고른다
const HARD=[...CFG_EFFORTS.filter(([v])=>v!=='max'),['finish','완주']],hardName=v=>HARD.find(h=>h[0]===v)?.[1]||cfgEffortLabel(v);
/* 고른 AI(와 모델)로 고를 수 있는 노력. 아직 고르지 않았으면 연결된 AI 들이 할 수 있는 것 모두. 완주는 센 모델에만 있다 */
function hardFor(d){
 const all=asList(X.models).filter(e=>e.ok!==false&&(!d.engine||e.name===d.engine)).flatMap(e=>asList(e.choices)),m=all.find(c=>c.id===d.model);
 return [...CFG_EFFORTS.map(e=>e[0]),'finish'].filter(v=>(m?[m]:all).some(c=>v==='finish'?c.finish:asList(c.efforts).includes(v)))
}
/* 이 창이 고치는 것: 다음에 보낼 말, 또는 이미 맡긴 일 하나(recast) */
const picking=()=>X.popup?.recast||draft();
function engineMenu(at=draft().engine){
 const ways=[{name:'',label:'알아서'},...asList(D.engines).filter(e=>e.ok!==false||e.name===at)];
 const row=(k,title)=>`<div class="fold none" data-k="${k}"><div><div class="slideRow"><b>${title.slice(0,2)}</b><div class="slideName"></div><div class="slide" tabindex="-1" role="slider" aria-label="${title}" aria-valuemin="0"></div></div></div></div>`;
 return `<div class="aiset"><div class="ais" role="group" aria-label="맡길 AI"><i></i>${ways.map(e=>{const name=e.label||AIN[aiK(e.name)]||e.name;
  return btn('set-engine',name,(e.name?agent(e.name,true):'<i class="ring"></i>')+`<span class="truncate">${esc(name)}</span>`,'',{name:e.name},e.name===at?'autofocus':'')}).join('')}</div><p hidden></p>${row('model','모델')}${row('effort','노력 정도')}</div>`
}
/* 이름은 미는 쪽에서 밀려 들어온다. 완주는 노란 알약 */
const GLIDE='cubic-bezier(.2,.8,.2,1)',slideIn=(el,way)=>el.animate([{transform:`translateY(${way*6}px)`,opacity:0,filter:'blur(1.5px)'},{}],{duration:320,delay:40,fill:'backwards',easing:GLIDE});
function slideName(el,text,way,top,auto){
 if(el.dataset.s===text)return;
 const old=el.lastElementChild,now=document.createElement('span');
 for(const n of qa('.old',el))n.remove();
 el.dataset.s=now.textContent=text;el.append(now);el.classList.toggle('top',top);el.classList.toggle('auto',auto);
 if(!old)return;
 if(reduce.matches||!way)return old.remove();
 old.className='old';
 old.animate([{},{transform:`translateY(${-way*6}px)`,opacity:0,filter:'blur(1.5px)'}],{duration:120,easing:'ease-in',fill:'forwards'}).onfinish=()=>old.remove();
 slideIn(now,way)
}
/* 고른 것을 적고, 입력창의 단추가 새 너비로 미끄러져 가게 한다 */
function pickGliding(engine,more,way){
 if(X.popup?.recast)return pickAI(engine,more);
 const look=()=>{const b=q('#engine button'),name=q('.truncate',b),hard=q('small',b);return {b,name,hard,w:b.offsetWidth,text:name.textContent,at:hard?.offsetLeft}},was=look();
 pickAI(engine,more);
 const now=look(),to={duration:340,easing:GLIDE};
 if(reduce.matches||now.b===was.b)return;
 now.b.animate([{width:was.w+'px',overflow:'hidden'},{width:now.w+'px',overflow:'hidden'}],to);
 now.name.animate([{flexShrink:0},{flexShrink:0}],to);   // 넓어지는 동안 이름이 …로 잘리지 않게
 if(now.text!==was.text)slideIn(now.name,way);
 if(now.hard&&was.at)now.hard.animate([{transform:`translateX(${was.at-now.at}px)`},{}],to)
}
/* 메뉴가 떠 있는 동안 두 슬라이더를 움직인다. → 고른 것이 바뀌었을 때 다시 맞추는 함수(way: 이름이 밀려 오는 쪽, 0 이면 바로) */
function engineSliders(){
 const box=q('#dialog-body .aiset'),fold=k=>q(`.fold[data-k=${k}]`,box),lists={model:[],effort:[]};
 const sliders=Object.fromEntries(['model','effort'].map(k=>[k,slider(q('.slide',fold(k)),(i,way)=>{
  const [v,name]=lists[k][i];
  X.popup.touched=true;X.popup.recast?.picked.add(k==='model'?picking().engine:k);pickGliding(picking().engine,k==='model'?{model:v,modelName:v&&name}:{effort:v},way);fit(way)
 },slideFx)]));
 const put=(k,list,value,way)=>{
  const f=fold(k),el=q('.slide',f),off=list.length<2,at=Math.max(0,list.findIndex(o=>o[0]===value)),same=lists[k].join('|')===list.join('|');
  f.classList.toggle('none',off);el.tabIndex=off?-1:0;if(off)return;
  lists[k]=list;if(!same||sliders[k].i!==at)sliders[k].set(list.map(o=>o[1]),at,!way,list.at(-1)[0]==='finish',list.map(([v],i)=>k==='effort'?TONES[v]:Math.round(4*i/(list.length-1))));
  slideName(q('.slideName',f),list[at][1],way,value==='finish',!at)
 };
 function fit(way){
  const d=picking(),e=asList(X.models).find(e=>e.name===d.engine),can=hardFor(d),go=q('[data-do=recast-go]');
  const rest=q('p',box),cool=asList(D.engines).find(e=>e.name===d.engine)?.cool;rest.hidden=!cool;rest.className='';rest.textContent=cool||'';if(go)go.disabled=!!cool;
  const spot=q('.ais>i',box);
  for(const b of qa('.ais button',box)){   // 고른 자리는 가는 쪽 끝이 먼저 나가고 반대쪽 끝이 뒤따라온다
   const on=b.dataset.name===d.engine;b.setAttribute('aria-pressed',on);if(!on)continue;
   const left=b.offsetLeft,was=parseFloat(spot.style.left);
   if(left!==was)spot.className=!way||isNaN(was)?'':left>was?'go right':'go';
   spot.style.left=left+'px';spot.style.right=b.parentNode.clientWidth-left-b.offsetWidth+'px'
  }
  put('model',[['','알아서'],...asList(e?.ladder).map(m=>[m.id,m.name])],d.model,way);
  put('effort',[['','알아서'],...HARD.filter(([v])=>can.includes(v))],d.effort,way);
  if(d.select&&!cool)d.select(d)
 }
 fit(0);return fit
}
/* 끝난 일을 다시 하거나 맡긴 일의 AI 를 바꿀 때도 같은 창에 단추 하나만 더한다. 그 일을 했던 AI·모델·노력에서 시작한다.
   넓은 화면은 누른 단추 옆에, 좁은 화면(X.on 아님)은 그 위 아래쪽에 이 창만 띄운다 */
// 보내기 전 고르기는 현재 작성칸에만 반영한다. 이미 맡긴 일을 다시 설정할 때만 확인과 /jobs 요청을 쓴다.
studioRecast=async function(job,from,select){
 const composer=typeof select==='function';
 let spot=from;const lone=!X.on;
 const under=lone&&shOpen&&!sheet.inert?sheet:null;
 if(lone){
  if(!node)mountStudio();
  node.hidden=node.inert=false;node.className='lone';syncTheme();
  host.setAttribute('data-studio-recast','');if(under)under.inert=true
 }
 else if(shOpen){   // 누른 단추가 든 옛 창은 닫히므로 그 자리만 남긴다
  const b=from.getBoundingClientRect(),o=node.getBoundingClientRect();spot=doc.createElement('i');
  spot.style.cssText=`position:absolute;left:${b.left-o.left}px;top:${b.top-o.top}px;width:${b.width}px;height:${b.height}px;pointer-events:none`;ui.append(spot);sheetClose()
 }
 X.from=lone?null:spot;
 const engine=job.engine&&asList(D.engines).find(e=>aiK(e.name)===aiK(job.engine))?.name||'';
 const now=popup('engine','',engineMenu(engine),composer?'':textBtn('recast-go',job.rerun?'다시 하기':'바꾸기','primary')),free=now.release;
 q('#layer').dataset.at='engine';q('#layer .sheet').classList.add('recast');
 if(composer){
  const layer=q('#layer'),dock=from.closest('#composer'),card=q('.sheet',layer);
  card.classList.add('home-picker');
  from.setAttribute('aria-expanded','true');
  const place=()=>{
   if(!dock?.isConnected||!from.isConnected||!card.isConnected)return;
   const b=dock.getBoundingClientRect(),o=layer.getBoundingClientRect();
   const h=layer.offsetHeight,s=o.width/layer.offsetWidth||1;
   const bottom=Math.min(h-5,Math.max(Math.min(148,h-5),(b.top-o.top)/s-7));
   const x=clamp(8,(b.left-o.left)/s,layer.offsetWidth-card.offsetWidth-8);
   card.style.left=x+'px';card.style.bottom=(h-bottom)+'px';card.style.maxHeight=(bottom-7)+'px'
  };
  place();
  const resize=new ResizeObserver(place);
  for(const el of [layer,card,dock])if(el)resize.observe(el);
  window.visualViewport?.addEventListener('resize',place);
  dock?.addEventListener('transitionend',place);
  now.endPicker=()=>{
   resize.disconnect();window.visualViewport?.removeEventListener('resize',place);
   dock?.removeEventListener('transitionend',place);
   from.setAttribute('aria-expanded','false')
  }
 }
 now.release=()=>{
  free?.();if(spot!==from)spot.remove();
  now.endPicker?.();
  if(lone){
   host.removeAttribute('data-studio-recast');if(under)under.inert=false;
   node.hidden=!X.on;node.className=''
  }
 };
 now.recast={engine,model:'',modelName:'',effort:'',last:{...read('ai',{}),[engine]:null},picked:new Set(),job};   // picked: 손수 고른 것(모델은 그 AI 의 이름, 노력은 effort)
 if(composer){
  const {model='',modelName='',effort='',hard=''}=job;
  Object.assign(now.recast,{model,modelName,effort,hard,last:{...job.last,[engine]:{model,modelName}},select})
 }
 X.focused=from;now.fit=engineSliders();
 if(lone)q('#dialog-body button[aria-pressed=true],#dialog-body button:not(:disabled)')?.focus({preventScroll:true});
 const [list,made]=await Promise.all([jget('/engines?models=1').catch(()=>null),composer||job.model?null:jget('/jobs/'+job.id).catch(()=>null)]);
 if(list)X.models=asList(list.engines);
 if(X.popup!==now)return;
 const pick=job.model?job:made?.job?.pick||job,ran=String(pick.model||''),ladder=asList(asList(X.models).find(e=>e.name===engine)?.ladder);
 const m=ladder.find(m=>m.id===ran)||ladder.find(m=>ran.startsWith(m.id+'-'));
 const to=now.recast,had=pick.effort||cfgExtractEff(ran);   // 목록을 기다리는 동안 손수 고른 것은 그대로 두고 나머지만 채운다
 if(engine&&list&&!to.picked.has(engine))to.last[engine]={model:m?.id||'',modelName:m?.name||''};
 if(!now.touched||to.engine===engine)pickAI(engine,{effort:to.picked.has('effort')?to.effort:had});
 now.fit(0)
};
async function recastGo(b){
 const now=X.popup,{job,engine,model,effort,select}=now.recast,say=q('.aiset>p');if(select)return;b.disabled=true;
 try{await post('/jobs/'+encodeURIComponent(job.id)+'/config',{engine,model,effort,rerun:!!job.rerun})}
 catch(e){if(X.popup===now){now.fit(0);say.hidden=false;say.className='no';say.textContent=failure(e)}return}
 if(X.popup===now)dismiss();
 const done=job.rerun?'다시 시작해요':'AI를 바꿨어요';
 if(!X.on){sheetClose();toast(done);if(job.rerun)show('flow');return}
 message(done);ibLoad(true);cardsLoad(true);refresh(true);if(X.aux)doneAgain()
}
function menu(kind){
 if(kind==='options'){const b=X.from?.getBoundingClientRect();if(b&&(X.thread||X.project)&&moreMenu(X.thread?'thread':'proj',X.thread||X.project,b.right-210,b.bottom+4))return}
 const sheet=(title,contents)=>popup(kind,title,contents);
 if(kind==='layout')sheet('화면 구성',option('focus','대화만 크게 보기','widen',{},'',X.subtle?ic('check'):'')+
  option('spread','나란히 보기','columns')+option('reset','기본 너비로 되돌리기','split')+
  `<div class="setting"><span>화면 스타일</span><div class="seg" role="group" aria-label="화면 스타일">${[['a','자동'],['w','라이트'],['k','다크']].map(([v,l])=>btn('theme',l,l,themeMode===v?'chosen':'',{value:v},'aria-pressed="'+(themeMode===v)+'"')).join('')}</div></div>`+viewSeg());
 if(kind==='filter')sheet('상태별 보기',['','me','run','new','wait','done'].map(k=>option('by-state',phases[k]||'모두','',{k},'',(k?mark(k):'')+(X.filter===k?ic('check'):''))).join('')+(names().length>1?'<hr>'+(X.folded.size<names().length?option('fold-all','프로젝트 모두 접기'):option('fold-all','프로젝트 모두 펼치기')):''));
 if(kind==='keys')sheet('단축키와 상태 안내',[[MOD+'K','찾기와 명령'],[NEWK+'N','새 스레드'],['↵','보내기'],['⇧ ↵','줄 바꾸기'],['Esc','멈추기'],[NEWK+'I','다음 내 차례'],...(easy()?[]:[[NEWK+'D','바뀐 것 보기']]),['↑ ↓','목록 옮기기'],[MOD+'[ ]','뒤로, 앞으로'],[NEWK+'1 – 9','대화 탭'],[MOD+'B','프로젝트 목록'],[MOD+'\\','검토 창'],...(easy()?[]:[[MOD+'J','활동과 터미널']]),[MOD+',','설정'],['Esc','닫기']].map(([k,v])=>`<div class="key-row">${v}<kbd>${k}</kbd></div>`).join('')+
  `<div class="legend">${['me','run','new','wait'].map(k=>`<span>${mark(k)}${phases[k]}</span>`).join('')}</div>`);
 if(kind==='options')sheet(currentTitle(),option('scope','스레드에 나눠 맡기기','branch')+
  (X.project?option('project-note','프로젝트 메모','note'):''));
 if(kind==='device')sheet('연결',`<p class="said">${esc(placeName())} · ${X.offline?'연결 끊김':'연결됨'}</p>`+(mcOpens()?mcNames().map(n=>option('open-place',n+' 열기','monitor',{name:n})).join(''):'')+option('mac-settings','Mac과 기기 설정','monitor')+option('reload','다시 연결','refresh'));
 if(kind==='device-size')sheet('미리보기 크기',Object.entries(viewports).map(([key,[w,h,n]])=>option('resize-preview',n,key==='desktop'?'monitor':'phone',{key},w+' × '+h,X.device===key?ic('check'):'')).join(''));
 if(kind==='settings')sheet('설정',SG3.map(([page,name])=>option('preferences',name,ic('set_'+page),{page})).join('')+option('keys','단축키와 상태 안내','keyb'));
 if(kind==='engine'){
  const now=sheet('',engineMenu());now.fit=engineSliders();
  jget('/engines?models=1').then(d=>{X.models=asList(d?.engines);if(draft().engine)pickAI(draft().engine);if(X.popup===now)now.fit(0)}).catch(()=>{})
 }
 if(kind==='pick-job'){
  const recent=rowsHere().filter(t=>t.job),past=[...new Map(timeline().filter(t=>t.kind==='result'&&!recent.some(r=>r.job===t.job)).map(t=>[t.job,t])).values()];
  const out=activeOutput(X.panel),more=out?.list.length>1;
  sheet('볼 것 고르기',(more?out.list.map((o,i)=>option('select-output',o.label,o.kind==='html'?'webwin':['image','video','shot'].includes(o.kind)?'photo':o.kind==='audio'?'wave':'doc',{i},[kindName(o),o.sub].filter(Boolean).join(' · '),i===out.index?ic('check'):'')).join('')+'<h3>다른 결과</h3>':'')+
   recent.filter(t=>!more||t.job!==X.job).map(t=>option('look',t.title,'',{job:t.job,id:t.id},t.sub,sign(t.phase))).join('')+
   past.filter(t=>!more||t.job!==X.job).map(t=>option('look',t.t||t.head,'doc',{job:t.job,id:X.thread},'#'+t.job)).join('')+option('made','만든 것','box'))
 }
}
function projectNote(){
 const p=projectList().find(t=>t.name===X.project);
 const memos=S.memos.filter(t=>t.p===X.project&&!['folded','deleted'].includes(t.state)).sort((a,b)=>b.id-a.id);
 popup('note',X.project+' 메모',(p?.about?`<p class="said">${esc(p.about)}</p>`:'')+
  (memos.map(t=>option('memo-one',t.title||t.src||'메모','',{key:'memo',id:t.id},t.line||t.gist)).join('')||(p?.about?'':'<p class="muted">아직 없어요</p>')))
}
async function details(job){
 const sheet=popup('details','세부 내용',loadable(),textBtn('look','검토 창에서 보기','primary',{job}),true);
 try{
  const info=(await jget('/jobs/'+job)).job;if(sheet!==X.popup)return;
  const sections=[['요청',info.body||info.raw],['결과',lastWords(info.result_text)||info.summary||info.error],['작업 기록',asList(info.notes).map(n=>n.full||n.text||n.t||n.note).filter(Boolean).join('\n')]];
  setHtml('#dialog-body',`<h2>${esc(info.title)} ${mark(info.status)}</h2>${easy()?'':`<small>작업 #${Number(job)}</small>`}`+
   sections.filter(([,s])=>s).map(([name,s])=>`<div class="block"><h3>${name}</h3><p ${name==='결과'?'data-md':''}>${esc(s)}</p></div>`).join('')+
   option('full-result','결과와 다음 작업 보기','doc',{job}));
  for(const el of qa('#dialog-body [data-md]')){const v=el.textContent,box=doc.createElement('div');box.className='answer';try{wordsInto(box,v);el.replaceWith(box)}catch{}}
 }catch{if(sheet===X.popup)setHtml('#dialog-body',empty('기록을 불러오지 못했어요'))}
}
// Keep unfinished edits in memory only. The original etag travels with the
// text, so reopening a stale copy cannot turn a conflict into an overwrite.
const edits=new Map();
function rememberEdit(s,value){
 if(value===s.original)edits.delete(s.key);
 else edits.set(s.key,{text:value,etag:s.file.etag})
}
function editFile(){
 const file=X.fileData,where=outputPlace();if(file?.text==null)return;
 const key=JSON.stringify([where,file.path]),edit=edits.get(key);
 const stale=edit&&file.etag!==edit.etag;
 const sheet=popup('edit',file.path,(edit?'<div class="row"><span class="grow">'+(stale?'다른 곳에서 파일이 바뀌었어요. 적은 글을 복사하고 다시 열어 주세요':'저장하지 않은 내용')+'</span>'+textBtn('discard-edit','초안 버리기')+'</div>':'')+
  '<textarea class="editor code" aria-label="파일 내용" spellcheck="false" autofocus></textarea>',dialogActions('save-file','저장'),true);
 const editor=q('.editor');editor.value=edit?.text??file.text;
 sheet.file={where,path:file.path,etag:edit?.etag||file.etag};sheet.key=key;sheet.original=file.text;
 if(stale||!sheet.file.etag)q('[data-do=save-file]').disabled=true
}
async function saveFile(){
 const s=X.popup;if(!s?.file?.etag||s.saving)return;
 if(s.file.where!==outputPlace()){message('폴더가 바뀌었어요. 적던 글은 앞 일에 있어요');return}
 const editor=q('.editor'),text=editor.value;
 s.saving=editor.readOnly=true;
 try{
  const ack=await post('/files/write',{...s.file,text});
  if(!ack?.ok||!ack.etag){message('저장됐는지 확인하지 못했어요. 적은 글은 그대로 있어요');return}
  if(edits.get(s.key)?.text===text)edits.delete(s.key);
  if(s!==X.popup)return;dismiss();if(s.file.where===outputPlace())await browse(s.file.path,true);message('저장했어요')
 }catch(e){message(e.status===409?'다른 곳에서 파일이 바뀌었어요. 적은 글은 그대로 있어요':failure(e,'저장하지 못했어요'))}
 finally{s.saving=editor.readOnly=false}
}
const TOOLS={inbox:['내 차례'],memo:['메모'],made:['만든 것'],auto:['자동화'],history:['기록'],main:['작업실']};
const autoRows=()=>['sched','addon','signal'].flatMap(key=>autos()[key].filter(t=>!t.hide).map(t=>({key,id:String(t.id)})));
const madeOwner=job=>ids().find(t=>t.job===+job);
/* 프로젝트에서 열면 그 프로젝트 것만, 메뉴에서 열면 늘 전체 */
const madeIn=p=>made().filter(f=>!p||f.p===p||madeOwner(f.id)?.project===p);
/* 내 차례는 왼쪽 목록만 바꾸고 대화는 직접 골랐을 때 연다. */
function showTool(name,pick,mode='push',of=''){
 if(name==='main'&&names().length){goWork(mode);return}
 if(name!=='made'||!madeIn(of).length)of='';
 const again=X.tool===name&&X.of===of;if(X.of!==of)X.kind='';X.of=of;if(!again)X.keep=new Set(ids().filter(t=>t.phase==='new').map(t=>t.id));
 if(name==='memo'){digLoad(true);memoLoad(true)}
 if(name==='inbox'){
  ibLoad(true);
  if(!X.aux&&(X.thread||X.project)){
   X.tool=name;X.pick=null;
   if(mode==='push')step({p:X.project,id:X.thread,tool:name,of});
   sidebar();renderTool();return
  }
 }
 if(name==='auto')autoLoad(true);
 if(name==='made'&&!(again&&X.job)){const first=madeIn(of)[0];if(first){X.tool=name;pickMade(first.id,mode);return}}
 if(name==='history'){
  const list=historyRows(),id=again&&X.thread||list[0]?.id;
  if(id){visit('',id,mode,name);return}
 }
 if(X.aux)leaveAux();
 rememberPosition();X.tool=name;X.project='';X.thread=0;X.log=X.room=null;X.pick=null;
 if(name==='memo'){X.pick=memoPick(pick);if(ME.edit&&ME.edit.id!==X.pick.id)ME.edit=null}
 if(name==='auto')X.pick=pick&&{...pick,id:String(pick.id)}||autoRows()[0]||{key:'new',id:'new',idle:true};
 if(mode==='push')step({tool:name,p:'',id:0,pick:X.pick,of});
 sidebar();renderTool();if(X.pick)showPick();else if(name!=='main')setTimeout(()=>{if(X.tool===name)wakeTool()},500)
}
/* 비어 있던 목록에 첫 줄이 생기면 바로 연다 */
function wakeTool(){if(!X.pick&&paneOf()==='blank'&&({main:names,history:historyRows,made,auto:autoRows}[X.tool]?.()||[]).length)showTool(X.tool,null,'pop',X.of)}
function showPick(){
 const {key,id}=X.pick;
 AU.text=null;
 layout();renderTool();q('#library').scrollTop=0
}
function pickMade(job,mode='push'){
 if(!madeIn(X.of).some(f=>+f.id===+job))X.of='';
 const t=madeOwner(job);
 if(t)visit('',t.id,mode,'made');
 else{const f=made().find(m=>+m.id===+job);visit(projectExists(f?.p)?f.p:'',0,mode,'made')}
 X.pin=false;chooseJob(+job,true,t?.id||0,false);X.tab='preview';layout();loadPanel();renderTool()
}
async function addMemo(el){
 const text=el.value.trim();if(!text||el.disabled)return;
 el.disabled=true;
 try{await post('/memos',{text,analyze:true});el.value='';message('메모에 저장했어요');digPut(await jget('/dig'));if(X.tool==='memo')showTool('memo',nook('kept'));memoLoad(true)}
 catch(e){message(failure(e,'저장하지 못했어요'))}
 finally{el.disabled=false;el.focus()}
}
const threadOption=t=>btn('thread',t.title+' 열기',`<span class="grow"><b class="truncate">${displayName(t)}</b><span class="truncate muted">${esc(t.sub||'')}</span></span><span class="where truncate">${esc(t.project)}</span><small>${age(t.updated)}</small>${sign(t.phase)}`,'got'+tone(t.phase),{id:t.id});
const blank=k=>k==='inbox'&&turnN()?empty('왼쪽에서 확인할 일을 골라 주세요'):empty(...({
 main:['아직 프로젝트가 없어요','',textBtn('home','맡기러 가기')],
 inbox:['다 확인했어요'],
 made:['아직 만든 것이 없어요','',textBtn('home','맡기러 가기')],
 auto:['아직 자동화가 없어요','',textBtn('new-auto','새 자동화')],
 history:['아직 기록이 없어요']}[k]));
const historyRows=()=>[...ids()].sort((a,b)=>b.updated-a.updated);
const inboxRows=()=>{const all=historyRows();return [...all.filter(t=>t.phase==='me'),...all.filter(t=>t.phase==='new'||X.keep?.has(t.id)&&t.phase==='done'),...all.filter(t=>['wait','apply','later'].includes(t.phase))]};
/* 목록의 한 줄: 이름과 한 마디, 오른쪽 끝에 때와 상태 */
const itemRow=(act,label,lead,title,sub,end,data,on)=>btn(act,label+' 열기',`${lead}<span class="grow"><b class="truncate">${title}</b>${sub?`<span class="sub">${esc(sub)}</span>`:''}</span>${end?`<span class="end">${end}</span>`:''}`,'item '+(on?'chosen':''),{...data,focus:'i'+(data.key||'')+(data.id||data.job)},on?'aria-current="true"':'');
const threadItem=t=>itemRow('thread',t.title,'',displayName(t),t.phase==='me'&&t.need?.text||t.sub||t.project,`<small>${/월/.test(age(t.updated))&&X.tool==='history'?hm(t.updated):age(t.updated).replace(' 전','')}</small>${mark(t.phase)}`,{id:t.id},X.thread===t.id).replace('class="item','class="item'+tone(t.phase));
const dayName=v=>{const d=stamp(v),n=new Date();if(!d)return '';const gap=Math.round((new Date(n.toDateString())-new Date(d.toDateString()))/864e5);return gap<1?'오늘':gap===1?'어제':(d.getMonth()+1)+'월 '+d.getDate()+'일'};
const grouped=(rows,of,draw)=>{let last='',out='';for(const r of rows){const g=of(r);if(g!==last){out+=`<h3>${esc(g)}</h3>`;last=g}out+=draw(r)}return out};
/* 적다 만 글은 다른 화면에 다녀와도 남는다 */
const JOTS='#memo-new,#auto-new,#auto-ask',jotKey=el=>el.id+(el.dataset.id||'');
const keepJots=()=>{for(const el of qa(JOTS))X.typed.set(jotKey(el),el.value)};
const putJots=()=>{for(const el of qa(JOTS))el.value||=X.typed.get(jotKey(el))||''};
function renderTool(){
 keepJots();
 const lib=q('#library');lib.hidden=paneOf()!=='blank';
 if(!X.tool){delete q('#tool-head').dataset.of;setHtml('#tool-head','');setHtml('#tool-list','');return}
 const [title]=TOOLS[X.tool];
 let body='',extra='',beside='';
 if(X.tool==='inbox'){
  const rows=inboxRows().filter(t=>t.phase!=='me'),fresh=freshRows().length,n=turnN();
  body=turnBody()+grouped(rows,t=>['new','done'].includes(t.phase)?'새 결과'+(fresh?' '+fresh:''):'기다림',threadItem);
  beside=(n?`<small>${n}</small>`:'')+'<span class="grow"></span>'+turnCard.allOnce(turnCard.list())
 }
 if(X.tool==='history')body=grouped(historyRows(),t=>dayName(t.updated),threadItem);
 if(X.tool==='made'){
  /* 여덟 개를 넘고 종류가 섞이면 종류로 거른다 */
  if(!madeIn(X.of).length)X.of='';
  const all=madeIn(X.of),kinds=new Set(all.map(mkind));X.kinds=all.length>8&&kinds.size>1;if(!X.kinds)X.kind='';
  if(X.kinds)body=`<div class="picks wide kinds" role="group" aria-label="종류">${[['','모두'],['doc','문서'],['img','그림'],['app','화면']].filter(([k])=>!k||kinds.has(k)).map(([k,l])=>btn('kind',l,l,X.kind===k?'chosen':'',{k},`aria-pressed="${X.kind===k}"`)).join('')}</div>`;
  body+=all.filter(t=>!X.kind||mkind(t)===X.kind).map(t=>itemRow('made-one',t.t,t.thumb?`<img class="tile" alt="" src="${esc(t.thumb)}">`:`<span class="tile">${ic({sian:'photo',app:'webwin',sound:'wave'}[t.k]||'doc')}</span>`,esc(t.t),[X.of?'':t.p,t.d].filter(Boolean).join(' · '),'',{job:t.id},+t.id===X.job)).join('')
 }
 if(X.tool==='auto'){
  if(X.pick?.idle&&autoRows().length&&!q('#auto-new')?.value){showTool('auto',null,'pop');return}
  const a=autos(),names={sched:'예약',addon:'내 기능',signal:'지켜보기'},on=(key,id)=>X.pick?.key===key&&X.pick.id===String(id);
  const sub=(key,t)=>key==='sched'?t.raw?.say||t.rp:key==='addon'?t.lt||softTime(t.w):t.lt;
  body=['sched','addon','signal'].map(key=>{const rows=a[key].filter(t=>!t.hide);
   const mem=key==='addon'?itemRow('manage-auto','나를 기억하기','','나를 기억하기','','',{key,id:'__mem'},on(key,'__mem')):'';
   return rows.length||mem?`<h3>${names[key]}</h3>`+mem+rows.map(t=>`<div class="item-row ${t.on?'':'off'}">${itemRow('manage-auto',t.t,'',esc(t.t),sub(key,t),'',{key,id:t.id},on(key,t.id))}<button type="button" class="flip" role="switch" data-do="flip" data-key="${key}" data-id="${esc(t.id)}" aria-checked="${!!t.on}" aria-label="${esc(t.t)} 켜기"><i></i></button></div>`).join(''):''}).join('')
 }
 if(q('#tool-head').dataset.of!==X.tool+X.of+beside){q('#tool-head').dataset.of=X.tool+X.of+beside;
  setHtml('#tool-head',`<div class="row"><h1${X.of?' class="of"':''}>${X.of?`<span class="truncate">${esc(X.of)}</span><i>·</i><span>${title}</span>`:title}</h1>${beside||'<div class="grow"></div>'}${X.tool==='auto'?icon('new-auto','새 자동화','plus'):''}</div>${extra}`)}
 setHtml('#tool-list',body);
 const sheet=X.tool==='memo'?memoPage:X.pick&&{auto:autoDoc}[X.tool];
 lib.classList.toggle('sheeted',X.tool==='auto'&&!!sheet);lib.classList.toggle('is-memo',X.tool==='memo');
 if(!lib.hidden)setHtml(lib,sheet?sheet():blank(X.tool));
 putJots();if(X.tool==='memo')memoPaint()
}
// Specialist forms retain the existing permission, notification and attachment
// workflows. Open them above the workspace, with a single return point.
function auxiliary(page,prepare,{kind='page',title='',one=kind==='side'}={}){
 X.aux=kind;host.dataset.aux=kind;host.toggleAttribute('data-aux-one',one);
 setHtml('#aux-bar',kind==='page'?icon('aux-close','돌아가기','back')+`<b class="truncate">${esc(title)}</b>`:'');
 layout();syncTheme();
 try{go(page);prepare?.();X.auxDepth=S.stack.length}catch(e){console.warn('plop aux',e);endAux();message('열지 못했어요')}
}
function leaveAux(){
 viewClose();   // 거기서 연 파일도 함께 닫는다
 X.aux='';delete host.dataset.aux;host.removeAttribute('data-aux-one');syncTheme()
}
/* 안에서 더 들어갔으면 한 겹만 돌아온다 */
function stepAux(){if(S.stack.length>(X.auxDepth||0))back();else endAux()}
function endAux(){
 leaveAux();if(X.pick&&X.tool){showPick()}else{layout();renderTool()}
 refresh()
}
/* 옛 관리 화면은 오른쪽 '하던 일' 자리에 그대로 얹는다. 메뉴와 목록은 늘 제자리에 남는다 */
function placeAux(){
 if(!X.aux)return;
 const p=q('#panes'),c=q('#chat'),bar=X.aux==='page'?q('#aux-bar').offsetHeight:0,set=(k,v)=>host.style.setProperty(k,Math.round(v)+'px');
 set('--ax',c.offsetLeft+(c.offsetParent===p?p.offsetLeft:0));set('--ay',p.offsetTop+c.offsetTop*(c.offsetParent===p)+bar);
 set('--aw',c.offsetWidth);set('--ah',c.offsetHeight-bar)
}
function preferences(page){
 dismiss();settingsOpen(page);
 node.inert=true;host.dataset.studioSettings='';q('.frame',SR).inert=false
}

// An override belongs to the draft that opened the picker, including each
// target in a split request. A mixed inheritance is never shown as Basic.
const modeName=key=>({basic:'Basic',auto:'Auto',super:'Super',read:'읽기 전용',manual:'Manual',mixed:'각 설정','mixed-super':'Super 포함',base:'기본값'})[key]||'설정';
function requestLevel(d,inherit=false){
 if(!inherit&&d.perm)return d.perm;
 const cfg=X.index?.permission;
 if(!cfg)return 'base';
 const one=(id,ai)=>(id&&cfg.level_threads?.[id])||cfg.level_projects?.[X.project]||(ai&&cfg.level_engines?.[ai])||cfg.level;
 if(!d.targets.length)return one(d.whole?null:X.thread,d.engine);
 const modes=[...new Set(d.targets.map(t=>one(t.id,t.engine||d.engine)))];
 return modes.length===1?modes[0]:modes.includes('super')?'mixed-super':'mixed'
}
function permissionPicker(){
 const d=draft();
 if(X.pending.has(currentKey()))return;
 const inherited=requestLevel(d,true),choice=d.perm||inherited;
 const row=level=>{
  const name=modeName(level),note=level==='base'?modeName(inherited):level==='read'?'':LEVELS[level];
  return btn('mode-choose',name,`<span class="grow"><b>${esc(name)}${level==='super'?SUPI:''}</b>${note?`<small>${note}</small>`:''}</span>${choice===level?ic('check'):''}`,
   'option mode-option',{level},' aria-pressed="'+(choice===level)+'"')
 };
 const title='이번 요청'+(d.targets.length?' · '+d.targets.length+'개 스레드':'');
 popup('mode',title,(d.perm?row('base'):'')+['basic','manual','auto','super'].map(row).join('')+'<hr>'+row('read'));
 q('[data-level][aria-pressed=true]')?.focus({preventScroll:true})
}
function choosePermission(level,confirmed=false){
 const d=draft();
 if(X.pending.has(currentKey())||!['base','basic','auto','super','manual','read'].includes(level))return;
 if(level==='super'&&d.perm!=='super'&&!confirmed){
  popup('super','이번만 Super 를 켤까요?',`<p class="mode-warning">묻지 않고 끝까지 진행해요. 원본 삭제, 인증 정보 접근, 결제, 다른 사람에게 보내는 메일과 메시지, 중요한 외부 전송, 운영 서버와 보안 설정 변경은 마지막에 한 번에 확인해요.</p>`,textBtn('mode-back','뒤로','soft')+textBtn('mode-yes','켜기','primary'));return
 }
 if(level==='base')delete d.perm;else d.perm=level;
 renderControls();q('#entry').focus({preventScroll:true})
}
/* 작업 폴더: 자동 찾기, 가까운 폴더 여섯, 폴더 찾기. 입력창에 들어오면 미리 읽어 두어 열 때 줄이 밀리지 않는다 */
const folderPlace=()=>{const d=draft();return plopFolders.where(X.project||d.room,d.whole||d.targets.length?0:X.thread,'')};
function nearFolders(){
 const key=JSON.stringify(folderPlace());if(X.near?.key===key&&Date.now()-X.near.at<60000)return X.near.wait;
 const near=X.near={key,at:Date.now(),rows:[]};
 return near.wait=plopFolders.near(folderPlace()).then(r=>{near.rows=r.slice(0,6);near.done=1},()=>{near.done=1;near.at=0})
}
function folderMenu(){
 const d=draft();if(X.pending.has(currentKey()))return;
 nearFolders();const near=X.near,s=popup('folder','작업 폴더','');
 const fill=()=>{if(X.popup!==s)return;
  const rows=near.rows,mine=d.folder?.path&&!rows.some(f=>f.path===d.folder.path)?[d.folder]:[];
  setHtml('#dialog-body',option('set-folder','자동 찾기','',{i:-1},'',!d.folder?ic('check'):'')+
   mine.map(f=>option('find-folder',plopFolders.short(f),'',{},f.short||f.path,ic('check'))).join('')+
   (near.done?rows.map((f,i)=>option('set-folder',f.name||f.path.split('/').pop(),'',{i},f.short||f.path,f.path===d.folder?.path?ic('check'):'')).join(''):loadable())+
   '<hr>'+option('find-folder','폴더 찾기','search')+(easy()?'':option('site','작업할 위치','branch',{},d.site?.name||'')))
 };
 fill();if(!near.done)near.wait.then(()=>{fill();if(X.popup===s)q('#layer button')?.focus({preventScroll:true})})
}
