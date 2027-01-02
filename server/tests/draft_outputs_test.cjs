// 검토 창에서 시안 여섯 개와 비교 문서, 다른 파일, 설명을 각각 한 번만 연다.
const assert=require('node:assert/strict');
const path=require('node:path');
const src=require('node:fs').readFileSync(path.join(__dirname,'../web/desktop/inspector.js'),'utf8');
const file={name:'비교.html',kind:'html',url:'/jobs/5/file'};
const items=Array.from('ABCDEF',(key,i)=>({key,group:i<3?'잠금 화면':'모아보기',name:key,file:{url:'/jobs/5/draft/'+key,kind:'html'}}));
const j={status:'done',drafts:{items,main_is_draft:false},file,report:{said:'설명'},show:[
 {kind:'page',url:'/done/5/show/1',caption:'예시'}, {kind:'pair'}
]};
const X={job:5,panel:j,output:3};
const active=require('node:vm').runInNewContext(
 src.slice(src.indexOf('const jobFile='),src.indexOf('function chooseJob('))+'\nactiveOutput',
 {X,asList:x=>x||[],resultCard:{called:x=>x}});
assert.equal(active().item.label,'모아보기 · D');
assert.equal(active().list.length,9);
assert.equal(active().list[7].url,file.url);
assert.equal(active().list[8].kind,'notes');
j.drafts.all_items=items;
j.drafts.items=items.slice(3);
assert.equal(active().list.length,9);
assert.equal(active().list[0].url,'/jobs/5/draft/A');
j.show.push({kind:'page',url:'/done/5/show/2',main:true});
assert.equal(active().list.length,9);
assert.equal(active().list[7].url,'/done/5/show/2');
j.drafts.main_is_draft=true;
j.show=[{...file,kind:'page'}];
assert.equal(active().list.length,7);
delete j.drafts;
assert.equal(active().list.length,1);
assert.equal(active().item.url,file.url);
j.show.push({kind:'file',name:'자료.zip',url:'/done/5/show/3'});
assert.deepEqual(Array.from(active().list,o=>o.url),[file.url,'/done/5/show/3']);

const card=require('node:fs').readFileSync(path.join(__dirname,'../web/resultcard.js'),'utf8');
const pieces=require('node:vm').runInNewContext(
 card.slice(card.indexOf('function pieces('),card.indexOf('const viewAs='))+'\npieces',
 {list:x=>x||[],safe:x=>x,keyOf:()=>'',see:()=>({})});
const show=[0,1].map(i=>({url:'/done/5/show/'+i+'/doc',name:'설명.md',kind:'doc'}));
const docs=show.map(m=>({url:m.url.replace('/doc','?raw=1'),name:m.name,kind:'글'}));
const files=[file,...items.map(a=>({...a.file,draft_key:a.key})),...docs];
assert.deepEqual(Array.from(pieces({drafts:{items},show,files}).files,f=>f.url),[file.url,...show.map(m=>m.url)]);
assert.equal(pieces({show,files}).files.length,9);

// 이름이 같은 대표 파일과 추가 파일도 서로 다른 주소를 유지한다.
j.file={name:'안내.txt',kind:'text',url:'/jobs/5/file'};
j.show=['안내.txt','일정.txt'].map((name,i)=>({name,kind:'text',url:'/done/5/show/'+i}));
const three=[j.file,...j.show];
const fileRows=require('node:vm').runInNewContext(
 card.slice(card.indexOf('const called='),card.indexOf('function comparing('))+'\nfileRows',
 {ic:()=>'',typeOf:()=>[],esc:x=>x,safe:x=>x,viewAs:m=>m.kind==='text'});
assert.equal(fileRows(three,(id,row)=>id+row,'beside'),
 'beside:0<span>안내.txt (1)</span>beside:1<span>안내.txt (2)</span>beside:2<span>일정.txt</span>');
assert.equal(three[0].name,'안내.txt');
const downloads=fileRows(three.slice(0,2).map((f,i)=>({...f,name:'플롭-'+i+'-자료.zip',kind:'zip'})));
assert.match(downloads,/href="\/jobs\/5\/file\?download=1" download aria-label="자료 \(1\) 다운로드"/);
assert.match(downloads,/href="\/done\/5\/show\/0\?download=1" download aria-label="자료 \(2\) 다운로드"/);
for(const [i,f] of three.entries()){
 X.output=i;
 assert.equal(active().list.length,3);
 assert.equal(active().item.url,f.url);
}
assert.equal(new Set(active().list.map(o=>o.label)).size,3);
j.show.push({...j.show[0]});
assert.equal(active().list.length,3);
j.show[0].main=true;
assert.equal(active().list.length,2);
j.file=file;
j.show=[{kind:'page',url:'/done/5/show/0'},{kind:'page',url:'/done/5/show/1'}];
assert.equal(active().list.length,3);
j.show[0].main=true;
assert.equal(active().list.length,2);

const beside=require('node:vm').runInNewContext(
 card.slice(card.indexOf('function beside('),card.indexOf('function body('))+'\nbeside',
 {pieces,list:x=>x||[]});
const media={kind:'image',name:'안내.txt',url:'/done/5/show/0'};
const blocks=[{t:'pics',items:[media]}];
assert.deepEqual(Array.from(beside({blocks,show:[media],files:three}).files,f=>f.url),[three[0].url,three[2].url]);
// 프로젝트 대화에는 설명 없이 파일 또는 첨부만 올 수 있다. 주소가 같은 것만 한 번 표시한다.
const turns=[];
const rounds=require('node:fs').readFileSync(path.join(__dirname,'../web/draftrounds.js'),'utf8');
const api=require('node:vm').runInNewContext(rounds+card+'\nresultCard',
 {matchMedia:()=>({matches:true}),ic:()=>'',esc:x=>x,turnCard:{list:()=>turns,safe:x=>x,comparing:()=>true,waits:x=>!x.answered}});
const report=data=>api.report({kind:'result',job:5,head:'안내문을 만들었어요.',...data});
for(const data of [{files:three},{show:three},{blocks:[],files:three.slice(0,2),show:three.slice(1)}]){
 const html=report(data);
 assert.deepEqual(Array.from(html.matchAll(/class="rc-file"[^>]*><span>([^<]+)<\/span>/g),m=>m[1]),
  ['안내.txt (1)','안내.txt (2)','일정.txt']);
}
const photo={kind:'image',url:'/done/5/show/4',caption:'새 사진'};
assert.match(report({show:[photo]}),/새 사진 크게 보기/);
const mixed=report({blocks,files:three,show:[media,photo]});
assert.equal((mixed.match(/크게 보기/g)||[]).length,1);
assert.match(mixed,/새 사진 크게 보기/);
assert.equal((mixed.match(/class="rc-file"/g)||[]).length,2);
const pair={kind:'pair',before:media.url,after:photo.url};
assert.deepEqual(Array.from(beside({blocks,show:[pair]}).pics,m=>m.url),[photo.url]);
for(const block of [{t:'cards',items:[{photo:media.url}]},{versus:[{photo:media.url}]}]){
 assert.deepEqual(Array.from(beside({blocks:[block],show:[media,photo]}).pics,m=>m.url),[photo.url]);
}
assert.equal((report({show:[photo,photo]}).match(/크게 보기/g)||[]).length,1);
const partial=report({files:[file],missed:'사진이 없어요.',failed:true,next:[{do:'retry',label:'다시 하기'}]});
assert.match(partial,/비교.html/);
assert.match(partial,/사진이 없어요/);
assert.match(partial,/다시 하기/);
assert.doesNotMatch(report({files:[],show:[]}),/rc-file|rc-pics|rc-group/);
const isDraft=require('node:vm').runInNewContext(
 card.slice(card.indexOf('function isDraft('),card.indexOf('function draftFiles('))+'\nisDraft');
const choosing={ref:'job:5',picks:[{label:media.name,pic:{url:'/jobs/5/draft/A'}}]};
assert.equal(isDraft(media,choosing),false);
assert.equal(isDraft(choosing.picks[0].pic,choosing),true);
turns.push({card:choosing});
const pending=report({files:[items[0].file,file],show:[{...items[0].file,kind:'page',thumb:'/thumb'},photo]});
assert.equal((pending.match(/크게 보기/g)||[]).length,1);
assert.match(pending,/새 사진 크게 보기/);
assert.equal((pending.match(/class="rc-file"/g)||[]).length,1);
assert.match(pending,/비교.html/);
assert.doesNotMatch(report({drafts:{items:[items[0]]}}),/rc-drafts/);
const result={kind:'result',job:5,drafts:{items}};
// 다른 방에서 고르는 중이라도, 여기에 카드가 없으면 시안이 목록에서 사라지지 않는다.
const same={...result,drafts:{items:items.slice(0,1)}};
assert.match(api.report(same,[]),/rc-drafts/);
assert.doesNotMatch(api.report(same,turns),/rc-drafts/);
const firstGroup=api.draftSign([result]);
const past=api.draftSign([{...result,latest:false}]);
turns[0].answered=true;
const skipped=api.draftSign([result]);
assert.notEqual(skipped,firstGroup);
assert.match(report({drafts:{items:[items[0]]}}),/rc-drafts/);
assert.equal(api.draftSign([{...result,latest:false}]),past);
turns.length=0;
assert.equal(api.draftSign([result]),skipped);
turns.push({card:{...choosing,picks:[{pic:items[3].file}]}});
assert.notEqual(api.draftSign([result]),firstGroup);
assert.notEqual(api.draftSign([result]),skipped);
assert.doesNotMatch(report({drafts:{items:[items[3]]}}),/rc-drafts/);
turns.length=0;
const unnamed=show.map(({kind,url})=>({kind,url}));
assert.deepEqual(Array.from(pieces({job:5,show:unnamed,files:[file]}).files,f=>f.url),[file.url,...show.map(m=>m.url)]);
assert.equal(pieces({job:5,show:[{kind:'doc',url:'/done/5/doc'}],files:[three[0]]}).files.length,1);
const mixedDocs=[{...show[0],main:true},show[1]];
assert.deepEqual(Array.from(pieces({job:5,show:mixedDocs,files:docs},true).files,f=>f.url),[show[1].url]);
assert.deepEqual(Array.from(pieces({job:5,show:mixedDocs,files:docs},false).files,f=>f.url),show.map(m=>m.url));
const sliced=report({drafts:{items:items.slice(3),all_items:items}});
assert.match(sliced,/잠금 화면/);
assert.match(sliced,/모아보기/);

// 다시 만든 시안은 지금 판을 보이고, 앞 판은 단추 하나에서 고른다. 앞 판만 있어도 길이 남는다.
const draftRounds=require('node:vm').runInNewContext(rounds+'\ndraftRounds',{ic:()=>''});
const olds=[2,1].map(round=>({round,items:[{...items[0],name:round+'차 그림',file:{url:'/jobs/5/draft/'+round+'-A'}}]}));
const again={drafts:{round:3,items:items.slice(0,1)},past_drafts:olds};
assert.match(report(again),/rc-rounds[^>]*>3차 시안/);
assert.doesNotMatch(report(again),/2차 그림/);
assert.doesNotMatch(report({drafts:{round:1,items}}),/rc-rounds/);
assert.match(report({files:[file],past_drafts:olds}),/비교\.html[^]*rc-rounds[^>]*>이전 시안/);
turns.push({card:choosing});
assert.match(report(again),/rc-rounds[^>]*>이전 시안/);
turns.length=0;
const said=s=>Array.from(draftRounds.rows(again,s,true,n=>{s.round=n}),([label,,on])=>label+(on?' *':''));
const eye={};
assert.deepEqual(said(eye),['3차 시안 *','2차 시안','1차 시안']);
draftRounds.rows(again,eye,true,n=>{eye.round=n})[2][1]();
assert.deepEqual(said(eye),['3차 시안','2차 시안','1차 시안 *']);
assert.equal(draftRounds.items(again,eye)[0].file.url,'/jobs/5/draft/1-A');
assert.deepEqual(Array.from(draftRounds.rows({past_drafts:olds},{},false),r=>r[0]),['2차 시안','1차 시안']);
assert.equal(draftRounds.rows({past_drafts:olds},{round:1},false).at(-1)[0],'접기');

// 스레드가 없는 예전 결과 창에도 마지막 한 개만 남기지 않는다.
const page=require('node:fs').readFileSync(path.join(__dirname,'../web/page.html'),'utf8');
const box={insertBefore(p){this.text=p.text}};
const sheet=require('node:vm').runInNewContext(
 page.slice(page.indexOf('var DR={by:'),page.indexOf('/* 스레드가 있으면 새 시안'))+
 page.slice(page.indexOf('function drNote('),page.indexOf('function itemO('))+
 '\n({applyState,read(d){box.text=null;drNote(d,drOf(d));return box.text}})',
 {applyState(){},h:(tag,cls,text)=>({text,appendChild(){}}),box,$:()=>box});
const selection='잠금 화면 · B, 모아보기 · F';
const old={id:5,path:'비교',drafts:{items,picked:'F',selection}}, final={id:5,path:'최종',from_drafts:{key:'F',name:'F',selection}};
sheet.applyState({done:[old,final]});
for(const row of [old,final])assert.equal(sheet.read(row),selection);

// 대화에 물음이 빠진 경우, 같은 스레드의 별도 물음, 다른 프로젝트의 카드를 구분한다.
const thread={id:3,project:'여름 음악회',card:{ref:'job:5'}};
const waiting=[thread,{...thread,card:{ref:'ask:7'}},{...thread,id:9,project:'겨울 음악회',card:{ref:'job:9'}}];
const roomItems=require('node:vm').runInNewContext(
 page.slice(page.indexOf('function rmItems('),page.indexOf('function roomHTML('))+'\nrmItems',
 {turnCard:{list:()=>waiting},rmAsk:x=>'['+x.card.ref+']',rmDone:()=>'(결과)'});
assert.equal(roomItems(thread.project,[]),'[job:5][ask:7]');
const question={k:'ask',id:7,state:'pending',line:3};
assert.equal(roomItems(thread.project,[question,{k:'done',line:3,job:5},question]),'[ask:7](결과)[job:5]');
assert.equal(roomItems('없는 프로젝트',[]),'');

// 같은 판의 읽음 알림이 늦어도 이어 보고, 새 결과와 다른 판은 처음부터 본다.
const unseen=require('node:vm').runInNewContext(
 card.slice(card.indexOf('function unread()'),card.indexOf('let ticking=',card.indexOf('function unread()')))+'\nunread()',
 {keyOf:i=>[i.kind,i.job,i.round||1].join(':')});
const oldCard={kind:'result',job:77,round:2,fresh:true};
const oldKey='result:77:2';
const mockLog={querySelector:selector=>selector};
unseen.read([oldCard],true);
assert.equal(unseen.waiting,true);
unseen.met(oldKey);
assert.equal(unseen.half,oldKey);
unseen.read([oldCard],true,oldKey);
assert.equal(unseen.waiting,false);
unseen.resume(oldKey);
unseen.read([oldCard,{...oldCard,round:3}],false);
assert.equal(unseen.first(mockLog),'[data-card="result:77:3"]');
unseen.read([oldCard,{...oldCard,job:78}],true,oldKey);
assert.equal(unseen.first(mockLog),'[data-card="result:78:2"]');
// 세 번째 차례를 먼저 골라도 아직 못 본 두 번째 차례는 남는다.
unseen.read([oldCard,{...oldCard,round:3}],true);
unseen.met('result:77:3');
assert.equal(unseen.first(mockLog),'[data-card="result:77:2"]');
assert.equal(unseen.half,'result:77:3');
