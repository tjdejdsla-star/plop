/* 메모 화면의 모양: 위의 칸 셋과 적는 칸, 왼쪽 세로 목록, 오른쪽에 나와 있는 하나 */
const night=()=>node.dataset.theme==='dark';
const digPic=(d,cls='dig-pic')=>!digDraws()?'':`<span class="${cls}"><img alt="" draggable="false" decoding="async" src="${esc(digPicOf(d,night()))}"></span>`;
const dotOf=d=>d.turn?mark('me'):d.state==='run'||d.state==='read'?mark('run'):'';
const digMark=(k,current)=>{
 const value=digTabSignal(k,current);
 return typeof value==='number'?`<small>${value}</small>`:value?mark(value):'';
};
function memoPage(){
 digWatch(DIG,()=>X.tool==='memo');if(!S.dig)return loadable();
 const p=memoSpot(),d=p.id&&p.id!=='end'?digOf(p.id):null;
 const tabs=digTabs().map(([k,l])=>`<button type="button" role="tab" data-do="me-tab" data-k="${k}" aria-selected="${p.tab===k}">${l}${digMark(k,p.tab)}</button>`).join('');
 const body=p.sub==='bin'?binPage():p.tab==='found'?foundPage(p,d):p.tab==='installed'&&!p.sub?toolPage(p,d):d?`<div class="dig-one">${crumb(p.sub==='past'?'지난 자료':digTab(p.tab))}${digStage(d,p)}</div>`:p.sub==='past'?pastPage(p):keptPage();
 const layout=p.tab==='kept'&&!d&&p.sub!=='bin'&&digKeptHasItems()?btn('me-layout',digKeptLabel(),digKeptIcon(),'dig-layout'):'';
 return `<header class="dig-top"><div class="dig-tabs" role="tablist" aria-label="메모">${tabs}</div>${layout}<label class="jot">${ic('plus')}<input id="memo-new" placeholder="링크나 메모 적기" aria-label="링크나 메모 적기" maxlength="4000" autocomplete="off"></label></header>${body}`
}
const crumb=label=>btn('me-up',label+' 목록으로',ic('back')+`<span>${label}</span>`,'dig-crumb');
/* 목록 아래의 조용한 줄 */
const footRow=(a,label,name,n,data)=>btn(a,label,ic(name)+`<span class="grow">${label}</span>`+(n?`<small>${n}</small>`:''),'dig-foot-row',data);
function digFoot(tab){
 const past=S.dig.past[tab]?.length,bin=S.dig.bin.length,find=digFind.now();
 const rows=[tab==='found'&&(find?`<div class="dig-foot-row" role="status"><i class="hunt-mini">${ic('search')}</i><span class="grow">새 자료를 찾고 있어요</span></div>`:footRow('me-find','새로 찾기','spark')),past&&footRow('me-sub','지난 자료 보기','hist',past,{k:'past'}),bin&&footRow('me-sub','휴지통','trash',bin,{k:'bin'})].filter(Boolean);
 return rows.length?`<div class="dig-foot">${rows.join('')}</div>`:''
}
const digRow=(d,on)=>{
 const title=d.title?.trim()||digReadingOf(d)?.title||'제목 없는 메모';
 return btn('memo-one',title+' 열기',`${digPic(d)}<b class="grow">${esc(title)}</b>${d.kept?`<i class="dig-check" role="img" aria-label="${digWorked(d)?'맡김':'저장함'}">${DIG_CHECK}</i>`:!on&&d.new?mark('new'):'<i class="dig-slot" aria-hidden="true"></i>'}`,'dig-row',{key:'memo',id:d.key},on?'aria-current="true"':'');
};
function foundPage(p,d){
 const l=digLeft(ME.stay);
 if(digFind.hold||!l.length)return `<div class="dig-none">${digMood()?huntPage(digHuntSay()):S.dig.found.length?endPage():empty('아직 찾아온 것이 없어요','하시는 일에 쓸 만한 자료를 plop 이 찾아 여기에 모아요',textBtn('me-find','새로 찾기'))}${digFoot('kept')}</div>`;
 let day='';
 const rows=l.map(v=>{const n=v.day===day?'':`<h3>${esc(day=v.day)}</h3>`;return n+digRow(v,v.key===p.id)}).join('');
 return twoPage(rows,digFoot('found'),d?digStage(d,p):endPage())
}
const huntPage=([name,sub,again])=>`<div class="dig-end is-hunt"><span class="hunt-slot" data-hunt></span><h1 aria-live="polite">${name}</h1><p>${esc(sub)}</p>${again?btn('me-find',again,again,'soft'):''}</div>`;
function endPage(){
 const l=digLeft();
 return `<div class="dig-end">${digDraws()?'<span class="dig-pic" data-dig-end></span>':''}<h1>오늘은 여기까지예요</h1><p>${digTally()}</p>${l.length?btn('memo-one','마지막 자료 다시 보기','마지막 자료 다시 보기','soft',{key:'memo',id:l.at(-1).key}):btn('me-find','새로 찾기','새로 찾기','soft')}</div>`
}
/* 앞에 나온 하나: 제목, 한 문장, 꼭 알 것 셋까지만 크게. 나머지는 '자세히'에 있고, 자리가 넓으면 처음부터 펼쳐져 있다(memo.css). 단추는 늘 같은 자리 */
const fact=rows=>{const l=rows.filter(([,t])=>t);return l.length?`<ul class="dig-facts">${l.map(([t,d])=>`<li><b>${esc(t)}</b><span>${esc(d)}</span></li>`).join('')}</ul>`:''};
const part=(name,html)=>html?`<h3>${name}</h3>${html}`:'';
const words=t=>t?`<p class="dig-say">${esc(t)}</p>`:'';
function digStage(d,p){
 const edit=ME.edit?.id===d.key;
 return `<div class="dig-stage">${digDraws()?`<div class="dig-hero" data-focus="hero">${digPic(d,S.dig.art==='line'?'dig-pic is-line':'dig-pic')}</div>`:''}<div class="dig-tale" data-focus="t${d.key}">${edit?digForm(d):`${digStory(d)}${digEnds((k,name)=>btn('me-run',name,ic('up'),'',{k}))}${digSay(d,p)}<div class="dig-acts">${digActs(d,p)}</div>`}</div></div>`
}
function digStory(d){
 const said=digSaid(d),deep=digDeep(d),open=digOpen(ME.open,d),n=asList(d.talk).length;
 const info=digReadingOf(d), title=info?.title||d.title, lead=info&&digSame(digLead(d),title)?'':digLead(d);
 return `<div class="dig-text">${info?digByline(info):''}<h1>${info?digTitleHTML(title):esc(title)}</h1>${lead?`<p class="dig-lead">${esc(lead)}</p>`:''}${said?`<p class="dig-mine">${esc(said)}</p>`:''}
  ${d.result?`<div class="dig-done">${words(d.result)}</div>`:''}${digFiles(d)}${fact(asList(d.points).map(v=>[v.t,v.d]))}
  ${d.remind&&!digWorked(d)?`<div class="dig-line dig-bell"><span class="grow">${esc(rmSay({remind:d.remind}))}</span>${textBtn('me-act','바꾸기','soft',{k:'when',id:d.key})}</div>`:''}
  ${deep||d.url||n?`<div class="dig-fold${open?' is-'+open:''}${n?' has-talk':''}"><div class="dig-links">${deep?btn('me-open','자세히','자세히','',{k:'deep',id:d.key},`aria-expanded="${open==='deep'}"`):''}${n?btn('me-open','나눈 대화',`나눈 대화<small>${n}</small>${d.wait&&open!=='talk'?mark('run'):''}`,'',{k:'talk',id:d.key},`aria-expanded="${open==='talk'}"`):''}${d.url?btn('me-url','원본 열기','원본 열기','',{url:d.url}):''}</div>${deep?`<div class="dig-deep">${deep}</div>`:''}${n&&open==='talk'?digChat(d,mark('run'),(name,url)=>btn('me-url',name+' 열기',esc(name),'',{url})):''}</div>`:''}</div>`
}
const digDeep=d=>(digFull(d).map(words).join('')+fact([['쓸 곳',d.place],['걸리는 시간',d.cost],['주의할 점',d.block]])
  +(asList(d.other).length&&!digWorked(d)?part('이렇게도 쓸 수 있어요',d.other.map((o,i)=>`<div class="dig-line"><span class="grow"><b>${esc(o.program)}</b>${esc(o.idea)}</span>${textBtn('me-act','이걸로 하기','soft',{k:'other',i,id:d.key})}</div>`).join('')):'')
  +digAsks(d)+part('비슷한 자료',digKin(d).map(v=>digLink(v)).join(''))+(easy()?'':part('다시 검토한 기록',digLog(d).map(words).join('')))).trim();
const digLink=v=>btn('memo-one',v.title+' 열기',`${digPic(v)}<span class="grow"><b>${esc(v.title)}</b></span>${ic('fwd')}`,'dig-next',{key:'memo',id:v.key});
/* 더 알아보기: 누르면 그 자리에서 알아보고, 다 되면 그 자리에 펼쳐진다 */
const digAsks=d=>asList(d.more).map((v,i)=>{
 const name=esc(v.q||'더 알아보기');
 if(v.state==='done')return `<div class="dig-more" data-focus="q${i}"><h2>${name}</h2>${words(v.sum)}${fact(asList(v.points).map(o=>[o.t,o.d]))}${v.url&&v.url!==d.url?btn('me-url','출처 열기',`<span class="truncate">${esc(v.source||'출처')}</span>${ic('window')}`,'dig-src',{url:v.url}):''}</div>`;
 if(v.state==='busy')return `<div class="dig-next">${mark('run')}<span class="grow"><small>알아보고 있어요</small><b>${name}</b></span></div>`;
 return btn('me-ask',name,`${ic('search')}<span class="grow">${v.state==='failed'?`<small>${esc(v.fail||'알아보지 못했어요')}</small>`:''}<b>${name}</b></span>${ic('fwd')}`,'dig-next',{i,id:d.key})
}).join('');
function digFiles(d){
 const all=asList(d.files),pics=all.filter(f=>f.view==='image'),rest=all.filter(f=>f.view!=='image'),at=f=>esc(API+f.url);
 return (pics.length?`<div class="shots">${pics.map(f=>btn('me-url',f.name||'사진',`<img alt="${esc(f.name||'사진')}" loading="lazy" src="${at(f)}?small=1">`,'',{url:API+f.url})).join('')}</div>`:'')+rest.map(f=>btn('me-url',(f.name||'파일')+' 열기',`${ic('doc')}<span class="grow truncate">${esc(f.name||'파일')}</span>${ic('window')}`,'dig-next',{url:API+f.url})).join('')
}
const digSay=(d,p)=>p.tab==='found'||!d.memo||d.state==='read'?'':`<form class="dig-ask" data-form="ask"><textarea rows="1" id="auto-ask" data-id="${d.key}" placeholder="이 자료에 대해 묻거나 시키기" aria-label="이 자료에 대해 묻거나 시키기" maxlength="400" autocomplete="off"></textarea>${icon('au-ask','보내기','up',{},'send')}</form>`;
/* 왼쪽 끝은 버리기, 오른쪽 끝은 바로 진행하는 검은 단추. 그 사이에는 하나까지만 */
function digActs(d,p){
 const b=(k,t,cls,hint='')=>btn('me-act',t,t,cls,{k,id:d.key},hint?`aria-keyshortcuts="${hint}"`:''),left=icon('me-act',p.tab==='found'?'버리기 ⌫':'버리기','trash',{k:'drop',id:d.key})+(d.memo&&p.tab!=='found'?icon('me-more','더 보기','more',{id:d.key}):'')+`<p class="dig-note grow">${['run','read'].includes(d.state)?mark('run'):''}${esc(digNote(d))}</p>`;
 if(d.state==='read')return left;
 if(digStay(d,ME.stay)){   // 방금 정했다. 왼쪽은 이 자료, 오른쪽은 다음 자료의 단추이고, 누른 단추가 그 자리에서 한 일을 말한다
  const gave=t=>`<span class="dig-gave" role="status">${DIG_CHECK}${t}</span>`,run=digWorked(d),found=p.tab==='found',went=`<p class="dig-note grow went">${digWent(d)}</p>`;
  const thread=btn('thread','스레드 보기','스레드 보기','soft',{id:d.thread||''},d.thread?'':'disabled');
  if(!found)return went+(ME.gave?gave('맡겼어요'):thread);
  return went+(ME.gave==='keep'?gave('저장했어요'):run?thread:b('unkeep','되돌리기','soft'))+(ME.gave==='do'?gave('맡겼어요'):btn('me-next',digNext(d.key)?'다음 자료':'마치기',digNext(d.key)?'다음 자료':'마치기','primary',{id:d.key},'aria-keyshortcuts="Enter"'))
 }
 if(digWorked(d))return left+(d.thread?btn('thread','스레드 보기','스레드 보기','soft',{id:d.thread}):'');
 const go=d.act?d.who==='mine'?(d.remind?'':b('remind','내일 알려 주기','primary')):b('do',d.act,'primary'):'';
 if(p.tab!=='found')return left+(d.turn?b('later','나중에','soft'):p.sub==='past'?b('front','다시 꺼내기','soft'):'')+go;
 return left+b('keep','저장',go?'soft':'primary','Enter')+go
}
const digForm=d=>`<div class="dig-text"><h2>고치기</h2><div class="card write"><input id="memo-title" data-id="${d.key}" maxlength="100" aria-label="제목" autocomplete="off" value="${esc(ME.edit.title)}"><textarea id="memo-text" data-id="${d.key}" rows="5" maxlength="2000" aria-label="${d.url?'함께 적은 말':'메모'}" placeholder="${d.url?'함께 남길 메모':'메모'}">${esc(ME.edit.text)}</textarea></div></div><div class="dig-acts"><span class="grow"></span>${btn('me-edit-no','취소','취소','soft')}${btn('me-edit-yes','저장','저장','primary')}</div>`;
// 저장한 큰 카드는 그대로, 두 탭의 목록만 한 가지 모양으로.
const memoLine=(d,saved=false,past=false)=>{
 const {title,note}=digListText(d,saved,past);
 const icon=digDraws()?digPic(d):digKindIcon(digKinds.get(d.kind)?.[1]||'note');
 return `${icon}<span class="grow"><b>${esc(title)}</b>${note?`<small class="truncate">${esc(note)}</small>`:''}</span><i class="dig-state">${dotOf(d)}</i>`;
};
const cardOne=(d,past)=>{
 if(!digKeptGrid())return btn('memo-one',d.title+' 열기',memoLine(d,true,past),'dig-card memo-line'+(d.turn?' is-turn':''),{key:'memo',id:d.key});
 const art=digDraws(), note=art?digTileLine(d,past):digSavedLine(d,past);
 const icon=art?'':digKindIcon(digKinds.get(d.kind)?.[1]||'note');
 const line=`<span class="grow"><b>${esc(d.title||'메모')}</b>${note?`<small class="truncate">${esc(note)}</small>`:''}</span>`;
 return btn('memo-one',d.title+' 열기',`${art?digPic(d):icon}<span class="dig-name">${line}${dotOf(d)}</span>`,'dig-card'+(d.turn?' is-turn':''),{key:'memo',id:d.key});
};
const cardsOf=(l,past)=>`<div class="dig-cards${digKeptGrid()?digDraws()?'':' is-notes':' is-list'}">${l.map(d=>cardOne(d,past)).join('')}</div>`;
const toolsOf=l=>`<div class="dig-tools">${l.map(d=>btn('memo-one',d.title+' 열기',memoLine(d),'dig-tool memo-line'+(d.turn?' is-turn':''),{key:'memo',id:d.key})).join('')}</div>`;
const pageOf=(html,tab)=>`<div class="dig-page" data-focus="page-${tab}">${html}${digFoot(tab)}</div>`;
const keptPage=()=>S.dig.kept.length?pageOf(cardsOf(S.dig.kept),'kept'):`<div class="dig-none">${S.dig.past.kept.length?empty('요즘 저장한 것이 없어요','일주일이 지난 것은 지난 자료에 모여 있어요'):empty('아직 메모가 없어요','',textBtn('manage-memo','메모 쓰기'))}${digFoot('kept')}</div>`;
const toolRow=(d,on)=>btn('memo-one',(d.tool||d.title)+' 열기',memoLine(d),'dig-row memo-line'+(d.turn?' is-turn':''),{key:'memo',id:d.key},on?'aria-current="true"':'');
const twoPage=(rows,foot,now)=>`<div class="dig-two"><div class="dig-side"><div class="dig-list"><i class="dig-hl" style="${ME.lit}"></i>${rows}</div>${foot}</div><div class="dig-now">${now}</div></div>`;
const toolPage=(p,d)=>d?twoPage(S.dig.installed.map(v=>toolRow(v,v===d)).join(''),digFoot('installed'),digStage(d,p)):`<div class="dig-none">${S.dig.past.installed.length?empty('요즘 적용한 것이 없어요','일주일이 지난 것은 지난 자료에 있어요'):empty('아직 적용한 것이 없어요','plop 에 맡긴 자료가 여기에 모여요')}${digFoot('installed')}</div>`;
const subHead=(p,title,hint='')=>`<div class="dig-head">${crumb(digTab(p.tab))}<h1>${title}</h1>${hint?`<p>${hint}</p>`:''}</div>`;
const pastPage=p=>`<div class="dig-page" data-focus="past-${p.tab}">${subHead(p,'지난 자료')}${p.tab==='kept'?cardsOf(S.dig.past.kept,true):toolsOf(S.dig.past.installed)}</div>`;
const binPage=()=>`<div class="dig-page" data-focus="bin">${subHead(X.pick,'휴지통',S.dig.bin.length?'30일이 지나면 완전히 지워져요':'휴지통이 비어 있어요')}<div class="dig-tools">${S.dig.bin.map(d=>`<div class="dig-tool" data-id="${d.key}">${digPic(d)}<span class="grow"><b>${esc(d.title)}</b><small>${esc(d.when)} 버림 · ${+d.left||0}일 남음</small></span>${textBtn('me-act','복구','soft',{k:'back',id:d.key})}</div>`).join('')}</div></div>`;
/* 그린 뒤: 고른 자리의 바탕을 옮기고, 새로 나온 그림은 제자리에서 살짝 자리를 잡는다 */
function memoPaint(){
 const p=X.pick,d=S.dig&&p?.id&&digOf(p.id),row=q('.dig-row[aria-current]'),hl=q('.dig-hl');
 const box=q('.dig-text');
 ME.said=digFollow(box,d,ME.said,8,reduce.matches);digEdges(box,q('.dig-ends'));
 if(hl){
  const first=!ME.lit||ME.side!==p.tab;ME.side=p.tab;ME.lit=row?`transform:translateY(${row.offsetTop}px);height:${row.offsetHeight}px`:'opacity:0;'+ME.lit.replace('opacity:0;','');
  if(first)hl.style.transition='none';hl.style.cssText=ME.lit+(first?';transition:none':'');if(first){hl.offsetWidth;hl.style.transition=''}
  if(ME.shown!==p.id)row?.scrollIntoView({block:'nearest',behavior:first||reduce.matches?'auto':'smooth'})
 }else ME.lit='';
 ME.after?.();ME.after=null;digHunt(q('[data-hunt]'),DIG,night());digShowEnd(q('[data-dig-end]'),night());
 if(!S.dig||digFind.hold||ME.shown===p.id)return;
 ME.shown=p.id;digSee(DIG,p.id,()=>X.tool==='memo'&&X.pick?.id===p.id);
 const img=q('.dig-hero img'),l=S.dig.found,i=l.findIndex(v=>v.key===p.id);
 for(const v of [l[i+1],l[i-1]])if(digDraws()&&i>=0&&v?.pic)new Image().src=digPicOf(v,night());
 if(img&&!reduce.matches)img.decode().catch(()=>{}).then(()=>img.isConnected&&img.animate([{transform:'scale(.95)'},{transform:'none'}],{duration:300,easing:'cubic-bezier(.2,.8,.2,1)'}))
}
/* 찾은 자료가 줄마다 차례로 올라온다 */
function memoReveal(){
 const up=()=>{
  if(X.tool!=='memo')return;renderTool();if(reduce.matches)return;
  [q('.dig-stage'),...qa('.dig-row')].filter(Boolean).forEach((e,i)=>e.animate([{opacity:0,transform:`translateY(${i?16:28}px)`},{opacity:1,transform:'none'}],{duration:440,delay:Math.max(0,i-1)*50,fill:'backwards',easing:'cubic-bezier(.22,1,.36,1)'}))
 },was=q('.dig-end');
 if(!was||reduce.matches)return up();
 was.animate([{opacity:1},{opacity:0,transform:'translateY(-12px)'}],{duration:200,easing:'ease-in'}).onfinish=up
}
/* 버린 줄은 그 자리에서 접히고, 되돌린 줄은 다시 벌어진다 */
const FOLD={duration:240,easing:'cubic-bezier(.3,.7,.2,1)'};
const lineOf=id=>qa('.dig-row,.dig-tool[data-id]').find(r=>r.dataset.id===id);
function foldRow(id){
 const row=lineOf(id);if(!row||reduce.matches)return null;
 const h=row.offsetHeight,next=row.nextElementSibling,ghost=doc.createElement('div');
 ghost.className=row.className+' is-leaving';ghost.innerHTML=row.innerHTML;ghost.setAttribute('aria-hidden','true');ghost.inert=true;
 return()=>{
  if(next?.isConnected)next.before(ghost);else (q('.dig-list')||q('.dig-tools'))?.append(ghost);
  ghost.animate([{height:h+'px',opacity:1},{opacity:0,offset:.5},{height:0,opacity:0}],FOLD).onfinish=()=>ghost.remove()
 }
}
/* 목록의 그림이 간 칸의 이름으로 옮겨 가고, 이름이 살짝 받는다. 돌려준 것은 다시 그린 뒤에 부른다 */
function flyPic(id,tab){
 const pic=lineOf(id)?.querySelector('.dig-pic'),room=q('#library');if(!pic||reduce.matches)return null;
 const a=pic.getBoundingClientRect(),box=room.getBoundingClientRect(),z=room.offsetWidth/box.width||1,ghost=pic.cloneNode(true);
 return()=>{
  const to=q(`[data-do=me-tab][data-k=${tab}]`);if(!to)return;const b=to.getBoundingClientRect();
  ghost.className='dig-pic dig-fly';ghost.style.cssText=`left:${(a.left-box.left)*z}px;top:${(a.top-box.top)*z}px;width:${a.width*z}px`;room.append(ghost);
  const x=(b.left+b.width/2-a.left-a.width/2)*z,y=(b.top+b.height/2-a.top-a.height/2)*z;
  ghost.animate([{transform:'none',opacity:1},{opacity:1,offset:.7},{transform:`translate(${x}px,${y}px) scale(.42)`,opacity:0}],{duration:440,easing:'cubic-bezier(.4,0,.15,1)'}).onfinish=()=>{
   ghost.remove();to.animate([{transform:'none'},{transform:'scale(1.05)',offset:.35},{transform:'none'}],{duration:260,easing:'cubic-bezier(.2,.8,.2,1)'})
  }
 }
}
function openRow(id){const row=lineOf(id);if(row&&!reduce.matches)row.animate([{height:0,minHeight:0,opacity:0},{opacity:0,offset:.4},{height:row.offsetHeight+'px',minHeight:0,opacity:1}],FOLD)}
