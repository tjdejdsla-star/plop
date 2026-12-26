/* 메모: 고른 것 하나를 자동화와 같은 한 단으로. 적은 말, plop 의 생각, 다음 걸음이 한 장에 있다 */
const ME={edit:null,old:false,busy:false,asked:false,eye:0,seen:new Set()};
const memoOf=id=>S.memos.find(m=>String(m.id)===String(id));
const newest=rows=>[...rows].sort((a,b)=>(b.fresh?1:0)-(a.fresh?1:0)||b.id-a.id);
const memoSets=()=>{
 const by=f=>newest(S.memos.filter(f));
 return [['plop 의 제안','memo',by(m=>m.state==='out')],['찾아 온 것','sug',asList(S.sugs)],['담아 둠','memo',by(m=>['kept','reading'].includes(m.state))],['적용함','memo',by(m=>m.state==='applied')]].filter(v=>v[2].length)
};
const oldSets=()=>[['보관','memo',newest(S.memos.filter(m=>m.state==='folded'))],['관심 없음','hid',asList(S.sugHid)]].filter(v=>v[2].length);
const memoRows=()=>memoSets().flatMap(([,key,rows])=>rows.map(m=>({key,id:String(m.id)})));
const oldCount=()=>S.memos.filter(m=>m.state==='folded').length+asList(S.sugHid).length;
/* 지우거나 보관하면 바로 아래 것으로 넘어간다 */
const nextOf=(rows,left)=>{const i=rows.findIndex(r=>r.key===X.pick?.key&&r.id===X.pick.id),l=left();return i<0?null:l[Math.min(i,l.length-1)]||null};
/* 읽는 중인 메모와 맡긴 일, 찾는 중인 자료는 이 화면을 보는 동안 끝날 때까지 다시 받는다. 찾아 달라고 했으면 어떻게 됐는지 말한다 */
function memoWatch(){
 if(ME.asked&&!ME.busy&&!S.sugBusy){ME.asked=false;message(S.sugWhy||'새 자료를 찾아 뒀어요')}
 const read=S.memos.some(m=>m.state==='reading'||m.talkWait||m.applied?.st==='run'),find=S.sugBusy;
 if(ME.eye||!read&&!find)return;
 ME.eye=setTimeout(()=>{ME.eye=0;if(X.tool!=='memo')return;if(read)memoAgain();if(find)sugAgain()},3000)
}
function memoList(){
 memoWatch();
 const here=(key,id)=>X.pick?.key===key&&X.pick.id===String(id);
 const row=(key,m)=>itemRow('memo-one',m.title||'메모','',esc(m.title||m.src||'메모'),key!=='memo'?m.why:m.state==='reading'?'읽고 있어요':[m.line,m.gist,m.say,m.src].find(v=>v&&v!==m.title)||'',
  (key==='memo'&&rmSay(m)?`<small>${rmSay(m)}</small>`:'')+(key==='memo'&&(m.applied?.st==='run'||m.state==='reading')?mark('run'):m.fresh&&!ME.seen.has(m.id)?mark('new'):''),{key,id:m.id},here(key,m.id));
 const part=([name,key,rows])=>`<h3>${name}</h3>`+rows.map(m=>row(key,m)).join('');
 return memoSets().map(part).join('')+
  `<div class="after">${option('me-find',S.sugBusy||ME.busy?'찾는 중':'plop 이 찾아 오기','spark')}${oldCount()?option('me-old','보관','arch',{},'',`<small>${oldCount()}</small>`+ic('chev',ME.old?'flip-up':'')):''}</div>`+(ME.old?oldSets().map((v,i)=>i||oldSets().length>1?part(v):v[2].map(m=>row(v[1],m)).join('')).join(''):'')
}
const tell=(name,text,extra='')=>text&&text!=='-'?`<div class="line tell">${name?`<b>${name}</b>`:''}<span class="grow">${esc(text)}</span>${extra}</div>`:'';
const cardOf=rows=>{const r=rows.filter(Boolean);return r.length?card(r):''};
const linkRow=m=>m.url?btn('me-url','원본 열기',`<b>원본</b><span class="grow"></span><span class="truncate">${esc(m.source||m.src||m.url.replace(/^https?:\/\/(www\.)?/,'').split('/')[0])}</span>${ic('window')}`,'line',{url:m.url}):'';
/* 링크의 그림은 원본 줄 위에 얹고, 붙인 사진과 파일은 따로 늘어놓는다. 누르면 새 창에서 크게 본다 */
const coverRow=m=>{const f=asList(m.files).find(v=>v.cover);return f&&m.url?btn('me-url','원본 열기',`<img alt="" src="${esc(f.url)}">`,'cover',{url:m.url}):''};
const withFiles=m=>{
 const mine=asList(m.files).filter(f=>!f.cover),pics=mine.filter(f=>f.view==='image'),rest=mine.filter(f=>f.view!=='image');
 return (pics.length?`<div class="shots">${pics.map(f=>btn('me-url',f.name||'사진',`<img alt="${esc(f.name||'사진')}" loading="lazy" src="${esc(f.url)}?small=1">`,'',{url:f.url})).join('')}</div>`:'')+
  cardOf(rest.map(f=>btn('me-url',(f.name||'파일')+' 열기',`${ic('doc')}<span class="grow truncate">${esc(f.name||'파일')}</span>${ic('window')}`,'line',{url:f.url})))
};
const memoActs=m=>{
 if(m.state==='folded')return textBtn('me-act','다시 담기','primary',{k:'unfold'});
 if(m.state==='applied')return m.applied?.tid?textBtn('thread','스레드 열기','primary',{id:m.applied.tid}):'';
 if(m.state==='reading'||!m.step)return '';
 const later=m.remind?'':textBtn('me-act','내일 알려 주기',m.who==='mine'?'primary':'soft',{k:'remind'});
 return later+(m.who==='mine'?'':textBtn('me-act',m.act||'지금 하기','primary',{k:'apply'}))
};
function memoDoc(){
 const {key,id}=X.pick||{};if(!id)return blank('memo');
 if(key==='sug'||key==='hid')return foundDoc(asList(key==='sug'?S.sugs:S.sugHid).find(v=>String(v.id)===id),key);
 const m=memoOf(id);if(!m)return empty('지운 메모예요');
 if(ME.edit?.id===id)return `<div class="doc">${docHead('메모 고치기')}<div class="card write"><input id="memo-title" data-id="${id}" maxlength="100" aria-label="제목" autocomplete="off" value="${esc(ME.edit.title)}"><textarea id="memo-text" data-id="${id}" rows="5" maxlength="2000" aria-label="${m.url?'함께 적은 말':'메모'}" placeholder="${m.url?'함께 적은 말':'메모'}">${esc(ME.edit.text)}</textarea><div class="acts">${textBtn('me-edit-no','취소','soft')}${textBtn('me-edit-yes','저장','primary')}</div></div></div>`;
 const same=v=>String(v||'').replace(/[\s.]/g,''),said=m.say&&same(m.say)!==same(m.title)?m.say:'';
 const kin=m.group?newest(S.memos.filter(v=>v.group===m.group&&v!==m&&!['folded','deleted'].includes(v.state))):[];
 const talk=asList(m.talk),log=easy()?[]:asList(m.log).map(l=>(l.t||'').match(/^다시 봤어요\. *(.+)/)?.[1]).filter(Boolean).slice(-5);
 const state=m.state==='applied'?m.applied?.to==='remind'?'때가 되면 알려 드려요':m.applied?.to==='mine'?'직접 하기로 했어요':m.applied?.st==='run'?'하는 중':'끝남':'';
 return `<div class="doc">${docHead(m.title||m.src||'메모',memoActs(m)+icon('me-more','더 보기','more'))}
  ${said?`<p class="note">${esc(said)}</p>`:''}
  ${cardOf([coverRow(m),m.p?line('프로젝트',esc(m.p)):'',state?line('적용함',state):'',m.remind&&m.state!=='applied'?`<div class="line"><b>알림</b><span class="grow"></span><span>${esc(rmSay(m).replace(/ 알림$/,''))}</span>${textBtn('me-act','바꾸기','soft',{k:'when'})}</div>`:'',linkRow(m)])}${withFiles(m)}
  <h3>plop 의 생각</h3>${m.state==='reading'?card([`<div class="line">${mark('run')}<span class="grow">읽고 있어요</span></div>`]):cardOf([tell('',m.state==='out'?m.ask:''),tell('',m.gist||m.line),tell('쓸 곳',/^(아직 없어요|None yet)$/.test(m.where)?'':m.where),tell('드는 품',m.cost),tell('걸리는 것',m.block),tell('해 본다면',m.step)])||'<p class="note">적어 두기만 했어요</p>'}
  ${m.other?.length&&m.state!=='applied'?`<h3>다른 곳에 쓴다면</h3>`+card(m.other.map((o,i)=>tell(esc(o.p),o.idea,textBtn('me-act','이걸로','soft',{k:'other',i})))):''}
  ${kin.length?`<h3>함께 모은 것</h3>`+card(kin.map(v=>btn('memo-one',(v.title||'메모')+' 열기',`<span class="grow truncate">${esc(v.title||v.src)}</span>${ic('fwd')}`,'line',{key:'memo',id:v.id}))):''}
  ${log.length?`<h3>다시 본 기록</h3>`+card(log.map(t=>tell('',t))):''}
  ${talk.length?`<h3>덧붙인 말</h3><div class="chatty" aria-live="polite">${talk.map((t,i)=>`<p class="mine">${esc(t.me)}</p>${t.re?`<p class="back">${esc(t.re)}</p>`:i===talk.length-1&&m.talkWait?`<p class="back wait">${mark('run')}다시 보고 있어요</p>`:''}`).join('')}</div>`:''}</div>
  ${m.state==='reading'?'':askBar('생각 덧붙이기','생각 덧붙이기')}`
}
function foundDoc(m,key){
 if(!m)return empty('지나간 제안이에요');
 const acts=key==='hid'?textBtn('me-sug','되돌리기','primary',{k:'unhide'}):textBtn('me-sug','관심 없음','soft',{k:'hide'})+textBtn('me-sug','담기','primary',{k:'keep'});
 return `<div class="doc">${docHead(m.title,acts)}${cardOf([m.p?line('프로젝트',esc(m.p)):'',linkRow(m)])}
  <h3>plop 의 생각</h3>${cardOf([tell('',m.why),tell('해 본다면',m.apply)])}</div>`
}
const seeMemo=()=>{
 const {key,id}=X.pick;ME.edit=null;const m=key==='memo'&&memoOf(id);
 if(m?.fresh){m.fresh=false;ME.seen.add(m.id);post('/memos/'+id+'/seen',undefined,8000).catch(()=>{})}
};
const memoAgain=()=>reload(memoRead.busy,memoLoad),sugAgain=()=>reload(sugRead.busy,sugLoad);
const memoPost=(m,what,body={})=>post('/memos/'+m.id+'/'+what,body,15000).then(r=>{if(r?.ok===false){const e=new Error(r.why||'하지 못했어요');e.plop=true;throw e}memoAgain();return r});
const DONE={apply:'맡겼어요',other:'맡겼어요',remind:'내일 알려 드릴게요',later:'나중에 다시 꺼낼게요',fold:'보관했어요',unfold:'다시 담았어요',unapply:'되돌렸어요',unremind:'알림을 취소했어요',delete:'지웠어요'};
/* 앞의 것을 보내는 동안 누른 것도 버리지 않고 이어서 한다. 같은 것을 두 번 누르면 한 번만 */
let memoLine=Promise.resolve();const memoNow=new Set();
/* 알리기는 한 번 누르면 내일 아침이다. 다른 때와 그만두기는 걸어 둔 알림의 '바꾸기' 안에 있다 */
const memoWhen=()=>popup('auto-more','알림',[new Date().getHours()<19&&['오늘 저녁','오늘 저녁 7시'],['내일 아침','내일 아침 8시'],['다음 주 월요일','다음 주 월요일 아침 8시']].filter(Boolean).map(([label,i])=>option('me-act',label,'',{k:'move',i})).join('')+'<hr>'+option('me-act','알리지 않기','',{k:'unremind'}));
function memoStep(k,i){
 if(k==='when')return memoWhen();
 const id=X.pick?.id,key=id+' '+k;if(!id||memoNow.has(key))return;
 memoNow.add(key);return memoLine=memoLine.then(()=>memoSend(id,k,i)).catch(()=>{}).finally(()=>memoNow.delete(key))
}
async function memoSend(id,k,i){
 const m=memoOf(id);if(!m)return;
 const rows=memoRows(),was={state:m.state,applied:m.applied,remind:m.remind},at=S.memos.indexOf(m),step=m.step||m.title;
 const [what,body]=k==='other'?['apply',{proposal_index:i}]:k==='remind'?['apply',{to:'remind'}]:k==='move'?['apply',{to:'remind',when:i}]:k==='apply'?['apply',{to:'task'}]:[k,{}];
 if(k==='remind'){m.state='kept';m.remind={line:step,day:dKey(dAdd(TODAY(),1)),sched:-1}}
 if(k==='apply'||k==='other'){m.state='applied';m.applied={st:'run',thread:step,tid:null,to:''}}
 if(['later','unfold','unapply'].includes(k)){m.state='kept';if(k==='unapply')m.applied=null}
 if(k==='unremind')m.remind=null;if(k==='fold')m.state='folded';if(k==='delete')S.memos.splice(at,1);
 const sent=memoPost(m,what,body);
 if(k==='fold'||k==='delete')showTool('memo',nextOf(rows,memoRows),'pop');else renderTool();
 try{
  const r=await sent;if(k==='move'&&r?.item)m.remind=r.item.remind;
  message(['unapply','move'].includes(k)&&r?.say||DONE[k],k==='fold'||k==='delete'?()=>memoPost(m,k==='fold'?'unfold':'undelete').then(()=>{if(!memoOf(m.id))S.memos.splice(at,0,m);Object.assign(m,was);showTool('memo',{key:'memo',id:m.id},'pop')}):null)
 }catch(e){Object.assign(m,was);if(!memoOf(m.id))S.memos.splice(at,0,m);message(failure(e,'하지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 renderTool()
}
async function foundAct(k){
 const id=X.pick?.id,from=k==='unhide'?S.sugHid:S.sugs,m=asList(from).find(v=>String(v.id)===id);if(!m)return;
 const at=from.indexOf(m),rows=memoRows();from.splice(at,1);if(k==='hide')S.sugHid.unshift(m);if(k==='unhide')S.sugs.unshift(m);
 const sent=post('/suggest/'+id+'/'+k,{},15000);
 showTool('memo',k==='unhide'?{key:'sug',id}:nextOf(rows,memoRows),'pop');
 const undo=()=>post('/suggest/'+id+'/unhide',{},15000).then(()=>{S.sugHid=S.sugHid.filter(v=>v!==m);if(!S.sugs.includes(m))S.sugs.splice(at,0,m);showTool('memo',{key:'sug',id},'pop');sugAgain()});
 try{await sent;message(k==='keep'?'메모에 담았어요':k==='hide'?'덜 찾아올게요':'되돌렸어요',k==='hide'?undo:null)}
 catch(e){S.sugHid=S.sugHid.filter(v=>v!==m);S.sugs=S.sugs.filter(v=>v!==m);from.splice(at,0,m);message(failure(e,'하지 못했어요. 잠시 뒤에 다시 해 주세요'))}
 sugAgain();memoAgain();renderTool()
}
async function memoSave(){
 const m=memoOf(ME.edit?.id),box=q('#memo-text');if(!m||!box||box.disabled)return;
 const title=q('#memo-title').value.trim(),text=box.value.trim(),body={};
 if(title&&title!==m.title)body.title=title;if(text!==String(m.say||'').trim())body.text=text;
 if(!Object.keys(body).length){ME.edit=null;renderTool();return}
 box.disabled=true;
 try{await memoPost(m,'edit',body);if(body.title)m.title=title;if('text' in body)m.say=text;ME.edit=null;message('고쳤어요')}
 catch(e){message(failure(e,'고치지 못했어요. 적은 글은 그대로 있어요'))}
 finally{box.disabled=false;renderTool()}
}
async function memoSay(){
 const box=q('#auto-ask'),text=box?.value.trim(),m=memoOf(X.pick?.id);if(!text||!m||box.disabled)return;
 box.disabled=true;
 try{await memoPost(m,'note',{text});box.value='';m.talk=asList(m.talk).concat({me:text,re:''});m.talkWait=true;renderTool();const l=q('#library');l.scrollTop=l.scrollHeight}
 catch(e){message(failure(e,'보내지 못했어요. 적은 글은 그대로 있어요'))}
 finally{box.disabled=false;box.focus()}
}
function memoMore(){
 const m=memoOf(X.pick?.id);if(!m)return;
 popup('auto-more',m.title||'메모',(m.state==='out'?option('me-act','나중에','clock',{k:'later'}):'')+(m.state==='applied'?option('me-act','적용 되돌리기','turn',{k:'unapply'}):'')+
  (m.state==='reading'?'':option('me-edit','고치기','pencil'))+(m.state==='folded'?'':option('me-act','보관','arch',{k:'fold'}))+option('me-act','지우기','trash',{k:'delete'}))
}
async function memoDo(a,d){
 if(a==='act')memoStep(d.k,d.k==='move'?d.i:+d.i);
 if(a==='sug')foundAct(d.k);
 if(a==='more')memoMore();
 if(a==='url')window.open(d.url,'_blank','noopener');
 if(a==='edit'){const m=memoOf(X.pick.id);ME.edit={id:String(m.id),title:m.title||'',text:m.say||''};renderTool();const t=q('#memo-title');t.focus();t.setSelectionRange(t.value.length,t.value.length)}
 if(a==='edit-no'){ME.edit=null;renderTool()}
 if(a==='edit-yes')memoSave();
 if(a==='old'){ME.old=!ME.old;renderTool();q('[data-do=me-old]')?.scrollIntoView({block:'nearest'})}
 if(a==='find'){
  if(ME.busy||S.sugBusy)return;ME.busy=true;renderTool();
  try{await post('/suggest/run',{},15000);S.sugBusy=ME.asked=true;message('찾아볼게요. 찾으면 여기에 두어요')}catch(e){message(failure(e,'찾지 못했어요. 잠시 뒤에 다시 해 주세요'))}
  ME.busy=false;sugAgain();renderTool()
 }
}
