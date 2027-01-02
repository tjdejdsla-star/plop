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
