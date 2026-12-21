var OFF={on:false,since:0,log:[],why:null,busy:null,next:0,gap:5000,boot:Date.now()};
const OFFW={
  net:['오프라인이에요','Wi-Fi나 모바일 데이터를 확인해 주세요. 연결되면 자동으로 다시 시도해요.'],
  mac:['Mac에 연결할 수 없어요','Mac이 깨어 있는지, 인터넷에 연결돼 있는지 확인해 주세요.'],
  plop:['plop이 응답하지 않아요','자동으로 다시 시도하고 있어요. 계속되면 Mac에서 plop을 확인해 주세요.'],
  login:['로그인을 확인해 주세요','연결 권한을 확인하려면 작성 중인 내용을 보관한 뒤 새로고침해 주세요.'],
  back:['실시간 연결을 기다리고 있어요','Mac에서 응답이 왔어요. 최신 상태를 받으면 연결이 복구돼요.'],
  sleep:['Mac이 잠들어 있어요','Mac을 깨우면 다시 연결해요.'],
  macoff:['Mac에 연결할 수 없어요','Mac의 전원과 인터넷 연결을 확인해 주세요.'],
  unknown:['연결을 확인하고 있어요','네트워크가 돌아오면 자동으로 다시 연결해요.']
};
const OFFL={net:'오프라인',mac:'Mac 응답 없음',sleep:'Mac 잠자기',macoff:'Mac에 연결할 수 없어요',plop:'plop 응답 없음',login:'접근 권한 확인 필요',back:'Mac 응답 확인',unknown:'응답 없음'};
const offHM=()=>{ const d=new Date(); return String(d.getHours()).padStart(2,'0')+':'+String(d.getMinutes()).padStart(2,'0'); };
function offLog(t){ const l=OFF.log[OFF.log.length-1]; if(l&&l.t===t){ l.n=(l.n||1)+1; l.at=offHM(); } else OFF.log.push({at:offHM(),t}); OFF.log=OFF.log.slice(-5); }
// Preserve the tab and all draft inputs while the Mac reconnects.
function offAsk(manual=false){
  if(OFF.busy || !OFF.on) return;
  if(manual){
    OFF.gap=5000;
    if(navigator.onLine!==false && !online)connectStream();
  }
  const ac=new AbortController(), id=setTimeout(()=>ac.abort(),6000);
  OFF.busy=ac;
  offDraw();
  function finish(why){
    clearTimeout(id);
    if(OFF.busy!==ac || !OFF.on) return;
    OFF.busy=null;
    OFF.why=why;
    offLog(OFFL[why]);
    OFF.next=Date.now()+OFF.gap;
    OFF.gap=Math.min(OFF.gap*2,30000);
    offDraw();
  }
  if(navigator.onLine===false){finish('net');return}
  fetch(API+'/health',{cache:'no-store',signal:ac.signal,redirect:'manual'}).then(r=>{
    const c=r.status;
    finish(r.ok?'back':c===530||c===1033?pwrWhy():c===523||c===522?'mac':c>=500?'plop':c===401||c===403||r.type==='opaqueredirect'?'login':'unknown');
  },()=>finish(navigator.onLine===false?'net':'unknown'));
}
/* 747: 마지막으로 받은 /health power 로 530 을 가름. sleep_min>0 이면 잠듦, 0 이면 꺼짐·인터넷, 모르면 예전 말 */
var PWR=null; try{ PWR=JSON.parse(localStorage.getItem('plopPower')||'null'); }catch(_){}
function pwrLoad(){ return fetch(API+'/health',{cache:'no-store'}).then(r=>r.ok?r.json():null).then(r=>{ if(r&&r.power&&typeof r.power==='object'){ PWR=r.power; try{ localStorage.setItem('plopPower',JSON.stringify({sleep_min:r.power.sleep_min})); }catch(_){} } return r; }).catch(()=>null); }
function pwrWhy(){ const m=PWR&&PWR.sleep_min; return m==null?'mac':+m>0?'sleep':'macoff'; }
var pwrT=v=>{ const n=typeof v==='number'?(v<1e12?v*1000:v):Date.parse(v); return isNaN(n)?null:new Date(n); };
var pwrHM=d=>String(d.getHours()).padStart(2,'0')+':'+String(d.getMinutes()).padStart(2,'0');
function pwrBack(){ const since=OFF.lostAt||0; pwrLoad().then(r=>{ const L=r&&r.power&&r.power.last_sleep; if(!L) return; const a=pwrT(L.from), b=pwrT(L.to); if(!a||!b) return; if(Date.now()-b<60000||(since&&+b>=since-60000)) setTimeout(()=>wToast('Mac 이 잠들어 있었어요('+pwrHM(a)+'~'+pwrHM(b)+')'),1600); }); }
setTimeout(()=>{ if(live) pwrLoad(); },3000); setInterval(()=>{ let o=true; try{ o=!!online }catch(_){ } if(live&&o) pwrLoad(); },20*60000);
try{ const v=sessionStorage.getItem('plopOffDraft'); if(v!=null){ sessionStorage.removeItem('plopOffDraft'); setTimeout(()=>{ const ta=document.getElementById('ta'); if(ta&&!ta.value){ ta.value=v; ta.dispatchEvent(new Event('input',{bubbles:true})); } },1200); } }catch(_){}
function offTick(){
  if(!live||frApp()) return;
  const now=Date.now();
  if(online){
    OFF.since=0;
    if(!OFF.on) return;
    OFF.on=false;
    OFF.busy?.abort();
    OFF.busy=null;
    OFF.why=null;
    doc.getElementById('offp')?.remove();
    doc.getElementById('off-info')?.close();
    offLayout(false);
    wToast('다시 연결됐어요');
    pwrBack();
    return;
  }
  if(!OFF.since) OFF.since=now;
  if(!OFF.on && (navigator.onLine===false || (now-OFF.since>=4000 && now-OFF.boot>=6000))){
    OFF.on=true;
    OFF.lostAt=OFF.since;
    OFF.log=[];
    OFF.gap=5000;
    OFF.next=0;
    offLog('연결이 끊겼어요');
    offLayout(true);
  }
  if(!OFF.on || doc.hidden) return;
  if(!OFF.busy && now>=OFF.next) offAsk();
  offDraw();
}
function offLayout(show){
  root.classList.toggle('wd-off',show);
  $('.app')?.classList.toggle('off',show);
  drSig='';
  render(false);
  sendFit();
}
function offDraw(){
  let el=doc.getElementById('offp');
  if(!OFF.on || !S.on || FR.open){
    el?.remove();
    return;
  }
  if(!el){
    el=doc.createElement('aside');
    el.id='offp';
    el.setAttribute('aria-label','연결 상태');
    el.innerHTML='<span role="status" class="of-label"></span><span class="of-hint">글과 첨부는 이 창에 남아 있어요.</span>'+
      '<div class="of-actions"><button type="button" class="of-retry" data-off="retry">다시 연결</button>'+
      '<button type="button" class="of-more" data-off="why" aria-label="연결 상태 자세히 보기" aria-haspopup="dialog">'+
      '<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round"><circle cx="12" cy="12" r="9"/><path d="M12 11.5v5M12 7.5v.25"/></svg></button></div>';
    el.addEventListener('click',offClick);
    doc.body.appendChild(el);
  }
  const d=doc.getElementById('off-info');
  const dark=doc.querySelector('.phone')?.dataset.c==='k';
  el.classList.toggle('k',dark);
  d?.classList.toggle('k',dark);
  const label=navigator.onLine===false?'오프라인':(OFF.why&&OFF.why!=='back'&&OFF.why!=='unknown'&&OFFW[OFF.why])?OFFW[OFF.why][0]:'연결 대기 중';   // 잠자기·꺼짐·plop 멈춤을 줄 자체에서 바로 구분
  const sig=JSON.stringify([label,!!OFF.busy,OFF.why,OFF.log]);
  if(el._sig!==sig){
    el._sig=sig;
    const text=el.querySelector('.of-label');
    if(text.textContent!==label)text.textContent=label;
    const retry=el.querySelector('[data-off=retry]');
    retry.disabled=!!OFF.busy;
    retry.textContent=OFF.busy?'확인 중…':'다시 연결';
  }
  if(!d || d._sig===sig) return;
  d._sig=sig;
  const [title,detail]=OFFW[OFF.why]||OFFW.unknown;
  d.querySelector('h2').textContent=title;
  d.querySelector('p').textContent=detail;
  d.querySelector('[data-off=reload]').hidden=OFF.why!=='login';
  d.querySelector('ol').innerHTML=OFF.log.map(l=>'<li><time>'+l.at+'</time><span>'+esc(l.t)+(l.n>1?' · '+l.n+'번':'')+'</span></li>').join('');
}
function offClick(e){
  const a=e.target.closest('[data-off]')?.dataset.off;
  if(a==='retry'){ offAsk(true);return }
  const current=doc.getElementById('off-info');
  if(a==='close') current?.close();
  if(a==='reload'){
    current?.close();
    if(composerRows().length) showComposers(true); else reloadWeb();
  }
  if(a!=='why'||current||!OFF.on) return;
  const d=doc.createElement('dialog');
  d.id='off-info';
  d.setAttribute('aria-labelledby','off-title');
  d.setAttribute('aria-describedby','off-detail');
  d.innerHTML='<h2 id="off-title"></h2><p id="off-detail"></p><p>작성 중인 글과 첨부는 이 창에 남아 있어요. 연결되면 직접 보내 주세요.</p>'+
    '<ol aria-label="최근 연결 기록"></ol><footer><button type="button" data-off="reload" hidden>새로고침</button><button type="button" data-off="close" autofocus>닫기</button></footer>';
  d.addEventListener('click',offClick);
  const opener=e.target.closest('[data-off=why]');
  d.onclose=()=>{
    d.remove();
    if(opener?.isConnected && !doc.querySelector('dialog[open]') &&
      (doc.activeElement===doc.body || !doc.activeElement)) opener.focus({preventScroll:true});
  };
  doc.body.appendChild(d);
  offDraw();
  opener?.focus({preventScroll:true});
  d.showModal();
}
window.addEventListener('plop-connection',()=>{
  offTick();
  sendFit();
  if(S.on) drawMedia();
});
