/* 명령과 단축키: 메뉴에 있는 일을 이름으로 바로. ⌘K 에 이름을 쓰거나 > 로 시작하면 명령만 */
const APPLE=/Mac|iPhone|iPad/.test(navigator.platform||navigator.userAgent),INTAB=matchMedia('(display-mode: browser)').matches;
/* 브라우저 탭에서는 ⌘N 과 ⌘숫자를 브라우저가 먼저 가져가서 ⌥ 로 받는다 */
const NEWK=INTAB?(APPLE?'⌥':'Alt '):MOD;
const SETFIND=[
 ['perm','권한 단계','basic manual auto super 허용 묻기 승인'],['perm','권한 기록','허용 거절'],['perm','터미널에서 묻는 것도 plop 에서 답하기','권한 요청 claude codex'],
 ['eng','쓸 AI','claude codex gemini 모델'],['eng','계정 추가','로그인 구독'],['eng','Google','gmail drive 메일 구글'],['eng','Google 캘린더','구글 외부 연결 바깥 연결 일정 커넥터'],['eng','Google 드라이브','구글 외부 연결 바깥 연결 파일 커넥터'],
 ['use','사용량','한도 남은'],
 ['look','보기 방식','간단히 자세히 초보 전문가 쉬운'],['look','화면 스타일','다크 라이트 어둡게 밝게 테마'],['look','설명 수준','결과 보고 요약 파일 이름'],['look','언어','영어 english language'],['look','소리','효과음 끄기'],['look','소리 종류','물방울'],['look','밤에는 작게','소리'],
 ['memo','먼저 찾아오기','메모 제안 추천 자료 끄기'],['memo','그림','메모 입체 선 일러스트'],
 ['noti','끝난 일','알림'],['noti','새 소식','알림'],['noti','멈춘 일','알림 문제'],['noti','외부 AI 작업','다른 앱 터미널에서 시작한 일 알림'],['noti','조용한 시간','알림 밤 방해 금지'],['noti','알림 소리',''],['noti','잠금 화면에서 내용 가리기','알림'],
 ['mac','손쉬운 사용','권한 접근성 기기 제어 오버라이드 mac'],['mac','화면 기록','권한 화면 보기 mac'],['mac','자동화','권한 mac'],['mac','파일 및 폴더','권한 디스크 데스크탑 문서 다운로드 mac'],['mac','기기','아이폰 연결 qr 폰'],['mac','Chrome','크롬 확장 프로그램 웹사이트 연결 mac'],['mac','잠깐 멈추기','정지'],['mac','작업 중 Mac 잠자기 방지','잠자기'],['mac','키 추가','api 열쇠'],['mac','보관한 스레드','보관함'],['mac','최근 삭제된 항목','휴지통 복원'],
 ['help','할 수 있는 것','도움말 예시'],['help','단축키','키보드'],['help','처음 안내 다시 보기','시작'],['help','의견 보내기','문의 오류']];
const pageName=p=>(SG3.find(g=>g[0]===p)||[])[1]||'';
const flat=v=>v.toLowerCase().replace(/\s+/g,'');
const findSettings=q=>{const w=flat(q);if(!w)return [];
 const has=(s,at)=>[s,tl(s)].some(v=>at?flat(v).startsWith(w):flat(v).includes(w));
 const rank=([p,l,k])=>has(l,1)?0:has(l)?1:has(k)?2:has(pageName(p))?3:9;
 const all=SETFIND.filter(([,l])=>macHere()||l!=='Chrome'&&!MACP.some(m=>m[1]===l)).map(r=>[rank(r),r]).filter(r=>r[0]<9).sort((a,b)=>a[0]-b[0]),near=all.filter(r=>r[0]<3);
 return (near.length?near:all).map(r=>r[1])};
const CMDS=()=>{
 const work=inWork()&&!X.tool,dev=!easy();
 return [
  ['홈','home',symbol(),{},''],['작업실','main','wb',{},''],['내 차례','inbox','tray',{},''],['메모','memo','note',{},''],['만든 것','made','box',{},''],['자동화','auto','loop',{},''],['기록','history','record',{},''],
  ['새 스레드','new','pencil',{},NEWK+'N'],['새 프로젝트','new-project','plus',{},''],['새 자동화','new-auto','loop',{},''],
  ['프로젝트 목록 접기, 펼치기','sidebar','panel',{},MOD+'B',work],['검토 창 접기, 펼치기','inspector','side',{},MOD+'\\',work],['활동과 터미널 접기, 펼치기','activity','low',{},MOD+'J',work&&dev],
  ['바뀐 것 보기','inspect-tab','split',{tab:'changes'},'',work&&dev],['파일 보기','inspect-tab','doc',{tab:'files'},'',work&&dev],['터미널 열기','inspect-tab','shell',{tab:'terminal'},'',work&&dev],['파일 내용 찾기','file-search','search',{},'',work&&dev],
  ['대화만 크게 보기','focus','widen',{},'',work],['나란히 보기','spread','columns',{},'',work],
  [dev?'간단히 보기':'자세히 보기','view','tune',{v:dev?'simple':'expert'},''],
  ['라이트 화면','theme','sun',{value:'w'},''],['다크 화면','theme','moon',{value:'k'},''],['화면은 Mac 에 맞추기','theme','half',{value:'a'},''],
  ['단축키 보기','keys','keyb',{},'?'],['설정 열기','preferences','settings',{page:SG3[0][0]},MOD+',']
 ].filter(c=>c[5]!==false)
};
const cmdRow=([l,a,i,d,k])=>option(a,l,i,d,'',k?`<kbd>${esc(k)}</kbd>`:'');
const setRowHit=([p,l])=>option('setting-row',l,'settings',{p,l},pageName(p));
/* 설정 창 안의 찾기도 같은 목록에서 바로 */
sfInput=function(v){
 SF.q=v.trim();clearTimeout(SF.t);SF.items=findSettings(SF.q).map(([page,label])=>({page,label}));SF.done=SF.q;SF.seq++;sfPaint()
};
const oldOpen=openSetting;
openSetting=function(p){if(SG3.some(g=>g[0]===p)){if(S.settingsOpen)settingsChoose(p);else settingsOpen(p);sfPaint()}else oldOpen(p)};
for(const [k,l] of SG3)SETP[k]??=l;
/* 보기 방식: 간단히는 대화와 결과만, 자세히는 도구까지 */
function setView(v){
 try{localStorage.setItem('plopView',v)}catch{}
 if(easy()&&X.tab!=='preview'){if(X.tab==='terminal')cancelTerm();X.tab='preview';write('inspector','preview')}
 if(X.index){sidebar();renderTool();renderControls();if(seesPanel())renderInspector()}
}
const viewSeg=()=>`<div class="setting"><span>보기 방식</span><div class="seg" role="group" aria-label="보기 방식">${[['simple','간단히'],['expert','자세히']].map(([v,l])=>btn('view',l,l,(v==='simple')===easy()?'chosen':'',{v},'aria-pressed="'+((v==='simple')===easy())+'"')).join('')}</div></div>`;
