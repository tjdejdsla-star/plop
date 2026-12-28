const inspectorItems=[['preview','미리보기'],['changes','변경'],['files','파일'],['terminal','터미널']];
const viewports={phone:[390,844,'휴대폰'],tablet:[820,1180,'태블릿'],desktop:[1440,900,'데스크톱']};
function outputPlace(){
 const t=scopedJob();
 return t?'thread:'+t.id:X.pin&&X.job?'':place()
}
function insertFeedback(text){
 const owner=scopedJob();
 if(owner&&(owner.project!==X.project||(X.thread&&owner.id!==X.thread)))visit(owner.project,owner.id);
 else if(X.pin&&X.job&&!owner){message('있던 스레드에서 고칠 수 있어요');return}
 if(draft().targets.length||draft().whole){
  message('적던 글이 있어요. 보낼 곳을 봐 주세요');return
 }
 addText(text)
}
const jobFile=()=>X.panel?.file||(X.panel?.status==='done'?null:asList(D.done).find(r=>+r.id===X.job)?.file);   // 끝난 작업에 파일이 없다면 그새 지운 것이다
/* 이어 시키면 같은 일이 같은 이름의 파일을 고친다. 마지막으로 손댄 때와 다시 불러오기를 누른 때를 붙여야 글도 그림도 새 것을 읽는다. 보고를 다듬는 일(gate)은 파일을 건드리지 않는다 */
const jobURL=()=>API+'/jobs/'+X.job+'/file?v='+Math.max(0,...asList(X.panel?.runs).filter(r=>r.kind!=='gate').map(r=>+r.finished||0))+(X.asked?'-'+X.asked:'');
function chooseJob(id,force=false,owner=0,load=true){
 if(!force&&X.job===+id)return;
 cancelTerm();inspectorRequest?.abort();X.job=+id||0;X.owner=+owner||0;X.panel=X.patch=null;X.file='';X.fileData=null;X.folder='';
 X.locate=false;X.compare=false;X.term=null;X.terms=null;X.shot=0;
 if(!load||!seesPanel())return;
 loadPanel()
}
async function loadPanel(quiet=false,again=false){
 const seq=++X.panelSeq,id=X.job;
 if(again)X.asked=Date.now();
 inspectorRequest?.abort();inspectorRequest=new AbortController();const sig=inspectorRequest.signal;
 const ready=()=>seq===X.panelSeq&&!sig.aborted&&X.on;
 if(!quiet){X.panelBusy=!!id;X.panelError=X.diffError=false;renderInspector()}
 if(X.tab==='files'&&!quiet)again&&X.fileData?browse(X.fileData.path,true):browse(X.folder||'');
 if(X.tab==='terminal'&&!quiet)loadTerms();
 if(!id)return;
 if(again)careLoad(id,true);
 const loadJob=jget('/jobs/'+id+'?desktop=1',sig).then(data=>{
  if(!data.job||data.job.id&&+data.job.id!==id)throw Error('job');
  if(ready()){X.panel=data.job;X.owner=data.job.thread||X.owner;X.panelBusy=X.panelError=false;renderInspector()}
 }).catch(()=>{if(ready()){X.panelBusy=false;X.panelError=true;renderInspector()}});
 const loadDiff=jget('/jobs/'+id+'/diff',sig).then(data=>{
  if(ready()){X.patch=data;X.diffError=false;renderInspector()}
 }).catch(()=>{if(ready()){X.diffError=true;renderInspector()}});
 await Promise.allSettled([loadJob,loadDiff])
}
function showPanel(tab,force=true){
 if(!inspectorItems.some(([k])=>k===tab))return;
 if(X.tab==='terminal'&&tab!=='terminal')cancelTerm();
 X.tab=tab;write('inspector',tab);X.deep=inRoom();if(X.deep&&!X.job)chooseJob(rowsHere().find(r=>r.job)?.job||0,true,0,false);X.subtle=false;X.inspect=true;X.peek=here();X.quiet=false;
 write('inspect',true);layout();
 if(force)loadPanel();else renderInspector()
}
function look(d){
 const t=item(d.id),job=Number(d.job)||t?.job;
 if(!job){if(t)visit(t.project,t.id);else message('아직 결과가 없어요');return}
 if(!inWork()){if(!t){pickMade(job);return}visit(t.project,t.id)}   // 홈과 메모에는 결과를 보일 자리가 없다
 X.pin=false;chooseJob(job,false,t?.id,false);showPanel('preview',!X.panel||+X.panel?.id!==job);
 renderConversation()
}
function renderInspector(){
 if(!ui||!seesPanel())return;
 if(guiding()){renderBeside();return}
 q('#inspect').classList.remove('guiding');
 const n=asList(X.patch?.files).length,job=X.panel,t=scopedJob(),bar=q('#inspect-bar'),output=q('#output');
 const label=t?.title||job?.title||(X.job?'작업 #'+X.job:currentTitle()),where=jobFile()?.name||'';
 const tabs=inspectorItems.filter(([k])=>!easy()||k==='preview'),one=tabs.length<2;q('#shell').classList.toggle('one-tab',one);
 const shut=X.tool==='made'?'':icon('inspector','검토 창 닫기','x');
 const back=inRoom()?icon('beside-back','뒤로','back'):'';
 setHtml('#inspect-tabs',one?'':(back+tabs.map(([k,l])=>btn('inspect-tab',l,l+(k==='changes'&&n?' <small>'+n+'</small>':''),'tab '+(X.tab===k?'chosen':''),{tab:k},'aria-pressed="'+(X.tab===k)+'"')).join('')+
  '<span class="grow"></span>'+(asksContext(job)?icon('meta','작업 정보','info'):'')+shut));
 /* 지금 보이는 것이 무엇인지 앞에 적는다: 시안, 수정 전후, 지난 결과, 결과. 다른 스레드의 것이면 그 이름도 */
 const own=X.tool==='made'||!t||t.id===(X.thread||X.beside),set=pickSet(),what=whatShown(job,set),name=set?set.acts[set.on].label:where?resultCard.called(where).replace(/\.\w+$/,''):own&&what!=='결과'?'':label;
 setHtml(bar,(one?back:'')+(set?'<span class="what">시안</span>'+set.acts.map((a,i)=>btn('pick-shown',`시안 ${i+1} · ${a.label}`,String(i+1),'nth '+(i===set.on?'chosen':''),{i},`aria-pressed="${i===set.on}"`)).join('')+`<span class="named truncate">${esc(name)}</span>`:
  btn('pick-job','검토할 결과 선택',`<span class="what">${what}</span><span class="truncate">${esc(name)}</span>${ic('chev')}`,'select'))+
  '<div class="grow"></div>'+(own?'':`<span class="truncate muted">${esc(label)}</span>`)+
  icon('reload-panel','다시 불러오기','refresh')+icon('pin',X.pin?'고정 해제':'이 결과 고정','tack',{},X.pin?'chosen':'')+
  (!t?'':X.tool==='made'?textBtn('made-talk',q('#shell').classList.contains('is-alone')?'이어서 부탁하기':'대화 닫기','soft'):own?'':icon('thread','스레드 열기','ext',{id:t.id}))+(one?shut:''));
 const tab=X.tab,files=tab==='files',terminal=tab==='terminal';
 output.dataset.tab=tab;
 if(!files&&!terminal){
  let html='';
  if(!X.job)html=ids().some(t=>t.job)?empty('볼 결과를 골라 주세요','',textBtn('made','만든 것 보기'),'side'):empty('아직 결과가 없어요','','','side');
  else if(tab==='changes')html=showChanges();
  else if(X.panelBusy&&!job)html=loadable();
  else if(X.panelError&&!job)html=empty('결과를 불러오지 못했어요','',textBtn('reload-panel','다시 불러오기'));
  else html=set?pickedView(set):preview(job,jobFile());
  if(setHtml(output,html)){
   if(tab!=='changes')output.scrollTop=0;
   if(q('#report')){const report=q('#report'),v=report.textContent,r=job?.report;try{written(report,v,r)}catch{report.textContent=v}}
   if(q('[data-plain]'))readTextFile(X.job);
   loadPages();fitDevices()
  }
 }
 renderFooter();markHere()
}
/* 서버가 나눠 준 덩이가 있으면 그것으로 그린다. said 는 줄을 이은 글이라 표와 코드가 한 줄로 뭉개진다 */
function written(box,text,r){
 if(!asList(r?.said_blocks).length)return wordsInto(box,text);
 mediaLook();blocksInto(box,[...(r.head?[{t:'p',text:r.head}]:[]),...r.said_blocks])
}
function requestContext(info){
 if(!info?.path&&!info?.permission)return '';
 const loc=path=>`<p class="location" dir="auto">${esc(path)}</p>`;
 return `<section class="job-location">${info.path?'<h3>작업 원본</h3>'+loc(info.path):''}
  ${asList(info.refs).length?'<h3>참고 폴더</h3>'+asList(info.refs).map(loc).join(''):''}
  ${info.permission?'<h3>이번 요청 권한</h3>'+esc(modeName(info.permission)):''}</section>`
}
/* 작업 정보: 어디의 원본을 어떤 권한으로 고치는지만. 단계와 AI 는 대화의 과정에, 바뀐 파일은 변경 탭에 있다 */
const asksContext=j=>!!(j?.requestContext?.path||j?.requestContext?.permission);
const metadata=()=>requestContext(X.panel?.requestContext);
/* 고르는 중인 시안들. 대화의 고르기와 같은 것을 가리켜, 어느 쪽에서 골라도 함께 바뀐다 */
function pickSet(){
 if(X.tab!=='preview'||!X.job)return null;
 const x=turnCard.list().find(x=>x.id===(X.thread||X.beside||X.owner)&&(+x.card.job||x.job)===X.job),c=x&&turnCard.choices(x.card.ref);
 return c&&!turnCard.comparing(x.card)?{...c,ref:x.card.ref}:null
}
function pickedView(set){
 const p=set.acts[set.on].pic,name=esc(set.acts[set.on].label),src=esc(turnCard.safe(String(p.url)));
 return `<div class="devices"><div class="device-wrap"><div class="device">${p.kind==='page'||p.kind==='html'?`<iframe width="390" height="844" sandbox="allow-scripts" title="${name}" referrerpolicy="no-referrer" data-page="${src}"></iframe>`:`<img alt="${name}" src="${src}">`}</div></div></div>`
}
function whatShown(j,set){
 const s=asList(j?.shots)[X.shot],f=jobFile();
 if(set)return '시안';
 if(s?.after&&(X.compare||!f||X.shot>0))return X.compare&&s.before?'수정 전후':'수정 후';
 if(!j||!f)return ['running','planning','queued'].includes(j?.status)?'하는 중':'결과';
 return ['running','planning','queued'].includes(j.status)||X.thread&&item(X.thread)?.job!==j.id&&item(X.thread)?.phase==='run'?'지난 결과':'결과'
}
function renderFooter(){
 const f=jobFile(),shots=asList(X.panel?.shots),s=shots[X.shot];
 let footer='';
 if(X.tab==='preview'&&X.job){
  if(pickSet()||['html','image'].includes(f?.kind)||s?.after)footer=btn('device-size','화면 크기 바꾸기',viewports[X.device][2]+ic('chev'),'text')+'<span id="metrics"></span>';
  else footer=easy()?'':`<small>작업 #${X.job}</small>`;
  footer+='<span class="grow"></span>';
  if(markable())footer+=btn('locate','고칠 곳을 눌러 바로 부탁하기',plopMark.icon+'위치 표시','text mark-btn '+(X.locate?'chosen':''),{},'aria-pressed="'+!!X.locate+'"');
  if(s?.before&&s?.after)footer+=textBtn('compare','전후 비교',X.compare?'chosen':'');
  if(shots.length>1)footer+=textBtn('shot','화면 '+(X.shot+1)+' / '+shots.length);
  if(f)footer+=`<a class="icon" title="결과 파일 열기" target="_blank" rel="noopener noreferrer" href="${esc(jobURL())}">${ic('window')}</a>`;
  /* 간단히 보기에서 글 결과면 아래 줄에 남는 것이 없다 */
  if(!easy()||markable()||s?.after)footer+=icon('details','세부 내용','more',{job:X.job});else footer=''
 }else if(X.tab==='changes'){
  footer=changesFooter()
 }else if(X.tab==='files'){
  footer=`<span class="truncate">${esc(X.fileData?.path||X.folder||'프로젝트 폴더')}</span><span class="grow"></span>${X.fileData?.text!=null?textBtn('file-edit','편집'):''}${textBtn('browse','목록으로','',{path:X.folder||''})}`
 }else if(X.tab==='terminal')footer=`<span id="term-status">${X.termEnd||(X.term?'쉘':'작업 출력 · 읽기 전용')}</span><span class="grow"></span>${X.term?textBtn('term-stop','터미널 종료'):''}${textBtn('term-ports','포트')}${textBtn('term-new','새 터미널')}${X.shells?.length?icon('term-shells','터미널 종류 고르기','chev'):''}`;
 q('#inspect-footer').hidden=!footer;setHtml('#inspect-footer',footer);fitDevices()
}
function preview(j,f){
 const s=asList(j?.shots)[X.shot],src=esc(jobURL());
 const device=(inside,title='')=>`<div class="device-wrap">${title?'<b>'+esc(title)+'</b>':''}<div class="device">${inside}</div></div>`;
 const shot=(path,title)=>/^\/done\/\d+\/shot\/\d+[ab]\?v=\d+$/.test(path)?device(`<img alt="${title}" src="${esc(API+path)}">`,title):'';
 if(s?.after&&(X.compare||!f||X.shot>0))return `<div class="devices">${X.compare&&s.before?shot(s.before,'수정 전'):''}${shot(s.after,'수정 후')}</div>`;
 if(f?.kind==='html'||f?.kind==='image'){
  const media=f.kind==='html'?`<iframe width="390" height="844" sandbox="allow-scripts" title="${esc(f.name||'화면 미리보기')}" referrerpolicy="no-referrer" data-page="${src}"></iframe>`:`<img alt="${esc(f.name)}" src="${src}">`;
  return '<div class="devices">'+device(media)+'</div>'
 }
 if(f?.preview)return `<iframe class="pdf" sandbox="allow-scripts" title="${esc(f.name)}" referrerpolicy="no-referrer" data-page="${esc(API+f.preview.replace('preview=1','preview=html'))}"></iframe>`; // 한글 문서
 if(f?.kind==='pdf')return `<iframe class="pdf" title="PDF 문서" src="${src}"></iframe>`;
 if(f?.kind==='video'||f?.kind==='audio')return `<div class="media"><${f.kind} controls preload="metadata" src="${src}"></${f.kind}></div>`;
 if(f?.kind==='text')return `<article class="report"><div data-plain="${src}" class="plain-doc">${loadable()}</div></article>`;
 const r=j?.report,v=[r?.head,r?.said].filter(Boolean).join('\n\n')||lastWords(j?.result_text)||j?.summary||j?.error||j?.wait_why||'';
 const noText=['running','planning'].includes(j?.status)?loadable('결과 대기 중'):
  f?'':empty(({done:'완료',failed:'작업 중단',canceled:'취소됨',queued:'대기 중'})[j?.status]||'작업 기록','',textBtn('details','세부 내용','',{job:X.job}));
 return `<article class="report"><h2>${esc(j?.title||'작업 내용')}</h2>${v?`<div id="report">${esc(v)}</div>`:noText}${f?`<a href="${src}" download>${ic('doc')}${esc(f.name)} 내려받기</a>`:''}</article>`
}
/* 화면(HTML) 결과. 찍은 자리를 알려면 그 안에서 도는 조각(mark.js)이 있어야 해서 글로 받아 넣는다. 받지 못하면 주소로 연다 */
function loadPages(){
 for(const fr of qa('#output iframe[data-page]')){
  const src=fr.dataset.page;delete fr.dataset.page;
  fetch(src,{cache:'no-store'}).then(async r=>{if(!r.ok)throw 0;fr.srcdoc=plopMark.frame(await r.text(),r.headers.get('content-security-policy')||'')}).catch(()=>{fr.src=src})
 }
}
/* 미리보기에서 고칠 곳 찍기(mark.js). 그림과 화면은 단추를 누른 뒤에, 글은 끌어 고르기만 해도 된다 */
let marker=null,markJob='';
const shownHere=()=>{
 const im=q('#output .device img'),fr=q('#output .device iframe,#output iframe.html-frame,#output iframe.pdf[srcdoc]'),tx=q('#output .report,#output .vw-tb');
 return X.tab!=='preview'||!X.job||X.compare?null:im?.naturalWidth?{kind:'image',el:im}:fr?{kind:'page',el:fr}:tx?{kind:'text',el:tx}:null
};
const markable=()=>{if(pickSet())return false;const f=jobFile();return X.tab==='preview'&&!!X.job&&!X.compare&&!['pdf','video','audio'].includes(f?.kind)&&!!(f||X.panel?.report||X.panel?.result_text)};
function markHere(){
 const key=X.job+'|'+jobURL();
 if(marker&&markJob!==key){const same=markJob.split('|')[0]===String(X.job);if(same)marker.finish();else{marker.end();marker=null;X.locate=false}}
 markJob=key;
 if(!marker&&markable())marker=plopMark.on({host:q('#evidence'),read:shownHere,send:list=>sendMarks(X.job,list.map(m=>({...m,file:jobFile()?.name||''}))),scroll:by=>q('#output').scrollBy({top:by,behavior:'smooth'}),off:on=>{X.locate=!!on;renderFooter()}});
 if(marker){marker.arm(X.locate&&markable());marker.redraw()}
 const b=q('#inspect-footer [data-do=locate]');if(b){b.classList.toggle('chosen',!!X.locate);b.setAttribute('aria-pressed',String(!!X.locate))}
}
/* 찍은 것을 그 결과가 나온 스레드에 이어 보낸다. 작성칸에 적던 글은 그대로 둔다 */
async function sendMarks(job,marks){
 const t=ids().find(t=>+t.job===+job)||scopedJob();if(!t){message('있던 스레드에서 고칠 수 있어요');throw Error('thread')}
 if(X.thread!==t.id)visit(t.project,t.id);
 const key=currentKey(),text=plopMark.said(marks),takeBack=sayNow(draft(),key,text,{marks});
 try{const r=await post('/capture',{text,thread:t.id,marks,rid:rid()},60000);if(!Array.isArray(r?.parts)&&!r?.talk?.id&&r?.ok!==true)throw Error('receipt');received(key);refresh(true)}
 catch(e){takeBack();message(failure(e,'보내지 못했어요. 다시 눌러 주세요'));throw e}
}
plopMark.wide=(job,marks)=>X.on&&sendMarks(job,marks);
async function readTextFile(id){
 const el=q('[data-plain]'),sig=inspectorRequest?.signal;if(!el)return;
 try{const res=await fetch(el.dataset.plain,{cache:'no-store',signal:sig});
  if(!res.ok||Number(res.headers.get('content-length'))>2500000)throw Error();
  const text=await res.text();if(id!==X.job||!el.isConnected)return;
  const f=jobFile(),name=String(f?.name||''),ext=(/\.([a-z0-9]+)$/i.exec(name)?.[1]||'').toLowerCase();
  const ctype=(res.headers.get('content-type')||'').toLowerCase();
  const body=text.replace(/^\uFEFF/,'').slice(0,160000);
  if(ext==='html'||ext==='htm'||/^text\/html\b/.test(ctype)||/^\s*(?:<!doctype\s+html\b|<html[\s>])/i.test(body)){
   const fr=doc.createElement('iframe');
   fr.className='html-frame';fr.setAttribute('sandbox','allow-scripts');fr.setAttribute('referrerpolicy','no-referrer');
   fr.title=name||'HTML 미리보기';fr.srcdoc=plopMark.frame(body);
   const box=el.closest('.report')||el;box.replaceWith(fr);markHere();return
  }
  if((ext==='csv'||ext==='tsv')&&typeof csvRows==='function'&&typeof csvTable==='function'){
   const rows=csvRows(body,ext==='tsv'?'\t':',');
   if(rows.length&&rows[0].length>1){el.textContent='';el.className='vw-tb';el.appendChild(csvTable(rows));return}
  }
  if(ext==='json'){
   let out=body;try{out=JSON.stringify(JSON.parse(body),null,2)}catch{}
   const pre=doc.createElement('pre');pre.className='plain-pre';pre.textContent=out;el.replaceChildren(pre);return
  }
  if(ext==='txt'||ext==='log'){
   const pre=doc.createElement('pre');pre.className='plain-pre';pre.textContent=body;el.replaceChildren(pre);return
  }
  try{wordsInto(el,body)}catch{el.textContent=body}
 }catch{
  if(id!==X.job||!el.isConnected)return;
  if(inspectorRequest?.signal!==sig)return readTextFile(id);   // 새로 고치느라 끊겼는데 그릴 것이 그대로면 이 자리가 남는다
  el.textContent='파일을 불러오지 못했어요'
 }
}
function fitDevices(){
 if(!ui||!q('#output'))return;
 for(const wrap of qa('.device-wrap')){
  const el=q('.device',wrap),frame=q('iframe',el),[w,h]=viewports[X.device];
  const scale=Math.min((wrap.clientWidth-4)/w,(wrap.clientHeight-(q('b',wrap)?32:4))/h);
  if(scale<=0)continue;
  el.style.width=w*scale+'px';el.style.height=h*scale+'px';el.dataset.device=X.device;
  if(frame){if(+frame.width!==w)frame.width=w;if(+frame.height!==h)frame.height=h;frame.style.transform='scale('+scale+')'}
  if(q('#metrics'))q('#metrics').textContent=w+' × '+h+' · '+Math.round(scale*100)+'%'
 }
}
// Read only the matching file's hunks. Never put a neighbouring file under
// this path when git quotes a name or the server truncates a large patch.
const indexedPatches=new WeakMap();
function patchInfo(i){
 const missing={patch:'',key:'',cut:false},diff=X.patch;
 if(!diff?.files?.[i])return missing;
 if(!indexedPatches.has(diff)){
  const expected=new Map(),results=[];
  diff.files.forEach((f,n)=>{
   if(!expected.has(f.site))expected.set(f.site,new Map());
   expected.get(f.site).set(f.path,n)
  });
  for(const site of asList(diff.sites)){
   const paths=expected.get(site.name);
   if(!paths||!site.patch)continue;
   const parts=site.patch.split(/(?=^diff --git )/m),last=parts.at(-1);   // 너무 길어 잘린 글은 끝의 파일만 모자란다
   for(const part of parts){
    if(!part.startsWith('diff --git '))continue;
    const [first,...header]=part.split('\n',10),names=[];
    for(const line of header){
     if(line.startsWith('@@'))break;
     if(line.startsWith('+++ b/'))names.unshift(line.slice(6).replace(/\t$/,''));
     if(line.startsWith('--- a/'))names.push(line.slice(6).replace(/\t$/,''))
    }
    const sep=first.indexOf(' b/');
    if(sep>=0)names.push(first.slice(sep+3));
    const path=names.find(p=>paths.has(p));if(!path)continue;
    const key=JSON.stringify([X.job,site.name,path,site.range]);
    results[paths.get(path)]={patch:part,key,cut:!!site.cut&&part===last}
   }
   if(site.cut)for(const n of paths.values())results[n]||={patch:'',key:'',cut:true}
  }
  indexedPatches.set(diff,results)
 }
 return indexedPatches.get(diff)[i]||missing
}
const reviews=new Map();
function isChecked(i){const p=patchInfo(i);return !!p.patch&&!p.cut&&reviews.get(p.key)===p.patch}
function toggleCheck(i){
 const v=patchInfo(i);
 if(!v.patch||v.cut)return;
 if(isChecked(i))reviews.delete(v.key);else reviews.set(v.key,v.patch);
 if(reviews.size>120)reviews.delete(reviews.keys().next().value);
 redrawChanges()
}
let browseSeq=0;
function fileQuery(path){return '?'+new URLSearchParams({where:outputPlace(),path:path||''})}
async function browse(path='',file=false,line=0){
 const seq=++browseSeq,where=outputPlace(),alive=()=>seq===browseSeq&&where===outputPlace()&&X.tab==='files';
 if(!where){setHtml('#output',empty('프로젝트나 스레드를 골라 주세요'));return}
 X.fileData=null;setHtml('#output',loadable());
 try{
  const v=await jget((file?'/files/read':'/files')+fileQuery(path));
  if(!alive())return;
  X.folder=file?path.split('/').slice(0,-1).join('/'):path;
  const parent=path.split('/').slice(0,-1).join('/');
  const header=`<div class="file-bar">${path?icon('browse','상위 폴더','back',{path:parent}):ic('deskFolder')}<b class="truncate">${esc(path||'프로젝트 폴더')}</b>${icon('file-search','파일 내용 검색','search')}</div>`;
  if(!file){
   setHtml('#output',header+asList(v.items).map(row=>{
    const rel=[path,row.name].filter(Boolean).join('/');
    return btn(row.dir?'browse':'read-file',row.name,ic(row.dir?'deskFolder':'doc')+`<span class="truncate">${esc(row.name)}</span>
     <small>${row.locked?'보호됨':row.dir?ic('fwd'):fileSize(row.size)}</small>`,'file',{path:rel},row.locked?'disabled':'')
   }).join('')+(v.more?`<small>외 ${Number(v.more)}개</small>`:'')+(v.items?.length?'':empty('빈 폴더')))
  }else{
   X.fileData=v;
   const code=typeof v.text==='string'?`<div class="source">${v.text.split('\n').slice(0,5000).map((s,i)=>`<button class="code-line ${line===i+1?'chosen':''}" data-do="file-line" data-n="${i+1}" title="${i+1}행 수정 요청"><span>${i+1}</span><code>${esc(s)}</code></button>`).join('')}</div>`:
    empty('글로 볼 수 없는 파일이에요',fileSize(v.size),textBtn('add-path','대화에 경로 넣기','',{path}));
   setHtml('#output',header+code);if(line)q('.source .chosen')?.scrollIntoView({block:'center'})
  }
  if(!line)q('#output').scrollTop=0;renderFooter()
 }catch{if(alive())setHtml('#output',empty('파일을 열지 못했어요','위치와 권한을 봐 주세요',textBtn('browse','처음으로','',{path:''})))}
}
function fileSize(size){return size==null?'':size<1024?size+' B':size<1048576?(size/1024).toFixed(1)+' KB':(size/1048576).toFixed(1)+' MB'}
