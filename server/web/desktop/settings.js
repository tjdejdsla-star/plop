/* 설정: 이름은 왼쪽, 값은 오른쪽 끝. 말은 고르는 데 꼭 필요한 줄에만 붙인다 */
const LEVELS={read:'읽기만 하고 바꾸지 않아요',basic:'처음 한 번만 묻고 기억해요. 설치는 매번 물어봐요',manual:'종류마다 내가 정한 대로 해요',auto:'묻지 않고 해요. 설치와 외부 전송은 AI가 먼저 검토해요',super:'편집과 일반 설치는 바로 해요. 원본 삭제, 결제 같은 일은 물어봐요'};
const easy=()=>{try{return localStorage.getItem('plopView')==='simple'}catch{return false}};
const macHere=onThis;
/* 지금 보고 있는 plop 이 있는 컴퓨터의 이름 */
const placeName=()=>macHere()||!location.hostname?'이 Mac':HP.at||location.hostname;
const choice=(act,name,list,now,off='')=>`<div class="s3g" role="group" aria-label="${name}">${list.map(([v,l])=>`<button type="button" data-s3="${act}" data-v="${v}" aria-pressed="${v===now}"${off}>${l}</button>`).join('')}</div>`;
const pieces=html=>{const t=doc.createElement('template');t.innerHTML=html;return t.content};
const plusRow=(attrs,name)=>`<button type="button" class="s3r s3a s3new" ${attrs}><span class="s3n"><b>${ic('plus')}${name}</b></span></button>`;
const redrawSettings=()=>{const w=doc.getElementById('wdS');if(w)w._h='';s3Draw()};

const OLDLOOK=['보고 수준','보기 방식','화면 바탕','소리','소리 종류','밤에는 작게','진동','소리 들어 보기'];
s3Look=function(){
 const seen=[],sound=[];
 for(const id of ['rlBox','stLook'])for(const r of doc.getElementById(id)?.querySelectorAll(':scope>.mc-row')||[]){
  if(r.hidden)continue;const L=s3legacy(r);L.nm=OLDLOOK.find(k=>tl(k)===L.nm)||L.nm;   // 이미 다른 언어로 바뀐 줄도 원래 이름으로
  if(!L.nm||SET_GONE.test(L.nm)||/^(보고 수준|보기 방식)$/.test(L.nm))continue;
  (/소리|밤에/.test(L.nm)?sound:seen).push(s3r(esc(L.nm==='화면 바탕'?'화면 스타일':L.nm),L.val,L.sub))
 }
 const wide=mq.matches,lang=hpLangRow(),end=[];
 const view=(name,a,b)=>s3r(name,choice('view',name,[['simple',a],['expert',b]],(wide?easy():!XV())?'simple':'expert'));
 if(wide)seen.push(view('보기 방식','간단히','자세히'));else end.push(view('작업 과정','접어 두기','펼쳐 두기'));   // 좁은 화면에서는 결과를 보는 방식만 바뀐다
 if(lang)seen.push(lang);
 end.push(s3r('설명 수준',choice('report','설명 수준',[['easy','요약'],['mid','파일 이름 포함'],['pro','전체 정보']].filter(([k])=>RP_LVS.some(x=>x.id===k)),RP_LV,reportSaving?' aria-disabled="true"':''),reportSaving?'':reportMessage||'','nt-choice'));
 return s3box('화면',seen)+s3box('결과',end)+s3box('소리',sound)
};

const oldEng=s3Eng;
s3Eng=function(){
 accountLoad();
 /* 깔지 않은 AI(unknown)는 '쓸 AI' 에 설치 단추가 있으니 계정에 또 적지 않는다 */
 const u=accountUI,g=u.google||{},off=u.loading||u.saving?' disabled':'',all=(u.items||[]).filter(x=>!(x.main&&x.auth!=='api_key'&&x.state==='unknown')),parts=pieces(oldEng());
 const act=(a,label,id='',cls='')=>`<button type="button" class="s3b ${cls}" data-account="${a}" data-id="${esc(id)}"${off}>${label}</button>`;
 const boxes=[...parts.querySelectorAll('.s3x')],use=boxes.find(b=>b.previousElementSibling?.textContent==='쓸 AI'),tools=boxes.find(b=>b!==use);
 const many=k=>all.filter(x=>x.provider===k).length>1;
 const rows=all.filter(x=>many(x.provider)||x.auth==='api_key'||x.state!=='ready'||u.confirm===x.name).map(x=>{
  const name=accountTitles[x.provider]||x.provider,ask=u.confirm===x.name,key=x.auth==='api_key';
  return s3r(`<i class="s3dot" style="background:var(--ai-${x.provider},var(--s-mute))"></i>${esc(name)}${x.label&&x.label!==name?`<span class="acct-sep">${esc(x.label)}</span>`:''}`,
   ask?act('cancel','취소')+act('remove','빼기',x.name,'dk'):x.state!=='ready'?(key?act('ask','빼기',x.name,'q'):act('login','로그인',x.name)):(x.preferred?'<span class="s3q">쓰는 중</span>':act('select','이걸로 쓰기',x.name))+(x.main?'':act('ask','빼기',x.name,'q')),
   ask?(key?'키는 키 보관소에 남아요':'Mac 의 로그인은 그대로 남아요'):key?(x.state==='ready'?'API 키 저장됨':'키 보관소 확인 필요'):'','account-row')});
 const ga=(g.accounts||[]).map((a,i)=>s3r(`${esc(a.label||a.email||'Google 계정 '+(i+1))}`,a.uid?(a.stale?act('glink','다시 연결',a.uid,'dk'):'')+(a.default||(g.accounts||[]).length<2?'':act('gdefault','기본으로',a.uid,'q'))+act('grename','별칭',a.uid,'q')+act('gremove','해제',a.uid,'q'):'',[a.stale&&'다시 연결 필요',a.label&&a.email].filter(Boolean).join(' · '),'account-row'));
 if(!ga.length)ga.push(s3r('Google','<button type="button" class="s3b" data-s3="google"'+off+'>연결</button>',g.error?'연결 상태를 확인하지 못했어요':''));
 if(tools){for(const r of tools.querySelectorAll('.s3r'))if(/다시 찾기/.test(r.textContent))r.querySelector('small')?.remove(),r.classList.remove('two')}
 const single=s3More?all.filter(x=>!x.main&&x.auth!=='api_key'&&!many(x.provider)&&x.state==='ready'&&u.confirm!==x.name).map(x=>s3r(esc((accountTitles[x.provider]||x.provider)+' 계정'),act('ask','빼기',x.name,'q'))):[];
 const more=s3More?s3box('',[s3r('계정 상태',act('refresh','다시 확인')),outerAgain(),...(tools?[...tools.children].map(e=>e.outerHTML):[]),...single])+boxes.filter(b=>b!==use&&b!==tools).map(b=>(b.previousElementSibling?.matches('.s3t')?b.previousElementSibling.outerHTML:'')+b.outerHTML).join(''):'';
 return (use?s3box('쓸 AI',[use.innerHTML]):'<p class="s3e">불러오는 중이에요</p>')+
  `<section class="account-panel" aria-label="계정">${s3box('계정',[...rows,...ga,plusRow(`data-account="add"${off}`,'계정 추가')])}${u.receipt?`<p class="acct-feedback" role="status" tabindex="-1">${esc(u.receipt)}</p>`:''}${!u.adding&&(u.saving||u.message)?`<p role="status">${esc(u.saving?'바꾸는 중이에요':u.message)}</p>`:''}${u.adding?accountSheet():''}</section>`+
  outerBox()+s3moreB()+more
};

/* Mac 권한: 이 Mac 에서 열었을 때만. 켜졌는지와 이 macOS 가 부르는 이름은 서버가 알려 준다(direct_mac.py 의 status).
   켜기를 누르면 macOS 가 묻거나 시스템 설정이 열리고, 켜지면 그 줄만 밝힌다 */
const MACP=[['files','파일 및 폴더','데스크탑, 문서, 다운로드를 읽어요'],['accessibility','손쉬운 사용','앱을 대신 누르고 글자를 넣어요'],['screen','화면 기록','화면을 보고 확인해요'],['automation','자동화','Finder·메모·캘린더를 다뤄요']];
const macp={st:null,at:0,timer:0};
const macpName=k=>k==='accessibility'&&macp.st?.control?.name||MACP.find(p=>p[0]===k)?.[1]||'';
const macpApps=ok=>asList(macp.st?.automation).some(a=>a.ok===ok);   // 자동화는 앱마다 따로다: 거절한 앱이 없고 허용한 앱이 있으면 켜진 것
const macpOn=k=>k==='automation'?macpApps(true)&&!macpApps(false):macp.st?.[k]===true;
function macpLoad(force){
 if(!force&&Date.now()-macp.at<15000)return;macp.at=Date.now();
 fetch('/internal/direct/access',{cache:'no-store'}).then(r=>r.ok?r.json():null).then(d=>{const was=JSON.stringify(macp.st);macp.st=d;if(JSON.stringify(d)!==was)redrawSettings()}).catch(()=>{})
}
function macpRows(){
 macpLoad();if(!macp.st)return '';
 let next=true;
 return s3box('권한',MACP.map(([k,,why])=>{
  if(macpOn(k))return s3r(macpName(k),'<span class="s3q s3on">'+ic('check')+'켜짐</span>',why);
  if(k==='automation'&&!macpApps(false))return s3r(macpName(k),'<span class="s3q">쓸 때 물어요</span>',why);
  const far=k==='accessibility'&&macp.st.control?.quick===false,dark=next?' dk':'';next=false;   // macOS 27.3 부터는 켜기 한 번으로 안 된다
  return s3r(macpName(k),`<button type="button" class="s3b${dark}" data-s3="macopen" data-v="${k}">${far?'열기':'켜기'}</button>`,far?'시스템 설정에서 + 를 눌러 plop 을 추가하고, 조작할 앱을 선택해요':why)}))
}
/* 보통 일에는 없어도 되는 권한이라 더 보기에 */
const macpDisk=()=>macp.st?s3r('전체 디스크 접근',macpOn('disk')?'<span class="s3q s3on">'+ic('check')+'켜짐</span>':'<button type="button" class="s3b" data-s3="macopen" data-v="disk">설정 열기</button>','메일과 메시지처럼 잠긴 자료도 읽어요. 보통은 없어도 돼요'):'';
async function macpOpen(k){
 try{await accountDirect({action:'settings',pane:k})}catch(e){message(failure(e,'시스템 설정을 열지 못했어요'));return}
 let n=0;clearInterval(macp.timer);
 macp.timer=setInterval(()=>{
  if(!macpOn(k)&&++n<=90&&S.settingsOpen){macpLoad(true);return}
  clearInterval(macp.timer);if(macpOn(k))light.show([{at:()=>setRow(macpName(k)),say:'켜졌어요',pad:2,round:12,life:1400}])
 },1000)
}
/* Chrome: 잇기, 새 판으로 바꾸기, 끊기는 모두 처음 안내의 그 장(/welcome/#chrome)에서 한다 */
const webp={st:null,at:0};
function webpRow(){
 if(Date.now()-webp.at>15000){webp.at=Date.now();fetch('/internal/direct/chrome',{cache:'no-store'}).then(r=>r.ok?r.json():null).then(d=>{const was=JSON.stringify(webp.st);webp.st=d;if(JSON.stringify(d)!==was)redrawSettings()}).catch(()=>{})}
 const w=webp.st;if(!w||!(w.have||w.paired))return '';
 return `<button type="button" class="s3r s3a" data-s3="chrome"><span class="s3n"><b>Chrome</b></span><span class="s3v"><span class="s3q">${w.paired&&!w.laid?'업데이트':w.on?'연결됨':w.paired?'Chrome 꺼짐':'연결하기'}</span><i class="s3c"></i></span></button>`
}
const oldMac=s3Mac;
s3Mac=function(){
 const parts=pieces(oldMac()),own=[...parts.querySelectorAll('.s3x')].find(b=>b.querySelector('[data-s3=directopen]'));
 if(own){own.querySelector('small')?.remove();own.querySelector('.two')?.classList.remove('two');own.remove()}
 const box=doc.createElement('div');box.append(parts);
 const key=box.querySelector('[data-s3=ka]');if(key){key.classList.add('s3new');key.querySelector('b').innerHTML=ic('plus')+'키 추가'}const dot=box.querySelector('[data-s3=hpdev] .s3dot');if(dot)dot.outerHTML='<span class="s3q">연결하기</span>';const more=box.querySelector('.s3mo');
 if(macHere()){box.querySelector('[data-s3=hpdev]')?.insertAdjacentHTML('afterend',webpRow());if(own)own.insertAdjacentHTML('beforeend',macpDisk())}
 return (macHere()?macpRows():'')+(more&&own&&s3More?(more.insertAdjacentElement('afterend',own),box.innerHTML):box.innerHTML)
};

/* 메모: 먼저 찾아오기를 켜고 끄기, 자료마다 그리는 그림 고르기 */
const ARTS=[['solid','입체'],['line','선']];
s3Memo=function(){
 const d=S.dig;if(!d){digLoad();setTimeout(()=>{if(S.dig)redrawSettings()},800);return '<p class="s3e" role="status">불러오는 중이에요</p>'}
 const light=root.dataset.pc==='k'?'d':'l';
 return s3box('찾아오기',[s3r('먼저 찾아오기',`<button type="button" class="s3sw" role="switch" data-s3="digon" aria-checked="${!!d.on}" aria-label="먼저 찾아오기"></button>`,'매일 관련 자료를 찾아요. AI 크레딧을 써요.')])+
  s3box('그림',[s3r('메모 그림',`<button type="button" class="s3sw" role="switch" data-s3="digdraw" aria-checked="${d.art!=='none'}" aria-label="메모 그림"></button>`,'끄면 그림을 만들지 않고 글만 보여요.')])+
  (d.art==='none'?'':`<div class="s3arts" role="radiogroup" aria-label="그림">${ARTS.map(([k,name])=>`<button type="button" role="radio" data-s3="digart" data-v="${k}" aria-checked="${d.art===k}"><img alt="" src="${API}/dig/pic/tool-${k}-${light}"><b>${name}</b></button>`).join('')}</div>`)
};
async function digSet(body){
 const was=S.dig;S.dig={...was,...body};redrawSettings();
 try{const r=await post('/dig/settings',body,15000);if(r?.found)S.dig=r}catch(e){S.dig=was;message(failure(e,'바꾸지 못했어요. 다시 시도하세요'))}
 redrawSettings()
}

ntBoxHTML=function(){
 const P=noticePrefs,n=P.current;if(!n)return '<p class="s3e" role="status">불러오는 중이에요</p>';
 const when=[['away','Mac 안 쓸 때'],['always','항상'],['off','끔']],times=[['','끔'],['22:00-07:00','22~7시'],['23:00-07:00','23~7시'],['00:00-08:00','0~8시']];
 if(n.span&&!times.some(([v])=>v===n.span))times.push([n.span,n.span]);
 const row=(key,label,values)=>{
  const field=key==='quiet'?'span':key;if(n[field]==null)return '';
  const busy=P.pending.has(field),attrs=`data-s3="notify" data-k="${key}" aria-disabled="${busy}"`;
  return s3r(label,values?`<div class="s3g" role="group" aria-label="${label}" aria-busy="${busy}">${values.map(([v,l])=>`<button type="button" ${attrs} data-v="${esc(v)}" aria-pressed="${n[field]===v}">${esc(l)}</button>`).join('')}</div>`:
   `<button class="s3sw" type="button" role="switch" ${attrs} aria-label="${label}" aria-checked="${!!n[field]}"></button>`,P.failed.has(field)?'저장을 확인하지 못했어요. 다시 골라 주세요':'',values?'nt-choice':'')};
 const ready=live&&n.push?.can_test;
 return s3box('알림 종류',[row('done','끝난 일',when),row('problem','멈춘 일',when),row('news','새 소식',when),row('outside','외부 AI 작업')].filter(Boolean))+
  s3box('받는 방식',[row('quiet','조용한 시간',times),row('sound','알림 소리',[['all','모두'],['ask','내 차례만'],['off','끔']]),row('hide','잠금 화면에서 내용 가리기')].filter(Boolean))+
  s3box('',[s3r('테스트 알림',`<button type="button" class="s3b" data-s3="testPush" aria-disabled="${!ready||P.testing}">${P.testing?'보내는 중':'보내기'}</button>`,P.receipt||(ready?'':'아이폰을 연결하면 보낼 수 있어요'),'nt-test').replace('<div ','<div aria-live="polite" ')])
};

/* 설정에서 누른 것 가운데 데스크탑이 받을 것 */
doc.addEventListener('click',e=>{
 const k=e.target.closest?.('#wdS [data-s3]');if(!k)return;const a=k.dataset.s3;
 if(a==='chrome'){e.stopPropagation();frGo('#chrome')}
 if(a==='digon'){e.stopPropagation();digSet({on:!S.dig?.on})}
 if(a==='digdraw'){e.stopPropagation();digSet({art:S.dig?.art==='none'?'solid':'none'})}
 if(a==='digart'){e.stopPropagation();digSet({art:k.dataset.v})}
 if(a==='macopen'){e.stopPropagation();macpOpen(k.dataset.v)}
 if(a==='google'){e.stopPropagation();accountAction('add');accountAction('kind','google')}
 if(a==='view'&&X.on){e.stopPropagation();setView(k.dataset.v);redrawSettings()}
 if(a==='hpuse'&&X.on){e.stopPropagation();HP4.page=null;settingsClose(false);goHome(false);addText(tl(k.dataset.v))}
 if(a==='hpkeys'&&X.on){e.stopPropagation();settingsClose(false);X.from=q('[data-do=keys]');menu('keys')}   // 설정 창이 위에 있어 닫고 연다. ? 를 누른 것과 같은 자리
},true);
