// node server/tests/mail_card_test.mjs
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import vm from 'node:vm';

const web=name=>readFileSync(new URL('../web/'+name,import.meta.url),'utf8');
const esc=s=>String(s).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;');
const parts=vm.runInNewContext(web('parts.js')+'\nplopParts',{tkEsc:esc});
const cards=vm.runInNewContext(web('turncard.js')+'\nturnCard',{
  plopParts:parts, D:{}, esc, ic:()=>'', document:{addEventListener(){}}, setInterval(){}
});
const who={as:'who',label:'받는 사람',tags:['a@example.com','이름 <b@example.com>']};
const head={as:'head',label:'제목',text:'<모임> 안내'};
const body={as:'text',label:'내용',text:'첫 줄\n제목: 본문 속 글\n받는 사람: 다른 글',whole:true};
const fields=[{as:'why',text:'모임 시간을 알려요.'},who,{as:'who',label:'숨은 참조',tags:['c@example.com']},
  head,{as:'attach',label:'첨부',tags:['시간표.pdf']},body,{as:'note',text:'보낸 것은 되돌릴 수 없어요.'}];
const ask={kind:'ask',ref:'ask:1',text:'메일을 보낼까요?',parts:fields,line:'반복 금지',detail:'반복 금지'};
const draw=card=>cards.cards([{title:'메일',card}]);
const item={id:'m1',text:'메일 보내기',parts:fields,detail:'반복 금지'};
for(const card of [{...ask,detail:body.text},{...ask,kind:'phone'},{...ask,form:'last',items:[item]},
                   {...ask,form:'last',parts:[],items:[{...item,line:'반복 금지'}]},
                   {...ask,form:'last',parts:null,line:'메일과 파일을 확인해요.',items:[item,{id:'m2',text:'파일 확인',line:'파일 목록'}]}]){
  const html=draw(card);
  assert.match(html,/<dt>제목<\/dt><dd class="pt-subject"><b data-i18n-keep>&lt;모임&gt; 안내<\/b>/);
  assert.match(html,/<dt>받는 사람<\/dt><dd><span class="pt-tag">/);
  assert.match(html,/<dt>숨은 참조<\/dt><dd><span class="pt-tag">/);
  assert.match(html,/<dt class="pt-body-label">본문<\/dt><dd class="pt-box"><div class="pt-text" data-i18n-keep>/);
  assert.equal(html.match(/<span data-i18n-keep>/g)?.length,4);
  assert.match(html,/<\/div><\/dd><dt>첨부<\/dt><dd><span class="pt-tag">/);
  assert.doesNotMatch(html,/반복 금지|<모임>|<b@example/);
  for(const value of ['모임 시간을 알려요.',...who.tags,'c@example.com',head.text,body.text,'시간표.pdf','보낸 것은 되돌릴 수 없어요.']){
    assert.equal(html.split(esc(value)).length,2,value);
  }
}

assert.match(draw({...ask,parts:[],line:'기존 카드의 안내'}),/기존 카드의 안내/);
assert.match(draw({...ask,form:'last',parts:[],items:[item],release_review:true,line:'올릴 내용'}),/올릴 내용/);
assert.match(parts.card([{...who,tags:[],text:'guest@example.com'},head,body]),/data-i18n-keep>guest@example.com</);
assert.match(draw({...ask,form:'last',parts:null,items:[item,{id:'f',parts:[],line:'파일 목록'}]}),/파일 목록/);
const sender={as:'who',label:'보내는 계정',tags:['from@example.com']};
const short=draw({...ask,parts:[who,head,sender,{...body,text:'네.',detail:'네.'}],detail:'보내는 계정  from@example.com'});
assert.equal(short.split('from@example.com').length,2);
assert.match(short,/pt-text" data-i18n-keep>네\.<\/div>/);

// 원문에 보내는 계정도 있으면 본문 부분만 펼친다. 제목과 받는 사람은 그대로 남는다.
const large='모임 안내\n'.repeat(90);
const folded=[who,head,{...body,whole:false,text:'모임 안내…',detail:large}];
const options={detail:'보내는 계정  from@example.com\n\n'+large,fold:'<button>모두 보기</button>'};
assert.match(parts.card(folded,options),/모임 안내…<\/div><button>모두 보기/);
const open=parts.card(folded,{...options,open:true});
assert.ok(open.includes('tabindex="0">'+large));
assert.doesNotMatch(open,/from@example|모임 안내…/);
assert.doesNotMatch(parts.card([who,{...head,label:'일정'},body]),/pt-mail|pt-body-label/);
assert.doesNotMatch(parts.card([{as:'note',text:'제목: 글\n받는 사람: 글'}]),/pt-mail|pt-tag/);
assert.equal(web('page.html').match(/data-s3="trres"[^>]*>되돌리기<\/button>/g)?.length,2);
console.log('메일 카드의 각 항목, 펼치기, 다른 카드와 되돌리기 표시 확인');
