/* 하는 일과 결과. 스레드와 결과 화면, 넓은 화면과 휴대폰 폭이 모두 이 한 벌을 그린다. 읽는 차례는 늘 같다:
   과정 한 줄, 한 문장, 속(결과물과 알아야 할 것), 다음 할 일. 하는 중, 내 차례, 멈춤, 결과는 앞의 둘만 바뀐다.
   무엇을 적고 무엇을 누를 수 있는지는 서버(onecard.py)가 정한다.
   다시 그리기, 알림, 여는 곳처럼 화면마다 다른 것은 내 차례 카드와 함께 쓴다(turnCard.view). */
const resultCard=(()=>{
  const at=new Map();      // 카드마다 이 화면에서 한 것: open 과정을 펼침, sel 짚은 단계, fin 펼친 기준의 표, rows 증거를 펼친 기준, busy 누른 단추를 보내는 중, lost 못 받은 그림
  const drawn=new Map();   // 카드마다 마지막으로 그린 자료. 누르면 여기서 찾는다
  const see=k=>{ if(!at.has(k))at.set(k,{}); return at.get(k) };
  const keyOf=(it,page)=>[it.kind==='step'?'step':page?'page':'result',it.job,it.round||1].join(':');
  const view=()=>turnCard.view(), safe=turnCard.safe, list=v=>Array.isArray(v)?v:[];
  const maker=k=>(act,body,cls='',more='')=>`<button type="button" class="${cls}" data-rc="${act}" data-focus="rc:${k}:${act}" ${more}>${body}</button>`;
  const MARK={in:ic('check'),held:'<i class="rc-dot"></i>',run:'<i class="rc-ring"></i>',off:'<i class="rc-off"></i>',doc:ic('doc')};

  /* ---- 결과물 ---- */
  /* 파일 이름의 끝 → 보기 창에서 여는 법과 그림. 여는 법이 비면 내려받는다 */
  const TYPES=[[/^html?$/,'html','webwin'],[/^(png|jpe?g|webp|gif|svg|avif|bmp)$/,'image','photo'],[/^pdf$/,'pdf','doc'],[/^(mp3|wav|m4a|aac|ogg|flac)$/,'audio','wave'],
    [/^(mp4|m4v|mov|webm)$/,'video','photo'],[/^(csv|tsv)$/,'text','grid'],[/^(xlsx?|numbers)$/,'','grid'],[/^(md|txt|log)$/,'text','doc'],
    [/^(json|js|mjs|ts|tsx|jsx|css|py|swift|sh|java|kt|go|rs|c|h|cpp|rb|php|sql|toml|ya?ml|xml)$/,'text','shell']];
  const SHOWN={page:'html',doc:'html',image:'image',pdf:'pdf',audio:'audio',video:'video'};
  const typeOf=name=>TYPES.find(([re])=>re.test((/\.([a-z0-9]+)$/i.exec(name||'')?.[1]||'').toLowerCase()))||[0,'','doc'];
  /* 눈에 보이는 것은 그림으로, 소리와 영상은 그 자리에서 틀게, 나머지와 못 받은 그림은 파일 한 줄로. 같은 것을 두 번 놓지 않는다 */
  function pieces(it,page){
    const lost=see(keyOf(it,page)).lost||{};
    const shown=list(it.show).flatMap(m=>m.kind!=='pair'?[m]:[['before','전'],['after','후']].filter(([k])=>m[k]).map(([k,word])=>({kind:'image',url:m[k],name:[m.name,word].filter(Boolean).join(' '),word})));
    const pics=[], plays=[], files=[], had=new Set(), took=m=>{ for(const v of [m.url,m.name])if(v)had.add(v) };
    for(const m of shown){
      const play=/^(audio|video)$/.test(m.kind), src=safe(String(play?m.play_url||m.url:m.thumb||(m.kind==='image'?m.url:'')||''));
      if(src&&!lost[src]){ (play?plays:pics).push({...m,src});took(m) }
    }
    for(const f of [...list(it.files),...shown]){
      if(had.has(f.url)||had.has(f.name)||f.kind==='doc'&&(page||files.length))continue;   // 결과 화면에는 글이 바로 아래 있다
      const m=shown.find(m=>m.name&&m.name===f.name)||{};
      files.push({...m,name:f.name||f.caption||{page:'화면',image:'그림'}[f.kind]||'전체 글',url:f.url||m.url,kind:m.kind||f.kind,preview:!page&&it.blocks&&m.edition?null:f.preview||m.preview});
      took(f);
    }
    return {pics,plays,files};
  }
  const viewAs=m=>SHOWN[m.kind]||(m.preview?'html':typeOf(m.name)[1]);
  function open(it,m,page){
    if(!page&&m.kind!=='image'&&(!m.url||new RegExp(`^/(jobs|done)/${it.job}/(file|doc)\\b`).test(m.url))&&view().own(it.job,it.line))return;
    if(!m.url)return openJobResult(it.job);
    const doc=m.kind==='doc', title=m.title||m.caption||m.name||it.t||'결과', src=safe(m.preview&&!SHOWN[m.kind]?m.preview.replace('preview=1','preview=html'):m.url);
    viewOpen({...big(m,title),src:doc?src+(src.includes('?')?'&':'?')+'html=1':src,job:it.job,set:pieces(it,page).pics.filter(p=>p.url&&p.kind!=='doc').map(p=>big(p))});
  }
  /* 크게 보기에 넘길 것 */
  const big=(m,title=m.title||m.caption||m.name||'결과')=>({kind:viewAs(m),title,name:m.save||m.name||title+'.html',src:safe(String(m.url)),thumb:safe(String(m.thumb||'')),word:m.word||''});

  /* ---- 그리기 ---- */
  const player=m=>{
    if(m.kind==='video'){
      const data=[{kind:'video',url:m.src,thumb:safe(String(m.thumb||'')),name:m.name,title:m.title,caption:m.caption}];
      return `<div class="rc-movie with-answer" data-k="${esc(JSON.stringify(data))}"></div>`;
    }
    const name=esc(m.caption||m.title||m.name||'소리');
    return `<figure class="rc-play">${m.caption||m.name?`<figcaption>${name}</figcaption>`:''}<audio controls preload="metadata" src="${esc(m.src)}"></audio></figure>`;
  };
  /* plop 이 붙인 이름("플롭-917-결과카드점검.md")에서는 사람이 읽을 것만. 받은 파일의 이름은 그대로 */
  const called=n=>{ const own=/^플롭-\d+-(.+?)(\.\w+)?$/.exec(n||'');return own?own[1].replace(/[-_]+/g,' '):n };
  const file=(m,i,b,what='file')=>{
    const row=ic(m.kind==='page'?'webwin':typeOf(m.name)[2])+`<span>${esc(called(m.name))}</span>`;
    return m.url&&!viewAs(m)?`<a class="rc-file" href="${esc(safe(m.url)+(m.url.includes('?')?'&':'?')+'download=1')}" download aria-label="${esc(m.name)} 내려받기">${row}${ic('up','rc-down')}</a>`:b(what+':'+i,row+ic('fwd'),'rc-file');
  };
  // 한 작업의 시안만 모은다. 함께 만든 다른 그림, 음성, 첨부 파일은 원래 자리에 남긴다.
  function comparing(it){
    if(it.latest===false||!it.job||!it.blocks&&!it.show)return;
    return turnCard.list().find(x=>x.card.ref==='job:'+it.job&&turnCard.comparing(x.card))?.card;
  }
  function isDraft(m,c){
    const job=c.ref.slice(4);
    if(!m?.url||/^(audio|video)$/.test(m.kind))return false;
    if(c.picks.some(a=>a.pic.url===m.url))return true;
    if(m.url===`/jobs/${job}/file`&&m.thumb===`/done/${job}/thumb`)return true;
    return m.url.startsWith(`/done/${job}/show/`)&&c.picks.some(a=>a.label&&(m.name===a.label||m.name?.startsWith(a.label+' ')));
  }
  function html(it,{page=false}={}){
    const k=keyOf(it,page), s=see(k), b=maker(k), off=s.busy?' disabled':'';
    const c=!page&&comparing(it);
    if(c&&!it.blocks)it={...it,show:list(it.show).filter(m=>!isDraft(m,c))};
    drawn.set(k,it);
    const more=extras(it).length?b('more',ic('more'),'rc-more','aria-label="더 보기" aria-haspopup="menu"'):'', way=past(it,s,b,more);
    return `<section class="tc flat rc" data-card="${k}" data-focus="rc:${k}">${way}${say(it.head||it.t||'',way?'':more)}
      ${it.blocks&&!page?body(it,c):plain(it,{k,b,page})}${lines(it,b,off)}${it.fin?finish(it.fin,s,b,off):''}${nexts(it,b,off)}</section>`;
  }
  const bare=t=>t.replace(/([^.])\.$/,'$1');   // 제목처럼 서는 한 문장에는 마침표가 없다
  /* 가장 크게 읽히는 한 문장. 이어지는 말은 본문으로 */
  function say(text,more='',role=''){
    const [,first,rest='']=/^([^\n]{8,}?[^\d\s][.!?])\s+(\S[^]*)$/.exec(text)||[,text];
    return `<div class="rc-head"><p class="rc-lead${first.length>64?' long':''}"${role}>${turnCard.heading(bare(first))}</p>${more}</div>${rest?`<p class="rc-rest">${esc(rest)}</p>`:''}`;
  }
  /* 글(blocks)이 없는 옛 결과의 속: 이름 붙인 표, 결과물, 못 한 것 */
  function plain(it,{k,b,page}){
    const {pics,plays,files}=pieces(it,page), text=page?[]:list(it.preview).slice(0,3);
    const name=m=>esc(m.caption||m.title||(m.kind==='image'?m.word:m.name)||'그림');
    const shots=pics.map((m,i)=>b('pic:'+i,`<img alt="" src="${esc(m.src)}" loading="lazy">${m.word||pics.length>1&&m.caption?`<small>${m.word||esc(m.caption)}</small>`:''}`,'',`aria-label="${name(m)} 크게 보기"`)).join('');
    return `${facts(it)}${shots?`<div class="rc-pics${pics.length>1?' two':''}">${shots}</div>`:''}${plays.map(player).join('')}
      ${text.length?`<div class="rc-text">${text.map(t=>`<p>${esc(t)}</p>`).join('')}</div>`:''}${files.map((m,i)=>file(m,i,b)).join('')}${it.missed?`<p class="rc-rest">${esc(it.missed)}</p>`:''}`;
  }
  /* 결과의 속. 일한 AI 가 내용에 맞게 쓴 글과 그림(서버 saying.py 의 blocks)이라 정해진 틀이 없다. 글 꼴은 대화의 답과 같은 길(richtalk.js 의 richInto)로 입힌다.
     길면 앞부분만 보이고 이어서 편다 */
  const LONG=1200, size=b=>(b.text||'').length+(b.graph||b.glance?200:list(b.rows).flat().join('').length)+(b.t==='pics'?200:0);
  /* 글 속에 그린 그림은 빼고 소리와 파일만. 미리 볼 사진이 없어 그리지 못한 화면은 파일로 남는다 */
  function beside(it){
    const told=new Set(list(it.blocks).flatMap(x=>x.t==='pics'?list(x.items).map(p=>p.url):[])), drew=list(it.show).filter(m=>[m.url,m.before,m.after].some(u=>told.has(u))), {plays,files}=pieces({...it,show:list(it.show).filter(m=>!drew.includes(m))});
    return {plays,files:files.filter(f=>!drew.some(m=>m.url===f.url||m.name&&m.name===f.name))};
  }
  function body(it,c=comparing(it)){
    const k=keyOf(it), s=see(k), b=maker(k), {plays,files}=beside(it);
    const all=c?list(it.blocks).flatMap(x=>{
      if(x.t!=='pics')return [x];
      const items=list(x.items).filter(m=>!isDraft(m,c));
      return items.length?[{...x,items}]:[];
    }):list(it.blocks);
    drawn.set(k,it);
    let sum=0, cut=all.findIndex(x=>(sum+=size(x))>LONG)+1;
    if(!cut||cut>=all.length-1||s.all)cut=all.length;
    const details=c&&all.length?b('draft-details',(s.details?'설명 접기':'설명 보기')+ic('chev'),'rc-all',`aria-expanded="${!!s.details}"`):'';
    const shown=details&&!s.details?[]:all.slice(0,cut);
    return `${details}${shown.length?`<div class="answer rc-body" data-focus="rb:${k}" data-rich="${esc(JSON.stringify(shown))}"${cut<all.length?` data-rest="${esc(JSON.stringify(all.slice(cut).filter(x=>/^(pics|cards)$/.test(x.t))))}"`:''}>${esc(shown.map(x=>x.text||'').filter(Boolean).join('\n\n'))}</div>`:''}${shown.length&&cut<all.length?b('all','이어서 보기'+ic('chev'),'rc-all'):''}
      ${plays.map(player).join('')}${files.map((m,i)=>file(m,i,b,'beside')).join('')}`;
  }
  /* 프로젝트 대화에서 plop 이 말로 전하는 결과. 상자와 단추 없이 글로 적고, 다시 해야 하는 일만 단추 하나가 붙는다 */
  function report(it){
    const k=keyOf(it), b=maker(k), again=it.failed?list(it.next).findIndex(n=>/^(retry|rerun)$/.test(n.do)):-1;
    drawn.set(k,it);
    const inside=`<p class="rc-told">${esc(bare(it.head||it.t||''))}</p>${it.blocks?body(it):it.missed?`<p>${esc(it.missed)}</p>`:''}`;
    return `<div class="tc rc rc-say" data-card="${k}">${inside}${again>=0?`<div class="rc-again">${b('next:'+again,esc(it.next[again].label),'tc-no',see(k).busy?' disabled':'')}</div>`:''}</div>`;
  }
  /* 휴대폰 폭의 화면은 글을 통째로 다시 놓으므로, 놓은 뒤에 한 번 글 꼴을 입힌다(넓은 화면은 conversation.js 의 dressAnswers) */
  function dress(root){
    for(const el of root.querySelectorAll('.rc-movie[data-k]'))if(!el.childElementCount){
      const box=mediaListEl(JSON.parse(el.dataset.k),{compact:true});
      if(box){el._rich=el.dataset.k;el.append(box)}
    }
    for(const el of root.querySelectorAll('.rc-body[data-rich]'))if(!el._rich){ el._rich=1;const plain=el.textContent;try{ richInto(el,JSON.parse(el.dataset.rich)) }catch{ el.textContent=plain } }
  }
  /* 카드만 읽어도 결과를 알 수 있게: 이름과 내용의 표 */
  const facts=it=>list(it.points).length?`<dl class="rc-facts">${it.points.map(p=>`<dt>${esc(p.name)}</dt><dd>${esc(p.text)}</dd>`).join('')}</dl>`:'';
  /* 다음 할 일은 카드 맨 아래에. 맨 앞의 것이 오른쪽 밝은 단추, 왼쪽은 안 하고 넘어가기(pass), 나머지는 작은 글. 넘어갈 것이 없으면(링크만 있을 때) 둘째가 왼쪽이다.
     위 줄에 밝은 단추가 있으면 여기는 모두 옅다 */
  function nexts(it,b,off){
    const act=(n,i,cls)=>b('next:'+i,esc(n.label),cls,off), all=list(it.next);
    if(!all.length)return '';
    const led=list(it.lines).some(l=>list(l.acts).length>1||list(l.acts).some(a=>a.main)), left=it.pass?1:2;
    const no=it.pass?b('pass',esc(it.pass.label),'tc-no',off):all[1]?act(all[1],1,'tc-no'):'';
    return turnCard.pair(no,act(all[0],0,led?'tc-no':'tc-main'),all.slice(left).map((n,i)=>act(n,i+left,'')));
  }
  const lines=(it,b,off,but=-1)=>list(it.lines).map((l,i)=>i===but?'':line(l,i,b,off)).join('');
  /* 한 줄에 딸린 단추 둘: 나아가는 것이 오른쪽 */
  function decide(l,i,b,off){
    const act=(a,cls)=>b(`act:${i}:${a.n}`,esc(a.label),cls,off), [main,no,...rest]=list(l.acts).map((a,n)=>({...a,n}));
    return main?turnCard.pair(no?act(no,'tc-no'):'',act(main,'tc-main'),rest.map(a=>act(a,''))):'';
  }
  /* 멈춰 있는 까닭, 원본에 들어갔는지, 답이 없어 건너뛰었는지. 단추가 하나면 같은 줄 오른쪽 끝, 둘이면 아랫줄 */
  function line(l,i,b,off){
    /* 누르면 열리는 것(open: 바뀐 것, PR)이 있으면 줄 자체가 단추다 */
    const said=`<span>${esc(l.text)}</span>${l.note?`<small>${esc(l.note)}</small>`:''}`, name=l.open?b(`${l.open}:${i}`,said+ic('fwd'),'rc-go'):said;
    const acts=list(l.acts), one=acts.length===1&&acts[0];
    return `<div class="rc-line ${esc(l.state)}">${MARK[l.state]||MARK.off}${name}${one?b(`act:${i}:0`,esc(one.label),one.main?'tc-main':'tc-soft',off):''}</div>${l.line?`<p class="rc-sub">${esc(l.line)}</p>`:''}
      ${acts.length>1?decide(l,i,b,off):''}`;
  }
  /* 완주: 접힌 줄은 지금 하는 것과 몇 개나 됐는지. 펼치면 기준마다 되는지, 누르면 무엇을 해 봤는지와 그때의 화면 */
  function finish(f,s,b,off){
    const mark=f.state==='working'?MARK.run:f.state==='done'?MARK.in:f.state==='left'?MARK.held:MARK.off;
    const same=list(f.rows).every(r=>r.note===f.rows[0].note);   // 줄마다 같은 말이면 되풀이하지 않는다
    const rows=list(f.rows).map((r,i)=>{
      const src=s.lost?.[r.shot]?'':safe(String(r.shot||'')), proof=r.how||src, on=proof&&s.rows?.[i], row=`${r.mark==='pass'?MARK.in:MARK.off}<b>${esc(r.text)}</b><small>${esc(same&&f.rows.length>1?'':r.note||'')}</small>`;
      return `<li>${proof?b('row:'+i,row+ic('chev'),'',`aria-expanded="${!!on}"`):`<div>${row}</div>`}${on?`<div class="rc-notes">${r.how?`<p>${esc(r.how)}</p>`:''}${src?`<div class="rc-pics">${b('proof:'+i,`<img alt="" src="${esc(src)}" loading="lazy">`,'','aria-label="확인한 화면 크게 보기"')}</div>`:''}</div>`:''}</li>`;
    }).join('');
    return `<div class="rc-fin">${b('fin',`${mark}<span role="status">${esc(f.say)}</span>${f.sum?`<small>${esc(f.sum)}</small>`:''}`+ic('chev'),'',`aria-expanded="${!!s.fin}"`)}
      ${s.fin?`<div class="rc-work"><ol>${rows}</ol>${quiet(f.acts,b,off)}</div>`:''}</div>`;
  }
  /* 펼쳤을 때만 보이는 단추: 멈추기, 지금 결과로 마치기 */
  const quiet=(acts,b,off)=>list(acts).length?`<div class="tc-small">${acts.map((a,i)=>b('quiet:'+i,esc(a.label),'',off)).join('')}</div>`:'';
  /* ---- 과정 한 줄 ---- */
  /* 짧은 막대와 단계 수, 걸린 시간. 누르면 그 줄은 제자리에 있고 바로 아래에 단계가 열린다. 단계를 누르면 위 막대의 그 칸만 밝다.
     steps [{name, desc, w 길이, cls 막대의 모양, end 오른쪽 끝, now 지금 단계}], text 막대 옆의 글, rest 단계 아래에 둘 것 */
  function way(s,b,{steps=[],lead='',text,rest='',more=''}){
    const on=i=>s.sel===i?' on':'';
    const bar=steps.length>1?`<span class="rc-bar" aria-hidden="true">${steps.map((x,i)=>`<i class="${x.cls||''}${on(i)}" style="flex-grow:${x.w}"></i>`).join('')}</span>`:lead;
    const rows=steps.map((x,i)=>`<li${x.now?' aria-current="step"':''}>${b('pick:'+i,`<b>${esc(x.name)}</b><small>${x.end||''}</small>${x.desc?`<span class="rc-did">${esc(x.desc)}</span>`:''}`,(x.cls==='no'?'no':'')+on(i),`aria-pressed="${s.sel===i}"`)}</li>`).join('');
    const line=rows||rest?b('fold',bar+text+ic('chev'),'',`aria-expanded="${!!s.open}"`):`<span class="rc-still">${bar}${text}</span>`;
    return `<div class="rc-way${s.open?' open':''}${s.sel==null?'':' lit'}"><div class="rc-top">${line}${more}</div>${rows||rest?`<div class="rc-fold"><div>${rows?`<ol>${rows}</ol>`:''}${rest}</div></div>`:''}</div>`;
  }
  const undot=t=>/[.!?]\s/.test(t)?t:String(t||'').replace(/([^.])\.$/,'$1');   // 한 문장이면 마침표 없이
  const parts=(...xs)=>xs.filter(Boolean).map(t=>`<span>${t}</span>`).join('');
  const deep=it=>list(it.process?.phases).length>1||list(it.process?.changes).length>0||list(it.process?.basis).length>0;   // 펼쳐 볼 것이 있는지
  /* 끝난 일: 지나온 단계와 한 일, 바뀐 것, 확인한 것, 맨 아래에 쓴 양과 작업 기록 */
  function past(it,s,b,more){
    const p=it.process||{}, ph=list(p.phases), time=String(it.foot||'').split(' · ')[0], busy=it.checking&&!it.fin&&!list(it.lines).some(l=>l.id==='hold')?it.checking:'';
    const many=ph.length>1, rich=deep(it);
    if(!busy&&!many&&!rich)return '';   // 한 단계로 끝나 펼칠 것이 없는 답에는 과정 줄을 두지 않는다
    const sec=ph.map(x=>+x.sec||0), all=sec.reduce((a,v)=>a+v,0), least=(all||ph.length)*.05;   // 아주 짧은 단계도 막대에서 보이게
    const steps=many?ph.map((x,i)=>({name:x.name||'단계',desc:undot(x.desc),w:all?Math.max(sec[i],least):1,end:esc(x.time||'')})):[];
    return way(s,b,{steps,more,lead:busy?MARK.run:'',text:busy?`<span role="status">${esc(busy)}</span>`:parts(many?ph.length+'단계':rich?'과정':'',esc(time)),rest:rich?under(p,s,b):''});
  }
  const num=n=>{
    const f=v=>(Math.round(v*10)/10).toFixed(1).replace(/\.0$/,'');
    for(const [size,unit] of plopI18n.lang()==='ko'?[[1e8,'억'],[1e4,'만']]:[[1e6,'M'],[1e3,'K']])if(n>=size)return f(n/size)+unit;
    return String(+n||0);
  };
  const share=v=>(v=+v)>0?(v<1?Math.max(.1,Math.round(v*10)/10):Math.round(v))+'%':'';
  function under(p,s,b){
    const u=p.used||{}, who=list(u.who).map(w=>[w.role==='일'?'':w.role,w.model||AIN[aiK(w.name)],w.effort].filter(Boolean).join(' '));
    const used=[...who,!share(u.five)&&!share(u.week)&&u.tokens&&'토큰 '+num(u.tokens),share(u.five)&&'5시간 한도 '+share(u.five),share(u.week)&&'이번 주 한도 '+share(u.week)].filter(Boolean);
    const part=(name,rows)=>rows.length?`<dt>${name}</dt><dd>${rows.map(r=>`<p>${r}</p>`).join('')}</dd>`:'';
    return `<dl>${part('바뀐 것',list(p.changes).map(c=>(c.before?`<s>${esc(c.before)}</s> → `:'')+esc(undot(c.after))))}${part('확인한 것',list(p.basis).map(t=>esc(undot(t))))}</dl>
      ${used.length||p.log?.url?`<div class="rc-used"><small>${esc(used.join(' · '))}</small>${p.log?.url?b('log','작업 기록'+ic('fwd')):''}</div>`:''}`;
  }

  const TICK='<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7"/></svg>';
  /* 하는 중인 일. 막대는 지난 단계까지 차고 지금 단계가 움직인다. 한 문장은 지금 하는 것, 멈췄으면 그 까닭. 물음 카드가 떠 있으면 그 물음이 한 문장이다 */
  const since=t=>{ const m=Math.floor((Date.now()/1000-t)/60);return t&&m>0&&m<600?m+'분째':'' };
  function step(it){
    const k=keyOf(it), s=see(k), b=maker(k), live=plopLiveJob(it.job), plan=plopActivePlan(it.plan,live), run=it.s==='r'||live?.status==='running';
    drawn.set(k,it);
    const off=s.busy?' disabled':'', hold=list(it.lines).findIndex(l=>l.id==='hold'), held=it.lines?.[hold], all=list(plan?.steps), title=it.t||'';
    const rest=HP7.paused.has(+it.job), me=!rest&&!held&&(it.waits||it.s==='m'), go=rest||held?'off':me?'me':run?'run':'off', ai=AIN[aiK(live?.engine||it.ai)]||'';
    // 진행으로 넘어갈 때만 펼친다. 같은 차례의 새 소식은 직접 접어 둔 상태를 바꾸지 않는다.
    if(s.phase!==go){s.phase=go;s.open=go==='run';s.sel=null}
    const now=rest?'멈췄어요':run&&!it.waits&&live?.now!==title&&live?.now||it.now||'', cur=all.findIndex(n=>n.s==='c'), at=cur<0&&(me||go==='run')?all.findIndex(n=>n.s!=='d'):cur;
    const steps=all.map((n,i)=>({name:n.t||'단계',desc:XV()?stepMetaText(n,live?.pick):'',w:1,now:i===at,cls:n.s==='d'?'':i===at?'now '+go:'no',end:n.s==='d'?TICK:i===at?{me:MARK.held,run:MARK.run}[go]||MARK.off:''}));
    const time=go==='run'?`<span data-rc-since="${+it.at||0}">${since(+it.at)}</span>`:'';
    const text=me?parts('내 차례'):(steps.length>1?parts(at<0?steps.length+'단계':`${steps.length}단계 중 ${at+1}단계`):time?'':parts('기다리는 중'))+time;
    const more=`<div class="rc-used"><small>${esc(ai)}</small>${list(it.acts).map((a,i)=>b('quiet:'+i,esc(a.label),'',off)).join('')}${b('job','자세히 보기'+ic('fwd'))}</div>`;
    const asked=me&&turnCard.asks(it.job), words=held?held.text:asked?'':now||all[at]?.t||(!run&&!rest&&!me?'차례가 되면 시작해요':title)||(run?'하는 중':'기다리는 중');
    // 펼친 목록에 현재 단계가 보이면 같은 제목은 접었을 때만 쓴다. 실제 새 소식과 물음은 항상 보인다.
    const current=go==='run'&&steps.length>1&&cur>=0&&all[cur].t;
    const brief=current&&(words===current||words==='계획을 세우는 중'||words==='Making a plan');
    const lead=brief?'<div class="rc-current">'+say(current,'',' role="status"')+'</div>':words?say(words,'',' role="status"'):'';
    return `<section class="tc flat rc rc-step${asked?' rc-wait':''}" data-card="${k}" data-focus="rc:${k}">${way(s,b,{steps,lead:me?MARK.held:run&&!rest?MARK.run:MARK.off,text,rest:more})}${lead}
      ${held?(held.line?`<p class="rc-rest">${esc(held.line)}</p>`:'')+decide(held,hold,b,off):''}${lines(it,b,off,hold)}</section>`;
  }

  /* ---- 누르기 ---- */
  /* 바로 하는 것은 카드 아래 단추로, 나머지는 … 안에. 링크로 보내기는 켜져 있을 때만 */
  const extras=it=>[...list(it.more).filter(n=>n.do==='share'?shOn():n.level!=='expert'||XV()),...it.process?.log?.url&&!deep(it)?[{label:'작업 기록',do:'log'}]:[]];
  function run(it,k,n,el){
    const job='/jobs/'+it.job;
    if(n.do==='link')return void window.open(safe(String(n.url||'')),'_blank','noopener');
    if(n.do==='share')return view().menu(el,[['얼마 동안 열어 둘까요'],...[[1,'하루'],[7,'7일'],[30,'30일']].map(([days,label])=>[label,()=>shMake(it.job,days)])]);
    if(n.do==='redo')return sheetModelConfig({id:it.job,title:it.t||'',engine:it.ai||'',rerun:true},el);
    if(n.do==='open')return view().changes(it.job);
    if(n.do==='log')return viewOpen({kind:'html',title:it.process.log.title||'작업 기록',name:'작업 기록.html',src:safe(it.process.log.url)});
    const [path,body={}]={follow:[job+'/followup',{text:n.text||n.label}],reply:['/msg/'+n.msg+'/reply',{option:n.option}],
      rerun:[job+'/config',{rerun:true}],retry:[job+'/retry'],post:[n.url,n.body]}[n.do]||[];
    if(!path)return;
    if(n.ask&&!el.dataset.sure)return view().menu(el,[[n.ask],[n.label,()=>{ el.dataset.sure='1';run(it,k,n,el);delete el.dataset.sure }]]);
    send(k,{path,body,quiet:n.id==='x_pr'});
  }
  /* 잘 되면 카드가 바뀌므로 알림 글은 안 됐을 때만 */
  async function send(k,call){
    const s=see(k);
    if(s.busy)return;
    s.busy=true;view().log();
    try{
      const r=turnCard.refused(await post(call.path,call.body||{},30000));
      if(call.undo)view().tell(r.say,()=>send(k,call.undo));
      else if(call.quiet&&r?.url)view().tell('PR을 만들었어요');
      else if(r?.url&&/^https:/.test(r.url))window.open(r.url,'_blank','noopener');
    }catch(e){ view().tell(e?.plop&&e.message||(e?.status===409?'이미 한 일이에요':'됐는지 확인하지 못했어요. 다시 눌러 주세요')) }
    s.busy=false;view().log();view().reload();
  }
  function light(el,s){
    const w=el.closest('.rc-way');
    w.classList.toggle('open',!!s.open);w.classList.toggle('lit',s.sel!=null);w.querySelector('[data-rc=fold]').ariaExpanded=!!s.open;
    w.querySelectorAll('.rc-bar i').forEach((e,i)=>e.classList.toggle('on',s.sel===i));
    w.querySelectorAll('ol button').forEach((e,i)=>{ e.classList.toggle('on',s.sel===i);e.ariaPressed=s.sel===i });
  }
  function press(el){
    const k=el.closest('[data-card]').dataset.card, it=drawn.get(k), s=see(k), page=k.startsWith('page:'), [what,i,n]=el.dataset.rc.split(':');
    if(!it)return;
    /* 펼치기와 단계 짚기는 다시 그리지 않고 그 자리에서. 누른 줄이 움직이지 않는다 */
    if(what==='fold'){ s.open=!s.open;s.sel=null;light(el,s) }
    if(what==='pick'){ s.sel=s.sel===+i?null:+i;light(el,s) }
    if(what==='all'){ s.all=true;view().log() }
    if(what==='draft-details'){ s.details=!s.details;view().log() }
    if(what==='fin'){ s.fin=!s.fin;view().log() }
    if(what==='row'){ s.rows={...s.rows,[i]:!s.rows?.[i]};view().log() }
    if(what==='proof'){ const one=r=>({kind:'image',title:r.text,name:r.text+'.png',src:safe(r.shot)});viewOpen({...one(it.fin.rows[i]),set:it.fin.rows.filter(r=>r.shot).map(one)}) }
    if(what==='quiet')send(k,(it.fin||it).acts[i].call);
    if(what==='pic')open(it,pieces(it,page).pics[i],page);
    if(what==='file')open(it,pieces(it,page).files[i],page);
    if(what==='beside')open(it,beside(it).files[i]);
    if(what==='log')run(it,k,{do:'log'},el);
    if(what==='job')view().job(it);
    if(what==='changes')view().changes(it.job);
    if(what==='pr'){ const l=it.lines[i];if(view().pr)view().pr(l.job);else window.open(safe(String(l.url||'')),'_blank','noopener') }
    if(what==='more')view().menu(el,extras(it).map(n=>[n.do==='share'?'링크로 보내기':n.label,()=>run(it,k,n,el)]));
    if(what==='next')run(it,k,it.next[i],el);
    if(what==='pass')send(k,it.pass);
    if(what==='act')send(k,it.lines[i].acts[n].call);
  }
  /* 대화의 맨 끝에 놓인 물음(ask). 그 앞에 붙은 과정 줄부터 한 덩이로 본다 */
  function asked(log,ask=log.querySelector('.tc-here')){
    const end=log.lastElementChild;
    if(!ask)return null;
    const step=ask===end?end.previousElementSibling:end;
    return {el:step?.matches('.rc-step')?step:ask,key:[...ask.querySelectorAll('[data-ref]')].map(c=>c.dataset.ref).join()};
  }
  /* 화면이 멈출 자리. 끝에 놓인 것(card)을 주면 그 처음이 맨 위에 오고, 짧아서 끝까지 다 보이면 끝 */
  function landing(scroll,card){
    const end=Math.max(0,scroll.scrollHeight-scroll.clientHeight);
    return card?Math.min(end,scroll.scrollTop+card.getBoundingClientRect().top-scroll.getBoundingClientRect().top-16):end;
  }
  /* 아직 확인하지 않은 결과(서버가 fresh 로 알린다). 보고 있는 동안 저마다 한 번만 그 처음으로 데려간다.
     read 받은 줄을 읽는다(opened 는 막 연 것), first 데려갈 맨 앞 결과, met 데려갔다, look 화면이 움직인 뒤 어디까지 보았는지 다시 셈한다,
     waiting 아직 보지 못한 것이 있다, half 보기 시작해 끝까지는 보지 않은 것, resume 그것을 이어서 본다 */
  function unread(){
    const known=new Set();
    let waits=[],tail='';
    const find=(log,k)=>log.querySelector(`[data-card="${k}"]`);
    const first=log=>{ for(const k of waits){ const el=find(log,k);if(el)return el } return null };
    const met=()=>{ tail=waits.at(-1)||tail;waits=[] };
    return {
      first,met,
      read(items,opened){
        if(opened){ known.clear();waits=[];tail='' }
        for(const it of items)if(it.kind==='result'){ const k=keyOf(it);if(it.fresh&&!known.has(k))waits.push(k);known.add(k) }
      },
      look(scroll,log){
        const end=scroll.getBoundingClientRect().bottom, el=first(log);
        if(!el||el.getBoundingClientRect().top<end-48)met();
        const last=tail&&find(log,tail);
        if(!last||last.getBoundingClientRect().bottom<=end+2)tail='';
      },
      get waiting(){ return waits.length>0 },
      get half(){ return tail },
      resume(k){ tail=k },
    };
  }
  let ticking=0;
  const roots=new Set();
  function listen(root){
    roots.add(root);
    ticking||=setInterval(()=>{ for(const r of roots)r.querySelectorAll('[data-rc-since]').forEach(el=>{ const t=since(+el.dataset.rcSince);if(el.textContent!==t)el.textContent=t }) },20000);
    root.addEventListener('click',e=>{
      const el=e.target.closest?.('[data-rc]');
      if(!el)return;
      e.preventDefault();e.stopImmediatePropagation();
      if(!el.disabled)press(el);
    },true);
    root.addEventListener('play',e=>mediaPlays(e.target),true);
    root.addEventListener('error',e=>{
      if(!e.target.matches?.('.rc-pics img'))return;
      const s=see(e.target.closest('[data-card]').dataset.card);
      s.lost={...s.lost,[e.target.getAttribute('src')]:1};view().log();
    },true);
  }
  /* 카드 모양을 바꾸는 이 화면의 것까지 담은 표. 같으면 다시 그리지 않는다 */
  const sign=(it,page)=>it.kind==='result'||it.kind==='step'?JSON.stringify([{...it,fresh:0},at.get(keyOf(it,page))]):'';
  return {html,body,report,called,dress,step,sign,listen,asked,landing,unread};
})();
