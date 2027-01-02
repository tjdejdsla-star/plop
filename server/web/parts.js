/* 서버가 나눠 준 조각을 그린다. 권한 카드(turn/card.rs)와 스레드끼리 맡긴 글(threads/handed.rs)이 같이 쓴다.
   이유는 한 줄, 받는 사람과 곳과 파일은 이름표, 보내는 글은 한 칸이다. 조각이 없는 카드와 글은 부르는 쪽이 line 과 text 를 그대로 보인다. */
const plopParts=(()=>{
  const DOC='M7 3.5h7l4 4V20a.5.5 0 0 1-.5.5h-10A.5.5 0 0 1 7 20zM14 3.5V8h4M9.5 12h5M9.5 15.5h5';
  const MARK={
    who:'M12 11.5a3.75 3.75 0 1 0 0-7.5 3.75 3.75 0 0 0 0 7.5zM4.75 20a7.25 7.25 0 0 1 14.5 0',
    place:'M12 20.5a8.5 8.5 0 1 0 0-17 8.5 8.5 0 0 0 0 17zM3.5 12h17M12 3.5c2.3 2.5 3.4 5.3 3.4 8.5s-1.1 6-3.4 8.5c-2.3-2.5-3.4-5.3-3.4-8.5s1.1-6 3.4-8.5z',
    file:DOC, attach:DOC,
    folder:'M3 6a2 2 0 0 1 2-2h5l2 3h7a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
    from:'M5 18.5V7a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3H8.5z',
  };
  const say=t=>tkEsc(t??'');
  const tag=(as,text)=>`<span class="pt-tag"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="${MARK[as]}"/></svg><span${as==='who'||as==='attach'?' data-i18n-keep':''}>${say(text)}</span></span>`;
  const more=p=>p.more?`<small>${say(p.more)}</small>`:'';
  const tags=p=>(p.tags?.length?p.tags:[p.text]).map(t=>tag(p.as,t)).join('')+more(p);
  const row=p=>`<dt>${say(p.label)}</dt><dd>${MARK[p.as]?tags(p):say(p.text)+more(p)}</dd>`;
  /* 다 싣지 못한 글(whole=false)은 같은 자리에서 펼친다. */
  function writing(p,{detail='',open=false,fold='',verbatim=false}){
    const full=p.whole===true||p.whole===false&&open, body=full&&(p.detail||detail)||p.text;
    return `<div class="pt-text"${verbatim?' data-i18n-keep':''}${full&&String(body).length>400?' tabindex="0"':''}>${say(body)}${more(p)}</div>${p.whole===false?fold:''}`;
  }
  function letter(p,inside,how){
    const of=as=>inside.filter(x=>x.as===as);
    return `<div class="pt-box">${of('head').map(h=>`<b>${say(h.text)}</b>`).join('')||`<small>${say(p.label)}</small>`}${writing(p,how)}${of('attach').map(a=>`<div class="pt-att">${tags(a)}</div>`).join('')}</div>`;
  }
  /* 메일은 본문을 읽어 항목을 추측하지 않는다. 카드가 구분한 제목, 주소, 본문, 첨부만 묶는다. */
  const isMail=ps=>ps.some(p=>p.as==='who')&&ps.some(p=>p.as==='head'&&['제목','Title','Subject'].includes(p.label));
  function mail(fields,box,how){
    const rows=as=>fields.filter(p=>p.as===as).map(row).join('');
    const subject=fields.filter(p=>p.as==='head').map(p=>`<dt>${say(p.label)}</dt><dd class="pt-subject"><b data-i18n-keep>${say(p.text)}</b>${more(p)}</dd>`).join('');
    const body=box?`<dt class="pt-body-label">본문</dt><dd class="pt-box">${writing(box,{...how,verbatim:true})}</dd>`:'';
    return `<dl class="pt-mail">${subject}${rows('who')}${body}${rows('attach')}</dl>`;
  }
  /* 펼치는 단추를 글 칸이 맡는가. 그러면 카드는 같은 글을 아래에 또 펴지 않는다 */
  const folds=ps=>ps.some(p=>p.as==='text'&&p.whole!==undefined);
  function card(ps,{grave=false,...how}={}){
    const end=grave?ps.findLast(p=>p.as==='note'):null, box=ps.find(p=>p.as==='text');
    const fields=isMail(ps)?ps.filter(p=>p===box||['who','head','attach'].includes(p.as)):[];
    const inside=box&&!fields.length?ps.filter(p=>p.as==='head'||p.as==='attach'):[];
    let out='', rows='';
    const flush=()=>{ if(rows)out+=`<dl>${rows}</dl>`;rows='' };
    for(const p of ps){
      if(fields.includes(p)){
        if(p===fields[0]){ flush();out+=mail(fields,box,how) }
        continue;
      }
      if(inside.includes(p))continue;
      if(p!==box&&p.as!=='why'&&p.as!=='note'&&p.as!=='raw'){ rows+=row(p);continue }
      flush();
      out+=p===box?letter(p,inside,how):p.as==='raw'?`<div class="pt-raw"><small>${say(p.label)}</small><code>${say(p.text)}</code></div>`:`<div class="${p.as==='why'?'pt-why':p===end?'pt-note pt-grave':'pt-note'}">${say(p.text)}</div>`;
    }
    flush();
    return `<div class="pt">${out}</div>`;
  }
  /* 스레드가 맡긴 글: 어디서 왔는지(누르면 그 스레드), 왜, 맡긴 글의 차례. 글자 사이의 빈칸이 그대로 보이는 말풍선이라 붙여 쓴다 */
  function handed(ps){
    const from=p=>!p.title?`<span>${say(p.text)}</span>`:(p.thread?`<button type="button" class="rt-th" data-do="thread" data-id="${+p.thread}" aria-label="${say(p.title)} 열기">${tag('from',p.title)}</button>`:tag('from',p.title))+`<span>${say(p.say)}</span>`;
    return `<div class="pt pt-handed">${ps.map(p=>p.as==='from'?`<div class="pt-from">${from(p)}</div>`:`<div class="${p.as==='why'?'pt-why':'pt-text'}">${say(p.text)}</div>`).join('')}</div>`;
  }
  return {card,folds,handed,isMail};
})();
