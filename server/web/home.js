function railW(w){ return Math.round(clamp(284,w*.28,354)); }
function homeHTML(m){
  const items=work(), mine=items.filter(({t})=>t.s==='mine'), run=items.filter(({t})=>t.s==='run');
  const asks=looseAsks(mine.map(x=>x.t)), messages=inboxMessages().cards.length;
  const total=mine.length+asks.length+messages;
  const messageLink=messages?'<button class="wr home-messages" data-act="page" data-v="inbox"><span>확인할 메시지 '+messages+'개</span>'+ic('chev')+'</button>':'';
  const idle=!total&&!run.length?'<p class="home-idle">현재 진행 중인 일이 없어요.</p>':'';
  const same=run.length>1&&new Set(run.map(x=>subOf(x.p,x.t))).size===1;
  const current=topId();
  const active=run.map(x=>workRow(x.p,x.t,x.t.id===current,same)).join('');
  const label=total?sl('내 차례').replace('</p>',askAllB(asks)+'</p>'):'';
  const runLabel=run.length?sl('하는 중'):'';
  if(m.under){
    const links=mine.map(x=>workRow(x.p,x.t,x.t.id===current,true)).join('')+
      asks.map(a=>'<button class="wr" data-act="ask1" data-id="'+esc(a.id)+'"><span class="mk"><i class="m-full"></i></span><span class="tx"><b>'+esc(a.title||'확인')+'</b><small><span>'+esc(a.from&&a.title?.includes("'"+a.from+"'")?a.kind||'확인':a.from||a.agent||'확인')+'</span></small></span></button>').join('');
    return '<div class="pg home hS"><div class="bd">'+LH('맡긴 일','',srchB())+'<div class="lpad">'+label+links+messageLink+runLabel+active+idle+'</div></div></div>';
  }
  const running=run.length?`<button class="home-quick home-running" data-act="running">진행 중 ${run.length}</button>`:'';
  /* 824: 새 결과 수는 종 한 곳에서만 센다. 좁은 창 머리는 아이폰처럼 상태 점과 대화 기록만. */
  const off=typeof OFF!=='undefined'&&OFF&&OFF.on, nar=narOn();
  const dot=nar?'<i class="home-dot'+(off?' off':run.length?' on':'')+'" role="img" aria-label="'+(off?'Mac 에 닿지 않아요':isPaused()?'잠깐 멈춤':run.length?run.length+'개 하는 중':'기다림')+'"></i>':'';
  const talk='<button class="ib'+(doc.getElementById('tkChip')?.classList.contains('new')?' dotn':'')+'" data-act="talk" aria-label="대화 기록" title="대화 기록">'+ic('talk')+'</button>';
  const visible=allT().filter(({t})=>!t.raw?.archived);
  const pending=visible.filter(({t})=>t.raw?.pending_app||t.raw?.phase==='apply');
  const pendingLink=pending.length?`<button class="home-messages" data-act="pendingApps"><span>반영 대기 ${pending.length}건</span>${ic('chev')}</button>`:'';
  const recent=visible.filter(({t})=>!t.raw?.pending_app&&t.raw?.phase!=='apply'&&['new','end'].includes(t.s))
    .sort((a,b)=>(b.t.raw?.updated||0)-(a.t.raw?.updated||0)).slice(0,20);
  const stamps=conversationStamps(recent.map(x=>x.t.raw));
  const recentHTML=recent.map(({p,t})=>'<button class="wr" data-act="thread" data-id="'+esc(t.id)+'"><span class="mk">'+markOf(t)+'</span><span class="tx"><b>'+esc(t.t)+'</b><small>'+esc([PN(p.n),stamps.get(t.id)].filter(Boolean).join(' · '))+'</small></span><time>'+esc(wbStamp(t.raw?.updated))+'</time></button>').join('');
  const history=active&&recentHTML?`<details class="home-history" ${S.historyOpen?'open':''}><summary>최근 대화</summary>${recentHTML}</details>`:recentHTML;
  const turn=total?'<button class="home-turn" data-act="page" data-v="inbox" aria-label="내 차례 '+total+'개"><span>내 차례</span><b>'+total+'</b>'+ic('chev')+'</button>':'';
  if(typeof window!=='undefined'){
    const prevTurn=window.__homeTurn||0;
    window.__homeTurn=total;
    if(prevTurn!==total) setTimeout(()=>{ try{ if(typeof layout==='function') layout(); }catch(_){} },0);
  }
  return '<div class="pg home hA" style="--rw:'+railW(m.w)+'px"><div class="stage thru">'+dot+'<div class="stg-tools">'+(nar?'':running+srchB())+talk+'</div>'+turn+'</div>'+
    '<aside class="rail" aria-label="최근 대화"><div class="rh"><b>'+(active?'진행 중 '+run.length:'최근 대화')+'</b></div>'+
    '<div class="rs">'+active+pendingLink+(history||(active?'':visible.length?'<p class="home-idle">끝난 대화가 여기에 표시돼요.</p>':`<section class="home-start">
       <b>첫 대화를 시작해 보세요</b>
       <p>예시를 누르면 입력창에 담겨요. 내용을 바꾼 뒤 보내세요.</p>
       <button data-act="tryPrompt">회의 준비하는 순서 알려 줘${ic('chev')}</button>
       <button data-act="aiSetup">AI 계정 연결하기${ic('chev')}</button>
     </section>`))+'</div></aside></div>';
}
function askCard(a){ const say=a.say||a.title||'확인해 주세요'; return `<div class="mc"><div class="mch"><span>${esc(a.from&&a.title?.includes("'"+a.from+"'")?a.kind||'확인':a.from||a.agent||'확인')}</span></div><b class="mct">${esc(a.title||'확인')}</b>${a.say&&a.say!==a.title?`<p>${esc(say)}</p>`:''}<div class="acts">${a.mac?'<p class="quiet sm">Mac 앞에서 직접 해 주세요</p>':askBtns(a).replace(/class="btn (\w)"/g,'class="btn $1 sm"')}</div>${denyFor===String(a.id)?denyBox(a):''}${fixFor===String(a.id)?fixBox(a):''}</div>`; }
const topId=()=>{ const t=S.stack[S.stack.length-1]; return t?t.id:null; };
