// Dialogs are local to the active workspace. Typing in a filter never redraws
// its parent, and a late response cannot replace a newer dialog.
function popup(type,title,content,footer='',wide=false){
 const layer=q('#layer'),quick=type==='mode'||type==='super';
 if(layer.hidden)X.focused=quick?q('#entry'):ui.activeElement;
 X.popup?.release?.();
 if(quick)layer.dataset.quick=type;else delete layer.dataset.quick;
 X.popup={type,key:currentKey()};
 layer.hidden=false;q('#shell').inert=true;
 layer.innerHTML=`<section class="sheet ${wide?'wide':''}" role="dialog" aria-modal="true" aria-labelledby="dialog-title">
  <header><h2 id="dialog-title">${esc(title)}</h2><div class="grow"></div>${icon('dismiss','닫기','x')}</header>
  <div id="dialog-body">${content}</div>${footer?'<div id="dialog-actions">'+footer+'</div>':''}</section>`;
 if(quick)X.popup.release=plopFolders.position(q('.sheet',layer),q('#composer'),q('#request-mode'),layer);
 (q('[autofocus]',layer)||q('input,textarea',layer)||q('button',layer))?.focus({preventScroll:true});
 return X.popup
}
function dismiss(focus=true){
 if(!X.popup)return;
 X.popup.release?.();X.popup.controller?.abort();clearTimeout(X.popup.searchTimer);X.popup=null;
 const layer=q('#layer');layer.hidden=true;delete layer.dataset.quick;layer.replaceChildren();q('#shell').inert=false;
 if(focus&&X.focused?.isConnected)X.focused.focus({preventScroll:true});
 X.focused=null
}
function option(a,label,n='',data={},extra='',right=''){
 return btn(a,label,`${n?ic(n):''}<span class="grow"><b class="truncate">${esc(label)}</b>${extra?'<small>'+esc(extra)+'</small>':''}</span>${right}`,'option',data)
}
function dialogActions(a,title){return textBtn('dismiss','취소','soft')+textBtn(a,title,'primary')}
function projectMenu(){
 popup('projects','프로젝트',option('general','plop과 대화','room',{},'',!X.project&&!X.thread?ic('check'):'')+names().filter(Boolean).map(p=>option('project',p||'그 밖의 일','deskFolder',{p},'',p===X.project?ic('check'):summary(group(p)))).join('')+
  option('new-project','새 프로젝트','plus'))
}
function projectForm(){
 popup('create','새 프로젝트',`<label class="field">이름<input maxlength="40" id="project-name" autofocus placeholder="프로젝트 이름"></label>
 <label class="field">설명<textarea id="project-about" rows="4" placeholder="선택 사항"></textarea></label>`,dialogActions('create','만들기'))
}
async function createProject(){
 const p=q('#project-name').value.trim(),about=q('#project-about').value.trim();
 if(!p){q('#project-name').focus();return}
 if(projectExists(p)){message('이미 사용 중인 프로젝트 이름');return}
 const sheet=X.popup;
 const data=await post('/projects',{name:p,about});
 await refresh();
 if(sheet!==X.popup)return;
 if(!data.ok){message('생성 여부 확인 필요');return}
 dismiss(false);visit(data.project?.name||p)
}
function scopePicker(newThread=false){
 if(!X.project){
  popup('choose','프로젝트 선택',names().filter(Boolean).map(p=>option('choose-project',p,'deskFolder',{p,create:+newThread})).join('')+
   option('new-project','새 프로젝트','plus')+option('general','프로젝트 없이 시작','pencil'));
  return
 }
 const d=draft(),targets=newThread?[{title:'',instruction:'',engine:''}]:d.targets.map(t=>({...t}));
 const sheet=popup('scope',newThread?'새 스레드':'보낼 곳',
  `${group(X.project).length>6?'<label class="searchbox">'+ic('search')+'<input id="scope-filter" placeholder="스레드 찾기" aria-label="스레드 찾기"></label>':''}<div id="choices"></div><div id="instructions"></div>`,
  dialogActions('set-scope',newThread?'입력하기':'선택 완료'),true);
 sheet.targets=targets;sheet.create=newThread;sheet.whole=!X.thread||d.whole;
 drawScope();if(newThread)q('[data-title]')?.focus()
}
function engineOptions(selected){
 return '<option value="">기본 AI</option>'+asList(D.engines).filter(e=>e.ok!==false).map(e=>`<option value="${esc(e.name)}" ${e.name===selected?'selected':''}>${esc(e.label||e.name)}</option>`).join('')
}
function filterChoices(){
 const query=q('#scope-filter')?.value.normalize().toLowerCase().trim();
 for(const b of qa('#choices [data-do=target]'))b.hidden=!!query&&!b.textContent.normalize().toLowerCase().includes(query)
}
function drawScope(){
 const oldScroll=q('.choice-list')?.scrollTop||0;
 const targets=X.popup.targets,rows=group(X.project),has=id=>targets.some(t=>t.id===id),whole=!targets.length&&X.popup.whole,here=!targets.length&&!X.popup.whole;
 setHtml('#choices',`<div class="choice-list">
  ${X.thread?btn('thread-only','이 스레드만',ic('room')+'이 스레드만<span class="grow"></span>'+(here?ic('check'):''),'option '+(here?'chosen':''),{},'aria-pressed="'+here+'"'):''}
  ${btn('all-targets','프로젝트 전체',ic('room')+'프로젝트 전체<span class="grow"></span>'+(whole?ic('check'):''),'option '+(whole?'chosen':''),{},'aria-pressed="'+whole+'"')}
  ${rows.map(t=>btn('target',t.title,`<span class="check">${has(t.id)?ic('check'):''}</span><span class="truncate grow">${displayName(t)}</span>${agent(t.engine)}${mark(t.phase)}`,'option '+(has(t.id)?'chosen':''),{id:t.id,focus:'target'+t.id},'aria-pressed="'+has(t.id)+'"')).join('')}
  ${option('add-target','새 스레드','plus')}</div>`);
 filterChoices();q('.choice-list').scrollTop=oldScroll;
 setHtml('#instructions',targets.map((t,i)=>`<div class="per-thread"><div class="row">
  ${t.id?`<b class="truncate grow">${item(t.id)?displayName(item(t.id)):'스레드 확인 필요'}</b>`:`<input data-title="${i}" class="grow" placeholder="새 스레드 이름" maxlength="40" aria-label="새 스레드 이름" value="${esc(t.title)}">`}
  <select data-engine="${i}" aria-label="스레드에 맡길 AI">${engineOptions(t.engine)}</select>
  ${icon('remove-target','선택 해제','x',{i})}</div>
  <textarea rows="2" data-instruction="${i}" maxlength="8000" aria-label="${esc(item(t.id)?.title||'새 스레드')} 개별 요청" placeholder="개별 요청">${esc(t.instruction)}</textarea></div>`).join(''))
}
function changeTarget(d,mode){
 const s=X.popup,idx=s.targets.findIndex(t=>t.id===+d.id);
 if(mode==='all-targets'||mode==='thread-only'){s.targets=[];s.whole=mode==='all-targets'}
 else if(mode==='remove-target')s.targets.splice(+d.i,1);
 else if(idx>=0&&mode==='target')s.targets.splice(idx,1);
 else{
  if(s.targets.length>=X.index.assignmentLimit){message('스레드는 최대 '+X.index.assignmentLimit+'개');return}
  s.targets.push({...(mode==='add-target'?{title:''}:{id:+d.id}),instruction:'',engine:''})
 }
 drawScope();
 if(mode==='add-target')qa('[data-title]').at(-1)?.focus()
}
function commitScope(){
 const targets=X.popup.targets;
 for(const [i,t] of targets.entries()){
  if(!t.id&&!t.title.trim()){q('[data-title="'+i+'"]').focus();message('새 스레드 이름 필요');return}
  if(t.id&&item(t.id)?.project!==X.project){message('스레드 위치 변경됨');return}
 }
 if(currentKey()!==X.popup.key){dismiss();message('대화가 변경됨 · 다시 선택하세요');return}
 draft().whole=!!X.thread&&!targets.length&&X.popup.whole;dismiss(false);
 draft().targets=targets.map(t=>t.id?t:{...t,title:t.title.trim()});renderControls();q('#entry').focus()
}
function reviewDraft(){
 const d=draft(),f=d.files;
 const dest=d.targets.length?d.targets.map(t=>`<div class="block"><h3>${esc(item(t.id)?.title||t.title)} ${agent(t.engine||d.engine)}</h3>
  <p>${esc(t.instruction||'공통 요청')}</p></div>`).join(''):`<p>${esc(d.whole?X.project:currentTitle())} · ${X.thread&&!d.whole?'이 스레드':'전체'} ${agent(d.engine)}</p>`;
 popup('review','보낼 내용',`<div class="block"><h3>${d.targets.length?'공통 요청':'요청'}</h3><p>${esc(d.text||'내용 없음')}</p>${f.map(x=>`<p>${ic('doc')} ${esc(x.file.name)}</p>`).join('')}</div>${reviewOptions(d)}${dest}`,
 dialogActions('confirm-send',d.targets.length?d.targets.length+'개 스레드에 보내기':'보내기'),true)
}
async function receipt(entry){
 const p=X.project,sheet=popup('receipt','요청 #'+entry,loadable(),' ',true);
 try{
  const data=await jget(roomPath(p)+'/requests/'+entry);
  if(X.popup!==sheet)return;
  setHtml('#dialog-body',requestContext(data.requestContext)+data.results.map(r=>`<section class="block">
   <h3>${agent(r.engine)}${esc(r.title)}${mark(r.status)}</h3><p>${esc(r.request)}</p>
   <b>${r.status==='failed'?'중단 사유':r.status==='canceled'?'취소됨':'결과'}</b><p>${esc(r.text||phases[statusOf(r.status)])}</p>
   ${textBtn('look','옆에서 보기','soft',{id:r.line,job:r.job})} ${textBtn('thread','대화 열기','',{id:r.line})}</section>`).join(''));
  setHtml('#dialog-actions',data.results.some(r=>r.text)?textBtn('combine','결과 모아 묻기','primary',{entry}):textBtn('dismiss','닫기','primary'))
 }catch{if(X.popup===sheet)setHtml('#dialog-body',empty('요청 없음'))}
}
function searchDialog(files=false){
 const s=popup('search',files?'파일 내용 검색':'찾기',
  `<label class="searchbox">${ic('search')}<input id="query" placeholder="${files?'현재 폴더에서 찾기':'프로젝트, 스레드, 파일 찾기'}" autocomplete="off" autofocus></label>
  <div id="matches"></div><div id="hits"></div>`,'',true);
 s.onlyFiles=files;search('')
}
function search(value){
 const word=value.trim().toLowerCase(),s=X.popup;
 s.controller?.abort();s.controller=new AbortController();clearTimeout(s.searchTimer);
 const match=(...arr)=>arr.join(' ').toLowerCase().includes(word);
 const projects=names().filter(p=>p&&match(p)).slice(0,7),threads=ids().filter(t=>match(t.title,t.project,t.engine,t.sub)).slice(0,18),
 results=made().filter(f=>match(f.t,f.p)).slice(0,5);
 const common=projects.map(p=>option('project',p,'deskFolder',{p})).join('')+threads.map(t=>option('thread',t.title,'room',{id:t.id},[t.project,'#'+t.id].filter(Boolean).join(' · '),mark(t.phase))).join('')+
 results.map(r=>option('look',r.t,'doc',{job:r.id},r.p)).join('');
 setHtml('#matches',s.onlyFiles?'':common||'<p class="muted">대화 없음</p>');setHtml('#hits','');
 if(!outputPlace()||!word)return;
 const query=new URLSearchParams({where:outputPlace(),path:s.onlyFiles?X.folder:'',q:value.trim(),max:'30'});
 s.searchTimer=setTimeout(async()=>{
  const c=s.controller;
  try{
   const v=await jget('/files/search?'+query,c.signal);if(X.popup!==s||c.signal.aborted)return;
   const rows=asList(v.hits).map(h=>option('hit',h.path+' · '+h.line,'doc',{path:h.path,line:h.line},String(h.text).slice(0,150))).join('');
   setHtml('#hits',`<h3>현재 작업의 파일</h3>${rows||'<p class="muted">검색 결과 없음</p>'}`)
  }catch{if(!c.signal.aborted&&X.popup===s)setHtml('#hits','<p class="muted">파일 검색 불가</p>')}
 },260)
}
function menu(kind){
 const sheet=(title,contents)=>popup(kind,title,contents);
 if(kind==='layout')sheet('화면 구성',option('focus','대화에 집중하기','room',{},'',X.subtle?ic('check'):'')+
  option('spread','나란히 보기','columns')+option('reset','기본 너비로 되돌리기','split')+
  ['a','w','k'].map((v,i)=>option('theme',['시스템 설정','밝게','어둡게'][i],'drop',{value:v},'',themeMode===v?ic('check'):'')).join(''));
 if(kind==='filter')sheet('상태별 보기',['','me','run','new','wait','done'].map(k=>option('by-state',phases[k]||'모두','',{k},'',(k?mark(k):'')+(X.filter===k?ic('check'):''))).join(''));
 if(kind==='keys')sheet('단축키와 상태 안내',[[MOD+'K','찾기'],[MOD+'N','새 스레드'],[MOD+'B','프로젝트 목록'],[MOD+'\\','검토 창'],[MOD+'1 – 9','대화 탭'],['↵','보내기'],['⇧ ↵','줄 바꾸기'],['Esc','닫기']].map(([k,v])=>`<div class="key-row">${v}<kbd>${k}</kbd></div>`).join('')+
  `<div class="legend">${['me','run','new','wait','done'].map(k=>`<span>${mark(k)} ${phases[k]}${k==='done'?' · 표시 없음':''}</span>`).join('')}</div>`);
 if(kind==='options')sheet(currentTitle(),option('scope','스레드에 나눠 맡기기','split')+
  (X.project?option('project-note','프로젝트 메모','note')+option('manage','프로젝트 관리','deskFolder'):'')+
  (X.thread?option('detail-thread','스레드 관리와 기록','room',{id:X.thread}):'')+
  option('workbench','작업실에서 초안 관리','pencil')+option('history','활동 기록','hist')+option('keys','단축키와 상태 안내','grid'));
 if(kind==='device')sheet('연결',`<div class="block"><h3>${esc(location.hostname)}</h3><p>${X.offline?'응답 없음':'연결됨'}</p></div>`+option('mac-settings','Mac과 기기 설정','monitor')+option('reload','다시 연결','refresh'));
 if(kind==='device-size')sheet('미리보기 크기',Object.entries(viewports).map(([key,[w,h,n]])=>option('resize-preview',n,key==='desktop'?'monitor':'phone',{key},w+' × '+h,X.device===key?ic('check'):'')).join(''));
 if(kind==='settings')sheet('설정',SG3.map(([page,name])=>option('preferences',name,'settings',{page})).join('')+option('keys','단축키와 상태 안내','grid'));
 if(kind==='engine')sheet('맡길 AI',option('set-engine','자동','drop',{name:''},'',!draft().engine?ic('check'):'')+
  asList(D.engines).map(e=>btn('set-engine',e.label||e.name,agent(e.name)+`<small>${esc(!e.ok?'연결 필요':e.cool||'')}</small><span class="grow"></span>${draft().engine===e.name?ic('check'):''}`,'option',{name:e.name},e.ok===false?'disabled':'')).join('')+option('preferences','AI 계정 관리','settings',{page:'eng'}));
 if(kind==='pick-job'){
  const recent=rowsHere().filter(t=>t.job),past=timeline().filter(t=>t.kind==='job'&&!recent.some(r=>r.job===t.id));
  sheet('검토할 결과',recent.map(t=>option('look',t.title,'room',{job:t.job,id:t.id},t.sub,mark(t.phase))).join('')+
   past.map(j=>option('look',j.title,'doc',{job:j.id,id:X.thread},'#'+j.id)).join('')+option('made','만든 것','box'))
 }
}
function projectNote(){
 const p=projectList().find(t=>t.name===X.project);
 const memos=S.memos.filter(t=>t.p===X.project);
 popup('note',X.project+' 메모',`<div class="block"><p>${esc(p?.about||'설명 없음')}</p></div>`+
  memos.map(t=>option('memo-one',t.title||t.src||'메모','note',{id:t.id},t.gist)).join('')+
  option('manage','프로젝트 설정','deskFolder')+option('memo','메모장 열기','note'))
}
async function details(job){
 const sheet=popup('details','작업 #'+job,loadable(),textBtn('look','검토 창에서 보기','primary',{job}),true);
 try{
  const info=(await jget('/jobs/'+job)).job;if(sheet!==X.popup)return;
  const sections=[['요청',info.body||info.raw],['결과',info.result_text||info.summary||info.error],['작업 기록',asList(info.notes).map(n=>n.text||n.t||n.note).filter(Boolean).join('\n')]];
  setHtml('#dialog-body',`<h2>${esc(info.title)} ${mark(info.status)}</h2>`+
   sections.filter(([,s])=>s).map(([name,s])=>`<div class="block"><h3>${name}</h3><p>${esc(s)}</p></div>`).join('')+
   option('full-result','결과와 다음 작업 보기','doc',{job}))
 }catch{if(sheet===X.popup)setHtml('#dialog-body',empty('작업 기록 불러오기 실패'))}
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
 const sheet=popup('edit',file.path,(edit?'<div class="row"><span class="grow">'+(stale?'원본 변경됨 · 초안을 복사한 뒤 원본을 여세요.':'저장하지 않은 내용')+'</span>'+textBtn('discard-edit','초안 버리기')+'</div>':'')+
  '<textarea class="editor code" aria-label="파일 내용" spellcheck="false" autofocus></textarea>',dialogActions('save-file','저장'),true);
 const editor=q('.editor');editor.value=edit?.text??file.text;
 sheet.file={where,path:file.path,etag:edit?.etag||file.etag};sheet.key=key;sheet.original=file.text;
 if(stale||!sheet.file.etag)q('[data-do=save-file]').disabled=true
}
async function saveFile(){
 const s=X.popup;if(!s?.file?.etag||s.saving)return;
 if(s.file.where!==outputPlace()){message('폴더 변경됨 · 이전 작업에서 초안 열기');return}
 const editor=q('.editor'),text=editor.value;
 s.saving=editor.readOnly=true;
 try{
  const ack=await post('/files/write',{...s.file,text});
  if(!ack?.ok||!ack.etag){message('저장 여부 미확인 · 초안 유지');return}
  if(edits.get(s.key)?.text===text)edits.delete(s.key);
  if(s!==X.popup)return;dismiss();if(s.file.where===outputPlace())await browse(s.file.path,true);message('저장됨')
 }catch(e){message(e.status===409?'외부 변경 감지 · 초안 유지':failure(e,'파일 저장 실패'))}
 finally{s.saving=editor.readOnly=false}
}
function closeTool(){
 X.tool='';q('#library').hidden=true;q('#library').replaceChildren();q('#library')._html=null;sidebar()
}
function showTool(name){
 X.tool=name;q('#library').hidden=false;
 if(name==='memo')memoLoad(true);
 if(name==='inbox')ibLoad(true);
 if(name==='auto')autoLoad(true);
 renderLibrary();sidebar()
}
function renderLibrary(){
 if(!X.tool)return;
 const title=navActions.find(([a])=>a===X.tool)?.[1]||'';
 const list=(rows,head)=>rows.length?`<h3>${head}</h3>`+rows.map(t=>option('thread',t.title,'room',{id:t.id},[t.project,t.sub].filter(Boolean).join(' · '),mark(t.phase))).join(''):'';
 let body='',more='';
 if(X.tool==='inbox'){
  const me=ids().filter(t=>t.phase==='me'),other=(X.index.turnCount||0)-me.length;
  body=list(me,'내 차례')+(other>0?option('all-inbox','다른 요청 '+other+'개 확인하기','room',{},'',mark('me')):'')+list(ids().filter(t=>t.phase==='new'),'새 결과')+list(ids().filter(t=>['wait','apply','later'].includes(t.phase)),'기다림');
  more=option('all-inbox','알림과 다른 요청 모두 보기','room')
 }
 if(X.tool==='history'){
  const sorted=[...ids()].sort((a,b)=>b.updated-a.updated);
  body=sorted.map(t=>option('thread',t.title,'clock',{id:t.id},[t.project,age(t.updated),t.sub].filter(Boolean).join(' · '),mark(t.phase))).join('')
 }
 if(X.tool==='made'){
  body=made().map(t=>option('look',t.t,'doc',{job:t.id},[t.p,t.x].filter(Boolean).join(' · '))).join('');
  more=option('manage-made','파일과 미리보기 관리','box')
 }
 if(X.tool==='memo'){
  const notes=S.memos.filter(m=>!['archived','deleted'].includes(m.state));
  body=notes.map(m=>option('memo-one',m.title||m.src||'메모','note',{id:m.id},m.gist||m.p)).join('');
  more=option('manage-memo','메모 작성과 관리','pencil')
 }
 if(X.tool==='auto'){
  const a=autos();
  for(const [key,label] of [['sched','예약'],['addon','기능'],['signal','알림']]){
   const rows=a[key].filter(t=>!t.hide);
   if(rows.length)body+=`<h3>${label}</h3>`+rows.map(t=>option('manage-auto',t.t,'loop',{key,id:t.id},[t.rp,t.tm,t.s,t.lt].filter(Boolean).join(' · '),mark(t.on?'done':'wait'))).join('')
  }
  more=option('manage-auto','예약과 자동화 관리','loop')
 }
 setHtml('#library',`<div class="strip">${icon('main','대화로 돌아가기','back')}<b>${title}</b><div class="grow"></div>${icon('reload','새로고침','refresh')}${icon('main','닫기','x')}</div>
  <div class="library-list"><h1>${title}</h1>${body||empty(X.tool==='inbox'?'확인할 일 없음':'항목 없음')}${more}</div>`)
}
// Specialist forms retain the existing permission, notification and attachment
// workflows. Open them above the workspace, with a single return point.
function auxiliary(page,prepare){
 X.aux=true;host.dataset.aux='';node.inert=true;q('.frame',SR).inert=false;
 try{go(page);prepare?.()}catch{endAux();message('열기 실패')}
}
function endAux(){
 X.aux=false;delete host.dataset.aux;node.inert=false;
 q('.frame',SR).inert=X.on;refresh()
}
function detailThread(id){
 if(!findT(id)?.[1]){auxiliary('inbox');return}
 auxiliary('workbench',()=>openThread(id,true))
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
 const local=['localhost','127.0.0.1','[::1]'].includes(location.hostname);
 const row=level=>{
  const name=level==='base'?'기본값 · '+modeName(inherited):modeName(level);
  return btn('mode-choose',name,`<span class="grow">${esc(name)}</span>${level==='super'?SUPI:''}${choice===level?ic('check'):''}`,
   'option mode-option',{level},' aria-pressed="'+(choice===level)+'"')
 };
 const title='이번 요청'+(d.targets.length?' · '+d.targets.length+'개 스레드':'');
 popup('mode',title,`${d.perm?row('base'):''}${['basic','auto','super'].map(row).join('')}
   <hr>${['read','manual'].map(row).join('')}
   ${local?'<hr>'+textBtn('mac-guide','Mac 접근 권한','mode-guide'):''}`);
 q('[data-level][aria-pressed=true]')?.focus({preventScroll:true})
}
function choosePermission(level,confirmed=false){
 const d=draft();
 if(X.pending.has(currentKey())||!['base','basic','auto','super','manual','read'].includes(level))return;
 if(level==='super'&&d.perm!=='super'&&!confirmed){
  popup('super','이번 요청에 Super 사용',`<p class="mode-warning"><b>${esc(d.targets.length?d.targets.length+'개 스레드':currentTitle())}</b><br>다른 폴더의 파일 수정·실행·설치를 허용합니다. 원본 삭제와 외부 전송 등은 별도로 확인합니다.</p>`,textBtn('mode-back','뒤로','soft')+textBtn('mode-yes','이번만 사용','primary'));return
 }
 if(level==='base')delete d.perm;else d.perm=level;
 renderControls();q('#entry').focus({preventScroll:true})
}
function reviewOptions(d){
 if(!X.index.workfolders&&!X.index.permission)return '';
 const folder=d.folder||d.retry?.folder;
 return `<div class="mode-review">
   <p>${ic('deskFolder')} ${esc(folder?.short||folder?.path||(folder?.none?'폴더 지정 안 함':'폴더 자동 찾기'))}</p>
   ${(folder?.refs||[]).map(x=>'<p>참고 · '+esc(x.short||x.path)+'</p>').join('')}
   <p>${SUPI} ${esc(modeName(requestLevel(d)))} · ${d.perm?'이번 요청만':'기본값'}</p></div>`
}
