// 탭과 서랍에서 같은 도형을 쓴다. 선택한 탭은 모양도 채워 색만으로 구분하지 않는다.
Object.assign(ICON,{
  phoneNote:'M5 3h14q3 0 3 3v12q0 3-3 3H5q-3 0-3-3V6q0-3 3-3Z|=M2 8V6q0-3 3-3h14q3 0 3 3v2Z|M6 12h12M6 16h8',
  phoneNoteOn:'=M5 2h14q4 0 4 4v12q0 4-4 4H5q-4 0-4-4V6q0-4 4-4ZM3 8v10q0 2 2 2h14q2 0 2-2V8Z|M6 12h12M6 16h8',
  phoneWork:'M5 3h14q3 0 3 3v12q0 3-3 3H5q-3 0-3-3V6q0-3 3-3Z|M9 3v18M9 12h13',
  phoneWorkOn:'=M5 2h3v20H5q-4 0-4-4V6q0-4 4-4ZM10 2h9q4 0 4 4v5H10ZM10 13h13v5q0 4-4 4h-9Z',
  phoneFolder:'M3.5 3H9l2.3 2H21q2 0 2 2v12q0 2-2 2H3q-2 0-2-2V5q0-2 2.5-2Z|M1 8h22',
  phoneFolderOn:'=M1 7V5q0-3 3-3h5l2.5 2H21q3 0 3 3ZM0 8.5h24V19q0 3-3 3H3q-3 0-3-3Z',
  phoneMore:'M7 3.5a3.5 3.5 0 1 1-.01 0ZM17 3.5a3.5 3.5 0 1 1-.01 0ZM7 13.5a3.5 3.5 0 1 1-.01 0ZM17 13.5a3.5 3.5 0 1 1-.01 0Z'
});
// PlopKit.KProjectSymbol과 낱말 우선순위, 이름별 기본 기호가 같다.
const phoneProjectMarks=[
  [/플롭|plop|허브|hub/,'M12 2Q4.5 11 4.5 15a7.5 7.5 0 0 0 15 0Q19.5 11 12 2Z'],
  [/세특|생기부|가통|기록/,'M5 14 16 3q1.5-1.5 3 0l1 1q1.5 1.5 0 3L9 18l-6 2ZM14 5l4 4M3 22h18'],
  [/seac|평가|채점|루브릭/,'M6 3a3 3 0 1 1-.01 0ZM4.5 6l1 1L8 4.5M6 14a3 3 0 1 1-.01 0ZM12 6h10M12 17h10'],
  [/에이전트|agent|자동|봇|bot/,'M5 5h14v14H5ZM8 8h8v8H8ZM8 2v3m4-3v3m4-3v3M8 19v3m4-3v3m4-3v3M2 8h3m-3 4h3m-3 4h3M19 8h3m-3 4h3m-3 4h3'],
  [/새싹|식물|텃밭/,'M12 22V12M12 19Q5 19 3 14q6 0 9 5ZM12 21q7 0 9-5-6 0-9 5ZM12 13Q6 11 6 4l4 2 2-4 2 4 4-2q0 7-6 9Z'],
  [/화보|일러스트|그림|디자인|시안/,'M8 12 18 3q3-2 3 1 0 1-9 12ZM10 14Q5 12 4 17l-2 4q9 1 9-6'],
  [/학교|교무|수업|학급|학생|교실/,'M1 8 12 3l11 5-11 5ZM5 10v6q7 5 14 0v-6M4 19v-8l8-3M3 22l1-3 1 3'],
  [/작업실|공방|도구|작업/,'M13 7 2 18l4 4L17 11M6 8q7-9 12-3l4 4-4 4-7-7Z'],
  [/임용|공부|책|독서|시험/,'M19 17H7a2 2 0 0 0 0 4h12M5 19V5q0-3 3-3h11v15M17 17v4M8 5v9'],
  [/글꼴|폰트|글씨|타자/,'M1 19 6 7l5 12M3 15h6M10 19l6-16 6 16M12 14h8'],
  [/사진|카메라|인스타|insta/,'M4 6h4l2-3h4l2 3h4q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V8q0-2 2-2ZM12 8a4.5 4.5 0 1 1-.01 0ZM19 9h.1'],
  [/영상|유튜브|youtube|광고|비디오/,'M4 5h16q3 0 3 3v8q0 3-3 3H4q-3 0-3-3V8q0-3 3-3ZM10 8l6 4-6 4Z'],
  [/서버|server|배포|운영/,'M2 4h20v6H2Zm0 10h20v6H2ZM5 7h.1M5 17h.1M16 7h3M16 17h3'],
  [/앱|app|아이폰|iphone|맥|mac|로컬노트|노트/,'M9 2h6q7 0 7 7v6q0 7-7 7H9q-7 0-7-7V9q0-7 7-7Z'],
  [/돈|가계|예산|세금|통장/,'M2 4 7 20l5-16 5 16 5-16M1 10h22M1 14h22'],
  [/여행|비행|여정/,'M10.5 9Q10 2 12 1q2 1 1.5 8l9 5v2l-9-2 .2 5 3 2v1L12 21l-4.7 1v-1l3-2 .2-5-9 2v-2Z'],
  [/음악|소리|노래|사운드/,'M14 17V4l7-2v4l-7 2M14 17c0 5-9 6-9 2s9-6 9-2Z'],
  [/운동|달리기|헬스|건강/,'M15 1a2 2 0 1 1-.01 0ZM4 10l4-4 6 1 3 5h5M13 7l-3 6 5 3-2 6M10 13l-4 5H1'],
  [/메일|편지|통신문|알림/,'M4 5h16q3 0 3 3v8q0 3-3 3H4q-3 0-3-3V8q0-3 3-3ZM2 6l10 8L22 6M2 18l7-6M22 18l-7-6'],
  [/집|살림|가족|이사/,'M1 11 12 2l11 9M5 8v13h5v-7h4v7h5V8'],
  [/일정|달력|캘린더|시간표/,'M3 5h18v16H3ZM3 10h18M8 3v4M16 3v4M7 14h1m3 0h1m3 0h1M7 17h1m3 0h1'],
  [/연구|조사|분석|리포트|보고/,'M10 2a8 8 0 1 1-.01 0ZM16 16l6 6'],
  [/쇼핑|구매|주문/,'M5 8h14l2 14H3ZM8 10V6a4 4 0 0 1 8 0v4']
];
const phoneProjectSpare=[
  'M1 8 12 2l11 6-11 6ZM1 12l11 6 11-6M1 16l11 6 11-6',
  [ [12,4],[5,8],[19,8],[12,12],[5,16],[19,16],[12,20] ].map(([x,y])=>'M'+x+' '+(y-2.5)+'a2.5 2.5 0 1 1-.01 0Z').join(''),
  'M12 1 3 6v12l9 5 9-5V6ZM3 6l9 5 9-5M12 11v12',
  'M12 1l3 3h4l1 4 3 4-3 4-1 4h-4l-3 3-3-3H5l-1-4-3-4 3-4 1-4h4Z',
  'M12 1 2 6v12l10 5 10-5V6ZM2 6l10 5 10-5M12 11v12M7 3.5 17 8.5v5',
  'M12 1 23 12 12 23 1 12Z','M12 2 23 21H1Z',
  'M8 5h8a7 7 0 0 1 0 14H8A7 7 0 0 1 8 5Z'
];
function phoneProjectIcon(name){
  const key=String(name).toLowerCase();
  let d=phoneProjectMarks.find(([re])=>re.test(key))?.[1];
  if(!d){
    let sum=0;
    for(const c of key)sum=(sum*31+c.codePointAt(0))&65535;
    d=phoneProjectSpare[sum%phoneProjectSpare.length];
  }
  return '<svg class="gi pji" aria-hidden="true" viewBox="0 0 24 24"><path d="'+d+'"/></svg>';
}
// 목록별 찾기. 화면 폭이나 내용이 바뀌어도 검색어가 답장 초안으로 옮겨가지 않는다.
const phoneFind=(()=>{
  const prompts={memo:'메모 찾기',workbench:'스레드 찾기',projects:'프로젝트와 일 찾기'};
  const terms={memo:'',projects:''},folded=new Set();
  const text=key=>narOn()?terms[key].trim():'';
  const lower=s=>String(s||'').normalize('NFC').toLocaleLowerCase();
  const match=(value,q)=>lower(value).includes(lower(q));
  function field(key){
    if(!narOn())return '';
    const work=key==='workbench', name=prompts[key];
    const input=work?'data-in="wbQuery"':'data-find="'+key+'" value="'+esc(terms[key])+'"';
    return `<div class="phone-find${work?' wb-field':''}" role="search"><label>${ic('search')}<input type="search" ${input} placeholder="${name}" aria-label="${name}" autocomplete="off" autocorrect="off" spellcheck="false" enterkeyhint="search"></label>
      <button type="button" class="find-clear${work?' wb-clear':''}" ${work?'data-act="wbClear"':'data-clear-filter="'+key+'"'} aria-label="검색어 지우기">${ic('x')}</button></div>`;
  }
  // 새 소식이 들어오거나 한글을 조합하는 중에는 편집 중인 노드를 떼지 않는다.
  function paint(pane,html){
    const bar=SR.activeElement?.closest('.phone-find'), pg=bar?.parentElement;
    if(bar&&pg.parentElement===pane&&html.includes('class="phone-find')){
      const temp=doc.createElement('template');temp.innerHTML=html;
      const next=temp.content.firstElementChild;
      if(next?.className===pg.className&&next.lastElementChild?.classList.contains('phone-find')){
        next.lastElementChild.remove();
        while(bar.previousSibling)bar.previousSibling.remove();
        bar.before(...next.childNodes);
        return;
      }
    }
    pane.innerHTML=html;
  }
  function listen(root){
    root.addEventListener('input',e=>{
      const f=e.target, key=f.dataset?.find;
      if(!Object.hasOwn(terms,key))return;
      terms[key]=f.value;
      if(key==='projects')folded.clear();
      renderMain();
      const list=f.closest('.pg')?.querySelector('.bd');if(list)list.scrollTop=0;
    });
    root.addEventListener('click',e=>{
      const b=e.target.closest?.('[data-clear-filter]');
      if(b)clearListSearch(b.closest('.phone-find').querySelector('input'));
    });
  }
  function key(e,f){
    if(!f?.dataset?.find||e.isComposing||e.keyCode===229)return false;
    if(e.key!=='Escape'&&e.key!=='Enter')return false;
    if(e.key==='Escape'&&f.value)clearListSearch(f);else f.blur();
    return true;
  }
  const memo=items=>{
    const q=text('memo');
    return q?items.filter(d=>[d.title,d.one,d.sum,d.say,d.src,d.name,d.tool].some(v=>match(v,q))):items;
  };
  const empty=key=>`<div class="find-empty" role="status">“${esc(text(key))}” 검색 결과 없음</div>`;
  return {field,paint,listen,key,memo,empty,text,match,folded};
})();
