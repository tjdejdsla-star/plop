/* 답을 내용에 맞는 모양으로 (richtalk-1225, 서버 richtalk.py 의 글 덩이). 서버가 고른 모양(look)대로 그린다. 받은 것은 모두 글로만 넣는다. */
function richBlocks(t){ const b=t&&t.done!==false&&Array.isArray(t.blocks)?t.blocks:[]; return b.length?b:null }
/* 아직 쓰는 중이라 덩이가 없는 답: 굵은 글씨, 링크, 표가 든 글이 있으면 그것을(text 는 표시를 뗀 글) */
function richText(t){ return t.rich||t.text||'' }
/* 놓은 답에 글 꼴을 입히고 딸린 파일을 붙인다. 내 말풍선에는 붙여 보낸 사진과 영상을. 어느 화면의 말풍선이나 이 한 벌이다 */
const tkEsc=s=>String(s).replace(/[&<>"']/g,c=>'&#'+c.charCodeAt(0)+';');
const richData=v=>v?tkEsc(JSON.stringify(v)):'';
function richDress(root){
  for(const el of root.querySelectorAll('.answer,.with-answer,.sent-with')){
    if(el._rich!=null) continue;
    el._rich=el.dataset.rich||el.dataset.k||'';
    const plain=el.textContent;
    try{
      if(el.matches('.sent-with')) el.append(tkStrip(JSON.parse(el._rich)));
      else if(el.matches('.with-answer')){ const box=mediaListEl(JSON.parse(el._rich),{compact:true}); if(box) el.append(box) }
      else if(el._rich) richInto(el,JSON.parse(el._rich));
      else mdInto(el,plain);
    }catch{ el.textContent=plain }
  }
}
/* 카드에 이미 나온 사진은 답 아래에 되풀이하지 않는다 */
function richRest(media,blocks){ return blocks?(media||[]).filter(m=>m.in!=='cards'):media||[] }
function richInto(box,blocks){
  const set=pvSet(blocks.concat(JSON.parse(box.dataset.rest||'[]')));   // 크게 본 화면에서 옆으로 넘길 줄. 접혀 아직 그리지 않은 것까지
  box.textContent=''; box.classList.add('md','rt');
  for(const b of blocks){
    if(b.t==='cards') box.append(...rtCards(b,set));
    else if(b.graph) box.append(grChart(b.graph,b.rows));
    else if(glance.knows(b.glance)) box.append(glance.make(b.glance));
    else if(b.versus) box.append(rtVersus(b,set));
    else if(b.stat) box.append(rtStat(b.stat));
    else if(b.t==='pics') box.append(rtPics(b,set));
    else if(rtWords(b)) box.append(rtPaper(b));
    else{
      const solo=b.link||b.video&&b.video.solo;
      if(!solo){ const one=h('div'); blocksInto(one,[b]); one.querySelectorAll('.md-tw').forEach(rtSwipe); box.append(...one.children) }
      if(b.link) box.append(rtLink(b.link));
      if(b.video) box.append(rtVideo(b.video));
    }
  }
  return box;
}
const RT_NS='http://www.w3.org/2000/svg';
function rtSvg(tag,at,text){ const n=document.createElementNS(RT_NS,tag); for(const k in at) n.setAttribute(k,at[k]); if(text!=null) n.textContent=text; return n }
function rtIcon(d,size){ const s=rtSvg('svg',{width:size,height:size,viewBox:'0 0 16 16',fill:'none',stroke:'currentColor','stroke-width':1.6,'stroke-linecap':'round','stroke-linejoin':'round','aria-hidden':'true'}); s.append(rtSvg('path',{d})); return s }
const rtWeb=u=>/^https?:\/\//.test(String(u||''))?String(u):'';
function rtOut(cls,url){ const a=h('a',cls); a.href=url; a.target='_blank'; a.rel='noopener noreferrer'; a.addEventListener('pointerdown',mediaStop); a.onclick=function(e){ e.stopPropagation(); if(native('open',{url:this.href})) e.preventDefault() }; return a }
function rtPic(url,name,no,gone){
  const f=h('span','rt-ph'), im=h('img'); im.alt=''; im.decoding='async';
  im.onload=()=>{ f.classList.add('on'); mirSoon(400) };
  im.onerror=()=>{ f.remove(); if(gone) gone() };
  im.src=mediaSrc(url); f.append(im); if(no) f.append(h('span','rt-no',String(no))); return f;
}
function rtOpen(x,set){
  if(x.photo) viewOpen({...pvOne(x),set});
  else{ const u=rtWeb(x.map)||rtWeb(x.url); if(u&&!native('open',{url:u})) window.open(u,'_blank','noopener') }
}
/* 크게 보는 창의 아래: 이름, 까닭, 주소와 전화, 갈 곳 */
function rtAbout(x){
  const box=h('div','rt-ab'), go=h('div','rt-go');
  box.append(h('b',null,x.name));
  if(x.say) box.append(h('p',null,x.say));
  const where=[x.addr,x.tel].filter(Boolean).join(' · ');
  if(where) box.append(h('p','rt-ad',where));
  for(const [say,url] of [['지도',x.map],['자세히',x.url],['사진 출처',x.src]]) if(rtWeb(url)){ const a=rtOut(url===x.src?'':'main',rtWeb(url)); a.textContent=say; go.append(a) }
  if(go.children.length) box.append(go);
  return box;
}
function rtCards(b,set){
  const look=b.look||'list', box=h('div','rt-'+look), rows=b.items||[], first=rows[0]||{};
  const rail=look==='flip'?h('div','rt-rail'):box;
  if(look==='big'){ if(rows.length===1&&first.photo&&first.ratio<.85) box.classList.add('side'); else if(rows.length%2) box.classList.add('lead') }
  if(look==='poster') box.dataset.n=Math.min(3,rows.length);
  if(look==='list'&&b.kind==='thing'&&rows.some(x=>x.ratio<.85)) box.classList.add('tall');
  rows.forEach((x,i)=>{
    const press=x.photo||rtWeb(x.map)||rtWeb(x.url), it=h(press?'button':'div','rt-it'), tx=h('span','rt-tx');
    if(press){ it.type='button'; it.addEventListener('pointerdown',mediaStop); it.onclick=e=>{ e.stopPropagation(); rtOpen(x,set) } }
    if(look==='plan') it.append(h('span','rt-when',x.when||''),h('i','rt-dot'));
    if(x.photo){
      const f=rtPic(x.photo,x.name,look==='plan'?0:x.no,()=>it.classList.add('bare'));
      if(look==='flip') f.style.aspectRatio=Math.max(.66,Math.min(1.6,x.ratio||1.4));
      if(look==='big'&&!i&&box.classList.contains('lead')) f.style.aspectRatio=Math.max(1.2,Math.min(1.78,x.ratio||1.6));
      if(look==='plan') it.classList.add('pic');
      it.append(f);
    } else it.classList.add('bare');
    tx.append(h('span','rt-nm',(x.no&&(!x.photo||look==='plan')?x.no+'. ':'')+x.name));
    if(x.say) tx.append(h('span','rt-sy',x.say));
    it.append(tx); rail.append(it);
  });
  const out=[box];
  if(look==='flip'){
    rail.tabIndex=0; rail.setAttribute('aria-label','옆으로 넘겨 보기'); rail.addEventListener('pointerdown',mediaStop); box.append(rail);
    const dots=h('div','rt-dots'); rows.forEach((_,i)=>dots.append(h('i',i?'':'on')));
    if(rows.length>1) box.append(dots);
    rail.addEventListener('scroll',()=>{ const k=Math.round(rail.scrollLeft/Math.max(1,rail.scrollWidth-rail.clientWidth)*(rows.length-1)); [...dots.children].forEach((d,i)=>d.classList.toggle('on',i===k)); mirSoon(200) },{passive:true});
  }
  if(b.map) out.push(rtMap(b.map,rows));
  return out;
}
function rtMap(m,rows){
  const box=h('div','rt-map');
  for(const k of ['light','dark']){ const im=h('img',k); im.alt=k==='light'?m.pins.map(p=>p.name).join(', ')+' 지도':''; im.decoding='async'; im.onload=()=>mirSoon(400); im.onerror=()=>box.remove(); im.src=mediaSrc(m[k]); box.append(im) }
  for(const p of m.pins){
    const x=rows.find(r=>r.name===p.name)||p, a=rtOut('rt-pin',rtWeb(x.map)||'https://map.kakao.com/link/map/'+p.lat+','+p.lon);
    a.textContent=m.pins.length>1?p.no:''; a.setAttribute('aria-label',p.name+' 지도에서 보기'); a.style.left=p.x*100+'%'; a.style.top=p.y*100+'%'; box.append(a);
  }
  return box;
}
function rtVersus(b,set){
  const box=h('div','rt-vs'), k=b.versus.length, head=h('div','rt-vr'), pics=b.versus.some(x=>x.photo); box.style.setProperty('--k',k);
  for(const x of b.versus){
    const it=h(x.photo?'button':'div','rt-it'); if(x.photo){ it.type='button'; it.addEventListener('pointerdown',mediaStop); it.onclick=e=>{ e.stopPropagation(); rtOpen(x,set) }; it.append(rtPic(x.photo,x.name)) } else if(pics) it.append(h('span','rt-ph'));
    it.append(h('span','rt-nm',x.name)); head.append(it);
  }
  box.append(head);
  for(const r of b.rows.slice(1)){ box.append(h('div','rt-vk',r[0])); const row=h('div','rt-vr'); r.slice(1,k+1).forEach(v=>row.append(h('span',null,v||'-'))); box.append(row) }
  return box;
}
/* 만든 그림과 화면. 놓는 모양(look)은 서버가 수와 설명을 보고 정하고(saying.py), 크기는 그림의 비율대로 여기서 맞춘다 */
function rtPics(b,set){
  const all=b.items||[], n=all.length, most=b.look==='wall'&&n>8?8:n, named=n>1&&new Set(all.map(x=>x.word||x.name)).size===n;
  const box=h('div','rt-pics as-'+b.look+(all.reduce((s,x)=>s+(x.ratio||1),0)/n>(b.look==='wall'?1.55:1.2)?' wide':'')+(named&&all.some(x=>x.say)?' told':'')+(all.some(x=>x.ratio<.8)&&all.some(x=>x.ratio>1.2)?' mix':''));
  box.style.setProperty('--n',most);
  const fit=(el,r)=>{ el.style.setProperty('--r',Math.max(.46,Math.min(3,r))) };   // 아주 긴 화면은 윗부분만
  all.slice(0,most).forEach((x,i)=>{
    const it=h('button','rt-it'+(x.ratio>1.2?' broad':'')), f=rtPic(x.thumb||x.url,x.name,0,()=>rtLost(it,f,x)), im=f.firstChild, name=x.word||x.name||'그림';
    fit(it,x.ratio||1);im.addEventListener('load',()=>{ if(im.naturalHeight)fit(it,im.naturalWidth/im.naturalHeight) });
    it.type='button';it.setAttribute('aria-label',name+(x.kind==='video'?' 틀기':' 크게 보기'));it.addEventListener('pointerdown',mediaStop);
    it.onclick=e=>{ e.stopPropagation();viewOpen({...pvOne(x),set,job:+it.closest('[data-card]')?.dataset.card.split(':')[1]||0}) };
    if(x.kind==='video')f.append(rtPlay());
    if(i===most-1&&n>most)f.append(h('span','rt-more','+'+(n-most)));
    it.append(f);
    if(named){ const tx=h('span','rt-tx');tx.append(h('span','rt-nm',name));if(x.say)tx.append(h('span','rt-sy',x.say));it.append(tx) }
    box.append(it);
  });
  return box;
}
/* 첫 장면 그림을 못 받았으면 영상은 그 영상으로, 화면은 이름 한 줄로 남긴다. 결과가 통째로 사라지지 않게 */
function rtLost(it,f,x){
  if(!x.thumb) return it.remove();
  if(x.kind==='video'){
    const v=h('video'); v.muted=true; v.playsInline=true; v.preload='metadata'; v.src=mediaSrc(x.url)+'#t=0.1';
    v.onloadedmetadata=()=>{ if(v.videoHeight) it.style.setProperty('--r',Math.max(.46,Math.min(3,v.videoWidth/v.videoHeight))) };
    f.querySelector('img')?.remove(); f.prepend(v); f.classList.add('on'); it.prepend(f); return;
  }
  const s=h('span'); s.append(h('span','rt-nm',x.name||'화면 열기')); it.className='rt-lk'; it.replaceChildren(s,rtIcon('M6 3.5 10.5 8 6 12.5',16));
}
/* 답장, 번역, 안내 문구처럼 그대로 가져다 쓸 글(글 코드 상자나 여러 줄 인용). 읽는 글씨로 보이고 한 번에 복사한다 */
const rtWords=b=>b.t==='quote'&&/\n/.test((b.text||'').trim())||b.t==='code'&&/^(text|txt|plain|plaintext|글)?$/i.test(b.lang||'')&&/[가-힣]|[a-z]{2,}[,.!?]?\s+[a-z]{2,}/i.test(b.text||'')&&!/[{};=<>$]|^\s{2,}\S/m.test(b.text||'');
function rtPaper(b){
  const box=h('div','rt-paper'), p=h('p'), cp=h('button','rt-copy','복사');
  cp.type='button'; cp.addEventListener('pointerdown',mediaStop);
  cp.onclick=e=>{ e.stopPropagation(); copyText(p.textContent,'복사했어요'); cp.textContent='복사됨'; setTimeout(()=>{ cp.textContent='복사' },1500) };
  if(b.t==='quote') mdInline(p,b.text); else p.textContent=b.text;
  box.append(p,cp); return box;
}
/* 옆으로 넘기는 표는 넘길 것이 남은 쪽을 흐리게 */
function rtSwipe(wrap){
  const see=()=>wrap.classList.toggle('swipe',wrap.scrollLeft+wrap.clientWidth<wrap.scrollWidth-4);
  wrap.addEventListener('scroll',see,{passive:true}); new ResizeObserver(see).observe(wrap);
}
function rtPlay(){
  const pl=h('span','rt-pl'), s=rtSvg('svg',{width:18,height:18,viewBox:'0 0 18 18','aria-hidden':'true'});
  s.append(rtSvg('path',{d:'M5 2.6v12.8L15.4 9z',fill:'currentColor'})); pl.append(s); return pl;
}
function rtStat(rows){
  const box=h('div','rt-st'+(rows.length===1?' one':''));
  for(const x of rows){ const it=h('div'); it.append(h('span','rt-sy',x.name),h('b',null,x.value)); if(x.say) it.append(h('span','rt-sy',x.say)); box.append(it) }
  return box;
}
/* 답에 적힌 스레드 이름. 누르면 그 스레드: 넓은 화면은 옆 창(actions.js), 폰은 그 화면으로(page.html 의 roomSay) */
function rtThread(title,id){
  const it=h('button','rt-th'); it.type='button'; it.dataset.do='thread'; it.dataset.id=id; it.setAttribute('aria-label',title+' 열기');
  it.append(rtSvg('svg',{viewBox:'0 0 24 24','aria-hidden':'true'}),h('span',null,title));
  it.firstChild.append(rtSvg('path',{d:'M5 18.5V7a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3v6a3 3 0 0 1-3 3H8.5z'}));
  return it;
}
function rtLink(x){
  const a=rtOut('rt-lk',x.url), s=h('span'); s.append(h('span','rt-nm',x.title)); if(x.site&&x.site!==x.title) s.append(h('span','rt-sy',x.site));
  a.append(s,rtIcon('M6 3.5 10.5 8 6 12.5',16)); return a;
}
function rtVideo(v){
  const it=h('button','rt-it rt-vd'), f=v.thumb?rtPic(v.thumb,v.title):h('span','rt-ph');
  f.append(rtPlay());
  it.type='button'; it.setAttribute('aria-label',v.title+' 영상 보기'); it.append(f,h('span','rt-nm',v.title),h('span','rt-sy',[v.by,'YouTube'].filter(Boolean).join(' · ')));
  it.addEventListener('pointerdown',mediaStop);
  it.onclick=e=>{ e.stopPropagation(); if(!(vwApp()&&native('open',{url:v.url}))) viewOpen({kind:'frame',title:v.title,src:'https://www.youtube-nocookie.com/embed/'+v.id+'?autoplay=1&playsinline=1&rel=0',out:v.url,seen:'origin'}) };
  return it;
}
