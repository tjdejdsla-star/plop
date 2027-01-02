// 서버나 실제 승인에 접근하지 않고 배포용 화면의 목록과 이동 함수를 검사한다.
import vm from 'node:vm';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
const html=readFileSync(new URL('../web/index.html',import.meta.url),'utf8');
function slice(a,b){
 const i=html.indexOf(a), j=html.indexOf(b,i);
 assert.ok(i>=0&&j>i,a);return html.slice(i,j);
}
const S={pjOpen:{},sel:{},ib:{me:[],new:[]},stack:[],page:'plop'};
const D={asks:[{id:13},{id:13},{id:14}],done:[{id:7},{id:41}]};
const req=(id,ref)=>({id,updated:100-id,need:{ref,text:ref},phase:'me',project:'p'});
const shown=[];
const layers=new Set();
const location=new URL('http://plop.test/');
const history={state:null,
  replaceState(state,_,path){this.state=state;location.href=new URL(path,location).href},
  pushState(state,title,path){this.replaceState(state,title,path)}
};
const state=vm.createContext({S,D,location,history,addEventListener(){},wdApp:()=>false,wbLoad(){},
  deskOpen:()=>false,pjKeep(){},pjEl:()=>null,aiK:x=>x,LOOSE:'-',ic:()=>'',findThread:()=>null,
  root:{classList:{contains:name=>layers.has(name)}},sheetClose(){layers.delete('wd-task')},
  SW:{cardsSig:'x',lists:{},loose:[]},cardsAll:()=>[{name:'p',threads:[
    {id:7,end:{job:41},phase:'new'}, {id:42,end:{job:7},phase:'done'},
    {id:10,phase:'run'},req(11,'hold:11'),{id:60,phase:'done'}]}],
  wToast(){},post(){},$:()=>({querySelectorAll:()=>[{dataset:{ref:'ask:14'},getClientRects:()=>[1],closest:()=>null,scrollIntoView(){shown.push('ask:14')},querySelector:()=>null}]}),localStorage:{getItem:()=>null},setInterval(){},
  LEGACY:[],render(){},lgFor(){},narClose(){},narOn:()=>false,settingsClose(){},ibLoad(){},inboxReset(){},pjEnter(){},pjShow(){},nbPost(){},ORD:{mine:0,run:1}});
const a=vm.runInContext([
 slice('// start workbench-navigation.js','// end workbench-navigation.js'),
 slice('// start decision-receipts.js','// end decision-receipts.js'),
 slice('// start live-projects.js','// end live-projects.js'),
 slice('const esc=s=>String(s==null?', '\n'),
 slice('const mineN=', '\n'),
 ...['inbox-data.js','turncard.js'].map(f=>readFileSync(new URL('../web/'+f,import.meta.url),'utf8')),
 slice('function work(){\n  const pending=', 'function markOf('),
 slice('function doneOf(id){','function doneHTML('),
 readFileSync(new URL('../web/inbox-view.js',import.meta.url),'utf8'),
 slice('function defSel(pg)', 'function pageHTML(id,m)'),
 slice('const dkey=d=>','\n'),
 slice('function workDismiss(){','function syncWorkLayer(){'),
 slice('function go(page,only){','function freshFor('),
 slice('function openKey(key){','var OH0='),
 slice('function hpKey(){','\n'),
 '({defSel,pendingRows,resultRows,turnResults,work,looseAsks,mineN,doneOf,openJobResult,openKey,hpKey,go,wbRoute})'
].join('\n'),state);
D.inbox={pending:[req(21,'ask:13'),req(22,'ask:13'),req(23,'ask:15'),req(24,'ship:13')]};
S.ib.new=[{id:7,project:'p',phase:'new',end:{job:41}},{id:7},req(21,'ask:13')];
assert.equal(a.mineN(),3);
assert.equal(a.looseAsks().map(x=>x.id).join(), '14');
assert.equal(a.resultRows().map(x=>x.id).join(),'7');
assert.equal(a.work().map(x=>x.t.id).join(),'21,24,10');
layers.add('wd-task');
a.go('inbox');assert.equal(S.page,'inbox');assert.equal(layers.has('wd-task'),false);
assert.equal(a.defSel('inbox'),null);
// 결과 7이 속한 스레드는 42, 스레드 7이 낸 결과는 41이다. 같은 숫자로 열지 않는다.
a.openKey('done:7');assert.equal(S.sel.projects,'chat:42');assert.equal(S.pjOpen.p,true);
a.openKey('done:41');assert.equal(S.sel.projects,'chat:7');
a.openJobResult(7);assert.equal(S.stack.at(-1).id,'job:7');assert.equal(a.hpKey(),'done:7');
assert.equal(a.doneOf('job:7').t.id,42);assert.equal(a.doneOf('job:7').d.id,7);
assert.equal(a.doneOf(7).jid,41);
assert.equal(a.doneOf('job:10').t,null);
assert.equal(a.doneOf(60).jid,null);
a.openJobResult(a.doneOf(7).jid);assert.equal(a.hpKey(),'done:41');
a.openKey('done:999');assert.equal(S.stack.at(-1).id,'job:999');
a.openKey('ask:14');assert.equal(S.page,'inbox');assert.equal(shown.at(-1),'ask:14');   // 스레드가 없는 물음은 내 차례의 그 카드로
// 없앤 화면의 옛 주소는 프로젝트로 간다.
a.openKey('today');assert.equal(S.page,'projects');assert.equal(S.stack.length,0);
a.openKey('notif');assert.equal(S.page,'projects');
a.openKey('notif:answer');assert.equal(S.page,'inbox');
D.inbox.pending=[]; D.ibGen=1; D.asks=[];
a.go('inbox');assert.equal(a.mineN(),0);
assert.equal(a.work().map(x=>x.t.id).join(),'10');
S.on=true;
a.go('workbench');assert.equal(location.hash,'#workbench');
a.wbRoute.open(7);assert.equal(location.hash,'#workbench/thread/7');
a.go('inbox');assert.equal(location.hash,'');
location.hash='#open=job:7';
a.go('inbox');assert.equal(location.hash,'#open=job:7');
// 대화 7의 새 결과는 작업 41이다. 작업 7은 별도 결과로 남아야 한다.
D.done=[{id:41,title:'같은 제목'},{id:7,title:'같은 제목'},{id:41},{id:99},{id:10},{}];
D.jobs=[{id:10}];
S.ib.new=[];
assert.equal(a.mineN(),0);
assert.equal(a.doneOf('job:99').d.id,99);
assert.equal(a.doneOf('job:41').d.title,'같은 제목');
// 승인을 여는 것만으로 요청이 사라지지 않는다. 같은 제목·같은 숫자의 다른 결과는 남긴다.
D.asks=[{id:7,kind:'올리기',job:{id:41,title:'같은 제목'}}];
D.inbox={pending:[req(99,'ask:7')],result_jobs:[41,7]};
S.ib.new=[{id:88,phase:'new',end:{job:41}}];
assert.equal(a.resultRows().length,0);
assert.equal(a.turnResults().byRef.get('ask:7').id,41);
a.openJobResult(41);
assert.equal(S.stack.at(-1).id,'job:41');
assert.equal(a.mineN(),1);
D.inbox.pending=[]; S.ib.new=[]; D.asks=[];
D.mine=[{id:'m7',job:99}];
D.inbox.pending=[req(41,'mine:m7'),req(99,'job:7')];
assert.equal([...a.turnResults().held].join(),'99,7');
D.inbox.pending=[{...req(41,'memo:7'),end:{job:41}}];
assert.equal(a.turnResults().held.size,0);
console.log('workflow_web OK');
