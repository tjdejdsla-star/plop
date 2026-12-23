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
const jobFile=()=>X.panel?.file||asList(D.done).find(r=>+r.id===X.job)?.file;
const jobURL=()=>API+'/jobs/'+X.job+'/file';
function chooseJob(id,force=false,owner=0,load=true){
 if(!force&&X.job===+id)return;
 cancelTerm();inspectorRequest?.abort();X.job=+id||0;X.owner=+owner||0;X.panel=X.patch=null;X.file='';X.fileData=null;X.folder='';
 X.locate=false;X.compare=false;X.term=null;X.terms=null;X.shot=0;
 if(!load||!seesPanel())return;
 loadPanel()
}
async function loadPanel(quiet=false){
 const seq=++X.panelSeq,id=X.job;
 inspectorRequest?.abort();inspectorRequest=new AbortController();const sig=inspectorRequest.signal;
 const ready=()=>seq===X.panelSeq&&!sig.aborted&&X.on;
 if(!quiet){X.panelBusy=!!id;X.panelError=X.diffError=false;renderInspector()}
 if(X.tab==='files'&&!quiet)browse(X.folder||'');
 if(X.tab==='terminal'&&!quiet)loadTerms();
 if(!id)return;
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
 X.tab=tab;write('inspector',tab);X.subtle=false;X.inspect=true;
 write('inspect',true);layout();
 if(force)loadPanel();else renderInspector()
}
function look(d){
 const t=item(d.id),job=Number(d.job)||t?.job;
 if(!job){if(t)visit(t.project,t.id);else message('아직 결과가 없어요');return}
 if(!inWork()&&t){visit(t.project,t.id)}
 X.pin=false;chooseJob(job,false,t?.id,false);showPanel('preview',!X.panel||+X.panel?.id!==job);
 renderConversation()
}
function renderInspector(){
 if(!ui||!seesPanel())return;
 const n=asList(X.patch?.files).length,job=X.panel,t=scopedJob(),bar=q('#inspect-bar'),output=q('#output');
 const label=t?.title||job?.title||(X.job?'작업 #'+X.job:currentTitle()),where=jobFile()?.name||'';
 const tabs=inspectorItems.filter(([k])=>!easy()||k==='preview'),one=tabs.length<2;q('#shell').classList.toggle('one-tab',one);
 const shut=X.tool==='made'?'':icon('inspector','검토 창 닫기','x');
 setHtml('#inspect-tabs',one?'':tabs.map(([k,l])=>btn('inspect-tab',l,l+(k==='changes'&&n?' <small>'+n+'</small>':''),'tab '+(X.tab===k?'chosen':''),{tab:k},'aria-pressed="'+(X.tab===k)+'"')).join('')+
  '<span class="grow"></span>'+icon('meta','작업 정보','info',{},X.meta?'chosen':'')+shut);
 /* 이름은 왼쪽 목록과 대화에 이미 있다. 다른 결과를 보고 있을 때만 이름을 적는다 */
 const own=X.tool==='made'||t&&t.id===X.thread&&X.job===t.job,name=own?where||'결과':label;
 setHtml(bar,btn('pick-job','검토할 결과 선택',(own?'':agent(t?.engine||job?.engine,true))+`<span class="truncate">${esc(name)}</span>${ic('chev')}`,'select')+
  '<div class="grow"></div>'+(own?'':`<span class="truncate muted">${esc(where)}</span>`)+
  icon('reload-panel','다시 불러오기','refresh')+icon('pin',X.pin?'고정 해제':'이 결과 고정','tack',{},X.pin?'chosen':'')+
  (!t?'':X.tool==='made'?textBtn('made-talk',q('#shell').classList.contains('is-alone')?'이어서 부탁하기':'대화 닫기','soft'):icon('thread','스레드 열기','ext',{id:t.id}))+(one?shut:''));
 const tab=X.tab,files=tab==='files',terminal=tab==='terminal';
 output.dataset.tab=tab;
 if(!files&&!terminal){
  let html='';
  if(!X.job)html=ids().some(t=>t.job)?empty('볼 결과를 골라 주세요','',textBtn('made','만든 것 보기'),'side'):empty('아직 결과가 없어요','일을 맡기면 결과를 여기서 바로 볼 수 있어요.','','side');
  else if(tab==='changes')html=showChanges();
  else if(X.panelBusy&&!job)html=loadable();
  else if(X.panelError&&!job)html=empty('결과를 불러오지 못했어요','',textBtn('reload-panel','다시 불러오기'));
  else html=preview(job,jobFile());
  if(setHtml(output,html)){
   output.scrollTop=0;
   if(q('#report')){const report=q('#report'),v=report.textContent;try{mdInto(report,v)}catch{report.textContent=v}}
   if(q('[data-plain]'))readTextFile(X.job);
   fitDevices()
  }
 }
 const showMeta=tab==='preview';
 q('#meta').hidden=!showMeta;
 if(showMeta)setHtml('#meta',metadata());
 renderFooter()
}
function requestContext(info){
 if(!info?.path&&!info?.permission)return '';
 const loc=path=>`<p class="location" dir="auto">${esc(path)}</p>`;
 return `<section class="job-location">${info.path?'<h3>작업 원본</h3>'+loc(info.path):''}
  ${asList(info.refs).length?'<h3>참고 폴더</h3>'+asList(info.refs).map(loc).join(''):''}
  ${info.permission?'<h3>이번 요청 권한</h3>'+esc(modeName(info.permission)):''}</section>`
}
function metadata(){
 const j=X.panel,files=asList(X.patch?.files),steps=asList(j?.plan?.steps||j?.plan),runs=asList(j?.runs);
 let html='';
 if(files.length)html=`<section><h3>변경 파일 <small>${files.length}</small>${icon('meta','세부 정보 닫기','x')}</h3>${fileChanges(files,true)}</section>`;
 if(steps.length)html+=`<section><h3>작업 단계</h3>${steps.map(s=>`<div class="stage">${['done','ok','d'].includes(s.s||s.status)?ic('check'):mark(s.status||s.s)}<span>${esc(s.t||s.title||s.text||'')}</span></div>`).join('')}</section>`;
 const agents=[...new Set(runs.map(r=>r.engine).filter(Boolean))];
 if(agents.length)html+=`<section><h3>에이전트</h3>${agents.map(a=>{
  const r=runs.filter(r=>r.engine===a).at(-1);
  return `<div class="stage">${agent(a)}<span class="grow"></span>${!r.finished?mark('run'):r.ok?'완료':'확인 필요'}</div>`
 }).join('')}</section>`;
 html+=requestContext(j?.requestContext);
 const home=scopedJob()?.project,rel=home?group(home).filter(t=>t.job&&t.job!==X.job):[];
 if(rel.length)html+=`<section><h3>같은 프로젝트의 스레드</h3>${rel.slice(0,6).map(t=>btn('look',t.title,agent(t.engine,true)+`<span class="truncate">${displayName(t)}</span>${mark(t.phase)}`,'related',{id:t.id})).join('')}</section>`;
 return html||`<section><h3>작업 정보</h3><p>${esc(j?.title||'작업 선택')}</p>${X.job?textBtn('details','자세히 보기','',{job:X.job}):''}</section>`
}
function renderFooter(){
 const f=jobFile(),shots=asList(X.panel?.shots),s=shots[X.shot];
 let footer='';
 if(X.tab==='preview'&&X.job){
  if(['html','image'].includes(f?.kind)||s?.after)footer=btn('device-size','화면 크기 바꾸기',viewports[X.device][2]+ic('chev'),'text')+'<span id="metrics"></span>';
  else footer=easy()?'':`<small>작업 #${X.job}</small>`;
  footer+='<span class="grow"></span>'+stepButtons();
  if(f&&['image','html'].includes(f.kind))footer+=btn('locate','미리보기에서 위치 표시',ic('locate')+'위치 표시','text '+(X.locate?'chosen':''));
  if(s?.before&&s?.after)footer+=textBtn('compare','전후 비교',X.compare?'chosen':'');
  if(shots.length>1)footer+=textBtn('shot','화면 '+(X.shot+1)+' / '+shots.length);
  if(f)footer+=`<a class="icon" title="결과 파일 열기" target="_blank" rel="noopener noreferrer" href="${esc(jobURL())}">${ic('window')}</a>`;
  /* 간단히 보기에서 글 결과면 아래 줄에 남는 것이 없다 */
  if(!easy()||f&&['image','html'].includes(f.kind)||s?.after)footer+=icon('details','세부 내용','more',{job:X.job});else if(!serverSteps().length)footer=''
 }else if(X.tab==='changes'){
  const files=asList(X.patch?.files);
  footer=`<span>${files.length?'확인한 파일 '+files.filter((f,i)=>isChecked(i)).length+' / '+files.length:''}</span><div class="grow"></div>${stepButtons()}${files.length?textBtn('next-change','다음 파일'):''}`
 }else if(X.tab==='files'){
  footer=`<span class="truncate">${esc(X.fileData?.path||X.folder||'프로젝트 폴더')}</span><span class="grow"></span>${X.fileData?.text!=null?textBtn('file-edit','편집'):''}${textBtn('browse','목록으로','',{path:X.folder||''})}`
 }else if(X.tab==='terminal')footer=`<span id="term-status">${X.term?'쉘':'작업 출력 · 읽기 전용'}</span><span class="grow"></span>${X.term?textBtn('term-stop','터미널 종료'):''}${textBtn('term-new','새 터미널')}`;
 q('#inspect-footer').hidden=!footer;setHtml('#inspect-footer',footer);fitDevices()
}
function preview(j,f){
 const s=asList(j?.shots)[X.shot],src=esc(jobURL());
 const device=(inside,title='')=>`<div class="device-wrap">${title?'<b>'+esc(title)+'</b>':''}<div class="device">${inside}<button hidden class="locator" data-do="point" aria-label="메모를 붙일 위치 클릭"></button></div></div>`;
 const shot=(path,title)=>/^\/done\/\d+\/shot\/\d+[ab]\?v=\d+$/.test(path)?device(`<img alt="${title}" src="${esc(API+path)}">`,title):'';
 if(s?.after&&(X.compare||!f||X.shot>0))return `<div class="devices">${X.compare&&s.before?shot(s.before,'수정 전'):''}${shot(s.after,'수정 후')}</div>`;
 if(f?.kind==='html'||f?.kind==='image'){
  const media=f.kind==='html'?`<iframe width="390" height="844" sandbox="allow-scripts" title="${esc(f.name||'화면 미리보기')}" referrerpolicy="no-referrer" src="${src}"></iframe>`:`<img alt="${esc(f.name)}" src="${src}">`;
  return '<div class="devices">'+device(media)+'</div>'
 }
 if(f?.kind==='pdf')return `<iframe class="pdf" title="PDF 문서" src="${src}"></iframe>`;
 if(f?.kind==='video'||f?.kind==='audio')return `<div class="media"><${f.kind} controls preload="metadata" src="${src}"></${f.kind}></div>`;
 if(f?.kind==='text')return `<article class="report"><div data-plain="${X.job}" class="plain-doc">${loadable()}</div></article>`;
 const v=j?.result_text||j?.summary||j?.error||j?.wait_why||'';
 const noText=['running','planning'].includes(j?.status)?loadable('결과 대기 중'):
  f?'':empty(({done:'완료',failed:'작업 중단',canceled:'취소됨',queued:'대기 중'})[j?.status]||'작업 기록','',textBtn('details','세부 내용','',{job:X.job}));
 return `<article class="report"><h2>${esc(j?.title||'작업 내용')}</h2>${v?`<div id="report">${esc(v)}</div>`:noText}${f?`<a href="${src}" download>${ic('doc')}${esc(f.name)} 내려받기</a>`:''}</article>`
}
async function readTextFile(id){
 const el=q('[data-plain]'),sig=inspectorRequest?.signal;if(!el)return;
 try{const res=await fetch(jobURL(),{cache:'no-store',signal:sig});
  if(!res.ok||Number(res.headers.get('content-length'))>2500000)throw Error();
  const text=await res.text();if(id!==X.job||!el.isConnected)return;
  const f=jobFile(),name=String(f?.name||''),ext=(/\.([a-z0-9]+)$/i.exec(name)?.[1]||'').toLowerCase();
  const ctype=(res.headers.get('content-type')||'').toLowerCase();
  const body=text.replace(/^\uFEFF/,'').slice(0,160000);
  if(ext==='html'||ext==='htm'||/^text\/html\b/.test(ctype)||/^\s*(?:<!doctype\s+html\b|<html[\s>])/i.test(body)){
   const fr=doc.createElement('iframe');
   fr.className='html-frame';fr.setAttribute('sandbox','allow-scripts');fr.setAttribute('referrerpolicy','no-referrer');
   fr.title=name||'HTML 미리보기';fr.srcdoc=body;
   const box=el.closest('.report')||el;box.replaceWith(fr);return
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
  try{mdInto(el,body)}catch{el.textContent=body}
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
  q('.locator',el).hidden=!X.locate;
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
   for(const part of site.patch.split(/(?=^diff --git )/m)){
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
    results[paths.get(path)]={patch:part,key,cut:!!site.cut}
   }
  }
  indexedPatches.set(diff,results)
 }
 return indexedPatches.get(diff)[i]||missing
}
const reviews=new Map();
function isChecked(i){const p=patchInfo(i);return !!p.patch&&!p.cut&&reviews.get(p.key)===p.patch}
function fileChanges(files,mini=false){
 return files.map((f,i)=>btn('change',f.path,`${ic(isChecked(i)?'checked':'doc')}<span class="truncate">${esc(mini?f.path.split('/').pop():f.path)}</span>
  <small>+${+f.add||0}　−${+f.del||0}</small>`,'change '+(!mini&&X.file===String(i)?'chosen':''),{i,focus:'change'+i})).join('')
}
function showChanges(){
 if(!X.job)return empty('고른 일이 없어요');
 if(X.diffError)return empty('바뀐 것을 불러오지 못했어요','',textBtn('reload-panel','다시 불러오기'));
 if(!X.patch)return loadable();
 const files=asList(X.patch.files);
 if(!files.length)return empty('바뀐 파일이 없어요','',textBtn('inspect-tab','파일 보기','',{tab:'files'}),'doc');
 if(!files[X.file])X.file='0';
 const i=+X.file,f=files[i],{patch,cut}=patchInfo(i);
 let before=0,after=0;
 const diff=patch.split('\n').map((l,n)=>{
  const head=/^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(l);
  if(head){before=+head[1];after=+head[2];return `<div class="hunk">${esc(l)}</div>`}
  if(!(before||after)||l.charAt(0)==='\\'||!l)return '';
  const add=l.startsWith('+'),del=l.startsWith('-');
  const a=add?'':before++,b=del?'':after++;
  return `<button class="code-line ${add?'add':del?'remove':''}" data-do="line" data-i="${n}" data-n="${b||a}" data-old="${+del}" title="이 줄에 수정 요청"><span>${a}</span><span>${b}</span><code>${esc(l)}</code></button>`
 }).join('');
 const alt=f.kind==='image'?`<div class="compare-images">${['before','after'].map(side=>`<img alt="${side==='before'?'수정 전':'수정 후'}" src="${esc(API+'/jobs/'+X.job+'/diff/img?'+new URLSearchParams({path:f.path,side}))}">`).join('')}</div>`:'';
 return `<div class="diff-header">${fileChanges(files)}</div>
 <div class="diff-label"><b class="truncate">${esc(f.path)}</b>
 ${patch&&!cut?btn('checked',isChecked(i)?'확인 취소':'파일 확인',ic(isChecked(i)?'checked':'check')+(isChecked(i)?'확인함':'파일 확인'),'text '+(isChecked(i)?'chosen':''),{i}):''}
 ${icon('file-note','파일에 수정 요청','pencil',{i})}</div>
 ${cut?'<p class="error">큰 파일 · 일부만 표시</p>':''}
 ${alt|| (diff?`<div class="diff">${diff}</div>`:empty('줄마다 견줄 것이 없어요',f.say||''))}`
}
function toggleCheck(i){
 const v=patchInfo(i);
 if(!v.patch||v.cut)return;
 if(isChecked(i))reviews.delete(v.key);else reviews.set(v.key,v.patch);
 if(reviews.size>120)reviews.delete(reviews.keys().next().value);
 const y=q('#output').scrollTop,x=q('.diff')?.scrollLeft||0;
 renderInspector();q('#output').scrollTop=y;if(q('.diff'))q('.diff').scrollLeft=x
}
function quoteChange(d){
 const file=X.patch?.files?.[+X.file];if(!file)return;
 const line=d.n?patchInfo(+X.file).patch.split('\n')[+d.i]:'';
 const address=file.path+(d.n?' · '+(d.old==='1'?'수정 전 ':'')+d.n+'행':'');
 insertFeedback('작업 #'+X.job+' · '+address+(line?'\n> '+line.slice(1,240).trim():'')+'\n')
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
let termSeq=0,termTimeout;
function cancelTerm(){termSeq++;clearTimeout(termTimeout);terminalRequest?.abort()}
async function loadTerms(){
 cancelTerm();const seq=termSeq,where=outputPlace();
 const terms=await jget('/term').catch(()=>null);
 if(seq!==termSeq||X.tab!=='terminal')return;
 X.terms=asList(terms?.terms).filter(t=>t.where===where);
 if(X.term&&!X.terms.some(t=>t.id===X.term))X.term=null;
 const current=X.terms.find(t=>t.id===X.term);
 const tabs=`<div class="term-tabs">${X.job?textBtn('term-select','작업 출력',X.term?'':'chosen'):''}${X.terms.map(t=>textBtn('term-select',t.title||'쉘',t.id===X.term?'chosen':'',{tid:t.id})).join('')}</div>`;
 setHtml('#output',tabs+`<div class="terminal"><pre tabindex="0" aria-label="터미널 출력"></pre>
  ${current?.alive?`<form id="run"><input id="command" autocapitalize="off" autocomplete="off" spellcheck="false" aria-label="터미널 명령" placeholder="명령 입력">${icon('term-interrupt','실행 중단','stop')}${icon('term-write','입력 보내기','up')}</form>`:''}</div>`);
 renderFooter();
 const log=q('.terminal pre'),sinceStart=0;log.textContent='';
 if(!current&&!X.job){log.textContent=tl('열린 터미널이 없어요');return}
 const route=current?'/term/'+encodeURIComponent(current.id):'/term/job/'+X.job;
 let since=sinceStart;
 terminalRequest=new AbortController();
 async function poll(){
  try{
   const r=await jget(route+'?since='+since+'&wait='+(since?10:0),terminalRequest.signal);
   if(seq!==termSeq||X.tab!=='terminal')return;
   const bottom=log.scrollHeight-log.clientHeight-log.scrollTop<26;
   const data=String(r.data||'').replace(/\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07]*\x07)/g,'').replace(/\r(?!\n)/g,'\n');
   if(data)log.textContent=(log.textContent+data).slice(-220000);
   since=r.next||0;if(bottom)log.scrollTop=log.scrollHeight;
   if(r.alive)termTimeout=setTimeout(poll,650);
   else{
    if(!log.textContent)log.textContent=tl('나온 글이 없어요');
    if(q('#command'))q('#command').disabled=true;
    if(q('#term-status'))q('#term-status').textContent='종료됨'+(r.exit!=null?' · '+r.exit:'')
   }
  }catch{if(seq===termSeq)log.textContent+='\n'+tl('나온 글을 받지 못했어요')}
 }
 poll()
}
async function terminalWrite(data){
 const id=X.term,el=q('#command');
 if(!id||!el||el.disabled)return;
 try{await post('/term/'+encodeURIComponent(id)+'/input',{data:data??el.value+'\r'});if(data==null&&el.isConnected)el.value=''}
 catch(e){message(failure(e,'보냈는지 확인하지 못했어요. 다시 눌러 주세요'))}
}
