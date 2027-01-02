/* 좁은 화면의 메모. 찾아온 것은 카드를 한 장씩 넘기고(dig-deck.js), 저장한 것은 그림을 늘어놓고, 적용한 것은 줄로 놓는다.
   하나를 열거나 휴지통, 지난 것을 열면 오른쪽에서 밀려오는 장(S.stack)이 된다 */
const DGN={deck:null,host:null,page:'',late:false,lift:false,open:null,said:'',stay:'',gave:'',went:''};
const DG_TOP=64;   // 떠 있는 머리 줄의 높이
const dgStill=()=>matchMedia('(prefers-reduced-motion:reduce)').matches;
const dgPane=()=>$$('#mn .pane:not([data-gone])').pop();
const dgTop=()=>S.stack[S.stack.length-1];
const dgSeg=()=>digTabs().some(([k])=>k===S.memoSeg)?S.memoSeg:digTabs()[0][0];
const dgDark=()=>$('.app').classList.contains('t-dark');
const dgLooking=()=>S.on&&narOn()&&S.page==='memo'&&!doc.hidden;
/* 카드 더미가 지금 눈앞에 있다 */
const dgDeck=()=>S.page==='memo'&&!S.stack.length&&dgSeg()==='found'?DGN.deck:null;
const DGUI={draw:()=>render(false),say:(t,undo)=>wToast(t,undo?'되돌리기':null,undo,undo?5000:0),why:(e,t)=>e?.plop&&e.message?e.message:t,again:()=>digLoad(true),still:()=>dgStill(),reveal:()=>dgReveal()};

/* ---------- 모양 ---------- */
const dgB=(k,name,id,cls='',more='')=>`<button class="dg-b${cls?' '+cls:''}" data-act="dig" data-k="${k}"${id?` data-id="${id}"`:''}${more}>${esc(name)}</button>`;
const dgImg=(d,cls='')=>!digDraws()?'':`<span class="dg-pic${cls?' '+cls:''}"><img alt="" draggable="false" decoding="async" src="${esc(digPicOf(d,dgDark()))}"></span>`;
const dgRing='<i class="dg-ring" role="img" aria-label="하는 중"></i>', dgGold='<i class="m-full" role="img" aria-label="답할 것"></i>';
const dgMark=d=>d.turn?dgGold:d.state==='run'||d.state==='read'?dgRing:'';
function dgTabTitle(k,t,seg){
  const value=digTabSignal(k,seg);
  const badge=value==='me'?dgGold:value==='run'?dgRing:value;
  return `<span class="dg-tab-title">${esc(t)}${badge?`<small>${badge}</small>`:''}</span>`;
}
const dgP=t=>t?`<p class="dg-p">${esc(t)}</p>`:'';
const dgPart=(name,html)=>html?`<h3 class="dg-lab">${name}</h3>${html}`:'';
const dgFacts=rows=>{ const l=rows.filter(r=>r[1]); return l.length?`<ul class="dg-facts">${l.map(([t,d])=>`<li><b>${esc(t)}</b><span>${esc(d)}</span></li>`).join('')}</ul>`:''; };
const dgLine=(icon,tag,name,attr,end='fwd')=>`<button class="dg-next" ${attr}>${icon}<span>${tag?`<small>${esc(tag)}</small>`:''}<b>${esc(name)}</b></span>${ic(end)}</button>`;

const dgKeptView=()=>`<button type="button" class="ib" data-act="dig" data-k="kept-view" aria-label="${digKeptLabel()}" title="${digKeptLabel()}">${digKeptIcon()}</button>`;
function memoHTML(){
  if(!narOn()) return '<div class="pg"></div>';   // 넓은 화면은 desktop/memo.js 가 그린다
  const seg=dgSeg(), hold=DGN.deck?.g&&DGN.page.startsWith(seg+S.quick);
  if(hold){ DGN.late=true; return DGN.page.slice((seg+S.quick).length); }   // 손에 쥔 카드는 놓을 때까지 그대로 둔다
  DGN.lift=!!DGN.host?.contains(SR.activeElement);
  digWatch(DGUI,dgLooking);
  const D=S.dig, head=LH('메모','',(seg==='kept'&&digKeptHasItems()?dgKeptView():'')+quickB('새로 적기'),true)+tabs('mseg',seg,digTabs().map(([k,t])=>[k,dgTabTitle(k,t,seg)]),'메모');
  const dock=S.quick==='memo'?qadd('링크나 메모 적기','memo'):phoneFind.field('memo');
  const rows=D?phoneFind.memo(seg==='found'?digLeft():D[seg]):[];
  const searching=!!phoneFind.text('memo');
  const body=!D?`<div class="bd">${empty('불러오는 중이에요')}</div>`:searching&&!rows.length?`<div class="bd">${phoneFind.empty('memo')}</div>`
    :seg!=='found'?`<div class="bd">${seg==='kept'?dgWall(rows):dgRows(rows)}${searching?'':dgFoot(seg)}</div>`
    :D.found.length&&!(digFind.hold&&!DGN.deck)?'<div class="dg-deck" data-deck></div>'
    :`<div class="bd"><div class="dg-none">${digMood()?dgHunt(digHuntSay()):`<b>아직 찾아온 것이 없어요</b><p>하시는 일에 쓸 만한 자료를 plop 이 찾아 여기에 모아요</p>${dgB('find','새로 찾기')}`}</div>${dgFoot('kept')}</div>`;
  const html=`<div class="pg dg${D?.art==='line'?' dg-lines':''}"><div class="dg-head">${head}</div>${body}${dock}</div>`;
  DGN.page=seg+S.quick+html; return html;
}
const dgHunt=([name,sub,again])=>`<span class="hunt-slot" data-hunt></span><b>${name}</b><p>${esc(sub)}</p>${again?dgB('find',again):''}`;
/* 목록 맨 아래의 조용한 줄: 지난 것, 휴지통 */
function dgFoot(tab){
  const row=(k,icon,name,n)=>n?`<button data-act="dig" data-k="${k}" data-id="${tab}">${ic(icon)}<span>${name}</span><small>${n}</small>${ic('fwd')}</button>`:'';
  if(!S.dig.past[tab].length&&!S.dig.bin.length)return '';
  return `<div class="dg-foot">${row('past','hist','지난 자료 보기',S.dig.past[tab].length)}${row('bin','trash','휴지통',S.dig.bin.length)}</div>`;
}
const dgNone=(t,sub)=>`<div class="dg-none"><b>${t}</b><p>${sub}</p></div>`;
const dgWall=(l,past)=>!l.length?dgNone(S.dig.past.kept.length?'요즘 저장한 것이 없어요':'저장한 것이 없어요',S.dig.past.kept.length?'일주일이 지난 것은 지난 자료에 모여 있어요':'링크나 메모를 적으면 여기에 모여요')
  :!digKeptGrid()?dgListText(l,true,past):`<div class="dg-wall${digDraws()?'':' dg-notes'}">${l.map(d=>{
    const note=digDraws()?digTileLine(d,past):digSavedLine(d,past), key=esc(d.key);
    if(!digDraws())return `<button class="dg-tile" data-act="dig" data-k="open" data-id="${key}" data-dg="${key}"><span class="dg-hd">${digKindIcon(digKinds.get(d.kind)?.[1]||'note')}<i class="dg-mk">${dgMark(d)}</i></span><b>${esc(d.title||'메모')}</b>${note?`<small>${esc(note)}</small>`:''}</button>`;
    return `<button class="dg-tile${d.turn?' turn':''}" data-act="dig" data-k="open" data-id="${key}" data-dg="${key}">${dgImg(d,d.state==='read'?'wait':'')}<span class="dg-hd"><span><b>${esc(d.title)}</b>${note?`<small>${esc(note)}</small>`:''}</span><i class="dg-mk">${dgMark(d)}</i></span></button>`;
  }).join('')}</div>`;
const dgRows=l=>!l.length?dgNone(S.dig.past.installed.length?'요즘 적용한 것이 없어요':'아직 적용한 것이 없어요',S.dig.past.installed.length?'일주일이 지난 것은 지난 자료에 있어요':'plop 에 맡긴 자료가 여기에 모여요')
  :dgListText(l,false);
function dgListText(rows,saved,past){
  return `<div class="dg-list-text${saved?' saved':''}">${rows.map(d=>{
    const key=esc(d.key), {title,note}=digListText(d,saved,past);
    const icon=digDraws()?dgImg(d):digKindIcon(digKinds.get(d.kind)?.[1]||'note');
    return `<button class="dg-row${d.turn?' turn':''}" data-act="dig" data-k="open" data-id="${key}" data-dg="${key}">
      ${icon}<span><b>${esc(title)}</b>${note?`<small>${esc(note)}</small>`:''}</span>
      <i class="dg-mk">${dgMark(d)}</i></button>`;
  }).join('')}</div>`;
}
const digPastHTML=tab=>`<div class="pg dg">${DH('',tab==='kept'?'저장한 것의 지난 자료':'적용한 것의 지난 자료',tab==='kept'&&digKeptHasItems()?dgKeptView():'')}<div class="bd">${S.dig?tab==='kept'?dgWall(S.dig.past.kept,true):dgRows(S.dig.past.installed):''}</div></div>`;
const digBinHTML=()=>`<div class="pg dg">${DH('','휴지통')}<div class="bd">${S.dig?.bin.length?`<p class="dg-hint">30일이 지나면 완전히 지워져요</p><div class="dg-rows">${S.dig.bin.map(d=>`<div class="dg-row" data-dg="${d.key}">${dgImg(d)}<span><b>${esc(d.title)}</b><small>${esc(d.when)} 버림 · ${+d.left||0}일 남음</small></span>${dgB('back','복구',d.key,'sm')}</div>`).join('')}</div>`:dgNone('휴지통이 비어 있어요','버린 것은 30일 동안 여기에 있어요')}</div></div>`;

/* ---------- 하나를 연다 ---------- */
function digOneHTML(id){
  const d=digOf(id), at=digAt(id); if(!d) return `<div class="pg dg">${DH('메모','')}<div class="bd">${S.dig?dgNone('자료가 없어요','버렸거나 지워진 자료예요'):empty('불러오는 중이에요')}</div></div>`;
  if(S.memoEdit===id) return dgEditHTML(d);
  const deep=dgDeep(d), open=digOpen(DGN.open,d), n=d.talk?.length||0;
  const stay=digStay(d,DGN.stay);
  const info=digReadingOf(d), title=info?.title||d.title, lead=info&&digSame(digLead(d),title)?'':digLead(d);
  const text=`${info?digByline(info):''}<h2 class="dg-hook">${info?digTitleHTML(title):esc(title)}</h2>${lead?`<p class="dg-lead">${esc(lead)}</p>`:''}${digSaid(d)?`<p class="dg-mine">${esc(digSaid(d))}</p>`:''}
    ${d.result?`<div class="dg-done">${dgP(d.result)}</div>`:''}${dgFiles(d)}${dgFacts((d.points||[]).map(v=>[v.t,v.d]))}
    ${d.remind&&!digWorked(d)?`<div class="dg-pick dg-bell"><span>${esc(rmSay({remind:d.remind}))}</span>${dgB('when','바꾸기',id,'sm')}</div>`:''}
    ${deep||d.url||n?`<div class="dg-links">${deep?dgSwitch(id,'deep','자세히',open):''}${n?dgSwitch(id,'talk',`나눈 대화<small>${n}</small>${d.wait&&open!=='talk'?dgRing:''}`,open):''}${d.url?`<button data-act="dig" data-k="url" data-id="${id}">원본 열기</button>`:''}</div>`:''}${deep&&open==='deep'?`<div class="dg-deep">${deep}</div>`:''}${n&&open==='talk'?digChat(d,'<i class="dg-drops"><i></i><i></i><i></i></i>',(name,url)=>`<button data-act="url" data-v="${esc(url)}">${esc(name)}</button>`):''}`;
  const acts=dgActs(d,at), say=d.memo&&d.state!=='read'&&!stay?comp('이 자료에 대해 묻거나 시키기','note:'+d.memo):'', is=at.sub==='bin'?'':stay?digWent(d):digNote(d), note=is?`<p class="dg-note">${!stay&&dgMark(d)===dgRing?dgRing:''}<span>${esc(is)}</span></p>`:'';
  return `<div class="pg dg dg-one${S.dig.art==='line'?' dg-lines':''}">${DH('메모',title,`<button class="ib" data-act="dig" data-k="menu" data-id="${id}" aria-label="더 보기" aria-haspopup="menu">${ic('more')}</button>`)}<div class="bd">${digDraws()?`<div class="dg-hero">${dgImg(d)}</div>`:''}<div class="dg-text">${text}</div></div>${digEnds((k,name)=>`<button data-act="dig" data-k="${k}" data-id="${id}" aria-label="${name}">${ic('up')}</button>`)}${note||acts||say?`<div class="ft">${note}${acts?`<div class="acts">${acts}</div>`:''}${say}</div>`:''}</div>`;
}
/* '자세히'를 누르면 펼쳐지는 것 */
const dgDeep=d=>(digFull(d).map(dgP).join('')+dgFacts([['쓸 곳',d.place],['걸리는 시간',d.cost],['주의할 점',d.block]])
  +(d.other?.length&&!digWorked(d)?dgPart('이렇게도 쓸 수 있어요',d.other.map((o,i)=>`<div class="dg-pick"><span><b>${esc(PN(o.program))}</b>${esc(o.idea)}</span>${dgB('other','이걸로 하기',d.key,'sm',` data-i="${i}"`)}</div>`).join('')):'')
  +(d.more||[]).map((v,i)=>dgMoreHTML(d,v,i)).join('')
  +dgPart('비슷한 자료',digKin(d).map(v=>dgLine(dgImg(v),'',v.title,`data-act="dig" data-k="open" data-id="${v.key}"`)).join(''))
  +dgPart('다시 검토한 기록',digLog(d).map(dgP).join(''))).trim();
function dgMoreHTML(d,v,i){
  if(v.state==='done') return `<div class="dg-more"><h4>${esc(v.q)}</h4>${dgP(v.sum)}${dgFacts((v.points||[]).map(o=>[o.t,o.d]))}${v.url&&v.url!==d.url?`<button class="dg-src" data-act="url" data-v="${esc(v.url)}">${esc(v.source||'출처')}${ic('ext')}</button>`:''}</div>`;
  if(v.state==='busy') return `<div class="dg-next">${dgRing}<span><small>알아보고 있어요</small><b>${esc(v.q)}</b></span></div>`;
  return dgLine(ic('search'),v.state==='failed'?v.fail||'알아보지 못했어요':'',v.q||'더 알아보기',`data-act="dig" data-k="ask" data-id="${d.key}" data-i="${i}"`);
}
function dgFiles(d){
  const all=d.files||[], pic=f=>f.view==='image', at=f=>esc(API+f.url);
  return (all.some(pic)?`<div class="dg-shots">${all.filter(pic).map(f=>`<button data-act="url" data-v="${at(f)}"><img alt="${esc(f.name||'사진')}" loading="lazy" src="${at(f)}?small=1"></button>`).join('')}</div>`:'')+all.filter(f=>!pic(f)).map(f=>dgLine(ic('doc'),'',f.name||'파일',`data-act="url" data-v="${at(f)}"`,'ext')).join('');
}
const dgSwitch=(id,k,name,open)=>`<button data-act="dig" data-k="${k}" data-id="${id}" aria-expanded="${open===k}">${name}</button>`;
/* 단추는 한 줄에 둘까지, 높이와 너비가 같다. 왼쪽이 회색, 오른쪽이 바로 진행하는 검은 단추이고 나머지는 … 에 있다 */
function dgActs(d,at){
  const id=d.key, go=d.act&&(d.who!=='mine'?dgB('do',d.act,id,'go'):d.remind?'':dgB('remind','내일 알려 주기',id,'go'))||'';
  if(at.sub==='bin'||d.state==='read') return '';
  const thread=`<button class="dg-b" data-act="thread" data-id="${d.thread||''}"${d.thread?'':' disabled'}>스레드 보기</button>`;
  if(digStay(d,DGN.stay)){   // 방금 정했다. 왼쪽은 이 자료, 오른쪽은 다음 자료의 단추이고, 누른 단추가 그 자리에서 한 일을 말한다
    const gave=t=>`<span class="dg-b dg-gave" role="status">${DIG_CHECK}${t}</span>`, run=digWorked(d);
    if(id[0]==='m') return DGN.gave?gave('맡겼어요'):thread;
    return (DGN.gave==='keep'?gave('저장했어요'):run?thread:dgB('unkeep','되돌리기',id))+(DGN.gave==='do'?gave('맡겼어요'):dgB('next',digNext(id)?'다음 자료':'마치기',id,'go'));
  }
  if(digWorked(d)) return d.thread?thread:'';
  if(at.tab==='found'&&!d.kept) return (go?'':dgB('drop','버리기',id))+dgB('keep','저장',id,go?'':'go')+go;
  if(d.turn) return dgB('later','나중에',id)+go;
  return (at.sub==='past'?dgB('front','다시 꺼내기',id):'')+go;
}
/* 고치기: 쓰던 글은 ED 에 두어 다시 그려도 남는다 */
function dgEditHTML(d){
  const t='met:'+d.key, b='meb:'+d.key;
  return `<div class="pg dg">${DH('','고치기')}<div class="bd"><div class="dg-edit"><label><span class="dg-lab">제목</span><input data-ed="${t}" value="${esc(ED[t]??d.title)}" maxlength="100" autocomplete="off"></label><label><span class="dg-lab">${d.url?'함께 적은 말':'메모'}</span><textarea data-ed="${b}" rows="6" maxlength="2000">${esc(ED[b]??d.say??'')}</textarea></label></div></div>${foot('',dgB('edit-no','취소',d.key)+dgB('edit-yes','저장',d.key,'go'))}</div>`;
}
const dgEditEnd=()=>{ if(S.memoEdit){ delete ED['met:'+S.memoEdit]; delete ED['meb:'+S.memoEdit]; S.memoEdit=null; } };
async function dgSave(d){
  const t='met:'+d.key, b='meb:'+d.key;
  if(await digEdit(DGUI,d,ED[t]??d.title,ED[b]??d.say??'')!=null){ dgEditEnd(); render(false); }
}

/* ---------- 카드 ---------- */
const dgCard=id=>{ const c=doc.createElement('article'); c.className='dg-card'; c.dataset.id=id; c.tabIndex=0; c.innerHTML='<div class="dg-art"><span class="dg-pic"><img alt="" draggable="false" decoding="async"></span></div><div class="dg-tx"></div>'; return c; };
// 글 카드에는 자료 종류와 출처, 본문, 추천 이유 또는 요점을 보여 준다.
function dgReading(d,info){
  const {title,lead,facts,why}=info;
  const stack=facts.some(row=>!row.t||[...row.t].length>7);
  const extra=why?`<div class="dg-reason"><small>추천 이유</small><p>${esc(why)}</p></div>`
    :facts.map(r=>`<div class="dg-fact">${r.t?`<small>${esc(r.t)}</small>`:''}<span>${esc(r.d)}</span></div>`).join('');
  return `${digByline(info)}
    <div class="dg-story"><h2 class="dg-hook">${digTitleHTML(title)}</h2>${lead?`<p class="dg-p">${esc(lead)}</p>`:''}
    ${extra?`<div class="dg-extra${stack?' is-stacked':''}">${extra}</div>`:''}</div>
    <button type="button" class="dg-readmore" data-act="dig" data-k="open" data-id="${esc(d.key)}">자세히 보기 ${ic('fwd')}</button>`;
}
function dgFill(c,id){
  const d=digOf(id); if(!d) return;
  const info=digDraws()?null:digReadingData(d);
  const body=info?dgReading(d,info):`<div class="dg-hd"><h2 class="dg-hook">${esc(d.title)}</h2></div><p class="dg-p">${esc(digLead(d))}</p>`;
  const tx=c.querySelector('.dg-tx'), html=`${body}<div class="acts">${dgB('drop','버리기',id)+dgB('keep','저장',id,'go')}</div>`;
  if(c._h!==html){ c._h=html; tx.innerHTML=html; }
  c.setAttribute('aria-label',info?.title||d.title||'메모');
  c._src=digPicOf(d,dgDark());
  if(!c._src)c.querySelector('img[src]')?.removeAttribute('src');
  else if(c.style.display!=='none')dgLoad(c);
}
const dgLoad=c=>{ const m=c.querySelector('img'); if(c._src&&m.getAttribute('src')!==c._src) m.src=c._src; };
function dgMake(){
  const host=DGN.host=doc.createElement('div'); host.className='dg-host';
  const end=doc.createElement('div'); end.className='dg-end';
  end.innerHTML=`<button class="dg-up" data-act="dig" data-k="last">${ic('up')}<span>앞 카드 보기</span></button><span class="dg-pic"></span><span class="hunt-slot" data-hunt hidden></span><h2 class="dg-hook" aria-live="polite"></h2><p class="dg-p"></p>${dgB('bin','휴지통 보기')}${dgB('find','새로 찾기')}`;
  host.append(end);
  const dots=dgDots();
  DGN.deck=new PlopDeck(host,{card:dgCard,fill:dgFill,load:dgLoad,calm:dgStill,tap:dgOpen,keep:dgKeep,drop:dgDrop,
    stand:id=>{ if(id) digSee(DGUI,id,()=>dgDeck()?.top?.id===id); },
    on:(p,k)=>{ dgEndAt(end,p,k); dots.at(p,k.n); if(DGN.late&&!k.g){ DGN.late=false; kick(); } }});
  host.append(dots.track,dots.hit);
  host.addEventListener('keydown',e=>{ const by=e.key==='ArrowDown'?1:e.key==='ArrowUp'?-1:0; if(by){ e.preventDefault(); e.stopPropagation(); DGN.deck.step(by); }else if(e.key==='Enter'&&e.target.classList.contains('dg-card')) dgOpen(e.target.dataset.id); });
}
/* 끝. 위로 밀어도 아래로 밀어도 앞 카드가 다시 나온다 */
function dgEndAt(end,p,k){
  const e=clamp(0,p-k.n+1-k.endGap,1), show=clamp(0,(e-.3)/.6,1);
  end.style.visibility=show?'visible':'hidden'; end.inert=e<.9; if(!show){if(end._seen){digShowEnd(null);end._seen=false;}return;}
  end.style.opacity=show.toFixed(3); end.style.transform=`translateY(${(-Math.max(0,p-k.n)*k.T).toFixed(1)}px) scale(${(.95+.05*e).toFixed(4)})`;
  const hunt=!k.n&&!!digMood(), [name,t,find]=hunt?digHuntSay():['오늘은 여기까지예요',digTally(),'새로 찾기'], pic=end.querySelector('.dg-pic'), btn=end.querySelector('[data-k=find]');
  for(const [e,v] of [[end.querySelector('.dg-hook'),name],[end.querySelector('.dg-p'),t],[btn,find]]) if(v&&e.textContent!==v||!v&&e!==btn) e.textContent=v;
  end._seen=!hunt&&digDraws(); digShowEnd(end._seen?pic:null,dgDark());
  pic.hidden=hunt||!digDraws(); end.querySelector('[data-hunt]').hidden=!hunt; end.classList.toggle('is-hunt',hunt);
  end.querySelector('[data-k=bin]').hidden=!k.n||!S.dig.bin.length; btn.hidden=!!k.n||!find; end.querySelector('.dg-up').hidden=!k.n;
}
/* 몇 번째인지: 카드 밖 왼쪽 여백의 작은 점. 일곱이 넘으면 일곱만 보이고 끝이 작아져 더 있음을 알린다. 여백을 끌면 훑는다 */
function dgDots(){
  const track=doc.createElement('div'), hit=doc.createElement('div'), GAP=10; let n=-1, w=0, dots=[], g=null;
  track.className='dg-dots'; track.setAttribute('aria-hidden','true'); hit.className='dg-hit';
  const at=(p,all)=>{
    if(all!==n){ n=all; w=Math.min(n,7); track.innerHTML='<i></i>'.repeat(n); track.style.height=w*GAP+'px'; track.hidden=hit.hidden=n<2; dots=[...track.children]; }
    p=Math.min(p,n-1); const from=clamp(0,p-3,n-w);
    dots.forEach((e,i)=>{
      const y=i-from, on=clamp(0,1-Math.abs(i-p),1), up=from<.01?1:clamp(.4,(y+1)/2.4,1), dn=from>n-w-.01?1:clamp(.4,(w-y)/2.4,1);
      e.style.transform=`translateY(${(y*GAP+3).toFixed(1)}px) scale(${Math.min(up,dn).toFixed(2)})`;
      e.style.opacity=Math.max(-y,y-w+1)>.3?0:(.22+on*.5).toFixed(2); e.style.setProperty('--h',(4+on*4).toFixed(1)+'px');
    });
  };
  hit.onpointerdown=e=>{ g={x:e.clientX,y:e.clientY,from:Math.min(DGN.deck.now,n-1),on:false}; };
  hit.onpointermove=e=>{
    if(!g) return; const dy=e.clientY-g.y;
    if(!g.on){ if(Math.hypot(e.clientX-g.x,dy)<6) return; if(Math.abs(e.clientX-g.x)>Math.abs(dy)){ g=null; return; } g.on=true; hit.setPointerCapture(e.pointerId); }   // 옆으로 끌면 서랍이다
    const i=clamp(0,Math.round(g.from+dy/(n>10?9:16)),n-1); if(i!==DGN.deck.now) DGN.deck.jump(i);
  };
  hit.onpointerup=hit.onpointercancel=()=>{ g=null; };
  return {track,hit,at};
}
/* 그린 뒤: 더미를 제자리에 도로 넣고(글이 바뀌어 장을 새로 그려도 카드는 그대로다), 연 화면의 머리 글을 맞춘다 */
function digMount(){
  const slot=$('#mn .pane:not([data-gone]) [data-deck]');
  if(slot&&S.dig){
    if(!DGN.host) dgMake();
    DGN.host.classList.toggle('dg-plain',!digDraws());
    if(DGN.host.parentNode!==slot){ slot.append(DGN.host); if(DGN.lift) DGN.deck.top?.d.focus({preventScroll:true}); }
    if(digFind.hold) DGN.deck.lay();   // 새로 찾은 것은 찾았다고 말한 뒤에 나온다
    else if(!DGN.deck.g){ const l=phoneFind.memo(digLeft()); DGN.deck.fit(l.map(d=>d.key),(l.find(d=>d.new)||l[0])?.key); }
  }
  if(!slot&&narOn())digShowEnd(null);
  digHunt(slot?DGN.host?.querySelector('[data-hunt]:not([hidden])'):$('#mn .pane:not([data-gone]) .dg-none [data-hunt]'),DGUI,dgDark());
  if(DGN.went&&!S.stack.length){ dgBump(DGN.went); DGN.went=''; }
  const one=dgPane()?.querySelector('.dg-one'), bd=one?.querySelector('.bd'); if(!bd) return;
  const h=one.querySelector('.dg-hook'), mid=one.querySelector('.mid'), head=()=>one.classList.toggle('top',bd.scrollTop<h.offsetTop-bd.offsetTop+h.offsetHeight-8);
  mid.style.transition='none'; head(); mid.offsetWidth; mid.style.transition=''; digEdges(bd,one.querySelector('.dig-ends'),head);   // 새로 그릴 때는 머리 글이 깜빡이지 않게 바로
  DGN.said=digFollow(bd,digOf(dgTop()?.id),DGN.said,DG_TOP,dgStill());
}

/* 찾은 자료가 아래에서 올라와 앞에 선다 */
function dgReveal(){
  const was=$('#mn .pane:not([data-gone]) :is(.dg-end,.dg-none)'), up=()=>{ render(false); if(!dgStill()) DGN.deck?.box.animate([{opacity:0,transform:'translateY(56px) scale(.96)'},{opacity:1,transform:'none'}],{duration:520,easing:'cubic-bezier(.22,1,.36,1)'}); };
  if(!was||dgStill()) return up();
  was.animate([{opacity:1},{opacity:0,transform:'translateY(-12px)'}],{duration:200,easing:'ease-in'}).onfinish=up;
}

/* ---------- 누르면 ---------- */
function dgOpen(id){ if(!digOf(id)) return; dgEditEnd(); DGN.open=null; DGN.stay=''; push({t:'dig',id}); digSee(DGUI,id,()=>dgTop()?.t==='dig'&&dgTop().id===id); }
/* 다른 화면에서 메모 하나로 바로 간다 */
function dgGo(id){ id=digHome(id); const at=digAt(id); go('memo'); if(at) S.memoSeg=at.tab; dgOpen(id); }
/* 연 화면에서 정하면 먼저 돌아오고, 그 카드가 정한 쪽으로 나간다. 무슨 일이 있었는지 눈으로 이어진다 */
const dgHome=fn=>{ if(dgTop()?.t!=='dig') return false; back(); setTimeout(fn,dgStill()?0:320); return true; };
/* 겉에서 정하면 카드가 나가고 바로 다음 장이 선다. 열어서 보다가 정하면 보던 글은 그대로이고 단추만 바뀐다 */
function dgKeep(id,v=0){
  const open=dgTop()?.t==='dig';
  digChange(DGUI,id,'keep',()=>{ const d=digOf(id); if(!open) dgDeck()?.out(id,1,v); d.kept=true; d.new=false; if(open) dgPut(id,'keep'); },open?'':'저장했어요',()=>dgUnkeep(id,true));
  if(!open) dgBump('kept');
}
const dgBump=tab=>dgStill()||$(`#mn .pane:not([data-gone]) .ut [data-v=${tab}]`)?.animate([{},{transform:'translateY(2px) scale(1.04)',offset:.35},{}],{duration:420,easing:'cubic-bezier(.3,1.3,.5,1)'});
function dgPut(id,how){
  tEnd(); DGN.stay=id; DGN.gave=how; DGN.went=how==='do'?'installed':'kept'; clearTimeout(dgPut.t);
  dgPut.t=setTimeout(()=>{ if(DGN.stay!==id) return; DGN.gave=''; render(false); },1100);
}
/* 연 채로 다음 자료로. 남은 것이 없으면 돌아간다 */
function dgNext(id){
  const to=digNext(id), app=$('.app'); if(!to) return back();
  DGN.open=null; DGN.stay=DGN.gave=''; app.classList.add('dg-on'); clearTimeout(dgNext.t); dgNext.t=setTimeout(()=>app.classList.remove('dg-on'),600);
  S.stack[S.stack.length-1]={t:'dig',id:to}; render(true);
  const i=DGN.deck?.cs.findIndex(k=>k.id===to); if(i>=0) DGN.deck.jump(i);
  digSee(DGUI,to,()=>dgTop()?.t==='dig'&&dgTop().id===to);
}
function dgUnkeep(id,undo){
  digChange(DGUI,id,'unkeep',()=>{
    const i=S.dig.found.findIndex(d=>d.key===id), d=digOf(id);
    if(i<0){ digTake(id); if(dgTop()?.id===id) S.stack.pop(); return; }
    d.kept=false; d.state=''; if(DGN.stay===id) DGN.stay=DGN.went='';
    if(undo) dgDeck()?.put(id,phoneFind.memo(digLeft()).findIndex(v=>v.key===id),1);
  },id[0]==='m'?'저장을 취소했어요':'');
}
function dgDrop(id,v=0){
  if(dgHome(()=>dgDrop(id))) return;
  const at=digAt(id); if(!at||at.sub==='bin') return;
  const listOf=()=>digLists().find(([t,s])=>t===at.tab&&s===at.sub)[2], n=listOf().findIndex(d=>d.key===id);
  const drop=()=>digChange(DGUI,id,'drop',()=>{ const d=digTake(id); S.dig.bin.unshift({...d,when:'오늘',left:30}); dgDeck()?.out(id,-1,v); },'버렸어요',()=>
    digChange(DGUI,id,'back',()=>{ S.dig.bin=S.dig.bin.filter(d=>d.key!==id); listOf().splice(n,0,at.d); dgDeck()?.put(id,phoneFind.memo(digLeft()).findIndex(v=>v.key===id),-1); },''));
  dgDeck()?drop():dgClose(id,drop);
}
/* 빠진 자리를 나머지가 미끄러져 메운다 */
function dgClose(id,then){
  const all=()=>[...dgPane()?.querySelectorAll('[data-dg]')||[]], el=all().find(x=>x.dataset.dg===id);
  if(!el||dgStill()) return then();
  const was=new Map(all().map(x=>[x.dataset.dg,x.getBoundingClientRect()]));
  el.animate([{opacity:1},{opacity:0,transform:'scale(.9)'}],{duration:160,easing:'ease-out',fill:'forwards'}).onfinish=()=>{
    then();
    for(const x of all()){ const r=was.get(x.dataset.dg), n=x.getBoundingClientRect(); if(r&&(r.left!==n.left||r.top!==n.top)) x.animate([{transform:`translate(${r.left-n.left}px,${r.top-n.top}px)`},{transform:'none'}],{duration:360,easing:'cubic-bezier(.22,1,.36,1)'}); }
  };
}
const dgBack=id=>dgClose(id,()=>digChange(DGUI,id,'back',()=>{ S.dig.bin=S.dig.bin.filter(d=>d.key!==id); },r=>r?.say||'복구했어요'));
/* 누른 단추가 그 자리에서 '맡겼어요'로 바뀌었다가, 스레드가 생기면 '스레드 보기'가 된다 */
function dgGive(id){
  Object.assign(digOf(id),{kept:true,new:false,state:'run',is:'하는 중',turn:false}); dgPut(id,'do');
}
/* 맡기면 스레드가 생기고, 메모는 '적용한 것'으로 옮겨진다. 연 장은 그대로 두어 되어 가는 것이 보이고, 돌아가면 그 칸이다 */
async function dgDo(id){
  await digChange(DGUI,id,'do',()=>dgGive(id),'',null,{to:'task'});
}
function dgFold(id){
  const tab=digAt(id)?.tab==='installed'?'installed':'kept';
  const fold=()=>digChange(DGUI,id,'fold',()=>{ S.dig.past[tab].unshift(digTake(id)); },'지난 자료로 옮겼어요',()=>digChange(DGUI,id,'front',null,''));
  if(!dgHome(()=>dgClose(id,fold))) dgClose(id,fold);
}
const dgMenu=(id,x,y)=>{ const at=digAt(id); if(!at) return; const act=k=>()=>digTap(k,id,0,x,y);
  ctxAt((at.sub==='bin'?[]:[...(dgTop()?.id===id?[]:[['열기',act('open')]]),...digMenu(at.d,at.sub==='past').map(([name,,k])=>[name,act(k)]),...(id[0]==='s'&&at.d.kept?[]:[['버리기',act('drop')]])]),x,y); };
/* 길게 누르거나 오른쪽 단추로 여는 것도 … 과 같다 */
function dgHold(e){ const x=e.target.closest?.('button[data-dg]'); if(x) holdMenu(e,at=>dgMenu(x.dataset.dg,at.x,at.y)); }
const dgWhen=(d,x,y)=>ctxAt([...digWhens().map(([name,when])=>[name,()=>digSend(DGUI,d,'move',when)]),...(d.remind?[['알리지 않기',()=>digSend(DGUI,d,'unremind')]]:[])],x,y);
function digTap(k,id,i,x,y){
  if(k==='kept-view'){digSwitchKept();return render(false)}
  const d=digOf(id);
  if(k==='past') return push({t:'digpast',id});
  if(k==='bin') return push({t:'digbin',id:'all'});
  if(k==='find') return digSeek(DGUI);
  if(k==='last') return DGN.deck.go(DGN.deck.n-1);
  if(k==='edit-no'){ dgEditEnd(); return render(false); }
  if(!d) return;
  if(k==='open') dgOpen(id);
  if(k==='menu') dgMenu(id,x,y);
  if(k==='deep'||k==='talk'){
    DGN.open=digFlip(DGN.open,d,k); render(false); const bd=dgPane().querySelector('.bd');
    if(digOpen(DGN.open,d)==='talk') digLast(bd,DG_TOP,dgStill()); else digReveal(bd,bd.querySelector('.dg-deep'),dgStill());
  }
  if(k==='url') window.open(d.url,'_blank','noopener');
  if(k==='keep') dgKeep(id);
  if(k==='unkeep') dgUnkeep(id);
  if(k==='next') dgNext(id);
  if(k==='drop') dgDrop(id);
  if(k==='back') dgBack(id);
  if(k==='do') dgDo(id);
  if(k==='fold') dgFold(id);
  if(k==='front') digChange(DGUI,id,'front',null,'다시 꺼냈어요');
  if(k==='when') dgWhen(d,x,y);
  if(k==='ask') digMore(DGUI,d,i);
  if(k==='edit-yes') dgSave(d);
  if(k==='up'||k==='down') digRun(dgPane().querySelector('.bd'),k,dgStill());
  if(k==='other'){ dgGive(id); render(false); }
  if(k==='edit'){ if(dgTop()?.id!==id) dgOpen(id); S.memoEdit=id; render(false); requestAnimationFrame(()=>{ const e=$(`#mn [data-ed="met:${id}"]`); e?.focus(); e?.setSelectionRange(e.value.length,e.value.length); }); }
  if(['later','remind','unremind','unapply','other'].includes(k)) digSend(DGUI,d,k,i);
}
/* 이어서 말한 것은 답을 기다리는 동안에도 바로 보인다 */
function digTalked(memo,text){ const d=digOf('m'+memo)||digAll().find(v=>v.d.memo===memo)?.d; if(d){ d.talk=(d.talk||[]).concat({me:text,re:''}); d.wait=true; DGN.open={id:d.key,k:'talk'}; kick(); } }
