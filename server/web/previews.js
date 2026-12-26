function attachmentButton(m){
  var button=h('button','md-download'), name=m.name||'첨부 파일';
  button.type='button';
  button.append(h('strong','md-filename',name),h('span','md-save','내려받기 ↓'));
  button.setAttribute('aria-label',name+' 내려받기');
  button.addEventListener('pointerdown',mediaStop);
  button.onclick=async function(e){
    e.stopPropagation();
    if(button.disabled) return;
    var url=m.url, path=url.startsWith('/')?url+(url.includes('?')?'&':'?')+'download=1':url;
    if(vwApp()&&vwAppFiles()&&vwPath(mediaSrc(path))){
      native('file',{path:path,name:name,kind:m.kind}); return;
    }
    button.disabled=true;
    try{
      var response=await fetch(mediaSrc(path));
      if(!response.ok) throw Error();
      vwDown(await response.blob(),name);
    }catch(_){ toast('파일을 받지 못했어요. 다시 눌러 주세요') }
    finally{ button.disabled=false }
  };
  return button;
}
// 12-17 결과 카드의 파일 한 줄: 줄을 누르면 미리 보기(없으면 내려받기), 오른쪽 화살표는 내려받기
function fileRowEl(m){
  var nm=m.name||'첨부 파일', ext=mediaExt(m), row=h('div','md-frow'), dl=attachmentButton(m), pg=h('span','md-fthumb');
  for(var i=0;i<5;i++) pg.appendChild(h('i'));
  pg.setAttribute('aria-hidden','true');
  var tx=h('span','md-ftx'); tx.append(h('strong',null,nm),h('small',null,{HWP:'한글 문서',HWPX:'한글 문서',PDF:'PDF',DOCX:'워드 문서',XLSX:'엑셀 표',PPTX:'발표 자료'}[ext]||(ext?ext+' 파일':'파일')));
  row.tabIndex=0; row.setAttribute('role','button'); row.setAttribute('aria-label',nm+(m.preview?' 미리 보기':' 내려받기'));
  dl.textContent=''; dl.className='md-fdl'; dl.setAttribute('aria-label',nm+' 내려받기');
  dl.innerHTML='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 4v11M7 10l5 5 5-5M5 20h14"/></svg>';
  var go=function(){ if(m.preview) viewOpen({kind:'html',title:nm,name:nm.replace(/\.[^.]+$/,'')+' 미리보기.html',src:mediaSrc(m.preview.replace('preview=1','preview=html'))}); else dl.click() };
  row.addEventListener('pointerdown',mediaStop);
  row.onclick=function(e){ e.stopPropagation(); if(!e.target.closest('.md-fdl')) go() };
  row.onkeydown=function(e){ if(e.target===row&&(e.key==='Enter'||e.key===' ')){ e.preventDefault(); e.stopPropagation(); go() } };
  row.append(pg,tx,dl); return row;
}
function mediaItemEl(m,opt){ opt=opt||{}; var k=m.kind, src=mediaSrc(m.url), psrc=m.play_url?mediaSrc(m.play_url):src, th=m.thumb?mediaSrc(m.thumb):'';
  var cap=m.caption||'', nm=m.name||'', title=opt.title||cap||nm||({image:'그림',audio:'소리',video:'영상',page:'화면',pdf:'PDF',doc:'글'}[k]||'결과');
  if(k==='file'&&opt.row) return fileRowEl(m);
  if(k==='file'&&m.preview){   // 한글 파일: 서버가 그린 쪽 그림 한 장을 오른쪽 보기 창으로(휴대전화 브라우저는 PDF 를 바로 못 보여 줌)
    var hw=h('div','md-pdf-file'), see=h('button','md-pdf-open');
    see.type='button'; see.append(h('span',null,'미리 보기'),h('span',null,'↗'));
    see.setAttribute('aria-label',(nm||'문서')+' 미리 보기');
    see.addEventListener('pointerdown',mediaStop);
    see.onclick=function(e){ e.stopPropagation(); viewOpen({kind:'html',title:nm||'문서',name:(nm||'문서').replace(/\.[^.]+$/,'')+' 미리보기.html',src:mediaSrc(m.preview.replace('preview=1','preview=html'))}) };
    hw.append(attachmentButton(m),see); return hw;
  }
  if(k==='file') return attachmentButton(m);
  if(k==='image'){
    var w=h('figure','md-it md-img'+(opt.compact?' sm':'')), im=h('img'), open=h('button','md-photo');
    var retry=h('button','md-retry','사진 다시 불러오기');
    retry.type=open.type='button'; retry.hidden=true;
    var what=m.title||cap;   // 저장된 파일의 이름은 화면에 내지 않는다. 저장은 크게 본 화면에서
    im.alt=what||'사진'; im.decoding='async'; im.loading='lazy';
    open.setAttribute('aria-label',im.alt+' 크게 보기');
    open.onclick=function(e){ e.stopPropagation(); viewOpen({...w._view,set:pvBeside(w)}) };
    w._view={kind:'image',title:opt.title||what||'사진',name:m.save||nm||'사진.jpg',src:src};
    if(m.ratio) w.dataset.ratio=m.ratio;
    retry.onclick=function(e){ e.stopPropagation(); retry.hidden=true;open.hidden=false;im.src=src };
    im.onerror=function(){
      if(im.getAttribute('src')!==src){im.src=src;return}
      open.hidden=true;retry.hidden=false;
    };
    im.src=th||src;
    w.addEventListener('pointerdown',mediaStop); open.appendChild(im); w.append(open,retry);
    if(cap) w.appendChild(h('figcaption','md-cap',cap));
    return w;
  }
  if(k==='audio'){
    var c=h('div','md-it md-aud'+(opt.compact?' sm':'')), hd=h('div','md-aud-hd'), ext=mediaExt(m);
    var ic=document.createElementNS('http://www.w3.org/2000/svg','svg');
    ic.setAttribute('viewBox','0 0 24 24'); ic.setAttribute('width','15'); ic.setAttribute('height','15'); ic.setAttribute('fill','none'); ic.setAttribute('stroke','currentColor'); ic.setAttribute('stroke-width','1.8'); ic.setAttribute('stroke-linecap','round'); ic.setAttribute('stroke-linejoin','round');
    ic.innerHTML='<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.5 8.5a5 5 0 0 1 0 7"/>';
    hd.appendChild(ic); hd.appendChild(h('span','md-aud-t',cap||nm||'소리'));
    if(ext) hd.appendChild(h('em','md-ext',ext));
    var a=document.createElement('audio'); a.controls=true; a.preload='metadata'; a.setAttribute('playsinline',''); a.src=psrc; mediaOwn(a);
    var err=h('div','md-err'); err.hidden=true; var rb=h('button','md-retry','다시'); rb.type='button';
    rb.onclick=function(e){ e.stopPropagation(); err.hidden=true; a.hidden=false; a.src=psrc+(psrc.indexOf('?')>-1?'&':'?')+'_r='+Date.now(); a.load() };
    err.append(h('span',null,'소리를 불러오지 못했어요'),rb);
    a.onerror=function(){ a.hidden=true; err.hidden=false };
    [c,a].forEach(function(el){ el.addEventListener('pointerdown',mediaStop); el.addEventListener('click',mediaStop) });
    c.append(hd,a,err); return c;
  }
  if(k==='video'){
    var vBox=h('figure','md-it md-vid'+(opt.compact?' sm':'')), v=document.createElement('video');
    v.controls=true; v.playsInline=true; v.preload='metadata'; vidPoster(v,th); v.src=src; mediaOwn(v);
    var vErr=h('div','md-err'); vErr.hidden=true; var vRb=h('button','md-retry','다시'); vRb.type='button';
    vRb.onclick=function(e){ e.stopPropagation(); vErr.hidden=true; v.hidden=false; v.src=src+(src.indexOf('?')>-1?'&':'?')+'_r='+Date.now(); v.load() };
    vErr.append(h('span',null,'영상을 불러오지 못했어요'),vRb);
    v.onerror=function(){ v.hidden=true; vErr.hidden=false };
    var foot=h('div','md-vid-ft'), big=h('button','md-big','크게 보기'); big.type='button';
    big.onclick=function(e){ e.stopPropagation(); try{ v.pause() }catch(_){} haptic('light'); viewOpen({kind:'video',title:title,name:nm||'영상.mp4',src:src,thumb:th}) };
    if(cap||nm) foot.appendChild(h('span','md-cap',cap||nm)); else foot.appendChild(h('span'));
    foot.appendChild(big);
    [vBox,v].forEach(function(el){ el.addEventListener('pointerdown',mediaStop); el.addEventListener('click',mediaStop) });
    vBox.append(v,vErr,foot); return vBox;
  }
  if(k==='page'||k==='pdf'||k==='doc'){
    var pg=h('button','md-it md-preview md-'+k), top=h('span','md-head');
    var titleEl=h('strong','md-name',cap||nm||title);
    pg.type='button';
    top.append(h('span','md-type',k==='page'?'HTML':k==='pdf'?'PDF':'문서'),titleEl,
      h('span','md-more',k==='doc'?'전체 읽기 ↗':'열기 ↗'));
    pg.appendChild(top);
    if(th){
      var pi=h('img','md-thumb'); pi.alt=''; pi.loading='lazy'; pi.decoding='async'; pi.src=th;
      pi.onerror=function(){pi.remove()}; pg.appendChild(pi);
    }else if(k==='doc'&&vwPath(src)){
      previewExcerpt(pg,titleEl,src);
    }
    pg.addEventListener('pointerdown',mediaStop);
    pg.onclick=function(e){
      e.stopPropagation();
      viewOpen({kind:k==='pdf'?'pdf':'html',title:titleEl.textContent,
        name:k==='doc'?titleEl.textContent+'.html':nm||(k==='pdf'?'문서.pdf':'화면.html'),
        src:k==='doc'?src+(src.includes('?')?'&':'?')+'html=1':src,thumb:th});
    };
    if(k==='pdf'&&nm){
      var pdf=h('div','md-pdf-file');
      pg.classList.add('md-pdf-open');
      pg.replaceChildren(h('span',null,cap||'PDF 미리보기'),h('span',null,'↗'));
      pdf.append(attachmentButton(m),pg); return pdf;
    }
    return pg;
  }
  return null;
}
function mediaListEl(list,opt){ if(!list||!list.length) return null; var box=h('div','md-list'+(opt&&opt.compact?' sm':''));
  list.forEach(function(m){ var el=mediaItemEl(m,opt); if(el) box.appendChild(el) }); groupPhotos(box); return box.children.length?box:null }
function showListEl(d,show){ if(!show||!show.length) return null; var box=h('div','sh-show'), pairs=[];
  function flushPairs(){ if(!pairs.length) return; box.appendChild(shotsEl({title:d.title||'결과',shots:pairs})); pairs=[] }
  show.forEach(function(s){
    if(s.kind==='pair'){ pairs.push({name:s.name||'',before:s.before||'',after:s.after||''}); return }
    flushPairs(); var el=mediaItemEl(s,{title:s.title||s.caption||d.title||s.name,row:true}); if(el) box.appendChild(el);   // 12-18: 파일은 미리 보기·받기 한 줄
  });
  flushPairs(); groupPhotos(box); return box.children.length?box:null }

// Preserve the order of surrounding text, before/after comparisons, audio and video.
function groupPhotos(box){
  var run=[];
  function commit(){
    if(run.length>1){
      // 나란히 놓인 칸은 사진들의 가운데 비율로 맞추고 채운다. 많이 잘리는 것(긴 화면 사진)만 통째로
      var grid=h('div','md-photos'), rs=run.map(el=>+el.dataset.ratio||0).filter(Boolean).sort((a,b)=>a-b);
      var tile=Math.max(.75,Math.min(1.4,rs[rs.length>>1]||1.22)); grid.style.setProperty('--tile',tile);
      for(const el of run){ var r=+el.dataset.ratio||tile; el.querySelector('.md-photo').classList.toggle('whole',Math.min(r/tile,tile/r)<.6) }
      box.insertBefore(grid,run[0]); grid.append(...run);
    }
    run=[];
  }
  for(const child of Array.from(box.children)){
    if(child.classList.contains('md-img')) run.push(child);
    else commit();
  }
  commit();
}
function previewExcerpt(button,heading,src){
  if(!('IntersectionObserver' in window)) return;
  const observer=new IntersectionObserver(entries=>{
    if(!entries.some(e=>e.isIntersecting)) return;
    observer.disconnect();
    fetch(src,{cache:'no-store'}).then(r=>{
      if(!r.ok||+r.headers.get('content-length')>512000) throw Error('preview');
      return r.json();
    }).then(doc=>{
      if(!button.isConnected||!Array.isArray(doc.blocks)) return;
      if(typeof doc.title==='string'&&doc.title.trim()) heading.textContent=doc.title;
      const lines=doc.blocks.filter(b=>b&&!b.in_fold&&['h','p','li','quote','callout'].includes(b.t)
        &&typeof b.text==='string'&&b.text!==heading.textContent).slice(0,2)
        .map(b=>b.text.slice(0,320).replace(/\*\*([^*]+)\*\*/g,'$1'));
      if(lines.length) button.appendChild(h('span','md-excerpt',lines.join('\n')));
    }).catch(()=>{}); // The full document still opens if preview data is unavailable.
  });
  observer.observe(button);
}
