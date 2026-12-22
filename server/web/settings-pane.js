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
    if(accountUI.adding){(accountUI.step===3&&accountUI.wait.cancel||(()=>accountAction('cancel')))();return true}
    const gs=doc.querySelector('#wdS .direct-form:not([hidden]) #direct-close:not([hidden])');if(gs){gs.click();return true}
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
// AI 계정과 Google 계정을 한 목록에 두고, 추가는 '계정 추가' 하나에서 종류를 고른다.
const accountUI={items:null,google:null,at:0,loading:false,saving:false,adding:false,kind:'',step:1,label:'',mail:true,drive:true,confirm:'',message:'',seq:0,watch:0};
const accountTitles={claude:'Claude',codex:'Codex',gemini:'Gemini'};
const accountKinds=[['claude','Claude','대화·코딩'],['codex','Codex','코딩'],['gemini','Gemini','검색·검토'],['google','Google','메일 보내기·Drive']];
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
  const title=u.step===1?'어떤 계정을 넣을까요?':(accountKinds.find(x=>x[0]===k)||[])[1]+' 계정 추가';
  let body;
  if(u.step===1){
    body=`<div class="acct-kinds">${accountKinds.map(([id,name,sub])=>`<button type="button" class="acct-kind" data-account="kind" data-id="${id}" aria-pressed="${k===id}"><span class="acct-mk${id==='google'?' rd':''}">${id==='codex'?'X':name[0]}</span><span><b>${name}</b><small>${sub}</small></span></button>`).join('')}</div>`;
  }else{
    const google=k==='google', away=google&&g.local===false, noapp=google&&!g.registered&&!(g.accounts||[]).length;
    body=`<label class="acct-field"><span>별칭</span><input name="label" autocomplete="off" maxlength="20" placeholder="${google?'예: 학교, 개인':'예: 업무용'}" value="${esc(u.label)}" ${busy?'disabled':''}></label>`+
      (google?`<div class="acct-checks" role="group" aria-label="쓸 기능"><button type="button" role="checkbox" data-account="svc" data-id="mail" aria-checked="${u.mail}">Gmail 보내기</button><button type="button" role="checkbox" data-account="svc" data-id="drive" aria-checked="${u.drive}">Drive에 올리기</button></div>`:'')+
      `<p class="acct-hint">${away?'Google 계정은 plop 이 켜진 Mac 앞에서 더해요.':noapp?'먼저 Mac 앞에서 설정 › Mac 제어와 Google 에 Google Cloud 앱을 한 번 등록해 주세요.':google?'이 Mac의 브라우저에서 Google 로그인 창이 열려요. 받은편지함은 읽지 않아요.':'Mac에서 로그인 창이 열려요. 마치면 목록에 저절로 나타나요.'}</p>`;
  }
  const ok=u.step===1?`<button type="button" class="s3b dk" data-account="next" ${k?'':'disabled'}>다음</button>`:
    `<button type="submit" class="s3b dk" ${busy||(k==='google'&&(g.local===false||!(u.mail||u.drive)||(!g.registered&&!(g.accounts||[]).length)))?'disabled':''}>${k!=='google'?'추가하고 로그인':g.local===false?'Mac 에서 더할 수 있어요':'Google에서 계속'}</button>`;
  return `<div class="acct-scrim" data-account="cancel"></div><form class="acct-sheet${u.slide?' in':''}" data-step="${u.step}" role="dialog" aria-modal="true" aria-labelledby="acct-sheet-t">
    <p class="acct-step">${u.step} / 2</p><h3 id="acct-sheet-t">${esc(title)}</h3>${body}
    <div class="acct-acts">${u.step===2?`<button type="button" class="s3b q" data-account="back">이전</button><span></span>`:''}<button type="button" class="s3b q" data-account="cancel">취소</button>${ok}</div></form>`;
}
function accountPanel(){
  accountLoad();
  const u=accountUI, busy=u.loading||u.saving, g=u.google||{};
  const button=(action,label,id='',style='')=>`<button type="button" class="s3b ${style}" data-account="${action}" data-id="${esc(id)}" ${busy?'disabled':''}>${label}</button>`;
  const order=Object.keys(accountTitles);
  const ai=(u.items||[]).slice().sort((a,b)=>order.indexOf(a.provider)-order.indexOf(b.provider)).map(x=>{
    const ready=x.state==='ready', title=accountTitles[x.provider]||x.provider;
    const status=ready?(x.preferred?'사용 중':x.enabled?'연결됨 · 사용 가능':'연결됨'):x.state==='login'?'로그인 필요':'연결 확인 필요';
    const remove=u.confirm===x.name, info=remove?'목록에서만 빼요. Mac의 로그인 자료는 남아요.':status;
    const actions=remove?button('cancel','취소')+button('remove','목록에서 빼기',x.name,'dk'):
      (ready?(x.preferred?'<span class="s3q">사용 중</span>':button('select','전환',x.name)):button('login','로그인',x.name))+
      (!x.main?button('ask','빼기',x.name,'q'):'');
    return s3r(`<i class="s3dot" style="background:var(--ai-${x.provider},var(--s-mute))"></i>${esc(title)}${x.label&&x.label!==title?'<span class="acct-sep">·</span>'+esc(x.label):''}`,actions,ready&&x.preferred?'':info,'account-row');
  });
  const ga=g.accounts||[];
  const svc=a=>a.services.map(k=>k==='mail'?'메일':'Drive').join(' · ');
  const gr=ga.map((a,i)=>{const nm=a.label||a.email||'Google 계정 '+(i+1);return s3r(`<span class="acct-mk rd">${esc(nm[0].toUpperCase())}</span>${esc(nm)}${a.default&&ga.length>1?'<span class="acct-tag">기본</span>':''}`,
    a.uid?(a.stale?button('glink','다시 연결',a.uid):'')+(a.default?'':button('gdefault','기본으로',a.uid,'q'))+button('grename','별칭',a.uid,'q')+button('gremove','해제',a.uid,'q'):'',
    (a.stale?'다시 연결 필요 · ':'')+(a.label&&a.email?a.email+' · ':'')+svc(a),'account-row')});
  if(!ga.length) gr.push(s3r('연결된 Google 계정이 없어요','',g.error?'Google 연결 상태를 확인하지 못했어요.':'계정 추가에서 Google 을 골라 이어요.','off'));
  return `<section class="account-panel" aria-label="계정">
    <div class="account-title"><b>계정</b><span class="account-tools">${button('refresh',u.loading?'확인 중…':'새로고침','','q')}${button('add','계정 추가','','dk')}</span></div>
    ${s3box('AI',ai)}${s3box('Google',gr)}
    <p role="status">${esc(u.saving?'변경 중이에요…':u.message||(ga.length&&g.local===false?'Google 계정은 plop 이 켜진 Mac 에서 더하고 바꿔요.':ga.length>1?'일을 맡길 때 "학교 메일로"처럼 말하면 그 Google 계정을 써요.':'AI 계정은 한도를 다 쓰면 다음 계정으로 넘겨요.'))}</p>
    ${u.adding?accountSheet():''}
  </section>`;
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
async function accountAction(action,id){
  const u=accountUI;
  if(u.saving) return;
  if(action==='refresh'){u.message='';accountLoad(true);return}
  if(['add','ask','cancel','kind','next','back','svc'].includes(action)){
    if(action==='add'){Object.assign(u,{adding:true,step:1,kind:'',label:'',mail:true,drive:true,confirm:''})}
    if(action==='cancel'){u.adding=false;u.confirm='';u.label=''}
    if(action==='ask'){u.confirm=id}
    if(action==='kind'){u.kind=id; if(matchMedia('(max-width:900px)').matches) u.step=2}   // 폰 꼴: 줄을 누르면 바로 다음 화면
    if(action==='next'&&u.kind){u.step=2}
    if(action==='back'){u.step=1}
    if(action==='svc'){u[id]=!u[id]}
    u.message='';u.slide=['add','kind','next','back'].includes(action);s3Draw();u.slide=false;
    if(u.adding) accountFocus(u.step===2?'.acct-sheet input':action==='kind'?`.acct-kind[data-id="${id}"]`:'.acct-kind');
    else if(action==='cancel') accountFocus('[data-account="add"]');
    return;
  }
  if(u.loading&&action!=='create') return;
  const google=action[0]==='g'&&action!=='create', who=(u.google?.accounts||[]).find(a=>a.uid===id);
  if(google&&!who) return;
  if(action==='gremove'&&!confirm(who.email+' 연결을 이 Mac에서 지우고 Google 에서 plop 권한을 해제할까요?')) return;
  let label;
  if(action==='grename'){label=prompt('이 계정의 별칭 (20자까지, 비우면 주소로 보여요)',who.label||'');if(label===null)return}
  const create=action==='create', viaGoogle=create&&u.kind==='google';
  if(!create&&!google&&!u.items?.some(x=>x.name===id))return;
  let tab;
  if(viaGoogle||action==='glink') return accountGoogle(who);
  u.saving=true;u.failed=false;
  u.message='';doc.activeElement?.blur();s3Draw();
  try{
    if(google){
      await accountDirect(action==='gremove'?{action:'disconnect',uid:id}:action==='gdefault'?{action:'default',uid:id}:{action:'rename',uid:id,label});
      u.message=action==='gremove'?'연결을 해제했어요.':'저장했어요.';
    }else{
      const r=await post1('/engines/accounts'+(create?'':'/'+encodeURIComponent(id)+'/'+action),create?{label:u.label,provider:u.kind}:{},18000);
      if(!r?.ok||!r.name) throw Error();
      u.message=r.say||'저장했어요.'; u.confirm='';u.adding=false;u.label='';
      macLoadEng();s3ELoad(true);
    }
  }catch(e){
    tab?.close();
    u.message=e?.plop?e.message:google||viaGoogle?'Google 설정을 바꾸지 못했어요. plop 이 켜진 Mac 에서 다시 해 주세요.':'로그인 상태와 ‘쓸 AI’ 설정을 확인하세요.';
  }finally{
    u.saving=false;accountLoad(true);s3Soon();
  }
}
