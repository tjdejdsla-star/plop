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
    const source=f=>shown.find(m=>f.url ? m.url===f.url||m.kind==='doc'&&m.url?.replace(/\/doc$/,'?raw=1')===f.url : m.name&&m.name===f.name);
    for(const m of shown){
      const play=/^(audio|video)$/.test(m.kind), thumb=m.thumb&&!lost[safe(m.thumb)]&&m.thumb;
      const photo=safe(String(play?m.play_url||m.url:thumb||(m.kind==='image'?m.url:'')||''));
      const focus=m.kind==='page'&&/^\/(?:done|jobs)\/\d+\/(?:show\/\d+\/)?thumb(?:\?|$)/.test(photo)&&!/[?&](?:focus|whole|strip)=/.test(photo);
      const src=focus?photo+(photo.includes('?')?'&':'?')+'focus=1':photo;
      if(src&&!lost[src]&&!had.has(m.url)){ (play?plays:pics).push({...m,src});took(m) }
    }
    for(const f of [...list(it.files).filter(f=>!f.draft_key||!it.drafts),...shown]){
      const m=source(f)||{};
      const mainText=f.kind==='doc'&&f.url==='/done/'+it.job+'/doc'||m.kind==='doc'&&m.main===true;
      if(had.has(f.url)||had.has(m.url)||(!f.url&&had.has(f.name)))continue;
      if(mainText&&(page||had.has('/jobs/'+it.job+'/file')))continue;
      files.push({...m,name:f.name||f.caption||{page:'화면',image:'그림'}[f.kind]||'전체 글',url:m.kind==='doc'?m.url:f.url||m.url,kind:m.kind||f.kind,preview:!page&&it.blocks&&m.edition?null:f.preview||m.preview});
      took(f); took(m);
    }
    return {pics,plays,files};
  }
  const viewAs=m=>SHOWN[m.kind]||(m.preview?'html':typeOf(m.name)[1]);
  function open(it,m,page){
    // 시안 묶음의 검토 창은 첫 안을 가리킬 수 있으니, 누른 문서의 주소를 직접 연다.
    if(!page&&!it.drafts&&m.kind!=='image'&&(!m.url||new RegExp(`^/(jobs|done)/${it.job}/(file|doc)\\b`).test(m.url))&&view().own(it.job,it.line,m.url))return;
    if(!m.url)return openJobResult(it.job);
    const doc=m.kind==='doc', title=m.title||m.caption||called(m.name)||it.t||'결과', src=safe(m.preview&&!SHOWN[m.kind]?m.preview.replace('preview=1','preview=html'):m.url);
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
  const called=n=>{
    const own=/^플롭-\d+-(.+?)(\.\w+)?$/.exec((n||'').normalize('NFC'));
    if(!own)return n;
    const title=own[1].replace(/[-_]+/g,' ').trim();
    return title.replace(/(?:^| )앱고칠거리$/, ' 앱 수정 안내').trim().replace(/^진행줄(?= |$)/,'진행 줄');
  };
  const fileHint=m=>{
    const suffix=(/\.([a-z0-9]+)$/i.exec(m.name||'')?.[1]||'').toLowerCase();
    const kind={md:'문서',txt:'텍스트',docx:'워드 문서',doc:'워드 문서',hwpx:'한글 문서',hwp:'한글 문서',csv:'표',tsv:'표',xlsx:'표',zip:'압축 파일'}[suffix]
      ||{html:'웹 문서',pdf:'PDF',image:'그림',video:'영상',audio:'소리',text:'텍스트'}[viewAs(m)]||'파일';
    return kind+(m.url&&!viewAs(m)?' 다운로드':' 열기');
  };
  // 가운데만 줄인다. 끝의 버전·확장자·동명 파일 번호는 한 덩어리로 남긴다.
  const letters=typeof Intl.Segmenter==='function'?new Intl.Segmenter(undefined,{granularity:'grapheme'}):null;
  function fileName(label){
    const chars=letters?Array.from(letters.segment(label),x=>x.segment):Array.from(label);
    if(chars.length<=10)return esc(label);
    const end=/\.[a-z0-9]{1,8}(?: \(\d+\))?$/i.exec(label)?.[0]||'';
    const keep=Math.min(chars.length-3,Math.max(end.length+3,Math.min(12,Math.ceil(chars.length*.44))));
    let cut=chars.length-keep;
    // 버전 앞의 낱말은 가능하면 통째로 남긴다.
    const space=chars.slice(cut,chars.length-end.length-2).findIndex(c=>/[\s_-]/.test(c));
    if(space>=0&&space<5&&!/[\s_-]/.test(chars[cut-1]))cut+=space+1;
    else if(space<0&&cut>6){
      const prev=chars.slice(cut-3,cut).findLastIndex(c=>/[\s_-]/.test(c));
      if(prev>=0)cut-=2-prev;
    }
    return `<bdi>${esc(chars.slice(0,cut).join(''))}</bdi><bdi>${esc(chars.slice(cut).join(''))}</bdi>`;
  }
  const fileRows=(files,b,what='file')=>{
    const names=files.map(m=>called(m.name)), counts=new Map(), seen=new Map();
    for(const name of names)counts.set(name,(counts.get(name)||0)+1);
    return files.map((m,i)=>{
      const name=names[i], n=(seen.get(name)||0)+1;
      seen.set(name,n);
      const label=counts.get(name)>1?name+' ('+n+')':name;
      const hint=esc(fileHint(m)), detail=`data-hint="${hint}" aria-description="${hint}" title="${esc(m.name||label)}"`;
      const row=ic(m.kind==='page'?'webwin':typeOf(m.name)[2])+`<span>${fileName(label)}</span>`;
      return m.url&&!viewAs(m)?`<a class="rc-file" href="${esc(safe(m.url)+(m.url.includes('?')?'&':'?')+'download=1')}" download aria-label="${esc(label)} 다운로드" ${detail}>${row}${ic('up','rc-down')}</a>`:b(what+':'+i,row+ic('fwd'),'rc-file',detail+` data-preview-src="${esc(m.url||'')}" aria-label="${esc(label)}"`);
    }).join('');
  };
  // 한 작업의 시안만 모은다. 함께 만든 다른 그림, 음성, 첨부 파일은 원래 자리에 남긴다.
  // 되돌리기 안내도 목록에 남는다. 아직 답을 기다리는 질문의 시안만 결과에서 뺀다.
  const hasOutputs=it=>it.latest!==false&&it.job&&(it.blocks||it.show||it.files||it.drafts);
  const choosing=x=>turnCard.comparing(x.card)&&turnCard.waits(x);
  function comparing(it,turns){
    if(!hasOutputs(it))return;
    return (turns||turnCard.list()).find(x=>x.card.ref==='job:'+it.job&&choosing(x))?.card;
  }
  // 같은 일에서도 다음 주제를 고르면 결과에서 빠지는 파일이 바뀐다.
  function draftSign(items){
    const refs=new Set(list(items).filter(it=>it?.kind==='result'&&it.relay!==true&&hasOutputs(it)).map(it=>'job:'+it.job));
    if(!refs.size)return '';
    return JSON.stringify(turnCard.list().filter(x=>refs.has(x.card.ref)&&choosing(x))
      .map(({card})=>[card.ref,card.picks.map(a=>a.pic.url)]));
  }
  function isDraft(m,c){
    const job=c.ref.slice(4);
    if(!m?.url||/^(audio|video)$/.test(m.kind))return false;
    if(c.picks.some(a=>a.pic.url===m.url))return true;
    return m.url===`/jobs/${job}/file`&&m.thumb===`/done/${job}/thumb`;
  }
  function withoutPicks(it,c){
    if(!c||it.drafts)return it;
    const keep=m=>!isDraft(m,c);
    return {...it,show:list(it.show).filter(keep),files:list(it.files).filter(keep)};
  }
  // 고르기와 별개로 지난 안을 다시 볼 수 있다. 같은 주제의 선택 카드가 열려 있으면 한 번만 보인다.
  const picking=c=>new Set(list(c?.picks).map(a=>a.pic?.url));
  const liveHere=(it,c)=>{ const out=picking(c);return draftRounds.items(it,{}).some(a=>a.file?.url&&!out.has(a.file.url)) };
  function draftFiles(it,b,c,s){
    const groups=new Map(),seen=picking(c), old=draftRounds.old(it,s), rounds=draftRounds.button(it,s,b,liveHere(it,c));
    for(const a of draftRounds.items(it,s)){
      const url=a.file?.url;
      if(!url||seen.has(url))continue;
      seen.add(url);
      const group=a.group||'시안';
      if(!groups.has(group))groups.set(group,[]);
      groups.get(group).push(a);
    }
    if(!groups.size)return rounds;
    const image=a=>a.thumb||(a.file.kind==='image'?a.file.url:'');
    const tile=a=>{
      const src=image(a),key=esc(a.key),name=esc(a.name||a.key+'안');
      const chosen=!old&&(list(it.drafts.choices).includes(a.key)||it.drafts.picked===a.key);
      const label=key+'안 · '+name;
      const alt=esc(!src?'원본 열기':mediaCommand(a.file).text);
      const top=src?`<span class="rc-draft-picture"><img alt="" loading="lazy" decoding="async" src="${esc(safe(src))}"${/^(page|html)$/.test(a.file.kind)?' data-web':''}><span class="md-action" aria-hidden="true">${mediaSymbol(a.file)}</span></span>`:'';
      const foot=`<span class="rc-draft-caption"><b>${label}${chosen?ic('check'):''}</b>${a.desc?'<small>'+esc(a.desc)+'</small>':''}</span>`;
      return b('preview:'+key,top+foot,'rc-draft-card',`aria-label="${label}${chosen?', 고른 시안':''}, ${alt}"`);
    };
    const one=rounds&&groups.size===1&&groups.has('시안');   // 판의 이름이 곧 제목이다
    return '<div class="rc-drafts">'+rounds+[...groups].map(([group,items])=>{
      // 그림이 없는 순수 문서만 있으면 기존의 짧은 목록을 유지한다.
      if(!items.some(image))return b('draft:'+esc(items[0].key),ic('doc')+'<span>'+esc(group)+'</span>'+ic('chev'),'rc-file','aria-haspopup="menu"');
      const title=esc(group);
      return `<div class="rc-draft-group">${one?'':`<div class="rc-group">${title}</div>`}<div class="rc-draft-rail" role="group" aria-label="${title}" style="--cols:${Math.min(items.length,4)}">${items.map(tile).join('')}</div></div>`;
    }).join('')+'</div>';
  }
  function html(it,{page=false}={}){
    const k=keyOf(it,page), s=see(k), b=maker(k), off=s.busy?' disabled':'';
    const c=!page&&comparing(it);
    if(!it.blocks)it=withoutPicks(it,c);
    drawn.set(k,it);
    const more=extras(it).length?b('more',ic('more'),'rc-more','aria-label="더 보기" aria-haspopup="menu"'):'', way=past(it,s,b,more);
    return `<section class="tc flat rc" data-card="${k}" data-focus="rc:${k}">${way}${say(it.head||it.t||'',way?'':more)}
      ${it.blocks&&!page?body(it,c):stack(it,b,c,s,plain(it,{k,b,page}))}${lines(it,b,off)}${it.fin?finish(it.fin,s,b,off):''}${nexts(it,b,off)}</section>`;
  }
  /* 지금 시안은 글보다 먼저, 앞 판만 있으면 맨 끝에 둔다 */
  const stack=(it,b,c,s,rest)=>liveHere(it,c)?draftFiles(it,b,c,s)+rest:rest+draftFiles(it,b,c,s);
  const bare=t=>t.replace(/([^.])\.$/,'$1');   // 제목처럼 서는 한 문장에는 마침표가 없다
  /* 가장 크게 읽히는 한 문장. 이어지는 말은 본문으로 */
  function say(text,more='',role=''){
    const [,first,rest='']=/^([^\n]{8,}?[^\d\s][.!?])\s+(\S[^]*)$/.exec(text)||[,text];
    return `<div class="rc-head"><p class="rc-lead${first.length>64?' long':''}"${role}>${turnCard.heading(bare(first))}</p>${more}</div>${rest?`<p class="rc-rest">${esc(rest)}</p>`:''}`;
  }
  // 목록의 작은 그림을 눌렀을 때 좁은 대화의 같은 화면으로 한 번만 이동한다.
  let requestedPage;
  function showRequestedPage(){
    if(!requestedPage||performance.now()>requestedPage.until){requestedPage=null;return}
    // 휴대폰 대화는 본문에, 작업실은 자체 루트에 그린다.
    for(const root of [document,...roots]){
      const target=[...root.querySelectorAll('.rc-pics.pages img[data-rc-thumb]')].find(img=>
        img.dataset.rcThumb===requestedPage.path&&img.clientWidth&&!img.closest('[inert],[data-gone]'));
      if(!target)continue;
      const rail=target.closest('.rc-pics'),item=target.closest('button');
      if(rail.scrollWidth>rail.clientWidth+1){
        const frame=rail.getBoundingClientRect(),cell=item.getBoundingClientRect();
        rail.scrollTo({left:rail.scrollLeft+cell.left-frame.left-(frame.width-cell.width)/2,behavior:'instant'});
      }
      requestedPage=null;
      break;
    }
  }
  function pictures(pics,b,what='pic'){
    const name=m=>esc(m.caption||m.title||(m.kind==='image'?m.word:m.name)||'그림');
    const pages=pics.length>1&&pics.every(p=>p.kind==='page'&&p.interaction!=='listen'&&p.thumb);
    if(pages&&requestedPage)requestAnimationFrame(showRequestedPage);
    const shots=pics.map((m,i)=>b(what+':'+i,`<img alt="" src="${esc(m.src)}" loading="lazy"${m.kind==='page'?' data-page data-rc-thumb="'+esc(String(m.thumb||'').split('?')[0])+'"':m.kind==='image'&&m.src===safe(m.url)?' data-photo':''}>${m.word||pics.length>1&&m.caption?`<small>${m.word||esc(m.caption)}</small>`:''}`,'',`aria-label="${name(m)} 크게 보기"`)).join('');
    return shots?`<div class="rc-pics${pages?' two pages':pics.length>1?' two':''}">${shots}</div>`:'';
  }
  /* 글(blocks)이 없는 옛 결과의 속: 이름 붙인 표, 결과물, 못 한 것 */
  function plain(it,{k,b,page}){
    const {pics,plays,files}=pieces(it,page), text=page?[]:list(it.preview).slice(0,3);
    return `${facts(it)}${pictures(pics,b)}${plays.map(player).join('')}
      ${text.length?`<div class="rc-text">${text.map(t=>`<p>${esc(t)}</p>`).join('')}</div>`:''}${fileRows(files,b)}${it.missed?`<p class="rc-rest">${esc(it.missed)}</p>`:''}`;
  }
  /* 결과의 속. 일한 AI 가 내용에 맞게 쓴 글과 그림(서버 saying.py 의 blocks)이라 정해진 틀이 없다. 글 꼴은 대화의 답과 같은 길(richtalk.js 의 richInto)로 입힌다.
     길면 앞부분만 보이고 이어서 편다 */
  const LONG=1200, size=b=>(b.text||'').length+(b.graph||b.glance?200:list(b.rows).flat().join('').length)+(b.t==='pics'?200:0);
  /* 본문에 이미 나온 결과물만 뺀다. 설명이 없는 첨부와 전후 사진의 나머지 한 장도 남긴다. */
  function beside(it){
    const told=new Set(list(it.blocks).flatMap(x=>x.t==='pics'
      ?list(x.items).map(p=>p.url):list(x.t==='cards'?x.items:x.versus).map(p=>p.photo)).filter(Boolean));
    const {pics,plays,files}=pieces(it), extra=m=>!told.has(m.url);
    return {pics:pics.filter(extra),plays:plays.filter(extra),files:files.filter(extra)};
  }
  function body(it,c=comparing(it)){
    const k=keyOf(it), s=see(k), b=maker(k);
    it=withoutPicks(it,c);
    const {pics,plays,files}=beside(it);
    const all=c&&!it.drafts?list(it.blocks).flatMap(x=>{
      if(x.t!=='pics')return [x];
      const items=list(x.items).filter(m=>!isDraft(m,c));
      return items.length?[{...x,items}]:[];
    }):list(it.blocks);
    drawn.set(k,it);
    const split=c||it.drafts?.items?.length;
    const media=split?all.filter(x=>x.t==='pics'):[];
    const notes=split?all.filter(x=>x.t!=='pics'):all;
    let sum=0, cut=notes.findIndex(x=>(sum+=size(x))>LONG)+1;
    if(!cut||cut>=notes.length-1||s.all)cut=notes.length;
    const details=split&&notes.length?b('draft-details',(s.details?'설명 접기':'설명 보기')+ic('chev'),'rc-all',`aria-expanded="${!!s.details}"`):'';
    const shown=details&&!s.details?[]:notes.slice(0,cut);
    const rest=shown.length&&cut<notes.length?notes.slice(cut).filter(x=>/^(pics|cards)$/.test(x.t)):[];
    const mediaHtml=media.length?`<div class="answer rc-body" data-focus="rbm:${k}" data-rich="${esc(JSON.stringify(media))}"></div>`:'';
    const notesHtml=shown.length?`<div class="answer rc-body" data-focus="rb:${k}" data-rich="${esc(JSON.stringify(shown))}"${rest.length?` data-rest="${esc(JSON.stringify(rest))}"`:''}>${esc(shown.map(x=>x.text||'').filter(Boolean).join('\n\n'))}</div>`:'';
    const other=pictures(pics,b,'beside-pic')+plays.map(player).join('')+fileRows(files,b,'beside');
    const title=t=>`<div class="rc-group">${t}</div>`;
    return stack(it,b,c,s,(split&&(mediaHtml||other)?title('함께 만든 결과물'):'')+mediaHtml+(split?other:'')+details+notesHtml+(shown.length&&cut<notes.length?b('all','이어서 보기'+ic('chev'),'rc-all'):'')+(split?'':other));
  }
  /* 프로젝트 대화에는 설명 없이 결과물만 도착할 수도 있다. */
  function report(it,turns){
    const k=keyOf(it), b=maker(k), again=it.failed?list(it.next).findIndex(n=>/^(retry|rerun)$/.test(n.do)):-1;
    drawn.set(k,it);
    // 이 대화에 실제로 놓이는 선택 카드의 시안만 결과 목록과 겹친다.
    const content=it.blocks||it.drafts||it.past_drafts||list(it.files).length||list(it.show).length?body(it,comparing(it,turns)||null):'';
    const missed=!list(it.blocks).length&&it.missed?`<p>${esc(it.missed)}</p>`:'';
    const resume=it.drafts?.resume===true&&!draftRounds.old(it,see(k))&&!comparing(it,turns)?turnCard.pair('',b('resume-drafts','시안 다시 고르기','tc-main',see(k).busy?' disabled':''),[]):'';
    const inside=`<p class="rc-told">${esc(bare(it.head||it.t||''))}</p>${content}${missed}${resume}`;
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
    const preview=all.filter(n=>n.do==='follow'&&/^next\d+$/.test(n.id)&&n.text?.trim()&&n.text.trim()!==n.label)
      .map(n=>'<div class="rc-request"><small>'+esc(all.length===1?'이어서 맡길 일':n.label)+'</small>'+esc(n.text.trim())+'</div>').join('');
    return preview+turnCard.pair(no,act(all[0],0,led?'tc-no':'tc-main'),all.slice(left).map((n,i)=>act(n,i+left,'')));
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
  // 이전 본체에서 넘어온 결과도 원문을 그대로 두고 제목만 짧게 읽는다.
  const checkLabel=r=>{
    if(r.label)return r.label;
    const text=String(r.text||'').trim();
    const main=text.replace(/^\[(?:plop|플롭)\s*고치기\]\s*/i,'').split(/\s*\(원문[:：]/)[0].trim()||text;
    const chars=Array.from(main);
    if(chars.length<=34)return main;
    const short=chars.slice(0,33).join(''), at=short.lastIndexOf(' ');
    return (at>=18?short.slice(0,at):short).trimEnd()+'…';
  };
  function checkState(r){
    if(r.mark==='pass')return ['passed',MARK.in,'통과'];
    if(/중$/.test(r.note||''))return ['checking',MARK.run, r.note==='확인하는 중'?'확인 중':r.note];
    if(r.mark==='fail')return ['failed',ic('x'),'안 됨'];
    if(r.mark==='human')return ['human',ic('checkEye'),'직접 확인'];
    return ['pending',MARK.off,r.note||'대기'];
  }
  function finish(f,s,b,off){
    const mark=f.state==='working'?MARK.run:f.state==='done'?MARK.in:f.state==='left'?MARK.held:MARK.off;
    const rows=list(f.rows).map((r,i)=>{
      const [state,icon,status]=checkState(r), label=checkLabel(r), full=label!==r.text;
      const src=s.lost?.[r.shot]?'':safe(String(r.shot||'')), proof=full||r.how||src, on=proof&&s.rows?.[i];
      const row=`<span class="rc-indicator" aria-hidden="true">${icon}</span><b>${esc(label)}</b><small>${esc(status)}</small>`;
      const resolve=list(r.acts).map((a,n)=>b('check:'+i+':'+n,esc(a.label),'',off)).join('');
      const controls=resolve?`<div class="tc-small rc-answers" role="group" aria-label="${esc(label)}">${resolve}</div>`:'';
      return `<li class="rc-${state}">${proof?b('row:'+i,row+ic('chev'),'',`aria-expanded="${!!on}"`):`<div>${row}</div>`}${on?`<div class="rc-notes">${full?`<p class="rc-original">${esc(r.text)}</p>`:''}${r.how?`<p>${esc(r.how)}</p>`:''}${src?`<div class="rc-pics">${b('proof:'+i,`<img alt="" src="${esc(src)}" loading="lazy">`,'','aria-label="확인한 화면 크게 보기"')}</div>`:''}</div>`:''}${controls}</li>`;
    }).join('');
    const revision=+f.ver>1?`<p class="rc-version">결과 ${+f.ver}판${+f.round>0?' · '+Number(f.round)+'회 수정':''}</p>`:'';
    return `<div class="rc-fin">${b('fin',`${mark}<span role="status">${esc(f.say)}</span>${f.sum&&f.sum!==f.say?`<small>${esc(f.sum)}</small>`:''}`+ic('chev'),'',`aria-expanded="${!!s.fin}"`)}
      ${s.fin?`<div class="rc-work">${revision}<ol>${rows}</ol>${quiet(f.acts,b,off)}</div>`:''}</div>`;
  }
  /* 펼쳤을 때만 보이는 단추: 멈추기, 지금 결과로 마치기 */
  const quiet=(acts,b,off)=>list(acts).length?`<div class="tc-small">${acts.map((a,i)=>b('quiet:'+i,esc(a.label),'',off)).join('')}</div>`:'';
  /* ---- 과정 한 줄 ---- */
  /* 짧은 막대와 단계 수, 걸린 시간. 누르면 그 줄은 제자리에 있고 바로 아래에 단계가 열린다. 단계를 누르면 위 막대의 그 칸만 밝다.
     steps [{name, desc, w 길이, cls 막대의 모양, end 오른쪽 끝, now 지금 단계}], text 막대 옆의 글, rest 단계 아래에 둘 것 */
  function way(s,b,{steps=[],lead='',text,rest='',more='',caption=''}){
    const on=i=>s.sel===i?' on':'';
    const bar=steps.length>1?`<span class="rc-bar" aria-hidden="true">${steps.map((x,i)=>`<i class="${x.cls||''}${on(i)}" style="flex-grow:${x.w}"></i>`).join('')}</span>`:lead;
    const rows=steps.map((x,i)=>`<li${x.now?' aria-current="step"':''}>${b('pick:'+i,`<b>${esc(x.name)}</b><small>${x.end||''}</small>${x.desc?`<span class="rc-did">${esc(x.desc)}</span>`:''}`,(x.cls==='no'?'no':'')+on(i),`aria-pressed="${s.sel===i}"`)}</li>`).join('');
    const line=rows||rest?b('fold',bar+text+ic('chev'),'',`aria-expanded="${!!s.open}"`):`<span class="rc-still">${bar}${text}</span>`;
    return `<div class="rc-way${s.open?' open':''}${s.sel==null?'':' lit'}"><div class="rc-top">${line}${more}</div>${caption}${rows||rest?`<div class="rc-fold"><div>${rows?`<ol>${rows}</ol>`:''}${rest}</div></div>`:''}</div>`;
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
  const ROOMY=matchMedia('(min-width:600px)');   // 넓은 화면은 줄이지 않은 글을, 폰은 줄인 글을 보인다
  const since=(t,alone)=>{ const m=Math.floor((Date.now()/1000-t)/60);return t&&m>0&&m<600?m+'분째':alone?'하는 중':'' };
  function queuedTitle(it,live=plopLiveJob(it.job)){
    if(!live?.after_job||it.waits||it.s==='m'||HP7.paused.has(+it.job)||it.lines?.some(l=>l.id==='hold'))return '';
    if(live.status?live.status==='running':it.s==='r')return '';
    // 홈의 좁은 칸에 맞춰 줄이기 전의 이름을 쓴다.
    return live.full||live.title||it.t||'';
  }
  function step(it,{inLine=false,said=()=>false}={}){
    const k=keyOf(it), s=see(k), b=maker(k), live=plopLiveJob(it.job), plan=plopActivePlan(it.plan,live), run=live?.status?live.status==='running':it.s==='r';
    drawn.set(k,it);
    const off=s.busy?' disabled':'', hold=list(it.lines).findIndex(l=>l.id==='hold'), held=it.lines?.[hold], all=list(plan?.actual), title=it.t||'';
    const rest=HP7.paused.has(+it.job), me=!rest&&!held&&(it.waits||it.s==='m'), go=rest||held?'off':me?'me':run?'run':'off', ai=AIN[aiK(live?.engine||it.ai)]||'';
    const news=run&&!it.waits&&live?.now&&live.now!==title?live:it, now=rest?'멈췄어요':ROOMY.matches&&news.now_full||news.now||'';
    const at=go==='off'?-1:plan?.at??-1;
    const steps=all.map((n,i)=>({name:n.t||'단계',desc:XV()?stepMetaText(n,live?.pick):'',w:1,now:i===at,cls:n.s==='d'?'':i===at?'now '+go:'no',end:n.s==='d'?TICK:i===at?{me:MARK.held,run:MARK.run}[go]||MARK.off:''}));
    // 입력창에 단계 수가 없으면 첫 1분에도 접기 단추에 글을 남긴다.
    const alone=inLine&&steps.length<2;
    const time=go==='run'?`<span data-rc-since="${+it.at||0}"${alone?' data-rc-alone':''}>${since(+it.at,alone)}</span>`:'';
    const queued=queuedTitle(it,live);
    const caption=inLine&&queued?`<p class="rc-next">${esc(queued)}</p>`:'';
    const text=queued&&!inLine?`<span>다음</span><span class="rc-next" title="${esc(queued)}">${esc(queued)}</span>`:me?parts('내 차례'):(steps.length>1?parts(at<0?steps.length+'단계':`${steps.length}단계 중 ${at+1}단계`):time?'':parts('기다리는 중'))+time;
    const job=b('job','자세히 보기'+ic('fwd')), engine=`<small>${esc(ai)}</small>`;
    // 입력창에서는 단계가 없어도 작업을 열 수 있게 과정 줄 오른쪽에 둔다.
    const more=inLine?engine+job:'';
    const under=inLine?quiet(it.acts,b,off):`<div class="rc-used">${engine}${list(it.acts).map((a,i)=>b('quiet:'+i,esc(a.label),'',off)).join('')}${job}</div>`;
    const repeated=inLine&&!me&&!rest&&(it.told_wait||said(news));
    const asked=me&&turnCard.asks(it.job), words=repeated?'':held?held.text:asked?'':now||all[at]?.t||(!run&&!rest&&!me?'순서가 되면 시작해요':title)||(run?'하는 중':'기다리는 중');
    // 펼친 목록에 현재 단계가 보이면 같은 제목은 접었을 때만 쓴다. 실제 새 소식과 물음은 항상 보인다.
    const current=go==='run'&&all[at]?.t;
    const brief=current&&(plopSameStep(current,words)||words===title||words==='계획을 세우는 중'||words==='Making a plan');
    // 단계 이름만으로 충분하면 처음엔 한 줄로. 이후에는 직접 접고 펼친 상태를 지킨다.
    if(s.phase!==go){s.phase=go;s.open=go==='run'&&!brief;s.sel=null}
    const status=' role="status"'+(go==='run'?' data-progress-light':'');
    const stage=current?'<div class="rc-current">'+(brief?say(current,'',status):'<span class="rc-sub">'+esc(current)+'</span>')+'</div>':'';
    const lead=queued?'':stage+(!brief&&words?say(words,'',status):'');
    const mark=me?MARK.held:go==='run'&&(!steps.length||at>=0)?MARK.run:MARK.off;
    return `<section class="tc flat rc rc-step${asked?' rc-wait':''}" data-card="${k}" data-focus="rc:${k}">${way(s,b,{steps,lead:mark,text,rest:under,more,caption})}${lead}
      ${held?(held.line?`<p class="rc-rest">${esc(held.line)}</p>`:'')+decide(held,hold,b,off):''}${lines(it,b,off,hold)}</section>`;
  }

  /* ---- 누르기 ---- */
  /* 바로 하는 것은 카드 아래 단추로, 나머지는 … 안에. 링크로 보내기는 켜져 있을 때만 */
  const extras=it=>[...list(it.more).filter(n=>n.do==='share'?shOn():n.level!=='expert'||XV()),...it.process?.log?.url&&!deep(it)?[{label:'작업 기록',do:'log'}]:[]];
  const resumeTarget=(it,el)=>({job:it.job,host:el.closest('[slot]')?.assignedSlot?.getRootNode()||el.getRootNode()});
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
    send(k,{path,body,quiet:n.id==='x_pr',resume:n.id==='resume_drafts'&&resumeTarget(it,el)});
  }
  /* 잘 되면 카드가 바뀌므로 알림 글은 안 됐을 때만 */
  async function send(k,call){
    const s=see(k);
    if(s.busy)return;
    s.busy=true;view().log();
    try{
      const r=turnCard.refused(await post(call.path,call.body||{},30000));
      if(call.resume&&r?.ok){
        turnCard.reopenDraft(call.resume.job);
        focusDraft(call.resume);
      }
      if(call.undo)view().tell(r.say,()=>send(k,call.undo));
      else if(call.quiet&&r?.url)view().tell('PR을 만들었어요');
      else if(r?.url&&/^https:/.test(r.url))window.open(r.url,'_blank','noopener');
    }catch(e){ view().tell(e?.plop&&e.message||(e?.status===409?'이미 한 일이에요':'됐는지 확인하지 못했어요. 다시 눌러 주세요')) }
    s.busy=false;view().log();view().reload();
  }
  // ‘다시 고르기’로 방금 연 시안에만 이동한다. 기다리는 동안 직접 움직이면 그 자리에 둔다.
  function focusDraft({job,host}){
    // 스레드 글은 slot 안에, 선택은 바로 바깥에 그려질 수 있다.
    const scope=host.host?[host,host.host]:[host];
    const stop=new AbortController();
    let frame=0;
    const end=()=>{obs.disconnect();stop.abort();clearTimeout(timer);cancelAnimationFrame(frame)};
    const find=()=>{
      if(frame)return;
      frame=requestAnimationFrame(()=>{
        frame=0;
        const card=scope.flatMap(r=>[...r.querySelectorAll(`.tc[data-ref="job:${+job}"]`)]).find(el=>el.offsetWidth&&el.querySelector('.tc-drafts'));
        if(!card)return;
        end();
        if(thV?.contains(card)){
          thReading.forget();
          thReading.settle(landing(thV,card));
          return;
        }
        card.scrollIntoView({behavior:matchMedia('(prefers-reduced-motion:reduce)').matches?'instant':'smooth',block:'center',inline:'nearest'});
      });
    };
    const obs=new MutationObserver(find),timer=setTimeout(end,4500);
    for(const ev of ['pointerdown','wheel','keydown'])host.addEventListener(ev,end,{signal:stop.signal,capture:true,once:true});
    for(const r of scope)obs.observe(r,{childList:true,subtree:true});
    find();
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
    if(what==='resume-drafts'&&it.drafts?.resume===true&&!s.busy){
      send(k,{path:'/jobs/'+it.job+'/pick',body:{skip:false,round:it.drafts.round,shown:draftRounds.items(it,s).map(a=>a.key)},resume:resumeTarget(it,el)});
    }
    if(what==='preview'){
      const a=draftRounds.items(it,s).find(a=>a.key===i);
      if(a?.file?.url)open(it,{...a.file,title:a.name},page);
    }
    if(what==='rounds')view().menu(el,draftRounds.rows(it,s,i==='1',n=>{ s.round=n;view().log() }));
    if(what==='draft'){
      const items=draftRounds.items(it,s),first=items.find(a=>a.key===i);
      if(first)view().menu(el,items.filter(a=>a.group===first.group&&a.file?.url).map(a=>[
        a.key+' · '+a.name,()=>open(it,{...a.file,title:a.name},page)
      ]));
    }
    if(what==='fin'){ s.fin=!s.fin;view().log() }
    if(what==='row'){ s.rows={...s.rows,[i]:!s.rows?.[i]};view().log() }
    if(what==='proof'){ const one=r=>({kind:'image',title:r.text,name:r.text+'.png',src:safe(r.shot)});viewOpen({...one(it.fin.rows[i]),set:it.fin.rows.filter(r=>r.shot).map(one)}) }
    if(what==='check'){
      const call=it.fin?.rows?.[i]?.acts?.[n]?.call;
      if(call)send(k,call);
    }
    if(what==='quiet')send(k,(it.fin||it).acts[i].call);
    if(what==='pic')open(it,pieces(it,page).pics[i],page);
    if(what==='file')open(it,pieces(it,page).files[i],page);
    if(what==='beside-pic')open(it,beside(it).pics[i]);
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
     read 받은 줄을 읽는다(opened 는 막 연 것), first 데려갈 맨 앞 결과, came 방금 온 것 가운데 맨 앞, met 데려갔다,
     look 화면이 움직인 뒤 어디까지 보았는지 다시 셈한다, waiting 아직 보지 못한 것이 있다, half 보기 시작해 끝까지는 보지 않은 것, resume 그것을 이어서 본다 */
  function unread(){
    const known=new Set();
    let waits=[],late=[],tail='';
    const find=(log,k)=>log.querySelector(`[data-card="${k}"]`);
    const first=(log,keys=waits)=>{ for(const k of keys){ const el=find(log,k);if(el)return el } return null };
    const met=k=>{
      const i=waits.indexOf(k);
      if(i!==-1){tail=k;waits.splice(i,1)}
    };
    return {
      first,met,
      // 위를 읽는 동안 온 결과는 한 줄에 남을 뿐, 나중에 맨 아래로 내려가도 도로 끌고 가지 않는다.
      came:log=>first(log,late.filter(k=>waits.includes(k))),
      read(items,opened,resuming){
        if(opened){ known.clear();waits=[];tail='' }
        late=[];
        waits=waits.filter(k=>items.some(it=>it.kind==='result'&&keyOf(it)===k));
        for(const it of items)if(it.kind==='result'){
          const k=keyOf(it);
          // 같은 결과를 읽다가 잠깐 나간 사이에 읽음 처리가 늦어도 처음으로 튕기지 않는다.
          if(it.fresh&&!known.has(k)&&!(opened&&resuming===k)){ waits.push(k);late.push(k) }
          known.add(k)
        }
      },
      look(scroll,log){
        const {top,bottom:end}=scroll.getBoundingClientRect(),before=waits.length;
        for(const k of waits.slice()){
          const rect=find(log,k)?.getBoundingClientRect();
          if(rect&&rect.top>=top-2&&rect.top<end-48)met(k);
        }
        const last=tail&&find(log,tail);
        if(!last||last.getBoundingClientRect().bottom<=end+2)tail='';
        return waits.length!==before;
      },
      get pending(){return waits},
      get waiting(){ return waits.length>0 },
      get half(){ return tail },
      resume(k){ tail=k },
    };
  }
  let ticking=0;
  const roots=new Set();
  // 새 답을 그리는 사이에 결과 단추가 바뀌면 브라우저의 click이 사라질 수 있다.
  // 같은 결과의 같은 자료를 그 자리에서 짧게 눌렀을 때만 복구한다. 허용·선택·저장에는 관여하지 않는다.
  function keepPreviewTap(root){
    let pending;
    const target=e=>e.target.closest?.('button.rc-file[data-preview-src],button.rt-page[data-preview-src]');
    const same=(el,t)=>el?.isConnected&&!el.disabled&&el.closest('[data-card]')?.dataset.card===t.key&&
      el.dataset.previewSrc===t.src&&el.dataset.rc===t.action&&el.getAttribute('aria-label')===t.name;
    root.addEventListener('pointerdown',e=>{
      pending=null;
      const b=target(e),key=b?.closest('[data-card]')?.dataset.card,src=b?.dataset.previewSrc;
      if(e.isPrimary&&!e.button&&key&&src&&!b.disabled)pending={b,key,src,action:b.dataset.rc,name:b.getAttribute('aria-label'),
        id:e.pointerId,x:e.clientX,y:e.clientY,time:e.timeStamp};
    },true);
    root.addEventListener('pointercancel',()=>{pending=null},true);
    root.addEventListener('pointerup',e=>{
      const t=pending;pending=null;
      if(!t||t.b.isConnected||t.id!==e.pointerId||e.timeStamp-t.time>500||Math.hypot(e.clientX-t.x,e.clientY-t.y)>7)return;
      const next=target(e);
      if(!same(next,t))return;
      const gate=new AbortController(),stop=()=>gate.abort();
      for(const event of ['click','pointerdown','keydown','pagehide'])window.addEventListener(event,stop,{capture:true,signal:gate.signal});
      setTimeout(()=>{
        if(!gate.signal.aborted&&same(next,t)&&next.contains(root.elementFromPoint(t.x,t.y)))next.click();
        stop();
      },65);
    },true);
  }
  function listen(root){
    if(roots.has(root))return;
    roots.add(root);
    keepPreviewTap(root);
    ticking||=setInterval(()=>{ for(const r of roots)r.querySelectorAll('[data-rc-since]').forEach(el=>{
      const t=since(+el.dataset.rcSince,el.hasAttribute('data-rc-alone'));
      if(el.textContent!==t)el.textContent=t;
    }) },20000);
    root.addEventListener('click',e=>{
      const source=e.target.closest?.('.pjr button')?.querySelector('img[data-output-path]');
      if(source){
        requestedPage={path:source.dataset.outputPath,until:performance.now()+12000};
        requestAnimationFrame(showRequestedPage);
      }
      const el=e.target.closest?.('[data-rc]');
      if(!el)return;
      e.preventDefault();e.stopImmediatePropagation();
      if(!el.disabled)press(el);
    },true);
    root.addEventListener('play',e=>mediaPlays(e.target),true);
    root.addEventListener('load',e=>{
      const img=e.target;
      if(requestedPage&&img.matches?.('.rc-pics.pages img'))requestAnimationFrame(showRequestedPage);
      if(!img.matches?.('.rc-draft-picture img'))return;
      if(img.hasAttribute('data-web'))fitWebThumb(img);
      mediaTone(img,img.parentElement);
    },true);
    root.addEventListener('error',e=>{
      if(e.target.matches?.('.rc-draft-picture img')){
        const frame=e.target.parentElement;
        frame.classList.add('missing');
        frame.textContent='원본 열기';
        return;
      }
      if(!e.target.matches?.('.rc-pics img'))return;
      const original=e.target.getAttribute('data-rc-thumb');
      if(original&&/[?&]focus=1$/.test(e.target.getAttribute('src'))&&!e.target.hasAttribute('data-retried')){
        e.target.setAttribute('data-retried','');
        e.target.src=e.target.getAttribute('src').replace(/[?&]focus=1$/,'');
        return;
      }
      if(e.target.hasAttribute('data-photo')){
        const img=e.target,button=img.closest('button');
        if(!button)return;
        const action=button.dataset.rc,label=button.getAttribute('aria-label');
        const retry=()=>{
          button.dataset.rc=action;button.setAttribute('aria-label',label);button.onclick=null;
          const again=img.cloneNode();
          button.replaceChildren(again);
        };
        button.textContent='사진 다시 불러오기';
        button.removeAttribute('aria-label');
        button.removeAttribute('data-rc');
        button.onclick=retry;
        missingPhoto(img.src,button,()=>button.onclick===retry);
        return;
      }
      const s=see(e.target.closest('[data-card]').dataset.card);
      s.lost={...s.lost,[e.target.getAttribute('src')]:1};view().log();
    },true);
  }
  /* 카드 모양을 바꾸는 이 화면의 것까지 담은 표. 같으면 다시 그리지 않는다 */
  const sign=(it,page)=>it.kind==='result'||it.kind==='step'?JSON.stringify([{...it,fresh:0},at.get(keyOf(it,page))]):'';
  /* 눌러서 연 상세는 과정까지 펼쳐 둔다. 차례마다 처음 한 번만 하고, 그 뒤로는 직접 접은 대로 둔다. 새로 펼쳤으면 참 */
  const unfold=k=>{ const s=see(k); if(s.met===s.phase)return false; s.met=s.phase; return !s.open&&(s.open=true) };
  return {keyOf,html,body,report,called,dress,step,queuedTitle,sign,unfold,draftSign,listen,asked,landing,unread};
})();
