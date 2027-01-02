// 프로젝트 화면: 누른 자리에서 펼친다. 펼침은 그린 뒤에 얹어서, 다시 그려도 움직임이 끊기지 않는다.
const PJN=5;
function pjKeep(){ try{ localStorage.setItem('plopPjOpen',JSON.stringify(S.pjOpen)) }catch(_){} }
function pjLoad(n){
  jget('/threads?project='+encodeURIComponent(n===LOOSE?'-':n)+'&limit=40').then(r=>{
    if(Array.isArray(r?.threads)){ SW.lists[n]=r.threads; PC=null; kick(); }
  }).catch(()=>{});
}
// 딸린 줄이 없는 확인할 것은 그 밖의 일에 한 줄씩 둔다.
function pjLoose(){
  const refs=new Set(pendingRows().map(t=>t.need?.ref));
  return [
    ...looseAsks().map(a=>({act:'ask1',id:a.id,t:a.title||'확인',s:a.say&&a.say!==a.title?a.say:'내 차례'})),
    ...(D.mine||[]).filter(m=>!m.done&&!refs.has('mine:'+m.id)&&!((m.drafts||m._drafts)&&m.job!=null&&refs.has('job:'+m.job))).map(m=>({act:'pjmine',id:m.id,t:m.title,s:[dueWords(m.due),m.from?m.from+'에서':''].filter(Boolean).join(' · ')||'내 차례'})),
    ...inboxMessages().map(({m})=>({act:'pjmsg',id:m.id,t:inboxCopy(m).title,s:inboxFrom(m)}))
  ];
}
function pjList(){
  const P=projects();
  return !P.some(p=>p.loose)&&pjLoose().length?[...P,{n:LOOSE,threads:[],loose:true}]:P;
}
const pjSorted=p=>[...p.threads].sort((a,b)=>ORD[a.s]-ORD[b.s]);
// 새 결과는 사람이 눌러야 본 것이 되므로 저절로 고르지 않는다.
const pjFirst=p=>p&&pjSorted(p).find(t=>t.s!=='new');
// 목록의 표시: 노란 점 내 차례, 고리 하는 중, 검은 점 안 본 결과, 회색 네모 기다림·멈춤. 본 것은 없다.
const pjRest=t=>t.raw?.pending_app||t.raw?.queued||['wait','paused','later','apply'].includes(t.raw?.phase);
const pjMark=(s,rest)=>rest?'<i class="m-rest"></i>':s==='end'||!s?'':s==='run'?'<i class="m-turn"></i>':markOf({s});
const pjState=p=>p.loose&&pjLoose().length?'mine':pjSorted(p)[0]?.s;
const PJS={mine:'내 차례',run:'하는 중',new:'새 결과'};
// 서랍과 프로젝트는 같은 표시를 쓰고, 상태 이름은 화면 읽기에 남긴다.
function pjSignal(t,cls='mk'){
  const rest=pjRest(t);
  const label=!rest?PJS[t.s]:t.raw.pending_app?'반영 대기':({apply:'반영 대기',paused:'멈춤',later:'나중에'})[t.raw.phase]||'기다림';
  return label?`<span class="${cls}" role="img" aria-label="${label}">${pjMark(t.s,rest)}</span>`:'';
}
function pjNote(t){
  const note=t.s==='mine'?t.ask:t.s==='run'?workMeta(t).desc:'';
  return [t.t,PJS[t.s],'진행 중','기다림','멈춤'].includes(note?.trim())?'':note;
}
const pjCur=()=>{ const d=!narOn()&&selOf('projects'), p=d&&findT(d.id)[0]; return p?p.n:LOOSE; };

// 제목 밑의 작은 그림만 3:2로 받는다. 사진 원본 및 일반 미리 보기에는 영향을 주지 않는다.
function pjStripPath(src){
  const [base,query='']=String(src).split('?',2);
  const path=base.replace(/^\/jobs\/(\d+)\/file$/,'/done/$1/thumb').replace(/^\/done\/\d+\/show\/\d+$/,'$&/thumb');
  if(!/^\/(?:jobs|done)\/\d+\/(?:(?:(?:show\/\d+|draft\/[A-Za-z0-9-]+|preview\.pdf)\/)?thumb|shot\/\d+[ab])$/.test(path))return src;
  return path+'?'+(query?query+'&':'')+'strip=1';
}
function pjLoadShots(box){
  for(const img of box.querySelectorAll('.pjr img[data-src]')){
    const url=img.dataset.src;
    img.removeAttribute('data-src');
    img.onerror=()=>{
      const fallback=img.dataset.fallback;
      img.removeAttribute('data-fallback');
      if(fallback)img.src=fallback;
      else img.remove();
    };
    img.src=url;
  }
}
// 결과의 사진·문서·화면만. 썸네일이 없거나 깨지면 뒤에 깔린 문서 그림이 보인다.
function pjBenchShots(t,tree=false){
  if(!t.job||!['new','done'].includes(t.phase))return '';
  return pjShots({id:t.id,t:t.title,s:t.phase==='new'?'new':'end',raw:{end:{job:t.job}}},2,tree?'tree':'work');
}
function pjShots(t,max=2,area=''){
  const end=t.raw?.end, job=+(end?.job||t.raw?.result_job);
  if(!job||!['new','end'].includes(t.s))return '';
  const d=(D.done||[]).find(x=>+x.id===job), show=normShow(end?.show);
  let L=(show.length?show:d?.show||[]).filter(s=>s.kind!=='audio').map(s=>s.kind==='pair'?s.after:s.thumb||(s.kind==='image'?s.url:''));
  if(!L.length&&d&&d.file?.kind!=='audio'&&(d.thumb||d.file))L=[d.thumb||''];
  if(area)L=L.filter(Boolean);
  if(!L.length)return '';
  const action=area==='tree'?'data-do="thread"':area?'data-act="wbOpen"':'data-act="done"';
  const local=u=>u.charAt(0)==='/'?API+u:u;
  const picture=u=>{
    if(!u)return '';
    const view=pjStripPath(u);
    return '<img alt="" loading="lazy" decoding="async" data-output-path="'+esc(u.split('?')[0])+'" data-src="'+esc(local(view))+'"'+(view!==u?' data-fallback="'+esc(local(u))+'"':'')+'>';
  };
  return `<div class="pjr">${L.slice(0,max).map((u,i)=>`<button ${action} data-id="${t.id}" aria-label="${esc(t.t)} 결과 ${i+1}">${ic('doc')}${picture(u)}</button>`).join('')}${L.length>max?`<small>+${L.length-max}</small>`:''}</div>`;
}
function pjRow(t,cur){
  const sub=t.s==='end'&&!pjRest(t)?tookOf(t):pjNote(t);
  return `<button class="row pjl is-${t.s}${cur?' cur':''}" data-act="pick" data-v="th:${t.id}" data-tid="${t.id}"${cur?' aria-current="true"':''}><span class="tx"><span class="tt">${esc(t.t)}${pinMark(t)}${isMutedT(t.id)?MUTEI:''}</span>${sub?`<span class="lt">${esc(sub)}</span>`:''}</span>${pjSignal(t)}</button>${pjShots(t)}`;
}
function pjSection(p,sel,made){
  const query=phoneFind.text('projects'), allRows=!query||phoneFind.match(PN(p.n),query);
  const wanted=t=>allRows||phoneFind.match(t.t,query);
  const extra=p.loose?pjLoose().filter(wanted):[], rows=pjSorted(p).filter(wanted);
  if(!allRows&&!extra.length&&!rows.length)return '';
  const state=pjState(p), mine=extra.length+rows.filter(t=>t.s==='mine').length;
  const all=extra.map(x=>()=>`<button class="row pjl is-mine" data-act="${x.act}" data-id="${esc(x.id)}"><span class="tx"><span class="tt">${esc(x.t)}</span><span class="lt">${esc(x.s)}</span></span><span class="mk" role="img" aria-label="${PJS.mine}">${pjMark('mine')}</span></button>`)
    .concat(rows.map(t=>()=>pjRow(t,sel?.id===t.id)));
  const cut=query||S.pjMore.has(p.n)?all.length:PJN, left=all.length-cut, name=esc(PN(p.n)), rcur=sel?.t==='room'&&sel.id===p.n;
  return `<section class="pjs" data-pjn="${esc(p.n)}"><div class="pjh" data-v="${esc(p.n)}"${p.loose?'':` data-pj="${esc(p.n)}"`}><button class="pjgo${rcur?' cur':''}" data-act="${p.loose?'pjfold':'pjroom'}" data-v="${esc(p.n)}"${rcur?' aria-current="true"':''}>${narOn()&&!p.loose?phoneProjectIcon(p.n):ic('deskFolder','pji')}<span class="pjn"><b>${name}${isMutedP(p.n)?MUTEI:''}</b></span><span class="num">${mine>1?mine:''}</span><span class="mk"${PJS[state]?` role="img" aria-label="${PJS[state]}"`:''}>${pjMark(state)}</span></button><button class="pjcv" data-act="pjfold" data-v="${esc(p.n)}" aria-expanded="false" aria-label="${name} 펼치기">${ic('chev','cv')}</button></div>
   <div class="pjx" inert><div>${all.slice(0,cut).map(f=>f()).join('')||'<p class="pj0">작업 없음</p>'}${left>0?`<button class="pjm" data-act="pjmore" data-v="${esc(p.n)}">${left}개 더 보기${ic('chev')}</button>`:''}
   <div class="pjf">${p.loose?`<button class="pl" data-act="pjask" data-v="${esc(p.n)}">${ic('plus')}맡기기</button>`:`<button class="pl" data-act="pjroom" data-v="${esc(p.n)}">${ic('room')}대화하기</button>`}${made?`<button class="pl" data-act="pjmade" data-v="${esc(p.n)}">만든 것 ${made}</button>`:''}${p.loose?'':`<button class="ib" data-act="more" data-id="${esc(p.n)}" data-k="proj" aria-label="${name} 더 보기" title="더 보기">${ic('more')}</button>`}</div></div></div></section>`;
}
function projectsHTML(){
  const sel=narOn()?null:selOf('projects'), P=pjList(), made_={};
  for(const x of made())made_[x.p||LOOSE]=(made_[x.p||LOOSE]||0)+1;
  return `<div class="pg projs"><div class="bd">${LH('프로젝트','',srchB(),true)}<div class="lpad">${cardsBad()?(P.length?ldRowHTML('projects'):ldEmptyHTML('projects')):''}${P.map(p=>pjSection(p,sel,made_[p.n])).join('')||(cardsBad()?'':phoneFind.text('projects')?phoneFind.empty('projects'):empty('작업 없음'))}${mcRows('new')}</div></div>${pjFoot()}</div>`;
}
function pjFoot(){
  const n=S.pjTo;
  if(!n)return phoneFind.field('projects');
  const to=S.pjTo?`<div class="pjto"><span>${n===LOOSE?'plop 에':esc(ptc(PN(n),'에'))} 맡기기</span><button class="ib" data-act="pjask" data-v="" aria-label="닫기" title="닫기 (esc)">${ic('x')}</button></div>`:'';
  return foot(to+comp('메시지 입력','pj:'+n));
}
function pjAsk(n){
  S.pjTo=n; renderMain();
  if(n)$(`#mn .pane:not([data-gone]) .projs [data-in="${CSS.escape('pj:'+n)}"]`)?.focus({preventScroll:true});
}
const pjEl=n=>$$('#mn .pane:not([data-gone]) .pjs').find(s=>s.dataset.pjn===n);
function pjSet(s,on){
  const box=s.querySelector('.pjx');
  s.classList.toggle('on',on); s.querySelector('.pjcv').setAttribute('aria-expanded',on); box.inert=!on;
  if(on)pjLoadShots(box);
}
function pjPaint(pane){ for(const s of pane.querySelectorAll('.pjs'))pjSet(s,phoneFind.text('projects')?!phoneFind.folded.has(s.dataset.pjn):!!S.pjOpen[s.dataset.pjn]); }
function pjFold(n){
  const s=pjEl(n);
  if(!s)return;
  const search=!!phoneFind.text('projects'),on=search?phoneFind.folded.has(n):!S.pjOpen[n];
  // 위에 붙어 있던 머리에서 접으면 그 머리가 제자리에 남는다.
  const bd=s.closest('.bd'), gap=()=>s.getBoundingClientRect().top-bd.getBoundingClientRect().top, stuck=!on&&gap()<0;
  if(search){
    if(on)phoneFind.folded.delete(n);else phoneFind.folded.add(n);
  }else{
    if(on)S.pjOpen[n]=true; else delete S.pjOpen[n];
    pjKeep();
  }
  pjSet(s,on);
  if(stuck)bd.scrollTop+=gap();
  if(on)pjLoad(n);
}
// 이름을 눌러 들어오면 그 프로젝트를 펼치고 그 자리까지 간다.
function pjEnter(n){
  if(n!=null){
    S.pjOpen[n]=true; pjKeep();
    const t=pjFirst(projects().find(p=>p.n===n));
    S.sel.projects=n!==LOOSE?'room:'+n:t?'chat:'+t.id:'';   // room-1217 프로젝트로 들어가면 대화방
  }
  Object.keys(S.pjOpen).forEach(pjLoad);
}
function pjShow(n){
  const s=pjEl(n), bd=s?.closest('.bd');
  if(bd)bd.scrollTo({top:s.offsetTop-(s.offsetParent===bd?0:bd.offsetTop),behavior:RM?'auto':'smooth'});
}
