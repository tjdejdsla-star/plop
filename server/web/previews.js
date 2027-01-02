function attachmentButton(m){
  var button=h('button','md-download'), name=m.name||'첨부 파일';
  button.type='button';
  button.append(h('strong','md-filename',name),h('span','md-save','다운로드 ↓'));
  button.setAttribute('aria-label',name+' 다운로드');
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
// 12-17 결과 카드의 파일 한 줄: 줄을 누르면 미리 보기(없으면 다운로드), 오른쪽 화살표는 다운로드
function fileRowEl(m){
  var nm=m.rowLabel||m.name||'첨부 파일', ext=mediaExt(m), row=h('div','md-frow'), dl=attachmentButton(m), pg=h('span','md-fthumb');
  for(var i=0;i<5;i++) pg.appendChild(h('i'));
  pg.setAttribute('aria-hidden','true');
  var tx=h('span','md-ftx'); tx.append(h('strong',null,nm),h('small',null,{HWP:'한글 문서',HWPX:'한글 문서',PDF:'PDF',DOCX:'워드 문서',XLSX:'엑셀 표',PPTX:'발표 자료'}[ext]||(ext?ext+' 파일':'파일')));
  if(m.rowLabel) tx.firstChild.classList.add('md-numbered');
  row.tabIndex=0; row.setAttribute('role','button'); row.setAttribute('aria-label',nm+(m.preview?' 미리 보기':' 다운로드'));
  dl.textContent=''; dl.className='md-fdl'; dl.setAttribute('aria-label',nm+' 다운로드');
  dl.innerHTML='<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 4v11M7 10l5 5 5-5M5 20h14"/></svg>';
  var go=function(){ if(m.preview) viewOpen({kind:'html',title:nm,name:nm.replace(/\.[^.]+$/,'')+' 미리보기.html',src:mediaSrc(m.preview.replace('preview=1','preview=html'))}); else dl.click() };
  row.addEventListener('pointerdown',mediaStop);
  row.onclick=function(e){ e.stopPropagation(); if(!e.target.closest('.md-fdl')) go() };
  row.onkeydown=function(e){ if(e.target===row&&(e.key==='Enter'||e.key===' ')){ e.preventDefault(); e.stopPropagation(); go() } };
  row.append(pg,tx,dl); return row;
}
// 누르면 열리는 대상에 따라 안내한다. 캡처나 제목에서 실제 기능을 짐작하지 않는다.
function mediaCommand(x){
  if(x?.kind==='page'||x?.kind==='html'){
    if(/[?&]preview=html(?:&|$)/.test(x.url||'')&&/[?&]preview=first(?:&|$)/.test(x.thumb||''))return {text:'문서 열기',doc:true};
    if(x.interaction==='listen')return {text:'소리 듣기',page:true};
    if(x.interaction==='try')return {text:'눌러 보기',page:true};
    return {text:'웹페이지 열기',page:true};
  }
  return {text:x?.kind==='pdf'?'PDF 열기':x?.kind==='video'?'재생':'이미지 확대'};
}
// 보이는 것은 그림 기호 하나다. 단추에는 접근성 이름과 도움말을 남긴다.
function mediaSymbol(x){
  const rule=mediaCommand(x);
  if(x.kind==='video')return '<svg viewBox="0 0 24 24" aria-hidden="true" fill="currentColor"><path d="M6.8 5.6c0-1.55 1.4-2.32 2.74-1.54l10.3 6.38c1.26.74 1.26 2.38 0 3.12l-10.3 6.38c-1.34.78-2.74.01-2.74-1.54z"/></svg>';
  const paths={
    try:'M8.5 12V5a1.5 1.5 0 0 1 3 0v6-2a1.5 1.5 0 0 1 3 0v3-1a1.5 1.5 0 0 1 3 0v2a1.5 1.5 0 0 1 3 0v2.5A6 6 0 0 1 14.5 22h-2a6 6 0 0 1-4.7-2.1L3 14a1.7 1.7 0 0 1 2.5-2.2l3 2.8V12M5 7a5.2 5.2 0 1 1 10-1',
    page:'M21.5 12a9.5 9.5 0 1 1-19 0 9.5 9.5 0 1 1 19 0M16.6 7.4l-2.9 6.3-6.3 2.9 2.9-6.3z',
    image:'M9 4H4v5M4 4l6 6M15 20h5v-5M20 20l-6-6',
    doc:'M5 3h10l4 4v14H5zM14 3v6h5M8 13h8M8 17h6'};
  const type=rule.doc?'doc':rule.page?(['try','listen'].includes(x.interaction)?'try':'page'):'image';
  return `<svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[type]}"/></svg>`;
}
function mediaBadge(x){
  const icon=h('span','md-action');
  if(x.kind==='video')icon.classList.add('md-play');
  icon.title=mediaCommand(x).text;icon.setAttribute('aria-hidden','true');icon.innerHTML=mediaSymbol(x);
  return icon;
}
// 미리보기가 칸보다 좁으면 양옆, 낮으면 위아래의 끝 한 줄씩만 여백에 잇는다.
// 사진을 자르거나 내용을 복제하지 않는다. 원본을 여는 화면에는 적용하지 않는다.
function mediaRim(source,host,w,h,ratio){
  const sides=w/h<ratio, gap=(1-Math.min(w/h/ratio,h*ratio/w))/2;
  if(gap<.00001){host.style.removeProperty('--photo-rim');return}
  const band=document.createElement('canvas');
  band.width=sides?1:Math.min(512,w);band.height=sides?Math.min(512,h):1;
  const ctx=band.getContext('2d');if(!ctx)return;
  const size='calc('+(gap*100).toFixed(5)+'% + 0.5px)';
  const layers=[0,1].map(last=>{
    ctx.clearRect(0,0,band.width,band.height);
    ctx.drawImage(source,sides?(w-1)*last:0,sides?0:(h-1)*last,sides?1:w,sides?h:1,
                  0,0,band.width,band.height);
    return 'url("'+band.toDataURL()+'") '+(last?'right bottom':'left top')+'/'+
      (sides?size+' 100%':'100% '+size)+' no-repeat';
  });
  host.style.setProperty('--photo-rim',layers.join(','));
}
// 표지에서 단추 바로 뒤에 보이는 부분만 읽는다. 그림을 읽을 수 없으면 배경이 있는 기본 단추를 유지한다.
function mediaTone(img,host){
  if(!host)return;
  const source=img.parentElement?.querySelector('canvas')||img;
  const w=source.naturalWidth||source.videoWidth||source.width,h=source.naturalHeight||source.videoHeight||source.height;
  if(!w||!h)return;
  const canvas=document.createElement('canvas');canvas.width=canvas.height=1;
  const box=source.getBoundingClientRect();
  const ctx=canvas.getContext('2d');if(!ctx)return;
  try{
    // 원본을 바꾸지 않고 사진 맨 아래 한 줄의 색만 유리판 뒤에 이어 놓는다.
    const card=host.closest('.rt-visual,.md-visual,.md-photo,.md-vid,.tc-drafts .tc-opt,.rc-draft-card');
    const aspect=card&&!card.closest(".rt-portrait")?1.6:box.width/box.height||w/h;
    if(card){
      mediaRim(source,host,w,h,aspect);
      const strip=document.createElement('canvas');
      strip.width=32;strip.height=1;
      const row=strip.getContext('2d');
      if(row){
        const gap=Math.min(15,Math.round(Math.max(0,1-w/h/aspect)*16));
        if(gap){
          row.drawImage(source,0,h-1,1,1,0,0,gap,1);
          row.drawImage(source,w-1,h-1,1,1,32-gap,0,gap,1);
        }
        row.drawImage(source,0,h-1,w,1,gap,0,32-gap*2,1);
        const band=row.getImageData(0,0,32,1),pixels=band.data;
        let light=0,alpha=0;
        for(let j=0;j<pixels.length;j+=4){
          light+=(.21*pixels[j]+.72*pixels[j+1]+.07*pixels[j+2])*pixels[j+3];
          alpha+=pixels[j+3];
        }
        // 한쪽이 밝고 다른 쪽이 어두워도 글의 대비를 유지한다. 원본에는 그리지 않는다.
        const bright=alpha>240*32&&light/alpha>138;
        const data=pixels;
        for(let j=0;j<data.length;j+=4){
          const y=Math.sqrt(.21*data[j]**2+.72*data[j+1]**2+.07*data[j+2]**2);
          const mix=Math.min(1,bright?24/Math.max(1,255-y):46/Math.max(1,y));
          // 유리 뒤의 양 끝 밝기만 좁힌다. 사진 본문과 중간 톤은 그대로 둔다.
          const shade=Math.max(0,y-231)*.55;
          const lift=Math.max(0,42-y)*.48;
          for(let k=j;k<j+3;k++)data[k]=bright?255-(255-data[k])*mix-shade:data[k]*mix+lift;
          data[j+3]=255;
        }
        // 좁은 웹에서는 유리 효과 대신 맨 아래 32개 표본의 평균색을 쓴다.
        const avg=c=>Math.round(data.reduce((s,v,i)=>i%4===c?s+v:s,0)/strip.width);
        card.style.setProperty('--photo-band','rgb('+[avg(0),avg(1),avg(2)].join(',')+')');
        row.putImageData(band,0,0);
        card.classList.toggle('strip-light',bright);
        card.style.setProperty('--picture-strip','url("'+strip.toDataURL()+'")');
        card.classList.add('has-strip');
      }
    }
    ctx.drawImage(source,0,0,Math.min(w,6),Math.min(h,6),0,0,1,1);
    const edge=ctx.getImageData(0,0,1,1).data;
    if(edge[3]>240)host.style.setProperty('--photo-edge','rgb('+edge[0]+','+edge[1]+','+edge[2]+')');
    // 단추가 여백과 겹친 경우에도 위에서 이어진 해당 부분의 색을 읽는다.
    const fw=Math.max(w,h*aspect),fh=Math.max(h,w/aspect),dx=(fw-w)/2,dy=(fh-h)/2;
    const center=host.querySelector('.md-play');
    const x=Math.min(w-1,Math.max(0,fw*(center ? .42 : .78)-dx)),y=Math.min(h-1,Math.max(0,fh*(center ? .38 : .02)-dy));
    ctx.clearRect(0,0,1,1);
    ctx.drawImage(source,x,y,Math.max(1,Math.min(w,fw*(center ? .58 : .99)-dx)-x),Math.max(1,Math.min(h,fh*(center ? .62 : .30)-dy)-y),0,0,1,1);
    const [r,g,b,a]=ctx.getImageData(0,0,1,1).data;
    host.classList.toggle('md-light',a>120&&.213*r+.715*g+.072*b>139);
  }catch{ /* 외부 사진은 기본 대비를 쓴다. */ }
}
function mediaScreens(n,photos){
  const box=h('details','md-screens'), label=h('summary',null,`화면 사진 ${n}장`);
  box.append(label,photos);
  label.addEventListener('pointerdown',mediaStop);
  label.onclick=e=>e.stopPropagation();
  return box;
}
function fitWebThumb(img){
    if(img.naturalWidth!==img.naturalHeight||img.naturalWidth<128)return;
    const size=120, sample=document.createElement('canvas');sample.width=sample.height=size;
    const ctx=sample.getContext('2d'); if(!ctx)return;
    ctx.drawImage(img,0,0,size,size);
    let pixels;
    try{pixels=ctx.getImageData(0,0,size,size).data}catch{return}
    const bg=pixels[0];
    if(bg>24&&bg<236||pixels[3]<254)return;
    let l=size,t=size,r=-1,b=-1;
    for(let y=0;y<size;y++)for(let x=0;x<size;x++){
      const i=4*(y*size+x);
      if([0,1,2].every(k=>Math.abs(pixels[i+k]-pixels[k])<=5))continue;
      l=Math.min(l,x);r=Math.max(r,x);t=Math.min(t,y);b=Math.max(b,y);
    }
    if(Math.min(l,t,size-1-r,size-1-b)<5||r-l<=16||b-t<=12)return;
    const k=img.naturalWidth/size,canvas=document.createElement('canvas');
    canvas.width=Math.ceil(k*(r-l+9));canvas.height=Math.ceil(k*(b-t+9));
    if(canvas.width>2048||canvas.height>2048)return;
    const output=canvas.getContext('2d');if(!output)return;
    output.drawImage(img,-Math.floor((l-4)*k),-Math.floor((t-4)*k));
    canvas.setAttribute('aria-hidden','true');
    img.parentElement?.querySelector('canvas')?.remove();
    img.after(canvas);
  }
function mediaPageThumb(img,src){
  if(/^\/(done|jobs)\/\d+\/(?:show\/\d+\/|draft\/[A-Za-z0-9]+\/)?thumb$/.test(src))fitWebThumb(img);
}
// 연결이 잠깐 끊긴 것과 서버가 원본이 없다고 확인한 것을 구별한다.
async function missingPhoto(src,button,still){
  try{
    if(new URL(src,location.href).origin!==location.origin)return;
    const r=await fetch(src,{redirect:'error'});
    await r.body?.cancel();
    if((r.status===404||r.status===410)&&still()){
      button.textContent='원본 사진이 없어요';button.disabled=true;
    }
  }catch(_){}
}
function mediaItemEl(m,opt){ opt=opt||{}; var k=m.kind, src=mediaSrc(m.url), psrc=m.play_url?mediaSrc(m.play_url):src, th=m.thumb?mediaSrc(m.thumb):'';
  var cap=m.caption||'', nm=m.name||'', title=opt.title||cap||nm||({image:'그림',audio:'소리',video:'영상',page:'화면',pdf:'PDF',doc:'글'}[k]||'결과');
  if(k==='file'&&opt.row) return fileRowEl(m);
  if(k==='file'&&m.preview){   // 한글 파일: 서버가 그린 쪽 그림 한 장을 오른쪽 보기 창으로(휴대전화 브라우저는 PDF 를 바로 못 보여 줌)
    var hw=h('div','md-pdf-file'), see=h('button','md-pdf-open');
    see.type='button'; see.append(h('span',null,'미리 보기'),h('span',null,'↗'));
    see.setAttribute('aria-label',(nm||'문서')+' 미리 보기');
    see.addEventListener('pointerdown',mediaStop);
    see.onclick=function(e){ e.stopPropagation(); viewOpen({kind:'html',title:nm||'문서',name:nm,document:pvDocument(m.preview,nm),src:mediaSrc(m.preview.replace('preview=1','preview=html'))}) };
    const first=h('img','md-first');
    first.alt=(nm||'한글 문서')+' 첫 쪽'; first.loading='lazy';
    first.onerror=()=>first.remove();
    first.onload=()=>{ see.replaceChildren(first); hw.classList.add('md-hangul') };
    if(m.preview.includes('preview=1')){
      first.src=mediaSrc(m.preview.replace('preview=1','preview=first'));
      see.prepend(first);
    }
    hw.append(see,attachmentButton(m)); return hw;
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
      missingPhoto(src,retry,()=>!retry.hidden);
    };
    im.onload=()=>mediaTone(im,open);
    im.src=th||src;
    w.addEventListener('pointerdown',mediaStop); open.append(im,mediaBadge(m)); w.append(open,retry);
    const caption=h('span','md-cap',what||'이미지');
    if(cap&&cap!==what)caption.append(h('span','md-sub',cap));
    open.append(caption);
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
    const screen=h('div','md-film'), cover=h('button','md-film-open'), badge=mediaBadge(m);
    const label=opt.title||m.title||cap||nm||'동영상';
    v.playsInline=true; v.preload=th?'none':'metadata'; mediaOwn(v);
    cover.type='button';cover.setAttribute('aria-label',label+' 재생');cover.append(badge);
    if(th){
      const still=h('img');still.alt='';still.decoding='async';
      still.onload=()=>mediaTone(still,cover);
      still.onerror=()=>{still.remove();if(v.paused)v.preload='metadata';if(v.readyState>=2)mediaTone(v,cover)};
      cover.prepend(still);still.src=th;
    }
    // 표지 파일이 없으면 첫 프레임의 색을 한 번만 읽는다. 재생 중에는 매 프레임 다시 그리지 않는다.
    v.addEventListener('loadeddata',()=>{if(!cover.querySelector('img'))mediaTone(v,cover)});
    function player(active){
      v.controls=active;cover.hidden=active;screen.classList.toggle('playing',active);
    }
    v.addEventListener('play',()=>player(true));
    v.addEventListener('ended',()=>{if(document.fullscreenElement!==v)player(false)});
    v.addEventListener('fullscreenchange',()=>{if(!document.fullscreenElement&&v.ended)player(false)});
    v.addEventListener('webkitendfullscreen',()=>{if(v.ended)player(false)});
    cover.onclick=e=>{
      e.stopPropagation();
      if(v.ended)v.currentTime=0;
      v.play().then(()=>v.focus({preventScroll:true})).catch(()=>{if(!v.error)player(false)});
    };
    var vErr=h('div','md-err'); vErr.hidden=true; var vRb=h('button','md-retry','다시'); vRb.type='button';
    vRb.onclick=function(e){ e.stopPropagation(); vErr.hidden=true;screen.hidden=false;player(false);v.src=psrc+(psrc.indexOf('?')>-1?'&':'?')+'_r='+Date.now(); v.load() };
    vErr.append(h('span',null,'영상을 불러오지 못했어요'),vRb);
    v.onerror=function(){screen.hidden=true;vErr.hidden=false};
    var foot=h('div','md-vid-ft'), big=h('button','md-big','크게 보기'); big.type='button';
    big.onclick=function(e){ e.stopPropagation(); try{ v.pause() }catch(_){} haptic('light'); viewOpen({kind:'video',title:label,name:nm||'영상.mp4',src:psrc,thumb:th}) };
    const words=h('span','md-name',label);
    if(cap&&cap!==label)words.append(h('span','md-sub',cap));
    foot.appendChild(words);
    foot.appendChild(big);
    [vBox,v].forEach(function(el){ el.addEventListener('pointerdown',mediaStop); el.addEventListener('click',mediaStop) });
    screen.append(v,cover);vBox.append(screen,vErr,foot);v.src=psrc;return vBox;
  }
  if(k==='page'||k==='pdf'||k==='doc'){
    var pg=h('button','md-it md-preview md-'+k), top=h('span','md-head');
    var titleEl=h('strong','md-name',m.rowLabel||cap||nm||title);
    if(m.rowLabel) titleEl.classList.add('md-numbered');
    pg.type='button';
    top.append(h('span','md-type',k==='page'?'웹페이지':k==='pdf'?'PDF':'문서'),titleEl,
      h('span','md-more',k==='doc'?'전체 읽기 ↗':k==='page'?mediaCommand(m).text:'열기 ↗'));
    pg.appendChild(top);
    if(th){
      var pi=h('img','md-thumb'); pi.alt=''; pi.loading='lazy'; pi.decoding='async'; pi.src=th;
      if(k==='page'&&!mediaCommand(m).doc){
        const frame=h('span','md-web-photo');
        pg.classList.add('md-visual');pg.setAttribute('aria-label',titleEl.textContent+' '+mediaCommand(m).text);
        pg.title=mediaCommand(m).text;
        frame.append(pi,mediaBadge(m));top.replaceChildren(titleEl);pg.prepend(frame);
        if(m.title&&!m.rowLabel){
          titleEl.textContent=m.title;
          if(cap&&cap!==m.title)titleEl.append(h('span','md-sub',cap));
          pg.setAttribute('aria-label',m.title+' '+mediaCommand(m).text);
        }
        pi.onload=()=>{
          mediaPageThumb(pi,m.thumb);
          mediaTone(pi,frame);
        };
        pi.onerror=()=>{frame.hidden=true;top.append(mediaBadge(m))};
      }else{pi.onerror=function(){pi.remove()};pg.appendChild(pi)}
    }else if(k==='doc'&&vwPath(src)){
      previewExcerpt(pg,titleEl,src,m.rowLabel);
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
  if(list.some(m=>/^\/done\/\d+\/(?:preview\.pdf\?|shot\/\d+[ab]\?)/.test(m.url)))box.classList.add('md-progress');
  list.forEach(function(m){ var el=mediaItemEl(m,opt); if(el) box.appendChild(el) }); groupPhotos(box); return box.children.length?box:null }
function showListEl(d,show){ if(!show||!show.length) return null; var box=h('div','sh-show'), pairs=[];
  const seen=new Set(), counts=new Map(), order=new Map();
  const label=m=>m.kind==='file'?m.name:/^(doc|pdf|page)$/.test(m.kind)?m.caption||m.name:'';
  show=show.filter(m=>{
    if(m.url&&seen.has(m.url)) return false;
    if(m.url) seen.add(m.url);
    const name=label(m);
    if(name) counts.set(name,(counts.get(name)||0)+1);
    return true
  });
  const oneWeb=show.filter(x=>mediaCommand(x).page).length===1;
  function flushPairs(){
    if(!pairs.length) return;
    const photos=shotsEl({title:d.title||'결과',shots:pairs});
    box.appendChild(oneWeb&&pairs.every(p=>p.after&&!p.before)?mediaScreens(pairs.length,photos):photos);
    pairs=[];
  }
  show.forEach(function(s){
    if(s.kind==='pair'){ pairs.push({name:s.name||'',before:s.before||'',after:s.after||''}); return }
    const name=label(s);
    if(counts.get(name)>1){
      const n=(order.get(name)||0)+1;
      order.set(name,n);
      s={...s,rowLabel:name+' ('+n+')'}
    }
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
function previewExcerpt(button,heading,src,rowLabel){
  if(!('IntersectionObserver' in window)) return;
  const observer=new IntersectionObserver(entries=>{
    if(!entries.some(e=>e.isIntersecting)) return;
    observer.disconnect();
    fetch(src,{cache:'no-store'}).then(r=>{
      if(!r.ok||+r.headers.get('content-length')>512000) throw Error('preview');
      return r.json();
    }).then(doc=>{
      if(!button.isConnected||!Array.isArray(doc.blocks)) return;
      if(!rowLabel&&typeof doc.title==='string'&&doc.title.trim()) heading.textContent=doc.title;
      const lines=doc.blocks.filter(b=>b&&!b.in_fold&&['h','p','li','quote','callout'].includes(b.t)
        &&typeof b.text==='string'&&b.text!==heading.textContent).slice(0,2)
        .map(b=>b.text.slice(0,320).replace(/\*\*([^*]+)\*\*/g,'$1'));
      if(lines.length) button.appendChild(h('span','md-excerpt',lines.join('\n')));
    }).catch(()=>{}); // The full document still opens if preview data is unavailable.
  });
  observer.observe(button);
}
