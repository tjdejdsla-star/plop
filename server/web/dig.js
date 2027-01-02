/* 메모의 자료 한 벌(GET /dig)을 찾고 바꾸는 셈. 넓은 화면(desktop/memo.js)과 좁은 화면(dig-narrow.js)이 함께 쓴다.
   자료의 이름은 "s12"(찾아온 것)나 "m34"(메모)다. 화면마다 다른 것은 ui 로 받는다: draw 다시 그리기, say 알림 한 줄, why 못 한 까닭, again 다시 받기 */
const digLists=()=>S.dig?[['found','',S.dig.found],...['kept','installed'].flatMap(k=>[[k,'',S.dig[k]],[k,'past',S.dig.past[k]]]),['kept','bin',S.dig.bin]]:[];
const digAll=()=>digLists().flatMap(([tab,sub,rows])=>rows.map(d=>({tab,sub,d})));
const digAt=id=>digAll().find(v=>v.d.key===id);
/* 이미 정한 찾아온 것은 간 칸에서 연다 */
const digHome=id=>{ const at=digAt(id), to='m'+at?.d.memo; return at?.tab==='found'&&at.d.kept&&digAt(to)?to:id; };
const digOf=id=>digAt(id)?.d;
const digTake=id=>{ for(const [,,rows] of digLists()){ const i=rows.findIndex(d=>d.key===id); if(i>=0) return rows.splice(i,1); } };
/* 먼저 찾아오기를 끄면 '찾아온 것' 칸이 없다 */
const DIG_TABS=[['found','찾아온 것'],['kept','저장한 것'],['installed','적용한 것']];
const digTabs=()=>DIG_TABS.filter(([k])=>k!=='found'||S.dig?.on!==false);
const digTab=k=>DIG_TABS.find(t=>t[0]===k)[1];
const digDraws=()=>S.dig?.art!=='none';
// 그림 사용과 보는 방식은 별개다. 바꾼 기기에만 남기고 메모나 그림을 새로 만들지 않는다.
let digKeptLayout='';
try{digKeptLayout=localStorage.getItem('plop.dig.keptLayout')||''}catch{}
const digKeptGrid=()=>digKeptLayout==='cards'||(digKeptLayout!=='list'&&digDraws());
function digSwitchKept(){
  digKeptLayout=digKeptGrid()?'list':'cards';
  try{localStorage.setItem('plop.dig.keptLayout',digKeptLayout)}catch{}
}
const digKeptLabel=()=>digKeptGrid()?'목록으로 보기':'카드로 보기';
const digKeptIcon=()=>`<svg aria-hidden="true" class="gi" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linejoin="round" stroke-linecap="round">${digKeptGrid()?'<path d="M8 5h13M8 12h13M8 19h13M3 5h.35M3 12h.35M3 19h.35"/>':'<rect x="3" y="3" width="7" height="7" rx="1.7"/><rect x="14" y="3" width="7" height="7" rx="1.7"/><rect x="3" y="14" width="7" height="7" rx="1.7"/><rect x="14" y="14" width="7" height="7" rx="1.7"/>'}</svg>`;
const digKeptHasItems=()=>S.dig?.kept?.length||S.dig?.past?.kept?.length;
const digPicOf=(d,dark)=>!digDraws()?'':API+(d.pic?dark?d.pic.d:d.pic.l:`/dig/pic/end-${S.dig?.art||'solid'}-${dark?'d':'l'}`);
const digWorked=d=>['run','done','fail'].includes(d.state);
/* 찾아온 것에는 아직 정하지 않은 것만 남는다. 저장하거나 맡긴 것은 제 칸으로 가고, 보고 있던 하나(stay)만 다른 것으로 넘어갈 때까지 그대로 있다 */
const digLeft=(stay='')=>(S.dig?.found||[]).filter(d=>!d.kept||d.key===stay);
const digNext=id=>{ const l=S.dig.found, i=l.findIndex(d=>d.key===id); return [...l.slice(i+1),...l.slice(0,i)].find(d=>!d.kept)?.key||''; };
/* 방금 보던 자리에서 정한 것인가. 보내지 못해 되돌아왔으면 아니다 */
const digStay=(d,stay)=>!!d&&d.key===stay&&(d.key[0]==='s'?!!d.kept:digWorked(d));
const digWent=d=>['done','fail'].includes(d.state)?digNote(d):(digWorked(d)?'적용한':'저장한')+' 것으로 옮겼어요';
const DIG_CHECK='<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5.500 12.500l4.200 4.200 8.800-9.400"/></svg>';

/* 자료의 글 */
const digSame=(a,b)=>String(a||'').replace(/[\s.]/g,'')===String(b||'').replace(/[\s.]/g,'');
const digSaid=d=>d.say&&!digSame(d.say,d.title)?d.say:'';
const digAsked=d=>d.turn&&!digSame(d.ask,d.why)?d.ask:'';
const digKin=d=>d.group?S.dig.kept.filter(v=>v.group===d.group&&v!==d):[];
const digLog=d=>(d.log||[]).map(l=>(l.text||'').match(/^다시 봤어요\. *(.+)/)?.[1]).filter(Boolean).slice(-5);
const digSmall=(d,past)=>d.state==='read'?'읽고 있어요':d.turn?'답해 주세요':d.state==='remind'?rmSay({remind:d.remind}):past?d.when:'';
/* 제목 아래 한 문장. 자세히에는 여기 적은 말을 빼고 둔다 */
// 같은 자료를 목록과 넓은 화면에서도 같은 말로 표시한다. 원문은 그대로 둔다.
const digKinds=new Map([
  ['영상',['영상','video']],['video',['영상','video']],['도구',['도구','grid']],['app',['도구','grid']],['tool',['도구','grid']],
  ['소식',['소식','news']],['news',['소식','news']],['글',['글','doc']],['article',['글','doc']]
]);
function digReadingData(d){
  const [kind,symbol]=digKinds.get(d.kind)||['자료','note'];
  const clean=s=>typeof s==='string'?s.trim().replace(/\s+/g,' '):'';
  const seen=[];
  const take=raw=>{
    const s=clean(raw); if(!s||seen.some(v=>digSame(v,s)))return '';
    seen.push(s);return s;
  };
  const main=clean(digAsked(d))||clean(d.one)||clean(d.sum);
  const title=take(d.title)||take(main)||take(d.why)||take(d.name)||'제목 없는 메모';
  const lead=take(main)||take(d.sum);
  take(d.result);
  const why=take(d.why),facts=[];
  if(!why&&Array.isArray(d.points))for(const row of d.points){
    const value=take(row?.d); if(!value)continue;
    const t=clean(row?.t);
    facts.push({t:digSame(t,value)?'':t,d:value});
    if(facts.length===2)break;
  }
  const host=raw=>{try{const u=new URL(raw);if(/^https?:$/.test(u.protocol))return u.hostname}catch(_){}return ''};
  const source=clean(d.src);
  const from=(source.includes('://')?host(source):source)||host(d.url);
  const date=['오늘','어제'].includes(d.day)?d.day:clean(d.when)||clean(d.day);
  return {title,lead,why,facts,kind,symbol,date,source:digSame(from,title)||digSame(from,kind)?'':from};
}
function digKindIcon(symbol){
  const icon=symbol==='video'?'<svg viewBox="0 0 24 24" class="gi" aria-hidden="true"><rect x="2" y="5" width="20" height="14" rx="3"/><path d="m10 9 5 3-5 3z"/></svg>'
    :symbol==='news'?'<svg viewBox="0 0 24 24" class="gi" aria-hidden="true"><path d="M4 5h14v13a2 2 0 0 0 4 0V9h-4M4 5v13a2 2 0 0 0 2 2h14M8 9h6m-6 4h6m-6 3h4"/></svg>':ic(symbol);
  return `<span class="dg-kind" aria-hidden="true">${icon}</span>`;
}
// 메모 목록과 탭에 같은 표시를 두 번 띄우지 않는다.
function digTabSignal(key,current){
  const rows=S.dig?.[key]||[];
  if(key==='found')return rows.filter(d=>d.new&&!d.kept).length||'';
  if(key===current)return '';
  if(rows.some(d=>d.turn))return 'me';
  return key==='installed'&&rows.some(d=>d.state==='run'||d.state==='read')?'run':'';
}
function digTileLine(d,past){
  if(d.turn)return d.ask&&!digSame(d.ask,d.title)?d.ask:'';
  return d.state==='read'?'':digSmall(d,past);
}
function digSavedLine(d,past){
  if(d.turn)return d.ask||digSaid(d);
  const note=d.state!=='read'&&digSmall(d,past);
  if(note)return note;
  return [digSaid(d),d.one,d.sum,d.name,d.day].find(v=>typeof v==='string'&&v.trim()&&!digSame(v,d.title))||'';
}
// 저장·적용·지난 자료의 목록은 상태와 관계없이 같은 두 줄과 표시 자리를 쓴다.
function digListText(d,saved,past=false){
  const title=(!saved&&d.tool)||d.title||'메모';
  const line=saved?digSavedLine(d,past):(!d.turn&&d.state!=='run'&&d.state!=='read'&&d.used);
  const note=line&&!digSame(line,title)?String(line).trim().replace(/\s+/g,' '):'';
  return {title,note};
}
function digByline({kind,symbol,source,date}){
  return `<div class="dg-by">${digKindIcon(symbol)}<div class="dg-credit"><b>${esc(source||kind)}</b>${source?`<small>${esc(kind)}</small>`:''}</div>${date?`<span class="dg-date">${esc(date)}</span>`:''}</div>`;
}
const digReadingOf=d=>!digDraws()&&d.key?.startsWith('s')?digReadingData(d):null;
// 가운데점으로 잇는 짧은 낱말은 한 덩어리로 줄을 바꾼다. 복사한 글에는 문자를 더하지 않는다.
const digTitleHTML=title=>String(title||'').split(/(\s+)/).map(word=>word.includes('·')&&word.length<=7?`<span class="dig-phrase">${esc(word)}</span>`:esc(word)).join('');
const digLead=d=>d.state==='read'?'읽고 정리하면 여기에 보여 드릴게요':digAsked(d)||d.one?.trim()||d.sum||'';
const digFull=d=>{
 const title=digReadingOf(d)?.title;
 return [d.sum,d.why].filter((t,i,all)=>t&&![title,digLead(d),d.result,...all.slice(0,i)].some(v=>digSame(v,t)));
};
/* 펼친 것이 아래로 넘치면 그 앞까지 올려, 누른 자리에서 바로 이어 읽는다 */
const digReveal=(box,deep,still)=>{if(!box||!deep||!deep.offsetHeight)return;const b=box.getBoundingClientRect(),r=deep.getBoundingClientRect(),by=Math.min(r.bottom-b.bottom+24,r.top-b.top-56);if(by>0)box.scrollBy({top:by,behavior:still?'instant':'smooth'})};
/* 버튼 곁의 한 줄: 맡기면 무엇을 받는지, 맡겼으면 어디까지 됐는지 */
const digNote=d=>digWorked(d)||d.state==='read'?d.is:d.act?d.gets?'맡기면 '+d.gets.replace(/[.\s]+$/,''):d.step:'';
/* '자세히'와 '나눈 대화'는 한 줄의 버튼으로 하나씩만 편다. 평소에는 접혀 있고, 말을 보내면 나눈 대화가 펴진다. at 은 화면마다 하나씩 갖는 펴 둔 자리 */
const digOpen=(at,d)=>at?.id===d.key?at.k:'';
const digFlip=(at,d,k)=>({id:d.key,k:digOpen(at,d)===k?'':k});
/* 기다리는 모양(wait)과 바탕이 된 곳을 여는 버튼(link)만 화면마다 다르다 */
function digChat(d,wait,link){
  const l=d.talk||[], src=t=>(t.from||[]).filter(f=>/^https?:/.test(f.url)).map(f=>link(f.name,f.url)).join('');
  return `<div class="dig-chat" aria-live="polite">${l.map((t,i)=>`<p class="dig-me">${esc(t.me)}</p>${t.re?`<div class="dig-re"><p>${esc(t.re)}</p>${src(t)?`<div class="dig-from">${src(t)}</div>`:''}</div>`:i===l.length-1&&d.wait?`<p class="dig-re dig-wait" role="status">${wait}<span>${d.stuck?'곧 다시 찾아볼게요':'찾아보고 있어요'}</span></p>`:''}`).join('')}</div>`;
}
/* 마지막 물음이 위에 오게, 다만 글의 끝까지만 간다 */
function digLast(box,pad,still){
  const me=[...box?.querySelectorAll('.dig-me')||[]].pop(); if(!me) return;
  const bar=box.querySelector('.dig-links,.dg-links')?.offsetHeight||0;   // 펴는 버튼의 줄은 위에 붙어 남는다
  const top=box.scrollTop+me.getBoundingClientRect().top-box.getBoundingClientRect().top-pad-bar;
  box.scrollTo({top:Math.max(0,Math.min(top,box.scrollHeight-box.clientHeight)),behavior:still?'instant':'smooth'}); return me;
}
/* 다시 그린 뒤: 내가 보냈거나, 보고 있던 물음에 답이 왔으면 거기로 가고 새 말이 떠오른다. 다른 곳을 읽고 있으면 그대로 둔다. was 는 앞서 본 말 */
function digFollow(box,d,was,pad,still){
  const n=d?.talk?.length||0, re=!!d?.talk?.[n-1]?.re, now=d?[d.key,n,+re].join():'';
  if(!box||!d||!was||was===now||was.split(',')[0]!==d.key) return now;
  const me=[...box.querySelectorAll('.dig-me')].pop(), at=me&&me.getBoundingClientRect().top-box.getBoundingClientRect().top;
  if(!me||re&&(at<-me.offsetHeight||at>box.clientHeight)) return now;
  // 새로 보낸 말은 보낼 때의 움직임만 쓰고, 답이 올 때는 목록이 따라간다.
  digLast(box,pad,still||!re);
  if(!still&&re) me.nextElementSibling?.animate([{opacity:0,transform:'translateY(10px) scale(.94)'},{opacity:1,transform:'none'}],{duration:340,easing:'cubic-bezier(.2,.8,.2,1)'});
  return now;
}
/* 위로, 아래로: 글이 자리보다 한참 길 때만, 갈 데가 남은 쪽만 나온다 */
function digEdge(box,host){
  if(!box||!host) return;
  const max=box.scrollHeight-box.clientHeight, y=box.scrollTop;
  host.classList.toggle('is-up',max>100&&y>60); host.classList.toggle('is-down',max>100&&max-y>60);
}
/* 스크롤하거나, 창이나 글의 크기가 바뀌면 다시 본다. 보고 있는 글 칸은 하나라 앞의 것은 놓는다 */
let digSize;
function digEdges(box,host,also){
  digSize?.disconnect(); if(!box) return;
  const see=()=>{ also?.(); digEdge(box,host); };
  see(); box.onscroll=see; digSize=new ResizeObserver(see); [box,...box.children].forEach(e=>digSize.observe(e));
}
const digEnds=make=>`<div class="dig-ends">${make('up','맨 위로')}${make('down','맨 아래로')}</div>`;
const digRun=(box,k,still)=>box?.scrollTo({top:k==='up'?0:box.scrollHeight,behavior:still?'instant':'smooth'});
function digTally(){
  const l=S.dig.found, kept=l.filter(d=>d.kept&&!digWorked(d)).length, gave=l.filter(d=>d.kept&&digWorked(d)).length, left=l.filter(d=>d.new).length, gone=S.dig.bin.filter(d=>d.when==='오늘'||d.day==='오늘').length;
  return left?`아직 안 본 것이 ${left}개 있어요`:[kept&&`저장 ${kept}`,gave&&`맡김 ${gave}`,gone&&`버림 ${gone}`].filter(Boolean).join(' · ')||'또 찾아 둘게요';
}

async function digPost(id,what,body={}){
  const r=await post('/dig/'+id+'/'+what,body,20000);
  if(r?.ok===false) throw digNo(r.why);
  return r;
}
const digNo=why=>Object.assign(new Error(why||'하지 못했어요'),{plop:true});
/* 화면을 먼저 바꾸고 보낸다. 못 했으면 받은 그대로 되돌린다. 같은 단추를 두 번 누르면 한 번만 */
const digSteps=new Set();
async function digChange(ui,id,what,change,done,undo,body){
  const key=id+what, was=structuredClone(S.dig); if(digSteps.has(key)) return;
  digSteps.add(key); change?.(); ui.draw();
  try{ const r=await digPost(id,what,body), say=typeof done==='function'?done(r):done; if(say) ui.say(say,undo); }
  catch(e){ S.dig=was; ui.draw(); ui.say(ui.why(e,'하지 못했어요. 잠시 뒤에 다시 해 주세요')); }
  finally{ digSteps.delete(key); ui.again(); memoLoad(true); }
}
/* 메모에만 있는 것: 알림, 나중에, 되돌리기. 예전부터 쓰던 자리로 보낸다 */
const DIG_SAID={later:'나중에 다시 꺼낼게요',remind:'내일 알려 드릴게요',unremind:'알림을 취소했어요',unapply:'되돌렸어요'};
async function digSend(ui,d,k,i){
  const [what,body]=k==='other'?['apply',{proposal_index:+i}]:k==='remind'?['apply',{to:'remind'}]:k==='move'?['apply',{to:'remind',when:i}]:[k,{}], key=d.key+k;
  if(digSteps.has(key)) return; digSteps.add(key);
  try{
    const r=await post('/memos/'+d.memo+'/'+what,body,15000); if(r?.ok===false) throw digNo(r.why);
    const say=['unapply','move'].includes(k)&&r?.say||DIG_SAID[k]; if(say) ui.say(say);
  }catch(e){ ui.say(ui.why(e,'하지 못했어요. 잠시 뒤에 다시 해 주세요')); }
  finally{ digSteps.delete(key); ui.again(); memoLoad(true); }
}
const digWhens=()=>[new Date().getHours()<19&&['오늘 저녁','오늘 저녁 7시'],['내일 아침','내일 아침 8시'],['다음 주 월요일','다음 주 월요일 아침 8시']].filter(Boolean);
/* 고친 것이 있으면 true, 고칠 것이 없으면 false, 못 했으면 null */
async function digEdit(ui,d,title,text){
  const body={}; title=title.trim(); text=text.trim();
  if(title&&title!==d.title) body.title=title; if(text!==String(d.say||'').trim()) body.text=text;
  if(!Object.keys(body).length) return false;
  try{ const r=await post('/memos/'+d.memo+'/edit',body,15000); if(r?.ok===false) throw digNo(r.why); }
  catch(e){ ui.say(ui.why(e,'고치지 못했어요. 적은 글은 그대로 있어요')); return null; }
  finally{ ui.again(); memoLoad(true); }
  if(body.title) d.title=title; if('text' in body) d.say=text;
  ui.say('고쳤어요'); return true;
}
async function digMore(ui,d,at){
  const it=(d.more||[])[at]; if(!it||it.state==='busy') return;
  it.state='busy'; ui.draw();
  try{ await digPost(d.key,'more',{q:it.q}); }catch(e){ it.state=''; ui.say(ui.why(e,'알아보지 못했어요. 잠시 뒤에 다시 해 주세요')); }
  ui.again(); ui.draw();
}
/* 새로 찾기. 끝나면 end 에 어떻게 됐는지 적는다: got 찾음, none 찾은 것이 없음, fail 찾지 못함.
   찾은 것은 그림이 멈추고(land) 몇 개인지 말한 뒤(tell)에 나온다. 그동안(hold) 자료는 그대로 둔다 */
const digFind={busy:false,asked:false,end:null,hold:false,hunt:null,now:()=>digFind.busy||!!S.dig?.busy};
// 결과를 확인할 때까지 보이던 그림을 유지해야 다른 폭의 화면이 먼저 정리하지 않는다.
const digMood=()=>digFind.now()||digFind.asked?'run':digFind.end?.k||'';
async function digSeek(ui){
  if(digFind.now()||digFind.hold) return; digStopHunt(); digFind.busy=true; digFind.end=null; ui.draw();
  try{ await post('/suggest/run',{},15000); if(S.dig) S.dig.busy=true; digFind.asked=true; if(!digHuntSeen()) ui.say('찾고 있어요. 찾으면 여기에 보여 드릴게요'); }
  catch(e){ digFound(ui,{k:'fail',why:ui.why(e,'잠시 뒤에 다시 해 주세요')}); }
  digFind.busy=false; ui.again(); ui.draw();
}
const digHuntSeen=()=>{ const e=digFind.hunt?.el||doc.querySelector('[data-hunt].dig-plain:not([hidden])'); return !!e?.isConnected&&!doc.hidden&&(e.checkVisibility?.({visibilityProperty:true})??true); };
function digFound(ui,end){
  if(!digHuntSeen()) return ui.say(end.k==='got'?`새 자료 ${end.n}개를 찾았어요`:end.k==='none'?'새로 찾은 것이 없어요':end.why);
  digFind.end=end; if(end.k!=='got') return;
  const land=ui.still()||!digDraws()?0:HUNT.land; digFind.hold=true;
  setTimeout(()=>{ end.said=true; ui.draw(); },land);
  setTimeout(()=>{ digFind.hold=false; digFind.end=null; ui.reveal(); },land+HUNT.tell);
}
/* 끝난 뒤 받은 자료(last)로 어떻게 됐는지 가른다 */
function digEnd(last){
  if(last?.fail)return /^새로 찾은 것이 없어요/.test(last.fail)?{k:'none'}:{k:'fail',why:last.fail};
  const n=last?.n??digLeft().filter(d=>d.new).length;
  return n>0?{k:'got',n}:{k:'none'};
}
function digAgain(){
  if(S.dig.on===false) return '';
  const [h,m]=(S.dig.at||'07:30').split(':').map(Number), now=new Date(), next=now.getHours()*60+now.getMinutes()<h*60+m;
  return `${next?'오늘':'내일'} ${h<12?'아침':'오후'} ${h%12||12}시${m?` ${m}분`:''}에 다시 찾아 둘게요`;
}
/* 그림 아래의 말: [제목, 한 줄, 단추] */
function digHuntSay(){
  const e=digFind.end;
  if(!e||e.k==='got'&&!e.said) return ['새 자료를 찾고 있어요','보통 1분에서 4분 걸려요.\n다른 화면에 가 있어도 계속 찾아요',''];
  if(e.k==='got') return [`새 자료 ${e.n}개를 찾았어요`,'',''];
  return e.k==='none'?['새로 찾은 것이 없어요',digAgain(),'다시 찾기']:[/찾지 않았어요/.test(e.why)?'아직 찾지 않았어요':'찾지 못했어요',e.why,'다시 찾기'];
}
/* 화면을 다시 그려도 같은 찾기는 이어 간다. */
function digHunt(slot,ui,dark){
  const mode=digMood();
  slot?.classList.toggle('dig-plain',!digDraws());
  if(!mode||!digDraws()){digStopHunt();return;}
  if(!slot)return;
  const h=digFind.hunt??=digNextHunt(ui.still);
  if(h.el.parentNode!==slot)slot.replaceChildren(h.el);
  if(h instanceof DigScene)digDressScene(h,dark,mode,ui.still);
  else {h.dress(name=>API+'/dig/pic/'+name+'-'+(S.dig?.art||'solid')+'-'+(dark?'d':'l'));h.mood(mode);}
}
/* 읽는 중, 하는 중, 찾는 중이면 그 화면을 보는 동안 끝날 때까지 다시 받는다 */
const digBusy=()=>{ const d=S.dig; return !!d&&(d.busy||[...d.found,...d.kept,...d.installed].some(v=>v.state==='read'||v.state==='run'||v.wait||(v.more||[]).some(q=>q.state==='busy'))); };
let digEye=0, digTried=0;
function digWatch(ui,looking){
  const d=S.dig; if(!d&&Date.now()-digTried>3000){ digTried=Date.now(); ui.again(); }
  digLoad(); if(!d) return;
  if(digFind.asked&&!digFind.now()){ digFind.asked=false; digFound(ui,digEnd(d.last)); }
  if(digEye||!digBusy()) return;
  digEye=setTimeout(()=>{ digEye=0; if(looking()) ui.again(); },3000);
}
/* 잠깐 스쳐 지나간 것은 본 것이 아니다. 그림이 아직 없으면 본 것도 알려서 이것부터 그리게 한다 */
let digLook=0;
function digSee(ui,id,still){
  clearTimeout(digLook); if(!digOf(id)) return;
  digLook=setTimeout(()=>{
    const d=still()&&digOf(id); if(!d) return;
    if(d.new||!d.pic?.own) post('/dig/'+id+'/open',{},8000).catch(()=>{});
    if(d.new){ d.new=false; ui.draw(); }
  },700);
}
/* … 에 드는 것: [이름, 그림, 하는 일] */
const digMenu=(d,past)=>[
  d.url&&['원본 열기','window','url'],
  d.memo&&d.state!=='read'&&['고치기','pencil','edit'],
  d.memo&&!digWorked(d)&&d.step&&(d.remind?['알림 바꾸기','clock','when']:['내일 알려 주기','clock','remind']),
  d.memo&&digWorked(d)&&['맡기기 취소','turn','unapply'],
  d.memo&&(past?['다시 꺼내기','turn','front']:['지난 자료로 옮기기','arch','fold']),
  d.undo&&['저장 취소','back','unkeep']
].filter(Boolean);

/* 메모, 작업실, 프로젝트와 서랍의 공통 밀기. 끝까지 밀어도 실행하지 않는다. */
function digRowGestures(root,drop,pins){
  const selector='button.dg-row[data-dg],.dig-cards.is-list button.dig-card,button.dig-tool[data-do=memo-one],button.dig-row[data-do=memo-one]';
  const rows=pins?selector+','+pins.rows:selector;
  const cards='button.dg-tile,.dig-cards:not(.is-list) button.dig-card';
  const identify=row=>row?.dataset.dg||row?.dataset.tid||row?.dataset.id||row?.closest('[data-pj]')?.dataset.pj;
  let shown=null,finger=null,ignore=null,wheel=null;
  function eligible(row){
    if(!row?.isConnected||row.disabled||row.closest('[inert]'))return false;
    if(!row.matches(selector))return !!pins?.get(row);
    const at=digAt(identify(row));
    return at&&at.tab!=='found'&&at.sub!=='bin'&&!(at.d.key.startsWith('s')&&at.d.kept);
  }
  function close(){
    if(!shown)return;
    const {row,rail,title,resize}=shown;shown=null;
    resize?.disconnect();
    row.classList.remove('dig-sliding');
    row.style.removeProperty('--dig-shift');
    row.style.removeProperty('--dig-width');
    title.remove();
    window.removeEventListener('keydown',escape,true);
    rail.remove()
  }
  function reveal(row,x){
    if(!eligible(row)){close();return}
    if(shown&&(!shown.rail.isConnected||shown.id!==identify(row)))close();
    if(row!==shown?.row){
      close();
      const id=identify(row),rail=doc.createElement('div');
      const target=pins?.get(row),phone=!!pins&&narOn();
      const commands=target?.commands||[target||{key:'trash',name:'삭제',icon:ic('trash'),danger:true}];
      const count=commands.length;
      const cell=()=>phone?Math.max(44,Math.min(count>=4?52:count===3?60:68,Math.floor((row.offsetWidth-84)/count))):56;
      const width=()=>cell()*count+8;
      const title=doc.createElement('span');
      title.setAttribute('aria-hidden','true');
      title.className='dig-slide-title';
      title.textContent=target?.title||row.querySelector('b')?.textContent||'메모';
      rail.className='dig-rail'+(phone?' phone-rail':'');
      rail.setAttribute('role','group');
      rail.setAttribute('aria-label',title.textContent+' 동작');
      const buttons=commands.map(cmd=>{
        const button=doc.createElement('button');
        button.type='button';button.className='dig-recycle'+(cmd.key==='pin'?' wb-slide':'')+(cmd.danger?' is-delete':'');
        button.title=cmd.name;
        button.dataset.command=cmd.key;
        if(target)button.dataset.id=id;
        button.setAttribute('aria-label',target?cmd.name:title.textContent+' 삭제');
        button.innerHTML=cmd.icon;
        button.onclick=e=>{
          e.stopPropagation();
          if(shown?.rail!==rail||!shown.ready||!eligible(row)||identify(row)!==id)return close();
          // 목록 갱신 뒤 같은 자리에 다른 내용이나 반대 동작이 들어온 경우에는 닫기만 한다.
          const fresh=target&&pins.get(row);
          const action=fresh&&(fresh.commands||[fresh]).find(a=>a.key===cmd.key&&a.name===cmd.name);
          close();
          if(!target)drop(id);
          else if(fresh?.kind===target.kind&&fresh.id===target.id&&fresh.on===target.on)action?.run()
        };
        rail.append(button);
        return button
      });
      row.classList.add('dig-sliding');
      row.append(title);
      row.after(rail);
      window.addEventListener('keydown',escape,true);
      const position=()=>{
        if(shown?.rail!==rail)return;
        if(!row.isConnected||!rail.isConnected||identify(row)!==id||phone!==(!!pins&&narOn()))return close();
        const w=width();
        row.style.setProperty('--dig-width',w+'px');
        rail.style.setProperty('--dig-cell',cell()+'px');
        rail.style.width=w+'px';
        rail.style.top=(row.offsetTop+row.offsetHeight/2)+'px';
        rail.style.left=(row.offsetLeft+row.offsetWidth-w)+'px';
      };
      const resize=typeof ResizeObserver==='function'?new ResizeObserver(position):null;
      shown={row,id,rail,buttons,title,resize,width,phone,ready:false};
      position();resize?.observe(row);resize?.observe(row.parentElement)
    }
    if(!shown)return;
    const w=shown.width(),p=Math.max(0,Math.min(1,x/w));
    row.style.setProperty('--dig-shift',String(p));
    shown.rail.style.setProperty('--dig-offset',(Math.round(w*(1-p)))+'px');
    shown.rail.style.opacity=String(Math.min(1,2*p));
    shown.rail.setAttribute('aria-hidden','true');
    shown.ready=false;
    shown.buttons.forEach(b=>b.disabled=true);
  }
  function finish(row,open){
    if(!open)return close();
    reveal(row,Infinity);
    if(!shown)return;
    shown.buttons.forEach(b=>b.disabled=false);
    shown.rail.removeAttribute('aria-hidden');shown.ready=true;
  }
  root.addEventListener('pointerdown',e=>{
    if(!e.isPrimary||e.button!==0)return;
    const row=shown?.rail.contains(e.target)?shown.row:e.target.closest?.(rows),card=e.target.closest?.(cards);
    finger=null;ignore=null;wheel=null;
    if(shown&&row!==shown.row)close();
    if(!card&&!eligible(row))return;
    if(pins&&row?.matches(pins.rows)&&((narOn()&&e.clientX<=30)||$('#ctx')))return;
    finger={row:row||card,card,id:e.pointerId,x:e.clientX,y:e.clientY,was:!!shown,drag:false,lastX:e.clientX,time:e.timeStamp,v:0}
  },true);
  root.addEventListener('pointermove',e=>{
    const f=finger;
    if(!f||f.id!==e.pointerId)return;
    const dx=f.x-e.clientX,dy=f.y-e.clientY;
    const elapsed=e.timeStamp-f.time;
    if(elapsed>=8){f.v=(f.lastX-e.clientX)*1000/elapsed;f.lastX=e.clientX;f.time=e.timeStamp}
    if(!f.drag){
      if(Math.hypot(dx,dy)<9)return;
      if(Math.abs(dx)<=Math.abs(dy)*1.25){finger=null;return}
      if(!f.row.isConnected||(!f.card&&pins&&$('#ctx'))){finger=null;return}
      f.drag=true;
      try{f.row.setPointerCapture(e.pointerId)}catch(_){}
    }
    if(!f.card&&(f.was||dx>0||shown?.row===f.row))reveal(f.row,(f.was&&shown?shown.width():0)+dx)
  },true);
  function end(e){
    const f=finger;
    if(!f||f.id!==e.pointerId)return;
    finger=null;
    if(!f.drag)return;
    ignore={row:f.row,until:performance.now()+400};
    const dx=f.x-e.clientX;
    if(!f.card){
      const w=shown?.width()||64;
      const flick=shown?.phone&&Math.abs(dx)>12&&e.timeStamp-f.time<90&&Math.abs(f.v)>480;
      const open=flick?f.v>0:(f.was?w:0)+dx>w*(f.was ? .65 : .35);
      finish(f.row,e.type==='pointerup'?open:f.was);
    }
  }
  for(const name of ['pointerup','pointercancel','lostpointercapture'])root.addEventListener(name,e=>{
    if(name!=='lostpointercapture'||e.target===finger?.row)end(e)
  },true);
  root.addEventListener('click',e=>{
    if(e.detail&&ignore?.row===shown?.row&&shown?.rail.contains(e.target)&&ignore?.until>performance.now()){
      e.preventDefault();e.stopImmediatePropagation();ignore=null;return
    }
    const row=e.target.closest?.(rows+','+cards);
    if(!row)return;
    const shifted=e.detail&&ignore?.row===row&&ignore.until>performance.now();
    if(shifted||shown?.row===row){e.preventDefault();e.stopImmediatePropagation();if(!shifted)close()}
    ignore=null
  },true);
  function escape(e){
    if(!shown?.row.isConnected)return close();
    if(e.key==='Escape'){
      e.stopImmediatePropagation();e.preventDefault();
      const row=shown.row;close();row.focus({preventScroll:true})
    }
  }
  root.addEventListener('wheel',e=>{
    if(e.ctrlKey||e.metaKey||e.shiftKey||finger)return;
    const row=e.target.closest?.(rows);
    if(!eligible(row)||Math.abs(e.deltaX)<Math.abs(e.deltaY)*1.5||!e.deltaX)return;
    const now=performance.now();
    if(!wheel||wheel.row!==row||now-wheel.at>200||wheel.x*e.deltaX<0)wheel={row,x:0};
    wheel.at=now;wheel.x+=e.deltaX;
    if(e.cancelable)e.preventDefault();
    if(wheel.x>26&&shown?.row!==row)finish(row,true);
    else if(wheel.x<-22&&shown)close()
  },{passive:false});
  const reset=()=>{finger=wheel=null;close()};
  window.addEventListener('blur',reset);
  root.addEventListener('scroll',e=>{if(shown&&e.target.contains?.(shown.row))reset()},true);
  return reset;
}
