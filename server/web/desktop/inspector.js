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
// 글의 들여쓰기와 코드의 기호는 그대로 두고, 드래그해서 가리킬 수 있게 한다.
const literalFile=name=>/\.(?:txt|log|py|js|ts|css|sh|ps1|bat|sql|yml|yaml|toml|xml)$/i.test(name||'');
const jobFile=()=>X.panel?.file||(X.panel?.status==='done'?null:asList(D.done).find(r=>+r.id===X.job)?.file);   // 끝난 작업에 파일이 없다면 그새 지운 것이다
/* 이어 시키면 같은 일이 같은 이름의 파일을 고친다. 마지막으로 손댄 때와 다시 불러오기를 누른 때를 붙여야 글도 그림도 새 것을 읽는다. 보고를 다듬는 일(gate)은 파일을 건드리지 않는다 */
const jobVersion=()=>Math.max(0,...asList(X.panel?.runs).filter(r=>r.kind!=='gate').map(r=>+r.finished||0))+(X.asked?'-'+X.asked:'');
const jobURL=()=>API+'/jobs/'+X.job+'/file?v='+jobVersion();
const outputURL=f=>{
 const base=f?.url||'/jobs/'+X.job+'/file';
 return API+base+(base.includes('?')?'&':'?')+'v='+jobVersion()
};
/* 한 작업이 만든 여러 결과물(시안·보여 줄 것·대표 파일·고친 화면)을 중복 없이 모아 검토 창에서 하나씩 넘겨 본다 */
function jobOutputs(j=X.panel){
 if(!X.job)return [];
 const out=[],seen=new Set(),mainUrl='/jobs/'+X.job+'/file',f=jobFile();
 const record=j?.drafts||(j?.status==='done'?null:asList(D.done).find(r=>+r.id===X.job)?.drafts);
 const drafts=asList(record?.all_items||record?.items);
 for(const it of drafts){
  if(!it?.file?.url||seen.has(it.file.url))continue;
  seen.add(it.file.url);
  out.push({kind:it.file.kind||'html',url:it.file.url,rawUrl:it.file.url,name:it.file.name||it.name||'',label:(it.group?it.group+' · ':'')+(it.name||resultCard.called(it.file.name||'')||'시안'),sub:it.desc||'',preview:it.file.preview||'',draft:true})
 }
 for(const m of asList(j?.show)){
  if(!m?.url||m.kind==='pair'||seen.has(m.url))continue;
  if(drafts.length&&record.main_is_draft===true&&m.url===mainUrl)continue;
  const raw=m.kind==='doc'&&f?.kind==='text'&&m.url==='/done/'+X.job+'/doc'&&literalFile(f.name);
  const kind=raw?'text':m.kind==='page'?'html':m.kind;
  seen.add(m.url);
  const rawName=m.name||((m.main||[mainUrl,'/done/'+X.job+'/doc'].includes(m.url))&&f?.name)||m.caption||m.title||'';
  const label=m.caption||m.title||(rawName?resultCard.called(rawName).replace(/\.\w+$/,''):'')||(KINDS[kind]||'결과물');
  const url=raw?mainUrl:m.kind==='doc'?m.url+(m.url.includes('?')?'&':'?')+'html=1':m.url;
  out.push({kind,url,rawUrl:m.url,name:rawName||label,label,sub:m.name&&m.caption&&m.name!==m.caption?resultCard.called(m.name):'',preview:m.preview||''})
 }
 if(f&&!record?.main_is_draft){
  const url=f.url||mainUrl,shows=asList(j?.show);
  // 대표 파일과 같은 실물인지는 본체가 경로를 확인해 표시한다. 이름과 종류는 겹칠 수 있다.
  const dup=out.some(o=>o.rawUrl===url||o.url===url)||
   shows.some(m=>m?.main&&seen.has(m.url))||
   (url===mainUrl&&f.kind==='text'&&seen.has('/done/'+X.job+'/doc'));
  if(!dup){
   const main={kind:f.kind,url,rawUrl:url,name:f.name||'',label:f.name?resultCard.called(f.name).replace(/\.\w+$/,''):'결과',sub:'',preview:f.preview||''};
   if(drafts.length)out.push(main);else out.unshift(main)
  }
 }
 asList(j?.shots).forEach((s,i)=>{if(s?.after)out.push({kind:'shot',before:s.before,after:s.after,label:s.name||'화면 '+(i+1)})});
 if(drafts.length&&(j?.report?.said||asList(j?.report?.said_blocks).length))out.push({kind:'notes',label:'작업 설명'});
 // 저장할 파일 이름은 유지하고 메뉴에서만 동명 항목을 구분한다.
 const labels=new Map();
 for(const o of out){
  if(!labels.has(o.label))labels.set(o.label,[]);
  labels.get(o.label).push(o)
 }
 for(const rows of labels.values())if(rows.length>1)rows.forEach((o,i)=>{o.label+=' ('+(i+1)+')'});
 return out
}
const KINDS={html:'화면',doc:'글',image:'그림',pdf:'PDF',audio:'소리',video:'영상',text:'글'};
const FILES=[[/^hwpx?$/,'한글 문서'],[/^docx?$/,'워드 문서'],[/^(xlsx?|numbers)$/,'엑셀 표'],[/^(csv|tsv)$/,'CSV 표'],[/^(pptx?|key)$/,'발표 자료'],[/^(zip|7z|tar|gz)$/,'압축 파일']];
/* 무슨 파일인지 사람이 쓰는 말로. 고친 화면은 전과 후 가운데 무엇을 보는지가 먼저다 */
function kindName(f){
 if(f.kind==='shot')return X.compare&&f.before?'수정 전후':'수정 후';
 if(f.draft)return '시안';
 const ext=(/\.([a-z0-9]+)$/i.exec(f.name||'')?.[1]||'').toLowerCase();
 return FILES.find(([re])=>re.test(ext))?.[1]||KINDS[f.kind]||(f.kind==='notes'?'':'파일')
}
const canShow=f=>!!f&&(f.kind in KINDS||f.kind==='shot'||!!f.preview);
/* 결과 글이 바로 옆 대화에 있다. 여기서 되풀이하면 미리보기가 아니라 요약으로 읽힌다 */
const saidBeside=()=>!!X.thread&&scopedJob()?.id===X.thread&&!q('#shell').classList.contains('is-alone');
function activeOutput(j=X.panel){
 const list=jobOutputs(j);if(!list.length)return null;
 const index=X.output>=0&&X.output<list.length?X.output:0;
 return {item:list[index],index,list}
}
function indexOfOutput(url){
 const list=jobOutputs(),same=list.findIndex(o=>o.rawUrl===url||o.url===url);
 if(same>=0)return same;
 // 같은 대표 문서를 원본 이름 또는 읽기용 주소로 받을 수 있다. 이름으로는 짝짓지 않는다.
 if(url===`/jobs/${X.job}/file`){
  const main=asList(X.panel?.show).find(m=>m.main)?.url;
  return list.findIndex(o=>o.rawUrl&&[main,`/done/${X.job}/doc`].includes(o.rawUrl));
 }
 return -1
}
function takeFile(){
 const url=X.openFileURL;
 if(!url||!X.panel)return;
 X.openFileURL=null;
 const index=indexOfOutput(url);
 if(index>=0){X.output=index;X.compare=false;X.words=false}
}
function chooseOutput(i){X.openFileURL=null;X.words=i<0;X.output=Math.max(0,i);X.compare=false;dismiss();renderInspector()}
function chooseJob(id,force=false,owner=0,load=true){
 if(!force&&X.job===+id)return;
 cancelTerm();inspectorRequest?.abort();X.openFileURL=null;X.job=+id||0;X.owner=+owner||0;X.panel=X.patch=null;X.file='';X.fileData=null;X.folder='';
 X.locate=false;X.compare=false;X.term=null;X.terms=null;X.output=0;X.words=false;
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
  if(ready()){X.panel=data.job;takeFile();X.owner=data.job.thread||X.owner;X.panelBusy=X.panelError=false;renderInspector()}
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
 X.pin=false;chooseJob(job,false,t?.id,false);
 X.openFileURL=d.url||null;takeFile();showPanel('preview',!X.panel||+X.panel?.id!==job);
 renderConversation()
}
function renderInspector(){
 if(!ui||!seesPanel())return;
 if(guiding()){renderBeside();return}
 q('#inspect').classList.remove('guiding');
 const n=asList(X.patch?.files).length,job=X.panel,t=scopedJob(),bar=q('#inspect-bar'),output=q('#output');
 const out=activeOutput(job),f=out?.item||jobFile();
 const label=t?.title||job?.title||(X.job?'작업 #'+X.job:currentTitle()),where=f?.name||'';
 const tabs=inspectorItems.filter(([k])=>!easy()||k==='preview'),one=tabs.length<2;q('#shell').classList.toggle('one-tab',one);
 const {back,shut}=paneKeys(),top=renderNow();
 setHtml('#inspect-tabs',one?'':(back+tabs.map(([k,l])=>btn('inspect-tab',l,l+(k==='changes'&&n?' <small>'+n+'</small>':''),'tab '+(X.tab===k?'chosen':''),{tab:k},'aria-pressed="'+(X.tab===k)+'"')).join('')+
  '<span class="grow"></span>'+(asksContext(job)?icon('meta','작업 정보','info'):'')+shut));
 /* 지금 보이는 것의 이름을 앞에, 무슨 파일인지를 뒤에 적는다. 어느 일의 것인지는 윗단(renderNow)에 있다 */
 const own=X.tool==='made'||!t||t.id===(X.thread||X.beside),set=pickSet(),many=!set&&out&&out.list.length>1;
 const name=out?out.item.label:where?resultCard.called(where).replace(/\.\w+$/,''):'',what=out?kindName(out.item):'',head=stateWord(job,!!f),bare=!name&&!X.words;
 const turn=(by,word,pic)=>icon('select-output',word,pic,{i:out.index+by,focus:'turn'+by},'',out.list[out.index+by]?'':'disabled');
 setHtml(bar,(one&&!top?back:'')+(set?'<span class="what tag">시안</span>'+set.acts.map((a,i)=>btn('pick-shown',`시안 ${i+1} · ${a.label}`,String(i+1),'nth '+(i===set.on?'chosen':''),{i},`aria-pressed="${i===set.on}"`)).join('')+`<span class="named truncate">${esc(set.acts[set.on].label)}</span>`:
  (bare?'':`<span class="what tag">${head}</span>`)+btn('pick-job','볼 것 고르기',(bare?head:`<span class="truncate">${esc(name||'작업 설명')}</span>`)+(what?`<span class="what">${what}</span>`:'')+ic('chev'),'select'))+
  '<div class="grow"></div>'+(many?`<span class="turns">${turn(-1,'이전 결과물','back')}<span>${out.index+1} / ${out.list.length}</span>${turn(1,'다음 결과물','fwd')}</span>`:'')+(own||top?'':`<span class="truncate muted">${esc(label)}</span>`)+
  icon('reload-panel','다시 불러오기','refresh')+icon('pin',X.pin?'고정 해제':'이 결과 고정','tack',{},X.pin?'chosen':'')+
  (!t?'':X.tool==='made'?textBtn('made-talk',q('#shell').classList.contains('is-alone')?'이어서 부탁하기':'대화 닫기','soft'):own?'':icon('thread','스레드 열기','ext',{id:t.id}))+(one&&!top?shut:''));
 const tab=X.tab,files=tab==='files',terminal=tab==='terminal';
 output.dataset.tab=tab;
 if(!files&&!terminal){
  let html='';
  if(!X.job)html=ids().some(t=>t.job)?empty('볼 결과를 골라 주세요','',textBtn('made','만든 것 보기'),'side'):empty('아직 결과가 없어요','','','side');
  else if(tab==='changes')html=showChanges();
  else if(X.panelBusy&&!job)html=loadable();
  else if(X.panelError&&!job)html=empty('결과를 불러오지 못했어요','',textBtn('reload-panel','다시 불러오기'));
  else html=set?pickedView(set):preview(job,f);
  if(setHtml(output,html)){
   if(tab!=='changes')output.scrollTop=0;
   if(q('#report')){const report=q('#report'),v=report.textContent,r=job?.report;try{written(report,v,r)}catch{report.textContent=v}}
   if(q('[data-plain]'))readTextFile(X.job);
   for(const im of qa('#output .still img'))im.onload=fitDevices;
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
const isPage=p=>p.kind==='page'||p.kind==='html';
const inDevice=(src,name)=>`<div class="device-wrap"><div class="device"><iframe width="390" height="844" sandbox="allow-scripts" title="${name}" referrerpolicy="no-referrer" data-page="${src}"></iframe></div></div>`;
/* 그림은 기기 틀에 넣지 않고 제 비율로 보인다 */
const still=(src,name,title='')=>`<div class="device-wrap still">${title?'<b>'+title+'</b>':''}<div class="device"><img alt="${name}" src="${src}"></div></div>`;
function pickedView(set){
 const p=set.acts[set.on].pic,name=esc(set.acts[set.on].label),src=esc(turnCard.safe(String(p.url)));
 return `<div class="devices">${(isPage(p)?inDevice:still)(src,name)}</div>`
}
/* 다시 하는 동안 남아 있는 것은 새 결과로 읽히지 않게 */
function stateWord(j,has){
 const going=['running','planning','queued'].includes(j?.status);
 return has&&(going||X.thread&&item(X.thread)?.job!==j?.id&&item(X.thread)?.phase==='run')?'지난 결과':'결과'
}
const paneKeys=()=>({back:inRoom()?icon('beside-back','뒤로','back'):'',shut:X.tool==='made'?'':icon('inspector','검토 창 닫기','x')});
/* 보고 있는 일의 지금: 스레드의 상태는 마지막 일의 것이라, 지난 일을 열었으면 그 일의 끝을 말한다 */
function nowOf(){
 const t=scopedJob(),j=X.panel,last=+t?.job===X.job,about=+(/^job:(\d+)$/.exec(t?.need?.ref)||[])[1]||t?.job;
 if(t?.phase==='me'&&t.need&&+about===X.job){
  const n=t.need,ask=n.text||'';
  return ['stuck','missed'].includes(n.kind)?{k:'me',word:ask,check:n.note||n.line||''}:{k:'me',word:phases.me,check:String(t.sub||'').startsWith(ask)?t.sub:ask}
 }
 if(last&&['run','paused','wait','apply','later'].includes(t.phase))return {k:t.phase,word:phases[t.phase],line:t.sub===phases[t.phase]?'':t.sub};
 if(!j)return {};
 const k=({running:'run',planning:'run',queued:'wait'})[j.status];if(k)return {k,word:phases[k]};
 const look=[X.log,X.besideLog].flatMap(l=>asList(l?.items)).filter(r=>r.kind==='result'&&+r.job===X.job).flatMap(r=>asList(r.lines)).find(l=>l.id==='look');
 return {word:({failed:'작업 중단',canceled:'취소됨'})[j.status]||phases.done,check:look?.text,how:look?.line}
}
/* 끝나지 않은 일의 단계와 지금 하는 일. 지금 하는 일은 그 단계 아래에 두고, 일이나 단계 이름과 같은 말이면 적지 않는다.
   기다리거나 멈춘 일의 한 줄은 하는 일이 아니라 까닭이라 상태 곁에 둔다 */
function stepsOf(k,line){
 const j=X.panel,live=plopLiveJob(X.job),st=live?.status||j?.status;
 if(!k||!['running','planning','queued'].includes(st))return {};
 const plan=plopActivePlan(j?.plan,live),all=asList(plan?.actual);
 const run=k==='run',at=plan?.at??-1,cur=all[at]?.t||'',news=run&&line&&line!==scopedJob()?.title&&!(all.length>1&&plopSameStep(cur,line))?line:'';
 if(all.length<2)return {now:news};
 const word=n=>n.s==='d'?'끝남':run&&n===all[at]?phases.run:phases.wait;
 const row=(n,i)=>`<li${i===at?' class="on" aria-current="step"':''}><span class="sign" role="img" aria-label="${word(n)}">${n.s==='d'?ic('check'):i===at&&run?mark('run'):'<i></i>'}</span><span>${esc(n.t)}${i===at&&news?`<small>${esc(news)}</small>`:''}</span></li>`;
 return {now:at<0?news:'',turns:at>=0&&run,count:at<0?tl('{1}단계',all.length):tl('{1}단계 중 {2}단계',all.length,at+1),list:`<ol>${all.map(row).join('')}</ol>`}
}
/* 창의 맨 위: 어떤 일인지, 지금 상태, 단계와 지금 하는 일, 확인할 것. 결과는 그 아랫줄부터다. 파일과 터미널은 일이 아니라 폴더의 것이라 두지 않는다 */
function renderNow(){
 const box=q('#inspect-now'),on=!!X.job&&seesPanel()&&['preview','changes'].includes(X.tab);
 box.hidden=!on;if(!on)return false;
 const {k,word,line,check,how}=nowOf(),one=easy(),{back,shut}=paneKeys(),name=scopedJob()?.title||X.panel?.title||'작업 #'+X.job,{now,count,list,turns}=stepsOf(k,line),why=k==='run'?'':line;
 setHtml(box,`<header>${one?back:''}<h2 class="truncate" title="${esc(name)}">${esc(name)}</h2>${one?shut:''}</header>`+(word?`<dl><dt>상태</dt><dd class="at">${k&&!turns?mark(k):''}<b>${esc(word)}</b>${why||count?`<span>${esc(why||count)}</span>`:''}</dd>${
  check?`<dt>확인할 것</dt><dd><p>${esc(check)}</p>${how?`<small>${esc(how)}</small>`:''}</dd>`:''}${now?`<dt>지금</dt><dd>${esc(now)}</dd>`:''}${list?`<dt>단계</dt><dd>${list}</dd>`:''}</dl>`:''));
 return true
}
function renderFooter(){
 const f=activeOutput(X.panel)?.item||jobFile();
 let footer='';
 if(X.tab==='preview'&&X.job){
  if(pickSet()?isPage(pickSet().acts[pickSet().on].pic):f?.kind==='html')footer=btn('device-size','화면 크기 바꾸기',viewports[X.device][2]+ic('chev'),'text')+'<span id="metrics"></span>';
  else footer=easy()||!f?.name||pickSet()?'':`<small class="truncate">${esc(f.name)}</small>`;
  footer+='<span class="grow"></span>';
  if(markable())footer+=btn('locate','고칠 곳을 눌러 바로 부탁하기',plopMark.icon+'위치 표시','text mark-btn '+(X.locate?'chosen':''),{},'aria-pressed="'+!!X.locate+'"');
  if(f?.kind==='shot'&&f.before)footer+=textBtn('compare','전후 비교',X.compare?'chosen':'');
  if(canShow(f))footer+=`<a class="icon" title="결과 파일 열기" target="_blank" rel="noopener noreferrer" href="${esc(outputURL(f))}">${ic('window')}</a>`;
  /* 간단히 보기에서 글 결과면 아래 줄에 남는 것이 없다 */
  if(!easy()||markable()||f?.kind==='shot')footer+=icon('details','세부 내용','more',{job:X.job});else footer=''
 }else if(X.tab==='changes'){
  footer=changesFooter()
 }else if(X.tab==='files'){
  footer=`<span class="truncate">${esc(X.fileData?.path||X.folder||'프로젝트 폴더')}</span><span class="grow"></span>${X.fileData?.text!=null?textBtn('file-edit','편집'):''}${textBtn('browse','목록으로','',{path:X.folder||''})}`
 }else if(X.tab==='terminal')footer=`<span id="term-status">${X.termEnd||(X.term?'쉘':'작업 출력 · 읽기 전용')}</span><span class="grow"></span>${X.term?textBtn('term-stop','터미널 종료'):''}${textBtn('term-ports','포트')}${textBtn('term-new','새 터미널')}${X.shells?.length?icon('term-shells','터미널 종류 고르기','chev'):''}`;
 q('#inspect-footer').hidden=!footer;setHtml('#inspect-footer',footer);fitDevices()
}
function preview(j,f){
 const src=esc(outputURL(f)),name=esc(f?.name||'');
 if(f?.kind==='shot'){
  const shot=(path,title)=>/^\/done\/\d+\/shot\/\d+[ab]\?v=\d+$/.test(path)?still(esc(API+path),title,X.compare?title:''):'';
  return `<div class="devices">${X.compare?shot(f.before,'수정 전'):''}${shot(f.after,'수정 후')}</div>`
 }
 if(f?.kind==='html')return `<div class="devices">${inDevice(src,name||'화면 미리보기')}</div>`;
 if(f?.kind==='image')return `<div class="devices">${still(src,name)}</div>`;
 if(f?.kind==='doc')return `<iframe class="html-frame" sandbox="allow-scripts" title="${name}" referrerpolicy="no-referrer" data-page="${src}"></iframe>`;
 if(f?.preview)return `<iframe class="pdf" sandbox="allow-scripts" title="${name}" referrerpolicy="no-referrer" data-page="${esc(API+f.preview.replace('preview=1','preview=html'))}"></iframe>`; // 한글 문서
 if(f?.kind==='pdf')return `<iframe class="pdf" title="PDF 문서" src="${src}"></iframe>`;
 if(f?.kind==='video'||f?.kind==='audio')return `<div class="media"><${f.kind} controls preload="metadata" src="${src}"></${f.kind}></div>`;
 if(f?.kind==='text')return `<article class="report"><div data-plain="${src}" class="plain-doc">${loadable()}</div></article>`;
 if(f&&f.kind!=='notes')return empty('여기서는 미리 볼 수 없어요','',`<a class="text" href="${src}" download>내려받기</a>`,'doc');
 if(['running','planning'].includes(j?.status))return loadable('결과 대기 중');
 const r=j?.report,v=[r?.head,r?.said].filter(Boolean).join('\n\n')||lastWords(j?.result_text)||j?.summary||j?.error||j?.wait_why||'';
 const ended=['failed','canceled','queued'].includes(j?.status)?'아직 결과가 없어요':'',more=textBtn('details','세부 내용','',{job:X.job});
 if(!f&&!X.words&&saidBeside())return empty(ended||'따로 만든 파일은 없어요','',v?textBtn('select-output','작업 설명 보기','',{i:-1}):more,'side');
 return v?`<article class="report"><h2>${esc(j?.title||'작업 내용')}</h2><div id="report">${esc(v)}</div></article>`:
  empty(ended||(j?.status==='done'?'완료':'작업 기록'),'',more)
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
const markable=()=>{if(pickSet())return false;const f=activeOutput(X.panel)?.item||jobFile();return X.tab==='preview'&&!!X.job&&!X.compare&&(f&&f.kind!=='notes'?canShow(f)&&!['pdf','video','audio'].includes(f.kind):!f&&!!q('#report'))};
function markHere(){
 const f=activeOutput(X.panel)?.item||jobFile(),key=X.job+'|'+outputURL(f);
 if(marker&&markJob!==key){const same=markJob.split('|')[0]===String(X.job);if(same)marker.finish();else{marker.end();marker=null;X.locate=false}}
 markJob=key;
 if(!marker&&markable())marker=plopMark.on({host:q('#evidence'),read:shownHere,send:list=>sendMarks(X.job,list.map(m=>({...m,file:f?.name||''}))),scroll:by=>q('#output').scrollBy({top:by,behavior:'smooth'}),off:on=>{X.locate=!!on;renderFooter()}});
 if(marker){marker.arm(X.locate&&markable());marker.redraw()}
 const b=q('#inspect-footer [data-do=locate]');if(b){b.classList.toggle('chosen',!!X.locate);b.setAttribute('aria-pressed',String(!!X.locate))}
}
/* 찍은 것을 그 결과가 나온 스레드에 이어 보낸다. 작성칸에 적던 글은 그대로 둔다 */
async function sendMarks(job,marks){
 const t=ids().find(t=>+t.job===+job)||scopedJob();if(!t){message('있던 스레드에서 고칠 수 있어요');throw Error('thread')}
 if(X.thread!==t.id)visit(t.project,t.id);
 const key=currentKey(),text=plopMark.said(marks),takeBack=sayNow(draft(),key,text,{marks});
 try{const r=await post('/capture',{text,thread:t.id,marks,rid:rid()},60000);if(!sendTok.accepted(r))throw Error('receipt');received(key,r);refresh(true)}
 catch(e){takeBack();message(failure(e,'보내지 못했어요. 다시 눌러 주세요'));throw e}
}
plopMark.wide=(job,marks)=>X.on&&sendMarks(job,marks);
async function readTextFile(id){
 const el=q('[data-plain]'),sig=inspectorRequest?.signal;if(!el)return;
 try{const res=await fetch(el.dataset.plain,{cache:'no-store',signal:sig});
  if(!res.ok||Number(res.headers.get('content-length'))>2500000)throw Error();
  const text=await res.text();if(id!==X.job||!el.isConnected)return;
  const f=activeOutput(X.panel)?.item||jobFile(),name=String(f?.name||''),ext=(/\.([a-z0-9]+)$/i.exec(name)?.[1]||'').toLowerCase();
  const ctype=(res.headers.get('content-type')||'').toLowerCase();
  const body=text.replace(/^\uFEFF/,'').slice(0,160000);
  if(literalFile(name)){
   const pre=doc.createElement('pre');pre.className='plain-pre';pre.textContent=body;el.replaceChildren(pre);return
  }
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
  const el=q('.device',wrap),frame=q('iframe',el),im=wrap.matches('.still')&&q('img',el),[w,h]=im?[im.naturalWidth,im.naturalHeight]:viewports[X.device];
  const scale=Math.min((wrap.clientWidth-4)/w,(wrap.clientHeight-(q('b',wrap)?32:4))/h,im?1:Infinity);
  if(!(scale>0)||!w)continue;
  el.style.width=w*scale+'px';el.style.height=h*scale+'px';if(!im)el.dataset.device=X.device;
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
