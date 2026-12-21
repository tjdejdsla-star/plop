// Open from the desktop, the compact composer, or an ambiguous send.
// Resolve on submit or an explicit search. Never post as the user types a message.
const plopFolders=(()=>{
 const wire=row=>({path:row.path,stamp:row.stamp});
 const encode=f=>f?.none?{none:true}:f?.path?{...wire(f),refs:(f.refs||[]).map(wire)}:undefined;
 const short=f=>f?.none?'지정 안 함':f?.path?(f.name||f.path.split('/').pop())+((f.refs||[]).length?' +'+f.refs.length:''):'자동';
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
 function dialog(params,previous,initial,retrying=false,anchor){
  if(active())return Promise.resolve(undefined);
  return new Promise(resolve=>{
   let release,main=previous?.path?previous:null,refs=previous?.refs?.slice()||[],mode='work',serial=0,delay;
   const host=document.createElement('dialog');
   host.className='folder-picker';host.setAttribute('aria-label',retrying?'작업 폴더 선택':'작업 폴더');
   host.innerHTML=`<header>
     <label class="fp-search">${ic('search')}<input type="search" aria-label="Mac 폴더 찾기" placeholder="Mac 폴더 검색" autocomplete="off" spellcheck="false">
      <button type="button" data-act="lookup">찾기</button></label>
     <button data-act="close" aria-label="닫기">${ic('clearMedia')}</button></header>
    <section>
     <div class="fp-mode"><button data-act="work">작업 폴더</button><button data-act="refs">참고</button><button data-act="home" aria-expanded="false">저장 위치</button></div>
     <div class="fp-home" hidden><b>plop</b><span id="fp-root"></span><b>결과물</b><span id="fp-output"></span></div>
     <div id="fp-picked"></div>
     <div id="fp-reason" role="status"></div>
     <div id="fp-list"></div>
     <div id="fp-save"></div>
     <details id="fp-access" hidden><summary>Mac 폴더 접근 권한</summary>
      <p>시스템 설정 → 개인정보 보호 및 보안 → 파일 및 폴더</p>
      <button data-act="lookup">다시 찾기</button>
     </details>
    </section>
    <footer><button data-act="reset"></button><button data-act="ok" class="fp-primary"></button></footer>`;
   const get=s=>host.querySelector(s),query=get('input'),ok=get('[data-act=ok]'),status=get('#fp-reason');
   const selected=path=>refs.some(f=>f.path===path);
   let linked=initial?.alias||params.project||'',alias=linked,saved=initial?.remembered||false,remember=false,items=[],isBusy=false;
   function finish(value){if(!host.isConnected)return;clearTimeout(delay);++serial;release?.();host.close();host.remove();if(retrying)anchor?.classList.remove('tools-open');resolve(value)}
   function draw(){
    get('[data-act=work]').setAttribute('aria-pressed',mode==='work');
    get('[data-act=refs]').setAttribute('aria-pressed',mode==='refs');
    get('[data-act=refs]').textContent='참고'+(refs.length?' '+refs.length+'/4':'');
    const picked=mode==='work'?(main?[main]:[]):refs;
    get('#fp-picked').innerHTML=picked.map((p,i)=>`<div><span>${esc(p.short||p.path)}</span><button data-act="remove" data-i="${i}" aria-label="${esc(p.name||'폴더')} 선택 취소">${ic('clearMedia')}</button></div>`).join('')+
     (mode==='refs'&&!main?'<small>작업 폴더를 먼저 선택하세요.</small>':'');
    const list=get('#fp-list');
    list.innerHTML=items.map((row,i)=>{
     const pressed=mode==='work'?row.path===main?.path:selected(row.path);
     const blocked=mode==='refs'?!main||row.path===main?.path||!pressed&&refs.length>=4:selected(row.path);
     return `<button data-act="pick" data-i="${i}" aria-pressed="${pressed}" ${blocked?'disabled':''}>
      ${ic('deskFolder')}<span><b>${esc(row.name)}</b><small>${esc(row.short||row.path)}</small></span>
      <em>${esc(row.kind||'폴더')}</em>${pressed?ic('check'):'<i></i>'}</button>`
    }).join('');
    const name=alias||main?.name||'';
    get('#fp-save').innerHTML=name&&main?`<label><input type="checkbox" ${remember?'checked':''}>‘${esc(name)}’ 위치 기억</label>`:'';
    if(saved&&alias)get('#fp-save').innerHTML+='<button data-act="forget">‘'+esc(alias)+'’ 연결 해제</button>';
    ok.disabled=!main||isBusy;ok.textContent=retrying?'선택 후 보내기':'선택';
    get('[data-act=reset]').textContent=retrying?'폴더 없이 보내기':'자동 찾기';
   }
   function receive(data){
    if(!host.isConnected)return;
    if(!data?.state||!Array.isArray(data.items)){status.textContent='Mac의 plop 업데이트 필요';return}
    const name=linked||data.alias||'';
    if(name!==alias){alias=name;saved=false;remember=false}
    if(data.remembered&&data.alias===alias)saved=true;
    if(!main&&data.state==='found'&&data.items[0])main=data.items[0];
    get('#fp-root').textContent=data.home?.short||'';
    get('#fp-output').textContent=data.home?.outputs||'';
    items=data.items;
    status.textContent=items.length?(data.more?'일부 결과만 표시':''):(data.denied?'Mac 접근 권한 필요':'폴더 없음');
    get('#fp-access').hidden=!data.denied;get('#fp-access').open=!!data.denied&&!items.length;
    draw()
   }
   async function suggest(){
    // Show the panel before searching. Typing, closing, or a second search invalidates this response.
    if(!(params.text||params.project||params.thread)){find();return}
    const n=++serial;status.textContent='검색 중…';
    let result;
    try{result=await lookup(params)}catch{}
    if(n!==serial||!host.isConnected)return;
    if(!result?.state||result.state==='none'){find();return}
    linked=result.alias||params.project||'';
    receive(result)
   }
   async function find(force=false){
    clearTimeout(delay);
    const n=++serial;status.textContent='검색 중…';items=[];draw();
    get('section').scrollTop=0;
    try{const data=await lookup({...params,browse:true,query:query.value,refresh:force});
      if(serial===n)receive(data)}
    catch(e){if(serial===n)status.textContent=e.plop?e.message:'Mac 연결 실패'}
   }
   async function changeMemory(forget){
    if(isBusy)return;
    isBusy=true;ok.disabled=true;query.readOnly=true;clearTimeout(delay);++serial;
    try{
     const reply=await post('/workfolders/remember',{alias:alias||main?.name,forget,...(forget?{}:{folder:wire(main)})});
     if(!reply?.ok)throw Error();saved=!forget;remember=false;
     if(forget)status.textContent='연결 해제됨';
     return true
    }catch(e){status.textContent=e.plop?e.message:'저장 상태 확인 실패';return false}
    finally{isBusy=false;query.readOnly=false;draw()}
   }
   host.onclick=async e=>{
    const b=e.target.closest('button[data-act]');
    if(!b||b.disabled||isBusy)return;
    const a=b.dataset.act,i=+b.dataset.i;
    if(a==='close'){finish(undefined);return}
    if(a==='home'){const home=get('.fp-home');home.hidden=!home.hidden;b.setAttribute('aria-expanded',String(!home.hidden));return}
    if(a==='lookup'){find(true);return}
    if(a==='reset'){finish(retrying?{none:true}:null);return}
    if(a==='work'||a==='refs'){mode=a;draw();return}
    if(a==='forget'){await changeMemory(true);return}
    if(a==='ok'&&main){
     if(remember&&!await changeMemory(false))return;
     finish({...main,refs});return
    }
    if(a==='remove'){if(mode==='work'){main=null;refs=[];remember=false}else refs.splice(i,1)}
    if(a==='pick'){
     const row=items[i];if(!row)return;
     if(mode==='work'){if(main?.path!==row.path)remember=false;main=row}
     else if(selected(row.path))refs=refs.filter(f=>f.path!==row.path);
     else if(refs.length<4)refs.push(row)
    }
    draw();if(a==='pick')get('[data-act=pick][data-i="'+i+'"]')?.focus({preventScroll:true})
   };
   host.onchange=e=>{if(e.target.type==='checkbox')remember=e.target.checked};
   host.oncancel=e=>{e.preventDefault();if(!isBusy)finish(undefined)};
   query.oninput=e=>{
    ++serial;clearTimeout(delay);items=[];status.textContent='검색 중…';draw();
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
   if(initial)receive(initial);else suggest();
   if(matchMedia('(pointer:fine)').matches)query.focus()
  })
 }
 async function request(params,current,onPrompt,anchor){
  if(current)return current;
  const r=await lookup(params);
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
 return {where,short,encode,request,pick,active,position}
})();
