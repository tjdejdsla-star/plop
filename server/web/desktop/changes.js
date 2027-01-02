/* 검토 창의 "변경": 위에는 GitHub 의 PR, 아래에는 바뀐 파일마다 쉬운 한 줄. 코드는 파일을 눌러야 열린다.
   줄을 누르면 그 자리에 메모를 적고, 모아서 한 번에 보낸다. 무엇을 할 수 있는지는 서버(prmore.py, diffx.py)가 정한다 */
const care={job:0,prs:[],comments:[],notes:[],told:'',busy:'',note:null,all:false};
let sure=null;
/* 되돌리기 어려운 것은 한 번 묻는다 */
function askFirst(title,text,label,run){popup('sure',title,'<p>'+esc(text)+'</p>',dialogActions('sure',label));sure=run}
async function careLoad(id,again=false){
 if(!again&&care.job===id)return;
 if(care.job!==id)Object.assign(care,{job:id,prs:[],comments:[],notes:[],told:'',busy:'',note:null,all:false});
 const mine=()=>care.job===id,draw=()=>{if(mine()&&X.job===id)renderInspector()};
 jget('/jobs/'+id+'/notes').then(d=>{if(mine())care.notes=asList(d.notes);draw()}).catch(()=>{});
 try{
  const prs=asList((await jget('/site/'+id+'/pr')).prs);if(!mine())return;
  care.prs=prs;draw();
  const [said,why]=await Promise.all([jget('/site/'+id+'/pr/comments').catch(()=>null),prs.some(v=>v.checks==='fail')?jget('/site/'+id+'/pr/why').catch(()=>null):null]);
  if(!mine())return;
  care.comments=asList(said?.comments).filter(c=>String(c.body||'').trim());
  for(const v of prs)v.why=asList(why?.items).find(w=>w.number===v.number)?.why||''
 }catch(e){if(mine()&&e?.status===404)care.prs=[]}
 draw()
}
/* 파일마다의 쉬운 말은 처음 열 때 한 번만 묻고, 서버가 적어 둔 것을 다시 쓴다 */
async function careTell(){
 const id=X.job,files=asList(X.patch?.files);
 if(care.told||!files.length||['planning','queued','running'].includes(X.panel?.status)||files.every(f=>f.say))return;
 care.told='ask';
 try{
  const d=await post('/jobs/'+id+'/explain',{},95000);
  if(care.job!==id)return;
  for(const f of asList(X.patch?.files))f.say||=d.files?.[f.path]||''
 }catch{}
 if(care.job===id){care.told='done';renderInspector()}
}
/* 누른 것을 보내고, 됐으면 GitHub 의 지금 모습을 다시 읽는다 */
async function careDo(name,path,body={},said=''){
 const id=X.job;if(care.busy)return;
 care.busy=name;renderInspector();
 try{
  const d=await post('/site/'+id+'/pr'+path,body,100000);
  if(d?.ok===false)throw Object.assign(Error(asList(d.prs).find(v=>v.error)?.error||''),{plop:false});
  message(d?.say||said||'했어요')
 }catch(e){message(failure(e,'GitHub 에서 하지 못했어요. 다시 눌러 주세요'))}
 if(care.job===id){care.busy='';await careLoad(id,true)}
 refresh(true)
}
const prMark=v=>v.state==='merged'?ic('check'):v.state==='closed'?mark('wait'):v.checks==='fail'?mark('me'):v.checks==='running'?mark('run'):ic('check');
const prWord=v=>v.back?.merged?'되돌렸어요':({merged:'합쳤어요',closed:'닫았어요'})[v.state]||({fail:'검사가 실패했어요',running:'검사가 진행 중이에요'})[v.checks]||(v.behind?'올리지 않은 변경 내용이 있어요':v.mergeable===false?'충돌이 있어요':v.review==='changes'?'고쳐 달라는 의견이 있어요':'합칠 수 있어요');
const autoSay=a=>a?.merge&&a?.fix?'자동으로 고치고 합쳐요':a?.merge?'통과하면 합쳐요':a?.fix?'실패하면 고쳐요':'';
function prMenu(n){
 const v=care.prs.find(v=>v.number===n);if(!v)return;
 const auto=(k,label)=>`<div class="setting"><span>${label}</span><button type="button" class="flip" role="switch" data-do="pr-auto" data-k="${k}" aria-checked="${!!v.auto?.[k]}" aria-label="${label}"><i></i></button></div>`;
 popup('auto-more','PR #'+v.number,(v.state==='open'?auto('merge','통과하면 합치기')+auto('fix','실패하면 고치기'):'')+option('pr-open','GitHub에서 보기','window',{url:v.url}))
}
function prBlock(v){
 const open=v.state==='open',off=care.busy?' disabled':'',press=(a,label,cls)=>btn('pr-'+a,label,care.busy===a?mark('run')+esc(label):esc(label),cls,{focus:'pr-'+a},off);
 const main=v.back?.merged?'':v.state==='merged'?press('revert','되돌리기','soft'):!open?'':
  v.behind?press('push','변경 내용 올리기','primary'):v.checks==='fail'?press('rerun','다시 실행하기','soft')+press('fix','고쳐서 올리기','primary'):v.checks==='running'||v.mergeable===false?'':press('merge','합치기','primary');
 return `<section class="pr"><div class="pr-top">${prMark(v)}<span class="grow"><b>${prWord(v)}</b><small>${esc(['PR #'+v.number,v.say,open&&autoSay(v.auto)].filter(Boolean).join(' · '))}</small></span>${main}${icon('pr-menu','더 보기','more',{n:v.number,focus:'pr-menu'})}</div>
  ${open&&v.checks==='fail'&&v.why?`<p class="pr-why">${esc(v.why)}</p>`:''}</section>`
}
function talkBlock(){
 const open=care.prs.some(v=>v.state==='open'),rows=care.comments,shown=care.all?rows:rows.slice(-3),left=rows.filter(c=>!c.taken);
 if(!rows.length)return '';
 return `<section class="pr-talk"><h3>댓글 <small>${rows.length}</small>${rows.length>shown.length?textBtn('pr-all','모두 보기'):''}${open&&left.length>1?btn('pr-take','모두 반영하기','모두 반영하기','soft',{id:left.map(c=>c.id).join(),focus:'takeall'},care.busy?'disabled':''):''}</h3>${shown.map(c=>`<div class="pr-say"><p><b>${esc(c.who)}</b>${c.path?`<small>${esc(c.path.split('/').pop())}${c.line?' '+(+c.line)+'줄':''}</small>`:''}</p><p>${esc(c.body)}</p>
  ${c.taken?'<span class="did">'+ic('check')+'반영했어요</span>':open?btn('pr-take','반영하기','반영하기',left.length>1?'soft one':'soft',{id:c.id,focus:'take'+c.id},care.busy?'disabled':''):''}</div>`).join('')}</section>`
}
function fileChanges(files,mini=false){
 return files.map((f,i)=>{
  const on=!mini&&X.file===String(i),name=f.path.split('/').pop(),n=mini?0:notesOf(f).length;
  return btn('change',f.path,`${ic(isChecked(i)?'checked':'doc')}<span class="grow"><b class="truncate">${esc(mini?name:f.path)}</b>${mini?'':f.say||care.told==='ask'?`<span class="say">${esc(f.say||'확인하는 중')}</span>`:''}</span>
  ${n?`<small class="memos">메모 ${n}</small>`:''}<small>+${+f.add||0}　−${+f.del||0}</small>${mini?'':ic('chev')}`,'change '+(on?'chosen':''),{i,focus:'change'+i},mini?'':`aria-expanded="${on}"`)+(on?fileBody(f,i):'')
 }).join('')
}
const notesOf=f=>care.notes.filter(n=>n.state==='open'&&n.at?.path===f.path);
const noteRow=n=>`<div class="line-note"><span class="grow">${esc(n.say)}</span>${icon('note-drop','메모 지우기','x',{id:n.id})}</div>`;
const noteBox=()=>`<div class="line-note"><textarea rows="1" maxlength="2000" data-focus="note" placeholder="이 줄을 어떻게 고칠까요" aria-label="이 줄에 메모">${esc(care.note.text)}</textarea>${textBtn('note-off','취소')}${textBtn('note-keep','남기기','soft')}</div>`;
function fileBody(f,i){
 const {patch,cut}=patchInfo(i),notes=notesOf(f),here=(n,old)=>notes.filter(x=>+x.at.line===n&&!!x.at.old===old).map(noteRow).join('')+(care.note&&care.note.path===f.path&&care.note.n===n&&care.note.old===old?noteBox():'');
 let before=0,after=0;
 const diff=patch.split('\n').map(l=>{
  const head=/^@@ -(\d+)(?:,\d+)? \+(\d+)/.exec(l);
  if(head){const first=!before&&!after;before=+head[1];after=+head[2];return first?'':'<div class="hunk"></div>'}
  if(!(before||after)||l.charAt(0)==='\\'||!l)return '';
  const add=l.startsWith('+'),del=l.startsWith('-'),a=add?'':before++,b=del?'':after++;
  return `<button class="code-line ${add?'add':del?'remove':''}" data-do="line" data-n="${b||a}" data-old="${+del}" data-t="${esc(l.slice(1,240).trim())}" title="이 줄에 메모"><span>${b||a}</span><code>${esc(l)}</code></button>${here(b||a,del)}`
 }).join('');
 const alt=f.kind==='image'?`<div class="compare-images">${['before','after'].map(side=>`<img alt="${side==='before'?'수정 전':'수정 후'}" src="${esc(API+'/jobs/'+X.job+'/diff/img?'+new URLSearchParams({path:f.path,side}))}">`).join('')}</div>`:'';
 return `<div class="file-open"><div class="file-acts">${patch&&!cut?btn('checked',isChecked(i)?'확인 취소':'확인',ic(isChecked(i)?'checked':'check')+(isChecked(i)?'확인함':'확인'),'text '+(isChecked(i)?'chosen':''),{i}):''}<span class="grow"></span>${textBtn('file-back','이 파일 되돌리기','',{i})}</div>
 ${cut?'<p class="error">큰 파일 · 일부만 표시</p>':''}${alt||(diff?`<div class="diff">${diff}</div>`:empty('줄 단위로 비교할 내용이 없어요'))}</div>`
}
function showChanges(){
 if(X.diffError)return empty('바뀐 것을 불러오지 못했어요','',textBtn('reload-panel','다시 불러오기'));
 if(!X.patch)return loadable();
 careLoad(X.job);careTell();
 const files=asList(X.patch.files),pr=care.prs.map(prBlock).join('')+talkBlock();
 if(!files.length&&!pr)return empty('바뀐 파일이 없어요','',textBtn('inspect-tab','파일 보기','',{tab:'files'}),'doc');
 return pr+(files.length?`<div class="files">${fileChanges(files)}</div>`:'')
}
function changesFooter(){
 const files=asList(X.patch?.files),n=care.notes.filter(x=>x.state==='open').length;
 return `<span>${files.length?'확인한 파일 '+files.filter((f,i)=>isChecked(i)).length+' / '+files.length:''}</span><div class="grow"></div>${X.project&&!easy()?textBtn('commits','커밋 기록'):''}${n?btn('notes-send','메모 '+n+'개 보내기','메모 '+n+'개 보내기','primary'):''}`
}
/* 다시 그려도 보던 자리에 머문다 */
function redrawChanges(){
 const y=q('#output').scrollTop,x=q('.diff')?.scrollLeft||0;
 renderInspector();q('#output').scrollTop=y;if(q('.diff'))q('.diff').scrollLeft=x
}
async function changeDo(a,d){
 const id=X.job,files=asList(X.patch?.files),f=files[+X.file];
 if(a==='sure'){const run=sure;sure=null;await run?.();return}
 if(a==='line'){care.note={path:f.path,n:+d.n,old:d.old==='1',quote:d.t,text:''};redrawChanges();q('[data-focus=note]')?.focus({preventScroll:true});return}
 if(a==='note-off'){care.note=null;redrawChanges();return}
 if(a==='note-keep'){
  const n=care.note;if(!n?.text.trim())return;
  try{care.notes=asList((await post('/jobs/'+id+'/notes',{at:{kind:'line',path:n.path,line:n.n,quote:n.quote,old:n.old},say:n.text.trim()})).notes);if(care.note===n)care.note=null}
  catch(e){message(failure(e,'메모를 남기지 못했어요'))}
  redrawChanges();return
 }
 if(a==='note-drop'){
  try{const r=await fetch(API+'/jobs/'+id+'/notes?id='+(+d.id),{method:'DELETE',headers:{'Content-Type':'application/json'},body:'{}'});if(!r.ok)throw 0;care.notes=asList((await r.json()).notes)}
  catch{message('메모를 지우지 못했어요')}
  redrawChanges();return
 }
 if(a==='notes-send'){
  try{care.notes=asList((await post('/jobs/'+id+'/notes/send',{})).notes);message('메모를 반영하고 있어요');refresh(true)}
  catch(e){message(failure(e,'보내지 못했어요. 다시 눌러 주세요'))}
  redrawChanges();return
 }
 if(a==='file-back'){
  const one=files[+d.i];
  askFirst('이 파일을 되돌릴까요?',one.path+' 을 수정 전으로 되돌려요.','되돌리기',async()=>{
   try{await post('/site/'+id+'/revert-file',{path:one.path,confirm:true},60000);message('되돌렸어요');X.file='';await loadPanel(true);refresh(true)}
   catch(e){message(failure(e,'되돌리지 못했어요'))}
  });return
 }
 if(a==='pr-all'){care.all=true;redrawChanges()}
 if(a==='pr-fix')await careDo('fix','/fix');
 if(a==='pr-rerun')await careDo('rerun','/rerun',{confirm:true},'검사를 다시 실행하고 있어요');
 if(a==='pr-push')await careDo('push','',{confirm:true},'변경 내용을 올렸어요');
 if(a==='pr-take')await careDo('take','/take',{ids:d.id.split(',')});
 if(a==='pr-auto'){const v=care.prs[0];await careDo('auto','/auto',{[d.k]:!v?.auto?.[d.k]},v?.auto?.[d.k]?'껐어요':'켰어요')}
 if(a==='pr-menu')prMenu(+d.n);
 if(a==='pr-open')window.open(/^https:/.test(d.url)?d.url:'about:blank','_blank','noopener');
 if(a==='pr-merge')askFirst('GitHub에서 합칠까요?','PR을 원본에 합쳐요. 합친 뒤에도 되돌릴 수 있어요.','합치기',()=>careDo('merge','/merge',{confirm:true},'합쳤어요'));
 if(a==='pr-revert')askFirst('합친 것을 되돌릴까요?','되돌리는 PR 을 만들어 바로 합쳐요.','되돌리기',()=>careDo('revert','/revert',{confirm:true}))
}
/* 작성칸의 + : GitHub 에 로그인돼 있으면 파일과 이슈·PR 가운데 고른다 */
const ghReady=()=>D.tools?.gh?.state==='ready';
function attachMenu(){popup('attach','',option('attach-file','파일','attach')+(ghReady()?option('pick-issue','이슈나 PR','pr'):'')+option('scope','보낼 곳','turn')+proOptions())}
async function issuePicker(){
 const sheet=popup('issues','이슈나 PR 고르기',loadable());
 let rows=null;try{rows=asList((await jget('/links/pick')).items)}catch{}
 if(sheet!==X.popup)return;
 setHtml('#dialog-body',!rows?empty('GitHub 에서 받지 못했어요'):rows.length?rows.map(r=>option('issue',r.title,r.kind==='pr'?'pr':'ring',{url:r.url},r.repo.split('/').pop()+' #'+r.number)).join(''):empty('열린 이슈와 PR이 없어요'))
}
