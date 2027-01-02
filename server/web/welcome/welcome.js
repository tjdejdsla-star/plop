/* plop 을 처음 만나는 창 (welcome-1222): 인사 → 준비 → AI 연결 → Mac 권한 → Chrome → 얼마나 알아서 → iPhone → 홈. 새 판으로 바꾸기와 지우기도 여기서 한다.
   장마다 그림 하나, 말 한 줄, 단추 하나. 물방울은 기다리는 장에만 나온다. 같은 화면을 둘이 연다.
   - plop 앱(mac/setup): 서버가 없을 때부터. 설치, 시스템 설정 옆 안내, 홈 열기는 앱이 맡고, 서버에 묻는 말도 앱이 대신 전한다.
   - plop 서버(/welcome/): 브라우저로 열었을 때와 "처음 안내 다시 보기". 설치는 끝났으니 AI 연결부터.
     /welcome/#ai 는 AI 연결만, /welcome/#chrome 은 Chrome 만, /welcome/#remove 는 지우기. */
(()=>{
'use strict';
const $=(s,r=document)=>r.querySelector(s),$$=(s,r=document)=>[...r.querySelectorAll(s)];
const S={en:false,env:{},step:'',ai:null,ask:'',wait:{},mac:null,skip:0,suggest:false,level:'basic',was:'',seen:false,phone:'',keep:true};
const t=(ko,en)=>S.en?en:ko,esc=s=>String(s??'').replace(/[&<>"]/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const REDUCE=matchMedia('(prefers-reduced-motion:reduce)'),NIGHT=matchMedia('(prefers-color-scheme:dark)');

/* ---------- 앱과 서버 ---------- */
const MAC=window.webkit?.messageHandlers?.plop;
const native=(act,more)=>MAC?MAC.postMessage({act,...more}):Promise.resolve(null);
async function api(path,body){
 if(MAC){const r=await native('api',{path,body:body===undefined?null:JSON.stringify(body)});if(!r||!r.status||r.status>=400)throw Error(path+' '+(r&&r.status));return JSON.parse(r.text||'null')}
 const r=await fetch(path,body===undefined?{cache:'no-store'}:{method:'POST',headers:{'Content-Type':'application/json','X-Plop-Settings':'direct'},body:JSON.stringify(body)});
 if(!r.ok){const e=Error(path+' '+r.status);e.say=(await r.json().catch(()=>null))?.error;throw e}   // say: 서버가 사람에게 하는 말
 return r.json()
}
async function env(){
 if(MAC)return native('env');
 const say=await api('/i18n').catch(()=>null);
 return{lang:say?.lang||navigator.language,mode:{'#remove':'remove','#ai':'ai','#chrome':'chrome'}[location.hash]||'resume'}
}
/* plop 을 지운다. 브라우저에서는 서버에 맡기고, 그 서버가 꺼질 때까지 지켜본다 */
async function drop(){
 if(MAC)return!!(await native('remove',{keep:S.keep}))?.ok;
 try{await api('/remove',{keep:S.keep})}catch{return false}
 for(let i=0;i<60;i++){await wait(500);if(!await fetch('/health',{cache:'no-store'}).then(()=>1,()=>0))return true}
 return false
}
/* 앱이 부른다: 설치 스크립트가 한 걸음 나아갈 때마다, macOS 가 권한을 묻는 창에서 거부를 눌렀을 때(denied), 서버를 다 기다렸을 때(ready) */
const heard=[];let hear=()=>{};
window.plopStep=(name,pane)=>{if(name==='denied'){if(S.pending&&(!pane||pane===S.pending))ACT.skip();return}if(name==='ready')return start();heard.push(name);hear()};

/* ---------- 그림 ---------- */
const IC={back:'M14.5 5.500 8 12l6.500 6.500',check:'M5 12.500l4.500 4.500L19 7.500',chev:'M7 10l5 5 5-5',x:'M6.500 6.500l11 11M17.500 6.500l-11 11',ring:'M12 4.200a7.800 7.800 0 1 0 0 15.600 7.800 7.800 0 1 0 0-15.600',
 phone:'M8.500 3h7a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-7a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2zM11 18h2',shield:'=M12 2.300 20 5.200v6.100c0 5-3.300 8.700-8 10.400-4.700-1.700-8-5.400-8-10.400V5.200zM12.800 6.500 8.300 13h3l-.700 4.500L15.500 11h-3.200z'};
const ic=(n,z=20,w=1.6)=>`<svg width="${z}" height="${z}" viewBox="0 0 24 24" fill="none" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${IC[n][0]==='='?`<path fill="currentColor" fill-rule="evenodd" d="${IC[n].slice(1)}"/>`:`<path stroke="currentColor" d="${IC[n]}"/>`}</svg>`;
const spin='<svg class="sp" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" aria-hidden="true"><path d="M12 3.500a8.500 8.500 0 1 1-8.200 6.300"/></svg>';
const btn=(a,label,cls='sm',v='',more='')=>`<button type="button" class="${cls}" data-a="${a}"${v!==''?` data-v="${v}"`:''}${more?' '+more:''}>${label}</button>`;
const yes=(ko,en)=>`<span class="st">${ic('check',17,2)}${t(ko,en)}</span>`;

/* ---------- 차례 ---------- */
let run=0;const STOP={},wait=ms=>new Promise(r=>setTimeout(r,ms));
/* 다른 장으로 넘어가면 앞 장에서 기다리던 일은 거기서 그친다 */
function flow(fn){const me=++run,ok=async p=>{const v=await(typeof p==='number'?wait(p):p);if(me!==run)throw STOP;return v};return fn(ok).catch(e=>{if(e!==STOP)throw e})}

/* ---------- 물방울: 기다리는 장에만. 홈에서 일할 때처럼 천천히 꼬리를 문다 (../desktop/live.js) ---------- */
const sea=(()=>{
 const cv=$('#sea'),w=liveWater(),on=document.body.classList;
 let paint=null,flat=null,W=0,H=0,load=waterLoad(),u=1,zone=null,x=0,y=0,raf=0,last=0,out=0;
 try{paint=waterGL(cv,()=>{paint=null;fall()})}catch{paint=null}
 if(paint?.soft)load.soft();if(paint)paint.ready.then(wake);else fall();
 function fall(){if(flat)return;cv.hidden=true;flat=document.createElement('div');flat.id='flat';cv.after(flat);wake()}   // 물을 그리지 못하는 Mac: 점 여섯이 대신 돈다
 const still=()=>REDUCE.matches||!paint;
 const aim=()=>{const z=zone.getBoundingClientRect();return{x:z.left+z.width/2,y:z.top+z.height/2,r:Math.max(24,Math.min(60,z.height*.36,z.width*.4))}};
 function size(){const a=innerWidth,b=innerHeight;W=a;H=b;const x=Math.round(a*load.d),y=Math.round(b*load.d);if(!load.slow&&(cv.width!==x||cv.height!==y)){cv.width=x;cv.height=y}}
 function wake(){if(zone&&!raf)raf=requestAnimationFrame(frame)}
 function frame(now){
  raf=0;if(document.hidden||!zone){last=0;return}
  if(load.early(now,last)){raf=requestAnimationFrame(frame);return}
  const ms=now-last,dt=last?Math.min(load.slow?.1:.05,ms/1000||.016):.016;if(last&&!still())load.tick(ms);
  last=now;size();
  const z=aim(),e=still()?1:1-Math.exp(-dt*9),was=u;x+=(z.x-x)*e;y+=(z.y-y)*e;u+=(z.r/62-u)*e;
  if(u!==was)w.carry(w.V.home.x*was/u,w.V.home.y*was/u);   // 크기가 바뀌어도 제자리에서 커진다
  w.V.home.x=x/u;w.V.home.y=y/u;w.V.bead=10/u;Object.assign(w.V.box,{l:0,r:W/u,t:30/u,b:(H-20)/u});
  if(still())w.still(x/u,y/u,62);else w.advance(dt,.1);
  if(paint)paint(w,{unit:u,dpr:load.d,only:load.slow?{w:W,h:H}:null,dark:NIGHT.matches,paper:NIGHT.matches?29:255,say:null,warm:false});
  else Object.assign(flat.style,{left:x-z.r+'px',top:y-z.r+'px',width:z.r*2+'px',height:z.r*2+'px'});
  if(still())last=0;else raf=requestAnimationFrame(frame)
 }
 addEventListener('resize',wake);document.addEventListener('visibilitychange',wake);REDUCE.addEventListener('change',wake);NIGHT.addEventListener('change',wake);
 return{
  /* 한 점에서 맺혀 고리로 열린다. 기다리던 장에서 이어 왔으면 돌던 그대로 둔다 */
  think(el){
   clearTimeout(out);if(on.contains('wait'))return;
   on.add('wait');zone=el;const z=aim();x=z.x;y=z.y;u=z.r/62;last=0;w.mood('idle');w.still(x/u,y/u,0);w.mood('work');wake()
  },
  /* 다 기다렸다: 글과 함께 스르르 */
  rest(){if(!on.contains('wait'))return;on.remove('wait');out=setTimeout(()=>{zone=null},180)}
 }
})();

/* ---------- 한 장 ---------- */
const MARK=['ai','mac','chrome','level','phone'],WAITS=['wait','install','bye'];let suT=0;
const only=()=>['ai','chrome'].includes(S.env.mode);
const marks=()=>only()?[]:MARK.filter(m=>m==='chrome'?S.web:m==='ai'||m==='level'||S.here!==false);   // 다른 기기의 브라우저에서는 이 Mac 의 권한과 Chrome, QR 을 다룰 수 없다
const next=k=>{const m=marks(),i=m.indexOf(k);return m[i+1]||'home'},prev=k=>marks()[marks().indexOf(k)-1];
function su(step,v,quick){
 const el=$('#su'),inn=$('.in',el),k=marks().indexOf(step),waits=WAITS.includes(step);
 if(S.step==='mac'&&step!=='mac'){S.pending='';S.stop?.();S.stop=null;native('front')}
 S.step=step;clearTimeout(suT);if(!waits)sea.rest();
 const put=()=>{
  el.dataset.step=step;
  $('.top',el).innerHTML=`<div class="l">${k>0?btn('go',ic('back',20,1.8),'ib',prev(step),`aria-label="${t('뒤로','Back')}"`):''}</div>${k>=0?`<div class="mk" role="img" aria-label="${t(`${k+1}단계, 모두 ${marks().length}단계`,`Step ${k+1} of ${marks().length}`)}">${marks().map((m,i)=>`<i class="${i<k?'d':i===k?'c':''}"></i>`).join('')}</div>`:''}<div class="r">${step==='hello'?btn('langs',`${S.en?'English':'한국어'}${ic('chev',15,2)}`,'lang','','aria-haspopup="menu"'):S.seen&&k>=0?btn('leave',ic('x',20,1.8),'ib','',`aria-label="${t('닫기','Close')}"`):''}</div>`;
  inn.innerHTML=`<div class="words">${v.face?`<svg class="face" width="${v.face}" height="${v.face}" aria-hidden="true"><use href="#ap"/></svg>`:''}<h2 tabindex="-1">${v.h}</h2>${v.bar?'<div class="bar4"><i></i></div>':''}${v.p!=null?`<p role="status">${v.p}</p>`:''}</div>${v.body!=null?`<div class="body">${v.body}</div>`:''}${v.foot!=null?`<div class="foot">${v.foot}</div>`:''}`;
  if(v.body!=null)drawn.set($('.body',inn),v.body);if(v.foot!=null)drawn.set($('.foot',inn),v.foot);
  inn.classList.remove('out');if(waits)sea.think($('.zone',el))
 };
 if(quick||REDUCE.matches){put();return Promise.resolve()}
 inn.classList.add('out');return new Promise(r=>{suT=setTimeout(()=>{put();r()},110)})
}
const words=(h,p)=>{const a=$('.words h2'),b=$('.words p');if(a&&h!=null)a.textContent=h;if(b&&p!=null)b.textContent=p};
/* 달라졌을 때만 다시 그린다. innerHTML 로 견주면 브라우저가 고쳐 적은 글과 늘 달라, 지켜볼 때마다 다시 그려져 그 사이 누른 단추가 버려진다 */
const drawn=new WeakMap(),draw=(el,html)=>{if(el&&drawn.get(el)!==html){drawn.set(el,html);el.innerHTML=html}};
const foot=html=>draw($('.foot'),html);
/* 그림(scene.js)과 줄. 나눠 그려야 아래의 줄이 바뀌어도 그림이 처음부터 다시 움직이지 않는다 */
const duo=(pic,under)=>`<div class="pic">${pic}</div><div class="under">${under}</div>`;
const suDuo=async(ok,step,v,pic,under)=>{await ok(su(step,{...v,body:duo(pic,under)}));drawn.set($('.pic'),pic);drawn.set($('.under'),under)};
const drawDuo=(pic,under)=>{draw($('.pic'),pic);draw($('.under'),under)};
/* 홈으로 간다. 앱을 제자리에 놓고 여는 데 시간이 걸리면 그동안 기다리는 장을 보인다 */
const leave=()=>{MAC?native('home'):location.replace('/');flow(async ok=>{await ok(500);await ok(su('wait',{h:t('plop 을 열고 있어요','Opening plop')}))})};

/* ---------- 준비: 세 걸음 ---------- */
const step=i=>{const b=$('.bar4 i');if(b){b.style.transition='width .32s cubic-bezier(.4,0,.3,1)';b.style.width=i*100+'%'}};
const creep=(i,sec)=>{const b=$('.bar4 i');if(b){b.style.transition=`width ${sec}s cubic-bezier(.1,.7,.2,1)`;b.offsetWidth;b.style.width=i*100+'%'}};   // 얼마나 걸릴지 모르는 동안 조금씩
/* parts: [글, 끝나기를 기다리는 약속, 어림 시간(초)] */
async function parts(ok,list){
 for(let n=0;n<list.length;n++){
  const[say,job,sec]=list[n],[x]=await ok(Promise.all([(words(null,say),creep((n+.92)/list.length,sec),job()),wait(620)]));
  if(x&&x.fail)return x;
  step((n+1)/list.length);await ok(340)
 }
 return{}
}
/* 설치 스크립트의 걸음을 기다린다. 멈추면 까닭을 들고 바로 돌아온다 */
let job=null;
const reach=(...names)=>Promise.race([job,new Promise(r=>{const look=()=>{if(heard.some(x=>names.includes(x)))r({})};const was=hear;hear=()=>{was();look()};look()})]);
function begin(){heard.length=0;hear=()=>{};job=native('install',{lang:S.en?'en':'ko'}).then(r=>r&&r.ok?{}:{fail:r&&r.why||'copy',log:r&&r.log||''})}
/* 멈춘 까닭: [제목, 할 일]. 이름은 install.command 의 @plop fail 과 같다 */
const WHY={
 space:[['저장 공간이 부족해요','Not enough space'],['1GB 를 비우고 다시 눌러 주세요','Free up 1 GB, then try again']],
 agents:[['Mac 암호가 필요해요','Your Mac password is needed'],['로그인할 때 plop 이 켜지게 등록해요','It lets plop start when you log in']],
 register:[['로그인 항목에서 plop 을 켜 주세요','Turn on plop in Login Items'],['시스템 설정 > 일반에 있어요','It’s in System Settings > General']],
 mac:[['이 Mac 에서는 plop 이 돌지 않아요','plop doesn’t run on this Mac'],['macOS 13 이상이 필요해요','It needs macOS 13 or later']],
 import:[['쓰던 기록을 옮기지 못했어요','Couldn’t move your history'],['쓰던 plop 은 그대로예요. 다시 눌러 주세요','Your plop is unchanged. Please try again']],
 start:[['plop 이 켜지지 않았어요','plop didn’t start'],['다시 눌러 주세요','Please try again']],
 copy:[['파일을 넣지 못했어요','Couldn’t copy the files'],['다시 눌러 주세요','Please try again']],
 remove:[['plop 을 지우지 못했어요','Couldn’t remove plop'],['다시 눌러 주세요','Please try again']]
};
WHY.config=WHY.copy;

/* ---------- AI ---------- */
const AIS=[{id:'claude',c:'#d97757',n:['Claude','Claude'],s:['Claude 구독으로 써요','Uses your Claude plan']},{id:'codex',c:'#10a37f',n:['Codex','Codex'],s:['ChatGPT 구독으로 써요','Uses your ChatGPT plan']},{id:'gemini',c:'#7d8cf6',n:['Gemini','Gemini'],s:['Google 계정으로 써요','Uses your Google account']},{id:'local',c:'#9a9a9a',n:['Mac 안의 AI','AI on this Mac'],s:['구독 없이 써요','No plan needed']}];
const aiOf=id=>(S.ai||{})[id]||{state:'none'},on=()=>AIS.filter(a=>aiOf(a.id).state==='ready');
async function loadAI(scan){const d=await api(scan?'/engines/scan':'/engines',scan?{}:undefined),c=d.connect||d;S.ai=Object.fromEntries((c.tools||[]).map(x=>[x.id,x]));S.scanned=!!c.at;for(const k in S.wait)if(aiOf(k).state==='ready'||(!aiOf(k).busy&&Date.now()-S.wait[k]>6000))delete S.wait[k]}
const doing=id=>S.wait[id]||aiOf(id).busy;
const aiSay=a=>{const x=aiOf(a.id),b=doing(a.id);
 if(x.state!=='ready'&&b)return x.busy==='install'||(!x.busy&&x.action?.do==='install')?t('설치하는 중','Installing'):a.id==='codex'?t('ChatGPT 앱에서 로그인해 주세요','Sign in from the ChatGPT app'):t('브라우저에서 로그인해 주세요','Sign in from your browser');
 return x.state!=='ready'&&x.note?t(x.note,x.note):t(...a.s)};
const aiEnd=(a,first)=>{const x=aiOf(a.id),d=x.action?.do;
 return x.state==='ready'?yes('연결됨','Connected'):doing(a.id)?`<span class="st">${spin}</span>`:btn('ai',d==='login'?t('로그인','Sign in'):d==='install'?t('설치','Install'):t('받기','Get'),first?'sm dk1':'sm',a.id)};
const aiList=()=>{const none=!on().length,list=AIS.filter(a=>a.id!=='local'||aiOf('local').state==='ready'||none);
 return`<div class="card">${list.map((a,i)=>`<div class="row" data-ai="${a.id}"><i class="dot" style="background:${a.c}"></i><div><b>${t(...a.n)}</b><small>${esc(aiSay(a))}</small></div><span class="end">${aiEnd(a,none&&!i)}</span></div>`).join('')}</div>`+(S.join?`<div class="alt">${btn('go',t('다른 컴퓨터의 plop 쓰기','Use plop on another computer'),'tx','join')}</div>`:'')};
const aiWords=()=>on().length?[S.first?t('이제 맡길 수 있어요','You’re ready'):t('AI를 연결해 주세요','Connect your AIs'),t('하나만 있어도 돼요','One is enough')]:[t('AI 하나만 연결해 주세요','Connect one AI'),t('쓰고 있는 것을 고르세요','Pick one you already use')];
const aiFoot=()=>{const say=only()?t('완료','Done'):t('계속','Continue');return on().length?btn('go',say,'go',next('ai')):btn('go',t('나중에','Later'),'tx',next('ai'))+btn('go',say,'go',next('ai'),'disabled')};
const aiPic=()=>{const mine=on();return S.join&&!mine.length?'':scene('ai',t,(mine.length?mine:AIS).map(a=>a.c),mine.length)};
function aiDraw(){if(S.step!=='ai')return;drawDuo(aiPic(),aiList());words(...aiWords());foot(aiFoot())}

/* ---------- 다른 컴퓨터의 plop 쓰기 ---------- */
/* 집에 있는 plop 의 화면을 이 컴퓨터에서 연다. 일은 그 컴퓨터가 하므로 여기에는 AI 가 없어도 된다 */
const joinWords=()=>[t('다른 컴퓨터의 plop 쓰기','Use plop on another computer'),t('일은 그 컴퓨터가 하고, 여기서는 그 화면을 열어 써요','That computer does the work. You use its screen here')];
/* 단추의 자리와 이름을 화면에 있는 그대로 적는다. 이 화면만 보고 다른 컴퓨터에서 찾아가야 한다 */
const JOIN=[
 [['일을 맡아 할 컴퓨터에서 plop 을 열어요','On the computer that will do the work, open plop'],['집에 항상 켜 두는 Mac 이나 PC 예요. 꺼져 있으면 쓸 수 없어요','A Mac or PC you leave on at home. It has to stay on']],
 [['설정 > Mac(또는 PC) > 기기로 가요','Go to Settings > Mac (or PC) > Devices']],
 [['‘다른 컴퓨터에서 이 Mac(PC) 쓰기’를 눌러요','Click “Use this Mac (PC) from another computer”']],
 [['복사된 주소를 옮겨 와 아래에 붙여 넣어요','Bring the copied address here and paste it below']]
];
const joinSteps=()=>`<ol class="card">${JOIN.map(([say,how],i)=>`<li class="row"><i class="num">${i+1}</i><div><b>${t(...say)}</b>${how?`<small>${t(...how)}</small>`:''}</div></li>`).join('')}</ol>`;
const joinFoot=busy=>btn('go',t('뒤로','Back'),'tx','ai',busy?'disabled':'')+btn('join',busy?t('연결하는 중','Connecting'):t('연결','Connect'),'go','',busy||!$('#addr')?.value.trim()?'disabled':'');

/* ---------- 이 Mac 의 권한 ---------- */
const PERMS=[{id:'files',n:['파일 및 폴더','Files & Folders'],s:['데스크탑, 문서, 다운로드를 읽어요','Reads Desktop, Documents and Downloads']},{id:'accessibility',n:['손쉬운 사용','Accessibility'],s:['앱을 대신 누르고 글자를 넣어요','Clicks and types in apps for you']},{id:'screen',n:['화면 기록','Screen Recording'],s:['화면을 보고 확인해요','Looks at the screen to check its work']}];
/* 앱을 누르는 권한은 macOS 마다 이름이 다르고, 켜기 한 번으로 안 되는 macOS(27.3 부터)에서는 여기서 묻지 않는다: 필요해지면 설정에서 켠다 */
/* 오래 걸린 요청이나 이전 장의 응답으로 지금 보고 있는 권한을 덮지 않는다. */
async function macCall(pane){
 let timer;
 const request=pane?api('/internal/direct',{action:'settings',pane}):api('/internal/direct/access');
 const timeout=new Promise(r=>{timer=setTimeout(()=>r(null),pane?15000:6000)});
 try{return await Promise.race([request.catch(()=>null),timeout,...(S.pending?[S.cancel]:[])])}
 finally{clearTimeout(timer)}
}
async function loadMac(ok){
 const m=await ok(macCall());
 if(!m?.control||typeof m.screen!=='boolean')return false;
 const folders=['desktop','documents','downloads'].map(id=>m.folders?.find(f=>f.id===id)?.ok);
 const files=m.files===true||m.disk===true||(m.files==null&&folders.every(v=>v===true));
 S.mac={files,asked:files||m.files===false||m.filesAsked===true,unknown:!files&&m.files==null,asking:m.asking,accessibility:m.accessibility===true,
  screen:m.screen,quick:m.control.quick,name:m.who?.name||'plop',legacy:m.legacyScreen};
 PERMS[1].n=[m.control.name,m.control.name];return true
}
const perms=()=>PERMS.filter(p=>S.mac.quick||p.id!=='accessibility'),left=()=>perms().filter(p=>!S.mac[p.id]);
const macPane=p=>p.id==='screen'&&!S.mac.legacy?t('화면 및 시스템 오디오 녹음','Screen & System Audio Recording'):t(...p.n);
function macHint(p,now){
 if(S.mac[p.id])return t(...p.s);
 if(S.problem===p.id)return t(`개인정보 보호 및 보안 → ${macPane(p)}`,`Privacy & Security → ${macPane(p)}`);
 if(p.id!==now)return t(...p.s);
 if(p.id==='files'&&!S.mac.asked)return t('Mac 에서 묻는 폴더별로 허용해 주세요','Allow each folder when prompted');
 const name=S.mac.name;
 return p.id==='files'?t(`‘${name}’을 펼쳐 폴더별로 켜 주세요`,`Expand “${name}” and turn on each folder`):t(`시스템 설정에서 ${name} 을 켜 주세요`,`Turn on ${name} in System Settings`)
}
const macList=now=>`<div class="card">${perms().map(p=>`<div class="row" data-perm="${p.id}"><div><b>${esc(t(...p.n))}</b><small>${esc(macHint(p,now))}</small></div><span class="end">${S.mac[p.id]?yes('켜짐','On'):p.id===now?`<span class="st">${spin}</span>`:`<span class="st" style="color:color-mix(in srgb,var(--t1) 26%,transparent)">${ic('ring',20,1.5)}</span>`}</span></div>`).join('')}</div>`;
const macFoot=now=>now?btn('skip',t('건너뛰기','Skip'),'tx')+btn('grant',t('켜기','Turn on'),'go','','disabled'):!left().length?btn('go',t('계속','Continue'),'go',next('mac')):S.skip?btn('grant',S.problem?t('다시 시도','Try again'):t('켜기','Turn on'),'tx')+btn('go',t('계속','Continue'),'go',next('mac')):btn('go',t('나중에','Later'),'tx',next('mac'))+btn('grant',t('켜기','Turn on'),'go');
const macWords=()=>!left().length?[t('권한을 모두 켰어요','Permissions are on'),t('이제 밖에서 맡겨도 멈추지 않아요','Work keeps going while you’re away')]:S.problem?[t('권한을 확인하지 못했어요','Couldn’t check access'),t('다시 시도하거나 나중에 설정할 수 있어요','Try again or set it up later')]:S.skip?[t('나머지는 나중에 켜도 돼요','You can do the rest later'),t('설정 > Mac 에 있어요','It’s in Settings > Mac')]:[t('Mac 권한을 켜 주세요','Turn on Mac permissions'),t('켜 두면 밖에서 맡겨도 멈추지 않아요','So work keeps going while you’re away')];
/* 켜는 동안에는 macOS 의 창에서 누를 자리를 보인다 */
const macPic=now=>!now?scene('mac',t):now==='files'&&!S.mac.asked?scene('allow',t):scene('set',t,esc(macPane(PERMS.find(p=>p.id===now))),esc(S.mac.name.length>12?S.mac.name.slice(0,11)+'…':S.mac.name));
const macDraw=now=>{if(S.step!=='mac')return;drawDuo(macPic(now),macList(now));foot(macFoot(now));if(!now)words(...macWords())};
/* 설정에서 늦게 켜고 돌아와도 그 줄을 갱신한다. 아직 모르는 상태를 허용으로 치지 않는다. */
async function watchMac(ok){
 for(;;){
  await ok(new Promise(r=>{S.wake=r;setTimeout(r,3000)}));
  const before=JSON.stringify(S.mac);
  if(await loadMac(ok)&&before!==JSON.stringify(S.mac)){if(S.mac[S.problem])S.problem='';macDraw()}
 }
}
async function grantMac(ok,p){
 const id=p.id,ask=id==='files'&&!S.mac.asked;
 S.pending=id;S.pass=0;S.cancel=new Promise(r=>{S.stop=()=>r(null)});
 macDraw(id);
 if(!ask)native('guide',{pane:id,label:macPane(p),name:S.mac.name});
 // macOS 의 요청이 늦게 돌아와도 그 사이 켜진 권한은 바로 알아챈다.
 let sent,failed=false,misses=0;
 macCall(id).then(answer=>{sent=answer||null});
 const until=Date.now()+30000;
 while(!S.pass&&!failed){
  await ok(new Promise(r=>{S.wake=r;setTimeout(r,700)}));
  if(S.pass)break;
  if(await loadMac(ok)){
   misses=0;
   if(S.mac[id]||ask&&!S.mac.unknown)break;
   if(ask&&sent&&S.mac.asking===false)failed=true
  }else if(++misses>=3)failed=true;
  if(sent===null||sent?.ok===false||Date.now()>=until)failed=true
 }
 S.pending='';S.stop();S.stop=null;
 native('guide',S.mac[id]&&!ask?{done:1}:{});
 if(!S.mac[id]){S.skip=1;if(failed&&!S.pass)S.problem=id}
 if(S.mac[id]){drawDuo(macPic(),macList());await ok(420)}
}

/* ---------- Chrome ---------- */
/* 확장 프로그램을 까는 세 걸음. 이은 뒤에는 이 장에서 끊거나 새 판으로 바꾼다. Chrome 이 없거나 확장을 둘 자리가 없는 컴퓨터에서는 web 이 비어 장을 건너뛴다 */
async function loadWeb(action){
 let d;try{d=await api('/internal/direct/chrome',action?{action}:undefined)}catch(e){if(action||S.web)throw e}   // 잠깐 답이 없으면 보던 대로 둔다
 S.web=d&&(d.have||d.paired)?d:null
}
const WEB=[['plop 폴더 만들기','Make the plop folder'],['개발자 모드 켜기','Turn on Developer mode'],['plop 폴더 끌어다 놓기','Drag the plop folder in']],WEBHOW=[['Mac 암호를 한 번 물어요','Asks for your Mac password once'],['열린 Chrome 화면의 오른쪽 위에 있어요','At the top right of the Chrome page that opens'],['골라져 있는 chrome-plop 을 놓고 ‘동의하고 연결’을 눌러요','Drop chrome-plop, then press “Agree and connect”']];
/* 이음: on 이어짐, old 새 판으로 바꿔야 함, off 이었지만 Chrome 이 꺼짐, 숫자는 할 걸음. 웹 스토어에 있으면 걸음은 하나고, 나머지는 Chrome 이 보여 준다 */
const webAt=()=>{const w=S.web;return w.on&&w.laid?'on':w.paired&&!w.laid?'old':w.paired&&!S.anew?'off':w.store?(w.waiting?1:0):!w.laid?0:S.went?2:1};
const webWords=()=>({on:[t('Chrome 을 연결했어요','Chrome is connected'),''],old:[t('확장 프로그램을 바꿔 주세요','Update the extension'),t('새 버전이 있어요. Mac 암호를 한 번 물어봐요','There’s a new version. Asks for your Mac password once')],
 off:[t('Chrome 이 꺼져 있어요','Chrome is closed'),t('켜면 자동으로 다시 연결돼요','It reconnects when you open Chrome')]})[webAt()]||[t('Chrome 을 연결해 주세요','Connect Chrome'),S.web.store&&S.web.waiting?S.web.here?t('연결하고 있어요','Connecting'):t('Chrome 에서 추가한 뒤 ‘동의하고 연결’을 눌러 주세요','Add it in Chrome, then press “Agree and connect”'):S.web.store||webAt()?'':t('Mac 암호를 한 번 물어요','Asks for your Mac password once')];
const webSteps=n=>`<ol class="card">${WEB.map((w,i)=>`<li class="row${i>n?' yet':''}"${i===n?' aria-current="step"':''}><i class="num">${i+1}</i><div><b>${t(...w)}</b><small>${t(...WEBHOW[i])}</small></div><span class="end">${i<n?(i?btn('webdo',t('다시 열기','Reopen'),'sm','page'):yes('만들었어요','Done')):i===n&&S.busy||i===2&&S.shown?`<span class="st">${spin}</span>`:''}</span></li>`).join('')}</ol>`;
const webPic=()=>{const n=webAt(),store=S.web.store;return typeof n!=='number'?scene('web',t,n==='on'):!n||store&&S.web.here?scene('do',t):scene(store?'add':'drop',t)};
const webUnder=()=>{const n=webAt();return typeof n==='number'?S.web.store||!n?'':webSteps(n):`<div class="card"><div class="row"><div><b>${S.cut?t('Chrome 연결을 해제할까요?','Disconnect Chrome?'):t('plop 확장 프로그램','plop extension')}</b></div><span class="end">${S.cut?btn('cut',t('취소','Cancel'),'sm','')+btn('webdo',t('해제','Disconnect'),'sm dk1','off'):(n==='on'?yes('연결됨','Connected'):'')+(only()?btn('cut',t('해제','Disconnect'),'sm','1'):'')}</span></div></div>`};
const webFoot=()=>{const n=webAt(),off=S.busy?'disabled':'',go=(cls,say)=>btn('go',say,cls,next('chrome')),later=go('tx',t('나중에','Later')),end=go('go',only()?t('완료','Done'):t('계속','Continue'));
 return n==='on'?end:n==='off'?btn('anew',t('다시 설치','Install again'),'tx')+end:later+(n==='old'?btn('webdo',t('업데이트','Update'),'go','lay',off):S.web.store?(n?S.web.here?'':btn('webdo',t('다시 열기','Reopen'),'tx','store',off):btn('webdo',S.web.here?t('연결하기','Connect'):t('Chrome 에 추가','Add to Chrome'),'go','store',off)):btn('webdo',[t('연결하기','Connect'),t('Chrome 열기','Open Chrome'),t('폴더 보기','Show folder')][n],'go',['lay','page','show'][n],off))};
const webDraw=say=>{if(S.step!=='chrome')return;drawDuo(webPic(),webUnder());foot(webFoot());const[h,p]=webWords();words(h,say||p)};

/* ---------- 얼마나 알아서 ---------- */
const LEVELS=[['basic','Basic',['처음 한 번만 묻고 기억해요','Asks once, then remembers']],['manual','Manual',['종류마다 내가 정한 대로 해요','Follows the rules you set']],['auto','Auto',['묻지 않고 해요. 설치는 AI가 먼저 검토해요','Doesn’t ask. AI reviews installs first']],['super','Super',['묻지 않고 끝까지 진행해요. 삭제와 결제는 마지막에 한 번 확인해요','Works to the end. Asks once, last, about deleting or paying']]];
const lvList=()=>`<div class="card" role="radiogroup" aria-label="${t('얼마나 알아서 할까요?','How much should it ask?')}">${LEVELS.map(([id,n,s])=>`<button type="button" class="row" role="radio" aria-checked="${S.level===id}" tabindex="${S.level===id?0:-1}" data-a="pick" data-v="${id}"><div><b>${n}${id==='super'?ic('shield',17):''}</b><small>${t(...s)}</small></div><span class="end" style="width:20px;color:var(--t1)">${S.level===id?ic('check',20,2):''}</span></button>`).join('')}</div>` + (S.seen?'':`<div class="card" style="margin-top:12px"><div class="row"><div><b>${t('메모 먼저 찾아오기','Find notes for me')}</b><small>${t('매일 관련 자료를 찾아요. AI 크레딧을 써요.','Finds relevant material daily. Uses AI credits.')}</small></div><button type="button" class="sw" role="switch" data-a="suggest" aria-checked="${S.suggest}" aria-label="${t('메모 먼저 찾아오기','Find notes for me')}"></button></div></div>`);

/* ---------- iPhone ---------- */
/* 가운데가 이어진 점과 둥근 눈으로 그린 QR */
function qr(text){
 const q=qrcode(0,'M');q.addData(text);q.make();const n=q.getModuleCount(),eye=(x,y)=>(x<7&&y<7)||(x>=n-7&&y<7)||(x<7&&y>=n-7);let d='',e='';
 for(let y=0;y<n;y++)for(let x=0;x<n;x++)if(q.isDark(y,x)&&!eye(x,y))d+=`M${x+.06} ${y+.5}a.44 .44 0 1 0 .88 0a.44 .44 0 1 0-.88 0z`;
 for(const[x,y]of[[0,0],[n-7,0],[0,n-7]])e+=`<rect x="${x+.5}" y="${y+.5}" width="6" height="6" rx="1.9" fill="none" stroke="currentColor"/><rect x="${x+2}" y="${y+2}" width="3" height="3" rx="1" fill="currentColor"/>`;
 return`<svg viewBox="0 0 ${n} ${n}" aria-hidden="true"><path fill="currentColor" d="${d}"/>${e}</svg>`
}
/* 앱이 없는 iPhone 도 카메라만으로 열리게 웹 주소에 짝 표를 싣는다. # 뒤는 서버로 가지 않는다 */
const pairText=(p,web)=>web?web.replace(/\/+$/,'')+'/#'+p.qr.split('#')[1]:p.qr;
const phoneOk=()=>su('phone',{h:t('iPhone 이 연결됐어요','Your iPhone is connected'),p:t('이제 밖에서도 맡길 수 있어요','Now you can ask from anywhere'),body:duo(scene('phone',t),`<div class="card"><div class="row">${ic('phone',22)}<div><b>${esc(S.phone)}</b><small>${t('방금 연결했어요','Connected just now')}</small></div><span class="end">${yes('연결됨','Connected')}</span></div></div>`),foot:btn('go',t('plop 시작하기','Start using plop'),'go','home')});

/* ---------- 장마다 ---------- */
const GO={
 /* Mac 을 막 켜서 서버가 아직 답하지 않는다. 다 켜지면 앱이 ready 를 부른다 */
 wait(){flow(async ok=>{await ok(su('wait',{h:t('plop 을 켜고 있어요','Starting plop')},true))})},
 hello(){flow(async ok=>{
  await ok(su('hello',{face:64,h:t('아이디어만 똑,<br>나머지는 알아서','Drop an idea.<br>plop does the rest.'),body:scene('hello',t)+btn('go',t('시작하기','Get started'),'go','install','style="width:100%;margin-top:28px"')},true))
 })},
 install(){flow(async ok=>{
  await ok(su('install',{h:t('준비하고 있어요','Getting ready'),bar:1,p:'&nbsp;'}));begin();
  const r=await parts(ok,[
   [t('작업 폴더를 만드는 중','Making your work folder'),()=>reach('start'),9],
   [t('plop 을 켜는 중','Starting plop'),()=>job,7],
   [t('AI를 찾는 중','Looking for your AIs'),async()=>{api('/i18n',{lang:S.en?'en':'ko'}).catch(()=>{});for(let i=0;i<24;i++){await loadAI().catch(()=>{});if(S.scanned)return;await wait(500)}},5]]);
  if(r.fail)GO.fail(r);else GO.ai()
 })},
 fail(r){flow(async ok=>{
  const[h,p]=WHY[r.fail]||WHY.copy;S.log=r.log||'';
  await ok(su('fail',{h:t(...h),p:t(...p),body:'<div id="log"></div>',foot:(S.log?btn('log',t('자세히','Details'),'tx'):'')+btn('go',t('다시 하기','Try again'),'go',{update:'updating',remove:'remove'}[S.env.mode]||'install')}))
 })},
 ai(){flow(async ok=>{
  if(S.web===undefined&&!only())await ok(loadWeb());
  if(!S.ai){
   const got=loadAI().catch(()=>{});   // 답이 늦으면 기다리는 장부터 보인다
   if(await ok(Promise.race([got,wait(500).then(()=>1)]))){await ok(su('wait',{h:t('AI를 찾고 있어요','Looking for your AIs')}));await ok(Promise.all([got,wait(900)]))}
  }
  S.first=!on().length;await suDuo(ok,'ai',{h:aiWords()[0],p:aiWords()[1],foot:aiFoot()},aiPic(),aiList());
  for(let n=1;;n++){   // 이 장에 있는 동안 지켜본다. 로그인을 마치고 돌아오면 바로 다시 찾는다
   const busy=AIS.some(a=>a.id!=='local'&&doing(a.id)&&aiOf(a.id).state!=='ready'),was=on().map(a=>a.id);
   await ok(Promise.race([wait(busy?2500:6000),S.back=new Promise(r=>{S.wake=r})]));await ok(loadAI(S.again||(busy&&n%2===0)).catch(()=>{}));S.again=false;aiDraw();
   if(S.ask&&!was.includes(S.ask)&&aiOf(S.ask).state==='ready'){S.ask='';native('front')}
  }
 })},
 join(){flow(async ok=>{
  const[h,p]=joinWords();await ok(su('join',{h,p,body:joinSteps()+`<textarea id="addr" class="addr" rows="2" spellcheck="false" placeholder="${t('복사한 연결 주소','The address you copied')}" aria-label="${t('연결 주소','Connection address')}"></textarea>`,foot:joinFoot()}));$('#addr').focus()
 })},
 mac(){flow(async ok=>{
  S.skip=0;S.problem='';S.pending='';
  if(!await loadMac(ok)){
   await ok(su('mac',{h:t('권한을 확인하지 못했어요','Couldn’t check access'),p:t('나중에 설정 > Mac 에서 켤 수 있어요','You can turn it on later in Settings > Mac'),foot:btn('go',t('나중에','Later'),'tx',next('mac'))+btn('go',t('다시 확인','Check again'),'go','mac')}));
   return
  }
  await suDuo(ok,'mac',{h:macWords()[0],p:macWords()[1],foot:macFoot()},macPic(),macList());
  await watchMac(ok)
 })},
 /* 켜기 한 번이면 남은 권한을 차례로 연다. 켜진 것은 저절로 알아채고 다음으로 간다 */
 grant(){flow(async ok=>{
  S.skip=0;S.problem='';S.pass=0;foot(macFoot(true));words(...macWords());
  if(!await loadMac(ok)||S.pass){S.skip=1;if(!S.pass)S.problem=left()[0]?.id}
  else for(const p of left()){
   if(S.mac[p.id])continue;
   await grantMac(ok,p);
   if(S.problem||p.id==='files'&&!S.mac.files&&S.mac.asking)break
  }
  native('front');macDraw();await watchMac(ok)
 })},
 /* 폴더를 놓으면 저절로 이어진다. 이 장을 보며 걸음을 밟는 동안만 새 확장을 받는다 */
 chrome(){flow(async ok=>{
  Object.assign(S,{went:0,shown:0,anew:0,cut:0,busy:0});if(!S.web)await ok(loadWeb());
  if(!S.web){GO[next('mac')]();return}
  const[h,p]=webWords();await suDuo(ok,'chrome',{h,p,foot:webFoot()},webPic(),webUnder());
  for(;;){
   await ok(Promise.race([wait(typeof webAt()==='number'?1500:4000),new Promise(r=>{S.wake=r})]));const was=webAt();
   if(!S.busy)await ok(loadWeb(S.went&&!S.web.store&&typeof webAt()==='number'&&S.web.laid&&!S.web.on&&!S.web.waiting?'start':'').catch(()=>{}));
   if(webAt()==='on')S.went=S.shown=S.anew=0;   // 이었으면 끝이다. Chrome 을 꺼도 새 확장을 다시 받지 않는다
   if(webAt()!==was){S.said='';if(webAt()==='on')native('front')}webDraw(S.said)
  }
 })},
 level(){flow(async ok=>{
  await suDuo(ok,'level',{h:t('얼마나 알아서 할까요?','How much should it ask?'),p:t('언제든 바꿀 수 있어요','You can change this anytime'),foot:btn('go',next('level')==='home'?t('plop 시작하기','Start using plop'):t('계속','Continue'),'go',next('level'))},scene('level',t,S.level),lvList())
 })},
 phone(){flow(async ok=>{
  if(S.phone){await ok(phoneOk());return}
  let st;try{st=await ok(api('/internal/link'))}catch(e){if(e===STOP)throw e;GO.home();return}   // 폰 연결을 꺼 둔 plop
  const had=new Set((st.devices||[]).map(d=>d.id));let shown='';
  await ok(su('phone',{h:t('iPhone 에서도 맡겨 보세요','Ask from your iPhone too'),p:t('카메라로 스캔하면 연결돼요','Point its camera here to connect'),body:`<div class="qr" role="img" aria-label="${t('연결 QR 코드','Pairing QR code')}" style="opacity:0"></div>`,foot:btn('go',t('나중에','Later'),'tx','home')}));
  for(;;){
   let p=st.pairing;if(!p||p.expires_in<20)p=(await ok(api('/internal/link/pair',{}))).pairing;
   const text=pairText(p,st.web),q=$('.qr');if(text!==shown){shown=text;q.innerHTML=qr(text)+'<svg class="aim" viewBox="0 0 234 234" aria-hidden="true"><path class="look" d="M2 34v-10q0-22 22-22h10M200 2h10q22 0 22 22v10M232 200v10q0 22-22 22h-10M34 232h-10q-22 0-22-22v-10"/></svg>';q.style.opacity=1}
   await ok(1500);st=await ok(api('/internal/link').catch(()=>st));const d=(st.devices||[]).find(x=>!had.has(x.id));
   if(d){q.style.opacity=.25;S.phone=d.name||'iPhone';await ok(380);await ok(phoneOk());return}
  }
 })},
 home(){flow(async ok=>{
  const keys=$$('.foot button');keys.forEach(b=>{b.disabled=true});
  try{
   if(!S.seen&&!only())await ok(api('/firstrun',{folders:[],perm:S.level,awake:true,suggest:S.suggest}));
   else if(S.level!==S.was)await ok(api('/permissions',{level:S.level}));   // 다시 볼 때는 고른 것만 바꾼다
  }catch(e){
   if(e===STOP)throw e;
   keys.forEach(b=>{b.disabled=false});words(null,t('저장하지 못했어요. 다시 눌러 주세요','That wasn’t saved. Please try again'));return
  }
  if(S.to){location.replace(S.to);return}
  leave()
 })},
 update(){flow(async ok=>{
  const v=S.env.version||'',news=(S.env.news||[]).slice(0,3);
  await ok(su('update',{face:64,h:t(`plop ${esc(v)} 이 나왔어요`,`plop ${esc(v)} is here`),p:t('자료와 설정은 그대로예요','Your work and settings stay as they are'),body:news.length?`<div class="new">${news.map(x=>`<p>${ic('check',18,2)}<span>${esc(x)}</span></p>`).join('')}</div>`:'',foot:btn('go',t('나중에','Later'),'tx','later')+btn('go',t('업데이트','Update'),'go','updating')},true))
 })},
 later(){leave()},
 updating(){flow(async ok=>{
  await ok(su('install',{h:t('바꾸고 있어요','Updating'),bar:1,p:'&nbsp;'}));begin();
  const r=await parts(ok,[[t('새 버전을 설치하는 중','Putting the new version in place'),()=>reach('start'),12],[t('plop 을 켜는 중','Starting plop'),()=>job,8]]);
  if(r.fail)GO.fail(r);else leave()
 })},
 remove(){flow(async ok=>{
  await ok(su('remove',{face:64,h:t('plop 을 지울까요?','Remove plop?'),p:t('AI 앱과 로그인은 그대로 남아요','Your AI apps and sign-ins stay'),body:`<div class="card"><div class="row"><div><b>${t('내 자료 남겨 두기','Keep my data')}</b><small>${t('맡긴 일과 설정','Your requests and settings')}</small></div><button type="button" class="sw" role="switch" aria-checked="${S.keep}" aria-label="${t('내 자료 남겨 두기','Keep my data')}" data-a="keep"></button></div></div>`,foot:btn('go',t('취소','Cancel'),'tx','later')+btn('go',t('지우기','Remove'),'go','bye')},true))
 })},
 bye(){flow(async ok=>{
  await ok(su('bye',{h:t('지우고 있어요','Removing')}));
  const[done]=await ok(Promise.all([drop(),wait(1400)]));if(!done){GO.fail({fail:'remove'});return}
  await ok(su('gone',{h:t('plop 을 지웠어요','plop is gone'),p:t('언제든 다시 받을 수 있어요','You can get it back anytime'),foot:MAC?btn('quit',t('닫기','Close'),'go'):null}))
 })}
};

/* ---------- 누르기 ---------- */
let menu=null;const shut=()=>{menu?.remove();menu=null};
const ACT={
 go:v=>GO[v](),leave,quit:()=>native('quit'),grant:()=>GO.grant(),skip:()=>{S.pass=1;S.stop?.();S.wake?.()},
 langs(v,b){
  if(menu){shut();return}menu=document.createElement('div');menu.id='menu';menu.setAttribute('role','menu');
  menu.innerHTML=[['ko','한국어'],['en','English']].map(([k,n])=>`<button type="button" role="menuitemradio" aria-checked="${(k==='en')===S.en}" data-a="lang" data-v="${k}">${n}${(k==='en')===S.en?ic('check',18,2):''}</button>`).join('');
  document.body.appendChild(menu);const r=b.getBoundingClientRect();menu.style.top=r.bottom-2+'px';menu.style.left=Math.min(innerWidth-menu.offsetWidth-10,r.right-menu.offsetWidth+4)+'px';$('button',menu).focus()
 },
 lang(v){shut();if((v==='en')===S.en)return;S.en=v==='en';document.documentElement.lang=v;native('lang',{lang:v});GO.hello()},
 async ai(id){
  const x=aiOf(id);if(doing(id))return;
  if(id==='local'){open('https://lmstudio.ai');return}
  S.wait[id]=Date.now();S.ask=id;aiDraw();   // ask: 마지막으로 누른 것. 로그인이 끝나면 이 창이 브라우저 앞으로 온다
  try{await api('/engines/connect',{id,do:x.action?.do||'install'});S.wake?.()}catch{delete S.wait[id];aiDraw();words(null,t('열지 못했어요. 다시 눌러 주세요','That didn’t open. Please try again'))}
 },
 cut(v){S.cut=v;webDraw()},anew(){S.anew=1;webDraw()},
 async webdo(act){
  if(S.busy)return;S.said='';S.busy=1;S.cut=0;webDraw();
  try{await loadWeb(act);if(act==='page')S.went=1;if(act==='show')S.shown=1;if(act==='off')S.went=S.shown=S.anew=0}
  catch(e){S.said=e.say||(act==='lay'?'':t('열지 못했어요. 다시 눌러 주세요','That didn’t open. Please try again'))}
  S.busy=0;webDraw(S.said);S.wake?.()
 },
 async join(){
  const a=$('#addr'),qr=a.value.trim();if(!qr)return;
  a.disabled=true;foot(joinFoot(true));words(...joinWords());
  try{const r=await api('/peers',{qr});S.to=(await api('/peers/'+encodeURIComponent(r.peer.name)+'/open',{})).url;GO.home()}
  catch(e){a.disabled=false;words(null,e.say||t('연결하지 못했어요. 주소를 다시 확인해 주세요','That didn’t connect. Check the address and try again'));foot(joinFoot());a.focus()}
 },
 pick(v){S.level=v;const f=document.activeElement?.dataset?.a==='pick';drawDuo(scene('level',t,v),lvList());if(f)$(`[data-v=${v}]`).focus()},
 suggest(v,b){S.suggest=!S.suggest;b.setAttribute('aria-checked',S.suggest)},
 keep(v,b){S.keep=!S.keep;b.setAttribute('aria-checked',S.keep)},
 log(){const l=$('#log');if(l.firstChild){l.innerHTML='';return}l.innerHTML='<pre class="log"></pre>';l.firstChild.textContent=S.log}
};
document.addEventListener('click',e=>{const b=e.target.closest('[data-a]');if(menu&&!menu.contains(e.target)&&!(b&&b.dataset.a==='langs'))shut();if(b&&!b.disabled)ACT[b.dataset.a](b.dataset.v||'',b)});
document.addEventListener('keydown',e=>{
 if(e.key==='Escape'&&menu){shut();return}
 const f=document.activeElement;
 if(f?.dataset?.a==='pick'&&/^Arrow(Up|Down)$/.test(e.key)){e.preventDefault();const i=LEVELS.findIndex(l=>l[0]===S.level)+(e.key==='ArrowDown'?1:-1);if(LEVELS[i])ACT.pick(LEVELS[i][0]);return}
 if(e.key==='Enter'&&(!f||f===document.body||f.tagName==='H2'||f.dataset?.a==='pick')){const g=$('.go:not(:disabled)');if(g){e.preventDefault();g.click()}}   // Return 은 늘 검은 단추
});
document.addEventListener('input',e=>{if(e.target.id==='addr')foot(joinFoot())});
addEventListener('focus',()=>{if(S.step==='ai')S.again=true;S.wake?.()});
if(MAC){   // 빈 곳을 잡으면 창이 움직인다
 document.addEventListener('mousedown',e=>{if(!e.button&&!e.target.closest('button,.card,.qr,.log'))native('drag')});
 document.addEventListener('contextmenu',e=>{if(!e.target.closest('.log'))e.preventDefault()})
}

/* ---------- 열기 ---------- */
async function start(){
 if(MAC)document.body.classList.add('app');
 S.env=await env().catch(()=>null)||{};
 if(S.env.bar?.h){const r=document.documentElement.style;r.setProperty('--bar-h',S.env.bar.h+'px');r.setProperty('--bar-x',S.env.bar.x+'px')}S.en=!/^ko/i.test(S.env.lang||'');document.documentElement.lang=S.en?'en':'ko';
 if(!MAC||S.env.mode==='resume'){const f=await api('/firstrun').catch(()=>null);S.seen=!!f?.done_at;S.suggest=f?.suggest===true;if(f&&LEVELS.some(l=>l[0]===f.perm))S.was=S.level=f.perm}
 if(!MAC){const h=await api('/health').catch(()=>null);S.join=!!h?.features?.peers_open&&S.env.mode!=='ai'&&['localhost','127.0.0.1','[::1]'].includes(location.hostname)}
 if(!MAC&&!await api('/internal/direct/access').then(()=>1,()=>0))S.here=false;
 GO[{first:'hello',wait:'wait',update:'update',remove:'remove',repair:'install',chrome:'chrome'}[S.env.mode]||'ai']()
}
start()
})();
