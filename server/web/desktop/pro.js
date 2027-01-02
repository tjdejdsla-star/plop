/* 전문가용과 이어받기: 다음 내 차례와 바뀐 것으로 가기, 다른 앱에서 하던 대화, 고칠 자리와 같이 묻기, 커밋 기록, 프로젝트 규칙, 명령과 결과로 읽는 작업 출력 */
function nextTurn(){
 const rows=ids().filter(t=>t.phase==='me'),at=rows.findIndex(t=>t.id===X.thread),t=rows[(at+1)%rows.length];
 if(!t||t.id===X.thread){message(t?'내 차례가 여기 하나예요':'내 차례가 없어요');return}
 visit(t.project,t.id)
}
function lookChanges(){if(inWork()&&X.job&&!easy())showPanel('changes')}

/* 다른 앱에서 하던 대화: 찾기에 함께 나오고, 고르면 마지막 몇 마디를 보고 이어서 할 말을 적는다 */
const chatRow=c=>option('chat',c.first,agent(c.engine,true),{e:c.engine,id:c.id},[AIN[aiK(c.engine)],c.cwd.split('/').pop(),age(c.at)].filter(Boolean).join(' · '));
async function chatOpen(e,id){
 const s=popup('chat',AIN[aiK(e)]+'에서 하던 대화',loadable(),dialogActions('chat-go','이어 하기'),true);s.chat='/chats/'+encodeURIComponent(e)+'/'+encodeURIComponent(id);
 try{
  const v=await jget(s.chat);if(X.popup!==s)return;
  setHtml('#dialog-body',`<div class="chat-tail">${asList(v.tail).map(t=>`<div class="message ${t.who==='me'?'user':'response'}"><div>${esc(t.text)}</div></div>`).join('')}</div><label class="field"><textarea id="chat-say" rows="2" aria-label="이어서 할 말" placeholder="이어서 할 말"></textarea></label>`);q('#chat-say').focus()
 }catch{if(X.popup===s)setHtml('#dialog-body',empty('대화를 불러오지 못했어요'))}
}
async function chatGo(){
 const s=X.popup,el=q('#chat-say');if(!s?.chat||!el||s.busy)return;
 if(!el.value.trim()){el.focus();return}
 s.busy=true;
 try{const r=await post(s.chat+'/continue',{text:el.value.trim()},26000);if(X.popup===s)dismiss(false);await refresh(true);if(item(r?.thread))visit('',r.thread)}
 catch(e){s.busy=false;message(failure(e,'이어 하지 못했어요. 다시 눌러 주세요'))}
}

/* 보낼 때 하나에만 붙는 것 둘: 고칠 자리(새 자리, 원본에서 바로, 앞에 하던 가지)와 여러 AI 에게 같이 묻기 */
const proOptions=()=>easy()?'':option('many','여러 AI에게 같이 묻기','gather',{},'',draft().many?ic('check'):'');
const proChips=d=>(d.many?`<span>${ic('gather')}<span class="truncate">여러 AI에게 같이 묻기</span>${icon('many','빼기','x')}</span>`:'')+
 (d.site?`<span>${ic('branch')}<span class="truncate">${esc(d.site.name)}</span>${icon('site-pick','빼기','x')}</span>`:'');
async function sitePicker(){
 const s=popup('site','작업할 위치',loadable()),now=draft().site?.id||'',row=(id,name,sub)=>option('site-pick',name,'',{id,name},sub,id===now?ic('check'):'');
 let rows=[];try{rows=asList((await jget('/site/options?'+new URLSearchParams({project:X.project||draft().room||''}))).options).filter(r=>r.branch)}catch{}
 if(X.popup===s)setHtml('#dialog-body',row('','새 작업 폴더에서')+row('direct','원본에서 바로')+(rows.length?'<h3>하던 가지에 이어서</h3>'+rows.map(r=>row(r.id,r.title||r.branch,r.branch)).join(''):''))
}

async function commitLog(){
 const s=popup('commits','커밋 기록',loadable(),'',true);
 try{
  const v=await jget('/site/log?'+new URLSearchParams({repo:X.project,n:'40'}));if(X.popup!==s)return;
  setHtml('#dialog-body',asList(v.items).map(c=>`<div class="commit"><code>${esc(String(c.sha).slice(0,7))}</code><span class="grow">${esc(c.title)}<small>${esc([c.who,age(c.at)].filter(Boolean).join(' · '))}</small></span>${c.thread&&item(c.thread)?textBtn('thread','스레드','soft',{id:c.thread}):''}</div>`).join('')||empty('커밋이 없어요'))
 }catch(e){if(X.popup===s)setHtml('#dialog-body',empty(failure(e,'커밋 기록을 불러오지 못했어요')))}
}
async function rulesOpen(){
 const p=X.project,s=popup('rules',p+' 규칙',loadable(),dialogActions('rules-save','저장'),true);s.project=p;
 try{
  const {rules:r}=await jget('/project/'+encodeURIComponent(p)+'/rules');if(X.popup!==s)return;
  setHtml('#dialog-body',`<label class="field">시작할 때 실행할 명령<textarea id="rule-setup" rows="3" spellcheck="false" placeholder="npm ci">${esc(asList(r.setup).join('\n'))}</textarea></label>
   <label class="field">함께 쓸 파일과 폴더<textarea id="rule-shared" rows="2" spellcheck="false" placeholder="node_modules">${esc(asList(r.shared).join('\n'))}</textarea></label>
   <label class="field">브랜치 이름 접두어<input id="rule-prefix" spellcheck="false" value="${esc(r.branch_prefix||'')}"></label>
   <div class="setting"><span>PR 만들기</span><button type="button" class="flip" role="switch" data-do="rule-pr" aria-label="PR 만들기" aria-checked="${r.pr!=='never'}"><i></i></button></div>`)
 }catch(e){if(X.popup===s)setHtml('#dialog-body',empty(failure(e,'규칙을 불러오지 못했어요')))}
}
async function rulesSave(){
 const s=X.popup,rows=id=>q(id).value.split('\n').map(v=>v.trim()).filter(Boolean);if(!q('#rule-setup'))return;
 try{await post('/project/'+encodeURIComponent(s.project)+'/rules',{setup:rows('#rule-setup'),shared:rows('#rule-shared'),branch_prefix:q('#rule-prefix').value.trim(),pr:q('[data-do=rule-pr]').ariaChecked==='true'?'ask':'never'});if(X.popup===s)dismiss();message('저장했어요')}
 catch(e){message(failure(e,'저장하지 못했어요'))}
}

/* 작업 출력: 명령과 그 결과만. 누르면 결과 전체가 펼쳐지고, 나온 그대로는 따로 본다 */
async function readWork(box,seq){
 const id=X.job,open=new Set();let rows=[];
 const cut=b=>{const c=b.querySelector('code');return c.scrollWidth>c.clientWidth};   // 결과가 없어도 잘린 명령은 펼쳐 본다
 const draw=()=>{const y=box.scrollTop,end=box.scrollHeight-box.clientHeight-y<26;
  box.innerHTML=rows.map((c,i)=>`<div class="cmd${c.error?' bad':''}"><button type="button" data-i="${i}" aria-expanded="${open.has(i)}"><code>${esc(c.cmd)}</code>${c.secs>=1?`<small>${Math.round(c.secs)}초</small>`:''}${c.out?ic('chev'):''}</button>${c.out?open.has(i)?`<pre>${esc(c.full??c.out)}</pre>`:`<p class="truncate">${esc(c.out.trim().split('\n').pop())}</p>`:''}</div>`).join('')||`<p>${tl('실행한 명령이 없어요')}</p>`;
  box.scrollTop=end?box.scrollHeight:y};
 box.onclick=async e=>{
  const i=+e.target.closest('[data-i]')?.dataset.i,c=rows[i];if(!c||!c.out&&!open.has(i)&&!cut(e.target.closest('[data-i]')))return;
  open.has(i)?open.delete(i):open.add(i);draw();
  if(open.has(i)&&c.more&&c.full==null)try{c.full=String((await jget('/jobs/'+id+'/trace/out?i='+i)).out);if(seq===termSeq)draw()}catch{}
 };
 for(;;){
  try{
   const v=await jget('/jobs/'+id+'/trace');if(seq!==termSeq||X.tab!=='terminal')return;
   const now=asList(v.steps).flatMap(s=>asList(s.cmds));
   if(now.length!==rows.length||now.some((c,i)=>c.out!==rows[i].out||c.cmd!==rows[i].cmd)||!rows.length){rows=now.map((c,i)=>({...c,full:rows[i]?.cmd===c.cmd?rows[i].full:null}));draw()}
  }catch{if(seq===termSeq)box.innerHTML=`<p>${tl('나온 글을 받지 못했어요')}</p>`;return}
  if(statusOf(item(X.thread)?.phase)!=='run')return;
  await new Promise(r=>termTimeout=setTimeout(r,2500));
  if(seq!==termSeq)return
 }
}
