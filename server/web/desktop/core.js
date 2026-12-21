// Desktop is a client of the same projects, inbox and receipts as the phone.
// Keep the narrow client mounted across resizes but give only one shell focus.
var studioKeys;
(function desktop(){
const mq=matchMedia('(min-width:901px)'), reduce=matchMedia('(prefers-reduced-motion: reduce)');
let node,ui,bridge,liveFeedTimer,paintTimer,toastTimer,contentRequest,inspectorRequest,terminalRequest;
const q=(selector,el=ui)=>el?.querySelector(selector), qa=(selector,el=ui)=>[...el.querySelectorAll(selector)];
const read=(key,fallback)=>{try{return JSON.parse(localStorage.getItem('plop.desktop.1.'+key))??fallback}catch{return fallback}};
function write(key,data){try{ localStorage.setItem('plop.desktop.1.'+key,JSON.stringify(data)); }catch{}}
const X={
  index:null, on:false, aux:false, offline:false, syncing:false, again:false, project:'', thread:0,
  at:-1, trail:[], tabs:[], room:null, log:null, limit:80, loading:true, loadError:'', activity:read('activity',innerHeight>=840),
  hidden:read('hidden',false), side:read('width',Math.max(245,Math.round(innerWidth*.156))), split:read('split',.5), inspect:read('inspect',true),
  subtle:read('subtle',false), folded:new Set(read('folded',[])), filter:'', find:'', tool:'', job:0,
  tab:read('inspector','preview'), file:'', panel:null, patch:null, trailFiles:[], folder:'', fileData:null,
  device:read('device','phone'), meta:read('meta',true), compare:false, pin:false, locate:false,
  activePanel:'main', term:null, terms:null, owner:0, popup:null, focused:null, fetchSeq:0, contentSeq:0, panelSeq:0,
  drafts:new Map(), positions:new Map(), pending:new Set(), decisions:new Set()
};
const phases={run:'하는 중',me:'내 차례',wait:'기다림',apply:'적용 대기',later:'나중에',new:'새 결과',done:'완료'};
const ids=()=>X.index?.items||[], item=n=>ids().find(r=>r.id===Number(n));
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
 if(['run','me','new','apply','later','wait','done'].includes(v))return v;
 if(v==='c'||v==='doing')return 'run';
 if(v==='w'||v==='todo')return 'wait';
 if(/^(내 차례|확인|asked|ask|needs_input)/.test(v))return 'me';
 if(/^(하는 중|running|planning|작업 중)/.test(v))return 'run';
 if(/^(새 결과|새 소식|fresh)/.test(v))return 'new';
 return /^(대기|기다|나중|queued|paused|blocked|waiting|멈춤)/.test(v)?'wait':'done'
}
// Geometry and timing match KStatusMark and KSpinRing on iOS.
function mark(v,count){
 const k=statusOf(v), name=phases[k]+(count!=null?' '+count+'개':'');
 const kind=['apply','later'].includes(k)?'wait':k;
 return `<span class="state" role="img" data-state="${kind}" aria-label="${name}" title="${name}">${kind==='run'?'<svg viewBox="0 0 12 12" aria-hidden="true"><circle cx="6" cy="6" r="5" stroke-width="1.5" stroke-linecap="round" stroke-dasharray="22.81 31.416"/></svg>':'<i></i>'}${count!=null?' <span>'+count+'</span>':''}</span>`
}
function summary(rows,exclude=''){
 const counts={me:0,run:0,new:0,wait:0};
 for(const r of rows){const k=statusOf(r.phase);if(k!=='done')counts[['apply','later'].includes(k)?'wait':k]++}
 return Object.entries(counts).filter(([k,v])=>k!==exclude&&v>0).map(([k,v])=>mark(k,v)).join('')
}
function agent(a,brief=false){
 const k=aiK(a),name=AIN[k]||a||'자동';
 return `<span class="aiName" title="${esc(a||name)}"><i style="--ai:${AIC[k]||'var(--faint)'}"></i>${brief?'':esc(name)}</span>`
}
function setHtml(el,s){
 if(typeof el==='string')el=q(el);
 if(!el||el._html===s)return false;
 const active=ui.activeElement,token=el.contains(active)?active.dataset.focus:null,scroll=el.scrollTop,left=el.scrollLeft;
 el.innerHTML=s;el._html=s;
 el.scrollTop=scroll;el.scrollLeft=left;
 if(token)qa('[data-focus]',el).find(k=>k.dataset.focus===token)?.focus({preventScroll:true});
 return true
}
function message(s){
 if(!ui)return;
 const n=q('#toast');n.textContent=s;n.hidden=false;
 clearTimeout(toastTimer);toastTimer=setTimeout(()=>n.hidden=true,3600)
}
function failure(e,text='연결 실패 · 다시 시도하세요.'){
 return e?.plop&&e.message?e.message:text
}
function loadable(label='불러오는 중'){return `<div class="empty busy">${mark('run')}${esc(label)}</div>`}
function empty(label,body='',action='',name=''){
 return `<div class="empty">${name?ic(name):''}<strong>${esc(label)}</strong>${body?'<p>'+esc(body)+'</p>':''}${action}</div>`
}
const draft=()=>{const key=currentKey();if(!X.drafts.has(key))X.drafts.set(key,{text:'',files:[],engine:'',targets:[],whole:false,retry:null});return X.drafts.get(key)};
const rowsHere=()=>X.thread?ids().filter(t=>t.id===X.thread):X.project?group(X.project):ids();
const scopedJob=()=>X.job?(ids().find(t=>t.job===X.job)||item(X.owner)):item(X.thread);
const asList=v=>Array.isArray(v)?v:[];
Object.assign(ICON,{
  requestShield:'M12 2.5c-2.7 2-5.5 2.8-8 3.1V12c0 4.8 4 7.8 8 9.5 4-1.7 8-4.7 8-9.5V5.6c-2.5-.3-5.3-1.1-8-3.1z',
  superShield:'M12 2.5c-2.7 2-5.5 2.8-8 3.1V12c0 4.8 4 7.8 8 9.5 4-1.7 8-4.7 8-9.5V5.6c-2.5-.3-5.3-1.1-8-3.1z|M13.5 7l-4 5h5l-4 5',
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
  arrow:'M5 12h14M13 6l6 6-6 6'
})
