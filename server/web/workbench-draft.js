// Share text only on explicit save. Never send an editor change to the chat.
function wbEdit(t){
  if(!t||$('#wb-dialog')) return;
  const d=doc.createElement('dialog');
  d.id='wb-dialog'; d.setAttribute('aria-label','초안 편집');
  d.innerHTML=`<h2>초안</h2><b>${esc(t.title)}</b>
    <textarea autofocus aria-label="초안 내용" placeholder="다음에 보낼 글"></textarea>
    <p class="wb-help">같은 서버에 연결된 기기에서 이어 쓸 수 있어요. 저장해도 AI에 보내지 않아요.</p>
    <section class="wb-remote" aria-live="polite" hidden>
      <strong>다른 기기에서 저장한 글</strong>
      <p tabindex="0"></p>
      <div><button id="wb-join">앞에 붙이기</button><button id="wb-adopt">저장본 사용</button></div>
    </section>
    <div role="alert"></div>
    <footer><button id="wb-clear">비우기</button><span></span><button id="wb-cancel">취소</button><button id="wb-save">저장</button></footer>`;
  const ta=$('textarea',d),save=$('#wb-save',d),clear=$('#wb-clear',d),cancel=$('#wb-cancel',d);
  const comparison=$('.wb-remote',d),join=$('#wb-join',d),notice=$('[role=alert]',d);
  const adopt=$('#wb-adopt',d);
  let base=t, latest=t, saving=false;
  const normalized=()=>ta.value.trim()?ta.value:'';
  ta.value=t.draft;
  const conflict=()=>latest.rev!==base.rev && latest.draft!==base.draft && latest.draft!==normalized();
  function update(){
    const n=Array.from(ta.value).length;
    const changed=conflict();
    d.dataset.pending=saving?'saving':normalized()!==latest.draft?'edited':'';
    scheduleComposerStatus();
    $('footer span',d).textContent=n+' / 4,000';
    save.disabled=saving||n>4000||normalized()===latest.draft;
    save.textContent=saving?'저장 중…':changed?'내 글로 저장':'저장';
    clear.disabled=saving||!n;
    cancel.disabled=saving;
    ta.readOnly=saving;
    comparison.hidden=!changed;
    $('.wb-help',d).hidden=changed;
    if(changed){
      const p=$('p',comparison),remote=latest.draft||'저장한 글을 비웠어요.';
      if(p.textContent!==remote) p.textContent=remote;
      join.hidden=!latest.draft||!ta.value;
      join.disabled=adopt.disabled=saving;
    }
  }
  d.onWorkbenchChange=item=>{
    if(!item||item.id!==t.id||typeof item.draft!=='string'||!Number.isSafeInteger(item.rev)||item.rev<=latest.rev) return;
    latest=item;
    if(item.draft===normalized()) base=item;
    if(!saving){
      notice.textContent='';
      update();
    }
  };
  d.dataset.thread=String(t.id);
  ta.oninput=()=>{notice.textContent='';update()};
  cancel.onclick=()=>d.close();
  clear.onclick=()=>{ta.value='';ta.oninput();ta.focus()};
  adopt.onclick=()=>{
    if(!conflict()||saving) return;
    if(ta.value!==base.draft&&!confirm('입력 중인 글을 다른 기기의 저장본으로 바꿀까요?')) return;
    base=latest;
    ta.value=latest.draft;
    ta.oninput();
    ta.focus();
  };
  join.onclick=()=>{
    if(!conflict()||saving) return;
    const prefix=latest.draft+(ta.value?'\n\n':'');
    const cursor=ta.selectionStart+prefix.length;
    ta.setRangeText(prefix,0,0,'end');
    base=latest;
    ta.oninput();
    ta.focus();ta.setSelectionRange(cursor,cursor);
  };
  d.oncancel=e=>{if(saving)e.preventDefault()};
  d.onclose=()=>{d.remove();scheduleComposerStatus()};
  save.onclick=async()=>{
    if(save.disabled) return;
    const replace=conflict();
    if(!ta.value.trim()){
      if(!confirm('저장한 초안을 비울까요?')) return;
    }else if(replace&&!confirm('다른 기기에서 저장한 글을 지금 작성한 글로 바꿀까요?')) return;
    // A newer revision can contain the original text again. Use the most recent
    // version shown, and let the server reject edits made after that point.
    const rev=latest.rev,submitted=normalized();
    saving=true;notice.textContent='';update();
    let receipt,problem;
    try{
      // Do not replay a write after a gateway error. Check the committed version instead.
      receipt=await post1('/workbench/'+t.id+'/draft',{rev,text:submitted});
    }catch(e){problem=e}
    const matched=Number.isSafeInteger(receipt?.rev)&&receipt.rev>rev&&receipt.text===submitted;
    if(!matched&&(!problem?.status||problem.status===409||problem.status>=500)) await wbLoad();
    if(!d.open) return;
    // An event can announce a second edit while the first acknowledgement is in flight.
    if((matched&&receipt.rev>latest.rev)||(latest.rev>rev&&latest.draft===submitted)){
      d.close(); wToast('초안을 저장했어요'); if(matched) wbLoad();
      return;
    }
    saving=false;update();
    notice.textContent=conflict()?(matched?'저장 직후 다른 기기에서 다시 수정했어요.':''):
      problem?.plop?problem.message:'저장 여부를 확인하지 못했어요. 작성한 글은 그대로 두었어요.';
    ta.focus();
  };
  update();
  $('.app').appendChild(d); d.showModal();
}
