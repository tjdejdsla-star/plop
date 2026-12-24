// The workspace stays mounted while the settings panel is open. Keep #wdS in
// light DOM so the existing controls, forms and theme still use the same IDs.
let settingsOrigin=null;
function makeSettingsPane(){
  const layer=doc.createElement('div');
  layer.className='settings-layer';
  layer.hidden=true;
  layer.innerHTML=`<section class="settings-pane" role="dialog" aria-label="설정" tabindex="-1">
    <nav class="settings-rail" aria-label="설정 항목">
      <h2>설정<button class="s3back" type="button" aria-label="설정 닫기" title="설정 닫기 (Esc)" data-act="setback"><span class="bk">${ic('back')}</span><span class="cx">${ic('x')}</span></button></h2>
      <div class="s3nav"><p class="s3gl">앱 설정</p><p class="s3gl g2">AI 및 연결</p>${SG3.map(([key,label])=>`<button type="button" class="s3li" data-act="gs" data-v="${key}">
        <svg viewBox="0 0 24 24" aria-hidden="true">${SG3I[key].split('|').map(d=>(d[0]==='='?`<path d="${d.slice(1)}" fill="currentColor" stroke="none" fill-rule="evenodd"/>`:d[0]==='~'?`<path d="${d.slice(1)}" class="cut"/>`:`<path d="${d}"/>`)).join('')}</svg>
        <span>${esc(label)}</span>${ic('chev','chv')}</button>`).join('')}</div>
    </nav>
    <div class="settings-main">
      <div class="settings-tools">
        <button type="button" class="settings-back" data-act="setlist" aria-label="설정 목록" title="설정 목록">${ic('back')}</button>
        <label class="settings-picker">
          <svg viewBox="0 0 20 20" aria-hidden="true"><path d="M7 5h10M7 10h10M7 15h10M3 5h.1M3 10h.1M3 15h.1"/></svg>
          <span>설정 항목</span>${ic('chev')}
          <select aria-label="설정 항목">${SG3.map(([key,label])=>`<option value="${key}">${esc(label)}</option>`).join('')}</select>
        </label>
        <button type="button" class="settings-close" data-act="setback" aria-label="설정 닫기" title="설정 닫기 (Esc)">${ic('x')}</button>
      </div>
      <div class="settings-scroll" tabindex="-1"><slot name="settings"></slot></div>
    </div>
  </section>`;
  $('.app').appendChild(layer);
  layer.querySelector('select').addEventListener('change',e=>settingsChoose(e.target.value));
  layer.addEventListener('click',e=>{ if(e.target===layer) settingsClose(); });
  return layer;
}
function settingsSync(){
  const layer=$('.settings-layer'), open=!!(S.on&&S.settingsOpen);
  if(!layer) return;
  layer.hidden=!open;
  const button=$('.dr [data-act="legacy"][data-v="set"]');
  if(button) button.setAttribute('aria-expanded',String(open));
  if(!open) return;
  const key=s3Cur();
  for(const b of layer.querySelectorAll('[data-act="gs"]')){
    const current=b.dataset.v===key;
    b.classList.toggle('on',current);
    if(current)b.setAttribute('aria-current','page');else b.removeAttribute('aria-current');
  }
  const pick=layer.querySelector('select');
  if(pick.value!==key) pick.value=key;
  layer.querySelector('.settings-pane').setAttribute('aria-modal',String(narOn()||S.drHide));
}
// 안쪽 화면(기기 잇기, 휴지통 …)은 저마다의 뒤로 단추로만 걷힌다. 걷지 않고 다른 항목을 고르거나 설정을 닫으면 그 화면이 남아 있다
const settingsBack=()=>doc.querySelector('#wdS .s3bk,#wdS .pw-back');
function settingsChoose(key){
  if(!SG3.some(g=>g[0]===key)) return;
  settingsBack()?.click();
  const changed=s3Cur()!==key;
  S.setSec=key;
  try{ localStorage.setItem('plopSetG',key); }catch(_){}
  const area=$('.settings-scroll');
  if(area && (changed || !area.dataset.section)) area.scrollTop=0;
  if(area){
    area.dataset.section=key;
    if(changed && !matchMedia('(prefers-reduced-motion: reduce)').matches){
      area._enter?.cancel();
      area._enter=area.animate([{opacity:.76,transform:'translateY(4px)'},{opacity:1,transform:'none'}],{duration:170,easing:'ease-out'});
    }
  }
  setNav();
  if(key==='use') xUse();
  if(key==='perm') pmFill();
}
/* 좁은 창: 목록(true) 또는 고른 항목 한 장(false). 넓은 창에서는 둘이 나란히라 뜻이 없다. */
function settingsList(on,focus){
  const layer=$('.settings-layer'); if(!layer) return;
  layer.classList.toggle('list',on);
  if(focus&&narOn()) $(on?'.settings-rail .on':'.settings-back')?.focus({preventScroll:true});
}
function settingsUnderlay(open){
  // Preserve an existing inert state and leave the confirmation sheet available.
  if(open){
    for(const el of doc.querySelectorAll('.phone .views,.phone #composer,.phone #dock')){
      if(!el.inert){el.inert=true;el.dataset.settingsUnderlay='';}
    }
  }else{
    for(const el of doc.querySelectorAll('[data-settings-underlay]')){
      el.inert=false;
      delete el.dataset.settingsUnderlay;
    }
  }
}
function settingsOpen(page){
  S.navRevision=(S.navRevision||0)+1;
  workDismiss();
  if(!S.settingsOpen) {
    settingsOrigin=SR.activeElement||doc.activeElement;
    if(settingsOrigin===doc.body||settingsOrigin===host) settingsOrigin=null;
    S.settingsOpen=true;
    if(!$('.settings-layer')) makeSettingsPane();
    narClose();
    root.classList.add('wd-settings');
    settingsUnderlay(true);
    setEnter();
    xSetRow();
  }
  settingsChoose(SG3.some(g=>g[0]===page)?page:s3Cur());
  settingsList(page==='set'&&narOn());   // 넓게 열었다가 좁히면 보던 항목이 남는다
  try{ tabsRoom() }catch(_){}
  const target=$('.settings-rail .on');
  (target?.offsetWidth?target:$('.settings-picker select').offsetWidth?$('.settings-picker select'):$('.settings-back')).focus({preventScroll:true});
}
function settingsClose(restore=true){
  if(!S.settingsOpen) return;
  settingsBack()?.click();
  S.settingsOpen=false;
  accountDismiss();
  const area=$('.settings-scroll');
  if(area){area._enter?.cancel();delete area.dataset.section;}
  root.classList.remove('wd-settings');
  settingsUnderlay(false);
  setNav();
  try{ tabsRoom() }catch(_){}
  drawerState(false);
  const origin=settingsOrigin;
  settingsOrigin=null;
  if(!restore||!S.on) return;
  const fallback=narOn()||S.drHide?$('.drshow'):$('.dr [data-act="legacy"][data-v="set"]');
  const target=origin?.isConnected&&origin!==doc.body&&origin.offsetWidth&&!origin.closest('[inert]')?origin:fallback;
  target?.focus({preventScroll:true});
}
function settingsKeys(e){
  if(!S.settingsOpen) return false;
  const target=e.composedPath()[0];
  if(accountUI.adding&&e.key==='Tab'){
    const items=[...doc.querySelectorAll('#wdS .acct-sheet :is(button,input,a[href])')].filter(el=>!el.disabled&&el.getClientRects().length);
    if(!items.includes(target)||target===(e.shiftKey?items[0]:items.at(-1))){
      e.preventDefault();(e.shiftKey?items.at(-1):items[0])?.focus();
    }
    return true;
  }
  if(e.key==='Escape'||((e.metaKey||e.ctrlKey)&&e.key==='[')){
    e.preventDefault();e.stopImmediatePropagation();
    if(accountUI.adding){(accountUI.step===3&&accountUI.wait.cancel||(()=>accountAction('cancel')))();return true}
    const gs=doc.querySelector('#wdS .direct-form:not([hidden]) #direct-close:not([hidden])');if(gs){gs.click();return true}
    const back=settingsBack();
    if(back&&back.offsetWidth) back.click();else if(narOn()&&!$('.settings-layer').classList.contains('list')) settingsList(true,true);else settingsClose();
    return true;
  }
  if(target.matches?.('[data-act="gs"]')&&['ArrowUp','ArrowDown','Home','End'].includes(e.key)){
    e.preventDefault();e.stopImmediatePropagation();
    const rows=$$('.settings-rail .s3li');
    const n=e.key==='Home'?0:e.key==='End'?rows.length-1:rows.indexOf(target)+(e.key==='ArrowDown'?1:-1);
    if(rows[n]){ rows[n].focus(); settingsChoose(rows[n].dataset.v); }
    return true;
  }
  if(e.key==='Tab'&&(narOn()||S.drHide)){
    const items=[...$$('.settings-pane button,.settings-pane select'),...doc.querySelectorAll('#wdS :is(button,a[href],input,select,textarea,[tabindex])')]
      .filter(b=>b.tabIndex>=0&&!b.disabled&&b.getClientRects().length&&!b.closest('[inert]'));
    if(items.length&&(!items.includes(target)||target===(e.shiftKey?items[0]:items.at(-1)))){
      e.preventDefault(); (e.shiftKey?items.at(-1):items[0]).focus();
    }
  }
  // The global slash shortcut must not focus the composer underneath the panel.
  if(e.key==='/'&&!target.matches?.('input,textarea,[contenteditable]')) e.preventDefault();
  return true;
}


// 계정 확인은 설정 본문을 막지 않는다. 화면을 다시 그려도 입력하던 별칭을 보존한다.
// AI 계정과 Google 계정을 한 목록에 두고, 추가는 '계정 추가' 하나에서 종류를 고른다.
const accountUI={items:null,google:null,at:0,loading:false,saving:false,adding:false,kind:'',step:1,label:'',auth:'login',mail:true,drive:true,confirm:'',message:'',receipt:'',seq:0,watch:0};
const accountTitles={claude:'Claude',codex:'Codex',gemini:'Gemini'};
const accountByKey=true;   // Gemini 를 API 키로도 더할 수 있나. 윈도우는 아직 로그인만 받는다(build/fit.rs)
const accountKinds=[['claude','Claude','대화·코딩'],['codex','Codex','코딩'],['gemini','Gemini',accountByKey?'로그인 또는 API 키':'대화·코딩'],['google','Google','메일 보내기·Drive']];
function accountDismiss(){
  const field=doc.querySelector('#wdS .acct-sheet input[name=api_key]');
  if(field) field.value='';
  accountUI.adding=false;
}
function accountInput(field){
  if(field.name==='label') accountUI.label=field.value;
  if(field.name!=='api_key') return;
  const key=field.value.trim(), issue=/\s/.test(key)?'키 중간에 공백이 있어요. 키만 다시 붙여 넣어 주세요.':key.length>4096?'키가 너무 길어요. 키만 붙여 넣어 주세요.':'';
  field.form.querySelector('[type=submit]').disabled=accountUI.saving||!key||!!issue;
  field.setAttribute('aria-invalid',String(!!issue));
  const hint=field.form.querySelector('#acct-key-error');
  hint.textContent=issue;hint.hidden=!issue;
}
async function accountLoad(force=false){
  const u=accountUI;
  if(u.loading||u.saving||(!force&&Date.now()-u.at<45000)) return;
  const seq=++u.seq;
  u.loading=true;
  if(force) s3Soon();
  try{
    const r=await jget('/engines/accounts?provider=all'+(force?'&fresh=1':''));
    if(seq!==u.seq) return;
    if(!Array.isArray(r?.items)) throw Error();
    u.items=r.items;u.google=r.google||null;
    if(u.failed) u.message='';
    u.failed=false;
  }catch(_){
    if(seq===u.seq){u.message='계정을 불러오지 못했어요. Mac 연결을 확인하세요.';u.failed=true}
  }finally{
    if(seq===u.seq){u.at=Date.now();u.loading=false;s3Soon()}
  }
}
function accountSheet(){
  if(accountUI.step===3) return `<div class="acct-scrim"></div><div class="acct-sheet in" data-step="3" role="dialog" aria-modal="true" aria-labelledby="acct-sheet-t">
    <h3 id="acct-sheet-t">${accountUI.wait?.old?'Google 계정 다시 연결':'Google 계정 추가'}</h3><div class="acct-wait"></div></div>`;
  const u=accountUI, busy=u.saving, k=u.kind, g=u.google||{};
  const viaKey=k==='gemini'&&u.auth==='api_key';
  const title=u.step===1?'어떤 계정을 넣을까요?':(accountKinds.find(x=>x[0]===k)||[])[1]+' 계정 추가';
  const google=k==='google', away=google&&g.local===false, noapp=google&&!away&&!g.registered&&!(g.accounts||[]).length;
  let body;
  if(u.step===1){
    body=`<div class="acct-kinds">${accountKinds.map(([id,name,sub])=>`<button type="button" class="acct-kind" data-account="kind" data-id="${id}" aria-pressed="${k===id}"><span class="acct-mk${id==='google'?' rd':''}">${id==='codex'?'X':name[0]}</span><span><b>${name}</b><small>${sub}</small></span></button>`).join('')}</div>`;
  }else{
    const auth=k==='gemini'&&accountByKey?`<div class="acct-auth" role="group" aria-label="등록 방식">
      <button type="button" data-account="auth" data-id="login" aria-pressed="${u.auth==='login'}" ${busy?'disabled':''}>로그인</button>
      <button type="button" data-account="auth" data-id="api_key" aria-pressed="${viaKey}" ${busy?'disabled':''}>API 키</button></div>`:'';
    const keyField=viaKey?`<label class="acct-field"><span>Google AI Studio API 키</span>
      <input type="password" name="api_key" autocomplete="new-password" autocapitalize="off" spellcheck="false" required aria-describedby="acct-key-error" placeholder="API 키 붙여 넣기" ${busy?'disabled':''}></label>
      <p role="alert" id="acct-key-error" ${u.message?'':'hidden'}>${esc(u.message)}</p>`:'';
    const alias=`<label class="acct-field"><span>별칭${viaKey?' (선택)':''}</span><input name="label" autocomplete="off" maxlength="20" placeholder="${google?'예: 학교, 개인':'예: 업무용'}" value="${esc(u.label)}" ${busy?'disabled':''}></label>`;
    body=auth+keyField+alias+(viaKey?`<div class="acct-key-info">
      <p class="acct-hint">연결된 Mac에 키를 보관하고, AI 자동 선택에 이 계정을 추가해요.</p>
      <p class="acct-hint">Google AI 구독과 API 요금은 별도예요. 무료 사용에는 한도가 있고 유료 프로젝트는 사용량에 따라 요금이 나가요.</p>
      <p class="acct-hint acct-links"><a href="https://aistudio.google.com/apikey" target="_blank" rel="noopener noreferrer">키 발급</a><a href="https://ai.google.dev/gemini-api/docs/pricing" target="_blank" rel="noopener noreferrer">공식 요금표</a></p></div>`:'')+
      (google?`<div class="acct-checks" role="group" aria-label="쓸 기능"><button type="button" role="checkbox" data-account="svc" data-id="mail" aria-checked="${u.mail}">Gmail 보내기</button><button type="button" role="checkbox" data-account="svc" data-id="drive" aria-checked="${u.drive}">Drive에 올리기</button></div>`:'')+
      (viaKey?'':`<p class="acct-hint">${away?'Google 계정은 plop 이 켜진 Mac 앞에서 더해요.':noapp?'plop 이 직접 보내고 올리려면 처음 한 번 Google Cloud 앱을 등록해야 해요. 일정, 메일, 파일을 보는 것은 바깥 연결만으로 돼요.':google?'이 Mac의 브라우저에서 Google 로그인 창이 열려요. 받은편지함은 읽지 않아요.':'Mac에서 로그인 창이 열려요. 마치면 목록에 저절로 나타나요.'}</p>`);
  }
  const ok=u.step===1?`<button type="button" class="s3b dk" data-account="next" ${k?'':'disabled'}>다음</button>`:
    noapp?'<button type="button" class="s3b dk" data-account="register">등록하러 가기</button>':
    `<button type="submit" class="s3b dk" ${busy||viaKey||(google&&(away||!(u.mail||u.drive)))?'disabled':''}>${viaKey?(busy?'등록 중…':'키로 등록'):k!=='google'?'추가하고 로그인':away?'Mac 에서 더할 수 있어요':'Google에서 계속'}</button>`;
  return `<div class="acct-scrim" data-account="cancel"></div><form class="acct-sheet${u.slide?' in':''}" data-step="${u.step}" role="dialog" aria-modal="true" aria-labelledby="acct-sheet-t">
    <p class="acct-step">${u.step} / 2</p><h3 id="acct-sheet-t">${esc(title)}</h3>${body}${!viaKey&&u.message?`<p role="alert">${esc(u.message)}</p>`:''}
    <div class="acct-acts">${u.step===2?`<button type="button" class="s3b q" data-account="back" ${busy?'disabled':''}>이전</button><span></span>`:''}<button type="button" class="s3b q" data-account="cancel" ${busy?'disabled':''}>취소</button>${ok}</div></form>`;
}
// Google 로그인은 브라우저에서 이어진다. 기다리는 창과 결과 판단은 direct_panel.js 한 벌을 같이 쓴다.
async function accountGoogle(old){   // old: 다시 연결할 계정
  const u=accountUI, tab=window.open('about:blank','_blank'), wait={old};
  if(tab)tab.opener=null;
  const services=old?old.services:['mail','drive'].filter(k=>u[k]), label=old?old.label:u.label.trim();
  Object.assign(u,{adding:true,kind:'google',step:3,wait,confirm:'',message:''});
  doc.activeElement?.blur();s3Draw(true);
  const box=doc.querySelector('#wdS .acct-wait');
  const ended=message=>{accountAction('cancel');u.message=message||'';s3Draw(true)};
  try{
    const {googleWait}=await import('/internal/direct/panel.js');
    if(!box?.isConnected){tab?.close();return}
    wait.cancel=googleWait(box,{tab,label,services,close:()=>ended(),
      done(message,google){u.google={...google,local:true};ended(message)}}).cancel;
  }catch(_){tab?.close();ended('연결 설정을 열 수 없어요. plop 이 켜진 Mac 에서 다시 해 주세요.')}
}
async function accountDirect(body){
  const r=await fetch('/internal/direct',{method:'POST',headers:{'Content-Type':'application/json','X-Plop-Settings':'direct'},body:JSON.stringify(body)});
  const d=await r.json().catch(()=>({}));
  if(!r.ok){const e=Error(d.error||'Google 설정은 plop 이 켜진 Mac 에서 바꿀 수 있어요.');e.plop=1;throw e}
  return d;
}
function accountFocus(sel){ setTimeout(()=>doc.querySelector('#wdS '+sel)?.focus({preventScroll:true}),0) }
async function accountAction(action,id,field){
  const u=accountUI;
  if(u.saving) return;
  if(action==='auth'&&u.auth===id){accountFocus('.acct-sheet input');return}
  u.receipt='';
  if(action==='refresh'){u.message='';accountLoad(true);return}
  if(action==='register'){accountDismiss();s3DirectOpen(doc.getElementById('wdS'));return}
  if(['add','ask','cancel','kind','next','back','svc','auth'].includes(action)){
    if(action==='add'){Object.assign(u,{adding:true,step:1,kind:'',label:'',auth:'login',mail:true,drive:true,confirm:''})}
    if(action==='cancel'){accountDismiss();u.confirm='';u.label=''}
    if(action==='ask'){u.confirm=id}
    if(action==='kind'){u.kind=id; if(matchMedia('(max-width:900px)').matches) u.step=2}   // 폰 꼴: 줄을 누르면 바로 다음 화면
    if(action==='next'&&u.kind){u.step=2}
    if(action==='back'){u.step=1;u.auth='login'}
    if(action==='auth') u.auth=id;
    if(action==='svc'){u[id]=!u[id]}
    u.message='';u.slide=['add','kind','next','back'].includes(action);
    doc.activeElement?.blur();s3Draw(true);u.slide=false;
    if(u.adding) accountFocus(u.step===2?(u.kind==='gemini'&&accountByKey&&action!=='auth'?'.acct-auth [aria-pressed=true]':'.acct-sheet input'):action==='kind'?`.acct-kind[data-id="${id}"]`:'.acct-kind');
    else if(action==='cancel') accountFocus('[data-account="add"]');
    return;
  }
  if(u.loading&&action!=='create') return;
  const google=action[0]==='g'&&action!=='create', who=(u.google?.accounts||[]).find(a=>a.uid===id);
  if(google&&!who) return;
  if(action==='gremove'&&!confirm(who.email+' 연결을 이 Mac에서 지우고 Google 에서 plop 권한을 해제할까요?')) return;
  let label;
  if(action==='grename'){label=prompt('이 계정의 별칭 (20자까지, 비우면 주소로 보여요)',who.label||'');if(label===null)return}
  const create=action==='create', viaGoogle=create&&u.kind==='google', viaKey=create&&u.kind==='gemini'&&u.auth==='api_key';
  const key=viaKey?field?.value.trim():'';
  if(viaKey&&(!key||/\s/.test(key)||key.length>4096)){
    if(field){accountInput(field);field.focus()}
    return;
  }
  if(field) field.value='';
  if(!create&&!google&&!u.items?.some(x=>x.name===id))return;
  let tab;
  if(viaGoogle||action==='glink') return accountGoogle(who);
  u.saving=true;u.failed=false;
  u.message='';doc.activeElement?.blur();s3Draw(true);
  try{
    if(google){
      await accountDirect(action==='gremove'?{action:'disconnect',uid:id}:action==='gdefault'?{action:'default',uid:id}:{action:'rename',uid:id,label});
      u.message=action==='gremove'?'연결을 해제했어요.':'저장했어요.';
    }else{
      const r=await post1('/engines/accounts'+(create?'':'/'+encodeURIComponent(id)+'/'+action),create?{label:u.label,provider:u.kind,...(viaKey?{auth:'api_key',api_key:key}:{})}:{},18000);
      if(!r?.ok||!r.name) throw Error();
      if(viaKey) u.receipt=r.say||'Gemini API 키를 저장하고 계정을 등록했어요.';
      else u.message=r.say||'저장했어요.';
      u.confirm='';u.adding=false;u.label='';
      macLoadEng();s3ELoad(true);
    }
  }catch(e){
    tab?.close();
    u.message=e?.plop?e.message:viaKey?'키를 등록하지 못했어요. Mac 연결과 키 보관소 권한을 확인한 뒤 키를 다시 붙여 넣어 주세요.':google||viaGoogle?'Google 설정을 바꾸지 못했어요. plop 이 켜진 Mac 에서 다시 해 주세요.':'로그인 상태와 ‘쓸 AI’ 설정을 확인하세요.';
  }finally{
    u.saving=false;
    if(viaKey&&u.adding){
      s3Draw(true);
      const input=doc.querySelector('#wdS input[name=api_key]');
      input?.focus();input?.scrollIntoView({block:'nearest'});
    }else{
      s3Draw(true);
      if(u.receipt) doc.querySelector('#wdS .acct-feedback')?.scrollIntoView({block:'nearest'});
      await accountLoad(true);
      if(u.receipt&&S.settingsOpen&&s3Cur()==='eng'){
        s3Draw();accountFocus('.acct-feedback');
      }
    }
  }
}
