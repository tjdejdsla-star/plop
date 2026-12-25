/* 내 차례 카드. 홈, 스레드, 내 차례, 휴대폰 폭이 모두 이 한 장을 그리고 그 자리에서 답한다.
   무엇을 묻고 무엇을 누를 수 있는지는 서버(turncard.py)가 정한다. 여기서는 그리고, 보내고, 되돌린다.
   화면마다 다른 것(다시 그리기, 알림, 스레드 열기)은 넓은 화면이 join 으로 준다. 결과 카드(resultcard.js)도 그것을 같이 쓴다. */
const turnCard=(()=>{
  const GONE=12000;       // 답한 카드가 이만큼 지나도 그대로 오면 답이 닿지 않은 것이라 다시 보인다
  const REST=600;         // 답한 뒤 이 동안은 자판을 받지 않는다(이어 누르다 다음 카드까지 답하지 않게)
  const LONG=480;         // 거절을 이만큼 누르고 있으면 까닭을 묻는다
  const at=new Map();     // 카드(ref)마다 이 화면에서 한 것: busy 보내는 중, hold 5초 안에 취소, gone 답한 때, open 펼침, why 거절하는 까닭 쓰기, text 쓰던 글
  const roots=new Set();
  let wide=null, restUntil=0, beating=0, told=true;
  try{ told=localStorage.getItem('plopTurnTip')==='1' }catch(_){}
  const see=ref=>{ if(!at.has(ref))at.set(ref,{}); return at.get(ref) };
  const sign=c=>JSON.stringify([c.kind,c.text,c.line,(c.acts||[]).map(a=>[a.id,a.label])]);
  const askNo=c=>c.kind==='missed'?0:Number(/^ask:([1-9]\d*)$/.exec(c.ref)?.[1])||0;

  /* ---- 화면마다 다른 것 ---- */
  const narrow={
    threads:()=>pendingRows(),
    thread:id=>findT(id)[1]?.raw,
    redraw:()=>render(false),
    tell:(text,undo)=>wToast(text,undo&&'되돌리기',undo,undo?7000:0),
    after(){ ibLoad(); SW.cardsAt=0; cardsLoad(true) },
    open:x=>openThread(x.id),
    look:(x,job)=>openJobResult(job),
    compose(x){
      if(!S.stack.some(d=>d.t==='thread'&&d.id===x.id))push({t:'thread',id:x.id});
      setTimeout(()=>$(`#mn [data-in="th:${x.id}"]`)?.focus(),420);
    },
    /* 결과 카드: 대화를 다시 그리기, 다시 읽기, 그 일을 옆 창에서 보기(넓은 화면만), 하는 중인 일, 바뀐 코드, … 메뉴 */
    log(){ thRender(false,true);if(DN.id!=null)doneFill(DN.id) },
    reload(){ thLoad(true);doneAgain();narrow.after() },
    own:()=>false,
    job:it=>openJob({id:it.job,title:it.t,status:'running'}),
    changes:id=>push({t:'diff',id}),
    menu(el,rows){ const r=el.getBoundingClientRect();ctxAt(rows.map(([label,go])=>go?[label,go]:[label,null,'cap']),r.right-200,r.bottom+4) }
  };
  const view=()=>wide?.on()?wide:narrow;

  /* ---- 카드 모으기 ---- */
  const forThread=t=>({id:+t.id,title:t.title,project:t.project,engine:t.engine||t.now_ai||t.ai?.[0],
    card:t.need||{kind:'see',ref:'thread:'+t.id,text:t.sub||'확인이 필요해요',acts:[]}});
  function forAsk(a,threads){
    const t=a.thread&&(threads.find(t=>+t.id===a.thread)||view().thread(a.thread)), call=allow=>({path:'/ask/'+a.id,body:{allow}});
    return {...t?forThread(t):{id:0,title:a.job?.title||a.from||'확인'},card:a.card||{kind:'ask',ref:'ask:'+a.id,text:a.title||'확인',line:a.say||a.what,
      acts:[{id:'allow',label:'허용',call:call(true)},{id:'deny',label:'거절',call:call(false)}]}};
  }
  function forMessage(m){
    const {title,text,detail}=inboxCopy(m), path='/msg/'+m.id, options=m.options||[], brief=text.length<140&&text.split('\n').length<3;
    return {id:0,title:inboxFrom(m),card:{kind:'msg',ref:'msg:'+m.id,text:title,line:brief?text:'',html:brief?'':detail,detail_label:'내용',form:options.length>1?'choose':'',
      acts:options.map((label,i)=>({id:'o'+i,label,call:{path:path+'/reply',body:{option:i}}})),
      write:{path:path+'/reply',body:{},key:'text',hint:'답장 쓰기'},
      close:{path:path+'/close',body:{},undo:{path:path+'/close',body:{undo:true}}}}};
  }
  /* 스레드의 카드, 그 밖의 물음, 답을 기다리는 글. 한 카드는 한 번만, 같은 스레드의 카드는 붙여서. 차례는 어느 화면에서나 서버의 차례대로 */
  function every(){
    const turn=new Map((D.inbox?.pending||[]).map((t,i)=>[+t.id,i])), nth=t=>turn.get(+t.id)??-1;
    const threads=[...view().threads()].sort((a,b)=>nth(a)-nth(b)), first=new Map(), seen=new Set(), place=x=>first.get(x.id||x.card.ref);
    const rows=[...threads.map(forThread),...looseAsks(threads).map(a=>forAsk(a,threads)),...inboxMessages().map(({m})=>forMessage(m))]
      .filter(({card})=>!seen.has(card.ref)&&seen.add(card.ref));
    rows.forEach((x,i)=>{ const k=x.id||x.card.ref; if(!first.has(k))first.set(k,i) });
    return rows.sort((a,b)=>place(a)-place(b));
  }
  function gone(c){
    if(decisionReceipts.has(askNo(c)))return true;
    const s=at.get(c.ref);
    if(!s?.gone)return false;
    if(s.sign===sign(c)&&Date.now()-s.gone<GONE)return true;
    s.gone=0;
    return false;
  }
  function list(){
    const rows=every(), here=new Set(rows.map(x=>x.card.ref));
    for(const [ref,s] of at)if(s.gone&&!here.has(ref))s.gone=0;   // 한 번 빠졌던 카드가 또 오면 새로 물은 것이다
    return rows.filter(x=>!gone(x.card));
  }
  const waits=x=>!holding(x.card);
  const count=()=>list().filter(waits).length;
  const find=ref=>every().find(x=>x.card.ref===ref);

  /* ---- 그리기 ---- */
  function left(until){
    const m=Math.ceil((until*1000-Date.now())/60000);
    return m<1?'곧 지나가요':m<120?m+'분 남음':Math.floor(m/60)+'시간 남음';
  }
  const heldText=h=>String(h.text||'').replace('{n}',Math.max(1,Math.ceil((h.end-Date.now())/1000)));
  function holding(c){
    const s=see(c.ref);
    if(c.hold&&c.hold.until!==s.hold?.until&&c.hold.until!==s.past)held(s,c.hold);
    if(s.hold&&c.hold)s.hold.seen=true;
    else if(s.hold?.seen){ s.past=s.hold.until;s.hold=null }   // 기다리는 것으로 오던 카드가 그냥 오면 다른 기기에서 취소한 것이다
    return s.hold&&s.hold.end>Date.now()?s.hold:null;
  }
  function held(s,h){ s.hold={...h,end:Date.now()+h.left*1000};beat() }
  const safe=url=>/^https?:\/\//i.test(url)?url:/^\/(?!\/)/.test(url)?API+url:'';
  const picture=m=>safe(String(m.thumb||m.kind==='image'&&m.url||''));
  function html(x,{here=false,keys=false,tip=false}={}){
    const c=x.card, s=see(c.ref), hold=holding(c), ref=esc(c.ref), off=s.busy?' disabled':'';
    const b=(act,body,cls='',more='')=>`<button type="button" class="${cls}" data-tc="${act}" data-focus="tc:${ref}:${act}" ${more}>${body}</button>`;
    const who=here?'<span class="tc-who"><i class="tc-turn"></i><span>내 차례</span></span>':!x.id?`<span class="tc-who"><span>${esc(x.title)}</span></span>`:
      b('open',`<i style="--ai:${AIC[aiK(x.engine)]||'var(--tc-faint)'}"></i><span>${esc(x.title)}</span>`,'tc-who',`aria-label="${esc(x.title)} 열기" title="${esc([x.project,x.title].filter(Boolean).join(' · '))}"`);
    const open=`<section class="tc" data-ref="${ref}" data-focus="tc:${ref}"><div class="tc-head">${who}`;
    if(hold)return `${open}</div><div class="tc-held">${ic('check')}<span role="status" data-tc-left="${ref}">${esc(heldText(hold))}</span>${b('undo','취소','tc-soft')}</div></section>`;
    let n=0;
    /* 번호는 눈에 보이는 차례대로: 줄에서는 왼쪽부터, 고르기는 위부터 */
    const act=(a,cls,body=esc(a.label))=>{
      const k=keys&&n<9?++n:0;
      return b('act:'+a.i,body+(k?`<i class="tc-n" aria-hidden="true">${k}</i>`:''),cls,`${k?`data-kn="${k}"`:''}${a.top?' data-tc-top':''}${a.press?` title="${esc(a.press)}"`:''}${off}`);
    };
    const choose=c.form==='choose', acts=(c.acts||[]).map((a,i)=>({...a,i,on:a.call||a.open})), more=acts.filter(a=>a.on&&a.place==='more');
    const [main,...rest]=acts.filter(a=>a.place!=='more'), soft=rest.filter(a=>a.id==='once'), plain=rest.filter(a=>a.id!=='once');
    /* 으뜸은 오른쪽 끝. 휴대폰 앱만 할 수 있는 것은 단추 대신 그렇게 적는다 */
    const lead=()=>!main?b('look',c.open==='drafts'?'시안 보기':'열기','tc-main',keys?'data-kn="1" data-tc-top':''):main.on?act({...main,top:true},'tc-main'):'<small>아이폰에서 할 수 있어요</small>';
    const row=choose||!main&&c.write?'':plain.map(a=>act(a,'tc-text')).join('')+'<i></i>'+soft.map(a=>act(a,'tc-soft')).join('')+lead();
    const picks=choose?`<div class="tc-pick" role="group">${[main,...rest].map(a=>act({...a,top:a.rec},'',`<span><b>${esc(a.label)}${a.rec?'<em>추천</em>':''}</b>${a.sub?esc(a.sub):''}</span>`)).join('')}</div>`:'';
    const line=c.line||c.note, detail=c.html||esc(c.detail||''), url=c.where?.url&&safe(String(c.where.url));
    const links=(detail?b('detail',(c.detail_label||'명령')+(s.open?' 접기':' 보기')+ic('chev'),'',`aria-expanded="${!!s.open}"`):'')+
      (url?`<a href="${esc(url)}" target="_blank" rel="noopener noreferrer">${esc(c.where.label||'열기')}</a>`:'')+(c.job&&!here&&main?b('job','결과 보기'):'');
    const shots=(c.show||[]).slice(0,3).map((m,i)=>picture(m)?b('show:'+i,`<img alt="" src="${esc(picture(m))}" loading="lazy">`,'',`aria-label="${esc([m.caption||m.name,'크게 보기'].filter(Boolean).join(' '))}"`):'').join('');
    return `${open}${c.until?`<small data-tc-until="${+c.until}">${left(c.until)}</small>`:''}${c.close?b('close',ic('x'),'tc-x','aria-label="내 차례에서 빼기" title="내 차례에서 빼기"'+off):''}</div>
      <h4>${esc(c.text)}</h4>${line&&line!==c.text?`<p>${esc(line)}</p>`:''}${c.clash?.text?`<p class="tc-clash">${esc(c.clash.text)}${c.clash.sub?`<small>${esc(c.clash.sub)}</small>`:''}</p>`:''}
      ${shots?`<div class="tc-shots">${shots}</div>`:''}${links?`<div class="tc-links">${links}</div>`:''}
      ${detail&&s.open?`<div class="tc-more${c.html?'':' tc-code'}" tabindex="0">${detail}</div>`:''}
      ${picks}${writing(c,s,b,off)}${row?`<div class="tc-acts">${row}</div>`:''}
      ${more.length?`<div class="tc-small">${more.map(a=>b('act:'+a.i,esc(a.label),'',off)).join('')}</div>`:''}
      ${tip?'<small class="tc-tip">허용은 기억하고, 이번만은 다음에 또 물어요</small>':''}</section>`;
  }
  /* 쓰는 한 줄. 거절을 길게 누르면 까닭을 쓰는 줄이 된다 */
  const denial=c=>(c.acts||[]).find(a=>a.id==='deny'&&a.call);
  const writer=c=>{ const no=see(c.ref).why&&denial(c); return no?{...no.call,key:'note',hint:'거절하는 까닭'}:c.write };
  function writing(c,s,b,off){
    const w=writer(c);
    if(!w)return '';
    const hint=esc(w.hint||'쓰기');
    return `<div class="tc-write"><input type="text" autocomplete="off" data-in="turn:${esc(c.ref)}" data-focus="tc:${esc(c.ref)}:in" value="${esc(s.text||'')}" placeholder="${hint}" aria-label="${hint}"${s.busy?' readonly':''}>${b('write',ic('up'),'','aria-label="보내기"'+(s.text?.trim()?off:' disabled'))}</div>`;
  }
  /* 여러 장. 번호와 안내 한 줄은 맨 앞 카드 하나에만. 스레드 안(here)에서는 모두 이번만 단추까지 한 묶음 */
  function cards(xs,{here=false,keys=false}={}){
    const three=x=>waits(x)&&x.card.acts?.some(a=>a.id==='once')&&x.card.acts.some(a=>a.id==='allow'&&a.label==='허용');
    const first=keys&&xs.find(waits), tip=!told&&xs.find(three);
    const body=xs.map(x=>html(x,{here,keys:x===first,tip:x===tip})).join('');
    return here&&body?`<div class="tc-here">${allOnce(xs)}${body}</div>`:body;
  }
  function allOnce(xs){
    const ids=xs.filter(x=>x.card.batch&&waits(x)).map(x=>askNo(x.card));
    return ids.length<2?'':`<button type="button" class="tc-all" data-tc="all" data-focus="tc:all" data-ids="${ids.join(',')}">모두 이번만</button>`;
  }

  /* ---- 답하기 ---- */
  const SAID={'허용':'허용했어요','이번만':'이번만 허용했어요','이번만 허용':'이번만 허용했어요','거절':'거절했어요','좋아요':'확인했어요','나중에':'나중에 할게요'};
  function leave(c){ Object.assign(see(c.ref),{gone:Date.now(),sign:sign(c),text:'',why:false}) }
  const refused=r=>{ if(r?.ok===false)throw Object.assign(Error(r.say||r.error||''),{plop:!!(r.say||r.error)}); return r };
  /* 보내고 답을 읽는다. 답이 없거나 안 됐다고 오면 카드는 그대로 있다 */
  async function send(x,call,said,more){
    const c=x.card, s=see(c.ref), id=Number(/^\/ask\/([1-9]\d*)$/.exec(call.path)?.[1])||0;
    if(s.busy||askPending.has(id)||decisionReceipts.has(id))return;
    s.busy=true;if(id)askPending.add(id);
    view().redraw();
    try{
      const r=refused(await post(call.path,{...call.body,...more},18000));
      if(r?.hold){ s.past=0;s.why=false;held(s,r.hold) }
      else{
        leave(c);if(id)finishAsks([id]);
        const back=call===c.close?call.undo:r?.undo;
        view().tell(r?.say||said,back&&(()=>undo(c,back)));
      }
    }catch(e){
      if(e?.status===409){ leave(c);if(id)finishAsks([id]) }
      view().tell(e?.status===409?'이미 답한 일이에요':e?.plop&&e.message||'답이 갔는지 확인하지 못했어요. 다시 눌러 주세요');
    }
    s.busy=false;askPending.delete(id);
    settle();
  }
  function settle(){ restUntil=Date.now()+REST;view().redraw();view().after() }
  async function undo(c,back){
    try{
      const r=refused(await post(back.path,back.body||{},15000));
      see(c.ref).gone=0;
      if(r?.say)view().tell(r.say);
    }catch(e){ view().tell(e?.plop&&e.message||'되돌리지 못했어요. 다시 해 주세요') }
    settle();
  }
  async function cancel(c){
    const s=see(c.ref), h=s.hold;
    if(!h||s.busy)return;
    s.busy=true;
    try{
      const r=refused(await post(h.undo.path,h.undo.body||{},15000));
      s.past=h.until;s.hold=null;
      view().tell(r?.say||'취소했어요');
    }catch(e){ view().tell(e?.plop&&e.message||'취소하지 못했어요') }
    s.busy=false;
    settle();
  }
  /* 남은 초만 고쳐 쓰고, 다 지나면 카드를 거둔다 */
  function beat(){
    clearTimeout(beating);
    let live=false, over=false;
    for(const [ref,s] of at){
      if(!s.hold)continue;
      if(s.hold.end>Date.now()||s.busy){
        live=true;
        each('[data-tc-left]',el=>{ if(el.dataset.tcLeft===ref&&el.textContent!==heldText(s.hold))el.textContent=heldText(s.hold) });
        continue;
      }
      const x=find(ref);
      s.past=s.hold.until;s.hold=null;over=true;
      if(x)leave(x.card);
    }
    if(over){ view().redraw();view().after() }
    if(live)beating=setTimeout(beat,200);
  }
  async function once(ids){
    const xs=ids.map(id=>find('ask:'+id)).filter(x=>x&&waits(x)&&!askPending.has(askNo(x.card))), nums=xs.map(x=>askNo(x.card));
    if(!xs.length)return;
    for(const x of xs){ see(x.card.ref).busy=true;askPending.add(askNo(x.card)) }
    view().redraw();
    try{
      const r=await post('/asks/selected',{ids:nums,allow:true},18000), done=r.decided.filter(id=>nums.includes(id));
      for(const x of xs)if(done.includes(askNo(x.card)))leave(x.card);
      finishAsks(done);
      view().tell(done.length?done.length+'개를 이번만 허용했어요':'이미 답한 일이에요');
    }catch(_){ view().tell('답이 갔는지 확인하지 못했어요. 다시 눌러 주세요') }
    for(const x of xs){ see(x.card.ref).busy=false;askPending.delete(askNo(x.card)) }
    settle();
  }
  function write(ref){
    const x=find(ref), w=x&&writer(x.card), text=(see(ref).text||'').trim();
    if(w&&text)send(x,w,w.key==='note'?'거절했어요':'답을 보냈어요',{[w.key]:text});
  }
  function press(el){
    const [what,i]=el.dataset.tc.split(':');
    if(what==='all')return once(el.dataset.ids.split(',').map(Number));
    const ref=el.closest('.tc').dataset.ref, x=find(ref), c=x?.card, s=see(ref);
    if(!x)return view().redraw();
    if(what==='open')view().open(x);
    if(what==='detail'){ s.open=!s.open;view().redraw() }
    if(what==='close')send(x,c.close,'내 차례에서 뺐어요');
    if(what==='undo')cancel(c);
    if(what==='write')write(ref);
    if(what==='job')view().look(x,c.job);
    if(what==='look'){ const job=c.job||Number(/^job:(\d+)$/.exec(ref)?.[1]);job?view().look(x,job,c.open==='drafts'):view().open(x) }
    if(what==='show'){
      const m=c.show[i];
      if(m.kind==='image')viewOpen({kind:'image',title:m.caption||m.name||x.title,name:m.name||'그림.png',src:safe(String(m.url))});
      else if(c.job)view().look(x,c.job);
    }
    if(what==='act'){
      const a=c.acts[i];
      if(a?.open==='compose')return view().compose(x);
      if(!a?.call)return view().open(x);
      if(!told&&c.acts.some(a=>a.id==='once')){ told=true;try{ localStorage.setItem('plopTurnTip','1') }catch(_){} }
      send(x,a.call,SAID[a.label]||'답을 보냈어요');
    }
  }

  /* ---- 듣기 ---- */
  /* 숫자와 Enter 는 맨 앞 카드 하나에만, 위아래 화살표는 다음 카드로. 글을 쓰는 중이거나 단추에 가 있으면 듣지 않는다 */
  const seen=el=>el.getClientRects().length&&!el.closest('[inert]');
  function key(e,root){
    if(!root||e.metaKey||e.ctrlKey||e.altKey||e.shiftKey||e.isComposing||!/^([1-9]|Enter|Arrow(Up|Down))$/.test(e.key))return false;
    const path=e.composedPath();
    if(path.some(n=>n.matches?.('input,textarea,select,[contenteditable=true]')||e.key==='Enter'&&n.matches?.('button,a[href],summary,[role=button]')))return false;
    if(e.key.startsWith('Arrow')){
      const from=path.find(n=>n.matches?.('.tc')), all=[...root.querySelectorAll('.tc')].filter(seen), to=from&&all[all.indexOf(from)+(e.key==='ArrowDown'?1:-1)];
      if(to)reach(to,'nearest');
      return !!from;
    }
    if(e.repeat)return false;
    const b=[...root.querySelectorAll(e.key==='Enter'?'.tc:has([data-kn]) [data-tc-top]':'.tc [data-kn="'+e.key+'"]')].find(seen);
    if(!b)return false;
    if(Date.now()>restUntil&&!b.disabled)b.click();
    return true;
  }
  function each(what,f){ for(const root of roots)root.querySelectorAll(what).forEach(f) }
  /* 그 카드를 화면에 보인다. 알림이나 링크로 왔을 때 */
  function show(ref,root){
    const el=[...root.querySelectorAll('.tc')].find(el=>el.dataset.ref===ref&&seen(el));   // 물러나는 장에도 같은 카드가 있을 수 있다
    if(el)reach(el,'center');
    return !!el;
  }
  function reach(el,block){
    el.scrollIntoView({block});
    el.querySelector('.tc-main,.tc-pick button,input')?.focus({preventScroll:true});
  }
  const refOf=el=>/^turn:(.+)$/.exec(el.dataset?.in||'')?.[1];
  function listen(root){
    if(!roots.size)setInterval(()=>each('[data-tc-until]',el=>{ const t=left(+el.dataset.tcUntil);if(el.textContent!==t)el.textContent=t }),20000);
    roots.add(root);
    let hold=0, skip=false, deny=null;
    const lift=()=>{ clearTimeout(hold);deny=null };
    const why=()=>{
      const {ref}=deny;
      lift();skip=true;see(ref).why=true;view().redraw();
      setTimeout(()=>each('[data-in]',el=>{ if(refOf(el)===ref&&el.getClientRects().length)el.focus() }),30);
    };
    root.addEventListener('pointerdown',e=>{
      skip=false;lift();
      const el=e.target.closest?.('[data-tc^="act:"]'), ref=el&&el.closest('.tc').dataset.ref, c=el&&find(ref)?.card;
      if(!c||c.acts[+el.dataset.tc.slice(4)]?.id!=='deny')return;
      deny={ref,at:e.timeStamp};hold=setTimeout(why,LONG);
    });
    /* 화면이 바빠 때를 놓쳤어도 뗀 때까지의 시간으로 가른다. 그러지 않으면 길게 누른 것이 그냥 거절이 된다 */
    root.addEventListener('pointerup',e=>{ deny&&e.timeStamp-deny.at>=LONG?why():lift();setTimeout(()=>{ skip=false }) },true);   // 뗄 때의 누름만 삼킨다
    for(const type of ['pointercancel','pointerleave','scroll'])root.addEventListener(type,lift,true);
    root.addEventListener('click',e=>{
      const el=e.target.closest?.('[data-tc]');
      if(!el)return;
      e.preventDefault();e.stopImmediatePropagation();
      if(!el.disabled&&!skip)press(el);
      skip=false;
    },true);
    root.addEventListener('input',e=>{
      const ref=refOf(e.target);
      if(!ref)return;
      see(ref).text=e.target.value;
      const go=e.target.parentElement.querySelector('[data-tc=write]');
      if(go)go.disabled=!e.target.value.trim();
    });
    root.addEventListener('keydown',e=>{
      const ref=refOf(e.target);
      if(!ref||e.key!=='Enter'||e.isComposing||e.keyCode===229)return;
      e.preventDefault();e.stopImmediatePropagation();write(ref);
    },true);
  }
  return {narrow,list,count,every,cards,allOnce,write,key,show,find,listen,view,safe,refused,join:v=>{ wide=v }};
})();
