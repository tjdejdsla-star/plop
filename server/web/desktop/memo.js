/* 메모: 찾아온 것, 저장한 것, 적용한 것. 자료는 GET /dig 한 벌이고, 누르면 화면을 먼저 바꾼 뒤 보낸다.
   X.pick 이 보고 있는 자리다: tab 은 칸, sub 는 지난 것(past)이나 휴지통(bin), id 는 자료("s12" 찾아온 것, "m34" 메모, "end" 끝) */
const ME={tab:'found',at:'',tool:'',edit:null,shown:'',lit:'',side:'',open:null,said:'',gave:''};
const homeTab=()=>digTabs().some(([k])=>k===ME.tab)?ME.tab:digTabs()[0][0];
const nook=(tab,id='',sub='')=>({key:'memo',tab,sub,id});
const DIG={draw:()=>renderTool(),say:(text,undo)=>message(text,undo),why:(e,text)=>failure(e,text),again:()=>reload(digRead.busy,digLoad)};
/* 다른 화면에서 온 번호(메모 12, 찾아온 것 3)와 적어 둔 자리를 지금 있는 자리로 */
function memoPick(p){
 if(!p)return nook(homeTab());
 if(p.tab)return nook(p.tab,p.id,p.sub);
 const id=/^\d+$/.test(p.id)?(p.key==='memo'?'m':'s')+p.id:String(p.id||''),at=digAt(id);
 return at?nook(at.tab,at.sub==='bin'?'':id,at.sub):nook(S.dig?homeTab():'',id)
}
/* 찾아온 것과 적용한 것은 늘 하나가 앞에 나와 있다. 보던 것, 없으면 안 본 첫 것 */
function memoSpot(){
 let p=X.pick;if(!p.tab)p=X.pick=memoPick({key:p.id[0]==='s'?'sug':'memo',id:p.id});
 if(!digTabs().some(([k])=>k===p.tab))p=X.pick=nook(homeTab());
 if(p.tab==='found'&&!p.sub){
  const rows=S.dig.found,has=id=>id==='end'&&rows.length||rows.some(d=>d.key===id);
  if(!has(p.id))X.pick=p=nook('found',has(ME.at)?ME.at:(rows.find(d=>d.new)||rows[0])?.key||'');
  ME.at=p.id
 }else if(p.id){
  // 맡기거나 되돌려 자리가 옮겨진 것은 연 채로 따라간다. 막 맡긴 것은 단추의 '맡겼어요'를 보여 준 뒤에
  const at=digAt(p.id);
  if(at&&ME.gave===p.id)return p;
  if(!at)X.pick=p=nook(p.tab,'',p.sub);
  else if(at.tab!==p.tab||at.sub!==p.sub)X.pick=p=nook(at.tab,at.sub==='bin'?'':p.id,at.sub)
 }
 if(p.tab==='installed'&&!p.sub){
  const rows=S.dig.installed,has=id=>rows.some(d=>d.key===id);
  if(!has(p.id))X.pick=p=nook('installed',has(ME.tool)?ME.tool:rows[0]?.key||'');
  ME.tool=p.id
 }
 if(ME.open?.id!==p.id)ME.open=null;   // 다른 것을 보고 오면 다시 접혀 있다
 ME.tab=p.tab;return p
}
/* 옆 목록의 다른 줄로. 찾아온 것이든 적용한 것이든 보던 칸 안에서 */
function memoGo(id){X.pick=nook(X.pick.tab,id);renderTool()}
const memoShow=(p,mode='push')=>showTool('memo',p,mode);
const nextNew=id=>{const l=S.dig.found,i=l.findIndex(d=>d.key===id);return ([...l.slice(i+1),...l.slice(0,i)].find(d=>!d.kept)||{key:'end'}).key};
function memoKeep(d){
 const id=d.key;
 digChange(DIG,id,'keep',()=>{d.kept=true;d.new=false},'저장했어요',()=>memoUnkeep(d,true));
 setTimeout(()=>{if(X.tool==='memo'&&X.pick.id===id&&digOf(id)?.kept)memoGo(nextNew(id))},reduce.matches?0:280)
}
function memoUnkeep(d,back){
 const now=digOf(d.key)||d;
 digChange(DIG,d.key,'unkeep',()=>{now.kept=false;now.state='';if(back&&X.tool==='memo')X.pick=nook('found',d.key);else if(d.key[0]==='m'){digTake(d.key);X.pick=nook(X.pick.tab,'',X.pick.sub)}},back?'':'저장을 취소했어요')
}
function memoDrop(d){
 const at=digAt(d.key);if(!at)return;
 const home=digLists().find(([,,l])=>l.includes(d))[2],n=home.indexOf(d);
 const here=X.tool==='memo'&&X.pick.id===d.key,rows=at.tab==='found'||at.tab==='installed'&&!at.sub?home:null,row=foldRow(d.key);
 digChange(DIG,d.key,'drop',()=>{
  digTake(d.key);S.dig.bin.unshift({...d,when:'오늘',left:30});
  if(here)X.pick=rows?nook(at.tab,(rows[n]||rows[n-1])?.key||''):nook(at.tab,'',at.sub);
 },'버렸어요',()=>{
  digChange(DIG,d.key,'back',()=>{
   S.dig.bin=S.dig.bin.filter(v=>v.key!==d.key);
   digLists().find(([t,s])=>t===at.tab&&s===at.sub)[2].splice(n,0,d);
   if(X.tool==='memo')X.pick=rows?nook(at.tab,d.key):nook(at.tab,here?d.key:'',at.sub)
  },'');
  openRow(d.key)
 });
 row?.()
}
function memoBack(d){
 const row=foldRow(d.key);
 digChange(DIG,d.key,'back',()=>{S.dig.bin=S.dig.bin.filter(v=>v!==d)},r=>r?.say||'복구했어요');row?.()
}
/* 맡기면 스레드가 생기고, 누른 단추가 그 자리에서 '맡겼어요'로 바뀐 뒤 메모가 '적용한 것'의 목록으로 들어간다 */
function memoGive(d){
 const id=ME.gave=d.key;
 Object.assign(d,{kept:true,new:false,state:'run',is:'하는 중',turn:false});
 setTimeout(()=>{if(ME.gave!==id)return;ME.gave='';if(X.tool!=='memo')return;const moved=X.pick.id===id&&X.pick.tab!=='installed';renderTool();if(moved&&X.pick.tab==='installed')openRow(id)},1500)
}
const memoAsk=d=>digChange(DIG,d.key,'do',()=>memoGive(d),'',null,{to:'task'});
const memoWhen=d=>popup('auto-more','알림',digWhens().map(([label,i])=>option('me-act',label,'',{k:'move',i,id:d.key})).join('')+(d.remind?'<hr>'+option('me-act','알리지 않기','',{k:'unremind',id:d.key}):''));
function memoAct(d,k,i){
 if(k==='keep')memoKeep(d);
 if(k==='unkeep')memoUnkeep(d);
 if(k==='drop')memoDrop(d);
 if(k==='back')memoBack(d);
 if(k==='do')memoAsk(d);
 if(k==='when')memoWhen(d);
 if(k==='front')digChange(DIG,d.key,'front',null,'다시 꺼냈어요');
 if(k==='fold')digChange(DIG,d.key,'fold',()=>{digTake(d.key);S.dig.past[X.pick.tab==='installed'?'installed':'kept'].unshift(d);if(X.pick.id===d.key)X.pick=nook(X.pick.tab)},'지난 자료로 옮겼어요',()=>digChange(DIG,d.key,'front',null,''));
 if(k==='other'){memoGive(d);renderTool()}
 if(['later','remind','unremind','move','unapply','other'].includes(k))digSend(DIG,d,k,i)
}
async function memoSave(){
 const d=digOf(ME.edit?.id),box=q('#memo-text');if(!d||!box||box.disabled)return;
 box.disabled=true;
 if(await digEdit(DIG,d,q('#memo-title').value,box.value)!=null)ME.edit=null;
 box.disabled=false;renderTool()
}
async function memoSay(){
 const box=q('#auto-ask'),text=box?.value.trim(),d=digOf(X.pick?.id);if(!text||!d||box.disabled)return;
 box.disabled=true;
 try{await digPost(d.key,'note',{text});box.value='';d.talk=asList(d.talk).concat({me:text,re:''});d.wait=true;ME.open={id:d.key,k:'talk'};renderTool();DIG.again()}
 catch(e){message(failure(e,'보내지 못했어요. 적은 글은 그대로 있어요'))}
 finally{box.disabled=false;box.focus()}
}
function memoMore(d){
 const rows=digMenu(d,digAt(d.key)?.sub==='past');
 popup('auto-more',d.title,rows.map(([name,ico,k])=>k==='url'?option('me-url',name,ico,{url:d.url}):k==='edit'?option('me-edit',name,ico,{id:d.key}):option('me-act',name,ico,{k,id:d.key})).join('')+'<hr>'+option('me-act','버리기','trash',{k:'drop',id:d.key}))
}
async function memoDo(a,d){
 const it=digOf(d.id||X.pick?.id);
 if(a==='tab')memoShow(nook(d.k));
 if(a==='sub')memoShow(nook(X.pick.tab,'',d.k));
 if(a==='up')memoShow(nook(X.pick.tab,'',X.pick.id?X.pick.sub:''));
 if(a==='act'&&it)memoAct(it,d.k,d.i);
 if(a==='ask'&&it)digMore(DIG,it,+d.i);
 if(a==='more'&&it)memoMore(it);
 if(a==='open'&&it){
  ME.open=digFlip(ME.open,it,d.k);renderTool();
  if(digOpen(ME.open,it)==='talk')digLast(q('.dig-text'),8,reduce.matches);else digReveal(q('.dig-text'),q('.dig-deep'),reduce.matches)
 }
 if(a==='run')digRun(q('.dig-text'),d.k,reduce.matches);
 if(a==='url')window.open(d.url,'_blank','noopener');
 if(a==='find')digSeek(DIG);
 if(a==='edit'&&it){ME.edit={id:it.key,title:it.title||'',text:it.say||''};if(X.pick.id!==it.key)memoShow({key:'memo',id:it.key});renderTool();const t=q('#memo-title');t?.focus();t?.setSelectionRange(t.value.length,t.value.length)}
 if(a==='edit-no'){ME.edit=null;renderTool()}
 if(a==='edit-yes')memoSave()
}
/* 위아래로 넘기고, Enter 로 담고, 지우기 키로 버린다. 처리했으면 true */
function memoKey(e,el){
 const p=X.pick,k=e.key,typing=el?.matches('input,textarea,select');
 if((e.metaKey||e.ctrlKey)&&k.toLowerCase()==='z'&&!typing&&!e.shiftKey){const b=q('#toast:not([hidden]) [data-do=undo]');b?.click();return !!b}
 if(e.metaKey||e.ctrlKey||e.altKey||!p||!S.dig)return false;
 if(k==='Escape'){
  if(typing){el.blur();return true}
  if(ME.edit){ME.edit=null;renderTool();return true}
  if(p.sub||p.id&&p.tab==='kept'){memoShow(nook(p.tab,'',p.id?p.sub:''));return true}
  return false
 }
 if(typing||p.tab==='kept'||p.sub)return false;
 const found=p.tab==='found',rows=S.dig[p.tab],ids=[...rows.map(d=>d.key),...(found?['end']:[])],by=/^(ArrowDown|ArrowRight|j)$/.test(k)?1:/^(ArrowUp|ArrowLeft|k)$/.test(k)?-1:0,d=digOf(p.id);
 if(by&&rows.length){const to=ids[clamp(0,ids.indexOf(p.id)+by,ids.length-1)];if(to!==p.id){X.pick=nook(p.tab,to);renderTool()}q('.dig-row[aria-current],.dig-end .soft')?.focus({preventScroll:true});return true}
 if(!found)return false;
 if(d&&!d.kept&&(k==='Backspace'||k==='Delete')){memoDrop(d);return true}
 if(d&&!d.kept&&k==='Enter'&&(!el?.closest('button')||el.closest('.dig-row,#rail'))){memoKeep(d);return true}
 return false
}
