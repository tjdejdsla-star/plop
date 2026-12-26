/* 메모 화면의 모양: 위의 칸 셋과 적는 칸, 왼쪽 세로 목록, 오른쪽에 나와 있는 하나 */
const night=()=>node.dataset.theme==='dark';
const artOf=p=>API+(night()?p.d:p.l);
const digPic=(d,cls='dig-pic')=>`<span class="${cls}"><img alt="" draggable="false" decoding="async" src="${esc(d.pic?artOf(d.pic):stillOf('end'))}"></span>`;
const stillOf=k=>API+`/dig/pic/${k}-${S.dig?.art||'solid'}-${night()?'d':'l'}`;
const dotOf=d=>d.turn?mark('me'):d.state==='run'||d.state==='read'?mark('run'):d.new?mark('new'):'';
const digMark=k=>{
 const l=S.dig[k],n=k==='found'?l.filter(d=>d.new).length:0;
 return n?`<small>${n}</small>`:k==='kept'&&l.some(d=>d.turn)?mark('me'):k==='installed'&&l.some(d=>d.state==='run')?mark('run'):''
};
const checkMark='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5.500 12.500l4.200 4.200 8.800-9.400"/></svg>';
const sameWords=v=>String(v||'').replace(/[\s.]/g,'');
function memoPage(){
 memoWatch();if(!S.dig)return loadable();
 const p=memoSpot(),d=p.id&&p.id!=='end'?digOf(p.id):null;
 const tabs=tabsNow().map(([k,l])=>`<button type="button" role="tab" data-do="me-tab" data-k="${k}" aria-selected="${p.tab===k}">${l}${digMark(k)}</button>`).join('');
 const body=p.sub==='bin'?binPage():p.tab==='found'?foundPage(p,d):d?`<div class="dig-one">${crumb(p.sub==='past'?'지난 것':TABS.find(([k])=>k===p.tab)[1])}${digStage(d,p)}</div>`:p.sub==='past'?pastPage(p):p.tab==='kept'?keptPage():toolPage();
 return `<header class="dig-top"><div class="dig-tabs" role="tablist" aria-label="메모">${tabs}</div><label class="jot">${ic('plus')}<input id="memo-new" placeholder="링크나 생각 적기" aria-label="링크나 생각 적기" maxlength="4000" autocomplete="off"></label></header>${body}`
}
const crumb=label=>btn('me-up',label+' 목록으로',ic('back')+`<span>${label}</span>`,'dig-crumb');
/* 목록 아래의 조용한 줄 */
const footRow=(a,label,name,n,data)=>btn(a,label,ic(name)+`<span class="grow">${label}</span>`+(n?`<small>${n}</small>`:''),'dig-foot-row',data);
function digFoot(tab){
 const past=S.dig.past[tab]?.length,bin=S.dig.bin.length,find=S.dig.busy||ME.busy;
 const rows=[tab==='found'&&(find?`<div class="dig-foot-row">${mark('run')}<span class="grow">찾고 있어요</span></div>`:footRow('me-find','지금 찾아 보기','spark')),past&&footRow('me-sub','지난 것 보기','hist',past,{k:'past'}),bin&&tab!=='installed'&&footRow('me-sub','휴지통','trash',bin,{k:'bin'})].filter(Boolean);
 return rows.length?`<div class="dig-foot">${rows.join('')}</div>`:''
}
const digRow=(d,on)=>btn('memo-one',d.title+' 열기',`${digPic(d)}<span class="grow"><b>${esc(d.title)}</b><small class="truncate">${esc([d.kind,d.src].filter(Boolean).join(' · '))}</small></span>${d.kept?`<i class="dig-check" role="img" aria-label="담음">${checkMark}</i>`:d.new?mark('new'):''}`,'dig-row',{key:'memo',id:d.key},on?'aria-current="true"':'');
function foundPage(p,d){
 const l=S.dig.found;
 if(!l.length)return `<div class="dig-none">${empty('아직 찾아 온 것이 없어요',S.dig.busy?'지금 찾고 있어요':'하시는 일에 쓸 만한 것을 plop 이 찾아 여기에 둬요',S.dig.busy?'':textBtn('me-find','지금 찾아 보기'))}${digFoot('kept')}</div>`;
 let day='';
 const rows=l.map(v=>{const n=v.day===day?'':`<h3>${esc(day=v.day)}<small>${l.filter(o=>o.day===day).length}</small></h3>`;return n+digRow(v,v.key===p.id)}).join('');
 return `<div class="dig-two"><div class="dig-side"><div class="dig-list"><i class="dig-hl" style="${ME.lit}"></i>${rows}</div>${digFoot('found')}</div><div class="dig-now">${d?digStage(d,p):endPage()}</div></div>`
}
function endPage(){
 const l=S.dig.found,kept=l.filter(d=>d.kept).length,left=l.filter(d=>d.new).length,gone=S.dig.bin.filter(d=>d.when==='오늘'||d.day==='오늘').length;
 const say=left?`아직 안 본 것이 ${left}개 있어요`:[kept&&`담은 것 ${kept}`,gone&&`오늘 버린 것 ${gone}`].filter(Boolean).join(' · ')||'또 찾아 둘게요';
 return `<div class="dig-end"><span class="dig-pic"><img alt="" src="${stillOf('end')}"></span><h1>오늘은 여기까지예요</h1><p>${say}</p>${btn('memo-one','앞의 것 다시 보기','앞의 것 다시 보기','soft',{key:'memo',id:l.at(-1).key})}</div>`
}
/* 앞에 나온 하나: 왼쪽은 그림, 오른쪽은 이야기, 단추는 늘 같은 자리 */
const fact=rows=>{const l=rows.filter(([,t])=>t);return l.length?`<ul class="dig-facts">${l.map(([t,d])=>`<li><b>${esc(t)}</b><span>${esc(d)}</span></li>`).join('')}</ul>`:''};
const part=(name,html)=>html?`<h3>${name}</h3>${html}`:'';
const words=t=>t?`<p class="dig-say">${esc(t)}</p>`:'';
function digStage(d,p){
 const edit=ME.edit?.id===d.key;
 return `<div class="dig-stage"><div class="dig-hero" data-focus="hero">${digPic(d,S.dig.art==='line'?'dig-pic is-line':'dig-pic')}</div><div class="dig-tale" data-focus="t${d.key}">${edit?digEdit(d):`<div class="dig-text">${digStory(d,p)}</div>${digSay(d,p)}<div class="dig-acts">${digActs(d,p)}</div>`}</div></div>`
}
function digStory(d,p){
 const from=esc([d.kind,d.name&&d.name!==d.src&&d.name.length<=24?d.name:'',d.src].filter(Boolean).join(' · ')),is=d.is&&(d.is+(d.state==='run'||d.state==='read'?mark('run'):''))||(d.kept?'담아 뒀어요':'');
 const said=d.say&&sameWords(d.say)!==sameWords(d.title)?d.say:'',sum=d.sum||d.one||'',canDo=d.act&&!['run','done','fail','read'].includes(d.state);
 const kin=d.group?S.dig.kept.filter(v=>v.group===d.group&&v!==d):[],log=easy()?[]:asList(d.log).map(l=>(l.text||'').match(/^다시 봤어요\. *(.+)/)?.[1]).filter(Boolean).slice(-5);
 return `<p class="dig-meta">${d.url?btn('me-url','원본 열기',`<span class="truncate">${from||'원본'}</span>${ic('window')}`,'',{url:d.url}):`<span class="truncate">${from}</span>`}<em>${is}</em></p><h1>${esc(d.title)}</h1>
  ${d.state==='read'?`<p class="dig-sum">읽고 정리하면 여기에 보여 드릴게요</p>`:`<p class="dig-sum">${esc(sum)}</p>`}${fact(asList(d.points).map(v=>[v.t,v.d]))}
  ${said?`<p class="dig-mine">${esc(said)}</p>`:''}${digFiles(d)}
  ${part('plop 의 생각',words(d.turn&&sameWords(d.ask)!==sameWords(d.why)?d.ask:'')+words(d.why)+fact([['쓸 곳',d.place],['드는 품',d.cost],['걸리는 것',d.block]]))}
  ${canDo?part('맡기면',words(d.step)):''}${d.result?part('한 일',words(d.result)):''}
  ${d.remind&&!['run','done'].includes(d.state)?part('알림',`<div class="dig-line"><span class="grow">${esc(rmSay({remind:d.remind}).replace(/ 알림$/,''))}</span>${textBtn('me-act','바꾸기','soft',{k:'when',id:d.key})}</div>`):''}
  ${asList(d.other).length&&d.state!=='run'&&d.state!=='done'?part('다른 곳에 쓴다면',d.other.map((o,i)=>`<div class="dig-line"><span class="grow"><b>${esc(o.program)}</b>${esc(o.idea)}</span>${textBtn('me-act','이걸로','soft',{k:'other',i,id:d.key})}</div>`).join('')):''}
  ${digAsks(d)}${kin.length?part('함께 모은 것',kin.map(v=>digLink(v,'')).join('')):''}${log.length?part('다시 본 기록',log.map(words).join('')):''}
  ${asList(d.talk).length?part('이어서 한 말',`<div class="chatty" aria-live="polite">${d.talk.map((t,i)=>`<p class="mine">${esc(t.me)}</p>${t.re?`<p class="back">${esc(t.re)}</p>`:i===d.talk.length-1&&d.wait?`<p class="back wait">${mark('run')}${d.stuck?'곧 다시 볼게요':'다시 보고 있어요'}</p>`:''}`).join('')}</div>`):''}`
}
const digLink=(v,small)=>btn('memo-one',v.title+' 열기',`${digPic(v)}<span class="grow">${small?`<small>${small}</small>`:''}<b>${esc(v.title)}</b></span>${ic('fwd')}`,'dig-next',{key:'memo',id:v.key});
/* 더 알아보기: 누르면 그 자리에서 알아보고, 다 되면 그 자리에 펼쳐진다 */
const digAsks=d=>asList(d.more).map((v,i)=>{
 const name=esc(v.q||'더 자세히');
 if(v.state==='done')return `<div class="dig-more" data-focus="q${i}"><h2>${name}</h2>${words(v.sum)}${fact(asList(v.points).map(o=>[o.t,o.d]))}${v.url&&v.url!==d.url?btn('me-url','본 곳 열기',`<span class="truncate">${esc(v.source||'본 곳')}</span>${ic('window')}`,'dig-src',{url:v.url}):''}</div>`;
 if(v.state==='busy')return `<div class="dig-next">${mark('run')}<span class="grow"><small>알아보고 있어요</small><b>${name}</b></span></div>`;
 return btn('me-ask',name,`${ic('search')}<span class="grow"><small>${v.state==='failed'?esc(v.fail||'알아보지 못했어요'):'더 알아보기'}</small><b>${name}</b></span>${ic('fwd')}`,'dig-next',{i,id:d.key})
}).join('');
function digFiles(d){
 const all=asList(d.files),pics=all.filter(f=>f.view==='image'),rest=all.filter(f=>f.view!=='image'),at=f=>esc(API+f.url);
 return (pics.length?`<div class="shots">${pics.map(f=>btn('me-url',f.name||'사진',`<img alt="${esc(f.name||'사진')}" loading="lazy" src="${at(f)}?small=1">`,'',{url:API+f.url})).join('')}</div>`:'')+rest.map(f=>btn('me-url',(f.name||'파일')+' 열기',`${ic('doc')}<span class="grow truncate">${esc(f.name||'파일')}</span>${ic('window')}`,'dig-next',{url:API+f.url})).join('')
}
const digSay=(d,p)=>p.tab==='found'||!d.memo||d.state==='read'?'':`<form class="dig-ask" data-form="ask"><input id="auto-ask" data-id="${d.key}" placeholder="이어서 말하기" aria-label="이어서 말하기" maxlength="400" autocomplete="off">${icon('au-ask','보내기','up',{},'send')}</form>`;
/* 왼쪽 끝은 버리기, 오른쪽 끝은 바로 진행하는 검은 단추. 그 사이에는 하나까지만 */
function digActs(d,p){
 const b=(k,t,cls,hint='')=>btn('me-act',t,t,cls,{k,id:d.key},hint?`aria-keyshortcuts="${hint}"`:''),left=icon('me-act',p.tab==='found'?'버리기 ⌫':'버리기','trash',{k:'drop',id:d.key})+(d.memo&&p.tab!=='found'?icon('me-more','더 보기','more',{id:d.key}):'')+'<span class="grow"></span>';
 if(d.state==='read')return left;
 if(['run','done','fail'].includes(d.state))return left+(p.tab==='found'&&d.undo?b('unkeep','담기 취소','soft'):'')+(d.thread?btn('thread','스레드 보기','스레드 보기','soft',{id:d.thread}):'');
 const go=d.act?d.who==='mine'?(d.remind?'':b('remind','내일 알려 주기','primary')):b('do',d.act,'primary'):'';
 if(p.tab!=='found')return left+(d.turn?b('later','나중에','soft'):p.sub==='past'?b('front','다시 꺼내 두기','soft'):'')+go;
 return left+(d.kept?b('unkeep','담기 취소','soft')+go:b('keep','담기',go?'soft':'primary','Enter')+go)
}
const digEdit=d=>`<div class="dig-text"><h2>고치기</h2><div class="card write"><input id="memo-title" data-id="${d.key}" maxlength="100" aria-label="제목" autocomplete="off" value="${esc(ME.edit.title)}"><textarea id="memo-text" data-id="${d.key}" rows="5" maxlength="2000" aria-label="${d.url?'함께 적은 말':'메모'}" placeholder="${d.url?'함께 적어 둘 말':'메모'}">${esc(ME.edit.text)}</textarea></div></div><div class="dig-acts"><span class="grow"></span>${btn('me-edit-no','취소','취소','soft')}${btn('me-edit-yes','저장','저장','primary')}</div>`;
/* 담아 둔 것은 그림이 보이게 늘어놓고, 설치한 것은 이름과 마지막에 쓴 때를 한 줄로 */
const cardOne=(d,past)=>btn('memo-one',d.title+' 열기',`${digPic(d)}<span class="dig-name"><b>${esc(d.title)}</b>${dotOf(d)}</span><small class="truncate">${esc(d.state==='read'?'읽고 있어요':d.turn?'답을 기다려요':d.remind&&!d.state?rmSay({remind:d.remind}):past?d.when:d.src||d.one||'')}</small>`,'dig-card'+(d.turn?' is-turn':''),{key:'memo',id:d.key});
const cardsOf=(l,past)=>`<div class="dig-cards">${l.map(d=>cardOne(d,past)).join('')}</div>`;
const toolsOf=l=>`<div class="dig-tools">${l.map(d=>btn('memo-one',d.title+' 열기',`${digPic(d)}<span class="grow"><b class="truncate">${esc(d.tool||d.title)}</b><small class="truncate">${esc(d.state==='run'?'설치하고 있어요':d.one||d.title)}</small></span>${d.state==='run'?mark('run'):`<time>${esc(d.used||'')}</time>`}`,'dig-tool',{key:'memo',id:d.key})).join('')}</div>`;
const pageOf=(html,tab)=>`<div class="dig-page" data-focus="page-${tab}">${html}${digFoot(tab)}</div>`;
const keptPage=()=>S.dig.kept.length?pageOf(cardsOf(S.dig.kept),'kept'):`<div class="dig-none">${S.dig.past.kept.length?empty('요즘 담아 둔 것이 없어요','일주일이 지난 것은 지난 것에 모여 있어요'):empty('아직 메모가 없어요','',textBtn('manage-memo','메모 쓰기'))}${digFoot('kept')}</div>`;
const toolPage=()=>S.dig.installed.length?pageOf(toolsOf(S.dig.installed),'installed'):`<div class="dig-none">${S.dig.past.installed.length?empty('요즘 쓴 것이 없어요','일주일 넘게 쓰지 않은 것은 지난 것에 있어요'):empty('아직 설치한 것이 없어요','찾아 온 도구를 설치하면 여기에 모여요')}${digFoot('installed')}</div>`;
const subHead=(p,title,hint='')=>`<div class="dig-head">${crumb(TABS.find(([k])=>k===p.tab)[1])}<h1>${title}</h1>${hint?`<p>${hint}</p>`:''}</div>`;
const pastPage=p=>`<div class="dig-page" data-focus="past-${p.tab}">${subHead(p,'지난 것')}${p.tab==='kept'?cardsOf(S.dig.past.kept,true):toolsOf(S.dig.past.installed)}</div>`;
const binPage=()=>`<div class="dig-page" data-focus="bin">${subHead(X.pick,'휴지통',S.dig.bin.length?'30일이 지나면 완전히 지워져요':'휴지통이 비어 있어요')}<div class="dig-tools">${S.dig.bin.map(d=>`<div class="dig-tool" data-id="${d.key}">${digPic(d)}<span class="grow"><b class="truncate">${esc(d.title)}</b><small>${esc(d.when)} 버림 · ${+d.left||0}일 남음</small></span>${textBtn('me-act','복구','soft',{k:'back',id:d.key})}</div>`).join('')}</div></div>`;
/* 그린 뒤: 고른 자리의 바탕을 옮기고, 새로 나온 그림은 제자리에서 살짝 자리를 잡는다 */
function memoPaint(){
 const p=X.pick,d=S.dig&&p?.id&&digOf(p.id),row=q('.dig-row[aria-current]'),hl=q('.dig-hl');
 if(hl){
  const first=!ME.lit;ME.lit=row?`transform:translateY(${row.offsetTop}px);height:${row.offsetHeight}px`:'opacity:0;'+ME.lit.replace('opacity:0;','');
  if(first)hl.style.transition='none';hl.style.cssText=ME.lit+(first?';transition:none':'');if(first){hl.offsetWidth;hl.style.transition=''}
  if(ME.shown!==p.id)row?.scrollIntoView({block:'nearest',behavior:first||reduce.matches?'auto':'smooth'})
 }else ME.lit='';
 if(!S.dig||ME.shown===p.id)return;
 ME.shown=p.id;memoSee(d);
 const img=q('.dig-hero img'),l=S.dig.found,i=l.findIndex(v=>v.key===p.id);
 for(const v of [l[i+1],l[i-1]])if(i>=0&&v?.pic)new Image().src=artOf(v.pic);
 if(img&&!reduce.matches)img.decode().catch(()=>{}).then(()=>img.isConnected&&img.animate([{transform:'scale(.95)'},{transform:'none'}],{duration:300,easing:'cubic-bezier(.2,.8,.2,1)'}))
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
function openRow(id){const row=lineOf(id);if(row&&!reduce.matches)row.animate([{height:0,minHeight:0,opacity:0},{opacity:0,offset:.4},{height:row.offsetHeight+'px',minHeight:0,opacity:1}],FOLD)}
