/* 스레드의 한 줄. 대화의 순서와 읽던 자리는 건드리지 않는다. */
function threadLine({pause,move,resize,log}){
  let id,root,news,items=[],turns=[],panel='',choice='',target,order=new Map(),clock=0;
  const label=(s,n)=>window.plopT?window.plopT(s,n):s.replace('{1}',n);
  // 영어에서 'Task 3'은 세 번째 일의 이름이므로 개수 표현을 쓴다.
  const workLabel=n=>label(document.documentElement.lang==='en'?'일 {1}개':'일 {1}',n);
  const arrow='<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m4 10 4-4 4 4"/></svg>';
  const pile='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" aria-hidden="true"><rect x="4" y="9" width="12" height="11" rx="2.5"/><path d="M8 5.5h9.5A2.5 2.5 0 0 1 20 8v8"/></svg>';
  const dot=s=>`<i class="line-mark line-${s}" aria-hidden="true"></i>`;
  const button=(act,body,cls='',attrs='')=>`<button type="button" class="${cls}" data-line="${esc(act)}" ${attrs}>${body}</button>`;
  const words=s=>`<span class="line-words">${esc(s||'')}</span>`;
  const title=r=>r.t||r.head||'결과';
  const key=r=>resultCard.keyOf(r);
  const jobs=()=>items.filter(it=>it.kind==='step'&&it.s!=='d'&&it.job);
  const pending=()=>turns.filter(turnCard.waits);
  // 한 번에 한 장만 올리고 답하면 읽던 목록과 그 안의 위치를 되돌린다.
  // 직접 다른 곳을 연 경우에는 사용자의 선택이 앞선다.
  let prior=null,interrupted='';
  function urgent(){
    const next=pending().filter(x=>x.card.until>0).sort((a,b)=>a.card.until-b.card.until)[0]?.card.ref||'';
    if(next===interrupted)return;
    interrupted=next;
    if(next){
      const active=root.querySelector('.thread-line')?.getRootNode()?.activeElement;
      if(active?.matches('input,textarea,[contenteditable]')&&active.closest('.tc')){interrupted='';return}
      if(!prior)prior={panel,choice,top:root.querySelector('.thread-line .line-body')?.scrollTop||0};
      panel='';choice=next;
    }else if(prior){
      const {top}=prior;
      panel=prior.panel;choice=prior.choice;prior=null;
      draw();
      const body=root.querySelector('.thread-line .line-body');
      if(body)body.scrollTop=top;
    }
  }
  // 실시간 소식은 화면 폭에 따라 줄여 오므로 원문과 줄인 말 모두 대화와 대조한다.
  function said(news){
    const clean=t=>(t||'').trim().replace(/\s+/g,' ');
    const texts=[news.now,news.now_full].filter(Boolean).map(clean);
    return items.some(r=>r.kind==='talk'&&r.who==='plop'&&texts.some(t=>{
      const words=clean(r.text);
      return words===t||t.endsWith('…')&&t.length>1&&words.startsWith(t.slice(0,-1));
    }));
  }
  function status(it){
    const live=plopLiveJob(it.job),plan=plopActivePlan(it.plan,live);
    const held=HP7.paused.has(+it.job),running=live?.status?live.status==='running':it.s==='r';
    // 대화에 방금 쓴 설명을 입력창 위에 되풀이하지 않는다. 질문이 있으면 답을 기다리는 상태가 우선이다.
    const news=running&&!it.waits&&live?.now&&live.now!==it.t?live:it;
    const now=!it.waits&&said(news)?'':news.now;
    const state=held?'wait':it.waits||it.s==='m'?'mine':running?'run':'wait';
    const active=running&&!held&&plan?.curNum>0&&plan.steps.some(p=>p.s==='c');
    const stage=active&&plan.curTitle;
    const same=!now||now===it.t||now==='계획을 세우는 중'||now==='Making a plan';
    const text=held?'멈췄어요':stage&&same?stage:now||it.t||(running?'하는 중':'기다리는 중');
    const count=active&&plan.total>1?plan.curNum+' / '+plan.total:'';
    return {it,state,text,count,held,running};
  }
  // 처음엔 진행 중인 일을 먼저, 그 뒤로는 실제로 소식이 바뀐 순서로 보여 준다.
  function sorted(){
    const rows=jobs().map(status);
    const next=new Map();
    for(const row of rows){
      const old=order.get(row.it.job),sig=JSON.stringify([row.state,row.text,row.count]);
      row.at=old&&old.sig!==sig?++clock:old?.at||0;
      next.set(row.it.job,{sig,at:row.at});
    }
    order=next;
    return rows.sort((a,b)=>b.at-a.at||Number(b.running)-Number(a.running)||b.it.at-a.it.at);
  }
  // 접힌 높이를 재려고 먼저 줄여 버리면 대화 끝도 그만큼 한 번에 내려간다.
  // 바깥 높이를 붙들고 안쪽만 재서, 다시 누르면 지금 보이는 높이에서 이어 간다.
  function fold(el,html,input){
    const from=el.getBoundingClientRect().height;
    const old=[...el.children].filter(n=>n.matches('.line-body,.line-acts'));
    // 높이 고정을 풀고 각도를 읽으면 중간 배치에서 대화 끝도 접힌 만큼 당겨진다.
    const prev=el.querySelector('.line-top svg');
    const angle=prev&&getComputedStyle(prev).rotate;
    el._fold?.cancel();
    el._fold=null;
    if(!input||!from||!html||!el.animate||matchMedia('(prefers-reduced-motion:reduce)').matches){
      el.innerHTML=html;
      return;
    }
    el.style.height=from+'px';
    el.classList.add('line-sizing');
    el.innerHTML=html;
    const css=getComputedStyle(el);
    const border=parseFloat(css.borderTopWidth)+parseFloat(css.borderBottomWidth);
    // 낮은 창에서는 제목과 단추가 같은 줄이어서 높이를 더하면 두 번 센다.
    const boxes=[...el.children].map(n=>n.getBoundingClientRect());
    const to=Math.max(...boxes.map(r=>r.bottom))-boxes[0].top+border;
    const next=el.querySelector('.line-top svg');
    const end=next&&getComputedStyle(next).rotate;
    el.classList.remove('line-sizing');
    el.style.height='';
    const timing={duration:{finger:380,mouse:250,key:100}[input],easing:'cubic-bezier(.2,.8,.2,1)'};
    const start=performance.now();
    if(angle&&end&&angle!==end)next.animate({rotate:[angle,end]},timing).startTime=start;
    if(Math.abs(to-from)<1)return;
    // 닫히는 내용은 보이기만 하고, 초점이나 누름은 새 머리에서만 받는다.
    const leaving=el.querySelector('.line-body')?[]:old;
    for(const n of leaving){
      n.inert=true;
      for(const b of n.querySelectorAll('[data-line]'))b.dataset.line='';
      el.append(n);
    }
    const motion=el._fold=el.animate({height:[from+'px',to+'px']},{...timing,fill:'both'});
    // Keep the actions inside the clipped drawer, including when a gesture reverses.
    const controls=el.querySelector(':scope > .line-acts');
    if(controls&&getComputedStyle(el).display==='flex'){
      const folded={transform:'translateY(100%)',opacity:0},shown={transform:'none',opacity:1};
      const row=controls.animate(leaving.length?[shown,folded]:[folded,shown],timing);
      row.startTime=start;
      motion.oncancel=()=>row.cancel()
    }
    // 오래 멈춰 있던 화면의 마지막 프레임을 시작 시각으로 쓰지 않는다.
    motion.startTime=start;
    el._foldThread=id;
    el._foldInput=input;
    motion.onfinish=()=>{
      if(el._fold!==motion)return;
      for(const n of leaving)n.remove();
      el._fold=null;
      motion.cancel();
    };
  }
  function put(selector,html,input){
    const el=root.querySelector(selector);
    if(!el||el._lineHTML===html&&(!el._fold||el._foldThread===id))return;
    const active=el.getRootNode().activeElement,has=el.contains(active),focus=has&&active.dataset.focus;
    const pos=has&&active.selectionStart, end=has&&active.selectionEnd;
    const y=el.scrollTop,oldBody=el.querySelector('.line-body');
    const work=body=>body?.querySelector('.rc-step')?.dataset.card;
    const scrolls=['.line-body','.rc-way.open','.rc-way.open>.rc-fold>div'];
    const positions=scrolls.map(s=>el.querySelector(s)?.scrollTop||0);
    if(input||el._fold)fold(el,html,input||(el._foldThread===id&&el._foldInput));
    else el.innerHTML=html;
    el._lineHTML=html;
    el.scrollTop=y;
    const body=el.querySelector('.line-body');
    if(body&&work(body)===work(oldBody))scrolls.forEach((s,i)=>{
      if(positions[i])el.querySelector(s)?.scrollTo(0,positions[i]);
    });
    if(has){
      const to=active.closest('[inert]')?el.querySelector('.line-main'):
        (focus&&el.querySelector('[data-focus="'+CSS.escape(focus)+'"]'))||el.querySelector('[data-line="'+CSS.escape(active.dataset.line||'')+'"]')||el.querySelector('button');
      to?.focus({preventScroll:true});
      if(to?.setSelectionRange&&pos!=null)to.setSelectionRange(pos,end);
    }
    el.onclick=e=>{
      const b=e.target.closest('[data-line]');
      if(b?.dataset.line&&el.contains(b)){e.preventDefault();e.stopPropagation();press(b.dataset.line,e.detail?byHand.input():'key')}
    };
    el.onkeydown=e=>{if(e.key==='Escape'&&panel){e.stopPropagation();e.preventDefault();press('close')}};
  }
  // 한 장을 이미 보고 있을 때에는 답장 위에 같은 시안으로 가는 줄을 또 띄우지 않는다.
  // 여러 물음, 진행 중인 일, 새 결과나 펼쳐 둔 목록은 항상 접근할 수 있어야 한다.
  let draftWatch;
  function visibleDraft(ref){
    const line=root.querySelector('.thread-line');
    const target=ref&&line?.closest('.app.nar')&&root.querySelector(`.th-bd .tc[data-ref="${CSS.escape(ref)}"] .tc-drafts`);
    if(target&&draftWatch?.target===target&&draftWatch.line===line)return;
    draftWatch?.observer.disconnect();draftWatch=null;
    line?.classList.remove('draft-in-view');
    if(!target||!line||!window.IntersectionObserver)return;
    const observer=new IntersectionObserver(entries=>{
      if(!target.isConnected){observer.disconnect();return}
      if(draftWatch?.observer!==observer)return;
      const visible=entries[entries.length-1].isIntersecting;
      if(visible&&line.contains(line.getRootNode().activeElement))return;
      line.classList.toggle('draft-in-view',visible);
    },{root:target.closest('.th-bd')});
    draftWatch={target,line,observer};observer.observe(target);
  }
  function draw(input){
    if(!root)return;
    const results=items.filter(r=>r.kind==='result'),fresh=results.filter(r=>news.pending.includes(key(r)));
    const work=sorted(),qs=pending(),q=qs.find(x=>x.card.ref===choice)||qs[0];
    const shown=work.find(w=>key(w.it)===panel);
    if(panel==='history'?results.length<2:panel==='list'?!work.length&&!q&&!fresh.length:!shown)panel='';
    const history=esc(label('결과 {1}',results.length));
    put('.thread-results',results.length>1?button('history',
      `<span class="line-full">${history}</span><span class="line-compact" aria-hidden="true">${pile}${results.length}</span>`,
      '',`aria-label="${history}" title="${history}" aria-expanded="${panel==='history'}"`):'');
    put('.thread-strip',panel==='history'?results.map(r=>button(key(r),words(title(r))+(r.round>1?`<small>${esc(label('{1}차',r.round))}</small>`:''))).join(''):'');
    let html='',details='',acts='',lead='',action='list',summary='';
    const expanded=!!shown||panel==='list';
    if(expanded){
      action='close';
      lead=words(shown?(resultCard.queuedTitle(shown.it)?'다음':title(shown.it)):'이 스레드');
      if(shown){
        const j=shown.it.job;
        details=resultCard.step(shown.it,{inLine:true,said});
        if(resultCard.unfold(panel))details=resultCard.step(shown.it,{inLine:true,said});
        if(shown.held&&!shown.it.lines?.some(l=>l.id==='hold'))acts=button('resume:'+j,'이어 하기');
        else if(shown.running&&!shown.held&&!turnCard.asks(j))acts=button('pause:'+j,'멈추기');
        if(work.length>1||q||fresh.length)acts+=button('list','목록으로');
      }else{
        details=qs.map(x=>button('question:'+x.card.ref,dot('mine')+words(x.card.text||'내 차례'))).join('')
          +fresh.map(r=>button(key(r),dot('new')+words(title(r)))).join('')
          +work.map(w=>button(key(w.it),dot(w.state)+words(title(w.it))+`<small>${esc(w.held?'멈췄어요':w.count||(w.running?'하는 중':'기다리는 중'))}</small>`)).join('');
      }
    }else if(q){
      const mine=`<strong>${esc(qs.length>1?label('내 차례 {1}',qs.length):'내 차례')}</strong>`,drafts=turnCard.comparing(q.card);
      lead=dot('mine')+(drafts?mine+words('시안 보기'):`<span class="line-words">${mine}</span>`);
      if(drafts)action='question:'+q.card.ref;
      summary=[fresh.length&&label('결과 {1}',fresh.length),work.length&&workLabel(work.length)].filter(Boolean).join(' · ');
    }else if(fresh.length){
      action=key(fresh[0]);
      lead=dot('new')+`<strong>${esc(label('새 결과 {1}개',fresh.length))}</strong>`+words(fresh.map(title).join(' · '));
      if(work.length)summary=workLabel(work.length);
    }else if(work.length){
      const w=work[0];
      lead=dot(w.state)+words(w.text);
      action=work.length===1?key(w.it):'list';
      summary=work.length===1?w.count:workLabel(work.length);
    }
    if(lead){
      const attrs=`aria-expanded="${expanded}"`;
      const more=summary?`<small>${esc(summary)}</small>`:'';
      const split=action.startsWith('result:')||action.startsWith('question:');
      html=`<div class="line-top">${button(action,lead+(split?'':more+arrow),'line-main',split?'':attrs)}${split?button('list',more+arrow,'line-more','aria-expanded="false" aria-label="목록 보기"'):''}</div>`;
    }
    const cards=turns.filter(x=>!turnCard.comparing(x.card)&&(!turnCard.waits(x)||!expanded&&x===q));
    if(!expanded&&q)details+=turnCard.allOnce(qs);
    details+=turnCard.cards(cards,{here:true,keys:true});
    const body=details?`<div class="line-body${expanded&&work.length?' line-work':''}">${details}</div>`:'';
    put('.thread-line',html+body+(acts?`<div class="line-acts">${acts}</div>`:''),input);
    visibleDraft(!expanded&&!fresh.length&&!work.length&&!details&&!acts&&qs.length===1&&
      turnCard.comparing(q.card)?q.card.ref:null);
  }
  function press(a,input=byHand.input()){
    let go='';
    if(a.startsWith('pause:')||a.startsWith('resume:')){
      const stop=a.startsWith('pause:'),w=jobs().map(status).find(w=>+w.it.job===Number(a.split(':')[1]));
      if(w&&(stop?w.running&&!w.held:w.held))pause(+w.it.job,stop);
      return;
    }
    prior=null;
    if(a.startsWith('question:')){
      choice=a.slice(9);panel='';
      if(turns.some(x=>x.card.ref===choice&&turnCard.comparing(x.card)))go=choice;
    }else if(a.startsWith('result:')){panel='';go=a}
    else panel=a==='close'||panel===a?'':a;
    draw(go?undefined:input);
    const box=root.querySelector('.line-body:not([inert])');
    if(box)box.scrollTop=0;
    if(panel==='history')root.querySelector('.thread-strip')?.classList.add('line-enter');
    resize();
    if(go){
      const el=a.startsWith('result:')?log().querySelector('[data-card="'+CSS.escape(go)+'"]'):root.querySelector('[data-ref="'+CSS.escape(go)+'"]');
      if(el){
        // '시안 보기'를 누른 뒤에는 초점도 그 시안으로 보낸다. 초점이 아래 줄에 남으면 보이는 시안을 중복으로 표시한다.
        if(a.startsWith('question:')&&el.closest('.app.nar')){
          el.querySelector('.tc-drafts [role=radio][tabindex="0"]')?.focus({preventScroll:true});
        }
        news.met(go);move(el);draw();
      }
    }
  }
  function sync(host,thread,rows,asks,reader){
    if(id!==thread){panel=choice=interrupted='';prior=null;order.clear();id=thread}
    root=host;items=rows;turns=asks;news=reader;
    urgent();
    if(target?.id===+id&&asks.some(x=>x.card.ref===target.ref)){
      choice=target.ref;target=null;panel='';
    }
    draw();
  }
  // 완료 알림은 일 번호만 준다. 같은 일의 여러 차례 중 대화에 보이는 마지막 결과를 연다.
  function latest(job){
    if(!job)return null;
    const cards=log().querySelectorAll('[data-card^="result:'+Number(job)+':"]');
    return cards[cards.length-1];
  }
  // 입력칸 아래에서 다시 그릴 때도 누른 순간 같은 일인지 확인한다.
  function control(host,pressed){
    if(root!==host||!host||pending().length)return '';
    const all=jobs();
    if(!all.length)return '';
    const next=()=>{
      if(all.length>1)return 'list';
      const w=status(all[0]),job=+w.it.job;
      if(w.held&&!w.it.lines?.some(l=>l.id==='hold'))return 'resume:'+job;
      return w.running&&!w.held&&!turnCard.asks(job)?'pause:'+job:'';
    };
    const a=next();
    if(a&&pressed===a)press(a);
    return a;
  }
  return {sync,draw,control,latest,showResult(job){const el=latest(job);if(el)press(el.dataset.card)},
    focus(thread,ref){target={id:+thread,ref};if(+id===+thread)sync(root,id,items,turns,news)},
    /* 물음을 골라 들어온 스레드인가. 아직 그리기 전이어도 안다 */
    asking(thread){
      const ref=target?.id===+thread?target.ref:+id===+thread?choice:'';
      return !!ref&&turnCard.list().some(x=>x.card.ref===ref&&turnCard.waits(x));
    },
    close(){
      if(!panel||!root?.querySelector('[data-line][aria-expanded="true"]')?.getClientRects().length)return false;
      press('close');return true;
    },
    pick(thread){if(+id!==+thread||jobs().length<2)return false;panel='';press('list');return true}};
}
