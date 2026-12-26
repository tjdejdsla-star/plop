/* 설정 › AI 의 "바깥 연결": 캘린더, 메일, 드라이브. 로그인은 사람이 claude.ai 의 커넥터 화면에서 하고, plop 은 연결됐는지만 본다.
   연결하고 이 창으로 돌아오면 저절로 다시 확인한다 */
const OUTER_AT='https://claude.ai/settings/connectors';
const OUTER_NAME={calendar:'Google 캘린더',mail:'Gmail',drive:'Google 드라이브'};
const OUTER_WAIT=90000;   // 알아보는 데 길면 1분쯤 걸린다
const outer={items:null,seen:0,error:'',read:0,loading:false,until:0,went:'',timer:0};
const outerLooking=()=>Date.now()<outer.until;
async function outerLoad(){
 if(outer.loading)return;outer.loading=true;outer.read=Date.now();
 try{
  const d=await jget('/connectors'),was=JSON.stringify([outer.items,outer.error]),known=outer.seen;
  Object.assign(outer,{items:asList(d.items),seen:d.at||0,error:d.error||''});
  if(outer.seen>known||outer.error)outer.until=0;
  if(outer.went&&outer.items.some(i=>i.kind===outer.went&&i.state==='on'))outer.went='';
  if(was!==JSON.stringify([outer.items,outer.error])||!outerLooking())redrawSettings()
 }catch{outer.until=0}
 finally{
  outer.loading=false;clearTimeout(outer.timer);
  if(outerLooking()&&S.settingsOpen)outer.timer=setTimeout(outerLoad,1500)
 }
}
async function outerLook(){
 if(outerLooking())return;
 outer.until=Date.now()+OUTER_WAIT;redrawSettings();
 try{await post1('/connectors',{refresh:true})}catch{outer.until=0;redrawSettings();message('확인하지 못했어요. 다시 시도하세요');return}
 outerLoad()
}
async function outerUse(kind){
 const off=outer.items.filter(i=>(i.state==='paused')!==(i.kind===kind)).map(i=>i.kind);
 try{await post1('/connectors',{off})}catch{message('바꾸지 못했어요. 다시 시도하세요')}
 await outerLoad();redrawSettings()
}
function outerRow(i){
 const name=OUTER_NAME[i.kind]||esc(i.label),use=i.state==='on'||i.state==='paused';
 if(use)return s3r(name,`<button type="button" class="s3sw" role="switch" data-s3="linkuse" data-v="${i.kind}" aria-checked="${i.state==='on'}" aria-label="${name}"></button>`,i.state==='on'?asList(i.can).join(' · '):'쓰지 않아요');
 const wait=outerLooking()?'<span class="s3q">확인 중</span>':'';
 return s3r(name,wait||`<button type="button" class="s3b" data-s3="linkgo" data-v="${i.kind}">연결</button>`,outer.went===i.kind?'Claude 화면에서 연결을 누르고 돌아오면 확인해요':outer.error)
}
/* GitHub: 저장소 이름까지 한 줄로. 로그인은 GitHub 화면에서 코드를 넣는다 */
const hubGit={v:null,read:0,code:'',busy:false};
async function gitLoad(){
 hubGit.read=Date.now();
 try{const v=await jget('/gh?repos=1');if(JSON.stringify(v)!==JSON.stringify(hubGit.v)){hubGit.v=v;if(v.state==='ready')hubGit.code='';redrawSettings()}}catch{}
}
async function gitPress(){
 if(hubGit.busy)return;hubGit.busy=true;redrawSettings();
 const login=hubGit.v?.state==='login';
 try{
  const d=await post1('/gh/setup',{action:login?'login':'install',confirm:true},60000);
  if(login){hubGit.code=d.code||'';if(/^https:\/\/github\.com\//.test(d.url))window.open(d.url,'_blank','noopener,noreferrer')}
  else message(d.say||'준비하고 있어요')
 }catch(e){message(failure(e,'GitHub 을 연결하지 못했어요'))}
 hubGit.busy=false;redrawSettings()
}
function gitRow(){
 if(Date.now()-hubGit.read>15000)gitLoad();
 const v=hubGit.v;if(!v)return '';
 if(v.state==='ready')return s3r('GitHub',`<span class="s3q">${esc(v.user||'연결됨')}</span>`,asList(v.repos).map(r=>r.name).join(' · '));
 return s3r('GitHub',hubGit.code?`<span class="s3q">${esc(hubGit.code)}</span>`:`<button type="button" class="s3b" data-s3="linkgit"${hubGit.busy?' disabled':''}>연결</button>`,hubGit.code?'GitHub 화면에 이 코드를 넣어 주세요':'')
}
function outerBox(){
 if(Date.now()-outer.read>15000)outerLoad();
 const git=gitRow();
 if(!outer.items?.length)return git&&s3box('바깥 연결',[git]);
 return s3box('바깥 연결',[...outer.items.map(outerRow),git].filter(Boolean))
}
/* 연결하고 이 창으로 돌아오면 저절로 확인하므로, 손으로 다시 확인하는 것은 더 보기에 둔다 */
const outerAgain=()=>outer.items?.length?s3r('바깥 연결 상태',`<button type="button" class="s3b" data-s3="linklook"${outerLooking()?' disabled':''}>다시 확인</button>`):'';
doc.addEventListener('click',e=>{
 const b=e.target.closest?.('#wdS [data-s3^=link]');if(!b)return;
 e.stopPropagation();
 if(b.dataset.s3==='linkgit')gitPress();
 if(b.dataset.s3==='linklook')outerLook();
 if(b.dataset.s3==='linkuse')outerUse(b.dataset.v);
 if(b.dataset.s3==='linkgo'){outer.went=b.dataset.v;window.open(OUTER_AT,'_blank','noopener,noreferrer');redrawSettings()}
},true);
window.addEventListener('focus',()=>{if(hubGit.code&&S.settingsOpen)gitLoad();if(outer.went&&S.settingsOpen)outerLook()});

