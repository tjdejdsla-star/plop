// Open from the desktop, the compact composer, or an ambiguous send.
// Resolve on submit or an explicit search. Never post as the user types a message.
const plopFolders=(()=>{
 const wire=row=>({path:row.path,stamp:row.stamp});
 const encode=f=>f?.none?{none:true}:f?.path?{...wire(f),refs:(f.refs||[]).map(wire)}:undefined;
 const short=f=>f?.none?'지정 안 함':f?.path?(f.name||f.path.split('/').pop())+((f.refs||[]).length?' +'+f.refs.length:''):'자동 찾기';
 const where=(project,thread,text='')=>({project:project||'',...(thread?{thread:+thread}:{}),text:text.slice(0,2400)});
 const lookup=params=>post('/workfolders',params,12000);
 const active=()=>document.querySelector('dialog.folder-picker[open]');
 // Keep the panel against the input across zoom, virtual keyboard and split changes.
 function position(box,anchor,trigger,layer=null){
  if(!anchor)return ()=>{};
  let raf=0;
  const viewport=window.visualViewport;
  function layout(){
   raf=0;
   if(!box.isConnected||!anchor.isConnected)return;
   const limit=anchor.getBoundingClientRect(),button=trigger?.getBoundingClientRect();
   const origin=layer?.getBoundingClientRect()||{left:0,top:0};
   const left=(viewport?.offsetLeft||0)+8,top=(viewport?.offsetTop||0)+8;
   const right=left+(viewport?.width||innerWidth)-16,end=top+(viewport?.height||innerHeight)-16;
   // Keep the first folder path in view, even over a multiline draft and a phone keyboard.
   const minimum=box.classList.contains('folder-picker')?244:170;
   const bottom=Math.min(end,Math.max(top+minimum,limit.top-7));
   const x=button?button.right-box.offsetWidth:limit.left;
   box.style.left=(Math.max(left,Math.min(right-box.offsetWidth,x))-origin.left)+'px';
   box.style.maxHeight=Math.max(60,Math.min(440,bottom-top))+'px';
   box.style.top=(bottom-origin.top-box.offsetHeight)+'px';
   box.style.margin='0';
   box.style.bottom='auto'
  }
  const schedule=()=>{if(!raf)raf=requestAnimationFrame(layout)};
  const resize=new ResizeObserver(schedule);
  resize.observe(box);resize.observe(anchor);if(trigger)resize.observe(trigger);
  viewport?.addEventListener('resize',schedule);viewport?.addEventListener('scroll',schedule);
  window.addEventListener('resize',schedule);window.addEventListener('scroll',schedule,true);
  layout();
  return ()=>{resize.disconnect();cancelAnimationFrame(raf);
   viewport?.removeEventListener('resize',schedule);viewport?.removeEventListener('scroll',schedule);
   window.removeEventListener('resize',schedule);window.removeEventListener('scroll',schedule,true)}
 }
 // One tap picks the folder. A reference folder is added at the right of its row,
 // and only then does the panel wait for "완료".
 function dialog(params,previous,initial,retrying=false,anchor){
  if(active())return Promise.resolve(undefined);
  return new Promise(resolve=>{
   let release,main=previous?.path?previous:null,refs=previous?.refs?.slice()||[],edited=false,serial=0,delay;
   const host=document.createElement('dialog');
   host.className='folder-picker';host.setAttribute('aria-label','폴더 찾기');
   host.innerHTML=`<header>
     <label class="fp-search">${ic('search')}<input type="search" aria-label="Mac 폴더 검색" placeholder="Mac 폴더 검색" autocomplete="off" spellcheck="false"></label>
     <button data-act="more" aria-label="더 보기" aria-expanded="false"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5.5 12h.01M12 12h.01M18.5 12h.01"/></svg></button>
     <button data-act="close" aria-label="닫기">${ic('clearMedia')}</button><button data-act="ok" class="fp-done" hidden>완료</button></header>
    <div class="fp-more" hidden><button data-act="lookup">다시 찾기</button><button data-act="memory"></button>
     <p><b>plop 저장 위치</b><span></span></p></div>
    <section><div id="fp-list"></div><div id="fp-reason" role="status"></div></section>`;
   const get=s=>host.querySelector(s),query=get('input'),status=get('#fp-reason'),more=get('.fp-more');
   let linked=initial?.alias||params.project||'',alias=linked,saved=initial?.remembered||false,items=[],isBusy=false;
   function finish(value){if(!host.isConnected)return;clearTimeout(delay);++serial;release?.();host.close();host.remove();if(retrying)anchor?.classList.remove('tools-open');resolve(value)}
   function openMore(on){more.hidden=!on;get('[data-act=more]').setAttribute('aria-expanded',String(on))}
   function rows(){
    // What was chosen stays in sight even when the search does not return it.
    const kept=query.value?[]:[main,...refs].filter(f=>f&&!items.some(r=>r.path===f.path));
    return [...kept,...items]
   }
   function draw(){
    const list=rows();
    get('#fp-list').innerHTML=(query.value?'':`<div><button data-act="reset" aria-pressed="${!main}"><span><b>${retrying?'폴더 없이':'자동 찾기'}</b></span>${!main&&!retrying?ic('check'):''}</button></div>`)+
     list.map((row,i)=>{
      const mine=row.path===main?.path,also=refs.some(f=>f.path===row.path);
      return `<div><button data-act="pick" data-i="${i}" aria-pressed="${mine}"><span><b>${esc(row.name||row.path.split('/').pop())}</b><small>${esc(row.short||row.path)}</small></span>${mine?ic('check'):''}</button>`+
       (main&&!mine?`<button data-act="ref" data-i="${i}" aria-pressed="${also}" ${!also&&refs.length>=4?'disabled':''}>참고</button>`:'')+'</div>'
     }).join('');
    get('[data-act=close]').hidden=edited;get('[data-act=ok]').hidden=!edited;
    const memory=get('[data-act=memory]');
    memory.textContent=saved?'기억한 폴더 지우기':'선택한 폴더 기억';memory.disabled=isBusy||!saved&&!main
   }
   function receive(data){
    if(!host.isConnected)return;
    if(!data?.state||!Array.isArray(data.items)){status.textContent='Mac의 plop 업데이트 필요';return}
    alias=linked||data.alias||'';saved=!!data.remembered&&!!alias;
    get('.fp-more span').textContent=data.home?.short||'';
    items=data.items;
    status.textContent=items.length?'':data.denied?'Mac 폴더 접근 권한 필요':!query.value&&data.reason||'폴더 없음';   // 찾아보기도 전에 없다고 하지 않는다
    draw()
   }
   async function find(force=false){
    clearTimeout(delay);
    const n=++serial;status.textContent='찾는 중';items=[];draw();
    get('section').scrollTop=0;
    try{const data=await lookup({...params,browse:true,query:query.value,refresh:force});
      if(serial===n)receive(data)}
    catch(e){if(serial===n)status.textContent=e.plop?e.message:'Mac 연결 실패'}
   }
   async function changeMemory(){
    if(isBusy)return;
    const forget=saved;isBusy=true;query.readOnly=true;clearTimeout(delay);++serial;draw();
    try{
     const reply=await post('/workfolders/remember',{alias:alias||main?.name,forget,...(forget?{}:{folder:wire(main)})});
     if(!reply?.ok)throw Error();
     alias=alias||main?.name||'';saved=!forget;status.textContent=forget?'지웠어요':'기억했어요'
    }catch(e){status.textContent=e.plop?e.message:'저장 상태 확인 실패'}
    finally{isBusy=false;query.readOnly=false;draw()}
   }
   host.onclick=async e=>{
    const b=e.target.closest('button[data-act]');
    if(!b){if(!e.target.closest('.fp-more'))openMore(false);return}
    if(b.disabled||isBusy)return;
    const a=b.dataset.act,i=+b.dataset.i;
    if(a==='more'){openMore(more.hidden);return}
    openMore(false);
    if(a==='close'){finish(undefined);return}
    if(a==='lookup'){find(true);return}
    if(a==='memory'){changeMemory();return}
    if(a==='reset'){finish(retrying?{none:true}:null);return}
    if(a==='ok'){finish({...main,refs});return}
    const row=rows()[i];if(!row)return;
    if(a==='pick'){finish({...row,refs:refs.filter(f=>f.path!==row.path)});return}
    if(a==='ref'){
     refs=refs.some(f=>f.path===row.path)?refs.filter(f=>f.path!==row.path):[...refs,row].slice(0,4);
     // Keep the row in place while its folder is added or removed.
     if(!items.includes(row))items=[row,...items];
     edited=true;draw();
     [...host.querySelectorAll('[data-act=ref]')].find(x=>rows()[+x.dataset.i]?.path===row.path)?.focus({preventScroll:true})
    }
   };
   host.oncancel=e=>{e.preventDefault();if(isBusy)return;if(!more.hidden)openMore(false);else finish(undefined)};
   query.oninput=e=>{
    ++serial;clearTimeout(delay);items=[];status.textContent='찾는 중';draw();
    if(!e.isComposing)delay=setTimeout(()=>find(),230)
   };
   query.oncompositionend=()=>{clearTimeout(delay);delay=setTimeout(()=>find(),260)};
   query.onkeydown=e=>{if(e.key==='Enter'&&!e.isComposing&&e.keyCode!==229){e.preventDefault();find(true)}};
   host.addEventListener('pointerdown',e=>{
    if(e.target!==host||isBusy)return;
    const r=host.getBoundingClientRect();
    if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)finish(undefined)
   });
   if(retrying)anchor?.classList.add('tools-open');
   document.body.appendChild(host);draw();host.showModal();
   if(anchor)release=position(host,anchor);
   if(initial)receive(initial);else find();
   if(matchMedia('(pointer:fine)').matches)query.focus()
  })
 }
 async function request(params,current,onPrompt,anchor){
  if(current)return current;
  // 보내기 단추가 잠겨도 폴더를 찾는 동안에는 여러 줄 초안을 펼쳐 둔다.
  const hold=anchor?.matches?.('.comp.ln1:not(.tools-open)');
  if(hold)anchor.classList.add('tools-open');
  let r;
  try{r=await lookup(params)}
  finally{if(hold)anchor.classList.remove('tools-open')}
  if(r?.state==='found'&&r.items?.length===1)return r.items[0];
  if(r?.state==='pick'){
   if(onPrompt&&!onPrompt())return undefined;
   return dialog(params,current,r,true,anchor)
  }
  return null
 }
 function pick(params,current,anchor){
  return dialog(params,current,null,false,anchor)
 }
 // The few folders this conversation is likely to need, for a menu beside the button.
 async function near(params){const r=await lookup({...params,browse:true,query:''});return Array.isArray(r?.items)?r.items:[]}
 return {where,short,encode,request,pick,near,active}
})();
