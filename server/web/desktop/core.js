// Desktop is a client of the same projects, inbox and receipts as the phone.
// Keep the narrow client mounted across resizes but give only one shell focus.
var studioKeys;
(function desktop(){
/* 다른 언어 화면에서 이름으로 찾거나 칸에 넣을 글 */
/* 이름은 {1} 자리에 따로 준다. 한 글로 이어 주면 이름까지 옮길 말로 보여 영어 화면에서 원문이 남는다 */
const tl=(s,...names)=>window.plopT?plopT(s,...names):names.reduce((t,v,i)=>t.replace(`{${i+1}}`,v),s);
const ko=()=>!window.plopI18n||plopI18n.lang()==='ko';
const mq=matchMedia('(min-width:901px)'), reduce=matchMedia('(prefers-reduced-motion: reduce)');
let node,ui,liveFeedTimer,paintTimer,toastTimer,contentRequest,inspectorRequest,terminalRequest;
const q=(selector,el=ui)=>el?.querySelector(selector), qa=(selector,el=ui)=>[...el.querySelectorAll(selector)];
const read=(key,fallback)=>{try{return JSON.parse(localStorage.getItem('plop.desktop.1.'+key))??fallback}catch{return fallback}};
function write(key,data){try{ localStorage.setItem('plop.desktop.1.'+key,JSON.stringify(data)); }catch{}}
const baseWidth=()=>clamp(256,Math.round(innerWidth*.156),300);
const ASIDE=.4;   // 프로젝트 대화 옆 스레드 창의 폭
const X={
  index:null, on:false, aux:'', pick:null, keep:null, offline:false, syncing:false, again:false, project:'', thread:0,
  at:-1, trail:[], tabs:[], room:null, log:null, limit:80, loading:true, loadError:'', activity:read('activity',false),
  hidden:read('hidden',false), side:read('width',baseWidth()), split:read('split',.5), aside:read('aside',ASIDE), beside:0, besideLog:null, deep:false, ends:false, inspect:read('inspect',true),
  subtle:read('subtle',false), folded:new Set(read('folded',[])), wide:new Set(), filter:'', find:'', tool:'', of:'', job:0,
  tab:read('inspector','preview'), file:'', panel:null, patch:null, trailFiles:[], folder:'', fileData:null,
  device:read('device','phone'), compare:false, pin:false, locate:false, output:0, words:false,
  activePanel:'main', term:null, terms:null, owner:0, asked:0, popup:null, focused:null, fetchSeq:0, contentSeq:0, panelSeq:0,
  drafts:new Map(), typed:new Map(), positions:new Map(), pending:new Set()
};
const phases={run:'하는 중',paused:'멈춤',me:'내 차례',wait:'기다림',apply:'적용 대기',later:'나중에',new:'새 결과',done:'완료'};
const ids=()=>X.index?.items||[], item=n=>ids().find(r=>r.id===Number(n));
/* AI 가 결과 끝에 plop 에게 적는 줄(서버의 끝맺는 줄과 같은 이름). 사람에게는 그 앞의 말만, 없으면 요약만 보인다 */
const ENDING=/^[ \t]*(?:(?:[-*•>]|#{1,6}|\d{1,2}[.)])[ \t]+)*(?:\*\*|__)?[ \t]*(요약|핵심|바뀐\s*것|더\s*알아\s*둘\s*것|보여\s*줄\s*것|근거|파일|못\s*한\s*것|내가\s*할\s*일|다음|다시\s*켜기|판정|고칠\s*것|판단|확인할\s*것|고르기|일정\s*적기|로그인|예약|맡기기|묻기|시안|검토|올리기|제목|아이폰)[ \t]*(?:\*\*|__)?[ \t]*[:：][ \t]*(?:\*\*|__)?[ \t]*(.*)$/gm;
function lastWords(text){
 const t=String(text||'').split(/^[ \t]*\[보고\].*$/m).pop(),said=t.replace(ENDING,'').replace(/^[ \t]*\[(?:단계[ \t]*\d+|검토|이어[ \t]*계획)\].*$/gm,'').replace(/\n{3,}/g,'\n\n').trim();
 return said||[...t.matchAll(ENDING)].filter(m=>m[1]==='요약').pop()?.[2].replace(/(?:\*\*|__)\s*$/,'').trim()||''
}
const projectList=()=>X.index?.projects||[], group=p=>ids().filter(r=>r.project===p);
const projectExists=p=>!!p&&(projectList().some(r=>r.name===p)||ids().some(r=>r.project===p));
const roomPath=p=>'/project/'+encodeURIComponent(p);
const currentKey=()=>X.thread?'t'+X.thread:'p'+X.project;
const currentTitle=()=>item(X.thread)?.title||X.project||'plop';
const place=()=>X.thread?'thread:'+X.thread:(X.project?'project:'+X.project:'');
const $data=o=>Object.entries(o||{}).map(([k,v])=>` data-${k}="${esc(v)}"`).join('');
const sym=n=>ic(n);
const btn=(doIt,label,body,cls='',data={},ext='')=>`<button type="button" class="${cls}" data-do="${doIt}"${$data(data)} aria-label="${esc(label)}" title="${esc(label)}" ${ext}>${body}</button>`;
const icon=(doIt,label,n,data={},cls='',ext='')=>btn(doIt,label,sym(n),'icon '+cls,data,ext);
const textBtn=(a,title,cls='',data={})=>btn(a,title,esc(title),'text '+cls,data);
const stamp=v=>{if(!v)return null;const d=new Date(isNaN(+v)?String(v).replace(' ','T'):+v*(+v>1e11?1:1000));return isNaN(+d)?null:d};
const hm=v=>{if(typeof v==='string'&&/^\d{1,2}:\d{2}$/.test(v))return v.padStart(5,'0');const d=stamp(v);return d?('0'+d.getHours()).slice(-2)+':'+('0'+d.getMinutes()).slice(-2):''};
function age(v){const d=stamp(v);if(!d)return '';const mins=Math.max(0,Math.floor((Date.now()-d)/60000));
 return mins<1?'방금':mins<60?mins+'분 전':mins<1440?Math.floor(mins/60)+'시간 전':(d.getMonth()+1)+'월 '+d.getDate()+'일'}
function statusOf(v){
 if(['run','paused','me','new','apply','later','wait','done'].includes(v))return v;
 if(v==='c'||v==='doing')return 'run';
 if(v==='w'||v==='todo')return 'wait';
 if(/^(내 차례|확인|asked|ask|needs_input)/.test(v))return 'me';
 if(/^(하는 중|running|planning|작업 중)/.test(v))return 'run';
 if(/^(paused|멈춤)/.test(v))return 'paused';
 if(/^(새 결과|새 소식|fresh)/.test(v))return 'new';
 return /^(대기|기다|나중|queued|blocked|waiting)/.test(v)?'wait':'done'
}
// Geometry and timing match KStatusMark and KSpinRing on iOS.
function mark(v,count){
 const k=statusOf(v), name=phases[k]+(count!=null?' '+count+'개':'');
 const kind=['apply','later','paused'].includes(k)?'wait':k;
 return `<span class="state" role="img" data-state="${kind}" aria-label="${name}" title="${name}">${kind==='run'?'<svg viewBox="0 0 12 12" aria-hidden="true"><circle cx="6" cy="6" r="5" stroke-width="1.5" stroke-linecap="round" stroke-dasharray="22.81 31.416"/></svg>':'<i></i>'}${count!=null?' <span>'+count+'</span>':''}</span>`
}
/* 목록의 줄에는 어느 AI 인지 적지 않는다. 오른쪽 표시는 노랑 내 차례, 고리 하는 중, 검정 안 본 결과, 회색 네모 기다림·멈춤이고 본 것은 없다. 굵은 이름은 내 차례만 */
const sign=v=>statusOf(v)==='done'?'':mark(v);
const tone=v=>' is-'+statusOf(v);
function summary(rows,exclude=''){
 const counts={me:0,run:0,new:0,wait:0};
 for(const r of rows){const k=statusOf(r.phase);if(k!=='done')counts[['apply','later','paused'].includes(k)?'wait':k]++}
 return Object.entries(counts).filter(([k,v])=>k!==exclude&&v>0).map(([k,v])=>mark(k,v)).join('')
}
/* 스레드 줄의 PR: 열려 있는 것만. 검사가 실패하면 내 차례 점은 따로 붙는다 */
const prSign=t=>t.pr?.state==='open'?`<i class="pr-sign" title="PR #${+t.pr.number}">${ic('pr')}</i>`:'';
function agent(a,brief=false){
 const k=aiK(a),name=AIN[k]||a||'자동';
 return `<span class="aiName${brief?' brief':''}" title="${esc(a||name)}"><i style="--ai:${AIC[k]||'var(--faint)'}"></i>${brief?'':esc(name)}</span>`
}
const LIVE=new Set(['rail','filter','crumb','statusbar','tree','tabs','home-flow','side-tabs','side-body','activity','library','decision','inspect-now','beside-body','tool-list','messages']);
const partKey=n=>n.nodeType===1?n.nodeName+'|'+(n.dataset.focus||[n.dataset.do,n.dataset.id,n.dataset.p,n.dataset.k].join('|')):n.nodeType;
function morph(live,next){
 const pool=new Map();
 for(const n of live.childNodes){const k=partKey(n);if(!pool.has(k))pool.set(k,[]);pool.get(k).push(n)}
 let at=live.firstChild;
 for(const n of [...next.childNodes]){
  const old=pool.get(partKey(n))?.shift();
  if(!old){live.insertBefore(n,at);continue}
  if(old===at)at=at.nextSibling;else live.insertBefore(old,at);
  if(old.nodeType!==1){if(old.nodeValue!==n.nodeValue)old.nodeValue=n.nodeValue;continue}
  // 같은 그림의 여백과 글자색도 같이 보존한다. 답장 칸을 열어도 img의 load는 다시 오지 않는다.
  if(n.classList.contains('tc-opt')&&old.classList.contains('tc-opt')){
    const from=old.querySelector('.tc-pic img'),to=n.querySelector('.tc-pic img');
    if(from&&to&&from.getAttribute('src')===to.getAttribute('src')){
      for(const k of ['md-light','has-strip','strip-light'])if(old.classList.contains(k))n.classList.add(k);
      for(const k of ['--photo-edge','--photo-rim','--picture-strip']){
        const value=old.style.getPropertyValue(k);
        if(value)n.style.setProperty(k,value);
      }
    }
  }
  for(const {name} of [...old.attributes])if(!n.hasAttribute(name)&&name!=='data-doing')old.removeAttribute(name);
  for(const {name,value} of n.attributes)if(old.getAttribute(name)!==value&&!(name==='class'&&old._said!=null))old.setAttribute(name,value);   // 글 꼴을 입힌 답의 class(md rt)는 다시 그려도 남긴다
  if(old._said!=null&&old._said===n.textContent)continue;   // 이미 글 꼴을 입힌 답은 다시 만들지 않는다
  // 같은 시안에 맞춰 둔 그림은 유지한다. 같은 img를 쓸 때는 load가 다시 오지 않는다.
  if(n.matches('.tc-pic')&&old.lastElementChild?.matches('canvas')&&n.firstElementChild?.matches('img[data-draft-thumb]')&&old.firstElementChild.isEqualNode(n.firstElementChild))continue;
  delete old._html;delete old._said;morph(old,n)
 }
 for(const rest of pool.values())for(const n of rest)n.remove()
}
function setHtml(el,s){
 if(typeof el==='string')el=q(el);
 if(!el||el._html===s)return false;
 const active=ui.activeElement,token=el.contains(active)?active.dataset.focus:null,scroll=el.scrollTop,left=el.scrollLeft;
 if(LIVE.has(el.id)&&el.firstChild){const t=doc.createElement('template');t.innerHTML=s;morph(el,t.content)}else el.innerHTML=s;
 el._html=s;
 el.scrollTop=scroll;el.scrollLeft=left;
 if(token&&!el.contains(ui.activeElement))qa('[data-focus]',el).find(k=>k.dataset.focus===token)?.focus({preventScroll:true});
 return true
}
/* 되돌릴 수 있는 일은 묻지 않고 하고, 알림에 되돌리기를 둔다 */
let undoing=null;
/* 알림은 쓰는 칸 바로 위에 뜬다. 위 가운데에 두면 탭과 파일 이름을 덮는다. 쓰는 칸이 없는 화면에서는 아래 가운데,
   설정이나 창이 쓰는 칸을 덮고 있으면 그 안의 단추를 가리지 않게 맨 아래 */
function noteSpot(n=q('#toast')){
 const dock=q('#dock'),gap=12;
 if(n.hidden){dock.style.marginTop='';return}
 const page=q('#shell').getBoundingClientRect(),middle=top=>({left:page.left,width:page.width,top});
 const bar=qa('#composer,.askbar').find(el=>el.offsetWidth&&el.offsetHeight),at=bar?.getBoundingClientRect();
 // 옮기기 전의 알림이 새 작성칸 위에 겹쳐도 가려진 칸으로 보지 않는다.
 const seen=at&&bar.contains(ui.elementsFromPoint(at.left+at.width/2,at.top+at.height/2).find(el=>!n.contains(el)));
 const over=X.popup||doc.querySelector('[data-studio-settings]');
 // 대화에서는 작업 목록과 작성칸을 붙여 두고, 그 위에 한도 알림만큼 대화 끝을 비운다.
 const chat=seen&&bar.id==='composer'&&!q('#shell').classList.contains('is-home');
 const box=chat?dock.getBoundingClientRect():seen?at:middle(page.bottom-(over?0:40));
 const room=chat&&n.dataset.note==='open'?n.offsetHeight+gap+'px':'';
 if(dock.style.marginTop!==room){
  dock.style.marginTop=room;
  if(X.ended&&!X.loading)q('#log').scrollTop=q('#log').scrollHeight
 }
 n.style.left=box.left-page.left+box.width/2+'px';n.style.bottom=page.bottom-box.top+gap+'px'
}
function message(s,undo=null,label='되돌리기',ms=undo?7000:3200){
 if(!ui)return;
 const n=q('#toast');undoing=undo;n.innerHTML=`<span>${esc(s)}</span>`+(undo?textBtn('undo',label):'');n.hidden=false;
 wireNotice(n,undo?label:null,messageEnd);
 noteSpot(n);clearTimeout(toastTimer);toastTimer=setTimeout(messageEnd,ms)
}
function messageEnd(){clearTimeout(toastTimer);if(ui)q('#toast').hidden=true;undoing=null}
/* 창 공통의 알림(보관, 지우기, 권한 …)은 작업실이 덮고 있으면 보이지 않는다. 그때는 여기 알림으로 띄운다.
   "보기"가 달린 새 소식(끝났어요, 멈춘 일 …)은 덮인 화면의 자리를 여는 것이라 뺀다. 작업실은 그 소식을 제 목록에 보인다 */
const windowNote=wToast,newsNote=toast,windowUp=noteUp,covered=()=>!!q('.frame',SR)?.inert;
noteUp=()=>covered()?!q('#toast').hidden:windowUp();
wToast=(t,act,fn,ms)=>covered()?message(t,fn||null,act,ms):windowNote(t,act,fn,ms);
toast=(t,act,fn,ms,lv)=>!covered()?newsNote(t,act,fn,ms,lv):/보기$/.test(act||'')?undefined:message(t,fn||null,act,ms||undefined);
/* 한도에 닿은 것은 목록에 없는 소식이라 여기서도 띄우고, 이 화면의 설정을 연다 */
const limitNote=tellLimit;
tellLimit=t=>covered()?message(t,()=>preferences('use'),'보기'):limitNote(t);
function failure(e,text='연결하지 못했어요. 다시 해 주세요'){
 return e?.plop&&e.message?e.message:text
}
function loadable(label='불러오는 중'){return `<div class="empty busy">${mark('run')}${esc(label)}</div>`}
function empty(label,body='',action='',name=''){
 return `<div class="empty">${name?ic(name):''}<strong>${esc(label)}</strong>${body?'<p>'+esc(body)+'</p>':''}${action}</div>`
}
const noAI=()=>!!D.firstrun?.no_ai;
const draft=()=>{const key=currentKey();if(!X.drafts.has(key))X.drafts.set(key,{text:keptTexts()[key]||'',files:[],engine:'',model:'',modelName:'',effort:'',targets:[],room:'',whole:false,retry:null,...read('aiAt',{})[key]});return X.drafts.get(key)};
const rowsHere=()=>X.thread?ids().filter(t=>t.id===X.thread):X.project?group(X.project):ids();
const scopedJob=()=>X.job?(ids().find(t=>t.job===X.job)||item(X.owner)):item(X.thread);
const asList=v=>Array.isArray(v)?v:[];
Object.assign(ICON,{
  tune:'M4 7h9m4 0h3M4 17h3m4 0h9|M13 7a2 2 0 1 0 4 0 2 2 0 1 0-4 0M7 17a2 2 0 1 0 4 0 2 2 0 1 0-4 0',
  settings:'M9 4l.9-1.5h4.2L15 4l2.3 1.4 1.8.1 2 3.6-.9 1.6v2.6l.9 1.6-2 3.6-1.8.1-2.3 1.4-.9 1.5H9.9L9 20l-2.3-1.4-1.8-.1-2-3.6.9-1.6v-2.6l-.9-1.6 2-3.6 1.8-.1z|M15.3 12a3.3 3.3 0 1 1-6.6 0 3.3 3.3 0 1 1 6.6 0Z',
  pencil:'M19 13v5a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2h5|M10 11l8-8 3 3-8 8-4 1z',
  refresh:'M19 10a7.5 7.5 0 1 0-.5 5M19 4v6h-6',
  shell:'M5 6l6 6-6 6M12 18h7',
  split:'M12 4v16M4 4h16v16H4z',
  columns:'M3 4h18v16H3zM8 4v16M15.5 4v16',
  locate:'M5 3l15 9-7 1-3 7z',
  link:'M9.5 8l3-3a5 5 0 0 1 7 7l-3 3M14.5 16l-3 3a5 5 0 0 1-7-7l3-3M8 16l8-8',
  phone:'M8 2.5h8a2 2 0 0 1 2 2v15a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2v-15a2 2 0 0 1 2-2Z|M11 18h2',
  monitor:'M5 4h14a2 2 0 0 1 2 2v10H3V6a2 2 0 0 1 2-2Z|M12 16v4M8 20h8',
  copy:'M10 8h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2h-8a2 2 0 0 1-2-2v-9a2 2 0 0 1 2-2Z|M4 15V5a2 2 0 0 1 2-2h8',
  attach:'M7 13l7.5-7.5a3.2 3.2 0 0 1 4.5 4.6L9.7 19.6A5.2 5.2 0 0 1 2.3 12.2L12 2.5M8 12l-1.5 1.5a1.4 1.4 0 0 0 2 2L17 7',
  down:'M12 4v16M6 14l6 6 6-6',
  checked:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0Z|M8 12l2.5 2.5L16 9',
  closeup:'M5 8l7 7 7-7', plusbox:'M3 6h7l2 2h9v12H3zM9 14h6M12 11v6',
   arrow:'M5 12h14M13 6l6 6-6 6',
  tray:'M4 13.5 6.5 5h11L20 13.5V19H4zM4 13.5h4.5L10 16h4l1.5-2.5H20',
  record:'M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17ZM12 7.5V12l3 2',
  low:'M4.5 5.5h15v13h-15zM4.5 13.5h15',
  keyb:'M3.5 6.5h17v11h-17zM7 10h.01M10.3 10h.01M13.7 10h.01M17 10h.01M8.500 14h7',
  tack:'M9 4h6l-.8 6 2.8 3v1.500H7V13l2.800-3zM12 14.500V20',
  info:'M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17ZM12 11v5M12 8h.01',
  widen:'M14 5h5v5M19 5l-6 6M10 19H5v-5M5 19l6-6',
  gather:'M5 5v3a4 4 0 0 0 4 4h10M5 19v-3a4 4 0 0 1 4-4M15.500 8.500 19 12l-3.500 3.500',
  detail:'M5 6.500h14M5 12h14M5 17.500h8'
})

/* 아이콘 한 벌: 아이폰 plop 과 같은 모양·굵기. mkicons.py 가 만든다. '=' 는 채운 면 */
Object.assign(ICON,{
  wb:'M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|M9.25 5v14|M9.25 12h11.25',
  tray:'M3.75 13.4 6 7.05A3 3 0 0 1 8.83 5.05h6.34A3 3 0 0 1 18 7.05l2.25 6.35v2.85a2.75 2.75 0 0 1-2.75 2.75h-11a2.75 2.75 0 0 1-2.75-2.75z|M3.75 13.4h4.35c.5 0 .8.3.95.7a3.1 3.1 0 0 0 5.9 0c.15-.4.45-.7.95-.7h4.35',
  note:'M6.75 4.5h10.5a2.75 2.75 0 0 1 2.75 2.75v9.5a2.75 2.75 0 0 1-2.75 2.75h-10.5a2.75 2.75 0 0 1-2.75-2.75v-9.5a2.75 2.75 0 0 1 2.75-2.75z|=M6.75 4.5h10.5A2.75 2.75 0 0 1 20 7.25V9H4V7.25A2.75 2.75 0 0 1 6.75 4.5z|M7.5 12.4h9|M7.5 15.9h5.5',
  box:'M12 3.6l7.5 4.15v8.5L12 20.4l-7.5-4.15v-8.5z|M4.5 7.75 12 11.9l7.5-4.15|M12 11.9v8.5|M8.2 5.7l7.55 4.15',
  loop:'M3.75 11.5v-.75A3.5 3.5 0 0 1 7.25 7.25h9|M20.25 12.5v.75a3.5 3.5 0 0 1-3.5 3.5h-9|=M16.25 4.2v6.1a.5.5 0 0 0 .8.4l3.9-3.05a.5.5 0 0 0 0-.8l-3.9-3.05a.5.5 0 0 0-.8.4z|=M7.75 13.7v6.1a.5.5 0 0 1-.8.4l-3.9-3.05a.5.5 0 0 1 0-.8l3.9-3.05a.5.5 0 0 1 .8.4z',
  record:'M4.75 11.25A7.75 7.75 0 1 1 7.15 17.7|=M2.5 10.5h4.6a.45.45 0 0 1 .35.75l-2.3 2.7a.45.45 0 0 1-.7 0l-2.3-2.7a.45.45 0 0 1 .35-.75z|M12.5 7.75V12l2.75 1.9',
  keyb:'M5.75 6h12.5a2.75 2.75 0 0 1 2.75 2.75v6.5a2.75 2.75 0 0 1-2.75 2.75h-12.5a2.75 2.75 0 0 1-2.75-2.75v-6.5a2.75 2.75 0 0 1 2.75-2.75z|=M7.5 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|=M10.15 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|=M12.8 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|=M15.45 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|=M18.1 10a0.8 0.8 0 1 1-1.6 0 0.8 0.8 0 1 1 1.6 0z|M8.5 14.25h7',
  settings:'M12 3.31L12.28 3.31L12.57 3.33L12.85 3.37L13.13 3.45L13.38 3.65L13.56 4.15L13.66 4.87L13.78 5.36L13.95 5.59L14.14 5.71L14.33 5.8L14.53 5.88L14.74 5.96L14.94 6.04L15.16 6.09L15.44 6.05L15.87 5.78L16.45 5.35L16.93 5.12L17.25 5.16L17.5 5.29L17.73 5.47L17.94 5.66L18.15 5.85L18.34 6.06L18.53 6.27L18.71 6.5L18.84 6.75L18.88 7.07L18.65 7.55L18.22 8.13L17.95 8.56L17.91 8.84L17.96 9.06L18.04 9.26L18.12 9.47L18.2 9.67L18.29 9.86L18.41 10.05L18.64 10.22L19.13 10.34L19.85 10.44L20.35 10.62L20.55 10.87L20.63 11.15L20.67 11.43L20.69 11.72L20.69 12L20.69 12.28L20.67 12.57L20.63 12.85L20.55 13.13L20.35 13.38L19.85 13.56L19.13 13.66L18.64 13.78L18.41 13.95L18.29 14.14L18.2 14.33L18.12 14.53L18.04 14.74L17.96 14.94L17.91 15.16L17.95 15.44L18.22 15.87L18.65 16.45L18.88 16.93L18.84 17.25L18.71 17.5L18.53 17.73L18.34 17.94L18.15 18.15L17.94 18.34L17.73 18.53L17.5 18.71L17.25 18.84L16.93 18.88L16.45 18.65L15.87 18.22L15.44 17.95L15.16 17.91L14.94 17.96L14.74 18.04L14.53 18.12L14.33 18.2L14.14 18.29L13.95 18.41L13.78 18.64L13.66 19.13L13.56 19.85L13.38 20.35L13.13 20.55L12.85 20.63L12.57 20.67L12.28 20.69L12 20.69L11.72 20.69L11.43 20.67L11.15 20.63L10.87 20.55L10.62 20.35L10.44 19.85L10.34 19.13L10.22 18.64L10.05 18.41L9.86 18.29L9.67 18.2L9.47 18.12L9.26 18.04L9.06 17.96L8.84 17.91L8.56 17.95L8.13 18.22L7.55 18.65L7.07 18.88L6.75 18.84L6.5 18.71L6.27 18.53L6.06 18.34L5.85 18.15L5.66 17.94L5.47 17.73L5.29 17.5L5.16 17.25L5.12 16.93L5.35 16.45L5.78 15.87L6.05 15.44L6.09 15.16L6.04 14.94L5.96 14.74L5.88 14.53L5.8 14.33L5.71 14.14L5.59 13.95L5.36 13.78L4.87 13.66L4.15 13.56L3.65 13.38L3.45 13.13L3.37 12.85L3.33 12.57L3.31 12.28L3.31 12L3.31 11.72L3.33 11.43L3.37 11.15L3.45 10.87L3.65 10.62L4.15 10.44L4.87 10.34L5.36 10.22L5.59 10.05L5.71 9.86L5.8 9.67L5.88 9.47L5.96 9.26L6.04 9.06L6.09 8.84L6.05 8.56L5.78 8.13L5.35 7.55L5.12 7.07L5.16 6.75L5.29 6.5L5.47 6.27L5.66 6.06L5.85 5.85L6.06 5.66L6.27 5.47L6.5 5.29L6.75 5.16L7.07 5.12L7.55 5.35L8.13 5.78L8.56 6.05L8.84 6.09L9.06 6.04L9.26 5.96L9.47 5.88L9.67 5.8L9.86 5.71L10.05 5.59L10.22 5.36L10.34 4.87L10.44 4.15L10.62 3.65L10.87 3.45L11.15 3.37L11.43 3.33L11.72 3.31z|M14.75 12a2.75 2.75 0 1 1-5.5 0 2.75 2.75 0 1 1 5.5 0z',
  deskFolder:'M3.5 8.25V7.5a2.5 2.5 0 0 1 2.5-2.5h3.1c.7 0 1.35.25 1.85.75l.9.85c.5.45 1.15.7 1.85.7H18a2.5 2.5 0 0 1 2.5 2.5v6.7a2.5 2.5 0 0 1-2.5 2.5H6a2.5 2.5 0 0 1-2.5-2.5z|M3.5 10h17',
  doc:'M8 3.5h4.9c.65 0 1.25.25 1.7.7l3.7 3.7c.45.45.7 1.05.7 1.7V18a2.5 2.5 0 0 1-2.5 2.5H8A2.5 2.5 0 0 1 5.5 18V6A2.5 2.5 0 0 1 8 3.5z|M13 3.8v3.95c0 .8.65 1.45 1.45 1.45h4.2|M8.75 13h6.5|M8.75 16.25h4',
  room:'M6.75 4.5h10.5A2.75 2.75 0 0 1 20 7.25v7A2.75 2.75 0 0 1 17.25 17H12.1l-3.25 3c-.3.3-.85.05-.85-.35V17H6.75A2.75 2.75 0 0 1 4 14.25v-7A2.75 2.75 0 0 1 6.75 4.5z',
  monitor:'M5.25 4.5h13.5a2.25 2.25 0 0 1 2.25 2.25v7.5a2.25 2.25 0 0 1-2.25 2.25h-13.5a2.25 2.25 0 0 1-2.25-2.25v-7.5a2.25 2.25 0 0 1 2.25-2.25z|=M9.9 16.5h4.2l.35 2.25h1.05a.7.7 0 0 1 0 1.4h-7a.7.7 0 0 1 0-1.4h1.05z',
  phone:'M9.5 3h5a2.5 2.5 0 0 1 2.5 2.5v13a2.5 2.5 0 0 1-2.5 2.5h-5a2.5 2.5 0 0 1-2.5-2.5v-13a2.5 2.5 0 0 1 2.5-2.5z|M10.75 18.25h2.5',
  bell:'M12 4c-3.3 0-5.5 2.5-5.5 5.7v2.6c0 .9-.35 1.55-.95 2.3l-.7.9c-.4.55-.05 1.25.6 1.25h13.1c.65 0 1-.7.6-1.25l-.7-.9c-.6-.75-.95-1.4-.95-2.3V9.7C17.5 6.5 15.3 4 12 4z|M9.9 19.25c.45.6 1.2 1 2.1 1s1.65-.4 2.1-1',
  clock:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z|M12 7.5V12l3 1.75',
  panel:'M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|M9.25 5v14|M5.9 8.25h1|M5.9 11h1',
  side:'M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|M14.75 5v14|M17.1 8.25h1|M17.1 11h1',
  low:'M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|=M7.25 13.25h9.5a.75.75 0 0 1 .75.75v1.5a.75.75 0 0 1-.75.75h-9.5a.75.75 0 0 1-.75-.75V14a.75.75 0 0 1 .75-.75z',
  columns:'M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|M9.15 5v14|M14.85 5v14',
  split:'M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|M12 5v14',
  tune:'M4 6.5h9|M17.5 6.5H20|M4 12h2.5|M11 12h9|M4 17.5h9|M17.5 17.5H20|M17.25 6.5a2 2 0 1 1-4 0 2 2 0 1 1 4 0z|M10.75 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0z|M17.25 17.5a2 2 0 1 1-4 0 2 2 0 1 1 4 0z',
  sun:'M15.6 12a3.6 3.6 0 1 1-7.2 0 3.6 3.6 0 1 1 7.2 0z|M12 5.25L12 3.25|M16.77 7.23L18.19 5.81|M18.75 12L20.75 12|M16.77 16.77L18.19 18.19|M12 18.75L12 20.75|M7.23 16.77L5.81 18.19|M5.25 12L3.25 12|M7.23 7.23L5.81 5.81',
  moon:'M20 14.35A8.25 8.25 0 0 1 9.65 4 8.25 8.25 0 1 0 20 14.35z',
  half:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z|=M12 3.75a8.25 8.25 0 0 1 0 16.5z',
  spark:'=M12 3.4C12.8 8.93 15.07 11.2 20.6 12C15.07 12.8 12.8 15.07 12 20.6C11.2 15.07 8.93 12.8 3.4 12C8.93 11.2 11.2 8.93 12 3.4z',
  plus:'M12 5v14|M5 12h14',
  x:'M6.5 6.5l11 11|M17.5 6.5l-11 11',
  check:'M5.25 12.75l4.25 4.25 9.25-10',
  chev:'M6.5 9.5l5.5 5.5 5.5-5.5',
  back:'M14.75 5.5 8.25 12l6.5 6.5',
  expand:'M14 5h5v5|M19 5l-5.5 5.5|M10 19H5v-5|M5 19l5.5-5.5',
  fwd:'M9.25 5.5l6.5 6.5-6.5 6.5',
  up:'M12 19V5.25|M6 11.25l6-6 6 6',
  down:'M12 5v13.75|M6 12.75l6 6 6-6',
  more:'=M7.2 12a1.45 1.45 0 1 1-2.9 0 1.45 1.45 0 1 1 2.9 0z|=M13.45 12a1.45 1.45 0 1 1-2.9 0 1.45 1.45 0 1 1 2.9 0z|=M19.7 12a1.45 1.45 0 1 1-2.9 0 1.45 1.45 0 1 1 2.9 0z',
  search:'M17 10.75a6.25 6.25 0 1 1-12.5 0 6.25 6.25 0 1 1 12.5 0z|M15.35 15.35 20 20',
  refresh:'M19.4 9.6A7.9 7.9 0 1 0 19.9 12.5|M19.75 5v4.75H15',
  ext:'M7.5 16.5l9-9|M9.25 7.25h7.5v7.5',
  window:'M13 5H6.75A2.75 2.75 0 0 0 4 7.75v9.5A2.75 2.75 0 0 0 6.75 20h9.5A2.75 2.75 0 0 0 19 17.25V11|M12.25 11.75 20 4|M15.5 4H20v4.5',
  widen:'M10.25 5H5v5.25|M5 5l5.5 5.5|M13.75 19H19v-5.25|M19 19l-5.5-5.5',
  pencil:'M12.25 5h-5.5A2.75 2.75 0 0 0 4 7.75v9.5A2.75 2.75 0 0 0 6.75 20h9.5A2.75 2.75 0 0 0 19 17.25v-5.5|M10.25 11.25l7.6-7.6a1.65 1.65 0 0 1 2.35 0 1.65 1.65 0 0 1 0 2.35l-7.6 7.6-3 .65z',
  checked:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z|M8.5 12.35l2.5 2.5 4.6-5.2',
  info:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z|M12 11.25v4.75|=M13 8.1a1 1 0 1 1-2 0 1 1 0 1 1 2 0z',
  stopc:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z|M12 7.75v5|=M13 16a1 1 0 1 1-2 0 1 1 0 1 1 2 0z',
  stop:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z|=M10 9.25h4a.75.75 0 0 1 .75.75v4a.75.75 0 0 1-.75.75h-4a.75.75 0 0 1-.75-.75v-4a.75.75 0 0 1 .75-.75z',
  halt:'=M8.25 7h7.5c.69 0 1.25.56 1.25 1.25v7.5c0 .69-.56 1.25-1.25 1.25h-7.5C7.56 17 7 16.44 7 15.75v-7.5C7 7.56 7.56 7 8.25 7z',
  go:'=M9 6.9v10.2c0 .75.82 1.2 1.45.8l7.9-5.1a.95.95 0 0 0 0-1.6l-7.9-5.1A.95.95 0 0 0 9 6.9z',
  waitc:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z',
  tack:'M8.75 4h6.5|M9.75 4v5.25c0 .45-.2.85-.55 1.15L7.5 11.9c-.5.45-.75 1.05-.75 1.7v.65h10.5v-.65c0-.65-.25-1.25-.75-1.7l-1.7-1.5a1.5 1.5 0 0 1-.55-1.15V4|M12 14.5V20',
  answer:'M9.25 5.75 4.75 10.25l4.5 4.5|M5 10.25h8.75a5.5 5.5 0 0 1 5.5 5.5v2.5',
  gather:'M4.5 5.5h2.4c1 0 1.9.5 2.45 1.3l2.65 3.9a3 3 0 0 0 2.45 1.3H19.5|M4.5 18.5h2.4c1 0 1.9-.5 2.45-1.3l1.35-2|M16.25 8.75 19.5 12l-3.25 3.25',
  detail:'M9 6.5h11|M9 12h11|M9 17.5h11|=M6.15 6.5a1.15 1.15 0 1 1-2.3 0 1.15 1.15 0 1 1 2.3 0z|=M6.15 12a1.15 1.15 0 1 1-2.3 0 1.15 1.15 0 1 1 2.3 0z|=M6.15 17.5a1.15 1.15 0 1 1-2.3 0 1.15 1.15 0 1 1 2.3 0z',
  locate:'M5.25 5.9l13.1 4.95c.55.2.5 1-.05 1.15l-5.35 1.45-1.95 5.15c-.2.55-1 .5-1.15-.05L4.6 6.55c-.1-.4.25-.8.65-.65z',
  link:'M10 8l2.6-2.6a4.25 4.25 0 0 1 6 6L16 14|M14 16l-2.6 2.6a4.25 4.25 0 0 1-6-6L8 10|M9.25 14.75l5.5-5.5',
  copy:'M11 8.5h6.5a2.5 2.5 0 0 1 2.5 2.5v6.5a2.5 2.5 0 0 1-2.5 2.5h-6.5a2.5 2.5 0 0 1-2.5-2.5v-6.5a2.5 2.5 0 0 1 2.5-2.5z|M15.5 8.25V6.5A2.5 2.5 0 0 0 13 4H6.5A2.5 2.5 0 0 0 4 6.5V13a2.5 2.5 0 0 0 2.5 2.5h1.75',
  attach:'M19.25 11.25l-7.5 7.5a4.75 4.75 0 0 1-6.7-6.7l7.9-7.9a3.15 3.15 0 0 1 4.45 4.45l-7.7 7.7a1.55 1.55 0 0 1-2.2-2.2l6.9-6.9',
  shell:'M6 7l5 5-5 5|M12.5 17.5H18',
  arrow:'M5 12h13.75|M12.75 6l6 6-6 6',
  trash:'M4.75 7h14.5|M9 7V5.5A1.5 1.5 0 0 1 10.5 4h3A1.5 1.5 0 0 1 15 5.5V7|M6.25 7l.75 10.7A2.5 2.5 0 0 0 9.5 20h5a2.5 2.5 0 0 0 2.5-2.3L17.75 7|M9.9 10.5l.2 6|M12 10.5v6|M14.1 10.5l-.2 6',
  grid:'M6 4.25h3a1.75 1.75 0 0 1 1.75 1.75v3a1.75 1.75 0 0 1-1.75 1.75h-3a1.75 1.75 0 0 1-1.75-1.75v-3a1.75 1.75 0 0 1 1.75-1.75z|M6 13.25h3a1.75 1.75 0 0 1 1.75 1.75v3a1.75 1.75 0 0 1-1.75 1.75h-3a1.75 1.75 0 0 1-1.75-1.75v-3a1.75 1.75 0 0 1 1.75-1.75z|M15 4.25h3a1.75 1.75 0 0 1 1.75 1.75v3a1.75 1.75 0 0 1-1.75 1.75h-3a1.75 1.75 0 0 1-1.75-1.75v-3a1.75 1.75 0 0 1 1.75-1.75z|M15 13.25h3a1.75 1.75 0 0 1 1.75 1.75v3a1.75 1.75 0 0 1-1.75 1.75h-3a1.75 1.75 0 0 1-1.75-1.75v-3a1.75 1.75 0 0 1 1.75-1.75z',
  pr:'M8.5 6.5a2 2 0 1 1-4 0 2 2 0 1 1 4 0z|M8.5 17.5a2 2 0 1 1-4 0 2 2 0 1 1 4 0z|M19.5 17.5a2 2 0 1 1-4 0 2 2 0 1 1 4 0z|M6.5 8.5v7|M12 6.5h3a2.5 2.5 0 0 1 2.5 2.5v6.5|M13.75 4.5l-2 2 2 2',
  branch:'M4.5 12h2.9a3 3 0 0 0 2.45-1.3l2.05-3a3 3 0 0 1 2.45-1.3H19|M4.5 12h2.9a3 3 0 0 1 2.45 1.3l2.05 3a3 3 0 0 0 2.45 1.3H19|M16.5 3.75 19.15 6.4 16.5 9.05|M16.5 14.95l2.65 2.65-2.65 2.65',
  ring:'M16.1 12a4.1 4.1 0 1 1-8.2 0 4.1 4.1 0 1 1 8.2 0z',
  wbF:'=M6.25 4.5h1.25a1 1 0 0 1 1 1v13a1 1 0 0 1-1 1H6.25A3 3 0 0 1 3.25 16.5v-9a3 3 0 0 1 3-3z|=M11.25 4.5h6.5a3 3 0 0 1 3 3v2.75a1 1 0 0 1-1 1h-8.5a1 1 0 0 1-1-1V5.5a1 1 0 0 1 1-1z|=M11.25 12.75h8.5a1 1 0 0 1 1 1v2.75a3 3 0 0 1-3 3h-6.5a1 1 0 0 1-1-1v-4.75a1 1 0 0 1 1-1z',
  noteF:'=M7.25 3.75h9.5a4 4 0 0 1 4 4v8.5a4 4 0 0 1-4 4h-9.5a4 4 0 0 1-4-4v-8.5a4 4 0 0 1 4-4z|~M7.75 9h8.5|~M7.75 12.25h8.5|~M7.75 15.5h5',
  trayF:'=M3.75 13.4 6 7.05A3 3 0 0 1 8.83 5.05h6.34A3 3 0 0 1 18 7.05l2.25 6.35v2.85a2.75 2.75 0 0 1-2.75 2.75h-11a2.75 2.75 0 0 1-2.75-2.75z|M3.75 13.4 6 7.05A3 3 0 0 1 8.83 5.05h6.34A3 3 0 0 1 18 7.05l2.25 6.35v2.85a2.75 2.75 0 0 1-2.75 2.75h-11a2.75 2.75 0 0 1-2.75-2.75z|~M3.75 13.4h4.35c.5 0 .8.3.95.7a3.1 3.1 0 0 0 5.9 0c.15-.4.45-.7.95-.7h4.35',
  boxF:'=M12 2.9l8.2 4.5v9.2L12 21.1l-8.2-4.5V7.4z|~M4.5 7.75 12 11.9l7.5-4.15|~M12 11.9v8.5|~M8.2 5.7l7.55 4.15',
  loopF:'M3.75 11.5v-.75A3.5 3.5 0 0 1 7.25 7.25h9|M20.25 12.5v.75a3.5 3.5 0 0 1-3.5 3.5h-9|=M16.25 4.2v6.1a.5.5 0 0 0 .8.4l3.9-3.05a.5.5 0 0 0 0-.8l-3.9-3.05a.5.5 0 0 0-.8.4z|=M7.75 13.7v6.1a.5.5 0 0 1-.8.4l-3.9-3.05a.5.5 0 0 1 0-.8l3.9-3.05a.5.5 0 0 1 .8.4z',
  recordF:'=M20.5 12a8.5 8.5 0 1 1-17 0 8.5 8.5 0 1 1 17 0z|~M12 7.5V12l3 2',
  pen:'M14.3 6.2l3.5 3.5|M16.05 4.45a1.75 1.75 0 0 1 2.5 0l1 1a1.75 1.75 0 0 1 0 2.5L9.25 18.25 4.75 19.25l1-4.5z',
  turn:'M4.5 5.5v5.25a3 3 0 0 0 3 3H19|M14.75 9.25l4.5 4.5-4.5 4.5',
  arch:'M4.65 4.5h14.7a1.4 1.4 0 0 1 1.4 1.4v1.45a1.4 1.4 0 0 1-1.4 1.4h-14.7a1.4 1.4 0 0 1-1.4-1.4v-1.45a1.4 1.4 0 0 1 1.4-1.4z|M4.75 8.75v8.5a2.5 2.5 0 0 0 2.5 2.5h9.5a2.5 2.5 0 0 0 2.5-2.5v-8.5|M10 12.5h4',
  bellOff:'M12 4c-3.3 0-5.5 2.5-5.5 5.7v2.6c0 .9-.35 1.55-.95 2.3l-.7.9c-.4.55-.05 1.25.6 1.25h13.1c.65 0 1-.7.6-1.25l-.7-.9c-.6-.75-.95-1.4-.95-2.3V9.7C17.5 6.5 15.3 4 12 4z|M9.9 19.25c.45.6 1.2 1 2.1 1s1.65-.4 2.1-1|M4.25 4.25l15.5 15.5',
  webwin:'M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|M3.5 9h17|=M6.75 7.9a.85.85 0 1 1 0-1.7.85.85 0 0 1 0 1.7z|=M9.5 7.9a.85.85 0 1 1 0-1.7.85.85 0 0 1 0 1.7z',
  photo:'M6.25 5h11.5a2.75 2.75 0 0 1 2.75 2.75v8.5a2.75 2.75 0 0 1-2.75 2.75h-11.5a2.75 2.75 0 0 1-2.75-2.75v-8.5a2.75 2.75 0 0 1 2.75-2.75z|=M9.9 9.7a1.5 1.5 0 1 1-3 0 1.5 1.5 0 0 1 3 0z|=M4.25 17.25l3.9-3.9a1.25 1.25 0 0 1 1.7-.05l1.65 1.45 3.35-3.5a1.25 1.25 0 0 1 1.8 0l3.1 3.25v2.25a1.5 1.5 0 0 1-1.5 1.5H5.5z',
  wave:'M5 10.5v3|M8.5 8v8|M12 4.75v14.5|M15.5 8v8|M19 10.5v3',
  hist:'M4.75 11.25A7.75 7.75 0 1 1 7.15 17.7|=M2.5 10.5h4.6a.45.45 0 0 1 .35.75l-2.3 2.7a.45.45 0 0 1-.7 0l-2.3-2.7a.45.45 0 0 1 .35-.75z|M12.5 7.75V12l2.75 1.9',
  folder:'M3.5 8.25V7.5a2.5 2.5 0 0 1 2.5-2.5h3.1c.7 0 1.35.25 1.85.75l.9.85c.5.45 1.15.7 1.85.7H18a2.5 2.5 0 0 1 2.5 2.5v6.7a2.5 2.5 0 0 1-2.5 2.5H6a2.5 2.5 0 0 1-2.5-2.5z|M3.5 10h17',
  talk:'M6.75 4.5h10.5A2.75 2.75 0 0 1 20 7.25v7A2.75 2.75 0 0 1 17.25 17H12.1l-3.25 3c-.3.3-.85.05-.85-.35V17H6.75A2.75 2.75 0 0 1 4 14.25v-7A2.75 2.75 0 0 1 6.75 4.5z',
  wbRefresh:'M19.4 9.6A7.9 7.9 0 1 0 19.9 12.5|M19.75 5v4.75H15',
  wbPin:'M8.75 4h6.5|M9.75 4v5.25c0 .45-.2.85-.55 1.15L7.5 11.9c-.5.45-.75 1.05-.75 1.7v.65h10.5v-.65c0-.65-.25-1.25-.75-1.7l-1.7-1.5a1.5 1.5 0 0 1-.55-1.15V4|M12 14.5V20',
  wbUnpin:'M8.75 4h6.5|M14.25 4v5.25c0 .45.2.85.55 1.15l1.7 1.5c.45.4.7.9.75 1.45|M9.3 10.3 7.5 11.9c-.5.45-.75 1.05-.75 1.7v.65h6.6|M12 14.5V20|M4 4l16 16',
  compose:'M12.25 5h-5.5A2.75 2.75 0 0 0 4 7.75v9.5A2.75 2.75 0 0 0 6.75 20h9.5A2.75 2.75 0 0 0 19 17.25v-5.5|M10.25 11.25l7.6-7.6a1.65 1.65 0 0 1 2.35 0 1.65 1.65 0 0 1 0 2.35l-7.6 7.6-3 .65z',
  shield:'=M12 3.5L19.08 6.1V11.53C19.08 16.01 15.54 19.08 12 20.5C8.46 19.08 4.92 16.01 4.92 11.53V6.1ZM13.77 6.69L8.46 13.3H11.76L10.47 17.78L15.66 10.82H12.47Z'
});
Object.assign(SG3I,{
  perm:'=M12 3.5L19.08 6.1V11.53C19.08 16.01 15.54 19.08 12 20.5C8.46 19.08 4.92 16.01 4.92 11.53V6.1ZM13.77 6.69L8.46 13.3H11.76L10.47 17.78L15.66 10.82H12.47Z',
  eng:'=M12 3.4C12.8 8.93 15.07 11.2 20.6 12C15.07 12.8 12.8 15.07 12 20.6C11.2 15.07 8.93 12.8 3.4 12C8.93 11.2 11.2 8.93 12 3.4z',
  use:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z|M12 12 8.9 8.3|=M7.94 14.7a0.62 0.62 0 1 1-1.24 0 0.62 0.62 0 1 1 1.24 0z|=M7.24 11.53a0.62 0.62 0 1 1-1.24 0 0.62 0.62 0 1 1 1.24 0z|=M12.62 6.6a0.62 0.62 0 1 1-1.24 0 0.62 0.62 0 1 1 1.24 0z|=M16.09 7.86a0.62 0.62 0 1 1-1.24 0 0.62 0.62 0 1 1 1.24 0z|=M18 11.53a0.62 0.62 0 1 1-1.24 0 0.62 0.62 0 1 1 1.24 0z|=M17.3 14.7a0.62 0.62 0 1 1-1.24 0 0.62 0.62 0 1 1 1.24 0z|=M13.35 12a1.35 1.35 0 1 1-2.7 0 1.35 1.35 0 1 1 2.7 0z',
  look:'M15.6 12a3.6 3.6 0 1 1-7.2 0 3.6 3.6 0 1 1 7.2 0z|M12 5.25L12 3.25|M16.77 7.23L18.19 5.81|M18.75 12L20.75 12|M16.77 16.77L18.19 18.19|M12 18.75L12 20.75|M7.23 16.77L5.81 18.19|M5.25 12L3.25 12|M7.23 7.23L5.81 5.81',
  noti:'M12 4c-3.3 0-5.5 2.5-5.5 5.7v2.6c0 .9-.35 1.55-.95 2.3l-.7.9c-.4.55-.05 1.25.6 1.25h13.1c.65 0 1-.7.6-1.25l-.7-.9c-.6-.75-.95-1.4-.95-2.3V9.7C17.5 6.5 15.3 4 12 4z|M9.9 19.25c.45.6 1.2 1 2.1 1s1.65-.4 2.1-1',
  mac:'M5.25 4.5h13.5a2.25 2.25 0 0 1 2.25 2.25v7.5a2.25 2.25 0 0 1-2.25 2.25h-13.5a2.25 2.25 0 0 1-2.25-2.25v-7.5a2.25 2.25 0 0 1 2.25-2.25z|=M9.9 16.5h4.2l.35 2.25h1.05a.7.7 0 0 1 0 1.4h-7a.7.7 0 0 1 0-1.4h1.05z',
  help:'M20.25 12a8.25 8.25 0 1 1-16.5 0 8.25 8.25 0 1 1 16.5 0z|M9.7 9.85c0-1.3 1-2.15 2.35-2.15s2.3.85 2.3 2.05c0 1.7-2.3 1.8-2.3 3.5|=M13.05 16.1a1 1 0 1 1-2 0 1 1 0 1 1 2 0z'
});

for(const k in SG3I)ICON['set_'+k]=SG3I[k];
