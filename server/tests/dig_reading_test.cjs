// node server/tests/dig_reading_test.cjs
const assert=require('node:assert/strict'),fs=require('node:fs'),path=require('node:path'),vm=require('node:vm');
const src=fs.readFileSync(path.join(__dirname,'../web/dig.js'),'utf8');
const S={dig:{art:'none'}};
const {read,front,pic,titleHTML,digTabSignal,digTileLine}=vm.runInNewContext(src+'\n;({read:digReadingData,front:digReadingOf,pic:digPicOf,titleHTML:digTitleHTML,digTabSignal,digTileLine})',{S,URL,API:'',esc:t=>t});
const item={key:'s1',kind:'영상',src:'Apple Developer',day:'오늘',title:'애플의 유리 효과',one:'화면 곡선에 맞춰요.',why:'화면 곡선에 맞춰요',pic:{l:'light',d:'dark'}};
const snapshot=JSON.stringify(item);
assert.equal(front(item).kind,'영상');
assert.ok(titleHTML('유리·모서리 공식 영상').includes('>유리·모서리</span>'));
assert.equal(titleHTML('사례가아주긴·자료이름입니다'),'사례가아주긴·자료이름입니다');
assert.equal(read(item).why,'');
assert.equal(read(item).source,'Apple Developer');
assert.equal(read({...item,day:'이번 주',when:'12월 26일'}).date,'12월 26일');
assert.equal(read({...item,src:'https://gallery.example/path?a=b'}).source,'gallery.example');
assert.equal(read({...item,src:'',url:'https://news.example/articles/12'}).source,'news.example');
assert.equal(read({...item,src:'자료',kind:null}).source,'');
const empty=read({title:'   ',one:'  ',sum:'첫 문장',points:[]});
assert.equal(empty.title,'첫 문장');
assert.equal(empty.lead,'');
assert.equal(read({}).title,'제목 없는 메모');
const sparse=read({title:'안내',one:'안내.',why:'안내',points:[{d:''},{t:'준비',d:'종이 한 장.'},{d:'종이한장'},{t:'시간',d:'10분'},{d:'세 번째'}]});
assert.equal(sparse.lead,'');
assert.equal(sparse.facts.length,2);
assert.equal(sparse.facts[1].d,'10분');
assert.equal(read({title:'한글',one:'한 글',sum:'요약'}).lead,'요약');
assert.equal(front({...item,key:'m1'}),null);
assert.equal(pic(item,false),'');
assert.equal(pic(item,true),'');
for(const mode of ['solid','line']){
  S.dig.art=mode;assert.equal(front(item),null);
  assert.equal(pic(item,false),'light');assert.equal(pic(item,true),'dark');
}
S.dig.art='none';
assert.equal(pic(item,true),'');
assert.equal(JSON.stringify(item),snapshot);
// 안 읽은 수는 카드와 별개이고, 열린 목록에서는 탭 표시를 반복하지 않는다.
S.dig.found=[{new:true},{new:true,kept:true},{new:false}];
assert.equal(digTabSignal('found','found'),1);
const urgent={title:'글꼴',ask:'입혀 볼까요?',state:'run',turn:true};
for(const key of ['kept','installed']){
  S.dig[key]=[urgent];
  assert.equal(digTabSignal(key,'found'),'me');
  assert.equal(digTabSignal(key,key),'');
  S.dig[key]=[{state:'run'}];
  assert.equal(digTabSignal(key,'found'),key==='installed'?'run':'');
  assert.equal(digTabSignal(key,key),'');
  S.dig[key]=[];
  assert.equal(digTabSignal(key,'found'),'');
}
assert.equal(digTileLine(urgent),urgent.ask);
assert.equal(digTileLine({...urgent,ask:'글꼴.'}),'');
assert.equal(digTileLine({state:'read'}),'');
// 내가 보낸 말은 표시 전에 위치를 확정하고, 답을 받을 때만 부드럽게 따라간다.
const follow=vm.runInNewContext(src+'\n;digFollow',{S});
const moves=[],me={offsetHeight:100,getBoundingClientRect:()=>({top:710-box.scrollTop})};
const box={scrollTop:0,clientHeight:400,scrollHeight:900,querySelectorAll:()=>[me],
  querySelector:()=>null,getBoundingClientRect:()=>({top:10}),
  scrollTo({top,behavior}){this.scrollTop=top;moves.push([top,behavior])}};
const note={key:'m1',talk:[{me:'위쪽\n아래쪽'}]};
const sent=follow(box,note,'m1,0,0',10,false);
assert.deepEqual(moves,[[500,'instant']]);
note.talk[0].re='답변';
box.scrollHeight+=200;
follow(box,note,sent,10,false);
assert.deepEqual(moves[1],[690,'smooth']);
console.log('dig reading OK');
