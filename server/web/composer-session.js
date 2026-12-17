// Tab-local only. Never put draft text, retries or attachments into browser storage.
function composerRows(){
  const rows=new Map();
  function row(key){
    if(!rows.has(key)) rows.set(key,{key,files:0,failed:0,waiting:false});
    return rows.get(key);
  }
  for(const [key,text] of Object.entries(DRAFT)){
    if(key!=='wbQuery' && text) row(key).text=true;
  }
  for(const [key,box] of mediaDrafts){
    if(!box.at.length&&!box.atBusy&&!box.sending) continue;
    const r=row(key);
    r.files=box.at.length;
    r.waiting=!!(box.atBusy||box.sending);
    r.failed=box.retry&&!box.sending?1:0;
  }
  for(const [id,list] of pendingThreads){
    for(const p of list){
      if(p.st==='send') row('th:'+id).waiting=true;
      if(p.st==='fail') row('th:'+id).failed++;
    }
  }
  const edit=$('#wb-dialog[open]');
  if(edit?.dataset.pending) row('edit').waiting=edit.dataset.pending==='saving';
  if(s3M?.sh && (s3M.saving||s3M.txt!==String(s3M.sh.text||''))) row('memory').waiting=!!s3M.saving;
  if(ta.value||AT.length||homeSubmission.pending||attBusy||attHeld){
    const r=row('home');
    r.text=!!ta.value; r.files=AT.length;
    r.waiting=!!(homeSubmission.pending||attBusy||attHeld);
  }
  for(const m of D.talk||[]){
    if(!m.tmp||m.role!=='me') continue;
    if(m.failed){ const home=row('home'); home.failed++; home.files+=m.rawOpt?.files?.length||0; }
    if(m.sending) row('home').waiting=true;
  }
  return [...rows.values()];
}
function composerDestination(key){
  if(key==='home') return ['plop',()=>{
    go('plop');
    if(talkList().some(m=>m.tmp&&m.failed&&m.role==='me')) talkOpen(true);
  }];
  if(key==='memo'||key.startsWith('pj:')){
    const page=key==='memo'?'memo':'proj:'+key.slice(3);
    return [key==='memo'?'새 메모':PN(key.slice(3)),()=>{
      go(page); S.quick=page; renderMain();
    }];
  }
  if(key.startsWith('note:')){
    const id=+key.slice(5),m=memoBy(id);
    return [m?.title||'메모에 덧붙이기',m&&(()=>{
      go('memo'); S.sel.memo='memo:'+id; S.narBase=true; renderMain();
    })];
  }
  if(key.startsWith('th:')){
    const id=+key.slice(3),t=wbItem(id),[p,thread]=findT(id);
    return [t?.title||thread?.t||'대화', (t||thread)&&(()=>{
      if(S.page!=='workbench') go('workbench');
      narClose();
      if(t) wbAction('wbOpen',id);
      else openThread(id,false);
    }),p?.n||t?.project];
  }
  if(key==='edit') return ['작업실 초안',()=>$('#wb-dialog textarea')?.focus()];
  if(key==='memory') return ['기억 편집',()=>($('.memta')||doc.querySelector('#wdS textarea.s3ta'))?.focus()];
  const input=$('#mn .pane:not([data-gone]) [data-in="'+CSS.escape(key)+'"]');
  return [key.startsWith('autofix:')?'예약 수정':'요청 답변',input&&(()=>{narClose();input.focus()})];
}
function guardUnload(e){
  if(!composerRows().length) return;
  e.preventDefault(); e.returnValue=true;
}
function reloadWeb(){
  window.removeEventListener('beforeunload',guardUnload);
  location.reload();
}
function showComposers(reload=false){
  if($('#composer-dialog')) return;
  const dlg=doc.createElement('dialog');
  dlg.id='composer-dialog';
  dlg.setAttribute('aria-labelledby','composer-title');
  dlg.setAttribute('aria-describedby','composer-help');
  dlg.innerHTML='<h2 id="composer-title"></h2><p id="composer-help"></p><div class="composer-list"></div>'+
    '<footer><button type="button" autofocus>닫기</button><button type="button" class="apply-web"></button></footer>';
  const close=$('footer button',dlg),apply=$('.apply-web',dlg),list=$('.composer-list',dlg);
  close.onclick=()=>dlg.close();
  dlg.onclose=()=>dlg.remove();
  let previous='';
  function draw(){
    const rows=composerRows(),version=webNew.waiting;
    const signature=JSON.stringify([version,rows]);
    if(previous===signature) return;
    previous=signature;
    const waiting=rows.some(r=>r.waiting);
    const stamps=conversationStamps(rows.filter(r=>r.key.startsWith('th:')).map(r=>{
      const id=+r.key.slice(3);
      return wbItem(id)||findT(id)[1]?.raw||{id};
    }));
    const active=SR.activeElement?.dataset?.resume;
    $('h2',dlg).textContent=rows.length?'작성 중인 항목':version?'새 버전이 있어요':'저장하지 않은 글이 없어요';
    $('#composer-help',dlg).textContent=waiting?'전송이나 저장이 끝나면 새로고침할 수 있어요.':
      rows.length?'이 창에서만 이어 쓸 수 있어요. 새로고침하거나 창을 닫으면 아래 내용이 사라져요.':
      version?'이 창을 새로고침해 새 버전을 적용할 수 있어요.':'이제 창을 닫아도 돼요.';
    list.replaceChildren();
    for(const r of rows){
      const [name,resume,project]=composerDestination(r.key);
      const b=doc.createElement(resume?'button':'div');
      const stamp=r.key.startsWith('th:')?stamps.get(+r.key.slice(3)):'';
      const info=[project,r.failed?'전송 실패 '+r.failed+'건':'',r.text?'작성 중':'',r.files?'첨부 '+r.files+'개':'',r.waiting?'처리 중':''].filter(Boolean);
      b.innerHTML='<span><strong>'+esc(name)+(stamp?' <em>'+esc(stamp)+'</em>':'')+'</strong><small>'+esc(info.join(' · ')||'저장 전')+'</small></span>'+(resume?ic('chev'):'');
      if(resume){
        b.title=name;
        b.dataset.resume=r.key;
        b.onclick=()=>{
          dlg.close(); resume();
          requestAnimationFrame(()=>{
            const el=r.key==='home'?ta:$('#mn .pane:not([data-gone]) [data-in="'+CSS.escape(r.key)+'"]');
            el?.focus({preventScroll:true});
          });
        };
      }
      list.appendChild(b);
      if(active===r.key) b.focus({preventScroll:true});
    }
    apply.hidden=!version&&!reload;
    apply.disabled=waiting;
    apply.textContent=reload?'새로고침':'업데이트';
    close.textContent=rows.length&&(version||reload)?'나중에':'닫기';
  }
  apply.onclick=()=>{
    draw();
    if(apply.disabled||apply.hidden) return;
    if(composerRows().length&&!confirm('이 창에 남은 글과 첨부, 전송 실패 기록을 버리고 새로고침할까요?')) return;
    reloadWeb();
  };
  dlg.syncRows=draw;
  $('.app').appendChild(dlg);
  draw();dlg.showModal();
}
let composerFrame=0;
function scheduleComposerStatus(){
  if(composerFrame) return;
  composerFrame=requestAnimationFrame(()=>{
    composerFrame=0;
    const b=$('.dr .session-link'),count=composerRows().length;
    if(b){
      const label=webNew.waiting?'새 버전':count?'작성 중 '+count:'';
      if(b.textContent!==label){ b.textContent=label; b.hidden=!label; }
    }
    $('#composer-dialog')?.syncRows();
  });
}
function wireComposerSession(){
  window.addEventListener('plop-composer',scheduleComposerStatus);
  window.addEventListener('beforeunload',guardUnload);
  SR.addEventListener('input',scheduleComposerStatus);
  ta.addEventListener('input',scheduleComposerStatus);
}
