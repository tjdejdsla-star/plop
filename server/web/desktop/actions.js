function toggle(k,v=!X[k]){
 X[k]=v;write(k,v);if(k!=='subtle')X.subtle=false;
 if(k==='hidden'&&!v&&innerWidth<1120){X.inspect=false;write('inspect',false)}
 layout();if(!X.inspect||X.subtle)cancelTerm();else if(!X.panel||X.tab==='terminal')loadPanel()
}
function toggleSidebar(){toggle('hidden',!q('#shell').classList.contains('no-tree'))}
async function action(b,e){
 const d=b.dataset,a=d.do,id=+d.id,job=+d.job;
 const keep=['dismiss','target','add-target','all-targets','thread-only','remove-target','set-scope','discard-edit','save-file','create','expand-done'];
 if(['mode-choose','mode-back','mode-yes'].includes(a)&&X.popup?.key!==currentKey()){dismiss();return}
 if(X.popup&&!keep.includes(a))dismiss(false);
 switch(a){
  case 'home':closeTool();visit(X.project);break;
  case 'sidebar':toggleSidebar();break;
  case 'activity':toggle('activity');break;
  case 'inspector':toggle('inspect',q('#shell').classList.contains('no-inspector'));break;
  case 'focus':toggle('subtle');break;
  case 'spread':X.subtle=false;X.hidden=false;write('hidden',false);toggle('inspect',true);break;
  case 'reset':X.side=280;X.split=.5;write('width',280);write('split',.5);layout();break;
  case 'theme':theme(d.value);syncTheme();break;
  case 'pop':window.open(location.href,'_blank','noopener');break;
  case 'back':move(-1);break;
  case 'forward':move(1);break;
  case 'layout':case 'filter':case 'keys':case 'options':case 'device':case 'device-size':case 'settings':case 'engine':case 'pick-job':menu(a);break;
  case 'preferences':preferences(d.page);break;
  case 'usage':preferences('use');break;
  case 'mac-settings':preferences('mac');break;
  case 'by-state':X.filter=d.k;sidebar();break;
  case 'clear-filter':X.filter=X.find=q('#find').value='';sidebar();break;
  case 'tree-search':{
   const el=q('#pj-search');el.hidden=!el.hidden;X.find=q('#find').value='';renderTree();
   if(!el.hidden)q('#find').focus();break
  }
  case 'search':searchDialog();break;
  case 'file-search':searchDialog(true);break;
  case 'fold':X.folded.has(d.p)?X.folded.delete(d.p):X.folded.add(d.p);
   write('folded',[...X.folded]);renderTree();break;
  case 'main':closeTool();break;
  case 'project-menu':projectMenu();break;
  case 'new-project':projectForm();break;
  case 'create':await createProject();break;
  case 'choose-project':visit(d.p);scopePicker(d.create==='1');break;
  case 'project':visit(d.p);break;
  case 'general':visit('');q('#entry').focus();break;
  case 'thread':visit('',id);break;
  case 'close-tab':X.tabs=X.tabs.filter(n=>n!==id);write('tabs',X.tabs);if(id===X.thread)visit(X.project);else renderTabs();break;
  case 'new':scopePicker(true);break;
  case 'scope':scopePicker();break;
  case 'target':case 'add-target':case 'remove-target':case 'all-targets':case 'thread-only':changeTarget(d,a);break;
  case 'set-scope':commitScope();break;
  case 'set-engine':draft().engine=d.name;renderControls();q('#entry').focus();break;
  case 'inbox':case 'auto':case 'made':case 'history':case 'memo':showTool(a);break;
  case 'project-note':projectNote();break;
  case 'manage':auxiliary('proj:'+X.project);break;
  case 'workbench':auxiliary('workbench');break;
  case 'manage-made':auxiliary('made');break;
  case 'manage-auto':auxiliary('auto',()=>{if(d.key){S.autoSeg=d.key;S.sel.auto='auto:'+d.key+':'+d.id;render(true)}});break;
  case 'manage-memo':auxiliary('memo');break;
  case 'memo-one':auxiliary('memo',()=>{S.sel.memo='memo:'+d.id;push({t:'memo',id})});break;
  case 'all-inbox':auxiliary('inbox');break;
  case 'full-result':auxiliary('made',()=>openJobResult(job));break;
  case 'detail-thread':case 'decision-details':detailThread(id);break;
  case 'look':look(d);break;
  case 'decide':await decide(d);break;
  case 'send':case 'confirm-send':await sendRequest();break;
  case 'review-request':reviewDraft();break;
  case 'request-mode':permissionPicker();break;
  case 'mode-choose':choosePermission(d.level);break;
  case 'mode-yes':choosePermission('super',true);break;
  case 'mode-back':permissionPicker();break;
  case 'mac-guide':window.open('/internal/direct','_blank','noopener,noreferrer');break;
  case 'work-folders':{
   const entry=draft(),key=currentKey();
   if(X.pending.has(key))break;
   const f=await plopFolders.pick(plopFolders.where(X.project,entry.whole||entry.targets.length?0:X.thread,entry.text),entry.folder,q('#composer'));
   if(f===undefined){if(key===currentKey())q('#entry').focus({preventScroll:true});break}
   if(key!==currentKey()||entry!==draft()||X.pending.has(key))break;
   entry.folder=f;
   if(key===currentKey()){renderControls();q('#entry').focus()}
   break
  }
  case 'attach':q('#upload').click();break;
  case 'remove-file':draft().files.splice(+d.i,1);renderControls();break;
  case 'expand-entry':popup('expand','요청 쓰기',`<textarea class="editor" aria-label="요청 쓰기" autofocus>${esc(draft().text)}</textarea>`,textBtn('expand-done','접기','primary'),true);break;
  case 'expand-done':dismiss();q('#entry').focus();break;
  case 'combine':combine(d.entry);break;
  case 'receipt':await receipt(d.entry);break;
  case 'reload':await refresh(true);break;
  case 'earlier':X.limit=Math.min(200,X.limit+60);await readConversation();break;
  case 'bottom':q('#log').scrollTo({top:q('#log').scrollHeight,behavior:reduce.matches?'instant':'smooth'});break;
  case 'details':await details(job);break;
  case 'inspect-tab':showPanel(d.tab);break;
  case 'meta':
   if(X.tab!=='preview'||q('#shell').classList.contains('no-meta')&&X.meta)popup('meta','작업 정보',metadata());
   else{toggle('meta');if(q('#shell').classList.contains('no-meta')&&X.meta)popup('meta','작업 정보',metadata());renderInspector()}
   break;
  case 'pin':X.pin=!X.pin;renderInspector();message(X.pin?'결과 고정됨':'고정 해제됨');break;
  case 'reload-panel':await loadPanel();break;
  case 'resize-preview':X.device=d.key;write('device',X.device);layout();renderFooter();break;
  case 'locate':X.locate=!X.locate;renderInspector();if(X.locate)message('수정할 위치 선택');break;
  case 'point':{
   const r=b.getBoundingClientRect(),[width,height,kind]=viewports[X.device];
   const x=e.detail?Math.round((e.clientX-r.left)*width/r.width):Math.round(width/2),y=e.detail?Math.round((e.clientY-r.top)*height/r.height):Math.round(height/2);
   X.locate=false;renderInspector();insertFeedback('작업 #'+X.job+' · '+kind+' '+width+'×'+height+' · 위치 ('+x+', '+y+')\n');break
  }
  case 'compare':X.compare=!X.compare;layout();renderInspector();break;
  case 'shot':X.shot=(X.shot+1)%X.panel.shots.length;renderInspector();break;
  case 'change':X.file=d.i;showPanel('changes',false);break;
  case 'checked':toggleCheck(+d.i);break;
  case 'next-change':X.file=String((+X.file+1)%X.patch.files.length);renderInspector();break;
  case 'line':case 'file-note':quoteChange(d);break;
  case 'read-file':await browse(d.path,true);break;
  case 'browse':await browse(d.path);break;
  case 'hit':showPanel('files',false);await browse(d.path,true,+d.line);break;
  case 'file-line':insertFeedback(X.fileData.path+' · '+d.n+'행\n> '+X.fileData.text.split('\n')[+d.n-1].trim().slice(0,240)+'\n');break;
  case 'add-path':insertFeedback(d.path);break;
  case 'file-edit':editFile();break;
  case 'discard-edit':
   if(b.dataset.ask){edits.delete(X.popup.key);editFile()}
   else{b.dataset.ask='1';b.textContent='버리고 원본 열기'}
   break;
  case 'save-file':await saveFile();break;
  case 'terminal':showPanel('terminal');break;
  case 'term-select':X.term=d.tid||null;await loadTerms();break;
  case 'term-new':{
   const where=outputPlace();if(!where){message('프로젝트 또는 스레드 선택');break}
   const result=await post('/term',{where,cols:80,rows:24});
   if(!result.id||outputPlace()!==where)break;
   X.term=result.id;await loadTerms();q('#command')?.focus();break
  }
  case 'term-write':await terminalWrite();break;
  case 'term-interrupt':await terminalWrite('\x03');break;
  case 'term-stop':popup('end-term','터미널을 종료할까요?','<p>실행 중인 명령도 중단됩니다.</p>',dialogActions('stop-term','종료'));break;
  case 'stop-term':if(X.term)await post('/term/'+encodeURIComponent(X.term)+'/close',{});X.term=null;await loadTerms();break;
  case 'dismiss':dismiss();break
 }
}
function setupEvents(){
 const composer=q('#composer');
 function showOptions(on){composer.classList.toggle('editing',on)}
 ui.addEventListener('focusin',e=>{
  if(e.target.id==='entry')showOptions(true);
  else if(!X.popup&&!composer.contains(e.target)&&!e.target.closest('#layer'))showOptions(false)
 });
 ui.addEventListener('pointerdown',e=>{
  if(!X.popup&&!composer.contains(e.target)&&!e.target.closest('#layer'))showOptions(false)
 },true);
 ui.addEventListener('click',async e=>{
  const b=e.target.closest('button[data-do]');if(e.target===q('#layer')){dismiss();return}
  if(!b||b.disabled||b.dataset.doing)return;
  e.stopPropagation();b.dataset.doing='true';
  try{await action(b,e)}catch(err){message(failure(err,'작업 실패'));if(!err.status)console.warn('plop',err)}
  finally{delete b.dataset.doing}
 });
 ui.addEventListener('input',e=>{
  const el=e.target,s=X.popup;
  if(el.id==='find'){X.find=el.value;renderTree()}
  if(el.id==='entry'||s?.type==='expand'&&el.matches('.editor')){
   draft().text=el.value;if(el.id!=='entry')q('#entry').value=el.value;
   fitInput();renderControls()
  }
  if(el.id==='query'&&!e.isComposing)search(el.value);
  if(s?.type==='edit'&&el.matches('.editor'))rememberEdit(s,el.value);
  if(s?.type==='scope'){
   if(el.id==='scope-filter')filterChoices();
   if(el.hasAttribute('data-instruction'))s.targets[+el.dataset.instruction].instruction=el.value;
   if(el.hasAttribute('data-title'))s.targets[+el.dataset.title].title=el.value;
   if(el.hasAttribute('data-engine'))s.targets[+el.dataset.engine].engine=el.value
  }
 });
 ui.addEventListener('compositionend',e=>{if(e.target.id==='query')search(e.target.value)});
 ui.addEventListener('submit',e=>{e.preventDefault();if(e.target.id==='run')terminalWrite()});
 q('#upload').onchange=e=>{addFiles(e.target.files);e.target.value=''};
 q('#entry').onpaste=e=>{if(e.clipboardData?.files.length){e.preventDefault();addFiles(e.clipboardData.files)}};
 const box=q('#chat');
 box.ondragover=e=>{if(e.dataTransfer.types.includes('Files')){e.preventDefault();box.classList.add('hovering')}};
 box.ondragleave=e=>{if(!box.contains(e.relatedTarget))box.classList.remove('hovering')};
 box.ondrop=e=>{box.classList.remove('hovering');if(e.dataTransfer.files.length){e.preventDefault();addFiles(e.dataTransfer.files)}};
 q('#log').addEventListener('scroll',followEnd,{passive:true});
 q('#tabs').onwheel=e=>{if(!e.deltaX&&e.deltaY)q('#tabs').scrollLeft+=e.deltaY};
 setupGrips()
}
studioKeys=function(e){
 if(!X.on||X.aux||S.settingsOpen||root.classList.contains('wd-lift')||root.classList.contains('wd-preview'))return false;
 if(e.isComposing||e.keyCode===229||e.defaultPrevented)return true;
 const el=ui.activeElement,key=e.key,mod=e.metaKey||e.ctrlKey;
 const hit=()=>{e.preventDefault();e.stopImmediatePropagation()};
 if(X.popup){
  if(key==='Escape'){hit();dismiss()}
  else if(mod&&key.toLowerCase()==='s'&&X.popup.type==='edit'){hit();q('[data-do=save-file]')?.click()}
  else if(key==='Tab'){
   const list=qa('#layer :is(button,input,textarea,select,a[href]):not(:disabled)').filter(b=>b.getClientRects().length);
   if(e.shiftKey&&el===list[0]){hit();list.at(-1)?.focus()}
   else if(!e.shiftKey&&el===list.at(-1)){hit();list[0]?.focus()}
  }else if(X.popup.type==='mode'&&['ArrowDown','ArrowUp','Home','End'].includes(key)){
   const rows=qa('#dialog-body button:not(:disabled)'),i=rows.indexOf(el);hit();
   rows[key==='Home'?0:key==='End'?rows.length-1:(i+(key==='ArrowDown'?1:-1)+rows.length)%rows.length]?.focus()
  }else if(X.popup.type==='search'&&['ArrowDown','ArrowUp'].includes(key)){
   const list=qa('#query,#matches button,#hits button'),i=list.indexOf(el);hit();
   list[(i+(key==='ArrowDown'?1:-1)+list.length)%list.length]?.focus()
  }else if(key==='Enter'&&el?.id==='query'){hit();q('#matches button,#hits button')?.click()}
  else if(key==='Enter'&&el?.id==='project-name'){hit();q('[data-do=create]').click()}
  return true
 }
 if(mod&&!e.altKey){
  const k=key.toLowerCase();
  if(k==='k'){hit();searchDialog()}
  else if(k==='n'){hit();scopePicker(true)}
  else if(k==='b'){hit();toggleSidebar()}
  else if(k==='\\'){hit();q('[data-do=inspector]').click()}
  else if(/^[1-9]$/.test(k)){hit();qa('#tabs .tab')[+k-1]?.click()}
  else if(k==='['||k===']'){hit();move(k==='['?-1:1)}
 }
 if(el?.id==='entry'&&key==='Enter'&&!e.shiftKey&&!e.altKey){hit();q('.send').click()}
 if(key==='Escape'){
  if(el?.id==='entry'){hit();el.blur();q('#composer').classList.remove('editing')}
  else if(X.locate){hit();X.locate=false;renderInspector()}
  else if(el?.id==='find'){hit();q('[data-do=tree-search]').click()}
  else if(X.tool){hit();closeTool()}
  else if(X.subtle){hit();toggle('subtle',false)}
 }
 return true
}
