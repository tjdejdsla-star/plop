/* 내 차례 카드. 홈, 스레드, 내 차례, 휴대폰 폭이 모두 이 한 장을 그리고 그 자리에서 답한다.
   무엇을 묻고 무엇을 누를 수 있는지는 서버(turncard.py)가 정한다. 여기서는 그리고, 보내고, 되돌린다.
   화면마다 다른 것(다시 그리기, 알림, 스레드 열기)은 넓은 화면이 join 으로 준다. 결과 카드(resultcard.js)도 그것을 같이 쓴다. */
const turnCard=(()=>{
  const GONE=12000;       // 답한 카드가 이만큼 지나도 그대로 오면 답이 닿지 않은 것이라 다시 보인다
  const REST=600;         // 답한 뒤 이 동안은 자판을 받지 않는다(이어 누르다 다음 카드까지 답하지 않게)
  const LONG=480;         // 거절을 이만큼 누르고 있으면 까닭을 묻는다
  const at=new Map();     // 카드(ref)마다 이 화면에서 한 것: busy 보내는 중, hold 5초 안에 취소, gone 답한 때, said 답한 뒤의 한 줄, open 펼침, why 거절하는 까닭 쓰기, text 쓰던 글
  const roots=new Set();
  // 제목 칸의 실제 폭(cqi)을 따르므로 옆 창을 열거나 닫아도 다시 그릴 필요가 없다.
  let ruler;
  function heading(value){
    const raw=String(value??'');
    const text=globalThis.plopT?.(raw)??raw;
    if(!text||text.length>64||text.includes('\n'))return esc(text);
    ruler??=document.createElement('canvas').getContext('2d');
    if(!ruler)return esc(text);
    ruler.font='640 100px "Pretendard Variable",Pretendard,-apple-system,BlinkMacSystemFont,"Apple SD Gothic Neo","Malgun Gothic",sans-serif';
    const width=Math.max(1,ruler.measureText(text).width-2*text.length);
    const groups=[];
    let last='';
    for(const word of text.split(' ')){
      if(groups.length && word && (/^(한|두|세|네|몇|각|이|그|저|할|볼|쓸|될|수|a|the|an|of|to|\d+)$/i.test(last)
        || /^(?:수$|개$|장$|때$|번$|것$|있어|없어|에서$|에$|을$|를$|도$|은$|는$|방법[은을이도]?$)/.test(word))){
        groups[groups.length-1]+=' '+word;
      } else groups.push(word);
      last=word;
    }
    const parts=groups.map(s=>s.includes(' ')?`<span>${esc(s)}</span>`:esc(s)).join(' ');
    // 글꼴별 반올림 여유를 둬서 한 줄이 창을 넓힐 때 다시 두 줄이 되지 않게 한다.
    return `<span class="tc-title" style="--fit:${(9600/width).toFixed(4)}cqi">${parts}</span>`;
  }
  let wide=null, restUntil=0, beating=0;
  const see=ref=>{ if(!at.has(ref))at.set(ref,{}); return at.get(ref) };
  // 새로 만든 A안도 같은 이름과 주소로 올 수 있다. 시안 판이 바뀌면 선택과 보낸 표시를 이어받지 않는다.
  function draftRound(c){
    if(c?.kind!=='pick'||!/^job:\d+$/.test(c.ref))return;
    const call=(c.picks?.[0]||c.acts?.[0])?.call, round=call?.body?.round;
    if(call?.path==='/jobs/'+c.ref.slice(4)+'/pick'&&Number.isSafeInteger(round)&&round>0)return round;
  }
  const sign=c=>JSON.stringify([c.kind,c.text,c.line,draftRound(c),(c.acts||[]).map(a=>[a.id,a.label]),c.picks?.map(a=>[a.id,a.label,a.pic?.url,a.call?.body?.key])]);
  const askNo=c=>c.kind==='missed'?0:Number(/^ask:([1-9]\d*)$/.exec(c.ref)?.[1])||0;

  /* ---- 화면마다 다른 것 ---- */
  const narrow={
    threads:()=>pendingRows(),
    thread:id=>findT(id)[1]?.raw,
    redraw:()=>render(false),
    tell:(text,undo)=>wToast(text,undo&&'되돌리기',undo,undo?7000:0),
    // 답을 고른 직후에는 바깥 목록뿐 아니라 열린 대화의 선택 기록도 바로 읽는다.
    after(){
      if(SW.cur?.v==='th')thLoad(true);
      if(S.on&&S.page==='projects'&&!S.stack.length&&S.sel.projects?.startsWith('room:'))roomLoad(S.sel.projects.slice(5),true);
      ibLoad();SW.cardsAt=0;cardsLoad(true);
    },
    readThreads(){ ibLoad(true); return cardsLoad(true,true) },
    open:x=>openThread(x.id),
    look:(x,job)=>openJobResult(job),
    compose(x){
      if(!S.stack.some(d=>d.t==='thread'&&d.id===x.id))push({t:'thread',id:x.id});
      setTimeout(()=>$(`#mn [data-in="th:${x.id}"]`)?.focus(),420);
    },
    /* 결과 카드: 대화를 다시 그리기, 다시 읽기, 그 일을 옆 창에서 보기(넓은 화면만), 하는 중인 일, 바뀐 코드, … 메뉴 */
    log(){ thRender(false,true);if(DN.id!=null)doneFill(DN.id);renderMain() },
    reload(){ doneAgain();narrow.after() },
    own:()=>false,
    job:it=>openJob({id:it.job,title:it.t,status:'running'}),
    changes:id=>push({t:'diff',id}),
    menu(el,rows){ const r=el.getBoundingClientRect();ctxAt(rows.map(([label,go,on])=>go?[label,go,on?'on':'']:[label,null,'cap']),Math.max(r.right-200,edge(el)),r.bottom+4) }
  };
  const edge=el=>el.closest('.tc')?.getBoundingClientRect().left||0;   // 메뉴가 카드 왼쪽으로 삐져나가지 않는 자리
  const view=()=>wide?.on()?wide:narrow;

  /* ---- 카드 모으기 ---- */
  const forThread=t=>({id:+t.id,job:+t.job||0,title:t.title,project:t.project,engine:t.engine||t.now_ai||t.ai?.[0],
    card:t.need||{kind:'see',ref:'thread:'+t.id,text:t.sub||'확인이 필요해요',acts:[]}});
  function forAsk(a,threads){
    const t=a.thread&&(threads.find(t=>+t.id===a.thread)||view().thread(a.thread)), call=allow=>({path:'/ask/'+a.id,body:{allow}});
    return {...t?forThread(t):{id:+a.thread||0,job:+(a.job?.id??a.job)||0,title:a.job?.title||a.from||'확인'},card:a.card||{kind:'ask',ref:'ask:'+a.id,text:a.title||'확인',line:a.say||a.what,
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
    for(const {card} of rows){
      const s=at.get(card.ref);
      if(s?.said&&draftRound(card)>draftRound(s.said.x.card))s.said=null;
    }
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
  // 정기 갱신 사이에도 남은 시간 표시가 바뀌는 순간에 맞춘다. 여러 화면에서 타이머 하나만 쓴다.
  let wakeAt=Infinity, wakeTimer;
  function remain(until){
    const now=Date.now(), end=until*1000, left=end-now;
    if(left<=0)return '만료됐어요';
    const unit=left<7200000?60000:3600000, n=Math.floor(left/unit);
    // 정확히 60초면 아직 1분 남음. 만료는 종료 시각부터다.
    const next=n?Math.floor(end-n*unit)+1:Math.ceil(end);
    if(next<wakeAt){
      clearTimeout(wakeTimer);
      wakeAt=next;
      wakeTimer=setTimeout(refreshTimes,next-now);
    }
    return !n?'곧 만료돼요':unit===60000?n+'분 남음':n+'시간 남음';
  }
  function refreshTimes(){
    clearTimeout(wakeTimer);
    wakeAt=Infinity;
    each('[data-tc-until]',el=>{
      const text=remain(+el.dataset.tcUntil);
      if(el.textContent!==text)el.textContent=text;
    });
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
  const picture=m=>safe(String(m.thumb||m.kind==='image'&&m.url||m.kind==='pair'&&m.after||''));
  /* 단추는 둘. 나아가는 것이 오른쪽 검정, 거절·미루기가 왼쪽. 나머지는 아래 작은 글로 */
  const pair=(no,go,more=[])=>(no||go?`<div class="tc-acts">${no}${go}</div>`:'')+(more.length?`<div class="tc-small">${more.join('')}</div>`:'');
  // 서버가 대조한 일부만 보여 준다. 명령에서 파일이나 수신인을 추측하지 않는다.
  function impact(v){
    if(!v)return '';
    const row=(k,t,plain=false)=>t?`<dt>${esc(k)}</dt><dd${plain?' data-i18n-keep':''}>${esc(t)}</dd>`:'';
    const target=v.changed>0?'달라진 곳':v.total>1?'반영 예시':'반영 위치';
    const fields=row(target,v.target,true)+row('변경 전',v.before,true)+row('변경 후',v.after,true)
      +row('확인 필요',v.unchecked)+row('되돌리기',v.undo);
    return fields?' <dl class="tc-impact">'+fields+'</dl>':'';
  }
  function html(x,{here=false,keys=false}={}){
    const c=x.card, s=see(c.ref), hold=holding(c), ref=esc(c.ref), off=s.busy?' disabled':'';
    const b=(act,body,cls='',more='')=>`<button type="button" class="${cls}" data-tc="${act}" data-focus="tc:${ref}:${act}" ${more}>${body}</button>`;
    const line1=(text,btn,more='')=>`<section class="tc${here?' flat':''} tc-held" data-ref="${ref}" data-focus="tc:${ref}">${ic('check')}<span role="status"${more}>${esc(text)}</span>${btn}</section>`;
    if(hold)return line1(heldText(hold),b('undo','취소'),` data-tc-left="${ref}"`);
    if(s.said)return line1(s.said.text,s.said.back?b('back',s.said.label,'',off):'');
    const linked=x.id>0||x.job>0;
    const who=here?'':!linked?`<span class="tc-who"><span>${esc(x.title)}</span></span>`:
      b('open',`<span>${esc(x.title)}</span>`,'tc-who',`aria-label="${esc(x.title)} 열기" title="${esc([x.project,x.title].filter(Boolean).join(' · '))}"`);
    const now=c.form==='last'?JSON.stringify(c.items):'';
    if(s.items!==now)Object.assign(s,{items:now,skip:null,raw:null});   // 담긴 것이 바뀌면 처음부터 다시 고른다
    const none=c.form==='last'&&c.items?.length&&cut(c,s).length===c.items.length;   // 다 뺐으면 할 것이 없다
    const act=(a,cls,body=esc(a.label))=>b('act:'+a.i,body,cls,`${cls==='tc-main'&&keys&&!c.release_review?'data-tc-top':''}${a.press?` title="${esc(a.press)}"`:''}${none&&carries(a)?' disabled':off}`);
    const choose=c.form==='choose', acts=(c.acts||[]).map((a,i)=>({...a,i,on:a.call||a.open})).filter((a,i,all)=>a.place!=='after'&&!(a.id==='skip'&&c.close&&all.length>2));
    const [main,no,...rest]=acts.filter(a=>a.place!=='more'), more=[...choose?[]:rest,...acts.filter(a=>a.on&&a.place==='more')].map(a=>act(a,''));
    /* 할 것이 하나뿐이면 왼쪽은 내 차례에서 빼기다. 휴대폰 앱만 할 수 있는 것은 단추 대신 그렇게 적는다 */
    const skip=c.close?b('close','넘어가기','tc-no',off):'', left=no?act(no,'tc-no'):skip;
    const go=!main?b('look',c.open==='drafts'?'시안 보기':'열기','tc-main',keys?'data-tc-top':''):main.on?act(main,'tc-main'):'<small>아이폰에서 할 수 있어요</small>';
    // 다른 답을 적는 동안에도 선택 상태와 확정 단추는 그대로 둔다.
    const pics=(!s.why||choose)&&(drawn(c)||choose&&plain(c));
    const last=c.form==='last', many=last&&c.items?.length>1;
    // 한 통의 마지막 확인은 메일 항목 안에만 조각이 남아 있어도 같은 카드로 보인다.
    const item=last&&!many&&!c.release_review&&c.items?.[0]?.parts;
    const parts=c.parts?.length?c.parts:item?.length&&plopParts.isMail(item)?item:null;
    const phone=c.kind==='phone'&&!!parts, text=c.line||c.note, detail=many?'':last?sole(c,parts):phone?'':c.html||esc(c.detail||''), folds=!last&&!!parts&&plopParts.folds(parts), url=c.where?.url&&safe(String(c.where.url)), apart=!last&&x.id&&c.write&&!s.why;   // 스레드의 카드는 작성칸에 쓴다
    const fold=detail?b('detail',(folds?opened(c,s)?'접기':'모두 보기':(c.detail_label||'명령')+(opened(c,s)?' 접기':' 보기'))+ic('chev'),'',`aria-expanded="${opened(c,s)}"`):'';
    /* 누가 받고 무엇이 나가는지는 조각으로 온다(parts.js). 아이폰 동작은 글까지 조각에 다 담겨 온다. 조각이 없는 카드와 옛 카드는 한 문단 */
    const says=parts?plopParts.card(parts,{grave:c.grave,detail:last||phone?'':c.detail,open:opened(c,s),fold}):text&&text!==c.text?`<p${c.grave?' class="tc-grave"':''}>${esc(text)}</p>`:'';
    const links=(folds?'':fold)+
      (url?`<a href="${esc(url)}" target="_blank" rel="noopener noreferrer">${esc(c.where.label||'열기')}</a>`:'')+(c.job&&c.kind!=='ask'&&!here&&main?b('job','결과 보기'):'');
    const single=c.picks?.length===1, whole=c.release_review||single;   // 하나뿐인 시안은 보고 정하게 온전히 보인다. 스레드에서는 바로 위 결과에 크게 있다
    const shots=(single&&here?[]:c.show||[]).slice(0,3).map((m,i)=>picture(m)?b('show:'+i,`<img alt="" src="${esc(picture(m))}" loading="lazy">${whole?`<span class="tc-zoom" aria-hidden="true">${ic('expand')}</span>`:''}`,'',`aria-label="${esc([m.caption||m.title||m.name,'크게 보기'].filter(Boolean).join(' '))}"`):'').join('');
    // 고르기는 필수 여부와 무관하게 서버가 제공한 같은 물음의 쓰기 경로를 쓴다.
    if(apart&&(!here||choose))more.push(b('write-there',esc(c.write.hint||'쓰기')));
    const inline=here&&choose&&pics&&c.write&&!comparing(c);
    const tail=(apart||last&&!s.why?'':writing(c,s,b,off))+(choose||pics||!main&&c.write?pair('','',more):pair(left,go,more));
    const picks=pics?chooser(c,s,b,off,c.picks?skip:'',keys,[],view().showsPick?.(x),inline?tail:''):choose?`<div class="tc-pick" role="group">${[main,no,...rest].filter(Boolean).sort((a,b)=>!!b.rec-!!a.rec).map(a=>act(a,a.rec?'tc-main':'tc-no',`<b>${esc(a.label)}</b>${a.sub?`<span>${esc(a.sub)}</span>`:''}`)).join('')}</div>`:'';
    const deadline=c.until&&Number.isFinite(+c.until)?`<small data-tc-until="${+c.until}">${remain(c.until)}</small>`:'';
    const tools=`${deadline}${c.later?.options?.length?b('later',ic('clock'),'tc-x tc-later',`aria-label="${esc(c.later.options[0].label)}에 다시 보기" title="${esc(c.later.options[0].label)}에 다시 보기"`+off):''}${c.close&&(no||choose||!c.acts?.length&&c.write)?b('close',ic('x'),'tc-x','aria-label="내 차례에서 빼기" title="내 차례에서 빼기"'+off):''}`;
    /* 스레드 안에서는 상자와 이름 줄 없이 물음부터. 어느 스레드인지와 내 차례 표시는 화면 머리에 있다 */
    const scope=comparing(c)&&choosable(c).some(a=>draftScreen(a.pic,false).mode)?draftScope(b,s.question===sign(c)&&s.whole):'';
    const ask=`<h4${String(c.text).length>64||comparing(c)?' class="long"':''}>${here&&!comparing(c)?heading(c.text):esc(c.text)}</h4>`, head=here?`<div class="tc-q">${ask}${scope}${tools}</div>`:`<div class="tc-head">${who}${tools}</div>
      ${ask}${scope}`;
    return `<section class="tc${here?' flat':''}"${!here&&linked&&!s.busy&&!s.why?' data-tc-body':''} data-ref="${ref}" data-focus="tc:${ref}">${head}${says}${impact(c.impact)}${c.clash?.text?`<p class="tc-clash">${esc(c.clash.text)}${c.clash.sub?`<small>${esc(c.clash.sub)}</small>`:''}</p>`:''}
      ${last&&c.self?.length?`<p class="tc-self"><b>직접 해 주세요</b>${c.self.map(t=>`<span>${esc(t)}</span>`).join('')}</p>`:''}
      ${shots?`<div class="tc-shots${whole?' tc-review':''}">${shots}</div>`:''}${links?`<div class="tc-links">${links}</div>`:''}
      ${many?`<div class="tc-list"${here?'':' tabindex="0"'}>${listed(c,s,b,off)}</div>`:''}
      ${detail&&!folds&&opened(c,s)?`<div class="tc-more${c.html||last?'':' tc-code'}" tabindex="0">${detail}</div>`:''}
      ${picks}${inline?'':tail}</section>`;
  }
  /* 고르기. 줄을 누르면 골라지고 밝은 단추 하나로 정한다. 처음에는 추천한 것이 골라져 있다. 보기마다 그림이 있으면 이름과 설명과 그 그림이 한 덩이다.
     놓는 모양은 서버가 그림의 비율과 설명 길이로 정한다(choice.look_of): side 나란히, rows 줄마다, stage 크게 하나 */
  const options=c=>c.acts?.length?c.acts:c.picks||[];   // 시안 고르기의 보기는 picks 로 온다
  const drawn=c=>options(c).filter(a=>a.call).length>1&&options(c).every(a=>!a.call||a.pic&&picture(a.pic));
  const plain=c=>options(c).filter(a=>a.call&&a.place!=='more'&&a.place!=='after'&&a.id!=='skip').length>1;   // 글로만 된 보기도 그림이 있는 보기와 똑같이 고르고 정한다
  const choosable=c=>options(c).map((a,i)=>({...a,i})).filter(a=>a.call&&a.place!=='more'&&a.place!=='after'&&a.id!=='skip');
  const picked=(acts,s)=>acts[s.pick]?s.pick:Math.max(0,acts.findIndex(a=>a.rec));
  const comparing=c=>c?.kind==='pick'&&c.form!=='choose'&&/^job:\d+$/.test(c.ref)&&!c.acts?.length&&c.picks?.length>1&&drawn(c)&&choosable(c).length===c.picks.length;
  const editable=c=>comparing(c)&&c.picks.every(a=>a.call?.path==='/jobs/'+c.ref.slice(4)+'/pick'&&typeof a.call.body?.key==='string');
  // 넘겨 본 위치, 추천, 사용자가 직접 고른 번호를 구분한다.
  const selectedDraft=(acts,s)=>Number.isInteger(s.pick)&&acts[s.pick]?s.pick:-1;
  function draftActions(c,b,off,no,act,on,more){
    const primary=act?b('act:'+act.i,`${on+1}번으로 하기`,'tc-main',off):b('unselected','시안을 골라 주세요','tc-main','disabled');
    const small=editable(c)?`<div class="tc-draft-extras">${b('note',ic('note')+`<span>${see(c.ref).notes?.[on]?'이어서 쓰기':'덧붙일 말'}</span>`,'',act?off:'disabled')}${b('again',ic('loop')+'다시 만들기','',off)}</div>`:'';
    return `<div class="tc-draft-actions">${small}${pair(no,primary,more)}</div>`;
  }
  /* 답장과 시안별 메모는 다른 칸이다. 원래 답장은 그대로 두고, 편집하는 동안만 그 앞에 새 칸을 둔다.
     새 소식이 와도 같은 질문이면 쓰던 칸과 한글 조합을 유지한다. 다른 대화로 넘어가면 닫는다. */
  let editor=null;
  const renewing=ref=>editor?.ref===ref&&editor.again;
  function closeEditor(focus=false){
    if(!editor)return;
    const {observer,card,form,again}=editor;
    editor=null;
    observer.disconnect();
    form.remove();
    card.classList.remove('tc-editing','tc-renewing');
    if(card.isConnected&&card.querySelector('.tc-drafts'))alignDraft(card.dataset.ref);
    if(focus)card.querySelector(again?'[data-tc=again]':'[data-tc=note]')?.focus({preventScroll:true});
  }
  function draftLength(){
    const {field,form,ref}=editor;
    const long=Array.from(field.value).length>600;
    form.querySelector('small').hidden=!long;
    field.setAttribute('aria-invalid',String(long));
    form.querySelector('.tc-main').disabled=long||!!see(ref).busy;
    return long;
  }
  function syncEditor(){
    if(!editor)return;
    const {host,root,selector,form,ref,again,field,signal}=editor;
    const c=find(ref)?.card,s=see(ref);
    const match=`.tc[data-ref="${CSS.escape(ref)}"]:has(>.tc-drafts)`;
    const card=host.matches(match)?host:host.querySelector(match);
    const entry=selector?host.querySelector(selector):card?.querySelector('.tc-draft-actions');
    if(!host.isConnected||host.matches('[data-gone]')||!card||!entry||root!==host.getRootNode()||!editable(c)||sign(c)!==signal||s.said||s.gone){
      closeEditor();return;
    }
    editor.card=card;
    card.classList.add('tc-editing');
    card.classList.toggle('tc-renewing',again);
    if(again)for(const b of card.querySelectorAll('.tc-drafts [role=radio]')){
      b.setAttribute('aria-checked','false');b.setAttribute('aria-disabled','true');
    }
    if(form.nextElementSibling!==entry)entry.before(form);
    const n=again?-1:selectedDraft(c.picks,s);
    if(!again&&n<0)return closeEditor();
    if(editor.n!==n){
      editor.n=n;
      form.querySelector('h4').innerHTML=again?ic('loop')+(c.grouped?'모든 주제 다시 만들기':`시안 ${c.picks.length}개 모두 다시 만들기`):`<i>${n+1}.</i> ${esc(c.picks[n].label)}`;
      form.querySelector('.tc-main').textContent=again?'다시 만들기':`${n+1}번으로 하기`;
      field.value=(again?s.request:s.notes?.[n])||'';
    }
    field.readOnly=!!s.busy;
    form.querySelector('.tc-no').disabled=!!s.busy;
    draftLength();
  }
  function openEditor(el,c,again){
    closeEditor();
    const card=el.closest('.tc'),ref=c.ref;
    const host=card.closest('#chat,#beside,#mn .pane,.wd-rm')||card;
    const selector=host.id==='chat'?'#composer':host.id==='beside'?'#beside-dock':host===card||host.matches('.wd-rm')?'':'.ft .comp';
    const hint=again?'바꿀 점이 있다면 적어 주세요':'이 시안에 덧붙일 말';
    const form=document.createElement('section');
    form.className='tc tc-editor';
    form.setAttribute('aria-label',again?'다시 만들기':'덧붙일 말');
    form.innerHTML=`<h4 aria-live="polite"></h4><textarea rows="2" data-draft="${again?'request':'note'}" data-focus="tc:${esc(ref)}:draft" aria-label="${hint}" placeholder="${hint}"></textarea><small role="status" hidden>600자 안으로 적어 주세요</small>
      <div class="tc-acts"><button type="button" data-tc="cancel-draft" class="tc-no">취소</button><button type="button" data-tc="confirm-draft" class="tc-main"></button></div>`;
    const field=form.querySelector('textarea'),observer=new MutationObserver(syncEditor);
    editor={host,root:host.getRootNode(),selector,card,form,field,ref,again,signal:sign(c),observer};
    syncEditor();
    if(!editor)return;
    observer.observe(host.closest('#mn')||host,{childList:true,subtree:true});
    field.focus({preventScroll:true});
    field.setSelectionRange(field.value.length,field.value.length);
    const log=card.closest('#log,#beside-body,.bd');
    if(log&&card.getBoundingClientRect().bottom>log.getBoundingClientRect().bottom-12)
      log.scrollTop+=card.getBoundingClientRect().bottom-log.getBoundingClientRect().bottom+12;
  }
  function finishEditor(el,confirm){
    if(!editor||!editor.form.contains(el))return;
    const {ref,n,again,field,signal}=editor,s=see(ref),x=find(ref),c=x?.card;
    if(s.busy)return;
    if(!confirm)return closeEditor(true);
    if(!editable(c)||signal!==sign(c)||s.gone||s.said)return closeEditor();
    if(draftLength())return;
    if(!again&&n!==selectedDraft(c.picks,s))return syncEditor();
    const note=field.value.trim(),call=again?{path:c.picks[0].call.path,body:{again:true}}:c.picks[n].call;
    if(again&&draftRound(c))call.body.round=draftRound(c);
    return send(x,call,again?'시안을 새로 만들어요':`${n+1}번으로 이어서 만들어요`,note?{note}:{});
  }
  /* 옆 창이 같은 시안을 크게 보일 때(넓은 화면의 검토 창): 보기들과 지금 고른 것, 고르기 */
  function choices(ref){
    const c=find(ref)?.card;if(!c||!drawn(c))return null;
    const acts=choosable(c);
    return {acts,on:picked(acts,see(ref)),pick(n){ see(ref).pick=n;view().redraw() }};
  }
  // 스레드와 프로젝트의 같은 질문만 맞춘다. 다른 창을 다시 그리거나 여는 동작은 없다.
  function alignDraft(ref,{focus,animate=false}={}){
    const c=find(ref)?.card,s=see(ref);
    if(!comparing(c)||s.busy||s.said)return;
    const acts=choosable(c),n=selectedDraft(acts,s);
    if(editor?.ref===ref)syncEditor();
    each(`.tc[data-ref="${CSS.escape(ref)}"] .tc-drafts [role=radiogroup]`,rail=>{
      const buttons=rail.querySelectorAll('[role=radio]'),selected=buttons[n];
      if(buttons.length!==acts.length)return;
      if(rail.closest('.tc-renewing'))return;
      buttons.forEach((b,i)=>{b.setAttribute('aria-checked',i===n);b.removeAttribute('aria-disabled');b.tabIndex=i===Math.max(0,n)?0:-1});
      const note=rail.closest('.tc').querySelector('[data-tc=note] span');
      if(note){
        note.textContent=selected&&s.notes?.[n]?'이어서 쓰기':'덧붙일 말';
        note.closest('button').disabled=!selected;
      }
      const confirm=rail.closest('.tc').querySelector('.tc-draft-actions .tc-main');
      if(confirm){
        confirm.disabled=!selected;
        confirm.dataset.tc=selected?'act:'+acts[n].i:'unselected';
        confirm.dataset.focus=`tc:${ref}:${selected?'act:'+acts[n].i:'unselected'}`;
        confirm.textContent=selected?`${n+1}번으로 하기`:'시안을 골라 주세요';
      }
      if(!selected)return;
      if(rail===focus)selected.focus({preventScroll:true});
      if(!rail.clientWidth||rail.scrollWidth<=rail.clientWidth+1)return;
      const box=rail.getBoundingClientRect(),tile=selected.getBoundingClientRect();
      const left=rail.scrollLeft+tile.left-box.left-(box.width-tile.width)/2;
      rail.scrollTo({left,behavior:animate&&!matchMedia('(prefers-reduced-motion: reduce)').matches?'smooth':'instant'});
    });
  }
  // 작은 그림 띠와 가로 스크롤은 위치만 바꾼다. 전달할 번호는 시안 본문을 탭한 때에만 정한다.
  function draftStrip(acts,s,b,c){
    return '<div class="tc-strip" role="group" aria-label="시안 둘러보기">'+acts.map((a,n)=>{
      const {mode,src}=draftScreen(a.pic,s.whole,draftRound(c));
      return b('browse:'+n,'<img alt="" loading="lazy" draggable="false" src="'+esc(src)+'"'+(mode?' data-draft-screen="'+mode+'"':'')+'>','',
       'aria-label="'+(n+1)+'번 '+esc(a.label)+' 보기" aria-current="'+((s.page??0)===n)+'"');
    }).join('')+'</div>';
  }
  function browseDraft(rail,n,animate=true){
    const cell=rail.children[n];
    if(!cell||rail.scrollWidth<=rail.clientWidth+1)return;
    const frame=rail.getBoundingClientRect(),rect=cell.getBoundingClientRect();
    const left=rail.scrollLeft+rect.left-frame.left-(frame.width-rect.width)/2;
    rail.scrollTo({left,behavior:animate&&!matchMedia('(prefers-reduced-motion: reduce)').matches?'smooth':'instant'});
  }
  // 손을 댄 동안과 손을 뗀 뒤 스크롤이 멈출 때까지 같은 시안 칸을 바꾸지 않는다.
  let swipe=null;
  function deferDraft(container){
    if(!swipe||!container.contains(swipe.rail))return false;
    swipe.pending=true;
    return true;
  }
  function startDraft(e){
    const rail=e.target.closest?.('.tc-drafts [role=radiogroup],.tc-drafts .tc-strip');
    if(!rail||rail.scrollWidth<=rail.clientWidth+1||e.touches.length!==1)return;
    swipe?.finish();
    const controller=new AbortController(), opts={passive:true,signal:controller.signal};
    let down=true, moved=false, timer;
    const current=swipe={rail,finish};
    function finish(){
      clearTimeout(timer);
      controller.abort();
      swipe=null;
      if(rail.matches('[role=radiogroup]'))trackDraft(rail);
      if(current.pending)requestAnimationFrame(()=>view().redraw());
    }
    function settle(){
      clearTimeout(timer);
      if(!down)timer=setTimeout(finish,160); // scrollend가 없는 환경
    }
    function lift(){down=false;if(moved)settle();else finish()}
    rail.addEventListener('scroll',()=>{moved=true;settle()},opts);
    rail.addEventListener('scrollend',()=>{if(!down)finish()},opts);
    rail.addEventListener('touchend',lift,opts);
    rail.addEventListener('touchcancel',lift,opts);
    window.addEventListener('blur',finish,opts);
  }
  function trackDraft(rail){
    if(!rail.isConnected||!rail.clientWidth||rail.scrollWidth<=rail.clientWidth+1)return;
    const strip=rail.nextElementSibling;
    if(!strip?.classList.contains('tc-strip'))return;
    const edge=rail.getBoundingClientRect(),mid=edge.left+edge.width/2;
    let page=0,distance=Infinity;
    for(let i=0;i<rail.children.length;i++){
      const box=rail.children[i].getBoundingClientRect(),d=Math.abs((box.left+box.right)/2-mid);
      if(d<distance){page=i;distance=d}
    }
    const current=strip.children[page];
    if(!current)return;
    see(rail.closest('.tc').dataset.ref).page=page;
    if(current.getAttribute('aria-current')!=='true'){
      strip.querySelector('[aria-current=true]')?.setAttribute('aria-current','false');
      current.setAttribute('aria-current','true');
    }
    if(strip.clientWidth>0&&strip.scrollWidth>strip.clientWidth){
      const r=current.getBoundingClientRect(),parent=strip.getBoundingClientRect();
      if(r.left<parent.left||r.right>parent.right)strip.scrollLeft+=(r.left-parent.left)+(r.width-parent.width)/2;
    }
  }
  function draftScreen(p,whole,round){
    const page=p?.kind==='page'&&/^\/jobs\/\d+\/draft\/[a-zA-Z]\w*\/thumb$/.test(p.thumb);
    const variant=!!(page&&p.focus===true);
    const mode=variant?(whole?'whole':'focus'):'';
    const query=variant?'?'+mode+'=1'+(round?'&v='+round:''):'';
    return {mode,src:picture(p||{})+query,fit:page&&!variant};
  }
  function draftScope(b,whole=false){
    const tab=(value,text,path)=>b('scope:'+Number(value),`<svg aria-hidden="true" viewBox="0 0 24 24"><path d="${path}"/></svg>${text}`,'',`aria-pressed="${!!whole===value}"`);
    return '<div class="tc-scope" role="group" aria-label="미리보기 범위">'+
      tab(false,'핵심만','M3 8V3h5m8 0h5v5M3 16v5h5m8 0h5v-5M8 9h8v6H8Z')+
      tab(true,'전체 화면','M7 2h10q2 0 2 2v16q0 2-2 2H7q-2 0-2-2V4q0-2 2-2M11 19h2')+'</div>';
  }
  function chooser(c,s,b,off,no,keys=true,more=[],there=false,tail=''){   // there: 같은 그림이 옆 창에 있어 여기서는 이름만
    const draft=comparing(c);
    if(draft&&s.question!==sign(c))Object.assign(s,{question:sign(c),whole:false,marks:[],page:0,pick:null,notes:[],request:''});
    const acts=choosable(c), on=draft?selectedDraft(acts,s):picked(acts,s);
    if(!acts.length)return '';
    const look=draft?'side':drawn(c)&&!there?c.look||'side':'plain', withPicture=look==='side'||look==='rows';
    // 같은 질문의 선택지는 모두 같은 윤곽이다. 긴 제목이나 선택·추천 여부로 바뀌지 않는다.
    const choice=look==='plain'&&!acts.some(a=>String(a.sub||'').trim())?' tc-short':'';
    const img=a=>{
      if(!draft)return `<img alt="" src="${esc(picture(a.pic))}" loading="lazy">`;
      const {mode,src,fit}=draftScreen(a.pic,s.whole,draftRound(c));
      return `<img alt="" src="${esc(src)}" ${mode?'data-draft-screen="'+mode+'"':fit?'data-draft-thumb':''} loading="lazy">`;
    };
    const big=a=>{
      const rule=mediaCommand(a.pic);
      return b('pic:'+a.i,draft||rule.page?mediaSymbol(a.pic):ic('expand'),'tc-zoom',
        `aria-label="${esc(a.label)} ${draft||rule.page?rule.text:'크게 보기'}" title="${rule.text}"`);
    };
    // 책갈피는 비교 중 남겨 두는 표시다. 선택 번호, 답 전송과 서로 독립적이다.
    const bookmark=(a,n)=>b('mark:'+n,
      '<svg aria-hidden="true" viewBox="0 0 24 24"><path d="M6 5a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v16l-6-4-6 4Z"/></svg>',
      'tc-bookmark',`aria-label="${esc(a.label)} 책갈피" title="책갈피" aria-pressed="${!!s.marks?.[n]}"`);
    const words=(a,n)=>`<span><b>${draft?`<span class="tc-number">${n+1}.</span> `:`<i>${n+1}</i>`}${esc(a.label)}${a.rec?'<em>추천</em>':''}</b>${a.sub&&(!draft||String(a.sub).trim()!==a.label)?`<span>${esc(a.sub)}</span>`:''}</span>`;
    if(draft&&(s.page??on)>0)requestAnimationFrame(()=>{
      each('.tc[data-ref="'+CSS.escape(c.ref)+'"] .tc-drafts [role=radiogroup]',rail=>{
        if(swipe?.rail.closest('.tc-drafts')===rail.closest('.tc-drafts'))return;
        browseDraft(rail,s.page??on,false);trackDraft(rail);
      });
    });
    const actions=draft?draftActions(c,b,off,no,acts[on],on,more):pair(no,b('act:'+acts[on].i,`${on+1}번으로 하기`,'tc-main',(keys?'data-tc-top':'')+off),more);
    return `<div ${draft?'data-count="'+acts.length+'"':''} class="tc-opts as-${look}${choice}${draft?' tc-drafts'+(acts.length>4?' many':acts.length===2?' duo':''):''}"><div role="radiogroup" aria-label="${esc(c.text)}" style="--n:${acts.length}">${acts.map((a,n)=>`<div class="tc-opt">${
      b('pick:'+n,(withPicture?`<span class="tc-pic">${img(a)}</span>`:'')+words(a,n),'',`role="radio" aria-checked="${n===on}"${draft?' tabindex="'+(n===Math.max(0,on)?0:-1)+'"':''}${off}`)}${withPicture?big(a):''}${draft?bookmark(a,n):''}</div>`).join('')}</div>${
      draft?draftStrip(acts,s,b,c):look==='stage'?`<div class="tc-stage">${img(acts[on])}${big(acts[on])}</div>`:''}</div>${tail?`<div class="tc-choice-actions">${actions}${tail}</div>`:actions}`;
  }
  /* 고르기를 말로 적은 것(프로젝트 대화). 물음, 추천 한 줄, 선택 */
  function told(x){
    const c=x.card, s=see(c.ref), ref=esc(c.ref), off=s.busy?' disabled':'';
    if(comparing(c))return html(x,{here:true});
    if(!options(c).length||c.form!=='choose'&&!(c.picks?.length>1)||holding(c)||s.said)return html(x,{keys:true});   // 하나뿐인 시안은 견줄 것이 없어 보통 카드로
    const b=(act,body,cls='',more='')=>`<button type="button" class="${cls}" data-tc="${act}" data-focus="tc:${ref}:${act}" ${more}>${body}</button>`;
    const there=view().showsPick?.(x,true), best=options(c).findIndex(a=>a.rec), all=(c.show||[]).slice(0,3).map((m,i)=>({m,i,src:picture(m)})).filter(p=>p.src);
    return `<section class="tc tc-told" data-ref="${ref}" data-focus="tc:${ref}"><p class="tc-ask">${esc(c.text)}</p>
      ${best>=0?`<p>${best+1}번을 추천해요.${c.note?' '+esc(c.note):''}</p>`:c.note?`<p>${esc(c.note)}</p>`:''}
      ${all.length?`<div class="rc-tiles">${all.map(p=>b('show:'+p.i,`<img alt="" src="${esc(p.src)}" loading="lazy"><span>${esc(p.m.caption||p.m.title||p.m.name||'그림')}</span>`)).join('')}</div>`:''}
      ${c.picks&&c.close?chooser(c,s,b,off,b('close','넘어가기','tc-no',off),true,[b('say','다르게 말하기','',off)],there):chooser(c,s,b,off,b('say','다르게 말하기','tc-no',off),true,[],there)}</section>`;
  }
  /* 고르고 난 카드: 물음과 고른 것만 남는다. 프로젝트 대화와 스레드에서 같다 */
  function chosen(q,pick,draft){
    if(draft?.title){
      const valid=/^\/jobs\/\d+\/draft\/\d+-[a-zA-Z]\/thumb$/.test(draft.thumb);
      const src=valid?draft.thumb+(draft.focus?'?focus=1':''):'';
      const img=src?'<img loading="lazy" alt="" src="'+esc(src)+'"'+(draft.focus?' data-draft-screen="focus"':'')+'>':'';
      return '<section class="tc tc-told tc-did"><div class="tc-record" role="status">'+img+
        '<div><small>'+ic('check')+'선택한 시안</small><b>'+esc(draft.title)+'</b></div></div></section>';
    }
    return `<section class="tc tc-told tc-did">${q?`<p class="tc-ask">${esc(q)}</p>`:''}<div class="tc-chose"><b>${esc(pick)}</b>${ic('check')}</div></section>`;
  }
  /* 마지막 확인. 여럿이면 할 일마다 이름, 조각, 접어 둔 명령을 한 덩이로 놓고 하나씩 뺄 수 있다. 뺀 것에 기대는 일도 함께 빠진다 */
  const carries=a=>a.call?.body?.allow===true;
  const opened=(c,s)=>s.open??(c.form==='last'&&c.open===true);   // 한 줄에 다 말하지 못한 카드는 펼친 채로 온다
  const cut=(c,s)=>(c.items||[]).filter(i=>s.skip?.has(i.id)).map(i=>i.id);
  const bare=it=>it.parts&&plopParts.folds(it.parts)?'':it.detail||'';   // 글까지 조각에 다 담겼으면 원문을 또 펴지 않는다
  const shown=(it,s)=>s.raw?.get(it.id)??(it.open===true||!it.label);   // label 이 없는 것은 이 칸이 생기기 전에 낸 카드다
  const chose=c=>c.chose?.length?`<div class="tc-item"><b>이렇게 정했어요</b>${c.chose.map(t=>`<p>${esc(t)}</p>`).join('')}</div>`:'';
  /* 하나뿐이면 할 말은 물음 바로 아래에 이미 있다. 펼친 자리에는 위에 다 적지 못한 말과 명령만 둔다 */
  function sole(c,parts){
    const it=c.items?.[0], raw=it?bare(it):'', line=it&&!parts&&it.line&&!String(c.line||'').includes(it.line)?it.line:'';
    return (raw||line?`<div class="tc-item">${line?`<b>${esc(it.text)}</b><p>${esc(line)}</p>`:''}${raw?`<code>${esc(raw)}</code>`:''}</div>`:'')+chose(c);
  }
  function listed(c,s,b,off){
    return c.items.map((it,n)=>{
      const out=!!s.skip?.has(it.id), raw=bare(it), on=shown(it,s), name=esc(it.label||c.detail_label||'명령');
      const said=it.parts?.length?plopParts.card(it.parts,{grave:it.grave}):it.line?`<p>${esc(it.line)}</p>`:'';
      const code=raw?b('raw:'+n,name+(on?' 접기':' 보기')+ic('chev'),'tc-fold',`aria-expanded="${on}"`)+(on?`<code${raw.length>400?' tabindex="0"':''}>${esc(raw)}</code>`:''):'';
      return `<div class="tc-item"${out?' data-out':''}><b>${esc(it.text)}</b>${it.skip?b('cut:'+n,ic('check'),'',`role="switch" aria-checked="${!out}" aria-label="${esc(it.text)}"${off}`):''}${said}${code}</div>`;
    }).join('')+chose(c);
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
  const writer=c=>{ const no=see(c.ref).why&&denial(c); return no?{...no.call,key:'note',hint:'거절하는 이유'}:c.write };
  function writing(c,s,b,off){
    const w=writer(c);
    if(!w)return '';
    const hint=esc(w.hint||'쓰기');
    return `<div class="tc-write"><input type="text" autocomplete="off" data-in="turn:${esc(c.ref)}" data-focus="tc:${esc(c.ref)}:in" value="${esc(s.text||'')}" placeholder="${hint}" aria-label="${hint}"${s.busy?' readonly':''}>${b('write',ic('up'),'','aria-label="보내기"'+(hasWords(s.text)?off:' disabled'))}</div>`;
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
  // 넘어간 직후에도 같은 일의 시안을 다시 열면 되돌리기 표시가 선택지를 가리지 않아야 한다.
  function reopenDraft(job){
    const s=at.get('job:'+job);
    if(!s||s.said&&!comparing(s.said.x.card))return;
    Object.assign(s,{gone:0,said:null,pick:null});
  }
  function leave(c){ Object.assign(see(c.ref),{gone:Date.now(),sign:sign(c),text:'',why:false}) }
  const refused=r=>{ if(r?.ok===false)throw Object.assign(Error(r.say||r.error||''),{plop:!!(r.say||r.error)}); return r };
  /* 보내고 답을 읽는다. 답이 없거나 안 됐다고 오면 카드는 그대로 있다 */
  async function send(x,call,said,more){
    const c=x.card, s=see(c.ref), id=Number(/^\/ask\/([1-9]\d*)$/.exec(call.path)?.[1])||0;
    if(s.busy||askPending.has(id)||decisionReceipts.has(id))return;
    s.busy=true;if(id)askPending.add(id);
    if(editor?.ref===c.ref)syncEditor();
    view().redraw();
    try{
      const r=refused(await post(call.path,{...call.body,...more},18000));
      if(r?.hold){ s.past=0;s.why=false;held(s,r.hold) }
      else if(r?.reading){   // 적은 글을 대화에서 읽는 중이다. 답으로 읽히면 카드가 사라지고, 아니면 그대로 기다린다
        if(editor?.ref===c.ref)closeEditor();
        s.text='';s.why=false;view().tell(r.say);
      }
      else{
        const back=r?.undo, once=r?.once;
        if(call===c.close&&comparing(c)){
          const reverse=back||call.undo;
          say(x,'시안을 고르지 않고 넘어갔어요','되돌리기',reverse&&(()=>undo(c,reverse)));
        }
        else if(call===c.close)view().tell(r?.say||said,call.undo&&(()=>undo(c,call.undo)));
        else if(r?.pending&&c.grouped)view().tell(r.say);
        else if(once)kept(x,once);
        else say(x,r?.say||said,'되돌리기',back&&(()=>undo(c,back)));
        if(editor?.ref===c.ref)closeEditor();
        if(comparing(c)&&call!==c.close)Object.assign(s,{pick:null,notes:[],request:''});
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
    if(editor?.ref===c.ref){syncEditor();editor?.field.focus({preventScroll:true})}
  }
  /* 미루기는 한 번 누르면 끝난다. 다른 때로 바꾸기와 도로 놓기는 답한 뒤의 한 줄에 있다 */
  async function put(x,o){
    const {path,options}=x.card.later, s=see(x.card.ref), back={path,body:{until:null}};
    if(s.busy)return;
    s.busy=true;view().redraw();
    try{
      const r=refused(await post(path,{until:o.until},15000));
      leave(x.card);
      say(x,r?.say||'미뤘어요','바꾸기',el=>view().menu(el,[...options.filter(v=>v!==o).map(v=>[v.label,()=>put(x,v)]),['미루기 취소',()=>undo(x.card,back)]]));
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
  const hasWords=text=>/[^\s\p{C}\p{M}\p{Default_Ignorable_Code_Point}\u2800]/u.test(text||'');
  function write(ref){
    const x=find(ref), w=x&&writer(x.card), text=(see(ref).text||'').trim();
    if(w&&hasWords(text))send(x,w,w.key==='note'?'거절했어요':'답을 보냈어요',{[w.key]:text});
  }
  // 내 차례가 스레드 목록보다 먼저 올 수 있다. 처음 누른 창에서만 그 번호를 열고,
  // 그사이 다른 곳을 누르거나 입력했으면 뒤늦게 화면을 바꾸지 않는다.
  async function openThreadCard(x){
    const owner=view();
    if(!x.id||owner.thread(x.id))return owner.open(x);
    const gate=new AbortController(), stop=()=>gate.abort(), revision=S.navRevision;
    const current=()=>!gate.signal.aborted&&view()===owner&&S.navRevision===revision;
    for(const type of ['pointerdown','keydown','pagehide','popstate'])window.addEventListener(type,stop,{capture:true,signal:gate.signal});
    const timeout=setTimeout(()=>{if(current())owner.tell('스레드 목록을 불러오지 못했어요. 다시 눌러 주세요.');stop()},4000);
    try{
      for(const delay of [0,180,400]){
        if(delay)await new Promise(resolve=>setTimeout(resolve,delay));
        if(!current())return;
        await owner.readThreads();
        if(!current())return;
        const thread=owner.thread(x.id);
        if(thread)return owner.open({...x,project:thread.project});
      }
      owner.tell('이 스레드를 찾을 수 없어요. 목록을 확인해 주세요.');
    }catch{if(current())owner.tell('스레드를 열지 못했어요. 다시 눌러 주세요.')}
    finally{stop();clearTimeout(timeout)}
  }
  function press(el){
    const [what,i]=el.dataset.tc.split(':');
    if(what==='all')return once(el.dataset.ids.split(',').map(Number));
    if(what==='cancel-draft'||what==='confirm-draft')return finishEditor(el,what==='confirm-draft');
    const ref=el.closest('.tc').dataset.ref, x=find(ref), c=x?.card, s=see(ref);
    if(what==='back')return void s.said?.back?.(el);   // 답한 카드는 서버의 목록에 더는 없다
    if(!x)return view().redraw();
    if(what==='open')return x.id?openThreadCard(x):view().look(x,x.job,true);
    if(what==='detail'){ s.open=!opened(c,s);view().redraw() }
    if(what==='cut'){ toggle(c,s,+i);view().redraw() }
    if(what==='raw'){ const it=c.items[+i];(s.raw||=new Map()).set(it.id,!shown(it,s));view().redraw() }
    if(what==='say')return view().compose(x);   // 글로 답하면 서버가 이 물음의 답으로 받는다(choice.py 의 bind_capture)
    if(editable(c)&&(what==='note'||what==='again'))return (what==='again'||selectedDraft(c.picks,s)>=0)&&!s.busy&&!s.said&&!s.gone&&openEditor(el,c,what==='again');
    if(what==='browse'&&comparing(c)){
      const rail=el.closest('.tc-drafts')?.querySelector('[role=radiogroup]');
      if(rail&&!s.busy&&c.picks[+i])browseDraft(rail,+i);
      return;
    }
    if(what==='pick'){
      if(comparing(c)){
        if(s.busy||s.said||renewing(ref)||!c.picks[+i])return;
        const rail=el.closest('[role=radiogroup]');
        if(rail&&rail.clientWidth<560&&rail.scrollWidth>rail.clientWidth+1){
          const tile=el.getBoundingClientRect(),box=rail.getBoundingClientRect();
          if(tile.right<box.left+box.width*.5||tile.left>box.right-box.width*.5)return browseDraft(rail,+i);
        }
        const next=selectedDraft(c.picks,s)===+i?null:+i;
        s.page=+i;s.pick=next;return alignDraft(ref,{animate:next!==null});
      }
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
    if(what==='look'){ const job=c.job||Number(/^job:(\d+)$/.exec(ref)?.[1]);job?view().look(x,job,c.open==='drafts'):openThreadCard(x) }
    if(what==='show'){
      const m=c.show[i];
      const one=m=>({kind:'image',title:m.title||m.caption||x.title,name:m.save||m.name||'그림.png',src:safe(String(m.url))});
      if(m.kind==='pair'&&m.after){
        const part=(url,side)=>one({url,title:[m.name,side].filter(Boolean).join(' · ')});
        const after=part(m.after,m.before?'후':'');
        viewOpen({...after,set:m.before?[part(m.before,'전'),after]:[after]});
      }else if(m.kind==='image')viewOpen({...one(m),set:c.show.filter(m=>m.kind==='image').map(one)});
      else if(m.kind==='video'&&c.release_review&&m.url)viewOpen({...one(m),kind:'video'});
      else if(c.job)view().look(x,c.job);
    }
    if(what==='mark'&&comparing(c)){
      if(!choosable(c)[+i]||s.question!==sign(c))return;
      s.marks??=[];
      const pressed=s.marks[+i]=!s.marks[+i];
      each(`.tc[data-ref="${CSS.escape(ref)}"] .tc-bookmark[data-tc="mark:${+i}"]`,btn=>btn.setAttribute('aria-pressed',pressed));
      return;
    }
    if(what==='scope'&&comparing(c)){
      s.whole=i==='1';
      each(`.tc[data-ref="${CSS.escape(ref)}"]`,card=>{
        card.querySelectorAll('.tc-scope button').forEach(tab=>tab.setAttribute('aria-pressed',tab.dataset.tc===el.dataset.tc));
        card.querySelectorAll('.tc-drafts :is(.tc-pic,.tc-strip) img').forEach((img,k)=>{
          const index=img.closest('.tc-strip')?Number(img.parentElement.dataset.tc.split(':')[1]):k;
          const {mode,src}=draftScreen(choosable(c)[index]?.pic,s.whole,draftRound(c));
          if(!mode||img.getAttribute('src')===src)return;
          img.parentElement.querySelector('canvas')?.remove();img.hidden=false;
          img.removeAttribute('data-draft-thumb');
          img.dataset.draftScreen=mode;
          img.alt='';
          img.src=src;
        });
      });
      return;
    }
    if(what==='pic'){
      const draft=comparing(c), items=options(c).filter(a=>a.pic);
      const one=({pic:m,label},n)=>({kind:m.kind==='page'?'html':m.kind,title:label,name:m.save||label+({page:'.html',pdf:'.pdf'}[m.kind]||'.png'),src:safe(String(m.url||m.thumb)),
        ...draft&&!renewing(ref)?{draftIndex:n,pickDraft:()=>{if(sign(find(ref)?.card||{})===sign(c)&&!s.said&&!s.busy&&!renewing(ref)){s.page=n;s.pick=n;alignDraft(ref)}}}:{}});
      viewOpen({...one(options(c)[i],+i),set:items.map(one)});
    }
    if(what==='act'){
      const a=options(c)[i];
      if(a?.open==='compose')return view().compose(x);
      if(a?.write)return speak(ref);
      if(!a?.call)return openThreadCard(x);
      if(c.form==='last'&&carries(a))return send(x,a.call,'답을 보냈어요',{skip:cut(c,s)});
      if(editable(c)){
        if(editor?.ref===ref||+i!==selectedDraft(choosable(c),s))return;
        return send(x,a.call,`${+i+1}번으로 이어서 만들어요`);
      }
      send(x,a.call,SAID[a.label]||(c.form==='choose'?'골랐어요':'답을 보냈어요'));
    }
  }

  /* ---- 듣기 ---- */
  /* Enter 는 맨 앞 카드 하나에만, 위아래 화살표는 다음 카드로. 글을 쓰는 중이거나 단추에 가 있으면 듣지 않는다 */
  const seen=el=>el.getClientRects().length&&!el.closest('[inert]');
  function key(e,root){
    if(!root||e.metaKey||e.ctrlKey||e.altKey||e.shiftKey||e.isComposing||!/^(Enter|Arrow(Up|Down))$/.test(e.key))return false;
    const path=e.composedPath();
    if(path.some(n=>n.matches?.('.tc-drafts')))return false;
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
  // 프로젝트 대화는 slot에 놓여 있어 누름은 전달돼도 ShadowRoot의 검색에는 잡히지 않는다.
  function each(what,f){
    for(const root of roots){
      root.querySelectorAll(what).forEach(f);
      root.host?.querySelectorAll(what).forEach(f);
    }
  }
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
    if(!roots.size){
      setInterval(refreshTimes,20000);
      globalThis.document?.addEventListener('visibilitychange',()=>{ if(!document.hidden)refreshTimes() });
    }
    roots.add(root);
    root.addEventListener('touchstart',startDraft,{capture:true,passive:true});
    const scheduled=new WeakSet();
    root.addEventListener('scroll',ev=>{
      const rail=ev.target;
      if(!rail?.matches?.('.tc-drafts [role=radiogroup]')||scheduled.has(rail))return;
      scheduled.add(rail);
      requestAnimationFrame(()=>{scheduled.delete(rail);trackDraft(rail)});
    },true);
    root.addEventListener('load',e=>{
      if(!e.target.matches?.('.tc-pic img'))return;
      if(e.target.hasAttribute('data-draft-thumb'))fitWebThumb(e.target);
      mediaTone(e.target,e.target.closest('.tc-opt'));
    },true);
    root.addEventListener('error',e=>{
      const img=e.target;
      if(!img.matches?.('.tc-drafts .tc-pic img,.tc-strip img,.tc-record img'))return;
      if(img.hasAttribute('data-draft-screen')){
        img.removeAttribute('data-draft-screen');
        img.setAttribute('data-draft-thumb','');
        img.src=img.src.split('?')[0];
      }else if(img.closest('.tc-record'))img.hidden=true;
      else if(img.closest('.tc-strip'))img.replaceWith(String(1+Number(img.parentNode.dataset.tc.split(':')[1])));
      else img.alt='원본 열기';
    },true);
    let hold=0, skip=false, deny=null;
    const lift=()=>{ clearTimeout(hold);deny=null };
    // 다른 목록의 스크롤은 이 카드에서 누르고 있는 손가락과 관계없다.
    // 누르기를 실제로 취소했다면, 손을 떼며 따라오는 클릭도 거절로 보내지 않는다.
    const cancelPress=()=>{ if(deny){lift();skip=true} };
    const sameFinger=e=>deny&&deny.id===e.pointerId;
    const why=()=>{
      const {ref}=deny;
      lift();skip=true;speak(ref);
    };
    root.addEventListener('pointerdown',e=>{
      if(e.isPrimary===false||e.button!==0)return;
      skip=false;lift();
      const el=e.target.closest?.('[data-tc^="act:"]'), ref=el&&el.closest('.tc').dataset.ref, c=el&&find(ref)?.card;
      if(!c||c.acts?.[+el.dataset.tc.slice(4)]?.id!=='deny')return;
      // 길게 누르는 동안 앞의 안내가 사라져 단추가 밀리지 않게 한다. 취소 기한은 그대로 둔다.
      const through=Date.now()+LONG+200;
      for(const {said} of at.values())if(said&&!said.back)said.end=Math.max(said.end,through);
      deny={ref,at:e.timeStamp,id:e.pointerId,el};hold=setTimeout(why,LONG);
    });
    /* 화면이 바빠 때를 놓쳤어도 뗀 때까지의 시간으로 가른다. 그러지 않으면 길게 누른 것이 그냥 거절이 된다 */
    root.addEventListener('pointerup',e=>{
      if(!sameFinger(e))return;
      if(e.timeStamp-deny.at>=LONG)why();else lift();
    },true);
    root.addEventListener('pointercancel',e=>{ if(sameFinger(e))cancelPress() },true);
    root.addEventListener('pointerleave',e=>{
      if(sameFinger(e)&&e.target===deny.el)cancelPress();
    },true);
    root.addEventListener('pointermove',e=>{
      if(!sameFinger(e))return;
      const r=deny.el.getBoundingClientRect();
      if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)cancelPress();
    },true);
    root.addEventListener('scroll',e=>{
      if(deny&&e.target.contains?.(deny.el))cancelPress();
    },true);
    root.addEventListener('click',e=>{
      let el=e.target.closest?.('[data-tc]');
      if(!el){
        const card=e.target.closest?.('.tc[data-tc-body]');
        // 제목·설명·여백은 본문으로 보낸다. 안쪽 조작, 글 선택, 시안 넘기기는 가로채지 않는다.
        if(!card||e.defaultPrevented||e.button!==0||!window.getSelection()?.isCollapsed||
           e.target.closest('button,a,input,select,textarea,label,summary,details,video,audio,[role=button],[role=radio],[contenteditable],.pt-text[tabindex],.tc-code,.tc-more,.tc-list,.tc-drafts,.tc-pick,.tc-editor,.tc-shots,.tc-links,.tc-acts'))return;
        el=card.querySelector('.tc-who[data-tc="open"]');
        if(!el)return;
      }
      e.preventDefault();e.stopImmediatePropagation();
      if(!el.disabled&&(!skip||e.detail===0))press(el);
      skip=false;
    },true);
    root.addEventListener('input',e=>{
      if(e.target===editor?.field){
        const s=see(editor.ref);
        if(editor.again)s.request=e.target.value;
        else s.notes[editor.n]=e.target.value;
        draftLength();
        return;
      }
      const ref=refOf(e.target);
      if(!ref)return;
      see(ref).text=e.target.value;
      const go=e.target.parentElement.querySelector('[data-tc=write]');
      if(go)go.disabled=!hasWords(e.target.value);
    });
    root.addEventListener('keydown',e=>{
      const el=e.target;
      if(e.isComposing||e.keyCode===229)return;
      // 펼친 내용 또는 그 단추에서만 접는다. 답장 쓰기와 편집기의 Esc는 건드리지 않는다.
      if(e.key==='Escape'&&!e.repeat&&el.matches?.('.tc [data-tc=detail],.tc .tc-more')){
        const close=el.closest('.tc').querySelector('[data-tc=detail][aria-expanded=true]');
        if(close){
          e.preventDefault();e.stopImmediatePropagation();close.focus({preventScroll:true});close.click();return;
        }
      }
      if(el.closest?.('.tc-editor')){
        if(e.key==='Escape'){
          e.preventDefault();e.stopImmediatePropagation();finishEditor(el,false);
        }
        return;
      }
      if(el.matches?.('.tc-drafts [role=radio]')&&!e.ctrlKey&&!e.altKey&&!e.metaKey){
        const rail=el.closest('[role=radiogroup]'),ref=el.closest('.tc').dataset.ref,c=find(ref)?.card,s=see(ref);
        if(!comparing(c)||s.busy||s.said||renewing(ref))return;
        const buttons=[...rail.querySelectorAll('[role=radio]')];
        const n=buttons.indexOf(el),last=buttons.length-1;
        const next={ArrowRight:n+1,ArrowLeft:n-1,ArrowUp:n-1,ArrowDown:n+1,Home:0,End:last}[e.key];
        if(Number.isInteger(next)){
          e.preventDefault();e.stopImmediatePropagation();
          const target=buttons[Math.min(last,Math.max(0,next))];
          // 방향키는 훑어보기, Space·Enter는 단추의 기본 선택이다.
          for(const b of buttons)b.tabIndex=b===target?0:-1;
          target.focus({preventScroll:true});
          target.scrollIntoView({block:'nearest',inline:'nearest'});
          return;
        }
      }
      const ref=refOf(e.target);
      if(!ref||e.key!=='Enter'||e.isComposing||e.keyCode===229)return;
      e.preventDefault();e.stopImmediatePropagation();write(ref);
    },true);
  }
  return {narrow,edge,list,count,every,next,pair,cards,told,chosen,allOnce,write,key,show,find,asks,listen,deferDraft,view,safe,refused,choices,comparing,reopenDraft,waits,heading,join:v=>{ wide=v }};
})();
