/* 내 차례 카드. 홈, 스레드, 내 차례, 휴대폰 폭이 모두 이 한 장을 그리고 그 자리에서 답한다.
   무엇을 묻고 무엇을 누를 수 있는지는 서버(turncard.py)가 정한다. 여기서는 그리고, 보내고, 되돌린다.
   화면마다 다른 것(다시 그리기, 알림, 스레드 열기)은 넓은 화면이 join 으로 준다. 결과 카드(resultcard.js)도 그것을 같이 쓴다. */
const turnCard=(()=>{
  const GONE=12000;       // 답한 카드가 이만큼 지나도 그대로 오면 답이 닿지 않은 것이라 다시 보인다
  const REST=600;         // 답한 뒤 이 동안은 자판을 받지 않는다(이어 누르다 다음 카드까지 답하지 않게)
  const LONG=480;         // 거절을 이만큼 누르고 있으면 까닭을 묻는다
  const at=new Map();     // 카드(ref)마다 이 화면에서 한 것: busy 보내는 중, hold 5초 안에 취소, gone 답한 때, said 답한 뒤의 한 줄, open 펼침, why 거절하는 까닭 쓰기, text 쓰던 글
  const roots=new Set();
  let wide=null, restUntil=0, beating=0;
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
    log(){ thRender(false,true);if(DN.id!=null)doneFill(DN.id);renderMain() },
    reload(){ thLoad(true);doneAgain();narrow.after() },
    own:()=>false,
    job:it=>openJob({id:it.job,title:it.t,status:'running'}),
    changes:id=>push({t:'diff',id}),
    menu(el,rows){ const r=el.getBoundingClientRect();ctxAt(rows.map(([label,go])=>go?[label,go]:[label,null,'cap']),r.right-200,r.bottom+4) }
  };
  const view=()=>wide?.on()?wide:narrow;

  /* ---- 카드 모으기 ---- */
  const forThread=t=>({id:+t.id,job:+t.job||0,title:t.title,project:t.project,engine:t.engine||t.now_ai||t.ai?.[0],
    card:t.need||{kind:'see',ref:'thread:'+t.id,text:t.sub||'확인이 필요해요',acts:[]}});
  function forAsk(a,threads){
    const t=a.thread&&(threads.find(t=>+t.id===a.thread)||view().thread(a.thread)), call=allow=>({path:'/ask/'+a.id,body:{allow}});
    return {...t?forThread(t):{id:0,title:a.job?.title||a.from||'확인'},card:a.card||{kind:'ask',ref:'ask:'+a.id,text:a.title||'확인',line:a.say||a.what,
      acts:[{id:'allow',label:'허용',call:call(true)},{id:'deny',label:'거절',call:call(false)}]}};
  }
  /* 할지 말지만 묻는 글(지금 하기, 넘어가기)은 번호를 고르지 않고 단추 둘로 바로 답한다. 스레드의 물음은 서버가 가린다(choice.py 의 yes_no) */
  const pass=t=>/(지 않기|안 하기|나중에|넘어가기|건너뛰기|그만두기|아니요?)$|^(no|not now|later|skip|cancel)\b/i.test(String(t).trim());
  function forMessage(m){
    const {title,text,detail}=inboxCopy(m), path='/msg/'+m.id, options=m.options||[], ask=options.length===2&&options.filter(pass).length===1, brief=text.length<140&&text.split('\n').length<3;
    return {id:0,title:inboxFrom(m),card:{kind:'msg',ref:'msg:'+m.id,text:title,line:brief?text:'',html:brief?'':detail,detail_label:'내용',form:options.length>1&&!ask?'choose':'',
      acts:options.map((label,i)=>({id:'o'+i,label,call:{path:path+'/reply',body:{option:i}}})).sort((a,b)=>ask?pass(a.label)-pass(b.label):0),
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
    for(const {said} of [...at.values()].filter(s=>s.said).sort((a,b)=>a.said.n-b.said.n))if(!here.has(said.x.card.ref))rows.splice(said.n,0,said.x);
    return rows.filter(x=>see(x.card.ref).said||!gone(x.card));
  }
  const waits=x=>!holding(x.card)&&!see(x.card.ref).said;
  /* 좁은 자리에 한 장만 보일 때. 답한 뒤의 한 줄이 다음 카드를 가리지 않게 함께 보인다 */
  const next=xs=>xs.slice(0,xs.findIndex(waits)+1||xs.length);
  const count=()=>list().filter(waits).length;
  const asks=job=>list().some(x=>[x.job,+x.card.job].includes(+job))||(D.asks||[]).some(a=>+a.job?.id===+job&&a.card);   // 이 일의 물음이 떠 있는지
  const find=ref=>every().find(x=>x.card.ref===ref);

  /* ---- 그리기 ---- */
  function remain(until){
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
  /* 단추는 둘. 나아가는 것이 오른쪽 검정, 거절·미루기가 왼쪽. 나머지는 아래 작은 글로 */
  const pair=(no,go,more=[])=>(no||go?`<div class="tc-acts">${no}${go}</div>`:'')+(more.length?`<div class="tc-small">${more.join('')}</div>`:'');
  function html(x,{here=false,keys=false}={}){
    const c=x.card, s=see(c.ref), hold=holding(c), ref=esc(c.ref), off=s.busy?' disabled':'';
    const b=(act,body,cls='',more='')=>`<button type="button" class="${cls}" data-tc="${act}" data-focus="tc:${ref}:${act}" ${more}>${body}</button>`;
    const line1=(text,btn,more='')=>`<section class="tc${here?' flat':''} tc-held" data-ref="${ref}" data-focus="tc:${ref}">${ic('check')}<span role="status"${more}>${esc(text)}</span>${btn}</section>`;
    if(hold)return line1(heldText(hold),b('undo','취소'),` data-tc-left="${ref}"`);
    if(s.said)return line1(s.said.text,s.said.back?b('back',s.said.label,'',off):'');
    const who=here?'':!x.id?`<span class="tc-who"><span>${esc(x.title)}</span></span>`:
      b('open',`<span>${esc(x.title)}</span>`,'tc-who',`aria-label="${esc(x.title)} 열기" title="${esc([x.project,x.title].filter(Boolean).join(' · '))}"`);
    const now=c.form==='last'?JSON.stringify(c.items):'';
    if(s.items!==now)Object.assign(s,{items:now,skip:null});   // 담긴 것이 바뀌면 처음부터 다시 고른다
    const none=c.form==='last'&&c.items?.length&&cut(c,s).length===c.items.length;   // 다 뺐으면 할 것이 없다
    const act=(a,cls,body=esc(a.label))=>b('act:'+a.i,body,cls,`${cls==='tc-main'&&keys?'data-tc-top':''}${a.press?` title="${esc(a.press)}"`:''}${none&&carries(a)?' disabled':off}`);
    const choose=c.form==='choose', acts=(c.acts||[]).map((a,i)=>({...a,i,on:a.call||a.open})).filter((a,i,all)=>a.place!=='after'&&!(a.id==='skip'&&c.close&&all.length>2));
    const [main,no,...rest]=acts.filter(a=>a.place!=='more'), more=[...choose?[]:rest,...acts.filter(a=>a.on&&a.place==='more')].map(a=>act(a,''));
    /* 할 것이 하나뿐이면 왼쪽은 내 차례에서 빼기다. 휴대폰 앱만 할 수 있는 것은 단추 대신 그렇게 적는다 */
    const skip=c.close?b('close','넘어가기','tc-no',off):'', left=no?act(no,'tc-no'):skip;
    const go=!main?b('look',c.open==='drafts'?'시안 보기':'열기','tc-main',keys?'data-tc-top':''):main.on?act(main,'tc-main'):'<small>아이폰에서 할 수 있어요</small>';
    const pics=!s.why&&(drawn(c)||choose&&plain(c)), picks=pics?chooser(c,s,b,off,c.picks?skip:'',keys,c.picks?[b('look','시안 보기')]:[],view().showsPick?.(x)):choose?`<div class="tc-pick" role="group">${[main,no,...rest].filter(Boolean).sort((a,b)=>!!b.rec-!!a.rec).map(a=>act(a,a.rec?'tc-main':'tc-no',`<b>${esc(a.label)}</b>${a.sub?`<span>${esc(a.sub)}</span>`:''}`)).join('')}</div>`:'';
    const last=c.form==='last', text=c.line||c.note, detail=last?listed(c,s,b,off):c.html||esc(c.detail||''), url=c.where?.url&&safe(String(c.where.url)), apart=!last&&x.id&&c.write&&!s.why;   // 스레드의 카드는 작성칸에 쓴다
    const links=(detail?b('detail',(c.detail_label||'명령')+(opened(c,s)?' 접기':' 보기')+ic('chev'),'',`aria-expanded="${opened(c,s)}"`):'')+
      (url?`<a href="${esc(url)}" target="_blank" rel="noopener noreferrer">${esc(c.where.label||'열기')}</a>`:'')+(c.job&&c.kind!=='ask'&&!here&&main?b('job','결과 보기'):'');
    const shots=(c.show||[]).slice(0,3).map((m,i)=>picture(m)?b('show:'+i,`<img alt="" src="${esc(picture(m))}" loading="lazy">`,'',`aria-label="${esc([m.caption||m.title||m.name,'크게 보기'].filter(Boolean).join(' '))}"`):'').join('');
    if(apart&&!here)more.push(b('write-there',esc(c.write.hint||'쓰기')));
    const tools=`${c.until?`<small data-tc-until="${+c.until}">${remain(c.until)}</small>`:''}${c.later?.options?.length?b('later',ic('clock'),'tc-x tc-later',`aria-label="${esc(c.later.options[0].label)}에 다시 보기" title="${esc(c.later.options[0].label)}에 다시 보기"`+off):''}${c.close&&(no||choose||!c.acts?.length&&c.write)?b('close',ic('x'),'tc-x','aria-label="내 차례에서 빼기" title="내 차례에서 빼기"'+off):''}`;
    /* 스레드 안에서는 상자와 이름 줄 없이 물음부터. 어느 스레드인지와 내 차례 표시는 화면 머리에 있다 */
    const ask=`<h4${String(c.text).length>64?' class="long"':''}>${esc(c.text)}</h4>`, head=here?`<div class="tc-q">${ask}${tools}</div>`:`<div class="tc-head">${who}${tools}</div>
      ${ask}`;
    return `<section class="tc${here?' flat':''}" data-ref="${ref}" data-focus="tc:${ref}">${head}${text&&text!==c.text?`<p${c.grave?' class="tc-grave"':''}>${esc(text)}</p>`:''}${c.clash?.text?`<p class="tc-clash">${esc(c.clash.text)}${c.clash.sub?`<small>${esc(c.clash.sub)}</small>`:''}</p>`:''}
      ${last&&c.self?.length?`<p class="tc-self"><b>직접 해 주세요</b>${c.self.map(t=>`<span>${esc(t)}</span>`).join('')}</p>`:''}
      ${shots?`<div class="tc-shots">${shots}</div>`:''}${links?`<div class="tc-links">${links}</div>`:''}
      ${detail&&opened(c,s)?`<div class="tc-more${c.html||last?'':' tc-code'}" tabindex="0">${detail}</div>`:''}
      ${picks}${apart||last&&!s.why?'':writing(c,s,b,off)}${choose||pics||!main&&c.write?pair('','',more):pair(left,go,more)}</section>`;
  }
  /* 고르기. 줄을 누르면 골라지고 밝은 단추 하나로 정한다. 처음에는 추천한 것이 골라져 있다. 보기마다 그림이 있으면 이름과 설명과 그 그림이 한 덩이다.
     놓는 모양은 서버가 그림의 비율과 설명 길이로 정한다(choice.look_of): side 나란히, rows 줄마다, stage 크게 하나 */
  const options=c=>c.acts?.length?c.acts:c.picks||[];   // 시안 고르기의 보기는 picks 로 온다
  const drawn=c=>options(c).filter(a=>a.call).length>1&&options(c).every(a=>!a.call||a.pic&&picture(a.pic));
  const plain=c=>options(c).filter(a=>a.call&&a.place!=='more'&&a.place!=='after'&&a.id!=='skip').length>1;   // 글로만 된 보기도 그림이 있는 보기와 똑같이 고르고 정한다
  const choosable=c=>options(c).map((a,i)=>({...a,i})).filter(a=>a.call&&a.place!=='more'&&a.place!=='after'&&a.id!=='skip');
  const picked=(acts,s)=>acts[s.pick]?s.pick:Math.max(0,acts.findIndex(a=>a.rec));
  /* 옆 창이 같은 시안을 크게 보일 때(넓은 화면의 검토 창): 보기들과 지금 고른 것, 고르기 */
  function choices(ref){
    const c=find(ref)?.card;if(!c||!drawn(c))return null;
    const acts=choosable(c);
    return {acts,on:picked(acts,see(ref)),pick(n){ see(ref).pick=n;view().redraw() }};
  }
  function chooser(c,s,b,off,no,keys=true,more=[],there=false){   // there: 같은 그림이 옆 창에 있어 여기서는 이름만
    const acts=choosable(c), on=picked(acts,s);
    if(!acts.length)return '';
    const look=drawn(c)&&!there?c.look||'side':'plain', each=look==='side'||look==='rows', img=a=>`<img alt="" src="${esc(picture(a.pic))}" loading="lazy">`;
    const big=a=>b('pic:'+a.i,ic('expand'),'tc-zoom',`aria-label="${esc(a.label)} 크게 보기" title="크게 보기"`);
    const words=(a,n)=>`<span><b><i>${n+1}</i>${esc(a.label)}${a.rec?'<em>추천</em>':''}</b>${a.sub?`<span>${esc(a.sub)}</span>`:''}</span>`;
    return `<div class="tc-opts as-${look}"><div role="radiogroup" aria-label="${esc(c.text)}" style="--n:${acts.length}">${acts.map((a,n)=>`<div class="tc-opt">${
      b('pick:'+n,(each?`<span class="tc-pic">${img(a)}</span>`:'')+words(a,n),'',`role="radio" aria-checked="${n===on}"${off}`)}${each?big(a):''}</div>`).join('')}</div>${
      look==='stage'?`<div class="tc-stage">${img(acts[on])}${big(acts[on])}</div>`:''}</div>${pair(no,b('act:'+acts[on].i,`${on+1}번으로 하기`,'tc-main',(keys?'data-tc-top':'')+off),more)}`;
  }
  /* 고르기를 말로 적은 것(프로젝트 대화). 물음, 추천 한 줄, 선택 */
  function told(x){
    const c=x.card, s=see(c.ref), ref=esc(c.ref), off=s.busy?' disabled':'';
    if(!options(c).length||c.form!=='choose'&&!c.picks||holding(c)||s.said)return html(x,{keys:true});
    const b=(act,body,cls='',more='')=>`<button type="button" class="${cls}" data-tc="${act}" data-focus="tc:${ref}:${act}" ${more}>${body}</button>`;
    const there=view().showsPick?.(x,true), best=options(c).findIndex(a=>a.rec), all=(c.show||[]).slice(0,3).map((m,i)=>({m,i,src:picture(m)})).filter(p=>p.src);
    return `<section class="tc tc-told" data-ref="${ref}" data-focus="tc:${ref}"><p class="tc-ask">${esc(c.text)}</p>
      ${best>=0?`<p>${best+1}번을 추천해요.${c.note?' '+esc(c.note):''}</p>`:c.note?`<p>${esc(c.note)}</p>`:''}
      ${all.length?`<div class="rc-tiles">${all.map(p=>b('show:'+p.i,`<img alt="" src="${esc(p.src)}" loading="lazy"><span>${esc(p.m.caption||p.m.title||p.m.name||'그림')}</span>`)).join('')}</div>`:''}
      ${c.picks&&c.close?chooser(c,s,b,off,b('close','넘어가기','tc-no',off),true,[b('say','다르게 말하기','',off)],there):chooser(c,s,b,off,b('say','다르게 말하기','tc-no',off),true,[],there)}</section>`;
  }
  /* 고르고 난 카드: 물음과 고른 것만 남는다. 프로젝트 대화와 스레드에서 같다 */
  const chosen=(q,pick)=>`<section class="tc tc-told tc-did">${q?`<p class="tc-ask">${esc(q)}</p>`:''}<div class="tc-chose"><b>${esc(pick)}</b>${ic('check')}</div></section>`;
  /* 마지막 확인: 할 일마다 우리말 한 줄과 그 아래 명령. 여럿이면 하나씩 뺄 수 있고, 뺀 것에 기대는 일도 함께 빠진다 */
  const carries=a=>a.call?.body?.allow===true;
  const opened=(c,s)=>s.open??(c.form==='last'&&c.open===true);   // 한 줄에 다 말하지 못한 카드는 펼친 채로 온다
  const cut=(c,s)=>(c.items||[]).filter(i=>s.skip?.has(i.id)).map(i=>i.id);
  function listed(c,s,b,off){
    const xs=c.items||[], many=xs.length>1;
    if(!many&&!xs[0]?.detail&&!c.chose?.length)return '';
    return xs.map((it,n)=>{
      const out=!!s.skip?.has(it.id);
      return `<div class="tc-item"${out?' data-out':''}><div><b>${esc(it.text)}</b>${it.line?`<span>${esc(it.line)}</span>`:''}</div>${many&&it.skip?b('cut:'+n,ic('check'),'',`role="switch" aria-checked="${!out}" aria-label="${esc(it.text)}"${off}`):''}${it.detail?`<code>${esc(it.detail)}</code>`:''}</div>`;
    }).join('')+(c.chose?.length?`<div class="tc-item"><div><b>이렇게 정했어요</b>${c.chose.map(t=>`<span>${esc(t)}</span>`).join('')}</div></div>`:'');
  }
  function toggle(c,s,n){
    const xs=c.items, skip=s.skip||=new Set(), out=!skip.has(xs[n].id), hit=new Set([xs[n].id]);
    for(let was=0;was!==hit.size;){   // 빼면 기대는 것까지, 되살리면 기댄 것까지
      was=hit.size;
      for(const it of xs)for(const need of it.needs||[])if(out?hit.has(need):hit.has(it.id))hit.add(out?it.id:need);
    }
    for(const id of hit)out?skip.add(id):skip.delete(id);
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
  /* 여러 장. Enter 는 맨 앞 카드 하나에만. 스레드 안(here)에서는 모두 허용 단추까지 한 묶음 */
  function cards(xs,{here=false,keys=false}={}){
    const first=keys&&xs.find(waits), body=xs.map(x=>html(x,{here,keys:x===first})).join('');
    return here&&body?`<div class="tc-here">${allOnce(xs)}${body}</div>`:body;
  }
  function allOnce(xs){
    const ids=xs.filter(x=>x.card.batch&&waits(x)).map(x=>askNo(x.card));
    return ids.length<2?'':`<button type="button" class="tc-all" data-tc="all" data-focus="tc:all" data-ids="${ids.join(',')}">모두 허용</button>`;
  }

  /* ---- 답하기 ---- */
  const SAID={'허용':'허용했어요','거절':'거절했어요','그만두기':'하지 않을게요','좋아요':'확인했어요','나중에':'나중에 할게요','만들기':'만들고 있어요','시작하기':'시작했어요','빌려주기':'이 일 동안 빌려줬어요'};
  /* 답한 카드는 그 자리에서 한 줄이 됐다가 사라진다. back 이 있으면(되돌리기, 이번만으로) 조금 더 둔다 */
  function say(x,text,label,back){
    const s=see(x.card.ref);
    s.said={x,text,label,back,n:Math.max(0,every().findIndex(y=>y.card.ref===x.card.ref)),end:Date.now()+(back?8000:2600)};
    beat();
  }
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
        const back=r?.undo, once=r?.once;
        if(call===c.close)view().tell(r?.say||said,call.undo&&(()=>undo(c,call.undo)));
        else if(once)kept(x,once);
        else say(x,r?.say||said,'되돌리기',back&&(()=>undo(c,back)));
        leave(c);if(id)finishAsks([id]);
      }
    }catch(e){
      const again=e?.status===409&&c.form==='last';   // 같은 번호로 새로 적은 카드가 올 수 있어 거두지 않고 다시 읽는다
      if(again)Object.assign(s,{skip:null,open:null,why:false});
      else if(e?.status===409){ leave(c);if(id)finishAsks([id]) }
      view().tell(again?'내용이 바뀌었거나 이미 답한 일이에요':e?.status===409?'이미 답한 일이에요':e?.plop&&e.message||'답이 갔는지 확인하지 못했어요. 다시 눌러 주세요');
    }
    s.busy=false;askPending.delete(id);
    settle();
  }
  /* 미루기는 한 번 누르면 끝난다. 다른 때로 바꾸기와 도로 놓기는 답한 뒤의 한 줄에 있다 */
  async function put(x,o){
    const {path,options}=x.card.later, s=see(x.card.ref), back={path,body:{until:null}};
    if(s.busy)return;
    s.busy=true;view().redraw();
    try{
      const r=refused(await post(path,{until:o.until},15000));
      leave(x.card);
      say(x,r?.say||'미뤘어요','바꾸기',el=>view().menu(el,[...options.filter(v=>v!==o).map(v=>[v.label,()=>put(x,v)]),['미루지 않기',()=>undo(x.card,back)]]));
    }catch(e){ view().tell(e?.plop&&e.message||'미루지 못했어요. 다시 눌러 주세요') }
    s.busy=false;settle();
  }
  const kept=(x,once)=>say(x,'허용했어요. 다음부터 묻지 않아요','이번만으로',async()=>{
    try{ say(x,refused(await post(once.path,once.body||{},15000)).say) }
    catch(e){ view().tell(e?.plop&&e.message||'바꾸지 못했어요. 다시 해 주세요') }
    view().redraw();
  });
  function settle(){ restUntil=Date.now()+REST;view().redraw();view().after() }
  async function undo(c,back){
    try{
      const r=refused(await post(back.path,back.body||{},15000));
      Object.assign(see(c.ref),{gone:0,said:null});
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
      if(s.said&&!s.busy&&s.said.end<=Date.now()){ s.said=null;over=true }
      live||=!!s.said;
      if(!s.hold)continue;
      if(s.hold.end>Date.now()||s.busy){
        live=true;
        each('[data-tc-left]',el=>{ if(el.dataset.tcLeft===ref&&el.textContent!==heldText(s.hold))el.textContent=heldText(s.hold) });
        continue;
      }
      const x=find(ref);
      const {once}=s.hold;
      s.past=s.hold.until;s.hold=null;over=true;
      if(x){ if(once)kept(x,once);leave(x.card) }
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
    if(what==='back')return void s.said?.back?.(el);   // 답한 카드는 서버의 목록에 더는 없다
    if(!x)return view().redraw();
    if(what==='open')view().open(x);
    if(what==='detail'){ s.open=!opened(c,s);view().redraw() }
    if(what==='cut'){ toggle(c,s,+i);view().redraw() }
    if(what==='say')return view().compose(x);   // 글로 답하면 서버가 이 물음의 답으로 받는다(choice.py 의 bind_capture)
    if(what==='pick'){
      /* 옆으로 넘기는 자리에서는 고른 것이 온전히 보이게 따라간다 */
      const host=el.getRootNode(), rail=()=>host.querySelector(`[data-ref="${CSS.escape(ref)}"] [role=radiogroup]`), at=rail()?.scrollLeft||0;
      s.pick=+i;view().redraw();
      const box=rail(), on=box?.querySelector('[aria-checked=true]')?.closest('.tc-opt');
      if(on&&box.scrollWidth>box.clientWidth+1){ box.scrollLeft=at;box.scrollTo({left:on.offsetLeft-box.offsetLeft-(box.clientWidth-on.offsetWidth)/2,behavior:matchMedia('(prefers-reduced-motion: reduce)').matches?'auto':'smooth'}) }
    }
    if(what==='close')send(x,c.close,'내 차례에서 뺐어요');
    if(what==='later')put(x,c.later.options[0]);
    if(what==='undo')cancel(c);
    if(what==='write')write(ref);
    if(what==='write-there')return c.form==='choose'?speak(ref):view().compose(x);   // 고르기의 다른 답은 카드에서 바로. 작성칸으로 보내면 물은 일이 답을 받고도 새 일이 또 생긴다
    if(what==='job')view().look(x,c.job);
    if(what==='look'){ const job=c.job||Number(/^job:(\d+)$/.exec(ref)?.[1]);job?view().look(x,job,c.open==='drafts'):view().open(x) }
    if(what==='show'){
      const m=c.show[i];
      const one=m=>({kind:'image',title:m.title||m.caption||x.title,name:m.save||m.name||'그림.png',src:safe(String(m.url))});
      if(m.kind==='image')viewOpen({...one(m),set:c.show.filter(m=>m.kind==='image').map(one)});
      else if(c.job)view().look(x,c.job);
    }
    if(what==='pic'){
      const one=({pic:m,label})=>({kind:m.kind==='page'?'html':m.kind,title:label,name:m.save||label+({page:'.html',pdf:'.pdf'}[m.kind]||'.png'),src:safe(String(m.url))});
      viewOpen({...one(options(c)[i]),set:options(c).filter(a=>a.pic).map(one)});
    }
    if(what==='act'){
      const a=options(c)[i];
      if(a?.open==='compose')return view().compose(x);
      if(a?.write)return speak(ref);
      if(!a?.call)return view().open(x);
      if(c.form==='last'&&carries(a))return send(x,a.call,'답을 보냈어요',{skip:cut(c,s)});
      send(x,a.call,SAID[a.label]||(c.form==='choose'?'골랐어요':'답을 보냈어요'));
    }
  }

  /* ---- 듣기 ---- */
  /* Enter 는 맨 앞 카드 하나에만, 위아래 화살표는 다음 카드로. 글을 쓰는 중이거나 단추에 가 있으면 듣지 않는다 */
  const seen=el=>el.getClientRects().length&&!el.closest('[inert]');
  function key(e,root){
    if(!root||e.metaKey||e.ctrlKey||e.altKey||e.shiftKey||e.isComposing||!/^(Enter|Arrow(Up|Down))$/.test(e.key))return false;
    const path=e.composedPath();
    if(path.some(n=>n.matches?.('input,textarea,select,[contenteditable=true]')||e.key==='Enter'&&n.matches?.('button,a[href],summary,[role=button]')))return false;
    if(e.key.startsWith('Arrow')){
      const from=path.find(n=>n.matches?.('.tc')), all=[...root.querySelectorAll('.tc')].filter(seen), to=from&&all[all.indexOf(from)+(e.key==='ArrowDown'?1:-1)];
      if(to)reach(to,'nearest');
      return !!from;
    }
    if(e.repeat)return false;
    const b=[...root.querySelectorAll('[data-tc-top]')].find(seen);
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
  function speak(ref){   // 카드에 쓰는 한 줄을 연다
    see(ref).why=true;view().redraw();
    setTimeout(()=>each('[data-in]',el=>{ if(refOf(el)===ref&&el.getClientRects().length)el.focus() }),30);
  }
  const refOf=el=>/^turn:(.+)$/.exec(el.dataset?.in||'')?.[1];
  function listen(root){
    if(!roots.size)setInterval(()=>each('[data-tc-until]',el=>{ const t=remain(+el.dataset.tcUntil);if(el.textContent!==t)el.textContent=t }),20000);
    roots.add(root);
    let hold=0, skip=false, deny=null;
    const lift=()=>{ clearTimeout(hold);deny=null };
    const why=()=>{
      const {ref}=deny;
      lift();skip=true;speak(ref);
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
  return {narrow,list,count,every,next,pair,cards,told,chosen,allOnce,write,key,show,find,asks,listen,view,safe,refused,choices,join:v=>{ wide=v }};
})();
