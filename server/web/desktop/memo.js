/* 메모: 찾아 온 것, 담아 둔 것, 설치한 것. 자료는 GET /dig 한 벌이고, 누르면 화면을 먼저 바꾼 뒤 보낸다.
   X.pick 이 보고 있는 자리다: tab 은 칸, sub 는 지난 것(past)이나 휴지통(bin), id 는 자료("s12" 찾아 온 것, "m34" 메모, "end" 끝) */
const ME={tab:'found',at:'',edit:null,busy:false,asked:false,eye:0,look:0,tried:0,shown:'',lit:'',steps:new Set()};
const TABS=[['found','찾아 온 것'],['kept','담아 둔 것'],['installed','설치한 것']];
const tabsNow=()=>TABS.filter(([k])=>k!=='found'||S.dig?.on!==false);
const homeTab=()=>tabsNow().some(([k])=>k===ME.tab)?ME.tab:tabsNow()[0][0];
const nook=(tab,id='',sub='')=>({key:'memo',tab,sub,id});
const digLists=()=>S.dig?[['found','',S.dig.found],...['kept','installed'].flatMap(k=>[[k,'',S.dig[k]],[k,'past',S.dig.past[k]]]),['kept','bin',S.dig.bin]]:[];
const digAll=()=>digLists().flatMap(([tab,sub,rows])=>rows.map(d=>({tab,sub,d})));
const digAt=id=>digAll().find(v=>v.d.key===id);
const digOf=id=>digAt(id)?.d;
/* 다른 화면에서 온 번호(메모 12, 찾아 온 것 3)와 적어 둔 자리를 지금 있는 자리로 */
function memoPick(p){
 if(!p)return nook(homeTab());
 if(p.tab)return nook(p.tab,p.id,p.sub);
 const id=/^\d+$/.test(p.id)?(p.key==='memo'?'m':'s')+p.id:String(p.id||''),at=digAt(id);
 return at?nook(at.tab,at.sub==='bin'?'':id,at.sub):nook(S.dig?homeTab():'',id)
}
/* 찾아 온 것은 늘 하나가 앞에 나와 있다. 보던 것, 없으면 안 본 첫 것 */
function memoSpot(){
 let p=X.pick;if(!p.tab)p=X.pick=memoPick({key:p.id[0]==='s'?'sug':'memo',id:p.id});
 if(!tabsNow().some(([k])=>k===p.tab))p=X.pick=nook(homeTab());
 if(p.tab==='found'&&!p.sub){
  const rows=S.dig.found,has=id=>id==='end'&&rows.length||rows.some(d=>d.key===id);
  if(!has(p.id))X.pick=p=nook('found',has(ME.at)?ME.at:(rows.find(d=>d.new)||rows[0])?.key||'');
  ME.at=p.id
 }else if(p.id&&!digAt(p.id))X.pick=p=nook(p.tab,'',p.sub);
 ME.tab=p.tab;return p
}
/* 읽는 중, 하는 중, 찾는 중이면 이 화면을 보는 동안 끝날 때까지 다시 받는다 */
function memoWatch(){
 const d=S.dig;if(!d&&Date.now()-ME.tried>3000){ME.tried=Date.now();digAgain()}digLoad();if(!d||ME.eye)return;
 if(ME.asked&&!d.busy&&!ME.busy){ME.asked=false;message(d.last?.fail||'새 자료를 찾아 뒀어요')}
 const now=[...d.found,...d.kept,...d.installed];
 if(!d.busy&&!now.some(v=>v.state==='read'||v.state==='run'||v.wait||asList(v.more).some(q=>q.state==='busy')))return;
 ME.eye=setTimeout(()=>{ME.eye=0;if(X.tool==='memo')digAgain()},3000)
}
const digAgain=()=>reload(digRead.busy,digLoad);
/* 잠깐 스쳐 지나간 것은 본 것이 아니다 */
function memoSee(d){
 clearTimeout(ME.look);if(!d)return;
 ME.look=setTimeout(()=>{
  const now=digOf(d.key);if(X.tool!=='memo'||X.pick?.id!==d.key||!now)return;
  /* 그림이 아직 없으면 본 것도 알려서 이것부터 그리게 한다 */
  if(now.new||!now.pic?.own)post('/dig/'+d.key+'/open',{},8000).catch(()=>{});
  if(now.new){now.new=false;renderTool()}
 },700)
}
function memoGo(id){X.pick=nook('found',id);renderTool()}
const memoShow=(p,mode='push')=>showTool('memo',p,mode);
const nextNew=id=>{const l=S.dig.found,i=l.findIndex(d=>d.key===id);return ([...l.slice(i+1),...l.slice(0,i)].find(d=>!d.kept)||{key:'end'}).key};
async function digPost(id,what,body={}){
 const r=await post('/dig/'+id+'/'+what,body,20000);
 if(r?.ok===false){const e=new Error(r.why||'하지 못했어요');e.plop=true;throw e}
 return r
}
/* 화면을 먼저 바꾸고 보낸다. 못 했으면 받은 그대로 되돌린다. 같은 단추를 두 번 누르면 한 번만 */
async function digDo(id,what,change,done,undo,body){
 const key=id+what,was=structuredClone(S.dig);if(ME.steps.has(key))return;
 ME.steps.add(key);change?.();renderTool();
 try{const r=await digPost(id,what,body);const say=typeof done==='function'?done(r):done;if(say)message(say,undo)}
 catch(e){S.dig=was;renderTool();message(failure(e,'하지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 finally{ME.steps.delete(key);digAgain();memoLoad(true)}
}
function memoKeep(d){
 const id=d.key;
 digDo(id,'keep',()=>{d.kept=true;d.new=false},'담아 뒀어요',()=>memoUnkeep(d,true));
 setTimeout(()=>{if(X.tool==='memo'&&X.pick.id===id&&digOf(id)?.kept)memoGo(nextNew(id))},reduce.matches?0:280)
}
function memoUnkeep(d,back){
 const now=digOf(d.key)||d;
 digDo(d.key,'unkeep',()=>{now.kept=false;now.state='';if(back&&X.tool==='memo')X.pick=nook('found',d.key);else if(d.key[0]==='m'){drop1(d.key);X.pick=nook(X.pick.tab,'',X.pick.sub)}},back?'':'담기를 취소했어요')
}
const drop1=id=>{for(const [,,rows] of digLists()){const i=rows.findIndex(d=>d.key===id);if(i>=0)return rows.splice(i,1)}};
function memoDrop(d){
 const at=digAt(d.key);if(!at)return;
 const home=digLists().find(([,,l])=>l.includes(d))[2],n=home.indexOf(d);
 const here=X.tool==='memo'&&X.pick.id===d.key,rows=at.tab==='found'?home:null,row=foldRow(d.key);
 digDo(d.key,'drop',()=>{
  drop1(d.key);S.dig.bin.unshift({...d,when:'오늘',left:30});
  if(here)X.pick=rows?nook('found',(rows[n]||rows[n-1])?.key||''):nook(at.tab,'',at.sub);
 },'버렸어요',()=>{
  digDo(d.key,'back',()=>{
   S.dig.bin=S.dig.bin.filter(v=>v.key!==d.key);
   digLists().find(([t,s])=>t===at.tab&&s===at.sub)[2].splice(n,0,d);
   if(X.tool==='memo')X.pick=rows?nook('found',d.key):nook(at.tab,here?d.key:'',at.sub)
  },'');
  openRow(d.key)
 });
 row?.()
}
function memoBack(d){
 const row=foldRow(d.key);
 digDo(d.key,'back',()=>{S.dig.bin=S.dig.bin.filter(v=>v!==d)},r=>r?.say||'복구했어요');row?.()
}
/* 맡기면 스레드가 생긴다. 도구를 붙이는 일이었으면 '설치한 것'으로 따라간다 */
async function memoAsk(d){
 const id=d.key;
 await digDo(id,'do',()=>{d.kept=true;d.new=false;d.state='run';d.is='하는 중';d.turn=false},'맡겼어요',null,{to:'task'});
 if(digOf(id)?.state!=='run')return;
 digPut(await jget('/dig').catch(()=>null));
 const n=digOf(id)?.memo||+id.slice(1),it=S.dig.installed.find(v=>v.memo===n);
 if(it&&X.tool==='memo'&&X.pick.id===id)memoShow(nook('installed'))
}
/* 메모에만 있는 것: 알림, 나중에, 되돌리기, 고치기. 예전부터 쓰던 자리로 보낸다 */
const SAID={later:'나중에 다시 꺼낼게요',remind:'내일 알려 드릴게요',unremind:'알림을 취소했어요',unapply:'되돌렸어요',other:'맡겼어요'};
async function memoSend(d,k,i){
 const [what,body]=k==='other'?['apply',{proposal_index:+i}]:k==='remind'?['apply',{to:'remind'}]:k==='move'?['apply',{to:'remind',when:i}]:[k,{}],key=d.key+k;
 if(ME.steps.has(key))return;ME.steps.add(key);
 try{
  const r=await post('/memos/'+d.memo+'/'+what,body,15000);if(r?.ok===false){const e=new Error(r.why||'하지 못했어요');e.plop=true;throw e}
  message(['unapply','move'].includes(k)&&r?.say||SAID[k])
 }catch(e){message(failure(e,'하지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 finally{ME.steps.delete(key);digAgain();memoLoad(true)}
}
const memoWhen=d=>popup('auto-more','알림',[new Date().getHours()<19&&['오늘 저녁','오늘 저녁 7시'],['내일 아침','내일 아침 8시'],['다음 주 월요일','다음 주 월요일 아침 8시']].filter(Boolean).map(([label,i])=>option('me-act',label,'',{k:'move',i,id:d.key})).join('')+(d.remind?'<hr>'+option('me-act','알리지 않기','',{k:'unremind',id:d.key}):''));
function memoAct(d,k,i){
 if(k==='keep')memoKeep(d);
 if(k==='unkeep')memoUnkeep(d);
 if(k==='drop')memoDrop(d);
 if(k==='back')memoBack(d);
 if(k==='do')memoAsk(d);
 if(k==='when')memoWhen(d);
 if(k==='front')digDo(d.key,'front',null,'다시 꺼내 뒀어요');
 if(k==='fold')digDo(d.key,'fold',()=>{drop1(d.key);S.dig.past[X.pick.tab==='installed'?'installed':'kept'].unshift(d);if(X.pick.id===d.key)X.pick=nook(X.pick.tab)},'지난 것으로 넘겼어요',()=>digDo(d.key,'front',null,''));
 if(['later','remind','unremind','move','unapply','other'].includes(k))memoSend(d,k,i)
}
async function memoSave(){
 const d=digOf(ME.edit?.id),box=q('#memo-text');if(!d||!box||box.disabled)return;
 const title=q('#memo-title').value.trim(),text=box.value.trim(),body={};
 if(title&&title!==d.title)body.title=title;if(text!==String(d.say||'').trim())body.text=text;
 if(!Object.keys(body).length){ME.edit=null;renderTool();return}
 box.disabled=true;
 try{await post('/memos/'+d.memo+'/edit',body,15000).then(r=>{if(r?.ok===false)throw Object.assign(new Error(r.why),{plop:true})});if(body.title)d.title=title;if('text' in body)d.say=text;ME.edit=null;message('고쳤어요')}
 catch(e){message(failure(e,'고치지 못했어요. 적은 글은 그대로 있어요'))}
 finally{box.disabled=false;digAgain();memoLoad(true);renderTool()}
}
async function memoSay(){
 const box=q('#auto-ask'),text=box?.value.trim(),d=digOf(X.pick?.id);if(!text||!d||box.disabled)return;
 box.disabled=true;
 try{await digPost(d.key,'note',{text});box.value='';d.talk=asList(d.talk).concat({me:text,re:''});d.wait=true;renderTool();const l=q('.dig-text');l.scrollTo({top:l.scrollHeight,behavior:reduce.matches?'instant':'smooth'});digAgain()}
 catch(e){message(failure(e,'보내지 못했어요. 적은 글은 그대로 있어요'))}
 finally{box.disabled=false;box.focus()}
}
async function memoMoreAsk(d,at){
 const it=asList(d.more)[at];if(!it||it.state==='busy')return;
 it.state='busy';renderTool();
 try{await digPost(d.key,'more',{q:it.q})}catch(e){it.state='';message(failure(e,'알아보지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 digAgain();renderTool()
}
async function memoFind(){
 if(ME.busy||S.dig?.busy)return;ME.busy=true;renderTool();
 try{await post('/suggest/run',{},15000);if(S.dig)S.dig.busy=true;ME.asked=true;message('찾아볼게요. 찾으면 여기에 두어요')}
 catch(e){message(failure(e,'찾지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 ME.busy=false;digAgain();renderTool()
}
function memoMore(d){
 const past=digAt(d.key)?.sub==='past',run=['run','done','fail'].includes(d.state),o=(name,ico,k)=>option('me-act',name,ico,{k,id:d.key});
 popup('auto-more',d.title,(d.url?option('me-url','원본 열기','window',{url:d.url}):'')+(d.state==='read'?'':option('me-edit','고치기','pencil',{id:d.key}))+
  (run||!d.step?'':o(d.remind?'알림 바꾸기':'내일 알려 주기','clock',d.remind?'when':'remind'))+(run?o('맡긴 것 되돌리기','turn','unapply'):'')+
  (past?o('다시 꺼내 두기','turn','front'):o('지난 것으로 넘기기','arch','fold'))+(d.undo?o('담기 취소','back','unkeep'):'')+'<hr>'+o('버리기','trash','drop'))
}
async function memoDo(a,d){
 const it=digOf(d.id||X.pick?.id);
 if(a==='tab')memoShow(nook(d.k));
 if(a==='sub')memoShow(nook(X.pick.tab,'',d.k));
 if(a==='up')memoShow(nook(X.pick.tab,'',X.pick.id?X.pick.sub:''));
 if(a==='act'&&it)memoAct(it,d.k,d.i);
 if(a==='ask'&&it)memoMoreAsk(it,+d.i);
 if(a==='more'&&it)memoMore(it);
 if(a==='url')window.open(d.url,'_blank','noopener');
 if(a==='find')memoFind();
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
  if(p.sub||p.id&&p.tab!=='found'){memoShow(nook(p.tab,'',p.id?p.sub:''));return true}
  return false
 }
 if(typing||p.tab!=='found'||p.sub)return false;
 const ids=[...S.dig.found.map(d=>d.key),'end'],by=/^(ArrowDown|ArrowRight|j)$/.test(k)?1:/^(ArrowUp|ArrowLeft|k)$/.test(k)?-1:0,d=digOf(p.id);
 if(by&&S.dig.found.length){const to=ids[clamp(0,ids.indexOf(p.id)+by,ids.length-1)];if(to!==p.id)memoGo(to);q('.dig-row[aria-current],.dig-end .soft')?.focus({preventScroll:true});return true}
 if(d&&!d.kept&&(k==='Backspace'||k==='Delete')){memoDrop(d);return true}
 if(d&&!d.kept&&k==='Enter'&&(!el?.closest('button')||el.closest('.dig-row,#rail'))){memoKeep(d);return true}
 return false
}
