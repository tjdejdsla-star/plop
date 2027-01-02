// Review the actual outgoing JPEG, never the uncompressed camera roll original.
// Pending attachments are private to the current composer. q is the stable retry ID.
function pickedName(f){
  return f.name || f.localName || ({img:'사진',vid:'동영상',snd:'음성'})[f.kind] || '파일';
}
function pickedSource(key){
  if(key==='home') return {at:AT,atBusy:attBusy,sending:false};
  return mediaDrafts.get(key);
}
function pickedButton(label,icon,action){
  const b=doc.createElement('button');
  b.type='button'; b.title=label; b.setAttribute('aria-label',label);
  if(icon) b.innerHTML=ic(icon);
  b.onclick=action;
  return b;
}
function updatePicked(key,box){
  if(key==='home') attDraw();
  else{
    if(!box.at.length&&!box.atBusy&&!box.folder) mediaDrafts.delete(key);
    drawMedia();
  }
}
function removePicked(key,f){
  const box=pickedSource(key),index=box?.at.indexOf(f)??-1;
  if(index<0||box.sending) return;
  box.at.splice(index,1);
  haptic('select');updatePicked(key,box);
}
function pickedThumb(f){
  if(f.thumb){
    const img=doc.createElement('img');
    img.src=f.thumb;img.alt='';img.draggable=false;
    return img;
  }
  const icon=doc.createElement('span');
  icon.className='file-symbol';
  icon.innerHTML=ic(f.kind==='doc'?'doc':'clip');
  return icon;
}
// Both composers can show mixed media. Reserve room for document titles,
// then shrink thumbnails slightly before allowing horizontal scrolling.
function fitPicked(row,files){
  const photos=files.filter(f=>f.thumb).length, docs=files.length-photos;
  // With four or more mixed items keep the full tap targets and put removal below.
  const stacked=files.length>=4 && photos>0;
  row.classList.toggle('picked-stack',stacked);
  const gap=8;
  const gaps=Math.max(0,files.length-1)*gap+(stacked?0:44*photos);
  row.style.setProperty('--picked-gap',gap+'px');
  row.style.setProperty('--photo-share',photos?'calc((100cqw - '+(gaps+(stacked?132:196)*docs)+'px) / '+photos+')':'58px');
  row.style.setProperty('--file-share',docs?'calc((100cqw - '+gaps+'px - '+photos+' * var(--picked-width)) / '+docs+')':'230px');
  if(!row._pickedEdges){
    const update=()=>{
      const x=row.scrollLeft, end=row.scrollWidth-row.clientWidth;
      row.classList.toggle('more-start',x>2);
      row.classList.toggle('more-end',end-x>2);
    };
    row._pickedEdges=update;
    row.addEventListener('scroll',update,{passive:true});
    new ResizeObserver(update).observe(row);
    row.addEventListener('focusin',e=>{
      if(!narKb) return;
      const item=e.target.closest('.picked');
      if(item)item.scrollIntoView({block:'nearest',inline:'nearest'});
    });
    row.addEventListener('keydown',e=>{
      if(e.altKey||e.metaKey||e.ctrlKey||e.shiftKey||e.isComposing) return;
      const item=e.target.closest('.picked');
      if(!item) return;
      const target=e.key==='ArrowRight'?item.nextElementSibling:e.key==='ArrowLeft'?item.previousElementSibling:null;
      const button=target?.querySelector('.inspect:enabled');
      if(button){
        e.preventDefault();
        button.focus({preventScroll:true});
        target.scrollIntoView({block:'nearest',inline:'nearest'});
      }
    });
  }
  requestAnimationFrame(row._pickedEdges);
}
function pickedDetails(name,size){
  const text=doc.createElement('span'), title=doc.createElement('span'), meta=doc.createElement('span');
  const ext=name.match(/\.([a-z0-9]{1,8})$/i);
  const stem=ext?name.slice(0,-ext[0].length):name;
  // Keep distinguishing numbers visible for screenshots and document copies.
  const tail=stem.match(/(?:[ _-]?\(?\d{1,4}\)?)$/)?.[0]||'';
  const prefix=doc.createElement('span');
  text.className='picked-name';title.className='picked-title';meta.className='picked-meta';
  prefix.textContent=stem.slice(0,stem.length-tail.length);
  title.append(prefix,tail);
  meta.textContent=[ext?.[1].toUpperCase(),size&&attSize(size)].filter(Boolean).join(' · ');
  text.append(title,meta);
  return text;
}
function appendPicked(row,key,f,n,box){
  if(!n)fitPicked(row,box.at);
  const label=pickedName(f), chip=doc.createElement('div');
  chip.className='att-c picked '+f.kind;
  chip.dataset.picked=String(f.q);
  const inspect=pickedButton((n+1)+'번째 첨부 확인, '+label,'',()=>reviewPicked(key,f));
  inspect.className='inspect';
  inspect.disabled=!!(box.sending||box.atBusy);
  inspect.append(pickedThumb(f));
  if(!f.thumb){
    inspect.append(pickedDetails(label,f.size));
  }
  const remove=pickedButton(label+' 빼기','clearMedia',()=>{
    removePicked(key,f);
    if(!narKb) return;
    const remaining=row.querySelectorAll('.remove-picked');
    (remaining[Math.min(n,remaining.length-1)]||row.nextElementSibling)?.focus({preventScroll:true});
  });
  remove.className='att-x remove-picked'; remove.disabled=!!box.sending;
  chip.append(inspect,remove);row.append(chip);
}
function reviewPicked(key,f){
  const box=pickedSource(key);
  if(!box||box.sending||box.atBusy||!box.at.includes(f)||$('dialog[open]')) return;
  const files=box.at;
  const valid=()=>pickedSource(key)?.at===files&&!box.sending&&!box.atBusy;
  const dlg=doc.createElement('dialog');
  dlg.className='attachment-review';
  dlg.setAttribute('aria-label','보내기 전 첨부 확인');
  dlg.innerHTML='<header><span class="review-count"></span><strong aria-live="polite"></strong><button type="button" class="review-close" autofocus>완료</button></header>'+
    '<div class="review-body"></div><div class="review-strip" aria-label="첨부 순서"></div><footer></footer>';
  const head=dlg.querySelector('strong'),count=dlg.querySelector('.review-count');
  const main=dlg.querySelector('.review-body'),strip=dlg.querySelector('.review-strip'),foot=dlg.querySelector('footer');
  const close=()=>{if(dlg.open)dlg.close();};
  dlg.querySelector('.review-close').onclick=close;
  let i=files.indexOf(f);
  function showPreview(item,name){
    main.classList.remove('zoom');
    main.replaceChildren();
    if(item.kind==='img'){
      const img=doc.createElement('img');
      img.src='data:'+item.type+';base64,'+item.data;
      img.alt=name;img.draggable=false;
      const zoom=pickedButton('사진 확대','',()=>{
        const on=main.classList.toggle('zoom');
        zoom.setAttribute('aria-label',on?'사진 축소':'사진 확대');
        zoom.title=zoom.getAttribute('aria-label');
        main.scrollLeft=(main.scrollWidth-main.clientWidth)/2;
        main.scrollTop=(main.scrollHeight-main.clientHeight)/2;
      });
      zoom.className='review-zoom';zoom.append(img);main.append(zoom);
    }else{
      // Show metadata only. A local file is never executed or sent to an external viewer.
      const info=doc.createElement('div'),title=doc.createElement('strong'),size=doc.createElement('span');
      info.className='file-info';title.textContent=name;size.textContent=attSize(item.size);
      info.append(pickedThumb(item),title,size);main.append(info);
    }
  }
  function select(index,focusThumb=false){
    if(!valid()||!files.length) return close();
    i=clamp(0,index,files.length-1);
    const item=files[i], name=pickedName(item);
    count.textContent=(i+1)+' / '+files.length;
    head.textContent=name;
    head.title=name;
    if(main.dataset.file!==String(item.q)){
      main.dataset.file=String(item.q);
      showPreview(item,name);
    }
    back.disabled=i===0;next.disabled=i===files.length-1;
    discard.setAttribute('aria-label',name+' 빼기');
    strip.replaceChildren();
    for(const [j,file] of files.entries()){
      const b=pickedButton((j+1)+'번째 첨부, '+pickedName(file),'',()=>select(j,true));
      b.append(pickedThumb(file));
      b.setAttribute('aria-pressed',String(j===i));
      strip.append(b);
    }
    const thumb=strip.children[i];
    if(focusThumb)thumb.focus({preventScroll:true});
    strip.scrollLeft=thumb.offsetLeft-(strip.clientWidth-thumb.offsetWidth)/2;
  }
  function move(delta){
    if(!valid()||i+delta<0||i+delta>=files.length) return;
    const [chosen]=files.splice(i,1);
    files.splice(i+delta,0,chosen);
    // Preserve stable retry IDs, including when a later addition finishes decoding.
    files.forEach(file=>file.order=++attSeq);
    updatePicked(key,box);
    select(i+delta);
    if(doc.activeElement===doc.body||!SR.activeElement||SR.activeElement.disabled) strip.children[i].focus({preventScroll:true});
  }
  const back=pickedButton('앞으로 이동','back',()=>move(-1));
  const next=pickedButton('뒤로 이동','back',()=>move(1));
  const discard=pickedButton('빼기','',()=>{
    if(!valid()) return close();
    removePicked(key,files[i]);select(i);
  });
  back.append('앞으로');next.prepend('뒤로');next.className='toward-end';
  discard.innerHTML=ic('clearMedia')+'빼기';discard.className='discard-picked';foot.append(back,next,discard);
  dlg.classList.toggle('from-touch',!narKb);
  dlg.addEventListener('keydown',e=>{
    dlg.classList.remove('from-touch');
    if(!['ArrowLeft','ArrowRight'].includes(e.key)||main.classList.contains('zoom')) return;
    e.preventDefault();e.stopPropagation();
    const delta=e.key==='ArrowLeft'?-1:1;
    if(e.altKey)move(delta);else select(i+delta,true);
  });
  let start;
  main.addEventListener('touchstart',e=>{start=e.touches.length===1?e.touches[0]:null;},{passive:true});
  main.addEventListener('touchcancel',()=>{start=null;},{passive:true});
  main.addEventListener('touchend',e=>{
    if(!start||main.classList.contains('zoom'))return;
    const end=e.changedTouches[0],dx=end.clientX-start.clientX,dy=end.clientY-start.clientY;
    start=null;
    if(Math.abs(dx)>45&&Math.abs(dx)>Math.abs(dy)*1.4)select(i-Math.sign(dx));
  },{passive:true});
  dlg.onclick=e=>{
    if(e.target!==dlg)return;
    const r=dlg.getBoundingClientRect();
    if(e.clientX<r.left||e.clientX>r.right||e.clientY<r.top||e.clientY>r.bottom)close();
  };
  dlg.addEventListener('close',()=>{
    root.classList.remove('wd-file-review');
    dlg.remove();
    const row=key==='home'?attRow:$('.comp .add-media[data-v="'+CSS.escape(key)+'"]')?.previousElementSibling;
    const current=row?.querySelector('[data-picked="'+files[i]?.q+'"] .inspect');
    const target=current||row?.nextElementSibling;
    if(narKb) target?.focus({preventScroll:true});
    current?.scrollIntoView({block:'nearest',inline:'nearest'});
  },{once:true});
  $('.app').appendChild(dlg);
  dlg.showModal();root.classList.add('wd-file-review');select(i);
}
