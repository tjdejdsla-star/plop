/* 프로젝트 대화의 오른쪽: 이 프로젝트의 스레드를 한눈에 보고 그 자리에서 답하는 곳.
   목록 → 스레드 → 결과(검토 창)의 차례로 들어가고, 왼쪽 위 화살표로 돌아온다. 가운데 프로젝트 대화는 그대로 있다.
   X.beside 여기서 연 스레드(0 이면 목록), X.deep 그 스레드의 결과를 검토 창으로 보는 중 */
const inRoom=()=>!!X.project&&!X.thread&&(!X.tool||X.tool==='inbox');
const guiding=()=>inRoom()&&!X.deep;
const GROUPS=[['me','내 차례'],['run','하는 중'],['new','새 결과'],['wait','기다림'],['done','끝난 것']];
const besideTexts=new Map();   // 스레드마다 여기서 쓰던 글
let besideSeq=0,besideFresh=false;
const groupOf=t=>{const k=statusOf(t.phase);return ['apply','later','paused'].includes(k)?'wait':k};
/* 지금 무엇인지 한 줄: 물음, 몇 단계의 무엇, 결과의 첫 문장 */
function nowLine(t){
 const k=groupOf(t);
 if(k==='me')return t.need?.text||t.sub||'';
 if(k==='run'){
  const plan=plopActivePlan(null,plopLiveJob(t.job));
  return [plan?.total>1&&plan.at>=0?tl('{1}/{2}단계',plan.curNum,plan.total):'',t.sub].filter(Boolean).join(' · ')
 }
 return t.sub||(k==='wait'?t.phase==='paused'?'멈춤':'':lastReport(t)?.text||'')
}
const lastReport=t=>roomEvents().findLast(e=>e.k==='done'&&e.line===t.id);
function besideRow(t){
 const line=nowLine(t),k=statusOf(t.phase);
 return btn('beside',[t.title,phases[k],line].filter(Boolean).join(' · '),`<span class="grow"><b class="truncate">${displayName(t)}</b>${line?`<span class="truncate">${esc(line)}</span>`:''}</span>${prSign(t)}<time>${age(t.updated)}</time><span class="last">${sign(k)}</span>`,'side-row'+tone(k),{id:t.id,focus:'beside'+t.id})
}
function besideList(){
 const rows=rowsHere(),by=k=>rows.filter(t=>groupOf(t)===k),live=rows.some(t=>groupOf(t)!=='done');
 return GROUPS.map(([k,name])=>{
  const list=by(k);if(!list.length)return '';
  const folds=k==='done'&&live,open=!folds||X.ends;
  return `<section>${folds?btn('beside-ends',name+(open?' 접기':' 펼치기'),`${name} ${list.length}${ic('chev')}`,'side-name',{focus:'ends'},`aria-expanded="${!!open}"`):`<h3 class="side-name">${name} ${list.length}</h3>`}${open?list.map(besideRow).join(''):''}</section>`
 }).join('')||empty('아직 스레드가 없어요')
}
function renderBeside(){
 const box=q('#beside'),t=item(X.beside),shut=icon('inspector','스레드 창 닫기','x');
 q('#inspect').classList.toggle('guiding',guiding());
 if(!guiding())renderNow();   // 확인할 것은 대화 기록에서 온다. 결과보다 늦게 와도 여기서 채운다
 if(!guiding()||!seesPanel())return;
 if(X.beside&&!t)X.beside=0;
 box.classList.toggle('one',!!t);
 setHtml('#beside-head',t?icon('beside-back','스레드 목록으로','back')+`<b class="truncate">${esc(t.title)}</b><span class="grow"></span>`+
   (t.job&&['new','done'].includes(groupOf(t))?icon('look','결과 보기','webwin',{id:t.id,job:t.job}):'')+icon('beside-big','크게 보기','widen',{id:t.id})+shut:
  `<b>스레드</b><span class="grow"></span>${turnCard.allOnce(roomTurns())}${shut}`);
 const body=q('#beside-body');
 if(!t||besideFresh)foldRoom.drop(body);
 if(!t){sendTok.cancel(body);setHtml(body,besideList());renderBesideDock();return}
 const log=X.besideLog,cards=turnCard.cards(turnCard.list().filter(x=>x.id===t.id),{here:true}),ended=body.scrollHeight-body.scrollTop-body.clientHeight<56;
 if(setHtml(body,log?threadBody(t.id,asList(log.items),sayingFor('t'+t.id,asList(log.items),X.besideRead))+cards:X.besideError?empty('대화를 불러오지 못했어요','',textBtn('beside','다시 불러오기','',{id:t.id})):loadable())){
  dressAnswers(body);
  if(besideFresh&&log){
   /* 답할 물음이나 새 결과면 그 처음부터, 아니면 맨 아래부터 */
   besideFresh=false;const at=t.phase==='me'?q('.tc-here',body):t.phase==='new'?qa('.rc',body).at(-1):null;
   body.scrollTop=at?at.getBoundingClientRect().top-body.getBoundingClientRect().top+body.scrollTop-20:body.scrollHeight
  }else if(ended)body.scrollTop=body.scrollHeight
 }
 renderBesideDock();sendTok.refresh(body)
}
function renderBesideDock(){
 const field=q('#beside-entry'),text=besideTexts.get(X.beside)||'';
 q('#beside-dock').hidden=!X.beside;
 if(field.value!==text)field.value=text;
 field.disabled=noAI();
 q('#beside-dock .send').disabled=!text.trim()||X.pending.has('t'+X.beside)
}
async function readBeside(){
 const id=X.beside,seq=++besideSeq;if(!id||!inRoom())return;
 const mine=()=>seq===besideSeq&&X.beside===id;
 try{
  const data=await jget('/threads/'+id+'?steps=3&cards=3');if(!mine())return;
  X.besideLog=data;X.besideRead=seq;X.besideError=false;
  if(!doc.hidden&&(data.phase==='new'||asList(data.items).some(r=>r.fresh)))nbPost('/threads/'+id+'/seen').then(r=>{if(r?.ok)schedule()})
 }catch{if(mine()&&!X.besideLog)X.besideError=true}
 if(mine())renderBeside()
}
function openBeside(id){
 if(!item(id))return;
 if(!X.pin)chooseJob(item(id).job||0,true,id,false);
 X.beside=+id;X.besideLog=null;X.besideError=false;X.deep=false;besideFresh=true;
 X.inspect=true;X.subtle=false;X.peek=here();X.quiet=false;write('inspect',true);
 layout();renderConversation(false,true);readBeside();
 if(matchMedia('(pointer:fine)').matches)q('#beside-entry').focus({preventScroll:true})
}
function besideBack(){
 if(X.deep){X.deep=false;cancelTerm();if(!X.beside)X.job=0}else{const id=X.beside;X.beside=0;X.besideLog=null;setTimeout(()=>qa('.side-row').find(b=>+b.dataset.id===id)?.focus({preventScroll:true}))}
 layout();renderConversation(false,true)
}
async function sendBeside(){
 const id=X.beside,key='t'+id,text=(besideTexts.get(id)||'').trim();if(!text||X.pending.has(key))return;
 X.pending.add(key);besideTexts.delete(id);
 sayings.set(key,{text,to:'',ref:null,marks:null,at:Date.now()/1000,n:asList(X.besideLog?.items).filter(r=>r.who==='me'&&r.text===text).length,got:Infinity});
 renderBeside();q('#beside-body').scrollTop=1e6;
 observeSend(q('#beside-body'),key,sayings.get(key),true);
 try{
  const r=await post('/capture',{text,thread:id,rid:rid()},60000);
  if(!sendTok.accepted(r))throw Error('receipt');
  recordSend(sayings.get(key),r,besideSeq);
  await refresh(true);await readBeside()
 }catch(e){sendTok.cancel(q('#beside-body'),sayings.get(key));sayings.delete(key);besideTexts.set(id,[text,besideTexts.get(id)].filter(Boolean).join('\n'));message(failure(e,'보내지 못했어요. 다시 눌러 주세요'))}
 finally{X.pending.delete(key);renderBeside()}
}
