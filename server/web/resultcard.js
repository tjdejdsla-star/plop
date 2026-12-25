/* 결과 카드. 스레드와 결과 화면, 넓은 화면과 휴대폰 폭이 모두 이 한 장을 그린다: 결과 한두 문장, 결과물, 원본에 들어갔는지 같은 한 줄,
   다음 할 일, 완주의 기준, 접어 둔 과정. 하는 중인 일은 같은 모양의 작은 카드다. 무엇을 적고 무엇을 누를 수 있는지는 서버(onecard.py)가 정한다.
   다시 그리기, 알림, 여는 곳처럼 화면마다 다른 것은 내 차례 카드와 함께 쓴다(turnCard.view). */
const resultCard=(()=>{
  const at=new Map();      // 카드마다 이 화면에서 한 것: open 펼침, fin 펼친 기준의 표, rows 증거를 펼친 기준, busy 누른 단추를 보내는 중, lost 못 받은 그림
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
      files.push({...m,name:f.name||f.caption||{page:'화면',image:'그림'}[f.kind]||'전체 글',url:f.url||m.url,kind:m.kind||f.kind,preview:f.preview||m.preview});
      took(f);
    }
    return {pics,plays,files};
  }
  const viewAs=m=>SHOWN[m.kind]||(m.preview?'html':typeOf(m.name)[1]);
  function open(it,m,page){
    if(!page&&(!m.url||new RegExp(`^/(jobs|done)/${it.job}/(file|doc)\\b`).test(m.url))&&view().own(it.job))return;
    if(!m.url)return openJobResult(it.job);
    const doc=m.kind==='doc', title=m.title||m.caption||m.name||it.t||'결과', src=safe(m.preview&&!SHOWN[m.kind]?m.preview.replace('preview=1','preview=html'):m.url);
    viewOpen({kind:viewAs(m),title,name:m.save||m.name||title+'.html',src:doc?src+(src.includes('?')?'&':'?')+'html=1':src,thumb:safe(String(m.thumb||''))});
  }

  /* ---- 그리기 ---- */
  function html(it,{page=false}={}){
    const k=keyOf(it,page), s=see(k), b=maker(k), off=s.busy?' disabled':'', {pics,plays,files}=pieces(it,page), text=page?[]:list(it.preview).slice(0,3);
    drawn.set(k,it);
    const name=m=>esc(m.caption||m.title||(m.kind==='image'?m.word:m.name)||'그림');
    const shots=pics.map((m,i)=>b('pic:'+i,`<img alt="" src="${esc(m.src)}" loading="lazy">${m.word||pics.length>1&&m.caption?`<small>${m.word||esc(m.caption)}</small>`:''}`,'',`aria-label="${name(m)} 크게 보기"`)).join('');
    const player=m=>`<figure class="rc-play">${m.caption||m.name?`<figcaption>${name(m)}</figcaption>`:''}${m.kind==='audio'?`<audio controls preload="metadata" src="${esc(m.src)}"></audio>`:
      `<video controls playsinline preload="metadata" src="${esc(m.src)}"${m.thumb?` poster="${esc(safe(String(m.thumb)))}"`:''}></video>`}</figure>`;
    const file=(m,i)=>{
      const row=ic(m.kind==='page'?'webwin':typeOf(m.name)[2])+`<span>${esc(m.name)}</span>`;
      return m.url&&!viewAs(m)?`<a class="rc-file" href="${esc(safe(m.url)+(m.url.includes('?')?'&':'?')+'download=1')}" download aria-label="${esc(m.name)} 내려받기">${row}${ic('up','rc-down')}</a>`:b('file:'+i,row+ic('fwd'),'rc-file');
    };
    return `<section class="tc rc" data-card="${k}" data-focus="rc:${k}"><div class="rc-head"><p>${esc(it.head||it.t||'')}</p>${extras(it).length?b('more',ic('more'),'rc-more','aria-label="더 보기" aria-haspopup="menu"'):''}</div>
      ${facts(it)}${shots?`<div class="rc-pics${pics.length>1?' two':''}">${shots}</div>`:''}${plays.map(player).join('')}
      ${text.length?`<div class="rc-text">${text.map(t=>`<p>${esc(t)}</p>`).join('')}</div>`:''}${files.map(file).join('')}
      ${lines(it,b,off)}${it.fin?finish(it.fin,s,b,off):''}${foot(it,s,b)}${nexts(it,b,off)}</section>`;
  }
  /* 카드만 읽어도 결과를 알 수 있게: 이름과 내용의 표. 끝내지 못한 것은 늘 맨 아랫줄에 */
  function facts(it){
    const rows=[...list(it.points),...it.missed?[{name:'남은 것',text:it.missed}]:[]];
    return rows.length?`<dl class="rc-facts">${rows.map(p=>`<dt>${esc(p.name)}</dt><dd>${esc(p.text)}</dd>`).join('')}</dl>`:'';
  }
  /* 다음 할 일은 카드 맨 아래에. 맨 앞의 것이 오른쪽 밝은 단추, 둘째가 왼쪽, 나머지는 작은 글. 위 줄에 밝은 단추가 있으면 여기는 모두 옅다 */
  function nexts(it,b,off){
    const act=(n,i,cls)=>b('next:'+i,esc(n.label),cls,off), all=list(it.next), [,no,...rest]=all;
    if(!all.length)return '';
    const led=list(it.lines).some(l=>list(l.acts).length>1||list(l.acts).some(a=>a.main));
    return turnCard.pair(no?act(no,1,'tc-no'):'',act(all[0],0,led?'tc-no':'tc-main'),rest.map((n,i)=>act(n,i+2,'')));
  }
  const lines=(it,b,off)=>list(it.lines).map((l,i)=>line(l,i,b,off)).join('');
  /* 멈춰 있는 까닭, 원본에 들어갔는지, 답이 없어 건너뛰었는지. 단추가 하나면 같은 줄 오른쪽 끝, 둘이면 아랫줄 */
  function line(l,i,b,off){
    /* 누르면 열리는 것(open: 바뀐 것, PR)이 있으면 줄 자체가 단추다 */
    const said=`<span>${esc(l.text)}</span>${l.note?`<small>${esc(l.note)}</small>`:''}`, name=l.open?b(`${l.open}:${i}`,said+ic('fwd'),'rc-go'):said;
    const acts=list(l.acts).map((a,n)=>({...a,n})), one=acts.length===1, act=(a,cls)=>b(`act:${i}:${a.n}`,esc(a.label),cls,off), [main,...rest]=acts;
    return `<div class="rc-line ${esc(l.state)}">${MARK[l.state]||MARK.off}${name}${one?act(main,main.main?'tc-main':'tc-soft'):''}</div>${l.line?`<p class="rc-sub">${esc(l.line)}</p>`:''}
      ${acts.length>1?turnCard.pair(act(rest[0],'tc-no'),act(main,'tc-main'),rest.slice(1).map(a=>act(a,''))):''}`;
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
  function foot(it,s,b){
    if(it.checking&&(it.fin||list(it.lines).some(l=>l.id==='hold')))return '';
    if(it.checking)return `<div class="rc-foot"><span role="status">${MARK.run}${esc(it.checking)}</span></div>`;
    if(!it.process)return it.foot?`<div class="rc-foot"><span>${esc(it.foot)}</span></div>`:'';
    return `<div class="rc-foot">${b('fold',`<b>${esc(stepsOf(it.process))}</b><span>${esc(s.open&&list(it.process.used?.who).length?String(it.foot||'').split(' · ')[0]:it.foot||'')}</span>`+ic('chev'),'',`aria-expanded="${!!s.open}" aria-label="과정 ${s.open?'접기':'보기'}"`)}</div>${s.open?work(it.process,s,b):''}`;
  }
  /* 접어 둔 과정: 지나온 단계와 한 일, 바뀐 것, 확인한 것. 맨 아래에 쓴 양과 작업 기록 */
  const num=n=>{
    const f=v=>(Math.round(v*10)/10).toFixed(1).replace(/\.0$/,'');
    for(const [size,unit] of plopI18n.lang()==='ko'?[[1e8,'억'],[1e4,'만']]:[[1e6,'M'],[1e3,'K']])if(n>=size)return f(n/size)+unit;
    return String(+n||0);
  };
  const share=v=>(v=+v)>0?(v<1?Math.max(.1,Math.round(v*10)/10):Math.round(v))+'%':'';
  const stepsOf=p=>{ const n=list(p.phases).length;return n>1?`과정 ${n}단계`:'과정' };
  function work(p,s,b){
    const u=p.used||{}, ph=list(p.phases), sec=ph.map(x=>+x.sec||0), all=sec.reduce((a,v)=>a+v,0), top=ph.length>1&&Math.max(...sec)>=60?sec.indexOf(Math.max(...sec)):-1;   // 가장 오래 걸린 단계만 밝게
    const bar=top<0?'':`<div class="rc-span" aria-hidden="true">${sec.map((v,i)=>`<i${i===top?' class="on"':''} style="flex-grow:${Math.max(v/all,.01).toFixed(3)}"></i>`).join('')}</div>`;
    const steps=ph.map((x,i)=>`<li${i===top?' class="on"':''}><b>${esc(x.name||'단계')}</b><p>${esc(String(x.desc||'').replace(/^([^.]*)\.$/,'$1'))}</p><small>${esc(x.time||'')}</small></li>`).join('');
    const who=list(u.who).map(w=>[w.role==='일'?'':w.role,w.model||AIN[aiK(w.name)],w.effort].filter(Boolean).join(' '));
    const used=[...who,!share(u.five)&&!share(u.week)&&u.tokens&&'토큰 '+num(u.tokens),share(u.five)&&'5시간 한도 '+share(u.five),share(u.week)&&'이번 주 한도 '+share(u.week)].filter(Boolean);
    const part=(name,rows)=>rows.length?`<dt>${name}</dt><dd>${rows.map(r=>`<p>${r}</p>`).join('')}</dd>`:'';
    return `<div class="rc-work">${steps?`<div class="rc-table">${bar}<ol class="rc-steps">${steps}</ol></div>`:''}<dl>${part('바뀐 것',list(p.changes).map(c=>(c.before?`<s>${esc(c.before)}</s> → `:'')+esc(c.after)))}${part('확인한 것',list(p.basis).map(esc))}</dl>
      ${used.length||p.log?.url?`<div class="rc-used"><small>${esc(used.join(' · '))}</small>${p.log?.url?b('log','작업 기록'+ic('fwd')):''}</div>`:''}</div>`;
  }

  const TICK='<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3.5 8.5l3 3 6-7"/></svg>';
  /* 하는 중인 일. 끝난 과정과 같은 표에 지금 단계만 밝게, 표시는 오른쪽 끝에 하나씩. 맨 아랫줄은 자세한 화면을, 단추가 있으면 그 단추를 연다 */
  const since=t=>{ const m=Math.floor((Date.now()/1000-t)/60);return t&&m>0&&m<600?m+'분째':'' };
  function step(it){
    const k=keyOf(it), s=see(k), b=maker(k), live=plopLiveJob(it.job), plan=plopActivePlan(it.plan,live), run=it.s==='r'||live?.status==='running';
    drawn.set(k,it);
    const off=s.busy?' disabled':'', held=lines(it,b,off), acts=list(it.acts).length, all=list(plan?.steps), title=it.t||'';
    const rest=HP7.paused.has(+it.job), go=rest?'off':it.waits||it.s==='m'?'held':run?'run':'off', ai=AIN[aiK(live?.engine||it.ai)]||'';
    const now=held?'':rest?'멈췄어요':run&&!it.waits&&live?.now!==title&&live?.now||it.now||'';
    const row=(name,say,state,on)=>`<li${on?' class="on" aria-current="step"':state==='off'?' class="off"':''}><b>${esc(name)}</b><p>${esc(say===name?'':say)}</p><small>${state==='off'?'':state==='in'?TICK:MARK[state]}</small></li>`;
    const rows=all.length?all.map(n=>{ const on=n.s==='c';return row(n.t||'단계',[on&&now,XV()&&stepMetaText(n,live?.pick)].filter(Boolean).join(' · '),n.s==='d'?'in':on?go:'off',on) }).join(''):held?'':row(now||(run?'하는 중':'기다리는 중'),'',go,true);
    const foot=`<b>${all.length>1?`과정 ${all.length}단계`:'과정'}</b><span>${run?`<span data-rc-since="${+it.at||0}">${since(+it.at)}</span>`:''}${ai?`<span>${esc(ai)}</span>`:''}</span>`;
    return `<section class="tc rc rc-step" data-card="${k}" data-focus="rc:${k}"><div class="rc-head"><p role="status">${esc(title||now)}</p></div>${held}${rows?`<div class="rc-work"><div class="rc-table"><ol class="rc-steps">${rows}</ol></div></div>`:''}
      <div class="rc-foot">${acts?b('fold',foot+ic('chev'),'',`aria-expanded="${!!s.open}"`):b('job',foot+ic('fwd'),'','aria-label="자세히 보기"')}</div>${acts&&s.open?`<div class="rc-work">${quiet(it.acts,b,off)}${b('job','자세히 보기'+ic('fwd'))}</div>`:''}</section>`;
  }

  /* ---- 누르기 ---- */
  /* 바로 하는 것은 카드 아래 단추로, 나머지는 … 안에. 링크로 보내기는 켜져 있을 때만 */
  const extras=it=>list(it.more).filter(n=>n.do==='share'?shOn():n.level!=='expert'||XV());
  function run(it,k,n,el){
    const job='/jobs/'+it.job;
    if(n.do==='link')return void window.open(safe(String(n.url||'')),'_blank','noopener');
    if(n.do==='share')return view().menu(el,[['얼마 동안 열어 둘까요'],...[[1,'하루'],[7,'7일'],[30,'30일']].map(([days,label])=>[label,()=>shMake(it.job,days)])]);
    if(n.do==='redo')return sheetModelConfig({id:it.job,title:it.t||'',engine:it.ai||'',rerun:true},el);
    if(n.do==='open')return view().changes(it.job);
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
      if(call.quiet&&r?.url)view().tell('PR을 만들었어요');
      else if(r?.url&&/^https:/.test(r.url))window.open(r.url,'_blank','noopener');
    }catch(e){ view().tell(e?.plop&&e.message||(e?.status===409?'이미 한 일이에요':'됐는지 확인하지 못했어요. 다시 눌러 주세요')) }
    s.busy=false;view().log();view().reload();
  }
  function press(el){
    const k=el.closest('[data-card]').dataset.card, it=drawn.get(k), s=see(k), page=k.startsWith('page:'), [what,i,n]=el.dataset.rc.split(':');
    if(!it)return;
    if(what==='fold'){ s.open=!s.open;view().log() }
    if(what==='fin'){ s.fin=!s.fin;view().log() }
    if(what==='row'){ s.rows={...s.rows,[i]:!s.rows?.[i]};view().log() }
    if(what==='proof')viewOpen({kind:'image',title:it.fin.rows[i].text,name:it.fin.rows[i].text+'.png',src:safe(it.fin.rows[i].shot)});
    if(what==='quiet')send(k,(it.fin||it).acts[i].call);
    if(what==='pic')open(it,pieces(it,page).pics[i],page);
    if(what==='file')open(it,pieces(it,page).files[i],page);
    if(what==='log')viewOpen({kind:'html',title:it.process.log.title||'작업 기록',name:'작업 기록.html',src:safe(it.process.log.url)});
    if(what==='job')view().job(it);
    if(what==='changes')view().changes(it.job);
    if(what==='pr'){ const l=it.lines[i];if(view().pr)view().pr(l.job);else window.open(safe(String(l.url||'')),'_blank','noopener') }
    if(what==='more')view().menu(el,extras(it).map(n=>[n.do==='share'?'링크로 보내기':n.label,()=>run(it,k,n,el)]));
    if(what==='next')run(it,k,it.next[i],el);
    if(what==='act')send(k,it.lines[i].acts[n].call);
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
  const sign=(it,page)=>it.kind==='result'||it.kind==='step'?JSON.stringify([it,at.get(keyOf(it,page))]):'';
  return {html,step,sign,listen};
})();
