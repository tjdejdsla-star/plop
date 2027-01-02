// 좁은 대화의 오른쪽 한 칸. 입력·첨부·추천이 있으면 기존 보내기 단추가 그대로 맡는다.
// 듣기는 사람이 누를 때만 시작한다. 인식한 글은 켜 둔 입력칸에만 적고 자동으로 보내지 않는다.
const phoneGo=(()=>{
  const Speech=window.isSecureContext&&!window.chrome?.webview&&(window.SpeechRecognition||window.webkitSpeechRecognition);
  const mic='<rect x="8.5" y="2.5" width="7" height="12" rx="3.5"/><path d="M5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3.5M9 21.5h6"/>';
  const stop='<rect x="5.5" y="5.5" width="13" height="13" rx="2" fill="currentColor" stroke="none"/>';
  const icons={mic,finish:stop,pause:stop,resume:'<path d="M7 4.5 19 12 7 19.5Z" fill="currentColor"/>',list:'<path d="M4 6h1m4 0h11M4 12h1m4 0h11M4 18h1m4 0h11"/>'};
  const labels={mic:'말로 쓰기',finish:'받아쓰기 멈추기',pause:'멈추기',resume:'이어 하기',list:'일 고르기'};
  let listening=null;
  const current=el=>narOn()&&S.on&&!S.settingsOpen&&el.isConnected&&!doc.hidden&&
    (el===ta?S.page==='plop'&&!S.stack.length:!el.closest('[data-gone]'));
  function alternate(el,sendButton){
    if(!current(el)||el.disabled||el.readOnly||composerOffline())return '';
    const home=el===ta,box=home?null:mediaDrafts.get(el.dataset.in);
    if(home?attBusy||AT.length:box?.atBusy||box?.sending||box?.at.length||sendButton.disabled)return '';
    if(listening?.field===el)return 'finish';
    if(el.value||sendButton.classList.contains('follow-up'))return '';
    const thread=el.closest('.th-pg');
    if(thread&&jcOn()){
      const action=thLine.control(thread);
      if(action)return action;
    }
    return Speech?'mic':'';
  }
  function update(el){
    const sendButton=el===ta?send:el.closest('.comp')?.querySelector('.snd');
    if(!sendButton)return;
    const code=alternate(el,sendButton);
    let b=sendButton.parentNode.querySelector(':scope > .phone-go');
    if(!code){b?.remove();return}
    if(!b){
      b=doc.createElement('button');b.className='phone-go';b.type='button';
      b.addEventListener('click',e=>{
        e.stopPropagation();
        const a=b.dataset.control;
        if(!e.isTrusted||!b.isConnected||alternate(el,sendButton)!==a){update(el);return}
        if(a==='finish')end();
        else if(a==='mic')begin(el);
        else thLine.control(el.closest('.th-pg'),a);
      });
      sendButton.after(b);
    }
    if(b.dataset.control===code)return;
    const mode=code.split(':')[0];
    b.dataset.control=code;
    b.title=window.plopT?window.plopT(labels[mode]):labels[mode];
    b.setAttribute('aria-label',b.title);
    b.innerHTML='<svg aria-hidden="true" viewBox="0 0 24 24">'+icons[mode]+'</svg>';
  }
  function end(){
    const session=listening;if(!session)return;
    listening=null;clearTimeout(session.timer);
    const r=session.reader;
    r.onresult=r.onerror=r.onend=null;
    try{r.abort()}catch{}
    if(session.field.isConnected)update(session.field);
  }
  function begin(field){
    end();
    const fail=()=>wToast('지금은 받아쓰기를 할 수 없어요');
    let reader;
    try{reader=new Speech()}catch{fail();return}
    const job=listening={reader,field,last:field.value};
    const reset=()=>{clearTimeout(job.timer);job.timer=setTimeout(end,6000)};
    reader.lang=doc.documentElement.lang.startsWith('en')?'en-US':'ko-KR';
    reader.interimResults=true;
    reader.onresult=e=>{
      if(job!==listening)return;
      if(!current(field)||field.value!==job.last||!field.getClientRects().length){end();return}
      job.last=Array.from(e.results,v=>v[0].transcript).join('').trim();
      field.value=job.last;field.setSelectionRange(job.last.length,job.last.length);
      field.dispatchEvent(new Event('input',{bubbles:true}));
      if(job===listening)reset();
    };
    reader.onerror=e=>{
      if(job!==listening)return;
      end();
      if(e.error==='not-allowed')wToast('마이크를 쓸 수 없어요. 브라우저에서 마이크를 허용해 주세요');
      else if(!['no-speech','aborted'].includes(e.error))fail();
    };
    reader.onend=()=>{if(job===listening)end()};
    try{reader.start();reset();update(field)}catch{end();fail()}
  }
  function sync(){
    if(listening&&!current(listening.field))end();
    if(!SR)return;
    if(!S.on||!narOn()){
      send.parentNode?.querySelector(':scope > .phone-go')?.remove();
      for(const b of $$('.comp .phone-go'))b.remove();
      return;
    }
    update(ta);
    for(const field of $$('#mn .pane:not([data-gone]) :is(.th-pg,.rm-pg) .ft .comp textarea[data-in]'))update(field);
  }
  function connect(){
    const stop=e=>{if(listening&&!e.composedPath().some(n=>n.matches?.('.phone-go')))end()};
    doc.addEventListener('pointerdown',stop,true);
    doc.addEventListener('keydown',e=>{if(listening&&e.key==='Enter'){end();e.preventDefault();e.stopImmediatePropagation()}else stop(e)},true);
    doc.addEventListener('visibilitychange',end);
    window.addEventListener('pagehide',end);
    window.addEventListener('blur',end);
    for(const n of [SR,ta])n.addEventListener('input',e=>{
      if(e.target!==ta&&!e.target.matches?.('.ft .comp textarea'))return;
      if(listening&&e.target.value!==listening.last)end();
      update(e.target);
    });
    new MutationObserver(()=>update(ta)).observe(send,{attributes:true,attributeFilter:['disabled','class']});
  }
  return {sync,connect};
})();
