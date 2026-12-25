// Both the Mac web settings and the standalone local page mount these same plop settings rows.
const root='/internal/direct';
async function api(payload,path='/state'){
  const response=await fetch(root+(payload?'':path),payload?{method:'POST',headers:{'Content-Type':'application/json','X-Plop-Settings':'direct'},body:JSON.stringify(payload)}:{cache:'no-store'});
  const data=await response.json();
  if(!response.ok)throw new Error(data.error||'서버에 연결할 수 없어요.');
  return data;
}
// Call inside the click itself, or the browser blocks the popup.
export function loginTab(){const tab=window.open('about:blank','_blank');if(tab)tab.opener=null;return tab;}
// The window of the Windows app makes no blank tab. It hands the address over to the browser.
const inApp=()=>!!window.chrome?.webview;
function toLogin(tab,url){if(tab)tab.location.replace(url);else if(inApp())window.open(url,'_blank','noopener,noreferrer');}
// The waiting view of a Google sign-in. web/settings-pane.js mounts this same one in its own dialog.
// done(message, google status) after success, close(promise of the cancel request) after cancel. Stops by itself once host leaves the page.
export function googleWait(host,{tab,label,services,done,close}){
  host.innerHTML=`<p class="s3d" role="status" tabindex="-1" data-gw="say"></p>
<p class="s3d"><button type="button" class="s3k2" data-gw="help" aria-expanded="false">Google 화면에 "액세스 차단됨"이 떠요</button></p>
<div class="s3d" data-gw="blocked" hidden>Google Cloud 앱이 테스트 상태면 등록한 사람만 더할 수 있고 7일마다 연결이 끊겨요. 대상 화면에서 테스트 사용자에 그 주소를 넣거나 앱을 게시하세요. 학교·회사 계정은 관리자가 막았을 수도 있어요. <a href="https://console.cloud.google.com/auth/audience" target="_blank" rel="noopener noreferrer">대상 화면 열기</a></div>
<div class="direct-acts acct-acts"><button type="button" class="s3b q" data-gw="cancel"></button><button type="button" class="s3b dk" data-gw="go"></button></div>`;
  const el=k=>host.querySelector('[data-gw='+k+']');
  // Two dialogs with different style sheets, one of them without inline styles (CSP): set the few differences here.
  el('say').style.color='var(--s-ink)';
  el('help').style.textDecoration='underline';el('help').style.textUnderlineOffset='3px';
  host.querySelector('a').style.color='inherit';
  host.lastElementChild.style.marginTop='18px';
  let url='',id='',waiting=false,over=false,timer,until=0;
  function show(text,wait){
    waiting=wait;
    el('say').textContent=text;
    el('cancel').textContent=wait?'연결 취소':'닫기';
    el('go').textContent=wait?'다시 열기':'다시 시도';
  }
  function end(){over=true;clearTimeout(timer);window.removeEventListener('focus',check);}
  function fail(text){id='';clearTimeout(timer);show(text,false);}
  async function start(t){
    show('Google 로그인 창을 열고 있어요.',true);el('go').disabled=true;
    try{
      if(!t&&!inApp())throw new Error('이 화면에서 팝업을 허용하고 다시 시도해 주세요.');
      const r=await api({action:'connect',services,label});
      if(new URL(r.url).origin!=='https://accounts.google.com')throw new Error('인증 주소를 확인할 수 없어요.');
      if(over){t?.close();api({action:'cancel'}).catch(()=>{});return;}
      ({url,id}=r);until=Date.now()+330000;
      toLogin(t,url);
      show('브라우저에서 Google 로그인을 마쳐 주세요.',true);
      timer=setTimeout(check,3000);
    }catch(e){t?.close();if(!over)fail(e.message);}
    finally{el('go').disabled=false;}
  }
  async function check(){
    clearTimeout(timer);
    if(!host.isConnected)end();
    if(over||!id)return;
    const asked=id;
    let g;
    try{g=await api(null,'/google');}catch(_){}   // The server may be restarting. Ask again next time.
    if(over||asked!==id)return;
    const last=g&&!g.error?g.last||{}:{id,state:'waiting'};
    if(last.id!==id)return fail(last.id?'다른 창에서 연결을 새로 시작했어요.':'연결이 끊겼어요. 다시 시도해 주세요.');
    if(['done','again','partial'].includes(last.state)){end();done(last.message,g);return;}
    if(last.state!=='waiting')return fail(last.message);
    if(Date.now()>until)return fail('연결 시간이 지났어요. 다시 시도해 주세요.');
    clearTimeout(timer);timer=setTimeout(check,3000);
  }
  function cancel(){
    const live=waiting;
    end();
    close(live?api({action:'cancel'}).catch(()=>{}):Promise.resolve());
  }
  el('help').onclick=()=>{const box=el('blocked');box.hidden=!box.hidden;el('help').setAttribute('aria-expanded',String(!box.hidden));};
  el('cancel').onclick=cancel;
  el('go').onclick=()=>{
    const t=loginTab();
    if(!waiting)start(t);
    else toLogin(t,url);
  };
  window.addEventListener('focus',check);
  start(tab);
  el('say').focus({preventScroll:true});
  return {cancel};
}
export function mount(host){
  let disposed=false;
  const el=id=>host.querySelector('#direct-'+id);
  host.innerHTML=`
<div class="s3hh"><h1 class="s3h">Mac 제어와 Google</h1><span class="s3hx"><button type="button" class="s3b" id="direct-refresh">다시 확인</button></span></div>
<p class="s3e" id="direct-error" role="alert" hidden></p>
<section id="direct-chrome"></section>
<h2 class="s3t">Mac 접근 권한</h2>
<p class="s3d">Mac에서 필요한 항목만 허용하세요.</p>
<p class="s3e" id="direct-plain" hidden>이름이 같으면 실행 경로를 확인하세요.</p>
<div class="s3x">
  <div class="s3r two"><div class="s3n"><b>파일 및 폴더</b><small id="direct-folders">데스크탑 · 문서 · 다운로드</small></div><div class="s3v"><span class="s3q" id="direct-files">확인 중</span><button class="s3b" data-pane="files" aria-label="파일 및 폴더 권한 요청과 설정">설정 열기</button></div></div>
  <div class="s3r two"><div class="s3n"><b id="direct-control">손쉬운 사용</b><small>앱 클릭과 키보드 입력</small></div><div class="s3v"><span class="s3q" id="direct-ax">확인 중</span><button class="s3b" data-pane="accessibility" aria-label="손쉬운 사용 권한 요청과 설정">설정 열기</button></div></div>
  <div class="s3r two"><div class="s3n"><b>화면 기록</b><small>다른 창도 화면에 포함될 수 있습니다.</small></div><div class="s3v"><span class="s3q" id="direct-screen">확인 중</span><button class="s3b" data-pane="screen" aria-label="화면 기록 설정 열기">설정 열기</button></div></div>
  <div class="s3r two"><div class="s3n"><b>앱 자동화</b><small id="direct-auto">Finder · 메모 등 앱별 허용</small></div><button class="s3b" data-pane="automation" aria-label="자동화 설정 열기">설정 열기</button></div>
</div>
<section id="direct-guide" class="s3d" aria-live="polite" hidden>
  <b id="direct-which"></b>
  <ol><li>시스템 설정 › 개인정보 보호 및 보안<span id="direct-where"></span></li>
   <li><b class="direct-who"></b><span id="direct-guide-text"></span></li><li id="direct-next"></li></ol>
  <button type="button" class="s3b" id="direct-recheck">다시 확인</button>
  <button type="button" class="s3b q" id="direct-guide-close">닫기</button>
</section>
<details class="s3d"><summary>추가 옵션</summary><div class="s3x">
  <div class="s3r two"><div class="s3n"><b>전체 디스크 접근</b><small>메일·메시지 등 보호된 데이터도 읽을 수 있습니다. 일반 폴더 작업에는 필요 없습니다.</small></div><div class="s3v"><span class="s3q" id="direct-disk">확인 중</span><button class="s3b" data-pane="disk" aria-label="전체 디스크 접근 설정 열기">설정 열기</button></div></div>
  <div class="s3r two" id="direct-allrow"><div class="s3n"><b>여러 권한 함께 요청</b><small id="direct-allhint">필요한 항목만 허용하세요.</small></div><button class="s3b" id="direct-all">요청하기</button></div>
</div></details>
<details class="s3d"><summary>지원하는 앱과 권한 확인 방법</summary>
  <p id="direct-apps"></p><p>메모와 텍스트 편집기에서 본문을 바꾸려면 한 번 더 확인해요. 웹페이지 내부와 보안 창은 조작하지 않아요.</p>
  <p>시스템 설정에서 ‘<span class="direct-who"></span>’을 확인하세요. 위 상태는 실행 중인 서버가 읽은 값이에요. 설정과 다르면 서버를 다시 시작하고 ‘다시 확인’을 누르세요.</p>
</details>
<h2 class="s3th"><span>Google 계정</span><button type="button" class="s3b dk" id="direct-open">계정 추가</button></h2>
<div class="s3x" id="direct-gbox">
  <div id="direct-list" aria-live="polite"><div class="s3r two"><div class="s3n"><b>확인 중</b></div></div></div>
</div>
<div class="direct-scrim" id="direct-scrim" hidden></div>
<div class="direct-form" id="direct-form" role="dialog" aria-modal="true" aria-labelledby="direct-form-t" hidden>
    <h3 id="direct-form-t">Google 계정 추가</h3>
    <div id="direct-wait" hidden></div>
    <div id="direct-fields">
    <label class="direct-field"><span>별칭</span><input id="direct-label" type="text" maxlength="20" autocomplete="off" placeholder="예: 학교, 개인"></label>
    <div class="s3r two"><div class="s3n"><b>Gmail로 보내기</b><small>받은편지함은 읽지 않아요. 보내기 전에 내용을 확인해요.</small></div><button class="s3sw" role="switch" aria-label="Gmail로 보내기" aria-checked="true" id="direct-mail"></button></div>
    <div class="s3r two"><div class="s3n"><b>Drive에 파일 올리기</b><small>내 드라이브에 새 파일로 저장해요. 공유하지 않아요.</small></div><button class="s3sw" role="switch" aria-label="Drive에 파일 올리기" aria-checked="true" id="direct-drive"></button></div>
    <p class="direct-hint" id="direct-scope"></p>
    <div class="direct-acts"><button class="s3b q" id="direct-close">취소</button><button class="s3b dk" id="direct-connect" disabled>Google에서 계속</button></div>
    </div>
</div>
<p class="s3d" id="direct-note">일을 맡길 때 "학교 메일로"처럼 말하면 그 계정을 써요. 말하지 않으면 기본 계정을 써요.</p>
<details class="s3d" id="direct-saved" hidden><summary>Google Cloud 앱 등록</summary><p>이 Mac의 키체인에 하나 등록돼 있어요. 계정 여러 개가 이 등록 하나를 같이 써요. <button class="s3k" id="direct-forget">등록 지우기</button></p></details>
<p class="s3e" id="direct-paused" hidden></p>
<p class="s3e" role="status" id="direct-status" hidden></p>
<div id="direct-setup" hidden>
  <details id="direct-help" class="s3d"><summary>처음 연결할 때 필요한 파일</summary><ol><li><a href="https://console.cloud.google.com/projectcreate" target="_blank" rel="noopener noreferrer">Google Cloud</a>에서 plop 용 프로젝트를 선택하거나 만들어요.</li>
<li>사용할 <a href="https://console.cloud.google.com/apis/library/gmail.googleapis.com" target="_blank" rel="noopener noreferrer">Gmail API</a> 또는 <a href="https://console.cloud.google.com/apis/library/drive.googleapis.com" target="_blank" rel="noopener noreferrer">Google Drive API</a>를 켜세요.</li>
<li><a href="https://console.cloud.google.com/auth/audience" target="_blank" rel="noopener noreferrer">Google Auth Platform</a>에서 앱 이름과 사용자 범위를 설정하세요. 테스트 중인 외부 앱이라면 본인 계정을 테스트 사용자로 추가하세요.</li>
<li><a href="https://console.cloud.google.com/auth/clients" target="_blank" rel="noopener noreferrer">클라이언트</a>에서 OAuth 클라이언트를 만들고 <b>데스크톱 앱</b>을 선택하세요. JSON을 내려받아 아래에서 선택하세요. 파일을 채팅에 올리지 마세요.</li></ol></details>
  <div class="s3x"><div class="s3r two"><div class="s3n"><b><label for="direct-desktop">데스크톱 앱 JSON</label></b><input id="direct-desktop" type="file" accept=".json,application/json"></div><button class="s3b" id="direct-register" disabled>이 Mac에 등록</button></div></div>
</div>`;
  const names={finder:'Finder',safari:'Safari',chrome:'Chrome',calendar:'캘린더',mail:'Mail',textedit:'텍스트 편집기',notes:'메모',preview:'미리보기'};
  let busy=false,pending=false,linked=false,registered=false,asking=false,initialized=false,adding=false,wait=null,poll,requestId=0,accounts=[];
  const esc=t=>String(t).replace(/[&<>"']/g,c=>'&#'+c.charCodeAt(0)+';');
  const kinds=k=>k.map(x=>x==='mail'?'Gmail 보내기':'Drive 올리기').join(', ');
  function draw(){
    el('list').innerHTML=accounts.length?accounts.map(a=>`<div class="s3r two" data-uid="${esc(a.uid)}"><span class="direct-mk" aria-hidden="true">${esc((a.label||a.email)[0].toUpperCase())}</span><div class="s3n"><b>${esc(a.label||a.email)}${a.default&&accounts.length>1?'<span class="s3q">기본</span>':''}</b><small>${a.stale?'다시 연결 필요 · ':''}${a.label?esc(a.email)+' · ':''}${kinds(a.services)}</small></div>
      <div class="s3v">${a.stale?'<button class="s3b" data-g="relink">다시 연결</button>':''}${a.default?'':'<button class="s3b q" data-g="default">기본으로</button>'}<button class="s3b q" data-g="rename">별칭</button><button class="s3b q" data-g="disconnect">해제</button></div></div>`).join('')
      :`<div class="s3r two"><div class="s3n"><b>${initialized?'연결된 계정이 없어요':'연결 확인 필요'}</b><small>${registered||!initialized?'계정 추가를 눌러 Gmail 보내기와 Drive 올리기에 쓸 계정을 이어요.':'아래에서 Google Cloud 앱을 먼저 한 번 등록해요.'}</small></div></div>`;
    for(const b of el('list').querySelectorAll('[data-g]'))b.onclick=()=>{
      const uid=b.closest('[data-uid]').dataset.uid;
      if(b.dataset.g==='relink')connect(accounts.find(a=>a.uid===uid));else act(b.dataset.g,null,uid);
    };
  }
  function say(t){el('error').hidden=!t;el('error').textContent=t||'';}
  function tag(id,v){
    el(id).textContent=v===true?'허용됨':v===false?'허용 필요':'확인 불가';
  }
  function controls(){
    const chosen=['mail','drive'].filter(id=>el(id).getAttribute('aria-checked')==='true');
    el('scope').textContent=chosen.length?'브라우저에서 Google 로그인 창이 열려요.':'쓸 기능을 하나 이상 고르세요.';
    el('connect').disabled=busy||!initialized||(!linked&&!registered)||!chosen.length;
    el('fields').hidden=!!wait;el('wait').hidden=!wait;
    el('form').hidden=el('scrim').hidden=!(adding||wait);
    for(const id of ['desktop','mail','drive','label'])el(id).disabled=busy;
    for(const b of host.querySelectorAll('button:not(#direct-connect):not(.s3sw):not([data-gw])'))b.disabled=busy;
    el('open').disabled=busy||!initialized||(!linked&&!registered);
    el('register').disabled=busy||pending||!initialized||linked||registered||!el('desktop').files.length;
    el('forget').disabled=busy||pending||linked||!initialized;
  }
  let selectedPane='',lastMac=null,fresh=false;   // fresh: a folder macOS has never asked about
  function guide(){
    const panel=el('guide');
    panel.hidden=!selectedPane;
    if(!selectedPane)return;
    const name={files:'파일 및 폴더',accessibility:el('control').textContent,screen:'화면 기록',automation:'앱 자동화',disk:'전체 디스크 접근'}[selectedPane];
    const plus=lastMac?.control?.quick===false&&{accessibility:'을 아래 +로 더하고, 다룰 앱을 고르세요.',disk:'을 아래 +로 더하세요.'}[selectedPane];   // macOS 27.3: nothing is listed by itself, and no link leads into these two lists
    el('which').textContent=name+' 안내';
    el('where').textContent=plus?' › '+name:'';
    el('guide-text').textContent=plus||(selectedPane==='files'?' 아래에서 폴더를 켜세요.':selectedPane==='automation'?' 아래에서 앱을 선택하세요. 처음 조작할 때 승인을 요청합니다.':selectedPane==='disk'?'을 켜세요. 목록에 없으면 Finder에서 아이콘을 끌어 넣으세요.':'을 켜세요. 목록에 없으면 Mac의 plop 설정 › Mac › 접근 권한 안내에서 아이콘을 끌어 넣으세요.');
    el('next').textContent=lastMac?.[selectedPane]===true?'접근 허용됨':'‘다시 확인’을 누르세요. 재시작이 필요하면 먼저 저장하세요.';
  }
  async function refresh(){
    if(disposed)return;
    const seq=++requestId;
    clearTimeout(poll);
    try{
      const data=await api();
      if(seq!==requestId)return;
      const m=data.mac,g=data.google;
      if(m.control){el('control').textContent=m.control.name;host.querySelector('[data-pane=accessibility]').setAttribute('aria-label',m.control.name+' 권한 요청과 설정');}
      tag('files',m.files===null?false:m.files);tag('ax',m.accessibility);tag('screen',m.screen);tag('disk',m.disk);
      const dirs=m.folders||[],shut=dirs.filter(x=>x.ok!==true);
      fresh=dirs.some(x=>x.ok===null);
      el('folders').textContent=shut.length&&shut.length<dirs.length?'아직: '+shut.map(x=>x.name).join(', '):'데스크탑 · 문서 · 다운로드';
      host.querySelector('[data-pane=files]').textContent=fresh?'허용하기':'설정 열기';
      const auto=m.automation||[],need=auto.filter(x=>x.ok!==true);
      el('auto').textContent=!auto.length?'앱마다 한 번씩 허용해요.':!need.length?'모두 허용됨':'아직: '+need.map(x=>x.name+(x.ok===false?'(거절됨)':'')).join(', ');
      for(const n of host.querySelectorAll('.direct-who'))n.textContent=(m.who||{}).name||'plop 서버';
      el('plain').hidden=!m.who||m.who.plain!==false;
      el('allrow').hidden=!!(m.accessibility&&m.screen&&!auto.some(x=>x.ok==null));
      el('all').textContent=m.asking?'묻는 중':'요청하기';asking=!!m.asking;lastMac=m;guide();
      el('apps').textContent=(m.apps||[]).map(n=>names[n]).filter(Boolean).join(' · ');
      pending=!!g.pending;linked=!!g.connected;registered=!!g.registered;initialized=!g.error;
      accounts=g.accounts||[];draw();
      el('setup').hidden=linked||registered;el('saved').hidden=!registered;
      el('note').hidden=accounts.length<2;
      el('status').textContent=g.message||'';el('status').hidden=!g.message;
      el('paused').hidden=!data.paused.length;
      el('paused').textContent=data.paused.map(x=>x==='mail'?'Gmail':'Drive').join(', ')+' 연결을 plop 에서 일시정지했어요.';
      say(m.error||g.error);
    }catch(e){say(e.message);}
    finally{controls();if(!disposed&&asking&&seq===requestId)poll=setTimeout(refresh,2200);}
  }
  function connect(old){   // old: an account that must be linked again
    if(busy||wait)return;
    const tab=loginTab(),ended=()=>{wait=null;adding=false;el('label').value='';controls();el('open').focus();};
    el('form-t').textContent=old?'Google 계정 다시 연결':'Google 계정 추가';
    wait=googleWait(el('wait'),{tab,label:old?old.label:el('label').value.trim(),
      services:old?old.services:['mail','drive'].filter(k=>el(k).getAttribute('aria-checked')==='true'),
      done(){ended();refresh();},close(sent){ended();sent.then(refresh);}});
    controls();
  }
  async function act(action,pane,uid){
    if(busy)return;
    if(action==='forget'&&!confirm('이 Mac에서 데스크톱 앱 등록을 지울까요? Google Cloud에 만든 클라이언트는 유지돼요.'))return;
    const who=accounts.find(a=>a.uid===uid);
    if(action==='disconnect'&&!confirm((who?who.email+' ':'')+'연결을 이 Mac에서 지우고 Google에서 plop 권한을 해제할까요?'))return;
    let label;
    if(action==='rename'){label=prompt('이 계정의 별칭 (20자까지, 비우면 주소로 보여요)',who?.label||'');if(label===null)return;}
    busy=true;controls();say('');++requestId;clearTimeout(poll);
    try{
      const args={action,pane};
      if(uid)args.uid=uid;
      if(action==='rename')args.label=label;
      if(action==='register'){
          const file=el('desktop').files[0];
          if(!file||file.size>15000)throw new Error('데스크톱 앱 JSON을 다시 선택하세요.');
          try{args.desktop=JSON.parse(await file.text());}catch(_){throw new Error('JSON 파일을 읽을 수 없어요.');}
      }
      await api(args);
      if(action==='register')el('desktop').value='';
      await refresh();
    }catch(e){say(e.message);}
    finally{busy=false;controls();}
  }
  el('desktop').onchange=controls;
  for(const key of ['mail','drive'])el(key).onclick=()=>{
    const b=el(key);
    b.setAttribute('aria-checked',String(b.getAttribute('aria-checked')!=='true'));
    controls();
  };
  for(const b of host.querySelectorAll('[data-pane]'))b.onclick=()=>{
    const pane=b.dataset.pane;
    selectedPane=pane==='files'&&fresh?'':pane;guide();   // The first time, macOS itself asks. There is nothing to look for in System Settings.
    if(selectedPane)el('guide').scrollIntoView({block:'nearest'});
    act('settings',pane);
  };
  el('recheck').onclick=refresh;
  el('guide-close').onclick=()=>{selectedPane='';guide()};
  el('refresh').onclick=refresh;el('all').onclick=()=>act('mac_all');el('connect').onclick=()=>connect();
  el('register').onclick=()=>act('register');el('forget').onclick=()=>act('forget');
  el('open').onclick=()=>{adding=true;el('form-t').textContent='Google 계정 추가';controls();el('label').focus();};
  const shut=()=>{if(wait)return wait.cancel();adding=false;el('label').value='';controls();el('open').focus();};
  el('close').onclick=shut;el('scrim').onclick=()=>{if(!wait)shut();};
  el('form').onkeydown=e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();shut();}};
  el('label').onkeydown=e=>{if(e.key==='Enter'&&!el('connect').disabled)connect();};
  // Only the servers that can talk to the plop extension serve this file.
  let leaveChrome=()=>{};
  import(root+'/chrome.js').then(m=>{if(!disposed)leaveChrome=m.mount(el('chrome'));}).catch(()=>{});
  const focus=()=>{if(!busy)refresh();};
  window.addEventListener('focus',focus);
  refresh();
  return ()=>{disposed=true;leaveChrome();++requestId;clearTimeout(poll);window.removeEventListener('focus',focus);};
}
