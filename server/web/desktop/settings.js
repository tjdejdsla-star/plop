/* 설정: 이름은 왼쪽, 값은 오른쪽 끝. 말은 고르는 데 꼭 필요한 줄에만 붙인다 */
const LEVELS={read:'읽기만 하고 바꾸지 않아요',basic:'처음 한 번만 묻고 기억해요. 설치는 매번 물어봐요',manual:'종류마다 내가 정한 대로 해요',auto:'묻지 않고 해요. 설치와 외부 전송은 AI가 먼저 검토해요',super:'편집과 일반 설치는 바로 해요. 원본 삭제, 결제 같은 일은 물어봐요'};
const easy=()=>{try{return localStorage.getItem('plopView')==='simple'}catch{return false}};
const macHere=()=>['localhost','127.0.0.1','[::1]'].includes(location.hostname);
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
 const wide=mq.matches,name=wide?'보기 방식':'결과 보기';   // 좁은 화면에서는 결과를 보는 방식만 바뀐다
 seen.unshift(s3r(name,choice('view',name,[['simple','간단히'],['expert','자세히']],(wide?easy():!XV())?'simple':'expert')));
 const lang=hpLangRow();if(lang)seen.push(lang);
 seen.push(s3r('결과 보고',choice('report','결과 보고',[['easy','요약'],['mid','파일 이름까지'],['pro','모두']].filter(([k])=>RP_LVS.some(x=>x.id===k)),RP_LV,reportSaving?' aria-disabled="true"':''),reportSaving?'':reportMessage));
 return s3box('',seen)+s3box('소리',sound)
};

const oldEng=s3Eng;accountPanel=()=>'';
s3Eng=function(){
 accountLoad();
 const u=accountUI,g=u.google||{},off=u.loading||u.saving?' disabled':'',all=(u.items||[]).slice(),parts=pieces(oldEng());
 const act=(a,label,id='',cls='')=>`<button type="button" class="s3b ${cls}" data-account="${a}" data-id="${esc(id)}"${off}>${label}</button>`;
 const boxes=[...parts.querySelectorAll('.s3x')],use=boxes.find(b=>b.previousElementSibling?.textContent==='쓸 AI'),tools=boxes.find(b=>b!==use);
 const many=k=>all.filter(x=>x.provider===k).length>1;
 const rows=all.filter(x=>many(x.provider)||x.state!=='ready'||u.confirm===x.name).map(x=>{
  const name=accountTitles[x.provider]||x.provider,ask=u.confirm===x.name;
  return s3r(`<i class="s3dot" style="background:var(--ai-${x.provider},var(--s-mute))"></i>${esc(name)}${x.label&&x.label!==name?`<span class="acct-sep">${esc(x.label)}</span>`:''}`,
   ask?act('cancel','취소')+act('remove','빼기',x.name,'dk'):x.state!=='ready'?act('login','로그인',x.name,'dk'):(x.preferred?'<span class="s3q">쓰는 중</span>':act('select','이걸로 쓰기',x.name))+(x.main?'':act('ask','빼기',x.name,'q')),
   ask?'Mac 의 로그인은 그대로 남아요':'','account-row')});
 const ga=(g.accounts||[]).map((a,i)=>s3r(`${esc(a.label||a.email||'Google 계정 '+(i+1))}`,a.uid?(a.stale?act('glink','다시 연결',a.uid,'dk'):'')+(a.default||(g.accounts||[]).length<2?'':act('gdefault','기본으로',a.uid,'q'))+act('grename','별칭',a.uid,'q')+act('gremove','해제',a.uid,'q'):'',[a.stale&&'다시 연결 필요',a.label&&a.email].filter(Boolean).join(' · '),'account-row'));
 if(!ga.length)ga.push(s3r('Google','<button type="button" class="s3b" data-s3="google"'+off+'>연결</button>',g.error?'연결 상태를 확인하지 못했어요':''));
 if(tools){for(const r of tools.querySelectorAll('.s3r'))if(/다시 찾기/.test(r.textContent))r.querySelector('small')?.remove(),r.classList.remove('two')}
 const single=s3More?all.filter(x=>!x.main&&!many(x.provider)&&x.state==='ready'&&u.confirm!==x.name).map(x=>s3r(esc((accountTitles[x.provider]||x.provider)+' 계정'),act('ask','빼기',x.name,'q'))):[];
 const more=s3More?s3box('',[s3r('계정 상태',act('refresh','다시 확인')),...(tools?[...tools.children].map(e=>e.outerHTML):[]),...single])+boxes.filter(b=>b!==use&&b!==tools).map(b=>(b.previousElementSibling?.matches('.s3t')?b.previousElementSibling.outerHTML:'')+b.outerHTML).join(''):'';
 return (use?s3box('쓸 AI',[use.innerHTML]):'<p class="s3e">불러오는 중이에요</p>')+
  `<section class="account-panel" aria-label="계정">${s3box('계정',[...rows,...ga,plusRow(`data-account="add"${off}`,'계정 더하기')])}${u.saving||u.message?`<p role="status">${esc(u.saving?'바꾸는 중이에요':u.message)}</p>`:''}${u.adding?accountSheet():''}</section>`+
  s3moreB()+more
};

/* Mac 권한: 이 Mac 에서 열었을 때만. 켜기를 누르면 시스템 설정이 열리고, 할 곳만 밝힌다 */
const MACP=[['accessibility','손쉬운 사용','앱을 대신 누르고 글자를 넣어요'],['screen','화면 기록','화면을 보고 확인해요'],['automation','자동화','Finder·메모·캘린더를 다뤄요'],['files','파일 및 폴더','문서와 다운로드를 읽어요']];
const macp={st:null,at:0,wait:''};
function macpLoad(force){
 if(!force&&Date.now()-macp.at<15000)return;macp.at=Date.now();
 fetch('/internal/direct/state',{cache:'no-store'}).then(r=>r.ok?r.json():null).then(d=>{const was=JSON.stringify(macp.st);macp.st=d?.mac||null;if(JSON.stringify(macp.st)!==was)redrawSettings()}).catch(()=>{})
}
function macpRows(){
 macpLoad();if(!macp.st)return '';
 return s3box('권한',MACP.map(([k,name,why])=>{const on=macp.st[k];
  return s3r(name,on===true?'<span class="s3q s3on">'+ic('check')+'켜짐</span>':`<button type="button" class="s3b${on===false?' dk':''}" data-s3="macopen" data-v="${k}">${on===false?'켜기':'열기'}</button>`,why)}))
}
async function macpOpen(k){
 const name=MACP.find(p=>p[0]===k)?.[1]||'';
 try{await post('/internal/direct',{action:'open',pane:k})}catch(e){message(failure(e,'시스템 설정을 열지 못했어요'));return}
 macp.wait=k;let n=0;clearInterval(macp.timer);
 macp.timer=setInterval(()=>{if(macp.st?.[k]===true||++n>90||!S.settingsOpen){clearInterval(macp.timer);if(macp.st?.[k]===true){macp.wait='';light.show([{at:()=>setRow(name),say:'켜졌어요',pad:2,round:12,life:1400}])}return}macpLoad(true)},1000)
}
const oldMac=s3Mac;
s3Mac=function(){
 const parts=pieces(oldMac()),own=[...parts.querySelectorAll('.s3x')].find(b=>b.querySelector('[data-s3=directopen]'));
 if(own){own.querySelector('small')?.remove();own.remove()}
 const box=doc.createElement('div');box.append(parts);
 const key=box.querySelector('[data-s3=ka]');if(key){key.classList.add('s3new');key.querySelector('b').innerHTML=ic('plus')+'키 더하기'}const dot=box.querySelector('[data-s3=hpdev] .s3dot');if(dot)dot.outerHTML='<span class="s3q">연결하기</span>';const more=box.querySelector('.s3mo');
 return (macHere()?macpRows():'')+(more&&own&&(s3More||accountUI.google?.registered===false)?(more.insertAdjacentElement('afterend',own),box.innerHTML):box.innerHTML)
};

ntBoxHTML=function(){
 const P=noticePrefs,n=P.current;if(!n)return '<p class="s3e" role="status">불러오는 중이에요</p>';
 const when=[['away','Mac 안 쓸 때'],['always','항상'],['off','끔']],times=[['','끔'],['22:00-07:00','22~7시'],['23:00-07:00','23~7시'],['00:00-08:00','0~8시']];
 if(n.span&&!times.some(([v])=>v===n.span))times.push([n.span,n.span]);
 const row=(key,label,values)=>{
  const field=key==='quiet'?'span':key;if(n[field]==null)return '';
  const busy=P.pending.has(field),attrs=`data-s3="notify" data-k="${key}" aria-disabled="${busy}"`;
  return s3r(label,values?`<div class="s3g" role="group" aria-label="${label}" aria-busy="${busy}">${values.map(([v,l])=>`<button type="button" ${attrs} data-v="${esc(v)}" aria-pressed="${n[field]===v}">${esc(l)}</button>`).join('')}</div>`:
   `<button class="s3sw" type="button" role="switch" ${attrs} aria-label="${label}" aria-checked="${!!n[field]}"></button>`,P.failed.has(field)?'저장을 확인하지 못했어요. 다시 골라 주세요':'',values?'nt-choice':'')};
 const ready=live&&n.push?.can_test,hooks=pieces(ntHookRows(n).join(''));hooks.querySelectorAll('small').forEach(s=>{if(!/확인 중/.test(s.textContent)){s.closest('.s3r').classList.remove('two');s.remove()}});
 const more=[row('outside','다른 앱에서 시작한 일'),...[...hooks.children].map(e=>e.outerHTML)].filter(Boolean);
 return s3box('',[row('done','끝난 일',when),row('news','새 소식',when),row('problem','멈춘 일',when)].filter(Boolean))+
  s3box('',[row('quiet','조용한 시간',times),row('sound','알림 소리',[['all','모두'],['ask','내 차례만'],['off','끔']]),row('hide','잠금 화면에서 내용 가리기'),
   s3r('시험 알림',`<button type="button" class="s3b" data-s3="testPush" aria-disabled="${!ready||P.testing}">${P.testing?'보내는 중':'보내기'}</button>`,P.receipt||(ready?'':'아이폰을 연결하면 보낼 수 있어요'),'nt-test').replace('<div ','<div aria-live="polite" ')].filter(Boolean))+
  (more.length?s3moreB()+(s3More?s3box('터미널에서 묻는 것도 plop 에서 답하기',more.slice(1))+s3box('',more.slice(0,1)):''):'')
};

/* 설정에서 누른 것 가운데 데스크탑이 받을 것 */
doc.addEventListener('click',e=>{
 const k=e.target.closest?.('#wdS [data-s3]');if(!k)return;const a=k.dataset.s3;
 if(a==='macopen'){e.stopPropagation();macpOpen(k.dataset.v)}
 if(a==='google'){e.stopPropagation();accountAction('add');accountAction('kind','google')}
 if(a==='view'&&X.on){e.stopPropagation();setView(k.dataset.v);redrawSettings()}
},true);

/* 처음 한 장: AI 를 잇고, 나머지는 정해 둔 값 그대로 시작한다 */
FRV.simple='';FRV.detail='';
frSheet=function(){
 const r=FR.st,s=FR.set,F=(r.folders||[]).concat(FR.extra),picked=F.filter(f=>s.pick[f.path]).length;
 const line=(name,val,sub='')=>`<div class="frr l"><div class="frtx"><b>${name}</b>${sub?`<span>${esc(sub)}</span>`:''}</div>${val}</div>`;
 return `<div class="frsh one" role="dialog" aria-modal="true" aria-labelledby="frh" tabindex="-1">${frTop()}
 <div class="frdrop" aria-hidden="true"></div><h2 id="frh">바로 시작할 수 있어요</h2>
 <div class="frbd one"><div class="frg">${(r.ai||[]).map(frAIrow).join('')}</div>
 <div class="frg">${line('권한',`<span class="frseg" role="group" aria-label="권한">${FRP.map(p=>`<button type="button" aria-pressed="${p[0]===s.perm}" data-fr="setperm" data-v="${p[0]}">${p[0]==='read'?'읽기만':p[1]}</button>`).join('')}</span>`,LEVELS[s.perm])}
 ${line('보기 방식',`<span class="frseg" role="group" aria-label="보기 방식"><button type="button" aria-pressed="${s.view==='simple'}" data-fr="view" data-v="simple">간단히</button><button type="button" aria-pressed="${s.view==='detail'}" data-fr="view" data-v="detail">자세히</button></span>`)}
 ${line('일하는 동안 Mac 깨워 두기',`<button type="button" class="frsw" role="switch" aria-checked="${s.awake}" aria-label="일하는 동안 Mac 깨워 두기" data-fr="awake"></button>`)}
 <details class="frmore"${FR.add||FR.openF?' open':''}><summary class="frr l"><div class="frtx"><b>자주 쓰는 폴더</b></div><span class="frnn">${picked?picked+'개':'정하지 않음'}</span>${fic('down','dn')}</summary>${F.map(frFold).join('')}${FR.add?`<form class="frr frad2"><input name="p" placeholder="~/Work/blog" aria-label="폴더 경로" autocomplete="off" spellcheck="false"><button type="submit" class="frb">더하기</button></form>`:`<button type="button" class="frr add" data-fr="add">${fic('plus')}폴더 더하기</button>`}</details></div>
 ${FR.err?`<p class="frerr" role="alert">${esc(FR.err)}</p>`:''}</div>
 <div class="frft"><button type="button" class="frgo" data-fr="go"${FR.saving?' disabled':''}>${FR.saving?'<i class="frsp"></i>시작하는 중':'시작하기'}</button></div></div>`
};
frNoAI=function(){
 const A=Object.fromEntries((FR.st.ai||[]).map(a=>[a.id,a]));
 const row=([id,name,sub])=>{const a=A[id]||{id,state:'install'},act=a.action||{},busy=a.busy||FR.conn&&FR.conn[id];
  return `<div class="frr l"><i class="frad" style="background:${frAC(id)}"></i><div class="frtx"><b>${esc(name)}</b><span>${esc(sub)}</span></div>${id==='local'?'<a class="frb" href="https://lmstudio.ai" target="_blank" rel="noopener">받기</a>':busy?`<span class="frwait"><i class="frsp"></i>${act.do==='login'?'로그인을 기다려요':'설치하고 있어요'}</span>`:`<button type="button" class="frb${id==='claude'?' go':''}" data-fr="conn" data-v="${id}" data-do="${esc(act.do||'install')}">${esc(act.label||'설치')}</button>`}</div>`};
 return `<div class="frsh one" role="dialog" aria-modal="true" aria-labelledby="frh" tabindex="-1">${frTop()}
 <div class="frdrop" aria-hidden="true"></div><h2 id="frh">쓰고 있는 AI 를 골라 주세요</h2>
 <div class="frbd one"><div class="frg">${[['claude','Claude','Claude 구독으로 써요'],['codex','Codex','ChatGPT 구독으로 써요'],['gemini','Gemini','Google 계정으로 써요'],['local','Mac 안의 AI','구독 없이 써요']].map(row).join('')}</div></div>
 <div class="frft"><button type="button" class="frq" data-fr="skip">${FR.connOnly?'닫기':'둘러보기'}</button><button type="button" class="frq" data-fr="scan"${AISCAN?' disabled':''}>${AISCAN?'<i class="frsp"></i>찾는 중':'다시 찾기'}</button></div></div>`
};
doc.addEventListener('toggle',e=>{if(e.target.matches?.('.frmore'))FR.openF=e.target.open},true);
/* 처음 시작하면 바로 한 번 맡겨 보게 한다 */
const oldStart=frStart;
frStart=function(){oldStart();let n=0;const t=setInterval(()=>{if(++n>40||FR.err){clearInterval(t);return}if(!FR.open&&X.on){clearInterval(t);if((FR.st?.ai||[]).some(v=>v.state==='ready')&&D.firstrun)D.firstrun.no_ai=false;setView(viewPick()||(ids().length&&!easy()?'expert':'simple'));renderHome();if(!ids().length||FR.replay){FR.replay=false;setTimeout(firstTour,500)}}},150)};
/* 단추가 이미 말하는 것은 줄에 또 적지 않는다 */
const oldAIrow=frAIrow;
frAIrow=function(a){const t=doc.createElement('template');t.innerHTML=oldAIrow(a);if(a.state!=='ready')t.content.querySelector('.frtx span')?.remove();return t.innerHTML};

function viewPick(){try{return localStorage.getItem('plopView')}catch{return ''}}
const oldReset=frReset;
frReset=function(){FR.replay=true;oldReset()};
