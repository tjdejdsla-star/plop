// The drawer stays in the same tree during a swipe. A project disclosure never dismisses it.
function drawerState(open, restoreFocus=false){
  const a=$('.app'), dr=$('.dr'), opener=$('.drshow');
  if(!a || !dr) return;
  const narrow=narOn() && S.on;
  const was=a.classList.contains('drov');
  open=narrow && open;
  a.classList.toggle('drov',open);
  dr.inert=narrow && !open;
  $('#mn').inert=open||!!S.settingsOpen;
  root.classList.toggle('wd-drawer-open',open);
  const stage=doc.querySelector('.stage .phone');
  if(stage) stage.inert=open;
  opener.inert=open||!!S.settingsOpen;
  opener.setAttribute('aria-expanded',String(narrow ? open : !S.drHide));
  const close=$('.drx');
  if(close && narrow){
    close.setAttribute('aria-label','사이드바 닫기'); close.title='사이드바 닫기';
    close.innerHTML=ic('clearMedia');
  }
  if(open===was) return;
  if(open){
    const active=SR.activeElement||doc.activeElement;
    if(active?.matches('input,textarea')) active.blur();
    if(narKb) dr.querySelector('.home-b,button')?.focus({preventScroll:true});
  } else if(restoreFocus && narrow) opener.focus({preventScroll:true});
}
function drawerKeys(e) {
  if(!$('.app')?.classList.contains('drov')) return false;
  if(e.key==='Escape'){e.preventDefault();drawerState(false,true);}
  if(e.key==='Tab'){
    const row=$$('.dr button:not(:disabled),.dr a[href],.dr input').filter(x=>x.offsetWidth && !x.closest('.sub:not(.open),.use-rows:not(.open)'));
    const cur=row.indexOf(SR.activeElement);
    if(row.length && (cur<0 || (e.shiftKey ? cur===0 : cur===row.length-1))){
      e.preventDefault();row[e.shiftKey ? row.length-1 : 0].focus({preventScroll:true});
    }
  }
  return true;
}
function drawerGestures(a){
  let drag=null;
  // Past the open end the panel stretches like an iOS scroll edge: 0.55 of the finger at first, settling near 80px.
  // 12-17 사용자 "고무줄 같아지지 않았는데": the open drawer refused rightward drags, and 1/5 of --travel .24 was ~1px on phones.
  // Same curve and 0.3s no-bounce return as the app drawer (RDrawer.swift), so web, iPhone and Mac feel alike.
  const rubber=o=>(1-1/(o*0.55/160+1))*160;
  // WebKit can turn a tap on empty padding into a click on a nearby menu row.
  // Use the unadjusted endpoint. Leave buttons and keyboard clicks alone.
  $('.dr').addEventListener('touchend',e=>{
    if(e.cancelable && !e.target.closest('button,a,input,[role=button],[data-act]')) e.preventDefault();
  },{passive:false});
  const reduced=matchMedia('(prefers-reduced-motion:reduce)');
  doc.addEventListener('touchstart',e=>{
    if(e.touches.length!==1) return finish(true);
    if(!S.on || S.settingsOpen || !narOn() || $('dialog[open]') || shOpen || vwOn) return;
    const target=e.composedPath()[0], t=e.touches[0], open=a.classList.contains('drov');
    if(!open && (t.clientX>30 || !a.classList.contains('ntop') || target.closest?.('input,textarea,canvas,[contenteditable]'))) return;
    if(open && !target.closest?.('.dr,.drscrim')) return;
    // 왼쪽 가장자리와 빈 곳에서는 서랍을 닫고, 고정할 수 있는 제목에서는 아이콘을 연다.
    const row=open&&t.clientX>30&&target.closest?.(wbSwipeRows);
    if(row&&wbPinTarget(row)) return;
    const panel=$('.dr'), bounds=panel.getBoundingClientRect(), w=Math.max(1,bounds.width);
    const travel=Number(getComputedStyle(panel).getPropertyValue('--travel'))||1;
    // Reversing a sliding drawer starts where the panel is now.
    const from=clamp(0,1+bounds.left/(w*travel),1);
    doc.addEventListener('touchmove',move,{passive:false});
    drag={x:t.clientX,y:t.clientY,open,w,from,sample:t.clientX,time:e.timeStamp,v:0};
  },{passive:true});
  function finish(cancel){
    if(!drag) return;
    const d=drag; drag=null;
    root.classList.remove('wd-drawer-drag');
    doc.removeEventListener('touchmove',move);
    a.classList.remove('drag-nav'); a.style.removeProperty('--reveal'); a.style.removeProperty('--over');
    if(d.over>0){ a.classList.add('dr-back'); setTimeout(()=>a.classList.remove('dr-back'),320); }
    if(d.active && !cancel) drawerState(d.p+clamp(-0.35,d.v*160/d.w,0.35)>0.5);
  }
  function move(e){
    if(!drag) return;
    if(e.touches.length!==1 || !narOn()) return finish(true);
    const t=e.touches[0], dx=t.clientX-drag.x, dy=t.clientY-drag.y;
    if(!drag.active){
      if(Math.max(Math.abs(dx),Math.abs(dy))<8) return;
      if(Math.abs(dx)<Math.abs(dy)*1.25 || (!drag.open && dx<=0)) return finish(true);
      drag.active=true;
      if(!reduced.matches) root.classList.add('wd-drawer-drag');
    }
    if(e.cancelable) e.preventDefault();
    if(e.timeStamp-drag.time>=8){
      drag.v=(t.clientX-drag.sample)/(e.timeStamp-drag.time);
      drag.sample=t.clientX; drag.time=e.timeStamp;
    }
    const raw=drag.from+dx/drag.w;
    drag.p=clamp(0,raw,1);
    if(!reduced.matches){
      a.style.setProperty('--reveal',drag.p);
      drag.over=raw>1 ? rubber((raw-1)*drag.w) : 0;
      a.style.setProperty('--over',drag.over.toFixed(1)+'px');
      a.classList.add('drag-nav');
    }
  }
  doc.addEventListener('touchend',e=>{ if(drag && e.timeStamp-drag.time>100) drag.v=0; finish(false); },{passive:true});
  doc.addEventListener('touchcancel',()=>finish(true),{passive:true});
}

Object.assign(ICON,{
  media:'M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2Z|M3 16l6-6 6 6 3-3 3 3|M16 8h.1',
  clip:'M20 11 11 20a6 6 0 0 1-8-8l9-9a4 4 0 0 1 6 6l-9 9a2 2 0 0 1-3-3l9-9',
  camera:'M3 8h4l2-3h6l2 3h4v12H3Z|M16 13.5a4 4 0 1 1-8 0 4 4 0 1 1 8 0',
  compose:'M12 4H5a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h13a2 2 0 0 0 2-2v-7|M17 4l3 3|M9 12 19 2l3 3-10 10-4 1Z',
  clearMedia:'M6 6l12 12M18 6 6 18'
});

// Keep file bytes in memory only. A draft is scoped to its actual destination.
const mediaDrafts=new Map();
// Compact composers keep the same input while the controls move to a second row.
function compactFolderButton(key,folder){
 if(!FEAT?.workfolders||!/^(home$|th:|pj:|room:)/.test(key))return '';
 return `<button type="button" class="quick-folder" aria-haspopup="dialog" data-v="${esc(key)}">${ic('deskFolder')}<span>${esc(folder?plopFolders.short(folder):'폴더')}</span></button>`
}
function updateCompactFolder(button,folder){
 if(!button)return;
 const text=folder?plopFolders.short(folder):'폴더';
 const label=button.querySelector('span');
 if(label&&label.textContent!==text)label.textContent=text;
 button.title=folder?.path||'작업 폴더 · 자동 찾기';
 button.setAttribute('aria-label',folder?'작업 폴더, '+text:'작업 폴더, 자동 찾기');
 button.classList.toggle('on',!!folder);
}
async function pickCompactFolder(trigger,key){
 const composer=trigger.closest('.composer,.comp');
 if(!composer||plopFolders.active())return;
 const home=key==='home',slot=home?homeSubmission:mediaDrafts.get(key)||{at:[],atBusy:0};
 if(slot.sending||slot.resolving)return;
 const project=key.startsWith('room:')?key.slice(5):key.startsWith('pj:')?key.slice(3):'';
 const field=composer.querySelector('textarea,input[data-in]');
 const context=plopFolders.where(project,key.startsWith('th:')?key.slice(3):0,field?.value||'');
 composer.classList.add('tools-open');
 try{
  const folder=await plopFolders.pick(context,slot.folder,composer);
  if(folder===undefined||slot.sending||slot.resolving)return;   // 고르는 사이 화면이 다시 그려졌어도 고른 것은 남긴다
  if(!home&&mediaDrafts.has(key)&&mediaDrafts.get(key)!==slot)return;
  slot.folder=folder;
  if(!home){
   if(folder||slot.at.length||slot.atBusy)mediaDrafts.set(key,slot);
   else mediaDrafts.delete(key);
  }
  const add=composer.querySelector('.add-media,#attBtn');
  if(add){
   add.classList.toggle('with-folder',!!folder);
   add.title=folder?'작업 폴더 · '+plopFolders.short(folder):'첨부하기'
  }
  updateCompactFolder(composer.querySelector('.quick-folder'),folder);
  drawMedia();
 }finally{
  // 고르는 사이 다시 그려졌으면 새로 그린 칸에 돌려준다. 초점이 없으면 폴더와 권한 단추가 접힌다
  const now=composer.isConnected?composer:$$('.comp .add-media').find(b=>b.dataset.v===key)?.closest('.comp');
  if(S.on)now?.querySelector('textarea,input[data-in]')?.focus({preventScroll:true});
  composer.classList.remove('tools-open')
 }
}
function wireFolderButton(b){
 b.onclick=e=>{e.preventDefault();e.stopPropagation();pickCompactFolder(b,b.dataset.v)}
}
function mediaControl(inp){
  if(!/^(?:th:|pj:|room:|note:|memo$)/.test(inp)) return '';
  return '<div class="draft-media" aria-live="polite"></div><button type="button" class="add-media" data-act="attachment" data-v="'+esc(inp)+'" aria-label="사진 또는 파일 첨부" aria-haspopup="dialog">'+ic('plus')+'</button>';
}
function showMedia(trigger,key) {
  if($('.media-menu')) return;
  const dlg=doc.createElement('dialog');
  dlg.className='media-menu';
  dlg.classList.toggle('pointer-open',!narKb);
  dlg.setAttribute('aria-label','첨부하기');
  const oldFocus=SR.activeElement || doc.activeElement;
  const close=()=>{ if(dlg.open) dlg.close(); dlg.remove(); trigger.setAttribute('aria-expanded','false'); };
  const choices=[['media','사진 및 동영상','image/*,video/*'],['clip','파일 선택','']];
  if(matchMedia('(pointer:coarse)').matches && 'capture' in doc.createElement('input')) choices.unshift(['camera','카메라','image/*']);
  const slot=key==='home'?homeSubmission:mediaDrafts.get(key)||{at:[],atBusy:0};
  if(FEAT?.workfolders&&/^(home$|th:|pj:|room:)/.test(key)){
    choices.push(['deskFolder',slot.folder?'작업 폴더 · '+plopFolders.short(slot.folder):'Mac 폴더 찾기','']);
  }
  for(const [kind,label,accept] of choices){
    const b=doc.createElement('button'); b.type='button'; b.dataset.media=kind;
    b.innerHTML=ic(kind)+esc(label);
    b.onclick=()=>{
      if(dismissing)return;
      close();
      if(kind==='deskFolder'){
        pickCompactFolder(trigger,key);
        return;
      }
      const input=doc.createElement('input');
      input.type='file';input.multiple=kind!=='camera';input.accept=accept;
      if(kind==='camera') input.setAttribute('capture','environment');
      input.onchange=()=>{
        if(!input.files?.length) return;
        if(key==='home'){attAdd(input.files);return;}
        addToDraft(key,input.files);
      };
      input.click();
    };
    dlg.appendChild(b);
  }
  // A file chooser must open synchronously on the original click. Only animate cancellation.
  let dismissing=false, entrance;
  function dismiss(){
    if(dismissing)return;
    dismissing=true;
    const end=()=>{close();(narKb?trigger:oldFocus)?.focus?.({preventScroll:true});};
    if(!dlg.animate || matchMedia('(prefers-reduced-motion:reduce)').matches) return end();
    // Start from the current frame even if the opening animation is still running.
    const style=getComputedStyle(dlg);
    const from={opacity:style.opacity,transform:style.transform};
    entrance?.cancel();
    const out=dlg.animate([from,{opacity:0,transform:'scale(.89) translateY(8px)'}],
      {duration:125,easing:'ease-out',fill:'forwards'});
    out.onfinish=end;
    out.oncancel=end;
  }
  dlg.oncancel=e=>{e.preventDefault();dismiss();};
  dlg.addEventListener('keydown',e=>{
    dlg.classList.remove('pointer-open');
    if(e.isComposing || e.altKey || e.shiftKey)return;
    if(e.metaKey || e.ctrlKey){
      if(e.key==='['){e.preventDefault();e.stopPropagation();dismiss();}
      return;
    }
    if(!['ArrowDown','ArrowUp','Home','End'].includes(e.key))return;
    e.preventDefault();e.stopPropagation();
    if(dismissing)return;
    const rows=dlg.querySelectorAll('button:not(:disabled)'),n=rows.length;
    if(!n)return;
    const i=Array.prototype.indexOf.call(rows,SR.activeElement);
    const next=e.key==='Home'?0:e.key==='End'?n-1:e.key==='ArrowDown'?(i+1)%n:(i<1?n:i)-1;
    rows[next].focus();
  });
  dlg.onclick=e=>{
    if(e.target===dlg){const r=dlg.getBoundingClientRect();if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)dismiss();}
  };
  function position(){
    if(!trigger.isConnected){   // The pane was drawn again. Stay open beside the button that replaced this one.
      const next=$('#mn .pane:not([data-gone]) .add-media[data-v="'+CSS.escape(key)+'"]');
      if(!next) return close();
      trigger=next; trigger.setAttribute('aria-expanded','true');
      observer?.disconnect(); observer?.observe(trigger.closest('.comp'));
    }
    const r=trigger.getBoundingClientRect(),v=window.visualViewport;
    const x=v?.offsetLeft||0,y=v?.offsetTop||0,w=v?.width||innerWidth,h=v?.height||innerHeight;
    dlg.style.maxWidth=Math.max(1,w-24)+'px';
    dlg.style.maxHeight=Math.max(1,h-24)+'px';
    const left=clamp(x+12,r.left-5,x+w-dlg.offsetWidth-12);
    // Leave the same space above a single line, a multiline draft or its photo tray.
    const composer=trigger.closest('.comp,#composer')?.getBoundingClientRect()||r;
    const above=composer.top-dlg.offsetHeight-10;
    const down=above<y+12 && composer.bottom+dlg.offsetHeight+22<=y+h;
    const top=clamp(y+12,down?composer.bottom+10:above,y+h-dlg.offsetHeight-12);
    dlg.style.left=left+'px';dlg.style.top=top+'px';
    dlg.style.transformOrigin=clamp(0,r.left+r.width/2-left,dlg.offsetWidth)+'px '+(down?'top':'bottom');
  }
  $('.app').appendChild(dlg);trigger.setAttribute('aria-expanded','true');
  dlg.showModal();position();
  const vp=window.visualViewport||window;
  const observer=window.ResizeObserver && new ResizeObserver(position);
  observer?.observe(trigger.closest('.comp,#composer')||trigger);
  vp.addEventListener('resize',position);
  vp.addEventListener('scroll',position);
  dlg.addEventListener('close',()=>{
    observer?.disconnect();
    vp.removeEventListener('resize',position);
    vp.removeEventListener('scroll',position);
  },{once:true});
  if(dlg.animate && !matchMedia('(prefers-reduced-motion:reduce)').matches) entrance=dlg.animate([{opacity:0,transform:'scale(.89) translateY(8px)'},{opacity:1,transform:'none'}],{duration:200,easing:'cubic-bezier(.2,.85,.2,1)'});
}
function addToDraft(key,files){
  const box=mediaDrafts.get(key)||{at:[],atBusy:0};
  if(box.sending) return;
  // A receipt belongs to the previous selection. Leave unrelated alerts alone.
  const receipt=$('#toast');
  if(receipt?.dataset.receipt===key) receipt.classList.remove('on');
  mediaDrafts.set(key,box);
  mmAttAdd(files,()=>{ if(!box.atBusy && !box.at.length && !box.folder)mediaDrafts.delete(key); drawMedia(); },box);
}
function drawMedia(){
  scheduleComposerStatus();
  for(const add of $$('.comp .add-media')){
    const key=add.dataset.v,box=mediaDrafts.get(key),row=add.previousElementSibling;
    const sig=box?[box.atBusy,!!box.sending,!!box.staged,box.folder?.path,box.folder?.refs?.length,...box.at.map(f=>f.q)].join(':'):'';
    add.classList.toggle('with-folder',!!box?.folder);
    add.title=box?.folder?'작업 폴더 · '+plopFolders.short(box.folder):'사진 또는 파일 첨부';
    add.setAttribute('aria-label',add.title);
    const quick=add.parentElement.querySelector('.quick-folder');
    if(quick){
      wireFolderButton(quick);
      updateCompactFolder(quick,box?.folder);
      quick.disabled=!!box?.sending
    }
    const send=add.parentElement.querySelector('.snd');
    if(send)send.disabled=composerOffline()||!!(box?.atBusy||box?.sending);
    if(row.dataset.sig===sig)continue;
    row.dataset.sig=sig;row.replaceChildren();
    add.disabled=!!box && (box.sending||box.at.length+box.atBusy>=ATT_MAX);
    // 말풍선 아래에 기다림 표시가 있으니 작성칸에는 화면 읽기 알림만 남긴다.
    row.classList.toggle('wd-live',!!box?.staged);
    if(!box) continue;
    if(box.staged){row.textContent='보내는 중';continue}
    if(box.folder&&!quick){
      const tag=doc.createElement('button');tag.type='button';tag.className='draft-where';
      tag.innerHTML=ic('deskFolder')+'<span>'+esc(plopFolders.short(box.folder))+'</span>';
      tag.title=box.folder.short||tag.textContent;
      tag.onclick=()=>showMedia(add,key);
      row.append(tag);
    }
    box.at.forEach((f,n)=>appendPicked(row,key,f,n,box));
    if(box.atBusy||box.sending&&!key.startsWith('th:')){const t=doc.createElement('small');if(box.sending)t.textContent='보내는 중';else attWait(t);row[attUps.size&&!box.sending?'prepend':'append'](t);}
  }
  phoneGo.sync();
}
function setMediaText(key,value){
  if(value)DRAFT[key]=value;else delete DRAFT[key];
  for(const el of $$('#mn [data-in="'+CSS.escape(key)+'"]'))el.value=value;
}
async function sendMedia(key,field,text,box) {
  if(composerOffline() || box.atBusy || box.sending || (!box.at.length && !text)) return;
  const memo=key==='memo'||key.startsWith('note:'),thread=key.startsWith('th:'),room=key.startsWith('room:');
  const files=box.at.length?attBody(text,null,{files:box.at,filesOnly:true}).files:undefined;
  const path=!memo?'/capture':key==='memo'?'/memos':'/memos/'+Number(key.slice(5))+'/note';
  const body={text,files};
  if(key==='memo') body.analyze=true;
  const permission=PSEL[key];
  if(!memo){
    const proj=thread?findT(+key.slice(3))[0]?.n:room?key.slice(5):key.slice(3);
    if(room) body.room=proj;   // room-1217 서버가 대화방에서 한 말로 적는다
    if(thread){
      const id=+key.slice(3);lgThread(id);   // 결과 화면에서 바로 이어 말하면 그 대화가 아직 열려 있지 않다
      const target=SW.thD||SW.th;
      if(!target || +target.id!==id){wToast('대화가 변경됨 · 다시 확인하세요');return;}
      body.thread=id;
      const about=thAbout(target);
      if(about)body.about=about;
    }
    if(proj && proj!==LOOSE) body.text+=(text?'\n':'')+'(프로젝트: '+proj+')';
    body.from='hub';body.rid=rid();
    box.fileIDs=box.at.map(f=>f.q);
    box.inputKey=key;
    body[submission]=box;
    useComposerPermission(body,key);
  }
  const origin=sendTok.sourceBox(field.closest('.comp')?.querySelector('.snd'));
  const previous=field.value;
  let pending,finishRoom,cleared=false;
  // 폴더 선택을 마친 뒤에만 보낸 글과 첨부를 접고, 그 높이로 도착 위치를 잰다.
  if(thread||room)box.startFlight=payload=>{
    if(thread&&(SW.cur?.v!=='th'||+SW.th?.id!==body.thread))return;
    cleared=(DRAFT[key]??field.value)===previous;
    if(cleared)setMediaText(key,'');
    box.staged=true;
    drawMedia();
    if(room){finishRoom=roomStage(body.room,text,origin);return}
    pending={text:text||'첨부 파일',at:Date.now()/1000,origin,
      request:{thread:body.thread,rid:payload.rid},st:'send',
      known:new Set((SW.thD?.items||[]).filter(i=>i.who==='me').map(thRowKey))};
    SW.pend.push(pending);pendingThreads.set(body.thread,SW.pend);
    thStage(pending);
  };
  box.sending=true;drawMedia();
  let result;
  try{
    result=await post(path,body,files?90000:15000);
    if(!memo&&!sendTok.accepted(result))throw Error('receipt');
    if(memo&&result?.ok===false)throw Object.assign(Error(result.why||'보내지 못했어요'),{plop:true});
  }catch(e){
    if(cleared)setMediaText(key,[previous,DRAFT[key]].filter(Boolean).join('\n'));
    box.staged=false;
    if(pending)thDiscard(pending);
    finishRoom?.(null);
    if(permission && !PSEL[key]) PSEL[key]=permission;
    box.sending=false;
    if(memo&&!files) mediaDrafts.delete(key);
    drawMedia();
    // 실패한 여러 줄 글을 한 줄로 접지 않는다. 다른 곳으로 옮긴 초점은 건드리지 않는다.
    const restore=(cleared||key.startsWith('pj:'))&&!SR.activeElement&&doc.activeElement===doc.body;
    const target=finishRoom||!field.isConnected?$('#mn .pane:not([data-gone]) [data-in="'+CSS.escape(key)+'"]'):field;
    if((e?.canceled||restore)&&target?.isConnected&&target.getClientRects().length&&!target.closest('[data-gone]'))
      target.focus({preventScroll:true});
    if(!e?.canceled)wToast(e?.plop?e.message:files?'전송 실패 · 글과 첨부 유지':'전송 실패 · 초안 유지');
    return;
  }finally{delete box.startFlight}
  mediaDrafts.delete(key);
  // 말풍선이 뜬 뒤 다시 쓴 글은 앞서 보낸 내용과 같아도 다음 초안이다.
  const unchanged=!pending&&!finishRoom&&(DRAFT[key]??previous)===previous;
  if(unchanged)setMediaText(key,'');
  drawMedia();
  if(memo){
    if(unchanged&&key==='memo'&&S.page==='memo'){ S.quick=null; S.memoSeg='kept'; renderMain(); }
    if(key!=='memo') digTalked(+key.slice(5),text);
    memoLoad(true); digLoad(true); if(key==='memo') wToast('메모에 저장했어요');
  }else {
    if(pending) thDelivered(pending,result);
    if(thread && +(SW.thD||SW.th)?.id===body.thread){ if(!pending)thLoad(true); talkFromDone(body.thread); }
    if(room){ finishRoom(result); }
    else if(!thread){
      const project=key.slice(3);
      if(unchanged&&S.pjTo===project) S.pjTo='';
      SW.lists[project]=null;
      jget('/threads?project='+encodeURIComponent(project===LOOSE?'-':project)+'&limit=40').then(r=>{
        if(r?.threads){ SW.lists[project]=r.threads; PC=null; kick(); }
      }).catch(()=>{});
    }
    SW.cardsAt=0; cardsLoad(true);
    if(!room&&!pending) wToast(!thread&&result?.mode==='talk'?'plop에서 답변 확인':files?'첨부 '+files.length+'개 전송':'전송됨');
  }
  if(!pending)$('#toast')?.setAttribute('data-receipt',key);
  renderMain();
  if(key.startsWith('note:')){
    const pane=$('#mn .pane:not([data-gone]) .dg-one');
    if(pane)sendTok.appended(pane.querySelector('.bd'),origin,'.dig-me',text,
      ()=>pane.isConnected&&!pane.closest('[data-gone]')&&!!pane.querySelector('[data-in="'+CSS.escape(key)+'"]'));
  }
}
// VisualViewport can shrink without a window resize on iOS and Android.
function followViewport(){
  const vp=window.visualViewport;
  if(!vp || wdApp()) return;
  let pending=0, baseW=0, baseH=0;
  function measure(){
    pending=0;
    // 일 807: interactive-widget=resizes-content(Safari 27.3~)면 자판이 화면 자체를 줄여 가리는 몫(inset)이 0이 된다. 같은 너비에서 가장 컸던 높이로 자판이 떴는지만 알고, 들어 올리는 건 아직 가리는 몫만큼만.
    if(window.innerWidth!==baseW){ baseW=window.innerWidth; baseH=window.innerHeight; } else if(window.innerHeight>baseH) baseH=window.innerHeight;
    const inset=window.innerHeight-vp.height, el=document.activeElement;
    const editing=!!el && (el.isContentEditable || /^(TEXTAREA|INPUT|SELECT)$/.test(el.tagName));
    const keyboard=vp.scale===1 && (inset>=70 || (editing && baseH-vp.height>=120));
    const top=keyboard?Math.max(0,Math.round(vp.offsetTop)):0;
    const bottom=keyboard?Math.max(0,Math.round(inset)-top):0;
    root.style.setProperty('--wd-top',top+'px');
    root.style.setProperty('--wd-bottom',bottom+'px');
    root.classList.toggle('wd-typing',keyboard);
    if(typeof syncWritingArea==='function')syncWritingArea();
    try{ tabsRoom() }catch(_){}
  }
  function refresh(){ if(!pending) pending=requestAnimationFrame(measure); }
  vp.addEventListener('scroll',refresh);
  vp.addEventListener('resize',refresh);
  window.addEventListener('resize',refresh);
  measure();
}
function wireSurfaces(){
  followViewport();
  const homeBox=doc.getElementById('composer'), notice=doc.getElementById('toast');
  if(homeBox&&notice) new ResizeObserver(([entry])=>{
    const height=entry.borderBoxSize?.[0]?.blockSize||homeBox.offsetHeight;
    if(height)notice.style.setProperty('--composer-h',Math.ceil(height)+'px');
  }).observe(homeBox);
  drawPickedHome=(f,i)=>{
    if(!S.on)return false;
    appendPicked(attRow,'home',f,i,pickedSource('home'));
    return true;
  };
  drawerGestures($('.app'));
  const home=doc.getElementById('attBtn');
  if(home){
    const old=home.onclick;
    home.setAttribute('aria-haspopup','dialog');
    home.onclick=e=>S.on?showMedia(home,'home'):old?.call(home,e);
  }
  SR.addEventListener('paste',e=>{
    const key=e.target.dataset?.in;
    if(key&&e.target.closest('.comp')?.querySelector('.add-media'))attPaste(e,files=>addToDraft(key,files));
  });
}

// 좁은 창에서 목록으로 돌아왔으면(narBase 꺼짐) 고른 대화는 남아 있어도 열려 있지 않다. 열린 것으로 치면 아래 줄이 나오지 않는다.
function drawerSelectedThread(){
  const active=S.stack.length?S.stack.at(-1):null, listed=narOn()&&!S.narBase;
  return active?.t==='thread'?active.id:!active&&!listed&&S.page==='projects'&&S.sel.projects?.startsWith('chat:')?
    +S.sel.projects.slice(5):null;
}

// Only use conversation titles already loaded for the drawer. Never mirror draft or message bodies.
function drawerThreads(projects){
  const used=new Set(), rows=[];
  for(const project of projects){
    for(const thread of project.threads){
      if(!thread.id || used.has(thread.id)) continue;
      used.add(thread.id);
      rows.push(thread);
    }
  }
  rows.sort((a,b)=>(+b.raw.updated||0)-(+a.raw.updated||0)||b.id-a.id);
  const selected=drawerSelectedThread();
  const pinned=rows.filter(t=>t.raw.pinned);
  const recent=rows.filter(t=>!t.raw.pinned).slice(0,30);
  const stamps=conversationStamps([...pinned,...recent].map(t=>t.raw));
  const group=(title,list,more='')=>list.length||more ? `<section class="dr-chats" aria-label="${title}">
    <div class="slab"><span>${title}</span>${more}</div>
    ${list.map(t=>{
      const context=stamps.get(t.id)||'';
      // 제목은 대화를 열고, 옆 버튼은 이 줄의 결과만 펼친다.
      const shots=typeof pjShots==='function'?pjShots(t,3):'', ro=!!(shots&&S.drRes&&S.drRes[t.id]);
      const phase=pjSignal(t,'dr-phase'), key='dr-result-'+t.id;
      const chat=`<button type="button" class="dr-chat${t.s==='mine'?' is-mine':t.s==='end'?' is-past':''}" data-act="thread" data-id="${t.id}" ${t.id===selected?'aria-current="page"':''}
        ${shots&&phase?`aria-describedby="${key}-phase"`:''} title="${esc(t.t)}"><span class="dr-name" id="${key}-name">${esc(t.t)}</span>
        ${context?`<span class="dr-context">${esc(context)}</span>`:''}
        ${shots?'':phase}</button>`;
      if(!shots) return chat;
      return `<div class="dr-result-row">${chat}
        <button type="button" class="dr-res" data-act="drres" data-id="${t.id}" aria-expanded="${ro}" aria-controls="${key}" aria-describedby="${key}-name" aria-label="결과 그림 ${ro?'접기':'펼치기'}">${ic('chev')}</button>
        <span id="${key}-phase">${phase}</span></div>
        <div id="${key}" class="dr-shots${ro?' open':''}" ${ro?'':'inert'}><div>${shots}</div></div>`;
    }).join('')}
  </section>` : '';
  return {pins:group('고정됨',pinned),chats:group('스레드',recent,`<button data-act="history">${ic('clock')}대화 기록</button>`)};
}

function drawerFooter(own,narrow){
  const session='<button type="button" class="session-link" data-act="composers" aria-haspopup="dialog" hidden></button>';
  const compose=`<button class="ib plus" data-act="newtalk" aria-label="새 대화" title="새 대화 (N)">${narrow?'<svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="10" fill="none" stroke="currentColor" stroke-width="1.4"/></svg>':ic('drop')}</button>`;
  const gear=`<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9.7 3.3a2.45 2.45 0 0 1 4.6 0 2.45 2.45 0 0 0 3.1 1.8 2.45 2.45 0 0 1 2.3 4 2.45 2.45 0 0 0 0 3.6 2.45 2.45 0 0 1-2.3 4 2.45 2.45 0 0 0-3.1 1.8 2.45 2.45 0 0 1-4.6 0 2.45 2.45 0 0 0-3.1-1.8 2.45 2.45 0 0 1-2.3-4 2.45 2.45 0 0 0 0-3.6 2.45 2.45 0 0 1 2.3-4 2.45 2.45 0 0 0 3.1-1.8Z" transform="translate(0 1.1)"/><circle cx="12" cy="12" r="3.2"/></svg>`;
  const settings=`<button aria-haspopup="dialog" class="ib${narrow?'':' gear-label'}" data-act="legacy" data-v="set" aria-label="설정" title="설정">${gear}${narrow?'':'<span>설정</span>'}</button>`;
  /* 824: 넓을 때 '새 대화'는 서랍 머리에 이미 있다(맥 서랍과 같게 아래는 설정 · 찾기). */
  return narrow ? `${compose}${session}<span class="sp"></span><div class="dr-tools">${srchB()}${settings}</div>` :
                  `${settings}${session}<span class="sp"></span>${srchB()}`;
}

function drawerNavigation(menu,active,narrow,tail='',workLink=''){
  const rows=menu.map(([page,icon,title,n,hot],i)=>`<div class="li${active===page?' on':''}" data-sel="${page}">
    <button class="go" data-act="page" data-v="${page}" ${active===page?'aria-current="page"':''} title="${title} (${i+1})">${ic(icon)}<span class="t">${title}</span>
    ${n&&hot&&!(OFF&&OFF.on)?`<small class="hot">${n}</small>`:''}</button></div>`);
  if(!narrow) return rows.join('');
  const open=!!S.drawerMore;
  return `<div class="li${active==='projects'?' on':''}" data-sel="projects"><button class="go" data-act="page" data-v="projects" ${active==='projects'?'aria-current="page"':''}>${ic('phoneFolder')}<span class="t">프로젝트</span></button></div>${workLink}<div class="li"><button class="go dr-more" data-act="drmore" aria-controls="dr-more-pages" aria-expanded="${open}">
    ${ic('phoneMore')}<span class="t">더 보기</span>${ic('chev')}</button></div>
    <div id="dr-more-pages" class="sub${open?' open':''}" ${open?'':'inert'}><div>${rows.join('')}${tail}</div></div>`;
}

function drawerUsage(rows){
  if(!rows.length) return '';
  const info=reachSay();
  const meter=a=>`<i class="mbar" aria-hidden="true"><b style="width:${clamp(0,a.v,100)}%"></b></i>`;
  const dot=a=>`<i class="ai" style="background:${a.c}" aria-hidden="true"></i>`;
  return `<div class="use">
    <button class="use-h" data-act="use" aria-controls="dr-usage" aria-expanded="${S.useOpen}">
      <span>AI 사용량</span><span class="sp"></span>
      <span class="mini">${rows.filter(a=>a.v!=null).slice(0,4).map(a=>`<span>${dot(a)}${meter(a)}</span>`).join('')}</span>
      ${ic('chev')}
    </button>
    ${info?`<p class="reach" title="${esc(info)}">${esc(info)}</p>`:''}
    <div id="dr-usage" class="use-rows${S.useOpen?' open':''}" ${S.useOpen?'':'inert'}><div>
      ${rows.map(a=>`<button class="ur" data-act="legacy" data-v="use" title="${esc(a.n)}">
        ${dot(a)}<span class="ur-name">${esc(a.n)}</span>
        ${a.v==null?'<i></i>':meter(a)}
        <span class="ur-limit">${esc(a.lab)}${a.v==null?'':` <b>${a.about?'약 ':''}${a.v}%</b>`}</span>
      </button>`).join('')}
    </div></div>
  </div>`;
}

// Coordinates from the trigger are in layout pixels. The visible window can be
// smaller and panned, including after the menu was opened.
function placeContextMenu(c){
  const app=c.parentElement?.getBoundingClientRect();
  if(!app || !c._anchor) return;
  const v=window.visualViewport;
  const x=v?.offsetLeft||0, y=v?.offsetTop||0;
  const edge=v?.scale>1.01 ? 12 : 8;
  const left=Math.ceil(Math.max(x,app.left)+edge), right=Math.floor(Math.min(x+(v?.width||innerWidth),app.right)-edge);
  const top=Math.ceil(Math.max(y,app.top)+edge), bottom=Math.floor(Math.min(y+(v?.height||innerHeight),app.bottom)-edge);
  c.style.boxSizing='border-box';
  const width=Math.max(1,right-left), height=Math.max(1,bottom-top);
  c.style.maxWidth=width+'px';
  c.style.maxHeight=height+'px';
  if(width<210) c.style.minWidth=Math.min(178,width)+'px'; else c.style.removeProperty('min-width');
  const r=c._wbTrigger?.getBoundingClientRect();
  const w=c.offsetWidth,h=c.offsetHeight;
  const anchorX=r?r.right-w:c._anchor.x;
  const anchorY=r?(r.bottom+4+h<=bottom?r.bottom+4:r.top-h-4):c._anchor.y;
  c.style.left=clamp(left,anchorX,right-w)-app.left+'px';
  c.style.top=clamp(top,anchorY,bottom-h)-app.top+'px';
}
function watchContextMenu(c,x,y){
  c._anchor={x,y};
  placeContextMenu(c);
  const vp=window.visualViewport||window;
  let frame=0;
  const update=()=>{
    if(!frame) frame=requestAnimationFrame(()=>{frame=0;placeContextMenu(c)});
  };
  vp.addEventListener('resize',update);
  vp.addEventListener('scroll',update);
  c.addEventListener('animationend',update);
  c._stop=()=>{
    c.removeEventListener('animationend',update);
    vp.removeEventListener('resize',update);
    vp.removeEventListener('scroll',update);
    cancelAnimationFrame(frame);
  };
}
