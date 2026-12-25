/* 답을 내용에 맞는 모양으로 (richtalk-1225, 서버 richtalk.py 의 글 덩이). 서버가 고른 모양(look)대로 그린다. 받은 것은 모두 글로만 넣는다. */
function richBlocks(t){ const b=t&&t.done!==false&&Array.isArray(t.blocks)?t.blocks:[]; return b.some(x=>x&&(x.t==='cards'||x.chart||x.versus||x.stat||x.video||x.link))?b:null }
/* 글로만 된 답: 굵은 글씨, 링크, 표가 든 글이 있으면 그것을(text 는 표시를 뗀 글) */
function richText(t){ return t.rich||t.text||'' }
/* 카드에 이미 나온 사진은 답 아래에 되풀이하지 않는다 */
function richRest(media,blocks){ return blocks?(media||[]).filter(m=>m.in!=='cards'):media||[] }
function richInto(box,blocks){
  box.textContent=''; box.classList.add('md','rt');
  for(const b of blocks){
    if(b.t==='cards') box.append(...rtCards(b));
    else if(b.chart) box.append(rtChart(b.chart));
    else if(b.versus) box.append(rtVersus(b));
    else if(b.stat) box.append(rtStat(b.stat));
    else{
      const solo=b.link||b.video&&b.video.solo;
      if(!solo){ const one=h('div'); blocksInto(one,[b]); box.append(...one.children) }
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
function rtOpen(x){
  if(x.photo) viewOpen({kind:'image',title:x.name,name:x.name+'.jpg',src:mediaSrc(x.photo),about:x});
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
function rtCards(b){
  const look=b.look||'list', box=h('div','rt-'+look), rows=b.items||[], first=rows[0]||{};
  const rail=look==='flip'?h('div','rt-rail'):box;
  if(look==='big'){ if(rows.length===1&&first.photo&&first.ratio<.85) box.classList.add('side'); else if(rows.length%2) box.classList.add('lead') }
  if(look==='poster') box.dataset.n=Math.min(3,rows.length);
  if(look==='list'&&b.kind==='thing'&&rows.some(x=>x.ratio<.85)) box.classList.add('tall');
  rows.forEach((x,i)=>{
    const press=x.photo||rtWeb(x.map)||rtWeb(x.url), it=h(press?'button':'div','rt-it'), tx=h('span','rt-tx');
    if(press){ it.type='button'; it.addEventListener('pointerdown',mediaStop); it.onclick=e=>{ e.stopPropagation(); rtOpen(x) } }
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
function rtVersus(b){
  const box=h('div','rt-vs'), k=b.versus.length, head=h('div','rt-vr'), pics=b.versus.some(x=>x.photo); box.style.setProperty('--k',k);
  for(const x of b.versus){
    const it=h(x.photo?'button':'div','rt-it'); if(x.photo){ it.type='button'; it.addEventListener('pointerdown',mediaStop); it.onclick=e=>{ e.stopPropagation(); rtOpen(x) }; it.append(rtPic(x.photo,x.name)) } else if(pics) it.append(h('span','rt-ph'));
    it.append(h('span','rt-nm',x.name)); head.append(it);
  }
  box.append(head);
  for(const r of b.rows.slice(1)){ box.append(h('div','rt-vk',r[0])); const row=h('div','rt-vr'); r.slice(1,k+1).forEach(v=>row.append(h('span',null,v||'-'))); box.append(row) }
  return box;
}
function rtStat(rows){
  const box=h('div','rt-st'+(rows.length===1?' one':''));
  for(const x of rows){ const it=h('div'); it.append(h('span','rt-sy',x.name),h('b',null,x.value)); if(x.say) it.append(h('span','rt-sy',x.say)); box.append(it) }
  return box;
}
function rtLink(x){
  const a=rtOut('rt-lk',x.url), s=h('span'); s.append(h('span','rt-nm',x.title)); if(x.site&&x.site!==x.title) s.append(h('span','rt-sy',x.site));
  a.append(s,rtIcon('M6 3.5 10.5 8 6 12.5',16)); return a;
}
function rtVideo(v){
  const it=h('button','rt-it rt-vd'), f=v.thumb?rtPic(v.thumb,v.title):h('span','rt-ph'), pl=h('span','rt-pl'), s=rtSvg('svg',{width:18,height:18,viewBox:'0 0 18 18','aria-hidden':'true'});
  s.append(rtSvg('path',{d:'M5 2.6v12.8L15.4 9z',fill:'currentColor'})); pl.append(s); f.append(pl);
  it.type='button'; it.setAttribute('aria-label',v.title+' 영상 보기'); it.append(f,h('span','rt-nm',v.title),h('span','rt-sy',[v.by,'YouTube'].filter(Boolean).join(' · ')));
  it.addEventListener('pointerdown',mediaStop);
  it.onclick=e=>{ e.stopPropagation(); if(!(vwApp()&&native('open',{url:v.url}))) viewOpen({kind:'frame',title:v.title,src:'https://www.youtube-nocookie.com/embed/'+v.id+'?autoplay=1&playsinline=1&rel=0',out:v.url,seen:'origin'}) };
  return it;
}
/* 차트: 바뀌는 값은 선, 견주는 값은 막대. 짚으면 그 값이 위에 보인다 */
function rtChart(c){
  const box=h('div','rt-ch'), cap=h('div','rt-cap'), now=h('b'), W=320, H=156, foot=22, n=c.labels.length, all=c.series.flatMap(s=>s.values);
  const dec=Math.max(...all.map(v=>(String(Math.round(v*100)/100).split('.')[1]||'').length));
  const show=v=>v.toFixed(dec).replace(/\B(?=(\d{3})+(?!\d))/g,','), unit=c.unit||'';
  const say=i=>c.labels[i]+' '+c.series.map(s=>(s.name?s.name+' ':'')+show(s.values[i])+unit).join(', ');
  const s=rtSvg('svg',{viewBox:`0 0 ${W} ${H}`,role:'img','aria-label':(c.title?c.title+': ':'')+c.labels.map((_,i)=>say(i)).join(', ')});
  const hi=Math.max(...all), lo=Math.min(...all), step=Math.ceil(n/6), put=(x,y,t,cls,end)=>s.append(rtSvg('text',{x,y,class:cls||'','text-anchor':end||'middle'},t));
  cap.append(h('span',null,c.title||''),now);
  let pick;
  if(c.style==='line'){
    const X=i=>8+i*(W-16)/(n-1), Y=v=>28+(hi-v)/(hi-lo||1)*(H-foot-56), edge=i=>i===0?'start':i===n-1?'end':'middle', off=i=>i===0?0:i===n-1?W:X(i);
    if(lo<0&&hi>0){ s.append(rtSvg('line',{x1:0,x2:W,y1:Y(0),y2:Y(0),class:'zero'})) }
    c.series.forEach((r,k)=>s.append(rtSvg('path',{d:r.values.map((v,i)=>(i?'L':'M')+X(i).toFixed(1)+' '+Y(v).toFixed(1)).join(''),class:'ln'+(k?' two':'')})));
    const mark=(k,i,up)=>{ const v=c.series[k].values[i]; s.append(rtSvg('circle',{cx:X(i),cy:Y(v),r:4,class:'pt'+(k?' two':'')})); put(off(i),Y(v)+(up?-10:20),show(v)+unit,'v',edge(i)) };
    if(c.series.length===1){ const v=c.series[0].values; mark(0,v.indexOf(hi),true); if(lo!==hi) mark(0,v.indexOf(lo),false) }
    else c.series.forEach((r,k)=>mark(k,r.values.indexOf(k?Math.min(...r.values):Math.max(...r.values)),!k));
    c.labels.forEach((l,i)=>{ if(i%step===0) put(off(i),H-4,l,'',edge(i)) });
    const ln=rtSvg('line',{y1:16,y2:H-foot-4,class:'at'}); ln.style.opacity=0; s.append(ln);
    pick=i=>{ ln.style.opacity=i<0?0:1; if(i>=0){ ln.setAttribute('x1',X(i)); ln.setAttribute('x2',X(i)) } };
  } else {
    const v=c.series[0].values, w=W/n, top=Math.max(hi,0), low=Math.min(lo,0), Y=x=>22+(top-x)/(top-low||1)*(H-foot-(low<0?42:26)), bw=Math.min(34,w*.62), wide=n>8;
    const bars=v.map((x,i)=>{ const y=Y(Math.max(x,0)), r=rtSvg('rect',{x:i*w+w/2-bw/2,y,width:bw,height:Math.max(1.5,Math.abs(Y(x)-Y(0))),rx:Math.min(5,bw/4),class:'bar'+(c.hot===i||c.hot==null?' hot':'')}); s.append(r);
      if(!wide||i===c.hot) put(i*w+w/2,x<0?Y(x)+14:y-6,show(x),c.hot===i||c.hot==null?'v':'');
      if(i%Math.ceil(n/8)===0) put(i*w+w/2,H-4,c.labels[i].length>Math.max(3,w/11)?c.labels[i].slice(0,Math.max(3,Math.floor(w/11)))+'…':c.labels[i]); return r });
    pick=i=>bars.forEach((r,k)=>r.classList.toggle('hot',i<0?c.hot===k||c.hot==null:k===i));
  }
  const rest=c.series.length>1?'':unit&&c.style!=='line'?unit:'';
  const go=i=>{ now.textContent=i<0?rest:say(i); now.classList.toggle('on',i>=0); pick(i); mirSoon(200) }; go(-1);
  const at=e=>{ const r=s.getBoundingClientRect(), t=(e.clientX-r.left)/r.width; go(Math.max(0,Math.min(n-1,c.style==='line'?Math.round(t*(n-1)):Math.floor(t*n)))) };
  s.addEventListener('pointermove',at); s.addEventListener('pointerdown',e=>{ e.stopPropagation(); at(e) }); s.addEventListener('pointerleave',()=>go(-1));
  box.append(cap,s);
  if(c.series.length>1){ const lg=h('div','rt-lg'); c.series.forEach((r,k)=>{ const x=h('span',k?'two':'',r.name); lg.append(x) }); box.append(lg) }
  return box;
}
