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
const ntHookDraw=()=>{ ntRe(); if(s3Cur()==='perm') pmFill(); };   // 터미널에서 묻는 것은 권한 장에 있다
function ntHookRows(n){
  const rows=[];
  for(const key of ['claude','codex','agy']){
    const h=n.ai_hook?.[key];
    if(typeof h?.on!=='boolean') continue;
    const name=esc(h.name||key), busy=ntConnecting.has(key);
    const hint=key==='agy'?'현재 위치와 폴더 목록 조회만 자동으로 허용해요':key==='codex'&&h.on?'Codex 의 /hooks 에서 한 번 확인해 주세요':'';
    const control=`<button type="button" class="s3sw" role="switch" data-s3="nthook" data-v="${key}" aria-disabled="${busy||!live}" aria-checked="${h.on}" aria-label="${name} 권한 요청"></button>`;
    rows.push(s3r(name,control,busy?'설정 확인 중…':hint));
  }
  return rows;
}
async function ntConnect(key){
  const h=noticePrefs.current?.ai_hook?.[key];
  if(!live || !['claude','codex','agy'].includes(key) || typeof h?.on!=='boolean' || ntConnecting.has(key)) return;
  ntConnecting.add(key);
  const on=!h.on;
  ntHookDraw();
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
    ntHookDraw();
  }
}
