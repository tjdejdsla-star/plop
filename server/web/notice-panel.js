// Render only settings advertised by this server. A pending field does not lock the rest of the page.
function ntBoxHTML(){
  const P=noticePrefs, n=P.current;
  if(!n) return '<p class="s3e" role="status">알림 설정을 확인하고 있어요.</p>';
  const choices=[['away','Mac 안 쓸 때만'],['always','항상'],['off','끔']];
  const times=[['','끔'],['22:00-07:00','22~7시'],['23:00-07:00','23~7시'],['00:00-08:00','0~8시']];
  const rows=[];
  function row(key,label,values,sub){
    const field=key==='quiet'?'span':key;
    if(n[field]==null) return;
    const busy=P.pending.has(field);
    const error=P.failed.has(field);
    const status=error?'저장을 확인하지 못했어요. 다시 선택해 주세요.':sub;
    const attrs='data-s3="notify" data-k="'+key+'" aria-disabled="'+busy+'"';
    const control=values?
      '<div class="s3g" role="group" aria-label="'+label+'" aria-busy="'+busy+'">'+
        values.map(([v,l])=>'<button type="button" '+attrs+' data-v="'+esc(v)+'" aria-pressed="'+(n[field]===v)+'">'+esc(l)+'</button>').join('')+'</div>':
      '<button class="s3sw" type="button" role="switch" '+attrs+' aria-label="'+label+'" aria-checked="'+!!n[field]+'"></button>';
    rows.push(s3r(label,control,status,values?'nt-choice':''));
  }
  row('done','끝난 일과 보고',choices);
  row('news','새 소식',choices,'아침 소식·안내처럼 일이 끝난 게 아닌 말');
  row('problem','멈춘 일과 문제',choices);
  if(n.span && !times.some(([v])=>v===n.span)) times.push([n.span,n.span]);
  row('quiet','조용한 시간',times);
  row('sound','알림 소리',[['all','모두'],['ask','내 차례만'],['off','끔']]);
  row('hide','잠금 화면에서 내용 가리기');
  row('outside','외부 AI 작업 알림',null,'터미널과 다른 앱에서 시작한 작업');

  const hint=P.pending.size?'저장 중…':P.failed.size?'저장하지 못한 항목을 확인해 주세요.':'조용한 시간에도 내 차례와 예약한 알림은 받아요.';
  const ready=live && n.push?.can_test;
  const test='<button type="button" class="s3b" data-s3="testPush" aria-disabled="'+(!ready||P.testing)+'">'+(P.testing?'발송 중…':'보내기')+'</button>';
  const result=P.receipt || (ready?'연결된 모든 수신 기기로 보내요.':'Mac에서 푸시 설정과 기기 연결을 확인해 주세요.');
  return s3box('모든 기기',rows)+'<p class="s3nt" role="status">'+hint+'</p>'+
    s3box('CLI 권한 요청',ntHookRows(n))+
    '<div class="s3x nt-test" aria-live="polite">'+s3r('시험 알림',test,result)+'</div>';
}

function ntAction(k){
  if(k.getAttribute('aria-disabled')==='true') return;
  if(k.dataset.s3==='testPush'){ noticePrefs.test(); return; }
  const key=k.dataset.k;
  const value=k.hasAttribute('data-v')?k.dataset.v:!noticePrefs.current[key];
  noticePrefs.save(key,value);
}

// The panel is rebuilt when a value changes. Return keyboard focus only if
// it is still inside this panel, never after navigation to another section.
function replaceSettings(w,html){
  const active=document.activeElement;
  const saved=w.contains(active) && active.matches('[data-s3],[data-px]') ? active.dataset : null;
  w._h=html;
  w.innerHTML=html;
  if(!saved) return;
  const next=[...w.querySelectorAll('[data-s3],[data-px]')].find(b=>
    ['s3','px','k','v'].every(key=>b.dataset[key]===saved[key]));
  next?.focus({preventScroll:true});
}

const ntConnecting=new Set();
function ntHookRows(n){
  const rows=[];
  for(const key of ['claude','codex','agy']){
    const h=n.ai_hook?.[key];
    if(typeof h?.on!=='boolean') continue;
    const name=esc(h.name||key), busy=ntConnecting.has(key);
    const hint=key==='agy'?'공유 설정에서 현재 위치와 폴더 목록 조회만 자동 처리해요.':
      key==='codex'?'연결 후 Codex의 /hooks에서 확인해 주세요. 다음에 켤 때부터 권한 설정을 따라요.':
      '다음에 켤 때부터 권한 설정을 따르고, 확인이 필요한 일은 내 차례에 표시해요.';
    const control=`<button type="button" class="s3sw" role="switch" data-s3="nthook" data-v="${key}" aria-disabled="${busy||!live}" aria-checked="${h.on}" aria-label="${name} 권한 요청"></button>`;
    rows.push(s3r(name,control,busy?'설정 확인 중…':hint,'s3sub'));
  }
  return rows;
}
async function ntConnect(key){
  const h=noticePrefs.current?.ai_hook?.[key];
  if(!live || !['claude','codex','agy'].includes(key) || typeof h?.on!=='boolean' || ntConnecting.has(key)) return;
  ntConnecting.add(key);
  const on=!h.on;
  ntRe();
  try{
    const r=await post1('/notify/ai_hook',{app:key,on});
    if(r?.ai_hook?.[key]?.on!==on) throw Error();
    const current=noticePrefs.current;
    noticePrefs.receive({...current,ai_hook:{...current.ai_hook,[key]:r.ai_hook[key]}});
    wToast((h.name||key)+(on?' 연결 설정을 저장했어요':' 연결을 해제했어요'));
  }catch{
    wToast('연결 설정을 확인하지 못했어요. 잠시 후 다시 시도해 주세요.');
  }finally{
    ntConnecting.delete(key);
    ntRe();
  }
}
