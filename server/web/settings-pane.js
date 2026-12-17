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
        <svg viewBox="0 0 24 24" aria-hidden="true">${SG3I[key].split('|').map(d=>`<path d="${d}"/>`).join('')}</svg>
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
function settingsChoose(key){
  if(!SG3.some(g=>g[0]===key)) return;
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
  S.settingsOpen=false;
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
  if(e.key==='Escape'||((e.metaKey||e.ctrlKey)&&e.key==='[')){
    e.preventDefault();e.stopImmediatePropagation();
    const back=doc.querySelector('#wdS .s3bk,#wdS .pw-back');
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
const accountUI={provider:'claude',items:null,at:0,loading:false,saving:false,adding:false,label:'',confirm:'',message:'',seq:0};
const accountTitles={claude:'Claude',codex:'Codex',gemini:'Gemini'};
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
    u.items=r.items;
    if(u.failed) u.message='';
    u.failed=false;
  }catch(_){
    if(seq===u.seq){u.message='계정을 불러오지 못했어요. Mac 연결을 확인하세요.';u.failed=true}
  }finally{
    if(seq===u.seq){u.at=Date.now();u.loading=false;s3Soon()}
  }
}
function accountPanel(){
  accountLoad();
  const u=accountUI, busy=u.loading||u.saving, p=u.provider;
  const button=(action,label,id='',style='')=>`<button type="button" class="s3b ${style}" data-account="${action}" data-id="${esc(id)}" ${busy?'disabled':''}>${label}</button>`;
  const tabs=Object.entries(accountTitles).map(([k,n])=>`<button type="button" data-account="provider" data-id="${k}" aria-pressed="${p===k}" ${u.saving?'disabled':''}>${n}</button>`).join('');
  const rows=(u.items||[]).filter(x=>x.provider===p).map(x=>{
    const ready=x.state==='ready', name=esc(x.label);
    const status=ready?(x.preferred?'사용 중':x.enabled?'연결됨 · 사용 가능':'연결됨'):x.state==='login'?'로그인 필요':'연결 확인 필요';
    const remove=u.confirm===x.name, info=remove?'목록에서만 빼요. Mac의 로그인 자료는 남아요.':status;
    const actions=remove?button('cancel','취소')+button('remove','목록에서 빼기',x.name,'dk'):
      (ready?(x.preferred?'':button('select','전환',x.name)):button('login','로그인',x.name))+
      (!x.main?button('ask','빼기',x.name):'');
    return s3r(`<i class="s3dot" style="background:var(--ai-${p})"></i>${name}`,actions,info,'account-row');
  });
  const add=u.adding?`<form class="account-add">
     <input name="label" autocomplete="off" aria-label="계정 별칭" maxlength="20" placeholder="계정 별칭 (예: 업무용)" value="${esc(u.label)}" ${busy?'disabled':''}>
     ${button('cancel','취소')}<button class="s3b dk" type="submit" ${busy?'disabled':''}>추가하고 로그인</button>
     </form>`:button('add','＋ 계정 추가');
  return `<section class="account-panel" aria-label="AI 계정">
    <div class="account-title"><b>AI 계정</b>${button('refresh',u.loading?'확인 중…':'새로고침')}</div>
    <div class="s3g" role="group" aria-label="서비스">${tabs}</div>
    ${s3box('',rows)}
    <div class="account-tools">${add}</div>
    <p role="status">${esc(u.saving?'변경 중이에요…':u.message||'Mac에서 로그인하세요. 전환은 이 AI의 모든 역할에 적용돼요.')}</p>
  </section>`;
}
async function accountAction(action,id){
  const u=accountUI;
  if(u.saving) return;
  if(action==='refresh'){u.message='';accountLoad(true);return}
  if(action==='provider' && u.provider===id) return;
  if(['add','ask','cancel','provider'].includes(action)){
    if(action==='provider'){u.provider=id;u.label=''}
    u.adding=action==='add'; u.confirm=action==='ask'?id:''; u.message='';
    if(action==='cancel') u.label='';
    s3Draw();
    if(u.adding) doc.querySelector('#wdS .account-add input')?.focus();
    else doc.querySelector('#wdS [data-account="provider"][aria-pressed="true"]')?.focus({preventScroll:true});
    return;
  }
  if(u.loading||!['create','select','login','remove'].includes(action)) return;
  const create=action==='create';
  if(!create&&!u.items?.some(x=>x.provider===u.provider&&x.name===id))return;
  u.saving=true;u.failed=false;
  u.message='';doc.activeElement?.blur();s3Draw();
  try{
    const r=await post1('/engines/accounts'+(create?'':'/'+encodeURIComponent(id)+'/'+action),create?{label:u.label,provider:u.provider}:{},18000);
    if(!r?.ok||!r.name) throw Error();
    u.message=r.say||'저장했어요.'; u.confirm='';u.adding=false;u.label='';
    macLoadEng();s3ELoad(true);
  }catch(e){
    u.message=e?.plop?e.message:'로그인 상태와 ‘쓸 AI’ 설정을 확인하세요.';
  }finally{
    u.saving=false;accountLoad(true);s3Soon();
  }
}
