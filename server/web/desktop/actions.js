function toggle(k,v=!X[k]){
 if(k==='inspect'&&v){X.peek=here();X.quiet=false}   // 볼 것이 없어 접어 둔 것도 부르면 연다
 X[k]=v;write(k,v);if(k!=='subtle')X.subtle=false;
 if(k==='hidden'&&!v&&innerWidth<1120){X.inspect=false;write('inspect',false)}
 layout();if(!seesPanel())cancelTerm();else if(!guiding()&&(!X.panel||X.tab==='terminal'))loadPanel();else renderInspector();
 if(k==='inspect'&&inWork())renderConversation(false,true)   // 옆에 보이는 시안은 대화에서 그림을 되풀이하지 않는다
}
function toggleSidebar(){toggle('hidden',!q('#shell').classList.contains('no-tree'))}
async function action(b,e){
 /* 창 안의 것을 누르면 다음 창도 처음 누른 단추 옆에 뜬다 */
 X.from=b.closest?.('#layer')&&X.anchor?.isConnected?X.anchor:b;
 const d=b.dataset,a=d.do,id=+d.id,job=+d.job;
 const keep=X.popup?.type==='search'?[]:['view','theme','dismiss','set-engine','recast-go','target','add-target','all-targets','thread-only','remove-target','set-scope','au-w','au-when-save','discard-edit','save-file','create','expand-done','chat-go','rules-save','rule-pr'];
 if(['mode-choose','mode-back','mode-yes'].includes(a)&&X.popup?.key!==currentKey()){dismiss();return}
 if(a==='append-query'){
  const entry=q('#entry'),text=q('#query')?.value.trim();
  if(!text||b.hidden||entry?.disabled||entry?.readOnly||!entry?.getClientRects().length||X.popup?.key!==currentKey())return;
  dismiss(false);
  const end=entry.value.length,join=end&&!/\s$/.test(entry.value)?' ':'';
  entry.setRangeText(join+text,end,end,'end');
  entry.dispatchEvent(new Event('input',{bubbles:true,composed:true}));entry.focus();return
 }
 if(X.popup&&!keep.includes(a))dismiss(false);
 if(a.startsWith('au-'))return autoAct(a.slice(3),d);
 if(a.startsWith('me-'))return memoDo(a.slice(3),d);
 if(a==='sure'||a==='line'||/^(pr|note|notes|file)-(?!search|edit|line)/.test(a))return changeDo(a,d);
 if(a==='undo'){const f=undoing;q('#toast').hidden=true;undoing=null;if(f)await f();return}
 switch(a){
  case 'home':
    if(b.matches('.water'))deskDropSound('open');
    if(b.matches('.brand'))plopSpin(b.querySelector('.logo'),false);
    goHome();break;
  case 'new-auto':showTool('auto',{key:'new',id:'new'});q('#auto-new')?.focus();break;
  case 'drop':if(!b.dataset.moved)tapDrop();break;
  case 'first-step':if(d.k==='send')firstTour();else if(d.k==='schedule')await action({dataset:{do:'new-auto'}});else if(window.plopLinkOpen)window.plopLinkOpen();else preferences('mac');break;
  case 'steps-off':await post('/firstrun/todo',{close:true});if(D.firstrun)D.firstrun.todo=[];renderHome();break;
  case 'home-side':homeSide=d.k;renderHome();break;
  case 'sidebar':toggleSidebar();break;
  case 'activity':toggle('activity');break;
  case 'inspector':toggle('inspect',q('#shell').classList.contains('no-inspector'));break;
  case 'focus':toggle('subtle');break;
  case 'spread':X.subtle=false;X.hidden=false;write('hidden',false);toggle('inspect',true);break;
  case 'reset':X.side=baseWidth();X.split=.5;saveWidths();layout();break;
  case 'theme':theme(d.value);syncTheme();for(const el of qa('.seg button'))el.classList.toggle('chosen',el===b),el.setAttribute('aria-pressed',el===b);break;
  case 'pop':window.open(location.href,'_blank','noopener');break;
  case 'back':move(-1);break;
  case 'forward':move(1);break;
  case 'layout':case 'filter':case 'keys':case 'options':case 'device':case 'device-size':case 'settings':case 'engine':case 'pick-job':menu(a);break;
  case 'preferences':preferences(d.page);break;
  case 'setting-row':preferences(d.p);sfFlash(d.l);break;
  case 'view':setView(d.v);for(const el of qa('#layer [data-do=view]'))el.classList.toggle('chosen',el===b),el.setAttribute('aria-pressed',el===b);break;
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
  case 'more-threads':X.wide.has(d.p)?X.wide.delete(d.p):X.wide.add(d.p);renderTree();
   if(!X.wide.has(d.p))q(`[data-focus="${CSS.escape('more'+d.p)}"]`)?.scrollIntoView({block:'nearest'});break;
  case 'fold-all':X.folded.size<names().length?names().forEach(p=>X.folded.add(p)):X.folded.clear();write('folded',[...X.folded]);renderTree();break;
  case 'aux-close':stepAux();break;
  case 'made-one':pickMade(job);break;
  case 'project-menu':projectMenu();break;
  case 'new-project':projectForm();break;
  case 'create':await createProject();break;
  case 'choose-project':visit(d.p);scopePicker(d.create==='1');break;
  case 'set-room':draft().room=d.p;renderControls();q('#entry').focus();break;
  case 'set-folder':draft().folder=d.i==='-1'?null:X.near?.rows[+d.i]||null;renderControls();q('#entry').focus();break;
  case 'project':if(d.p)visit(d.p);else{X.folded.has('')?X.folded.delete(''):X.folded.add('');renderTree()}break;
  case 'general':goHome();break;
  case 'thread':if(inRoom()&&b.closest?.('#messages')){openBeside(id);break}visit('',id,'push',b.closest?.('#tool-list')?X.tool:'');break;
  case 'moved':item(id)?visit('',id):hpOpenArc();break;   // 되돌리기 전의 차례처럼 보관된 것은 목록에 없다
  case 'close-tab':X.tabs=X.tabs.filter(n=>n!==id);write('tabs',X.tabs);if(id===X.thread)visit(X.project);else renderTabs();break;
  case 'new':scopePicker(true);break;
  case 'scope':scopePicker();break;
  case 'target':case 'add-target':case 'remove-target':case 'all-targets':case 'thread-only':changeTarget(d,a);break;
  case 'set-scope':commitScope();break;
  case 'set-engine':{
   const order=qa('.ais button').map(n=>n.dataset.name),way=Math.sign(order.indexOf(d.name)-order.indexOf(picking().engine));
   if(way){X.popup.touched=true;pickGliding(d.name,{},way);X.popup.fit(way)}
   break
  }
  case 'recast-go':await recastGo(b);break;
  case 'flip':{
   const it=(autos()[d.key]||[]).find(v=>String(v.id)===d.id);if(!it)break;
   const on=!it.on,raw=it.raw,put=v=>{if(d.key==='sched')raw.status=v?'on':'paused';else raw.on=v;renderTool()};
   put(on);
   try{await post(d.key==='sched'?'/schedule/'+raw.id+'/'+(on?'resume':'pause'):d.key==='addon'?'/addons/'+encodeURIComponent(raw.id):'/signals/source/'+encodeURIComponent(raw.id),d.key==='sched'?{}:{on});message(on?'켰어요':'껐어요')}
   catch(e){put(!on);message(failure(e,'바꾸지 못했어요'))}
   break
  }
  case 'main':case 'inbox':case 'auto':case 'made':case 'history':case 'memo':showTool(a);break;
  case 'project-note':projectNote();break;
  case 'kind':X.kind=d.k;renderTool();break;
  case 'made-talk':if(X.avail<TALK&&X.thread)visit(X.project,X.thread);else{X.talk=!X.talk;layout();renderInspector();if(X.talk)q('#entry').focus()}break;
  case 'manage-auto':showTool('auto',d.key?{key:d.key,id:d.id}:null);break;
  case 'manage-memo':if(X.tool!=='memo')showTool('memo');q('#memo-new')?.focus();break;
  case 'memo-one':if(b.matches('.dig-row'))memoGo(d.id);else showTool('memo',{key:d.key||'memo',id:d.id});break;
  case 'full-result':auxiliary('made',()=>openJobResult(job),{title:madeOwner(job)?.title||'결과',one:true});break;
  case 'look':inRoom()&&id&&b.closest('#messages,#activity')?openBeside(id):look(d);break;
  case 'pick-shown':pickSet()?.pick(+d.i);break;
  case 'select-output':chooseOutput(+d.i||0);break;
  case 'beside':openBeside(id);break;
  case 'beside-back':besideBack();break;
  case 'beside-big':visit('',id);break;
  case 'beside-ends':X.ends=!X.ends;renderBeside();break;
  case 'beside-send':await sendBeside();break;
  case 'work-stop':case 'work-on':if(!taskLine.pick(X.thread)&&doing())await pauseWork(doing(),a==='work-stop');break;
  case 'listen':listen();break;
  case 'send':if(b.dataset.phrase)insertDesktopReply(b);else await sendRequest();break;
  case 'request-mode':permissionPicker();break;
  case 'mode-choose':choosePermission(d.level);break;
  case 'mode-yes':choosePermission('super',true);break;
  case 'mode-back':permissionPicker();break;
  case 'mac-guide':window.open('/internal/direct','_blank','noopener,noreferrer');break;
  case 'work-folders':folderMenu();break;
  case 'find-folder':{
   const entry=draft(),key=currentKey();
   if(X.pending.has(key))break;
   const f=await plopFolders.pick(plopFolders.where(X.project||entry.room,entry.whole||entry.targets.length?0:X.thread,entry.text),entry.folder,q('#composer'));
   if(f===undefined){if(key===currentKey())q('#entry').focus({preventScroll:true});break}
   if(key!==currentKey()||entry!==draft()||X.pending.has(key))break;
   entry.folder=f;
   if(key===currentKey()){renderControls();q('#entry').focus()}
   break
  }
  case 'attach':attachMenu();break;
  case 'attach-file':q('#upload').click();break;
  case 'pick-issue':await issuePicker();break;
  case 'remove-file':draft().files.splice(+d.i,1);keepFiles();renderControls();break;
  case 'redo':redo(d.ask?{ask:+d.ask}:{talk:+d.talk});break;
  case 'redo-off':redoOff();break;
  case 'answer-to':answerTo(id);break;
  case 'answer-off':draft().reply=null;renderControls();q('#entry').focus();break;
  case 'to-turn':X.going={key:currentKey(),till:Date.now()+2500};towardTurn();break;
  case 'redo-where':{const r=draft().redo;r.k=r.k==='fork'?'edit':'fork';renderControls();q('#entry').focus();break}
  case 'chat':chatOpen(d.e,d.id);break;
  case 'chat-go':await chatGo();break;
  case 'many':draft().many=!draft().many;renderControls();q('#entry').focus();break;
  case 'site':await sitePicker();break;
  case 'site-pick':draft().site=d.id?{id:d.id,name:d.name}:null;renderControls();q('#entry').focus();break;
  case 'commits':await commitLog();break;
  case 'rules':await rulesOpen();break;
  case 'rules-save':await rulesSave();break;
  case 'rule-pr':b.ariaChecked=String(b.ariaChecked!=='true');break;
  case 'expand-entry':popup('expand','요청 쓰기',`<textarea class="editor" aria-label="요청 쓰기" autofocus>${esc(draft().text)}</textarea>`,textBtn('expand-done','접기','primary'),true);break;
  case 'expand-done':dismiss();q('#entry').focus();break;
  case 'combine':combine(d.entry);break;
  case 'receipt':await receipt(d.entry);break;
  case 'reload':await refresh(true);break;
  case 'open-place':mcOpen(d.name);break;
  case 'earlier':X.limit=Math.min(200,X.limit+60);await readConversation();break;
  case 'bottom':toLatest();break;
  case 'details':await details(job);break;
  case 'inspect-tab':showPanel(d.tab);break;
  case 'meta':popup('meta','작업 정보',metadata());break;
  case 'pin':X.pin=!X.pin;renderInspector();message(X.pin?'이 결과를 위에 고정해요':'고정을 해제했어요');break;
  case 'reload-panel':await loadPanel(false,true);break;
  case 'resize-preview':X.device=d.key;write('device',X.device);layout();renderFooter();break;
  case 'locate':X.locate=!X.locate;markHere();break;
  case 'compare':X.compare=!X.compare;layout();renderInspector();break;
  case 'change':X.file=X.tab==='changes'&&X.file===d.i?'':d.i;if(X.tab==='changes')redrawChanges();else showPanel('changes',false);break;
  case 'checked':toggleCheck(+d.i);break;
  case 'issue':addText(d.url);break;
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
  case 'term-select':X.term=d.tid||null;X.raw=!!d.raw;await loadTerms();break;
  case 'term-new':dismiss();await newTerm(d.shell,d.run);break;
  case 'term-shells':await termShells();break;
  case 'term-ports':await portList();break;
  case 'port':portMenu(d.port);break;
  case 'end-port':portEnd(d.port);break;
  case 'stop-port':await portStop(d.port);break;
  case 'term-write':terminalWrite();break;
  case 'term-interrupt':shell?.type('\x03');break;
  case 'term-stop':popup('end-term','터미널을 종료할까요?','<p>실행 중인 명령도 함께 멈춰요.</p>',dialogActions('stop-term','종료'));break;
  case 'stop-term':if(X.term)await post('/term/'+encodeURIComponent(X.term)+'/close',{});X.term=null;await loadTerms();break;
  case 'dismiss':dismiss();break
 }
}
function setupEvents(){
 const composer=q('#composer');
 ui.addEventListener('focusin',e=>{
  if(composer.contains(e.target)&&X.index?.workfolders)nearFolders()
 });
 let beside=false;   // 글을 끌어 고르다 말풍선 밖에서 놓은 것은 다른 곳을 누른 것이 아니다
 addEventListener('pointerdown',e=>{beside=!e.button&&sayOut()&&besideSay(e)},true);
 addEventListener('click',e=>{if(beside&&sayOut()&&besideSay(e))sayAtHome('');beside=false},true);
 digRowGestures(ui,id=>{const item=digOf(id);if(item)memoDrop(item)});
 ui.addEventListener('click',async e=>{
  const b=e.target.closest('button[data-do]');if(e.target===q('#layer')){dismiss();return}
  if(!b||b.disabled||b.dataset.doing)return;
  e.stopPropagation();b.dataset.doing='true';
  try{await action(b,e)}catch(err){message(failure(err,'하지 못했어요. 다시 눌러 주세요'));if(!err.status)console.warn('plop',err)}
  finally{delete b.dataset.doing}
 });
 ui.addEventListener('contextmenu',e=>{
  if(rowMenuAt(e.target,e.clientX,e.clientY)){e.preventDefault();e.stopPropagation()}
 });
 ui.addEventListener('input',e=>{
  const el=e.target,s=X.popup;
  if(s?.when)whenInput(e);
  if(el.closest('#auto-sheet'))sheetDirty();
  if(el.dataset.focus==='note'&&care.note)care.note.text=el.value;
  if(el.id==='find'){X.find=el.value;renderTree()}
  if(el.id==='beside-entry'){besideTexts.set(X.beside,el.value);renderBesideDock();return}
  if(el.id==='entry'||s?.type==='expand'&&el.matches('.editor')){
   if(el.id==='entry')hush();
   if(el.value)(isHome()?sea:pond).hear(e.data===' ');
   draft().text=el.value;keepText();if(el.id!=='entry')q('#entry').value=el.value;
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
 ui.addEventListener('submit',e=>{e.preventDefault();if(e.target.id==='run')terminalWrite();if(e.target.dataset.form==='ask')sendAsk();if(e.target.dataset.form==='new')makeAuto()});
 q('#upload').onchange=e=>{addFiles(e.target.files);e.target.value=''};
 /* 붙여 넣은 그림과 파일은 작성칸이 받는다. 빈 곳을 눌러 초점이 없어도. 엑셀처럼 글과 그림을 함께 담아 두는 것은 글로 붙는다 */
 doc.addEventListener('paste',e=>{
  const kept=e.clipboardData,el=ui.activeElement,elsewhere=el&&el.id!=='entry'&&(el.matches('input,textarea')||shell?.pre.contains(el));
  if(e.defaultPrevented||!X.on||X.tool||X.popup||X.aux||S.settingsOpen)return;
  if(el?.id==='beside-entry')attPaste(e,()=>message('사진은 스레드를 열고 붙여 주세요'));   // 옆칸 답장은 첨부를 받지 않는다
  else if(!elsewhere&&kept)attPaste(e,addFiles)
 });
 const box=q('#chat');
 box.ondragover=e=>{if(e.dataTransfer.types.includes('Files')){e.preventDefault();box.classList.add('hovering')}};
 box.ondragleave=e=>{if(!box.contains(e.relatedTarget))box.classList.remove('hovering')};
 box.ondrop=e=>{box.classList.remove('hovering');if(e.dataTransfer.files.length){e.preventDefault();addFiles(e.dataTransfer.files)}};
 const log=q('#log');log.addEventListener('scroll',()=>{if(log.clientHeight===X.tall)followEnd()},{passive:true});   // 창의 높이가 막 바뀌었으면 아래에서 본다
 for(const own of ['wheel','pointerdown','keydown'])log.addEventListener(own,()=>{X.going=null},{passive:true});
 log.addEventListener('scrollend',towardTurn);   // 굴리던 힘이 남아 가던 길이 끊겼으면 이어서 간다
 new ResizeObserver(messageHeightChanged).observe(q('#messages'));
 log.addEventListener('foldroom',followEnd);   // 접은 자리를 다 잡은 뒤 끝을 다시 잰다
 // 카드가 누름을 받아 펼치기 전에 자리를 적는다. 그래서 먼저 달고 위에서 먼저 듣는다.
 ui.addEventListener('click',e=>{if(e.target.closest('#messages [aria-expanded="false"],#messages summary'))holdPlace()},true);
 new ResizeObserver(()=>{
  if(X.ended&&!foldRoom.folding(log))log.scrollTop=log.scrollHeight;
  followEnd();
  const note=q('#toast');
  if(note&&!note.hidden)noteSpot(note);
 }).observe(log);
 q('#tabs').onscroll=tabEdges;new ResizeObserver(tabEdges).observe(q('#tabs'));
 q('#tabs').onwheel=e=>{if(!e.deltaX&&e.deltaY)q('#tabs').scrollLeft+=e.deltaY};
 setupGrips();openSea()
}
// 일부 브라우저는 Shift+F10을 눌러도 contextmenu를 보내지 않는다.
function rowMenuAt(target,x,y){
 const b=target?.closest?.('[data-do=thread],[data-do=project],[data-do=memo-one],.work-row');
 if(!b||b.closest('#layer'))return false;
 const el=b.matches('.work-row')?q('[data-id]',b):b,d=el?.dataset;if(!d)return false;
 if(d.do==='memo-one'){
  const m=digOf(d.id);if(!m?.memo)return false;
  X.from=b;memoMore(m);return true
 }
 const kind=d.do==='project'?'proj':'thread',id=kind==='proj'?d.p:+d.id;
 if(x==null){const r=b.getBoundingClientRect();x=r.left+Math.min(32,r.width/2);y=r.bottom}
 return !!id&&moreMenu(kind,id,x,y)
}
/* 자판으로 목록 옮기기: 메뉴 목록은 옮기는 대로 오른쪽이 바뀐다 */
function walk(zone,by){
 const rows=qa(X.tool?'.item':'button:not(:disabled)',zone).filter(b=>b.getClientRects().length);if(!rows.length)return false;
 const focus=ui.activeElement,at=rows.includes(focus)?rows.indexOf(focus):rows.findIndex(b=>b.matches('.chosen')),to=rows[clamp(0,at+by,rows.length-1)];
 to.focus();to.scrollIntoView({block:'nearest'});if(X.tool&&!to.matches('.chosen'))to.click();
 return true
}
studioKeys=function(e){
 if(e.key==='Escape'&&light.on()){e.preventDefault();e.stopImmediatePropagation();light.stop(false);return true}   // 적는 칸이 먼저 받으면 안내가 남는다
 if(X.on&&S.settingsOpen&&(e.metaKey||e.ctrlKey)&&/^k$/i.test(e.key)){e.preventDefault();e.stopImmediatePropagation();light.stop(false);const f=q('.s3find',SR)||doc.querySelector('.s3find');f?.focus();f?.select();return true}
 const alone=!X.on&&!!X.popup?.recast;
 if(!alone&&(!X.on||S.settingsOpen||root.classList.contains('wd-lift')||root.classList.contains('wd-preview')))return false;
 if(alone&&e.key!=='Escape'&&e.key!=='Tab')return true;
 if(e.isComposing||e.keyCode===229||e.defaultPrevented)return true;
 const inMenu=e.composedPath()[0].closest?.('.sb-menu,#ctx');
 if(inMenu)return e.key!=='Escape'||inMenu.id!=='ctx';   // 메뉴 안의 글쇠는 메뉴 것이다. 뒤의 목록이 받으면 이름 칸의 j, k, ? 가 먹힌다
 const el=ui.activeElement,key=e.key,mod=e.metaKey||e.ctrlKey;
 if(!X.popup&&el?.closest('.tc-editor'))return true;
 if(shell&&!X.popup&&shell.pre.contains(el)&&shell.key(e))return true;
 if(X.aux&&!X.popup&&!(mod&&/^[knbj,1-9\[\]]$/i.test(key))&&q('.frame',SR).contains(SR.activeElement))return false;
 /* 얹어 둔 옛 화면의 카드에 적힌 번호 키. 그 안을 누르지 않았어도 적는 중만 아니면 듣는다 */
 if(X.aux&&!X.popup&&!mod&&!e.altKey&&/^[1-9]$/.test(key)&&!el?.matches('input,textarea,[contenteditable=true]'))return false;
 const hit=()=>{e.preventDefault();e.stopImmediatePropagation()};
 if(!X.popup&&!mod&&!e.altKey&&!e.repeat&&(key==='ContextMenu'||key==='F10'&&e.shiftKey)
    &&!el?.closest('input,textarea,[contenteditable=true]')&&rowMenuAt(el)){hit();return true}
 if(key==='Escape'&&q('#ctx',SR)){hit();ctxClose();return true}   // 링크로 보내기의 기간 고르기처럼 작은 메뉴가 떠 있으면 그것만 닫는다
 if(!X.popup&&turnCard.key(e,ui)){hit();return true}
 if(X.popup){
  if(key==='Escape'){hit();dismiss()}
  else if(mod&&key.toLowerCase()==='s'&&X.popup.type==='edit'){hit();q('[data-do=save-file]')?.click()}
  else if(mod&&!e.altKey&&/^[knbj,\\\[\]1-9]$/i.test(key)){hit();if(key.toLowerCase()==='k'){const same=X.popup.type==='search';dismiss();if(!same)searchDialog()}}
  else if(key==='Tab'){
   const list=qa('#layer :is(button,input,textarea,select,a[href]):not(:disabled)').filter(b=>b.getClientRects().length);
   if(e.shiftKey&&el===list[0]){hit();list.at(-1)?.focus()}
   else if(!e.shiftKey&&el===list.at(-1)){hit();list[0]?.focus()}
  }else if(X.popup.type==='mode'&&['ArrowDown','ArrowUp','Home','End'].includes(key)){
   const rows=qa('#dialog-body button:not(:disabled)'),i=rows.indexOf(el);hit();
   rows[key==='Home'?0:key==='End'?rows.length-1:(i+(key==='ArrowDown'?1:-1)+rows.length)%rows.length]?.focus()
  }else if(X.popup.type==='search'&&['ArrowDown','ArrowUp'].includes(key)){
   const list=qa('#matches button,#chats button,#hits button'),i=list.findIndex(b=>b.matches('.at'));hit();
   list[i]?.classList.remove('at');const to=list[(i+(key==='ArrowDown'?1:-1)+list.length)%list.length];to?.classList.add('at');to?.scrollIntoView({block:'nearest'})
  }else if(key==='Enter'&&el?.id==='query'){hit();(q('#matches .at,#chats .at,#hits .at')||q('#matches button,#chats button,#hits button'))?.click()}
  else if(key==='Enter'&&el?.id==='project-name'){hit();q('[data-do=create]').click()}
  return true
 }
 if(INTAB&&e.altKey&&!mod&&!e.shiftKey&&/^(KeyN|Digit[1-9])$/.test(e.code)){hit();if(e.code==='KeyN'){X.from=null;scopePicker(true)}else qa('#tabs .tab')[+e.code.slice(5)-1]?.click();return true}
 if((INTAB?e.altKey&&!mod:mod&&!e.altKey)&&!e.shiftKey&&/^Key[ID]$/.test(e.code)){hit();e.code==='KeyI'?nextTurn():lookChanges();return true}
 if(key==='?'&&!el?.matches('input,textarea,select')){hit();X.from=q('[data-do=keys]');menu('keys');return true}
 if(mod&&!e.altKey){
  const k=key.toLowerCase();
  if(k==='k'){hit();searchDialog()}
  else if(k==='n'){hit();X.from=null;scopePicker(true)}
  else if(k==='b'){hit();toggleSidebar()}
  else if(k==='\\'){hit();if(inWork()&&!X.tool)q('.panels [data-do=inspector]').click()}
  else if(k==='j'){hit();if(inWork()&&!X.tool&&!easy())toggle('activity')}
  else if(k===','){hit();preferences(SG3[0][0])}
  else if(/^[1-9]$/.test(k)){hit();qa('#tabs .tab')[+k-1]?.click()}
  else if(k==='['||k===']'){hit();move(k==='['?-1:1)}
 }
 if(el?.id==='memo-new'&&key==='Enter'){hit();addMemo(el);return true}
 if(X.tool==='memo'&&memoKey(e,el)){hit();return true}
 if(!mod&&!e.altKey&&/^(ArrowUp|ArrowDown|j|k)$/.test(key)&&!el?.matches('input,textarea,select')){
  const zone=X.tool?q('#tool-list'):el?.closest('#tree,#home-flow,#side-body,.worklist');
  if(zone&&walk(zone,/Down|j/.test(key)?1:-1)){hit();return true}
 }
 if(el?.id==='beside-entry'&&key==='Enter'&&!e.shiftKey&&!e.altKey){hit();sendBeside();return true}
 if(el?.id==='entry'&&followUp.shortcut(e,el)&&insertDesktopReply(q('#composer .send.follow-up'))){hit();return true}
 if(el?.id==='entry'&&key==='Enter'&&!e.shiftKey&&!e.altKey){hit();if(q('.send').dataset.do==='send')q('.send').click()}
 if(key==='Escape'){
  if(taskLine.close()){hit();return true}
  if(el?.id==='entry'){hit();if(q('.send').dataset.do==='work-stop')q('.send').click();else el.blur()}
  else if(marker?.has())return true;   // 찍어 둔 핀이 있으면 한 곳씩 거두는 것이 먼저
  else if(X.locate){hit();X.locate=false;markHere()}
  else if(el?.id==='find'){hit();q('[data-do=tree-search]').click()}
  else if(X.aux==='page'){hit();stepAux()}
  else if(X.subtle){hit();toggle('subtle',false)}
  else if(sayOut()){hit();sayAtHome('')}
 }
 return true
}
